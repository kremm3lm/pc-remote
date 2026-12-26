# PC Remote relay (Telegram bot · Online mode)

A 100% free relay for PC Remote's **Online** mode: one shared Telegram bot lets any
paired user control their Windows PC from any network, without port forwarding,
a VPN, or a paid server.

It runs on the **Cloudflare Workers Free plan**:

- One Worker (`src/index.js`) with three routes: `GET /health`, `POST /telegram`
  (Telegram webhook) and `GET /agent/ws` (WebSocket from the Windows agent).
- One SQLite-backed Durable Object (`Relay` in `src/relay.js`) that holds the
  paired-agent records, one WebSocket per PC agent, and forwards requests.
- No KV, no R2, no paid add-ons, no credit card.

## How it works

1. The Windows agent opens an **outbound** WSS connection to `/agent/ws` using a
   random per-install `online_id` + `online_secret` saved in `agent_config.json`.
2. Every time the agent starts it prints a new random **8-digit pairing code** in
   the agent window.
3. The user sends that code to the bot (or opens the bot from the app's Online
   section, which pre-fills the code through `https://t.me/<bot>?start=<code>`).
4. The relay links that Telegram user ↔ agent and forwards only allow-listed
   actions: `status`, `disks`, `processes`, `kill`, `power`, `term`,
   `term_cancel`, `screenshot`.
5. The bot shows the PC's reply; destructive actions (kill, power, unlink) ask
   for an inline-button confirmation first.

The PC never accepts inbound connections for Online mode. The bot token exists
only as a Worker secret — it is never in the APK, the agent exe, or this repo.

## Shared deployment

The repository's shared deployment uses:

- Telegram bot: [`@pcremote_online_bot`](https://t.me/pcremote_online_bot)
- Worker / health check: `https://pc-remote-relay.pc-remote-relay.workers.dev/health`
- Agent WebSocket: `wss://pc-remote-relay.pc-remote-relay.workers.dev/agent/ws`
- Telegram webhook: `https://pc-remote-relay.pc-remote-relay.workers.dev/telegram`

The bot token and webhook secret are stored as encrypted Worker secrets via
`wrangler secret put`; the local `.dev.vars` file is git-ignored. The agent's
built-in `DEFAULT_RELAY_URL` is `wss://pc-remote-relay.pc-remote-relay.workers.dev`.

## One-time deployment (free)

Prerequisites: a Telegram account, a free Cloudflare account, Node.js 20+.

1. **Create the bot** — talk to [@BotFather](https://t.me/BotFather), send
   `/newbot`, choose a name and a username ending in `bot`. Note the username
   (without `@`) and the bot token. **Never commit or paste the token anywhere
   public.**
2. **Log in to Cloudflare** (opens a browser, no card needed):
   ```bash
   cd cloudflare
   npm install
   npx wrangler login
   ```
3. **Store the two Worker secrets** (interactive prompts — nothing is written to
   git):
   ```bash
   npx wrangler secret put TELEGRAM_BOT_TOKEN
   npx wrangler secret put TELEGRAM_WEBHOOK_SECRET
   ```
   For `TELEGRAM_WEBHOOK_SECRET`, use a long random string (for example
   `openssl rand -hex 32`, or 32+ random characters from a password manager).
4. **Deploy:**
   ```bash
   npx wrangler deploy
   ```
   The output prints the public URL
   (`https://pc-remote-relay.<your-subdomain>.workers.dev`).
5. **Register the webhook** with Telegram (run locally, replace the three
   placeholders; keep the token out of shell history if you prefer):
   ```bash
   curl "https://api.telegram.org/bot<BOT_TOKEN>/setWebhook" \
     -H "content-type: application/json" \
     -d '{"url":"https://<worker-url>/telegram","secret_token":"<WEBHOOK_SECRET>","allowed_updates":["message","callback_query"]}'
   ```
6. **Point PC Remote at the deployment:**
   - `agent/src/online.rs`: set `DEFAULT_RELAY_URL` to
     `wss://<worker-url>` (or `https://<worker-url>`), or override per machine with
     the `PC_REMOTE_RELAY_URL` environment variable, `--relay <url>` on the agent
     CLI, or `"relay_url"` in `agent_config.json`.
   - `android/app/src/main/res/values/strings.xml` and `values-ar/strings.xml`:
     set `online_bot_username` to the real bot username (without `@`).
   - Rebuild the agent exe and the APK.

## Local development and tests

For `wrangler dev`, copy `.dev.vars.example` to `.dev.vars` (git-ignored) and fill
in `TELEGRAM_BOT_TOKEN`, `TELEGRAM_WEBHOOK_SECRET`, and optionally
`TELEGRAM_API_BASE` to point at a local mock Telegram API.

```bash
npm test
```

`test/relay.integration.mjs` starts `wrangler dev` on `127.0.0.1:8787` and a mock
Telegram API on `127.0.0.1:9911`, then runs 29 end-to-end relay checks: webhook
secret, pairing/rate limiting, Arabic replies, callbacks, kill/power/unlink
confirmations, terminal commands, screenshot multipart upload, message chunking,
agent reconnect, unlink, and offline timeout. It needs no real bot token and
does not touch production.

To exercise the real Rust agent against a local relay:

```powershell
# terminal 1 (inside cloudflare/):
npx wrangler dev --local --port 8787 --var TELEGRAM_BOT_TOKEN:test `
  --var TELEGRAM_WEBHOOK_SECRET:test --var TELEGRAM_API_BASE:http://127.0.0.1:9911

# terminal 2 (inside agent/):
cargo run -- --cli --config C:\Temp\pc-remote-e2e.json --relay http://127.0.0.1:8787
```

Then send the pairing code from the agent window to the mock Telegram API.

## Security notes

- Telegram webhook requests must carry `x-telegram-bot-api-secret-token`
  matching `TELEGRAM_WEBHOOK_SECRET`; all other requests get `403`.
- Agent credentials are validated on every WebSocket upgrade. The agent sends
  the per-install secret; the relay stores only its SHA-256 hash.
- Pairing codes are single-use per binding, expire when the agent restarts with
  a new code, and failed pairings are rate-limited (5 failures per 10 minutes
  per Telegram user).
- The relay only forwards `res` messages from an agent to the waiter that sent
  the matching request id; agents cannot send arbitrary commands to the bot.
- `/unlink` and confirmation prompts let the user detach a PC from the bot.
- Messages and results pass through Telegram and the relay in memory; the
  relay's SQLite state stores agent credentials hashes, agent names, pairing
  codes, Telegram bindings, and pairing-failure counters only.

## Free-tier notes

- Workers Free: 100,000 requests/day; Durable Objects Free: 100,000 requests/day
  and SQLite storage. A normal session (a few status checks, a screenshot, a
  handful of terminal commands) uses well under 100 requests.
- The agent reconnects with backoff 1s → 30s and sends a ping every 20s; idle
  sockets hibernate and only wake on real traffic.
- Live screen streaming/remote touch stays in Local (LAN) mode; Online mode is
  intentionally limited to the Telegram commands above.
