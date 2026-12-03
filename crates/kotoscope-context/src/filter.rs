//! Noise filtering: rejects tokens that must never become IME terms
//! (generic words, numbers, hashes, UUIDs, URLs, e-mail addresses, paths, secrets...).

use crate::lexicon::{is_file_extension, is_ja_stopword, is_programming_noun_only, is_stopword};
use crate::split::split_identifier;
use once_cell::sync::Lazy;
use regex::Regex;

/// Maximum length (chars) of an ASCII term. Longer identifiers are never typed by hand.
pub(crate) const MAX_ASCII_CHARS: usize = 40;
/// Maximum length (chars) of a term that contains non-ASCII characters.
pub(crate) const MAX_CJK_CHARS: usize = 24;
/// Maximum number of words of a term.
const MAX_WORDS: usize = 6;

/// Why a surface was rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Noise {
    TooShort,
    TooLong,
    Numeric,
    Hash,
    Uuid,
    Url,
    Email,
    Path,
    Secret,
    Generic,
    /// An identifier made of general words (`useState`, `client:load`, `import.meta.env`):
    /// noise unless the corpus documents it as a name (see `aggregate`).
    GenericIdentifier,
}

static NUMERIC: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"^(?:[+-]?\d[\d.,_:/\-]*|[vV]\d+(?:\.\d+)*[A-Za-z0-9.\-+]*|0[xX][0-9a-fA-F]+|#[0-9a-fA-F]{3,8})$")
        .expect("valid regex")
});
static HASH: Lazy<Regex> = Lazy::new(|| Regex::new(r"^[0-9a-f]{7,64}$").expect("valid regex"));
static UUID: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"^[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}$")
        .expect("valid regex")
});
static DOMAIN: Lazy<Regex> = Lazy::new(|| {
    Regex::new(
        r"(?i)^(?:[a-z0-9-]+\.)+(?:com|org|net|edu|gov|jp|co\.jp|ne\.jp|or\.jp|ac\.jp|go\.jp)$",
    )
    .expect("valid regex")
});
static SLASH_ACRONYM: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"^[A-Z]{1,5}(?:/[A-Z]{1,5})+$").expect("valid regex"));

/// Returns why `surface` is noise, or `None` if it may become a term.
pub(crate) fn noise_reason(surface: &str) -> Option<Noise> {
    let s = surface.trim();
    let n_chars = s.chars().count();
    let ascii = s.is_ascii();
    if s.chars().any(char::is_control) || n_chars < 2 {
        return Some(Noise::TooShort);
    }
    // Two-letter ASCII terms are only kept when they are acronyms (AI, UI, CI).
    if ascii
        && n_chars == 2
        && !s
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '#')
    {
        return Some(Noise::TooShort);
    }
    if s.contains("://") || s.to_ascii_lowercase().starts_with("www.") || DOMAIN.is_match(s) {
        return Some(Noise::Url);
    }
    if s.contains('@') {
        return Some(Noise::Email);
    }
    if s.starts_with('/')
        || s.starts_with('~')
        || s.contains('\\')
        || (s.contains('/') && !SLASH_ACRONYM.is_match(s))
    {
        return Some(Noise::Path);
    }
    if UUID.is_match(s) {
        return Some(Noise::Uuid);
    }
    if NUMERIC.is_match(s) {
        return Some(Noise::Numeric);
    }
    if HASH.is_match(s) && s.chars().any(|c| c.is_ascii_digit()) {
        return Some(Noise::Hash);
    }
    let alnum = s.chars().filter(|c| c.is_alphanumeric()).count();
    let digits = s.chars().filter(|c| c.is_ascii_digit()).count();
    if alnum == 0 || digits * 2 > alnum {
        return Some(Noise::Numeric);
    }
    if kotoscope_security::looks_like_secret(s) {
        return Some(Noise::Secret);
    }
    let limit = if ascii {
        MAX_ASCII_CHARS
    } else {
        MAX_CJK_CHARS
    };
    if n_chars > limit || alpha_words(s).len() > MAX_WORDS {
        return Some(Noise::TooLong);
    }
    if is_generic(s) && !is_capitalized_compound(s) {
        return Some(if is_identifier_compound(s) {
            Noise::GenericIdentifier
        } else {
            Noise::Generic
        });
    }
    None
}

/// A code identifier of two or more words starting in lowercase: `camelCase`,
/// `snake_case`, a `namespace:directive`, or a dotted chain of three or more parts
/// (`import.meta.env`).
pub(crate) fn is_identifier_compound(s: &str) -> bool {
    let ident_part = |p: &str| {
        p.starts_with(|c: char| c.is_ascii_alphabetic())
            && p.chars().all(|c| c.is_ascii_alphanumeric())
    };
    if !s.starts_with(|c: char| c.is_ascii_lowercase()) || alpha_words(s).len() < 2 {
        return false;
    }
    let camel =
        s.chars().all(|c| c.is_ascii_alphanumeric()) && s.chars().any(|c| c.is_ascii_uppercase());
    let snake = s.contains('_')
        && s.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
    let directive = !s.contains("::")
        && s.split(':').count() == 2
        && s.split(':').all(|p| {
            p.starts_with(|c: char| c.is_ascii_lowercase())
                && p.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        });
    let dotted = s.split('.').count() >= 3 && s.split('.').all(ident_part);
    camel || snake || directive || dotted
}

/// Words of `s` that contain at least one letter (pure digit parts are ignored).
fn alpha_words(s: &str) -> Vec<String> {
    split_identifier(s)
        .into_iter()
        .filter(|w| w.chars().any(char::is_alphabetic))
        .collect()
}

fn word_is_generic(w: &str) -> bool {
    if w.is_ascii() {
        is_stopword(&w.to_ascii_lowercase())
    } else {
        is_ja_stopword(w)
    }
}

/// A multi-word name written in capitalized style (`TextServiceFramework`, `Zero-Shot`,
/// `Claude Code`). Such compounds are kept even when every word is general English,
/// because the capitalization marks them as a name. `SCREAMING_CASE` does not count.
fn is_capitalized_compound(s: &str) -> bool {
    let words = alpha_words(s);
    words.len() >= 2
        && s.chars().next().is_some_and(|c| c.is_ascii_uppercase())
        && s.chars().any(|c| c.is_ascii_lowercase())
}

/// `true` if `surface` consists only of general English / programming / Japanese words
/// (according to KotoScope's built-in word lists in `data/`).
///
/// ```
/// use kotoscope_context::is_generic;
/// assert!(is_generic("value"));
/// assert!(is_generic("user_id"));
/// assert!(!is_generic("PostgreSQL"));
/// ```
pub fn is_generic(surface: &str) -> bool {
    let s = surface.trim();
    if let Some(generic) = acronym_is_generic(s) {
        return generic;
    }
    if let Some(generic) = numbered_word_is_generic(s) {
        return generic;
    }
    if word_is_generic(s) {
        return true;
    }
    // `C++`, `C#`, `F#`: the symbol suffix makes a single letter a language name.
    if s.ends_with("++") || s.ends_with('#') {
        return false;
    }
    // `socket.io`, `chart.js`-style dotted names are product names, unless they are
    // file names (`index.ts`) or abbreviations (`e.g`).
    if let Some((_, ext)) = s.rsplit_once('.') {
        let parts_ok = s.split('.').all(|p| p.chars().count() >= 2);
        if parts_ok && !is_file_extension(&ext.to_ascii_lowercase()) {
            return false;
        }
    }
    let words = alpha_words(s);
    !words.is_empty() && words.iter().all(|w| word_is_generic(w))
}

/// For a short all-capitals token (`YAML`, `E2E`, `TODO`), whether it is a general word;
/// `None` for any other token.
///
/// - With a digit (`E2E`, `S3`) it is one acronym, not letters around a number.
/// - A programming noun written in capitals (`JSON`, `URI`, `POST`) names a format or a
///   protocol. Keywords and placeholders (`NULL`, `TODO`) and ordinary English words
///   (`NOT`, `NOTE`) written in capitals stay general.
fn acronym_is_generic(s: &str) -> Option<bool> {
    let n = s.chars().count();
    let acronym = (2..=5).contains(&n)
        && s.chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
        && s.starts_with(|c: char| c.is_ascii_uppercase());
    if !acronym {
        return None;
    }
    if s.chars().any(|c| c.is_ascii_digit()) {
        return Some(false);
    }
    let lower = s.to_ascii_lowercase();
    Some(is_stopword(&lower) && !is_programming_noun_only(&lower))
}

/// For a lowercase word followed by a number (`base64`, `utf16`, `test1`), whether it is a
/// general word; `None` for any other token. The whole word decides (`utf8` is listed),
/// and a general word with a number of two or more digits is a format or standard name
/// (`base64`), while one with a single digit is a throwaway name (`test1`).
fn numbered_word_is_generic(s: &str) -> Option<bool> {
    let letters = s.trim_end_matches(|c: char| c.is_ascii_digit());
    let digits = s.len() - letters.len();
    let shape = digits > 0 && letters.len() >= 2 && letters.chars().all(|c| c.is_ascii_lowercase());
    if !shape {
        return None;
    }
    Some(is_stopword(s) || (digits < 2 && is_stopword(letters)))
}

/// Fraction of the words of `surface` that are general words, in `[0, 1]`.
pub(crate) fn generic_ratio(surface: &str) -> f32 {
    if word_is_generic(surface.trim()) {
        return 1.0;
    }
    let words = alpha_words(surface);
    if words.is_empty() {
        return 1.0;
    }
    let g = words.iter().filter(|w| word_is_generic(w)).count();
    g as f32 / words.len() as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_generic_words() {
        for w in [
            "i",
            "tmp",
            "foo",
            "self",
            "return",
            "value",
            "data",
            "list",
            "error",
            "Error",
            "README",
            "user_id",
            "getValue",
            "error-message",
            "real-time",
            "データ",
            "場合",
        ] {
            assert!(noise_reason(w).is_some(), "{w} should be rejected");
        }
        assert_eq!(noise_reason("value"), Some(Noise::Generic));
    }

    #[test]
    fn rejects_numbers_hashes_uuids() {
        assert_eq!(noise_reason("12345"), Some(Noise::Numeric));
        assert_eq!(noise_reason("3.14"), Some(Noise::Numeric));
        assert_eq!(noise_reason("v1.2.3"), Some(Noise::Numeric));
        assert_eq!(noise_reason("0xFF"), Some(Noise::Numeric));
        assert_eq!(noise_reason("a1b2c3d4"), Some(Noise::Hash));
        assert_eq!(noise_reason("3f2a9c1"), Some(Noise::Hash));
        assert_eq!(
            noise_reason("123e4567-e89b-12d3-a456-426614174000"),
            Some(Noise::Uuid)
        );
    }

    #[test]
    fn rejects_urls_emails_paths() {
        assert_eq!(noise_reason("https://example.com/x"), Some(Noise::Url));
        assert_eq!(noise_reason("www.example.com"), Some(Noise::Url));
        assert_eq!(noise_reason("example.co.jp"), Some(Noise::Url));
        assert_eq!(noise_reason("taro@example.com"), Some(Noise::Email));
        assert_eq!(noise_reason("@someone"), Some(Noise::Email));
        assert_eq!(noise_reason("/usr/local/bin"), Some(Noise::Path));
        assert_eq!(noise_reason("~/work"), Some(Noise::Path));
        assert_eq!(noise_reason("C:\\Users\\x"), Some(Noise::Path));
        assert_eq!(noise_reason("src/lib.rs"), Some(Noise::Path));
    }

    #[test]
    fn rejects_secrets_and_length_extremes() {
        assert_eq!(
            noise_reason("sk-proj-abcdefghijklmnopqrstuvwxyz0123"),
            Some(Noise::Secret)
        );
        assert_eq!(
            noise_reason("ghp_0123456789abcdefghijABCDEFGHIJklmnop"),
            Some(Noise::Secret)
        );
        assert_eq!(noise_reason("x"), Some(Noise::TooShort));
        assert_eq!(noise_reason("ab"), Some(Noise::TooShort));
        assert_eq!(noise_reason("与"), Some(Noise::TooShort));
        assert_eq!(
            noise_reason("ThisIsAVeryLongIdentifierNameThatNobodyTypes"),
            Some(Noise::TooLong)
        );
    }

    #[test]
    fn accepts_useful_terms() {
        for w in [
            "PostgreSQL",
            "Kubernetes",
            "ONNX",
            "llama.cpp",
            "piper-plus",
            "Claude Code",
            "GitHub Actions",
            "RAG",
            "AI",
            "Zero-Shot",
            "CoreML",
            "TextServiceFramework",
            "Next.js",
            "C++",
            "C#",
            "F#",
            "CI/CD",
            "受注管理",
            "与信",
            "コンテキストエンジン",
            "socket.io",
        ] {
            assert_eq!(noise_reason(w), None, "{w} should be accepted");
        }
    }

    #[test]
    fn words_with_a_number_are_one_word() {
        // `base64`, `utf16`: a format name, not the general word `base` and a number.
        for w in ["base64", "utf16", "sha256"] {
            assert_eq!(noise_reason(w), None, "{w} should be accepted");
        }
        // A general word with a single digit is a throwaway name.
        for w in ["test1", "item2", "utf8"] {
            assert!(noise_reason(w).is_some(), "{w} should be rejected");
        }
    }

    #[test]
    fn identifiers_of_general_words_are_marked_separately() {
        for w in [
            "useState",
            "getValue",
            "client:load",
            "import.meta.env",
            "user_id",
        ] {
            assert_eq!(noise_reason(w), Some(Noise::GenericIdentifier), "{w}");
        }
        for w in ["value", "real-time", "error-message", "index.ts", "e.g"] {
            assert_eq!(noise_reason(w), Some(Noise::Generic), "{w}");
        }
    }

    #[test]
    fn capitalized_programming_nouns_are_acronyms() {
        // Written in capitals, a programming noun names a format or protocol.
        for w in ["YAML", "TOML", "JSON", "URI", "POST", "UI", "SQL"] {
            assert_eq!(noise_reason(w), None, "{w} should be accepted");
        }
        // Acronyms with digits are one word, not letters around a number.
        for w in ["E2E", "S3", "I18N"] {
            assert_eq!(noise_reason(w), None, "{w} should be accepted");
        }
        // Keywords, placeholders, comment markers and English words shouted in capitals.
        for w in [
            "TODO", "FIXME", "XXX", "NULL", "TRUE", "NOT", "MUST", "NOTE", "README",
        ] {
            assert_eq!(
                noise_reason(w),
                Some(Noise::Generic),
                "{w} should be rejected"
            );
        }
        // Lowercase forms are still general words.
        for w in ["yaml", "json", "post"] {
            assert_eq!(
                noise_reason(w),
                Some(Noise::Generic),
                "{w} should be rejected"
            );
        }
    }

    #[test]
    fn generic_detection() {
        assert!(is_generic("value"));
        assert!(is_generic("user_id"));
        assert!(is_generic("TextServiceFramework"));
        assert!(is_generic("index.ts"));
        assert!(is_generic("e.g"));
        assert!(!is_generic("socket.io"));
        assert!(!is_generic("Claude Code"));
        assert!(!is_generic("PostgreSQL"));
        assert!(!is_generic("受注管理"));
        assert!(generic_ratio("Claude Code") > 0.4 && generic_ratio("Claude Code") < 0.6);
        assert_eq!(generic_ratio("Kubernetes"), 0.0);
        assert_eq!(generic_ratio("value"), 1.0);
    }
}
