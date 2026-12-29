//! PC Remote Agent (Rust) — control this Windows PC from an Android phone.
//!
//! Lightweight native replacement for the earlier Python agent. Serves the
//! same REST + WebSocket protocol, so the Android app needs no changes.
//!
//! Started with no arguments it opens a small native desktop window (PIN,
//! addresses, connected-phone status). Started with CLI arguments it behaves
//! like a classic console program (banner, `--help`, Ctrl+C to stop).
#![cfg_attr(not(test), windows_subsystem = "windows")]

mod chrome;
mod config;
mod files;
mod gui;
mod input;
mod netinfo;
mod netmode;
mod online;
mod screen;
mod security;
mod server;
mod startup;
mod system_ops;
mod temps;
mod terminal;
mod themes;
mod updater;

use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

use clap::Parser;
use tokio::net::TcpListener;

use crate::config::{AgentConfig, ConfigError, ConfigStore};
use crate::gui::AddrEntry;
use crate::server::{router, AppState, APP_NAME, APP_VERSION};
use crate::system_ops::get_lan_urls;

/// PC Remote Agent - control this Windows PC from your Android phone.
#[derive(Debug, Parser)]
#[command(name = "pc-remote-agent", version = APP_VERSION, about)]
struct Cli {
    /// Bind address (default: 0.0.0.0)
    #[arg(long)]
    host: Option<String>,

    /// Port (default: 8765)
    #[arg(long)]
    port: Option<i32>,

    /// Set a new 4-12 digit pairing PIN and save it (e.g. --pin 246810)
    #[arg(long)]
    pin: Option<String>,

    /// Path to config file (default: agent_config.json next to the exe)
    #[arg(long)]
    config: Option<PathBuf>,

    /// Safe demo mode: stream screen and show stats, but do not control input, close processes or power off
    #[arg(long = "dry-run")]
    dry_run: bool,

    /// Screen stream FPS (default: 10)
    #[arg(long)]
    fps: Option<f64>,

    /// Max stream width in pixels (256-7680; default: 1280 = 720p)
    #[arg(long = "max-width")]
    max_width: Option<i32>,

    /// JPEG quality 25-90 (default: 60)
    #[arg(long)]
    quality: Option<i32>,

    /// Open the desktop window (this is already the default when no arguments are given)
    #[arg(long)]
    gui: bool,

    /// Stay in console mode even when no other argument is given
    #[arg(long)]
    cli: bool,

    /// Online relay base URL override (default: the public PC Remote relay)
    #[arg(long)]
    relay: Option<String>,

    /// Block all outbound internet traffic (Telegram relay and updates):
    /// on | off, or print the current mode with status
    #[arg(
        long = "local-only",
        value_name = "on|off|status",
        num_args = 0..=1,
        default_missing_value = "on"
    )]
    local_only: Option<String>,

    /// Install the latest agent update in place and exit (no console needed)
    #[arg(long)]
    update: bool,

    /// Check whether a newer agent build is available and print the result
    #[arg(long = "check-update")]
    check_update: bool,

    /// Legacy CLI install for this Windows user (normal installs use PC-Remote-Setup.exe):
    /// copy to LocalAppData, add shortcuts and Start with Windows, then open the installed copy
    #[arg(long)]
    install: bool,

    /// Uninstall PC Remote Agent (opens the setup uninstaller when installed with PC-Remote-Setup.exe)
    #[arg(long)]
    uninstall: bool,

    /// Turn Start with Windows on or off: on | off, or print it with status
    #[arg(long, value_name = "on|off|status")]
    autostart: Option<String>,
}

/// Configuration after merging saved settings with command-line overrides.
struct Prepared {
    store: ConfigStore,
    config: AgentConfig,
    shown_pin: Option<String>,
    dry_run: bool,
    /// `--relay` override for this run only (never saved to the config file).
    relay: Option<String>,
}

fn prepare(cli: &Cli) -> Result<Prepared, (String, u8)> {
    let store = ConfigStore::new(cli.config.clone());
    let (mut config, shown_pin) = store
        .prepare(cli.pin.as_deref())
        .map_err(|ConfigError(message)| (format!("Configuration error: {message}"), 2))?;

    if let Some(host) = &cli.host {
        config.host = host.trim().to_string();
    }
    if let Some(port) = cli.port {
        if !(1..=65535).contains(&port) {
            return Err(("Port must be between 1 and 65535".to_string(), 2));
        }
        config.port = port as u16;
    }
    if let Some(fps) = cli.fps {
        if fps.is_finite() {
            config.fps = fps.clamp(1.0, 20.0);
        }
    }
    if let Some(max_width) = cli.max_width {
        config.max_width = crate::screen::clamp_max_width(max_width);
    }
    if let Some(quality) = cli.quality {
        config.jpeg_quality = quality.clamp(25, 90);
    }
    let relay = cli
        .relay
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string);

    Ok(Prepared {
        store,
        config,
        shown_pin,
        dry_run: cli.dry_run,
        relay,
    })
}

/// Addresses to list in the window's "phone app" card, top to bottom.
fn build_entries(config: &AgentConfig) -> Vec<AddrEntry> {
    let port = config.port;
    let host = config.host.trim();
    let wildcard = matches!(host, "0.0.0.0" | "::" | "");
    if wildcard {
        let mut entries: Vec<AddrEntry> = get_lan_urls(port)
            .into_iter()
            .map(|url| AddrEntry::Url { url, lan: true })
            .collect();
        if entries.is_empty() {
            entries.push(AddrEntry::NoLan);
        }
        entries.push(AddrEntry::Url {
            url: format!("http://127.0.0.1:{port}"),
            lan: false,
        });
        entries
    } else if host.starts_with("127.") || host.eq_ignore_ascii_case("localhost") {
        vec![AddrEntry::Url {
            url: format!("http://{host}:{port}"),
            lan: false,
        }]
    } else {
        vec![AddrEntry::Url {
            url: format!("http://{host}:{port}"),
            lan: true,
        }]
    }
}

fn print_banner(config: &AgentConfig, shown_pin: Option<&str>, dry_run: bool, online_code: &str) {
    let line = "=".repeat(62);
    println!("{line}");
    println!("  {APP_NAME} {APP_VERSION}");
    println!("{line}");
    match shown_pin {
        Some(pin) => {
            println!("  Pairing PIN : {pin}");
            println!("  (Stored as a hash plus a Windows-encrypted copy for this user.)");
        }
        None => {
            println!("  Pairing PIN : hidden (use  --pin 1234  or Change PIN to set a new one)");
        }
    }
    println!();
    println!("  Enter this address in the phone app:");
    println!("    Local : http://127.0.0.1:{}", config.port);
    if matches!(config.host.as_str(), "0.0.0.0" | "::" | "") {
        let urls = get_lan_urls(config.port);
        if urls.is_empty() {
            println!("    Phone : (no LAN address found - check Wi-Fi / network)");
        } else {
            for url in urls {
                println!("    Phone : {url}");
            }
        }
    } else if !config.host.starts_with("127.") {
        println!("    Phone : http://{}:{}", config.host, config.port);
    }
    println!();
    if config.local_only {
        println!("  Local-only mode: ON — all internet traffic is blocked");
        println!("  Telegram relay and software updates are off; LAN access keeps working.");
    } else {
        println!("  Online (Telegram bot): pairing code {online_code}");
        println!("  Open the bot from the app's Online section and send this code.");
    }
    println!();
    if dry_run {
        println!("  !! DRY-RUN MODE: no input, process closing or power action is executed.");
        println!();
    }
    println!("  Keep this window open while using the phone app. Press Ctrl+C to stop.");
    println!("{line}");
    use std::io::Write;
    let _ = std::io::stdout().flush();
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
}

/// Classic console mode. Because the exe is built for the Windows GUI
/// subsystem, attach to the console of the shell that started us so the
/// banner / `--help` / errors show up where the user expects them.
#[cfg(all(windows, not(test)))]
fn attach_parent_console() {
    use windows::Win32::System::Console::{
        AllocConsole, AttachConsole, GetStdHandle, ATTACH_PARENT_PROCESS, STD_OUTPUT_HANDLE,
    };
    unsafe {
        // stdout already redirected to a pipe/file (tests, scripts) or inherited:
        // leave those handles alone.
        if let Ok(handle) = GetStdHandle(STD_OUTPUT_HANDLE) {
            if !handle.is_invalid() && !handle.0.is_null() {
                return;
            }
        }
        if AttachConsole(ATTACH_PARENT_PROCESS).is_err() {
            // Started from Explorer while passing arguments: give the CLI its own console.
            let _ = AllocConsole();
        }
    }
}

fn main() -> ExitCode {
    let raw: Vec<std::ffi::OsString> = std::env::args_os().collect();
    // `--uninstall` may hand off to the Inno Setup uninstaller in the installed
    // folder; do not hold the instance mutex in that case or the uninstaller
    // would think the agent is still running and refuse to start.
    let uninstalling = raw.iter().skip(1).any(|arg| arg.to_str() == Some("--uninstall"));
    if !uninstalling {
        // Held from startup until exit; the setup/uninstaller checks for it via
        // AppMutex and asks the user to close the agent before replacing files.
        startup::hold_instance_mutex();
    }

    let is_help_or_version = raw.iter().skip(1).any(|arg| {
        matches!(
            arg.to_str(),
            Some("--help" | "-h" | "--version" | "-V")
        )
    });
    let has_gui_flag = raw.iter().skip(1).any(|arg| arg.to_str() == Some("--gui"));
    let has_cli_flag = raw.iter().skip(1).any(|arg| arg.to_str() == Some("--cli"));
    let has_update_flag = raw
        .iter()
        .skip(1)
        .any(|arg| matches!(arg.to_str(), Some("--update" | "--check-update")));
    let has_manage_flag = raw.iter().skip(1).any(|arg| {
        arg.to_str().is_some_and(|value| {
            matches!(value, "--install" | "--uninstall" | "--autostart" | "--local-only")
                || value.starts_with("--autostart=")
                || value.starts_with("--local-only=")
        })
    });
    let gui_mode = !is_help_or_version
        && !has_cli_flag
        && !has_update_flag
        && !has_manage_flag
        && (raw.len() <= 1 || has_gui_flag);

    // A previous self-update renamed the old exe to `*.old`; clean leftovers
    // now that this process no longer holds it open.
    if let Some(exe) = updater::current_exe_path() {
        updater::cleanup_old_executable(&exe);
    }

    if gui_mode {
        return run_gui_mode();
    }

    #[cfg(all(windows, not(test)))]
    attach_parent_console();

    let runtime = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(err) => {
            eprintln!("Could not start the async runtime: {err}");
            return ExitCode::from(1);
        }
    };
    runtime.block_on(run_cli())
}

async fn run_cli() -> ExitCode {
    let cli = Cli::parse();

    if cli.install {
        return run_install_command(&cli);
    }
    if cli.uninstall {
        return run_uninstall_command();
    }
    if let Some(mode) = &cli.autostart {
        return run_autostart_command(mode);
    }
    if let Some(mode) = &cli.local_only {
        return run_local_only_command(&cli, mode);
    }
    if cli.update || cli.check_update {
        return run_update_command(&cli);
    }

    let prepared = match prepare(&cli) {
        Ok(prepared) => prepared,
        Err((message, code)) => {
            eprintln!("{message}");
            return ExitCode::from(code);
        }
    };
    let config = prepared.config;

    let bind_host = config.host.clone();
    let bind_port = config.port;
    let listener = match TcpListener::bind((bind_host.as_str(), bind_port)).await {
        Ok(listener) => listener,
        Err(err) => {
            eprintln!("Could not bind to {bind_host}:{bind_port}: {err}");
            return ExitCode::from(1);
        }
    };

    let state = Arc::new(AppState::new(
        prepared.store,
        config.clone(),
        prepared.dry_run,
    ));
    let app = router(state.clone());

    let online_code = online::new_pairing_code();
    let net = netmode::NetMode::new(config.local_only);
    let online_status = Arc::new(online::OnlineStatus::new(online_code.clone(), net));
    online::spawn(state, online_status, prepared.relay.clone());

    print_banner(&config, prepared.shown_pin.as_deref(), prepared.dry_run, &online_code);

    let service = app.into_make_service_with_connect_info::<SocketAddr>();
    if let Err(err) = axum::serve(listener, service)
        .with_graceful_shutdown(shutdown_signal())
        .await
    {
        eprintln!("Server error: {err}");
        return ExitCode::from(1);
    }
    println!("Agent stopped.");
    ExitCode::SUCCESS
}

/// `--check-update` / `--update`: check the configured relay's update server
/// without starting the agent server. `--update` swaps the exe in place, then
/// starts the new build (which opens its window as usual).
fn run_update_command(cli: &Cli) -> ExitCode {
    let store = ConfigStore::new(cli.config.clone());
    let config = match store.load() {
        Ok(config) => config,
        Err(err) => {
            eprintln!("Configuration error: {err}");
            return ExitCode::from(2);
        }
    };
    if config.local_only {
        let message = "Local-only mode is on — internet access is blocked (turn it off with --local-only off)";
        if cli.check_update {
            eprintln!("Update check failed: {message}");
        } else {
            eprintln!("Update failed: {message}");
        }
        return ExitCode::from(1);
    }
    let base = online::update_base_url(&config, cli.relay.as_deref());
    if cli.check_update {
        return match updater::fetch_manifest(&base) {
            Ok(release) => match updater::is_newer_version(&release.version, APP_VERSION) {
                Ok(true) => {
                    println!(
                        "Update available: v{} (installed: v{})",
                        release.version, APP_VERSION
                    );
                    let notes = release.notes.trim();
                    if !notes.is_empty() {
                        println!("{notes}");
                    }
                    ExitCode::SUCCESS
                }
                Ok(false) => {
                    println!("Already up to date: v{APP_VERSION}");
                    ExitCode::SUCCESS
                }
                Err(err) => {
                    eprintln!("Update check failed: {err}");
                    ExitCode::from(1)
                }
            },
            Err(err) => {
                eprintln!("Update check failed: {err}");
                ExitCode::from(1)
            }
        };
    }
    let Some(target) = updater::current_exe_path() else {
        eprintln!("Could not locate the running agent executable");
        return ExitCode::from(1);
    };
    let mut on_state = |state: updater::UpdateState| {
        if let Some(line) = state.cli_line() {
            println!("{line}");
        }
    };
    let net = netmode::NetMode::new(config.local_only);
    match updater::perform_update(&base, &target, APP_VERSION, &net, &mut on_state) {
        Ok(outcome) if outcome.updated => match updater::spawn_restarted_agent(&target) {
            Ok(()) => {
                println!("Started PC Remote Agent v{}.", outcome.version);
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("{err}");
                ExitCode::from(1)
            }
        },
        Ok(_) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("Update failed: {err}");
            ExitCode::from(1)
        }
    }
}

/// `--install`: copies the agent into the current user's local Programs folder
/// (migrating `agent_config.json` when it is not installed yet), turns on
/// Start with Windows, adds Start Menu/Desktop shortcuts and opens the
/// installed copy unless another agent is still listening on the port.
fn run_install_command(cli: &Cli) -> ExitCode {
    let Some(source_exe) = updater::current_exe_path() else {
        eprintln!("Could not locate the running agent executable");
        return ExitCode::from(1);
    };
    let dir = match startup::install_dir() {
        Ok(dir) => dir,
        Err(err) => {
            eprintln!("Install failed: {err}");
            return ExitCode::from(1);
        }
    };
    let source_config = cli.config.clone().unwrap_or_else(|| {
        source_exe
            .parent()
            .map(|parent| parent.join("agent_config.json"))
            .unwrap_or_else(|| PathBuf::from("agent_config.json"))
    });
    let report = match startup::install_from(&source_exe, &dir, &source_config) {
        Ok(report) => report,
        Err(err) => {
            eprintln!("Install failed: {err}");
            return ExitCode::from(1);
        }
    };

    println!("{APP_NAME} {APP_VERSION} installed for this Windows user:");
    println!("  Folder     : {}", report.install_dir.display());
    println!("  Executable : {}", report.exe.display());
    if report.copied_exe {
        println!("  Copied the agent executable.");
    } else {
        println!("  The agent was already running from the install folder.");
    }
    if report.copied_config {
        println!("  Copied your existing settings (PIN and Online pairing are kept).");
    }
    if startup::is_autostart_enabled() {
        println!("  Start with Windows: on (opens automatically when you sign in)");
    } else {
        println!("  Start with Windows: off");
    }
    if report.shortcuts.is_empty() {
        println!("  Shortcuts  : none created");
    } else {
        for path in &report.shortcuts {
            println!("  Shortcut   : {}", path.display());
        }
    }
    println!("  Uninstall  : Windows Settings > Apps > PC Remote Agent, or run --uninstall");
    for err in &report.errors {
        eprintln!("  Problem    : {err}");
    }
    if !report.errors.is_empty() {
        return ExitCode::from(1);
    }

    let config_path = report.install_dir.join("agent_config.json");
    match startup::launch_installed(&report.exe, &config_path) {
        Ok(startup::LaunchOutcome::Started) => {
            println!("Started PC Remote Agent {APP_VERSION}.");
        }
        Ok(startup::LaunchOutcome::PortBusy { host, port }) => {
            println!("PC Remote Agent is already running on {host}:{port}.");
            println!(
                "Close the old agent window, then open \"PC Remote\" from the Start Menu or Desktop (or sign out and back in)."
            );
        }
        Err(err) => {
            eprintln!("Installed, but could not start it: {err}");
            return ExitCode::from(1);
        }
    }
    ExitCode::SUCCESS
}

/// `--uninstall`: removes Start with Windows, shortcuts, the Apps entry and
/// the installed folder. When run from the installed exe itself, a delayed
/// helper deletes the locked exe and the folder after this process exits.
fn run_uninstall_command() -> ExitCode {
    let Some(current_exe) = updater::current_exe_path() else {
        eprintln!("Could not locate the running agent executable");
        return ExitCode::from(1);
    };
    // Installed by PC-Remote-Setup.exe: use its uninstaller so the Apps entry,
    // shortcuts, shortcuts folder, registry and files are all removed cleanly.
    if let Some(uninstaller) = startup::inno_uninstaller_near(&current_exe) {
        match std::process::Command::new(&uninstaller).spawn() {
            Ok(_) => return ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("Uninstall failed: could not start {}: {err}", uninstaller.display());
                return ExitCode::from(1);
            }
        }
    }
    let dir = match startup::install_dir() {
        Ok(dir) => dir,
        Err(err) => {
            eprintln!("Uninstall failed: {err}");
            return ExitCode::from(1);
        }
    };
    let report = match startup::uninstall_from(&current_exe, &dir) {
        Ok(report) => report,
        Err(err) => {
            eprintln!("Uninstall failed: {err}");
            return ExitCode::from(1);
        }
    };
    if report.removed_install {
        if report.scheduled_cleanup {
            println!("Removed PC Remote Agent from this Windows user.");
            println!(
                "The installed files in {} are deleted automatically in a moment — close the agent window if it is open.",
                dir.display()
            );
        } else {
            println!("Removed PC Remote Agent and its files from {}.", dir.display());
        }
    } else {
        println!("Removed Start with Windows, shortcuts and the Apps entry.");
    }
    for path in &report.removed_shortcuts {
        println!("  Removed shortcut: {}", path.display());
    }
    for err in &report.errors {
        eprintln!("  Problem: {err}");
    }
    if report.errors.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

/// `--autostart on|off|status`: changes or prints the Start with Windows entry.
fn run_autostart_command(mode: &str) -> ExitCode {
    match mode.trim().to_ascii_lowercase().as_str() {
        "on" | "enable" => {
            let Some(exe) = updater::current_exe_path() else {
                eprintln!("Could not locate the running agent executable");
                return ExitCode::from(1);
            };
            match startup::set_autostart_for(&exe) {
                Ok(()) => {
                    println!("Start with Windows: on ({} --gui)", exe.display());
                    ExitCode::SUCCESS
                }
                Err(err) => {
                    eprintln!("Could not enable Start with Windows: {err}");
                    ExitCode::from(1)
                }
            }
        }
        "off" | "disable" => match startup::clear_autostart() {
            Ok(()) => {
                println!("Start with Windows: off");
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("Could not disable Start with Windows: {err}");
                ExitCode::from(1)
            }
        },
        "status" => {
            match startup::autostart_command() {
                Some(command) => println!("Start with Windows: on ({command})"),
                None => println!("Start with Windows: off"),
            }
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("Use --autostart on, off, or status");
            ExitCode::from(2)
        }
    }
}

/// `--local-only on|off|status`: turns Local-only privacy mode on or off in
/// the saved config, or prints the current setting.
fn run_local_only_command(cli: &Cli, mode: &str) -> ExitCode {
    let store = ConfigStore::new(cli.config.clone());
    match mode.trim().to_ascii_lowercase().as_str() {
        "on" | "enable" | "block" => match set_local_only(&store, true) {
            Ok(()) => {
                println!("Local-only mode: on (internet blocked — Telegram relay and updates are off; LAN still works)");
                println!("Restart the agent or use the switch in its window to apply it to a running copy.");
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("Could not save settings: {err}");
                ExitCode::from(1)
            }
        },
        "off" | "disable" | "allow" => match set_local_only(&store, false) {
            Ok(()) => {
                println!("Local-only mode: off (internet allowed — Telegram relay and updates can connect)");
                println!("Restart the agent or use the switch in its window to apply it to a running copy.");
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("Could not save settings: {err}");
                ExitCode::from(1)
            }
        },
        "status" => match store.load() {
            Ok(config) if config.local_only => {
                println!("Local-only mode: on (internet blocked)");
                ExitCode::SUCCESS
            }
            Ok(_) => {
                println!("Local-only mode: off (internet allowed)");
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("Configuration error: {err}");
                ExitCode::from(2)
            }
        },
        _ => {
            eprintln!("Use --local-only on, off, or status");
            ExitCode::from(2)
        }
    }
}

fn set_local_only(store: &ConfigStore, on: bool) -> Result<(), String> {
    let mut config = store.load().map_err(|err| err.0)?;
    config.local_only = on;
    store.save(&config).map_err(|err| err.0)
}

fn run_gui_mode() -> ExitCode {
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(err) => {
            gui::show_error(&err.to_string());
            return ExitCode::from(2);
        }
    };
    let prepared = match prepare(&cli) {
        Ok(prepared) => prepared,
        Err((message, code)) => {
            gui::show_error(&message);
            return ExitCode::from(code);
        }
    };
    let config = prepared.config;
    let lang = gui::Lang::from_setting(config.lang.as_deref(), gui::Lang::system());
    let bind_host = config.host.clone();
    let bind_port = config.port;

    let std_listener = match std::net::TcpListener::bind((bind_host.as_str(), bind_port)) {
        Ok(listener) => listener,
        Err(err) => {
            gui::show_error(&gui::bind_error(lang, &bind_host, bind_port, err));
            return ExitCode::from(1);
        }
    };
    if let Err(err) = std_listener.set_nonblocking(true) {
        gui::show_error(&gui::listener_error(lang, err));
        return ExitCode::from(1);
    }

    let entries = build_entries(&config);
    let update_base = online::update_base_url(&config, prepared.relay.as_deref());
    let net = netmode::NetMode::new(config.local_only);
    let Some(exe_path) = updater::current_exe_path() else {
        gui::show_error("Could not locate the running agent executable");
        return ExitCode::from(1);
    };
    let updater = updater::Updater::new(
        update_base,
        exe_path.clone(),
        APP_VERSION.to_string(),
        net.clone(),
    );
    let state = Arc::new(AppState::new(
        prepared.store,
        config,
        prepared.dry_run,
    ));
    let app = router(state.clone());
    let online_status = Arc::new(online::OnlineStatus::new(online::new_pairing_code(), net));

    let runtime = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(err) => {
            gui::show_error(&format!("Could not start the async runtime: {err}"));
            return ExitCode::from(1);
        }
    };
    let listener = {
        let _guard = runtime.enter();
        match tokio::net::TcpListener::from_std(std_listener) {
            Ok(listener) => listener,
            Err(err) => {
                gui::show_error(&format!("Could not start the listener: {err}"));
                return ExitCode::from(1);
            }
        }
    };

    let (shutdown_tx, shutdown_rx) = tokio::sync::oneshot::channel::<()>();
    let online_thread = online_status.clone();
    let online_state = state.clone();
    let relay_override = prepared.relay.clone();
    let server = std::thread::Builder::new()
        .name("agent-http".to_string())
        .spawn(move || -> Result<(), String> {
            runtime.block_on(async move {
                online::spawn(online_state, online_thread, relay_override);
                let service = app.into_make_service_with_connect_info::<SocketAddr>();
                axum::serve(listener, service)
                    .with_graceful_shutdown(async move {
                        let _ = shutdown_rx.await;
                    })
                    .await
                    .map_err(|err| format!("Server error: {err}"))
            })
        });
    let server = match server {
        Ok(handle) => handle,
        Err(err) => {
            gui::show_error(&format!("Could not start the agent thread: {err}"));
            return ExitCode::from(1);
        }
    };

    let options = gui::GuiOptions {
        state,
        pin: prepared.shown_pin,
        dry_run: prepared.dry_run,
        entries,
        online: online_status,
        updater,
    };
    let gui_result = gui::run_gui(options, shutdown_tx);
    let server_result = server
        .join()
        .unwrap_or_else(|_| Err("The agent thread stopped unexpectedly".to_string()));

    let exit = match gui_result {
        Ok(gui::GuiExit::RestartForUpdate) => {
            // The old HTTP server has stopped, so the port is free for the
            // freshly installed build. The new process also removes the
            // leftover `*.old` executable during its startup cleanup.
            if let Err(err) = &server_result {
                gui::show_error(err);
                ExitCode::from(1)
            } else {
                match updater::spawn_restarted_agent(&exe_path) {
                    Ok(()) => ExitCode::SUCCESS,
                    Err(err) => {
                        gui::show_error(&err);
                        ExitCode::from(1)
                    }
                }
            }
        }
        Ok(gui::GuiExit::Closed) => match server_result {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                gui::show_error(&err);
                ExitCode::from(1)
            }
        },
        Err(err) => {
            gui::show_error(&err);
            ExitCode::from(1)
        }
    };
    exit
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::hash_secret;
    use clap::CommandFactory;

    #[test]
    fn cli_definition_is_valid() {
        Cli::command().debug_assert();
    }

    #[test]
    fn cli_parses_all_python_agent_options() {
        let cli = Cli::try_parse_from([
            "pc-remote-agent",
            "--host",
            "127.0.0.1",
            "--port",
            "18765",
            "--pin",
            "123456",
            "--config",
            "C:\\temp\\cfg.json",
            "--dry-run",
            "--fps",
            "5",
            "--max-width",
            "640",
            "--quality",
            "50",
        ])
        .unwrap();
        assert_eq!(cli.host.as_deref(), Some("127.0.0.1"));
        assert_eq!(cli.port, Some(18765));
        assert_eq!(cli.pin.as_deref(), Some("123456"));
        assert_eq!(cli.config, Some(PathBuf::from("C:\\temp\\cfg.json")));
        assert!(cli.dry_run);
        assert_eq!(cli.fps, Some(5.0));
        assert_eq!(cli.max_width, Some(640));
        assert_eq!(cli.quality, Some(50));
        assert!(!cli.gui);
    }

    #[test]
    fn defaults_are_absent_so_config_wins() {
        let cli = Cli::try_parse_from(["pc-remote-agent"]).unwrap();
        assert!(cli.host.is_none() && cli.port.is_none() && cli.pin.is_none());
        assert!(!cli.dry_run);
    }

    #[test]
    fn gui_flag_can_be_combined_with_normal_options() {
        let cli =
            Cli::try_parse_from(["pc-remote-agent", "--gui", "--port", "9000", "--pin", "246810"])
                .unwrap();
        assert!(cli.gui);
        assert!(!cli.cli);
        assert_eq!(cli.port, Some(9000));
        assert_eq!(cli.pin.as_deref(), Some("246810"));
    }

    #[test]
    fn cli_flag_forces_console_mode() {
        let cli = Cli::try_parse_from(["pc-remote-agent", "--cli"]).unwrap();
        assert!(cli.cli);
        assert!(!cli.gui);
    }

    #[test]
    fn hash_format_is_stable_for_docs() {
        assert_eq!(
            hash_secret("123456"),
            "2effd9670ea413d60113921d7ddeb97b377ebed1614644b4868b8f1998cd446f"
        );
    }

    #[test]
    fn cli_parses_install_uninstall_and_autostart_options() {
        let cli = Cli::try_parse_from(["pc-remote-agent", "--install"]).unwrap();
        assert!(cli.install && !cli.uninstall && cli.autostart.is_none());
        let cli = Cli::try_parse_from(["pc-remote-agent", "--uninstall"]).unwrap();
        assert!(cli.uninstall && !cli.install);
        let cli = Cli::try_parse_from(["pc-remote-agent", "--autostart", "on"]).unwrap();
        assert_eq!(cli.autostart.as_deref(), Some("on"));
        assert!(!cli.install && !cli.uninstall);
    }

    #[test]
    fn cli_parses_local_only_modes() {
        let cli = Cli::try_parse_from(["pc-remote-agent", "--local-only"]).unwrap();
        assert_eq!(cli.local_only.as_deref(), Some("on"));
        let cli = Cli::try_parse_from(["pc-remote-agent", "--local-only", "status"]).unwrap();
        assert_eq!(cli.local_only.as_deref(), Some("status"));
        let cli = Cli::try_parse_from(["pc-remote-agent", "--local-only", "off"]).unwrap();
        assert_eq!(cli.local_only.as_deref(), Some("off"));
        let cli = Cli::try_parse_from(["pc-remote-agent", "--local-only=on"]).unwrap();
        assert_eq!(cli.local_only.as_deref(), Some("on"));
        let cli = Cli::try_parse_from(["pc-remote-agent"]).unwrap();
        assert!(cli.local_only.is_none());
    }

    #[test]
    fn local_only_command_persists_the_setting() {
        let dir = std::env::temp_dir().join(format!(
            "pc-remote-local-only-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let store = ConfigStore::new(Some(dir.join("config.json")));
        assert!(!store.load().unwrap().local_only);
        set_local_only(&store, true).unwrap();
        assert!(store.load().unwrap().local_only);
        set_local_only(&store, false).unwrap();
        assert!(!store.load().unwrap().local_only);

        let cli = Cli::try_parse_from([
            "pc-remote-agent",
            "--config",
            dir.join("config.json").to_str().unwrap(),
            "--local-only",
            "on",
        ])
        .unwrap();
        let code = run_local_only_command(&cli, cli.local_only.as_deref().unwrap());
        assert_eq!(code, ExitCode::SUCCESS);
        assert!(store.load().unwrap().local_only);
        let status_code = run_local_only_command(&cli, "status");
        assert_eq!(status_code, ExitCode::SUCCESS);
        let bad_code = run_local_only_command(&cli, "maybe");
        assert_eq!(bad_code, ExitCode::from(2));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn entries_for_loopback_show_a_single_local_url() {
        let mut config = AgentConfig::default();
        config.host = "127.0.0.1".to_string();
        config.port = 8123;
        let entries = build_entries(&config);
        assert_eq!(entries.len(), 1);
        match &entries[0] {
            AddrEntry::Url { url, lan } => {
                assert_eq!(url, "http://127.0.0.1:8123");
                assert!(!lan);
            }
            _ => panic!("expected a URL entry"),
        }
    }

    #[test]
    fn entries_for_wildcard_include_local_url_last() {
        let mut config = AgentConfig::default();
        config.host = "0.0.0.0".to_string();
        config.port = 8765;
        let entries = build_entries(&config);
        assert!(entries.len() >= 2);
        match entries.last().unwrap() {
            AddrEntry::Url { url, lan } => {
                assert_eq!(url, "http://127.0.0.1:8765");
                assert!(!lan);
            }
            _ => panic!("expected the local URL last"),
        }
    }
}
