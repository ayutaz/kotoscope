//! Immutable reading → candidate index.
//!
//! Layout (all flat vectors, built once):
//!
//! * `readings`: unique readings sorted by byte order. Readings sharing a prefix are
//!   contiguous, so a prefix query is one binary search plus a linear walk.
//! * `offsets[i]..offsets[i + 1]`: the postings of `readings[i]`.
//! * `postings`: one record per `(reading, surface, layer)`.
//! * `surfaces` / `layers`: interned and sorted, so comparing ids equals comparing values.

use crate::{role_kind_affinity, Candidate, MatchMode, RankingConfig, SelectionHistory};
use kotoscope_core::{ActiveContext, DictEntry, Layer, TermKind};
use std::cmp::Ordering;
use std::collections::HashMap;
use std::fmt;
use std::ops::Range;

/// One `(reading, surface, layer)` record.
#[derive(Debug, Clone, Copy)]
struct Posting {
    surface: u32,
    layer: u32,
    kind: TermKind,
    /// Position of the reading in `DictEntry::readings` (0 = preferred).
    rank: u16,
    weight: f32,
    confidence: f32,
}

/// Immutable snapshot mapping readings to dictionary entries.
///
/// Build it off the hot path (e.g. after the dictionary was regenerated) and publish
/// it with [`crate::SharedIndex`]. Lookups only read and never lock.
pub struct CandidateIndex {
    readings: Vec<Box<str>>,
    reading_chars: Vec<u32>,
    offsets: Vec<u32>,
    postings: Vec<Posting>,
    surfaces: Vec<Box<str>>,
    layers: Vec<Layer>,
}

/// A scored posting during lookup.
#[derive(Clone, Copy)]
struct Scored {
    score: f32,
    surface: u32,
    posting: u32,
    reading: u32,
}

impl CandidateIndex {
    /// Builds an index from dictionary entries.
    ///
    /// * Entries with `enabled == false` are dropped.
    /// * Every reading of an entry is indexed; its position becomes the reading rank.
    /// * The same `(surface, reading)` in different layers is kept once per layer, so the
    ///   visible one with the highest score wins at lookup time.
    /// * Duplicates within the same layer are merged, keeping the best record
    ///   (higher weight, then higher confidence, then better rank).
    /// * `weight` and `confidence` are clamped to `[0, 1]`; NaN becomes 0.
    ///   Empty readings are ignored.
    ///
    /// The result does not depend on the order of `entries`.
    pub fn build(entries: impl IntoIterator<Item = DictEntry>) -> Self {
        let mut reading_ids: HashMap<String, u32> = HashMap::new();
        let mut surface_ids: HashMap<String, u32> = HashMap::new();
        let mut layer_ids: HashMap<Layer, u32> = HashMap::new();
        // (reading id, posting) with provisional (insertion-order) ids.
        let mut raw: Vec<(u32, Posting)> = Vec::new();

        for e in entries {
            if !e.enabled {
                continue;
            }
            let surface = intern(&mut surface_ids, e.surface);
            let layer = intern(&mut layer_ids, e.layer);
            let weight = unit(e.weight);
            for (rank, r) in e.readings.into_iter().enumerate() {
                if r.kana.is_empty() {
                    continue;
                }
                let reading = intern(&mut reading_ids, r.kana);
                raw.push((
                    reading,
                    Posting {
                        surface,
                        layer,
                        kind: e.kind,
                        rank: u16::try_from(rank).unwrap_or(u16::MAX),
                        weight,
                        confidence: unit(r.confidence),
                    },
                ));
            }
        }

        let (readings, reading_map): (Vec<Box<str>>, _) =
            sorted_table(reading_ids, |a, b| a.cmp(b));
        let (surfaces, surface_map): (Vec<Box<str>>, _) =
            sorted_table(surface_ids, |a, b| a.cmp(b));
        let (layers, layer_map) = sorted_table(layer_ids, |a: &Layer, b: &Layer| {
            (a.kind, &a.scope).cmp(&(b.kind, &b.scope))
        });

        for (reading, p) in &mut raw {
            *reading = reading_map[*reading as usize];
            p.surface = surface_map[p.surface as usize];
            p.layer = layer_map[p.layer as usize];
        }
        // Group by (reading, surface, layer); the best record of each group comes first.
        raw.sort_unstable_by(|(ra, a), (rb, b)| {
            (ra, a.surface, a.layer)
                .cmp(&(rb, b.surface, b.layer))
                .then_with(|| b.weight.total_cmp(&a.weight))
                .then_with(|| b.confidence.total_cmp(&a.confidence))
                .then_with(|| a.rank.cmp(&b.rank))
                .then_with(|| a.kind.cmp(&b.kind))
        });
        raw.dedup_by(|(rb, b), (ra, a)| (*ra, a.surface, a.layer) == (*rb, b.surface, b.layer));

        let mut offsets = Vec::with_capacity(readings.len() + 1);
        offsets.push(0u32);
        let mut postings = Vec::with_capacity(raw.len());
        for rid in 0..readings.len() as u32 {
            while postings.len() < raw.len() && raw[postings.len()].0 == rid {
                postings.push(raw[postings.len()].1);
            }
            offsets.push(postings.len() as u32);
        }
        let reading_chars = readings.iter().map(|r| r.chars().count() as u32).collect();

        Self {
            readings,
            reading_chars,
            offsets,
            postings,
            surfaces,
            layers,
        }
    }

    /// Returns up to `limit` candidates for `reading`, best first.
    ///
    /// * Only entries whose layer is visible in `ctx` ([`crate::layer_visible`]) are considered.
    /// * Each surface appears at most once (its best-scoring visible record wins).
    /// * Order: score descending, then surface ascending (fully deterministic).
    /// * An empty `reading` or `limit == 0` yields no candidates.
    ///
    /// `reading` must already be a normalized hiragana reading (as produced by
    /// `kotoscope_core::kana::normalize_reading`); no normalization happens here.
    pub fn lookup(
        &self,
        reading: &str,
        mode: MatchMode,
        ctx: &ActiveContext,
        history: &dyn SelectionHistory,
        cfg: &RankingConfig,
        limit: usize,
    ) -> Vec<Candidate> {
        if reading.is_empty() || limit == 0 {
            return Vec::new();
        }
        let range = self.reading_range(reading, mode);
        if range.is_empty() {
            return Vec::new();
        }

        // Per-layer score contribution, `None` for layers hidden in this context.
        let layer_score: Vec<Option<f32>> = self
            .layers
            .iter()
            .map(|l| {
                crate::layer_visible(l, ctx)
                    .then(|| cfg.layer_scale * f32::from(cfg.priority(l.kind)) / 100.0)
            })
            .collect();
        let query_chars = reading.chars().count() as u32;

        let mut scored: Vec<Scored> = Vec::new();
        for rid in range {
            let text = &*self.readings[rid];
            let exact = text.len() == reading.len();
            let match_penalty = if exact {
                0.0
            } else {
                let extra = self.reading_chars[rid].saturating_sub(query_chars) as f32;
                cfg.prefix_penalty + cfg.prefix_length_penalty * extra
            };
            let span = self.offsets[rid] as usize..self.offsets[rid + 1] as usize;
            for (pid, p) in self.postings[span.clone()].iter().enumerate() {
                let Some(layer) = layer_score[p.layer as usize] else {
                    continue;
                };
                let surface = &*self.surfaces[p.surface as usize];
                let learned = history.count(text, surface);
                let role = match ctx.role {
                    Some(r) if role_kind_affinity(r, p.kind) => cfg.role_kind_boost,
                    _ => 0.0,
                };
                let score =
                    layer + cfg.entry_weight_scale * p.weight + cfg.confidence_scale * p.confidence
                        - cfg.reading_rank_penalty * f32::from(p.rank)
                        + cfg.learning_weight * (learned as f32).ln_1p()
                        + role
                        - match_penalty;
                scored.push(Scored {
                    score: finite(score),
                    surface: p.surface,
                    posting: (span.start + pid) as u32,
                    reading: rid as u32,
                });
            }
        }

        // Keep the best record per surface (ties: lower posting id, which is content-ordered).
        scored.sort_unstable_by(|a, b| {
            a.surface
                .cmp(&b.surface)
                .then_with(|| b.score.total_cmp(&a.score))
                .then_with(|| a.posting.cmp(&b.posting))
        });
        scored.dedup_by_key(|s| s.surface);

        // Surface ids are sorted like the strings, so this is "score desc, surface asc".
        let order = |a: &Scored, b: &Scored| -> Ordering {
            b.score
                .total_cmp(&a.score)
                .then_with(|| a.surface.cmp(&b.surface))
        };
        if scored.len() > limit {
            scored.select_nth_unstable_by(limit - 1, order);
            scored.truncate(limit);
        }
        scored.sort_unstable_by(order);

        scored
            .into_iter()
            .map(|s| {
                let p = &self.postings[s.posting as usize];
                let text = &*self.readings[s.reading as usize];
                Candidate {
                    surface: self.surfaces[s.surface as usize].to_string(),
                    reading: text.to_string(),
                    kind: p.kind,
                    layer: self.layers[p.layer as usize].clone(),
                    score: s.score,
                    exact: text.len() == reading.len(),
                }
            })
            .collect()
    }

    /// Number of indexed `(reading, surface, layer)` records after merging duplicates.
    pub fn len(&self) -> usize {
        self.postings.len()
    }

    /// `true` when nothing is indexed.
    pub fn is_empty(&self) -> bool {
        self.postings.is_empty()
    }

    /// Distinct layers present in the index, sorted by kind then scope.
    pub fn layers(&self) -> Vec<Layer> {
        self.layers.clone()
    }

    /// Indices into `readings` matching `query` under `mode`.
    fn reading_range(&self, query: &str, mode: MatchMode) -> Range<usize> {
        let start = self.readings.partition_point(|r| &**r < query);
        let rest = &self.readings[start..];
        let len = match mode {
            MatchMode::Exact => usize::from(rest.first().is_some_and(|r| &**r == query)),
            MatchMode::Prefix => rest.partition_point(|r| r.starts_with(query)),
        };
        start..start + len
    }
}

impl Default for CandidateIndex {
    fn default() -> Self {
        Self::build(Vec::new())
    }
}

impl fmt::Debug for CandidateIndex {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CandidateIndex")
            .field("readings", &self.readings.len())
            .field("records", &self.postings.len())
            .field("surfaces", &self.surfaces.len())
            .field("layers", &self.layers)
            .finish()
    }
}

/// Returns the provisional id of `value`, inserting it if new.
fn intern<K: std::hash::Hash + Eq>(ids: &mut HashMap<K, u32>, value: K) -> u32 {
    let next = ids.len() as u32;
    *ids.entry(value).or_insert(next)
}

/// Sorts interned values; returns them plus a map provisional id → sorted id.
fn sorted_table<K, T: From<K>>(
    ids: HashMap<K, u32>,
    cmp: impl Fn(&K, &K) -> Ordering,
) -> (Vec<T>, Vec<u32>) {
    let mut items: Vec<(K, u32)> = ids.into_iter().collect();
    items.sort_unstable_by(|a, b| cmp(&a.0, &b.0));
    let mut remap = vec![0u32; items.len()];
    let mut values = Vec::with_capacity(items.len());
    for (sorted, (value, provisional)) in items.into_iter().enumerate() {
        remap[provisional as usize] = sorted as u32;
        values.push(T::from(value));
    }
    (values, remap)
}

/// Clamps to `[0, 1]`, mapping NaN to 0.
fn unit(x: f32) -> f32 {
    if x.is_nan() {
        0.0
    } else {
        x.clamp(0.0, 1.0)
    }
}

/// Keeps scores finite so ordering stays meaningful even with odd configs.
fn finite(x: f32) -> f32 {
    if x.is_nan() {
        f32::MIN
    } else {
        x.clamp(f32::MIN, f32::MAX)
    }
}
