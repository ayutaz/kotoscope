//! File-system and git indexer for KotoScope: turns registered sources into documents.
//!
//! The indexer walks one registered source (a local directory or a git work tree) and
//! converts what it finds into [`kotoscope_core::Document`]s. Term extraction happens
//! elsewhere (`kotoscope-context`); this crate is only responsible for reading files
//! **safely** and **within limits**, and for labelling each document with the right
//! [`DocKind`].
//!
//! Safety rules (see `docs/architecture/threat-model.md`):
//! - Secret-bearing paths ([`kotoscope_security::is_secret_path`]) are never opened.
//! - Symbolic links are not followed by default; when they are, targets outside the
//!   root are rejected.
//! - File size, total bytes, file count, depth and decompressed size are bounded by
//!   [`ScanPolicy`].
//! - Credential-like tokens are redacted from document text before it leaves the crate.
//! - `git` is invoked with flags that disable repository-controlled command execution
//!   (hooks, fsmonitor, external diff, textconv, clean filters, pager).

#![warn(missing_docs)]

mod docx;
mod git;
mod kind;
mod pdf;
mod safety;
mod scanner;
mod text;

use std::collections::BTreeMap;
use std::path::PathBuf;

use kotoscope_core::{Document, Result};
use serde::{Deserialize, Serialize};

pub use kind::detect_kind;
pub use kotoscope_core::DocKind;
pub use kotoscope_security::ScanPolicy;

/// `rel_path` of the synthetic [`DocKind::PathList`] document.
pub const PATH_LIST_REL_PATH: &str = "<paths>";
/// `rel_path` prefix of [`DocKind::GitCommit`] documents (`git:<short-sha>`).
pub const GIT_COMMIT_PREFIX: &str = "git:";
/// `rel_path` prefix of [`DocKind::GitDiff`] documents (`git-diff:<rel/path>`).
pub const GIT_DIFF_PREFIX: &str = "git-diff:";
/// `rel_path` used for [`SkippedFile`] entries that concern git as a whole.
pub const GIT_SOURCE_REL_PATH: &str = "<git>";

/// One registered data source to scan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceSpec {
    /// Registered data source id (project id). Copied into every [`Document::source_id`].
    pub id: String,
    /// Root directory of the source. Nothing outside it is read.
    pub root: PathBuf,
    /// Limits and switches applied while scanning.
    pub policy: ScanPolicy,
    /// What to read from git when the root is inside a git work tree.
    pub git: GitOptions,
}

impl SourceSpec {
    /// A source with the default [`ScanPolicy`] and [`GitOptions`].
    pub fn new(id: impl Into<String>, root: impl Into<PathBuf>) -> Self {
        Self {
            id: id.into(),
            root: root.into(),
            policy: ScanPolicy::default(),
            git: GitOptions::default(),
        }
    }
}

/// What to read from git.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GitOptions {
    /// Emit commit messages as [`DocKind::GitCommit`] documents.
    pub include_history: bool,
    /// Maximum number of (non-merge) commits to read.
    pub max_commits: usize,
    /// Emit added lines of the working-tree diff (vs `HEAD`) as [`DocKind::GitDiff`].
    pub include_working_diff: bool,
}

impl Default for GitOptions {
    fn default() -> Self {
        Self {
            include_history: true,
            max_commits: 200,
            include_working_diff: true,
        }
    }
}

/// Fingerprint of one document, used for incremental scans.
///
/// For files: size and modification time from the file system and the SHA-256 of the
/// raw bytes. For synthetic documents (git, path list): `size` is the text length,
/// `modified_unix_ms` is 0 and `sha256` hashes the text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileFingerprint {
    /// Size in bytes.
    pub size: u64,
    /// Modification time in milliseconds since the Unix epoch (0 if unknown/synthetic).
    pub modified_unix_ms: i64,
    /// Lower-case hex SHA-256.
    pub sha256: String,
}

/// A path that was seen but not turned into a document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkippedFile {
    /// `/`-separated path relative to the source root (or [`GIT_SOURCE_REL_PATH`]).
    pub rel_path: String,
    /// Why it was skipped.
    pub reason: SkipReason,
}

/// Why a path was skipped.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind", content = "detail")]
pub enum SkipReason {
    /// Secret-bearing path (`.env`, private key, credentials...). Never opened.
    SecretFile,
    /// Larger than `max_file_bytes`, or a container whose decompressed size exceeds
    /// `max_decompressed_bytes`.
    TooLarge,
    /// Binary content.
    Binary,
    /// Symbolic link that was not followed.
    Symlink,
    /// Resolves to a location outside the source root.
    OutsideRoot,
    /// Excluded by default rules (e.g. `node_modules/`), hidden-file policy or patterns.
    Ignored,
    /// The content could not be parsed (broken PDF/DOCX...).
    ParseError(String),
    /// A scan limit (`max_files`, `max_total_bytes`) was reached; scanning stopped here.
    LimitReached,
    /// Text that is neither UTF-8 nor UTF-16 with a BOM (or a non-UTF-8 file name).
    UnsupportedEncoding,
    /// File type the indexer does not extract text from (images, archives, ...).
    UnsupportedKind,
    /// I/O error while walking or reading.
    Io(String),
    /// git history/diff was requested but git is unavailable or the root is not a
    /// work tree. Not an error: the file scan still succeeds.
    GitUnavailable(String),
}

/// Counters for one scan.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScanStats {
    /// Regular-file candidates that reached content classification.
    pub files_seen: usize,
    /// Files that produced (or, incrementally, kept) a document.
    pub files_indexed: usize,
    /// Bytes actually read from files in this run.
    pub bytes_read: u64,
    /// Wall-clock duration of the scan.
    pub duration_ms: u64,
}

/// Result of [`scan`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScanReport {
    /// Documents built in this run: files, then the path list, then git documents.
    pub documents: Vec<Document>,
    /// Paths that were seen but not indexed, with the reason.
    pub skipped: Vec<SkippedFile>,
    /// Counters.
    pub stats: ScanStats,
    /// Fingerprint of every document of the source, keyed by `rel_path`.
    pub fingerprints: BTreeMap<String, FileFingerprint>,
}

/// Scan a source completely.
///
/// Per-file problems are recorded in [`ScanReport::skipped`]; only problems with the
/// source itself (missing root, invalid exclude pattern) are returned as errors.
pub fn scan(spec: &SourceSpec) -> Result<ScanReport> {
    scanner::run(spec, None)
}

/// Result of [`scan_incremental`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct IncrementalScan {
    /// Documents that are new or whose content (SHA-256) changed.
    pub changed: Vec<Document>,
    /// `rel_path`s present in `previous` but gone now (deleted, or now skipped).
    pub removed: Vec<String>,
    /// The underlying report. `report.documents` holds only documents that were
    /// rebuilt; files whose size and mtime match `previous` are not re-read, but their
    /// fingerprints are carried over into `report.fingerprints`.
    pub report: ScanReport,
}

/// Scan a source, re-reading only files whose size or mtime differ from `previous`.
pub fn scan_incremental(
    spec: &SourceSpec,
    previous: &BTreeMap<String, FileFingerprint>,
) -> Result<IncrementalScan> {
    let report = scanner::run(spec, Some(previous))?;
    let changed = report
        .documents
        .iter()
        .filter(|doc| {
            let now = report.fingerprints.get(&doc.rel_path);
            let before = previous.get(&doc.rel_path);
            match (before, now) {
                (Some(b), Some(n)) => b.sha256 != n.sha256,
                _ => true,
            }
        })
        .cloned()
        .collect();
    let removed = previous
        .keys()
        .filter(|k| !report.fingerprints.contains_key(*k))
        .cloned()
        .collect();
    Ok(IncrementalScan {
        changed,
        removed,
        report,
    })
}
