//! `kotoscope-server`: per-user engine host for the KotoScope Windows text service.
//!
//! The TSF text input processor (`kotoscope-tip`, loaded into every application) sends each key
//! to this process over a per-user named pipe and shows the composition it gets back
//! (docs/research/native-ime-platforms.md 1.5, 3.2, 5.2; docs/adr/0007).
//!
//! Layers:
//! - [`RequestHandler`] / [`HandlerFactory`]: the contract the conversion engine implements.
//!   [`EngineHandlerFactory`] (`kotoscope-engine`: KotoScope dictionaries, learning and the
//!   `kotoscope-ime` composer) is the default. It converts only dictionary words plus kana /
//!   alphanumeric forms (no general kana-kanji engine yet, ADR-0007).
//!   [`PassthroughHandler`] never consumes keys (kept for tests and diagnosis).
//! - [`serve_connection`]: framing + handshake loop over any `Read + Write` (unit-tested on every
//!   OS).
//! - [`pipe`] (Windows only): the named-pipe listener (security descriptor, first-instance
//!   squatting guard, remote-client rejection, instance limit, one thread per connection).
//! - [`LifecycleLog`]: start/stop/connection-error log. Never logs key or text content.

pub mod cli;
mod connection;
mod engine_handler;
mod handler;
mod lifecycle_log;
#[cfg(windows)]
pub mod pipe;
mod pipe_config;

pub use connection::{serve_connection, ConnectionSummary, Rejection, ServeError};
pub use engine_handler::{EngineHandler, EngineHandlerFactory};
pub use handler::{HandlerFactory, PassthroughHandler, RequestHandler, PASSTHROUGH_SERVER_NAME};
pub use lifecycle_log::{default_log_path, LifecycleLog, MAX_LOG_BYTES};
pub use pipe_config::{
    validate_pipe_name, ConfigError, PipeServerConfig, DEFAULT_MAX_INSTANCES, LOCAL_PIPE_PREFIX,
    MAX_INSTANCES_LIMIT, MAX_PIPE_NAME_CHARS,
};
