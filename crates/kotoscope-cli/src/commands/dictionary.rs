//! TEMPORARY: not wired to the engine crates yet. Returns an explicit `unsupported` error
//! (never a fake success). Replaced during integration.
use crate::output::OutputOpts;
use crate::paths::DataPaths;
use kotoscope_core::{KotoError, Result};

pub fn run(_p: &DataPaths, _o: OutputOpts, _c: crate::cli::DictionaryCmd) -> Result<()> {
    Err(KotoError::unsupported("`dictionary` is not implemented yet in this build"))
}
