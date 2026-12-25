from __future__ import annotations

import os
import subprocess
import sys
import time

import pytest
from fastapi.testclient import TestClient
from starlette.websockets import WebSocketDisconnect

from pc_remote_agent.app import create_app
from pc_remote_agent.config import ConfigStore
from pc_remote_agent.remote_ops import RemoteController, ScreenCapturer
from pc_remote_agent.security import LoginThrottle


def test_public_endpoints(client):
    assert client.get("/").status_code == 200
    ping = client.get("/api/ping")
    assert ping.status_code == 200
    assert ping.json()["status"] == "ok"
    assert ping.json()["app"] == "PC Remote Agent"


def test_protected_endpoints_need_token(client):
    assert client.get("/api/system").status_code == 401
    assert client.get("/api/disks").status_code == 401
    assert client.get("/api/processes").status_code == 401
    assert client.post("/api/processes/1234/kill").status_code == 401
    assert client.post("/api/power", json={"action": "lock"}).status_code == 401
    assert client.get("/api/system", headers={"X-Auth-Token": "nope"}).status_code == 401


def test_login_rejects_wrong_pin_then_accepts(client):
    bad = client.post("/api/login", json={"pin": "999999"})
    assert bad.status_code == 401
    good = client.post("/api/login", json={"pin": "123456"})
    assert good.status_code == 200
    body = good.json()
    assert len(body["token"]) >= 32
    assert "hostname" in body


def test_login_lockout_after_repeated_failures(client):
    for _ in range(5):
        assert client.post("/api/login", json={"pin": "000000"}).status_code == 401
    locked = client.post("/api/login", json={"pin": "123456"})
    assert locked.status_code == 429
    assert "Retry-After" in locked.headers


def test_system_disks_and_processes(client, auth):
    system = client.get("/api/system", headers=auth)
    assert system.status_code == 200
    info = system.json()
    for key in (
        "hostname",
        "os",
        "cpu_percent",
        "cpu_count",
        "memory_total",
        "memory_used",
        "memory_percent",
        "uptime_seconds",
    ):
        assert key in info
    assert 0 <= info["cpu_percent"] <= 100
    assert 0 <= info["memory_percent"] <= 100
    assert info["cpu_count"] >= 1
    assert info["memory_total"] > 0

    disks = client.get("/api/disks", headers=auth)
    assert disks.status_code == 200
    disk_list = disks.json()["disks"]
    assert isinstance(disk_list, list) and len(disk_list) >= 1
    for disk in disk_list:
        for key in ("device", "mountpoint", "label", "total", "used", "free", "percent"):
            assert key in disk
        assert disk["total"] > 0
        assert 0 <= disk["percent"] <= 100
        assert disk["used"] + disk["free"] <= disk["total"]

    procs = client.get("/api/processes", headers=auth)
    assert procs.status_code == 200
    body = procs.json()
    assert body["total"] >= 1
    assert len(body["processes"]) >= 1
    own = [p for p in body["processes"] if p["pid"] == os.getpid()]
    if own:
        assert own[0]["protected"] is True
    for proc in body["processes"]:
        assert 0 <= proc["cpu_percent"] <= 100
        assert proc["memory_bytes"] >= 0
        assert isinstance(proc["protected"], bool)
        assert proc["pid"] != 0  # system idle process is hidden

    # Sorted by CPU descending.
    cpus = [p["cpu_percent"] for p in body["processes"]]
    assert cpus == sorted(cpus, reverse=True)

    by_mem = client.get("/api/processes?sort=memory&limit=20", headers=auth).json()
    assert by_mem["sort"] == "memory"
    assert len(by_mem["processes"]) <= 20
    mems = [p["memory_bytes"] for p in by_mem["processes"]]
    assert mems == sorted(mems, reverse=True)

    by_name = client.get("/api/processes?sort=name&limit=500", headers=auth).json()
    names = [p["name"].lower() for p in by_name["processes"]]
    assert names == sorted(names)

    filtered = client.get(
        "/api/processes", params={"query": "python"}, headers=auth
    ).json()
    assert filtered["total"] <= body["total"]
    assert all(
        "python" in p["name"].lower() or str(p["pid"]) == "python"
        for p in filtered["processes"]
    )

    assert client.get("/api/processes?sort=bogus", headers=auth).status_code == 400
    assert client.get("/api/processes?limit=0", headers=auth).status_code == 422


def test_dry_run_process_kill_does_not_kill(client, auth):
    dummy = subprocess.Popen([sys.executable, "-c", "import time; time.sleep(60)"])
    try:
        time.sleep(0.3)
        response = client.post(f"/api/processes/{dummy.pid}/kill", headers=auth)
        assert response.status_code == 200
        body = response.json()
        assert body["dry_run"] is True
        assert dummy.poll() is None  # still running

        # Protected processes are refused even in dry-run.
        assert client.post(f"/api/processes/{os.getpid()}/kill", headers=auth).status_code == 403
        if os.name == "nt":
            assert client.post("/api/processes/4/kill", headers=auth).status_code == 403
        assert client.post("/api/processes/99999999/kill", headers=auth).status_code == 404
    finally:
        dummy.terminate()
        dummy.wait(timeout=5)


def test_real_kill_process_function():
    from pc_remote_agent.system_ops import OperationError, kill_process, protection_reason

    dummy = subprocess.Popen([sys.executable, "-c", "import time; time.sleep(60)"])
    try:
        time.sleep(0.3)
        result = kill_process(dummy.pid)
        assert result["ok"] is True
        assert result["pid"] == dummy.pid
        assert dummy.wait(timeout=5) is not None
    finally:
        if dummy.poll() is None:
            dummy.kill()
            dummy.wait(timeout=5)

    with pytest.raises(OperationError) as exc:
        kill_process(os.getpid())
    assert exc.value.status_code == 403
    assert protection_reason(4, "System") is not None
    assert protection_reason(123, "explorer.exe") is not None
    assert protection_reason(123, "chrome.exe") is None


@pytest.mark.parametrize(
    "action,expected",
    [
        ("shutdown", "shutdown"),
        ("restart", "/r"),
        ("cancel", "/a"),
        ("lock", "lock"),
    ],
)
def test_dry_run_power_actions(client, auth, action, expected):
    response = client.post("/api/power", json={"action": action}, headers=auth)
    assert response.status_code == 200, response.text
    body = response.json()
    assert body["ok"] is True
    assert body["dry_run"] is True
    if expected == "lock":
        assert "lock" in body["message"].lower()
    else:
        assert expected in " ".join(body["command"])


def test_invalid_power_action(client, auth):
    assert client.post("/api/power", json={"action": "format"}, headers=auth).status_code == 400
    assert client.post("/api/power", json={"action": ""}, headers=auth).status_code == 400


def test_real_power_action_is_not_executed_in_dry_run():
    from pc_remote_agent.system_ops import _power_command, power_action

    assert _power_command("shutdown")[:2] == ["shutdown", "/s"]
    assert _power_command("restart")[:2] == ["shutdown", "/r"]
    assert _power_command("cancel") == ["shutdown", "/a"]
    # Dry-run must not invoke any external command.
    result = power_action("shutdown", dry_run=True)
    assert result["dry_run"] is True


def test_screen_capture_returns_resized_jpeg(env):
    from io import BytesIO

    from PIL import Image

    frame = env.capturer.grab_jpeg()
    assert frame[:2] == b"\xff\xd8"
    assert frame[-2:] == b"\xff\xd9"
    image = Image.open(BytesIO(frame))
    assert image.format == "JPEG"
    assert 0 < image.width <= 640


def test_websocket_streams_frames_and_accepts_commands(client, env):
    login = client.post("/api/login", json={"pin": "123456"})
    token = login.json()["token"]
    with client.websocket_connect(f"/ws/screen?token={token}") as ws:
        frame = ws.receive_bytes()
        assert frame[:2] == b"\xff\xd8"
        assert len(frame) > 500
        ws.send_json({"type": "click", "x": 0.5, "y": 0.5})
        ws.send_json({"type": "hotkey", "keys": ["alt", "tab"]})
        ws.send_json({"type": "bogus"})  # ignored, connection stays alive
        second = ws.receive_bytes()
        assert second[:2] == b"\xff\xd8"
        deadline = time.time() + 3
        while time.time() < deadline:
            if len(env.controller.actions) >= 2:
                break
            time.sleep(0.05)
        assert {"type": "click", "x": 960, "y": 540, "button": "left", "clicks": 1} in env.controller.actions
        assert {"type": "hotkey", "keys": ["alt", "tab"]} in env.controller.actions


def test_websocket_rejects_bad_token(client):
    with client.websocket_connect("/ws/screen?token=wrong") as ws:
        with pytest.raises(WebSocketDisconnect) as exc:
            ws.receive_bytes()
        assert exc.value.code == 4401


def test_old_token_invalid_after_new_login(client, auth):
    assert client.get("/api/system", headers=auth).status_code == 200
    second = client.post("/api/login", json={"pin": "123456"})
    assert second.status_code == 200
    assert client.get("/api/system", headers=auth).status_code == 401
    new_headers = {"X-Auth-Token": second.json()["token"]}
    assert client.get("/api/system", headers=new_headers).status_code == 200
