//! Project context engine for KotoScope: term extraction and IME-usefulness scoring.
//!
//! Input: [`Document`]s produced by the indexer. Output: [`Term`]s that are useful as
//! Japanese IME candidates (project names, libraries, products, acronyms, main types,
//! business terms...), scored in `[0, 1]`. See the crate README for the algorithm.

#![warn(missing_docs)]

mod aggregate;
mod candidate;
mod extract;
mod filter;
mod lexicon;
mod score;
mod split;

pub use filter::is_generic;
pub use split::split_identifier;

use kotoscope_core::{Document, Role, Term};

/// Options of [`extract_terms`].
#[derive(Debug, Clone, PartialEq)]
pub struct ExtractOptions {
    /// Maximum number of distinct terms returned (best first). Default: 3000.
    /// A frequent second spelling of a returned term (`svelte` next to `Svelte`) is
    /// returned as well and does not count against this limit.
    pub max_terms: usize,
    /// Terms scoring below this are dropped. Default: 0.2.
    pub min_score: f32,
    /// Job role used to re-weight term kinds (e.g. marketing favors products and brands).
    pub role: Option<Role>,
}

impl Default for ExtractOptions {
    fn default() -> Self {
        Self {
            max_terms: 3000,
            min_score: 0.2,
            role: None,
        }
    }
}

/// Statistics of one extraction run.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ExtractionStats {
    /// Number of input documents.
    pub documents: usize,
    /// Number of raw candidate observations produced by the extractors.
    pub raw_candidates: usize,
    /// Number of terms (including second spellings) left after noise filtering and variant
    /// merging (before `min_score` / `max_terms`).
    pub after_filter: usize,
    /// Wall-clock time of the run in milliseconds.
    pub duration_ms: u64,
    /// Documents that could not be parsed (e.g. a broken `package.json`), one message each.
    pub warnings: Vec<String>,
}

/// Result of [`extract_terms`].
#[derive(Debug, Clone, PartialEq)]
pub struct Extraction {
    /// Terms sorted by score (descending); ties are broken by surface (ascending),
    /// so the order is deterministic.
    pub terms: Vec<Term>,
    /// Statistics of the run.
    pub stats: ExtractionStats,
}

/// Extract IME-useful terms from documents.
///
/// Each document goes through the extractor for its [`kotoscope_core::DocKind`]; candidates
/// are noise-filtered, merged by [`kotoscope_core::kana::variant_key`] (表記ゆれ), scored
/// in `[0, 1]` and sorted (score descending, then surface ascending). The result does not
/// depend on the order of `docs`. Documents that cannot be parsed are reported in
/// [`ExtractionStats::warnings`] and otherwise skipped.
///
/// ```
/// use kotoscope_context::{extract_terms, ExtractOptions};
/// use kotoscope_core::{DocKind, Document};
///
/// let doc = Document {
///     source_id: "demo".into(),
///     rel_path: "README.md".into(),
///     kind: DocKind::Markdown,
///     language: None,
///     text: "PostgreSQL と Kubernetes で受注管理を動かす。".into(),
/// };
/// let r = extract_terms(&[doc], &ExtractOptions::default());
/// assert!(r.terms.iter().any(|t| t.surface == "PostgreSQL"));
/// ```
pub fn extract_terms(docs: &[Document], opts: &ExtractOptions) -> Extraction {
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    extract_with_threads(docs, opts, threads)
}

/// Documents per worker below which extraction stays on the calling thread.
const MIN_DOCS_PER_THREAD: usize = 64;

/// Per-worker partial result.
#[derive(Default)]
struct Partial {
    agg: aggregate::Aggregator,
    raw_candidates: usize,
    /// (position in the stable document order, message)
    warnings: Vec<(usize, String)>,
}

/// [`extract_terms`] with an explicit number of worker threads. The result is identical
/// for any thread count: documents get order-independent ids and partial aggregates are
/// merged with commutative operations.
pub(crate) fn extract_with_threads(
    docs: &[Document],
    opts: &ExtractOptions,
    threads: usize,
) -> Extraction {
    let started = std::time::Instant::now();
    // Stable document ids, independent of the input order. Documents with the same
    // (source_id, rel_path) count as one document.
    let mut order: Vec<usize> = (0..docs.len()).collect();
    let key = |i: usize| (&docs[i].source_id, &docs[i].rel_path);
    order.sort_by(|&a, &b| key(a).cmp(&key(b)));
    let mut doc_ids = vec![0u32; docs.len()];
    let mut next_id = 0u32;
    for (pos, &i) in order.iter().enumerate() {
        if pos > 0 && key(order[pos - 1]) != key(i) {
            next_id += 1;
        }
        doc_ids[i] = next_id;
    }
    let n_docs = if docs.is_empty() { 0 } else { next_id + 1 };

    let work = |range: std::ops::Range<usize>| -> Partial {
        let mut p = Partial::default();
        for pos in range {
            let i = order[pos];
            let doc = &docs[i];
            let mut candidates = Vec::new();
            if let Err(message) = extract::extract_document(doc, &mut candidates) {
                p.warnings.push((pos, message));
            }
            p.raw_candidates += candidates.len();
            p.agg
                .add(doc_ids[i], &doc.source_id, &doc.rel_path, candidates);
        }
        p
    };
    let threads = threads.clamp(1, (docs.len() / MIN_DOCS_PER_THREAD).max(1));
    let partials: Vec<Partial> = if threads == 1 {
        vec![work(0..docs.len())]
    } else {
        let chunk = docs.len().div_ceil(threads);
        std::thread::scope(|scope| {
            let handles: Vec<_> = (0..threads)
                .map(|t| {
                    let range = (t * chunk).min(docs.len())..((t + 1) * chunk).min(docs.len());
                    scope.spawn(move || work(range))
                })
                .collect();
            handles
                .into_iter()
                .map(|h| match h.join() {
                    Ok(p) => p,
                    // A panicking extractor is a bug: propagate it instead of hiding it.
                    Err(e) => std::panic::resume_unwind(e),
                })
                .collect()
        })
    };

    let mut stats = ExtractionStats {
        documents: docs.len(),
        ..Default::default()
    };
    let mut agg = aggregate::Aggregator::default();
    let mut warnings = Vec::new();
    for p in partials {
        stats.raw_candidates += p.raw_candidates;
        warnings.extend(p.warnings);
        agg.merge(p.agg);
    }
    warnings.sort();
    stats.warnings = warnings.into_iter().map(|(_, m)| m).collect();
    let scored = agg.finish(n_docs, opts.role);
    stats.after_filter = scored.len();
    // A second spelling always ranks below its main spelling, so a term is kept together
    // with its second spelling, and only main spellings count against `max_terms`.
    let mut kept_groups = std::collections::HashSet::new();
    let mut terms = Vec::new();
    for (term, group) in scored {
        if term.score < opts.min_score {
            continue;
        }
        if kept_groups.contains(&group) {
            terms.push(term);
        } else if kept_groups.len() < opts.max_terms {
            kept_groups.insert(group);
            terms.push(term);
        }
    }
    stats.duration_ms = started.elapsed().as_millis() as u64;
    Extraction { terms, stats }
}

#[cfg(test)]
mod tests;
