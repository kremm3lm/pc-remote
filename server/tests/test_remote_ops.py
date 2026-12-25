from __future__ import annotations

import pytest

from pc_remote_agent.remote_ops import CommandError, RemoteController


class FakePg:
    def __init__(self, size=(1920, 1080)):
        self._size = size
        self.calls = []

    def size(self):
        return self._size

    def moveTo(self, *args, **kwargs):
        self.calls.append(("moveTo", args, kwargs))

    def click(self, *args, **kwargs):
        self.calls.append(("click", args, kwargs))

    def mouseDown(self, *args, **kwargs):
        self.calls.append(("mouseDown", args, kwargs))

    def mouseUp(self, *args, **kwargs):
        self.calls.append(("mouseUp", args, kwargs))

    def scroll(self, *args, **kwargs):
        self.calls.append(("scroll", args, kwargs))

    def press(self, *args, **kwargs):
        self.calls.append(("press", args, kwargs))

    def hotkey(self, *args, **kwargs):
        self.calls.append(("hotkey", args, kwargs))

    def write(self, *args, **kwargs):
        self.calls.append(("write", args, kwargs))


class FakeClipboard:
    def __init__(self, initial="old"):
        self.value = initial
        self.copied = []

    def paste(self):
        return self.value

    def copy(self, text):
        self.value = text
        self.copied.append(text)


@pytest.fixture
def ctl():
    pg = FakePg()
    clip = FakeClipboard()
    controller = RemoteController(dry_run=False, pg=pg, clipboard=clip)
    return controller, pg, clip


def test_click_maps_normalized_coordinates_and_clamps(ctl):
    controller, pg, _ = ctl
    controller.execute({"type": "click", "x": 0.5, "y": 0.5})
    assert pg.calls[-1] == (
        "click",
        (960, 540),
        {"clicks": 1, "interval": 0.0, "button": "left"},
    )
    controller.execute({"type": "click", "x": 2, "y": -3, "button": "right", "clicks": 9})
    name, args, kwargs = pg.calls[-1]
    assert (name, args) == ("click", (1919, 0))
    assert kwargs["button"] == "right"
    assert kwargs["clicks"] == 2
    controller.execute({"type": "click", "x": 0.25, "y": 0.75, "button": "middle"})
    assert pg.calls[-1][1] == (480, 809)


def test_move_and_drag_commands(ctl):
    controller, pg, _ = ctl
    controller.execute({"type": "mouse_move", "x": 0.1, "y": 0.2})
    controller.execute({"type": "mouse_down", "x": 0.3, "y": 0.4})
    controller.execute({"type": "mouse_move", "x": 0.6, "y": 0.7})
    controller.execute({"type": "mouse_up"})
    assert pg.calls == [
        ("moveTo", (192, 216), {}),
        ("moveTo", (576, 432), {}),
        ("mouseDown", (), {"button": "left"}),
        ("moveTo", (1151, 755), {}),
        ("mouseUp", (), {"button": "left"}),
    ]


def test_scroll_is_clamped(ctl):
    controller, pg, _ = ctl
    controller.execute({"type": "scroll", "amount": -100})
    controller.execute({"type": "scroll", "amount": 3.6})
    controller.execute({"type": "scroll", "amount": 0})
    assert pg.calls == [
        ("scroll", (-30,), {}),
        ("scroll", (4,), {}),
    ]


def test_keys_and_hotkeys_are_whitelisted(ctl):
    controller, pg, _ = ctl
    controller.execute({"type": "key", "key": "escape"})
    controller.execute({"type": "key", "key": "ENTER"})
    controller.execute({"type": "hotkey", "keys": ["alt", "tab"]})
    controller.execute({"type": "hotkey", "keys": ["winleft", "d"]})
    controller.execute({"type": "hotkey", "keys": ["ctrl", "shift", "esc"]})
    assert pg.calls == [
        ("press", ("esc",), {}),
        ("press", ("enter",), {}),
        ("hotkey", ("alt", "tab"), {}),
        ("hotkey", ("win", "d"), {}),
        ("hotkey", ("ctrl", "shift", "esc"), {}),
    ]
    for bad in (
        {"type": "key", "key": "rm -rf /"},
        {"type": "key", "key": "f13"},
        {"type": "hotkey", "keys": ["tab"]},
        {"type": "hotkey", "keys": ["ctrl"]},
        {"type": "hotkey", "keys": ["ctrl", "tab", "esc", "alt", "shift"]},
        {"type": "hotkey", "keys": ["ctrl", "nope"]},
    ):
        with pytest.raises(CommandError):
            controller.execute(bad)


def test_text_uses_clipboard_paste_and_restores_previous(ctl):
    controller, pg, clip = ctl
    controller.execute({"type": "text", "text": "مرحبا بالعالم"})
    assert clip.copied == ["مرحبا بالعالم", "old"]
    assert pg.calls == [("hotkey", ("ctrl", "v"), {})]
    with pytest.raises(CommandError):
        controller.execute({"type": "text", "text": ""})
    with pytest.raises(CommandError):
        controller.execute({"type": "text", "text": "x" * 2001})


def test_bad_commands_are_rejected(ctl):
    controller, pg, _ = ctl
    for bad in (
        None,
        [],
        {},
        {"type": "nope"},
        {"type": "click", "x": "abc", "y": 0},
        {"type": "click", "x": float("nan"), "y": 0},
        {"type": "click", "x": 0.5, "y": 0.5, "button": "laser"},
        {"type": "scroll", "amount": "lots"},
    ):
        with pytest.raises(CommandError):
            controller.execute(bad)
    assert pg.calls == []


def test_dry_run_records_without_touching_input():
    pg = FakePg()
    controller = RemoteController(dry_run=True, pg=pg, clipboard=FakeClipboard())
    controller.execute({"type": "click", "x": 0.1, "y": 0.1})
    controller.execute({"type": "mouse_move", "x": 0.2, "y": 0.2})
    controller.execute({"type": "mouse_down", "x": 0.3, "y": 0.3})
    controller.execute({"type": "mouse_up"})
    controller.execute({"type": "scroll", "amount": -5})
    controller.execute({"type": "key", "key": "enter"})
    controller.execute({"type": "hotkey", "keys": ["alt", "tab"]})
    controller.execute({"type": "text", "text": "secret"})
    assert pg.calls == []
    assert [a["type"] for a in controller.actions] == [
        "click",
        "mouse_move",
        "mouse_down",
        "mouse_up",
        "scroll",
        "key",
        "hotkey",
        "text",
    ]
