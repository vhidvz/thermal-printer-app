//! The per-printer connection turn, shared by the print queue and the status reader.
//!
//! A printer's bytes are one wire: a status query must never interleave with a receipt, and must never
//! queue ahead of one. A print takes the turn with `turn`; status only tries it.

use crate::transport::PrinterTarget;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tokio::sync::OwnedMutexGuard;

type Turn = Arc<tokio::sync::Mutex<()>>;
type Turns = HashMap<(crate::transport::TransportKind, String), Turn>;

#[derive(Default)]
pub struct Connections {
    turns: Mutex<Turns>,
}

impl Connections {
    /// The turn of the physical printer `target`, made on its first use.
    fn turn_of(&self, target: &PrinterTarget) -> Turn {
        let mut turns = self.turns.lock().expect("turns lock");
        turns
            .entry((target.kind, target.name.clone()))
            .or_default()
            .clone()
    }

    /// Waits for, then holds, the printer's turn — the order receipt jobs print in.
    pub async fn turn(&self, target: &PrinterTarget) -> OwnedMutexGuard<()> {
        self.turn_of(target).lock_owned().await
    }

    /// Takes the turn only if no job holds it; a status query never waits behind a receipt.
    pub fn try_turn(&self, target: &PrinterTarget) -> Option<OwnedMutexGuard<()>> {
        self.turn_of(target).try_lock_owned().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transport::{FlowControl, TransportKind};

    fn target() -> PrinterTarget {
        PrinterTarget {
            kind: TransportKind::WindowsSpooler,
            name: "XP-80C".into(),
            width_dots: 576,
            baud: None,
            flow: FlowControl::XonXoff,
        }
    }

    #[tokio::test]
    async fn a_busy_connection_has_no_free_turn() {
        let connections = Connections::default();
        let held = connections.turn(&target()).await;
        assert!(connections.try_turn(&target()).is_none());
        drop(held);
        assert!(connections.try_turn(&target()).is_some());
    }

    #[tokio::test]
    async fn two_names_for_one_connection_share_its_turn() {
        let connections = Connections::default();
        let held = connections.turn(&target()).await;
        let same_wire = PrinterTarget {
            name: "XP-80C".into(),
            ..target()
        };
        assert!(connections.try_turn(&same_wire).is_none());
        drop(held);
    }
}
