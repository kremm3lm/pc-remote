//! Remote screen input: validates phone commands and applies them to Windows
//! with SendInput / SetCursorPos / clipboard paste. In `--dry-run` mode the
//! commands are validated and recorded but never executed.

use std::mem::size_of;
use std::sync::Mutex;
use std::time::Duration;

use serde_json::{json, Value};
use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
    SetClipboardData,
};
use windows::Win32::System::Memory::{
    GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT, KEYBD_EVENT_FLAGS,
    KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, MOUSEINPUT, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP,
    MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP,
    MOUSEEVENTF_WHEEL, MOUSE_EVENT_FLAGS, VIRTUAL_KEY,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, SetCursorPos, SM_CXSCREEN, SM_CYSCREEN,
};

use crate::screen::list_monitors;

const CF_UNICODETEXT: u32 = 13;
const WHEEL_DELTA: u32 = 120;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandError(pub String);

impl std::fmt::Display for CommandError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for CommandError {}

/// Canvas size used for mapping normalised 0..1 phone coordinates.
fn screen_size() -> (i32, i32) {
    unsafe {
        let width = GetSystemMetrics(SM_CXSCREEN).max(1);
        let height = GetSystemMetrics(SM_CYSCREEN).max(1);
        (width, height)
    }
}

pub fn pixel_from_unit(x: f64, y: f64, width: i32, height: i32) -> (i32, i32) {
    let px = (x.clamp(0.0, 1.0) * (width.max(1) - 1) as f64).round() as i32;
    let py = (y.clamp(0.0, 1.0) * (height.max(1) - 1) as f64).round() as i32;
    (px, py)
}

/// Maps normalised image coordinates (0..1) onto a rectangle given in
/// virtual-desktop pixels. Used so a stream of a secondary monitor maps taps
/// onto that monitor's own origin instead of the primary display.
pub fn pixel_in_rect(x: f64, y: f64, rect: MonitorRect) -> (i32, i32) {
    let (left, top, width, height) = rect;
    let (px, py) = pixel_from_unit(x, y, width, height);
    (left.saturating_add(px), top.saturating_add(py))
}

/// Bounding rectangle `(left, top, width, height)` in virtual-screen pixels.
pub type MonitorRect = (i32, i32, i32, i32);

fn primary_rect() -> MonitorRect {
    let (width, height) = screen_size();
    (0, 0, width, height)
}

/// Rectangle of the selected monitor, falling back to the primary display
/// when `monitor` is `None` or no longer attached.
fn monitor_rect(monitor: Option<usize>) -> MonitorRect {
    if let Some(index) = monitor {
        if let Some(info) = list_monitors().get(index) {
            return (info.x, info.y, info.width, info.height);
        }
    }
    primary_rect()
}

/// Canonical key names accepted by `key` / `hotkey` commands, with their
/// virtual-key code and whether they are extended keys.
pub fn key_info(key: &str) -> Option<(u16, bool)> {
    let (vk, extended): (u16, bool) = match key {
        "space" => (0x20, false),
        "enter" => (0x0D, false),
        "tab" => (0x09, false),
        "esc" => (0x1B, false),
        "backspace" => (0x08, false),
        "delete" => (0x2E, true),
        "insert" => (0x2D, true),
        "up" => (0x26, true),
        "down" => (0x28, true),
        "left" => (0x25, true),
        "right" => (0x27, true),
        "home" => (0x24, true),
        "end" => (0x23, true),
        "pageup" => (0x21, true),
        "pagedown" => (0x22, true),
        "capslock" => (0x14, false),
        "numlock" => (0x90, true),
        "scrolllock" => (0x91, false),
        "printscreen" => (0x2C, true),
        "pause" => (0x13, false),
        "apps" => (0x5D, true),
        "win" => (0x5B, false),
        "ctrl" => (0x11, false),
        "alt" => (0x12, false),
        "shift" => (0x10, false),
        "volumeup" => (0xAF, false),
        "volumedown" => (0xAE, false),
        "volumemute" => (0xAD, false),
        "playpause" => (0xB3, false),
        "nexttrack" => (0xB0, false),
        "prevtrack" => (0xB1, false),
        "f1" => (0x70, false),
        "f2" => (0x71, false),
        "f3" => (0x72, false),
        "f4" => (0x73, false),
        "f5" => (0x74, false),
        "f6" => (0x75, false),
        "f7" => (0x76, false),
        "f8" => (0x77, false),
        "f9" => (0x78, false),
        "f10" => (0x79, false),
        "f11" => (0x7A, false),
        "f12" => (0x7B, false),
        single if single.len() == 1 => {
            let ch = single.as_bytes()[0];
            if ch.is_ascii_lowercase() {
                (0x41u16 + u16::from(ch - b'a'), false)
            } else if ch.is_ascii_digit() {
                (0x30u16 + u16::from(ch - b'0'), false)
            } else {
                return None;
            }
        }
        _ => return None,
    };
    Some((vk, extended))
}

fn normalize_key(raw: &str) -> Result<String, CommandError> {
    let clean = raw.trim().to_lowercase();
    let canonical = match clean.as_str() {
        "return" => "enter",
        "escape" => "esc",
        "del" => "delete",
        "winleft" | "winright" => "win",
        "ctrlleft" | "ctrlright" => "ctrl",
        "altleft" | "altright" => "alt",
        "shiftleft" | "shiftright" => "shift",
        other => other,
    };
    if key_info(canonical).is_none() {
        return Err(CommandError(format!("Unsupported key: {raw:?}")));
    }
    Ok(canonical.to_string())
}

fn is_modifier(key: &str) -> bool {
    matches!(key, "ctrl" | "alt" | "shift" | "win")
}

fn key_string(value: Option<&Value>) -> String {
    match value {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(text)) => text.clone(),
        Some(Value::Number(number)) => number.to_string(),
        Some(Value::Bool(flag)) => flag.to_string(),
        Some(_) => String::new(),
    }
}

fn unit_value(value: Option<&Value>) -> Result<f64, CommandError> {
    let number = match value {
        Some(Value::Number(n)) => n.as_f64(),
        Some(Value::String(s)) => s.trim().parse::<f64>().ok(),
        _ => None,
    };
    let number = number.ok_or_else(|| CommandError("Invalid coordinate".into()))?;
    if !number.is_finite() {
        return Err(CommandError("Invalid coordinate".into()));
    }
    Ok(number.clamp(0.0, 1.0))
}

fn int_value(value: &Value) -> Option<i64> {
    match value {
        Value::Number(n) => n
            .as_i64()
            .or_else(|| n.as_f64().filter(|f| f.is_finite()).map(|f| f.trunc() as i64)),
        Value::String(s) => s.trim().parse::<i64>().ok(),
        _ => None,
    }
}

fn f64_value(value: &Value) -> Option<f64> {
    match value {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse::<f64>().ok(),
        _ => None,
    }
}

enum MouseButton {
    Left,
    Right,
    Middle,
}

fn parse_button(command: &Value) -> Result<MouseButton, CommandError> {
    let raw = match command.get("button") {
        None | Some(Value::Null) => "left".to_string(),
        Some(Value::String(text)) => {
            let clean = text.trim().to_lowercase();
            if clean.is_empty() {
                "left".to_string()
            } else {
                clean
            }
        }
        Some(_) => return Err(CommandError("Invalid mouse button".into())),
    };
    match raw.as_str() {
        "left" => Ok(MouseButton::Left),
        "right" => Ok(MouseButton::Right),
        "middle" => Ok(MouseButton::Middle),
        _ => Err(CommandError("Invalid mouse button".into())),
    }
}

/// Validated command, ready to execute or record.
enum Action {
    MouseMove { x: f64, y: f64 },
    Click { x: f64, y: f64, button: MouseButton, clicks: u32 },
    MouseDown { x: f64, y: f64 },
    MouseUp,
    Scroll { steps: i32 },
    Text { text: String },
    Key { key: String },
    Hotkey { keys: Vec<String> },
}

impl Action {
    /// Image coordinates normalised to the streamed monitor (0..1 -> pixels).
    fn pixel(&self, rect: MonitorRect) -> Option<(i32, i32)> {
        let (x, y) = match self {
            Action::MouseMove { x, y }
            | Action::Click { x, y, .. }
            | Action::MouseDown { x, y } => (*x, *y),
            _ => return None,
        };
        Some(pixel_in_rect(x, y, rect))
    }
}

fn parse_action(command: &Value) -> Result<Action, CommandError> {
    let object = command
        .as_object()
        .ok_or_else(|| CommandError("Command must be a JSON object".into()))?;
    let ctype = match object.get("type") {
        Some(Value::String(text)) => text.as_str(),
        _ => "",
    };

    match ctype {
        "mouse_move" => Ok(Action::MouseMove {
            x: unit_value(command.get("x"))?,
            y: unit_value(command.get("y"))?,
        }),
        "click" => {
            let x = unit_value(command.get("x"))?;
            let y = unit_value(command.get("y"))?;
            let button = parse_button(command)?;
            let clicks = match command.get("clicks") {
                None | Some(Value::Null) => 1,
                Some(value) => int_value(value)
                    .ok_or_else(|| CommandError("Invalid click count".into()))?,
            };
            let clicks = clicks.clamp(1, 2) as u32;
            Ok(Action::Click {
                x,
                y,
                button,
                clicks,
            })
        }
        "mouse_down" => Ok(Action::MouseDown {
            x: unit_value(command.get("x"))?,
            y: unit_value(command.get("y"))?,
        }),
        "mouse_up" => Ok(Action::MouseUp),
        "scroll" => {
            let raw = match command.get("amount") {
                None => 0.0,
                Some(value) => f64_value(value)
                    .ok_or_else(|| CommandError("Invalid scroll amount".into()))?,
            };
            if !raw.is_finite() {
                return Err(CommandError("Invalid scroll amount".into()));
            }
            let steps = raw.round().clamp(-30.0, 30.0) as i32;
            Ok(Action::Scroll { steps })
        }
        "text" => match command.get("text") {
            Some(Value::String(text)) if !text.is_empty() => {
                if text.chars().count() > 2000 {
                    return Err(CommandError(
                        "Text is too long (max 2000 characters)".into(),
                    ));
                }
                Ok(Action::Text { text: text.clone() })
            }
            _ => Err(CommandError("Text must be a non-empty string".into())),
        },
        "key" => {
            let raw = key_string(command.get("key"));
            Ok(Action::Key {
                key: normalize_key(&raw)?,
            })
        }
        "hotkey" => {
            let raw_keys = match command.get("keys") {
                Some(Value::Array(items)) if (1..=4).contains(&items.len()) => items,
                _ => return Err(CommandError("Hotkey needs 1-4 keys".into())),
            };
            let mut keys = Vec::with_capacity(raw_keys.len());
            for item in raw_keys {
                let raw = match item {
                    Value::String(text) => text.clone(),
                    other => key_string(Some(other)),
                };
                keys.push(normalize_key(&raw)?);
            }
            if keys.len() < 2 || !keys.iter().any(|key| is_modifier(key)) {
                return Err(CommandError(
                    "Hotkey needs a modifier plus another key".into(),
                ));
            }
            Ok(Action::Hotkey { keys })
        }
        other => Err(CommandError(format!("Unknown command type: {other:?}"))),
    }
}

pub struct RemoteController {
    dry_run: bool,
    lock: Mutex<()>,
    actions: Mutex<Vec<Value>>,
}

impl RemoteController {
    pub fn new(dry_run: bool) -> Self {
        Self {
            dry_run,
            lock: Mutex::new(()),
            actions: Mutex::new(Vec::new()),
        }
    }

    /// Actions recorded while in dry-run mode (newest last, capped at 200).
    #[cfg(test)]
    pub fn actions(&self) -> Vec<Value> {
        self.actions.lock().unwrap().clone()
    }

    fn record(&self, action: Value) {
        let mut actions = self.actions.lock().unwrap();
        actions.push(action);
        if actions.len() > 200 {
            actions.drain(..100);
        }
    }

    /// Validates and executes one command from the phone.
    pub fn execute(&self, command: &Value) -> Result<Value, CommandError> {
        self.execute_on(command, None)
    }

    /// Validates and executes one command. `monitor` is the display whose
    /// stream the phone is watching, so normalised coordinates map onto that
    /// monitor's rectangle in the virtual desktop (`None` = primary).
    pub fn execute_on(&self, command: &Value, monitor: Option<usize>) -> Result<Value, CommandError> {
        self.execute_in_rect(command, monitor_rect(monitor))
    }

    fn execute_in_rect(&self, command: &Value, rect: MonitorRect) -> Result<Value, CommandError> {
        let action = parse_action(command)?;
        let _guard = self.lock.lock().unwrap();

        if self.dry_run {
            self.record(describe_action(&action, rect));
            return Ok(json!({"ok": true}));
        }

        match &action {
            Action::MouseMove { .. } => {
                let (x, y) = action.pixel(rect).unwrap();
                move_cursor(x, y);
            }
            Action::Click { button, clicks, .. } => {
                let (x, y) = action.pixel(rect).unwrap();
                click_at(x, y, button, *clicks);
            }
            Action::MouseDown { .. } => {
                let (x, y) = action.pixel(rect).unwrap();
                move_cursor(x, y);
                let flags = match MouseButton::Left {
                    MouseButton::Left => MOUSEEVENTF_LEFTDOWN,
                    _ => unreachable!(),
                };
                mouse_event(flags, 0);
            }
            Action::MouseUp => {
                mouse_event(MOUSEEVENTF_LEFTUP, 0);
            }
            Action::Scroll { steps } => {
                if *steps != 0 {
                    mouse_event(MOUSEEVENTF_WHEEL, (*steps as i32 * WHEEL_DELTA as i32) as u32);
                }
            }
            Action::Text { text } => {
                paste_text(text)?;
            }
            Action::Key { key } => {
                send_key(key, false);
                send_key(key, true);
            }
            Action::Hotkey { keys } => {
                send_hotkey(keys);
            }
        }
        Ok(json!({"ok": true}))
    }
}

fn describe_action(action: &Action, rect: MonitorRect) -> Value {
    match action {
        Action::MouseMove { .. } | Action::Click { .. } | Action::MouseDown { .. } => {
            let (x, y) = action.pixel(rect).unwrap();
            match action {
                Action::MouseMove { .. } => json!({"type": "mouse_move", "x": x, "y": y}),
                Action::Click { button, clicks, .. } => {
                    let name = match button {
                        MouseButton::Left => "left",
                        MouseButton::Right => "right",
                        MouseButton::Middle => "middle",
                    };
                    json!({"type": "click", "x": x, "y": y, "button": name, "clicks": clicks})
                }
                Action::MouseDown { .. } => json!({"type": "mouse_down", "x": x, "y": y}),
                _ => unreachable!(),
            }
        }
        Action::MouseUp => json!({"type": "mouse_up"}),
        Action::Scroll { steps } => json!({"type": "scroll", "amount": steps}),
        Action::Text { text } => json!({"type": "text", "length": text.chars().count()}),
        Action::Key { key } => json!({"type": "key", "key": key}),
        Action::Hotkey { keys } => json!({"type": "hotkey", "keys": keys}),
    }
}

// ------------------------------------------------------------------ Win32 IO

fn mouse_event(flags: MOUSE_EVENT_FLAGS, data: u32) {
    let input = INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx: 0,
                dy: 0,
                mouseData: data,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    unsafe {
        SendInput(&[input], size_of::<INPUT>() as i32);
    }
}

fn move_cursor(x: i32, y: i32) {
    unsafe {
        let _ = SetCursorPos(x, y);
    }
}

fn click_at(x: i32, y: i32, button: &MouseButton, clicks: u32) {
    let (down, up) = match button {
        MouseButton::Left => (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP),
        MouseButton::Right => (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP),
        MouseButton::Middle => (MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP),
    };
    move_cursor(x, y);
    for index in 0..clicks.max(1) {
        mouse_event(down, 0);
        mouse_event(up, 0);
        if index + 1 < clicks {
            std::thread::sleep(Duration::from_millis(80));
        }
    }
}

fn send_key(key: &str, key_up: bool) {
    let Some((vk, extended)) = key_info(key) else {
        return;
    };
    let mut flags = KEYBD_EVENT_FLAGS(0);
    if key_up {
        flags |= KEYEVENTF_KEYUP;
    }
    if extended {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    let input = INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(vk),
                wScan: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    unsafe {
        SendInput(&[input], size_of::<INPUT>() as i32);
    }
}

fn send_hotkey(keys: &[String]) {
    for key in keys {
        send_key(key, false);
    }
    for key in keys.iter().rev() {
        send_key(key, true);
    }
}

// ----------------------------------------------------------------- clipboard

unsafe fn open_clipboard_retry() -> bool {
    for _ in 0..8 {
        if OpenClipboard(None).is_ok() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    false
}

unsafe fn read_clipboard_text_raw() -> Result<Option<String>, ()> {
    if IsClipboardFormatAvailable(CF_UNICODETEXT).is_err() {
        return Ok(None);
    }
    if !open_clipboard_retry() {
        return Err(());
    }
    let result = match GetClipboardData(CF_UNICODETEXT) {
        Ok(handle) if !handle.0.is_null() => {
            let hglobal = HGLOBAL(handle.0);
            let ptr = GlobalLock(hglobal) as *const u16;
            if ptr.is_null() {
                Ok(None)
            } else {
                let max_units = GlobalSize(hglobal) / 2;
                let mut len = 0usize;
                while len < max_units && *ptr.add(len) != 0 {
                    len += 1;
                }
                let text = String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len));
                let _ = GlobalUnlock(hglobal);
                Ok(Some(text))
            }
        }
        _ => Ok(None),
    };
    let _ = CloseClipboard();
    result
}

unsafe fn read_clipboard_text() -> Option<String> {
    read_clipboard_text_raw().ok().flatten()
}

/// Reads clipboard text for the Clipboard Sync API.
///
/// `Ok(None)` means the clipboard holds no text; `Err(())` means it could not
/// be opened (another app is holding it).
pub fn read_clipboard() -> Result<Option<String>, ()> {
    unsafe { read_clipboard_text_raw() }
}

/// Replaces the clipboard text for the Clipboard Sync API.
pub fn write_clipboard(text: &str) -> bool {
    unsafe { write_clipboard_text(text) }
}

pub(crate) unsafe fn write_clipboard_text(text: &str) -> bool {
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let bytes = wide.len() * 2;
    if !open_clipboard_retry() {
        return false;
    }
    if EmptyClipboard().is_err() {
        let _ = CloseClipboard();
        return false;
    }
    let hglobal = match GlobalAlloc(GMEM_MOVEABLE, bytes) {
        Ok(handle) => handle,
        Err(_) => {
            let _ = CloseClipboard();
            return false;
        }
    };
    let ptr = GlobalLock(hglobal);
    if ptr.is_null() {
        let _ = GlobalFree(Some(hglobal));
        let _ = CloseClipboard();
        return false;
    }
    std::ptr::copy_nonoverlapping(wide.as_ptr() as *const u8, ptr as *mut u8, bytes);
    let _ = GlobalUnlock(hglobal);
    let ok = SetClipboardData(CF_UNICODETEXT, Some(HANDLE(hglobal.0))).is_ok();
    if !ok {
        let _ = GlobalFree(Some(hglobal));
    }
    let _ = CloseClipboard();
    ok
}

/// Types text by putting it on the clipboard, pressing Ctrl+V and restoring
/// the previous clipboard text afterwards. Works with Arabic and any layout.
fn paste_text(text: &str) -> Result<(), CommandError> {
    let previous = unsafe { read_clipboard_text() };
    if !unsafe { write_clipboard_text(text) } {
        return Err(CommandError("Clipboard is unavailable for text input".into()));
    }
    let combo = ["ctrl".to_string(), "v".to_string()];
    send_hotkey(&combo);
    std::thread::sleep(Duration::from_millis(200));
    if let Some(previous) = previous {
        unsafe {
            let _ = write_clipboard_text(&previous);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dry() -> RemoteController {
        RemoteController::new(true)
    }

    #[test]
    fn key_whitelist_and_aliases() {
        assert_eq!(normalize_key("ESCAPE").unwrap(), "esc");
        assert_eq!(normalize_key("Enter").unwrap(), "enter");
        assert_eq!(normalize_key("del").unwrap(), "delete");
        assert_eq!(normalize_key("winleft").unwrap(), "win");
        assert_eq!(normalize_key("shiftright").unwrap(), "shift");
        assert_eq!(normalize_key("F5").unwrap(), "f5");
        assert_eq!(normalize_key("a").unwrap(), "a");
        assert_eq!(normalize_key("5").unwrap(), "5");
        for bad in ["rm -rf /", "f13", "nope", "", "ctrl+alt"] {
            assert!(normalize_key(bad).is_err(), "should reject {bad:?}");
        }
        assert_eq!(key_info("esc"), Some((0x1B, false)));
        assert_eq!(key_info("delete"), Some((0x2E, true)));
        assert_eq!(key_info("f12"), Some((0x7B, false)));
    }

    #[test]
    fn unit_coordinates_map_to_pixels_and_clamp() {
        assert_eq!(pixel_from_unit(0.5, 0.5, 1920, 1080), (960, 540));
        assert_eq!(pixel_from_unit(2.0, -3.0, 1920, 1080), (1919, 0));
        assert_eq!(pixel_from_unit(0.25, 0.75, 1920, 1080), (480, 809));
        assert_eq!(pixel_from_unit(0.0, 0.0, 1920, 1080), (0, 0));
        assert_eq!(pixel_from_unit(1.0, 1.0, 1920, 1080), (1919, 1079));
    }

    #[test]
    fn rect_mapping_offsets_secondary_monitors() {
        // Primary monitor rect starting at the origin matches the old mapping.
        assert_eq!(pixel_in_rect(0.5, 0.5, (0, 0, 1920, 1080)), (960, 540));
        // A monitor to the left of the primary has a negative origin.
        assert_eq!(pixel_in_rect(0.0, 0.0, (-1920, 0, 1920, 1080)), (-1920, 0));
        assert_eq!(pixel_in_rect(0.5, 0.5, (-1920, 0, 1920, 1080)), (-960, 540));
        assert_eq!(pixel_in_rect(1.0, 1.0, (-1920, 0, 1920, 1080)), (-1, 1079));
        // A monitor below the primary.
        assert_eq!(pixel_in_rect(0.25, 0.5, (0, 1080, 2560, 1440)), (640, 1800));
        // Coordinates are still clamped to the selected monitor.
        assert_eq!(pixel_in_rect(2.0, -3.0, (-1280, 720, 1280, 720)), (-1, 720));
    }

    #[test]
    fn dry_run_records_pointer_coordinates_relative_to_the_streamed_monitor() {
        let controller = dry();
        controller
            .execute_in_rect(&json!({"type": "click", "x": 0.5, "y": 0.5}), (-1920, 0, 1920, 1080))
            .unwrap();
        controller
            .execute_in_rect(&json!({"type": "mouse_move", "x": 0.25, "y": 0.75}), (0, 1080, 2560, 1440))
            .unwrap();
        let actions = controller.actions();
        assert_eq!(actions[0]["x"], -960);
        assert_eq!(actions[0]["y"], 540);
        assert_eq!(actions[1]["x"], 640);
        assert_eq!(actions[1]["y"], 2159);

        // An explicit monitor index that does not exist falls back to the primary.
        let before = controller.actions().len();
        controller
            .execute_on(&json!({"type": "click", "x": 0.5, "y": 0.5}), Some(usize::MAX))
            .unwrap();
        let actions = controller.actions();
        assert_eq!(actions.len(), before + 1);
        let (screen_w, screen_h) = screen_size();
        let (expected_x, expected_y) = pixel_from_unit(0.5, 0.5, screen_w, screen_h);
        assert_eq!(actions[before]["x"], expected_x);
        assert_eq!(actions[before]["y"], expected_y);
    }

    #[test]
    fn dry_run_accepts_and_records_every_command() {
        let controller = dry();
        let commands = [
            json!({"type": "click", "x": 0.5, "y": 0.5}),
            json!({"type": "mouse_move", "x": 0.2, "y": 0.2}),
            json!({"type": "mouse_down", "x": 0.3, "y": 0.3}),
            json!({"type": "mouse_up"}),
            json!({"type": "scroll", "amount": -5}),
            json!({"type": "key", "key": "escape"}),
            json!({"type": "hotkey", "keys": ["altleft", "tab"]}),
            json!({"type": "text", "text": "مرحبا بالعالم"}),
        ];
        for command in &commands {
            assert_eq!(controller.execute(command).unwrap(), json!({"ok": true}));
        }
        let actions = controller.actions();
        assert_eq!(actions.len(), 8);
        assert_eq!(actions[4], json!({"type": "scroll", "amount": -5}));
        assert_eq!(actions[5], json!({"type": "key", "key": "esc"}));
        assert_eq!(actions[6], json!({"type": "hotkey", "keys": ["alt", "tab"]}));
        assert_eq!(actions[7], json!({"type": "text", "length": 13}));
    }

    #[test]
    fn invalid_commands_are_rejected() {
        let controller = dry();
        let bad = [
            json!(null),
            json!([]),
            json!({}),
            json!({"type": "nope"}),
            json!({"type": "click", "x": "abc", "y": 0}),
            json!({"type": "click", "x": 0.5, "y": 0.5, "button": "laser"}),
            json!({"type": "click", "x": 0.5, "y": 0.5, "clicks": "two"}),
            json!({"type": "scroll", "amount": "lots"}),
            json!({"type": "key", "key": "rm -rf /"}),
            json!({"type": "hotkey", "keys": ["tab"]}),
            json!({"type": "hotkey", "keys": ["ctrl"]}),
            json!({"type": "hotkey", "keys": ["ctrl", "tab", "esc", "alt", "shift"]}),
            json!({"type": "hotkey", "keys": ["ctrl", "nope"]}),
            json!({"type": "text", "text": ""}),
            json!({"type": "text", "text": "x".repeat(2001)}),
        ];
        for command in &bad {
            assert!(
                controller.execute(command).is_err(),
                "should reject {command}"
            );
        }
        assert!(controller.actions().is_empty());
    }

    #[test]
    fn clipboard_round_trip_restores_previous_text() {
        let previous = unsafe { read_clipboard_text() };
        let sample = "PC Remote clipboard check — مرحبا 123";
        assert!(unsafe { write_clipboard_text(sample) }, "write clipboard");
        assert_eq!(unsafe { read_clipboard_text() }.as_deref(), Some(sample));
        match previous {
            Some(text) if !text.is_empty() => {
                assert!(unsafe { write_clipboard_text(&text) }, "restore clipboard");
                assert_eq!(unsafe { read_clipboard_text() }.as_deref(), Some(text.as_str()));
            }
            _ => {
                // Nothing textual was there before; leave the clipboard empty.
                unsafe {
                    if open_clipboard_retry() {
                        let _ = EmptyClipboard();
                        let _ = CloseClipboard();
                    }
                }
            }
        }
    }

    #[test]
    fn values_are_clamped_like_the_python_agent() {
        let controller = dry();
        controller
            .execute(&json!({"type": "click", "x": 2, "y": -3, "button": "right", "clicks": 9}))
            .unwrap();
        controller
            .execute(&json!({"type": "click", "x": 0.25, "y": 0.75, "button": "middle"}))
            .unwrap();
        controller
            .execute(&json!({"type": "scroll", "amount": -100}))
            .unwrap();
        controller
            .execute(&json!({"type": "scroll", "amount": 3.6}))
            .unwrap();
        let actions = controller.actions();
        let first = &actions[0];
        assert_eq!(first["button"], "right");
        assert_eq!(first["clicks"], 2);
        assert_eq!(first["x"], 1919);
        assert_eq!(first["y"], 0);
        assert_eq!(actions[2]["amount"], -30);
        assert_eq!(actions[3]["amount"], 4);
    }
}
