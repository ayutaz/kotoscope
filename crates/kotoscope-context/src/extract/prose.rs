//! Prose extractor shared by Markdown, commit messages, comments, text, PDF and DOCX.
//!
//! Works line by line. Picks up:
//! - English proper-noun-like tokens: acronyms (`RAG`), mixed case (`PostgreSQL`),
//!   dotted / hyphenated product names (`llama.cpp`, `piper-plus`, `Next.js`), capitalized
//!   words that are not general English, and multi-word names (`Claude Code`);
//! - lowercase English words *only* inside Japanese sentences (`serde を使う`);
//! - katakana words (3+ chars) and kanji compounds (2–8 chars), plus mixed runs;
//! - inline code spans, shell commands and `**emphasis**`.
//!
//! URLs, e-mail addresses, @mentions, HTML tags and credit / trailer lines are removed first,
//! and a name followed by a Japanese honorific (`さん`, `様`, `氏`...) is skipped, so that
//! person names are not extracted from free text.

use crate::candidate::{Candidate, Evidence};
use crate::filter::{is_generic, noise_reason, Noise};
use crate::lexicon::{is_command_head, is_ja_stopword, CODE_EXT, DATA_EXT};
use kotoscope_core::kana::{is_hiragana, is_kanji, is_katakana};
use kotoscope_core::TermKind;
use once_cell::sync::Lazy;
use regex::Regex;

static CREDIT_LINE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(
        r"(?i)^\s*(?:[-*>]\s*)?(?:copyright\b|©|\(c\)\s*\d|[a-z]+(?:-[a-z]+)*-by:|authors?:|maintainers?:|contributors?:|thanks to\b)",
    )
    .expect("valid regex")
});
static MD_LINK: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"!?\[([^\]]*)\]\([^)]*\)").expect("valid regex"));
static URL: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)\b[a-z][a-z0-9+.-]*://[^\s)>\]」）]*|\bwww\.[^\s)>\]」）]+")
        .expect("valid regex")
});
static EMAIL: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}").expect("valid regex")
});
static MENTION: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"@[A-Za-z0-9_][A-Za-z0-9_./-]*").expect("valid regex"));
static HTML_TAG: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"</?[A-Za-z][^>]{0,200}>").expect("valid regex"));
static INLINE_CODE: Lazy<Regex> = Lazy::new(|| Regex::new(r"`([^`]+)`").expect("valid regex"));
static EMPHASIS: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"\*\*([^*\n]{1,60}?)\*\*|(?:^|[^\w])__([^_\n]{1,60}?)__").expect("valid regex")
});
static TOKEN: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"[A-Za-z][A-Za-z0-9_]*(?:['’.\-+][A-Za-z0-9]+)*(?:\+\+|#)?").expect("valid regex")
});
static ENV_ASSIGN: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"^[A-Za-z_][A-Za-z0-9_]*=").expect("valid regex"));
static SUBCOMMAND: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"^[a-z][a-z0-9:_-]*$").expect("valid regex"));
/// A tool or sub-command word (`astro`, `add`, `create-tauri-app`).
pub(crate) static TOOL_WORD: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"^[a-z][a-z0-9-]*$").expect("valid regex"));

/// Japanese honorifics: the preceding word is a person name.
const HONORIFICS: &[&str] = &[
    "さん",
    "さま",
    "様",
    "氏",
    "君",
    "くん",
    "ちゃん",
    "先生",
    "殿",
    "部長",
    "課長",
    "社長",
];
/// Suffixes of regular English words. A lowercase word with one of these inside a Japanese
/// sentence ("isolation を検証") is ordinary English, not a name like `serde` or `tokio`.
const ENGLISH_SUFFIXES: &[&str] = &[
    "tion", "sion", "ment", "ness", "ity", "ance", "ence", "ancy", "ency", "ing", "ings", "ed",
    "ive", "ous", "able", "ible", "ship", "ure", "ism", "ist", "ize", "ise", "acy", "ary", "ory",
    "ful", "less", "ward", "wise",
];
/// Short suffixes are also common in lowercase product names (`docker`, `plotly`), so they
/// only count for words of 8+ characters (`engineer`, `operator`).
const SHORT_ENGLISH_SUFFIXES: &[&str] = &["er", "ers", "or", "ors", "ly", "al"];
const KANJI_NUMERALS: &str = "一二三四五六七八九十百千万億兆〇零";
/// Kanji that take okurigana at the end of a compound (`社内向け`, `失効済み`, `読込み`):
/// when hiragana follows, the kanji belongs to the following word, not to the compound.
const OKURIGANA_STEMS: &str =
    "向済込付合替取扱渡戻出入書読切上下立組受払引持見送届申問振割売買貸借決締続通抜落残置";
/// Suffix kanji that make a compound a phrase (`検証中`, `対応後`, `作業用`).
const PHRASE_SUFFIXES: &str = "中済後前時用的等毎別";

/// `true` if the text contains kana or kanji.
pub(crate) fn has_japanese(s: &str) -> bool {
    s.chars()
        .any(|c| is_hiragana(c) || is_katakana(c) || is_kanji(c))
}

/// Extract candidates from one line of human-written text.
pub(crate) fn extract_line(
    line: &str,
    line_no: Option<u32>,
    evidence: Evidence,
    extractor: &'static str,
    out: &mut Vec<Candidate>,
) {
    if line.trim().is_empty() || CREDIT_LINE.is_match(line) {
        return;
    }
    let ja_line = has_japanese(line);
    let emit = |out: &mut Vec<Candidate>, s: &str, kind, ev, ja| {
        out.push(Candidate::new(s, kind, ev, line_no, extractor).in_japanese(ja));
    };

    // Inline code spans first (their content is not prose).
    for cap in INLINE_CODE.captures_iter(line) {
        let Some(m) = cap.get(1) else { continue };
        let commands = shell_commands(m.as_str());
        if !commands.is_empty() {
            for (cmd, unknown_tool) in commands {
                out.push(
                    Candidate::new(
                        cmd,
                        TermKind::Command,
                        Evidence::ShellCommand,
                        line_no,
                        extractor,
                    )
                    .in_japanese(ja_line)
                    .with_unknown_tool(unknown_tool),
                );
            }
        } else if let Some((surface, kind, call)) = inline_code(m.as_str()) {
            out.push(
                Candidate::new(surface, kind, Evidence::InlineCode, line_no, extractor)
                    .in_japanese(ja_line)
                    .written_as_call(call),
            );
        }
    }
    let text = INLINE_CODE.replace_all(line, " ");
    let text = MD_LINK.replace_all(&text, "$1");
    let text = URL.replace_all(&text, " ");
    let text = EMAIL.replace_all(&text, " ");
    let text = MENTION.replace_all(&text, " ");
    let text = HTML_TAG.replace_all(&text, " ");
    let ja = has_japanese(&text);

    for cap in EMPHASIS.captures_iter(&text) {
        if let Some(m) = cap.get(1).or_else(|| cap.get(2)) {
            if let Some(kind) = emphasis_kind(m.as_str()) {
                emit(out, m.as_str().trim(), kind, Evidence::Emphasis, ja);
            }
        }
    }
    let text = text.replace("**", "  ").replace("__", "  ");

    english_tokens(&text, ja, |s, kind| emit(out, s, kind, evidence, ja));
    japanese_runs(&text, |s| {
        emit(out, s, TermKind::BusinessTerm, evidence, true)
    });
}

/// Classify the content of an inline code span: the name, its kind, and whether it was
/// written as a call (`getCollection('blog')`).
fn inline_code(content: &str) -> Option<(String, TermKind, bool)> {
    let c = content.trim();
    if c.contains(char::is_whitespace) || has_japanese(c) {
        return None;
    }
    let call = c.contains('(') && c.trim_end_matches([';', ',']).ends_with(')');
    let c = c.split('(').next().unwrap_or(c);
    let c = c
        .rsplit("::")
        .next()
        .unwrap_or(c)
        .trim_end_matches(['!', ';', ',']);
    // An attribute or an expression (`aria-label={x}`, `a=b`) is not a name.
    if c.is_empty()
        || !c.starts_with(|ch: char| ch.is_ascii_alphabetic())
        || c.contains(['=', '{', '}', '[', ']', '<', '>'])
    {
        return None;
    }
    // A CamelCase span may be a type or a product name; code definitions decide later.
    let has_lower = c.chars().any(|ch| ch.is_ascii_lowercase());
    let kind = if !has_lower && !c.contains('_') && c.len() <= 8 {
        TermKind::Abbreviation
    } else if c.contains('_') {
        TermKind::Identifier
    } else {
        TermKind::TechTerm
    };
    Some((c.to_string(), kind, call))
}

/// Kind of an emphasized span, or `None` when it is a sentence rather than a term.
fn emphasis_kind(content: &str) -> Option<TermKind> {
    let c = content.trim();
    if c.is_empty() || c.chars().any(is_hiragana) {
        return None;
    }
    if has_japanese(c) {
        return (c.chars().count() <= 12 && !c.contains(char::is_whitespace))
            .then_some(TermKind::BusinessTerm);
    }
    let words: Vec<&str> = c.split_whitespace().collect();
    let all_tokens = words
        .iter()
        .all(|w| TOKEN.find(w).is_some_and(|m| m.as_str() == *w));
    if words.is_empty() || words.len() > 4 || !all_tokens || is_generic(c) {
        return None;
    }
    let is_acronym = words.len() == 1 && !c.chars().any(|ch| ch.is_ascii_lowercase());
    Some(if is_acronym {
        TermKind::Abbreviation
    } else {
        TermKind::TechTerm
    })
}

/// Words of the first command of a shell line, without the prompt, environment
/// assignments and `sudo`.
fn command_words(s: &str) -> impl Iterator<Item = &str> {
    let mut t = s.trim();
    for prompt in ["$ ", "% ", "> ", "PS> ", "❯ "] {
        if let Some(rest) = t.strip_prefix(prompt) {
            t = rest.trim_start();
        }
    }
    let first_segment = t.split(['&', '|', ';']).next().unwrap_or("");
    first_segment
        .split_whitespace()
        .skip_while(|w| ENV_ASSIGN.is_match(w) || *w == "sudo")
}

/// Commands of one shell line, with `true` when the tool is not a known command head
/// (to be confirmed by the corpus): `cargo test`, the tool run by a package runner
/// (`npx astro add react` → `npx astro add` and `astro add`), or an unknown
/// `tool sub-command` (`astro add react` → `astro add`).
pub(crate) fn shell_commands(s: &str) -> Vec<(String, bool)> {
    let mut out = Vec::new();
    if let Some(cmd) = command_from(s) {
        out.push((cmd, false));
        if let Some(inner) = runner_command(s) {
            out.push((inner, false));
        }
    } else if let Some(cmd) = tool_subcommand(s) {
        out.push((cmd, true));
    }
    out
}

/// `tool sub-command [args]` with lowercase words and no code punctuation → `tool sub`.
fn tool_subcommand(s: &str) -> Option<String> {
    if s.contains(['=', '(', ')', '{', '}', ';', '<', '>', '"', '\'', '$', ',']) || has_japanese(s)
    {
        return None;
    }
    let words: Vec<&str> = s.split_whitespace().collect();
    if !(2..=6).contains(&words.len()) {
        return None;
    }
    let (tool, sub) = (words[0], words[1]);
    (TOOL_WORD.is_match(tool) && TOOL_WORD.is_match(sub)).then(|| format!("{tool} {sub}"))
}

/// The tool run by a package runner (`npx`, `pnpm dlx`, `npm run`...) with its first
/// sub-command: `npx @biomejs/biome check --write` → `biome check`.
pub(crate) fn runner_command(s: &str) -> Option<String> {
    let words: Vec<&str> = command_words(s).collect();
    let rest = match words.as_slice() {
        ["npx" | "bunx" | "pnpx", rest @ ..] => rest,
        ["npm" | "pnpm" | "yarn" | "bun", "run" | "exec" | "dlx" | "x", rest @ ..] => rest,
        _ => return None,
    };
    let mut args = rest.iter().skip_while(|w| w.starts_with('-'));
    let package = args.next()?;
    // `@scope/name@version` → `name`
    let name = package.strip_prefix('@').map_or(*package, |scoped| {
        scoped.split_once('/').map_or(scoped, |(_, n)| n)
    });
    let tool = name.split('@').next().unwrap_or(name);
    let sub = args.next()?;
    (TOOL_WORD.is_match(tool) && TOOL_WORD.is_match(sub)).then(|| format!("{tool} {sub}"))
}

/// If `s` is a shell command line starting with a known tool (`cargo test -p x`),
/// returns its normalized head (`cargo test`): the tool plus up to two sub-command words.
pub(crate) fn command_from(s: &str) -> Option<String> {
    let mut words = command_words(s);
    let head = words.next()?;
    if !is_command_head(head) {
        return None;
    }
    let mut parts = vec![head];
    parts.extend(words.take_while(|w| SUBCOMMAND.is_match(w)).take(2));
    Some(parts.join(" "))
}

/// Scan English tokens of one cleaned line, calling `emit(surface, kind)`.
fn english_tokens(text: &str, ja: bool, mut emit: impl FnMut(&str, TermKind)) {
    struct Tok<'a> {
        s: &'a str,
        start: usize,
        end: usize,
        at_sentence_start: bool,
    }
    let mut toks: Vec<Tok> = Vec::new();
    for m in TOKEN.find_iter(text) {
        let prev = text[..m.start()].chars().next_back();
        if prev.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.' || c == '-') {
            continue; // part of a number, hash or path
        }
        let before = text[..m.start()].trim_end();
        let at_sentence_start = before.is_empty()
            || before.ends_with([
                '.', '!', '?', ':', '。', '！', '？', '-', '*', '#', '>', '|', '(', '「', '[',
            ])
            || before.chars().last().is_some_and(|c| c.is_ascii_digit());
        toks.push(Tok {
            s: m.as_str(),
            start: m.start(),
            end: m.end(),
            at_sentence_start,
        });
    }
    let whole_line_is_one_token = toks.len() == 1 && !ja;

    // Multi-word names: runs of capitalized tokens separated by single spaces.
    let capitalized = |t: &Tok| t.s.starts_with(|c: char| c.is_ascii_uppercase());
    let mut in_phrase = vec![false; toks.len()];
    let mut i = 0;
    while i < toks.len() {
        let mut j = i;
        while j + 1 < toks.len()
            && capitalized(&toks[j])
            && capitalized(&toks[j + 1])
            && &text[toks[j].end..toks[j + 1].start] == " "
        {
            j += 1;
        }
        if j > i && j - i < 4 && capitalized(&toks[i]) {
            let mut first = i;
            while first < j && is_generic(toks[first].s) {
                first += 1;
            }
            if j > first {
                let phrase = &text[toks[first].start..toks[j].end];
                if !is_generic(phrase) {
                    emit(phrase, TermKind::TechTerm);
                    in_phrase[first..=j].iter_mut().for_each(|x| *x = true);
                }
            }
        }
        i = j + 1;
    }

    for (k, t) in toks.iter().enumerate() {
        // Inside "Hugging Face" only distinctive members ("GitHub" of "GitHub Actions")
        // stand on their own; plain capitalized words ("Face") do not.
        let distinctive =
            t.s.chars()
                .skip(1)
                .any(|c| c.is_ascii_uppercase() || c.is_ascii_digit());
        if in_phrase[k] && !distinctive {
            continue;
        }
        if let Some(kind) = classify_token(t.s, t.at_sentence_start && !whole_line_is_one_token, ja)
        {
            emit(t.s, kind);
        }
    }
}

/// Decide whether a single English token is a term candidate, and of which kind.
fn classify_token(tok: &str, at_sentence_start: bool, ja: bool) -> Option<TermKind> {
    // Identifiers made of general words (`useState`) are decided later, from the corpus.
    let noise = noise_reason(tok).filter(|n| *n != Noise::GenericIdentifier);
    if tok.contains(['\'', '’']) || noise.is_some() {
        return None;
    }
    let has_lower = tok.chars().any(|c| c.is_ascii_lowercase());
    let has_upper = tok.chars().any(|c| c.is_ascii_uppercase());
    if !has_lower && has_upper {
        return Some(if tok.contains('_') {
            TermKind::Identifier
        } else if tok.chars().count() <= 8 {
            TermKind::Abbreviation
        } else {
            TermKind::TechTerm
        });
    }
    if let Some((base, ext)) = tok.rsplit_once('.') {
        let ext = ext.to_ascii_lowercase();
        if DATA_EXT.contains(&ext.as_str()) {
            return (!is_generic(base)).then_some(TermKind::FilePath);
        }
        if CODE_EXT.contains(&ext.as_str()) {
            if base.starts_with(|c: char| c.is_ascii_uppercase()) {
                return Some(TermKind::TechTerm);
            }
            if base.contains('_') {
                return Some(TermKind::FilePath);
            }
            return (!is_generic(base)).then_some(TermKind::TechTerm);
        }
    }
    if tok.contains(['.', '-', '+', '#']) {
        return Some(TermKind::TechTerm);
    }
    if tok.contains('_') {
        return Some(TermKind::Identifier);
    }
    let internal_upper = tok.chars().skip(1).any(|c| c.is_ascii_uppercase());
    if internal_upper {
        return Some(TermKind::TechTerm);
    }
    if has_upper {
        // Plain capitalized word ("Kubernetes"): at the start of an English sentence it may
        // just be capitalized grammar, so require a mid-sentence position there.
        return (!at_sentence_start || ja).then_some(TermKind::TechTerm);
    }
    // Plain lowercase word: only an English word written inside a Japanese sentence
    // ("serde を使う") is evidence of being typed as a term, and regular English words
    // ("isolation") are not names.
    let no_digits = !tok.chars().any(|c| c.is_ascii_digit());
    let regular_english = no_digits
        && ((tok.len() >= 6 && ENGLISH_SUFFIXES.iter().any(|s| tok.ends_with(s)))
            || (tok.len() >= 8 && SHORT_ENGLISH_SUFFIXES.iter().any(|s| tok.ends_with(s))));
    (ja && tok.chars().count() >= 3 && !regular_english).then_some(TermKind::TechTerm)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Script {
    Kanji,
    Katakana,
}

fn script_of(c: char) -> Option<Script> {
    if is_kanji(c) {
        Some(Script::Kanji)
    } else if is_katakana(c) || c == 'ー' || c == '・' {
        Some(Script::Katakana)
    } else {
        None
    }
}

/// Scan katakana / kanji runs of one line, calling `emit(surface)`.
fn japanese_runs(text: &str, mut emit: impl FnMut(&str)) {
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let mut i = 0;
    while i < chars.len() {
        if script_of(chars[i].1).is_none() {
            i += 1;
            continue;
        }
        let mut j = i;
        while j < chars.len() && script_of(chars[j].1).is_some() {
            j += 1;
        }
        let start = chars[i].0;
        let end = chars.get(j).map_or(text.len(), |c| c.0);
        let mut run = text[start..end].trim_matches(['・', 'ー']);
        let rest = &text[end..];
        let person =
            HONORIFICS.iter().any(|h| rest.starts_with(h)) || run.ends_with(['様', '氏', '殿']);
        if rest.starts_with(is_hiragana) {
            if let Some(last) = run.chars().last().filter(|c| OKURIGANA_STEMS.contains(*c)) {
                run = &run[..run.len() - last.len_utf8()];
            }
        }
        if run.chars().count() >= 3 && run.chars().all(is_kanji) {
            if let Some(last) = run.chars().last().filter(|c| PHRASE_SUFFIXES.contains(*c)) {
                run = &run[..run.len() - last.len_utf8()];
            }
        }
        if !person && !run.is_empty() {
            japanese_run(run, &mut emit);
        }
        i = j;
    }
}

fn japanese_run(run: &str, emit: &mut impl FnMut(&str)) {
    // Split into same-script segments.
    let mut segments: Vec<(Script, String)> = Vec::new();
    for c in run.chars() {
        let Some(sc) = script_of(c) else { continue };
        match segments.last_mut() {
            Some((last, seg)) if *last == sc || (c == 'ー' && *last == Script::Katakana) => {
                seg.push(c)
            }
            _ => segments.push((sc, c.to_string())),
        }
    }
    let valid = |sc: Script, s: &str| -> bool {
        let s = s.trim_matches(['・', 'ー']);
        let n = s.chars().count();
        if is_ja_stopword(s) {
            return false;
        }
        match sc {
            Script::Kanji => {
                let numerals = s.chars().filter(|c| KANJI_NUMERALS.contains(*c)).count();
                (2..=8).contains(&n) && numerals * 2 < n
            }
            Script::Katakana => (3..=24).contains(&n),
        }
    };
    if segments.len() == 1 {
        let (sc, s) = &segments[0];
        if valid(*sc, s) {
            emit(s.trim_matches(['・', 'ー']));
        }
        return;
    }
    // Generic words at the edges ("ノード追加", "需要予測モデル") are not part of the term.
    let generic = |s: &str| is_ja_stopword(s.trim_matches(['・', 'ー']));
    let first = segments.iter().position(|(_, s)| !generic(s));
    let last = segments.iter().rposition(|(_, s)| !generic(s));
    if let (Some(first), Some(last)) = (first, last) {
        let core: String = segments[first..=last]
            .iter()
            .map(|(_, s)| s.as_str())
            .collect();
        let any_specific = segments[first..=last].iter().any(|(sc, s)| valid(*sc, s));
        if last > first && any_specific && core.chars().count() <= 12 {
            emit(&core);
        }
    }
    for (sc, s) in &segments {
        if valid(*sc, s) {
            emit(s.trim_matches(['・', 'ー']));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::candidate::test_util::*;
    use kotoscope_core::TermKind;

    fn run(line: &str) -> Vec<Candidate> {
        let mut out = Vec::new();
        extract_line(line, Some(1), Evidence::Prose, "prose", &mut out);
        out
    }

    #[test]
    fn english_terms_in_japanese_sentence() {
        let c = run("PostgreSQL と Kubernetes 上で動き、ONNX モデルで RAG を試す。serde も使う。");
        for t in ["PostgreSQL", "Kubernetes", "serde"] {
            let x = find(&c, t).unwrap_or_else(|| panic!("{t}"));
            assert!(x.ja_context, "{t}");
        }
        assert!(has(&c, "ONNX", TermKind::Abbreviation));
        assert!(has(&c, "RAG", TermKind::Abbreviation));
    }

    #[test]
    fn product_names_with_dots_and_hyphens() {
        let c = run(
            "ローカル推論は llama.cpp と piper-plus、画面は Next.js、C++ と C# も。Zero-Shot で。",
        );
        for t in [
            "llama.cpp",
            "piper-plus",
            "Next.js",
            "C++",
            "C#",
            "Zero-Shot",
        ] {
            assert!(has_surface(&c, t), "{t}");
        }
    }

    #[test]
    fn multi_word_proper_nouns() {
        let c = run("We use Claude Code and GitHub Actions. The Docker image is small.");
        assert!(has_surface(&c, "Claude Code"));
        assert!(has_surface(&c, "GitHub Actions"));
        assert!(has_surface(&c, "Docker"));
        assert!(!has_surface(&c, "We"));
        assert!(!has_surface(&c, "The"));
        assert!(!has_surface(&c, "The Docker"));
        assert!(!find(&c, "Docker").expect("docker").ja_context);
        assert!(has_surface(&c, "GitHub"), "distinctive member of a phrase");
        let c = run("We fine-tune models from Hugging Face every week.");
        assert!(has_surface(&c, "Hugging Face"));
        assert!(!has_surface(&c, "Hugging"));
        assert!(!has_surface(&c, "Face"));
    }

    #[test]
    fn regular_english_words_in_japanese_sentences_are_ignored() {
        let c = run("isolation と concurrency を検証し、readings と derived を確認。serde と tokio と fcitx5 を使う。");
        for bad in ["isolation", "concurrency", "readings", "derived"] {
            assert!(!has_surface(&c, bad), "{bad}");
        }
        let c2 = run("docker と plotly と jupyter で可視化する。");
        for good in ["docker", "plotly", "jupyter"] {
            assert!(has_surface(&c2, good), "{good}");
        }
        for good in ["serde", "tokio", "fcitx5"] {
            assert!(has_surface(&c, good), "{good}");
        }
    }

    #[test]
    fn plain_english_words_are_ignored_outside_japanese() {
        let c = run("this tool scans the project and builds a dictionary");
        assert!(c.is_empty(), "{c:?}");
    }

    #[test]
    fn japanese_katakana_and_kanji_compounds() {
        let c = run(
            "受注管理システムの与信チェックをコンテキストエンジンで行う。データを確認する場合。",
        );
        assert!(has(&c, "受注管理", TermKind::BusinessTerm));
        assert!(
            !has_surface(&c, "受注管理システム"),
            "generic edge segment is trimmed"
        );
        assert!(has(&c, "与信", TermKind::BusinessTerm));
        assert!(has(&c, "コンテキストエンジン", TermKind::BusinessTerm));
        assert!(!has_surface(&c, "データ"));
        assert!(!has_surface(&c, "場合"));
        assert!(!has_surface(&c, "確認"));
    }

    #[test]
    fn okurigana_and_suffix_fragments_are_trimmed() {
        let c = run("社内向けの台帳。トークンは失効済み。検証中の需要予測。ノード追加と仕様変更。");
        for bad in ["社内向", "失効済", "検証中", "ノード追加"] {
            assert!(!has_surface(&c, bad), "{bad}");
        }
        for good in ["失効", "需要予測", "ノード", "仕様変更", "台帳"] {
            assert!(has_surface(&c, good), "{good}");
        }
    }

    #[test]
    fn honorific_marks_person_names_which_are_skipped() {
        let c = run("山田さんと佐藤様、スズキ氏に受注管理を相談した。");
        assert!(!any_contains(&c, "山田"));
        assert!(!any_contains(&c, "佐藤"));
        assert!(!any_contains(&c, "スズキ"));
        assert!(has_surface(&c, "受注管理"));
    }

    #[test]
    fn urls_emails_mentions_and_credits_are_removed() {
        let c =
            run("詳細は https://Example.com/Docs/PageName と hanako@example.com、@someone へ。");
        assert!(!any_contains(&c, "Example"));
        assert!(!any_contains(&c, "PageName"));
        assert!(!any_contains(&c, "hanako"));
        assert!(!any_contains(&c, "someone"));
        assert!(run("Copyright (c) 2024 Jiro Suzuki").is_empty());
        assert!(run("Co-authored-by: Jiro Suzuki <j@example.com>").is_empty());
    }

    #[test]
    fn markdown_links_keep_text() {
        let c = run("[Tsubame Docs](https://example.com/TsubameInternal) を参照");
        assert!(has_surface(&c, "Tsubame Docs"));
        assert!(!any_contains(&c, "TsubameInternal"));
    }

    #[test]
    fn inline_code_and_commands() {
        let c =
            run("`cargo test -p tsubame` で確認し、`OrderLedger` と `extract_terms()` を読む。");
        assert!(has(&c, "cargo test", TermKind::Command));
        assert!(has(&c, "OrderLedger", TermKind::TechTerm));
        assert!(has_surface(&c, "extract_terms"));
        let x = find(&c, "OrderLedger").expect("inline code");
        assert_eq!(x.evidence, Evidence::InlineCode);
        assert!(!x.written_as_call);
    }

    #[test]
    fn inline_code_calls_are_marked() {
        let c =
            run("`getCollection('blog')` と `prefetch()` と `Foo::bar()` と `getEntry` を使う。");
        for name in ["getCollection", "prefetch", "bar"] {
            assert!(find(&c, name).expect(name).written_as_call, "{name}");
        }
        assert!(!find(&c, "getEntry").expect("getEntry").written_as_call);
        // JSX attributes and expressions are not names.
        let c = run("`aria-label={label()}` と `onClick={() => go()}` を書く。");
        assert!(!c.iter().any(|x| x.surface.contains('=')), "{c:?}");
    }

    #[test]
    fn emphasis() {
        let c = run("これは **受注管理** と __HanamiPay__ の話。**必ずやること** は除外。");
        assert_eq!(
            find(&c, "受注管理").map(|x| x.evidence),
            Some(Evidence::Emphasis)
        );
        assert!(c
            .iter()
            .any(|x| x.surface == "HanamiPay" && x.evidence == Evidence::Emphasis));
        assert!(!any_contains(&c, "必ず"));
    }

    #[test]
    fn command_detection() {
        assert_eq!(
            command_from("cargo test -p x").as_deref(),
            Some("cargo test")
        );
        assert_eq!(
            command_from("$ npm run build").as_deref(),
            Some("npm run build")
        );
        assert_eq!(
            command_from("RUST_LOG=debug uv run pytest -q").as_deref(),
            Some("uv run pytest")
        );
        assert_eq!(
            command_from("git clone https://x/y").as_deref(),
            Some("git clone")
        );
        assert_eq!(
            command_from("python -m venv .venv").as_deref(),
            Some("python")
        );
        assert_eq!(command_from("let x = 1;"), None);
        assert_eq!(command_from("echo hi"), None);
    }

    #[test]
    fn runner_commands_name_the_inner_tool() {
        let r = |s: &str| runner_command(s);
        assert_eq!(
            r("npx @biomejs/biome check --write ./src").as_deref(),
            Some("biome check")
        );
        assert_eq!(r("npx astro add react").as_deref(), Some("astro add"));
        assert_eq!(r("$ npm run tauri dev").as_deref(), Some("tauri dev"));
        assert_eq!(r("npx -y astro@latest dev").as_deref(), Some("astro dev"));
        assert_eq!(r("pnpm dlx create-tauri-app"), None, "no sub-command");
        assert_eq!(r("npm run build"), None, "a script, not a tool");
        assert_eq!(r("cargo test"), None, "not a runner");
    }

    #[test]
    fn inline_code_tool_and_subcommand() {
        let c = run("`astro add react` でインテグレーションを追加する。");
        let cmd = find(&c, "astro add").expect("astro add");
        assert_eq!(cmd.kind, TermKind::Command);
        assert!(cmd.unknown_tool, "astro is not a built-in command head");
        let c = run("Run `npx astro add react` first.");
        let inner = find(&c, "astro add").expect("inner command of npx");
        assert!(!inner.unknown_tool, "run through npx, so it is a tool");
        let c = run("Set `let x = 1` and `foo(bar baz)`.");
        assert!(!c.iter().any(|x| x.kind == TermKind::Command));
    }

    #[test]
    fn version_numbers_and_hashes_are_not_terms() {
        let c = run("v1.2.3 で修正 (commit 3f2a9c1d)、Python 3.12 対応。");
        assert!(!any_contains(&c, "v1"));
        assert!(!any_contains(&c, "3f2a9c1d"));
        assert!(has_surface(&c, "Python"));
    }
}
