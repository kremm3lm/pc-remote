//! In-app self update for the Windows agent.
//!
//! The agent checks a small JSON manifest hosted by the relay Worker
//! (`<relay>/updates/agent/latest.json`), downloads the new executable into
//! its own folder, verifies its SHA-256 against the manifest, swaps the
//! running executable (Windows lets a running .exe be renamed) and asks the
//! window to close. The main thread then starts the new executable after the
//! HTTP server has released its port. `agent_config.json` is never touched,
//! so the PIN, stream settings and online pairing survive the update.

use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use reqwest::blocking::Client;
use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::netmode::{NetMode, BLOCKED_ERROR};

/// Upper bound for an update download; the agent exe is ~1.6 MB.
pub const MAX_UPDATE_BYTES: u64 = 64 * 1024 * 1024;
const MAX_MANIFEST_BYTES: usize = 64 * 1024;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const MANIFEST_TIMEOUT: Duration = Duration::from_secs(15);
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(180);

/// State of the agent's self-update, shared between the updater thread and
/// the window timer. The window maps each state to localized text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpdateState {
    Idle,
    Checking,
    UpToDate { version: String },
    Downloading { version: String, percent: u8 },
    Installing { version: String },
    Restarting { version: String },
    Failed { message: String },
}

impl UpdateState {
    /// True while an update attempt is in progress. The window ignores
    /// clicks on the Update button during these states.
    pub fn is_busy(&self) -> bool {
        matches!(
            self,
            UpdateState::Checking
                | UpdateState::Downloading { .. }
                | UpdateState::Installing { .. }
                | UpdateState::Restarting { .. }
        )
    }

    /// One-line status for the console (`--update`).
    pub fn cli_line(&self) -> Option<String> {
        match self {
            UpdateState::Idle => None,
            UpdateState::Checking => Some("Checking for updates...".to_string()),
            UpdateState::UpToDate { version } => {
                Some(format!("Already up to date: v{version}"))
            }
            UpdateState::Downloading { version, percent } => {
                Some(format!("Downloading v{version}... {percent}%"))
            }
            UpdateState::Installing { version } => Some(format!("Installing v{version}...")),
            UpdateState::Restarting { version } => Some(format!("Updated to v{version}.")),
            UpdateState::Failed { message } => Some(format!("Update failed: {message}")),
        }
    }
}

/// Manifest served at `<updates-base>/agent/latest.json`.
#[derive(Debug, Clone, Deserialize)]
pub struct AgentRelease {
    pub version: String,
    #[serde(default)]
    pub notes: String,
    /// Absolute URL, or a path relative to the update base.
    pub url: String,
    pub sha256: String,
    #[serde(default)]
    pub size: u64,
}

/// What an update attempt did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdateOutcome {
    pub updated: bool,
    pub previous: String,
    pub version: String,
}

/// Shared handle used by the GUI button and the window timer.
pub struct Updater {
    base_url: String,
    target_exe: PathBuf,
    current_version: String,
    state: Mutex<UpdateState>,
    net: Arc<NetMode>,
}

impl Updater {
    pub fn new(
        base_url: String,
        target_exe: PathBuf,
        current_version: String,
        net: Arc<NetMode>,
    ) -> Arc<Self> {
        Arc::new(Self {
            base_url: base_url.trim_end_matches('/').to_string(),
            target_exe,
            current_version,
            state: Mutex::new(UpdateState::Idle),
            net,
        })
    }

    pub fn state(&self) -> UpdateState {
        self.state
            .lock()
            .unwrap_or_else(|err| err.into_inner())
            .clone()
    }

    fn set_state(&self, next: UpdateState) {
        *self.state.lock().unwrap_or_else(|err| err.into_inner()) = next;
    }

    /// True once the new executable is in place and the window should close
    /// so the main thread can start it after the server stops.
    pub fn restart_requested(&self) -> bool {
        matches!(self.state(), UpdateState::Restarting { .. })
    }

    /// Clears a "blocked by Local-only mode" failure once internet is allowed
    /// again, so the card returns to its normal idle text.
    pub fn clear_blocked(&self) {
        let mut state = self.state.lock().unwrap_or_else(|err| err.into_inner());
        if let UpdateState::Failed { message } = &*state {
            if message == BLOCKED_ERROR {
                *state = UpdateState::Idle;
            }
        }
    }

    /// Starts a background update attempt. Safe to call from the UI thread:
    /// the network and disk work run on a plain OS thread. While Local-only
    /// mode is on, no request is made and the card shows a blocked message.
    pub fn request_update(self: &Arc<Self>) {
        if self.net.local_only() {
            self.set_state(UpdateState::Failed {
                message: BLOCKED_ERROR.to_string(),
            });
            return;
        }
        {
            let mut state = self.state.lock().unwrap_or_else(|err| err.into_inner());
            if state.is_busy() {
                return;
            }
            *state = UpdateState::Checking;
        }
        let updater = Arc::clone(self);
        let spawned = thread::Builder::new()
            .name("agent-updater".to_string())
            .spawn(move || {
                let mut emit = |next: UpdateState| updater.set_state(next);
                if let Err(message) = perform_update(
                    &updater.base_url,
                    &updater.target_exe,
                    &updater.current_version,
                    &updater.net,
                    &mut emit,
                ) {
                    updater.set_state(UpdateState::Failed { message });
                }
            });
        if let Err(err) = spawned {
            self.set_state(UpdateState::Failed {
                message: format!("could not start the update thread: {err}"),
            });
        }
    }
}

fn http_client() -> Result<Client, String> {
    Client::builder()
        .connect_timeout(CONNECT_TIMEOUT)
        .user_agent(format!("pc-remote-agent/{}", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|err| format!("HTTP client error: {err}"))
}

fn manifest_url(base_url: &str) -> String {
    format!("{}/agent/latest.json", base_url.trim_end_matches('/'))
}

fn manifest_url_for_base(base_url: &str) -> Result<reqwest::Url, String> {
    let url = reqwest::Url::parse(&manifest_url(base_url))
        .map_err(|err| format!("invalid update server URL: {err}"))?;
    validate_update_url(&url)?;
    Ok(url)
}

fn is_loopback_host(host: &str) -> bool {
    let host = host.trim_matches(|c| c == '[' || c == ']').to_ascii_lowercase();
    host == "localhost" || host == "::1" || host.starts_with("127.")
}

/// Updates must travel over HTTPS. Plain HTTP is accepted only for loopback
/// addresses so local tests (and local relays) still work.
fn validate_update_url(url: &reqwest::Url) -> Result<(), String> {
    if !url.username().is_empty() || url.password().is_some() {
        return Err("update URL must not contain credentials".to_string());
    }
    match url.scheme() {
        "https" => Ok(()),
        "http" if is_loopback_host(url.host_str().unwrap_or("")) => Ok(()),
        "http" => Err("update URL must use HTTPS".to_string()),
        _ => Err("unsupported update URL scheme".to_string()),
    }
}

/// Resolves the manifest's download URL against the update base and rejects
/// insecure or malformed targets.
pub fn resolve_download_url(base_url: &str, raw: &str) -> Result<String, String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Err("update manifest has no download URL".to_string());
    }
    let resolved = if raw.starts_with("https://") || raw.starts_with("http://") {
        reqwest::Url::parse(raw).map_err(|err| format!("invalid download URL: {err}"))?
    } else {
        let base = manifest_url_for_base(base_url)?;
        base.join(raw)
            .map_err(|err| format!("invalid download URL: {err}"))?
    };
    validate_update_url(&resolved)?;
    Ok(resolved.to_string())
}

/// Numeric version components; a leading `v` and any `-prerelease`/`+build`
/// suffix are ignored ("1.3.0" -> [1, 3, 0]).
fn parse_version(raw: &str) -> Option<Vec<u64>> {
    let clean = raw.trim().trim_start_matches(['v', 'V']);
    let clean = clean.split(['-', '+']).next().unwrap_or("");
    let mut parts = Vec::new();
    for part in clean.split('.') {
        if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        parts.push(part.parse::<u64>().ok()?);
    }
    if parts.is_empty() {
        return None;
    }
    while parts.len() < 3 {
        parts.push(0);
    }
    Some(parts)
}

/// True when `remote` is a strictly newer numeric version than `current`.
pub fn is_newer_version(remote: &str, current: &str) -> Result<bool, String> {
    let remote_parts =
        parse_version(remote).ok_or_else(|| format!("invalid update version: {remote}"))?;
    let current_parts =
        parse_version(current).ok_or_else(|| format!("invalid current version: {current}"))?;
    let len = remote_parts.len().max(current_parts.len());
    for i in 0..len {
        let r = remote_parts.get(i).copied().unwrap_or(0);
        let c = current_parts.get(i).copied().unwrap_or(0);
        if r != c {
            return Ok(r > c);
        }
    }
    Ok(false)
}

fn hex_digest(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        use std::fmt::Write;
        let _ = write!(&mut out, "{byte:02x}");
    }
    out
}

/// Lower-case hex SHA-256, matching the manifest's `sha256` field.
#[cfg(test)]
pub fn sha256_hex(bytes: &[u8]) -> String {
    hex_digest(&Sha256::digest(bytes))
}

fn fetch_manifest_with(client: &Client, base_url: &str) -> Result<AgentRelease, String> {
    let url = manifest_url_for_base(base_url)?;
    let resp = client
        .get(url)
        .timeout(MANIFEST_TIMEOUT)
        .header("cache-control", "no-cache")
        .send()
        .map_err(|err| format!("could not reach the update server: {err}"))?;
    let status = resp.status();
    if !status.is_success() {
        return Err(format!("update server returned HTTP {}", status.as_u16()));
    }
    let text = resp
        .text()
        .map_err(|err| format!("could not read the update manifest: {err}"))?;
    if text.len() > MAX_MANIFEST_BYTES {
        return Err("update manifest is too large".to_string());
    }
    let mut release: AgentRelease = serde_json::from_str(&text)
        .map_err(|err| format!("invalid update manifest: {err}"))?;
    release.version = release.version.trim().trim_start_matches(['v', 'V']).to_string();
    if parse_version(&release.version).is_none() {
        return Err("update manifest has an invalid version".to_string());
    }
    release.sha256 = release.sha256.trim().to_ascii_lowercase();
    if release.sha256.len() != 64
        || !release.sha256.bytes().all(|byte| byte.is_ascii_hexdigit())
    {
        return Err("update manifest has an invalid sha256".to_string());
    }
    if release.size > MAX_UPDATE_BYTES {
        return Err("update is too large".to_string());
    }
    release.url = resolve_download_url(base_url, &release.url)?;
    Ok(release)
}

/// Fetches the JSON manifest only (used by `--check-update`).
pub fn fetch_manifest(base_url: &str) -> Result<AgentRelease, String> {
    let client = http_client()?;
    fetch_manifest_with(&client, base_url)
}

/// Temporary file next to the target executable where the download lands.
fn staged_path(target: &Path) -> PathBuf {
    let mut name = target.as_os_str().to_os_string();
    name.push(".download");
    PathBuf::from(name)
}

fn old_paths(target: &Path) -> Vec<PathBuf> {
    let mut paths = Vec::with_capacity(10);
    let mut base = target.as_os_str().to_os_string();
    base.push(".old");
    paths.push(PathBuf::from(&base));
    for i in 1..10 {
        let mut name = base.clone();
        name.push(format!(".{i}"));
        paths.push(PathBuf::from(name));
    }
    paths
}

#[cfg(test)]
fn old_executable_path(target: &Path) -> PathBuf {
    old_paths(target).remove(0)
}

fn rename_with_retry(from: &Path, to: &Path) -> std::io::Result<()> {
    let mut last = None;
    for attempt in 0..6 {
        match fs::rename(from, to) {
            Ok(()) => return Ok(()),
            Err(err) => {
                last = Some(err);
                if attempt < 5 {
                    thread::sleep(Duration::from_millis(80));
                }
            }
        }
    }
    Err(last.unwrap_or_else(|| std::io::Error::other("rename failed")))
}

fn download_release(
    client: &Client,
    release: &AgentRelease,
    target_exe: &Path,
    net: &NetMode,
    on_state: &mut dyn FnMut(UpdateState),
) -> Result<PathBuf, String> {
    if net.local_only() {
        return Err(BLOCKED_ERROR.to_string());
    }
    let staged = staged_path(target_exe);
    if let Some(parent) = staged.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|err| format!("could not create the update folder: {err}"))?;
        }
    }
    let _ = fs::remove_file(&staged);
    let url = reqwest::Url::parse(&release.url)
        .map_err(|err| format!("invalid download URL: {err}"))?;
    validate_update_url(&url)?;
    let resp = client
        .get(url)
        .timeout(DOWNLOAD_TIMEOUT)
        .send()
        .map_err(|err| format!("could not download the update: {err}"))?;
    let status = resp.status();
    if !status.is_success() {
        return Err(format!(
            "update download returned HTTP {}",
            status.as_u16()
        ));
    }
    let mut resp = resp;
    let declared_size = if release.size > 0 {
        Some(release.size)
    } else {
        resp.content_length()
    };
    if declared_size.unwrap_or(0) > MAX_UPDATE_BYTES {
        return Err("downloaded update is too large".to_string());
    }
    let result = (|| -> Result<(), String> {
        let mut file = File::create(&staged)
            .map_err(|err| format!("could not save the update: {err}"))?;
        let mut hasher = Sha256::new();
        let mut downloaded: u64 = 0;
        let mut buffer = [0u8; 64 * 1024];
        let mut last_percent = 255u8;
        loop {
            if net.local_only() {
                return Err(BLOCKED_ERROR.to_string());
            }
            let read = resp
                .read(&mut buffer)
                .map_err(|err| format!("download failed: {err}"))?;
            if read == 0 {
                break;
            }
            downloaded += read as u64;
            if downloaded > MAX_UPDATE_BYTES {
                return Err("downloaded update is too large".to_string());
            }
            if let Some(limit) = declared_size {
                if downloaded > limit {
                    return Err("update is larger than the manifest says".to_string());
                }
            }
            file.write_all(&buffer[..read])
                .map_err(|err| format!("could not save the update: {err}"))?;
            hasher.update(&buffer[..read]);
            if let Some(total) = declared_size.filter(|total| *total > 0) {
                let percent = ((downloaded.min(total) * 100) / total) as u8;
                if percent != last_percent {
                    last_percent = percent;
                    on_state(UpdateState::Downloading {
                        version: release.version.clone(),
                        percent,
                    });
                }
            }
        }
        file.flush()
            .map_err(|err| format!("could not save the update: {err}"))?;
        file.sync_all()
            .map_err(|err| format!("could not save the update: {err}"))?;
        if release.size > 0 && downloaded != release.size {
            return Err(format!(
                "update size mismatch (expected {}, got {})",
                release.size, downloaded
            ));
        }
        let digest = hex_digest(&hasher.finalize());
        if !digest.eq_ignore_ascii_case(&release.sha256) {
            return Err("update checksum mismatch".to_string());
        }
        Ok(())
    })();
    if let Err(err) = result {
        let _ = fs::remove_file(&staged);
        return Err(err);
    }
    Ok(staged)
}

/// Moves `staged` over `target` (renaming the running executable first on
/// Windows). On failure the original executable is restored when possible.
fn install_staged(target: &Path, staged: &Path) -> Result<Option<PathBuf>, String> {
    if let Some(parent) = target.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|err| format!("could not create the install folder: {err}"))?;
        }
    }
    let had_target = target.exists();
    let mut old_path = None;
    if had_target {
        let mut chosen = None;
        for candidate in old_paths(target) {
            if !candidate.exists() || fs::remove_file(&candidate).is_ok() {
                chosen = Some(candidate);
                break;
            }
        }
        let Some(old) = chosen else {
            return Err("could not free the backup executable path".to_string());
        };
        rename_with_retry(target, &old).map_err(|err| {
            format!("could not replace the running executable: {err}")
        })?;
        old_path = Some(old);
    }
    match rename_with_retry(staged, target) {
        Ok(()) => Ok(old_path),
        Err(err) => {
            if let Some(old) = &old_path {
                let _ = rename_with_retry(old, target);
            }
            Err(format!("could not put the new version in place: {err}"))
        }
    }
}

/// Checks the manifest and (when newer) downloads, verifies and installs the
/// new executable. Does not start it: the caller closes the window/server and
/// starts `target_exe` after returning.
pub fn perform_update(
    base_url: &str,
    target_exe: &Path,
    current_version: &str,
    net: &NetMode,
    on_state: &mut dyn FnMut(UpdateState),
) -> Result<UpdateOutcome, String> {
    if net.local_only() {
        return Err(BLOCKED_ERROR.to_string());
    }
    on_state(UpdateState::Checking);
    let client = http_client()?;
    let release = fetch_manifest_with(&client, base_url)?;
    if net.local_only() {
        return Err(BLOCKED_ERROR.to_string());
    }
    if !is_newer_version(&release.version, current_version)? {
        on_state(UpdateState::UpToDate {
            version: current_version.to_string(),
        });
        return Ok(UpdateOutcome {
            updated: false,
            previous: current_version.to_string(),
            version: current_version.to_string(),
        });
    }
    on_state(UpdateState::Downloading {
        version: release.version.clone(),
        percent: 0,
    });
    let staged = download_release(&client, &release, target_exe, net, on_state)?;
    if net.local_only() {
        let _ = fs::remove_file(&staged);
        return Err(BLOCKED_ERROR.to_string());
    }
    on_state(UpdateState::Installing {
        version: release.version.clone(),
    });
    match install_staged(target_exe, &staged) {
        Ok(_old) => {
            on_state(UpdateState::Restarting {
                version: release.version.clone(),
            });
            Ok(UpdateOutcome {
                updated: true,
                previous: current_version.to_string(),
                version: release.version,
            })
        }
        Err(err) => {
            let _ = fs::remove_file(&staged);
            Err(err)
        }
    }
}

/// Path of the running executable, captured before an update renames it.
pub fn current_exe_path() -> Option<PathBuf> {
    std::env::current_exe().ok()
}

/// A copy of the previous executable is left behind while it is still
/// running. The old process releases it right after this new process starts,
/// so retry removing it in the background for a few seconds.
pub fn cleanup_old_executable(target: &Path) {
    // An interrupted download may have left its staging file behind.
    let _ = fs::remove_file(staged_path(target));
    let leftovers: Vec<PathBuf> = old_paths(target)
        .into_iter()
        .filter(|path| path.exists())
        .collect();
    if leftovers.is_empty() {
        return;
    }
    let mut pending = Vec::new();
    for path in leftovers {
        if fs::remove_file(&path).is_err() && path.exists() {
            pending.push(path);
        }
    }
    if pending.is_empty() {
        return;
    }
    let _ = thread::Builder::new()
        .name("agent-update-cleanup".to_string())
        .spawn(move || {
            for _ in 0..40 {
                thread::sleep(Duration::from_millis(500));
                pending.retain(|path| path.exists() && fs::remove_file(path).is_err());
                if pending.is_empty() {
                    return;
                }
            }
        });
}

/// Starts the freshly installed executable (no arguments -> normal GUI
/// mode) from the folder that holds its config file.
pub fn spawn_restarted_agent(target_exe: &Path) -> Result<(), String> {
    let mut command = Command::new(target_exe);
    if let Some(dir) = target_exe.parent() {
        if !dir.as_os_str().is_empty() {
            command.current_dir(dir);
        }
    }
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|err| format!("Could not restart the updated agent: {err}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::net::TcpListener;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "pc-remote-updater-{tag}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn spawn_http_server(routes: HashMap<String, Vec<u8>>) -> (String, thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { break };
                let mut buf = [0u8; 4096];
                let n = stream.read(&mut buf).unwrap_or(0);
                let request = String::from_utf8_lossy(&buf[..n]);
                let path = request
                    .lines()
                    .next()
                    .and_then(|line| line.split_whitespace().nth(1))
                    .unwrap_or("/");
                if let Some(body) = routes.get(path) {
                    let header = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        body.len()
                    );
                    let _ = stream.write_all(header.as_bytes());
                    let _ = stream.write_all(body);
                } else {
                    let _ = stream.write_all(
                        b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                    );
                }
            }
        });
        (format!("http://{addr}/updates"), handle)
    }

    #[test]
    fn version_comparison_handles_padding_and_prefixes() {
        assert!(is_newer_version("1.3.0", "1.2.1").unwrap());
        assert!(!is_newer_version("1.3.0", "1.3.0").unwrap());
        assert!(!is_newer_version("1.2.1", "1.2.1").unwrap());
        assert!(is_newer_version("v1.10.0", "1.9.9").unwrap());
        assert!(is_newer_version("2.0", "1.9.9").unwrap());
        assert!(!is_newer_version("1.3.0", "1.3.0.1").unwrap());
        assert!(is_newer_version("1.3.1-beta", "1.3.0").unwrap());
        assert!(is_newer_version("bogus", "1.0.0").is_err());
    }

    #[test]
    fn download_urls_must_be_https_or_loopback() {
        let base = "https://relay.example/updates";
        assert_eq!(
            resolve_download_url(base, "/updates/agent/pc-remote-agent.exe").unwrap(),
            "https://relay.example/updates/agent/pc-remote-agent.exe"
        );
        assert_eq!(
            resolve_download_url(base, "pc-remote-agent.exe").unwrap(),
            "https://relay.example/updates/agent/pc-remote-agent.exe"
        );
        assert_eq!(
            resolve_download_url(base, "https://cdn.example/agent.exe").unwrap(),
            "https://cdn.example/agent.exe"
        );
        assert!(resolve_download_url(base, "http://relay.example/agent.exe").is_err());
        assert!(resolve_download_url(base, "http://127.0.0.1:9/agent.exe").is_ok());
        assert!(resolve_download_url(base, "ftp://relay.example/agent.exe").is_err());
        assert!(resolve_download_url(base, "https://user:pass@relay.example/agent.exe").is_err());
        assert!(resolve_download_url(base, "").is_err());
    }

    #[test]
    fn sha256_matches_known_vector() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn perform_update_downloads_verifies_and_swaps_the_executable() {
        let dir = temp_dir("swap");
        let target = dir.join("pc-remote-agent.exe");
        fs::write(&target, b"old agent").unwrap();
        let new_exe = b"MZ-new-agent-binary".to_vec();
        let manifest = serde_json::json!({
            "version": "1.3.0",
            "url": "/updates/agent/pc-remote-agent.exe",
            "sha256": sha256_hex(&new_exe),
            "size": new_exe.len(),
            "notes": "test"
        })
        .to_string()
        .into_bytes();
        let mut routes = HashMap::new();
        routes.insert("/updates/agent/latest.json".to_string(), manifest);
        routes.insert("/updates/agent/pc-remote-agent.exe".to_string(), new_exe.clone());
        let (base, server) = spawn_http_server(routes);

        let mut states = Vec::new();
        let mut emit = |state: UpdateState| states.push(state);
        let net = NetMode::new(false);
        let outcome = perform_update(&base, &target, "1.2.1", &net, &mut emit).unwrap();
        assert!(outcome.updated);
        assert_eq!(outcome.previous, "1.2.1");
        assert_eq!(outcome.version, "1.3.0");
        assert_eq!(fs::read(&target).unwrap(), new_exe);
        assert_eq!(fs::read(old_executable_path(&target)).unwrap(), b"old agent");
        assert!(!staged_path(&target).exists());
        assert!(states.contains(&UpdateState::Checking));
        assert!(states
            .iter()
            .any(|state| matches!(state, UpdateState::Downloading { percent: 0, .. })));
        assert!(states.contains(&UpdateState::Installing { version: "1.3.0".to_string() }));
        assert_eq!(
            states.last(),
            Some(&UpdateState::Restarting { version: "1.3.0".to_string() })
        );
        drop(server);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn perform_update_reports_up_to_date_without_touching_the_exe() {
        let dir = temp_dir("current");
        let target = dir.join("pc-remote-agent.exe");
        fs::write(&target, b"agent").unwrap();
        let manifest = serde_json::json!({
            "version": "1.3.0",
            "url": "/updates/agent/pc-remote-agent.exe",
            "sha256": sha256_hex(b"whatever"),
            "size": 8
        })
        .to_string()
        .into_bytes();
        let mut routes = HashMap::new();
        routes.insert("/updates/agent/latest.json".to_string(), manifest);
        routes.insert("/updates/agent/pc-remote-agent.exe".to_string(), b"whatever".to_vec());
        let (base, server) = spawn_http_server(routes);

        let mut states = Vec::new();
        let mut emit = |state: UpdateState| states.push(state);
        let net = NetMode::new(false);
        let outcome = perform_update(&base, &target, "1.3.0", &net, &mut emit).unwrap();
        assert!(!outcome.updated);
        assert_eq!(fs::read(&target).unwrap(), b"agent");
        assert!(!old_executable_path(&target).exists());
        assert_eq!(
            states.last(),
            Some(&UpdateState::UpToDate { version: "1.3.0".to_string() })
        );
        drop(server);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn checksum_mismatch_keeps_the_old_executable_and_removes_the_download() {
        let dir = temp_dir("badhash");
        let target = dir.join("pc-remote-agent.exe");
        fs::write(&target, b"old agent").unwrap();
        let new_exe = b"tampered".to_vec();
        let manifest = serde_json::json!({
            "version": "9.9.9",
            "url": "/updates/agent/pc-remote-agent.exe",
            "sha256": "0".repeat(64),
            "size": new_exe.len()
        })
        .to_string()
        .into_bytes();
        let mut routes = HashMap::new();
        routes.insert("/updates/agent/latest.json".to_string(), manifest);
        routes.insert("/updates/agent/pc-remote-agent.exe".to_string(), new_exe);
        let (base, server) = spawn_http_server(routes);

        let mut states = Vec::new();
        let mut emit = |state: UpdateState| states.push(state);
        let net = NetMode::new(false);
        let err = perform_update(&base, &target, "1.3.0", &net, &mut emit).unwrap_err();
        assert!(err.contains("checksum mismatch"), "unexpected error: {err}");
        assert_eq!(fs::read(&target).unwrap(), b"old agent");
        assert!(!staged_path(&target).exists());
        assert!(!old_executable_path(&target).exists());
        assert!(!states.contains(&UpdateState::Restarting { version: "9.9.9".to_string() }));
        drop(server);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn local_only_stops_updates_before_any_network_request() {
        let dir = temp_dir("blocked");
        let target = dir.join("pc-remote-agent.exe");
        fs::write(&target, b"old agent").unwrap();
        let (base, server) = spawn_http_server(HashMap::new());
        let net = NetMode::new(true);

        let mut states = Vec::new();
        let mut emit = |state: UpdateState| states.push(state);
        let err = perform_update(&base, &target, "1.0.0", &net, &mut emit).unwrap_err();
        assert!(err.contains("Local-only"), "unexpected error: {err}");
        assert!(states.is_empty());
        assert_eq!(fs::read(&target).unwrap(), b"old agent");

        drop(server);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn request_update_reports_blocked_when_local_only_is_on() {
        let dir = temp_dir("blocked-gui");
        let target = dir.join("pc-remote-agent.exe");
        let updater = Updater::new(
            "http://127.0.0.1:1".to_string(),
            target,
            "1.0.0".to_string(),
            NetMode::new(true),
        );
        updater.request_update();
        match updater.state() {
            UpdateState::Failed { message } => assert!(message.contains("Local-only")),
            other => panic!("unexpected state: {other:?}"),
        }
        updater.clear_blocked();
        assert_eq!(updater.state(), UpdateState::Idle);
        let _ = fs::remove_dir_all(dir);
    }
}
