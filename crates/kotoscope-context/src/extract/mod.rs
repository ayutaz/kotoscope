//! Per-document-kind extractors.

pub(crate) mod code;
pub(crate) mod csv;
pub(crate) mod git;
pub(crate) mod manifest;
pub(crate) mod markdown;
pub(crate) mod paths;
pub(crate) mod prose;

use crate::candidate::{Candidate, Evidence};
use kotoscope_core::{DocKind, Document};

fn prose_lines(text: &str, evidence: Evidence, extractor: &'static str, out: &mut Vec<Candidate>) {
    for (i, line) in text.lines().enumerate() {
        prose::extract_line(line, Some(i as u32 + 1), evidence, extractor, out);
    }
}

/// Run the extractor matching `doc.kind`. Returns `Err` with a message when the
/// document could not be parsed (the caller records it as a warning).
pub(crate) fn extract_document(doc: &Document, out: &mut Vec<Candidate>) -> Result<(), String> {
    match doc.kind {
        DocKind::Code => {
            let lang = doc
                .language
                .as_deref()
                .or_else(|| code::language_for_path(&doc.rel_path));
            code::extract(&doc.text, lang, 0, code::is_test_path(&doc.rel_path), out);
        }
        DocKind::Markdown => markdown::extract(&doc.text, out),
        DocKind::Manifest => manifest::extract(doc, out)?,
        DocKind::Structured => prose_lines(&doc.text, Evidence::ConfigValue, "structured", out),
        DocKind::Csv => csv::extract(&doc.text, &doc.rel_path, out)?,
        DocKind::Text => prose_lines(&doc.text, Evidence::Prose, "text", out),
        DocKind::Pdf => prose_lines(&doc.text, Evidence::Prose, "pdf", out),
        DocKind::Docx => prose_lines(&doc.text, Evidence::Prose, "docx", out),
        DocKind::GitCommit => git::extract_commit(&doc.text, out),
        DocKind::GitDiff => git::extract_diff(&doc.text, doc.language.as_deref(), out),
        DocKind::PathList => paths::extract(&doc.text, out),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::candidate::test_util::*;
    use crate::candidate::Evidence;
    use kotoscope_core::DocKind;

    fn doc(kind: DocKind, path: &str, text: &str) -> Document {
        Document {
            source_id: "p".into(),
            rel_path: path.into(),
            kind,
            language: None,
            text: text.into(),
        }
    }

    #[test]
    fn dispatches_by_kind() {
        let mut c = Vec::new();
        extract_document(
            &doc(DocKind::Code, "src/a.rs", "pub struct Courier;\n"),
            &mut c,
        )
        .unwrap();
        assert!(has_surface(&c, "Courier"));
        c.clear();
        extract_document(&doc(DocKind::Text, "a.txt", "Kubernetes に移行"), &mut c).unwrap();
        assert_eq!(
            find(&c, "Kubernetes").map(|x| x.evidence),
            Some(Evidence::Prose)
        );
        c.clear();
        extract_document(
            &doc(DocKind::Structured, "a.yaml", "image: Redis を使う"),
            &mut c,
        )
        .unwrap();
        assert_eq!(
            find(&c, "Redis").map(|x| x.evidence),
            Some(Evidence::ConfigValue)
        );
        c.clear();
        extract_document(&doc(DocKind::Pdf, "a.pdf", "与信管理の手引き"), &mut c).unwrap();
        assert!(has_surface(&c, "与信管理"));
        c.clear();
        extract_document(&doc(DocKind::PathList, "", "src/order_ledger.rs\n"), &mut c).unwrap();
        assert!(has_surface(&c, "order_ledger"));
        c.clear();
        extract_document(
            &doc(DocKind::GitCommit, "git:abc", "Kubernetes 対応"),
            &mut c,
        )
        .unwrap();
        assert_eq!(
            find(&c, "Kubernetes").map(|x| x.evidence),
            Some(Evidence::Commit)
        );
        c.clear();
        extract_document(&doc(DocKind::Markdown, "README.md", "# Tsubame\n"), &mut c).unwrap();
        assert!(has_surface(&c, "Tsubame"));
        c.clear();
        extract_document(&doc(DocKind::Csv, "a.csv", "会社名\nHanamaru\n"), &mut c).unwrap();
        assert!(has_surface(&c, "Hanamaru"));
        c.clear();
        extract_document(&doc(DocKind::Docx, "a.docx", "ShipNavi の提案"), &mut c).unwrap();
        assert!(has_surface(&c, "ShipNavi"));
        c.clear();
        extract_document(
            &doc(DocKind::GitDiff, "git:abc", "+++ b/x.py\n+class Courier:\n"),
            &mut c,
        )
        .unwrap();
        assert!(has_surface(&c, "Courier"));
    }

    #[test]
    fn broken_manifest_reports_error() {
        let mut c = Vec::new();
        let r = extract_document(&doc(DocKind::Manifest, "package.json", "{"), &mut c);
        assert!(r.is_err());
    }
}
