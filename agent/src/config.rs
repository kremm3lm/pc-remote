//! Configuration storage for the PC Remote agent.
//!
//! The config file stores SHA-256 hashes of the PIN and the active session
//! token, never their plaintext values. A Windows DPAPI-encrypted copy of the
//! PIN (bound to the current Windows user) lets the agent window and its QR
//! code keep showing/filling the PIN after a restart; it cannot be decrypted by
//! another user or on another PC. The hash format is the same as the earlier
//! Python agent, so an existing `agent_config.json` keeps working after the
//! switch to Rust.
//!
//! Online mode additionally stores the agent's relay identity and secret so it
//! can reconnect to the Telegram bot relay without re-pairing.

use std::fmt;
use std::fs;
use std::path::PathBuf;

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use rand::rngs::OsRng;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const MIN_PIN_LEN: usize = 4;
pub const MAX_PIN_LEN: usize = 12;

#[derive(Debug, Clone)]
pub struct ConfigError(pub String);

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ConfigError {}

/// Same shape and defaults as the Python `AgentConfig` dataclass.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AgentConfig {
    pub host: String,
    pub port: u16,
    pub pin_hash: String,
    /// Windows DPAPI-encrypted copy of the current PIN (current user). Absent
    /// for old configs or when encryption is unavailable; the PIN then stays
    /// hidden after a restart until a new one is set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pin_sealed: Option<String>,
    pub token_hash: String,
    pub fps: f64,
    pub max_width: i32,
    pub jpeg_quality: i32,
    /// Agent window language ("ar" or "en"). Absent = follow the Windows UI
    /// language (Arabic Windows -> Arabic, anything else -> English).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lang: Option<String>,
    /// Agent window theme id (see `themes::THEMES`). Absent = Obsidian.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme: Option<String>,
    /// Online (Telegram) mode: stable relay identity and per-install secret.
    /// Absent until the agent first connects to the relay.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub online_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub online_secret: Option<String>,
    /// Optional relay base URL override (default: built-in public relay).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relay_url: Option<String>,
    /// Local-only privacy mode: block every outbound internet connection
    /// (Telegram relay tunnel and update checks/downloads). LAN access keeps
    /// working. Off by default; toggle it in the window or with `--local-only`.
    #[serde(default)]
    pub local_only: bool,
}

impl Default for AgentConfig {
    fn default() -> Self {
        Self {
            host: "0.0.0.0".to_string(),
            port: 8765,
            pin_hash: String::new(),
            pin_sealed: None,
            token_hash: String::new(),
            fps: 10.0,
            max_width: 1280,
            jpeg_quality: 60,
            lang: None,
            theme: None,
            online_id: None,
            online_secret: None,
            relay_url: None,
            local_only: false,
        }
    }
}

pub fn default_config_path() -> PathBuf {
    match std::env::current_exe() {
        Ok(exe) => exe
            .parent()
            .map(|dir| dir.join("agent_config.json"))
            .unwrap_or_else(|| PathBuf::from("agent_config.json")),
        Err(_) => PathBuf::from("agent_config.json"),
    }
}

/// Encrypts `pin` with Windows DPAPI for the current user so the agent can
/// show it again after a restart without storing plaintext in the config.
#[cfg(windows)]
pub fn seal_pin(pin: &str) -> Option<String> {
    use windows::Win32::Foundation::{LocalFree, HLOCAL};
    use windows::Win32::Security::Cryptography::{
        CryptProtectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };
    let mut input = pin.as_bytes().to_vec();
    let in_blob = CRYPT_INTEGER_BLOB {
        cbData: input.len() as u32,
        pbData: input.as_mut_ptr(),
    };
    let mut out_blob = CRYPT_INTEGER_BLOB::default();
    let result = unsafe {
        CryptProtectData(
            &in_blob,
            windows::core::w!("PC Remote PIN"),
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
    };
    if result.is_err() || out_blob.pbData.is_null() {
        return None;
    }
    let sealed = unsafe { std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize) };
    let encoded = URL_SAFE_NO_PAD.encode(sealed);
    unsafe {
        let _ = LocalFree(Some(HLOCAL(out_blob.pbData as _)));
    }
    Some(encoded)
}

/// Decrypts a value produced by [`seal_pin`] on the same PC and Windows user.
#[cfg(windows)]
pub fn unseal_pin(sealed: &str) -> Option<String> {
    use windows::Win32::Foundation::{LocalFree, HLOCAL};
    use windows::Win32::Security::Cryptography::{
        CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };
    let mut bytes = URL_SAFE_NO_PAD.decode(sealed).ok()?;
    let in_blob = CRYPT_INTEGER_BLOB {
        cbData: bytes.len() as u32,
        pbData: bytes.as_mut_ptr(),
    };
    let mut out_blob = CRYPT_INTEGER_BLOB::default();
    let result = unsafe {
        CryptUnprotectData(
            &in_blob,
            None,
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
    };
    if result.is_err() || out_blob.pbData.is_null() {
        return None;
    }
    let plain = unsafe { std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize) };
    let text = String::from_utf8(plain.to_vec()).ok();
    unsafe {
        let _ = LocalFree(Some(HLOCAL(out_blob.pbData as _)));
    }
    text
}

#[cfg(not(windows))]
pub fn seal_pin(_pin: &str) -> Option<String> {
    None
}

#[cfg(not(windows))]
pub fn unseal_pin(_sealed: &str) -> Option<String> {
    None
}

pub fn hash_secret(secret: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(format!("pc-remote:v1:{secret}").as_bytes());
    let digest = hasher.finalize();
    let mut out = String::with_capacity(digest.len() * 2);
    for byte in digest {
        use std::fmt::Write;
        let _ = write!(&mut out, "{byte:02x}");
    }
    out
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

pub fn verify_secret(secret: &str, expected_hash: &str) -> bool {
    if secret.is_empty() || expected_hash.is_empty() {
        return false;
    }
    let actual = hash_secret(secret);
    constant_time_eq(actual.as_bytes(), expected_hash.as_bytes())
}

pub fn verify_token(config: &AgentConfig, token: Option<&str>) -> bool {
    match token {
        Some(value) if !value.is_empty() => verify_secret(value, &config.token_hash),
        _ => false,
    }
}

/// 32 random bytes, URL-safe base64 without padding (43 characters).
pub fn new_token() -> String {
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

/// Six random digits, zero padded.
pub fn new_pin() -> String {
    format!("{:06}", OsRng.next_u32() % 1_000_000)
}

/// Accepts 4-12 ASCII digits after trimming whitespace.
pub fn validate_pin(pin: &str) -> Result<String, ConfigError> {
    let clean = pin.trim();
    let valid = (MIN_PIN_LEN..=MAX_PIN_LEN).contains(&clean.len())
        && clean.bytes().all(|b| b.is_ascii_digit());
    if !valid {
        return Err(ConfigError(format!(
            "PIN must be {MIN_PIN_LEN}-{MAX_PIN_LEN} digits (numbers only)."
        )));
    }
    Ok(clean.to_string())
}

pub struct ConfigStore {
    pub path: PathBuf,
}

impl ConfigStore {
    pub fn new(path: Option<PathBuf>) -> Self {
        Self {
            path: path.unwrap_or_else(default_config_path),
        }
    }

    pub fn load(&self) -> Result<AgentConfig, ConfigError> {
        if !self.path.exists() {
            return Ok(AgentConfig::default());
        }
        let raw = fs::read_to_string(&self.path)
            .map_err(|err| ConfigError(format!("Cannot read config file {}: {err}", self.path.display())))?;
        serde_json::from_str::<AgentConfig>(&raw)
            .map_err(|err| ConfigError(format!("Cannot read config file {}: {err}", self.path.display())))
    }

    pub fn save(&self, config: &AgentConfig) -> Result<(), ConfigError> {
        if let Some(parent) = self.path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent).map_err(|err| {
                    ConfigError(format!("Cannot save config file {}: {err}", self.path.display()))
                })?;
            }
        }
        let json = serde_json::to_string_pretty(config)
            .map_err(|err| ConfigError(format!("Cannot serialise config: {err}")))?;
        let mut tmp_name = self.path.file_name().unwrap_or_default().to_os_string();
        tmp_name.push(".tmp");
        let tmp = self.path.with_file_name(tmp_name);
        fs::write(&tmp, json)
            .map_err(|err| ConfigError(format!("Cannot save config file {}: {err}", tmp.display())))?;
        if let Err(err) = fs::rename(&tmp, &self.path) {
            // Do not leave a stale .tmp file behind when the target cannot be replaced.
            let _ = fs::remove_file(&tmp);
            return Err(ConfigError(format!(
                "Cannot save config file {}: {err}",
                self.path.display()
            )));
        }
        Ok(())
    }

    /// Loads the config or creates it. Returns `(config, plain_pin_if_known)`.
    ///
    /// `plain_pin` is returned when a new PIN was generated or supplied via
    /// `--pin`, and also when the DPAPI-encrypted copy stored in the config can
    /// be decrypted for the current Windows user (so the window and QR code keep
    /// showing it after a restart). It stays `None` for old configs or copies
    /// moved to another Windows user/PC.
    pub fn prepare(&self, pin: Option<&str>) -> Result<(AgentConfig, Option<String>), ConfigError> {
        let mut config = self.load()?;
        let mut shown_pin: Option<String> = None;
        let mut changed = !self.path.exists();

        if let Some(raw) = pin {
            let clean = validate_pin(raw)?;
            config.pin_hash = hash_secret(&clean);
            config.pin_sealed = seal_pin(&clean);
            shown_pin = Some(clean);
            changed = true;
        } else if config.pin_hash.is_empty() {
            let clean = new_pin();
            config.pin_hash = hash_secret(&clean);
            config.pin_sealed = seal_pin(&clean);
            shown_pin = Some(clean);
            changed = true;
        } else if let Some(sealed) = config.pin_sealed.as_deref() {
            shown_pin = unseal_pin(sealed)
                .filter(|recovered| validate_pin(recovered).is_ok())
                .filter(|recovered| verify_secret(recovered, &config.pin_hash));
        }

        if changed {
            self.save(&config)?;
        }
        Ok((config, shown_pin))
    }

    /// Issues a fresh session token, persists only its hash and returns the
    /// plaintext token. The previous token stops working immediately.
    pub fn issue_token(&self, config: &mut AgentConfig) -> Result<String, ConfigError> {
        let token = new_token();
        config.token_hash = hash_secret(&token);
        self.save(config)?;
        Ok(token)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("pc-remote-{tag}-{}-{nanos}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn hash_matches_the_python_agent_format() {
        assert_eq!(
            hash_secret("123456"),
            "2effd9670ea413d60113921d7ddeb97b377ebed1614644b4868b8f1998cd446f"
        );
    }

    #[test]
    fn first_run_generates_pin_and_never_stores_plaintext() {
        let dir = temp_dir("cfg1");
        let path = dir.join("config.json");
        let store = ConfigStore::new(Some(path.clone()));
        let (config, pin) = store.prepare(None).unwrap();
        let pin = pin.expect("first run must show a PIN");
        assert_eq!(pin.len(), 6);
        assert!(pin.bytes().all(|b| b.is_ascii_digit()));
        let raw = fs::read_to_string(&path).unwrap();
        assert!(!raw.contains(&pin), "plaintext PIN must not be written to disk");
        assert_eq!(config.pin_hash, hash_secret(&pin));
        assert!(verify_secret(&pin, &config.pin_hash));
        assert!(!verify_secret("wrong", &config.pin_hash));

        // Second run: the DPAPI-sealed copy recovers the PIN so the window and
        // QR code can keep showing/filling it.
        let (config2, shown) = ConfigStore::new(Some(path.clone())).prepare(None).unwrap();
        assert_eq!(shown.as_deref(), Some(pin.as_str()));
        assert!(verify_secret(&pin, &config2.pin_hash));

        // A sealed copy that cannot be decrypted (e.g. config copied from
        // another user/PC, or old config without one) hides the PIN again.
        let mut broken = store.load().unwrap();
        broken.pin_sealed = Some("not-a-valid-sealed-pin".to_string());
        store.save(&broken).unwrap();
        let (config3, shown3) = ConfigStore::new(Some(path)).prepare(None).unwrap();
        assert!(shown3.is_none());
        assert!(verify_secret(&pin, &config3.pin_hash));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn setting_a_pin_updates_the_sealed_copy() {
        let dir = temp_dir("cfg7");
        let path = dir.join("config.json");
        let store = ConfigStore::new(Some(path.clone()));
        store.prepare(Some("4321")).unwrap();
        let raw = fs::read_to_string(&path).unwrap();
        assert!(!raw.contains("4321"));
        let (config, shown) = ConfigStore::new(Some(path.clone())).prepare(None).unwrap();
        assert_eq!(shown.as_deref(), Some("4321"));
        assert!(verify_secret("4321", &config.pin_hash));

        // Changing the PIN replaces both the hash and the sealed copy.
        let (config2, shown2) = ConfigStore::new(Some(path.clone())).prepare(Some("987654")).unwrap();
        assert_eq!(shown2.as_deref(), Some("987654"));
        assert!(verify_secret("987654", &config2.pin_hash));
        let (_, shown3) = ConfigStore::new(Some(path)).prepare(None).unwrap();
        assert_eq!(shown3.as_deref(), Some("987654"));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn set_pin_and_token_rotation() {
        let dir = temp_dir("cfg2");
        let path = dir.join("config.json");
        let store = ConfigStore::new(Some(path.clone()));
        let (mut config, pin) = store.prepare(Some("4321")).unwrap();
        assert_eq!(pin.as_deref(), Some("4321"));
        assert!(verify_secret("4321", &config.pin_hash));

        let token1 = store.issue_token(&mut config).unwrap();
        assert!(token1.len() >= 32);
        assert!(verify_token(&config, Some(&token1)));
        assert!(!fs::read_to_string(&path).unwrap().contains(&token1));

        let token2 = store.issue_token(&mut config).unwrap();
        assert_ne!(token1, token2);
        assert!(verify_token(&config, Some(&token2)));
        assert!(!verify_token(&config, Some(&token1)));
        assert!(!verify_token(&config, None));
        assert!(!verify_token(&config, Some("")));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn invalid_pins_are_rejected() {
        for bad in ["", "12", "abc1", "1234567890123", "12 34", "١٢٣٤", "1234;rm"] {
            assert!(validate_pin(bad).is_err(), "should reject {bad:?}");
        }
        assert_eq!(validate_pin(" 1234 ").unwrap(), "1234");
        assert_eq!(validate_pin("123456789012").unwrap(), "123456789012");
    }

    #[test]
    fn malformed_config_is_reported() {
        let dir = temp_dir("cfg3");
        let path = dir.join("config.json");
        fs::write(&path, "{not json").unwrap();
        let err = ConfigStore::new(Some(path)).load().unwrap_err();
        assert!(err.0.contains("Cannot read config file"));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn optional_gui_language_roundtrips_and_stays_absent_by_default() {
        let dir = temp_dir("cfg5");
        let path = dir.join("config.json");
        let store = ConfigStore::new(Some(path.clone()));
        let config = AgentConfig::default();
        assert!(config.lang.is_none());
        store.save(&config).unwrap();
        let raw = fs::read_to_string(&path).unwrap();
        assert!(!raw.contains("lang"), "default config should not pin a language: {raw}");
        assert!(!raw.contains("theme"), "default config should not pin a theme: {raw}");
        assert!(store.load().unwrap().lang.is_none());
        assert!(store.load().unwrap().theme.is_none());
        let mut arabic = store.load().unwrap();
        arabic.lang = Some("ar".to_string());
        arabic.theme = Some("matrix".to_string());
        store.save(&arabic).unwrap();
        let loaded = store.load().unwrap();
        assert_eq!(loaded.lang.as_deref(), Some("ar"));
        assert_eq!(loaded.theme.as_deref(), Some("matrix"));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn local_only_roundtrips_and_defaults_to_false() {
        let dir = temp_dir("cfg6");
        let path = dir.join("config.json");
        let store = ConfigStore::new(Some(path.clone()));
        let config = AgentConfig::default();
        assert!(!config.local_only);
        store.save(&config).unwrap();
        assert!(!store.load().unwrap().local_only);
        let mut blocked = store.load().unwrap();
        blocked.local_only = true;
        store.save(&blocked).unwrap();
        assert!(store.load().unwrap().local_only);
        let _ = fs::remove_dir_all(dir);
    }

    #[cfg(windows)]
    #[test]
    fn failed_save_does_not_leave_a_tmp_file() {
        let dir = temp_dir("cfg4");
        let path = dir.join("config.json");
        fs::write(&path, "{}").unwrap();
        let mut perms = fs::metadata(&path).unwrap().permissions();
        perms.set_readonly(true);
        fs::set_permissions(&path, perms).unwrap();

        let store = ConfigStore::new(Some(path.clone()));
        let err = store.save(&AgentConfig::default()).unwrap_err();
        assert!(err.0.contains("Cannot save config file"));
        assert!(!dir.join("config.json.tmp").exists(), "tmp file must be cleaned up");

        let mut perms = fs::metadata(&path).unwrap().permissions();
        perms.set_readonly(false);
        fs::set_permissions(&path, perms).unwrap();
        let _ = fs::remove_dir_all(dir);
    }
}
