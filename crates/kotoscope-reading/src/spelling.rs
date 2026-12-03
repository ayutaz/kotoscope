//! Letter-by-letter (alphabet) readings: `AWS` → えーだぶりゅーえす.

/// Reading of one ASCII letter (case-insensitive).
pub(crate) fn letter_reading(c: char) -> Option<&'static str> {
    const LETTERS: [&str; 26] = [
        "えー",
        "びー",
        "しー",
        "でぃー",
        "いー",
        "えふ",
        "じー",
        "えいち",
        "あい",
        "じぇい",
        "けー",
        "える",
        "えむ",
        "えぬ",
        "おー",
        "ぴー",
        "きゅー",
        "あーる",
        "えす",
        "てぃー",
        "ゆー",
        "ぶい",
        "だぶりゅー",
        "えっくす",
        "わい",
        "ぜっと",
    ];
    let c = c.to_ascii_lowercase();
    c.is_ascii_lowercase()
        .then(|| LETTERS[(c as u8 - b'a') as usize])
}

/// Alternative reading of a letter, if one is in common use.
fn letter_alternative(c: char) -> Option<&'static str> {
    match c.to_ascii_lowercase() {
        'h' => Some("えっち"),
        'j' => Some("じぇー"),
        'z' => Some("ずぃー"),
        _ => None,
    }
}

/// Spell an ASCII-letter word letter by letter. Returns the preferred reading
/// first and an alternative (H → えっち, J → じぇー, Z → ずぃー) when the word contains such letters.
pub(crate) fn spell(word: &str) -> Vec<String> {
    let mut primary = String::new();
    let mut alt = String::new();
    let mut has_alt = false;
    for c in word.chars() {
        let Some(r) = letter_reading(c) else {
            return Vec::new();
        };
        primary.push_str(r);
        match letter_alternative(c) {
            Some(a) => {
                alt.push_str(a);
                has_alt = true;
            }
            None => alt.push_str(r),
        }
    }
    match (primary.is_empty(), has_alt) {
        (true, _) => Vec::new(),
        (false, true) => vec![primary, alt],
        (false, false) => vec![primary],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spells_acronyms() {
        assert_eq!(spell("AWS")[0], "えーだぶりゅーえす");
        assert_eq!(spell("ml")[0], "えむえる");
        assert_eq!(spell("CSS")[0], "しーえすえす");
        assert_eq!(spell("Q")[0], "きゅー");
    }

    #[test]
    fn z_prefers_zetto_with_alternative() {
        let r = spell("Z");
        assert_eq!(r, vec!["ぜっと".to_string(), "ずぃー".to_string()]);
        let h = spell("HTML");
        assert_eq!(h[0], "えいちてぃーえむえる");
        assert_eq!(h[1], "えっちてぃーえむえる");
    }

    #[test]
    fn j_prefers_jei_with_alternative() {
        assert_eq!(
            spell("JVM"),
            vec!["じぇいぶいえむ".to_string(), "じぇーぶいえむ".to_string()]
        );
    }

    #[test]
    fn rejects_non_letters() {
        assert!(spell("a1").is_empty());
        assert!(spell("").is_empty());
        assert!(letter_reading('1').is_none());
    }
}
