//! Resource limits for scanning a source.

use serde::{Deserialize, Serialize};

/// Limits and switches applied while scanning one source.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ScanPolicy {
    /// Files larger than this are skipped (bytes).
    pub max_file_bytes: u64,
    /// Stop reading once this many bytes were read in total.
    pub max_total_bytes: u64,
    /// Stop after this many files were indexed.
    pub max_files: usize,
    /// Maximum directory depth below the root.
    pub max_depth: usize,
    /// Follow symbolic links (still never outside the root). Default: false.
    pub follow_symlinks: bool,
    /// Include hidden files/directories (dotfiles). Secret files stay excluded regardless.
    pub include_hidden: bool,
    /// Respect `.gitignore`, `.ignore` and `.kotoscopeignore`. Default: true.
    pub respect_ignore_files: bool,
    /// Additional gitignore-style exclude patterns.
    pub exclude: Vec<String>,
    /// Maximum decompressed bytes for container formats (DOCX, ...), zip-bomb guard.
    pub max_decompressed_bytes: u64,
}

impl Default for ScanPolicy {
    fn default() -> Self {
        Self {
            max_file_bytes: 2 * 1024 * 1024,
            max_total_bytes: 512 * 1024 * 1024,
            max_files: 50_000,
            max_depth: 32,
            follow_symlinks: false,
            include_hidden: false,
            respect_ignore_files: true,
            exclude: Vec::new(),
            max_decompressed_bytes: 32 * 1024 * 1024,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_safe() {
        let p = ScanPolicy::default();
        assert!(!p.follow_symlinks);
        assert!(!p.include_hidden);
        assert!(p.respect_ignore_files);
        assert!(p.max_file_bytes <= 16 * 1024 * 1024);
    }
}
