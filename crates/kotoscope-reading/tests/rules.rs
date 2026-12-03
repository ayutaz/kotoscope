//! Generator-level reading rules (see the README section "読みの規則と表記の方針").
//!
//! The words used here are chosen to exercise each rule in general; they are not taken
//! from benchmark gold data.

use kotoscope_reading::ReadingGenerator;

fn kanas(g: &ReadingGenerator, s: &str) -> Vec<String> {
    g.generate(s).into_iter().map(|r| r.kana).collect()
}

fn top1(g: &ReadingGenerator, s: &str) -> String {
    kanas(g, s).into_iter().next().unwrap_or_default()
}

fn top3(g: &ReadingGenerator, s: &str) -> Vec<String> {
    kanas(g, s).into_iter().take(3).collect()
}

/// Loanwords from -er / -or / -ar keep the final long vowel first (外来語の表記, 1991;
/// the JIS-style short form stays as a lower candidate).
#[test]
fn agent_nouns_prefer_the_final_long_vowel() {
    let g = ReadingGenerator::new();
    for (s, long, short) in [
        ("browser", "ぶらうざー", "ぶらうざ"),
        ("parameter", "ぱらめーたー", "ぱらめーた"),
        ("Scheduler", "すけじゅーらー", "すけじゅーら"),
        ("adapter", "あだぷたー", "あだぷた"),
    ] {
        let c = top3(&g, s);
        assert_eq!(c.first().map(String::as_str), Some(long), "{s}: {c:?}");
        assert!(c.iter().any(|k| k == short), "{s}: {c:?}");
    }
}

/// The first word of a lowerCamelCase identifier is a verb (`useMemo`, `closeModal`), so
/// words whose noun and verb differ only in a final s / z take the verb reading there.
#[test]
fn leading_camel_case_word_reads_as_a_verb() {
    let g = ReadingGenerator::new();
    assert!(
        top1(&g, "useMemo").starts_with("ゆーず"),
        "{:?}",
        kanas(&g, "useMemo")
    );
    assert!(
        top1(&g, "closeDialog").starts_with("くろーず"),
        "{:?}",
        kanas(&g, "closeDialog")
    );
    // not in verb position: the noun reading stays first
    assert!(
        top1(&g, "use case").starts_with("ゆーす"),
        "{:?}",
        kanas(&g, "use case")
    );
    assert!(
        top1(&g, "UseCase").starts_with("ゆーす"),
        "{:?}",
        kanas(&g, "UseCase")
    );
    assert_eq!(top1(&g, "use"), "ゆーす");
}

/// `App` in a compound or product name is あっぷ (App Store, App Engine); あぷり stays a candidate.
#[test]
fn app_reads_appu_first() {
    let g = ReadingGenerator::new();
    assert_eq!(top1(&g, "AppDelegate").get(..9), Some("あっぷ"));
    assert!(
        top3(&g, "App").iter().any(|k| k == "あぷり"),
        "{:?}",
        kanas(&g, "App")
    );
}

/// J is spelled じぇい first and じぇー second, consistently in the spelling table and
/// in lexicon acronyms.
#[test]
fn letter_j_reads_jei_first() {
    let g = ReadingGenerator::new();
    let c = top3(&g, "JPA");
    assert_eq!(
        c.first().map(String::as_str),
        Some("じぇいぴーえー"),
        "{c:?}"
    );
    assert!(c.iter().any(|k| k == "じぇーぴーえー"), "{c:?}");
    for s in ["JVM", "JDK", "JS"] {
        let c = top3(&g, s);
        assert!(c[0].starts_with("じぇい"), "{s}: {c:?}");
        assert!(c.iter().any(|k| k.starts_with("じぇー")), "{s}: {c:?}");
    }
}

/// A `v` that is not next to a `b` in the surface may be typed with ゔ (vi → ゔぃ), so the
/// ゔ form is offered after the ば-row form.
#[test]
fn v_gets_a_vu_variant_after_the_ba_row_form() {
    let g = ReadingGenerator::new();
    for (s, ba, vu) in [
        ("vector", "べくとる", "ゔぇくとる"),
        ("Vulkan", "ばるかん", "ゔぁるかん"),
        ("Vitest", "びてすと", "ゔぃてすと"),
    ] {
        let c = top3(&g, s);
        assert_eq!(c.first().map(String::as_str), Some(ba), "{s}: {c:?}");
        assert!(c.iter().any(|k| k == vu), "{s}: {c:?}");
    }
    // spelled letters and surfaces that also contain b are left alone
    assert!(kanas(&g, "VM").iter().all(|k| !k.contains('ゔ')));
    assert!(kanas(&g, "obvious").iter().all(|k| !k.contains('ゔ')));
    // びゅ (view) has no natural ゔ form
    assert!(kanas(&g, "preview").iter().all(|k| !k.contains("ゔゅ")));
}

/// A word that starts with a consonant pair that cannot begin an English word, followed by
/// a known word, is an abbreviation + word (`tsconfig` = TS + config).
#[test]
fn unpronounceable_prefix_is_spelled() {
    let g = ReadingGenerator::new();
    for (s, k) in [
        ("tsdoc", "てぃーえすどっく"),
        ("jsfiddle", "じぇいえすふぃどる"),
        ("rslint", "あーるえすりんと"),
    ] {
        assert_eq!(top1(&g, s), k, "{s}: {:?}", g.generate_with_trace(s));
    }
    // a valid onset is not split
    assert_eq!(top1(&g, "string"), "すとりんぐ");
}

/// The prefix pre- is ぷれ or ぷり (プレビュー / プリフェッチ); both are offered for derived words.
#[test]
fn prefix_pre_offers_both_readings() {
    let g = ReadingGenerator::new();
    let c = top3(&g, "preload");
    assert!(c.iter().any(|k| k == "ぷりろーど"), "{c:?}");
    assert!(c.iter().any(|k| k == "ぷれろーど"), "{c:?}");
}
