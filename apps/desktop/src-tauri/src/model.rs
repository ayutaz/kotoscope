//! Shapes of the CLI's `--json` output (`data` of `{"ok":true,"data":...}`), re-serialized to the
//! webview with the same snake_case field names.
//!
//! Source of truth: the `Serialize` structs / `json!` values in
//! `crates/kotoscope-cli/src/commands/*.rs`. Recorded outputs are in `tests/fixtures/`.
//! Unknown fields are ignored so that a newer CLI that adds fields still works.

use serde::{Deserialize, Deserializer, Serialize};

/// Where the `kotoscope` executable was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CliSource {
    /// Bundled next to the app executable.
    Sidecar,
    /// Found on PATH.
    Path,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CliInfo {
    pub path: String,
    pub source: CliSource,
}

/// `kotoscope init`
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InitResult {
    pub data_dir: String,
    pub created: bool,
    pub dry_run: bool,
    pub config: String,
    pub database: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckStatus {
    Ok,
    Warn,
    Fail,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DoctorCheck {
    pub name: String,
    pub status: CheckStatus,
    pub detail: String,
}

/// `kotoscope doctor` (exit code 1 when a check failed; the report is still `ok: true`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DoctorReport {
    pub checks: Vec<DoctorCheck>,
    pub failed: usize,
}

/// `kotoscope context status`
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContextStatus {
    pub project: Option<String>,
    pub source: Option<String>,
    pub app: Option<String>,
    pub agent: Option<String>,
    pub role: Option<String>,
    pub layers: Vec<String>,
}

/// One element of `kotoscope context list`
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Project {
    pub id: String,
    pub name: String,
    pub root: String,
    pub role: Option<String>,
    pub entries: usize,
    pub active: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Timings {
    pub scan_ms: u64,
    pub extract_ms: u64,
    pub reading_ms: u64,
    pub store_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TopTerm {
    pub surface: String,
    pub readings: Vec<String>,
    pub kind: String,
    pub score: f64,
}

/// `kotoscope scan`
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScanResult {
    pub project: String,
    pub root: String,
    pub dry_run: bool,
    pub regenerated: bool,
    pub files_indexed: usize,
    pub files_skipped: usize,
    pub documents: usize,
    pub terms: usize,
    pub entries: usize,
    pub unreadable: usize,
    pub added: usize,
    pub updated: usize,
    pub removed: usize,
    pub unchanged: usize,
    pub preserved_user_edits: usize,
    pub layer_version: Option<u64>,
    pub timings: Option<Timings>,
    pub total_ms: u64,
    pub top: Vec<TopTerm>,
}

/// `kotoscope context activate|deactivate`
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActiveChange {
    pub project: Option<String>,
    pub changed: bool,
}

/// `kotoscope context remove`
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoveResult {
    pub project: String,
    pub root: String,
    pub dry_run: bool,
}

/// One element of `kotoscope dictionary list` (without `--layer`). The CLI serializes the layer
/// as `{"kind":"project","scope":"demo"}`; the webview gets the CLI's text form `project:demo`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LayerSummary {
    #[serde(deserialize_with = "layer_name")]
    pub layer: String,
    pub entries: usize,
    pub enabled_entries: usize,
    pub version: u64,
    pub updated_at: Option<i64>,
}

/// Accept a layer either as text (`"user"`, `"project:demo"`) or as `{kind, scope}`.
fn layer_name<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    use serde::de::Error;

    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Repr {
        Text(String),
        Parts { kind: String, scope: Option<String> },
    }

    let (kind, scope) = match Repr::deserialize(d)? {
        Repr::Text(s) if !s.is_empty() => return Ok(s),
        Repr::Text(_) => return Err(D::Error::custom("empty layer name")),
        Repr::Parts { kind, scope } => (kind, scope),
    };
    if kind.is_empty() {
        return Err(D::Error::custom("layer without kind"));
    }
    Ok(match scope {
        Some(scope) => format!("{kind}:{scope}"),
        None => kind,
    })
}

/// One dictionary entry (`dictionary list --layer`, `search`, `add`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub surface: String,
    pub readings: Vec<String>,
    pub kind: String,
    pub layer: String,
    pub weight: f64,
    pub enabled: bool,
}

/// `kotoscope dictionary enable|disable`
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToggleResult {
    pub surface: String,
    pub reading: String,
    pub layer: String,
    pub enabled: bool,
    pub dry_run: bool,
}

/// `kotoscope dictionary correct`
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CorrectResult {
    pub surface: String,
    pub old: String,
    pub new: String,
    pub layer: String,
    pub dry_run: bool,
}

/// `kotoscope dictionary export --output`
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportResult {
    pub format: String,
    pub written: usize,
    pub skipped: usize,
    pub output: Option<String>,
    pub dry_run: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValidationIssue {
    pub line: Option<usize>,
    pub code: String,
    pub message: String,
}

/// `kotoscope dictionary validate` (a file with errors is an `ok:false` `parse` error instead).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Validation {
    pub format: String,
    pub entries: usize,
    pub valid: bool,
    pub warnings: Vec<ValidationIssue>,
}

/// Export followed by validation of the written file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportOutcome {
    pub export: ExportResult,
    pub validation: Validation,
}

/// `kotoscope learning reset`
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LearningReset {
    pub project: Option<String>,
    pub removed: usize,
    pub dry_run: bool,
}

/// `kotoscope purge`
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PurgeResult {
    pub dry_run: bool,
    pub removed: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn summary(layer: serde_json::Value) -> Result<LayerSummary, serde_json::Error> {
        serde_json::from_value(json!({
            "layer": layer, "entries": 3, "enabled_entries": 2, "version": 1, "updated_at": null
        }))
    }

    #[test]
    fn layer_object_becomes_cli_text() {
        assert_eq!(
            summary(json!({"kind":"project","scope":"demo"}))
                .unwrap()
                .layer,
            "project:demo"
        );
        assert_eq!(
            summary(json!({"kind":"role","scope":"engineer"}))
                .unwrap()
                .layer,
            "role:engineer"
        );
        assert_eq!(
            summary(json!({"kind":"user","scope":null})).unwrap().layer,
            "user"
        );
        assert_eq!(summary(json!({"kind":"global"})).unwrap().layer, "global");
    }

    #[test]
    fn layer_text_is_kept() {
        assert_eq!(
            summary(json!("project:demo")).unwrap().layer,
            "project:demo"
        );
        assert_eq!(summary(json!("user")).unwrap().layer, "user");
    }

    #[test]
    fn malformed_layer_is_an_error() {
        assert!(summary(json!(42)).is_err());
        assert!(summary(json!({"scope":"demo"})).is_err());
        assert!(summary(json!({"kind":"","scope":"demo"})).is_err());
        assert!(summary(json!("")).is_err());
    }

    #[test]
    fn layer_is_serialized_as_text() {
        let s = summary(json!({"kind":"project","scope":"demo"})).unwrap();
        assert_eq!(
            serde_json::to_value(&s).unwrap()["layer"],
            json!("project:demo")
        );
    }
}
