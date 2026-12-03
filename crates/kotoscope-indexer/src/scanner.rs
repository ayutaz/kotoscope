//! The file-system walk.

use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Instant, UNIX_EPOCH};

use ignore::overrides::OverrideBuilder;
use ignore::{DirEntry, WalkBuilder};
use kotoscope_core::{DocKind, Document, ErrorCode, KotoError, Result};
use kotoscope_security::is_secret_path;
use sha2::{Digest, Sha256};

use crate::text::{decode_text, redact_secrets, DecodeError};
use crate::{
    detect_kind, docx, git, pdf, safety, FileFingerprint, ScanReport, ScanStats, SkipReason,
    SkippedFile, SourceSpec, GIT_COMMIT_PREFIX, GIT_DIFF_PREFIX, PATH_LIST_REL_PATH,
};

/// Directory names that are never descended into: VCS metadata, dependency caches,
/// build output and Unity/.NET generated folders.
pub(crate) const DEFAULT_EXCLUDED_DIRS: &[&str] = &[
    ".git",
    ".hg",
    ".svn",
    "node_modules",
    "bower_components",
    "target",
    "dist",
    "build",
    "out",
    ".venv",
    "venv",
    "__pycache__",
    ".mypy_cache",
    ".pytest_cache",
    ".ruff_cache",
    ".tox",
    "vendor",
    "Pods",
    "DerivedData",
    ".gradle",
    ".next",
    ".nuxt",
    ".turbo",
    ".cache",
    "coverage",
    // Unity
    "Library",
    "Temp",
    "Logs",
    "obj",
    "Obj",
];

/// Name of the KotoScope-specific ignore file.
pub(crate) const KOTOSCOPE_IGNORE_FILE: &str = ".kotoscopeignore";

/// Scan `spec`. With `previous`, files whose size and mtime are unchanged are not re-read.
pub(crate) fn run(
    spec: &SourceSpec,
    previous: Option<&BTreeMap<String, FileFingerprint>>,
) -> Result<ScanReport> {
    let started = Instant::now();
    let root = canonical_root(&spec.root)?;
    let walk_skips: Arc<Mutex<Vec<SkippedFile>>> = Arc::default();
    let walker = build_walker(spec, &root, Arc::clone(&walk_skips))?;

    let mut scan = Scan {
        spec,
        root: &root,
        previous,
        report: ScanReport::default(),
        paths: Vec::new(),
    };
    for result in walker {
        let entry = match result {
            Ok(entry) => entry,
            Err(err) => {
                scan.skip(error_rel_path(&root, &err), SkipReason::Io(err.to_string()));
                continue;
            }
        };
        if entry.depth() == 0 {
            continue;
        }
        if scan.visit(&entry) == Flow::Stop {
            break;
        }
    }

    let mut walk_skipped = take_locked(&walk_skips);
    walk_skipped.append(&mut scan.report.skipped);
    scan.report.skipped = walk_skipped;
    scan.push_path_list();

    if spec.git.include_history || spec.git.include_working_diff {
        let out = git::collect(&spec.id, &root, &spec.git, &spec.policy);
        for doc in out.docs {
            scan.push_synthetic(doc);
        }
        scan.report.skipped.extend(out.skipped);
    }

    let mut report = scan.report;
    report.stats.duration_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    Ok(report)
}

fn canonical_root(root: &Path) -> Result<PathBuf> {
    let canonical = fs::canonicalize(root).map_err(|e| {
        let code = if e.kind() == std::io::ErrorKind::NotFound {
            ErrorCode::NotFound
        } else {
            ErrorCode::Io
        };
        KotoError::new(code, format!("cannot open source root: {e}")).with_source(e)
    })?;
    if !canonical.is_dir() {
        return Err(KotoError::invalid_input("source root is not a directory"));
    }
    Ok(canonical)
}

fn build_walker(
    spec: &SourceSpec,
    root: &Path,
    skips: Arc<Mutex<Vec<SkippedFile>>>,
) -> Result<ignore::Walk> {
    let policy = &spec.policy;
    let respect = policy.respect_ignore_files;
    let mut overrides = OverrideBuilder::new(root);
    for pattern in &policy.exclude {
        overrides.add(&format!("!{pattern}")).map_err(|e| {
            KotoError::invalid_input(format!("invalid exclude pattern {pattern:?}: {e}"))
                .with_source(e)
        })?;
    }
    let overrides = overrides.build().map_err(|e| {
        KotoError::invalid_input(format!("invalid exclude patterns: {e}")).with_source(e)
    })?;

    let mut builder = WalkBuilder::new(root);
    builder
        .standard_filters(false)
        .hidden(false) // handled in the filter so that hidden secrets are recorded
        .parents(respect)
        .ignore(respect)
        .git_ignore(respect)
        .git_exclude(respect)
        .git_global(false)
        .require_git(false)
        .follow_links(policy.follow_symlinks)
        .max_depth(Some(policy.max_depth))
        .overrides(overrides)
        .sort_by_file_name(|a, b| a.cmp(b));
    if respect {
        builder.add_custom_ignore_filename(KOTOSCOPE_IGNORE_FILE);
    }

    let filter_root = root.to_path_buf();
    let include_hidden = policy.include_hidden;
    let follow = policy.follow_symlinks;
    builder.filter_entry(move |entry| {
        match prune_reason(&filter_root, entry, include_hidden, follow) {
            None => true,
            Some((rel_path, reason)) => {
                lock(&skips).push(SkippedFile { rel_path, reason });
                false
            }
        }
    });
    Ok(builder.build())
}

/// Decide in the walker whether an entry is pruned (dirs are not descended into).
fn prune_reason(
    root: &Path,
    entry: &DirEntry,
    include_hidden: bool,
    follow: bool,
) -> Option<(String, SkipReason)> {
    if entry.depth() == 0 {
        return None;
    }
    let rel = entry.path().strip_prefix(root).ok()?;
    let rel_str = rel_path_string(rel)?;
    if is_secret_path(rel).is_some() {
        return Some((rel_str, SkipReason::SecretFile));
    }
    let name = entry.file_name().to_string_lossy();
    let is_dir = entry.file_type().is_some_and(|t| t.is_dir());
    if is_dir && DEFAULT_EXCLUDED_DIRS.contains(&name.as_ref()) {
        return Some((rel_str, SkipReason::Ignored));
    }
    if !include_hidden && name.starts_with('.') {
        return Some((rel_str, SkipReason::Ignored));
    }
    if follow && entry.path_is_symlink() && safety::resolve_within_root(root, entry.path()).is_err()
    {
        return Some((rel_str, SkipReason::OutsideRoot));
    }
    None
}

#[derive(Debug, PartialEq, Eq)]
enum Flow {
    Continue,
    Stop,
}

struct Scan<'a> {
    spec: &'a SourceSpec,
    root: &'a Path,
    previous: Option<&'a BTreeMap<String, FileFingerprint>>,
    report: ScanReport,
    /// Entries for the path-list document (directories end with `/`).
    paths: Vec<String>,
}

impl Scan<'_> {
    fn skip(&mut self, rel_path: String, reason: SkipReason) {
        self.report.skipped.push(SkippedFile { rel_path, reason });
    }

    fn stats(&mut self) -> &mut ScanStats {
        &mut self.report.stats
    }

    fn visit(&mut self, entry: &DirEntry) -> Flow {
        let Ok(rel) = entry.path().strip_prefix(self.root) else {
            // The walker only yields paths below the root it was given.
            self.skip(String::new(), SkipReason::OutsideRoot);
            return Flow::Continue;
        };
        let Some(rel_path) = rel_path_string(rel) else {
            self.skip(
                rel.to_string_lossy().replace('\\', "/"),
                SkipReason::UnsupportedEncoding,
            );
            return Flow::Continue;
        };
        let Some(file_type) = entry.file_type() else {
            return Flow::Continue;
        };
        if entry.path_is_symlink() && !self.spec.policy.follow_symlinks {
            self.skip(rel_path, SkipReason::Symlink);
            return Flow::Continue;
        }
        if file_type.is_dir() {
            self.paths.push(format!("{rel_path}/"));
            return Flow::Continue;
        }
        if !file_type.is_file() {
            // Sockets, FIFOs, devices: never opened.
            self.skip(rel_path, SkipReason::UnsupportedKind);
            return Flow::Continue;
        }
        self.visit_file(entry.path(), rel, rel_path)
    }

    fn visit_file(&mut self, path: &Path, rel: &Path, rel_path: String) -> Flow {
        self.stats().files_seen += 1;
        if is_reserved_rel_path(&rel_path) {
            self.skip(rel_path, SkipReason::Ignored);
            return Flow::Continue;
        }
        self.paths.push(rel_path.clone());
        let Some((kind, language)) = detect_kind(rel) else {
            self.skip(rel_path, SkipReason::UnsupportedKind);
            return Flow::Continue;
        };
        let resolved = match safety::resolve_within_root(self.root, path) {
            Ok(p) => p,
            Err(e) if e.code == ErrorCode::PolicyDenied => {
                self.skip(rel_path, SkipReason::OutsideRoot);
                return Flow::Continue;
            }
            Err(e) => {
                self.skip(rel_path, SkipReason::Io(e.message));
                return Flow::Continue;
            }
        };
        let meta = match fs::metadata(&resolved) {
            Ok(m) => m,
            Err(e) => {
                self.skip(rel_path, SkipReason::Io(e.to_string()));
                return Flow::Continue;
            }
        };
        let policy = &self.spec.policy;
        let size = meta.len();
        if size > policy.max_file_bytes {
            self.skip(rel_path, SkipReason::TooLarge);
            return Flow::Continue;
        }
        if self.report.stats.files_indexed >= policy.max_files {
            self.skip(rel_path, SkipReason::LimitReached);
            return Flow::Stop;
        }
        let modified_unix_ms = modified_unix_ms(&meta);

        if let Some(prev) = self.previous.and_then(|p| p.get(&rel_path)) {
            if prev.size == size && prev.modified_unix_ms == modified_unix_ms {
                self.report.fingerprints.insert(rel_path, prev.clone());
                self.stats().files_indexed += 1;
                return Flow::Continue;
            }
        }
        if self.report.stats.bytes_read.saturating_add(size) > policy.max_total_bytes {
            self.skip(rel_path, SkipReason::LimitReached);
            return Flow::Stop;
        }

        let bytes = match read_bounded(&resolved, policy.max_file_bytes) {
            Ok(Some(b)) => b,
            Ok(None) => {
                self.skip(rel_path, SkipReason::TooLarge);
                return Flow::Continue;
            }
            Err(e) => {
                self.skip(rel_path, SkipReason::Io(e.to_string()));
                return Flow::Continue;
            }
        };
        self.stats().bytes_read += bytes.len() as u64;
        let fingerprint = FileFingerprint {
            size: bytes.len() as u64,
            modified_unix_ms,
            sha256: sha256_hex(&bytes),
        };
        let text = match extract_text(kind, &bytes, policy.max_decompressed_bytes) {
            Ok(t) => t,
            Err(reason) => {
                self.skip(rel_path, reason);
                return Flow::Continue;
            }
        };
        self.report.documents.push(Document {
            source_id: self.spec.id.clone(),
            rel_path: rel_path.clone(),
            kind,
            language,
            text: redact_secrets(&text).into_owned(),
        });
        self.report.fingerprints.insert(rel_path, fingerprint);
        self.stats().files_indexed += 1;
        Flow::Continue
    }

    fn push_path_list(&mut self) {
        if self.paths.is_empty() {
            return;
        }
        self.paths.sort_unstable();
        let text = self.paths.join("\n");
        self.push_synthetic(Document {
            source_id: self.spec.id.clone(),
            rel_path: PATH_LIST_REL_PATH.to_string(),
            kind: DocKind::PathList,
            language: None,
            text,
        });
    }

    /// Add a document that is not backed by a single file (path list, git).
    fn push_synthetic(&mut self, mut doc: Document) {
        doc.text = redact_secrets(&doc.text).into_owned();
        let fingerprint = FileFingerprint {
            size: doc.text.len() as u64,
            modified_unix_ms: 0,
            sha256: sha256_hex(doc.text.as_bytes()),
        };
        self.report
            .fingerprints
            .insert(doc.rel_path.clone(), fingerprint);
        self.report.documents.push(doc);
    }
}

/// Extract text according to the document kind, mapping failures to skip reasons.
fn extract_text(kind: DocKind, bytes: &[u8], max_decompressed: u64) -> Result<String, SkipReason> {
    let container_err = |e: KotoError| match e.code {
        ErrorCode::LimitExceeded => SkipReason::TooLarge,
        _ => SkipReason::ParseError(e.message),
    };
    match kind {
        DocKind::Pdf => pdf::extract_pdf_text(bytes).map_err(container_err),
        DocKind::Docx => docx::extract_docx_text(bytes, max_decompressed).map_err(container_err),
        _ => decode_text(bytes).map_err(|e| match e {
            DecodeError::Binary => SkipReason::Binary,
            DecodeError::Encoding => SkipReason::UnsupportedEncoding,
        }),
    }
}

/// Read at most `limit` bytes; `Ok(None)` if the file is longer (it grew after stat).
fn read_bounded(path: &Path, limit: u64) -> std::io::Result<Option<Vec<u8>>> {
    let file = fs::File::open(path)?;
    let mut bytes = Vec::new();
    file.take(limit.saturating_add(1)).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Ok(None);
    }
    Ok(Some(bytes))
}

pub(crate) fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut s = String::with_capacity(64);
    for b in digest {
        s.push(char::from_digit(u32::from(b >> 4), 16).unwrap_or('0'));
        s.push(char::from_digit(u32::from(b & 0xF), 16).unwrap_or('0'));
    }
    s
}

fn modified_unix_ms(meta: &fs::Metadata) -> i64 {
    let Ok(modified) = meta.modified() else {
        return 0;
    };
    match modified.duration_since(UNIX_EPOCH) {
        Ok(d) => i64::try_from(d.as_millis()).unwrap_or(i64::MAX),
        Err(e) => i64::try_from(e.duration().as_millis()).map_or(i64::MIN, |ms| -ms),
    }
}

/// `/`-separated relative path, or `None` if a component is not valid UTF-8.
pub(crate) fn rel_path_string(rel: &Path) -> Option<String> {
    let mut out = String::new();
    for comp in rel.components() {
        match comp {
            Component::Normal(os) => {
                if !out.is_empty() {
                    out.push('/');
                }
                out.push_str(os.to_str()?);
            }
            Component::CurDir => {}
            _ => return None,
        }
    }
    Some(out)
}

/// Real files whose names collide with synthetic document ids are not indexed.
fn is_reserved_rel_path(rel_path: &str) -> bool {
    rel_path == PATH_LIST_REL_PATH
        || rel_path.starts_with(GIT_COMMIT_PREFIX)
        || rel_path.starts_with(GIT_DIFF_PREFIX)
}

fn error_rel_path(root: &Path, err: &ignore::Error) -> String {
    let mut cur = err;
    loop {
        match cur {
            ignore::Error::WithPath { path, .. } => {
                return path
                    .strip_prefix(root)
                    .ok()
                    .and_then(rel_path_string)
                    .unwrap_or_default();
            }
            ignore::Error::Loop { child, .. } => {
                return child
                    .strip_prefix(root)
                    .ok()
                    .and_then(rel_path_string)
                    .unwrap_or_default();
            }
            ignore::Error::WithDepth { err, .. } | ignore::Error::WithLineNumber { err, .. } => {
                cur = err;
            }
            _ => return String::new(),
        }
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    // A panic while holding this lock cannot leave the Vec inconsistent (push only).
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn take_locked(m: &Mutex<Vec<SkippedFile>>) -> Vec<SkippedFile> {
    std::mem::take(&mut *lock(m))
}
