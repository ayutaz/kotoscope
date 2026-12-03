//! State shared by every session: dictionaries (immutable index snapshots), learned
//! selections, the database handle and the configuration.

use crate::files::{canonical_hint_dir, load_active_project, DataFiles, EngineConfig};
use crate::history::{self, Histories, SelectionsMark};
use crate::EngineOptions;
use kotoscope_core::kana::{normalize_reading, normalize_surface};
use kotoscope_core::{ActiveContext, DictEntry, Layer, ProjectId, Reading, Result};
use kotoscope_dictionary::Store;
use kotoscope_protocol::{CandidateDto, LookupMode};
use kotoscope_ranking::{CandidateIndex, MatchMode, NoHistory, RankingConfig, SharedIndex};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};

/// Upper bound of `limit` in one lookup (larger requests are clamped).
pub const MAX_LOOKUP_LIMIT: usize = 200;

/// Lock helpers. A poisoned lock only means another thread panicked while holding it; the
/// protected values (maps, an `Option<Arc<Store>>`) are replaced as a whole and stay
/// consistent, so the engine keeps serving instead of failing every later request.
fn read<T>(l: &RwLock<T>) -> RwLockReadGuard<'_, T> {
    l.read().unwrap_or_else(PoisonError::into_inner)
}
fn write<T>(l: &RwLock<T>) -> RwLockWriteGuard<'_, T> {
    l.write().unwrap_or_else(PoisonError::into_inner)
}
fn lock<T>(l: &Mutex<T>) -> MutexGuard<'_, T> {
    l.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What the loaded index was built from; a different value on `Reload` triggers a rebuild.
#[derive(Debug, Clone, PartialEq, Eq)]
struct DictMark {
    config: EngineConfig,
    /// (layer, entries, enabled entries, version) of every stored layer.
    layers: Vec<(String, usize, usize, u64)>,
}

#[derive(Debug, Default)]
struct Meta {
    dict: Option<DictMark>,
    selections: Option<SelectionsMark>,
    config: EngineConfig,
    entries: u64,
}

pub(crate) struct Core {
    files: DataFiles,
    store: Mutex<Option<Arc<Store>>>,
    kana: SharedIndex,
    /// ASCII spellings (lower-cased surfaces) for modeless English input.
    ascii: SharedIndex,
    history: RwLock<Histories>,
    meta: RwLock<Meta>,
    index_version: AtomicU64,
    reload: Mutex<()>,
    ranking: RankingConfig,
}

/// Dictionaries and learning shared by all sessions of one process. Cheap to clone.
///
/// The Windows server keeps one `SharedEngine` and opens a session ([`crate::Engine`]) per
/// connection; the macOS FFI uses a single [`crate::Engine`].
#[derive(Clone)]
pub struct SharedEngine {
    pub(crate) core: Arc<Core>,
}

impl std::fmt::Debug for SharedEngine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SharedEngine")
            .field("data_dir", &self.core.files.root)
            .field("index_version", &self.index_version())
            .finish_non_exhaustive()
    }
}

impl SharedEngine {
    /// Load the dictionaries of `opts.data_dir`.
    ///
    /// A data directory without a database (KotoScope not initialized yet) is fine: the
    /// engine starts with empty dictionaries (plus the configured role dictionary) and picks
    /// the database up on `Reload`. Nothing is created on open.
    ///
    /// # Errors
    /// An invalid `config.toml` / `state.json` (`parse`, `unsupported`, `invalid_input`), or a
    /// database that cannot be opened (`storage`, `unsupported` for a newer schema).
    pub fn open(opts: EngineOptions) -> Result<Self> {
        let files = DataFiles {
            root: opts.data_dir,
        };
        // Validate state.json up front so a broken file is reported once, at startup.
        load_active_project(&files.state())?;
        let core = Core {
            files,
            store: Mutex::new(None),
            kana: SharedIndex::new(CandidateIndex::default()),
            ascii: SharedIndex::new(CandidateIndex::default()),
            history: RwLock::new(Histories::default()),
            meta: RwLock::new(Meta::default()),
            index_version: AtomicU64::new(0),
            reload: Mutex::new(()),
            ranking: RankingConfig::default(),
        };
        let shared = SharedEngine {
            core: Arc::new(core),
        };
        shared.reload()?;
        Ok(shared)
    }

    /// The data directory.
    pub fn data_dir(&self) -> &Path {
        &self.core.files.root
    }

    /// Incremented every time the candidate index is rebuilt (1 after `open`).
    pub fn index_version(&self) -> u64 {
        self.core.index_version.load(Ordering::Acquire)
    }

    /// Number of dictionary entries in the loaded index (all stored layers plus the role
    /// dictionary of the configured role).
    pub fn entries(&self) -> u64 {
        read(&self.core.meta).entries
    }

    /// Open a new session (one IME client / one text-service connection).
    pub fn session(&self) -> crate::Engine {
        crate::Engine::with_shared(self.clone())
    }

    /// Re-read `config.toml` and the database; rebuild the index only when a layer,
    /// the configured role or the learning switch changed, and reload learned selections
    /// when they changed (e.g. `kotoscope learning reset`). Lookups keep using the previous
    /// snapshot until the new one is published.
    ///
    /// # Errors
    /// The previous snapshot stays in place when anything fails.
    pub fn reload(&self) -> Result<()> {
        let c = &self.core;
        let _serial = lock(&c.reload);
        let config = EngineConfig::load(&c.files.config())?;
        let store = c.existing_store()?;
        let layers = match &store {
            Some(s) => s.list_layers()?,
            None => Vec::new(),
        };
        let mark = DictMark {
            config: config.clone(),
            layers: layers
                .iter()
                .map(|l| (l.layer.to_string(), l.entries, l.enabled_entries, l.version))
                .collect(),
        };
        let sel_mark = match &store {
            Some(_) => Some(history::selections_mark(&c.files.database())?),
            None => None,
        };
        let (dict_changed, sel_changed) = {
            let m = read(&c.meta);
            (
                m.dict.as_ref() != Some(&mark),
                m.selections != sel_mark || m.dict.is_none(),
            )
        };
        if dict_changed {
            let mut entries = match &store {
                Some(s) => {
                    let all: Vec<Layer> = layers.iter().map(|l| l.layer.clone()).collect();
                    s.entries_for_layers(&all)?
                }
                None => Vec::new(),
            };
            if let Some(role) = config.role {
                entries.extend(kotoscope_profiles::role_dictionary(role));
            }
            let count = entries.len() as u64;
            let ascii = ascii_entries(&entries);
            let kana = CandidateIndex::build(entries);
            let ascii = CandidateIndex::build(ascii);
            c.kana.swap(kana);
            c.ascii.swap(ascii);
            let mut m = write(&c.meta);
            m.dict = Some(mark);
            m.config = config;
            m.entries = count;
            c.index_version.fetch_add(1, Ordering::AcqRel);
        }
        if sel_changed {
            let (h, sm) = match &store {
                Some(_) => {
                    let (h, sm) = history::load_all(&c.files.database())?;
                    (h, Some(sm))
                }
                None => (Histories::default(), None),
            };
            *write(&c.history) = h;
            write(&c.meta).selections = sm;
        }
        Ok(())
    }

    pub(crate) fn config(&self) -> EngineConfig {
        read(&self.core.meta).config.clone()
    }

    /// Ranked candidates for `reading` in `ctx` (no I/O, no SQLite).
    ///
    /// A reading that cannot be normalized to kana can never match a dictionary reading, so
    /// it yields no candidates (not an error): the macOS front-end asks on every key.
    pub(crate) fn lookup(
        &self,
        ctx: &ActiveContext,
        reading: &str,
        mode: LookupMode,
        limit: usize,
    ) -> Vec<CandidateDto> {
        let Ok(reading) = normalize_reading(reading) else {
            return Vec::new();
        };
        let mode = match mode {
            LookupMode::Exact => MatchMode::Exact,
            LookupMode::Prefix => MatchMode::Prefix,
        };
        self.lookup_index(&self.core.kana, ctx, &reading, mode, limit)
    }

    /// Candidates whose ASCII spelling starts with `typed` (case-insensitive). The
    /// candidate `reading` is the lower-cased spelling it matched.
    pub(crate) fn lookup_ascii(
        &self,
        ctx: &ActiveContext,
        typed: &str,
        limit: usize,
    ) -> Vec<CandidateDto> {
        if typed.is_empty() || !typed.is_ascii() {
            return Vec::new();
        }
        let key = typed.to_ascii_lowercase();
        self.lookup_index(&self.core.ascii, ctx, &key, MatchMode::Prefix, limit)
    }

    fn lookup_index(
        &self,
        index: &SharedIndex,
        ctx: &ActiveContext,
        reading: &str,
        mode: MatchMode,
        limit: usize,
    ) -> Vec<CandidateDto> {
        let idx = index.load();
        let history = read(&self.core.history);
        idx.lookup(
            reading,
            mode,
            ctx,
            &history.view(ctx.project.as_ref()),
            &self.core.ranking,
            limit.min(MAX_LOOKUP_LIMIT),
        )
        .into_iter()
        .map(|c| CandidateDto {
            annotation: Some(c.layer.kind.as_str().to_string()),
            source: c.layer.to_string(),
            surface: c.surface,
            reading: c.reading,
            score: c.score,
        })
        .collect()
    }

    /// Record that the user picked `surface` for `reading` in `ctx`.
    ///
    /// The caller has already checked that learning is allowed. Only pairs that are a
    /// visible KotoScope candidate are stored: learning re-ranks dictionary candidates,
    /// and storing any other committed text would amount to an input log.
    /// Returns whether a selection was stored.
    ///
    /// # Errors
    /// `invalid_input` for a reading / surface that cannot be normalized; `storage` when the
    /// database cannot be opened or written.
    pub(crate) fn learn(&self, ctx: &ActiveContext, reading: &str, surface: &str) -> Result<bool> {
        let reading = normalize_reading(reading)?;
        let surface = normalize_surface(surface)?;
        let known = self
            .core
            .kana
            .load()
            .lookup(
                &reading,
                MatchMode::Exact,
                ctx,
                &NoHistory,
                &self.core.ranking,
                usize::MAX,
            )
            .iter()
            .any(|c| c.surface == surface);
        if !known {
            return Ok(false);
        }
        let store = self.core.store_or_create()?;
        if !store.record_selection(ctx, &reading, &surface)? {
            return Ok(false);
        }
        write(&self.core.history).record(ctx.project.as_ref(), &reading, &surface);
        // The table changed under the recorded marker: the next `reload` must re-read the
        // selections (otherwise a later `learning reset` could restore the old marker and
        // go unnoticed).
        write(&self.core.meta).selections = None;
        Ok(true)
    }

    /// The project whose registered root contains `path` (same rule as
    /// `kotoscope context hint`). Missing or non-directory paths mean no project.
    pub(crate) fn project_for_path(&self, path: &str) -> Result<Option<ProjectId>> {
        let Some(dir) = canonical_hint_dir(Path::new(path)) else {
            return Ok(None);
        };
        match self.core.existing_store()? {
            Some(s) => Ok(s.find_project_for_path(&dir)?.map(|r| r.id)),
            None => Ok(None),
        }
    }

    /// Active project from `state.json` (`kotoscope context activate|hint`).
    pub(crate) fn state_project(&self) -> Result<Option<ProjectId>> {
        load_active_project(&self.core.files.state())
    }
}

impl Core {
    /// The database if it exists (opened once, then reused). Never creates it.
    fn existing_store(&self) -> Result<Option<Arc<Store>>> {
        let mut slot = lock(&self.store);
        if slot.is_none() && self.files.database().is_file() {
            *slot = Some(Arc::new(Store::open(&self.files.database())?));
        }
        Ok(slot.clone())
    }

    /// The database, created (like `kotoscope init` would) when there is something to learn.
    fn store_or_create(&self) -> Result<Arc<Store>> {
        let mut slot = lock(&self.store);
        if let Some(s) = slot.as_ref() {
            return Ok(Arc::clone(s));
        }
        let s = Arc::new(Store::open(&self.files.database())?);
        *slot = Some(Arc::clone(&s));
        Ok(s)
    }
}

/// Entries re-keyed by their lower-cased ASCII spelling, for modeless English input
/// (`kubernetes` → `Kubernetes`). Only single-word ASCII surfaces of 2+ characters that
/// start with a letter qualify.
fn ascii_entries(entries: &[DictEntry]) -> Vec<DictEntry> {
    entries
        .iter()
        .filter(|e| e.enabled && is_ascii_word(&e.surface))
        .map(|e| {
            let confidence = e
                .readings
                .iter()
                .map(|r| r.confidence)
                .fold(0.0_f32, f32::max);
            let source = e
                .readings
                .first()
                .map(|r| r.source)
                .unwrap_or(kotoscope_core::ReadingSource::Lexicon);
            DictEntry {
                readings: vec![Reading {
                    kana: e.surface.to_ascii_lowercase(),
                    source,
                    confidence,
                }],
                provenance: Vec::new(),
                comment: None,
                ..e.clone()
            }
        })
        .collect()
}

fn is_ascii_word(s: &str) -> bool {
    s.len() >= 2
        && s.starts_with(|c: char| c.is_ascii_alphabetic())
        && s.chars().all(|c| c.is_ascii_graphic())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_engine_is_send_and_sync() {
        fn is<T: Send + Sync>() {}
        is::<SharedEngine>();
    }

    #[test]
    fn ascii_words() {
        assert!(is_ascii_word("Kubernetes"));
        assert!(is_ascii_word("Next.js"));
        assert!(!is_ascii_word("K"));
        assert!(!is_ascii_word("Visual Studio"));
        assert!(!is_ascii_word("3D"));
        assert!(!is_ascii_word("設定"));
    }
}
