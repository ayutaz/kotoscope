//! Test fixture: a KotoScope data directory laid out exactly like the CLI writes it
//! (`kotoscope.db`, `config.toml`, `state.json`), with two registered projects.
#![allow(dead_code)]

use kotoscope_core::{
    DictEntry, InputSensitivity, Layer, ProjectId, Reading, ReadingSource, TermKind,
};
use kotoscope_dictionary::{ProjectRecord, Store};
use kotoscope_engine::{Engine, EngineOptions};
use kotoscope_protocol::{
    CandidateDto, CompositionState, InputMode, Key, KeyEvent, LookupMode, Modifiers, Request,
    Response, PROTOCOL_VERSION,
};
use std::path::{Path, PathBuf};

pub struct Fixture {
    pub tmp: tempfile::TempDir,
    /// KotoScope data directory (`--data-dir` / `KOTOSCOPE_HOME`).
    pub data: PathBuf,
    /// Canonical root of project `alpha` (stored like `kotoscope scan` does).
    pub alpha: PathBuf,
    /// Canonical root of project `beta`.
    pub beta: PathBuf,
}

pub fn entry(surface: &str, reading: &str, kind: TermKind, layer: Layer, weight: f32) -> DictEntry {
    let mut e = DictEntry::new(
        surface,
        vec![Reading::new(reading, ReadingSource::Lexicon, 0.9).unwrap()],
        kind,
        layer,
    )
    .unwrap();
    e.weight = weight;
    e
}

impl Fixture {
    /// Data directory with projects `alpha` and `beta` and their dictionary layers.
    pub fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let data = tmp.path().join("data");
        let repos = tmp.path().join("repos");
        std::fs::create_dir_all(repos.join("alpha/src")).unwrap();
        std::fs::create_dir_all(repos.join("beta")).unwrap();
        let alpha = std::fs::canonicalize(repos.join("alpha")).unwrap();
        let beta = std::fs::canonicalize(repos.join("beta")).unwrap();
        let fx = Fixture {
            tmp,
            data,
            alpha,
            beta,
        };
        let store = fx.store();
        for (id, root) in [("alpha", &fx.alpha), ("beta", &fx.beta)] {
            store
                .upsert_project(&ProjectRecord {
                    id: ProjectId::new(id).unwrap(),
                    name: id.to_string(),
                    root: root.to_string_lossy().into_owned(),
                    role: None,
                    created_at: 1,
                    updated_at: 1,
                })
                .unwrap();
        }
        let a = Layer::project("alpha");
        store
            .apply_generation(
                &a,
                &[
                    entry(
                        "KotoScope",
                        "ことすこーぷ",
                        TermKind::Project,
                        a.clone(),
                        0.9,
                    ),
                    entry(
                        "Kubernetes",
                        "くばねてす",
                        TermKind::Library,
                        a.clone(),
                        0.9,
                    ),
                    entry("クバネテス", "くばねてす", TermKind::Other, a.clone(), 0.5),
                ],
                "test",
            )
            .unwrap();
        let b = Layer::project("beta");
        store
            .apply_generation(
                &b,
                &[entry(
                    "BetaSecret",
                    "べーたひみつ",
                    TermKind::Project,
                    b.clone(),
                    0.9,
                )],
                "test",
            )
            .unwrap();
        let g = Layer::global();
        store
            .apply_generation(
                &g,
                &[entry("設定", "せってい", TermKind::Other, g.clone(), 0.5)],
                "test",
            )
            .unwrap();
        fx
    }

    /// An empty data directory (nothing initialized, no database).
    pub fn empty() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let data = tmp.path().join("data");
        let alpha = tmp.path().to_path_buf();
        let beta = tmp.path().to_path_buf();
        Fixture {
            tmp,
            data,
            alpha,
            beta,
        }
    }

    pub fn db_path(&self) -> PathBuf {
        self.data.join("kotoscope.db")
    }

    /// A second handle on the database (another process, e.g. the CLI).
    pub fn store(&self) -> Store {
        Store::open(&self.db_path()).unwrap()
    }

    /// Write `state.json` like `kotoscope context activate` does.
    pub fn activate(&self, project: &str) {
        std::fs::create_dir_all(&self.data).unwrap();
        std::fs::write(
            self.data.join("state.json"),
            format!(
                "{{\n  \"active_project\": \"{project}\",\n  \"source\": \"manual\",\n  \"app\": null,\n  \"agent\": null,\n  \"updated_unix_ms\": 1\n}}"
            ),
        )
        .unwrap();
    }

    pub fn write_config(&self, toml: &str) {
        std::fs::create_dir_all(&self.data).unwrap();
        std::fs::write(self.data.join("config.toml"), toml).unwrap();
    }

    pub fn open(&self) -> Engine {
        Engine::open(EngineOptions::new(&self.data)).unwrap()
    }

    /// Engine after the `hello` handshake.
    pub fn engine(&self) -> Engine {
        let mut e = self.open();
        assert!(matches!(e.handle(hello()), Response::Hello { .. }));
        e
    }

    pub fn selections(&self, project: Option<&str>, reading: &str) -> Vec<(String, u32)> {
        let ctx = kotoscope_core::ActiveContext {
            project: project.map(|p| ProjectId::new(p).unwrap()),
            sensitivity: InputSensitivity::Normal,
            ..Default::default()
        };
        if !self.db_path().exists() {
            return Vec::new();
        }
        self.store().selection_counts(&ctx, reading).unwrap()
    }
}

pub fn hello() -> Request {
    Request::Hello {
        client: "test".into(),
        protocol_version: PROTOCOL_VERSION,
    }
}

pub fn set_context(
    app: Option<&str>,
    sensitivity: InputSensitivity,
    hint: Option<&Path>,
) -> Request {
    Request::SetContext {
        app: app.map(str::to_string),
        sensitivity,
        path_hint: hint.map(|p| p.to_string_lossy().into_owned()),
    }
}

pub fn normal(e: &mut Engine) {
    assert_eq!(
        e.handle(set_context(
            Some("com.apple.TextEdit"),
            InputSensitivity::Normal,
            None
        )),
        Response::Ok
    );
}

pub fn lookup(e: &mut Engine, reading: &str, mode: LookupMode, limit: u32) -> Vec<CandidateDto> {
    match e.handle(Request::Lookup {
        reading: reading.into(),
        mode,
        limit,
    }) {
        Response::Candidates { candidates } => candidates,
        other => panic!("expected candidates for {reading}, got {other:?}"),
    }
}

pub fn surfaces(c: &[CandidateDto]) -> Vec<&str> {
    c.iter().map(|c| c.surface.as_str()).collect()
}

pub fn commit(e: &mut Engine, reading: &str, surface: &str) {
    assert_eq!(
        e.handle(Request::Commit {
            reading: reading.into(),
            surface: surface.into(),
        }),
        Response::Ok
    );
}

pub struct Status {
    pub project: Option<String>,
    pub layers: Vec<String>,
    pub entries: u64,
    pub index_version: u64,
    pub learning_allowed: bool,
}

pub fn status(e: &mut Engine) -> Status {
    match e.handle(Request::Status) {
        Response::Status {
            project,
            layers,
            entries,
            index_version,
            learning_allowed,
            ..
        } => Status {
            project,
            layers,
            entries,
            index_version,
            learning_allowed,
        },
        other => panic!("expected status, got {other:?}"),
    }
}

pub fn ev(key: Key) -> KeyEvent {
    KeyEvent {
        key,
        modifiers: Modifiers::default(),
    }
}

pub fn key(e: &mut Engine, k: KeyEvent) -> CompositionState {
    match e.handle(Request::Key { event: k }) {
        Response::Composition { state } => state,
        other => panic!("expected composition, got {other:?}"),
    }
}

pub fn type_str(e: &mut Engine, s: &str) -> CompositionState {
    let mut last = CompositionState::default();
    for c in s.chars() {
        last = key(e, ev(Key::Char(c)));
    }
    last
}

pub fn composition(r: Response) -> CompositionState {
    match r {
        Response::Composition { state } => state,
        other => panic!("expected composition, got {other:?}"),
    }
}

pub fn mode_of(s: &CompositionState) -> InputMode {
    s.mode
}
