//! Terms extracted from sources, readings, and dictionary entries.

use crate::error::Result;
use crate::kana::{normalize_reading, normalize_surface};
use crate::layer::Layer;
use serde::{Deserialize, Serialize};

/// What kind of thing a term is. Drives IME part-of-speech mapping on export
/// and ranking priors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TermKind {
    /// Project / repository / product name of the scanned project itself.
    Project,
    /// Type-like identifier: class, struct, enum, trait, interface.
    Type,
    /// Function / method name.
    Function,
    /// Module / package / namespace.
    Module,
    /// External library / dependency / framework.
    Library,
    /// General technical term (e.g. "Zero-Shot", "RAG").
    TechTerm,
    /// File or directory path.
    FilePath,
    /// Shell command / CLI tool.
    Command,
    /// Product name.
    Product,
    /// Company / organization.
    Organization,
    /// Brand.
    Brand,
    /// Person name.
    Person,
    /// Business / domain term.
    BusinessTerm,
    /// Abbreviation / acronym.
    Abbreviation,
    /// Other code identifier (variable, constant, field).
    Identifier,
    /// Anything else.
    Other,
}

impl TermKind {
    pub fn as_str(self) -> &'static str {
        match self {
            TermKind::Project => "project",
            TermKind::Type => "type",
            TermKind::Function => "function",
            TermKind::Module => "module",
            TermKind::Library => "library",
            TermKind::TechTerm => "tech_term",
            TermKind::FilePath => "file_path",
            TermKind::Command => "command",
            TermKind::Product => "product",
            TermKind::Organization => "organization",
            TermKind::Brand => "brand",
            TermKind::Person => "person",
            TermKind::BusinessTerm => "business_term",
            TermKind::Abbreviation => "abbreviation",
            TermKind::Identifier => "identifier",
            TermKind::Other => "other",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|k| k.as_str() == s)
    }

    pub const ALL: [TermKind; 16] = [
        TermKind::Project,
        TermKind::Type,
        TermKind::Function,
        TermKind::Module,
        TermKind::Library,
        TermKind::TechTerm,
        TermKind::FilePath,
        TermKind::Command,
        TermKind::Product,
        TermKind::Organization,
        TermKind::Brand,
        TermKind::Person,
        TermKind::BusinessTerm,
        TermKind::Abbreviation,
        TermKind::Identifier,
        TermKind::Other,
    ];

    /// `true` for proper-noun-like kinds (exported as 固有名詞 where the IME supports it).
    pub fn is_proper_noun(self) -> bool {
        matches!(
            self,
            TermKind::Project
                | TermKind::Library
                | TermKind::Product
                | TermKind::Organization
                | TermKind::Brand
                | TermKind::Person
        )
    }
}

/// How a reading was produced. Used for confidence calibration and provenance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReadingSource {
    /// Curated lexicon lookup (exact match).
    Lexicon,
    /// Rule-based transliteration of an English-like word.
    Rule,
    /// Letter-by-letter spelling (e.g. "AWS" → えーだぶりゅーえす).
    Spelling,
    /// Romaji interpretation (e.g. "sushi" → すし).
    Romaji,
    /// Pronunciation dictionary phonemes converted to kana.
    Phoneme,
    /// Japanese morphological analysis (kanji words).
    Morphology,
    /// Entered or corrected by the user.
    User,
    /// Imported from an external dictionary file.
    Imported,
    /// Produced offline by an LLM during dictionary generation (never during typing).
    OfflineModel,
}

impl ReadingSource {
    pub const ALL: [ReadingSource; 9] = [
        ReadingSource::Lexicon,
        ReadingSource::Rule,
        ReadingSource::Spelling,
        ReadingSource::Romaji,
        ReadingSource::Phoneme,
        ReadingSource::Morphology,
        ReadingSource::User,
        ReadingSource::Imported,
        ReadingSource::OfflineModel,
    ];

    /// Same spelling as the serde representation.
    pub fn as_str(self) -> &'static str {
        match self {
            ReadingSource::Lexicon => "lexicon",
            ReadingSource::Rule => "rule",
            ReadingSource::Spelling => "spelling",
            ReadingSource::Romaji => "romaji",
            ReadingSource::Phoneme => "phoneme",
            ReadingSource::Morphology => "morphology",
            ReadingSource::User => "user",
            ReadingSource::Imported => "imported",
            ReadingSource::OfflineModel => "offline_model",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|k| k.as_str() == s)
    }
}

/// A hiragana reading with its origin and confidence in `[0, 1]`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Reading {
    pub kana: String,
    pub source: ReadingSource,
    pub confidence: f32,
}

impl Reading {
    /// Normalizes `kana` (see [`normalize_reading`]) and clamps confidence to `[0, 1]`.
    pub fn new(kana: &str, source: ReadingSource, confidence: f32) -> Result<Self> {
        let confidence = if confidence.is_nan() {
            0.0
        } else {
            confidence.clamp(0.0, 1.0)
        };
        Ok(Self {
            kana: normalize_reading(kana)?,
            source,
            confidence,
        })
    }
}

/// Where a term came from. Always kept so users can audit and delete by source.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Provenance {
    /// Registered data source id (usually the project id).
    pub source_id: String,
    /// Path relative to the source root (never absolute, to avoid leaking local paths).
    pub path: Option<String>,
    pub line: Option<u32>,
    /// Name of the extractor that produced the term (e.g. "identifier", "cargo_toml").
    pub extractor: String,
}

/// A candidate term extracted from a project, before readings are attached.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Term {
    pub surface: String,
    pub kind: TermKind,
    /// Total occurrences across documents.
    pub frequency: u32,
    /// Number of distinct documents containing the term.
    pub doc_frequency: u32,
    /// Usefulness score for IME conversion in `[0, 1]` (higher = more useful).
    pub score: f32,
    /// Notation variants observed for the same term (表記ゆれ), excluding `surface`.
    pub variants: Vec<String>,
    pub provenance: Vec<Provenance>,
}

impl Term {
    pub fn new(surface: &str, kind: TermKind) -> Result<Self> {
        Ok(Self {
            surface: normalize_surface(surface)?,
            kind,
            frequency: 0,
            doc_frequency: 0,
            score: 0.0,
            variants: Vec::new(),
            provenance: Vec::new(),
        })
    }
}

/// A dictionary entry: one surface with one or more readings, living in one layer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DictEntry {
    pub surface: String,
    /// Readings ordered by preference (best first). Never empty for a valid entry.
    pub readings: Vec<Reading>,
    pub kind: TermKind,
    pub layer: Layer,
    /// Importance weight in `[0, 1]` used by ranking.
    pub weight: f32,
    pub provenance: Vec<Provenance>,
    /// Disabled entries are kept (to remember user rejections) but never suggested/exported.
    pub enabled: bool,
    pub comment: Option<String>,
}

impl DictEntry {
    pub fn new(
        surface: &str,
        readings: Vec<Reading>,
        kind: TermKind,
        layer: Layer,
    ) -> Result<Self> {
        if readings.is_empty() {
            return Err(crate::KotoError::invalid_input(format!(
                "entry {surface:?} must have at least one reading"
            )));
        }
        if !layer.is_well_formed() {
            return Err(crate::KotoError::invalid_input(format!(
                "malformed layer {layer}"
            )));
        }
        Ok(Self {
            surface: normalize_surface(surface)?,
            readings,
            kind,
            layer,
            weight: 0.5,
            provenance: Vec::new(),
            enabled: true,
            comment: None,
        })
    }

    /// Best (first) reading.
    pub fn primary_reading(&self) -> &str {
        &self.readings[0].kana
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reading_normalizes_and_clamps() {
        let r = Reading::new("クバネテス", ReadingSource::Lexicon, 1.7).unwrap();
        assert_eq!(r.kana, "くばねてす");
        assert_eq!(r.confidence, 1.0);
        let r = Reading::new("らぐ", ReadingSource::Spelling, f32::NAN).unwrap();
        assert_eq!(r.confidence, 0.0);
        assert!(Reading::new("RAG", ReadingSource::Rule, 0.5).is_err());
    }

    #[test]
    fn reading_source_str_matches_serde() {
        for s in ReadingSource::ALL {
            assert_eq!(
                serde_json::to_string(&s).unwrap(),
                format!("\"{}\"", s.as_str())
            );
            assert_eq!(ReadingSource::parse(s.as_str()), Some(s));
        }
    }

    #[test]
    fn term_kind_parse_roundtrip() {
        for k in TermKind::ALL {
            assert_eq!(TermKind::parse(k.as_str()), Some(k));
        }
        assert!(TermKind::Library.is_proper_noun());
        assert!(!TermKind::Function.is_proper_noun());
    }

    #[test]
    fn entry_requires_reading_and_wellformed_layer() {
        let r = Reading::new("おにっくす", ReadingSource::Lexicon, 0.9).unwrap();
        assert!(DictEntry::new("ONNX", vec![], TermKind::TechTerm, Layer::global()).is_err());
        let bad = Layer {
            kind: crate::LayerKind::Project,
            scope: None,
        };
        assert!(DictEntry::new("ONNX", vec![r.clone()], TermKind::TechTerm, bad).is_err());
        let e = DictEntry::new(" ONNX ", vec![r], TermKind::TechTerm, Layer::project("p")).unwrap();
        assert_eq!(e.surface, "ONNX");
        assert_eq!(e.primary_reading(), "おにっくす");
        assert!(e.enabled);
    }

    #[test]
    fn entry_serde_roundtrip() {
        let r = Reading::new("らぐ", ReadingSource::Lexicon, 0.8).unwrap();
        let e = DictEntry::new("RAG", vec![r], TermKind::Abbreviation, Layer::user()).unwrap();
        let j = serde_json::to_string(&e).unwrap();
        let back: DictEntry = serde_json::from_str(&j).unwrap();
        assert_eq!(back, e);
    }
}
