//! Detection of credential-like tokens in text.

use once_cell::sync::Lazy;
use regex::Regex;

pub(crate) static SECRET_TOKEN: Lazy<Regex> = Lazy::new(|| {
    Regex::new(concat!(
        r"^(?:",
        r"AKIA[0-9A-Z]{16}",                // AWS access key id
        r"|ASIA[0-9A-Z]{16}",               // AWS temp key id
        r"|gh[pousr]_[A-Za-z0-9]{30,}",     // GitHub tokens
        r"|github_pat_[A-Za-z0-9_]{30,}",   // GitHub fine-grained PAT
        r"|glpat-[A-Za-z0-9_\-]{20,}",      // GitLab PAT
        r"|sk-[A-Za-z0-9_\-]{20,}",         // OpenAI / Anthropic style keys
        r"|xox[abposr]-[A-Za-z0-9\-]{10,}", // Slack tokens
        r"|AIza[0-9A-Za-z_\-]{35}",         // Google API key
        r"|eyJ[A-Za-z0-9_\-]{10,}\.[A-Za-z0-9_\-]{10,}\.[A-Za-z0-9_\-]{10,}", // JWT
        r"|(?:0x)?[0-9a-fA-F]{32,}",        // long hex (hashes, keys), optional 0x
        r")$"
    ))
    .expect("valid regex")
});

/// `true` if `token` looks like a credential or an opaque secret and must not become a term.
///
/// Combines known token formats with a Shannon-entropy heuristic for long mixed strings.
pub fn looks_like_secret(token: &str) -> bool {
    let t = token.trim();
    if t.len() < 16 {
        return false;
    }
    if SECRET_TOKEN.is_match(t) {
        return true;
    }
    if t.len() >= 24 && !t.contains(char::is_whitespace) {
        let classes = [
            t.chars().any(|c| c.is_ascii_lowercase()),
            t.chars().any(|c| c.is_ascii_uppercase()),
            t.chars().any(|c| c.is_ascii_digit()),
        ]
        .iter()
        .filter(|b| **b)
        .count();
        if classes >= 3 && shannon_entropy(t) >= 4.0 && word_ratio(t) < MAX_WORD_RATIO {
            return true;
        }
    }
    false
}

/// Above this share of characters in lowercase runs of 3+, a string reads as words
/// (`AbstractSingletonProxyFactoryBean2`), not as random data.
///
/// Measured on random base62 strings that pass the entropy check, fewer than 0.01% (length
/// 32) reach 0.6, so the exception almost never hides a real random secret. Identifiers made
/// mostly of acronyms and digits (`HTTPServer2ConfigJSON...`) stay below it and are treated as
/// secrets: fail safe.
const MAX_WORD_RATIO: f64 = 0.6;

/// Share of characters that belong to lowercase ASCII runs of length 3 or more.
///
/// Identifiers are made of words (`Singleton`, `Factory`), so most of their characters sit in
/// long lowercase runs. In random base62 data lowercase runs are short.
fn word_ratio(s: &str) -> f64 {
    let (mut in_words, mut run, mut n) = (0usize, 0usize, 0usize);
    for c in s.chars().chain(std::iter::once(' ')) {
        if c.is_ascii_lowercase() {
            run += 1;
        } else {
            if run >= 3 {
                in_words += run;
            }
            run = 0;
        }
        n += 1;
    }
    let n = n - 1; // the sentinel
    if n == 0 {
        0.0
    } else {
        in_words as f64 / n as f64
    }
}

/// Shannon entropy in bits per character.
pub fn shannon_entropy(s: &str) -> f64 {
    let mut counts = std::collections::HashMap::new();
    let mut n = 0usize;
    for c in s.chars() {
        *counts.entry(c).or_insert(0usize) += 1;
        n += 1;
    }
    if n == 0 {
        return 0.0;
    }
    counts
        .values()
        .map(|&c| {
            let p = c as f64 / n as f64;
            -p * p.log2()
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_known_token_formats() {
        for t in [
            "AKIAIOSFODNN7EXAMPLE",
            "ghp_0123456789abcdefghijABCDEFGHIJklmnop",
            "sk-proj-abcdefghijklmnopqrstuvwxyz0123",
            "xoxb-123456789012-abcdefghijkl",
            "AIzaSyA1234567890abcdefghijklmnopqrstuv",
            "d41d8cd98f00b204e9800998ecf8427e",
            "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.dozjgNryP4J3jVmNHl0w5N_XgL0n3I9PlFUP0THsR8U",
            "Zx8q2LmP4vN7rT1yW9kB3cD6fG0hJ5sA",
            "0x4c0883a69102937d6231471b5dbb6204fe5129617082792ae468d01a3f362318",
            "q8Wn3ZrT5vKp2LxY7mBc4HdJ9sFg6RaE",
        ] {
            assert!(looks_like_secret(t), "{t}");
        }
    }

    #[test]
    fn acronym_heavy_identifiers_with_digits_are_treated_as_secrets() {
        // Known limitation, fail safe: few long lowercase runs look like random data.
        assert!(looks_like_secret("HTTPServer2ConfigJSONParserV3Builder"));
    }

    #[test]
    fn word_ratio_basics() {
        assert_eq!(word_ratio(""), 0.0);
        assert_eq!(word_ratio("abc"), 1.0);
        assert_eq!(word_ratio("aBcD"), 0.0);
        assert_eq!(word_ratio("ab1cde"), 0.5);
    }

    #[test]
    fn ignores_normal_terms() {
        for t in [
            "PostgreSQL",
            "Kubernetes",
            "llama.cpp",
            "GitHubActions",
            "useStateWithLocalStorage",
            "kotoscope-dictionary",
            "AbstractSingletonProxyFactoryBean",
            "ReadingGeneratorConfig",
            "3AbstractSingletonProxyFactoryBean",
            "useStateWithLocalStorage2Hook",
        ] {
            assert!(!looks_like_secret(t), "{t}");
        }
    }
}
