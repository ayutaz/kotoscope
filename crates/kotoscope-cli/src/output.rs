//! Human / JSON output and structured errors.

use kotoscope_core::KotoError;
use serde::Serialize;
use serde_json::json;
use std::io::Write;

/// Write one line to stdout. A closed pipe (`kotoscope ... | head`, or an integration that
/// stopped reading) is not an error for a CLI: the reader asked for no more output.
/// Any other write error is reported on stderr.
fn out_line(s: &str) {
    let mut out = std::io::stdout().lock();
    if let Err(e) = writeln!(out, "{s}").and_then(|_| out.flush()) {
        if e.kind() != std::io::ErrorKind::BrokenPipe {
            let _ = writeln!(std::io::stderr(), "error[io]: cannot write output: {e}");
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OutputOpts {
    pub json: bool,
    pub verbose: bool,
    pub quiet: bool,
}

/// Print a successful result: JSON (`{"ok":true,"data":...}`) or the human text.
pub fn emit<T: Serialize>(o: OutputOpts, data: &T, human: impl FnOnce() -> String) {
    if o.json {
        out_line(&json!({ "ok": true, "data": data }).to_string());
    } else if !o.quiet {
        let text = human();
        if !text.is_empty() {
            out_line(&text);
        }
    }
}

/// Render an error. JSON errors go to stdout (machine consumers read one stream);
/// human errors go to stderr.
pub fn emit_error(o: OutputOpts, e: &KotoError) {
    if o.json {
        out_line(
            &json!({ "ok": false, "error": { "code": e.code, "message": e.message, "exit_code": e.code.exit_code() } })
                .to_string(),
        );
    } else {
        eprintln!("error[{}]: {}", e.code, e.message);
        if o.verbose {
            let mut src = std::error::Error::source(e);
            while let Some(s) = src {
                eprintln!("  caused by: {s}");
                src = s.source();
            }
        }
    }
}
