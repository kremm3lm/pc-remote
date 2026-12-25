"""Small security helpers: login throttling against PIN brute force."""

from __future__ import annotations

import threading
import time
from typing import Callable


class LoginThrottle:
    """Allows a few failed PIN attempts per client before a short lockout."""

    def __init__(
        self,
        max_attempts: int = 5,
        lock_seconds: float = 30.0,
        reset_after: float = 600.0,
        clock: Callable[[], float] = time.monotonic,
    ):
        self.max_attempts = max_attempts
        self.lock_seconds = lock_seconds
        self.reset_after = reset_after
        self._clock = clock
        self._lock = threading.Lock()
        # ip -> {"failures": int, "last": float, "locked_until": float}
        self._state: dict[str, dict[str, float]] = {}

    def retry_after(self, client: str) -> float:
        """Seconds remaining in lockout, or 0 if the client may try again."""
        now = self._clock()
        with self._lock:
            entry = self._state.get(client)
            if not entry:
                return 0.0
            remaining = entry.get("locked_until", 0.0) - now
            return max(0.0, remaining)

    def record_failure(self, client: str) -> None:
        now = self._clock()
        with self._lock:
            entry = self._state.get(client)
            if not entry or now - entry.get("last", 0.0) > self.reset_after:
                entry = {"failures": 0, "last": now, "locked_until": 0.0}
            entry["failures"] = entry.get("failures", 0) + 1
            entry["last"] = now
            if entry["failures"] >= self.max_attempts:
                entry["failures"] = 0
                entry["locked_until"] = now + self.lock_seconds
            self._state[client] = entry

    def record_success(self, client: str) -> None:
        with self._lock:
            self._state.pop(client, None)
