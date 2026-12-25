//! Interactive terminal sessions for PowerShell and CMD.
//!
//! Each supported shell keeps one persistent child process (`powershell.exe`
//! or `cmd.exe`) alive in its own worker thread, so variables and the current
//! directory survive between commands. The phone talks to a worker through
//! three small operations:
//!
//! * `exec`    – queue one command (rejected with "busy" while another runs),
//! * `poll`    – read the output produced so far (from a byte offset, so the
//!               phone receives each chunk only once while the command runs),
//! * `cancel`  – stop the running command (kills the shell; the next command
//!               starts a fresh session).
//!
//! Output framing: after the command, the shell prints a unique marker line
//! followed by the exit code (`__PCREMOTE_END_<pid>_<seq>__:<code>`). Text
//! before that line is command output; a tiny tail is held back while reading
//! so a marker split across pipe chunks is still recognised. PowerShell input
//! is base64 JSON of `{ "marker", "command" }`; its stdin wrapper decodes the
//! command as UTF-8 and prints output/errors as UTF-8 on stdout. CMD uses the
//! classic `echo <marker>%ERRORLEVEL%` trick with its default code page, which
//! passes UTF-8 `echo` text through unchanged.
//!
//! Commands run as the same Windows user as the agent. The server requires
//! the normal session token for every terminal endpoint, and dry-run mode
//! refuses to execute anything.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use serde_json::json;
use std::os::windows::process::CommandExt;

/// Longest single command accepted by the API (in Unicode characters).
pub const MAX_COMMAND_CHARS: usize = 8000;
/// Output kept per command; the rest is discarded and flagged as truncated.
pub const MAX_OUTPUT_BYTES: usize = 200 * 1024;
/// Commands running longer than this are stopped automatically.
pub const COMMAND_TIMEOUT_SECS: u64 = 120;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const POLL_SLICE: Duration = Duration::from_millis(40);

/// PowerShell stdin loop. `-EncodedCommand` lets us pass this script without
/// any shell quoting; it must stay UTF-16LE base64 encoded.
const POWERSHELL_LOOP: &str = r#"
$ErrorActionPreference = 'Continue'
$ProgressPreference = 'SilentlyContinue'
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$OutputEncoding = [Text.Encoding]::UTF8
[Console]::InputEncoding = [Text.Encoding]::UTF8
while ($true) {
    $__pcremote_line = [Console]::In.ReadLine()
    if ($null -eq $__pcremote_line) { break }
    try {
        $__pcremote_req = [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String($__pcremote_line)) | ConvertFrom-Json
        $global:LASTEXITCODE = 0
        try {
            . ([scriptblock]::Create([string]$__pcremote_req.command)) 2>&1 | Out-String -Stream | Out-Default
        } catch {
            Write-Output ('ERR: ' + $_.Exception.Message)
        }
        Write-Output ([string]$__pcremote_req.marker + [string]$global:LASTEXITCODE)
    } catch {
        Write-Output ('ERR: ' + $_.Exception.Message)
    }
}
"#;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShellKind {
    PowerShell,
    Cmd,
}

impl ShellKind {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "powershell" => Some(Self::PowerShell),
            "cmd" => Some(Self::Cmd),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::PowerShell => "powershell",
            Self::Cmd => "cmd",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::PowerShell => "PowerShell",
            Self::Cmd => "CMD",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TerminalError {
    /// Another command is already running in this shell.
    Busy,
    /// The worker thread for this shell is gone.
    Unavailable,
}

/// Snapshot returned by [`TerminalManager::poll`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputChunk {
    /// New output bytes from the requested offset (UTF-8 text).
    pub output: String,
    /// Offset to pass to the next poll.
    pub next: u64,
    pub running: bool,
    /// True while the shell process is alive (false after `exit` or cancel).
    pub alive: bool,
    pub truncated: bool,
    pub exit_code: Option<i32>,
    pub timed_out: bool,
    pub cancelled: bool,
    pub message: Option<String>,
}

#[derive(Default)]
struct Shared {
    running: bool,
    alive: bool,
    truncated: bool,
    exit_code: Option<i32>,
    timed_out: bool,
    cancelled: bool,
    message: Option<String>,
    output: String,
}

enum WorkerMsg {
    Exec(String),
}

enum StreamEvent {
    Stdout(Vec<u8>),
    Stderr(Vec<u8>),
    StdoutEof,
    StderrEof,
}

struct ShellSession {
    child: Child,
    stdin: ChildStdin,
    rx: Receiver<StreamEvent>,
    leftover: Vec<u8>,
    pid: u32,
}

impl ShellSession {
    /// Stops the shell and its children (taskkill /T), then reaps it.
    fn kill_tree(&mut self) {
        let _ = Command::new("taskkill.exe")
            .args(["/F", "/T", "/PID", &self.pid.to_string()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .status();
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

struct ShellHandle {
    shared: Arc<Mutex<Shared>>,
    cancel: Arc<AtomicBool>,
    shutdown: Arc<AtomicBool>,
    commands: Option<Sender<WorkerMsg>>,
    worker: Option<JoinHandle<()>>,
}

impl Drop for ShellHandle {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::SeqCst);
        self.cancel.store(true, Ordering::SeqCst);
        // Dropping the sender wakes the worker when it is waiting for a command.
        self.commands.take();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

/// Owns the PowerShell and CMD workers. Dropping it stops both shells.
pub struct TerminalManager {
    shells: HashMap<ShellKind, ShellHandle>,
}

impl Default for TerminalManager {
    fn default() -> Self {
        Self::new()
    }
}

impl TerminalManager {
    pub fn new() -> Self {
        Self::with_options(Duration::from_secs(COMMAND_TIMEOUT_SECS), MAX_OUTPUT_BYTES)
    }

    /// Custom timeout / output cap (used by tests).
    pub fn with_options(timeout: Duration, max_output: usize) -> Self {
        let mut shells = HashMap::new();
        for kind in [ShellKind::PowerShell, ShellKind::Cmd] {
            shells.insert(kind, ShellHandle::spawn(kind, timeout, max_output));
        }
        Self { shells }
    }

    /// Queues a command. Fails with [`TerminalError::Busy`] while the same
    /// shell is already running something.
    pub fn exec(&self, shell: ShellKind, command: String) -> Result<(), TerminalError> {
        let handle = self.shells.get(&shell).ok_or(TerminalError::Unavailable)?;
        {
            let mut shared = lock(&handle.shared);
            if shared.running {
                return Err(TerminalError::Busy);
            }
            shared.running = true;
            shared.output.clear();
            shared.truncated = false;
            shared.exit_code = None;
            shared.timed_out = false;
            shared.cancelled = false;
            shared.message = None;
            // Reset under the same lock `cancel` uses, so a stop request
            // either arrives before this command (and is ignored because
            // nothing was running) or after it (and is honoured).
            handle.cancel.store(false, Ordering::SeqCst);
        }
        let sender = handle.commands.as_ref().ok_or(TerminalError::Unavailable)?;
        if sender.send(WorkerMsg::Exec(command)).is_err() {
            let mut shared = lock(&handle.shared);
            shared.running = false;
            shared.alive = false;
            return Err(TerminalError::Unavailable);
        }
        Ok(())
    }

    /// Asks the worker to stop the running command. Returns whether a command
    /// was running when the request arrived.
    pub fn cancel(&self, shell: ShellKind) -> bool {
        let Some(handle) = self.shells.get(&shell) else {
            return false;
        };
        let shared = lock(&handle.shared);
        if !shared.running {
            return false;
        }
        handle.cancel.store(true, Ordering::SeqCst);
        true
    }

    /// Returns output produced after `offset` bytes of the current command and
    /// the state of the shell.
    pub fn poll(&self, shell: ShellKind, offset: u64) -> Option<OutputChunk> {
        let handle = self.shells.get(&shell)?;
        let shared = lock(&handle.shared);
        let len = shared.output.len();
        let mut start = usize::try_from(offset).unwrap_or(len).min(len);
        while start < len && !shared.output.is_char_boundary(start) {
            start += 1;
        }
        Some(OutputChunk {
            output: shared.output[start..].to_string(),
            next: len as u64,
            running: shared.running,
            alive: shared.alive,
            truncated: shared.truncated,
            exit_code: shared.exit_code,
            timed_out: shared.timed_out,
            cancelled: shared.cancelled,
            message: shared.message.clone(),
        })
    }
}

impl ShellHandle {
    fn spawn(kind: ShellKind, timeout: Duration, max_output: usize) -> Self {
        let shared = Arc::new(Mutex::new(Shared::default()));
        let cancel = Arc::new(AtomicBool::new(false));
        let shutdown = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel::<WorkerMsg>();

        let worker = {
            let shared = shared.clone();
            let cancel = cancel.clone();
            let shutdown = shutdown.clone();
            thread::Builder::new()
                .name(format!("terminal-{}", kind.as_str()))
                .spawn(move || {
                    worker_main(kind, rx, &shared, &cancel, &shutdown, timeout, max_output)
                })
                .ok()
        };

        Self {
            shared,
            cancel,
            shutdown,
            commands: Some(tx),
            worker,
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn worker_main(
    kind: ShellKind,
    rx: Receiver<WorkerMsg>,
    shared: &Mutex<Shared>,
    cancel: &AtomicBool,
    shutdown: &AtomicBool,
    timeout: Duration,
    max_output: usize,
) {
    let mut session: Option<ShellSession> = None;
    let mut seq: u64 = 0;

    while let Ok(msg) = rx.recv() {
        if shutdown.load(Ordering::SeqCst) {
            break;
        }
        match msg {
            WorkerMsg::Exec(command) => {
                seq += 1;
                run_one_command(
                    kind, &command, seq, shared, cancel, shutdown, &mut session, timeout,
                    max_output,
                );
            }
        }
    }

    if let Some(mut s) = session.take() {
        s.kill_tree();
    }
    let mut state = lock(shared);
    if state.running {
        state.running = false;
        state.cancelled = true;
    }
    state.alive = false;
}

enum StopReason {
    Cancelled,
    TimedOut,
    Shutdown,
    SessionEnded,
}

#[allow(clippy::too_many_arguments)]
fn run_one_command(
    kind: ShellKind,
    command: &str,
    seq: u64,
    shared: &Mutex<Shared>,
    cancel: &AtomicBool,
    shutdown: &AtomicBool,
    session: &mut Option<ShellSession>,
    timeout: Duration,
    max_output: usize,
) {
    if session.is_none() {
        match spawn_session(kind) {
            Ok(spawned) => {
                lock(shared).alive = true;
                *session = Some(spawned);
            }
            Err(err) => {
                let mut state = lock(shared);
                state.running = false;
                state.alive = false;
                state.message = Some(format!(
                    "Could not start {}: {err}",
                    kind.display_name()
                ));
                return;
            }
        }
    }

    let marker = format!("__PCREMOTE_END_{}_{}__:", std::process::id(), seq);
    let sess = session.as_mut().expect("session was just spawned");

    let payload: Vec<u8> = match kind {
        ShellKind::PowerShell => {
            let json = json!({ "marker": marker, "command": command }).to_string();
            let mut line = STANDARD.encode(json.as_bytes()).into_bytes();
            line.extend_from_slice(b"\r\n");
            line
        }
        ShellKind::Cmd => {
            let mut text = String::with_capacity(command.len() + marker.len() + 32);
            text.push_str(command);
            text.push_str("\r\n");
            text.push_str("echo ");
            text.push_str(&marker);
            text.push_str("%ERRORLEVEL%\r\n");
            text.into_bytes()
        }
    };

    if let Err(err) = sess
        .stdin
        .write_all(&payload)
        .and_then(|_| sess.stdin.flush())
    {
        let mut state = lock(shared);
        state.running = false;
        state.alive = false;
        state.message = Some(format!(
            "{} session ended before the command could be sent: {err}",
            kind.display_name()
        ));
        // The child is already unusable; the next command starts a fresh one.
        drop(state);
        if let Some(mut dead) = session.take() {
            let _ = dead.child.kill();
            let _ = dead.child.wait();
        }
        return;
    }

    let mut pending = std::mem::take(&mut sess.leftover);
    let mut decoder = Utf8Decoder::default();
    let mut marker_seen = false;
    let mut exit_code: Option<i32> = None;
    let mut stop: Option<StopReason> = None;
    let deadline = Instant::now() + timeout;

    loop {
        if shutdown.load(Ordering::SeqCst) {
            stop = Some(StopReason::Shutdown);
            break;
        }
        if cancel.load(Ordering::SeqCst) {
            stop = Some(StopReason::Cancelled);
            break;
        }
        if Instant::now() >= deadline {
            stop = Some(StopReason::TimedOut);
            break;
        }

        match sess.rx.recv_timeout(POLL_SLICE) {
            Ok(StreamEvent::Stdout(chunk)) => {
                pending.extend_from_slice(&chunk);
                if marker_seen {
                    if let Some((nl, code)) = parse_marker_tail(&pending, marker.len()) {
                        sess.leftover = pending[nl + 1..].to_vec();
                        exit_code = Some(code);
                        break;
                    }
                } else if let Some(pos) = find_bytes(&pending, marker.as_bytes()) {
                    publish_bytes(shared, &mut decoder, &pending[..pos], max_output);
                    pending.drain(..pos);
                    marker_seen = true;
                    if let Some((nl, code)) = parse_marker_tail(&pending, marker.len()) {
                        sess.leftover = pending[nl + 1..].to_vec();
                        exit_code = Some(code);
                        break;
                    }
                } else {
                    // Keep a possible partial marker at the tail for the next chunk.
                    let keep = marker.len().saturating_sub(1).min(pending.len());
                    let emit_len = pending.len() - keep;
                    if emit_len > 0 {
                        publish_bytes(shared, &mut decoder, &pending[..emit_len], max_output);
                        pending.drain(..emit_len);
                    }
                }
            }
            Ok(StreamEvent::Stderr(chunk)) => {
                publish_bytes(shared, &mut decoder, &chunk, max_output);
            }
            Ok(StreamEvent::StdoutEof) => {
                // Give the stderr reader a moment so final CMD error lines are
                // not lost, then treat the session as ended.
                let settle = Instant::now() + Duration::from_millis(150);
                while Instant::now() < settle {
                    match sess.rx.try_recv() {
                        Ok(StreamEvent::Stderr(chunk)) => {
                            publish_bytes(shared, &mut decoder, &chunk, max_output);
                        }
                        Ok(StreamEvent::Stdout(chunk)) => {
                            publish_bytes(shared, &mut decoder, &chunk, max_output);
                        }
                        Ok(StreamEvent::StdoutEof) | Ok(StreamEvent::StderrEof) => {}
                        Err(_) => break,
                    }
                }
                stop = Some(StopReason::SessionEnded);
                break;
            }
            Ok(StreamEvent::StderrEof) => {}
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => {
                stop = Some(StopReason::SessionEnded);
                break;
            }
        }
    }

    // The marker line only proves stdout finished; stderr is a separate pipe
    // read by its own thread. Wait briefly for queued stderr so CMD error
    // lines are not cut off at the moment the marker is parsed.
    if stop.is_none() {
        let mut quiet_until = Instant::now() + Duration::from_millis(25);
        loop {
            let now = Instant::now();
            if now >= quiet_until {
                break;
            }
            match sess.rx.recv_timeout(quiet_until - now) {
                Ok(StreamEvent::Stderr(chunk)) => {
                    publish_bytes(shared, &mut decoder, &chunk, max_output);
                    quiet_until = Instant::now() + Duration::from_millis(15);
                }
                Ok(StreamEvent::Stdout(chunk)) => {
                    // Output after the marker line (e.g. from a background
                    // job) is held for the next command.
                    sess.leftover.extend_from_slice(&chunk);
                }
                Ok(StreamEvent::StdoutEof) | Ok(StreamEvent::StderrEof) => {}
                Err(_) => break,
            }
        }
    }

    // Flush text that was held back (never for a completed marker frame).
    if !matches!(stop, None) {
        let unflushed: &[u8] = if marker_seen { &[] } else { &pending[..] };
        if !unflushed.is_empty() {
            publish_bytes(shared, &mut decoder, unflushed, max_output);
        }
    }
    let mut tail = String::new();
    decoder.finish(&mut tail);
    append_text(shared, &tail, max_output);

    match stop {
        None => {
            // Marker line received: the command completed and the shell is
            // ready for the next one.
            let mut state = lock(shared);
            state.exit_code = exit_code;
            state.running = false;
            state.alive = true;
        }
        Some(StopReason::Cancelled) | Some(StopReason::TimedOut) | Some(StopReason::Shutdown) => {
            if let Some(mut running) = session.take() {
                running.kill_tree();
            }
            let mut state = lock(shared);
            state.running = false;
            state.alive = false;
            if matches!(stop, Some(StopReason::TimedOut)) {
                state.timed_out = true;
            } else {
                state.cancelled = true;
            }
        }
        Some(StopReason::SessionEnded) => {
            // `exit`, `Stop-Process -Id $PID`, a crash, ...: reap the process.
            if let Some(mut ended) = session.take() {
                let _ = ended.child.try_wait();
                let _ = ended.child.kill();
                let _ = ended.child.wait();
            }
            let mut state = lock(shared);
            state.running = false;
            state.alive = false;
        }
    }
}

fn spawn_session(kind: ShellKind) -> std::io::Result<ShellSession> {
    let mut command = match kind {
        ShellKind::PowerShell => {
            let encoded = STANDARD.encode(utf16le(POWERSHELL_LOOP));
            let mut cmd = Command::new("powershell.exe");
            cmd.args([
                "-NoLogo",
                "-NoProfile",
                "-NoExit",
                "-ExecutionPolicy",
                "Bypass",
                "-EncodedCommand",
                &encoded,
            ]);
            cmd.stderr(Stdio::null());
            cmd
        }
        ShellKind::Cmd => {
            let mut cmd = Command::new("cmd.exe");
            cmd.args(["/D", "/Q", "/K", "@echo off"]);
            // An empty prompt keeps stdout limited to command output.
            cmd.env("PROMPT", "");
            cmd
        }
    };
    command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(if kind == ShellKind::Cmd {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .creation_flags(CREATE_NO_WINDOW);

    let mut child = command.spawn()?;
    let pid = child.id();
    let stdin = child
        .stdin
        .take()
        .ok_or_else(|| std::io::Error::other("shell stdin unavailable"))?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| std::io::Error::other("shell stdout unavailable"))?;
    let stderr = child.stderr.take();
    let (tx, rx) = mpsc::channel::<StreamEvent>();

    spawn_reader(stdout, tx.clone(), true);
    if let Some(stderr) = stderr {
        spawn_reader(stderr, tx.clone(), false);
    }
    drop(tx);

    Ok(ShellSession {
        child,
        stdin,
        rx,
        leftover: Vec::new(),
        pid,
    })
}

fn spawn_reader(mut stream: impl Read + Send + 'static, tx: Sender<StreamEvent>, is_stdout: bool) {
    let _ = thread::Builder::new()
        .name("terminal-reader".to_string())
        .spawn(move || {
            let mut buf = [0u8; 4096];
            loop {
                match stream.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        let event = if is_stdout {
                            StreamEvent::Stdout(buf[..n].to_vec())
                        } else {
                            StreamEvent::Stderr(buf[..n].to_vec())
                        };
                        if tx.send(event).is_err() {
                            return;
                        }
                    }
                    Err(_) => break,
                }
            }
            let _ = tx.send(if is_stdout {
                StreamEvent::StdoutEof
            } else {
                StreamEvent::StderrEof
            });
        });
}

fn utf16le(text: &str) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(text.len() * 2);
    for unit in text.encode_utf16() {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    bytes
}

fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack.windows(needle.len()).position(|w| w == needle)
}

/// `pending` starts with the marker token; parses the rest of that line
/// (`<exit code>\r\n`). Returns the newline position and the exit code.
fn parse_marker_tail(pending: &[u8], marker_len: usize) -> Option<(usize, i32)> {
    if pending.len() < marker_len {
        return None;
    }
    let rest = &pending[marker_len..];
    let nl = rest.iter().position(|&b| b == b'\n')?;
    let code_text = String::from_utf8_lossy(&rest[..nl]);
    let code = code_text.trim().parse::<i32>().unwrap_or(0);
    Some((marker_len + nl, code))
}

/// Incremental UTF-8 decoder: chunks from a pipe can split a multi-byte
/// character (Arabic text, box drawing, ...); incomplete tails wait for more.
#[derive(Default)]
struct Utf8Decoder {
    pending: Vec<u8>,
}

impl Utf8Decoder {
    fn push(&mut self, bytes: &[u8], out: &mut String) {
        self.pending.extend_from_slice(bytes);
        loop {
            let (valid, error_len) = match std::str::from_utf8(&self.pending) {
                Ok(text) => {
                    out.push_str(text);
                    self.pending.clear();
                    break;
                }
                Err(err) => (err.valid_up_to(), err.error_len()),
            };
            if valid > 0 {
                if let Ok(text) = std::str::from_utf8(&self.pending[..valid]) {
                    out.push_str(text);
                }
                self.pending.drain(..valid);
            }
            match error_len {
                Some(invalid) => {
                    out.push('\u{FFFD}');
                    self.pending.drain(..invalid);
                }
                // Incomplete trailing sequence: wait for the next chunk.
                None => break,
            }
        }
    }

    fn finish(&mut self, out: &mut String) {
        if !self.pending.is_empty() {
            out.push_str(&String::from_utf8_lossy(&self.pending));
            self.pending.clear();
        }
    }
}

fn publish_bytes(
    shared: &Mutex<Shared>,
    decoder: &mut Utf8Decoder,
    bytes: &[u8],
    max_output: usize,
) {
    if bytes.is_empty() {
        return;
    }
    let mut text = String::new();
    decoder.push(bytes, &mut text);
    append_text(shared, &text, max_output);
}

fn append_text(shared: &Mutex<Shared>, text: &str, max_output: usize) {
    if text.is_empty() {
        return;
    }
    let mut state = lock(shared);
    let remaining = max_output.saturating_sub(state.output.len());
    if remaining == 0 {
        state.truncated = true;
        return;
    }
    if text.len() <= remaining {
        state.output.push_str(text);
        return;
    }
    let mut cut = remaining;
    while cut > 0 && !text.is_char_boundary(cut) {
        cut -= 1;
    }
    state.output.push_str(&text[..cut]);
    state.truncated = true;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run_command(manager: &TerminalManager, shell: ShellKind, command: &str) -> (String, OutputChunk) {
        manager
            .exec(shell, command.to_string())
            .unwrap_or_else(|err| panic!("exec failed: {err:?}"));
        let deadline = Instant::now() + Duration::from_secs(30);
        let mut output = String::new();
        let mut offset = 0u64;
        loop {
            let chunk = manager.poll(shell, offset).expect("poll");
            output.push_str(&chunk.output);
            offset = chunk.next;
            if !chunk.running {
                return (output, chunk);
            }
            assert!(Instant::now() < deadline, "command did not finish: {command}");
            thread::sleep(Duration::from_millis(15));
        }
    }

    #[test]
    fn parses_supported_shells() {
        assert_eq!(ShellKind::parse("powershell"), Some(ShellKind::PowerShell));
        assert_eq!(ShellKind::parse("  PowerShell "), Some(ShellKind::PowerShell));
        assert_eq!(ShellKind::parse("cmd"), Some(ShellKind::Cmd));
        assert_eq!(ShellKind::parse("CMD"), Some(ShellKind::Cmd));
        assert_eq!(ShellKind::parse("bash"), None);
        assert_eq!(ShellKind::parse(""), None);
        assert_eq!(ShellKind::PowerShell.as_str(), "powershell");
        assert_eq!(ShellKind::Cmd.as_str(), "cmd");
    }

    #[test]
    fn decodes_utf8_split_across_chunks() {
        let arabic = "مرحبا".as_bytes();
        // The first byte of "م" cannot be decoded on its own.
        let (first, second) = arabic.split_at(1);
        let mut decoder = Utf8Decoder::default();
        let mut out = String::new();
        decoder.push(first, &mut out);
        assert!(out.is_empty(), "incomplete character must wait");
        decoder.push(second, &mut out);
        assert_eq!(out, "مرحبا");
        // A complete prefix is emitted at once, the incomplete tail waits.
        let (first, second) = arabic.split_at(3);
        let mut decoder = Utf8Decoder::default();
        let mut out = String::new();
        decoder.push(first, &mut out);
        assert_eq!(out, "م");
        decoder.push(second, &mut out);
        assert_eq!(out, "مرحبا");
        // Invalid bytes become a replacement character and decoding continues.
        let mut out = String::new();
        let mut decoder = Utf8Decoder::default();
        decoder.push(b"a\xffb", &mut out);
        assert_eq!(out, "a\u{FFFD}b");
    }

    #[test]
    fn parses_marker_lines() {
        let marker = "__PCREMOTE_END_1_2__:";
        let mut pending = marker.as_bytes().to_vec();
        pending.extend_from_slice(b"7\r\nrest");
        let (nl, code) = parse_marker_tail(&pending, marker.len()).expect("marker parsed");
        assert_eq!(nl, marker.len() + 2);
        assert_eq!(code, 7);
        assert_eq!(&pending[nl + 1..], b"rest");
        // Missing newline: wait for more output.
        let partial = marker.as_bytes().to_vec();
        assert!(parse_marker_tail(&partial, marker.len()).is_none());
        // Non-numeric exit code falls back to 0.
        let mut odd = marker.as_bytes().to_vec();
        odd.extend_from_slice(b"?\r\n");
        assert_eq!(parse_marker_tail(&odd, marker.len()).unwrap().1, 0);
    }

    #[test]
    fn cmd_runs_commands_keeps_state_and_reports_errors() {
        let manager = TerminalManager::new();

        let (output, done) = run_command(&manager, ShellKind::Cmd, "echo hello-cmd");
        assert!(output.contains("hello-cmd"), "output: {output:?}");
        assert!(done.alive && done.exit_code == Some(0) && !done.timed_out);
        assert_eq!(run_command(&manager, ShellKind::Cmd, "echo second").0, "second\r\n");

        // Errors on stderr are captured too.
        let (output, done) = run_command(&manager, ShellKind::Cmd, "pcremote_no_such_command_xyz");
        assert!(
            output.to_lowercase().contains("not recognized"),
            "stderr should be captured: {output:?}"
        );
        assert!(done.alive);

        // Exit codes of native commands are reported and state (cd) persists.
        let (_, done) = run_command(&manager, ShellKind::Cmd, "cmd /c \"exit /b 3\"");
        assert_eq!(done.exit_code, Some(3));
        let (output, _) = run_command(&manager, ShellKind::Cmd, "cd /d C:\\Windows & cd");
        assert!(output.to_lowercase().contains("c:\\windows"), "output: {output:?}");
        let (output, _) = run_command(&manager, ShellKind::Cmd, "cd");
        assert!(output.to_lowercase().contains("c:\\windows"), "cwd persisted: {output:?}");

        // UTF-8 text passes through `echo` unchanged.
        let (output, _) = run_command(&manager, ShellKind::Cmd, "echo مرحبا");
        assert_eq!(output.trim(), "مرحبا");
    }

    #[test]
    fn powershell_runs_commands_keeps_state_and_survives_errors() {
        let manager = TerminalManager::new();

        let (output, done) = run_command(&manager, ShellKind::PowerShell, "Write-Output 'hello-ps'");
        assert!(output.contains("hello-ps"), "output: {output:?}");
        assert!(done.alive && done.exit_code == Some(0), "state: {done:?}");

        // Variables, functions and the working directory survive between calls.
        let (output, _) = run_command(&manager, ShellKind::PowerShell, "$pcremote_x = 41; function pcremote_double($n) { $n * 2 }");
        assert_eq!(output.trim(), "");
        let (output, _) = run_command(&manager, ShellKind::PowerShell, "$pcremote_x + 1; pcremote_double 21");
        let lines: Vec<&str> = output.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
        assert_eq!(lines, vec!["42", "42"]);

        // Multi-line blocks and Arabic output.
        let (output, _) = run_command(&manager, ShellKind::PowerShell, "if ($true) {\n  Write-Output 'block-ok'\n}");
        assert!(output.contains("block-ok"), "output: {output:?}");
        let (output, _) = run_command(&manager, ShellKind::PowerShell, "Write-Output 'مرحبا'");
        assert_eq!(output.trim(), "مرحبا");

        // Native exit code.
        let (output, done) = run_command(&manager, ShellKind::PowerShell, "cmd /c \"echo native-out & exit /b 4\"");
        assert!(output.contains("native-out"), "output: {output:?}");
        assert_eq!(done.exit_code, Some(4));

        // A command whose last line has no trailing newline is still framed
        // correctly (the marker follows directly on the same line).
        let (output, done) = run_command(&manager, ShellKind::PowerShell, "Write-Host -NoNewline 'partial-'");
        assert_eq!(output, "partial-");
        assert_eq!(done.exit_code, Some(0));
        assert!(done.alive);

        // Cmdlet errors are visible as text, terminating errors are caught, and
        // the session keeps working afterwards.
        let (output, done) = run_command(&manager, ShellKind::PowerShell, "Get-Item C:\\pcremote_missing_path_xyz");
        assert!(output.contains("pcremote_missing_path_xyz"), "error output: {output:?}");
        assert!(done.alive);
        let (output, done) = run_command(&manager, ShellKind::PowerShell, "throw 'pcremote-boom'");
        assert!(output.contains("pcremote-boom"), "throw output: {output:?}");
        assert!(done.alive);
        let (output, _) = run_command(&manager, ShellKind::PowerShell, "Write-Output 'still-alive'");
        assert!(output.contains("still-alive"), "output: {output:?}");
    }

    #[test]
    fn exit_command_ends_the_session_and_next_command_restarts_it() {
        let manager = TerminalManager::new();
        run_command(&manager, ShellKind::Cmd, "echo before-exit");
        let (output, done) = run_command(&manager, ShellKind::Cmd, "exit");
        assert!(!done.alive, "session should be reported as ended: {done:?}");
        assert!(done.exit_code.is_none());
        assert!(!output.contains("before-exit"), "output belongs to the new command only");
        let (output, done) = run_command(&manager, ShellKind::Cmd, "echo after-exit");
        assert!(output.contains("after-exit"), "output: {output:?}");
        assert!(done.alive, "a fresh session should be running");
    }

    #[test]
    fn busy_shell_rejects_second_command_and_cancel_stops_it() {
        let manager = TerminalManager::new();
        manager
            .exec(ShellKind::Cmd, "ping -n 20 127.0.0.1 >nul".to_string())
            .expect("first command accepted");
        thread::sleep(Duration::from_millis(150));

        assert_eq!(
            manager.exec(ShellKind::Cmd, "echo nope".to_string()),
            Err(TerminalError::Busy)
        );
        // The other shell is independent and still accepts commands.
        let (output, _) = run_command(&manager, ShellKind::PowerShell, "Write-Output 'other-shell'");
        assert!(output.contains("other-shell"));

        assert!(manager.cancel(ShellKind::Cmd));
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let chunk = manager.poll(ShellKind::Cmd, 0).unwrap();
            if !chunk.running {
                assert!(chunk.cancelled, "state: {chunk:?}");
                assert!(!chunk.alive);
                break;
            }
            assert!(Instant::now() < deadline, "cancel did not stop the command");
            thread::sleep(Duration::from_millis(20));
        }
        assert!(!manager.cancel(ShellKind::Cmd), "nothing running after cancel");

        let (output, done) = run_command(&manager, ShellKind::Cmd, "echo back-again");
        assert!(output.contains("back-again"));
        assert!(done.alive);
    }

    #[test]
    fn timeout_stops_a_long_command() {
        let manager = TerminalManager::with_options(Duration::from_millis(700), MAX_OUTPUT_BYTES);
        let start = Instant::now();
        let (_, done) = run_command(&manager, ShellKind::Cmd, "ping -n 20 127.0.0.1 >nul");
        assert!(done.timed_out, "state: {done:?}");
        assert!(!done.alive);
        assert!(start.elapsed() < Duration::from_secs(10), "timeout was not applied");
        let (output, _) = run_command(&manager, ShellKind::Cmd, "echo after-timeout");
        assert!(output.contains("after-timeout"));
    }

    #[test]
    fn long_output_is_truncated_but_command_finishes() {
        let cap = 40;
        let manager = TerminalManager::with_options(Duration::from_secs(20), cap);
        let (output, done) = run_command(
            &manager,
            ShellKind::Cmd,
            "echo 0123456789 & echo 0123456789 & echo 0123456789 & echo 0123456789 & echo end-marker",
        );
        assert!(done.truncated, "state: {done:?}");
        assert!(done.alive && !done.timed_out);
        assert!(output.len() <= cap, "output len {}: {output:?}", output.len());
        assert_eq!(output.len(), cap);
        assert!(!output.contains("end-marker"));
    }

    #[test]
    fn poll_returns_only_new_output_from_offset() {
        let manager = TerminalManager::new();
        manager
            .exec(
                ShellKind::PowerShell,
                "1..3 | ForEach-Object { Write-Output ('line-' + $_); Start-Sleep -Milliseconds 200 }".to_string(),
            )
            .unwrap();

        let mut collected = String::new();
        let mut offset = 0u64;
        let mut saw_partial_before_finish = false;
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            let chunk = manager.poll(ShellKind::PowerShell, offset).unwrap();
            assert_eq!(chunk.output.len() as u64, chunk.next - offset, "chunk matches offset delta");
            if chunk.running && !chunk.output.is_empty() {
                saw_partial_before_finish = true;
            }
            collected.push_str(&chunk.output);
            offset = chunk.next;
            if !chunk.running {
                break;
            }
            assert!(Instant::now() < deadline);
            thread::sleep(Duration::from_millis(25));
        }
        assert!(saw_partial_before_finish, "output should stream while the command runs");
        assert!(collected.contains("line-1") && collected.contains("line-2") && collected.contains("line-3"));
        // Polling again at the final offset returns nothing new.
        let idle = manager.poll(ShellKind::PowerShell, offset).unwrap();
        assert!(idle.output.is_empty() && !idle.running && idle.exit_code == Some(0));
    }

    #[test]
    fn dropping_the_manager_stops_the_shells() {
        let manager = TerminalManager::with_options(Duration::from_secs(30), MAX_OUTPUT_BYTES);
        manager.exec(ShellKind::Cmd, "ping -n 30 127.0.0.1 >nul".to_string()).unwrap();
        thread::sleep(Duration::from_millis(150));
        let start = Instant::now();
        drop(manager);
        assert!(start.elapsed() < Duration::from_secs(10), "drop should not hang");
    }
}
