//! Signed updates through Tauri's updater, with the queue and the package manager respected.

use crate::server::Shared;
use chrono::Utc;
use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_updater::UpdaterExt;

pub const RELEASES_URL: &str = "https://github.com/vhidvz/thermal-printer-app/releases";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum PackageKind {
    AppImage,
    LinuxPackage,
    Windows,
    Dev,
}

impl PackageKind {
    pub fn as_str(self) -> &'static str {
        match self {
            PackageKind::AppImage => "appimage",
            PackageKind::LinuxPackage => "linux-package",
            PackageKind::Windows => "windows",
            PackageKind::Dev => "dev",
        }
    }
}

/// How this copy was installed, from the environment Tauri runs it in.
pub fn detect_package(appimage: Option<&str>, os: &str, debug: bool) -> PackageKind {
    if appimage.is_some_and(|path| !path.trim().is_empty()) {
        return PackageKind::AppImage;
    }
    if debug {
        return PackageKind::Dev;
    }
    if os == "windows" {
        PackageKind::Windows
    } else {
        PackageKind::LinuxPackage
    }
}

/// A package-manager build cannot update itself; the console points at the release instead.
pub fn install_guard(kind: PackageKind) -> Result<(), String> {
    if kind == PackageKind::LinuxPackage {
        return Err(
            "this build is managed by the package manager; install the new version with it"
                .to_string(),
        );
    }
    Ok(())
}

pub fn previous_path(image: &Path) -> PathBuf {
    PathBuf::from(format!("{}.previous", image.display()))
}

/// Keeps the running AppImage beside itself before the updater replaces it.
pub fn keep_previous(image: &Path) -> std::io::Result<PathBuf> {
    let kept = previous_path(image);
    std::fs::copy(image, &kept)?;
    Ok(kept)
}

#[derive(Debug, Clone, Serialize)]
pub struct UpdateInfo {
    pub version: String,
    pub current: String,
    pub notes: Option<String>,
    pub date: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Progress {
    pub step: String,
    pub state: String,
    pub message: String,
}

fn emit(app: &AppHandle, step: &str, state: &str, message: impl Into<String>) {
    let _ = app.emit(
        "update://progress",
        Progress {
            step: step.to_string(),
            state: state.to_string(),
            message: message.into(),
        },
    );
}

/// One check gets this long before the link counts as down. A reset connection fails at once; a
/// link that only hangs is what this bound exists for.
pub const CHECK_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);

/// The install keeps no total limit — the release is 90 MB and can legitimately take minutes on a
/// slow link — but a connection that never opens, or one that stops moving, still has to give up.
pub const CONNECT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);
pub const READ_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(60);

/// A short link failure is the ordinary case on a network that resets connections, so one attempt
/// per six hours would mean finding out the next morning. These pauses stay well inside the
/// console's own patience.
pub const CHECK_PAUSES: [std::time::Duration; 2] = [
    std::time::Duration::from_secs(2),
    std::time::Duration::from_secs(8),
];

/// Runs `attempt` until it succeeds or the pauses run out, and returns the last failure.
pub async fn with_retries<T, E, F, Fut>(
    pauses: &[std::time::Duration],
    mut attempt: F,
) -> Result<T, E>
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = Result<T, E>>,
{
    let mut last = match attempt().await {
        Ok(value) => return Ok(value),
        Err(e) => e,
    };
    for pause in pauses {
        tokio::time::sleep(*pause).await;
        match attempt().await {
            Ok(value) => return Ok(value),
            Err(e) => last = e,
        }
    }
    Err(last)
}

/// One check, bounded in time; the caller decides how many times to try.
async fn check_once(app: &AppHandle) -> Result<Option<tauri_plugin_updater::Update>, String> {
    app.updater_builder()
        .timeout(CHECK_TIMEOUT)
        .build()
        .map_err(|e| format!("the updater is not configured: {e}"))?
        .check()
        .await
        .map_err(|e| format!("the update could not be checked: {e}"))
}

/// Asks GitHub for the newest release; also records when it was asked. `manual` offers a version
/// the operator dismissed earlier.
pub async fn check_for(
    app: &AppHandle,
    state: &Shared,
    manual: bool,
) -> Result<Option<UpdateInfo>, String> {
    if !manual && !state.settings.read().expect("settings lock").update.auto {
        return Ok(None);
    }
    // A person watching a button gets one retry, not the automatic check's patience: the console
    // is honest about failing rather than holding the button for another two timeouts.
    let pauses = if manual {
        &CHECK_PAUSES[..1]
    } else {
        &CHECK_PAUSES
    };
    let update = with_retries(pauses, || check_once(app)).await?;

    let dismissed = {
        let mut settings = state.settings.read().expect("settings lock").clone();
        settings.update.last_checked = Some(Utc::now());
        let dismissed = settings.update.dismissed_version.clone();
        state.store.save(&settings).map_err(|e| e.to_string())?;
        *state.settings.write().expect("settings lock") = settings;
        dismissed
    };

    let Some(update) = update else {
        return Ok(None);
    };
    let info = UpdateInfo {
        version: update.version.clone(),
        current: update.current_version.clone(),
        notes: update.body.clone(),
        date: update.date.map(|date| date.to_string()),
    };
    if !manual && dismissed.as_deref() == Some(info.version.as_str()) {
        return Ok(None);
    }
    Ok(Some(info))
}

/// Downloads and installs the offered update, after the queue is quiet, then restarts.
pub async fn install(app: &AppHandle, state: &Shared) -> Result<(), String> {
    let kind = detect_package(
        std::env::var("APPIMAGE").ok().as_deref(),
        std::env::consts::OS,
        cfg!(debug_assertions),
    );
    install_guard(kind)?;
    // The same client downloads the release, so it is bounded per connection rather than in total:
    // a 90 MB artifact over a slow link is normal, a connection that never opens is not.
    let updater = app
        .updater_builder()
        .configure_client(|client| {
            client
                .connect_timeout(CONNECT_TIMEOUT)
                .read_timeout(READ_TIMEOUT)
        })
        .build()
        .map_err(|e| e.to_string())?;
    let update = with_retries(&CHECK_PAUSES, || async {
        updater.check().await.map_err(|e| e.to_string())
    })
    .await?
    .ok_or("no update is available")?;
    emit(app, "queue", "running", "waiting for the printer to finish");
    if !state
        .jobs
        .wait_idle(std::time::Duration::from_secs(3))
        .await
    {
        return Err("a receipt is printing; try the update again in a moment".to_string());
    }
    if kind == PackageKind::AppImage {
        if let Ok(path) = std::env::var("APPIMAGE") {
            if let Err(e) = keep_previous(Path::new(&path)) {
                tracing::warn!("the previous AppImage could not be kept: {e}");
            }
        }
    }
    emit(app, "download", "running", "downloading the new version");
    update
        .download_and_install(
            |_chunk, _total| {
                // The dialog shows its own progress; the event keeps it honest about the step.
            },
            || {},
        )
        .await
        .map_err(|e| format!("the update could not be installed: {e}"))?;
    emit(app, "relaunch", "running", "the new version starts now");
    app.restart();
}

/// The tray's check: a person clicked it, so it always asks — the automatic-check switch and a
/// dismissed version do not silence an explicit request — and a failure stays out of their way.
pub async fn notify_if_available(app: AppHandle, state: Shared) {
    match check_for(&app, &state, true).await {
        Ok(Some(info)) => {
            let _ = app.emit("update://available", info);
        }
        Ok(None) => {}
        Err(e) => tracing::warn!("update check failed: {e}"),
    }
}

#[tauri::command]
pub async fn update_check(
    app: AppHandle,
    state: State<'_, Shared>,
    manual: bool,
) -> Result<Option<UpdateInfo>, String> {
    check_for(&app, state.inner(), manual).await
}

#[tauri::command]
pub async fn update_install(app: AppHandle, state: State<'_, Shared>) -> Result<(), String> {
    crate::auth::require_unlocked(state.inner())?;
    let state = state.inner().clone();
    install(&app, &state).await
}

#[tauri::command]
pub fn update_release_url() -> String {
    RELEASES_URL.to_string()
}

/// Stops offering a version the operator said no to.
#[tauri::command]
pub fn update_dismiss(state: State<'_, Shared>, version: String) -> Result<(), String> {
    let mut settings = state.settings.read().expect("settings lock").clone();
    settings.update.dismissed_version = Some(version);
    state.store.save(&settings).map_err(|e| e.to_string())?;
    *state.settings.write().expect("settings lock") = settings;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn package_detection_reads_the_appimage_environment() {
        assert_eq!(
            detect_package(Some("/tmp/Thermal.AppImage"), "linux", false),
            PackageKind::AppImage
        );
        assert_eq!(
            detect_package(None, "linux", false),
            PackageKind::LinuxPackage
        );
        assert_eq!(detect_package(None, "windows", false), PackageKind::Windows);
        assert_eq!(detect_package(None, "linux", true), PackageKind::Dev);
    }

    #[test]
    fn a_package_manager_build_is_never_updated_in_place() {
        assert!(install_guard(PackageKind::LinuxPackage).is_err());
        assert!(install_guard(PackageKind::AppImage).is_ok());
        assert!(install_guard(PackageKind::Windows).is_ok());
    }

    #[test]
    fn the_previous_appimage_path_is_the_running_file_plus_previous() {
        let path = previous_path(std::path::Path::new("/home/shop/thermal.AppImage"));
        assert_eq!(
            path.to_string_lossy(),
            "/home/shop/thermal.AppImage.previous"
        );
    }

    #[test]
    fn the_previous_appimage_is_copied_before_install() {
        let dir = tempfile::tempdir().unwrap();
        let image = dir.path().join("thermal.AppImage");
        std::fs::write(&image, b"the running version").unwrap();
        let kept = keep_previous(&image).unwrap();
        assert_eq!(std::fs::read(&kept).unwrap(), b"the running version");
    }

    #[tokio::test]
    async fn a_reset_connection_is_tried_again_instead_of_waiting_for_the_next_hour() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::sync::Arc;
        let calls = Arc::new(AtomicUsize::new(0));
        let counter = calls.clone();

        let result: Result<&str, &str> = with_retries(
            &[std::time::Duration::ZERO, std::time::Duration::ZERO],
            || {
                let counter = counter.clone();
                async move {
                    if counter.fetch_add(1, Ordering::SeqCst) < 2 {
                        Err("connection reset by peer")
                    } else {
                        Ok("checked")
                    }
                }
            },
        )
        .await;

        assert_eq!(result, Ok("checked"));
        assert_eq!(calls.load(Ordering::SeqCst), 3);
    }

    #[tokio::test]
    async fn a_failure_that_never_clears_reports_its_last_attempt() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::sync::Arc;
        let calls = Arc::new(AtomicUsize::new(0));
        let counter = calls.clone();

        let result: Result<(), usize> = with_retries(
            &[std::time::Duration::ZERO, std::time::Duration::ZERO],
            || {
                let counter = counter.clone();
                async move { Err(counter.fetch_add(1, Ordering::SeqCst) + 1) }
            },
        )
        .await;

        assert_eq!(
            result,
            Err(3),
            "every attempt ran and the last error is the answer"
        );
    }

    #[test]
    fn a_check_is_bounded_and_then_tried_a_few_times() {
        assert_eq!(CHECK_TIMEOUT.as_secs(), 30);
        assert_eq!(CHECK_PAUSES.len(), 2);
        assert!(CHECK_PAUSES.iter().all(|pause| pause.as_secs() > 0));
    }

    #[test]
    fn a_refused_update_never_touches_the_running_file() {
        let dir = tempfile::tempdir().unwrap();
        let image = dir.path().join("thermal.AppImage");
        std::fs::write(&image, b"the running version").unwrap();
        assert!(install_guard(PackageKind::LinuxPackage).is_err());
        assert_eq!(std::fs::read(&image).unwrap(), b"the running version");
        assert!(!previous_path(&image).exists());
    }
}
