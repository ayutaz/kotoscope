//! Platform-independent settings of the pipe listener (validated before any Win32 call).

use kotoscope_win_ipc::PipeSecurity;

/// Local named-pipe namespace. Names outside it (e.g. `\\server\pipe\x`) are refused.
pub const LOCAL_PIPE_PREFIX: &str = r"\\.\pipe\";
/// Longest pipe name accepted by `CreateNamedPipeW` (256 characters including the prefix).
pub const MAX_PIPE_NAME_CHARS: usize = 256;
/// `PIPE_UNLIMITED_INSTANCES` is 255, so a real limit is 1..=254.
pub const MAX_INSTANCES_LIMIT: u32 = 254;
/// Default instance limit: one text-service connection per application process with focus
/// history, plus headroom. Excess clients get `ERROR_PIPE_BUSY` and pass keys through.
pub const DEFAULT_MAX_INSTANCES: u32 = 64;

/// Listener settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PipeServerConfig {
    /// Maximum simultaneous pipe instances (connected clients plus the one waiting instance).
    pub max_instances: u32,
    /// Which sandboxed callers the security descriptor admits.
    pub security: PipeSecurity,
}

impl Default for PipeServerConfig {
    fn default() -> Self {
        Self {
            max_instances: DEFAULT_MAX_INSTANCES,
            security: PipeSecurity::default(),
        }
    }
}

/// Invalid listener settings.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ConfigError {
    #[error("pipe name {0:?} must be a local pipe (\\\\.\\pipe\\<name>, at most 256 characters)")]
    InvalidPipeName(String),
    #[error("max_instances must be between 1 and {MAX_INSTANCES_LIMIT}, got {0}")]
    InvalidMaxInstances(u32),
}

/// Check that `name` is a local pipe name usable with `CreateNamedPipeW`.
pub fn validate_pipe_name(name: &str) -> Result<(), ConfigError> {
    let ok = name
        .strip_prefix(LOCAL_PIPE_PREFIX)
        .is_some_and(|rest| !rest.is_empty() && !rest.contains('\0'))
        && name.encode_utf16().count() <= MAX_PIPE_NAME_CHARS;
    if ok {
        Ok(())
    } else {
        Err(ConfigError::InvalidPipeName(name.to_owned()))
    }
}

impl PipeServerConfig {
    pub fn validate(&self) -> Result<(), ConfigError> {
        if (1..=MAX_INSTANCES_LIMIT).contains(&self.max_instances) {
            Ok(())
        } else {
            Err(ConfigError::InvalidMaxInstances(self.max_instances))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_pipe_names_are_accepted() {
        validate_pipe_name(r"\\.\pipe\kotoscope-S-1-5-21-1-2-3-1001-engine").unwrap();
        validate_pipe_name(r"\\.\pipe\x").unwrap();
        let longest = format!("{LOCAL_PIPE_PREFIX}{}", "a".repeat(MAX_PIPE_NAME_CHARS - 9));
        validate_pipe_name(&longest).unwrap();
    }

    #[test]
    fn other_names_are_rejected() {
        let too_long = format!("{LOCAL_PIPE_PREFIX}{}", "a".repeat(MAX_PIPE_NAME_CHARS - 8));
        for bad in [
            "",
            "kotoscope",
            r"\\.\pipe\",
            r"\\server\pipe\kotoscope",
            r"\\?\pipe\kotoscope",
            r"C:\pipe\kotoscope",
            r"\\.\pipe\a\0b",
            too_long.as_str(),
        ] {
            let bad = bad.replace(r"\0", "\0");
            assert!(
                matches!(
                    validate_pipe_name(&bad),
                    Err(ConfigError::InvalidPipeName(_))
                ),
                "{bad:?}"
            );
        }
    }

    #[test]
    fn instance_limit_must_be_a_real_limit() {
        let mut c = PipeServerConfig::default();
        c.validate().unwrap();
        for ok in [1, 2, MAX_INSTANCES_LIMIT] {
            c.max_instances = ok;
            c.validate().unwrap();
        }
        for bad in [0, 255, u32::MAX] {
            c.max_instances = bad;
            assert_eq!(c.validate(), Err(ConfigError::InvalidMaxInstances(bad)));
        }
    }

    #[test]
    fn default_security_is_the_documented_one() {
        assert_eq!(
            PipeServerConfig::default().security,
            PipeSecurity::default()
        );
        assert!(!PipeServerConfig::default().security.allow_lpac);
    }
}
