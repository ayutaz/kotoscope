//! Aggregation of candidates into terms: noise filtering, notation-variant merging (表記ゆれ),
//! kind resolution, provenance and scoring. Every structure is ordered (BTree*) and every
//! aggregate is commutative, so the result does not depend on the document order.

use crate::candidate::{Candidate, Evidence};
use crate::filter::noise_reason;
use crate::score::{score, Signals};
use kotoscope_core::kana::variant_key;
use kotoscope_core::{Provenance, Role, Term, TermKind};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// Maximum provenance records kept per term.
pub(crate) const MAX_PROVENANCE: usize = 5;

/// Kind resolution order: the most specific kind observed wins.
const KIND_PRIORITY: [TermKind; 16] = [
    TermKind::Project,
    TermKind::Person,
    TermKind::Organization,
    TermKind::Product,
    TermKind::Brand,
    TermKind::Library,
    TermKind::Module,
    TermKind::Type,
    TermKind::Function,
    TermKind::Command,
    TermKind::Abbreviation,
    TermKind::TechTerm,
    TermKind::BusinessTerm,
    TermKind::Identifier,
    TermKind::FilePath,
    TermKind::Other,
];

fn kind_rank(k: TermKind) -> usize {
    KIND_PRIORITY
        .iter()
        .position(|x| *x == k)
        .unwrap_or(KIND_PRIORITY.len())
}

fn is_weak(e: Evidence) -> bool {
    matches!(e, Evidence::CodeRef | Evidence::PathName)
}

/// Evidence that states the kind explicitly (a manifest says "this is a dependency").
fn is_explicit(e: Evidence) -> bool {
    matches!(
        e,
        Evidence::ManifestName | Evidence::ManifestDep | Evidence::Author | Evidence::CsvCell
    )
}

/// How "official" a spelling looks: mixed case > all caps > lowercase.
fn formality(s: &str) -> u8 {
    let upper = s.chars().any(|c| c.is_uppercase());
    let lower = s.chars().any(|c| c.is_lowercase());
    match (upper, lower) {
        (true, true) => 2,
        (true, false) => 1,
        _ => 0,
    }
}

type ProvKey = (Evidence, String, String, Option<u32>, &'static str);

#[derive(Default)]
struct Group {
    /// surface form → weighted count (human-written / manifest observations count twice)
    forms: BTreeMap<String, u32>,
    /// Kinds stated by explicit evidence (manifests, author fields, CSV name columns).
    explicit_kinds: BTreeSet<TermKind>,
    /// Kinds inferred from other non-weak evidence, per spelling.
    form_kinds: BTreeSet<(String, TermKind)>,
    weak_kinds: BTreeSet<TermKind>,
    evidence: BTreeSet<Evidence>,
    docs: BTreeSet<u32>,
    frequency: u32,
    typed_in_japanese: bool,
    provenance: BTreeSet<ProvKey>,
}

/// Kind of a term: an explicitly stated kind wins; otherwise the most specific kind observed
/// *with the chosen spelling* (so `fn mozc` does not turn prose "Mozc" into a function);
/// otherwise any observed kind; weak evidence (paths, references) only as a last resort.
fn resolve_kind(g: &Group, surface: &str) -> Option<TermKind> {
    let best = |it: &mut dyn Iterator<Item = TermKind>| it.min_by_key(|k| kind_rank(*k));
    best(&mut g.explicit_kinds.iter().copied())
        .or_else(|| {
            best(
                &mut g
                    .form_kinds
                    .iter()
                    .filter(|(f, _)| f == surface)
                    .map(|(_, k)| *k),
            )
        })
        .or_else(|| best(&mut g.form_kinds.iter().map(|(_, k)| *k)))
        .or_else(|| best(&mut g.weak_kinds.iter().copied()))
}

/// Accumulates candidates of many documents.
#[derive(Default)]
pub(crate) struct Aggregator {
    groups: BTreeMap<String, Group>,
    noise_cache: HashMap<String, bool>,
}

impl Aggregator {
    /// Add the candidates of one document. `doc_id` must identify the document
    /// independently of input order.
    pub(crate) fn add(
        &mut self,
        doc_id: u32,
        source_id: &str,
        rel_path: &str,
        candidates: Vec<Candidate>,
    ) {
        for c in candidates {
            let surface = c.surface.trim();
            let noisy = match self.noise_cache.get(surface) {
                Some(v) => *v,
                None => {
                    let v = noise_reason(surface).is_some();
                    self.noise_cache.insert(surface.to_string(), v);
                    v
                }
            };
            if noisy {
                continue;
            }
            let g = self.groups.entry(variant_key(surface)).or_default();
            let weight = if c.evidence.is_human_written()
                || matches!(c.evidence, Evidence::ManifestName | Evidence::ManifestDep)
            {
                2
            } else {
                1
            };
            *g.forms.entry(surface.to_string()).or_default() += weight;
            if is_weak(c.evidence) {
                g.weak_kinds.insert(c.kind);
            } else if is_explicit(c.evidence) {
                g.explicit_kinds.insert(c.kind);
            } else {
                g.form_kinds.insert((surface.to_string(), c.kind));
            }
            g.evidence.insert(c.evidence);
            g.docs.insert(doc_id);
            g.frequency = g.frequency.saturating_add(1);
            if c.ja_context && surface.chars().any(|ch| ch.is_ascii_alphabetic()) {
                g.typed_in_japanese = true;
            }
            g.provenance.insert((
                c.evidence,
                source_id.to_string(),
                rel_path.to_string(),
                c.line,
                c.extractor,
            ));
            if g.provenance.len() > MAX_PROVENANCE {
                g.provenance.pop_last();
            }
        }
    }

    /// Merge another aggregator into this one. Every aggregate is commutative and
    /// associative, so merging partial results in any order gives the same terms.
    pub(crate) fn merge(&mut self, other: Aggregator) {
        for (key, o) in other.groups {
            let g = self.groups.entry(key).or_default();
            for (form, n) in o.forms {
                *g.forms.entry(form).or_default() += n;
            }
            g.explicit_kinds.extend(o.explicit_kinds);
            g.form_kinds.extend(o.form_kinds);
            g.weak_kinds.extend(o.weak_kinds);
            g.evidence.extend(o.evidence);
            g.docs.extend(o.docs);
            g.frequency = g.frequency.saturating_add(o.frequency);
            g.typed_in_japanese |= o.typed_in_japanese;
            g.provenance.extend(o.provenance);
            while g.provenance.len() > MAX_PROVENANCE {
                g.provenance.pop_last();
            }
        }
    }

    /// Build scored terms, sorted by score (desc) then surface (asc).
    pub(crate) fn finish(self, n_docs: u32, role: Option<Role>) -> Vec<Term> {
        let mut terms = Vec::with_capacity(self.groups.len());
        for g in self.groups.into_values() {
            // A type that is only referenced (never defined or written about) is not a term.
            if g.evidence.iter().all(|e| *e == Evidence::CodeRef) {
                continue;
            }
            let mut forms: Vec<(&String, &u32)> = g.forms.iter().collect();
            forms.sort_by(|a, b| {
                b.1.cmp(a.1)
                    .then_with(|| formality(b.0).cmp(&formality(a.0)))
                    .then_with(|| a.0.cmp(b.0))
            });
            let Some((surface, _)) = forms.first() else {
                continue;
            };
            let Some(kind) = resolve_kind(&g, surface) else {
                continue;
            };
            // "ALPHA" seen once does not make "Alpha" an abbreviation.
            let kind = if kind == TermKind::Abbreviation && surface.chars().any(char::is_lowercase)
            {
                TermKind::TechTerm
            } else {
                kind
            };
            let Ok(mut term) = Term::new(surface, kind) else {
                continue; // cannot be a valid surface (already excluded by the noise filter)
            };
            term.variants = forms[1..].iter().map(|(s, _)| (*s).clone()).collect();
            term.frequency = g.frequency;
            term.doc_frequency = g.docs.len() as u32;
            term.score = score(
                &Signals {
                    surface: &term.surface,
                    kind,
                    evidence: &g.evidence,
                    frequency: term.frequency,
                    doc_frequency: term.doc_frequency,
                    n_docs,
                    typed_in_japanese: g.typed_in_japanese,
                },
                role,
            );
            term.provenance = g
                .provenance
                .into_iter()
                .map(|(_, source_id, path, line, extractor)| Provenance {
                    source_id,
                    path: Some(path),
                    line,
                    extractor: extractor.to_string(),
                })
                .collect();
            terms.push(term);
        }
        terms.sort_by(|a, b| {
            b.score
                .total_cmp(&a.score)
                .then_with(|| a.surface.cmp(&b.surface))
        });
        terms
    }
}
