//! One method per app feature: validate the request, run the CLI, decode the result.
//! The Tauri commands in `lib.rs` only move these calls off the UI thread.

use crate::args;
use crate::error::GuiError;
use crate::model::*;
use crate::runner::{decode, CliRunner};
use serde::de::DeserializeOwned;

pub struct Backend<R: CliRunner> {
    runner: R,
}

impl<R: CliRunner> Backend<R> {
    pub fn new(runner: R) -> Self {
        Self { runner }
    }

    fn call<T: DeserializeOwned>(&self, args: args::Args) -> Result<T, GuiError> {
        decode(&self.runner.run(&args)?)
    }

    pub fn init_data(&self) -> Result<InitResult, GuiError> {
        self.call(args::init())
    }

    pub fn doctor(&self) -> Result<DoctorReport, GuiError> {
        self.call(args::doctor())
    }

    pub fn context_status(&self) -> Result<ContextStatus, GuiError> {
        self.call(args::context_status())
    }

    pub fn list_projects(&self) -> Result<Vec<Project>, GuiError> {
        self.call(args::context_list())
    }

    pub fn scan_project(
        &self,
        path: &str,
        id: Option<&str>,
        dry_run: bool,
        activate: bool,
    ) -> Result<ScanResult, GuiError> {
        self.call(args::scan(path, id, dry_run, activate)?)
    }

    pub fn activate_project(&self, id: &str) -> Result<ActiveChange, GuiError> {
        self.call(args::activate(id)?)
    }

    pub fn deactivate_project(&self) -> Result<ActiveChange, GuiError> {
        self.call(args::deactivate())
    }

    pub fn remove_project(&self, id: &str, dry_run: bool) -> Result<RemoveResult, GuiError> {
        self.call(args::remove(id, dry_run)?)
    }

    pub fn list_layers(&self) -> Result<Vec<LayerSummary>, GuiError> {
        self.call(args::list_layers())
    }

    pub fn list_entries(&self, layer: &str, limit: usize) -> Result<Vec<Entry>, GuiError> {
        self.call(args::list_entries(layer, limit)?)
    }

    pub fn search_entries(
        &self,
        query: &str,
        layer: Option<&str>,
        limit: usize,
    ) -> Result<Vec<Entry>, GuiError> {
        self.call(args::search(query, layer, limit)?)
    }

    pub fn set_entry_enabled(
        &self,
        surface: &str,
        reading: &str,
        layer: &str,
        enabled: bool,
    ) -> Result<ToggleResult, GuiError> {
        self.call(args::set_enabled(surface, reading, layer, enabled)?)
    }

    pub fn add_entry(
        &self,
        surface: &str,
        reading: &str,
        kind: &str,
        layer: Option<&str>,
    ) -> Result<Entry, GuiError> {
        self.call(args::add(surface, reading, kind, layer)?)
    }

    pub fn correct_reading(
        &self,
        surface: &str,
        old: &str,
        new: &str,
        layer: &str,
    ) -> Result<CorrectResult, GuiError> {
        self.call(args::correct(surface, old, new, layer)?)
    }

    /// Export, then validate the written file with the same format. The CLI already refuses to
    /// write a file its target IME would reject; the second call reports the warnings and the
    /// entry count as read back from the file.
    pub fn export_dictionary(
        &self,
        format: &str,
        output: &str,
        layers: &[String],
    ) -> Result<ExportOutcome, GuiError> {
        // Validate the file we asked for (already checked by `args::export`), not a path echoed
        // back by the CLI.
        let export: ExportResult = self.call(args::export(format, output, layers)?)?;
        let validation = self.validate_dictionary(format, output)?;
        Ok(ExportOutcome { export, validation })
    }

    pub fn validate_dictionary(&self, format: &str, file: &str) -> Result<Validation, GuiError> {
        self.call(args::validate(format, file)?)
    }

    pub fn reset_learning(&self, project: Option<&str>) -> Result<LearningReset, GuiError> {
        self.call(args::learning_reset(project)?)
    }

    pub fn purge_preview(&self) -> Result<PurgeResult, GuiError> {
        self.call(args::purge_preview())
    }

    /// Delete all KotoScope data. `confirm` must be true (the UI asks the user first).
    pub fn purge_data(&self, confirm: bool) -> Result<PurgeResult, GuiError> {
        if !confirm {
            return Err(GuiError::invalid_input("全データの削除には確認が必要です"));
        }
        self.call(args::purge())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::ErrorKind;
    use crate::runner::RawOutput;
    use std::collections::VecDeque;
    use std::ffi::OsString;
    use std::sync::Mutex;

    /// Recorded CLI outputs (kotoscope 0.1.0, 2026-12-03; home paths anonymized).
    macro_rules! fixture {
        ($name:literal) => {
            include_str!(concat!("../tests/fixtures/", $name, ".json"))
        };
    }

    /// Returns queued outputs in order and records every argument vector it was given.
    #[derive(Default)]
    struct FakeRunner {
        outputs: Mutex<VecDeque<RawOutput>>,
        calls: Mutex<Vec<Vec<String>>>,
    }

    impl FakeRunner {
        fn with(outputs: &[(i32, &str)]) -> Self {
            let f = FakeRunner::default();
            for (code, stdout) in outputs {
                f.outputs.lock().unwrap().push_back(RawOutput {
                    exit_code: Some(*code),
                    stdout: stdout.as_bytes().to_vec(),
                    stderr: Vec::new(),
                });
            }
            f
        }
    }

    impl CliRunner for FakeRunner {
        fn run(&self, args: &[OsString]) -> Result<RawOutput, GuiError> {
            self.calls.lock().unwrap().push(
                args.iter()
                    .map(|a| a.to_string_lossy().into_owned())
                    .collect(),
            );
            Ok(self
                .outputs
                .lock()
                .unwrap()
                .pop_front()
                .expect("unexpected extra CLI call"))
        }
    }

    impl CliRunner for &FakeRunner {
        fn run(&self, args: &[OsString]) -> Result<RawOutput, GuiError> {
            (*self).run(args)
        }
    }

    fn calls(f: &FakeRunner) -> Vec<Vec<String>> {
        f.calls.lock().unwrap().clone()
    }

    #[test]
    fn doctor_reports_failed_checks_as_data() {
        let f = FakeRunner::with(&[(1, fixture!("doctor_uninitialized"))]);
        let r = Backend::new(&f).doctor().unwrap();
        assert_eq!(r.failed, 1);
        let config = r.checks.iter().find(|c| c.name == "config").unwrap();
        assert_eq!(config.status, CheckStatus::Fail);
        assert!(config.detail.contains("kotoscope init"));
        assert_eq!(calls(&f), [["--json", "doctor"]]);
    }

    #[test]
    fn doctor_ok() {
        let f = FakeRunner::with(&[(0, fixture!("doctor_ok"))]);
        let r = Backend::new(&f).doctor().unwrap();
        assert_eq!(r.failed, 0);
        assert!(r.checks.iter().all(|c| c.status == CheckStatus::Ok));
        assert!(r
            .checks
            .iter()
            .any(|c| c.name == "privacy" && c.detail.contains("telemetry=false")));
    }

    #[test]
    fn init_and_status() {
        let f = FakeRunner::with(&[
            (0, fixture!("init")),
            (0, fixture!("context_status_none")),
            (0, fixture!("context_status_active")),
        ]);
        let b = Backend::new(&f);
        let i = b.init_data().unwrap();
        assert!(i.created && !i.dry_run);
        assert!(i.database.ends_with("kotoscope.db"));
        let s = b.context_status().unwrap();
        assert_eq!(s.project, None);
        assert_eq!(s.layers, ["temporary", "user", "global"]);
        let s = b.context_status().unwrap();
        assert_eq!(s.project.as_deref(), Some("demo"));
        assert_eq!(s.source.as_deref(), Some("manual"));
        assert_eq!(s.layers, ["temporary", "user", "project:demo", "global"]);
        assert_eq!(
            calls(&f),
            [
                vec!["--json", "init"],
                vec!["--json", "context", "status"],
                vec!["--json", "context", "status"]
            ]
        );
    }

    #[test]
    fn projects() {
        let f = FakeRunner::with(&[
            (0, fixture!("context_list_empty")),
            (0, fixture!("context_list")),
            (0, fixture!("context_activate")),
            (0, fixture!("context_deactivate")),
            (0, fixture!("context_remove")),
        ]);
        let b = Backend::new(&f);
        assert!(b.list_projects().unwrap().is_empty());
        let p = b.list_projects().unwrap();
        assert_eq!(p.len(), 1);
        assert_eq!(
            (
                p[0].id.as_str(),
                p[0].entries,
                p[0].active,
                p[0].role.as_deref()
            ),
            ("demo", 3, false, None)
        );
        assert_eq!(
            b.activate_project("demo").unwrap(),
            ActiveChange {
                project: Some("demo".into()),
                changed: true
            }
        );
        // Recorded after `context remove demo`, which already cleared the active project.
        assert_eq!(
            b.deactivate_project().unwrap(),
            ActiveChange {
                project: None,
                changed: false
            }
        );
        let r = b.remove_project("demo", false).unwrap();
        assert_eq!((r.project.as_str(), r.dry_run), ("demo", false));
        assert_eq!(
            calls(&f)[2..],
            [
                vec!["--json", "context", "activate", "--", "demo"],
                vec!["--json", "context", "deactivate"],
                vec!["--json", "context", "remove", "--", "demo"],
            ]
        );
    }

    #[test]
    fn scan_dry_run_then_real_scan() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_str().unwrap();
        let f = FakeRunner::with(&[(0, fixture!("scan_dry_run")), (0, fixture!("scan"))]);
        let b = Backend::new(&f);
        let d = b.scan_project(root, None, true, true).unwrap();
        assert!(d.dry_run && !d.regenerated);
        assert_eq!(
            (d.files_indexed, d.terms, d.entries, d.layer_version),
            (1, 3, 3, None)
        );
        assert_eq!(d.top[0].surface, "SQLite");
        assert_eq!(d.top[0].readings[0], "えすきゅーらいと");
        let s = b.scan_project(root, Some("demo"), false, true).unwrap();
        assert!(!s.dry_run && s.regenerated);
        assert_eq!(
            (s.project.as_str(), s.added, s.layer_version),
            ("demo", 3, Some(1))
        );
        assert_eq!(s.timings.as_ref().map(|t| t.store_ms), Some(0));
        assert_eq!(
            calls(&f),
            [
                vec!["--json", "scan", "--show=20", "--dry-run", "--", root],
                vec![
                    "--json",
                    "scan",
                    "--show=20",
                    "--id=demo",
                    "--activate",
                    "--",
                    root
                ],
            ]
        );
    }

    #[test]
    fn scan_validates_before_running() {
        let f = FakeRunner::default();
        let b = Backend::new(&f);
        assert_eq!(
            b.scan_project("relative/path", None, true, false)
                .unwrap_err()
                .kind,
            ErrorKind::InvalidInput
        );
        let missing = std::env::temp_dir().join("kotoscope-definitely-not-here");
        assert_eq!(
            b.scan_project(&missing.to_string_lossy(), None, true, false)
                .unwrap_err()
                .kind,
            ErrorKind::NotFound
        );
        assert!(
            calls(&f).is_empty(),
            "the CLI is not run for invalid requests"
        );
    }

    #[test]
    fn layers_come_back_as_text() {
        let f = FakeRunner::with(&[(0, fixture!("dictionary_list_layers"))]);
        let l = Backend::new(&f).list_layers().unwrap();
        assert_eq!(l.len(), 1);
        assert_eq!(
            (
                l[0].layer.as_str(),
                l[0].entries,
                l[0].enabled_entries,
                l[0].version
            ),
            ("project:demo", 3, 3, 1)
        );
        assert!(l[0].updated_at.is_some());
    }

    #[test]
    fn entries_search_and_edits() {
        let f = FakeRunner::with(&[
            (0, fixture!("dictionary_list_entries")),
            (0, fixture!("dictionary_search")),
            (0, fixture!("dictionary_add")),
            (0, fixture!("dictionary_disable")),
            (0, fixture!("dictionary_correct")),
        ]);
        let b = Backend::new(&f);
        let e = b.list_entries("project:demo", 2).unwrap();
        assert_eq!(e.len(), 2);
        assert_eq!(
            (e[0].surface.as_str(), e[0].layer.as_str(), e[0].enabled),
            ("SQLite", "project:demo", true)
        );
        let s = b.search_entries("kotoscope", None, 2).unwrap();
        assert_eq!(s[0].surface, "KotoScope");
        let a = b.add_entry("琴鏡", "ことかがみ", "other", None).unwrap();
        assert_eq!(
            (a.layer.as_str(), a.readings.as_slice()),
            ("user", ["ことかがみ".to_string()].as_slice())
        );
        let t = b
            .set_entry_enabled("KotoScope", "ことすこーぷ", "project:demo", false)
            .unwrap();
        assert!(!t.enabled && !t.dry_run);
        let c = b
            .correct_reading("琴鏡", "ことかがみ", "きんきょう", "user")
            .unwrap();
        assert_eq!(
            (c.old.as_str(), c.new.as_str()),
            ("ことかがみ", "きんきょう")
        );
        assert_eq!(calls(&f).len(), 5);
        assert_eq!(
            calls(&f)[3],
            [
                "--json",
                "dictionary",
                "disable",
                "--layer=project:demo",
                "--",
                "KotoScope",
                "ことすこーぷ"
            ]
        );
    }

    #[test]
    fn export_is_followed_by_validation_of_the_same_file() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("kotoscope-mozc.txt");
        let out_s = out.to_str().unwrap().to_owned();
        let f = FakeRunner::with(&[
            (0, fixture!("dictionary_export")),
            (0, fixture!("dictionary_validate")),
        ]);
        // The fake CLI does not write the file; the real one does before validation runs.
        std::fs::write(&out, "# written by the CLI\n").unwrap();
        let r = Backend::new(&f)
            .export_dictionary("mozc", &out_s, &[])
            .unwrap();
        assert_eq!((r.export.written, r.export.skipped), (3, 0));
        assert!(r.validation.valid);
        assert_eq!(r.validation.entries, 3);
        assert_eq!(
            calls(&f),
            [
                vec![
                    "--json".to_string(),
                    "dictionary".into(),
                    "export".into(),
                    "--format=mozc".into(),
                    format!("--output={out_s}")
                ],
                vec![
                    "--json".to_string(),
                    "dictionary".into(),
                    "validate".into(),
                    "--format=mozc".into(),
                    "--".into(),
                    out_s.clone()
                ],
            ]
        );
    }

    #[test]
    fn export_failure_skips_validation() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("x.txt");
        let f = FakeRunner::with(&[(
            8,
            "{\"error\":{\"code\":\"parse\",\"exit_code\":8,\"message\":\"mozc 形式の検証で 1 件のエラー\"},\"ok\":false}",
        )]);
        let e = Backend::new(&f)
            .export_dictionary("mozc", out.to_str().unwrap(), &[])
            .unwrap_err();
        assert_eq!((e.kind, e.exit_code), (ErrorKind::Parse, Some(8)));
        assert_eq!(calls(&f).len(), 1);
    }

    #[test]
    fn invalid_dictionary_file_is_a_parse_error() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("bad.txt");
        std::fs::write(&file, "bad").unwrap();
        let f = FakeRunner::with(&[(8, fixture!("dictionary_validate_invalid"))]);
        let e = Backend::new(&f)
            .validate_dictionary("mozc", file.to_str().unwrap())
            .unwrap_err();
        assert_eq!((e.kind, e.exit_code), (ErrorKind::Parse, Some(8)));
        assert!(
            e.message.contains("mozc 形式の検証で 2 件のエラー"),
            "{}",
            e.message
        );
    }

    #[test]
    fn learning_reset() {
        let f = FakeRunner::with(&[(0, fixture!("learning_reset"))]);
        let r = Backend::new(&f).reset_learning(None).unwrap();
        assert_eq!(
            r,
            LearningReset {
                project: None,
                removed: 0,
                dry_run: false
            }
        );
        assert_eq!(calls(&f), [["--json", "learning", "reset"]]);
    }

    #[test]
    fn purge_needs_confirmation() {
        let f = FakeRunner::with(&[(0, fixture!("purge_dry_run")), (0, fixture!("purge"))]);
        let b = Backend::new(&f);
        let e = b.purge_data(false).unwrap_err();
        assert_eq!(e.kind, ErrorKind::InvalidInput);
        assert!(calls(&f).is_empty(), "nothing runs without confirmation");
        let p = b.purge_preview().unwrap();
        assert!(p.dry_run);
        assert_eq!(p.removed.len(), 3);
        let r = b.purge_data(true).unwrap();
        assert!(!r.dry_run);
        assert_eq!(
            calls(&f),
            [
                ["--json", "purge", "--dry-run"],
                ["--json", "purge", "--yes"]
            ]
        );
    }

    #[test]
    fn cli_errors_are_passed_through() {
        let f = FakeRunner::with(&[
            (3, fixture!("error_not_found")),
            (2, fixture!("error_purge_without_yes")),
        ]);
        let b = Backend::new(&f);
        let e = b.activate_project("nope").unwrap_err();
        assert_eq!((e.kind, e.exit_code), (ErrorKind::NotFound, Some(3)));
        assert_eq!(e.message, "project nope is not registered");
        let e = b.purge_data(true).unwrap_err();
        assert_eq!((e.kind, e.exit_code), (ErrorKind::InvalidInput, Some(2)));
    }

    #[test]
    fn usage_error_text_is_reported() {
        let f = FakeRunner::default();
        f.outputs.lock().unwrap().push_back(RawOutput {
            exit_code: Some(2),
            stdout: include_bytes!("../tests/fixtures/usage_error.stdout").to_vec(),
            stderr: include_bytes!("../tests/fixtures/usage_error.stderr").to_vec(),
        });
        let e = Backend::new(&f).list_layers().unwrap_err();
        assert_eq!(e.kind, ErrorKind::InvalidInput);
        assert!(e.message.contains("unrecognized subcommand"));
    }

    #[test]
    fn runner_errors_are_passed_through() {
        struct Missing;
        impl CliRunner for Missing {
            fn run(&self, _: &[OsString]) -> Result<RawOutput, GuiError> {
                Err(GuiError::new(ErrorKind::CliNotFound, "kotoscope not found"))
            }
        }
        assert_eq!(
            Backend::new(Missing).doctor().unwrap_err().kind,
            ErrorKind::CliNotFound
        );
    }
}
