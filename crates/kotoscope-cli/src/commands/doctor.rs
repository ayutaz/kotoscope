use crate::config::Config;
use crate::output::{emit, OutputOpts};
use crate::paths::DataPaths;
use crate::state::State;
use kotoscope_core::Result;
use serde::Serialize;

#[derive(Serialize)]
struct Check {
    name: &'static str,
    status: &'static str, // ok | warn | fail
    detail: String,
}

fn check(name: &'static str, status: &'static str, detail: impl Into<String>) -> Check {
    Check {
        name,
        status,
        detail: detail.into(),
    }
}

pub fn run(p: &DataPaths, o: OutputOpts) -> Result<()> {
    let mut checks = vec![check(
        "version",
        "ok",
        format!(
            "kotoscope {} ({} {})",
            env!("CARGO_PKG_VERSION"),
            std::env::consts::OS,
            std::env::consts::ARCH
        ),
    )];
    checks.push(check("data_dir", "ok", p.root.display().to_string()));

    let cfg = if p.is_initialized() {
        match std::fs::read_to_string(p.config())
            .map_err(Into::into)
            .and_then(|t| Config::parse(&t))
        {
            Ok(c) => {
                checks.push(check("config", "ok", p.config().display().to_string()));
                Some(c)
            }
            Err(e) => {
                checks.push(check("config", "fail", e.to_string()));
                None
            }
        }
    } else {
        checks.push(check(
            "config",
            "fail",
            "not initialized; run `kotoscope init`",
        ));
        None
    };
    if let Some(c) = &cfg {
        checks.push(check(
            "privacy",
            "ok",
            format!(
                "telemetry={} learning={} (typing path never uses the network)",
                c.privacy.telemetry, c.privacy.learning
            ),
        ));
    }

    if cfg.is_some() {
        match super::open_store(p) {
            Ok(store) => {
                let projects = store.list_projects().map(|v| v.len()).unwrap_or(0);
                let layers = store.list_layers().map(|v| v.len()).unwrap_or(0);
                checks.push(check(
                    "database",
                    "ok",
                    format!(
                        "{} (schema v{}, {projects} projects, {layers} layers)",
                        p.database().display(),
                        kotoscope_dictionary::SCHEMA_VERSION
                    ),
                ));
                match State::load(&p.state()) {
                    Ok(st) => match &st.active_project {
                        Some(id) => match store.get_project(id) {
                            Ok(Some(rec)) if std::path::Path::new(&rec.root).is_dir() => checks
                                .push(check(
                                    "active_project",
                                    "ok",
                                    format!("{id} ({})", rec.root),
                                )),
                            Ok(Some(rec)) => checks.push(check(
                                "active_project",
                                "warn",
                                format!("{id}: root {} no longer exists", rec.root),
                            )),
                            Ok(None) => checks.push(check(
                                "active_project",
                                "warn",
                                format!("{id} is active but not registered"),
                            )),
                            Err(e) => checks.push(check("active_project", "fail", e.to_string())),
                        },
                        None => checks.push(check(
                            "active_project",
                            "ok",
                            "none (global dictionaries only)",
                        )),
                    },
                    Err(e) => checks.push(check("state", "fail", e.to_string())),
                }
            }
            Err(e) => checks.push(check("database", "fail", e.to_string())),
        }
    }

    match std::process::Command::new("git").arg("--version").output() {
        Ok(out) if out.status.success() => checks.push(check(
            "git",
            "ok",
            String::from_utf8_lossy(&out.stdout).trim().to_string(),
        )),
        _ => checks.push(check(
            "git",
            "warn",
            "git not found: git history will not be scanned",
        )),
    }

    let failed = checks.iter().filter(|c| c.status == "fail").count();
    emit(
        o,
        &serde_json::json!({ "checks": checks, "failed": failed }),
        || {
            checks
                .iter()
                .map(|c| format!("[{:<4}] {:<15} {}", c.status, c.name, c.detail))
                .collect::<Vec<_>>()
                .join("\n")
        },
    );
    if failed > 0 {
        // Exit code 1: the report was printed; some checks failed.
        std::process::exit(1);
    }
    Ok(())
}
