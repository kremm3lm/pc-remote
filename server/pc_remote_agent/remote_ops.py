"""Remote screen capture and mouse/keyboard input for the agent."""

from __future__ import annotations

import io
import logging
import math
import threading
import time
from typing import Any

logger = logging.getLogger("pc_remote_agent.remote")

BUTTONS = {"left", "right", "middle"}

# Keyboard keys the phone is allowed to send. Text is typed through the
# clipboard (works with Arabic and other non-Latin layouts), while these keys
# cover navigation, editing, function keys and media controls.
_LETTERS = set("abcdefghijklmnopqrstuvwxyz")
_DIGITS = set("0123456789")
_ALLOWED_KEYS = (
    _LETTERS
    | _DIGITS
    | {
        "space",
        "enter",
        "return",
        "tab",
        "esc",
        "escape",
        "backspace",
        "delete",
        "del",
        "insert",
        "up",
        "down",
        "left",
        "right",
        "home",
        "end",
        "pageup",
        "pagedown",
        "capslock",
        "numlock",
        "scrolllock",
        "printscreen",
        "pause",
        "apps",
        "win",
        "winleft",
        "winright",
        "ctrl",
        "ctrlleft",
        "ctrlright",
        "alt",
        "altleft",
        "altright",
        "shift",
        "shiftleft",
        "shiftright",
        "volumeup",
        "volumedown",
        "volumemute",
        "playpause",
        "nexttrack",
        "prevtrack",
        "f1",
        "f2",
        "f3",
        "f4",
        "f5",
        "f6",
        "f7",
        "f8",
        "f9",
        "f10",
        "f11",
        "f12",
    }
)
_ALIASES = {
    "return": "enter",
    "escape": "esc",
    "del": "delete",
    "winleft": "win",
    "winright": "win",
    "ctrlleft": "ctrl",
    "ctrlright": "ctrl",
    "altleft": "alt",
    "altright": "alt",
    "shiftleft": "shift",
    "shiftright": "shift",
}
_MODIFIERS = {"ctrl", "alt", "shift", "win"}


class CommandError(ValueError):
    """Invalid remote-control command from a client."""


class RemoteController:
    """Validates phone commands and applies them to Windows input."""

    def __init__(self, dry_run: bool = False, pg: Any = None, clipboard: Any = None):
        self.dry_run = dry_run
        self.actions: list[dict[str, Any]] = []  # recorded in dry-run/tests
        if pg is None:
            import pyautogui

            pg = pyautogui
            pg.FAILSAFE = False
            pg.PAUSE = 0.0
        self.pg = pg
        self._clipboard = clipboard
        self._input_lock = threading.Lock()

    # ------------------------------------------------------------------ helpers
    @staticmethod
    def _normalize_key(raw: Any) -> str:
        key = str(raw or "").strip().lower()
        key = _ALIASES.get(key, key)
        if key not in _ALLOWED_KEYS:
            raise CommandError(f"Unsupported key: {raw!r}")
        return key

    @staticmethod
    def _unit(value: Any) -> float:
        try:
            number = float(value)
        except (TypeError, ValueError) as exc:
            raise CommandError("Invalid coordinate") from exc
        if not math.isfinite(number):
            raise CommandError("Invalid coordinate")
        return min(1.0, max(0.0, number))

    def _pixel(self, x: Any, y: Any) -> tuple[int, int]:
        ux, uy = self._unit(x), self._unit(y)
        width, height = self.pg.size()
        px = int(round(ux * max(0, int(width) - 1)))
        py = int(round(uy * max(0, int(height) - 1)))
        return px, py

    def _record(self, action: dict[str, Any]) -> None:
        self.actions.append(action)
        if len(self.actions) > 200:
            del self.actions[:100]

    def _clipboard_module(self) -> Any:
        if self._clipboard is None:
            import pyperclip

            self._clipboard = pyperclip
        return self._clipboard

    def _paste_text(self, text: str) -> None:
        try:
            clip = self._clipboard_module()
            previous: str | None = None
            try:
                previous = clip.paste()
            except Exception:
                previous = None
            clip.copy(text)
            self.pg.hotkey("ctrl", "v")
            if previous is not None:
                time.sleep(0.2)
                try:
                    clip.copy(previous)
                except Exception:
                    logger.debug("Could not restore previous clipboard content")
        except Exception as exc:
            # pyautogui.write cannot type non-ASCII text; only use it as a
            # fallback for plain ASCII when the clipboard is unavailable.
            if text.isascii():
                self.pg.write(text, interval=0.01)
            else:
                raise CommandError("Clipboard is unavailable for text input") from exc

    # ----------------------------------------------------------------- execute
    def execute(self, command: dict[str, Any]) -> dict[str, Any]:
        if not isinstance(command, dict):
            raise CommandError("Command must be a JSON object")
        ctype = str(command.get("type") or "")

        if ctype == "mouse_move":
            x, y = self._pixel(command.get("x"), command.get("y"))
            if self.dry_run:
                self._record({"type": ctype, "x": x, "y": y})
            else:
                with self._input_lock:
                    self.pg.moveTo(x, y)
            return {"ok": True}

        if ctype == "click":
            x, y = self._pixel(command.get("x"), command.get("y"))
            button = str(command.get("button") or "left").lower()
            if button not in BUTTONS:
                raise CommandError("Invalid mouse button")
            try:
                clicks = int(command.get("clicks", 1))
            except (TypeError, ValueError) as exc:
                raise CommandError("Invalid click count") from exc
            clicks = max(1, min(2, clicks))
            if self.dry_run:
                self._record(
                    {"type": ctype, "x": x, "y": y, "button": button, "clicks": clicks}
                )
            else:
                with self._input_lock:
                    self.pg.click(
                        x, y, clicks=clicks, interval=0.08 if clicks > 1 else 0.0, button=button
                    )
            return {"ok": True}

        if ctype in {"mouse_down", "mouse_up"}:
            if ctype == "mouse_down":
                x, y = self._pixel(command.get("x"), command.get("y"))
                if self.dry_run:
                    self._record({"type": ctype, "x": x, "y": y})
                else:
                    with self._input_lock:
                        self.pg.moveTo(x, y)
                        self.pg.mouseDown(button="left")
            else:
                if self.dry_run:
                    self._record({"type": ctype})
                else:
                    with self._input_lock:
                        self.pg.mouseUp(button="left")
            return {"ok": True}

        if ctype == "scroll":
            try:
                steps = int(round(float(command.get("amount", 0))))
            except (TypeError, ValueError) as exc:
                raise CommandError("Invalid scroll amount") from exc
            steps = max(-30, min(30, steps))
            if self.dry_run:
                self._record({"type": ctype, "amount": steps})
            elif steps:
                with self._input_lock:
                    self.pg.scroll(steps)
            return {"ok": True}

        if ctype == "text":
            text = command.get("text")
            if not isinstance(text, str) or not text:
                raise CommandError("Text must be a non-empty string")
            if len(text) > 2000:
                raise CommandError("Text is too long (max 2000 characters)")
            if self.dry_run:
                self._record({"type": ctype, "length": len(text)})
            else:
                with self._input_lock:
                    self._paste_text(text)
            return {"ok": True}

        if ctype == "key":
            key = self._normalize_key(command.get("key"))
            if self.dry_run:
                self._record({"type": ctype, "key": key})
            else:
                with self._input_lock:
                    self.pg.press(key)
            return {"ok": True}

        if ctype == "hotkey":
            raw_keys = command.get("keys")
            if not isinstance(raw_keys, list) or not (1 <= len(raw_keys) <= 4):
                raise CommandError("Hotkey needs 1-4 keys")
            keys = [self._normalize_key(k) for k in raw_keys]
            if len(keys) < 2 or not any(k in _MODIFIERS for k in keys):
                raise CommandError("Hotkey needs a modifier plus another key")
            if self.dry_run:
                self._record({"type": ctype, "keys": keys})
            else:
                with self._input_lock:
                    self.pg.hotkey(*keys)
            return {"ok": True}

        raise CommandError(f"Unknown command type: {ctype!r}")


class ScreenCapturer:
    """Grabs the primary display and encodes it as a JPEG (thread-safe)."""

    def __init__(self, max_width: int = 1280, jpeg_quality: int = 60):
        self.max_width = max(480, min(2560, int(max_width)))
        self.jpeg_quality = max(25, min(90, int(jpeg_quality)))
        self._local = threading.local()

    def _mss(self) -> Any:
        sct = getattr(self._local, "sct", None)
        if sct is None:
            import mss

            sct = mss.MSS()
            self._local.sct = sct
        return sct

    def grab_jpeg(self) -> bytes:
        from PIL import Image

        sct = self._mss()
        monitor = sct.monitors[1]  # primary monitor
        raw = sct.grab(monitor)
        image = Image.frombytes("RGB", raw.size, raw.bgra, "raw", "BGRX")
        if image.width > self.max_width:
            new_height = max(1, int(round(image.height * self.max_width / image.width)))
            image = image.resize((self.max_width, new_height), Image.Resampling.BILINEAR)
        buffer = io.BytesIO()
        image.save(buffer, format="JPEG", quality=self.jpeg_quality, optimize=False)
        return buffer.getvalue()
