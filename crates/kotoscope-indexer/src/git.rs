//! git history and working-tree diff, via the `git` CLI with hardened flags.
//!
//! A scanned repository is untrusted input. Its `.git/config` and `.gitattributes`
//! can name programs for git to run (fsmonitor, hooks, external diff, textconv,
//! clean/smudge filters, pager, gpg). Every invocation therefore:
//! - passes `-c` overrides that disable those programs (and neutralises every
//!   `filter.<driver>` found in the effective config),
//! - passes `--no-pager`, and `--no-ext-diff --no-textconv` to `diff`,
//! - sets `GIT_CONFIG_NOSYSTEM=1`, `GIT_TERMINAL_PROMPT=0`, `GIT_OPTIONAL_LOCKS=0`
//!   and removes inherited `GIT_*` variables that redirect git,
//! - bounds the amount of output read.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use kotoscope_core::{DocKind, Document};
use kotoscope_security::{is_secret_path, ScanPolicy};

use crate::scanner::DEFAULT_EXCLUDED_DIRS;
use crate::{
    detect_kind, GitOptions, SkipReason, SkippedFile, GIT_COMMIT_PREFIX, GIT_DIFF_PREFIX,
    GIT_SOURCE_REL_PATH,
};

/// Documents and skip records produced from git.
#[derive(Debug, Default)]
pub(crate) struct GitOutput {
    pub(crate) docs: Vec<Document>,
    pub(crate) skipped: Vec<SkippedFile>,
}

impl GitOutput {
    fn skip(&mut self, rel_path: impl Into<String>, reason: SkipReason) {
        self.skipped.push(SkippedFile {
            rel_path: rel_path.into(),
            reason,
        });
    }
}

#[cfg(windows)]
const NULL_DEVICE: &str = "NUL";
#[cfg(not(windows))]
const NULL_DEVICE: &str = "/dev/null";

/// Configuration overrides applied to every git invocation.
fn safe_config() -> Vec<String> {
    [
        "core.fsmonitor=false",
        &format!("core.hooksPath={NULL_DEVICE}"),
        "diff.external=",
        "core.pager=cat",
        "log.showSignature=false",
        "core.quotePath=false",
        "core.untrackedCache=false",
        "diff.noprefix=false",
        "diff.mnemonicPrefix=false",
        "color.ui=false",
        "i18n.logOutputEncoding=UTF-8",
    ]
    .iter()
    .map(|s| (*s).to_string())
    .collect()
}

/// Inherited environment variables that could redirect git or make it run programs.
const UNSAFE_ENV: &[&str] = &[
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_OBJECT_DIRECTORY",
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_COMMON_DIR",
    "GIT_NAMESPACE",
    "GIT_EXTERNAL_DIFF",
    "GIT_DIFF_OPTS",
    "GIT_PAGER",
    "PAGER",
    "GIT_EDITOR",
    "GIT_SSH",
    "GIT_SSH_COMMAND",
    "GIT_ASKPASS",
    "SSH_ASKPASS",
    "GIT_CONFIG",
    "GIT_CONFIG_PARAMETERS",
    "GIT_CONFIG_COUNT",
    "GIT_CONFIG_SYSTEM",
    "GIT_ATTR_SOURCE",
    "GIT_TRACE",
];

/// Cap on captured stderr (only used for error messages).
const STDERR_LIMIT: u64 = 64 * 1024;

#[derive(Debug)]
enum GitError {
    /// The `git` executable could not be started.
    NotInstalled(String),
    /// git exited with a failure status (`code` is `None` if killed by a signal).
    Failed { code: Option<i32>, msg: String },
    /// More than the allowed number of output bytes.
    OutputTooLarge,
    /// I/O error talking to the child process.
    Io(String),
}

impl GitError {
    fn into_reason(self) -> SkipReason {
        match self {
            GitError::NotInstalled(m) => {
                SkipReason::GitUnavailable(format!("git executable not available: {m}"))
            }
            GitError::Failed { msg, .. } => SkipReason::GitUnavailable(msg),
            GitError::OutputTooLarge => SkipReason::LimitReached,
            GitError::Io(m) => SkipReason::Io(m),
        }
    }
}

struct Git {
    root: PathBuf,
    config: Vec<String>,
    output_limit: u64,
}

impl Git {
    fn command(&self, args: &[&str]) -> Command {
        let mut cmd = Command::new("git");
        cmd.arg("--no-pager");
        for kv in &self.config {
            cmd.arg("-c").arg(kv);
        }
        cmd.arg("-C").arg(&self.root).args(args);
        for var in UNSAFE_ENV {
            cmd.env_remove(var);
        }
        cmd.env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_OPTIONAL_LOCKS", "0")
            .env("GIT_PAGER", "cat")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        cmd
    }

    /// Run git and return its stdout (at most `output_limit` bytes).
    fn run(&self, args: &[&str]) -> Result<Vec<u8>, GitError> {
        let mut child = self
            .command(args)
            .spawn()
            .map_err(|e| GitError::NotInstalled(e.to_string()))?;
        let stderr = child.stderr.take();
        let stderr_reader = std::thread::spawn(move || {
            let mut buf = Vec::new();
            if let Some(err) = stderr {
                // Drain fully so the child never blocks on a full pipe; keep a prefix.
                let mut limited = err.take(STDERR_LIMIT);
                let read = limited.read_to_end(&mut buf);
                let mut rest = limited.into_inner();
                let drained = std::io::copy(&mut rest, &mut std::io::sink());
                if let Err(e) = read.and(drained.map(|_| 0)) {
                    buf.extend_from_slice(format!("\n(stderr read error: {e})").as_bytes());
                }
            }
            buf
        });

        let mut out = Vec::new();
        let read_result = match child.stdout.take() {
            Some(stdout) => stdout
                .take(self.output_limit.saturating_add(1))
                .read_to_end(&mut out)
                .map(|_| ()),
            None => Ok(()),
        };
        let too_large = out.len() as u64 > self.output_limit;
        if too_large {
            // Stop git instead of waiting for it to write everything.
            child.kill().map_err(|e| GitError::Io(e.to_string()))?;
        }
        let status = child.wait().map_err(|e| GitError::Io(e.to_string()))?;
        let stderr = stderr_reader
            .join()
            .map_err(|_| GitError::Io("stderr reader thread panicked".to_string()))?;
        read_result.map_err(|e| GitError::Io(e.to_string()))?;
        if too_large {
            return Err(GitError::OutputTooLarge);
        }
        if !status.success() {
            let mut msg = String::from_utf8_lossy(&stderr).trim().to_string();
            if msg.is_empty() {
                msg = format!("git {} failed with {status}", args.first().unwrap_or(&""));
            }
            return Err(GitError::Failed {
                code: status.code(),
                msg,
            });
        }
        Ok(out)
    }
}

/// Read commit messages and working-tree added lines below `root`.
pub(crate) fn collect(
    source_id: &str,
    root: &Path,
    opts: &GitOptions,
    policy: &ScanPolicy,
) -> GitOutput {
    let mut out = GitOutput::default();
    let mut git = Git {
        root: root.to_path_buf(),
        config: safe_config(),
        output_limit: policy.max_total_bytes,
    };

    match git.run(&["rev-parse", "--is-inside-work-tree"]) {
        Ok(stdout) if stdout.trim_ascii() == b"true" => {}
        Ok(_) => {
            out.skip(
                GIT_SOURCE_REL_PATH,
                SkipReason::GitUnavailable("source root is not inside a git work tree".into()),
            );
            return out;
        }
        Err(e) => {
            out.skip(GIT_SOURCE_REL_PATH, e.into_reason());
            return out;
        }
    }

    match filter_drivers(&git) {
        Ok(drivers) => {
            for d in drivers {
                for key in ["clean", "smudge", "process"] {
                    git.config.push(format!("filter.{d}.{key}="));
                }
                git.config.push(format!("filter.{d}.required=false"));
            }
        }
        Err(e) => {
            // Without the driver list we cannot neutralise filters: do not run diff.
            out.skip(GIT_SOURCE_REL_PATH, e.into_reason());
            return out;
        }
    }

    if opts.include_history && opts.max_commits > 0 {
        collect_history(&git, source_id, opts.max_commits, &mut out);
    }
    if opts.include_working_diff {
        collect_diff(&git, source_id, policy, &mut out);
    }
    out
}

/// Names of all `filter.<driver>.*` entries in the effective configuration.
fn filter_drivers(git: &Git) -> Result<Vec<String>, GitError> {
    let stdout = match git.run(&[
        "config",
        "--null",
        "--name-only",
        "--get-regexp",
        r"^filter\.",
    ]) {
        Ok(s) => s,
        // `git config --get-regexp` exits with 1 when nothing matches.
        Err(GitError::Failed { code: Some(1), .. }) => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    let mut drivers = Vec::new();
    for name in stdout.split(|b| *b == 0) {
        let Ok(name) = std::str::from_utf8(name) else {
            continue;
        };
        let name = name.trim();
        if let Some((driver, _key)) = name
            .strip_prefix("filter.")
            .and_then(|rest| rest.rsplit_once('.'))
        {
            if !driver.is_empty() && !drivers.iter().any(|d| d == driver) {
                drivers.push(driver.to_string());
            }
        }
    }
    Ok(drivers)
}

const FIELD_SEP: u8 = 0x1f;
const RECORD_SEP: u8 = 0x1e;

fn collect_history(git: &Git, source_id: &str, max_commits: usize, out: &mut GitOutput) {
    let n = max_commits.to_string();
    let stdout = match git.run(&[
        "log",
        "--no-merges",
        "-n",
        &n,
        "--abbrev=12",
        "--no-color",
        "--encoding=UTF-8",
        "--format=%h%x1f%B%x1e",
        "--",
        ".",
    ]) {
        Ok(s) => s,
        Err(e) => {
            out.skip(GIT_SOURCE_REL_PATH, e.into_reason());
            return;
        }
    };
    for record in stdout.split(|b| *b == RECORD_SEP) {
        let record = record.trim_ascii_start();
        if record.is_empty() {
            continue;
        }
        let Some(pos) = record.iter().position(|b| *b == FIELD_SEP) else {
            out.skip(
                GIT_SOURCE_REL_PATH,
                SkipReason::ParseError("malformed git log record".into()),
            );
            continue;
        };
        let (sha, msg) = (&record[..pos], &record[pos + 1..]);
        let sha = String::from_utf8_lossy(sha).trim().to_string();
        let rel_path = format!("{GIT_COMMIT_PREFIX}{sha}");
        match std::str::from_utf8(msg) {
            Ok(msg) => out.docs.push(Document {
                source_id: source_id.to_string(),
                rel_path,
                kind: DocKind::GitCommit,
                language: None,
                text: msg.trim().to_string(),
            }),
            Err(_) => out.skip(rel_path, SkipReason::UnsupportedEncoding),
        }
    }
}

/// Added lines of one file in the working-tree diff.
struct FileDiff {
    path: String,
    added: Vec<u8>,
}

fn collect_diff(git: &Git, source_id: &str, policy: &ScanPolicy, out: &mut GitOutput) {
    let stdout = match git.run(&[
        "diff",
        "HEAD",
        "--no-ext-diff",
        "--no-textconv",
        "--no-color",
        "--relative",
        "-U0",
        "--src-prefix=a/",
        "--dst-prefix=b/",
        "--",
        ".",
    ]) {
        Ok(s) => s,
        Err(e) => {
            out.skip(GIT_SOURCE_REL_PATH, e.into_reason());
            return;
        }
    };
    for file in parse_added_lines(&stdout) {
        let rel_path = format!("{GIT_DIFF_PREFIX}{}", file.path);
        let path = Path::new(&file.path);
        if is_secret_path(path).is_some() {
            out.skip(rel_path, SkipReason::SecretFile);
            continue;
        }
        if path
            .components()
            .any(|c| DEFAULT_EXCLUDED_DIRS.contains(&c.as_os_str().to_string_lossy().as_ref()))
        {
            out.skip(rel_path, SkipReason::Ignored);
            continue;
        }
        if file.added.is_empty() {
            continue;
        }
        if file.added.len() as u64 > policy.max_file_bytes {
            out.skip(rel_path, SkipReason::TooLarge);
            continue;
        }
        let Ok(text) = String::from_utf8(file.added) else {
            out.skip(rel_path, SkipReason::UnsupportedEncoding);
            continue;
        };
        let language = match detect_kind(path) {
            Some((DocKind::Code, lang)) => lang,
            _ => None,
        };
        out.docs.push(Document {
            source_id: source_id.to_string(),
            rel_path,
            kind: DocKind::GitDiff,
            language,
            text,
        });
    }
}

/// Parse a unified diff and collect added lines per destination path.
///
/// Files whose header path is quoted (control characters in the name) or that were
/// deleted (`+++ /dev/null`) are not returned.
fn parse_added_lines(diff: &[u8]) -> Vec<FileDiff> {
    let mut files: Vec<FileDiff> = Vec::new();
    let mut current: Option<usize> = None;
    let mut in_header = false;
    for line in diff.split(|b| *b == b'\n') {
        if line.starts_with(b"diff --git ") {
            in_header = true;
            current = None;
            continue;
        }
        if in_header {
            if let Some(path) = line.strip_prefix(b"+++ b/") {
                if let Ok(path) = std::str::from_utf8(path) {
                    files.push(FileDiff {
                        path: path.to_string(),
                        added: Vec::new(),
                    });
                    current = Some(files.len() - 1);
                }
            } else if line.starts_with(b"@@") {
                in_header = false;
            }
            continue;
        }
        if line.starts_with(b"@@") {
            continue;
        }
        if let (Some(idx), Some(added)) = (current, line.strip_prefix(b"+")) {
            let buf = &mut files[idx].added;
            buf.extend_from_slice(added);
            buf.push(b'\n');
        }
    }
    files
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_added_lines_per_file_including_plus_prefixed_content() {
        let diff = b"diff --git a/src/a.rs b/src/a.rs\n\
index 111..222 100644\n\
--- a/src/a.rs\n\
+++ b/src/a.rs\n\
@@ -1,0 +2,2 @@\n\
+fn added() {}\n\
++++ looks like a header\n\
diff --git a/old.txt b/old.txt\n\
deleted file mode 100644\n\
--- a/old.txt\n\
+++ /dev/null\n\
@@ -1 +0,0 @@\n\
-gone\n\
diff --git a/b.md b/b.md\n\
--- a/b.md\n\
+++ b/b.md\n\
@@ -1 +1 @@\n\
-old\n\
+new\n";
        let files = parse_added_lines(diff);
        assert_eq!(files.len(), 2);
        assert_eq!(files[0].path, "src/a.rs");
        assert_eq!(files[0].added, b"fn added() {}\n+++ looks like a header\n");
        assert_eq!(files[1].path, "b.md");
        assert_eq!(files[1].added, b"new\n");
    }

    #[test]
    fn safe_config_disables_command_hooks() {
        let cfg = safe_config();
        for needle in [
            "core.fsmonitor=false",
            "diff.external=",
            "core.pager=cat",
            "log.showSignature=false",
        ] {
            assert!(cfg.iter().any(|c| c == needle), "{needle}");
        }
        assert!(cfg.iter().any(|c| c.starts_with("core.hooksPath=")));
    }
}
