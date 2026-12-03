//! Documents produced by the indexer and consumed by term extractors.

use serde::{Deserialize, Serialize};

/// Coarse document type. Extractors dispatch on this.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DocKind {
    /// Source code (see `Document::language`).
    Code,
    /// Markdown / reStructuredText / AsciiDoc prose (incl. README, AGENTS.md, CLAUDE.md).
    Markdown,
    /// Package manifest: package.json, Cargo.toml, pyproject.toml, go.mod, Unity manifest.json...
    Manifest,
    /// Structured config / data: JSON, YAML, TOML.
    Structured,
    /// CSV / TSV.
    Csv,
    /// Plain text.
    Text,
    /// Text extracted from PDF.
    Pdf,
    /// Text extracted from DOCX.
    Docx,
    /// A git commit message.
    GitCommit,
    /// Added lines of a git diff.
    GitDiff,
    /// Synthetic document listing file and directory names of the project.
    PathList,
}

/// One unit of text to extract terms from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Document {
    /// Registered data source id (project id).
    pub source_id: String,
    /// Path relative to the source root, `/`-separated. For git commits: `git:<short-sha>`.
    pub rel_path: String,
    pub kind: DocKind,
    /// Programming language for `Code` (e.g. "rust", "python", "typescript"),
    /// or manifest type for `Manifest` (e.g. "cargo", "npm", "pyproject", "gomod", "unity").
    pub language: Option<String>,
    pub text: String,
}
