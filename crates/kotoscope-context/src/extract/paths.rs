//! Path list extractor: directory and file names.
//!
//! Each distinct directory / file name (extension removed) becomes a `FilePath` candidate,
//! and its words (`split_identifier`) become `Identifier` candidates. Hidden entries
//! (`.github/...`) are skipped. Each name is counted once per path list, so that a directory
//! containing many files does not look frequent.

use crate::candidate::{Candidate, Evidence};
use crate::split::split_identifier;
use kotoscope_core::TermKind;
use std::collections::HashSet;

/// Extract candidates from a newline-separated list of relative paths.
pub(crate) fn extract(text: &str, out: &mut Vec<Candidate>) {
    let mut seen: HashSet<(String, TermKind)> = HashSet::new();
    let mut push = |s: &str, kind: TermKind, line: u32, out: &mut Vec<Candidate>| {
        if seen.insert((s.to_string(), kind)) {
            out.push(Candidate::new(
                s,
                kind,
                Evidence::PathName,
                Some(line),
                "path",
            ));
        }
    };
    for (i, path) in text.lines().enumerate() {
        let line = i as u32 + 1;
        let path = path.trim().trim_start_matches("./");
        if path.is_empty() || path.split('/').any(|seg| seg.starts_with('.')) {
            continue;
        }
        let segments: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
        for (k, seg) in segments.iter().enumerate() {
            let name = if k + 1 == segments.len() {
                seg.rsplit_once('.').map_or(*seg, |(stem, _)| stem)
            } else {
                seg
            };
            if name.is_empty() {
                continue;
            }
            push(name, TermKind::FilePath, line, out);
            let words = split_identifier(name);
            if words.len() >= 2 {
                for w in words.iter().filter(|w| w.chars().any(char::is_alphabetic)) {
                    push(w, TermKind::Identifier, line, out);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::candidate::test_util::*;
    use crate::candidate::Evidence;
    use kotoscope_core::TermKind;

    #[test]
    fn segments_and_parts() {
        let mut c = Vec::new();
        extract(
            "crates/tsubame-sync/src/order_ledger.rs\nweb/components/CreditBadge.tsx\n.github/workflows/ci.yml\n",
            &mut c,
        );
        assert!(has(&c, "tsubame-sync", TermKind::FilePath));
        assert!(has(&c, "CreditBadge", TermKind::FilePath));
        assert!(has(&c, "order_ledger", TermKind::FilePath));
        assert!(has(&c, "tsubame", TermKind::Identifier));
        assert!(has(&c, "Credit", TermKind::Identifier));
        assert!(has(&c, "Badge", TermKind::Identifier));
        assert!(!any_contains(&c, ".rs"));
        assert!(!any_contains(&c, "tsx"));
        assert!(!any_contains(&c, "github"));
        assert!(c.iter().all(|x| x.evidence == Evidence::PathName));
        assert_eq!(find(&c, "CreditBadge").and_then(|x| x.line), Some(2));
    }
}
