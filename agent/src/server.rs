//! HTTP + WebSocket server (axum). Mirrors the REST contract of the original
//! Python agent so the existing Android app works unchanged.

use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use axum::body::{Body, Bytes};
use axum::extract::ws::{CloseFrame, Message, WebSocket, WebSocketUpgrade};
use axum::extract::{ConnectInfo, DefaultBodyLimit, Path, Query, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use serde_json::{json, Value};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::RwLock;
use tokio::time::{interval, interval_at, Instant, MissedTickBehavior};

use crate::config::{verify_secret, verify_token, AgentConfig, ConfigStore};
use crate::files;
use crate::input::{read_clipboard, write_clipboard, RemoteController};
use crate::screen::{list_monitors, ScreenCapturer};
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
        .route(
            "/api/clipboard",
            // Clipboard text is capped at 1 MB before JSON escaping, which can
            // expand it several times; raise axum's default 2 MB body limit so
            // the handler can return the precise 413 message instead.
            get(api_clipboard_get)
                .post(api_clipboard_set)
                .layer(DefaultBodyLimit::max(8 * 1024 * 1024)),
        )
        .route("/api/files/roots", get(api_files_roots))
        .route("/api/files/list", get(api_files_list))
        .route("/api/files/download", get(api_files_download))
        .route("/api/files/upload", post(api_files_upload))
        .route("/api/files/delete", post(api_files_delete))
        .route("/api/files/rename", post(api_files_rename))
        .route("/api/files/mkdir", post(api_files_mkdir))
        .route("/api/monitors", get(api_monitors))
        .route("/api/remote/paste", post(api_remote_paste))
        .route("/api/remote/text", post(api_remote_text))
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

// -------------------------------------------------------------- clipboard sync

/// Largest clipboard payload accepted by `POST /api/clipboard` and returned
/// (truncated on a UTF-8 boundary) by `GET /api/clipboard`.
pub const MAX_CLIPBOARD_BYTES: usize = 1024 * 1024;

/// Largest file accepted by `POST /api/files/upload`.
pub const MAX_UPLOAD_BYTES: u64 = 64 * 1024 * 1024 * 1024;

/// Size of each chunk read from disk while streaming a download.
const DOWNLOAD_CHUNK_BYTES: usize = 64 * 1024;

/// Truncates `text` to at most `max_bytes` without splitting a character.
fn truncate_utf8(text: &str, max_bytes: usize) -> (&str, bool) {
    if text.len() <= max_bytes {
        return (text, false);
    }
    let mut end = max_bytes;
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    (&text[..end], true)
}

async fn api_clipboard_get(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    if let Err(response) = authorized(&state, &headers).await {
        return response;
    }
    match tokio::task::spawn_blocking(read_clipboard).await {
        Ok(Ok(Some(text))) => {
            let (visible, truncated) = truncate_utf8(&text, MAX_CLIPBOARD_BYTES);
            Json(json!({
                "text": visible,
                "length": visible.chars().count(),
                "total_length": text.chars().count(),
                "truncated": truncated,
                "available": true,
            }))
            .into_response()
        }
        Ok(Ok(None)) => Json(json!({
            "text": "",
            "length": 0,
            "total_length": 0,
            "truncated": false,
            "available": false,
        }))
        .into_response(),
        Ok(Err(())) => error(
            StatusCode::SERVICE_UNAVAILABLE,
            "Clipboard is busy. Try again.",
        ),
        Err(_) => error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not read the clipboard",
        ),
    }
}

async fn api_clipboard_set(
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
    let Some(text) = payload.get("text").and_then(Value::as_str) else {
        return error(StatusCode::UNPROCESSABLE_ENTITY, "text must be a string");
    };
    if text.len() > MAX_CLIPBOARD_BYTES {
        return error(
            StatusCode::PAYLOAD_TOO_LARGE,
            "Clipboard text is too large (max 1 MB)",
        );
    }
    let length = text.chars().count();
    if state.dry_run {
        return Json(json!({
            "ok": true,
            "dry_run": true,
            "length": length,
            "message": "Dry-run mode: the PC clipboard was not changed.",
        }))
        .into_response();
    }
    let text = text.to_string();
    match tokio::task::spawn_blocking(move || write_clipboard(&text)).await {
        Ok(true) => Json(json!({ "ok": true, "dry_run": false, "length": length })).into_response(),
        Ok(false) => error(
            StatusCode::SERVICE_UNAVAILABLE,
            "Clipboard is busy. Try again.",
        ),
        Err(_) => error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not write the clipboard",
        ),
    }
}

// -------------------------------------------------------------- file transfer

#[derive(Debug, Default, Deserialize)]
struct FilePathParams {
    path: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
struct UploadParams {
    dir: Option<String>,
    name: Option<String>,
    overwrite: Option<String>,
}

fn required_path(params: &FilePathParams) -> Result<String, Response> {
    match params.path.as_deref() {
        Some(raw) if !raw.trim().is_empty() => Ok(raw.to_string()),
        _ => Err(error(
            StatusCode::UNPROCESSABLE_ENTITY,
            "path is required",
        )),
    }
}

async fn api_files_roots(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    if let Err(response) = authorized(&state, &headers).await {
        return response;
    }
    match tokio::task::spawn_blocking(files::list_roots).await {
        Ok(info) => Json(info).into_response(),
        Err(_) => error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not list drives",
        ),
    }
}

async fn api_files_list(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(params): Query<FilePathParams>,
) -> Response {
    if let Err(response) = authorized(&state, &headers).await {
        return response;
    }
    let raw = match required_path(&params) {
        Ok(value) => value,
        Err(response) => return response,
    };
    match tokio::task::spawn_blocking(move || files::list_directory(&raw)).await {
        Ok(Ok(info)) => Json(info).into_response(),
        Ok(Err(exc)) => operation_error(exc),
        Err(_) => error(StatusCode::INTERNAL_SERVER_ERROR, "Could not list folder"),
    }
}

async fn api_files_download(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(params): Query<FilePathParams>,
) -> Response {
    if let Err(response) = authorized(&state, &headers).await {
        return response;
    }
    let raw = match required_path(&params) {
        Ok(value) => value,
        Err(response) => return response,
    };
    let resolved = tokio::task::spawn_blocking(move || files::resolve_file(&raw)).await;
    let (path, meta) = match resolved {
        Ok(Ok(value)) => value,
        Ok(Err(exc)) => return operation_error(exc),
        Err(_) => return error(StatusCode::INTERNAL_SERVER_ERROR, "Could not open file"),
    };
    let file = match tokio::fs::File::open(&path).await {
        Ok(file) => file,
        Err(err) => {
            return error(
                StatusCode::NOT_FOUND,
                format!("Could not open file: {err}"),
            )
        }
    };
    let name = path
        .file_name()
        .map(|value| value.to_string_lossy().into_owned())
        .unwrap_or_else(|| "download".to_string());
    let stream = futures_util::stream::unfold(file, |mut file| async move {
        let mut buffer = vec![0u8; DOWNLOAD_CHUNK_BYTES];
        match file.read(&mut buffer).await {
            Ok(0) => None,
            Ok(count) => {
                buffer.truncate(count);
                Some((Ok::<Bytes, std::io::Error>(Bytes::from(buffer)), file))
            }
            Err(err) => Some((Err(err), file)),
        }
    });
    match Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "application/octet-stream")
        .header(header::CONTENT_LENGTH, meta.len().to_string())
        .header(header::CONTENT_DISPOSITION, files::content_disposition(&name))
        .header(header::CACHE_CONTROL, "no-store")
        .body(Body::from_stream(stream))
    {
        Ok(response) => response,
        Err(_) => error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not build the download response",
        ),
    }
}

/// Removes the temporary upload file unless the handler disarms it after a
/// successful rename. The file handle is closed before removing so cleanup
/// also works on Windows.
struct UploadGuard {
    path: PathBuf,
    file: Option<tokio::fs::File>,
    armed: bool,
}

impl UploadGuard {
    fn disarm(&mut self) {
        self.armed = false;
    }
}

impl Drop for UploadGuard {
    fn drop(&mut self) {
        self.file.take();
        if self.armed {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

async fn api_files_upload(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(params): Query<UploadParams>,
    body: Body,
) -> Response {
    if let Err(response) = authorized(&state, &headers).await {
        return response;
    }
    let dir_raw = match params.dir.as_deref().map(str::trim) {
        Some(value) if !value.is_empty() => value.to_string(),
        _ => return error(StatusCode::UNPROCESSABLE_ENTITY, "dir is required"),
    };
    let name = match params.name.as_deref().map(str::trim) {
        Some(raw) if !raw.is_empty() => match files::validate_file_name(raw) {
            Ok(value) => value,
            Err(message) => return error(StatusCode::UNPROCESSABLE_ENTITY, message),
        },
        _ => return error(StatusCode::UNPROCESSABLE_ENTITY, "name is required"),
    };
    let overwrite = matches!(
        params.overwrite.as_deref().map(str::trim),
        Some(value) if value.eq_ignore_ascii_case("true") || value == "1"
    );
    let declared_size = headers
        .get(header::CONTENT_LENGTH)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.trim().parse::<u64>().ok());
    if let Some(size) = declared_size {
        if size > MAX_UPLOAD_BYTES {
            return error(
                StatusCode::PAYLOAD_TOO_LARGE,
                "File is too large (max 64 GB)",
            );
        }
    }
    let dir = match tokio::task::spawn_blocking(move || files::resolve_dir(&dir_raw)).await {
        Ok(Ok(dir)) => dir,
        Ok(Err(exc)) => return operation_error(exc),
        Err(_) => {
            return error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not resolve the destination folder",
            )
        }
    };
    let dest = dir.join(&name);
    let existing = match tokio::fs::symlink_metadata(&dest).await {
        Ok(meta) => Some(meta),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => None,
        Err(err) => {
            return error(
                StatusCode::FORBIDDEN,
                format!("Could not check the destination: {err}"),
            )
        }
    };
    if let Some(meta) = &existing {
        if meta.is_dir() {
            return error(
                StatusCode::CONFLICT,
                "A folder with this name already exists",
            );
        }
        if !overwrite {
            return error(StatusCode::CONFLICT, "File already exists");
        }
    }
    let existed = existing.is_some();
    let display = files::display_path(&dest);

    if state.dry_run {
        return Json(json!({
            "ok": true,
            "dry_run": true,
            "name": name,
            "path": display,
            "size": declared_size.unwrap_or(0),
            "overwritten": existed,
            "message": "Dry-run mode: the file was not saved.",
        }))
        .into_response();
    }

    // Create a unique temporary file next to the destination so the final
    // rename is atomic on the same volume.
    let mut open_error: Option<std::io::Error> = None;
    let mut created: Option<(PathBuf, tokio::fs::File)> = None;
    for _ in 0..8 {
        let suffix: u64 = rand::random();
        let candidate = dir.join(format!(".pc-remote-upload-{suffix:016x}.tmp"));
        match tokio::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
            .await
        {
            Ok(file) => {
                created = Some((candidate, file));
                break;
            }
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(err) => {
                open_error = Some(err);
                break;
            }
        }
    }
    let Some((tmp_path, file)) = created else {
        let detail = open_error
            .map(|err| err.to_string())
            .unwrap_or_else(|| "Could not create a temporary file".to_string());
        return error(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Could not start upload: {detail}"),
        );
    };
    let mut guard = UploadGuard {
        path: tmp_path.clone(),
        file: Some(file),
        armed: true,
    };

    let mut stream = body.into_data_stream();
    let mut written: u64 = 0;
    while let Some(chunk) = stream.next().await {
        let bytes = match chunk {
            Ok(bytes) => bytes,
            Err(_) => return error(StatusCode::BAD_REQUEST, "Upload was interrupted"),
        };
        written = written.saturating_add(bytes.len() as u64);
        if written > MAX_UPLOAD_BYTES {
            return error(
                StatusCode::PAYLOAD_TOO_LARGE,
                "File is too large (max 64 GB)",
            );
        }
        let Some(file) = guard.file.as_mut() else {
            return error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not write the uploaded file",
            );
        };
        if let Err(err) = file.write_all(&bytes).await {
            return error(
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("Could not write the uploaded file: {err}"),
            );
        }
    }
    if let Some(file) = guard.file.as_mut() {
        if let Err(err) = file.flush().await {
            return error(
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("Could not finish the uploaded file: {err}"),
            );
        }
    }
    // Close the handle before renaming (required on Windows).
    guard.file.take();
    if let Err(err) = tokio::fs::rename(&tmp_path, &dest).await {
        return error(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Could not save the uploaded file: {err}"),
        );
    }
    guard.disarm();

    Json(json!({
        "ok": true,
        "dry_run": false,
        "name": name,
        "path": display,
        "size": written,
        "overwritten": existed,
    }))
    .into_response()
}

async fn api_files_delete(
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
    // Deletion is irreversible, so the request must explicitly confirm it.
    if payload.get("confirm").and_then(Value::as_bool) != Some(true) {
        return error(
            StatusCode::BAD_REQUEST,
            "Deletion requires confirm=true",
        );
    }
    let Some(raw) = payload.get("path").and_then(Value::as_str) else {
        return error(StatusCode::UNPROCESSABLE_ENTITY, "path must be a string");
    };
    let raw = raw.to_string();
    let dry_run = state.dry_run;
    match tokio::task::spawn_blocking(move || files::delete_path(&raw, dry_run)).await {
        Ok(Ok(result)) => Json(result).into_response(),
        Ok(Err(exc)) => operation_error(exc),
        Err(_) => error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not delete the item",
        ),
    }
}

async fn api_files_rename(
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
    let Some(path) = payload.get("path").and_then(Value::as_str) else {
        return error(StatusCode::UNPROCESSABLE_ENTITY, "path must be a string");
    };
    let Some(name) = payload.get("name").and_then(Value::as_str) else {
        return error(StatusCode::UNPROCESSABLE_ENTITY, "name must be a string");
    };
    let path = path.to_string();
    let name = name.to_string();
    let dry_run = state.dry_run;
    match tokio::task::spawn_blocking(move || files::rename_path(&path, &name, dry_run)).await {
        Ok(Ok(result)) => Json(result).into_response(),
        Ok(Err(exc)) => operation_error(exc),
        Err(_) => error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not rename the item",
        ),
    }
}

async fn api_files_mkdir(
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
    let Some(dir) = payload.get("dir").and_then(Value::as_str) else {
        return error(StatusCode::UNPROCESSABLE_ENTITY, "dir must be a string");
    };
    let Some(name) = payload.get("name").and_then(Value::as_str) else {
        return error(StatusCode::UNPROCESSABLE_ENTITY, "name must be a string");
    };
    let dir = dir.to_string();
    let name = name.to_string();
    let dry_run = state.dry_run;
    match tokio::task::spawn_blocking(move || files::create_folder(&dir, &name, dry_run)).await {
        Ok(Ok(result)) => Json(result).into_response(),
        Ok(Err(exc)) => operation_error(exc),
        Err(_) => error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not create the folder",
        ),
    }
}

// ------------------------------------------------------------- displays

async fn api_monitors(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    if let Err(response) = authorized(&state, &headers).await {
        return response;
    }
    match tokio::task::spawn_blocking(list_monitors).await {
        Ok(monitors) => {
            let primary_index = monitors.iter().position(|monitor| monitor.primary);
            let list: Vec<Value> = monitors
                .iter()
                .enumerate()
                .map(|(index, monitor)| {
                    json!({
                        "index": index,
                        "name": format!("Display {}", index + 1),
                        "device": monitor.device,
                        "x": monitor.x,
                        "y": monitor.y,
                        "width": monitor.width,
                        "height": monitor.height,
                        "primary": monitor.primary,
                    })
                })
                .collect();
            Json(json!({
                "primary_index": primary_index,
                "monitors": list,
            }))
            .into_response()
        }
        Err(_) => error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not list the displays",
        ),
    }
}

// ------------------------------------------------------------ quick paste

/// Sends Ctrl+V to the active window on the PC so the phone can offer a
/// one-tap "Paste on PC" button without keeping the screen stream open.
/// Runs through the same controller as remote input, so it is serialized with
/// other commands and is a no-op in dry-run mode.
async fn api_remote_paste(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    if let Err(response) = authorized(&state, &headers).await {
        return response;
    }
    let dry_run = state.dry_run;
    let controller = state.controller.clone();
    let command = json!({ "type": "hotkey", "keys": ["ctrl", "v"] });
    match tokio::task::spawn_blocking(move || controller.execute(&command)).await {
        Ok(Ok(_)) => Json(json!({ "ok": true, "dry_run": dry_run })).into_response(),
        Ok(Err(exc)) => error(StatusCode::SERVICE_UNAVAILABLE, exc.0),
        Err(_) => error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not send the paste shortcut",
        ),
    }
}

/// One-tap quick paste from the phone: puts `text` on the PC clipboard,
/// sends Ctrl+V to the active window and restores the previous clipboard.
/// Shares the remote `text` action limits (non-empty, max 2000 characters)
/// and the controller's command lock.
async fn api_remote_text(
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
    let text = match payload.get("text").and_then(|value| value.as_str()) {
        Some(text) => text,
        None => return error(StatusCode::UNPROCESSABLE_ENTITY, "text must be a string"),
    };
    let length = text.chars().count();
    if length == 0 {
        return error(
            StatusCode::UNPROCESSABLE_ENTITY,
            "Text must be a non-empty string",
        );
    }
    if length > 2000 {
        return error(
            StatusCode::UNPROCESSABLE_ENTITY,
            "Text is too long (max 2000 characters)",
        );
    }
    let dry_run = state.dry_run;
    let controller = state.controller.clone();
    let command = json!({ "type": "text", "text": text });
    match tokio::task::spawn_blocking(move || controller.execute(&command)).await {
        Ok(Ok(_)) => {
            let mut response = json!({ "ok": true, "dry_run": dry_run, "length": length });
            if dry_run {
                response["message"] = json!("Dry-run mode: the text was not typed.");
            }
            Json(response).into_response()
        }
        Ok(Err(exc)) => error(StatusCode::SERVICE_UNAVAILABLE, exc.0),
        Err(_) => error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not paste the text",
        ),
    }
}

// ------------------------------------------------------------ remote screen

/// Parses the optional `monitor` query parameter of `/ws/screen`.
fn parse_monitor_param(raw: Option<&str>) -> Result<Option<usize>, &'static str> {
    match raw.map(str::trim) {
        None | Some("") => Ok(None),
        Some(text) => text
            .parse::<usize>()
            .map(Some)
            .map_err(|_| "monitor must be a non-negative integer"),
    }
}

async fn screen_socket(
    ws: WebSocketUpgrade,
    State(state): State<Arc<AppState>>,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    let token = params.get("token").cloned();
    let monitor = match parse_monitor_param(params.get("monitor").map(String::as_str)) {
        Ok(monitor) => monitor,
        Err(message) => return error(StatusCode::UNPROCESSABLE_ENTITY, message),
    };
    let valid = {
        let config = state.config.read().await;
        verify_token(&config, token.as_deref())
    };
    ws.on_upgrade(move |socket| handle_socket(socket, state, valid, monitor))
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

async fn handle_socket(
    socket: WebSocket,
    state: Arc<AppState>,
    valid: bool,
    requested_monitor: Option<usize>,
) {
    if !valid {
        reject_socket(socket).await;
        return;
    }
    let _client = state.track_client();

    // A selection that no longer exists (or is out of range) streams the
    // primary display. The phone can also switch displays while connected by
    // sending `{"type":"monitor","index":N}` (or `null` for the primary).
    let monitor_count = tokio::task::spawn_blocking(|| list_monitors().len())
        .await
        .unwrap_or(0);
    let mut monitor = requested_monitor.filter(|index| *index < monitor_count);
    let monitor_shared = Arc::new(AtomicUsize::new(monitor.unwrap_or(usize::MAX)));

    let mut fps = {
        let config = state.config.read().await;
        effective_fps(&config)
    };

    let (mut sender, mut receiver) = socket.split();

    // Input runs on its own thread so blocking Win32 calls (clipboard retries,
    // double-click delays, ...) never stall frame streaming for other clients.
    let (command_tx, mut command_rx) = tokio::sync::mpsc::unbounded_channel::<Value>();
    let controller = state.controller.clone();
    let worker_monitor = monitor_shared.clone();
    let worker = std::thread::Builder::new()
        .name("input-worker".to_string())
        .spawn(move || {
            while let Some(command) = command_rx.blocking_recv() {
                let selected = worker_monitor.load(Ordering::Relaxed);
                let selected = (selected != usize::MAX).then_some(selected);
                let _ = controller.execute_on(&command, selected);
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
                if let Some(jpeg) = state.capturer.grab_monitor(monitor).await {
                    if sender.send(Message::Binary(jpeg.into())).await.is_err() {
                        break;
                    }
                }
            }
            incoming = receiver.next() => {
                match incoming {
                    Some(Ok(Message::Text(text))) => {
                        if let Ok(command) = serde_json::from_str::<Value>(text.as_str()) {
                            if command.get("type").and_then(Value::as_str) == Some("monitor") {
                                let next = match command.get("index") {
                                    None | Some(Value::Null) => Some(None),
                                    Some(value) => value.as_u64().map(|raw| {
                                        let index = raw as usize;
                                        if index < monitor_count { Some(index) } else { None }
                                    }),
                                };
                                if let Some(selected) = next {
                                    monitor = selected;
                                    monitor_shared.store(
                                        selected.unwrap_or(usize::MAX),
                                        Ordering::Relaxed,
                                    );
                                }
                            } else {
                                let _ = command_tx.send(command);
                            }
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

    static TEST_DIR_COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

    fn temp_dir(tag: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let count = TEST_DIR_COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!(
            "pc-remote-server-{tag}-{}-{nanos}-{count}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn test_state(dry_run: bool) -> (Arc<AppState>, String) {
        let dir = temp_dir("state");
        let store = ConfigStore::new(Some(dir.join("config.json")));
        let mut config = AgentConfig::default();
        let token = store.issue_token(&mut config).unwrap();
        let state = Arc::new(AppState::new(store, config, dry_run));
        (state, token)
    }

    fn auth(token: &str) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert("x-auth-token", HeaderValue::from_str(token).unwrap());
        headers
    }

    fn query(path: &str) -> Query<FilePathParams> {
        Query(FilePathParams {
            path: Some(path.to_string()),
        })
    }

    fn json_bytes(value: &Value) -> Bytes {
        Bytes::from(serde_json::to_vec(value).unwrap())
    }

    async fn json_body(response: Response) -> Value {
        let bytes = axum::body::to_bytes(response.into_body(), 16 * 1024 * 1024)
            .await
            .unwrap();
        serde_json::from_slice(&bytes).unwrap()
    }

    #[test]
    fn truncates_clipboard_text_on_character_boundaries() {
        assert_eq!(truncate_utf8("hello", 10), ("hello", false));
        assert_eq!(truncate_utf8("hello", 5), ("hello", false));
        // "é" is two bytes; cutting at one byte must yield an empty prefix.
        assert_eq!(truncate_utf8("éé", 3), ("é", true));
        // "a" + "م" (2 bytes) + "ر" (2 bytes) fit exactly in five bytes.
        assert_eq!(truncate_utf8("aمرحبا", 5), ("aمر", true));
        // Four bytes would split "ر", so the cut backs up to "aم".
        assert_eq!(truncate_utf8("aمرحبا", 4), ("aم", true));
    }

    #[tokio::test]
    async fn clipboard_endpoints_validate_and_respect_dry_run() {
        let (state, token) = test_state(true);

        let unauthorized = api_clipboard_get(State(state.clone()), HeaderMap::new()).await;
        assert_eq!(unauthorized.status(), StatusCode::UNAUTHORIZED);
        let unauthorized = api_clipboard_set(
            State(state.clone()),
            HeaderMap::new(),
            Bytes::from_static(br#"{"text":"x"}"#),
        )
        .await;
        assert_eq!(unauthorized.status(), StatusCode::UNAUTHORIZED);

        // Reading never changes the clipboard; either it works or reports busy.
        let read = api_clipboard_get(State(state.clone()), auth(&token)).await;
        let status = read.status();
        assert!(
            status == StatusCode::OK || status == StatusCode::SERVICE_UNAVAILABLE,
            "unexpected clipboard status: {status}"
        );
        if status == StatusCode::OK {
            let body = json_body(read).await;
            assert!(body["text"].is_string());
            assert!(body["available"].is_boolean());
            assert!(body["truncated"].is_boolean());
            assert!(body["length"].is_number());
        }

        let bad_json = api_clipboard_set(
            State(state.clone()),
            auth(&token),
            Bytes::from_static(b"not json"),
        )
        .await;
        assert_eq!(bad_json.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let missing = api_clipboard_set(
            State(state.clone()),
            auth(&token),
            Bytes::from_static(br#"{"value":"x"}"#),
        )
        .await;
        assert_eq!(missing.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let wrong_type = api_clipboard_set(
            State(state.clone()),
            auth(&token),
            Bytes::from_static(br#"{"text":123}"#),
        )
        .await;
        assert_eq!(wrong_type.status(), StatusCode::UNPROCESSABLE_ENTITY);

        let too_big = json_bytes(&json!({ "text": "a".repeat(MAX_CLIPBOARD_BYTES + 1) }));
        let too_big = api_clipboard_set(State(state.clone()), auth(&token), too_big).await;
        assert_eq!(too_big.status(), StatusCode::PAYLOAD_TOO_LARGE);

        // Dry-run acknowledges the request without writing to the clipboard.
        let dry = api_clipboard_set(
            State(state.clone()),
            auth(&token),
            json_bytes(&json!({ "text": "مرحبا" })),
        )
        .await;
        assert_eq!(dry.status(), StatusCode::OK);
        let body = json_body(dry).await;
        assert_eq!(body["ok"], true);
        assert_eq!(body["dry_run"], true);
        assert_eq!(body["length"], 5);
    }

    #[tokio::test]
    async fn remote_paste_requires_auth_and_respects_dry_run() {
        let (state, token) = test_state(true);

        let unauthorized = api_remote_paste(State(state.clone()), HeaderMap::new()).await;
        assert_eq!(unauthorized.status(), StatusCode::UNAUTHORIZED);
        assert!(state.controller.actions().is_empty());

        let response = api_remote_paste(State(state.clone()), auth(&token)).await;
        assert_eq!(response.status(), StatusCode::OK);
        let body = json_body(response).await;
        assert_eq!(body["ok"], true);
        assert_eq!(body["dry_run"], true);

        // The paste goes through the remote controller as a Ctrl+V hotkey, so
        // dry-run records it without injecting any input into Windows.
        let actions = state.controller.actions();
        let last = actions.last().expect("dry-run action was recorded");
        assert_eq!(last["type"], "hotkey");
        assert_eq!(last["keys"], json!(["ctrl", "v"]));
    }

    #[tokio::test]
    async fn remote_text_validates_and_pastes_via_controller() {
        let (state, token) = test_state(true);

        let unauthorized = api_remote_text(
            State(state.clone()),
            HeaderMap::new(),
            Bytes::from_static(br#"{"text":"hi"}"#),
        )
        .await;
        assert_eq!(unauthorized.status(), StatusCode::UNAUTHORIZED);

        for body in ["not json", "{}", "{\"text\":5}", "{\"text\":\"\"}"] {
            let response = api_remote_text(
                State(state.clone()),
                auth(&token),
                Bytes::from_static(body.as_bytes()),
            )
            .await;
            assert_eq!(
                response.status(),
                StatusCode::UNPROCESSABLE_ENTITY,
                "body: {body}"
            );
        }
        let too_long = "x".repeat(2001);
        let response = api_remote_text(
            State(state.clone()),
            auth(&token),
            Bytes::from(too_long.into_bytes()),
        )
        .await;
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
        assert!(state.controller.actions().is_empty());

        let response = api_remote_text(
            State(state.clone()),
            auth(&token),
            Bytes::from_static("{\"text\":\"مرحبا\"}".as_bytes()),
        )
        .await;
        assert_eq!(response.status(), StatusCode::OK);
        let body = json_body(response).await;
        assert_eq!(body["ok"], true);
        assert_eq!(body["dry_run"], true);
        assert_eq!(body["length"], 5);
        assert!(body["message"].is_string());
        let actions = state.controller.actions();
        let last = actions.last().expect("dry-run action was recorded");
        assert_eq!(last["type"], "text");
        assert_eq!(last["length"], 5);
    }

    #[tokio::test]
    async fn files_endpoints_authorize_list_and_validate() {
        let (state, token) = test_state(true);

        // Unauthorized requests are rejected on every file endpoint.
        assert_eq!(
            api_files_roots(State(state.clone()), HeaderMap::new())
                .await
                .status(),
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            api_files_list(State(state.clone()), HeaderMap::new(), query("C:\\"))
                .await
                .status(),
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            api_files_download(State(state.clone()), HeaderMap::new(), query("C:\\x"))
                .await
                .status(),
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            api_files_upload(
                State(state.clone()),
                HeaderMap::new(),
                Query(UploadParams::default()),
                Body::empty()
            )
            .await
            .status(),
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            api_files_delete(
                State(state.clone()),
                HeaderMap::new(),
                Bytes::from_static(br#"{"path":"C:\\x","confirm":true}"#)
            )
            .await
            .status(),
            StatusCode::UNAUTHORIZED
        );

        let roots = api_files_roots(State(state.clone()), auth(&token)).await;
        assert_eq!(roots.status(), StatusCode::OK);
        let roots = json_body(roots).await;
        assert!(!roots["home"].as_str().unwrap().is_empty());
        let list = roots["roots"].as_array().unwrap();
        assert!(!list.is_empty());
        for root in list {
            assert!(root["path"].as_str().unwrap().ends_with(":\\"));
            assert!(root["name"].as_str().unwrap().contains("Disk"));
            assert!(root["free"].is_number());
            assert!(root["total"].is_number());
        }

        let dir = temp_dir("list");
        std::fs::create_dir_all(dir.join("folder")).unwrap();
        std::fs::write(dir.join("file.txt"), b"abc").unwrap();
        let listing = api_files_list(
            State(state.clone()),
            auth(&token),
            query(&dir.to_string_lossy()),
        )
        .await;
        assert_eq!(listing.status(), StatusCode::OK);
        let listing = json_body(listing).await;
        let entries = listing["entries"].as_array().unwrap();
        let names: Vec<&str> = entries
            .iter()
            .map(|entry| entry["name"].as_str().unwrap())
            .collect();
        assert_eq!(names, vec!["folder", "file.txt"]);
        assert_eq!(entries[1]["size"], 3);

        // Validation: missing, relative, missing-on-disk and wrong-kind paths.
        let empty = api_files_list(
            State(state.clone()),
            auth(&token),
            Query(FilePathParams::default()),
        )
        .await;
        assert_eq!(empty.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let relative = api_files_list(State(state.clone()), auth(&token), query("relative\\dir")).await;
        assert_eq!(relative.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let missing = api_files_list(
            State(state.clone()),
            auth(&token),
            query(&dir.join("missing").to_string_lossy()),
        )
        .await;
        assert_eq!(missing.status(), StatusCode::NOT_FOUND);
        let not_dir = api_files_list(
            State(state.clone()),
            auth(&token),
            query(&dir.join("file.txt").to_string_lossy()),
        )
        .await;
        assert_eq!(not_dir.status(), StatusCode::BAD_REQUEST);

        // Deleting always requires explicit confirmation.
        let unconfirmed = api_files_delete(
            State(state.clone()),
            auth(&token),
            json_bytes(&json!({ "path": dir.join("file.txt").to_string_lossy() })),
        )
        .await;
        assert_eq!(unconfirmed.status(), StatusCode::BAD_REQUEST);
        let missing_delete = api_files_delete(
            State(state.clone()),
            auth(&token),
            json_bytes(&json!({ "path": dir.join("nope").to_string_lossy(), "confirm": true })),
        )
        .await;
        assert_eq!(missing_delete.status(), StatusCode::NOT_FOUND);

        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[tokio::test]
    async fn uploads_downloads_and_deletes_files() {
        let (state, token) = test_state(false);
        let dir = temp_dir("transfer");
        let dir_str = dir.to_string_lossy().into_owned();
        let name = "تقرير مرحبا.txt";
        let content: Vec<u8> = (0..200_000u32).map(|i| (i % 251) as u8).collect();

        // Upload streams to a temporary file and renames it into place.
        let upload = api_files_upload(
            State(state.clone()),
            auth(&token),
            Query(UploadParams {
                dir: Some(dir_str.clone()),
                name: Some(name.to_string()),
                overwrite: None,
            }),
            Body::from(Bytes::from(content.clone())),
        )
        .await;
        assert_eq!(upload.status(), StatusCode::OK);
        let body = json_body(upload).await;
        assert_eq!(body["ok"], true);
        assert_eq!(body["dry_run"], false);
        assert_eq!(body["size"], content.len());
        assert_eq!(body["overwritten"], false);
        assert_eq!(body["name"], name);
        assert_eq!(body["path"], dir.join(name).to_string_lossy().as_ref());
        assert_eq!(std::fs::read(dir.join(name)).unwrap(), content);
        let leftovers = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|entry| entry.ok())
            .filter(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .starts_with(".pc-remote-upload-")
            })
            .count();
        assert_eq!(leftovers, 0, "temporary upload files must be cleaned up");

        // A second upload without overwrite is refused and keeps the old file.
        let conflict = api_files_upload(
            State(state.clone()),
            auth(&token),
            Query(UploadParams {
                dir: Some(dir_str.clone()),
                name: Some(name.to_string()),
                overwrite: Some("false".to_string()),
            }),
            Body::from(Bytes::from_static(b"new")),
        )
        .await;
        assert_eq!(conflict.status(), StatusCode::CONFLICT);
        assert_eq!(std::fs::read(dir.join(name)).unwrap(), content);

        // Overwrite replaces the file in place.
        let replaced = api_files_upload(
            State(state.clone()),
            auth(&token),
            Query(UploadParams {
                dir: Some(dir_str.clone()),
                name: Some(name.to_string()),
                overwrite: Some("true".to_string()),
            }),
            Body::from(Bytes::from_static(b"replaced")),
        )
        .await;
        assert_eq!(replaced.status(), StatusCode::OK);
        let body = json_body(replaced).await;
        assert_eq!(body["overwritten"], true);
        assert_eq!(body["size"], 8);
        assert_eq!(std::fs::read(dir.join(name)).unwrap(), b"replaced");

        // Path traversal and invalid names are rejected before touching disk.
        let traversal = api_files_upload(
            State(state.clone()),
            auth(&token),
            Query(UploadParams {
                dir: Some(dir_str.clone()),
                name: Some("..\\escape.txt".to_string()),
                overwrite: Some("true".to_string()),
            }),
            Body::from(Bytes::from_static(b"x")),
        )
        .await;
        assert_eq!(traversal.status(), StatusCode::UNPROCESSABLE_ENTITY);
        assert!(!dir.parent().unwrap().join("escape.txt").exists());
        let bad_dir = api_files_upload(
            State(state.clone()),
            auth(&token),
            Query(UploadParams {
                dir: Some("relative".to_string()),
                name: Some("x.txt".to_string()),
                overwrite: None,
            }),
            Body::from(Bytes::from_static(b"x")),
        )
        .await;
        assert_eq!(bad_dir.status(), StatusCode::UNPROCESSABLE_ENTITY);
        std::fs::create_dir(dir.join("sub")).unwrap();
        let into_folder = api_files_upload(
            State(state.clone()),
            auth(&token),
            Query(UploadParams {
                dir: Some(dir_str.clone()),
                name: Some("sub".to_string()),
                overwrite: Some("true".to_string()),
            }),
            Body::from(Bytes::from_static(b"x")),
        )
        .await;
        assert_eq!(into_folder.status(), StatusCode::CONFLICT);

        // Download returns the exact bytes with download headers.
        let download = api_files_download(
            State(state.clone()),
            auth(&token),
            query(&dir.join(name).to_string_lossy()),
        )
        .await;
        assert_eq!(download.status(), StatusCode::OK);
        assert_eq!(
            download.headers()[header::CONTENT_LENGTH].to_str().unwrap(),
            "8"
        );
        assert_eq!(
            download.headers()[header::CONTENT_TYPE].to_str().unwrap(),
            "application/octet-stream"
        );
        let disposition = download.headers()[header::CONTENT_DISPOSITION]
            .to_str()
            .unwrap()
            .to_string();
        assert!(disposition.starts_with("attachment; filename="));
        assert!(disposition.contains("filename*=UTF-8''"));
        let bytes = axum::body::to_bytes(download.into_body(), 1024).await.unwrap();
        assert_eq!(&bytes[..], b"replaced");
        // Folders cannot be downloaded as files.
        let folder_download = api_files_download(
            State(state.clone()),
            auth(&token),
            query(&dir.join("sub").to_string_lossy()),
        )
        .await;
        assert_eq!(folder_download.status(), StatusCode::BAD_REQUEST);

        // Dry-run acknowledges uploads and deletes without changing the disk.
        let (dry_state, dry_token) = test_state(true);
        let dry_upload = api_files_upload(
            State(dry_state.clone()),
            auth(&dry_token),
            Query(UploadParams {
                dir: Some(dir_str.clone()),
                name: Some("dry.txt".to_string()),
                overwrite: None,
            }),
            Body::from(Bytes::from_static(b"x")),
        )
        .await;
        assert_eq!(dry_upload.status(), StatusCode::OK);
        let dry_body = json_body(dry_upload).await;
        assert_eq!(dry_body["dry_run"], true);
        assert!(!dir.join("dry.txt").exists());
        let dry_delete = api_files_delete(
            State(dry_state.clone()),
            auth(&dry_token),
            json_bytes(&json!({ "path": dir.join(name).to_string_lossy(), "confirm": true })),
        )
        .await;
        assert_eq!(dry_delete.status(), StatusCode::OK);
        assert_eq!(json_body(dry_delete).await["dry_run"], true);
        assert!(dir.join(name).exists());

        // Deleting a folder removes its contents after confirmation.
        let folder = dir.join("sub");
        std::fs::create_dir_all(folder.join("deep")).unwrap();
        std::fs::write(folder.join("deep").join("a.txt"), b"a").unwrap();
        let deleted = api_files_delete(
            State(state.clone()),
            auth(&token),
            json_bytes(&json!({ "path": folder.to_string_lossy(), "confirm": true })),
        )
        .await;
        assert_eq!(deleted.status(), StatusCode::OK);
        let deleted = json_body(deleted).await;
        assert_eq!(deleted["kind"], "dir");
        assert!(!folder.exists());

        // A drive root can never be deleted, even with confirmation.
        let root = api_files_delete(
            State(state.clone()),
            auth(&token),
            json_bytes(&json!({ "path": "C:\\", "confirm": true })),
        )
        .await;
        assert_eq!(root.status(), StatusCode::BAD_REQUEST);

        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn parses_monitor_query_parameter() {
        assert_eq!(parse_monitor_param(None), Ok(None));
        assert_eq!(parse_monitor_param(Some("")), Ok(None));
        assert_eq!(parse_monitor_param(Some("   ")), Ok(None));
        assert_eq!(parse_monitor_param(Some("0")), Ok(Some(0)));
        assert_eq!(parse_monitor_param(Some(" 2 ")), Ok(Some(2)));
        for bad in ["-1", "abc", "1.5", "99999999999999999999999999"] {
            assert!(parse_monitor_param(Some(bad)).is_err(), "should reject {bad:?}");
        }
    }

    #[tokio::test]
    async fn monitors_endpoint_authorizes_and_lists_displays() {
        let (state, token) = test_state(true);

        let unauthorized = api_monitors(State(state.clone()), HeaderMap::new()).await;
        assert_eq!(unauthorized.status(), StatusCode::UNAUTHORIZED);

        let response = api_monitors(State(state.clone()), auth(&token)).await;
        assert_eq!(response.status(), StatusCode::OK);
        let body = json_body(response).await;
        let monitors = body["monitors"].as_array().unwrap();
        assert!(!monitors.is_empty(), "expected at least one display");
        let mut primary_count = 0;
        for (index, monitor) in monitors.iter().enumerate() {
            assert_eq!(monitor["index"], index);
            assert_eq!(monitor["name"], format!("Display {}", index + 1));
            assert!(monitor["device"].is_string());
            assert!(monitor["width"].as_i64().unwrap() > 0);
            assert!(monitor["height"].as_i64().unwrap() > 0);
            assert!(monitor["x"].is_i64());
            assert!(monitor["y"].is_i64());
            if monitor["primary"] == true {
                primary_count += 1;
                assert_eq!(body["primary_index"], index);
            }
        }
        assert!(primary_count <= 1);
        if primary_count == 0 {
            assert!(body["primary_index"].is_null());
        }
    }

    #[tokio::test]
    async fn rename_and_mkdir_endpoints_validate_and_respect_dry_run() {
        let dir = temp_dir("rename-api");
        std::fs::write(dir.join("old.txt"), b"hello").unwrap();
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(dir.join("taken.txt"), b"keep").unwrap();
        let old_path = dir.join("old.txt").to_string_lossy().into_owned();
        let taken_path = dir.join("taken.txt").to_string_lossy().into_owned();
        let dir_str = dir.to_string_lossy().into_owned();

        // Dry-run state: every new endpoint authorizes and validates, then
        // reports dry_run without touching the disk.
        let (dry_state, dry_token) = test_state(true);
        for (endpoint, body) in [
            ("rename", json!({ "path": old_path, "name": "new.txt" })),
            ("mkdir", json!({ "dir": dir_str, "name": "New Folder" })),
        ] {
            let unauthorized = if endpoint == "rename" {
                api_files_rename(State(dry_state.clone()), HeaderMap::new(), json_bytes(&body)).await
            } else {
                api_files_mkdir(State(dry_state.clone()), HeaderMap::new(), json_bytes(&body)).await
            };
            assert_eq!(unauthorized.status(), StatusCode::UNAUTHORIZED);

            let response = if endpoint == "rename" {
                api_files_rename(State(dry_state.clone()), auth(&dry_token), json_bytes(&body)).await
            } else {
                api_files_mkdir(State(dry_state.clone()), auth(&dry_token), json_bytes(&body)).await
            };
            assert_eq!(response.status(), StatusCode::OK, "{endpoint}");
            let value = json_body(response).await;
            assert_eq!(value["ok"], true);
            assert_eq!(value["dry_run"], true);
        }
        assert!(dir.join("old.txt").exists(), "dry run renamed nothing");
        assert!(!dir.join("new.txt").exists());
        assert!(!dir.join("New Folder").exists());

        // Real state: validation errors.
        let (state, token) = test_state(false);
        for (endpoint, body) in [
            ("rename", "not json"),
            ("mkdir", "not json"),
        ] {
            let raw = Bytes::from_static(body.as_bytes());
            let response = if endpoint == "rename" {
                api_files_rename(State(state.clone()), auth(&token), raw).await
            } else {
                api_files_mkdir(State(state.clone()), auth(&token), raw).await
            };
            assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
        }
        for (endpoint, body) in [
            ("rename", json!({ "path": old_path })),
            ("rename", json!({ "name": "new.txt" })),
            ("rename", json!({ "path": 5, "name": "new.txt" })),
            ("rename", json!({ "path": old_path, "name": 5 })),
            ("mkdir", json!({ "dir": dir_str })),
            ("mkdir", json!({ "name": "New Folder" })),
            ("mkdir", json!({ "dir": 5, "name": "New Folder" })),
            ("mkdir", json!({ "dir": dir_str, "name": 5 })),
        ] {
            let raw = json_bytes(&body);
            let response = if endpoint == "rename" {
                api_files_rename(State(state.clone()), auth(&token), raw).await
            } else {
                api_files_mkdir(State(state.clone()), auth(&token), raw).await
            };
            assert_eq!(
                response.status(),
                StatusCode::UNPROCESSABLE_ENTITY,
                "{endpoint} {body}"
            );
        }

        // Invalid names and traversal are rejected before touching disk.
        for bad in ["..\\escape.txt", "a/b", "CON", "", "trail."] {
            let response = api_files_rename(
                State(state.clone()),
                auth(&token),
                json_bytes(&json!({ "path": old_path, "name": bad })),
            )
            .await;
            assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY, "rename {bad:?}");
            let response = api_files_mkdir(
                State(state.clone()),
                auth(&token),
                json_bytes(&json!({ "dir": dir_str, "name": bad })),
            )
            .await;
            assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY, "mkdir {bad:?}");
        }
        let traversal_path = api_files_rename(
            State(state.clone()),
            auth(&token),
            json_bytes(&json!({ "path": "relative\\old.txt", "name": "x.txt" })),
        )
        .await;
        assert_eq!(traversal_path.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let missing_dir = api_files_mkdir(
            State(state.clone()),
            auth(&token),
            json_bytes(&json!({ "dir": dir.join("missing").to_string_lossy(), "name": "x" })),
        )
        .await;
        assert_eq!(missing_dir.status(), StatusCode::NOT_FOUND);
        assert!(!dir.parent().unwrap().join("escape.txt").exists());

        // Real rename: old name is gone, new name holds the same bytes.
        let renamed = api_files_rename(
            State(state.clone()),
            auth(&token),
            json_bytes(&json!({ "path": old_path, "name": "new.txt" })),
        )
        .await;
        assert_eq!(renamed.status(), StatusCode::OK);
        let value = json_body(renamed).await;
        assert_eq!(value["ok"], true);
        assert_eq!(value["dry_run"], false);
        assert_eq!(value["name"], "new.txt");
        assert_eq!(value["kind"], "file");
        assert_eq!(
            value["new_path"],
            std::fs::canonicalize(dir.join("new.txt"))
                .map(|path| files::display_path(&path))
                .unwrap()
        );
        assert!(!dir.join("old.txt").exists());
        assert_eq!(std::fs::read(dir.join("new.txt")).unwrap(), b"hello");

        // Renaming over an existing item is refused and keeps both items.
        let conflict = api_files_rename(
            State(state.clone()),
            auth(&token),
            json_bytes(&json!({ "path": dir.join("new.txt").to_string_lossy(), "name": "taken.txt" })),
        )
        .await;
        assert_eq!(conflict.status(), StatusCode::CONFLICT);
        assert_eq!(std::fs::read(dir.join("taken.txt")).unwrap(), b"keep");
        assert_eq!(std::fs::read(dir.join("new.txt")).unwrap(), b"hello");
        let missing_rename = api_files_rename(
            State(state.clone()),
            auth(&token),
            json_bytes(&json!({ "path": dir.join("nope.txt").to_string_lossy(), "name": "x.txt" })),
        )
        .await;
        assert_eq!(missing_rename.status(), StatusCode::NOT_FOUND);
        let root_rename = api_files_rename(
            State(state.clone()),
            auth(&token),
            json_bytes(&json!({ "path": "C:\\", "name": "C-renamed" })),
        )
        .await;
        assert_eq!(root_rename.status(), StatusCode::BAD_REQUEST);
        assert!(PathBuf::from("C:\\").exists());

        // Real mkdir: the folder is created and duplicates are refused.
        let made = api_files_mkdir(
            State(state.clone()),
            auth(&token),
            json_bytes(&json!({ "dir": dir_str, "name": "New Folder" })),
        )
        .await;
        assert_eq!(made.status(), StatusCode::OK);
        let value = json_body(made).await;
        assert_eq!(value["ok"], true);
        assert_eq!(value["dry_run"], false);
        assert_eq!(value["kind"], "dir");
        assert_eq!(value["name"], "New Folder");
        assert!(dir.join("New Folder").is_dir());
        let duplicate = api_files_mkdir(
            State(state.clone()),
            auth(&token),
            json_bytes(&json!({ "dir": dir_str, "name": "New Folder" })),
        )
        .await;
        assert_eq!(duplicate.status(), StatusCode::CONFLICT);
        let duplicate_file = api_files_mkdir(
            State(state.clone()),
            auth(&token),
            json_bytes(&json!({ "dir": dir_str, "name": "taken.txt" })),
        )
        .await;
        assert_eq!(duplicate_file.status(), StatusCode::CONFLICT);
        let not_dir = api_files_mkdir(
            State(state.clone()),
            auth(&token),
            json_bytes(&json!({ "dir": taken_path, "name": "x" })),
        )
        .await;
        assert_eq!(not_dir.status(), StatusCode::BAD_REQUEST);

        std::fs::remove_dir_all(&dir).unwrap();
    }
}
