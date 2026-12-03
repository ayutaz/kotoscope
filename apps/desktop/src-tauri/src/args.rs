//! Validated argument vectors for the `kotoscope` CLI.
//!
//! Every builder returns the complete argument list (starting with `--json`). Values from the
//! webview are validated here, options are passed in the `--name=value` form, and free text and
//! paths come after `--`, so that no value can be read by the CLI as an option.
//! The list is handed to `std::process::Command::args` as-is: no shell is involved.

use crate::error::GuiError;
use std::ffi::OsString;
use std::path::PathBuf;

pub type Args = Vec<OsString>;

/// Largest `--limit` the app asks for.
pub const MAX_LIMIT: usize = 500;
/// Longest surface / reading / query accepted, in characters.
pub const MAX_TEXT_CHARS: usize = 256;
/// Number of top terms requested from `scan`.
pub const SCAN_SHOW: usize = 20;

/// Export formats offered by the app (`kotoscope dictionary export --format`).
pub const EXPORT_FORMATS: &[&str] = &[
    "mozc",
    "google",
    "microsoft-ime",
    "macos",
    "atok",
    "csv",
    "json",
    "jsonl",
];

/// Term kinds accepted by `kotoscope dictionary add --kind` (`kotoscope_core::TermKind`).
pub const TERM_KINDS: &[&str] = &[
    "project",
    "type",
    "function",
    "module",
    "library",
    "tech_term",
    "file_path",
    "command",
    "product",
    "organization",
    "brand",
    "person",
    "business_term",
    "abbreviation",
    "identifier",
    "other",
];

/// Layer kinds without a scope / with a scope (`kotoscope_core::LayerKind`).
const UNSCOPED_LAYERS: &[&str] = &["global", "user", "temporary"];
const SCOPED_LAYERS: &[&str] = &["role", "team", "app", "project", "document"];
const MAX_SCOPE_CHARS: usize = 128;

/// `[a-z0-9][a-z0-9._-]{0,63}` without `..` (same rule as `kotoscope_core::ProjectId`).
pub fn project_id(s: &str) -> Result<&str, GuiError> {
    let first_ok = s
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit());
    let rest_ok = s
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '_' | '-'));
    if first_ok && rest_ok && s.len() <= 64 && !s.contains("..") {
        Ok(s)
    } else {
        Err(GuiError::invalid_input(format!(
            "プロジェクト ID {s:?} は使えません（英小文字・数字で始め、英小文字・数字・. _ - だけの 64 文字以内）"
        )))
    }
}

/// `global` / `user` / `temporary`, or `<kind>:<scope>` for role, team, app, project, document.
pub fn layer(s: &str) -> Result<&str, GuiError> {
    let ok = match s.split_once(':') {
        None => UNSCOPED_LAYERS.contains(&s),
        Some((kind, scope)) => {
            SCOPED_LAYERS.contains(&kind)
                && !scope.is_empty()
                && scope.len() <= MAX_SCOPE_CHARS
                && scope
                    .chars()
                    .next()
                    .is_some_and(|c| c.is_ascii_alphanumeric())
                && scope
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
                && !scope.contains("..")
        }
    };
    if ok {
        Ok(s)
    } else {
        Err(GuiError::invalid_input(format!(
            "辞書の層 {s:?} は使えません（global, user, temporary か、project:<ID> などの形）"
        )))
    }
}

/// Free text (surface, reading, query): trimmed, non-empty, at most [`MAX_TEXT_CHARS`],
/// no control characters.
pub fn text<'a>(field: &str, s: &'a str) -> Result<&'a str, GuiError> {
    // Checked before trimming: a newline or tab is rejected even at the ends.
    if s.chars().any(char::is_control) {
        return Err(GuiError::invalid_input(format!(
            "{field}に改行や制御文字は使えません"
        )));
    }
    let t = s.trim();
    if t.is_empty() {
        return Err(GuiError::invalid_input(format!(
            "{field}を入力してください"
        )));
    }
    if t.chars().count() > MAX_TEXT_CHARS {
        return Err(GuiError::invalid_input(format!(
            "{field}は {MAX_TEXT_CHARS} 文字以内にしてください"
        )));
    }
    Ok(t)
}

pub fn limit(n: usize) -> Result<usize, GuiError> {
    if (1..=MAX_LIMIT).contains(&n) {
        Ok(n)
    } else {
        Err(GuiError::invalid_input(format!(
            "件数は 1〜{MAX_LIMIT} にしてください（{n}）"
        )))
    }
}

pub fn export_format(s: &str) -> Result<&str, GuiError> {
    if EXPORT_FORMATS.contains(&s) {
        Ok(s)
    } else {
        Err(GuiError::invalid_input(format!(
            "書き出し形式 {s:?} には対応していません"
        )))
    }
}

pub fn term_kind(s: &str) -> Result<&str, GuiError> {
    if TERM_KINDS.contains(&s) {
        Ok(s)
    } else {
        Err(GuiError::invalid_input(format!(
            "語の種類 {s:?} は使えません"
        )))
    }
}

/// An absolute path without NUL characters.
fn absolute(p: &str) -> Result<PathBuf, GuiError> {
    if p.is_empty() || p.contains('\0') {
        return Err(GuiError::invalid_input(
            "パスが空か、使えない文字を含んでいます",
        ));
    }
    let path = PathBuf::from(p);
    if !path.is_absolute() {
        return Err(GuiError::invalid_input(format!(
            "絶対パスを指定してください: {p}"
        )));
    }
    Ok(path)
}

/// An absolute path to an existing directory.
pub fn existing_dir(p: &str) -> Result<PathBuf, GuiError> {
    let path = absolute(p)?;
    if !path.exists() {
        return Err(GuiError::not_found(format!(
            "フォルダが見つかりません: {p}"
        )));
    }
    if !path.is_dir() {
        return Err(GuiError::invalid_input(format!(
            "フォルダではありません: {p}"
        )));
    }
    Ok(path)
}

/// An absolute path to an existing regular file.
pub fn existing_file(p: &str) -> Result<PathBuf, GuiError> {
    let path = absolute(p)?;
    if !path.exists() {
        return Err(GuiError::not_found(format!(
            "ファイルが見つかりません: {p}"
        )));
    }
    if !path.is_file() {
        return Err(GuiError::invalid_input(format!(
            "ファイルではありません: {p}"
        )));
    }
    Ok(path)
}

/// An absolute path whose parent directory exists and which is not itself a directory.
pub fn output_file(p: &str) -> Result<PathBuf, GuiError> {
    let path = absolute(p)?;
    if path.is_dir() {
        return Err(GuiError::invalid_input(format!(
            "書き出し先がフォルダです: {p}"
        )));
    }
    match path.parent() {
        Some(parent) if path.file_name().is_some() && parent.is_dir() => Ok(path),
        Some(_) if path.file_name().is_some() => Err(GuiError::not_found(format!(
            "書き出し先のフォルダがありません: {p}"
        ))),
        _ => Err(GuiError::invalid_input(format!(
            "書き出し先のファイル名がありません: {p}"
        ))),
    }
}

/// `["--json", parts...]`
fn cmd(parts: &[&str]) -> Args {
    std::iter::once("--json")
        .chain(parts.iter().copied())
        .map(OsString::from)
        .collect()
}

/// `--name=value`
fn opt(name: &str, value: impl AsRef<std::ffi::OsStr>) -> OsString {
    let mut s = OsString::from(format!("--{name}="));
    s.push(value);
    s
}

/// Append `--` and the positional values.
fn positional<I, S>(mut a: Args, values: I) -> Args
where
    I: IntoIterator<Item = S>,
    S: Into<OsString>,
{
    a.push("--".into());
    a.extend(values.into_iter().map(Into::into));
    a
}

pub fn init() -> Args {
    cmd(&["init"])
}

pub fn doctor() -> Args {
    cmd(&["doctor"])
}

pub fn context_status() -> Args {
    cmd(&["context", "status"])
}

pub fn context_list() -> Args {
    cmd(&["context", "list"])
}

/// `scan`. `activate` is only passed for a real scan (a dry run saves nothing).
/// An empty or missing `id` lets the CLI derive it from the directory name.
pub fn scan(path: &str, id: Option<&str>, dry_run: bool, activate: bool) -> Result<Args, GuiError> {
    let root = existing_dir(path)?;
    let mut a = cmd(&["scan"]);
    a.push(opt("show", SCAN_SHOW.to_string()));
    if let Some(id) = id.map(str::trim).filter(|s| !s.is_empty()) {
        a.push(opt("id", project_id(id)?));
    }
    if dry_run {
        a.push("--dry-run".into());
    } else if activate {
        a.push("--activate".into());
    }
    Ok(positional(a, [root]))
}

pub fn activate(id: &str) -> Result<Args, GuiError> {
    Ok(positional(cmd(&["context", "activate"]), [project_id(id)?]))
}

pub fn deactivate() -> Args {
    cmd(&["context", "deactivate"])
}

pub fn remove(id: &str, dry_run: bool) -> Result<Args, GuiError> {
    let id = project_id(id)?;
    let mut a = cmd(&["context", "remove"]);
    if dry_run {
        a.push("--dry-run".into());
    }
    Ok(positional(a, [id]))
}

pub fn list_layers() -> Args {
    cmd(&["dictionary", "list"])
}

pub fn list_entries(layer_name: &str, n: usize) -> Result<Args, GuiError> {
    let mut a = cmd(&["dictionary", "list"]);
    a.push(opt("layer", layer(layer_name)?));
    a.push(opt("limit", limit(n)?.to_string()));
    Ok(a)
}

pub fn search(query: &str, layer_name: Option<&str>, n: usize) -> Result<Args, GuiError> {
    let query = text("検索語", query)?;
    let mut a = cmd(&["dictionary", "search"]);
    if let Some(l) = layer_name {
        a.push(opt("layer", layer(l)?));
    }
    a.push(opt("limit", limit(n)?.to_string()));
    Ok(positional(a, [query]))
}

pub fn set_enabled(
    surface: &str,
    reading: &str,
    layer_name: &str,
    enabled: bool,
) -> Result<Args, GuiError> {
    let surface = text("表記", surface)?;
    let reading = text("読み", reading)?;
    let mut a = cmd(&["dictionary", if enabled { "enable" } else { "disable" }]);
    a.push(opt("layer", layer(layer_name)?));
    Ok(positional(a, [surface, reading]))
}

pub fn add(
    surface: &str,
    reading: &str,
    kind: &str,
    layer_name: Option<&str>,
) -> Result<Args, GuiError> {
    let surface = text("表記", surface)?;
    let reading = text("読み", reading)?;
    let mut a = cmd(&["dictionary", "add"]);
    a.push(opt("kind", term_kind(kind)?));
    if let Some(l) = layer_name {
        a.push(opt("layer", layer(l)?));
    }
    Ok(positional(a, [surface, reading]))
}

pub fn correct(surface: &str, old: &str, new: &str, layer_name: &str) -> Result<Args, GuiError> {
    let surface = text("表記", surface)?;
    let old = text("今の読み", old)?;
    let new = text("新しい読み", new)?;
    let mut a = cmd(&["dictionary", "correct"]);
    a.push(opt("layer", layer(layer_name)?));
    Ok(positional(a, [surface, old, new]))
}

/// `dictionary export --output`. An empty `layers` means the active context's layers.
pub fn export(format: &str, output: &str, layers: &[String]) -> Result<Args, GuiError> {
    let format = export_format(format)?;
    let output = output_file(output)?;
    let mut a = cmd(&["dictionary", "export"]);
    a.push(opt("format", format));
    for l in layers {
        a.push(opt("layer", layer(l)?));
    }
    a.push(opt("output", output.as_os_str()));
    Ok(a)
}

pub fn validate(format: &str, file: &str) -> Result<Args, GuiError> {
    let format = export_format(format)?;
    let file = existing_file(file)?;
    let mut a = cmd(&["dictionary", "validate"]);
    a.push(opt("format", format));
    Ok(positional(a, [file]))
}

pub fn learning_reset(project: Option<&str>) -> Result<Args, GuiError> {
    let mut a = cmd(&["learning", "reset"]);
    if let Some(id) = project {
        a.push(opt("project", project_id(id)?));
    }
    Ok(a)
}

pub fn purge_preview() -> Args {
    cmd(&["purge", "--dry-run"])
}

pub fn purge() -> Args {
    cmd(&["purge", "--yes"])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::ErrorKind;

    fn strs(a: &Args) -> Vec<String> {
        a.iter().map(|s| s.to_string_lossy().into_owned()).collect()
    }

    fn invalid<T: std::fmt::Debug>(r: Result<T, GuiError>) -> GuiError {
        let e = r.expect_err("expected a validation error");
        assert_eq!(e.kind, ErrorKind::InvalidInput, "{e:?}");
        assert_eq!(
            e.exit_code, None,
            "validation errors are raised before any CLI run"
        );
        e
    }

    fn abs(dir: &tempfile::TempDir) -> String {
        dir.path().to_str().expect("utf-8 temp path").to_owned()
    }

    // ---- value validation -------------------------------------------------------------------

    #[test]
    fn project_ids_follow_the_core_rule() {
        for ok in [
            "demo",
            "a",
            "kotoscope",
            "my-app_2.0",
            "0abc",
            &"a".repeat(64),
        ] {
            assert_eq!(project_id(ok).unwrap(), ok);
        }
        for bad in [
            "",
            "Demo",
            "-x",
            ".x",
            "_x",
            "a..b",
            "a/b",
            "a b",
            "../etc",
            &"a".repeat(65),
            "日本",
        ] {
            invalid(project_id(bad));
        }
    }

    #[test]
    fn layers_follow_the_cli_text_form() {
        for ok in [
            "global",
            "user",
            "temporary",
            "project:demo",
            "role:engineer",
            "app:com.apple.terminal",
            "team:t1",
            "document:d-1",
        ] {
            assert_eq!(layer(ok).unwrap(), ok);
        }
        for bad in [
            "",
            "project",
            "project:",
            "user:x",
            "global:x",
            "unknown:x",
            "PROJECT:demo",
            "project:a b",
            "project:../x",
            "project:-x",
            "project:a:b",
            "--layer",
            "project:demo\n",
        ] {
            invalid(layer(bad));
        }
    }

    #[test]
    fn free_text_is_trimmed_and_bounded() {
        assert_eq!(text("表記", "  KotoScope ").unwrap(), "KotoScope");
        assert_eq!(text("読み", "ことすこーぷ").unwrap(), "ことすこーぷ");
        assert_eq!(
            text("表記", "-foo").unwrap(),
            "-foo",
            "leading dash is fine: it goes after --"
        );
        let long: String = "あ".repeat(MAX_TEXT_CHARS);
        assert_eq!(
            text("読み", &long).unwrap(),
            long,
            "the limit counts characters, not bytes"
        );
        invalid(text("表記", ""));
        invalid(text("表記", "   "));
        invalid(text("表記", &"a".repeat(MAX_TEXT_CHARS + 1)));
        for bad in ["a\nb", "a\0b", "a\tb", "a\u{7f}b", "a\u{1b}[0m"] {
            invalid(text("表記", bad));
        }
        let e = invalid(text("読み", ""));
        assert!(e.message.contains("読み"), "names the field: {}", e.message);
    }

    #[test]
    fn limit_is_between_1_and_max() {
        assert_eq!(limit(1).unwrap(), 1);
        assert_eq!(limit(MAX_LIMIT).unwrap(), MAX_LIMIT);
        invalid(limit(0));
        invalid(limit(MAX_LIMIT + 1));
    }

    #[test]
    fn formats_and_kinds_are_allow_listed() {
        for f in EXPORT_FORMATS {
            assert_eq!(export_format(f).unwrap(), *f);
        }
        for bad in ["", "MOZC", "bogus", "--format=mozc", "mozc "] {
            invalid(export_format(bad));
        }
        for k in TERM_KINDS {
            assert_eq!(term_kind(k).unwrap(), *k);
        }
        for bad in ["", "Other", "tech-term", "x"] {
            invalid(term_kind(bad));
        }
    }

    #[test]
    fn paths_must_be_absolute_and_exist() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("dict.txt");
        std::fs::write(&file, "x").unwrap();
        let file_s = file.to_str().unwrap().to_owned();

        assert_eq!(existing_dir(&abs(&dir)).unwrap(), dir.path());
        invalid(existing_dir("relative/dir"));
        invalid(existing_dir(""));
        invalid(existing_dir(&format!("{}\0x", abs(&dir))));
        assert_eq!(
            existing_dir(&file_s).unwrap_err().kind,
            ErrorKind::InvalidInput,
            "a file is not a directory"
        );
        let missing = dir.path().join("missing");
        assert_eq!(
            existing_dir(missing.to_str().unwrap()).unwrap_err().kind,
            ErrorKind::NotFound
        );

        assert_eq!(existing_file(&file_s).unwrap(), file);
        invalid(existing_file("dict.txt"));
        invalid(existing_file(&abs(&dir)));
        assert_eq!(
            existing_file(missing.to_str().unwrap()).unwrap_err().kind,
            ErrorKind::NotFound
        );
    }

    #[test]
    fn output_path_needs_an_existing_parent() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("kotoscope-mozc.txt");
        assert_eq!(
            output_file(out.to_str().unwrap()).unwrap(),
            out,
            "a new file is fine"
        );
        std::fs::write(&out, "old").unwrap();
        assert_eq!(
            output_file(out.to_str().unwrap()).unwrap(),
            out,
            "overwriting a chosen file is fine"
        );
        invalid(output_file("out.txt"));
        invalid(output_file(&abs(&dir)));
        let orphan = dir.path().join("no-such-dir").join("out.txt");
        assert_eq!(
            output_file(orphan.to_str().unwrap()).unwrap_err().kind,
            ErrorKind::NotFound
        );
    }

    // ---- argument vectors -------------------------------------------------------------------

    #[test]
    fn simple_commands() {
        assert_eq!(strs(&init()), ["--json", "init"]);
        assert_eq!(strs(&doctor()), ["--json", "doctor"]);
        assert_eq!(strs(&context_status()), ["--json", "context", "status"]);
        assert_eq!(strs(&context_list()), ["--json", "context", "list"]);
        assert_eq!(strs(&deactivate()), ["--json", "context", "deactivate"]);
        assert_eq!(strs(&list_layers()), ["--json", "dictionary", "list"]);
        assert_eq!(strs(&purge_preview()), ["--json", "purge", "--dry-run"]);
        assert_eq!(strs(&purge()), ["--json", "purge", "--yes"]);
    }

    #[test]
    fn scan_args() {
        let dir = tempfile::tempdir().unwrap();
        let root = abs(&dir);
        assert_eq!(
            strs(&scan(&root, None, true, false).unwrap()),
            [
                "--json",
                "scan",
                "--show=20",
                "--dry-run",
                "--",
                root.as_str()
            ]
        );
        assert_eq!(
            strs(&scan(&root, Some("demo"), false, true).unwrap()),
            [
                "--json",
                "scan",
                "--show=20",
                "--id=demo",
                "--activate",
                "--",
                root.as_str()
            ]
        );
        assert_eq!(
            strs(&scan(&root, Some("demo"), true, true).unwrap()),
            [
                "--json",
                "scan",
                "--show=20",
                "--id=demo",
                "--dry-run",
                "--",
                root.as_str()
            ],
            "a dry run never activates"
        );
        assert_eq!(
            strs(&scan(&root, Some(""), false, false).unwrap()),
            ["--json", "scan", "--show=20", "--", root.as_str()],
            "an empty id means: derive it from the directory name"
        );
        invalid(scan(&root, Some("Bad Id"), false, false));
        invalid(scan("relative", None, false, false));
    }

    #[test]
    fn context_args() {
        assert_eq!(
            strs(&activate("demo").unwrap()),
            ["--json", "context", "activate", "--", "demo"]
        );
        assert_eq!(
            strs(&remove("demo", true).unwrap()),
            ["--json", "context", "remove", "--dry-run", "--", "demo"]
        );
        assert_eq!(
            strs(&remove("demo", false).unwrap()),
            ["--json", "context", "remove", "--", "demo"]
        );
        invalid(activate("--yes"));
        invalid(remove("../x", false));
    }

    #[test]
    fn dictionary_args() {
        assert_eq!(
            strs(&list_entries("project:demo", 50).unwrap()),
            [
                "--json",
                "dictionary",
                "list",
                "--layer=project:demo",
                "--limit=50"
            ]
        );
        assert_eq!(
            strs(&search("-foo", None, 20).unwrap()),
            ["--json", "dictionary", "search", "--limit=20", "--", "-foo"]
        );
        assert_eq!(
            strs(&search(" kotoscope ", Some("user"), 5).unwrap()),
            [
                "--json",
                "dictionary",
                "search",
                "--layer=user",
                "--limit=5",
                "--",
                "kotoscope"
            ]
        );
        assert_eq!(
            strs(&set_enabled("KotoScope", "ことすこーぷ", "project:demo", false).unwrap()),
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
        assert_eq!(
            strs(&set_enabled("KotoScope", "ことすこーぷ", "project:demo", true).unwrap()),
            [
                "--json",
                "dictionary",
                "enable",
                "--layer=project:demo",
                "--",
                "KotoScope",
                "ことすこーぷ"
            ]
        );
        assert_eq!(
            strs(&add("琴鏡", "ことかがみ", "other", None).unwrap()),
            [
                "--json",
                "dictionary",
                "add",
                "--kind=other",
                "--",
                "琴鏡",
                "ことかがみ"
            ]
        );
        assert_eq!(
            strs(&add("琴鏡", "ことかがみ", "product", Some("project:demo")).unwrap()),
            [
                "--json",
                "dictionary",
                "add",
                "--kind=product",
                "--layer=project:demo",
                "--",
                "琴鏡",
                "ことかがみ"
            ]
        );
        assert_eq!(
            strs(&correct("琴鏡", "ことかがみ", "きんきょう", "user").unwrap()),
            [
                "--json",
                "dictionary",
                "correct",
                "--layer=user",
                "--",
                "琴鏡",
                "ことかがみ",
                "きんきょう"
            ]
        );
        invalid(list_entries("bogus", 50));
        invalid(list_entries("user", 0));
        invalid(search("", None, 20));
        invalid(set_enabled("a", "", "user", true));
        invalid(add("a", "あ", "bogus", None));
        invalid(add("a", "あ", "other", Some("project:")));
        invalid(correct("a", "あ", "い\n", "user"));
    }

    #[test]
    fn export_and_validate_args() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("kotoscope.txt");
        let out_s = out.to_str().unwrap();
        assert_eq!(
            strs(&export("mozc", out_s, &[]).unwrap()),
            [
                "--json",
                "dictionary",
                "export",
                "--format=mozc",
                &format!("--output={out_s}")
            ]
        );
        assert_eq!(
            strs(&export("atok", out_s, &["project:demo".into(), "user".into()]).unwrap()),
            [
                "--json",
                "dictionary",
                "export",
                "--format=atok",
                "--layer=project:demo",
                "--layer=user",
                &format!("--output={out_s}")
            ]
        );
        invalid(export("bogus", out_s, &[]));
        invalid(export("mozc", "relative.txt", &[]));
        invalid(export("mozc", out_s, &["bad layer".into()]));

        std::fs::write(&out, "# dict\n").unwrap();
        assert_eq!(
            strs(&validate("mozc", out_s).unwrap()),
            [
                "--json",
                "dictionary",
                "validate",
                "--format=mozc",
                "--",
                out_s
            ]
        );
        invalid(validate("bogus", out_s));
    }

    #[test]
    fn learning_args() {
        assert_eq!(
            strs(&learning_reset(None).unwrap()),
            ["--json", "learning", "reset"]
        );
        assert_eq!(
            strs(&learning_reset(Some("demo")).unwrap()),
            ["--json", "learning", "reset", "--project=demo"]
        );
        invalid(learning_reset(Some("Demo")));
    }
}
