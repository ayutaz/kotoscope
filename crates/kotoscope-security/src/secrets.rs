//! Detection of credential-like tokens in text.

use once_cell::sync::Lazy;
use regex::Regex;

static SECRET_TOKEN: Lazy<Regex> = Lazy::new(|| {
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
        r"|[0-9a-fA-F]{32,}",               // long hex (hashes, keys)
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
        if classes >= 3 && shannon_entropy(t) >= 4.0 {
            return true;
        }
    }
    false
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
        ] {
            assert!(looks_like_secret(t), "{t}");
        }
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
        ] {
            assert!(!looks_like_secret(t), "{t}");
        }
    }
}
