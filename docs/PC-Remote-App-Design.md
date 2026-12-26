# PC Remote — Android App Visual Design Source (single-file snapshot)

> **What this file is:** a complete, self-contained snapshot of the **visual design code** of the PC Remote Android app, version **1.2.0** (versionCode 4), prepared so it can be handed to an AI or designer to study the UI and produce mockups/screenshots or a redesign.
>
> **What is inside:** design brief and tokens + design maps for every screen/state + the full XML source of every layout, drawable (shapes and line-art icons), color token, style, English/Arabic string table, and the manifest. All XML is copied verbatim from the app; nothing is minified.
>
> **What is NOT inside (on purpose):** Kotlin business logic and networking, compiled fonts (`.ttf`), and the compiled APK. The full project (including Kotlin) is public at https://github.com/kremm3lm/pc-remote (folder `android/app/src/main/`). The installable APK is at https://github.com/kremm3lm/pc-remote/releases/download/v1.2.0/PC-Remote.apk.
>
> **Snapshot facts:** `12` layout files, `78` drawable XML files (`33` vector line icons + `45` shape/ripple/selector/progress resources), `218` English strings and `218` Arabic strings (identical keys), `6` bundled font files, `3` value resource files.

---

## 1) Design brief (read this first)

### Product
- **PC Remote** lets an Android phone control a Windows PC on the same Wi-Fi network: view live system stats, browse/kill processes, inspect disks, stream and control the PC screen, run persistent PowerShell/CMD commands, and trigger power actions. A separate Rust agent runs on the PC.
- **Online mode (new in 1.2.0):** the login screen also offers a **Telegram bot** path for remote control away from home. The shared bot (no token or paid server in the app) relays an allow-listed set of commands (status, processes, disks, screenshot, terminal, protected kill/power confirmations) to the PC agent over an outbound WebSocket; live screen streaming stays Local-only. The UI itself adds no new tab — it is an extra card on the login screen.
- **Aesthetic name used in the project:** **Obsidian + Cairo / JetBrains Mono** — a polished dark "black-navy obsidian" interface with cyan/emerald ambient glows and accents, rounded cards with hairline borders, tinted translucent pill buttons, gradient progress bars, and consistent line-art icons (no emoji in the UI).
- **Platform:** Android 8.0+ (minSdk 26), target/compile SDK 36. Kotlin + classic Android **XML Views** only — **no Jetpack Compose, no AndroidX, no Material Components, no ConstraintLayout**. Only runtime dependency: OkHttp 4.12.0. JSON via platform `org.json`.
- **Languages:** English and Arabic, both first-class. The whole app is mirrored (`values/strings.xml` and `values-ar/strings.xml`, identical keys) and Android's `layoutDirection="locale"` flips the layout automatically to **RTL in Arabic**. Numerals, addresses, terminal output, and code stay **LTR** (JetBrains Mono) even in Arabic mode. Default language follows the phone; the user can switch to English or Arabic from Settings or the login chip. The app uses a single Activity and custom in-layout overlays/modals (no `AlertDialog`, no system Toast — a custom pill toast).

### Visual foundations
- **Canvas:** solid `#05070B` with two very soft radial glows via `bg_app.xml`: cyan top-right (`#22D3EE` at low alpha, radius 340dp) and emerald bottom-left (`#10B981`, radius 320dp). All screens sit on this same root background; the five tab views are swapped inside a content container between a fixed header and bottom nav.
- **Cards:** `#131A26` surface, 1dp `#1F2A3C` hairline, **16dp** corners (`bg_card.xml`). "Soft" inset sub-panels use `#0E141F` and 12dp corners (`bg_card_soft.xml`).
- **Header / bottom nav:** 56dp header and nav bars in `#0E141F` with a 1dp `#1F2A3C` hairline on the inner edge. No elevation shadows on cards/buttons; depth comes from color steps and 1dp strokes (only the floating toast pill uses 8dp elevation).
- **Inputs:** `#0B0F17` fill, 14dp corners, 1dp `#1F2A3C` stroke; focused state is a 1.5dp cyan `#22D3EE` border. Inputs for addresses/commands/keys are forced LTR in mono.
- **Buttons:** 14dp corners. Primary = horizontal gradient `#22D3EE` → `#38BDF8` with dark ink `#04141B`; neutral = `#1A2436` with hairline; power actions use 4 tinted translucent styles: neutral (grey-blue), sky (cyan-blue), warning (amber), danger (rose). Chip/pill buttons = 100dp radius.
- **Modals:** overlays live inside the root FrameLayout (above the app), with a dim scrim and a card/sheet. Settings = bottom sheet, top corners 24dp; language/confirm/keyboard = centered cards, 20dp corners. Confirm dialogs use an amber warning icon and rose action button. The custom pill toast fades in above content.
- **Progress bars:** 8dp tall, 4dp radius, track `#1F2A3C`, gradient fill; color depends on value/meaning: cyan is the baseline for CPU/GPU usage, emerald for RAM/storage, amber at ≥65%, rose at ≥85%. Available drawables: `progress_bar` and `progress_cyan` (identical cyan), `progress_emerald`, `progress_amber`, `progress_rose`.
- **Temperature pills (new in 1.1.0):** small rounded tinted pill beside the CPU or GPU card label: thermometer line icon + `NN°C` in JetBrains Mono Bold (~11.5sp). Colors: emerald (CPU) / cyan (GPU) below 70°C, amber from 70°C, rose from 85°C. Hidden entirely when the agent reports no sensor. GPU sub-line appends `Hotspot NN°C` after VRAM info when reported.
- **Shape language:** chips/pills fully rounded; cards 16dp; sheets 24dp top; dialogs 20dp; icon tiles (logo 86dp tile, 22dp corners) use cyan→sky gradient.
- **Spacing:** tab content horizontal padding is typically 14dp (login 22dp); cards 12–20dp internal padding; section gaps 8–18dp. Primary action buttons are 46–52dp tall; remote keycaps are 38dp tall; connection pill is 32dp tall.

### Typography
- **Cairo** (Arabic + Latin, OFL) for all UI labels, headings, body, and buttons: `cairo_regular`, `cairo_semibold`, `cairo_bold`, `cairo_extrabold` (ExtraBold may be removed by resource shrinking if unused in the final APK, but is in `res/font/`).
- **JetBrains Mono** (OFL) for numbers, stats, hostnames, IP addresses, commands, terminal, code and badges: `jbmono_regular`, `jbmono_bold`.
- **Scale observed in the XML (use these as the source of truth):** login wordmark 27sp Cairo Bold; login card title 16sp Cairo Bold; disks page title 19sp Cairo Bold; dialog titles 16–17sp Cairo Bold; card/model names 13–15sp Cairo Bold; big metric numbers (`dashCpu`, `dashGpu`, `dashRam`) 24sp JetBrains Mono Bold; disk percent 20sp mono bold; device hostname 18sp mono bold; body/input text 13–15sp; button labels 12–16sp Cairo Bold (primary CTA 14–16sp); secondary/meta 11.5–13.5sp; small labels 10–11.5sp; terminal 12–13sp mono; version badge 11sp mono bold. Always set Cairo or JetBrains Mono explicitly — never leave default Roboto on designed UI.
- **Font files are bundled** (`res/font/*.ttf`, 6 files, subsets to keep the APK small). Licenses: `android/licenses/OFL-Cairo.txt`, `android/licenses/OFL-JetBrainsMono.txt`. Exact fonts are NOT embedded in this markdown as binary; an AI rendering mockups should use Cairo + JetBrains Mono from Google Fonts.

### Iconography
- `33` single-color line-art vector icons (stroke-based, 24dp viewBox, cyan-tinted or colored via `android:tint`/`imageTintList`), e.g. `ic_monitor`, `ic_cpu`, `ic_gpu`, `ic_memory`, `ic_disks`, `ic_terminal`, `ic_mouse`, `ic_keyboard`, `ic_power`, `ic_restart`, `ic_lock`, `ic_settings`, `ic_language`, `ic_thermo`, etc. `ic_launcher.xml` is the app icon. Full paths are in Part D.
- No emoji icons in layouts; all symbols are vector drawables (the only place emoji-like symbols might appear is user-visible system/agent data, not design chrome).

### Color tokens (also in Part B.1)
| Role | Token | Hex |
|---|---|---|
| Page background | `bg` | `#05070B` |
| Deep (terminal/screen/inputs) | `bg_deep`, `input_bg` | `#06090F`, `#0B0F17` |
| Card surface | `surface` | `#131A26` |
| Raised / chip surface | `surface_variant` | `#1A2436` |
| Header / nav / sub-panels | `header_bg` / `nav_bg` / `subbox_bg` | `#0E141F` |
| Hairline stroke | `stroke` / `stroke_soft` | `#1F2A3C` / `#18212F` |
| Primary cyan | `primary` | `#22D3EE` |
| Sky | `cyan` | `#38BDF8` |
| Emerald | `emerald` / `emerald_bright` | `#10B981` / `#34D399` |
| Amber warning | `warning` | `#F59E0B` |
| Rose danger | `danger` | `#EF4444` |
| Text primary / secondary / muted | `text_primary` / `text_secondary` / `text_muted` | `#F1F5F9` / `#94A3B8` / `#64748B` |

---

## 2) Screen-by-screen design map

The single Activity (`MainActivity`, layout `activity_main.xml`) hosts:
1. **Login screen** (`loginScroll`) — shown when there is no active session.
2. **Main shell** (`mainRoot`) — fixed top header + `contentContainer` (one of five tab views or the login handled separately) + fixed 5-tab bottom navigation bar (`bottomNav`).
3. **Overlays** — settings bottom sheet, language dialog, confirm dialog, keyboard dialog, and pill toast, all inside the root `overlayRoot` layer and hidden by default.

Default runtime state (before data loads): login hidden, main shell shown after auto-login or hidden on logout; overlay scrims/cards `gone`; dashboard values use `"—"` placeholders; GPU card is hidden until GPU data exists; temperature pills are hidden until reported; the process list shows its loading/empty state as appropriate.

### 2.1 Login screen — `res/layout/activity_main.xml` (`loginScroll`)
- Full-screen scroll on the Obsidian glows. Top-right small language chip (`loginLang`, language icon + other language name).
- Centered **86dp rounded-square logo tile** (cyan→sky gradient, 22dp corners) with a dark monitor line icon, wordmark **"PC Remote"** (27sp Cairo Bold) with a small mono **version badge chip** (`v1.2.0`) and a one-line tagline underneath ("Your PC in your pocket").
- **Section label "Local network (same Wi-Fi)"** (`login_section_local`, Cairo Bold 13sp primary cyan, 24dp top margin) above the Local card.
- A 16dp-rounded card (20dp padding) containing: card title "Connect to your PC"; field label + **address input** (mono, LTR, placeholder `http://192.168.1.10:8765`, focus cyan); field label + **PIN input** (mono bold, LTR, 18sp, `••••` hint, 12-digit max, letter spacing 0.18) with a **42dp eye icon button** inside the end of the field to show/hide digits; a hidden rose inline error line (`loginError`, 12.5sp); a full-width **52dp primary gradient Connect button** (`loginBtn`, 16sp Cairo Bold, arrow-forward icon at the end); below the button a **checkbox** "Remember this PC" (checked by default, cyan button tint); and a small centered indeterminate spinner (`loginProgress`, hidden by default) below it for the connecting state.
- **Section label "Online (Telegram bot)"** (`login_section_online`, same style, 18dp top margin) above the **Online card** (`loginOnlineCard`, `bg_card`, 20dp padding, 8dp top margin):
  - Card title "Control your PC from anywhere" (16sp Cairo Bold) + muted description: no port forwarding or VPN; start the agent on the PC, open the bot and send the pairing code from the agent window (13sp, 2–3 lines).
  - Label "Pairing code from the agent window (optional)" (12sp secondary) + centered **8-digit numeric input** (`loginOnlineCode`, `bg_input`, JetBrains Mono Bold 18sp, LTR, hint `12345678`, letterSpacing 0.14). Hidden/empty by default.
  - Hidden rose inline error line (`loginOnlineError`, 12.5sp) for invalid (not 8 digits) or "could not open Telegram" states.
  - Full-width **50dp primary gradient button** "Open the Telegram bot" (`loginOpenBot`, 15sp Cairo Bold, dark ink). Tapping with an empty code opens `https://t.me/<bot username>`; with a valid 8-digit code it opens `https://t.me/<bot username>?start=<code>`. The bot opens on the phone (Telegram app or browser) and the rest of the flow lives in Telegram.
  - Muted footnote (11.5sp, line spacing 2dp): the bot works on any network and the PC needs internet; for live screen control use Local network on the same Wi-Fi.
  - The bot username comes from `online_bot_username` in strings (shared by both languages); the card has no spinner, the error line is the only inline state besides the button itself. In Arabic the whole card mirrors to RTL like the local card, while the numeric code input stays LTR.
- Below the cards: a small emerald **shield** icon + muted 11.5sp security line ("PIN hashed with SHA-256 • locked for 30 seconds after 5 wrong attempts") and a mono 10.5sp footer line ("Rust Agent • Android 8+ • ~460 KB APK"). The separate login help text is in strings; all labels come from strings (both English and Arabic).
- States to mock: Local card empty default, keyboard-focused field (cyan input outline), loading (Connect button disabled with the text "Connecting…", plus a small centered cyan spinner `loginProgress` below it), error message in rose under the PIN field; Online card default (empty code), code typed, invalid-code error, "could not open Telegram" error, and optional dark keyboard.

### 2.2 Main shell — header + tabs + bottom nav
- **Header** (56dp tall, `bg_header`, 14dp start / 8dp end padding): a tappable 32dp **connection pill** (`bg_pill`) with an 8dp status dot (`statusDot`) + 12sp Cairo Bold label. Three runtime states: **Online** = emerald dot (`bg_dot_online`, `emerald_bright`) + cyan (`primary`) label "Online"; **Connecting** = amber dot (`bg_dot_idle`, `warning`) + secondary grey label "Connecting…"; **Offline** = rose dot (`bg_dot_offline`, `danger`) + rose label "Offline" (note: the offline dot is **red/rose**, not grey). Next comes **hostname** (`topHostname`, 14sp JetBrains Mono Bold, forced LTR, 1 line, weight 1); at the end a **40dp ghost settings gear** button (`ic_settings`, tint secondary, 9dp padding). Tapping the pill refreshes data immediately.
- **Bottom navigation** (`bg_bottom_nav`, 64dp tall, 4dp side padding): 5 equal tabs with borderless ripple, each a 23dp line icon above a small label: **Home** (`ic_home`/`tab_home`), **Processes** (`ic_list`), **Disks** (`ic_disks`), **Remote** (`ic_monitor`), **Terminal** (`ic_terminal`). Selected tab: icon and label in cyan `primary`, label switches to **Cairo Bold** (from Cairo Regular). Unselected: both in `text_secondary`. There is no extra underline/indicator in the bottom bar.
- Content (`contentContainer`, weight 1) sits between header and nav on the shared Obsidian glow background and includes all five tab layouts (`view_dashboard`, `view_processes`, `view_disks`, `view_remote`, `view_terminal`), all `visibility="gone"` by default except the selected tab at runtime. Overlays (`overlayRoot` + `toastPill`) are siblings above them at the root level.

### 2.3 Home / Dashboard — `res/layout/view_dashboard.xml`
- Vertical scroll on the Obsidian glow, 14dp horizontal padding, 26dp bottom padding. Cards are stacked with 12dp gaps, all using `bg_card` (16dp padding).
- **Device card:** header row with a 42dp cyan circle (`bg_circle_cyan`) containing a monitor icon, a middle block with hostname (`dashHostname`, 18sp JetBrains Mono Bold, forced LTR, ellipsized) and OS line (`dashOs`, 12.5sp secondary), and a battery chip on the end (`dashBatteryChip`, emerald pill, mono bold 12sp; hidden when there is no battery — e.g. a desktop PC). Below are **three soft sub-boxes** in a row (`bg_card_soft`, 10dp padding): **Uptime**, **User**, **Battery**, each with a 10.5sp muted label and a 12sp Cairo Bold value.
- **CPU card:** header row with a 38dp emerald-tinted circle + CPU icon, middle block with small "CPU" label (12sp secondary) and a **temperature pill right after the label** (`dashCpuTempChip`: `bg_chip_emerald`, 12dp thermometer icon + `NN°C` in mono bold 11.5sp; hidden by default until a sensor is reported), then the CPU model below (`dashCpuModel`, 13sp Cairo Bold, 1 line); at the end a big mono usage value (`dashCpu`, 24sp JetBrains Mono Bold, e.g. `8.7%`). Under the row: an 8dp progress bar (`dashCpuBar`, cyan baseline, 12dp top margin) and a muted 11.5sp sub-line `dashCpuSub` (e.g. `6 cores • 12 threads • 3.59 GHz`).
- **GPU card** (`dashGpuCard`, `visibility="gone"` by default; shown only when at least one of GPU name, usage or temperature is reported): identical geometry to CPU but with a **sky/cyan** circle + GPU icon, "GPU" label, **sky temperature pill** (`dashGpuTempChip`, `bg_chip_sky`, cyan text/icon), GPU model, big mono usage, 8dp bar (`dashGpuBar`, cyan baseline), and sub-line `dashGpuSub` (e.g. `VRAM 2.94 GiB of 15.98 GiB • Hotspot 47°C`; separator `" • "`; hotspot part only when reported).
- **RAM card:** 38dp cyan circle + memory icon, "Memory" label and big mono percentage (`dashRam`, 24sp), 8dp bar (`dashRamBar`, emerald baseline), muted sub-line `dashRamSub` (e.g. `12.3 GiB of 23.9 GiB`).
- **Power controls section:** heading "Power buttons" (15sp Cairo Bold) + hint line "Pick an action - we will ask for confirmation first." (11.5sp muted). A **2×2 grid** of tinted buttons (13dp padding, 14dp corners): **Shut down** (rose danger tint, `bg_power_danger`, power icon), **Restart** (amber warning tint, `bg_power_warning`, restart icon), **Lock screen** (sky tint, `bg_power_sky`, lock icon), **Cancel scheduled** (neutral, `bg_power_neutral`, cancel icon). Every button opens the confirm dialog before acting.
- States to mock: realistic desktop data with no battery chip/battery value `—`, GPU pill `44°C` + hotspot `47°C`; CPU pill hidden when `cpu_temp_c` is null, or an optional variant with e.g. `58°C` emerald CPU pill and `76°C` amber / `88°C` rose warnings to show the temperature color states.

### 2.4 Processes — `res/layout/view_processes.xml` + `item_process.xml`
- The tab starts directly with a rounded search field (`bg_input`, 18dp search icon, hint "Search by process name or PID").
- Below it a row of three sort chips — **Top CPU / Top RAM / Name** — the selected one uses `bg_chip_selected` with cyan text; the others use neutral `bg_chip` with secondary text. On the end of the row, a muted 11sp count text (e.g. `150 processes` or `12 of 150`).
- Scrollable list (`procList`) of process cards (`item_process.xml`, 8dp vertical gap): each card is `bg_card`, 13dp/11dp/10dp padding. Left block: process name (14sp Cairo Bold, 1 line) + optional amber **Protected** badge (`bg_chip_warning`, lock icon + 10sp text, hidden by default); below, a muted 11sp meta line `PID 1234 • user • CPU 2.5% • 120 MB`. On the right: a compact rose-tinted **Kill** button (`bg_button_surface_danger`, 12sp Cairo Bold, rose text, 56dp min width, 9dp vertical padding); for protected processes this button is replaced by a neutral 38dp square lock button (`procKillLock`, `bg_chip` + lock icon).
- Centered empty state (`procEmpty`: muted 34dp search icon + text) and loading overlay (`procLoading`).
- Mock 5–8 rows: normal apps with varying usage, one protected system process with amber lock badge and lock button, plus filtered-empty variant ("No results for …").

### 2.5 Disks — `res/layout/view_disks.xml` + `item_disk.xml`
- Title "Storage drives" / "Storage drives (N)" at 19sp Cairo Bold; below it a 12sp secondary summary line, e.g. `Total 74.5 GiB • Used 48.2 GiB • Free 26.3 GiB`. Cards are appended into `disksContainer` with 12dp bottom margin.
- Per disk card (`item_disk`, `bg_card`, 16dp padding): header row with a **42dp cyan circle drive-letter tile** (`C:` in 14sp mono bold cyan), middle block with label (15sp Cairo Bold) + optional amber **Removable** chip and filesystem/sub line (11.5sp secondary, e.g. `NTFS`), and a **20sp mono bold percentage** on the end colored emerald below 65%, amber ≥65%, rose ≥85%. Below: 8dp progress bar (emerald baseline, same thresholds) and a **three-column footer** (labels "Used / Free / Total" at 10sp muted, values at 12sp mono bold; left/center/right aligned).
- Empty state card (`disksEmpty`, `bg_card`, 28dp padding, 34dp disks icon + text) for no disks / errors.
- Mock 3 NTFS drives C:, D:, H: with varying utilization to show emerald, amber and rose bars.

### 2.6 Remote — `res/layout/view_remote.xml` + `RemoteScreenView.kt`
- Vertical scroll (14dp horizontal padding, 12dp top, 24dp bottom), starts directly with the **live screen card** (`bg_card`, 12dp padding): header row = 8dp **Live dot** (`remoteLiveDot`) + two-line block with status text (`remoteStatus`, 12sp Cairo Bold, default "Offline") and a mono frame-info line (`remoteFrameInfo`, 10.5sp muted, LTR, e.g. `1280×720 • JPEG`, hidden until frames arrive; updates when dimensions change) + a chip-style **Reconnect** button (`bg_chip`, 11.5sp Cairo Bold, 11×6dp padding). Runtime status states: **"Connecting to the screen stream..."** (secondary grey text, rose dot), **"WebSocket • ~10 FPS"** (cyan `primary` text, emerald dot) when open/first frame, **"Stream lost - retrying..."** (amber `warning` text, amber dot), and **"Offline"** (secondary grey text, rose dot; dot color rule: primary→emerald `bg_dot_online`, warning→amber `bg_dot_idle`, anything else→rose `bg_dot_offline`).
- Under the card header, the **live PC screen** (`remoteScreen`, custom `RemoteScreenView` on a canvas, drawn with **14dp rounded corners**, fill `#06090F`, 1dp `#1F2A3C` border, 10dp top margin; aspect ratio follows the frame, default 16:9 height, minimum 120dp, width-fit with letterboxing). **No-frame placeholder state:** centered monochrome line-art monitor icon (46×30dp, stroke `#334155`) and the text "Waiting for the screen stream..." (12.5sp, `#64748B`); once streaming, the JPEG frame fills the view clipped to the rounded corners.
- Below the card: a full-width rounded **gesture hint pill** (`bg_chip`, 11.5sp secondary, centered, 2dp line spacing, 12×7dp padding), text from `remote_gesture_hint` ("Tap: left • Long press: right • Double-tap: open • Two fingers: scroll").
- **Quick text row** (12dp top margin): rounded dark input (`remoteTextInput`, weight 1, 46dp min height, Cairo Regular 13.5sp, hint "Type text to send to the PC...") + a 46dp primary gradient **Send text** button (13sp Cairo Bold, 14dp horizontal padding).
- **Quick keys card** (`bg_card`, 12dp top margin, 14dp padding): section title "Quick keys" (13.5sp Cairo Bold), then rows of key buttons **38dp tall**, 10dp corners: the first row uses accent keys (`bg_key_accent`, cyan text, Cairo SemiBold 12.5sp, horizontal padding): **Keyboard** (opens the keyboard dialog), **Right click**, **Double click**; the other keys use neutral keycaps (`bg_key`, min 38dp wide, JetBrains Mono Bold 12sp, arrows 14sp): `Esc`, `Enter`, `Tab`, `Backspace` (shown as an icon), `Del`, `F5`, arrows ↑ ↓ ← →. Exact wrapping/margins are in `view_remote.xml`.
- **Shortcuts card** (`bg_card`, 12dp top margin, 14dp padding): title "Shortcuts" (13.5sp Cairo Bold) and neutral keycaps (`bg_key`, 38dp tall, mono bold 12sp): `Alt+Tab`, `Win+D`, `Ctrl+C`, `Ctrl+V`, `Ctrl+Z`, `Ctrl+A`, `Ctrl+S`.
- **Note** at the bottom (muted 11sp, line spacing 2dp): primary display only; if the screen is black/locked check PC/agent.
- **Gestures** (not visible in a static mockup, note as overlay/annotation if needed): tap = left click, long press = right click, one-finger drag = mouse down/move/up, two-finger vertical drag = scroll.

### 2.7 Terminal — `res/layout/view_terminal.xml`
- Full-height column (14dp horizontal padding, 12dp top, 10dp bottom) — no separate page title; the shell row is at the top. **Top row:** a segmented shell selector inside a rounded `bg_input` container (3dp padding): **PowerShell** and **CMD** (selected = `bg_chip_selected`, cyan mono bold 11.5sp, 76dp min width; unselected = transparent + secondary text). On the end: **Clear** chip (`bg_chip`, secondary 12sp) and **Stop** (`bg_button_surface_danger`, rose text, hidden by default, shown only while a command runs).
- **Status row:** `termStatus` (12sp, 1 line) on the left, and a small `termSaved` hint (11sp Cairo SemiBold, muted, e.g. "Saved: CMD") on the end. Status colors: **Ready / Sending / Sent** = secondary grey (`text_secondary`); **Running / another command running** = cyan; **Done / Done (exit code N) / Session ended** = primary cyan; **Timed out / send failed / poll failed** = rose (`danger`); **Dry-run / stopping / cancelled / non-zero exit code** = amber (`warning`).
- **Console** (`termOutput` inside `termScroll`): takes the remaining height (weight 1); `bg_terminal` = `#06090F` fill, 14dp corners, 1dp stroke, 12dp padding; JetBrains Mono Regular 12sp with 3dp extra line spacing; forced LTR and LTR text direction even in Arabic UI; selectable text. Colorization: welcome title and command prompt in primary cyan bold, typed command text in primary white bold, command output in `text_primary`, informational notices/welcome hints in muted grey, warnings and non-zero exit codes in amber, timeouts and error messages in rose. (Terminal output is plain text, not ANSI-parsed.)
- **Bottom input row:** rounded dark input (`termInput`, 46dp min height, mono 13sp, forced LTR, hint "Type a command…", no suggestions, focus cyan) + a 46dp **Send** button (88dp min width, Cairo Bold 14sp, default primary gradient with dark ink). While **running**, the Send button becomes a **Stop** button styled with solid rose `bg_button_danger` and white text (enabled); while **sending** it shows a centered ellipsis “…” on a neutral surface button (disabled, 70% alpha); while **stopping** it reads "Stopping…" on the rose button (disabled, 55% alpha). The shell selector chips are dimmed to 50% alpha while busy.
- **Footer:** centered muted 10.5sp line "Limits: 8000 chars • 120 seconds • 200 KB output".
- Mock a realistic session: welcome lines, a PowerShell prompt line and output, plus a second variant while running (Send = rose Stop, top Stop visible, status Running cyan).

### 2.8 Overlays & modals
- **Settings bottom sheet** — `dialog_settings.xml`: dim scrim `#99000000` + bottom sheet (`bg_sheet`, `#131A26`, 24dp top corners, 1dp stroke, 20dp side/bottom padding, 16dp top padding). At top a centered 38×4dp drag handle (`bg_nav_indicator` at 40% alpha), title "Settings" (17sp Cairo Bold), then stacked `bg_card_soft` rows (12dp padding, 8dp gaps) each with a 36dp cyan circle icon: **Device** (hostname in mono bold), **Current address** (mono regular, LTR), **App version** (mono bold, e.g. `v1.2.0`), and **Language** (current choice + chevron). Then a full-width 50dp rose-tinted **Change connection (clear session)** button (`bg_button_surface_danger`, rose text) and a 48dp neutral **Close** button. Rounded only on top corners.
- **Language picker dialog** — `dialog_language.xml`: centered 20dp card (26dp side margins, 18dp padding), title "Language" (16sp Cairo Bold), three stacked `bg_card_soft` option rows (14dp padding, 8dp gaps) with 14sp labels **System language**, **العربية**, **English**, and a 20dp cyan check icon at the end of the selected row; below, a full-width 46dp neutral **Cancel** button.
- **Confirm dialog** — `dialog_confirm.xml`: centered card (20dp corners, 24dp side margins, 20dp padding, centered content): a 50dp amber-tinted circle (`bg_circle_amber_oval`) with a 24dp amber warning triangle, title (`confirmTitle`, 17sp Cairo Bold, centered), message (`confirmMessage`, 13sp secondary, centered, 2dp line spacing), and a bottom row of two equal 46dp buttons separated by 10dp: neutral **Cancel** and rose **confirm** (`bg_button_danger`, white text). Used for shutdown/restart/lock/cancel-scheduled and kill-process confirmations (texts vary by action).
- **Keyboard text dialog** — `dialog_keyboard.xml`: centered card (20dp corners, 20dp side margins, 18dp padding) titled "Send text to the PC" with a short description ("Type text and it will be pasted into the active place on the PC..."), a rounded text field (`bg_input`, 15sp, 2000-char max, hint "Type here..."), and a bottom row of two equal 46dp buttons: neutral **Close** and gradient **Send**.
- **Pill toast** — transient floating pill (`toastPill`, `bg_pill`, `#131A26` fill + 1dp stroke, fully rounded, 16dp horizontal / 11dp vertical padding, 13sp `text_primary`, max width 320dp, 24dp side margins, bottom margin 90dp, 8dp elevation). It fades in/out for short messages (e.g. "Copied", "Power command sent", "Killed …"). No system Toast styling.

### 2.9 States worth showing in mockups/screenshots
- Login: default empty, typed values, connecting, error.
- Connected main shell: Dashboard (normal + temp pills), Processes with protected and vulnerable rows, Disks with 3 drives, Remote with live PC frame + quick keys/shortcuts, Terminal with output and running state, Settings sheet open, language dialog, confirm dialog, keyboard dialog, pill toast.
- Arabic vs English: Arabic flips the entire layout to RTL (labels right-aligned, nav mirrored) while terminal/address/code stay LTR and numbers stay Latin digits in mono. The top language chip shows the other language's name.

---

## 3) File map in this snapshot

- **Part A — Project/theme config:** `AndroidManifest.xml`, `build.gradle.kts` (app module).
- **Part B — Value resources:** `colors.xml`, `styles.xml`, `strings.xml` (English, 218), plus Arabic `strings.xml` (218) and the checkbox color selector.
- **Part C — Layouts (12 files, 137,250 bytes):** every screen, item, and dialog XML in full.
- **Part D — Drawables (78 files, 37,853 bytes):** all `bg_*`, `progress_*`, `bg_circle_*`, `bg_dot_*`, `bg_power_*`, `bg_key*`, and all vector line icons (including `ic_launcher`).
- **Part E — Font manifest:** the bundled font file names (binaries not included) and licenses.
- **Part F — Full Kotlin UI behavior reference (optional, not embedded):** where to find it in the public repo.

**Layout files:** `activity_main.xml`, `dialog_confirm.xml`, `dialog_keyboard.xml`, `dialog_language.xml`, `dialog_settings.xml`, `item_disk.xml`, `item_process.xml`, `view_dashboard.xml`, `view_disks.xml`, `view_processes.xml`, `view_remote.xml`, `view_terminal.xml`.
**Vector icons (33):** `ic_arrow_forward`, `ic_cancel`, `ic_check`, `ic_chevron_right`, `ic_clock`, `ic_cpu`, `ic_disks`, `ic_eye`, `ic_eye_off`, `ic_gpu`, `ic_home`, `ic_keyboard`, `ic_language`, `ic_launcher`, `ic_link`, `ic_list`, `ic_lock`, `ic_memory`, `ic_monitor`, `ic_mouse`, `ic_power`, `ic_refresh`, `ic_restart`, `ic_search`, `ic_settings`, `ic_shield`, `ic_stop`, `ic_tag`, `ic_terminal`, `ic_thermo`, `ic_trash`, `ic_user`, `ic_warning`.
**Shape/progress drawables (45):** `bg_app`, `bg_bottom_nav`, `bg_button_danger`, `bg_button_ghost`, `bg_button_primary`, `bg_button_surface`, `bg_button_surface_danger`, `bg_button_warning`, `bg_card`, `bg_card_soft`, `bg_chip`, `bg_chip_danger`, `bg_chip_emerald`, `bg_chip_selected`, `bg_chip_sky`, `bg_chip_warning`, `bg_circle_amber_oval`, `bg_circle_cyan`, `bg_circle_danger`, `bg_circle_green`, `bg_circle_sky`, `bg_circle_warning`, `bg_dialog_card`, `bg_dot_idle`, `bg_dot_offline`, `bg_dot_online`, `bg_header`, `bg_input`, `bg_key`, `bg_key_accent`, `bg_logo`, `bg_nav_indicator`, `bg_pill`, `bg_power_danger`, `bg_power_neutral`, `bg_power_sky`, `bg_power_warning`, `bg_screen`, `bg_sheet`, `bg_terminal`, `progress_amber`, `progress_bar`, `progress_cyan`, `progress_emerald`, `progress_rose`.

---

## Part A — Project/theme config
### `android/app/src/main/AndroidManifest.xml`

<!-- FILE: android/app/src/main/AndroidManifest.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<manifest xmlns:android="http://schemas.android.com/apk/res/android">

    <uses-permission android:name="android.permission.INTERNET" />

    <application
        android:allowBackup="false"
        android:icon="@drawable/ic_launcher"
        android:label="@string/app_name"
        android:roundIcon="@drawable/ic_launcher"
        android:supportsRtl="true"
        android:theme="@style/Theme.PCRemote"
        android:usesCleartextTraffic="true">
        <activity
            android:name=".MainActivity"
            android:exported="true"
            android:enableOnBackInvokedCallback="true"
            android:windowSoftInputMode="adjustResize">
            <intent-filter>
                <action android:name="android.intent.action.MAIN" />
                <category android:name="android.intent.category.LAUNCHER" />
            </intent-filter>
        </activity>
    </application>

</manifest>
```
### `android/app/build.gradle.kts` (module config; reference)

<!-- FILE: android/app/build.gradle.kts -->
```kotlin
plugins {
    id("com.android.application")
}

android {
    namespace = "com.pcremote.app"
    compileSdk = 36

    defaultConfig {
        applicationId = "com.pcremote.app"
        minSdk = 26
        targetSdk = 36
        versionCode = 4
        versionName = "1.2.0"
    }

    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro"
            )
            // Signed with the local debug key so the release APK is directly installable.
            signingConfig = signingConfigs.getByName("debug")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}

dependencies {
    implementation("com.squareup.okhttp3:okhttp:4.12.0")

    // JVM-only test dependencies (not packaged into the APK).
    testImplementation("junit:junit:4.13.2")
    testImplementation("org.json:json:20240303")
}
```
---

## Part B — Value resources (colors, styles, strings)
### B.1 `res/values/colors.xml` — Obsidian design tokens

<!-- FILE: android/app/src/main/res/values/colors.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<!-- Obsidian theme: #05070B page, #131A26 cards, cyan #22D3EE accent, Cairo typography. -->
<resources>
    <!-- Backgrounds -->
    <color name="bg">#05070B</color>
    <color name="bg_deep">#06090F</color>
    <color name="obsidian">#0B0F17</color>
    <color name="surface">#131A26</color>
    <color name="surface_variant">#1A2436</color>
    <color name="surface_high">#232F44</color>
    <color name="header_bg">#0E141F</color>
    <color name="nav_bg">#0E141F</color>
    <color name="subbox_bg">#0E141F</color>
    <color name="input_bg">#0B0F17</color>

    <!-- Hairlines -->
    <color name="stroke">#1F2A3C</color>
    <color name="stroke_soft">#18212F</color>
    <color name="stroke_strong">#2B3A52</color>

    <!-- Cyan accent -->
    <color name="primary">#22D3EE</color>
    <color name="primary_dark">#0E7490</color>
    <color name="primary_dim">#0E2F3A</color>
    <color name="primary_stroke">#1A5A6B</color>
    <color name="on_accent">#04141B</color>

    <!-- Sky -->
    <color name="cyan">#38BDF8</color>
    <color name="cyan_dim">#0F2537</color>
    <color name="cyan_stroke">#1E4A66</color>

    <!-- Emerald -->
    <color name="emerald">#10B981</color>
    <color name="emerald_bright">#34D399</color>
    <color name="emerald_dim">#0D2B24</color>
    <color name="emerald_stroke">#1B5747</color>

    <!-- Amber -->
    <color name="warning">#F59E0B</color>
    <color name="warning_dim">#30250D</color>
    <color name="warning_stroke">#5F4517</color>
    <color name="warning_ink">#1A1300</color>

    <!-- Rose -->
    <color name="danger">#EF4444</color>
    <color name="danger_solid">#EF4444</color>
    <color name="danger_dim">#31161A</color>
    <color name="danger_stroke">#6E2A30</color>

    <!-- Text -->
    <color name="text_primary">#F1F5F9</color>
    <color name="text_secondary">#94A3B8</color>
    <color name="text_muted">#64748B</color>
    <color name="white">#FFFFFF</color>
    <color name="black">#000000</color>
    <color name="transparent">#00000000</color>
</resources>
```
### B.2 `res/values/strings.xml` — English UI strings (218)

<!-- FILE: android/app/src/main/res/values/strings.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<!-- English (default) strings -->
<resources>
    <string name="app_name">PC Remote</string>

    <string name="status_offline">Offline</string>
    <string name="status_online">Online</string>

    <string name="connecting">Connecting...</string>

    <string name="cancel">Cancel</string>

    <string name="back">Back</string>

    <string name="close">Close</string>

    <string name="send">Send</string>

    <string name="stop">Stop</string>

    <string name="stopping">Stopping…</string>

    <string name="session_expired">Session expired. Sign in again with your PIN.</string>

    <string name="error_agent_rejected">The agent rejected the request (%1$d): %2$s</string>

    <string name="default_host">This PC</string>

    <!-- Login -->
    <string name="login_tagline">Your PC in your pocket</string>
    <string name="login_title">Connect to your PC</string>
    <string name="login_url_label">Agent address</string>
    <string name="login_pin_label">Pairing code (PIN)</string>
    <string name="login_connect">Connect</string>
    <string name="login_help">Start the agent on your PC with run_agent.bat — the address and PIN appear in the agent window. Your phone and PC must be on the same Wi-Fi network.</string>
    <string name="login_invalid_url">Enter a valid address, e.g. 192.168.1.10 or http://192.168.1.10:8765</string>
    <string name="login_invalid_pin">The pairing code must be 4 to 12 digits.</string>
    <string name="login_err_bad_pin">Wrong PIN. Check the code shown in the agent window.</string>
    <string name="login_err_not_found">No PC Remote agent found at that address. Check the IP and port.</string>
    <string name="login_err_rate_limited">Too many wrong attempts. Wait 30 seconds and try again.</string>
    <string name="login_err_unreachable">Could not reach the PC. Make sure the agent is running, the phone and PC are on the same network, and the address is correct.</string>
    <string name="login_show_pin">Show PIN</string>
    <string name="login_hide_pin">Hide PIN</string>
    <string name="login_remember">Remember this PC</string>
    <string name="login_section_local">Local network (same Wi-Fi)</string>
    <string name="login_section_online">Online (Telegram bot)</string>
    <string name="online_title">Control your PC from anywhere</string>
    <string name="online_desc">No port forwarding or VPN. Start the PC Remote Agent on your PC, open the Telegram bot, and send the pairing code shown in the agent window.</string>
    <string name="online_code_label">Pairing code from the agent window (optional)</string>
    <string name="online_code_hint">12345678</string>
    <string name="online_open_bot">Open the Telegram bot</string>
    <string name="online_code_invalid">The pairing code must be 8 digits.</string>
    <string name="online_open_failed">Could not open Telegram. Install the Telegram app or a browser and try again.</string>
    <string name="online_note">The bot works on any network; your PC needs internet. For live screen control, use Local network on the same Wi-Fi.</string>
    <string name="online_bot_username">pcremote_online_bot</string>
    <string name="login_footer_security">PIN hashed with SHA-256 • locked for 30 seconds after 5 wrong attempts</string>
    <string name="login_footer_meta">Rust Agent • Android 8+ • ~460 KB APK</string>
    <string name="login_version_badge">v1.2.0</string>

    <string name="settings_title">Settings</string>
    <string name="settings_connected">Connected to: %1$s
%2$s

If you change the connection you will need to enter the PIN again.</string>
    <string name="settings_change_connection">Change connection (clear session)</string>
    <string name="settings_language">Language</string>
    <string name="settings_host_label">Device</string>
    <string name="settings_address_label">Current address</string>
    <string name="settings_version_label">App version</string>
    <string name="settings_version_format">v%1$s</string>

    <string name="language_title">App language</string>

    <string name="lang_system">System default</string>
    <string name="lang_arabic">العربية</string>
    <string name="lang_english">English</string>

    <string name="tab_home">Home</string>
    <string name="tab_processes">Processes</string>
    <string name="tab_disks">Disks</string>
    <string name="tab_remote">Remote</string>
    <string name="tab_terminal">Terminal</string>

    <!-- Dashboard -->
    <string name="dash_welcome">Welcome</string>
    <string name="dash_uptime">Uptime</string>
    <string name="dash_battery">Battery</string>
    <string name="dash_user">User</string>
    <string name="dash_cpu">CPU</string>
    <string name="dash_memory">Memory</string>
    <string name="dash_gpu">GPU</string>
    <string name="dash_power_title">Power buttons</string>
    <string name="dash_power_hint">Pick an action — we will ask for confirmation first.</string>

    <string name="power_shutdown">Shut down</string>
    <string name="power_restart">Restart</string>
    <string name="power_lock">Lock screen</string>
    <string name="power_cancel">Cancel scheduled</string>

    <string name="dash_note">Closing processes from the app ends them immediately without saving, so save your work first.</string>
    <string name="dash_cores">%1$d cores • %2$d threads%3$s</string>
    <string name="dash_ram_usage">%1$s of %2$s</string>
    <string name="dash_gpu_vram">VRAM %1$s of %2$s</string>
    <string name="dash_gpu_vram_total">VRAM %1$s</string>
    <string name="dash_gpu_vram_used">VRAM used %1$s</string>
    <string name="dash_temp_value">%1$s°C</string>
    <string name="dash_cpu_temp_desc">CPU temperature %1$s°C</string>
    <string name="dash_gpu_temp_desc">GPU temperature %1$s°C</string>
    <string name="dash_hotspot">Hotspot %1$s°C</string>

    <string name="battery_plugged">%1$s • plugged in</string>

    <string name="uptime_day_hour">%1$d d %2$d h</string>
    <string name="uptime_hour_min">%1$d h %2$d min</string>
    <string name="uptime_minutes">%1$d min</string>
    <string name="uptime_under_minute">less than a minute</string>

    <string name="power_shutdown_title">Shut down the PC?</string>
    <string name="power_shutdown_msg">The PC will shut down in two seconds. Make sure all important work is saved first.</string>
    <string name="power_shutdown_confirm">Shut down</string>
    <string name="power_restart_title">Restart the PC?</string>
    <string name="power_restart_msg">The PC will restart in two seconds. Save your work first.</string>
    <string name="power_restart_confirm">Restart</string>
    <string name="power_lock_title">Lock the PC screen?</string>
    <string name="power_lock_msg">The screen will lock immediately and you will need the Windows password to unlock it.</string>
    <string name="power_lock_confirm">Lock screen</string>
    <string name="power_cancel_title">Cancel the scheduled shutdown?</string>
    <string name="power_cancel_msg">Any scheduled shutdown or restart will be cancelled.</string>
    <string name="power_cancel_confirm">Cancel shutdown</string>
    <string name="power_dry_run">Dry-run mode — the action was only simulated.</string>
    <string name="power_shutting_down">Shutting down the PC...</string>
    <string name="power_restarting">Restarting the PC...</string>
    <string name="power_locked">PC screen locked.</string>
    <string name="power_cancelled">Scheduled shutdown cancelled.</string>
    <string name="power_err_unreachable">Could not reach the PC.</string>
    <string name="power_err_none_scheduled">No shutdown is scheduled right now.</string>
    <string name="power_err_failed">Could not run the action: %1$s</string>

    <!-- Processes -->
    <string name="proc_search_hint">Search by process name or PID</string>
    <string name="proc_sort_label">Sort:</string>
    <string name="proc_sort_cpu">Top CPU</string>
    <string name="proc_sort_memory">Top RAM</string>
    <string name="proc_sort_name">Name</string>
    <string name="proc_empty">No processes to show</string>
    <string name="proc_kill">Kill</string>
    <string name="proc_protected">Protected process</string>
    <string name="proc_protected_chip">Protected</string>
    <string name="proc_kill_desc">Kill %1$s</string>
    <string name="proc_meta">PID %1$d • %2$s • CPU %3$s • %4$s</string>
    <string name="proc_count_filtered">%1$d of %2$d</string>
    <string name="proc_count_total">%1$d processes</string>
    <string name="proc_empty_search">No results for “%1$s”</string>
    <string name="proc_load_failed">Could not load processes. Retrying automatically...</string>
    <string name="proc_protected_toast">This process is protected and cannot be killed.</string>
    <string name="proc_kill_title">Kill %1$s?</string>
    <string name="proc_kill_msg">The program will close immediately without saving. Unsaved work will be lost.</string>
    <string name="proc_kill_confirm">Kill process</string>
    <string name="proc_killed">Killed %1$s</string>
    <string name="proc_err_self">This is the agent itself running on the PC — it cannot be closed from here.</string>
    <string name="proc_err_access">Windows refused to close the process. Run the agent as administrator and try again.</string>
    <string name="proc_err_protected">This process is protected and cannot be killed.</string>
    <string name="proc_err_gone">The process has already exited or does not exist.</string>
    <string name="proc_err_failed">Could not close the process: %1$s</string>

    <!-- Disks -->
    <string name="disks_title">Storage drives</string>
    <string name="disks_title_count">Storage drives (%1$d)</string>
    <string name="disks_loading">Loading disk information...</string>
    <string name="disks_empty">No disks to show</string>

    <string name="disk_used_placeholder">Used: —</string>
    <string name="disk_free_placeholder">Free: —</string>

    <string name="disks_load_failed">Could not load disk information.</string>
    <string name="disks_unreachable">Cannot reach disk information. Retrying automatically...</string>
    <string name="disks_none">No disks available.</string>

    <string name="disk_fallback">Disk</string>
    <string name="disk_removable">" • Removable"</string>
    <string name="disk_removable_chip">Removable</string>
    <string name="disk_local">Local disk (%1$s)</string>
    <string name="disk_removable_title">Removable drive (%1$s)</string>
    <string name="disk_label_used">Used</string>
    <string name="disk_label_free">Free</string>
    <string name="disk_label_total">Total</string>
    <string name="disk_used">Used: %1$s</string>
    <string name="disk_free_of">Free: %1$s of %2$s</string>

    <string name="disks_summary">Total %1$s • Used %2$s • Free %3$s</string>

    <!-- Remote control -->
    <string name="remote_title">Remote control</string>
    <string name="remote_reconnect">Reconnect</string>
    <string name="remote_screen_desc">PC screen</string>
    <string name="remote_gesture_hint">Tap: left • Long press: right • Double-tap: open • Two fingers: scroll</string>
    <string name="remote_keyboard">Keyboard</string>
    <string name="remote_right_click">Right click</string>
    <string name="remote_double_click">Double click</string>
    <string name="remote_quick_keys">Quick keys</string>
    <string name="remote_shortcuts">Shortcuts</string>
    <string name="remote_note">Note: the stream shows the primary display only. If the screen is black or missing, make sure the PC is not locked and the agent is still running.</string>
    <string name="remote_waiting">Waiting for the screen stream...</string>
    <string name="remote_connecting">Connecting to the screen stream...</string>
    <string name="remote_streaming">WebSocket • ~10 FPS</string>
    <string name="remote_connected_dims">WebSocket • ~10 FPS</string>
    <string name="remote_frame_info">%1$s • JPEG</string>
    <string name="remote_lost">Stream lost — retrying...</string>
    <string name="remote_not_ready">The screen stream is still connecting... wait a second and try again.</string>
    <string name="remote_text_hint">Type text to send to the PC...</string>
    <string name="remote_send_text">Send text</string>

    <string name="kb_dialog_title">Send text to the PC</string>
    <string name="kb_dialog_desc">Type text and it will be pasted into the active place on the PC (Arabic and English supported).</string>
    <string name="kb_dialog_hint">Type here...</string>

    <!-- Terminal -->
    <string name="term_clear">Clear</string>
    <string name="term_ready">Ready</string>
    <string name="term_input_hint">Type a command…</string>
    <string name="term_ready_shell">Ready • %1$s</string>
    <string name="term_saved">Saved: %1$s</string>
    <string name="term_footer">Limits: 8000 chars • 120 seconds • 200 KB output</string>
    <string name="term_welcome_1">"— Type a PowerShell or CMD command and press Send.
"</string>
    <string name="term_welcome_2">"— The session is persistent: variables and the working folder are kept between commands.
"</string>
    <string name="term_welcome_3">"— Limits: 120 seconds per command and 200 KB of output.
"</string>
    <string name="term_busy">A command is already running — wait for it to finish or press Stop.</string>
    <string name="term_busy_shell">A command is running — wait for it to finish or press Stop first.</string>
    <string name="term_clear_busy">Wait for the command to finish or stop it before clearing.</string>
    <string name="term_switched">"— Switched to %1$s —
"</string>
    <string name="term_enter_command">Type a command first.</string>
    <string name="term_too_long">The command is too long (limit 8000 characters).</string>
    <string name="term_sending">Sending command…</string>
    <string name="term_dry_run">"[dry-run] %1$s\n"</string>
    <string name="term_dry_run_default">The command was not run on the PC.</string>
    <string name="term_dry_run_status">Dry-run — command not executed</string>
    <string name="term_running">Running…</string>
    <string name="term_sent">Sent</string>
    <string name="term_other_running">"[i] Another command is already running on %1$s — showing its output. Press Stop to cancel it.\n"</string>
    <string name="term_other_running_status">A command is already running…</string>
    <string name="term_send_failed">"[x] Could not send the command: %1$s\n"</string>
    <string name="term_send_failed_status">Could not send the command</string>
    <string name="term_stopping_status">Stopping the command…</string>
    <string name="term_cancel_failed">Could not stop the command: %1$s</string>
    <string name="term_poll_failed">"[!] Could not follow the command: %1$s\n"</string>
    <string name="term_poll_failed_status">Could not update the terminal status</string>
    <string name="term_err_unreachable">Could not reach the PC. Make sure the agent is running and the phone is on the same network.</string>
    <string name="term_err_invalid">Invalid request.</string>
    <string name="term_err_unavailable">The terminal session is not available on the PC right now.</string>
    <string name="term_timeout">"The 120 second time limit was reached and the command was stopped — the session will restart with the next command.\n"</string>
    <string name="term_timeout_status">Time limit reached</string>
    <string name="term_cancelled">"Command stopped — the session will restart with the next command.\n"</string>
    <string name="term_cancelled_status">Command stopped</string>
    <string name="term_start_failed_status">Could not start %1$s</string>
    <string name="term_exit_code">"[exit code: %1$d]
"</string>
    <string name="term_exit_status">Exited with code %1$d</string>
    <string name="term_session_ended">"— Session ended. The next command will start a new session. —
"</string>
    <string name="term_session_ended_status">Done (session ended)</string>
    <string name="term_done_code">Done (code %1$d)</string>
    <string name="term_done">Done</string>
    <string name="term_truncated">"[!] Output was too large and the rest was cut off (limit 200 KB).\n"</string>
</resources>
```
### `res/values/styles.xml`

<!-- FILE: android/app/src/main/res/values/styles.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<resources>
    <style name="Theme.PCRemote" parent="@android:style/Theme.Material.NoActionBar">
        <item name="android:windowBackground">@color/bg</item>
        <item name="android:colorAccent">@color/primary</item>
        <item name="android:colorPrimary">@color/primary</item>
        <item name="android:colorPrimaryDark">@color/bg</item>
        <item name="android:colorControlNormal">@color/text_muted</item>
        <item name="android:colorControlActivated">@color/primary</item>
        <item name="android:colorEdgeEffect">@color/primary</item>
        <item name="android:statusBarColor">@android:color/transparent</item>
        <item name="android:navigationBarColor">@android:color/transparent</item>
        <item name="android:windowLightStatusBar">false</item>
        <item name="android:textColorPrimary">@color/text_primary</item>
        <item name="android:textColorSecondary">@color/text_secondary</item>
        <item name="android:textColorHint">@color/text_muted</item>
        <item name="android:fontFamily">@font/cairo_regular</item>
        <item name="android:windowLayoutInDisplayCutoutMode">shortEdges</item>
    </style>

    <!-- Dark rounded dialog used for the language picker. -->
    <style name="AppDialog" parent="@android:style/Theme.Material.Dialog.Alert">
        <item name="android:colorAccent">@color/primary</item>
        <item name="android:colorControlActivated">@color/primary</item>
        <item name="android:textColorPrimary">@color/text_primary</item>
        <item name="android:textColorSecondary">@color/text_secondary</item>
        <item name="android:windowBackground">@drawable/bg_dialog_card</item>
        <item name="android:fontFamily">@font/cairo_regular</item>
    </style>
</resources>
```
### B.3 `res/values-ar/strings.xml` — Arabic UI strings (218; same keys as English)

<!-- FILE: android/app/src/main/res/values-ar/strings.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<!-- Arabic strings -->
<resources>
    <string name="app_name">PC Remote</string>

    <string name="status_offline">غير متصل</string>
    <string name="status_online">متصل</string>

    <string name="connecting">جاري الاتصال...</string>

    <string name="cancel">إلغاء</string>

    <string name="back">رجوع</string>

    <string name="close">إغلاق</string>

    <string name="send">إرسال</string>

    <string name="stop">إيقاف</string>

    <string name="stopping">إيقاف…</string>

    <string name="session_expired">انتهت الجلسة. سجّل الدخول تاني بالـ PIN.</string>

    <string name="error_agent_rejected">الوكيل رفض الطلب (%1$d): %2$s</string>

    <string name="default_host">الكمبيوتر</string>

    <!-- Login -->
    <string name="login_tagline">ريموت الكمبيوتر في جيبك</string>
    <string name="login_title">الاتصال بالكمبيوتر</string>
    <string name="login_url_label">عنوان الوكيل</string>
    <string name="login_pin_label">كود الربط (PIN)</string>
    <string name="login_connect">اتصال</string>
    <string name="login_help">شغّل الوكيل على الكمبيوتر من ملف run_agent.bat، وهتلاقي العنوان والـ PIN في نافذة الوكيل. الموبايل والكمبيوتر لازم يكونوا على نفس شبكة الواي فاي.</string>
    <string name="login_invalid_url">اكتب عنوان صحيح، مثال: 192.168.1.10 أو http://192.168.1.10:8765</string>
    <string name="login_invalid_pin">كود الربط لازم يكون من 4 لـ 12 رقم.</string>
    <string name="login_err_bad_pin">الـ PIN غلط. راجع الرقم اللي ظاهر في نافذة الوكيل.</string>
    <string name="login_err_not_found">مفيش وكيل PC Remote على العنوان ده. راجع الـ IP والـ Port.</string>
    <string name="login_err_rate_limited">محاولات غلط كتير. استنى نص دقيقة وجرب تاني.</string>
    <string name="login_err_unreachable">تعذر الاتصال بالكمبيوتر. اتأكد إن الوكيل شغال، وإن الموبايل والكمبيوتر على نفس الشبكة، وإن العنوان مكتوب صح.</string>
    <string name="login_show_pin">إظهار الـ PIN</string>
    <string name="login_hide_pin">إخفاء الـ PIN</string>
    <string name="login_remember">تذكر هذا الكمبيوتر</string>
    <string name="login_section_local">الشبكة المحلية (نفس الواي فاي)</string>
    <string name="login_section_online">أونلاين (بوت تيليجرام)</string>
    <string name="online_title">تحكم في الكمبيوتر من أي مكان</string>
    <string name="online_desc">من غير Port forwarding ولا VPN. شغّل وكيل PC Remote على الكمبيوتر، وافتح بوت تيليجرام، وابعت كود الربط اللي هيظهر في نافذة الوكيل.</string>
    <string name="online_code_label">كود الربط من نافذة الوكيل (اختياري)</string>
    <string name="online_code_hint">12345678</string>
    <string name="online_open_bot">افتح بوت تيليجرام</string>
    <string name="online_code_invalid">كود الربط لازم يكون 8 أرقام.</string>
    <string name="online_open_failed">مقدرتش أفتح تيليجرام. ثبّت تطبيق تيليجرام أو متصفح وجرب تاني.</string>
    <string name="online_note">البوت بيشتغل من أي شبكة والكمبيوتر لازم يكون متصل بالنت. للتحكم المباشر في الشاشة استخدم «الشبكة المحلية» على نفس الواي فاي.</string>
    <string name="online_bot_username">pcremote_online_bot</string>
    <string name="login_footer_security">PIN مشفر بـ SHA-256 • قفل 30 ثانية بعد 5 محاولات خاطئة</string>
    <string name="login_footer_meta">Rust Agent • أندرويد 8+ • حوالي 460 كيلوبايت</string>
    <string name="login_version_badge">v1.2.0</string>

    <string name="settings_title">الإعدادات</string>
    <string name="settings_connected">متصل بـ: %1$s
%2$s

لو غيّرت الاتصال، هتحتاج تدخل الـ PIN تاني.</string>
    <string name="settings_change_connection">تغيير الاتصال (مسح الجلسة)</string>
    <string name="settings_language">اللغة</string>
    <string name="settings_host_label">الجهاز</string>
    <string name="settings_address_label">العنوان الحالي</string>
    <string name="settings_version_label">إصدار التطبيق</string>
    <string name="settings_version_format">الإصدار %1$s</string>

    <string name="language_title">لغة التطبيق</string>

    <string name="lang_system">حسب لغة الهاتف</string>
    <string name="lang_arabic">العربية</string>
    <string name="lang_english">English</string>

    <string name="tab_home">الرئيسية</string>
    <string name="tab_processes">العمليات</string>
    <string name="tab_disks">الأقراص</string>
    <string name="tab_remote">التحكم</string>
    <string name="tab_terminal">الطرفية</string>

    <!-- Dashboard -->
    <string name="dash_welcome">أهلًا بيك</string>
    <string name="dash_uptime">مدة التشغيل</string>
    <string name="dash_battery">البطارية</string>
    <string name="dash_user">المستخدم</string>
    <string name="dash_cpu">المعالج</string>
    <string name="dash_memory">الذاكرة</string>
    <string name="dash_gpu">كرت الشاشة</string>
    <string name="dash_power_title">أزرار الطاقة</string>
    <string name="dash_power_hint">اختار العملية، وهنطلب تأكيد قبل التنفيذ.</string>

    <string name="power_shutdown">إيقاف تشغيل</string>
    <string name="power_restart">إعادة تشغيل</string>
    <string name="power_lock">قفل الشاشة</string>
    <string name="power_cancel">إلغاء المجدول</string>

    <string name="dash_note">إغلاق البرامج من التطبيق بيقفلها فورًا من غير حفظ، فاحفظ شغلك المهم الأول.</string>
    <string name="dash_cores">%1$d نواة • %2$d خيط%3$s</string>
    <string name="dash_ram_usage">%1$s من %2$s</string>
    <string name="dash_gpu_vram">الذاكرة %1$s من %2$s</string>
    <string name="dash_gpu_vram_total">الذاكرة %1$s</string>
    <string name="dash_gpu_vram_used">المستخدم من الذاكرة %1$s</string>
    <string name="dash_temp_value">%1$s°C</string>
    <string name="dash_cpu_temp_desc">حرارة المعالج %1$s°C</string>
    <string name="dash_gpu_temp_desc">حرارة كارت الشاشة %1$s°C</string>
    <string name="dash_hotspot">النقطة الساخنة %1$s°C</string>

    <string name="battery_plugged">%1$s • موصول بالكهرباء</string>

    <string name="uptime_day_hour">%1$d يوم و %2$d ساعة</string>
    <string name="uptime_hour_min">%1$d ساعة و %2$d دقيقة</string>
    <string name="uptime_minutes">%1$d دقيقة</string>
    <string name="uptime_under_minute">أقل من دقيقة</string>

    <string name="power_shutdown_title">إيقاف تشغيل الكمبيوتر؟</string>
    <string name="power_shutdown_msg">الكمبيوتر هيتقفل خلال ثانيتين. اتأكد إن كل شغلك المهم اتحفظ الأول.</string>
    <string name="power_shutdown_confirm">إيقاف التشغيل</string>
    <string name="power_restart_title">إعادة تشغيل الكمبيوتر؟</string>
    <string name="power_restart_msg">الكمبيوتر هيعمل إعادة تشغيل خلال ثانيتين. احفظ شغلك الأول.</string>
    <string name="power_restart_confirm">إعادة التشغيل</string>
    <string name="power_lock_title">قفل شاشة الكمبيوتر؟</string>
    <string name="power_lock_msg">هيتم قفل الشاشة فورًا، وهتحتاج الباسورد بتاع ويندوز لفتحها.</string>
    <string name="power_lock_confirm">قفل الشاشة</string>
    <string name="power_cancel_title">إلغاء الإيقاف المجدول؟</string>
    <string name="power_cancel_msg">لو فيه إيقاف تشغيل أو إعادة تشغيل مجدولة، هتتلغي.</string>
    <string name="power_cancel_confirm">إلغاء الإيقاف</string>
    <string name="power_dry_run">وضع التجربة شغال — العملية اتنفذت تجريبيًا بس.</string>
    <string name="power_shutting_down">جاري إيقاف تشغيل الكمبيوتر...</string>
    <string name="power_restarting">جاري إعادة تشغيل الكمبيوتر...</string>
    <string name="power_locked">تم قفل شاشة الكمبيوتر.</string>
    <string name="power_cancelled">تم إلغاء الإيقاف المجدول.</string>
    <string name="power_err_unreachable">تعذر الاتصال بالكمبيوتر.</string>
    <string name="power_err_none_scheduled">مفيش عملية إيقاف مجدولة دلوقتي.</string>
    <string name="power_err_failed">تعذر تنفيذ العملية: %1$s</string>

    <!-- Processes -->
    <string name="proc_search_hint">ابحث باسم البرنامج أو الـ PID</string>
    <string name="proc_sort_label">ترتيب:</string>
    <string name="proc_sort_cpu">الأعلى CPU</string>
    <string name="proc_sort_memory">الأعلى RAM</string>
    <string name="proc_sort_name">الاسم</string>
    <string name="proc_empty">مفيش برامج ظاهرة</string>
    <string name="proc_kill">إغلاق</string>
    <string name="proc_protected">عملية محمية</string>
    <string name="proc_protected_chip">محمي</string>
    <string name="proc_kill_desc">إغلاق %1$s</string>
    <string name="proc_meta">PID %1$d • %2$s • CPU %3$s • %4$s</string>
    <string name="proc_count_filtered">%1$d من %2$d</string>
    <string name="proc_count_total">%1$d عملية</string>
    <string name="proc_empty_search">مفيش نتائج لـ “%1$s”</string>
    <string name="proc_load_failed">تعذر تحميل العمليات. هنجرب تاني تلقائيًا...</string>
    <string name="proc_protected_toast">العملية دي محمية ومينفعش تتقفل.</string>
    <string name="proc_kill_title">إغلاق %1$s؟</string>
    <string name="proc_kill_msg">البرنامج هيتقفل فورًا من غير حفظ. لو فيه شغل مش متحفظ هيتفقد.</string>
    <string name="proc_kill_confirm">إغلاق البرنامج</string>
    <string name="proc_killed">تم إغلاق %1$s</string>
    <string name="proc_err_self">ده الوكيل نفسه اللي شغال على الكمبيوتر، مش هينفع يتقفل من هنا.</string>
    <string name="proc_err_access">ويندوز رفض يقفل البرنامج. شغّل الوكيل كمسؤول (Run as administrator) وجرب تاني.</string>
    <string name="proc_err_protected">العملية دي محمية ومينفعش تتقفل.</string>
    <string name="proc_err_gone">البرنامج قفل خلاص أو مش موجود.</string>
    <string name="proc_err_failed">تعذر إغلاق البرنامج: %1$s</string>

    <!-- Disks -->
    <string name="disks_title">وحدات التخزين</string>
    <string name="disks_title_count">وحدات التخزين المتصلة (%1$d)</string>
    <string name="disks_loading">جاري تحميل بيانات الأقراص...</string>
    <string name="disks_empty">مفيش أقراص ظاهرة</string>

    <string name="disk_used_placeholder">المستخدم: —</string>
    <string name="disk_free_placeholder">المتاح: —</string>

    <string name="disks_load_failed">تعذر تحميل بيانات الأقراص.</string>
    <string name="disks_unreachable">مش قادر أوصل لبيانات الأقراص. هنجرب تلقائيًا كل شوية...</string>
    <string name="disks_none">مفيش أقراص متاحة.</string>

    <string name="disk_fallback">قرص</string>
    <string name="disk_removable">" • محمول"</string>
    <string name="disk_removable_chip">محمول</string>
    <string name="disk_local">قرص محلي (%1$s)</string>
    <string name="disk_removable_title">قرص محمول (%1$s)</string>
    <string name="disk_label_used">المستخدم</string>
    <string name="disk_label_free">المتاح</string>
    <string name="disk_label_total">الإجمالي</string>
    <string name="disk_used">المستخدم: %1$s</string>
    <string name="disk_free_of">المتاح: %1$s من %2$s</string>

    <string name="disks_summary">الإجمالي %1$s • مستخدم %2$s • متاح %3$s</string>

    <!-- Remote control -->
    <string name="remote_title">التحكم عن بعد</string>
    <string name="remote_reconnect">إعادة الاتصال</string>
    <string name="remote_screen_desc">شاشة الكمبيوتر</string>
    <string name="remote_gesture_hint">ضغطة: يسار • مطولة: يمين • دبل كليك: فتح • إصبعين: تمرير</string>
    <string name="remote_keyboard">لوحة المفاتيح</string>
    <string name="remote_right_click">كليك يمين</string>
    <string name="remote_double_click">دبل كليك</string>
    <string name="remote_quick_keys">أزرار سريعة</string>
    <string name="remote_shortcuts">اختصارات</string>
    <string name="remote_note">ملاحظة: البث بيظهر الشاشة الأساسية بس. لو الشاشة سودة أو مش ظاهرة، اتأكد إن الكمبيوتر مش مقفول (Lock) وإن الوكيل لسه شغال.</string>
    <string name="remote_waiting">بانتظار بث الشاشة...</string>
    <string name="remote_connecting">جاري الاتصال ببث الشاشة...</string>
    <string name="remote_streaming">WebSocket • ~10 FPS</string>
    <string name="remote_connected_dims">WebSocket • ~10 FPS</string>
    <string name="remote_frame_info">%1$s • JPEG</string>
    <string name="remote_lost">انقطع البث — جاري إعادة المحاولة...</string>
    <string name="remote_not_ready">بث الشاشة لسه بيتصل... استنى ثانية وجرب تاني.</string>
    <string name="remote_text_hint">اكتب نص لإرساله للكمبيوتر...</string>
    <string name="remote_send_text">إرسال النص</string>

    <string name="kb_dialog_title">إرسال نص للكمبيوتر</string>
    <string name="kb_dialog_desc">اكتب النص وهيتلصق في المكان النشط على الكمبيوتر (يدعم العربي والإنجليزي).</string>
    <string name="kb_dialog_hint">اكتب هنا...</string>

    <!-- Terminal -->
    <string name="term_clear">مسح</string>
    <string name="term_ready">جاهز</string>
    <string name="term_input_hint">اكتب أمر…</string>
    <string name="term_ready_shell">جاهز • %1$s</string>
    <string name="term_saved">محفوظ: %1$s</string>
    <string name="term_footer">الحد: 8000 حرف • 120 ثانية • 200KB إخراج</string>
    <string name="term_welcome_1">"— اكتب أمر PowerShell أو CMD واضغط «إرسال».
"</string>
    <string name="term_welcome_2">"— الجلسة دائمة: المتغيرات والمجلد الحالي محفوظين بين الأوامر.
"</string>
    <string name="term_welcome_3">"— أقصى مدة للأمر 120 ثانية، وأقصى حجم للإخراج 200 كيلوبايت.
"</string>
    <string name="term_busy">فيه أمر شغال حاليًا — استنى يخلص أو اضغط «إيقاف».</string>
    <string name="term_busy_shell">فيه أمر حاليًا — استنى يخلص أو اضغط «إيقاف» الأول.</string>
    <string name="term_clear_busy">استنى الأمر يخلص أو أوقفه الأول قبل المسح.</string>
    <string name="term_switched">"— تم التحويل إلى %1$s —
"</string>
    <string name="term_enter_command">اكتب أمر الأول.</string>
    <string name="term_too_long">الأمر طويل جدًا (الحد 8000 حرف).</string>
    <string name="term_sending">جاري إرسال الأمر…</string>
    <string name="term_dry_run">"[dry-run] %1$s\n"</string>
    <string name="term_dry_run_default">الأمر لم يُنفَّذ على الكمبيوتر.</string>
    <string name="term_dry_run_status">وضع التجربة — الأمر لم يُنفَّذ</string>
    <string name="term_running">Running…</string>
    <string name="term_sent">تم الإرسال</string>
    <string name="term_other_running">"[i] Another command is already running on %1$s — showing its output. Press Stop to cancel it.\n"</string>
    <string name="term_other_running_status">A command is already running…</string>
    <string name="term_send_failed">"[x] Could not send the command: %1$s\n"</string>
    <string name="term_send_failed_status">Could not send the command</string>
    <string name="term_stopping_status">جاري إيقاف الأمر…</string>
    <string name="term_cancel_failed">تعذّر إيقاف الأمر: %1$s</string>
    <string name="term_poll_failed">"[!] Could not follow the command: %1$s\n"</string>
    <string name="term_poll_failed_status">Could not update the terminal status</string>
    <string name="term_err_unreachable">تعذّر الاتصال بالكمبيوتر. اتأكد إن الوكيل شغال والموبايل على نفس الشبكة.</string>
    <string name="term_err_invalid">طلب غير صالح.</string>
    <string name="term_err_unavailable">جلسة الطرفية مش متاحة حاليًا على الكمبيوتر.</string>
    <string name="term_timeout">"The 120 second time limit was reached and the command was stopped — the session will restart with the next command.\n"</string>
    <string name="term_timeout_status">Time limit reached</string>
    <string name="term_cancelled">"Command stopped — the session will restart with the next command.\n"</string>
    <string name="term_cancelled_status">Command stopped</string>
    <string name="term_start_failed_status">Could not start %1$s</string>
    <string name="term_exit_code">"[exit code: %1$d]
"</string>
    <string name="term_exit_status">Exited with code %1$d</string>
    <string name="term_session_ended">"— انتهت الجلسة. الأمر الجاي هيفتح جلسة جديدة. —
"</string>
    <string name="term_session_ended_status">Done (session ended)</string>
    <string name="term_done_code">Done (code %1$d)</string>
    <string name="term_done">Done</string>
    <string name="term_truncated">"[!] Output was too large and the rest was cut off (limit 200 KB).\n"</string>
</resources>
```
### `res/color/checkbox_tint.xml`

<!-- FILE: android/app/src/main/res/color/checkbox_tint.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<selector xmlns:android="http://schemas.android.com/apk/res/android">
    <item android:color="@color/primary" android:state_checked="true" />
    <item android:color="@color/text_muted" />
</selector>
```
---

## Part C — Layouts (all screens, items, dialogs)
> Android XML layouts use `dp`/`sp`; `@drawable/...`, `@color/...`, `@font/...`, `@string/...` reference resources defined in Part B/D/E. Some `TextView`s have no hardcoded `android:text` because `MainActivity` fills them at runtime (labels usually come from `@string/...`; values use `"—"` or sample data). In mockups, keep the same hierarchy/spacing and substitute realistic data in the same styles, sizes, colors, and fonts.
### `res/layout/activity_main.xml`

<!-- FILE: android/app/src/main/res/layout/activity_main.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<FrameLayout xmlns:android="http://schemas.android.com/apk/res/android"
    android:id="@+id/root"
    android:layout_width="match_parent"
    android:layout_height="match_parent"
    android:background="@drawable/bg_app"
    android:layoutDirection="locale">

    <!-- ============================ LOGIN ============================ -->
    <ScrollView
        android:id="@+id/loginScroll"
        android:layout_width="match_parent"
        android:layout_height="match_parent"
        android:clipToPadding="false"
        android:fillViewport="true"
        android:scrollbars="none"
        android:visibility="gone">

        <LinearLayout
            android:layout_width="match_parent"
            android:layout_height="wrap_content"
            android:gravity="center_horizontal"
            android:orientation="vertical"
            android:paddingStart="22dp"
            android:paddingTop="22dp"
            android:paddingEnd="22dp"
            android:paddingBottom="28dp">

            <TextView
                android:id="@+id/loginLang"
                android:layout_width="wrap_content"
                android:layout_height="wrap_content"
                android:layout_gravity="end"
                android:background="@drawable/bg_chip"
                android:clickable="true"
                android:drawableStart="@drawable/ic_language"
                android:drawablePadding="6dp"
                android:drawableTint="@color/text_secondary"
                android:focusable="true"
                android:gravity="center_vertical"
                android:paddingStart="12dp"
                android:paddingTop="8dp"
                android:paddingEnd="12dp"
                android:paddingBottom="8dp"
                android:text="@string/lang_english"
                android:textColor="@color/text_primary"
                android:textSize="12sp"
                android:fontFamily="@font/cairo_bold" />

            <FrameLayout
                android:layout_width="86dp"
                android:layout_height="86dp"
                android:layout_marginTop="10dp"
                android:background="@drawable/bg_logo">

                <ImageView
                    android:layout_width="40dp"
                    android:layout_height="40dp"
                    android:layout_gravity="center"
                    android:contentDescription="@null"
                    android:src="@drawable/ic_monitor"
                    android:tint="@color/on_accent" />
            </FrameLayout>

            <LinearLayout
                android:layout_width="wrap_content"
                android:layout_height="wrap_content"
                android:layout_marginTop="16dp"
                android:gravity="center_vertical"
                android:orientation="horizontal">

                <TextView
                    android:layout_width="wrap_content"
                    android:layout_height="wrap_content"
                    android:text="PC Remote"
                    android:textColor="@color/text_primary"
                    android:textSize="27sp"
                    android:fontFamily="@font/cairo_bold" />

                <TextView
                    android:layout_width="wrap_content"
                    android:layout_height="wrap_content"
                    android:layout_marginStart="8dp"
                    android:background="@drawable/bg_chip"
                    android:fontFamily="@font/jbmono_bold"
                    android:paddingStart="8dp"
                    android:paddingTop="3dp"
                    android:paddingEnd="8dp"
                    android:paddingBottom="3dp"
                    android:text="@string/login_version_badge"
                    android:textColor="@color/primary"
                    android:textSize="11sp" />
            </LinearLayout>

            <TextView
                android:layout_width="wrap_content"
                android:layout_height="wrap_content"
                android:layout_marginTop="4dp"
                android:text="@string/login_tagline"
                android:textColor="@color/text_secondary"
                android:textSize="14sp" />

            <TextView
                android:layout_width="match_parent"
                android:layout_height="wrap_content"
                android:layout_marginTop="24dp"
                android:layout_marginStart="4dp"
                android:fontFamily="@font/cairo_bold"
                android:text="@string/login_section_local"
                android:textColor="@color/primary"
                android:textSize="13sp" />

            <LinearLayout
                android:layout_width="match_parent"
                android:layout_height="wrap_content"
                android:layout_marginTop="8dp"
                android:background="@drawable/bg_card"
                android:orientation="vertical"
                android:padding="20dp">

                <TextView
                    android:layout_width="wrap_content"
                    android:layout_height="wrap_content"
                    android:text="@string/login_title"
                    android:textColor="@color/text_primary"
                    android:textSize="16sp"
                    android:fontFamily="@font/cairo_bold" />

                <TextView
                    android:layout_width="wrap_content"
                    android:layout_height="wrap_content"
                    android:layout_marginTop="18dp"
                    android:text="@string/login_url_label"
                    android:textColor="@color/text_secondary"
                    android:textSize="12sp" />

                <EditText
                    android:id="@+id/loginUrl"
                    android:layout_width="match_parent"
                    android:layout_height="wrap_content"
                    android:layout_marginTop="6dp"
                    android:background="@drawable/bg_input"
                    android:fontFamily="@font/jbmono_regular"
                    android:hint="http://192.168.1.10:8765"
                    android:imeOptions="actionNext"
                    android:importantForAutofill="no"
                    android:inputType="textUri"
                    android:layoutDirection="ltr"
                    android:maxLines="1"
                    android:paddingStart="14dp"
                    android:paddingTop="13dp"
                    android:paddingEnd="14dp"
                    android:paddingBottom="13dp"
                    android:textColor="@color/text_primary"
                    android:textColorHint="@color/text_muted"
                    android:textSize="14sp" />

                <TextView
                    android:layout_width="wrap_content"
                    android:layout_height="wrap_content"
                    android:layout_marginTop="14dp"
                    android:text="@string/login_pin_label"
                    android:textColor="@color/text_secondary"
                    android:textSize="12sp" />

                <FrameLayout
                    android:layout_width="match_parent"
                    android:layout_height="wrap_content"
                    android:layout_marginTop="6dp">

                    <EditText
                        android:id="@+id/loginPin"
                        android:layout_width="match_parent"
                        android:layout_height="wrap_content"
                        android:background="@drawable/bg_input"
                        android:fontFamily="@font/jbmono_bold"
                        android:hint="••••••"
                        android:imeOptions="actionDone"
                        android:importantForAutofill="no"
                        android:inputType="numberPassword"
                        android:layoutDirection="ltr"
                        android:letterSpacing="0.18"
                        android:maxLength="12"
                        android:maxLines="1"
                        android:paddingStart="14dp"
                        android:paddingTop="13dp"
                        android:paddingEnd="52dp"
                        android:paddingBottom="13dp"
                        android:textColor="@color/text_primary"
                        android:textColorHint="@color/text_muted"
                        android:textSize="18sp" />

                    <ImageView
                        android:id="@+id/loginPinToggle"
                        android:layout_width="42dp"
                        android:layout_height="42dp"
                        android:layout_gravity="end|center_vertical"
                        android:layout_marginEnd="5dp"
                        android:background="@drawable/bg_button_ghost"
                        android:clickable="true"
                        android:contentDescription="@string/login_show_pin"
                        android:focusable="true"
                        android:padding="10dp"
                        android:src="@drawable/ic_eye"
                        android:tint="@color/text_secondary" />
                </FrameLayout>

                <TextView
                    android:id="@+id/loginError"
                    android:layout_width="match_parent"
                    android:layout_height="wrap_content"
                    android:layout_marginTop="10dp"
                    android:lineSpacingExtra="3dp"
                    android:textColor="@color/danger"
                    android:textSize="12.5sp"
                    android:visibility="gone" />

                <TextView
                    android:id="@+id/loginBtn"
                    android:layout_width="match_parent"
                    android:layout_height="52dp"
                    android:layout_marginTop="18dp"
                    android:background="@drawable/bg_button_primary"
                    android:clickable="true"
                    android:drawableEnd="@drawable/ic_arrow_forward"
                    android:drawablePadding="8dp"
                    android:drawableTint="@color/on_accent"
                    android:focusable="true"
                    android:gravity="center"
                    android:text="@string/login_connect"
                    android:textColor="@color/on_accent"
                    android:textSize="16sp"
                    android:fontFamily="@font/cairo_bold" />

                <CheckBox
                    android:id="@+id/loginRemember"
                    android:layout_width="wrap_content"
                    android:layout_height="wrap_content"
                    android:layout_marginTop="10dp"
                    android:buttonTint="@color/checkbox_tint"
                    android:checked="true"
                    android:text="@string/login_remember"
                    android:textColor="@color/text_secondary"
                    android:textSize="13sp" />

                <ProgressBar
                    android:id="@+id/loginProgress"
                    style="?android:attr/progressBarStyleSmall"
                    android:layout_width="wrap_content"
                    android:layout_height="wrap_content"
                    android:layout_gravity="center_horizontal"
                    android:layout_marginTop="8dp"
                    android:indeterminateTint="@color/primary"
                    android:visibility="gone" />
            </LinearLayout>

            <TextView
                android:layout_width="match_parent"
                android:layout_height="wrap_content"
                android:layout_marginTop="18dp"
                android:layout_marginStart="4dp"
                android:fontFamily="@font/cairo_bold"
                android:text="@string/login_section_online"
                android:textColor="@color/primary"
                android:textSize="13sp" />

            <LinearLayout
                android:id="@+id/loginOnlineCard"
                android:layout_width="match_parent"
                android:layout_height="wrap_content"
                android:layout_marginTop="8dp"
                android:background="@drawable/bg_card"
                android:orientation="vertical"
                android:padding="20dp">

                <TextView
                    android:layout_width="wrap_content"
                    android:layout_height="wrap_content"
                    android:fontFamily="@font/cairo_bold"
                    android:text="@string/online_title"
                    android:textColor="@color/text_primary"
                    android:textSize="16sp" />

                <TextView
                    android:layout_width="match_parent"
                    android:layout_height="wrap_content"
                    android:layout_marginTop="8dp"
                    android:lineSpacingExtra="3dp"
                    android:text="@string/online_desc"
                    android:textColor="@color/text_secondary"
                    android:textSize="13sp" />

                <TextView
                    android:layout_width="wrap_content"
                    android:layout_height="wrap_content"
                    android:layout_marginTop="14dp"
                    android:text="@string/online_code_label"
                    android:textColor="@color/text_secondary"
                    android:textSize="12sp" />

                <EditText
                    android:id="@+id/loginOnlineCode"
                    android:layout_width="match_parent"
                    android:layout_height="wrap_content"
                    android:layout_marginTop="6dp"
                    android:background="@drawable/bg_input"
                    android:fontFamily="@font/jbmono_bold"
                    android:gravity="center"
                    android:hint="@string/online_code_hint"
                    android:imeOptions="actionGo"
                    android:importantForAutofill="no"
                    android:inputType="number"
                    android:layoutDirection="ltr"
                    android:letterSpacing="0.14"
                    android:maxLength="8"
                    android:maxLines="1"
                    android:paddingStart="14dp"
                    android:paddingTop="13dp"
                    android:paddingEnd="14dp"
                    android:paddingBottom="13dp"
                    android:textColor="@color/text_primary"
                    android:textColorHint="@color/text_muted"
                    android:textSize="18sp" />

                <TextView
                    android:id="@+id/loginOnlineError"
                    android:layout_width="match_parent"
                    android:layout_height="wrap_content"
                    android:layout_marginTop="8dp"
                    android:lineSpacingExtra="3dp"
                    android:textColor="@color/danger"
                    android:textSize="12.5sp"
                    android:visibility="gone" />

                <TextView
                    android:id="@+id/loginOpenBot"
                    android:layout_width="match_parent"
                    android:layout_height="50dp"
                    android:layout_marginTop="14dp"
                    android:background="@drawable/bg_button_primary"
                    android:clickable="true"
                    android:focusable="true"
                    android:fontFamily="@font/cairo_bold"
                    android:gravity="center"
                    android:text="@string/online_open_bot"
                    android:textColor="@color/on_accent"
                    android:textSize="15sp" />

                <TextView
                    android:layout_width="match_parent"
                    android:layout_height="wrap_content"
                    android:layout_marginTop="10dp"
                    android:lineSpacingExtra="2dp"
                    android:text="@string/online_note"
                    android:textColor="@color/text_muted"
                    android:textSize="11.5sp" />
            </LinearLayout>

            <LinearLayout
                android:layout_width="match_parent"
                android:layout_height="wrap_content"
                android:layout_marginTop="22dp"
                android:gravity="center"
                android:orientation="horizontal">

                <ImageView
                    android:layout_width="15dp"
                    android:layout_height="15dp"
                    android:contentDescription="@null"
                    android:src="@drawable/ic_shield"
                    android:tint="@color/emerald" />

                <TextView
                    android:layout_width="wrap_content"
                    android:layout_height="wrap_content"
                    android:layout_marginStart="6dp"
                    android:text="@string/login_footer_security"
                    android:textColor="@color/text_muted"
                    android:textSize="11.5sp" />
            </LinearLayout>

            <TextView
                android:layout_width="wrap_content"
                android:layout_height="wrap_content"
                android:layout_marginTop="7dp"
                android:fontFamily="@font/jbmono_regular"
                android:gravity="center"
                android:text="@string/login_footer_meta"
                android:textColor="@color/text_muted"
                android:textSize="10.5sp" />
        </LinearLayout>
    </ScrollView>

    <!-- ============================= MAIN ============================= -->
    <LinearLayout
        android:id="@+id/mainRoot"
        android:layout_width="match_parent"
        android:layout_height="match_parent"
        android:orientation="vertical"
        android:visibility="gone">

        <LinearLayout
            android:layout_width="match_parent"
            android:layout_height="56dp"
            android:background="@drawable/bg_header"
            android:gravity="center_vertical"
            android:orientation="horizontal"
            android:paddingStart="14dp"
            android:paddingEnd="8dp">

            <LinearLayout
                android:id="@+id/connectionPill"
                android:layout_width="wrap_content"
                android:layout_height="32dp"
                android:background="@drawable/bg_pill"
                android:clickable="true"
                android:focusable="true"
                android:gravity="center_vertical"
                android:orientation="horizontal"
                android:paddingStart="10dp"
                android:paddingEnd="10dp">

                <View
                    android:id="@+id/statusDot"
                    android:layout_width="8dp"
                    android:layout_height="8dp"
                    android:background="@drawable/bg_dot_idle" />

                <TextView
                    android:id="@+id/statusText"
                    android:layout_width="wrap_content"
                    android:layout_height="wrap_content"
                    android:layout_marginStart="6dp"
                    android:text="@string/status_offline"
                    android:textColor="@color/text_secondary"
                    android:textSize="12sp"
                    android:fontFamily="@font/cairo_bold" />
            </LinearLayout>

            <TextView
                android:id="@+id/topHostname"
                android:layout_width="0dp"
                android:layout_height="wrap_content"
                android:layout_marginStart="10dp"
                android:layout_weight="1"
                android:ellipsize="end"
                android:fontFamily="@font/jbmono_bold"
                android:gravity="start|center_vertical"
                android:layoutDirection="ltr"
                android:maxLines="1"
                android:text="PC Remote"
                android:textColor="@color/text_primary"
                android:textDirection="ltr"
                android:textSize="14sp" />

            <ImageView
                android:id="@+id/settingsBtn"
                android:layout_width="40dp"
                android:layout_height="40dp"
                android:layout_marginStart="4dp"
                android:background="@drawable/bg_button_ghost"
                android:clickable="true"
                android:contentDescription="@string/settings_title"
                android:focusable="true"
                android:padding="9dp"
                android:src="@drawable/ic_settings"
                android:tint="@color/text_secondary" />
        </LinearLayout>

        <FrameLayout
            android:id="@+id/contentContainer"
            android:layout_width="match_parent"
            android:layout_height="0dp"
            android:layout_weight="1">

            <include layout="@layout/view_dashboard" />

            <include layout="@layout/view_processes" />

            <include layout="@layout/view_disks" />

            <include layout="@layout/view_remote" />

            <include layout="@layout/view_terminal" />
        </FrameLayout>

        <LinearLayout
            android:id="@+id/bottomNav"
            android:layout_width="match_parent"
            android:layout_height="64dp"
            android:background="@drawable/bg_bottom_nav"
            android:gravity="center_vertical"
            android:orientation="horizontal"
            android:paddingStart="4dp"
            android:paddingEnd="4dp">

            <LinearLayout
                android:id="@+id/tabDashboard"
                android:layout_width="0dp"
                android:layout_height="match_parent"
                android:layout_weight="1"
                android:background="?android:attr/selectableItemBackgroundBorderless"
                android:clickable="true"
                android:focusable="true"
                android:gravity="center"
                android:orientation="vertical">

                <ImageView
                    android:id="@+id/tabDashboardIcon"
                    android:layout_width="23dp"
                    android:layout_height="23dp"
                    android:contentDescription="@null"
                    android:src="@drawable/ic_home"
                    android:tint="@color/primary" />

                <TextView
                    android:id="@+id/tabDashboardLabel"
                    android:layout_width="wrap_content"
                    android:layout_height="wrap_content"
                    android:layout_marginTop="3dp"
                    android:text="@string/tab_home"
                    android:textColor="@color/primary"
                    android:textSize="10sp"
                    android:fontFamily="@font/cairo_bold" />
            </LinearLayout>

            <LinearLayout
                android:id="@+id/tabProcesses"
                android:layout_width="0dp"
                android:layout_height="match_parent"
                android:layout_weight="1"
                android:background="?android:attr/selectableItemBackgroundBorderless"
                android:clickable="true"
                android:focusable="true"
                android:gravity="center"
                android:orientation="vertical">

                <ImageView
                    android:id="@+id/tabProcessesIcon"
                    android:layout_width="23dp"
                    android:layout_height="23dp"
                    android:contentDescription="@null"
                    android:src="@drawable/ic_list"
                    android:tint="@color/text_secondary" />

                <TextView
                    android:id="@+id/tabProcessesLabel"
                    android:layout_width="wrap_content"
                    android:layout_height="wrap_content"
                    android:layout_marginTop="3dp"
                    android:text="@string/tab_processes"
                    android:textColor="@color/text_secondary"
                    android:textSize="10sp" />
            </LinearLayout>

            <LinearLayout
                android:id="@+id/tabDisks"
                android:layout_width="0dp"
                android:layout_height="match_parent"
                android:layout_weight="1"
                android:background="?android:attr/selectableItemBackgroundBorderless"
                android:clickable="true"
                android:focusable="true"
                android:gravity="center"
                android:orientation="vertical">

                <ImageView
                    android:id="@+id/tabDisksIcon"
                    android:layout_width="23dp"
                    android:layout_height="23dp"
                    android:contentDescription="@null"
                    android:src="@drawable/ic_disks"
                    android:tint="@color/text_secondary" />

                <TextView
                    android:id="@+id/tabDisksLabel"
                    android:layout_width="wrap_content"
                    android:layout_height="wrap_content"
                    android:layout_marginTop="3dp"
                    android:text="@string/tab_disks"
                    android:textColor="@color/text_secondary"
                    android:textSize="10sp" />
            </LinearLayout>

            <LinearLayout
                android:id="@+id/tabRemote"
                android:layout_width="0dp"
                android:layout_height="match_parent"
                android:layout_weight="1"
                android:background="?android:attr/selectableItemBackgroundBorderless"
                android:clickable="true"
                android:focusable="true"
                android:gravity="center"
                android:orientation="vertical">

                <ImageView
                    android:id="@+id/tabRemoteIcon"
                    android:layout_width="23dp"
                    android:layout_height="23dp"
                    android:contentDescription="@null"
                    android:src="@drawable/ic_monitor"
                    android:tint="@color/text_secondary" />

                <TextView
                    android:id="@+id/tabRemoteLabel"
                    android:layout_width="wrap_content"
                    android:layout_height="wrap_content"
                    android:layout_marginTop="3dp"
                    android:text="@string/tab_remote"
                    android:textColor="@color/text_secondary"
                    android:textSize="10sp" />
            </LinearLayout>

            <LinearLayout
                android:id="@+id/tabTerminal"
                android:layout_width="0dp"
                android:layout_height="match_parent"
                android:layout_weight="1"
                android:background="?android:attr/selectableItemBackgroundBorderless"
                android:clickable="true"
                android:focusable="true"
                android:gravity="center"
                android:orientation="vertical">

                <ImageView
                    android:id="@+id/tabTerminalIcon"
                    android:layout_width="23dp"
                    android:layout_height="23dp"
                    android:contentDescription="@null"
                    android:src="@drawable/ic_terminal"
                    android:tint="@color/text_secondary" />

                <TextView
                    android:id="@+id/tabTerminalLabel"
                    android:layout_width="wrap_content"
                    android:layout_height="wrap_content"
                    android:layout_marginTop="3dp"
                    android:text="@string/tab_terminal"
                    android:textColor="@color/text_secondary"
                    android:textSize="10sp" />
            </LinearLayout>
        </LinearLayout>
    </LinearLayout>

    <!-- ===================== OVERLAYS (sheet / dialogs / toast) ===================== -->
    <FrameLayout
        android:id="@+id/overlayRoot"
        android:layout_width="match_parent"
        android:layout_height="match_parent"
        android:clipChildren="false">

        <include layout="@layout/dialog_settings" />

        <include layout="@layout/dialog_language" />

        <include layout="@layout/dialog_confirm" />

        <include layout="@layout/dialog_keyboard" />

        <TextView
            android:id="@+id/toastPill"
            android:layout_width="wrap_content"
            android:layout_height="wrap_content"
            android:layout_gravity="bottom|center_horizontal"
            android:layout_marginStart="24dp"
            android:layout_marginEnd="24dp"
            android:layout_marginBottom="90dp"
            android:background="@drawable/bg_pill"
            android:elevation="8dp"
            android:gravity="center"
            android:maxWidth="320dp"
            android:paddingStart="16dp"
            android:paddingTop="11dp"
            android:paddingEnd="16dp"
            android:paddingBottom="11dp"
            android:textColor="@color/text_primary"
            android:textSize="13sp"
            android:visibility="gone" />
    </FrameLayout>
</FrameLayout>
```
### `res/layout/dialog_confirm.xml`

<!-- FILE: android/app/src/main/res/layout/dialog_confirm.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<!-- Custom rounded confirmation modal. -->
<FrameLayout xmlns:android="http://schemas.android.com/apk/res/android"
    android:id="@+id/confirmOverlay"
    android:layout_width="match_parent"
    android:layout_height="match_parent"
    android:clickable="true"
    android:focusable="true"
    android:visibility="gone">

    <View
        android:id="@+id/confirmScrim"
        android:layout_width="match_parent"
        android:layout_height="match_parent"
        android:background="#99000000"
        android:clickable="true"
        android:focusable="true" />

    <LinearLayout
        android:id="@+id/confirmCard"
        android:layout_width="match_parent"
        android:layout_height="wrap_content"
        android:layout_gravity="center"
        android:layout_marginStart="24dp"
        android:layout_marginEnd="24dp"
        android:background="@drawable/bg_dialog_card"
        android:gravity="center_horizontal"
        android:orientation="vertical"
        android:padding="20dp">

        <FrameLayout
            android:layout_width="50dp"
            android:layout_height="50dp"
            android:background="@drawable/bg_circle_amber_oval">

            <ImageView
                android:layout_width="24dp"
                android:layout_height="24dp"
                android:layout_gravity="center"
                android:contentDescription="@null"
                android:src="@drawable/ic_warning"
                android:tint="@color/warning" />
        </FrameLayout>

        <TextView
            android:id="@+id/confirmTitle"
            android:layout_width="match_parent"
            android:layout_height="wrap_content"
            android:layout_marginTop="14dp"
            android:gravity="center"
            android:textColor="@color/text_primary"
            android:textSize="17sp"
            android:fontFamily="@font/cairo_bold" />

        <TextView
            android:id="@+id/confirmMessage"
            android:layout_width="match_parent"
            android:layout_height="wrap_content"
            android:layout_marginTop="8dp"
            android:gravity="center"
            android:lineSpacingExtra="2dp"
            android:textColor="@color/text_secondary"
            android:textSize="13sp" />

        <LinearLayout
            android:layout_width="match_parent"
            android:layout_height="wrap_content"
            android:layout_marginTop="18dp"
            android:orientation="horizontal">

            <TextView
                android:id="@+id/confirmCancel"
                android:layout_width="0dp"
                android:layout_height="46dp"
                android:layout_weight="1"
                android:background="@drawable/bg_button_surface"
                android:clickable="true"
                android:focusable="true"
                android:gravity="center"
                android:text="@string/cancel"
                android:textColor="@color/text_primary"
                android:textSize="14sp"
                android:fontFamily="@font/cairo_bold" />

            <TextView
                android:id="@+id/confirmOk"
                android:layout_width="0dp"
                android:layout_height="46dp"
                android:layout_marginStart="10dp"
                android:layout_weight="1"
                android:background="@drawable/bg_button_danger"
                android:clickable="true"
                android:focusable="true"
                android:gravity="center"
                android:text="@string/cancel"
                android:textColor="@color/white"
                android:textSize="14sp"
                android:fontFamily="@font/cairo_bold" />
        </LinearLayout>
    </LinearLayout>
</FrameLayout>
```
### `res/layout/dialog_keyboard.xml`

<!-- FILE: android/app/src/main/res/layout/dialog_keyboard.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<!-- Modal card for typing text to send/paste on the PC. -->
<FrameLayout xmlns:android="http://schemas.android.com/apk/res/android"
    android:id="@+id/keyboardOverlay"
    android:layout_width="match_parent"
    android:layout_height="match_parent"
    android:clickable="true"
    android:focusable="true"
    android:visibility="gone">

    <View
        android:id="@+id/keyboardScrim"
        android:layout_width="match_parent"
        android:layout_height="match_parent"
        android:background="#99000000"
        android:clickable="true"
        android:focusable="true" />

    <LinearLayout
        android:id="@+id/keyboardCard"
        android:layout_width="match_parent"
        android:layout_height="wrap_content"
        android:layout_gravity="center"
        android:layout_marginStart="20dp"
        android:layout_marginEnd="20dp"
        android:background="@drawable/bg_dialog_card"
        android:orientation="vertical"
        android:padding="18dp">

        <TextView
            android:layout_width="match_parent"
            android:layout_height="wrap_content"
            android:text="@string/kb_dialog_title"
            android:textColor="@color/text_primary"
            android:textSize="16sp"
            android:fontFamily="@font/cairo_bold" />

        <TextView
            android:layout_width="match_parent"
            android:layout_height="wrap_content"
            android:layout_marginTop="6dp"
            android:lineSpacingExtra="2dp"
            android:text="@string/kb_dialog_desc"
            android:textColor="@color/text_secondary"
            android:textSize="12.5sp" />

        <EditText
            android:id="@+id/keyboardInput"
            android:layout_width="match_parent"
            android:layout_height="wrap_content"
            android:layout_marginTop="12dp"
            android:background="@drawable/bg_input"
            android:fontFamily="@font/cairo_regular"
            android:hint="@string/kb_dialog_hint"
            android:imeOptions="actionSend"
            android:importantForAutofill="no"
            android:inputType="text"
            android:maxLength="2000"
            android:maxLines="1"
            android:paddingStart="14dp"
            android:paddingTop="13dp"
            android:paddingEnd="14dp"
            android:paddingBottom="13dp"
            android:textColor="@color/text_primary"
            android:textColorHint="@color/text_muted"
            android:textSize="15sp" />

        <LinearLayout
            android:layout_width="match_parent"
            android:layout_height="wrap_content"
            android:layout_marginTop="14dp"
            android:orientation="horizontal">

            <TextView
                android:id="@+id/kbClose"
                android:layout_width="0dp"
                android:layout_height="46dp"
                android:layout_weight="1"
                android:background="@drawable/bg_button_surface"
                android:clickable="true"
                android:focusable="true"
                android:gravity="center"
                android:text="@string/close"
                android:textColor="@color/text_primary"
                android:textSize="14sp"
                android:fontFamily="@font/cairo_bold" />

            <TextView
                android:id="@+id/kbSend"
                android:layout_width="0dp"
                android:layout_height="46dp"
                android:layout_marginStart="10dp"
                android:layout_weight="1"
                android:background="@drawable/bg_button_primary"
                android:clickable="true"
                android:focusable="true"
                android:gravity="center"
                android:text="@string/send"
                android:textColor="@color/on_accent"
                android:textSize="14sp"
                android:fontFamily="@font/cairo_bold" />
        </LinearLayout>
    </LinearLayout>
</FrameLayout>
```
### `res/layout/dialog_language.xml`

<!-- FILE: android/app/src/main/res/layout/dialog_language.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<!-- Language chooser modal (opened from the settings sheet or login chip). -->
<FrameLayout xmlns:android="http://schemas.android.com/apk/res/android"
    android:id="@+id/languageOverlay"
    android:layout_width="match_parent"
    android:layout_height="match_parent"
    android:clickable="true"
    android:focusable="true"
    android:visibility="gone">

    <View
        android:id="@+id/languageScrim"
        android:layout_width="match_parent"
        android:layout_height="match_parent"
        android:background="#99000000"
        android:clickable="true"
        android:focusable="true" />

    <LinearLayout
        android:id="@+id/languageCard"
        android:layout_width="match_parent"
        android:layout_height="wrap_content"
        android:layout_gravity="center"
        android:layout_marginStart="26dp"
        android:layout_marginEnd="26dp"
        android:background="@drawable/bg_dialog_card"
        android:orientation="vertical"
        android:padding="18dp">

        <TextView
            android:layout_width="match_parent"
            android:layout_height="wrap_content"
            android:text="@string/language_title"
            android:textColor="@color/text_primary"
            android:textSize="16sp"
            android:fontFamily="@font/cairo_bold" />

        <LinearLayout
            android:id="@+id/langOptionSystem"
            android:layout_width="match_parent"
            android:layout_height="wrap_content"
            android:layout_marginTop="12dp"
            android:background="@drawable/bg_card_soft"
            android:clickable="true"
            android:focusable="true"
            android:gravity="center_vertical"
            android:orientation="horizontal"
            android:padding="14dp">

            <TextView
                android:layout_width="0dp"
                android:layout_height="wrap_content"
                android:layout_weight="1"
                android:text="@string/lang_system"
                android:textColor="@color/text_primary"
                android:textSize="14sp" />

            <ImageView
                android:id="@+id/langCheckSystem"
                android:layout_width="20dp"
                android:layout_height="20dp"
                android:contentDescription="@null"
                android:src="@drawable/ic_check"
                android:tint="@color/primary" />
        </LinearLayout>

        <LinearLayout
            android:id="@+id/langOptionArabic"
            android:layout_width="match_parent"
            android:layout_height="wrap_content"
            android:layout_marginTop="8dp"
            android:background="@drawable/bg_card_soft"
            android:clickable="true"
            android:focusable="true"
            android:gravity="center_vertical"
            android:orientation="horizontal"
            android:padding="14dp">

            <TextView
                android:layout_width="0dp"
                android:layout_height="wrap_content"
                android:layout_weight="1"
                android:text="@string/lang_arabic"
                android:textColor="@color/text_primary"
                android:textSize="14sp" />

            <ImageView
                android:id="@+id/langCheckArabic"
                android:layout_width="20dp"
                android:layout_height="20dp"
                android:contentDescription="@null"
                android:src="@drawable/ic_check"
                android:tint="@color/primary" />
        </LinearLayout>

        <LinearLayout
            android:id="@+id/langOptionEnglish"
            android:layout_width="match_parent"
            android:layout_height="wrap_content"
            android:layout_marginTop="8dp"
            android:background="@drawable/bg_card_soft"
            android:clickable="true"
            android:focusable="true"
            android:gravity="center_vertical"
            android:orientation="horizontal"
            android:padding="14dp">

            <TextView
                android:layout_width="0dp"
                android:layout_height="wrap_content"
                android:layout_weight="1"
                android:text="@string/lang_english"
                android:textColor="@color/text_primary"
                android:textSize="14sp" />

            <ImageView
                android:id="@+id/langCheckEnglish"
                android:layout_width="20dp"
                android:layout_height="20dp"
                android:contentDescription="@null"
                android:src="@drawable/ic_check"
                android:tint="@color/primary" />
        </LinearLayout>

        <TextView
            android:id="@+id/langCancel"
            android:layout_width="match_parent"
            android:layout_height="46dp"
            android:layout_marginTop="14dp"
            android:background="@drawable/bg_button_surface"
            android:clickable="true"
            android:focusable="true"
            android:gravity="center"
            android:text="@string/cancel"
            android:textColor="@color/text_primary"
            android:textSize="14sp"
            android:fontFamily="@font/cairo_bold" />
    </LinearLayout>
</FrameLayout>
```
### `res/layout/dialog_settings.xml`

<!-- FILE: android/app/src/main/res/layout/dialog_settings.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<!-- Bottom-sheet settings modal. -->
<FrameLayout xmlns:android="http://schemas.android.com/apk/res/android"
    android:id="@+id/settingsOverlay"
    android:layout_width="match_parent"
    android:layout_height="match_parent"
    android:clickable="true"
    android:focusable="true"
    android:visibility="gone">

    <View
        android:id="@+id/settingsScrim"
        android:layout_width="match_parent"
        android:layout_height="match_parent"
        android:background="#99000000"
        android:clickable="true"
        android:focusable="true" />

    <LinearLayout
        android:id="@+id/settingsSheet"
        android:layout_width="match_parent"
        android:layout_height="wrap_content"
        android:layout_gravity="bottom"
        android:background="@drawable/bg_sheet"
        android:orientation="vertical"
        android:paddingStart="20dp"
        android:paddingTop="16dp"
        android:paddingEnd="20dp"
        android:paddingBottom="20dp">

        <View
            android:layout_width="38dp"
            android:layout_height="4dp"
            android:layout_gravity="center_horizontal"
            android:alpha="0.4"
            android:background="@drawable/bg_nav_indicator" />

        <TextView
            android:layout_width="match_parent"
            android:layout_height="wrap_content"
            android:layout_marginTop="14dp"
            android:text="@string/settings_title"
            android:textColor="@color/text_primary"
            android:textSize="17sp"
            android:fontFamily="@font/cairo_bold" />

        <!-- Device -->
        <LinearLayout
            android:layout_width="match_parent"
            android:layout_height="wrap_content"
            android:layout_marginTop="14dp"
            android:background="@drawable/bg_card_soft"
            android:gravity="center_vertical"
            android:orientation="horizontal"
            android:padding="12dp">

            <ImageView
                android:layout_width="36dp"
                android:layout_height="36dp"
                android:background="@drawable/bg_circle_cyan"
                android:contentDescription="@null"
                android:padding="8dp"
                android:src="@drawable/ic_monitor"
                android:tint="@color/primary" />

            <LinearLayout
                android:layout_width="0dp"
                android:layout_height="wrap_content"
                android:layout_marginStart="12dp"
                android:layout_weight="1"
                android:orientation="vertical">

                <TextView
                    android:layout_width="match_parent"
                    android:layout_height="wrap_content"
                    android:text="@string/settings_host_label"
                    android:textColor="@color/text_muted"
                    android:textSize="11sp" />

                <TextView
                    android:id="@+id/sheetHost"
                    android:layout_width="match_parent"
                    android:layout_height="wrap_content"
                    android:layout_marginTop="2dp"
                    android:ellipsize="end"
                    android:fontFamily="@font/jbmono_bold"
                    android:gravity="start"
                    android:layoutDirection="ltr"
                    android:maxLines="1"
                    android:text="—"
                    android:textColor="@color/text_primary"
                    android:textDirection="ltr"
                    android:textSize="14sp" />
            </LinearLayout>
        </LinearLayout>

        <!-- Address -->
        <LinearLayout
            android:layout_width="match_parent"
            android:layout_height="wrap_content"
            android:layout_marginTop="8dp"
            android:background="@drawable/bg_card_soft"
            android:gravity="center_vertical"
            android:orientation="horizontal"
            android:padding="12dp">

            <ImageView
                android:layout_width="36dp"
                android:layout_height="36dp"
                android:background="@drawable/bg_circle_cyan"
                android:contentDescription="@null"
                android:padding="8dp"
                android:src="@drawable/ic_link"
                android:tint="@color/primary" />

            <LinearLayout
                android:layout_width="0dp"
                android:layout_height="wrap_content"
                android:layout_marginStart="12dp"
                android:layout_weight="1"
                android:orientation="vertical">

                <TextView
                    android:layout_width="match_parent"
                    android:layout_height="wrap_content"
                    android:text="@string/settings_address_label"
                    android:textColor="@color/text_muted"
                    android:textSize="11sp" />

                <TextView
                    android:id="@+id/sheetAddress"
                    android:layout_width="match_parent"
                    android:layout_height="wrap_content"
                    android:layout_marginTop="2dp"
                    android:ellipsize="end"
                    android:fontFamily="@font/jbmono_regular"
                    android:gravity="start"
                    android:layoutDirection="ltr"
                    android:maxLines="1"
                    android:text="—"
                    android:textColor="@color/text_primary"
                    android:textDirection="ltr"
                    android:textSize="13sp" />
            </LinearLayout>
        </LinearLayout>

        <!-- Version -->
        <LinearLayout
            android:layout_width="match_parent"
            android:layout_height="wrap_content"
            android:layout_marginTop="8dp"
            android:background="@drawable/bg_card_soft"
            android:gravity="center_vertical"
            android:orientation="horizontal"
            android:padding="12dp">

            <ImageView
                android:layout_width="36dp"
                android:layout_height="36dp"
                android:background="@drawable/bg_circle_cyan"
                android:contentDescription="@null"
                android:padding="8dp"
                android:src="@drawable/ic_tag"
                android:tint="@color/primary" />

            <LinearLayout
                android:layout_width="0dp"
                android:layout_height="wrap_content"
                android:layout_marginStart="12dp"
                android:layout_weight="1"
                android:orientation="vertical">

                <TextView
                    android:layout_width="match_parent"
                    android:layout_height="wrap_content"
                    android:text="@string/settings_version_label"
                    android:textColor="@color/text_muted"
                    android:textSize="11sp" />

                <TextView
                    android:id="@+id/sheetVersion"
                    android:layout_width="match_parent"
                    android:layout_height="wrap_content"
                    android:layout_marginTop="2dp"
                    android:fontFamily="@font/jbmono_bold"
                    android:text="—"
                    android:textColor="@color/text_primary"
                    android:textSize="13sp" />
            </LinearLayout>
        </LinearLayout>

        <!-- Language (opens the language chooser) -->
        <LinearLayout
            android:id="@+id/sheetLanguageRow"
            android:layout_width="match_parent"
            android:layout_height="wrap_content"
            android:layout_marginTop="8dp"
            android:background="@drawable/bg_card_soft"
            android:clickable="true"
            android:focusable="true"
            android:gravity="center_vertical"
            android:orientation="horizontal"
            android:padding="12dp">

            <ImageView
                android:layout_width="36dp"
                android:layout_height="36dp"
                android:background="@drawable/bg_circle_cyan"
                android:contentDescription="@null"
                android:padding="8dp"
                android:src="@drawable/ic_language"
                android:tint="@color/primary" />

            <LinearLayout
                android:layout_width="0dp"
                android:layout_height="wrap_content"
                android:layout_marginStart="12dp"
                android:layout_weight="1"
                android:orientation="vertical">

                <TextView
                    android:layout_width="match_parent"
                    android:layout_height="wrap_content"
                    android:text="@string/settings_language"
                    android:textColor="@color/text_muted"
                    android:textSize="11sp" />

                <TextView
                    android:id="@+id/sheetLanguageValue"
                    android:layout_width="match_parent"
                    android:layout_height="wrap_content"
                    android:layout_marginTop="2dp"
                    android:text="@string/lang_system"
                    android:textColor="@color/text_primary"
                    android:textSize="13sp"
                    android:fontFamily="@font/cairo_bold" />
            </LinearLayout>

            <ImageView
                android:layout_width="18dp"
                android:layout_height="18dp"
                android:contentDescription="@null"
                android:src="@drawable/ic_chevron_right"
                android:tint="@color/text_muted" />
        </LinearLayout>

        <TextView
            android:id="@+id/sheetChangeConnection"
            android:layout_width="match_parent"
            android:layout_height="50dp"
            android:layout_marginTop="16dp"
            android:background="@drawable/bg_button_surface_danger"
            android:clickable="true"
            android:focusable="true"
            android:gravity="center"
            android:text="@string/settings_change_connection"
            android:textColor="@color/danger"
            android:textSize="14sp"
            android:fontFamily="@font/cairo_bold" />

        <TextView
            android:id="@+id/sheetClose"
            android:layout_width="match_parent"
            android:layout_height="48dp"
            android:layout_marginTop="10dp"
            android:background="@drawable/bg_button_surface"
            android:clickable="true"
            android:focusable="true"
            android:gravity="center"
            android:text="@string/close"
            android:textColor="@color/text_primary"
            android:textSize="14sp"
            android:fontFamily="@font/cairo_bold" />
    </LinearLayout>
</FrameLayout>
```
### `res/layout/item_disk.xml`

<!-- FILE: android/app/src/main/res/layout/item_disk.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<LinearLayout xmlns:android="http://schemas.android.com/apk/res/android"
    android:layout_width="match_parent"
    android:layout_height="wrap_content"
    android:layout_marginBottom="12dp"
    android:background="@drawable/bg_card"
    android:orientation="vertical"
    android:padding="16dp">

    <LinearLayout
        android:layout_width="match_parent"
        android:layout_height="wrap_content"
        android:gravity="center_vertical"
        android:orientation="horizontal">

        <TextView
            android:id="@+id/diskIcon"
            android:layout_width="42dp"
            android:layout_height="42dp"
            android:background="@drawable/bg_circle_cyan"
            android:fontFamily="@font/jbmono_bold"
            android:gravity="center"
            android:layoutDirection="ltr"
            android:text="C:"
            android:textColor="@color/primary"
            android:textSize="14sp" />

        <LinearLayout
            android:layout_width="0dp"
            android:layout_height="wrap_content"
            android:layout_marginStart="12dp"
            android:layout_weight="1"
            android:orientation="vertical">

            <LinearLayout
                android:layout_width="match_parent"
                android:layout_height="wrap_content"
                android:gravity="center_vertical"
                android:orientation="horizontal">

                <TextView
                    android:id="@+id/diskLabel"
                    android:layout_width="0dp"
                    android:layout_height="wrap_content"
                    android:layout_weight="1"
                    android:ellipsize="end"
                    android:maxLines="1"
                    android:text="Windows"
                    android:textColor="@color/text_primary"
                    android:textSize="15sp"
                    android:fontFamily="@font/cairo_bold" />

                <TextView
                    android:id="@+id/diskRemovable"
                    android:layout_width="wrap_content"
                    android:layout_height="wrap_content"
                    android:layout_marginStart="6dp"
                    android:background="@drawable/bg_chip_warning"
                    android:fontFamily="@font/cairo_semibold"
                    android:paddingStart="7dp"
                    android:paddingTop="2dp"
                    android:paddingEnd="7dp"
                    android:paddingBottom="2dp"
                    android:text="@string/disk_removable_chip"
                    android:textColor="@color/warning"
                    android:textSize="10sp"
                    android:visibility="gone" />
            </LinearLayout>

            <TextView
                android:id="@+id/diskSub"
                android:layout_width="match_parent"
                android:layout_height="wrap_content"
                android:layout_marginTop="3dp"
                android:ellipsize="end"
                android:maxLines="1"
                android:text="NTFS"
                android:textColor="@color/text_secondary"
                android:textSize="11.5sp" />
        </LinearLayout>

        <TextView
            android:id="@+id/diskPercent"
            android:layout_width="wrap_content"
            android:layout_height="wrap_content"
            android:layout_marginStart="10dp"
            android:fontFamily="@font/jbmono_bold"
            android:text="0%"
            android:textColor="@color/emerald_bright"
            android:textSize="20sp" />
    </LinearLayout>

    <ProgressBar
        android:id="@+id/diskBar"
        style="?android:attr/progressBarStyleHorizontal"
        android:layout_width="match_parent"
        android:layout_height="8dp"
        android:layout_marginTop="13dp"
        android:max="100"
        android:progress="0"
        android:progressDrawable="@drawable/progress_emerald" />

    <LinearLayout
        android:layout_width="match_parent"
        android:layout_height="wrap_content"
        android:layout_marginTop="12dp"
        android:baselineAligned="false"
        android:orientation="horizontal">

        <LinearLayout
            android:layout_width="0dp"
            android:layout_height="wrap_content"
            android:layout_weight="1"
            android:orientation="vertical">

            <TextView
                android:layout_width="wrap_content"
                android:layout_height="wrap_content"
                android:text="@string/disk_label_used"
                android:textColor="@color/text_muted"
                android:textSize="10sp" />

            <TextView
                android:id="@+id/diskUsed"
                android:layout_width="wrap_content"
                android:layout_height="wrap_content"
                android:layout_marginTop="2dp"
                android:fontFamily="@font/jbmono_bold"
                android:text="—"
                android:textColor="@color/text_primary"
                android:textSize="12sp" />
        </LinearLayout>

        <LinearLayout
            android:layout_width="0dp"
            android:layout_height="wrap_content"
            android:layout_weight="1"
            android:gravity="center_horizontal"
            android:orientation="vertical">

            <TextView
                android:layout_width="wrap_content"
                android:layout_height="wrap_content"
                android:text="@string/disk_label_free"
                android:textColor="@color/text_muted"
                android:textSize="10sp" />

            <TextView
                android:id="@+id/diskFree"
                android:layout_width="wrap_content"
                android:layout_height="wrap_content"
                android:layout_marginTop="2dp"
                android:fontFamily="@font/jbmono_bold"
                android:text="—"
                android:textColor="@color/text_primary"
                android:textSize="12sp" />
        </LinearLayout>

        <LinearLayout
            android:layout_width="0dp"
            android:layout_height="wrap_content"
            android:layout_weight="1"
            android:gravity="end"
            android:orientation="vertical">

            <TextView
                android:layout_width="wrap_content"
                android:layout_height="wrap_content"
                android:text="@string/disk_label_total"
                android:textColor="@color/text_muted"
                android:textSize="10sp" />

            <TextView
                android:id="@+id/diskTotal"
                android:layout_width="wrap_content"
                android:layout_height="wrap_content"
                android:layout_marginTop="2dp"
                android:fontFamily="@font/jbmono_bold"
                android:text="—"
                android:textColor="@color/text_primary"
                android:textSize="12sp" />
        </LinearLayout>
    </LinearLayout>
</LinearLayout>
```
### `res/layout/item_process.xml`

<!-- FILE: android/app/src/main/res/layout/item_process.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<LinearLayout xmlns:android="http://schemas.android.com/apk/res/android"
    android:layout_width="match_parent"
    android:layout_height="wrap_content"
    android:orientation="vertical"
    android:paddingBottom="8dp">

    <LinearLayout
        android:layout_width="match_parent"
        android:layout_height="wrap_content"
        android:background="@drawable/bg_card"
        android:gravity="center_vertical"
        android:orientation="horizontal"
        android:paddingStart="13dp"
        android:paddingTop="11dp"
        android:paddingEnd="10dp"
        android:paddingBottom="11dp">

        <LinearLayout
            android:layout_width="0dp"
            android:layout_height="wrap_content"
            android:layout_weight="1"
            android:orientation="vertical">

            <LinearLayout
                android:layout_width="match_parent"
                android:layout_height="wrap_content"
                android:gravity="center_vertical"
                android:orientation="horizontal">

                <TextView
                    android:id="@+id/procName"
                    android:layout_width="0dp"
                    android:layout_height="wrap_content"
                    android:layout_weight="1"
                    android:ellipsize="end"
                    android:maxLines="1"
                    android:text="process.exe"
                    android:textColor="@color/text_primary"
                    android:textSize="14sp"
                    android:fontFamily="@font/cairo_bold" />

                <LinearLayout
                    android:id="@+id/procProtectedBadge"
                    android:layout_width="wrap_content"
                    android:layout_height="wrap_content"
                    android:layout_marginStart="6dp"
                    android:background="@drawable/bg_chip_warning"
                    android:gravity="center_vertical"
                    android:orientation="horizontal"
                    android:paddingStart="6dp"
                    android:paddingTop="2dp"
                    android:paddingEnd="6dp"
                    android:paddingBottom="2dp"
                    android:visibility="gone">

                    <ImageView
                        android:layout_width="11dp"
                        android:layout_height="11dp"
                        android:contentDescription="@null"
                        android:src="@drawable/ic_lock"
                        android:tint="@color/warning" />

                    <TextView
                        android:layout_width="wrap_content"
                        android:layout_height="wrap_content"
                        android:layout_marginStart="3dp"
                        android:fontFamily="@font/cairo_semibold"
                        android:text="@string/proc_protected_chip"
                        android:textColor="@color/warning"
                        android:textSize="10sp" />
                </LinearLayout>
            </LinearLayout>

            <TextView
                android:id="@+id/procMeta"
                android:layout_width="match_parent"
                android:layout_height="wrap_content"
                android:layout_marginTop="4dp"
                android:ellipsize="end"
                android:maxLines="1"
                android:text="PID 0"
                android:textColor="@color/text_muted"
                android:textSize="11sp" />
        </LinearLayout>

        <TextView
            android:id="@+id/procKill"
            android:layout_width="wrap_content"
            android:layout_height="wrap_content"
            android:layout_marginStart="8dp"
            android:background="@drawable/bg_button_surface_danger"
            android:clickable="true"
            android:focusable="true"
            android:gravity="center"
            android:minWidth="56dp"
            android:paddingStart="12dp"
            android:paddingTop="9dp"
            android:paddingEnd="12dp"
            android:paddingBottom="9dp"
            android:text="@string/proc_kill"
            android:textColor="@color/danger"
            android:textSize="12sp"
            android:fontFamily="@font/cairo_bold" />

        <ImageView
            android:id="@+id/procKillLock"
            android:layout_width="38dp"
            android:layout_height="38dp"
            android:layout_marginStart="8dp"
            android:background="@drawable/bg_chip"
            android:contentDescription="@string/proc_protected"
            android:padding="9dp"
            android:src="@drawable/ic_lock"
            android:tint="@color/text_secondary"
            android:visibility="gone" />
    </LinearLayout>
</LinearLayout>
```
### `res/layout/view_dashboard.xml`

<!-- FILE: android/app/src/main/res/layout/view_dashboard.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<ScrollView xmlns:android="http://schemas.android.com/apk/res/android"
    android:id="@+id/dashboardView"
    android:layout_width="match_parent"
    android:layout_height="match_parent"
    android:clipToPadding="false"
    android:scrollbars="none"
    android:visibility="gone">

    <LinearLayout
        android:layout_width="match_parent"
        android:layout_height="wrap_content"
        android:orientation="vertical"
        android:paddingStart="14dp"
        android:paddingTop="12dp"
        android:paddingEnd="14dp"
        android:paddingBottom="26dp">

        <!-- Device card -->
        <LinearLayout
            android:layout_width="match_parent"
            android:layout_height="wrap_content"
            android:background="@drawable/bg_card"
            android:orientation="vertical"
            android:padding="16dp">

            <LinearLayout
                android:layout_width="match_parent"
                android:layout_height="wrap_content"
                android:gravity="center_vertical"
                android:orientation="horizontal">

                <ImageView
                    android:layout_width="42dp"
                    android:layout_height="42dp"
                    android:background="@drawable/bg_circle_cyan"
                    android:contentDescription="@null"
                    android:padding="10dp"
                    android:src="@drawable/ic_monitor"
                    android:tint="@color/primary" />

                <LinearLayout
                    android:layout_width="0dp"
                    android:layout_height="wrap_content"
                    android:layout_marginStart="12dp"
                    android:layout_weight="1"
                    android:orientation="vertical">

                    <TextView
                        android:id="@+id/dashHostname"
                        android:layout_width="match_parent"
                        android:layout_height="wrap_content"
                        android:ellipsize="end"
                        android:fontFamily="@font/jbmono_bold"
                        android:gravity="start"
                        android:layoutDirection="ltr"
                        android:maxLines="1"
                        android:text="@string/default_host"
                        android:textColor="@color/text_primary"
                        android:textDirection="ltr"
                        android:textSize="18sp" />

                    <TextView
                        android:id="@+id/dashOs"
                        android:layout_width="match_parent"
                        android:layout_height="wrap_content"
                        android:layout_marginTop="2dp"
                        android:ellipsize="end"
                        android:maxLines="1"
                        android:text="—"
                        android:textColor="@color/text_secondary"
                        android:textSize="12.5sp" />
                </LinearLayout>

                <TextView
                    android:id="@+id/dashBatteryChip"
                    android:layout_width="wrap_content"
                    android:layout_height="wrap_content"
                    android:layout_marginStart="8dp"
                    android:background="@drawable/bg_chip_emerald"
                    android:fontFamily="@font/jbmono_bold"
                    android:paddingStart="10dp"
                    android:paddingTop="5dp"
                    android:paddingEnd="10dp"
                    android:paddingBottom="5dp"
                    android:text="—"
                    android:textColor="@color/emerald_bright"
                    android:textSize="12sp" />
            </LinearLayout>

            <LinearLayout
                android:layout_width="match_parent"
                android:layout_height="wrap_content"
                android:layout_marginTop="14dp"
                android:baselineAligned="false"
                android:orientation="horizontal">

                <LinearLayout
                    android:layout_width="0dp"
                    android:layout_height="wrap_content"
                    android:layout_marginEnd="5dp"
                    android:layout_weight="1"
                    android:background="@drawable/bg_card_soft"
                    android:orientation="vertical"
                    android:padding="10dp">

                    <TextView
                        android:layout_width="wrap_content"
                        android:layout_height="wrap_content"
                        android:text="@string/dash_uptime"
                        android:textColor="@color/text_muted"
                        android:textSize="10.5sp" />

                    <TextView
                        android:id="@+id/dashUptime"
                        android:layout_width="match_parent"
                        android:layout_height="wrap_content"
                        android:layout_marginTop="3dp"
                        android:ellipsize="end"
                        android:maxLines="1"
                        android:text="—"
                        android:textColor="@color/text_primary"
                        android:textSize="12sp"
                        android:fontFamily="@font/cairo_bold" />
                </LinearLayout>

                <LinearLayout
                    android:layout_width="0dp"
                    android:layout_height="wrap_content"
                    android:layout_marginStart="5dp"
                    android:layout_marginEnd="5dp"
                    android:layout_weight="1"
                    android:background="@drawable/bg_card_soft"
                    android:orientation="vertical"
                    android:padding="10dp">

                    <TextView
                        android:layout_width="wrap_content"
                        android:layout_height="wrap_content"
                        android:text="@string/dash_user"
                        android:textColor="@color/text_muted"
                        android:textSize="10.5sp" />

                    <TextView
                        android:id="@+id/dashUser"
                        android:layout_width="match_parent"
                        android:layout_height="wrap_content"
                        android:layout_marginTop="3dp"
                        android:ellipsize="end"
                        android:maxLines="1"
                        android:text="—"
                        android:textColor="@color/text_primary"
                        android:textSize="12sp"
                        android:fontFamily="@font/cairo_bold" />
                </LinearLayout>

                <LinearLayout
                    android:layout_width="0dp"
                    android:layout_height="wrap_content"
                    android:layout_marginStart="5dp"
                    android:layout_weight="1"
                    android:background="@drawable/bg_card_soft"
                    android:orientation="vertical"
                    android:padding="10dp">

                    <TextView
                        android:layout_width="wrap_content"
                        android:layout_height="wrap_content"
                        android:text="@string/dash_battery"
                        android:textColor="@color/text_muted"
                        android:textSize="10.5sp" />

                    <TextView
                        android:id="@+id/dashBattery"
                        android:layout_width="match_parent"
                        android:layout_height="wrap_content"
                        android:layout_marginTop="3dp"
                        android:ellipsize="end"
                        android:maxLines="1"
                        android:text="—"
                        android:textColor="@color/text_primary"
                        android:textSize="12sp"
                        android:fontFamily="@font/cairo_bold" />
                </LinearLayout>
            </LinearLayout>
        </LinearLayout>

        <!-- CPU card -->
        <LinearLayout
            android:layout_width="match_parent"
            android:layout_height="wrap_content"
            android:layout_marginTop="12dp"
            android:background="@drawable/bg_card"
            android:orientation="vertical"
            android:padding="16dp">

            <LinearLayout
                android:layout_width="match_parent"
                android:layout_height="wrap_content"
                android:gravity="center_vertical"
                android:orientation="horizontal">

                <ImageView
                    android:layout_width="38dp"
                    android:layout_height="38dp"
                    android:background="@drawable/bg_circle_green"
                    android:contentDescription="@null"
                    android:padding="9dp"
                    android:src="@drawable/ic_cpu"
                    android:tint="@color/emerald_bright" />

                <LinearLayout
                    android:layout_width="0dp"
                    android:layout_height="wrap_content"
                    android:layout_marginStart="10dp"
                    android:layout_weight="1"
                    android:orientation="vertical">

                    <LinearLayout
                        android:layout_width="match_parent"
                        android:layout_height="wrap_content"
                        android:gravity="center_vertical"
                        android:orientation="horizontal">

                        <TextView
                            android:layout_width="wrap_content"
                            android:layout_height="wrap_content"
                            android:text="@string/dash_cpu"
                            android:textColor="@color/text_secondary"
                            android:textSize="12sp" />

                        <LinearLayout
                            android:id="@+id/dashCpuTempChip"
                            android:layout_width="wrap_content"
                            android:layout_height="wrap_content"
                            android:layout_marginStart="7dp"
                            android:background="@drawable/bg_chip_emerald"
                            android:gravity="center_vertical"
                            android:orientation="horizontal"
                            android:paddingStart="7dp"
                            android:paddingTop="2dp"
                            android:paddingEnd="8dp"
                            android:paddingBottom="2dp"
                            android:visibility="gone">

                            <ImageView
                                android:id="@+id/dashCpuTempIcon"
                                android:layout_width="12dp"
                                android:layout_height="12dp"
                                android:contentDescription="@null"
                                android:src="@drawable/ic_thermo" />

                            <TextView
                                android:id="@+id/dashCpuTemp"
                                android:layout_width="wrap_content"
                                android:layout_height="wrap_content"
                                android:layout_marginStart="3dp"
                                android:fontFamily="@font/jbmono_bold"
                                android:textColor="@color/emerald_bright"
                                android:textSize="11.5sp" />
                        </LinearLayout>
                    </LinearLayout>

                    <TextView
                        android:id="@+id/dashCpuModel"
                        android:layout_width="match_parent"
                        android:layout_height="wrap_content"
                        android:layout_marginTop="1dp"
                        android:ellipsize="end"
                        android:maxLines="1"
                        android:text="—"
                        android:textColor="@color/text_primary"
                        android:textSize="13sp"
                        android:fontFamily="@font/cairo_bold" />
                </LinearLayout>

                <TextView
                    android:id="@+id/dashCpu"
                    android:layout_width="wrap_content"
                    android:layout_height="wrap_content"
                    android:layout_marginStart="8dp"
                    android:fontFamily="@font/jbmono_bold"
                    android:text="—"
                    android:textColor="@color/text_primary"
                    android:textSize="24sp" />
            </LinearLayout>

            <ProgressBar
                android:id="@+id/dashCpuBar"
                style="?android:attr/progressBarStyleHorizontal"
                android:layout_width="match_parent"
                android:layout_height="8dp"
                android:layout_marginTop="12dp"
                android:max="100"
                android:progress="0"
                android:progressDrawable="@drawable/progress_cyan" />

            <TextView
                android:id="@+id/dashCpuSub"
                android:layout_width="match_parent"
                android:layout_height="wrap_content"
                android:layout_marginTop="8dp"
                android:ellipsize="end"
                android:maxLines="1"
                android:text="—"
                android:textColor="@color/text_muted"
                android:textSize="11.5sp" />
        </LinearLayout>

        <!-- GPU card (shown only when the agent reports a GPU) -->
        <LinearLayout
            android:id="@+id/dashGpuCard"
            android:layout_width="match_parent"
            android:layout_height="wrap_content"
            android:layout_marginTop="12dp"
            android:background="@drawable/bg_card"
            android:orientation="vertical"
            android:padding="16dp"
            android:visibility="gone">

            <LinearLayout
                android:layout_width="match_parent"
                android:layout_height="wrap_content"
                android:gravity="center_vertical"
                android:orientation="horizontal">

                <ImageView
                    android:layout_width="38dp"
                    android:layout_height="38dp"
                    android:background="@drawable/bg_circle_sky"
                    android:contentDescription="@null"
                    android:padding="9dp"
                    android:src="@drawable/ic_gpu"
                    android:tint="@color/cyan" />

                <LinearLayout
                    android:layout_width="0dp"
                    android:layout_height="wrap_content"
                    android:layout_marginStart="10dp"
                    android:layout_weight="1"
                    android:orientation="vertical">

                    <LinearLayout
                        android:layout_width="match_parent"
                        android:layout_height="wrap_content"
                        android:gravity="center_vertical"
                        android:orientation="horizontal">

                        <TextView
                            android:layout_width="wrap_content"
                            android:layout_height="wrap_content"
                            android:text="@string/dash_gpu"
                            android:textColor="@color/text_secondary"
                            android:textSize="12sp" />

                        <LinearLayout
                            android:id="@+id/dashGpuTempChip"
                            android:layout_width="wrap_content"
                            android:layout_height="wrap_content"
                            android:layout_marginStart="7dp"
                            android:background="@drawable/bg_chip_sky"
                            android:gravity="center_vertical"
                            android:orientation="horizontal"
                            android:paddingStart="7dp"
                            android:paddingTop="2dp"
                            android:paddingEnd="8dp"
                            android:paddingBottom="2dp"
                            android:visibility="gone">

                            <ImageView
                                android:id="@+id/dashGpuTempIcon"
                                android:layout_width="12dp"
                                android:layout_height="12dp"
                                android:contentDescription="@null"
                                android:src="@drawable/ic_thermo" />

                            <TextView
                                android:id="@+id/dashGpuTemp"
                                android:layout_width="wrap_content"
                                android:layout_height="wrap_content"
                                android:layout_marginStart="3dp"
                                android:fontFamily="@font/jbmono_bold"
                                android:textColor="@color/cyan"
                                android:textSize="11.5sp" />
                        </LinearLayout>
                    </LinearLayout>

                    <TextView
                        android:id="@+id/dashGpuName"
                        android:layout_width="match_parent"
                        android:layout_height="wrap_content"
                        android:layout_marginTop="1dp"
                        android:ellipsize="end"
                        android:maxLines="1"
                        android:text="—"
                        android:textColor="@color/text_primary"
                        android:textSize="13sp"
                        android:fontFamily="@font/cairo_bold" />
                </LinearLayout>

                <TextView
                    android:id="@+id/dashGpu"
                    android:layout_width="wrap_content"
                    android:layout_height="wrap_content"
                    android:layout_marginStart="8dp"
                    android:fontFamily="@font/jbmono_bold"
                    android:text="—"
                    android:textColor="@color/text_primary"
                    android:textSize="24sp" />
            </LinearLayout>

            <ProgressBar
                android:id="@+id/dashGpuBar"
                style="?android:attr/progressBarStyleHorizontal"
                android:layout_width="match_parent"
                android:layout_height="8dp"
                android:layout_marginTop="12dp"
                android:max="100"
                android:progress="0"
                android:progressDrawable="@drawable/progress_cyan" />

            <TextView
                android:id="@+id/dashGpuSub"
                android:layout_width="match_parent"
                android:layout_height="wrap_content"
                android:layout_marginTop="8dp"
                android:ellipsize="end"
                android:maxLines="1"
                android:text="—"
                android:textColor="@color/text_muted"
                android:textSize="11.5sp" />
        </LinearLayout>

        <!-- RAM card -->
        <LinearLayout
            android:layout_width="match_parent"
            android:layout_height="wrap_content"
            android:layout_marginTop="12dp"
            android:background="@drawable/bg_card"
            android:orientation="vertical"
            android:padding="16dp">

            <LinearLayout
                android:layout_width="match_parent"
                android:layout_height="wrap_content"
                android:gravity="center_vertical"
                android:orientation="horizontal">

                <ImageView
                    android:layout_width="38dp"
                    android:layout_height="38dp"
                    android:background="@drawable/bg_circle_cyan"
                    android:contentDescription="@null"
                    android:padding="9dp"
                    android:src="@drawable/ic_memory"
                    android:tint="@color/primary" />

                <LinearLayout
                    android:layout_width="0dp"
                    android:layout_height="wrap_content"
                    android:layout_marginStart="10dp"
                    android:layout_weight="1"
                    android:orientation="vertical">

                    <TextView
                        android:layout_width="match_parent"
                        android:layout_height="wrap_content"
                        android:text="@string/dash_memory"
                        android:textColor="@color/text_secondary"
                        android:textSize="12sp" />
                </LinearLayout>

                <TextView
                    android:id="@+id/dashRam"
                    android:layout_width="wrap_content"
                    android:layout_height="wrap_content"
                    android:layout_marginStart="8dp"
                    android:fontFamily="@font/jbmono_bold"
                    android:text="—"
                    android:textColor="@color/text_primary"
                    android:textSize="24sp" />
            </LinearLayout>

            <ProgressBar
                android:id="@+id/dashRamBar"
                style="?android:attr/progressBarStyleHorizontal"
                android:layout_width="match_parent"
                android:layout_height="8dp"
                android:layout_marginTop="12dp"
                android:max="100"
                android:progress="0"
                android:progressDrawable="@drawable/progress_emerald" />

            <TextView
                android:id="@+id/dashRamSub"
                android:layout_width="match_parent"
                android:layout_height="wrap_content"
                android:layout_marginTop="8dp"
                android:ellipsize="end"
                android:maxLines="1"
                android:text="—"
                android:textColor="@color/text_muted"
                android:textSize="11.5sp" />
        </LinearLayout>

        <!-- Power controls: 2x2 grid -->
        <TextView
            android:layout_width="wrap_content"
            android:layout_height="wrap_content"
            android:layout_marginTop="18dp"
            android:text="@string/dash_power_title"
            android:textColor="@color/text_primary"
            android:textSize="15sp"
            android:fontFamily="@font/cairo_bold" />

        <TextView
            android:layout_width="match_parent"
            android:layout_height="wrap_content"
            android:layout_marginTop="2dp"
            android:text="@string/dash_power_hint"
            android:textColor="@color/text_muted"
            android:textSize="11.5sp" />

        <LinearLayout
            android:layout_width="match_parent"
            android:layout_height="wrap_content"
            android:layout_marginTop="10dp"
            android:baselineAligned="false"
            android:orientation="horizontal">

            <LinearLayout
                android:id="@+id/btnShutdown"
                android:layout_width="0dp"
                android:layout_height="wrap_content"
                android:layout_marginEnd="5dp"
                android:layout_weight="1"
                android:background="@drawable/bg_power_danger"
                android:clickable="true"
                android:focusable="true"
                android:gravity="center_vertical"
                android:orientation="horizontal"
                android:padding="13dp">

                <ImageView
                    android:layout_width="20dp"
                    android:layout_height="20dp"
                    android:contentDescription="@null"
                    android:src="@drawable/ic_power"
                    android:tint="@color/danger" />

                <TextView
                    android:layout_width="0dp"
                    android:layout_height="wrap_content"
                    android:layout_marginStart="8dp"
                    android:layout_weight="1"
                    android:ellipsize="end"
                    android:maxLines="1"
                    android:text="@string/power_shutdown"
                    android:textColor="@color/danger"
                    android:textSize="12.5sp"
                    android:fontFamily="@font/cairo_bold" />
            </LinearLayout>

            <LinearLayout
                android:id="@+id/btnRestart"
                android:layout_width="0dp"
                android:layout_height="wrap_content"
                android:layout_marginStart="5dp"
                android:layout_weight="1"
                android:background="@drawable/bg_power_warning"
                android:clickable="true"
                android:focusable="true"
                android:gravity="center_vertical"
                android:orientation="horizontal"
                android:padding="13dp">

                <ImageView
                    android:layout_width="20dp"
                    android:layout_height="20dp"
                    android:contentDescription="@null"
                    android:src="@drawable/ic_restart"
                    android:tint="@color/warning" />

                <TextView
                    android:layout_width="0dp"
                    android:layout_height="wrap_content"
                    android:layout_marginStart="8dp"
                    android:layout_weight="1"
                    android:ellipsize="end"
                    android:maxLines="1"
                    android:text="@string/power_restart"
                    android:textColor="@color/warning"
                    android:textSize="12.5sp"
                    android:fontFamily="@font/cairo_bold" />
            </LinearLayout>
        </LinearLayout>

        <LinearLayout
            android:layout_width="match_parent"
            android:layout_height="wrap_content"
            android:layout_marginTop="10dp"
            android:baselineAligned="false"
            android:orientation="horizontal">

            <LinearLayout
                android:id="@+id/btnLock"
                android:layout_width="0dp"
                android:layout_height="wrap_content"
                android:layout_marginEnd="5dp"
                android:layout_weight="1"
                android:background="@drawable/bg_power_sky"
                android:clickable="true"
                android:focusable="true"
                android:gravity="center_vertical"
                android:orientation="horizontal"
                android:padding="13dp">

                <ImageView
                    android:layout_width="20dp"
                    android:layout_height="20dp"
                    android:contentDescription="@null"
                    android:src="@drawable/ic_lock"
                    android:tint="@color/cyan" />

                <TextView
                    android:layout_width="0dp"
                    android:layout_height="wrap_content"
                    android:layout_marginStart="8dp"
                    android:layout_weight="1"
                    android:ellipsize="end"
                    android:maxLines="1"
                    android:text="@string/power_lock"
                    android:textColor="@color/cyan"
                    android:textSize="12.5sp"
                    android:fontFamily="@font/cairo_bold" />
            </LinearLayout>

            <LinearLayout
                android:id="@+id/btnCancelShutdown"
                android:layout_width="0dp"
                android:layout_height="wrap_content"
                android:layout_marginStart="5dp"
                android:layout_weight="1"
                android:background="@drawable/bg_power_neutral"
                android:clickable="true"
                android:focusable="true"
                android:gravity="center_vertical"
                android:orientation="horizontal"
                android:padding="13dp">

                <ImageView
                    android:layout_width="20dp"
                    android:layout_height="20dp"
                    android:contentDescription="@null"
                    android:src="@drawable/ic_cancel"
                    android:tint="@color/text_secondary" />

                <TextView
                    android:layout_width="0dp"
                    android:layout_height="wrap_content"
                    android:layout_marginStart="8dp"
                    android:layout_weight="1"
                    android:ellipsize="end"
                    android:maxLines="1"
                    android:text="@string/power_cancel"
                    android:textColor="@color/text_primary"
                    android:textSize="12.5sp"
                    android:fontFamily="@font/cairo_bold" />
            </LinearLayout>
        </LinearLayout>
    </LinearLayout>
</ScrollView>
```
### `res/layout/view_disks.xml`

<!-- FILE: android/app/src/main/res/layout/view_disks.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<ScrollView xmlns:android="http://schemas.android.com/apk/res/android"
    android:id="@+id/disksView"
    android:layout_width="match_parent"
    android:layout_height="match_parent"
    android:clipToPadding="false"
    android:scrollbars="none"
    android:visibility="gone">

    <LinearLayout
        android:layout_width="match_parent"
        android:layout_height="wrap_content"
        android:orientation="vertical"
        android:paddingStart="14dp"
        android:paddingTop="14dp"
        android:paddingEnd="14dp"
        android:paddingBottom="26dp">

        <TextView
            android:id="@+id/disksTitle"
            android:layout_width="wrap_content"
            android:layout_height="wrap_content"
            android:text="@string/disks_title"
            android:textColor="@color/text_primary"
            android:textSize="19sp"
            android:fontFamily="@font/cairo_bold" />

        <TextView
            android:id="@+id/disksSummary"
            android:layout_width="match_parent"
            android:layout_height="wrap_content"
            android:layout_marginTop="4dp"
            android:lineSpacingExtra="2dp"
            android:text="@string/disks_loading"
            android:textColor="@color/text_secondary"
            android:textSize="12sp" />

        <LinearLayout
            android:id="@+id/disksContainer"
            android:layout_width="match_parent"
            android:layout_height="wrap_content"
            android:layout_marginTop="12dp"
            android:orientation="vertical" />

        <LinearLayout
            android:id="@+id/disksEmpty"
            android:layout_width="match_parent"
            android:layout_height="wrap_content"
            android:layout_marginTop="12dp"
            android:background="@drawable/bg_card"
            android:gravity="center"
            android:orientation="vertical"
            android:padding="28dp"
            android:visibility="gone">

            <ImageView
                android:layout_width="34dp"
                android:layout_height="34dp"
                android:contentDescription="@null"
                android:src="@drawable/ic_disks"
                android:tint="@color/text_muted" />

            <TextView
                android:id="@+id/disksEmptyText"
                android:layout_width="match_parent"
                android:layout_height="wrap_content"
                android:layout_marginTop="10dp"
                android:gravity="center"
                android:lineSpacingExtra="3dp"
                android:text="@string/disks_empty"
                android:textColor="@color/text_secondary"
                android:textSize="13sp" />
        </LinearLayout>
    </LinearLayout>
</ScrollView>
```
### `res/layout/view_processes.xml`

<!-- FILE: android/app/src/main/res/layout/view_processes.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<LinearLayout xmlns:android="http://schemas.android.com/apk/res/android"
    android:id="@+id/processesView"
    android:layout_width="match_parent"
    android:layout_height="match_parent"
    android:orientation="vertical"
    android:paddingStart="14dp"
    android:paddingTop="12dp"
    android:paddingEnd="14dp"
    android:visibility="gone">

    <LinearLayout
        android:layout_width="match_parent"
        android:layout_height="wrap_content"
        android:background="@drawable/bg_input"
        android:gravity="center_vertical"
        android:orientation="horizontal"
        android:paddingStart="12dp"
        android:paddingEnd="8dp">

        <ImageView
            android:layout_width="18dp"
            android:layout_height="18dp"
            android:contentDescription="@null"
            android:src="@drawable/ic_search"
            android:tint="@color/text_muted" />

        <EditText
            android:id="@+id/procSearch"
            android:layout_width="0dp"
            android:layout_height="wrap_content"
            android:layout_marginStart="8dp"
            android:layout_weight="1"
            android:background="@android:color/transparent"
            android:hint="@string/proc_search_hint"
            android:imeOptions="actionSearch"
            android:importantForAutofill="no"
            android:inputType="text"
            android:maxLines="1"
            android:paddingTop="12dp"
            android:paddingBottom="12dp"
            android:textColor="@color/text_primary"
            android:textColorHint="@color/text_muted"
            android:textSize="14sp" />
    </LinearLayout>

    <LinearLayout
        android:layout_width="match_parent"
        android:layout_height="wrap_content"
        android:layout_marginTop="10dp"
        android:gravity="center_vertical"
        android:orientation="horizontal">

        <TextView
            android:id="@+id/procSortCpu"
            android:layout_width="wrap_content"
            android:layout_height="wrap_content"
            android:background="@drawable/bg_chip_selected"
            android:clickable="true"
            android:focusable="true"
            android:paddingStart="12dp"
            android:paddingTop="6dp"
            android:paddingEnd="12dp"
            android:paddingBottom="6dp"
            android:text="@string/proc_sort_cpu"
            android:textColor="@color/primary"
            android:textSize="12sp"
            android:fontFamily="@font/cairo_bold" />

        <TextView
            android:id="@+id/procSortMemory"
            android:layout_width="wrap_content"
            android:layout_height="wrap_content"
            android:layout_marginStart="6dp"
            android:background="@drawable/bg_chip"
            android:clickable="true"
            android:focusable="true"
            android:paddingStart="12dp"
            android:paddingTop="6dp"
            android:paddingEnd="12dp"
            android:paddingBottom="6dp"
            android:text="@string/proc_sort_memory"
            android:textColor="@color/text_secondary"
            android:textSize="12sp" />

        <TextView
            android:id="@+id/procSortName"
            android:layout_width="wrap_content"
            android:layout_height="wrap_content"
            android:layout_marginStart="6dp"
            android:background="@drawable/bg_chip"
            android:clickable="true"
            android:focusable="true"
            android:paddingStart="12dp"
            android:paddingTop="6dp"
            android:paddingEnd="12dp"
            android:paddingBottom="6dp"
            android:text="@string/proc_sort_name"
            android:textColor="@color/text_secondary"
            android:textSize="12sp" />

        <TextView
            android:id="@+id/procCount"
            android:layout_width="0dp"
            android:layout_height="wrap_content"
            android:layout_marginStart="8dp"
            android:layout_weight="1"
            android:ellipsize="end"
            android:gravity="end"
            android:maxLines="1"
            android:text="—"
            android:textColor="@color/text_muted"
            android:textSize="11sp" />
    </LinearLayout>

    <FrameLayout
        android:layout_width="match_parent"
        android:layout_height="0dp"
        android:layout_marginTop="8dp"
        android:layout_weight="1">

        <ListView
            android:id="@+id/procList"
            android:layout_width="match_parent"
            android:layout_height="match_parent"
            android:clipToPadding="false"
            android:divider="@null"
            android:dividerHeight="0dp"
            android:listSelector="@android:color/transparent"
            android:overScrollMode="never"
            android:paddingBottom="8dp"
            android:scrollbars="none" />

        <LinearLayout
            android:id="@+id/procEmpty"
            android:layout_width="match_parent"
            android:layout_height="match_parent"
            android:gravity="center"
            android:orientation="vertical"
            android:padding="24dp"
            android:visibility="gone">

            <ImageView
                android:layout_width="34dp"
                android:layout_height="34dp"
                android:contentDescription="@null"
                android:src="@drawable/ic_search"
                android:tint="@color/text_muted" />

            <TextView
                android:id="@+id/procEmptyText"
                android:layout_width="match_parent"
                android:layout_height="wrap_content"
                android:layout_marginTop="10dp"
                android:gravity="center"
                android:text="@string/proc_empty"
                android:textColor="@color/text_secondary"
                android:textSize="13sp" />
        </LinearLayout>

        <ProgressBar
            android:id="@+id/procLoading"
            style="?android:attr/progressBarStyleSmall"
            android:layout_width="wrap_content"
            android:layout_height="wrap_content"
            android:layout_gravity="center"
            android:indeterminateTint="@color/primary"
            android:visibility="gone" />
    </FrameLayout>
</LinearLayout>
```
### `res/layout/view_remote.xml`

<!-- FILE: android/app/src/main/res/layout/view_remote.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<ScrollView xmlns:android="http://schemas.android.com/apk/res/android"
    android:id="@+id/remoteView"
    android:layout_width="match_parent"
    android:layout_height="match_parent"
    android:clipToPadding="false"
    android:fillViewport="true"
    android:scrollbars="none"
    android:visibility="gone">

    <LinearLayout
        android:layout_width="match_parent"
        android:layout_height="wrap_content"
        android:orientation="vertical"
        android:paddingStart="14dp"
        android:paddingTop="12dp"
        android:paddingEnd="14dp"
        android:paddingBottom="24dp">

        <!-- Live screen card -->
        <LinearLayout
            android:layout_width="match_parent"
            android:layout_height="wrap_content"
            android:background="@drawable/bg_card"
            android:orientation="vertical"
            android:padding="12dp">

            <LinearLayout
                android:layout_width="match_parent"
                android:layout_height="wrap_content"
                android:gravity="center_vertical"
                android:orientation="horizontal">

                <View
                    android:id="@+id/remoteLiveDot"
                    android:layout_width="8dp"
                    android:layout_height="8dp"
                    android:background="@drawable/bg_dot_idle" />

                <LinearLayout
                    android:layout_width="0dp"
                    android:layout_height="wrap_content"
                    android:layout_marginStart="8dp"
                    android:layout_weight="1"
                    android:orientation="vertical">

                    <TextView
                        android:id="@+id/remoteStatus"
                        android:layout_width="match_parent"
                        android:layout_height="wrap_content"
                        android:ellipsize="end"
                        android:maxLines="1"
                        android:text="@string/status_offline"
                        android:textColor="@color/text_secondary"
                        android:textSize="12sp"
                        android:fontFamily="@font/cairo_bold" />

                    <TextView
                        android:id="@+id/remoteFrameInfo"
                        android:layout_width="match_parent"
                        android:layout_height="wrap_content"
                        android:layout_marginTop="2dp"
                        android:ellipsize="end"
                        android:fontFamily="@font/jbmono_regular"
                        android:layoutDirection="ltr"
                        android:maxLines="1"
                        android:textColor="@color/text_muted"
                        android:textDirection="ltr"
                        android:textSize="10.5sp"
                        android:visibility="gone" />
                </LinearLayout>

                <TextView
                    android:id="@+id/remoteReconnect"
                    android:layout_width="wrap_content"
                    android:layout_height="wrap_content"
                    android:layout_marginStart="8dp"
                    android:background="@drawable/bg_chip"
                    android:clickable="true"
                    android:focusable="true"
                    android:paddingStart="11dp"
                    android:paddingTop="6dp"
                    android:paddingEnd="11dp"
                    android:paddingBottom="6dp"
                    android:text="@string/remote_reconnect"
                    android:textColor="@color/text_primary"
                    android:textSize="11.5sp"
                    android:fontFamily="@font/cairo_bold" />
            </LinearLayout>

            <com.pcremote.app.RemoteScreenView
                android:id="@+id/remoteScreen"
                android:layout_width="match_parent"
                android:layout_height="wrap_content"
                android:layout_marginTop="10dp"
                android:contentDescription="@string/remote_screen_desc" />
        </LinearLayout>

        <TextView
            android:layout_width="match_parent"
            android:layout_height="wrap_content"
            android:layout_marginTop="10dp"
            android:background="@drawable/bg_chip"
            android:gravity="center"
            android:lineSpacingExtra="2dp"
            android:paddingStart="12dp"
            android:paddingTop="7dp"
            android:paddingEnd="12dp"
            android:paddingBottom="7dp"
            android:text="@string/remote_gesture_hint"
            android:textColor="@color/text_secondary"
            android:textSize="11.5sp" />

        <LinearLayout
            android:layout_width="match_parent"
            android:layout_height="wrap_content"
            android:layout_marginTop="12dp"
            android:gravity="center_vertical"
            android:orientation="horizontal">

            <EditText
                android:id="@+id/remoteTextInput"
                android:layout_width="0dp"
                android:layout_height="wrap_content"
                android:layout_weight="1"
                android:background="@drawable/bg_input"
                android:fontFamily="@font/cairo_regular"
                android:hint="@string/remote_text_hint"
                android:imeOptions="actionSend"
                android:importantForAutofill="no"
                android:inputType="text"
                android:maxLines="1"
                android:minHeight="46dp"
                android:paddingStart="13dp"
                android:paddingTop="11dp"
                android:paddingEnd="13dp"
                android:paddingBottom="11dp"
                android:textColor="@color/text_primary"
                android:textColorHint="@color/text_muted"
                android:textSize="13.5sp" />

            <TextView
                android:id="@+id/remoteSendText"
                android:layout_width="wrap_content"
                android:layout_height="46dp"
                android:layout_marginStart="8dp"
                android:background="@drawable/bg_button_primary"
                android:clickable="true"
                android:focusable="true"
                android:gravity="center"
                android:maxLines="1"
                android:paddingStart="14dp"
                android:paddingEnd="14dp"
                android:text="@string/remote_send_text"
                android:textColor="@color/on_accent"
                android:textSize="13sp"
                android:fontFamily="@font/cairo_bold" />
        </LinearLayout>

        <!-- Quick keys -->
        <LinearLayout
            android:layout_width="match_parent"
            android:layout_height="wrap_content"
            android:layout_marginTop="12dp"
            android:background="@drawable/bg_card"
            android:orientation="vertical"
            android:padding="14dp">

            <TextView
                android:layout_width="wrap_content"
                android:layout_height="wrap_content"
                android:text="@string/remote_quick_keys"
                android:textColor="@color/text_primary"
                android:textSize="13.5sp"
                android:fontFamily="@font/cairo_bold" />

            <HorizontalScrollView
                android:layout_width="match_parent"
                android:layout_height="wrap_content"
                android:layout_marginTop="10dp"
                android:scrollbars="none">

                <LinearLayout
                    android:layout_width="wrap_content"
                    android:layout_height="wrap_content"
                    android:gravity="center_vertical"
                    android:orientation="horizontal">

                    <TextView
                        android:id="@+id/keyKeyboard"
                        android:layout_width="wrap_content"
                        android:layout_height="38dp"
                        android:layout_marginEnd="8dp"
                        android:background="@drawable/bg_key_accent"
                        android:clickable="true"
                        android:focusable="true"
                        android:fontFamily="@font/cairo_semibold"
                        android:gravity="center"
                        android:paddingStart="12dp"
                        android:paddingEnd="12dp"
                        android:text="@string/remote_keyboard"
                        android:textColor="@color/primary"
                        android:textSize="12.5sp" />

                    <TextView
                        android:id="@+id/keyRightClick"
                        android:layout_width="wrap_content"
                        android:layout_height="38dp"
                        android:layout_marginEnd="8dp"
                        android:background="@drawable/bg_key_accent"
                        android:clickable="true"
                        android:focusable="true"
                        android:fontFamily="@font/cairo_semibold"
                        android:gravity="center"
                        android:paddingStart="12dp"
                        android:paddingEnd="12dp"
                        android:text="@string/remote_right_click"
                        android:textColor="@color/primary"
                        android:textSize="12.5sp" />

                    <TextView
                        android:id="@+id/keyDoubleClick"
                        android:layout_width="wrap_content"
                        android:layout_height="38dp"
                        android:layout_marginEnd="8dp"
                        android:background="@drawable/bg_key_accent"
                        android:clickable="true"
                        android:focusable="true"
                        android:fontFamily="@font/cairo_semibold"
                        android:gravity="center"
                        android:paddingStart="12dp"
                        android:paddingEnd="12dp"
                        android:text="@string/remote_double_click"
                        android:textColor="@color/primary"
                        android:textSize="12.5sp" />

                    <TextView
                        android:id="@+id/keyEsc"
                        android:layout_width="wrap_content"
                        android:layout_height="38dp"
                        android:layout_marginEnd="8dp"
                        android:background="@drawable/bg_key"
                        android:clickable="true"
                        android:focusable="true"
                        android:fontFamily="@font/jbmono_bold"
                        android:gravity="center"
                        android:minWidth="38dp"
                        android:paddingStart="11dp"
                        android:paddingEnd="11dp"
                        android:text="Esc"
                        android:textColor="@color/text_primary"
                        android:textSize="12sp" />

                    <TextView
                        android:id="@+id/keyEnter"
                        android:layout_width="wrap_content"
                        android:layout_height="38dp"
                        android:layout_marginEnd="8dp"
                        android:background="@drawable/bg_key"
                        android:clickable="true"
                        android:focusable="true"
                        android:fontFamily="@font/jbmono_bold"
                        android:gravity="center"
                        android:minWidth="38dp"
                        android:paddingStart="11dp"
                        android:paddingEnd="11dp"
                        android:text="Enter"
                        android:textColor="@color/text_primary"
                        android:textSize="12sp" />

                    <TextView
                        android:id="@+id/keyTab"
                        android:layout_width="wrap_content"
                        android:layout_height="38dp"
                        android:layout_marginEnd="8dp"
                        android:background="@drawable/bg_key"
                        android:clickable="true"
                        android:focusable="true"
                        android:fontFamily="@font/jbmono_bold"
                        android:gravity="center"
                        android:minWidth="38dp"
                        android:paddingStart="11dp"
                        android:paddingEnd="11dp"
                        android:text="Tab"
                        android:textColor="@color/text_primary"
                        android:textSize="12sp" />

                    <TextView
                        android:id="@+id/keyBackspace"
                        android:layout_width="wrap_content"
                        android:layout_height="38dp"
                        android:layout_marginEnd="8dp"
                        android:background="@drawable/bg_key"
                        android:clickable="true"
                        android:focusable="true"
                        android:fontFamily="@font/jbmono_bold"
                        android:gravity="center"
                        android:minWidth="38dp"
                        android:paddingStart="11dp"
                        android:paddingEnd="11dp"
                        android:text="⌫"
                        android:textColor="@color/text_primary"
                        android:textSize="14sp" />

                    <TextView
                        android:id="@+id/keyDelete"
                        android:layout_width="wrap_content"
                        android:layout_height="38dp"
                        android:layout_marginEnd="8dp"
                        android:background="@drawable/bg_key"
                        android:clickable="true"
                        android:focusable="true"
                        android:fontFamily="@font/jbmono_bold"
                        android:gravity="center"
                        android:minWidth="38dp"
                        android:paddingStart="11dp"
                        android:paddingEnd="11dp"
                        android:text="Del"
                        android:textColor="@color/text_primary"
                        android:textSize="12sp" />

                    <TextView
                        android:id="@+id/keyF5"
                        android:layout_width="wrap_content"
                        android:layout_height="38dp"
                        android:layout_marginEnd="8dp"
                        android:background="@drawable/bg_key"
                        android:clickable="true"
                        android:focusable="true"
                        android:fontFamily="@font/jbmono_bold"
                        android:gravity="center"
                        android:minWidth="38dp"
                        android:paddingStart="11dp"
                        android:paddingEnd="11dp"
                        android:text="F5"
                        android:textColor="@color/text_primary"
                        android:textSize="12sp" />

                    <TextView
                        android:id="@+id/keyUp"
                        android:layout_width="wrap_content"
                        android:layout_height="38dp"
                        android:layout_marginEnd="8dp"
                        android:background="@drawable/bg_key"
                        android:clickable="true"
                        android:focusable="true"
                        android:fontFamily="@font/jbmono_bold"
                        android:gravity="center"
                        android:minWidth="38dp"
                        android:paddingStart="11dp"
                        android:paddingEnd="11dp"
                        android:text="↑"
                        android:textColor="@color/text_primary"
                        android:textSize="14sp" />

                    <TextView
                        android:id="@+id/keyDown"
                        android:layout_width="wrap_content"
                        android:layout_height="38dp"
                        android:layout_marginEnd="8dp"
                        android:background="@drawable/bg_key"
                        android:clickable="true"
                        android:focusable="true"
                        android:fontFamily="@font/jbmono_bold"
                        android:gravity="center"
                        android:minWidth="38dp"
                        android:paddingStart="11dp"
                        android:paddingEnd="11dp"
                        android:text="↓"
                        android:textColor="@color/text_primary"
                        android:textSize="14sp" />

                    <TextView
                        android:id="@+id/keyLeft"
                        android:layout_width="wrap_content"
                        android:layout_height="38dp"
                        android:layout_marginEnd="8dp"
                        android:background="@drawable/bg_key"
                        android:clickable="true"
                        android:focusable="true"
                        android:fontFamily="@font/jbmono_bold"
                        android:gravity="center"
                        android:minWidth="38dp"
                        android:paddingStart="11dp"
                        android:paddingEnd="11dp"
                        android:text="←"
                        android:textColor="@color/text_primary"
                        android:textSize="14sp" />

                    <TextView
                        android:id="@+id/keyRight"
                        android:layout_width="wrap_content"
                        android:layout_height="38dp"
                        android:layout_marginEnd="8dp"
                        android:background="@drawable/bg_key"
                        android:clickable="true"
                        android:focusable="true"
                        android:fontFamily="@font/jbmono_bold"
                        android:gravity="center"
                        android:minWidth="38dp"
                        android:paddingStart="11dp"
                        android:paddingEnd="11dp"
                        android:text="→"
                        android:textColor="@color/text_primary"
                        android:textSize="14sp" />
                </LinearLayout>
            </HorizontalScrollView>
        </LinearLayout>

        <!-- Shortcuts -->
        <LinearLayout
            android:layout_width="match_parent"
            android:layout_height="wrap_content"
            android:layout_marginTop="12dp"
            android:background="@drawable/bg_card"
            android:orientation="vertical"
            android:padding="14dp">

            <TextView
                android:layout_width="wrap_content"
                android:layout_height="wrap_content"
                android:text="@string/remote_shortcuts"
                android:textColor="@color/text_primary"
                android:textSize="13.5sp"
                android:fontFamily="@font/cairo_bold" />

            <HorizontalScrollView
                android:layout_width="match_parent"
                android:layout_height="wrap_content"
                android:layout_marginTop="10dp"
                android:scrollbars="none">

                <LinearLayout
                    android:layout_width="wrap_content"
                    android:layout_height="wrap_content"
                    android:gravity="center_vertical"
                    android:orientation="horizontal">

                    <TextView
                        android:id="@+id/keyAltTab"
                        android:layout_width="wrap_content"
                        android:layout_height="38dp"
                        android:layout_marginEnd="8dp"
                        android:background="@drawable/bg_key"
                        android:clickable="true"
                        android:focusable="true"
                        android:fontFamily="@font/jbmono_bold"
                        android:gravity="center"
                        android:paddingStart="11dp"
                        android:paddingEnd="11dp"
                        android:text="Alt+Tab"
                        android:textColor="@color/text_primary"
                        android:textSize="12sp" />

                    <TextView
                        android:id="@+id/keyWinD"
                        android:layout_width="wrap_content"
                        android:layout_height="38dp"
                        android:layout_marginEnd="8dp"
                        android:background="@drawable/bg_key"
                        android:clickable="true"
                        android:focusable="true"
                        android:fontFamily="@font/jbmono_bold"
                        android:gravity="center"
                        android:paddingStart="11dp"
                        android:paddingEnd="11dp"
                        android:text="Win+D"
                        android:textColor="@color/text_primary"
                        android:textSize="12sp" />

                    <TextView
                        android:id="@+id/keyCopy"
                        android:layout_width="wrap_content"
                        android:layout_height="38dp"
                        android:layout_marginEnd="8dp"
                        android:background="@drawable/bg_key"
                        android:clickable="true"
                        android:focusable="true"
                        android:fontFamily="@font/jbmono_bold"
                        android:gravity="center"
                        android:paddingStart="11dp"
                        android:paddingEnd="11dp"
                        android:text="Ctrl+C"
                        android:textColor="@color/text_primary"
                        android:textSize="12sp" />

                    <TextView
                        android:id="@+id/keyPaste"
                        android:layout_width="wrap_content"
                        android:layout_height="38dp"
                        android:layout_marginEnd="8dp"
                        android:background="@drawable/bg_key"
                        android:clickable="true"
                        android:focusable="true"
                        android:fontFamily="@font/jbmono_bold"
                        android:gravity="center"
                        android:paddingStart="11dp"
                        android:paddingEnd="11dp"
                        android:text="Ctrl+V"
                        android:textColor="@color/text_primary"
                        android:textSize="12sp" />

                    <TextView
                        android:id="@+id/keyUndo"
                        android:layout_width="wrap_content"
                        android:layout_height="38dp"
                        android:layout_marginEnd="8dp"
                        android:background="@drawable/bg_key"
                        android:clickable="true"
                        android:focusable="true"
                        android:fontFamily="@font/jbmono_bold"
                        android:gravity="center"
                        android:paddingStart="11dp"
                        android:paddingEnd="11dp"
                        android:text="Ctrl+Z"
                        android:textColor="@color/text_primary"
                        android:textSize="12sp" />

                    <TextView
                        android:id="@+id/keySelectAll"
                        android:layout_width="wrap_content"
                        android:layout_height="38dp"
                        android:layout_marginEnd="8dp"
                        android:background="@drawable/bg_key"
                        android:clickable="true"
                        android:focusable="true"
                        android:fontFamily="@font/jbmono_bold"
                        android:gravity="center"
                        android:paddingStart="11dp"
                        android:paddingEnd="11dp"
                        android:text="Ctrl+A"
                        android:textColor="@color/text_primary"
                        android:textSize="12sp" />

                    <TextView
                        android:id="@+id/keySave"
                        android:layout_width="wrap_content"
                        android:layout_height="38dp"
                        android:layout_marginEnd="8dp"
                        android:background="@drawable/bg_key"
                        android:clickable="true"
                        android:focusable="true"
                        android:fontFamily="@font/jbmono_bold"
                        android:gravity="center"
                        android:paddingStart="11dp"
                        android:paddingEnd="11dp"
                        android:text="Ctrl+S"
                        android:textColor="@color/text_primary"
                        android:textSize="12sp" />
                </LinearLayout>
            </HorizontalScrollView>
        </LinearLayout>

        <TextView
            android:layout_width="match_parent"
            android:layout_height="wrap_content"
            android:layout_marginTop="12dp"
            android:lineSpacingExtra="2dp"
            android:text="@string/remote_note"
            android:textColor="@color/text_muted"
            android:textSize="11sp" />
    </LinearLayout>
</ScrollView>
```
### `res/layout/view_terminal.xml`

<!-- FILE: android/app/src/main/res/layout/view_terminal.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<LinearLayout xmlns:android="http://schemas.android.com/apk/res/android"
    android:id="@+id/terminalView"
    android:layout_width="match_parent"
    android:layout_height="match_parent"
    android:orientation="vertical"
    android:paddingStart="14dp"
    android:paddingTop="12dp"
    android:paddingEnd="14dp"
    android:paddingBottom="10dp"
    android:visibility="gone">

    <LinearLayout
        android:layout_width="match_parent"
        android:layout_height="wrap_content"
        android:gravity="center_vertical"
        android:orientation="horizontal">

        <LinearLayout
            android:layout_width="wrap_content"
            android:layout_height="wrap_content"
            android:background="@drawable/bg_input"
            android:orientation="horizontal"
            android:padding="3dp">

            <TextView
                android:id="@+id/termShellPowerShell"
                android:layout_width="wrap_content"
                android:layout_height="wrap_content"
                android:background="@drawable/bg_chip_selected"
                android:clickable="true"
                android:focusable="true"
                android:fontFamily="@font/jbmono_bold"
                android:gravity="center"
                android:minWidth="76dp"
                android:paddingStart="10dp"
                android:paddingTop="7dp"
                android:paddingEnd="10dp"
                android:paddingBottom="7dp"
                android:text="PowerShell"
                android:textColor="@color/primary"
                android:textSize="11.5sp" />

            <TextView
                android:id="@+id/termShellCmd"
                android:layout_width="wrap_content"
                android:layout_height="wrap_content"
                android:layout_marginStart="2dp"
                android:background="@android:color/transparent"
                android:clickable="true"
                android:focusable="true"
                android:fontFamily="@font/jbmono_bold"
                android:gravity="center"
                android:minWidth="76dp"
                android:paddingStart="10dp"
                android:paddingTop="7dp"
                android:paddingEnd="10dp"
                android:paddingBottom="7dp"
                android:text="CMD"
                android:textColor="@color/text_secondary"
                android:textSize="11.5sp" />
        </LinearLayout>

        <Space
            android:layout_width="0dp"
            android:layout_height="1dp"
            android:layout_weight="1" />

        <TextView
            android:id="@+id/termClear"
            android:layout_width="wrap_content"
            android:layout_height="wrap_content"
            android:background="@drawable/bg_chip"
            android:clickable="true"
            android:focusable="true"
            android:paddingStart="10dp"
            android:paddingTop="8dp"
            android:paddingEnd="10dp"
            android:paddingBottom="8dp"
            android:text="@string/term_clear"
            android:textColor="@color/text_secondary"
            android:textSize="12sp"
            android:fontFamily="@font/cairo_bold" />

        <TextView
            android:id="@+id/termStop"
            android:layout_width="wrap_content"
            android:layout_height="wrap_content"
            android:layout_marginStart="6dp"
            android:background="@drawable/bg_button_surface_danger"
            android:clickable="true"
            android:focusable="true"
            android:paddingStart="10dp"
            android:paddingTop="8dp"
            android:paddingEnd="10dp"
            android:paddingBottom="8dp"
            android:text="@string/stop"
            android:textColor="@color/danger"
            android:textSize="12sp"
            android:fontFamily="@font/cairo_bold"
            android:visibility="gone" />
    </LinearLayout>

    <LinearLayout
        android:layout_width="match_parent"
        android:layout_height="wrap_content"
        android:layout_marginTop="10dp"
        android:gravity="center_vertical"
        android:orientation="horizontal">

        <TextView
            android:id="@+id/termStatus"
            android:layout_width="0dp"
            android:layout_height="wrap_content"
            android:layout_weight="1"
            android:ellipsize="end"
            android:maxLines="1"
            android:text="@string/term_ready"
            android:textColor="@color/text_secondary"
            android:textSize="12sp" />

        <TextView
            android:id="@+id/termSaved"
            android:layout_width="wrap_content"
            android:layout_height="wrap_content"
            android:layout_marginStart="8dp"
            android:fontFamily="@font/cairo_semibold"
            android:text="@string/term_ready"
            android:textColor="@color/text_muted"
            android:textSize="11sp" />
    </LinearLayout>

    <FrameLayout
        android:layout_width="match_parent"
        android:layout_height="0dp"
        android:layout_marginTop="8dp"
        android:layout_weight="1">

        <ScrollView
            android:id="@+id/termScroll"
            android:layout_width="match_parent"
            android:layout_height="match_parent"
            android:background="@drawable/bg_terminal"
            android:fillViewport="true"
            android:scrollbars="none">

            <TextView
                android:id="@+id/termOutput"
                android:layout_width="match_parent"
                android:layout_height="wrap_content"
                android:fontFamily="@font/jbmono_regular"
                android:gravity="start|top"
                android:layoutDirection="ltr"
                android:lineSpacingExtra="3dp"
                android:padding="12dp"
                android:textColor="@color/text_primary"
                android:textDirection="ltr"
                android:textIsSelectable="true"
                android:textSize="12sp" />
        </ScrollView>
    </FrameLayout>

    <LinearLayout
        android:layout_width="match_parent"
        android:layout_height="wrap_content"
        android:layout_marginTop="8dp"
        android:gravity="center_vertical"
        android:orientation="horizontal">

        <EditText
            android:id="@+id/termInput"
            android:layout_width="0dp"
            android:layout_height="wrap_content"
            android:layout_weight="1"
            android:background="@drawable/bg_input"
            android:fontFamily="@font/jbmono_regular"
            android:gravity="start|center_vertical"
            android:hint="@string/term_input_hint"
            android:imeOptions="actionSend"
            android:importantForAutofill="no"
            android:inputType="textNoSuggestions|textVisiblePassword"
            android:layoutDirection="ltr"
            android:maxLines="1"
            android:minHeight="46dp"
            android:paddingStart="14dp"
            android:paddingTop="12dp"
            android:paddingEnd="14dp"
            android:paddingBottom="12dp"
            android:textColor="@color/text_primary"
            android:textColorHint="@color/text_muted"
            android:textDirection="ltr"
            android:textSize="13sp" />

        <TextView
            android:id="@+id/termSend"
            android:layout_width="wrap_content"
            android:layout_height="46dp"
            android:layout_marginStart="8dp"
            android:background="@drawable/bg_button_primary"
            android:clickable="true"
            android:focusable="true"
            android:gravity="center"
            android:minWidth="88dp"
            android:paddingStart="14dp"
            android:paddingEnd="14dp"
            android:text="@string/send"
            android:textColor="@color/on_accent"
            android:textSize="14sp"
            android:fontFamily="@font/cairo_bold" />
    </LinearLayout>

    <TextView
        android:layout_width="match_parent"
        android:layout_height="wrap_content"
        android:layout_marginTop="8dp"
        android:gravity="center"
        android:text="@string/term_footer"
        android:textColor="@color/text_muted"
        android:textSize="10.5sp" />
</LinearLayout>
```
---

## Part D — Drawables (shapes, backgrounds, progress bars, vector icons)
> 45 shape/ripple/selector/layer-list drawables and 33 vector drawables, copied in full. `bg_app.xml` is the ambient-glow root background; `bg_card.xml`, `bg_chip*.xml`, `bg_button*.xml`, `bg_power_*.xml`, `bg_sheet.xml`, `bg_dialog_card.xml`, `progress_*.xml` and all icons are below.
### `res/drawable/bg_app.xml`

<!-- FILE: android/app/src/main/res/drawable/bg_app.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<!-- #05070B page with subtle cyan (top-right) and emerald (bottom-left) glows. -->
<layer-list xmlns:android="http://schemas.android.com/apk/res/android">
    <item>
        <shape android:shape="rectangle">
            <solid android:color="@color/bg" />
        </shape>
    </item>
    <item>
        <shape android:shape="rectangle">
            <gradient
                android:centerColor="#1422D3EE"
                android:centerX="0.92"
                android:centerY="0.04"
                android:endColor="#0022D3EE"
                android:gradientRadius="340dp"
                android:startColor="#3022D3EE"
                android:type="radial" />
        </shape>
    </item>
    <item>
        <shape android:shape="rectangle">
            <gradient
                android:centerColor="#1010B981"
                android:centerX="0.04"
                android:centerY="0.97"
                android:endColor="#0010B981"
                android:gradientRadius="320dp"
                android:startColor="#2810B981"
                android:type="radial" />
        </shape>
    </item>
</layer-list>
```
### `res/drawable/bg_bottom_nav.xml`

<!-- FILE: android/app/src/main/res/drawable/bg_bottom_nav.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<!-- #0E141F bottom navigation with a 1dp top hairline. -->
<layer-list xmlns:android="http://schemas.android.com/apk/res/android">
    <item>
        <shape android:shape="rectangle">
            <solid android:color="@color/nav_bg" />
        </shape>
    </item>
    <item
        android:height="1dp"
        android:gravity="top">
        <shape android:shape="rectangle">
            <solid android:color="@color/stroke" />
        </shape>
    </item>
</layer-list>
```
### `res/drawable/bg_button_danger.xml`

<!-- FILE: android/app/src/main/res/drawable/bg_button_danger.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<ripple xmlns:android="http://schemas.android.com/apk/res/android"
    android:color="#40FFFFFF">
    <item>
        <shape android:shape="rectangle">
            <corners android:radius="14dp" />
            <solid android:color="@color/danger_solid" />
        </shape>
    </item>
</ripple>
```
### `res/drawable/bg_button_ghost.xml`

<!-- FILE: android/app/src/main/res/drawable/bg_button_ghost.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<ripple xmlns:android="http://schemas.android.com/apk/res/android"
    android:color="#33FFFFFF">
    <item android:id="@android:id/mask">
        <shape android:shape="oval">
            <solid android:color="#FFFFFF" />
        </shape>
    </item>
</ripple>
```
### `res/drawable/bg_button_primary.xml`

<!-- FILE: android/app/src/main/res/drawable/bg_button_primary.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<ripple xmlns:android="http://schemas.android.com/apk/res/android"
    android:color="#33FFFFFF">
    <item>
        <shape android:shape="rectangle">
            <corners android:radius="14dp" />
            <gradient
                android:angle="0"
                android:endColor="@color/cyan"
                android:startColor="@color/primary"
                android:type="linear" />
        </shape>
    </item>
</ripple>
```
### `res/drawable/bg_button_surface.xml`

<!-- FILE: android/app/src/main/res/drawable/bg_button_surface.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<ripple xmlns:android="http://schemas.android.com/apk/res/android"
    android:color="#33FFFFFF">
    <item>
        <shape android:shape="rectangle">
            <corners android:radius="14dp" />
            <solid android:color="@color/surface_variant" />
            <stroke
                android:width="1dp"
                android:color="@color/stroke" />
        </shape>
    </item>
</ripple>
```
### `res/drawable/bg_button_surface_danger.xml`

<!-- FILE: android/app/src/main/res/drawable/bg_button_surface_danger.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<ripple xmlns:android="http://schemas.android.com/apk/res/android"
    android:color="#33EF4444">
    <item>
        <shape android:shape="rectangle">
            <corners android:radius="12dp" />
            <solid android:color="@color/danger_dim" />
            <stroke
                android:width="1dp"
                android:color="@color/danger_stroke" />
        </shape>
    </item>
</ripple>
```
### `res/drawable/bg_button_warning.xml`

<!-- FILE: android/app/src/main/res/drawable/bg_button_warning.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<ripple xmlns:android="http://schemas.android.com/apk/res/android"
    android:color="#40FFFFFF">
    <item>
        <shape android:shape="rectangle">
            <corners android:radius="14dp" />
            <solid android:color="@color/warning" />
        </shape>
    </item>
</ripple>
```
### `res/drawable/bg_card.xml`

<!-- FILE: android/app/src/main/res/drawable/bg_card.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<shape xmlns:android="http://schemas.android.com/apk/res/android"
    android:shape="rectangle">
    <corners android:radius="16dp" />
    <solid android:color="@color/surface" />
    <stroke
        android:width="1dp"
        android:color="@color/stroke" />
</shape>
```
### `res/drawable/bg_card_soft.xml`

<!-- FILE: android/app/src/main/res/drawable/bg_card_soft.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<shape xmlns:android="http://schemas.android.com/apk/res/android"
    android:shape="rectangle">
    <corners android:radius="12dp" />
    <solid android:color="@color/subbox_bg" />
    <stroke
        android:width="1dp"
        android:color="@color/stroke" />
</shape>
```
### `res/drawable/bg_chip.xml`

<!-- FILE: android/app/src/main/res/drawable/bg_chip.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<ripple xmlns:android="http://schemas.android.com/apk/res/android"
    android:color="#22FFFFFF">
    <item>
        <shape android:shape="rectangle">
            <corners android:radius="100dp" />
            <solid android:color="@color/surface_variant" />
            <stroke
                android:width="1dp"
                android:color="@color/stroke" />
        </shape>
    </item>
</ripple>
```
### `res/drawable/bg_chip_danger.xml`

<!-- FILE: android/app/src/main/res/drawable/bg_chip_danger.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<shape xmlns:android="http://schemas.android.com/apk/res/android"
    android:shape="rectangle">
    <corners android:radius="100dp" />
    <solid android:color="@color/danger_dim" />
    <stroke
        android:width="1dp"
        android:color="@color/danger_stroke" />
</shape>
```
### `res/drawable/bg_chip_emerald.xml`

<!-- FILE: android/app/src/main/res/drawable/bg_chip_emerald.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<shape xmlns:android="http://schemas.android.com/apk/res/android"
    android:shape="rectangle">
    <corners android:radius="100dp" />
    <solid android:color="@color/emerald_dim" />
    <stroke
        android:width="1dp"
        android:color="@color/emerald_stroke" />
</shape>
```
### `res/drawable/bg_chip_selected.xml`

<!-- FILE: android/app/src/main/res/drawable/bg_chip_selected.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<ripple xmlns:android="http://schemas.android.com/apk/res/android"
    android:color="#3322D3EE">
    <item>
        <shape android:shape="rectangle">
            <corners android:radius="100dp" />
            <solid android:color="@color/primary_dim" />
            <stroke
                android:width="1dp"
                android:color="@color/primary_stroke" />
        </shape>
    </item>
</ripple>
```
### `res/drawable/bg_chip_sky.xml`

<!-- FILE: android/app/src/main/res/drawable/bg_chip_sky.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<shape xmlns:android="http://schemas.android.com/apk/res/android"
    android:shape="rectangle">
    <corners android:radius="100dp" />
    <solid android:color="@color/cyan_dim" />
    <stroke
        android:width="1dp"
        android:color="@color/cyan_stroke" />
</shape>
```
### `res/drawable/bg_chip_warning.xml`

<!-- FILE: android/app/src/main/res/drawable/bg_chip_warning.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<shape xmlns:android="http://schemas.android.com/apk/res/android"
    android:shape="rectangle">
    <corners android:radius="100dp" />
    <solid android:color="@color/warning_dim" />
    <stroke
        android:width="1dp"
        android:color="@color/warning_stroke" />
</shape>
```
### `res/drawable/bg_circle_amber_oval.xml`

<!-- FILE: android/app/src/main/res/drawable/bg_circle_amber_oval.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<shape xmlns:android="http://schemas.android.com/apk/res/android"
    android:shape="oval">
    <solid android:color="@color/warning_dim" />
    <stroke
        android:width="1dp"
        android:color="@color/warning_stroke" />
</shape>
```
### `res/drawable/bg_circle_cyan.xml`

<!-- FILE: android/app/src/main/res/drawable/bg_circle_cyan.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<shape xmlns:android="http://schemas.android.com/apk/res/android"
    android:shape="rectangle">
    <corners android:radius="12dp" />
    <solid android:color="@color/primary_dim" />
    <stroke
        android:width="1dp"
        android:color="@color/primary_stroke" />
</shape>
```
### `res/drawable/bg_circle_danger.xml`

<!-- FILE: android/app/src/main/res/drawable/bg_circle_danger.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<shape xmlns:android="http://schemas.android.com/apk/res/android"
    android:shape="rectangle">
    <corners android:radius="12dp" />
    <solid android:color="@color/danger_dim" />
    <stroke
        android:width="1dp"
        android:color="@color/danger_stroke" />
</shape>
```
### `res/drawable/bg_circle_green.xml`

<!-- FILE: android/app/src/main/res/drawable/bg_circle_green.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<shape xmlns:android="http://schemas.android.com/apk/res/android"
    android:shape="rectangle">
    <corners android:radius="12dp" />
    <solid android:color="@color/emerald_dim" />
    <stroke
        android:width="1dp"
        android:color="@color/emerald_stroke" />
</shape>
```
### `res/drawable/bg_circle_sky.xml`

<!-- FILE: android/app/src/main/res/drawable/bg_circle_sky.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<shape xmlns:android="http://schemas.android.com/apk/res/android"
    android:shape="rectangle">
    <corners android:radius="12dp" />
    <solid android:color="@color/cyan_dim" />
    <stroke
        android:width="1dp"
        android:color="@color/cyan_stroke" />
</shape>
```
### `res/drawable/bg_circle_warning.xml`

<!-- FILE: android/app/src/main/res/drawable/bg_circle_warning.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<shape xmlns:android="http://schemas.android.com/apk/res/android"
    android:shape="rectangle">
    <corners android:radius="12dp" />
    <solid android:color="@color/warning_dim" />
    <stroke
        android:width="1dp"
        android:color="@color/warning_stroke" />
</shape>
```
### `res/drawable/bg_dialog_card.xml`

<!-- FILE: android/app/src/main/res/drawable/bg_dialog_card.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<shape xmlns:android="http://schemas.android.com/apk/res/android"
    android:shape="rectangle">
    <corners android:radius="20dp" />
    <solid android:color="@color/surface" />
    <stroke
        android:width="1dp"
        android:color="@color/stroke" />
</shape>
```
### `res/drawable/bg_dot_idle.xml`

<!-- FILE: android/app/src/main/res/drawable/bg_dot_idle.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<shape xmlns:android="http://schemas.android.com/apk/res/android"
    android:shape="oval">
    <solid android:color="@color/warning" />
</shape>
```
### `res/drawable/bg_dot_offline.xml`

<!-- FILE: android/app/src/main/res/drawable/bg_dot_offline.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<shape xmlns:android="http://schemas.android.com/apk/res/android"
    android:shape="oval">
    <solid android:color="@color/danger" />
</shape>
```
### `res/drawable/bg_dot_online.xml`

<!-- FILE: android/app/src/main/res/drawable/bg_dot_online.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<shape xmlns:android="http://schemas.android.com/apk/res/android"
    android:shape="oval">
    <solid android:color="@color/emerald_bright" />
</shape>
```
### `res/drawable/bg_header.xml`

<!-- FILE: android/app/src/main/res/drawable/bg_header.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<!-- #0E141F header with a 1dp bottom hairline. -->
<layer-list xmlns:android="http://schemas.android.com/apk/res/android">
    <item>
        <shape android:shape="rectangle">
            <solid android:color="@color/header_bg" />
        </shape>
    </item>
    <item
        android:height="1dp"
        android:gravity="bottom">
        <shape android:shape="rectangle">
            <solid android:color="@color/stroke" />
        </shape>
    </item>
</layer-list>
```
### `res/drawable/bg_input.xml`

<!-- FILE: android/app/src/main/res/drawable/bg_input.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<selector xmlns:android="http://schemas.android.com/apk/res/android">
    <item android:state_focused="true">
        <shape android:shape="rectangle">
            <corners android:radius="14dp" />
            <solid android:color="@color/input_bg" />
            <stroke
                android:width="1.5dp"
                android:color="@color/primary" />
        </shape>
    </item>
    <item>
        <shape android:shape="rectangle">
            <corners android:radius="14dp" />
            <solid android:color="@color/input_bg" />
            <stroke
                android:width="1dp"
                android:color="@color/stroke" />
        </shape>
    </item>
</selector>
```
### `res/drawable/bg_key.xml`

<!-- FILE: android/app/src/main/res/drawable/bg_key.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<ripple xmlns:android="http://schemas.android.com/apk/res/android"
    android:color="#33FFFFFF">
    <item>
        <shape android:shape="rectangle">
            <corners android:radius="10dp" />
            <solid android:color="@color/surface_variant" />
            <stroke
                android:width="1dp"
                android:color="@color/stroke" />
        </shape>
    </item>
</ripple>
```
### `res/drawable/bg_key_accent.xml`

<!-- FILE: android/app/src/main/res/drawable/bg_key_accent.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<ripple xmlns:android="http://schemas.android.com/apk/res/android"
    android:color="#3322D3EE">
    <item>
        <shape android:shape="rectangle">
            <corners android:radius="10dp" />
            <solid android:color="@color/primary_dim" />
            <stroke
                android:width="1dp"
                android:color="@color/primary_stroke" />
        </shape>
    </item>
</ripple>
```
### `res/drawable/bg_logo.xml`

<!-- FILE: android/app/src/main/res/drawable/bg_logo.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<shape xmlns:android="http://schemas.android.com/apk/res/android"
    android:shape="rectangle">
    <corners android:radius="22dp" />
    <gradient
        android:angle="315"
        android:endColor="@color/cyan"
        android:startColor="@color/primary"
        android:type="linear" />
</shape>
```
### `res/drawable/bg_nav_indicator.xml`

<!-- FILE: android/app/src/main/res/drawable/bg_nav_indicator.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<shape xmlns:android="http://schemas.android.com/apk/res/android"
    android:shape="rectangle">
    <corners android:radius="2dp" />
    <solid android:color="@color/primary" />
</shape>
```
### `res/drawable/bg_pill.xml`

<!-- FILE: android/app/src/main/res/drawable/bg_pill.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<shape xmlns:android="http://schemas.android.com/apk/res/android"
    android:shape="rectangle">
    <corners android:radius="100dp" />
    <solid android:color="@color/surface" />
    <stroke
        android:width="1dp"
        android:color="@color/stroke" />
</shape>
```
### `res/drawable/bg_power_danger.xml`

<!-- FILE: android/app/src/main/res/drawable/bg_power_danger.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<ripple xmlns:android="http://schemas.android.com/apk/res/android"
    android:color="#40EF4444">
    <item>
        <shape android:shape="rectangle">
            <corners android:radius="14dp" />
            <solid android:color="@color/danger_dim" />
            <stroke
                android:width="1dp"
                android:color="@color/danger_stroke" />
        </shape>
    </item>
</ripple>
```
### `res/drawable/bg_power_neutral.xml`

<!-- FILE: android/app/src/main/res/drawable/bg_power_neutral.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<ripple xmlns:android="http://schemas.android.com/apk/res/android"
    android:color="#33FFFFFF">
    <item>
        <shape android:shape="rectangle">
            <corners android:radius="14dp" />
            <solid android:color="@color/surface_variant" />
            <stroke
                android:width="1dp"
                android:color="@color/stroke" />
        </shape>
    </item>
</ripple>
```
### `res/drawable/bg_power_sky.xml`

<!-- FILE: android/app/src/main/res/drawable/bg_power_sky.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<ripple xmlns:android="http://schemas.android.com/apk/res/android"
    android:color="#4038BDF8">
    <item>
        <shape android:shape="rectangle">
            <corners android:radius="14dp" />
            <solid android:color="@color/cyan_dim" />
            <stroke
                android:width="1dp"
                android:color="@color/cyan_stroke" />
        </shape>
    </item>
</ripple>
```
### `res/drawable/bg_power_warning.xml`

<!-- FILE: android/app/src/main/res/drawable/bg_power_warning.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<ripple xmlns:android="http://schemas.android.com/apk/res/android"
    android:color="#40F59E0B">
    <item>
        <shape android:shape="rectangle">
            <corners android:radius="14dp" />
            <solid android:color="@color/warning_dim" />
            <stroke
                android:width="1dp"
                android:color="@color/warning_stroke" />
        </shape>
    </item>
</ripple>
```
### `res/drawable/bg_screen.xml`

<!-- FILE: android/app/src/main/res/drawable/bg_screen.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<shape xmlns:android="http://schemas.android.com/apk/res/android"
    android:shape="rectangle">
    <corners android:radius="16dp" />
    <solid android:color="@color/bg_deep" />
    <stroke
        android:width="1dp"
        android:color="@color/stroke" />
</shape>
```
### `res/drawable/bg_sheet.xml`

<!-- FILE: android/app/src/main/res/drawable/bg_sheet.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<shape xmlns:android="http://schemas.android.com/apk/res/android"
    android:shape="rectangle">
    <corners
        android:topLeftRadius="24dp"
        android:topRightRadius="24dp" />
    <solid android:color="@color/surface" />
    <stroke
        android:width="1dp"
        android:color="@color/stroke" />
</shape>
```
### `res/drawable/bg_terminal.xml`

<!-- FILE: android/app/src/main/res/drawable/bg_terminal.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<shape xmlns:android="http://schemas.android.com/apk/res/android"
    android:shape="rectangle">
    <corners android:radius="14dp" />
    <solid android:color="@color/bg_deep" />
    <stroke
        android:width="1dp"
        android:color="@color/stroke" />
</shape>
```
### `res/drawable/ic_arrow_forward.xml`

<!-- FILE: android/app/src/main/res/drawable/ic_arrow_forward.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:width="24dp"
    android:height="24dp"
    android:autoMirrored="true"
    android:viewportWidth="24"
    android:viewportHeight="24">
    <path
        android:fillColor="#00000000"
        android:strokeColor="#FFF1F5F9"
        android:strokeWidth="1.8"
        android:strokeLineCap="round"
        android:strokeLineJoin="round"
        android:pathData="M4,12 H20 M14,6 L20,12 L14,18" />
</vector>
```
### `res/drawable/ic_cancel.xml`

<!-- FILE: android/app/src/main/res/drawable/ic_cancel.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:width="24dp"
    android:height="24dp"
    android:viewportWidth="24"
    android:viewportHeight="24">
    <path
        android:fillColor="#00000000"
        android:strokeColor="#FFF1F5F9"
        android:strokeWidth="1.8"
        android:strokeLineCap="round"
        android:strokeLineJoin="round"
        android:pathData="M6,6 L18,18 M18,6 L6,18" />
</vector>
```
### `res/drawable/ic_check.xml`

<!-- FILE: android/app/src/main/res/drawable/ic_check.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:width="24dp"
    android:height="24dp"
    android:viewportWidth="24"
    android:viewportHeight="24">
    <path
        android:fillColor="#00000000"
        android:pathData="M5,12.5 L10,17.5 L19,7"
        android:strokeColor="#FFF1F5F9"
        android:strokeLineCap="round"
        android:strokeLineJoin="round"
        android:strokeWidth="2.2" />
</vector>
```
### `res/drawable/ic_chevron_right.xml`

<!-- FILE: android/app/src/main/res/drawable/ic_chevron_right.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:width="24dp"
    android:height="24dp"
    android:autoMirrored="true"
    android:viewportWidth="24"
    android:viewportHeight="24">
    <path
        android:fillColor="#00000000"
        android:strokeColor="#FFF1F5F9"
        android:strokeWidth="1.8"
        android:strokeLineCap="round"
        android:strokeLineJoin="round"
        android:pathData="M9,5 L16,12 L9,19" />
</vector>
```
### `res/drawable/ic_clock.xml`

<!-- FILE: android/app/src/main/res/drawable/ic_clock.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:width="24dp"
    android:height="24dp"
    android:viewportWidth="24"
    android:viewportHeight="24">
    <path
        android:fillColor="#00000000"
        android:strokeColor="#FFF1F5F9"
        android:strokeWidth="1.8"
        android:strokeLineCap="round"
        android:strokeLineJoin="round"
        android:pathData="M12,3.5 A8.5,8.5 0 1,0 12,20.5 A8.5,8.5 0 1,0 12,3.5 Z M12,7.5 V12 L15.2,14" />
</vector>
```
### `res/drawable/ic_cpu.xml`

<!-- FILE: android/app/src/main/res/drawable/ic_cpu.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:width="24dp"
    android:height="24dp"
    android:viewportWidth="24"
    android:viewportHeight="24">
    <path
        android:fillColor="#00000000"
        android:strokeColor="#FFF1F5F9"
        android:strokeWidth="1.8"
        android:strokeLineCap="round"
        android:strokeLineJoin="round"
        android:pathData="M7,7 H17 V17 H7 Z M10,10 H14 V14 H10 Z M10,3 V7 M14,3 V7 M10,17 V21 M14,17 V21 M3,10 H7 M3,14 H7 M17,10 H21 M17,14 H21" />
</vector>
```
### `res/drawable/ic_disks.xml`

<!-- FILE: android/app/src/main/res/drawable/ic_disks.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:width="24dp"
    android:height="24dp"
    android:viewportWidth="24"
    android:viewportHeight="24">
    <path
        android:fillColor="#00000000"
        android:strokeColor="#FFF1F5F9"
        android:strokeWidth="1.8"
        android:strokeLineCap="round"
        android:strokeLineJoin="round"
        android:pathData="M4,7 C4,5.3 7.6,4 12,4 C16.4,4 20,5.3 20,7 C20,8.7 16.4,10 12,10 C7.6,10 4,8.7 4,7 Z M4,7 V17 C4,18.7 7.6,20 12,20 C16.4,20 20,18.7 20,17 V7 M4,12 C4,13.7 7.6,15 12,15 C16.4,15 20,13.7 20,12" />
</vector>
```
### `res/drawable/ic_eye.xml`

<!-- FILE: android/app/src/main/res/drawable/ic_eye.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:width="24dp"
    android:height="24dp"
    android:viewportWidth="24"
    android:viewportHeight="24">
    <path
        android:fillColor="#00000000"
        android:strokeColor="#FFF1F5F9"
        android:strokeWidth="1.8"
        android:strokeLineCap="round"
        android:strokeLineJoin="round"
        android:pathData="M2.5,12 C5.5,7.2 8.8,5.5 12,5.5 C15.2,5.5 18.5,7.2 21.5,12 C18.5,16.8 15.2,18.5 12,18.5 C8.8,18.5 5.5,16.8 2.5,12 Z M15,12 A3,3 0 1,1 9,12 A3,3 0 1,1 15,12 Z" />
</vector>
```
### `res/drawable/ic_eye_off.xml`

<!-- FILE: android/app/src/main/res/drawable/ic_eye_off.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:width="24dp"
    android:height="24dp"
    android:viewportWidth="24"
    android:viewportHeight="24">
    <path
        android:fillColor="#00000000"
        android:strokeColor="#FFF1F5F9"
        android:strokeWidth="1.8"
        android:strokeLineCap="round"
        android:strokeLineJoin="round"
        android:pathData="M2.5,12 C5.5,7.2 8.8,5.5 12,5.5 C15.2,5.5 18.5,7.2 21.5,12 C18.5,16.8 15.2,18.5 12,18.5 C8.8,18.5 5.5,16.8 2.5,12 Z M15,12 A3,3 0 1,1 9,12 A3,3 0 1,1 15,12 Z M4,4 L20,20" />
</vector>
```
### `res/drawable/ic_gpu.xml`

<!-- FILE: android/app/src/main/res/drawable/ic_gpu.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:width="24dp"
    android:height="24dp"
    android:viewportWidth="24"
    android:viewportHeight="24">
    <path
        android:fillColor="#00000000"
        android:strokeColor="#FFF1F5F9"
        android:strokeWidth="1.8"
        android:strokeLineCap="round"
        android:strokeLineJoin="round"
        android:pathData="M3.5,6.5 H20.5 V17.5 H3.5 Z M15,12 A3,3 0 1,1 9,12 A3,3 0 1,1 15,12 Z M12,12 L12.01,12 M8,17.5 V20 M16,17.5 V20" />
</vector>
```
### `res/drawable/ic_home.xml`

<!-- FILE: android/app/src/main/res/drawable/ic_home.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:width="24dp"
    android:height="24dp"
    android:viewportWidth="24"
    android:viewportHeight="24">
    <path
        android:fillColor="#00000000"
        android:strokeColor="#FFF1F5F9"
        android:strokeWidth="1.8"
        android:strokeLineCap="round"
        android:strokeLineJoin="round"
        android:pathData="M3.5,10.5 L12,3.5 L20.5,10.5 M5.5,9 V20 H18.5 V9 M10,20 V14.5 H14 V20" />
</vector>
```
### `res/drawable/ic_keyboard.xml`

<!-- FILE: android/app/src/main/res/drawable/ic_keyboard.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:width="24dp"
    android:height="24dp"
    android:viewportWidth="24"
    android:viewportHeight="24">
    <path
        android:fillColor="#00000000"
        android:strokeColor="#FFF1F5F9"
        android:strokeWidth="1.8"
        android:strokeLineCap="round"
        android:strokeLineJoin="round"
        android:pathData="M3,6 H21 V18 H3 Z M7,10 L7.01,10 M11,10 L11.01,10 M15,10 L15.01,10 M7,14 H17" />
</vector>
```
### `res/drawable/ic_language.xml`

<!-- FILE: android/app/src/main/res/drawable/ic_language.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:width="24dp"
    android:height="24dp"
    android:viewportWidth="24"
    android:viewportHeight="24">
    <path
        android:fillColor="#00000000"
        android:strokeColor="#FFF1F5F9"
        android:strokeWidth="1.8"
        android:strokeLineCap="round"
        android:strokeLineJoin="round"
        android:pathData="M12,3.5 A8.5,8.5 0 1,0 12,20.5 A8.5,8.5 0 1,0 12,3.5 Z M3.5,12 H20.5 M12,3.5 C15,6.5 15,17.5 12,20.5 M12,3.5 C9,6.5 9,17.5 12,20.5" />
</vector>
```
### `res/drawable/ic_launcher.xml`

<!-- FILE: android/app/src/main/res/drawable/ic_launcher.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:width="108dp"
    android:height="108dp"
    android:viewportWidth="108"
    android:viewportHeight="108">
    <path
        android:fillColor="#05070B"
        android:pathData="M0,0h108v108h-108z" />
    <path
        android:fillColor="#0B0F17"
        android:pathData="M0,0h108v108h-108z" />
    <path
        android:fillColor="#00000000"
        android:pathData="M32,30 H76 A6,6 0 0 1 82,36 V60 A6,6 0 0 1 76,66 H32 A6,6 0 0 1 26,60 V36 A6,6 0 0 1 32,30 Z"
        android:strokeColor="#22D3EE"
        android:strokeLineCap="round"
        android:strokeLineJoin="round"
        android:strokeWidth="5" />
    <path
        android:fillColor="#00000000"
        android:pathData="M54,66 V78 M45,78 H63"
        android:strokeColor="#22D3EE"
        android:strokeLineCap="round"
        android:strokeLineJoin="round"
        android:strokeWidth="5" />
    <path
        android:fillColor="#00000000"
        android:pathData="M39,42 L45,48 L39,54"
        android:strokeColor="#38BDF8"
        android:strokeLineCap="round"
        android:strokeLineJoin="round"
        android:strokeWidth="5" />
    <path
        android:fillColor="#00000000"
        android:pathData="M53,54 H67"
        android:strokeColor="#10B981"
        android:strokeLineCap="round"
        android:strokeLineJoin="round"
        android:strokeWidth="5" />
</vector>
```
### `res/drawable/ic_link.xml`

<!-- FILE: android/app/src/main/res/drawable/ic_link.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:width="24dp"
    android:height="24dp"
    android:viewportWidth="24"
    android:viewportHeight="24">
    <path
        android:fillColor="#00000000"
        android:strokeColor="#FFF1F5F9"
        android:strokeWidth="1.8"
        android:strokeLineCap="round"
        android:strokeLineJoin="round"
        android:pathData="M9.5,14.5 L14.5,9.5 M8,11 L5.5,13.5 A3.5,3.5 0 0,0 10.5,18.5 L13,16 M16,13 L18.5,10.5 A3.5,3.5 0 0,0 13.5,5.5 L11,8" />
</vector>
```
### `res/drawable/ic_list.xml`

<!-- FILE: android/app/src/main/res/drawable/ic_list.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:width="24dp"
    android:height="24dp"
    android:viewportWidth="24"
    android:viewportHeight="24">
    <path
        android:fillColor="#00000000"
        android:strokeColor="#FFF1F5F9"
        android:strokeWidth="1.8"
        android:strokeLineCap="round"
        android:strokeLineJoin="round"
        android:pathData="M8,6 H20 M8,12 H20 M8,18 H20 M4,6 L4.01,6 M4,12 L4.01,12 M4,18 L4.01,18" />
</vector>
```
### `res/drawable/ic_lock.xml`

<!-- FILE: android/app/src/main/res/drawable/ic_lock.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:width="24dp"
    android:height="24dp"
    android:viewportWidth="24"
    android:viewportHeight="24">
    <path
        android:fillColor="#00000000"
        android:strokeColor="#FFF1F5F9"
        android:strokeWidth="1.8"
        android:strokeLineCap="round"
        android:strokeLineJoin="round"
        android:pathData="M7,10.5 H17 V19.5 H7 Z M9,10.5 V7.5 A3,3 0 0,1 15,7.5 V10.5 M12,14 V16.5" />
</vector>
```
### `res/drawable/ic_memory.xml`

<!-- FILE: android/app/src/main/res/drawable/ic_memory.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:width="24dp"
    android:height="24dp"
    android:viewportWidth="24"
    android:viewportHeight="24">
    <path
        android:fillColor="#00000000"
        android:strokeColor="#FFF1F5F9"
        android:strokeWidth="1.8"
        android:strokeLineCap="round"
        android:strokeLineJoin="round"
        android:pathData="M6,7 H18 V16 H6 Z M9,16 V19 M12,16 V19 M15,16 V19 M4,10 H6 M4,13 H6 M18,10 H20 M18,13 H20" />
</vector>
```
### `res/drawable/ic_monitor.xml`

<!-- FILE: android/app/src/main/res/drawable/ic_monitor.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:width="24dp"
    android:height="24dp"
    android:viewportWidth="24"
    android:viewportHeight="24">
    <path
        android:fillColor="#00000000"
        android:strokeColor="#FFF1F5F9"
        android:strokeWidth="1.8"
        android:strokeLineCap="round"
        android:strokeLineJoin="round"
        android:pathData="M3,4.5 H21 V16.5 H3 Z M8.5,20 H15.5 M12,16.5 V20" />
</vector>
```
### `res/drawable/ic_mouse.xml`

<!-- FILE: android/app/src/main/res/drawable/ic_mouse.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:width="24dp"
    android:height="24dp"
    android:viewportWidth="24"
    android:viewportHeight="24">
    <path
        android:fillColor="#00000000"
        android:strokeColor="#FFF1F5F9"
        android:strokeWidth="1.8"
        android:strokeLineCap="round"
        android:strokeLineJoin="round"
        android:pathData="M7,3.5 H17 V20.5 H7 Z M12,3.5 V9 M7,9 H17" />
</vector>
```
### `res/drawable/ic_power.xml`

<!-- FILE: android/app/src/main/res/drawable/ic_power.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:width="24dp"
    android:height="24dp"
    android:viewportWidth="24"
    android:viewportHeight="24">
    <path
        android:fillColor="#00000000"
        android:strokeColor="#FFF1F5F9"
        android:strokeWidth="1.8"
        android:strokeLineCap="round"
        android:strokeLineJoin="round"
        android:pathData="M12,3 V11 M6.7,6.4 A7.6,7.6 0 1,0 17.3,6.4" />
</vector>
```
### `res/drawable/ic_refresh.xml`

<!-- FILE: android/app/src/main/res/drawable/ic_refresh.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:width="24dp"
    android:height="24dp"
    android:viewportWidth="24"
    android:viewportHeight="24">
    <path
        android:fillColor="#00000000"
        android:strokeColor="#FFF1F5F9"
        android:strokeWidth="1.8"
        android:strokeLineCap="round"
        android:strokeLineJoin="round"
        android:pathData="M20,12 A8,8 0 1,1 17.6,6.2 M17.5,2.8 V6.6 H13.7" />
</vector>
```
### `res/drawable/ic_restart.xml`

<!-- FILE: android/app/src/main/res/drawable/ic_restart.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:width="24dp"
    android:height="24dp"
    android:viewportWidth="24"
    android:viewportHeight="24">
    <path
        android:fillColor="#00000000"
        android:strokeColor="#FFF1F5F9"
        android:strokeWidth="1.8"
        android:strokeLineCap="round"
        android:strokeLineJoin="round"
        android:pathData="M20,12 A8,8 0 1,1 17.6,6.2 M17.5,2.8 V6.6 H13.7" />
</vector>
```
### `res/drawable/ic_search.xml`

<!-- FILE: android/app/src/main/res/drawable/ic_search.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:width="24dp"
    android:height="24dp"
    android:viewportWidth="24"
    android:viewportHeight="24">
    <path
        android:fillColor="#00000000"
        android:strokeColor="#FFF1F5F9"
        android:strokeWidth="1.8"
        android:strokeLineCap="round"
        android:strokeLineJoin="round"
        android:pathData="M11,4 A7,7 0 1,0 11,18 A7,7 0 1,0 11,4 Z M16,16 L21,21" />
</vector>
```
### `res/drawable/ic_settings.xml`

<!-- FILE: android/app/src/main/res/drawable/ic_settings.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:width="24dp"
    android:height="24dp"
    android:viewportWidth="24"
    android:viewportHeight="24">
    <path
        android:fillColor="#00000000"
        android:strokeColor="#FFF1F5F9"
        android:strokeWidth="1.8"
        android:strokeLineCap="round"
        android:strokeLineJoin="round"
        android:pathData="M4,7 H20 M4,12 H20 M4,17 H20" />
    <path
        android:fillColor="#FFF1F5F9"
        android:pathData="M18,7 A2,2 0 1,1 14,7 A2,2 0 1,1 18,7 Z M10,12 A2,2 0 1,1 6,12 A2,2 0 1,1 10,12 Z M15,17 A2,2 0 1,1 11,17 A2,2 0 1,1 15,17 Z" />
</vector>
```
### `res/drawable/ic_shield.xml`

<!-- FILE: android/app/src/main/res/drawable/ic_shield.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:width="24dp"
    android:height="24dp"
    android:viewportWidth="24"
    android:viewportHeight="24">
    <path
        android:fillColor="#00000000"
        android:strokeColor="#FFF1F5F9"
        android:strokeWidth="1.8"
        android:strokeLineCap="round"
        android:strokeLineJoin="round"
        android:pathData="M12,3 L19,5.8 V11.5 C19,15.7 16.1,19.2 12,21 C7.9,19.2 5,15.7 5,11.5 V5.8 Z M9,12 L11.2,14.2 L15.2,10.2" />
</vector>
```
### `res/drawable/ic_stop.xml`

<!-- FILE: android/app/src/main/res/drawable/ic_stop.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:width="24dp"
    android:height="24dp"
    android:viewportWidth="24"
    android:viewportHeight="24">
    <path
        android:fillColor="#00000000"
        android:strokeColor="#FFF1F5F9"
        android:strokeWidth="1.8"
        android:strokeLineCap="round"
        android:strokeLineJoin="round"
        android:pathData="M6,6 H18 V18 H6 Z" />
</vector>
```
### `res/drawable/ic_tag.xml`

<!-- FILE: android/app/src/main/res/drawable/ic_tag.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:width="24dp"
    android:height="24dp"
    android:viewportWidth="24"
    android:viewportHeight="24">
    <path
        android:fillColor="#00000000"
        android:strokeColor="#FFF1F5F9"
        android:strokeWidth="1.8"
        android:strokeLineCap="round"
        android:strokeLineJoin="round"
        android:pathData="M3.5,12 L12,3.5 H20.5 V12 L12,20.5 Z M16.5,7.5 L16.51,7.5" />
</vector>
```
### `res/drawable/ic_terminal.xml`

<!-- FILE: android/app/src/main/res/drawable/ic_terminal.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:width="24dp"
    android:height="24dp"
    android:viewportWidth="24"
    android:viewportHeight="24">
    <path
        android:fillColor="#00000000"
        android:strokeColor="#FFF1F5F9"
        android:strokeWidth="1.8"
        android:strokeLineCap="round"
        android:strokeLineJoin="round"
        android:pathData="M3.5,4.5 H20.5 V19.5 H3.5 Z M7.5,9 L10.5,12 L7.5,15 M13,15 H16.5" />
</vector>
```
### `res/drawable/ic_thermo.xml`

<!-- FILE: android/app/src/main/res/drawable/ic_thermo.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:width="24dp"
    android:height="24dp"
    android:viewportWidth="24"
    android:viewportHeight="24">
    <path
        android:fillColor="#00000000"
        android:strokeColor="#FFF1F5F9"
        android:strokeWidth="1.8"
        android:strokeLineCap="round"
        android:strokeLineJoin="round"
        android:pathData="M10,14 V5 A2,2 0 0 1 14,5 V14 A4,4 0 1 1 10,14 Z M12,9 V17.5" />
</vector>
```
### `res/drawable/ic_trash.xml`

<!-- FILE: android/app/src/main/res/drawable/ic_trash.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:width="24dp"
    android:height="24dp"
    android:viewportWidth="24"
    android:viewportHeight="24">
    <path
        android:fillColor="#00000000"
        android:strokeColor="#FFF1F5F9"
        android:strokeWidth="1.8"
        android:strokeLineCap="round"
        android:strokeLineJoin="round"
        android:pathData="M4,7 H20 M9,7 V4.5 H15 V7 M6,7 L7,20 H17 L18,7 M10,11 V16 M14,11 V16" />
</vector>
```
### `res/drawable/ic_user.xml`

<!-- FILE: android/app/src/main/res/drawable/ic_user.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:width="24dp"
    android:height="24dp"
    android:viewportWidth="24"
    android:viewportHeight="24">
    <path
        android:fillColor="#00000000"
        android:strokeColor="#FFF1F5F9"
        android:strokeWidth="1.8"
        android:strokeLineCap="round"
        android:strokeLineJoin="round"
        android:pathData="M12,4 A3.5,3.5 0 1,0 12,11 A3.5,3.5 0 1,0 12,4 Z M5,20 C5,16 8,14 12,14 C16,14 19,16 19,20" />
</vector>
```
### `res/drawable/ic_warning.xml`

<!-- FILE: android/app/src/main/res/drawable/ic_warning.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:width="24dp"
    android:height="24dp"
    android:viewportWidth="24"
    android:viewportHeight="24">
    <path
        android:fillColor="#00000000"
        android:strokeColor="#FFF1F5F9"
        android:strokeWidth="1.8"
        android:strokeLineCap="round"
        android:strokeLineJoin="round"
        android:pathData="M12,4 L21,19.5 H3 Z M12,10 V14.5 M12,17 L12.01,17" />
</vector>
```
### `res/drawable/progress_amber.xml`

<!-- FILE: android/app/src/main/res/drawable/progress_amber.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<layer-list xmlns:android="http://schemas.android.com/apk/res/android">
    <item android:id="@android:id/background">
        <shape android:shape="rectangle">
            <corners android:radius="4dp" />
            <solid android:color="@color/stroke" />
        </shape>
    </item>
    <item android:id="@android:id/progress">
        <clip>
            <shape android:shape="rectangle">
                <corners android:radius="4dp" />
                <gradient
                    android:angle="0"
                    android:endColor="#FBBF24"
                    android:startColor="#D97706"
                    android:type="linear" />
            </shape>
        </clip>
    </item>
</layer-list>
```
### `res/drawable/progress_bar.xml`

<!-- FILE: android/app/src/main/res/drawable/progress_bar.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<layer-list xmlns:android="http://schemas.android.com/apk/res/android">
    <item android:id="@android:id/background">
        <shape android:shape="rectangle">
            <corners android:radius="4dp" />
            <solid android:color="@color/stroke" />
        </shape>
    </item>
    <item android:id="@android:id/progress">
        <clip>
            <shape android:shape="rectangle">
                <corners android:radius="4dp" />
                <gradient
                    android:angle="0"
                    android:endColor="#38BDF8"
                    android:startColor="#0EA5B7"
                    android:type="linear" />
            </shape>
        </clip>
    </item>
</layer-list>
```
### `res/drawable/progress_cyan.xml`

<!-- FILE: android/app/src/main/res/drawable/progress_cyan.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<layer-list xmlns:android="http://schemas.android.com/apk/res/android">
    <item android:id="@android:id/background">
        <shape android:shape="rectangle">
            <corners android:radius="4dp" />
            <solid android:color="@color/stroke" />
        </shape>
    </item>
    <item android:id="@android:id/progress">
        <clip>
            <shape android:shape="rectangle">
                <corners android:radius="4dp" />
                <gradient
                    android:angle="0"
                    android:endColor="#38BDF8"
                    android:startColor="#0EA5B7"
                    android:type="linear" />
            </shape>
        </clip>
    </item>
</layer-list>
```
### `res/drawable/progress_emerald.xml`

<!-- FILE: android/app/src/main/res/drawable/progress_emerald.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<layer-list xmlns:android="http://schemas.android.com/apk/res/android">
    <item android:id="@android:id/background">
        <shape android:shape="rectangle">
            <corners android:radius="4dp" />
            <solid android:color="@color/stroke" />
        </shape>
    </item>
    <item android:id="@android:id/progress">
        <clip>
            <shape android:shape="rectangle">
                <corners android:radius="4dp" />
                <gradient
                    android:angle="0"
                    android:endColor="#34D399"
                    android:startColor="#059669"
                    android:type="linear" />
            </shape>
        </clip>
    </item>
</layer-list>
```
### `res/drawable/progress_rose.xml`

<!-- FILE: android/app/src/main/res/drawable/progress_rose.xml -->
```xml
<?xml version="1.0" encoding="utf-8"?>
<layer-list xmlns:android="http://schemas.android.com/apk/res/android">
    <item android:id="@android:id/background">
        <shape android:shape="rectangle">
            <corners android:radius="4dp" />
            <solid android:color="@color/stroke" />
        </shape>
    </item>
    <item android:id="@android:id/progress">
        <clip>
            <shape android:shape="rectangle">
                <corners android:radius="4dp" />
                <gradient
                    android:angle="0"
                    android:endColor="#FB7185"
                    android:startColor="#DC2626"
                    android:type="linear" />
            </shape>
        </clip>
    </item>
</layer-list>
```
---

## Part E — Fonts
Bundled font files in `android/app/src/main/res/font/` (binaries not included in this markdown):

- `cairo_bold.ttf` — 68,748 bytes
- `cairo_extrabold.ttf` — 68,764 bytes
- `cairo_regular.ttf` — 68,604 bytes
- `cairo_semibold.ttf` — 68,764 bytes
- `jbmono_bold.ttf` — 56,936 bytes
- `jbmono_regular.ttf` — 57,000 bytes

- **UI / Arabic + Latin:** Cairo — Regular, SemiBold, Bold, ExtraBold (`cairo_regular`, `cairo_semibold`, `cairo_bold`, `cairo_extrabold`).
- **Mono / numbers, code, terminals, addresses:** JetBrains Mono — Regular, Bold (`jbmono_regular`, `jbmono_bold`).
- **Licenses:** `android/licenses/OFL-Cairo.txt` and `android/licenses/OFL-JetBrainsMono.txt` (SIL Open Font License). Both fonts are free to download from Google Fonts for mockups.
---

## Part F — Where the Kotlin UI behavior lives (not embedded here)

To keep this file focused and smaller for AI ingestion, Kotlin logic is not copied. If behavior/dynamic styling details are needed, the public repo has:

- `android/app/src/main/java/com/pcremote/app/MainActivity.kt` — screen switching, login (including the Online card's optional 8-digit pairing code validation and `https://t.me/<bot>?start=<code>` intent), settings/language/confirm/keyboard overlays, dashboard rendering (temperature pills, GPU card visibility, progress colors), process/disk/terminal binding, custom toast.
- `android/app/src/main/java/com/pcremote/app/RemoteScreenView.kt` — live screen frame with rounded corners, loading state, mouse/touch gestures.
- `android/app/src/main/java/com/pcremote/app/ProcessAdapter.kt` — process rows and protected badge.
- `android/app/src/main/java/com/pcremote/app/Models.kt`, `Format.kt`, `Lang.kt` — data model, number/byte/temperature formatting, per-app locale wrapping.
- Repo: https://github.com/kremm3lm/pc-remote/tree/main/android/app/src/main
- Installable APK: https://github.com/kremm3lm/pc-remote/releases/download/v1.2.0/PC-Remote.apk
- Full README (English): https://github.com/kremm3lm/pc-remote/blob/main/README.md

### Dynamic design details (extracted from Kotlin, useful when mocking)
- **Online card (login):** `loginOnlineCode` starts empty every time the login screen is shown and `loginOnlineError` is hidden. On tap of `loginOpenBot`, an empty code opens `https://t.me/<online_bot_username>`; a non-empty code must be exactly 8 digits or the rose inline error "The pairing code must be 8 digits." shows. If no Telegram app/browser handles the link, the rose inline error "Could not open Telegram..." shows instead. The card is hidden together with the rest of the login screen once a Local session connects. `online_bot_username` is `pcremote_online_bot` in the source tree.
- **Default/unavailable data:** dashboard values show `"—"`; the GPU card is `View.GONE` unless at least one of `gpuName`, `gpuPercent`, `gpuTempC` is reported; the battery chip hides when no battery is reported; temperature pills hide when no temperature is reported.
- **Bars:** CPU usage bar, GPU usage bar, RAM bar and disk bars all share the same thresholds via `levelProgress`: rose at ≥85%, amber at ≥65%, otherwise **cyan** for CPU/GPU and **emerald** for RAM/disks. A GPU bar with no GPU usage value stays cyan at 0. Disk percentage text and dashboard level colors use the same 65%/85% thresholds (emerald/cyan → amber → rose).
- **Progress drawables:** `progress_bar`/`progress_cyan` (cyan gradient), `progress_emerald`, `progress_amber`, `progress_rose`; ProgressBar `progress` is set to integer 0–100.
- **Battery chip:** hidden when battery percent is null; colors: rose below 15%, amber below 35%, else emerald; battery detail shows charging/plugged state when available.
- **Dialog behavior:** every overlay uses the same `#99000000` scrim; clicking the scrim or Cancel dismisses it. The language dialog's check icons are shown only for the active choice at runtime (all three exist in XML). Confirm dialog button labels and title/message are set per action; `confirmOk` always uses the rose `bg_button_danger` style.
- **Bottom sheet layout:** in RTL/Arabic the settings sheet and all dialogs mirror horizontally (icons and chevrons on the opposite side), except forced-LTR strings (hostname, address, version text layout).
- **Temperature pill colors:** `< 70°C` emerald for CPU / cyan for GPU, `≥ 70°C` amber, `≥ 85°C` rose. Background `bg_chip_emerald` / `bg_chip_sky` / `bg_chip_warning` / `bg_chip_danger`. Text format: whole number if within 0.05°C of an integer, otherwise one decimal (e.g. `44°C`, `41.5°C`). GPU sub-line separator is `" • "` (VRAM info + `Hotspot NN°C`).
- **Temperature samples in this layout's data contract:** `cpu_temp_c`, `gpu_temp_c`, `gpu_hotspot_c` (nullable numbers in °C). GPU edge ~44°C and hotspot ~47°C; CPU may be `null` and its pill is hidden.
- **Status pill:** Online = emerald dot + cyan "Online"; Connecting… = amber dot + secondary grey "Connecting..."; Offline = rose dot + rose "Offline". Tapping the pill refreshes data immediately.
- **Bottom nav:** selected tab = cyan icon + cyan label in Cairo Bold; unselected = `text_secondary` icon + label in Cairo Regular. No underline; selection is color + weight only.
- **Remote status states:** streaming/open = cyan text + emerald dot; stream-lost/retrying = amber text + amber dot; offline/connecting = secondary grey text + rose dot (per `setRemoteStatus` mapping). Frame-info line reads `1280×720 • JPEG`.
- **Terminal console:** background `#06090F` (`bg_terminal`), mono 12sp, forced `ltr`; welcome title/command prompt cyan bold, command text light-bold, output off-white, notices muted, warnings/exit-code/truncation amber, timeout/error messages rose. The input field is forced `ltr` too. Send (primary gradient, dark ink) becomes a rose Stop button while a command runs, turns into a neutral disabled button showing “…” while sending, and reads "Stopping…" (rose, disabled) while stopping. Top Clear is a neutral chip; the separate top Stop (`bg_button_surface_danger`, rose text) is visible while a command is active and disabled at 55% alpha while stopping. Shell selector chips dim to 50% alpha while busy.
- **Language and direction:** root `layoutDirection="locale"`; Arabic flips horizontal layouts but `android:layoutDirection="ltr"` is set explicitly on address inputs, terminal output/input, keyboard command inputs, and mono data rows. The login language chip text is the language you switch TO (e.g. "العربية" while in English).
- **RTL caution for mockups:** in Arabic, the header stays logically mirrored (back/gear opposite, pill + host on the other side), bottom nav order flips, card label rows flip, progress bars fill from the right by platform mirroring, while the terminal console stays LTR. Use Cairo for Arabic with slightly taller line height; Latin digits and symbols use JetBrains Mono.

*End of design source snapshot.*
