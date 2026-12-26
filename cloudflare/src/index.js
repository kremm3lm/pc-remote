// Cloudflare Worker entry for the PC Remote online relay.
//
// Routes:
//   POST /telegram  -> Telegram webhook (secret header checked here)
//   GET  /agent/ws  -> outbound WebSocket from the Windows Agent
//   GET  /health    -> public health check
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
    return new Response("Not found", { status: 404 });
  },
};
