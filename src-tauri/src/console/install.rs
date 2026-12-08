//! Menu-install commands; only an AppImage can copy itself, and only while unlocked.

use crate::install::{self, MenuInstall};
use crate::server::Shared;
use std::path::Path;
use tauri::State;

fn home() -> Result<std::path::PathBuf, String> {
    dirs::home_dir().ok_or_else(|| "this machine has no home directory".to_string())
}

fn package() -> crate::update::PackageKind {
    crate::update::detect_package(
        std::env::var("APPIMAGE").ok().as_deref(),
        std::env::consts::OS,
        cfg!(debug_assertions),
    )
}

#[tauri::command]
pub fn install_status() -> Result<MenuInstall, String> {
    Ok(install::status(&home()?))
}

#[tauri::command]
pub fn install_apply(
    app: tauri::AppHandle,
    state: State<'_, Shared>,
) -> Result<MenuInstall, String> {
    crate::auth::require_unlocked(state.inner())?;
    install::guard(package())?;
    let image = std::env::var("APPIMAGE")
        .map_err(|_| "this copy is not running from an AppImage".to_string())?;
    let version = app.package_info().version.clone();
    install::apply(&home()?, Path::new(&image), &version)
}

#[tauri::command]
pub fn install_remove(state: State<'_, Shared>) -> Result<MenuInstall, String> {
    crate::auth::require_unlocked(state.inner())?;
    install::remove(&home()?)
}
