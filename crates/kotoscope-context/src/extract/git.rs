//! Git commit message and diff extractors.

use crate::candidate::{Candidate, Evidence};
use crate::extract::code;
use crate::extract::prose::extract_line;
use once_cell::sync::Lazy;
use regex::Regex;

static TRAILER: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)^\s*(?:[a-z]+(?:-[a-z]+)*-by|author|date|commit|merge|change-id|cc):")
        .expect("valid regex")
});
static CONVENTIONAL: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"^\s*[a-z]+(?:\([^)]*\))?!?:\s*").expect("valid regex"));
static COMMIT_HEADER: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"^commit [0-9a-f]{7,}").expect("valid regex"));

/// Extract candidates from a commit message. Trailers (`Co-authored-by:` ...) are skipped
/// because they contain person names, and conventional-commit prefixes (`feat(x):`) are
/// removed from the subject.
pub(crate) fn extract_commit(text: &str, out: &mut Vec<Candidate>) {
    for (i, line) in text.lines().enumerate() {
        if TRAILER.is_match(line) || COMMIT_HEADER.is_match(line) {
            continue;
        }
        let line = if i == 0 {
            CONVENTIONAL.replace(line, "")
        } else {
            line.into()
        };
        extract_line(
            &line,
            Some(i as u32 + 1),
            Evidence::Commit,
            "git_commit",
            out,
        );
    }
}

/// Extract candidates from the added lines of a unified diff. Removed and context lines are
/// ignored. The language of each file section comes from its `+++ b/<path>` header, or from
/// `lang_hint` when the diff has no headers.
pub(crate) fn extract_diff(text: &str, lang_hint: Option<&str>, out: &mut Vec<Candidate>) {
    let mut lang: Option<String> = lang_hint.map(str::to_string);
    let mut section = String::new();
    let mut section_start = 0u32;
    let flush =
        |section: &mut String, lang: &Option<String>, start: u32, out: &mut Vec<Candidate>| {
            if !section.trim().is_empty() {
                code::extract(section, lang.as_deref(), start, false, out);
            }
            section.clear();
        };
    for (i, line) in text.lines().enumerate() {
        if line.starts_with("diff --git") {
            flush(&mut section, &lang, section_start, out);
            section_start = i as u32 + 1;
            section.push('\n');
            continue;
        }
        if let Some(path) = line.strip_prefix("+++ ") {
            flush(&mut section, &lang, section_start, out);
            let path = path.trim().trim_start_matches("b/");
            lang = code::language_for_path(path)
                .map(str::to_string)
                .or_else(|| lang_hint.map(str::to_string));
            section_start = i as u32 + 1;
            continue;
        }
        if let Some(added) = line.strip_prefix('+') {
            section.push_str(added);
        }
        section.push('\n');
    }
    flush(&mut section, &lang, section_start, out);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::candidate::test_util::*;
    use crate::candidate::Evidence;
    use kotoscope_core::TermKind;

    #[test]
    fn commit_message_without_trailers() {
        let mut c = Vec::new();
        extract_commit(
            "feat(ledger): 与信チェックを OrderLedger に追加\n\nKubernetes の設定を更新。\n\nCo-authored-by: Jiro Suzuki <jiro@example.com>\nSigned-off-by: Taro Yamada <t@example.com>\n",
            &mut c,
        );
        assert!(has_surface(&c, "OrderLedger"));
        assert!(has_surface(&c, "Kubernetes"));
        assert!(has_surface(&c, "与信"));
        assert!(!any_contains(&c, "Suzuki"));
        assert!(!any_contains(&c, "Yamada"));
        assert!(!has_surface(&c, "feat"));
        assert!(c.iter().all(|x| x.evidence == Evidence::Commit
            || x.evidence == Evidence::InlineCode
            || x.evidence == Evidence::ShellCommand));
        assert_eq!(find(&c, "Kubernetes").and_then(|x| x.line), Some(3));
    }

    #[test]
    fn diff_added_lines_only() {
        let mut c = Vec::new();
        extract_diff(
            "diff --git a/src/a.rs b/src/a.rs\n--- a/src/a.rs\n+++ b/src/a.rs\n@@ -1,2 +1,3 @@\n+pub struct ShippingLabel {}\n-pub struct RemovedThing {}\n pub struct UnchangedThing {}\n+// 出荷ラベルを Zebra プリンタで印刷\n",
            None,
            &mut c,
        );
        assert!(has(&c, "ShippingLabel", TermKind::Type));
        assert!(has_surface(&c, "Zebra"));
        assert!(has_surface(&c, "出荷"));
        assert!(!has_surface(&c, "RemovedThing"));
        assert!(!has_surface(&c, "UnchangedThing"));
    }

    #[test]
    fn diff_without_headers_uses_hint() {
        let mut c = Vec::new();
        extract_diff("+class Courier:\n+    pass\n", Some("python"), &mut c);
        assert!(has(&c, "Courier", TermKind::Type));
    }
}
