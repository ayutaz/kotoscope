//! Per-user pipe naming.
//!
//! The pipe name contains the user's SID so that every user on a machine gets an independent
//! server, and so that one user's text service never talks to another user's server by accident.
//! A name alone does not prevent squatting (another user could create the pipe first): the client
//! additionally verifies the owner of the pipe it connected to ([`crate::owner_matches`]).

use crate::IpcError;

/// Prefix of every KotoScope pipe. `\\.\pipe\` is the local pipe namespace.
pub const PIPE_PREFIX: &str = r"\\.\pipe\kotoscope-";
/// Suffix naming the engine endpoint (other endpoints, e.g. context notifications, get their own).
pub const ENGINE_SUFFIX: &str = "-engine";
/// Longest SID string we accept (SECURITY_MAX_SID_SIZE allows 15 sub-authorities).
const MAX_SID_LEN: usize = 184;

/// Validate the textual form of a SID: `S-1-<authority>(-<subauthority>)+`.
pub fn validate_sid(sid: &str) -> Result<(), IpcError> {
    let bad = || IpcError::InvalidSid(sid.to_owned());
    if sid.is_empty() || sid.len() > MAX_SID_LEN {
        return Err(bad());
    }
    let mut parts = sid.split('-');
    if parts.next() != Some("S") || parts.next() != Some("1") {
        return Err(bad());
    }
    let rest: Vec<&str> = parts.collect();
    // authority + at least one sub-authority
    if rest.len() < 2 || rest.len() > 16 {
        return Err(bad());
    }
    for (i, p) in rest.iter().enumerate() {
        if p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()) {
            return Err(bad());
        }
        // Sub-authorities are u32; the identifier authority is up to 48 bits.
        let ok = if i == 0 {
            p.parse::<u64>().is_ok_and(|v| v < (1u64 << 48))
        } else {
            p.parse::<u32>().is_ok()
        };
        if !ok {
            return Err(bad());
        }
    }
    Ok(())
}

/// Name of the engine pipe for the user identified by `user_sid` (e.g. `S-1-5-21-...-1001`).
pub fn engine_pipe_name(user_sid: &str) -> Result<String, IpcError> {
    validate_sid(user_sid)?;
    Ok(format!("{PIPE_PREFIX}{user_sid}{ENGINE_SUFFIX}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SID: &str = "S-1-5-21-1004336348-1177238915-682003330-1001";

    #[test]
    fn engine_pipe_name_contains_the_user_sid() {
        assert_eq!(
            engine_pipe_name(SID).unwrap(),
            r"\\.\pipe\kotoscope-S-1-5-21-1004336348-1177238915-682003330-1001-engine"
        );
    }

    #[test]
    fn different_users_get_different_pipes() {
        let a = engine_pipe_name("S-1-5-21-1-2-3-1001").unwrap();
        let b = engine_pipe_name("S-1-5-21-1-2-3-1002").unwrap();
        assert_ne!(a, b);
    }

    #[test]
    fn well_known_sids_are_valid() {
        for ok in ["S-1-5-18", "S-1-15-2-1", "S-1-16-4096", SID] {
            validate_sid(ok).unwrap_or_else(|e| panic!("{ok}: {e}"));
        }
    }

    #[test]
    fn malformed_sids_are_rejected() {
        for bad in [
            "",
            "S-1",
            "S-1-5",
            "S-2-5-18",
            "s-1-5-18",
            "S-1-5-18-",
            "S-1-5--18",
            "S-1-5-18\\..\\x",
            "S-1-5-18 ",
            "S-1-5-4294967296",
            "S-1-281474976710656-1",
        ] {
            assert!(validate_sid(bad).is_err(), "{bad:?} must be rejected");
            assert!(engine_pipe_name(bad).is_err());
        }
        // SECURITY_MAX_SID_SUB_AUTHORITIES = 15
        let max = format!("S-1-5{}", "-1".repeat(15));
        assert!(validate_sid(&max).is_ok());
        let too_many = format!("S-1-5{}", "-1".repeat(16));
        assert!(validate_sid(&too_many).is_err());
    }
}
