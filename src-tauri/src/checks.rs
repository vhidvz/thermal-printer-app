//! The connection check: open a printer without printing, to answer "is this the right address?".
//! The console-only HTTP route and the app's `printer_check` command both run it.

use crate::server::Shared;
use crate::transport::PrinterTarget;
use serde::Serialize;
use utoipa::ToSchema;

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct CheckResult {
    pub reachable: bool,
    pub status: crate::status::PrinterStatus,
    pub detail: Option<String>,
}

/// Opens `target` as a print would, through the queue's opener, and asks how it is. The printer's
/// wire is one: the check takes the printer's turn, so its status query never lands inside a
/// receipt's raster.
pub async fn check_connection(state: &Shared, target: &PrinterTarget) -> CheckResult {
    let unknown = |detail: String| CheckResult {
        reachable: false,
        status: crate::status::PrinterStatus::Unknown,
        detail: Some(detail),
    };
    let _turn = state.jobs.connections().turn(target).await;
    match state.jobs.open(target) {
        Ok(transport) => match transport.status().await {
            Ok(status) => CheckResult {
                reachable: true,
                status,
                detail: None,
            },
            Err(e) => unknown(e.to_string()),
        },
        Err(e) => unknown(e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transport::{FlowControl, TransportError, TransportKind};
    use std::sync::{Arc, Mutex};

    #[tokio::test]
    async fn check_connection_uses_the_drafts_serial_speed() {
        let dir = tempfile::tempdir().unwrap();
        let opened: Arc<Mutex<Vec<PrinterTarget>>> = Arc::default();
        let record = opened.clone();
        let state = crate::state::build_with_opener(
            &dir.path().join("settings.json"),
            Arc::new(move |target| {
                record.lock().unwrap().push(target.clone());
                Err(TransportError::Failed("no device in a test".into()))
            }),
        );
        let draft = PrinterTarget {
            kind: TransportKind::Serial,
            name: "/dev/ttyUSB0".into(),
            width_dots: 576,
            baud: Some(19200),
            flow: FlowControl::RtsCts,
        };
        let result = check_connection(&state, &draft).await;
        assert!(!result.reachable);
        assert_eq!(
            result.detail.as_deref(),
            Some("no device in a test"),
            "{result:?}"
        );
        assert_eq!(opened.lock().unwrap().as_slice(), &[draft]);
    }

    #[tokio::test]
    async fn a_check_waits_for_the_printers_turn() {
        let dir = tempfile::tempdir().unwrap();
        let state = crate::state::build(&dir.path().join("settings.json"));
        let target = PrinterTarget {
            kind: TransportKind::Network,
            name: "127.0.0.1:1".into(),
            width_dots: 576,
            baud: None,
            flow: FlowControl::XonXoff,
        };
        let held = state.jobs.connections().turn(&target).await;
        let check = check_connection(&state, &target);
        let waited = tokio::time::timeout(std::time::Duration::from_millis(80), check).await;
        assert!(
            waited.is_err(),
            "the check ran while a receipt held the printer"
        );
        drop(held);
    }
}
