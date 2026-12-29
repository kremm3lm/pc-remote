<div align="center">

# 🖥️ PC Remote

**Control your Windows PC from your Android phone — on your local Wi-Fi or from anywhere with a Telegram bot. Lightweight, native, and bilingual.**

[![Version](https://img.shields.io/badge/version-1.8.7-22D3EE?style=flat-square)](https://github.com/kremm3lm/pc-remote/releases/tag/v1.8.7)
[![Agent](https://img.shields.io/badge/agent-Rust%20%E2%80%A2%20~2.0%20MB-10B981?style=flat-square&logo=rust&logoColor=white)](agent/)
[![Android](https://img.shields.io/badge/Android-8.0%2B%20%E2%80%A2%20~550%20KB-3DDC84?style=flat-square&logo=android&logoColor=white)](android/)
[![Relay](https://img.shields.io/badge/relay-Cloudflare%20free-F38020?style=flat-square&logo=cloudflare&logoColor=white)](cloudflare/)
[![Languages](https://img.shields.io/badge/UI-English%20%7C%20%D8%A7%D9%84%D8%B9%D8%B1%D8%A8%D9%8A%D8%A9-F59E0B?style=flat-square)](#language-english--arabic)
[![Platform](https://img.shields.io/badge/Windows-10%2F11%20(64--bit)-0078D6?style=flat-square&logo=windows&logoColor=white)](#requirements--files)

</div>

A fast, zero-bloat remote control suite pairing a **native Rust Windows agent** (`pc-remote-agent.exe`, ~2.0 MB — no Python, .NET, or runtime required) with a **lightweight Android app** (Kotlin + XML Views, ~550 KB APK including bundled **Cairo** and **JetBrains Mono** fonts). It works two ways:

- **Local (LAN):** full control on your home Wi-Fi — live screen stream, mouse/touch and keyboard input, hardware/temperature monitor, processes, disks, power, and a persistent PowerShell/CMD terminal.
- **Online (Telegram bot):** control from any network through one shared Telegram bot. The PC agent dials out to a 100% free Cloudflare Worker relay — no port forwarding, no VPN, no credit card, and no bot token in the app.

---

## ✨ Key Features

- **10 Built-in Themes (new in 1.8.0, fully custom-painted in 1.8.1, Android drawable rendering fixed in 1.8.2, launch crash fixed in 1.8.3, bottom-nav highlight fixed in 1.8.4):** **Obsidian** (default dark-navy UI, `#05070B` / `#131A26`, cyan/emerald accents) plus nine selectable themes — **Matrix HUD**, **Aurora Glass**, **Retro DOS**, **Pixel Grid**, **Tactical HUD**, **Windows 95**, **Cockpit**, **Synthwave**, and **Cyberpunk** — switched live from **Settings → Theme** in the Android app or the **Window theme** card in the Windows agent. Every theme is its own design, not just a palette swap: on Android each theme has a dedicated dashboard layout and custom-painted cards, buttons, chips, inputs, pills, logo, dialogs and progress bars/rings/equalizers; on Windows each theme has its own GDI-painted card, row, field, button, pill, status-dot, swatch and PIN-dialog chrome (chamfers, bevels, glows, scanlines, hazard stripes, pixel corners, metal capsules) plus its own typography and native title bar.
- **New App & Agent Icon (new in 1.8.0):** a matching adaptive launcher icon for Android and embedded Windows executable/setup icon generated from the same Obsidian palette (`scripts/build-icon.py`).
- **Bilingual (English & Arabic):** Both the app and the Windows agent auto-detect your device language and let you switch live with instant RTL/LTR mirroring. All **403** UI strings are mirrored key-for-key in both languages.
- **Native Agent GUI:** Lightweight Win32/GDI desktop window (no Electron or WebView) showing a **Window theme** card with ten live palette swatches, the LAN pairing PIN, LAN addresses, live connection status, stream quality controls with labeled **Resolution** presets (144p to 4320p, with pixel dimensions), a **Network mode & privacy** card with a one-click **Block internet (Local only) / Allow internet** toggle, a **Start with Windows** card with a one-click on/off toggle, the **Online** card (pairing code or linked Telegram account), and a **Software update** card with a one-click **Update** button. The window is freely resizable and maximizable; the content column stays centered and scrolls vertically when the window is short.
- **Local-only Mode (new in 1.7.0):** one switch stops every outbound internet connection the agent could make — the Telegram relay tunnel and update checks/downloads — while LAN control on the same Wi‑Fi keeps working. The header pill always shows the current state: green **Local only**, amber **Online** when the Telegram relay is connected, or amber **Internet allowed** when internet is on but the relay is offline; the Online card shows "Blocked — Local only" and the update button is disabled while blocked. Also available from the CLI with `--local-only on|off|status`. Off by default so existing installs keep working as before.
- **Single-EXE Windows Setup (new in 1.7.0):** download **`PC-Remote-Setup.exe`** and run it like any normal Windows program — no ZIP, no extraction, no administrator rights. The bilingual wizard (English / العربية) lets you choose the install folder, decide whether the agent **starts with Windows** (on by default), and optionally create a Desktop shortcut. It adds a Start Menu shortcut, registers **PC Remote Agent** in Windows Settings → Apps, keeps your existing `agent_config.json` (PIN and Online pairing) when upgrading, and includes a clean uninstaller. The agent's **Start with Windows** switch and `--autostart` still work after installation.
- **One-Scan Local Connect via QR (new in 1.8.5, camera preview orientation fixed in 1.8.6, PIN kept across restarts in 1.8.7):** press **QR** next to any Wi-Fi address in the agent window to show a scannable QR code with the address and current PIN; in the Android app tap **Scan QR code from PC** on the login card, allow the camera once, and the address + PIN are filled and it connects automatically. Since 1.8.7 the agent keeps a Windows DPAPI-encrypted copy of the PIN for the current Windows user, so the PIN (and the QR code) stays available after restarting the agent; configs copied from another PC/user still hide the PIN until you press **Change PIN** once.
- **Live Screen & Input (Local):** JPEG screen streaming (~10 FPS default) over WebSocket with full touch-mouse gestures and keyboard shortcuts (including Arabic text input).
- **Remote Landscape Fullscreen, Multi-Monitor & Volume Keys (new in 1.6.0):** rotate the phone in the Remote tab or tap the fullscreen button to hide the status/navigation bars and use the whole landscape width; the phone screen stays on while Remote is open. When the PC has more than one display, a chip above the stream lets you pick which monitor to stream — touch coordinates follow the selected monitor. Quick keys now include **Vol −**, **Mute**, and **Vol +**.
- **Hardware & Temperature Monitor:** Real-time CPU, GPU, VRAM, RAM, uptime, battery, and hardware temperatures (AMD ADL GPU edge/hotspot + CPU thermal zones when exposed; missing sensors stay hidden, never faked).
- **Process & Disk Management:** Search, sort, and kill unprotected processes; inspect disk usage across all drives.
- **Power Controls:** Shut down, restart, lock screen, or cancel a scheduled shutdown — all behind confirmation dialogs.
- **Persistent Terminal:** Built-in **PowerShell** and **CMD** sessions with live streaming output, persistent working directory/variables, UTF-8 Arabic support, and a kill-tree **Stop** button.
- **Tools tab — Wi‑Fi File Transfer & Clipboard Sync:** browse the PC's Home folder and drives over the same Wi‑Fi, upload from the phone and download to it with live progress bars and Cancel, with confirmation before overwriting or deleting (folders are deleted with their contents). 1.6.0 adds **rename**, **New folder**, in-folder **search**, **sort by Name / Size / Date**, and tap-to-preview for images (JPG/PNG/WebP/GIF/BMP up to 20 MB) without downloading them first. Clipboard Sync shows the phone and PC clipboards side by side, sends phone text to the PC, copies PC text to the phone, sends Ctrl+V on the PC, and adds a one-tap **Quick Paste** from the phone clipboard into the active PC window (plus a Paste button in the keyboard dialog). Everything goes straight over the LAN — no extra services, accounts, or cloud storage.
- **Online via Telegram (since 1.2.0, richer in 1.3.0):** Pair a PC with the 8-digit code from the agent window, then use bot commands for status, processes, disks, kills, power actions, terminal commands, and screenshots from anywhere. 1.3.0 adds native rich tables, paged process lists, HTML terminal code blocks with repeat/reply-to-run, and multi-monitor screenshots. Destructive actions ask for confirmation first.
- **In-App Self-Update (new in 1.3.0):** Both the Windows agent (bottom **Software update** card) and the Android app (**Settings → App update**) check the relay Worker for a newer release, download it, verify its SHA-256, and install it in place — no GitHub download from scratch. `agent_config.json`, the PIN, and Online pairing survive agent updates.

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
- [In-App Updates](#in-app-updates)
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
│  ├─ PC-Remote.apk            ← the app (version 1.8.7, versionCode 19 - ready to install)
│  └─ PC-Remote-Setup.exe      ← the Windows installer (single EXE — no ZIP or extraction)
├─ agent/                      ← Rust agent (LAN server + GUI + Online relay client)
│  ├─ Cargo.toml
│  ├─ installer/PC-Remote.iss  ← Inno Setup script for PC-Remote-Setup.exe
│  ├─ install.bat              ← legacy source-tree wrapper (runs pc-remote-agent.exe --install)
│  ├─ src/
│  └─ target\release\pc-remote-agent.exe   ← build output
├─ scripts/build-setup.mjs     ← builds dist/PC-Remote-Setup.exe with Inno Setup 6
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
2. **Install the agent on the PC:** double-click **`dist\PC-Remote-Setup.exe`** (or `PC-Remote-Setup.exe` from the GitHub release) and follow the wizard:
   - Choose the language (English / العربية), the **install folder** (default `%LOCALAPPDATA%\Programs\PC Remote Agent`), whether to **start with Windows** (checked by default — uncheck it if you want to open the agent manually), and optionally a Desktop shortcut. It installs for the current Windows user — **no administrator rights** needed, no service, no runtime.
   - Setup copies the agent and keeps an existing `agent_config.json` when upgrading, so the PIN and Online pairing survive. **PC Remote** is added to the Start Menu, **PC Remote Agent** appears in **Windows Settings → Apps**, and the uninstaller is included.
   - If Windows Defender / SmartScreen warns (the exe is not code-signed): click **More info**, then **Run anyway**.
   - If Windows Firewall asks when the agent opens, allow **Private networks** (see [Firewall & Connectivity](#firewall--connectivity)).
   - If the agent is already running when you start setup (for example when upgrading), close its window and click **OK** in the setup prompt; older copies without the new mutex are closed automatically.
   - The Finish page can open the installed agent right away (checked by default). You can delete the downloaded `PC-Remote-Setup.exe` afterward.
   - **Portable / source run:** building from source produces `agent\target\release\pc-remote-agent.exe`, which runs directly without installing.
3. **The agent window** has 8 cards:
   - **Pairing code (PIN):** the big number you type in the app. **Copy** copies it; **Change PIN** opens a small dialog with a fresh random PIN (keep it or type your own, 4–12 digits) and saves it as a hash plus a Windows DPAPI-encrypted copy (bound to the current Windows user) in `agent_config.json`, so the same PIN is shown again after a restart. Only if that encrypted copy is missing or cannot be decrypted (for example a config copied from another user or PC) does the window show "PIN hidden" — click **Change PIN** once to set and store a new one.
   - **Phone address:** the PC's LAN addresses (e.g. `http://192.168.1.2:8765`), each with a **Copy** button and a **QR** button. Use the one on the same network as the phone. Pressing **QR** opens a dialog with a scannable code that contains the address and the PIN currently shown (it stays black-on-white so any phone camera scans it, whatever theme the window uses).
   - **Stream quality:** **Quality** (25–90, steps of 5), **Resolution** (standard 144p–4320p presets), and **FPS** (1–20). The resolution stepper shows both the quality name and pixel dimensions: `144p` (256×144), `240p` (426×240), `360p` (640×360), `480p (SD)` (854×480), `720p (HD)` (1280×720), `1080p (Full HD/FHD)` (1920×1080), `1440p (2K/QHD)` (2560×1440), `2160p (4K/UHD)` (3840×2160), and `4320p (8K/UHD)` (7680×4320). The stream keeps the monitor's aspect ratio and never upscales above the native screen size; older custom `--max-width` values are shown as pixels until you step to a preset. Changes apply to the live stream immediately and are saved automatically.
   - **Start with Windows:** shows whether the agent opens automatically when you sign in to Windows and has a one-click **Turn on / Turn off** button. It changes the per-user startup entry for the executable that is running, applies immediately, and is independent of Local and Online mode. If the registered executable was moved or deleted, it is pointed back at the running copy on the next launch.
   - **Phone connection status:** "Phone connected — streaming" while the phone streams, otherwise "No phone connected". Dry-run mode shows an amber warning.
   - **Network mode & privacy:** shows whether the agent is **Local only — internet blocked** or **Internet allowed**, with a one-line hint about what is happening (nothing leaves your network, Telegram relay connected/linked, relay connected and waiting for the bot code, or relay unreachable). The button toggles between **Block internet (Local only)** and **Allow internet**, applies immediately, and is saved in `agent_config.json`. While blocked, the Telegram tunnel is closed right away and update checks/downloads are refused; LAN access is unaffected.
   - **Online (Telegram bot):** shows either the 8-digit pairing code to send to the bot, or the linked Telegram account; amber "Connecting…" when the relay is unreachable, or "Blocked — Local only" while Local-only mode is on. This card is independent of Local mode.
   - **Software update:** shows the result of the last check and a **Update / تحديث** button. It checks the relay's update endpoint, downloads a newer agent build, verifies its SHA-256, replaces the running exe, restarts the agent, and leaves `agent_config.json` untouched. The button is disabled while checking/downloading/installing, and while Local-only mode blocks the internet.
   - The header status pill shows the mode at a glance: green **Local only** (internet blocked), amber **Online** (Telegram relay connected, so data can leave to Telegram), or amber **Internet allowed** (internet allowed but the relay is not connected yet). The window is DPI-aware, defaults to the Windows display language, and has a language switch (`العربية` / `English`) in the header that saves the choice.
4. **Connect from the phone:**
   - Open the app, and in **Local network (same Wi-Fi)** enter the agent address (e.g. `192.168.1.2:8765`, or just `192.168.1.2` to use port `8765`) and the **pairing code (PIN)**.
   - Or tap **Scan QR code from PC**, point the camera at the QR dialog in the agent window, and allow the camera permission the first time. The address and PIN are filled and **Connect** runs automatically. If the agent is showing "PIN hidden" (old config or copied to another PC/user), only the address is in the code — enter the PIN manually or press **Change PIN** in the agent and scan the new code.
   - Optionally keep **Remember this PC** checked to save the address and session; uncheck it if you want to re-enter the PIN next launch.
   - Tap **Connect**.
5. **Keep the agent running** while using the phone (minimizing is fine). Closing the window asks for confirmation and stops the agent until you open it again (or next sign-in when **Start with Windows** is on); in CLI mode press `Ctrl+C`.

> **Uninstall:** close the agent window, then open **Windows Settings → Apps → Installed apps → PC Remote Agent → Uninstall** (or run `"%LOCALAPPDATA%\Programs\PC Remote Agent\unins000.exe"`, or `pc-remote-agent.exe --uninstall` from the installed folder, which opens the same uninstaller). This removes Start with Windows, the Start Menu/Desktop shortcuts, the Apps entry, and the installed folder. Setup's uninstaller asks the agent to close first if it is still running.
>
> **Prefer the console?** Run `run_agent.bat --port 8765` (any argument switches to CLI mode) or `--cli`. `--gui` opens the window together with flags like `--pin` or `--dry-run`.
>
> The config file `agent_config.json` is created automatically next to the exe on first run. Configs from the older Python agent are compatible. When installed, it lives in the folder you chose in setup (by default `%LOCALAPPDATA%\Programs\PC Remote Agent`).

### Online (Telegram bot)

1. Start the agent on the PC and make sure it has internet and **Local-only mode is off** (header pill **Online** or **Internet allowed**; if it says **Local only**, click **Allow internet** in the Network mode & privacy card). The **Online** card in the agent window then shows an 8-digit pairing code (or already linked account).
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
| `/status` | Device summary (OS, user, last update, uptime, CPU, GPU, RAM, page file, battery, top CPU/RAM process, network info) with warning lines for high CPU (> 85%), RAM (> 90%), temperatures and almost-full disks (< 10% free) |
| `/processes [cpu\|ram\|name]` | Process table sorted by CPU, RAM, or name, 10 per page with Previous/Next buttons |
| `/disks` | Disk usage for all drives, as a table |
| `/shot` | Take a screenshot and send it as a photo (asks which monitor when several screens exist) |
| `/term <command>` | Run a command in the persistent PowerShell session; output is sent as an HTML code block with a Repeat command button |
| `/cmd <command>` | Run a command in the persistent CMD session; output is sent as an HTML code block with a Repeat command button |
| `/stop` | Cancel the running terminal command |
| `/kill <PID>` | Close a process (asks for confirmation first) |
| `/power` | Inline buttons for shut down / restart / lock / cancel scheduled shutdown (confirmation first) |
| `/unlink` | Detach this PC from your Telegram account (confirmation first) |
| `/help` | Show all commands |

- Inline keyboards are available for Status, Processes, Disks, Screenshot, Power, Help, and Unlink; every callback checks that the Telegram account is still linked and that the button belongs to the currently linked PC (stale buttons after a relink reply "expired").
- `/status`, `/processes`, and `/disks` are sent as Telegram **rich messages** with native bordered, striped tables (RTL-aware for Arabic). If the Telegram API or a relay environment cannot send rich messages, the relay automatically falls back to the plain-text summary.
- `/status` includes a **Last updated** line (UTC), the top CPU and RAM consuming processes inside the resources table, and a network table (local IPv4, Wi-Fi SSID, and current adapter download/upload link speed). Any CPU > 85%, RAM > 90%, CPU/GPU temperature > 85°C (hotspot > 95°C), or disk with < 10% free space adds a clear warning line above the tables. Network values come from Windows IP Helper / WLAN APIs; speeds are the negotiated link (PHY) rates of the active adapter, not an internet speed test.
- `/processes` pages through **all** running processes 10 at a time using Previous/Next buttons; page and range info appears in the message.
- `/term` and `/cmd` send the header and output inside HTML `<pre>` code blocks (escaped safely and split across messages if long) with a **Repeat command** button. Replying to any output message with plain text (not starting with `/`) runs that text as a new command in the same shell (PowerShell for `/term`, CMD for `/cmd`); the relay only honours replies from the same user to that user's own recorded terminal outputs.
- Replies are localized: the bot answers in Arabic for Arabic Telegram clients and English otherwise.
- Pairing failures are rate-limited (5 failures per 10 minutes per Telegram user). A PC already linked to another Telegram account must be `/unlink`ed there before a different account can pair with it. One Telegram account maps to one PC at a time; sending a new valid code rebinds it.
- Online mode is intentionally limited to the bot commands above: **live screen streaming and touch/mouse control stay in Local mode** (same Wi-Fi).
- Free-tier design: Workers Free + Durable Objects Free (SQLite) — no paid add-ons. The agent reconnects with backoff 1s → 30s and pings every 20s; sockets hibernate when idle.

**Run your own copy (free):** see [`cloudflare/README.md`](cloudflare/README.md) for the one-time Cloudflare + BotFather steps, secrets, KV update hosting, webhook registration, tests, and security notes. After deploying, set `DEFAULT_RELAY_URL` in `agent/src/online.rs` (or use `PC_REMOTE_RELAY_URL` / `--relay` / `"relay_url"` in `agent_config.json`), `DEFAULT_UPDATE_BASE` in `android/app/src/main/java/com/pcremote/app/AppUpdater.kt`, and `online_bot_username` in both Android string files.

---

## 🔄 In-App Updates

Both the Windows agent and the Android app update themselves from the relay Worker instead of asking you to download a fresh copy from GitHub. The same free Cloudflare Worker that powers Online mode serves public update objects from its `UPDATES` KV namespace:

| URL | Contents |
|---|---|
| `/updates/agent/latest.json` | Agent manifest: `version`, `url`, `sha256`, `size`, `notes` |
| `/updates/agent/pc-remote-agent.exe` | Latest agent executable (used by self-update) |
| `/updates/agent/PC-Remote-Setup.exe` | Latest Windows setup exe (same file as the GitHub release asset) |
| `/updates/android/latest.json` | App manifest: `version`, `version_code`, `url`, `sha256`, `size`, `notes` |
| `/updates/android/PC-Remote.apk` | Latest signed Android APK |

`GET` and `HEAD` are supported; manifests are sent with `Cache-Control: no-cache`. Publishing is done by the maintainer with `cloudflare/scripts/publish-release.mjs` (see [Rebuilding the release artifacts](#rebuilding-the-release-artifacts) and [`cloudflare/README.md`](cloudflare/README.md)).

**Windows agent**
- Click **Update / تحديث** in the bottom **Software update** card. The agent fetches `agent/latest.json`, compares the version with its own, downloads the new exe next to itself, verifies the size and SHA-256 from the manifest, swaps the executable (the running one is renamed to `pc-remote-agent.exe.old`), stops the local server, and starts the new build. The next start deletes the leftover `.old` file.
- `agent_config.json` is not modified: the PIN hash, LAN session settings, `online_id`, `online_secret`, and `relay_url` stay in place.
- Updates must download over **HTTPS** (plain HTTP is accepted only for loopback addresses used in tests). The download is capped at 64 MiB and a checksum, size, or HTTP failure leaves the current executable untouched.
- From the console: `run_agent.bat --check-update` only checks and prints the result; `run_agent.bat --update` installs the newer build in place and starts it. Both respect `--relay <url>` (its `/updates` path) and the `PC_REMOTE_UPDATE_URL` environment variable. Normally the update base follows `DEFAULT_RELAY_URL` or your configured relay, so self-hosted relays serve their own updates.
- An installed agent updates **inside its installed folder**, so the Start Menu/Desktop shortcuts, the Apps entry, and Start with Windows keep working without reinstalling. To move an installed agent to a new version manually, run the newer `PC-Remote-Setup.exe` — it remembers your chosen folder, replaces the installed exe, and keeps the installed `agent_config.json`.

**Android app**
- Open **Settings → App update** and tap the row. The app reads `android/latest.json`, compares `version_code` with the installed package, and downloads the APK into its private cache while hashing it. When the SHA-256 and size match, the row shows **Ready to install**; tap it again to open the Android system installer.
- The first time, Android asks you to allow **Install unknown apps** for PC Remote. The app opens that settings page for you and continues when you return. The APK is still signed with the same key, so it installs over the older version and keeps your saved connection.
- The downloaded APK is exposed to the installer through a non-exported, read-only `ContentProvider` (`UpdateFileProvider`) that only serves `PC-Remote-<versionCode>.apk` from the app's update cache — required because Android 7+ blocks `file://` URIs between apps.
- Plain HTTP update URLs are rejected (loopback only excepted), the download is capped at 32 MiB, and a missing/empty `sha256` in a manifest is invalid. If you are already on the latest `version_code`, the row shows that instead.

No update data is fetched from GitHub by the agent or the app. Updates need internet access to the relay Worker.

---

## 📱 Using the App

The bottom bar has 6 tabs:

| Tab | What's inside |
|---|---|
| **Home** | Device card (name, OS, battery chip, uptime, user, battery), CPU card (name, usage, cores/threads/frequency, temperature pill when reported), GPU card (shown only when reported: name, usage, VRAM, temperature pill + hotspot), RAM card, and the 4 power buttons behind confirmation. |
| **Processes** | Search by name or PID, sort chips (Top CPU / Top RAM / Name), and a card per process with PID, user, usage, memory, and a Kill button. Protected processes show a lock badge and cannot be killed. |
| **Disks** | Card per drive with drive-letter tile, label, file system, optional Removable chip, percentage, color-coded bar, and Used / Free / Total. |
| **Tools** | Two sections switched by chips: **Files** (Wi‑Fi file browser and transfers) and **Clipboard** (two-way clipboard sync with the PC). |
| **Remote** | Live PC screen with a status dot and frame-info line, fullscreen (landscape) toggle, monitor picker when several displays exist, quick text input with a one-tap **Quick Paste** button, quick keys (including volume), shortcuts, and gesture support. |
| **Terminal** | PowerShell / CMD selector, Clear and Stop, status line, dark LTR mono console, and a command field + Send. |

- **Header:** tappable connection pill (Online / Connecting… / Offline), PC hostname in mono, and the Settings gear. Tap the pill to refresh immediately.
- **Temperatures (Home):** CPU and GPU cards show a temperature pill in °C when the agent reports a real sensor — emerald/cyan below 70 °C, amber from 70 °C, rose from 85 °C. GPU edge/hotspot readings come from AMD ADL (`atiadlxx.dll`); CPU readings come from Windows thermal zones or an AMD APU sensor. Missing sensors show no pill.
- **Settings sheet:** connected PC, address, app version, **App update** row (check/download/install), Language picker, **Change connection** (clears the session and returns to login), and Close.
- **Back button:** closes an open sheet/modal first; otherwise returns to Home from any tab and exits from Home.
- **Online card (login screen):** optional 8-digit code input (validated as exactly 8 digits), **Open the Telegram bot** button, inline error for invalid code or when Telegram/browser cannot be opened, and a note that the bot works on any network while live screen control needs Local mode.

### Remote gestures (Local)

| Gesture | Result |
|---|---|
| Single tap | Left click at that spot |
| Long press | Right click |
| One-finger drag | Move / drag (mouse down → move → up) |
| Two-finger drag up/down | Scroll |

- **Fullscreen (landscape):** rotate the phone to landscape while on the Remote tab, or tap the fullscreen button in the screen card header. The app hides the status/navigation bars and all other cards so the stream uses the full landscape width; the exit button (or Back) returns to the normal portrait layout. The screen stays awake while the Remote tab is in the foreground, and fullscreen turns off automatically when you leave the tab or the app goes to the background.
- **Monitor picker:** with agent 1.6.0+ and two or more monitors on the PC, a chip above the stream shows the current display (e.g. **Display 1**). Tap it to choose another monitor; the stream reconnects to that display and touch/mouse coordinates are mapped relative to it. If the selected monitor disappears, the app falls back to the primary display. With a single monitor (or older agents) the chip stays hidden.

Quick buttons below the screen: **Keyboard** (type text including Arabic, restoring the previous clipboard afterwards; its **Paste from phone clipboard** button fills the field in one tap), **Quick Paste** (next to the text field: sends the phone clipboard straight into the active window on the PC — copies it to the PC, presses Ctrl+V, and restores the previous PC clipboard; first 2000 characters), **Right click**, **Double click**, `Esc`, `Enter`, `Tab`, `Backspace`, `Del`, `F5`, arrow keys, **Vol −**, **Mute**, **Vol +**, and shortcuts `Alt+Tab`, `Win+D`, `Ctrl+C`, `Ctrl+V`, `Ctrl+Z`, `Ctrl+A`, `Ctrl+S`. Streaming runs only while the Remote tab is open and the app is in the foreground.

### Tools: Files (Wi‑Fi transfer)

- **Browsing:** **This PC** lists the Windows Home folder plus every drive with its file system and free/total space. Tap a folder or drive to open it; **Up one folder** goes to the parent (or back to This PC at a drive root) and the Android back button walks up one folder before leaving the tab. Refresh reloads the listing; folders show up first, then files with size and modified date. Very large folders show the first 5000 items with a notice.
- **Search & sort (new in 1.6.0):** inside a folder, type in the **Search in this folder** box to filter the loaded list by name as you type (case-insensitive), and tap **Name**, **Size**, or **Date** chips to sort files (folders always stay first, sorted by name). The summary line shows how many items match while a search is active.
- **Rename & New folder (new in 1.6.0):** tap the pencil icon on any row to rename a file or folder in place, or tap **New folder** to create a folder in the open directory. Names are validated on the PC (no path separators or reserved characters), existing names are never overwritten (a conflict message appears), and drive roots cannot be renamed. The agent must be 1.6.0 or newer; older agents show a clear "request failed" message for these two buttons.
- **Image preview (new in 1.6.0):** tap an image file (`.jpg`, `.jpeg`, `.png`, `.webp`, `.gif`, `.bmp`) to download it into the app's temporary cache (up to 20 MB) and view it in a full-screen preview dialog without saving it first. Larger images show a notice suggesting Download instead; non-image files keep their previous tap behaviour.
- **Upload:** open the destination folder on the PC, tap **Upload**, and pick a file with Android's document picker. The file streams directly into that folder, so files of any size work (up to 64 GB) without being loaded into memory. If a file with the same name already exists, the app asks **Replace?** before overwriting; if a folder has that name, the upload is refused.
- **Download:** tap the download icon on a file row and choose where to save it with Android's **Save as** sheet. The file streams from the PC to the phone.
- **Progress and cancel:** one transfer runs at a time; a card at the top of the list shows the file name, percent and bytes (or transferred bytes when the size is unknown) and a **Cancel** button. The PC only moves an upload into place after the whole file arrives, so a cancelled or failed upload leaves no partial file behind. (A cancelled download may leave a partial file on the phone.)
- **Delete & other file actions:** the trash icon asks for confirmation first, then deletes the file — or the folder **and everything inside it**. Drive roots can never be deleted. Rename, New folder, and Delete all share the same PC-side safety rules (no path traversal, no touching drive roots, no silent overwrites) and require the logged-in session token.
- **Requirements:** Local mode on the same Wi‑Fi as the PC (not available over Telegram Online mode). Transfers use the agent's existing port; no extra services or cloud storage.

### Tools: Clipboard sync

- **PC clipboard card:** shows a preview of the PC clipboard, its character count, and whether it was cut off (texts over 1 MB are shown/copied only up to the first 1 MB). **Copy to phone** puts it on the phone clipboard. **Paste on PC** sends Ctrl+V to the active window on the PC, pasting whatever is on the PC clipboard. The card refreshes silently every 3 seconds while the Clipboard section is open, and instantly with **Refresh**.
- **Phone clipboard card:** shows the phone clipboard text, character count, and UTF-8 size. **Send phone clipboard to PC** replaces the PC clipboard with it (up to 1 MB; larger text is disabled with a notice). Android only lets apps read the clipboard while the app is in the foreground, so the card updates when you open or return to the app and whenever you tap a refresh or paste button.
- **Quick Paste (Remote tab):** the paste icon next to the text field copies the phone clipboard, pastes it into the active window on the PC, and restores the PC's previous clipboard. Text longer than 2000 characters is cut to the first 2000 with a notice.
- **Keyboard dialog:** **Paste from phone clipboard** fills the text field with the phone clipboard (up to 2000 characters) so you can review it before sending.
- In `--dry-run` mode these actions only report what would have happened.

### Terminal details

- Commands persist per shell: variables, functions, and working directory survive between commands; PowerShell and CMD are independent sessions.
- **Stop** kills the running command and its whole process tree; the next command starts a fresh session. Leaving the tab does not kill a running command.
- Limits: 8000 characters per command, 120 seconds run time, 200 KB output. Interactive commands (`set /p`, `Read-Host`) wait for stdin until timeout — use non-interactive forms.
- In Online mode, terminal commands wait up to ~18 seconds for output; if a command is still running after that, use `/stop` to cancel it.

---

## 🌐 Language (English & Arabic)

- **Default follows the device:** the app opens in Arabic on Arabic phones and English otherwise; the agent window follows the Windows display language.
- **Quick switch:** the login screen chip (app), Settings → Language, and the agent window header switch the whole UI immediately (RTL in Arabic, LTR in English) and save the choice.
- **App strings:** all UI text lives in `res/values/strings.xml` (English) and `res/values-ar/strings.xml` (Arabic) with identical keys (403 each); a unit test enforces key/placeholder parity and that every `@string/` reference exists.
- **Bot language:** the relay replies in Arabic or English based on the Telegram client's language code.
- App language and agent language are independent.

---

## 🎨 Themes (Android app + Windows agent)

Pick a theme from **Settings → Theme** on Android. The change applies immediately (the activity recreates) and is stored in SharedPreferences as `theme_id`. The theme picker shows a four-dot color preview and a checkmark on the active theme. Each theme swaps in its own generated dashboard layout (`view_dashboard_<theme>.xml`) and custom-paints every drawable it uses, so cards, buttons, chips, inputs, pills, the logo and the progress bars/rings/equalizers all follow that theme's design language instead of a recolored default. The bottom navigation and status pill are also skinned per theme (bracketed/uppercase labels on the HUD themes, theme-specific active/inactive colors).

On Windows, click one of the ten palette swatches in the **Window theme** card at the top of the agent window. The change applies immediately to the main window and the PIN dialog - colors, corner radii, border widths, backdrop texture, per-theme GDI chrome (chamfers, bevels, glows, scanlines, hazard stripes, metal capsules), per-theme fonts and the light/dark title bar - and is stored as `theme` in `agent_config.json` (absent means Obsidian; unknown ids fall back to Obsidian).

| # | Theme | Look |
|---|-------|------|
| — | **Obsidian** (default) | The original dark-navy UI with cyan/emerald accents and a soft corner-glow backdrop. |
| 1 | **Matrix HUD** | Dark tactical grid, mint-green status accents, segmented green/cyan/amber bars, square corners. |
| 2 | **Aurora Glass** | Dark teal page with cyan/indigo aurora glows, frosted translucent cards and large rounded corners. |
| 3 | **Retro DOS** | Pure black with faint CRT scanlines, thick white 2dp frames, amber/cyan/red flat controls and square corners. |
| 4 | **Pixel Grid** | Charcoal dot-matrix page, pixel-like typography accents, cyan/amber segment bars and flat red primary buttons. |
| 5 | **Tactical HUD** | Deep teal grid with glowing cyan frames (1.5dp), amber highlights and compact 2dp-rounded panels and badges. |
| 6 | **Windows 95** (light) | Classic grey desktop, square 2dp borders, navy-to-teal gradient primary buttons and dark system-bar icons. |
| 7 | **Cockpit** | Carbon-fibre weave page, steel-grey 2dp borders, instrument-cluster cyan/amber/red accents and round gauge chips. |
| 8 | **Synthwave** | Deep violet perspective grid with neon pink/cyan borders, gradients and pink active accents. |
| 9 | **Cyberpunk** | Dark blue-black circuit-trace page with hazard-yellow controls, cyan/red numbers and fine 1.5dp frames. |

- **How it works:** `res/values/attrs.xml` declares 68 theme attributes (palette colors, corner radii, border widths, ripple/bar colors, `theme_bg` backdrop, `is_light_theme`, `theme_id`). `res/values/styles.xml` holds the system-level `Base.Theme.PCRemote`; `res/values/themes.xml` defines `Theme.PCRemote` (Obsidian) and nine child styles. Every layout, shape drawable, progress bar, color selector and vector icon references `?attr/...` instead of fixed `@color/...`, and Kotlin resolves theme colors through `Themes.color(context, R.attr.xxx)`. The `bg_*` and `progress_*` drawables are `ThemeFrameDrawable` / `ThemeBarDrawable` XML roots that resolve the active palette at draw time and dispatch to per-theme painters in `FramesA.kt` / `FramesB.kt` (shared primitives in `ThemeDraw.kt`); `ThemedBar` adds themed bar/ring/equalizer modes and `ThemeArtView` draws per-theme dashboard art. Ten generated `view_dashboard_<theme>.xml` layouts (built by `scripts/theme_dashboards.py`) give each theme its own dashboard structure, inflated before `bindViews()`.
- **Windows agent:** `agent/src/themes.rs` is generated from the same palette table as the Android `THEMES` (pre-blended GDI `COLORREF` colors, corner radii, border width and four preview swatches per theme, plus a light-theme flag). The native Win32 main window and PIN dialog read the active theme through `gui.rs`; backdrops are painted with GDI primitives (gradients, grids, CRT scanlines, dot matrix, carbon weave, circuit traces, synthwave perspective grid), `agent/src/chrome.rs` paints each theme's cards, rows, fields, buttons, pills, status dots, theme swatches and dialog chrome, and `Fonts` picks a per-theme typeface (Segoe UI, Consolas, Bahnschrift or Tahoma). The title bar follows the theme's light/dark flag via DWM.
- **Regenerating:** `res/values/attrs.xml`, `res/values/themes.xml`, `res/drawable/bg_theme_*.xml`, `res/drawable-nodpi/tile_*.png`, `res/layout/view_dashboard_<theme>.xml`, `agent/src/themes.rs` and `design/themes/preview.png` are produced by `scripts/build-theme-assets.py` (Python 3.10+ with Pillow; dashboard layouts via `scripts/theme_dashboards.py`); edit the palette table there and rerun `py scripts/build-theme-assets.py`. The nine reference mockups live in `design/themes/refs/`.

---

## 🔒 Security

### Local mode

- The **PIN** is generated as 6 digits on first run and its **SHA-256 hash** is stored, plus a **Windows DPAPI-encrypted copy** bound to the current Windows user so the agent window and QR code can show/fill the PIN after a restart (another user or PC cannot decrypt it). Change it from the agent window's **Change PIN** button, with `run_agent.bat --pin 123456`, or delete `agent_config.json` to regenerate.
- After login the agent issues a random token (32 bytes) and stores only its hash. **Any new login invalidates the previous token** (single active session).
- **Failed attempts:** 5 consecutive wrong PINs trigger a 30-second lockout for that device.
- **LAN traffic is not encrypted** (plain HTTP/WS): use it on trusted home Wi-Fi only and **never port-forward port 8765 to the internet**. For an encrypted alternative without port forwarding, use Online mode; or run Tailscale/HTTPS on both ends.
- **Terminal is powerful:** commands run with the agent's privileges. Don't share the PIN; run as a standard user unless you need admin actions. `--dry-run` disables all executions.
- **File transfer and clipboard APIs require the same login token.** The file browser can read, write, rename, create folders, and delete anything the Windows user running the agent can access (deleting a folder removes its contents), and uploads replace existing files only when the app confirms first. `--dry-run` turns uploads, deletes, renames, and folder creation into simulated responses. LAN traffic is plain HTTP — see the previous bullet.
- `agent_config.json` stores LAN PIN/token **hashes**, a Windows DPAPI-encrypted copy of the LAN PIN for the current user, the per-install **online relay secret** (needed to authenticate the PC to the relay), and settings. Protect the file if other people use the same Windows account.

### Local-only privacy mode

- Turn on **Block internet (Local only)** (or run `pc-remote-agent.exe --local-only on`) when you want a guarantee that the PC agent sends nothing outside your private network. While it is on, the agent closes any live Telegram relay WebSocket, does not open new outbound connections, refuses update checks/downloads, and shows **Local only** in the window header; LAN control from the phone keeps working normally.
- The setting is saved as `"local_only": true` in `agent_config.json` (default `false`). Turning it off in the window (`Allow internet`) or with `--local-only off` lets the Telegram relay reconnect and re-enables updates; `--local-only status` prints the saved state. The setting applies to the running agent immediately when switched in the window; CLI changes take effect on the next start (or use the window switch on a running copy).
- This mode covers every outbound connection the agent itself makes (Telegram relay tunnel and self-update). The Android app is separate: it only talks to the PC over your LAN, opens Telegram when you tap **Open the Telegram bot**, and checks its own updates when you tap **App update**.

### Online mode

- **Agent updates are verified:** the agent fetches only HTTPS update URLs (plus loopback HTTP for tests), caps downloads at 64 MiB, and checks both the manifest's size and SHA-256 before replacing the exe. `agent_config.json` is never overwritten by an update.
- The **Telegram bot token** is stored only as a Cloudflare Worker secret; it is never in the APK, the agent exe, or this repo.
- Telegram webhook calls must include the correct `x-telegram-bot-api-secret-token`; other requests get `403`.
- Each PC agent authenticates to the relay with a random 128-bit `online_id` and 256-bit `online_secret`; the relay stores only the secret's SHA-256 hash. Traffic to the Worker uses HTTPS/WSS.
- Pairing codes are random 8-digit codes regenerated each agent start; failed pairings are rate-limited (5 per 10 minutes per user).
- The relay forwards only allow-listed actions and resolves responses strictly by request id for the requesting agent socket; kill, power, and unlink require inline confirmation in the bot.
- The relay's SQLite state keeps agent metadata, pairing codes, Telegram bindings, and failure counters — not command history or screenshots. The separate `UPDATES` KV namespace stores only the public release manifests and installer files.
- **The Android app updates only from `https://pc-remote-relay.pc-remote-relay.workers.dev/updates/android/...`** (HTTPS, SHA-256 verified). The system installer still requires your confirmation (and the one-time "install unknown apps" permission on Android 8+).
- **Online terminal commands still run with the agent's privileges** on the PC. Anyone who controls the linked Telegram account can run them; enable Telegram two-step verification and `/unlink` a PC you no longer use.

---

## ⚙️ CLI Options & Dry-Run Mode

Want to try things safely? Start the agent with `--dry-run` (or `run_agent.bat --gui --dry-run`): streaming, stats, process/disk lists, terminal polling, file browsing, and PC clipboard *reads* still work, but **no control command, kill, power action, terminal command, clipboard write, quick paste, file upload, delete, rename, or new folder is executed** — dry-run mode is reported instead (paste actions are recorded without typing anything, and uploads/deletes/renames/folder creation return simulated results; conflicts are still reported).

| Flag | Meaning | Default |
|---|---|---|
| `--host` | Listen address | `0.0.0.0` (all interfaces) |
| `--port` | Port | `8765` |
| `--pin` | Set a new PIN (4–12 digits) and save it | generated on first run |
| `--dry-run` | Dry-run mode | off |
| `--fps` | Stream frames per second (1–20) | `10` |
| `--max-width` | Max stream width in pixels (256–7680; GUI presets 144p–4320p) | `1280` (720p) |
| `--quality` | JPEG quality (25–90) | `60` |
| `--relay` | Override the Online relay base URL for this run only | built-in `DEFAULT_RELAY_URL` |
| `--local-only <on\|off\|status>` | Block all outbound internet from the agent (Telegram relay + updates) and keep LAN only; `status` prints the saved setting. With no value it means `on` | off |
| `--update` | Download, verify, install the latest agent build in place, then start it (no server needed) | off |
| `--check-update` | Print whether a newer agent build is available, without installing | off |
| `--install` | Legacy CLI installer (normal installs use `PC-Remote-Setup.exe`): copy exe + settings to `%LOCALAPPDATA%\Programs\PC Remote Agent`, add shortcuts and the Apps entry, turn on Start with Windows, and open the installed copy (no server needed) | off |
| `--uninstall` | Uninstall the agent: launches the setup uninstaller (`unins000.exe`) when installed by `PC-Remote-Setup.exe`; otherwise removes Start with Windows, shortcuts, the Apps entry and the legacy install folder (close the agent first) | off |
| `--autostart <on\|off\|status>` | Turn Start with Windows on/off for the running exe, or print whether it is on | — |
| `--config` | Config file path | `agent_config.json` next to the exe |
| `--gui` | Open the GUI window, optionally with other flags | the window is the default with no arguments |
| `--cli` | Force console mode even with no arguments | — |
| `--help` / `--version` | Show help / version | — |

Examples: `run_agent.bat --fps 7 --quality 50 --max-width 1920` (CLI, 1080p cap), `run_agent.bat --gui --dry-run`, `run_agent.bat --check-update`, `pc-remote-agent.exe --autostart on`, `pc-remote-agent.exe --local-only on`, or `run_agent.bat --cli`. Normal installation is `PC-Remote-Setup.exe` (bilingual wizard with folder and Start with Windows choices). Launch-time flags (`--host`, `--port`, `--fps`, `--max-width`, `--quality`) are saved to `agent_config.json` on the first save; `--relay` is never saved (use the `PC_REMOTE_RELAY_URL` environment variable or `"relay_url"` in the config for a persistent override). `--update` and `--check-update` take their update base from the same relay choice; set `PC_REMOTE_UPDATE_URL` to use a different update host. `--install`, `--uninstall`, `--autostart`, and `--local-only` work without admin rights and never start the LAN server; when using legacy `--install`, pass `--config <path>` if your existing settings are not in the same folder as the exe. `--local-only on|off` only saves the setting for the next start (use the window switch to toggle a running agent immediately); `--check-update` and `--update` refuse to touch the network while Local-only mode is on. Setup writes Start with Windows to `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` (`PC Remote Agent` = `"<installed exe>" --gui`) and registers the Apps entry under `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\{EF8C1810-7614-4F53-9A54-D9B44B92921C}_is1` (legacy `--install` uses `...\Uninstall\PC Remote Agent`).

---

## 🛡️ Firewall & Connectivity

- **Local mode:** the agent needs **TCP 8765 inbound** on private networks only. If Windows didn't prompt, run PowerShell as administrator:
  ```
  netsh advfirewall firewall add rule name="PC Remote Agent" dir=in action=allow protocol=TCP localport=8765 profile=private
  ```
  Phone and PC must be on the same network (not an isolated guest network). Turn off VPNs on the phone while testing Local mode.
- **Online mode:** no inbound firewall rule and no port forwarding. The PC only needs outbound HTTPS/WSS access to the relay (`*.workers.dev`) and Telegram.
- **Local-only mode:** needs only the same LAN access as Local mode above — the agent makes no outbound internet connections at all, so it works with no internet or with outbound traffic blocked; Telegram and in-app updates stay off until you allow internet again.
- Use a static DHCP reservation for the PC if its LAN IP changes often.

---

## 🛠️ Troubleshooting

| Problem | Fix |
|---|---|
| "Could not reach the PC" | Make sure the agent window is open, the address is correct, the phone is on the same Wi-Fi, and Windows Firewall allows TCP 8765 on Private networks. |
| "Wrong PIN" | Check the PIN in the agent window. If hidden, click **Change PIN** or run `run_agent.bat --pin 123456`. |
| "Too many wrong attempts" | Wait 30 seconds and try again. |
| SmartScreen warns on first run | The setup and agent exes are not code-signed: click **More info → Run anyway**, or build the exe yourself from `agent/`. |
| Setup says PC Remote Agent is currently running | Close the agent window (right-click its taskbar button → Close, or use its close button), then click **OK** in the setup prompt to continue. |
| "Access denied" when killing a process | Windows refused; run the agent as administrator if you need to close that process. |
| Screen is black | The Windows lock screen is not streamed — unlock the PC first. |
| Port 8765 is in use | Run with `--port 9000` (CLI) or `--gui --port 9000`, then use `IP:9000` in the app. |
| Online card shows "Connecting…" | The PC cannot reach the relay: check internet/DNS/proxy/firewall for `*.workers.dev`; Local mode still works. |
| Online card shows "Blocked — Local only" | Local-only mode is on and blocks internet by design. Click **Allow internet** in the Network mode & privacy card (or run `pc-remote-agent.exe --local-only off` and restart the agent) if you want to use the Telegram bot. |
| Update card says updates are off / "blocked by Local-only mode" | Local-only mode is blocking the update server. Allow internet, then press **Update** again. |
| Agent still cannot reach Telegram/updates after `--local-only off` | CLI changes are saved for the next start; toggle the switch in the agent window to apply immediately, or restart the agent. |
| Telegram bot says the code is invalid or unknown | Use the current 8-digit code from the agent window; a restart generates a new code. |
| Bot says the PC is not connected | The agent must be running and its Online card must show a code or linked account. |
| Bot says the PC is linked to another account | Have that Telegram account send `/unlink` (confirm the button), then pair again with the current code. |
| Bot says "Too many wrong attempts" | Wait the displayed minutes; failed pairings are limited to 5 per 10 minutes. |
| App shows "Could not open Telegram" | Install Telegram or a browser, then tap **Open the Telegram bot** again. |
| Agent update says "could not reach the update server" | The agent needs HTTPS access to the relay Worker (`*.workers.dev`); check internet/DNS/proxy/firewall. Local mode still works. |
| Agent update says "checksum mismatch" or "size mismatch" | The download was corrupted or the manifest is out of date; try again later. The current executable is only replaced after the checksum and size pass. |
| Android update says "Ready to install" but nothing opens | Allow **Install unknown apps** for PC Remote when Android prompts, then tap the update row again. |
| Bot buttons say "old message" / nothing happens | Send `/start` again to refresh the keyboard. |
| Terminal command hangs | Interactive commands wait for stdin; use **Stop** (or `/stop` in Online mode). |
| Agent GUI vs console | No arguments → window. Any argument → CLI, except the management flags `--install`, `--uninstall`, and `--autostart` which never start the server. Add `--gui` for window with flags, `--cli` for console with no flags. |
| Agent doesn't open when signing in to Windows | Turn on **Start with Windows** in the agent window (or run `pc-remote-agent.exe --autostart on`), or re-run `PC-Remote-Setup.exe` and keep the start-with-Windows task checked. If it still doesn't open, check that Windows Settings → Apps shows **PC Remote Agent** and that its installed exe still exists in the folder you chose. |
| Legacy `install.bat` says "PC Remote Agent is already running on …" | An older copy is still listening on that port. Close that window, then open **PC Remote** from the Start Menu or Desktop (or sign out and back in with Start with Windows on). |
| Start with Windows was on, but the exe was moved or deleted | Launch the agent once from its new location; the next launch re-points the startup entry at the running copy automatically. |
| Setup or uninstaller cannot replace/remove files | Close the agent window first, then run setup/uninstall again. Inno Setup asks before continuing when the agent is still running. |
| How do I remove the agent completely? | Close the agent, then **Settings → Apps → Installed apps → PC Remote Agent → Uninstall** (or run `unins000.exe` in the folder you chose, or `pc-remote-agent.exe --uninstall` from the installed copy). This removes Start with Windows, the shortcuts, the Apps entry and the installed folder, including `agent_config.json`. |

---

## 🏗️ Building from Source

### Agent (Rust)

Requirements: [Rust](https://rustup.rs) stable + Visual Studio Build Tools ("Desktop development with C++" with the Windows SDK). First build downloads crates.

```
cd agent
cargo build --release
cargo test
```

- Output: `agent\target\release\pc-remote-agent.exe` (~2.0 MB; `opt-level = "s"` + LTO + strip + `panic = "abort"`, Windows GUI subsystem with console attachment in CLI mode).
- **121 unit tests** cover config/security (including DPAPI-sealed PIN recovery and QR payload encoding), login rate limiting, hardware stats/disks/processes (including paged listing), network info (local IP, Wi-Fi SSID, link speeds), power actions, input validation, clipboard/paste validation, file path resolution/listing/upload/overwrite/delete/rename/new-folder rules, multi-monitor selection and per-monitor input coordinates, monitor listing API and WebSocket monitor query/commands, screen capture/JPEG quality/monitor enumeration/resolution width clamping, terminal (CMD/PowerShell persistence, UTF-8, timeouts, cancel, output caps), GUI layout/translations/theme registry/theme layout (corner radii, strokes, swatch hits)/resolution presets/Start with Windows/Local-only/update card, Online mode (pairing code/credentials, URL normalization/encoding, error mapping, status transitions), the self-updater (manifest parsing, version comparison, HTTPS/loopback URL rules, SHA-256, download + atomic exe swap, checksum rejection), Local-only network blocking, and the per-user installer/startup module (registry string/DWORD round-trip, install copy + config migration, installed-exe replacement, shortcut creation, Inno setup-uninstaller detection, delayed cleanup).
- Main crates: `axum` + `tokio` (HTTP/WebSocket), `tokio-tungstenite` with `native-tls` (Windows SChannel for the Online tunnel), `reqwest` with `native-tls` (blocking HTTPS downloads for self-update), `windows` (Win32 GDI/input/process/network APIs), `image` (JPEG), `sha2` + `base64` + `rand`, `clap`.
- Sources: `online.rs` (relay tunnel + request handlers + update base URL), `updater.rs` (self-update manifest, download, verify, swap, restart helper), `startup.rs` (instance mutex, legacy per-user install/uninstall, Start with Windows registry, shortcuts, Apps entry, hand-off to the setup uninstaller), `gui.rs` (Win32 GUI + Online + Start with Windows + Network mode + Software update cards), `server.rs` (LAN REST/WS, `/api/monitors`, `/api/files/rename`, `/api/files/mkdir`, screen WebSocket `monitor` query), `files.rs` (safe folder listing, path resolution, file validation, delete, rename, folder creation), `terminal.rs`, `system_ops.rs`, `temps.rs`, `netinfo.rs`, `screen.rs`, `input.rs`, `security.rs`, `config.rs`, `netmode.rs`.

### Relay (Cloudflare, free)

```
cd cloudflare
npm install
npm test
```

- `npm test` runs 8 update-endpoint checks, 5 publish-helper checks, and 35 end-to-end relay checks (mock Telegram API + fake agent + real `wrangler dev`): pairing, Arabic replies, rate limiting, callbacks, rich status/process/disk tables with RTL and plain-text fallback, status warnings and network/top-process rows, process pagination, live-socket selection, kill/power/unlink confirmations, HTML terminal code blocks with repeat and reply-to-run, monitor-selection screenshots, chunking, reconnect, unlink, and offline timeout.
- Deploying the Worker, creating the `UPDATES` KV namespace, publishing agent/app releases, secrets, and webhook setup are documented in [`cloudflare/README.md`](cloudflare/README.md).

### App (Android)

Requirements: JDK 17+ and Android SDK Platform 36 + Build-Tools. The wrapper handles Gradle.

```
cd android
gradlew.bat assembleRelease
gradlew.bat testDebugUnitTest
```

- Output: `android\app\build\outputs\apk\release\app-release.apk` (~550 KB) → copy to `dist\PC-Remote.apk`.
- Release is minified with R8, unused resources stripped, and signed with the debug key so it installs over older versions. For wider distribution, use your own keystore in `android/app/build.gradle.kts`.
- Lightweight by design: **Kotlin + XML Views**, no AndroidX/Compose/Material/ConstraintLayout; the only runtime dependency is **OkHttp 4.12.0** (JSON via platform `org.json`). Permissions: `INTERNET` and `REQUEST_INSTALL_PACKAGES` (the latter only lets the in-app updater hand its verified APK to the system installer; the user still confirms installation).
- **31 JVM unit tests** (3 optional live-agent integration tests are skipped unless `PC_REMOTE_TEST_URL` / `PC_REMOTE_TEST_PIN` are set), including QR payload parsing and ZXing decoding of upright and sideways QR frames: number/uptime/temperature formatting, address/WebSocket URL building (including `monitor=`), response parsing (clipboard/file/upload/delete/rename/mkdir/monitor payloads), clipboard/transfer helpers (UTF-8 size, previews, name-conflict detection, progress), file list search/sort helpers and image-preview detection, language resolution, string parity, layout `@string/` references, theme registry (ids, styles, fallback) and theme-attribute coverage (`?attr/` references vs `attrs.xml` vs `Theme.PCRemote`), plus updater manifest parsing, version-code validation, size/hash fields, URL resolution, and HTTPS/loopback URL rules.
- **Bilingual:** 403 English + 403 Arabic strings; default follows the phone language; `Lang.wrap` applies the saved choice (`language_mode`: `system` / `ar` / `en`) before views are built.
- **Themes:** `setTheme()` applies the saved `theme_id` before `setContentView()`; `Themes.entries` lists Obsidian + the nine child styles. Add a theme by adding a palette row to `scripts/build-theme-assets.py`, rerunning it, and appending an entry to `Themes.kt` and both `strings.xml` files. On Windows, rerunning the script regenerates `agent/src/themes.rs` and the agent's theme card picks up the new swatch automatically.
- Fonts: subset Cairo (4 weights) and JetBrains Mono (2 weights) under the SIL Open Font License (`android/licenses/`), bundled in the APK.
- **Online card:** `online_bot_username` in both `strings.xml` files points at the shared bot; the button opens `https://t.me/<username>` or `https://t.me/<username>?start=<8-digit-code>` via an `ACTION_VIEW` intent.

### Rebuilding the release artifacts

Requirements for the installer: [Inno Setup 6](https://jrsoftware.org/isdl.php) (free). `scripts/build-setup.mjs` finds `ISCC.exe` via `--iscc`, `INNO_SETUP_ISCC`, PATH, or the default per-user/per-machine install folders.

1. Bump the version in `agent/Cargo.toml` and the matching `versionName` (plus `versionCode`) in `android/app/build.gradle.kts`, update the fallback version in `MainActivity.kt` and the README badge, and build the release agent (`agent/cargo build --release`).
2. Build the release Android APK with the production `DEFAULT_UPDATE_BASE` and `online_bot_username`, then copy `android\app\build\outputs\apk\release\app-release.apk` to `dist\PC-Remote.apk`.
3. Build the single Windows setup exe (from the repository root):
   ```
   node scripts/build-setup.mjs
   ```
   Output: `dist\PC-Remote-Setup.exe` (~3 MB), built from `agent\installer\PC-Remote.iss` with the version read from `agent/Cargo.toml`. Options: `--agent <exe>`, `--output <dir>`, `--iscc <ISCC.exe>`, `--quiet`. No ZIP is built or distributed.
4. Publish the update files and manifests to the relay Worker's `UPDATES` KV namespace and verify them live (from `cloudflare/`, after `wrangler login` and `npm install`):
   ```
   node scripts/publish-release.mjs --dry-run --notes "What changed"
   node scripts/publish-release.mjs --verify --notes "What changed"
   ```
   The script checks that the agent and app versions match, hashes the exe/setup/APK, uploads assets (including `agent/PC-Remote-Setup.exe`) before the `latest.json` manifests, and with `--verify` fetches both public manifests to confirm them. Use `--only agent`, `--only android`, `--no-setup`, or `--local` as needed. If the Worker code changed, redeploy it first with `npx wrangler deploy`.
5. Create the GitHub release (tag `v<version>`) and attach **`dist\PC-Remote-Setup.exe`** and **`dist\PC-Remote.apk`** as its only assets — the Windows download is the single setup EXE; no ZIP is uploaded.

Installed agents and apps then pick up the new build from their **Update / App update** buttons; no new GitHub download is needed.

---

## ⚠️ Known Limitations

- Input, screen control, and power actions work on **Windows** only; the lock screen is not streamed. The stream defaults to the primary monitor; with agent 1.6.0+ you can pick any connected display from the chip above the screen (a single-monitor PC shows no chip, and older agents stream the primary display only).
- Screen streaming is JPEG video without audio; on 4K displays FPS may drop — lower the resolution or FPS in the agent's Stream quality card. Resolution presets cap the stream width and keep the monitor aspect ratio (they do not upscale above the native screen size).
- No Wake-on-LAN; the PC must be awake with the agent running.
- The agent is a **per-user desktop app, not a Windows service**: with **Start with Windows** on it opens automatically when you sign in to Windows, but it stops when you close the window and does not run at the lock screen/sign-in screen or before you sign in. Start with Windows, the shortcuts, and the Apps entry are all written under `HKCU` for the current user, so no administrator rights are needed (and another Windows user on the same PC would install separately).
- Some sensors depend on hardware/drivers: GPU temperatures need AMD ADL (`atiadlxx.dll`); CPU temperatures need firmware thermal zones or an AMD APU sensor.
- **Online mode and in-app updates require internet** (the relay Worker). Online mode covers the bot commands listed above (no live screen stream/touch control); screenshot, terminal, and file-less commands only. Free Cloudflare quotas (Workers 100k requests/day, KV 100k reads + 1k writes/day) are far above normal personal use, but a heavily used shared bot could hit them.
- **In-app updates keep the agent window/phone app under your control:** the Android system installer always asks for confirmation (and "install unknown apps" on first use); the agent closes and restarts its own window after swapping the exe (save any other work first).
- **The APK is signed with the debug key** and the exe/setup are not code-signed (no paid certificates), so Windows SmartScreen may warn on first run. Seamless Android updates depend on every release being signed with the same key; switching keys requires one manual reinstall.
- **Tools need Local mode:** file browsing/transfers and clipboard sync talk directly to the agent on the same Wi‑Fi; they are not proxied through the Telegram Online mode. One transfer runs at a time; rotation is handled in place, so a running transfer keeps going, but it is cancelled if the app is closed. Rename, New folder, and image preview need agent 1.6.0+ (older agents show an error for the file operations and no monitor chip appears). The Android clipboard can only be read while the app is in the foreground, and phone → PC clipboard text is capped at 1 MB (Quick Paste and keyboard paste at 2000 characters).

---

## 🗂️ Project Structure

```
agent/src/
├─ main.rs         ← CLI/GUI startup, banner (LAN PIN + Online pairing code), --update/--check-update/--install/--uninstall/--autostart/--local-only
├─ gui.rs          ← Win32/GDI window: theme picker, PIN, addresses, stream quality, Start with Windows, Network mode, Online + Software update cards
├─ chrome.rs       ← per-theme GDI chrome painters: cards, rows, fields, buttons, pills, status dots, swatches, PIN-dialog controls
├─ themes.rs       ← generated theme palettes (shared palette table with Android), corner radii/strokes, preview swatches and id lookup/fallback
├─ netmode.rs      ← Local-only mode guard shared by the relay tunnel and updater (blocks outbound internet)
├─ updater.rs      ← self-update: manifest, HTTPS download, SHA-256/size verify, exe swap, restart/cleanup (refuses network while Local-only)
├─ startup.rs      ← per-user install/uninstall, Start with Windows registry, Start Menu/Desktop shortcuts, Apps entry
├─ online.rs       ← outbound WSS tunnel to the relay, request handlers, update base URL (closed/held off while Local-only)
├─ config.rs       ← settings, LAN PIN/token hashes, lang / theme, online_id / online_secret / relay_url, local_only
├─ server.rs       ← LAN REST + WebSocket routes (axum)
├─ system_ops.rs   ← stats, disks, processes, power
├─ temps.rs        ← optional hardware temperatures (ADL + thermal zones)
├─ netinfo.rs      ← local IPv4, Wi-Fi SSID, adapter link speeds
├─ screen.rs       ← GDI screen capture, downscale, JPEG, multi-monitor
├─ input.rs        ← mouse/keyboard/clipboard + command validation
├─ files.rs        ← folder listing, path resolution, file-name validation, delete/rename/mkdir for Wi‑Fi files
├─ terminal.rs     ← persistent PowerShell/CMD sessions
└─ security.rs     ← login rate limiting

agent/installer/PC-Remote.iss ← Inno Setup script: per-user wizard, folder picker, Start with Windows task, shortcuts, uninstaller
agent/install.bat  ← legacy CLI installer wrapper (runs pc-remote-agent.exe --install); the normal installer is PC-Remote-Setup.exe
scripts/build-setup.mjs ← builds dist/PC-Remote-Setup.exe from the release exe and PC-Remote.iss
scripts/build-icon.py / build-theme-assets.py / theme_dashboards.py ← launcher/exe icons, Android + Windows agent theme styles, backdrops, tile textures, per-theme dashboard layouts, preview sheet

cloudflare/
├─ src/index.js        ← Worker entry: /health, /telegram, /agent/ws, /updates/* (KV UPDATES)
├─ src/relay.js        ← Durable Object: pairing, bindings, WebSocket routing, Telegram API
├─ src/i18n.js         ← English/Arabic bot strings
├─ scripts/publish-release.mjs ← builds manifests, hashes artifacts, uploads to KV UPDATES
├─ test/updates.test.mjs       ← 8 update-endpoint tests
├─ test/publish.test.mjs       ← 5 publish-helper tests
├─ test/relay.integration.mjs  ← 35 end-to-end relay tests
├─ wrangler.jsonc      ← Worker, SQLite Durable Object, KV UPDATES binding
└─ .dev.vars.example   ← local dev secrets template

android/app/src/main/java/com/pcremote/app/
├─ MainActivity.kt     ← login (Local + Online), tabs, remote, tools (files + clipboard), terminal, overlays, settings/update UI
├─ ApiClient.kt        ← REST client via OkHttp (JSON, monitors, rename/mkdir, streaming upload/download, preview cache)
├─ AppUpdater.kt       ← in-app update: manifest check, APK download, SHA-256/size verify
├─ UpdateFileProvider.kt ← read-only content:// provider for the verified APK
├─ RemoteSession.kt    ← WebSocket + JPEG frame decoding
├─ RemoteScreenView.kt ← screen view + gestures + fullscreen fill
├─ ProcessAdapter.kt   ← process cards
├─ FileAdapter.kt      ← file/folder rows with rename + download + delete buttons
├─ SyncLogic.kt        ← clipboard/transfer pure helpers (UTF-8 size, previews, name conflicts, progress, file search/sort, image detection)
├─ Lang.kt             ← language selection + Context wrapping
├─ Themes.kt           ← theme registry, persistence key, theme-attribute color resolver, light-theme flag, dashboard layout mapping
├─ ThemeDraw.kt / FramesA.kt / FramesB.kt ← shared drawing primitives and per-theme painters for all themed drawables
├─ ThemeFrameDrawable.kt / ThemeBarDrawable.kt / ThemedBar.kt / ThemeArtView.kt ← XML drawable roots, bars/rings/equalizers, per-theme art
├─ ThemeTokens.kt / ThemeSkin.kt ← resolved theme tokens and runtime nav/status text + color transforms
└─ Models.kt / Format.kt

android/app/src/main/res/
├─ values/ + values-ar/ ← attrs.xml (theme attributes), styles.xml (Base.Theme.PCRemote), themes.xml (Obsidian + 9 themes), strings (403 mirrored per language)
├─ drawable/            ← theme-attribute line icons + card/button/progress/backdrop (bg_theme_*) backgrounds
├─ drawable-nodpi/      ← tiling textures (grid, scanlines, dot matrix, carbon, circuit traces)
├─ color/               ← themed checkbox tint selector
├─ font/                ← Cairo + JetBrains Mono (OFL)
└─ layout/              ← activity_main, view_dashboard_<theme> (10 generated), view_{processes,disks,tools,files,clipboard,remote,terminal}, items, dialogs (settings/theme/language/update row)

docs/PC-Remote-App-Design.md ← single-file Android visual design snapshot (v1.2.1)
```

---

## 📄 License & Credits

PC Remote is an open project at [github.com/kremm3lm/pc-remote](https://github.com/kremm3lm/pc-remote). Bundled fonts: **Cairo** and **JetBrains Mono** under the SIL Open Font License.
