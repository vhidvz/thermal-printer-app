//! The console password commands. They run in-process; printing never waits on them.

use crate::auth::{self, AuthStatus};
use crate::server::Shared;
use tauri::State;

#[tauri::command]
pub fn auth_status(state: State<'_, Shared>) -> AuthStatus {
    auth::status(state.inner())
}

#[tauri::command]
pub fn auth_unlock(state: State<'_, Shared>, password: String) -> Result<AuthStatus, String> {
    auth::unlock(state.inner(), &password)
}

#[tauri::command]
pub fn auth_lock(state: State<'_, Shared>) -> AuthStatus {
    auth::lock(state.inner())
}

#[tauri::command]
pub fn auth_set_password(
    state: State<'_, Shared>,
    current: Option<String>,
    next: String,
) -> Result<AuthStatus, String> {
    auth::set_password(state.inner(), current.as_deref(), &next)
}

#[tauri::command]
pub fn auth_remove_password(
    state: State<'_, Shared>,
    current: String,
) -> Result<AuthStatus, String> {
    auth::remove_password(state.inner(), &current)
}

#[tauri::command]
pub fn auth_set_idle(state: State<'_, Shared>, minutes: u32) -> Result<AuthStatus, String> {
    auth::set_idle(state.inner(), minutes)
}
