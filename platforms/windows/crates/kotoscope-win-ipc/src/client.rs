//! Client side of the engine pipe, independent of the OS transport.
//!
//! The text service calls [`Client::call`] on every key. Design constraints:
//! - Never block typing when the server is down: connection failures are remembered and retried
//!   with exponential backoff, and every failure is reported to the caller, which then passes the
//!   key to the application unchanged.
//! - The first request on a connection is `Hello`; a major-version mismatch is an error.
//! - After a reconnect, the session settings are replayed so the new server session knows the
//!   application, field sensitivity, input mode and composition settings before it sees keys.
//!   The order is `Hello` → last `SetContext` → last successful `SetMode` → last successful
//!   `SetConfig` values (merged field by field into one request). Settings never sent are not
//!   replayed. When the request that triggers the reconnect is itself one of these, it is sent
//!   once, in its own place in that order, instead of being replayed and then sent again.

use std::time::{Duration, Instant};

use kotoscope_protocol::{
    encode_frame, FrameDecoder, InputMode, Request, Response, PROTOCOL_VERSION,
};

use crate::IpcError;

/// A connected byte stream (a named pipe handle on Windows).
pub trait Transport {
    /// Write all of `bytes`.
    fn send(&mut self, bytes: &[u8]) -> Result<(), IpcError>;
    /// Read at least one byte into `buf`. `Ok(0)` means the peer closed the stream.
    fn recv(&mut self, buf: &mut [u8]) -> Result<usize, IpcError>;
}

/// Opens new transports.
pub trait Connector {
    type Transport: Transport;
    fn connect(&mut self) -> Result<Self::Transport, IpcError>;
}

/// One handshaken connection.
pub struct Session<T: Transport> {
    transport: T,
    decoder: FrameDecoder,
}

impl<T: Transport> Session<T> {
    /// Perform the `Hello` handshake on `transport`.
    pub fn handshake(transport: T, client_name: &str) -> Result<Self, IpcError> {
        let mut s = Self {
            transport,
            decoder: FrameDecoder::new(),
        };
        let hello = Request::Hello {
            client: client_name.to_owned(),
            protocol_version: PROTOCOL_VERSION,
        };
        match s.call(&hello)? {
            Response::Hello {
                protocol_version, ..
            } if protocol_version == PROTOCOL_VERSION => Ok(s),
            Response::Hello {
                protocol_version, ..
            } => Err(IpcError::VersionMismatch {
                server: protocol_version,
            }),
            Response::Error { code, message } => {
                Err(IpcError::Server(format!("{code:?}: {message}")))
            }
            other => Err(IpcError::UnexpectedResponse(format!("{other:?}"))),
        }
    }

    /// Send one request and wait for exactly one response.
    pub fn call(&mut self, req: &Request) -> Result<Response, IpcError> {
        let frame = encode_frame(req)?;
        self.transport.send(&frame)?;
        let mut buf = [0u8; 4096];
        loop {
            if let Some(resp) = self.decoder.next_message::<Response>()? {
                return Ok(resp);
            }
            let n = self.transport.recv(&mut buf)?;
            if n == 0 {
                return Err(IpcError::Closed);
            }
            self.decoder.push(&buf[..n]);
        }
    }
}

/// Exponential backoff between reconnect attempts.
#[derive(Debug, Clone)]
pub struct Backoff {
    initial: Duration,
    max: Duration,
    current: Duration,
    next_attempt: Option<Instant>,
}

impl Backoff {
    pub fn new(initial: Duration, max: Duration) -> Self {
        Self {
            initial,
            max,
            current: initial,
            next_attempt: None,
        }
    }

    /// Whether a connection attempt is allowed at `now`.
    pub fn ready(&self, now: Instant) -> bool {
        self.next_attempt.is_none_or(|t| now >= t)
    }

    /// Time left until the next attempt is allowed.
    pub fn remaining(&self, now: Instant) -> Duration {
        self.next_attempt
            .map_or(Duration::ZERO, |t| t.saturating_duration_since(now))
    }

    pub fn failed(&mut self, now: Instant) {
        self.next_attempt = Some(now + self.current);
        self.current = (self.current * 2).min(self.max);
    }

    pub fn succeeded(&mut self) {
        self.current = self.initial;
        self.next_attempt = None;
    }
}

impl Default for Backoff {
    fn default() -> Self {
        Self::new(Duration::from_millis(250), Duration::from_secs(5))
    }
}

/// Composition settings acknowledged by the server, merged field by field.
///
/// Fields are destructured without `..` everywhere so that a new `SetConfig` field fails to
/// compile here until it is replayed too.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct ConfigState {
    live_conversion: Option<bool>,
}

impl ConfigState {
    /// Apply a successful `SetConfig`: set fields replace, omitted fields stay unchanged.
    fn merge(&mut self, update: &Request) {
        if let Request::SetConfig { live_conversion } = update {
            if live_conversion.is_some() {
                self.live_conversion = *live_conversion;
            }
        }
    }

    /// The fields `next` does not set itself (`next` is sent right after, so the rest is moot).
    fn not_set_by(self, next: &Request) -> Self {
        match next {
            Request::SetConfig { live_conversion } => Self {
                live_conversion: self.live_conversion.filter(|_| live_conversion.is_none()),
            },
            _ => self,
        }
    }

    /// The request restoring these settings, or `None` when nothing was ever set.
    fn request(self) -> Option<Request> {
        let Self { live_conversion } = self;
        live_conversion
            .is_some()
            .then_some(Request::SetConfig { live_conversion })
    }
}

/// Reconnecting client.
pub struct Client<C: Connector> {
    connector: C,
    client_name: String,
    session: Option<Session<C::Transport>>,
    backoff: Backoff,
    last_context: Option<Request>,
    last_mode: Option<InputMode>,
    config: ConfigState,
}

impl<C: Connector> Client<C> {
    pub fn new(connector: C, client_name: impl Into<String>) -> Self {
        Self::with_backoff(connector, client_name, Backoff::default())
    }

    pub fn with_backoff(connector: C, client_name: impl Into<String>, backoff: Backoff) -> Self {
        Self {
            connector,
            client_name: client_name.into(),
            session: None,
            backoff,
            last_context: None,
            last_mode: None,
            config: ConfigState::default(),
        }
    }

    pub fn is_connected(&self) -> bool {
        self.session.is_some()
    }

    /// Drop the current connection (e.g. on deactivation).
    pub fn disconnect(&mut self) {
        self.session = None;
    }

    /// Send `req` and return the server's response.
    ///
    /// Errors mean "the server could not be used for this request"; the caller must fall back
    /// to passing the key through. A `Response::Error` from the server is returned as `Ok`.
    pub fn call(&mut self, req: &Request, now: Instant) -> Result<Response, IpcError> {
        if matches!(req, Request::SetContext { .. }) {
            self.last_context = Some(req.clone());
        }
        let response = match self.session.as_mut() {
            Some(session) => match session.call(req) {
                Ok(r) => r,
                Err(e) => {
                    self.session = None;
                    self.backoff.failed(now);
                    return Err(e);
                }
            },
            None => self.connect(now, req)?,
        };
        self.remember_setting(req, &response);
        Ok(response)
    }

    /// Record a mode or config the server accepted, for replay after a reconnect.
    fn remember_setting(&mut self, req: &Request, response: &Response) {
        if matches!(response, Response::Error { .. }) {
            return;
        }
        match req {
            Request::SetMode { mode } => self.last_mode = Some(*mode),
            Request::SetConfig { .. } => self.config.merge(req),
            _ => {}
        }
    }

    /// Requests to send after `Hello`, in order. `None` marks where `trigger` itself goes.
    fn replay_plan(&self, trigger: &Request) -> Vec<Option<Request>> {
        let mut plan = Vec::with_capacity(4);
        match (trigger, &self.last_context) {
            (Request::SetContext { .. }, _) => plan.push(None),
            (_, Some(ctx)) => plan.push(Some(ctx.clone())),
            (_, None) => {}
        }
        match (trigger, self.last_mode) {
            (Request::SetMode { .. }, _) => plan.push(None),
            (_, Some(mode)) => plan.push(Some(Request::SetMode { mode })),
            (_, None) => {}
        }
        if let Some(cfg) = self.config.not_set_by(trigger).request() {
            plan.push(Some(cfg));
        }
        if matches!(trigger, Request::SetConfig { .. }) {
            plan.push(None);
        }
        if !plan.contains(&None) {
            plan.push(None);
        }
        plan
    }

    /// Connect, handshake, replay the session settings and send `trigger` in its place among
    /// them. Returns the response to `trigger`.
    fn connect(&mut self, now: Instant, trigger: &Request) -> Result<Response, IpcError> {
        if !self.backoff.ready(now) {
            return Err(IpcError::Unavailable {
                retry_in: self.backoff.remaining(now),
            });
        }
        let plan = self.replay_plan(trigger);
        let result = self
            .connector
            .connect()
            .and_then(|t| Session::handshake(t, &self.client_name))
            .and_then(|mut s| {
                let mut response = None;
                for step in &plan {
                    match step {
                        Some(replayed) => check_replayed(replayed, s.call(replayed)?)?,
                        None => response = Some(s.call(trigger)?),
                    }
                }
                let response =
                    response.ok_or(IpcError::Internal("request missing from replay plan"))?;
                Ok((s, response))
            });
        match result {
            Ok((s, response)) => {
                self.session = Some(s);
                self.backoff.succeeded();
                Ok(response)
            }
            Err(e) => {
                self.backoff.failed(now);
                Err(e)
            }
        }
    }
}

/// A replayed setting must be acknowledged with its normal success response.
fn check_replayed(req: &Request, response: Response) -> Result<(), IpcError> {
    match (req, response) {
        (_, Response::Error { code, message }) => {
            Err(IpcError::Server(format!("{code:?}: {message}")))
        }
        (Request::SetContext { .. } | Request::SetConfig { .. }, Response::Ok)
        | (Request::SetMode { .. }, Response::Composition { .. }) => Ok(()),
        (_, other) => Err(IpcError::UnexpectedResponse(format!("{other:?}"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kotoscope_protocol::{from_json, CompositionState, InputMode, Key, KeyEvent, Modifiers};
    use std::cell::RefCell;
    use std::collections::VecDeque;
    use std::rc::Rc;

    type Responder = Rc<dyn Fn(&Request) -> Option<Response>>;

    /// In-memory server: decodes request frames and answers via a closure.
    struct FakePeer {
        decoder: FrameDecoder,
        outbox: VecDeque<u8>,
        log: Rc<RefCell<Vec<Request>>>,
        respond: Responder,
        /// Deliver responses in chunks of this many bytes to exercise reassembly.
        chunk: usize,
    }

    impl Transport for FakePeer {
        fn send(&mut self, bytes: &[u8]) -> Result<(), IpcError> {
            self.decoder.push(bytes);
            while let Some(p) = self.decoder.next_frame().unwrap() {
                let req: Request = from_json(std::str::from_utf8(&p).unwrap()).unwrap();
                self.log.borrow_mut().push(req.clone());
                match (self.respond)(&req) {
                    Some(resp) => self.outbox.extend(encode_frame(&resp).unwrap()),
                    None => return Err(IpcError::Io("broken pipe".into())),
                }
            }
            Ok(())
        }
        fn recv(&mut self, buf: &mut [u8]) -> Result<usize, IpcError> {
            let n = self.chunk.min(buf.len()).min(self.outbox.len());
            for b in buf.iter_mut().take(n) {
                *b = self.outbox.pop_front().unwrap();
            }
            Ok(n)
        }
    }

    struct FakeConnector {
        up: Rc<RefCell<bool>>,
        attempts: Rc<RefCell<u32>>,
        log: Rc<RefCell<Vec<Request>>>,
        respond: Responder,
    }

    impl Connector for FakeConnector {
        type Transport = FakePeer;
        fn connect(&mut self) -> Result<FakePeer, IpcError> {
            *self.attempts.borrow_mut() += 1;
            if !*self.up.borrow() {
                return Err(IpcError::NotRunning);
            }
            Ok(FakePeer {
                decoder: FrameDecoder::new(),
                outbox: VecDeque::new(),
                log: self.log.clone(),
                respond: self.respond.clone(),
                chunk: 3,
            })
        }
    }

    fn passthrough(req: &Request) -> Option<Response> {
        Some(match req {
            Request::Hello { .. } => Response::Hello {
                server: "test".into(),
                protocol_version: PROTOCOL_VERSION,
            },
            Request::Key { .. } => Response::Composition {
                state: CompositionState {
                    consumed: false,
                    mode: InputMode::Hiragana,
                    ..Default::default()
                },
            },
            Request::SetMode { mode } => Response::Composition {
                state: CompositionState {
                    mode: *mode,
                    ..Default::default()
                },
            },
            _ => Response::Ok,
        })
    }

    struct Harness {
        up: Rc<RefCell<bool>>,
        attempts: Rc<RefCell<u32>>,
        log: Rc<RefCell<Vec<Request>>>,
        client: Client<FakeConnector>,
    }

    fn harness(respond: impl Fn(&Request) -> Option<Response> + 'static) -> Harness {
        let up = Rc::new(RefCell::new(true));
        let attempts = Rc::new(RefCell::new(0));
        let log = Rc::new(RefCell::new(Vec::new()));
        let connector = FakeConnector {
            up: up.clone(),
            attempts: attempts.clone(),
            log: log.clone(),
            respond: Rc::new(respond),
        };
        Harness {
            up,
            attempts,
            log,
            client: Client::new(connector, "kotoscope-tip/test"),
        }
    }

    fn key(c: char) -> Request {
        Request::Key {
            event: KeyEvent {
                key: Key::Char(c),
                modifiers: Modifiers::default(),
            },
        }
    }

    fn ctx() -> Request {
        Request::SetContext {
            app: Some("notepad.exe".into()),
            sensitivity: kotoscope_core::InputSensitivity::Normal,
            path_hint: None,
        }
    }

    #[test]
    fn first_call_performs_hello_then_request() {
        let mut h = harness(passthrough);
        let now = Instant::now();
        let r = h.client.call(&key('k'), now).unwrap();
        assert!(matches!(r, Response::Composition { ref state } if !state.consumed));
        let log = h.log.borrow();
        assert!(
            matches!(log[0], Request::Hello { protocol_version, .. } if protocol_version == PROTOCOL_VERSION)
        );
        assert_eq!(log[1], key('k'));
        assert_eq!(log.len(), 2);
    }

    #[test]
    fn version_mismatch_is_an_error() {
        let mut h = harness(|req| match req {
            Request::Hello { .. } => Some(Response::Hello {
                server: "future".into(),
                protocol_version: PROTOCOL_VERSION + 1,
            }),
            _ => passthrough(req),
        });
        let e = h.client.call(&key('a'), Instant::now()).unwrap_err();
        assert_eq!(
            e,
            IpcError::VersionMismatch {
                server: PROTOCOL_VERSION + 1
            }
        );
        assert!(!h.client.is_connected());
    }

    #[test]
    fn server_down_is_reported_and_backs_off() {
        let mut h = harness(passthrough);
        *h.up.borrow_mut() = false;
        let t0 = Instant::now();
        assert_eq!(
            h.client.call(&key('a'), t0).unwrap_err(),
            IpcError::NotRunning
        );
        assert_eq!(*h.attempts.borrow(), 1);
        // Within the backoff window: no new connection attempt (typing must stay fast).
        let e = h
            .client
            .call(&key('b'), t0 + Duration::from_millis(10))
            .unwrap_err();
        assert!(matches!(e, IpcError::Unavailable { .. }));
        assert_eq!(*h.attempts.borrow(), 1);
        // After the window: retried; still down, so the window doubles.
        let t1 = t0 + Duration::from_millis(300);
        assert_eq!(
            h.client.call(&key('c'), t1).unwrap_err(),
            IpcError::NotRunning
        );
        assert_eq!(*h.attempts.borrow(), 2);
        assert!(matches!(
            h.client.call(&key('d'), t1 + Duration::from_millis(400)),
            Err(IpcError::Unavailable { .. })
        ));
        // Server comes up: next attempt after the window succeeds.
        *h.up.borrow_mut() = true;
        assert!(h
            .client
            .call(&key('e'), t1 + Duration::from_millis(600))
            .is_ok());
        assert!(h.client.is_connected());
    }

    #[test]
    fn broken_connection_drops_session_and_replays_context_on_reconnect() {
        let fail_next = Rc::new(RefCell::new(false));
        let f = fail_next.clone();
        let mut h = harness(move |req| {
            if matches!(req, Request::Key { .. }) && f.replace(false) {
                return None;
            }
            passthrough(req)
        });
        let t0 = Instant::now();
        assert_eq!(h.client.call(&ctx(), t0).unwrap(), Response::Ok);
        *fail_next.borrow_mut() = true;
        assert!(h.client.call(&key('a'), t0).is_err());
        assert!(!h.client.is_connected());
        h.log.borrow_mut().clear();
        h.client
            .call(&key('b'), t0 + Duration::from_secs(1))
            .unwrap();
        let log = h.log.borrow();
        assert!(matches!(log[0], Request::Hello { .. }));
        assert_eq!(log[1], ctx(), "context replayed before keys");
        assert_eq!(log[2], key('b'));
    }

    fn set_mode(mode: InputMode) -> Request {
        Request::SetMode { mode }
    }

    fn set_config(live_conversion: Option<bool>) -> Request {
        Request::SetConfig { live_conversion }
    }

    /// Responder that breaks the connection on the next `Key` after `arm` is set.
    fn breakable(
        inner: impl Fn(&Request) -> Option<Response> + 'static,
    ) -> (Rc<RefCell<bool>>, impl Fn(&Request) -> Option<Response>) {
        let fail_next = Rc::new(RefCell::new(false));
        let f = fail_next.clone();
        let respond = move |req: &Request| {
            if matches!(req, Request::Key { .. }) && f.replace(false) {
                return None;
            }
            inner(req)
        };
        (fail_next, respond)
    }

    /// Break the current connection with a key, then clear the log.
    fn break_connection(h: &mut Harness, arm: &Rc<RefCell<bool>>, now: Instant) {
        *arm.borrow_mut() = true;
        assert!(h.client.call(&key('x'), now).is_err());
        assert!(!h.client.is_connected());
        h.log.borrow_mut().clear();
    }

    #[test]
    fn reconnect_replays_context_then_mode_then_config() {
        let (arm, respond) = breakable(passthrough);
        let mut h = harness(respond);
        let t0 = Instant::now();
        h.client.call(&ctx(), t0).unwrap();
        h.client.call(&set_mode(InputMode::Katakana), t0).unwrap();
        h.client.call(&set_config(Some(true)), t0).unwrap();
        break_connection(&mut h, &arm, t0);
        h.client
            .call(&key('b'), t0 + Duration::from_secs(1))
            .unwrap();
        let log = h.log.borrow();
        assert!(matches!(log[0], Request::Hello { .. }));
        assert_eq!(
            log[1..],
            [
                ctx(),
                set_mode(InputMode::Katakana),
                set_config(Some(true)),
                key('b')
            ]
        );
    }

    #[test]
    fn reconnect_without_settings_replays_only_context() {
        let (arm, respond) = breakable(passthrough);
        let mut h = harness(respond);
        let t0 = Instant::now();
        h.client.call(&ctx(), t0).unwrap();
        // A config request that sets nothing is not a setting to restore.
        h.client.call(&set_config(None), t0).unwrap();
        break_connection(&mut h, &arm, t0);
        h.client
            .call(&key('b'), t0 + Duration::from_secs(1))
            .unwrap();
        let log = h.log.borrow();
        assert_eq!(log[1..], [ctx(), key('b')]);
    }

    #[test]
    fn replayed_mode_and_config_are_the_last_successful_values() {
        let reject_hiragana = |req: &Request| match req {
            Request::SetMode {
                mode: InputMode::Hiragana,
            } => Some(Response::Error {
                code: kotoscope_core::ErrorCode::Internal,
                message: "rejected".into(),
            }),
            _ => passthrough(req),
        };
        let (arm, respond) = breakable(reject_hiragana);
        let mut h = harness(respond);
        let t0 = Instant::now();
        h.client.call(&set_mode(InputMode::Direct), t0).unwrap();
        h.client.call(&set_mode(InputMode::Katakana), t0).unwrap();
        // Rejected by the server: must not replace Katakana.
        let r = h.client.call(&set_mode(InputMode::Hiragana), t0).unwrap();
        assert!(matches!(r, Response::Error { .. }));
        h.client.call(&set_config(Some(true)), t0).unwrap();
        // Omitted fields are left unchanged: the merged config keeps `live_conversion`.
        h.client.call(&set_config(None), t0).unwrap();
        break_connection(&mut h, &arm, t0);
        h.client
            .call(&key('b'), t0 + Duration::from_secs(1))
            .unwrap();
        {
            let log = h.log.borrow();
            assert_eq!(
                log[1..],
                [
                    set_mode(InputMode::Katakana),
                    set_config(Some(true)),
                    key('b')
                ]
            );
        }
        h.client
            .call(&set_config(Some(false)), t0 + Duration::from_secs(1))
            .unwrap();
        break_connection(&mut h, &arm, t0 + Duration::from_secs(1));
        h.client
            .call(&key('c'), t0 + Duration::from_secs(10))
            .unwrap();
        let log = h.log.borrow();
        assert_eq!(
            log[1..],
            [
                set_mode(InputMode::Katakana),
                set_config(Some(false)),
                key('c')
            ]
        );
    }

    #[test]
    fn reconnecting_request_takes_its_place_in_the_replay_order() {
        let (arm, respond) = breakable(passthrough);
        let mut h = harness(respond);
        let t0 = Instant::now();
        h.client.call(&ctx(), t0).unwrap();
        h.client.call(&set_mode(InputMode::Katakana), t0).unwrap();
        h.client.call(&set_config(Some(true)), t0).unwrap();
        let mut t = t0;

        // SetContext: sent once, in the context slot, before the mode and config.
        let other_ctx = Request::SetContext {
            app: Some("code.exe".into()),
            sensitivity: kotoscope_core::InputSensitivity::Normal,
            path_hint: None,
        };
        break_connection(&mut h, &arm, t);
        t += Duration::from_secs(10);
        assert_eq!(h.client.call(&other_ctx, t).unwrap(), Response::Ok);
        assert_eq!(
            h.log.borrow()[1..],
            [
                other_ctx.clone(),
                set_mode(InputMode::Katakana),
                set_config(Some(true))
            ]
        );

        // SetMode: sent once, between the context and the config; its response is returned.
        break_connection(&mut h, &arm, t);
        t += Duration::from_secs(10);
        let r = h.client.call(&set_mode(InputMode::Direct), t).unwrap();
        assert!(
            matches!(r, Response::Composition { ref state } if state.mode == InputMode::Direct)
        );
        assert_eq!(
            h.log.borrow()[1..],
            [
                other_ctx.clone(),
                set_mode(InputMode::Direct),
                set_config(Some(true))
            ]
        );

        // SetConfig covering every stored field: the stored config is not sent as well.
        break_connection(&mut h, &arm, t);
        t += Duration::from_secs(10);
        assert_eq!(
            h.client.call(&set_config(Some(false)), t).unwrap(),
            Response::Ok
        );
        assert_eq!(
            h.log.borrow()[1..],
            [
                other_ctx.clone(),
                set_mode(InputMode::Direct),
                set_config(Some(false))
            ]
        );

        // SetConfig setting nothing: the stored config is replayed before it.
        break_connection(&mut h, &arm, t);
        t += Duration::from_secs(10);
        assert_eq!(h.client.call(&set_config(None), t).unwrap(), Response::Ok);
        assert_eq!(
            h.log.borrow()[1..],
            [
                other_ctx,
                set_mode(InputMode::Direct),
                set_config(Some(false)),
                set_config(None)
            ]
        );
    }

    #[test]
    fn failed_settings_replay_fails_the_connection_like_context_replay() {
        let reject_mode = Rc::new(RefCell::new(false));
        let r = reject_mode.clone();
        let (arm, respond) = breakable(move |req| match req {
            Request::SetMode { .. } if *r.borrow() => Some(Response::Error {
                code: kotoscope_core::ErrorCode::Internal,
                message: "boom".into(),
            }),
            _ => passthrough(req),
        });
        let mut h = harness(respond);
        let t0 = Instant::now();
        h.client.call(&set_mode(InputMode::Katakana), t0).unwrap();
        break_connection(&mut h, &arm, t0);
        *reject_mode.borrow_mut() = true;
        let t1 = t0 + Duration::from_secs(1);
        let e = h.client.call(&key('b'), t1).unwrap_err();
        assert!(matches!(e, IpcError::Server(_)), "{e:?}");
        assert!(!h.client.is_connected());
        // The key itself was never sent, and the failure backs off like any connect failure.
        assert!(!h.log.borrow().contains(&key('b')));
        assert!(matches!(
            h.client.call(&key('c'), t1 + Duration::from_millis(1)),
            Err(IpcError::Unavailable { .. })
        ));
    }

    #[test]
    fn unexpected_response_to_replayed_mode_fails_the_connection() {
        let ok_mode = Rc::new(RefCell::new(false));
        let o = ok_mode.clone();
        let (arm, respond) = breakable(move |req| match req {
            Request::SetMode { .. } if *o.borrow() => Some(Response::Ok),
            _ => passthrough(req),
        });
        let mut h = harness(respond);
        let t0 = Instant::now();
        h.client.call(&set_mode(InputMode::Katakana), t0).unwrap();
        break_connection(&mut h, &arm, t0);
        *ok_mode.borrow_mut() = true;
        let e = h
            .client
            .call(&key('b'), t0 + Duration::from_secs(1))
            .unwrap_err();
        assert!(matches!(e, IpcError::UnexpectedResponse(_)), "{e:?}");
        assert!(!h.client.is_connected());
    }

    #[test]
    fn set_context_is_not_sent_twice_on_connect() {
        let mut h = harness(passthrough);
        h.client.call(&ctx(), Instant::now()).unwrap();
        let log = h.log.borrow();
        assert_eq!(log.len(), 2);
        assert_eq!(log[1], ctx());
    }

    #[test]
    fn server_error_response_is_returned_not_swallowed() {
        let mut h = harness(|req| match req {
            Request::Key { .. } => Some(Response::Error {
                code: kotoscope_core::ErrorCode::Internal,
                message: "boom".into(),
            }),
            _ => passthrough(req),
        });
        let r = h.client.call(&key('a'), Instant::now()).unwrap();
        assert!(matches!(r, Response::Error { .. }));
        assert!(h.client.is_connected());
    }

    #[test]
    fn peer_closing_mid_response_is_an_error() {
        struct Closed;
        impl Transport for Closed {
            fn send(&mut self, _: &[u8]) -> Result<(), IpcError> {
                Ok(())
            }
            fn recv(&mut self, _: &mut [u8]) -> Result<usize, IpcError> {
                Ok(0)
            }
        }
        assert_eq!(
            Session::handshake(Closed, "t").err(),
            Some(IpcError::Closed)
        );
    }

    #[test]
    fn backoff_caps_at_max() {
        let mut b = Backoff::new(Duration::from_millis(100), Duration::from_millis(300));
        let t = Instant::now();
        for _ in 0..10 {
            b.failed(t);
        }
        assert_eq!(b.remaining(t), Duration::from_millis(300));
        b.succeeded();
        assert!(b.ready(t));
    }
}
