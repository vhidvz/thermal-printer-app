//! `printd` — the headless bridge.
//!
//! Runs the same settings, transports and HTTP API as the desktop app, with no window — from a
//! terminal or a systemd user service:
//!
//! ```ini
//! # ~/.config/systemd/user/printd.service
//! [Unit]
//! Description=Thermal Printer REST bridge
//! [Service]
//! ExecStart=/usr/local/bin/printd
//! Restart=on-failure
//! [Install]
//! WantedBy=default.target
//! ```
//!
//! `--settings <path>` reads another settings file than the desktop app's.

use thermal_printer_app_lib::{init_tracing, server, settings::SettingsStore, state};

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().collect();
    let path = args
        .iter()
        .position(|a| a == "--settings")
        .and_then(|i| args.get(i + 1))
        .map(std::path::PathBuf::from)
        .unwrap_or_else(SettingsStore::default_path);
    let _log = init_tracing(path.parent().unwrap_or_else(|| std::path::Path::new(".")));
    let state = state::build(&path);
    tracing::info!("settings: {}", path.display());
    // Once the port is held, `serve` writes console.token beside the settings and logs its place,
    // never the token: console-only routes (settings, diagnostics, clearing the history, the
    // connection check) need its contents in an `x-console-token` header.
    if let Err(e) = server::serve(state).await {
        tracing::error!("the API could not start: {e}");
        std::process::exit(1);
    }
}
