//! Field classification: InputScope / compartments → sensitivity and direct-input policy.
//!
//! docs/research/native-ime-platforms.md 1.6 / 5.3:
//! - `IS_PASSWORD` / `IS_NUMERIC_PASSWORD` / PIN scopes → direct input; keys are never sent to the
//!   server; no learning, logging or context capture.
//! - `IS_PRIVATE` → conversion allowed, but learning and context capture stop (Sensitive).
//! - `KEYBOARD_DISABLED` / `EMPTYCONTEXT` compartments non-zero → the context must not be handled.
//! - If the scope cannot be read the sensitivity is `Unknown` (core treats it like "no learning").

use kotoscope_core::InputSensitivity;

// InputScope values (InputScope.h).
pub const IS_DEFAULT: i32 = 0;
pub const IS_PASSWORD: i32 = 31;
pub const IS_PRIVATE: i32 = 61;
pub const IS_NUMERIC_PASSWORD: i32 = 63;
pub const IS_NUMERIC_PIN: i32 = 64;
pub const IS_ALPHANUMERIC_PIN: i32 = 65;
pub const IS_ALPHANUMERIC_PIN_SET: i32 = 66;

const SECRET_SCOPES: [i32; 5] = [
    IS_PASSWORD,
    IS_NUMERIC_PASSWORD,
    IS_NUMERIC_PIN,
    IS_ALPHANUMERIC_PIN,
    IS_ALPHANUMERIC_PIN_SET,
];

/// How the text service treats the focused field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FieldPolicy {
    /// Sent to the server with `SetContext`.
    pub sensitivity: InputSensitivity,
    /// `true` = never send keys to the server; every key goes to the application.
    pub direct_input: bool,
}

impl FieldPolicy {
    pub const UNKNOWN: FieldPolicy = FieldPolicy {
        sensitivity: InputSensitivity::Unknown,
        direct_input: false,
    };
}

/// Classify by the field's input scopes. `None` = the scopes could not be read.
pub fn classify_scopes(scopes: Option<&[i32]>) -> FieldPolicy {
    let Some(scopes) = scopes else {
        return FieldPolicy::UNKNOWN;
    };
    if scopes.iter().any(|s| SECRET_SCOPES.contains(s)) {
        return FieldPolicy {
            sensitivity: InputSensitivity::Sensitive,
            direct_input: true,
        };
    }
    if scopes.contains(&IS_PRIVATE) {
        return FieldPolicy {
            sensitivity: InputSensitivity::Sensitive,
            direct_input: false,
        };
    }
    if scopes.is_empty() {
        return FieldPolicy::UNKNOWN;
    }
    FieldPolicy {
        sensitivity: InputSensitivity::Normal,
        direct_input: false,
    }
}

/// Full classification including the per-context compartments.
pub fn classify_context(
    keyboard_disabled: bool,
    empty_context: bool,
    scopes: Option<&[i32]>,
) -> FieldPolicy {
    let by_scope = classify_scopes(scopes);
    if keyboard_disabled || empty_context {
        FieldPolicy {
            direct_input: true,
            ..by_scope
        }
    } else {
        by_scope
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn password_and_pin_fields_are_sensitive_and_direct() {
        for s in SECRET_SCOPES {
            let p = classify_scopes(Some(&[IS_DEFAULT, s]));
            assert_eq!(p.sensitivity, InputSensitivity::Sensitive, "scope {s}");
            assert!(p.direct_input, "scope {s}");
        }
    }

    #[test]
    fn private_fields_convert_but_do_not_learn() {
        let p = classify_scopes(Some(&[IS_PRIVATE]));
        assert_eq!(p.sensitivity, InputSensitivity::Sensitive);
        assert!(!p.direct_input);
        assert!(!p.sensitivity.allows_learning());
    }

    #[test]
    fn password_wins_over_private() {
        let p = classify_scopes(Some(&[IS_PRIVATE, IS_PASSWORD]));
        assert!(p.direct_input);
    }

    #[test]
    fn unreadable_or_empty_scopes_are_unknown() {
        assert_eq!(classify_scopes(None), FieldPolicy::UNKNOWN);
        assert_eq!(classify_scopes(Some(&[])), FieldPolicy::UNKNOWN);
        assert!(!FieldPolicy::UNKNOWN.sensitivity.allows_learning());
    }

    #[test]
    fn ordinary_scopes_are_normal() {
        // IS_DEFAULT, IS_URL(1), IS_EMAIL_SMTPEMAILADDRESS(5), IS_NUMBER(29), IS_PHRASELIST(-1)
        for s in [IS_DEFAULT, 1, 5, 29, -1] {
            let p = classify_scopes(Some(&[s]));
            assert_eq!(p.sensitivity, InputSensitivity::Normal);
            assert!(!p.direct_input);
        }
    }

    #[test]
    fn disabled_or_empty_contexts_are_direct() {
        assert!(classify_context(true, false, Some(&[IS_DEFAULT])).direct_input);
        assert!(classify_context(false, true, None).direct_input);
        assert_eq!(
            classify_context(true, false, Some(&[IS_PASSWORD])).sensitivity,
            InputSensitivity::Sensitive
        );
        assert!(!classify_context(false, false, Some(&[IS_DEFAULT])).direct_input);
    }
}
