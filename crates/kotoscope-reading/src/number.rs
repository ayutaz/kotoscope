//! Number readings in English (`4` → ふぉー) and Japanese (`4` → よん).

/// English cardinal for 0..=99.
pub(crate) fn en_cardinal(n: u64) -> Option<String> {
    const SMALL: [&str; 20] = [
        "ぜろ",
        "わん",
        "つー",
        "すりー",
        "ふぉー",
        "ふぁいぶ",
        "しっくす",
        "せぶん",
        "えいと",
        "ないん",
        "てん",
        "いれぶん",
        "とぅえるぶ",
        "さーてぃーん",
        "ふぉーてぃーん",
        "ふぃふてぃーん",
        "しっくすてぃーん",
        "せぶんてぃーん",
        "えいてぃーん",
        "ないんてぃーん",
    ];
    const TENS: [&str; 10] = [
        "",
        "",
        "とぅえんてぃー",
        "さーてぃー",
        "ふぉーてぃー",
        "ふぃふてぃー",
        "しっくすてぃー",
        "せぶんてぃー",
        "えいてぃー",
        "ないんてぃー",
    ];
    match n {
        0..=19 => Some(SMALL[n as usize].to_string()),
        20..=99 => {
            let mut s = TENS[(n / 10) as usize].to_string();
            if !n.is_multiple_of(10) {
                s.push_str(SMALL[(n % 10) as usize]);
            }
            Some(s)
        }
        _ => None,
    }
}

/// English digit-by-digit reading (`2015` → つーぜろわんふぁいぶ).
pub(crate) fn en_digits(s: &str) -> Option<String> {
    map_digits(s, |d| en_cardinal(d).unwrap_or_default())
}

fn map_digits(s: &str, f: impl Fn(u64) -> String) -> Option<String> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some(s.bytes().map(|b| f(u64::from(b - b'0'))).collect())
}

/// Japanese cardinal (`2024` → にせんにじゅうよん), up to 10^16 - 1.
pub(crate) fn ja_cardinal(n: u64) -> Option<String> {
    if n == 0 {
        return Some("ぜろ".into());
    }
    if n >= 10_000_000_000_000_000 {
        return None;
    }
    // (unit value, reading, reading of "1 <unit>" with sound change)
    const BIG: [(u64, &str, &str); 3] = [
        (1_000_000_000_000, "ちょう", "いっちょう"),
        (100_000_000, "おく", "いちおく"),
        (10_000, "まん", "いちまん"),
    ];
    let mut out = String::new();
    let mut rest = n;
    for (unit, name, one) in BIG {
        let q = rest / unit;
        rest %= unit;
        if q == 0 {
            continue;
        }
        if q == 1 {
            out.push_str(one);
        } else {
            let mut head = below_10000(q, true);
            // いっせんちょう / いっせんまん: 1000 before a big unit is いっせん.
            if unit == 1_000_000_000_000
                && q.is_multiple_of(10)
                && !q.is_multiple_of(100)
                && !q.is_multiple_of(1000)
            {
                head = head.replace("じゅう", "じゅっ");
            }
            if unit == 1_000_000_000_000 && head.ends_with("いち") {
                head.truncate(head.len() - "いち".len());
                head.push_str("いっ");
            } else if unit == 1_000_000_000_000 && head.ends_with("はち") {
                head.truncate(head.len() - "はち".len());
                head.push_str("はっ");
            }
            out.push_str(&head);
            out.push_str(name);
        }
    }
    if rest > 0 {
        out.push_str(&below_10000(rest, false));
    }
    Some(out)
}

const JA_DIGIT: [&str; 10] = [
    "",
    "いち",
    "に",
    "さん",
    "よん",
    "ご",
    "ろく",
    "なな",
    "はち",
    "きゅう",
];

/// Japanese reading of 1..=9999. `before_unit`: followed by まん/おく/ちょう
/// (then 1000 is いっせん, not せん).
fn below_10000(n: u64, before_unit: bool) -> String {
    let mut s = String::new();
    let th = (n / 1000) as usize;
    let hu = (n / 100 % 10) as usize;
    let te = (n / 10 % 10) as usize;
    let on = (n % 10) as usize;
    match th {
        0 => {}
        1 if before_unit => s.push_str("いっせん"),
        1 => s.push_str("せん"),
        3 => s.push_str("さんぜん"),
        8 => s.push_str("はっせん"),
        d => {
            s.push_str(JA_DIGIT[d]);
            s.push_str("せん");
        }
    }
    match hu {
        0 => {}
        1 => s.push_str("ひゃく"),
        3 => s.push_str("さんびゃく"),
        6 => s.push_str("ろっぴゃく"),
        8 => s.push_str("はっぴゃく"),
        d => {
            s.push_str(JA_DIGIT[d]);
            s.push_str("ひゃく");
        }
    }
    match te {
        0 => {}
        1 => s.push_str("じゅう"),
        d => {
            s.push_str(JA_DIGIT[d]);
            s.push_str("じゅう");
        }
    }
    s.push_str(JA_DIGIT[on]);
    s
}

/// Japanese digit-by-digit reading (`110` → いちいちぜろ).
pub(crate) fn ja_digits(s: &str) -> Option<String> {
    map_digits(s, |d| {
        if d == 0 {
            "ぜろ".to_string()
        } else {
            JA_DIGIT[d as usize].to_string()
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english() {
        assert_eq!(en_cardinal(4).as_deref(), Some("ふぉー"));
        assert_eq!(en_cardinal(11).as_deref(), Some("いれぶん"));
        assert_eq!(en_cardinal(21).as_deref(), Some("とぅえんてぃーわん"));
        assert_eq!(en_cardinal(100), None);
        assert_eq!(en_digits("2015").as_deref(), Some("つーぜろわんふぁいぶ"));
    }

    #[test]
    fn japanese() {
        let cases = [
            (0, "ぜろ"),
            (4, "よん"),
            (100, "ひゃく"),
            (300, "さんびゃく"),
            (600, "ろっぴゃく"),
            (1000, "せん"),
            (3000, "さんぜん"),
            (8000, "はっせん"),
            (2024, "にせんにじゅうよん"),
            (10_000, "いちまん"),
            (10_000_000, "いっせんまん"),
            (100_000_000, "いちおく"),
            (1_000_000_000_000, "いっちょう"),
        ];
        for (n, k) in cases {
            assert_eq!(ja_cardinal(n).as_deref(), Some(k), "{n}");
        }
        assert_eq!(ja_cardinal(10_000_000_000_000_000), None);
        assert_eq!(ja_digits("110").as_deref(), Some("いちいちぜろ"));
    }
}
