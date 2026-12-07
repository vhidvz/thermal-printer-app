//! A support bundle: what this machine is, how it is configured, how the printers answer, and the
//! last lines of the log — with the password hash and the receipt images left out.

use crate::jobs::JobRecord;
use crate::server::Shared;
use crate::settings::SettingsView;
use chrono::Utc;
use serde::Serialize;
use std::path::{Path, PathBuf};

/// What a bug report may name about the install; the update task refines it.
pub fn package_label() -> &'static str {
    if std::env::var_os("APPIMAGE").is_some() {
        "appimage"
    } else if cfg!(windows) {
        "windows"
    } else {
        "linux-package"
    }
}

#[derive(Debug, Serialize)]
pub struct PrinterReport {
    pub id: String,
    pub kind: crate::transport::TransportKind,
    pub name: String,
    pub status: crate::status::PrinterStatus,
    pub detail: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Diagnostics {
    pub version: String,
    pub os: String,
    pub arch: String,
    pub package: String,
    pub settings: SettingsView,
    pub printers: Vec<PrinterReport>,
    pub jobs: Vec<JobRecord>,
    pub log_tail: Vec<String>,
}

/// Everything a support reader needs, from state already in memory — no receipt image, no hash.
pub fn collect(state: &Shared, version: &str, package: &str) -> Diagnostics {
    let settings = state.settings.read().expect("settings lock").clone();
    let printers = settings
        .printers
        .iter()
        .map(|printer| {
            let reading = state
                .statuses
                .get(&printer.id)
                .or_else(|| state.statuses.get_stale(&printer.id));
            PrinterReport {
                id: printer.id.clone(),
                kind: printer.target.kind,
                name: printer.target.name.clone(),
                status: reading
                    .as_ref()
                    .map(|reading| reading.status)
                    .unwrap_or(crate::status::PrinterStatus::Unknown),
                detail: reading.and_then(|reading| reading.detail),
            }
        })
        .collect();
    let log_tail = state
        .store
        .path()
        .parent()
        .map(|dir| dir.join("logs").join("app.log"))
        .filter(|path| path.exists())
        .map(|path| log_tail(&path, 200, 32 * 1024))
        .unwrap_or_default();
    Diagnostics {
        version: version.to_string(),
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        package: package.to_string(),
        settings: settings.view(),
        printers,
        jobs: state.jobs.recent(50),
        log_tail,
    }
}

/// The last `max_lines` lines, never more than `max_bytes`.
pub fn log_tail(path: &Path, max_lines: usize, max_bytes: usize) -> Vec<String> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    let mut lines: Vec<String> = text
        .lines()
        .rev()
        .take(max_lines)
        .map(str::to_string)
        .collect();
    lines.reverse();
    let mut bytes = 0;
    let mut kept = Vec::new();
    for line in lines.into_iter().rev() {
        bytes += line.len() + 1;
        if bytes > max_bytes {
            break;
        }
        kept.push(line);
    }
    kept.reverse();
    kept
}

/// Writes the bundle into `dir` and answers its path.
pub fn export_to(
    state: &Shared,
    version: &str,
    package: &str,
    dir: &Path,
) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let stamp = Utc::now().format("%Y%m%dT%H%M%SZ");
    let path = dir.join(format!("thermal-printer-diagnostics-{stamp}.json"));
    let report = collect(state, version, package);
    std::fs::write(
        &path,
        serde_json::to_vec_pretty(&report).expect("diagnostics serialise"),
    )?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn state_with_a_password() -> (tempfile::TempDir, crate::server::Shared) {
        let dir = tempfile::tempdir().unwrap();
        let state = crate::state::build(&dir.path().join("settings.json"));
        state.settings.write().unwrap().auth = Some(crate::settings::Auth {
            hash: "$argon2id$sentinel".into(),
            idle_minutes: 15,
        });
        (dir, state)
    }

    #[test]
    fn diagnostics_never_include_the_password_hash() {
        let (_dir, state) = state_with_a_password();
        let report = collect(&state, "1.0.0", "dev");
        let json = serde_json::to_string(&report).unwrap();
        assert!(!json.contains("sentinel"), "{json}");
        assert!(!json.contains("\"hash\""), "{json}");
    }

    #[test]
    fn the_log_tail_is_bounded() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("app.log");
        let mut file = std::fs::File::create(&path).unwrap();
        for i in 0..500 {
            writeln!(file, "line {i}").unwrap();
        }
        let tail = log_tail(&path, 200, 32 * 1024);
        assert_eq!(tail.len(), 200);
        let bytes: usize = tail.iter().map(|line| line.len() + 1).sum();
        assert!(bytes <= 32 * 1024, "{bytes}");
    }

    #[test]
    fn the_export_writes_a_file_and_returns_its_path() {
        let (_dir, state) = state_with_a_password();
        let out = tempfile::tempdir().unwrap();
        let path = export_to(&state, "1.0.0", "dev", out.path()).unwrap();
        assert!(path.exists(), "{}", path.display());
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("\"version\""));
        assert!(!text.contains("sentinel"));
    }
}
