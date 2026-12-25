"""Configuration storage for the PC Remote agent.

The config file only stores SHA-256 hashes of the PIN and the active session
token, never their plaintext values. The PIN is printed once when generated.
"""

from __future__ import annotations

import hashlib
import hmac
import json
import os
import secrets
import threading
from dataclasses import asdict, dataclass
from pathlib import Path
from typing import Any

DEFAULT_CONFIG_PATH = Path(__file__).resolve().parent.parent / "agent_config.json"
MIN_PIN_LENGTH = 4
MAX_PIN_LENGTH = 12


class ConfigError(ValueError):
    """Raised when the configuration or a supplied PIN is invalid."""


def hash_secret(secret: str) -> str:
    return hashlib.sha256(f"pc-remote:v1:{secret}".encode("utf-8")).hexdigest()


def verify_secret(secret: str, expected_hash: str) -> bool:
    if not secret or not expected_hash:
        return False
    return hmac.compare_digest(hash_secret(secret), expected_hash)


def new_token() -> str:
    return secrets.token_urlsafe(32)


def new_pin() -> str:
    return f"{secrets.randbelow(1_000_000):06d}"


def validate_pin(pin: str) -> str:
    pin = str(pin).strip()
    if not pin.isascii() or not pin.isdigit() or not (MIN_PIN_LENGTH <= len(pin) <= MAX_PIN_LENGTH):
        raise ConfigError(
            f"PIN must be {MIN_PIN_LENGTH}-{MAX_PIN_LENGTH} digits (numbers only)."
        )
    return pin


@dataclass
class AgentConfig:
    host: str = "0.0.0.0"
    port: int = 8765
    pin_hash: str = ""
    token_hash: str = ""
    fps: float = 10.0
    max_width: int = 1280
    jpeg_quality: int = 60

    @classmethod
    def from_dict(cls, data: dict[str, Any]) -> "AgentConfig":
        defaults = cls()
        return cls(
            host=str(data.get("host", defaults.host)),
            port=int(data.get("port", defaults.port)),
            pin_hash=str(data.get("pin_hash", "")),
            token_hash=str(data.get("token_hash", "")),
            fps=float(data.get("fps", defaults.fps)),
            max_width=int(data.get("max_width", defaults.max_width)),
            jpeg_quality=int(data.get("jpeg_quality", defaults.jpeg_quality)),
        )


class ConfigStore:
    """Loads/saves the agent config and issues session tokens."""

    def __init__(self, path: str | os.PathLike[str] | None = None):
        self.path = Path(path) if path else DEFAULT_CONFIG_PATH
        self._lock = threading.RLock()

    def load(self) -> AgentConfig:
        if not self.path.exists():
            return AgentConfig()
        try:
            data = json.loads(self.path.read_text(encoding="utf-8"))
        except (OSError, json.JSONDecodeError) as exc:
            raise ConfigError(f"Cannot read config file {self.path}: {exc}") from exc
        return AgentConfig.from_dict(data)

    def save(self, config: AgentConfig) -> None:
        self.path.parent.mkdir(parents=True, exist_ok=True)
        tmp = self.path.with_suffix(self.path.suffix + ".tmp")
        tmp.write_text(
            json.dumps(asdict(config), indent=2, ensure_ascii=False), encoding="utf-8"
        )
        os.replace(tmp, self.path)

    def prepare(self, pin: str | None = None) -> tuple[AgentConfig, str | None]:
        """Load config or create it. Returns (config, plain_pin_if_known).

        ``plain_pin`` is returned only when a NEW pin was generated or supplied
        via ``--pin``. Otherwise it is ``None`` because only its hash is stored.
        """
        with self._lock:
            config = self.load()
            shown_pin: str | None = None
            changed = not self.path.exists()
            if pin is not None:
                clean = validate_pin(pin)
                config.pin_hash = hash_secret(clean)
                shown_pin = clean
                changed = True
            elif not config.pin_hash:
                clean = new_pin()
                config.pin_hash = hash_secret(clean)
                shown_pin = clean
                changed = True
            if changed:
                self.save(config)
            return config, shown_pin

    def issue_token(self, config: AgentConfig) -> str:
        """Create a fresh session token, persist its hash and return plaintext."""
        with self._lock:
            token = new_token()
            config.token_hash = hash_secret(token)
            self.save(config)
            return token


def verify_token(config: AgentConfig, token: str | None) -> bool:
    token = token or ""
    return verify_secret(token, config.token_hash)
