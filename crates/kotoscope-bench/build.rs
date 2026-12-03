//! Records the rustc version used to build this crate so that benchmark reports can
//! include it. If `rustc -V` cannot be run, the variable is left unset and reports
//! show the value as unknown (`None`) instead of guessing.

use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=RUSTC");
    let rustc = std::env::var("RUSTC").unwrap_or_else(|_| "rustc".to_string());
    match Command::new(&rustc).arg("-V").output() {
        Ok(out) if out.status.success() => {
            let version = String::from_utf8_lossy(&out.stdout).trim().to_string();
            println!("cargo:rustc-env=KOTOSCOPE_BENCH_RUSTC_VERSION={version}");
        }
        Ok(out) => println!(
            "cargo:warning=`{rustc} -V` exited with {}; rustc version will be reported as unknown",
            out.status
        ),
        Err(e) => println!(
            "cargo:warning=could not run `{rustc} -V` ({e}); rustc version will be reported as unknown"
        ),
    }
}
