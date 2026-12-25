# PC Remote Agent

Lightweight, zero-dependency remote PC monitoring and control system — a standalone **Rust** Windows agent paired with a native **Android** app (Kotlin / XML Views).

> Monitor CPU/GPU temperatures, manage processes, browse storage drives, stream your screen live over WebSocket, and run persistent PowerShell/CMD sessions from your phone over your local network.

---

## 📸 Screenshots

| Home | Processes | Disks | Remote | Terminal |
|:---:|:---:|:---:|:---:|:---:|
| <img src="docs/screenshots/home.jpg" width="180" alt="Home Dashboard" /> | <img src="docs/screenshots/processes.jpg" width="180" alt="Processes" /> | <img src="docs/screenshots/disks.jpg" width="180" alt="Disks" /> | <img src="docs/screenshots/remote.jpeg" width="180" alt="Remote Control" /> | <img src="docs/screenshots/terminal.jpg" width="180" alt="Terminal" /> |
| System monitor, GPU/CPU temps & power | Search, sort & manage processes | Drive usage & capacity bars | Live screen stream & shortcuts | Persistent PowerShell & CMD |

---

## ✨ Features

### 🖥️ System Dashboard (Home)
* Real-time device status, uptime, and active user info.
* **CPU** usage, core/thread count, and clock speed.
* **GPU** usage, VRAM usage, core temperature, and hotspot temperature.
* **Memory (RAM)** usage and total capacity.
* Quick **Power actions** (Shut down, Restart, Lock screen, Cancel scheduled action) with confirmation prompts.

### ⚙️ Process Manager
* Search processes by name or PID.
* Sort by **Top CPU**, **Top RAM**, or **Name**.
* One-tap **Kill** action with protection for critical/self processes (`pc-remote-agent.exe`).

### 💾 Storage & Disks
* Overview of all connected drives with total, used, and free space.
* Visual capacity bars highlighting high disk usage.

### 📱 Live Remote Control
* Real-time screen streaming via **WebSocket** (`1280×720 • JPEG`, ~10 FPS).
* Touch gestures: Tap (left click), Long press (right click), Double-tap (open), Two fingers (scroll).
* Send text directly from phone to PC.
* **Quick keys** (`Keyboard`, `Right click`, `Double click`, `Esc`, `Enter`) and **Shortcuts** (`Alt+Tab`, `Win+D`, `Ctrl+C`, `Ctrl+V`, `Ctrl+Z`).

### 💻 Persistent Remote Terminal
* Switch seamlessly between **PowerShell** and **CMD**.
* Persistent sessions keep your working directory and variables between commands.
* Built-in safety limits: `8000` chars input, `120s` timeout per command, `200 KB` output cap.

---

## 🏗️ Architecture

| Component | Stack | Highlights |
|---|---|---|
| **Windows Agent** | Rust (Win32 / GDI GUI + CLI) | Single ~1.3 MB executable, no runtime dependencies, SHA-256 PIN/token auth |
| **Android App** | Kotlin + Raw XML Views | ~235 KB APK (Android 8+), no Compose/AndroidX bloat, dark **Obsidian** UI with Arabic (RTL) & English (LTR) support |

---

## 🚀 Quick Start

### 1. Run the Windows Agent
1. Launch `pc-remote-agent.exe` on your Windows 10/11 PC.
2. Note the **Pairing PIN** and local IP address shown in the agent window.
3. Make sure your phone and PC are on the same local network (or accessible via LAN).

### 2. Connect from the Android App
1. Install and open the **PC Remote** APK on your Android 8+ device.
2. Enter your PC's IP address and the Pairing PIN.
3. Once connected, you can monitor stats, control the screen, and open a remote terminal immediately.

---

## 🔐 Security
* **SHA-256 PIN/Token authentication** between the mobile client and Windows agent.
* Process kill protection prevents accidentally terminating the remote agent itself.
* Always keep pairing PINs and local IPs private if exposing screenshots or logs publicly.

---

## 📁 Project Structure

```text
├── agent/                  # Rust Windows agent (Win32/GDI GUI + CLI + WebSocket server)
├── android/                # Native Kotlin + XML Views Android app
└── docs/
    └── screenshots/
        ├── home.jpg
        ├── processes.jpg
        ├── disks.jpg
        ├── remote.jpeg
        └── terminal.jpg
