//! Structured errors. Every error carries a stable machine-readable [`ErrorCode`]
//! so that the CLI can emit `--json` errors and map them to exit codes.

use serde::{Deserialize, Serialize};
use std::fmt;

/// Stable error codes. Do not renumber; append only.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    /// Invalid user input (CLI arguments, config values, malformed reading, ...).
    InvalidInput,
    /// A path or resource was not found.
    NotFound,
    /// Access refused by the security policy (secret file, symlink escape, outside scope...).
    PolicyDenied,
    /// A resource limit (file size, entry count, depth...) was exceeded.
    LimitExceeded,
    /// Underlying I/O failure.
    Io,
    /// Persistent storage (SQLite) failure.
    Storage,
    /// Parse failure of a source document or import file.
    Parse,
    /// Unsupported format or feature.
    Unsupported,
    /// Conflict (e.g. a project with the same id already exists).
    Conflict,
    /// Internal invariant violation (a bug).
    Internal,
}

impl ErrorCode {
    /// Process exit code used by the CLI for this error class.
    pub fn exit_code(self) -> i32 {
        match self {
            ErrorCode::InvalidInput => 2,
            ErrorCode::NotFound => 3,
            ErrorCode::PolicyDenied => 4,
            ErrorCode::LimitExceeded => 5,
            ErrorCode::Io => 6,
            ErrorCode::Storage => 7,
            ErrorCode::Parse => 8,
            ErrorCode::Unsupported => 9,
            ErrorCode::Conflict => 10,
            ErrorCode::Internal => 70,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            ErrorCode::InvalidInput => "invalid_input",
            ErrorCode::NotFound => "not_found",
            ErrorCode::PolicyDenied => "policy_denied",
            ErrorCode::LimitExceeded => "limit_exceeded",
            ErrorCode::Io => "io",
            ErrorCode::Storage => "storage",
            ErrorCode::Parse => "parse",
            ErrorCode::Unsupported => "unsupported",
            ErrorCode::Conflict => "conflict",
            ErrorCode::Internal => "internal",
        }
    }
}

impl fmt::Display for ErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The error type shared across KotoScope crates.
#[derive(Debug, thiserror::Error)]
#[error("{code}: {message}")]
pub struct KotoError {
    pub code: ErrorCode,
    pub message: String,
    #[source]
    pub source: Option<Box<dyn std::error::Error + Send + Sync + 'static>>,
}

impl KotoError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            source: None,
        }
    }

    pub fn with_source(mut self, source: impl std::error::Error + Send + Sync + 'static) -> Self {
        self.source = Some(Box::new(source));
        self
    }

    pub fn invalid_input(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::InvalidInput, message)
    }
    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::NotFound, message)
    }
    pub fn policy_denied(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::PolicyDenied, message)
    }
    pub fn limit_exceeded(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::LimitExceeded, message)
    }
    pub fn parse(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::Parse, message)
    }
    pub fn storage(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::Storage, message)
    }
    pub fn unsupported(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::Unsupported, message)
    }
    pub fn conflict(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::Conflict, message)
    }
    pub fn internal(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::Internal, message)
    }
}

impl From<std::io::Error> for KotoError {
    fn from(e: std::io::Error) -> Self {
        let code = match e.kind() {
            std::io::ErrorKind::NotFound => ErrorCode::NotFound,
            std::io::ErrorKind::PermissionDenied => ErrorCode::PolicyDenied,
            _ => ErrorCode::Io,
        };
        KotoError::new(code, e.to_string()).with_source(e)
    }
}

pub type Result<T, E = KotoError> = std::result::Result<T, E>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exit_codes_are_distinct_and_nonzero() {
        let all = [
            ErrorCode::InvalidInput,
            ErrorCode::NotFound,
            ErrorCode::PolicyDenied,
            ErrorCode::LimitExceeded,
            ErrorCode::Io,
            ErrorCode::Storage,
            ErrorCode::Parse,
            ErrorCode::Unsupported,
            ErrorCode::Conflict,
            ErrorCode::Internal,
        ];
        let mut seen = std::collections::HashSet::new();
        for c in all {
            assert_ne!(c.exit_code(), 0);
            assert_ne!(c.exit_code(), 1, "1 is reserved for unclassified failures");
            assert!(seen.insert(c.exit_code()), "duplicate exit code for {c}");
        }
    }

    #[test]
    fn io_not_found_maps_to_not_found() {
        let e: KotoError = std::io::Error::new(std::io::ErrorKind::NotFound, "x").into();
        assert_eq!(e.code, ErrorCode::NotFound);
        assert!(std::error::Error::source(&e).is_some());
    }

    #[test]
    fn display_includes_code_and_message() {
        let e = KotoError::policy_denied("secret file .env");
        assert_eq!(e.to_string(), "policy_denied: secret file .env");
    }

    #[test]
    fn code_serializes_snake_case() {
        let s = serde_json::to_string(&ErrorCode::LimitExceeded).unwrap();
        assert_eq!(s, "\"limit_exceeded\"");
    }
}
