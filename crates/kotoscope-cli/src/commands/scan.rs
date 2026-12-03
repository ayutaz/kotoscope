use super::{canonical_dir, load_config, load_state, now_ms, open_store};
use crate::cli::ScanArgs;
use crate::commands::init::role_name;
use crate::config::Config;
use crate::output::{emit, OutputOpts};
use crate::paths::DataPaths;
use kotoscope_core::{DictEntry, KotoError, ProjectId, Result, Role};
use kotoscope_dictionary::{ProjectRecord, Store};
use kotoscope_indexer::GitOptions;
use kotoscope_pipeline::{build_project_entries, sync_project, PipelineOptions, Timings};
use kotoscope_reading::ReadingGenerator;
use kotoscope_security::ScanPolicy;
use serde::Serialize;
use std::path::Path;

#[derive(Serialize)]
struct TopTerm {
    surface: String,
    readings: Vec<String>,
    kind: String,
    score: f32,
}

#[derive(Serialize)]
struct ScanView {
    project: String,
    root: String,
    dry_run: bool,
    regenerated: bool,
    files_indexed: usize,
    files_skipped: usize,
    documents: usize,
    terms: usize,
    entries: usize,
    unreadable: usize,
    /// Generic words left to the base IME (they shadow a common katakana loanword).
    left_to_base_ime: usize,
    added: usize,
    updated: usize,
    removed: usize,
    unchanged: usize,
    preserved_user_edits: usize,
    layer_version: Option<u64>,
    timings: Option<Timings>,
    total_ms: u64,
    top: Vec<TopTerm>,
}

pub fn pipeline_options(cfg: &Config, role: Option<Role>, no_git: bool) -> PipelineOptions {
    let policy = ScanPolicy {
        max_file_bytes: cfg.scan.max_file_bytes,
        max_files: cfg.scan.max_files,
        exclude: cfg.scan.exclude.clone(),
        ..ScanPolicy::default()
    };
    PipelineOptions {
        policy,
        git: GitOptions {
            include_history: cfg.scan.include_git_history && !no_git,
            max_commits: cfg.scan.max_commits,
            include_working_diff: cfg.scan.include_working_diff && !no_git,
        },
        max_terms: cfg.scan.max_terms,
        role: role.or_else(|| cfg.role()),
        ..PipelineOptions::default()
    }
}

/// Pick the project id: explicit `--id`, else the project already registered for this root,
/// else a slug of the directory name. An explicit id registered for another root is a conflict.
fn resolve_id(store: &Store, root: &Path, explicit: Option<&str>) -> Result<ProjectId> {
    let root_s = root.to_string_lossy();
    let projects = store.list_projects()?;
    if let Some(id) = explicit {
        let id = ProjectId::new(id)?;
        if let Some(p) = projects.iter().find(|p| p.id == id) {
            if p.root != root_s {
                return Err(KotoError::conflict(format!(
                    "project id {id} is already registered for {}",
                    p.root
                )));
            }
        }
        return Ok(id);
    }
    if let Some(p) = projects.iter().find(|p| p.root == root_s) {
        return Ok(p.id.clone());
    }
    let name = root
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let base = ProjectId::slugify(&name);
    let mut id = base.clone();
    let mut n = 2;
    while projects.iter().any(|p| p.id == id) {
        id = ProjectId::new(&format!(
            "{}-{n}",
            base.as_str().chars().take(60).collect::<String>()
        ))?;
        n += 1;
    }
    Ok(id)
}

fn top_terms(entries: &[DictEntry], n: usize) -> Vec<TopTerm> {
    let mut v: Vec<&DictEntry> = entries.iter().collect();
    v.sort_by(|a, b| {
        b.weight
            .total_cmp(&a.weight)
            .then_with(|| a.surface.cmp(&b.surface))
    });
    v.into_iter()
        .take(n)
        .map(|e| TopTerm {
            surface: e.surface.clone(),
            readings: e.readings.iter().map(|r| r.kana.clone()).collect(),
            kind: e.kind.as_str().to_string(),
            score: e.weight,
        })
        .collect()
}

pub fn run(p: &DataPaths, o: OutputOpts, a: ScanArgs) -> Result<()> {
    let cfg = load_config(p)?;
    let root = canonical_dir(&a.path)?;
    let store = open_store(p)?;
    let id = resolve_id(&store, &root, a.id.as_deref())?;
    let role = a.role.and_then(|r| Role::parse(role_name(r)));
    let opts = pipeline_options(&cfg, role, a.no_git);
    let gen = ReadingGenerator::new();

    let view = if a.dry_run {
        let b = build_project_entries(&id, &root, &opts, &gen)?;
        ScanView {
            project: id.to_string(),
            root: root.display().to_string(),
            dry_run: true,
            regenerated: false,
            files_indexed: b.files_indexed,
            files_skipped: b.files_skipped,
            documents: b.documents,
            terms: b.terms.len(),
            entries: b.entries.len(),
            unreadable: b.unreadable.len(),
            left_to_base_ime: b.shadowed.len(),
            added: 0,
            updated: 0,
            removed: 0,
            unchanged: 0,
            preserved_user_edits: 0,
            layer_version: None,
            top: top_terms(&b.entries, a.show),
            total_ms: b.timings.scan_ms + b.timings.extract_ms + b.timings.reading_ms,
            timings: Some(b.timings),
        }
    } else {
        let existing = store.get_project(&id)?;
        let name = root
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| id.to_string());
        store.upsert_project(&ProjectRecord {
            id: id.clone(),
            name,
            root: root.to_string_lossy().to_string(),
            role: role.or(existing.as_ref().and_then(|e| e.role)),
            created_at: existing
                .as_ref()
                .map(|e| e.created_at)
                .unwrap_or_else(now_ms),
            updated_at: now_ms(),
        })?;
        let r = sync_project(&store, &id, &root, &opts, &gen, !a.full)?;
        if a.activate {
            let mut st = load_state(p)?;
            st.active_project = Some(id.clone());
            st.source = Some("manual".into());
            st.touch();
            st.save(&p.state())?;
        }
        let stored = store.entries(&kotoscope_core::Layer::project(id.as_str()))?;
        let g = r.generation.as_ref();
        let b = r.build.as_ref();
        ScanView {
            project: id.to_string(),
            root: root.display().to_string(),
            dry_run: false,
            regenerated: r.regenerated,
            files_indexed: b.map(|b| b.files_indexed).unwrap_or(0),
            files_skipped: b.map(|b| b.files_skipped).unwrap_or(0),
            documents: b.map(|b| b.documents).unwrap_or(0),
            terms: b.map(|b| b.terms.len()).unwrap_or(0),
            entries: stored.iter().filter(|e| e.enabled).count(),
            unreadable: b.map(|b| b.unreadable.len()).unwrap_or(0),
            left_to_base_ime: b.map(|b| b.shadowed.len()).unwrap_or(0),
            added: g.map(|g| g.added).unwrap_or(0),
            updated: g.map(|g| g.updated).unwrap_or(0),
            removed: g.map(|g| g.removed).unwrap_or(0),
            unchanged: g.map(|g| g.unchanged).unwrap_or(0),
            preserved_user_edits: g.map(|g| g.preserved).unwrap_or(0),
            layer_version: g.map(|g| g.version),
            timings: b.map(|b| b.timings.clone()),
            total_ms: r.total_ms,
            top: top_terms(&stored, a.show),
        }
    };

    emit(o, &view, || {
        let mut s = String::new();
        if view.dry_run {
            s.push_str(&format!("[dry run] {} ({})\n", view.project, view.root));
        } else if !view.regenerated {
            s.push_str(&format!(
                "{}: no changes since the last scan ({} ms)\n",
                view.project, view.total_ms
            ));
        } else {
            s.push_str(&format!(
                "{}: {} files → {} terms → {} entries (+{} ~{} -{} ={}, {} user edits kept) in {} ms\n",
                view.project,
                view.files_indexed,
                view.terms,
                view.entries,
                view.added,
                view.updated,
                view.removed,
                view.unchanged,
                view.preserved_user_edits,
                view.total_ms
            ));
        }
        if view.unreadable > 0 {
            s.push_str(&format!(
                "  {} terms had no reading and were skipped\n",
                view.unreadable
            ));
        }
        if view.left_to_base_ime > 0 {
            s.push_str(&format!(
                "  {} generic words were left to the base IME (common katakana loanwords)\n",
                view.left_to_base_ime
            ));
        }
        for (i, t) in view.top.iter().enumerate() {
            s.push_str(&format!(
                "{:>3}. {:<28} {:<36} {}\n",
                i + 1,
                t.surface,
                t.readings.join(", "),
                t.kind
            ));
        }
        s.trim_end().to_string()
    });
    Ok(())
}
