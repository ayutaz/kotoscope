//! Aggregation of candidates into terms: noise filtering, notation-variant merging (表記ゆれ),
//! kind resolution, provenance and scoring. Every structure is ordered (BTree*) and every
//! aggregate is commutative, so the result does not depend on the document order.

use crate::candidate::{Candidate, Evidence};
use crate::filter::{noise_reason, Noise};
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

/// A second spelling becomes its own term only when it was observed at least this many times...
const SECOND_FORM_MIN_OBSERVATIONS: u32 = 3;
/// ...and its weighted count is at least this fraction of the main spelling's.
const SECOND_FORM_MIN_SHARE: f32 = 0.2;
/// An identifier made of general words (`useState`) is a term only when people wrote about
/// it in at least this many documents (README, docs, commits...).
const GENERIC_IDENTIFIER_MIN_DOCS: usize = 2;
/// A package spelling declared by at least this many manifest entries is a second spelling
/// regardless of its share (a project's own manifest alone does not make one).
const SECOND_FORM_MIN_PACKAGE_DECLARATIONS: u32 = 2;
/// Score of a second spelling relative to the main spelling, so the main one ranks first.
const SECOND_FORM_SCORE_FACTOR: f32 = 0.9;

/// Counts of one spelling (surface form) of a term.
#[derive(Default, Clone, Copy)]
struct FormStat {
    /// Weighted count: human-written / manifest observations count twice.
    weighted: u32,
    /// Number of observations.
    raw: u32,
    /// Observations in sentences (prose, headings, emphasis, commits, code comments).
    prose: u32,
    /// Observations as a package or dependency name in a manifest.
    package: u32,
}

impl FormStat {
    fn add(&mut self, o: FormStat) {
        self.weighted = self.weighted.saturating_add(o.weighted);
        self.raw = self.raw.saturating_add(o.raw);
        self.prose = self.prose.saturating_add(o.prose);
        self.package = self.package.saturating_add(o.package);
    }
}

/// Evidence written in a sentence, where the spelling is the one people type in text
/// (as opposed to package names, identifiers and inline code).
fn is_sentence(e: Evidence) -> bool {
    matches!(
        e,
        Evidence::Prose
            | Evidence::Heading
            | Evidence::Emphasis
            | Evidence::Commit
            | Evidence::Comment
    )
}

#[derive(Default)]
struct Group {
    /// surface form → counts
    forms: BTreeMap<String, FormStat>,
    /// Kinds stated by explicit evidence (manifests, author fields, CSV name columns).
    explicit_kinds: BTreeSet<TermKind>,
    /// Kinds inferred from other non-weak evidence, per spelling.
    form_kinds: BTreeSet<(String, TermKind)>,
    weak_kinds: BTreeSet<TermKind>,
    evidence: BTreeSet<Evidence>,
    docs: BTreeSet<u32>,
    /// Documents where the term was written by a person (prose, headings, inline code...).
    human_docs: BTreeSet<u32>,
    /// Spellings that are identifiers made of general words (`useState`, `client:load`).
    generic_identifiers: BTreeSet<String>,
    /// Tools of commands whose tool is not a known command head (`astro` of `astro add`).
    unknown_tools: BTreeSet<String>,
    /// Observed at least once without needing the corpus to confirm a tool.
    confirmed: bool,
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

/// Build the term of group `g` written as `surface` (one of its spellings).
fn build_term(
    g: &Group,
    surface: &str,
    variants: Vec<String>,
    n_docs: u32,
    role: Option<Role>,
) -> Option<Term> {
    let kind = resolve_kind(g, surface)?;
    // "ALPHA" seen once does not make "Alpha" an abbreviation.
    let kind = if kind == TermKind::Abbreviation && surface.chars().any(char::is_lowercase) {
        TermKind::TechTerm
    } else {
        kind
    };
    // A surface that is not valid was already excluded by the noise filter.
    let mut term = Term::new(surface, kind).ok()?;
    term.variants = variants;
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
            human_doc_frequency: g.human_docs.len() as u32,
        },
        role,
    );
    term.provenance = g
        .provenance
        .iter()
        .map(|(_, source_id, path, line, extractor)| Provenance {
            source_id: source_id.clone(),
            path: Some(path.clone()),
            line: *line,
            extractor: extractor.to_string(),
        })
        .collect();
    Some(term)
}

/// Accumulates candidates of many documents.
#[derive(Default)]
pub(crate) struct Aggregator {
    groups: BTreeMap<String, Group>,
    noise_cache: HashMap<String, Option<Noise>>,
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
            let noise = match self.noise_cache.get(surface) {
                Some(v) => *v,
                None => {
                    let v = noise_reason(surface);
                    self.noise_cache.insert(surface.to_string(), v);
                    v
                }
            };
            let generic_identifier = noise == Some(Noise::GenericIdentifier);
            if noise.is_some() && !generic_identifier {
                continue;
            }
            let g = self.groups.entry(variant_key(surface)).or_default();
            // The call notation (`getCollection()`) is a spelling of the name.
            let form = if c.written_as_call {
                format!("{surface}()")
            } else {
                surface.to_string()
            };
            if generic_identifier {
                g.generic_identifiers.insert(form.clone());
            }
            if c.unknown_tool {
                if let Some(tool) = surface.split_whitespace().next() {
                    g.unknown_tools.insert(tool.to_string());
                }
            } else {
                g.confirmed = true;
            }
            if c.evidence.is_human_written() {
                g.human_docs.insert(doc_id);
            }
            let weight = if c.evidence.is_human_written()
                || matches!(c.evidence, Evidence::ManifestName | Evidence::ManifestDep)
            {
                2
            } else {
                1
            };
            g.forms.entry(form.clone()).or_default().add(FormStat {
                weighted: weight,
                raw: 1,
                prose: u32::from(is_sentence(c.evidence)),
                package: u32::from(matches!(
                    c.evidence,
                    Evidence::ManifestName | Evidence::ManifestDep
                )),
            });
            if is_weak(c.evidence) {
                g.weak_kinds.insert(c.kind);
            } else if is_explicit(c.evidence) {
                g.explicit_kinds.insert(c.kind);
            } else {
                g.form_kinds.insert((form, c.kind));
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
                g.forms.entry(form).or_default().add(n);
            }
            g.explicit_kinds.extend(o.explicit_kinds);
            g.form_kinds.extend(o.form_kinds);
            g.weak_kinds.extend(o.weak_kinds);
            g.evidence.extend(o.evidence);
            g.docs.extend(o.docs);
            g.human_docs.extend(o.human_docs);
            g.generic_identifiers.extend(o.generic_identifiers);
            g.unknown_tools.extend(o.unknown_tools);
            g.confirmed |= o.confirmed;
            g.frequency = g.frequency.saturating_add(o.frequency);
            g.typed_in_japanese |= o.typed_in_japanese;
            g.provenance.extend(o.provenance);
            while g.provenance.len() > MAX_PROVENANCE {
                g.provenance.pop_last();
            }
        }
    }

    /// Build scored terms, sorted by score (desc) then surface (asc). Each term comes with
    /// the index of its group: a main spelling and its second spelling share the index.
    pub(crate) fn finish(self, n_docs: u32, role: Option<Role>) -> Vec<(Term, usize)> {
        // Tools the corpus knows: packages, library dependencies and tools run by scripts
        // (not internal modules such as Cargo path dependencies).
        let tools: BTreeSet<String> = self
            .groups
            .iter()
            .filter(|(_, g)| {
                g.evidence.contains(&Evidence::ManifestScript)
                    || g.explicit_kinds
                        .iter()
                        .any(|k| matches!(k, TermKind::Project | TermKind::Library))
            })
            .map(|(key, _)| key.clone())
            .collect();
        let mut terms = Vec::with_capacity(self.groups.len());
        for (group, g) in self.groups.into_values().enumerate() {
            // `astro add` is a command only if `astro` is a tool of this corpus.
            if !g.confirmed
                && !g
                    .unknown_tools
                    .iter()
                    .any(|t| tools.contains(&variant_key(t)))
            {
                continue;
            }
            // A type that is only referenced (never defined or written about) is not a term.
            if g.evidence.iter().all(|e| *e == Evidence::CodeRef) {
                continue;
            }
            // Spellings written in sentences first (that is how people type the name), then
            // the weighted count, then the more formal casing, then lexical order.
            // Identifiers made of general words are names only if people write about them.
            let documented = g.human_docs.len() >= GENERIC_IDENTIFIER_MIN_DOCS;
            let mut forms: Vec<(&String, &FormStat)> = g
                .forms
                .iter()
                .filter(|(f, _)| documented || !g.generic_identifiers.contains(*f))
                .collect();
            forms.sort_by(|a, b| {
                b.1.prose
                    .cmp(&a.1.prose)
                    .then_with(|| b.1.weighted.cmp(&a.1.weighted))
                    .then_with(|| formality(b.0).cmp(&formality(a.0)))
                    .then_with(|| a.0.cmp(b.0))
            });
            let Some((surface, _)) = forms.first().copied() else {
                continue;
            };
            // A frequent second spelling (`svelte` next to `Svelte`, `react-dom` next to
            // `React DOM`) is typed too, so it becomes a term of its own; so is the spelling
            // of a package that several manifests declare (`react` next to `React`), however
            // rare it is compared to prose.
            let max_weighted = forms.iter().map(|(_, f)| f.weighted).max().unwrap_or(0);
            let second = forms[1..]
                .iter()
                .find(|(_, f)| {
                    f.package >= SECOND_FORM_MIN_PACKAGE_DECLARATIONS
                        || (f.raw >= SECOND_FORM_MIN_OBSERVATIONS
                            && f.weighted as f32 >= SECOND_FORM_MIN_SHARE * max_weighted as f32)
                })
                .map(|(s, _)| (*s).clone());
            let variants: Vec<String> = forms[1..]
                .iter()
                .map(|(s, _)| (*s).clone())
                .filter(|s| Some(s) != second.as_ref())
                .collect();
            let Some(term) = build_term(&g, surface, variants, n_docs, role) else {
                continue;
            };
            if let Some(second) = second {
                if let Some(mut t2) = build_term(&g, &second, Vec::new(), n_docs, role) {
                    t2.score = term.score * SECOND_FORM_SCORE_FACTOR;
                    terms.push((t2, group));
                }
            }
            terms.push((term, group));
        }
        terms.sort_by(|(a, _), (b, _)| {
            b.score
                .total_cmp(&a.score)
                .then_with(|| a.surface.cmp(&b.surface))
        });
        terms
    }
}
