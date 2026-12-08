//! A printer's real state, read with ESC/POS `DLE EOT`, cached briefly, and never guessed.
//!
//! Only a connection that can talk back reports state: network and serial. A spooler or a CUPS queue
//! accepted the bytes and knows nothing more, so it reports `UNKNOWN` — never `READY`.

use crate::transport::TransportKind;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// How long a printer has to answer a status query before it counts as not answering.
pub const STATUS_TIMEOUT: Duration = Duration::from_millis(700);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "kebab-case")]
pub enum PrinterStatus {
    Ready,
    PaperOut,
    CoverOpen,
    Offline,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reading {
    pub status: PrinterStatus,
    pub at: DateTime<Utc>,
    pub detail: Option<String>,
}

impl Reading {
    pub fn unknown(detail: impl Into<String>) -> Self {
        Reading {
            status: PrinterStatus::Unknown,
            at: Utc::now(),
            detail: Some(detail.into()),
        }
    }
}

/// Whether this connection can answer a status query at all.
pub fn supports_status(kind: TransportKind) -> bool {
    matches!(kind, TransportKind::Network | TransportKind::Serial)
}

/// The `DLE EOT n` query: printer status (n=1), offline cause (n=2), paper sensor (n=4).
pub fn query(n: u8) -> [u8; 3] {
    [0x10, 0x04, n]
}

/// Offline-cause byte: bit 3 paper end, bit 1 cover open, bit 4 error. A drawer-only byte is ready;
/// any bit this table does not know is unknown, never ready.
pub fn from_offline_cause(byte: u8) -> PrinterStatus {
    if byte & 0x08 != 0 {
        PrinterStatus::PaperOut
    } else if byte & 0x02 != 0 {
        PrinterStatus::CoverOpen
    } else if byte & 0x10 != 0 {
        PrinterStatus::Offline
    } else if byte & !0x01 == 0 {
        PrinterStatus::Ready
    } else {
        PrinterStatus::Unknown
    }
}

/// Paper-sensor byte: bit 5 paper end; bit 6 near end still prints.
pub fn from_paper_sensor(byte: u8) -> PrinterStatus {
    if byte & 0x20 != 0 {
        PrinterStatus::PaperOut
    } else {
        PrinterStatus::Ready
    }
}

/// Printer-status byte: bit 3 offline.
pub fn from_printer_status(byte: u8) -> PrinterStatus {
    if byte & 0x08 != 0 {
        PrinterStatus::Offline
    } else {
        PrinterStatus::Ready
    }
}

/// The last reading per printer, fresh for a short while.
pub struct StatusCache {
    ttl: Duration,
    readings: Mutex<HashMap<String, (Instant, Reading)>>,
}

impl StatusCache {
    pub fn new(ttl: Duration) -> Self {
        StatusCache {
            ttl,
            readings: Mutex::new(HashMap::new()),
        }
    }

    pub fn get(&self, printer: &str) -> Option<Reading> {
        let readings = self.readings.lock().expect("status cache lock");
        readings
            .get(printer)
            .filter(|(at, _)| at.elapsed() < self.ttl)
            .map(|(_, reading)| reading.clone())
    }

    /// The last reading even if it has expired — what a busy printer answers instead of waiting.
    pub fn get_stale(&self, printer: &str) -> Option<Reading> {
        self.readings
            .lock()
            .expect("status cache lock")
            .get(printer)
            .map(|(_, reading)| reading.clone())
    }

    pub fn put(&self, printer: &str, reading: Reading) {
        self.readings
            .lock()
            .expect("status cache lock")
            .insert(printer.to_string(), (Instant::now(), reading));
    }
}

/// Asks one configured printer how it is; a connection that cannot answer is `UNKNOWN`.
pub async fn read(target: &crate::transport::PrinterTarget) -> Reading {
    if !supports_status(target.kind) {
        return Reading::unknown("this connection cannot report its state");
    }
    match crate::transport::open(target, Path::new(".")) {
        Ok(transport) => match transport.status().await {
            Ok(status) => Reading {
                status,
                at: Utc::now(),
                detail: None,
            },
            Err(e) => Reading::unknown(e.to_string()),
        },
        Err(e) => Reading::unknown(e.to_string()),
    }
}

/// A printer's reading, from the cache or freshly read. A print holding the connection means the
/// stale value, never a wait: a receipt is more important than a status line.
pub async fn reading_for(
    state: &crate::server::Shared,
    printer: &crate::settings::NamedPrinter,
) -> (Reading, bool) {
    if let Some(reading) = state.statuses.get(&printer.id) {
        return (reading, false);
    }
    let Some(_turn) = state.jobs.connections().try_turn(&printer.target) else {
        return (
            state
                .statuses
                .get_stale(&printer.id)
                .unwrap_or_else(|| Reading::unknown("a print is using this printer")),
            true,
        );
    };
    let reading = read(&printer.target).await;
    state.statuses.put(&printer.id, reading.clone());
    (reading, false)
}

/// Refreshes the default printer's state every 30 s in the background; a printing printer is skipped.
pub fn spawn_poller(state: crate::server::Shared) {
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(30)).await;
            let default = state
                .settings
                .read()
                .expect("settings lock")
                .resolve(None)
                .ok();
            if let Some(printer) = default {
                let _ = reading_for(&state, &printer).await;
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paper_end_cover_open_and_offline_map_from_the_status_bytes() {
        assert_eq!(from_offline_cause(0x08), PrinterStatus::PaperOut);
        assert_eq!(from_offline_cause(0x02), PrinterStatus::CoverOpen);
        assert_eq!(from_offline_cause(0x10), PrinterStatus::Offline);
        assert_eq!(from_offline_cause(0x00), PrinterStatus::Ready);
        assert_eq!(from_paper_sensor(0x20), PrinterStatus::PaperOut);
        assert_eq!(from_paper_sensor(0x00), PrinterStatus::Ready);
        assert_eq!(from_paper_sensor(0x40), PrinterStatus::Ready);
        assert_eq!(from_printer_status(0x08), PrinterStatus::Offline);
        assert_eq!(from_printer_status(0x00), PrinterStatus::Ready);
    }

    #[test]
    fn a_status_byte_with_no_known_bit_is_unknown_never_ready() {
        assert_eq!(from_offline_cause(0x80), PrinterStatus::Unknown);
        assert_eq!(from_offline_cause(0x20), PrinterStatus::Unknown);
    }

    #[test]
    fn only_a_connection_that_talks_back_reports_state() {
        assert!(supports_status(TransportKind::Network));
        assert!(supports_status(TransportKind::Serial));
        for kind in [
            TransportKind::WindowsSpooler,
            TransportKind::CupsRaw,
            TransportKind::Device,
            TransportKind::Sandbox,
        ] {
            assert!(!supports_status(kind), "{kind:?}");
        }
    }

    #[test]
    fn the_status_cache_expires() {
        let cache = StatusCache::new(Duration::from_millis(10));
        cache.put(
            "counter",
            Reading {
                status: PrinterStatus::Ready,
                at: Utc::now(),
                detail: None,
            },
        );
        assert!(cache.get("counter").is_some());
        std::thread::sleep(Duration::from_millis(25));
        assert!(cache.get("counter").is_none());
        assert!(cache.get_stale("counter").is_some());
    }
}
