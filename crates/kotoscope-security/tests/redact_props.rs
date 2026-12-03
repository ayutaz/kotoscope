//! Property tests for `redact_secrets`.

use kotoscope_security::{looks_like_secret, redact_secrets, REDACTED};
use proptest::prelude::*;

fn known_token() -> impl Strategy<Value = String> {
    prop_oneof![
        "AKIA[0-9A-Z]{16}",
        "ASIA[0-9A-Z]{16}",
        "gh[pousr]_[A-Za-z0-9]{36}",
        "github_pat_[A-Za-z0-9_]{40,60}",
        "glpat-[A-Za-z0-9_-]{20,30}",
        "sk-[A-Za-z0-9_-]{20,48}",
        "xox[abposr]-[A-Za-z0-9-]{10,40}",
        "AIza[0-9A-Za-z_-]{35}",
        "[0-9a-f]{32,64}",
        "eyJ[A-Za-z0-9_-]{10,30}\\.[A-Za-z0-9_-]{10,30}\\.[A-Za-z0-9_-]{10,30}",
    ]
}

fn separator() -> impl Strategy<Value = &'static str> {
    prop::sample::select(vec![
        " ", "\n", "\t", "\"", "'", "=", ": ", "(", ")", "、", "。", ",", "/", "@", "<", ">", "　",
    ])
}

/// Benign words: no secret-like keys, no tokens.
fn benign_text() -> impl Strategy<Value = String> {
    let words = prop::sample::select(vec![
        "PostgreSQL",
        "Kubernetes",
        "llama.cpp",
        "の",
        "を",
        "設定",
        "変換",
        "辞書",
        "commit",
        "fix:",
        "feat(ime):",
        "README.md",
        "src/main.rs",
        "v1.2.3",
        "#123",
        "tokenizer",
        "author:",
        "業務",
        "コンテキスト",
        "AbstractSingletonProxyFactoryBean",
        "useState",
        "https://example.com/docs",
        "2026-12-03",
        "、",
        "。",
        "(",
        ")",
        "key",
        "value",
        "max_tokens:",
        "100",
        "パスワードを変更",
    ]);
    // Words are always separated: gluing e.g. a date to an acronym creates strings that the
    // entropy heuristic treats as secrets on purpose (fail safe, see README).
    let sep = prop::sample::select(vec![" ", "\n", "\t", "  "]);
    prop::collection::vec((words, sep), 0..40).prop_map(|v| {
        v.into_iter()
            .map(|(w, s)| format!("{w}{s}"))
            .collect::<String>()
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    #[test]
    fn never_panics_on_any_string(s in any::<String>()) {
        let _ = redact_secrets(&s);
    }

    #[test]
    fn never_panics_on_lossy_bytes(b in prop::collection::vec(any::<u8>(), 0..512)) {
        let s = String::from_utf8_lossy(&b);
        let _ = redact_secrets(&s);
    }

    #[test]
    fn known_tokens_never_survive(
        token in known_token(),
        prefix in any::<String>(),
        suffix in any::<String>(),
        s1 in separator(),
        s2 in separator(),
    ) {
        prop_assume!(looks_like_secret(&token));
        let text = format!("{prefix}{s1}{token}{s2}{suffix}");
        let out = redact_secrets(&text);
        prop_assert!(!out.contains(&token), "token survived in {:?}", out);
    }

    #[test]
    fn benign_text_is_unchanged(s in benign_text()) {
        let out = redact_secrets(&s);
        prop_assert_eq!(out.as_ref(), s.as_str());
    }

    #[test]
    fn kana_and_kanji_are_unchanged(s in "[ぁ-んァ-ヶ一-龠ー、。 \n]{0,200}") {
        let out = redact_secrets(&s);
        prop_assert_eq!(out.as_ref(), s.as_str());
    }

    #[test]
    fn redaction_is_idempotent(s in any::<String>(), token in known_token(), key in prop::sample::select(vec!["password", "API_KEY", "\"token\"", "secret"])) {
        let text = format!("{s} {key}: {token}\n{s}");
        let once = redact_secrets(&text).into_owned();
        prop_assert!(once.contains(REDACTED));
        let twice = redact_secrets(&once);
        prop_assert_eq!(twice.as_ref(), once.as_str());
    }
}
