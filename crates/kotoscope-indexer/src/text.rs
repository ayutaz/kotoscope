//! Text decoding, binary detection and secret redaction for file contents.

use std::borrow::Cow;

use kotoscope_security::looks_like_secret;

/// Why bytes could not be decoded as text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DecodeError {
    /// Looks like binary content.
    Binary,
    /// Not UTF-8, and not UTF-16 with a byte-order mark.
    Encoding,
}

/// `true` if `bytes` look like binary content (NUL bytes in the first 8 KiB).
///
/// Private stand-in for `kotoscope_security::is_probably_binary` (planned).
pub(crate) fn is_probably_binary(bytes: &[u8]) -> bool {
    let head = &bytes[..bytes.len().min(BINARY_SNIFF_BYTES)];
    head.contains(&0)
}

const BINARY_SNIFF_BYTES: usize = 8 * 1024;

/// Decode file bytes strictly: UTF-8 (BOM stripped) or UTF-16 LE/BE with a BOM.
/// Nothing is converted lossily.
pub(crate) fn decode_text(bytes: &[u8]) -> Result<String, DecodeError> {
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        return decode_utf16(rest, u16::from_le_bytes);
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        return decode_utf16(rest, u16::from_be_bytes);
    }
    if is_probably_binary(bytes) {
        return Err(DecodeError::Binary);
    }
    let body = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    std::str::from_utf8(body)
        .map(str::to_owned)
        .map_err(|_| DecodeError::Encoding)
}

fn decode_utf16(bytes: &[u8], unit: fn([u8; 2]) -> u16) -> Result<String, DecodeError> {
    if !bytes.len().is_multiple_of(2) {
        return Err(DecodeError::Encoding);
    }
    let units: Vec<u16> = bytes.chunks_exact(2).map(|c| unit([c[0], c[1]])).collect();
    let s = String::from_utf16(&units).map_err(|_| DecodeError::Encoding)?;
    if s.contains('\0') {
        return Err(DecodeError::Binary);
    }
    Ok(s)
}

/// Redact secrets from document text: first [`kotoscope_security::redact_secrets`]
/// (known formats, PEM blocks, values of secret-named assignments), then a token-level pass
/// with [`looks_like_secret`] so that bare high-entropy tokens are caught as well.
pub(crate) fn redact_secrets(text: &str) -> Cow<'_, str> {
    match kotoscope_security::redact_secrets(text) {
        Cow::Borrowed(_) => redact_tokens(text),
        Cow::Owned(s) => Cow::Owned(redact_tokens(&s).into_owned()),
    }
}

/// Placeholder written in place of a redacted token.
pub(crate) const REDACTED: &str = "[REDACTED]";

/// Shortest run that [`looks_like_secret`] can flag.
const MIN_SECRET_LEN: usize = 16;

fn is_token_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.' | b'+' | b'=')
}

/// Replace credential-like tokens ([`kotoscope_security::looks_like_secret`]) with
/// [`REDACTED`].
///
/// Tokens are maximal runs of ASCII alphanumerics and `_-.+=`; leading/trailing `.`
/// are not part of a token (so a sentence-ending period survives). `/` separates
/// tokens to keep file paths intact.
///
/// Applied after [`kotoscope_security::redact_secrets`] by [`redact_secrets`].
fn redact_tokens(text: &str) -> Cow<'_, str> {
    let bytes = text.as_bytes();
    let mut out: Option<String> = None;
    let mut copied = 0usize;
    let mut i = 0usize;
    while i < bytes.len() {
        if !is_token_byte(bytes[i]) {
            i += 1;
            continue;
        }
        let start = i;
        while i < bytes.len() && is_token_byte(bytes[i]) {
            i += 1;
        }
        // Token bytes are ASCII, so these are char boundaries.
        let run = &text[start..i];
        if run.len() < MIN_SECRET_LEN {
            continue;
        }
        let trimmed = run.trim_matches('.');
        let lead = run.len() - run.trim_start_matches('.').len();
        if looks_like_secret(trimmed) {
            let s = out.get_or_insert_with(|| String::with_capacity(text.len()));
            let tok_start = start + lead;
            s.push_str(&text[copied..tok_start]);
            s.push_str(REDACTED);
            copied = tok_start + trimmed.len();
        }
    }
    match out {
        None => Cow::Borrowed(text),
        Some(mut s) => {
            s.push_str(&text[copied..]);
            Cow::Owned(s)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_plain_utf8() {
        assert_eq!(
            decode_text("日本語 IME".as_bytes()).as_deref(),
            Ok("日本語 IME")
        );
    }

    #[test]
    fn strips_utf8_bom() {
        let mut b = vec![0xEF, 0xBB, 0xBF];
        b.extend_from_slice("見出し".as_bytes());
        assert_eq!(decode_text(&b).as_deref(), Ok("見出し"));
    }

    #[test]
    fn decodes_utf16_le_and_be_with_bom() {
        let s = "変換候補 abc";
        let mut le = vec![0xFF, 0xFE];
        let mut be = vec![0xFE, 0xFF];
        for u in s.encode_utf16() {
            le.extend_from_slice(&u.to_le_bytes());
            be.extend_from_slice(&u.to_be_bytes());
        }
        assert_eq!(decode_text(&le).as_deref(), Ok(s));
        assert_eq!(decode_text(&be).as_deref(), Ok(s));
    }

    #[test]
    fn rejects_odd_length_or_invalid_utf16() {
        assert_eq!(decode_text(&[0xFF, 0xFE, 0x41]), Err(DecodeError::Encoding));
        // Lone high surrogate.
        assert_eq!(
            decode_text(&[0xFF, 0xFE, 0x00, 0xD8]),
            Err(DecodeError::Encoding)
        );
    }

    #[test]
    fn rejects_non_utf8_without_lossy_conversion() {
        // "café" in Latin-1.
        assert_eq!(
            decode_text(&[0x63, 0x61, 0x66, 0xE9]),
            Err(DecodeError::Encoding)
        );
        // Shift_JIS "日本".
        assert_eq!(
            decode_text(&[0x93, 0xFA, 0x96, 0x7B]),
            Err(DecodeError::Encoding)
        );
    }

    #[test]
    fn detects_binary() {
        let bytes = [0x89, b'P', b'N', b'G', 0x00, 0x00, 0x01];
        assert!(is_probably_binary(&bytes));
        assert_eq!(decode_text(&bytes), Err(DecodeError::Binary));
        assert!(!is_probably_binary(b"plain text\n"));
    }

    #[test]
    fn redacts_credentials_but_keeps_terms() {
        let text = "aws key=AKIAIOSFODNN7EXAMPLE used by PostgreSQL and useStateWithLocalStorage.";
        let out = redact_secrets(text);
        assert!(!out.contains("AKIAIOSFODNN7EXAMPLE"), "{out}");
        assert!(out.contains(REDACTED));
        assert!(out.contains("PostgreSQL"));
        assert!(out.contains("useStateWithLocalStorage"));
    }

    #[test]
    fn redacts_token_followed_by_period() {
        let out = redact_secrets("token ghp_0123456789abcdefghijABCDEFGHIJklmnop.");
        assert!(!out.contains("ghp_0123456789"), "{out}");
        assert!(out.ends_with('.'), "{out}");
    }

    #[test]
    fn redacts_named_assignments_and_pem_blocks() {
        let text = "db_password = hunter2-correct-horse\n-----BEGIN RSA PRIVATE KEY-----\nMIIEabc\n-----END RSA PRIVATE KEY-----\nPostgreSQL";
        let out = redact_secrets(text);
        assert!(!out.contains("hunter2-correct-horse"), "{out}");
        assert!(!out.contains("MIIEabc"), "{out}");
        assert!(out.contains("PostgreSQL"));
    }

    #[test]
    fn redaction_is_noop_for_clean_text() {
        let text = "KotoScope は 日本語 IME です。llama.cpp を使う。";
        assert!(matches!(redact_secrets(text), Cow::Borrowed(_)));
    }
}
