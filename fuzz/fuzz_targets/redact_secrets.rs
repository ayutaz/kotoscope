#![no_main]
//! `redact_secrets` must never panic, must be idempotent, and must leave no token that
//! `looks_like_secret` would flag.

use kotoscope_security::{looks_like_secret, redact_secrets};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|s: &str| {
    let once = redact_secrets(s);
    let twice = redact_secrets(&once);
    assert_eq!(twice.as_ref(), once.as_ref());
    for word in once.split(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))) {
        assert!(!looks_like_secret(word), "{word:?} survived in {once:?}");
    }
});
