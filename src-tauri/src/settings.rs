//! The app's settings: one JSON file in the OS config folder, written atomically.

use crate::escpos::Cut;
use crate::raster::Mode;
use crate::transport::PrinterTarget;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const DEFAULT_PORT: u16 = 14380;

/// The origins allowed to print when nothing has been configured: Landau and its dev server.
pub const DEFAULT_ORIGINS: [&str; 3] = ["https://landau.ir", "https://www.landau.ir", "http://localhost:3105"];

/// The console's own origins — the Tauri webview on each OS and its dev server. Always allowed,
/// never written into the list, and the only origins that may read or change the settings.
pub const CONSOLE_ORIGINS: [&str; 5] = [
    "tauri://localhost",
    "http://tauri.localhost",
    "https://tauri.localhost",
    "http://127.0.0.1:14381",
    "http://localhost:14381",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(default)]
pub struct Settings {
    /// The local port the API listens on (127.0.0.1 only). A change applies after a restart.
    pub port: u16,
    /// Web origins allowed to print, such as `https://landau.ir`.
    pub allowed_origins: Vec<String>,
    /// The chosen printer; `None` until one is chosen in the console.
    pub printer: Option<PrinterTarget>,
    pub mode: Mode,
    /// The grey level below which a dot prints black.
    pub threshold: u8,
    pub cut: Cut,
    pub feed_lines: u8,
    pub autostart: bool,
    /// The console's language: `fa` or `en`.
    pub language: String,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            port: DEFAULT_PORT,
            allowed_origins: DEFAULT_ORIGINS.iter().map(|s| s.to_string()).collect(),
            printer: None,
            mode: Mode::Text,
            threshold: 160,
            cut: Cut::Partial,
            feed_lines: 4,
            autostart: true,
            language: "fa".into(),
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    #[error("{0}")]
    Invalid(String),
    #[error("the settings file could not be written: {0}")]
    Io(#[from] std::io::Error),
}

impl Settings {
    /// Refuses a value the app cannot run with, naming it.
    pub fn validate(&self) -> Result<(), SettingsError> {
        if self.port < 1024 {
            return Err(SettingsError::Invalid(format!("the port must be 1024 or above, not {}", self.port)));
        }
        if let Some(printer) = &self.printer {
            if !(8..=2048).contains(&printer.width_dots) {
                return Err(SettingsError::Invalid(format!(
                    "the paper width must be between 8 and 2048 dots, not {}",
                    printer.width_dots
                )));
            }
        }
        for origin in &self.allowed_origins {
            let well_formed = origin.split_once("://").is_some_and(|(scheme, rest)| {
                matches!(scheme, "http" | "https") && !rest.is_empty() && !rest.contains('/')
            });
            if !well_formed {
                return Err(SettingsError::Invalid(format!(
                    "\"{origin}\" is not a web origin — write it as https://example.com, with no path"
                )));
            }
        }
        if !matches!(self.language.as_str(), "fa" | "en") {
            return Err(SettingsError::Invalid(format!("the language must be fa or en, not {}", self.language)));
        }
        Ok(())
    }
}

/// Where the settings live, and how they are read and written.
#[derive(Debug, Clone)]
pub struct SettingsStore {
    path: PathBuf,
}

impl SettingsStore {
    pub fn new(path: PathBuf) -> Self {
        SettingsStore { path }
    }

    /// `<config dir>/thermal-printer/settings.json`.
    pub fn default_path() -> PathBuf {
        dirs::config_dir().unwrap_or_else(std::env::temp_dir).join("thermal-printer").join("settings.json")
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The saved settings; the defaults when there is no file yet. A file that cannot be read is
    /// reported and left untouched, so a hand edit gone wrong is never overwritten silently.
    pub fn load(&self) -> (Settings, Option<String>) {
        let text = match std::fs::read_to_string(&self.path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return (Settings::default(), None),
            Err(e) => return (Settings::default(), Some(format!("{} could not be read: {e}", self.path.display()))),
        };
        match serde_json::from_str::<Settings>(&text) {
            Ok(settings) => (settings, None),
            Err(e) => (
                Settings::default(),
                Some(format!("{} is not valid settings ({e}); the defaults are in use until you save", self.path.display())),
            ),
        }
    }

    /// Validates, then writes through a temporary file and a rename, so a crash never leaves half
    /// a file behind.
    pub fn save(&self, settings: &Settings) -> Result<(), SettingsError> {
        settings.validate()?;
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = self.path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(settings).expect("settings serialise"))?;
        std::fs::rename(&tmp, &self.path)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transport::TransportKind;

    #[test]
    fn defaults_when_there_is_no_file() {
        let dir = tempfile::tempdir().unwrap();
        let (settings, problem) = SettingsStore::new(dir.path().join("none.json")).load();
        assert_eq!(settings, Settings::default());
        assert_eq!(problem, None);
        assert_eq!(settings.port, 14380);
        assert!(settings.allowed_origins.contains(&"https://landau.ir".to_string()));
    }

    #[test]
    fn round_trips_through_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let store = SettingsStore::new(dir.path().join("a").join("settings.json"));
        let mut s = Settings::default();
        s.printer = Some(PrinterTarget { kind: TransportKind::WindowsSpooler, name: "XP-80C".into(), width_dots: 576 });
        s.threshold = 150;
        store.save(&s).unwrap();
        assert_eq!(store.load(), (s, None));
    }

    #[test]
    fn an_unreadable_file_is_reported_and_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(&path, "{ not json").unwrap();
        let (settings, problem) = SettingsStore::new(path.clone()).load();
        assert_eq!(settings, Settings::default());
        assert!(problem.unwrap().contains("settings.json"));
        assert_eq!(std::fs::read_to_string(path).unwrap(), "{ not json");
    }

    #[test]
    fn a_missing_field_takes_its_default() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(&path, r#"{ "threshold": 140 }"#).unwrap();
        let (settings, _) = SettingsStore::new(path).load();
        assert_eq!((settings.threshold, settings.port), (140, DEFAULT_PORT));
    }

    #[test]
    fn refuses_a_width_out_of_range_and_an_origin_that_is_not_one() {
        let mut s = Settings::default();
        s.printer = Some(PrinterTarget { kind: TransportKind::Sandbox, name: String::new(), width_dots: 4 });
        assert!(s.validate().unwrap_err().to_string().contains("width"));
        let mut s = Settings::default();
        s.allowed_origins = vec!["landau.ir/path".into()];
        assert!(s.validate().unwrap_err().to_string().contains("landau.ir/path"));
        let mut s = Settings::default();
        s.port = 0;
        assert!(s.validate().is_err());
    }
}
