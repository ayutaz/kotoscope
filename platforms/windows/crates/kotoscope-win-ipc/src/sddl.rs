//! Security descriptor (SDDL) for the engine pipe.
//!
//! Requirements (docs/research/native-ime-platforms.md 1.5, 3.2, 5.2):
//! - Only the owning user (and SYSTEM) may connect. No `Everyone` / `Authenticated Users` ACE.
//! - The text service runs inside every application, including AppContainer (UWP / store) apps.
//!   AppContainer tokens get a *second* access check against the package SIDs, so
//!   `ALL APPLICATION PACKAGES` (`AC`, S-1-15-2-1) must be granted read/write too. Because the
//!   first check still requires the user SID, this does not open the pipe to other users.
//! - Low-integrity processes (e.g. sandboxed browser processes) must be able to write: the
//!   mandatory label is set to Low with No-Write-Up (`S:(ML;;NW;;;LW)`).
//! - `ALL RESTRICTED APPLICATION PACKAGES` (S-1-15-2-2, LPAC such as some Edge processes) is
//!   **unverified** in the research; it is off by default and can be enabled explicitly once a
//!   real-device test shows it is required.
//! - Remote clients are rejected with `PIPE_REJECT_REMOTE_CLIENTS` at pipe creation (not SDDL).

use crate::{name::validate_sid, IpcError};

/// SID string of ALL RESTRICTED APPLICATION PACKAGES (LPAC).
pub const ALL_RESTRICTED_APP_PACKAGES_SID: &str = "S-1-15-2-2";

/// Which sandboxed callers may connect.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PipeSecurity {
    /// Grant `ALL APPLICATION PACKAGES` (AppContainer apps).
    pub allow_app_containers: bool,
    /// Grant `ALL RESTRICTED APPLICATION PACKAGES` (LPAC). Unverified; default off.
    pub allow_lpac: bool,
    /// Allow low-integrity writers (mandatory label Low, No-Write-Up).
    pub allow_low_integrity: bool,
}

impl Default for PipeSecurity {
    fn default() -> Self {
        Self {
            allow_app_containers: true,
            allow_lpac: false,
            allow_low_integrity: true,
        }
    }
}

/// Build the SDDL string for the engine pipe owned by `user_sid`.
///
/// The owner is set explicitly to the user so that the client-side owner check
/// ([`crate::owner_matches`]) works even if the server happens to run elevated (where the default
/// owner would be `BUILTIN\Administrators`).
pub fn engine_pipe_sddl(user_sid: &str, security: PipeSecurity) -> Result<String, IpcError> {
    validate_sid(user_sid)?;
    let mut s = format!("O:{user_sid}D:P(A;;GA;;;SY)(A;;GA;;;{user_sid})");
    if security.allow_app_containers {
        s.push_str("(A;;GRGW;;;AC)");
    }
    if security.allow_lpac {
        s.push_str(&format!("(A;;GRGW;;;{ALL_RESTRICTED_APP_PACKAGES_SID})"));
    }
    if security.allow_low_integrity {
        s.push_str("S:(ML;;NW;;;LW)");
    }
    Ok(s)
}

/// Client-side squatting check: the pipe we connected to must be owned by ourselves.
pub fn owner_matches(pipe_owner_sid: &str, own_sid: &str) -> bool {
    validate_sid(own_sid).is_ok() && pipe_owner_sid == own_sid
}

#[cfg(test)]
mod tests {
    use super::*;

    const SID: &str = "S-1-5-21-1-2-3-1001";

    #[test]
    fn default_sddl_allows_user_system_appcontainer_and_low_il() {
        assert_eq!(
            engine_pipe_sddl(SID, PipeSecurity::default()).unwrap(),
            "O:S-1-5-21-1-2-3-1001D:P(A;;GA;;;SY)(A;;GA;;;S-1-5-21-1-2-3-1001)(A;;GRGW;;;AC)S:(ML;;NW;;;LW)"
        );
    }

    #[test]
    fn sddl_never_grants_everyone_or_authenticated_users() {
        let all = PipeSecurity {
            allow_app_containers: true,
            allow_lpac: true,
            allow_low_integrity: true,
        };
        let s = engine_pipe_sddl(SID, all).unwrap();
        for forbidden in [";WD)", ";AU)", ";BU)", ";NU)", ";AN)"] {
            assert!(!s.contains(forbidden), "{s} contains {forbidden}");
        }
        assert!(s.contains("(A;;GRGW;;;S-1-15-2-2)"));
    }

    #[test]
    fn lpac_is_off_by_default() {
        let s = engine_pipe_sddl(SID, PipeSecurity::default()).unwrap();
        assert!(!s.contains("S-1-15-2-2"));
    }

    #[test]
    fn strict_sddl_has_only_user_and_system() {
        let strict = PipeSecurity {
            allow_app_containers: false,
            allow_lpac: false,
            allow_low_integrity: false,
        };
        assert_eq!(
            engine_pipe_sddl(SID, strict).unwrap(),
            "O:S-1-5-21-1-2-3-1001D:P(A;;GA;;;SY)(A;;GA;;;S-1-5-21-1-2-3-1001)"
        );
    }

    #[test]
    fn sddl_rejects_injection_through_the_sid() {
        assert!(engine_pipe_sddl("S-1-5-18)(A;;GA;;;WD", PipeSecurity::default()).is_err());
    }

    #[test]
    fn owner_check() {
        assert!(owner_matches(SID, SID));
        assert!(!owner_matches("S-1-5-21-1-2-3-1002", SID));
        assert!(!owner_matches("S-1-5-32-544", SID));
        assert!(!owner_matches("", ""));
    }
}
