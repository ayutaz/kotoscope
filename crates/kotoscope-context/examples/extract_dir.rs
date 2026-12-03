//! Extract terms from a directory and print the top N.
//!
//! A deliberately simple loader for manual verification (the real scanner lives in
//! `kotoscope-indexer`): it walks the directory with `std::fs`, skips hidden entries,
//! build output and secret files, maps file names to `DocKind`, adds a `PathList`
//! document, and prints the best terms.
//!
//! ```text
//! cargo run -p kotoscope-context --example extract_dir -- <dir> [--top 50] [--role engineer]
//!     [--exclude <relative dir>]...
//! ```

use kotoscope_context::{extract_terms, ExtractOptions};
use kotoscope_core::{DocKind, Document, Role};
use std::path::Path;

const MAX_FILE_BYTES: u64 = 1024 * 1024;
const SKIP_DIRS: &[&str] = &[
    "target",
    "node_modules",
    "dist",
    "build",
    "vendor",
    "__pycache__",
    "fixtures",
    "testdata",
];

fn kind_for(rel: &str) -> Option<(DocKind, Option<&'static str>)> {
    let file = rel.rsplit('/').next().unwrap_or(rel);
    let manifest = match file {
        "Cargo.toml" => Some("cargo"),
        "package.json" => Some("npm"),
        "pyproject.toml" => Some("pyproject"),
        "go.mod" => Some("gomod"),
        _ => None,
    };
    if let Some(m) = manifest {
        return Some((DocKind::Manifest, Some(m)));
    }
    let ext = file.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase())?;
    Some(match ext.as_str() {
        "rs" | "py" | "ts" | "tsx" | "js" | "jsx" | "go" | "cs" | "java" | "kt" | "swift" | "c"
        | "cc" | "cpp" | "h" | "hpp" | "rb" | "php" | "sh" => (DocKind::Code, None),
        "md" | "markdown" | "rst" | "adoc" => (DocKind::Markdown, None),
        "toml" | "json" | "yaml" | "yml" => (DocKind::Structured, None),
        "csv" | "tsv" => (DocKind::Csv, None),
        "txt" => (DocKind::Text, None),
        _ => return None,
    })
}

struct Walk<'a> {
    root: &'a Path,
    exclude: &'a [String],
    docs: Vec<Document>,
    paths: Vec<String>,
}

fn walk(w: &mut Walk, dir: &Path) -> std::io::Result<()> {
    let mut entries: Vec<_> = std::fs::read_dir(dir)?.collect::<Result<_, _>>()?;
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        let path = entry.path();
        let ft = entry.file_type()?;
        if ft.is_symlink() {
            continue;
        }
        let rel = path
            .strip_prefix(w.root)
            .map(|p| p.to_string_lossy().replace('\\', "/"))
            .unwrap_or_else(|_| name.clone());
        if ft.is_dir() {
            if !SKIP_DIRS.contains(&name.as_str()) && !w.exclude.contains(&rel) {
                walk(w, &path)?;
            }
            continue;
        }
        if kotoscope_security::is_secret_path(Path::new(&rel)).is_some()
            || entry.metadata()?.len() > MAX_FILE_BYTES
        {
            continue;
        }
        w.paths.push(rel.clone());
        let Some((kind, language)) = kind_for(&rel) else {
            continue;
        };
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        }; // binary / non-UTF-8
        w.docs.push(Document {
            source_id: "local".into(),
            rel_path: rel,
            kind,
            language: language.map(str::to_string),
            text,
        });
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let mut dir = None;
    let mut top = 50usize;
    let mut role = None;
    let mut exclude = Vec::new();
    while let Some(a) = args.next() {
        match a.as_str() {
            "--top" => top = args.next().ok_or("--top needs a value")?.parse()?,
            "--role" => {
                let r = args.next().ok_or("--role needs a value")?;
                role = Some(Role::parse(&r).ok_or(format!("unknown role {r}"))?);
            }
            "--exclude" => {
                let d = args.next().ok_or("--exclude needs a value")?;
                exclude.push(d.trim_end_matches('/').to_string());
            }
            _ => dir = Some(a),
        }
    }
    let dir = dir.ok_or("usage: extract_dir <dir> [--top N] [--role engineer|marketing|bizdev]")?;
    let root = Path::new(&dir);
    let mut w = Walk {
        root,
        exclude: &exclude,
        docs: Vec::new(),
        paths: Vec::new(),
    };
    walk(&mut w, root)?;
    let Walk {
        mut docs, paths, ..
    } = w;
    docs.push(Document {
        source_id: "local".into(),
        rel_path: "<paths>".into(),
        kind: DocKind::PathList,
        language: None,
        text: paths.join("\n"),
    });
    let r = extract_terms(
        &docs,
        &ExtractOptions {
            role,
            ..Default::default()
        },
    );
    println!(
        "# documents={} raw_candidates={} after_filter={} kept={} duration_ms={}",
        r.stats.documents,
        r.stats.raw_candidates,
        r.stats.after_filter,
        r.terms.len(),
        r.stats.duration_ms
    );
    for w in &r.stats.warnings {
        println!("# warning: {w}");
    }
    for (i, t) in r.terms.iter().take(top).enumerate() {
        let variants = if t.variants.is_empty() {
            String::new()
        } else {
            format!("  [{}]", t.variants.join(", "))
        };
        println!(
            "{:>3}. {:.3}  {:<14} {}  (df={}, f={}){}",
            i + 1,
            t.score,
            t.kind.as_str(),
            t.surface,
            t.doc_frequency,
            t.frequency,
            variants
        );
    }
    Ok(())
}
