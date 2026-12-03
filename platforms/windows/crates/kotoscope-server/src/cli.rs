//! Command-line parsing for `kotoscope-server`.

use std::ffi::OsString;
use std::fmt;

/// What the process should do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    /// Start the pipe server (default, used by the Run key).
    Run,
    Help,
    Version,
}

/// Invalid command line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsageError(pub String);

impl fmt::Display for UsageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for UsageError {}

/// Help text.
pub const HELP: &str = "\
kotoscope-server: per-user KotoScope engine host for the Windows text service

USAGE:
    kotoscope-server [--help] [--version]

Started at logon (HKLM Run key, written by install.ps1). Listens on the current user's named pipe
\\\\.\\pipe\\kotoscope-<user SID>-engine and exits with an error if another server
already owns it. Lifecycle events are logged to
%LOCALAPPDATA%\\KotoScope\\logs\\server.log (never key or text content).

OPTIONS:
    -h, --help       Print this help
    -V, --version    Print the version
";

/// `kotoscope-server <version>`.
pub fn version_line() -> String {
    concat!("kotoscope-server ", env!("CARGO_PKG_VERSION")).to_owned()
}

/// Parse the arguments after the program name.
pub fn parse_args<I>(args: I) -> Result<Command, UsageError>
where
    I: IntoIterator<Item = OsString>,
{
    let mut help = false;
    let mut version = false;
    for arg in args {
        match arg.to_str() {
            Some("-h" | "--help") => help = true,
            Some("-V" | "--version") => version = true,
            Some(other) => {
                return Err(UsageError(format!(
                    "unknown argument {other:?} (see --help)"
                )))
            }
            None => return Err(UsageError(format!("unknown argument {arg:?} (see --help)"))),
        }
    }
    Ok(if help {
        Command::Help
    } else if version {
        Command::Version
    } else {
        Command::Run
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Command, UsageError> {
        parse_args(args.iter().map(OsString::from))
    }

    #[test]
    fn no_arguments_runs_the_server() {
        assert_eq!(parse(&[]), Ok(Command::Run));
    }

    #[test]
    fn help_and_version() {
        assert_eq!(parse(&["--help"]), Ok(Command::Help));
        assert_eq!(parse(&["-h"]), Ok(Command::Help));
        assert_eq!(parse(&["--version"]), Ok(Command::Version));
        assert_eq!(parse(&["-V"]), Ok(Command::Version));
        // Help wins when both are given, as is conventional.
        assert_eq!(parse(&["--version", "--help"]), Ok(Command::Help));
    }

    #[test]
    fn unknown_arguments_are_errors() {
        for bad in [&["--echo"][..], &["run"], &["--help", "--bogus"], &[""]] {
            let e = parse(bad).unwrap_err();
            assert!(e.0.contains("unknown argument"), "{bad:?}: {e}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn non_unicode_argument_is_an_error() {
        use std::os::unix::ffi::OsStringExt;
        let e = parse_args([OsString::from_vec(vec![0xff, 0xfe])]).unwrap_err();
        assert!(e.0.contains("unknown argument"));
    }

    #[test]
    fn version_line_has_crate_version() {
        assert_eq!(
            version_line(),
            format!("kotoscope-server {}", env!("CARGO_PKG_VERSION"))
        );
    }
}
