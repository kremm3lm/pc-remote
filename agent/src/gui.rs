//! Native Win32 desktop window for the PC Remote Agent.
//!
//! Drawn with plain GDI (no extra UI framework, no WebView) so the agent stays
//! one small exe. It shows the pairing PIN, the addresses to type in the phone
//! app, whether a phone is currently streaming, and lets the user copy values
//! or set a new PIN. Closing the window stops the agent.

use std::ffi::c_void;
use std::mem::size_of;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW, CreatePen,
    CreateSolidBrush, DeleteDC, DeleteObject, DrawTextW, EndPaint, FillRect,
    InvalidateRect, LineTo, MoveToEx, RoundRect, SelectObject, SetBkMode, SetBkColor,
    SetTextColor, UpdateWindow, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET,
    DEFAULT_PITCH, DRAW_TEXT_FORMAT, DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX, DT_RIGHT,
    DT_RTLREADING, DT_SINGLELINE, DT_VCENTER, FF_DONTCARE, FW_BOLD, FW_NORMAL, FW_SEMIBOLD,
    HBRUSH, HDC, HFONT, HGDIOBJ, OUT_DEFAULT_PRECIS, PAINTSTRUCT, PS_SOLID, SRCCOPY, TRANSPARENT,
};
use windows::Win32::Globalization::GetUserDefaultUILanguage;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::SetScrollInfo;
use windows::Win32::UI::HiDpi::{
    AdjustWindowRectExForDpi, GetDpiForSystem, SetProcessDpiAwarenessContext,
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    EnableWindow, SetFocus, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClientRect,
    GetMessageW, GetSystemMetrics, GetWindowLongPtrW, GetWindowTextW, GetWindowRect,
    KillTimer, LoadCursorW, LoadIconW, LoadImageW, MessageBoxW, PostQuitMessage,
    RegisterClassExW, SendMessageW, SetCursor, SetForegroundWindow, SetTimer, SetWindowLongPtrW,
    ShowWindow, SystemParametersInfoW, TranslateMessage, CREATESTRUCTW, CS_HREDRAW, CS_VREDRAW,
    ES_AUTOHSCROLL, ES_CENTER, ES_NUMBER, GWLP_USERDATA, GWLP_WNDPROC, HICON, IDC_ARROW, IDC_HAND,
    IDI_APPLICATION, IMAGE_ICON, LR_SHARED, MB_ICONERROR, MB_OK, MINMAXINFO, MSG, SB_BOTTOM,
    SB_LINEDOWN, SB_LINEUP, SB_PAGEDOWN, SB_PAGEUP, SB_THUMBPOSITION, SB_THUMBTRACK, SB_TOP,
    SB_VERT, SCROLLINFO, SIF_PAGE, SIF_POS, SIF_RANGE, SIZE_MINIMIZED, SM_CXICON, SM_CXSMICON,
    SM_CYSMICON, SPI_GETWORKAREA, SW_SHOWNORMAL, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, WM_CHAR, WM_CLOSE, WM_CREATE,
    WM_CTLCOLOREDIT, WM_DESTROY, WM_ERASEBKGND, WM_GETMINMAXINFO, WM_KEYDOWN, WM_KILLFOCUS,
    WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCCREATE, WM_PAINT, WM_SETFOCUS, WM_SETFONT,
    WM_SETTEXT, WM_SIZE, WM_TIMER, WM_VSCROLL, WNDCLASSEXW, WINDOW_EX_STYLE, WINDOW_STYLE,
    WS_CAPTION, WS_CHILD, WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_POPUP, WS_SYSMENU, WS_TABSTOP,
    WS_THICKFRAME, WS_VISIBLE, WS_VSCROLL,
};

use qrcode::{Color as QrColor, QrCode};

use crate::chrome;
use crate::config::{new_pin, validate_pin};
use crate::input::write_clipboard_text;
use crate::online::{OnlineSnapshot, OnlineStatus};
use crate::screen::clamp_max_width;
use crate::server::{AppState, APP_VERSION};
use crate::startup;
use crate::themes::{self, Theme};
use crate::updater::{UpdateState, Updater};

const MAIN_CLASS: PCWSTR = w!("PcRemoteAgentGui");
const DIALOG_CLASS: PCWSTR = w!("PcRemoteAgentPinDialog");
const QR_DIALOG_CLASS: PCWSTR = w!("PcRemoteAgentQrDialog");

const TIMER_STATUS: usize = 1;
const TIMER_MS: u32 = 300;
const WM_MOUSELEAVE: u32 = 0x02A3;
const EM_SETSEL: u32 = 0x00B1;
const EM_SETLIMITTEXT: u32 = 0x00C5;
const ES_STYLE: u32 = (ES_NUMBER as u32) | (ES_CENTER as u32) | (ES_AUTOHSCROLL as u32);

// ------------------------------------------------------------ theme helpers

/// Blends two GDI colors: `t = 0` returns `a`, `t = 1` returns `b`.
fn mix_color(a: COLORREF, b: COLORREF, t: f32) -> COLORREF {
    let t = t.clamp(0.0, 1.0);
    let mix = |shift: u32| -> u32 {
        let ca = ((a.0 >> shift) & 0xFF) as f32;
        let cb = ((b.0 >> shift) & 0xFF) as f32;
        (ca + (cb - ca) * t).round().clamp(0.0, 255.0) as u32
    };
    COLORREF(mix(0) | (mix(8) << 8) | (mix(16) << 16))
}

#[cfg(test)]
fn stroke_px(theme: &Theme, k: f32) -> i32 {
    ((theme.stroke_w * k).round() as i32).max(1)
}

fn theme_label(theme: &Theme, lang: Lang) -> &'static str {
    match lang {
        Lang::Ar => theme.name_ar,
        Lang::En => theme.name,
    }
}

/// Switches the native title bar between dark and light to match the active
/// theme. Windows builds that do not know the attribute simply ignore it.
unsafe fn apply_title_bar_theme(hwnd: HWND, theme: &Theme) {
    use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWINDOWATTRIBUTE};
    let dark: i32 = if theme.light { 0 } else { 1 };
    let value = &dark as *const i32 as *const c_void;
    let size = size_of::<i32>() as u32;
    // 20 = DWMWA_USE_IMMERSIVE_DARK_MODE (Win10 20H1+), 19 = pre-20H1 builds.
    if DwmSetWindowAttribute(hwnd, DWMWINDOWATTRIBUTE(20), value, size).is_err() {
        let _ = DwmSetWindowAttribute(hwnd, DWMWINDOWATTRIBUTE(19), value, size);
    }
}

// ------------------------------------------------------------------ helpers

fn rect(l: i32, t: i32, r: i32, b: i32) -> RECT {
    RECT { left: l, top: t, right: r, bottom: b }
}

fn pt_in(rc: &RECT, x: i32, y: i32) -> bool {
    x >= rc.left && x < rc.right && y >= rc.top && y < rc.bottom
}

fn mouse_xy(lparam: LPARAM) -> (i32, i32) {
    let x = (lparam.0 & 0xFFFF) as i16 as i32;
    let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
    (x, y)
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Formats a 6-digit PIN as "482 913" for readability; other lengths stay as-is.
fn format_pin(pin: &str) -> String {
    if pin.len() == 6 && pin.bytes().all(|b| b.is_ascii_digit()) {
        format!("{} {}", &pin[..3], &pin[3..])
    } else {
        pin.to_string()
    }
}

/// Formats the 8-digit online pairing code as "1234 5678" for readability.
fn format_online_code(code: &str) -> String {
    if code.len() == 8 && code.bytes().all(|b| b.is_ascii_digit()) {
        format!("{} {}", &code[..4], &code[4..])
    } else {
        code.to_string()
    }
}

/// Percent-encodes a query-string value for the QR connect URI.
fn percent_encode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        let unreserved = byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~');
        if unreserved {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// Local-connect URI encoded in the QR code and scanned by the Android app.
/// The PIN is only included when the agent is currently showing it.
fn qr_payload(url: &str, pin: Option<&str>) -> String {
    let mut payload = format!("pcremote://connect?url={}", percent_encode(url));
    if let Some(pin) = pin.filter(|pin| !pin.is_empty()) {
        payload.push_str("&pin=");
        payload.push_str(&percent_encode(pin));
    }
    payload
}

/// Shows an error dialog (used when the GUI cannot start, e.g. port in use).
pub fn show_error(message: &str) {
    unsafe {
        let text = wide(message);
        let title = wide("PC Remote Agent");
        MessageBoxW(
            None,
            PCWSTR(text.as_ptr()),
            PCWSTR(title.as_ptr()),
            MB_OK | MB_ICONERROR,
        );
    }
}

// ------------------------------------------------------------------- fonts

struct Fonts {
    title: HFONT,
    heading: HFONT,
    body: HFONT,
    small: HFONT,
    pin: HFONT,
    mono: HFONT,
    btn: HFONT,
    status: HFONT,
    input: HFONT,
    online: HFONT,
}

impl Fonts {
    unsafe fn new(dpi: u32, theme_id: &str) -> Self {
        let k = dpi as f32 / 96.0;
        let mk = |px: f32, weight: u32, face: PCWSTR| -> HFONT {
            let h = -((px * k).round().max(1.0) as i32);
            let pitch = (DEFAULT_PITCH.0 as u32) | (FF_DONTCARE.0 as u32);
            CreateFontW(
                h,
                0,
                0,
                0,
                weight as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                CLEARTYPE_QUALITY,
                pitch,
                face,
            )
        };
        // Each theme gets its own typographic voice: terminal monospace for
        // Matrix/DOS/Pixel, DIN-like tech sans for the HUD themes, and period
        // UI faces for Windows 95.
        let (ui, display, mono): (PCWSTR, PCWSTR, PCWSTR) = match theme_id {
            "matrix" | "dos" | "pixel" => (w!("Consolas"), w!("Consolas"), w!("Consolas")),
            "tactical" | "cockpit" | "cyber" => {
                (w!("Bahnschrift"), w!("Bahnschrift"), w!("Consolas"))
            }
            "win95" => (w!("Tahoma"), w!("Tahoma"), w!("Consolas")),
            "synthwave" => (w!("Segoe UI"), w!("Bahnschrift"), w!("Consolas")),
            _ => (w!("Segoe UI"), w!("Segoe UI"), w!("Consolas")),
        };
        // Monospace runs wider than Segoe UI at the same pixel size, so the
        // terminal themes use slightly smaller sizes to keep every card label
        // inside the same layout boxes without clipping.
        let terminal = matches!(theme_id, "matrix" | "dos" | "pixel");
        let (title_px, heading_px, body_px, small_px, pin_px, btn_px, status_px, online_px) =
            if terminal {
                (25.0, 13.5, 13.0, 11.2, 44.0, 12.5, 14.0, 28.0)
            } else {
                (26.0, 15.0, 14.0, 12.5, 46.0, 13.5, 15.0, 30.0)
            };
        Self {
            title: mk(title_px, FW_BOLD.0, display),
            heading: mk(heading_px, FW_SEMIBOLD.0, ui),
            body: mk(body_px, FW_NORMAL.0, ui),
            small: mk(small_px, FW_NORMAL.0, ui),
            pin: mk(pin_px, FW_BOLD.0, display),
            mono: mk(15.0, FW_NORMAL.0, mono),
            btn: mk(btn_px, FW_SEMIBOLD.0, ui),
            status: mk(status_px, FW_SEMIBOLD.0, display),
            input: mk(21.0, FW_SEMIBOLD.0, display),
            online: mk(online_px, FW_BOLD.0, display),
        }
    }
}

impl Drop for Fonts {
    fn drop(&mut self) {
        unsafe {
            for font in [
                self.title, self.heading, self.body, self.small, self.pin, self.mono, self.btn,
                self.status, self.input, self.online,
            ] {
                let _ = DeleteObject(HGDIOBJ(font.0));
            }
        }
    }
}

// ------------------------------------------------------------------ drawing

unsafe fn fill_round(
    hdc: HDC,
    rc: &RECT,
    radius: i32,
    fill: COLORREF,
    border: COLORREF,
    pen_w: i32,
) {
    let brush = CreateSolidBrush(fill);
    let pen = CreatePen(PS_SOLID, pen_w.max(1), border);
    let old_brush = SelectObject(hdc, HGDIOBJ(brush.0));
    let old_pen = SelectObject(hdc, HGDIOBJ(pen.0));
    let _ = RoundRect(hdc, rc.left, rc.top, rc.right, rc.bottom, radius * 2, radius * 2);
    SelectObject(hdc, old_brush);
    SelectObject(hdc, old_pen);
    let _ = DeleteObject(HGDIOBJ(brush.0));
    let _ = DeleteObject(HGDIOBJ(pen.0));
}

unsafe fn fill_rect_color(hdc: HDC, rc: &RECT, color: COLORREF) {
    let brush = CreateSolidBrush(color);
    FillRect(hdc, rc, brush);
    let _ = DeleteObject(HGDIOBJ(brush.0));
}

/// Soft vertical gradient made of narrow solid strips (no GDI+ needed).
unsafe fn draw_vertical_gradient(hdc: HDC, rc: &RECT, top: COLORREF, bottom: COLORREF, band: i32) {
    let band = band.max(2);
    let height = (rc.bottom - rc.top).max(1);
    let mut y = rc.top;
    while y < rc.bottom {
        let y2 = (y + band).min(rc.bottom);
        let t = (y - rc.top) as f32 / height as f32;
        let strip = rect(rc.left, y, rc.right, y2);
        fill_rect_color(hdc, &strip, mix_color(top, bottom, t));
        y = y2;
    }
}

unsafe fn draw_grid(hdc: HDC, rc: &RECT, step: i32, color: COLORREF, width: i32) {
    let step = step.max(4);
    let pen = CreatePen(PS_SOLID, width.max(1), color);
    let old = SelectObject(hdc, HGDIOBJ(pen.0));
    let mut x = rc.left + step;
    while x < rc.right {
        let _ = MoveToEx(hdc, x, rc.top, None);
        let _ = LineTo(hdc, x, rc.bottom);
        x += step;
    }
    let mut y = rc.top + step;
    while y < rc.bottom {
        let _ = MoveToEx(hdc, rc.left, y, None);
        let _ = LineTo(hdc, rc.right, y);
        y += step;
    }
    SelectObject(hdc, old);
    let _ = DeleteObject(HGDIOBJ(pen.0));
}

unsafe fn draw_scanlines(hdc: HDC, rc: &RECT, step: i32, color: COLORREF) {
    let step = step.max(2);
    let pen = CreatePen(PS_SOLID, 1, color);
    let old = SelectObject(hdc, HGDIOBJ(pen.0));
    let mut y = rc.top;
    while y < rc.bottom {
        let _ = MoveToEx(hdc, rc.left, y, None);
        let _ = LineTo(hdc, rc.right, y);
        y += step;
    }
    SelectObject(hdc, old);
    let _ = DeleteObject(HGDIOBJ(pen.0));
}

unsafe fn draw_dots(hdc: HDC, rc: &RECT, step: i32, size: i32, color: COLORREF) {
    let step = step.max(6);
    let size = size.max(1);
    let mut y = rc.top + step / 2;
    while y < rc.bottom {
        let mut x = rc.left + step / 2;
        while x < rc.right {
            let dot = rect(x, y, x + size, y + size);
            fill_rect_color(hdc, &dot, color);
            x += step;
        }
        y += step;
    }
}

unsafe fn draw_carbon(hdc: HDC, rc: &RECT, step: i32, color: COLORREF) {
    let step = step.max(6);
    let w = rc.right - rc.left;
    let h = rc.bottom - rc.top;
    let pen = CreatePen(PS_SOLID, 1, color);
    let old = SelectObject(hdc, HGDIOBJ(pen.0));
    // Down-right diagonals.
    let mut x = rc.left - h;
    while x < rc.right {
        let _ = MoveToEx(hdc, x, rc.top, None);
        let _ = LineTo(hdc, x + h, rc.bottom);
        x += step;
    }
    // Down-left diagonals.
    let mut x = rc.left;
    while x < rc.right + h {
        let _ = MoveToEx(hdc, x, rc.top, None);
        let _ = LineTo(hdc, x - h, rc.bottom);
        x += step;
    }
    let _ = w;
    SelectObject(hdc, old);
    let _ = DeleteObject(HGDIOBJ(pen.0));
}

unsafe fn draw_synth_grid(hdc: HDC, rc: &RECT, theme: &Theme) {
    let w = (rc.right - rc.left).max(1);
    let h = (rc.bottom - rc.top).max(1);
    let horizon = rc.top + (h * 52) / 100;
    let ground = (rc.bottom - horizon).max(1);
    let cx = rc.left + w / 2;
    let pink = mix_color(theme.bg, theme.swatch[2], 0.55);
    let cyan = mix_color(theme.bg, theme.swatch[3], 0.35);
    // Horizon glow line.
    let pen = CreatePen(PS_SOLID, 1, pink);
    let old = SelectObject(hdc, HGDIOBJ(pen.0));
    let _ = MoveToEx(hdc, rc.left, horizon, None);
    let _ = LineTo(hdc, rc.right, horizon);
    // Horizontal perspective lines, spacing grows toward the viewer.
    for i in 1..=8 {
        let t = i as f32 / 8.0;
        let y = horizon + (ground as f32 * t * t).round() as i32;
        let _ = MoveToEx(hdc, rc.left, y, None);
        let _ = LineTo(hdc, rc.right, y);
    }
    SelectObject(hdc, old);
    let _ = DeleteObject(HGDIOBJ(pen.0));
    // Radiating vertical lines.
    let pen = CreatePen(PS_SOLID, 1, cyan);
    let old = SelectObject(hdc, HGDIOBJ(pen.0));
    for i in 0..=10 {
        let bx = rc.left - w / 2 + (w * 2 * i) / 10;
        let _ = MoveToEx(hdc, cx, horizon, None);
        let _ = LineTo(hdc, bx, rc.bottom);
    }
    SelectObject(hdc, old);
    let _ = DeleteObject(HGDIOBJ(pen.0));
}

unsafe fn draw_circuit(hdc: HDC, rc: &RECT, theme: &Theme, k: f32) {
    const TRACES: [[(i32, i32); 4]; 4] = [
        [(12, 18), (46, 18), (46, 58), (78, 58)],
        [(100, 20), (100, 52), (132, 52), (132, 86)],
        [(18, 104), (50, 104), (50, 136), (82, 136)],
        [(104, 126), (140, 126), (140, 148), (152, 148)],
    ];
    let tile = ((160.0 * k).round() as i32).max(40);
    let s = |v: i32| -> i32 { ((v as f32) * k).round() as i32 };
    let trace = mix_color(theme.bg, theme.text, 0.09);
    let node = mix_color(theme.bg, theme.accent, 0.20);
    let pen = CreatePen(PS_SOLID, 1, trace);
    let old = SelectObject(hdc, HGDIOBJ(pen.0));
    let mut ty = rc.top - tile;
    while ty < rc.bottom + tile {
        let mut tx = rc.left - tile;
        while tx < rc.right + tile {
            for path in TRACES {
                let p = |i: usize| -> (i32, i32) {
                    (tx + s(path[i].0), ty + s(path[i].1))
                };
                for i in 0..3 {
                    let (x1, y1) = p(i);
                    let (x2, y2) = p(i + 1);
                    let _ = MoveToEx(hdc, x1, y1, None);
                    let _ = LineTo(hdc, x2, y2);
                }
                for i in [0usize, 3] {
                    let (x, y) = p(i);
                    let dot = rect(x - 1, y - 1, x + 2, y + 2);
                    fill_rect_color(hdc, &dot, node);
                }
            }
            tx += tile;
        }
        ty += tile;
    }
    SelectObject(hdc, old);
    let _ = DeleteObject(HGDIOBJ(pen.0));
}

unsafe fn draw_backdrop(hdc: HDC, rc: &RECT, theme: &Theme, k: f32) {
    let p = |v: f32| -> i32 { (v * k).round().max(1.0) as i32 };
    match theme.id {
        "obsidian" => {
            let top = mix_color(theme.bg, theme.accent, 0.07);
            draw_vertical_gradient(hdc, rc, top, theme.bg, p(4.0));
        }
        "glass" => {
            let top = mix_color(theme.bg, theme.accent, 0.16);
            let bottom = mix_color(theme.bg, theme.accent_hover, 0.05);
            draw_vertical_gradient(hdc, rc, top, bottom, p(4.0));
        }
        "matrix" => {
            draw_grid(hdc, rc, p(32.0), mix_color(theme.bg, theme.accent, 0.10), 1);
        }
        "tactical" => {
            draw_grid(hdc, rc, p(36.0), mix_color(theme.bg, theme.accent, 0.10), 1);
        }
        "dos" => {
            draw_scanlines(hdc, rc, p(3.0), mix_color(theme.bg, theme.text, 0.07));
        }
        "pixel" => {
            draw_dots(hdc, rc, p(22.0), p(2.0), mix_color(theme.bg, theme.faint, 0.35));
        }
        "win95" => {
            // Classic solid desktop grey.
        }
        "cockpit" => {
            draw_carbon(hdc, rc, p(14.0), mix_color(theme.bg, theme.muted, 0.10));
        }
        "synthwave" => {
            let top = mix_color(theme.bg, theme.swatch[2], 0.10);
            draw_vertical_gradient(hdc, rc, top, theme.bg, p(4.0));
            draw_synth_grid(hdc, rc, theme);
        }
        "cyber" => {
            draw_grid(hdc, rc, p(40.0), mix_color(theme.bg, theme.text, 0.05), 1);
            draw_circuit(hdc, rc, theme, k);
        }
        _ => {}
    }
}

unsafe fn draw_text(
    hdc: HDC,
    text: &str,
    rc: &RECT,
    font: HFONT,
    color: COLORREF,
    fmt: windows::Win32::Graphics::Gdi::DRAW_TEXT_FORMAT,
) {
    let old = SelectObject(hdc, HGDIOBJ(font.0));
    SetBkMode(hdc, TRANSPARENT);
    SetTextColor(hdc, color);
    let mut buffer: Vec<u16> = text.encode_utf16().collect();
    let mut r = *rc;
    let _ = DrawTextW(hdc, &mut buffer, &mut r, fmt | DT_NOPREFIX | DT_SINGLELINE | DT_VCENTER);
    SelectObject(hdc, old);
}

fn set_window_text(hwnd: HWND, text: &str) {
    let mut buf = wide(text);
    unsafe {
        SendMessageW(
            hwnd,
            WM_SETTEXT,
            None,
            Some(LPARAM(buf.as_mut_ptr() as isize)),
        );
    }
}

fn get_window_text(hwnd: HWND) -> String {
    let mut buf = [0u16; 64];
    let len = unsafe { GetWindowTextW(hwnd, &mut buf) };
    if len <= 0 {
        String::new()
    } else {
        String::from_utf16_lossy(&buf[..len as usize])
    }
}

// ---------------------------------------------------------------- language

/// Languages the agent window can be shown in. Arabic and English are both
/// built in; unless the user picks one, the Windows display language decides.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    Ar,
    En,
}

impl Lang {
    /// Arabic for Arabic Windows UI languages (primary language id 0x01),
    /// English for everything else.
    pub fn from_langid(langid: u16) -> Self {
        if langid & 0x03ff == 0x01 {
            Lang::Ar
        } else {
            Lang::En
        }
    }

    /// The language Windows itself is displayed in.
    pub fn system() -> Self {
        Self::from_langid(unsafe { GetUserDefaultUILanguage() })
    }

    /// Saved choice ("ar" / "en"); anything else follows the Windows language.
    pub fn from_setting(saved: Option<&str>, system: Lang) -> Self {
        saved.and_then(parse_lang).unwrap_or(system)
    }

    pub fn id(self) -> &'static str {
        match self {
            Lang::Ar => "ar",
            Lang::En => "en",
        }
    }

    /// The language the header button switches to.
    pub fn toggled(self) -> Self {
        match self {
            Lang::Ar => Lang::En,
            Lang::En => Lang::Ar,
        }
    }

    pub fn is_rtl(self) -> bool {
        self == Lang::Ar
    }

    fn tr(self) -> &'static Tr {
        match self {
            Lang::Ar => &TR_AR,
            Lang::En => &TR_EN,
        }
    }
}

fn parse_lang(value: &str) -> Option<Lang> {
    match value.trim().to_ascii_lowercase().as_str() {
        "ar" | "arabic" => Some(Lang::Ar),
        "en" | "english" => Some(Lang::En),
        _ => None,
    }
}

/// Every label drawn in the agent window, in one language.
struct Tr {
    title: &'static str,
    /// Name of the *other* language, shown on the switch button.
    switch_label: &'static str,
    pin_label: &'static str,
    copy: &'static str,
    copied: &'static str,
    change_pin: &'static str,
    pin_hint_copy: &'static str,
    pin_hint_hidden: &'static str,
    addr_title: &'static str,
    no_lan: &'static str,
    theme_title: &'static str,
    settings_title: &'static str,
    settings_note: &'static str,
    saved: &'static str,
    save_failed: &'static str,
    quality: &'static str,
    resolution: &'static str,
    fps: &'static str,
    status_none: &'static str,
    status_one: &'static str,
    note_normal: &'static str,
    note_dry_run: &'static str,
    // close confirmation
    close_title: &'static str,
    close_text: &'static str,
    // online (Telegram bot)
    online_title: &'static str,
    online_connecting: &'static str,
    online_linked_prefix: &'static str,
    online_hint_code: &'static str,
    online_hint_linked: &'static str,
    online_hint_connecting: &'static str,
    online_blocked: &'static str,
    online_hint_blocked: &'static str,
    // network mode & privacy card
    network_title: &'static str,
    network_value_local: &'static str,
    network_value_online: &'static str,
    network_value_online_offline: &'static str,
    network_hint_local: &'static str,
    network_hint_online_linked: &'static str,
    network_hint_online_waiting: &'static str,
    network_hint_online_connecting: &'static str,
    network_block_btn: &'static str,
    network_allow_btn: &'static str,
    // header status pill
    pill_local: &'static str,
    pill_online: &'static str,
    pill_allowed: &'static str,
    // start with Windows card
    startup_title: &'static str,
    startup_hint_on: &'static str,
    startup_hint_off: &'static str,
    startup_turn_on: &'static str,
    startup_turn_off: &'static str,
    // in-app update card
    update_title: &'static str,
    update_idle: &'static str,
    update_btn: &'static str,
    update_busy: &'static str,
    update_checking: &'static str,
    update_blocked: &'static str,
    // PIN dialog
    dlg_caption: &'static str,
    dlg_title: &'static str,
    dlg_desc: &'static str,
    dlg_random: &'static str,
    dlg_save: &'static str,
    dlg_cancel: &'static str,
    dlg_new_code: &'static str,
    dlg_invalid: &'static str,
    // QR connect dialog
    qr: &'static str,
    qr_caption: &'static str,
    qr_title: &'static str,
    qr_desc: &'static str,
    qr_hint: &'static str,
    qr_hint_hidden: &'static str,
    qr_close: &'static str,
}

const TR_AR: Tr = Tr {
    title: "ريموت الكمبيوتر",
    switch_label: "English",
    pin_label: "كود الربط (PIN) — اكتبه في تطبيق الموبايل",
    copy: "نسخ",
    copied: "تم النسخ",
    change_pin: "تغيير PIN",
    pin_hint_copy: "اضغط نسخ لنقله بسهولة",
    pin_hint_hidden: "PIN مخفي — اضغط «تغيير PIN» لعرض كود جديد",
    addr_title: "العنوان في تطبيق الموبايل",
    no_lan: "مفيش عنوان شبكة محلي — اتأكد إن الكمبيوتر متصل بالواي فاي",
    theme_title: "ثيم النافذة",
    settings_title: "جودة البث",
    settings_note: "بتتطبق فورًا وبتتحفظ تلقائيًا",
    saved: "✓ تم الحفظ",
    save_failed: "تعذّر حفظ الإعدادات — تحقق من صلاحيات الملف",
    quality: "الجودة",
    resolution: "الدقة",
    fps: "الإطارات/ث",
    status_none: "لا يوجد موبايل متصل دلوقتي",
    status_one: "موبايل متصل الآن — البث شغال",
    note_normal: "سيب النافذة مفتوحة طول ما إنت بتستخدم الموبايل — اقفلها لإيقاف الوكيل",
    note_dry_run: "وضع التجربة (dry-run) شغال — التحكم وإغلاق البرامج والطاقة مش بيتنفذوا",
    close_title: "إيقاف الوكيل",
    close_text: "هل تقفل النافذة وتوقف الوكيل؟\nهيتوقف التحكم بالموبايل لحد ما تشغله تاني.",
    online_title: "الوضع أونلاين (بوت تيليجرام)",
    online_connecting: "جاري الاتصال…",
    online_linked_prefix: "مربوط:",
    online_hint_code: "ابعت الكود ده للبوت على تيليجرام لربط الكمبيوتر",
    online_hint_linked: "الكمبيوتر مربوط — افتح البوت من قسم Online في التطبيق",
    online_hint_connecting: "بيتصل بسيرفر البوت… محتاج إنترنت؛ وضع الشبكة المحلية شغال زي ما هو",
    online_blocked: "مقفول — محلي فقط",
    online_hint_blocked: "الإنترنت محظور — اسمح بالإنترنت من بطاقة وضع الشبكة عشان تستخدم البوت",
    network_title: "وضع الشبكة والخصوصية",
    network_value_local: "محلي فقط — الإنترنت محظور",
    network_value_online: "الإنترنت مسموح — أونلاين شغال",
    network_value_online_offline: "الإنترنت مسموح — السيرفر مش متصل",
    network_hint_local: "مفيش بيانات بتطلع برا شبكتك: تيليجرام والتحديثات مقفولة، والشبكة المحلية شغالة",
    network_hint_online_linked: "متصل بسيرفر تيليجرام برا شبكتك",
    network_hint_online_waiting: "السيرفر متصل — ابعت كود الربط للبوت",
    network_hint_online_connecting: "بيحاول يتصل بسيرفر البوت؛ الشبكة المحلية شغالة زي ما هي",
    network_block_btn: "حظر الإنترنت (محلي فقط)",
    network_allow_btn: "السماح بالإنترنت",
    pill_local: "محلي فقط",
    pill_online: "أونلاين",
    pill_allowed: "الإنترنت مسموح",
    startup_title: "التشغيل مع الويندوز",
    startup_hint_on: "هيفتح تلقائيًا أول ما تسجل دخول الويندوز",
    startup_hint_off: "مش بيفتح لوحده — اضغط «تشغيل» عشان يفتح مع الويندوز",
    startup_turn_on: "تشغيل",
    startup_turn_off: "إيقاف",
    update_title: "تحديث البرنامج",
    update_idle: "حدّث من غير ما تنزّل البرنامج من الأول — الإعدادات والـ PIN بيفضلوا زي ما هم",
    update_btn: "تحديث",
    update_busy: "جاري التحديث…",
    update_checking: "جاري فحص وجود تحديث…",
    update_blocked: "التحديثات مقفولة — وضع محلي فقط بيمنع الإنترنت",
    dlg_caption: "تغيير كود الربط (PIN)",
    dlg_title: "كود ربط جديد",
    dlg_desc: "اكتب PIN من 4 لـ 12 رقم (أرقام فقط)",
    dlg_random: "رقم عشوائي",
    dlg_save: "حفظ وتغيير",
    dlg_cancel: "إلغاء",
    dlg_new_code: "كود عشوائي جديد — اضغط «حفظ وتغيير» لتأكيده",
    dlg_invalid: "PIN لازم يكون من 4 لـ 12 رقم (أرقام فقط)",
    qr: "QR",
    qr_caption: "الاتصال عبر كود QR",
    qr_title: "امسح الكود للاتصال",
    qr_desc: "افتح التطبيق واضغط «مسح كود QR»",
    qr_hint: "بيملا العنوان والـ PIN تلقائيًا",
    qr_hint_hidden: "PIN مخفي — اضغط «تغيير PIN» عشان يتحط في الكود",
    qr_close: "إغلاق",
};

const TR_EN: Tr = Tr {
    title: "PC Remote",
    switch_label: "العربية",
    pin_label: "Pairing PIN — type it in the phone app",
    copy: "Copy",
    copied: "Copied",
    change_pin: "Change PIN",
    pin_hint_copy: "Press Copy to move it easily",
    pin_hint_hidden: "PIN hidden — press Change PIN for a new code",
    addr_title: "Address for the phone app",
    no_lan: "No local network address — make sure the PC is connected to Wi-Fi",
    theme_title: "Window theme",
    settings_title: "Stream quality",
    settings_note: "Applies instantly and saves automatically",
    saved: "✓ Saved",
    save_failed: "Could not save — check the file permissions",
    quality: "Quality",
    resolution: "Resolution",
    fps: "FPS",
    status_none: "No phone connected right now",
    status_one: "Phone connected — streaming",
    note_normal: "Keep this window open while you use the phone — close it to stop the agent",
    note_dry_run: "Dry-run mode — control, process kill and power actions are not executed",
    close_title: "Stop the agent",
    close_text: "Close the window and stop the agent?\nPhone control will stop until you start it again.",
    online_title: "Online mode (Telegram bot)",
    online_connecting: "Connecting…",
    online_linked_prefix: "Linked:",
    online_hint_code: "Send this code to the Telegram bot to link this PC",
    online_hint_linked: "This PC is linked — open the bot from the app's Online section",
    online_hint_connecting: "Connecting to the bot service… needs internet; LAN mode above still works",
    online_blocked: "Blocked — Local only",
    online_hint_blocked: "Internet is blocked — allow it in the network card above to use the bot",
    network_title: "Network mode & privacy",
    network_value_local: "Local only — internet blocked",
    network_value_online: "Internet allowed — Online active",
    network_value_online_offline: "Internet allowed — relay not connected",
    network_hint_local: "No data leaves your network: Telegram relay and updates are off",
    network_hint_online_linked: "Connected to the Telegram relay outside your network",
    network_hint_online_waiting: "Relay connected — send the pairing code to the bot to link",
    network_hint_online_connecting: "Trying to reach the Telegram relay; LAN still works on your network",
    network_block_btn: "Block internet (Local only)",
    network_allow_btn: "Allow internet",
    pill_local: "Local only",
    pill_online: "Online",
    pill_allowed: "Internet allowed",
    startup_title: "Start with Windows",
    startup_hint_on: "Opens automatically when you sign in to Windows",
    startup_hint_off: "Does not open on its own — press Turn on to start it with Windows",
    startup_turn_on: "Turn on",
    startup_turn_off: "Turn off",
    update_title: "Software update",
    update_idle: "Update in place — your PIN and settings are kept",
    update_btn: "Update",
    update_busy: "Updating…",
    update_checking: "Checking for updates…",
    update_blocked: "Updates are off — Local-only mode blocks the internet",
    dlg_caption: "Change pairing PIN",
    dlg_title: "New pairing PIN",
    dlg_desc: "Enter a 4-12 digit PIN (numbers only)",
    dlg_random: "Random",
    dlg_save: "Save & change",
    dlg_cancel: "Cancel",
    dlg_new_code: "New random code — press \"Save & change\" to confirm it",
    dlg_invalid: "PIN must be 4 to 12 digits (numbers only)",
    qr: "QR",
    qr_caption: "Connect by QR code",
    qr_title: "Scan to connect",
    qr_desc: "Open the phone app and tap \"Scan QR code\"",
    qr_hint: "Fills the address and PIN automatically",
    qr_hint_hidden: "PIN hidden — press Change PIN to include it in the code",
    qr_close: "Close",
};

/// Connected-phone status line for the given number of streaming clients.
fn status_text(lang: Lang, clients: usize) -> String {
    let tr = lang.tr();
    match clients {
        0 => tr.status_none.to_string(),
        1 => tr.status_one.to_string(),
        n => match lang {
            Lang::Ar => format!("{n} أجهزة متصلة الآن — البث شغال"),
            Lang::En => format!("{n} devices connected — streaming"),
        },
    }
}

/// Localized status line and colour for the in-app update card.
fn update_text(lang: Lang, state: &UpdateState, theme: &Theme) -> (String, COLORREF) {
    let tr = lang.tr();
    match state {
        UpdateState::Idle => (tr.update_idle.to_string(), theme.muted),
        UpdateState::Checking => (tr.update_checking.to_string(), theme.accent),
        UpdateState::UpToDate { version } => (
            match lang {
                Lang::Ar => format!("أنت على أحدث إصدار (v{version})"),
                Lang::En => format!("You are on the latest version (v{version})"),
            },
            theme.green,
        ),
        UpdateState::Downloading { version, percent } => (
            match lang {
                Lang::Ar => format!("جاري تنزيل الإصدار {version}… {percent}%"),
                Lang::En => format!("Downloading v{version}… {percent}%"),
            },
            theme.accent,
        ),
        UpdateState::Installing { version } => (
            match lang {
                Lang::Ar => format!("جاري تثبيت الإصدار {version}…"),
                Lang::En => format!("Installing v{version}…"),
            },
            theme.accent,
        ),
        UpdateState::Restarting { version } => (
            match lang {
                Lang::Ar => format!("تم التحديث إلى {version} — جاري إعادة التشغيل…"),
                Lang::En => format!("Updated to v{version} — restarting…"),
            },
            theme.green,
        ),
        UpdateState::Failed { message } => (
            match lang {
                Lang::Ar => format!("فشل التحديث: {message}"),
                Lang::En => format!("Update failed: {message}"),
            },
            theme.red,
        ),
    }
}

fn pin_save_error(lang: Lang, err: &str) -> String {
    match lang {
        Lang::Ar => format!("تعذّر حفظ الإعدادات: {err}"),
        Lang::En => format!("Could not save settings: {err}"),
    }
}

fn startup_error(lang: Lang, err: &str) -> String {
    match lang {
        Lang::Ar => format!("تعذّر تغيير التشغيل مع الويندوز: {err}"),
        Lang::En => format!("Could not change Start with Windows: {err}"),
    }
}

/// Startup error shown when the agent cannot listen on its address/port.
pub fn bind_error(lang: Lang, host: &str, port: u16, err: impl std::fmt::Display) -> String {
    match lang {
        Lang::Ar => format!(
            "تعذّر تشغيل الوكيل على {host}:{port}:\n{err}\n\nممكن يكون البرنامج شغال بالفعل على نفس البورت."
        ),
        Lang::En => format!(
            "Could not start the agent on {host}:{port}:\n{err}\n\nThe program may already be running on the same port."
        ),
    }
}

/// Startup error shown when the listener cannot be prepared.
pub fn listener_error(lang: Lang, err: impl std::fmt::Display) -> String {
    match lang {
        Lang::Ar => format!("تعذّر تجهيز الاتصال: {err}"),
        Lang::En => format!("Could not prepare the listener: {err}"),
    }
}

/// Text alignment toward the reading start (right in Arabic, left in English).
fn align_start(lang: Lang) -> DRAW_TEXT_FORMAT {
    if lang.is_rtl() {
        DT_RIGHT | DT_RTLREADING
    } else {
        DT_LEFT
    }
}

/// Text alignment toward the reading end (left in Arabic, right in English).
fn align_end(lang: Lang) -> DRAW_TEXT_FORMAT {
    if lang.is_rtl() {
        DT_LEFT | DT_RTLREADING
    } else {
        DT_RIGHT
    }
}

/// Centred text; Arabic runs get bidi reading order, English runs do not.
fn align_center(lang: Lang) -> DRAW_TEXT_FORMAT {
    if lang.is_rtl() {
        DT_CENTER | DT_RTLREADING
    } else {
        DT_CENTER
    }
}

// ------------------------------------------------------------------- layout

#[derive(Clone)]
pub enum AddrEntry {
    Url { url: String, lan: bool },
    NoLan,
}

/// The three stream settings that can be changed live from the window.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum StreamSetting {
    Quality,
    Resolution,
    Fps,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum StepDir {
    Down,
    Up,
}

/// A standard resolution offered by the "Resolution" stepper. The stream keeps
/// the monitor's aspect ratio; `width` is the max-width cap saved to config and
/// `height` is the nominal 16:9 height shown in the window.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct ResolutionPreset {
    width: i32,
    height: i32,
    label: &'static str,
}

const RESOLUTION_PRESETS: [ResolutionPreset; 9] = [
    ResolutionPreset { width: 256, height: 144, label: "144p" },
    ResolutionPreset { width: 426, height: 240, label: "240p" },
    ResolutionPreset { width: 640, height: 360, label: "360p" },
    ResolutionPreset { width: 854, height: 480, label: "480p (SD)" },
    ResolutionPreset { width: 1280, height: 720, label: "720p (HD)" },
    ResolutionPreset { width: 1920, height: 1080, label: "1080p (Full HD/FHD)" },
    ResolutionPreset { width: 2560, height: 1440, label: "1440p (2K/QHD)" },
    ResolutionPreset { width: 3840, height: 2160, label: "2160p (4K/UHD)" },
    ResolutionPreset { width: 7680, height: 4320, label: "4320p (8K/UHD)" },
];

fn resolution_for_width(width: i32) -> Option<ResolutionPreset> {
    RESOLUTION_PRESETS.iter().copied().find(|preset| preset.width == width)
}

/// Label above the resolution value, e.g. `Resolution · 720p (HD)`.
fn resolution_label(tr: &Tr, width: i32) -> String {
    match resolution_for_width(width) {
        Some(preset) => format!("{} · {}", tr.resolution, preset.label),
        None => tr.resolution.to_string(),
    }
}

/// Pixel dimensions shown in the resolution value box. Non-preset widths from
/// older configs or `--max-width` are still displayed honestly in pixels.
fn resolution_value(width: i32) -> String {
    match resolution_for_width(width) {
        Some(preset) => format!("{}×{}", preset.width, preset.height),
        None => format!("{width} px"),
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum HitAction {
    CopyPin,
    ChangePin,
    CopyUrl(usize),
    ShowQr(usize),
    Step(StreamSetting, StepDir),
    /// Switches the window between Arabic and English.
    Language,
    /// Turns "Start with Windows" on or off.
    Startup,
    /// Turns Local-only (block internet) mode on or off.
    LocalOnly,
    /// Applies the theme at this index in `themes::THEMES`.
    Theme(usize),
    /// Checks for, downloads and installs a newer agent build.
    Update,
}

/// Mirrors a rectangle horizontally inside a client area `w` pixels wide,
/// turning the right-to-left layout into the left-to-right one.
fn mirror_rect(rc: RECT, w: i32) -> RECT {
    rect(w - rc.right, rc.top, w - rc.left, rc.bottom)
}

fn step_quality(current: i32, dir: StepDir) -> i32 {
    match dir {
        StepDir::Down => (current - 5).max(25),
        StepDir::Up => (current + 5).min(90),
    }
}

fn step_width(current: i32, dir: StepDir) -> i32 {
    let cur = clamp_max_width(current);
    match dir {
        StepDir::Down => RESOLUTION_PRESETS
            .iter()
            .rev()
            .find(|preset| preset.width < cur)
            .map(|preset| preset.width)
            .unwrap_or(RESOLUTION_PRESETS[0].width),
        StepDir::Up => RESOLUTION_PRESETS
            .iter()
            .find(|preset| preset.width > cur)
            .map(|preset| preset.width)
            .unwrap_or(RESOLUTION_PRESETS[RESOLUTION_PRESETS.len() - 1].width),
    }
}

fn step_fps(current: f64, dir: StepDir) -> f64 {
    let cur = if current.is_finite() {
        current.clamp(1.0, 20.0)
    } else {
        10.0
    };
    match dir {
        StepDir::Down => (cur.ceil() - 1.0).max(1.0),
        StepDir::Up => (cur.floor() + 1.0).min(20.0),
    }
}

fn format_fps(fps: f64) -> String {
    if (fps - fps.round()).abs() < 0.05 {
        format!("{}", fps.round() as i64)
    } else {
        format!("{fps:.1}")
    }
}

#[derive(Clone, Copy)]
struct Hit {
    rect: RECT,
    action: HitAction,
}

#[derive(Clone, Copy)]
struct RowLayout {
    row: RECT,
    copy: Option<RECT>,
    qr: Option<RECT>,
}

#[derive(Clone, Copy)]
struct SettingColumn {
    label: RECT,
    minus: RECT,
    value: RECT,
    plus: RECT,
}

impl Default for SettingColumn {
    fn default() -> Self {
        let zero = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        Self { label: zero, minus: zero, value: zero, plus: zero }
    }
}

#[derive(Default)]
struct Layout {
    status_pill: RECT,
    lang_btn: RECT,
    title: RECT,
    subtitle: RECT,
    theme_card: RECT,
    theme_title: RECT,
    theme_name: RECT,
    theme_swatches: Vec<RECT>,
    pin_card: RECT,
    pin_label: RECT,
    pin_value: RECT,
    pin_hint: RECT,
    btn_copy_pin: RECT,
    btn_change_pin: RECT,
    addr_card: RECT,
    addr_title: RECT,
    rows: Vec<RowLayout>,
    settings_card: RECT,
    settings_title: RECT,
    settings_note: RECT,
    /// Right to left: quality, resolution, FPS.
    settings: [SettingColumn; 3],
    startup_card: RECT,
    startup_title: RECT,
    startup_hint: RECT,
    startup_btn: RECT,
    status_card: RECT,
    status_text: RECT,
    status_dot: (i32, i32, i32),
    status_note: RECT,
    network_card: RECT,
    network_title: RECT,
    network_value: RECT,
    network_hint: RECT,
    network_btn: RECT,
    network_dot: (i32, i32, i32),
    online_card: RECT,
    online_title: RECT,
    online_value: RECT,
    online_hint: RECT,
    online_dot: (i32, i32, i32),
    update_card: RECT,
    update_title: RECT,
    update_value: RECT,
    update_btn: RECT,
    radius_lg: i32,
    radius_md: i32,
    radius_sm: i32,
    radius_chip: i32,
    radius_value: i32,
    client_w: i32,
    client_h: i32,
    pad: i32,
}

impl Layout {
    /// Shifts every rectangle and dot of the layout by `(dx, dy)`. Used to
    /// centre the content column in a wide window and to apply scrolling.
    fn translate(&mut self, dx: i32, dy: i32) {
        if dx == 0 && dy == 0 {
            return;
        }
        let shift = |rc: &mut RECT| {
            rc.left += dx;
            rc.right += dx;
            rc.top += dy;
            rc.bottom += dy;
        };
        shift(&mut self.status_pill);
        shift(&mut self.lang_btn);
        shift(&mut self.title);
        shift(&mut self.subtitle);
        shift(&mut self.theme_card);
        shift(&mut self.theme_title);
        shift(&mut self.theme_name);
        for swatch in &mut self.theme_swatches {
            shift(swatch);
        }
        shift(&mut self.pin_card);
        shift(&mut self.pin_label);
        shift(&mut self.pin_value);
        shift(&mut self.pin_hint);
        shift(&mut self.btn_copy_pin);
        shift(&mut self.btn_change_pin);
        shift(&mut self.addr_card);
        shift(&mut self.addr_title);
        for row in &mut self.rows {
            shift(&mut row.row);
            if let Some(copy) = &mut row.copy {
                shift(copy);
            }
            if let Some(qr) = &mut row.qr {
                shift(qr);
            }
        }
        shift(&mut self.settings_card);
        shift(&mut self.settings_title);
        shift(&mut self.settings_note);
        for column in &mut self.settings {
            shift(&mut column.label);
            shift(&mut column.minus);
            shift(&mut column.value);
            shift(&mut column.plus);
        }
        shift(&mut self.startup_card);
        shift(&mut self.startup_title);
        shift(&mut self.startup_hint);
        shift(&mut self.startup_btn);
        shift(&mut self.status_card);
        shift(&mut self.status_text);
        shift(&mut self.status_note);
        self.status_dot.0 += dx;
        self.status_dot.1 += dy;
        shift(&mut self.network_card);
        shift(&mut self.network_title);
        shift(&mut self.network_value);
        shift(&mut self.network_hint);
        shift(&mut self.network_btn);
        self.network_dot.0 += dx;
        self.network_dot.1 += dy;
        shift(&mut self.online_card);
        shift(&mut self.online_title);
        shift(&mut self.online_value);
        shift(&mut self.online_hint);
        self.online_dot.0 += dx;
        self.online_dot.1 += dy;
        shift(&mut self.update_card);
        shift(&mut self.update_title);
        shift(&mut self.update_value);
        shift(&mut self.update_btn);
    }
}

impl Layout {
    /// Builds the right-to-left (Arabic) layout at the default width, then
    /// mirrors it for English.
    fn compute(k: f32, entries: &[AddrEntry], lang: Lang, theme: &Theme) -> Self {
        let w = ((580.0 * k).round()) as i32;
        Self::compute_in(k, entries, lang, theme, w, 0)
    }

    /// Builds the layout for an actual client width. The content column
    /// stretches from 480 to 840 logical pixels and is centred when the
    /// window is wider; `scroll_y` shifts the content up for vertical
    /// scrolling. `client_h` is always the full virtual content height.
    fn compute_in(
        k: f32,
        entries: &[AddrEntry],
        lang: Lang,
        theme: &Theme,
        window_w: i32,
        scroll_y: i32,
    ) -> Self {
        let p = |v: i32| -> i32 { ((v as f32) * k).round() as i32 };
        let min_w = p(480);
        let max_w = p(840).max(min_w);
        let content_w = window_w.clamp(min_w, max_w);
        let offset_x = ((window_w - content_w) / 2).max(0);
        let w = content_w;
        let right = w - p(24);
        let left = p(24);

        let mut l = Layout::default();
        l.radius_lg = p(theme.radius_card);
        l.radius_md = p(theme.radius_soft);
        l.radius_sm = p(theme.radius_button);
        l.radius_chip = p(theme.radius_chip);
        l.radius_value = p(theme.radius_value);
        l.pad = p(24);
        l.client_w = w;
        l.title = rect(left, p(18), right, p(54));
        l.subtitle = rect(left, p(52), right, p(72));
        l.status_pill = rect(left, p(24), left + p(172), p(58));
        l.lang_btn = rect(l.status_pill.right + p(8), p(24), l.status_pill.right + p(8) + p(92), p(58));

        // ---- theme picker card: title/current name plus ten swatch buttons
        let theme_top = p(88);
        l.theme_card = rect(left, theme_top, right, theme_top + p(80));
        l.theme_title = rect(right - p(18) - p(120), theme_top + p(10), right - p(18), theme_top + p(32));
        l.theme_name = rect(left + p(18), theme_top + p(10), right - p(18) - p(120) - p(8), theme_top + p(32));
        let sw = p(28);
        let sw_gap = p(8);
        let sw_top = theme_top + p(40);
        let mut sw_right = right - p(18);
        for _ in 0..themes::THEMES.len() {
            l.theme_swatches.push(rect(sw_right - sw, sw_top, sw_right, sw_top + sw));
            sw_right -= sw + sw_gap;
        }

        let pin_top = l.theme_card.bottom + p(14);
        l.pin_card = rect(left, pin_top, right, pin_top + p(172));
        l.pin_label = rect(left + p(18), pin_top + p(12), right - p(18), pin_top + p(34));
        l.pin_value = rect(left + p(18), pin_top + p(32), right - p(18), pin_top + p(98));
        let bar_top = pin_top + p(122);
        let bar_bottom = bar_top + p(34);
        l.btn_copy_pin = rect(left + p(18), bar_top, left + p(18) + p(88), bar_bottom);
        l.btn_change_pin = rect(l.btn_copy_pin.right + p(10), bar_top, l.btn_copy_pin.right + p(10) + p(120), bar_bottom);
        l.pin_hint = rect(l.btn_change_pin.right + p(12), bar_top, right - p(18), bar_bottom);

        let addr_top = l.pin_card.bottom + p(14);
        let n = entries.len() as i32;
        let row_h = p(38);
        let row_step = p(44);
        let addr_h = p(48) + n * row_step - p(6) + p(14);
        l.addr_card = rect(left, addr_top, right, addr_top + addr_h);
        l.addr_title = rect(left + p(18), addr_top + p(12), right - p(18), addr_top + p(34));
        for i in 0..entries.len() {
            let y = addr_top + p(48) + i as i32 * row_step;
            let row = rect(left + p(12), y, right - p(12), y + row_h);
            let (copy, qr) = match &entries[i] {
                AddrEntry::Url { lan, .. } => {
                    let copy = rect(row.left + p(14), y + p(4), row.left + p(14) + p(86), y + p(4) + p(30));
                    let qr = if *lan {
                        Some(rect(copy.right + p(6), y + p(4), copy.right + p(6) + p(52), y + p(4) + p(30)))
                    } else {
                        None
                    };
                    (Some(copy), qr)
                }
                AddrEntry::NoLan => (None, None),
            };
            l.rows.push(RowLayout { row, copy, qr });
        }

        let set_top = l.addr_card.bottom + p(14);
        l.settings_card = rect(left, set_top, right, set_top + p(106));
        l.settings_title = rect(right - p(18) - p(150), set_top + p(10), right - p(18), set_top + p(32));
        l.settings_note = rect(
            left + p(18),
            set_top + p(10),
            right - p(18) - p(150) - p(8),
            set_top + p(32),
        );
        let inner_l = left + p(18);
        let inner_r = right - p(18);
        let gap = p(10);
        // The resolution column gets about half the width so both its label
        // ("Resolution · 1080p (Full HD/FHD)") and pixel dimensions
        // ("1920×1080") fit even at the 480px minimum; quality and FPS share
        // the rest.
        let avail = (inner_r - inner_l - 2 * gap).max(0);
        let side_w = (avail * 24) / 100;
        let res_w = avail - 2 * side_w;
        let widths = [side_w, res_w, side_w];
        let label_top = set_top + p(36);
        let label_bottom = label_top + p(16);
        let ctrl_top = set_top + p(56);
        let ctrl_bottom = ctrl_top + p(34);
        let btn_w = p(30);
        let btn_gap = p(2);
        let mut col_right = inner_r;
        for (i, column) in l.settings.iter_mut().enumerate() {
            let col_w = widths[i];
            let col_left = col_right - col_w;
            let minus = rect(col_left, ctrl_top, col_left + btn_w, ctrl_bottom);
            let plus = rect(col_right - btn_w, ctrl_top, col_right, ctrl_bottom);
            let value = rect(minus.right + btn_gap, ctrl_top, plus.left - btn_gap, ctrl_bottom);
            *column = SettingColumn {
                label: rect(col_left, label_top, col_right, label_bottom),
                minus,
                value,
                plus,
            };
            col_right = col_left - gap;
        }

        let startup_top = l.settings_card.bottom + p(14);
        l.startup_card = rect(left, startup_top, right, startup_top + p(84));
        l.startup_btn = rect(
            left + p(18),
            startup_top + p(12),
            left + p(18) + p(116),
            startup_top + p(46),
        );
        l.startup_title = rect(
            l.startup_btn.right + p(12),
            startup_top + p(12),
            right - p(18),
            startup_top + p(46),
        );
        l.startup_hint = rect(
            left + p(18),
            startup_top + p(52),
            right - p(18),
            startup_top + p(74),
        );

        let status_top = l.startup_card.bottom + p(14);
        l.status_card = rect(left, status_top, right, status_top + p(80));
        l.status_text = rect(left + p(18), status_top + p(12), right - p(40), status_top + p(38));
        l.status_dot = (right - p(26), status_top + p(25), p(5));
        l.status_note = rect(left + p(18), status_top + p(42), right - p(18), status_top + p(64));

        let network_top = l.status_card.bottom + p(14);
        l.network_card = rect(left, network_top, right, network_top + p(136));
        l.network_title = rect(left + p(18), network_top + p(12), right - p(40), network_top + p(32));
        l.network_value = rect(left + p(18), network_top + p(34), right - p(18), network_top + p(58));
        l.network_hint = rect(left + p(18), network_top + p(60), right - p(18), network_top + p(82));
        l.network_btn = rect(
            left + p(18),
            network_top + p(88),
            left + p(18) + p(240),
            network_top + p(122),
        );
        l.network_dot = (right - p(26), network_top + p(22), p(5));

        let online_top = l.network_card.bottom + p(14);
        l.online_card = rect(left, online_top, right, online_top + p(112));
        l.online_title = rect(left + p(18), online_top + p(12), right - p(40), online_top + p(32));
        l.online_value = rect(left + p(18), online_top + p(32), right - p(18), online_top + p(80));
        l.online_hint = rect(left + p(18), online_top + p(82), right - p(18), online_top + p(104));
        l.online_dot = (right - p(26), online_top + p(22), p(5));

        let update_top = l.online_card.bottom + p(14);
        l.update_card = rect(left, update_top, right, update_top + p(92));
        l.update_title = rect(left + p(18), update_top + p(10), right - p(18), update_top + p(30));
        l.update_btn = rect(left + p(18), update_top + p(42), left + p(18) + p(110), update_top + p(76));
        l.update_value = rect(
            l.update_btn.right + p(12),
            update_top + p(40),
            right - p(18),
            update_top + p(78),
        );
        l.client_h = l.update_card.bottom + p(24);

        if !lang.is_rtl() {
            let w = l.client_w;
            l.status_pill = mirror_rect(l.status_pill, w);
            l.lang_btn = mirror_rect(l.lang_btn, w);
            l.title = mirror_rect(l.title, w);
            l.subtitle = mirror_rect(l.subtitle, w);
            l.theme_card = mirror_rect(l.theme_card, w);
            l.theme_title = mirror_rect(l.theme_title, w);
            l.theme_name = mirror_rect(l.theme_name, w);
            for swatch in &mut l.theme_swatches {
                *swatch = mirror_rect(*swatch, w);
            }
            l.pin_card = mirror_rect(l.pin_card, w);
            l.pin_label = mirror_rect(l.pin_label, w);
            l.pin_value = mirror_rect(l.pin_value, w);
            l.pin_hint = mirror_rect(l.pin_hint, w);
            l.btn_copy_pin = mirror_rect(l.btn_copy_pin, w);
            l.btn_change_pin = mirror_rect(l.btn_change_pin, w);
            l.addr_card = mirror_rect(l.addr_card, w);
            l.addr_title = mirror_rect(l.addr_title, w);
            for row in &mut l.rows {
                row.row = mirror_rect(row.row, w);
                row.copy = row.copy.map(|rc| mirror_rect(rc, w));
                row.qr = row.qr.map(|rc| mirror_rect(rc, w));
            }
            l.settings_card = mirror_rect(l.settings_card, w);
            l.settings_title = mirror_rect(l.settings_title, w);
            l.settings_note = mirror_rect(l.settings_note, w);
            for column in &mut l.settings {
                column.label = mirror_rect(column.label, w);
                column.minus = mirror_rect(column.minus, w);
                column.value = mirror_rect(column.value, w);
                column.plus = mirror_rect(column.plus, w);
            }
            l.startup_card = mirror_rect(l.startup_card, w);
            l.startup_title = mirror_rect(l.startup_title, w);
            l.startup_hint = mirror_rect(l.startup_hint, w);
            l.startup_btn = mirror_rect(l.startup_btn, w);
            l.status_card = mirror_rect(l.status_card, w);
            l.status_text = mirror_rect(l.status_text, w);
            l.status_note = mirror_rect(l.status_note, w);
            let (dx, dy, dr) = l.status_dot;
            l.status_dot = (w - dx, dy, dr);
            l.network_card = mirror_rect(l.network_card, w);
            l.network_title = mirror_rect(l.network_title, w);
            l.network_value = mirror_rect(l.network_value, w);
            l.network_hint = mirror_rect(l.network_hint, w);
            l.network_btn = mirror_rect(l.network_btn, w);
            let (dx, dy, dr) = l.network_dot;
            l.network_dot = (w - dx, dy, dr);
            l.online_card = mirror_rect(l.online_card, w);
            l.online_title = mirror_rect(l.online_title, w);
            l.online_value = mirror_rect(l.online_value, w);
            l.online_hint = mirror_rect(l.online_hint, w);
            let (dx, dy, dr) = l.online_dot;
            l.online_dot = (w - dx, dy, dr);
            l.update_card = mirror_rect(l.update_card, w);
            l.update_title = mirror_rect(l.update_title, w);
            l.update_value = mirror_rect(l.update_value, w);
            l.update_btn = mirror_rect(l.update_btn, w);
        }
        l.translate(offset_x, -scroll_y);
        l
    }
}

/// Clickable regions of the current layout.
fn build_hits(layout: &Layout, entries: &[AddrEntry]) -> Vec<Hit> {
    let mut hits = vec![
        Hit { rect: layout.btn_copy_pin, action: HitAction::CopyPin },
        Hit { rect: layout.btn_change_pin, action: HitAction::ChangePin },
        Hit { rect: layout.lang_btn, action: HitAction::Language },
        Hit { rect: layout.startup_btn, action: HitAction::Startup },
        Hit { rect: layout.network_btn, action: HitAction::LocalOnly },
        Hit { rect: layout.update_btn, action: HitAction::Update },
    ];
    for (i, swatch) in layout.theme_swatches.iter().enumerate() {
        hits.push(Hit { rect: *swatch, action: HitAction::Theme(i) });
    }
    for (i, row) in layout.rows.iter().enumerate() {
        if let Some(copy) = row.copy {
            if matches!(entries.get(i), Some(AddrEntry::Url { .. })) {
                hits.push(Hit { rect: copy, action: HitAction::CopyUrl(i) });
            }
        }
        if let Some(qr) = row.qr {
            if matches!(entries.get(i), Some(AddrEntry::Url { lan: true, .. })) {
                hits.push(Hit { rect: qr, action: HitAction::ShowQr(i) });
            }
        }
    }
    for (setting, column) in [
        (StreamSetting::Quality, layout.settings[0]),
        (StreamSetting::Resolution, layout.settings[1]),
        (StreamSetting::Fps, layout.settings[2]),
    ] {
        hits.push(Hit { rect: column.minus, action: HitAction::Step(setting, StepDir::Down) });
        hits.push(Hit { rect: column.plus, action: HitAction::Step(setting, StepDir::Up) });
    }
    hits
}

// ------------------------------------------------------------------- state

/// Everything the main window needs from `main`.
pub struct GuiOptions {
    pub state: Arc<AppState>,
    pub pin: Option<String>,
    pub dry_run: bool,
    /// Addresses to show in the "phone app" card, top to bottom.
    pub entries: Vec<AddrEntry>,
    /// Shared online (Telegram bot) status shown in the bottom card.
    pub online: Arc<OnlineStatus>,
    /// In-app updater shared with `main` so it can launch the new build after
    /// the window and HTTP server have stopped.
    pub updater: Arc<Updater>,
}

/// How the window's message loop ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuiExit {
    /// The user closed the window normally.
    Closed,
    /// A new executable was installed; `main` restarts the agent.
    RestartForUpdate,
}

/// Keeps the HTTP server alive until the window is closed.
pub type Shutdown = tokio::sync::oneshot::Sender<()>;

struct GuiState {
    hwnd: HWND,
    hinst: HINSTANCE,
    state: Arc<AppState>,
    pin: Option<String>,
    dry_run: bool,
    entries: Vec<AddrEntry>,
    k: f32,
    dpi: u32,
    lang: Lang,
    theme: &'static Theme,
    fonts: Fonts,
    layout: Layout,
    hits: Vec<Hit>,
    client_w: i32,
    client_h: i32,
    scroll: i32,
    layout_busy: bool,
    hover: Option<HitAction>,
    tracking: bool,
    copied: Option<(HitAction, Instant)>,
    clients: usize,
    dialog: Option<HWND>,
    fps: f64,
    max_width: i32,
    quality: i32,
    online: Arc<OnlineStatus>,
    online_snapshot: OnlineSnapshot,
    updater: Arc<Updater>,
    update_state: UpdateState,
    /// Transient feedback next to the "stream quality" title: (text, until, colour).
    settings_feedback: Option<(String, Instant, COLORREF)>,
    /// Whether "Start with Windows" is currently registered for this user.
    autostart: bool,
    /// Transient feedback in the startup card: (text, until, colour).
    startup_feedback: Option<(String, Instant, COLORREF)>,
    /// Transient feedback in the network mode card: (text, until, colour).
    network_feedback: Option<(String, Instant, COLORREF)>,
    shutdown: Option<Shutdown>,
}

impl GuiState {
    #[allow(clippy::too_many_arguments)]
    fn new(
        state: Arc<AppState>,
        pin: Option<String>,
        dry_run: bool,
        entries: Vec<AddrEntry>,
        online: Arc<OnlineStatus>,
        updater: Arc<Updater>,
        shutdown: Shutdown,
        k: f32,
        dpi: u32,
        hinst: HINSTANCE,
        lang: Lang,
        theme: &'static Theme,
    ) -> Self {
        let layout = Layout::compute(k, &entries, lang, theme);
        let fonts = unsafe { Fonts::new(dpi, theme.id) };
        let hits = build_hits(&layout, &entries);
        let (max_width, quality) = state.capturer.settings();
        let update_state = updater.state();
        let fps = {
            let config = state.config.blocking_read();
            if config.fps.is_finite() {
                config.fps.clamp(1.0, 20.0)
            } else {
                10.0
            }
        };
        if let Some(exe) = crate::updater::current_exe_path() {
            startup::heal_autostart(&exe);
        }
        let autostart = startup::is_autostart_enabled();
        Self {
            hwnd: HWND(std::ptr::null_mut()),
            hinst,
            state,
            pin,
            dry_run,
            entries,
            k,
            dpi,
            lang,
            theme,
            fonts,
            client_w: layout.client_w,
            client_h: layout.client_h,
            scroll: 0,
            layout_busy: false,
            layout,
            hits,
            hover: None,
            tracking: false,
            copied: None,
            clients: 0,
            dialog: None,
            fps,
            max_width,
            quality,
            online_snapshot: online.snapshot(),
            online,
            updater,
            update_state,
            settings_feedback: None,
            autostart,
            startup_feedback: None,
            network_feedback: None,
            shutdown: Some(shutdown),
        }
    }

    fn px(&self, v: i32) -> i32 {
        ((v as f32) * self.k).round() as i32
    }

    fn invalidate(&self) {
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }

    /// Rebuilds the layout for the current client size and scroll offset, and
    /// updates the window scroll bar. Safe to call while resizing.
    fn relayout(&mut self) {
        if self.layout_busy {
            return;
        }
        self.layout_busy = true;
        // Showing or hiding the vertical scroll bar changes the client width,
        // so allow a couple of passes until the client rectangle is stable.
        for _ in 0..3 {
            let mut rc = rect(0, 0, 0, 0);
            unsafe {
                let _ = GetClientRect(self.hwnd, &mut rc);
            }
            let cw = rc.right.max(1);
            let ch = rc.bottom.max(1);
            self.client_w = cw;
            self.client_h = ch;

            let probe =
                Layout::compute_in(self.k, &self.entries, self.lang, self.theme, cw, 0);
            let virtual_h = probe.client_h;
            let max_scroll = (virtual_h - ch).max(0);
            self.scroll = self.scroll.clamp(0, max_scroll);
            self.layout = if self.scroll == 0 {
                probe
            } else {
                Layout::compute_in(
                    self.k,
                    &self.entries,
                    self.lang,
                    self.theme,
                    cw,
                    self.scroll,
                )
            };
            self.hits = build_hits(&self.layout, &self.entries);

            let si = SCROLLINFO {
                cbSize: size_of::<SCROLLINFO>() as u32,
                fMask: SIF_RANGE | SIF_PAGE | SIF_POS,
                nMin: 0,
                nMax: (virtual_h - 1).max(0),
                nPage: ch as u32,
                nPos: self.scroll,
                nTrackPos: self.scroll,
            };
            unsafe {
                let _ = SetScrollInfo(self.hwnd, SB_VERT, &si, true);
            }

            let mut after = rect(0, 0, 0, 0);
            unsafe {
                let _ = GetClientRect(self.hwnd, &mut after);
            }
            if after.right.max(1) == cw && after.bottom.max(1) == ch {
                break;
            }
        }
        self.layout_busy = false;
        self.hover = None;
        self.invalidate();
    }

    /// Scrolls the content so its top is at `target` (clamped to the content).
    fn scroll_to(&mut self, target: i32) {
        let max_scroll = (self.layout.client_h - self.client_h).max(0);
        let target = target.clamp(0, max_scroll);
        if target != self.scroll {
            self.scroll = target;
            self.relayout();
        }
    }

    fn on_wheel(&mut self, wp: WPARAM) {
        let delta = ((wp.0 >> 16) & 0xFFFF) as i16 as i32;
        if delta == 0 {
            return;
        }
        let step = self.px(72);
        let amount = -(delta * step) / 120;
        let target = self.scroll + amount;
        self.scroll_to(target);
    }

    fn is_copied(&self, action: HitAction) -> bool {
        matches!(self.copied, Some((a, t)) if a == action && Instant::now() < t)
    }

    unsafe fn draw_button(
        &self,
        hdc: HDC,
        rc: &RECT,
        label: &str,
        primary: bool,
        hovered: bool,
    ) {
        let th = self.theme;
        let text = if primary { th.accent_text } else { th.text };
        chrome::button(
            hdc,
            rc,
            self.layout.radius_sm,
            th,
            self.k,
            primary,
            hovered,
        );
        draw_text(hdc, label, rc, self.fonts.btn, text, align_center(self.lang));
    }

    /// Switches the window between Arabic and English, rebuilds the layout
    /// in the new reading direction and remembers the choice in the config.
    fn toggle_language(&mut self) {
        let next = self.lang.toggled();
        {
            let mut config = self.state.config.blocking_write();
            let mut updated = config.clone();
            updated.lang = Some(next.id().to_string());
            if self.state.store.save(&updated).is_ok() {
                *config = updated;
            }
        }
        self.lang = next;
        self.hover = None;
        self.settings_feedback = None;
        self.relayout();
    }

    /// Applies a theme from the picker, remembers it in the config and
    /// rebuilds the layout because corner radii and border widths change too.
    fn select_theme(&mut self, index: usize) {
        let Some(next) = themes::THEMES.get(index) else {
            return;
        };
        if next.id == self.theme.id {
            return;
        }
        {
            let mut config = self.state.config.blocking_write();
            let mut updated = config.clone();
            updated.theme = Some(next.id.to_string());
            match self.state.store.save(&updated) {
                Ok(()) => *config = updated,
                Err(_) => return,
            }
        }
        self.theme = next;
        self.fonts = unsafe { Fonts::new(self.dpi, next.id) };
        self.hover = None;
        unsafe {
            apply_title_bar_theme(self.hwnd, next);
        }
        self.relayout();
    }

    // ------------------------------------------------------------- painting

    fn paint(&self) {
        unsafe {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(self.hwnd, &mut ps);
            let mut rc = rect(0, 0, 0, 0);
            let _ = GetClientRect(self.hwnd, &mut rc);
            let mem = CreateCompatibleDC(Some(hdc));
            let bmp = CreateCompatibleBitmap(hdc, rc.right.max(1), rc.bottom.max(1));
            let old = SelectObject(mem, HGDIOBJ(bmp.0));
            let th = self.theme;
            let bg = CreateSolidBrush(th.bg);
            FillRect(mem, &rc, bg);
            let _ = DeleteObject(HGDIOBJ(bg.0));
            draw_backdrop(mem, &rc, th, self.k);

            let l = &self.layout;
            let lang = self.lang;
            let tr = lang.tr();
            let start = align_start(lang);
            let end = align_end(lang);
            let center = align_center(lang);

            // ---- header
            draw_text(mem, tr.title, &l.title, self.fonts.title, th.text, start);
            draw_text(
                mem,
                &format!("PC Remote Agent {APP_VERSION}"),
                &l.subtitle,
                self.fonts.small,
                th.muted,
                start,
            );
            let local_only = self.online_snapshot.local_only;
            let online = !local_only && self.online_snapshot.connected;
            let (pill_bg, pill_border, pill_dot, pill_text_color, pill_label) = if local_only {
                (th.ok_bg, th.ok_border, th.green, th.ok_text, tr.pill_local)
            } else if online {
                (th.warn_bg, th.warn_border, th.amber, th.warn_text, tr.pill_online)
            } else {
                (th.warn_bg, th.warn_border, th.amber, th.warn_text, tr.pill_allowed)
            };
            let pill = l.status_pill;
            let pill_text_color = chrome::pill(
                mem,
                &pill,
                l.radius_chip,
                th,
                self.k,
                pill_bg,
                pill_border,
                pill_text_color,
            );
            let cy = (pill.top + pill.bottom) / 2;
            let dot_x = if lang.is_rtl() { pill.left + self.px(20) } else { pill.right - self.px(20) };
            chrome::dot(mem, dot_x, cy, self.px(4), pill_dot, th, self.k);
            let pill_text = if lang.is_rtl() {
                rect(pill.left + self.px(34), pill.top, pill.right - self.px(12), pill.bottom)
            } else {
                rect(pill.left + self.px(12), pill.top, pill.right - self.px(34), pill.bottom)
            };
            // The pill text sits next to the dot: left in Arabic, right in English.
            draw_text(mem, pill_label, &pill_text, self.fonts.btn, pill_text_color, end);
            self.draw_button(
                mem,
                &l.lang_btn,
                tr.switch_label,
                false,
                self.hover == Some(HitAction::Language),
            );

            // ---- theme picker card
            chrome::card(mem, &l.theme_card, l.radius_lg, th, self.k);
            draw_text(
                mem,
                tr.theme_title,
                &l.theme_title,
                self.fonts.heading,
                th.muted,
                start,
            );
            draw_text(
                mem,
                theme_label(th, lang),
                &l.theme_name,
                self.fonts.small,
                th.accent,
                end | DT_END_ELLIPSIS,
            );
            let sw_gap = self.px(2);
            for (i, sw_rc) in l.theme_swatches.iter().enumerate() {
                let Some(sw_theme) = themes::THEMES.get(i) else { continue };
                let selected = sw_theme.id == th.id;
                let hovered = self.hover == Some(HitAction::Theme(i));
                chrome::swatch(mem, sw_rc, sw_theme, selected, hovered, self.k);
                let pad = self.px(5);
                let dot = ((sw_rc.right - sw_rc.left) - pad * 2 - sw_gap) / 2;
                if dot > 0 {
                    for (j, color) in sw_theme.swatch.iter().enumerate() {
                        let col = (j % 2) as i32;
                        let row = (j / 2) as i32;
                        let x = sw_rc.left + pad + col * (dot + sw_gap);
                        let y = sw_rc.top + pad + row * (dot + sw_gap);
                        let cell = rect(x, y, x + dot, y + dot);
                        fill_round(mem, &cell, self.px(2), *color, *color, 1);
                    }
                }
            }

            // ---- pairing PIN card
            chrome::card(mem, &l.pin_card, l.radius_lg, th, self.k);
            draw_text(
                mem,
                tr.pin_label,
                &l.pin_label,
                self.fonts.heading,
                th.muted,
                start,
            );
            match &self.pin {
                Some(pin) => draw_text(
                    mem,
                    &format_pin(pin),
                    &l.pin_value,
                    self.fonts.pin,
                    th.accent,
                    start,
                ),
                None => draw_text(mem, "••••••", &l.pin_value, self.fonts.pin, th.faint, start),
            }

            // copy-PIN button (primary when a PIN is shown)
            let copy_pin_hover =
                self.pin.is_some() && self.hover == Some(HitAction::CopyPin);
            let copy_label = if self.is_copied(HitAction::CopyPin) { tr.copied } else { tr.copy };
            let copy_enabled = self.pin.is_some();
            chrome::button(
                mem,
                &l.btn_copy_pin,
                l.radius_sm,
                th,
                self.k,
                copy_enabled,
                copy_enabled && copy_pin_hover,
            );
            let copy_txt = if copy_enabled { th.accent_text } else { th.faint };
            draw_text(mem, copy_label, &l.btn_copy_pin, self.fonts.btn, copy_txt, center);
            self.draw_button(
                mem,
                &l.btn_change_pin,
                tr.change_pin,
                false,
                self.hover == Some(HitAction::ChangePin),
            );
            let (hint, hint_color) = if self.pin.is_some() {
                (tr.pin_hint_copy, th.faint)
            } else {
                (tr.pin_hint_hidden, th.amber)
            };
            draw_text(
                mem,
                hint,
                &l.pin_hint,
                self.fonts.small,
                hint_color,
                start,
            );

            // ---- addresses card
            chrome::card(mem, &l.addr_card, l.radius_lg, th, self.k);
            draw_text(
                mem,
                tr.addr_title,
                &l.addr_title,
                self.fonts.heading,
                th.muted,
                start,
            );
            for (i, entry) in self.entries.iter().enumerate() {
                let Some(row) = l.rows.get(i) else { continue };
                chrome::row(mem, &row.row, l.radius_md, th, self.k);
                let inner_left = row.row.left + self.px(14);
                let text_right = row.row.right - self.px(14);
                match entry {
                    AddrEntry::Url { url, lan } => {
                        if let Some(copy_rc) = row.copy {
                            // The URL sits on the reading-start side of the row's buttons.
                            let buttons_edge = match (row.qr, lang.is_rtl()) {
                                (Some(qr_rc), true) => qr_rc.right,
                                (Some(qr_rc), false) => qr_rc.left,
                                (None, true) => copy_rc.right,
                                (None, false) => copy_rc.left,
                            };
                            let text_rc = if lang.is_rtl() {
                                rect(
                                    buttons_edge + self.px(12),
                                    row.row.top,
                                    text_right,
                                    row.row.bottom,
                                )
                            } else {
                                rect(
                                    inner_left,
                                    row.row.top,
                                    buttons_edge - self.px(12),
                                    row.row.bottom,
                                )
                            };
                            draw_text(
                                mem,
                                url,
                                &text_rc,
                                self.fonts.mono,
                                if *lan { th.text } else { th.muted },
                                start | DT_END_ELLIPSIS,
                            );
                            let label = if self.is_copied(HitAction::CopyUrl(i)) {
                                tr.copied
                            } else {
                                tr.copy
                            };
                            self.draw_button(
                                mem,
                                &copy_rc,
                                label,
                                false,
                                self.hover == Some(HitAction::CopyUrl(i)),
                            );
                            if let Some(qr_rc) = row.qr {
                                self.draw_button(
                                    mem,
                                    &qr_rc,
                                    tr.qr,
                                    false,
                                    self.hover == Some(HitAction::ShowQr(i)),
                                );
                            }
                        }
                    }
                    AddrEntry::NoLan => {
                        let text_rc = rect(inner_left, row.row.top, text_right, row.row.bottom);
                        draw_text(
                            mem,
                            tr.no_lan,
                            &text_rc,
                            self.fonts.small,
                            th.muted,
                            start,
                        );
                    }
                }
            }

            // ---- stream quality card
            chrome::card(mem, &l.settings_card, l.radius_lg, th, self.k);
            draw_text(
                mem,
                tr.settings_title,
                &l.settings_title,
                self.fonts.heading,
                th.muted,
                start,
            );
            let now = Instant::now();
            let (note, note_color) = match &self.settings_feedback {
                Some((text, until, color)) if now < *until => (text.as_str(), *color),
                _ => (tr.settings_note, th.faint),
            };
            draw_text(
                mem,
                note,
                &l.settings_note,
                self.fonts.small,
                note_color,
                end | DT_END_ELLIPSIS,
            );
            let columns = [
                (
                    StreamSetting::Quality,
                    tr.quality.to_string(),
                    self.quality.to_string(),
                ),
                (
                    StreamSetting::Resolution,
                    resolution_label(tr, self.max_width),
                    resolution_value(self.max_width),
                ),
                (StreamSetting::Fps, tr.fps.to_string(), format_fps(self.fps)),
            ];
            for (i, (setting, label, value)) in columns.iter().enumerate() {
                let Some(column) = l.settings.get(i) else { continue };
                draw_text(
                    mem,
                    label,
                    &column.label,
                    self.fonts.small,
                    th.muted,
                    center | DT_END_ELLIPSIS,
                );
                chrome::field(mem, &column.value, l.radius_value, th, self.k, false);
                draw_text(mem, value, &column.value, self.fonts.btn, th.accent, DT_CENTER);
                self.draw_button(
                    mem,
                    &column.minus,
                    "−",
                    false,
                    self.hover == Some(HitAction::Step(*setting, StepDir::Down)),
                );
                self.draw_button(
                    mem,
                    &column.plus,
                    "+",
                    false,
                    self.hover == Some(HitAction::Step(*setting, StepDir::Up)),
                );
            }

            // ---- start with Windows card
            chrome::card(mem, &l.startup_card, l.radius_lg, th, self.k);
            let (startup_hint, startup_hint_color) = match &self.startup_feedback {
                Some((text, until, color)) if now < *until => (text.as_str(), *color),
                _ if self.autostart => (tr.startup_hint_on, th.faint),
                _ => (tr.startup_hint_off, th.faint),
            };
            draw_text(
                mem,
                tr.startup_title,
                &l.startup_title,
                self.fonts.heading,
                th.muted,
                start | DT_END_ELLIPSIS,
            );
            draw_text(
                mem,
                startup_hint,
                &l.startup_hint,
                self.fonts.small,
                startup_hint_color,
                start | DT_END_ELLIPSIS,
            );
            let startup_label = if self.autostart {
                tr.startup_turn_off
            } else {
                tr.startup_turn_on
            };
            self.draw_button(
                mem,
                &l.startup_btn,
                startup_label,
                false,
                self.hover == Some(HitAction::Startup),
            );

            // ---- status card
            chrome::card(mem, &l.status_card, l.radius_lg, th, self.k);
            let (dx, dy, dr) = l.status_dot;
            chrome::dot(
                mem,
                dx,
                dy,
                dr,
                if self.clients > 0 { th.green } else { th.faint },
                th,
                self.k,
            );
            let status_line = status_text(lang, self.clients);
            let status_color = if self.clients > 0 { th.green } else { th.muted };
            draw_text(
                mem,
                &status_line,
                &l.status_text,
                self.fonts.status,
                status_color,
                start,
            );
            let (note, note_color) = if self.dry_run {
                (tr.note_dry_run, th.amber)
            } else {
                (tr.note_normal, th.faint)
            };
            draw_text(
                mem,
                note,
                &l.status_note,
                self.fonts.small,
                note_color,
                start,
            );

            // ---- network mode & privacy card
            let snap = &self.online_snapshot;
            chrome::card(mem, &l.network_card, l.radius_lg, th, self.k);
            draw_text(
                mem,
                tr.network_title,
                &l.network_title,
                self.fonts.heading,
                th.muted,
                start,
            );
            let (ndx, ndy, ndr) = l.network_dot;
            let (net_value, net_value_color, net_hint, net_hint_color) = if snap.local_only {
                (
                    tr.network_value_local.to_string(),
                    th.green,
                    tr.network_hint_local,
                    th.faint,
                )
            } else if snap.connected && snap.linked {
                (
                    tr.network_value_online.to_string(),
                    th.amber,
                    tr.network_hint_online_linked,
                    th.faint,
                )
            } else if snap.connected {
                (
                    tr.network_value_online.to_string(),
                    th.amber,
                    tr.network_hint_online_waiting,
                    th.faint,
                )
            } else {
                (
                    tr.network_value_online_offline.to_string(),
                    th.amber,
                    tr.network_hint_online_connecting,
                    th.faint,
                )
            };
            let net_dot_color = if snap.local_only { th.green } else { th.amber };
            chrome::dot(mem, ndx, ndy, ndr, net_dot_color, th, self.k);
            let (net_hint, net_hint_color) = match &self.network_feedback {
                Some((text, until, color)) if now < *until => (text.as_str(), *color),
                _ => (net_hint, net_hint_color),
            };
            draw_text(
                mem,
                &net_value,
                &l.network_value,
                self.fonts.status,
                net_value_color,
                start | DT_END_ELLIPSIS,
            );
            draw_text(
                mem,
                net_hint,
                &l.network_hint,
                self.fonts.small,
                net_hint_color,
                start | DT_END_ELLIPSIS,
            );
            let net_btn_label = if snap.local_only {
                tr.network_allow_btn
            } else {
                tr.network_block_btn
            };
            self.draw_button(
                mem,
                &l.network_btn,
                net_btn_label,
                !snap.local_only,
                self.hover == Some(HitAction::LocalOnly),
            );

            // ---- online (Telegram bot) card
            chrome::card(mem, &l.online_card, l.radius_lg, th, self.k);
            draw_text(
                mem,
                tr.online_title,
                &l.online_title,
                self.fonts.heading,
                th.muted,
                start,
            );
            let (dot_x, dot_y, dot_r) = l.online_dot;
            let dot_color = if snap.local_only {
                th.muted
            } else if !snap.connected {
                th.amber
            } else if snap.linked {
                th.green
            } else {
                th.accent
            };
            chrome::dot(mem, dot_x, dot_y, dot_r, dot_color, th, self.k);
            let (value, value_color, hint, hint_color) = if snap.local_only {
                (
                    tr.online_blocked.to_string(),
                    th.muted,
                    tr.online_hint_blocked,
                    th.faint,
                )
            } else if !snap.connected {
                (
                    tr.online_connecting.to_string(),
                    th.amber,
                    tr.online_hint_connecting,
                    th.faint,
                )
            } else if snap.linked {
                let who = snap.username.as_deref().unwrap_or("Telegram");
                (
                    format!("{} {who}", tr.online_linked_prefix),
                    th.green,
                    tr.online_hint_linked,
                    th.faint,
                )
            } else {
                (
                    format_online_code(&snap.code),
                    th.accent,
                    tr.online_hint_code,
                    th.faint,
                )
            };
            draw_text(
                mem,
                &value,
                &l.online_value,
                self.fonts.online,
                value_color,
                start | DT_END_ELLIPSIS,
            );
            draw_text(
                mem,
                hint,
                &l.online_hint,
                self.fonts.small,
                hint_color,
                start | DT_END_ELLIPSIS,
            );

            // ---- in-app update card
            chrome::card(mem, &l.update_card, l.radius_lg, th, self.k);
            draw_text(
                mem,
                tr.update_title,
                &l.update_title,
                self.fonts.heading,
                th.muted,
                start,
            );
            let update_blocked = snap.local_only;
            let (update_line, update_color) = if update_blocked {
                (tr.update_blocked.to_string(), th.amber)
            } else {
                update_text(lang, &self.update_state, th)
            };
            draw_text(
                mem,
                &update_line,
                &l.update_value,
                self.fonts.small,
                update_color,
                start | DT_END_ELLIPSIS,
            );
            let update_busy = self.update_state.is_busy() || update_blocked;
            let update_hover = !update_busy && self.hover == Some(HitAction::Update);
            chrome::button(
                mem,
                &l.update_btn,
                l.radius_sm,
                th,
                self.k,
                !update_busy,
                update_hover,
            );
            let update_txt = if update_busy { th.muted } else { th.accent_text };
            let update_label = if update_busy { tr.update_busy } else { tr.update_btn };
            draw_text(mem, update_label, &l.update_btn, self.fonts.btn, update_txt, center);

            // ---- flush to screen
            let _ = BitBlt(hdc, 0, 0, rc.right, rc.bottom, Some(mem), 0, 0, SRCCOPY);
            SelectObject(mem, old);
            let _ = DeleteObject(HGDIOBJ(bmp.0));
            let _ = DeleteDC(mem);
            let _ = EndPaint(self.hwnd, &ps);
        }
    }

    // -------------------------------------------------------------- events

    fn on_timer(&mut self) {
        let mut dirty = false;
        let clients = self.state.clients.load(Ordering::SeqCst);
        if clients != self.clients {
            self.clients = clients;
            dirty = true;
        }
        let snapshot = self.online.snapshot();
        if snapshot != self.online_snapshot {
            self.online_snapshot = snapshot;
            dirty = true;
        }
        let update_state = self.updater.state();
        if update_state != self.update_state {
            self.update_state = update_state;
            dirty = true;
        }
        if self.updater.restart_requested() {
            // The new executable is already in place. Stop the HTTP server and
            // close the window right away; `run_gui` reports RestartForUpdate
            // so `main` can launch the new build once the port is free.
            if let Some(tx) = self.shutdown.take() {
                let _ = tx.send(());
            }
            unsafe {
                let _ = DestroyWindow(self.hwnd);
            }
            return;
        }
        if let Some((_, until)) = self.copied {
            if Instant::now() >= until {
                self.copied = None;
                dirty = true;
            }
        }
        if let Some((_, until, _)) = &self.settings_feedback {
            if Instant::now() >= *until {
                self.settings_feedback = None;
                dirty = true;
            }
        }
        if let Some((_, until, _)) = &self.startup_feedback {
            if Instant::now() >= *until {
                self.startup_feedback = None;
                dirty = true;
            }
        }
        if let Some((_, until, _)) = &self.network_feedback {
            if Instant::now() >= *until {
                self.network_feedback = None;
                dirty = true;
            }
        }
        if dirty {
            self.invalidate();
        }
    }

    fn on_mouse_move(&mut self, x: i32, y: i32) {
        let hover = self.hits.iter().find(|h| pt_in(&h.rect, x, y)).map(|h| h.action);
        if hover != self.hover {
            self.hover = hover;
            self.invalidate();
        }
        unsafe {
            if !self.tracking {
                let mut track = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: self.hwnd,
                    dwHoverTime: 0,
                };
                let _ = TrackMouseEvent(&mut track);
                self.tracking = true;
            }
            let cursor = if hover.is_some() {
                LoadCursorW(None, IDC_HAND)
            } else {
                LoadCursorW(None, IDC_ARROW)
            };
            if let Ok(cursor) = cursor {
                SetCursor(Some(cursor));
            }
        }
    }

    fn on_click(&mut self, x: i32, y: i32) {
        let Some(hit) = self.hits.iter().find(|h| pt_in(&h.rect, x, y)).copied() else {
            return;
        };
        match hit.action {
            HitAction::ChangePin => self.open_pin_dialog(),
            HitAction::CopyPin => {
                if let Some(pin) = self.pin.clone() {
                    unsafe {
                        let _ = write_clipboard_text(&pin);
                    }
                    self.copied = Some((hit.action, Instant::now() + Duration::from_millis(1600)));
                    self.invalidate();
                }
            }
            HitAction::CopyUrl(i) => {
                if let Some(AddrEntry::Url { url, .. }) = self.entries.get(i) {
                    let url = url.clone();
                    unsafe {
                        let _ = write_clipboard_text(&url);
                    }
                    self.copied = Some((hit.action, Instant::now() + Duration::from_millis(1600)));
                    self.invalidate();
                }
            }
            HitAction::ShowQr(i) => {
                if let Some(AddrEntry::Url { url, .. }) = self.entries.get(i) {
                    let url = url.clone();
                    self.open_qr_dialog(&url);
                }
            }
            HitAction::Step(setting, dir) => self.step_setting(setting, dir),
            HitAction::Language => self.toggle_language(),
            HitAction::Theme(index) => self.select_theme(index),
            HitAction::Startup => self.toggle_startup(),
            HitAction::LocalOnly => self.toggle_local_only(),
            HitAction::Update => {
                if !self.updater.state().is_busy() && !self.online_snapshot.local_only {
                    self.updater.request_update();
                    self.update_state = self.updater.state();
                    self.invalidate();
                }
            }
        }
    }

    fn step_setting(&mut self, setting: StreamSetting, dir: StepDir) {
        let (fps, max_width, quality) = match setting {
            StreamSetting::Quality => (self.fps, self.max_width, step_quality(self.quality, dir)),
            StreamSetting::Resolution => (self.fps, step_width(self.max_width, dir), self.quality),
            StreamSetting::Fps => (step_fps(self.fps, dir), self.max_width, self.quality),
        };
        if (fps - self.fps).abs() < 0.001 && max_width == self.max_width && quality == self.quality
        {
            return;
        }
        self.apply_stream_settings(fps, max_width, quality);
    }

    /// Saves new stream settings to the config file, then applies them to the
    /// running server: JPEG quality / width take effect on the next captured
    /// frame, and the frame rate is picked up by every open stream.
    fn apply_stream_settings(&mut self, fps: f64, max_width: i32, quality: i32) {
        let mut config = self.state.config.blocking_write();
        let mut next = config.clone();
        next.fps = fps;
        next.max_width = max_width;
        next.jpeg_quality = quality;
        match self.state.store.save(&next) {
            Ok(()) => {
                *config = next;
                drop(config);
                self.state.capturer.reconfigure(max_width, quality);
                self.fps = fps;
                self.max_width = max_width;
                self.quality = quality;
                self.settings_feedback = Some((
                    self.lang.tr().saved.to_string(),
                    Instant::now() + Duration::from_millis(1800),
                    self.theme.green,
                ));
            }
            Err(_) => {
                drop(config);
                self.settings_feedback = Some((
                    self.lang.tr().save_failed.to_string(),
                    Instant::now() + Duration::from_millis(3500),
                    self.theme.red,
                ));
            }
        }
        self.invalidate();
    }

    /// Turns "Start with Windows" on or off for the running executable and
    /// shows the result in the startup card.
    fn toggle_startup(&mut self) {
        let enable = !self.autostart;
        let result = if enable {
            match crate::updater::current_exe_path() {
                Some(exe) => startup::set_autostart_for(&exe),
                None => Err("Could not locate the running agent executable".to_string()),
            }
        } else {
            startup::clear_autostart()
        };
        match result {
            Ok(()) => {
                self.autostart = startup::is_autostart_enabled();
                self.startup_feedback = Some((
                    self.lang.tr().saved.to_string(),
                    Instant::now() + Duration::from_millis(1800),
                    self.theme.green,
                ));
            }
            Err(err) => {
                self.startup_feedback = Some((
                    startup_error(self.lang, &err),
                    Instant::now() + Duration::from_millis(4000),
                    self.theme.red,
                ));
            }
        }
        self.invalidate();
    }

    /// Saves and applies Local-only mode from the network card. Turning it on
    /// immediately closes the Telegram relay tunnel; turning it off lets the
    /// relay reconnect in the background.
    fn toggle_local_only(&mut self) {
        let next = !self.online_snapshot.local_only;
        let mut config = self.state.config.blocking_write();
        let mut updated = config.clone();
        updated.local_only = next;
        match self.state.store.save(&updated) {
            Ok(()) => {
                *config = updated;
                drop(config);
                self.online.set_local_only(next);
                self.online_snapshot = self.online.snapshot();
                if !next {
                    self.updater.clear_blocked();
                }
                self.update_state = self.updater.state();
                self.network_feedback = Some((
                    self.lang.tr().saved.to_string(),
                    Instant::now() + Duration::from_millis(1800),
                    self.theme.green,
                ));
            }
            Err(_) => {
                drop(config);
                self.network_feedback = Some((
                    self.lang.tr().save_failed.to_string(),
                    Instant::now() + Duration::from_millis(3500),
                    self.theme.red,
                ));
            }
        }
        self.invalidate();
    }

    /// Saves a new PIN hash and shows it in the window. Existing sessions stay
    /// valid; only future logins must use the new PIN.
    fn change_pin(&mut self, pin: &str) -> Result<(), String> {
        let mut config = self.state.config.blocking_write();
        let old_hash = config.pin_hash.clone();
        let old_sealed = config.pin_sealed.clone();
        config.pin_hash = crate::config::hash_secret(pin);
        config.pin_sealed = crate::config::seal_pin(pin);
        if let Err(err) = self.state.store.save(&config) {
            config.pin_hash = old_hash;
            config.pin_sealed = old_sealed;
            return Err(pin_save_error(self.lang, &err.0));
        }
        drop(config);
        self.pin = Some(pin.to_string());
        // Put the fresh PIN on the clipboard so it can be pasted into the phone.
        unsafe {
            let _ = write_clipboard_text(pin);
        }
        self.copied = Some((HitAction::CopyPin, Instant::now() + Duration::from_millis(1800)));
        self.invalidate();
        Ok(())
    }

    fn open_pin_dialog(&mut self) {
        if self.dialog.is_some() {
            return;
        }
        unsafe {
            let dialog = PinDialog::new(
                self.hwnd,
                self.hinst,
                self.k,
                &self.fonts,
                self as *mut GuiState,
                gui_save_pin,
                self.lang,
                self.theme,
            );
            let ptr = Box::into_raw(dialog);
            let mut rc = rect(0, 0, (*ptr).layout.client_w, (*ptr).layout.client_h);
            let style = WINDOW_STYLE(WS_POPUP.0 | WS_CAPTION.0 | WS_SYSMENU.0);
            let _ = AdjustWindowRectExForDpi(
                &mut rc,
                style,
                false,
                WINDOW_EX_STYLE(0),
                self.dpi,
            );
            let (ww, wh) = (rc.right - rc.left, rc.bottom - rc.top);
            let mut owner_rc = rect(0, 0, 0, 0);
            let _ = GetWindowRect(self.hwnd, &mut owner_rc);
            let x = (owner_rc.left + owner_rc.right - ww) / 2;
            let y = (owner_rc.top + owner_rc.bottom - wh) / 2;
            let title = wide(self.lang.tr().dlg_caption);
            let created = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                DIALOG_CLASS,
                PCWSTR(title.as_ptr()),
                style,
                x,
                y,
                ww,
                wh,
                Some(self.hwnd),
                None,
                Some(self.hinst),
                Some(ptr as *const c_void),
            );
            match created {
                Ok(hwnd) => {
                    self.dialog = Some(hwnd);
                    apply_title_bar_theme(hwnd, self.theme);
                    let _ = EnableWindow(self.hwnd, false);
                    let _ = ShowWindow(hwnd, SW_SHOWNORMAL);
                    let _ = SetForegroundWindow(hwnd);
                    let edit = (*ptr).edit;
                    if !edit.0.is_null() {
                        let _ = SetFocus(Some(edit));
                    }
                }
                Err(_) => {
                    drop(Box::from_raw(ptr));
                }
            }
        }
    }

    /// Opens a modal dialog showing a scannable QR code for `url` (and the
    /// currently shown PIN when known).
    fn open_qr_dialog(&mut self, url: &str) {
        if self.dialog.is_some() {
            return;
        }
        let url = url.to_string();
        let pin = self.pin.clone();
        unsafe {
            let dialog = QrDialog::new(
                &url,
                pin.as_deref(),
                self.hwnd,
                self.k,
                &self.fonts,
                self as *mut GuiState,
                self.lang,
                self.theme,
            );
            let ptr = Box::into_raw(dialog);
            let mut rc = rect(0, 0, (*ptr).layout.client_w, (*ptr).layout.client_h);
            let style = WINDOW_STYLE(WS_POPUP.0 | WS_CAPTION.0 | WS_SYSMENU.0);
            let _ = AdjustWindowRectExForDpi(
                &mut rc,
                style,
                false,
                WINDOW_EX_STYLE(0),
                self.dpi,
            );
            let (ww, wh) = (rc.right - rc.left, rc.bottom - rc.top);
            let mut owner_rc = rect(0, 0, 0, 0);
            let _ = GetWindowRect(self.hwnd, &mut owner_rc);
            let x = (owner_rc.left + owner_rc.right - ww) / 2;
            let y = (owner_rc.top + owner_rc.bottom - wh) / 2;
            let title = wide(self.lang.tr().qr_caption);
            let created = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                QR_DIALOG_CLASS,
                PCWSTR(title.as_ptr()),
                style,
                x,
                y,
                ww,
                wh,
                Some(self.hwnd),
                None,
                Some(self.hinst),
                Some(ptr as *const c_void),
            );
            match created {
                Ok(hwnd) => {
                    self.dialog = Some(hwnd);
                    apply_title_bar_theme(hwnd, self.theme);
                    let _ = EnableWindow(self.hwnd, false);
                    let _ = ShowWindow(hwnd, SW_SHOWNORMAL);
                    let _ = SetForegroundWindow(hwnd);
                }
                Err(_) => {
                    drop(Box::from_raw(ptr));
                }
            }
        }
    }
}

// ------------------------------------------------------------- PIN dialog

use windows::Win32::UI::Input::KeyboardAndMouse::{GetFocus, VK_ESCAPE, VK_RETURN};
use windows::Win32::UI::WindowsAndMessaging::{
    CS_DROPSHADOW, HMENU, SM_CXSCREEN, SM_CYSCREEN,
};

const EDIT_ID: i32 = 101;
static DIALOG_PTR: AtomicIsize = AtomicIsize::new(0);
static EDIT_OLD_PROC: AtomicIsize = AtomicIsize::new(0);

type SaveCallback = fn(*mut GuiState, &str) -> Result<(), String>;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum DlgAction {
    Generate,
    Save,
    Cancel,
}

struct DialogLayout {
    client_w: i32,
    client_h: i32,
    title: RECT,
    desc: RECT,
    edit: RECT,
    status: RECT,
    btn_gen: RECT,
    btn_save: RECT,
    btn_cancel: RECT,
    radius_sm: i32,
}

impl DialogLayout {
    fn compute(k: f32, theme: &Theme) -> Self {
        let p = |v: i32| -> i32 { ((v as f32) * k).round() as i32 };
        let w = p(400);
        let left = p(24);
        let right = w - p(24);
        let edit_w = p(250);
        let edit_left = (w - edit_w) / 2;
        let btn_top = p(184);
        let btn_bottom = p(218);
        let btn_save = rect(right - p(124), btn_top, right, btn_bottom);
        Self {
            client_w: w,
            client_h: p(244),
            title: rect(left, p(20), right, p(48)),
            desc: rect(left, p(48), right, p(70)),
            edit: rect(edit_left, p(86), edit_left + edit_w, p(126)),
            status: rect(left, p(132), right, p(156)),
            btn_gen: rect(left, btn_top, left + p(124), btn_bottom),
            btn_save,
            btn_cancel: rect(btn_save.left - p(10) - p(84), btn_top, btn_save.left - p(10), btn_bottom),
            radius_sm: p(theme.radius_button),
        }
    }
}

struct PinDialog {
    hwnd: HWND,
    owner: HWND,
    hinst: HINSTANCE,
    k: f32,
    lang: Lang,
    theme: &'static Theme,
    fonts: *const Fonts,
    layout: DialogLayout,
    edit: HWND,
    edit_brush: HBRUSH,
    bg_brush: HBRUSH,
    hover: Option<DlgAction>,
    tracking: bool,
    status: String,
    status_color: COLORREF,
    edit_old_proc: isize,
    owner_ctx: *mut GuiState,
    on_save: SaveCallback,
}

impl PinDialog {
    unsafe fn new(
        owner: HWND,
        hinst: HINSTANCE,
        k: f32,
        fonts: *const Fonts,
        owner_ctx: *mut GuiState,
        on_save: SaveCallback,
        lang: Lang,
        theme: &'static Theme,
    ) -> Box<Self> {
        Box::new(Self {
            hwnd: HWND(std::ptr::null_mut()),
            owner,
            hinst,
            k,
            lang,
            theme,
            fonts,
            layout: DialogLayout::compute(k, theme),
            edit: HWND(std::ptr::null_mut()),
            edit_brush: CreateSolidBrush(theme.input_bg),
            bg_brush: CreateSolidBrush(theme.bg),
            hover: None,
            tracking: false,
            status: String::new(),
            status_color: theme.muted,
            edit_old_proc: 0,
            owner_ctx,
            on_save,
        })
    }

    fn px(&self, v: i32) -> i32 {
        ((v as f32) * self.k).round() as i32
    }

    fn set_status(&mut self, text: impl Into<String>, color: COLORREF) {
        self.status = text.into();
        self.status_color = color;
        self.invalidate();
    }

    fn invalidate(&self) {
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), None, false);
            if !self.owner.0.is_null() {
                let _ = InvalidateRect(Some(self.owner), None, false);
            }
        }
    }

    fn hit(&self, x: i32, y: i32) -> Option<DlgAction> {
        let l = &self.layout;
        for (rc, action) in [
            (&l.btn_gen, DlgAction::Generate),
            (&l.btn_save, DlgAction::Save),
            (&l.btn_cancel, DlgAction::Cancel),
        ] {
            if pt_in(rc, x, y) {
                return Some(action);
            }
        }
        None
    }

    fn generate(&mut self) {
        let pin = new_pin();
        unsafe {
            set_window_text(self.edit, &pin);
            let _ = SetFocus(Some(self.edit));
            SendMessageW(self.edit, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
        }
        self.set_status(self.lang.tr().dlg_new_code, self.theme.muted);
    }

    fn save(&mut self) {
        let raw = get_window_text(self.edit);
        let clean = match validate_pin(&raw) {
            Ok(pin) => pin,
            Err(_) => {
                self.set_status(self.lang.tr().dlg_invalid, self.theme.red);
                unsafe {
                    let _ = SetFocus(Some(self.edit));
                }
                return;
            }
        };
        match (self.on_save)(self.owner_ctx, &clean) {
            Ok(()) => {
                unsafe {
                    let _ = DestroyWindow(self.hwnd);
                }
            }
            Err(err) => {
                self.set_status(err, self.theme.red);
            }
        }
    }

    unsafe fn draw_button(&self, hdc: HDC, rc: &RECT, label: &str, primary: bool, hovered: bool) {
        let th = self.theme;
        let text = if primary { th.accent_text } else { th.text };
        chrome::button(
            hdc,
            rc,
            self.layout.radius_sm,
            th,
            self.k,
            primary,
            hovered,
        );
        draw_text(hdc, label, rc, (*self.fonts).btn, text, align_center(self.lang));
    }

    unsafe fn paint(&self) {
        let mut ps = PAINTSTRUCT::default();
        let hdc = BeginPaint(self.hwnd, &mut ps);
        let mut rc = rect(0, 0, 0, 0);
        let _ = GetClientRect(self.hwnd, &mut rc);
        let mem = CreateCompatibleDC(Some(hdc));
        let bmp = CreateCompatibleBitmap(hdc, rc.right.max(1), rc.bottom.max(1));
        let old = SelectObject(mem, HGDIOBJ(bmp.0));
        let th = self.theme;
        FillRect(mem, &rc, self.bg_brush);
        draw_backdrop(mem, &rc, th, self.k);

        let l = &self.layout;
        let f = &*self.fonts;
        let tr = self.lang.tr();
        let start = align_start(self.lang);
        draw_text(mem, tr.dlg_title, &l.title, f.heading, th.text, start);
        draw_text(mem, tr.dlg_desc, &l.desc, f.small, th.muted, start);

        // frame behind the native EDIT control, coloured by focus state
        let focused = GetFocus() == self.edit;
        let er = l.edit;
        let frame = rect(er.left - self.px(4), er.top - 2, er.right + self.px(4), er.bottom + 2);
        chrome::field(mem, &frame, l.radius_sm, th, self.k, focused);

        if !self.status.is_empty() {
            draw_text(
                mem,
                &self.status,
                &l.status,
                f.small,
                self.status_color,
                start,
            );
        }

        self.draw_button(
            mem,
            &l.btn_gen,
            tr.dlg_random,
            false,
            self.hover == Some(DlgAction::Generate),
        );
        self.draw_button(
            mem,
            &l.btn_save,
            tr.dlg_save,
            true,
            self.hover == Some(DlgAction::Save),
        );
        self.draw_button(
            mem,
            &l.btn_cancel,
            tr.dlg_cancel,
            false,
            self.hover == Some(DlgAction::Cancel),
        );

        let _ = BitBlt(hdc, 0, 0, rc.right, rc.bottom, Some(mem), 0, 0, SRCCOPY);
        SelectObject(mem, old);
        let _ = DeleteObject(HGDIOBJ(bmp.0));
        let _ = DeleteDC(mem);
        let _ = EndPaint(self.hwnd, &ps);
    }

    fn on_mouse_move(&mut self, x: i32, y: i32) {
        let hover = self.hit(x, y);
        if hover != self.hover {
            self.hover = hover;
            self.invalidate();
        }
        unsafe {
            if !self.tracking {
                let mut track = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: self.hwnd,
                    dwHoverTime: 0,
                };
                let _ = TrackMouseEvent(&mut track);
                self.tracking = true;
            }
            let cursor = if hover.is_some() {
                LoadCursorW(None, IDC_HAND)
            } else {
                LoadCursorW(None, IDC_ARROW)
            };
            if let Ok(cursor) = cursor {
                SetCursor(Some(cursor));
            }
        }
    }
}

unsafe extern "system" fn edit_subclass(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let old = EDIT_OLD_PROC.load(Ordering::SeqCst);
    let old_fn: Option<unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT> =
        if old != 0 { std::mem::transmute(old) } else { None };
    match msg {
        WM_KEYDOWN => {
            let vk = wp.0 as u16;
            if vk == VK_RETURN.0 {
                let ptr = DIALOG_PTR.load(Ordering::SeqCst) as *mut PinDialog;
                if !ptr.is_null() {
                    (*ptr).save();
                }
                return LRESULT(0);
            }
            if vk == VK_ESCAPE.0 {
                let ptr = DIALOG_PTR.load(Ordering::SeqCst) as *mut PinDialog;
                if !ptr.is_null() {
                    let _ = DestroyWindow((*ptr).hwnd);
                }
                return LRESULT(0);
            }
        }
        WM_CHAR => {
            // swallow Enter/Esc characters so the edit control does not beep
            if wp.0 == 13 || wp.0 == 27 {
                return LRESULT(0);
            }
        }
        WM_SETFOCUS | WM_KILLFOCUS => {
            let result = match old_fn {
                Some(f) => f(hwnd, msg, wp, lp),
                None => DefWindowProcW(hwnd, msg, wp, lp),
            };
            let ptr = DIALOG_PTR.load(Ordering::SeqCst) as *mut PinDialog;
            if !ptr.is_null() {
                let _ = InvalidateRect(Some((*ptr).owner), None, false);
            }
            return result;
        }
        _ => {}
    }
    match old_fn {
        Some(f) => f(hwnd, msg, wp, lp),
        None => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

unsafe extern "system" fn dialog_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut PinDialog;
    match msg {
        WM_NCCREATE => {
            let cs = &*(lp.0 as *const CREATESTRUCTW);
            let data = cs.lpCreateParams as *mut PinDialog;
            if !data.is_null() {
                (*data).hwnd = hwnd;
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, data as isize);
            }
            return DefWindowProcW(hwnd, msg, wp, lp);
        }
        WM_CREATE => {
            if !ptr.is_null() {
                let d = &mut *ptr;
                let l = &d.layout;
                let width = l.edit.right - l.edit.left;
                let height = l.edit.bottom - l.edit.top;
                let edit = CreateWindowExW(
                    WINDOW_EX_STYLE(0),
                    w!("EDIT"),
                    w!(""),
                    WINDOW_STYLE(WS_CHILD.0 | WS_VISIBLE.0 | WS_TABSTOP.0 | ES_STYLE),
                    l.edit.left,
                    l.edit.top,
                    width,
                    height,
                    Some(hwnd),
                    Some(HMENU(EDIT_ID as *mut c_void)),
                    Some(d.hinst),
                    None,
                );
                if let Ok(edit) = edit {
                    d.edit = edit;
                    let font = (*d.fonts).input;
                    SendMessageW(
                        edit,
                        WM_SETFONT,
                        Some(WPARAM(font.0 as usize)),
                        Some(LPARAM(1)),
                    );
                    SendMessageW(edit, EM_SETLIMITTEXT, Some(WPARAM(12)), None);
                    let old = SetWindowLongPtrW(
                        edit,
                        GWLP_WNDPROC,
                        edit_subclass as *const () as usize as isize,
                    );
                    d.edit_old_proc = old;
                    EDIT_OLD_PROC.store(old, Ordering::SeqCst);
                    // Start with a fresh random PIN selected, ready to save (or type over).
                    let fresh = new_pin();
                    set_window_text(edit, &fresh);
                    SendMessageW(edit, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
                }
                DIALOG_PTR.store(ptr as isize, Ordering::SeqCst);
                let _ = SetFocus(Some(edit.unwrap_or(d.edit)));
            }
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            if !ptr.is_null() {
                (*ptr).paint();
            } else {
                return DefWindowProcW(hwnd, msg, wp, lp);
            }
            LRESULT(0)
        }
        WM_CTLCOLOREDIT => {
            if ptr.is_null() {
                return DefWindowProcW(hwnd, msg, wp, lp);
            }
            let d = &*ptr;
            let hdc = HDC(wp.0 as *mut c_void);
            SetBkMode(hdc, TRANSPARENT);
            SetBkColor(hdc, d.theme.input_bg);
            SetTextColor(hdc, d.theme.accent);
            LRESULT(d.edit_brush.0 as isize)
        }
        WM_MOUSEMOVE => {
            if !ptr.is_null() {
                let (x, y) = mouse_xy(lp);
                (*ptr).on_mouse_move(x, y);
            }
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            if !ptr.is_null() {
                let d = &mut *ptr;
                d.tracking = false;
                if d.hover.take().is_some() {
                    d.invalidate();
                }
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            if !ptr.is_null() {
                let d = &mut *ptr;
                let (x, y) = mouse_xy(lp);
                match d.hit(x, y) {
                    Some(DlgAction::Generate) => d.generate(),
                    Some(DlgAction::Save) => d.save(),
                    Some(DlgAction::Cancel) => {
                        let _ = DestroyWindow(hwnd);
                    }
                    None => {}
                }
            }
            LRESULT(0)
        }
        WM_KEYDOWN => {
            if !ptr.is_null() {
                let d = &mut *ptr;
                let vk = wp.0 as u16;
                if vk == VK_RETURN.0 {
                    d.save();
                } else if vk == VK_ESCAPE.0 {
                    let _ = DestroyWindow(hwnd);
                }
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => {
            if !ptr.is_null() {
                let d = &mut *ptr;
                DIALOG_PTR.store(0, Ordering::SeqCst);
                EDIT_OLD_PROC.store(0, Ordering::SeqCst);
                d.edit_old_proc = 0;
                let _ = DeleteObject(HGDIOBJ(d.edit_brush.0));
                let _ = DeleteObject(HGDIOBJ(d.bg_brush.0));
                d.edit_brush = HBRUSH(std::ptr::null_mut());
                d.bg_brush = HBRUSH(std::ptr::null_mut());
                if !d.owner_ctx.is_null() {
                    (*d.owner_ctx).dialog = None;
                    (*d.owner_ctx).invalidate();
                }
                let _ = EnableWindow(d.owner, true);
                let _ = SetForegroundWindow(d.owner);
            }
            LRESULT(0)
        }
        WM_NCDESTROY => {
            if !ptr.is_null() {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                let _ = Box::from_raw(ptr);
            }
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

fn gui_save_pin(ctx: *mut GuiState, pin: &str) -> Result<(), String> {
    let gui = unsafe { &mut *ctx };
    gui.change_pin(pin)
}

// ------------------------------------------------------------- QR dialog

struct QrLayout {
    client_w: i32,
    client_h: i32,
    title: RECT,
    desc: RECT,
    qr: RECT,
    url: RECT,
    hint: RECT,
    btn_close: RECT,
    radius_sm: i32,
}

impl QrLayout {
    fn compute(k: f32, theme: &Theme) -> Self {
        let p = |v: i32| -> i32 { ((v as f32) * k).round() as i32 };
        let w = p(420);
        let left = p(24);
        let right = w - p(24);
        let qr_size = p(248);
        let qr_left = (w - qr_size) / 2;
        let qr_top = p(84);
        let url_top = qr_top + qr_size + p(10);
        let hint_top = url_top + p(24);
        let btn_top = hint_top + p(36);
        let btn_bottom = btn_top + p(42);
        Self {
            client_w: w,
            client_h: btn_bottom + p(18),
            title: rect(left, p(16), right, p(40)),
            desc: rect(left, p(42), right, p(62)),
            qr: rect(qr_left, qr_top, qr_left + qr_size, qr_top + qr_size),
            url: rect(left, url_top, right, url_top + p(20)),
            hint: rect(left, hint_top, right, hint_top + p(22)),
            btn_close: rect(left, btn_top, right, btn_bottom),
            radius_sm: p(theme.radius_button),
        }
    }
}

struct QrDialog {
    hwnd: HWND,
    owner: HWND,
    k: f32,
    lang: Lang,
    theme: &'static Theme,
    fonts: *const Fonts,
    layout: QrLayout,
    url: String,
    has_pin: bool,
    matrix: Option<(usize, Vec<bool>)>,
    bg_brush: HBRUSH,
    hover_close: bool,
    tracking: bool,
    owner_ctx: *mut GuiState,
}

impl QrDialog {
    #[allow(clippy::too_many_arguments)]
    unsafe fn new(
        url: &str,
        pin: Option<&str>,
        owner: HWND,
        k: f32,
        fonts: *const Fonts,
        owner_ctx: *mut GuiState,
        lang: Lang,
        theme: &'static Theme,
    ) -> Box<Self> {
        let payload = qr_payload(url, pin);
        let matrix = QrCode::new(payload.as_bytes()).ok().map(|code| {
            let width = code.width();
            let modules = code
                .to_colors()
                .into_iter()
                .map(|color| color == QrColor::Dark)
                .collect::<Vec<_>>();
            (width, modules)
        });
        Box::new(Self {
            hwnd: HWND(std::ptr::null_mut()),
            owner,
            k,
            lang,
            theme,
            fonts,
            layout: QrLayout::compute(k, theme),
            url: url.to_string(),
            has_pin: pin.is_some_and(|p| !p.is_empty()),
            matrix,
            bg_brush: CreateSolidBrush(theme.bg),
            hover_close: false,
            tracking: false,
            owner_ctx,
        })
    }

    fn invalidate(&self) {
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), None, false);
            if !self.owner.0.is_null() {
                let _ = InvalidateRect(Some(self.owner), None, false);
            }
        }
    }

    fn hit_close(&self, x: i32, y: i32) -> bool {
        pt_in(&self.layout.btn_close, x, y)
    }

    unsafe fn draw_button(&self, hdc: HDC, rc: &RECT, label: &str, primary: bool, hovered: bool) {
        let th = self.theme;
        let text = if primary { th.accent_text } else { th.text };
        chrome::button(
            hdc,
            rc,
            self.layout.radius_sm,
            th,
            self.k,
            primary,
            hovered,
        );
        draw_text(hdc, label, rc, (*self.fonts).btn, text, align_center(self.lang));
    }

    unsafe fn paint(&self) {
        let mut ps = PAINTSTRUCT::default();
        let hdc = BeginPaint(self.hwnd, &mut ps);
        let mut rc = rect(0, 0, 0, 0);
        let _ = GetClientRect(self.hwnd, &mut rc);
        let mem = CreateCompatibleDC(Some(hdc));
        let bmp = CreateCompatibleBitmap(hdc, rc.right.max(1), rc.bottom.max(1));
        let old = SelectObject(mem, HGDIOBJ(bmp.0));
        let th = self.theme;
        FillRect(mem, &rc, self.bg_brush);
        draw_backdrop(mem, &rc, th, self.k);

        let l = &self.layout;
        let f = &*self.fonts;
        let tr = self.lang.tr();
        let start = align_start(self.lang);
        draw_text(mem, tr.qr_title, &l.title, f.heading, th.text, start);
        draw_text(mem, tr.qr_desc, &l.desc, f.small, th.muted, start);

        // The QR matrix is always black on white with a 4-module quiet zone so
        // it scans reliably regardless of the agent window theme.
        let white = CreateSolidBrush(COLORREF(0x00FF_FFFF));
        let black = CreateSolidBrush(COLORREF(0));
        let _ = FillRect(mem, &l.qr, white);
        if let Some((width, modules)) = &self.matrix {
            let width_i = *width as i32;
            let total = width_i + 8;
            let side = l.qr.right - l.qr.left;
            let cell = (side / total).max(1);
            let drawn = cell * total;
            let ox = l.qr.left + (side - drawn) / 2;
            let oy = l.qr.top + (side - drawn) / 2;
            if *width > 0 && modules.len() >= width * width {
                for row in 0..*width {
                    for col in 0..*width {
                        if modules[row * width + col] {
                            let x = ox + (col as i32 + 4) * cell;
                            let y = oy + (row as i32 + 4) * cell;
                            let _ = FillRect(mem, &rect(x, y, x + cell, y + cell), black);
                        }
                    }
                }
            }
        }
        let _ = DeleteObject(HGDIOBJ(white.0));
        let _ = DeleteObject(HGDIOBJ(black.0));

        draw_text(mem, &self.url, &l.url, f.mono, th.text, DT_CENTER);
        let (hint, hint_color) = if self.has_pin {
            (tr.qr_hint, th.muted)
        } else {
            (tr.qr_hint_hidden, th.amber)
        };
        draw_text(
            mem,
            hint,
            &l.hint,
            f.small,
            hint_color,
            start | DT_END_ELLIPSIS,
        );
        self.draw_button(mem, &l.btn_close, tr.qr_close, true, self.hover_close);

        let _ = BitBlt(hdc, 0, 0, rc.right, rc.bottom, Some(mem), 0, 0, SRCCOPY);
        SelectObject(mem, old);
        let _ = DeleteObject(HGDIOBJ(bmp.0));
        let _ = DeleteDC(mem);
        let _ = EndPaint(self.hwnd, &ps);
    }

    fn on_mouse_move(&mut self, x: i32, y: i32) {
        let hover = self.hit_close(x, y);
        if hover != self.hover_close {
            self.hover_close = hover;
            self.invalidate();
        }
        unsafe {
            if !self.tracking {
                let mut track = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: self.hwnd,
                    dwHoverTime: 0,
                };
                let _ = TrackMouseEvent(&mut track);
                self.tracking = true;
            }
            let cursor = if hover {
                LoadCursorW(None, IDC_HAND)
            } else {
                LoadCursorW(None, IDC_ARROW)
            };
            if let Ok(cursor) = cursor {
                SetCursor(Some(cursor));
            }
        }
    }
}

unsafe extern "system" fn qr_dialog_proc(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut QrDialog;
    match msg {
        WM_NCCREATE => {
            let cs = &*(lp.0 as *const CREATESTRUCTW);
            let data = cs.lpCreateParams as *mut QrDialog;
            if !data.is_null() {
                (*data).hwnd = hwnd;
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, data as isize);
            }
            return DefWindowProcW(hwnd, msg, wp, lp);
        }
        WM_CREATE => LRESULT(0),
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            if !ptr.is_null() {
                (*ptr).paint();
            } else {
                return DefWindowProcW(hwnd, msg, wp, lp);
            }
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            if !ptr.is_null() {
                let (x, y) = mouse_xy(lp);
                (*ptr).on_mouse_move(x, y);
            }
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            if !ptr.is_null() {
                let d = &mut *ptr;
                d.tracking = false;
                if d.hover_close {
                    d.hover_close = false;
                    d.invalidate();
                }
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            if !ptr.is_null() {
                let (x, y) = mouse_xy(lp);
                if (*ptr).hit_close(x, y) {
                    let _ = DestroyWindow(hwnd);
                }
            }
            LRESULT(0)
        }
        WM_KEYDOWN => {
            if wp.0 as u16 == VK_ESCAPE.0 {
                let _ = DestroyWindow(hwnd);
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => {
            if !ptr.is_null() {
                let d = &mut *ptr;
                let _ = DeleteObject(HGDIOBJ(d.bg_brush.0));
                d.bg_brush = HBRUSH(std::ptr::null_mut());
                if !d.owner_ctx.is_null() {
                    (*d.owner_ctx).dialog = None;
                    (*d.owner_ctx).invalidate();
                }
                let _ = EnableWindow(d.owner, true);
                let _ = SetForegroundWindow(d.owner);
            }
            LRESULT(0)
        }
        WM_NCDESTROY => {
            if !ptr.is_null() {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                let _ = Box::from_raw(ptr);
            }
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

// ------------------------------------------------------------- main window

use windows::Win32::UI::WindowsAndMessaging::{IDYES, MB_ICONQUESTION, MB_YESNO, WM_NCDESTROY};

fn main_window_style() -> WINDOW_STYLE {
    WINDOW_STYLE(
        WS_CAPTION.0
            | WS_SYSMENU.0
            | WS_MINIMIZEBOX.0
            | WS_MAXIMIZEBOX.0
            | WS_THICKFRAME.0
            | WS_VSCROLL.0,
    )
}

unsafe extern "system" fn main_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut GuiState;
    match msg {
        WM_GETMINMAXINFO => {
            let res = DefWindowProcW(hwnd, msg, wp, lp);
            if !ptr.is_null() && lp.0 != 0 {
                let g = &*ptr;
                let mmi = &mut *(lp.0 as *mut MINMAXINFO);
                // Minimum usable window: 540 x 320 logical pixels, so the
                // 480px content column still fits next to the vertical scroll
                // bar and its margins. Content scrolls vertically below that.
                let mut rc = rect(0, 0, g.px(540), g.px(320));
                if AdjustWindowRectExForDpi(
                    &mut rc,
                    main_window_style(),
                    false,
                    WINDOW_EX_STYLE(0),
                    g.dpi,
                )
                .is_ok()
                {
                    mmi.ptMinTrackSize.x = rc.right - rc.left;
                    mmi.ptMinTrackSize.y = rc.bottom - rc.top;
                }
            }
            res
        }
        WM_NCCREATE => {
            let cs = &*(lp.0 as *const CREATESTRUCTW);
            let data = cs.lpCreateParams as *mut GuiState;
            if !data.is_null() {
                (*data).hwnd = hwnd;
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, data as isize);
            }
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_CREATE => {
            if !ptr.is_null() {
                SetTimer(Some(hwnd), TIMER_STATUS, TIMER_MS, None);
                let g = &mut *ptr;
                g.clients = g.state.clients.load(Ordering::SeqCst);
                g.relayout();
            }
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_SIZE => {
            if !ptr.is_null() && wp.0 as u32 != SIZE_MINIMIZED {
                (*ptr).relayout();
            }
            LRESULT(0)
        }
        WM_VSCROLL => {
            if !ptr.is_null() {
                let g = &mut *ptr;
                let code = (wp.0 & 0xFFFF) as i32;
                let cur = g.scroll;
                let page = g.client_h.max(1);
                let line = g.px(64);
                let target = if code == SB_LINEUP.0 {
                    cur - line
                } else if code == SB_LINEDOWN.0 {
                    cur + line
                } else if code == SB_PAGEUP.0 {
                    cur - page
                } else if code == SB_PAGEDOWN.0 {
                    cur + page
                } else if code == SB_THUMBTRACK.0 || code == SB_THUMBPOSITION.0 {
                    ((wp.0 >> 16) & 0xFFFF) as i16 as i32
                } else if code == SB_TOP.0 {
                    0
                } else if code == SB_BOTTOM.0 {
                    (g.layout.client_h - g.client_h).max(0)
                } else {
                    cur
                };
                if target != cur {
                    g.scroll_to(target);
                }
            }
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            if !ptr.is_null() {
                (*ptr).on_wheel(wp);
            }
            LRESULT(0)
        }
        WM_PAINT => {
            if !ptr.is_null() {
                (*ptr).paint();
            } else {
                return DefWindowProcW(hwnd, msg, wp, lp);
            }
            LRESULT(0)
        }
        WM_TIMER => {
            if !ptr.is_null() && wp.0 == TIMER_STATUS {
                (*ptr).on_timer();
            }
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            if !ptr.is_null() {
                let (x, y) = mouse_xy(lp);
                (*ptr).on_mouse_move(x, y);
            }
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            if !ptr.is_null() {
                let g = &mut *ptr;
                g.tracking = false;
                if g.hover.take().is_some() {
                    g.invalidate();
                }
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            if !ptr.is_null() {
                let (x, y) = mouse_xy(lp);
                (*ptr).on_click(x, y);
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            let lang = if ptr.is_null() { Lang::En } else { unsafe { (*ptr).lang } };
            let tr = lang.tr();
            let text = wide(tr.close_text);
            let title = wide(tr.close_title);
            let res = MessageBoxW(
                Some(hwnd),
                PCWSTR(text.as_ptr()),
                PCWSTR(title.as_ptr()),
                MB_YESNO | MB_ICONQUESTION,
            );
            if res.0 == IDYES.0 {
                let _ = DestroyWindow(hwnd);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            if !ptr.is_null() {
                let _ = KillTimer(Some(hwnd), TIMER_STATUS);
                let g = &mut *ptr;
                if let Some(tx) = g.shutdown.take() {
                    let _ = tx.send(());
                }
            }
            PostQuitMessage(0);
            LRESULT(0)
        }
        WM_NCDESTROY => {
            if !ptr.is_null() {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                let _ = Box::from_raw(ptr);
            }
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

/// Creates the main window and runs the Win32 message loop on the calling
/// thread. Returns when the window has been closed and destroyed.
pub fn run_gui(options: GuiOptions, shutdown: Shutdown) -> Result<GuiExit, String> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let dpi = match GetDpiForSystem() {
            0 => 96,
            d => d,
        };
        let k = dpi as f32 / 96.0;

        let module = GetModuleHandleW(None).map_err(|e| format!("GetModuleHandleW: {e}"))?;
        let hinst = HINSTANCE(module.0);
        let (lang, theme) = {
            let saved = options.state.config.blocking_read();
            let lang = Lang::from_setting(saved.lang.as_deref(), Lang::system());
            let theme = themes::resolve(saved.theme.as_deref());
            (lang, theme)
        };
        let bg_brush = CreateSolidBrush(theme.bg);
        // Resource id 1 is the icon embedded by build.rs from assets/icon.ico.
        let icon_id = PCWSTR(1 as *const u16);
        let large = GetSystemMetrics(SM_CXICON);
        let small_w = GetSystemMetrics(SM_CXSMICON);
        let small_h = GetSystemMetrics(SM_CYSMICON);
        let icon = LoadImageW(Some(hinst), icon_id, IMAGE_ICON, large, large, LR_SHARED)
            .map(|handle| HICON(handle.0))
            .unwrap_or_else(|_| LoadIconW(None, IDI_APPLICATION).unwrap_or_default());
        let icon_sm = LoadImageW(Some(hinst), icon_id, IMAGE_ICON, small_w, small_h, LR_SHARED)
            .map(|handle| HICON(handle.0))
            .unwrap_or(icon);
        let cursor = LoadCursorW(None, IDC_ARROW).unwrap_or_default();

        let main_class = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(main_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: icon,
            hCursor: cursor,
            hbrBackground: bg_brush,
            lpszMenuName: PCWSTR::null(),
            lpszClassName: MAIN_CLASS,
            hIconSm: icon_sm,
        };
        let dialog_class = WNDCLASSEXW {
            lpszClassName: DIALOG_CLASS,
            lpfnWndProc: Some(dialog_proc),
            style: CS_HREDRAW | CS_VREDRAW | CS_DROPSHADOW,
            ..main_class
        };
        let qr_dialog_class = WNDCLASSEXW {
            lpszClassName: QR_DIALOG_CLASS,
            lpfnWndProc: Some(qr_dialog_proc),
            style: CS_HREDRAW | CS_VREDRAW | CS_DROPSHADOW,
            ..main_class
        };
        if RegisterClassExW(&main_class) == 0
            || RegisterClassExW(&dialog_class) == 0
            || RegisterClassExW(&qr_dialog_class) == 0
        {
            let _ = DeleteObject(HGDIOBJ(bg_brush.0));
            return Err("Could not register the window class".to_string());
        }

        let entries = options.entries;
        let updater_exit = Arc::clone(&options.updater);
        let layout = Layout::compute(k, &entries, lang, theme);
        let style = main_window_style();

        // Open at the natural content height, but never taller than the work
        // area (the window scrolls when the cards do not fit).
        let mut work = rect(0, 0, GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
        let _ = SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some(&mut work as *mut RECT as *mut c_void),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
        let work_w = (work.right - work.left).max(1);
        let work_h = (work.bottom - work.top).max(1);
        let margin_v = ((48.0_f32) * k).round() as i32;
        let mut client_h = layout
            .client_h
            .min((work_h - margin_v).max(((300.0_f32) * k).round() as i32));
        let mut wrc = rect(0, 0, layout.client_w, client_h);
        AdjustWindowRectExForDpi(&mut wrc, style, false, WINDOW_EX_STYLE(0), dpi)
            .map_err(|e| format!("AdjustWindowRectExForDpi: {e}"))?;
        // Make sure the frame and title bar still fit inside the work area.
        let outer_h = wrc.bottom - wrc.top;
        if outer_h > work_h {
            client_h = (client_h - (outer_h - work_h)).max(1);
            wrc = rect(0, 0, layout.client_w, client_h);
            AdjustWindowRectExForDpi(&mut wrc, style, false, WINDOW_EX_STYLE(0), dpi)
                .map_err(|e| format!("AdjustWindowRectExForDpi: {e}"))?;
        }
        let ww = wrc.right - wrc.left;
        let wh = wrc.bottom - wrc.top;
        let x = work.left + ((work_w - ww) / 2).max(0);
        let y = work.top + ((work_h - wh) / 2).max(0);

        let state = Box::new(GuiState::new(
            options.state,
            options.pin,
            options.dry_run,
            entries,
            options.online,
            options.updater,
            shutdown,
            k,
            dpi,
            hinst,
            lang,
            theme,
        ));
        let state_ptr = Box::into_raw(state);
        let title = wide("PC Remote Agent");
        let created = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            MAIN_CLASS,
            PCWSTR(title.as_ptr()),
            style,
            x,
            y,
            ww,
            wh,
            None,
            None,
            Some(hinst),
            Some(state_ptr as *const c_void),
        );
        let hwnd = match created {
            Ok(hwnd) => hwnd,
            Err(_) => {
                drop(Box::from_raw(state_ptr));
                let _ = DeleteObject(HGDIOBJ(bg_brush.0));
                return Err("Could not create the agent window".to_string());
            }
        };

        apply_title_bar_theme(hwnd, theme);
        let _ = ShowWindow(hwnd, SW_SHOWNORMAL);
        let _ = UpdateWindow(hwnd);
        (*state_ptr).relayout();

        let mut msg = MSG::default();
        loop {
            let ret = GetMessageW(&mut msg, None, 0, 0);
            if ret.0 <= 0 {
                break;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        let exit = if updater_exit.restart_requested() {
            GuiExit::RestartForUpdate
        } else {
            GuiExit::Closed
        };
        let _ = DeleteObject(HGDIOBJ(bg_brush.0));
        Ok(exit)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quality_steps_by_five_within_bounds() {
        assert_eq!(step_quality(60, StepDir::Up), 65);
        assert_eq!(step_quality(60, StepDir::Down), 55);
        assert_eq!(step_quality(88, StepDir::Up), 90);
        assert_eq!(step_quality(28, StepDir::Down), 25);
        assert_eq!(step_quality(90, StepDir::Up), 90);
        assert_eq!(step_quality(25, StepDir::Down), 25);
    }

    #[test]
    fn resolution_steps_through_standard_presets() {
        assert_eq!(step_width(1280, StepDir::Up), 1920);
        assert_eq!(step_width(1280, StepDir::Down), 854);
        assert_eq!(step_width(900, StepDir::Up), 1280);
        assert_eq!(step_width(900, StepDir::Down), 854);
        assert_eq!(step_width(256, StepDir::Down), 256);
        assert_eq!(step_width(7680, StepDir::Up), 7680);
        assert_eq!(step_width(1920, StepDir::Down), 1280);
        assert_eq!(step_width(3840, StepDir::Up), 7680);
        assert_eq!(step_width(10, StepDir::Up), 426);
        assert_eq!(step_width(99999, StepDir::Down), 3840);
    }

    #[test]
    fn resolution_presets_match_documented_dimensions() {
        let expected = [
            (256, 144, "144p"),
            (426, 240, "240p"),
            (640, 360, "360p"),
            (854, 480, "480p (SD)"),
            (1280, 720, "720p (HD)"),
            (1920, 1080, "1080p (Full HD/FHD)"),
            (2560, 1440, "1440p (2K/QHD)"),
            (3840, 2160, "2160p (4K/UHD)"),
            (7680, 4320, "4320p (8K/UHD)"),
        ];
        assert_eq!(RESOLUTION_PRESETS.len(), expected.len());
        for (preset, (width, height, label)) in RESOLUTION_PRESETS.iter().zip(expected) {
            assert_eq!((preset.width, preset.height, preset.label), (width, height, label));
            assert_eq!(resolution_for_width(width), Some(*preset));
        }
        assert_eq!(resolution_for_width(960), None);
    }

    #[test]
    fn resolution_labels_show_preset_name_and_pixel_dimensions() {
        assert_eq!(resolution_label(&TR_EN, 720), "Resolution");
        assert_eq!(resolution_value(720), "720 px");
        assert_eq!(resolution_label(&TR_EN, 1280), "Resolution · 720p (HD)");
        assert_eq!(resolution_value(1280), "1280×720");
        assert_eq!(resolution_label(&TR_EN, 1920), "Resolution · 1080p (Full HD/FHD)");
        assert_eq!(resolution_value(1920), "1920×1080");
        assert_eq!(resolution_label(&TR_EN, 2560), "Resolution · 1440p (2K/QHD)");
        assert_eq!(resolution_label(&TR_EN, 3840), "Resolution · 2160p (4K/UHD)");
        assert_eq!(resolution_label(&TR_EN, 256), "Resolution · 144p");
        assert_eq!(resolution_value(256), "256×144");
        assert_eq!(resolution_label(&TR_EN, 7680), "Resolution · 4320p (8K/UHD)");
        assert_eq!(resolution_value(7680), "7680×4320");
        assert_eq!(resolution_label(&TR_AR, 1920), "الدقة · 1080p (Full HD/FHD)");
        assert_eq!(resolution_value(1920), "1920×1080");
        assert_eq!(resolution_label(&TR_AR, 720), "الدقة");
        assert_eq!(resolution_value(720), "720 px");
    }

    #[test]
    fn fps_steps_by_whole_numbers_within_bounds() {
        assert_eq!(step_fps(10.0, StepDir::Up), 11.0);
        assert_eq!(step_fps(10.0, StepDir::Down), 9.0);
        assert_eq!(step_fps(7.5, StepDir::Up), 8.0);
        assert_eq!(step_fps(7.5, StepDir::Down), 7.0);
        assert_eq!(step_fps(20.0, StepDir::Up), 20.0);
        assert_eq!(step_fps(1.0, StepDir::Down), 1.0);
        assert_eq!(step_fps(f64::NAN, StepDir::Up), 11.0);
        assert_eq!(format_fps(10.0), "10");
        assert_eq!(format_fps(7.5), "7.5");
    }

    #[test]
    fn system_language_detection_uses_primary_language_id() {
        assert_eq!(Lang::from_langid(0x0401), Lang::Ar); // ar-SA
        assert_eq!(Lang::from_langid(0x0801), Lang::Ar); // ar-IQ
        assert_eq!(Lang::from_langid(0xC001), Lang::Ar); // ar-EG
        assert_eq!(Lang::from_langid(0x0409), Lang::En); // en-US
        assert_eq!(Lang::from_langid(0x0809), Lang::En); // en-GB
        assert_eq!(Lang::from_langid(0x0407), Lang::En); // de-DE
        assert_eq!(Lang::from_langid(0), Lang::En);
    }

    #[test]
    fn saved_language_overrides_only_when_valid() {
        assert_eq!(Lang::from_setting(Some("ar"), Lang::En), Lang::Ar);
        assert_eq!(Lang::from_setting(Some("en"), Lang::Ar), Lang::En);
        assert_eq!(Lang::from_setting(Some(" AR "), Lang::En), Lang::Ar);
        assert_eq!(Lang::from_setting(Some("English"), Lang::Ar), Lang::En);
        assert_eq!(Lang::from_setting(None, Lang::Ar), Lang::Ar);
        assert_eq!(Lang::from_setting(Some("system"), Lang::Ar), Lang::Ar);
        assert_eq!(Lang::from_setting(Some("fr"), Lang::En), Lang::En);
        assert_eq!(Lang::Ar.toggled(), Lang::En);
        assert_eq!(Lang::En.toggled(), Lang::Ar);
        assert_eq!(Lang::Ar.id(), "ar");
        assert_eq!(Lang::En.id(), "en");
        assert!(Lang::Ar.is_rtl());
        assert!(!Lang::En.is_rtl());
        // The header button always names the language it switches to.
        assert_eq!(Lang::Ar.tr().switch_label, "English");
        assert_eq!(Lang::En.tr().switch_label, "العربية");
    }

    #[test]
    fn translations_cover_both_languages() {
        fn has_arabic(s: &str) -> bool {
            s.chars().any(|c| ('\u{0600}'..='\u{06FF}').contains(&c))
        }
        let ar = Lang::Ar.tr();
        let en = Lang::En.tr();
        let ar_fields = [
            ar.title, ar.pin_label, ar.copy, ar.copied, ar.change_pin,
            ar.pin_hint_copy, ar.pin_hint_hidden, ar.addr_title, ar.no_lan,
            ar.theme_title, ar.settings_title, ar.settings_note, ar.saved, ar.save_failed, ar.quality,
            ar.resolution,
            ar.fps, ar.status_none, ar.status_one, ar.note_normal,
            ar.note_dry_run, ar.close_title, ar.close_text, ar.dlg_caption, ar.dlg_title,
            ar.dlg_desc, ar.dlg_random, ar.dlg_save, ar.dlg_cancel, ar.dlg_new_code,
            ar.dlg_invalid, ar.update_title, ar.update_idle, ar.update_btn, ar.update_busy,
            ar.update_checking, ar.update_blocked, ar.startup_title, ar.startup_hint_on,
            ar.startup_hint_off, ar.startup_turn_on, ar.startup_turn_off,
            ar.online_title, ar.online_blocked, ar.online_hint_blocked,
            ar.network_title, ar.network_value_local, ar.network_value_online,
            ar.network_value_online_offline, ar.network_hint_local,
            ar.network_hint_online_linked, ar.network_hint_online_waiting,
            ar.network_hint_online_connecting, ar.network_block_btn, ar.network_allow_btn,
            ar.pill_local, ar.pill_online, ar.pill_allowed,
        ];
        for field in ar_fields {
            assert!(has_arabic(field), "Arabic table field is not Arabic: {field:?}");
        }
        let en_fields = [
            en.title, en.pin_label, en.copy, en.copied, en.change_pin,
            en.pin_hint_copy, en.pin_hint_hidden, en.addr_title, en.no_lan,
            en.theme_title, en.settings_title, en.settings_note, en.saved, en.save_failed, en.quality,
            en.resolution,
            en.fps, en.status_none, en.status_one, en.note_normal,
            en.note_dry_run, en.close_title, en.close_text, en.dlg_caption, en.dlg_title,
            en.dlg_desc, en.dlg_random, en.dlg_save, en.dlg_cancel, en.dlg_new_code,
            en.dlg_invalid, en.update_title, en.update_idle, en.update_btn, en.update_busy,
            en.update_checking, en.update_blocked, en.startup_title, en.startup_hint_on,
            en.startup_hint_off, en.startup_turn_on, en.startup_turn_off,
            en.online_title, en.online_blocked, en.online_hint_blocked,
            en.network_title, en.network_value_local, en.network_value_online,
            en.network_value_online_offline, en.network_hint_local,
            en.network_hint_online_linked, en.network_hint_online_waiting,
            en.network_hint_online_connecting, en.network_block_btn, en.network_allow_btn,
            en.pill_local, en.pill_online, en.pill_allowed,
        ];
        for field in en_fields {
            assert!(!has_arabic(field), "English table field contains Arabic: {field:?}");
            assert!(field.chars().any(|c| c.is_ascii_alphabetic()), "empty English field");
        }
        for lang in [Lang::Ar, Lang::En] {
            assert_eq!(status_text(lang, 0), lang.tr().status_none);
            assert_eq!(status_text(lang, 1), lang.tr().status_one);
            let three = status_text(lang, 3);
            assert!(three.contains('3'));
            assert_eq!(has_arabic(&three), lang == Lang::Ar);
            assert!(pin_save_error(lang, "disk full").contains("disk full"));
            let startup_err = startup_error(lang, "access denied");
            assert!(startup_err.contains("access denied"));
            assert_eq!(has_arabic(&startup_err), lang == Lang::Ar);
            let bind = bind_error(lang, "0.0.0.0", 8765, "address in use");
            assert!(bind.contains("0.0.0.0:8765") && bind.contains("address in use"));
            assert_eq!(has_arabic(&bind), lang == Lang::Ar);
            let listen = listener_error(lang, "boom");
            assert!(listen.contains("boom"));
            assert_eq!(has_arabic(&listen), lang == Lang::Ar);

            // Update card wording exists in both languages and keeps the
            // version/percent/error details from the shared update state.
            let th = themes::default_theme();
            let idle = update_text(lang, &UpdateState::Idle, th);
            assert_eq!(idle.0, lang.tr().update_idle);
            assert_eq!(has_arabic(&idle.0), lang == Lang::Ar);
            let checking = update_text(lang, &UpdateState::Checking, th);
            assert_eq!(checking.0, lang.tr().update_checking);
            let current = update_text(lang, &UpdateState::UpToDate { version: "1.3.0".into() }, th);
            assert!(current.0.contains("1.3.0"));
            assert_eq!(current.1, th.green);
            let downloading = update_text(
                lang,
                &UpdateState::Downloading { version: "1.4.0".into(), percent: 42 },
                th,
            );
            assert!(downloading.0.contains("1.4.0") && downloading.0.contains("42%"));
            assert_eq!(downloading.1, th.accent);
            let installing =
                update_text(lang, &UpdateState::Installing { version: "1.4.0".into() }, th);
            assert!(installing.0.contains("1.4.0"));
            let restarting =
                update_text(lang, &UpdateState::Restarting { version: "1.4.0".into() }, th);
            assert!(restarting.0.contains("1.4.0"));
            let failed = update_text(
                lang,
                &UpdateState::Failed { message: "checksum mismatch".into() },
                th,
            );
            assert!(failed.0.contains("checksum mismatch"));
            assert_eq!(failed.1, th.red);
            for text in [&idle.0, &checking.0, &current.0, &downloading.0, &installing.0, &restarting.0, &failed.0] {
                assert_eq!(has_arabic(text), lang == Lang::Ar, "unexpected language: {text}");
            }
        }
    }

    #[test]
    fn update_button_is_disabled_only_while_an_update_is_running() {
        assert!(!UpdateState::Idle.is_busy());
        assert!(UpdateState::Checking.is_busy());
        assert!(UpdateState::Downloading { version: "1.4.0".into(), percent: 0 }.is_busy());
        assert!(UpdateState::Installing { version: "1.4.0".into() }.is_busy());
        assert!(UpdateState::Restarting { version: "1.4.0".into() }.is_busy());
        assert!(!UpdateState::UpToDate { version: "1.3.0".into() }.is_busy());
        assert!(!UpdateState::Failed { message: "x".into() }.is_busy());
    }

    #[test]
    fn qr_payload_encodes_url_and_optional_pin() {
        assert_eq!(
            qr_payload("http://192.168.1.10:8765", Some("482913")),
            "pcremote://connect?url=http%3A%2F%2F192.168.1.10%3A8765&pin=482913"
        );
        assert_eq!(
            qr_payload("http://192.168.1.10:8765", None),
            "pcremote://connect?url=http%3A%2F%2F192.168.1.10%3A8765"
        );
        assert_eq!(
            qr_payload("https://pc.example.test:8765", Some("")),
            "pcremote://connect?url=https%3A%2F%2Fpc.example.test%3A8765"
        );
    }

    #[test]
    fn qr_code_encodes_payload() {
        let payload = qr_payload("http://192.168.1.10:8765", Some("482913"));
        let code = QrCode::new(payload.as_bytes()).expect("payload must fit in a QR code");
        assert!(code.width() >= 21);
        assert_eq!(code.to_colors().len(), code.width() * code.width());
    }

    #[test]
    fn localhost_rows_do_not_offer_qr() {
        let entries = vec![AddrEntry::Url {
            url: "http://127.0.0.1:8765".to_string(),
            lan: false,
        }];
        let layout = Layout::compute(1.0, &entries, Lang::Ar, themes::default_theme());
        assert!(layout.rows[0].copy.is_some());
        assert!(layout.rows[0].qr.is_none());
        let hits = build_hits(&layout, &entries);
        assert!(!hits.iter().any(|h| matches!(h.action, HitAction::ShowQr(_))));
    }

    #[test]
    fn english_layout_mirrors_arabic_and_keeps_hits_valid() {
        let entries = vec![
            AddrEntry::Url { url: "http://192.168.1.10:8765".to_string(), lan: true },
            AddrEntry::NoLan,
        ];
        let th = themes::default_theme();
        let ar = Layout::compute(1.0, &entries, Lang::Ar, th);
        let en = Layout::compute(1.0, &entries, Lang::En, th);
        assert_eq!(ar.client_w, 580);
        assert_eq!(en.client_w, 580);
        assert_eq!(ar.client_h, en.client_h);
        let w = 580;
        for (a, e) in [
            (ar.theme_card, en.theme_card),
            (ar.theme_title, en.theme_title),
            (ar.theme_name, en.theme_name),
            (ar.pin_card, en.pin_card),
            (ar.addr_card, en.addr_card),
            (ar.settings_card, en.settings_card),
            (ar.startup_card, en.startup_card),
            (ar.startup_title, en.startup_title),
            (ar.startup_hint, en.startup_hint),
            (ar.startup_btn, en.startup_btn),
            (ar.status_card, en.status_card),
            (ar.status_pill, en.status_pill),
            (ar.lang_btn, en.lang_btn),
            (ar.title, en.title),
            (ar.pin_label, en.pin_label),
            (ar.pin_value, en.pin_value),
            (ar.btn_copy_pin, en.btn_copy_pin),
            (ar.btn_change_pin, en.btn_change_pin),
            (ar.pin_hint, en.pin_hint),
            (ar.addr_title, en.addr_title),
            (ar.settings_title, en.settings_title),
            (ar.settings_note, en.settings_note),
            (ar.status_text, en.status_text),
            (ar.status_note, en.status_note),
            (ar.network_card, en.network_card),
            (ar.network_title, en.network_title),
            (ar.network_value, en.network_value),
            (ar.network_hint, en.network_hint),
            (ar.network_btn, en.network_btn),
            (ar.online_card, en.online_card),
            (ar.online_title, en.online_title),
            (ar.online_value, en.online_value),
            (ar.online_hint, en.online_hint),
            (ar.update_card, en.update_card),
            (ar.update_title, en.update_title),
            (ar.update_value, en.update_value),
            (ar.update_btn, en.update_btn),
            (ar.rows[0].row, en.rows[0].row),
            (ar.rows[0].copy.unwrap(), en.rows[0].copy.unwrap()),
            (ar.rows[0].qr.unwrap(), en.rows[0].qr.unwrap()),
        ] {
            assert_eq!(e, mirror_rect(a, w), "rectangle was not mirrored for English");
        }
        for (a, e) in ar.theme_swatches.iter().zip(&en.theme_swatches) {
            assert_eq!(*e, mirror_rect(*a, w));
        }
        for i in 0..3 {
            assert_eq!(en.settings[i].minus, mirror_rect(ar.settings[i].minus, w));
            assert_eq!(en.settings[i].plus, mirror_rect(ar.settings[i].plus, w));
            assert_eq!(en.settings[i].label, mirror_rect(ar.settings[i].label, w));
            assert_eq!(en.settings[i].value, mirror_rect(ar.settings[i].value, w));
        }
        assert_eq!(en.status_dot.0, w - ar.status_dot.0);
        assert_eq!(en.network_dot.0, w - ar.network_dot.0);
        assert_eq!(en.network_dot.1, ar.network_dot.1);
        // The Local-only switch sits on the reading-start side: left in Arabic, right in English.
        assert!(ar.network_btn.right <= w / 2);
        assert!(en.network_btn.left >= w / 2);
        // The copy-PIN button is on the left in Arabic and on the right in English.
        assert!(ar.btn_copy_pin.right <= w / 2);
        assert!(en.btn_copy_pin.left >= w / 2);
        // Status pill and language button sit on the right in English.
        assert!(en.status_pill.left >= w / 2);
        assert!(en.lang_btn.right <= en.status_pill.left);
        // Settings keep the same column order (quality, resolution, fps), just mirrored.
        assert!(ar.settings[0].minus.left > ar.settings[2].minus.left);
        assert!(en.settings[0].minus.left < en.settings[2].minus.left);
        // The resolution column gets extra width for its label/dimensions.
        for layout in [&ar, &en] {
            let width = |i: usize| {
                let c = layout.settings[i];
                c.plus.right.max(c.minus.right) - c.plus.left.min(c.minus.left)
            };
            assert!(width(1) > width(0));
            assert_eq!(width(0), width(2));
        }
        // The update button sits on the reading-end side: left in Arabic, right in English.
        assert!(ar.update_btn.right <= w / 2);
        assert!(en.update_btn.left >= w / 2);
        assert!(ar.update_value.left > ar.update_btn.right);
        assert!(en.update_value.right < en.update_btn.left);
        // Same for the Start with Windows toggle, with its text on the other side.
        assert!(ar.startup_btn.right <= w / 2);
        assert!(en.startup_btn.left >= w / 2);
        assert!(ar.startup_title.left > ar.startup_btn.right);
        assert!(en.startup_title.right < en.startup_btn.left);

        for lang in [Lang::Ar, Lang::En] {
            let layout = Layout::compute(1.0, &entries, lang, th);
            let hits = build_hits(&layout, &entries);
            assert!(hits
                .iter()
                .any(|h| h.action == HitAction::Language && h.rect == layout.lang_btn));
            assert!(hits
                .iter()
                .any(|h| h.action == HitAction::Update && h.rect == layout.update_btn));
            assert!(hits
                .iter()
                .any(|h| h.action == HitAction::Startup && h.rect == layout.startup_btn));
            assert!(hits
                .iter()
                .any(|h| h.action == HitAction::LocalOnly && h.rect == layout.network_btn));
            assert_eq!(hits.iter().filter(|h| matches!(h.action, HitAction::CopyUrl(_))).count(), 1);
            assert_eq!(hits.iter().filter(|h| matches!(h.action, HitAction::ShowQr(_))).count(), 1);
            assert!(hits.iter().any(|h| {
                h.action == HitAction::ShowQr(0) && h.rect == layout.rows[0].qr.unwrap()
            }));
            for (i, swatch) in layout.theme_swatches.iter().enumerate() {
                assert!(hits.iter().any(|h| h.action == HitAction::Theme(i) && h.rect == *swatch));
            }
            assert_eq!(hits.len(), 14 + themes::THEMES.len());
            for hit in &hits {
                assert!(
                    hit.rect.left >= 0
                        && hit.rect.top >= 0
                        && hit.rect.right <= layout.client_w
                        && hit.rect.bottom <= layout.client_h,
                    "hit outside window: {:?} {:?}",
                    hit.action,
                    hit.rect
                );
            }
            for (i, a) in hits.iter().enumerate() {
                for b in &hits[i + 1..] {
                    let overlap = a.rect.left < b.rect.right
                        && b.rect.left < a.rect.right
                        && a.rect.top < b.rect.bottom
                        && b.rect.top < a.rect.bottom;
                    assert!(!overlap, "overlapping hits: {:?} and {:?}", a.action, b.action);
                }
            }
        }
    }

    #[test]
    fn layout_stretches_centres_and_scrolls_with_window_size() {
        let entries = vec![
            AddrEntry::Url { url: "http://192.168.1.10:8765".to_string(), lan: true },
            AddrEntry::NoLan,
        ];
        let th = themes::default_theme();
        // Wide window: the content column is capped at 840 and centred.
        let wide = Layout::compute_in(1.0, &entries, Lang::Ar, th, 1400, 0);
        assert_eq!(wide.client_w, 840);
        assert_eq!(wide.pin_card.left, 24 + (1400 - 840) / 2);
        assert_eq!(wide.pin_card.right, 1400 - 24 - (1400 - 840) / 2);

        // Normal window: content fills the width with 24px margins.
        let mid = Layout::compute_in(1.0, &entries, Lang::Ar, th, 600, 0);
        assert_eq!(mid.client_w, 600);
        assert_eq!(mid.pin_card.left, 24);
        assert_eq!(mid.pin_card.right, 576);

        // Narrower than the minimum column: kept at the 480 logical px width.
        let narrow = Layout::compute_in(1.0, &entries, Lang::Ar, th, 400, 0);
        assert_eq!(narrow.client_w, 480);
        assert_eq!(narrow.pin_card.left, 24);
        assert_eq!(narrow.pin_card.right, 456);
        // Even at the narrowest layout the pixel dimensions (e.g. 1920×1080)
        // have a wide enough value box.
        let resolution_value_w =
            narrow.settings[1].value.right - narrow.settings[1].value.left;
        assert!(resolution_value_w >= 88, "resolution value too narrow: {resolution_value_w}");

        // Scrolling shifts every row and status dot up, keeping virtual height.
        let top = Layout::compute_in(1.0, &entries, Lang::Ar, th, 600, 0);
        let scrolled = Layout::compute_in(1.0, &entries, Lang::Ar, th, 600, 120);
        assert_eq!(scrolled.client_h, top.client_h);
        assert_eq!(scrolled.online_card.top, top.online_card.top - 120);
        assert_eq!(scrolled.online_hint.bottom, top.online_hint.bottom - 120);
        assert_eq!(scrolled.online_dot.1, top.online_dot.1 - 120);
        assert_eq!(scrolled.network_dot.1, top.network_dot.1 - 120);
        assert_eq!(scrolled.network_btn.top, top.network_btn.top - 120);
        assert_eq!(scrolled.status_dot.1, top.status_dot.1 - 120);
        assert_eq!(scrolled.startup_card.top, top.startup_card.top - 120);
        assert_eq!(scrolled.startup_btn.top, top.startup_btn.top - 120);
        assert_eq!(top.status_card.top, top.startup_card.bottom + 14);
        assert_eq!(top.network_card.top, top.status_card.bottom + 14);
        assert_eq!(top.online_card.top, top.network_card.bottom + 14);
        assert_eq!(scrolled.update_card.top, top.update_card.top - 120);
        assert_eq!(scrolled.update_btn.top, top.update_btn.top - 120);
        assert_eq!(top.update_card.top, top.online_card.bottom + 14);
        assert_eq!(top.client_h, top.update_card.bottom + 24);
        assert_eq!(scrolled.rows[0].row.top, top.rows[0].row.top - 120);
        assert!(top.client_h > 300, "content should need scrolling in a 300px tall window");

        // English in a wide window mirrors inside the centred column.
        let en_wide = Layout::compute_in(1.0, &entries, Lang::En, th, 1400, 0);
        let en_ref = Layout::compute_in(1.0, &entries, Lang::En, th, 840, 0);
        let offset = (1400 - 840) / 2;
        assert_eq!(en_wide.status_pill.left, en_ref.status_pill.left + offset);
        assert_eq!(en_wide.status_pill.right, en_ref.status_pill.right + offset);
        assert_eq!(en_wide.online_dot, (en_ref.online_dot.0 + offset, en_ref.online_dot.1, en_ref.online_dot.2));

        // Hit regions of the wide layout stay inside the centred column.
        for hit in build_hits(&wide, &entries) {
            assert!(hit.rect.left >= 24 + offset && hit.rect.right <= 1400 - 24 - offset);
        }
    }

    #[test]
    fn theme_registry_resolves_ids_and_falls_back_to_obsidian() {
        assert_eq!(themes::THEMES.len(), 10);
        assert_eq!(themes::default_theme().id, "obsidian");
        assert_eq!(themes::resolve(None).id, "obsidian");
        assert_eq!(themes::resolve(Some("")).id, "obsidian");
        assert_eq!(themes::resolve(Some("no-such-theme")).id, "obsidian");
        assert_eq!(themes::resolve(Some(" MATRIX ")).id, "matrix");
        assert_eq!(themes::resolve(Some("Win95")).id, "win95");
        let mut ids: Vec<&str> = themes::THEMES.iter().map(|theme| theme.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), themes::THEMES.len(), "theme ids must be unique");
        for theme in &themes::THEMES {
            assert!(!theme.name.is_empty());
            assert!(!theme.name_ar.is_empty());
            assert!(
                theme.name_ar.chars().any(|c| ('\u{0600}'..='\u{06FF}').contains(&c)),
                "Arabic theme name missing Arabic text: {}",
                theme.name_ar
            );
            assert!(theme.stroke_w > 0.0);
            assert!(theme.radius_card >= 0);
            assert!(theme.radius_soft >= 0);
            assert!(theme.radius_button >= 0);
            assert!(theme.radius_chip >= 0);
            assert!(theme.radius_value >= 0);
            assert_ne!(theme.text, theme.bg);
            assert_ne!(theme.text, theme.card);
            assert_ne!(theme.muted, theme.text);
            assert_ne!(theme.accent, theme.bg);
        }
        let light: Vec<&str> =
            themes::THEMES.iter().filter(|theme| theme.light).map(|theme| theme.id).collect();
        assert_eq!(light, vec!["win95"]);
        assert_eq!(theme_label(themes::resolve(Some("win95")), Lang::En), "Windows 95");
        assert_eq!(theme_label(themes::resolve(Some("win95")), Lang::Ar), "ويندوز 95");
    }

    #[test]
    fn theme_controls_corner_radii_strokes_and_swatch_hits() {
        let entries = vec![AddrEntry::NoLan];
        let obsidian = themes::resolve(Some("obsidian"));
        let win95 = themes::resolve(Some("win95"));
        let dos = themes::resolve(Some("dos"));
        let ar = Layout::compute(1.0, &entries, Lang::Ar, obsidian);
        let win = Layout::compute(1.0, &entries, Lang::Ar, win95);
        assert_eq!(ar.radius_lg, obsidian.radius_card);
        assert_eq!(ar.radius_md, obsidian.radius_soft);
        assert_eq!(ar.radius_sm, obsidian.radius_button);
        assert_eq!(ar.radius_chip, obsidian.radius_chip);
        assert_eq!(ar.radius_value, obsidian.radius_value);
        assert_eq!(win.radius_lg, win95.radius_card);
        assert_eq!(win.radius_md, win95.radius_soft);
        assert_eq!(win.radius_sm, win95.radius_button);
        assert_eq!(win.radius_chip, win95.radius_chip);
        assert_eq!(win.radius_value, win95.radius_value);
        for layout in [&ar, &win] {
            assert_eq!(layout.theme_swatches.len(), themes::THEMES.len());
            for swatch in &layout.theme_swatches {
                assert!(swatch.left >= layout.theme_card.left + 12);
                assert!(swatch.right <= layout.theme_card.right - 12);
                assert!(swatch.top >= layout.theme_card.top + 36);
                assert!(swatch.bottom <= layout.theme_card.bottom);
            }
            for pair in layout.theme_swatches.windows(2) {
                let disjoint = pair[0].right <= pair[1].left || pair[1].right <= pair[0].left;
                assert!(disjoint, "theme swatches must not overlap");
            }
            assert!(layout.theme_card.bottom < layout.pin_card.top);
        }
        // Swatches follow reading order: first on the right in Arabic, left in English.
        assert!(ar.theme_swatches[0].left > ar.theme_swatches[9].left);
        let en = Layout::compute(1.0, &entries, Lang::En, win95);
        assert!(en.theme_swatches[0].left < en.theme_swatches[9].left);
        // Stroke width follows the theme (DOS uses 2 logical px, Obsidian 1).
        assert_eq!(stroke_px(obsidian, 1.0), 1);
        assert_eq!(stroke_px(dos, 1.0), 2);
        assert_eq!(stroke_px(dos, 1.5), 3);
        // Every theme keeps the stream quality columns readable at the default width.
        for theme in &themes::THEMES {
            let layout = Layout::compute(1.0, &entries, Lang::En, theme);
            let hits = build_hits(&layout, &entries);
            assert_eq!(
                hits.iter().filter(|hit| matches!(hit.action, HitAction::Theme(_))).count(),
                themes::THEMES.len()
            );
            assert!(layout.client_h > layout.theme_card.bottom);
        }
    }
}
