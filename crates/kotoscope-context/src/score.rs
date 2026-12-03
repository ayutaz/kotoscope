//! IME-usefulness scoring of an aggregated term.
//!
//! `score = 0.30·prior + 0.30·evidence + 0.20·spread + 0.10·frequency + 0.10·human`,
//! multiplied by penalties (generic words, length, ubiquity, single-occurrence phrases),
//! then boosted when an English term was typed inside Japanese text. See README.md.

use crate::candidate::Evidence;
use crate::filter::generic_ratio;
use kotoscope_core::{Role, TermKind};
use std::collections::BTreeSet;

/// Aggregated signals of one term (all notation variants merged).
#[derive(Debug, Clone)]
pub(crate) struct Signals<'a> {
    pub surface: &'a str,
    pub kind: TermKind,
    pub evidence: &'a BTreeSet<Evidence>,
    pub frequency: u32,
    pub doc_frequency: u32,
    pub n_docs: u32,
    /// The term contains ASCII letters and was seen inside a Japanese sentence.
    pub typed_in_japanese: bool,
    /// Number of documents where a person wrote the term (prose, headings, inline code,
    /// documented commands, commits).
    pub human_doc_frequency: u32,
}

const W_PRIOR: f32 = 0.25;
const W_EVIDENCE: f32 = 0.30;
const W_SPREAD: f32 = 0.15;
const W_FREQ: f32 = 0.05;
const W_HUMAN: f32 = 0.25;
/// Value of the human-written signal for a term written about in a single document.
const HUMAN_BASE: f32 = 0.3;

/// Prior usefulness of a term kind in `[0, 1]`.
pub(crate) fn kind_prior(kind: TermKind) -> f32 {
    match kind {
        TermKind::Project => 1.0,
        TermKind::Product | TermKind::Organization => 0.95,
        TermKind::Brand => 0.9,
        TermKind::Library => 0.85,
        TermKind::TechTerm | TermKind::Abbreviation | TermKind::BusinessTerm => 0.8,
        TermKind::Type => 0.7,
        TermKind::Command => 0.65,
        TermKind::Person => 0.6,
        TermKind::Module => 0.5,
        TermKind::Function => 0.4,
        TermKind::Other => 0.3,
        TermKind::Identifier => 0.25,
        TermKind::FilePath => 0.2,
    }
}

/// Role-dependent multiplier of the kind prior.
pub(crate) fn role_weight(role: Option<Role>, kind: TermKind) -> f32 {
    use TermKind::*;
    let code = matches!(
        kind,
        Type | Function | Module | Command | Identifier | FilePath
    );
    match role {
        None => 1.0,
        Some(Role::Engineer) => match kind {
            Library | TechTerm | Abbreviation | Type | Function | Module | Command => 1.15,
            BusinessTerm => 0.9,
            _ => 1.0,
        },
        Some(Role::Marketing) => match kind {
            Product | Brand | Organization | BusinessTerm => 1.2,
            Library => 0.8,
            _ if code => 0.6,
            _ => 1.0,
        },
        Some(Role::BizDev) => match kind {
            Organization | Product | BusinessTerm => 1.2,
            Brand => 1.1,
            Library => 0.8,
            _ if code => 0.6,
            _ => 1.0,
        },
    }
}

/// Strength of the evidence set: the strongest evidence, plus a little for diversity.
fn evidence_strength(evidence: &BTreeSet<Evidence>) -> f32 {
    let max = evidence.iter().map(|e| e.weight()).fold(0.0f32, f32::max);
    let diversity = ((evidence.len().saturating_sub(1)) as f32 / 2.0).min(1.0);
    max * (0.85 + 0.15 * diversity)
}

fn ln_ratio(x: u32, full_at: u32) -> f32 {
    ((1.0 + x as f32).ln() / (1.0 + full_at as f32).ln()).min(1.0)
}

/// Score in `[0, 1]`; higher means more useful as an IME candidate.
pub(crate) fn score(s: &Signals, role: Option<Role>) -> f32 {
    let prior = (kind_prior(s.kind) * role_weight(role, s.kind)).min(1.0);
    let evidence = evidence_strength(s.evidence);
    // Spread saturates at ~10% of the corpus (between 5 and 100 documents).
    let spread = ln_ratio(s.doc_frequency, (s.n_docs / 10).clamp(5, 100));
    let freq = ln_ratio(s.frequency, 500);
    // Written by people at all, and in how many documents (saturates at 10).
    let human = if s.evidence.iter().any(|e| e.is_human_written()) {
        HUMAN_BASE + (1.0 - HUMAN_BASE) * ln_ratio(s.human_doc_frequency, 10)
    } else {
        0.0
    };
    let mut v = W_PRIOR * prior
        + W_EVIDENCE * evidence
        + W_SPREAD * spread
        + W_FREQ * freq
        + W_HUMAN * human;

    // Penalties.
    // Sub-commands ("test" in `cargo test`) are general words by nature.
    if s.kind != TermKind::Command {
        v *= 1.0 - 0.35 * generic_ratio(s.surface);
    }
    let n_chars = s.surface.chars().count();
    if n_chars > 32 {
        v *= 0.65;
    } else if n_chars > 24 {
        v *= 0.8;
    }
    let expected_everywhere = matches!(s.kind, TermKind::Project | TermKind::Library);
    if s.n_docs >= 8 && s.doc_frequency as f32 >= 0.9 * s.n_docs as f32 && !expected_everywhere {
        v *= 0.7; // in (almost) every file: probably boilerplate or a general word
    }
    if s.frequency <= 1 && s.evidence.iter().all(|e| e.is_mention()) {
        // Mentioned once in passing; a multi-word phrase seen once is often just a
        // Title Case heading.
        v *= if s.surface.contains(' ') { 0.7 } else { 0.85 };
    }
    // Short kanji words (辞書, 変換) and short katakana words (エンジン) are already in every
    // IME system dictionary; compounds (受注管理, コンテキストエンジン) are what a project adds.
    let all_kanji = s.surface.chars().all(kotoscope_core::kana::is_kanji);
    let all_katakana = s
        .surface
        .chars()
        .all(|c| kotoscope_core::kana::is_katakana(c) || c == 'ー');
    if all_kanji && n_chars <= 2 {
        v *= 0.75;
    } else if all_katakana && n_chars <= 4 {
        v *= 0.85;
    }
    let weak_only = s
        .evidence
        .iter()
        .all(|e| matches!(e, Evidence::PathName | Evidence::CodeRef));
    if weak_only {
        v *= 0.6;
    }

    // An English term written inside a Japanese sentence was typed with a Japanese IME.
    if s.typed_in_japanese {
        v += (1.0 - v) * 0.35;
    }
    v.clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn ev(e: &[Evidence]) -> BTreeSet<Evidence> {
        e.iter().copied().collect()
    }

    fn sig<'a>(surface: &'a str, kind: TermKind, evidence: &'a BTreeSet<Evidence>) -> Signals<'a> {
        Signals {
            surface,
            kind,
            evidence,
            frequency: 3,
            doc_frequency: 2,
            n_docs: 20,
            typed_in_japanese: false,
            human_doc_frequency: u32::from(evidence.iter().any(|x| x.is_human_written())),
        }
    }

    #[test]
    fn terms_written_about_in_many_documents_rank_higher() {
        let e = ev(&[Evidence::Definition, Evidence::InlineCode]);
        let base = Signals {
            frequency: 40,
            doc_frequency: 20,
            n_docs: 400,
            ..sig("useMemo", TermKind::Function, &e)
        };
        let once = Signals {
            human_doc_frequency: 1,
            ..base.clone()
        };
        let many = Signals {
            human_doc_frequency: 15,
            ..base.clone()
        };
        assert!(score(&many, None) > score(&once, None) + 0.03);
    }

    #[test]
    fn kind_priors_prefer_names_over_identifiers() {
        assert!(kind_prior(TermKind::Project) > kind_prior(TermKind::Type));
        assert!(kind_prior(TermKind::Library) > kind_prior(TermKind::Function));
        assert!(kind_prior(TermKind::TechTerm) > kind_prior(TermKind::Identifier));
        assert!(kind_prior(TermKind::Abbreviation) > kind_prior(TermKind::FilePath));
        for k in TermKind::ALL {
            assert!((0.0..=1.0).contains(&kind_prior(k)));
        }
    }

    #[test]
    fn japanese_sentence_context_boosts() {
        let e = ev(&[Evidence::Prose]);
        let plain = sig("Kubernetes", TermKind::TechTerm, &e);
        let ja = Signals {
            typed_in_japanese: true,
            ..plain.clone()
        };
        assert!(score(&ja, None) > score(&plain, None) + 0.05);
    }

    #[test]
    fn human_prose_beats_code_comment_and_reference() {
        let prose = ev(&[Evidence::Prose]);
        let comment = ev(&[Evidence::Comment]);
        let reference = ev(&[Evidence::CodeRef]);
        let s = |e| score(&sig("HanamiPay", TermKind::TechTerm, e), None);
        assert!(s(&prose) > s(&comment));
        assert!(s(&comment) > s(&reference));
    }

    #[test]
    fn definition_beats_reference() {
        let def = ev(&[Evidence::Definition]);
        let reference = ev(&[Evidence::CodeRef]);
        let s = |e| score(&sig("OrderLedger", TermKind::Type, e), None);
        assert!(s(&def) > s(&reference));
    }

    #[test]
    fn library_beats_identifier() {
        let e = ev(&[Evidence::ManifestDep]);
        assert!(
            score(&sig("tokio", TermKind::Library, &e), None)
                > score(&sig("tokio", TermKind::Identifier, &e), None)
        );
    }

    #[test]
    fn spread_helps_but_ubiquity_hurts() {
        let e = ev(&[Evidence::Prose]);
        let base = sig("Hanami", TermKind::TechTerm, &e);
        let one = Signals {
            doc_frequency: 1,
            ..base.clone()
        };
        let ten = Signals {
            doc_frequency: 10,
            frequency: 12,
            ..base.clone()
        };
        let all = Signals {
            doc_frequency: 20,
            frequency: 24,
            ..base.clone()
        };
        assert!(score(&ten, None) > score(&one, None));
        assert!(score(&all, None) < score(&ten, None));
        // ...but a project's own name is expected everywhere.
        let m = ev(&[Evidence::ManifestName, Evidence::Prose]);
        let p = Signals {
            kind: TermKind::Project,
            evidence: &m,
            ..all.clone()
        };
        let p10 = Signals {
            kind: TermKind::Project,
            evidence: &m,
            ..ten.clone()
        };
        assert!(score(&p, None) >= score(&p10, None));
    }

    #[test]
    fn large_corpora_still_separate_frequent_terms() {
        let e = ev(&[Evidence::Prose]);
        let base = Signals {
            n_docs: 3000,
            typed_in_japanese: true,
            ..sig("Hanami", TermKind::TechTerm, &e)
        };
        let mid = Signals {
            frequency: 60,
            doc_frequency: 12,
            ..base.clone()
        };
        let big = Signals {
            frequency: 600,
            doc_frequency: 150,
            ..base.clone()
        };
        assert!(score(&big, None) > score(&mid, None) + 0.01);
    }

    #[test]
    fn short_common_japanese_words_rank_below_compounds() {
        let e = ev(&[Evidence::Prose]);
        let s = |w| score(&sig(w, TermKind::BusinessTerm, &e), None);
        assert!(s("受注管理") > s("辞書"));
        assert!(s("コンテキストエンジン") > s("エンジン"));
    }

    #[test]
    fn defined_type_beats_a_single_prose_mention() {
        let def = ev(&[Evidence::Definition, Evidence::CodeRef]);
        let prose = ev(&[Evidence::Prose]);
        let ty = Signals {
            frequency: 3,
            doc_frequency: 2,
            ..sig("CreditGate", TermKind::Type, &def)
        };
        let once = Signals {
            frequency: 1,
            doc_frequency: 1,
            ..sig("仕様変更", TermKind::BusinessTerm, &prose)
        };
        assert!(score(&ty, None) > score(&once, None));
    }

    #[test]
    fn documented_commands_rank_like_libraries() {
        let cmd = ev(&[Evidence::ShellCommand]);
        let dep = ev(&[Evidence::ManifestDep]);
        let c = Signals {
            frequency: 1,
            doc_frequency: 1,
            ..sig("cargo test", TermKind::Command, &cmd)
        };
        let l = Signals {
            frequency: 1,
            doc_frequency: 1,
            ..sig("sqlx", TermKind::Library, &dep)
        };
        assert!(score(&c, None) >= score(&l, None) - 0.03);
    }

    #[test]
    fn generic_compounds_are_penalized() {
        let e = ev(&[Evidence::Definition]);
        assert!(
            score(&sig("HanamiLedger", TermKind::Type, &e), None)
                > score(&sig("TextServiceFramework", TermKind::Type, &e), None)
        );
    }

    #[test]
    fn very_long_terms_are_penalized() {
        let e = ev(&[Evidence::Definition]);
        assert!(
            score(&sig("HanamiLedger", TermKind::Type, &e), None)
                > score(
                    &sig("HanamiLedgerReconciliationWorker", TermKind::Type, &e),
                    None
                )
        );
    }

    #[test]
    fn single_occurrence_phrases_are_weaker() {
        let e = ev(&[Evidence::Heading]);
        let once = Signals {
            frequency: 1,
            doc_frequency: 1,
            ..sig("Tsubame Overview", TermKind::TechTerm, &e)
        };
        let word = Signals {
            frequency: 1,
            doc_frequency: 1,
            ..sig("Tsubame", TermKind::TechTerm, &e)
        };
        assert!(score(&word, None) > score(&once, None));
    }

    #[test]
    fn roles_reweight_kinds() {
        assert!(role_weight(Some(Role::Marketing), TermKind::Product) > 1.0);
        assert!(role_weight(Some(Role::Marketing), TermKind::Function) < 1.0);
        assert!(role_weight(Some(Role::BizDev), TermKind::Organization) > 1.0);
        assert!(role_weight(Some(Role::Engineer), TermKind::Library) > 1.0);
        assert_eq!(role_weight(None, TermKind::Type), 1.0);
        let e = ev(&[Evidence::Prose]);
        let product = sig("ShipNavi", TermKind::Product, &e);
        let ty = sig("ShipNavi", TermKind::Type, &e);
        let gap = |r| score(&product, r) - score(&ty, r);
        assert!(gap(Some(Role::Marketing)) > gap(Some(Role::Engineer)));
    }

    proptest! {
        #[test]
        fn score_is_in_unit_interval(
            k in 0usize..16,
            f in 1u32..10_000,
            df in 1u32..500,
            extra in 0u32..500,
            ja in any::<bool>(),
            e in proptest::collection::btree_set(0usize..17, 1..5),
            role in 0usize..4,
            surface in "[A-Za-z][A-Za-z0-9 .-]{0,50}",
        ) {
            const ALL_EV: [Evidence; 17] = [
                Evidence::ManifestName, Evidence::ManifestDep, Evidence::ManifestScript,
                Evidence::Author, Evidence::Definition, Evidence::Heading, Evidence::Emphasis,
                Evidence::InlineCode, Evidence::ShellCommand, Evidence::Prose, Evidence::Commit,
                Evidence::Comment, Evidence::ConfigValue, Evidence::CodeRef, Evidence::PathName,
                Evidence::CsvHeader, Evidence::CsvCell,
            ];
            let evidence: BTreeSet<Evidence> = e.into_iter().map(|i| ALL_EV[i]).collect();
            let roles = [None, Some(Role::Engineer), Some(Role::Marketing), Some(Role::BizDev)];
            let s = Signals {
                surface: &surface,
                kind: TermKind::ALL[k],
                evidence: &evidence,
                frequency: f.max(df),
                doc_frequency: df,
                n_docs: df + extra,
                typed_in_japanese: ja,
                human_doc_frequency: df.min(extra),
            };
            let v = score(&s, roles[role]);
            prop_assert!((0.0..=1.0).contains(&v), "{v}");
        }
    }
}
