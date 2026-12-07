//! The support bundle command; it must not run while the console is locked.

use crate::server::Shared;
use tauri::State;

#[tauri::command]
pub fn diagnostics_export(state: State<'_, Shared>) -> Result<String, String> {
    crate::auth::require_unlocked(state.inner())?;
    let dir = dirs::download_dir().unwrap_or_else(std::env::temp_dir);
    crate::diagnostics::export_to(
        state.inner(),
        env!("CARGO_PKG_VERSION"),
        crate::diagnostics::package_label(),
        &dir,
    )
    .map(|path| path.display().to_string())
    .map_err(|e| format!("the diagnostics file could not be written: {e}"))
}
