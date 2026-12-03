//! Locations of KotoScope's local data.
//!
//! Resolution order: `--data-dir` flag > `KOTOSCOPE_HOME` env > OS data directory.

use kotoscope_core::{KotoError, Result};
use std::path::{Path, PathBuf};

/// All files KotoScope keeps on disk. Everything lives under one directory so that
/// `kotoscope purge` can remove it completely.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataPaths {
    pub root: PathBuf,
}

impl DataPaths {
    pub fn resolve(flag: Option<&Path>) -> Result<Self> {
        if let Some(p) = flag {
            return Ok(Self {
                root: p.to_path_buf(),
            });
        }
        if let Some(env) = std::env::var_os("KOTOSCOPE_HOME").filter(|v| !v.is_empty()) {
            return Ok(Self {
                root: PathBuf::from(env),
            });
        }
        let dirs =
            directories::ProjectDirs::from("dev", "KotoScope", "KotoScope").ok_or_else(|| {
                KotoError::not_found("cannot determine the OS data directory; set KOTOSCOPE_HOME")
            })?;
        Ok(Self {
            root: dirs.data_dir().to_path_buf(),
        })
    }

    pub fn config(&self) -> PathBuf {
        self.root.join("config.toml")
    }
    pub fn database(&self) -> PathBuf {
        self.root.join("kotoscope.db")
    }
    pub fn state(&self) -> PathBuf {
        self.root.join("state.json")
    }
    pub fn exports(&self) -> PathBuf {
        self.root.join("exports")
    }

    /// `true` once `kotoscope init` has run.
    pub fn is_initialized(&self) -> bool {
        self.config().is_file()
    }

    pub fn require_initialized(&self) -> Result<()> {
        if self.is_initialized() {
            Ok(())
        } else {
            Err(KotoError::not_found(format!(
                "KotoScope is not initialized at {}; run `kotoscope init` first",
                self.root.display()
            )))
        }
    }
}

/// Create a directory (and parents) with owner-only permissions on Unix.
pub fn create_private_dir(path: &Path) -> Result<()> {
    std::fs::create_dir_all(path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

/// Atomically write a file (temp file + rename), owner-only permissions on Unix.
pub fn write_private_file(path: &Path, contents: &[u8]) -> Result<()> {
    let dir = path
        .parent()
        .ok_or_else(|| KotoError::invalid_input(format!("{} has no parent", path.display())))?;
    let tmp = dir.join(format!(
        ".{}.tmp-{}",
        path.file_name()
            .map(|n| n.to_string_lossy())
            .unwrap_or_default(),
        std::process::id()
    ));
    {
        use std::io::Write;
        let mut opts = std::fs::OpenOptions::new();
        opts.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut f = opts.open(&tmp)?;
        f.write_all(contents)?;
        f.sync_all()?;
    }
    std::fs::rename(&tmp, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flag_wins() {
        let p = DataPaths::resolve(Some(Path::new("/tmp/x"))).unwrap();
        assert_eq!(p.root, PathBuf::from("/tmp/x"));
        assert_eq!(p.database(), PathBuf::from("/tmp/x/kotoscope.db"));
    }

    #[test]
    fn atomic_private_write() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("a.json");
        write_private_file(&f, b"1").unwrap();
        write_private_file(&f, b"22").unwrap();
        assert_eq!(std::fs::read(&f).unwrap(), b"22");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&f).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }
        // no temp files left behind
        assert_eq!(std::fs::read_dir(d.path()).unwrap().count(), 1);
    }

    #[test]
    fn uninitialized_is_not_found() {
        let d = tempfile::tempdir().unwrap();
        let p = DataPaths::resolve(Some(d.path())).unwrap();
        let e = p.require_initialized().unwrap_err();
        assert_eq!(e.code, kotoscope_core::ErrorCode::NotFound);
    }
}
