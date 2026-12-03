// The app's own commands are declared here so that tauri-build generates one permission per
// command (`allow-<command>`). The capability in capabilities/default.json then grants exactly
// these, and a command that is not listed here cannot be invoked from the webview.
const COMMANDS: &[&str] = &[
    "cli_info",
    "init_data",
    "doctor",
    "context_status",
    "list_projects",
    "scan_project",
    "activate_project",
    "deactivate_project",
    "remove_project",
    "list_layers",
    "list_entries",
    "search_entries",
    "set_entry_enabled",
    "add_entry",
    "correct_reading",
    "export_dictionary",
    "validate_dictionary",
    "reset_learning",
    "purge_preview",
    "purge_data",
];

fn main() {
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(COMMANDS)),
    )
    .expect("failed to run tauri-build");
}
