//! Per-theme native GDI chrome for the agent window.
//!
//! Every theme paints its own cards, rows, pills and buttons so the desktop
//! window matches the Android app and the reference mock-ups instead of only
//! swapping a palette. Drawing stays pure Win32 GDI (no extra UI framework).

use windows::Win32::Foundation::{COLORREF, POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    CreatePen, CreateSolidBrush, DeleteObject, Ellipse, GetStockObject, HGDIOBJ, IntersectClipRect,
    LineTo, MoveToEx, NULL_BRUSH, Polygon, Polyline, RestoreDC, RoundRect, SaveDC, SelectObject,
    PS_SOLID, HDC,
};

use crate::themes::Theme;

pub fn mix(a: COLORREF, b: COLORREF, t: f32) -> COLORREF {
    let t = t.clamp(0.0, 1.0);
    let mix_ch = |shift: u32| -> u32 {
        let ca = ((a.0 >> shift) & 0xFF) as f32;
        let cb = ((b.0 >> shift) & 0xFF) as f32;
        (ca + (cb - ca) * t).round().clamp(0.0, 255.0) as u32
    };
    COLORREF(mix_ch(0) | (mix_ch(8) << 8) | (mix_ch(16) << 16))
}

const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    COLORREF((r as u32) | ((g as u32) << 8) | ((b as u32) << 16))
}

const WHITE: COLORREF = rgb(255, 255, 255);
const BLACK: COLORREF = rgb(0, 0, 0);

fn r(l: i32, t: i32, rr: i32, b: i32) -> RECT {
    RECT { left: l, top: t, right: rr, bottom: b }
}

fn inset(rc: &RECT, dx: i32, dy: i32) -> RECT {
    r(rc.left + dx, rc.top + dy, rc.right - dx, rc.bottom - dy)
}

fn px(k: f32, v: f32) -> i32 {
    (v * k).round().max(1.0) as i32
}

fn pen_for(th: &Theme, k: f32) -> i32 {
    ((th.stroke_w * k).round() as i32).max(1)
}

unsafe fn fill_rect(hdc: HDC, rc: &RECT, color: COLORREF) {
    if rc.right <= rc.left || rc.bottom <= rc.top {
        return;
    }
    let brush = CreateSolidBrush(color);
    let _ = windows::Win32::Graphics::Gdi::FillRect(hdc, rc, brush);
    let _ = DeleteObject(HGDIOBJ(brush.0));
}

unsafe fn hline(hdc: HDC, x1: i32, x2: i32, y: i32, color: COLORREF, w: i32) {
    fill_rect(hdc, &r(x1, y, x2, y + w.max(1)), color);
}

unsafe fn vline(hdc: HDC, x: i32, y1: i32, y2: i32, color: COLORREF, w: i32) {
    fill_rect(hdc, &r(x, y1, x + w.max(1), y2), color);
}

unsafe fn line(hdc: HDC, x1: i32, y1: i32, x2: i32, y2: i32, color: COLORREF, w: i32) {
    let pen = CreatePen(PS_SOLID, w.max(1), color);
    let old = SelectObject(hdc, HGDIOBJ(pen.0));
    let _ = MoveToEx(hdc, x1, y1, None);
    let _ = LineTo(hdc, x2, y2);
    SelectObject(hdc, old);
    let _ = DeleteObject(HGDIOBJ(pen.0));
}

unsafe fn fill_circle(hdc: HDC, cx: i32, cy: i32, rad: i32, color: COLORREF) {
    if rad <= 0 {
        return;
    }
    let brush = CreateSolidBrush(color);
    let pen = CreatePen(PS_SOLID, 1, color);
    let ob = SelectObject(hdc, HGDIOBJ(brush.0));
    let op = SelectObject(hdc, HGDIOBJ(pen.0));
    let _ = Ellipse(hdc, cx - rad, cy - rad, cx + rad, cy + rad);
    SelectObject(hdc, ob);
    SelectObject(hdc, op);
    let _ = DeleteObject(HGDIOBJ(brush.0));
    let _ = DeleteObject(HGDIOBJ(pen.0));
}

unsafe fn round_box(
    hdc: HDC,
    rc: &RECT,
    radius: i32,
    fill: COLORREF,
    border: COLORREF,
    border_w: i32,
) {
    if rc.right <= rc.left || rc.bottom <= rc.top {
        return;
    }
    let brush = CreateSolidBrush(fill);
    let pen = CreatePen(PS_SOLID, border_w.max(1), border);
    let ob = SelectObject(hdc, HGDIOBJ(brush.0));
    let op = SelectObject(hdc, HGDIOBJ(pen.0));
    let rad = radius.max(0).min((rc.right - rc.left) / 2).min((rc.bottom - rc.top) / 2);
    let _ = RoundRect(hdc, rc.left, rc.top, rc.right, rc.bottom, rad * 2, rad * 2);
    SelectObject(hdc, ob);
    SelectObject(hdc, op);
    let _ = DeleteObject(HGDIOBJ(brush.0));
    let _ = DeleteObject(HGDIOBJ(pen.0));
}

unsafe fn round_stroke(hdc: HDC, rc: &RECT, radius: i32, color: COLORREF, width: i32) {
    if rc.right <= rc.left || rc.bottom <= rc.top {
        return;
    }
    let pen = CreatePen(PS_SOLID, width.max(1), color);
    let null_brush = GetStockObject(NULL_BRUSH);
    let ob = SelectObject(hdc, null_brush);
    let op = SelectObject(hdc, HGDIOBJ(pen.0));
    let rad = radius.max(0).min((rc.right - rc.left) / 2).min((rc.bottom - rc.top) / 2);
    let _ = RoundRect(hdc, rc.left, rc.top, rc.right, rc.bottom, rad * 2, rad * 2);
    SelectObject(hdc, ob);
    SelectObject(hdc, op);
    let _ = DeleteObject(HGDIOBJ(pen.0));
}

/// Filled rounded rectangle with a vertical gradient (drawn as 1px strips so
/// no GDI+ dependency is introduced).
unsafe fn round_gradient(hdc: HDC, rc: &RECT, radius: i32, top: COLORREF, bottom: COLORREF) {
    let w = rc.right - rc.left;
    let h = rc.bottom - rc.top;
    if w <= 0 || h <= 0 {
        return;
    }
    let rad = radius.max(0).min(w / 2).min(h / 2);
    let rf = rad as f32;
    for dy in 0..h {
        let edge = if dy < rad {
            Some((rad - dy) as f32)
        } else if h - 1 - dy < rad {
            Some((rad - (h - 1 - dy)) as f32)
        } else {
            None
        };
        let cut = match edge {
            Some(d) if rf > 0.0 => (rf - (rf * rf - d * d).max(0.0).sqrt()).round() as i32,
            _ => 0,
        };
        let t = dy as f32 / (h.max(2) - 1) as f32;
        let color = mix(top, bottom, t);
        fill_rect(hdc, &r(rc.left + cut, rc.top + dy, rc.right - cut, rc.top + dy + 1), color);
    }
}

fn chamfer_points(rc: &RECT, cut: i32, tl: bool, tr: bool, br: bool, bl: bool) -> Vec<POINT> {
    let c = cut.max(0).min((rc.right - rc.left) / 2).min((rc.bottom - rc.top) / 2);
    let (l, t, rr, b) = (rc.left, rc.top, rc.right, rc.bottom);
    let mut pts = Vec::with_capacity(8);
    let push = |pts: &mut Vec<POINT>, x: i32, y: i32| pts.push(POINT { x, y });
    if tl {
        push(&mut pts, l + c, t);
    } else {
        push(&mut pts, l, t);
    }
    if tr {
        push(&mut pts, rr - c, t);
        push(&mut pts, rr, t + c);
    } else {
        push(&mut pts, rr, t);
    }
    if br {
        push(&mut pts, rr, b - c);
        push(&mut pts, rr - c, b);
    } else {
        push(&mut pts, rr, b);
    }
    if bl {
        push(&mut pts, l + c, b);
        push(&mut pts, l, b - c);
    } else {
        push(&mut pts, l, b);
    }
    if tl {
        push(&mut pts, l, t + c);
    }
    pts
}

unsafe fn poly_fill_stroke(
    hdc: HDC,
    pts: &[POINT],
    fill: COLORREF,
    border: COLORREF,
    border_w: i32,
) {
    if pts.len() < 3 {
        return;
    }
    let brush = CreateSolidBrush(fill);
    let pen = CreatePen(PS_SOLID, border_w.max(1), border);
    let ob = SelectObject(hdc, HGDIOBJ(brush.0));
    let op = SelectObject(hdc, HGDIOBJ(pen.0));
    let _ = Polygon(hdc, pts);
    SelectObject(hdc, ob);
    SelectObject(hdc, op);
    let _ = DeleteObject(HGDIOBJ(brush.0));
    let _ = DeleteObject(HGDIOBJ(pen.0));
}

unsafe fn poly_stroke(hdc: HDC, pts: &[POINT], color: COLORREF, width: i32) {
    if pts.len() < 3 {
        return;
    }
    let pen = CreatePen(PS_SOLID, width.max(1), color);
    let null_brush = GetStockObject(NULL_BRUSH);
    let ob = SelectObject(hdc, null_brush);
    let op = SelectObject(hdc, HGDIOBJ(pen.0));
    let _ = Polygon(hdc, pts);
    let mut closed = pts.to_vec();
    closed.push(pts[0]);
    let _ = Polyline(hdc, &closed);
    SelectObject(hdc, ob);
    SelectObject(hdc, op);
    let _ = DeleteObject(HGDIOBJ(pen.0));
}

/// Diagonal stripes clipped to a rectangle (hazard bands / corner accents).
unsafe fn stripes(
    hdc: HDC,
    clip: &RECT,
    base: Option<COLORREF>,
    stripe_color: COLORREF,
    step: i32,
    thickness: i32,
) {
    if clip.right <= clip.left || clip.bottom <= clip.top {
        return;
    }
    let saved = SaveDC(hdc);
    let _ = IntersectClipRect(hdc, clip.left, clip.top, clip.right, clip.bottom);
    if let Some(bg) = base {
        fill_rect(hdc, clip, bg);
    }
    let h = clip.bottom - clip.top;
    let step = step.max(3);
    let pen = CreatePen(PS_SOLID, thickness.max(1), stripe_color);
    let old = SelectObject(hdc, HGDIOBJ(pen.0));
    let mut x = clip.left - h;
    while x < clip.right {
        let _ = MoveToEx(hdc, x, clip.bottom, None);
        let _ = LineTo(hdc, x + h, clip.top);
        x += step;
    }
    SelectObject(hdc, old);
    let _ = DeleteObject(HGDIOBJ(pen.0));
    let _ = RestoreDC(hdc, saved);
}

/// Classic 3D bevel used by Windows 95 controls and fields.
unsafe fn bevel(hdc: HDC, rc: &RECT, raised: bool, fill: COLORREF, k: f32) {
    let w = (k.round() as i32).max(1);
    fill_rect(hdc, rc, fill);
    let light = WHITE;
    let shadow = rgb(128, 128, 128);
    let dark = BLACK;
    let inner_light = rgb(223, 223, 223);
    if raised {
        // outer ring
        hline(hdc, rc.left, rc.right, rc.top, light, w);
        vline(hdc, rc.left, rc.top, rc.bottom, light, w);
        hline(hdc, rc.left, rc.right, rc.bottom - w, dark, w);
        vline(hdc, rc.right - w, rc.top, rc.bottom, dark, w);
        // inner ring
        let a = w;
        hline(hdc, rc.left + a, rc.right - a, rc.top + a, inner_light, w);
        vline(hdc, rc.left + a, rc.top + a, rc.bottom - a, inner_light, w);
        hline(hdc, rc.left + a, rc.right - a, rc.bottom - a - w, shadow, w);
        vline(hdc, rc.right - a - w, rc.top + a, rc.bottom - a, shadow, w);
    } else {
        hline(hdc, rc.left, rc.right, rc.top, shadow, w);
        vline(hdc, rc.left, rc.top, rc.bottom, shadow, w);
        hline(hdc, rc.left, rc.right, rc.bottom - w, light, w);
        vline(hdc, rc.right - w, rc.top, rc.bottom, light, w);
        let a = w;
        hline(hdc, rc.left + a, rc.right - a, rc.top + a, dark, w);
        vline(hdc, rc.left + a, rc.top + a, rc.bottom - a, dark, w);
        hline(hdc, rc.left + a, rc.right - a, rc.bottom - a - w, inner_light, w);
        vline(hdc, rc.right - a - w, rc.top + a, rc.bottom - a, inner_light, w);
    }
}

unsafe fn pixel_corners(hdc: HDC, rc: &RECT, color: COLORREF, k: f32) {
    let s = px(k, 2.0);
    let in_ = px(k, 5.0);
    fill_rect(hdc, &r(rc.left + in_, rc.top + in_, rc.left + in_ + s, rc.top + in_ + s), color);
    fill_rect(hdc, &r(rc.right - in_ - s, rc.top + in_, rc.right - in_, rc.top + in_ + s), color);
    fill_rect(hdc, &r(rc.left + in_, rc.bottom - in_ - s, rc.left + in_ + s, rc.bottom - in_), color);
    fill_rect(hdc, &r(rc.right - in_ - s, rc.bottom - in_ - s, rc.right - in_, rc.bottom - in_), color);
}

// --------------------------------------------------------------------- cards

pub unsafe fn card(hdc: HDC, rc: &RECT, radius: i32, th: &Theme, k: f32) {
    let pen = pen_for(th, k);
    match th.id {
        "matrix" => {
            let cut = px(k, 9.0);
            let pts = chamfer_points(rc, cut, true, false, true, false);
            poly_fill_stroke(hdc, &pts, th.card, th.card_border, pen);
            let accent = th.accent;
            let bw = px(k, 2.0).max(2);
            let len = px(k, 22.0).max(10);
            // Corner brackets around the cut top-left and bottom-right corners.
            line(hdc, rc.left + cut, rc.top, rc.left + cut + len, rc.top, accent, bw);
            line(hdc, rc.left, rc.top + cut, rc.left, rc.top + cut + len, accent, bw);
            line(hdc, rc.right - cut, rc.bottom, rc.right - cut - len, rc.bottom, accent, bw);
            line(hdc, rc.right, rc.bottom - cut, rc.right, rc.bottom - cut - len, accent, bw);
            // Small telemetry ticks near the bottom edge.
            let tx = rc.right - px(k, 42.0);
            let ty = rc.bottom - px(k, 8.0);
            for i in 0..3 {
                let x = tx + i * px(k, 7.0);
                fill_rect(hdc, &r(x, ty, x + px(k, 3.0), ty + px(k, 1.0).max(1)), mix(th.card, accent, 0.5));
            }
        }
        "glass" => {
            let top = mix(th.card, WHITE, 0.12);
            let bottom = mix(th.card, BLACK, 0.10);
            round_gradient(hdc, rc, radius, top, bottom);
            let border = mix(th.card_border, WHITE, 0.28);
            round_stroke(hdc, rc, radius, border, pen);
            let inner = inset(rc, px(k, 2.0), px(k, 2.0));
            let iw = inner.right - inner.left;
            if iw > px(k, 24.0) {
                hline(
                    hdc,
                    inner.left + radius.min(iw / 3),
                    inner.right - radius.min(iw / 3),
                    inner.top,
                    mix(top, WHITE, 0.22),
                    1,
                );
            }
        }
        "dos" => {
            fill_rect(hdc, rc, th.card);
            let w = pen.max(px(k, 2.0));
            let white = th.text;
            hline(hdc, rc.left, rc.right, rc.top, white, w);
            hline(hdc, rc.left, rc.right, rc.bottom - w, white, w);
            vline(hdc, rc.left, rc.top, rc.bottom, white, w);
            vline(hdc, rc.right - w, rc.top, rc.bottom, white, w);
            let i = inset(rc, w + px(k, 3.0), w + px(k, 3.0));
            let dim = mix(th.card, th.text, 0.16);
            if i.right > i.left && i.bottom > i.top {
                round_stroke(hdc, &i, 0, dim, 1);
            }
        }
        "pixel" => {
            round_box(hdc, rc, radius, th.card, th.card_border, pen);
            pixel_corners(hdc, rc, mix(th.card, th.text, 0.45), k);
            let s = px(k, 2.0);
            fill_rect(
                hdc,
                &r(rc.left + px(k, 5.0), rc.top + px(k, 5.0), rc.left + px(k, 5.0) + s, rc.top + px(k, 5.0) + s),
                th.accent,
            );
        }
        "tactical" => {
            let cut = px(k, 9.0).max(5);
            let pts = chamfer_points(rc, cut, true, true, true, true);
            let glow = mix(th.card, th.accent, 0.36);
            poly_stroke(hdc, &pts, glow, pen + px(k, 4.0).max(3));
            let border = mix(th.card_border, th.accent, 0.55);
            poly_fill_stroke(hdc, &pts, th.card, border, pen);
            // Bright top-left accent notch and bottom-right state dots.
            fill_rect(hdc, &r(rc.left + cut + px(k, 8.0), rc.top, rc.left + cut + px(k, 58.0), rc.top + px(k, 2.0).max(2)), th.accent);
            let dot = px(k, 2.0).max(2);
            let gap = px(k, 6.0);
            let dy = rc.bottom - px(k, 9.0);
            for i in 0..3 {
                let x = rc.right - px(k, 22.0) - i * gap;
                fill_circle(hdc, x, dy, dot, if i == 0 { th.accent } else { mix(th.card, th.accent, 0.35) });
            }
        }
        "win95" => {
            fill_rect(hdc, rc, th.card);
            let w = (k.round() as i32).max(1);
            let a = inset(rc, w * 2, w * 2);
            let b = inset(rc, w * 3, w * 3);
            let gray = mix(th.card, th.muted, 0.65);
            // Outer etched line: grey on top/left, white on bottom/right.
            hline(hdc, a.left, a.right, a.top, gray, w);
            vline(hdc, a.left, a.top, a.bottom, gray, w);
            hline(hdc, a.left, a.right, a.bottom - w, WHITE, w);
            vline(hdc, a.right - w, a.top, a.bottom, WHITE, w);
            // Inner highlight: white on top/left, grey on bottom/right.
            hline(hdc, b.left, b.right, b.top, WHITE, w);
            vline(hdc, b.left, b.top, b.bottom, WHITE, w);
            hline(hdc, b.left, b.right, b.bottom - w, gray, w);
            vline(hdc, b.right - w, b.top, b.bottom, gray, w);
        }
        "cockpit" => {
            let top = mix(th.card, WHITE, 0.08);
            let bottom = mix(th.card, BLACK, 0.30);
            round_gradient(hdc, rc, radius, top, bottom);
            let steel = mix(th.card_border, th.muted, 0.55);
            round_stroke(hdc, rc, radius, steel, pen.max(2));
            let inner = inset(rc, px(k, 2.0), px(k, 2.0));
            round_stroke(hdc, &inner, (radius - px(k, 2.0)).max(0), mix(th.card, WHITE, 0.16), 1);
            // Capsule rivets at both ends.
            let cy = (rc.top + rc.bottom) / 2;
            let rad = px(k, 2.0).max(2);
            for x in [rc.left + px(k, 9.0), rc.right - px(k, 9.0)] {
                fill_circle(hdc, x, cy, rad, mix(th.card, BLACK, 0.55));
                fill_circle(hdc, x - 1, cy - 1, (rad / 2).max(1), mix(steel, WHITE, 0.4));
            }
        }
        "synthwave" => {
            let pink = th.swatch[2];
            let cyan = th.swatch[3];
            round_gradient(hdc, rc, radius, mix(th.card, pink, 0.14), th.card);
            let glow = mix(th.card, pink, 0.42);
            round_stroke(hdc, rc, radius, glow, pen + px(k, 4.0).max(3));
            round_stroke(hdc, rc, radius, mix(pink, cyan, 0.5), pen);
            let inner = inset(rc, px(k, 3.0), px(k, 3.0));
            round_stroke(hdc, &inner, (radius - px(k, 3.0)).max(0), mix(th.card, cyan, 0.55), 1);
        }
        "cyber" => {
            let cut = px(k, 10.0).max(6);
            let pts = chamfer_points(rc, cut, true, true, true, true);
            let border = mix(th.card_border, th.accent, 0.62);
            poly_fill_stroke(hdc, &pts, th.card, border, pen);
            // Hazard strip tucked into the bottom-right edge.
            let hz = r(
                rc.right - px(k, 68.0),
                rc.bottom - px(k, 13.0),
                rc.right - cut - px(k, 2.0),
                rc.bottom - px(k, 5.0),
            );
            stripes(hdc, &hz, Some(rgb(8, 12, 14)), th.accent, px(k, 7.0), px(k, 3.0));
            // Glitch ticks at the top-right corner.
            let gy = rc.top + px(k, 8.0);
            let gy2 = rc.top + px(k, 13.0);
            fill_rect(
                hdc,
                &r(rc.right - px(k, 26.0), gy, rc.right - px(k, 12.0), gy + px(k, 1.0).max(1)),
                th.accent,
            );
            fill_rect(
                hdc,
                &r(rc.right - px(k, 18.0), gy2, rc.right - px(k, 8.0), gy2 + px(k, 1.0).max(1)),
                mix(th.accent, th.card, 0.4),
            );
        }
        _ => {
            // Obsidian: rounded slate card with a subtle top sheen.
            round_box(hdc, rc, radius, th.card, th.card_border, pen);
            let inner = inset(rc, px(k, 2.0), px(k, 2.0));
            let iw = inner.right - inner.left;
            if iw > px(k, 24.0) {
                let cap = radius.min(iw / 3);
                hline(hdc, inner.left + cap, inner.right - cap, inner.top, mix(th.card, WHITE, 0.06), 1);
            }
        }
    }
}

// ---------------------------------------------------------------------- rows

pub unsafe fn row(hdc: HDC, rc: &RECT, radius: i32, th: &Theme, k: f32) {
    let pen = pen_for(th, k);
    match th.id {
        "matrix" => {
            round_box(hdc, rc, 0, th.row, th.row_border, pen);
            let accent = mix(th.accent, th.row, 0.35);
            let len = px(k, 8.0).max(5);
            let bw = px(k, 1.5).max(1);
            // Left/right corner ticks.
            line(hdc, rc.left, rc.top, rc.left + len, rc.top, accent, bw);
            line(hdc, rc.left, rc.top, rc.left, rc.top + len, accent, bw);
            line(hdc, rc.right, rc.bottom, rc.right - len, rc.bottom, accent, bw);
            line(hdc, rc.right, rc.bottom, rc.right, rc.bottom - len, accent, bw);
        }
        "glass" => {
            round_gradient(hdc, rc, radius, mix(th.row, WHITE, 0.08), th.row);
            round_stroke(hdc, rc, radius, mix(th.row_border, WHITE, 0.22), pen);
        }
        "dos" => {
            fill_rect(hdc, rc, th.row);
            let w = pen.max(px(k, 1.5));
            hline(hdc, rc.left, rc.right, rc.top, th.text, w);
            hline(hdc, rc.left, rc.right, rc.bottom - w, th.text, w);
            vline(hdc, rc.left, rc.top, rc.bottom, th.text, w);
            vline(hdc, rc.right - w, rc.top, rc.bottom, th.text, w);
        }
        "pixel" => {
            round_box(hdc, rc, radius, th.row, th.row_border, pen);
            pixel_corners(hdc, rc, mix(th.row, th.text, 0.35), k);
        }
        "tactical" => {
            let cut = px(k, 5.0);
            let pts = chamfer_points(rc, cut, true, true, true, true);
            let border = mix(th.row_border, th.accent, 0.42);
            poly_fill_stroke(hdc, &pts, th.row, border, pen);
        }
        "win95" => {
            bevel(hdc, rc, false, th.input_bg, k);
        }
        "cockpit" => {
            round_gradient(hdc, rc, radius, mix(th.row, WHITE, 0.07), mix(th.row, BLACK, 0.28));
            round_stroke(hdc, rc, radius, mix(th.row_border, th.muted, 0.5), pen.max(2));
        }
        "synthwave" => {
            let pink = th.swatch[2];
            let cyan = th.swatch[3];
            round_gradient(hdc, rc, radius, mix(th.row, pink, 0.10), th.row);
            round_stroke(hdc, rc, radius, mix(pink, cyan, 0.5), pen);
        }
        "cyber" => {
            let cut = px(k, 5.0);
            let pts = chamfer_points(rc, cut, true, true, true, true);
            poly_fill_stroke(hdc, &pts, th.row, mix(th.row_border, th.accent, 0.32), pen);
            fill_rect(hdc, &r(rc.left, rc.top + cut, rc.left + px(k, 2.0).max(2), rc.bottom - cut), th.accent);
        }
        _ => {
            round_box(hdc, rc, radius, th.row, th.row_border, pen);
        }
    }
}

// ---------------------------------------------------------- fields and values

pub unsafe fn field(hdc: HDC, rc: &RECT, radius: i32, th: &Theme, k: f32, focused: bool) {
    let pen = pen_for(th, k);
    match th.id {
        "matrix" => {
            let border = if focused { th.accent } else { th.row_border };
            round_box(hdc, rc, 0, th.row, border, pen);
            if focused {
                let accent = th.accent;
                let len = px(k, 8.0).max(4);
                let bw = px(k, 2.0).max(2);
                line(hdc, rc.left, rc.top, rc.left + len, rc.top, accent, bw);
                line(hdc, rc.left, rc.top, rc.left, rc.top + len, accent, bw);
                line(hdc, rc.right, rc.bottom, rc.right - len, rc.bottom, accent, bw);
                line(hdc, rc.right, rc.bottom, rc.right, rc.bottom - len, accent, bw);
            }
        }
        "glass" => {
            round_gradient(hdc, rc, radius, mix(th.row, WHITE, 0.06), th.input_bg);
            let border = if focused { th.accent } else { mix(th.row_border, WHITE, 0.16) };
            round_stroke(hdc, rc, radius, border, if focused { pen + 1 } else { pen });
        }
        "dos" => {
            fill_rect(hdc, rc, th.row);
            let w = pen.max(px(k, 2.0));
            let border = if focused { th.accent } else { th.text };
            hline(hdc, rc.left, rc.right, rc.top, border, w);
            hline(hdc, rc.left, rc.right, rc.bottom - w, border, w);
            vline(hdc, rc.left, rc.top, rc.bottom, border, w);
            vline(hdc, rc.right - w, rc.top, rc.bottom, border, w);
        }
        "pixel" => {
            let border = if focused { th.accent } else { th.row_border };
            round_box(hdc, rc, radius, th.row, border, pen);
            pixel_corners(hdc, rc, mix(th.row, th.text, 0.35), k);
        }
        "tactical" => {
            let cut = px(k, 5.0);
            let pts = chamfer_points(rc, cut, true, true, true, true);
            let border = if focused { th.accent } else { mix(th.row_border, th.accent, 0.45) };
            if focused {
                let glow = mix(th.row, th.accent, 0.35);
                poly_stroke(hdc, &pts, glow, pen + px(k, 3.0).max(2));
            }
            poly_fill_stroke(hdc, &pts, th.row, border, pen);
        }
        "win95" => {
            bevel(hdc, rc, false, th.input_bg, k);
            if focused {
                let w = (k.round() as i32).max(1);
                let inner = inset(rc, w * 3, w * 3);
                round_stroke(hdc, &inner, 0, th.accent, w);
            }
        }
        "cockpit" => {
            let border = if focused {
                th.accent
            } else {
                mix(th.row_border, th.muted, 0.55)
            };
            round_gradient(hdc, rc, radius, mix(th.row, WHITE, 0.06), mix(th.row, BLACK, 0.26));
            if focused {
                round_stroke(hdc, rc, radius, mix(th.row, th.accent, 0.4), pen + px(k, 3.0).max(2));
            }
            round_stroke(hdc, rc, radius, border, pen.max(2));
        }
        "synthwave" => {
            let pink = th.swatch[2];
            let cyan = th.swatch[3];
            let border = if focused { cyan } else { mix(pink, cyan, 0.45) };
            round_gradient(hdc, rc, radius, mix(th.row, pink, 0.08), th.input_bg);
            if focused {
                round_stroke(hdc, rc, radius, mix(th.input_bg, cyan, 0.45), pen + px(k, 3.0).max(2));
            }
            round_stroke(hdc, rc, radius, border, pen);
        }
        "cyber" => {
            let cut = px(k, 5.0);
            let pts = chamfer_points(rc, cut, true, true, true, true);
            let border = if focused { th.accent } else { mix(th.row_border, th.accent, 0.35) };
            if focused {
                let glow = mix(th.row, th.accent, 0.35);
                poly_stroke(hdc, &pts, glow, pen + px(k, 3.0).max(2));
            }
            poly_fill_stroke(hdc, &pts, th.row, border, pen);
        }
        _ => {
            let border = if focused { th.accent } else { th.row_border };
            round_box(hdc, rc, radius, th.row, border, if focused { pen + 1 } else { pen });
        }
    }
}

// --------------------------------------------------------------- status pill

// ------------------------------------------------------------- status dots

pub unsafe fn dot(
    hdc: HDC,
    cx: i32,
    cy: i32,
    rad: i32,
    color: COLORREF,
    th: &Theme,
    k: f32,
) {
    let rad = rad.max(2);
    match th.id {
        "matrix" => {
            let halo = mix(th.card, color, 0.35);
            fill_circle(hdc, cx, cy, rad + px(k, 4.0), halo);
            fill_circle(hdc, cx, cy, rad, color);
            fill_circle(hdc, cx, cy, rad / 2, mix(color, WHITE, 0.45));
        }
        "glass" => {
            fill_circle(hdc, cx, cy, rad + px(k, 6.0), mix(th.card, color, 0.18));
            fill_circle(hdc, cx, cy, rad + px(k, 3.0), mix(th.card, color, 0.32));
            fill_circle(hdc, cx, cy, rad, color);
            fill_circle(hdc, cx - rad / 3, cy - rad / 3, (rad / 2).max(1), mix(color, WHITE, 0.55));
        }
        "dos" => {
            let s = rad + px(k, 1.0);
            fill_rect(hdc, &r(cx - s - 1, cy - s - 1, cx + s + 1, cy + s + 1), th.text);
            fill_rect(hdc, &r(cx - s, cy - s, cx + s, cy + s), color);
        }
        "pixel" => {
            let s = rad + px(k, 1.0);
            fill_rect(hdc, &r(cx - s, cy - s, cx + s, cy + s), color);
            fill_rect(
                hdc,
                &r(cx - s, cy - s, cx - s + px(k, 2.0), cy - s + px(k, 2.0)),
                mix(color, WHITE, 0.65),
            );
        }
        "tactical" => {
            fill_circle(hdc, cx, cy, rad + px(k, 5.0), mix(th.card, color, 0.18));
            fill_circle(hdc, cx, cy, rad + px(k, 2.0), mix(th.card, color, 0.42));
            fill_circle(hdc, cx, cy, rad, color);
        }
        "win95" => {
            fill_circle(hdc, cx, cy, rad + 1, th.faint);
            fill_circle(hdc, cx, cy, rad, color);
            fill_circle(hdc, cx - 1, cy - 1, (rad / 3).max(1), mix(color, WHITE, 0.5));
        }
        "cockpit" => {
            let steel = mix(th.card, th.muted, 0.6);
            fill_circle(hdc, cx, cy, rad + px(k, 4.0), mix(th.card, BLACK, 0.35));
            fill_circle(hdc, cx, cy, rad + px(k, 2.0), steel);
            fill_circle(hdc, cx, cy, rad, color);
            fill_circle(hdc, cx - rad / 3, cy - rad / 3, (rad / 2).max(1), mix(color, WHITE, 0.45));
        }
        "synthwave" => {
            let pink = th.swatch[2];
            let cyan = th.swatch[3];
            fill_circle(hdc, cx, cy, rad + px(k, 7.0), mix(th.card, pink, 0.16));
            fill_circle(hdc, cx, cy, rad + px(k, 4.0), mix(th.card, pink, 0.34));
            fill_circle(hdc, cx, cy, rad + px(k, 2.0), mix(th.card, cyan, 0.58));
            fill_circle(hdc, cx, cy, rad, color);
        }
        "cyber" => {
            let s = rad + px(k, 2.0);
            let diamond = [
                POINT { x: cx, y: cy - s },
                POINT { x: cx + s, y: cy },
                POINT { x: cx, y: cy + s },
                POINT { x: cx - s, y: cy },
            ];
            poly_fill_stroke(hdc, &diamond, color, mix(th.card, color, 0.4), 1);
        }
        _ => {
            fill_circle(hdc, cx, cy, rad + px(k, 3.0), mix(th.card, color, 0.18));
            fill_circle(hdc, cx, cy, rad, color);
        }
    }
}

// ------------------------------------------------------------ theme swatch

pub unsafe fn swatch(
    hdc: HDC,
    rc: &RECT,
    sw: &Theme,
    selected: bool,
    hovered: bool,
    k: f32,
) {
    let border = if selected {
        sw.accent
    } else if hovered {
        sw.accent_hover
    } else {
        sw.btn_border
    };
    let w = if selected { px(k, 2.0).max(2) } else { 1 };
    match sw.id {
        "matrix" => {
            round_box(hdc, rc, 0, sw.row, border, w);
            let len = px(k, 6.0).max(3);
            let bw = px(k, 2.0).max(2);
            for (x, y, dx, dy) in [
                (rc.left, rc.top, 1, 1),
                (rc.right, rc.top, -1, 1),
                (rc.left, rc.bottom, 1, -1),
                (rc.right, rc.bottom, -1, -1),
            ] {
                line(hdc, x, y, x + dx * len, y, sw.accent, bw);
                line(hdc, x, y, x, y + dy * len, sw.accent, bw);
            }
        }
        "glass" | "cockpit" | "synthwave" | "obsidian" | "tactical" | "cyber" => {
            let rad = if sw.id == "tactical" || sw.id == "cyber" {
                px(k, 5.0)
            } else {
                px(k, 6.0)
            };
            if sw.id == "tactical" || sw.id == "cyber" {
                let pts = chamfer_points(rc, rad, true, true, true, true);
                poly_fill_stroke(hdc, &pts, sw.row, border, w);
            } else if sw.id == "obsidian" {
                round_box(hdc, rc, rad, sw.row, border, w);
            } else {
                round_gradient(hdc, rc, rad, mix(sw.row, WHITE, 0.12), sw.row);
                round_stroke(hdc, rc, rad, border, w);
            }
        }
        "dos" => {
            fill_rect(hdc, rc, sw.row);
            let bw = px(k, 2.0).max(2);
            let b = if selected { sw.accent } else { sw.text };
            hline(hdc, rc.left, rc.right, rc.top, b, bw);
            hline(hdc, rc.left, rc.right, rc.bottom - bw, b, bw);
            vline(hdc, rc.left, rc.top, rc.bottom, b, bw);
            vline(hdc, rc.right - bw, rc.top, rc.bottom, b, bw);
        }
        "pixel" => {
            round_box(hdc, rc, px(k, 3.0), sw.row, border, w);
            pixel_corners(hdc, rc, mix(sw.row, sw.text, 0.4), k);
        }
        "win95" => {
            bevel(hdc, rc, !selected, sw.row, k);
            if selected {
                let inner = inset(rc, px(k, 3.0), px(k, 3.0));
                round_stroke(hdc, &inner, 0, sw.accent, px(k, 2.0).max(2));
            }
        }
        _ => {
            round_box(hdc, rc, px(k, 4.0), sw.row, border, w);
        }
    }
}

pub unsafe fn pill(
    hdc: HDC,
    rc: &RECT,
    radius: i32,
    th: &Theme,
    k: f32,
    fill: COLORREF,
    border: COLORREF,
    text_color: COLORREF,
) -> COLORREF {
    let pen = pen_for(th, k);
    match th.id {
        "matrix" => {
            round_box(hdc, rc, 0, fill, border, pen);
            let accent = mix(border, th.accent, 0.55);
            let len = px(k, 7.0).max(4);
            let bw = px(k, 2.0).max(2);
            for (x, y, dx, dy) in [
                (rc.left, rc.top, 1, 1),
                (rc.right, rc.top, -1, 1),
                (rc.left, rc.bottom, 1, -1),
                (rc.right, rc.bottom, -1, -1),
            ] {
                line(hdc, x, y, x + dx * len, y, accent, bw);
                line(hdc, x, y, x, y + dy * len, accent, bw);
            }
        }
        "glass" => {
            round_gradient(hdc, rc, radius, mix(fill, WHITE, 0.12), fill);
            round_stroke(hdc, rc, radius, mix(border, WHITE, 0.2), pen);
        }
        "dos" => {
            fill_rect(hdc, rc, fill);
            let w = pen.max(px(k, 2.0));
            let line_color = mix(th.text, border, 0.25);
            hline(hdc, rc.left, rc.right, rc.top, line_color, w);
            hline(hdc, rc.left, rc.right, rc.bottom - w, line_color, w);
            vline(hdc, rc.left, rc.top, rc.bottom, line_color, w);
            vline(hdc, rc.right - w, rc.top, rc.bottom, line_color, w);
        }
        "pixel" => {
            round_box(hdc, rc, radius, fill, border, pen);
            pixel_corners(hdc, rc, mix(fill, th.text, 0.35), k);
        }
        "tactical" => {
            round_stroke(hdc, rc, radius, mix(fill, border, 0.45), pen + px(k, 3.0).max(2));
            round_box(hdc, rc, radius, fill, border, pen);
            let cap = radius.min((rc.bottom - rc.top) / 2);
            fill_rect(
                hdc,
                &r(rc.left + cap, rc.top, rc.left + cap + px(k, 18.0), rc.top + px(k, 2.0).max(2)),
                th.accent,
            );
        }
        "win95" => {
            bevel(hdc, rc, false, fill, k);
        }
        "cockpit" => {
            round_gradient(hdc, rc, radius, mix(fill, WHITE, 0.12), fill);
            round_stroke(hdc, rc, radius, mix(th.card_border, th.muted, 0.55), pen.max(2));
            let inner = inset(rc, px(k, 2.0), px(k, 2.0));
            round_stroke(hdc, &inner, (radius - px(k, 2.0)).max(0), mix(fill, WHITE, 0.18), 1);
        }
        "synthwave" => {
            let pink = th.swatch[2];
            let cyan = th.swatch[3];
            round_stroke(hdc, rc, radius, mix(fill, pink, 0.5), pen + px(k, 3.0).max(2));
            round_box(hdc, rc, radius, fill, mix(pink, cyan, 0.55), pen);
        }
        "cyber" => {
            let cut = px(k, 5.0).max(4);
            let pts = chamfer_points(rc, cut, true, true, true, true);
            poly_stroke(hdc, &pts, mix(fill, th.accent, 0.35), pen + px(k, 3.0).max(2));
            poly_fill_stroke(hdc, &pts, fill, mix(border, th.accent, 0.7), pen);
        }
        _ => {
            round_box(hdc, rc, radius, fill, border, pen);
        }
    }
    text_color
}

// ------------------------------------------------------------------- buttons

pub unsafe fn button(
    hdc: HDC,
    rc: &RECT,
    radius: i32,
    th: &Theme,
    k: f32,
    primary: bool,
    hovered: bool,
) -> COLORREF {
    let pen = pen_for(th, k);
    let base_fill = if hovered { th.btn_hover } else { th.btn };
    let base_border = if hovered { th.btn_border_hover } else { th.btn_border };
    match th.id {
        "matrix" => {
            let (fill, border, text) = if primary {
                let f = if hovered { th.accent_hover } else { th.accent };
                (f, mix(f, WHITE, 0.2), th.accent_text)
            } else {
                (base_fill, mix(base_border, th.accent, if hovered { 0.6 } else { 0.28 }), th.text)
            };
            round_box(hdc, rc, 0, fill, border, pen);
            let accent = if primary { mix(fill, BLACK, 0.35) } else { th.accent };
            let len = px(k, 7.0).max(4);
            let bw = px(k, 2.0).max(2);
            for (x, y, dx, dy) in [
                (rc.left, rc.top, 1, 1),
                (rc.right, rc.top, -1, 1),
                (rc.left, rc.bottom, 1, -1),
                (rc.right, rc.bottom, -1, -1),
            ] {
                line(hdc, x, y, x + dx * len, y, accent, bw);
                line(hdc, x, y, x, y + dy * len, accent, bw);
            }
            text
        }
        "glass" => {
            if primary {
                let f = if hovered { th.accent_hover } else { th.accent };
                round_stroke(hdc, rc, radius, mix(th.card, f, 0.35), pen + px(k, 3.0).max(2));
                round_gradient(hdc, rc, radius, mix(f, WHITE, 0.28), mix(f, BLACK, 0.08));
                round_stroke(hdc, rc, radius, mix(f, WHITE, 0.35), pen);
                th.accent_text
            } else {
                round_gradient(hdc, rc, radius, mix(base_fill, WHITE, 0.14), mix(base_fill, BLACK, 0.10));
                round_stroke(hdc, rc, radius, mix(base_border, WHITE, 0.20), pen);
                th.text
            }
        }
        "dos" => {
            let (fill, border, text) = if primary {
                let f = if hovered { mix(th.accent, WHITE, 0.22) } else { th.accent };
                (f, th.text, th.accent_text)
            } else {
                let f = if hovered { mix(base_fill, th.accent, 0.14) } else { base_fill };
                (f, if hovered { th.accent } else { th.text }, th.text)
            };
            fill_rect(hdc, rc, fill);
            let w = pen.max(px(k, 2.0));
            let inner_pen = if primary { mix(fill, BLACK, 0.55) } else { fill };
            // Double block outline like the DOS reference buttons.
            hline(hdc, rc.left, rc.right, rc.top, border, w);
            hline(hdc, rc.left, rc.right, rc.bottom - w, border, w);
            vline(hdc, rc.left, rc.top, rc.bottom, border, w);
            vline(hdc, rc.right - w, rc.top, rc.bottom, border, w);
            let i = inset(rc, w + px(k, 2.0), w + px(k, 2.0));
            if i.right > i.left && i.bottom > i.top {
                round_stroke(hdc, &i, 0, inner_pen, 1);
            }
            text
        }
        "pixel" => {
            let (fill, border, text) = if primary {
                let f = if hovered { th.accent_hover } else { th.accent };
                (f, f, th.accent_text)
            } else {
                (base_fill, base_border, th.text)
            };
            round_box(hdc, rc, radius, fill, border, pen);
            pixel_corners(hdc, rc, if primary { mix(fill, BLACK, 0.35) } else { mix(fill, th.text, 0.32) }, k);
            text
        }
        "tactical" => {
            let cut = px(k, 6.0).max(4);
            let pts = chamfer_points(rc, cut, true, true, true, true);
            if primary {
                let fill = mix(th.btn, th.accent, if hovered { 0.36 } else { 0.20 });
                let glow = mix(th.bg, th.accent, if hovered { 0.55 } else { 0.35 });
                poly_stroke(hdc, &pts, glow, pen + px(k, 4.0).max(3));
                poly_fill_stroke(hdc, &pts, fill, th.accent, pen);
                th.text
            } else {
                let fill = if hovered { mix(th.btn, th.accent, 0.16) } else { base_fill };
                let border = mix(base_border, th.accent, if hovered { 0.65 } else { 0.30 });
                if hovered {
                    poly_stroke(hdc, &pts, mix(th.bg, th.accent, 0.4), pen + px(k, 3.0).max(2));
                }
                poly_fill_stroke(hdc, &pts, fill, border, pen);
                th.text
            }
        }
        "win95" => {
            if primary {
                let f = if hovered { mix(th.accent, WHITE, 0.12) } else { th.accent };
                bevel(hdc, rc, true, f, k);
                th.accent_text
            } else {
                let f = if hovered { mix(th.btn, th.accent, 0.08) } else { th.btn };
                bevel(hdc, rc, true, f, k);
                th.text
            }
        }
        "cockpit" => {
            if primary {
                let f = if hovered { th.accent_hover } else { th.accent };
                round_stroke(hdc, rc, radius, mix(th.card, f, 0.38), pen + px(k, 3.0).max(2));
                round_gradient(hdc, rc, radius, mix(f, WHITE, 0.20), mix(f, BLACK, 0.22));
                round_stroke(hdc, rc, radius, mix(f, WHITE, 0.28), pen.max(2));
                th.accent_text
            } else {
                round_gradient(
                    hdc,
                    rc,
                    radius,
                    mix(base_fill, WHITE, 0.14),
                    mix(base_fill, BLACK, 0.30),
                );
                round_stroke(hdc, rc, radius, mix(base_border, th.muted, 0.55), pen.max(2));
                let inner = inset(rc, px(k, 2.0), px(k, 2.0));
                round_stroke(hdc, &inner, (radius - px(k, 2.0)).max(0), mix(base_fill, WHITE, 0.16), 1);
                th.text
            }
        }
        "synthwave" => {
            let pink = th.swatch[2];
            let cyan = th.swatch[3];
            if primary {
                let f = if hovered { th.accent_hover } else { th.accent };
                round_stroke(hdc, rc, radius, mix(th.card, pink, 0.5), pen + px(k, 4.0).max(3));
                round_gradient(hdc, rc, radius, mix(f, WHITE, 0.16), mix(f, th.amber, 0.32));
                round_stroke(hdc, rc, radius, mix(f, WHITE, 0.35), pen);
                th.accent_text
            } else {
                let fill = if hovered { mix(th.card, pink, 0.22) } else { mix(th.card, pink, 0.10) };
                round_stroke(hdc, rc, radius, mix(th.card, pink, if hovered { 0.5 } else { 0.28 }), pen + px(k, 3.0).max(2));
                round_gradient(hdc, rc, radius, mix(fill, WHITE, 0.06), fill);
                round_stroke(hdc, rc, radius, if hovered { cyan } else { mix(pink, cyan, 0.55) }, pen);
                th.text
            }
        }
        "cyber" => {
            let cut = px(k, 6.0).max(4);
            let pts = chamfer_points(rc, cut, true, true, true, true);
            if primary {
                let f = if hovered { mix(th.accent, WHITE, 0.16) } else { th.accent };
                poly_stroke(hdc, &pts, mix(th.bg, th.accent, 0.4), pen + px(k, 3.0).max(2));
                poly_fill_stroke(hdc, &pts, f, mix(f, WHITE, 0.25), pen);
                th.accent_text
            } else {
                let fill = if hovered { mix(th.btn, th.accent, 0.10) } else { mix(th.btn, th.card, 0.25) };
                let border = if hovered { th.accent } else { mix(base_border, th.accent, 0.40) };
                poly_fill_stroke(hdc, &pts, fill, border, pen);
                // Small hazard tab on the reading-start edge, skipped on
                // compact stepper buttons where it would crowd the glyph.
                if rc.right - rc.left >= px(k, 96.0) {
                    let hz = r(
                        rc.left + cut,
                        rc.top + px(k, 3.0),
                        rc.left + cut + px(k, 6.0),
                        rc.bottom - px(k, 3.0),
                    );
                    stripes(hdc, &hz, None, th.accent, px(k, 5.0), px(k, 2.0));
                }
                th.text
            }
        }
        _ => {
            // Obsidian (default): rounded primary/secondary surfaces with a subtle sheen.
            if primary {
                let f = if hovered { th.accent_hover } else { th.accent };
                round_gradient(hdc, rc, radius, mix(f, WHITE, 0.14), f);
                round_stroke(hdc, rc, radius, mix(f, WHITE, 0.15), pen);
                th.accent_text
            } else {
                round_gradient(hdc, rc, radius, mix(base_fill, WHITE, 0.05), base_fill);
                round_stroke(hdc, rc, radius, base_border, pen);
                th.text
            }
        }
    }
}
