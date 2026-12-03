//! Plain data types exchanged with [`crate::Store`].

use kotoscope_core::{Layer, ProjectId, Role};
use serde::{Deserialize, Serialize};

/// A registered data source (usually a repository or a document folder).
///
/// Timestamps are Unix epoch milliseconds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectRecord {
    /// Stable project id; also the scope of the project's dictionary layer.
    pub id: ProjectId,
    /// Human readable name.
    pub name: String,
    /// Absolute root path of the project on this machine (never exported).
    pub root: String,
    /// Optional job-role profile associated with the project.
    pub role: Option<Role>,
    /// Creation time (ms). Kept from the first insert on subsequent upserts.
    pub created_at: i64,
    /// Last update time (ms).
    pub updated_at: i64,
}

/// Where a stored entry came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    /// Produced by a dictionary generator via [`crate::Store::apply_generation`].
    Generated,
    /// Added by the user via [`crate::Store::add_user_entry`].
    User,
    /// Imported from a KotoScope JSONL file via [`crate::Store::import_jsonl`].
    Imported,
}

impl Origin {
    /// Stable string stored in the database.
    pub fn as_str(self) -> &'static str {
        match self {
            Origin::Generated => "generated",
            Origin::User => "user",
            Origin::Imported => "imported",
        }
    }

    /// Inverse of [`Origin::as_str`].
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "generated" => Some(Origin::Generated),
            "user" => Some(Origin::User),
            "imported" => Some(Origin::Imported),
            _ => None,
        }
    }
}

/// An input entry that [`crate::Store::apply_generation`] refused.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rejection {
    /// Index of the entry in the input slice.
    pub index: usize,
    /// Surface as given (not normalized), for diagnostics.
    pub surface: String,
    /// Human readable reason.
    pub reason: String,
}

/// Outcome of [`crate::Store::apply_generation`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GenerationReport {
    /// The layer that was regenerated.
    pub layer: Layer,
    /// Layer version after this generation.
    pub version: u64,
    /// Entries newly inserted.
    pub added: usize,
    /// Generated entries whose content changed.
    pub updated: usize,
    /// Generated entries no longer produced by the generator (deleted).
    pub removed: usize,
    /// Generated entries identical to the stored ones.
    pub unchanged: usize,
    /// Entries left untouched because the user added, corrected or disabled them
    /// (or they were imported).
    pub preserved: usize,
    /// Refused input entries, in input order.
    pub rejected: Vec<Rejection>,
}

/// One row of the generation history of a layer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GenerationRecord {
    /// Layer version produced by this generation.
    pub version: u64,
    /// Generator name given to [`crate::Store::apply_generation`].
    pub generator: String,
    /// See [`GenerationReport::added`].
    pub added: usize,
    /// See [`GenerationReport::updated`].
    pub updated: usize,
    /// See [`GenerationReport::removed`].
    pub removed: usize,
    /// See [`GenerationReport::unchanged`].
    pub unchanged: usize,
    /// See [`GenerationReport::preserved`].
    pub preserved: usize,
    /// Number of rejected input entries.
    pub rejected: usize,
    /// When the generation was applied (ms).
    pub created_at: i64,
}

/// Summary of one stored layer, from [`crate::Store::list_layers`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LayerSummary {
    /// The layer.
    pub layer: Layer,
    /// Number of stored entries (enabled or not).
    pub entries: usize,
    /// Number of enabled entries.
    pub enabled_entries: usize,
    /// Current version (0 if the layer was never versioned).
    pub version: u64,
    /// Last time the layer changed (ms), if known.
    pub updated_at: Option<i64>,
}

/// Which learned selections [`crate::Store::reset_learning`] deletes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResetScope {
    /// Every scope.
    All,
    /// Only selections made outside any project.
    Global,
    /// Only selections made in this project.
    Project(ProjectId),
}

/// Fingerprint of one source file, used for incremental scans.
///
/// Deliberately a plain struct so the indexer can convert its own type to/from it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FingerprintRecord {
    /// File size in bytes (must fit in `i64`).
    pub size: u64,
    /// Modification time, Unix epoch milliseconds.
    pub modified_unix_ms: i64,
    /// Content hash, lowercase hex SHA-256.
    pub sha256: String,
}

/// A JSONL line that [`crate::Store::import_jsonl`] refused.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LineRejection {
    /// 1-based line number in the input (the header is line 1).
    pub line: usize,
    /// Human readable reason.
    pub reason: String,
}

/// Outcome of [`crate::Store::import_jsonl`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportReport {
    /// Entries newly inserted.
    pub added: usize,
    /// Existing entries replaced with different content.
    pub updated: usize,
    /// Existing entries identical to the imported ones.
    pub unchanged: usize,
    /// Entries not imported because a user-owned entry exists for the same surface.
    pub skipped: usize,
    /// Refused lines.
    pub rejected: Vec<LineRejection>,
    /// `true` if nothing was written.
    pub dry_run: bool,
}
