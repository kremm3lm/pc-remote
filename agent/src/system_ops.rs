//! Windows system operations: stats, disks, processes and power actions.
//! Implemented directly on Win32 (no Python, no external helper processes
//! except Windows' own `shutdown.exe` for shutdown/restart/cancel).

use std::collections::HashMap;
use std::mem::size_of;
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{
    CloseHandle, FILETIME, HANDLE, NTSTATUS, WAIT_OBJECT_0,
};
use windows::Win32::Security::{
    GetTokenInformation, LookupAccountSidW, TokenUser, SID_NAME_USE, TOKEN_QUERY, TOKEN_USER,
};
use windows::Win32::Storage::FileSystem::{
    GetDiskFreeSpaceExW, GetDriveTypeW, GetVolumeInformationW,
};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Power::{
    CallNtPowerInformation, GetSystemPowerStatus, ProcessorInformation, PROCESSOR_POWER_INFORMATION,
    SYSTEM_POWER_STATUS,
};
use windows::Win32::Graphics::Gdi::{EnumDisplayDevicesW, DISPLAY_DEVICEW};
use windows::Win32::System::Performance::{
    PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW,
    PdhOpenQueryW, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY,
};
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows::Win32::System::Registry::{
    RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_LOCAL_MACHINE, KEY_READ,
    KEY_WOW64_64KEY, REG_VALUE_TYPE,
};
use windows::Win32::System::Shutdown::LockWorkStation;
use windows::Win32::System::SystemInformation::{
    GetLogicalProcessorInformation, GlobalMemoryStatusEx, SYSTEM_LOGICAL_PROCESSOR_INFORMATION,
    MEMORYSTATUSEX,
};
use windows::Win32::System::Threading::{
    GetActiveProcessorCount, GetProcessTimes, GetSystemTimes, OpenProcess, OpenProcessToken,
    TerminateProcess, WaitForSingleObject, CREATE_NO_WINDOW, PROCESS_ACCESS_RIGHTS,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE, PROCESS_VM_READ,
};

pub const MAX_PROCESS_LIMIT: usize = 500;
pub const DEFAULT_PROCESS_LIMIT: usize = 150;

/// Core Windows processes that must never be closed from the phone. Killing
/// these can crash the session or destabilise Windows.
const PROTECTED_NAMES: &[&str] = &[
    "system",
    "system idle process",
    "registry",
    "memory compression",
    "secure system",
    "smss.exe",
    "csrss.exe",
    "wininit.exe",
    "services.exe",
    "lsass.exe",
    "winlogon.exe",
    "svchost.exe",
    "dwm.exe",
    "fontdrvhost.exe",
    "sihost.exe",
    "explorer.exe",
    "lsaiso.exe",
    "wudfhost.exe",
];

pub const POWER_ACTIONS: &[&str] = &["shutdown", "restart", "lock", "cancel"];

/// Error that maps directly to an HTTP status + detail message.
#[derive(Debug, Clone)]
pub struct OperationError {
    pub status: u16,
    pub detail: String,
}

impl OperationError {
    pub fn new(status: u16, detail: impl Into<String>) -> Self {
        Self {
            status,
            detail: detail.into(),
        }
    }
}

pub fn round1(value: f64) -> f64 {
    let rounded = (value * 10.0).round() / 10.0;
    if rounded == 0.0 {
        0.0
    } else {
        rounded
    }
}

/// A Win32 handle that is closed automatically when dropped.
struct OwnedHandle(HANDLE);

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

pub fn hostname() -> String {
    std::env::var("COMPUTERNAME")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| "PC".to_string())
}

fn username() -> String {
    let user = std::env::var("USERNAME")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_default();
    let host = hostname();
    if user.is_empty() {
        host
    } else {
        format!("{host}\\{user}")
    }
}

pub fn protection_reason(pid: u32, name: &str) -> Option<&'static str> {
    if pid <= 4 {
        return Some("Critical Windows process");
    }
    if pid == std::process::id() {
        return Some("This is the PC Remote agent");
    }
    let raw = name.trim().to_lowercase();
    let with_ext = if raw.is_empty() || raw.ends_with(".exe") {
        raw.clone()
    } else {
        format!("{raw}.exe")
    };
    if PROTECTED_NAMES.contains(&raw.as_str()) || PROTECTED_NAMES.contains(&with_ext.as_str()) {
        return Some("Protected Windows process");
    }
    None
}

// ------------------------------------------------------------------ registry

unsafe fn reg_read_string(hkey: HKEY, value: &str) -> Option<String> {
    let name: Vec<u16> = value.encode_utf16().chain(std::iter::once(0)).collect();
    let mut value_type = REG_VALUE_TYPE(0);
    let mut size = 0u32;
    let status = RegQueryValueExW(
        hkey,
        PCWSTR(name.as_ptr()),
        None,
        Some(&mut value_type),
        None,
        Some(&mut size),
    );
    if status.0 != 0 || size == 0 || size > 64 * 1024 {
        return None;
    }
    let mut buffer = vec![0u8; size as usize];
    let status = RegQueryValueExW(
        hkey,
        PCWSTR(name.as_ptr()),
        None,
        Some(&mut value_type),
        Some(buffer.as_mut_ptr()),
        Some(&mut size),
    );
    if status.0 != 0 {
        return None;
    }
    // REG_SZ (1) or REG_EXPAND_SZ (2): UTF-16 text, NUL terminated.
    if value_type.0 != 1 && value_type.0 != 2 {
        return None;
    }
    let len = buffer.len() / 2;
    let chars: Vec<u16> = buffer[..len * 2]
        .chunks_exact(2)
        .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
        .collect();
    let end = chars.iter().position(|&c| c == 0).unwrap_or(chars.len());
    Some(String::from_utf16_lossy(&chars[..end]))
}

/// Reads a REG_QWORD / REG_DWORD / 8-byte REG_BINARY value as u64.
unsafe fn reg_read_u64(hkey: HKEY, value: &str) -> Option<u64> {
    let name: Vec<u16> = value.encode_utf16().chain(std::iter::once(0)).collect();
    let mut value_type = REG_VALUE_TYPE(0);
    let mut size = 0u32;
    let status = RegQueryValueExW(
        hkey,
        PCWSTR(name.as_ptr()),
        None,
        Some(&mut value_type),
        None,
        Some(&mut size),
    );
    if status.0 != 0 || size == 0 || size > 8 {
        return None;
    }
    let mut buffer = [0u8; 8];
    let status = RegQueryValueExW(
        hkey,
        PCWSTR(name.as_ptr()),
        None,
        Some(&mut value_type),
        Some(buffer.as_mut_ptr()),
        Some(&mut size),
    );
    if status.0 != 0 {
        return None;
    }
    match value_type.0 {
        4 if size >= 4 => Some(u32::from_le_bytes([buffer[0], buffer[1], buffer[2], buffer[3]]) as u64),
        11 if size >= 8 => Some(u64::from_le_bytes(buffer)),
        3 if size >= 8 => Some(u64::from_le_bytes(buffer)),
        _ => None,
    }
}

fn open_reg_key(path: &str) -> Option<HKEY> {
    let subkey: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
    let mut hkey = HKEY::default();
    let status = unsafe {
        RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            PCWSTR(subkey.as_ptr()),
            None,
            KEY_READ | KEY_WOW64_64KEY,
            &mut hkey,
        )
    };
    if status.0 == 0 {
        Some(hkey)
    } else {
        None
    }
}

/// Marketing name of the CPU, e.g. "AMD Ryzen 5 5500".
fn cpu_name() -> String {
    let Some(key) = open_reg_key("HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0") else {
        return String::new();
    };
    let raw = unsafe { reg_read_string(key, "ProcessorNameString") };
    unsafe {
        let _ = RegCloseKey(key);
    }
    raw.map(|name| name.split_whitespace().collect::<Vec<_>>().join(" "))
        .unwrap_or_default()
}

/// Name of the display adapter currently attached to the desktop.
fn gpu_name() -> Option<String> {
    let mut primary: Option<String> = None;
    let mut attached: Option<String> = None;
    for index in 0..16u32 {
        let mut device = DISPLAY_DEVICEW {
            cb: size_of::<DISPLAY_DEVICEW>() as u32,
            ..Default::default()
        };
        let ok = unsafe { EnumDisplayDevicesW(PCWSTR::null(), index, &mut device, 0) };
        if !ok.as_bool() {
            break;
        }
        let name = u16_to_string(&device.DeviceString).trim().to_string();
        if name.is_empty() {
            continue;
        }
        let flags = device.StateFlags.0;
        if flags & 4 != 0 && primary.is_none() {
            primary = Some(name.clone());
        }
        if flags & 1 != 0 && attached.is_none() {
            attached = Some(name);
        }
    }
    if primary.is_some() {
        return primary;
    }
    if attached.is_some() {
        return attached;
    }
    // Fall back to the display-adapter class registry key.
    let mut found: Option<String> = None;
    let base = "SYSTEM\\CurrentControlSet\\Control\\Class\\{4d36e968-e325-11ce-bfc1-08002be10318}";
    for i in 0..8 {
        let path = format!("{base}\\{i:04}");
        let Some(key) = open_reg_key(&path) else {
            continue;
        };
        let desc = unsafe { reg_read_string(key, "DriverDesc") };
        unsafe {
            let _ = RegCloseKey(key);
        }
        if let Some(desc) = desc.filter(|d| !d.trim().is_empty()) {
            found = Some(desc.trim().to_string());
            break;
        }
    }
    found
}

/// Total dedicated VRAM of the largest display adapter (from the registry).
fn gpu_memory_total() -> Option<u64> {
    let base = "SYSTEM\\CurrentControlSet\\Control\\Class\\{4d36e968-e325-11ce-bfc1-08002be10318}";
    let mut best: Option<u64> = None;
    for i in 0..16 {
        let path = format!("{base}\\{i:04}");
        let Some(key) = open_reg_key(&path) else {
            continue;
        };
        let size = unsafe { reg_read_u64(key, "HardwareInformation.qwMemorySize") };
        unsafe {
            let _ = RegCloseKey(key);
        }
        if let Some(bytes) = size {
            if bytes > 0 && best.map_or(true, |current| bytes > current) {
                best = Some(bytes);
            }
        }
    }
    best
}

/// Formatted values of every instance of a wildcard PDH counter.
unsafe fn pdh_array_entries(counter: PDH_HCOUNTER) -> Option<Vec<(String, f64)>> {
    const PDH_MORE_DATA: u32 = 0x8000_07D2;
    let mut size = 0u32;
    let mut count = 0u32;
    let mut status =
        PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut size, &mut count, None);
    let mut buffer: Vec<u64> = Vec::new();
    for _ in 0..3 {
        if status == PDH_MORE_DATA || (status == 0 && buffer.is_empty() && size > 0) {
            if size == 0 {
                return None;
            }
            let words = (size as usize).div_ceil(8) + 1;
            buffer = vec![0u64; words];
            size = (words * 8) as u32;
            count = 0;
            status = PdhGetFormattedCounterArrayW(
                counter,
                PDH_FMT_DOUBLE,
                &mut size,
                &mut count,
                Some(buffer.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W),
            );
            if status == 0 {
                break;
            }
            if status != PDH_MORE_DATA {
                return None;
            }
            buffer.clear();
        } else {
            return None;
        }
    }
    if status != 0 || buffer.is_empty() || count == 0 {
        return None;
    }
    let items = std::slice::from_raw_parts(
        buffer.as_ptr() as *const PDH_FMT_COUNTERVALUE_ITEM_W,
        count as usize,
    );
    let mut entries = Vec::with_capacity(items.len());
    for item in items {
        if item.FmtValue.CStatus != 0 {
            continue;
        }
        let value = item.FmtValue.Anonymous.doubleValue;
        if !value.is_finite() {
            continue;
        }
        let name = if item.szName.is_null() {
            String::new()
        } else {
            item.szName.to_string().unwrap_or_default()
        };
        entries.push((name, value));
    }
    Some(entries)
}

/// Sums a wildcard PDH counter. When `group_by_engine` is set, values are
/// summed per GPU engine type (3d, copy, video decode...) and the busiest
/// engine is returned, which mirrors how Task Manager reports GPU usage.
unsafe fn pdh_array_sum(counter: PDH_HCOUNTER, group_by_engine: bool) -> Option<f64> {
    let entries = pdh_array_entries(counter)?;
    if group_by_engine {
        let mut per_engine: HashMap<String, f64> = HashMap::new();
        for (name, value) in entries {
            if value <= 0.0 {
                continue;
            }
            let engine = name
                .rsplit("engtype_")
                .next()
                .filter(|part| part.len() < name.len())
                .unwrap_or("total")
                .to_string();
            *per_engine.entry(engine).or_insert(0.0) += value;
        }
        return per_engine.values().copied().fold(None, |best, value| match best {
            Some(current) if current >= value => Some(current),
            _ => Some(value),
        });
    }
    let mut sum = 0.0;
    for (_, value) in entries {
        if value > 0.0 {
            sum += value;
        }
    }
    Some(sum)
}

/// CPU temperature reported by firmware thermal zones through PDH, available
/// without elevation on many laptops. Some desktops expose no thermal zones at
/// all, in which case this returns None. `High Precision Temperature` is in
/// tenths of Kelvin; `Temperature` is in Kelvin.
unsafe fn pdh_thermal_temp() -> Option<f64> {
    const KELVIN_OFFSET: f64 = 273.15;
    let mut query = PDH_HQUERY::default();
    if PdhOpenQueryW(PCWSTR::null(), 0, &mut query) != 0 {
        return None;
    }
    let mut high_precision = PDH_HCOUNTER::default();
    let mut basic = PDH_HCOUNTER::default();
    let hp_path = wide("\\Thermal Zone Information(*)\\High Precision Temperature");
    let basic_path = wide("\\Thermal Zone Information(*)\\Temperature");
    let hp_ok = PdhAddEnglishCounterW(query, PCWSTR(hp_path.as_ptr()), 0, &mut high_precision) == 0;
    let basic_ok = PdhAddEnglishCounterW(query, PCWSTR(basic_path.as_ptr()), 0, &mut basic) == 0;
    let mut temp: Option<f64> = None;
    if hp_ok || basic_ok {
        let mut collected = PdhCollectQueryData(query) == 0;
        if collected {
            std::thread::sleep(Duration::from_millis(100));
            collected = PdhCollectQueryData(query) == 0;
        }
        if collected {
            let hottest = |entries: Vec<(String, f64)>, tenths: bool| -> Option<f64> {
                entries
                    .into_iter()
                    .filter(|(name, _)| !name.eq_ignore_ascii_case("_Total"))
                    .map(|(_, value)| {
                        if tenths {
                            value / 10.0 - KELVIN_OFFSET
                        } else {
                            value - KELVIN_OFFSET
                        }
                    })
                    .filter(|celsius| celsius.is_finite() && (0.0..=145.0).contains(celsius))
                    .fold(None, |best: Option<f64>, celsius| {
                        Some(best.map_or(celsius, |current| current.max(celsius)))
                    })
            };
            if hp_ok {
                temp = pdh_array_entries(high_precision).and_then(|entries| hottest(entries, true));
            }
            if temp.is_none() && basic_ok {
                temp = pdh_array_entries(basic).and_then(|entries| hottest(entries, false));
            }
        }
    }
    let _ = PdhCloseQuery(query);
    temp.map(round1)
}

struct GpuStats {
    name: Option<String>,
    percent: Option<f64>,
    memory_used: Option<u64>,
    memory_total: Option<u64>,
}

/// Best-effort GPU telemetry from Windows performance counters (WDDM 2.0+).
/// Any unavailable value stays None instead of failing the system request.
fn gpu_stats() -> GpuStats {
    let mut stats = GpuStats {
        name: gpu_name(),
        percent: None,
        memory_used: None,
        memory_total: gpu_memory_total(),
    };
    unsafe {
        let mut query = PDH_HQUERY::default();
        if PdhOpenQueryW(PCWSTR::null(), 0, &mut query) != 0 {
            return stats;
        }
        let mut util = PDH_HCOUNTER::default();
        let mut mem = PDH_HCOUNTER::default();
        let util_path: Vec<u16> = "\\GPU Engine(*)\\Utilization Percentage\0"
            .encode_utf16()
            .collect();
        let mem_path: Vec<u16> = "\\GPU Adapter Memory(*)\\Dedicated Usage\0"
            .encode_utf16()
            .collect();
        let util_ok =
            PdhAddEnglishCounterW(query, PCWSTR(util_path.as_ptr()), 0, &mut util) == 0;
        let mem_ok = PdhAddEnglishCounterW(query, PCWSTR(mem_path.as_ptr()), 0, &mut mem) == 0;
        if util_ok || mem_ok {
            let _ = PdhCollectQueryData(query);
            std::thread::sleep(Duration::from_millis(100));
            if PdhCollectQueryData(query) == 0 {
                if util_ok {
                    stats.percent = pdh_array_sum(util, true)
                        .map(|value| round1(value.clamp(0.0, 100.0)));
                }
                if mem_ok {
                    stats.memory_used = pdh_array_sum(mem, false)
                        .filter(|value| value.is_finite() && *value >= 0.0)
                        .map(|value| value.round() as u64);
                }
            }
        }
        let _ = PdhCloseQuery(query);
    }
    stats
}

fn os_info() -> (String, String) {
    let mut build: u32 = 0;
    let subkey: Vec<u16> = "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        let mut hkey = HKEY::default();
        let status = RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            PCWSTR(subkey.as_ptr()),
            None,
            KEY_READ | KEY_WOW64_64KEY,
            &mut hkey,
        );
        if status.0 == 0 {
            let build_text = reg_read_string(hkey, "CurrentBuildNumber")
                .or_else(|| reg_read_string(hkey, "CurrentBuild"))
                .unwrap_or_default();
            build = build_text.trim().parse::<u32>().unwrap_or(0);
            let _ = RegCloseKey(hkey);
        }
    }
    let name = if build >= 22000 {
        "Windows 11".to_string()
    } else if build > 0 {
        "Windows 10".to_string()
    } else {
        "Windows".to_string()
    };
    let version = if build > 0 {
        format!("10.0.{build}")
    } else {
        String::new()
    };
    (name, version)
}

// ------------------------------------------------------------------ CPU / RAM

unsafe fn system_times() -> (u64, u64, u64) {
    let mut idle = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();
    let ok = GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user));
    if ok.is_err() {
        return (0, 0, 0);
    }
    let to_u64 = |ft: &FILETIME| ((ft.dwHighDateTime as u64) << 32) | ft.dwLowDateTime as u64;
    (to_u64(&idle), to_u64(&kernel), to_u64(&user))
}

fn logical_cpu_count() -> u32 {
    let count = unsafe { GetActiveProcessorCount(0xFFFF) };
    count.max(1)
}

fn physical_cpu_count(logical: u32) -> u32 {
    unsafe {
        let mut len = 0u32;
        let _ = GetLogicalProcessorInformation(None, &mut len);
        if len == 0 {
            return logical.max(1);
        }
        let count = len as usize / size_of::<SYSTEM_LOGICAL_PROCESSOR_INFORMATION>();
        let mut buffer: Vec<SYSTEM_LOGICAL_PROCESSOR_INFORMATION> = Vec::with_capacity(count);
        if GetLogicalProcessorInformation(Some(buffer.as_mut_ptr()), &mut len).is_err() {
            return logical.max(1);
        }
        buffer.set_len(count);
        let cores = buffer
            .iter()
            .filter(|entry| {
                entry.Relationship == windows::Win32::System::SystemInformation::RelationProcessorCore
            })
            .count();
        if cores > 0 {
            cores as u32
        } else {
            logical.max(1)
        }
    }
}

fn cpu_freq_mhz(logical: u32) -> Option<f64> {
    let count = logical.max(1) as usize;
    let mut buffer: Vec<PROCESSOR_POWER_INFORMATION> = Vec::with_capacity(count);
    buffer.resize_with(count, || unsafe { std::mem::zeroed() });
    let bytes = (count * size_of::<PROCESSOR_POWER_INFORMATION>()) as u32;
    let status = unsafe {
        CallNtPowerInformation(
            ProcessorInformation,
            None,
            0,
            Some(buffer.as_mut_ptr() as *mut core::ffi::c_void),
            bytes,
        )
    };
    if status != NTSTATUS(0) {
        return None;
    }
    let values: Vec<f64> = buffer
        .iter()
        .filter(|entry| entry.CurrentMhz > 0)
        .map(|entry| entry.CurrentMhz as f64)
        .collect();
    if values.is_empty() {
        return None;
    }
    let avg = values.iter().sum::<f64>() / values.len() as f64;
    Some(round1(avg).round())
}

fn cpu_usage_percent() -> f64 {
    let (idle1, kernel1, user1) = unsafe { system_times() };
    std::thread::sleep(Duration::from_millis(120));
    let (idle2, kernel2, user2) = unsafe { system_times() };
    let total = kernel2.saturating_sub(kernel1).saturating_add(user2.saturating_sub(user1));
    let idle = idle2.saturating_sub(idle1);
    if total == 0 {
        return 0.0;
    }
    let usage = (total.saturating_sub(idle) as f64 / total as f64) * 100.0;
    round1(usage.clamp(0.0, 100.0))
}

fn memory_status() -> MEMORYSTATUSEX {
    unsafe {
        let mut status: MEMORYSTATUSEX = std::mem::zeroed();
        status.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
        if GlobalMemoryStatusEx(&mut status).is_err() {
            status.ullTotalPhys = 0;
            status.ullAvailPhys = 0;
            status.ullTotalPageFile = 0;
            status.ullAvailPageFile = 0;
        }
        status
    }
}

fn battery_info() -> (Option<f64>, Option<bool>) {
    unsafe {
        let mut status: SYSTEM_POWER_STATUS = std::mem::zeroed();
        if GetSystemPowerStatus(&mut status).is_err() {
            return (None, None);
        }
        // BatteryFlag 128 = no system battery; BatteryLifePercent 255 = unknown.
        if status.BatteryFlag & 0x80 != 0 || status.BatteryLifePercent == 255 {
            return (None, None);
        }
        let plugged = match status.ACLineStatus {
            1 => true,
            0 => false,
            _ => return (round1_option(status.BatteryLifePercent as f64), None),
        };
        (Some(status.BatteryLifePercent as f64), Some(plugged))
    }
}

fn round1_option(value: f64) -> Option<f64> {
    Some(round1(value))
}

fn unix_now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

/// Snapshot of CPU, RAM, uptime and basic machine details.
pub fn get_system_info() -> Value {
    let logical = logical_cpu_count();
    let physical = physical_cpu_count(logical);
    let mem = memory_status();
    let total = mem.ullTotalPhys;
    let available = mem.ullAvailPhys;
    let used = total.saturating_sub(available);
    let mem_percent = if total > 0 {
        round1(used as f64 / total as f64 * 100.0)
    } else {
        0.0
    };

    let page_total = mem.ullTotalPageFile;
    let page_free = mem.ullAvailPageFile;
    let swap_percent = if page_total > 0 {
        round1(page_total.saturating_sub(page_free) as f64 / page_total as f64 * 100.0)
    } else {
        0.0
    };

    let uptime_ms = unsafe { windows::Win32::System::SystemInformation::GetTickCount64() };
    let uptime_seconds = uptime_ms / 1000;
    let boot_time = unix_now() - uptime_seconds as f64;
    let (battery_percent, battery_plugged) = battery_info();
    let (os_name, os_version) = os_info();
    let gpu = gpu_stats();
    let temps = crate::temps::read_temps();
    let cpu_temp = temps.cpu.or_else(|| unsafe { pdh_thermal_temp() });

    json!({
        "hostname": hostname(),
        "os": os_name,
        "os_version": os_version,
        "user": username(),
        "cpu_name": cpu_name(),
        "cpu_percent": cpu_usage_percent(),
        "cpu_count": logical,
        "cpu_physical": physical,
        "cpu_freq_mhz": cpu_freq_mhz(logical),
        "gpu_name": gpu.name,
        "gpu_percent": gpu.percent,
        "gpu_memory_used": gpu.memory_used,
        "gpu_memory_total": gpu.memory_total,
        "cpu_temp_c": cpu_temp,
        "gpu_temp_c": temps.gpu,
        "gpu_hotspot_c": temps.gpu_hotspot,
        "memory_total": total,
        "memory_used": used,
        "memory_available": available,
        "memory_percent": mem_percent,
        "swap_percent": swap_percent,
        "boot_time": boot_time,
        "uptime_seconds": uptime_seconds,
        "battery_percent": battery_percent,
        "battery_plugged": battery_plugged,
    })
}

// --------------------------------------------------------------------- disks

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn u16_to_string(chars: &[u16]) -> String {
    let end = chars.iter().position(|&c| c == 0).unwrap_or(chars.len());
    String::from_utf16_lossy(&chars[..end])
}

/// Capacity information for mounted, ready disks (fixed + removable).
pub fn get_disks() -> Vec<Value> {
    let mut disks: Vec<Value> = Vec::new();
    for letter in b'A'..=b'Z' {
        let root = format!("{}:\\", letter as char);
        let root_w = wide(&root);
        let drive_type = unsafe { GetDriveTypeW(PCWSTR(root_w.as_ptr())) };
        // 0 unknown, 1 no root directory; 2 removable, 3 fixed, 4 remote, 5 cdrom, 6 ramdisk.
        if !(2..=6).contains(&drive_type) {
            continue;
        }
        let mut total: u64 = 0;
        let mut free: u64 = 0;
        let available = unsafe {
            GetDiskFreeSpaceExW(
                PCWSTR(root_w.as_ptr()),
                None,
                Some(&mut total),
                Some(&mut free),
            )
        };
        if available.is_err() || total == 0 {
            // Empty CD/DVD drive, disconnected network drive, etc.
            continue;
        }
        let free = free.min(total);
        let used = total - free;
        let percent = round1(used as f64 / total as f64 * 100.0);

        let mut volume = [0u16; 261];
        let mut filesystem = [0u16; 261];
        let info_ok = unsafe {
            GetVolumeInformationW(
                PCWSTR(root_w.as_ptr()),
                Some(&mut volume),
                None,
                None,
                None,
                Some(&mut filesystem),
            )
        };
        let fstype = if info_ok.is_ok() {
            u16_to_string(&filesystem)
        } else {
            String::new()
        };
        let label = root.trim_end_matches(['\\', '/']).to_string();

        disks.push(json!({
            "device": root,
            "mountpoint": root,
            "label": if label.is_empty() { root.clone() } else { label },
            "fstype": fstype,
            "total": total,
            "used": used,
            "free": free,
            "percent": percent,
            "removable": drive_type == 2,
        }));
    }
    disks.sort_by_key(|disk| {
        disk.get("mountpoint")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_lowercase()
    });
    disks
}

// ----------------------------------------------------------------- processes

fn filetime_to_u64(ft: &FILETIME) -> u64 {
    ((ft.dwHighDateTime as u64) << 32) | ft.dwLowDateTime as u64
}

fn unix_from_filetime(ft: &FILETIME) -> f64 {
    filetime_to_u64(ft) as f64 / 10_000_000.0 - 11_644_473_600.0
}

struct ProcEntry {
    pid: u32,
    name: String,
    threads: u32,
}

fn snapshot_processes() -> Vec<ProcEntry> {
    let mut entries = Vec::new();
    unsafe {
        let snapshot = match CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) {
            Ok(handle) => OwnedHandle(handle),
            Err(_) => return entries,
        };
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        if Process32FirstW(snapshot.0, &mut entry).is_ok() {
            loop {
                let pid = entry.th32ProcessID;
                if pid != 0 {
                    entries.push(ProcEntry {
                        pid,
                        name: u16_to_string(&entry.szExeFile),
                        threads: entry.cntThreads,
                    });
                }
                if Process32NextW(snapshot.0, &mut entry).is_err() {
                    break;
                }
            }
        }
    }
    entries
}

#[derive(Clone, Copy)]
struct CpuTimes {
    kernel: u64,
    user: u64,
}

struct ProcDetails {
    times: Option<(u64, u64)>,
    create_time: Option<f64>,
    memory: u64,
    username: Option<String>,
}

fn username_from_handle(process: HANDLE) -> Option<String> {
    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(process, TOKEN_QUERY, &mut token).is_err() {
            return None;
        }
        let token = OwnedHandle(token);
        let mut needed = 0u32;
        let _ = GetTokenInformation(token.0, TokenUser, None, 0, &mut needed);
        if needed == 0 || needed > 16 * 1024 {
            return None;
        }
        let mut buffer = vec![0u8; needed as usize];
        if GetTokenInformation(
            token.0,
            TokenUser,
            Some(buffer.as_mut_ptr() as *mut core::ffi::c_void),
            needed,
            &mut needed,
        )
        .is_err()
        {
            return None;
        }
        let user = &*(buffer.as_ptr() as *const TOKEN_USER);
        let sid = user.User.Sid;
        let mut name_len = 0u32;
        let mut domain_len = 0u32;
        let mut sid_type = SID_NAME_USE(0);
        let _ = LookupAccountSidW(
            PCWSTR::null(),
            sid,
            None,
            &mut name_len,
            None,
            &mut domain_len,
            &mut sid_type,
        );
        if name_len == 0 {
            return None;
        }
        let mut name = vec![0u16; name_len as usize + 1];
        let mut domain = vec![0u16; domain_len as usize + 1];
        let ok = LookupAccountSidW(
            PCWSTR::null(),
            sid,
            Some(PWSTR(name.as_mut_ptr())),
            &mut name_len,
            Some(PWSTR(domain.as_mut_ptr())),
            &mut domain_len,
            &mut sid_type,
        );
        if ok.is_err() {
            return None;
        }
        let name = u16_to_string(&name[..(name_len as usize).min(name.len())]);
        let domain = u16_to_string(&domain[..(domain_len as usize).min(domain.len())]);
        if name.is_empty() {
            None
        } else if domain.is_empty() {
            Some(name)
        } else {
            Some(format!("{domain}\\{name}"))
        }
    }
}

fn read_details(pid: u32) -> ProcDetails {
    let mut details = ProcDetails {
        times: None,
        create_time: None,
        memory: 0,
        username: None,
    };
    unsafe {
        let handle = match OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            Ok(handle) => OwnedHandle(handle),
            Err(_) => return details,
        };
        let mut creation = FILETIME::default();
        let mut exit = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut user = FILETIME::default();
        if GetProcessTimes(
            handle.0,
            &mut creation,
            &mut exit,
            &mut kernel,
            &mut user,
        )
        .is_ok()
        {
            details.times = Some((filetime_to_u64(&kernel), filetime_to_u64(&user)));
            let created = unix_from_filetime(&creation);
            if created > 0.0 {
                details.create_time = Some(created);
            }
        }
        details.username = username_from_handle(handle.0);
        drop(handle);

        // Working set needs PROCESS_VM_READ; fall back to 0 for protected processes.
        if let Ok(mem_handle) = OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ,
            false,
            pid,
        ) {
            let mem_handle = OwnedHandle(mem_handle);
            let mut counters: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
            counters.cb = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
            if GetProcessMemoryInfo(mem_handle.0, &mut counters, counters.cb).is_ok() {
                details.memory = counters.WorkingSetSize as u64;
            }
        }
    }
    details
}

fn normalize_sort(sort: &str) -> Result<String, OperationError> {
    let value = sort.trim().to_lowercase();
    let value = if value.is_empty() { "cpu".to_string() } else { value };
    match value.as_str() {
        "cpu" | "memory" | "name" => Ok(value),
        _ => Err(OperationError::new(400, "sort must be one of: cpu, memory, name")),
    }
}

/// Return running processes sorted by CPU, memory or name.
///
/// CPU values are normalised to the whole machine (0-100%), matching the
/// total CPU usage on the dashboard.
pub fn list_processes(sort: &str, query: &str, limit: usize) -> Result<Value, OperationError> {
    list_processes_page(sort, query, limit, 0)
}

/// Paged variant of [`list_processes`]: skips the first `offset` matching
/// processes after sorting and returns up to `limit` rows plus the total and
/// effective offset so callers can build pagination controls.
pub fn list_processes_page(
    sort: &str,
    query: &str,
    limit: usize,
    offset: usize,
) -> Result<Value, OperationError> {
    let sort_key = normalize_sort(sort)?;
    let limit = limit.clamp(1, MAX_PROCESS_LIMIT);
    let needle: String = query.trim().to_lowercase().chars().take(64).collect();
    let cores = logical_cpu_count().max(1);
    let mem = memory_status();
    let total_memory = mem.ullTotalPhys.max(1);

    // First CPU sample.
    let started = Instant::now();
    let mut first: HashMap<u32, CpuTimes> = HashMap::new();
    for entry in snapshot_processes() {
        if let Some(details) = {
            let d = read_details(entry.pid);
            d.times.map(|(k, u)| (d, k, u))
        } {
            first.insert(entry.pid, CpuTimes { kernel: details.1, user: details.2 });
        }
    }

    // Wait briefly so the second sample gives every process a real delta.
    std::thread::sleep(Duration::from_millis(120));
    let elapsed = started.elapsed().as_secs_f64().max(0.001);

    let mut rows: Vec<Value> = Vec::new();
    let mut cpu_values: Vec<(f64, u64, String, u32)> = Vec::new();

    for entry in snapshot_processes() {
        let pid = entry.pid;
        if pid == 0 {
            // Windows "System Idle Process" only represents idle CPU time.
            continue;
        }
        let name = if entry.name.trim().is_empty() {
            format!("PID {pid}")
        } else {
            entry.name.clone()
        };
        if !needle.is_empty() && !name.to_lowercase().contains(&needle) && pid.to_string() != needle
        {
            continue;
        }
        let details = read_details(pid);
        let cpu = match (details.times, first.get(&pid)) {
            (Some((k2, u2)), Some(prev)) => {
                let dk = k2.saturating_sub(prev.kernel);
                let du = u2.saturating_sub(prev.user);
                let raw = ((dk + du) as f64 / (elapsed * 10_000_000.0 * cores as f64)) * 100.0;
                round1(raw.clamp(0.0, 100.0))
            }
            _ => 0.0,
        };
        let memory_bytes = details.memory;
        let memory_percent = round1((memory_bytes as f64 / total_memory as f64 * 100.0).clamp(0.0, 100.0));
        let row = json!({
            "pid": pid,
            "name": name,
            "username": details.username,
            "status": "running",
            "cpu_percent": cpu,
            "memory_bytes": memory_bytes,
            "memory_percent": memory_percent,
            "create_time": details.create_time,
            "num_threads": entry.threads,
            "protected": protection_reason(pid, &name).is_some(),
        });
        cpu_values.push((cpu, memory_bytes, name.to_lowercase(), pid));
        rows.push(row);
    }

    let mut order: Vec<usize> = (0..rows.len()).collect();
    match sort_key.as_str() {
        "memory" => order.sort_by(|&a, &b| {
            let (_, ma, na, pa) = &cpu_values[a];
            let (_, mb, nb, pb) = &cpu_values[b];
            mb.cmp(ma).then(na.cmp(nb)).then(pa.cmp(pb))
        }),
        "name" => order.sort_by(|&a, &b| {
            let (_, _, na, pa) = &cpu_values[a];
            let (_, _, nb, pb) = &cpu_values[b];
            na.cmp(nb).then(pa.cmp(pb))
        }),
        _ => order.sort_by(|&a, &b| {
            let (ca, ma, na, pa) = &cpu_values[a];
            let (cb, mb, nb, pb) = &cpu_values[b];
            cb.partial_cmp(ca)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(mb.cmp(ma))
                .then(na.cmp(nb))
                .then(pa.cmp(pb))
        }),
    }

    let total = rows.len();
    let offset = offset.min(total);
    let selected: Vec<Value> = order
        .into_iter()
        .skip(offset)
        .take(limit)
        .map(|index| rows[index].take())
        .collect();

    Ok(json!({
        "processes": selected,
        "total": total,
        "offset": offset,
        "limit": limit,
        "sort": sort_key,
        "timestamp": unix_now(),
    }))
}

// ------------------------------------------------------------- process kill

fn process_name_from_snapshot(pid: u32) -> Option<String> {
    snapshot_processes()
        .into_iter()
        .find(|entry| entry.pid == pid)
        .map(|entry| entry.name)
}

fn is_win32_error(error: &windows::core::Error, code: u32) -> bool {
    (error.code().0 as u32 & 0xFFFF) == code
}

/// Close a process. Protected/own processes are refused.
pub fn kill_process(pid: i32, dry_run: bool) -> Result<Value, OperationError> {
    if pid <= 0 {
        return Err(OperationError::new(404, "Process not found"));
    }
    let pid_u = pid as u32;
    let snapshot_name = process_name_from_snapshot(pid_u);
    let query = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid_u) };

    let (name, exists) = match &query {
        Ok(handle) => {
            // The handle is only needed for the existence check.
            unsafe {
                let _ = CloseHandle(*handle);
            }
            (
                snapshot_name.clone().unwrap_or_default(),
                true,
            )
        }
        Err(error) => {
            let no_access = is_win32_error(error, 5);
            (snapshot_name.clone().unwrap_or_default(), no_access && snapshot_name.is_some())
        }
    };
    if !exists {
        return Err(OperationError::new(404, "Process not found"));
    }

    if let Some(reason) = protection_reason(pid_u, &name) {
        return Err(OperationError::new(
            403,
            format!("Cannot close process: {reason}"),
        ));
    }

    if dry_run {
        let label = if name.is_empty() { "process" } else { &name };
        return Ok(json!({
            "ok": true,
            "dry_run": true,
            "pid": pid_u,
            "name": name,
            "message": format!("Dry run: would close {label}"),
        }));
    }

    // SYNCHRONIZE access is needed so WaitForSingleObject can wait on the
    // handle after TerminateProcess (value 0x00100000).
    let access = PROCESS_TERMINATE | PROCESS_ACCESS_RIGHTS(0x0010_0000);
    let handle = match unsafe { OpenProcess(access, false, pid_u) } {
        Ok(handle) => OwnedHandle(handle),
        Err(error) => {
            if is_win32_error(&error, 5) {
                return Err(OperationError::new(
                    403,
                    "Access denied - run the agent as administrator to close this process",
                ));
            }
            return Err(OperationError::new(404, "Process not found"));
        }
    };

    if let Err(error) = unsafe { TerminateProcess(handle.0, 1) } {
        if is_win32_error(&error, 5) {
            return Err(OperationError::new(
                403,
                "Access denied - run the agent as administrator to close this process",
            ));
        }
        return Err(OperationError::new(500, format!("Could not close process: {error}")));
    }
    let waited = unsafe { WaitForSingleObject(handle.0, 3000) };
    if waited != WAIT_OBJECT_0 {
        return Err(OperationError::new(500, "The process did not close in time"));
    }

    Ok(json!({
        "ok": true,
        "pid": pid_u,
        "name": name,
        "message": format!("Closed {}", if name.is_empty() { "process" } else { &name }),
    }))
}

// --------------------------------------------------------------------- power

fn power_command(action: &str) -> Option<Vec<&'static str>> {
    match action {
        "shutdown" => Some(vec!["shutdown", "/s", "/t", "2", "/c", "PC Remote"]),
        "restart" => Some(vec!["shutdown", "/r", "/t", "2", "/c", "PC Remote"]),
        "cancel" => Some(vec!["shutdown", "/a"]),
        _ => None,
    }
}

/// Shut down, restart, lock or cancel a pending shutdown.
pub fn power_action(action: &str, dry_run: bool) -> Result<Value, OperationError> {
    let act = action.trim().to_lowercase();
    if !POWER_ACTIONS.contains(&act.as_str()) {
        return Err(OperationError::new(
            400,
            "action must be shutdown, restart, lock or cancel",
        ));
    }

    if act == "lock" {
        if dry_run {
            return Ok(json!({
                "ok": true,
                "dry_run": true,
                "action": act,
                "message": "Dry run: would lock the workstation",
            }));
        }
        unsafe { LockWorkStation() }
            .map_err(|error| OperationError::new(500, format!("Could not lock the workstation: {error}")))?;
        return Ok(json!({
            "ok": true,
            "action": act,
            "message": "Workstation locked",
        }));
    }

    let command = power_command(&act).expect("validated power action");
    if dry_run {
        return Ok(json!({
            "ok": true,
            "dry_run": true,
            "action": act,
            "command": command,
            "message": format!("Dry run: would run {}", command.join(" ")),
        }));
    }

    let output = Command::new(command[0])
        .args(&command[1..])
        .creation_flags(CREATE_NO_WINDOW.0)
        .output()
        .map_err(|error| OperationError::new(500, format!("Could not run power action: {error}")))?;
    if !output.status.success() {
        let stderr = decode_console(&output.stderr);
        let stdout = decode_console(&output.stdout);
        let message = if !stderr.is_empty() {
            stderr
        } else if !stdout.is_empty() {
            stdout
        } else {
            "Power action failed".to_string()
        };
        let status = if act == "cancel" { 409 } else { 500 };
        return Err(OperationError::new(status, message));
    }

    let message = match act.as_str() {
        "shutdown" => "Shutting down in 2 seconds",
        "restart" => "Restarting in 2 seconds",
        _ => "Shutdown cancelled",
    };
    Ok(json!({
        "ok": true,
        "action": act,
        "message": message,
    }))
}

fn decode_console(bytes: &[u8]) -> String {
    // shutdown.exe output is usually ASCII/ANSI (OEM); lossy UTF-8 is close
    // enough for an error detail. Strip the UTF-8 BOM some tools emit.
    let text = String::from_utf8_lossy(bytes);
    text.trim_start_matches('\u{feff}').trim().to_string()
}

/// Best-effort list of LAN URLs for the pairing banner.
pub fn get_lan_urls(port: u16) -> Vec<String> {
    let mut addresses: Vec<String> = Vec::new();
    if let Ok(interfaces) = if_addrs::get_if_addrs() {
        for iface in interfaces {
            let ip = match iface.ip() {
                std::net::IpAddr::V4(v4) => v4,
                std::net::IpAddr::V6(_) => continue,
            };
            if ip.is_loopback() || ip.is_link_local() {
                continue;
            }
            addresses.push(ip.to_string());
        }
    }
    if addresses.is_empty() {
        if let Ok(sock) = std::net::UdpSocket::bind("0.0.0.0:0") {
            if sock.connect("8.8.8.8:80").is_ok() {
                if let Ok(local) = sock.local_addr() {
                    let ip = local.ip();
                    if !ip.is_loopback() {
                        addresses.push(ip.to_string());
                    }
                }
            }
        }
    }
    addresses.sort();
    addresses.dedup();
    // 192.168.* addresses first (typical home Wi-Fi), then the rest.
    addresses.sort_by_key(|ip| !ip.starts_with("192.168."));
    addresses
        .into_iter()
        .map(|ip| format!("http://{ip}:{port}"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protected_processes_are_detected() {
        assert_eq!(protection_reason(4, "System"), Some("Critical Windows process"));
        assert_eq!(protection_reason(0, ""), Some("Critical Windows process"));
        assert_eq!(
            protection_reason(123, "explorer.exe"),
            Some("Protected Windows process")
        );
        assert_eq!(protection_reason(123, "Explorer"), Some("Protected Windows process"));
        assert_eq!(protection_reason(123, "csrss.exe"), Some("Protected Windows process"));
        assert_eq!(protection_reason(123, "chrome.exe"), None);
        assert_eq!(protection_reason(123, "notepad.exe"), None);
        assert_eq!(
            protection_reason(std::process::id(), "pc-remote-agent.exe"),
            Some("This is the PC Remote agent")
        );
    }

    #[test]
    fn power_commands_match_the_agent_contract() {
        assert_eq!(
            power_command("shutdown").unwrap(),
            ["shutdown", "/s", "/t", "2", "/c", "PC Remote"]
        );
        assert_eq!(
            power_command("restart").unwrap(),
            ["shutdown", "/r", "/t", "2", "/c", "PC Remote"]
        );
        assert_eq!(power_command("cancel").unwrap(), ["shutdown", "/a"]);
        assert!(power_command("format").is_none());
    }

    #[test]
    fn dry_run_power_actions_never_execute() {
        for action in ["shutdown", "restart", "cancel", "lock"] {
            let result = power_action(action, true).unwrap();
            assert_eq!(result["ok"], true);
            assert_eq!(result["dry_run"], true);
            assert_eq!(result["action"], action);
        }
        let shutdown = power_action("shutdown", true).unwrap();
        assert!(shutdown["command"]
            .as_array()
            .unwrap()
            .iter()
            .any(|part| part == "/s"));
        assert!(power_action("format", true).is_err());
        assert!(power_action("", true).is_err());
        assert_eq!(power_action("format", true).unwrap_err().status, 400);
    }

    #[test]
    fn system_info_looks_sane() {
        let info = get_system_info();
        assert!(info["cpu_count"].as_u64().unwrap() >= 1);
        assert!(info["cpu_physical"].as_u64().unwrap() >= 1);
        assert!(info["memory_total"].as_u64().unwrap() > 0);
        assert!(info["memory_used"].as_u64().unwrap() <= info["memory_total"].as_u64().unwrap());
        assert!(info["memory_percent"].as_f64().unwrap() >= 0.0);
        assert!(info["memory_percent"].as_f64().unwrap() <= 100.0);
        assert!(info["cpu_percent"].as_f64().unwrap() >= 0.0);
        assert!(info["cpu_percent"].as_f64().unwrap() <= 100.0);
        assert!(info["uptime_seconds"].as_u64().unwrap() > 0);
        assert!(!info["hostname"].as_str().unwrap().is_empty());
        assert!(info["os"].as_str().unwrap().starts_with("Windows"));
    }

    #[test]
    fn hardware_telemetry_is_optional_but_consistent() {
        let info = get_system_info();
        assert!(info["cpu_name"].is_string());
        assert!(info["gpu_name"].is_string() || info["gpu_name"].is_null());
        if let Some(percent) = info["gpu_percent"].as_f64() {
            assert!((0.0..=100.0).contains(&percent), "gpu_percent out of range: {percent}");
        } else {
            assert!(info["gpu_percent"].is_null());
        }
        if let Some(used) = info["gpu_memory_used"].as_u64() {
            if let Some(total) = info["gpu_memory_total"].as_u64() {
                assert!(total > 0, "gpu_memory_total must be positive when present");
                assert!(used <= total + total / 4, "gpu_memory_used exceeds VRAM: {used} > {total}");
            }
        }
        if !info["gpu_name"].is_null() {
            assert!(!info["gpu_name"].as_str().unwrap().trim().is_empty());
        }
        // Temperatures are optional (no sensor / no driver / no thermal zones).
        for key in ["cpu_temp_c", "gpu_temp_c", "gpu_hotspot_c"] {
            match info[key].as_f64() {
                Some(temp) => assert!(
                    (0.0..=145.0).contains(&temp),
                    "{key} out of range: {temp}"
                ),
                None => assert!(info[key].is_null(), "{key} must be a number or null"),
            }
        }
    }

    #[test]
    fn disks_are_reported() {
        let disks = get_disks();
        assert!(!disks.is_empty(), "expected at least one mounted disk");
        for disk in &disks {
            let total = disk["total"].as_u64().unwrap();
            let used = disk["used"].as_u64().unwrap();
            let free = disk["free"].as_u64().unwrap();
            assert!(total > 0);
            assert!(used + free <= total);
            let percent = disk["percent"].as_f64().unwrap();
            assert!((0.0..=100.0).contains(&percent));
            assert!(disk["mountpoint"].as_str().unwrap().ends_with(":\\"));
        }
    }

    #[test]
    fn process_list_sorting_filtering_and_protection() {
        let all = list_processes("cpu", "", 500).unwrap();
        let total = all["total"].as_u64().unwrap();
        assert!(total >= 1);
        let rows = all["processes"].as_array().unwrap();
        assert!(!rows.is_empty());
        let mut previous = f64::INFINITY;
        for row in rows {
            let cpu = row["cpu_percent"].as_f64().unwrap();
            assert!((0.0..=100.0).contains(&cpu));
            assert!(cpu <= previous + 1e-9, "CPU sort is not descending");
            previous = cpu;
            assert!(row["pid"].as_u64().unwrap() != 0);
            assert!(row["protected"].is_boolean());
        }
        let own = rows
            .iter()
            .find(|row| row["pid"].as_u64() == Some(std::process::id() as u64));
        if let Some(own) = own {
            assert_eq!(own["protected"], true);
        }

        let by_memory = list_processes("memory", "", 20).unwrap();
        let mem_rows = by_memory["processes"].as_array().unwrap();
        assert!(mem_rows.len() <= 20);
        let mems: Vec<u64> = mem_rows
            .iter()
            .map(|row| row["memory_bytes"].as_u64().unwrap())
            .collect();
        assert!(mems.windows(2).all(|pair| pair[0] >= pair[1]));

        let by_name = list_processes("name", "", 500).unwrap();
        let names: Vec<String> = by_name["processes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| row["name"].as_str().unwrap().to_lowercase())
            .collect();
        assert!(names.windows(2).all(|pair| pair[0] <= pair[1]));

        let filtered = list_processes("name", "system", 500).unwrap();
        let filtered_rows = filtered["processes"].as_array().unwrap();
        assert!(filtered_rows
            .iter()
            .all(|row| row["name"].as_str().unwrap().to_lowercase().contains("system")));

        assert_eq!(list_processes("bogus", "", 10).unwrap_err().status, 400);

        let page1 = list_processes_page("name", "", 2, 0).unwrap();
        let page2 = list_processes_page("name", "", 2, 2).unwrap();
        assert_eq!(page1["offset"], 0);
        assert_eq!(page1["limit"], 2);
        assert_eq!(page2["offset"], 2);
        assert!(page1["total"].as_u64().unwrap() >= 2);
        assert!(page2["total"].as_u64().unwrap() >= 2);
        let rows1 = page1["processes"].as_array().unwrap();
        let rows2 = page2["processes"].as_array().unwrap();
        assert!(rows1.len() <= 2 && rows2.len() <= 2);
        let pids1: Vec<u64> = rows1.iter().map(|r| r["pid"].as_u64().unwrap()).collect();
        let pids2: Vec<u64> = rows2.iter().map(|r| r["pid"].as_u64().unwrap()).collect();
        assert!(pids1.iter().all(|pid| !pids2.contains(pid)), "pages overlap");
        let beyond = list_processes_page("cpu", "", 5, 1_000_000).unwrap();
        assert_eq!(
            beyond["offset"].as_u64().unwrap(),
            beyond["total"].as_u64().unwrap()
        );
        assert!(beyond["processes"].as_array().unwrap().is_empty());
    }

    #[test]
    fn kill_refuses_protected_and_missing_processes() {
        let err = kill_process(4, true).unwrap_err();
        assert_eq!(err.status, 403);
        assert!(err.detail.contains("Cannot close process"));
        let err = kill_process(i32::MAX, true).unwrap_err();
        assert_eq!(err.status, 404);
    }

    #[test]
    fn kill_dry_run_does_not_touch_the_process() {
        let mut child = Command::new("cmd")
            .args(["/C", "ping", "-n", "20", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .creation_flags(CREATE_NO_WINDOW.0)
            .spawn()
            .unwrap();
        let pid = child.id() as i32;
        std::thread::sleep(Duration::from_millis(250));
        let result = kill_process(pid, true).unwrap();
        assert_eq!(result["dry_run"], true);
        assert!(child.try_wait().unwrap().is_none(), "dry-run must not kill");
        let _ = child.kill();
        let _ = child.wait();
    }

    #[test]
    fn real_kill_terminates_a_process() {
        let mut child = Command::new("cmd")
            .args(["/C", "ping", "-n", "20", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .creation_flags(CREATE_NO_WINDOW.0)
            .spawn()
            .unwrap();
        let pid = child.id() as i32;
        std::thread::sleep(Duration::from_millis(250));
        let result = kill_process(pid, false).unwrap();
        assert_eq!(result["ok"], true);
        assert_eq!(result["pid"], pid);
        let status = child.wait().unwrap();
        assert!(!status.success());
    }
}
