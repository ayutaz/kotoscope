mod common;

use common::*;
use kotoscope_core::{ErrorCode, Layer};
use kotoscope_dictionary::{Origin, Store};
use std::io::Cursor;

const HEADER: &str = r#"{"format":"kotoscope-dictionary","version":1}"#;

fn seeded() -> Store {
    let s = mem();
    let g = Layer::global();
    let p = Layer::project("alpha");
    s.apply_generation(
        &g,
        &[
            entry("Rust", &["らすと"], g.clone()),
            entry("Kubernetes", &["くばねてす", "くーべねてぃす"], g.clone()),
        ],
        "g",
    )
    .unwrap();
    s.apply_generation(&p, &[entry("Kotoscope", &["ことすこーぷ"], p.clone())], "g")
        .unwrap();
    s.set_entry_enabled(&g, "Rust", "らすと", false).unwrap();
    s
}

fn export(s: &Store, layers: &[Layer]) -> String {
    let mut out = Vec::new();
    let n = s.export_jsonl(layers, &mut out).unwrap();
    let text = String::from_utf8(out).unwrap();
    assert_eq!(text.lines().count(), n + 1);
    text
}

#[test]
fn export_writes_header_then_one_entry_per_line() {
    let s = seeded();
    let text = export(&s, &[Layer::global(), Layer::project("alpha")]);
    let mut lines = text.lines();
    let header: serde_json::Value = serde_json::from_str(lines.next().unwrap()).unwrap();
    assert_eq!(header["format"], "kotoscope-dictionary");
    assert_eq!(header["version"], 1);
    let rest: Vec<serde_json::Value> = lines.map(|l| serde_json::from_str(l).unwrap()).collect();
    assert_eq!(rest.len(), 3);
    assert!(rest
        .iter()
        .all(|v| v["layer"].is_object() && v["provenance"].is_array()));
    // disabled entries are kept in the native format so rejections survive a backup
    assert!(rest.iter().any(|v| v["enabled"] == false));
}

#[test]
fn export_import_roundtrip_preserves_entries() {
    let s = seeded();
    let layers = [Layer::global(), Layer::project("alpha")];
    let text = export(&s, &layers);
    let t = mem();
    let r = t
        .import_jsonl(&mut Cursor::new(text.as_bytes()), None, false)
        .unwrap();
    assert_eq!(r.added, 3);
    assert!(r.rejected.is_empty());
    assert!(!r.dry_run);
    assert_eq!(
        t.entries_for_layers(&layers).unwrap(),
        s.entries_for_layers(&layers).unwrap()
    );
    assert_eq!(
        t.entry_origin(&Layer::global(), "Rust").unwrap(),
        Some(Origin::Imported)
    );
    assert!(t.layer_version(&Layer::global()).unwrap() >= 1);
}

#[test]
fn import_into_target_layer_overrides_layer() {
    let s = seeded();
    let text = export(&s, &[Layer::global()]);
    let t = mem();
    let r = t
        .import_jsonl(
            &mut Cursor::new(text.as_bytes()),
            Some(&Layer::user()),
            false,
        )
        .unwrap();
    assert_eq!(r.added, 2);
    assert_eq!(t.entries(&Layer::user()).unwrap().len(), 2);
    assert!(t.entries(&Layer::global()).unwrap().is_empty());
}

#[test]
fn import_reports_bad_lines_with_line_numbers_and_imports_the_rest() {
    let input = format!(
        "{HEADER}\n{}\nnot json\n\n{}\n{}\n",
        serde_json::to_string(&entry("Good", &["ぐっど"], Layer::global())).unwrap(),
        serde_json::to_string(&{
            let mut e = entry("Bad", &["ばっど"], Layer::global());
            e.readings[0].kana = "bad".into();
            e
        })
        .unwrap(),
        serde_json::to_string(&{
            let mut e = entry("NoScope", &["のー"], Layer::global());
            e.layer.kind = kotoscope_core::LayerKind::Project;
            e
        })
        .unwrap(),
    );
    let t = mem();
    let r = t
        .import_jsonl(&mut Cursor::new(input.as_bytes()), None, false)
        .unwrap();
    assert_eq!(r.added, 1);
    let lines: Vec<_> = r.rejected.iter().map(|x| x.line).collect();
    assert_eq!(lines, [3, 5, 6]);
    assert!(r.rejected.iter().all(|x| !x.reason.is_empty()));
    assert_eq!(surfaces(&t.entries(&Layer::global()).unwrap()), ["Good"]);
}

#[test]
fn dry_run_reports_without_writing() {
    let s = seeded();
    let text = export(&s, &[Layer::global()]);
    let t = mem();
    let r = t
        .import_jsonl(&mut Cursor::new(text.as_bytes()), None, true)
        .unwrap();
    assert!(r.dry_run);
    assert_eq!(r.added, 2);
    assert!(t.entries(&Layer::global()).unwrap().is_empty());
    assert_eq!(t.layer_version(&Layer::global()).unwrap(), 0);
}

#[test]
fn reimport_counts_unchanged_and_updated() {
    let s = seeded();
    let text = export(&s, &[Layer::global()]);
    let t = mem();
    t.import_jsonl(&mut Cursor::new(text.as_bytes()), None, false)
        .unwrap();
    let r = t
        .import_jsonl(&mut Cursor::new(text.as_bytes()), None, false)
        .unwrap();
    assert_eq!((r.added, r.updated, r.unchanged), (0, 0, 2));
    let changed = text.replace("くばねてす", "くべるねてす");
    let r = t
        .import_jsonl(&mut Cursor::new(changed.as_bytes()), None, false)
        .unwrap();
    assert_eq!((r.added, r.updated, r.unchanged), (0, 1, 1));
}

#[test]
fn import_does_not_overwrite_user_entries() {
    let t = mem();
    t.add_user_entry(&entry("Rust", &["さび"], Layer::global()))
        .unwrap();
    let input = format!(
        "{HEADER}\n{}\n",
        serde_json::to_string(&entry("Rust", &["らすと"], Layer::global())).unwrap()
    );
    let r = t
        .import_jsonl(&mut Cursor::new(input.as_bytes()), None, false)
        .unwrap();
    assert_eq!(r.skipped, 1);
    assert_eq!(
        t.entries(&Layer::global()).unwrap()[0].readings[0].kana,
        "さび"
    );
}

#[test]
fn import_requires_known_header() {
    let t = mem();
    for (input, code) in [
        ("", ErrorCode::Parse),
        ("{\"format\":\"other\",\"version\":1}\n", ErrorCode::Parse),
        ("garbage\n", ErrorCode::Parse),
        (
            "{\"format\":\"kotoscope-dictionary\",\"version\":2}\n",
            ErrorCode::Unsupported,
        ),
    ] {
        let err = t
            .import_jsonl(&mut Cursor::new(input.as_bytes()), None, false)
            .unwrap_err();
        assert_eq!(err.code, code, "{input:?}");
    }
}

#[test]
fn import_rejects_malformed_target_layer() {
    let t = mem();
    let bad = Layer {
        kind: kotoscope_core::LayerKind::Project,
        scope: None,
    };
    let err = t
        .import_jsonl(
            &mut Cursor::new(format!("{HEADER}\n").as_bytes()),
            Some(&bad),
            false,
        )
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::InvalidInput);
}

#[test]
fn import_surfaces_io_errors() {
    struct Broken;
    impl std::io::Read for Broken {
        fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
            Err(std::io::Error::other("disk on fire"))
        }
    }
    let t = mem();
    let mut r = std::io::BufReader::new(Broken);
    let err = t.import_jsonl(&mut r, None, false).unwrap_err();
    assert_eq!(err.code, ErrorCode::Io);
}

#[test]
fn export_surfaces_io_errors() {
    struct Broken;
    impl std::io::Write for Broken {
        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
            Err(std::io::Error::other("disk full"))
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let s = seeded();
    let err = s.export_jsonl(&[Layer::global()], &mut Broken).unwrap_err();
    assert_eq!(err.code, ErrorCode::Io);
}
