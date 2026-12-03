//! Evaluation helpers: Top-k accuracy of a [`ReadingGenerator`] on a gold set.

use crate::ReadingGenerator;
use kotoscope_core::kana::normalize_reading;

/// One gold item: surface, acceptable readings and a free-form category.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoldItem {
    /// Surface form.
    pub surface: String,
    /// Acceptable readings (hiragana).
    pub readings: Vec<String>,
    /// Category label (e.g. `en`, `acr`).
    pub category: String,
}

/// Parse `surface<TAB>reading[,reading...]<TAB>category` lines (`#` = comment).
pub fn parse_gold(text: &str) -> Vec<GoldItem> {
    text.lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .filter_map(|l| {
            let mut cols = l.split('\t');
            let surface = cols.next()?.trim().to_string();
            let readings: Vec<String> = cols
                .next()?
                .split(',')
                .filter_map(|r| normalize_reading(r).ok())
                .collect();
            let category = cols.next().unwrap_or("").trim().to_string();
            (!surface.is_empty()).then_some(GoldItem {
                surface,
                readings,
                category,
            })
        })
        .collect()
}

/// Top-1 / Top-3 hit counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Score {
    /// Number of items.
    pub total: usize,
    /// Items whose first candidate is acceptable.
    pub top1: usize,
    /// Items with an acceptable reading among the first three candidates.
    pub top3: usize,
    /// Items with no candidate at all.
    pub empty: usize,
}

impl Score {
    /// Top-1 accuracy in `[0, 1]` (0 for an empty set).
    pub fn top1_rate(&self) -> f64 {
        rate(self.top1, self.total)
    }
    /// Top-3 accuracy in `[0, 1]` (0 for an empty set).
    pub fn top3_rate(&self) -> f64 {
        rate(self.top3, self.total)
    }
}

/// Evaluate `generator` on `items`.
pub fn evaluate<'a>(
    generator: &ReadingGenerator,
    items: impl IntoIterator<Item = &'a GoldItem>,
) -> Score {
    let mut s = Score::default();
    for it in items {
        s.total += 1;
        let cands = generator.generate(&it.surface);
        let ok = |k: &str| it.readings.iter().any(|r| r == k);
        if cands.is_empty() {
            s.empty += 1;
        }
        if cands.first().is_some_and(|r| ok(&r.kana)) {
            s.top1 += 1;
        }
        if cands.iter().take(3).any(|r| ok(&r.kana)) {
            s.top3 += 1;
        }
    }
    s
}

fn rate(n: usize, total: usize) -> f64 {
    if total == 0 {
        0.0
    } else {
        n as f64 / total as f64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_and_score() {
        let items = parse_gold("# c\nRAG\tらぐ,あーるえーじー\tacr\nRust\tらすと\ten\n");
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].readings, ["らぐ", "あーるえーじー"]);
        let g = ReadingGenerator::new();
        let s = evaluate(&g, &items);
        assert_eq!(s.total, 2);
        assert_eq!(s.top1, 2);
        assert!((s.top1_rate() - 1.0).abs() < 1e-9);
        assert_eq!(Score::default().top3_rate(), 0.0);
    }
}
