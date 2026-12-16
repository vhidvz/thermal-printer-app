//! Adding, changing and removing one printer, through Tauri. The id is assigned here, once.

use crate::checks::{check_connection, CheckResult};
use crate::console::settings::modify_settings;
use crate::printer_ids::{derive_id, normalize_label};
use crate::server::Shared;
use crate::settings::{NamedPrinter, PrintProfile, SettingsView};
use crate::transport::PrinterTarget;
use serde::{Deserialize, Serialize};
use tauri::State;

/// A printer to add: everything but its id, which [`create_printer`] derives from the label.
#[derive(Debug, Clone, Deserialize)]
pub struct PrinterDraft {
    pub label: String,
    #[serde(flatten)]
    pub target: PrinterTarget,
    pub print: PrintProfile,
    /// Prints go here when they name no printer. The first printer added becomes the default
    /// whatever this says.
    #[serde(default)]
    pub make_default: bool,
}

/// A change to one printer. It carries no id, and a body that tries to is refused: an id never
/// changes once given.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PrinterPatch {
    pub label: Option<String>,
    pub target: Option<PrinterTarget>,
    pub print: Option<PrintProfile>,
    /// `true` makes this printer the default; `false` changes nothing — a printer stops being the
    /// default when another one becomes it.
    pub make_default: Option<bool>,
}

/// What to check: a configured printer by its id, or a connection not saved yet.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum CheckRequest {
    Saved {
        printer: String,
    },
    /// Checked exactly as given — a serial draft's own speed and handshaking included.
    Draft {
        target: PrinterTarget,
    },
}

/// Opens the printer without printing. Allowed while the console is locked, as printing is.
pub async fn check(state: &Shared, req: CheckRequest) -> Result<CheckResult, String> {
    let target = match req {
        CheckRequest::Saved { printer } => {
            state
                .settings
                .read()
                .expect("settings lock")
                .resolve(Some(&printer))
                .map_err(|e| e.to_string())?
                .target
        }
        CheckRequest::Draft { target } => target,
    };
    Ok(check_connection(state, &target).await)
}

#[tauri::command]
pub async fn printer_check(
    state: State<'_, Shared>,
    req: CheckRequest,
) -> Result<CheckResult, String> {
    check(&state, req).await
}

/// What a removal took away, so the console can put it back exactly (Undo).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemovedPrinter {
    pub printer: NamedPrinter,
    pub position: usize,
    pub was_default: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Removal {
    pub settings: SettingsView,
    pub removed: RemovedPrinter,
}

fn unknown(id: &str) -> String {
    format!("there is no printer named \"{id}\"")
}

/// Adds a printer under an id derived from its label and unused by any other printer.
pub fn create_printer(state: &Shared, draft: PrinterDraft) -> Result<SettingsView, String> {
    modify_settings(state, |settings| {
        let taken = settings.printers.iter().map(|p| p.id.clone()).collect();
        let label = normalize_label(&draft.label);
        let id = derive_id(&label, &taken);
        if settings.printers.is_empty() || draft.make_default {
            settings.default_printer = Some(id.clone());
        }
        settings.printers.push(NamedPrinter {
            id,
            label,
            target: draft.target,
            print: Some(draft.print),
        });
        Ok(())
    })
    .map(|(view, ())| view)
}

/// Changes a printer's label, connection, print settings or default status; never its id.
pub fn update_printer(
    state: &Shared,
    id: &str,
    patch: PrinterPatch,
) -> Result<SettingsView, String> {
    modify_settings(state, |settings| {
        let printer = settings
            .printers
            .iter_mut()
            .find(|p| p.id == id)
            .ok_or_else(|| unknown(id))?;
        if let Some(label) = patch.label {
            printer.label = normalize_label(&label);
        }
        if let Some(target) = patch.target {
            printer.target = target;
        }
        if let Some(print) = patch.print {
            printer.print = Some(print);
        }
        if patch.make_default == Some(true) {
            settings.default_printer = Some(id.to_string());
        }
        Ok(())
    })
    .map(|(view, ())| view)
}

/// Removes a printer; when prints went to it by default, they go to the first remaining one.
pub fn remove_printer(state: &Shared, id: &str) -> Result<(SettingsView, RemovedPrinter), String> {
    modify_settings(state, |settings| {
        let position = settings
            .printers
            .iter()
            .position(|p| p.id == id)
            .ok_or_else(|| unknown(id))?;
        // The printer a print naming none went to: the default, or the first when none is set.
        let was_default = settings.resolve(None).is_ok_and(|p| p.id == id);
        let printer = settings.printers.remove(position);
        if was_default {
            settings.default_printer = settings.printers.first().map(|p| p.id.clone());
        }
        Ok(RemovedPrinter {
            printer,
            position,
            was_default,
        })
    })
}

/// Puts a removed printer back where it was, under its id, as the default if it was; refused
/// when another printer took that id meanwhile.
pub fn reinstate_printer(state: &Shared, removed: RemovedPrinter) -> Result<SettingsView, String> {
    modify_settings(state, |settings| {
        let id = removed.printer.id.clone();
        if settings.printers.iter().any(|p| p.id == id) {
            return Err(format!(
                "a printer named \"{id}\" was added since — the removed one cannot come back under that name"
            ));
        }
        let at = removed.position.min(settings.printers.len());
        settings.printers.insert(at, removed.printer);
        if removed.was_default {
            settings.default_printer = Some(id);
        }
        Ok(())
    })
    .map(|(view, ())| view)
}

#[tauri::command]
pub fn printer_create(
    state: State<'_, Shared>,
    draft: PrinterDraft,
) -> Result<SettingsView, String> {
    create_printer(state.inner(), draft)
}

#[tauri::command]
pub fn printer_update(
    state: State<'_, Shared>,
    id: String,
    patch: PrinterPatch,
) -> Result<SettingsView, String> {
    update_printer(state.inner(), &id, patch)
}

#[tauri::command]
pub fn printer_remove(state: State<'_, Shared>, id: String) -> Result<Removal, String> {
    remove_printer(state.inner(), &id).map(|(settings, removed)| Removal { settings, removed })
}

#[tauri::command]
pub fn printer_reinstate(
    state: State<'_, Shared>,
    removed: RemovedPrinter,
) -> Result<SettingsView, String> {
    reinstate_printer(state.inner(), removed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::escpos::Cut;
    use crate::raster::Mode;
    use crate::settings::{Auth, PrintProfile};
    use crate::transport::{FlowControl, PrinterTarget, TransportKind};

    fn state() -> (tempfile::TempDir, Shared) {
        let dir = tempfile::tempdir().unwrap();
        let state = crate::state::build(&dir.path().join("settings.json"));
        (dir, state)
    }

    fn profile(threshold: u8) -> PrintProfile {
        PrintProfile {
            mode: Mode::Text,
            threshold,
            cut: Cut::Partial,
            feed_lines: 4,
        }
    }

    fn target(width_dots: u32) -> PrinterTarget {
        PrinterTarget {
            kind: TransportKind::Sandbox,
            name: String::new(),
            width_dots,
            baud: None,
            flow: FlowControl::XonXoff,
        }
    }

    fn draft(label: &str) -> PrinterDraft {
        PrinterDraft {
            label: label.into(),
            target: target(576),
            print: profile(160),
            make_default: false,
        }
    }

    fn ids(view: &SettingsView) -> Vec<String> {
        view.printers.iter().map(|p| p.id.clone()).collect()
    }

    fn rename(label: &str) -> PrinterPatch {
        PrinterPatch {
            label: Some(label.into()),
            ..PrinterPatch::default()
        }
    }

    #[test]
    fn create_assigns_distinct_ids_to_equal_labels() {
        let (_dir, state) = state();
        create_printer(&state, draft("Kitchen")).unwrap();
        let view = create_printer(&state, draft("Kitchen")).unwrap();
        assert_eq!(ids(&view), ["kitchen", "kitchen-2"]);
        assert_eq!(view.printers[1].label, "Kitchen");
        assert_eq!(view.printers[1].print, Some(profile(160)));
        assert_eq!(ids(&state.store.load().settings.view()), ids(&view));
    }

    #[test]
    fn create_stores_the_label_with_persian_letters() {
        let (_dir, state) = state();
        let view = create_printer(&state, draft("چاپگر يك")).unwrap();
        assert_eq!(view.printers[0].label, "چاپگر یک");
        assert_eq!(view.printers[0].id, "printer-1");
    }

    #[test]
    fn the_first_printer_becomes_default_whatever_the_draft_says() {
        let (_dir, state) = state();
        let view = create_printer(&state, draft("Counter")).unwrap();
        assert_eq!(view.default_printer.as_deref(), Some("counter"));
        let view = create_printer(&state, draft("Kitchen")).unwrap();
        assert_eq!(view.default_printer.as_deref(), Some("counter"));
    }

    #[test]
    fn create_with_make_default_moves_the_default() {
        let (_dir, state) = state();
        create_printer(&state, draft("Counter")).unwrap();
        let view = create_printer(
            &state,
            PrinterDraft {
                make_default: true,
                ..draft("Kitchen")
            },
        )
        .unwrap();
        assert_eq!(view.default_printer.as_deref(), Some("kitchen"));
    }

    #[test]
    fn update_never_changes_an_id() {
        let (_dir, state) = state();
        create_printer(&state, draft("Counter")).unwrap();
        create_printer(&state, draft("Kitchen")).unwrap();
        let view = update_printer(
            &state,
            "kitchen",
            PrinterPatch {
                label: Some("Bar".into()),
                target: Some(target(384)),
                print: Some(profile(120)),
                make_default: Some(true),
            },
        )
        .unwrap();
        assert_eq!(ids(&view), ["counter", "kitchen"]);
        let kitchen = &view.printers[1];
        assert_eq!(
            (kitchen.label.as_str(), kitchen.target.width_dots),
            ("Bar", 384)
        );
        assert_eq!(kitchen.print, Some(profile(120)));
        assert_eq!(view.default_printer.as_deref(), Some("kitchen"));
        assert_eq!(ids(&state.store.load().settings.view()), ids(&view));
    }

    #[test]
    fn update_of_an_unknown_printer_is_refused() {
        let (_dir, state) = state();
        let err = update_printer(&state, "bar", rename("Bar")).unwrap_err();
        assert!(err.contains("bar"), "{err}");
    }

    #[test]
    fn a_patch_carrying_id_is_refused() {
        assert!(serde_json::from_str::<PrinterPatch>(r#"{ "id": "x", "label": "y" }"#).is_err());
        assert!(serde_json::from_str::<PrinterPatch>(r#"{ "label": "y" }"#).is_ok());
    }

    #[test]
    fn existing_ids_survive_load_update_and_restore() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(
            &path,
            r#"{ "schema_version": 1, "default_printer": "printer-7", "printers": [
                 { "id": "default", "kind": "sandbox", "name": "", "width_dots": 576 },
                 { "id": "printer-7", "kind": "sandbox", "name": "", "width_dots": 384 },
                 { "id": "front-desk", "kind": "sandbox", "name": "", "width_dots": 576 } ] }"#,
        )
        .unwrap();
        let state = crate::state::build(&path);
        let before = ["default", "printer-7", "front-desk"];
        assert_eq!(ids(&state.settings.read().unwrap().view()), before);
        for id in before {
            let view = update_printer(&state, id, rename("Renamed")).unwrap();
            assert_eq!(ids(&view), before);
        }
        let backup = crate::console::settings::backup(&state).unwrap();
        let view = crate::console::settings::restore(&state, &backup).unwrap();
        assert_eq!(ids(&view), before);
        assert_eq!(view.default_printer.as_deref(), Some("printer-7"));
        assert_eq!(ids(&state.store.load().settings.view()), before);
    }

    #[test]
    fn remove_moves_the_default_to_the_first_remaining() {
        let (_dir, state) = state();
        for label in ["Counter", "Kitchen", "Bar"] {
            create_printer(&state, draft(label)).unwrap();
        }
        update_printer(
            &state,
            "bar",
            PrinterPatch {
                make_default: Some(true),
                ..PrinterPatch::default()
            },
        )
        .unwrap();
        let (view, removed) = remove_printer(&state, "bar").unwrap();
        assert_eq!(ids(&view), ["counter", "kitchen"]);
        assert_eq!(view.default_printer.as_deref(), Some("counter"));
        assert_eq!((removed.position, removed.was_default), (2, true));
        assert_eq!(removed.printer.id, "bar");
    }

    #[test]
    fn reinstate_restores_id_position_and_default() {
        let (_dir, state) = state();
        for label in ["Counter", "Kitchen", "Bar"] {
            create_printer(&state, draft(label)).unwrap();
        }
        let before = update_printer(
            &state,
            "kitchen",
            PrinterPatch {
                label: Some("Kitchen 58".into()),
                print: Some(profile(120)),
                make_default: Some(true),
                ..PrinterPatch::default()
            },
        )
        .unwrap();
        let (_, removed) = remove_printer(&state, "kitchen").unwrap();
        let view = reinstate_printer(&state, removed).unwrap();
        assert_eq!(view.printers, before.printers);
        assert_eq!(view.default_printer.as_deref(), Some("kitchen"));
        assert_eq!(state.store.load().settings.printers, before.printers);
    }

    #[test]
    fn reinstate_refuses_when_the_id_was_taken_meanwhile() {
        let (_dir, state) = state();
        create_printer(&state, draft("Kitchen")).unwrap();
        let (_, removed) = remove_printer(&state, "kitchen").unwrap();
        create_printer(&state, draft("Kitchen")).unwrap();
        let err = reinstate_printer(&state, removed).unwrap_err();
        assert!(err.contains("kitchen"), "{err}");
        assert_eq!(ids(&state.settings.read().unwrap().view()), ["kitchen"]);
    }

    #[test]
    fn printer_commands_refuse_while_locked() {
        let (dir, state) = state();
        create_printer(&state, draft("Counter")).unwrap();
        state.settings.write().unwrap().auth = Some(Auth {
            hash: "$argon2id$test".into(),
            idle_minutes: 15,
        });
        let file = dir.path().join("settings.json");
        let before = std::fs::read(&file).unwrap();
        let removed = RemovedPrinter {
            printer: state.settings.read().unwrap().printers[0].clone(),
            position: 0,
            was_default: true,
        };
        let refusals = [
            create_printer(&state, draft("Kitchen")).unwrap_err(),
            update_printer(&state, "counter", rename("Bar")).unwrap_err(),
            remove_printer(&state, "counter").map(|_| ()).unwrap_err(),
            reinstate_printer(&state, removed).unwrap_err(),
        ];
        for err in refusals {
            assert!(err.contains("locked"), "{err}");
        }
        assert_eq!(std::fs::read(&file).unwrap(), before);
        assert_eq!(ids(&state.settings.read().unwrap().view()), ["counter"]);
    }

    #[test]
    fn a_change_to_the_default_printer_mirrors_into_the_global_fields() {
        let (_dir, state) = state();
        create_printer(&state, draft("Counter")).unwrap();
        create_printer(&state, draft("Kitchen")).unwrap();
        let view = update_printer(
            &state,
            "counter",
            PrinterPatch {
                print: Some(profile(130)),
                ..PrinterPatch::default()
            },
        )
        .unwrap();
        assert_eq!(view.threshold, 130);
        assert_eq!(state.settings.read().unwrap().threshold, 130);
        let view = update_printer(
            &state,
            "kitchen",
            PrinterPatch {
                print: Some(profile(90)),
                ..PrinterPatch::default()
            },
        )
        .unwrap();
        assert_eq!(view.threshold, 130, "kitchen is not the default");
    }

    #[test]
    fn a_failed_save_changes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        // A file where the settings folder should be: every write fails.
        let blocker = dir.path().join("blocker");
        std::fs::write(&blocker, "").unwrap();
        let state = crate::state::build(&blocker.join("settings.json"));
        let err = create_printer(&state, draft("Counter")).unwrap_err();
        assert!(state.settings.read().unwrap().printers.is_empty(), "{err}");
    }

    #[test]
    fn a_change_that_fails_validation_changes_nothing() {
        let (_dir, state) = state();
        create_printer(&state, draft("Counter")).unwrap();
        let err = update_printer(
            &state,
            "counter",
            PrinterPatch {
                target: Some(target(4)),
                ..PrinterPatch::default()
            },
        )
        .unwrap_err();
        assert!(err.contains("width"), "{err}");
        assert_eq!(
            state.settings.read().unwrap().printers[0].target.width_dots,
            576
        );
    }

    #[test]
    fn a_check_request_names_a_saved_printer_or_carries_a_draft() {
        let saved: CheckRequest =
            serde_json::from_value(serde_json::json!({ "printer": "counter" })).unwrap();
        assert!(matches!(saved, CheckRequest::Saved { ref printer } if printer == "counter"));
        let draft: CheckRequest = serde_json::from_value(serde_json::json!({
            "target": { "kind": "serial", "name": "/dev/ttyUSB0", "width_dots": 576, "baud": 19200, "flow": "rts-cts" }
        }))
        .unwrap();
        assert!(
            matches!(draft, CheckRequest::Draft { ref target } if target.baud == Some(19200) && target.flow == FlowControl::RtsCts)
        );
    }

    #[tokio::test]
    async fn checking_a_printer_that_is_not_configured_is_an_error() {
        let (_dir, state) = state();
        let err = check(
            &state,
            CheckRequest::Saved {
                printer: "nope".into(),
            },
        )
        .await
        .unwrap_err();
        assert!(err.contains("nope"), "{err}");
    }

    #[tokio::test]
    async fn a_saved_printer_is_checked_on_its_configured_connection() {
        let (dir, state) = state();
        let mut counter = draft("Counter");
        counter.target = PrinterTarget {
            kind: TransportKind::Sandbox,
            name: dir.path().join("out").display().to_string(),
            ..target(576)
        };
        create_printer(&state, counter).unwrap();
        let result = check(
            &state,
            CheckRequest::Saved {
                printer: "counter".into(),
            },
        )
        .await
        .unwrap();
        assert!(result.reachable, "{result:?}");
    }

    #[tokio::test]
    async fn a_check_stays_available_while_locked() {
        // 1.0 rule: printing, test pages and checks work while the console is locked.
        let (_dir, state) = state();
        state.settings.write().unwrap().auth = Some(Auth {
            hash: crate::auth::hash_password("secret-123").unwrap(),
            idle_minutes: 15,
        });
        let result = check(
            &state,
            CheckRequest::Draft {
                target: PrinterTarget {
                    kind: TransportKind::Network,
                    name: "127.0.0.1:1".into(),
                    ..target(576)
                },
            },
        )
        .await
        .unwrap();
        assert!(!result.reachable);
    }
}
