//! Running the `kotoscope` CLI and decoding its `--json` output.

use crate::error::{ErrorKind, GuiError};
use crate::locate::locate_cli;
use serde::de::DeserializeOwned;
use serde::Deserialize;
use std::ffi::OsString;
use std::path::PathBuf;
use std::process::Stdio;

/// What a finished CLI process produced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawOutput {
    /// `None` when the process was terminated by a signal.
    pub exit_code: Option<i32>,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

/// Runs the CLI with an argument vector built by [`crate::args`].
/// The production implementation is [`SystemRunner`]; tests use recorded outputs.
pub trait CliRunner: Send + Sync {
    fn run(&self, args: &[OsString]) -> Result<RawOutput, GuiError>;
}

/// Longest stderr excerpt put into an error message.
const MAX_STDERR_CHARS: usize = 2000;

/// Decode the CLI's envelope: `{"ok":true,"data":..}` or `{"ok":false,"error":{code,message,exit_code}}`.
///
/// - `ok:true` is accepted with exit code 0, or 1 (`doctor` prints its report and exits 1 when a
///   check failed).
/// - `ok:false` becomes a [`GuiError`] with the CLI's code and message.
/// - Output that is not JSON (clap usage errors print text to stderr and exit 2) becomes an error
///   whose kind follows the exit code, with the stderr text as message.
pub fn decode<T: DeserializeOwned>(out: &RawOutput) -> Result<T, GuiError> {
    #[derive(Deserialize)]
    struct Envelope {
        ok: bool,
        data: Option<serde_json::Value>,
        error: Option<CliError>,
    }
    #[derive(Deserialize)]
    struct CliError {
        code: String,
        message: String,
    }

    let code = out.exit_code;
    let stdout = String::from_utf8_lossy(&out.stdout);
    let envelope = match serde_json::from_str::<Envelope>(stdout.trim()) {
        Ok(e) => e,
        Err(_) => return Err(no_json_error(out)),
    };
    match (envelope.ok, envelope.data, envelope.error) {
        (true, Some(data), _) if matches!(code, Some(0) | Some(1)) => serde_json::from_value(data)
            .map_err(|e| {
                GuiError::unexpected(format!("kotoscope の出力の形が想定と違います: {e}"))
                    .with_exit_code(code)
            }),
        (true, Some(_), _) => Err(GuiError::unexpected(format!(
            "kotoscope が成功を返しましたが、終了コードが {} でした",
            exit_text(code)
        ))
        .with_exit_code(code)),
        (false, _, Some(err)) => {
            let kind = ErrorKind::from_cli_code(&err.code)
                .or_else(|| code.and_then(ErrorKind::from_exit_code));
            Err(match kind {
                Some(kind) => GuiError::new(kind, err.message).with_exit_code(code),
                None => GuiError::unexpected(format!("{} ({})", err.message, err.code))
                    .with_exit_code(code),
            })
        }
        _ => Err(
            GuiError::unexpected("kotoscope の出力に data / error がありません")
                .with_exit_code(code),
        ),
    }
}

fn exit_text(code: Option<i32>) -> String {
    code.map(|c| c.to_string())
        .unwrap_or_else(|| "なし（シグナルで終了）".into())
}

/// Error for output that is not the JSON envelope: the kind follows the exit code, the message
/// is the (truncated) stderr.
fn no_json_error(out: &RawOutput) -> GuiError {
    let stderr = String::from_utf8_lossy(&out.stderr);
    let stderr = stderr.trim();
    let mut detail: String = stderr.chars().take(MAX_STDERR_CHARS).collect();
    if stderr.chars().count() > MAX_STDERR_CHARS {
        detail.push_str(" …（省略）");
    }
    let kind = match out.exit_code {
        Some(0) | Some(1) | None => ErrorKind::UnexpectedOutput,
        Some(c) => ErrorKind::from_exit_code(c).unwrap_or(ErrorKind::UnexpectedOutput),
    };
    let message = if detail.is_empty() {
        format!(
            "kotoscope が JSON を出力しませんでした（終了コード {}）",
            exit_text(out.exit_code)
        )
    } else {
        detail
    };
    GuiError::new(kind, message).with_exit_code(out.exit_code)
}

/// Production runner: locates the CLI for every call (bundled sidecar, then PATH) and runs it
/// directly, without a shell, with stdin closed.
#[derive(Debug, Clone)]
pub struct SystemRunner {
    /// Directory of the app executable (where a bundled sidecar lives).
    pub exe_dir: Option<PathBuf>,
}

impl SystemRunner {
    pub fn from_current_exe() -> Self {
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(PathBuf::from));
        Self { exe_dir }
    }
}

impl CliRunner for SystemRunner {
    fn run(&self, args: &[OsString]) -> Result<RawOutput, GuiError> {
        let path_var = std::env::var_os("PATH");
        let (program, _) = locate_cli(self.exe_dir.as_deref(), path_var.as_deref())?;
        run_program(&program, args)
    }
}

/// Run `program` with `args` and capture its output. The arguments are passed to the OS as a
/// list (no shell, no globbing); stdin is closed.
pub fn run_program(program: &std::path::Path, args: &[OsString]) -> Result<RawOutput, GuiError> {
    let mut cmd = std::process::Command::new(program);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW: do not flash a console window for every CLI call.
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let out = cmd.output().map_err(|e| {
        GuiError::new(
            ErrorKind::SpawnFailed,
            format!("{} を起動できません: {e}", program.display()),
        )
    })?;
    Ok(RawOutput {
        exit_code: out.status.code(),
        stdout: out.stdout,
        stderr: out.stderr,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    #[derive(Debug, Deserialize, PartialEq)]
    struct Data {
        project: Option<String>,
        changed: bool,
    }

    fn out(code: Option<i32>, stdout: &str, stderr: &str) -> RawOutput {
        RawOutput {
            exit_code: code,
            stdout: stdout.as_bytes().to_vec(),
            stderr: stderr.as_bytes().to_vec(),
        }
    }

    #[test]
    fn decodes_success() {
        let d: Data = decode(&out(
            Some(0),
            "{\"data\":{\"changed\":true,\"project\":\"demo\"},\"ok\":true}\n",
            "",
        ))
        .unwrap();
        assert_eq!(
            d,
            Data {
                project: Some("demo".into()),
                changed: true
            }
        );
    }

    #[test]
    fn accepts_a_report_with_exit_code_1() {
        let d: Data = decode(&out(
            Some(1),
            "{\"ok\":true,\"data\":{\"changed\":false,\"project\":null}}",
            "",
        ))
        .unwrap();
        assert_eq!(
            d,
            Data {
                project: None,
                changed: false
            }
        );
    }

    #[test]
    fn success_with_another_exit_code_is_unexpected() {
        let e = decode::<Data>(&out(
            Some(3),
            "{\"ok\":true,\"data\":{\"changed\":true,\"project\":null}}",
            "",
        ))
        .unwrap_err();
        assert_eq!(e.kind, ErrorKind::UnexpectedOutput);
        assert_eq!(e.exit_code, Some(3));
    }

    #[test]
    fn decodes_structured_errors() {
        let e = decode::<Data>(&out(
            Some(3),
            "{\"error\":{\"code\":\"not_found\",\"exit_code\":3,\"message\":\"project nope is not registered\"},\"ok\":false}\n",
            "",
        ))
        .unwrap_err();
        assert_eq!(
            e,
            GuiError {
                kind: ErrorKind::NotFound,
                message: "project nope is not registered".into(),
                exit_code: Some(3)
            }
        );
    }

    #[test]
    fn unknown_error_code_falls_back_to_the_exit_code() {
        let e = decode::<Data>(&out(
            Some(4),
            "{\"ok\":false,\"error\":{\"code\":\"brand_new\",\"message\":\"m\",\"exit_code\":4}}",
            "",
        ))
        .unwrap_err();
        assert_eq!(e.kind, ErrorKind::PolicyDenied);
        assert!(e.message.contains('m'));
        let e = decode::<Data>(&out(
            Some(99),
            "{\"ok\":false,\"error\":{\"code\":\"brand_new\",\"message\":\"m\"}}",
            "",
        ))
        .unwrap_err();
        assert_eq!(e.kind, ErrorKind::UnexpectedOutput);
        assert!(e.message.contains("brand_new"), "{}", e.message);
    }

    #[test]
    fn usage_errors_without_json_use_stderr() {
        let stderr = "error: unrecognized subcommand 'frobnicate'\n\nUsage: kotoscope dictionary [OPTIONS] <COMMAND>\n";
        let e = decode::<Data>(&out(Some(2), "", stderr)).unwrap_err();
        assert_eq!(e.kind, ErrorKind::InvalidInput);
        assert_eq!(e.exit_code, Some(2));
        assert!(
            e.message.contains("unrecognized subcommand"),
            "{}",
            e.message
        );
    }

    #[test]
    fn non_json_output_is_never_success() {
        for o in [
            out(Some(0), "exported 3 entries", ""),
            out(Some(0), "", ""),
            out(Some(0), "{\"ok\":true}", ""),
            out(Some(0), "{\"ok\":false}", ""),
            out(Some(0), "[1,2]", ""),
            out(Some(1), "garbage", "boom"),
            out(None, "", "killed"),
            out(Some(101), "", "thread 'main' panicked"),
        ] {
            let e = decode::<Data>(&o).unwrap_err();
            assert!(
                matches!(e.kind, ErrorKind::UnexpectedOutput | ErrorKind::Internal),
                "{o:?} -> {e:?}"
            );
            assert_eq!(e.exit_code, o.exit_code);
        }
        let e = decode::<Data>(&out(Some(101), "", "thread 'main' panicked")).unwrap_err();
        assert!(
            e.message.contains("panicked"),
            "stderr is shown: {}",
            e.message
        );
    }

    #[test]
    fn data_of_the_wrong_shape_is_unexpected() {
        let e = decode::<Data>(&out(
            Some(0),
            "{\"ok\":true,\"data\":{\"changed\":\"yes\"}}",
            "",
        ))
        .unwrap_err();
        assert_eq!(e.kind, ErrorKind::UnexpectedOutput);
    }

    #[test]
    fn long_stderr_is_truncated() {
        let e = decode::<Data>(&out(Some(2), "", &"x".repeat(10_000))).unwrap_err();
        assert!(
            e.message.chars().count() <= MAX_STDERR_CHARS + 32,
            "{}",
            e.message.len()
        );
    }

    #[test]
    fn invalid_utf8_is_not_a_panic() {
        let o = RawOutput {
            exit_code: Some(2),
            stdout: vec![0xff, 0xfe],
            stderr: vec![0xff, b'e', b'r', b'r'],
        };
        let e = decode::<Data>(&o).unwrap_err();
        assert_eq!(e.kind, ErrorKind::InvalidInput);
        assert!(e.message.contains("err"));
    }

    /// The process runner passes every argument verbatim (no shell): metacharacters stay text.
    #[cfg(unix)]
    #[test]
    fn run_program_passes_arguments_without_a_shell() {
        let dir = tempfile::tempdir().unwrap();
        let marker = dir.path().join("pwned");
        let args: Vec<OsString> = vec![
            "a b".into(),
            format!("$(touch {})", marker.display()).into(),
            "; rm -rf /".into(),
            "--json".into(),
        ];
        let o = run_program(std::path::Path::new("/bin/echo"), &args).unwrap();
        assert_eq!(o.exit_code, Some(0));
        assert_eq!(
            String::from_utf8(o.stdout).unwrap(),
            format!("a b $(touch {}) ; rm -rf / --json\n", marker.display())
        );
        assert!(!marker.exists());
    }

    #[cfg(unix)]
    #[test]
    fn run_program_reports_exit_codes_and_stderr() {
        let o = run_program(
            std::path::Path::new("/bin/ls"),
            &["/definitely/not/here".into()],
        )
        .unwrap();
        assert_ne!(o.exit_code, Some(0));
        assert!(!o.stderr.is_empty());
    }

    #[test]
    fn missing_program_is_a_spawn_error() {
        let dir = tempfile::tempdir().unwrap();
        let e = run_program(&dir.path().join("no-such-kotoscope"), &[]).unwrap_err();
        assert_eq!(e.kind, ErrorKind::SpawnFailed);
    }
}
