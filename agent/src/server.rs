//! HTTP + WebSocket server (axum). Mirrors the REST contract of the original
//! Python agent so the existing Android app works unchanged.

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use axum::body::Bytes;
use axum::extract::ws::{CloseFrame, Message, WebSocket, WebSocketUpgrade};
use axum::extract::{ConnectInfo, Path, Query, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use serde_json::{json, Value};
use tokio::sync::RwLock;
use tokio::time::{interval, interval_at, Instant, MissedTickBehavior};

use crate::config::{verify_secret, verify_token, AgentConfig, ConfigStore};
use crate::input::RemoteController;
use crate::screen::ScreenCapturer;
use crate::security::LoginThrottle;
use crate::system_ops::{
    get_disks, get_system_info, hostname, kill_process, list_processes, power_action, OperationError,
    DEFAULT_PROCESS_LIMIT, MAX_PROCESS_LIMIT, POWER_ACTIONS,
};
use crate::terminal::{ShellKind, TerminalError, TerminalManager, MAX_COMMAND_CHARS};

pub const APP_NAME: &str = "PC Remote Agent";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Per-client login failure limit, lockout seconds and failure reset window.
pub const LOGIN_MAX_ATTEMPTS: u32 = 5;
pub const LOGIN_LOCK_SECONDS: f64 = 30.0;
pub const LOGIN_RESET_SECONDS: f64 = 600.0;

/// WebSocket ping period (keeps NAT mappings and idle connections alive).
const WS_PING_INTERVAL: Duration = Duration::from_secs(20);

pub struct AppState {
    pub store: ConfigStore,
    pub config: RwLock<AgentConfig>,
    pub dry_run: bool,
    pub controller: Arc<RemoteController>,
    pub capturer: Arc<ScreenCapturer>,
    pub throttle: LoginThrottle,
    /// Number of phones currently streaming the screen (shown in the GUI).
    pub clients: Arc<AtomicUsize>,
    /// Persistent PowerShell / CMD sessions for the terminal page.
    pub terminal: TerminalManager,
}

impl AppState {
    pub fn new(store: ConfigStore, config: AgentConfig, dry_run: bool) -> Self {
        let capturer = ScreenCapturer::new(config.max_width, config.jpeg_quality);
        Self {
            store,
            config: RwLock::new(config),
            dry_run,
            controller: Arc::new(RemoteController::new(dry_run)),
            capturer: Arc::new(capturer),
            throttle: LoginThrottle::new(LOGIN_MAX_ATTEMPTS, LOGIN_LOCK_SECONDS, LOGIN_RESET_SECONDS),
            clients: Arc::new(AtomicUsize::new(0)),
            terminal: TerminalManager::new(),
        }
    }
}

/// Decrements the connected-client counter when a streaming socket ends.
pub struct ClientGuard(Arc<AtomicUsize>);

impl Drop for ClientGuard {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

impl AppState {
    pub fn track_client(self: &Arc<Self>) -> ClientGuard {
        self.clients.fetch_add(1, Ordering::SeqCst);
        ClientGuard(self.clients.clone())
    }
}

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/", get(root))
        .route("/api/ping", get(ping))
        .route("/api/login", post(login))
        .route("/api/system", get(api_system))
        .route("/api/disks", get(api_disks))
        .route("/api/processes", get(api_processes))
        .route("/api/processes/{pid}/kill", post(api_kill_process))
        .route("/api/power", post(api_power))
        .route("/api/terminal/exec", post(api_terminal_exec))
        .route("/api/terminal/poll", get(api_terminal_poll))
        .route("/api/terminal/cancel", post(api_terminal_cancel))
        .route("/ws/screen", get(screen_socket))
        .with_state(state)
}

// ------------------------------------------------------------------ helpers

fn error(status: StatusCode, detail: impl Into<String>) -> Response {
    (status, Json(json!({ "detail": detail.into() }))).into_response()
}

fn operation_error(exc: OperationError) -> Response {
    error(
        StatusCode::from_u16(exc.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
        exc.detail,
    )
}

async fn authorized(state: &AppState, headers: &HeaderMap) -> Result<(), Response> {
    let token = headers
        .get("x-auth-token")
        .and_then(|value| value.to_str().ok());
    let config = state.config.read().await;
    if verify_token(&config, token) {
        Ok(())
    } else {
        Err(error(
            StatusCode::UNAUTHORIZED,
            "Invalid or expired session. Please sign in again.",
        ))
    }
}

fn parse_pin_payload(body: &Bytes) -> Result<String, Response> {
    let payload: Value = serde_json::from_slice(body)
        .map_err(|_| error(StatusCode::UNPROCESSABLE_ENTITY, "Invalid JSON body"))?;
    match payload.get("pin").and_then(Value::as_str) {
        Some(pin) if !pin.is_empty() && pin.chars().count() <= 64 => Ok(pin.to_string()),
        _ => Err(error(
            StatusCode::UNPROCESSABLE_ENTITY,
            "pin must be a string between 1 and 64 characters",
        )),
    }
}

// ------------------------------------------------------------- public API

async fn root() -> Response {
    (
        StatusCode::OK,
        [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
        format!("{APP_NAME} {APP_VERSION} is running. Use the PC Remote Android app to connect."),
    )
        .into_response()
}

async fn ping() -> Json<Value> {
    Json(json!({ "app": APP_NAME, "version": APP_VERSION, "status": "ok" }))
}

async fn login(
    State(state): State<Arc<AppState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    body: Bytes,
) -> Response {
    let raw_pin = match parse_pin_payload(&body) {
        Ok(pin) => pin,
        Err(response) => return response,
    };
    let client = peer.ip().to_string();

    let wait = state.throttle.retry_after(&client);
    if wait > 0.0 {
        let seconds = wait.ceil().max(1.0) as u64;
        let mut response = error(
            StatusCode::TOO_MANY_REQUESTS,
            format!("Too many attempts. Try again in {seconds} seconds."),
        );
        if let Ok(value) = HeaderValue::from_str(&seconds.to_string()) {
            response.headers_mut().insert("retry-after", value);
        }
        return response;
    }

    let pin = raw_pin.trim().to_string();
    let mut config = state.config.write().await;
    if !verify_secret(&pin, &config.pin_hash) {
        drop(config);
        state.throttle.record_failure(&client);
        return error(StatusCode::UNAUTHORIZED, "Incorrect PIN");
    }
    state.throttle.record_success(&client);
    match state.store.issue_token(&mut config) {
        Ok(token) => (
            StatusCode::OK,
            Json(json!({
                "token": token,
                "hostname": hostname(),
                "version": APP_VERSION,
            })),
        )
            .into_response(),
        Err(err) => error(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Could not save session token: {err}"),
        ),
    }
}

// -------------------------------------------------------- authenticated API

async fn api_system(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    if let Err(response) = authorized(&state, &headers).await {
        return response;
    }
    match tokio::task::spawn_blocking(get_system_info).await {
        Ok(info) => Json(info).into_response(),
        Err(_) => error(StatusCode::INTERNAL_SERVER_ERROR, "Could not read system information"),
    }
}

async fn api_disks(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    if let Err(response) = authorized(&state, &headers).await {
        return response;
    }
    match tokio::task::spawn_blocking(get_disks).await {
        Ok(disks) => Json(json!({ "disks": disks })).into_response(),
        Err(_) => error(StatusCode::INTERNAL_SERVER_ERROR, "Could not read disks"),
    }
}

#[derive(Debug, Default, Deserialize)]
struct ProcessParams {
    sort: Option<String>,
    query: Option<String>,
    limit: Option<String>,
}

async fn api_processes(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(params): Query<ProcessParams>,
) -> Response {
    if let Err(response) = authorized(&state, &headers).await {
        return response;
    }

    let sort = params.sort.unwrap_or_else(|| "cpu".to_string());
    let query = params.query.unwrap_or_default();
    if query.chars().count() > 64 {
        return error(
            StatusCode::UNPROCESSABLE_ENTITY,
            "query must be at most 64 characters",
        );
    }
    let limit = match params.limit.as_deref() {
        None => DEFAULT_PROCESS_LIMIT,
        Some(raw) => match raw.trim().parse::<i64>() {
            Ok(value) if (1..=MAX_PROCESS_LIMIT as i64).contains(&value) => value as usize,
            _ => {
                return error(
                    StatusCode::UNPROCESSABLE_ENTITY,
                    format!("limit must be between 1 and {MAX_PROCESS_LIMIT}"),
                )
            }
        },
    };

    match tokio::task::spawn_blocking(move || list_processes(&sort, &query, limit)).await {
        Ok(Ok(result)) => Json(result).into_response(),
        Ok(Err(exc)) => operation_error(exc),
        Err(_) => error(StatusCode::INTERNAL_SERVER_ERROR, "Could not list processes"),
    }
}

async fn api_kill_process(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(pid_raw): Path<String>,
) -> Response {
    if let Err(response) = authorized(&state, &headers).await {
        return response;
    }
    let pid = match pid_raw.trim().parse::<i64>() {
        Ok(value) => value,
        Err(_) => return error(StatusCode::UNPROCESSABLE_ENTITY, "pid must be an integer"),
    };
    let dry_run = state.dry_run;
    let result = tokio::task::spawn_blocking(move || {
        if pid <= 0 || pid > i32::MAX as i64 {
            return Err(OperationError::new(404, "Process not found"));
        }
        kill_process(pid as i32, dry_run)
    })
    .await;
    match result {
        Ok(Ok(body)) => Json(body).into_response(),
        Ok(Err(exc)) => operation_error(exc),
        Err(_) => error(StatusCode::INTERNAL_SERVER_ERROR, "Could not close process"),
    }
}

async fn api_power(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if let Err(response) = authorized(&state, &headers).await {
        return response;
    }
    let payload: Value = match serde_json::from_slice(&body) {
        Ok(value) => value,
        Err(_) => return error(StatusCode::UNPROCESSABLE_ENTITY, "Invalid JSON body"),
    };
    let action = match payload.get("action").and_then(Value::as_str) {
        Some(text) => text.trim().to_lowercase(),
        None => {
            return error(
                StatusCode::UNPROCESSABLE_ENTITY,
                "action must be a string",
            )
        }
    };
    if !POWER_ACTIONS.contains(&action.as_str()) {
        return error(
            StatusCode::BAD_REQUEST,
            "action must be shutdown, restart, lock or cancel",
        );
    }

    let dry_run = state.dry_run;
    let result = tokio::task::spawn_blocking(move || power_action(&action, dry_run)).await;
    match result {
        Ok(Ok(body)) => Json(body).into_response(),
        Ok(Err(exc)) => operation_error(exc),
        Err(_) => error(StatusCode::INTERNAL_SERVER_ERROR, "Power action failed"),
    }
}

// ---------------------------------------------------------------- terminal

fn invalid_shell() -> Response {
    error(
        StatusCode::UNPROCESSABLE_ENTITY,
        "shell must be 'powershell' or 'cmd'",
    )
}

async fn api_terminal_exec(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if let Err(response) = authorized(&state, &headers).await {
        return response;
    }
    let payload: Value = match serde_json::from_slice(&body) {
        Ok(value) => value,
        Err(_) => return error(StatusCode::UNPROCESSABLE_ENTITY, "Invalid JSON body"),
    };
    let Some(shell) = payload
        .get("shell")
        .and_then(Value::as_str)
        .and_then(ShellKind::parse)
    else {
        return invalid_shell();
    };
    let Some(command) = payload.get("command").and_then(Value::as_str) else {
        return error(StatusCode::UNPROCESSABLE_ENTITY, "command must be a string");
    };
    if command.trim().is_empty() {
        return error(StatusCode::UNPROCESSABLE_ENTITY, "command must not be empty");
    }
    if command.chars().count() > MAX_COMMAND_CHARS {
        return error(
            StatusCode::UNPROCESSABLE_ENTITY,
            format!("command must be at most {MAX_COMMAND_CHARS} characters"),
        );
    }

    if state.dry_run {
        return Json(json!({
            "ok": true,
            "shell": shell.as_str(),
            "running": false,
            "dry_run": true,
            "message": "Dry-run mode: the command was not executed.",
        }))
        .into_response();
    }

    match state.terminal.exec(shell, command.to_string()) {
        Ok(()) => Json(json!({
            "ok": true,
            "shell": shell.as_str(),
            "running": true,
            "dry_run": false,
        }))
        .into_response(),
        Err(TerminalError::Busy) => error(
            StatusCode::CONFLICT,
            format!("{} is still running a command", shell.display_name()),
        ),
        Err(TerminalError::Unavailable) => error(
            StatusCode::SERVICE_UNAVAILABLE,
            format!("{} session is not available", shell.display_name()),
        ),
    }
}

#[derive(Debug, Default, Deserialize)]
struct TerminalPollParams {
    shell: Option<String>,
    offset: Option<String>,
}

async fn api_terminal_poll(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(params): Query<TerminalPollParams>,
) -> Response {
    if let Err(response) = authorized(&state, &headers).await {
        return response;
    }
    let Some(shell) = params.shell.as_deref().and_then(ShellKind::parse) else {
        return invalid_shell();
    };
    let offset = match params.offset.as_deref() {
        None => 0u64,
        Some(raw) => match raw.trim().parse::<u64>() {
            Ok(value) => value,
            Err(_) => {
                return error(
                    StatusCode::UNPROCESSABLE_ENTITY,
                    "offset must be a non-negative integer",
                )
            }
        },
    };

    if state.dry_run {
        return Json(json!({
            "shell": shell.as_str(),
            "output": "",
            "next": 0,
            "running": false,
            "alive": false,
            "truncated": false,
            "exit_code": null,
            "timed_out": false,
            "cancelled": false,
            "message": null,
            "dry_run": true,
        }))
        .into_response();
    }

    let Some(chunk) = state.terminal.poll(shell, offset) else {
        return error(
            StatusCode::SERVICE_UNAVAILABLE,
            format!("{} session is not available", shell.display_name()),
        );
    };
    Json(json!({
        "shell": shell.as_str(),
        "output": chunk.output,
        "next": chunk.next,
        "running": chunk.running,
        "alive": chunk.alive,
        "truncated": chunk.truncated,
        "exit_code": chunk.exit_code,
        "timed_out": chunk.timed_out,
        "cancelled": chunk.cancelled,
        "message": chunk.message,
        "dry_run": false,
    }))
    .into_response()
}

async fn api_terminal_cancel(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if let Err(response) = authorized(&state, &headers).await {
        return response;
    }
    let payload: Value = if body.is_empty() {
        Value::Null
    } else {
        match serde_json::from_slice(&body) {
            Ok(value) => value,
            Err(_) => return error(StatusCode::UNPROCESSABLE_ENTITY, "Invalid JSON body"),
        }
    };
    let Some(shell) = payload
        .get("shell")
        .and_then(Value::as_str)
        .and_then(ShellKind::parse)
    else {
        return invalid_shell();
    };
    if state.dry_run {
        return Json(json!({
            "ok": true,
            "shell": shell.as_str(),
            "cancelled": false,
            "dry_run": true,
        }))
        .into_response();
    }
    let cancelled = state.terminal.cancel(shell);
    Json(json!({
        "ok": true,
        "shell": shell.as_str(),
        "cancelled": cancelled,
        "dry_run": false,
    }))
    .into_response()
}

// ------------------------------------------------------------ remote screen

async fn screen_socket(
    ws: WebSocketUpgrade,
    State(state): State<Arc<AppState>>,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    let token = params.get("token").cloned();
    let valid = {
        let config = state.config.read().await;
        verify_token(&config, token.as_deref())
    };
    ws.on_upgrade(move |socket| handle_socket(socket, state, valid))
}

/// Frame rate for the stream, clamped to the supported range.
fn effective_fps(config: &AgentConfig) -> f64 {
    if config.fps.is_finite() {
        config.fps.clamp(1.0, 20.0)
    } else {
        10.0
    }
}

fn frame_interval(fps: f64) -> Duration {
    Duration::from_secs_f64(1.0 / fps)
}

async fn handle_socket(socket: WebSocket, state: Arc<AppState>, valid: bool) {
    if !valid {
        reject_socket(socket).await;
        return;
    }
    let _client = state.track_client();

    let mut fps = {
        let config = state.config.read().await;
        effective_fps(&config)
    };

    let (mut sender, mut receiver) = socket.split();

    // Input runs on its own thread so blocking Win32 calls (clipboard retries,
    // double-click delays, ...) never stall frame streaming for other clients.
    let (command_tx, mut command_rx) = tokio::sync::mpsc::unbounded_channel::<Value>();
    let controller = state.controller.clone();
    let worker = std::thread::Builder::new()
        .name("input-worker".to_string())
        .spawn(move || {
            while let Some(command) = command_rx.blocking_recv() {
                let _ = controller.execute(&command);
            }
        });

    let mut frame_timer = interval(frame_interval(fps));
    frame_timer.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let mut ping_timer = interval(WS_PING_INTERVAL);
    ping_timer.set_missed_tick_behavior(MissedTickBehavior::Delay);
    // The first tick of an interval fires immediately; skip it for pings.
    ping_timer.tick().await;

    loop {
        tokio::select! {
            _ = frame_timer.tick() => {
                // The desktop window can change the frame rate while a phone
                // is already streaming; pick the new value up on the fly.
                let new_fps = {
                    let config = state.config.read().await;
                    effective_fps(&config)
                };
                if (new_fps - fps).abs() > 0.001 {
                    fps = new_fps;
                    let period = frame_interval(fps);
                    frame_timer = interval_at(Instant::now() + period, period);
                    frame_timer.set_missed_tick_behavior(MissedTickBehavior::Delay);
                }
                if let Some(jpeg) = state.capturer.grab().await {
                    if sender.send(Message::Binary(jpeg.into())).await.is_err() {
                        break;
                    }
                }
            }
            incoming = receiver.next() => {
                match incoming {
                    Some(Ok(Message::Text(text))) => {
                        if let Ok(command) = serde_json::from_str::<Value>(text.as_str()) {
                            let _ = command_tx.send(command);
                        }
                    }
                    Some(Ok(Message::Close(_))) | None => {
                        // Echo the normal closure and finish the handshake.
                        let _ = sender
                            .send(Message::Close(Some(CloseFrame {
                                code: 1000,
                                reason: "".into(),
                            })))
                            .await;
                        break;
                    }
                    // Pings are answered with pongs automatically by the
                    // WebSocket layer; binary frames and pongs are ignored.
                    Some(Ok(_)) => {}
                    Some(Err(_)) => break,
                }
            }
            _ = ping_timer.tick() => {
                if sender.send(Message::Ping(Bytes::new())).await.is_err() {
                    break;
                }
            }
        }
    }

    drop(command_tx);
    let _ = sender.close().await;
    if let Some(worker) = worker.ok() {
        // The input worker exits as soon as the command channel is closed.
        let _ = worker;
    }
}

/// Accepts the upgrade and immediately closes with 4401 (like the Python agent).
async fn reject_socket(mut socket: WebSocket) {
    let frame = CloseFrame {
        code: 4401,
        reason: "unauthorized".into(),
    };
    if socket.send(Message::Close(Some(frame))).await.is_err() {
        return;
    }
    // Flush the close frame and wait briefly for the peer's close reply.
    let _ = tokio::time::timeout(Duration::from_secs(2), async {
        while let Some(Ok(message)) = socket.recv().await {
            if matches!(message, Message::Close(_)) {
                break;
            }
        }
    })
    .await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fps_is_clamped_for_streaming() {
        let mut config = AgentConfig::default();
        config.fps = 0.2;
        assert_eq!(effective_fps(&config), 1.0);
        config.fps = 99.0;
        assert_eq!(effective_fps(&config), 20.0);
        config.fps = f64::NAN;
        assert_eq!(effective_fps(&config), 10.0);
        config.fps = 6.0;
        assert_eq!(effective_fps(&config), 6.0);
        assert_eq!(frame_interval(10.0), Duration::from_millis(100));
    }
}
