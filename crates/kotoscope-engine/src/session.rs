//! One client session: the focused field's context, and the engine-side composer.

use crate::shared::{SharedEngine, MAX_LOOKUP_LIMIT};
use crate::EngineOptions;
use kotoscope_core::kana::normalize_reading;
use kotoscope_core::{ActiveContext, AppId, ErrorCode, InputSensitivity, KotoError, Result};
use kotoscope_ime::{CandidateSource, Composer, DictionaryEngine};
use kotoscope_protocol::{
    CandidateDto, CompositionState, InputMode, Key, KeyEvent, LookupMode, Modifiers, Request,
    Response, PROTOCOL_VERSION,
};
use std::sync::{Arc, Mutex, PoisonError, RwLock};

/// `server` sent in `Response::Hello`. States the conversion limitation (ADR-0007).
pub const SERVER_NAME: &str = concat!(
    "kotoscope-engine/",
    env!("CARGO_PKG_VERSION"),
    " (engine-side conversion: KotoScope dictionary, kana and alphanumeric only)"
);

/// Context of the focused field, shared with the composer's candidate source and its
/// learning hook.
#[derive(Debug, Default, Clone)]
struct FieldState {
    ctx: ActiveContext,
    /// `learning_allowed(ctx, app)` and `[privacy] learning`.
    learning: bool,
}

type Field = Arc<RwLock<FieldState>>;

fn field(f: &Field) -> FieldState {
    f.read().unwrap_or_else(PoisonError::into_inner).clone()
}

/// [`CandidateSource`] over the shared KotoScope index, in the session's current context.
struct IndexSource {
    shared: SharedEngine,
    field: Field,
}

impl CandidateSource for IndexSource {
    fn lookup(&self, reading: &str, prefix: bool, limit: usize) -> Vec<CandidateDto> {
        let f = self.field.read().unwrap_or_else(PoisonError::into_inner);
        let mode = if prefix {
            LookupMode::Prefix
        } else {
            LookupMode::Exact
        };
        self.shared.lookup(&f.ctx, reading, mode, limit)
    }

    fn lookup_ascii(&self, typed: &str, limit: usize) -> Vec<CandidateDto> {
        let f = self.field.read().unwrap_or_else(PoisonError::into_inner);
        self.shared.lookup_ascii(&f.ctx, typed, limit)
    }
}

/// One IME client: answers `kotoscope-protocol` requests.
///
/// * Lookup / Commit / SetContext / Status / Reload / Hello serve both front-ends.
/// * Key / Reset / SetMode / SelectCandidate / SetConfig / CommitComposition drive the
///   engine-side composer (Windows). **It converts only KotoScope dictionary words**, plus
///   hiragana / katakana / alphanumeric forms: there is no general kana-kanji engine yet
///   (ADR-0007), which `Status::general_conversion = Some(false)` reports.
///
/// `handle` never panics on any input; failures become `Response::Error`.
pub struct Engine {
    shared: SharedEngine,
    field: Field,
    composer: Composer<DictionaryEngine<IndexSource>>,
    learning_errors: Arc<Mutex<Vec<KotoError>>>,
}

impl std::fmt::Debug for Engine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Engine")
            .field("shared", &self.shared)
            .finish_non_exhaustive()
    }
}

impl Engine {
    /// Open the data directory and start one session (see [`SharedEngine::open`]).
    pub fn open(opts: EngineOptions) -> Result<Self> {
        Ok(SharedEngine::open(opts)?.session())
    }

    pub(crate) fn with_shared(shared: SharedEngine) -> Self {
        let field: Field = Arc::default();
        let learning_errors: Arc<Mutex<Vec<KotoError>>> = Arc::default();
        let source = IndexSource {
            shared: shared.clone(),
            field: Arc::clone(&field),
        };
        let mut composer = Composer::new(DictionaryEngine::new(source));
        {
            let shared = shared.clone();
            let field = Arc::clone(&field);
            let errors = Arc::clone(&learning_errors);
            composer.set_commit_observer(move |reading: &str, surface: &str| {
                let f = field.read().unwrap_or_else(PoisonError::into_inner);
                if !f.learning {
                    return;
                }
                // ASCII (modeless English) segments carry the typed keys, not a kana
                // reading: they are not learnable by definition (selections are keyed by kana).
                if normalize_reading(reading).is_err() {
                    return;
                }
                if let Err(e) = shared.learn(&f.ctx, reading, surface) {
                    errors
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .push(e);
                }
            });
        }
        Engine {
            shared,
            field,
            composer,
            learning_errors,
        }
    }

    /// The dictionaries shared with other sessions.
    pub fn shared(&self) -> &SharedEngine {
        &self.shared
    }

    /// Learning failures from engine-side commits (`Key`, `CommitComposition`, ...).
    ///
    /// The committed text is always delivered (input never stops because learning failed);
    /// the failures are kept here for the host to report. Messages never contain typed text
    /// because only storage failures can occur at that point.
    pub fn take_learning_errors(&mut self) -> Vec<KotoError> {
        std::mem::take(
            &mut *self
                .learning_errors
                .lock()
                .unwrap_or_else(PoisonError::into_inner),
        )
    }

    /// Answer one request.
    pub fn handle(&mut self, req: Request) -> Response {
        match self.dispatch(req) {
            Ok(r) => r,
            Err(e) => Response::Error {
                code: e.code,
                message: e.message,
            },
        }
    }

    fn dispatch(&mut self, req: Request) -> Result<Response> {
        Ok(match req {
            Request::Hello {
                protocol_version, ..
            } => {
                if protocol_version != PROTOCOL_VERSION {
                    return Err(KotoError::unsupported(format!(
                        "protocol version {protocol_version} is not supported (engine speaks {PROTOCOL_VERSION})"
                    )));
                }
                Response::Hello {
                    server: SERVER_NAME.to_string(),
                    protocol_version: PROTOCOL_VERSION,
                }
            }
            Request::SetContext {
                app,
                sensitivity,
                path_hint,
            } => {
                self.set_context(app, sensitivity, path_hint)?;
                Response::Ok
            }
            Request::Lookup {
                reading,
                mode,
                limit,
            } => {
                let f = field(&self.field);
                let limit = usize::try_from(limit).unwrap_or(MAX_LOOKUP_LIMIT);
                Response::Candidates {
                    candidates: self.shared.lookup(&f.ctx, &reading, mode, limit),
                }
            }
            Request::Commit { reading, surface } => {
                let f = field(&self.field);
                if f.learning {
                    self.shared.learn(&f.ctx, &reading, &surface)?;
                }
                Response::Ok
            }
            Request::Key { event } => Response::Composition {
                state: self.composer.handle(&event),
            },
            Request::Reset => {
                self.composer.reset();
                Response::Ok
            }
            Request::Reload => {
                self.shared.reload()?;
                Response::Ok
            }
            Request::Status => {
                let f = field(&self.field);
                Response::Status {
                    project: f.ctx.project.as_ref().map(|p| p.to_string()),
                    layers: kotoscope_profiles::active_layers(&f.ctx)
                        .iter()
                        .map(|l| l.to_string())
                        .collect(),
                    entries: self.shared.entries(),
                    index_version: self.shared.index_version(),
                    learning_allowed: f.learning,
                    general_conversion: Some(false),
                }
            }
            Request::SetMode { mode } => Response::Composition {
                state: self.composer.set_mode(mode),
            },
            Request::SelectCandidate { index } => Response::Composition {
                state: self.select_candidate(index)?,
            },
            Request::SetConfig { live_conversion } => {
                if let Some(on) = live_conversion {
                    self.composer.set_live_conversion(on);
                }
                Response::Ok
            }
            Request::CommitComposition => Response::Composition {
                state: self.composer.commit_all(),
            },
        })
    }

    fn set_context(
        &mut self,
        app: Option<String>,
        sensitivity: InputSensitivity,
        path_hint: Option<String>,
    ) -> Result<()> {
        // Sensitive fields take effect even if the rest fails (keys pass through).
        self.composer.set_sensitivity(sensitivity);
        let app = app
            .as_deref()
            .map(str::trim)
            .filter(|a| !a.is_empty())
            .map(AppId::normalized);
        let config = self.shared.config();
        let mut ctx = ActiveContext {
            project: None,
            app,
            role: config.role,
            document: None,
            // Fail safe until the project is known.
            sensitivity: InputSensitivity::Unknown,
        };
        let project = match path_hint
            .as_deref()
            .map(str::trim)
            .filter(|p| !p.is_empty())
        {
            Some(hint) => self.shared.project_for_path(hint),
            None => self.shared.state_project(),
        };
        let project = match project {
            Ok(p) => p,
            Err(e) => {
                *self.field.write().unwrap_or_else(PoisonError::into_inner) = FieldState {
                    ctx,
                    learning: false,
                };
                return Err(e);
            }
        };
        ctx.project = project;
        ctx.sensitivity = sensitivity;
        let profile = match &ctx.app {
            Some(a) => kotoscope_profiles::classify_app(a),
            None => kotoscope_profiles::AppProfile::UNKNOWN,
        };
        let learning = config.learning && kotoscope_profiles::learning_allowed(&ctx, &profile);
        *self.field.write().unwrap_or_else(PoisonError::into_inner) = FieldState { ctx, learning };
        Ok(())
    }

    /// Select candidate `index` of the focused segment in the shown candidate window.
    fn select_candidate(&mut self, index: u32) -> Result<CompositionState> {
        let current = self.composer.state();
        let Some(window) = current.candidates.as_ref() else {
            return Ok(current); // consumed == false: nothing to select
        };
        let n = window.items.len();
        let target = usize::try_from(index).unwrap_or(usize::MAX);
        if target >= n {
            return Err(KotoError::new(
                ErrorCode::InvalidInput,
                format!("candidate index {index} is out of range (window has {n} candidates)"),
            ));
        }
        let selected = usize::try_from(window.selected).unwrap_or(0) % n;
        // `kotoscope-ime` has no direct selection API: move with Down, which wraps around.
        let steps = (target + n - selected) % n;
        let mut state = current.clone();
        state.consumed = true;
        let down = KeyEvent {
            key: Key::Down,
            modifiers: Modifiers::default(),
        };
        for _ in 0..steps {
            state = self.composer.handle(&down);
        }
        Ok(state)
    }

    /// Current input mode of the engine-side composer.
    pub fn mode(&self) -> InputMode {
        self.composer.mode()
    }
}
