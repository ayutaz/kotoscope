//! `kotoscope-server` executable.
//!
//! Started at logon from the HKLM Run key (install.ps1), so release builds use the GUI subsystem (no console
//! window). Lifecycle events go to `%LOCALAPPDATA%\KotoScope\logs\server.log`; key events and
//! text are never logged.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::process::ExitCode;

use kotoscope_server::cli::{parse_args, version_line, Command, HELP};

/// Exit code for an invalid command line.
const EXIT_USAGE: u8 = 2;

fn main() -> ExitCode {
    let command = match parse_args(std::env::args_os().skip(1)) {
        Ok(c) => c,
        Err(e) => {
            attach_parent_console();
            eprintln!("kotoscope-server: {e}");
            return ExitCode::from(EXIT_USAGE);
        }
    };
    match command {
        Command::Help => {
            attach_parent_console();
            print!("{HELP}");
            ExitCode::SUCCESS
        }
        Command::Version => {
            attach_parent_console();
            println!("{}", version_line());
            ExitCode::SUCCESS
        }
        Command::Run => run(),
    }
}

/// In a GUI-subsystem release build, `--help` / `--version` / usage errors started from a
/// terminal would print nowhere: attach to the parent console if there is one.
#[cfg(windows)]
fn attach_parent_console() {
    use windows::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
    // SAFETY: plain Win32 call without pointers. It fails when there is no parent console (or the
    // process already has one, as in debug builds); then there is nowhere else to print to.
    let _ = unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
}

#[cfg(not(windows))]
fn attach_parent_console() {}

#[cfg(not(windows))]
fn run() -> ExitCode {
    eprintln!("kotoscope-server: Windows only (the macOS front-end links the engine directly)");
    ExitCode::from(1)
}

#[cfg(windows)]
fn run() -> ExitCode {
    use std::sync::Arc;

    use kotoscope_engine::EngineOptions;
    use kotoscope_server::pipe::{PipeServer, ServerError};
    use kotoscope_server::{
        default_log_path, EngineHandlerFactory, LifecycleLog, PipeServerConfig,
    };

    /// Another server already owns the pipe (normal on a second logon-time start).
    const EXIT_ALREADY_RUNNING: u8 = 3;

    let log_path = default_log_path(std::env::var_os("LOCALAPPDATA").as_deref());
    let log = match log_path.as_deref().map(LifecycleLog::open) {
        Some(Ok(l)) => Some(l),
        Some(Err(e)) => {
            eprintln!("kotoscope-server: cannot open the log file: {e}");
            None
        }
        None => {
            eprintln!("kotoscope-server: LOCALAPPDATA is not set; logging to stderr only");
            None
        }
    };
    let log = Arc::new(log);
    let write = {
        let log = Arc::clone(&log);
        move |event: &str| match log.as_ref() {
            Some(l) => {
                if let Err(e) = l.write(event) {
                    eprintln!("kotoscope-server: log write failed ({e}): {event}");
                }
            }
            None => eprintln!("kotoscope-server: {event}"),
        }
    };

    write(&format!(
        "start {} pid={} handler=engine (dictionary-only conversion, ADR-0007)",
        version_line(),
        std::process::id()
    ));

    let server = match PipeServer::bind_current_user(PipeServerConfig::default()) {
        Ok(s) => s,
        Err(e) => {
            write(&format!("exit: {e}"));
            return match e {
                ServerError::AlreadyRunning { .. } => ExitCode::from(EXIT_ALREADY_RUNNING),
                _ => ExitCode::FAILURE,
            };
        }
    };
    write(&format!("listening on {}", server.pipe_name()));

    // Data directory: KOTOSCOPE_HOME, else the same OS data directory as the CLI.
    let factory = match EngineOptions::resolve(None).and_then(EngineHandlerFactory::open) {
        Ok(f) => {
            let write = write.clone();
            f.with_learning_error_reporter(move |code| {
                // Only the error code: learning failures must never log typed text.
                write(&format!("learning failed: {code}"));
            })
        }
        Err(e) => {
            write(&format!(
                "exit: engine failed to open: {} ({})",
                e.code, e.message
            ));
            return ExitCode::FAILURE;
        }
    };
    write(&format!(
        "engine data directory {}",
        factory.shared().data_dir().display()
    ));

    let on_closed = {
        let write = write.clone();
        move |id: u64, result: &Result<_, kotoscope_server::ServeError>| {
            // Only abnormal ends are logged; `ServeError`'s text never contains request content.
            if let Err(e) = result {
                write(&format!("connection {id} ended abnormally: {e}"));
            }
        }
    };
    match server.run(factory, on_closed) {
        Ok(never) => match never {},
        Err(e) => {
            write(&format!("exit: server stopped: {e}"));
            ExitCode::FAILURE
        }
    }
}
