//! Built-in role (職種) dictionaries embedded at compile time.
//!
//! Data format (`data/roles/<role>.tsv`, UTF-8):
//! `surface<TAB>reading[,reading2...]<TAB>kind<TAB>note`. The note column is optional,
//! `#` starts a comment line and blank lines are ignored. Readings are hiragana
//! (they must already be in [`normalize_reading`] form), `kind` is a
//! [`TermKind::as_str`] name, and each surface appears at most once per file.

use kotoscope_core::kana::normalize_reading;
use kotoscope_core::{
    DictEntry, KotoError, Layer, Provenance, Reading, ReadingSource, Result, Role, TermKind,
};
use std::collections::HashSet;

/// Every role that has a built-in dictionary.
pub const ROLES: [Role; 3] = [Role::Engineer, Role::Marketing, Role::BizDev];

/// Confidence given to the first (preferred) reading of a built-in entry.
const PRIMARY_CONFIDENCE: f32 = 0.95;
/// Confidence given to alternative readings of a built-in entry.
const ALTERNATIVE_CONFIDENCE: f32 = 0.85;
/// Extractor name recorded in the provenance of built-in entries.
const EXTRACTOR: &str = "builtin_role_dictionary";

/// Japanese display label of a role (エンジニア / マーケティング / 事業開発・営業).
pub fn role_label_ja(role: Role) -> &'static str {
    match role {
        Role::Engineer => "エンジニア",
        Role::Marketing => "マーケティング",
        Role::BizDev => "事業開発・営業",
    }
}

/// Raw embedded TSV source of a role's built-in dictionary.
pub fn role_dictionary_source(role: Role) -> &'static str {
    match role {
        Role::Engineer => include_str!("../data/roles/engineer.tsv"),
        Role::Marketing => include_str!("../data/roles/marketing.tsv"),
        Role::BizDev => include_str!("../data/roles/bizdev.tsv"),
    }
}

/// A rejected line of a role dictionary.
#[derive(Debug)]
pub struct LineError {
    /// 1-based line number.
    pub line: usize,
    /// Why the line was rejected.
    pub error: KotoError,
}

/// Result of parsing a role dictionary: valid entries plus every rejected line.
#[derive(Debug, Default)]
pub struct ParsedRoleDictionary {
    /// Valid entries in file order.
    pub entries: Vec<DictEntry>,
    /// Rejected lines (bad column count, unknown kind, invalid or non-normalized
    /// reading, duplicate surface or reading).
    pub errors: Vec<LineError>,
}

/// Parse a role dictionary in the TSV format described in the module docs.
///
/// Entries are placed in `Layer::role(role.as_str())` with [`ReadingSource::Lexicon`]
/// readings. Invalid lines are not silently dropped: they are reported in
/// [`ParsedRoleDictionary::errors`] with their line number.
pub fn parse_role_tsv(src: &str, role: Role) -> ParsedRoleDictionary {
    let mut parsed = ParsedRoleDictionary::default();
    let mut surfaces = HashSet::new();
    for (idx, raw) in src.lines().enumerate() {
        let line = idx + 1;
        let text = raw.trim_end_matches('\r');
        if text.trim().is_empty() || text.starts_with('#') {
            continue;
        }
        match parse_line(text, line, role) {
            Ok(entry) if surfaces.insert(entry.surface.clone()) => parsed.entries.push(entry),
            Ok(entry) => parsed.errors.push(LineError {
                line,
                error: KotoError::parse(format!("duplicate surface {:?}", entry.surface)),
            }),
            Err(error) => parsed.errors.push(LineError { line, error }),
        }
    }
    parsed
}

/// Parse one non-comment line into an entry.
fn parse_line(text: &str, line: usize, role: Role) -> Result<DictEntry> {
    let cols: Vec<&str> = text.split('\t').collect();
    let (surface, readings, kind, note) = match cols.as_slice() {
        [s, r, k] => (*s, *r, *k, ""),
        [s, r, k, n] => (*s, *r, *k, *n),
        _ => {
            return Err(KotoError::parse(format!(
                "expected 3 or 4 tab-separated columns, got {}",
                cols.len()
            )))
        }
    };
    let kind = TermKind::parse(kind)
        .ok_or_else(|| KotoError::parse(format!("unknown term kind {kind:?}")))?;
    let readings = parse_readings(readings)?;
    let mut entry = DictEntry::new(surface, readings, kind, Layer::role(role.as_str()))
        .map_err(|e| KotoError::parse(e.message))?;
    let note = note.trim();
    entry.comment = (!note.is_empty()).then(|| note.to_string());
    entry.provenance.push(Provenance {
        source_id: format!("builtin:role:{}", role.as_str()),
        path: Some(format!("data/roles/{}.tsv", role.as_str())),
        line: u32::try_from(line).ok(),
        extractor: EXTRACTOR.to_string(),
    });
    Ok(entry)
}

/// Parse the comma-separated reading column. Readings must already be normalized
/// hiragana and must not repeat.
fn parse_readings(column: &str) -> Result<Vec<Reading>> {
    let mut readings: Vec<Reading> = Vec::new();
    for (i, kana) in column.split(',').enumerate() {
        let normalized = normalize_reading(kana).map_err(|e| KotoError::parse(e.message))?;
        if normalized != kana {
            return Err(KotoError::parse(format!(
                "reading {kana:?} is not normalized (expected {normalized:?})"
            )));
        }
        if readings.iter().any(|r| r.kana == normalized) {
            return Err(KotoError::parse(format!("duplicate reading {kana:?}")));
        }
        let confidence = if i == 0 {
            PRIMARY_CONFIDENCE
        } else {
            ALTERNATIVE_CONFIDENCE
        };
        readings.push(
            Reading::new(&normalized, ReadingSource::Lexicon, confidence)
                .map_err(|e| KotoError::parse(e.message))?,
        );
    }
    Ok(readings)
}

/// The built-in dictionary of `role`, in `Layer::role(role.as_str())`.
///
/// The embedded data is validated by this crate's tests (every line must parse),
/// so in a released build the returned list is the whole file.
pub fn role_dictionary(role: Role) -> Vec<DictEntry> {
    let parsed = parse_role_tsv(role_dictionary_source(role), role);
    debug_assert!(
        parsed.errors.is_empty(),
        "built-in {} dictionary has invalid lines: {:?}",
        role.as_str(),
        parsed.errors
    );
    parsed.entries
}

#[cfg(test)]
mod tests {
    use super::*;
    use kotoscope_core::ErrorCode;

    const SAMPLE: &str = "# comment\n\
        \n\
        CVR\tしーぶいあーる\tabbreviation\tコンバージョン率\n\
        PoC\tぽっく,ぴーおーしー\tabbreviation\n\
        稟議\tりんぎ\tbusiness_term\t\n";

    #[test]
    fn parses_comments_blank_lines_and_multiple_readings() {
        let parsed = parse_role_tsv(SAMPLE, Role::BizDev);
        assert!(parsed.errors.is_empty(), "{:?}", parsed.errors);
        assert_eq!(parsed.entries.len(), 3);

        let cvr = &parsed.entries[0];
        assert_eq!(cvr.surface, "CVR");
        assert_eq!(cvr.primary_reading(), "しーぶいあーる");
        assert_eq!(cvr.kind, TermKind::Abbreviation);
        assert_eq!(cvr.layer, Layer::role("bizdev"));
        assert_eq!(cvr.comment.as_deref(), Some("コンバージョン率"));
        assert_eq!(cvr.readings[0].source, ReadingSource::Lexicon);
        assert_eq!(cvr.provenance[0].line, Some(3));
        assert_eq!(cvr.provenance[0].source_id, "builtin:role:bizdev");

        let poc = &parsed.entries[1];
        let readings: Vec<&str> = poc.readings.iter().map(|r| r.kana.as_str()).collect();
        assert_eq!(readings, ["ぽっく", "ぴーおーしー"]);
        assert!(poc.readings[0].confidence > poc.readings[1].confidence);
        assert_eq!(poc.comment, None);

        assert_eq!(parsed.entries[2].comment, None, "empty note is no comment");
    }

    #[test]
    fn reports_invalid_lines_with_line_numbers() {
        let src = "OK\tおーけー\tother\n\
            Bad1\tおーけー\n\
            Bad2\tabc\tother\n\
            Bad3\tおーけー\tnot_a_kind\n\
            Bad4\tオーケー\tother\n\
            OK\tおーけー\tother\n\
            Bad5\tあ,あ\tother\n\
            Bad6\tあ,\tother\n\
            Bad7\tあ\tother\tnote\textra\n";
        let parsed = parse_role_tsv(src, Role::Engineer);
        assert_eq!(parsed.entries.len(), 1);
        let lines: Vec<usize> = parsed.errors.iter().map(|e| e.line).collect();
        assert_eq!(lines, [2, 3, 4, 5, 6, 7, 8, 9]);
        assert!(parsed
            .errors
            .iter()
            .all(|e| e.error.code == ErrorCode::Parse));
    }

    #[test]
    fn labels_and_sources_exist_for_every_role() {
        let mut labels = HashSet::new();
        for role in ROLES {
            assert!(labels.insert(role_label_ja(role)));
            assert!(role_dictionary_source(role).lines().count() > 0);
        }
    }

    #[test]
    fn embedded_dictionaries_parse_without_errors() {
        for role in ROLES {
            let parsed = parse_role_tsv(role_dictionary_source(role), role);
            assert!(
                parsed.errors.is_empty(),
                "{}: {:?}",
                role.as_str(),
                parsed.errors
            );
        }
    }

    #[test]
    fn embedded_dictionaries_are_well_formed_and_unique() {
        for role in ROLES {
            let entries = role_dictionary(role);
            let n = entries.len();
            assert!((300..=800).contains(&n), "{}: {n} entries", role.as_str());
            let mut surfaces = HashSet::new();
            for e in &entries {
                assert!(
                    surfaces.insert(e.surface.clone()),
                    "duplicate {}",
                    e.surface
                );
                assert_eq!(e.layer, Layer::role(role.as_str()));
                assert!(e.layer.is_well_formed());
                assert!(e.enabled);
                let mut seen = HashSet::new();
                for r in &e.readings {
                    assert_eq!(
                        normalize_reading(&r.kana).ok().as_deref(),
                        Some(r.kana.as_str())
                    );
                    assert_eq!(r.source, ReadingSource::Lexicon);
                    assert!(
                        seen.insert(r.kana.clone()),
                        "{}: duplicate reading",
                        e.surface
                    );
                }
            }
        }
    }

    fn readings_of(role: Role, surface: &str) -> Vec<String> {
        role_dictionary(role)
            .into_iter()
            .find(|e| e.surface == surface)
            .map(|e| e.readings.into_iter().map(|r| r.kana).collect())
            .unwrap_or_default()
    }

    #[test]
    fn required_terms_are_present_with_practical_readings() {
        let cases: &[(Role, &str, &str)] = &[
            (Role::Marketing, "CVR", "しーぶいあーる"),
            (Role::Marketing, "KPI", "けーぴーあい"),
            (Role::Marketing, "ROAS", "ろあす"),
            (Role::Marketing, "ナーチャリング", "なーちゃりんぐ"),
            (Role::BizDev, "PoC", "ぽっく"),
            (Role::BizDev, "PoC", "ぴーおーしー"),
            (Role::BizDev, "稟議", "りんぎ"),
            (Role::BizDev, "与信", "よしん"),
            (Role::BizDev, "粗利", "あらり"),
            (
                Role::BizDev,
                "お世話になっております",
                "おせわになっております",
            ),
            (Role::Engineer, "Claude Code", "くろーどこーど"),
            (Role::Engineer, "MCP", "えむしーぴー"),
            (Role::Engineer, "プルリク", "ぷるりく"),
            (Role::Engineer, "リベース", "りべーす"),
        ];
        for (role, surface, reading) in cases {
            let rs = readings_of(*role, surface);
            assert!(
                rs.iter().any(|r| r == reading),
                "{}: {surface} → {reading} not in {rs:?}",
                role.as_str()
            );
        }
    }
}
