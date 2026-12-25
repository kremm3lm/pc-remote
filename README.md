<div align="center">

# 🖥️ PC Remote

**Control your Windows PC from your Android phone over local Wi-Fi — lightweight, native, and bilingual.**

[![Version](https://img.shields.io/badge/version-1.1.0-22D3EE?style=flat-square)](https://github.com/kremm3lm/pc-remote)
[![Agent](https://img.shields.io/badge/agent-Rust%20%E2%80%A2%20~1.35%20MB-10B981?style=flat-square&logo=rust&logoColor=white)](agent/)
[![Android](https://img.shields.io/badge/Android-8.0%2B%20%E2%80%A2%20~456%20KB-3DDC84?style=flat-square&logo=android&logoColor=white)](android/)
[![Languages](https://img.shields.io/badge/UI-English%20%7C%20%D8%A7%D9%84%D8%B9%D8%B1%D8%A8%D9%8A%D8%A9-F59E0B?style=flat-square)](#language-english--arabic)
[![Platform](https://img.shields.io/badge/Windows-10%2F11%20(64--bit)-0078D6?style=flat-square&logo=windows&logoColor=white)](#requirements)

</div>

A fast, zero-bloat remote control suite pairing a **native Rust Windows agent** (`pc-remote-agent.exe`, ~1.35 MB — no Python, .NET, or runtime required) with a **lightweight Android app** (Kotlin + XML Views, ~456 KB APK including bundled **Cairo** and **JetBrains Mono** fonts).

---

## ✨ Key Features

- **Obsidian Dark UI:** Clean dark-navy interface (`#05070B` / `#131A26`) with cyan/emerald accents, gradient progress bars, custom SVG line icons, and zero system-dialog clutter.
- **Bilingual (English & Arabic):** Both the app and the Windows agent auto-detect your device language and let you switch live with instant RTL/LTR mirroring.
- **Native Agent GUI:** Lightweight Win32/GDI desktop window (no Electron or WebView) showing the pairing PIN, LAN addresses, live connection status, and real-time stream quality controls.
- **Live Screen & Input:** JPEG screen streaming (~10 FPS default) over WebSocket with full touch-mouse gestures and keyboard shortcuts (including Arabic text input).
- **Hardware & Temperature Monitor:** Real-time CPU, GPU, VRAM, RAM, uptime, battery, and hardware temperatures (AMD ADL GPU edge/hotspot + CPU thermal zones when exposed).
- **Process & Disk Management:** Search, sort, and kill unprotected processes; inspect disk usage across all drives.
- **Power Controls:** Shut down, restart, lock screen, or cancel a scheduled shutdown — all behind confirmation dialogs.
- **Persistent Terminal:** Built-in **PowerShell** and **CMD** sessions with live streaming output, persistent working directory/variables, UTF-8 Arabic support, and a kill-tree **Stop** button.

---

## 📋 Table of Contents

- [Requirements & Files](#requirements--files)
- [Quick Start](#quick-start)
- [Using the App](#using-the-app)
- [Language (English & Arabic)](#language-english--arabic)
- [Security](#security)
- [CLI Options & Dry-Run Mode](#cli-options--dry-run-mode)
- [Firewall & Connectivity](#firewall--connectivity)
- [Troubleshooting](#troubleshooting)
- [API Reference](#api-reference)
- [Building from Source](#building-from-source
