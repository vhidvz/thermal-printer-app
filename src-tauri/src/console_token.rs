//! The console token: what a console-only HTTP route asks for besides the console's own origin.
//!
//! An `Origin` header is something a local program can leave out or forge, so it is never the only
//! gate (DESIGN-1.1 §10.9). Each launch draws a new token, keeps it in memory, and writes it to
//! `console.token` beside `settings.json`, readable by this user alone: `printd`'s operator, the
//! smoke script and the browser-hosted console read it there. The app's own window never needs it;
//! it reaches those operations through commands.

use rand_core::{OsRng, RngCore};
use std::io::Write;
use std::path::{Path, PathBuf};

/// The header a console-only request carries the token in.
pub const HEADER: &str = "x-console-token";

/// The file beside `settings.json` the token is written to.
pub const FILE: &str = "console.token";

/// 32 random bytes from the operating system, as 64 hex characters.
pub struct ConsoleToken(String);

impl ConsoleToken {
    pub fn generate() -> Self {
        let mut bytes = [0u8; 32];
        OsRng.fill_bytes(&mut bytes);
        ConsoleToken(bytes.iter().map(|b| format!("{b:02x}")).collect())
    }

    /// Whether `presented` is this token, compared in constant time: every byte is looked at
    /// whatever the first difference, so the answer's timing says nothing about how much matched.
    /// The length is public (always 64), so a wrong length is refused at once.
    pub fn matches(&self, presented: &str) -> bool {
        let (ours, theirs) = (self.0.as_bytes(), presented.as_bytes());
        if ours.len() != theirs.len() {
            return false;
        }
        let difference = ours
            .iter()
            .zip(theirs)
            .fold(0u8, |acc, (a, b)| acc | (a ^ b));
        std::hint::black_box(difference) == 0
    }

    /// For tests, which play the role of a program that read `console.token`.
    #[cfg(test)]
    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }

    /// Writes the token to `console.token` beside `settings_path`, replacing a file an earlier
    /// launch left. The file is created owner-only (0600 on Unix) under a temporary name and then
    /// renamed over the old one, so neither a stale file's permissions nor a half-written token is
    /// ever what a reader finds. On Windows the file inherits the user profile's permissions.
    pub fn write_beside(&self, settings_path: &Path) -> std::io::Result<PathBuf> {
        let dir = settings_path.parent().unwrap_or(Path::new("."));
        std::fs::create_dir_all(dir)?;
        let path = dir.join(FILE);
        let tmp = dir.join(format!("{FILE}.tmp"));
        let _ = std::fs::remove_file(&tmp);
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&tmp)?;
        file.write_all(self.0.as_bytes())?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&tmp, &path)?;
        Ok(path)
    }
}

impl std::fmt::Debug for ConsoleToken {
    /// Never the token itself: a debug print or a log line must not carry it.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ConsoleToken(..)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_differ_per_launch() {
        let (a, b) = (ConsoleToken::generate(), ConsoleToken::generate());
        assert_ne!(a.as_str(), b.as_str());
        // 32 random bytes, written as hex.
        assert_eq!(a.as_str().len(), 64);
        assert!(a.as_str().bytes().all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn only_the_whole_token_matches() {
        let token = ConsoleToken::generate();
        let real = token.as_str().to_string();
        assert!(token.matches(&real));
        for presented in [
            String::new(),
            "wrong".to_string(),
            real[..real.len() - 1].to_string(),
            format!("{real}0"),
            real.to_uppercase(),
        ] {
            assert!(!token.matches(&presented), "{presented:?} matched");
        }
    }

    #[test]
    fn the_file_beside_the_settings_holds_the_token() {
        let dir = tempfile::tempdir().unwrap();
        let token = ConsoleToken::generate();
        let path = token
            .write_beside(&dir.path().join("settings.json"))
            .unwrap();
        assert_eq!(path, dir.path().join("console.token"));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), token.as_str());
    }

    #[test]
    fn a_stale_file_from_an_earlier_launch_is_replaced() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("console.token"),
            "an earlier launch's token",
        )
        .unwrap();
        let token = ConsoleToken::generate();
        let path = token
            .write_beside(&dir.path().join("settings.json"))
            .unwrap();
        assert_eq!(std::fs::read_to_string(path).unwrap(), token.as_str());
    }

    #[cfg(unix)]
    #[test]
    fn the_token_file_is_owner_only() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        // A stale file anyone may read must not lend its permissions to the new token.
        let stale = dir.path().join("console.token");
        std::fs::write(&stale, "old").unwrap();
        std::fs::set_permissions(&stale, std::fs::Permissions::from_mode(0o644)).unwrap();
        let path = ConsoleToken::generate()
            .write_beside(&dir.path().join("settings.json"))
            .unwrap();
        let mode = std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600, "{mode:o}");
    }
}
