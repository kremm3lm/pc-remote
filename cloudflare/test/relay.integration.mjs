// End-to-end relay test: boots `wrangler dev` locally, mocks the Telegram Bot
// API, connects a fake Agent over WebSocket and drives Telegram updates
// through the Worker webhook.
//
// Run with: npm test   (from the cloudflare/ directory)

import http from "node:http";
import { spawn } from "node:child_process";
import { fileURLToPath } from "node:url";
import path from "node:path";
import fs from "node:fs";
import { pickLatestLiveSocket } from "../src/relay.js";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const PORT = 8787;
const BASE = `http://127.0.0.1:${PORT}`;
const TG_PORT = 9911;
const SECRET = "test-webhook-secret";

const calls = [];
const waiters = [];
let richFailure = false;
function waitForTelegram(predicate, timeoutMs = 15_000) {
  const existing = calls.find((c) => predicate(c) && !c.__seen);
  if (existing) {
    existing.__seen = true;
    return Promise.resolve(existing);
  }
  return new Promise((resolve, reject) => {
    const timer = setTimeout(() => {
      const i = waiters.indexOf(entry);
      if (i >= 0) waiters.splice(i, 1);
      reject(new Error(`timed out waiting for Telegram call; saw: ${calls.map((c) => c.method + ":" + c.text).join(" | ")}`));
    }, timeoutMs);
    const entry = { predicate, resolve, timer };
    waiters.push(entry);
  });
}

let nextTelegramMessageId = 100;
const tgServer = http.createServer((req, res) => {
  const parts = req.url.split("/");
  const method = parts.pop();
  const chunks = [];
  req.on("data", (c) => chunks.push(c));
  req.on("end", () => {
    const raw = Buffer.concat(chunks);
    const contentType = req.headers["content-type"] || "";
    let record = { method, text: "", payload: null, raw };
    if (contentType.includes("application/json")) {
      record.payload = JSON.parse(raw.toString("utf8"));
      record.text = record.payload.text || record.payload.caption || record.payload.rich_message?.html || "";
    } else if (contentType.includes("multipart/form-data")) {
      const body = raw.toString("utf8");
      const textMatch = /name="caption"\r\n\r\n([^\r]*)/.exec(body);
      record.text = textMatch ? textMatch[1] : "";
      record.hasPhoto = /name="photo"/.test(body);
    }
    calls.push(record);
    for (const w of [...waiters]) {
      if (w.predicate(record) && !record.__seen) {
        record.__seen = true;
        clearTimeout(w.timer);
        waiters.splice(waiters.indexOf(w), 1);
        w.resolve(record);
      }
    }
    res.writeHead(200, { "content-type": "application/json" });
    if (method === "answerCallbackQuery") {
      res.end(JSON.stringify({ ok: true, result: true }));
    } else if (method === "sendRichMessage" && richFailure) {
      res.end(JSON.stringify({ ok: false, error_code: 400, description: "Bad Request: rich messages unavailable" }));
    } else {
      const messageId = nextTelegramMessageId++;
      record.messageId = messageId;
      res.end(JSON.stringify({ ok: true, result: { message_id: messageId } }));
    }
  });
});

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
let failures = 0;
const passed = [];
function assert(cond, message) {
  if (!cond) {
    failures++;
    console.error(`  FAIL: ${message}`);
    throw new Error(message);
  }
}
async function step(name, fn) {
  try {
    await fn();
    passed.push(name);
    console.log(`  ok - ${name}`);
  } catch (error) {
    console.error(`  FAILED: ${name}`);
    if (!(error instanceof Error && error.message === "assert")) failures++;
    throw error;
  }
}

let updateId = 1;
async function sendUpdate(update) {
  const res = await fetch(`${BASE}/telegram`, {
    method: "POST",
    headers: { "content-type": "application/json", "x-telegram-bot-api-secret-token": SECRET },
    body: JSON.stringify({ update_id: updateId++, ...update }),
  });
  return res;
}

function messageUpdate(text, { userId = 1001, lang = "en", chatType = "private", username = "tester", replyTo = null } = {}) {
  const message = {
    message_id: 10,
    date: Math.floor(Date.now() / 1000),
    chat: { id: userId, type: chatType },
    from: { id: userId, is_bot: false, first_name: "Test", username, language_code: lang },
    text,
  };
  if (replyTo !== null) {
    message.reply_to_message = {
      message_id: replyTo,
      date: Math.floor(Date.now() / 1000),
      chat: { id: userId, type: chatType },
      from: { id: 999999, is_bot: true, first_name: "PC Remote Bot", username: "pcremote_online_bot" },
      text: "output",
    };
  }
  return { message };
}

function callbackUpdate(data, { userId = 1001, lang = "en", username = "tester" } = {}) {
  return {
    callback_query: {
      id: `cb-${updateId}`,
      from: { id: userId, is_bot: false, first_name: "Test", username, language_code: lang },
      message: {
        message_id: 11,
        date: Math.floor(Date.now() / 1000),
        chat: { id: userId, type: "private" },
        text: "menu",
      },
      data,
    },
  };
}

function lastText() {
  const last = calls.filter((c) => c.method === "sendMessage").at(-1);
  return last?.payload?.text || "";
}
function lastKeyboard() {
  const last = calls.filter((c) => c.method === "sendMessage").at(-1);
  return last?.payload?.reply_markup;
}

// ---------------------------------------------------------------- fake agent

const AGENT_ID = "a1b2c3d4e5f60718";
const AGENT_SECRET = "agent-secret-0123456789abcdefghijklmnopqrstuvwxyz";
const AGENT_CODE = "48291300";
let agentWs = null;
const agentRequests = [];
let agentHandler = (msg) => ({ ok: true, data: {} });

function connectAgent({ id = AGENT_ID, secret = AGENT_SECRET, code = AGENT_CODE, name = "Gaming-PC" } = {}) {
  return new Promise((resolve, reject) => {
    const ws = new WebSocket(`${BASE.replace(/^http/, "ws")}/agent/ws?id=${id}&secret=${secret}&code=${code}&name=${encodeURIComponent(name)}`);
    agentWs = ws;
    const timer = setTimeout(() => reject(new Error("agent ws connect timeout")), 8000);
    ws.addEventListener("message", (event) => {
      const msg = JSON.parse(event.data);
      if (msg.type === "state") {
        clearTimeout(timer);
        resolve(msg);
        return;
      }
      if (msg.type === "req") {
        agentRequests.push(msg);
        Promise.resolve()
          .then(() => agentHandler(msg))
          .then((reply) => {
            ws.send(JSON.stringify({ type: "res", id: msg.id, ...reply }));
          })
          .catch((error) => {
            ws.send(JSON.stringify({ type: "res", id: msg.id, ok: false, code: "error", error: String(error) }));
          });
      }
      if (msg.type === "linked" || msg.type === "unlinked") {
        agentEvents.push(msg);
        for (const w of [...eventWaiters]) {
          if (w.pred(ws, msg)) {
            clearTimeout(w.timer);
            eventWaiters.splice(eventWaiters.indexOf(w), 1);
            w.resolve(msg);
          }
        }
      }
    });
    ws.addEventListener("error", () => {
      clearTimeout(timer);
    });
  });
}
const agentEvents = [];
const eventWaiters = [];
function waitForAgentEvent(pred, timeoutMs = 10_000) {
  const hit = agentEvents.find((m) => pred(agentWs, m));
  if (hit) return Promise.resolve(hit);
  return new Promise((resolve, reject) => {
    const entry = {
      pred,
      resolve,
      timer: setTimeout(() => {
        eventWaiters.splice(eventWaiters.indexOf(entry), 1);
        reject(new Error("timed out waiting for agent event"));
      }, timeoutMs),
    };
    eventWaiters.push(entry);
  });
}

// ------------------------------------------------------------------ start up

let wrangler = null;
async function waitForHealth() {
  for (let i = 0; i < 120; i++) {
    try {
      const res = await fetch(`${BASE}/health`);
      if (res.ok) return;
    } catch {
      // not up yet
    }
    await sleep(500);
  }
  throw new Error("wrangler dev did not become healthy");
}

async function main() {
  await new Promise((resolve) => tgServer.listen(TG_PORT, "127.0.0.1", resolve));

  const wranglerBin = path.join(ROOT, "node_modules", ".bin", process.platform === "win32" ? "wrangler.cmd" : "wrangler");
  const persistDir = path.join(ROOT, ".wrangler", "test-state");
  fs.rmSync(persistDir, { recursive: true, force: true });
  wrangler = spawn(
    process.platform === "win32" ? "cmd.exe" : wranglerBin,
    process.platform === "win32"
      ? ["/c", wranglerBin, "dev", "--local", "--port", String(PORT), "--ip", "127.0.0.1", "--persist-to", persistDir, "--var", "TELEGRAM_BOT_TOKEN:test-token", "--var", `TELEGRAM_WEBHOOK_SECRET:${SECRET}`, "--var", `TELEGRAM_API_BASE:http://127.0.0.1:${TG_PORT}`, "--log-level", "error"]
      : ["dev", "--local", "--port", String(PORT), "--ip", "127.0.0.1", "--persist-to", persistDir, "--var", "TELEGRAM_BOT_TOKEN:test-token", "--var", `TELEGRAM_WEBHOOK_SECRET:${SECRET}`, "--var", `TELEGRAM_API_BASE:http://127.0.0.1:${TG_PORT}`, "--log-level", "error"],
    { cwd: ROOT, env: { ...process.env, WRANGLER_SEND_METRICS: "false", CI: "1" }, stdio: ["ignore", "pipe", "pipe"] },
  );
  let wranglerLog = "";
  wrangler.stdout.on("data", (d) => (wranglerLog += d));
  wrangler.stderr.on("data", (d) => (wranglerLog += d));

  try {
    await waitForHealth();

    await step("health endpoint responds", async () => {
      const data = await (await fetch(`${BASE}/health`)).json();
      assert(data.ok === true && data.service === "pc-remote-relay", "health payload");
    });

    await step("webhook rejects missing or wrong secret", async () => {
      const a = await fetch(`${BASE}/telegram`, { method: "POST", body: "{}" });
      assert(a.status === 403, "missing secret must be 403");
      const b = await fetch(`${BASE}/telegram`, {
        method: "POST",
        headers: { "x-telegram-bot-api-secret-token": "nope" },
        body: "{}",
      });
      assert(b.status === 403, "wrong secret must be 403");
    });

    await step("unknown route returns 404", async () => {
      assert((await fetch(`${BASE}/nope`)).status === 404, "404");
    });

    await step("superseded sockets are skipped when picking the live agent socket", async () => {
      const fake = (att) => ({ deserializeAttachment: () => att });
      const dead = fake({ role: "agent", agentId: "a", connectedAt: 10, replaced: true });
      const older = fake({ role: "agent", agentId: "a", connectedAt: 20, replaced: false });
      const newer = fake({ role: "agent", agentId: "a", connectedAt: 30, replaced: false });
      assert(pickLatestLiveSocket([dead, newer, older]) === newer, "newest live wins");
      assert(pickLatestLiveSocket([older, dead, newer]) === newer, "order independent");
      assert(pickLatestLiveSocket([older, dead]) === older, "replaced skipped");
      assert(pickLatestLiveSocket([dead]) === null, "no live socket");
      assert(pickLatestLiveSocket([]) === null, "empty");
    });

    let state;
    await step("agent connects and receives initial state", async () => {
      state = await connectAgent();
      assert(state.type === "state" && state.linked === false && state.name === "Gaming-PC", "state payload");
    });

    await step("wrong agent secret is rejected", async () => {
      await new Promise((resolve, reject) => {
        const bad = new WebSocket(`${BASE.replace(/^http/, "ws")}/agent/ws?id=${AGENT_ID}&secret=wrong-secret-000000000000000000000000000000&code=${AGENT_CODE}&name=X`);
        bad.addEventListener("open", () => reject(new Error("should not open")));
        bad.addEventListener("error", () => resolve());
        bad.addEventListener("close", () => resolve());
      });
      // Re-register the real socket's state is unaffected.
    });

    await step("invalid pairing code sends error text", async () => {
      const before = calls.length;
      await sendUpdate(messageUpdate("00000000"));
      const reply = await waitForTelegram((c) => c.method === "sendMessage" && calls.indexOf(c) >= before);
      assert(/invalid or unknown/.test(reply.payload.text), `got: ${reply.payload.text}`);
    });

    await step("telegram webhook pairs the agent with the 8-digit code", async () => {
      const evt = waitForAgentEvent((ws, m) => m.type === "linked");
      const before = calls.length;
      await sendUpdate(messageUpdate(AGENT_CODE));
      const evtMsg = await evt;
      assert(evtMsg.username === "@tester", "linked event username");
      const reply = await waitForTelegram((c) => c.method === "sendMessage" && calls.indexOf(c) >= before);
      assert(/Linked to: Gaming-PC/.test(reply.payload.text), `welcome text: ${reply.payload.text}`);
      const kb = reply.payload.reply_markup.inline_keyboard.flat();
      assert(kb.length >= 6 && kb.some((b) => b.callback_data.endsWith(AGENT_ID.slice(0, 8))), "inline keyboard with tag");
    });

    const statusData = (overrides = {}) => ({
      hostname: "GAMING-PC",
      os: "Windows 11",
      os_version: "24H2",
      user: "lolom",
      cpu_name: "AMD Ryzen 7",
      cpu_percent: 12.34,
      cpu_count: 16,
      cpu_physical: 8,
      cpu_freq_mhz: 4200,
      gpu_name: "Radeon RX",
      gpu_percent: 5.5,
      gpu_memory_used: 1.5 * 1024 ** 3,
      gpu_memory_total: 8 * 1024 ** 3,
      cpu_temp_c: 55.2,
      gpu_temp_c: 48,
      gpu_hotspot_c: 60,
      memory_total: 32 * 1024 ** 3,
      memory_used: 16 * 1024 ** 3,
      memory_percent: 50,
      swap_percent: 12.5,
      uptime_seconds: 90061,
      battery_percent: 88,
      battery_plugged: true,
      updated_at: 1766750400,
      top_cpu: { pid: 4242, name: "chrome.exe", cpu_percent: 31.2, memory_bytes: 1.2 * 1024 ** 3 },
      top_memory: { pid: 777, name: "Teams.exe", cpu_percent: 1.5, memory_bytes: 2.5 * 1024 ** 3, memory_percent: 7.8 },
      disks: [
        { mountpoint: "C:\\", label: "Windows", total: 500 * 1024 ** 3, free: 250 * 1024 ** 3, percent: 50 },
        { mountpoint: "D:\\", label: "Data", total: 1000 * 1024 ** 3, free: 20 * 1024 ** 3, percent: 98 },
      ],
      network: {
        local_ip: "192.168.1.42",
        wifi_ssid: "HomeNet",
        connection: "wifi",
        download_mbps: 866.7,
        upload_mbps: 433.3,
      },
      ...overrides,
    });

    await step("status command routes to the agent and renders a rich table", async () => {
      agentHandler = () => ({ ok: true, data: statusData() });
      const before = calls.length;
      await sendUpdate(messageUpdate("/status"));
      const reply = await waitForTelegram((c) => c.method === "sendRichMessage" && calls.indexOf(c) >= before);
      const html = reply.payload.rich_message.html;
      assert(/<h3>GAMING-PC<\/h3>/.test(html), "header");
      assert(/<table bordered striped compact><caption>System<\/caption>/.test(html), "system table");
      assert(/<table bordered striped compact><caption>Resources<\/caption>/.test(html), "resources table");
      assert(/<td><b>12\.3%<\/b><\/td>/.test(html) && /<td><b>50\.0%<\/b><\/td>/.test(html), "cpu/ram");
      assert(/8 cores \/ 16 threads • 4\.20 GHz • Temp 55°C/.test(html), "cpu details");
      assert(/1\.5 GiB \/ 8\.0 GiB • Temp 48°C • Hotspot 60°C/.test(html), "gpu details");
      assert(/1d 1h 1m/.test(html), "uptime");
      assert(/<td><b>88%<\/b><\/td><td>Plugged in<\/td>/.test(html), "battery");
      assert(/Last updated: 12:00:00 UTC/.test(html), "updated clock");
      assert(/<b>Top CPU process<\/b><\/td><td><b>31\.2%<\/b><\/td><td><b>chrome\.exe<\/b><br><i>PID 4242<\/i>/.test(html), "top cpu row");
      assert(/<b>Top RAM process<\/b><\/td><td><b>2\.5 GiB<\/b><\/td><td><b>Teams\.exe<\/b><br><i>PID 777 • 7\.8% of RAM<\/i>/.test(html), "top ram row");
      assert(/<caption>Network<\/caption>/.test(html), "network table");
      assert(/<td><code>192\.168\.1\.42<\/code><\/td>/.test(html), "local ip");
      assert(/<td>HomeNet<\/td>/.test(html), "wifi ssid");
      assert(/<td>Download<\/td><td>866\.7 Mbps<\/td><\/tr><tr><td>Upload<\/td><td>433\.3 Mbps<\/td>/.test(html), "link speeds");
      assert(/Warnings/.test(html) && /Disk Data is almost full \(2\.0% free\)/.test(html), "low disk warning");
      assert(!/CPU usage is high/.test(html) && !/RAM usage is high/.test(html), "no false cpu/ram warning");
      assert(Array.isArray(reply.payload.reply_markup.inline_keyboard) && reply.payload.reply_markup.inline_keyboard.length >= 4, "menu keyboard attached");
      assert(agentRequests.at(-1).action === "status", "agent action");
    });

    await step("status warnings trigger above the configured thresholds", async () => {
      agentHandler = () => ({
        ok: true,
        data: statusData({
          cpu_percent: 86.5,
          memory_percent: 91.2,
          cpu_temp_c: 86,
          gpu_temp_c: 90,
          gpu_hotspot_c: 96,
          disks: [
            { mountpoint: "C:\\", label: "Windows", total: 500 * 1024 ** 3, free: 101 * 1024 ** 3, percent: 79.8 },
            { mountpoint: "D:\\", label: "Data", total: 1000 * 1024 ** 3, free: 99 * 1024 ** 3, percent: 90.1 },
          ],
        }),
      });
      const before = calls.length;
      await sendUpdate(messageUpdate("/status"));
      const reply = await waitForTelegram((c) => c.method === "sendRichMessage" && calls.indexOf(c) >= before);
      const html = reply.payload.rich_message.html;
      assert(/CPU usage is high \(86\.5%\)/.test(html), "cpu warning");
      assert(/RAM usage is high \(91\.2%\)/.test(html), "ram warning");
      assert(/CPU temperature is high \(86°C\)/.test(html), "cpu temp warning");
      assert(/GPU temperature is high \(90°C\)/.test(html), "gpu temp warning");
      assert(/GPU hotspot temperature is high \(96°C\)/.test(html), "hotspot warning");
      assert(/Disk Data is almost full \(9\.9% free\)/.test(html), "disk warning");
      assert(!/Disk Windows is almost full/.test(html), "disk above threshold is not warned");
      assert(html.indexOf("Warnings") < html.indexOf("<caption>Resources</caption>"), "warnings shown before resources");
    });

    await step("Arabic status uses an RTL rich table", async () => {
      agentHandler = () => ({ ok: true, data: statusData() });
      const before = calls.length;
      await sendUpdate(messageUpdate("/status", { lang: "ar" }));
      const reply = await waitForTelegram((c) => c.method === "sendRichMessage" && calls.indexOf(c) >= before);
      const html = reply.payload.rich_message.html;
      assert(reply.payload.rich_message.is_rtl === true, "rtl flag");
      assert(/<caption>الموارد<\/caption>/.test(html), "arabic caption");
      assert(/<td><b>المعالج \(CPU\)<\/b><\/td>/.test(html), "arabic label");
      assert(/آخر تحديث: 12:00:00 UTC/.test(html), "arabic updated line");
      assert(/<b>أعلى عملية \(CPU\)<\/b>/.test(html) && /<b>أعلى عملية \(RAM\)<\/b>/.test(html), "arabic top processes");
      assert(/<caption>الشبكة<\/caption>/.test(html), "arabic network caption");
      assert(/عنوان IP المحلي/.test(html) && /شبكة Wi-Fi \(SSID\)/.test(html), "arabic network labels");
      assert(/تحذيرات/.test(html) && /مساحة القرص Data منخفضة/.test(html), "arabic warning");
      assert(agentRequests.at(-1).action === "status", "agent action");
    });

    await step("rich failure falls back to the plain status summary", async () => {
      agentHandler = () => ({ ok: true, data: statusData() });
      richFailure = true;
      try {
        const before = calls.length;
        await sendUpdate(messageUpdate("/status"));
        const reply = await waitForTelegram((c) => c.method === "sendMessage" && calls.indexOf(c) >= before);
        const text = reply.payload.text;
        assert(/Device status: GAMING-PC/.test(text), "fallback header");
        assert(/Last updated: 12:00:00 UTC/.test(text), "fallback updated line");
        assert(/Warning: Disk Data is almost full \(2\.0% free\)/.test(text), "fallback warning");
        assert(/CPU: 12\.3%/.test(text) && /RAM: 50\.0%/.test(text), "fallback body");
        assert(/8\.0 GiB/.test(text) && /1d 1h 1m/.test(text), "fallback bytes and uptime");
        assert(/Top CPU process: chrome\.exe \(PID 4242\) — 31\.2% CPU/.test(text), "fallback top cpu");
        assert(/Top RAM process: Teams\.exe \(PID 777\) — 2\.5 GiB • 7\.8% of RAM/.test(text), "fallback top ram");
        assert(/Local IP: 192\.168\.1\.42/.test(text) && /Wi-Fi \(SSID\): HomeNet/.test(text), "fallback network");
        assert(/Download: 866\.7 Mbps/.test(text) && /Upload: 433\.3 Mbps/.test(text), "fallback speeds");
        assert(reply.payload.reply_markup?.inline_keyboard?.length >= 4, "fallback menu");
      } finally {
        richFailure = false;
      }
    });

    await step("Arabic users get Arabic replies", async () => {
      const before = calls.length;
      await sendUpdate(messageUpdate("/help", { lang: "ar" }));
      const reply = await waitForTelegram((c) => c.method === "sendMessage" && calls.indexOf(c) >= before);
      assert(/الأوامر المتاحة/.test(reply.payload.text), "arabic help");
      assert(/الحالة/.test(reply.payload.reply_markup.inline_keyboard[0][0].text), "arabic buttons");
    });

    await step("invalid text and unknown commands get guidance", async () => {
      let before = calls.length;
      await sendUpdate(messageUpdate("hello there"));
      let reply = await waitForTelegram((c) => c.method === "sendMessage" && calls.indexOf(c) >= before);
      assert(/don't understand/.test(reply.payload.text), "unknown text reply");
      before = calls.length;
      await sendUpdate(messageUpdate("/frobnicate"));
      reply = await waitForTelegram((c) => c.method === "sendMessage" && calls.indexOf(c) >= before);
      assert(/don't understand/.test(reply.payload.text), "unknown command reply");
    });

    await step("group chats are refused", async () => {
      const before = calls.length;
      await sendUpdate(messageUpdate("/status", { chatType: "group" }));
      const reply = await waitForTelegram((c) => c.method === "sendMessage" && calls.indexOf(c) >= before);
      assert(/private chat/.test(reply.payload.text), "private only");
    });

    await step("processes command sorts, formats and paginates", async () => {
      agentHandler = (msg) => {
        const offset = Number(msg.args.offset) || 0;
        const rows = offset === 0
          ? [
            { pid: 10, name: "System", cpu_percent: 0.5, memory_bytes: 402 * 1024 ** 2, protected: true },
            { pid: 4972, name: "chrome.exe", cpu_percent: 31.2, memory_bytes: 1.2 * 1024 ** 3, protected: false },
          ]
          : [
            { pid: 5100, name: "code.exe", cpu_percent: 4.2, memory_bytes: 900 * 1024 ** 2, protected: false },
            { pid: 5200, name: "spotify.exe", cpu_percent: 0.1, memory_bytes: 300 * 1024 ** 2, protected: false },
          ];
        return {
          ok: true,
          data: {
            sort: msg.args.sort,
            total: 120,
            offset,
            limit: msg.args.limit,
            processes: rows,
          },
        };
      };
      const tag = AGENT_ID.slice(0, 8);
      let before = calls.length;
      await sendUpdate(messageUpdate("/processes ram"));
      let reply = await waitForTelegram((c) => c.method === "sendRichMessage" && calls.indexOf(c) >= before);
      let html = reply.payload.rich_message.html;
      assert(agentRequests.at(-1).args.sort === "memory", "sort=memory");
      assert(agentRequests.at(-1).args.limit === 10 && agentRequests.at(-1).args.offset === 0, "first page args");
      assert(/<h3>Processes<\/h3>/.test(html), "header");
      assert(/Sorted by RAM • Page 1 of 12/.test(html), "summary");
      assert(/Showing 1–2 of 120/.test(html), "range");
      assert(/<td><code>4972<\/code><\/td><td>chrome\.exe<\/td><td>31\.2%<\/td><td>1\.2 GiB<\/td>/.test(html), "row");
      assert(/<td>System<br><i>protected<\/i><\/td><td>0\.5%<\/td><td>402 MiB<\/td>/.test(html), "protected row");
      assert(/\/kill PID/.test(html), "hint");
      let buttons = reply.payload.reply_markup.inline_keyboard.flat();
      assert(!buttons.some((b) => /^m:procs:memory:/.test(b.callback_data) && /Previous/.test(b.text)), "no previous button on first page");
      const next = buttons.find((b) => b.callback_data === `m:procs:memory:10:${tag}`);
      assert(next && /Next/.test(next.text), "next button");

      before = calls.length;
      await sendUpdate(callbackUpdate(next.callback_data));
      reply = await waitForTelegram((c) => c.method === "sendRichMessage" && calls.indexOf(c) >= before);
      html = reply.payload.rich_message.html;
      assert(agentRequests.at(-1).args.offset === 10 && agentRequests.at(-1).args.sort === "memory", "second page args");
      assert(/Sorted by RAM • Page 2 of 12/.test(html), "second page summary");
      assert(/Showing 11–12 of 120/.test(html), "second page range");
      assert(/<td><code>5100<\/code><\/td><td>code\.exe<\/td>/.test(html), "second page row");
      buttons = reply.payload.reply_markup.inline_keyboard.flat();
      const prev = buttons.find((b) => b.callback_data === `m:procs:memory:0:${tag}`);
      assert(prev && /Previous/.test(prev.text), "previous button");
      assert(buttons.some((b) => b.callback_data === `m:procs:memory:20:${tag}`), "next button on page 2");

      // A plain "m:procs:<tag>" menu press always opens page 1.
      before = calls.length;
      await sendUpdate(callbackUpdate(`m:procs:${tag}`));
      reply = await waitForTelegram((c) => c.method === "sendRichMessage" && calls.indexOf(c) >= before);
      assert(agentRequests.at(-1).args.sort === "cpu" && agentRequests.at(-1).args.offset === 0, "menu opens first page");
    });

    await step("kill requires a valid PID and a confirmation callback", async () => {
      let before = calls.length;
      await sendUpdate(messageUpdate("/kill abc"));
      let reply = await waitForTelegram((c) => c.method === "sendMessage" && calls.indexOf(c) >= before);
      assert(/\/kill PID/.test(reply.payload.text), "usage");
      before = calls.length;
      await sendUpdate(messageUpdate("/kill 4972"));
      reply = await waitForTelegram((c) => c.method === "sendMessage" && calls.indexOf(c) >= before);
      const buttons = reply.payload.reply_markup.inline_keyboard.flat();
      assert(/Confirm|تأكيد/.test(buttons[0].text) && /Close process PID 4972\?/.test(reply.payload.text), "confirm prompt");
      const data = buttons[0].callback_data;
      assert(data === `k:yes:4972:${AGENT_ID.slice(0, 8)}`, `callback data ${data}`);
      agentHandler = (msg) => ({ ok: true, data: { ok: true, message: "Closed chrome.exe" } });
      before = calls.length;
      await sendUpdate(callbackUpdate(data));
      reply = await waitForTelegram((c) => c.method === "sendMessage" && calls.indexOf(c) >= before);
      assert(/Done: Closed chrome\.exe/.test(reply.payload.text), "kill done");
      assert(agentRequests.at(-1).action === "kill" && agentRequests.at(-1).args.pid === 4972, "kill args");
    });

    await step("callbacks with a stale tag are rejected", async () => {
      const before = calls.length;
      await sendUpdate(callbackUpdate("m:status:deadbeef"));
      const reply = await waitForTelegram((c) => c.method === "sendMessage" && calls.indexOf(c) >= before);
      assert(/old or the link changed/.test(reply.payload.text), "stale callback");
    });

    await step("protected process and offline errors are mapped", async () => {
      agentHandler = () => ({ ok: false, code: "protected" });
      let before = calls.length;
      await sendUpdate(callbackUpdate(`k:yes:10:${AGENT_ID.slice(0, 8)}`));
      let reply = await waitForTelegram((c) => c.method === "sendMessage" && calls.indexOf(c) >= before);
      assert(/protected and cannot be closed/.test(reply.payload.text), "protected");
      agentHandler = () => ({ ok: false, code: "offline" });
      before = calls.length;
      await sendUpdate(messageUpdate("/disks"));
      reply = await waitForTelegram((c) => c.method === "sendMessage" && calls.indexOf(c) >= before);
      assert(/not connected right now/.test(reply.payload.text), "offline error");
    });

    await step("disks command formats drive usage", async () => {
      agentHandler = () => ({
        ok: true,
        data: {
          disks: [
            { mountpoint: "C:\\", label: "Windows", fstype: "NTFS", total: 500 * 1024 ** 3, used: 250 * 1024 ** 3, free: 250 * 1024 ** 3, percent: 50, removable: false },
            { mountpoint: "E:\\", label: "USB", fstype: "exFAT", total: 64 * 1024 ** 3, used: 10 * 1024 ** 3, free: 54 * 1024 ** 3, percent: 15.6, removable: true },
          ],
        },
      });
      const before = calls.length;
      await sendUpdate(messageUpdate("/disks"));
      const reply = await waitForTelegram((c) => c.method === "sendRichMessage" && calls.indexOf(c) >= before);
      const html = reply.payload.rich_message.html;
      assert(/<h3>Disks \(2\)<\/h3>/.test(html), "count");
      assert(/<td><b>Windows<\/b><br><i>C:\\ • NTFS<\/i><\/td><td><b>50%<\/b><\/td><td>250\.0 GiB \/ 500\.0 GiB<\/td><td>250\.0 GiB<\/td>/.test(html), "drive row");
      assert(/<td><b>USB<\/b><br><i>E:\\ • exFAT • removable<\/i><\/td><td><b>15\.6%<\/b><\/td>/.test(html), "removable tag");
    });

    await step("term and cmd render HTML code blocks with repeat and direct replies", async () => {
      const seen = [];
      agentHandler = (msg) => {
        seen.push(msg);
        const output = msg.args.command === "escape"
          ? "A <B> & \"C\"\nline2"
          : msg.args.shell === "cmd" ? "Windows IP Configuration" : "PS C:\\Users>";
        return {
          ok: true,
          data: {
            output,
            running: false,
            alive: true,
            truncated: false,
            exit_code: 0,
            timed_out: false,
            cancelled: false,
          },
        };
      };
      const tag = AGENT_ID.slice(0, 8);
      let before = calls.length;
      await sendUpdate(messageUpdate("/term Get-Date"));
      let reply = await waitForTelegram((c) => c.method === "sendMessage" && calls.indexOf(c) >= before);
      let text = reply.payload.text;
      assert(seen.at(-1).action === "term" && seen.at(-1).args.shell === "powershell" && seen.at(-1).args.command === "Get-Date", "powershell exec");
      assert(reply.payload.parse_mode === "HTML", "parse_mode html");
      assert(/^<b>PowerShell<\/b> &gt; <code>Get-Date<\/code>\n<pre>PS C:\\Users&gt;<\/pre>\n\[exit code: 0\]$/.test(text), `term html: ${text}`);
      let repeat = reply.payload.reply_markup.inline_keyboard.flat().find((b) => b.callback_data === `t:run:${tag}`);
      assert(repeat && /Repeat command/.test(repeat.text), "repeat button");
      const termMsgId = reply.messageId;

      const repeatBefore = calls.length;
      await sendUpdate(callbackUpdate(repeat.callback_data));
      const repeated = await waitForTelegram((c) => c.method === "sendMessage" && calls.indexOf(c) >= repeatBefore);
      assert(seen.at(-1).args.command === "Get-Date" && seen.at(-1).args.shell === "powershell", "repeat reruns last term");
      assert(/<code>Get-Date<\/code>/.test(repeated.payload.text), "repeat output");

      const replyBefore = calls.length;
      await sendUpdate(messageUpdate("hostname", { replyTo: termMsgId }));
      reply = await waitForTelegram((c) => c.method === "sendMessage" && calls.indexOf(c) >= replyBefore);
      assert(seen.at(-1).args.command === "hostname" && seen.at(-1).args.shell === "powershell", "reply runs in same shell");
      assert(/<b>PowerShell<\/b> &gt; <code>hostname<\/code>/.test(reply.payload.text), "reply output header");
      assert(reply.payload.reply_markup.inline_keyboard.flat().some((b) => b.callback_data === `t:run:${tag}`), "reply output has repeat");

      before = calls.length;
      await sendUpdate(messageUpdate("/cmd ipconfig /all"));
      reply = await waitForTelegram((c) => c.method === "sendMessage" && calls.indexOf(c) >= before);
      assert(seen.at(-1).args.shell === "cmd" && seen.at(-1).args.command === "ipconfig /all", "cmd exec");
      assert(/^<b>CMD<\/b> &gt; <code>ipconfig \/all<\/code>\n<pre>Windows IP Configuration<\/pre>/.test(reply.payload.text), "cmd html");
      const cmdMsgId = reply.messageId;

      const cmdReplyBefore = calls.length;
      await sendUpdate(messageUpdate("dir", { replyTo: cmdMsgId }));
      reply = await waitForTelegram((c) => c.method === "sendMessage" && calls.indexOf(c) >= cmdReplyBefore);
      assert(seen.at(-1).args.shell === "cmd" && seen.at(-1).args.command === "dir", "reply keeps CMD shell");
      assert(/<b>CMD<\/b> &gt; <code>dir<\/code>/.test(reply.payload.text), "cmd reply output");

      const escapeBefore = calls.length;
      await sendUpdate(messageUpdate("/term escape"));
      reply = await waitForTelegram((c) => c.method === "sendMessage" && calls.indexOf(c) >= escapeBefore);
      assert(reply.payload.text.includes("<pre>A &lt;B&gt; &amp; \"C\"\nline2</pre>"), "output is HTML escaped inside pre");

      before = calls.length;
      await sendUpdate(messageUpdate("/term"));
      reply = await waitForTelegram((c) => c.method === "sendMessage" && calls.indexOf(c) >= before);
      assert(/Type the command after \/term/.test(reply.payload.text), "term usage");
      assert(!reply.payload.parse_mode, "usage is plain text");
    });

    await step("plain reply to a non-terminal message is still unknown text", async () => {
      const count = agentRequests.filter((r) => r.action === "term").length;
      const before = calls.length;
      await sendUpdate(messageUpdate("hostname", { replyTo: 424242 }));
      const reply = await waitForTelegram((c) => c.method === "sendMessage" && calls.indexOf(c) >= before);
      assert(/don't understand/.test(reply.payload.text), "unknown reply");
      assert(agentRequests.filter((r) => r.action === "term").length === count, "no terminal call for unknown reply");
    });

    await step("stop cancels the running terminal command", async () => {
      agentHandler = (msg) => ({ ok: true, data: { running: false, stopped: msg.args.shell === "all" } });
      let before = calls.length;
      await sendUpdate(messageUpdate("/stop"));
      let reply = await waitForTelegram((c) => c.method === "sendMessage" && calls.indexOf(c) >= before);
      assert(/Stopped the running command/.test(reply.payload.text), "stop done");
      assert(agentRequests.at(-1).action === "term_cancel" && agentRequests.at(-1).args.shell === "all", "cancel args");
      agentHandler = () => ({ ok: true, data: { running: false, stopped: false } });
      before = calls.length;
      await sendUpdate(messageUpdate("/stop cmd"));
      reply = await waitForTelegram((c) => c.method === "sendMessage" && calls.indexOf(c) >= before);
      assert(/No command is running/.test(reply.payload.text), "stop idle");
      assert(agentRequests.at(-1).args.shell === "cmd", "cancel cmd");
    });

    await step("power menu requires confirmation before sending", async () => {
      agentHandler = () => ({ ok: true, data: { ok: true, dry_run: false, message: "ok" } });
      let before = calls.length;
      await sendUpdate(messageUpdate("/power"));
      let reply = await waitForTelegram((c) => c.method === "sendMessage" && calls.indexOf(c) >= before);
      const buttons = reply.payload.reply_markup.inline_keyboard.flat();
      assert(buttons.some((b) => b.callback_data === `p:ask:restart:${AGENT_ID.slice(0, 8)}`), "restart button");
      before = calls.length;
      await sendUpdate(callbackUpdate(`p:ask:restart:${AGENT_ID.slice(0, 8)}`));
      reply = await waitForTelegram((c) => c.method === "sendMessage" && calls.indexOf(c) >= before);
      assert(/Confirm: restart\?/.test(reply.payload.text), "confirm text");
      const confirm = reply.payload.reply_markup.inline_keyboard.flat()[0];
      assert(confirm.callback_data === `p:yes:restart:${AGENT_ID.slice(0, 8)}`, "confirm data");
      assert(agentRequests.filter((r) => r.action === "power").length === 0, "no power call before confirmation");
      before = calls.length;
      await sendUpdate(callbackUpdate(confirm.callback_data));
      reply = await waitForTelegram((c) => c.method === "sendMessage" && calls.indexOf(c) >= before);
      assert(/restart command sent/.test(reply.payload.text), "power sent");
      assert(agentRequests.at(-1).action === "power" && agentRequests.at(-1).args.action === "restart", "power args");
    });

    await step("power cancel callback goes back without running anything", async () => {
      const before = calls.length;
      const count = agentRequests.filter((r) => r.action === "power").length;
      await sendUpdate(callbackUpdate(`p:no:${AGENT_ID.slice(0, 8)}`));
      const reply = await waitForTelegram((c) => c.method === "sendMessage" && calls.indexOf(c) >= before);
      assert(/Cancelled\./.test(reply.payload.text), "cancel text");
      assert(agentRequests.filter((r) => r.action === "power").length === count, "no power call");
    });

    await step("screenshot is sent as a Telegram photo", async () => {
      const jpeg = Buffer.from([0xff, 0xd8, 0xff, 0xe0, 0x00, 0x10, 0x4a, 0x46, 0x49, 0x46, 0x00]).toString("base64");
      agentHandler = () => ({ ok: true, data: { image: jpeg, width: 1280, height: 720 } });
      let before = calls.length;
      await sendUpdate(messageUpdate("/shot"));
      const photo = await waitForTelegram((c) => c.method === "sendPhoto" && calls.indexOf(c) >= before);
      assert(photo.hasPhoto === true, "photo part present");
      assert(/Screenshot — 1280×720/.test(photo.text), "caption");
      assert(photo.raw.includes(Buffer.from([0xff, 0xd8, 0xff, 0xe0])), "jpeg bytes embedded");
      assert(agentRequests.at(-1).action === "screenshot" && agentRequests.at(-1).args.monitor === undefined, "primary without monitor arg");
      agentHandler = () => ({ ok: true, data: { image: "" } });
      before = calls.length;
      await sendUpdate(messageUpdate("/shot"));
      const reply = await waitForTelegram((c) => c.method === "sendMessage" && calls.indexOf(c) >= before);
      assert(/Could not take a screenshot/.test(reply.payload.text), "shot failure");
    });

    await step("shot asks which monitor to capture when several exist", async () => {
      const jpeg = Buffer.from([0xff, 0xd8, 0xff, 0xe0, 0x00, 0x10, 0x4a, 0x46, 0x49, 0x46, 0x00]).toString("base64");
      agentHandler = (msg) => {
        if (msg.args.monitor === undefined) {
          return {
            ok: true,
            data: {
              choose_monitor: true,
              monitors: [
                { index: 0, width: 1920, height: 1080, primary: true },
                { index: 1, width: 2560, height: 1440, primary: false },
              ],
            },
          };
        }
        return {
          ok: true,
          data: { image: jpeg, width: 1280, height: 720, monitor_index: msg.args.monitor, monitor_count: 2 },
        };
      };
      const tag = AGENT_ID.slice(0, 8);
      const before = calls.length;
      await sendUpdate(messageUpdate("/shot"));
      const ask = await waitForTelegram((c) => c.method === "sendMessage" && calls.indexOf(c) >= before);
      assert(/More than one screen/.test(ask.payload.text), "monitor prompt");
      const buttons = ask.payload.reply_markup.inline_keyboard.flat();
      const first = buttons.find((b) => b.callback_data === `m:shot:0:${tag}`);
      const second = buttons.find((b) => b.callback_data === `m:shot:1:${tag}`);
      assert(first && /Screen 1 — 1920×1080 • primary/.test(first.text), "primary screen button");
      assert(second && /Screen 2 — 2560×1440/.test(second.text) && !/primary/.test(second.text), "secondary screen button");

      const shotBefore = calls.length;
      await sendUpdate(callbackUpdate(second.callback_data));
      const photo = await waitForTelegram((c) => c.method === "sendPhoto" && calls.indexOf(c) >= shotBefore);
      assert(agentRequests.at(-1).args.monitor === 1, "chosen monitor sent to agent");
      assert(/Screenshot — Screen 2 of 2 — 1280×720/.test(photo.text), "monitor caption");
    });

    await step("large terminal output is split into HTML code blocks", async () => {
      agentHandler = () => ({
        ok: true,
        data: { output: ("line\n").repeat(3000), running: false, alive: true, exit_code: 0 },
      });
      const tag = AGENT_ID.slice(0, 8);
      const before = calls.length;
      await sendUpdate(messageUpdate("/term dir"));
      // Wait for the final chunk carrying the status footer before asserting.
      await waitForTelegram((c) => c.method === "sendMessage" && calls.indexOf(c) >= before && /output truncated/.test(c.payload.text || ""), 15_000);
      const sent = calls.slice(before).filter((c) => c.method === "sendMessage");
      assert(sent.length >= 2, `expected multiple chunks, got ${sent.length}`);
      assert(sent.every((c) => c.payload.text.length <= 3800), "chunk size limit");
      assert(sent.every((c) => c.payload.parse_mode === "HTML"), "html parse mode");
      assert(sent.every((c) => /<pre>[\s\S]*<\/pre>/.test(c.payload.text)), "each chunk has a pre block");
      assert(/<b>PowerShell<\/b> &gt; <code>dir<\/code>/.test(sent[0].payload.text), "header only on first chunk");
      const last = sent.at(-1);
      assert(/\[exit code: 0 • output truncated\]/.test(last.payload.text), "truncated footer on last chunk");
      assert(last.payload.reply_markup.inline_keyboard.flat().some((b) => b.callback_data === `t:run:${tag}`), "repeat button on last chunk");
      assert(!sent.slice(0, -1).some((c) => c.payload.reply_markup), "no repeat button on earlier chunks");

      // Replying to any chunk (here the first) reruns the same command and shell.
      await sleep(300);
      const replyBefore = calls.length;
      const firstChunkId = sent[0].messageId;
      await sendUpdate(messageUpdate("ipconfig", { replyTo: firstChunkId }));
      const reply = await waitForTelegram((c) => c.method === "sendMessage" && calls.indexOf(c) >= replyBefore);
      assert(agentRequests.at(-1).action === "term" && agentRequests.at(-1).args.command === "ipconfig", "reply to chunk runs command");
      assert(/<b>PowerShell<\/b> &gt; <code>ipconfig<\/code>/.test(reply.payload.text), "reply header");
    });

    await step("second user cannot steal the linked PC's code (even spaced like the GUI)", async () => {
      const before = calls.length;
      await sendUpdate(messageUpdate("4829 1300", { userId: 2002, username: "intruder" }));
      const reply = await waitForTelegram((c) => c.method === "sendMessage" && calls.indexOf(c) >= before);
      assert(/already linked to another Telegram account/.test(reply.payload.text), "code taken");
    });

    await step("pairing failures are rate limited after 5 attempts", async () => {
      for (let i = 0; i < 4; i++) {
        const before = calls.length;
        await sendUpdate(messageUpdate(`1111000${i}`, { userId: 3003 }));
        await waitForTelegram((c) => c.method === "sendMessage" && calls.indexOf(c) >= before);
      }
      const before = calls.length;
      await sendUpdate(messageUpdate("11110009", { userId: 3003 }));
      const reply = await waitForTelegram((c) => c.method === "sendMessage" && calls.indexOf(c) >= before);
      assert(/Too many wrong attempts\. Wait \d+ minutes/.test(reply.payload.text), `rate limit text: ${reply.payload.text}`);
    });

    await step("agent replacement closes the old socket and keeps binding", async () => {
      const old = agentWs;
      const closed = new Promise((resolve) => old.addEventListener("close", resolve));
      const state2 = await connectAgent({ name: "Gaming-PC" });
      assert(state2.linked === true && state2.username === "@tester", "replacement keeps linked state");
      await Promise.race([closed, sleep(3000)]);
      const before = calls.length;
      agentHandler = () => ({ ok: true, data: { hostname: "GAMING-PC", os: "Windows 11", uptime_seconds: 10 } });
      await sendUpdate(messageUpdate("/status"));
      const reply = await waitForTelegram((c) => c.method === "sendRichMessage" && calls.indexOf(c) >= before);
      assert(/<h3>GAMING-PC<\/h3>/.test(reply.payload.rich_message.html), "still routed after reconnect");
    });

    await step("unlink confirmation removes the binding", async () => {
      let before = calls.length;
      await sendUpdate(callbackUpdate(`m:unlink:${AGENT_ID.slice(0, 8)}`));
      let reply = await waitForTelegram((c) => c.method === "sendMessage" && calls.indexOf(c) >= before);
      const buttons = reply.payload.reply_markup.inline_keyboard.flat();
      assert(/Unlink this PC/.test(reply.payload.text), "unlink confirm");
      const yes = buttons.find((b) => b.callback_data === `u:yes:${AGENT_ID.slice(0, 8)}`);
      assert(yes, "yes button");
      const unlinked = waitForAgentEvent((ws, m) => m.type === "unlinked");
      before = calls.length;
      await sendUpdate(callbackUpdate(yes.callback_data));
      reply = await waitForTelegram((c) => c.method === "sendMessage" && calls.indexOf(c) >= before);
      const evt = await unlinked;
      assert(evt.reason === "user", "unlink reason");
      assert(/Unlinked\./.test(reply.payload.text), "unlinked text");
      before = calls.length;
      await sendUpdate(messageUpdate("/status"));
      reply = await waitForTelegram((c) => c.method === "sendMessage" && calls.indexOf(c) >= before);
      assert(/Welcome to PC Remote Bot/.test(reply.payload.text), "welcome after unlink");
    });

    await step("relinking with the same code works again", async () => {
      const before = calls.length;
      await sendUpdate(messageUpdate(AGENT_CODE));
      const reply = await waitForTelegram((c) => c.method === "sendMessage" && calls.indexOf(c) >= before);
      assert(/Linked to: Gaming-PC/.test(reply.payload.text), "relink");
    });

    await step("offline timeout is reported", async () => {
      // Close the agent socket, then press an old button: the tag still matches
      // but the request must answer with the offline message.
      agentWs.close();
      await sleep(400);
      const before = calls.length;
      await sendUpdate(callbackUpdate(`m:status:${AGENT_ID.slice(0, 8)}`));
      const reply = await waitForTelegram((c) => c.method === "sendMessage" && calls.indexOf(c) >= before);
      assert(/not connected right now/.test(reply.payload.text), `offline text: ${reply.payload.text}`);
    });

    await step("valid code for an offline PC is rejected", async () => {
      const before = calls.length;
      await sendUpdate(messageUpdate(AGENT_CODE, { userId: 4004 }));
      const reply = await waitForTelegram((c) => c.method === "sendMessage" && calls.indexOf(c) >= before);
      assert(/already linked to another Telegram account|not connected right now/.test(reply.payload.text), "offline/code taken");
    });
  } finally {
    try {
      agentWs?.close();
    } catch {
      // ignore
    }
    if (wrangler) {
      if (process.platform === "win32") {
        spawn("taskkill", ["/pid", String(wrangler.pid), "/T", "/F"], { stdio: "ignore" });
      } else {
        wrangler.kill("SIGTERM");
      }
    }
    tgServer.close();
    await sleep(300);
    if (failures > 0) {
      console.error("\n--- wrangler output ---\n" + wranglerLog.slice(-4000));
    }
  }

  console.log(`\n${passed.length} relay tests passed.`);
  process.exit(failures > 0 ? 1 : 0);
}

main().catch((error) => {
  console.error(error);
  console.error("\n--- wrangler output ---\n");
  console.error("(wrangler log printed below if captured)");
  process.exit(1);
});
