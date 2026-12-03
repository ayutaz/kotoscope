//! Errors returned to the webview. The frontend receives `{ kind, message, exit_code }`.

use serde::Serialize;
use std::fmt;

/// What went wrong. The first group mirrors the CLI's `ErrorCode` (`kotoscope_core::ErrorCode`,
/// serialized in snake_case); the last group is specific to the settings app.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorKind {
    InvalidInput,
    NotFound,
    PolicyDenied,
    LimitExceeded,
    Io,
    Storage,
    Parse,
    Unsupported,
    Conflict,
    Internal,
    /// The `kotoscope` executable was found neither next to the app nor on PATH.
    CliNotFound,
    /// The executable exists but could not be started.
    SpawnFailed,
    /// The CLI's output was not the documented JSON envelope / shape.
    UnexpectedOutput,
}

impl ErrorKind {
    /// Map the CLI's JSON `error.code` string.
    pub fn from_cli_code(code: &str) -> Option<Self> {
        Some(match code {
            "invalid_input" => ErrorKind::InvalidInput,
            "not_found" => ErrorKind::NotFound,
            "policy_denied" => ErrorKind::PolicyDenied,
            "limit_exceeded" => ErrorKind::LimitExceeded,
            "io" => ErrorKind::Io,
            "storage" => ErrorKind::Storage,
            "parse" => ErrorKind::Parse,
            "unsupported" => ErrorKind::Unsupported,
            "conflict" => ErrorKind::Conflict,
            "internal" => ErrorKind::Internal,
            _ => return None,
        })
    }

    /// Map a CLI process exit code (used when stdout carries no JSON, e.g. clap usage errors).
    pub fn from_exit_code(code: i32) -> Option<Self> {
        Some(match code {
            2 => ErrorKind::InvalidInput,
            3 => ErrorKind::NotFound,
            4 => ErrorKind::PolicyDenied,
            5 => ErrorKind::LimitExceeded,
            6 => ErrorKind::Io,
            7 => ErrorKind::Storage,
            8 => ErrorKind::Parse,
            9 => ErrorKind::Unsupported,
            10 => ErrorKind::Conflict,
            70 => ErrorKind::Internal,
            _ => return None,
        })
    }
}

/// Error value of every Tauri command.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GuiError {
    pub kind: ErrorKind,
    pub message: String,
    /// Exit code of the CLI process, when one ran.
    pub exit_code: Option<i32>,
}

impl GuiError {
    pub fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
            exit_code: None,
        }
    }

    pub fn invalid_input(message: impl Into<String>) -> Self {
        Self::new(ErrorKind::InvalidInput, message)
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new(ErrorKind::NotFound, message)
    }

    pub fn unexpected(message: impl Into<String>) -> Self {
        Self::new(ErrorKind::UnexpectedOutput, message)
    }

    pub fn with_exit_code(mut self, code: Option<i32>) -> Self {
        self.exit_code = code;
        self
    }
}

impl fmt::Display for GuiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let kind = serde_json::to_value(self.kind)
            .ok()
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_else(|| format!("{:?}", self.kind));
        write!(f, "{kind}: {}", self.message)
    }
}

impl std::error::Error for GuiError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_every_cli_error_code() {
        let cases = [
            ("invalid_input", ErrorKind::InvalidInput),
            ("not_found", ErrorKind::NotFound),
            ("policy_denied", ErrorKind::PolicyDenied),
            ("limit_exceeded", ErrorKind::LimitExceeded),
            ("io", ErrorKind::Io),
            ("storage", ErrorKind::Storage),
            ("parse", ErrorKind::Parse),
            ("unsupported", ErrorKind::Unsupported),
            ("conflict", ErrorKind::Conflict),
            ("internal", ErrorKind::Internal),
        ];
        for (code, kind) in cases {
            assert_eq!(ErrorKind::from_cli_code(code), Some(kind), "{code}");
        }
        assert_eq!(
            ErrorKind::from_cli_code("cli_not_found"),
            None,
            "GUI kinds are not CLI codes"
        );
        assert_eq!(ErrorKind::from_cli_code("NotFound"), None);
        assert_eq!(ErrorKind::from_cli_code(""), None);
    }

    #[test]
    fn maps_documented_exit_codes() {
        // kotoscope_core::ErrorCode::exit_code
        let cases = [
            (2, ErrorKind::InvalidInput),
            (3, ErrorKind::NotFound),
            (4, ErrorKind::PolicyDenied),
            (5, ErrorKind::LimitExceeded),
            (6, ErrorKind::Io),
            (7, ErrorKind::Storage),
            (8, ErrorKind::Parse),
            (9, ErrorKind::Unsupported),
            (10, ErrorKind::Conflict),
            (70, ErrorKind::Internal),
        ];
        for (code, kind) in cases {
            assert_eq!(ErrorKind::from_exit_code(code), Some(kind), "{code}");
        }
        for code in [0, 1, 11, 69, 101, -1] {
            assert_eq!(ErrorKind::from_exit_code(code), None, "{code}");
        }
    }

    #[test]
    fn serializes_for_the_frontend() {
        let e = GuiError::new(ErrorKind::CliNotFound, "missing").with_exit_code(None);
        assert_eq!(
            serde_json::to_value(&e).unwrap(),
            serde_json::json!({ "kind": "cli_not_found", "message": "missing", "exit_code": null })
        );
        let e = GuiError::new(ErrorKind::PolicyDenied, "no").with_exit_code(Some(4));
        assert_eq!(
            serde_json::to_value(&e).unwrap(),
            serde_json::json!({ "kind": "policy_denied", "message": "no", "exit_code": 4 })
        );
        assert_eq!(e.to_string(), "policy_denied: no");
    }
}
