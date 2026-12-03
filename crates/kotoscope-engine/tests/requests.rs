//! Hello / SetContext / Lookup / Commit / Reload / Status against a CLI-shaped data directory.

mod common;

use common::*;
use kotoscope_core::{ErrorCode, InputSensitivity, Layer, TermKind};
use kotoscope_dictionary::ResetScope;
use kotoscope_engine::{Engine, EngineOptions};
use kotoscope_protocol::{LookupMode, Request, Response, PROTOCOL_VERSION};

#[test]
fn hello_reports_the_protocol_version() {
    let fx = Fixture::new();
    let mut e = fx.open();
    match e.handle(hello()) {
        Response::Hello {
            server,
            protocol_version,
        } => {
            assert_eq!(protocol_version, PROTOCOL_VERSION);
            assert!(server.starts_with("kotoscope-engine/"), "{server}");
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn hello_with_another_protocol_version_is_unsupported() {
    let fx = Fixture::new();
    let mut e = fx.open();
    let r = e.handle(Request::Hello {
        client: "old".into(),
        protocol_version: PROTOCOL_VERSION + 1,
    });
    assert!(
        matches!(
            r,
            Response::Error {
                code: ErrorCode::Unsupported,
                ..
            }
        ),
        "{r:?}"
    );
}

#[test]
fn active_project_comes_from_state_json() {
    let fx = Fixture::new();
    fx.activate("alpha");
    let mut e = fx.engine();
    normal(&mut e);
    let c = lookup(&mut e, "ことすこーぷ", LookupMode::Exact, 5);
    assert_eq!(surfaces(&c), ["KotoScope"]);
    assert_eq!(c[0].source, "project:alpha");
    assert_eq!(c[0].reading, "ことすこーぷ");
    // Global entries are visible too.
    let g = lookup(&mut e, "せってい", LookupMode::Exact, 5);
    assert_eq!(surfaces(&g), ["設定"]);
    assert_eq!(g[0].source, "global");
}

#[test]
fn state_json_changes_are_followed_on_set_context() {
    let fx = Fixture::new();
    let mut e = fx.engine();
    normal(&mut e);
    assert!(lookup(&mut e, "ことすこーぷ", LookupMode::Exact, 5).is_empty());
    fx.activate("alpha");
    normal(&mut e);
    assert_eq!(
        surfaces(&lookup(&mut e, "ことすこーぷ", LookupMode::Exact, 5)),
        ["KotoScope"]
    );
}

#[test]
fn projects_are_isolated() {
    let fx = Fixture::new();
    fx.activate("alpha");
    let mut e = fx.engine();
    normal(&mut e);
    assert!(lookup(&mut e, "べーたひみつ", LookupMode::Exact, 5).is_empty());
    assert!(lookup(&mut e, "べ", LookupMode::Prefix, 50)
        .iter()
        .all(|c| c.surface != "BetaSecret"));
    fx.activate("beta");
    normal(&mut e);
    assert_eq!(
        surfaces(&lookup(&mut e, "べーたひみつ", LookupMode::Exact, 5)),
        ["BetaSecret"]
    );
    assert!(lookup(&mut e, "ことすこーぷ", LookupMode::Exact, 5).is_empty());
}

#[test]
fn path_hint_selects_the_registered_project_like_context_hint() {
    let fx = Fixture::new();
    fx.activate("beta");
    let mut e = fx.engine();
    // A sub directory of alpha's root selects alpha (overrides state.json).
    let sub = fx.alpha.join("src");
    assert_eq!(
        e.handle(set_context(None, InputSensitivity::Normal, Some(&sub))),
        Response::Ok
    );
    assert_eq!(status(&mut e).project.as_deref(), Some("alpha"));
    assert_eq!(
        surfaces(&lookup(&mut e, "ことすこーぷ", LookupMode::Exact, 5)),
        ["KotoScope"]
    );
    // A non-canonical spelling of the same directory (`..`) resolves the same way.
    let dotted = fx.alpha.join("src").join("..");
    e.handle(set_context(None, InputSensitivity::Normal, Some(&dotted)));
    assert_eq!(status(&mut e).project.as_deref(), Some("alpha"));
    // An unregistered directory and a missing path mean "no project" (no error).
    e.handle(set_context(
        None,
        InputSensitivity::Normal,
        Some(fx.tmp.path()),
    ));
    assert_eq!(status(&mut e).project, None);
    let missing = fx.tmp.path().join("does-not-exist");
    assert_eq!(
        e.handle(set_context(None, InputSensitivity::Normal, Some(&missing))),
        Response::Ok
    );
    assert_eq!(status(&mut e).project, None);
    assert!(lookup(&mut e, "ことすこーぷ", LookupMode::Exact, 5).is_empty());
    // The engine never writes state.json (each IME session keeps its own project).
    let state = std::fs::read_to_string(fx.data.join("state.json")).unwrap();
    assert!(state.contains("\"beta\""), "{state}");
}

#[test]
fn prefix_lookup_limit_and_reading_normalization() {
    let fx = Fixture::new();
    fx.activate("alpha");
    let mut e = fx.engine();
    normal(&mut e);
    let c = lookup(&mut e, "くば", LookupMode::Prefix, 10);
    assert_eq!(surfaces(&c), ["Kubernetes", "クバネテス"]);
    assert_eq!(c.len(), 2);
    assert!(lookup(&mut e, "くば", LookupMode::Exact, 10).is_empty());
    assert_eq!(lookup(&mut e, "くば", LookupMode::Prefix, 1).len(), 1);
    assert!(lookup(&mut e, "くば", LookupMode::Prefix, 0).is_empty());
    // Katakana / half-width readings are normalized like the CLI does.
    assert_eq!(
        surfaces(&lookup(&mut e, "コトスコープ", LookupMode::Exact, 5)),
        ["KotoScope"]
    );
    // Something that can never be a reading has no candidates (and is not an error).
    assert!(lookup(&mut e, "abc", LookupMode::Exact, 5).is_empty());
    assert!(lookup(&mut e, "", LookupMode::Prefix, 5).is_empty());
}

#[test]
fn role_dictionary_follows_config_toml() {
    let fx = Fixture::new();
    let mut e = fx.engine();
    normal(&mut e);
    assert!(lookup(&mut e, "ことりん", LookupMode::Exact, 5).is_empty());
    fx.write_config("version = 1\n\n[user]\nrole = \"engineer\"\n");
    assert_eq!(e.handle(Request::Reload), Response::Ok);
    normal(&mut e);
    let c = lookup(&mut e, "ことりん", LookupMode::Exact, 5);
    assert_eq!(surfaces(&c), ["Kotlin"]);
    assert_eq!(c[0].source, "role:engineer");
    assert!(status(&mut e).layers.contains(&"role:engineer".to_string()));
}

#[test]
fn invalid_config_fails_to_open() {
    let fx = Fixture::new();
    fx.write_config("version = 2\n");
    let err = Engine::open(EngineOptions::new(&fx.data)).unwrap_err();
    assert_eq!(err.code, ErrorCode::Unsupported);
    fx.write_config("version = 1\n[user]\nrole = \"chef\"\n");
    let err = Engine::open(EngineOptions::new(&fx.data)).unwrap_err();
    assert_eq!(err.code, ErrorCode::InvalidInput);
    fx.write_config("version = 1\n[user\n");
    let err = Engine::open(EngineOptions::new(&fx.data)).unwrap_err();
    assert_eq!(err.code, ErrorCode::Parse);
}

#[test]
fn invalid_state_json_fails_to_open() {
    let fx = Fixture::new();
    std::fs::write(
        fx.data.join("state.json"),
        r#"{"active_project":"../../etc"}"#,
    )
    .unwrap();
    assert!(Engine::open(EngineOptions::new(&fx.data)).is_err());
}

#[test]
fn commit_learns_only_in_normal_fields() {
    let fx = Fixture::new();
    fx.activate("alpha");
    let mut e = fx.engine();
    // Before any SetContext the field is Unknown: fail safe.
    commit(&mut e, "ことすこーぷ", "KotoScope");
    assert!(fx.selections(Some("alpha"), "ことすこーぷ").is_empty());
    assert!(!status(&mut e).learning_allowed);

    for s in [InputSensitivity::Unknown, InputSensitivity::Sensitive] {
        e.handle(set_context(Some("com.apple.TextEdit"), s, None));
        assert!(!status(&mut e).learning_allowed);
        commit(&mut e, "ことすこーぷ", "KotoScope");
        assert!(
            fx.selections(Some("alpha"), "ことすこーぷ").is_empty(),
            "{s:?}"
        );
    }
    // Password managers never learn, even in a "normal" field.
    e.handle(set_context(
        Some("com.1password.1password"),
        InputSensitivity::Normal,
        None,
    ));
    assert!(!status(&mut e).learning_allowed);
    commit(&mut e, "ことすこーぷ", "KotoScope");
    assert!(fx.selections(Some("alpha"), "ことすこーぷ").is_empty());

    normal(&mut e);
    assert!(status(&mut e).learning_allowed);
    commit(&mut e, "ことすこーぷ", "KotoScope");
    assert_eq!(
        fx.selections(Some("alpha"), "ことすこーぷ"),
        [("KotoScope".to_string(), 1)]
    );
}

#[test]
fn learning_can_be_disabled_in_config() {
    let fx = Fixture::new();
    fx.activate("alpha");
    fx.write_config("version = 1\n\n[privacy]\ntelemetry = false\nlearning = false\n");
    let mut e = fx.engine();
    normal(&mut e);
    assert!(!status(&mut e).learning_allowed);
    commit(&mut e, "ことすこーぷ", "KotoScope");
    assert!(fx.selections(Some("alpha"), "ことすこーぷ").is_empty());
}

#[test]
fn text_that_is_not_a_dictionary_candidate_is_never_stored() {
    // Learning only re-ranks KotoScope candidates; storing other committed text would be an
    // input log.
    let fx = Fixture::new();
    fx.activate("alpha");
    let mut e = fx.engine();
    normal(&mut e);
    commit(&mut e, "きょう", "今日");
    commit(&mut e, "ことすこーぷ", "ことすこーぷ");
    commit(&mut e, "べーたひみつ", "BetaSecret"); // beta's term is not visible in alpha
    assert!(fx.selections(Some("alpha"), "きょう").is_empty());
    assert!(fx.selections(Some("alpha"), "ことすこーぷ").is_empty());
    assert!(fx.selections(Some("alpha"), "べーたひみつ").is_empty());
    assert!(fx.selections(Some("beta"), "べーたひみつ").is_empty());
}

#[test]
fn invalid_commit_reading_is_an_error_in_normal_fields() {
    let fx = Fixture::new();
    let mut e = fx.engine();
    normal(&mut e);
    let r = e.handle(Request::Commit {
        reading: "abc".into(),
        surface: "ABC".into(),
    });
    assert!(
        matches!(
            r,
            Response::Error {
                code: ErrorCode::InvalidInput,
                ..
            }
        ),
        "{r:?}"
    );
}

#[test]
fn learning_reorders_candidates_immediately_and_per_project() {
    let fx = Fixture::new();
    fx.activate("alpha");
    let mut e = fx.engine();
    normal(&mut e);
    assert_eq!(
        surfaces(&lookup(&mut e, "くばねてす", LookupMode::Exact, 5)),
        ["Kubernetes", "クバネテス"]
    );
    for _ in 0..5 {
        commit(&mut e, "くばねてす", "クバネテス");
    }
    assert_eq!(
        surfaces(&lookup(&mut e, "くばねてす", LookupMode::Exact, 5)),
        ["クバネテス", "Kubernetes"]
    );
    assert_eq!(
        fx.selections(Some("alpha"), "くばねてす"),
        [("クバネテス".to_string(), 5)]
    );
    // Not visible from the global scope.
    assert!(fx.selections(None, "くばねてす").is_empty());
    // A fresh engine (restart) loads the learned history from the store.
    let mut e2 = fx.engine();
    normal(&mut e2);
    assert_eq!(
        surfaces(&lookup(&mut e2, "くばねてす", LookupMode::Exact, 5)),
        ["クバネテス", "Kubernetes"]
    );
}

#[test]
fn reload_picks_up_store_changes_and_bumps_the_index_version() {
    let fx = Fixture::new();
    fx.activate("alpha");
    let mut e = fx.engine();
    normal(&mut e);
    let v0 = status(&mut e).index_version;
    let n0 = status(&mut e).entries;

    let a = Layer::project("alpha");
    fx.store()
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
                entry("Rustacean", "らすたしあん", TermKind::Other, a.clone(), 0.5),
            ],
            "cli",
        )
        .unwrap();
    // The hot path keeps using the loaded snapshot until Reload.
    assert!(lookup(&mut e, "らすたしあん", LookupMode::Exact, 5).is_empty());
    assert_eq!(e.handle(Request::Reload), Response::Ok);
    assert_eq!(
        surfaces(&lookup(&mut e, "らすたしあん", LookupMode::Exact, 5)),
        ["Rustacean"]
    );
    let s = status(&mut e);
    assert_eq!(s.index_version, v0 + 1);
    assert_eq!(s.entries, n0 + 1);
    // Nothing changed: no rebuild.
    assert_eq!(e.handle(Request::Reload), Response::Ok);
    assert_eq!(status(&mut e).index_version, v0 + 1);
}

#[test]
fn reload_follows_learning_reset_by_the_cli() {
    let fx = Fixture::new();
    fx.activate("alpha");
    let mut e = fx.engine();
    normal(&mut e);
    for _ in 0..5 {
        commit(&mut e, "くばねてす", "クバネテス");
    }
    fx.store()
        .reset_learning(ResetScope::Project(
            kotoscope_core::ProjectId::new("alpha").unwrap(),
        ))
        .unwrap();
    assert_eq!(e.handle(Request::Reload), Response::Ok);
    assert_eq!(
        surfaces(&lookup(&mut e, "くばねてす", LookupMode::Exact, 5)),
        ["Kubernetes", "クバネテス"]
    );
}

#[test]
fn status_reports_context_layers_and_sizes() {
    let fx = Fixture::new();
    fx.activate("alpha");
    let mut e = fx.engine();
    normal(&mut e);
    let s = status(&mut e);
    assert_eq!(s.project.as_deref(), Some("alpha"));
    assert_eq!(
        s.layers,
        [
            "temporary",
            "user",
            "project:alpha",
            "app:com.apple.TextEdit",
            "global"
        ]
    );
    assert_eq!(s.entries, 5); // 3 (alpha) + 1 (beta) + 1 (global): every stored layer is loaded
    assert!(s.index_version >= 1);
    assert!(s.learning_allowed);
}

#[test]
fn status_states_the_conversion_limitation() {
    let fx = Fixture::new();
    let mut e = fx.engine();
    match e.handle(Request::Status) {
        Response::Status {
            general_conversion, ..
        } => assert_eq!(general_conversion, Some(false)),
        other => panic!("{other:?}"),
    }
}

#[test]
fn missing_data_directory_runs_with_empty_dictionaries() {
    let fx = Fixture::empty();
    let mut e = fx.engine();
    normal(&mut e);
    assert!(lookup(&mut e, "ことすこーぷ", LookupMode::Prefix, 5).is_empty());
    commit(&mut e, "きょう", "今日");
    let s = status(&mut e);
    assert_eq!(s.entries, 0);
    assert_eq!(s.project, None);
    // Nothing learnable, so nothing was created.
    assert!(!fx.data.exists());
    // Once the CLI creates the database, Reload picks it up.
    let st = fx.store();
    let g = Layer::global();
    st.apply_generation(
        &g,
        &[entry("設定", "せってい", TermKind::Other, g.clone(), 0.5)],
        "cli",
    )
    .unwrap();
    assert_eq!(e.handle(Request::Reload), Response::Ok);
    assert_eq!(
        surfaces(&lookup(&mut e, "せってい", LookupMode::Exact, 5)),
        ["設定"]
    );
}

#[test]
fn learning_a_role_term_creates_the_database_when_missing() {
    let fx = Fixture::empty();
    fx.write_config("version = 1\n[user]\nrole = \"engineer\"\n");
    let mut e = fx.engine();
    normal(&mut e);
    commit(&mut e, "ことりん", "Kotlin");
    assert_eq!(fx.selections(None, "ことりん"), [("Kotlin".to_string(), 1)]);
}

#[test]
fn sessions_share_dictionaries_but_not_context() {
    let fx = Fixture::new();
    let shared = kotoscope_engine::SharedEngine::open(EngineOptions::new(&fx.data)).unwrap();
    let mut a = shared.session();
    let mut b = shared.session();
    a.handle(hello());
    b.handle(hello());
    a.handle(set_context(None, InputSensitivity::Normal, Some(&fx.alpha)));
    b.handle(set_context(
        None,
        InputSensitivity::Sensitive,
        Some(&fx.beta),
    ));
    assert_eq!(status(&mut a).project.as_deref(), Some("alpha"));
    assert!(status(&mut a).learning_allowed);
    assert_eq!(status(&mut b).project.as_deref(), Some("beta"));
    assert!(!status(&mut b).learning_allowed);
    // Learning in one session is visible to the other one in the same project.
    for _ in 0..5 {
        commit(&mut a, "くばねてす", "クバネテス");
    }
    b.handle(set_context(None, InputSensitivity::Normal, Some(&fx.alpha)));
    assert_eq!(
        surfaces(&lookup(&mut b, "くばねてす", LookupMode::Exact, 5)),
        ["クバネテス", "Kubernetes"]
    );
}
