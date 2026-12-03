//! Append-only lifecycle log (`%LOCALAPPDATA%\KotoScope\logs\server.log`).
//!
//! **Privacy:** only lifecycle events go here (start, stop, bind failures, abnormal connection
//! ends). Never pass key events, readings, surfaces, application text or anything derived from a
//! request payload. [`crate::ServeError`]'s `Display` is designed to be safe for this log.

use std::ffi::OsStr;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

/// The log is rotated to `<name>.1` once it grows past this size.
pub const MAX_LOG_BYTES: u64 = 1024 * 1024;

/// `<local_app_data>\KotoScope\logs\server.log`, or `None` when the variable is unset or empty.
pub fn default_log_path(local_app_data: Option<&OsStr>) -> Option<PathBuf> {
    let base = local_app_data.filter(|v| !v.is_empty())?;
    Some(
        Path::new(base)
            .join("KotoScope")
            .join("logs")
            .join("server.log"),
    )
}

/// Thread-safe append-only log file with size-based rotation.
#[derive(Debug)]
pub struct LifecycleLog {
    path: PathBuf,
    inner: Mutex<Inner>,
}

#[derive(Debug)]
struct Inner {
    file: File,
    len: u64,
}

impl LifecycleLog {
    /// Open (creating parent directories) and rotate first if the file is already too large.
    pub fn open(path: &Path) -> io::Result<Self> {
        if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
            fs::create_dir_all(dir)?;
        }
        let file = open_append(path)?;
        let len = file.metadata()?.len();
        let mut inner = Inner { file, len };
        if inner.len >= MAX_LOG_BYTES {
            rotate(path, &mut inner)?;
        }
        Ok(Self {
            path: path.to_owned(),
            inner: Mutex::new(inner),
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Append one line: `<unix seconds> <event>`. Line breaks in `event` are replaced so that one
    /// call is always one line.
    pub fn write(&self, event: &str) -> io::Result<()> {
        let secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let event: String = event
            .chars()
            .map(|c| if c == '\n' || c == '\r' { ' ' } else { c })
            .collect();
        let line = format!("{secs} {event}\n");
        // A poisoned lock only means another thread panicked mid-write; the file is still usable.
        let mut inner = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        if inner.len >= MAX_LOG_BYTES {
            rotate(&self.path, &mut inner)?;
        }
        inner.file.write_all(line.as_bytes())?;
        inner.file.flush()?;
        inner.len += line.len() as u64;
        Ok(())
    }
}

fn open_append(path: &Path) -> io::Result<File> {
    OpenOptions::new().create(true).append(true).open(path)
}

/// Move the current file to `<name>.1` (replacing an older one) and start a new file.
fn rotate(path: &Path, inner: &mut Inner) -> io::Result<()> {
    let mut old = path.as_os_str().to_owned();
    old.push(".1");
    // On Windows the open file can be renamed because std opens files with FILE_SHARE_DELETE.
    // If the rename fails the current file stays in use and the error goes to the caller.
    fs::rename(path, &old)?;
    inner.file = open_append(path)?;
    inner.len = 0;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    fn temp_dir() -> PathBuf {
        static N: AtomicU32 = AtomicU32::new(0);
        let d = std::env::temp_dir().join(format!(
            "kotoscope-server-log-test-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn default_path_is_under_local_app_data() {
        let base = PathBuf::from("C:/Users/u/AppData/Local");
        assert_eq!(
            default_log_path(Some(base.as_os_str())),
            Some(base.join("KotoScope").join("logs").join("server.log"))
        );
        assert_eq!(default_log_path(None), None);
        assert_eq!(default_log_path(Some(OsStr::new(""))), None);
    }

    #[test]
    fn creates_directories_and_appends_lines() {
        let dir = temp_dir();
        let path = dir.join("logs").join("server.log");
        let log = LifecycleLog::open(&path).unwrap();
        log.write("started").unwrap();
        log.write("stopped").unwrap();
        drop(log);
        let log = LifecycleLog::open(&path).unwrap();
        log.write("started again").unwrap();
        let text = fs::read_to_string(&path).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 3);
        for (line, ev) in lines.iter().zip(["started", "stopped", "started again"]) {
            let (ts, rest) = line.split_once(' ').unwrap();
            assert!(ts.parse::<u64>().is_ok(), "{line}");
            assert_eq!(rest, ev);
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn line_breaks_cannot_forge_entries() {
        let dir = temp_dir();
        let path = dir.join("server.log");
        let log = LifecycleLog::open(&path).unwrap();
        log.write("a\nb\r\nc").unwrap();
        let text = fs::read_to_string(&path).unwrap();
        assert_eq!(text.lines().count(), 1);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn rotates_when_too_large() {
        let dir = temp_dir();
        let path = dir.join("server.log");
        fs::create_dir_all(&dir).unwrap();
        fs::write(&path, vec![b'x'; MAX_LOG_BYTES as usize + 1]).unwrap();
        let log = LifecycleLog::open(&path).unwrap();
        log.write("fresh").unwrap();
        assert!(fs::read_to_string(&path).unwrap().ends_with(" fresh\n"));
        assert_eq!(
            fs::metadata(dir.join("server.log.1")).unwrap().len(),
            MAX_LOG_BYTES + 1
        );
        // Growing past the limit while running rotates again.
        let big = "y".repeat(MAX_LOG_BYTES as usize);
        log.write(&big).unwrap();
        log.write("after").unwrap();
        let current = fs::read_to_string(&path).unwrap();
        assert_eq!(current.lines().count(), 1);
        assert!(current.ends_with(" after\n"));
        fs::remove_dir_all(dir).unwrap();
    }
}
