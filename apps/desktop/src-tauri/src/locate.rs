//! Finding the `kotoscope` executable: the bundled sidecar next to the app first, then PATH.

use crate::error::{ErrorKind, GuiError};
use crate::model::CliSource;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

/// File name of the CLI on this platform.
pub const CLI_FILE_NAME: &str = if cfg!(windows) {
    "kotoscope.exe"
} else {
    "kotoscope"
};

/// Locate the CLI.
///
/// 1. `exe_dir/kotoscope[.exe]` — the sidecar bundled with the app (Tauri `externalBin`
///    installs it next to the app executable).
/// 2. Each **absolute** directory of `path_var` in order. Relative entries (`.`, empty) are
///    skipped so that the current directory is never searched.
///
/// Only regular files count; on Unix they must also be executable.
pub fn locate_cli(
    exe_dir: Option<&Path>,
    path_var: Option<&OsStr>,
) -> Result<(PathBuf, CliSource), GuiError> {
    if let Some(dir) = exe_dir {
        let candidate = dir.join(CLI_FILE_NAME);
        if is_executable_file(&candidate) {
            return Ok((candidate, CliSource::Sidecar));
        }
    }
    if let Some(var) = path_var {
        for dir in std::env::split_paths(var).filter(|d| d.is_absolute()) {
            let candidate = dir.join(CLI_FILE_NAME);
            if is_executable_file(&candidate) {
                return Ok((candidate, CliSource::Path));
            }
        }
    }
    let beside = exe_dir
        .map(|d| d.display().to_string())
        .unwrap_or_else(|| "（不明）".into());
    Err(GuiError::new(
        ErrorKind::CliNotFound,
        format!("{CLI_FILE_NAME} が見つかりません。アプリと同じフォルダ（{beside}）と PATH の絶対パスのフォルダを探しました"),
    ))
}

fn is_executable_file(p: &Path) -> bool {
    let Ok(meta) = std::fs::metadata(p) else {
        return false;
    };
    if !meta.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        meta.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::ErrorKind;
    use std::ffi::OsString;

    fn make_cli(dir: &Path) -> PathBuf {
        let p = dir.join(CLI_FILE_NAME);
        std::fs::write(&p, b"#!/bin/sh\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        p
    }

    fn path_of(dirs: &[&Path]) -> OsString {
        std::env::join_paths(dirs).unwrap()
    }

    #[test]
    fn prefers_the_bundled_sidecar() {
        let app = tempfile::tempdir().unwrap();
        let bin = tempfile::tempdir().unwrap();
        let sidecar = make_cli(app.path());
        make_cli(bin.path());
        let found = locate_cli(Some(app.path()), Some(&path_of(&[bin.path()]))).unwrap();
        assert_eq!(found, (sidecar, CliSource::Sidecar));
    }

    #[test]
    fn falls_back_to_path_in_order() {
        let app = tempfile::tempdir().unwrap();
        let empty = tempfile::tempdir().unwrap();
        let first = tempfile::tempdir().unwrap();
        let second = tempfile::tempdir().unwrap();
        let want = make_cli(first.path());
        make_cli(second.path());
        let found = locate_cli(
            Some(app.path()),
            Some(&path_of(&[empty.path(), first.path(), second.path()])),
        )
        .unwrap();
        assert_eq!(found, (want, CliSource::Path));
    }

    #[test]
    fn never_searches_relative_path_entries() {
        let cwd_like = tempfile::tempdir().unwrap();
        make_cli(cwd_like.path());
        // A relative entry such as "." must not be resolved against the current directory.
        let path_var =
            std::env::join_paths([Path::new("."), Path::new(""), Path::new("relative/bin")])
                .unwrap();
        let e = locate_cli(None, Some(&path_var)).unwrap_err();
        assert_eq!(e.kind, ErrorKind::CliNotFound);
    }

    #[test]
    fn ignores_directories_named_like_the_cli() {
        let app = tempfile::tempdir().unwrap();
        std::fs::create_dir(app.path().join(CLI_FILE_NAME)).unwrap();
        let e = locate_cli(Some(app.path()), None).unwrap_err();
        assert_eq!(e.kind, ErrorKind::CliNotFound);
    }

    #[cfg(unix)]
    #[test]
    fn ignores_non_executable_files() {
        let bin = tempfile::tempdir().unwrap();
        std::fs::write(bin.path().join(CLI_FILE_NAME), b"data").unwrap();
        let e = locate_cli(None, Some(&path_of(&[bin.path()]))).unwrap_err();
        assert_eq!(e.kind, ErrorKind::CliNotFound);
    }

    #[test]
    fn not_found_explains_where_it_looked() {
        let app = tempfile::tempdir().unwrap();
        let e = locate_cli(Some(app.path()), None).unwrap_err();
        assert_eq!(e.kind, ErrorKind::CliNotFound);
        assert!(e.message.contains(CLI_FILE_NAME), "{}", e.message);
        assert!(e.message.contains("PATH"), "{}", e.message);
    }
}
