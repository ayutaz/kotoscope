#![no_main]
//! `looks_like_secret` must never panic and must ignore surrounding whitespace.

use kotoscope_security::looks_like_secret;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|s: &str| {
    let a = looks_like_secret(s);
    assert_eq!(a, looks_like_secret(&format!(" {s}\n")));
});
