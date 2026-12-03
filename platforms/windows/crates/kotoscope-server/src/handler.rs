//! Request handling contract between the pipe server and the conversion engine.
//!
//! The server owns transport concerns (framing, handshake, connection lifetime); everything that
//! depends on dictionaries and composition lives behind [`RequestHandler`]. The real engine
//! (`kotoscope-engine`, Composer + dictionaries) implements these traits; until it exists the
//! server runs with the explicitly provisional [`PassthroughHandler`].

use kotoscope_core::{ErrorCode, InputSensitivity};
use kotoscope_protocol::{CompositionState, InputMode, Request, Response, PROTOCOL_VERSION};

/// Handles the requests of **one** connection (one text-service instance in one application).
///
/// Called sequentially from that connection's thread: one request, one response. Per-connection
/// state (focused field sensitivity, preedit, candidate window) belongs in the handler; state
/// shared by all connections (dictionaries) belongs in the [`HandlerFactory`].
///
/// The connection loop has already validated the handshake when `handle` sees `Request::Hello`
/// (first request, matching [`PROTOCOL_VERSION`]); the handler answers it with `Response::Hello`.
/// Failures must be reported as `Response::Error` — the response is always sent to the client.
pub trait RequestHandler {
    fn handle(&mut self, req: Request) -> Response;
}

/// Creates one [`RequestHandler`] per accepted connection.
///
/// `create` is infallible on purpose: resources that can fail to load (dictionaries, indexes)
/// should be opened when the factory is built at startup, so that a broken installation fails
/// loudly once instead of on every connection. Any `Fn() -> H` closure is a factory.
pub trait HandlerFactory: Send + Sync + 'static {
    type Handler: RequestHandler + Send + 'static;
    fn create(&self) -> Self::Handler;
}

impl<F, H> HandlerFactory for F
where
    F: Fn() -> H + Send + Sync + 'static,
    H: RequestHandler + Send + 'static,
{
    type Handler = H;
    fn create(&self) -> H {
        self()
    }
}

/// **Provisional** handler used until `kotoscope-engine` exists.
///
/// It performs no conversion at all: every key is answered with `consumed: false` and
/// `InputMode::Direct`, so the text service passes keys to the application unchanged. It holds no
/// dictionary, so `Status` reports no project, no layers and zero entries. Requests it cannot
/// serve (`Lookup`, `Commit`, `Reload`, `SetMode`, `SelectCandidate`, `SetConfig`,
/// `CommitComposition`) are answered with `ErrorCode::Unsupported` rather than with fabricated
/// results.
#[derive(Debug, Default)]
pub struct PassthroughHandler {
    sensitivity: InputSensitivity,
}

/// Server identification sent in `Response::Hello` by [`PassthroughHandler`].
pub const PASSTHROUGH_SERVER_NAME: &str = concat!(
    "kotoscope-server/",
    env!("CARGO_PKG_VERSION"),
    " (provisional passthrough)"
);

impl PassthroughHandler {
    pub fn new() -> Self {
        Self::default()
    }
}

impl RequestHandler for PassthroughHandler {
    fn handle(&mut self, req: Request) -> Response {
        match req {
            Request::Hello {
                protocol_version, ..
            } if protocol_version == PROTOCOL_VERSION => Response::Hello {
                server: PASSTHROUGH_SERVER_NAME.to_owned(),
                protocol_version: PROTOCOL_VERSION,
            },
            Request::Hello {
                protocol_version, ..
            } => unsupported(format!(
                "protocol version {protocol_version} is not supported (server speaks {PROTOCOL_VERSION})"
            )),
            Request::SetContext { sensitivity, .. } => {
                // `app` and `path_hint` would select project dictionaries; without a dictionary
                // there is nothing to select, so only the sensitivity is kept.
                self.sensitivity = sensitivity;
                Response::Ok
            }
            Request::Key { .. } => Response::Composition {
                state: CompositionState {
                    consumed: false,
                    segments: Vec::new(),
                    cursor: 0,
                    candidates: None,
                    commit: None,
                    mode: InputMode::Direct,
                },
            },
            // There is never a composition to cancel, so a reset trivially succeeds.
            Request::Reset => Response::Ok,
            Request::Status => Response::Status {
                project: None,
                layers: Vec::new(),
                entries: 0,
                index_version: 0,
                learning_allowed: self.sensitivity.allows_learning(),
                general_conversion: Some(false),
            },
            Request::Lookup { .. } => unsupported(NO_ENGINE.to_owned() + ": lookup"),
            Request::Commit { .. } => unsupported(NO_ENGINE.to_owned() + ": commit"),
            Request::Reload => unsupported(NO_ENGINE.to_owned() + ": reload"),
            Request::SetMode { .. } => unsupported(NO_ENGINE.to_owned() + ": set_mode"),
            Request::SelectCandidate { .. } => {
                unsupported(NO_ENGINE.to_owned() + ": select_candidate")
            }
            Request::SetConfig { .. } => unsupported(NO_ENGINE.to_owned() + ": set_config"),
            Request::CommitComposition => {
                unsupported(NO_ENGINE.to_owned() + ": commit_composition")
            }
        }
    }
}

const NO_ENGINE: &str = "not implemented by the provisional passthrough handler (no engine)";

fn unsupported(message: String) -> Response {
    Response::Error {
        code: ErrorCode::Unsupported,
        message,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kotoscope_protocol::{Key, KeyEvent, LookupMode, Modifiers};

    fn hello() -> Request {
        Request::Hello {
            client: "test".into(),
            protocol_version: PROTOCOL_VERSION,
        }
    }

    fn set_context(s: InputSensitivity) -> Request {
        Request::SetContext {
            app: Some("notepad.exe".into()),
            sensitivity: s,
            path_hint: None,
        }
    }

    fn learning_allowed(h: &mut PassthroughHandler) -> bool {
        match h.handle(Request::Status) {
            Response::Status {
                learning_allowed, ..
            } => learning_allowed,
            other => panic!("expected status, got {other:?}"),
        }
    }

    fn assert_unsupported(r: Response) {
        assert!(
            matches!(
                r,
                Response::Error {
                    code: ErrorCode::Unsupported,
                    ..
                }
            ),
            "expected Unsupported error, got {r:?}"
        );
    }

    #[test]
    fn hello_answers_with_protocol_version_and_provisional_name() {
        let mut h = PassthroughHandler::new();
        match h.handle(hello()) {
            Response::Hello {
                server,
                protocol_version,
            } => {
                assert_eq!(protocol_version, PROTOCOL_VERSION);
                assert_eq!(server, PASSTHROUGH_SERVER_NAME);
                assert!(server.contains("provisional"));
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn hello_with_other_version_is_rejected() {
        let mut h = PassthroughHandler::new();
        let r = h.handle(Request::Hello {
            client: "test".into(),
            protocol_version: PROTOCOL_VERSION + 1,
        });
        assert_unsupported(r);
    }

    #[test]
    fn status_reports_no_dictionary_and_fails_safe_before_context() {
        let mut h = PassthroughHandler::new();
        assert_eq!(
            h.handle(Request::Status),
            Response::Status {
                project: None,
                layers: vec![],
                entries: 0,
                index_version: 0,
                learning_allowed: false,
                general_conversion: Some(false),
            }
        );
    }

    #[test]
    fn set_context_controls_learning_allowed() {
        let mut h = PassthroughHandler::new();
        assert_eq!(
            h.handle(set_context(InputSensitivity::Normal)),
            Response::Ok
        );
        assert!(learning_allowed(&mut h));
        assert_eq!(
            h.handle(set_context(InputSensitivity::Sensitive)),
            Response::Ok
        );
        assert!(!learning_allowed(&mut h));
        assert_eq!(
            h.handle(set_context(InputSensitivity::Normal)),
            Response::Ok
        );
        assert_eq!(
            h.handle(set_context(InputSensitivity::Unknown)),
            Response::Ok
        );
        assert!(!learning_allowed(&mut h));
    }

    #[test]
    fn keys_are_never_consumed() {
        let mut h = PassthroughHandler::new();
        for key in [
            Key::Char('k'),
            Key::Space,
            Key::Enter,
            Key::Backspace,
            Key::ToggleInputMode,
        ] {
            let r = h.handle(Request::Key {
                event: KeyEvent {
                    key,
                    modifiers: Modifiers::default(),
                },
            });
            assert_eq!(
                r,
                Response::Composition {
                    state: CompositionState {
                        consumed: false,
                        segments: vec![],
                        cursor: 0,
                        candidates: None,
                        commit: None,
                        mode: InputMode::Direct,
                    }
                },
                "{key:?}"
            );
        }
    }

    #[test]
    fn reset_without_composition_is_ok() {
        let mut h = PassthroughHandler::new();
        assert_eq!(h.handle(Request::Reset), Response::Ok);
    }

    #[test]
    fn unimplemented_requests_are_unsupported_not_faked() {
        let mut h = PassthroughHandler::new();
        assert_unsupported(h.handle(Request::Lookup {
            reading: "かな".into(),
            mode: LookupMode::Prefix,
            limit: 5,
        }));
        assert_unsupported(h.handle(Request::Commit {
            reading: "かな".into(),
            surface: "仮名".into(),
        }));
        assert_unsupported(h.handle(Request::Reload));
        // Engine-side composition requests: no composer, so nothing to switch, select or commit.
        for mode in [InputMode::Hiragana, InputMode::Katakana, InputMode::Direct] {
            assert_unsupported(h.handle(Request::SetMode { mode }));
        }
        assert_unsupported(h.handle(Request::SelectCandidate { index: 0 }));
        assert_unsupported(h.handle(Request::SetConfig {
            live_conversion: Some(true),
        }));
        assert_unsupported(h.handle(Request::SetConfig {
            live_conversion: None,
        }));
        assert_unsupported(h.handle(Request::CommitComposition));
        // None of them disturbs the passthrough: keys are still not consumed.
        assert!(matches!(
            h.handle(Request::Key {
                event: KeyEvent {
                    key: Key::Char('a'),
                    modifiers: Modifiers::default(),
                },
            }),
            Response::Composition { ref state } if !state.consumed && state.mode == InputMode::Direct
        ));
    }

    #[test]
    fn closures_are_factories() {
        fn create<F: HandlerFactory>(f: &F) -> F::Handler {
            f.create()
        }
        let mut h = create(&PassthroughHandler::new);
        assert!(matches!(h.handle(hello()), Response::Hello { .. }));
    }
}
