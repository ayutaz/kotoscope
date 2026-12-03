//! KotoScope settings app (Tauri v2).
//!
//! Every feature is a typed Tauri command that runs the local `kotoscope` CLI with `--json`
//! (see [`backend::Backend`]). The webview cannot pass arbitrary arguments: each command
//! validates its inputs and builds a fixed argument vector ([`args`]). The CLI is run directly
//! (no shell) on a blocking worker thread so the UI never waits on it.

pub mod args;
pub mod backend;
pub mod error;
pub mod locate;
pub mod model;
pub mod runner;

use backend::Backend;
use error::{ErrorKind, GuiError};
use model::*;
use runner::SystemRunner;
use std::sync::Arc;
use tauri::State;

type AppBackend = Arc<Backend<SystemRunner>>;

/// Run `f` on Tauri's blocking thread pool.
async fn blocking<T, F>(backend: &State<'_, AppBackend>, f: F) -> Result<T, GuiError>
where
    T: Send + 'static,
    F: FnOnce(&Backend<SystemRunner>) -> Result<T, GuiError> + Send + 'static,
{
    let b = Arc::clone(backend.inner());
    tauri::async_runtime::spawn_blocking(move || f(&b))
        .await
        .map_err(|e| GuiError::new(ErrorKind::Internal, format!("background task failed: {e}")))?
}

#[tauri::command]
fn cli_info() -> Result<CliInfo, GuiError> {
    let exe_dir = SystemRunner::from_current_exe().exe_dir;
    let path_var = std::env::var_os("PATH");
    let (path, source) = locate::locate_cli(exe_dir.as_deref(), path_var.as_deref())?;
    Ok(CliInfo {
        path: path.display().to_string(),
        source,
    })
}

#[tauri::command]
async fn init_data(backend: State<'_, AppBackend>) -> Result<InitResult, GuiError> {
    blocking(&backend, |b| b.init_data()).await
}

#[tauri::command]
async fn doctor(backend: State<'_, AppBackend>) -> Result<DoctorReport, GuiError> {
    blocking(&backend, |b| b.doctor()).await
}

#[tauri::command]
async fn context_status(backend: State<'_, AppBackend>) -> Result<ContextStatus, GuiError> {
    blocking(&backend, |b| b.context_status()).await
}

#[tauri::command]
async fn list_projects(backend: State<'_, AppBackend>) -> Result<Vec<Project>, GuiError> {
    blocking(&backend, |b| b.list_projects()).await
}

#[tauri::command]
async fn scan_project(
    backend: State<'_, AppBackend>,
    path: String,
    id: Option<String>,
    dry_run: bool,
    activate: bool,
) -> Result<ScanResult, GuiError> {
    blocking(&backend, move |b| {
        b.scan_project(&path, id.as_deref(), dry_run, activate)
    })
    .await
}

#[tauri::command]
async fn activate_project(
    backend: State<'_, AppBackend>,
    id: String,
) -> Result<ActiveChange, GuiError> {
    blocking(&backend, move |b| b.activate_project(&id)).await
}

#[tauri::command]
async fn deactivate_project(backend: State<'_, AppBackend>) -> Result<ActiveChange, GuiError> {
    blocking(&backend, |b| b.deactivate_project()).await
}

#[tauri::command]
async fn remove_project(
    backend: State<'_, AppBackend>,
    id: String,
    dry_run: bool,
) -> Result<RemoveResult, GuiError> {
    blocking(&backend, move |b| b.remove_project(&id, dry_run)).await
}

#[tauri::command]
async fn list_layers(backend: State<'_, AppBackend>) -> Result<Vec<LayerSummary>, GuiError> {
    blocking(&backend, |b| b.list_layers()).await
}

#[tauri::command]
async fn list_entries(
    backend: State<'_, AppBackend>,
    layer: String,
    limit: usize,
) -> Result<Vec<Entry>, GuiError> {
    blocking(&backend, move |b| b.list_entries(&layer, limit)).await
}

#[tauri::command]
async fn search_entries(
    backend: State<'_, AppBackend>,
    query: String,
    layer: Option<String>,
    limit: usize,
) -> Result<Vec<Entry>, GuiError> {
    blocking(&backend, move |b| {
        b.search_entries(&query, layer.as_deref(), limit)
    })
    .await
}

#[tauri::command]
async fn set_entry_enabled(
    backend: State<'_, AppBackend>,
    surface: String,
    reading: String,
    layer: String,
    enabled: bool,
) -> Result<ToggleResult, GuiError> {
    blocking(&backend, move |b| {
        b.set_entry_enabled(&surface, &reading, &layer, enabled)
    })
    .await
}

#[tauri::command]
async fn add_entry(
    backend: State<'_, AppBackend>,
    surface: String,
    reading: String,
    kind: String,
    layer: Option<String>,
) -> Result<Entry, GuiError> {
    blocking(&backend, move |b| {
        b.add_entry(&surface, &reading, &kind, layer.as_deref())
    })
    .await
}

#[tauri::command]
async fn correct_reading(
    backend: State<'_, AppBackend>,
    surface: String,
    old_reading: String,
    new_reading: String,
    layer: String,
) -> Result<CorrectResult, GuiError> {
    blocking(&backend, move |b| {
        b.correct_reading(&surface, &old_reading, &new_reading, &layer)
    })
    .await
}

#[tauri::command]
async fn export_dictionary(
    backend: State<'_, AppBackend>,
    format: String,
    output: String,
    layers: Vec<String>,
) -> Result<ExportOutcome, GuiError> {
    blocking(&backend, move |b| {
        b.export_dictionary(&format, &output, &layers)
    })
    .await
}

#[tauri::command]
async fn validate_dictionary(
    backend: State<'_, AppBackend>,
    format: String,
    file: String,
) -> Result<Validation, GuiError> {
    blocking(&backend, move |b| b.validate_dictionary(&format, &file)).await
}

#[tauri::command]
async fn reset_learning(
    backend: State<'_, AppBackend>,
    project: Option<String>,
) -> Result<LearningReset, GuiError> {
    blocking(&backend, move |b| b.reset_learning(project.as_deref())).await
}

#[tauri::command]
async fn purge_preview(backend: State<'_, AppBackend>) -> Result<PurgeResult, GuiError> {
    blocking(&backend, |b| b.purge_preview()).await
}

#[tauri::command]
async fn purge_data(
    backend: State<'_, AppBackend>,
    confirm: bool,
) -> Result<PurgeResult, GuiError> {
    blocking(&backend, move |b| b.purge_data(confirm)).await
}

/// Start the app.
pub fn run() {
    let backend: AppBackend = Arc::new(Backend::new(SystemRunner::from_current_exe()));
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(backend)
        .invoke_handler(tauri::generate_handler![
            cli_info,
            init_data,
            doctor,
            context_status,
            list_projects,
            scan_project,
            activate_project,
            deactivate_project,
            remove_project,
            list_layers,
            list_entries,
            search_entries,
            set_entry_enabled,
            add_entry,
            correct_reading,
            export_dictionary,
            validate_dictionary,
            reset_learning,
            purge_preview,
            purge_data,
        ])
        .run(tauri::generate_context!())
        .unwrap_or_else(|e| {
            eprintln!("error: KotoScope Settings failed to start: {e}");
            std::process::exit(1);
        });
}
