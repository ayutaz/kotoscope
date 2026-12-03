//! Binary content detection, applied to the first bytes of a file before extracting text.

/// Only this many leading bytes are inspected.
pub const BINARY_SNIFF_BYTES: usize = 8192;

/// `true` if `bytes` is probably not text and must not be indexed.
///
/// Rules, applied to the first [`BINARY_SNIFF_BYTES`] bytes:
/// - any NUL byte → binary (this also classifies UTF-16 text as binary);
/// - more than 10% control bytes (other than tab, LF, CR, FF and ESC) → binary;
/// - more than 30% bytes that are not part of valid UTF-8 → binary, unless the sample is
///   structurally valid Shift_JIS or EUC-JP (legacy Japanese business documents).
///
/// An empty slice is not binary.
pub fn is_probably_binary(bytes: &[u8]) -> bool {
    let sample = &bytes[..bytes.len().min(BINARY_SNIFF_BYTES)];
    if sample.is_empty() {
        return false;
    }
    if sample.contains(&0) {
        return true;
    }
    let len = sample.len() as f64;
    let controls = sample.iter().filter(|&&b| is_suspicious_control(b)).count();
    if controls as f64 / len > MAX_CONTROL_RATIO {
        return true;
    }
    let invalid = invalid_utf8_bytes(sample);
    if invalid as f64 / len > MAX_INVALID_UTF8_RATIO {
        return !(is_plausible_shift_jis(sample) || is_plausible_euc_jp(sample));
    }
    false
}

const MAX_CONTROL_RATIO: f64 = 0.10;
const MAX_INVALID_UTF8_RATIO: f64 = 0.30;
/// Share of malformed multi-byte sequences tolerated by the legacy-encoding checks.
const MAX_LEGACY_ERROR_RATIO: f64 = 0.05;

/// Control bytes that do not occur in ordinary text. ESC (0x1B) is allowed for ISO-2022-JP.
fn is_suspicious_control(b: u8) -> bool {
    (b < 0x20 && !matches!(b, b'\t' | b'\n' | b'\r' | 0x0C | 0x1B)) || b == 0x7F
}

/// Number of bytes that are not part of a valid UTF-8 sequence. An incomplete sequence at the
/// very end (cut by the sample boundary) is not counted.
fn invalid_utf8_bytes(mut s: &[u8]) -> usize {
    let mut invalid = 0;
    loop {
        match std::str::from_utf8(s) {
            Ok(_) => return invalid,
            Err(e) => match e.error_len() {
                None => return invalid,
                Some(n) => {
                    invalid += n;
                    s = &s[e.valid_up_to() + n..];
                }
            },
        }
    }
}

/// `true` if `s` decodes as Shift_JIS (CP932) with few malformed sequences.
fn is_plausible_shift_jis(s: &[u8]) -> bool {
    legacy_error_ratio(s, |s, i| {
        let b = s[i];
        match b {
            0x00..=0x7F | 0xA1..=0xDF => Some(1),
            0x81..=0x9F | 0xE0..=0xFC => match s.get(i + 1) {
                Some(0x40..=0x7E | 0x80..=0xFC) => Some(2),
                None => Some(1), // cut by the sample boundary
                _ => None,
            },
            _ => None,
        }
    }) <= MAX_LEGACY_ERROR_RATIO
}

/// `true` if `s` decodes as EUC-JP with few malformed sequences.
fn is_plausible_euc_jp(s: &[u8]) -> bool {
    fn trail(
        s: &[u8],
        from: usize,
        n: usize,
        range: std::ops::RangeInclusive<u8>,
    ) -> Option<usize> {
        let tail = &s[from + 1..s.len().min(from + 1 + n)];
        if tail.iter().all(|b| range.contains(b)) {
            Some(1 + tail.len())
        } else {
            None
        }
    }
    legacy_error_ratio(s, |s, i| match s[i] {
        0x00..=0x7F => Some(1),
        0x8E => trail(s, i, 1, 0xA1..=0xDF),
        0x8F => trail(s, i, 2, 0xA1..=0xFE),
        0xA1..=0xFE => trail(s, i, 1, 0xA1..=0xFE),
        _ => None,
    }) <= MAX_LEGACY_ERROR_RATIO
}

/// Walks `s` with `step` (returns the sequence length, or `None` for a malformed byte) and
/// returns the share of malformed bytes among non-ASCII bytes.
fn legacy_error_ratio(s: &[u8], step: impl Fn(&[u8], usize) -> Option<usize>) -> f64 {
    let (mut i, mut bad, mut high) = (0usize, 0usize, 0usize);
    while i < s.len() {
        if s[i] >= 0x80 {
            high += 1;
        }
        match step(s, i) {
            Some(n) => i += n,
            None => {
                bad += 1;
                i += 1;
            }
        }
    }
    if high == 0 {
        0.0
    } else {
        bad as f64 / high as f64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_not_binary() {
        assert!(!is_probably_binary(b""));
        assert!(!is_probably_binary(
            b"fn main() {\n\tprintln!(\"hi\");\r\n}\n"
        ));
        assert!(!is_probably_binary(
            "日本語の業務文書です。PostgreSQL を使う。".as_bytes()
        ));
        // ISO-2022-JP uses ESC sequences.
        assert!(!is_probably_binary(b"\x1b$B$3$s$K$A$O\x1b(B hello"));
    }

    #[test]
    fn nul_byte_means_binary() {
        assert!(is_probably_binary(b"abc\0def"));
        assert!(is_probably_binary(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR"));
    }

    #[test]
    fn many_control_bytes_mean_binary() {
        let v: Vec<u8> = (0..200u8)
            .map(|i| if i % 3 == 0 { 0x01 } else { b'a' })
            .collect();
        assert!(is_probably_binary(&v));
    }

    #[test]
    fn mostly_invalid_utf8_means_binary() {
        // Bytes that are neither UTF-8 nor Shift_JIS / EUC-JP.
        let v: Vec<u8> = (0..300u32)
            .map(|i| [0xFF, 0xFE, 0x80, b'a'][(i % 4) as usize])
            .collect();
        assert!(is_probably_binary(&v));
    }

    #[test]
    fn a_few_invalid_bytes_are_tolerated() {
        let mut v = b"Caf".to_vec();
        v.push(0xE9); // latin-1 e-acute
        v.extend_from_slice(b" au lait, a plain latin-1 sentence with one accent.");
        assert!(!is_probably_binary(&v));
    }

    #[test]
    fn shift_jis_and_euc_jp_are_text() {
        // "日本語の文書です。" in Shift_JIS.
        let sjis: &[u8] =
            b"\x93\xfa\x96\x7b\x8c\xea\x82\xcc\x95\xb6\x8f\x91\x82\xc5\x82\xb7\x81\x42";
        assert!(!is_probably_binary(sjis));
        // Same in EUC-JP.
        let euc: &[u8] =
            b"\xc6\xfc\xcb\xdc\xb8\xec\xa4\xce\xca\xb8\xbd\xf1\xa4\xc7\xa4\xb9\xa1\xa3";
        assert!(!is_probably_binary(euc));
    }

    #[test]
    fn legacy_japanese_edge_sequences() {
        // EUC-JP half-width katakana (SS2) and JIS X 0212 (SS3), repeated.
        let euc: Vec<u8> = b"\x8e\xb1\x8f\xb0\xa1\xa4\xa2".repeat(8);
        assert!(!is_probably_binary(&euc));
        // Shift_JIS half-width katakana and a lead byte cut by the end of the input.
        let mut sjis: Vec<u8> = b"\xb1\xb2\xb3\x82\xa0".repeat(8);
        sjis.push(0x82);
        assert!(!is_probably_binary(&sjis));
        // Malformed EUC trail bytes and a stray SS2 at the end are binary.
        let bad: Vec<u8> = b"\x8e\x20\x8f\x41\x42\xa4\x30".repeat(8);
        assert!(is_probably_binary(&bad));
    }

    #[test]
    fn utf8_cut_in_the_middle_of_a_char_is_text() {
        let s = "あ".repeat(BINARY_SNIFF_BYTES); // 3 bytes each, sample boundary cuts a char
        assert!(!is_probably_binary(s.as_bytes()));
        let bytes = "日本".as_bytes();
        assert!(!is_probably_binary(&bytes[..4]));
    }

    #[test]
    fn only_the_leading_sample_is_inspected() {
        let mut v = vec![b'a'; BINARY_SNIFF_BYTES];
        v.push(0);
        assert!(!is_probably_binary(&v));
    }
}
