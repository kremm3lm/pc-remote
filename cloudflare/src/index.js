// Cloudflare Worker entry for the PC Remote online relay.
//
// Routes:
//   POST /telegram  -> Telegram webhook (secret header checked here)
//   GET  /agent/ws  -> outbound WebSocket from the Windows Agent
//   GET  /health    -> public health check
//   GET  /updates/* -> agent + Android update manifests and files (KV UPDATES)
//
// All state, pairing logic and Telegram API calls live in one Durable Object
// (`Relay`). The bot token and webhook secret are Worker secrets, never in the
// Android app or the Agent.

import { Relay } from "./relay.js";

export { Relay };

function sameSecret(a, b) {
  if (typeof a !== "string" || typeof b !== "string" || a.length !== b.length) return false;
  let diff = 0;
  for (let i = 0; i < a.length; i++) diff |= a.charCodeAt(i) ^ b.charCodeAt(i);
  return diff === 0;
}

function relayStub(env) {
  const id = env.RELAY.idFromName("coordinator");
  return env.RELAY.get(id);
}

// In-app updates for the fresh-install bundles. Small installers are hosted in
// the free KV namespace instead of GitHub so the agent and the phone app can
// download the next version from inside the app itself.
const UPDATE_ROUTES = {
  "/updates/agent/latest.json": {
    key: "agent/latest.json",
    contentType: "application/json; charset=utf-8",
    manifest: true,
  },
  "/updates/agent/pc-remote-agent.exe": {
    key: "agent/pc-remote-agent.exe",
    contentType: "application/octet-stream",
    filename: "pc-remote-agent.exe",
  },
  "/updates/agent/PC-Remote-Setup.exe": {
    key: "agent/PC-Remote-Setup.exe",
    contentType: "application/octet-stream",
    filename: "PC-Remote-Setup.exe",
  },
  "/updates/android/latest.json": {
    key: "android/latest.json",
    contentType: "application/json; charset=utf-8",
    manifest: true,
  },
  "/updates/android/PC-Remote.apk": {
    key: "android/PC-Remote.apk",
    contentType: "application/vnd.android.package-archive",
    filename: "PC-Remote.apk",
  },
};

async function serveUpdate(request, env, pathname) {
  const spec = UPDATE_ROUTES[pathname];
  if (!spec) {
    return Response.json({ ok: false, error: "not_found" }, { status: 404 });
  }
  if (request.method !== "GET" && request.method !== "HEAD") {
    return new Response("Method not allowed", {
      status: 405,
      headers: { allow: "GET, HEAD" },
    });
  }
  if (!env.UPDATES) {
    return Response.json({ ok: false, error: "updates_unavailable" }, { status: 503 });
  }
  let value;
  try {
    value = spec.manifest
      ? await env.UPDATES.get(spec.key, { type: "text" })
      : await env.UPDATES.get(spec.key, { type: "arrayBuffer" });
  } catch {
    return Response.json({ ok: false, error: "updates_unavailable" }, { status: 503 });
  }
  if (value === null || value === undefined || value === "") {
    return Response.json({ ok: false, error: "not_found" }, { status: 404 });
  }
  const body = value;
  const headers = {
    "content-type": spec.contentType,
    "cache-control": spec.manifest ? "no-cache" : "public, max-age=300",
    "access-control-allow-origin": "*",
    "x-content-type-options": "nosniff",
  };
  if (spec.filename) {
    headers["content-disposition"] = `attachment; filename="${spec.filename}"`;
  }
  headers["content-length"] = String(spec.manifest ? new TextEncoder().encode(body).length : body.byteLength);
  if (request.method === "HEAD") {
    return new Response(null, { status: 200, headers });
  }
  return new Response(body, { status: 200, headers });
}

export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    if (url.pathname === "/health") {
      return Response.json({ ok: true, service: "pc-remote-relay", version: "1.0.0" });
    }
    if (url.pathname === "/telegram") {
      if (request.method !== "POST") return new Response("Method not allowed", { status: 405 });
      const expected = env.TELEGRAM_WEBHOOK_SECRET || "";
      const provided = request.headers.get("x-telegram-bot-api-secret-token") || "";
      if (!expected || !sameSecret(provided, expected)) {
        return new Response("Forbidden", { status: 403 });
      }
      const body = await request.text();
      return relayStub(env).fetch("https://relay.internal/telegram", {
        method: "POST",
        headers: { "content-type": "application/json" },
        body,
      });
    }
    if (url.pathname === "/agent/ws") {
      return relayStub(env).fetch(request);
    }
    if (url.pathname.startsWith("/updates/")) {
      return serveUpdate(request, env, url.pathname);
    }
    return new Response("Not found", { status: 404 });
  },
};
