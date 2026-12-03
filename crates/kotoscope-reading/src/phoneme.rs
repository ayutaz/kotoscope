//! English pronunciation dictionary (CMUdict-derived) lookup.

/// A sorted word → pronunciations table in CMUdict-derived format.
///
/// Accepts both the original `cmudict.dict` format (`word PH PH ...`, `word(2) ...`,
/// `# comments`) and the compact `word<TAB>PRON[|PRON]` format shipped in `data/`.
#[derive(Debug, Clone, Default)]
pub struct PhonemeDict {
    text: String,
    /// (word start, word end, line end) byte offsets into `text`, sorted by word.
    index: Vec<(u32, u32, u32)>,
}

impl PhonemeDict {
    /// Parse dictionary text. Words are lowercased; at most two pronunciations are kept.
    pub fn parse(text: &str) -> Self {
        // Fast path: compact format that is already sorted and lowercase (the embedded data).
        if let Some(index) = sorted_compact_index(text) {
            return Self {
                text: text.to_string(),
                index,
            };
        }
        let mut entries: Vec<(String, Vec<String>)> = Vec::new();
        let mut pos: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
        for line in text.lines() {
            let line = line.split('#').next().unwrap_or("").trim();
            if line.is_empty() || line.starts_with(";;;") {
                continue;
            }
            let (head, prons) = match line.split_once('\t') {
                Some((h, p)) => (h, p.split('|').map(str::trim).collect::<Vec<_>>()),
                None => match line.split_once(' ') {
                    Some((h, p)) => (h, vec![p.trim()]),
                    None => continue,
                },
            };
            let word = strip_variant(head).to_ascii_lowercase();
            if word.is_empty() || !word.bytes().all(|b| b.is_ascii_lowercase()) {
                continue;
            }
            let i = *pos.entry(word.clone()).or_insert_with(|| {
                entries.push((word, Vec::new()));
                entries.len() - 1
            });
            for p in prons {
                if !p.is_empty() && entries[i].1.len() < MAX_PRONS {
                    entries[i]
                        .1
                        .push(p.split_whitespace().collect::<Vec<_>>().join(" "));
                }
            }
        }
        entries.retain(|(_, p)| !p.is_empty());
        entries.sort_by(|a, b| a.0.cmp(&b.0));
        let mut out = String::new();
        for (w, p) in &entries {
            out.push_str(w);
            out.push('\t');
            out.push_str(&p.join("|"));
            out.push('\n');
        }
        Self::from_sorted_compact(out).unwrap_or_default()
    }

    /// Take ownership of text already in sorted compact format; `None` if it is not.
    fn from_sorted_compact(text: String) -> Option<Self> {
        let index = sorted_compact_index(&text)?;
        Some(Self { text, index })
    }
}

/// Index text in sorted compact format (`word<TAB>PRON[|PRON]`, strictly increasing
/// lowercase words); `None` if the text is not in that format.
fn sorted_compact_index(text: &str) -> Option<Vec<(u32, u32, u32)>> {
    {
        if u32::try_from(text.len()).is_err() {
            return None;
        }
        let mut index = Vec::new();
        let mut start = 0usize;
        let mut prev: &str = "";
        for line in text.split_inclusive('\n') {
            let end = start + line.len();
            let body = line.trim_end_matches(['\n', '\r']);
            if !body.is_empty() {
                let (word, pron) = body.split_once('\t')?;
                if word.is_empty()
                    || pron.is_empty()
                    || !word.bytes().all(|b| b.is_ascii_lowercase())
                    || word <= prev
                {
                    return None;
                }
                prev = word;
                // Offsets fit in u32: checked above.
                index.push((
                    start as u32,
                    (start + word.len()) as u32,
                    (start + body.len()) as u32,
                ));
            }
            start = end;
        }
        Some(index)
    }
}

impl PhonemeDict {
    /// Read a dictionary file (e.g. a user-supplied `cmudict.dict`).
    pub fn from_path(path: &std::path::Path) -> kotoscope_core::Result<Self> {
        let bytes = std::fs::read(path)?;
        let text = String::from_utf8_lossy(&bytes);
        let d = Self::parse(&text);
        if d.is_empty() {
            return Err(kotoscope_core::KotoError::parse(format!(
                "no pronunciation entries found in {}",
                path.display()
            )));
        }
        Ok(d)
    }

    /// The embedded CMUdict-derived dictionary (decompressed once, lazily).
    /// `None` when the `embedded-cmudict` feature is off or the data is corrupt.
    pub fn embedded() -> Option<&'static PhonemeDict> {
        #[cfg(feature = "embedded-cmudict")]
        {
            static DICT: std::sync::OnceLock<Option<PhonemeDict>> = std::sync::OnceLock::new();
            DICT.get_or_init(load_embedded).as_ref()
        }
        #[cfg(not(feature = "embedded-cmudict"))]
        {
            None
        }
    }

    /// Pronunciations (space-separated ARPAbet) of a lowercase ASCII word.
    pub fn lookup(&self, word: &str) -> Vec<&str> {
        let found = self
            .index
            .binary_search_by(|&(ws, we, _)| self.text[ws as usize..we as usize].cmp(word));
        match found {
            Ok(i) => {
                let (_, we, le) = self.index[i];
                self.text[we as usize + 1..le as usize].split('|').collect()
            }
            Err(_) => Vec::new(),
        }
    }

    /// Number of words.
    pub fn len(&self) -> usize {
        self.index.len()
    }

    /// `true` if the dictionary has no words.
    pub fn is_empty(&self) -> bool {
        self.index.is_empty()
    }
}

/// Pronunciations kept per word.
const MAX_PRONS: usize = 2;

/// `data(2)` → `data`.
fn strip_variant(head: &str) -> &str {
    match head.find('(') {
        Some(i) if head.ends_with(')') => &head[..i],
        _ => head,
    }
}

#[cfg(feature = "embedded-cmudict")]
fn load_embedded() -> Option<PhonemeDict> {
    use std::io::Read;
    static GZ: &[u8] = include_bytes!("../data/cmudict.tsv.gz");
    let mut text = String::new();
    flate2::read::GzDecoder::new(GZ)
        .read_to_string(&mut text)
        .ok()?;
    PhonemeDict::from_sorted_compact(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_cmudict_format() {
        let d = PhonemeDict::parse(
            ";;; comment\nzebra Z IY1 B R AH0\nclaude K L AO1 D\ndata D EY1 T AH0\ndata(2) D AE1 T AH0\ndata(3) D AA1 T AH0 # x\n",
        );
        assert_eq!(d.len(), 3);
        assert_eq!(d.lookup("claude"), ["K L AO1 D"]);
        assert_eq!(d.lookup("data"), ["D EY1 T AH0", "D AE1 T AH0"]);
        assert!(d.lookup("nope").is_empty());
        assert!(d.lookup("zebra").len() == 1);
    }

    #[test]
    fn parses_compact_format() {
        let d = PhonemeDict::parse("b\tB IY1\na\tEY1|AH0\n");
        assert_eq!(d.lookup("a"), ["EY1", "AH0"]);
        assert_eq!(d.lookup("b"), ["B IY1"]);
    }

    #[cfg(feature = "embedded-cmudict")]
    #[test]
    fn embedded_dictionary_loads() {
        let d = PhonemeDict::embedded().expect("embedded dict");
        assert!(d.len() > 100_000);
        assert_eq!(d.lookup("claude"), ["K L AO1 D"]);
        assert_eq!(d.lookup("piper"), ["P AY1 P ER0"]);
    }
}
