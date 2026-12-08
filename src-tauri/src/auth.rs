//! The console password: an Argon2id hash in the settings, an unlocked deadline in memory, and the
//! guard every mutating console command calls. Printing is never behind it.

use crate::server::Shared;
use crate::settings::Settings;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use rand_core::OsRng;
use serde::Serialize;
use std::sync::RwLock;
use std::time::{Duration, Instant};

pub const MIN_PASSWORD_CHARS: usize = 6;
pub const MAX_PASSWORD_CHARS: usize = 128;
pub const MIN_IDLE_MINUTES: u32 = 1;
pub const MAX_IDLE_MINUTES: u32 = 240;

#[derive(Debug, thiserror::Error)]
pub enum AuthError {
    #[error("the current password is not right")]
    WrongPassword,
    #[error("the password must be {MIN_PASSWORD_CHARS} to {MAX_PASSWORD_CHARS} characters")]
    Weak,
    #[error("the password could not be hashed: {0}")]
    Hash(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AuthStatus {
    pub password_set: bool,
    pub unlocked: bool,
    pub idle_minutes: u32,
}

/// Whether the console is unlocked right now, and until when.
#[derive(Default)]
pub struct AuthState {
    unlocked_until: RwLock<Option<Instant>>,
}

impl AuthState {
    /// Checks the password and opens the idle window. A settings file with no password is always open.
    pub fn unlock_at(
        &self,
        settings: &Settings,
        password: &str,
        now: Instant,
    ) -> Result<(), AuthError> {
        let Some(auth) = &settings.auth else {
            return Ok(());
        };
        if !verify_password(&auth.hash, password) {
            return Err(AuthError::WrongPassword);
        }
        let minutes = auth.idle_minutes.clamp(MIN_IDLE_MINUTES, MAX_IDLE_MINUTES);
        *self.unlocked_until.write().expect("auth lock") =
            Some(now + Duration::from_secs(u64::from(minutes) * 60));
        Ok(())
    }

    pub fn unlock(&self, settings: &Settings, password: &str) -> Result<(), AuthError> {
        self.unlock_at(settings, password, Instant::now())
    }

    pub fn lock(&self) {
        *self.unlocked_until.write().expect("auth lock") = None;
    }

    pub fn is_unlocked_at(&self, settings: &Settings, now: Instant) -> bool {
        if settings.auth.is_none() {
            return true;
        }
        self.unlocked_until
            .read()
            .expect("auth lock")
            .is_some_and(|until| until > now)
    }

    pub fn is_unlocked(&self, settings: &Settings) -> bool {
        self.is_unlocked_at(settings, Instant::now())
    }
}

pub fn hash_password(password: &str) -> Result<String, AuthError> {
    let length = password.chars().count();
    if !(MIN_PASSWORD_CHARS..=MAX_PASSWORD_CHARS).contains(&length) {
        return Err(AuthError::Weak);
    }
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(|e| AuthError::Hash(e.to_string()))
}

pub fn verify_password(hash: &str, password: &str) -> bool {
    PasswordHash::new(hash).ok().is_some_and(|parsed| {
        Argon2::default()
            .verify_password(password.as_bytes(), &parsed)
            .is_ok()
    })
}

/// What the console shows about the lock.
pub fn status(state: &Shared) -> AuthStatus {
    let settings = state.settings.read().expect("settings lock");
    AuthStatus {
        password_set: settings.auth.is_some(),
        unlocked: state.auth.is_unlocked(&settings),
        idle_minutes: settings
            .auth
            .as_ref()
            .map(|auth| auth.idle_minutes)
            .unwrap_or(crate::settings::DEFAULT_IDLE_MINUTES),
    }
}

/// Every mutating console command starts here; printing and reading do not.
pub fn require_unlocked(state: &Shared) -> Result<(), String> {
    let settings = state.settings.read().expect("settings lock");
    if state.auth.is_unlocked(&settings) {
        Ok(())
    } else {
        Err("the console is locked — unlock it to change settings".to_string())
    }
}

/// Sets the first password, or changes it when the current one is given.
pub fn set_password(
    state: &Shared,
    current: Option<&str>,
    next: &str,
) -> Result<AuthStatus, String> {
    let mut settings = state.settings.read().expect("settings lock").clone();
    if let Some(auth) = &settings.auth {
        let current = current.ok_or("the current password is required")?;
        if !verify_password(&auth.hash, current) {
            return Err(AuthError::WrongPassword.to_string());
        }
    }
    let hash = hash_password(next).map_err(|e| e.to_string())?;
    let idle_minutes = settings
        .auth
        .as_ref()
        .map(|auth| auth.idle_minutes)
        .unwrap_or(crate::settings::DEFAULT_IDLE_MINUTES);
    settings.auth = Some(crate::settings::Auth { hash, idle_minutes });
    settings.validate().map_err(|e| e.to_string())?;
    state.store.save(&settings).map_err(|e| e.to_string())?;
    *state.settings.write().expect("settings lock") = settings;
    let settings = state.settings.read().expect("settings lock");
    state
        .auth
        .unlock(&settings, next)
        .map_err(|e| e.to_string())?;
    drop(settings);
    Ok(status(state))
}

/// Removes the password; the console must be unlocked and the current password given.
pub fn remove_password(state: &Shared, current: &str) -> Result<AuthStatus, String> {
    require_unlocked(state)?;
    let mut settings = state.settings.read().expect("settings lock").clone();
    let auth = settings.auth.as_ref().ok_or("no password is set")?;
    if !verify_password(&auth.hash, current) {
        return Err(AuthError::WrongPassword.to_string());
    }
    settings.auth = None;
    state.store.save(&settings).map_err(|e| e.to_string())?;
    *state.settings.write().expect("settings lock") = settings;
    state.auth.lock();
    Ok(status(state))
}

pub fn unlock(state: &Shared, password: &str) -> Result<AuthStatus, String> {
    let settings = state.settings.read().expect("settings lock").clone();
    state
        .auth
        .unlock(&settings, password)
        .map_err(|e| e.to_string())?;
    Ok(status(state))
}

pub fn lock(state: &Shared) -> AuthStatus {
    state.auth.lock();
    status(state)
}

/// The idle window, in minutes, for a console that already has a password.
pub fn set_idle(state: &Shared, minutes: u32) -> Result<AuthStatus, String> {
    require_unlocked(state)?;
    if !(MIN_IDLE_MINUTES..=MAX_IDLE_MINUTES).contains(&minutes) {
        return Err(format!(
            "the auto-lock must be {MIN_IDLE_MINUTES} to {MAX_IDLE_MINUTES} minutes"
        ));
    }
    let mut settings = state.settings.read().expect("settings lock").clone();
    let auth = settings.auth.as_mut().ok_or("no password is set")?;
    auth.idle_minutes = minutes;
    state.store.save(&settings).map_err(|e| e.to_string())?;
    *state.settings.write().expect("settings lock") = settings;
    Ok(status(state))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{Auth, Settings};
    use std::time::{Duration, Instant};

    fn with_password(password: &str, idle_minutes: u32) -> Settings {
        let mut settings = Settings::default();
        settings.auth = Some(Auth {
            hash: hash_password(password).unwrap(),
            idle_minutes,
        });
        settings
    }

    fn state_with_password(
        password: &str,
        idle_minutes: u32,
    ) -> (tempfile::TempDir, crate::server::Shared) {
        let dir = tempfile::tempdir().unwrap();
        let state = crate::state::build(&dir.path().join("settings.json"));
        state.settings.write().unwrap().auth = Some(Auth {
            hash: hash_password(password).unwrap(),
            idle_minutes,
        });
        (dir, state)
    }

    #[test]
    fn a_correct_password_unlocks_and_a_wrong_one_does_not() {
        let settings = with_password("secret-123", 15);
        let auth = AuthState::default();
        assert!(!auth.is_unlocked(&settings));
        assert!(matches!(
            auth.unlock(&settings, "wrong"),
            Err(AuthError::WrongPassword)
        ));
        assert!(!auth.is_unlocked(&settings));
        auth.unlock(&settings, "secret-123").unwrap();
        assert!(auth.is_unlocked(&settings));
    }

    #[test]
    fn an_expired_idle_window_locks() {
        let settings = with_password("secret-123", 15);
        let auth = AuthState::default();
        let now = Instant::now();
        auth.unlock_at(&settings, "secret-123", now).unwrap();
        assert!(auth.is_unlocked_at(&settings, now + Duration::from_secs(14 * 60)));
        assert!(!auth.is_unlocked_at(&settings, now + Duration::from_secs(16 * 60)));
    }

    #[test]
    fn a_zero_or_excessive_idle_setting_is_refused() {
        for idle in [0, 241] {
            let settings = with_password("secret-123", idle);
            assert!(
                settings.validate().is_err(),
                "idle {idle} should be refused"
            );
        }
    }

    #[test]
    fn mutating_console_calls_are_refused_while_locked() {
        let (_dir, state) = state_with_password("secret-123", 15);
        assert!(require_unlocked(&state).is_err());
        state
            .auth
            .unlock(&state.settings.read().unwrap(), "secret-123")
            .unwrap();
        assert!(require_unlocked(&state).is_ok());
    }

    #[test]
    fn setting_the_first_password_needs_no_current_one() {
        let dir = tempfile::tempdir().unwrap();
        let state = crate::state::build(&dir.path().join("settings.json"));
        assert!(!status(&state).password_set);
        set_password(&state, None, "new-secret").unwrap();
        assert!(status(&state).password_set);
        assert!(status(&state).unlocked);
    }

    #[test]
    fn removing_the_password_requires_the_current_one() {
        let (_dir, state) = state_with_password("secret-123", 15);
        assert!(remove_password(&state, "wrong").is_err());
        assert!(state.settings.read().unwrap().auth.is_some());
        state
            .auth
            .unlock(&state.settings.read().unwrap(), "secret-123")
            .unwrap();
        remove_password(&state, "secret-123").unwrap();
        assert!(state.settings.read().unwrap().auth.is_none());
    }

    #[test]
    fn a_short_password_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let state = crate::state::build(&dir.path().join("settings.json"));
        assert!(set_password(&state, None, "12345").is_err());
    }
}
