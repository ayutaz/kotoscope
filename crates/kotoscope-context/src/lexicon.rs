//! Built-in word lists shipped in `data/` (self-made, no external sources).

use once_cell::sync::Lazy;
use std::collections::HashSet;

fn parse_list(text: &'static str) -> HashSet<&'static str> {
    text.lines()
        .map(|l| l.split('#').next().unwrap_or("").trim())
        .filter(|l| !l.is_empty())
        .collect()
}

static EN: Lazy<HashSet<&'static str>> =
    Lazy::new(|| parse_list(include_str!("../data/stopwords_en.txt")));
static PROG: Lazy<HashSet<&'static str>> =
    Lazy::new(|| parse_list(include_str!("../data/programming_words.txt")));
static JA: Lazy<HashSet<&'static str>> =
    Lazy::new(|| parse_list(include_str!("../data/stopwords_ja.txt")));
/// The "generic programming nouns / verbs" section of `programming_words.txt` (not the
/// keywords or placeholder names).
static PROG_NOUNS: Lazy<HashSet<&'static str>> = Lazy::new(|| {
    section(
        include_str!("../data/programming_words.txt"),
        "generic programming nouns",
    )
});
static COMMANDS: Lazy<HashSet<&'static str>> =
    Lazy::new(|| parse_list(include_str!("../data/command_heads.txt")));

/// Words of the section of `text` whose `# --- <title>` header starts with `title`.
fn section(text: &'static str, title: &str) -> HashSet<&'static str> {
    let mut inside = false;
    let mut out = HashSet::new();
    for line in text.lines() {
        if let Some(header) = line.trim().strip_prefix("# ---") {
            inside = header.trim().starts_with(title);
            continue;
        }
        if inside {
            let w = line.split('#').next().unwrap_or("").trim();
            if !w.is_empty() {
                out.insert(w);
            }
        }
    }
    out
}

/// `true` if the lowercase word is programming vocabulary (`json`, `url`, `post`) but not a
/// general English word, a language keyword or a placeholder name. Written in capitals,
/// such a word is an acronym or a format name (`JSON`, `URL`, `POST`).
pub(crate) fn is_programming_noun_only(lower: &str) -> bool {
    PROG_NOUNS.contains(lower) && !EN.contains(lower)
}

/// File extensions of data / config files: `Cargo.toml` is a file, not a product.
pub(crate) const DATA_EXT: &[&str] = &[
    "md",
    "markdown",
    "txt",
    "toml",
    "json",
    "yaml",
    "yml",
    "lock",
    "cfg",
    "ini",
    "xml",
    "html",
    "css",
    "csv",
    "tsv",
    "log",
    "sh",
    "env",
    "conf",
    "asset",
    "meta",
    "png",
    "jpg",
    "svg",
    "pdf",
    "jsonl",
    "ndjson",
    "parquet",
    "gz",
    "zip",
    "tar",
    "wav",
    "mp3",
    "mp4",
    "onnx",
    "bin",
    "safetensors",
    "gguf",
    "db",
    "sqlite",
    "plist",
    "prefab",
    "unity",
    "lock",
    "dic",
    "exe",
    "dll",
];
/// Source file extensions. `llama.cpp` / `Next.js` are products, `index.ts` is a file.
pub(crate) const CODE_EXT: &[&str] = &[
    "rs", "py", "ts", "tsx", "js", "jsx", "mjs", "go", "java", "kt", "swift", "cs", "c", "cc",
    "cpp", "h", "hpp", "rb", "php",
];

/// `true` if `ext` (lowercase, without the dot) is a known file extension.
pub(crate) fn is_file_extension(ext: &str) -> bool {
    DATA_EXT.contains(&ext) || CODE_EXT.contains(&ext)
}

fn listed(w: &str) -> bool {
    EN.contains(w) || PROG.contains(w)
}

/// `true` if the lowercase ASCII word is a general English word or programming vocabulary.
/// Regular plurals of listed words (`readings`, `categories`, `matches`) count as listed.
pub(crate) fn is_stopword(lower: &str) -> bool {
    if listed(lower) {
        return true;
    }
    if let Some(stem) = lower.strip_suffix("ies") {
        if listed(&format!("{stem}y")) {
            return true;
        }
    }
    if let Some(stem) = lower.strip_suffix("es") {
        if stem.len() >= 3 && listed(stem) {
            return true;
        }
    }
    lower
        .strip_suffix('s')
        .is_some_and(|stem| stem.len() >= 3 && !stem.ends_with('s') && listed(stem))
}

/// `true` if the Japanese word is too general to be a useful dictionary term.
pub(crate) fn is_ja_stopword(s: &str) -> bool {
    JA.contains(s)
}

/// `true` if `s` is a known command-line tool name (`cargo`, `npm`, `uv`, ...).
pub(crate) fn is_command_head(s: &str) -> bool {
    COMMANDS.contains(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_are_loaded_and_comments_skipped() {
        assert!(is_stopword("the"));
        assert!(is_stopword("return"));
        assert!(is_stopword("tmp"));
        assert!(!is_stopword("kubernetes"));
        assert!(!is_stopword(
            "# kotoscope self-made list of general english words."
        ));
        assert!(is_ja_stopword("データ"));
        assert!(!is_ja_stopword("受注管理"));
        assert!(is_command_head("cargo"));
        assert!(!is_command_head("serde"));
    }

    #[test]
    fn programming_noun_section() {
        assert!(is_programming_noun_only("json"));
        assert!(is_programming_noun_only("yaml"));
        assert!(!is_programming_noun_only("null"), "keyword");
        assert!(!is_programming_noun_only("todo"), "placeholder");
        assert!(!is_programming_noun_only("get"), "also general English");
        assert!(!is_programming_noun_only("kubernetes"));
    }

    #[test]
    fn plural_forms_of_stopwords_are_stopwords() {
        assert!(is_stopword("readings"));
        assert!(is_stopword("modes"));
        assert!(is_stopword("categories"));
        assert!(is_stopword("matches"));
        assert!(!is_stopword("kubernetes"));
        assert!(!is_stopword("redis"));
    }

    #[test]
    fn lists_are_lowercase_and_trimmed() {
        for w in EN.iter().chain(PROG.iter()) {
            assert_eq!(*w, w.to_lowercase(), "{w}");
            assert_eq!(*w, w.trim(), "{w}");
        }
    }
}
