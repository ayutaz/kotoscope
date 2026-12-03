//! The real client stack (`kotoscope_win_ipc::Session` / `Client`) against the real server loop
//! (`serve_connection` + `PassthroughHandler`), connected by an in-memory duplex byte stream with
//! the server on its own thread — the same shape as the named-pipe deployment, minus Win32.

use std::io::{self, Read, Write};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::thread::{self, JoinHandle};
use std::time::Instant;

use kotoscope_core::{ErrorCode, InputSensitivity};
use kotoscope_protocol::{
    InputMode, Key, KeyEvent, Modifiers, Request, Response, PROTOCOL_VERSION,
};
use kotoscope_server::{
    serve_connection, ConnectionSummary, HandlerFactory, PassthroughHandler, RequestHandler,
    ServeError, PASSTHROUGH_SERVER_NAME,
};
use kotoscope_win_ipc::{Client, Connector, IpcError, Session, Transport};

/// One direction of the duplex stream: byte chunks over a channel. Dropping the sender is EOF.
struct ByteReader {
    rx: Receiver<Vec<u8>>,
    pending: Vec<u8>,
}

impl ByteReader {
    fn read_into(&mut self, buf: &mut [u8]) -> usize {
        if self.pending.is_empty() {
            match self.rx.recv() {
                Ok(chunk) => self.pending = chunk,
                Err(_) => return 0,
            }
        }
        let n = buf.len().min(self.pending.len());
        buf[..n].copy_from_slice(&self.pending[..n]);
        self.pending.drain(..n);
        n
    }
}

/// Server end, implementing `Read + Write` like a pipe handle.
struct ServerEnd {
    reader: ByteReader,
    tx: Sender<Vec<u8>>,
}

impl Read for ServerEnd {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        Ok(self.reader.read_into(buf))
    }
}

impl Write for ServerEnd {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        // Deliver in small pieces to exercise reassembly on the client side.
        for piece in buf.chunks(5) {
            self.tx
                .send(piece.to_vec())
                .map_err(|_| io::Error::new(io::ErrorKind::BrokenPipe, "client gone"))?;
        }
        Ok(buf.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Client end, implementing the ipc crate's `Transport`.
struct ClientEnd {
    reader: ByteReader,
    tx: Sender<Vec<u8>>,
}

impl Transport for ClientEnd {
    fn send(&mut self, bytes: &[u8]) -> Result<(), IpcError> {
        // Split every request frame in two to exercise reassembly on the server side.
        let mid = bytes.len() / 2;
        for piece in [&bytes[..mid], &bytes[mid..]] {
            self.tx.send(piece.to_vec()).map_err(|_| IpcError::Closed)?;
        }
        Ok(())
    }
    fn recv(&mut self, buf: &mut [u8]) -> Result<usize, IpcError> {
        Ok(self.reader.read_into(buf))
    }
}

type ServerThread = JoinHandle<Result<ConnectionSummary, ServeError>>;

/// Spawn a server thread running `serve_connection` with a handler from `factory`.
fn spawn_server<F: HandlerFactory>(factory: &F) -> (ClientEnd, ServerThread) {
    let (c2s_tx, c2s_rx) = channel();
    let (s2c_tx, s2c_rx) = channel();
    let mut handler = factory.create();
    let server = thread::spawn(move || {
        let mut end = ServerEnd {
            reader: ByteReader {
                rx: c2s_rx,
                pending: Vec::new(),
            },
            tx: s2c_tx,
        };
        serve_connection(&mut end, &mut handler)
    });
    let client = ClientEnd {
        reader: ByteReader {
            rx: s2c_rx,
            pending: Vec::new(),
        },
        tx: c2s_tx,
    };
    (client, server)
}

fn key(k: Key) -> Request {
    Request::Key {
        event: KeyEvent {
            key: k,
            modifiers: Modifiers::default(),
        },
    }
}

fn status(s: &mut Session<ClientEnd>) -> bool {
    match s.call(&Request::Status).unwrap() {
        Response::Status {
            project,
            layers,
            entries,
            learning_allowed,
            ..
        } => {
            assert_eq!(project, None);
            assert!(layers.is_empty());
            assert_eq!(entries, 0);
            learning_allowed
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn session_handshake_keys_status_and_clean_close() {
    let (transport, server) = spawn_server(&PassthroughHandler::new);
    let mut s = Session::handshake(transport, "kotoscope-tip/test").unwrap();

    for k in [Key::Char('k'), Key::Char('a'), Key::Space, Key::Enter] {
        match s.call(&key(k)).unwrap() {
            Response::Composition { state } => {
                assert!(!state.consumed, "{k:?} must pass through");
                assert!(state.segments.is_empty());
                assert_eq!(state.commit, None);
                assert_eq!(state.mode, InputMode::Direct);
            }
            other => panic!("{other:?}"),
        }
    }

    assert!(!status(&mut s), "unknown field must not allow learning");
    let ctx = Request::SetContext {
        app: Some("notepad.exe".into()),
        sensitivity: InputSensitivity::Normal,
        path_hint: None,
    };
    assert_eq!(s.call(&ctx).unwrap(), Response::Ok);
    assert!(status(&mut s));

    match s
        .call(&Request::Commit {
            reading: "かな".into(),
            surface: "仮名".into(),
        })
        .unwrap()
    {
        Response::Error { code, .. } => assert_eq!(code, ErrorCode::Unsupported),
        other => panic!("{other:?}"),
    }

    drop(s);
    let summary = server.join().unwrap().unwrap();
    // Hello + 4 keys + Status + SetContext + Status + Commit
    assert_eq!(summary.requests, 9);
}

/// Send one raw request frame and collect every response until the server closes or `want`
/// responses arrived (bypasses `Session`, which hides the Hello reply and rejects bad versions).
fn raw_exchange(t: &mut ClientEnd, req: &Request, want: usize) -> Vec<Response> {
    t.send(&kotoscope_protocol::encode_frame(req).unwrap())
        .unwrap();
    let mut dec = kotoscope_protocol::FrameDecoder::new();
    let mut out = Vec::new();
    let mut buf = [0u8; 256];
    while out.len() < want {
        while let Some(r) = dec.next_message::<Response>().unwrap() {
            out.push(r);
        }
        if out.len() >= want {
            break;
        }
        let n = t.recv(&mut buf).unwrap();
        if n == 0 {
            break;
        }
        dec.push(&buf[..n]);
    }
    out
}

#[test]
fn server_name_identifies_the_provisional_handler() {
    let (mut t, server) = spawn_server(&PassthroughHandler::new);
    let hello = Request::Hello {
        client: "raw".into(),
        protocol_version: PROTOCOL_VERSION,
    };
    assert_eq!(
        raw_exchange(&mut t, &hello, 1),
        [Response::Hello {
            server: PASSTHROUGH_SERVER_NAME.into(),
            protocol_version: PROTOCOL_VERSION
        }]
    );
    drop(t);
    assert_eq!(server.join().unwrap().unwrap().requests, 1);
}

/// Opens a fresh in-memory connection (with its own server thread) per `connect`.
struct MemConnector {
    servers: Vec<ServerThread>,
}

impl Connector for MemConnector {
    type Transport = ClientEnd;
    fn connect(&mut self) -> Result<ClientEnd, IpcError> {
        let (t, server) = spawn_server(&PassthroughHandler::new);
        self.servers.push(server);
        Ok(t)
    }
}

#[test]
fn reconnecting_client_replays_context_to_a_new_server_session() {
    let mut client = Client::new(MemConnector { servers: vec![] }, "kotoscope-tip/test");
    let now = Instant::now();
    let ctx = Request::SetContext {
        app: Some("code.exe".into()),
        sensitivity: InputSensitivity::Normal,
        path_hint: None,
    };
    assert_eq!(client.call(&ctx, now).unwrap(), Response::Ok);
    assert!(matches!(
        client.call(&Request::Status, now).unwrap(),
        Response::Status {
            learning_allowed: true,
            ..
        }
    ));

    // Simulate the TIP being deactivated: the server session ends, a new one is opened on the
    // next key, and the client replays SetContext so the new handler knows the field.
    client.disconnect();
    assert!(matches!(
        client.call(&key(Key::Char('a')), now).unwrap(),
        Response::Composition { ref state } if !state.consumed
    ));
    assert!(matches!(
        client.call(&Request::Status, now).unwrap(),
        Response::Status {
            learning_allowed: true,
            ..
        }
    ));
}

#[test]
fn client_with_wrong_version_is_rejected_by_the_server() {
    let (mut t, server) = spawn_server(&PassthroughHandler::new);
    let hello = Request::Hello {
        client: "future".into(),
        protocol_version: PROTOCOL_VERSION + 1,
    };
    // Ask for more than one response: the server must answer once and then close.
    let resp = raw_exchange(&mut t, &hello, 2);
    assert_eq!(resp.len(), 1, "{resp:?}");
    assert!(matches!(
        resp[0],
        Response::Error {
            code: ErrorCode::Unsupported,
            ..
        }
    ));
    assert!(matches!(
        server.join().unwrap(),
        Err(ServeError::Rejected { .. })
    ));
}

#[test]
fn custom_handler_factories_plug_in() {
    /// A stand-in for the future engine: consumes every key.
    struct Consumes;
    impl RequestHandler for Consumes {
        fn handle(&mut self, req: Request) -> Response {
            match req {
                Request::Hello { .. } => Response::Hello {
                    server: "engine".into(),
                    protocol_version: PROTOCOL_VERSION,
                },
                Request::Key { .. } => Response::Composition {
                    state: kotoscope_protocol::CompositionState {
                        consumed: true,
                        ..Default::default()
                    },
                },
                _ => Response::Ok,
            }
        }
    }
    let (t, server) = spawn_server(&|| Consumes);
    let mut s = Session::handshake(t, "t").unwrap();
    assert!(matches!(
        s.call(&key(Key::Char('z'))).unwrap(),
        Response::Composition { ref state } if state.consumed
    ));
    drop(s);
    assert_eq!(server.join().unwrap().unwrap().requests, 2);
}
