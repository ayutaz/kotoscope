//! Raw term candidates produced by extractors, before filtering and scoring.

use kotoscope_core::TermKind;

/// Where (and how) a candidate was observed. Drives the evidence part of the score.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) enum Evidence {
    /// Name of the project / package itself in a manifest.
    ManifestName,
    /// Declared dependency in a manifest.
    ManifestDep,
    /// Script / entry point declared in a manifest.
    ManifestScript,
    /// Explicit author field of a manifest (the only source allowed for person names).
    Author,
    /// Definition site in code (struct / class / fn ...).
    Definition,
    /// Markdown heading.
    Heading,
    /// Markdown emphasis (`**x**`).
    Emphasis,
    /// Inline code span in prose.
    InlineCode,
    /// Shell command in a code block or inline code.
    ShellCommand,
    /// Human-written prose (README, docs, text, PDF, DOCX).
    Prose,
    /// Git commit message.
    Commit,
    /// Code comment or string literal.
    Comment,
    /// Value in a structured config file (JSON / YAML / TOML).
    ConfigValue,
    /// Reference (non-definition use) of a type-like identifier in code.
    CodeRef,
    /// File or directory name.
    PathName,
    /// CSV header cell.
    CsvHeader,
    /// CSV cell in a company / product / brand column.
    CsvCell,
}

impl Evidence {
    /// Strength of this evidence in `[0, 1]`.
    pub(crate) fn weight(self) -> f32 {
        match self {
            Evidence::ManifestName => 1.0,
            Evidence::Author => 0.9,
            Evidence::ManifestDep => 0.8,
            Evidence::Heading => 0.8,
            Evidence::Emphasis => 0.75,
            Evidence::Prose => 0.7,
            Evidence::Commit => 0.7,
            Evidence::CsvCell => 0.7,
            Evidence::Definition => 0.75,
            Evidence::ShellCommand => 0.7,
            Evidence::InlineCode => 0.6,
            Evidence::ManifestScript => 0.5,
            Evidence::CsvHeader => 0.5,
            Evidence::Comment => 0.45,
            Evidence::ConfigValue => 0.3,
            Evidence::PathName => 0.25,
            Evidence::CodeRef => 0.15,
        }
    }

    /// `true` if a human wrote this in a sentence (README, docs, commit message...).
    pub(crate) fn is_human_written(self) -> bool {
        matches!(
            self,
            Evidence::Heading
                | Evidence::Emphasis
                | Evidence::InlineCode
                | Evidence::ShellCommand
                | Evidence::Prose
                | Evidence::Commit
        )
    }

    /// `true` for incidental mentions, as opposed to deliberate declarations
    /// (manifest entries, definitions, documented commands).
    pub(crate) fn is_mention(self) -> bool {
        matches!(
            self,
            Evidence::Heading
                | Evidence::Emphasis
                | Evidence::InlineCode
                | Evidence::Prose
                | Evidence::Commit
                | Evidence::Comment
                | Evidence::ConfigValue
                | Evidence::CsvHeader
        )
    }
}

/// One observation of a term candidate.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Candidate {
    pub surface: String,
    pub kind: TermKind,
    pub evidence: Evidence,
    /// Observed inside a Japanese sentence (the line contains kana / kanji).
    pub ja_context: bool,
    /// 1-based line number, when meaningful.
    pub line: Option<u32>,
    /// Name of the extractor, recorded in `Provenance::extractor`.
    pub extractor: &'static str,
    /// A command (`astro add`) whose tool is not a known command head: it is a term only
    /// if the corpus knows the tool (as a package, dependency or script tool).
    pub unknown_tool: bool,
    /// Written as a call in inline code (`getCollection()`); the surface is the bare name.
    pub written_as_call: bool,
}

impl Candidate {
    pub(crate) fn new(
        surface: impl Into<String>,
        kind: TermKind,
        evidence: Evidence,
        line: Option<u32>,
        extractor: &'static str,
    ) -> Self {
        Self {
            surface: surface.into(),
            kind,
            evidence,
            ja_context: false,
            line,
            extractor,
            unknown_tool: false,
            written_as_call: false,
        }
    }

    pub(crate) fn in_japanese(mut self, ja: bool) -> Self {
        self.ja_context = ja;
        self
    }

    pub(crate) fn written_as_call(mut self, call: bool) -> Self {
        self.written_as_call = call;
        self
    }

    pub(crate) fn with_unknown_tool(mut self, unknown: bool) -> Self {
        self.unknown_tool = unknown;
        self
    }
}

#[cfg(test)]
pub(crate) mod test_util {
    use super::*;

    /// `true` if a candidate with this surface and kind exists.
    pub(crate) fn has(c: &[Candidate], surface: &str, kind: TermKind) -> bool {
        c.iter().any(|x| x.surface == surface && x.kind == kind)
    }

    /// `true` if any candidate has this surface.
    pub(crate) fn has_surface(c: &[Candidate], surface: &str) -> bool {
        c.iter().any(|x| x.surface == surface)
    }

    /// `true` if any candidate surface contains `needle`.
    pub(crate) fn any_contains(c: &[Candidate], needle: &str) -> bool {
        c.iter().any(|x| x.surface.contains(needle))
    }

    pub(crate) fn find<'a>(c: &'a [Candidate], surface: &str) -> Option<&'a Candidate> {
        c.iter().find(|x| x.surface == surface)
    }
}
