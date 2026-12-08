//! The app's settings: one JSON file in the OS config folder, written atomically.

use crate::escpos::Cut;
use crate::raster::Mode;
use crate::transport::{PrinterTarget, TransportKind};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const DEFAULT_PORT: u16 = 14380;
/// The settings format this build writes. A file without one is 0.1 (0).
pub const SCHEMA_VERSION: u32 = 1;
/// A serial printer's speed when nothing else is set.
pub const DEFAULT_BAUD: u32 = 9600;
/// How long an unlocked console stays unlocked when nothing else is set.
pub const DEFAULT_IDLE_MINUTES: u32 = 15;

/// Whether the console draws its full effects or the weak-GPU set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "kebab-case")]
pub enum ReducedEffects {
    #[default]
    Auto,
    On,
    Off,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, utoipa::ToSchema)]
pub struct Appearance {
    #[serde(default)]
    pub reduced_effects: ReducedEffects,
}

/// The console password, hashed; never serialized into a view.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Auth {
    pub hash: String,
    #[serde(default = "default_idle_minutes")]
    pub idle_minutes: u32,
}

fn default_idle_minutes() -> u32 {
    DEFAULT_IDLE_MINUTES
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(default)]
pub struct UpdatePrefs {
    pub auto: bool,
    pub channel: String,
    pub last_checked: Option<DateTime<Utc>>,
    pub dismissed_version: Option<String>,
}

impl Default for UpdatePrefs {
    fn default() -> Self {
        UpdatePrefs {
            auto: true,
            channel: "stable".into(),
            last_checked: None,
            dismissed_version: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, utoipa::ToSchema)]
pub struct InstallState {
    #[serde(default)]
    pub menu_entry: bool,
}

/// The settings as an API response: everything but the password hash.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct AuthView {
    pub password_set: bool,
    pub idle_minutes: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct UpdateView {
    pub auto: bool,
    pub channel: String,
    pub last_checked: Option<DateTime<Utc>>,
    pub dismissed_version: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct SettingsView {
    pub schema_version: u32,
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
    pub auth: AuthView,
    pub update: UpdateView,
    pub install: InstallState,
}

/// What a successful load found: the settings, a problem worth showing, and whether the file was
/// upgraded from an older format.
#[derive(Debug, Clone)]
pub struct Loaded {
    pub settings: Settings,
    pub problem: Option<String>,
    pub migration: Option<MigrationNote>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MigrationNote {
    pub from: u32,
    pub to: u32,
    pub path: String,
    pub backup: Option<String>,
}

/// A settings backup: the file a shop can keep and restore on another machine. Never the password.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Backup {
    pub schema_version: u32,
    pub app_version: String,
    pub created: DateTime<Utc>,
    pub settings: Settings,
}

#[derive(Debug, thiserror::Error)]
pub enum RestoreError {
    #[error("this backup was written by a newer version (schema {0})")]
    FutureSchema(u32),
    #[error("{0}")]
    Invalid(String),
}

/// What a reset keeps: the print settings only, or every setting including printers and sites.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ResetScope {
    PrintDefaults,
    All,
}

/// The origins allowed to print when nothing has been configured: Landau and its dev server.
pub const DEFAULT_ORIGINS: [&str; 3] = [
    "https://landau.ir",
    "https://www.landau.ir",
    "http://localhost:3105",
];

/// The console's own origins — the Tauri webview on each OS and its dev server. Always allowed,
/// never written into the list, and the only origins that may read or change the settings.
pub const CONSOLE_ORIGINS: [&str; 5] = [
    "tauri://localhost",
    "http://tauri.localhost",
    "https://tauri.localhost",
    "http://127.0.0.1:14381",
    "http://localhost:14381",
];

/// A printer the app prints on, under a name a caller can ask for — a shop may run two at once, as it may run two
/// card readers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct NamedPrinter {
    /// The name a caller asks for: `a-z`, `0-9` and `-`, 1–32 characters, unique among the printers.
    pub id: String,
    /// What the console shows for it, in any language.
    #[serde(default)]
    pub label: String,
    #[serde(flatten)]
    pub target: PrinterTarget,
}

/// Why a print found no printer to go to.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ResolveError {
    #[error("no printer is chosen yet — choose one in the Thermal Printer app")]
    NoPrinter,
    #[error("there is no printer named \"{0}\" — its name is set in the Thermal Printer app")]
    Unknown(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(default)]
pub struct Settings {
    /// The format this file was written in: 0 for a 0.1 file with no such field.
    #[serde(default)]
    pub schema_version: u32,
    /// The local port the API listens on (127.0.0.1 only). A change applies at once.
    pub port: u16,
    /// Web origins allowed to print, such as `https://landau.ir`.
    pub allowed_origins: Vec<String>,
    /// Every printer the app prints on; empty until one is chosen in the console.
    pub printers: Vec<NamedPrinter>,
    /// The `id` a print goes to when it names none; the first printer when unset.
    pub default_printer: Option<String>,
    /// The single printer of version 0.1, read once and moved into `printers` by [`Settings::migrated`].
    #[serde(skip_serializing)]
    #[schema(ignore)]
    pub printer: Option<PrinterTarget>,
    pub mode: Mode,
    /// The grey level below which a dot prints black.
    pub threshold: u8,
    pub cut: Cut,
    pub feed_lines: u8,
    pub autostart: bool,
    /// The console is English-only; the field is kept so an older `fa` settings file still loads.
    pub language: String,
    pub appearance: Appearance,
    /// The console password; absent when the console is open.
    #[schema(ignore)]
    pub auth: Option<Auth>,
    pub update: UpdatePrefs,
    pub install: InstallState,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            schema_version: SCHEMA_VERSION,
            port: DEFAULT_PORT,
            allowed_origins: DEFAULT_ORIGINS.iter().map(|s| s.to_string()).collect(),
            printers: Vec::new(),
            default_printer: None,
            printer: None,
            mode: Mode::Text,
            threshold: 160,
            cut: Cut::Partial,
            feed_lines: 4,
            autostart: true,
            language: "en".into(),
            appearance: Appearance::default(),
            auth: None,
            update: UpdatePrefs::default(),
            install: InstallState::default(),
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
    /// Version 0.1's single `printer` moved into `printers` as `default`, the schema raised, and
    /// serial printers given the speed/flow they were saved without.
    pub fn migrated(mut self) -> Self {
        if let Some(target) = self.printer.take() {
            if self.printers.is_empty() {
                self.printers.push(NamedPrinter {
                    id: "default".into(),
                    label: String::new(),
                    target,
                });
                self.default_printer = Some("default".into());
            }
        }
        for printer in &mut self.printers {
            if printer.target.kind == TransportKind::Serial {
                printer.target.baud.get_or_insert(DEFAULT_BAUD);
            }
        }
        if self.schema_version < SCHEMA_VERSION {
            self.schema_version = SCHEMA_VERSION;
        }
        self
    }

    /// The settings for an API response: identical, without the password hash.
    pub fn view(&self) -> SettingsView {
        SettingsView {
            schema_version: self.schema_version,
            port: self.port,
            allowed_origins: self.allowed_origins.clone(),
            printers: self.printers.clone(),
            default_printer: self.default_printer.clone(),
            mode: self.mode,
            threshold: self.threshold,
            cut: self.cut,
            feed_lines: self.feed_lines,
            autostart: self.autostart,
            language: self.language.clone(),
            appearance: self.appearance,
            auth: self
                .auth
                .as_ref()
                .map(|auth| AuthView {
                    password_set: true,
                    idle_minutes: auth.idle_minutes,
                })
                .unwrap_or(AuthView {
                    password_set: false,
                    idle_minutes: DEFAULT_IDLE_MINUTES,
                }),
            update: UpdateView {
                auto: self.update.auto,
                channel: self.update.channel.clone(),
                last_checked: self.update.last_checked,
                dismissed_version: self.update.dismissed_version.clone(),
            },
            install: self.install,
        }
    }

    /// The settings after a reset: print defaults alone, or every setting including printers and
    /// sites. Never the password or the menu-install state, which have their own controls.
    pub fn reset(&self, scope: ResetScope) -> Settings {
        let defaults = Settings::default();
        let mut next = self.clone();
        next.mode = defaults.mode;
        next.threshold = defaults.threshold;
        next.cut = defaults.cut;
        next.feed_lines = defaults.feed_lines;
        next.port = defaults.port;
        next.appearance = defaults.appearance;
        if scope == ResetScope::All {
            next.printers = Vec::new();
            next.default_printer = None;
            next.allowed_origins = Vec::new();
        }
        next
    }

    /// The printer a print goes to: the one named, else the default, else the first.
    pub fn resolve(&self, id: Option<&str>) -> Result<NamedPrinter, ResolveError> {
        let find = |id: &str| self.printers.iter().find(|p| p.id == id).cloned();
        match id.map(str::trim).filter(|id| !id.is_empty()) {
            Some(id) => find(id).ok_or_else(|| ResolveError::Unknown(id.to_string())),
            None => self
                .default_printer
                .as_deref()
                .and_then(find)
                .or_else(|| self.printers.first().cloned())
                .ok_or(ResolveError::NoPrinter),
        }
    }

    /// Refuses a value the app cannot run with, naming it.
    pub fn validate(&self) -> Result<(), SettingsError> {
        if self.port < 1024 {
            return Err(SettingsError::Invalid(format!(
                "the port must be 1024 or above, not {}",
                self.port
            )));
        }
        let mut seen = std::collections::HashSet::new();
        for printer in &self.printers {
            let id_ok = (1..=32).contains(&printer.id.len())
                && printer
                    .id
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
            if !id_ok {
                return Err(SettingsError::Invalid(format!(
                    "the printer name \"{}\" may hold only a-z, 0-9 and -, 1 to 32 characters",
                    printer.id
                )));
            }
            if !seen.insert(printer.id.as_str()) {
                return Err(SettingsError::Invalid(format!(
                    "two printers are named \"{}\"",
                    printer.id
                )));
            }
            if !(8..=2048).contains(&printer.target.width_dots) {
                return Err(SettingsError::Invalid(format!(
                    "the paper width must be between 8 and 2048 dots, not {} (printer \"{}\")",
                    printer.target.width_dots, printer.id
                )));
            }
            if printer.target.kind == TransportKind::Serial {
                if printer.target.name.trim().is_empty() {
                    return Err(SettingsError::Invalid(format!(
                        "the serial printer \"{}\" needs a port such as COM3 or /dev/ttyUSB0",
                        printer.id
                    )));
                }
                if let Some(baud) = printer.target.baud {
                    if !crate::transport::BAUDS.contains(&baud) {
                        return Err(SettingsError::Invalid(format!(
                            "{baud} is not a serial speed this app offers (printer \"{}\")",
                            printer.id
                        )));
                    }
                }
            }
        }
        if let Some(default) = &self.default_printer {
            if !self.printers.iter().any(|p| &p.id == default) {
                return Err(SettingsError::Invalid(format!(
                    "the default printer \"{default}\" is not one of the printers"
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
            return Err(SettingsError::Invalid(format!(
                "the language must be fa or en, not {}",
                self.language
            )));
        }
        if let Some(auth) = &self.auth {
            if !(crate::auth::MIN_IDLE_MINUTES..=crate::auth::MAX_IDLE_MINUTES)
                .contains(&auth.idle_minutes)
            {
                return Err(SettingsError::Invalid(format!(
                    "the auto-lock must be {} to {} minutes, not {}",
                    crate::auth::MIN_IDLE_MINUTES,
                    crate::auth::MAX_IDLE_MINUTES,
                    auth.idle_minutes
                )));
            }
            if auth.hash.trim().is_empty() {
                return Err(SettingsError::Invalid(
                    "a password hash is empty".to_string(),
                ));
            }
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
        dirs::config_dir()
            .unwrap_or_else(std::env::temp_dir)
            .join("thermal-printer")
            .join("settings.json")
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The saved settings; the defaults when there is no file yet. A file that cannot be read is
    /// reported and left untouched; a file that parses but is not valid settings is copied aside
    /// before the defaults are used, so a hand edit gone wrong is never lost silently.
    pub fn load(&self) -> Loaded {
        let text = match std::fs::read_to_string(&self.path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Loaded {
                    settings: Settings::default(),
                    problem: None,
                    migration: None,
                };
            }
            Err(e) => {
                return Loaded {
                    settings: Settings::default(),
                    problem: Some(format!("{} could not be read: {e}", self.path.display())),
                    migration: None,
                };
            }
        };
        let value = match serde_json::from_str::<serde_json::Value>(&text) {
            Ok(value) => value,
            Err(e) => return self.broken(&e),
        };
        let from = value
            .get("schema_version")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(0) as u32;
        match serde_json::from_value::<Settings>(value) {
            Ok(settings) => {
                let settings = settings.migrated();
                let migration = (from < SCHEMA_VERSION).then(|| MigrationNote {
                    from,
                    to: SCHEMA_VERSION,
                    path: self.path.display().to_string(),
                    backup: None,
                });
                Loaded {
                    settings,
                    problem: None,
                    migration,
                }
            }
            Err(e) => self.broken(&e),
        }
    }

    /// Keeps an unreadable file beside itself and reports where; the original is never rewritten.
    fn broken(&self, error: &serde_json::Error) -> Loaded {
        let kept = self.preserve_broken();
        Loaded {
            settings: Settings::default(),
            problem: Some(format!(
                "{} is not valid settings ({error}); it is kept as {} and the defaults are in use until you save",
                self.path.display(),
                kept.display()
            )),
            migration: None,
        }
    }

    fn preserve_broken(&self) -> PathBuf {
        let stamp = Utc::now().format("%Y%m%dT%H%M%SZ");
        let target = self
            .path
            .with_file_name(format!("settings.json.broken-{stamp}"));
        let _ = std::fs::copy(&self.path, &target);
        target
    }

    /// Acknowledges a migration by writing the file in the current format, keeping the original as
    /// `settings.json.0.1.bak` on the first such write.
    pub fn ack_migration(&self, settings: &Settings) -> Result<(), SettingsError> {
        if let Ok(text) = std::fs::read_to_string(&self.path) {
            if let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) {
                let from = value
                    .get("schema_version")
                    .and_then(serde_json::Value::as_u64)
                    .unwrap_or(0);
                let backup = self.path.with_file_name("settings.json.0.1.bak");
                if from < u64::from(SCHEMA_VERSION) && !backup.exists() {
                    let _ = std::fs::copy(&self.path, &backup);
                }
            }
        }
        self.save(settings)
    }

    /// The bytes of a settings backup: this machine's configuration, never its password.
    pub fn backup(&self, settings: &Settings, app_version: &str) -> Result<Vec<u8>, SettingsError> {
        let mut copy = settings.clone();
        copy.auth = None;
        let backup = Backup {
            schema_version: SCHEMA_VERSION,
            app_version: app_version.to_string(),
            created: Utc::now(),
            settings: copy,
        };
        serde_json::to_vec_pretty(&backup).map_err(|e| SettingsError::Invalid(e.to_string()))
    }

    /// Applies a backup, keeping this machine's password and menu-install state; writes before it answers.
    pub fn restore(&self, bytes: &[u8], current: &Settings) -> Result<Settings, RestoreError> {
        let backup: Backup =
            serde_json::from_slice(bytes).map_err(|e| RestoreError::Invalid(e.to_string()))?;
        if backup.schema_version > SCHEMA_VERSION {
            return Err(RestoreError::FutureSchema(backup.schema_version));
        }
        let mut next = backup.settings.migrated();
        next.auth = current.auth.clone();
        next.install = current.install;
        next.validate()
            .map_err(|e| RestoreError::Invalid(e.to_string()))?;
        self.save(&next)
            .map_err(|e| RestoreError::Invalid(e.to_string()))?;
        Ok(next)
    }

    /// Validates, then writes through a temporary file and a rename, so a crash never leaves half
    /// a file behind. A parseable previous file is kept as `settings.json.bak`.
    pub fn save(&self, settings: &Settings) -> Result<(), SettingsError> {
        settings.validate()?;
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        if let Ok(text) = std::fs::read_to_string(&self.path) {
            if serde_json::from_str::<serde_json::Value>(&text).is_ok() {
                let _ = std::fs::copy(&self.path, self.path.with_file_name("settings.json.bak"));
            }
        }
        let tmp = self.path.with_extension("json.tmp");
        std::fs::write(
            &tmp,
            serde_json::to_vec_pretty(settings).expect("settings serialise"),
        )?;
        std::fs::rename(&tmp, &self.path)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transport::{FlowControl, TransportKind};

    #[test]
    fn defaults_when_there_is_no_file() {
        let dir = tempfile::tempdir().unwrap();
        let loaded = SettingsStore::new(dir.path().join("none.json")).load();
        assert_eq!(loaded.settings, Settings::default());
        assert_eq!(loaded.problem, None);
        assert_eq!(loaded.migration, None);
        assert_eq!(loaded.settings.port, 14380);
        assert!(loaded
            .settings
            .allowed_origins
            .contains(&"https://landau.ir".to_string()));
    }

    #[test]
    fn round_trips_through_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let store = SettingsStore::new(dir.path().join("a").join("settings.json"));
        let mut s = Settings::default();
        s.printers = vec![named("counter", "XP-80C")];
        s.threshold = 150;
        store.save(&s).unwrap();
        let loaded = store.load();
        assert_eq!(loaded.settings, s);
        assert!(loaded.problem.is_none());
        assert!(loaded.migration.is_none());
    }

    #[test]
    fn a_missing_field_takes_its_default() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(&path, r#"{ "threshold": 140 }"#).unwrap();
        let loaded = SettingsStore::new(path).load();
        assert_eq!(
            (loaded.settings.threshold, loaded.settings.port),
            (140, DEFAULT_PORT)
        );
    }

    fn named(id: &str, name: &str) -> NamedPrinter {
        NamedPrinter {
            id: id.into(),
            label: String::new(),
            target: PrinterTarget {
                kind: TransportKind::WindowsSpooler,
                name: name.into(),
                width_dots: 576,
                baud: None,
                flow: FlowControl::XonXoff,
            },
        }
    }

    #[test]
    fn a_01_file_migrates_to_one_printer_named_default() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(
            &path,
            r#"{ "printer": { "kind": "windows-spooler", "name": "XP-80C", "width_dots": 576 } }"#,
        )
        .unwrap();
        let loaded = SettingsStore::new(path).load();
        assert_eq!(loaded.settings.printers, vec![named("default", "XP-80C")]);
        assert_eq!(loaded.settings.default_printer.as_deref(), Some("default"));
        assert_eq!(loaded.settings.printer, None);
        assert!(!serde_json::to_string(&loaded.settings)
            .unwrap()
            .contains("\"printer\":"));
        assert_eq!(loaded.settings.schema_version, SCHEMA_VERSION);
        let note = loaded.migration.expect("a migration note");
        assert_eq!((note.from, note.to), (0, SCHEMA_VERSION));
    }

    #[test]
    fn the_view_never_carries_the_password_hash() {
        let mut settings = Settings::default();
        settings.auth = Some(Auth {
            hash: "$argon2id$sentinel".into(),
            idle_minutes: 15,
        });
        let view = settings.view();
        assert!(view.auth.password_set);
        assert_eq!(view.auth.idle_minutes, 15);
        let json = serde_json::to_string(&view).unwrap();
        assert!(!json.contains("sentinel"), "{json}");
        assert!(!json.contains("\"hash\""), "{json}");
    }

    #[test]
    fn defaults_fill_the_new_sections() {
        let settings = Settings::default();
        assert_eq!(settings.schema_version, SCHEMA_VERSION);
        assert!(settings.update.auto);
        assert_eq!(settings.update.channel, "stable");
        assert_eq!(settings.appearance.reduced_effects, ReducedEffects::Auto);
        assert!(!settings.install.menu_entry);
        assert!(settings.auth.is_none());
    }

    #[test]
    fn a_serial_printer_defaults_to_9600_xon_xoff() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(
            &path,
            r#"{ "schema_version": 1, "printers": [{ "id": "counter", "kind": "serial", "name": "/dev/ttyUSB0", "width_dots": 576 }] }"#,
        )
        .unwrap();
        let loaded = SettingsStore::new(path).load();
        let target = &loaded.settings.printers[0].target;
        assert_eq!(target.baud, Some(9600));
        assert_eq!(target.flow, FlowControl::XonXoff);
    }

    #[test]
    fn a_future_schema_is_kept_not_rewritten() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let original = r#"{ "schema_version": 99, "port": 15000 }"#;
        std::fs::write(&path, original).unwrap();
        let loaded = SettingsStore::new(path.clone()).load();
        assert_eq!(loaded.settings.schema_version, 99);
        assert_eq!(loaded.settings.port, 15000);
        assert!(loaded.problem.is_none());
        assert!(loaded.migration.is_none());
        assert_eq!(std::fs::read_to_string(path).unwrap(), original);
    }

    #[test]
    fn backup_never_contains_the_password_hash() {
        let dir = tempfile::tempdir().unwrap();
        let store = SettingsStore::new(dir.path().join("settings.json"));
        let mut settings = Settings::default();
        settings.auth = Some(Auth {
            hash: "$argon2id$sentinel".into(),
            idle_minutes: 15,
        });
        let bytes = store.backup(&settings, "1.0.0").unwrap();
        let text = String::from_utf8(bytes.clone()).unwrap();
        assert!(!text.contains("sentinel"), "{text}");
        let parsed: Backup = serde_json::from_slice(&bytes).unwrap();
        assert!(parsed.settings.auth.is_none());
        assert_eq!(parsed.app_version, "1.0.0");
    }

    #[test]
    fn restore_keeps_the_current_password_and_install() {
        let dir = tempfile::tempdir().unwrap();
        let store = SettingsStore::new(dir.path().join("settings.json"));
        let mut exported = Settings::default();
        exported.port = 15000;
        exported.install.menu_entry = true;
        let bytes = store.backup(&exported, "1.0.0").unwrap();

        let mut current = Settings::default();
        current.auth = Some(Auth {
            hash: "$argon2id$current".into(),
            idle_minutes: 20,
        });
        current.install.menu_entry = false;
        let restored = store.restore(&bytes, &current).unwrap();
        assert_eq!(restored.port, 15000);
        assert_eq!(restored.auth.unwrap().hash, "$argon2id$current");
        assert!(!restored.install.menu_entry);
        assert_eq!(store.load().settings.port, 15000);
    }

    #[test]
    fn reset_to_print_defaults_keeps_printers_origins_and_password() {
        let mut settings = Settings::default();
        settings.printers = vec![named("counter", "XP-80C")];
        settings.default_printer = Some("counter".into());
        settings.allowed_origins = vec!["https://shop.example".into()];
        settings.auth = Some(Auth {
            hash: "$argon2id$current".into(),
            idle_minutes: 15,
        });
        settings.port = 15000;
        settings.threshold = 90;
        settings.language = "en".into();

        let reset = settings.reset(ResetScope::PrintDefaults);
        assert_eq!(reset.port, DEFAULT_PORT);
        assert_eq!(reset.threshold, 160);
        assert_eq!(reset.printers, settings.printers);
        assert_eq!(reset.allowed_origins, settings.allowed_origins);
        assert!(reset.auth.is_some());
        assert_eq!(reset.language, "en");
    }

    #[test]
    fn reset_all_clears_printers_and_origins_but_keeps_password() {
        let mut settings = Settings::default();
        settings.printers = vec![named("counter", "XP-80C")];
        settings.default_printer = Some("counter".into());
        settings.allowed_origins = vec!["https://shop.example".into()];
        settings.auth = Some(Auth {
            hash: "$argon2id$current".into(),
            idle_minutes: 15,
        });

        let reset = settings.reset(ResetScope::All);
        assert!(reset.printers.is_empty());
        assert!(reset.allowed_origins.is_empty());
        assert_eq!(reset.default_printer, None);
        assert!(reset.auth.is_some());
    }

    #[test]
    fn a_backup_from_a_future_schema_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let store = SettingsStore::new(dir.path().join("settings.json"));
        let bytes = br#"{ "schema_version": 2, "app_version": "9.0.0", "created": "2026-01-01T00:00:00Z", "settings": {} }"#;
        let current = Settings::default();
        assert!(matches!(
            store.restore(bytes, &current),
            Err(RestoreError::FutureSchema(2))
        ));
    }

    #[test]
    fn a_corrupt_file_is_preserved_as_broken() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(&path, "{ not json").unwrap();
        let loaded = SettingsStore::new(path.clone()).load();
        assert!(loaded.problem.unwrap().contains("settings.json"));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{ not json");
        let broken: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .filter_map(Result::ok)
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|name| name.starts_with("settings.json.broken-"))
            .collect();
        assert_eq!(broken.len(), 1, "{broken:?}");
    }

    #[test]
    fn resolve_picks_the_named_printer_else_the_default_else_the_first() {
        let mut s = Settings::default();
        assert_eq!(s.resolve(None), Err(ResolveError::NoPrinter));
        s.printers = vec![named("counter", "XP-80C"), named("kitchen", "XP-58")];
        assert_eq!(s.resolve(None).unwrap().id, "counter");
        s.default_printer = Some("kitchen".into());
        assert_eq!(s.resolve(None).unwrap().id, "kitchen");
        assert_eq!(s.resolve(Some("counter")).unwrap().id, "counter");
        assert_eq!(
            s.resolve(Some("bar")),
            Err(ResolveError::Unknown("bar".into()))
        );
    }

    #[test]
    fn refuses_two_printers_with_one_id_a_bad_id_and_a_default_that_names_none() {
        let mut s = Settings::default();
        s.printers = vec![named("counter", "A"), named("counter", "B")];
        assert!(s.validate().unwrap_err().to_string().contains("counter"));
        s.printers = vec![named("Counter 1", "A")];
        assert!(s.validate().unwrap_err().to_string().contains("Counter 1"));
        s.printers = vec![named("counter", "A")];
        s.default_printer = Some("kitchen".into());
        assert!(s.validate().unwrap_err().to_string().contains("kitchen"));
    }

    #[test]
    fn refuses_a_width_out_of_range_and_an_origin_that_is_not_one() {
        let mut s = Settings::default();
        s.printers = vec![NamedPrinter {
            id: "counter".into(),
            label: String::new(),
            target: PrinterTarget {
                kind: TransportKind::Sandbox,
                name: String::new(),
                width_dots: 4,
                baud: None,
                flow: FlowControl::XonXoff,
            },
        }];
        assert!(s.validate().unwrap_err().to_string().contains("width"));
        let mut s = Settings::default();
        s.allowed_origins = vec!["landau.ir/path".into()];
        assert!(s
            .validate()
            .unwrap_err()
            .to_string()
            .contains("landau.ir/path"));
        let mut s = Settings::default();
        s.port = 0;
        assert!(s.validate().is_err());
    }
}
