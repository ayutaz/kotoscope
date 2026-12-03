//! `kotoscope benchmark run`: reproducible KotoScope-Bench evaluation.
//!
//! Suites:
//! - `reading`: reading generation vs. gold readings (`terms.jsonl`), split in/out of lexicon.
//! - `extraction`: terms extracted from each project's *code* repository vs. the terms people
//!   wrote in that project's Japanese documentation (a different repository, never scanned).
//! - `terms`: project-term input — type the gold reading, is the gold surface ranked first?
//!   Engines: role dictionary only / project dictionary (same project) / another project's
//!   dictionary (misfire check). Evaluated per project, then merged.
//!
//! General kana-kanji conversion (`conversion.jsonl`) needs a full conversion engine and is
//! evaluated with the azooKey `anco` harness (`benchmarks/azookey/`), using the per-project
//! dictionaries this command writes to `<output>/dictionaries/`.

use crate::cli::{BenchmarkCmd, BenchmarkRunArgs, BenchmarkScoreArgs};
use crate::output::{emit, OutputOpts};
use crate::paths::DataPaths;
use kotoscope_bench::dataset::{load_dataset, Category, ConversionCase, Split, TermGold};
use kotoscope_bench::eval::{
    evaluate_conversion_with, evaluate_extraction, evaluate_reading_with, merge_conversion_reports,
    ConversionConfig, ConversionEngine, ConversionReport, ReadingConfig,
};
use kotoscope_bench::leak::{
    check_dictionary_provenance, check_split_leaks, DictionaryProvenance, EvalSetting,
};
use kotoscope_bench::report::{
    conversion_cases_csv, BenchReport, DatasetRef, Environment, RunInfo,
};
use kotoscope_core::{
    ActiveContext, DictEntry, InputSensitivity, KotoError, Layer, ProjectId, Result, Role,
};
use kotoscope_indexer::GitOptions;
use kotoscope_pipeline::{build_project_entries, PipelineOptions};
use kotoscope_ranking::{CandidateIndex, MatchMode, NoHistory, RankingConfig};
use kotoscope_reading::ReadingGenerator;
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Instant;

const ALL_SUITES: [&str; 3] = ["reading", "extraction", "terms"];

/// Candidate engine backed by KotoScope's ranking index (exact matches, then predictions).
struct IndexEngine {
    name: String,
    index: CandidateIndex,
    ctx: ActiveContext,
    cfg: RankingConfig,
}

impl ConversionEngine for IndexEngine {
    fn name(&self) -> &str {
        &self.name
    }
    fn convert(&mut self, input: &str, _left: Option<&str>) -> Vec<String> {
        let mut out: Vec<String> = self
            .index
            .lookup(
                input,
                MatchMode::Exact,
                &self.ctx,
                &NoHistory,
                &self.cfg,
                10,
            )
            .into_iter()
            .map(|c| c.surface)
            .collect();
        if out.len() < 10 {
            for c in self.index.lookup(
                input,
                MatchMode::Prefix,
                &self.ctx,
                &NoHistory,
                &self.cfg,
                10,
            ) {
                if out.len() >= 10 {
                    break;
                }
                if !out.contains(&c.surface) {
                    out.push(c.surface);
                }
            }
        }
        out
    }
}

fn ctx_for(project: Option<&ProjectId>) -> ActiveContext {
    ActiveContext {
        project: project.cloned(),
        app: None,
        role: Some(Role::Engineer),
        document: None,
        sensitivity: InputSensitivity::Normal,
    }
}

/// Fixed options so results do not depend on the user's config.
fn bench_pipeline_options() -> PipelineOptions {
    PipelineOptions {
        git: GitOptions {
            include_history: false,
            max_commits: 0,
            include_working_diff: false,
        },
        role: Some(Role::Engineer),
        ..PipelineOptions::default()
    }
}

fn term_cases(terms: &[&TermGold]) -> Vec<ConversionCase> {
    terms
        .iter()
        .map(|t| ConversionCase {
            id: t.id.clone(),
            category: Category::ProjectTerms,
            project: Some(t.project.clone()),
            split: t.split,
            input: t.readings[0].clone(),
            left_context: None,
            expected: vec![t.surface.clone()],
            annotation: t.annotation.as_str().to_string(),
            source: "terms.jsonl".into(),
        })
        .collect()
}

#[derive(Serialize)]
struct ProjectBuild {
    project: String,
    root: String,
    files_indexed: usize,
    terms: usize,
    entries: usize,
    build_ms: u64,
}

#[derive(Serialize)]
struct RunSummary {
    output: String,
    split: String,
    publishable: bool,
    projects_evaluated: Vec<String>,
    projects_missing_sources: Vec<String>,
    builds: Vec<ProjectBuild>,
    headline: BTreeMap<String, serde_json::Value>,
}

/// Script class of a gold surface. Katakana loanwords are already handled by ordinary IMEs,
/// so results are reported separately from ASCII (code / product) terms.
fn script_of(surface: &str) -> &'static str {
    if surface.chars().all(|c| c.is_ascii_graphic() || c == ' ') {
        "ascii"
    } else if surface
        .chars()
        .all(|c| matches!(c, '\u{30A1}'..='\u{30FA}' | 'ー' | '・'))
    {
        "katakana"
    } else {
        "other"
    }
}

/// `script → (cases, top-1 hits)` for a conversion report.
fn top1_by_script(r: &ConversionReport) -> BTreeMap<&'static str, (usize, usize)> {
    let mut m: BTreeMap<&'static str, (usize, usize)> = BTreeMap::new();
    for c in &r.cases {
        let Some(first) = c.expected.first() else {
            continue;
        };
        let e = m.entry(script_of(first)).or_default();
        e.0 += 1;
        e.1 += usize::from(c.rank == Some(1));
    }
    m
}

fn git_commit() -> Option<String> {
    let out = std::process::Command::new("git")
        .args(["rev-parse", "HEAD"])
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn cpu_model() -> Option<String> {
    if cfg!(target_os = "macos") {
        let out = std::process::Command::new("sysctl")
            .args(["-n", "machdep.cpu.brand_string"])
            .output()
            .ok()?;
        return out
            .status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string());
    }
    None
}

fn write(path: &Path, text: &str) -> Result<()> {
    std::fs::write(path, text).map_err(KotoError::from)
}

pub fn run(_p: &DataPaths, o: OutputOpts, cmd: BenchmarkCmd) -> Result<()> {
    match cmd {
        BenchmarkCmd::Run(a) => run_bench(o, a),
        BenchmarkCmd::Score(a) => run_score(o, a),
    }
}

fn parse_split(s: &str) -> Result<Split> {
    match s {
        "dev" => Ok(Split::Dev),
        "test" => Ok(Split::Test),
        s => Err(KotoError::invalid_input(format!(
            "split must be dev or test, not {s:?}"
        ))),
    }
}

/// Normalized candidate file written by the anco adapter (python/src/kotoscope_tools/anco).
#[derive(serde::Deserialize)]
struct CandidateFile {
    engine: String,
    condition: String,
    results: Vec<CandidateRow>,
}

#[derive(serde::Deserialize)]
struct CandidateRow {
    id: String,
    candidates: Vec<String>,
}

/// Replays precomputed candidates. The evaluator calls `convert` exactly once per case, in
/// case order, when KSR is disabled; any other call pattern is recorded as a mismatch and
/// turns the run into an error instead of silently scoring the wrong candidates.
struct ReplayEngine {
    name: String,
    queue: std::collections::VecDeque<(String, Vec<String>)>,
    mismatch: Option<String>,
}

impl ConversionEngine for ReplayEngine {
    fn name(&self) -> &str {
        &self.name
    }
    fn convert(&mut self, input: &str, _left: Option<&str>) -> Vec<String> {
        match self.queue.pop_front() {
            Some((expected_input, c)) if expected_input == input => c,
            Some((expected_input, _)) => {
                self.mismatch
                    .get_or_insert(format!("expected input {expected_input:?}, got {input:?}"));
                Vec::new()
            }
            None => {
                self.mismatch
                    .get_or_insert("more conversions than cases".into());
                Vec::new()
            }
        }
    }
}

fn run_score(o: OutputOpts, a: BenchmarkScoreArgs) -> Result<()> {
    let split = parse_split(&a.split)?;
    let ds = load_dataset(&a.dataset)?;
    let by_id: BTreeMap<&str, &ConversionCase> =
        ds.conversion.iter().map(|c| (c.id.as_str(), c)).collect();
    let mut files = Vec::new();
    for path in &a.candidates {
        let text = std::fs::read_to_string(path)?;
        let f: CandidateFile = serde_json::from_str(&text).map_err(|e| {
            KotoError::invalid_input(format!("{}: not a candidate file: {e}", path.display()))
        })?;
        files.push(f);
    }
    // Case set: ids of the first file, in dataset order. Every file must match it exactly.
    let ids: std::collections::BTreeSet<&str> =
        files[0].results.iter().map(|r| r.id.as_str()).collect();
    if ids.is_empty() {
        return Err(KotoError::invalid_input("candidate file has no results"));
    }
    for f in &files[1..] {
        let other: std::collections::BTreeSet<&str> =
            f.results.iter().map(|r| r.id.as_str()).collect();
        if other != ids {
            return Err(KotoError::invalid_input(format!(
                "{}/{} covers different cases than {}/{}",
                f.engine, f.condition, files[0].engine, files[0].condition
            )));
        }
    }
    let mut cases: Vec<ConversionCase> = Vec::new();
    for c in &ds.conversion {
        if ids.contains(c.id.as_str()) {
            cases.push(c.clone());
        }
    }
    // Ids may carry an `@<project>` suffix (general cases re-run with a project dictionary).
    for id in &ids {
        if by_id.contains_key(id) {
            continue;
        }
        let (base, project) = id.rsplit_once('@').ok_or_else(|| {
            KotoError::invalid_input(format!("case {id:?} is not in the dataset"))
        })?;
        let c = by_id.get(base).ok_or_else(|| {
            KotoError::invalid_input(format!("case {id:?} is not in the dataset"))
        })?;
        let mut c = (*c).clone();
        c.id = (*id).to_string();
        c.project = Some(project.to_string());
        cases.push(c);
    }
    if let Some(c) = cases.iter().find(|c| c.split != split) {
        return Err(KotoError::invalid_input(format!(
            "case {} belongs to the {} split, not {}",
            c.id,
            c.split.as_str(),
            a.split
        )));
    }
    let cfg = ConversionConfig {
        keystroke_model: None,
        ..ConversionConfig::default()
    };
    let mut env = Environment::detect();
    env.cpu_model = cpu_model();
    let mut report = BenchReport::new(
        env,
        RunInfo {
            label: Some(format!("kotoscope benchmark score --split {}", a.split)),
            git_commit: git_commit(),
            dataset: Some(DatasetRef::from(&ds.manifest)),
        },
    );
    report.leak_check = Some(check_split_leaks(
        &ds.terms,
        &ds.conversion,
        Some(&ds.manifest),
    ));
    let mut reports = Vec::new();
    for f in files {
        let mut by_case: BTreeMap<String, Vec<String>> = f
            .results
            .into_iter()
            .map(|r| (r.id, r.candidates))
            .collect();
        let queue = cases
            .iter()
            .map(|c| (c.input.clone(), by_case.remove(&c.id).unwrap_or_default()))
            .collect();
        let mut engine = ReplayEngine {
            name: format!("{}/{}", f.engine, f.condition),
            queue,
            mismatch: None,
        };
        let r = evaluate_conversion_with(&cases, &mut engine, &cfg)?;
        if let Some(m) = engine.mismatch {
            return Err(KotoError::internal(format!("replay out of order: {m}")));
        }
        reports.push(r);
    }
    if let Some(base) = &a.baseline {
        if !reports.iter().any(|r| &r.engine == base) {
            return Err(KotoError::invalid_input(format!(
                "baseline {base:?} is not one of the scored engines"
            )));
        }
        if reports.len() > 1 {
            report.comparison = Some(kotoscope_bench::eval::compare_conversion_reports(
                &reports, base,
            )?);
        }
    }
    let output = a.output.clone().unwrap_or_else(|| {
        PathBuf::from(format!(
            "benchmarks/results/local/score-{}-{}",
            a.split,
            std::process::id()
        ))
    });
    std::fs::create_dir_all(&output)?;
    for r in &reports {
        write(
            &output.join(format!("cases-{}.csv", r.engine.replace('/', "_"))),
            &conversion_cases_csv(r)?,
        )?;
    }
    let mut headline = BTreeMap::new();
    for r in &reports {
        headline.insert(
            format!("top1[{}]", r.engine),
            serde_json::json!(r.overall.top_k.get(&1)),
        );
        headline.insert(
            format!("mrr[{}]", r.engine),
            serde_json::json!(r.overall.mrr),
        );
    }
    report.conversion = reports;
    write(&output.join("report.json"), &report.to_json()?)?;
    write(&output.join("report.md"), &report.to_markdown())?;
    let summary = serde_json::json!({
        "output": output.display().to_string(),
        "split": a.split,
        "cases": cases.len(),
        "publishable": report.is_publishable(),
        "headline": headline,
    });
    emit(o, &summary, || {
        let mut s = format!("scored {} cases → {}\n", cases.len(), output.display());
        for (k, v) in &headline {
            s.push_str(&format!("  {k:<48} {v}\n"));
        }
        s.trim_end().to_string()
    });
    Ok(())
}

fn run_bench(o: OutputOpts, a: BenchmarkRunArgs) -> Result<()> {
    let split = parse_split(&a.split)?;
    let suites: Vec<String> = if a.suite.is_empty() {
        ALL_SUITES.iter().map(|s| s.to_string()).collect()
    } else {
        for s in &a.suite {
            if !ALL_SUITES.contains(&s.as_str()) {
                return Err(KotoError::invalid_input(format!(
                    "unknown suite {s:?}; use {}",
                    ALL_SUITES.join(", ")
                )));
            }
        }
        a.suite.clone()
    };
    let ds = load_dataset(&a.dataset)?;
    let sources = a
        .sources
        .clone()
        .unwrap_or_else(|| PathBuf::from("datasets/cache/code"));
    let output = a.output.clone().unwrap_or_else(|| {
        PathBuf::from(format!(
            "benchmarks/results/local/{}-{}",
            a.split,
            std::process::id()
        ))
    });
    std::fs::create_dir_all(output.join("dictionaries"))?;

    let mut env = Environment::detect();
    env.cpu_model = cpu_model();
    let mut report = BenchReport::new(
        env,
        RunInfo {
            label: Some(format!("kotoscope benchmark run --split {}", a.split)),
            git_commit: git_commit(),
            dataset: Some(DatasetRef::from(&ds.manifest)),
        },
    );
    report.leak_check = Some(check_split_leaks(
        &ds.terms,
        &ds.conversion,
        Some(&ds.manifest),
    ));
    let project_splits = ds.manifest.project_splits();

    let terms: Vec<&TermGold> = ds.terms.iter().filter(|t| t.split == split).collect();
    let gen = ReadingGenerator::new();
    let mut headline = BTreeMap::new();

    if suites.iter().any(|s| s == "reading") {
        let owned: Vec<TermGold> = terms.iter().map(|t| (*t).clone()).collect();
        let lex = |s: &str| gen.lexicon_contains(s);
        let r = evaluate_reading_with(
            &owned,
            |s| gen.generate(s).into_iter().map(|r| r.kana).collect(),
            Some(&lex),
            &ReadingConfig {
                method: "kotoscope-reading".into(),
                k_values: vec![1, 3, 5],
            },
        )?;
        headline.insert(
            "reading_top1".into(),
            serde_json::json!(r.overall.top_k.get(&1)),
        );
        headline.insert(
            "reading_top1_out_of_lexicon".into(),
            serde_json::json!(r
                .by_lexicon
                .get("out_of_lexicon")
                .and_then(|s| s.top_k.get(&1))),
        );
        report.reading.push(r);
    }

    // Build per-project dictionaries from code repositories.
    let mut projects: Vec<String> = terms.iter().map(|t| t.project.clone()).collect();
    projects.sort();
    projects.dedup();
    let mut missing = Vec::new();
    let mut built: BTreeMap<String, (ProjectId, Vec<DictEntry>, Vec<String>)> = BTreeMap::new();
    let mut builds = Vec::new();
    let needs_build = suites.iter().any(|s| s == "extraction" || s == "terms");
    if needs_build {
        let opts = bench_pipeline_options();
        for proj in &projects {
            let root = sources.join(proj);
            if !root.is_dir() {
                missing.push(proj.clone());
                continue;
            }
            let pid = ProjectId::new(proj)?;
            let t = Instant::now();
            let b = build_project_entries(&pid, &root, &opts, &gen)?;
            builds.push(ProjectBuild {
                project: proj.clone(),
                root: root.display().to_string(),
                files_indexed: b.files_indexed,
                terms: b.terms.len(),
                entries: b.entries.len(),
                build_ms: t.elapsed().as_millis() as u64,
            });
            // KotoScope JSONL for the anco harness.
            let store = kotoscope_dictionary::Store::open_in_memory()?;
            store.apply_generation(
                &Layer::project(proj),
                &b.entries,
                kotoscope_pipeline::GENERATOR,
            )?;
            let mut buf = Vec::new();
            store.export_jsonl(&[Layer::project(proj)], &mut buf)?;
            std::fs::write(
                output.join("dictionaries").join(format!("{proj}.jsonl")),
                buf,
            )?;
            let predicted: Vec<String> = b.terms.iter().map(|t| t.surface.clone()).collect();
            built.insert(proj.clone(), (pid, b.entries, predicted));
        }
    }

    if suites.iter().any(|s| s == "extraction") {
        for (proj, (_, _, predicted)) in &built {
            let gold: Vec<TermGold> = terms
                .iter()
                .filter(|t| &t.project == proj)
                .map(|t| (*t).clone())
                .collect();
            let mut r = evaluate_extraction(&gold, predicted, &[50, 100, 500])?;
            r.system = format!("kotoscope-context[{proj}]");
            report.extraction.push(r);
        }
        let (tp, g): (usize, usize) = report
            .extraction
            .iter()
            .map(|r| (r.prf.true_positives, r.gold_terms))
            .fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
        if g > 0 {
            headline.insert(
                "extraction_recall_micro".into(),
                serde_json::json!(tp as f64 / g as f64),
            );
        }
    }

    if suites.iter().any(|s| s == "terms") && !built.is_empty() {
        let cfg = ConversionConfig::default();
        let role_entries = kotoscope_profiles::role_dictionary(Role::Engineer);
        let names: Vec<String> = built.keys().cloned().collect();
        let (mut role_parts, mut proj_parts, mut cross_parts) =
            (Vec::new(), Vec::new(), Vec::new());
        for (i, proj) in names.iter().enumerate() {
            let pterms: Vec<&TermGold> = terms
                .iter()
                .copied()
                .filter(|t| &t.project == proj)
                .collect();
            let cases = term_cases(&pterms);
            if cases.is_empty() {
                continue;
            }
            let (pid, entries, _) = &built[proj];
            let mut role_only = IndexEngine {
                name: "role-only".into(),
                index: CandidateIndex::build(role_entries.clone()),
                ctx: ctx_for(None),
                cfg: RankingConfig::default(),
            };
            role_parts.push(evaluate_conversion_with(&cases, &mut role_only, &cfg)?);

            let mut with_project = IndexEngine {
                name: "kotoscope-project".into(),
                index: CandidateIndex::build(
                    entries.iter().cloned().chain(role_entries.iter().cloned()),
                ),
                ctx: ctx_for(Some(pid)),
                cfg: RankingConfig::default(),
            };
            proj_parts.push(evaluate_conversion_with(&cases, &mut with_project, &cfg)?);
            report.provenance.push({
                let prov = DictionaryProvenance::new(
                    EvalSetting::SameProject,
                    format!("project[{proj}]"),
                    std::slice::from_ref(proj),
                    &cases,
                );
                let chk = check_dictionary_provenance(&prov, &project_splits);
                (prov, chk)
            });

            if names.len() > 1 {
                let other = &names[(i + 1) % names.len()];
                let (opid, oentries, _) = &built[other];
                let mut cross = IndexEngine {
                    name: "cross-project".into(),
                    index: CandidateIndex::build(
                        oentries.iter().cloned().chain(role_entries.iter().cloned()),
                    ),
                    ctx: ctx_for(Some(opid)),
                    cfg: RankingConfig::default(),
                };
                cross_parts.push(evaluate_conversion_with(&cases, &mut cross, &cfg)?);
                let prov = DictionaryProvenance::new(
                    EvalSetting::CrossProject,
                    format!("project[{other}]→{proj}"),
                    std::slice::from_ref(other),
                    &cases,
                );
                let chk = check_dictionary_provenance(&prov, &project_splits);
                report.provenance.push((prov, chk));
            }
        }
        let mut merged: Vec<ConversionReport> = Vec::new();
        for (name, parts) in [
            ("role-only", role_parts),
            ("kotoscope-project", proj_parts),
            ("cross-project", cross_parts),
        ] {
            if !parts.is_empty() {
                merged.push(merge_conversion_reports(name, parts)?);
            }
        }
        for r in &merged {
            headline.insert(
                format!("terms_top1[{}]", r.engine),
                serde_json::json!(r.overall.top_k.get(&1)),
            );
            headline.insert(
                format!("terms_mrr[{}]", r.engine),
                serde_json::json!(r.overall.mrr),
            );
            for (script, (n, hits)) in top1_by_script(r) {
                headline.insert(
                    format!("terms_top1_{script}[{}]", r.engine),
                    serde_json::json!(hits as f64 / n as f64),
                );
                headline.insert(format!("terms_cases_{script}"), serde_json::json!(n));
            }
            if let Some(l) = &r.overall.latency {
                headline.insert(
                    format!("lookup_latency[{}]", r.engine),
                    serde_json::to_value(l).unwrap_or_default(),
                );
            }
            write(
                &output.join(format!("cases-{}.csv", r.engine)),
                &conversion_cases_csv(r)?,
            )?;
        }
        if let Some(base) = merged.iter().position(|r| r.engine == "role-only") {
            report.comparison = Some(kotoscope_bench::eval::compare_conversion_reports(
                &merged,
                &merged[base].engine,
            )?);
        }
        report.conversion = merged;
    }

    write(&output.join("report.json"), &report.to_json()?)?;
    write(&output.join("report.md"), &report.to_markdown())?;

    let summary = RunSummary {
        output: output.display().to_string(),
        split: a.split.clone(),
        publishable: report.is_publishable(),
        projects_evaluated: built.keys().cloned().collect(),
        projects_missing_sources: missing,
        builds,
        headline,
    };
    emit(o, &summary, || {
        let mut s = format!(
            "KotoScope-Bench ({} split) → {}\n  publishable (leak checks clean): {}\n",
            summary.split, summary.output, summary.publishable
        );
        if !summary.projects_missing_sources.is_empty() {
            s.push_str(&format!(
                "  skipped (no code checkout; run scripts/fetch-bench-sources.sh, or the project has no\n   code repository separate from the documentation the gold terms came from): {}\n",
                summary.projects_missing_sources.join(", ")
            ));
        }
        for (k, v) in &summary.headline {
            s.push_str(&format!("  {k:<40} {v}\n"));
        }
        s.trim_end().to_string()
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::script_of;

    #[test]
    fn classifies_scripts() {
        assert_eq!(script_of("GitHub Actions"), "ascii");
        assert_eq!(script_of("getCollection()"), "ascii");
        assert_eq!(script_of("コンポーネント"), "katakana");
        assert_eq!(script_of("ヴィジュアル・エディター"), "katakana");
        assert_eq!(script_of("受注管理"), "other");
        assert_eq!(script_of("Vueコンポーネント"), "other");
    }
}
