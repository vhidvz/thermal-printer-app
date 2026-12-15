//! Settings, migration, backup, restore and reset for the console — through Tauri, not the API.

use crate::escpos::Cut;
use crate::raster::Mode;
use crate::server::Shared;
use crate::settings::{
    keep_stored_profiles, Appearance, MigrationNote, NamedPrinter, ResetScope, Settings,
    SettingsView,
};
use base64::Engine;
use serde::{Deserialize, Serialize};
use tauri::State;

/// What the settings screen sends: everything a person edits, and nothing it does not (no hash,
/// no install state, no update timestamps).
#[derive(Debug, Clone, Deserialize, Serialize, utoipa::ToSchema)]
pub struct SettingsInput {
    pub port: u16,
    pub allowed_origins: Vec<String>,
    pub printers: Vec<NamedPrinter>,
    pub default_printer: Option<String>,
    pub mode: Mode,
    pub threshold: u8,
    pub cut: Cut,
    pub feed_lines: u8,
    pub autostart: bool,
    pub language: String,
    pub appearance: Appearance,
    pub update_auto: bool,
}

impl SettingsInput {
    pub fn from_settings(settings: &Settings) -> Self {
        SettingsInput {
            port: settings.port,
            allowed_origins: settings.allowed_origins.clone(),
            printers: settings.printers.clone(),
            default_printer: settings.default_printer.clone(),
            mode: settings.mode,
            threshold: settings.threshold,
            cut: settings.cut,
            feed_lines: settings.feed_lines,
            autostart: settings.autostart,
            language: settings.language.clone(),
            appearance: settings.appearance,
            update_auto: settings.update.auto,
        }
    }

    fn apply(&self, settings: &mut Settings) {
        let stored_global = settings.global_profile();
        let mut printers = self.printers.clone();
        keep_stored_profiles(&mut printers, &settings.printers);
        settings.port = self.port;
        settings.allowed_origins = self.allowed_origins.clone();
        settings.default_printer = self.default_printer.clone();
        settings.mode = self.mode;
        settings.threshold = self.threshold;
        settings.cut = self.cut;
        settings.feed_lines = self.feed_lines;
        // A client that edits only the global fields (the 1.0 console) means every printer printing
        // with them, as 1.0 did: a printer whose profile still equals the old globals follows the
        // change; one with settings of its own keeps them.
        let global = settings.global_profile();
        if global != stored_global {
            for printer in &mut printers {
                if printer.print == Some(stored_global) {
                    printer.print = Some(global);
                }
            }
        }
        // A printer the client added without print settings prints with the shared ones, as in 1.0.
        for printer in &mut printers {
            printer.print.get_or_insert(global);
        }
        settings.printers = printers;
        settings.autostart = self.autostart;
        settings.language = self.language.clone();
        settings.appearance = self.appearance;
        settings.update.auto = self.update_auto;
    }
}

/// The settings the console shows.
pub fn read_settings(state: &Shared) -> SettingsView {
    state.settings.read().expect("settings lock").view()
}

/// Applies `change` to a copy of the settings, mirrors the default printer's print settings into
/// the global fields, validates and writes it, and only then makes it current: on any error nothing
/// changes, in memory or on disk. The write lock is held throughout, so two changes made at once
/// never overwrite each other.
pub fn modify_settings<R>(
    state: &Shared,
    change: impl FnOnce(&mut Settings) -> Result<R, String>,
) -> Result<(SettingsView, R), String> {
    crate::auth::require_unlocked(state)?;
    let mut current = state.settings.write().expect("settings lock");
    let mut next = current.clone();
    let result = change(&mut next)?;
    next.fill_missing_profiles();
    next.mirror_default_profile();
    next.validate().map_err(|e| e.to_string())?;
    state.store.save(&next).map_err(|e| e.to_string())?;
    let view = next.view();
    *current = next;
    Ok((view, result))
}

/// Replaces the editable settings, refusing anything the app cannot run with; the file is written
/// before the answer, so a failed save changes nothing.
pub fn save_settings(state: &Shared, input: SettingsInput) -> Result<SettingsView, String> {
    modify_settings(state, |next| {
        input.apply(next);
        Ok(())
    })
    .map(|(view, ())| view)
}

/// Saves, then moves the listener if the port changed — the console's base must never point at a
/// port nothing answers on, and the host guard compares against the new port.
pub async fn save_settings_and_apply(
    state: &Shared,
    input: SettingsInput,
) -> Result<SettingsView, String> {
    let before = state.settings.read().expect("settings lock").port;
    let view = save_settings(state, input)?;
    rebind_if_needed(state, before).await?;
    Ok(view)
}

async fn rebind_if_needed(state: &Shared, before: u16) -> Result<(), String> {
    let after = state.settings.read().expect("settings lock").port;
    if after != before {
        crate::server::restart(state).await?;
    }
    Ok(())
}

pub fn migration(state: &Shared) -> Option<MigrationNote> {
    state.migration.read().expect("migration lock").clone()
}

pub fn acknowledge_migration(state: &Shared) -> Result<(), String> {
    crate::auth::require_unlocked(state)?;
    let settings = state.settings.read().expect("settings lock").clone();
    state
        .store
        .ack_migration(&settings)
        .map_err(|e| e.to_string())?;
    *state.migration.write().expect("migration lock") = None;
    Ok(())
}

pub fn backup(state: &Shared) -> Result<String, String> {
    let settings = state.settings.read().expect("settings lock").clone();
    let bytes = state
        .store
        .backup(&settings, env!("CARGO_PKG_VERSION"))
        .map_err(|e| e.to_string())?;
    Ok(base64::engine::general_purpose::STANDARD.encode(bytes))
}

pub fn restore(state: &Shared, data: &str) -> Result<SettingsView, String> {
    crate::auth::require_unlocked(state)?;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data)
        .map_err(|e| format!("the backup is not valid base64: {e}"))?;
    let current = state.settings.read().expect("settings lock").clone();
    let next = state
        .store
        .restore(&bytes, &current)
        .map_err(|e| e.to_string())?;
    let view = next.view();
    *state.settings.write().expect("settings lock") = next;
    Ok(view)
}

pub async fn restore_and_apply(state: &Shared, data: &str) -> Result<SettingsView, String> {
    let before = state.settings.read().expect("settings lock").port;
    let view = restore(state, data)?;
    rebind_if_needed(state, before).await?;
    Ok(view)
}

pub fn reset(state: &Shared, scope: ResetScope) -> Result<SettingsView, String> {
    crate::auth::require_unlocked(state)?;
    let next = state.settings.read().expect("settings lock").reset(scope);
    state.store.save(&next).map_err(|e| e.to_string())?;
    let view = next.view();
    *state.settings.write().expect("settings lock") = next;
    Ok(view)
}

pub async fn reset_and_apply(state: &Shared, scope: ResetScope) -> Result<SettingsView, String> {
    let before = state.settings.read().expect("settings lock").port;
    let view = reset(state, scope)?;
    rebind_if_needed(state, before).await?;
    Ok(view)
}

#[derive(Debug, Clone, Serialize)]
pub struct AppInfo {
    pub version: String,
    pub config_dir: String,
    pub package: String,
}

#[tauri::command]
pub fn console_settings_get(state: State<'_, Shared>) -> SettingsView {
    read_settings(state.inner())
}

#[tauri::command]
pub async fn console_settings_put(
    state: State<'_, Shared>,
    body: SettingsInput,
) -> Result<SettingsView, String> {
    let state = state.inner().clone();
    save_settings_and_apply(&state, body).await
}

#[tauri::command]
pub fn console_migration(state: State<'_, Shared>) -> Option<MigrationNote> {
    migration(state.inner())
}

#[tauri::command]
pub fn console_migration_ack(state: State<'_, Shared>) -> Result<(), String> {
    acknowledge_migration(state.inner())
}

#[tauri::command]
pub fn console_backup(state: State<'_, Shared>) -> Result<String, String> {
    backup(state.inner())
}

#[tauri::command]
pub async fn console_restore(
    state: State<'_, Shared>,
    data: String,
) -> Result<SettingsView, String> {
    let state = state.inner().clone();
    restore_and_apply(&state, &data).await
}

#[tauri::command]
pub async fn console_reset(
    state: State<'_, Shared>,
    scope: ResetScope,
) -> Result<SettingsView, String> {
    let state = state.inner().clone();
    reset_and_apply(&state, scope).await
}

#[tauri::command]
pub async fn api_restart(state: State<'_, Shared>) -> Result<String, String> {
    crate::auth::require_unlocked(state.inner())?;
    let state = state.inner().clone();
    crate::server::restart(&state).await
}

#[tauri::command]
pub fn app_info(state: State<'_, Shared>) -> AppInfo {
    AppInfo {
        version: env!("CARGO_PKG_VERSION").to_string(),
        config_dir: state
            .store
            .path()
            .parent()
            .map(|path| path.display().to_string())
            .unwrap_or_default(),
        package: crate::update::detect_package(
            std::env::var("APPIMAGE").ok().as_deref(),
            std::env::consts::OS,
            cfg!(debug_assertions),
        )
        .as_str()
        .to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::server;
    use std::time::Duration;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    fn state() -> (tempfile::TempDir, Shared) {
        let dir = tempfile::tempdir().unwrap();
        let state = crate::state::build(&dir.path().join("settings.json"));
        (dir, state)
    }

    fn free_port() -> u16 {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.local_addr().unwrap().port()
    }

    async fn get(port: u16, path: &str, host: &str, origin: Option<&str>) -> String {
        let mut stream = tokio::time::timeout(
            Duration::from_secs(2),
            tokio::net::TcpStream::connect(("127.0.0.1", port)),
        )
        .await
        .expect("connect timed out")
        .expect("connect");
        let origin = origin
            .map(|o| format!("Origin: {o}\r\n"))
            .unwrap_or_default();
        let request =
            format!("GET {path} HTTP/1.1\r\nHost: {host}\r\n{origin}Connection: close\r\n\r\n");
        stream.write_all(request.as_bytes()).await.unwrap();
        let mut buffer = Vec::new();
        stream.read_to_end(&mut buffer).await.unwrap();
        String::from_utf8_lossy(&buffer).into_owned()
    }

    #[test]
    fn settings_can_be_written_while_the_api_is_down() {
        let (_dir, state) = state();
        assert!(state.api.lock().unwrap().is_none());
        let port = free_port();
        let mut input = SettingsInput::from_settings(&state.settings.read().unwrap());
        input.port = port;
        input.language = "en".into();
        let view = save_settings(&state, input).unwrap();
        assert_eq!(view.port, port);
        assert_eq!(state.store.load().settings.port, port);
        assert_eq!(state.settings.read().unwrap().language, "en");
    }

    #[test]
    fn an_invalid_port_is_refused_and_nothing_is_saved() {
        let (_dir, state) = state();
        let mut input = SettingsInput::from_settings(&state.settings.read().unwrap());
        input.port = 80;
        assert!(save_settings(&state, input).unwrap_err().contains("port"));
        assert_eq!(
            state.store.load().settings.port,
            crate::settings::DEFAULT_PORT
        );
    }

    #[tokio::test]
    async fn api_restart_moves_the_listener() {
        let (_dir, state) = state();
        let first = free_port();
        state.settings.write().unwrap().port = first;
        server::restart(&state).await.unwrap();
        let body = get(first, "/api/v1/health", &format!("127.0.0.1:{first}"), None).await;
        assert!(body.contains("200 OK"), "{body}");

        let second = free_port();
        state.settings.write().unwrap().port = second;
        server::restart(&state).await.unwrap();
        let body = get(
            second,
            "/api/v1/health",
            &format!("127.0.0.1:{second}"),
            None,
        )
        .await;
        assert!(body.contains("200 OK"), "{body}");
        assert!(tokio::net::TcpStream::connect(("127.0.0.1", first))
            .await
            .is_err());
    }

    #[tokio::test]
    async fn a_saved_port_change_moves_the_listener() {
        let (_dir, state) = state();
        let first = free_port();
        state.settings.write().unwrap().port = first;
        server::restart(&state).await.unwrap();
        let body = get(first, "/api/v1/health", &format!("127.0.0.1:{first}"), None).await;
        assert!(body.contains("200 OK"), "{body}");

        let second = free_port();
        let mut input = SettingsInput::from_settings(&state.settings.read().unwrap());
        input.port = second;
        save_settings_and_apply(&state, input).await.unwrap();
        let body = get(
            second,
            "/api/v1/health",
            &format!("127.0.0.1:{second}"),
            None,
        )
        .await;
        assert!(body.contains("200 OK"), "{body}");
        assert!(tokio::net::TcpStream::connect(("127.0.0.1", first))
            .await
            .is_err());
    }

    #[tokio::test]
    async fn the_origin_and_host_guards_survive_a_restart() {
        let (_dir, state) = state();
        let port = free_port();
        state.settings.write().unwrap().port = port;
        server::restart(&state).await.unwrap();
        let host = format!("127.0.0.1:{port}");
        let body = get(port, "/api/v1/health", &host, Some("https://evil.example")).await;
        assert!(body.contains("403"), "{body}");
        let body = get(port, "/api/v1/health", "evil.example", None).await;
        assert!(body.contains("403"), "{body}");
        let body = get(port, "/api/v1/health", &host, Some("https://landau.ir")).await;
        assert!(body.contains("200 OK"), "{body}");
    }
}
