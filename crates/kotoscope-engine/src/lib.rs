//! KotoScope engine: answers `kotoscope-protocol` requests for the native IME front-ends.
//!
//! - **macOS** links it through `kotoscope-ffi` (C ABI) and uses `Lookup` / `Commit` /
//!   `SetContext` to merge KotoScope candidates into AzooKey's conversion.
//! - **Windows** hosts it in `kotoscope-server.exe` (named pipe) and additionally drives the
//!   engine-side composer with `Key` requests.
//!
//! ```no_run
//! use kotoscope_engine::{Engine, EngineOptions};
//! use kotoscope_protocol::{LookupMode, Request};
//!
//! let mut engine = Engine::open(EngineOptions::resolve(None)?)?;
//! let response = engine.handle(Request::Lookup {
//!     reading: "くば".into(),
//!     mode: LookupMode::Prefix,
//!     limit: 8,
//! });
//! # Ok::<(), kotoscope_core::KotoError>(())
//! ```
//!
//! Guarantees (tested): lookups use only in-memory index snapshots (no SQLite, no file
//! I/O); the engine has no network code; learning happens only in `Normal` fields of
//! non-password apps with `[privacy] learning = true`, and only for KotoScope candidates,
//! so committed text is never logged. The data directory is read in the CLI's format
//! (`config.toml`, `state.json`, `kotoscope.db`); the engine never writes the first two.
//!
//! See `README.md` for the request semantics and measured latency.

mod files;
mod history;
mod session;
mod shared;

pub use files::EngineOptions;
pub use session::{Engine, SERVER_NAME};
pub use shared::{SharedEngine, MAX_LOOKUP_LIMIT};
