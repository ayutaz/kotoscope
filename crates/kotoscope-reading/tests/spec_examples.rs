//! Examples from the KotoScope specification and API contract tests.

use kotoscope_core::kana::is_valid_reading;
use kotoscope_core::ReadingSource;
use kotoscope_reading::{Method, ReadingGenerator};

fn top1(g: &ReadingGenerator, s: &str) -> String {
    g.generate(s)
        .first()
        .map(|r| r.kana.clone())
        .unwrap_or_default()
}

#[test]
fn specification_examples_top1() {
    let g = ReadingGenerator::new();
    let cases = [
        ("PostgreSQL", "ぽすとぐれすきゅーえる"),
        ("Kubernetes", "くばねてす"),
        ("ONNX", "おにっくす"),
        ("llama.cpp", "らましーぴーぴー"),
        ("piper-plus", "ぱいぱーぷらす"),
        ("Claude Code", "くろーどこーど"),
        ("GitHub Actions", "ぎっとはぶあくしょんず"),
        ("RAG", "らぐ"),
        ("Zero-Shot", "ぜろしょっと"),
        ("CoreML", "こあえむえる"),
    ];
    for (s, k) in cases {
        assert_eq!(top1(&g, s), k, "{s}: {:?}", g.generate_with_trace(s));
    }
}

#[test]
fn compound_examples_are_built_from_parts() {
    let g = ReadingGenerator::new();
    for s in [
        "llama.cpp",
        "piper-plus",
        "Claude Code",
        "GitHub Actions",
        "Zero-Shot",
        "CoreML",
    ] {
        let (_, trace) = &g.generate_with_trace(s)[0];
        let spoken = trace.parts.iter().filter(|p| !p.kana.is_empty()).count();
        assert!(spoken >= 2, "{s} should be segmented: {trace:?}");
    }
}

#[test]
fn multiple_readings_are_kept() {
    let g = ReadingGenerator::new();
    let kanas = |s: &str| {
        g.generate(s)
            .into_iter()
            .map(|r| r.kana)
            .collect::<Vec<_>>()
    };
    assert_eq!(&kanas("SQL")[..2], ["えすきゅーえる", "しーくぇる"]);
    assert!(kanas("Azure").contains(&"あずーる".to_string()));
    assert!(kanas("GIF").contains(&"ぎふ".to_string()));
}

#[test]
fn symbols_and_numbers() {
    let g = ReadingGenerator::new();
    assert_eq!(top1(&g, "C++"), "しーぷらすぷらす");
    assert_eq!(top1(&g, "C#"), "しーしゃーぷ");
    assert_eq!(top1(&g, "F#"), "えふしゃーぷ");
    assert_eq!(top1(&g, "v2"), "ぶいつー");
    assert_eq!(top1(&g, "GPT-4"), "じーぴーてぃーふぉー");
    assert_eq!(top1(&g, "GPT-4o"), "じーぴーてぃーふぉーおー");
    assert_eq!(top1(&g, "Python3"), "ぱいそんすりー");
    assert_eq!(top1(&g, "Next.js"), "ねくすとじぇいえす");
    assert_eq!(top1(&g, "R&D"), "あーるあんどでぃー");
    assert_eq!(top1(&g, "2024"), "にせんにじゅうよん");
    assert!(g
        .generate("GPT-4")
        .iter()
        .any(|r| r.kana == "じーぴーてぃーよん"));
    // "dot" is a low-ranked alternative: look further down the list
    let wide = ReadingGenerator::new().with_max_candidates(8);
    assert!(wide
        .generate("Next.js")
        .iter()
        .any(|r| r.kana == "ねくすとどっとじぇいえす"));
}

#[test]
fn acronyms_spell_and_prefer_lexicon_pronunciation() {
    let g = ReadingGenerator::new();
    let r = g.generate("RAG");
    assert_eq!(r[0].kana, "らぐ");
    assert_eq!(r[0].source, ReadingSource::Lexicon);
    assert!(r
        .iter()
        .any(|x| x.kana == "あーるえーじー" && x.source == ReadingSource::Spelling));
    let r = g.generate("XQZW");
    assert_eq!(r[0].kana, "えっくすきゅーぜっとだぶりゅー");
    assert_eq!(r[0].source, ReadingSource::Spelling);
}

#[test]
fn romaji_and_english_words() {
    let g = ReadingGenerator::new().with_methods(kotoscope_reading::Methods {
        lexicon: false,
        ..Default::default()
    });
    let r = g.generate("omotenashi");
    assert_eq!(r[0].kana, "おもてなし");
    assert_eq!(r[0].source, ReadingSource::Romaji);
}

#[cfg(feature = "embedded-cmudict")]
#[test]
fn english_words_use_the_embedded_pronunciation_dictionary() {
    let g = ReadingGenerator::new().with_methods(kotoscope_reading::Methods {
        lexicon: false,
        ..Default::default()
    });
    let r = g.generate("server");
    assert_eq!(r[0].kana, "さーばー");
    assert_eq!(r[0].source, ReadingSource::Phoneme);
}

#[test]
fn user_supplied_pronunciation_dictionary() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("cmudict.dict");
    std::fs::write(&path, ";;; test\nzorblax Z AO1 R B L AE2 K S\n").unwrap();
    let dict = kotoscope_reading::PhonemeDict::from_path(&path).unwrap();
    let g = ReadingGenerator::new().with_phoneme_dict(dict);
    let r = g.generate("zorblax");
    assert_eq!(r[0].kana, "ぞーぶらっくす");
    assert_eq!(r[0].source, ReadingSource::Phoneme);
    let empty = dir.path().join("empty.dict");
    std::fs::write(&empty, "").unwrap();
    assert!(kotoscope_reading::PhonemeDict::from_path(&empty).is_err());
    assert!(kotoscope_reading::PhonemeDict::from_path(&dir.path().join("missing")).is_err());
}

#[test]
fn japanese_input() {
    let g = ReadingGenerator::new();
    assert_eq!(top1(&g, "クバネテス"), "くばねてす");
    assert_eq!(top1(&g, "ひらがな"), "ひらがな");
    assert_eq!(top1(&g, "Claudeさん"), "くろーどさん");
    assert!(g.generate("漢字").is_empty());
    assert!(g.generate("GitHub連携").is_empty());
    assert!(g.generate("").is_empty());
    assert!(g.generate("--").is_empty());
}

#[test]
fn overrides_come_first() {
    let g = ReadingGenerator::new()
        .with_overrides([("Kubernetes".to_string(), vec!["けーはちえす".to_string()])]);
    let r = g.generate("Kubernetes");
    assert_eq!(r[0].kana, "けーはちえす");
    assert_eq!(r[0].source, ReadingSource::User);
    assert!(r.iter().any(|x| x.kana == "くばねてす"));
    // overrides also apply inside compounds
    let g = ReadingGenerator::new()
        .with_overrides([("kotoscope".to_string(), vec!["コトスコープ".to_string()])]);
    assert_eq!(top1(&g, "KotoScope CLI"), "ことすこーぷしーえるあい");
}

#[test]
fn contract_sorted_unique_bounded_valid() {
    let g = ReadingGenerator::new();
    for s in [
        "SQL",
        "Azure",
        "useState",
        "XMLHttpRequest",
        "GPT-4o",
        "ES2024",
        "a",
        "I",
    ] {
        let rs = g.generate(s);
        assert!(!rs.is_empty(), "{s}");
        assert!(rs.len() <= ReadingGenerator::DEFAULT_MAX_CANDIDATES);
        for w in rs.windows(2) {
            assert!(w[0].confidence >= w[1].confidence, "{s}: {rs:?}");
        }
        let mut k: Vec<_> = rs.iter().map(|r| &r.kana).collect();
        k.sort();
        k.dedup();
        assert_eq!(k.len(), rs.len(), "{s}: duplicates");
        assert!(rs.iter().all(|r| is_valid_reading(&r.kana)));
    }
    assert_eq!(
        ReadingGenerator::new()
            .with_max_candidates(1)
            .generate("SQL")
            .len(),
        1
    );
}

#[test]
fn trace_explains_parts() {
    let g = ReadingGenerator::new();
    let (r, t) = &g.generate_with_trace("llama.cpp")[0];
    assert_eq!(r.kana, "らましーぴーぴー");
    let surfaces: Vec<_> = t.parts.iter().map(|p| p.surface.as_str()).collect();
    assert_eq!(surfaces, ["llama", ".", "cpp"]);
    assert_eq!(t.parts[1].method, Method::Silent);
    let joined: String = t.parts.iter().map(|p| p.kana.as_str()).collect();
    assert_eq!(joined, r.kana);
}
