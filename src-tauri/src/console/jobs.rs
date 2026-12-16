//! The print history from the console's own window.

use crate::server::Shared;
use tauri::State;

/// Empties the job history and its idempotency index; only while the console is unlocked.
pub fn clear_history(state: &Shared) -> Result<(), String> {
    crate::auth::require_unlocked(state)?;
    state.jobs.clear();
    Ok(())
}

#[tauri::command]
pub fn jobs_clear(state: State<'_, Shared>) -> Result<(), String> {
    clear_history(&state)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transport::{FlowControl, PrinterTarget, TransportKind};

    #[tokio::test]
    async fn clearing_history_needs_an_unlocked_console() {
        let dir = tempfile::tempdir().unwrap();
        let state = crate::state::build(&dir.path().join("settings.json"));
        let target = PrinterTarget {
            kind: TransportKind::Sandbox,
            name: dir.path().join("out").display().to_string(),
            width_dots: 64,
            baud: None,
            flow: FlowControl::XonXoff,
        };
        state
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
        state.settings.write().unwrap().auth = Some(crate::settings::Auth {
            hash: crate::auth::hash_password("secret-123").unwrap(),
            idle_minutes: 15,
        });

        assert!(clear_history(&state).is_err());
        assert_eq!(
            state.jobs.recent(10).len(),
            1,
            "a locked console cleared the history"
        );

        state
            .auth
            .unlock(&state.settings.read().unwrap(), "secret-123")
            .unwrap();
        clear_history(&state).unwrap();
        assert!(state.jobs.recent(10).is_empty());
    }
}
