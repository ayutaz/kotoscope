//! Named-pipe round trip between the real client (`kotoscope_win_ipc::win::PipeConnector` +
//! `Client`) and the real server (`kotoscope_server::pipe::PipeServer`).
//!
//! Windows only: runs on the Windows CI runner. Each test uses its own pipe name so tests can run
//! in parallel and never touch a user's real `kotoscope-<SID>-engine` pipe.
#![cfg(windows)]

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use kotoscope_core::InputSensitivity;
use kotoscope_protocol::{InputMode, Key, KeyEvent, Modifiers, Request, Response};
use kotoscope_server::pipe::{PipeServer, ServerError};
use kotoscope_server::{ConnectionSummary, PassthroughHandler, PipeServerConfig};
use kotoscope_win_ipc::win::{current_user_sid, PipeConnector};
use kotoscope_win_ipc::{Backoff, Client, IpcError};

const IO_TIMEOUT_MS: u32 = 2000;
const WAIT: Duration = Duration::from_secs(10);

fn unique_pipe_name() -> String {
    static N: AtomicU32 = AtomicU32::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    format!(
        r"\\.\pipe\kotoscope-test-{}-{}-{}",
        std::process::id(),
        nanos,
        N.fetch_add(1, Ordering::Relaxed)
    )
}

/// Outcome of every closed connection, as `Ok(summary)` or the error's text.
type Closed = Receiver<(u64, Result<ConnectionSummary, String>)>;

/// Bind `name` and run the provisional server on a background thread.
fn start_server(name: &str, sid: &str, config: PipeServerConfig) -> Closed {
    let server = PipeServer::bind(name, sid, config).expect("bind");
    assert_eq!(server.pipe_name(), name);
    let (tx, rx) = channel();
    thread::spawn(move || {
        let result = server.run(PassthroughHandler::new, move |id, r| {
            let _ = tx.send((id, r.as_ref().map(|s| *s).map_err(|e| e.to_string())));
        });
        // `run` only returns on a fatal error; make it visible in the test output.
        panic!("server stopped: {:?}", result.err());
    });
    rx
}

fn client(name: &str, sid: &str) -> Client<PipeConnector> {
    // Short backoff so a test can retry quickly after an expected failure.
    Client::with_backoff(
        PipeConnector::with_name(name, sid.to_owned(), IO_TIMEOUT_MS),
        "kotoscope-tip/pipe-test",
        Backoff::new(Duration::from_millis(1), Duration::from_millis(1)),
    )
}

fn key(c: char) -> Request {
    Request::Key {
        event: KeyEvent {
            key: Key::Char(c),
            modifiers: Modifiers::default(),
        },
    }
}

fn learning_allowed(c: &mut Client<PipeConnector>) -> bool {
    match c.call(&Request::Status, Instant::now()).unwrap() {
        Response::Status {
            project,
            layers,
            entries,
            learning_allowed,
            ..
        } => {
            assert_eq!((project, layers.len(), entries), (None, 0, 0));
            learning_allowed
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn hello_key_status_round_trip_over_the_pipe() {
    let sid = current_user_sid().unwrap();
    let name = unique_pipe_name();
    let closed = start_server(&name, &sid, PipeServerConfig::default());

    let mut c = client(&name, &sid);
    match c.call(&key('k'), Instant::now()).unwrap() {
        Response::Composition { state } => {
            assert!(!state.consumed);
            assert_eq!(state.mode, InputMode::Direct);
        }
        other => panic!("{other:?}"),
    }
    assert!(c.is_connected());
    assert!(!learning_allowed(&mut c));
    let ctx = Request::SetContext {
        app: Some("notepad.exe".into()),
        sensitivity: InputSensitivity::Normal,
        path_hint: None,
    };
    assert_eq!(c.call(&ctx, Instant::now()).unwrap(), Response::Ok);
    assert!(learning_allowed(&mut c));

    c.disconnect();
    let (_, result) = closed.recv_timeout(WAIT).expect("server saw the close");
    // Hello, Key, Status, SetContext, Status
    assert_eq!(result, Ok(ConnectionSummary { requests: 5 }));
}

#[test]
fn second_server_on_the_same_pipe_is_refused() {
    let sid = current_user_sid().unwrap();
    let name = unique_pipe_name();
    let first = PipeServer::bind(&name, &sid, PipeServerConfig::default()).unwrap();
    match PipeServer::bind(&name, &sid, PipeServerConfig::default()) {
        Err(ServerError::AlreadyRunning { name: n }) => assert_eq!(n, name),
        Err(other) => panic!("unexpected error: {other}"),
        Ok(_) => panic!("second server must not bind"),
    }
    // Also refused while the first one is serving clients.
    drop(first);
    let _closed = start_server(&name, &sid, PipeServerConfig::default());
    let mut c = client(&name, &sid);
    assert!(c.call(&Request::Status, Instant::now()).is_ok());
    assert!(matches!(
        PipeServer::bind(&name, &sid, PipeServerConfig::default()),
        Err(ServerError::AlreadyRunning { .. })
    ));
}

#[test]
fn concurrent_clients_get_their_own_sessions() {
    let sid = current_user_sid().unwrap();
    let name = unique_pipe_name();
    let _closed = start_server(&name, &sid, PipeServerConfig::default());
    let mut a = client(&name, &sid);
    let mut b = client(&name, &sid);
    let normal = Request::SetContext {
        app: Some("code.exe".into()),
        sensitivity: InputSensitivity::Normal,
        path_hint: None,
    };
    let sensitive = Request::SetContext {
        app: Some("keepass.exe".into()),
        sensitivity: InputSensitivity::Sensitive,
        path_hint: None,
    };
    assert_eq!(a.call(&normal, Instant::now()).unwrap(), Response::Ok);
    assert_eq!(b.call(&sensitive, Instant::now()).unwrap(), Response::Ok);
    assert!(learning_allowed(&mut a));
    assert!(!learning_allowed(&mut b));
}

#[test]
fn instance_limit_makes_extra_clients_wait_until_a_slot_frees() {
    let sid = current_user_sid().unwrap();
    let name = unique_pipe_name();
    let config = PipeServerConfig {
        max_instances: 2,
        ..PipeServerConfig::default()
    };
    let closed = start_server(&name, &sid, config);
    let mut a = client(&name, &sid);
    let mut b = client(&name, &sid);
    assert!(a.call(&Request::Status, Instant::now()).is_ok());
    assert!(b.call(&Request::Status, Instant::now()).is_ok());

    // Both instances are taken: a third client is told the pipe is busy instead of hanging.
    let mut c = client(&name, &sid);
    let e = c.call(&Request::Status, Instant::now()).unwrap_err();
    assert!(
        matches!(e, IpcError::Timeout | IpcError::Io(_)),
        "expected busy pipe, got {e:?}"
    );

    a.disconnect();
    let (_, a_result) = closed
        .recv_timeout(WAIT)
        .expect("server released a's instance");
    assert!(a_result.is_ok(), "{a_result:?}");
    let deadline = Instant::now() + WAIT;
    loop {
        match c.call(&Request::Status, Instant::now()) {
            Ok(r) => {
                assert!(matches!(r, Response::Status { .. }));
                break;
            }
            Err(_) if Instant::now() < deadline => thread::sleep(Duration::from_millis(20)),
            Err(e) => panic!("third client never got a slot: {e:?}"),
        }
    }
}

#[test]
fn invalid_names_and_limits_are_refused_before_creating_anything() {
    let sid = current_user_sid().unwrap();
    assert!(matches!(
        PipeServer::bind(r"\\server\pipe\x", &sid, PipeServerConfig::default()),
        Err(ServerError::Config(_))
    ));
    assert!(matches!(
        PipeServer::bind(
            &unique_pipe_name(),
            &sid,
            PipeServerConfig {
                max_instances: 0,
                ..PipeServerConfig::default()
            }
        ),
        Err(ServerError::Config(_))
    ));
    assert!(matches!(
        PipeServer::bind(
            &unique_pipe_name(),
            "S-1-5-18)(A;;GA;;;WD",
            PipeServerConfig::default()
        ),
        Err(ServerError::Ipc(IpcError::InvalidSid(_)))
    ));
}
