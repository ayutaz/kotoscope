//! `kotoscope-server`: per-user engine host for the KotoScope Windows text service.
//!
//! The TSF text input processor (`kotoscope-tip`, loaded into every application) sends each key
//! to this process over a per-user named pipe and shows the composition it gets back
//! (docs/research/native-ime-platforms.md 1.5, 3.2, 5.2; docs/adr/0007).
//!
//! Layers:
//! - [`RequestHandler`] / [`HandlerFactory`]: the contract the conversion engine implements.
//!   [`PassthroughHandler`] is the **provisional** implementation used until the engine exists:
//!   it never consumes keys and answers unimplemented requests with `Unsupported`.
//! - [`serve_connection`]: framing + handshake loop over any `Read + Write` (unit-tested on every
//!   OS).
//! - [`pipe`] (Windows only): the named-pipe listener (security descriptor, first-instance
//!   squatting guard, remote-client rejection, instance limit, one thread per connection).
//! - [`LifecycleLog`]: start/stop/connection-error log. Never logs key or text content.

pub mod cli;
mod connection;
mod handler;
mod lifecycle_log;
#[cfg(windows)]
pub mod pipe;
mod pipe_config;

pub use connection::{serve_connection, ConnectionSummary, Rejection, ServeError};
pub use handler::{HandlerFactory, PassthroughHandler, RequestHandler, PASSTHROUGH_SERVER_NAME};
pub use lifecycle_log::{default_log_path, LifecycleLog, MAX_LOG_BYTES};
pub use pipe_config::{
    validate_pipe_name, ConfigError, PipeServerConfig, DEFAULT_MAX_INSTANCES, LOCAL_PIPE_PREFIX,
    MAX_INSTANCES_LIMIT, MAX_PIPE_NAME_CHARS,
};
