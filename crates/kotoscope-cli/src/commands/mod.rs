//! Command implementations. Each module exposes `run`.

pub mod benchmark;
pub mod context;
pub mod dictionary;
pub mod doctor;
pub mod init;
pub mod learning;
pub mod lookup;
pub mod purge;
pub mod scan;

use crate::config::Config;
use crate::paths::{create_private_dir, DataPaths};
use crate::state::State;
use kotoscope_core::{ActiveContext, AppId, InputSensitivity, KotoError, Layer, ProjectId, Result};
use kotoscope_dictionary::Store;
use std::path::{Path, PathBuf};

/// Open (creating if needed) the dictionary database.
pub fn open_store(p: &DataPaths) -> Result<Store> {
    create_private_dir(&p.root)?;
    Store::open(&p.database())
}

/// Load config.toml, requiring `kotoscope init` to have run.
pub fn load_config(p: &DataPaths) -> Result<Config> {
    p.require_initialized()?;
    Config::parse(&std::fs::read_to_string(p.config())?)
}

/// The context used by CLI lookups / exports. The CLI is an explicit user action on the
/// user's own terminal, so the field is treated as normal (learning is never done by the CLI).
pub fn active_context(state: &State, cfg: &Config) -> ActiveContext {
    ActiveContext {
        project: state.active_project.clone(),
        app: state.app.as_deref().map(AppId::normalized),
        role: cfg.role(),
        document: None,
        sensitivity: InputSensitivity::Normal,
    }
}

pub fn load_state(p: &DataPaths) -> Result<State> {
    State::load(&p.state())
}

pub fn parse_project_id(s: &str) -> Result<ProjectId> {
    ProjectId::new(s)
}

pub fn parse_layer(s: &str) -> Result<Layer> {
    Layer::parse(s)
}

/// Canonical absolute path (resolves symlinks and `..`). Paths that do not exist are an error.
pub fn canonical_dir(path: &Path) -> Result<PathBuf> {
    let c = std::fs::canonicalize(path)
        .map_err(|e| KotoError::not_found(format!("{}: {e}", path.display())).with_source(e))?;
    if !c.is_dir() {
        return Err(KotoError::invalid_input(format!(
            "{} is not a directory",
            c.display()
        )));
    }
    Ok(strip_verbatim(c))
}

/// Remove the Windows `\\?\` verbatim prefix so stored roots compare with user paths.
fn strip_verbatim(p: PathBuf) -> PathBuf {
    let s = p.to_string_lossy();
    match s.strip_prefix(r"\\?\") {
        Some(rest) if !rest.starts_with("UNC\\") => PathBuf::from(rest),
        _ => p,
    }
}

pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// All entries visible in `ctx`: stored layers (project, app, user, ...) plus the built-in
/// role dictionary of the effective role.
pub fn entries_for_context(
    store: &Store,
    ctx: &ActiveContext,
) -> Result<Vec<kotoscope_core::DictEntry>> {
    let layers = kotoscope_profiles::active_layers(ctx);
    let mut entries = store.entries_for_layers(&layers)?;
    if let Some(role) = ctx.role {
        entries.extend(kotoscope_profiles::role_dictionary(role));
    }
    Ok(entries)
}

/// Learned selection counts for one reading, as a ranking history.
pub struct StoreHistory {
    counts: std::collections::HashMap<String, u32>,
    reading: String,
}

impl StoreHistory {
    pub fn load(store: &Store, ctx: &ActiveContext, reading: &str) -> Result<Self> {
        Ok(Self {
            counts: store.selection_counts(ctx, reading)?.into_iter().collect(),
            reading: reading.to_string(),
        })
    }
}

impl kotoscope_ranking::SelectionHistory for StoreHistory {
    fn count(&self, reading: &str, surface: &str) -> u32 {
        if reading == self.reading {
            self.counts.get(surface).copied().unwrap_or(0)
        } else {
            0
        }
    }
}
