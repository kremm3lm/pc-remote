from __future__ import annotations

import json
import os
import subprocess
import sys
import time
from types import SimpleNamespace

import pytest
from fastapi.testclient import TestClient

from pc_remote_agent.app import create_app
from pc_remote_agent.config import ConfigStore
from pc_remote_agent.remote_ops import RemoteController, ScreenCapturer
from pc_remote_agent.security import LoginThrottle


@pytest.fixture
def env(tmp_path):
    store = ConfigStore(tmp_path / "agent_config.json")
    config, pin = store.prepare("123456")
    controller = RemoteController(dry_run=True)
    capturer = ScreenCapturer(max_width=640, jpeg_quality=40)
    throttle = LoginThrottle(max_attempts=5, lock_seconds=5.0)
    app = create_app(
        store=store,
        config=config,
        dry_run=True,
        controller=controller,
        capturer=capturer,
        throttle=throttle,
    )
    return SimpleNamespace(
        app=app,
        store=store,
        config=config,
        pin=pin,
        controller=controller,
        capturer=capturer,
        throttle=throttle,
        path=tmp_path / "agent_config.json",
    )


@pytest.fixture
def client(env):
    with TestClient(env.app) as c:
        yield c


@pytest.fixture
def auth(client):
    response = client.post("/api/login", json={"pin": "123456"})
    assert response.status_code == 200, response.text
    token = response.json()["token"]
    return {"X-Auth-Token": token}
