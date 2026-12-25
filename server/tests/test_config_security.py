from __future__ import annotations

import sys
import time
from pathlib import Path

import pytest

from pc_remote_agent.config import (
    ConfigError,
    ConfigStore,
    hash_secret,
    validate_pin,
    verify_secret,
    verify_token,
)
from pc_remote_agent.security import LoginThrottle


def test_first_run_generates_pin_and_stores_only_hashes(tmp_path):
    path = tmp_path / "config.json"
    store = ConfigStore(path)
    config, pin = store.prepare()
    assert pin is not None and pin.isdigit() and len(pin) == 6
    raw = path.read_text(encoding="utf-8")
    assert pin not in raw
    assert config.pin_hash == hash_secret(pin)
    assert verify_secret(pin, config.pin_hash)
    assert not verify_secret("wrong", config.pin_hash)

    # Second run: PIN is unknown (only hash stored) but still valid.
    config2, shown = ConfigStore(path).prepare()
    assert shown is None
    assert verify_secret(pin, config2.pin_hash)


def test_set_pin_and_token_rotation(tmp_path):
    store = ConfigStore(tmp_path / "config.json")
    config, pin = store.prepare("4321")
    assert pin == "4321"
    assert verify_secret("4321", config.pin_hash)

    token1 = store.issue_token(config)
    assert verify_token(config, token1)
    assert token1 not in (tmp_path / "config.json").read_text(encoding="utf-8")

    token2 = store.issue_token(config)
    assert token2 != token1
    assert verify_token(config, token2)
    assert not verify_token(config, token1)
    assert not verify_token(config, None)
    assert not verify_token(config, "")


@pytest.mark.parametrize("bad", ["", "12", "abc1", "1234567890123", "12 34", "١٢٣٤"])
def test_invalid_pins_are_rejected(bad):
    with pytest.raises(ConfigError):
        validate_pin(bad)


def test_login_throttle_locks_and_recovers():
    now = [100.0]
    throttle = LoginThrottle(max_attempts=3, lock_seconds=10.0, clock=lambda: now[0])
    assert throttle.retry_after("1.2.3.4") == 0
    for _ in range(3):
        throttle.record_failure("1.2.3.4")
    assert throttle.retry_after("1.2.3.4") == pytest.approx(10.0)
    assert throttle.retry_after("5.6.7.8") == 0
    now[0] += 10.1
    assert throttle.retry_after("1.2.3.4") == 0

    throttle.record_failure("1.2.3.4")
    throttle.record_success("1.2.3.4")
    assert throttle.retry_after("1.2.3.4") == 0
    for _ in range(2):
        throttle.record_failure("1.2.3.4")
    assert throttle.retry_after("1.2.3.4") == 0
    throttle.record_failure("1.2.3.4")
    assert throttle.retry_after("1.2.3.4") == pytest.approx(10.0)
