"""FastAPI application for the PC Remote Agent."""

from __future__ import annotations

import asyncio
import json
import logging
import math
import socket
import threading
import time
from typing import Annotated, Any

from fastapi import (
    Depends,
    FastAPI,
    Header,
    HTTPException,
    Query,
    Request,
    WebSocket,
    WebSocketDisconnect,
)
from fastapi.responses import JSONResponse, PlainTextResponse
from pydantic import BaseModel, Field

from . import APP_NAME, __version__
from .config import AgentConfig, ConfigStore, verify_secret, verify_token
from .remote_ops import CommandError, RemoteController, ScreenCapturer
from .security import LoginThrottle
from .system_ops import (
    DEFAULT_PROCESS_LIMIT,
    MAX_PROCESS_LIMIT,
    POWER_ACTIONS,
    OperationError,
    get_disks,
    get_system_info,
    kill_process,
    list_processes,
    power_action,
)

logger = logging.getLogger("pc_remote_agent")


class LoginRequest(BaseModel):
    pin: str = Field(min_length=1, max_length=64)


class PowerRequest(BaseModel):
    action: str


class AppState:
    def __init__(
        self,
        store: ConfigStore,
        config: AgentConfig,
        dry_run: bool,
        controller: RemoteController | None = None,
        capturer: ScreenCapturer | None = None,
        throttle: LoginThrottle | None = None,
    ):
        self.store = store
        self.config = config
        self.dry_run = dry_run
        self.controller = controller or RemoteController(dry_run=dry_run)
        self.capturer = capturer or ScreenCapturer(
            max_width=config.max_width, jpeg_quality=config.jpeg_quality
        )
        self.throttle = throttle or LoginThrottle()
        self.config_lock = threading.RLock()


def _http_error(exc: OperationError) -> HTTPException:
    return HTTPException(status_code=exc.status_code, detail=exc.detail)


def create_app(
    store: ConfigStore,
    config: AgentConfig,
    dry_run: bool = False,
    controller: RemoteController | None = None,
    capturer: ScreenCapturer | None = None,
    throttle: LoginThrottle | None = None,
) -> FastAPI:
    app = FastAPI(
        title=APP_NAME,
        version=__version__,
        docs_url=None,
        redoc_url=None,
        openapi_url=None,
    )
    app.state.pc_remote = AppState(
        store=store,
        config=config,
        dry_run=dry_run,
        controller=controller,
        capturer=capturer,
        throttle=throttle,
    )

    def state_of(request: Request) -> AppState:
        return request.app.state.pc_remote

    def require_auth(
        request: Request,
        x_auth_token: Annotated[str | None, Header(alias="X-Auth-Token")] = None,
    ) -> None:
        state = state_of(request)
        if not verify_token(state.config, x_auth_token):
            raise HTTPException(
                status_code=401,
                detail="Invalid or expired session. Please sign in again.",
            )

    # ------------------------------------------------------------- public API
    @app.get("/", response_class=PlainTextResponse)
    def root() -> str:
        return f"{APP_NAME} {__version__} is running. Use the PC Remote Android app to connect."

    @app.get("/api/ping")
    def ping() -> dict[str, Any]:
        return {"app": APP_NAME, "version": __version__, "status": "ok"}

    @app.post("/api/login")
    def login(payload: LoginRequest, request: Request) -> dict[str, Any]:
        state = state_of(request)
        client = request.client.host if request.client else "unknown"
        wait = state.throttle.retry_after(client)
        if wait > 0:
            seconds = int(math.ceil(wait))
            raise HTTPException(
                status_code=429,
                detail=f"Too many attempts. Try again in {seconds} seconds.",
                headers={"Retry-After": str(seconds)},
            )
        pin = payload.pin.strip()
        if not verify_secret(pin, state.config.pin_hash):
            state.throttle.record_failure(client)
            raise HTTPException(status_code=401, detail="Incorrect PIN")
        state.throttle.record_success(client)
        with state.config_lock:
            token = state.store.issue_token(state.config)
        return {"token": token, "hostname": socket.gethostname(), "version": __version__}

    # -------------------------------------------------------- authenticated API
    @app.get("/api/system", dependencies=[Depends(require_auth)])
    def api_system() -> dict[str, Any]:
        return get_system_info()

    @app.get("/api/disks", dependencies=[Depends(require_auth)])
    def api_disks() -> dict[str, Any]:
        return {"disks": get_disks()}

    @app.get("/api/processes", dependencies=[Depends(require_auth)])
    def api_processes(
        sort: str = Query(default="cpu"),
        query: str = Query(default="", max_length=64),
        limit: int = Query(default=DEFAULT_PROCESS_LIMIT, ge=1, le=MAX_PROCESS_LIMIT),
    ) -> dict[str, Any]:
        try:
            return list_processes(sort=sort, query=query, limit=limit)
        except OperationError as exc:
            raise _http_error(exc) from exc

    @app.post("/api/processes/{pid}/kill", dependencies=[Depends(require_auth)])
    def api_kill_process(pid: int, request: Request) -> dict[str, Any]:
        state = state_of(request)
        try:
            return kill_process(pid, dry_run=state.dry_run)
        except OperationError as exc:
            raise _http_error(exc) from exc

    @app.post("/api/power", dependencies=[Depends(require_auth)])
    def api_power(payload: PowerRequest, request: Request) -> dict[str, Any]:
        state = state_of(request)
        action = (payload.action or "").strip().lower()
        if action not in POWER_ACTIONS:
            raise HTTPException(
                status_code=400,
                detail="action must be shutdown, restart, lock or cancel",
            )
        try:
            return power_action(action, dry_run=state.dry_run)
        except OperationError as exc:
            raise _http_error(exc) from exc

    # ------------------------------------------------------------ remote screen
    @app.websocket("/ws/screen")
    async def screen_socket(websocket: WebSocket) -> None:
        state: AppState = websocket.app.state.pc_remote
        await websocket.accept()
        token = websocket.query_params.get("token")
        if not verify_token(state.config, token):
            await websocket.close(code=4401, reason="unauthorized")
            return

        async def send_frames() -> None:
            interval = 1.0 / max(1.0, min(20.0, float(state.config.fps)))
            while True:
                started = time.monotonic()
                frame = await asyncio.to_thread(state.capturer.grab_jpeg)
                await websocket.send_bytes(frame)
                delay = interval - (time.monotonic() - started)
                if delay > 0:
                    await asyncio.sleep(delay)

        async def receive_commands() -> None:
            while True:
                try:
                    raw = await websocket.receive_text()
                except WebSocketDisconnect:
                    return
                try:
                    command = json.loads(raw)
                except (TypeError, json.JSONDecodeError):
                    continue
                try:
                    await asyncio.to_thread(state.controller.execute, command)
                except CommandError as exc:
                    logger.debug("Rejected remote command: %s", exc)
                except Exception:
                    logger.exception("Remote command failed")

        tasks = [
            asyncio.create_task(send_frames(), name="screen-sender"),
            asyncio.create_task(receive_commands(), name="screen-receiver"),
        ]
        try:
            done, pending = await asyncio.wait(
                tasks, return_when=asyncio.FIRST_COMPLETED
            )
            for task in pending:
                task.cancel()
            await asyncio.gather(*pending, return_exceptions=True)
            for task in done:
                exc = task.exception()
                if exc is not None and not isinstance(exc, WebSocketDisconnect):
                    logger.info("Screen session ended: %s", exc)
        finally:
            for task in tasks:
                if not task.done():
                    task.cancel()
            await asyncio.gather(*tasks, return_exceptions=True)

    return app


def error_response(status_code: int, detail: str) -> JSONResponse:
    return JSONResponse(status_code=status_code, content={"detail": detail})
