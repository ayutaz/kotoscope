//! Source code extractor: definition sites, comments, string literals and type references.
//!
//! Regex based, one line at a time, with a small lexer that separates code, comments and
//! string literals. Definition sites (struct / class / fn / def / interface / ...) are strong
//! evidence; PascalCase type references are weak evidence that only boosts terms that are
//! also found elsewhere. Comments and string literals go through the prose extractor.
//! Test code (Rust `#[cfg(test)]` modules, `#[test]` / `@Test` functions, `test_*`,
//! `Test*`) is skipped.

use crate::candidate::{Candidate, Evidence};
use crate::extract::prose::{extract_line, has_japanese};
use kotoscope_core::TermKind;
use once_cell::sync::Lazy;
use regex::Regex;

/// Map a language name or alias to KotoScope's canonical language name.
pub(crate) fn canonical_language(lang: &str) -> Option<&'static str> {
    Some(match lang.trim().to_ascii_lowercase().as_str() {
        "rust" | "rs" => "rust",
        "python" | "py" | "pyi" => "python",
        "typescript" | "ts" | "tsx" | "mts" | "cts" => "typescript",
        "javascript" | "js" | "jsx" | "mjs" | "cjs" | "node" => "javascript",
        "go" | "golang" => "go",
        "csharp" | "cs" | "c#" => "csharp",
        "java" => "java",
        "kotlin" | "kt" | "kts" => "kotlin",
        "swift" => "swift",
        "c" | "h" => "c",
        "cpp" | "c++" | "cc" | "cxx" | "hpp" | "hh" | "hxx" => "cpp",
        "ruby" | "rb" => "ruby",
        "php" => "php",
        "shell" | "sh" | "bash" | "zsh" => "shell",
        _ => return None,
    })
}

/// Canonical language name for a file path, from its extension.
pub(crate) fn language_for_path(path: &str) -> Option<&'static str> {
    let file = path.rsplit('/').next().unwrap_or(path);
    let (_, ext) = file.rsplit_once('.')?;
    canonical_language(ext)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CommentStyle {
    /// `//` and `/* */`
    Slash,
    /// `#` (and Python docstrings)
    Hash,
    /// Unknown language: `//`, `/* */`, and `#` at line start.
    Any,
}

fn comment_style(lang: Option<&str>) -> CommentStyle {
    match lang {
        Some("python" | "ruby" | "shell") => CommentStyle::Hash,
        Some(_) => CommentStyle::Slash,
        None => CommentStyle::Any,
    }
}

type Rules = Vec<(Regex, TermKind)>;

fn rules(defs: &[(String, TermKind)]) -> Rules {
    defs.iter()
        .map(|(re, k)| (Regex::new(re).expect("valid regex"), *k))
        .collect()
}

const ID: &str = r"[A-Za-z_$][A-Za-z0-9_$]*";

static RUST: Lazy<Rules> = Lazy::new(|| {
    let vis = r"^\s*(?:pub(?:\s*\([^)]*\))?\s+)?";
    rules(&[
        (
            format!(r#"{vis}(?:(?:async|const|unsafe|default|extern(?:\s+"[^"]*")?)\s+)*fn\s+(?P<n>{ID})"#),
            TermKind::Function,
        ),
        (
            format!(r"{vis}(?:unsafe\s+)?(?:struct|enum|trait|union|type)\s+(?P<n>{ID})"),
            TermKind::Type,
        ),
        (format!(r"{vis}mod\s+(?P<n>{ID})"), TermKind::Module),
        (
            r"^\s*(?:unsafe\s+)?impl(?:\s*<[^>]*>)?\s+(?:[A-Za-z_][\w:]*(?:<[^>]*>)?\s+for\s+)?(?P<n>[A-Z][A-Za-z0-9_]*)".to_string(),
            TermKind::Type,
        ),
        (format!(r"^\s*macro_rules!\s*(?P<n>{ID})"), TermKind::Function),
    ])
});
static PYTHON: Lazy<Rules> = Lazy::new(|| {
    rules(&[
        (format!(r"^\s*class\s+(?P<n>{ID})"), TermKind::Type),
        (
            format!(r"^\s*(?:async\s+)?def\s+(?P<n>{ID})"),
            TermKind::Function,
        ),
    ])
});
static TS_JS: Lazy<Rules> = Lazy::new(|| {
    let ex = r"^\s*(?:export\s+)?(?:default\s+)?(?:declare\s+)?";
    rules(&[
        (
            format!(r"{ex}(?:abstract\s+)?class\s+(?P<n>{ID})"),
            TermKind::Type,
        ),
        (
            format!(r"{ex}(?:async\s+)?function\s*\*?\s*(?P<n>{ID})"),
            TermKind::Function,
        ),
        (format!(r"{ex}interface\s+(?P<n>{ID})"), TermKind::Type),
        (
            format!(r"{ex}type\s+(?P<n>{ID})\s*(?:<[^>]*>)?\s*="),
            TermKind::Type,
        ),
        (
            format!(r"{ex}(?:const\s+)?enum\s+(?P<n>{ID})"),
            TermKind::Type,
        ),
        (
            format!(r"{ex}(?:namespace|module)\s+(?P<n>{ID})"),
            TermKind::Module,
        ),
        (
            format!(
                r"{ex}(?:const|let|var)\s+(?P<n>{ID})\s*(?::[^=]+)?=\s*(?:async\s+)?(?:function\b|(?:\([^)]*\)|{ID})\s*(?::\s*[^=]+)?=>)"
            ),
            TermKind::Function,
        ),
    ])
});
static GO: Lazy<Rules> = Lazy::new(|| {
    rules(&[
        (format!(r"^\s*package\s+(?P<n>{ID})"), TermKind::Module),
        (format!(r"^\s*type\s+(?P<n>{ID})\s+"), TermKind::Type),
        (
            format!(r"^\s*func\s+(?:\([^)]*\)\s*)?(?P<n>{ID})"),
            TermKind::Function,
        ),
    ])
});
/// C#, Java, Kotlin, Swift, C, C++, PHP.
static OO: Lazy<Rules> = Lazy::new(|| {
    rules(&[
        (
            format!(
                r"\b(?:class|struct|interface|protocol|enum|record|object|trait)\s+(?P<n>{ID})"
            ),
            TermKind::Type,
        ),
        (
            r"^\s*(?:namespace|package)\s+(?P<n>[A-Za-z_][\w.]*)".to_string(),
            TermKind::Module,
        ),
        (
            format!(r"\bfun\s+(?:<[^>]*>\s*)?(?:{ID}\.)?(?P<n>{ID})"),
            TermKind::Function,
        ),
        (format!(r"\bfunc\s+(?P<n>{ID})"), TermKind::Function),
        (format!(r"\bfunction\s+(?P<n>{ID})"), TermKind::Function),
        (
            format!(
                r"^\s*(?:(?:public|private|protected|internal|static|final|abstract|virtual|override|async|sealed|synchronized|native|extern|unsafe|partial|new)\s+)+(?:[\w<>\[\],.?]+\s+)?(?P<n>{ID})\s*\("
            ),
            TermKind::Function,
        ),
    ])
});
static RUBY: Lazy<Rules> = Lazy::new(|| {
    rules(&[
        (r"^\s*class\s+(?P<n>[A-Z]\w*)".to_string(), TermKind::Type),
        (
            r"^\s*module\s+(?P<n>[A-Z]\w*)".to_string(),
            TermKind::Module,
        ),
        (
            r"^\s*def\s+(?:self\.)?(?P<n>[a-z_]\w*)".to_string(),
            TermKind::Function,
        ),
    ])
});
static SHELL: Lazy<Rules> = Lazy::new(|| {
    rules(&[(
        r"^\s*(?:function\s+)?(?P<n>[A-Za-z_][\w-]*)\s*\(\)\s*\{".to_string(),
        TermKind::Function,
    )])
});
static TYPE_REF: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"\b[A-Z][a-z0-9]+(?:[A-Z][a-z0-9]+)+\b").expect("valid regex"));

fn rules_for(lang: Option<&str>) -> Option<&'static Rules> {
    Some(match lang? {
        "rust" => &RUST,
        "python" => &PYTHON,
        "typescript" | "javascript" => &TS_JS,
        "go" => &GO,
        "csharp" | "java" | "kotlin" | "swift" | "c" | "cpp" | "php" => &OO,
        "ruby" => &RUBY,
        "shell" => &SHELL,
        _ => return None,
    })
}

/// `true` if a path looks like test code (`tests/`, `__tests__/`, `*_test.go`,
/// `test_*.py`, `*.spec.ts`, `*Tests.swift`, fixtures...). Definitions and string literals
/// of test code are fixtures, not project vocabulary.
pub(crate) fn is_test_path(path: &str) -> bool {
    let segs: Vec<&str> = path.split('/').collect();
    let (file, dirs) = segs.split_last().map_or(("", &[][..]), |(f, d)| (*f, d));
    let dir_hit = dirs.iter().any(|d| {
        matches!(
            d.to_ascii_lowercase().as_str(),
            "test"
                | "tests"
                | "__tests__"
                | "spec"
                | "specs"
                | "testdata"
                | "fixtures"
                | "__mocks__"
        )
    });
    let stem = file.split('.').next().unwrap_or(file);
    let lower = stem.to_ascii_lowercase();
    dir_hit
        || lower.starts_with("test_")
        || lower.ends_with("_test")
        || lower.ends_with("_tests")
        || file.contains(".test.")
        || file.contains(".spec.")
        || stem.ends_with("Test")
        || stem.ends_with("Tests")
}

/// `true` for names of test code, which never become terms.
fn is_test_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower == "test"
        || lower.starts_with("test_")
        || lower.ends_with("_test")
        || ["Test", "Benchmark", "Fuzz"].iter().any(|p| {
            name.strip_prefix(p)
                .is_some_and(|r| r.starts_with(|c: char| c.is_ascii_uppercase() || c == '_'))
        })
        || name.ends_with("Test")
        || name.ends_with("Tests")
}

/// One line split into its code, comment and string-literal parts.
#[derive(Default)]
struct LineParts {
    code: String,
    comments: Vec<String>,
    strings: Vec<String>,
}

/// Multi-line lexer state.
#[derive(Default)]
struct Lexer {
    in_block_comment: bool,
    /// Closing delimiter of an open Python docstring.
    in_docstring: Option<&'static str>,
}

const DOCSTRING_DELIMS: [&str; 2] = ["\"\"\"", "'''"];

impl Lexer {
    fn split(&mut self, line: &str, style: CommentStyle) -> LineParts {
        let mut parts = LineParts::default();
        let mut rest = line;
        loop {
            if self.in_block_comment {
                match rest.find("*/") {
                    Some(i) => {
                        parts.comments.push(rest[..i].to_string());
                        rest = &rest[i + 2..];
                        self.in_block_comment = false;
                    }
                    None => {
                        parts.comments.push(rest.to_string());
                        return parts;
                    }
                }
            }
            if let Some(delim) = self.in_docstring {
                match rest.find(delim) {
                    Some(i) => {
                        parts.comments.push(rest[..i].to_string());
                        rest = &rest[i + delim.len()..];
                        self.in_docstring = None;
                    }
                    None => {
                        parts.comments.push(rest.to_string());
                        return parts;
                    }
                }
            }
            match self.scan_code(rest, style, &mut parts) {
                Some(next) => rest = next,
                None => return parts,
            }
        }
    }

    /// Consume code up to the end of the line. Returns the remaining text when a block
    /// comment or docstring was opened, so that [`Lexer::split`] can continue with it.
    fn scan_code<'a>(
        &mut self,
        s: &'a str,
        style: CommentStyle,
        parts: &mut LineParts,
    ) -> Option<&'a str> {
        let bytes = s.as_bytes();
        let slash = matches!(style, CommentStyle::Slash | CommentStyle::Any);
        let hash = style == CommentStyle::Hash
            || (style == CommentStyle::Any && s.trim_start().starts_with('#'));
        let mut i = 0;
        while i < bytes.len() {
            let rest = &s[i..];
            if slash && rest.starts_with("//") {
                parts.comments.push(rest[2..].to_string());
                return None;
            }
            if slash && rest.starts_with("/*") {
                self.in_block_comment = true;
                return Some(&s[i + 2..]);
            }
            if hash && rest.starts_with('#') && !rest.starts_with("#[") && !rest.starts_with("#!") {
                parts.comments.push(rest[1..].to_string());
                return None;
            }
            if style == CommentStyle::Hash {
                if let Some(delim) = DOCSTRING_DELIMS.iter().find(|d| rest.starts_with(**d)) {
                    self.in_docstring = Some(delim);
                    return Some(&s[i + 3..]);
                }
            }
            let c = bytes[i];
            if c == b'"' || (c == b'\'' && style != CommentStyle::Slash) || c == b'`' {
                // String literal: find the closing quote, honoring backslash escapes.
                let mut j = i + 1;
                while j < bytes.len() && bytes[j] != c {
                    j += if bytes[j] == b'\\' { 2 } else { 1 };
                }
                let close = j.min(bytes.len());
                if let Some(lit) = s.get(i + 1..close) {
                    parts.strings.push(lit.to_string());
                }
                parts.code.push_str(" \"\" ");
                i = close + 1;
                continue;
            }
            let ch_len = rest.chars().next().map_or(1, char::len_utf8);
            parts.code.push_str(&rest[..ch_len]);
            i += ch_len;
        }
        None
    }
}

/// Extract candidates from source code. `line_offset` is added to line numbers
/// (for code embedded in Markdown or diffs).
pub(crate) fn extract(
    text: &str,
    lang: Option<&str>,
    line_offset: u32,
    test_code: bool,
    out: &mut Vec<Candidate>,
) {
    let lang = lang.and_then(canonical_language);
    let style = comment_style(lang);
    let defs = rules_for(lang);
    let mut lexer = Lexer::default();
    let mut in_tests = test_code;
    let mut skip_next_fn = false;
    for (i, line) in text.lines().enumerate() {
        let line_no = Some(line_offset.saturating_add(i as u32 + 1));
        let parts = lexer.split(line, style);
        for c in &parts.comments {
            let c = c.trim_start_matches(['/', '!', '*', '#', ' ', '\t']);
            extract_line(c, line_no, Evidence::Comment, "code_comment", out);
        }
        let code = parts.code.trim();
        if code.starts_with("#[cfg(test)]") {
            in_tests = true;
        }
        for s in parts.strings.iter().filter(|_| !in_tests) {
            if has_japanese(s) || s.matches(' ').count() >= 2 {
                extract_line(s, line_no, Evidence::Comment, "code_string", out);
            }
        }
        if code.is_empty() {
            continue;
        }
        if ["#[test]", "#[tokio::test", "@Test", "[Test", "[Fact"]
            .iter()
            .any(|a| code.starts_with(a))
        {
            skip_next_fn = true;
            continue;
        }
        if in_tests {
            continue;
        }
        let mut defined: Vec<&str> = Vec::new();
        for (re, kind) in defs.into_iter().flatten() {
            for cap in re.captures_iter(&parts.code) {
                let Some(m) = cap.name("n") else { continue };
                let mut name = m.as_str();
                if *kind == TermKind::Module {
                    name = name.rsplit('.').next().unwrap_or(name);
                }
                if defined.contains(&name) {
                    continue;
                }
                defined.push(name);
                if *kind == TermKind::Function && skip_next_fn {
                    skip_next_fn = false;
                    continue;
                }
                if name.starts_with('_') || is_test_name(name) {
                    continue;
                }
                out.push(Candidate::new(
                    name,
                    *kind,
                    Evidence::Definition,
                    line_no,
                    "code_definition",
                ));
            }
        }
        for m in TYPE_REF.find_iter(&parts.code) {
            if !defined.contains(&m.as_str()) && !is_test_name(m.as_str()) {
                out.push(Candidate::new(
                    m.as_str(),
                    TermKind::Type,
                    Evidence::CodeRef,
                    line_no,
                    "code_reference",
                ));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::candidate::test_util::*;
    use crate::candidate::Evidence;
    use kotoscope_core::TermKind;

    fn run(lang: &str, text: &str) -> Vec<Candidate> {
        let mut out = Vec::new();
        extract(text, Some(lang), 0, false, &mut out);
        out
    }

    fn defined(c: &[Candidate], s: &str, k: TermKind) -> bool {
        c.iter()
            .any(|x| x.surface == s && x.kind == k && x.evidence == Evidence::Definition)
    }

    #[test]
    fn language_detection() {
        assert_eq!(language_for_path("src/lib.rs"), Some("rust"));
        assert_eq!(language_for_path("a/b.py"), Some("python"));
        assert_eq!(language_for_path("x.tsx"), Some("typescript"));
        assert_eq!(language_for_path("x.mjs"), Some("javascript"));
        assert_eq!(language_for_path("Assets/Player.cs"), Some("csharp"));
        assert_eq!(language_for_path("main.go"), Some("go"));
        assert_eq!(language_for_path("README"), None);
    }

    #[test]
    fn rust_definitions_comments_and_strings() {
        let c = run(
            "rust",
            r#"//! 受注管理のコアロジック。PostgreSQL に保存する。
pub struct OrderLedger { tmp: u32 }
pub(crate) enum CreditStatus { Ok }
pub trait CreditGate {}
pub async fn reconcile_inventory() {}
mod ledger_store;
impl CreditGate for OrderLedger {}
fn main() {
    let i = 0; // see https://example.com/x
    let s = "与信チェックに失敗しました";
    let key = "sk-proj-abcdefghijklmnopqrstuvwxyz0123";
    let m: ShipmentPlanner = ShipmentPlanner::default();
}
#[cfg(test)]
mod tests {
    #[test]
    fn rejects_bad_credit() {}
}
"#,
        );
        assert!(defined(&c, "OrderLedger", TermKind::Type));
        assert!(defined(&c, "CreditStatus", TermKind::Type));
        assert!(defined(&c, "CreditGate", TermKind::Type));
        assert!(defined(&c, "reconcile_inventory", TermKind::Function));
        assert!(defined(&c, "ledger_store", TermKind::Module));
        assert!(has(&c, "受注管理", TermKind::BusinessTerm));
        let pg = find(&c, "PostgreSQL").expect("PostgreSQL from doc comment");
        assert_eq!(pg.evidence, Evidence::Comment);
        assert!(pg.ja_context);
        assert!(has_surface(&c, "与信"));
        assert!(!any_contains(&c, "sk-proj"));
        assert!(!any_contains(&c, "example.com"));
        assert!(!has_surface(&c, "rejects_bad_credit"));
        assert!(!has_surface(&c, "tmp"));
        let r = find(&c, "ShipmentPlanner").expect("type reference");
        assert_eq!(r.evidence, Evidence::CodeRef);
        let line = c
            .iter()
            .find(|x| x.surface == "CreditStatus")
            .and_then(|x| x.line);
        assert_eq!(line, Some(3));
    }

    #[test]
    fn python_definitions() {
        let c = run(
            "python",
            r#"class DemandForecaster(BaseModel):
    """需要予測モデル。ONNX にエクスポートする。"""
    def train_model(self):
        pass
    def _private(self):
        pass

def test_forecast():
    pass

class TestForecaster:
    pass

async def fetch_orders():
    # Kubernetes 上で動かす
    pass
"#,
        );
        assert!(defined(&c, "DemandForecaster", TermKind::Type));
        assert!(defined(&c, "train_model", TermKind::Function));
        assert!(defined(&c, "fetch_orders", TermKind::Function));
        assert!(!has_surface(&c, "_private"));
        assert!(!has_surface(&c, "test_forecast"));
        assert!(!has_surface(&c, "TestForecaster"));
        assert!(has(&c, "ONNX", TermKind::Abbreviation));
        assert!(has(&c, "需要予測", TermKind::BusinessTerm));
        assert!(has_surface(&c, "Kubernetes"));
    }

    #[test]
    fn typescript_definitions() {
        let c = run(
            "typescript",
            r#"export class OrderService {}
export interface CreditLimit { amount: number }
export type OrderId = string;
export function computeCredit(a: number) {}
export const useOrderStore = () => {};
export const fetchInvoice = async (id: string) => {};
const x = 1;
enum Region { East }
"#,
        );
        for t in ["OrderService", "CreditLimit", "OrderId", "Region"] {
            assert!(defined(&c, t, TermKind::Type), "{t}");
        }
        for f in ["computeCredit", "useOrderStore", "fetchInvoice"] {
            assert!(defined(&c, f, TermKind::Function), "{f}");
        }
        assert!(!has_surface(&c, "x"));
    }

    #[test]
    fn go_definitions() {
        let c = run(
            "go",
            "package billing\n\ntype Invoice struct {\n}\ntype Store interface {\n}\nfunc (s *Server) HandleInvoice(w http.ResponseWriter) {\n}\nfunc NewInvoice() *Invoice {\n}\nfunc TestInvoice(t *testing.T) {\n}\n",
        );
        assert!(defined(&c, "billing", TermKind::Module));
        assert!(defined(&c, "Invoice", TermKind::Type));
        assert!(defined(&c, "Store", TermKind::Type));
        assert!(defined(&c, "HandleInvoice", TermKind::Function));
        assert!(defined(&c, "NewInvoice", TermKind::Function));
        assert!(!has_surface(&c, "TestInvoice"));
    }

    #[test]
    fn csharp_unity_definitions() {
        let c = run(
            "csharp",
            "namespace Hanamaru.Combat {\npublic class PlayerController : MonoBehaviour {\n    private void OnTriggerEnter(Collider other) {\n    }\n}\npublic interface IDamageable {}\npublic struct HitInfo {}\n}\n",
        );
        assert!(defined(&c, "PlayerController", TermKind::Type));
        assert!(defined(&c, "IDamageable", TermKind::Type));
        assert!(defined(&c, "HitInfo", TermKind::Type));
        assert!(defined(&c, "OnTriggerEnter", TermKind::Function));
        assert!(defined(&c, "Combat", TermKind::Module));
    }

    #[test]
    fn java_kotlin_swift_definitions() {
        let c = run(
            "java",
            "package com.acme.billing;\npublic class InvoicePrinter {\n  public void printInvoice(Invoice inv) {\n  }\n  @Test\n  public void printsHeader() {}\n}\n",
        );
        assert!(defined(&c, "InvoicePrinter", TermKind::Type));
        assert!(defined(&c, "printInvoice", TermKind::Function));
        assert!(!has_surface(&c, "printsHeader"));
        let c = run(
            "kotlin",
            "data class Customer(val id: String)\nfun loadCustomer(): Customer = TODO()\nobject Registry {}\n",
        );
        assert!(defined(&c, "Customer", TermKind::Type));
        assert!(defined(&c, "loadCustomer", TermKind::Function));
        assert!(defined(&c, "Registry", TermKind::Type));
        let c = run(
            "swift",
            "protocol OrderRepository {}\nfinal class CartViewModel {}\nfunc fetchOrders() async {}\n",
        );
        assert!(defined(&c, "OrderRepository", TermKind::Type));
        assert!(defined(&c, "CartViewModel", TermKind::Type));
        assert!(defined(&c, "fetchOrders", TermKind::Function));
    }

    #[test]
    fn test_code_contributes_no_definitions_or_strings() {
        let mut out = Vec::new();
        extract(
            "// HanamiPay の結合テスト\nfn helper_for_ledger() { let s = \"Tsubame と PostgreSQL\"; }\n",
            Some("rust"),
            0,
            true,
            &mut out,
        );
        assert!(!has_surface(&out, "helper_for_ledger"));
        assert!(!has_surface(&out, "Tsubame"));
        assert!(has_surface(&out, "HanamiPay"), "comments are still read");
        let mut out = Vec::new();
        extract(
            "#[cfg(test)]\nmod tests {\n    const X: &str = \"Tsubame と PostgreSQL\";\n}\n",
            Some("rust"),
            0,
            false,
            &mut out,
        );
        assert!(!has_surface(&out, "Tsubame"));
    }

    #[test]
    fn test_paths() {
        for p in [
            "tests/golden.rs",
            "src/__tests__/a.ts",
            "pkg/foo_test.go",
            "tests/test_api.py",
            "app/test_api.py",
            "web/a.test.tsx",
            "web/a.spec.js",
            "Tests/CartTests.swift",
            "src/test/java/FooTest.java",
            "x/testdata/a.rs",
            "crates/a/tests/fixtures/src/lib.rs",
        ] {
            assert!(is_test_path(p), "{p}");
        }
        for p in [
            "src/lib.rs",
            "src/testing_utils.rs",
            "contest/main.go",
            "src/latest.ts",
        ] {
            assert!(!is_test_path(p), "{p}");
        }
    }

    #[test]
    fn block_comments_are_prose() {
        let c = run(
            "javascript",
            "/*\n * Uses Redis as cache. 与信枠の計算。\n */\nfunction calcLimit() {}\n",
        );
        assert!(has_surface(&c, "Redis"));
        assert!(has_surface(&c, "与信枠"));
        assert!(defined(&c, "calcLimit", TermKind::Function));
    }

    #[test]
    fn unknown_language_still_reads_comments() {
        let mut out = Vec::new();
        extract("# PostgreSQL を使う\n", None, 0, false, &mut out);
        assert!(has_surface(&out, "PostgreSQL"));
    }
}
