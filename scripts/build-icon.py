#!/usr/bin/env python3
"""Build every PC Remote icon asset from one 1024px vector-style master.

Outputs:
  agent/assets/icon.ico                  multi-size Windows icon (exe, setup, shortcuts)
  agent/assets/icon.png                  256px PNG for docs / README
  android/app/src/main/res/mipmap-*/...  Android launcher PNGs + adaptive foreground
  design/icon/icon-1024.png              full-resolution master
  design/icon/preview.png                contact sheet at shipping sizes

The drawing uses Pillow at 2x supersampling for clean anti-aliasing.
Requires: Python 3.10+ with Pillow (`py -m pip install pillow`).

Run:  py scripts/build-icon.py   (or `--preview-only` to skip Android assets)
"""

from __future__ import annotations

import math
import sys
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parent.parent
SIZE = 1024
SCALE = 2
S = SIZE * SCALE

# Obsidian palette (matches android/app/src/main/res/values/colors.xml)
NAVY_TOP = (15, 27, 46)
NAVY_BOTTOM = (4, 6, 11)
CYAN = (34, 211, 238)
SKY = (56, 189, 248)
MINT = (52, 211, 153)
EMERALD = (16, 185, 129)
ICE_TOP = (248, 250, 252)
ICE_BOTTOM = (165, 226, 255)

# Glyph geometry in 1024-space.
STROKE = 46
SCREEN = (198, 212, 826, 648, 78)  # x1, y1, x2, y2, corner radius
PROMPT_CHEVRON = [(382, 338), (476, 430), (382, 522)]
PROMPT_CURSOR = [(544, 522), (666, 522)]
GLYPH_CENTER = (512, 500)  # visual center of monitor + stand
ADAPTIVE_SCALE = 0.82  # keeps the glyph inside Android's 66dp safe zone


def px(value: float) -> int:
    return int(round(value * SCALE))


def box(x1: float, y1: float, x2: float, y2: float) -> list[int]:
    return [px(x1), px(y1), px(x2), px(y2)]


def solid(color: tuple[int, int, int], alpha: int = 255) -> Image.Image:
    return Image.new("RGBA", (S, S), (*color, alpha))


def vertical_ramp(top_y: float, bottom_y: float) -> Image.Image:
    """L-mode mask: 0 above top_y, 255 below bottom_y, linear in between."""
    if bottom_y <= top_y:
        bottom_y = top_y + 1
    mask = Image.new("L", (1, S), 0)
    for y in range(S):
        t = min(1.0, max(0.0, (y / SCALE - top_y) / (bottom_y - top_y)))
        mask.putpixel((0, y), int(round(t * 255)))
    return mask.resize((S, S))


def linear_gradient(
    top: tuple[int, int, int],
    bottom: tuple[int, int, int],
    top_y: float = 0,
    bottom_y: float = SIZE,
) -> Image.Image:
    return Image.composite(solid(bottom), solid(top), vertical_ramp(top_y, bottom_y))


def radial_alpha(center: tuple[float, float], radius: float, peak: int) -> Image.Image:
    """Soft radial falloff as an L mask centered at center in 1024-space."""
    small = 256
    cx, cy = center
    mask = Image.new("L", (small, small), 0)
    pixels = mask.load()
    for yy in range(small):
        y = (yy + 0.5) / small * SIZE
        for xx in range(small):
            x = (xx + 0.5) / small * SIZE
            d = math.hypot(x - cx, y - cy) / radius
            if d < 1.0:
                t = 1.0 - d
                pixels[xx, yy] = int(round(peak * (t * t * (3 - 2 * t))))
    return mask.resize((S, S), Image.Resampling.BICUBIC)


def round_line_mask(points: list[tuple[float, float]], width: float) -> Image.Image:
    mask = Image.new("L", (S, S), 0)
    draw = ImageDraw.Draw(mask)
    pts = [(px(x), px(y)) for x, y in points]
    w = px(width)
    draw.line(pts, fill=255, width=w, joint="curve")
    r = w / 2.0
    for x, y in (pts[0], pts[-1]):
        draw.ellipse((x - r, y - r, x + r, y + r), fill=255)
    return mask


def composite_masked(canvas: Image.Image, layer: Image.Image, mask: Image.Image) -> None:
    blank = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    canvas.alpha_composite(Image.composite(layer, blank, mask))


def draw_glyph() -> Image.Image:
    """Monitor with terminal prompt on transparency, including the soft neon halo."""
    canvas = Image.new("RGBA", (S, S), (0, 0, 0, 0))

    x1, y1, x2, y2, radius = SCREEN
    monitor = Image.new("L", (S, S), 0)
    ImageDraw.Draw(monitor).rounded_rectangle(
        box(x1, y1, x2, y2), radius=px(radius), outline=255, width=px(STROKE)
    )
    neck = round_line_mask([(512, y2), (512, 762)], STROKE)
    base = round_line_mask([(372, 762), (652, 762)], STROKE)
    monitor = ImageChops.lighter(ImageChops.lighter(monitor, neck), base)

    chevron = round_line_mask(PROMPT_CHEVRON, 58)
    cursor = round_line_mask(PROMPT_CURSOR, 58)

    # Lit-display glow behind the outline.
    halo = monitor.filter(ImageFilter.GaussianBlur(px(26)))
    composite_masked(canvas, solid(CYAN, 90), halo)

    # Monitor stroke: bright cyan at the top -> sky blue at the bottom.
    composite_masked(canvas, linear_gradient((72, 231, 250), SKY, 190, 800), monitor)

    # Terminal prompt inside the screen.
    composite_masked(canvas, linear_gradient(ICE_TOP, ICE_BOTTOM, 330, 540), chevron)

    cursor_glow = cursor.filter(ImageFilter.GaussianBlur(px(18)))
    composite_masked(canvas, solid(MINT, 70), cursor_glow)
    composite_masked(canvas, linear_gradient((110, 231, 183), EMERALD, 490, 560), cursor)

    return canvas


def build_master() -> Image.Image:
    """Full icon: rounded obsidian tile with rim light + glyph."""
    canvas = Image.new("RGBA", (S, S), (0, 0, 0, 0))

    inset, radius = 30, 226
    tile_mask = Image.new("L", (S, S), 0)
    ImageDraw.Draw(tile_mask).rounded_rectangle(
        box(inset, inset, SIZE - inset, SIZE - inset), radius=px(radius), fill=255
    )

    tile = linear_gradient(NAVY_TOP, NAVY_BOTTOM)
    # Top-left cyan ambience and a faint emerald hint on the bottom-right.
    tile.alpha_composite(Image.composite(solid(CYAN), Image.new("RGBA", (S, S)), radial_alpha((260, 130), 720, 82)))
    tile.alpha_composite(Image.composite(solid(EMERALD), Image.new("RGBA", (S, S)), radial_alpha((840, 890), 520, 32)))
    composite_masked(canvas, tile, tile_mask)

    # Rim: cyan -> deep teal gradient along the tile edge.
    inner = Image.new("L", (S, S), 0)
    ImageDraw.Draw(inner).rounded_rectangle(
        box(inset + 9, inset + 9, SIZE - inset - 9, SIZE - inset - 9),
        radius=px(radius - 9),
        fill=255,
    )
    rim_mask = ImageChops.subtract(tile_mask, inner)
    rim_layer = Image.composite(
        solid((125, 232, 255), 165),
        solid((14, 116, 144), 110),
        vertical_ramp(inset, SIZE - inset),
    )
    composite_masked(canvas, rim_layer, rim_mask)

    canvas.alpha_composite(draw_glyph())
    return canvas.resize((SIZE, SIZE), Image.Resampling.LANCZOS)


def resize_rgba(master: Image.Image, size: int) -> Image.Image:
    return master.resize((size, size), Image.Resampling.LANCZOS)


def circular_icon(master: Image.Image) -> Image.Image:
    """Legacy round launcher icon: tile art masked to a circle."""
    mask = Image.new("L", (SIZE, SIZE), 0)
    ImageDraw.Draw(mask).ellipse((0, 0, SIZE - 1, SIZE - 1), fill=255)
    out = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
    out.paste(master, (0, 0), mask)
    return out


def build_adaptive_foreground(canvas_size: int) -> Image.Image:
    """Transparent glyph on a 108dp canvas, centred inside Android's 66dp safe zone."""
    glyph = draw_glyph()
    scaled = glyph.resize((int(S * ADAPTIVE_SCALE), int(S * ADAPTIVE_SCALE)), Image.Resampling.LANCZOS)
    canvas = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    ox = int(S / 2 - GLYPH_CENTER[0] * SCALE * ADAPTIVE_SCALE)
    oy = int(S / 2 - GLYPH_CENTER[1] * SCALE * ADAPTIVE_SCALE)
    canvas.alpha_composite(scaled, (ox, oy))
    return canvas.resize((canvas_size, canvas_size), Image.Resampling.LANCZOS)


def save_ico(master: Image.Image, path: Path) -> None:
    sizes = [16, 20, 24, 32, 40, 48, 64, 128, 256]
    master.resize((256, 256), Image.Resampling.LANCZOS).save(
        path, format="ICO", sizes=[(s, s) for s in sizes]
    )


def save_android(master: Image.Image) -> None:
    res = ROOT / "android" / "app" / "src" / "main" / "res"
    densities = {"mdpi": 48, "hdpi": 72, "xhdpi": 96, "xxhdpi": 144, "xxxhdpi": 192}
    round_icon = circular_icon(master)
    for name, size in densities.items():
        folder = res / f"mipmap-{name}"
        folder.mkdir(parents=True, exist_ok=True)
        resize_rgba(master, size).save(folder / "ic_launcher.png")
        resize_rgba(round_icon, size).save(folder / "ic_launcher_round.png")
        # Adaptive layer: 108dp canvas at this density.
        build_adaptive_foreground(size * 108 // 48).save(folder / "ic_launcher_foreground.png")


def preview_sheet(master: Image.Image, path: Path) -> None:
    """Contact sheet for visually checking the icon at every shipping size."""
    bg_dark = (13, 18, 28, 255)
    bg_light = (241, 245, 249, 255)
    sizes = [256, 128, 64, 48, 32, 24, 16]
    width = sum(sizes) + 24 * (len(sizes) + 1)
    row_h = 256 + 40
    sheet = Image.new("RGBA", (width, row_h * 2), bg_dark)
    for row, bg in enumerate((bg_dark, bg_light)):
        sheet.alpha_composite(Image.new("RGBA", (width, row_h), bg), (0, row * row_h))
        x = 24
        for s in sizes:
            sheet.alpha_composite(resize_rgba(master, s), (x, row * row_h + 20 + (256 - s) // 2))
            x += s + 24
    sheet.convert("RGB").save(path)


def main() -> int:
    master = build_master()
    design_dir = ROOT / "design" / "icon"
    design_dir.mkdir(parents=True, exist_ok=True)
    master.save(design_dir / "icon-1024.png")
    preview_sheet(master, design_dir / "preview.png")

    assets = ROOT / "agent" / "assets"
    assets.mkdir(parents=True, exist_ok=True)
    save_ico(master, assets / "icon.ico")
    master.resize((256, 256), Image.Resampling.LANCZOS).save(assets / "icon.png")

    if "--preview-only" not in sys.argv:
        save_android(master)
        print("Wrote Android mipmap-* launcher icons and adaptive foreground")

    print(f"Wrote {design_dir / 'icon-1024.png'}")
    print(f"Wrote {design_dir / 'preview.png'}")
    print(f"Wrote {assets / 'icon.ico'}")
    print(f"Wrote {assets / 'icon.png'}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
