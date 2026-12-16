//! The console's in-process data path.
//!
//! Settings, migration notices, backups and the port switch are app-local: they must keep working
//! when the HTTP API is exactly what failed. The print API stays on HTTP; these commands do not.

pub mod auth;
pub mod diagnostics;
pub mod install;
pub mod jobs;
pub mod printers;
pub mod settings;
