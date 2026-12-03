//! Local-first guarantees of the typing path (ADR-0004, AGENTS.md 3.1 / 3.5):
//! no network code, no input log, nothing written for fields that may not learn.

mod common;

use common::*;
use kotoscope_core::InputSensitivity;
use kotoscope_protocol::{Key, LookupMode, Request};
use std::collections::BTreeMap;
use std::path::Path;

const MANIFEST: &str = include_str!("../Cargo.toml");

/// Every dependency of the engine. A networking crate (HTTP client, async runtime, socket
/// library) must never be added to the typing path; extend this list only with crates that
/// cannot open connections.
const ALLOWED_DEPENDENCIES: &[&str] = &[
    "kotoscope-core",
    "kotoscope-protocol",
    "kotoscope-dictionary",
    "kotoscope-ranking",
    "kotoscope-profiles",
    "kotoscope-ime",
    "serde",
    "serde_json",
    "toml",
    "rusqlite",
    "directories",
];

fn section(manifest: &str, name: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut inside = false;
    for line in manifest.lines() {
        let t = line.trim();
        if t.starts_with('[') {
            inside = t == name;
            continue;
        }
        if inside && !t.is_empty() && !t.starts_with('#') {
            if let Some((k, _)) = t.split_once('=') {
                out.push(k.trim().split('.').next().unwrap().to_string());
            }
        }
    }
    out
}

#[test]
fn dependencies_contain_no_networking_crates() {
    let deps = section(MANIFEST, "[dependencies]");
    assert!(!deps.is_empty());
    for d in &deps {
        assert!(
            ALLOWED_DEPENDENCIES.contains(&d.as_str()),
            "unexpected dependency {d}: the engine must not gain network capable crates"
        );
    }
    // No target-specific dependency tables that could sneak one in.
    assert!(
        !MANIFEST.contains("[target."),
        "target-specific dependencies are not reviewed"
    );
}

#[test]
fn source_contains_no_socket_or_process_apis() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut checked = 0;
    for entry in std::fs::read_dir(&src).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e == "rs") {
            let text = std::fs::read_to_string(&path).unwrap();
            for banned in [
                "std::net",
                "TcpStream",
                "UdpSocket",
                "TcpListener",
                "std::process::Command",
            ] {
                assert!(!text.contains(banned), "{} uses {banned}", path.display());
            }
            checked += 1;
        }
    }
    assert!(
        checked > 3,
        "expected the engine sources under {}",
        src.display()
    );
}

/// Path → file bytes of everything under `dir` except SQLite's shared-memory index.
fn snapshot(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut out = BTreeMap::new();
    if !dir.exists() {
        return out;
    }
    for entry in std::fs::read_dir(dir).unwrap() {
        let p = entry.unwrap().path();
        let name = p.file_name().unwrap().to_string_lossy().into_owned();
        if name.ends_with("-shm") {
            continue;
        }
        out.insert(name, std::fs::read(&p).unwrap());
    }
    out
}

fn type_and_commit_everything(e: &mut kotoscope_engine::Engine) {
    for text in ["kotosuko-pu", "kyouhaiitenki", "himitsunoan'shoubangou"] {
        type_str(e, text);
        key(e, ev(Key::Space));
        key(e, ev(Key::Enter));
    }
    commit(e, "ことすこーぷ", "KotoScope");
    commit(e, "ひみつ", "秘密");
    lookup(e, "ことすこーぷ", LookupMode::Exact, 5);
}

#[test]
fn fields_that_may_not_learn_write_nothing_to_disk() {
    let fx = Fixture::new();
    fx.activate("alpha");
    let mut e = fx.engine();
    let before = snapshot(&fx.data);
    for s in [InputSensitivity::Unknown, InputSensitivity::Sensitive] {
        e.handle(set_context(Some("com.apple.TextEdit"), s, None));
        type_and_commit_everything(&mut e);
    }
    e.handle(Request::Reload);
    assert_eq!(
        snapshot(&fx.data).keys().collect::<Vec<_>>(),
        before.keys().collect::<Vec<_>>()
    );
    assert!(
        snapshot(&fx.data) == before,
        "a field that may not learn changed files in the data directory"
    );
}

#[test]
fn normal_fields_store_only_selection_counts_of_dictionary_candidates() {
    let fx = Fixture::new();
    fx.activate("alpha");
    let mut e = fx.engine();
    normal(&mut e);
    // SQLite's own journal (`-wal`) comes and goes with checkpoints; it is part of the database.
    let names = |d: &Path| -> Vec<String> {
        snapshot(d)
            .into_keys()
            .filter(|n| !n.ends_with("-wal"))
            .collect()
    };
    let files_before = names(&fx.data);
    type_and_commit_everything(&mut e);
    drop(e);
    let files_after = names(&fx.data);
    // No new files (no log, no cache); only the database may change.
    assert_eq!(files_before, files_after);

    let conn = rusqlite::Connection::open(fx.db_path()).unwrap();
    let rows: Vec<(String, String, String, i64)> = conn
        .prepare("SELECT scope, reading, surface, count FROM selections ORDER BY reading")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(
        rows,
        [(
            "project:alpha".to_string(),
            "ことすこーぷ".to_string(),
            "KotoScope".to_string(),
            2
        )]
    );
}
