//! Online mode: outbound WebSocket tunnel to the Cloudflare relay so a
//! Telegram bot can control this PC without port forwarding or a VPN.
//!
//! The agent dials out to the relay, authenticates with a random per-install
//! id + secret (kept in `agent_config.json`), and advertises an 8-digit
//! pairing code shown in the window. The relay pairs the code with a Telegram
//! user and forwards allowed commands (status, processes, disks, kill, power,
//! terminal, screenshot). Nothing is executed unless the linked Telegram user
//! asks for it.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use base64::Engine;
use futures_util::{SinkExt, StreamExt};
use rand::rngs::OsRng;
use rand::RngCore;
use serde_json::{json, Value};
use tokio::sync::{mpsc, watch};
use tokio::time::interval;
use tokio_tungstenite::tungstenite::Message;

use crate::config::AgentConfig;
use crate::netmode::NetMode;
use crate::server::AppState;
use crate::system_ops::{
    get_disks, get_system_info, hostname, kill_process, list_processes, list_processes_page,
    power_action, OperationError, POWER_ACTIONS,
};
use crate::terminal::{ShellKind, TerminalError, MAX_COMMAND_CHARS};

/// Public relay used when neither `PC_REMOTE_RELAY_URL` nor the config file
/// overrides it.
pub const DEFAULT_RELAY_URL: &str = "wss://pc-remote-relay.pc-remote-relay.workers.dev";

const PING_EVERY: Duration = Duration::from_secs(20);
const PONG_TIMEOUT: Duration = Duration::from_secs(15);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
const TERM_WAIT: Duration = Duration::from_secs(18);
const TERM_POLL: Duration = Duration::from_millis(80);
const MAX_ONLINE_PROCESSES: u64 = 50;
const MAX_BACKOFF_SECS: u64 = 30;

/// Fresh 8-digit code shown in the agent window. A new one is generated every
/// time the agent starts (and on every reconnect it stays the same).
pub fn new_pairing_code() -> String {
    format!("{:08}", OsRng.next_u32() % 100_000_000)
}

// -------------------------------------------------------------- status view

/// Snapshot the GUI reads on its timer to repaint the online card.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct OnlineSnapshot {
    pub connected: bool,
    pub linked: bool,
    pub username: Option<String>,
    pub code: String,
    /// True while Local-only mode blocks all outbound internet traffic.
    /// The window uses this to show the Local-only indicator and the blocked
    /// state of the Online card.
    pub local_only: bool,
}

#[derive(Clone, PartialEq, Eq)]
struct StatusInner {
    connected: bool,
    linked: bool,
    username: Option<String>,
}

/// Shared online state between the tunnel task and the agent window.
pub struct OnlineStatus {
    code: String,
    inner: Mutex<StatusInner>,
    net: std::sync::Arc<NetMode>,
}

impl OnlineStatus {
    pub fn new(code: String, net: std::sync::Arc<NetMode>) -> Self {
        Self {
            code,
            inner: Mutex::new(StatusInner {
                connected: false,
                linked: false,
                username: None,
            }),
            net,
        }
    }

    /// Switches Local-only mode at runtime. Turning it on immediately closes
    /// the relay tunnel and hides any previous link state.
    pub fn set_local_only(&self, on: bool) {
        self.net.set_local_only(on);
        if on {
            self.set_disconnected();
        }
    }

    pub fn snapshot(&self) -> OnlineSnapshot {
        let local_only = self.net.local_only();
        let inner = self.inner.lock().unwrap_or_else(|err| err.into_inner());
        OnlineSnapshot {
            connected: !local_only && inner.connected,
            linked: !local_only && inner.linked,
            username: if local_only { None } else { inner.username.clone() },
            code: self.code.clone(),
            local_only,
        }
    }

    fn update(&self, connected: bool, linked: bool, username: Option<String>) {
        let mut inner = self.inner.lock().unwrap_or_else(|err| err.into_inner());
        inner.connected = connected;
        inner.linked = linked;
        inner.username = username;
    }

    fn set_linked(&self, linked: bool, username: Option<String>) {
        let mut inner = self.inner.lock().unwrap_or_else(|err| err.into_inner());
        inner.linked = linked;
        inner.username = username;
    }

    fn set_disconnected(&self) {
        self.update(false, false, None);
    }
}

// ------------------------------------------------------------- credentials

fn valid_agent_id(id: &str) -> bool {
    (16..=64).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

fn valid_agent_secret(secret: &str) -> bool {
    (20..=128).contains(&secret.len())
        && secret
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn new_agent_id() -> String {
    let mut bytes = [0u8; 16];
    OsRng.fill_bytes(&mut bytes);
    let mut out = String::with_capacity(32);
    for byte in bytes {
        use std::fmt::Write;
        let _ = write!(&mut out, "{byte:02x}");
    }
    out
}

fn new_agent_secret() -> String {
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

/// Loads the agent's relay credentials from the config, generating and saving
/// them on first use. Losing the file just means re-pairing with a new code.
async fn ensure_credentials(state: &AppState) -> (String, String) {
    {
        let config = state.config.read().await;
        if let (Some(id), Some(secret)) = (&config.online_id, &config.online_secret) {
            if valid_agent_id(id) && valid_agent_secret(secret) {
                return (id.clone(), secret.clone());
            }
        }
    }
    let id = new_agent_id();
    let secret = new_agent_secret();
    let mut config = state.config.write().await;
    if let (Some(existing_id), Some(existing_secret)) = (&config.online_id, &config.online_secret) {
        if valid_agent_id(existing_id) && valid_agent_secret(existing_secret) {
            return (existing_id.clone(), existing_secret.clone());
        }
    }
    let mut next = config.clone();
    next.online_id = Some(id.clone());
    next.online_secret = Some(secret.clone());
    if let Err(err) = state.store.save(&next) {
        // Still usable for this run; the relay link is lost after a restart.
        eprintln!("Could not save online credentials: {}", err.0);
    }
    *config = next;
    (id, secret)
}

fn percent_encode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(byte as char);
        } else {
            use std::fmt::Write;
            let _ = write!(&mut out, "%{byte:02X}");
        }
    }
    out
}

fn normalize_ws_base(raw: &str) -> Option<String> {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("wss://") || lower.starts_with("ws://") {
        Some(trimmed.to_string())
    } else if lower.starts_with("https://") {
        Some(format!("wss://{}", &trimmed["https://".len()..]))
    } else if lower.starts_with("http://") {
        Some(format!("ws://{}", &trimmed["http://".len()..]))
    } else {
        None
    }
}

fn build_agent_url(base: &str, id: &str, secret: &str, code: &str, name: &str) -> Option<String> {
    let base = normalize_ws_base(base)?;
    Some(format!(
        "{base}/agent/ws?id={}&secret={}&code={}&name={}",
        percent_encode(id),
        percent_encode(secret),
        percent_encode(code),
        percent_encode(name),
    ))
}

/// Relay base chosen for this run: CLI override, environment, saved config,
/// then the built-in public relay.
pub fn resolve_relay_url(
    config: &AgentConfig,
    override_url: Option<&str>,
    env_url: Option<&str>,
) -> String {
    for candidate in [override_url, env_url] {
        if let Some(raw) = candidate {
            if normalize_ws_base(raw).is_some() {
                return raw.to_string();
            }
        }
    }
    if let Some(raw) = config.relay_url.as_deref() {
        if normalize_ws_base(raw).is_some() {
            return raw.to_string();
        }
    }
    DEFAULT_RELAY_URL.to_string()
}

fn effective_relay_url(config: &AgentConfig, override_url: Option<&str>) -> String {
    let from_env = std::env::var("PC_REMOTE_RELAY_URL").ok();
    resolve_relay_url(config, override_url, from_env.as_deref())
}

async fn relay_url(state: &AppState, override_url: Option<&str>) -> String {
    let config = state.config.read().await;
    effective_relay_url(&config, override_url)
}

/// Turns the relay's WebSocket base (wss://host) into the matching HTTPS
/// base (https://host) used by the update server.
pub fn http_base_from_relay(relay: &str) -> Option<String> {
    let trimmed = relay.trim().trim_end_matches('/');
    let (scheme, rest) = if let Some(rest) = trimmed.strip_prefix("wss://") {
        ("https", rest)
    } else if let Some(rest) = trimmed.strip_prefix("https://") {
        ("https", rest)
    } else if let Some(rest) = trimmed.strip_prefix("ws://") {
        ("http", rest)
    } else if let Some(rest) = trimmed.strip_prefix("http://") {
        ("http", rest)
    } else {
        return None;
    };
    if rest.is_empty() || rest.starts_with('/') {
        return None;
    }
    Some(format!("{scheme}://{rest}"))
}

/// Base URL for the in-app updater. It shares the relay's host (`/updates`),
/// and `PC_REMOTE_UPDATE_URL` can point tests or self-hosted setups elsewhere.
pub fn update_base_url(config: &AgentConfig, override_url: Option<&str>) -> String {
    if let Ok(custom) = std::env::var("PC_REMOTE_UPDATE_URL") {
        let trimmed = custom.trim().trim_end_matches('/');
        if trimmed.starts_with("https://") || trimmed.starts_with("http://") {
            return trimmed.to_string();
        }
    }
    let relay = effective_relay_url(config, override_url);
    http_base_from_relay(&relay)
        .map(|base| format!("{base}/updates"))
        .unwrap_or_else(|| "https://pc-remote-relay.pc-remote-relay.workers.dev/updates".to_string())
}

fn agent_display_name() -> String {
    let raw = hostname();
    let cleaned: String = raw
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect::<String>()
        .trim()
        .chars()
        .take(64)
        .collect();
    if cleaned.is_empty() {
        "Windows PC".to_string()
    } else {
        cleaned
    }
}

// ------------------------------------------------------------------ tunnel

/// Starts the reconnect loop in the background. Requires a Tokio runtime.
///
/// While Local-only mode is on, the loop waits before touching credentials or
/// the network, and any live relay socket is closed immediately when the mode
/// is switched on from the window.
pub fn spawn(
    state: std::sync::Arc<AppState>,
    online: std::sync::Arc<OnlineStatus>,
    relay_override: Option<String>,
) {
    tokio::spawn(async move {
        let mut net = online.net.subscribe();
        let name = agent_display_name();
        let mut backoff_secs: u64 = 1;
        loop {
            if *net.borrow() {
                online.set_disconnected();
                match net.changed().await {
                    Ok(()) => continue,
                    Err(_) => return,
                }
            }
            let (id, secret) = ensure_credentials(&state).await;
            let mut connected_once = false;
            let blocked = run_session(
                &state,
                &online,
                &id,
                &secret,
                &name,
                relay_override.as_deref(),
                &mut net,
                &mut connected_once,
            )
            .await;
            online.set_disconnected();
            if blocked {
                backoff_secs = 1;
                continue;
            }
            if connected_once {
                backoff_secs = 1;
            }
            tokio::select! {
                _ = tokio::time::sleep(Duration::from_secs(backoff_secs)) => {}
                changed = net.changed() => {
                    if changed.is_err() {
                        return;
                    }
                    if *net.borrow() {
                        backoff_secs = 1;
                        continue;
                    }
                }
            }
            backoff_secs = (backoff_secs * 2).min(MAX_BACKOFF_SECS);
        }
    });
}

/// Runs one relay connection. Returns `true` when it stopped because
/// Local-only mode was switched on (so the caller skips the retry backoff and
/// waits for the user to allow internet again).
#[allow(clippy::too_many_arguments)]
async fn run_session(
    state: &std::sync::Arc<AppState>,
    online: &OnlineStatus,
    id: &str,
    secret: &str,
    name: &str,
    relay_override: Option<&str>,
    net: &mut watch::Receiver<bool>,
    connected_once: &mut bool,
) -> bool {
    if *net.borrow() {
        return true;
    }
    let base = relay_url(state, relay_override).await;
    if *net.borrow() {
        return true;
    }
    let Some(url) = build_agent_url(&base, id, secret, &online.code, name) else {
        eprintln!("Online relay URL is not valid");
        return false;
    };
    let connect = tokio::time::timeout(CONNECT_TIMEOUT, tokio_tungstenite::connect_async(url.as_str()));
    tokio::pin!(connect);
    let ws = loop {
        tokio::select! {
            result = &mut connect => {
                match result {
                    Ok(Ok((ws, _response))) => break ws,
                    Ok(Err(err)) => {
                        eprintln!("Online relay connection failed: {err}");
                        return false;
                    }
                    Err(_) => {
                        eprintln!("Online relay connection timed out");
                        return false;
                    }
                }
            }
            changed = net.changed() => {
                if changed.is_err() {
                    return true;
                }
                if *net.borrow() {
                    return true;
                }
                // Switched back to internet allowed while still connecting.
            }
        }
    };
    if *net.borrow() {
        let (mut sink, _stream) = ws.split();
        let _ = sink.close().await;
        return true;
    }
    *connected_once = true;
    let (mut sink, mut stream) = ws.split();
    let (out_tx, mut out_rx) = mpsc::unbounded_channel::<Message>();
    let loop_tx = out_tx.clone();

    let mut ping_timer = interval(PING_EVERY);
    ping_timer.tick().await;
    let mut ping_sent: Option<Instant> = None;
    let mut blocked = false;

    loop {
        tokio::select! {
            incoming = stream.next() => {
                match incoming {
                    Some(Ok(Message::Text(text))) => {
                        ping_sent = None;
                        handle_relay_message(state, online, text.as_str(), &out_tx).await;
                    }
                    Some(Ok(Message::Ping(payload))) => {
                        ping_sent = None;
                        if loop_tx.send(Message::Pong(payload)).is_err() {
                            break;
                        }
                    }
                    Some(Ok(Message::Pong(_))) => {
                        ping_sent = None;
                    }
                    Some(Ok(Message::Close(frame))) => {
                        if let Some(frame) = frame {
                            eprintln!("Online relay closed the connection: {} {}", frame.code, frame.reason);
                        }
                        break;
                    }
                    Some(Ok(_)) => {}
                    Some(Err(err)) => {
                        eprintln!("Online relay read error: {err}");
                        break;
                    }
                    None => break,
                }
            }
            outgoing = out_rx.recv() => {
                let Some(message) = outgoing else { break };
                if let Err(err) = sink.send(message).await {
                    eprintln!("Online relay write error: {err}");
                    break;
                }
            }
            _ = ping_timer.tick() => {
                if let Some(sent_at) = ping_sent {
                    if sent_at.elapsed() >= PONG_TIMEOUT {
                        eprintln!("Online relay stopped answering");
                        break;
                    }
                    continue;
                }
                if let Err(err) = sink.send(Message::Ping(Vec::new())).await {
                    eprintln!("Online relay ping error: {err}");
                    break;
                }
                ping_sent = Some(Instant::now());
            }
            changed = net.changed() => {
                if changed.is_err() {
                    blocked = *net.borrow();
                    break;
                }
                if *net.borrow() {
                    blocked = true;
                    break;
                }
            }
        }
    }
    let _ = sink.close().await;
    blocked
}

async fn handle_relay_message(
    state: &std::sync::Arc<AppState>,
    online: &OnlineStatus,
    text: &str,
    out_tx: &mpsc::UnboundedSender<Message>,
) {
    let Ok(message) = serde_json::from_str::<Value>(text) else {
        return;
    };
    match message.get("type").and_then(Value::as_str) {
        Some("state") => {
            let linked = message.get("linked").and_then(Value::as_bool).unwrap_or(false);
            let username = message
                .get("username")
                .and_then(Value::as_str)
                .map(str::to_string);
            online.update(true, linked, username);
        }
        Some("linked") => {
            let username = message
                .get("username")
                .and_then(Value::as_str)
                .map(str::to_string);
            online.set_linked(true, username);
        }
        Some("unlinked") => {
            online.set_linked(false, None);
        }
        Some("req") => {
            let Some(id) = message.get("id").and_then(Value::as_str).map(str::to_string) else {
                return;
            };
            let action = message
                .get("action")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let args = message.get("args").cloned().unwrap_or(Value::Null);
            let state = state.clone();
            let out_tx = out_tx.clone();
            tokio::spawn(async move {
                let reply = handle_request(&state, &action, &args).await;
                let payload = match reply {
                    Ok(data) => json!({ "type": "res", "id": id, "ok": true, "data": data }),
                    Err((code, detail)) => {
                        json!({ "type": "res", "id": id, "ok": false, "code": code, "error": detail })
                    }
                };
                if let Ok(serialized) = serde_json::to_string(&payload) {
                    let _ = out_tx.send(Message::Text(serialized));
                }
            });
        }
        _ => {}
    }
}

// ---------------------------------------------------------------- requests

type Reply = Result<Value, (&'static str, String)>;

fn fail(code: &'static str, detail: impl Into<String>) -> Reply {
    Err((code, detail.into()))
}

fn op_error(exc: OperationError) -> Reply {
    let code = match exc.status {
        404 => "not_found",
        403 if exc.detail.starts_with("Cannot close process") => "protected",
        403 => "access",
        _ => "error",
    };
    Err((code, exc.detail))
}

async fn handle_request(state: &std::sync::Arc<AppState>, action: &str, args: &Value) -> Reply {
    match action {
        "status" => match tokio::task::spawn_blocking(|| {
            let mut info = get_system_info();
            if let Ok(top) = list_processes("cpu", "", 1) {
                if let Some(process) = top["processes"].get(0) {
                    info["top_cpu"] = process.clone();
                }
            }
            if let Ok(top) = list_processes("memory", "", 1) {
                if let Some(process) = top["processes"].get(0) {
                    info["top_memory"] = process.clone();
                }
            }
            info["disks"] = json!(get_disks());
            info["network"] = crate::netinfo::network_info();
            info["updated_at"] = json!(std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs_f64())
                .unwrap_or(0.0));
            info
        })
        .await
        {
            Ok(info) => Ok(info),
            Err(_) => fail("error", "Could not read system information"),
        },
        "disks" => match tokio::task::spawn_blocking(get_disks).await {
            Ok(disks) => Ok(json!({ "disks": disks })),
            Err(_) => fail("error", "Could not read disks"),
        },
        "processes" => {
            let sort = args
                .get("sort")
                .and_then(Value::as_str)
                .unwrap_or("cpu")
                .to_string();
            let limit = args
                .get("limit")
                .and_then(Value::as_u64)
                .unwrap_or(10)
                .clamp(1, MAX_ONLINE_PROCESSES) as usize;
            let offset = args
                .get("offset")
                .and_then(Value::as_u64)
                .unwrap_or(0)
                .min(1_000_000) as usize;
            match tokio::task::spawn_blocking(move || {
                list_processes_page(&sort, "", limit, offset)
            })
            .await
            {
                Ok(Ok(list)) => Ok(list),
                Ok(Err(exc)) => op_error(exc),
                Err(_) => fail("error", "Could not list processes"),
            }
        }
        "kill" => {
            let Some(pid) = args.get("pid").and_then(Value::as_i64) else {
                return fail("error", "pid must be an integer");
            };
            if pid <= 0 || pid > i32::MAX as i64 {
                return fail("not_found", "Process not found");
            }
            let dry_run = state.dry_run;
            match tokio::task::spawn_blocking(move || kill_process(pid as i32, dry_run)).await {
                Ok(Ok(body)) => Ok(body),
                Ok(Err(exc)) => op_error(exc),
                Err(_) => fail("error", "Could not close process"),
            }
        }
        "power" => {
            let action = args
                .get("action")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_lowercase();
            if !POWER_ACTIONS.contains(&action.as_str()) {
                return fail("error", "Unknown power action");
            }
            let dry_run = state.dry_run;
            match tokio::task::spawn_blocking(move || power_action(&action, dry_run)).await {
                Ok(Ok(body)) => Ok(body),
                Ok(Err(exc)) => op_error(exc),
                Err(_) => fail("error", "Power action failed"),
            }
        }
        "term" => {
            let shell = match args.get("shell").and_then(Value::as_str) {
                Some("powershell") => ShellKind::PowerShell,
                Some("cmd") => ShellKind::Cmd,
                _ => return fail("error", "shell must be 'powershell' or 'cmd'"),
            };
            let Some(command) = args.get("command").and_then(Value::as_str) else {
                return fail("error", "command must be a string");
            };
            let command = command.trim().to_string();
            if command.is_empty() {
                return fail("error", "command must not be empty");
            }
            if command.chars().count() > MAX_COMMAND_CHARS {
                return fail("error", "command is too long");
            }
            if state.dry_run {
                return Ok(json!({
                    "output": "Dry-run mode: the command was not executed.",
                    "running": false,
                    "alive": true,
                    "truncated": false,
                    "exit_code": null,
                    "timed_out": false,
                    "cancelled": false,
                }));
            }
            match state.terminal.exec(shell, command) {
                Ok(()) => {}
                Err(TerminalError::Busy) => {
                    return fail(
                        "busy",
                        format!("{} is still running a command", shell.display_name()),
                    )
                }
                Err(TerminalError::Unavailable) => {
                    return fail(
                        "error",
                        format!("{} session is not available", shell.display_name()),
                    )
                }
            }
            Ok(run_term_poll(state, shell).await)
        }
        "term_cancel" => {
            let target = args.get("shell").and_then(Value::as_str).unwrap_or("all");
            let stopped = match target {
                "powershell" => state.terminal.cancel(ShellKind::PowerShell),
                "cmd" => state.terminal.cancel(ShellKind::Cmd),
                "all" => {
                    let ps = state.terminal.cancel(ShellKind::PowerShell);
                    let cmd = state.terminal.cancel(ShellKind::Cmd);
                    ps || cmd
                }
                _ => return fail("error", "shell must be 'powershell', 'cmd' or 'all'"),
            };
            Ok(json!({ "stopped": stopped }))
        }
        "screenshot" => {
            let monitor = args.get("monitor").and_then(Value::as_u64).map(|v| v as usize);
            let monitors = crate::screen::list_monitors();
            if monitor.is_none() && monitors.len() > 1 {
                let list: Vec<Value> = monitors
                    .iter()
                    .enumerate()
                    .map(|(index, m)| {
                        json!({
                            "index": index,
                            "width": m.width,
                            "height": m.height,
                            "primary": m.primary,
                        })
                    })
                    .collect();
                return Ok(json!({ "choose_monitor": true, "monitors": list }));
            }
            if let Some(index) = monitor {
                if index >= monitors.len() {
                    // Stale choice (monitor was unplugged); relay reports failure.
                    return Ok(json!({}));
                }
            }
            match state.capturer.grab_monitor(monitor).await {
                Some(bytes) => {
                    let (max_width, _) = state.capturer.settings();
                    let native = match monitor {
                        Some(index) => monitors.get(index).map(|m| (m.width, m.height)),
                        None => monitors
                            .iter()
                            .find(|m| m.primary)
                            .or_else(|| monitors.first())
                            .map(|m| (m.width, m.height))
                            .or_else(crate::screen::screen_size),
                    }
                    .unwrap_or((max_width, 0));
                    let (sw, sh) = native;
                    let (width, height) = if sw > max_width {
                        let scaled = ((sh as f64 * max_width as f64 / sw as f64).round() as i32).max(1);
                        (max_width, scaled)
                    } else {
                        (sw, sh)
                    };
                    let mut out = json!({
                        "image": STANDARD.encode(bytes),
                        "width": width,
                        "height": height,
                    });
                    if monitor.is_some() || monitors.len() > 1 {
                        out["monitor_index"] = json!(monitor.unwrap_or(0));
                        out["monitor_count"] = json!(monitors.len());
                    }
                    Ok(out)
                }
                None => fail("error", "Could not take a screenshot"),
            }
        }
        other => fail("error", format!("Unknown action: {other}")),
    }
}

/// Polls the terminal until the command finishes or online replies would take
/// too long, returning the combined output and final state.
async fn run_term_poll(state: &AppState, shell: ShellKind) -> Value {
    let started = Instant::now();
    let mut offset = 0u64;
    let mut output = String::new();
    let chunk = loop {
        let Some(chunk) = state.terminal.poll(shell, offset) else {
            return json!({
                "output": output,
                "running": false,
                "alive": false,
                "truncated": false,
                "exit_code": null,
                "timed_out": false,
                "cancelled": false,
                "message": "Terminal session is not available",
            });
        };
        output.push_str(&chunk.output);
        offset = chunk.next;
        if !chunk.running {
            // One final read picks up anything written alongside the finish.
            if let Some(tail) = state.terminal.poll(shell, offset) {
                output.push_str(&tail.output);
                break tail;
            }
            break chunk;
        }
        if started.elapsed() >= TERM_WAIT {
            break chunk;
        }
        tokio::time::sleep(TERM_POLL).await;
    };
    json!({
        "output": output,
        "running": chunk.running,
        "alive": chunk.alive,
        "truncated": chunk.truncated,
        "exit_code": chunk.exit_code,
        "timed_out": chunk.timed_out,
        "cancelled": chunk.cancelled,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::ConfigStore;

    #[tokio::test]
    async fn local_only_keeps_the_relay_offline_until_allowed() {
        let dir = std::env::temp_dir().join(format!(
            "pc-remote-relay-guard-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let store = ConfigStore::new(Some(dir.join("config.json")));
        let mut config = AgentConfig::default();
        config.online_id = Some("0123456789abcdef0123456789abcdef".to_string());
        config.online_secret = Some("abcdefghijklmnopqrstuvwxyz0123456789ABCDEF".to_string());
        let state = std::sync::Arc::new(AppState::new(store, config, true));

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let net = NetMode::new(true);
        let status = std::sync::Arc::new(OnlineStatus::new("12345678".to_string(), net.clone()));
        spawn(state, status.clone(), Some(format!("ws://{addr}")));

        // Local-only from the start: the relay endpoint must not be contacted.
        assert!(
            tokio::time::timeout(Duration::from_millis(300), listener.accept())
                .await
                .is_err(),
            "relay was contacted while Local-only mode was on"
        );
        assert!(!status.snapshot().connected && status.snapshot().local_only);

        // Allowing internet lets the tunnel connect.
        net.set_local_only(false);
        let (stream, _) = tokio::time::timeout(Duration::from_secs(3), listener.accept())
            .await
            .expect("relay did not connect after internet was allowed")
            .unwrap();
        let mut ws = tokio_tungstenite::accept_async(stream).await.unwrap();

        // Turning Local-only back on must close the live socket immediately.
        net.set_local_only(true);
        let closed = tokio::time::timeout(Duration::from_secs(3), async {
            loop {
                match ws.next().await {
                    None | Some(Ok(Message::Close(_))) | Some(Err(_)) => break true,
                    Some(Ok(_)) => continue,
                }
            }
        })
        .await
        .unwrap_or(false);
        assert!(closed, "relay socket stayed open after Local-only was turned on");

        // And no reconnect may be attempted while it stays on.
        assert!(
            tokio::time::timeout(Duration::from_millis(300), listener.accept())
                .await
                .is_err(),
            "relay reconnected while Local-only mode was on"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn pairing_code_is_eight_digits() {
        for _ in 0..50 {
            let code = new_pairing_code();
            assert_eq!(code.len(), 8);
            assert!(code.bytes().all(|b| b.is_ascii_digit()));
        }
    }

    #[test]
    fn generated_credentials_match_relay_rules() {
        for _ in 0..20 {
            let id = new_agent_id();
            let secret = new_agent_secret();
            assert!(valid_agent_id(&id) && id.len() == 32);
            assert!(valid_agent_secret(&secret));
        }
        assert!(!valid_agent_id("short"));
        assert!(!valid_agent_secret("has spaces in it and is long enough"));
    }

    #[test]
    fn relay_base_is_normalised_to_websocket_scheme() {
        assert_eq!(
            normalize_ws_base("https://relay.example.workers.dev/").as_deref(),
            Some("wss://relay.example.workers.dev")
        );
        assert_eq!(
            normalize_ws_base("http://127.0.0.1:8787").as_deref(),
            Some("ws://127.0.0.1:8787")
        );
        assert_eq!(
            normalize_ws_base("wss://relay.example").as_deref(),
            Some("wss://relay.example")
        );
        assert_eq!(normalize_ws_base("ftp://nope"), None);
        assert_eq!(normalize_ws_base("  "), None);
    }

    #[test]
    fn agent_url_encodes_query_values() {
        let url = build_agent_url(
            "https://relay.example.workers.dev/",
            "0123456789abcdef",
            "abc_DEF-123",
            "01234567",
            "My PC & Co",
        )
        .unwrap();
        assert_eq!(
            url,
            "wss://relay.example.workers.dev/agent/ws?id=0123456789abcdef&secret=abc_DEF-123&code=01234567&name=My%20PC%20%26%20Co"
        );
    }

    #[test]
    fn operation_errors_map_to_bot_codes() {
        assert_eq!(
            op_error(OperationError::new(404, "Process not found")).unwrap_err().0,
            "not_found"
        );
        assert_eq!(
            op_error(OperationError::new(403, "Cannot close process: system")).unwrap_err().0,
            "protected"
        );
        assert_eq!(
            op_error(OperationError::new(403, "Access denied")).unwrap_err().0,
            "access"
        );
        assert_eq!(op_error(OperationError::new(500, "boom")).unwrap_err().0, "error");
    }

    #[test]
    fn relay_choice_prefers_override_then_env_then_config_then_default() {
        let mut config = AgentConfig::default();
        config.relay_url = Some("wss://configured.example".to_string());
        assert_eq!(
            resolve_relay_url(&config, Some("https://override.example/"), Some("wss://env.example")),
            "https://override.example/"
        );
        assert_eq!(
            resolve_relay_url(&config, Some("bad url"), Some("wss://env.example")),
            "wss://env.example"
        );
        assert_eq!(
            resolve_relay_url(&config, None, Some("nope")),
            "wss://configured.example"
        );
        let blank = AgentConfig::default();
        assert_eq!(resolve_relay_url(&blank, None, None), DEFAULT_RELAY_URL);
    }

    #[test]
    fn update_base_follows_the_relay_host() {
        assert_eq!(
            http_base_from_relay("wss://relay.example.workers.dev").as_deref(),
            Some("https://relay.example.workers.dev")
        );
        assert_eq!(
            http_base_from_relay("https://relay.example/").as_deref(),
            Some("https://relay.example")
        );
        assert_eq!(
            http_base_from_relay("ws://127.0.0.1:8787").as_deref(),
            Some("http://127.0.0.1:8787")
        );
        assert_eq!(http_base_from_relay("wss://"), None);
        assert_eq!(http_base_from_relay("ftp://relay.example"), None);
        assert_eq!(
            http_base_from_relay(DEFAULT_RELAY_URL).map(|base| format!("{base}/updates")),
            Some("https://pc-remote-relay.pc-remote-relay.workers.dev/updates".to_string())
        );
    }

    #[test]
    fn online_status_tracks_link_state() {
        let status = OnlineStatus::new("12345678".to_string(), NetMode::new(false));
        let initial = status.snapshot();
        assert!(!initial.connected && !initial.linked && initial.code == "12345678");
        assert!(!initial.local_only);
        status.update(true, false, None);
        assert!(status.snapshot().connected && !status.snapshot().linked);
        status.set_linked(true, Some("@someone".to_string()));
        let snap = status.snapshot();
        assert!(snap.linked && snap.username.as_deref() == Some("@someone"));
        status.set_linked(false, None);
        assert!(!status.snapshot().linked && status.snapshot().username.is_none());
        status.set_disconnected();
        assert!(!status.snapshot().connected);
    }

    #[test]
    fn local_only_hides_online_state_and_unblock_reconnects_cleanly() {
        let net = NetMode::new(false);
        let status = OnlineStatus::new("12345678".to_string(), net.clone());
        status.update(true, true, Some("@someone".to_string()));
        assert!(status.snapshot().connected);

        status.set_local_only(true);
        let snap = status.snapshot();
        assert!(snap.local_only && net.local_only());
        assert!(!snap.connected && !snap.linked && snap.username.is_none());
        assert_eq!(snap.code, "12345678");

        status.set_local_only(false);
        assert!(!net.local_only());
        let snap = status.snapshot();
        assert!(!snap.local_only && !snap.connected && !snap.linked);
    }
}
