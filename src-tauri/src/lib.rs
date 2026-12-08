//! Thermal Printer: a local REST bridge that prints a web page's receipt image on a thermal printer.
//!
//! Tests build settings with `Default::default()` then set fields, which reads clearly; the clippy
//! lint that prefers struct-update syntax is allowed in test code only.
#![cfg_attr(test, allow(clippy::field_reassign_with_default))]

pub mod auth;
pub mod connections;
pub mod console;
pub mod diagnostics;
pub mod escpos;
pub mod install;
pub mod jobs;
pub mod logging;
pub mod raster;
pub mod server;
pub mod settings;
pub mod state;
pub mod status;
pub mod transport;
pub mod update;

use server::Shared;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, WindowEvent};

/// Logs to stderr and to a daily file beside the settings, unless `RUST_LOG` says otherwise.
pub fn init_tracing(
    config_dir: &std::path::Path,
) -> Option<tracing_appender::non_blocking::WorkerGuard> {
    crate::logging::init(config_dir)
}

/// Serves the API; a failure to listen becomes the problem the console shows, never only a log line.
pub async fn serve_or_record(state: Shared) {
    match server::start(&state).await {
        Ok(api) => {
            *state.api.lock().expect("api lock") = Some(api);
        }
        Err(message) => {
            tracing::error!("{message}");
            *state.problem.write().expect("problem lock") = Some(message);
        }
    }
}

/// Serves the API in the background.
pub fn spawn_server(state: Shared) {
    tauri::async_runtime::spawn(serve_or_record(state));
}

/// Whether the OS actually starts this app at login, for the settings switch.
#[tauri::command]
fn autostart_enabled(app: AppHandle) -> bool {
    use tauri_plugin_autostart::ManagerExt;
    app.autolaunch().is_enabled().unwrap_or(false)
}

/// Opens an http(s) link in the person's own browser; the app never navigates itself.
#[tauri::command]
fn open_external(url: String) -> Result<(), String> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err("only http(s) links can be opened".to_string());
    }
    #[cfg(target_os = "linux")]
    let mut command = {
        let mut command = std::process::Command::new("xdg-open");
        command.arg(&url);
        command
    };
    #[cfg(target_os = "windows")]
    let mut command = {
        let mut command = std::process::Command::new("cmd");
        command.args(["/C", "start", "", &url]);
        command
    };
    #[cfg(target_os = "macos")]
    let mut command = {
        let mut command = std::process::Command::new("open");
        command.arg(&url);
        command
    };
    command
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("the browser could not be opened: {e}"))
}

/// Why the API is not answering, for the console — which cannot ask the API that failed to start.
#[tauri::command]
fn startup_problem(state: tauri::State<'_, Shared>) -> Option<String> {
    state.problem.read().expect("problem lock").clone()
}

#[cfg(test)]
mod tests {
    #[tokio::test]
    async fn a_port_already_taken_becomes_the_problem_the_console_shows() {
        let dir = tempfile::tempdir().unwrap();
        let taken = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = taken.local_addr().unwrap().port();
        let state = super::state::build(&dir.path().join("settings.json"));
        state.settings.write().unwrap().port = port;
        super::serve_or_record(state.clone()).await;
        let problem = state
            .problem
            .read()
            .unwrap()
            .clone()
            .expect("a problem is recorded");
        assert!(problem.contains(&format!("127.0.0.1:{port}")), "{problem}");
    }
}

/// The console reaches the API at this address.
#[tauri::command]
fn api_base(state: tauri::State<'_, Shared>) -> String {
    format!(
        "http://127.0.0.1:{}",
        state.settings.read().expect("settings lock").port
    )
}

fn show_console(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

/// The tray's test page goes to every printer, so a shop with two can see which is which.
fn print_test_page(state: Shared) {
    tauri::async_runtime::spawn(async move {
        let printers = state
            .settings
            .read()
            .expect("settings lock")
            .printers
            .clone();
        if printers.is_empty() {
            tracing::warn!("test page asked for with no printer chosen");
        }
        for printer in printers {
            match escpos::test_page(printer.target.width_dots) {
                Ok(page) => {
                    let record = state
                        .jobs
                        .submit_bitmap(
                            &printer.target,
                            page,
                            Default::default(),
                            None,
                            crate::jobs::JobSource::Tray,
                        )
                        .await;
                    tracing::info!(printer = %printer.id, state = ?record.state, "test page");
                }
                Err(e) => tracing::warn!(printer = %printer.id, "test page: {e}"),
            }
        }
    });
}

/// Runs the desktop app: the API, the tray, and the console window (hidden when started at login).
pub fn run() {
    let settings_path = settings::SettingsStore::default_path();
    let _log = init_tracing(
        settings_path
            .parent()
            .unwrap_or_else(|| std::path::Path::new(".")),
    );
    let state = state::build(&settings_path);
    let started_hidden = std::env::args().any(|a| a == "--hidden");

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_console(app)
        }))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--hidden"]),
        ))
        .manage(state.clone())
        .invoke_handler(tauri::generate_handler![
            api_base,
            startup_problem,
            autostart_enabled,
            open_external,
            console::settings::console_settings_get,
            console::settings::console_settings_put,
            console::settings::console_migration,
            console::settings::console_migration_ack,
            console::settings::console_backup,
            console::settings::console_restore,
            console::settings::console_reset,
            console::settings::api_restart,
            console::settings::app_info,
            console::auth::auth_status,
            console::auth::auth_unlock,
            console::auth::auth_lock,
            console::auth::auth_set_password,
            console::auth::auth_remove_password,
            console::auth::auth_set_idle,
            console::diagnostics::diagnostics_export,
            console::install::install_status,
            console::install::install_apply,
            console::install::install_remove,
            update::update_check,
            update::update_install,
            update::update_release_url,
            update::update_dismiss,
        ])
        .setup(move |app| {
            spawn_server(state.clone());
            crate::status::spawn_poller(state.clone());

            // An older version wrote a menu entry with no startup class; repair it in place so the
            // app list and the dock pick up the icon without asking for a remove and re-add. Only
            // the AppImage build owns that entry; a deb or rpm must leave it alone.
            if std::env::var("APPIMAGE").is_ok_and(|path| !path.trim().is_empty()) {
                if let Some(home) = dirs::home_dir() {
                    crate::install::refresh(&home);
                }
            }

            let open = MenuItem::with_id(app, "open", "Open", true, None::<&str>)?;
            let test = MenuItem::with_id(app, "test", "Print test page", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let check =
                MenuItem::with_id(app, "check-update", "Check for updates", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open, &test, &check, &quit])?;
            let tray_state = state.clone();
            TrayIconBuilder::with_id("main")
                .icon(
                    app.default_window_icon()
                        .cloned()
                        .expect("the bundle carries an icon"),
                )
                .tooltip("Thermal Printer")
                .menu(&menu)
                .on_menu_event(move |app, event| match event.id().as_ref() {
                    "open" => show_console(app),
                    "test" => print_test_page(tray_state.clone()),
                    "check-update" => {
                        let app = app.clone();
                        let state = tray_state.clone();
                        tauri::async_runtime::spawn(async move {
                            crate::update::notify_if_available(app, state).await;
                        });
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .build(app)?;

            // Started at login: stay in the tray. Started by a person: show the console.
            if !started_hidden {
                show_console(app.handle());
            }

            // The first run turns login start on, as the default setting says; afterwards the
            // console's switch owns it.
            // Every start applies the preference: this is what re-points autostart at the installed
            // copy after the menu entry is used, and what stops it when the switch is off.
            {
                use tauri_plugin_autostart::ManagerExt;
                let autostart = state.settings.read().expect("settings lock").autostart;
                let manager = app.autolaunch();
                let applied = if autostart {
                    manager.enable()
                } else {
                    manager.disable()
                };
                if let Err(e) = applied {
                    tracing::warn!("could not apply start at login: {e}");
                }
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            // Closing the console keeps the bridge running in the tray: Landau's pages still print.
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .run(tauri::generate_context!())
        .expect("the Thermal Printer app failed to start");
}
