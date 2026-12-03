//! Command implementations. Each module exposes `run`.

pub mod benchmark;
pub mod context;
pub mod dictionary;
pub mod doctor;
pub mod init;
pub mod learning;
pub mod lookup;
pub mod purge;
pub mod scan;

use crate::paths::DataPaths;
use kotoscope_core::Result;

/// TEMPORARY until kotoscope-dictionary is wired: only ensures the data directory exists.
pub fn open_store(p: &DataPaths) -> Result<()> {
    crate::paths::create_private_dir(&p.root)
}
