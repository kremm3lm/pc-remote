"""Windows system operations: stats, disks, processes and power actions."""

from __future__ import annotations

import ctypes
import os
import platform
import socket
import subprocess
import time
from typing import Any

import psutil

MAX_PROCESS_LIMIT = 500
DEFAULT_PROCESS_LIMIT = 150

# Core Windows processes that must never be closed from the phone. Killing
# these can crash the session or destabilise Windows.
PROTECTED_NAMES = frozenset(
    {
        "system",
        "system idle process",
        "registry",
        "memory compression",
        "secure system",
        "smss.exe",
        "csrss.exe",
        "wininit.exe",
        "services.exe",
        "lsass.exe",
        "winlogon.exe",
        "svchost.exe",
        "dwm.exe",
        "fontdrvhost.exe",
        "sihost.exe",
        "explorer.exe",
        "lsaiso.exe",
        "wudfhost.exe",
    }
)

POWER_ACTIONS = ("shutdown", "restart", "lock", "cancel")


class OperationError(Exception):
    """Error that maps directly to an HTTP status + detail message."""

    def __init__(self, status_code: int, detail: str):
        super().__init__(detail)
        self.status_code = status_code
        self.detail = detail


def protection_reason(pid: int, name: str | None) -> str | None:
    """Return why a process is protected, or None when it may be closed."""
    if pid <= 4:
        return "Critical Windows process"
    if pid == os.getpid():
        return "This is the PC Remote agent"
    clean = (name or "").strip().lower()
    if not clean.endswith(".exe") and clean:
        clean += ".exe"
    if clean in PROTECTED_NAMES:
        return "Protected Windows process"
    return None


def _safe_cpu_freq() -> float | None:
    try:
        freq = psutil.cpu_freq()
        return round(float(freq.current), 0) if freq and freq.current else None
    except Exception:
        return None


def _battery_info() -> dict[str, Any]:
    try:
        battery = psutil.sensors_battery()
    except Exception:
        battery = None
    if battery is None:
        return {"battery_percent": None, "battery_plugged": None}
    return {
        "battery_percent": round(float(battery.percent), 1),
        "battery_plugged": bool(battery.power_plugged),
    }


def _os_name() -> str:
    if platform.system() == "Windows":
        release = platform.release()
        return f"Windows {release}".strip()
    return f"{platform.system()} {platform.release()}".strip()


def get_system_info() -> dict[str, Any]:
    """Snapshot of CPU, RAM, uptime and basic machine details."""
    vm = psutil.virtual_memory()
    used = int(vm.total - vm.available)
    mem_percent = round((used / vm.total) * 100.0, 1) if vm.total else 0.0
    try:
        swap = psutil.swap_memory()
        swap_percent = round(float(swap.percent), 1)
    except Exception:
        swap_percent = 0.0
    boot_time = float(psutil.boot_time())
    try:
        user = psutil.Process(os.getpid()).username()
    except Exception:
        user = os.environ.get("USERNAME") or os.environ.get("USER") or ""
    info: dict[str, Any] = {
        "hostname": socket.gethostname(),
        "os": _os_name(),
        "os_version": platform.version(),
        "user": user,
        "cpu_percent": round(float(psutil.cpu_percent(interval=0.12)), 1),
        "cpu_count": psutil.cpu_count(logical=True) or 1,
        "cpu_physical": psutil.cpu_count(logical=False) or 1,
        "cpu_freq_mhz": _safe_cpu_freq(),
        "memory_total": int(vm.total),
        "memory_used": used,
        "memory_available": int(vm.available),
        "memory_percent": mem_percent,
        "swap_percent": swap_percent,
        "boot_time": boot_time,
        "uptime_seconds": max(0, int(time.time() - boot_time)),
    }
    info.update(_battery_info())
    return info


def get_disks() -> list[dict[str, Any]]:
    """Capacity information for mounted, ready disks (fixed + removable)."""
    disks: list[dict[str, Any]] = []
    for part in psutil.disk_partitions(all=False):
        opts = (part.opts or "").lower()
        if "cdrom" in opts and not part.fstype:
            continue
        try:
            usage = psutil.disk_usage(part.mountpoint)
        except (PermissionError, OSError):
            # Empty CD/DVD drive, disconnected network drive, etc.
            continue
        if usage.total <= 0:
            continue
        mount = part.mountpoint
        label = mount.rstrip("\\/") if os.name == "nt" else mount
        disks.append(
            {
                "device": part.device,
                "mountpoint": mount,
                "label": label or mount,
                "fstype": part.fstype,
                "total": int(usage.total),
                "used": int(usage.used),
                "free": int(usage.free),
                "percent": round(float(usage.percent), 1),
                "removable": "removable" in opts,
            }
        )
    disks.sort(key=lambda d: d["mountpoint"].lower())
    return disks


def _normalize_sort(sort: str) -> str:
    value = (sort or "cpu").strip().lower()
    if value in {"cpu", "memory", "name"}:
        return value
    raise OperationError(400, "sort must be one of: cpu, memory, name")


def list_processes(
    sort: str = "cpu",
    query: str = "",
    limit: int = DEFAULT_PROCESS_LIMIT,
) -> dict[str, Any]:
    """Return running processes sorted by CPU, memory or name.

    CPU values are normalised to the whole machine (0-100%), matching how
    total CPU usage is shown on the dashboard. Windows reports a process
    using one full core as 100% in psutil, so we divide by the core count.
    """
    sort_key = _normalize_sort(sort)
    limit = max(1, min(MAX_PROCESS_LIMIT, int(limit)))
    needle = (query or "").strip().lower()[:64]

    attrs = [
        "pid",
        "name",
        "username",
        "status",
        "create_time",
        "memory_info",
        "cpu_percent",
        "num_threads",
    ]
    # process_iter() primes cpu_percent(interval=None); wait briefly then read
    # again to get a meaningful delta for every process in this snapshot.
    procs = list(psutil.process_iter(attrs, ad_value=None))
    total_memory = int(psutil.virtual_memory().total) or 1
    cores = psutil.cpu_count(logical=True) or 1
    time.sleep(0.12)

    rows: list[dict[str, Any]] = []
    for proc in procs:
        try:
            info = dict(proc.info)
            raw_cpu = float(proc.cpu_percent(interval=None) or 0.0)
        except (psutil.NoSuchProcess, psutil.AccessDenied, psutil.ZombieProcess):
            continue
        pid = int(info.get("pid") or 0)
        if pid == 0:
            # Windows "System Idle Process" only represents idle CPU time.
            continue
        name = str(info.get("name") or f"PID {pid}")
        if needle and needle not in name.lower() and str(pid) != needle:
            continue
        mem_info = info.get("memory_info")
        rss = int(getattr(mem_info, "rss", 0) or 0) if mem_info is not None else 0
        cpu = max(0.0, min(100.0, raw_cpu / cores))
        rows.append(
            {
                "pid": pid,
                "name": name,
                "username": info.get("username"),
                "status": str(info.get("status") or ""),
                "cpu_percent": round(cpu, 1),
                "memory_bytes": rss,
                "memory_percent": round((rss / total_memory) * 100.0, 2),
                "create_time": info.get("create_time"),
                "num_threads": int(info.get("num_threads") or 0),
                "protected": protection_reason(pid, name) is not None,
            }
        )

    if sort_key == "memory":
        rows.sort(key=lambda r: (-r["memory_bytes"], r["name"].lower(), r["pid"]))
    elif sort_key == "name":
        rows.sort(key=lambda r: (r["name"].lower(), r["pid"]))
    else:
        rows.sort(
            key=lambda r: (
                -r["cpu_percent"],
                -r["memory_bytes"],
                r["name"].lower(),
                r["pid"],
            )
        )

    return {
        "processes": rows[:limit],
        "total": len(rows),
        "limit": limit,
        "sort": sort_key,
        "timestamp": time.time(),
    }


def kill_process(pid: int, dry_run: bool = False) -> dict[str, Any]:
    """Close a process. Protected/own processes are refused."""
    try:
        proc = psutil.Process(int(pid))
    except psutil.NoSuchProcess as exc:
        raise OperationError(404, "Process not found") from exc
    except psutil.AccessDenied as exc:
        raise OperationError(403, "Access denied") from exc

    try:
        name = proc.name()
    except (psutil.NoSuchProcess, psutil.AccessDenied):
        name = ""
    reason = protection_reason(int(pid), name)
    if reason:
        raise OperationError(403, f"Cannot close process: {reason}")
    if dry_run:
        return {
            "ok": True,
            "dry_run": True,
            "pid": int(pid),
            "name": name,
            "message": f"Dry run: would close {name or 'process'}",
        }

    try:
        proc.terminate()
        try:
            proc.wait(timeout=3)
        except psutil.TimeoutExpired:
            proc.kill()
            proc.wait(timeout=2)
    except psutil.NoSuchProcess as exc:
        raise OperationError(404, "Process already closed") from exc
    except psutil.AccessDenied as exc:
        raise OperationError(
            403,
            "Access denied - run the agent as administrator to close this process",
        ) from exc
    except psutil.TimeoutExpired as exc:
        raise OperationError(500, "The process did not close in time") from exc

    return {
        "ok": True,
        "pid": int(pid),
        "name": name,
        "message": f"Closed {name or 'process'}",
    }


def _power_command(action: str) -> list[str]:
    if action == "shutdown":
        return ["shutdown", "/s", "/t", "2", "/c", "PC Remote"]
    if action == "restart":
        return ["shutdown", "/r", "/t", "2", "/c", "PC Remote"]
    return ["shutdown", "/a"]


def power_action(action: str, dry_run: bool = False) -> dict[str, Any]:
    """Shut down, restart, lock or cancel a pending shutdown."""
    act = (action or "").strip().lower()
    if act not in POWER_ACTIONS:
        raise OperationError(400, "action must be shutdown, restart, lock or cancel")

    if act == "lock":
        if dry_run:
            return {
                "ok": True,
                "dry_run": True,
                "action": act,
                "message": "Dry run: would lock the workstation",
            }
        if os.name != "nt":
            raise OperationError(501, "Lock is only supported on Windows")
        try:
            locked = bool(ctypes.windll.user32.LockWorkStation())  # type: ignore[attr-defined]
        except Exception as exc:
            raise OperationError(500, f"Could not lock the workstation: {exc}") from exc
        if not locked:
            raise OperationError(500, "Could not lock the workstation")
        return {"ok": True, "action": act, "message": "Workstation locked"}

    command = _power_command(act)
    if dry_run:
        return {
            "ok": True,
            "dry_run": True,
            "action": act,
            "command": command,
            "message": f"Dry run: would run {' '.join(command)}",
        }
    if os.name != "nt":
        raise OperationError(501, "Power actions are only supported on Windows")

    flags = getattr(subprocess, "CREATE_NO_WINDOW", 0)
    try:
        result = subprocess.run(
            command,
            capture_output=True,
            text=True,
            timeout=10,
            creationflags=flags,
            check=False,
        )
    except (OSError, subprocess.TimeoutExpired) as exc:
        raise OperationError(500, f"Could not run power action: {exc}") from exc
    if result.returncode != 0:
        message = (result.stderr or result.stdout or "Power action failed").strip()
        if act == "cancel":
            raise OperationError(409, message)
        raise OperationError(500, message)

    messages = {
        "shutdown": "Shutting down in 2 seconds",
        "restart": "Restarting in 2 seconds",
        "cancel": "Shutdown cancelled",
    }
    return {"ok": True, "action": act, "message": messages[act]}


def get_lan_urls(port: int) -> list[str]:
    """Best-effort list of LAN URLs for the pairing screen."""
    addresses: list[str] = []
    try:
        for entries in psutil.net_if_addrs().values():
            for entry in entries:
                if entry.family == socket.AF_INET and entry.address:
                    ip = entry.address
                    if ip.startswith("127.") or ip.startswith("169.254."):
                        continue
                    addresses.append(ip)
    except Exception:
        pass
    if not addresses:
        try:
            sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
            sock.settimeout(0.2)
            sock.connect(("8.8.8.8", 80))
            addresses.append(sock.getsockname()[0])
            sock.close()
        except OSError:
            pass
    urls: list[str] = []
    for ip in sorted(set(addresses), key=lambda a: (not a.startswith("192.168."), a)):
        urls.append(f"http://{ip}:{port}")
    return urls
