#!/usr/bin/env python3
"""Build the PC Remote Android theme assets from one palette table.

Outputs:
  android/app/src/main/res/values/attrs.xml         theme attribute declarations (?attr/...)
  android/app/src/main/res/values/themes.xml        Theme.PCRemote + 9 theme styles
  android/app/src/main/res/drawable/bg_theme_*.xml  full-screen backdrops per theme
  android/app/src/main/res/drawable-nodpi/tile_*.png tiling textures (grid, carbon, ...)
  android/app/src/main/java/.../ThemeAttrIds.kt      direct R.attr ids used by ThemeTokens
  agent/src/themes.rs                               same palettes for the Windows GDI window
  design/themes/preview.png                         contact sheet of all ten themes

The theme styles override custom attributes declared in res/values/attrs.xml;
layouts and shape drawables reference those attributes (?attr/...) so the whole
app recolors when MainActivity applies the stored theme before setContentView.
The base system-only style lives in res/values/styles.xml.

Requires: Python 3.10+ with Pillow (`py -m pip install pillow`).
Run:  py scripts/build-theme-assets.py
"""

from __future__ import annotations

import random
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parent.parent
RES = ROOT / "android" / "app" / "src" / "main" / "res"
DRAWABLE = RES / "drawable"
DRAWABLE_NODPI = RES / "drawable-nodpi"
VALUES = RES / "values"
JAVA = ROOT / "android" / "app" / "src" / "main" / "java" / "com" / "pcremote" / "app"
DESIGN = ROOT / "design" / "themes"
AGENT_SRC = ROOT / "agent" / "src"

# --------------------------------------------------------------------------
# Palette table. Token -> value; "#RRGGBB" or "#AARRGGBB".
# --------------------------------------------------------------------------

TOKENS = [
    "bg", "bg_deep", "surface", "surface_variant", "header_bg", "nav_bg",
    "subbox_bg", "input_bg",
    "stroke", "primary", "primary_dim", "primary_stroke", "on_accent",
    "cyan", "cyan_dim", "cyan_stroke",
    "emerald", "emerald_bright", "emerald_dim", "emerald_stroke",
    "warning", "warning_dim", "warning_stroke",
    "danger", "danger_solid", "danger_dim", "danger_stroke",
    "text_primary", "text_secondary", "text_muted",
    "icon_ink", "white", "scrim", "scrim_heavy", "ripple", "ripple_accent",
    "bar_bg", "bar_cyan_start", "bar_cyan_end", "bar_emerald_start",
    "bar_emerald_end", "bar_amber_start", "bar_amber_end", "bar_rose_start",
    "bar_rose_end",
]

# Tokens a theme may omit (most themes share these values).
DEFAULT_TOKENS = {
    "white": "#FFFFFF",
    "scrim_heavy": "#E6000000",
}

DIMS = [
    "radius_card", "radius_card_soft", "radius_button", "radius_button_sm",
    "radius_input", "radius_chip", "radius_dialog", "radius_sheet",
    "radius_key", "radius_logo", "radius_circle", "radius_progress",
    "radius_screen", "radius_terminal", "radius_nav_indicator",
    "stroke_card", "stroke_input", "stroke_focus", "stroke_chip",
    "stroke_button",
]

# Default Obsidian dimensions (unchanged from the pre-theme app).
OBSIDIAN_RADII = {
    "radius_card": "16dp", "radius_card_soft": "12dp", "radius_button": "14dp",
    "radius_button_sm": "12dp", "radius_input": "14dp", "radius_chip": "100dp",
    "radius_dialog": "20dp", "radius_sheet": "24dp", "radius_key": "10dp",
    "radius_logo": "22dp", "radius_circle": "12dp", "radius_progress": "4dp",
    "radius_screen": "16dp", "radius_terminal": "14dp",
    "radius_nav_indicator": "2dp",
}
OBSIDIAN_STROKES = {
    "stroke_card": "1dp", "stroke_input": "1dp", "stroke_focus": "1.5dp",
    "stroke_chip": "1dp", "stroke_button": "1dp",
}


def radii(card, soft, button, button_sm, inp, chip, dialog, sheet, key, logo,
          circle, progress, screen, terminal, nav):
    return {
        "radius_card": f"{card}dp", "radius_card_soft": f"{soft}dp",
        "radius_button": f"{button}dp", "radius_button_sm": f"{button_sm}dp",
        "radius_input": f"{inp}dp", "radius_chip": f"{chip}dp",
        "radius_dialog": f"{dialog}dp", "radius_sheet": f"{sheet}dp",
        "radius_key": f"{key}dp", "radius_logo": f"{logo}dp",
        "radius_circle": f"{circle}dp", "radius_progress": f"{progress}dp",
        "radius_screen": f"{screen}dp", "radius_terminal": f"{terminal}dp",
        "radius_nav_indicator": f"{nav}dp",
    }


def strokes(card, inp, focus, chip, button):
    return {
        "stroke_card": f"{card}dp", "stroke_input": f"{inp}dp",
        "stroke_focus": f"{focus}dp", "stroke_chip": f"{chip}dp",
        "stroke_button": f"{button}dp",
    }


THEMES = [
    {
        "id": "obsidian", "style": "Theme.PCRemote", "name": "Obsidian",
        "name_ar": "أوبسيديان", "ref": None, "light": False,
        "tokens": {
            "bg": "#05070B", "bg_deep": "#06090F", "surface": "#131A26",
            "surface_variant": "#1A2436", "header_bg": "#0E141F",
            "nav_bg": "#0E141F", "subbox_bg": "#0E141F", "input_bg": "#0B0F17",
            "stroke": "#1F2A3C", "primary": "#22D3EE", "primary_dim": "#0E2F3A",
            "primary_stroke": "#1A5A6B", "on_accent": "#04141B",
            "cyan": "#38BDF8", "cyan_dim": "#0F2537", "cyan_stroke": "#1E4A66",
            "emerald": "#10B981", "emerald_bright": "#34D399",
            "emerald_dim": "#0D2B24", "emerald_stroke": "#1B5747",
            "warning": "#F59E0B", "warning_dim": "#30250D",
            "warning_stroke": "#5F4517", "danger": "#EF4444",
            "danger_solid": "#EF4444", "danger_dim": "#31161A",
            "danger_stroke": "#6E2A30", "text_primary": "#F1F5F9",
            "text_secondary": "#94A3B8", "text_muted": "#64748B",
            "icon_ink": "#F1F5F9", "scrim": "#99000000",
            "ripple": "#33FFFFFF", "ripple_accent": "#3322D3EE",
            "bar_bg": "#1F2A3C",
            "bar_cyan_start": "#0EA5B7", "bar_cyan_end": "#38BDF8",
            "bar_emerald_start": "#059669", "bar_emerald_end": "#34D399",
            "bar_amber_start": "#D97706", "bar_amber_end": "#FBBF24",
            "bar_rose_start": "#DC2626", "bar_rose_end": "#FB7185",
        },
        "dims": {**OBSIDIAN_RADII, **OBSIDIAN_STROKES},
        "bars": {"cpu": "progress_bar", "gpu": "progress_cyan", "ram": "progress_emerald"},
        "preview": ["#05070B", "#131A26", "#22D3EE", "#34D399"],
    },
    {
        # Reference image 1: dark tactical grid, mint status, segmented bars.
        "id": "matrix", "style": "Theme.PCRemote.Matrix", "name": "Matrix HUD",
        "name_ar": "ماتريكس HUD", "ref": 1, "light": False,
        "tokens": {
            "bg": "#070D10", "bg_deep": "#050A0D", "surface": "#0C1417",
            "surface_variant": "#111C1F", "header_bg": "#091114",
            "nav_bg": "#091114", "subbox_bg": "#0A1215", "input_bg": "#081014",
            "stroke": "#213532", "primary": "#3DF28E", "primary_dim": "#0D2A20",
            "primary_stroke": "#1D5A45", "on_accent": "#03150D",
            "cyan": "#38BDF8", "cyan_dim": "#0C2A38", "cyan_stroke": "#1D4F66",
            "emerald": "#22C55E", "emerald_bright": "#4ADE80",
            "emerald_dim": "#0C2B1E", "emerald_stroke": "#1E5E3E",
            "warning": "#F5A623", "warning_dim": "#2B1F0B",
            "warning_stroke": "#6A4A16", "danger": "#FF5A5F",
            "danger_solid": "#E5484D", "danger_dim": "#2A1014",
            "danger_stroke": "#7A2430", "text_primary": "#E8F4EC",
            "text_secondary": "#9DB5A7", "text_muted": "#658075",
            "icon_ink": "#E8F4EC", "scrim": "#99020A08",
            "ripple": "#33FFFFFF", "ripple_accent": "#403DF28E",
            "bar_bg": "#1A2A28",
            "bar_cyan_start": "#0E7C9E", "bar_cyan_end": "#38BDF8",
            "bar_emerald_start": "#16A34A", "bar_emerald_end": "#4ADE80",
            "bar_amber_start": "#D97706", "bar_amber_end": "#F5A623",
            "bar_rose_start": "#DC2626", "bar_rose_end": "#FF5A5F",
        },
        "dims": {**radii(2, 2, 2, 2, 2, 2, 4, 4, 4, 6, 4, 0, 4, 4, 0),
                 **strokes(1, 1, 1.5, 1, 1)},
        "bars": {"cpu": "progress_emerald", "gpu": "progress_cyan", "ram": "progress_amber"},
        "preview": ["#070D10", "#0C1417", "#3DF28E", "#F5A623"],
    },
    {
        # Reference image 2: frosted glass cards over an aurora gradient.
        "id": "glass", "style": "Theme.PCRemote.Glass", "name": "Aurora Glass",
        "name_ar": "أورورا زجاجي", "ref": 2, "light": False,
        "tokens": {
            "bg": "#08141C", "bg_deep": "#071018", "surface": "#CC232F3E",
            "surface_variant": "#CC2A394A", "header_bg": "#CC0C1922",
            "nav_bg": "#B30C1922", "subbox_bg": "#B31F2A39", "input_bg": "#CC16222F",
            "stroke": "#3A4F63", "primary": "#5CC8FF", "primary_dim": "#CC163B4A",
            "primary_stroke": "#3C7E99", "on_accent": "#05202C",
            "cyan": "#38BDF8", "cyan_dim": "#CC123246", "cyan_stroke": "#2D6280",
            "emerald": "#34D399", "emerald_bright": "#5EEAD4",
            "emerald_dim": "#CC123A35", "emerald_stroke": "#2C6E63",
            "warning": "#FBBF24", "warning_dim": "#CC3D2E14",
            "warning_stroke": "#7A5A22", "danger": "#F87171",
            "danger_solid": "#EF4444", "danger_dim": "#CC3B1E26",
            "danger_stroke": "#7A3B46", "text_primary": "#F1F7FA",
            "text_secondary": "#B3C4CF", "text_muted": "#7C93A1",
            "icon_ink": "#F1F7FA", "scrim": "#99040B10",
            "ripple": "#33FFFFFF", "ripple_accent": "#4D5CC8FF",
            "bar_bg": "#2B3D4D",
            "bar_cyan_start": "#0EA5B7", "bar_cyan_end": "#7DD3FC",
            "bar_emerald_start": "#0D9488", "bar_emerald_end": "#5EEAD4",
            "bar_amber_start": "#F59E0B", "bar_amber_end": "#FCD34D",
            "bar_rose_start": "#DC2626", "bar_rose_end": "#F87171",
        },
        "dims": {**radii(22, 16, 26, 18, 18, 100, 26, 28, 14, 24, 16, 8, 18, 16, 100),
                 **strokes(1, 1, 1.5, 1, 1)},
        "bars": {"cpu": "progress_bar", "gpu": "progress_cyan", "ram": "progress_amber"},
        "preview": ["#08141C", "#232F3E", "#5CC8FF", "#FBBF24"],
    },
    {
        # Reference image 3: black DOS terminal with thick white block outlines.
        "id": "dos", "style": "Theme.PCRemote.Dos", "name": "Retro DOS",
        "name_ar": "ريترو DOS", "ref": 3, "light": False,
        "tokens": {
            "bg": "#000000", "bg_deep": "#000000", "surface": "#121212",
            "surface_variant": "#1C1C1C", "header_bg": "#000000",
            "nav_bg": "#000000", "subbox_bg": "#0D0D0D", "input_bg": "#0A0A0A",
            "stroke": "#E8ECE8", "primary": "#FFB000", "primary_dim": "#33280D",
            "primary_stroke": "#FFB000", "on_accent": "#000000",
            "cyan": "#38BDF8", "cyan_dim": "#0C2C3A", "cyan_stroke": "#38BDF8",
            "emerald": "#4ADE80", "emerald_bright": "#4ADE80",
            "emerald_dim": "#0E2A18", "emerald_stroke": "#4ADE80",
            "warning": "#FFB000", "warning_dim": "#33280D",
            "warning_stroke": "#FFB000", "danger": "#FF453A",
            "danger_solid": "#FF3B30", "danger_dim": "#35100E",
            "danger_stroke": "#FF453A", "text_primary": "#F5F5F0",
            "text_secondary": "#D0D0CC", "text_muted": "#8E8E8A",
            "icon_ink": "#F5F5F0", "scrim": "#CC000000",
            "ripple": "#33FFFFFF", "ripple_accent": "#40FFB000",
            "bar_bg": "#3A3A3A",
            "bar_cyan_start": "#E8ECE8", "bar_cyan_end": "#FFFFFF",
            "bar_emerald_start": "#E8ECE8", "bar_emerald_end": "#FFFFFF",
            "bar_amber_start": "#FFB000", "bar_amber_end": "#FFC400",
            "bar_rose_start": "#FF3B30", "bar_rose_end": "#FF5A50",
        },
        "dims": {**radii(0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 0, 0, 0, 0),
                 **strokes(2, 2, 2, 2, 2)},
        "bars": {"cpu": "progress_bar", "gpu": "progress_cyan", "ram": "progress_amber"},
        "preview": ["#000000", "#121212", "#FFB000", "#38BDF8"],
    },
    {
        # Reference image 4: charcoal dot-grid with pixel numerals and flat red.
        "id": "pixel", "style": "Theme.PCRemote.Pixel", "name": "Pixel Grid",
        "name_ar": "بكسل", "ref": 4, "light": False,
        "tokens": {
            "bg": "#121214", "bg_deep": "#0C0C0E", "surface": "#1B1B1E",
            "surface_variant": "#232327", "header_bg": "#101012",
            "nav_bg": "#101012", "subbox_bg": "#161619", "input_bg": "#101012",
            "stroke": "#34343A", "primary": "#38BDF8", "primary_dim": "#102A3A",
            "primary_stroke": "#2B5A78", "on_accent": "#06131C",
            "cyan": "#38BDF8", "cyan_dim": "#102A3A", "cyan_stroke": "#2B5A78",
            "emerald": "#34D399", "emerald_bright": "#34D399",
            "emerald_dim": "#102B24", "emerald_stroke": "#2B6650",
            "warning": "#F59E0B", "warning_dim": "#33260D",
            "warning_stroke": "#6E5318", "danger": "#FF453A",
            "danger_solid": "#FF453A", "danger_dim": "#3A1614",
            "danger_stroke": "#8A322C", "text_primary": "#F4F4F5",
            "text_secondary": "#A1A1AA", "text_muted": "#6E6E78",
            "icon_ink": "#F4F4F5", "scrim": "#99000000",
            "ripple": "#33FFFFFF", "ripple_accent": "#3838BDF8",
            "bar_bg": "#2C2C30",
            "bar_cyan_start": "#0EA5B7", "bar_cyan_end": "#38BDF8",
            "bar_emerald_start": "#059669", "bar_emerald_end": "#34D399",
            "bar_amber_start": "#D97706", "bar_amber_end": "#FBBF24",
            "bar_rose_start": "#DC2626", "bar_rose_end": "#FB7185",
        },
        "dims": {**radii(6, 6, 4, 4, 4, 2, 8, 8, 4, 4, 4, 0, 6, 6, 0),
                 **strokes(1, 1, 1.5, 1, 1)},
        "bars": {"cpu": "progress_cyan", "gpu": "progress_cyan", "ram": "progress_amber"},
        "preview": ["#121214", "#1B1B1E", "#38BDF8", "#FF453A"],
    },
    {
        # Reference image 5: teal grid, glowing cyan frames, amber memory card.
        "id": "tactical", "style": "Theme.PCRemote.Tactical", "name": "Tactical HUD",
        "name_ar": "تكتيكال HUD", "ref": 5, "light": False,
        "tokens": {
            "bg": "#031017", "bg_deep": "#020C12", "surface": "#071B25",
            "surface_variant": "#0B2632", "header_bg": "#052029",
            "nav_bg": "#052029", "subbox_bg": "#06181F", "input_bg": "#041319",
            "stroke": "#1B5E70", "primary": "#22D3EE", "primary_dim": "#0A2C36",
            "primary_stroke": "#1E6E82", "on_accent": "#03161C",
            "cyan": "#38BDF8", "cyan_dim": "#0B2B3C", "cyan_stroke": "#1F5C7A",
            "emerald": "#34D399", "emerald_bright": "#4ADE80",
            "emerald_dim": "#0B2E27", "emerald_stroke": "#1F6B57",
            "warning": "#FFB020", "warning_dim": "#33250A",
            "warning_stroke": "#7A5514", "danger": "#FF5A52",
            "danger_solid": "#F04438", "danger_dim": "#34141A",
            "danger_stroke": "#7E2A33", "text_primary": "#E9F7FB",
            "text_secondary": "#9DC3CE", "text_muted": "#5E8A96",
            "icon_ink": "#E9F7FB", "scrim": "#99020A0C",
            "ripple": "#33FFFFFF", "ripple_accent": "#4022D3EE",
            "bar_bg": "#123A45",
            "bar_cyan_start": "#0E7490", "bar_cyan_end": "#22D3EE",
            "bar_emerald_start": "#0F9D74", "bar_emerald_end": "#34D399",
            "bar_amber_start": "#D97706", "bar_amber_end": "#FFB020",
            "bar_rose_start": "#DC2626", "bar_rose_end": "#FF5A52",
        },
        "dims": {**radii(2, 2, 2, 2, 2, 2, 4, 4, 4, 6, 4, 0, 4, 4, 0),
                 **strokes(1.5, 1.5, 2, 1.5, 1.5)},
        "bars": {"cpu": "progress_bar", "gpu": "progress_cyan", "ram": "progress_amber"},
        "preview": ["#031017", "#071B25", "#22D3EE", "#FFB020"],
    },
    {
        # Reference image 6: Windows 95 grey, navy, square beveled controls.
        "id": "win95", "style": "Theme.PCRemote.Win95", "name": "Windows 95",
        "name_ar": "ويندوز 95", "ref": 6, "light": True,
        "tokens": {
            "bg": "#C0C0C0", "bg_deep": "#B8B8B8", "surface": "#C0C0C0",
            "surface_variant": "#C8C8C8", "header_bg": "#C0C0C0",
            "nav_bg": "#C0C0C0", "subbox_bg": "#C0C0C0", "input_bg": "#FFFFFF",
            "stroke": "#808080", "primary": "#000080", "primary_dim": "#D4D0C8",
            "primary_stroke": "#000080", "on_accent": "#FFFFFF",
            "cyan": "#008080", "cyan_dim": "#D4D0C8", "cyan_stroke": "#008080",
            "emerald": "#008000", "emerald_bright": "#008000",
            "emerald_dim": "#D6D6D0", "emerald_stroke": "#006000",
            "warning": "#7A5A00", "warning_dim": "#E6DDBF",
            "warning_stroke": "#8A6D1A", "danger": "#C00000",
            "danger_solid": "#C00000", "danger_dim": "#E0B8B8",
            "danger_stroke": "#800000", "text_primary": "#000000",
            "text_secondary": "#303030", "text_muted": "#555555",
            "icon_ink": "#000000", "scrim": "#66000000",
            "ripple": "#33000000", "ripple_accent": "#33000080",
            "bar_bg": "#808080",
            "bar_cyan_start": "#000080", "bar_cyan_end": "#1084D0",
            "bar_emerald_start": "#006000", "bar_emerald_end": "#00A000",
            "bar_amber_start": "#808000", "bar_amber_end": "#A0A000",
            "bar_rose_start": "#A00000", "bar_rose_end": "#C00000",
        },
        "dims": {**radii(0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0),
                 **strokes(2, 2, 2, 2, 2)},
        "bars": {"cpu": "progress_emerald", "gpu": "progress_emerald", "ram": "progress_cyan"},
        "preview": ["#C0C0C0", "#FFFFFF", "#000080", "#008080"],
    },
    {
        # Reference image 7: carbon weave, steel bezels, instrument cluster.
        "id": "cockpit", "style": "Theme.PCRemote.Cockpit", "name": "Cockpit",
        "name_ar": "كوكبيت", "ref": 7, "light": False,
        "tokens": {
            "bg": "#101518", "bg_deep": "#0B0F12", "surface": "#151E22",
            "surface_variant": "#1D272C", "header_bg": "#0E1518",
            "nav_bg": "#0E1518", "subbox_bg": "#10181C", "input_bg": "#0C1215",
            "stroke": "#3E4C52", "primary": "#22D3EE", "primary_dim": "#0C2A33",
            "primary_stroke": "#2B6C7C", "on_accent": "#04161B",
            "cyan": "#38BDF8", "cyan_dim": "#0C2838", "cyan_stroke": "#2A5C74",
            "emerald": "#34D399", "emerald_bright": "#4ADE80",
            "emerald_dim": "#0E2D27", "emerald_stroke": "#2A6656",
            "warning": "#F5A623", "warning_dim": "#33240C",
            "warning_stroke": "#7A5718", "danger": "#FF5A52",
            "danger_solid": "#E5484D", "danger_dim": "#33151A",
            "danger_stroke": "#7A2B33", "text_primary": "#F1F5F7",
            "text_secondary": "#A9B6BC", "text_muted": "#6D7C84",
            "icon_ink": "#F1F5F7", "scrim": "#9906080A",
            "ripple": "#33FFFFFF", "ripple_accent": "#4022D3EE",
            "bar_bg": "#28343A",
            "bar_cyan_start": "#0E7C9E", "bar_cyan_end": "#38BDF8",
            "bar_emerald_start": "#0E9F6E", "bar_emerald_end": "#34D399",
            "bar_amber_start": "#D97706", "bar_amber_end": "#F5A623",
            "bar_rose_start": "#DC2626", "bar_rose_end": "#FF5A52",
        },
        "dims": {**radii(22, 14, 12, 10, 14, 100, 20, 24, 10, 22, 100, 8, 16, 14, 2),
                 **strokes(2, 1.5, 2, 1.5, 1.5)},
        "bars": {"cpu": "progress_cyan", "gpu": "progress_cyan", "ram": "progress_amber"},
        "preview": ["#101518", "#151E22", "#22D3EE", "#F5A623"],
    },
    {
        # Reference image 8: violet grid, neon pink/cyan borders, sunset gradients.
        "id": "synthwave", "style": "Theme.PCRemote.Synthwave", "name": "Synthwave",
        "name_ar": "سينثويف", "ref": 8, "light": False,
        "tokens": {
            "bg": "#150B2B", "bg_deep": "#0E0720", "surface": "#1D1240",
            "surface_variant": "#271A55", "header_bg": "#170D30",
            "nav_bg": "#170D30", "subbox_bg": "#1A1040", "input_bg": "#120A28",
            "stroke": "#4C2E8A", "primary": "#FF4FD8", "primary_dim": "#3A1240",
            "primary_stroke": "#9A2E8E", "on_accent": "#1A0620",
            "cyan": "#22D3EE", "cyan_dim": "#0B2A3E", "cyan_stroke": "#1F6C8A",
            "emerald": "#34D399", "emerald_bright": "#4ADE80",
            "emerald_dim": "#0E2A35", "emerald_stroke": "#25705F",
            "warning": "#FB923C", "warning_dim": "#3A2110",
            "warning_stroke": "#8A4A1E", "danger": "#FF4D8D",
            "danger_solid": "#F43F7F", "danger_dim": "#3A1030",
            "danger_stroke": "#8A2660", "text_primary": "#FDF4FF",
            "text_secondary": "#C9B8F5", "text_muted": "#9484CF",
            "icon_ink": "#FDF4FF", "scrim": "#990A0418",
            "ripple": "#40FFFFFF", "ripple_accent": "#40FF4FD8",
            "bar_bg": "#32245E",
            "bar_cyan_start": "#0EA5E9", "bar_cyan_end": "#22D3EE",
            "bar_emerald_start": "#0D9488", "bar_emerald_end": "#5EEAD4",
            "bar_amber_start": "#FF4FD8", "bar_amber_end": "#FB923C",
            "bar_rose_start": "#FF3D8B", "bar_rose_end": "#FF8A5B",
        },
        "dims": {**radii(18, 14, 20, 12, 14, 100, 22, 26, 10, 22, 14, 8, 16, 14, 2),
                 **strokes(1.5, 1.5, 2, 1.5, 1.5)},
        "bars": {"cpu": "progress_cyan", "gpu": "progress_cyan", "ram": "progress_amber"},
        "preview": ["#150B2B", "#1D1240", "#FF4FD8", "#22D3EE"],
    },
    {
        # Reference image 9: cyberpunk hazard yellow/black with circuit traces.
        "id": "cyber", "style": "Theme.PCRemote.Cyber", "name": "Cyberpunk",
        "name_ar": "سايبربانك", "ref": 9, "light": False,
        "tokens": {
            "bg": "#050B10", "bg_deep": "#03070B", "surface": "#0B141A",
            "surface_variant": "#101C24", "header_bg": "#071116",
            "nav_bg": "#071116", "subbox_bg": "#081218", "input_bg": "#060F14",
            "stroke": "#2B3B45", "primary": "#FACC15", "primary_dim": "#2E2A0C",
            "primary_stroke": "#7A6A16", "on_accent": "#0A0C06",
            "cyan": "#22D3EE", "cyan_dim": "#0A2A35", "cyan_stroke": "#1B5C70",
            "emerald": "#34D399", "emerald_bright": "#4ADE80",
            "emerald_dim": "#0A2A22", "emerald_stroke": "#1E5E50",
            "warning": "#FB923C", "warning_dim": "#33200E",
            "warning_stroke": "#7A4A20", "danger": "#F43F5E",
            "danger_solid": "#E11D48", "danger_dim": "#35101A",
            "danger_stroke": "#7E2438", "text_primary": "#EAF4F8",
            "text_secondary": "#93A9B4", "text_muted": "#5E7784",
            "icon_ink": "#EAF4F8", "scrim": "#99020508",
            "ripple": "#33FFFFFF", "ripple_accent": "#40FACC15",
            "bar_bg": "#1E313C",
            "bar_cyan_start": "#0E7490", "bar_cyan_end": "#22D3EE",
            "bar_emerald_start": "#0D9488", "bar_emerald_end": "#34D399",
            "bar_amber_start": "#F43F5E", "bar_amber_end": "#FACC15",
            "bar_rose_start": "#E11D48", "bar_rose_end": "#FB7185",
        },
        "dims": {**radii(2, 2, 2, 2, 2, 2, 4, 4, 4, 4, 4, 0, 4, 4, 0),
                 **strokes(1.5, 1.5, 2, 1.5, 1.5)},
        "bars": {"cpu": "progress_bar", "gpu": "progress_cyan", "ram": "progress_amber"},
        "preview": ["#050B10", "#0B141A", "#FACC15", "#F43F5E"],
    },
]

# --------------------------------------------------------------------------
# XML generators
# --------------------------------------------------------------------------


def layer_rect(color: str, extra: str = "") -> str:
    return (
        "    <item>\n"
        "        <shape android:shape=\"rectangle\">\n"
        f"            <solid android:color=\"{color}\" />\n"
        "        </shape>\n"
        "    </item>\n"
    )


def layer_tile(name: str) -> str:
    return (
        "    <item>\n"
        f"        <bitmap android:src=\"@drawable/{name}\" android:tileMode=\"repeat\" />\n"
        "    </item>\n"
    )


def layer_radial(color: str, cx: float, cy: float, radius: int,
                 start_alpha: int, center_alpha: int = 0) -> str:
    """Radial glow using #AARRGGBB colors derived from a #RRGGBB color."""
    rgb = color.lstrip("#")
    if len(rgb) == 8:
        rgb = rgb[2:]
    start = f"#{start_alpha:02X}{rgb}"
    end = f"#00{rgb}"
    if center_alpha:
        center = f"#{center_alpha:02X}{rgb}"
        mid = f"                android:centerColor=\"{center}\"\n"
    else:
        mid = ""
    return (
        "    <item>\n"
        "        <shape android:shape=\"rectangle\">\n"
        "            <gradient\n"
        "                android:type=\"radial\"\n"
        f"                android:centerX=\"{cx}\"\n"
        f"                android:centerY=\"{cy}\"\n"
        f"                android:gradientRadius=\"{radius}dp\"\n"
        f"                android:startColor=\"{start}\"\n"
        f"{mid}"
        f"                android:endColor=\"{end}\" />\n"
        "        </shape>\n"
        "    </item>\n"
    )


def status_bar(color: str, alpha: int) -> str:
    rgb = color.lstrip("#")
    if len(rgb) == 8:
        rgb = rgb[2:]
    return f"#{alpha:02X}{rgb}"


def bg_drawable_xml(theme: dict) -> str:
    tid = theme["id"]
    t = theme["tokens"]
    if tid == "obsidian":
        body = (
            layer_rect(t["bg"])
            + layer_radial(t["primary"], 0.92, 0.04, 340, 0x30, 0x14)
            + layer_radial(t["emerald"], 0.04, 0.97, 320, 0x28, 0x10)
        )
        desc = "Obsidian page with cyan (top-right) and emerald (bottom-left) glows."
    elif tid == "matrix":
        body = (
            layer_rect(t["bg"])
            + layer_tile("tile_matrix")
            + layer_radial(t["primary"], 0.06, 0.03, 320, 0x22, 0x08)
            + layer_radial(t["cyan"], 0.94, 0.78, 300, 0x14)
        )
        desc = "Tactical grid backdrop with a mint glow in the top-left corner."
    elif tid == "glass":
        body = (
            layer_rect(t["bg"])
            + layer_radial("#38BDF8", 0.12, 0.07, 360, 0x66, 0x22)
            + layer_radial("#4F46E5", 0.92, 0.22, 380, 0x55, 0x18)
            + layer_radial("#3B82F6", 0.86, 0.82, 340, 0x55, 0x1A)
            + layer_radial("#22D3EE", 0.05, 0.92, 320, 0x44, 0x14)
        )
        desc = "Aurora blooms (cyan, indigo, blue, teal) behind frosted cards."
    elif tid == "dos":
        body = layer_rect(t["bg"]) + layer_tile("tile_scanlines")
        desc = "Pure black with faint CRT scanlines."
    elif tid == "pixel":
        body = layer_rect(t["bg"]) + layer_tile("tile_pixel_dots")
        desc = "Charcoal page with a low-contrast dot-matrix grid."
    elif tid == "tactical":
        body = (
            layer_rect(t["bg"])
            + layer_tile("tile_tactical_grid")
            + layer_radial(t["primary"], 0.08, 0.04, 300, 0x28, 0x0A)
            + layer_radial(t["warning"], 0.92, 0.92, 280, 0x1A)
        )
        desc = "Deep teal grid with a cyan corner glow and a faint amber haze."
    elif tid == "win95":
        body = (
            layer_rect(t["bg"])
            + "    <item android:height=\"2dp\" android:gravity=\"top\"><shape android:shape=\"rectangle\"><solid android:color=\"#66FFFFFF\" /></shape></item>\n"
        )
        desc = "Windows 95 grey desktop with a classic 2px top highlight."
    elif tid == "cockpit":
        body = layer_rect(t["bg"]) + layer_tile("tile_carbon")
        desc = "Carbon-fibre weave backdrop for the instrument cluster."
    elif tid == "synthwave":
        body = (
            layer_rect(t["bg"])
            + layer_tile("tile_synthgrid")
            + layer_radial(t["primary"], 0.96, 0.02, 340, 0x48, 0x16)
            + layer_radial(t["cyan"], 0.04, 0.9, 320, 0x2C, 0x0C)
        )
        desc = "Violet grid with neon pink and cyan horizon glows."
    elif tid == "cyber":
        body = (
            layer_rect(t["bg"])
            + layer_tile("tile_cyber_circuit")
            + layer_radial(t["primary"], 0.94, 0.03, 300, 0x28, 0x0A)
            + layer_radial(t["cyan"], 0.05, 0.9, 300, 0x1C)
        )
        desc = "Circuit-trace backdrop with hazard-yellow and cyan glows."
    else:
        raise ValueError(tid)
    return (
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n"
        f"<!-- Generated by scripts/build-theme-assets.py: {desc} -->\n"
        "<layer-list xmlns:android=\"http://schemas.android.com/apk/res/android\">\n"
        f"{body}"
        "</layer-list>\n"
    )


def style_items(theme: dict) -> list[tuple[str, str]]:
    items: list[tuple[str, str]] = []
    for token in TOKENS:
        items.append((token, theme["tokens"].get(token, DEFAULT_TOKENS.get(token, ""))))
    for dim in DIMS:
        items.append((dim, theme["dims"][dim]))
    items.append(("theme_bg", f"@drawable/bg_theme_{theme['id']}"))
    items.append(("is_light_theme", "true" if theme["light"] else "false"))
    items.append(("theme_id", theme["id"]))
    return items


def attrs_xml() -> str:
    out = [
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>",
        "<!-- Generated by scripts/build-theme-assets.py. Do not edit by hand. -->",
        "<!-- Theme attributes: layouts and shape drawables reference these via ?attr/...,",
        "     and every style in values/themes.xml supplies one value per theme. -->",
        "<resources>",
        "",
        "    <!-- Palette -->",
    ]
    for token in TOKENS:
        out.append(f"    <attr name=\"{token}\" format=\"color\" />")
    out.append("")
    out.append("    <!-- Corner radii, borders and hit targets -->")
    for dim in DIMS:
        out.append(f"    <attr name=\"{dim}\" format=\"dimension\" />")
    out.extend([
        "",
        "    <!-- Backdrop drawable (bg_theme_*), light/dark flag and theme id -->",
        "    <attr name=\"theme_bg\" format=\"reference\" />",
        "    <attr name=\"is_light_theme\" format=\"boolean\" />",
        "    <attr name=\"theme_id\" format=\"string\" />",
        "</resources>",
        "",
    ])
    return "\n".join(out)


def theme_attr_ids_kt() -> str:
    """Kotlin lookup tables so ThemeTokens never calls Resources.getIdentifier."""
    out = [
        "package com.pcremote.app",
        "",
        "// Generated by scripts/build-theme-assets.py from TOKENS/DIMS.",
        "// Do not edit by hand; rerun the script instead.",
        "",
        "/** Direct R.attr ids for every palette/dimension token, in token order. */",
        "internal object ThemeAttrIds {",
        "    val colorNames: Array<String> = arrayOf(",
    ]
    for i in range(0, len(TOKENS), 5):
        chunk = ", ".join(f"\"{name}\"" for name in TOKENS[i:i + 5])
        out.append(f"        {chunk},")
    out.append("    )")
    out.append("    val colors: IntArray = intArrayOf(")
    for i in range(0, len(TOKENS), 5):
        chunk = ", ".join(f"R.attr.{name}" for name in TOKENS[i:i + 5])
        out.append(f"        {chunk},")
    out.append("    )")
    out.append("    val dimNames: Array<String> = arrayOf(")
    for i in range(0, len(DIMS), 5):
        chunk = ", ".join(f"\"{name}\"" for name in DIMS[i:i + 5])
        out.append(f"        {chunk},")
    out.append("    )")
    out.append("    val dims: IntArray = intArrayOf(")
    for i in range(0, len(DIMS), 5):
        chunk = ", ".join(f"R.attr.{name}" for name in DIMS[i:i + 5])
        out.append(f"        {chunk},")
    out.append("    )")
    out.append("    val themeId: Int = R.attr.theme_id")
    out.append("}")
    out.append("")
    return "\n".join(out)


def themes_xml() -> str:
    base = THEMES[0]
    base_map = dict(style_items(base))
    out = [
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>",
        "<!-- Generated by scripts/build-theme-assets.py. Do not edit by hand. -->",
        "<!-- Base theme = Obsidian; every child overrides the palette,",
        "     corner radii, stroke widths and backdrop for one selectable theme. -->",
        "<resources>",
        "",
        "    <style name=\"Theme.PCRemote\" parent=\"Base.Theme.PCRemote\">",
    ]
    for k, v in base_map.items():
        out.append(f"        <item name=\"{k}\">{v}</item>")
    out.append("    </style>")
    for theme in THEMES[1:]:
        out.append("")
        if theme.get("ref"):
            out.append(f"    <!-- Reference image {theme['ref']}: {theme['name']} -->")
        out.append(f"    <style name=\"{theme['style']}\" parent=\"Theme.PCRemote\">")
        for k, v in style_items(theme):
            if base_map.get(k) != v:
                out.append(f"        <item name=\"{k}\">{v}</item>")
        out.append("    </style>")
    out.append("</resources>")
    out.append("")
    return "\n".join(out)


# --------------------------------------------------------------------------
# Windows agent palette (agent/src/themes.rs)
# --------------------------------------------------------------------------


def _hex_rgba(value: str) -> tuple[int, int, int, float]:
    raw = value.strip().lstrip("#")
    if len(raw) == 8:
        return (
            int(raw[2:4], 16),
            int(raw[4:6], 16),
            int(raw[6:8], 16),
            int(raw[0:2], 16) / 255.0,
        )
    if len(raw) == 6:
        return (int(raw[0:2], 16), int(raw[2:4], 16), int(raw[4:6], 16), 1.0)
    raise ValueError(f"unsupported colour: {value!r}")


def _rgb_of(value: str) -> tuple[int, int, int]:
    return _hex_rgba(value)[:3]


def _over(value: str, under: tuple[int, int, int]) -> tuple[int, int, int]:
    r, g, b, alpha = _hex_rgba(value)
    return tuple(int(round(c * alpha + u * (1.0 - alpha))) for c, u in zip((r, g, b), under))


def _mix(a: tuple[int, int, int], b: tuple[int, int, int], t: float) -> tuple[int, int, int]:
    return tuple(int(round(a[i] * (1.0 - t) + b[i] * t)) for i in range(3))


def _dp(value: str) -> float:
    return float(value[:-2] if value.endswith("dp") else value)


def _agent_palette(theme: dict) -> dict:
    """Maps the shared palette/dimension tokens onto the Win32 GDI roles."""
    t = {**DEFAULT_TOKENS, **theme["tokens"]}
    bg = _rgb_of(t["bg"])
    card = _over(t["surface"], bg)
    card_border = _over(t["stroke"], bg)
    row = _over(t["subbox_bg"], card)
    text = _over(t["text_primary"], bg)
    muted = _over(t["text_secondary"], bg)
    faint = _over(t["text_muted"], bg)
    accent = _over(t["primary"], bg)
    green = _over(t["emerald_bright"], bg)
    red = _over(t["danger"], bg)
    amber = _over(t["warning"], bg)
    btn = _over(t["surface_variant"], bg)
    btn_border = _mix(card_border, _over(t["primary_stroke"], bg), 0.45)
    dims = theme["dims"]
    return {
        "bg": bg,
        "card": card,
        "card_border": card_border,
        "row": row,
        "row_border": _mix(card_border, row, 0.45),
        "text": text,
        "muted": muted,
        "faint": faint,
        "accent": accent,
        "accent_hover": _mix(accent, (255, 255, 255), 0.28),
        "accent_text": _over(t["on_accent"], accent),
        "green": green,
        "red": red,
        "amber": amber,
        "ok_bg": _over(t["emerald_dim"], bg),
        "ok_border": _over(t["emerald_stroke"], bg),
        "ok_text": _mix(green, text, 0.45),
        "warn_bg": _over(t["warning_dim"], bg),
        "warn_border": _over(t["warning_stroke"], bg),
        "warn_text": _mix(amber, text, 0.45),
        "btn": btn,
        "btn_hover": _mix(btn, accent, 0.18),
        "btn_border": btn_border,
        "btn_border_hover": _mix(btn_border, accent, 0.45),
        "input_bg": _over(t["input_bg"], bg),
        "swatch": [_over(value, bg) for value in theme["preview"]],
        "radius_card": max(0, int(round(_dp(dims["radius_card"])))),
        "radius_soft": max(0, int(round(_dp(dims["radius_card_soft"])))),
        "radius_button": max(0, int(round(_dp(dims["radius_button_sm"])))),
        "radius_chip": max(0, min(17, int(round(_dp(dims["radius_chip"]))))),
        "radius_value": max(0, int(round(_dp(dims["radius_input"]) * 0.6))),
        "stroke_w": _dp(dims["stroke_card"]),
    }


def _rust_rgb(rgb: tuple[int, int, int]) -> str:
    return f"rgb({rgb[0]}, {rgb[1]}, {rgb[2]})"


def agent_themes_rs() -> str:
    color_fields = [
        "bg", "card", "card_border", "row", "row_border", "text", "muted",
        "faint", "accent", "accent_hover", "accent_text", "green", "red",
        "amber", "ok_bg", "ok_border", "ok_text", "warn_bg", "warn_border",
        "warn_text", "btn", "btn_hover", "btn_border", "btn_border_hover",
        "input_bg",
    ]
    out = [
        "//! Theme palettes for the native Win32 agent window.",
        "//!",
        "//! Generated by scripts/build-theme-assets.py from the same palette table",
        "//! as the Android resources. Do not edit by hand; rerun the script instead.",
        "",
        "use windows::Win32::Foundation::COLORREF;",
        "",
        "const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {",
        "    COLORREF((r as u32) | ((g as u32) << 8) | ((b as u32) << 16))",
        "}",
        "",
        "/// One selectable window theme: palette, preview swatches and corners.",
        "#[derive(Clone, Copy)]",
        "pub struct Theme {",
        "    pub id: &'static str,",
        "    pub name: &'static str,",
        "    pub name_ar: &'static str,",
        "    /// True for the light Windows 95 theme (dark caption text, light chrome).",
        "    pub light: bool,",
    ]
    for field in color_fields:
        out.append(f"    pub {field}: COLORREF,")
    out.extend([
        "    /// Four preview dots shown on the theme picker in the window.",
        "    pub swatch: [COLORREF; 4],",
        "    pub radius_card: i32,",
        "    pub radius_soft: i32,",
        "    pub radius_button: i32,",
        "    pub radius_chip: i32,",
        "    pub radius_value: i32,",
        "    /// Logical-pixel border width for cards and controls.",
        "    pub stroke_w: f32,",
        "}",
        "",
        f"pub const THEMES: [Theme; {len(THEMES)}] = [",
    ])
    for theme in THEMES:
        p = _agent_palette(theme)
        out.append("    Theme {")
        out.append(f"        id: \"{theme['id']}\",")
        out.append(f"        name: \"{theme['name']}\",")
        out.append(f"        name_ar: \"{theme['name_ar']}\",")
        out.append(f"        light: {'true' if theme.get('light') else 'false'},")
        for field in color_fields:
            out.append(f"        {field}: {_rust_rgb(p[field])},")
        swatches = ", ".join(_rust_rgb(c) for c in p["swatch"])
        out.append(f"        swatch: [{swatches}],")
        for field in ["radius_card", "radius_soft", "radius_button", "radius_chip", "radius_value"]:
            out.append(f"        {field}: {p[field]},")
        out.append(f"        stroke_w: {p['stroke_w']},")
        out.append("    },")
    out.extend([
        "];",
        "",
        "pub const DEFAULT: usize = 0;",
        "",
        "/// Maps a stored theme id (or a missing/unknown one) to a valid index.",
        "pub fn index_of(id: Option<&str>) -> usize {",
        "    id.and_then(|raw| {",
        "        let key = raw.trim();",
        "        THEMES.iter().position(|theme| theme.id.eq_ignore_ascii_case(key))",
        "    })",
        "    .unwrap_or(DEFAULT)",
        "}",
        "",
        "/// Resolves a stored theme id; missing or unknown ids fall back to Obsidian.",
        "pub fn resolve(id: Option<&str>) -> &'static Theme {",
        "    &THEMES[index_of(id)]",
        "}",
        "",
        "/// The default (Obsidian) theme.",
        "#[allow(dead_code)]",
        "pub fn default_theme() -> &'static Theme {",
        "    &THEMES[DEFAULT]",
        "}",
        "",
    ])
    return "\n".join(out)


# --------------------------------------------------------------------------
# Tiling textures (PNG, drawn at 2x and downsampled where it helps)
# --------------------------------------------------------------------------


def save_tile(img: Image.Image, name: str) -> None:
    DRAWABLE_NODPI.mkdir(parents=True, exist_ok=True)
    img.save(DRAWABLE_NODPI / name, "PNG", optimize=True)


def build_tiles() -> None:
    # Matrix: faint 24px grid with brighter crosshairs at intersections.
    s = 96
    im = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    line = (150, 200, 180, 22)
    cross = (160, 230, 200, 58)
    for p in (0, 24, 48, 72, 96):
        d.line([(p, 0), (p, s)], fill=line, width=1)
        d.line([(0, p), (s, p)], fill=line, width=1)
    for x in (0, 48, 96):
        for y in (0, 48, 96):
            d.line([(x - 3, y), (x + 3, y)], fill=cross, width=1)
            d.line([(x, y - 3), (x, y + 3)], fill=cross, width=1)
    save_tile(im, "tile_matrix.png")

    # DOS: 1px CRT scanlines.
    im = Image.new("RGBA", (4, 4), (0, 0, 0, 0))
    ImageDraw.Draw(im).line([(0, 0), (3, 0)], fill=(255, 255, 255, 12), width=1)
    save_tile(im, "tile_scanlines.png")

    # Pixel: 24px dot lattice.
    s = 48
    im = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    for x in (4, 28):
        for y in (4, 28):
            d.rectangle([x, y, x + 1, y + 1], fill=(255, 255, 255, 26))
    save_tile(im, "tile_pixel_dots.png")

    # Tactical: 16px minor grid, 64px major lines, cyan.
    s = 64
    im = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    minor = (34, 211, 238, 12)
    major = (34, 211, 238, 32)
    for p in range(0, s, 16):
        d.line([(p, 0), (p, s)], fill=minor, width=1)
        d.line([(0, p), (s, p)], fill=minor, width=1)
    d.line([(0, 0), (0, s)], fill=major, width=1)
    d.line([(0, 0), (s, 0)], fill=major, width=1)
    save_tile(im, "tile_tactical_grid.png")

    # Cockpit: opaque carbon-fibre weave.
    s = 64
    im = Image.new("RGB", (s, s), (16, 19, 22))
    px = im.load()
    for y in range(s):
        for x in range(s):
            cx, cy = x // 8, y // 8
            cell = (cx + cy) % 2
            base = (22, 26, 29) if cell else (14, 17, 20)
            # diagonal sheen inside each 8px bundle
            if cell:
                t = ((x % 8) + (y % 8)) / 14.0
            else:
                t = 1.0 - ((x % 8) + (y % 8)) / 14.0
            add = int(10 * t)
            px[x, y] = (base[0] + add, base[1] + add + 1, base[2] + add + 2)
    save_tile(im, "tile_carbon.png")

    # Synthwave: violet grid with cyan verticals.
    s = 96
    im = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    h = (192, 132, 252, 44)
    v = (34, 211, 238, 26)
    for p in range(0, s, 24):
        d.line([(0, p), (s, p)], fill=h, width=1)
        d.line([(p, 0), (p, s)], fill=v, width=1)
    save_tile(im, "tile_synthgrid.png")

    # Cyberpunk: sparse circuit traces.
    s = 160
    im = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    rnd = random.Random(950)
    trace = (34, 211, 238, 26)
    node = (34, 211, 238, 52)
    for _ in range(9):
        x = rnd.randrange(0, s, 8)
        y = rnd.randrange(0, s, 8)
        pts = [(x, y)]
        for _ in range(rnd.randint(2, 4)):
            if rnd.random() < 0.5:
                x = (x + rnd.choice([-1, 1]) * rnd.randrange(3, 9) * 8) % s
            else:
                y = (y + rnd.choice([-1, 1]) * rnd.randrange(3, 9) * 8) % s
            pts.append((x, y))
        d.line(pts, fill=trace, width=1)
        ex, ey = pts[-1]
        d.rectangle([ex - 1, ey - 1, ex + 1, ey + 1], fill=node)
        sx, sy = pts[0]
        d.rectangle([sx, sy, sx + 2, sy + 2], fill=node)
    save_tile(im, "tile_cyber_circuit.png")


# --------------------------------------------------------------------------
# Preview contact sheet
# --------------------------------------------------------------------------


def build_preview() -> None:
    DESIGN.mkdir(parents=True, exist_ok=True)
    cols, rows = 5, 2
    cw, ch, gap = 300, 210, 22
    W = cols * cw + (cols + 1) * gap
    H = rows * ch + (rows + 1) * gap + 56
    sheet = Image.new("RGB", (W, H), (8, 9, 11))
    draw = ImageDraw.Draw(sheet)
    font_path = RES / "font" / "cairo_bold.ttf"
    title_font = ImageFont.truetype(str(font_path), 28)
    name_font = ImageFont.truetype(str(font_path), 20)
    small_font = ImageFont.truetype(str(font_path), 14)
    draw.text((gap, 16), "PC Remote themes", font=title_font, fill=(241, 245, 249))
    for i, theme in enumerate(THEMES):
        t = theme["tokens"]
        col, row = i % cols, i // cols
        x = gap + col * (cw + gap)
        y = 56 + gap + row * (ch + gap)
        def c(v: str) -> tuple[int, int, int]:
            rgb = v.lstrip("#")
            if len(rgb) == 8:
                rgb = rgb[2:]
            return tuple(int(rgb[j:j + 2], 16) for j in (0, 2, 4))
        bg = c(t["bg"])
        surface = c(t["surface"])
        accent = c(t["primary"])
        accent2 = c(t["cyan"])
        # card backdrop
        draw.rounded_rectangle([x, y, x + cw, y + ch], 14, fill=bg, outline=accent2, width=2)
        # header line
        draw.rounded_rectangle([x + 18, y + 16, x + 18 + 90, y + 28], 6, fill=accent)
        draw.ellipse([x + cw - 40, y + 14, x + cw - 26, y + 28], fill=accent2)
        # inner card
        draw.rounded_rectangle([x + 18, y + 44, x + cw - 18, y + 132], 10, fill=surface, outline=c(t["stroke"]), width=2)
        for j in range(10):
            bx = x + 34 + j * 22
            colour = accent if j < 5 else (c(t["bar_bg"]))
            draw.rounded_rectangle([bx, y + 102, bx + 16, y + 112], 3, fill=colour)
        draw.rounded_rectangle([x + 34, y + 60, x + 118, y + 72], 4, fill=c(t["text_primary"]))
        draw.rounded_rectangle([x + 34, y + 80, x + 88, y + 88], 3, fill=c(t["text_muted"]))
        # power buttons row
        draw.rounded_rectangle([x + 18, y + 144, x + cw // 2 - 8, y + 170], 7, fill=c(t["danger_dim"]), outline=c(t["danger"]), width=1)
        draw.rounded_rectangle([x + cw // 2 + 8, y + 144, x + cw - 18, y + 170], 7, fill=c(t["warning_dim"]), outline=c(t["warning"]), width=1)
        # swatches
        sw = [theme["preview"][0], theme["preview"][1], theme["preview"][2], theme["preview"][3]]
        for j, col_hex in enumerate(sw):
            draw.ellipse([x + 20 + j * 20, y + 180, x + 32 + j * 20, y + 192], fill=c(col_hex), outline=(120, 120, 128))
        ref = f"img {theme['ref']}" if theme.get("ref") else "default"
        draw.text((x + cw - 76, y + 178), ref, font=small_font, fill=c(t["text_muted"]))
        # name below-handled inside top? draw on sheet under card is not possible; overlay chip
        label = theme["name"]
        bbox = draw.textbbox((0, 0), label, font=name_font)
        tw, th = bbox[2] - bbox[0], bbox[3] - bbox[1]
        pad = 8
        lx = x + 18
        ly = y + ch - th - pad * 2 - 24
        draw.rounded_rectangle([lx, ly, lx + tw + pad * 2, ly + th + pad * 2], 8, fill=(0, 0, 0))
        draw.text((lx + pad - bbox[0], ly + pad - bbox[1]), label, font=name_font, fill=(255, 255, 255))
    sheet.save(DESIGN / "preview.png", "PNG", optimize=True)


def main() -> None:
    VALUES.mkdir(parents=True, exist_ok=True)
    DRAWABLE.mkdir(parents=True, exist_ok=True)
    (VALUES / "attrs.xml").write_text(attrs_xml(), encoding="utf-8", newline="\n")
    (VALUES / "themes.xml").write_text(themes_xml(), encoding="utf-8", newline="\n")
    (JAVA / "ThemeAttrIds.kt").write_text(theme_attr_ids_kt(), encoding="utf-8", newline="\n")
    for theme in THEMES:
        path = DRAWABLE / f"bg_theme_{theme['id']}.xml"
        path.write_text(bg_drawable_xml(theme), encoding="utf-8", newline="\n")
    (AGENT_SRC / "themes.rs").write_text(agent_themes_rs(), encoding="utf-8", newline="\n")
    build_tiles()
    build_preview()
    from theme_dashboards import build_dashboards
    dashboards = build_dashboards(RES / "layout", THEMES)
    print(f"themes: {len(THEMES)} -> {VALUES / 'themes.xml'}")
    print(f"attr ids -> {JAVA / 'ThemeAttrIds.kt'}")
    print(f"backdrops: {len(THEMES)} -> {DRAWABLE / 'bg_theme_*.xml'}")
    print(f"agent themes -> {AGENT_SRC / 'themes.rs'}")
    print(f"tiles: 7 -> {DRAWABLE_NODPI}")
    print(f"dashboards: {dashboards} -> {RES / 'layout'}")
    print(f"preview -> {DESIGN / 'preview.png'}")


if __name__ == "__main__":
    main()
