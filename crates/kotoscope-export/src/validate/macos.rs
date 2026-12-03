//! macOS 追加辞書 (text) and ユーザ辞書 (plist) validators.

use super::{check_length, check_safe_reading, check_text_field, decode_utf8, split_lines, Issues};
use crate::pos::MACOS_TEXT_POS;
use crate::rules::{
    macos_needs_quote, MACOS_PLIST_RULES, MACOS_TEXT_MAX_LINE_CHARS, MACOS_TEXT_RULES,
};
use std::collections::HashSet;

/// Strips a UTF-8 BOM (warning: the official files have none) and decodes.
fn decode_utf8_text(bytes: &[u8], issues: &mut Issues) -> Option<String> {
    let body = match bytes {
        [0xEF, 0xBB, 0xBF, rest @ ..] => {
            issues.warn(
                None,
                "bom",
                "UTF-8 の BOM が付いている（受け付けるかは未確認）",
            );
            rest
        }
        _ => bytes,
    };
    decode_utf8(body, issues)
}

struct TextField {
    text: String,
    quoted: bool,
}

/// Parses `a,"b ""c""",d` style fields.
fn parse_fields(line: &str) -> Result<Vec<TextField>, String> {
    let mut fields = Vec::new();
    let mut chars = line.chars().peekable();
    loop {
        let mut text = String::new();
        if chars.peek() == Some(&'"') {
            chars.next();
            loop {
                match chars.next() {
                    None => return Err("閉じる \" が無い".to_string()),
                    Some('"') if chars.peek() == Some(&'"') => {
                        chars.next();
                        text.push('"');
                    }
                    Some('"') => break,
                    Some(c) => text.push(c),
                }
            }
            fields.push(TextField { text, quoted: true });
            match chars.next() {
                None => return Ok(fields),
                Some(',') => continue,
                Some(c) => return Err(format!("閉じる \" の直後に {c:?} がある")),
            }
        }
        loop {
            match chars.next() {
                None => {
                    fields.push(TextField {
                        text,
                        quoted: false,
                    });
                    return Ok(fields);
                }
                Some(',') => break,
                Some('"') => return Err("引用符で囲まれていない欄に \" がある".to_string()),
                Some(c) => text.push(c),
            }
        }
        fields.push(TextField {
            text,
            quoted: false,
        });
    }
}

fn check_quoting(f: &TextField, label: &str, line: Option<usize>, issues: &mut Issues) {
    if macos_needs_quote(&f.text) && !f.quoted {
        issues.error(
            line,
            "quote",
            format!("{label}にカンマ・空白・\" を含むのに引用符で囲まれていない"),
        );
    }
}

pub(super) fn inspect_text(bytes: &[u8], issues: &mut Issues) -> usize {
    let rules = MACOS_TEXT_RULES;
    let Some(text) = decode_utf8_text(bytes, issues) else {
        return 0;
    };
    if text.contains('\r') {
        issues.warn(
            None,
            "newline",
            "CR を含む（改行の扱いは未確認。LF を推奨）",
        );
    }
    let mut entries = 0;
    let mut seen = HashSet::new();
    for (no, line) in split_lines(&text) {
        if line.is_empty() {
            continue;
        }
        let at = Some(no);
        entries += 1;
        let chars = line.chars().count();
        if chars > MACOS_TEXT_MAX_LINE_CHARS {
            issues.error(
                at,
                "length",
                format!("1 行が長すぎる（{chars} 文字 > 上限 {MACOS_TEXT_MAX_LINE_CHARS} 文字）"),
            );
        }
        let fields = match parse_fields(line) {
            Ok(f) => f,
            Err(msg) => {
                issues.error(at, "quote", msg);
                continue;
            }
        };
        let shape_ok = fields.len() == 3
            || (fields.len() == 5 && fields[3].text.is_empty() && !fields[3].quoted);
        if !shape_ok {
            issues.error(
                at,
                "columns",
                format!(
                    "欄が {} 個（読み,単語,品詞 または 読み,単語,品詞,,メモ）",
                    fields.len()
                ),
            );
            continue;
        }
        let (reading, surface, pos) = (&fields[0], &fields[1], &fields[2]);
        check_safe_reading(&reading.text, rules.reading, at, issues);
        check_text_field(&surface.text, "単語", true, at, issues);
        check_length(&surface.text, rules.surface, "単語", at, issues);
        check_quoting(surface, "単語", at, issues);
        if let Some(memo) = fields.get(4) {
            check_text_field(&memo.text, "メモ", false, at, issues);
            check_quoting(memo, "メモ", at, issues);
        }
        if !MACOS_TEXT_POS.contains(&pos.text.as_str()) {
            issues.error(
                at,
                "pos",
                format!("品詞 {:?} は追加辞書の品詞名に無い", pos.text),
            );
        }
        if !seen.insert((reading.text.clone(), surface.text.clone(), pos.text.clone())) {
            issues.warn(at, "duplicate", "同じ読み・単語・品詞の行が前にある");
        }
    }
    entries
}

/// Simplified XML event used by the plist checker.
#[derive(Debug)]
enum Ev {
    Decl {
        version: String,
        encoding: Option<String>,
    },
    DocType(String),
    Start(String, Vec<(String, String)>),
    End(String),
    Empty(String),
    Text(String),
}

fn line_of(text: &str, pos: usize) -> usize {
    text.as_bytes()[..pos.min(text.len())]
        .iter()
        .filter(|b| **b == b'\n')
        .count()
        + 1
}

/// Reads the document into simplified events. Reports `xml` on a parse error.
///
/// quick-xml reports `&amp;`-style references as separate `GeneralRef` events,
/// so a text run and the references inside it are joined back into one
/// [`Ev::Text`] (the line is that of the run's first piece).
fn read_events(text: &str, issues: &mut Issues) -> Option<Vec<(usize, Ev)>> {
    use quick_xml::events::Event;
    let mut reader = quick_xml::Reader::from_str(text);
    let mut out: Vec<(usize, Ev)> = Vec::new();
    // Whether the last event was part of a text run (text or reference).
    let mut in_text_run = false;
    loop {
        let pos = usize::try_from(reader.buffer_position()).unwrap_or(usize::MAX);
        let event = match reader.read_event() {
            Ok(e) => e,
            Err(e) => {
                let at = usize::try_from(reader.error_position()).unwrap_or(usize::MAX);
                issues.error(
                    Some(line_of(text, at)),
                    "xml",
                    format!("XML として不正: {e}"),
                );
                return None;
            }
        };
        let line = line_of(text, pos);
        let piece = match &event {
            Event::Text(t) => Some(t.to_string()),
            Event::GeneralRef(r) => match resolve_reference(r) {
                Ok(s) => Some(s),
                Err(e) => {
                    issues.error(Some(line), "xml", format!("文字参照が不正: {e}"));
                    return None;
                }
            },
            _ => None,
        };
        if let Some(piece) = piece {
            match out.last_mut() {
                Some((_, Ev::Text(run))) if in_text_run => run.push_str(&piece),
                _ => out.push((line, Ev::Text(piece))),
            }
            in_text_run = true;
            continue;
        }
        in_text_run = false;
        let ev = match event {
            Event::Eof => return Some(out),
            Event::Decl(d) => {
                let version = d.version().map(|v| v.into_owned());
                let encoding = d.encoding().map(|e| e.map(|e| e.into_owned()));
                match (version, encoding.transpose()) {
                    (Ok(version), Ok(encoding)) => Ev::Decl { version, encoding },
                    _ => {
                        issues.error(Some(line), "xml", "XML 宣言が不正");
                        return None;
                    }
                }
            }
            Event::DocType(t) => Ev::DocType(t.to_string()),
            Event::Start(s) => {
                let name = s.name().as_ref().to_owned();
                let mut attrs = Vec::new();
                for a in s.attributes() {
                    match a {
                        Ok(a) => attrs.push((a.key.as_ref().to_owned(), a.value.into_owned())),
                        Err(e) => {
                            issues.error(Some(line), "xml", format!("属性が不正: {e}"));
                            return None;
                        }
                    }
                }
                Ev::Start(name, attrs)
            }
            Event::End(e) => Ev::End(e.name().as_ref().to_owned()),
            Event::Empty(e) => Ev::Empty(e.name().as_ref().to_owned()),
            Event::CData(c) => Ev::Text(c.to_string()),
            Event::Text(_) | Event::GeneralRef(_) | Event::Comment(_) | Event::PI(_) => continue,
        };
        out.push((line, ev));
    }
}

/// Resolves a character reference (`&#38;`) or one of the five predefined XML
/// entities (`&amp;`). Any other entity is an error: a plist declares none.
fn resolve_reference(r: &quick_xml::events::BytesRef<'_>) -> Result<String, String> {
    match r.resolve_char_ref() {
        Ok(Some(c)) => Ok(c.to_string()),
        Ok(None) => quick_xml::escape::resolve_xml_entity(r)
            .map(str::to_owned)
            .ok_or_else(|| format!("未定義の実体参照 &{};", &**r)),
        Err(e) => Err(e.to_string()),
    }
}

/// Cursor over events that skips whitespace-only text between elements.
struct Cursor<'a> {
    events: &'a [(usize, Ev)],
    i: usize,
}

impl<'a> Cursor<'a> {
    fn skip_ws(&mut self) {
        while let Some((_, Ev::Text(t))) = self.events.get(self.i) {
            if !t.trim().is_empty() {
                break;
            }
            self.i += 1;
        }
    }

    fn next(&mut self) -> Option<&'a (usize, Ev)> {
        self.skip_ws();
        let e = self.events.get(self.i);
        self.i += 1;
        e
    }

    fn peek(&mut self) -> Option<&'a (usize, Ev)> {
        self.skip_ws();
        self.events.get(self.i)
    }

    fn line(&self) -> Option<usize> {
        self.events.get(self.i.saturating_sub(1)).map(|e| e.0)
    }

    /// Text content up to the end tag `name` (exact, whitespace kept).
    fn text_until_end(&mut self, name: &str) -> Option<String> {
        let mut text = String::new();
        loop {
            match self.events.get(self.i) {
                Some((_, Ev::Text(t))) => {
                    text.push_str(t);
                    self.i += 1;
                }
                Some((_, Ev::End(n))) if n == name => {
                    self.i += 1;
                    return Some(text);
                }
                _ => return None,
            }
        }
    }
}

fn structure(issues: &mut Issues, line: Option<usize>, msg: impl Into<String>) {
    issues.error(line, "structure", msg);
}

/// Reads `<key>name</key>` followed by `<string>value</string>` (or `<string/>`).
fn read_pair(c: &mut Cursor<'_>, issues: &mut Issues) -> Option<(String, String)> {
    match c.next() {
        Some((_, Ev::Start(n, _))) if n == "key" => {}
        _ => {
            structure(issues, c.line(), "<dict> の中に <key> が無い");
            return None;
        }
    }
    let Some(key) = c.text_until_end("key") else {
        structure(issues, c.line(), "<key> の中身が文字列でない");
        return None;
    };
    let value = match c.next() {
        Some((_, Ev::Start(n, _))) if n == "string" => c.text_until_end("string"),
        Some((_, Ev::Empty(n))) if n == "string" => Some(String::new()),
        _ => None,
    };
    match value {
        Some(v) => Some((key, v)),
        None => {
            structure(
                issues,
                c.line(),
                format!("<key>{key}</key> の値が <string> でない"),
            );
            None
        }
    }
}

/// Reads one `<dict>` (after its start tag). Returns (phrase, shortcut, line).
fn read_dict(c: &mut Cursor<'_>, issues: &mut Issues) -> Option<(String, String)> {
    let start_line = c.line();
    let (mut phrase, mut shortcut) = (None, None);
    loop {
        if let Some((_, Ev::End(n))) = c.peek() {
            if n == "dict" {
                c.next();
                break;
            }
        }
        let (key, value) = read_pair(c, issues)?;
        let slot = match key.as_str() {
            "phrase" => &mut phrase,
            "shortcut" => &mut shortcut,
            other => {
                structure(
                    issues,
                    c.line(),
                    format!("未知のキー {other:?}（phrase と shortcut だけ）"),
                );
                return None;
            }
        };
        if slot.replace(value).is_some() {
            structure(issues, c.line(), format!("キー {key:?} が重複している"));
            return None;
        }
    }
    match (phrase, shortcut) {
        (Some(p), Some(s)) => Some((p, s)),
        _ => {
            structure(
                issues,
                start_line,
                "<dict> に phrase と shortcut の両方が必要",
            );
            None
        }
    }
}

pub(super) fn inspect_plist(bytes: &[u8], issues: &mut Issues) -> usize {
    let rules = MACOS_PLIST_RULES;
    let Some(text) = decode_utf8_text(bytes, issues) else {
        return 0;
    };
    let Some(events) = read_events(&text, issues) else {
        return 0;
    };
    let mut c = Cursor {
        events: &events,
        i: 0,
    };

    match c.next() {
        Some((line, Ev::Decl { version, encoding })) => {
            if version != "1.0" {
                issues.error(
                    Some(*line),
                    "header",
                    format!("XML の版が {version:?}（1.0 が必要）"),
                );
            }
            if !encoding
                .as_deref()
                .is_some_and(|e| e.eq_ignore_ascii_case("UTF-8"))
            {
                issues.error(
                    Some(*line),
                    "encoding",
                    format!("XML 宣言の encoding が UTF-8 でない（{encoding:?}）"),
                );
            }
        }
        _ => {
            issues.error(Some(1), "header", "XML 宣言が無い");
            return 0;
        }
    }
    match c.next() {
        Some((_, Ev::DocType(d))) if d.trim_start().starts_with("plist") => {}
        _ => {
            issues.error(c.line(), "header", "plist の DOCTYPE が無い");
            return 0;
        }
    }
    match c.next() {
        Some((_, Ev::Start(n, attrs))) if n == "plist" => {
            if !attrs.iter().any(|(k, v)| k == "version" && v == "1.0") {
                structure(issues, c.line(), "<plist version=\"1.0\"> でない");
            }
        }
        _ => {
            structure(issues, c.line(), "ルート要素が <plist> でない");
            return 0;
        }
    }
    let mut entries = 0;
    let mut seen = HashSet::new();
    match c.next() {
        Some((_, Ev::Start(n, _))) if n == "array" => loop {
            match c.next() {
                Some((line, Ev::Start(n, _))) if n == "dict" => {
                    let at = Some(*line);
                    let Some((phrase, shortcut)) = read_dict(&mut c, issues) else {
                        return entries;
                    };
                    entries += 1;
                    check_text_field(&phrase, "phrase（単語）", true, at, issues);
                    check_length(&phrase, rules.surface, "phrase（単語）", at, issues);
                    check_text_field(&shortcut, "shortcut（読み）", false, at, issues);
                    check_safe_reading(&shortcut, rules.reading, at, issues);
                    if !seen.insert((shortcut, phrase)) {
                        issues.warn(at, "duplicate", "同じ phrase と shortcut の組が前にある");
                    }
                }
                Some((_, Ev::Empty(n))) if n == "dict" => {
                    structure(issues, c.line(), "空の <dict/>");
                    return entries;
                }
                Some((_, Ev::End(n))) if n == "array" => break,
                _ => {
                    structure(
                        issues,
                        c.line(),
                        "<array> の中に <dict> 以外がある、または途中で終わっている",
                    );
                    return entries;
                }
            }
        },
        Some((_, Ev::Empty(n))) if n == "array" => {}
        _ => {
            structure(issues, c.line(), "<plist> の直下が <array> でない");
            return 0;
        }
    }
    match c.next() {
        Some((_, Ev::End(n))) if n == "plist" => {}
        _ => {
            structure(issues, c.line(), "</plist> で終わっていない");
            return entries;
        }
    }
    if c.next().is_some() {
        structure(issues, c.line(), "</plist> の後に余分な内容がある");
    }
    entries
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn field_parser() {
        let f = parse_fields("a,\"b,\"\"c\"\"\",,").unwrap();
        let texts: Vec<_> = f.iter().map(|f| (f.text.as_str(), f.quoted)).collect();
        assert_eq!(
            texts,
            vec![("a", false), ("b,\"c\"", true), ("", false), ("", false)]
        );
        assert!(parse_fields("\"x\"\"").is_err());
    }

    #[test]
    fn plist_edge_cases() {
        let head =
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"x\" \"y\">\n";
        let check = |body: &str| {
            let mut issues = Issues::default();
            let n = inspect_plist(format!("{head}{body}").as_bytes(), &mut issues);
            (n, issues.0.iter().map(|i| i.code).collect::<Vec<_>>())
        };
        assert_eq!(
            check("<plist version=\"1.0\"><array/></plist>"),
            (0, vec![])
        );
        assert_eq!(
            check("<plist version=\"1.0\"><array></array></plist>"),
            (0, vec![])
        );
        assert_eq!(check("<plist><array/></plist>").1, vec!["structure"]);
        assert_eq!(
            check("<plist version=\"1.0\"><array/></plist><x/>").1,
            vec!["structure"]
        );
        assert_eq!(
            check("<plist version=\"1.0\"><array><dict/></array></plist>").1,
            vec!["structure"]
        );
        assert_eq!(
            check("<plist version=\"1.0\"><array><string/></array></plist>").1,
            vec!["structure"]
        );
        let dup =
            "<dict><key>phrase</key><string>A</string><key>phrase</key><string>B</string></dict>";
        assert_eq!(
            check(&format!(
                "<plist version=\"1.0\"><array>{dup}</array></plist>"
            ))
            .1,
            vec!["structure"]
        );
        let unknown = "<dict><key>x</key><string>A</string></dict>";
        assert_eq!(
            check(&format!(
                "<plist version=\"1.0\"><array>{unknown}</array></plist>"
            ))
            .1,
            vec!["structure"]
        );
        let int = "<dict><key>phrase</key><integer>1</integer></dict>";
        assert_eq!(
            check(&format!(
                "<plist version=\"1.0\"><array>{int}</array></plist>"
            ))
            .1,
            vec!["structure"]
        );
        let ok = "<dict><key>phrase</key><string> A </string><key>shortcut</key><string>あ</string></dict>";
        assert_eq!(
            check(&format!(
                "<plist version=\"1.0\"><array>{ok}{ok}</array></plist>"
            )),
            (2, vec!["duplicate"])
        );
        let mut issues = Issues::default();
        assert_eq!(inspect_plist(b"<plist/>", &mut issues), 0);
        assert_eq!(issues.0[0].code, "header");
    }
}
