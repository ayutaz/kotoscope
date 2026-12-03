//! KotoScope-Bench dataset files: parsing, schema validation and sha256 pinning.
//!
//! Files (in `datasets/kotoscope-bench/`):
//! - `terms.jsonl`: one [`TermGold`] per line (term extraction / reading gold).
//! - `conversion.jsonl`: one [`ConversionCase`] per line (kana-kanji conversion cases).
//! - `manifest.json`: [`Manifest`] with sources, splits and sha256 of every data file.
//!
//! Validation errors carry 1-based line numbers. Unknown fields are rejected so that a
//! contract change is noticed instead of silently ignored.

use kotoscope_core::kana::{is_kanji, is_valid_reading, normalize_surface};
use kotoscope_core::{KotoError, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path};

/// Dataset split. Splits are assigned per project (repository).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Split {
    /// May be inspected while developing / tuning.
    Dev,
    /// Held out until the final evaluation.
    Test,
}

impl Split {
    /// `"dev"` or `"test"`.
    pub fn as_str(self) -> &'static str {
        match self {
            Split::Dev => "dev",
            Split::Test => "test",
        }
    }
}

/// How a gold term was annotated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Annotation {
    /// Derived mechanically from source evidence (e.g. `Kubernetes（クバネティス）`).
    Derived,
    /// Produced by an LLM and not cross-checked (silver standard).
    SilverLlm,
    /// Agreed by at least two independent methods.
    CrossChecked,
}

impl Annotation {
    /// Wire name (`derived`, `silver-llm`, `cross-checked`).
    pub fn as_str(self) -> &'static str {
        match self {
            Annotation::Derived => "derived",
            Annotation::SilverLlm => "silver-llm",
            Annotation::CrossChecked => "cross-checked",
        }
    }
}

/// Category of a conversion case.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    /// General Japanese (regression check).
    General,
    /// Engineering vocabulary.
    Engineer,
    /// Text mixed with code identifiers.
    CodeMixed,
    /// Marketing vocabulary.
    Marketing,
    /// Business development vocabulary.
    Bizdev,
    /// Terms specific to one project (requires `project`).
    ProjectTerms,
    /// Japanese mixed with English words.
    JaEnMixed,
}

impl Category {
    /// Wire name (snake_case).
    pub fn as_str(self) -> &'static str {
        match self {
            Category::General => "general",
            Category::Engineer => "engineer",
            Category::CodeMixed => "code_mixed",
            Category::Marketing => "marketing",
            Category::Bizdev => "bizdev",
            Category::ProjectTerms => "project_terms",
            Category::JaEnMixed => "ja_en_mixed",
        }
    }
}

/// One gold term (`terms.jsonl` line).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TermGold {
    /// Unique id within the file.
    pub id: String,
    /// Project (repository) the term belongs to.
    pub project: String,
    /// Split of the project.
    pub split: Split,
    /// Surface form (already normalized with `normalize_surface`).
    pub surface: String,
    /// Accepted hiragana readings (at least one).
    pub readings: Vec<String>,
    /// Free-form kind label (e.g. `library`), if annotated.
    pub kind: Option<String>,
    /// Evidence strings (e.g. source paths or quotes).
    pub evidence: Vec<String>,
    /// How the gold was produced.
    pub annotation: Annotation,
}

/// One conversion case (`conversion.jsonl` line).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConversionCase {
    /// Unique id within the file.
    pub id: String,
    /// Case category.
    pub category: Category,
    /// Project the case comes from (`None` for general cases).
    pub project: Option<String>,
    /// Split.
    pub split: Split,
    /// Input as typed (hiragana; may contain ASCII for mixed text). Never contains kanji.
    pub input: String,
    /// Left context, if any.
    pub left_context: Option<String>,
    /// Accepted outputs (at least one).
    pub expected: Vec<String>,
    /// Annotation method (free-form, e.g. `derived`, `synthetic-template`).
    pub annotation: String,
    /// Source of the case (e.g. repository path, `template`).
    pub source: String,
}

/// One source repository in the manifest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceEntry {
    /// Project id used in the data files.
    pub project: String,
    /// Repository URL.
    pub repo_url: String,
    /// Pinned commit.
    pub commit: String,
    /// License of the material used.
    pub license: String,
    /// Split assigned to the whole project.
    pub split: Split,
}

/// `manifest.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    /// Dataset name.
    pub name: String,
    /// Dataset version.
    pub version: String,
    /// Creation date (free-form, ISO 8601 recommended).
    pub created: String,
    /// Source repositories.
    pub sources: Vec<SourceEntry>,
    /// File descriptions (kept as-is; the shape is not interpreted).
    pub files: BTreeMap<String, serde_json::Value>,
    /// Relative path → lowercase hex sha256.
    pub sha256: BTreeMap<String, String>,
}

impl Manifest {
    /// Project → split map from `sources`.
    pub fn project_splits(&self) -> BTreeMap<String, Split> {
        self.sources
            .iter()
            .map(|s| (s.project.clone(), s.split))
            .collect()
    }
}

/// A validation problem on one line (1-based) of a JSONL file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LineIssue {
    /// 1-based line number.
    pub line: usize,
    /// Human-readable description.
    pub message: String,
}

/// Parse and validate `terms.jsonl`, returning every valid record and every issue.
/// Blank lines are skipped.
pub fn validate_terms_jsonl(text: &str) -> (Vec<TermGold>, Vec<LineIssue>) {
    validate_jsonl(text, validate_term, |t: &TermGold| t.id.clone())
}

/// Parse `terms.jsonl`; fails with [`kotoscope_core::ErrorCode::Parse`] listing all invalid
/// lines if any line is invalid.
pub fn parse_terms_jsonl(text: &str) -> Result<Vec<TermGold>> {
    let (records, issues) = validate_terms_jsonl(text);
    issues_to_result(TERMS_FILE, records, issues)
}

/// Parse and validate `conversion.jsonl`, returning every valid record and every issue.
/// Blank lines are skipped.
pub fn validate_conversion_jsonl(text: &str) -> (Vec<ConversionCase>, Vec<LineIssue>) {
    validate_jsonl(text, validate_case, |c: &ConversionCase| c.id.clone())
}

/// Parse `conversion.jsonl`; fails with [`kotoscope_core::ErrorCode::Parse`] listing all
/// invalid lines if any line is invalid.
pub fn parse_conversion_jsonl(text: &str) -> Result<Vec<ConversionCase>> {
    let (records, issues) = validate_conversion_jsonl(text);
    issues_to_result(CONVERSION_FILE, records, issues)
}

/// Parse and validate `manifest.json` (non-empty fields, unique projects, safe relative
/// paths and 64-digit lowercase hex digests).
pub fn parse_manifest(text: &str) -> Result<Manifest> {
    let manifest: Manifest = serde_json::from_str(text)
        .map_err(|e| KotoError::parse(format!("{MANIFEST_FILE}: {e}")).with_source(e))?;
    let mut problems = Vec::new();
    for (field, value) in [
        ("name", &manifest.name),
        ("version", &manifest.version),
        ("created", &manifest.created),
    ] {
        if value.trim().is_empty() {
            problems.push(format!("`{field}` must not be empty"));
        }
    }
    let mut seen = BTreeSet::new();
    for s in &manifest.sources {
        if s.project.trim().is_empty() {
            problems.push("source with empty `project`".to_string());
        } else if !seen.insert(s.project.as_str()) {
            problems.push(format!("project {:?} is listed more than once", s.project));
        }
        for (field, value) in [
            ("repo_url", &s.repo_url),
            ("commit", &s.commit),
            ("license", &s.license),
        ] {
            if value.trim().is_empty() {
                problems.push(format!(
                    "source {:?}: `{field}` must not be empty",
                    s.project
                ));
            }
        }
    }
    for (path, digest) in &manifest.sha256 {
        if !is_safe_relative_path(path) {
            problems.push(format!(
                "sha256 key {path:?} must be a relative path without `..`"
            ));
        }
        if digest.len() != 64
            || !digest
                .chars()
                .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))
        {
            problems.push(format!(
                "sha256 of {path:?} must be 64 lowercase hex digits, got {digest:?}"
            ));
        }
    }
    if problems.is_empty() {
        Ok(manifest)
    } else {
        Err(KotoError::parse(format!(
            "{MANIFEST_FILE}: {}",
            problems.join("; ")
        )))
    }
}

/// Lowercase hex sha256 of `bytes`.
pub fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// Verify every file listed in `manifest.sha256` under `base_dir`. Returns the list of
/// verified relative paths; fails on a missing file or a digest mismatch.
pub fn verify_manifest_files(manifest: &Manifest, base_dir: &Path) -> Result<Vec<String>> {
    let mut verified = Vec::with_capacity(manifest.sha256.len());
    for (rel, expected) in &manifest.sha256 {
        if !is_safe_relative_path(rel) {
            return Err(KotoError::policy_denied(format!(
                "refusing to read {rel:?}: not a safe relative path"
            )));
        }
        let path = base_dir.join(rel);
        let bytes = read_file(&path)?;
        let actual = sha256_hex(&bytes);
        if &actual != expected {
            return Err(KotoError::invalid_input(format!(
                "sha256 mismatch for {rel}: manifest {expected}, actual {actual}"
            )));
        }
        verified.push(rel.clone());
    }
    Ok(verified)
}

/// A loaded, validated and digest-verified dataset.
#[derive(Debug, Clone, PartialEq)]
pub struct Dataset {
    /// The manifest.
    pub manifest: Manifest,
    /// Gold terms.
    pub terms: Vec<TermGold>,
    /// Conversion cases.
    pub conversion: Vec<ConversionCase>,
}

/// File names loaded by [`load_dataset`].
pub const TERMS_FILE: &str = "terms.jsonl";
/// File names loaded by [`load_dataset`].
pub const CONVERSION_FILE: &str = "conversion.jsonl";
/// File names loaded by [`load_dataset`].
pub const MANIFEST_FILE: &str = "manifest.json";

/// Load `manifest.json`, verify all sha256 digests, then parse `terms.jsonl` and
/// `conversion.jsonl`. Both data files must be pinned in `manifest.sha256`.
pub fn load_dataset(dir: &Path) -> Result<Dataset> {
    let manifest_text = String::from_utf8(read_file(&dir.join(MANIFEST_FILE))?)
        .map_err(|e| KotoError::parse(format!("{MANIFEST_FILE} is not UTF-8")).with_source(e))?;
    let manifest = parse_manifest(&manifest_text)?;
    for required in [TERMS_FILE, CONVERSION_FILE] {
        if !manifest.sha256.contains_key(required) {
            return Err(KotoError::invalid_input(format!(
                "{required} is not pinned in {MANIFEST_FILE} `sha256`; refusing to load unpinned data"
            )));
        }
    }
    verify_manifest_files(&manifest, dir)?;
    let read_text = |name: &str| -> Result<String> {
        String::from_utf8(read_file(&dir.join(name))?)
            .map_err(|e| KotoError::parse(format!("{name} is not UTF-8")).with_source(e))
    };
    let terms = parse_terms_jsonl(&read_text(TERMS_FILE)?)?;
    let conversion = parse_conversion_jsonl(&read_text(CONVERSION_FILE)?)?;
    Ok(Dataset {
        manifest,
        terms,
        conversion,
    })
}

/// Maximum number of issues listed in one error message.
const MAX_LISTED_ISSUES: usize = 20;

fn validate_jsonl<T, V, K>(text: &str, validate: V, id_of: K) -> (Vec<T>, Vec<LineIssue>)
where
    T: serde::de::DeserializeOwned,
    V: Fn(&T) -> Vec<String>,
    K: Fn(&T) -> String,
{
    let mut records = Vec::new();
    let mut issues = Vec::new();
    let mut seen_ids: BTreeMap<String, usize> = BTreeMap::new();
    for (idx, raw) in text.lines().enumerate() {
        let line = idx + 1;
        if raw.trim().is_empty() {
            continue;
        }
        let record: T = match serde_json::from_str(raw) {
            Ok(r) => r,
            Err(e) => {
                issues.push(LineIssue {
                    line,
                    message: format!("invalid JSON record: {e}"),
                });
                continue;
            }
        };
        let mut problems = validate(&record);
        let id = id_of(&record);
        if let Some(first) = seen_ids.get(&id) {
            problems.push(format!("duplicate id {id:?} (first seen on line {first})"));
        }
        if problems.is_empty() {
            seen_ids.insert(id, line);
            records.push(record);
        } else {
            seen_ids.entry(id).or_insert(line);
            issues.push(LineIssue {
                line,
                message: problems.join("; "),
            });
        }
    }
    (records, issues)
}

fn issues_to_result<T>(file: &str, records: Vec<T>, issues: Vec<LineIssue>) -> Result<Vec<T>> {
    if issues.is_empty() {
        return Ok(records);
    }
    let mut listed: Vec<String> = issues
        .iter()
        .take(MAX_LISTED_ISSUES)
        .map(|i| format!("line {}: {}", i.line, i.message))
        .collect();
    if issues.len() > MAX_LISTED_ISSUES {
        listed.push(format!("... and {} more", issues.len() - MAX_LISTED_ISSUES));
    }
    Err(KotoError::parse(format!(
        "{file}: {} invalid line(s): {}",
        issues.len(),
        listed.join(" | ")
    )))
}

fn check_id(id: &str, problems: &mut Vec<String>) {
    if id.trim().is_empty() || id.trim() != id {
        problems.push(format!(
            "`id` {id:?} must be non-empty without surrounding spaces"
        ));
    }
}

fn validate_term(t: &TermGold) -> Vec<String> {
    let mut p = Vec::new();
    check_id(&t.id, &mut p);
    if t.project.trim().is_empty() {
        p.push("`project` must not be empty".into());
    }
    match normalize_surface(&t.surface) {
        Ok(n) if n == t.surface => {}
        Ok(n) => p.push(format!(
            "`surface` {:?} is not normalized (expected {n:?})",
            t.surface
        )),
        Err(e) => p.push(format!("invalid `surface`: {}", e.message)),
    }
    if t.readings.is_empty() {
        p.push("`readings` must contain at least one reading".into());
    }
    let mut seen = BTreeSet::new();
    for r in &t.readings {
        if !is_valid_reading(r) {
            p.push(format!(
                "reading {r:?} is not a normalized hiragana reading"
            ));
        } else if !seen.insert(r.as_str()) {
            p.push(format!("reading {r:?} is listed twice"));
        }
    }
    if matches!(&t.kind, Some(k) if k.trim().is_empty()) {
        p.push("`kind` must be null or non-empty".into());
    }
    p
}

fn validate_case(c: &ConversionCase) -> Vec<String> {
    let mut p = Vec::new();
    check_id(&c.id, &mut p);
    match &c.project {
        Some(pr) if pr.trim().is_empty() => p.push("`project` must be null or non-empty".into()),
        None if c.category == Category::ProjectTerms => {
            p.push("category `project_terms` requires a `project`".into())
        }
        _ => {}
    }
    if c.input.is_empty() {
        p.push("`input` must not be empty".into());
    }
    if c.input.chars().any(char::is_control) {
        p.push("`input` contains control characters".into());
    }
    if c.input.chars().any(is_kanji) {
        p.push(format!(
            "`input` {:?} contains kanji; inputs must be readings",
            c.input
        ));
    }
    if c.expected.is_empty() {
        p.push("`expected` must contain at least one accepted output".into());
    }
    let mut seen = BTreeSet::new();
    for e in &c.expected {
        if e.is_empty() {
            p.push("`expected` contains an empty string".into());
        } else if !seen.insert(e.as_str()) {
            p.push(format!("expected output {e:?} is listed twice"));
        }
    }
    if c.annotation.trim().is_empty() {
        p.push("`annotation` must not be empty".into());
    }
    if c.source.trim().is_empty() {
        p.push("`source` must not be empty".into());
    }
    p
}

/// `true` for a non-empty relative path made only of normal components.
fn is_safe_relative_path(path: &str) -> bool {
    let p = Path::new(path);
    !path.is_empty()
        && !path.contains('\\')
        && p.components().all(|c| matches!(c, Component::Normal(_)))
}

fn read_file(path: &Path) -> Result<Vec<u8>> {
    std::fs::read(path).map_err(|e| {
        let msg = format!("cannot read {}: {e}", path.display());
        if e.kind() == std::io::ErrorKind::NotFound {
            KotoError::not_found(msg).with_source(e)
        } else {
            KotoError::new(kotoscope_core::ErrorCode::Io, msg).with_source(e)
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use kotoscope_core::ErrorCode;

    pub(crate) const TERM_OK: &str = r#"{"id":"t1","project":"k8s","split":"test","surface":"Kubernetes","readings":["くばねてぃす","くーべねてぃす"],"kind":"product","evidence":["content/ja/a.md"],"annotation":"cross-checked"}"#;
    pub(crate) const CASE_OK: &str = r#"{"id":"c1","category":"project_terms","project":"k8s","split":"test","input":"くばねてぃすのせってい","left_context":null,"expected":["Kubernetesの設定"],"annotation":"derived","source":"content/ja/a.md"}"#;

    #[test]
    fn parses_valid_terms_and_skips_blank_lines() {
        let text = format!("{TERM_OK}\n\n");
        let terms = parse_terms_jsonl(&text).unwrap();
        assert_eq!(terms.len(), 1);
        assert_eq!(terms[0].surface, "Kubernetes");
        assert_eq!(terms[0].split, Split::Test);
        assert_eq!(terms[0].annotation, Annotation::CrossChecked);
        assert_eq!(terms[0].kind.as_deref(), Some("product"));
    }

    #[test]
    fn term_validation_reports_line_numbers() {
        let bad_reading = TERM_OK.replace("くーべねてぃす", "クーベ");
        let bad_split = TERM_OK.replace(r#""split":"test""#, r#""split":"train""#);
        let dup = TERM_OK.to_string();
        let no_readings = TERM_OK
            .replace(r#""id":"t1""#, r#""id":"t9""#)
            .replace(r#"["くばねてぃす","くーべねてぃす"]"#, "[]");
        let unknown_field = TERM_OK.replace(r#""id":"t1""#, r#""id":"t8","extra":1"#);
        let text = [
            TERM_OK,
            &bad_reading,
            "not json",
            &bad_split,
            &dup,
            &no_readings,
            &unknown_field,
        ]
        .join("\n");
        let (ok, issues) = validate_terms_jsonl(&text);
        assert_eq!(ok.len(), 1);
        let lines: Vec<usize> = issues.iter().map(|i| i.line).collect();
        assert_eq!(lines, vec![2, 3, 4, 5, 6, 7], "{issues:?}");
        assert!(issues[0].message.contains("reading"), "{:?}", issues[0]);
        assert!(
            issues[3].message.contains("duplicate id"),
            "{:?}",
            issues[3]
        );
        let err = parse_terms_jsonl(&text).unwrap_err();
        assert_eq!(err.code, ErrorCode::Parse);
        assert!(err.message.contains("line 2"), "{}", err.message);
    }

    #[test]
    fn term_surface_must_be_normalized() {
        let t = TERM_OK.replace(r#""surface":"Kubernetes""#, r#""surface":"  Kubernetes ""#);
        let (_, issues) = validate_terms_jsonl(&t);
        assert_eq!(issues.len(), 1);
        assert!(issues[0].message.contains("surface"));
    }

    #[test]
    fn parses_valid_conversion_case() {
        let cases = parse_conversion_jsonl(CASE_OK).unwrap();
        assert_eq!(cases[0].category, Category::ProjectTerms);
        assert_eq!(cases[0].project.as_deref(), Some("k8s"));
        assert_eq!(cases[0].left_context, None);
    }

    #[test]
    fn conversion_validation_rejects_bad_cases() {
        let kanji_input = CASE_OK
            .replace(r#""id":"c1""#, r#""id":"c2""#)
            .replace("くばねてぃすのせってい", "くばねてぃすの設定");
        let empty_expected = CASE_OK
            .replace(r#""id":"c1""#, r#""id":"c3""#)
            .replace(r#"["Kubernetesの設定"]"#, "[]");
        let bad_category = CASE_OK
            .replace(r#""id":"c1""#, r#""id":"c4""#)
            .replace("project_terms", "sales");
        let project_terms_without_project = CASE_OK
            .replace(r#""id":"c1""#, r#""id":"c5""#)
            .replace(r#""project":"k8s""#, r#""project":null"#);
        let empty_input = CASE_OK
            .replace(r#""id":"c1""#, r#""id":"c6""#)
            .replace("くばねてぃすのせってい", "");
        let text = [
            CASE_OK,
            &kanji_input,
            &empty_expected,
            &bad_category,
            &project_terms_without_project,
            &empty_input,
        ]
        .join("\n");
        let (ok, issues) = validate_conversion_jsonl(&text);
        assert_eq!(ok.len(), 1);
        let lines: Vec<usize> = issues.iter().map(|i| i.line).collect();
        assert_eq!(lines, vec![2, 3, 4, 5, 6], "{issues:?}");
        assert!(issues[0].message.contains("kanji"));
        assert!(parse_conversion_jsonl(&text).is_err());
    }

    fn manifest_json(digest: &str, path: &str) -> String {
        format!(
            r#"{{"name":"kotoscope-bench","version":"0.1.0","created":"2026-12-03",
            "sources":[{{"project":"k8s","repo_url":"https://github.com/kubernetes/website","commit":"abc","license":"CC-BY-4.0","split":"test"}}],
            "files":{{"terms":"terms.jsonl"}},"sha256":{{"{path}":"{digest}"}}}}"#
        )
    }

    #[test]
    fn manifest_parses_and_rejects_unsafe_paths_and_bad_digests() {
        let good = "a".repeat(64);
        let m = parse_manifest(&manifest_json(&good, "terms.jsonl")).unwrap();
        assert_eq!(m.project_splits().get("k8s"), Some(&Split::Test));
        assert!(parse_manifest(&manifest_json(&good, "../etc/passwd")).is_err());
        assert!(parse_manifest(&manifest_json(&good, "/abs/terms.jsonl")).is_err());
        assert!(parse_manifest(&manifest_json("xyz", "terms.jsonl")).is_err());
        assert!(parse_manifest(&manifest_json(&"A".repeat(64), "terms.jsonl")).is_err());
        let dup = manifest_json(&good, "terms.jsonl").replace(
            r#""split":"test"}],"#,
            r#""split":"test"},{"project":"k8s","repo_url":"u","commit":"c","license":"MIT","split":"dev"}],"#,
        );
        assert_ne!(
            dup,
            manifest_json(&good, "terms.jsonl"),
            "fixture edit must apply"
        );
        let err = parse_manifest(&dup).unwrap_err();
        assert!(err.message.contains("k8s"), "{}", err.message);
    }

    #[test]
    fn sha256_known_vector() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn verify_detects_mismatch_and_missing_files() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("terms.jsonl"), TERM_OK).unwrap();
        let m = parse_manifest(&manifest_json(
            &sha256_hex(TERM_OK.as_bytes()),
            "terms.jsonl",
        ))
        .unwrap();
        assert_eq!(
            verify_manifest_files(&m, dir.path()).unwrap(),
            vec!["terms.jsonl"]
        );
        let wrong = parse_manifest(&manifest_json(&"0".repeat(64), "terms.jsonl")).unwrap();
        let err = verify_manifest_files(&wrong, dir.path()).unwrap_err();
        assert!(err.message.contains("sha256 mismatch"), "{}", err.message);
        let missing = parse_manifest(&manifest_json(&"0".repeat(64), "nope.jsonl")).unwrap();
        assert_eq!(
            verify_manifest_files(&missing, dir.path())
                .unwrap_err()
                .code,
            ErrorCode::NotFound
        );
    }

    #[test]
    fn load_dataset_requires_pinned_files() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join(TERMS_FILE), TERM_OK).unwrap();
        std::fs::write(dir.path().join(CONVERSION_FILE), CASE_OK).unwrap();
        // only terms.jsonl is pinned → conversion.jsonl must be rejected
        let only_terms = manifest_json(&sha256_hex(TERM_OK.as_bytes()), TERMS_FILE);
        std::fs::write(dir.path().join(MANIFEST_FILE), &only_terms).unwrap();
        let err = load_dataset(dir.path()).unwrap_err();
        assert!(err.message.contains(CONVERSION_FILE), "{}", err.message);

        let both = only_terms.replace(
            r#""sha256":{"#,
            &format!(
                r#""sha256":{{"{CONVERSION_FILE}":"{}","#,
                sha256_hex(CASE_OK.as_bytes())
            ),
        );
        std::fs::write(dir.path().join(MANIFEST_FILE), both).unwrap();
        let ds = load_dataset(dir.path()).unwrap();
        assert_eq!(ds.terms.len(), 1);
        assert_eq!(ds.conversion.len(), 1);
    }
}
