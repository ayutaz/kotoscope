//! Markdown extractor: headings, emphasis, inline code, code-block commands and prose.
//!
//! Fenced code blocks are not prose: shell blocks (`bash`, `sh`, `console`, untagged...) are
//! scanned for commands (`cargo test`, `npm run build`), and blocks in a programming language
//! go through the code extractor. HTML comments and link reference definitions are skipped.

use crate::candidate::{Candidate, Evidence};
use crate::extract::code;
use crate::extract::prose::{extract_line, shell_commands};
use kotoscope_core::TermKind;

const SHELL_LANGS: &[&str] = &[
    "",
    "bash",
    "sh",
    "shell",
    "zsh",
    "fish",
    "console",
    "terminal",
    "shell-session",
    "powershell",
    "ps1",
    "pwsh",
    "cmd",
    "bat",
    "text",
    "txt",
];

struct Fence {
    marker: String,
    lang: String,
    start_line: u32,
    body: String,
}

/// Commands of one line of a shell code block. Commands of tools that are not known
/// command heads (`astro dev`) are only taken from blocks tagged as shell, since an
/// untagged or `text` block may hold any text.
fn emit_commands(line: &str, line_no: u32, tagged_shell: bool, out: &mut Vec<Candidate>) {
    for segment in line
        .split("&&")
        .flat_map(|s| s.split("||"))
        .flat_map(|s| s.split(';'))
    {
        for (cmd, unknown_tool) in shell_commands(segment) {
            if unknown_tool && !tagged_shell {
                continue;
            }
            out.push(
                Candidate::new(
                    cmd,
                    TermKind::Command,
                    Evidence::ShellCommand,
                    Some(line_no),
                    "markdown_command",
                )
                .with_unknown_tool(unknown_tool),
            );
        }
    }
}

/// Remove `<!-- ... -->` comments, tracking comments that span lines.
fn strip_html_comments(line: &str, in_comment: &mut bool) -> String {
    let mut out = String::new();
    let mut rest = line;
    loop {
        if *in_comment {
            match rest.find("-->") {
                Some(i) => {
                    rest = &rest[i + 3..];
                    *in_comment = false;
                }
                None => return out,
            }
        }
        match rest.find("<!--") {
            Some(i) => {
                out.push_str(&rest[..i]);
                rest = &rest[i + 4..];
                *in_comment = true;
            }
            None => {
                out.push_str(rest);
                return out;
            }
        }
    }
}

/// Extract candidates from a Markdown document.
pub(crate) fn extract(text: &str, out: &mut Vec<Candidate>) {
    let mut fence: Option<Fence> = None;
    let mut in_comment = false;
    for (i, raw) in text.lines().enumerate() {
        let line_no = i as u32 + 1;
        let trimmed = raw.trim_start();
        if let Some(f) = fence.as_mut() {
            if trimmed.starts_with(f.marker.as_str())
                && trimmed.trim_end().chars().all(|c| c == '`' || c == '~')
            {
                if let Some(f) = fence.take() {
                    if let Some(lang) = code::canonical_language(&f.lang) {
                        if lang != "shell" {
                            code::extract(&f.body, Some(lang), f.start_line, false, out);
                        }
                    }
                }
                continue;
            }
            let lang = f.lang.as_str();
            if SHELL_LANGS.contains(&lang) || code::canonical_language(lang) == Some("shell") {
                let tagged_shell = !matches!(lang, "" | "text" | "txt");
                emit_commands(raw, line_no, tagged_shell, out);
            } else {
                f.body.push_str(raw);
            }
            f.body.push('\n');
            continue;
        }
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            let ch = trimmed.chars().next().unwrap_or('`');
            let n = trimmed.chars().take_while(|c| *c == ch).count();
            let info = trimmed[n..].trim();
            let lang = info
                .split(|c: char| c.is_whitespace() || c == ',' || c == '{')
                .next()
                .unwrap_or("")
                .to_ascii_lowercase();
            fence = Some(Fence {
                marker: ch.to_string().repeat(n),
                lang,
                start_line: line_no,
                body: String::new(),
            });
            continue;
        }
        let line = strip_html_comments(raw, &mut in_comment);
        let t = line.trim_start();
        if t.starts_with('[') && t.contains("]:") {
            continue; // link reference definition
        }
        if t.starts_with('#') {
            let heading = t.trim_start_matches('#');
            if heading.starts_with(' ') || heading.is_empty() {
                let heading = heading.trim().trim_end_matches('#').trim();
                extract_line(
                    heading,
                    Some(line_no),
                    Evidence::Heading,
                    "markdown_heading",
                    out,
                );
                continue;
            }
        }
        extract_line(&line, Some(line_no), Evidence::Prose, "markdown", out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::candidate::test_util::*;
    use crate::candidate::Evidence;
    use kotoscope_core::TermKind;

    const README: &str = r#"# Tsubame Sync

Tsubame Sync は **受注管理** と与信チェックを行う社内ツールです。
PostgreSQL と Kubernetes 上で動き、ONNX モデルで需要予測をします。
We use Claude Code and HanamiPay for payments.
Contact: hanako@example.com, see https://example.com/docs and `OrderLedger`.

```bash
$ cargo test
npm run build && uv run pytest -q
```

```rust
pub struct ShipmentPlan {}
```

<!-- SecretPlanX is not public -->
"#;

    fn run() -> Vec<Candidate> {
        let mut out = Vec::new();
        extract(README, &mut out);
        out
    }

    #[test]
    fn headings_emphasis_and_prose() {
        let c = run();
        assert!(c
            .iter()
            .any(|x| x.surface == "Tsubame Sync" && x.evidence == Evidence::Heading));
        assert!(c
            .iter()
            .any(|x| x.surface == "受注管理" && x.evidence == Evidence::Emphasis));
        assert!(find(&c, "PostgreSQL").expect("pg").ja_context);
        assert!(has(&c, "ONNX", TermKind::Abbreviation));
        assert!(has_surface(&c, "Claude Code"));
        assert!(!find(&c, "HanamiPay").expect("hanamipay").ja_context);
        assert!(has(&c, "OrderLedger", TermKind::TechTerm));
        assert_eq!(find(&c, "PostgreSQL").and_then(|x| x.line), Some(4));
    }

    #[test]
    fn code_blocks() {
        let c = run();
        for cmd in ["cargo test", "npm run build", "uv run pytest"] {
            assert!(has(&c, cmd, TermKind::Command), "{cmd}");
        }
        assert!(c
            .iter()
            .any(|x| x.surface == "ShipmentPlan" && x.evidence == Evidence::Definition));
        assert!(!has_surface(&c, "bash"));
    }

    #[test]
    fn noise_is_not_extracted() {
        let c = run();
        assert!(!any_contains(&c, "example"));
        assert!(!any_contains(&c, "SecretPlanX"));
        assert!(!has_surface(&c, "Contact"));
    }
}
