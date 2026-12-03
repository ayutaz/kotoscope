//! The default request handler: `kotoscope-engine` behind the server's connection loop.

use std::io::{self, Read, Write};
use std::path::Path;
use std::sync::{Arc, Mutex};

use kotoscope_core::{ErrorCode, InputSensitivity};
use kotoscope_engine::EngineOptions;
use kotoscope_protocol::{
    encode_frame, FrameDecoder, InputMode, Key, KeyEvent, Modifiers, Request, Response,
    PROTOCOL_VERSION,
};
use kotoscope_server::{serve_connection, EngineHandlerFactory, HandlerFactory, RequestHandler};

/// Whole conversation in memory: frames to read, bytes written back.
struct MemStream {
    input: io::Cursor<Vec<u8>>,
    output: Vec<u8>,
}

impl Read for MemStream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.input.read(buf)
    }
}

impl Write for MemStream {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.output.extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn hello() -> Request {
    Request::Hello {
        client: "kotoscope-tip-test".into(),
        protocol_version: PROTOCOL_VERSION,
    }
}

fn key(k: Key) -> Request {
    Request::Key {
        event: KeyEvent {
            key: k,
            modifiers: Modifiers::default(),
        },
    }
}

fn data_dir_with_role(root: &Path) -> std::path::PathBuf {
    let data = root.join("data");
    std::fs::create_dir_all(&data).unwrap();
    std::fs::write(
        data.join("config.toml"),
        "version = 1\n[user]\nrole = \"engineer\"\n",
    )
    .unwrap();
    data
}

fn run(factory: &EngineHandlerFactory, requests: &[Request]) -> Vec<Response> {
    let mut bytes = Vec::new();
    for r in requests {
        bytes.extend(encode_frame(r).unwrap());
    }
    let mut stream = MemStream {
        input: io::Cursor::new(bytes),
        output: Vec::new(),
    };
    let mut handler = factory.create();
    serve_connection(&mut stream, &mut handler).unwrap();
    let mut dec = FrameDecoder::new();
    dec.push(&stream.output);
    let mut out = Vec::new();
    while let Some(r) = dec.next_message::<Response>().unwrap() {
        out.push(r);
    }
    out
}

#[test]
fn engine_handler_converts_dictionary_words_over_the_connection_loop() {
    let tmp = tempfile::tempdir().unwrap();
    let data = data_dir_with_role(tmp.path());
    let factory = EngineHandlerFactory::open(EngineOptions::new(&data)).unwrap();
    let mut reqs = vec![
        hello(),
        Request::SetContext {
            app: Some("notepad.exe".into()),
            sensitivity: InputSensitivity::Normal,
            path_hint: None,
        },
    ];
    reqs.extend("kotorin".chars().map(|c| key(Key::Char(c))));
    reqs.push(key(Key::Space));
    reqs.push(key(Key::Enter));
    reqs.push(Request::Status);
    let responses = run(&factory, &reqs);
    assert_eq!(responses.len(), reqs.len());
    match &responses[0] {
        Response::Hello {
            server,
            protocol_version,
        } => {
            assert_eq!(*protocol_version, PROTOCOL_VERSION);
            assert!(server.starts_with("kotoscope-engine/"), "{server}");
        }
        other => panic!("{other:?}"),
    }
    let n = reqs.len();
    match &responses[n - 3] {
        Response::Composition { state } => {
            assert!(state.consumed);
            assert_eq!(state.preedit(), "Kotlin");
        }
        other => panic!("{other:?}"),
    }
    match &responses[n - 2] {
        Response::Composition { state } => assert_eq!(state.commit.as_deref(), Some("Kotlin")),
        other => panic!("{other:?}"),
    }
    match &responses[n - 1] {
        Response::Status {
            learning_allowed,
            general_conversion,
            layers,
            ..
        } => {
            assert!(*learning_allowed);
            assert_eq!(*general_conversion, Some(false));
            assert!(layers.contains(&"role:engineer".to_string()), "{layers:?}");
            assert!(
                layers.contains(&"app:notepad.exe".to_string()),
                "{layers:?}"
            );
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn each_connection_has_its_own_field_state() {
    let tmp = tempfile::tempdir().unwrap();
    let data = data_dir_with_role(tmp.path());
    let factory = EngineHandlerFactory::open(EngineOptions::new(&data)).unwrap();
    let mut a = factory.create();
    let mut b = factory.create();
    a.handle(hello());
    b.handle(hello());
    a.handle(Request::SetContext {
        app: Some("notepad.exe".into()),
        sensitivity: InputSensitivity::Sensitive,
        path_hint: None,
    });
    let r = a.handle(key(Key::Char('k')));
    assert!(
        matches!(r, Response::Composition { ref state } if !state.consumed && state.mode == InputMode::Direct)
    );
    let r = b.handle(key(Key::Char('k')));
    assert!(matches!(r, Response::Composition { ref state } if state.consumed));
}

#[test]
fn eisu_and_kana_switch_modes_through_the_handler() {
    let tmp = tempfile::tempdir().unwrap();
    let factory = EngineHandlerFactory::open(EngineOptions::new(tmp.path().join("none"))).unwrap();
    let mut h = factory.create();
    h.handle(hello());
    match h.handle(key(Key::Eisu)) {
        Response::Composition { state } => {
            assert!(state.consumed);
            assert_eq!(state.mode, InputMode::Direct);
        }
        other => panic!("{other:?}"),
    }
    match h.handle(key(Key::Kana)) {
        Response::Composition { state } => {
            assert!(state.consumed);
            assert_eq!(state.mode, InputMode::Hiragana);
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn learning_failures_are_reported_by_error_code_only() {
    let tmp = tempfile::tempdir().unwrap();
    let data = data_dir_with_role(tmp.path());
    // An unusable database path: storing the learned selection fails.
    std::fs::create_dir_all(data.join("kotoscope.db")).unwrap();
    let seen: Arc<Mutex<Vec<ErrorCode>>> = Arc::default();
    let sink = Arc::clone(&seen);
    let factory = EngineHandlerFactory::open(EngineOptions::new(&data))
        .unwrap()
        .with_learning_error_reporter(move |code| sink.lock().unwrap().push(code));
    let mut h = factory.create();
    h.handle(hello());
    h.handle(Request::SetContext {
        app: None,
        sensitivity: InputSensitivity::Normal,
        path_hint: None,
    });
    for c in "kotorin".chars() {
        h.handle(key(Key::Char(c)));
    }
    h.handle(key(Key::Space));
    match h.handle(key(Key::Enter)) {
        // The text still reaches the application.
        Response::Composition { state } => assert_eq!(state.commit.as_deref(), Some("Kotlin")),
        other => panic!("{other:?}"),
    }
    assert_eq!(seen.lock().unwrap().len(), 1);
}

#[test]
fn a_broken_configuration_fails_once_at_startup() {
    let tmp = tempfile::tempdir().unwrap();
    std::fs::write(tmp.path().join("config.toml"), "version = 9\n").unwrap();
    let err = EngineHandlerFactory::open(EngineOptions::new(tmp.path())).unwrap_err();
    assert_eq!(err.code, ErrorCode::Unsupported);
}
