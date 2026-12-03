//! Identifier splitting (camelCase / PascalCase / snake_case / kebab-case / digits / acronyms).

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Class {
    Upper,
    Lower,
    Digit,
    /// Non-ASCII letters (kanji, kana, accented letters...). Never split internally.
    Other,
    Sep,
}

fn class_of(c: char) -> Class {
    if c.is_ascii_uppercase() {
        Class::Upper
    } else if c.is_ascii_lowercase() {
        Class::Lower
    } else if c.is_ascii_digit() {
        Class::Digit
    } else if c.is_alphanumeric() {
        Class::Other
    } else {
        Class::Sep
    }
}

/// Split an identifier or name into its words.
///
/// Boundaries are separators (anything that is not a letter or digit, e.g. `_`, `-`, `.`,
/// spaces), lower→upper case changes (`camelCase`), the end of an acronym that is followed
/// by a capitalized word (`HTTPServer` → `HTTP`, `Server`), letter↔digit changes
/// (`utf8Decoder` → `utf`, `8`, `Decoder`) and ASCII↔non-ASCII script changes
/// (`受注管理Service` → `受注管理`, `Service`). The original case is preserved.
///
/// ```
/// use kotoscope_context::split_identifier;
/// assert_eq!(split_identifier("getHTTPResponse"), ["get", "HTTP", "Response"]);
/// assert_eq!(split_identifier("kotoscope_core"), ["kotoscope", "core"]);
/// ```
pub fn split_identifier(s: &str) -> Vec<String> {
    let chars: Vec<char> = s.chars().collect();
    let mut out = Vec::new();
    let mut cur = String::new();
    for (i, &c) in chars.iter().enumerate() {
        let cls = class_of(c);
        if cls == Class::Sep {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
            continue;
        }
        if let Some(&prev) = i.checked_sub(1).and_then(|j| chars.get(j)) {
            let pcls = class_of(prev);
            let next_lower = chars
                .get(i + 1)
                .is_some_and(|n| class_of(*n) == Class::Lower);
            let boundary = match (pcls, cls) {
                (Class::Sep, _) => false,
                (Class::Lower, Class::Upper) => true,
                // End of an acronym: "HTTPServer" splits before the 'S'.
                (Class::Upper, Class::Upper) => next_lower,
                (a, b) => {
                    let digit_change = (a == Class::Digit) != (b == Class::Digit);
                    let script_change = (a == Class::Other) != (b == Class::Other);
                    digit_change || script_change
                }
            };
            if boundary && !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
        }
        cur.push(c);
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn camel_and_pascal() {
        assert_eq!(split_identifier("camelCase"), s(&["camel", "Case"]));
        assert_eq!(split_identifier("PascalCase"), s(&["Pascal", "Case"]));
        assert_eq!(
            split_identifier("TextServiceFramework"),
            s(&["Text", "Service", "Framework"])
        );
    }

    #[test]
    fn snake_kebab_dot_space() {
        assert_eq!(split_identifier("snake_case"), s(&["snake", "case"]));
        assert_eq!(split_identifier("kebab-case"), s(&["kebab", "case"]));
        assert_eq!(split_identifier("llama.cpp"), s(&["llama", "cpp"]));
        assert_eq!(split_identifier("foo bar"), s(&["foo", "bar"]));
        assert_eq!(split_identifier("__init__"), s(&["init"]));
        assert_eq!(
            split_identifier("SCREAMING_SNAKE"),
            s(&["SCREAMING", "SNAKE"])
        );
    }

    #[test]
    fn acronyms() {
        assert_eq!(split_identifier("HTTPServer"), s(&["HTTP", "Server"]));
        assert_eq!(
            split_identifier("getHTTPResponseCode"),
            s(&["get", "HTTP", "Response", "Code"])
        );
        assert_eq!(split_identifier("ABC"), s(&["ABC"]));
        assert_eq!(split_identifier("iPhone"), s(&["i", "Phone"]));
        assert_eq!(split_identifier("parseURL"), s(&["parse", "URL"]));
    }

    #[test]
    fn digit_boundaries() {
        assert_eq!(split_identifier("utf8Decoder"), s(&["utf", "8", "Decoder"]));
        assert_eq!(split_identifier("v2_api"), s(&["v", "2", "api"]));
        assert_eq!(split_identifier("GPT4o"), s(&["GPT", "4", "o"]));
    }

    #[test]
    fn non_ascii_script_boundary() {
        assert_eq!(
            split_identifier("受注管理Service"),
            s(&["受注管理", "Service"])
        );
        assert_eq!(split_identifier("与信"), s(&["与信"]));
    }

    #[test]
    fn empty_and_separators_only() {
        assert!(split_identifier("").is_empty());
        assert!(split_identifier("--__..").is_empty());
    }
}
