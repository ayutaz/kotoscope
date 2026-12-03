use crate::cli::PurgeArgs;
use crate::output::{emit, OutputOpts};
use crate::paths::DataPaths;
use kotoscope_core::{KotoError, Result};
use serde::Serialize;
use std::path::PathBuf;

#[derive(Serialize)]
struct PurgeResult {
    dry_run: bool,
    removed: Vec<String>,
}

/// Files KotoScope owns inside the data directory. Purge deletes only these, never the
/// whole directory tree, so a mistaken `--data-dir` cannot wipe unrelated files.
fn owned_paths(p: &DataPaths) -> Vec<PathBuf> {
    let db = p.database();
    let mut v = vec![p.config(), p.state(), p.exports()];
    for suffix in ["", "-wal", "-shm", "-journal"] {
        v.push(PathBuf::from(format!("{}{suffix}", db.display())));
    }
    v
}

pub fn run(p: &DataPaths, o: OutputOpts, a: PurgeArgs) -> Result<()> {
    let existing: Vec<PathBuf> = owned_paths(p).into_iter().filter(|x| x.exists()).collect();
    if !a.dry_run && !a.yes {
        return Err(KotoError::invalid_input(
            "purge deletes all dictionaries, learning and settings; re-run with --yes (or --dry-run)",
        ));
    }
    if !a.dry_run {
        for path in &existing {
            if path.is_dir() {
                std::fs::remove_dir_all(path)?;
            } else {
                std::fs::remove_file(path)?;
            }
        }
        // Remove the data directory only if it is now empty.
        if p.root.is_dir() && std::fs::read_dir(&p.root)?.next().is_none() {
            std::fs::remove_dir(&p.root)?;
        }
    }
    let res = PurgeResult {
        dry_run: a.dry_run,
        removed: existing.iter().map(|x| x.display().to_string()).collect(),
    };
    emit(o, &res, || {
        let verb = if a.dry_run { "would remove" } else { "removed" };
        if res.removed.is_empty() {
            "nothing to remove".to_string()
        } else {
            format!("{verb}:\n  {}", res.removed.join("\n  "))
        }
    });
    Ok(())
}
