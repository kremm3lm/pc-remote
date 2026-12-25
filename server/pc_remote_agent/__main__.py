"""Entry point: python -m pc_remote_agent [options]."""

from __future__ import annotations

import argparse
import logging
import sys
from pathlib import Path

import uvicorn

from . import APP_NAME, __version__
from .app import create_app
from .config import ConfigError, ConfigStore, DEFAULT_CONFIG_PATH
from .system_ops import get_lan_urls


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        prog="pc_remote_agent",
        description="PC Remote Agent - control this Windows PC from your Android phone.",
    )
    parser.add_argument("--host", default=None, help="Bind address (default: 0.0.0.0)")
    parser.add_argument("--port", type=int, default=None, help="Port (default: 8765)")
    parser.add_argument(
        "--pin",
        default=None,
        help="Set a new 4-12 digit pairing PIN and save it (e.g. --pin 246810)",
    )
    parser.add_argument(
        "--config",
        default=None,
        help=f"Path to config file (default: {DEFAULT_CONFIG_PATH})",
    )
    parser.add_argument(
        "--dry-run",
        action="store_true",
        help="Safe demo mode: stream screen and show stats, but do not control input, close processes or power off",
    )
    parser.add_argument("--fps", type=float, default=None, help="Screen stream FPS (default: 10)")
    parser.add_argument(
        "--max-width", type=int, default=None, help="Max stream width in pixels (default: 1280)"
    )
    parser.add_argument("--quality", type=int, default=None, help="JPEG quality 25-90 (default: 60)")
    return parser


def _configure_logging() -> None:
    logging.basicConfig(
        level=logging.INFO,
        format="%(asctime)s  %(levelname)-7s %(name)s: %(message)s",
        datefmt="%H:%M:%S",
    )
    logging.getLogger("pc_remote_agent").setLevel(logging.INFO)


def _print_banner(config, shown_pin: str | None, dry_run: bool) -> None:
    line = "=" * 62
    print(line)
    print(f"  {APP_NAME} {__version__}")
    print(line)
    if shown_pin:
        print(f"  Pairing PIN : {shown_pin}")
        print("  (Write this PIN down. Only its hash is stored on disk.)")
    else:
        print("  Pairing PIN : unchanged (use  --pin 1234  to set a new one)")
    print()
    print("  Enter this address in the phone app:")
    print(f"    Local : http://127.0.0.1:{config.port}")
    if config.host in ("0.0.0.0", "::", ""):
        urls = get_lan_urls(config.port)
        for url in urls:
            print(f"    Phone : {url}")
        if not urls:
            print("    Phone : (no LAN address found - check Wi-Fi / network)")
    elif not config.host.startswith("127."):
        print(f"    Phone : http://{config.host}:{config.port}")
    print()
    if dry_run:
        print("  !! DRY-RUN MODE: no input, process closing or power action is executed.")
        print()
    print("  Keep this window open while using the phone app. Press Ctrl+C to stop.")
    print(line, flush=True)


def main(argv: list[str] | None = None) -> int:
    args = build_parser().parse_args(argv)
    _configure_logging()

    store = ConfigStore(args.config)
    try:
        config, shown_pin = store.prepare(args.pin)
    except ConfigError as exc:
        print(f"Configuration error: {exc}", file=sys.stderr)
        return 2

    if args.host is not None:
        config.host = args.host
    if args.port is not None:
        if not 1 <= args.port <= 65535:
            print("Port must be between 1 and 65535", file=sys.stderr)
            return 2
        config.port = args.port
    if args.fps is not None:
        config.fps = max(1.0, min(20.0, float(args.fps)))
    if args.max_width is not None:
        config.max_width = max(480, min(2560, int(args.max_width)))
    if args.quality is not None:
        config.jpeg_quality = max(25, min(90, int(args.quality)))

    app = create_app(store=store, config=config, dry_run=args.dry_run)
    _print_banner(config, shown_pin, args.dry_run)
    uvicorn.run(
        app,
        host=config.host,
        port=config.port,
        log_level="info",
        access_log=False,
        ws_ping_interval=20,
        ws_ping_timeout=20,
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
