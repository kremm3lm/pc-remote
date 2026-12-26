// Single coordinator Durable Object for the PC Remote online mode.
//
// It is both the Telegram webhook brain and the rendezvous point for outbound
// Agent WebSockets. PC Agents dial out to /agent/ws (no port forwarding), then
// paired Telegram chats send commands through the bot. WebSockets are accepted
// with the Hibernation API so idle Agents do not burn free-tier duration.

import {
  langFor,
  t,
  cleanName,
  formatStatus,
  formatDisks,
  formatProcesses,
  formatTermHeader,
  formatTermFooter,
  powerWord,
} from "./i18n.js";

const PAIR_MAX_FAILS = 5;
const PAIR_WINDOW_MS = 10 * 60 * 1000;
const AGENT_REQUEST_TIMEOUT_MS = 25_000;
const MAX_MESSAGE_CHARS = 3800;
const MAX_TERM_CHARS = 7500;
const POWER_ACTIONS = ["shutdown", "restart", "lock", "cancel"];

const json = (value, init = {}) =>
  new Response(JSON.stringify(value), {
    ...init,
    headers: { "content-type": "application/json; charset=utf-8", ...(init.headers || {}) },
  });

export function chunkText(text, size = MAX_MESSAGE_CHARS) {
  const chars = Array.from(String(text ?? ""));
  if (!chars.length) return [""];
  const chunks = [];
  let start = 0;
  while (chars.length - start > size) {
    let cut = start + size;
    // Prefer a newline boundary in the second half of the window.
    for (let i = start + size; i > start + Math.floor(size / 2); i--) {
      if (chars[i - 1] === "\n") {
        cut = i;
        break;
      }
    }
    chunks.push(chars.slice(start, cut).join("").replace(/\n+$/, ""));
    start = cut;
    while (start < chars.length && chars[start] === "\n") start++;
  }
  chunks.push(chars.slice(start).join(""));
  return chunks;
}

function parseCommand(text) {
  const m = /^\/([A-Za-z0-9_]+)(?:@[A-Za-z0-9_]+)?(?:\s+([\s\S]*))?$/.exec(String(text ?? "").trim());
  if (!m) return null;
  return { name: m[1].toLowerCase(), arg: (m[2] || "").trim() };
}

function displayUsername(from) {
  if (from && typeof from.username === "string" && from.username) return `@${from.username}`.slice(0, 64);
  const name = [from?.first_name, from?.last_name].filter(Boolean).join(" ").trim();
  return cleanName(name || `User ${from?.id ?? ""}`);
}

function safeAttachment(ws) {
  try {
    return ws.deserializeAttachment() || null;
  } catch {
    return null;
  }
}

export class Relay {
  constructor(ctx, env) {
    this.ctx = ctx;
    this.env = env;
    this.sql = ctx.storage.sql;
    this.pending = new Map();
    this.sql.exec(`
      CREATE TABLE IF NOT EXISTS agents (
        id TEXT PRIMARY KEY,
        secret_hash TEXT NOT NULL,
        name TEXT NOT NULL,
        pairing_code TEXT NOT NULL,
        code_updated_at INTEGER NOT NULL,
        linked_user_id INTEGER,
        linked_chat_id INTEGER,
        linked_username TEXT,
        created_at INTEGER NOT NULL
      )
    `);
    this.sql.exec(`CREATE INDEX IF NOT EXISTS idx_agents_code ON agents(pairing_code)`);
    this.sql.exec(`
      CREATE TABLE IF NOT EXISTS bindings (
        user_id INTEGER PRIMARY KEY,
        chat_id INTEGER NOT NULL,
        agent_id TEXT NOT NULL,
        lang TEXT,
        linked_at INTEGER NOT NULL
      )
    `);
    this.sql.exec(`
      CREATE TABLE IF NOT EXISTS pair_fails (
        user_id INTEGER PRIMARY KEY,
        fails INTEGER NOT NULL,
        reset_at INTEGER NOT NULL
      )
    `);
  }

  // ------------------------------------------------------------- DO routing

  async fetch(request) {
    const url = new URL(request.url);
    if (url.pathname === "/telegram" && request.method === "POST") {
      return this.onTelegram(request);
    }
    if (url.pathname === "/agent/ws") {
      return this.onAgentUpgrade(request, url);
    }
    return new Response("Not found", { status: 404 });
  }

  rows(query, ...args) {
    return this.sql.exec(query, ...args).toArray();
  }

  getAgent(id) {
    return this.rows("SELECT * FROM agents WHERE id = ?", id)[0] || null;
  }

  getBinding(userId) {
    return this.rows("SELECT * FROM bindings WHERE user_id = ?", userId)[0] || null;
  }

  // ----------------------------------------------------------- Agent socket

  socketsForAgent(agentId) {
    return this.ctx.getWebSockets().filter((ws) => {
      const att = safeAttachment(ws);
      return att && att.role === "agent" && att.agentId === agentId;
    });
  }

  latestSocket(agentId) {
    const sockets = this.socketsForAgent(agentId);
    return sockets.length ? sockets[sockets.length - 1] : null;
  }

  async onAgentUpgrade(request, url) {
    if ((request.headers.get("Upgrade") || "").toLowerCase() !== "websocket") {
      return new Response("Expected WebSocket upgrade", { status: 426 });
    }
    const id = (url.searchParams.get("id") || "").trim();
    const secret = (url.searchParams.get("secret") || "").trim();
    const code = (url.searchParams.get("code") || "").trim();
    const name = cleanName(url.searchParams.get("name") || "PC");
    if (
      !/^[a-f0-9]{16,64}$/.test(id) ||
      !/^[A-Za-z0-9_-]{20,128}$/.test(secret) ||
      !/^\d{8}$/.test(code)
    ) {
      return new Response("Bad agent parameters", { status: 400 });
    }
    const secretHash = await sha256Hex(secret);
    const existing = this.getAgent(id);
    const now = Date.now();
    let linkedUserId = null;
    let linkedUsername = null;
    if (existing) {
      if (existing.secret_hash !== secretHash) return new Response("Unauthorized", { status: 401 });
      linkedUserId = existing.linked_user_id;
      linkedUsername = existing.linked_username;
      this.sql.exec(
        "UPDATE agents SET name = ?, pairing_code = ?, code_updated_at = ? WHERE id = ?",
        name,
        code,
        now,
        id,
      );
    } else {
      this.sql.exec(
        `INSERT INTO agents (id, secret_hash, name, pairing_code, code_updated_at, created_at)
         VALUES (?, ?, ?, ?, ?, ?)`,
        id,
        secretHash,
        name,
        code,
        now,
        now,
      );
    }

    const oldSockets = this.socketsForAgent(id);
    const pair = new WebSocketPair();
    const client = pair[0];
    const server = pair[1];
    this.ctx.acceptWebSocket(server);
    server.serializeAttachment({ role: "agent", agentId: id });
    for (const old of oldSockets) {
      try {
        old.close(4001, "replaced");
      } catch {
        // Already closed.
      }
    }
    try {
      server.send(
        JSON.stringify({
          type: "state",
          linked: linkedUserId !== null && linkedUserId !== undefined,
          username: linkedUsername || null,
          name,
        }),
      );
    } catch {
      // The socket may have closed immediately; nothing else to do.
    }
    return new Response(null, { status: 101, webSocket: client });
  }

  async webSocketMessage(ws, message) {
    if (typeof message !== "string") return;
    let msg;
    try {
      msg = JSON.parse(message);
    } catch {
      return;
    }
    const att = safeAttachment(ws);
    if (!att || att.role !== "agent") return;
    if (msg && msg.type === "res" && typeof msg.id === "string") {
      const entry = this.pending.get(msg.id);
      if (entry && entry.agentId === att.agentId) {
        clearTimeout(entry.timer);
        this.pending.delete(msg.id);
        entry.resolve(msg);
      }
    }
    // App-level pings are intentionally ignored: HTTP/WebSocket pings are
    // handled by the edge and do not wake the Durable Object.
  }

  webSocketClose(ws, code, reason, wasClean) {
    this.rejectPendingForSocket(ws);
  }

  webSocketError(ws, error) {
    this.rejectPendingForSocket(ws);
  }

  rejectPendingForSocket(ws) {
    const att = safeAttachment(ws);
    if (!att || att.role !== "agent") return;
    // Only reject when no replacement socket for the same agent is live.
    const remaining = this.socketsForAgent(att.agentId).filter((other) => other !== ws);
    if (remaining.length) return;
    for (const [id, entry] of this.pending) {
      if (entry.agentId === att.agentId) {
        clearTimeout(entry.timer);
        this.pending.delete(id);
        entry.resolve({ ok: false, code: "offline" });
      }
    }
  }

  requestAgent(agentId, action, args = {}, timeoutMs = AGENT_REQUEST_TIMEOUT_MS) {
    const ws = this.latestSocket(agentId);
    if (!ws) return Promise.resolve({ ok: false, code: "offline" });
    const id = crypto.randomUUID();
    return new Promise((resolve) => {
      const timer = setTimeout(() => {
        this.pending.delete(id);
        resolve({ ok: false, code: "timeout" });
      }, timeoutMs);
      this.pending.set(id, { resolve, timer, agentId });
      try {
        ws.send(JSON.stringify({ type: "req", id, action, args }));
      } catch {
        clearTimeout(timer);
        this.pending.delete(id);
        resolve({ ok: false, code: "offline" });
      }
    });
  }

  notifyAgent(agentId, payload) {
    const ws = this.latestSocket(agentId);
    if (!ws) return false;
    try {
      ws.send(JSON.stringify(payload));
      return true;
    } catch {
      return false;
    }
  }

  // --------------------------------------------------------- Telegram calls

  async tg(method, payload) {
    const token = this.env.TELEGRAM_BOT_TOKEN;
    if (!token) {
      console.error("TELEGRAM_BOT_TOKEN is not configured");
      return { ok: false };
    }
    const base = (this.env.TELEGRAM_API_BASE || "https://api.telegram.org").replace(/\/+$/, "");
    const isForm = typeof FormData !== "undefined" && payload instanceof FormData;
    let res;
    try {
      res = await fetch(`${base}/bot${token}/${method}`, {
        method: "POST",
        headers: isForm ? undefined : { "content-type": "application/json" },
        body: isForm ? payload : JSON.stringify(payload),
      });
    } catch (error) {
      console.error(`telegram ${method} network error`, String(error));
      return { ok: false };
    }
    let data = null;
    try {
      data = await res.json();
    } catch {
      // Ignore non-JSON bodies.
    }
    if (!data || !data.ok) {
      console.error(`telegram ${method} failed`, data?.error_code, data?.description || res.status);
      return data || { ok: false };
    }
    return data;
  }

  async sendText(chatId, text, replyMarkup) {
    const chunks = chunkText(text, MAX_MESSAGE_CHARS);
    for (let i = 0; i < chunks.length; i++) {
      const payload = {
        chat_id: chatId,
        text: chunks[i] || " ",
        disable_web_page_preview: true,
      };
      if (replyMarkup && i === chunks.length - 1) payload.reply_markup = replyMarkup;
      await this.tg("sendMessage", payload);
    }
  }

  // -------------------------------------------------------------- keyboards

  menuKeyboard(tag, lang) {
    return {
      inline_keyboard: [
        [
          { text: t(lang, "menu_status"), callback_data: `m:status:${tag}` },
          { text: t(lang, "menu_processes"), callback_data: `m:procs:${tag}` },
        ],
        [
          { text: t(lang, "menu_disks"), callback_data: `m:disks:${tag}` },
          { text: t(lang, "menu_shot"), callback_data: `m:shot:${tag}` },
        ],
        [
          { text: t(lang, "menu_power"), callback_data: `m:power:${tag}` },
          { text: t(lang, "menu_help"), callback_data: `m:help:${tag}` },
        ],
        [{ text: t(lang, "menu_unlink"), callback_data: `m:unlink:${tag}` }],
      ],
    };
  }

  powerMenuKeyboard(tag, lang) {
    return {
      inline_keyboard: [
        [
          { text: "⏻ " + powerWord(lang, "shutdown"), callback_data: `p:ask:shutdown:${tag}` },
          { text: "↻ " + powerWord(lang, "restart"), callback_data: `p:ask:restart:${tag}` },
        ],
        [
          { text: "🔒 " + powerWord(lang, "lock"), callback_data: `p:ask:lock:${tag}` },
          { text: "✖ " + powerWord(lang, "cancel"), callback_data: `p:ask:cancel:${tag}` },
        ],
        [{ text: t(lang, "btn_back"), callback_data: `m:help:${tag}` }],
      ],
    };
  }

  powerConfirmKeyboard(tag, lang, action) {
    return {
      inline_keyboard: [
        [
          { text: t(lang, "btn_confirm"), callback_data: `p:yes:${action}:${tag}` },
          { text: t(lang, "btn_cancel"), callback_data: `p:no:${tag}` },
        ],
      ],
    };
  }

  killConfirmKeyboard(tag, lang, pid) {
    return {
      inline_keyboard: [
        [
          { text: t(lang, "btn_confirm"), callback_data: `k:yes:${pid}:${tag}` },
          { text: t(lang, "btn_cancel"), callback_data: `k:no:${tag}` },
        ],
      ],
    };
  }

  unlinkConfirmKeyboard(tag, lang) {
    return {
      inline_keyboard: [
        [
          { text: t(lang, "btn_unlink_yes"), callback_data: `u:yes:${tag}` },
          { text: t(lang, "btn_cancel"), callback_data: `u:no:${tag}` },
        ],
      ],
    };
  }

  // ------------------------------------------------------------ webhook entry

  async onTelegram(request) {
    let update;
    try {
      update = await request.json();
    } catch {
      return json({ ok: true });
    }
    try {
      if (update && update.message) await this.onMessage(update.message);
      else if (update && update.callback_query) await this.onCallback(update.callback_query);
    } catch (error) {
      console.error("telegram update failed", String(error));
    }
    return json({ ok: true });
  }

  // ---------------------------------------------------------------- messages

  async onMessage(msg) {
    if (!msg || typeof msg.text !== "string" || !msg.from || msg.from.is_bot || !msg.chat) return;
    const lang = langFor(msg.from.language_code);
    const chatId = Number(msg.chat.id);
    if (msg.chat.type !== "private") {
      await this.sendText(chatId, t(lang, "private_only"));
      return;
    }
    const userId = Number(msg.from.id);
    const username = displayUsername(msg.from);
    const text = msg.text;
    const cmd = parseCommand(text);
    const binding = this.getBinding(userId);

    if (cmd && cmd.name === "start") {
      await this.handleStart({ userId, chatId, lang, username, arg: cmd.arg });
      return;
    }
    if (!binding) {
      if (/^\d{8}$/.test(text.trim())) {
        await this.handleStart({ userId, chatId, lang, username, arg: text.trim() });
      } else {
        await this.sendText(chatId, t(lang, "welcome_unlinked"));
      }
      return;
    }
    const tag = binding.agent_id.slice(0, 8);
    if (!cmd) {
      await this.sendText(chatId, t(lang, "unknown_text"), this.menuKeyboard(tag, lang));
      return;
    }
    switch (cmd.name) {
      case "status":
        await this.doStatus(binding, chatId, lang);
        break;
      case "processes":
      case "process":
      case "ps": {
        const sort = /^(ram|memory)$/i.test(cmd.arg)
          ? "memory"
          : /^name$/i.test(cmd.arg)
            ? "name"
            : "cpu";
        await this.doProcesses(binding, chatId, lang, sort);
        break;
      }
      case "disks":
      case "disk":
        await this.doDisks(binding, chatId, lang);
        break;
      case "shot":
      case "screenshot":
        await this.doShot(binding, chatId, lang);
        break;
      case "term":
      case "cmd": {
        if (!cmd.arg) {
          await this.sendText(chatId, t(lang, cmd.name === "cmd" ? "cmd_usage" : "term_usage"), this.menuKeyboard(tag, lang));
          break;
        }
        await this.doTerm(binding, chatId, lang, cmd.name === "cmd" ? "cmd" : "powershell", cmd.arg);
        break;
      }
      case "stop":
      case "cancel":
        await this.doStop(binding, chatId, lang, cmd.arg.toLowerCase());
        break;
      case "power":
        await this.sendText(chatId, t(lang, "power_menu"), this.powerMenuKeyboard(tag, lang));
        break;
      case "kill": {
        const pid = Number(cmd.arg);
        if (!Number.isInteger(pid) || pid <= 0 || pid > 0x7fffffff || String(pid) !== cmd.arg.trim()) {
          await this.sendText(chatId, t(lang, "kill_usage"), this.menuKeyboard(tag, lang));
          break;
        }
        await this.sendText(chatId, t(lang, "kill_confirm", { pid }), this.killConfirmKeyboard(tag, lang, pid));
        break;
      }
      case "unlink":
        await this.sendText(chatId, t(lang, "unlink_confirm"), this.unlinkConfirmKeyboard(tag, lang));
        break;
      case "help":
        await this.sendText(chatId, t(lang, "help"), this.menuKeyboard(tag, lang));
        break;
      default:
        await this.sendText(chatId, t(lang, "unknown_text"), this.menuKeyboard(tag, lang));
        break;
    }
  }

  pairRateRemaining(userId) {
    const row = this.rows("SELECT * FROM pair_fails WHERE user_id = ?", userId)[0];
    if (!row) return 0;
    const now = Date.now();
    if (now >= row.reset_at || row.fails < PAIR_MAX_FAILS) return 0;
    return Math.max(1, Math.ceil((row.reset_at - now) / 60000));
  }

  recordPairFailure(userId) {
    const now = Date.now();
    const row = this.rows("SELECT * FROM pair_fails WHERE user_id = ?", userId)[0];
    const active = row && now < row.reset_at;
    const fails = active ? row.fails + 1 : 1;
    const resetAt = active ? row.reset_at : now + PAIR_WINDOW_MS;
    this.sql.exec(
      `INSERT INTO pair_fails (user_id, fails, reset_at) VALUES (?, ?, ?)
       ON CONFLICT(user_id) DO UPDATE SET fails = excluded.fails, reset_at = excluded.reset_at`,
      userId,
      fails,
      resetAt,
    );
    if (fails >= PAIR_MAX_FAILS) {
      return { limited: true, minutes: Math.max(1, Math.ceil((resetAt - now) / 60000)) };
    }
    return { limited: false, minutes: 0 };
  }

  clearPairFailures(userId) {
    this.sql.exec("DELETE FROM pair_fails WHERE user_id = ?", userId);
  }

  async handleStart({ userId, chatId, lang, username, arg }) {
    const bound = this.getBinding(userId);
    const code = String(arg || "").trim();
    if (!code) {
      if (bound) {
        const agent = this.getAgent(bound.agent_id);
        await this.sendText(
          chatId,
          t(lang, "welcome_linked", { name: agent?.name || "PC" }),
          this.menuKeyboard(bound.agent_id.slice(0, 8), lang),
        );
      } else {
        await this.sendText(chatId, t(lang, "welcome_unlinked"));
      }
      return;
    }
    if (!/^\d{8}$/.test(code)) {
      await this.sendText(chatId, t(lang, "start_usage"));
      return;
    }
    const rate = this.pairRateRemaining(userId);
    if (rate > 0) {
      await this.sendText(chatId, t(lang, "rate_limited", { minutes: rate }));
      return;
    }
    const found = this.rows(
      "SELECT * FROM agents WHERE pairing_code = ? ORDER BY code_updated_at DESC",
      code,
    )[0];
    const fail = async () => {
      const state = this.recordPairFailure(userId);
      if (state.limited) await this.sendText(chatId, t(lang, "rate_limited", { minutes: state.minutes }));
      else await this.sendText(chatId, t(lang, "code_invalid"));
    };
    if (!found) {
      await fail();
      return;
    }
    if (found.linked_user_id !== null && found.linked_user_id !== undefined) {
      if (Number(found.linked_user_id) === userId) {
        this.clearPairFailures(userId);
        await this.sendText(
          chatId,
          t(lang, "welcome_linked", { name: found.name || "PC" }),
          this.menuKeyboard(found.id.slice(0, 8), lang),
        );
      } else {
        const state = this.recordPairFailure(userId);
        if (state.limited) await this.sendText(chatId, t(lang, "rate_limited", { minutes: state.minutes }));
        else await this.sendText(chatId, t(lang, "code_taken"));
      }
      return;
    }
    if (!this.latestSocket(found.id)) {
      await this.sendText(chatId, t(lang, "code_offline"));
      return;
    }

    const previousAgentId = bound && bound.agent_id !== found.id ? bound.agent_id : null;
    if (previousAgentId) {
      this.sql.exec(
        "UPDATE agents SET linked_user_id = NULL, linked_chat_id = NULL, linked_username = NULL WHERE id = ?",
        previousAgentId,
      );
      this.notifyAgent(previousAgentId, { type: "unlinked", reason: "switched" });
    }
    const now = Date.now();
    this.sql.exec(
      `UPDATE agents SET linked_user_id = ?, linked_chat_id = ?, linked_username = ? WHERE id = ?`,
      userId,
      chatId,
      username,
      found.id,
    );
    this.sql.exec(
      `INSERT INTO bindings (user_id, chat_id, agent_id, lang, linked_at) VALUES (?, ?, ?, ?, ?)
       ON CONFLICT(user_id) DO UPDATE SET
         chat_id = excluded.chat_id,
         agent_id = excluded.agent_id,
         lang = excluded.lang,
         linked_at = excluded.linked_at`,
      userId,
      chatId,
      found.id,
      lang,
      now,
    );
    this.clearPairFailures(userId);
    this.notifyAgent(found.id, { type: "linked", username });
    const prefix = previousAgentId ? `${t(lang, "rebind_done")}\n\n` : "";
    await this.sendText(
      chatId,
      prefix + t(lang, "welcome_linked", { name: found.name || "PC" }),
      this.menuKeyboard(found.id.slice(0, 8), lang),
    );
  }

  // ------------------------------------------------------------- callbacks

  async onCallback(cq) {
    if (!cq || typeof cq.data !== "string" || !cq.from || !cq.message) return;
    // Answer immediately so Telegram does not show a loading spinner.
    await this.tg("answerCallbackQuery", { callback_query_id: cq.id });
    const lang = langFor(cq.from.language_code);
    const chat = cq.message.chat;
    const chatId = Number(chat?.id ?? cq.from.id);
    if (chat?.type !== "private") return;
    const userId = Number(cq.from.id);
    const binding = this.getBinding(userId);
    if (!binding) {
      await this.sendText(chatId, t(lang, "callback_not_linked"));
      return;
    }
    const tag = binding.agent_id.slice(0, 8);
    const parts = cq.data.split(":");
    const callbackTag = parts[parts.length - 1];
    if (callbackTag !== tag) {
      await this.sendText(chatId, t(lang, "expired"));
      return;
    }
    const kind = parts[0];
    if (kind === "m") {
      const act = parts[1];
      switch (act) {
        case "status":
          await this.doStatus(binding, chatId, lang);
          break;
        case "procs":
          await this.doProcesses(binding, chatId, lang, "cpu");
          break;
        case "disks":
          await this.doDisks(binding, chatId, lang);
          break;
        case "shot":
          await this.doShot(binding, chatId, lang);
          break;
        case "power":
          await this.sendText(chatId, t(lang, "power_menu"), this.powerMenuKeyboard(tag, lang));
          break;
        case "help":
          await this.sendText(chatId, t(lang, "help"), this.menuKeyboard(tag, lang));
          break;
        case "unlink":
          await this.sendText(chatId, t(lang, "unlink_confirm"), this.unlinkConfirmKeyboard(tag, lang));
          break;
        default:
          await this.sendText(chatId, t(lang, "expired"));
      }
      return;
    }
    if (kind === "p") {
      const sub = parts[1];
      if (sub === "ask" && parts.length === 4 && POWER_ACTIONS.includes(parts[2])) {
        const action = parts[2];
        await this.sendText(
          chatId,
          `${t(lang, "power_confirm", { action: powerWord(lang, action) })}\n${t(lang, "power_confirm_note")}`,
          this.powerConfirmKeyboard(tag, lang, action),
        );
      } else if (sub === "yes" && parts.length === 4 && POWER_ACTIONS.includes(parts[2])) {
        await this.doPower(binding, chatId, lang, parts[2]);
      } else if (sub === "no") {
        await this.sendText(chatId, t(lang, "cancelled") + "\n" + t(lang, "back_menu"), this.menuKeyboard(tag, lang));
      } else {
        await this.sendText(chatId, t(lang, "expired"));
      }
      return;
    }
    if (kind === "k") {
      const sub = parts[1];
      if (sub === "yes" && parts.length === 4) {
        const pid = Number(parts[2]);
        if (Number.isInteger(pid) && pid > 0 && pid <= 0x7fffffff) {
          await this.doKill(binding, chatId, lang, pid);
        } else {
          await this.sendText(chatId, t(lang, "kill_usage"), this.menuKeyboard(tag, lang));
        }
      } else if (sub === "no") {
        await this.sendText(chatId, t(lang, "cancelled") + "\n" + t(lang, "back_menu"), this.menuKeyboard(tag, lang));
      } else {
        await this.sendText(chatId, t(lang, "expired"));
      }
      return;
    }
    if (kind === "u") {
      if (parts[1] === "yes") {
        this.unlinkUser(userId);
        await this.sendText(chatId, t(lang, "unlinked"));
      } else if (parts[1] === "no") {
        await this.sendText(chatId, t(lang, "unlink_cancel"), this.menuKeyboard(tag, lang));
      } else {
        await this.sendText(chatId, t(lang, "expired"));
      }
      return;
    }
    await this.sendText(chatId, t(lang, "expired"));
  }

  unlinkUser(userId) {
    const binding = this.getBinding(userId);
    if (!binding) return;
    this.sql.exec("DELETE FROM bindings WHERE user_id = ?", userId);
    this.sql.exec(
      "UPDATE agents SET linked_user_id = NULL, linked_chat_id = NULL, linked_username = NULL WHERE id = ?",
      binding.agent_id,
    );
    this.notifyAgent(binding.agent_id, { type: "unlinked", reason: "user" });
  }

  // -------------------------------------------------------------- actions

  formatError(lang, res) {
    switch (res.code) {
      case "offline":
        return t(lang, "offline");
      case "timeout":
        return t(lang, "timeout");
      case "protected":
        return t(lang, "err_protected");
      case "access":
        return t(lang, "err_access");
      case "not_found":
        return t(lang, "err_not_found");
      case "busy":
        return t(lang, "err_busy");
      default:
        return t(lang, "error_generic", { message: res.error || res.code || "unknown error" });
    }
  }

  async requestAndReply(binding, chatId, lang, action, args, format) {
    const res = await this.requestAgent(binding.agent_id, action, args);
    if (!res.ok) {
      await this.sendText(chatId, this.formatError(lang, res), this.menuKeyboard(binding.agent_id.slice(0, 8), lang));
      return false;
    }
    await this.sendText(chatId, format(res.data || {}), this.menuKeyboard(binding.agent_id.slice(0, 8), lang));
    return true;
  }

  doStatus(binding, chatId, lang) {
    return this.requestAndReply(binding, chatId, lang, "status", {}, (data) => formatStatus(lang, data));
  }

  doProcesses(binding, chatId, lang, sort) {
    return this.requestAndReply(binding, chatId, lang, "processes", { sort, limit: 10 }, (data) =>
      formatProcesses(lang, data),
    );
  }

  doDisks(binding, chatId, lang) {
    return this.requestAndReply(binding, chatId, lang, "disks", {}, (data) => formatDisks(lang, data));
  }

  async doPower(binding, chatId, lang, action) {
    const tag = binding.agent_id.slice(0, 8);
    const res = await this.requestAgent(binding.agent_id, "power", { action });
    if (!res.ok) {
      await this.sendText(
        chatId,
        t(lang, "power_failed", { action: powerWord(lang, action), message: res.error || this.formatError(lang, res) }),
        this.menuKeyboard(tag, lang),
      );
      return;
    }
    const data = res.data || {};
    if (data.dry_run) {
      await this.sendText(chatId, `Dry run: ${data.message || "not executed"}`, this.menuKeyboard(tag, lang));
    } else {
      await this.sendText(chatId, t(lang, "power_sent", { action: powerWord(lang, action) }), this.menuKeyboard(tag, lang));
    }
  }

  async doKill(binding, chatId, lang, pid) {
    const tag = binding.agent_id.slice(0, 8);
    const res = await this.requestAgent(binding.agent_id, "kill", { pid });
    if (!res.ok) {
      await this.sendText(chatId, this.formatError(lang, res), this.menuKeyboard(tag, lang));
      return;
    }
    const data = res.data || {};
    if (data.dry_run) {
      await this.sendText(chatId, `Dry run: ${data.message || "not executed"}`, this.menuKeyboard(tag, lang));
    } else {
      await this.sendText(chatId, t(lang, "kill_done", { message: data.message || `PID ${pid}` }), this.menuKeyboard(tag, lang));
    }
  }

  async doTerm(binding, chatId, lang, shell, command) {
    const tag = binding.agent_id.slice(0, 8);
    const res = await this.requestAgent(binding.agent_id, "term", { shell, command }, 22_000);
    if (!res.ok) {
      await this.sendText(chatId, this.formatError(lang, res), this.menuKeyboard(tag, lang));
      return;
    }
    const data = res.data || {};
    let output = String(data.output ?? "");
    let cut = false;
    const outputChars = Array.from(output);
    if (outputChars.length > MAX_TERM_CHARS) {
      output = outputChars.slice(outputChars.length - MAX_TERM_CHARS).join("");
      cut = true;
    }
    const footerBits = [];
    const footer = formatTermFooter(lang, { ...data, truncated: data.truncated || cut });
    if (footer) footerBits.push(footer);
    const text = `${formatTermHeader(shell, command)}\n${output || t(lang, "term_empty")}${footerBits.length ? `\n\n${footerBits.join("\n")}` : ""}`;
    await this.sendText(chatId, text, this.menuKeyboard(tag, lang));
  }

  async doStop(binding, chatId, lang, arg) {
    const tag = binding.agent_id.slice(0, 8);
    const shell = arg === "cmd" ? "cmd" : arg === "powershell" || arg === "ps" ? "powershell" : "all";
    const res = await this.requestAgent(binding.agent_id, "term_cancel", { shell });
    if (!res.ok) {
      await this.sendText(chatId, this.formatError(lang, res), this.menuKeyboard(tag, lang));
      return;
    }
    const stopped = Boolean(res.data?.stopped);
    await this.sendText(chatId, t(lang, stopped ? "stop_done" : "stop_idle"), this.menuKeyboard(tag, lang));
  }

  async doShot(binding, chatId, lang) {
    const tag = binding.agent_id.slice(0, 8);
    const res = await this.requestAgent(binding.agent_id, "screenshot", {});
    if (!res.ok) {
      await this.sendText(chatId, this.formatError(lang, res), this.menuKeyboard(tag, lang));
      return;
    }
    const data = res.data || {};
    if (typeof data.image !== "string" || !data.image) {
      await this.sendText(chatId, t(lang, "shot_failed"), this.menuKeyboard(tag, lang));
      return;
    }
    try {
      const bytes = base64ToBytes(data.image);
      const form = new FormData();
      form.append("chat_id", String(chatId));
      form.append("photo", new Blob([bytes], { type: "image/jpeg" }), "screen.jpg");
      form.append("caption", t(lang, "shot_caption", { width: data.width ?? "?", height: data.height ?? "?" }));
      form.append("reply_markup", JSON.stringify(this.menuKeyboard(tag, lang)));
      const sent = await this.tg("sendPhoto", form);
      if (!sent?.ok) await this.sendText(chatId, t(lang, "shot_failed"));
    } catch (error) {
      console.error("screenshot send failed", String(error));
      await this.sendText(chatId, t(lang, "shot_failed"));
    }
  }
}

export async function sha256Hex(text) {
  const digest = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(text));
  return Array.from(new Uint8Array(digest))
    .map((b) => b.toString(16).padStart(2, "0"))
    .join("");
}

function base64ToBytes(b64) {
  const clean = b64.replace(/^data:image\/[a-z]+;base64,/i, "").replace(/\s+/g, "");
  const binary = atob(clean);
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i++) bytes[i] = binary.charCodeAt(i);
  return bytes;
}
