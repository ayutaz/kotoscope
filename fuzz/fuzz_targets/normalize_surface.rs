#![no_main]
//! `normalize_surface` must never panic and must be idempotent.

use kotoscope_core::kana::normalize_surface;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|s: &str| {
    if let Ok(n) = normalize_surface(s) {
        assert!(!n.chars().any(char::is_control), "{n:?}");
        assert_eq!(normalize_surface(&n).ok().as_deref(), Some(n.as_str()));
    }
});
