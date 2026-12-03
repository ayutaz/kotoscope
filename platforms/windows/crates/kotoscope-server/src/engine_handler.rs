//! The default request handler: `kotoscope-engine` (dictionaries, learning, engine-side
//! composition).
//!
//! One [`EngineHandlerFactory`] holds the dictionaries shared by every connection
//! (`kotoscope_engine::SharedEngine`); each connection gets its own [`EngineHandler`]
//! (focused field, preedit, candidate window, input mode).
//!
//! Conversion limitation (ADR-0007): the engine converts only KotoScope dictionary words and
//! offers kana / alphanumeric forms. General Japanese text is **not** converted to kanji; the
//! `Status` response reports `general_conversion: Some(false)`.

use std::sync::Arc;

use kotoscope_core::{ErrorCode, Result};
use kotoscope_engine::{Engine, EngineOptions, SharedEngine};
use kotoscope_protocol::{Request, Response};

use crate::handler::{HandlerFactory, RequestHandler};

type Reporter = Arc<dyn Fn(ErrorCode) + Send + Sync>;

/// Creates one [`EngineHandler`] per connection over shared dictionaries.
#[derive(Clone)]
pub struct EngineHandlerFactory {
    shared: SharedEngine,
    reporter: Option<Reporter>,
}

impl std::fmt::Debug for EngineHandlerFactory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EngineHandlerFactory")
            .field("shared", &self.shared)
            .finish_non_exhaustive()
    }
}

impl EngineHandlerFactory {
    /// Load the dictionaries of `opts.data_dir` once, at startup. A broken installation
    /// (invalid `config.toml` / `state.json`, unreadable database) fails here, not per
    /// connection. A data directory without a database is fine (empty dictionaries).
    pub fn open(opts: EngineOptions) -> Result<Self> {
        Ok(Self {
            shared: SharedEngine::open(opts)?,
            reporter: None,
        })
    }

    /// Called with the error code whenever storing a learned selection fails during
    /// engine-side composition. The committed text is delivered regardless. Only the code
    /// is passed so that a log can never contain typed text.
    pub fn with_learning_error_reporter(
        mut self,
        report: impl Fn(ErrorCode) + Send + Sync + 'static,
    ) -> Self {
        self.reporter = Some(Arc::new(report));
        self
    }

    /// The shared dictionaries.
    pub fn shared(&self) -> &SharedEngine {
        &self.shared
    }
}

impl HandlerFactory for EngineHandlerFactory {
    type Handler = EngineHandler;
    fn create(&self) -> EngineHandler {
        EngineHandler {
            engine: self.shared.session(),
            reporter: self.reporter.clone(),
        }
    }
}

/// Per-connection handler backed by a `kotoscope_engine::Engine` session.
pub struct EngineHandler {
    engine: Engine,
    reporter: Option<Reporter>,
}

impl std::fmt::Debug for EngineHandler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EngineHandler")
            .field("engine", &self.engine)
            .finish_non_exhaustive()
    }
}

impl RequestHandler for EngineHandler {
    fn handle(&mut self, req: Request) -> Response {
        let response = self.engine.handle(req);
        let errors = self.engine.take_learning_errors();
        if let Some(report) = &self.reporter {
            for e in &errors {
                report(e.code);
            }
        }
        response
    }
}
