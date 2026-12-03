#![no_main]
//! `is_secret_path` must never panic, and nesting a secret path under a directory must keep
//! it secret.

use kotoscope_security::is_secret_path;
use libfuzzer_sys::fuzz_target;
use std::path::Path;

fuzz_target!(|s: &str| {
    let p = Path::new(s);
    if is_secret_path(p).is_some() && !p.has_root() {
        assert!(is_secret_path(&Path::new("dir").join(p)).is_some(), "{s:?}");
    }
});
