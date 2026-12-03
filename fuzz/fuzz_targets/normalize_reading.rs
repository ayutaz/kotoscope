#![no_main]
//! `normalize_reading` must never panic, and a successful result must be a valid,
//! already-normalized reading.

use kotoscope_core::kana::{is_valid_reading, normalize_reading};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|s: &str| {
    if let Ok(r) = normalize_reading(s) {
        assert!(is_valid_reading(&r), "{s:?} -> {r:?}");
        assert_eq!(normalize_reading(&r).ok().as_deref(), Some(r.as_str()));
    }
});
