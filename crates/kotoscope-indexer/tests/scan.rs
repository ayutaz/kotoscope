//! End-to-end scan tests on generated fixtures: secrets, symlinks, limits, ignore files.

mod common;

use std::fs;
use std::time::Instant;

use common::{doc, fs_spec, leaked, skip, write};
use kotoscope_indexer::{scan, DocKind, SkipReason, PATH_LIST_REL_PATH};

/// A fixture with ordinary files plus every kind of thing that must be excluded.
fn hostile_fixture(root: &std::path::Path) {
    write(
        root,
        "src/main.rs",
        "fn main() { let service = \"OrderService\"; }\n",
    );
    write(root, "README.md", "# KotoScope\n業務用語の辞書\n");
    write(root, "package.json", "{\"name\": \"kotoscope-web\"}\n");
    write(root, "notes.txt", "aws AKIAIOSFODNN7EXAMPLE leaked\n");
    write(
        root,
        "data/terms.csv",
        "term,reading\n顧客管理,こきゃくかんり\n",
    );
    // Secrets: must never be read.
    write(root, ".env", "API_TOKEN=supersecretvalue_env\n");
    write(
        root,
        "config/.env.production",
        "DB_PASSWORD=supersecretvalue_prod\n",
    );
    write(
        root,
        "id_rsa",
        "-----BEGIN OPENSSH PRIVATE KEY----- supersecretvalue_key\n",
    );
    write(root, "certs/server.pem", "supersecretvalue_pem\n");
    write(root, "config/secrets.yml", "token: supersecretvalue_yml\n");
    // Huge file.
    write(root, "big.txt", vec![b'a'; 300 * 1024]);
    // Binary content with a text extension.
    write(root, "blob.txt", [0u8, 1, 2, 3, 0, 159, 146, 150]);
    // Unsupported kind.
    write(root, "logo.png", [0x89, b'P', b'N', b'G', 0, 0]);
    // Non-UTF-8 text.
    write(root, "latin1.txt", [b'c', b'a', b'f', 0xE9]);
    // UTF-16 with BOM is supported.
    let mut utf16 = vec![0xFF, 0xFE];
    for u in "ユーティーエフ十六".encode_utf16() {
        utf16.extend_from_slice(&u.to_le_bytes());
    }
    write(root, "utf16.txt", utf16);
    // Default-excluded build/vendor directories.
    write(
        root,
        "node_modules/left-pad/index.js",
        "module.exports = 'npm_dependency_marker';\n",
    );
    write(root, "target/debug/build.rs", "// cargo_target_marker\n");
    write(
        root,
        "Library/cache.json",
        "{\"unity_library_marker\": 1}\n",
    );
    write(root, ".git/config", "[core]\n");
    // Ignore files.
    write(root, ".gitignore", "generated/\nprivate_notes.md\n");
    write(root, ".kotoscopeignore", "drafts/\n");
    write(root, "generated/api.rs", "// gitignored_marker\n");
    write(root, "private_notes.md", "gitignored_file_marker\n");
    write(root, "drafts/plan.md", "kotoscopeignore_marker\n");
}

fn policy_for_fixture(spec: &mut kotoscope_indexer::SourceSpec) {
    spec.policy.max_file_bytes = 256 * 1024;
}

#[test]
fn indexes_ordinary_files_with_kinds() {
    let dir = tempfile::tempdir().unwrap();
    hostile_fixture(dir.path());
    let mut spec = fs_spec(dir.path());
    policy_for_fixture(&mut spec);
    let r = scan(&spec).unwrap();

    let main = doc(&r, "src/main.rs").expect("src/main.rs indexed");
    assert_eq!(main.kind, DocKind::Code);
    assert_eq!(main.language.as_deref(), Some("rust"));
    assert_eq!(main.source_id, "proj");
    assert!(main.text.contains("OrderService"));
    assert_eq!(doc(&r, "README.md").unwrap().kind, DocKind::Markdown);
    let pkg = doc(&r, "package.json").unwrap();
    assert_eq!(
        (pkg.kind, pkg.language.as_deref()),
        (DocKind::Manifest, Some("npm"))
    );
    assert_eq!(doc(&r, "data/terms.csv").unwrap().kind, DocKind::Csv);
    assert_eq!(doc(&r, "utf16.txt").unwrap().text, "ユーティーエフ十六");
}

#[test]
fn excludes_everything_hostile() {
    let dir = tempfile::tempdir().unwrap();
    hostile_fixture(dir.path());
    let mut spec = fs_spec(dir.path());
    policy_for_fixture(&mut spec);
    spec.policy.include_hidden = true; // even with hidden files on, secrets stay out
    let r = scan(&spec).unwrap();

    assert!(!leaked(&r, "supersecretvalue"), "secret content leaked");
    for rel in [
        ".env",
        "config/.env.production",
        "id_rsa",
        "certs/server.pem",
        "config/secrets.yml",
    ] {
        assert_eq!(skip(&r, rel), Some(&SkipReason::SecretFile), "{rel}");
    }
    assert_eq!(skip(&r, "big.txt"), Some(&SkipReason::TooLarge));
    assert_eq!(skip(&r, "blob.txt"), Some(&SkipReason::Binary));
    assert_eq!(skip(&r, "logo.png"), Some(&SkipReason::UnsupportedKind));
    assert_eq!(
        skip(&r, "latin1.txt"),
        Some(&SkipReason::UnsupportedEncoding)
    );
    for rel in ["node_modules", "target", "Library", ".git"] {
        assert_eq!(skip(&r, rel), Some(&SkipReason::Ignored), "{rel}");
    }
    for marker in [
        "npm_dependency_marker",
        "cargo_target_marker",
        "unity_library_marker",
        "gitignored_marker",
        "gitignored_file_marker",
        "kotoscopeignore_marker",
    ] {
        assert!(!leaked(&r, marker), "{marker} leaked");
    }
    assert!(doc(&r, "generated/api.rs").is_none());
    assert!(doc(&r, "drafts/plan.md").is_none());
    // Credential-like tokens inside readable files are redacted.
    let notes = doc(&r, "notes.txt").unwrap();
    assert!(
        !notes.text.contains("AKIAIOSFODNN7EXAMPLE"),
        "{}",
        notes.text
    );
    assert!(notes.text.contains("leaked"));
}

#[test]
fn hidden_files_are_excluded_by_default() {
    let dir = tempfile::tempdir().unwrap();
    write(
        dir.path(),
        ".github/workflows/ci.yml",
        "name: hidden_marker\n",
    );
    write(dir.path(), "visible.md", "visible\n");
    let r = scan(&fs_spec(dir.path())).unwrap();
    assert!(!leaked(&r, "hidden_marker"));
    assert!(doc(&r, "visible.md").is_some());

    let mut spec = fs_spec(dir.path());
    spec.policy.include_hidden = true;
    let r = scan(&spec).unwrap();
    assert!(doc(&r, ".github/workflows/ci.yml").is_some());
}

#[test]
fn ignore_files_can_be_disabled_by_policy() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), ".gitignore", "generated/\n");
    write(dir.path(), "generated/api.rs", "// generated\n");
    let mut spec = fs_spec(dir.path());
    spec.policy.respect_ignore_files = false;
    let r = scan(&spec).unwrap();
    assert!(doc(&r, "generated/api.rs").is_some());
}

#[test]
fn policy_exclude_patterns_apply() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "keep.md", "keep\n");
    write(dir.path(), "fixtures/big.json", "{}\n");
    write(dir.path(), "src/a.generated.ts", "x\n");
    let mut spec = fs_spec(dir.path());
    spec.policy.exclude = vec!["fixtures/".into(), "*.generated.ts".into()];
    let r = scan(&spec).unwrap();
    assert!(doc(&r, "keep.md").is_some());
    assert!(doc(&r, "fixtures/big.json").is_none());
    assert!(doc(&r, "src/a.generated.ts").is_none());
}

#[test]
fn invalid_exclude_pattern_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let mut spec = fs_spec(dir.path());
    spec.policy.exclude = vec!["a[".into()];
    let err = scan(&spec).unwrap_err();
    assert_eq!(err.code, kotoscope_core::ErrorCode::InvalidInput);
}

#[test]
fn missing_root_is_not_found() {
    let dir = tempfile::tempdir().unwrap();
    let err = scan(&fs_spec(&dir.path().join("nope"))).unwrap_err();
    assert_eq!(err.code, kotoscope_core::ErrorCode::NotFound);
}

#[cfg(unix)]
#[test]
fn symlinks_are_not_followed_by_default() {
    let outer = tempfile::tempdir().unwrap();
    write(outer.path(), "outside/secret_plan.md", "outside_marker\n");
    let root = outer.path().join("root");
    write(&root, "inside.md", "inside\n");
    std::os::unix::fs::symlink(outer.path().join("outside"), root.join("escape_dir")).unwrap();
    std::os::unix::fs::symlink(
        outer.path().join("outside/secret_plan.md"),
        root.join("escape_file.md"),
    )
    .unwrap();
    std::os::unix::fs::symlink(root.join("inside.md"), root.join("alias.md")).unwrap();

    let r = scan(&fs_spec(&root)).unwrap();
    assert!(!leaked(&r, "outside_marker"));
    assert_eq!(skip(&r, "escape_dir"), Some(&SkipReason::Symlink));
    assert_eq!(skip(&r, "escape_file.md"), Some(&SkipReason::Symlink));
    assert_eq!(skip(&r, "alias.md"), Some(&SkipReason::Symlink));
}

#[cfg(unix)]
#[test]
fn followed_symlinks_still_cannot_escape_root() {
    let outer = tempfile::tempdir().unwrap();
    write(outer.path(), "outside/secret_plan.md", "outside_marker\n");
    let root = outer.path().join("root");
    write(&root, "real/inside.md", "inside_marker\n");
    std::os::unix::fs::symlink(outer.path().join("outside"), root.join("escape_dir")).unwrap();
    std::os::unix::fs::symlink(
        outer.path().join("outside/secret_plan.md"),
        root.join("escape_file.md"),
    )
    .unwrap();
    std::os::unix::fs::symlink(root.join("real"), root.join("alias_dir")).unwrap();

    let mut spec = fs_spec(&root);
    spec.policy.follow_symlinks = true;
    let r = scan(&spec).unwrap();
    assert!(!leaked(&r, "outside_marker"));
    assert_eq!(skip(&r, "escape_dir"), Some(&SkipReason::OutsideRoot));
    assert_eq!(skip(&r, "escape_file.md"), Some(&SkipReason::OutsideRoot));
    // An in-root symlinked directory is followed.
    assert!(doc(&r, "alias_dir/inside.md").is_some());
}

#[test]
fn max_files_stops_the_scan() {
    let dir = tempfile::tempdir().unwrap();
    for i in 0..10 {
        write(dir.path(), &format!("f{i:02}.md"), format!("file {i}\n"));
    }
    let mut spec = fs_spec(dir.path());
    spec.policy.max_files = 3;
    let r = scan(&spec).unwrap();
    assert_eq!(r.stats.files_indexed, 3);
    let file_docs = r
        .documents
        .iter()
        .filter(|d| d.kind == DocKind::Markdown)
        .count();
    assert_eq!(file_docs, 3);
    assert!(r
        .skipped
        .iter()
        .any(|s| s.reason == SkipReason::LimitReached));
}

#[test]
fn max_total_bytes_stops_the_scan() {
    let dir = tempfile::tempdir().unwrap();
    for i in 0..10 {
        write(dir.path(), &format!("f{i:02}.txt"), vec![b'x'; 100]);
    }
    let mut spec = fs_spec(dir.path());
    spec.policy.max_total_bytes = 250;
    let r = scan(&spec).unwrap();
    assert_eq!(r.stats.files_indexed, 2);
    assert!(r.stats.bytes_read <= 250);
    assert!(r
        .skipped
        .iter()
        .any(|s| s.reason == SkipReason::LimitReached));
}

#[test]
fn max_depth_limits_descent() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "a/shallow.md", "shallow\n");
    write(dir.path(), "a/b/c/deep.md", "deep_marker\n");
    let mut spec = fs_spec(dir.path());
    spec.policy.max_depth = 2;
    let r = scan(&spec).unwrap();
    assert!(doc(&r, "a/shallow.md").is_some());
    assert!(!leaked(&r, "deep_marker"));
}

#[test]
fn rel_paths_are_relative_and_slash_separated() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "a/b/c.md", "x\n");
    let r = scan(&fs_spec(dir.path())).unwrap();
    let abs = fs::canonicalize(dir.path()).unwrap();
    let abs = abs.to_string_lossy();
    assert!(doc(&r, "a/b/c.md").is_some());
    for d in &r.documents {
        assert!(!d.rel_path.contains('\\'), "{}", d.rel_path);
        assert!(!d.rel_path.starts_with('/'), "{}", d.rel_path);
        assert!(
            !d.text.contains(abs.as_ref()),
            "absolute path leaked into {}",
            d.rel_path
        );
    }
    for k in r.fingerprints.keys() {
        assert!(!k.starts_with('/'));
    }
}

#[test]
fn path_list_contains_files_and_directories_but_not_secrets() {
    let dir = tempfile::tempdir().unwrap();
    write(
        dir.path(),
        "Assets/Scripts/PlayerController.cs",
        "class PlayerController {}\n",
    );
    write(
        dir.path(),
        "Assets/Textures/HeroSprite.png",
        [0x89, b'P', b'N', b'G', 0],
    );
    write(dir.path(), "config/client_secret.json", "{}\n");
    write(dir.path(), "node_modules/x/index.js", "x\n");
    let r = scan(&fs_spec(dir.path())).unwrap();
    let pl = doc(&r, PATH_LIST_REL_PATH).expect("path list document");
    assert_eq!(pl.kind, DocKind::PathList);
    let lines: Vec<&str> = pl.text.lines().collect();
    assert!(lines.contains(&"Assets/"), "{lines:?}");
    assert!(lines.contains(&"Assets/Scripts/"));
    assert!(lines.contains(&"Assets/Scripts/PlayerController.cs"));
    assert!(lines.contains(&"Assets/Textures/HeroSprite.png"));
    assert!(!pl.text.contains("client_secret"));
    assert!(!pl.text.contains("node_modules"));
}

#[test]
fn docx_and_pdf_files_are_extracted_and_broken_ones_recorded() {
    let dir = tempfile::tempdir().unwrap();
    write(
        dir.path(),
        "docs/spec.docx",
        fixtures::docx(&["要件定義書", "KotoScope Sync"]),
    );
    write(
        dir.path(),
        "docs/roadmap.pdf",
        fixtures::pdf("KotoScope Roadmap"),
    );
    write(dir.path(), "docs/broken.pdf", b"%PDF-1.4 garbage");
    write(dir.path(), "docs/broken.docx", b"PK not really");
    let r = scan(&fs_spec(dir.path())).unwrap();
    let d = doc(&r, "docs/spec.docx").unwrap();
    assert_eq!(d.kind, DocKind::Docx);
    assert!(
        d.text.contains("要件定義書\nKotoScope Sync"),
        "{:?}",
        d.text
    );
    let p = doc(&r, "docs/roadmap.pdf").unwrap();
    assert_eq!(p.kind, DocKind::Pdf);
    assert!(p.text.contains("KotoScope Roadmap"), "{:?}", p.text);
    assert!(matches!(
        skip(&r, "docs/broken.pdf"),
        Some(SkipReason::ParseError(_))
    ));
    assert!(matches!(
        skip(&r, "docs/broken.docx"),
        Some(SkipReason::ParseError(_))
    ));
}

#[test]
fn docx_zip_bomb_is_skipped_as_too_large() {
    let dir = tempfile::tempdir().unwrap();
    write(
        dir.path(),
        "bomb.docx",
        fixtures::docx_bomb(4 * 1024 * 1024),
    );
    let mut spec = fs_spec(dir.path());
    spec.policy.max_decompressed_bytes = 512 * 1024;
    let r = scan(&spec).unwrap();
    assert_eq!(skip(&r, "bomb.docx"), Some(&SkipReason::TooLarge));
}

#[test]
fn ten_thousand_files_scan_quickly() {
    let dir = tempfile::tempdir().unwrap();
    for d in 0..100 {
        for f in 0..100 {
            write(
                dir.path(),
                &format!("m{d:03}/f{f:03}.rs"),
                format!("pub fn handler_{d}_{f}() {{}}\n"),
            );
        }
    }
    let start = Instant::now();
    let r = scan(&fs_spec(dir.path())).unwrap();
    let elapsed = start.elapsed();
    assert_eq!(r.stats.files_indexed, 10_000);
    assert_eq!(r.fingerprints.len(), 10_001); // + path list
                                              // Generous bound so that unoptimised debug builds on slow CI also pass.
    assert!(elapsed.as_secs() < 30, "scan took {elapsed:?}");
}

mod fixtures {
    use std::io::{Cursor, Write};
    use zip::write::SimpleFileOptions;

    pub fn docx_raw(xml: &[u8]) -> Vec<u8> {
        let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let o = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        w.start_file("word/document.xml", o).unwrap();
        w.write_all(xml).unwrap();
        w.finish().unwrap().into_inner()
    }

    pub fn docx(paragraphs: &[&str]) -> Vec<u8> {
        let body: String = paragraphs
            .iter()
            .map(|p| format!("<w:p><w:r><w:t>{p}</w:t></w:r></w:p>"))
            .collect();
        docx_raw(
            format!("<w:document xmlns:w=\"w\"><w:body>{body}</w:body></w:document>").as_bytes(),
        )
    }

    pub fn docx_bomb(size: usize) -> Vec<u8> {
        let mut xml =
            b"<w:document xmlns:w=\"w\"><w:body><w:p><w:r><w:t>x</w:t></w:r></w:p>".to_vec();
        xml.extend(std::iter::repeat_n(b' ', size));
        xml.extend_from_slice(b"</w:body></w:document>");
        docx_raw(&xml)
    }

    pub fn pdf(text: &str) -> Vec<u8> {
        use lopdf::content::{Content, Operation};
        use lopdf::{dictionary, Document, Object, Stream};
        let mut doc = Document::with_version("1.5");
        let pages_id = doc.new_object_id();
        let font_id = doc.add_object(dictionary! {
            "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica",
        });
        let resources_id =
            doc.add_object(dictionary! { "Font" => dictionary! { "F1" => font_id } });
        let content = Content {
            operations: vec![
                Operation::new("BT", vec![]),
                Operation::new("Tf", vec!["F1".into(), 24.into()]),
                Operation::new("Td", vec![72.into(), 700.into()]),
                Operation::new("Tj", vec![Object::string_literal(text)]),
                Operation::new("ET", vec![]),
            ],
        };
        let content_id = doc.add_object(Stream::new(dictionary! {}, content.encode().unwrap()));
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page", "Parent" => pages_id, "Contents" => content_id,
        });
        doc.objects.insert(
            pages_id,
            Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Kids" => vec![page_id.into()],
                "Count" => 1,
                "Resources" => resources_id,
                "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
            }),
        );
        let catalog_id = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
        doc.trailer.set("Root", catalog_id);
        let mut out = Vec::new();
        doc.save_to(&mut out).unwrap();
        out
    }
}
