//! Method-by-method Top-1 / Top-3 accuracy on the development set of words that are
//! not in the built-in lexicon (`tests/fixtures/dev_unseen.tsv`).
//!
//! ```sh
//! cargo run -p kotoscope-reading --example eval_dev --release [-- --misses]
//! ```

use kotoscope_reading::eval::{evaluate, parse_gold, GoldItem};
use kotoscope_reading::{Methods, ReadingGenerator};
use std::collections::BTreeMap;

const DEV: &str = include_str!("../tests/fixtures/dev_unseen.tsv");

fn main() {
    let show_misses = std::env::args().any(|a| a == "--misses");
    let items = parse_gold(DEV);
    let off = Methods {
        lexicon: false,
        ..Methods::NONE
    };
    let configs: [(&str, Methods); 6] = [
        ("rule", Methods { rule: true, ..off }),
        (
            "phoneme",
            Methods {
                phoneme: true,
                ..off
            },
        ),
        (
            "spelling",
            Methods {
                spelling: true,
                ..off
            },
        ),
        (
            "romaji",
            Methods {
                romaji: true,
                ..off
            },
        ),
        (
            "all - lexicon",
            Methods {
                lexicon: false,
                ..Methods::ALL
            },
        ),
        ("all", Methods::ALL),
    ];
    println!(
        "dev_unseen: {} items (none of them in the lexicon)",
        items.len()
    );
    println!(
        "{:<15} {:>7} {:>7} {:>7}",
        "method", "top1", "top3", "empty"
    );
    for (name, m) in configs {
        let g = ReadingGenerator::new().with_methods(m);
        let s = evaluate(&g, &items);
        println!(
            "{:<15} {:>6.1}% {:>6.1}% {:>7}",
            name,
            100.0 * s.top1_rate(),
            100.0 * s.top3_rate(),
            s.empty
        );
    }

    let g = ReadingGenerator::new().with_methods(Methods {
        lexicon: false,
        ..Methods::ALL
    });
    let mut by_cat: BTreeMap<&str, Vec<&GoldItem>> = BTreeMap::new();
    for it in &items {
        by_cat.entry(it.category.as_str()).or_default().push(it);
    }
    println!("\nall - lexicon, by category:");
    for (cat, its) in &by_cat {
        let s = evaluate(&g, its.iter().copied());
        println!(
            "{:<15} {:>6.1}% {:>6.1}%   (n={})",
            cat,
            100.0 * s.top1_rate(),
            100.0 * s.top3_rate(),
            s.total
        );
    }
    if show_misses {
        println!("\nTop-1 misses (all - lexicon):");
        for it in &items {
            let c: Vec<String> = g
                .generate(&it.surface)
                .into_iter()
                .map(|r| r.kana)
                .collect();
            if c.first().is_none_or(|k| !it.readings.contains(k)) {
                println!(
                    "  {:<16} gold={:<24} got={:?}",
                    it.surface,
                    it.readings.join(","),
                    c
                );
            }
        }
    }
}
