//! KotoScope dictionary generation pipeline.
//!
//! `scan` (indexer) → `extract_terms` (context) → `generate` readings (reading)
//! → `apply_generation` (dictionary). Used by the CLI, the settings GUI and the benchmark,
//! so that all of them build dictionaries the same way.
//!
//! This runs in the CLI / background process, never on the IME typing path.

pub mod loanword;

use kotoscope_context::{extract_terms, ExtractOptions};
use kotoscope_core::{DictEntry, Layer, ProjectId, Result, Role, Term};
use kotoscope_dictionary::{FingerprintRecord, GenerationReport, Store};
use kotoscope_indexer::{scan, scan_incremental, FileFingerprint, GitOptions, SourceSpec};
use kotoscope_reading::ReadingGenerator;
use kotoscope_security::ScanPolicy;
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::Path;
use std::time::Instant;

/// Name recorded as the generator of project layers (dictionary provenance / history).
pub const GENERATOR: &str = concat!("kotoscope-pipeline/", env!("CARGO_PKG_VERSION"));

/// Options for building one project's dictionary.
#[derive(Debug, Clone)]
pub struct PipelineOptions {
    pub policy: ScanPolicy,
    pub git: GitOptions,
    pub max_terms: usize,
    pub role: Option<Role>,
    /// Readings below this confidence are dropped; terms left without readings are skipped.
    pub min_reading_confidence: f32,
    /// Maximum readings kept per entry.
    pub max_readings: usize,
    /// Leave generic English words whose reading is a common katakana loanword (`footer` /
    /// `ふったー`) to the base IME (see [`loanword`]).
    pub suppress_loanwords: bool,
}

impl Default for PipelineOptions {
    fn default() -> Self {
        Self {
            policy: ScanPolicy::default(),
            git: GitOptions::default(),
            max_terms: 3000,
            role: None,
            min_reading_confidence: 0.05,
            max_readings: 3,
            suppress_loanwords: true,
        }
    }
}

/// Wall-clock time of each stage.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Timings {
    pub scan_ms: u64,
    pub extract_ms: u64,
    pub reading_ms: u64,
    pub store_ms: u64,
}

/// Result of building entries (no store involved).
#[derive(Debug, Clone, Serialize)]
pub struct BuildOutput {
    pub entries: Vec<DictEntry>,
    /// Extracted terms, best first (kept for display / evaluation).
    pub terms: Vec<Term>,
    /// Terms for which no acceptable reading could be generated.
    pub unreadable: Vec<String>,
    /// Generic words left to the base IME because they shadow a common katakana loanword.
    pub shadowed: Vec<String>,
    pub documents: usize,
    pub files_indexed: usize,
    pub files_skipped: usize,
    pub bytes_read: u64,
    #[serde(skip)]
    pub fingerprints: BTreeMap<String, FileFingerprint>,
    pub timings: Timings,
}

fn ms(t: Instant) -> u64 {
    t.elapsed().as_millis() as u64
}

fn source_spec(project: &ProjectId, root: &Path, opts: &PipelineOptions) -> SourceSpec {
    SourceSpec {
        id: project.as_str().to_string(),
        root: root.to_path_buf(),
        policy: opts.policy.clone(),
        git: opts.git.clone(),
    }
}

/// Attach readings to terms and turn them into entries of `layer`.
/// Returns the entries and the surfaces that got no acceptable reading.
pub fn terms_to_entries(
    terms: &[Term],
    layer: &Layer,
    gen: &ReadingGenerator,
    opts: &PipelineOptions,
) -> Entries {
    let mut entries = Vec::with_capacity(terms.len());
    let mut unreadable = Vec::new();
    let mut shadowed = Vec::new();
    let common = loanword::CommonKatakana::embedded();
    let is_proper_noun = |s: &str| gen.is_known_proper_noun(s);
    for t in terms {
        // Defense in depth: the indexer replaces secrets with `[REDACTED]`; the placeholder
        // must never become a term of its own.
        if is_redaction_artifact(&t.surface) {
            continue;
        }
        let readings: Vec<_> = gen
            .generate(&t.surface)
            .into_iter()
            .filter(|r| r.confidence >= opts.min_reading_confidence)
            .take(opts.max_readings.max(1))
            .collect();
        if readings.is_empty() {
            unreadable.push(t.surface.clone());
            continue;
        }
        if opts.suppress_loanwords
            && loanword::shadows_loanword(&t.surface, t.kind, &readings, common, &is_proper_noun)
        {
            shadowed.push(t.surface.clone());
            continue;
        }
        match DictEntry::new(&t.surface, readings, t.kind, layer.clone()) {
            Ok(mut e) => {
                e.weight = t.score.clamp(0.0, 1.0);
                e.provenance = t.provenance.clone();
                entries.push(e);
            }
            // The term surface was already normalized by Term::new; a failure here means the
            // term is unusable as an IME entry (e.g. too long). Record it instead of hiding it.
            Err(_) => unreadable.push(t.surface.clone()),
        }
    }
    Entries {
        entries,
        unreadable,
        shadowed,
    }
}

/// `true` for the redaction placeholder (`[REDACTED]`) or what is left of it after
/// tokenization (`REDACTED`).
fn is_redaction_artifact(surface: &str) -> bool {
    let inner = kotoscope_security::REDACTED
        .trim_start_matches('[')
        .trim_end_matches(']');
    surface.contains(inner)
}

/// Result of [`terms_to_entries`].
#[derive(Debug, Clone, Default)]
pub struct Entries {
    /// Dictionary entries.
    pub entries: Vec<DictEntry>,
    /// Terms without an acceptable reading.
    pub unreadable: Vec<String>,
    /// Terms left to the base IME ([`loanword`]).
    pub shadowed: Vec<String>,
}

/// Scan `root`, extract terms and build project-layer entries (does not touch any store).
pub fn build_project_entries(
    project: &ProjectId,
    root: &Path,
    opts: &PipelineOptions,
    gen: &ReadingGenerator,
) -> Result<BuildOutput> {
    let t0 = Instant::now();
    let report = scan(&source_spec(project, root, opts))?;
    let scan_ms = ms(t0);

    let t1 = Instant::now();
    let extraction = extract_terms(
        &report.documents,
        &ExtractOptions {
            max_terms: opts.max_terms,
            role: opts.role,
            ..ExtractOptions::default()
        },
    );
    let extract_ms = ms(t1);

    let t2 = Instant::now();
    let layer = Layer::project(project.as_str());
    let Entries {
        entries,
        unreadable,
        shadowed,
    } = terms_to_entries(&extraction.terms, &layer, gen, opts);
    let reading_ms = ms(t2);

    Ok(BuildOutput {
        entries,
        terms: extraction.terms,
        unreadable,
        shadowed,
        documents: report.documents.len(),
        files_indexed: report.stats.files_indexed,
        files_skipped: report.skipped.len(),
        bytes_read: report.stats.bytes_read,
        fingerprints: report.fingerprints,
        timings: Timings {
            scan_ms,
            extract_ms,
            reading_ms,
            store_ms: 0,
        },
    })
}

/// Result of [`sync_project`].
#[derive(Debug, Clone, Serialize)]
pub struct SyncReport {
    pub project: String,
    /// `false` when an incremental check found no changed files (nothing regenerated).
    pub regenerated: bool,
    pub changed_files: usize,
    pub removed_files: usize,
    pub build: Option<BuildOutput>,
    pub generation: Option<GenerationReport>,
    pub total_ms: u64,
}

fn to_records(fps: &BTreeMap<String, FileFingerprint>) -> BTreeMap<String, FingerprintRecord> {
    fps.iter()
        .map(|(k, f)| {
            (
                k.clone(),
                FingerprintRecord {
                    size: f.size,
                    modified_unix_ms: f.modified_unix_ms,
                    sha256: f.sha256.clone(),
                },
            )
        })
        .collect()
}

fn from_records(recs: &BTreeMap<String, FingerprintRecord>) -> BTreeMap<String, FileFingerprint> {
    recs.iter()
        .map(|(k, r)| {
            (
                k.clone(),
                FileFingerprint {
                    size: r.size,
                    modified_unix_ms: r.modified_unix_ms,
                    sha256: r.sha256.clone(),
                },
            )
        })
        .collect()
}

/// Regenerate the dictionary of a registered project and store it.
///
/// With `incremental`, the source is first checked against the stored fingerprints; if nothing
/// changed, nothing is regenerated. If anything changed, the whole project is re-extracted
/// (term scores depend on the whole corpus) and the store applies a *diff* update, keeping
/// user edits and disabled entries.
pub fn sync_project(
    store: &Store,
    project: &ProjectId,
    root: &Path,
    opts: &PipelineOptions,
    gen: &ReadingGenerator,
    incremental: bool,
) -> Result<SyncReport> {
    let start = Instant::now();
    let previous = store.load_fingerprints(project)?;
    let (mut changed_files, mut removed_files) = (0, 0);
    if incremental && !previous.is_empty() {
        let inc = scan_incremental(&source_spec(project, root, opts), &from_records(&previous))?;
        changed_files = inc.changed.len();
        removed_files = inc.removed.len();
        if changed_files == 0 && removed_files == 0 {
            return Ok(SyncReport {
                project: project.to_string(),
                regenerated: false,
                changed_files,
                removed_files,
                build: None,
                generation: None,
                total_ms: ms(start),
            });
        }
    }
    let mut build = build_project_entries(project, root, opts, gen)?;
    let t = Instant::now();
    let generation =
        store.apply_generation(&Layer::project(project.as_str()), &build.entries, GENERATOR)?;
    store.save_fingerprints(project, &to_records(&build.fingerprints))?;
    build.timings.store_ms = ms(t);
    Ok(SyncReport {
        project: project.to_string(),
        regenerated: true,
        changed_files,
        removed_files,
        build: Some(build),
        generation: Some(generation),
        total_ms: ms(start),
    })
}
