# PC Remote relay (Telegram bot · Online mode)

A 100% free relay for PC Remote's **Online** mode: one shared Telegram bot lets any
paired user control their Windows PC from any network, without port forwarding,
a VPN, or a paid server.

It runs on the **Cloudflare Workers Free plan**:

- One Worker (`src/index.js`) with the routes `GET /health`, `POST /telegram`
  (Telegram webhook), `GET /agent/ws` (WebSocket from the Windows agent), and
  `GET`/`HEAD /updates/*` (in-app update manifests and installer files).
- One SQLite-backed Durable Object (`Relay` in `src/relay.js`) that holds the
  paired-agent records, one WebSocket per PC agent, and forwards requests.
- One free KV namespace (`UPDATES`, bound in `wrangler.jsonc`) that stores only
  the public update manifests and installer files. No user data or secrets.
- No R2, no paid add-ons, no credit card.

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
- Update base: `https://pc-remote-relay.pc-remote-relay.workers.dev/updates`
  (`agent/latest.json`, `agent/pc-remote-agent.exe`, `agent/PC-Remote-Setup.exe`,
  `android/latest.json`, `android/PC-Remote.apk`)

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
4. **Create the free update KV namespace:**
   ```bash
   npx wrangler kv namespace create UPDATES
   ```
   Copy the printed namespace `id` into the `kv_namespaces` entry for
   `UPDATES` in `wrangler.jsonc` (the repository's file already has the shared
   deployment's id; replace it for your own account). A Worker deploy fails
   fast if the binding is missing; at runtime `/updates/*` returns `503
   {"ok":false,"error":"updates_unavailable"}` until the binding is valid.
5. **Deploy:**
   ```bash
   npx wrangler deploy
   ```
   The output prints the public URL
   (`https://pc-remote-relay.<your-subdomain>.workers.dev`).
6. **Register the webhook** with Telegram (run locally, replace the three
   placeholders; keep the token out of shell history if you prefer):
   ```bash
   curl "https://api.telegram.org/bot<BOT_TOKEN>/setWebhook" \
     -H "content-type: application/json" \
     -d '{"url":"https://<worker-url>/telegram","secret_token":"<WEBHOOK_SECRET>","allowed_updates":["message","callback_query"]}'
   ```
7. **Point PC Remote at the deployment:**
   - `agent/src/online.rs`: set `DEFAULT_RELAY_URL` to
     `wss://<worker-url>` (or `https://<worker-url>`), or override per machine with
     the `PC_REMOTE_RELAY_URL` environment variable, `--relay <url>` on the agent
     CLI, or `"relay_url"` in `agent_config.json`. The agent's update base follows
     this relay (`http(s)://<worker-host>/updates`); `PC_REMOTE_UPDATE_URL` can
     override it separately.
   - `android/app/src/main/java/com/pcremote/app/AppUpdater.kt`: set
     `DEFAULT_UPDATE_BASE` to `https://<worker-url>/updates`.
   - `android/app/src/main/res/values/strings.xml` and `values-ar/strings.xml`:
     set `online_bot_username` to the real bot username (without `@`).
   - Rebuild the agent exe and the APK, then publish the first release (below).

## Update hosting (free)

`scripts/publish-release.mjs` packs the latest agent/Android artifacts into the
`UPDATES` KV namespace and writes the `latest.json` manifests that the agent and
app check. It reads versions from `agent/Cargo.toml` and
`android/app/build.gradle.kts` (they must match), refuses missing or wrongly
typed files, and uploads binaries before manifests so no client can see a
manifest pointing at absent bytes.

From `cloudflare/` after `npm install` and `wrangler login`:

```bash
node scripts/publish-release.mjs --dry-run --notes "What changed"
node scripts/publish-release.mjs --verify --notes "What changed"
```

- Defaults: `agent\target\release\pc-remote-agent.exe`, `dist\PC-Remote.apk`,
  and `dist\PC-Remote-Setup.exe` (built by `node scripts/build-setup.mjs` from the
  repository root with Inno Setup 6).
- `--only agent` / `--only android` publish one platform; `--no-setup` skips the
  Windows setup exe; `--local` writes to local `wrangler dev` KV instead of
  production; `--agent`, `--apk`, `--setup` override paths; `--base-url` changes
  the URL checked by `--verify`.
- The script invokes Wrangler's JS entry point with Node directly, so it works
  from PowerShell/cmd without shell-quoting issues.

KV keys and endpoints:

| KV key | Worker URL | Notes |
|---|---|---|
| `agent/latest.json` | `/updates/agent/latest.json` | `{version,url,sha256,size,notes}`; `Cache-Control: no-cache` |
| `agent/pc-remote-agent.exe` | `/updates/agent/pc-remote-agent.exe` | Windows executable; SHA-256 in manifest |
| `agent/PC-Remote-Setup.exe` | `/updates/agent/PC-Remote-Setup.exe` | Windows setup wizard (same exe as the GitHub release asset) |
| `android/latest.json` | `/updates/android/latest.json` | `{version,version_code,url,sha256,size,notes}`; `Cache-Control: no-cache` |
| `android/PC-Remote.apk` | `/updates/android/PC-Remote.apk` | signed APK; SHA-256 in manifest |

- Only `GET` and `HEAD` are allowed; other methods get `405` with
  `Allow: GET, HEAD`. Unknown paths or missing keys return `404` JSON; a missing
  or failing `UPDATES` binding returns `503`.
- Downloads are served with `Content-Disposition: attachment`, `nosniff`, and
  `Cache-Control: public, max-age=300`. Binary `GET`/`HEAD` responses carry the
  exact `Content-Length`.
- Manifest URLs can be relative (`/updates/...`) or absolute HTTPS URLs.
  Clients verify the SHA-256 and byte size before installing; keep the manifest
  and uploaded file in sync by always using the publish script.
- Free KV limits (1 GB storage, 100k reads/day, 1k writes/day, 25 MiB per
  value) are far above what the ~2.3 MB exe, ~3 MB setup exe, and ~0.55 MB APK
  need. Publish writes 2-5 keys per release.

The agent checks `<update-base>/agent/latest.json` from its **Software update**
card (or `--check-update` / `--update` on the CLI) and updates itself. The
Android app checks `DEFAULT_UPDATE_BASE/android/latest.json` from **Settings →
App update**, downloads its APK into app cache, verifies it, and opens the
system installer through `UpdateFileProvider`. No client fetches releases from
GitHub.

## Local development and tests

For `wrangler dev`, copy `.dev.vars.example` to `.dev.vars` (git-ignored) and fill
in `TELEGRAM_BOT_TOKEN`, `TELEGRAM_WEBHOOK_SECRET`, and optionally
`TELEGRAM_API_BASE` to point at a local mock Telegram API.

```bash
npm test
```

`npm test` runs three plain-Node suites:

- `test/updates.test.mjs` (8 checks) — `GET`/`HEAD` on every `/updates/*` route,
  `404` for missing keys/unknown paths, `405` for non-GET methods, `503` when
  the `UPDATES` binding is absent, manifest/no-cache headers, attachment headers
  and exact content lengths for binary files.
- `test/publish.test.mjs` (5 checks) — version parsing/matching from
  `Cargo.toml` and `build.gradle.kts`, manifest shapes, SHA-256/size
  computation, and magic-header validation for exe/setup/APK.
- `test/relay.integration.mjs` (35 checks) — starts `wrangler dev` on
  `127.0.0.1:8787` and a mock Telegram API on `127.0.0.1:9911`, then checks
  webhook secret, pairing/rate limiting, Arabic replies, callbacks, rich
  status/process/disk tables (RTL + plain-text fallback), status warnings,
  network/top-process rows, process pagination, live-socket selection,
  kill/power/unlink confirmations, HTML terminal code blocks (repeat button and
  reply-to-run), monitor-selection screenshots, message chunking, agent
  reconnect, unlink, and offline timeout.

The suites need no real bot token and do not touch production. To test the
update endpoints against a local Worker, run `wrangler dev --local` and publish
to local KV with `node scripts/publish-release.mjs --local --no-setup` (or
`--only android`).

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
- Update files in KV are public release artifacts and contain no secrets. The
  agent and app verify the manifest's SHA-256 and byte size before installing,
  reject non-HTTPS downloads (loopback HTTP for tests only), and cap download
  sizes. `agent_config.json` (PIN hash, online secret) is never overwritten by
  an agent update.
- `/updates/*` is read-only (`GET`/`HEAD`); there is no upload or delete route
  in the Worker. Only someone with Cloudflare account access can publish via
  `wrangler`.

## Free-tier notes

- Workers Free: 100,000 requests/day; Durable Objects Free: 100,000 requests/day
  and SQLite storage. A normal session (a few status checks, a screenshot, a
  handful of terminal commands) uses well under 100 requests.
- The agent reconnects with backoff 1s → 30s and sends a ping every 20s; idle
  sockets hibernate and only wake on real traffic.
- Live screen streaming/remote touch stays in Local (LAN) mode; Online mode is
  intentionally limited to the Telegram commands above.
- Workers KV Free: 100,000 reads/day, 1,000 writes/day, 1 GB storage, 25 MiB
  per value. Update checks/downloads are small and infrequent (a release is 2-5
  writes and a few reads per client); assets are cached for 5 minutes at the
  edge and manifests are `no-cache`.
- Workers Free CPU/subrequest and Durable Objects free limits apply as before;
  publishing a release uses the same Wrangler login, no extra services.
