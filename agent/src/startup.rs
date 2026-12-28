//! Per-user installation and Windows startup integration for the agent.
//!
//! `pc-remote-agent.exe --install` copies the executable (and an existing
//! config next to it) into `%LOCALAPPDATA%\Programs\PC Remote Agent`, adds
//! Start Menu and Desktop shortcuts, registers itself to open when this
//! Windows account signs in (`HKCU\...\Run`), and lists itself under
//! Windows Settings > Apps. Everything is per-user, so no administrator rights
//! are needed. `--uninstall` removes those pieces again.

use std::ffi::c_void;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use windows::core::{PCWSTR, Interface};
use windows::Win32::Foundation::{
    ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND, ERROR_SUCCESS,
};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, IPersistFile,
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegDeleteValueW, RegOpenKeyExW,
    RegQueryValueExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE,
    REG_DWORD, REG_OPTION_NON_VOLATILE, REG_SZ, REG_VALUE_TYPE,
};
use windows::Win32::UI::Shell::{
    IShellLinkW, SHGetKnownFolderPath, ShellLink, FOLDERID_Desktop, FOLDERID_Programs,
    KNOWN_FOLDER_FLAG,
};

use crate::server::APP_VERSION;

pub const RUN_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
pub const RUN_VALUE: &str = "PC Remote Agent";
pub const UNINSTALL_SUBKEY: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Uninstall\PC Remote Agent";
const APP_NAME: &str = "PC Remote Agent";
const PUBLISHER: &str = "PC Remote";
const SHORTCUT_NAME: &str = "PC Remote.lnk";
const EXE_NAME: &str = "pc-remote-agent.exe";
const INNO_UNINSTALLER_NAME: &str = "unins000.exe";
const CONFIG_NAME: &str = "agent_config.json";
/// Named mutex shared with the Inno Setup installer (`AppMutex` in
/// `agent/installer/PC-Remote.iss`). The installer refuses to overwrite or
/// remove files while an agent process holds it.
pub const INSTANCE_MUTEX_NAME: &str = "PC_Remote_Agent_Mutex";

// ------------------------------------------------------------------ mutex

/// Creates the per-session named mutex held for the rest of this process.
/// The handle is intentionally not closed: Windows releases it on exit.
pub fn hold_instance_mutex() {
    let name = wide(INSTANCE_MUTEX_NAME);
    unsafe {
        let _ = CreateMutexW(None, false, PCWSTR(name.as_ptr()));
    }
}

// ------------------------------------------------------------------ paths

/// Folder the `--install` command copies the agent into.
pub fn install_dir() -> Result<PathBuf, String> {
    let base = std::env::var_os("LOCALAPPDATA")
        .filter(|value| !value.is_empty())
        .or_else(|| std::env::var_os("APPDATA").filter(|value| !value.is_empty()))
        .map(PathBuf::from)
        .ok_or_else(|| "Could not find your Windows AppData folder".to_string())?;
    Ok(base.join("Programs").join(APP_NAME))
}

pub fn installed_exe(dir: &Path) -> PathBuf {
    dir.join(EXE_NAME)
}

fn installed_config(dir: &Path) -> PathBuf {
    dir.join(CONFIG_NAME)
}

fn absolute(path: &Path) -> PathBuf {
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map(|cwd| cwd.join(path))
            .unwrap_or_else(|_| path.to_path_buf())
    }
}

fn same_path(a: &Path, b: &Path) -> bool {
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(left), Ok(right)) => left == right,
        _ => {
            absolute(a).to_string_lossy().to_lowercase()
                == absolute(b).to_string_lossy().to_lowercase()
        }
    }
}

// --------------------------------------------------------------- registry

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn reg_error(action: &str, code: windows::Win32::Foundation::WIN32_ERROR) -> String {
    format!("{action} (Windows error {})", code.0)
}

fn reg_set_string(subkey: &str, name: &str, value: &str) -> Result<(), String> {
    let subkey_w = wide(subkey);
    let name_w = wide(name);
    let mut data = Vec::with_capacity(value.encode_utf16().count() * 2 + 2);
    for unit in value.encode_utf16() {
        data.extend_from_slice(&unit.to_le_bytes());
    }
    data.extend_from_slice(&[0, 0]);
    unsafe {
        let mut hkey = HKEY::default();
        let status = RegCreateKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey_w.as_ptr()),
            None,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE | KEY_QUERY_VALUE,
            None,
            &mut hkey,
            None,
        );
        if status != ERROR_SUCCESS {
            return Err(reg_error(&format!("Could not open registry key {subkey}"), status));
        }
        let status = RegSetValueExW(hkey, PCWSTR(name_w.as_ptr()), None, REG_SZ, Some(&data));
        let _ = RegCloseKey(hkey);
        if status != ERROR_SUCCESS {
            return Err(reg_error(&format!("Could not write registry value {name}"), status));
        }
    }
    Ok(())
}

fn reg_set_dword(subkey: &str, name: &str, value: u32) -> Result<(), String> {
    let subkey_w = wide(subkey);
    let name_w = wide(name);
    let data = value.to_le_bytes();
    unsafe {
        let mut hkey = HKEY::default();
        let status = RegCreateKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey_w.as_ptr()),
            None,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE | KEY_QUERY_VALUE,
            None,
            &mut hkey,
            None,
        );
        if status != ERROR_SUCCESS {
            return Err(reg_error(&format!("Could not open registry key {subkey}"), status));
        }
        let status = RegSetValueExW(hkey, PCWSTR(name_w.as_ptr()), None, REG_DWORD, Some(&data));
        let _ = RegCloseKey(hkey);
        if status != ERROR_SUCCESS {
            return Err(reg_error(&format!("Could not write registry value {name}"), status));
        }
    }
    Ok(())
}

fn reg_get_string(subkey: &str, name: &str) -> Result<Option<String>, String> {
    let subkey_w = wide(subkey);
    let name_w = wide(name);
    unsafe {
        let mut hkey = HKEY::default();
        let status = RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey_w.as_ptr()),
            None,
            KEY_QUERY_VALUE,
            &mut hkey,
        );
        if status == ERROR_FILE_NOT_FOUND || status == ERROR_PATH_NOT_FOUND {
            return Ok(None);
        }
        if status != ERROR_SUCCESS {
            return Err(reg_error(&format!("Could not open registry key {subkey}"), status));
        }
        let mut value_type = REG_VALUE_TYPE(0);
        let mut size = 0u32;
        let status = RegQueryValueExW(
            hkey,
            PCWSTR(name_w.as_ptr()),
            None,
            Some(&mut value_type),
            None,
            Some(&mut size),
        );
        if status == ERROR_FILE_NOT_FOUND {
            let _ = RegCloseKey(hkey);
            return Ok(None);
        }
        if status != ERROR_SUCCESS {
            let _ = RegCloseKey(hkey);
            return Err(reg_error(&format!("Could not read registry value {name}"), status));
        }
        if value_type != REG_SZ || size < 2 {
            let _ = RegCloseKey(hkey);
            return Ok(None);
        }
        let mut data = vec![0u8; size as usize];
        let status = RegQueryValueExW(
            hkey,
            PCWSTR(name_w.as_ptr()),
            None,
            Some(&mut value_type),
            Some(data.as_mut_ptr()),
            Some(&mut size),
        );
        let _ = RegCloseKey(hkey);
        if status != ERROR_SUCCESS {
            return Err(reg_error(&format!("Could not read registry value {name}"), status));
        }
        let units: Vec<u16> = data
            .chunks_exact(2)
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .take_while(|unit| *unit != 0)
            .collect();
        Ok(Some(String::from_utf16_lossy(&units)))
    }
}

fn reg_delete_value(subkey: &str, name: &str) -> Result<(), String> {
    let subkey_w = wide(subkey);
    let name_w = wide(name);
    unsafe {
        let mut hkey = HKEY::default();
        let status = RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey_w.as_ptr()),
            None,
            KEY_SET_VALUE,
            &mut hkey,
        );
        if status == ERROR_FILE_NOT_FOUND || status == ERROR_PATH_NOT_FOUND {
            return Ok(());
        }
        if status != ERROR_SUCCESS {
            return Err(reg_error(&format!("Could not open registry key {subkey}"), status));
        }
        let status = RegDeleteValueW(hkey, PCWSTR(name_w.as_ptr()));
        let _ = RegCloseKey(hkey);
        if status != ERROR_SUCCESS
            && status != ERROR_FILE_NOT_FOUND
            && status != ERROR_PATH_NOT_FOUND
        {
            return Err(reg_error(&format!("Could not remove registry value {name}"), status));
        }
    }
    Ok(())
}

fn reg_delete_tree(subkey: &str) -> Result<(), String> {
    let subkey_w = wide(subkey);
    let status = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(subkey_w.as_ptr())) };
    if status != ERROR_SUCCESS && status != ERROR_FILE_NOT_FOUND && status != ERROR_PATH_NOT_FOUND {
        return Err(reg_error(&format!("Could not remove registry key {subkey}"), status));
    }
    Ok(())
}

// --------------------------------------------------------------- autostart

/// The current "Start with Windows" command, if the option is enabled.
pub fn autostart_command() -> Option<String> {
    reg_get_string(RUN_SUBKEY, RUN_VALUE)
        .ok()
        .flatten()
        .filter(|value| !value.trim().is_empty())
}

pub fn is_autostart_enabled() -> bool {
    autostart_command().is_some()
}

/// Points "Start with Windows" at `exe`, opening the desktop window on sign-in.
pub fn set_autostart_for(exe: &Path) -> Result<(), String> {
    let exe = absolute(exe);
    let command = format!("\"{}\" --gui", exe.display());
    reg_set_string(RUN_SUBKEY, RUN_VALUE, &command)
}

pub fn clear_autostart() -> Result<(), String> {
    reg_delete_value(RUN_SUBKEY, RUN_VALUE)
}

/// Executable path in a Start-with-Windows style command line.
fn command_exe(command: &str) -> Option<String> {
    let trimmed = command.trim();
    if let Some(rest) = trimmed.strip_prefix('"') {
        rest.find('"').map(|end| rest[..end].to_string())
    } else {
        trimmed
            .split_whitespace()
            .next()
            .filter(|part| !part.is_empty())
            .map(str::to_string)
    }
}

/// If "Start with Windows" is on but its executable was moved or deleted,
/// point it back at the copy that is running now.
pub fn heal_autostart(current_exe: &Path) {
    let Some(command) = autostart_command() else {
        return;
    };
    let Some(target) = command_exe(&command) else {
        return;
    };
    if !Path::new(&target).is_file() {
        let _ = set_autostart_for(current_exe);
    }
}

// --------------------------------------------------------------- shortcuts

fn known_folder(id: &windows::core::GUID) -> Result<PathBuf, String> {
    unsafe {
        let raw = SHGetKnownFolderPath(id, KNOWN_FOLDER_FLAG(0), None)
            .map_err(|err| format!("Could not locate a Windows folder: {err}"))?;
        let mut len = 0usize;
        let ptr = raw.0;
        while *ptr.add(len) != 0 {
            len += 1;
        }
        let text = String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len));
        CoTaskMemFree(Some(ptr as *const c_void));
        Ok(PathBuf::from(text))
    }
}

fn shortcut_paths() -> Result<Vec<PathBuf>, String> {
    Ok(vec![
        known_folder(&FOLDERID_Programs)?.join(SHORTCUT_NAME),
        known_folder(&FOLDERID_Desktop)?.join(SHORTCUT_NAME),
    ])
}

fn create_shortcut(
    link_path: &Path,
    target: &Path,
    working_dir: &Path,
    description: &str,
) -> Result<(), String> {
    if let Some(parent) = link_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|err| format!("Could not create {}: {err}", parent.display()))?;
    }
    let link_w = wide(&link_path.to_string_lossy());
    let target_w = wide(&target.to_string_lossy());
    let dir_w = wide(&working_dir.to_string_lossy());
    let desc_w = wide(description);
    let icon_w = wide(&format!("{},0", target.display()));
    unsafe {
        let init = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let result = (|| -> windows::core::Result<()> {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            link.SetPath(PCWSTR(target_w.as_ptr()))?;
            link.SetWorkingDirectory(PCWSTR(dir_w.as_ptr()))?;
            link.SetDescription(PCWSTR(desc_w.as_ptr()))?;
            link.SetIconLocation(PCWSTR(icon_w.as_ptr()), 0)?;
            let file: IPersistFile = link.cast()?;
            file.Save(PCWSTR(link_w.as_ptr()), true)?;
            Ok(())
        })();
        if init.0 >= 0 {
            CoUninitialize();
        }
        result.map_err(|err| format!("Could not create shortcut {}: {err}", link_path.display()))
    }
}

// ----------------------------------------------------------------- install

#[derive(Debug, Default)]
pub struct InstallReport {
    pub install_dir: PathBuf,
    pub exe: PathBuf,
    pub copied_exe: bool,
    pub copied_config: bool,
    pub shortcuts: Vec<PathBuf>,
    pub errors: Vec<String>,
}

fn copy_executable(source: &Path, dest: &Path) -> Result<(), String> {
    let dir = dest
        .parent()
        .ok_or_else(|| format!("Invalid install path: {}", dest.display()))?;
    let tmp = dir.join("pc-remote-agent.new.exe");
    fs::copy(source, &tmp)
        .map_err(|err| format!("Could not copy the agent to {}: {err}", dir.display()))?;
    match fs::rename(&tmp, dest) {
        Ok(()) => Ok(()),
        Err(_) => {
            // The installed copy may still be running from `dest`. Windows lets
            // a running exe be renamed, so move it aside and try again.
            let old = dir.join("pc-remote-agent.old.exe");
            let _ = fs::remove_file(&old);
            if dest.exists() {
                if let Err(err) = fs::rename(dest, &old) {
                    let _ = fs::remove_file(&tmp);
                    return Err(format!(
                        "Could not replace the running agent at {}: {err}",
                        dest.display()
                    ));
                }
            }
            match fs::rename(&tmp, dest) {
                Ok(()) => {
                    let _ = fs::remove_file(&old);
                    Ok(())
                }
                Err(err) => {
                    let _ = fs::remove_file(&tmp);
                    if old.exists() && !dest.exists() {
                        let _ = fs::rename(&old, dest);
                    }
                    Err(format!("Could not install the agent to {}: {err}", dest.display()))
                }
            }
        }
    }
}

/// Copies the executable and (when the installed copy has no config yet) the
/// existing `agent_config.json`, so the PIN and Online pairing are kept.
/// Only touches files under `dir`; registry and shortcuts are added by
/// `install_from`.
fn install_files(source_exe: &Path, dir: &Path, source_config: &Path) -> Result<InstallReport, String> {
    let source_exe = absolute(source_exe);
    if !source_exe.is_file() {
        return Err(format!("Agent executable not found: {}", source_exe.display()));
    }
    let dir = absolute(dir);
    fs::create_dir_all(&dir)
        .map_err(|err| format!("Could not create {}: {err}", dir.display()))?;
    let dest_exe = installed_exe(&dir);
    let dest_config = installed_config(&dir);
    let mut report = InstallReport {
        install_dir: dir,
        exe: dest_exe.clone(),
        ..InstallReport::default()
    };

    if !same_path(&source_exe, &dest_exe) {
        copy_executable(&source_exe, &dest_exe)?;
        report.copied_exe = true;
    }

    if source_config.is_file()
        && !same_path(source_config, &dest_config)
        && !dest_config.exists()
    {
        match fs::copy(source_config, &dest_config) {
            Ok(_) => report.copied_config = true,
            Err(err) => report.errors.push(format!(
                "Could not copy your settings from {}: {err}",
                source_config.display()
            )),
        }
    }
    Ok(report)
}

fn register_uninstall_entry(dir: &Path, exe: &Path) -> Result<(), String> {
    reg_set_string(UNINSTALL_SUBKEY, "DisplayName", APP_NAME)?;
    reg_set_string(UNINSTALL_SUBKEY, "DisplayVersion", APP_VERSION)?;
    reg_set_string(UNINSTALL_SUBKEY, "Publisher", PUBLISHER)?;
    reg_set_string(UNINSTALL_SUBKEY, "InstallLocation", &dir.to_string_lossy())?;
    reg_set_string(UNINSTALL_SUBKEY, "DisplayIcon", &format!("{},0", exe.display()))?;
    reg_set_string(
        UNINSTALL_SUBKEY,
        "UninstallString",
        &format!("\"{}\" --uninstall", exe.display()),
    )?;
    let size_kb = fs::metadata(exe)
        .map(|meta| (meta.len() / 1024).max(1) as u32)
        .unwrap_or(1);
    reg_set_dword(UNINSTALL_SUBKEY, "EstimatedSize", size_kb)?;
    reg_set_dword(UNINSTALL_SUBKEY, "NoModify", 1)?;
    reg_set_dword(UNINSTALL_SUBKEY, "NoRepair", 1)?;
    Ok(())
}

/// Installs the agent for the current Windows user: copies the exe (and an
/// existing config) into `dir`, enables Start with Windows, creates Start
/// Menu/Desktop shortcuts and lists the app in Windows Settings > Apps.
pub fn install_from(
    source_exe: &Path,
    dir: &Path,
    source_config: &Path,
) -> Result<InstallReport, String> {
    let mut report = install_files(source_exe, dir, source_config)?;
    let dest_exe = report.exe.clone();
    let dir = report.install_dir.clone();

    if let Err(err) = set_autostart_for(&dest_exe) {
        report.errors.push(err);
    }
    if let Err(err) = register_uninstall_entry(&dir, &dest_exe) {
        report.errors.push(err);
    }
    match shortcut_paths() {
        Ok(paths) => {
            for path in paths {
                match create_shortcut(&path, &dest_exe, &dir, APP_NAME) {
                    Ok(()) => report.shortcuts.push(path),
                    Err(err) => report.errors.push(err),
                }
            }
        }
        Err(err) => report.errors.push(err),
    }
    Ok(report)
}

pub enum LaunchOutcome {
    Started,
    /// Another agent is already listening on the configured address/port.
    PortBusy { host: String, port: u16 },
}

/// Starts the installed agent unless its port is already taken (for example
/// by an older portable copy the user still has open).
pub fn launch_installed(
    exe: &Path,
    config_path: &Path,
) -> Result<LaunchOutcome, String> {
    let config = crate::config::ConfigStore::new(Some(config_path.to_path_buf()))
        .load()
        .unwrap_or_default();
    let host = config.host.trim();
    let host = if host.is_empty() { "0.0.0.0" } else { host };
    match std::net::TcpListener::bind((host, config.port)) {
        Ok(listener) => drop(listener),
        Err(_) => {
            return Ok(LaunchOutcome::PortBusy {
                host: host.to_string(),
                port: config.port,
            });
        }
    }
    let mut command = Command::new(exe);
    if let Some(parent) = exe.parent() {
        command.current_dir(parent);
    }
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|err| format!("Could not start {}: {err}", exe.display()))?;
    Ok(LaunchOutcome::Started)
}

// --------------------------------------------------------------- uninstall

/// Path to the Inno Setup uninstaller next to `current_exe`, when the agent
/// was installed by `PC-Remote-Setup.exe` rather than the legacy `--install`.
pub fn inno_uninstaller_near(current_exe: &Path) -> Option<PathBuf> {
    let path = current_exe.parent()?.join(INNO_UNINSTALLER_NAME);
    path.is_file().then_some(path)
}

#[derive(Debug, Default)]
pub struct UninstallReport {
    pub removed_install: bool,
    pub scheduled_cleanup: bool,
    pub removed_shortcuts: Vec<PathBuf>,
    pub errors: Vec<String>,
}

fn schedule_cleanup(exe: &Path, dir: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    // `ping` works as a ~2 second delay even without a console (unlike `timeout`).
    let script = format!(
        "ping -n 3 127.0.0.1 >nul & del /f /q \"{}\" & rmdir /s /q \"{}\"",
        exe.display(),
        dir.display()
    );
    Command::new("cmd")
        .raw_arg(format!("/C {script}"))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map(|_| ())
        .map_err(|err| err.to_string())
}

/// Removes Start with Windows, the shortcuts, the Apps list entry and the
/// installed folder. When run from the installed executable itself, Windows
/// keeps that exe locked, so a short-lived helper deletes it after exit.
pub fn uninstall_from(current_exe: &Path, dir: &Path) -> Result<UninstallReport, String> {
    let dir = absolute(dir);
    let current_exe = absolute(current_exe);
    let mut report = UninstallReport::default();

    if let Err(err) = clear_autostart() {
        report.errors.push(err);
    }
    if let Err(err) = reg_delete_tree(UNINSTALL_SUBKEY) {
        report.errors.push(err);
    }
    match shortcut_paths() {
        Ok(paths) => {
            for path in paths {
                if path.exists() {
                    match fs::remove_file(&path) {
                        Ok(()) => report.removed_shortcuts.push(path),
                        Err(err) => report.errors.push(format!(
                            "Could not remove shortcut {}: {err}",
                            path.display()
                        )),
                    }
                }
            }
        }
        Err(err) => report.errors.push(err),
    }
    if !dir.exists() {
        return Ok(report);
    }

    let installed = installed_exe(&dir);
    if same_path(&current_exe, &installed) {
        // Remove everything except this running exe right now, then let the
        // delayed helper delete the exe and the empty folder after we exit.
        let entries: Vec<PathBuf> = fs::read_dir(&dir)
            .map(|rd| rd.filter_map(|entry| entry.ok().map(|e| e.path())).collect())
            .unwrap_or_default();
        for entry in entries {
            if same_path(&entry, &current_exe) {
                continue;
            }
            let result = if entry.is_dir() {
                fs::remove_dir_all(&entry)
            } else {
                fs::remove_file(&entry)
            };
            if let Err(err) = result {
                report
                    .errors
                    .push(format!("Could not remove {}: {err}", entry.display()));
            }
        }
        if let Err(err) = schedule_cleanup(&current_exe, &dir) {
            report.errors.push(format!("Could not start cleanup: {err}"));
        } else {
            report.scheduled_cleanup = true;
            report.removed_install = true;
        }
    } else {
        match fs::remove_dir_all(&dir) {
            Ok(()) => report.removed_install = true,
            Err(err) => report.errors.push(format!(
                "Could not remove {} (is PC Remote Agent still running from there?): {err}",
                dir.display()
            )),
        }
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

    fn temp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "pc-remote-startup-{tag}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn command_line_parsing_handles_quotes_and_spaces() {
        assert_eq!(
            command_exe(r#""C:\Program Files\PC Remote Agent\pc-remote-agent.exe" --gui"#),
            Some(r"C:\Program Files\PC Remote Agent\pc-remote-agent.exe".to_string())
        );
        assert_eq!(
            command_exe(r"C:\Tools\pc-remote-agent.exe --gui"),
            Some(r"C:\Tools\pc-remote-agent.exe".to_string())
        );
        assert_eq!(command_exe("  "), None);
        assert_eq!(command_exe("\"unterminated"), None);
    }

    #[test]
    fn registry_helpers_roundtrip_strings_and_dwords() {
        let root = format!(r"Software\PC Remote Agent Tests {}", std::process::id());
        let subkey = format!(r"{root}\Run");
        let _ = reg_delete_tree(&root);

        assert_eq!(reg_get_string(&subkey, RUN_VALUE).unwrap(), None);
        let path = r#""C:\Users\Test User\AppData\Local\Programs\PC Remote Agent\pc-remote-agent.exe" --gui"#;
        reg_set_string(&subkey, RUN_VALUE, path).unwrap();
        assert_eq!(
            reg_get_string(&subkey, RUN_VALUE).unwrap().as_deref(),
            Some(path)
        );
        reg_set_dword(&subkey, "EstimatedSize", 2180).unwrap();
        // Overwriting an existing string works too.
        reg_set_string(&subkey, RUN_VALUE, "second").unwrap();
        assert_eq!(
            reg_get_string(&subkey, RUN_VALUE).unwrap().as_deref(),
            Some("second")
        );
        reg_delete_value(&subkey, RUN_VALUE).unwrap();
        assert_eq!(reg_get_string(&subkey, RUN_VALUE).unwrap(), None);
        // Deleting a value that is already gone is fine.
        reg_delete_value(&subkey, RUN_VALUE).unwrap();

        reg_delete_tree(&root).unwrap();
        assert_eq!(reg_get_string(&subkey, RUN_VALUE).unwrap(), None);
    }

    #[test]
    fn install_files_copies_exe_and_migrates_config_once() {
        let base = temp_dir("files");
        let source_dir = base.join("portable");
        let dest_dir = base.join("installed");
        fs::create_dir_all(&source_dir).unwrap();
        let source_exe = source_dir.join(EXE_NAME);
        fs::write(&source_exe, b"agent-binary-v1").unwrap();
        let source_config = source_dir.join(CONFIG_NAME);
        fs::write(&source_config, br#"{"pin_hash":"kept"}"#).unwrap();

        let report = install_files(&source_exe, &dest_dir, &source_config).unwrap();
        assert!(report.copied_exe);
        assert!(report.copied_config);
        assert!(report.errors.is_empty());
        let dest_exe = dest_dir.join(EXE_NAME);
        let dest_config = dest_dir.join(CONFIG_NAME);
        assert_eq!(fs::read(&dest_exe).unwrap(), b"agent-binary-v1");
        assert_eq!(fs::read(&dest_config).unwrap(), br#"{"pin_hash":"kept"}"#);

        // A newer source exe replaces the installed one, but the installed
        // config is kept even if the source config changed.
        fs::write(&source_exe, b"agent-binary-v2").unwrap();
        fs::write(&source_config, br#"{"pin_hash":"other"}"#).unwrap();
        let report = install_files(&source_exe, &dest_dir, &source_config).unwrap();
        assert!(report.copied_exe);
        assert!(!report.copied_config);
        assert_eq!(fs::read(&dest_exe).unwrap(), b"agent-binary-v2");
        assert_eq!(fs::read(&dest_config).unwrap(), br#"{"pin_hash":"kept"}"#);
        assert!(!dest_dir.join("pc-remote-agent.new.exe").exists());
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn install_files_without_source_config_keeps_going() {
        let base = temp_dir("nocfg");
        let source_exe = base.join(EXE_NAME);
        fs::write(&source_exe, b"agent").unwrap();
        let dest = base.join("dest");
        let report = install_files(&source_exe, &dest, &base.join("missing.json")).unwrap();
        assert!(report.copied_exe);
        assert!(!report.copied_config);
        assert!(!dest.join(CONFIG_NAME).exists());
        // Installing from the installed exe itself is a no-op copy.
        let again = install_files(&dest.join(EXE_NAME), &dest, &base.join("missing.json")).unwrap();
        assert!(!again.copied_exe);
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn install_files_rejects_a_missing_source() {
        let base = temp_dir("missing");
        let err = install_files(&base.join("nope.exe"), &base.join("dest"), &base.join("cfg.json"))
            .unwrap_err();
        assert!(err.contains("Agent executable not found"), "{err}");
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn shortcut_file_is_created_and_overwritten() {
        let base = temp_dir("lnk");
        let target = base.join(EXE_NAME);
        fs::write(&target, b"fake-exe").unwrap();
        let link = base.join("shortcuts").join(SHORTCUT_NAME);
        create_shortcut(&link, &target, &base, APP_NAME).unwrap();
        let first = fs::read(&link).unwrap();
        assert!(first.len() > 100, "shortcut looks too small: {}", first.len());
        // Creating it again replaces the existing shortcut cleanly.
        create_shortcut(&link, &target, &base, APP_NAME).unwrap();
        assert!(fs::read(&link).unwrap().len() > 100);
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn finds_inno_uninstaller_next_to_the_installed_exe() {
        let base = temp_dir("unins");
        let exe = base.join(EXE_NAME);
        fs::write(&exe, b"exe").unwrap();
        assert_eq!(inno_uninstaller_near(&exe), None);
        let uninstaller = base.join(INNO_UNINSTALLER_NAME);
        fs::write(&uninstaller, b"uninstaller").unwrap();
        assert_eq!(inno_uninstaller_near(&exe), Some(uninstaller));
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn scheduled_cleanup_deletes_exe_and_folder_after_a_delay() {
        let base = temp_dir("cleanup");
        let exe = base.join(EXE_NAME);
        fs::write(&exe, b"old").unwrap();
        fs::write(base.join(CONFIG_NAME), b"{}").unwrap();
        schedule_cleanup(&exe, &base).unwrap();
        let deadline = Instant::now() + Duration::from_secs(8);
        while base.exists() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(100));
        }
        assert!(!base.exists(), "scheduled cleanup did not remove {}", base.display());
    }
}
