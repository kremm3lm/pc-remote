<div align="center">

# 🖥️ PC Remote

**Control your Windows PC from your Android phone — on your local Wi-Fi or from anywhere with a Telegram bot. Lightweight, native, and bilingual.**

[![Version](https://img.shields.io/badge/version-1.2.1-22D3EE?style=flat-square)](https://github.com/kremm3lm/pc-remote/releases/tag/v1.2.1)
[![Agent](https://img.shields.io/badge/agent-Rust%20%E2%80%A2%20~1.5%20MB-10B981?style=flat-square&logo=rust&logoColor=white)](agent/)
[![Android](https://img.shields.io/badge/Android-8.0%2B%20%E2%80%A2%20~460%20KB-3DDC84?style=flat-square&logo=android&logoColor=white)](android/)
[![Relay](https://img.shields.io/badge/relay-Cloudflare%20free-F38020?style=flat-square&logo=cloudflare&logoColor=white)](cloudflare/)
[![Languages](https://img.shields.io/badge/UI-English%20%7C%20%D8%A7%D9%84%D8%B9%D8%B1%D8%A8%D9%8A%D8%A9-F59E0B?style=flat-square)](#language-english--arabic)
[![Platform](https://img.shields.io/badge/Windows-10%2F11%20(64--bit)-0078D6?style=flat-square&logo=windows&logoColor=white)](#requirements--files)

</div>

A fast, zero-bloat remote control suite pairing a **native Rust Windows agent** (`pc-remote-agent.exe`, ~1.5 MB — no Python, .NET, or runtime required) with a **lightweight Android app** (Kotlin + XML Views, ~460 KB APK including bundled **Cairo** and **JetBrains Mono** fonts). It works two ways:

- **Local (LAN):** full control on your home Wi-Fi — live screen stream, mouse/touch and keyboard input, hardware/temperature monitor, processes, disks, power, and a persistent PowerShell/CMD terminal.
- **Online (Telegram bot):** control from any network through one shared Telegram bot. The PC agent dials out to a 100% free Cloudflare Worker relay — no port forwarding, no VPN, no credit card, and no bot token in the app.

---

## ✨ Key Features

- **Obsidian Dark UI:** Clean dark-navy interface (`#05070B` / `#131A26`) with cyan/emerald accents, gradient progress bars, custom SVG line icons, and zero system-dialog clutter.
- **Bilingual (English & Arabic):** Both the app and the Windows agent auto-detect your device language and let you switch live with instant RTL/LTR mirroring. All **218** UI strings are mirrored key-for-key in both languages.
- **Native Agent GUI:** Lightweight Win32/GDI desktop window (no Electron or WebView) showing the LAN pairing PIN, LAN addresses, live connection status, stream quality controls, and the new **Online** card (pairing code or linked Telegram account). The window is freely resizable and maximizable; the content column stays centered and scrolls vertically when the window is short.
- **Live Screen & Input (Local):** JPEG screen streaming (~10 FPS default) over WebSocket with full touch-mouse gestures and keyboard shortcuts (including Arabic text input).
- **Hardware & Temperature Monitor:** Real-time CPU, GPU, VRAM, RAM, uptime, battery, and hardware temperatures (AMD ADL GPU edge/hotspot + CPU thermal zones when exposed; missing sensors stay hidden, never faked).
- **Process & Disk Management:** Search, sort, and kill unprotected processes; inspect disk usage across all drives.
- **Power Controls:** Shut down, restart, lock screen, or cancel a scheduled shutdown — all behind confirmation dialogs.
- **Persistent Terminal:** Built-in **PowerShell** and **CMD** sessions with live streaming output, persistent working directory/variables, UTF-8 Arabic support, and a kill-tree **Stop** button.
- **Online via Telegram (new in 1.2.0):** Pair a PC with the 8-digit code from the agent window, then use bot commands for status, processes, disks, kills, power actions, terminal commands, and screenshots from anywhere. Destructive actions ask for confirmation first.

---

## 📸 Screenshots

| Home | Processes | Disks | Remote | Terminal |
|:---:|:---:|:---:|:---:|:---:|
| <img src="home.jpg" width="180" alt="Home Dashboard" /> | <img src="processes.jpg" width="180" alt="Processes" /> | <img src="disks.jpg" width="180" alt="Disks" /> | <img src="remote.jpeg" width="180" alt="Remote Control" /> | <img src="terminal.jpg" width="180" alt="Terminal" /> |
| System monitor, GPU/CPU temps & power | Search, sort & manage processes | Drive usage & capacity bars | Live screen stream & shortcuts | Persistent PowerShell & CMD |

> Screenshots show the Local-mode tabs; the Telegram **Online** card appears on the login screen since v1.2.0.

---

## 📋 Table of Contents

- [Requirements & Files](#requirements--files)
- [Quick Start](#quick-start)
- [Online Mode (Telegram Bot)](#online-mode-telegram-bot)
- [Using the App](#using-the-app)
- [Language (English & Arabic)](#language-english--arabic)
- [Security](#security)
- [CLI Options & Dry-Run Mode](#cli-options--dry-run-mode)
- [Firewall & Connectivity](#firewall--connectivity)
- [Troubleshooting](#troubleshooting)
- [Building from Source](#building-from-source)
- [Known Limitations](#known-limitations)
- [Project Structure](#project-structure)

---

## 📦 Requirements & Files

```
PC-Remote/
├─ dist/
│  ├─ PC-Remote.apk            ← the app (version 1.2.1, versionCode 5 — ready to install)
│  └─ PC-Remote-Agent.zip      ← the agent (ready to run on any Windows PC)
│                                  ZIP contents: pc-remote-agent.exe + run_agent.bat + README.md
├─ agent/                      ← Rust agent (LAN server + GUI + Online relay client)
│  ├─ Cargo.toml
│  ├─ src/
│  └─ target\release\pc-remote-agent.exe   ← build output
├─ android/                    ← Android app (Kotlin + XML Views, no Compose/AndroidX)
├─ cloudflare/                 ← free Worker + Durable Object relay for the Telegram bot
├─ docs/                       ← PC-Remote-App-Design.md (single-file design snapshot)
├─ home.jpg, processes.jpg, disks.jpg, remote.jpeg, terminal.jpg ← screenshots used above
└─ server/                     ← legacy Python agent (reference/development only — not needed to run)
```

**Requirements:** Windows 10/11 PC (64-bit) + Android 8.0 (API 26) or newer phone. The agent needs **no Python, no .NET and no runtime** — just one exe.

- **Local mode:** phone and PC on the same Wi-Fi network, and TCP port `8765` allowed on Private networks.
- **Online mode:** internet on both the PC and phone, plus a Telegram account. Nothing to install or pay for.

---

## 🚀 Quick Start

### Local (same Wi-Fi)

1. **Install the app:** copy `dist\PC-Remote.apk` to your phone and install it (allow installs from unknown sources if prompted). It updates older versions in place.
2. **Run the agent on the PC:**
   - Extract `dist\PC-Remote-Agent.zip` to a permanent folder (e.g. `C:\PC-Remote-Agent`).
   - Double-click `pc-remote-agent.exe` (or `run_agent.bat`) — **with no arguments**.
   - The **agent window** opens immediately; no internet or installation needed.
   - If Windows Defender / SmartScreen warns (the exe is not code-signed): click **More info**, then **Run anyway**.
   - If Windows Firewall asks, allow **Private networks** (see [Firewall & Connectivity](#firewall--connectivity)).
3. **The agent window** has 5 cards:
   - **Pairing code (PIN):** the big number you type in the app. **Copy** copies it; **Change PIN** opens a small dialog with a fresh random PIN (keep it or type your own, 4–12 digits) and saves it as a hash in `agent_config.json`. After a restart the old PIN is no longer shown ("PIN hidden"): click **Change PIN** to set a new one.
   - **Phone address:** the PC's LAN addresses (e.g. `http://192.168.1.2:8765`), each with a **Copy** button. Use the one on the same network as the phone.
   - **Stream quality:** **Quality** (25–90, steps of 5), **Max width** (480–2560 presets), and **FPS** (1–20). Changes apply to the live stream immediately and are saved automatically.
   - **Phone connection status:** "Phone connected — streaming" while the phone streams, otherwise "No phone connected". Dry-run mode shows an amber warning.
   - **Online (Telegram bot):** shows either the 8-digit pairing code to send to the bot, or the linked Telegram account; amber "Connecting…" when the relay is unreachable. This card is independent of Local mode.
   - The window is DPI-aware, defaults to the Windows display language, and has a language switch (`العربية` / `English`) in the header that saves the choice.
4. **Connect from the phone:**
   - Open the app, and in **Local network (same Wi-Fi)** enter the agent address (e.g. `192.168.1.2:8765`, or just `192.168.1.2` to use port `8765`) and the **pairing code (PIN)**.
   - Optionally keep **Remember this PC** checked to save the address and session; uncheck it if you want to re-enter the PIN next launch.
   - Tap **Connect**.
5. **Keep the agent window open** while using the phone (minimizing is fine). Closing it asks for confirmation and stops the agent; in CLI mode press `Ctrl+C`.

> **Prefer the console?** Run `run_agent.bat --port 8765` (any argument switches to CLI mode) or `--cli`. `--gui` opens the window together with flags like `--pin` or `--dry-run`.
>
> The config file `agent_config.json` is created automatically next to the exe on first run. Configs from the older Python agent are compatible.

### Online (Telegram bot)

1. Start the agent on the PC and make sure it has internet. The **Online** card in the agent window shows an 8-digit pairing code (or already linked account).
2. On the app's login screen, scroll to **Online (Telegram bot)**. Optionally type the 8-digit pairing code from the agent window, then tap **Open the Telegram bot** (it opens `https://t.me/pcremote_online_bot` or `https://t.me/pcremote_online_bot?start=<code>`).
3. In the private chat with the bot, send the 8-digit code (or tap Start when the code was pre-filled). The bot replies **Linked to: <PC name>** and shows a command keyboard.
4. Use the buttons or commands below. No port forwarding, VPN, or extra app is needed — the PC agent dials out to the relay.

---

## 🤖 Online Mode (Telegram Bot)

Online mode is a shared bot backed by a free Cloudflare Worker + SQLite Durable Object relay in `cloudflare/`. One bot serves all users; each PC gets a random per-install `online_id` + `online_secret` stored in `agent_config.json` and a fresh random **8-digit pairing code** shown every time the agent starts. The relay pairs the code with a Telegram account and forwards only allow-listed requests.

The shared bot is [@pcremote_online_bot](https://t.me/pcremote_online_bot), and the production agent's built-in relay endpoint is `wss://pc-remote-relay.pc-remote-relay.workers.dev` (health check: `https://pc-remote-relay.pc-remote-relay.workers.dev/health`).

| Command | What it does |
|---|---|
| `/start` | Link flow / welcome and current PC |
| `/status` | CPU, GPU, RAM, uptime, battery, OS and user summary |
| `/processes [cpu\|ram\|name]` | Top processes sorted by CPU, RAM, or name |
| `/disks` | Disk usage for all drives |
| `/shot` | Take a screenshot and send it as a photo |
| `/term <command>` | Run a command in the persistent PowerShell session |
| `/cmd <command>` | Run a command in the persistent CMD session |
| `/stop` | Cancel the running terminal command |
| `/kill <PID>` | Close a process (asks for confirmation first) |
| `/power` | Inline buttons for shut down / restart / lock / cancel scheduled shutdown (confirmation first) |
| `/unlink` | Detach this PC from your Telegram account (confirmation first) |
| `/help` | Show all commands |

- Inline keyboards are available for Status, Processes, Disks, Screenshot, Power, Help, and Unlink; every callback checks that the Telegram account is still linked and that the button belongs to the currently linked PC (stale buttons after a relink reply "expired").
- Replies are localized: the bot answers in Arabic for Arabic Telegram clients and English otherwise.
- Pairing failures are rate-limited (5 failures per 10 minutes per Telegram user). A PC already linked to another Telegram account must be `/unlink`ed there before a different account can pair with it. One Telegram account maps to one PC at a time; sending a new valid code rebinds it.
- Online mode is intentionally limited to the bot commands above: **live screen streaming and touch/mouse control stay in Local mode** (same Wi-Fi).
- Free-tier design: Workers Free + Durable Objects Free (SQLite) — no paid add-ons. The agent reconnects with backoff 1s → 30s and pings every 20s; sockets hibernate when idle.

**Run your own copy (free):** see [`cloudflare/README.md`](cloudflare/README.md) for the one-time Cloudflare + BotFather steps, secrets, webhook registration, tests, and security notes. After deploying, set `DEFAULT_RELAY_URL` in `agent/src/online.rs` (or use `PC_REMOTE_RELAY_URL` / `--relay` / `"relay_url"` in `agent_config.json`) and `online_bot_username` in both Android string files.

---

## 📱 Using the App

The bottom bar has 5 tabs:

| Tab | What's inside |
|---|---|
| **Home** | Device card (name, OS, battery chip, uptime, user, battery), CPU card (name, usage, cores/threads/frequency, temperature pill when reported), GPU card (shown only when reported: name, usage, VRAM, temperature pill + hotspot), RAM card, and the 4 power buttons behind confirmation. |
| **Processes** | Search by name or PID, sort chips (Top CPU / Top RAM / Name), and a card per process with PID, user, usage, memory, and a Kill button. Protected processes show a lock badge and cannot be killed. |
| **Disks** | Card per drive with drive-letter tile, label, file system, optional Removable chip, percentage, color-coded bar, and Used / Free / Total. |
| **Remote** | Live PC screen with a status dot and frame-info line, quick text input, quick keys, shortcuts, and gesture support. |
| **Terminal** | PowerShell / CMD selector, Clear and Stop, status line, dark LTR mono console, and a command field + Send. |

- **Header:** tappable connection pill (Online / Connecting… / Offline), PC hostname in mono, and the Settings gear. Tap the pill to refresh immediately.
- **Temperatures (Home):** CPU and GPU cards show a temperature pill in °C when the agent reports a real sensor — emerald/cyan below 70 °C, amber from 70 °C, rose from 85 °C. GPU edge/hotspot readings come from AMD ADL (`atiadlxx.dll`); CPU readings come from Windows thermal zones or an AMD APU sensor. Missing sensors show no pill.
- **Settings sheet:** connected PC, address, app version, Language picker, **Change connection** (clears the session and returns to login), and Close.
- **Back button:** closes an open sheet/modal first; otherwise returns to Home from any tab and exits from Home.
- **Online card (login screen):** optional 8-digit code input (validated as exactly 8 digits), **Open the Telegram bot** button, inline error for invalid code or when Telegram/browser cannot be opened, and a note that the bot works on any network while live screen control needs Local mode.

### Remote gestures (Local)

| Gesture | Result |
|---|---|
| Single tap | Left click at that spot |
| Long press | Right click |
| One-finger drag | Move / drag (mouse down → move → up) |
| Two-finger drag up/down | Scroll |

Quick buttons below the screen: **Keyboard** (paste text including Arabic, restoring the previous clipboard afterwards), **Right click**, **Double click**, `Esc`, `Enter`, `Tab`, `Backspace`, `Del`, `F5`, arrow keys, and shortcuts `Alt+Tab`, `Win+D`, `Ctrl+C`, `Ctrl+V`, `Ctrl+Z`, `Ctrl+A`, `Ctrl+S`. Streaming runs only while the Remote tab is open and the app is in the foreground.

### Terminal details

- Commands persist per shell: variables, functions, and working directory survive between commands; PowerShell and CMD are independent sessions.
- **Stop** kills the running command and its whole process tree; the next command starts a fresh session. Leaving the tab does not kill a running command.
- Limits: 8000 characters per command, 120 seconds run time, 200 KB output. Interactive commands (`set /p`, `Read-Host`) wait for stdin until timeout — use non-interactive forms.
- In Online mode, terminal commands wait up to ~18 seconds for output; if a command is still running after that, use `/stop` to cancel it.

---

## 🌐 Language (English & Arabic)

- **Default follows the device:** the app opens in Arabic on Arabic phones and English otherwise; the agent window follows the Windows display language.
- **Quick switch:** the login screen chip (app), Settings → Language, and the agent window header switch the whole UI immediately (RTL in Arabic, LTR in English) and save the choice.
- **App strings:** all UI text lives in `res/values/strings.xml` (English) and `res/values-ar/strings.xml` (Arabic) with identical keys (218 each); a unit test enforces key/placeholder parity and that every `@string/` reference exists.
- **Bot language:** the relay replies in Arabic or English based on the Telegram client's language code.
- App language and agent language are independent.

---

## 🔒 Security

### Local mode

- The **PIN** is generated as 6 digits on first run and only its **SHA-256 hash** is stored. Change it from the agent window's **Change PIN** button, with `run_agent.bat --pin 123456`, or delete `agent_config.json` to regenerate.
- After login the agent issues a random token (32 bytes) and stores only its hash. **Any new login invalidates the previous token** (single active session).
- **Failed attempts:** 5 consecutive wrong PINs trigger a 30-second lockout for that device.
- **LAN traffic is not encrypted** (plain HTTP/WS): use it on trusted home Wi-Fi only and **never port-forward port 8765 to the internet**. For an encrypted alternative without port forwarding, use Online mode; or run Tailscale/HTTPS on both ends.
- **Terminal is powerful:** commands run with the agent's privileges. Don't share the PIN; run as a standard user unless you need admin actions. `--dry-run` disables all executions.
- `agent_config.json` stores LAN PIN/token **hashes**, the per-install **online relay secret** (needed to authenticate the PC to the relay), and settings. Protect the file if other people use the same Windows account.

### Online mode

- The **Telegram bot token** is stored only as a Cloudflare Worker secret; it is never in the APK, the agent exe, or this repo.
- Telegram webhook calls must include the correct `x-telegram-bot-api-secret-token`; other requests get `403`.
- Each PC agent authenticates to the relay with a random 128-bit `online_id` and 256-bit `online_secret`; the relay stores only the secret's SHA-256 hash. Traffic to the Worker uses HTTPS/WSS.
- Pairing codes are random 8-digit codes regenerated each agent start; failed pairings are rate-limited (5 per 10 minutes per user).
- The relay forwards only allow-listed actions and resolves responses strictly by request id for the requesting agent socket; kill, power, and unlink require inline confirmation in the bot.
- The relay's SQLite state keeps agent metadata, pairing codes, Telegram bindings, and failure counters — not command history or screenshots.
- **Online terminal commands still run with the agent's privileges** on the PC. Anyone who controls the linked Telegram account can run them; enable Telegram two-step verification and `/unlink` a PC you no longer use.

---

## ⚙️ CLI Options & Dry-Run Mode

Want to try things safely? Start the agent with `--dry-run` (or `run_agent.bat --gui --dry-run`): streaming, stats, process/disk lists, and terminal polling still work, but **no control command, kill, power action, or terminal command is executed** — dry-run mode is reported instead.

| Flag | Meaning | Default |
|---|---|---|
| `--host` | Listen address | `0.0.0.0` (all interfaces) |
| `--port` | Port | `8765` |
| `--pin` | Set a new PIN (4–12 digits) and save it | generated on first run |
| `--dry-run` | Dry-run mode | off |
| `--fps` | Stream frames per second (1–20) | `10` |
| `--max-width` | Max stream width (480–2560) | `1280` |
| `--quality` | JPEG quality (25–90) | `60` |
| `--relay` | Override the Online relay base URL for this run only | built-in `DEFAULT_RELAY_URL` |
| `--config` | Config file path | `agent_config.json` next to the exe |
| `--gui` | Open the GUI window, optionally with other flags | the window is the default with no arguments |
| `--cli` | Force console mode even with no arguments | — |
| `--help` / `--version` | Show help / version | — |

Examples: `run_agent.bat --fps 7 --quality 50 --max-width 960` (CLI), `run_agent.bat --gui --dry-run`, or `run_agent.bat --cli`. Launch-time flags (`--host`, `--port`, `--fps`, `--max-width`, `--quality`) are saved to `agent_config.json` on the first save; `--relay` is never saved (use the `PC_REMOTE_RELAY_URL` environment variable or `"relay_url"` in the config for a persistent override).

---

## 🛡️ Firewall & Connectivity

- **Local mode:** the agent needs **TCP 8765 inbound** on private networks only. If Windows didn't prompt, run PowerShell as administrator:
  ```
  netsh advfirewall firewall add rule name="PC Remote Agent" dir=in action=allow protocol=TCP localport=8765 profile=private
  ```
  Phone and PC must be on the same network (not an isolated guest network). Turn off VPNs on the phone while testing Local mode.
- **Online mode:** no inbound firewall rule and no port forwarding. The PC only needs outbound HTTPS/WSS access to the relay (`*.workers.dev`) and Telegram.
- Use a static DHCP reservation for the PC if its LAN IP changes often.

---

## 🛠️ Troubleshooting

| Problem | Fix |
|---|---|
| "Could not reach the PC" | Make sure the agent window is open, the address is correct, the phone is on the same Wi-Fi, and Windows Firewall allows TCP 8765 on Private networks. |
| "Wrong PIN" | Check the PIN in the agent window. If hidden, click **Change PIN** or run `run_agent.bat --pin 123456`. |
| "Too many wrong attempts" | Wait 30 seconds and try again. |
| SmartScreen warns on first run | **More info → Run anyway**, or build the exe yourself from `agent/`. |
| "Access denied" when killing a process | Windows refused; run the agent as administrator if you need to close that process. |
| Screen is black | The Windows lock screen is not streamed — unlock the PC first. |
| Port 8765 is in use | Run with `--port 9000` (CLI) or `--gui --port 9000`, then use `IP:9000` in the app. |
| Online card shows "Connecting…" | The PC cannot reach the relay: check internet/DNS/proxy/firewall for `*.workers.dev`; Local mode still works. |
| Telegram bot says the code is invalid or unknown | Use the current 8-digit code from the agent window; a restart generates a new code. |
| Bot says the PC is not connected | The agent must be running and its Online card must show a code or linked account. |
| Bot says the PC is linked to another account | Have that Telegram account send `/unlink` (confirm the button), then pair again with the current code. |
| Bot says "Too many wrong attempts" | Wait the displayed minutes; failed pairings are limited to 5 per 10 minutes. |
| App shows "Could not open Telegram" | Install Telegram or a browser, then tap **Open the Telegram bot** again. |
| Bot buttons say "old message" / nothing happens | Send `/start` again to refresh the keyboard. |
| Terminal command hangs | Interactive commands wait for stdin; use **Stop** (or `/stop` in Online mode). |
| Agent GUI vs console | No arguments → window. Any argument → CLI. Add `--gui` for window with flags, `--cli` for console with no flags. |

---

## 🏗️ Building from Source

### Agent (Rust)

Requirements: [Rust](https://rustup.rs) stable + Visual Studio Build Tools ("Desktop development with C++" with the Windows SDK). First build downloads crates.

```
cd agent
cargo build --release
cargo test
```

- Output: `agent\target\release\pc-remote-agent.exe` (~1.5 MB; `opt-level = "s"` + LTO + strip + `panic = "abort"`, Windows GUI subsystem with console attachment in CLI mode).
- **64 unit tests** cover config/security, login rate limiting, hardware stats/disks/processes, power actions, input validation, screen capture/JPEG quality, terminal (CMD/PowerShell persistence, UTF-8, timeouts, cancel, output caps), GUI layout/translations, and Online mode (pairing code/credentials, URL normalization/encoding, error mapping, status transitions).
- Main crates: `axum` + `tokio` (HTTP/WebSocket), `tokio-tungstenite` with `native-tls` (Windows SChannel for the Online tunnel), `windows` (Win32 GDI/input/process APIs), `image` (JPEG), `sha2` + `base64` + `rand`, `clap`.
- Sources: `online.rs` (relay tunnel + request handlers), `gui.rs` (Win32 GUI + Online card), `server.rs` (LAN REST/WS), `terminal.rs`, `system_ops.rs`, `temps.rs`, `screen.rs`, `input.rs`, `security.rs`, `config.rs`.

### Relay (Cloudflare, free)

```
cd cloudflare
npm install
npm test
```

- `npm test` runs 29 end-to-end relay checks (mock Telegram API + fake agent + real `wrangler dev`): pairing, Arabic replies, rate limiting, callbacks, kill/power/unlink confirmations, terminal and screenshot forwarding, chunking, reconnect, unlink, and offline timeout.
- Deployment, secrets, and webhook setup are documented in [`cloudflare/README.md`](cloudflare/README.md).

### App (Android)

Requirements: JDK 17+ and Android SDK Platform 36 + Build-Tools. The wrapper handles Gradle.

```
cd android
gradlew.bat assembleRelease
gradlew.bat testDebugUnitTest
```

- Output: `android\app\build\outputs\apk\release\app-release.apk` (~460 KB) → copy to `dist\PC-Remote.apk`.
- Release is minified with R8, unused resources stripped, and signed with the debug key so it installs over older versions. For wider distribution, use your own keystore in `android/app/build.gradle.kts`.
- Lightweight by design: **Kotlin + XML Views**, no AndroidX/Compose/Material/ConstraintLayout; the only runtime dependency is **OkHttp 4.12.0** (JSON via platform `org.json`). Permission: `INTERNET` only.
- **9 JVM unit tests** (2 optional live-agent integration tests are skipped unless `PC_REMOTE_TEST_URL` / `PC_REMOTE_TEST_PIN` are set): number/uptime/temperature formatting, address/WebSocket URL building, response parsing, language resolution, string parity, and layout `@string/` references.
- **Bilingual:** 218 English + 218 Arabic strings; default follows the phone language; `Lang.wrap` applies the saved choice (`language_mode`: `system` / `ar` / `en`) before views are built.
- Fonts: subset Cairo (4 weights) and JetBrains Mono (2 weights) under the SIL Open Font License (`android/licenses/`), bundled in the APK.
- **Online card:** `online_bot_username` in both `strings.xml` files points at the shared bot; the button opens `https://t.me/<username>` or `https://t.me/<username>?start=<8-digit-code>` via an `ACTION_VIEW` intent.

### Rebuilding the release artifacts

1. Build the release agent and Android APK with the production `DEFAULT_RELAY_URL` and `online_bot_username`.
2. Copy `android\app\build\outputs\apk\release\app-release.apk` to `dist\PC-Remote.apk`.
3. Zip `agent\target\release\pc-remote-agent.exe`, `run_agent.bat`, and this `README.md` into `dist\PC-Remote-Agent.zip`.

---

## ⚠️ Known Limitations

- Input, screen control, and power actions work on **Windows** only; only the primary monitor is streamed and the lock screen is not.
- Screen streaming is JPEG video without audio; on 4K displays FPS may drop — lower max width or FPS in the agent's Stream quality card.
- No Wake-on-LAN; the PC must be awake with the agent running.
- The agent is not a Windows service — it stops when closed. Put a shortcut to `run_agent.bat` in your Startup folder to launch it at login.
- Some sensors depend on hardware/drivers: GPU temperatures need AMD ADL (`atiadlxx.dll`); CPU temperatures need firmware thermal zones or an AMD APU sensor.
- **Online mode requires internet and Telegram** and covers the bot commands listed above (no live screen stream/touch control); screenshot, terminal, and file-less commands only. Free Cloudflare quotas (100k requests/day) are far above normal personal use, but a heavily used shared bot could hit them.
- **The APK is signed with the debug key** and the exe is not code-signed (no paid certificates).

---

## 🗂️ Project Structure

```
agent/src/
├─ main.rs         ← CLI/GUI startup, banner (LAN PIN + Online pairing code)
├─ gui.rs          ← Win32/GDI window: PIN, addresses, stream quality, Online card
├─ online.rs       ← outbound WSS tunnel to the relay + allow-listed request handlers
├─ config.rs       ← settings, LAN PIN/token hashes, online_id / online_secret / relay_url
├─ server.rs       ← LAN REST + WebSocket routes (axum)
├─ system_ops.rs   ← stats, disks, processes, power
├─ temps.rs        ← optional hardware temperatures (ADL + thermal zones)
├─ screen.rs       ← GDI screen capture, downscale, JPEG
├─ input.rs        ← mouse/keyboard/clipboard + command validation
├─ terminal.rs     ← persistent PowerShell/CMD sessions
└─ security.rs     ← login rate limiting

cloudflare/
├─ src/index.js        ← Worker entry: /health, /telegram, /agent/ws
├─ src/relay.js        ← Durable Object: pairing, bindings, WebSocket routing, Telegram API
├─ src/i18n.js         ← English/Arabic bot strings
├─ test/relay.integration.mjs ← 29 end-to-end relay tests
├─ wrangler.jsonc      ← Worker + SQLite Durable Object config
└─ .dev.vars.example   ← local dev secrets template

android/app/src/main/java/com/pcremote/app/
├─ MainActivity.kt     ← login (Local + Online), tabs, remote, terminal, overlays, intents
├─ ApiClient.kt        ← REST client via OkHttp
├─ RemoteSession.kt    ← WebSocket + JPEG frame decoding
├─ RemoteScreenView.kt ← screen view + gestures
├─ ProcessAdapter.kt   ← process cards
├─ Lang.kt             ← language selection + Context wrapping
└─ Models.kt / Format.kt

android/app/src/main/res/
├─ values/ + values-ar/ ← colors, styles, 218 mirrored strings per language
├─ drawable/            ← 33 line icons + card/button/progress backgrounds
├─ font/                ← Cairo + JetBrains Mono (OFL)
└─ layout/              ← activity_main, view_{dashboard,processes,disks,remote,terminal}, items, dialogs

docs/PC-Remote-App-Design.md ← single-file Android visual design snapshot (v1.2.1)
```

---

## 📄 License & Credits

PC Remote is an open project at [github.com/kremm3lm/pc-remote](https://github.com/kremm3lm/pc-remote). Bundled fonts: **Cairo** and **JetBrains Mono** under the SIL Open Font License.
