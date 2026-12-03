//! Command-line definition (clap).

use clap::{Args, Parser, Subcommand, ValueEnum};
use std::path::PathBuf;

#[derive(Debug, Parser)]
#[command(
    name = "kotoscope",
    version,
    about = "KotoScope — Your context. Your words.\nLocal-first, context-aware Japanese input: builds IME dictionaries from your projects.",
    propagate_version = true
)]
pub struct Cli {
    /// Emit machine-readable JSON (`{"ok":true,"data":..}` / `{"ok":false,"error":..}`).
    #[arg(long, global = true)]
    pub json: bool,
    /// Verbose logging (to stderr) and error causes.
    #[arg(short, long, global = true)]
    pub verbose: bool,
    /// Suppress human-readable output on success.
    #[arg(short, long, global = true)]
    pub quiet: bool,
    /// Data directory (default: $KOTOSCOPE_HOME or the OS data directory).
    #[arg(long, global = true, env = "KOTOSCOPE_HOME", value_name = "DIR")]
    pub data_dir: Option<PathBuf>,
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Create the data directory, config.toml and the dictionary database.
    Init(InitArgs),
    /// Scan a project directory / git repository and (re)generate its dictionary.
    Scan(ScanArgs),
    /// Inspect, search, edit, import and export dictionaries.
    #[command(subcommand)]
    Dictionary(DictionaryCmd),
    /// Manage projects and the active context.
    #[command(subcommand)]
    Context(ContextCmd),
    /// Show ranked candidates for a reading in the active context.
    Lookup(LookupArgs),
    /// Manage learned conversion history.
    #[command(subcommand)]
    Learning(LearningCmd),
    /// Run KotoScope-Bench evaluations.
    #[command(subcommand)]
    Benchmark(BenchmarkCmd),
    /// Check the installation and environment.
    Doctor,
    /// Delete all KotoScope data (dictionaries, learning, state, config).
    Purge(PurgeArgs),
}

#[derive(Debug, Args)]
pub struct InitArgs {
    /// Default role profile.
    #[arg(long, value_enum)]
    pub role: Option<RoleArg>,
    /// Show what would be created without writing anything.
    #[arg(long)]
    pub dry_run: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum RoleArg {
    Engineer,
    Marketing,
    Bizdev,
}

#[derive(Debug, Args)]
pub struct ScanArgs {
    /// Directory to scan (registered as a project on first scan).
    #[arg(default_value = ".")]
    pub path: PathBuf,
    /// Project id (default: derived from the directory name).
    #[arg(long)]
    pub id: Option<String>,
    /// Role profile used for scoring this project.
    #[arg(long, value_enum)]
    pub role: Option<RoleArg>,
    /// Do not read git history.
    #[arg(long)]
    pub no_git: bool,
    /// Rescan everything instead of only changed files.
    #[arg(long)]
    pub full: bool,
    /// Number of top terms to print.
    #[arg(long, default_value_t = 20)]
    pub show: usize,
    /// Extract and show terms without saving anything.
    #[arg(long)]
    pub dry_run: bool,
    /// Make the scanned project the active context.
    #[arg(long)]
    pub activate: bool,
}

#[derive(Debug, Subcommand)]
pub enum DictionaryCmd {
    /// List dictionary layers, or entries of one layer with --layer.
    List {
        /// Layer, e.g. `project:kotoscope`, `user`, `role:engineer`, `global`.
        #[arg(long)]
        layer: Option<String>,
        #[arg(long, default_value_t = 50)]
        limit: usize,
    },
    /// Search entries by surface or reading (katakana / hiragana accepted).
    Search {
        query: String,
        #[arg(long)]
        layer: Option<String>,
        #[arg(long, default_value_t = 20)]
        limit: usize,
    },
    /// Export entries for an IME or as data.
    Export {
        /// mozc, google, microsoft-ime, macos, atok, csv, json, jsonl
        #[arg(long)]
        format: String,
        /// Layer(s) to export (repeatable). Default: the active context's layers.
        #[arg(long)]
        layer: Vec<String>,
        /// Output file (default: stdout).
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Also export secondary readings as separate lines.
        #[arg(long)]
        all_readings: bool,
        /// Skip readings below this confidence.
        #[arg(long, default_value_t = 0.0)]
        min_confidence: f32,
        /// Validate and report without writing the output file.
        #[arg(long)]
        dry_run: bool,
    },
    /// Validate an exported IME dictionary file.
    Validate {
        #[arg(long)]
        format: String,
        file: PathBuf,
    },
    /// Import a KotoScope JSONL dictionary.
    Import {
        file: PathBuf,
        /// Target layer (default: as recorded in the file).
        #[arg(long)]
        layer: Option<String>,
        #[arg(long)]
        dry_run: bool,
    },
    /// Add an entry to the user dictionary (or --layer).
    Add {
        surface: String,
        reading: String,
        #[arg(long, default_value = "other")]
        kind: String,
        #[arg(long)]
        layer: Option<String>,
        #[arg(long)]
        dry_run: bool,
    },
    /// Disable (hide) an entry; kept disabled across regenerations.
    Disable {
        surface: String,
        reading: String,
        #[arg(long)]
        layer: String,
        #[arg(long)]
        dry_run: bool,
    },
    /// Re-enable a disabled entry.
    Enable {
        surface: String,
        reading: String,
        #[arg(long)]
        layer: String,
        #[arg(long)]
        dry_run: bool,
    },
    /// Replace a reading of an entry.
    Correct {
        surface: String,
        old_reading: String,
        new_reading: String,
        #[arg(long)]
        layer: String,
        #[arg(long)]
        dry_run: bool,
    },
    /// Show the readings KotoScope would generate for a term.
    Reading { surface: String },
}

#[derive(Debug, Subcommand)]
pub enum ContextCmd {
    /// List registered projects.
    List,
    /// Activate a project's dictionary.
    Activate { project: String },
    /// Deactivate the active project (global dictionaries only).
    Deactivate,
    /// Show the active context.
    Status,
    /// Report the current working directory from an integration (IDE, shell, agent CLI).
    Hint {
        #[arg(long)]
        path: PathBuf,
        #[arg(long)]
        app: Option<String>,
        #[arg(long)]
        agent: Option<String>,
    },
    /// Unregister a project and delete its dictionary and learning.
    Remove {
        project: String,
        #[arg(long)]
        dry_run: bool,
    },
}

#[derive(Debug, Args)]
pub struct LookupArgs {
    /// Reading in hiragana or katakana.
    pub reading: String,
    /// Prefix match (predictive) instead of exact.
    #[arg(long)]
    pub prefix: bool,
    #[arg(long, default_value_t = 10)]
    pub limit: usize,
    /// Override the active project for this lookup.
    #[arg(long)]
    pub project: Option<String>,
}

#[derive(Debug, Subcommand)]
pub enum LearningCmd {
    /// Delete learned history (all, or one project).
    Reset {
        #[arg(long)]
        project: Option<String>,
        #[arg(long)]
        dry_run: bool,
    },
}

#[derive(Debug, Subcommand)]
pub enum BenchmarkCmd {
    /// Run evaluations on a KotoScope-Bench dataset.
    Run(BenchmarkRunArgs),
    /// Score candidate lists produced by an external engine (e.g. the azooKey anco harness,
    /// benchmarks/azookey/run.sh) with the same metrics, confidence intervals and tests.
    Score(BenchmarkScoreArgs),
}

#[derive(Debug, Args)]
pub struct BenchmarkScoreArgs {
    /// Dataset directory containing manifest.json.
    #[arg(long, default_value = "datasets/kotoscope-bench/v0")]
    pub dataset: PathBuf,
    /// Split the candidate files were produced for (every case must belong to it).
    #[arg(long, default_value = "dev")]
    pub split: String,
    /// Normalized candidate files (`{"engine","condition","results":[{"id","candidates"}]}`).
    /// Repeatable; all files must cover the same case ids.
    #[arg(long, required = true)]
    pub candidates: Vec<PathBuf>,
    /// Engine name (`<engine>/<condition>`) to compare the others against.
    #[arg(long)]
    pub baseline: Option<String>,
    /// Report output directory (report.json, report.md, `cases-<engine>.csv`).
    #[arg(short, long)]
    pub output: Option<PathBuf>,
}

#[derive(Debug, Args)]
pub struct BenchmarkRunArgs {
    /// Dataset directory containing manifest.json.
    #[arg(long, default_value = "datasets/kotoscope-bench/v0")]
    pub dataset: PathBuf,
    /// Which split to evaluate.
    #[arg(long, default_value = "dev")]
    pub split: String,
    /// Suites to run (repeatable): reading, extraction, terms. Default: all.
    #[arg(long)]
    pub suite: Vec<String>,
    /// Directory with project code checkouts (default: datasets/cache/code; see
    /// scripts/fetch-bench-sources.sh).
    #[arg(long)]
    pub sources: Option<PathBuf>,
    /// Report output directory (report.json, report.md, `cases-<engine>.csv`, dictionaries/).
    #[arg(short, long)]
    pub output: Option<PathBuf>,
}

#[derive(Debug, Args)]
pub struct PurgeArgs {
    /// Required to actually delete.
    #[arg(long)]
    pub yes: bool,
    #[arg(long)]
    pub dry_run: bool,
}
