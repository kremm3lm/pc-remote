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

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const PORT = 8787;
const BASE = `http://127.0.0.1:${PORT}`;
const TG_PORT = 9911;
const SECRET = "test-webhook-secret";

const calls = [];
const waiters = [];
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
      record.text = record.payload.text || record.payload.caption || "";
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
    if (method === "sendPhoto") {
      res.end(JSON.stringify({ ok: true, result: { message_id: 2 } }));
    } else if (method === "answerCallbackQuery") {
      res.end(JSON.stringify({ ok: true, result: true }));
    } else {
      res.end(JSON.stringify({ ok: true, result: { message_id: 1 } }));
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

function messageUpdate(text, { userId = 1001, lang = "en", chatType = "private", username = "tester" } = {}) {
  return {
    message: {
      message_id: 10,
      date: Math.floor(Date.now() / 1000),
      chat: { id: userId, type: chatType },
      from: { id: userId, is_bot: false, first_name: "Test", username, language_code: lang },
      text,
    },
  };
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

    await step("status command routes to the agent and formats the reply", async () => {
      agentHandler = (msg) => ({
        ok: true,
        data: {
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
        },
      });
      const before = calls.length;
      await sendUpdate(messageUpdate("/status"));
      const reply = await waitForTelegram((c) => c.method === "sendMessage" && calls.indexOf(c) >= before);
      const text = reply.payload.text;
      assert(/Device status: GAMING-PC/.test(text), "header");
      assert(/CPU: 12\.3%/.test(text) && /RAM: 50\.0%/.test(text), "cpu/ram");
      assert(/8\.0 GiB/.test(text) && /1d 1h 1m/.test(text), "bytes and uptime");
      assert(agentRequests.at(-1).action === "status", "agent action");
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

    await step("processes command sorts and formats", async () => {
      agentHandler = (msg) => ({
        ok: true,
        data: {
          sort: msg.args.sort,
          total: 120,
          processes: [
            { pid: 10, name: "System", cpu_percent: 0.5, memory_bytes: 402 * 1024 ** 2, protected: true },
            { pid: 4972, name: "chrome.exe", cpu_percent: 31.2, memory_bytes: 1.2 * 1024 ** 3, protected: false },
          ],
        },
      });
      let before = calls.length;
      await sendUpdate(messageUpdate("/processes ram"));
      let reply = await waitForTelegram((c) => c.method === "sendMessage" && calls.indexOf(c) >= before);
      assert(agentRequests.at(-1).args.sort === "memory", "sort=memory");
      assert(/Processes — sorted by RAM/.test(reply.payload.text), "header");
      assert(/Top 2 of 120/.test(reply.payload.text), "count");
      assert(/4972 • chrome\.exe • CPU 31\.2% • RAM 1\.2 GiB/.test(reply.payload.text), "row");
      assert(/402 MiB • protected/.test(reply.payload.text), "protected row");
      assert(/\/kill PID/.test(reply.payload.text), "hint");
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
      const reply = await waitForTelegram((c) => c.method === "sendMessage" && calls.indexOf(c) >= before);
      assert(/Disks \(2\)/.test(reply.payload.text), "count");
      assert(/Used 50% • 250\.0 GiB of 500\.0 GiB/.test(reply.payload.text), "drive line");
      assert(/removable/.test(reply.payload.text), "removable tag");
    });

    await step("term and cmd run commands through the agent", async () => {
      const seen = [];
      agentHandler = (msg) => {
        seen.push(msg);
        return {
          ok: true,
          data: {
            output: msg.args.shell === "cmd" ? "Windows IP Configuration" : "PS C:\\Users>",
            running: false,
            alive: true,
            truncated: false,
            exit_code: 0,
            timed_out: false,
            cancelled: false,
          },
        };
      };
      let before = calls.length;
      await sendUpdate(messageUpdate("/term Get-Date"));
      let reply = await waitForTelegram((c) => c.method === "sendMessage" && calls.indexOf(c) >= before);
      assert(seen.at(-1).action === "term" && seen.at(-1).args.shell === "powershell" && seen.at(-1).args.command === "Get-Date", "powershell exec");
      assert(/PowerShell > Get-Date/.test(reply.payload.text) && /exit code: 0/.test(reply.payload.text), "term reply");
      before = calls.length;
      await sendUpdate(messageUpdate("/cmd ipconfig /all"));
      reply = await waitForTelegram((c) => c.method === "sendMessage" && calls.indexOf(c) >= before);
      assert(seen.at(-1).args.shell === "cmd" && seen.at(-1).args.command === "ipconfig /all", "cmd exec");
      assert(/CMD > ipconfig \/all/.test(reply.payload.text), "cmd reply");
      before = calls.length;
      await sendUpdate(messageUpdate("/term"));
      reply = await waitForTelegram((c) => c.method === "sendMessage" && calls.indexOf(c) >= before);
      assert(/Type the command after \/term/.test(reply.payload.text), "term usage");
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
      const before = calls.length;
      await sendUpdate(messageUpdate("/shot"));
      const photo = await waitForTelegram((c) => c.method === "sendPhoto" && calls.indexOf(c) >= before);
      assert(photo.hasPhoto === true, "photo part present");
      assert(/Screenshot — 1280×720/.test(photo.text), "caption");
      assert(photo.raw.includes(Buffer.from([0xff, 0xd8, 0xff, 0xe0])), "jpeg bytes embedded");
      agentHandler = () => ({ ok: true, data: { image: "" } });
      const before2 = calls.length;
      await sendUpdate(messageUpdate("/shot"));
      const reply = await waitForTelegram((c) => c.method === "sendMessage" && calls.indexOf(c) >= before2);
      assert(/Could not take a screenshot/.test(reply.payload.text), "shot failure");
    });

    await step("large terminal output is split into multiple messages", async () => {
      agentHandler = () => ({
        ok: true,
        data: { output: ("line\n").repeat(3000), running: false, alive: true, exit_code: 0 },
      });
      const before = calls.length;
      await sendUpdate(messageUpdate("/term dir"));
      // Wait until at least 2 chunks were sent or timeout
      await waitForTelegram((c) => c.method === "sendMessage" && calls.indexOf(c) >= before);
      await sleep(400);
      const sent = calls.slice(before).filter((c) => c.method === "sendMessage");
      assert(sent.length >= 2, `expected multiple chunks, got ${sent.length}`);
      assert(sent.every((c) => c.payload.text.length <= 3800), "chunk size limit");
    });

    await step("second user cannot steal the linked PC's code", async () => {
      const before = calls.length;
      await sendUpdate(messageUpdate(AGENT_CODE, { userId: 2002, username: "intruder" }));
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
      const reply = await waitForTelegram((c) => c.method === "sendMessage" && calls.indexOf(c) >= before);
      assert(/Device status: GAMING-PC/.test(reply.payload.text), "still routed after reconnect");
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
