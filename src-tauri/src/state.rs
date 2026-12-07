//! Builds the shared state both front ends run: the desktop app and the headless `printd`.

use crate::jobs::{default_opener, JobQueue};
use crate::server::{AppState, Shared};
use crate::settings::SettingsStore;
use std::path::Path;
use std::sync::{Arc, Mutex, RwLock};

/// The state for settings kept at `settings_path`; the sandbox folder sits beside that file.
pub fn build(settings_path: &Path) -> Shared {
    let store = SettingsStore::new(settings_path.to_path_buf());
    let loaded = store.load();
    if let Some(problem) = &loaded.problem {
        tracing::warn!("{problem}");
    }
    let sandbox = settings_path
        .parent()
        .unwrap_or(Path::new("."))
        .join("sandbox");
    Arc::new(AppState {
        settings: RwLock::new(loaded.settings),
        store,
        jobs: Arc::new(JobQueue::with_store(
            default_opener(sandbox),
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
    })
}

#[cfg(test)]
mod tests {
    use super::*;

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
            )
            .await;
        assert!(record
            .sandbox_path
            .unwrap()
            .starts_with(&dir.path().join("sandbox").display().to_string()));
    }
}
