//! KotoScope-Bench: reproducible evaluation of term extraction, reading generation and
//! kana-kanji conversion.
//!
//! This crate is a *generic* evaluator: it does not depend on any other KotoScope engine
//! crate. Systems under test are passed in as closures or as an [`eval::ConversionEngine`]
//! trait object, so the CLI (`kotoscope benchmark run`, not implemented yet) can wire the
//! real engines later.
//!
//! Typical flow:
//!
//! 1. [`dataset::load_dataset`] — parse and validate `manifest.json`, `terms.jsonl` and
//!    `conversion.jsonl`, verifying every sha256.
//! 2. [`leak::check_split_leaks`] and [`leak::check_dictionary_provenance`] — refuse to
//!    report results computed on leaky data.
//! 3. [`eval`] — run engines / generators / extractors and aggregate metrics.
//! 4. [`report`] — write JSON (versioned), per-case CSV and Markdown tables.
//!
//! Modules:
//! - [`metrics`]: pure metric functions (Top-k, MRR, CER, P/R/F1, latency percentiles,
//!   bootstrap confidence intervals, McNemar test).
//! - [`keystroke`]: keystroke counting model and Keystroke Saving Rate (KSR).
//! - [`dataset`]: dataset files, schema validation, sha256 pinning.
//! - [`leak`]: data-leak checks.
//! - [`eval`]: evaluators and engine comparison.
//! - [`report`]: report output.
//!
//! Metric definitions and their sources are documented in the crate `README.md`.

#![deny(missing_docs)]

pub mod dataset;
pub mod eval;
pub mod keystroke;
pub mod leak;
pub mod metrics;
pub mod report;
