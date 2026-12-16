//! Builds the shared state both front ends run: the desktop app and the headless `printd`.

use crate::console_token::ConsoleToken;
use crate::jobs::{default_opener, JobQueue, Opener};
use crate::server::{AppState, Shared};
use crate::settings::SettingsStore;
use std::path::Path;
use std::sync::{Arc, Mutex, RwLock};

/// The state for settings kept at `settings_path`; the sandbox folder sits beside that file.
pub fn build(settings_path: &Path) -> Shared {
    let sandbox = settings_path
        .parent()
        .unwrap_or(Path::new("."))
        .join("sandbox");
    build_with_opener(settings_path, default_opener(sandbox))
}

/// [`build`] with the queue opening printers through `opener`; a test records what is opened.
/// A new console token is drawn here and kept in memory; [`publish_console_token`] writes it out
/// once this launch holds the port.
pub fn build_with_opener(settings_path: &Path, opener: Opener) -> Shared {
    let store = SettingsStore::new(settings_path.to_path_buf());
    let loaded = store.load();
    if let Some(problem) = &loaded.problem {
        tracing::warn!("{problem}");
    }
    Arc::new(AppState {
        settings: RwLock::new(loaded.settings),
        store,
        jobs: Arc::new(JobQueue::with_store(
            opener,
            crate::jobs::IDEMPOTENCY_WINDOW,
            settings_path
                .parent()
                .unwrap_or(Path::new("."))
                .join("jobs.json"),
        )),
        problem: RwLock::new(loaded.problem),
        migration: RwLock::new(loaded.migration),
        api: Mutex::new(None),
        auth: Arc::new(crate::auth::AuthState::default()),
        statuses: crate::status::StatusCache::new(std::time::Duration::from_secs(5)),
        started: std::time::Instant::now(),
        version: env!("CARGO_PKG_VERSION"),
        console_token: ConsoleToken::generate(),
        console_token_file: Mutex::new(None),
    })
}

/// Writes this launch's token to `console.token` beside the settings. Called once the API holds its
/// port, never before: a second launch on the same folder (the app opened again, which the
/// single-instance plugin ends during start-up, or `printd` beside the app) cannot bind, so it
/// never replaces the token the running one answers to. A launch that cannot write the file still
/// runs; only a local program loses the console-only routes (the app's window uses commands).
pub fn publish_console_token(state: &AppState) {
    match state.console_token.write_beside(state.store.path()) {
        // The file's place, never the token.
        Ok(path) => {
            tracing::info!("console token: {}", path.display());
            *state.console_token_file.lock().expect("token file lock") = Some(path);
        }
        Err(e) => {
            tracing::warn!("the console token could not be written beside the settings: {e}")
        }
    }
}

/// Removes `console.token` when the app quits, if it still holds this launch's token: a file
/// another launch wrote since is that launch's. Best effort — a file a crash leaves holds a dead
/// token, and the next launch that serves writes a new one over it.
pub fn remove_console_token(state: &AppState) {
    let Some(path) = state
        .console_token_file
        .lock()
        .expect("token file lock")
        .take()
    else {
        return;
    };
    let ours = std::fs::read_to_string(&path).is_ok_and(|held| state.console_token.matches(&held));
    if ours {
        if let Err(e) = std::fs::remove_file(&path) {
            tracing::warn!("could not remove {}: {e}", path.display());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A port nobody listens on, for a test that serves.
    fn free_port() -> u16 {
        std::net::TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port()
    }

    #[tokio::test]
    async fn the_console_token_is_written_once_serving_and_removed_on_quit() {
        let dir = tempfile::tempdir().unwrap();
        let state = build(&dir.path().join("settings.json"));
        let file = dir.path().join("console.token");
        assert!(!file.exists(), "written before this launch held the port");
        state.settings.write().unwrap().port = free_port();
        let api = crate::server::start(&state).await.unwrap();
        assert!(state
            .console_token
            .matches(&std::fs::read_to_string(&file).unwrap()));
        remove_console_token(&state);
        assert!(!file.exists());
        api.stop().await;
    }

    #[tokio::test]
    async fn a_second_launch_that_cannot_serve_leaves_the_token_file_alone() {
        // The app opened again from the menu, or printd started beside the app: the second
        // process finds the port held and must not replace the token the first one answers to.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let port = free_port();
        let first = build(&path);
        first.settings.write().unwrap().port = port;
        let api = crate::server::start(&first).await.unwrap();
        let second = build(&path);
        second.settings.write().unwrap().port = port;
        assert!(crate::server::start(&second).await.is_err());
        let file = std::fs::read_to_string(dir.path().join("console.token")).unwrap();
        assert!(
            first.console_token.matches(&file),
            "the second launch replaced the token"
        );
        api.stop().await;
    }

    #[tokio::test]
    async fn quitting_leaves_a_token_file_a_later_launch_wrote() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let (first, second) = (build(&path), build(&path));
        publish_console_token(&first);
        publish_console_token(&second);
        remove_console_token(&first);
        let file = std::fs::read_to_string(dir.path().join("console.token")).unwrap();
        assert!(second.console_token.matches(&file));
    }

    #[tokio::test]
    async fn a_missing_settings_file_gives_the_defaults_and_no_problem() {
        let dir = tempfile::tempdir().unwrap();
        let state = build(&dir.path().join("settings.json"));
        assert_eq!(
            state.settings.read().unwrap().port,
            crate::settings::DEFAULT_PORT
        );
        assert!(state.problem.read().unwrap().is_none());
        assert_eq!(state.version, env!("CARGO_PKG_VERSION"));
    }

    #[tokio::test]
    async fn an_unreadable_settings_file_is_carried_as_the_problem() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(&path, "{").unwrap();
        assert!(build(&path)
            .problem
            .read()
            .unwrap()
            .as_deref()
            .unwrap()
            .contains("settings.json"));
    }

    #[tokio::test]
    async fn the_sandbox_folder_sits_beside_the_settings() {
        let dir = tempfile::tempdir().unwrap();
        let state = build(&dir.path().join("settings.json"));
        let target = crate::transport::PrinterTarget {
            kind: crate::transport::TransportKind::Sandbox,
            name: String::new(),
            width_dots: 64,
            baud: None,
            flow: crate::transport::FlowControl::XonXoff,
        };
        let record = state
            .jobs
            .submit_bitmap(
                &target,
                crate::raster::Bitmap::blank(64, 1),
                Default::default(),
                None,
                crate::jobs::JobSource::Test,
                None,
            )
            .await;
        assert!(record
            .sandbox_path
            .unwrap()
            .starts_with(&dir.path().join("sandbox").display().to_string()));
    }
}
