fn main() {
    // The app manifest: every command the app registers (`generate_handler!` in lib.rs) gets an
    // `allow-<command>` permission, and with a manifest Tauri refuses any app command a window is
    // not granted. capabilities/default.json grants them to the `main` window alone;
    // scripts/capabilities.spec.mjs keeps the three lists in step (DESIGN-1.1 §10.9).
    let manifest = tauri_build::AppManifest::new().commands(&[
        "api_base",
        "startup_problem",
        "autostart_enabled",
        "open_external",
        "console_settings_get",
        "console_settings_put",
        "console_migration",
        "console_migration_ack",
        "console_backup",
        "console_restore",
        "console_reset",
        "api_restart",
        "app_info",
        "printer_create",
        "printer_update",
        "printer_remove",
        "printer_reinstate",
        "printer_check",
        "jobs_clear",
        "auth_status",
        "auth_unlock",
        "auth_lock",
        "auth_set_password",
        "auth_remove_password",
        "auth_set_idle",
        "diagnostics_export",
        "install_status",
        "install_apply",
        "install_remove",
        "update_check",
        "update_install",
        "update_release_url",
        "update_dismiss",
    ]);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest))
        .expect("failed to run tauri-build");
}
