//! The app's settings: one JSON file in the OS config folder, written atomically.

use crate::escpos::Cut;
use crate::raster::Mode;
use crate::transport::{PrinterTarget, TransportKind};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Where the API listens unless a technician chose otherwise: unassigned in IANA's registry and below
/// every operating system's range for temporary ports, so no other program expects it.
pub const DEFAULT_PORT: u16 = 4381;
/// 1.0's default, saved into every settings file it wrote; loading moves it to [`DEFAULT_PORT`].
pub const OLD_DEFAULT_PORT: u16 = 14380;
/// The settings format this build writes. A file without one is 0.1 (0); 1 is 1.0, whose printers
/// all print with the global fields; 2 gives each printer its own print settings.
pub const SCHEMA_VERSION: u32 = 2;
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
    /// What was done for printers an older version saved without their print settings.
    #[serde(default)]
    pub repair: Option<Repair>,
}

/// How the print settings of printers an older version saved without them were brought back.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Repair {
    /// `printers` taken back from `printer-profiles.json`, which still matched the file; `shared`
    /// found no entry for the same connection and print with the shared settings; an entry no
    /// printer took (renamed, removed or replaced under the older version) is kept in `kept_as`.
    Restored {
        printers: Vec<String>,
        #[serde(default)]
        shared: Vec<String>,
        #[serde(default)]
        kept_as: Option<String>,
    },
    /// The older version changed the shared print settings, so these printers print with them;
    /// the earlier per-printer settings are kept in `kept_as`.
    Superseded {
        printers: Vec<String>,
        kept_as: String,
    },
    /// No readable `printer-profiles.json`: these printers print with the shared settings.
    NoSidecar { printers: Vec<String> },
}

/// `printer-profiles.json`, beside `settings.json`: every printer's print settings, written before
/// the settings on each save. Older versions never read or write it, so it outlives a downgrade.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileSidecar {
    pub written_by: String,
    /// The global print fields as this version wrote them, to tell whether an older one changed them.
    pub global: PrintProfile,
    pub profiles: std::collections::BTreeMap<String, SidecarEntry>,
}

/// One printer in `printer-profiles.json`: its print settings and the connection they were set
/// for, so settings go back only to the same printer, even under another id.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SidecarEntry {
    pub print: PrintProfile,
    pub kind: TransportKind,
    pub name: String,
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
    /// How this printer prints. Absent in a file an older version wrote, and in a request from a
    /// client that does not know the field; this version fills it before it stores the printer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub print: Option<PrintProfile>,
}

impl NamedPrinter {
    /// This printer's own print settings, else `global`.
    pub fn profile(&self, global: PrintProfile) -> PrintProfile {
        self.print.unwrap_or(global)
    }
}

/// How one printer prints: what a request does not say is taken from here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct PrintProfile {
    pub mode: Mode,
    /// The grey level below which a dot prints black.
    pub threshold: u8,
    pub cut: Cut,
    /// Lines fed after the image so the cut clears the last printed row.
    pub feed_lines: u8,
}

impl PrintProfile {
    /// How the test page is fed and cut on a printer with these settings.
    pub fn test_page_options(&self) -> crate::escpos::PrintOptions {
        crate::escpos::PrintOptions {
            cut: self.cut,
            feed_lines: self.feed_lines,
            ..crate::escpos::PrintOptions::default()
        }
    }
}

/// Gives each incoming printer that carries no profile the stored profile of the printer with
/// the same id, so a client that does not know the field never wipes it.
pub fn keep_stored_profiles(incoming: &mut [NamedPrinter], stored: &[NamedPrinter]) {
    for printer in incoming.iter_mut().filter(|p| p.print.is_none()) {
        printer.print = stored
            .iter()
            .find(|s| s.id == printer.id)
            .and_then(|s| s.print);
    }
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
    /// Version 0.1's single `printer` moved into `printers` as `default`, the schema raised, serial
    /// printers given the speed/flow they were saved without, every printer without print
    /// settings given the global ones, and 1.0's default port moved to the new one.
    pub fn migrated(mut self) -> Self {
        if let Some(target) = self.printer.take() {
            if self.printers.is_empty() {
                self.printers.push(NamedPrinter {
                    id: "default".into(),
                    label: String::new(),
                    target,
                    print: None,
                });
                self.default_printer = Some("default".into());
            }
        }
        let global = self.global_profile();
        for printer in &mut self.printers {
            if printer.target.kind == TransportKind::Serial {
                printer.target.baud.get_or_insert(DEFAULT_BAUD);
            }
            // Each printer starts from the values every printer printed with before, so nothing
            // prints differently after the update.
            printer.print.get_or_insert(global);
        }
        // 1.0 (schema 1) and 0.1 wrote their default port into every file, so 14380 in such a file is
        // the old default, not a choice; any other port was chosen and stays. A file 1.1 wrote
        // (schema 2) holds 14380 only if someone set it, so it stays too. Checked before the
        // schema is raised below.
        if self.port == OLD_DEFAULT_PORT && self.schema_version < SCHEMA_VERSION {
            tracing::info!("the API moves from 1.0's port {OLD_DEFAULT_PORT} to {DEFAULT_PORT}");
            self.port = DEFAULT_PORT;
        }
        if self.schema_version < SCHEMA_VERSION {
            self.schema_version = SCHEMA_VERSION;
        }
        self
    }

    /// The four global print fields as one profile: the fallback for a printer without its own.
    pub fn global_profile(&self) -> PrintProfile {
        PrintProfile {
            mode: self.mode,
            threshold: self.threshold,
            cut: self.cut,
            feed_lines: self.feed_lines,
        }
    }

    /// Every printer without print settings of its own takes the global ones, so no file this
    /// version writes holds a printer an older version could have saved.
    pub fn fill_missing_profiles(&mut self) {
        let global = self.global_profile();
        for printer in &mut self.printers {
            printer.print.get_or_insert(global);
        }
    }

    /// The global fields := the default printer's profile (the first printer's when none is set),
    /// so a version that knows only the global fields prints that printer as this one does.
    pub fn mirror_default_profile(&mut self) {
        if let Some(profile) = self.resolve(None).ok().and_then(|printer| printer.print) {
            self.set_global_profile(profile);
        }
    }

    pub fn set_global_profile(&mut self, profile: PrintProfile) {
        self.mode = profile.mode;
        self.threshold = profile.threshold;
        self.cut = profile.cut;
        self.feed_lines = profile.feed_lines;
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
        // Print settings are per printer now; resetting them means every printer's.
        for printer in &mut next.printers {
            printer.print = Some(defaults.global_profile());
        }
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
        let from = schema_of(&value);
        let missing = printers_without_profile(&value);
        match serde_json::from_value::<Settings>(value) {
            Ok(settings) => {
                let file_global = settings.global_profile();
                let mut settings = settings.migrated();
                // A printer with no print settings in a file that has a sidecar, or in a version-2
                // file, means an older version saved the file after this one had run.
                let repair = (!missing.is_empty()
                    && from <= SCHEMA_VERSION
                    && (from >= 2 || self.sidecar_path().exists()))
                .then(|| self.repair(&mut settings, &missing, file_global));
                if repair.is_some() {
                    settings.mirror_default_profile();
                }
                let migration =
                    (from < SCHEMA_VERSION || repair.is_some()).then(|| MigrationNote {
                        from,
                        to: SCHEMA_VERSION,
                        path: self.path.display().to_string(),
                        backup: None,
                        repair,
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

    /// Acknowledges a migration by writing the file in the current format; [`SettingsStore::save`]
    /// keeps the original beside it first.
    pub fn ack_migration(&self, settings: &Settings) -> Result<(), SettingsError> {
        self.save(settings)
    }

    /// `printer-profiles.json`, beside the settings file.
    pub fn sidecar_path(&self) -> PathBuf {
        self.path.with_file_name("printer-profiles.json")
    }

    /// Brings back the print settings of `missing` printers, which `migrated()` gave the file's
    /// global values: from the sidecar while its global values still equal the file's; otherwise
    /// the file's values stand (the newer intent) and the sidecar is copied aside.
    fn repair(
        &self,
        settings: &mut Settings,
        missing: &[String],
        file_global: PrintProfile,
    ) -> Repair {
        let no_sidecar = || Repair::NoSidecar {
            printers: missing.to_vec(),
        };
        let Ok(bytes) = std::fs::read(self.sidecar_path()) else {
            return no_sidecar();
        };
        let Ok(sidecar) = serde_json::from_slice::<ProfileSidecar>(&bytes) else {
            if let Err(e) = keep_copy(&self.path, "printer-profiles.json.broken-", "", &bytes) {
                tracing::warn!(
                    "the unreadable printer-profiles.json could not be copied aside: {e}"
                );
            }
            return no_sidecar();
        };
        if sidecar.global != file_global {
            return match keep_copy(&self.path, "printer-profiles.superseded-", ".json", &bytes) {
                Ok(kept) => Repair::Superseded {
                    printers: missing.to_vec(),
                    kept_as: kept.display().to_string(),
                },
                // The sidecar itself is still there and is not rewritten until the next save.
                Err(e) => Repair::Superseded {
                    printers: missing.to_vec(),
                    kept_as: format!(
                        "{} (a copy could not be made: {e})",
                        self.sidecar_path().display()
                    ),
                },
            };
        }
        // An entry goes back only to the printer it was set for: the same id on the same connection,
        // or the same connection under a new id when the old id is gone (renamed under the older
        // version) and no other entry claims that connection. An id reused for another device, or
        // any doubt, leaves the shared settings in place rather than a guess.
        let in_file: std::collections::HashSet<&str> =
            settings.printers.iter().map(|p| p.id.as_str()).collect();
        let mut used: std::collections::HashSet<String> = settings
            .printers
            .iter()
            .filter(|p| !missing.contains(&p.id))
            .map(|p| p.id.clone())
            .collect();
        let mut matches = Vec::new();
        for printer in settings.printers.iter().filter(|p| missing.contains(&p.id)) {
            let same = |entry: &SidecarEntry| {
                entry.kind == printer.target.kind && entry.name == printer.target.name
            };
            let by_id = sidecar
                .profiles
                .get(&printer.id)
                .filter(|entry| same(entry))
                .map(|_| printer.id.clone());
            let by_connection = || {
                let mut found = sidecar
                    .profiles
                    .iter()
                    .filter(|(id, entry)| !in_file.contains(id.as_str()) && same(entry));
                match (found.next(), found.next()) {
                    (Some((id, _)), None) => Some(id.clone()),
                    _ => None,
                }
            };
            let source = by_id
                .or_else(by_connection)
                .filter(|source| !used.contains(source));
            if let Some(source) = &source {
                used.insert(source.clone());
            }
            matches.push((printer.id.clone(), source));
        }
        let (mut restored, mut shared) = (Vec::new(), Vec::new());
        for (id, source) in matches {
            let printer = settings
                .printers
                .iter_mut()
                .find(|p| p.id == id)
                .expect("a printer of the file");
            match source {
                Some(source) => {
                    printer.print = Some(sidecar.profiles[&source].print);
                    restored.push(id);
                }
                None => shared.push(id),
            }
        }
        let unmatched = sidecar.profiles.keys().any(|id| !used.contains(id));
        let kept_as = unmatched.then(|| {
            match keep_copy(&self.path, "printer-profiles.unmatched-", ".json", &bytes) {
                Ok(kept) => kept.display().to_string(),
                Err(e) => format!(
                    "{} (a copy could not be made: {e})",
                    self.sidecar_path().display()
                ),
            }
        });
        Repair::Restored {
            printers: restored,
            shared,
            kept_as,
        }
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
        next.mirror_default_profile();
        next.validate()
            .map_err(|e| RestoreError::Invalid(e.to_string()))?;
        self.save(&next)
            .map_err(|e| RestoreError::Invalid(e.to_string()))?;
        Ok(next)
    }

    /// Validates, then writes through a temporary file and a rename, so a crash never leaves half
    /// a file behind. The global print fields are written as the default printer's, and every
    /// printer's print settings go to `printer-profiles.json` first, so an older version that drops
    /// them loses nothing. A parseable previous file is kept as `settings.json.bak`; a file an
    /// older version wrote is kept once, as `settings.json.0.1.bak` or `settings.json.1.0.bak`.
    pub fn save(&self, settings: &Settings) -> Result<(), SettingsError> {
        let mut settings = settings.clone();
        settings.fill_missing_profiles();
        settings.mirror_default_profile();
        settings.validate()?;
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        if let Ok(text) = std::fs::read_to_string(&self.path) {
            if let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) {
                let original = match schema_of(&value) {
                    0 => Some("settings.json.0.1.bak"),
                    1 => Some("settings.json.1.0.bak"),
                    _ => None,
                };
                if let Some(name) = original {
                    let kept = self.path.with_file_name(name);
                    if !kept.exists() {
                        std::fs::copy(&self.path, &kept)?;
                    }
                }
                let _ = std::fs::copy(&self.path, self.path.with_file_name("settings.json.bak"));
            }
        }
        let sidecar = ProfileSidecar {
            written_by: env!("CARGO_PKG_VERSION").to_string(),
            global: settings.global_profile(),
            profiles: settings
                .printers
                .iter()
                .map(|p| {
                    let entry = SidecarEntry {
                        print: p.profile(settings.global_profile()),
                        kind: p.target.kind,
                        name: p.target.name.clone(),
                    };
                    (p.id.clone(), entry)
                })
                .collect(),
        };
        let earlier_sidecar = std::fs::read(self.sidecar_path()).ok();
        write_atomically(
            &self.sidecar_path(),
            &serde_json::to_vec_pretty(&sidecar).expect("sidecar serialises"),
        )?;
        if let Err(e) = write_atomically(
            &self.path,
            &serde_json::to_vec_pretty(&settings).expect("settings serialise"),
        ) {
            // A refused save changes nothing on disk: the sidecar goes back to what it was.
            let _ = match earlier_sidecar {
                Some(bytes) => write_atomically(&self.sidecar_path(), &bytes),
                None => std::fs::remove_file(self.sidecar_path()),
            };
            return Err(e.into());
        }
        Ok(())
    }
}

/// The `schema_version` a settings file declares; 0 for a 0.1 file, which has none.
fn schema_of(value: &serde_json::Value) -> u32 {
    value
        .get("schema_version")
        .and_then(serde_json::Value::as_u64)
        .map_or(0, |v| u32::try_from(v).unwrap_or(u32::MAX))
}

/// The ids of the printers a settings file lists without print settings.
fn printers_without_profile(value: &serde_json::Value) -> Vec<String> {
    value
        .get("printers")
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
        .filter(|printer| printer.get("print").is_none_or(serde_json::Value::is_null))
        .filter_map(|printer| printer.get("id")?.as_str().map(str::to_string))
        .collect()
}

/// Writes through a temporary file and a rename, so a crash never leaves half a file behind.
fn write_atomically(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path)
}

/// Keeps `bytes` beside `beside` as `<prefix><UTC stamp><suffix>`, reusing a copy with the same
/// content and never overwriting a different one; answers where they are.
fn keep_copy(beside: &Path, prefix: &str, suffix: &str, bytes: &[u8]) -> std::io::Result<PathBuf> {
    let dir = beside.parent().unwrap_or(Path::new("."));
    for entry in std::fs::read_dir(dir)?.filter_map(Result::ok) {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with(prefix)
            && name.ends_with(suffix)
            && std::fs::read(entry.path()).is_ok_and(|kept| kept == bytes)
        {
            return Ok(entry.path());
        }
    }
    let stamp = Utc::now().format("%Y%m%dT%H%M%SZ");
    for n in 1u32.. {
        let name = if n == 1 {
            format!("{prefix}{stamp}{suffix}")
        } else {
            format!("{prefix}{stamp}-{n}{suffix}")
        };
        let target = dir.join(name);
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&target)
        {
            Ok(mut file) => {
                std::io::Write::write_all(&mut file, bytes)?;
                return Ok(target);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    unreachable!("a free name")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transport::{FlowControl, TransportKind};

    #[test]
    fn a_saved_old_default_port_moves_to_the_new_one() {
        // 1.0.x (schema 1) and 0.1 (no schema) saved their default, 14380, into every file.
        for file in [
            r#"{ "schema_version": 1, "port": 14380 }"#,
            r#"{ "port": 14380 }"#,
        ] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("settings.json");
            std::fs::write(&path, file).unwrap();
            assert_eq!(
                SettingsStore::new(path).load().settings.port,
                4381,
                "{file}"
            );
        }
    }

    #[test]
    fn a_port_14380_chosen_under_1_1_is_kept() {
        // 1.1 writes schema 2, so 14380 there was set on purpose (say, for a page still on 1.0's
        // address) and must survive the next start.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(&path, r#"{ "schema_version": 2, "port": 14380 }"#).unwrap();
        assert_eq!(SettingsStore::new(path).load().settings.port, 14380);
    }

    #[test]
    fn a_port_chosen_on_purpose_is_kept() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(&path, r#"{ "schema_version": 2, "port": 15000 }"#).unwrap();
        assert_eq!(SettingsStore::new(path).load().settings.port, 15000);
    }

    #[test]
    fn defaults_when_there_is_no_file() {
        let dir = tempfile::tempdir().unwrap();
        let loaded = SettingsStore::new(dir.path().join("none.json")).load();
        assert_eq!(loaded.settings, Settings::default());
        assert_eq!(loaded.problem, None);
        assert_eq!(loaded.migration, None);
        assert_eq!(loaded.settings.port, 4381);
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
        s.threshold = 150;
        s.printers = vec![NamedPrinter {
            print: Some(s.global_profile()),
            ..named("counter", "XP-80C")
        }];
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
            print: None,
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
        let global = loaded.settings.global_profile();
        assert_eq!(
            loaded.settings.printers,
            vec![NamedPrinter {
                print: Some(global),
                ..named("default", "XP-80C")
            }]
        );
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
    fn a_schema_1_file_migrates_each_printer_to_the_global_profile() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(
            &path,
            r#"{ "schema_version": 1, "mode": "photo", "threshold": 140, "cut": "full", "feed_lines": 6,
                 "default_printer": "counter",
                 "printers": [
                   { "id": "counter", "kind": "windows-spooler", "name": "XP-80C", "width_dots": 576 },
                   { "id": "kitchen", "kind": "windows-spooler", "name": "XP-58", "width_dots": 384 }
                 ] }"#,
        )
        .unwrap();
        let loaded = SettingsStore::new(path).load();
        let expected = PrintProfile {
            mode: Mode::Photo,
            threshold: 140,
            cut: Cut::Full,
            feed_lines: 6,
        };
        assert_eq!(loaded.settings.schema_version, 2);
        let ids: Vec<_> = loaded
            .settings
            .printers
            .iter()
            .map(|p| p.id.as_str())
            .collect();
        assert_eq!(ids, ["counter", "kitchen"]);
        for printer in &loaded.settings.printers {
            assert_eq!(printer.print, Some(expected), "{}", printer.id);
        }
        assert_eq!(loaded.migration.expect("a migration note").from, 1);
    }

    #[test]
    fn a_0_1_file_still_migrates_to_default_with_a_profile() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(
            &path,
            r#"{ "threshold": 150, "printer": { "kind": "windows-spooler", "name": "XP-80C", "width_dots": 576 } }"#,
        )
        .unwrap();
        let settings = SettingsStore::new(path).load().settings;
        assert_eq!(settings.printers[0].id, "default");
        assert_eq!(settings.printers[0].print, Some(settings.global_profile()));
        assert_eq!(settings.printers[0].print.unwrap().threshold, 150);
    }

    #[test]
    fn a_printer_without_a_profile_takes_the_global_profile() {
        let global = Settings::default().global_profile();
        let mut printer = named("counter", "XP-80C");
        assert_eq!(printer.profile(global), global);
        let own = PrintProfile {
            threshold: 120,
            ..global
        };
        printer.print = Some(own);
        assert_eq!(printer.profile(global), own);
    }

    #[test]
    fn the_global_profile_is_the_four_global_print_fields() {
        let mut settings = Settings::default();
        let profile = PrintProfile {
            mode: Mode::Photo,
            threshold: 99,
            cut: Cut::None,
            feed_lines: 0,
        };
        settings.set_global_profile(profile);
        assert_eq!(
            (
                settings.mode,
                settings.threshold,
                settings.cut,
                settings.feed_lines
            ),
            (Mode::Photo, 99, Cut::None, 0)
        );
        assert_eq!(settings.global_profile(), profile);
    }

    #[test]
    fn keep_stored_profiles_fills_only_a_missing_profile_by_id() {
        let global = Settings::default().global_profile();
        let with = |id: &str, threshold: Option<u8>| NamedPrinter {
            print: threshold.map(|threshold| PrintProfile {
                threshold,
                ..global
            }),
            ..named(id, "XP-80C")
        };
        let stored = vec![with("a", Some(120)), with("b", Some(200))];
        let mut incoming = vec![with("b", Some(90)), with("a", None), with("c", None)];
        keep_stored_profiles(&mut incoming, &stored);
        let thresholds: Vec<_> = incoming
            .iter()
            .map(|p| p.print.map(|profile| profile.threshold))
            .collect();
        assert_eq!(thresholds, [Some(90), Some(120), None]);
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
        let targets = |s: &Settings| {
            s.printers
                .iter()
                .map(|p| (p.id.clone(), p.target.clone()))
                .collect::<Vec<_>>()
        };
        assert_eq!(targets(&reset), targets(&settings));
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
        let bytes = br#"{ "schema_version": 3, "app_version": "9.0.0", "created": "2026-01-01T00:00:00Z", "settings": {} }"#;
        let current = Settings::default();
        assert!(matches!(
            store.restore(bytes, &current),
            Err(RestoreError::FutureSchema(3))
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

    fn with_threshold(threshold: u8) -> PrintProfile {
        PrintProfile {
            threshold,
            ..Settings::default().global_profile()
        }
    }

    /// Printers `a` and `b` with their own thresholds, `default` the default one.
    fn two_printers(a: u8, b: u8, default: &str) -> Settings {
        let mut s = Settings::default();
        s.printers = vec![
            NamedPrinter {
                print: Some(with_threshold(a)),
                ..named("a", "A")
            },
            NamedPrinter {
                print: Some(with_threshold(b)),
                ..named("b", "B")
            },
        ];
        s.default_printer = Some(default.into());
        s
    }

    fn json(path: &Path) -> serde_json::Value {
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    }

    /// Rewrites `settings.json` as 1.0.3 does when it saves: every printer's `print` dropped, the
    /// schema and everything else kept; `edit` is what the person changed under 1.0.3.
    fn rewrite_as_1_0(path: &Path, edit: impl FnOnce(&mut serde_json::Value)) {
        let mut value = json(path);
        for printer in value["printers"].as_array_mut().unwrap() {
            printer.as_object_mut().unwrap().remove("print");
        }
        edit(&mut value);
        std::fs::write(path, serde_json::to_vec_pretty(&value).unwrap()).unwrap();
    }

    fn names(dir: &Path) -> std::collections::BTreeSet<String> {
        std::fs::read_dir(dir)
            .unwrap()
            .filter_map(Result::ok)
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect()
    }

    fn thresholds(settings: &Settings) -> Vec<(String, u8)> {
        settings
            .printers
            .iter()
            .map(|p| (p.id.clone(), p.print.expect("a profile").threshold))
            .collect()
    }

    fn pair(a: u8, b: u8) -> Vec<(String, u8)> {
        vec![("a".into(), a), ("b".into(), b)]
    }

    const SCHEMA_1: &str = r#"{ "schema_version": 1, "threshold": 140, "printers": [
        { "id": "counter", "kind": "windows-spooler", "name": "XP-80C", "width_dots": 576 } ] }"#;

    #[test]
    fn first_save_after_migration_keeps_settings_json_1_0_bak() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(&path, SCHEMA_1).unwrap();
        let store = SettingsStore::new(path.clone());
        store.save(&store.load().settings).unwrap();
        let kept = dir.path().join("settings.json.1.0.bak");
        assert_eq!(std::fs::read_to_string(kept).unwrap(), SCHEMA_1);
        assert_eq!(json(&path)["schema_version"], 2);
        assert!(!dir.path().join("settings.json.0.1.bak").exists());
    }

    #[test]
    fn the_1_0_bak_is_never_overwritten() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let kept = dir.path().join("settings.json.1.0.bak");
        std::fs::write(&kept, "earlier").unwrap();
        std::fs::write(&path, SCHEMA_1).unwrap();
        let store = SettingsStore::new(path);
        let settings = store.load().settings;
        store.save(&settings).unwrap();
        store.save(&settings).unwrap();
        assert_eq!(std::fs::read_to_string(kept).unwrap(), "earlier");
    }

    #[test]
    fn the_0_1_bak_rule_still_holds() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let original =
            r#"{ "printer": { "kind": "windows-spooler", "name": "XP-80C", "width_dots": 576 } }"#;
        std::fs::write(&path, original).unwrap();
        let store = SettingsStore::new(path);
        store.ack_migration(&store.load().settings).unwrap();
        let kept = dir.path().join("settings.json.0.1.bak");
        assert_eq!(std::fs::read_to_string(kept).unwrap(), original);
        assert!(!dir.path().join("settings.json.1.0.bak").exists());
    }

    #[test]
    fn save_mirrors_the_default_printers_profile_into_the_global_fields() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        SettingsStore::new(path.clone())
            .save(&two_printers(120, 130, "b"))
            .unwrap();
        assert_eq!(json(&path)["threshold"], 130);
        let mut first = two_printers(120, 130, "b");
        first.default_printer = None;
        first.mirror_default_profile();
        assert_eq!(first.threshold, 120, "no default set: the first printer");
    }

    #[test]
    fn save_writes_the_sidecar_before_settings() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        SettingsStore::new(path)
            .save(&two_printers(120, 130, "b"))
            .unwrap();
        let sidecar: ProfileSidecar = serde_json::from_slice(
            &std::fs::read(dir.path().join("printer-profiles.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(sidecar.written_by, env!("CARGO_PKG_VERSION"));
        assert_eq!(sidecar.global, with_threshold(130));
        let entry = |name: &str, threshold: u8| SidecarEntry {
            print: with_threshold(threshold),
            kind: TransportKind::WindowsSpooler,
            name: name.into(),
        };
        let expected: std::collections::BTreeMap<_, _> = [
            ("a".to_string(), entry("A", 120)),
            ("b".to_string(), entry("B", 130)),
        ]
        .into();
        assert_eq!(sidecar.profiles, expected);

        // A sidecar that cannot be written stops the save before settings.json is touched.
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("printer-profiles.json")).unwrap();
        let path = dir.path().join("settings.json");
        assert!(SettingsStore::new(path.clone())
            .save(&two_printers(120, 130, "b"))
            .is_err());
        assert!(!path.exists());
    }

    #[test]
    fn a_file_rewritten_by_1_0_gets_its_profiles_back_from_the_sidecar() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let store = SettingsStore::new(path.clone());
        store.save(&two_printers(120, 200, "a")).unwrap();
        rewrite_as_1_0(&path, |_| {});
        let loaded = store.load();
        assert_eq!(thresholds(&loaded.settings), pair(120, 200));
        let note = loaded.migration.expect("a note");
        assert_eq!((note.from, note.to), (2, 2));
        assert_eq!(
            note.repair,
            Some(Repair::Restored {
                printers: vec!["a".into(), "b".into()],
                shared: vec![],
                kept_as: None,
            })
        );
    }

    #[test]
    fn a_printer_added_under_1_0_takes_the_global_profile() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let store = SettingsStore::new(path.clone());
        store.save(&two_printers(120, 200, "a")).unwrap();
        rewrite_as_1_0(&path, |value| {
            value["printers"]
                .as_array_mut()
                .unwrap()
                .push(serde_json::json!(
                    { "id": "c", "kind": "windows-spooler", "name": "C", "width_dots": 576 }
                ));
        });
        let loaded = store.load();
        let mut expected = pair(120, 200);
        expected.push(("c".into(), 120));
        assert_eq!(thresholds(&loaded.settings), expected);
        assert_eq!(
            loaded.migration.unwrap().repair,
            Some(Repair::Restored {
                printers: vec!["a".into(), "b".into()],
                shared: vec!["c".into()],
                kept_as: None,
            })
        );
    }

    #[test]
    fn a_print_setting_changed_under_1_0_wins_and_the_sidecar_is_kept_aside() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let store = SettingsStore::new(path.clone());
        store.save(&two_printers(120, 200, "a")).unwrap();
        let sidecar = std::fs::read(dir.path().join("printer-profiles.json")).unwrap();
        rewrite_as_1_0(&path, |value| value["threshold"] = 90.into());
        let loaded = store.load();
        assert_eq!(thresholds(&loaded.settings), pair(90, 90));
        let Some(Repair::Superseded { printers, kept_as }) = loaded.migration.unwrap().repair
        else {
            panic!("not superseded");
        };
        assert_eq!(printers, ["a", "b"]);
        let kept = Path::new(&kept_as);
        let name = kept.file_name().unwrap().to_string_lossy().into_owned();
        assert!(
            name.starts_with("printer-profiles.superseded-") && name.ends_with(".json"),
            "{name}"
        );
        assert_eq!(kept.parent(), Some(dir.path()));
        assert_eq!(std::fs::read(kept).unwrap(), sidecar);
    }

    #[test]
    fn loading_twice_keeps_one_copy_of_the_superseded_sidecar() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let store = SettingsStore::new(path.clone());
        store.save(&two_printers(120, 200, "a")).unwrap();
        rewrite_as_1_0(&path, |value| value["threshold"] = 90.into());
        store.load();
        store.load();
        let copies = names(dir.path())
            .into_iter()
            .filter(|name| name.starts_with("printer-profiles.superseded-"))
            .count();
        assert_eq!(copies, 1);
    }

    #[test]
    fn a_missing_sidecar_falls_back_to_the_globals_and_says_so() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(
            &path,
            r#"{ "schema_version": 2, "threshold": 120, "printers": [
                 { "id": "a", "kind": "windows-spooler", "name": "A", "width_dots": 576 },
                 { "id": "b", "kind": "windows-spooler", "name": "B", "width_dots": 576 } ] }"#,
        )
        .unwrap();
        let loaded = SettingsStore::new(path).load();
        assert_eq!(thresholds(&loaded.settings), pair(120, 120));
        assert_eq!(
            loaded.migration.unwrap().repair,
            Some(Repair::NoSidecar {
                printers: vec!["a".into(), "b".into()]
            })
        );
    }

    #[test]
    fn a_corrupt_sidecar_is_kept_and_never_blocks_loading() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let store = SettingsStore::new(path.clone());
        store.save(&two_printers(120, 200, "a")).unwrap();
        let sidecar = dir.path().join("printer-profiles.json");
        std::fs::write(&sidecar, "{ not json").unwrap();
        rewrite_as_1_0(&path, |_| {});
        let loaded = store.load();
        assert!(loaded.problem.is_none());
        assert_eq!(thresholds(&loaded.settings), pair(120, 120));
        assert_eq!(
            loaded.migration.unwrap().repair,
            Some(Repair::NoSidecar {
                printers: vec!["a".into(), "b".into()]
            })
        );
        assert_eq!(std::fs::read_to_string(&sidecar).unwrap(), "{ not json");
        let broken: Vec<_> = names(dir.path())
            .into_iter()
            .filter(|name| name.starts_with("printer-profiles.json.broken-"))
            .collect();
        assert_eq!(broken.len(), 1, "{broken:?}");
        assert_eq!(
            std::fs::read_to_string(dir.path().join(&broken[0])).unwrap(),
            "{ not json"
        );
    }

    #[test]
    fn a_schema_1_file_beside_a_sidecar_is_repaired_too() {
        // 1.0.3 restored one of its own backups after 1.1 had run: the file says schema 1, and the
        // sidecar still holds what 1.1 last saved.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let store = SettingsStore::new(path.clone());
        store.save(&two_printers(120, 200, "a")).unwrap();
        rewrite_as_1_0(&path, |value| value["schema_version"] = 1.into());
        let loaded = store.load();
        assert_eq!(thresholds(&loaded.settings), pair(120, 200));
        let note = loaded.migration.unwrap();
        assert_eq!(note.from, 1);
        assert!(matches!(note.repair, Some(Repair::Restored { .. })));
    }

    #[test]
    fn no_step_deletes_a_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let store = SettingsStore::new(path.clone());
        std::fs::write(&path, SCHEMA_1).unwrap();
        let mut seen = names(dir.path());
        let step = |what: &str, seen: &mut std::collections::BTreeSet<String>| {
            let now = names(dir.path());
            assert!(
                now.is_superset(seen),
                "{what} removed {:?}",
                seen.difference(&now)
            );
            *seen = now;
        };
        store.save(&store.load().settings).unwrap();
        step("the first save", &mut seen);
        store.save(&two_printers(120, 200, "a")).unwrap();
        step("a second save", &mut seen);
        rewrite_as_1_0(&path, |value| value["threshold"] = 90.into());
        let loaded = store.load();
        step("the repair", &mut seen);
        store.save(&loaded.settings).unwrap();
        step("the save after the repair", &mut seen);
        std::fs::write(dir.path().join("printer-profiles.json"), "{ not json").unwrap();
        rewrite_as_1_0(&path, |_| {});
        let loaded = store.load();
        step("a corrupt sidecar", &mut seen);
        store.save(&loaded.settings).unwrap();
        step("the last save", &mut seen);
    }

    #[test]
    fn a_printer_renamed_under_1_0_gets_its_settings_back_by_its_connection() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let store = SettingsStore::new(path.clone());
        store.save(&two_printers(120, 200, "a")).unwrap();
        rewrite_as_1_0(&path, |value| value["printers"][1]["id"] = "kitchen".into());
        let loaded = store.load();
        assert_eq!(
            thresholds(&loaded.settings),
            [("a".to_string(), 120), ("kitchen".to_string(), 200)]
        );
        assert_eq!(
            loaded.migration.unwrap().repair,
            Some(Repair::Restored {
                printers: vec!["a".into(), "kitchen".into()],
                shared: vec![],
                kept_as: None,
            })
        );
    }

    #[test]
    fn an_id_reused_for_another_printer_under_1_0_takes_the_shared_settings() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let store = SettingsStore::new(path.clone());
        store.save(&two_printers(120, 200, "a")).unwrap();
        // 1.0.3 removed `b` and gave the next printer added the free id `b`.
        rewrite_as_1_0(&path, |value| {
            value["printers"][1]["name"] = "Bar device".into()
        });
        let loaded = store.load();
        assert_eq!(thresholds(&loaded.settings), pair(120, 120));
        let Some(Repair::Restored {
            printers,
            shared,
            kept_as: Some(kept_as),
        }) = loaded.migration.unwrap().repair
        else {
            panic!("no copy kept");
        };
        assert_eq!(
            (printers, shared),
            (vec!["a".to_string()], vec!["b".to_string()])
        );
        let name = Path::new(&kept_as)
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        assert!(name.starts_with("printer-profiles.unmatched-"), "{name}");

        // The removed printer's settings outlive the next save, which rewrites the sidecar.
        store.save(&loaded.settings).unwrap();
        let kept: ProfileSidecar =
            serde_json::from_slice(&std::fs::read(&kept_as).unwrap()).unwrap();
        assert_eq!(kept.profiles["b"].print.threshold, 200);
        assert_eq!(kept.profiles["b"].name, "B");
    }

    #[test]
    fn save_never_writes_a_printer_without_print_settings() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let store = SettingsStore::new(path.clone());
        let mut settings = Settings::default();
        settings.threshold = 140;
        settings.printers = vec![named("counter", "XP-80C")];
        store.save(&settings).unwrap();
        assert_eq!(json(&path)["printers"][0]["print"]["threshold"], 140);
        assert!(store.load().migration.is_none());
    }

    #[test]
    fn a_failed_settings_write_puts_the_sidecar_back() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let sidecar = dir.path().join("printer-profiles.json");
        let store = SettingsStore::new(path.clone());
        store.save(&two_printers(120, 200, "a")).unwrap();
        let before = std::fs::read(&sidecar).unwrap();
        // A folder where the temporary settings file goes: the settings write fails.
        std::fs::create_dir(dir.path().join("settings.json.tmp")).unwrap();
        assert!(store.save(&two_printers(130, 250, "a")).is_err());
        assert_eq!(std::fs::read(&sidecar).unwrap(), before);

        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("settings.json.tmp")).unwrap();
        let store = SettingsStore::new(dir.path().join("settings.json"));
        assert!(store.save(&two_printers(130, 250, "a")).is_err());
        assert!(!dir.path().join("printer-profiles.json").exists());
    }

    #[test]
    fn the_test_page_options_take_the_profiles_cut_and_feed() {
        let profile = PrintProfile {
            cut: Cut::None,
            feed_lines: 0,
            ..with_threshold(160)
        };
        assert_eq!(
            profile.test_page_options(),
            crate::escpos::PrintOptions {
                cut: Cut::None,
                drawer: false,
                copies: 1,
                feed_lines: 0,
            }
        );
    }

    #[test]
    fn restore_mirrors_the_default_printers_profile() {
        let dir = tempfile::tempdir().unwrap();
        let store = SettingsStore::new(dir.path().join("settings.json"));
        let exported = two_printers(120, 130, "b");
        assert_eq!(exported.threshold, 160);
        let bytes = store.backup(&exported, "1.1.0").unwrap();
        let restored = store.restore(&bytes, &Settings::default()).unwrap();
        assert_eq!(restored.threshold, 130);
        assert_eq!(thresholds(&restored), pair(120, 130));
    }

    #[test]
    fn reset_to_print_defaults_also_resets_every_printers_profile() {
        let reset = two_printers(120, 130, "b").reset(ResetScope::PrintDefaults);
        let defaults = Settings::default().global_profile();
        for printer in &reset.printers {
            assert_eq!(printer.print, Some(defaults), "{}", printer.id);
        }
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
            print: None,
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
