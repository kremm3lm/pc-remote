# PC Remote — Control your PC from your phone

A lightweight Android app (about **456 KB** — 466,970 bytes, including ~303 KB of Cairo and JetBrains Mono fonts) + a **Rust** Windows agent (a single `pc-remote-agent.exe`, about **1.35 MB**, with no Python or any runtime to install), built with a new dark **Obsidian** design (Cairo for the UI, JetBrains Mono for numbers, code and hostnames). It lets your phone control your computer over the same Wi-Fi network:

- **Brand-new design (Obsidian + Cairo / JetBrains Mono):** a polished dark UI with a black-navy background and cyan/emerald accents, rounded cards with hairline borders, gradient progress bars, and line-art SVG icons instead of emoji. A new login screen (logo, version badge, PIN show/hide, "Remember PC" option), a header with the status pill + hostname + settings gear, a 5-tab bottom bar with icons, a settings bottom sheet, custom language/confirm/keyboard modals, and a pill toast instead of the system Toast. Details in [New design](#new-design-obsidian--cairo--jetbrains-mono).
- **Arabic & English (new in 1.1.0):** both the app and the agent window work in both languages, defaulting to the device language (Windows or phone): Arabic locale → Arabic, any other locale → English. Both have a quick switch button, and the choice is saved and persists (details in [Language](#language-english--arabic)).
- **Agent GUI:** a native desktop window on the PC (Win32/GDI — no Electron, WebView or heavy UI framework) with the pairing PIN (copy button + change), PC addresses with copy buttons, stream quality settings (quality / max width / FPS) applied live, and live phone connection status.
- **Live screen stream** (~10 fps, JPEG) with full mouse and keyboard control (click, right-click, double-click, drag, scroll, typing text including Arabic).
- **System monitor:** CPU (name, frequency, cores/threads), GPU (name, usage, VRAM used and temperature/hotspot when the agent reports it), CPU temperature when the hardware exposes a sensor, RAM (used/total), uptime, battery, user, and OS.
- **Processes:** list of running programs, search, sort by CPU / RAM / name, and kill any unprotected process.
- **Disks:** total, used and free space for each drive.
- **Power:** shut down, restart, lock screen, and cancel a scheduled shutdown — all with confirmation.
- **Terminal (new in 1.1.0):** an in-app page with persistent **PowerShell** and **CMD** sessions on the PC: type a command, watch output stream in, variables and working directory persist between commands, and a Stop button kills long-running commands.

> **New in 1.1.0:** the **Terminal** page — run PowerShell and CMD commands on your PC from your phone with a persistent session, live output and a Stop button (see [Terminal](#terminal-terminal-tab) and the API table below).
>
> **Also in 1.1.0:** **Language** — both the app and the agent window are now Arabic + English, defaulting to the device language, with an instant switch on both the login screen and in the app (⚙ Settings → Language) and in the agent window header; the choice is saved (see [Language](#language-english--arabic)).
>
> **Also in 1.1.0:** **Temperatures** — real hardware temperatures in pill badges on the Home CPU/GPU cards (GPU edge + hotspot from AMD ADL; CPU from firmware thermal zones or an AMD APU sensor when available); sensors a PC does not expose stay hidden, never faked.
>
> **Since 1.0.1:** fixed the crash on app launch, and the agent is now written in Rust (exactly the same protocol, so the app needs no changes). **The agent also has a GUI now**: double-click `pc-remote-agent.exe` (or `run_agent.bat` with no arguments) to open a window with the PIN, addresses and connection status instead of a console; from there you can also adjust **stream quality** (quality / max width / FPS) — applied immediately and saved automatically.

---

## 1) Files

```
PC-Remote/
├─ dist/
│  ├─ PC-Remote.apk            ← the app (version 1.1.0 — ready to install)
│  └─ PC-Remote-Agent.zip      ← the agent (ready to run on any Windows PC)
│                                  ZIP contents: pc-remote-agent.exe + run_agent.bat + README.md
├─ agent/                      ← agent project (Rust + Cargo)
│  ├─ Cargo.toml
│  ├─ src/
│  └─ target\release\pc-remote-agent.exe   ← build output
├─ android/                    ← Android project (Kotlin + XML Views, no Compose)
└─ server/                     ← legacy Python version (reference/development only — not needed to run)
```

**Requirements:** Windows 10/11 PC (64-bit) + Android 8.0 (API 26) or newer phone, both on the same Wi-Fi network. The new agent needs **no Python, no .NET and no runtime** — just one exe.

---

## 2) Quick start (same Wi-Fi)

1. **Install the app:** copy `dist\PC-Remote.apk` to your phone and install it (allow installs from unknown sources if prompted). If you have an older version (1.0.0 or 1.0.1), it updates in place.
2. **Run the agent on the PC:**
   - Extract `dist\PC-Remote-Agent.zip` to a permanent folder (e.g. `C:\PC-Remote-Agent`).
   - Double-click `pc-remote-agent.exe` (or `run_agent.bat`) — **with no arguments**.
   - The **agent window** opens immediately; no internet or installation needed.
   - If Windows Defender / SmartScreen warns (the exe is not code-signed): click **More info**, then **Run anyway**.
   - If Windows Firewall asks, allow **Private networks** (see [Firewall](#6-firewall-and-connectivity)).
3. **The agent window** has 4 cards:
   - **Pairing code (PIN):** the big number you type in the app. Next to it are a **Copy** button (copies it and shows "Copied") and a **Change PIN** button (opens a small dialog with a fresh random PIN ready to use — keep it or type your own — then click **Save & change**). The new code is saved as a hash in `agent_config.json` and copied to the clipboard automatically. **Note:** once you close and reopen the window the PIN is no longer shown (only its hash is stored) — it will say "PIN hidden"; click **Change PIN** and accept the new random code or enter your own.
   - **Phone address:** the PC's LAN address (e.g. `http://192.168.1.2:8765`) — the first address is the one to enter in the app, followed by the other network adapters and localhost `127.0.0.1`. Each address has a **Copy** button.
   - **Stream quality:** adjust streaming settings right from the window without any commands: **Quality** (25–90, steps of 5), **Max width (px)** (480–2560 with presets: 480, 640, 800, 960, 1024, 1280, 1600, 1920, 2560), and **FPS** (1–20, steps of 1). Each field has **+** and **−** buttons. Any change is **applied to the live stream immediately** (quality and width on the next frame, FPS on open sessions too) and saved automatically to `agent_config.json` with a green "✓ Saved" message. If the file isn't writable, a red error shows and the old values remain. (In CLI mode the same settings have `--quality`, `--max-width` and `--fps` flags.)
   - **Connection status:** a green dot and "Phone connected — streaming" as soon as a phone starts streaming, otherwise "No phone connected". In `--dry-run` mode a yellow warning appears below the status.
   - **Window look:** dark cards (navy/black) with Segoe UI fonts, title "PC Remote" on the right with a green "Agent running" badge, fixed size centered on screen and DPI-aware. In Arabic the title is "ريموت الكمبيوتر", the badge is "الوكيل يعمل", and everything mirrors to RTL.
   - **Window language (English / Arabic):** defaults to **the Windows display language** — Arabic Windows → Arabic window, anything else → English. In the header next to the "Agent running" badge is a small button labelled with the other language (`العربية` in the English UI, `English` in the Arabic UI) — one click flips the whole window immediately (cards, buttons, Change PIN dialog, confirm and error messages) and saves it in `agent_config.json` under `"lang": "ar"` or `"en"`, so the choice survives restarts. To return to the default, delete the `"lang"` line from `agent_config.json` (or delete the whole file).
4. **Connect from the phone:**
   - Open the app.
   - **Agent address:** enter the address from the "Phone address" card — e.g. `192.168.1.2:8765` — or just `192.168.1.2` and port `8765` is added automatically. For a different port, enter it explicitly (`192.168.1.2:9000`).
   - **Pairing code (PIN):** enter the number shown in the window (4 to 12 digits).
   - Tap **Connect**.
5. **Keep the agent window open** while using the phone. To stop it, close the window (it asks **"Close the window and stop the agent?"** — Yes to quit, No to keep running) or press `Ctrl+C` in CLI mode.

> **Minimizing the window is fine** — the agent keeps running and the phone can still connect. Just don't **close** the window (X) until you're done.
>
> **Prefer the old console?** Run `run_agent.bat --port 8765` or any argument — the exe switches to CLI mode (banner + `--help` + `Ctrl+C`) exactly as before, and all old flags work. `--gui` opens the window together with flags like `--pin` or `--dry-run`.

> The app saves the address and session, so you don't need to re-enter the PIN every time. If the agent restarts with the same config, the old session still works.
>
> The config file `agent_config.json` is created automatically **next to the exe** on first run (hashes and settings only). **Coming from the Python version?** Copy the old `agent_config.json` next to the new exe to keep the same PIN and session — the format is 100% compatible.

---

## 3) Using the app

The bottom bar has 5 tabs:

| Tab | What's inside |
|---|---|
| **Home** | Device card (name, OS, battery percentage chip, uptime, user, battery), CPU card (CPU name + usage + bar + cores/threads/frequency + temperature pill when reported), GPU card (shown when the agent reports it: name + usage + bar + VRAM + temperature pill + hotspot), RAM card (usage + bar + used/total), and the 4 power buttons. |
| **Processes** | Search by name or PID, sort chips (Top CPU / Top RAM / Name) with the selected one in cyan, and a card per process with name, PID, user, usage and memory on a mono line, plus a "Kill" button. Protected processes show a lock badge and cannot be killed. |
| **Disks** | Header with the number of disks + Total/Used/Free summary, and a card per drive: drive-letter tile (`C:`), label, file system, "Removable" chip, percentage, gradient bar (green → amber → red), and a Used / Free / Total line. |
| **Remote** | Live PC screen with a "Live" dot and a frame-info line (dimensions + FPS), a quick text input, and quick-keys and shortcuts cards. |
| **Terminal** | PowerShell / CMD selector (selected chip in cyan), Clear and Stop, a colored status line, a dark mono console, and a command field + Send. |

- The top status bar (tappable pill): green dot "Connected" / amber "Connecting…" / grey "Disconnected" + hostname in mono + settings gear. Tap the pill to refresh data immediately.
- **Temperatures (Home):** the CPU and GPU cards show a temperature pill in °C when the agent reports a real sensor — emerald/cyan below 70 °C, amber from 70 °C and rose from 85 °C. GPU edge temperature comes from AMD's Display Library (`atiadlxx.dll`, PMLog) with no admin rights, and the GPU sub-line adds "Hotspot xx°C". CPU temperature comes from firmware thermal zones (Windows PDH, when present) or an AMD APU sensor; desktops that expose neither show no CPU pill (values are never fabricated).
- The ⚙ **Settings** button (bottom sheet): shows the connected PC, address and version, a **Language** row (opens language selection), a **Change connection** button (clears the session and returns to the login screen), and a close button.
- Back button: closes an open sheet/modal first; otherwise it returns to Home from any tab, and exits from Home.

### New design (Obsidian + Cairo / JetBrains Mono)

- **Colors (design tokens in `res/values/colors.xml`):** background `#05070B` with subtle cyan/emerald glows, card surface `#131A26` and border `#1F2A3C`, header/bottom bar `#0E141F`, primary cyan `#22D3EE`, emerald `#10B981`, amber `#F59E0B`, rose `#EF4444`, and text `#F1F5F9` / `#94A3B8` / `#64748B`.
- **Fonts:** **Cairo** for the UI (Regular / SemiBold / Bold / ExtraBold) and **JetBrains Mono** for numbers, hostnames, commands and code (Regular / Bold) — Arabic/Latin fonts bundled in the app (light subset) so it looks the same offline on any phone. Licenses in `android/licenses/OFL-Cairo.txt` and `OFL-JetBrainsMono.txt`.
- **Components:** 16dp rounded cards, tinted translucent pill buttons (rose for danger, amber for warning, cyan for neutral), gradient progress bars (`progress_cyan` / `progress_emerald` / `progress_amber` / `progress_rose`) that change with the value (emerald → amber at 65% → rose at 85%), and 33 line-art SVG icons in `res/drawable/` (including `ic_launcher` as the app icon).
- **Login screen:** logo in a dark tile, title + version badge in mono, a card with the address field (LTR) and the PIN field with an eye button to show/hide the digits, a "Remember PC" checkbox (when unchecked the session isn't saved and you'll need the PIN again next launch), a full-width Connect button, and below it a security note + "Rust Agent • Android 8+ • ~460 KB APK".
- **Custom modals:** settings sheet (`dialog_settings.xml`), language picker (`dialog_language.xml`), power / kill-process confirmation (`dialog_confirm.xml` with an amber warning icon and a rose button), and the keyboard text dialog (`dialog_keyboard.xml`) — all live inside `overlayRoot` on the same screen (no AlertDialog), so they follow the app language and layout direction automatically.
- **Notifications:** instead of the system Toast, a floating pill (`toastPill`) fades in above the content.

### Mouse control (Remote tab)

| Gesture | Result |
|---|---|
| Single tap | Left click at that spot |
| Long press (~half a second) | Right click |
| One-finger drag | Move / drag (mouse down → move → up) |
| Two-finger drag up/down | Scroll |

Quick buttons below the screen:

- **"Live" dot + frame info line:** once streaming starts, a green dot "Streaming" appears with the frame dimensions coming from the PC (e.g. `1280×720 • ~10 FPS`) — the line updates automatically if the frame size changes.
- **Text input:** type any text and tap **Send** (or the keyboard send key) and it is typed immediately into the focused field on the PC (same idea as the keyboard dialog, just faster).
- **Keyboard:** a custom dialog with a text field and Send/Close — type any text and it is pasted into the focused field (this paste method supports Arabic, and the previous clipboard content is restored afterwards).
- **Right click** and **Double-click**: at the last position you touched.
- Individual keys: `Esc` `Enter` `Tab` `Backspace` `Del` `F5` and arrows ↑ ↓ ← →.
- Shortcuts card: `Alt+Tab` `Win+D` `Ctrl+C` `Ctrl+V` `Ctrl+Z` `Ctrl+A` `Ctrl+S`.

> Streaming only runs while the **Remote** tab is open and the app is in the foreground; leaving the app or locking the phone pauses it and it resumes when you return (to save battery and data).

### Terminal (Terminal tab)

A page that runs commands on your PC from your phone without touching the keyboard.

- At the top: shell selector **PowerShell** or **CMD** — your choice is saved and remembered across app restarts.
- Type the command in the field below and tap **Send** (or the keyboard's Send/Enter key). Output streams in as the command runs and is colorized: command in blue, errors in red, warnings in amber.
- **Persistent session per shell:** variables, functions and the working directory (`cd` / `Set-Location`) persist from one command to the next. PowerShell and CMD have two completely separate sessions.
- **Stop:** while a command is running, a red **Stop** button appears next to "Clear" at the top (and the Send button also turns into **Stop**). Tapping it kills the command and every process it spawned (the whole process tree); the session then closes and the next command starts a fresh session. You can also leave the app and come back while a command is still running: the output produced so far is shown and the Stop button is available.
- **Clear:** clears the screen only (it doesn't undo history) and is enabled only when no command is running.
- **Status line:** above the console, colored by state (Ready / Running / Submitted / Timed out / Cancelled / Error), reflecting each step's result.
- **Console:** darker than the card (`#06090F`) with JetBrains Mono and forced LTR for commands and output even when the app language is Arabic; the input below is LTR too.
- If you leave the Terminal tab or close the app, **the command keeps running on the PC**; the app just stops polling and resumes when you come back.
- **Limits:** command up to **8000 characters**, run time **120 seconds** (the agent then kills the process and reports a timeout), max output **200 KB** (the rest is truncated with a notice). Output is kept until you send the next command.
- **Interactive commands:** `set /p`, `Read-Host` and anything waiting for stdin will hang until the 120-second timeout — use non-interactive forms (e.g. `set X=1` instead of `set /p`).
- **Session exit/restart:** typing `exit` in PowerShell or CMD (or `exit /b N` in CMD) closes the session, and the next command opens a new one. Non-zero exit codes show `[exit code: N]`, and stderr errors appear alongside the output.
- **Multiple commands:** in PowerShell separate with `;` or use one-line `if (...) { ... }`; in CMD use `&` (e.g. `cd /d C:\ & dir`).
- **In `--dry-run` mode:** commands are not executed at all (no session is opened) and the app tells you it's in dry-run mode.
- **Security:** anyone with the PIN can run commands with the agent's privileges — read [Security](#4-security).

### Language (English / Arabic)

- **Default follows the phone language:** if the device language is Arabic (any Arabic locale: Egypt, Saudi Arabia, UAE… etc.) the app opens in Arabic; any other language opens in English. Nothing to configure.
- **Quick switch:** on the login screen there's a small button at the top showing the other language's name (`العربية` while in English, `English` while in Arabic) — one tap flips the whole app immediately: logo, texts, tabs, messages, and layout direction (RTL in Arabic, LTR in English).
- **From Settings:** ⚙ **Settings** → **Language** → pick one of three:
  - **System language** — the default (follows the device again).
  - **العربية** — always Arabic.
  - **English** — always English.
- **The choice is saved** in app preferences (SharedPreferences key `language_mode`: `system` / `ar` / `en`) and persists across app restarts. As soon as you change the language, the current screen is rebuilt in the new language immediately without restarting the app.
- The change covers **everything**: login screen, all five tabs and the terminal, stats, processes, disks, remote, and every dialog message. All UI strings live in `res/values/strings.xml` (English) and `res/values-ar/strings.xml` (Arabic) — with identical keys — and a unit test enforces that parity.
- **Note:** the app language (phone) and the agent window language (Windows) are independent — each follows its own device language and has its own switch.

---

## 4) Security

- The **PIN** is generated automatically as 6 digits on first run and only its **SHA-256 hash** is stored. If you forget it, there are 3 ways:
  - From the agent window: click **Change PIN** → a new random code is ready → **Save & change** (you can type your own). The new code is copied to the clipboard automatically.
  - From the CLI: `run_agent.bat --pin 123456` (any 4–12 digit PIN).
  - Or delete `agent_config.json` next to the exe and a new PIN is generated.
  Changing the PIN alone doesn't sign out an active phone session; the next successful login invalidates the old token.
- **Session:** after login the agent issues a random token (32 bytes) and stores only its hash. **Any new login invalidates the previous token** (a single active session).
- **Failed attempts:** 5 consecutive wrong PIN attempts → a 30-second temporary lockout for that device.
- **Traffic is not encrypted** on the LAN (plain HTTP/WS) — acceptable on a trusted home Wi-Fi. **Do not expose the port to the internet** (port forwarding) and don't use it on public networks.
- **From outside your home:** use [Tailscale](https://tailscale.com) on both PC and phone (same account) and use the PC's `http://100.x.y.z:8765` address — all traffic is encrypted with no extra setup. Or put an HTTPS reverse proxy in front of the agent.
- **The terminal is inherently powerful:** it runs real PowerShell/CMD commands on the PC with the privileges of the user running the agent. The PIN and token are the only line of defence — use a strong PIN, don't share it, and don't expose the port to the internet. The agent does not self-elevate: run it as a normal user and commands run as that user; run it **as administrator** and commands run as administrator. If you don't want the risk, `--dry-run` disables terminal execution entirely.
- **Process protection:** the agent itself (plus critical system processes, any PID ≤ 4, `explorer.exe` and others) is protected and cannot be killed from the app.
- `agent_config.json` holds only hashes and settings (no plaintext PIN or token).
- **The exe is not code-signed** (paid certificate), so SmartScreen may warn on first run. To be sure it matches the code in `agent/`, build your own with `cargo build --release`.

---

## 5) Dry-run mode (no real actions)

Want to try the app without risking anything on the PC?

```
run_agent.bat --dry-run
```

Everything works normally (streaming, stats, process and disk lists, even terminal polling), but **no control command, process kill, power action or terminal command is actually executed** — they are only validated, and the app tells you dry-run mode is on. Terminal commands immediately return `running: false` and `dry_run: true` with the message "Dry-run mode: the command was not executed.", without opening any PowerShell or CMD session.

### Agent options

| Flag | Meaning | Default |
|---|---|---|
| `--host` | Listen address | `0.0.0.0` (all interfaces) |
| `--port` | Port | `8765` |
| `--pin` | Set a new PIN (4–12 digits) and save it | generated on first run |
| `--dry-run` | Dry-run mode | off |
| `--fps` | Stream frames per second (1–20) | `10` |
| `--max-width` | Max stream width (480–2560) | `1280` |
| `--quality` | JPEG quality (25–90) | `60` |
| `--config` | Config file path | `agent_config.json` next to the exe |
| `--gui` | Open the **GUI window**, optionally with other flags (e.g. `--gui --pin 246810 --dry-run`) | the window is the default when there are no arguments at all |
| `--cli` | Force console mode even with no arguments (`run_agent.bat --cli`) | — |
| `--help` / `--version` | Show help / version | — |

Example: `run_agent.bat --fps 7 --quality 50 --max-width 960` for a slower network or older phone (runs in CLI mode). Want the same settings with the window? Use `run_agent.bat --gui --fps 7 --quality 50`. Want the CLI with saved settings and no flags? `run_agent.bat --cli`.

> **When does it open the window vs. the console?** Run the exe (or `run_agent.bat`) **with no arguments** → agent window. Any argument (`--port`, `--pin`, `--dry-run`, `--help`, `--version`…) → CLI mode as before. Want the window with flags? Add `--gui`. Want the CLI with no arguments? Add `--cli`. In GUI mode startup errors (e.g. port already in use) appear in an error dialog; the exact same messages appear in the console in CLI mode.

> Just like the old version: the values you launch with (`--host --port --fps --max-width --quality`) are saved to `agent_config.json` on the first file save (first successful login or first `--pin`). For permanent settings use `--pin` or let the app log in while running with the new settings. Changes made from the **"Stream quality" card in the window** are saved to `agent_config.json` immediately, with no login or restart needed.

---

## 6) Firewall and connectivity

- The agent needs **TCP 8765 inbound** on private networks only.
- Windows usually asks on first run; if it didn't or it doesn't work, open PowerShell **as administrator** and run:
  ```
  netsh advfirewall firewall add rule name="PC Remote Agent" dir=in action=allow protocol=TCP localport=8765 profile=private
  ```
- Find the PC's IP in the agent window (the `Phone : ...` line), and use a static IP from your router if the network changes.
- **Important:** phone and PC must be on the same network (same router, not an isolated "Guest" network). If a VPN is active on the phone (other than Tailscale), turn it off while testing.

---

## 7) Troubleshooting

| Problem | Fix |
|---|---|
| "Could not connect to the PC" | Make sure the agent window is still open, the IP is correct, the phone is on the same Wi-Fi, and the firewall allows TCP 8765. |
| Windows SmartScreen warns on first run | **More info → Run anyway**. If antivirus removes the exe: restore it from quarantine or exclude the folder, or build the exe yourself from `agent/`. |
| "Wrong PIN" | Check the number in the agent window. If it's hidden ("PIN hidden"), click **Change PIN** and save the new random code, or run `run_agent.bat --pin 123456`. |
| "Too many attempts" (429) | Wait 30 seconds and try again. |
| "Agent rejected the request (403): Access denied" when killing a process | Windows refused the kill; run the agent as administrator if you need to kill system processes. |
| Screen is black or not showing | The Windows lock screen is not streamed. Unlock first. |
| Arabic text won't paste | Tap the target field on the PC first, then send the text. |
| Port 8765 is in use | Run `run_agent.bat --port 9000` (CLI) or `run_agent.bat --gui --port 9000` (window) and enter `IP:9000` in the app. In GUI mode you get a MessageBox saying the port is busy. |
| App can't connect after switching Wi-Fi | Tap ⚙ → Change connection and enter the new IP. |
| A VPN or virtual adapter address appears first in the window | All addresses are listed; use the first one on the same network as the phone (usually `192.168.x.x`), or copy and try each one. |
| Don't want the window, only the console | `run_agent.bat --cli` — or any flag like `--port 8765`. |
| Terminal says "dry-run" or commands don't run | The agent is running with `--dry-run` — restart it without `--dry-run`. |
| A terminal command hangs | Interactive commands (`set /p` / `Read-Host`) wait until the 120-second timeout and are then killed; tap **Stop** or wait. |
| Terminal returns "session unavailable" (503) | The shell failed to start — try again, and restart the agent if it persists. |

---

## 8) Building from source

### Agent (Rust)

Requirements: [Rust](https://rustup.rs) (stable — tested with 1.99) + Visual Studio Build Tools (workload "Desktop development with C++" with the Windows SDK). The first build needs internet to fetch crates.

```
cd agent
cargo build --release
cargo test
```

- Output: `agent\target\release\pc-remote-agent.exe` (about **1.35 MB** — 1,413,632 bytes; built with `opt-level = "s"` + LTO + strip + `panic = "abort"`). The exe is built as a Windows GUI subsystem binary (so the window opens without a console flash); in CLI mode it attaches to the launching shell's console so the banner and errors still show.
- Tests: **58 unit tests** (config and hashing, cleanup of the temp save file on failure, login rate limiting, stats/disks/processes, process protection and real kills, power commands, control-command validation, JPEG screen capture and live quality/width updates, clipboard, CLI flags and `--gui`/`--cli`, GUI addresses, quality/width/FPS stepper ranges, FPS and streaming limits — **plus 11 terminal tests**: real CMD and PowerShell runs with persistent state, UTF-8 Arabic output, exit codes, stderr errors and continuing after errors, partial streaming and byte offsets, cancellation killing the process tree, the 120-second timeout, the 200 KB output cap, and process cleanup on Drop — **plus 5 language tests**: choosing the language from the Windows display language, priority of the saved preference, coverage of both translations (English/Arabic) for static and dynamic strings, full layout mirroring in English with hit-target integrity and no overlaps, and saving optional `"lang"` in `agent_config.json` without writing it to defaults — **plus telemetry tests** for the new optional hardware fields in `/api/system`, and **3 temperature tests** in `temps.rs`: ADL struct layout/ABI, rejection of unsupported or implausible sensor values, and a live plausibility check of any reported temperatures).
- **New hardware telemetry (optional and additive):** `/api/system` now also returns `cpu_name` (CPU name from the registry), `gpu_name` and `gpu_percent` (from Windows GPU performance counters, when available), and `gpu_memory_used` / `gpu_memory_total` (VRAM). These fields are **additive** — an older agent omits them and the app shows missing values as "—" or hides the GPU card entirely, and the old JSON still works unchanged.
- **Temperatures (optional and additive):** `/api/system` also returns `cpu_temp_c`, `gpu_temp_c` and `gpu_hotspot_c` (degrees Celsius, or `null` when unavailable). GPU edge/hotspot readings come from AMD ADL PMLog (`ADL2_Main_Control_Create` + `ADL2_New_QueryPMLogData_Get`, sensors 8 and 27), loaded dynamically from `atiadlxx.dll` so there is no new dependency and no admin requirement. CPU readings come from the ADL APU sensor or, as a fallback, Windows PDH `\Thermal Zone Information(*)\High Precision Temperature` / `Temperature` (tenths of Kelvin / Kelvin, filtered to plausible values). Every source is best-effort: when a sensor or driver is missing the field is `null` and the app hides that pill.
- Main crates: `axum` + `tokio` (HTTP and WebSocket), `windows` (Win32 directly: GDI for the screen and window UI, SendInput/Clipboard for input, Toolhelp/PSAPI for processes, HiDPI), `image` (JPEG), `sha2` + `base64` + `rand` (security), `clap` (CLI).
- **GUI:** `agent/src/gui.rs` — a native Win32 window using GDI only (no egui/tao/WebView/extra crates): the main window (PIN, addresses, stream quality, status cards) + the Change PIN dialog (native EDIT control accepting digits only), double buffering, HiDPI support, and clipboard copy via the same functions in `input.rs`. The stream-quality card updates `fps`/`max_width`/`jpeg_quality` in `agent_config.json` and applies them to the server immediately: `screen.rs` reads width and quality from `AtomicI32` before each frame, and `server.rs` watches FPS per streaming session and resets the timer when it changes.
- **GUI language:** `Lang` (`Ar`/`En`) and a `Tr` string table in `gui.rs` (English and Arabic for every label and message, including the Change PIN dialog, quit confirmation and startup errors). The default comes from `GetUserDefaultUILanguage()` (Windows display language: Arabic when the primary ID is `0x01`, otherwise English), and the manual choice is saved in `agent_config.json` (`"lang": "ar"` or `"en"`, consulted when present). The layout is built for Arabic (RTL) and then fully mirrored horizontally for English (`mirror_rect`) — cards, buttons, indicators and hit areas — with the appropriate text alignment per direction (`DT_RTLREADING` for Arabic only), and the PIN dialog aligns left in English while keeping its button order.
- **Terminal:** `agent/src/terminal.rs` — `TerminalManager` manages one persistent session per shell (PowerShell and CMD are independent); each session has a worker thread that owns the shell process, and HTTP handlers only touch shared state (send command / read output delta / cancel). The shell runs windowless (`CREATE_NO_WINDOW`):
  - **CMD:** `cmd.exe /D /Q /K "@echo off"` with an empty `PROMPT=`; the command is sent followed by `echo __PCREMOTE_END_<pid>_<seq>__:%ERRORLEVEL%` as an end marker, and output (stdout + stderr) is read incrementally with the marker itself stripped.
  - **PowerShell:** `powershell.exe -NoLogo -NoProfile -NoExit -ExecutionPolicy Bypass -EncodedCommand …` loops reading base64 JSON lines from stdin carrying the command and marker, executes via `[scriptblock]::Create` (so multi-line commands, functions, `$LASTEXITCODE` and pipelines work), switches encoding to UTF-8 for Arabic, captures non-terminating errors via `2>&1` and terminating ones via `catch` with `ERR:`, then prints the marker + exit code.
  - **Limits and safety:** command up to 8000 chars, output up to 200 KB (the rest is truncated with `truncated: true`), run time 120 seconds (then `taskkill /F /T /PID` + process close and `timed_out: true`), cancellation kills the whole tree (`cancelled: true`) and the next session starts fresh. `Drop` closes all shells.
  - **API** (all require the `X-Auth-Token` header like the rest of REST):

    | Endpoint | Request | Response |
    |---|---|---|
    | `POST /api/terminal/exec` | `{"shell": "powershell" \| "cmd", "command": "..."}` | `{"ok": true, "shell", "running": true, "dry_run": false}` — or 409 if the shell is busy with a previous command, 422 on validation, 503 if the shell is unavailable |
    | `GET /api/terminal/poll?shell=cmd&offset=0` | `offset` = byte offset in the current command's output | `{"shell", "output", "next", "running", "alive", "truncated", "exit_code", "timed_out", "cancelled", "message", "dry_run"}` — if `offset` is past the end, it returns empty output with `next` at the end |
    | `POST /api/terminal/cancel` | `{"shell": "..."}` | `{"ok": true, "shell", "cancelled": true \| false, "dry_run": false}` (`cancelled: false` when no command is running) |

  - **Validation:** unknown/missing shell → 422 `shell must be 'powershell' or 'cmd'`, non-string command → 422 `command must be a string`, empty command → 422 `command must not be empty`, longer than 8000 → 422, bad JSON → 422 `Invalid JSON body`, non-integer or negative `offset` → 422 `offset must be a non-negative integer`, busy shell → 409 `"<Shell> is still running a command"`.
  - **Dry-run:** exec returns 200 `{"ok": true, "shell", "running": false, "dry_run": true, "message": "Dry-run mode: the command was not executed."}`, poll returns an empty state with `dry_run: true`, and cancel returns `cancelled: false, dry_run: true` — and no shell process is spawned. Validation (422) and auth (401) still work as usual.
- ZIP contents: `pc-remote-agent.exe` + `run_agent.bat` + `README.md` (this file).

### App (Android)

Requirements: JDK 17 or newer + Android SDK (Platform 36 and Build-Tools). The project uses the Gradle Wrapper (no separate Gradle install).

```
cd android
gradlew.bat assembleRelease
```

- Output: `android\app\build\outputs\apk\release\app-release.apk` (about 456 KB - 466,970 bytes) — copy it to `dist\PC-Remote.apk`.
- If your SDK isn't in the default location, edit `android\local.properties` (`sdk.dir=...`).
- The app is intentionally lightweight: **Kotlin + XML Views** with no AndroidX/Compose/Material; the only external library is OkHttp 4.12 (JSON via the platform `org.json`).
- The Release build (versionName **1.1.0** / versionCode 3) is minified with R8 and stripped of unused resources, and signed with the debug key so it installs right over any older version. For Google Play or wide distribution, create your own keystore and update `signingConfig` in `android/app/build.gradle.kts`.
- Permissions: `INTERNET` only. Cleartext traffic is allowed for LAN HTTP.
- **Fonts:** `res/font/cairo_{regular,semibold,bold,extrabold}.ttf` and `jbmono_{regular,bold}.ttf` — subsets of Cairo and JetBrains Mono (SIL Open Font License; texts in `android/licenses/`); Cairo covers Arabic + Latin and digits, JetBrains Mono covers Latin/digits/symbols. R8/Resource Shrinker removes unused fonts (e.g. ExtraBold) from the final APK.
- **Design:** all colors in `res/values/colors.xml`, styles in `res/values/styles.xml`, backgrounds and line icons in `res/drawable/`, and the custom modals in `res/layout/dialog_{settings,language,confirm,keyboard}.xml`; the login screen lives in `activity_main.xml` and the tabs in `view_*.xml`.
- **Bilingual (English / Arabic):** all strings live in `res/values/strings.xml` (English — default) and `res/values-ar/strings.xml` (Arabic) with identical keys (207 strings each); all layouts reference `@string/...` and use locale layout direction, and code reads strings via `getString(...)` (even `Fmt.uptime` takes resources now). The choice (`system` / `ar` / `en`) is saved in SharedPreferences under `language_mode`; `Lang.wrap` in `MainActivity.attachBaseContext` applies the app language before any view is built, and `recreate()` rebuilds the screen immediately on change. Default `system` = phone language (Arabic → `ar`, otherwise → `en`).

### Tests

**Agent (58 tests):**
```
cd agent
cargo test
```

**App (JVM, no phone needed):**
```
cd android
gradlew.bat testDebugUnitTest
```
- 7 logic tests (number/uptime formatting in English and Arabic, address normalization, WebSocket URL building, temperature formatting, parsing agent responses including the new optional hardware telemetry fields `cpu_name`/`gpu_name`/`gpu_percent`/`gpu_memory_used`/`gpu_memory_total`/`cpu_temp_c`/`gpu_temp_c`/`gpu_hotspot_c` and handling their absence with an older agent, parsing terminal `exec`/`poll` responses, language resolution from the saved preference/system locale and switching, and matching keys/placeholders between `values/strings.xml` and `values-ar/strings.xml` plus verifying every `@string/` used in layouts exists).
- 2 real integration tests (optional) that run when a live agent URL is configured:
  ```
  agent\target\release\pc-remote-agent.exe --host 127.0.0.1 --port 18765 --pin 123456 --dry-run --config "%TEMP%\pcremote_test.json"
  ```
  ```
  $env:PC_REMOTE_TEST_URL='http://127.0.0.1:18765'
  $env:PC_REMOTE_TEST_PIN='123456'
  gradlew.bat testDebugUnitTest
  ```
  - **`liveAgentRoundTrip` (against a `--dry-run` agent):** login (wrong and correct PIN) → stats → disks → processes (sort/search/protection) → dry-run power command → protected PID kill rejected (403) → fake token rejected (401 and WebSocket 4401) → real screen stream (JPEG frames) and control commands → clean close with code 1000 → dry-run terminal commands (exec/poll/cancel) and unknown shell rejected (422).
  - **`liveTerminalRoundTrip` (works against both `--dry-run` and a real agent):** fake token rejected (401) on all three routes, unknown shell and empty command rejected (422) → in dry-run mode it verifies the command isn't executed; against a real agent: a CMD command with live output until completion → state persists between commands (`set` then `echo %VAR%` = 42) → a second command on a busy shell rejected (409) → cancelling a long command (`cancel`) → a fresh clean CMD session after cancel → a PowerShell command with Arabic (`Write-Output 'مرحبا'`). To try it on a real agent, run the agent without `--dry-run` on another port (e.g. 18766) and point `PC_REMOTE_TEST_URL` at it — this test never touches the screen, power or anything else.

**Legacy Python version (reference, 33 tests):**
```
cd server
.venv\Scripts\python.exe -m pytest -q
```

---

## 9) Test status and notes

- ✅ **Rust agent (new GUI + hardware telemetry + temperatures):** **58 unit tests** pass, and **141 live protocol checks** pass against the final installed exe (REST, auth, login and 429, stats including the new hardware and temperature fields, disks, processes/sort/search/protection, dry-run kills, dry-run power, WebSocket and 4401 token rejection, 1280×720 @ ~10 fps streaming, control commands and clean close, terminal routes rejecting missing tokens + dry-run terminal checks), plus **42 CLI/compatibility checks** (welcome banner, automatic PIN, errors, and reading an `agent_config.json` written by the Python version along with its token). All of these ran on the final exe after the terminal, bilingual support and telemetry were added.
- ✅ **Live hardware telemetry check on the installed agent (after reinstall):** `/api/system` returned `cpu_name: "AMD Ryzen 5 5500"`, `gpu_name: "AMD Radeon RX 6800"`, `gpu_percent: 19.2`, `gpu_memory_used: 3,160,342,528` (~2.94 GiB), `gpu_memory_total: 17,163,091,968` (~15.98 GiB), `gpu_temp_c: 44.0`, `gpu_hotspot_c: 47.0`, and `cpu_temp_c: null` (this Ryzen 5 5500 desktop exposes neither ACPI thermal zones nor an APU sensor), with 12 threads / 6 physical cores / 3593 MHz, 79.5% memory, 3 NTFS drives (C:, D:, H:) and 150 processes — and the app displays these cards with no fake values (the GPU pill + hotspot show, the CPU pill is hidden, and no battery on a desktop PC shows "—" and hides the chip).
- ✅ **Terminal — live test against the final agent without `--dry-run` (846 checks pass):** token rejection on all three routes and PIN rotation (old token → 401, new token works), input validation (bad JSON, wrong shell, missing/empty/over-8000-char command, negative or non-numeric `offset`), **CMD:** command echo, persistent variables and `cd` between commands, UTF-8 Arabic, internal command exit code (`exit /b 7` → 7), `exit`/`exit /b` closing the session and a fresh session afterwards, stderr errors (code 9009) and output continuing after an error, **PowerShell:** variables, functions and `Set-Location` between commands, Arabic, one-line `if`, `Write-Host -NoNewline` (partial output), native exit code 4 with stderr, cmdlet errors (error text in output, session alive), `throw` (`ERR:`) and syntax errors without killing the session, pipelines, real partial streaming during execution (lines arriving one by one), `exit` closing the session and a fresh session afterwards, **busy and cancel:** second command on a busy shell → 409, CMD working independently of a busy PowerShell, slow PowerShell command finishing normally, cancelling PowerShell mid-stream (output so far kept + `cancelled: true` + `alive: false` + no `exit_code`), cancel with nothing running → `cancelled: false`, cancelling CMD, a fresh clean session after cancel, and no orphan `cmd.exe`/`powershell.exe` processes left after closing the agent.
- ✅ **GUI tested for real on the desktop** (screenshots + Win32 messages): the main window renders as designed (PIN, address, stream-quality and status cards), the **Copy** button really copies the PIN and address to the clipboard and shows "Copied", **Change PIN** opens the small dialog with a ready random code, saving writes the new hash to `agent_config.json` (login with the old PIN → 401, new PIN → 200, and the new code was copied automatically), the "Phone connected — streaming" status appeared with a real WebSocket connection, and closing asks for confirmation and then stops the agent and closes the port. CLI mode (redirected stdout and a real console) and the firewall rule were also verified.
- ✅ **Agent language tested for real (on English Windows):** the window opened in **English by default** with no configuration (title "PC Remote", "Agent running" badge, "العربية" button in the header, all cards/buttons mirrored LTR: Copy and Change PIN on the right, URL on the left, quality/width/FPS columns in order, addresses fully visible). Clicking "العربية" flipped the whole window to Arabic RTL (the original layout) and wrote `"lang": "ar"` to `agent_config.json`; after closing and restarting with the same file it opened in **Arabic** right away (the PIN was hidden, showing the yellow "PIN hidden — click «Change PIN» to get a new code" note). Clicking "English" switched it back and wrote `"lang": "en"`. The Change PIN dialog opened in English ("Change pairing PIN", left-aligned: Random / Cancel / Save & change), and entering an invalid PIN ("12ab") showed the red "PIN must be 4 to 12 digits (numbers only)" message while keeping the dialog open; switching to Arabic opened the dialog as "تغيير كود الربط (PIN)" right-aligned with the Arabic error "PIN لازم يكون من 4 لـ 12 رقم (أرقام فقط)". (Screenshots: `lang_en_default.png`, `lang_ar_after_click.png`, `lang_ar_restart.png`, `lang_en_dialog.png`, `lang_en_dialog_invalid.png`, `lang_ar_dialog_invalid.png`.)
- ✅ **"Stream quality" card (live test during an active WebSocket stream):** tapping −/+ changed values and saved them to `agent_config.json` immediately: quality 60→40 changed the average JPEG quantization table from 46.1 to 72.1 and frame size from ~66 KB to ~35 KB; FPS 10→5→7→10 measured 9.3→4.9→6.4→8.6 fps (7 and 10 were at width 1600, where frame encoding itself caps the rate a little); max width 1280→1024→1600→1280 changed subsequent frame dimensions (1280×720 → 1024×576 → 1600×900 → 1280×720). When the config file was made read-only, a red "Could not save settings" message appeared, the old values stayed, and no `.tmp` file was left behind; after removing the protection the save succeeded and defaults were restored (1280/60/10).
- ⚠️ **GUI was tested on a 1920×1080 screen at 100% DPI** — HiDPI support exists (it scales with display settings) but wasn't tested on a 4K monitor or 150% scaling.
- ✅ **App (new Obsidian design):** Release build succeeds (R8 + Lint, version **1.1.0** / versionCode 3, 466,970 bytes ≈ 456 KB, including ~303 KB of Cairo + JetBrains Mono fonts; the APK contains 207 Arabic strings + 207 English strings + 33 line SVG icons), 7 logic tests pass (including language/translation tests, temperature formatting and parsing the new optional hardware fields), and the live integration tests pass against the final exe: `liveAgentRoundTrip` against a `--dry-run` agent, and `liveTerminalRoundTrip` against both a `--dry-run` agent and a real agent (CMD, PowerShell, cancel, fresh session).
- ✅ **Launch-crash fix:** the cause was `MainActivity.onCreate` calling `setupEdgeToEdge()` (which touches `root`) before `bindViews()`, throwing `UninitializedPropertyAccessException` before the UI was laid out. The order was changed to `bindViews()` then `setupEdgeToEdge()`.
- ⚠️ **No real-device or emulator test** (no phone or emulator was available at build time), so the whole new design (login cards, header, tabs, Home/Processes/Disks/Remote/Terminal screens, sheet and modals, pill toast, colors and gradient bars, Cairo / JetBrains Mono fonts) is verified by code review, the build and unit tests (bilingual string parity, `@string/` references and resources), but **how the screens actually look on a phone** (font sizes, corners, the GPU card and the new temperature pills on a real machine, gestures) needs a hands-on check after installing the APK. Same for switching the language and RTL/LTR layout.
- ⚠️ **Terminal page in the app:** its logic (send, 250 ms polling, cancelling from the new Stop button or the Send button, switching between PowerShell and CMD and saving the choice, retrying after network drops) is built and verified by review, the APK build and live API tests on the PC, but the page's look and feel (typing on the keyboard, Send/Stop button, scrolling, the new Stop button) **still needs a hands-on test on a phone**.
- ⚠️ **Real input and real power actions** (moving the mouse, typing, killing real programs, shutting down/locking the PC) are not executed during automated tests so we don't disturb the PC; they're covered by unit tests (including real clipboard read/write and killing a real test process) and `--dry-run` mode.

### Known limitations

- Input and power control work on **Windows** only.
- Only the **primary monitor** is streamed (no multi-monitor selection), and the lock screen is not streamed.
- Screen streaming is JPEG with no audio (not video with sound).
- Screen capture uses GDI: on 4K displays FPS may drop; lower **max width** or **FPS** from the "Stream quality" card in the agent window (or via `--max-width` / `--fps` in CLI mode).
- Lock screen / shutdown / killing system processes may require running the agent as administrator.
- No Wake-on-LAN (the PC must be awake and the agent running).
- **Terminal:** commands that wait for stdin (`set /p`, `Read-Host`, `more`…) hang until the 120-second timeout and are then killed — use non-interactive forms.
- **Terminal:** commands run with the agent's own privileges (not Administrator unless you run the agent as administrator). Output is capped at 200 KB, commands at 120 seconds and 8000 characters.
- **Temperature sensors depend on the hardware and driver:** GPU temperatures need an AMD Radeon driver exposing `atiadlxx.dll` (other GPUs have no pill for now); CPU temperature needs firmware ACPI thermal zones visible through Windows PDH or an AMD APU sensor — many AMD Ryzen desktops expose neither to normal user-mode apps, so the CPU card shows no pill there (never a fake number).
- **The agent is not a Windows service:** it stops when you close its window. To start it with Windows, create a shortcut to `run_agent.bat` in the Startup folder or use Task Scheduler.

---

## 10) Project structure

```
agent/
├─ Cargo.toml
└─ src/
   ├─ main.rs         ← CLI/GUI mode + banner + server startup
   ├─ gui.rs          ← agent window (Win32/GDI) + Change PIN dialog + stream quality card
   ├─ config.rs       ← settings + PIN/token hashes (Python-compatible)
   ├─ security.rs     ← login rate limiting (5 attempts / 30 seconds)
   ├─ server.rs       ← REST and WebSocket routes (axum)
   ├─ system_ops.rs   ← stats (including CPU name, GPU/VRAM and CPU thermal zones), disks, processes, power (Win32)
   ├─ temps.rs        ← optional temperatures (AMD ADL GPU edge/hotspot + APU sensor; PDH thermal zones fallback)
   ├─ input.rs        ← control-command validation + mouse/keyboard/clipboard
   ├─ screen.rs       ← screen capture (GDI) + downscale + JPEG
   └─ terminal.rs     ← persistent PowerShell and CMD sessions (exec / poll / cancel + cancellation, timeout and output limits)

server/               ← legacy version (Python + FastAPI) — reference only
├─ run_agent.bat
├─ requirements.txt
├─ pc_remote_agent/
└─ tests/

android/app/src/main/java/com/pcremote/app/
├─ MainActivity.kt      ← screens, tabs, connection + terminal page + custom modals and pill toast
├─ ApiClient.kt         ← REST via OkHttp (including terminal routes)
├─ RemoteSession.kt     ← WebSocket + JPEG frame decoding with buffer reuse
├─ RemoteScreenView.kt  ← screen view + gestures (rounded corners and linear loading state)
├─ ProcessAdapter.kt    ← process cards (name / PID / user / usage / memory + protection badge)
├─ Lang.kt              ← app language selection (system / Arabic / English) and Context wrapping
├─ Models.kt / Format.kt
android/app/src/main/res/
├─ values/colors.xml    ← Obsidian design tokens
├─ values/styles.xml    ← shared styles
├─ values/strings.xml + values-ar/strings.xml ← 207 strings per language
├─ font/                ← Cairo (4 weights) + JetBrains Mono (2 weights) — OFL
├─ drawable/            ← 33 line SVG icons + card/button/gradient-bar backgrounds
└─ layout/              ← activity_main + view_dashboard/processes/disks/remote/terminal + items + dialog_{settings,language,confirm,keyboard}
android/licenses/       ← OFL-Cairo.txt + OFL-JetBrainsMono.txt
```

> The Terminal page layout is `android/app/src/main/res/layout/view_terminal.xml`, the other tabs are in `view_dashboard.xml` / `view_processes.xml` / `view_disks.xml` / `view_remote.xml`, all injected into `activity_main.xml`, and the custom modals are in `dialog_settings.xml` / `dialog_language.xml` / `dialog_confirm.xml` / `dialog_keyboard.xml`. The PowerShell/CMD choice is saved in SharedPreferences under `terminal_shell`. All app strings live in `res/values/strings.xml` (English — default) and `res/values-ar/strings.xml` (Arabic), referenced from layouts via `@string/...`; the app language is stored in SharedPreferences under `language_mode` (`system` / `ar` / `en`).

## 11) Agent for another PC

Copy `dist\PC-Remote-Agent.zip` to the other PC, extract it anywhere, and double-click `run_agent.bat` — no Python, internet or installation needed. First run generates a new PIN and saves it (as a hash) in `agent_config.json` next to the exe. Want the same PIN as another machine? Copy that machine's `agent_config.json` next to the new exe. The ZIP also contains this `README.md`.
