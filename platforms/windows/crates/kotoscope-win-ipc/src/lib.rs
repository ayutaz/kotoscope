//! Named-pipe transport between the KotoScope TSF text service (`kotoscope-tip`) and
//! `kotoscope-server.exe`.
//!
//! Platform-independent parts (pipe naming, security descriptor, client session state machine)
//! are plain Rust and unit-tested on every OS. The Win32 parts live in [`win`] and only compile on
//! Windows.

mod client;
mod name;
mod sddl;
#[cfg(windows)]
pub mod win;

pub use client::{Backoff, Client, Connector, Session, Transport};
pub use name::{engine_pipe_name, validate_sid, ENGINE_SUFFIX, PIPE_PREFIX};
pub use sddl::{engine_pipe_sddl, owner_matches, PipeSecurity, ALL_RESTRICTED_APP_PACKAGES_SID};

use std::time::Duration;

/// Errors of the pipe transport. Every variant means "do not rely on the server for this key".
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum IpcError {
    #[error("invalid SID string: {0:?}")]
    InvalidSid(String),
    #[error("kotoscope-server is not running")]
    NotRunning,
    #[error("kotoscope-server unavailable; next retry in {retry_in:?}")]
    Unavailable { retry_in: Duration },
    #[error("pipe I/O timed out")]
    Timeout,
    #[error("connection closed by peer")]
    Closed,
    #[error("pipe I/O error: {0}")]
    Io(String),
    #[error("pipe is not owned by the current user (possible squatting)")]
    OwnerMismatch,
    #[error("protocol error: {0}")]
    Frame(#[from] kotoscope_protocol::FrameError),
    #[error("server speaks protocol version {server}")]
    VersionMismatch { server: u32 },
    #[error("server error: {0}")]
    Server(String),
    #[error("unexpected response: {0}")]
    UnexpectedResponse(String),
    #[error("internal error: {0}")]
    Internal(&'static str),
}
