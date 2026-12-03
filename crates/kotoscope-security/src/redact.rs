//! Redaction of credentials in free text (commit messages, diffs, documents) before the text is
//! turned into dictionary candidates.

use crate::secrets::{looks_like_secret, SECRET_TOKEN};
use once_cell::sync::Lazy;
use regex::{Captures, Regex};
use std::borrow::Cow;

/// The text that replaces every redacted secret.
pub const REDACTED: &str = "[REDACTED]";

/// Replace secrets in `text` with [`REDACTED`].
///
/// Redacted, in this order:
/// 1. `-----BEGIN ... PRIVATE KEY-----` blocks up to the matching `-----END ...-----` line, or to
///    the end of the text when the block is not terminated (fail safe). Works on diffs too.
/// 2. Passwords in URLs (`https://<user>:<password>@<host>`).
/// 3. Values assigned to secret-named keys: `password=...`, `API_KEY: ...`, `"token": "..."`,
///    `client_secret = '...'`, `Authorization: Bearer ...`, `パスワード：...`. The key and the
///    quotes are kept; only the value is replaced.
/// 4. Stand-alone tokens for which [`crate::looks_like_secret`] is true (AWS, GitHub, GitLab,
///    Slack, Google and `sk-` keys, JWTs, long hex strings, high-entropy strings).
///
/// Returns [`Cow::Borrowed`] when nothing was redacted. Never panics.
pub fn redact_secrets(text: &str) -> Cow<'_, str> {
    let mut out = Cow::Borrowed(text);
    for pass in [
        redact_private_keys as fn(&str) -> Option<String>,
        redact_url_passwords,
        redact_assignments,
        redact_tokens,
    ] {
        if let Some(changed) = pass(&out) {
            out = Cow::Owned(changed);
        }
    }
    out
}

/// PEM / OpenSSH / PGP private key blocks; an unterminated block runs to the end of the text.
static PRIVATE_KEY_BLOCK: Lazy<Regex> = Lazy::new(|| {
    Regex::new(
        r"(?s)-----BEGIN [A-Z0-9 ]*PRIVATE KEY[A-Z ]*-----.*?(?:-----END [A-Z0-9 ]*-----|\z)",
    )
    .expect("valid regex")
});

/// `scheme://<user>:<password>@` — group `pass` is the password.
static URL_PASSWORD: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)(?P<head>\b[a-z][a-z0-9+.\-]*://[^\s:/@]+:)(?P<pass>[^\s@/]+)@")
        .expect("valid regex")
});

/// `<secret-named key><sep><value>`. The key must *end* with a secret word, so that
/// `tokenizer: fix` or `max_tokens: 100` are left alone.
static SECRET_ASSIGNMENT: Lazy<Regex> = Lazy::new(|| {
    Regex::new(concat!(
        r"(?i)(?P<head>",
        r"[A-Za-z0-9_.\-]*",
        r"(?:pass(?:word|wd|phrase)|pwd|secret|token|authorization|credentials?",
        r"|(?:api|access|private|secret|signing|encryption|master|client)[_.\-]?key",
        r"|secret[_.\-]?key[_.\-]?base|client[_.\-]?secret",
        r"|パスワード|暗証番号)",
        r#"["']?[ \t　]*(?:=>|:=|=|:|：)[ \t　]*)"#,
        r"(?P<value>",
        r#""(?:[^"\\\n]|\\.)*""#,
        r"|'[^'\n]*'",
        r"|\[REDACTED\]",
        r#"|["']?(?:(?:bearer|basic|token)[ \t]+)?[^\s,;'`}&\x22]+"#,
        r")",
    ))
    .expect("valid regex")
});

/// Runs of characters that can form a token. `.` is included so that JWTs stay whole.
static TOKEN_RUN: Lazy<Regex> = Lazy::new(|| Regex::new(r"[A-Za-z0-9_.\-]+").expect("valid regex"));

fn redact_private_keys(text: &str) -> Option<String> {
    replace_if_changed(&PRIVATE_KEY_BLOCK, text, |_| REDACTED.to_string())
}

fn redact_url_passwords(text: &str) -> Option<String> {
    replace_if_changed(&URL_PASSWORD, text, |c| {
        format!("{}{REDACTED}@", &c["head"])
    })
}

fn redact_assignments(text: &str) -> Option<String> {
    let mut changed = false;
    let out = SECRET_ASSIGNMENT.replace_all(text, |c: &Captures<'_>| {
        let head = &c["head"];
        let value = &c["value"];
        let quoted = value.len() >= 2
            && ((value.starts_with('"') && value.ends_with('"'))
                || (value.starts_with('\'') && value.ends_with('\'')));
        let inner = if quoted {
            &value[1..value.len() - 1]
        } else {
            value
        };
        if inner.is_empty() || inner == REDACTED {
            return format!("{head}{value}");
        }
        changed = true;
        if quoted {
            let q = &value[..1];
            format!("{head}{q}{REDACTED}{q}")
        } else {
            format!("{head}{REDACTED}")
        }
    });
    changed.then(|| out.into_owned())
}

fn redact_tokens(text: &str) -> Option<String> {
    let mut ranges: Vec<(usize, usize)> = Vec::new();
    for m in TOKEN_RUN.find_iter(text) {
        let run = m.as_str();
        let trimmed = run.trim_matches('.');
        if trimmed.is_empty() {
            continue;
        }
        let base = m.start() + (run.len() - run.trim_start_matches('.').len());
        if SECRET_TOKEN.is_match(trimmed) || (!trimmed.contains('.') && looks_like_secret(trimmed))
        {
            ranges.push((base, base + trimmed.len()));
            continue;
        }
        if trimmed.contains('.') {
            let mut offset = base;
            for piece in trimmed.split('.') {
                if looks_like_secret(piece) {
                    ranges.push((offset, offset + piece.len()));
                }
                offset += piece.len() + 1;
            }
        }
    }
    if ranges.is_empty() {
        return None;
    }
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    for (start, end) in ranges {
        out.push_str(&text[last..start]);
        out.push_str(REDACTED);
        last = end;
    }
    out.push_str(&text[last..]);
    Some(out)
}

fn replace_if_changed(
    re: &Regex,
    text: &str,
    rep: impl Fn(&Captures<'_>) -> String,
) -> Option<String> {
    match re.replace_all(text, |c: &Captures<'_>| rep(c)) {
        Cow::Borrowed(_) => None,
        Cow::Owned(s) => Some(s),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(s: &str) -> String {
        redact_secrets(s).into_owned()
    }

    #[test]
    fn text_without_secrets_is_borrowed() {
        for s in [
            "",
            "feat: tokenizer の境界判定を修正",
            "fix(auth): ログイン画面の文言を変更",
            "PostgreSQL と Kubernetes の設定を更新 (#123)",
            "AbstractSingletonProxyFactoryBean を削除",
            "risk-assessment-for-production-systems",
            "author: yousan",
            "max_tokens: 100",
            "パスワードを変更する画面を追加",
            "see https://example.com/docs/a.html",
        ] {
            assert!(matches!(redact_secrets(s), Cow::Borrowed(_)), "{s}");
        }
    }

    #[test]
    fn private_key_blocks() {
        let s = "before\n-----BEGIN RSA PRIVATE KEY-----\nMIIEow\nIBAAK\n-----END RSA PRIVATE KEY-----\nafter";
        assert_eq!(r(s), "before\n[REDACTED]\nafter");
        let s =
            "x -----BEGIN OPENSSH PRIVATE KEY-----\nb3Blbn\n-----END OPENSSH PRIVATE KEY----- y";
        assert_eq!(r(s), "x [REDACTED] y");
        let s = "-----BEGIN PGP PRIVATE KEY BLOCK-----\nlQOY\n-----END PGP PRIVATE KEY BLOCK-----";
        assert_eq!(r(s), "[REDACTED]");
        let s = "-----BEGIN ENCRYPTED PRIVATE KEY-----\nabc\n-----END ENCRYPTED PRIVATE KEY-----";
        assert_eq!(r(s), "[REDACTED]");
    }

    #[test]
    fn unterminated_private_key_is_redacted_to_the_end() {
        let s = "msg\n-----BEGIN PRIVATE KEY-----\nMIIEvQIBADANBgkqhkiG9w0BAQEFAASC\nmore";
        assert_eq!(r(s), "msg\n[REDACTED]");
    }

    #[test]
    fn private_key_in_a_diff() {
        let s = "+++ b/key.pem\n+-----BEGIN EC PRIVATE KEY-----\n+MHcCAQEE\n+-----END EC PRIVATE KEY-----\n context";
        assert_eq!(r(s), "+++ b/key.pem\n+[REDACTED]\n context");
    }

    #[test]
    fn public_keys_and_certificates_are_kept() {
        let s = "-----BEGIN PUBLIC KEY-----\nabc\n-----END PUBLIC KEY-----";
        assert_eq!(r(s), s);
        let s = "-----BEGIN CERTIFICATE-----\nabc\n-----END CERTIFICATE-----";
        assert_eq!(r(s), s);
    }

    #[test]
    fn secret_assignments() {
        let cases = [
            ("password=hunter2", "password=[REDACTED]"),
            (
                "DB_PASSWORD = hunter2 # prod",
                "DB_PASSWORD = [REDACTED] # prod",
            ),
            ("API_KEY: abc123", "API_KEY: [REDACTED]"),
            (
                r#"{"token": "abc", "user": "a"}"#,
                r#"{"token": "[REDACTED]", "user": "a"}"#,
            ),
            (
                r#"{"token":"a\"b","x":1}"#,
                r#"{"token":"[REDACTED]","x":1}"#,
            ),
            ("client_secret = 'p q'", "client_secret = '[REDACTED]'"),
            (
                "export AWS_SECRET_ACCESS_KEY=wJalrXUtnFEMI/K7MDENG",
                "export AWS_SECRET_ACCESS_KEY=[REDACTED]",
            ),
            ("const apiKey := \"x\"", "const apiKey := \"[REDACTED]\""),
            ("githubToken: ghx", "githubToken: [REDACTED]"),
            ("Authorization: Bearer abc.def", "Authorization: [REDACTED]"),
            ("passphrase => s3cr3t;", "passphrase => [REDACTED];"),
            ("?access_token=abc&x=1", "?access_token=[REDACTED]&x=1"),
            ("--password=abc", "--password=[REDACTED]"),
            ("SECRET_KEY_BASE=abc", "SECRET_KEY_BASE=[REDACTED]"),
            ("パスワード：ひみつ です", "パスワード：[REDACTED] です"),
            ("暗証番号: 1234", "暗証番号: [REDACTED]"),
        ];
        for (input, want) in cases {
            assert_eq!(r(input), want, "{input}");
        }
    }

    #[test]
    fn empty_and_already_redacted_values_are_untouched() {
        for s in [
            "password=",
            "password: \"\"",
            "password=[REDACTED]",
            "token: \"[REDACTED]\"",
        ] {
            assert!(matches!(redact_secrets(s), Cow::Borrowed(_)), "{s}");
        }
    }

    #[test]
    fn url_credentials() {
        assert_eq!(
            r("git clone https://user:p4ss@github.com/a/b.git"),
            "git clone https://user:[REDACTED]@github.com/a/b.git"
        );
        let s = "mailto:someone@example.com";
        assert_eq!(r(s), s);
    }

    #[test]
    fn known_tokens_in_text() {
        let cases = [
            "AKIAIOSFODNN7EXAMPLE",
            "ghp_0123456789abcdefghijABCDEFGHIJklmnop",
            "sk-proj-abcdefghijklmnopqrstuvwxyz0123",
            "xoxb-123456789012-abcdefghijkl",
            "AIzaSyA1234567890abcdefghijklmnopqrstuv",
            "glpat-abcdefghij0123456789",
            "d41d8cd98f00b204e9800998ecf8427e",
            "0x4c0883a69102937d6231471b5dbb6204fe5129617082792ae468d01a3f362318",
            "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.dozjgNryP4J3jVmNHl0w5N_XgL0n3I9PlFUP0THsR8U",
        ];
        for t in cases {
            let s = format!("誤って {t} をコミットした。");
            assert_eq!(r(&s), "誤って [REDACTED] をコミットした。", "{t}");
            let s = format!("({t}).");
            assert_eq!(r(&s), "([REDACTED]).", "{t}");
        }
    }

    #[test]
    fn token_glued_to_a_dotted_name() {
        assert_eq!(
            r("config.AKIAIOSFODNN7EXAMPLE.bak"),
            "config.[REDACTED].bak"
        );
    }

    #[test]
    fn token_like_substrings_of_words_are_kept() {
        for s in [
            "task-abcdefghijklmnopqrstuvwxyz",
            "subtask-glpat-abcdefghij0123456789",
            "v1.2.3AbstractSingletonProxyFactoryBean",
        ] {
            assert_eq!(r(s), s);
        }
    }
}
