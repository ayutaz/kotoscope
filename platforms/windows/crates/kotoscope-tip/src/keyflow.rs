//! Key handling state machine behind `ITfKeyEventSink`.
//!
//! TSF asks first `OnTestKeyDown` ("will you eat this key?", must not change the document) and then
//! `OnKeyDown` (do it). The engine is stateful, so the key is sent to the server **once**, in
//! whichever of the two comes first; the result is kept as *pending* until `OnKeyDown` applies it.
//!
//! Invariants:
//! - The key goes to the application whenever the server cannot be used (not running, timeout,
//!   protocol error, error response): typing never stops because of KotoScope.
//! - Password/PIN fields and the secure desktop never reach the server.
//! - If the connection breaks while a composition is shown, that key is eaten once to finalize
//!   the visible text (otherwise the composition would be orphaned); the following keys pass.

use std::time::Instant;

use kotoscope_protocol::{CompositionState, Key, KeyEvent, Request, Response};
use kotoscope_win_ipc::{Client, Connector, IpcError};

use crate::field::FieldPolicy;
use crate::keymap::is_mode_key;

/// Access to the server (the pipe [`Client`] in production).
pub trait Engine {
    fn call(&mut self, req: &Request, now: Instant) -> Result<Response, IpcError>;
}

impl<C: Connector> Engine for Client<C> {
    fn call(&mut self, req: &Request, now: Instant) -> Result<Response, IpcError> {
        Client::call(self, req, now)
    }
}

/// Context state that decides whether a key may reach the server.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Gate {
    /// Activated with `TF_TMAE_SECUREMODE` (logon / UAC desktop).
    pub secure_mode: bool,
    /// `GUID_COMPARTMENT_KEYBOARD_OPENCLOSE`.
    pub open: bool,
    pub field: FieldPolicy,
}

/// Why a key was passed to the application.
#[derive(Debug, Clone, PartialEq)]
pub enum PassReason {
    SecureMode,
    DirectField,
    KeyboardClosed,
    Unmapped,
    NotConsumed,
    Server(IpcError),
    ServerError(String),
    UnexpectedResponse(String),
    /// consumed=false together with a commit or preedit change violates the protocol contract.
    ContractViolation,
}

#[derive(Debug, Clone, PartialEq)]
enum Outcome {
    Eat(CompositionState),
    Pass(PassReason),
    /// Connection lost while composing: eat this key and finalize the visible preedit.
    Finalize(IpcError),
}

impl Outcome {
    fn eats(&self) -> bool {
        !matches!(self, Outcome::Pass(_))
    }
}

/// Result of `OnTestKeyDown`.
#[derive(Debug, Clone, PartialEq)]
pub struct TestDecision {
    pub eat: bool,
    pub pass_reason: Option<PassReason>,
}

/// Result of `OnKeyDown`.
#[derive(Debug, Clone, PartialEq)]
pub struct KeyDecision {
    pub eat: bool,
    /// Server state to apply in an edit session.
    pub apply: Option<CompositionState>,
    /// End the composition keeping its current text (server lost).
    pub finalize: bool,
    pub pass_reason: Option<PassReason>,
    pub error: Option<IpcError>,
}

#[derive(Debug)]
struct Pending {
    vk: u16,
    outcome: Outcome,
}

#[derive(Debug, Default)]
pub struct KeyFlow {
    pending: Option<Pending>,
    eaten_down: Vec<u16>,
    /// Preedit currently shown (as last applied); empty = not composing.
    shown_preedit: String,
    /// Commit text from a consumed result whose `OnKeyDown` never arrived.
    carry_commit: Option<String>,
}

impl KeyFlow {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_composing(&self) -> bool {
        !self.shown_preedit.is_empty()
    }

    /// `OnTestKeyDown`.
    pub fn test_key_down(
        &mut self,
        engine: &mut impl Engine,
        gate: Gate,
        vk: u16,
        event: Option<KeyEvent>,
        now: Instant,
    ) -> TestDecision {
        if let Some(p) = &self.pending {
            if p.vk == vk {
                return decision_of(&p.outcome);
            }
        }
        self.drop_stale_pending();
        let outcome = self.evaluate(engine, gate, event, now);
        let d = decision_of(&outcome);
        // Only eaten keys are kept: TSF calls OnKeyDown only for them, and the server has already
        // changed its state. A passed key changed nothing (consumed=false), so the next press is
        // evaluated afresh (the gate may have changed in between, e.g. tray mode switch).
        if outcome.eats() {
            self.pending = Some(Pending { vk, outcome });
        }
        d
    }

    /// `OnKeyDown`.
    pub fn key_down(
        &mut self,
        engine: &mut impl Engine,
        gate: Gate,
        vk: u16,
        event: Option<KeyEvent>,
        now: Instant,
    ) -> KeyDecision {
        let outcome = match self.pending.take() {
            Some(p) if p.vk == vk => p.outcome,
            other => {
                self.pending = other;
                self.drop_stale_pending();
                self.evaluate(engine, gate, event, now)
            }
        };
        if outcome.eats() {
            self.eaten_down.push(vk);
        }
        match outcome {
            Outcome::Eat(mut state) => {
                if let Some(carried) = self.carry_commit.take() {
                    state.commit = Some(carried + state.commit.as_deref().unwrap_or(""));
                }
                self.shown_preedit = state.preedit();
                KeyDecision {
                    eat: true,
                    apply: Some(state),
                    finalize: false,
                    pass_reason: None,
                    error: None,
                }
            }
            Outcome::Finalize(e) => {
                self.shown_preedit.clear();
                KeyDecision {
                    eat: true,
                    apply: None,
                    finalize: true,
                    pass_reason: None,
                    error: Some(e),
                }
            }
            Outcome::Pass(reason) => KeyDecision {
                eat: false,
                apply: None,
                finalize: false,
                pass_reason: Some(reason),
                error: None,
            },
        }
    }

    /// `OnTestKeyUp` / `OnKeyUp`: eat the release of keys whose press was eaten.
    pub fn test_key_up(&self, vk: u16) -> bool {
        self.eaten_down.contains(&vk)
    }

    pub fn key_up(&mut self, vk: u16) -> bool {
        match self.eaten_down.iter().position(|&v| v == vk) {
            Some(i) => {
                self.eaten_down.remove(i);
                true
            }
            None => false,
        }
    }

    /// The application terminated the composition (`OnCompositionTerminated`) or focus moved:
    /// forget local state. Returns commit text that was never applied, if any.
    pub fn reset(&mut self) -> Option<String> {
        self.drop_stale_pending();
        self.pending = None;
        self.eaten_down.clear();
        self.shown_preedit.clear();
        self.carry_commit.take()
    }

    /// A state was applied outside the key path (e.g. after a mode key from the tray).
    pub fn note_applied(&mut self, state: &CompositionState) {
        self.shown_preedit = state.preedit();
    }

    fn drop_stale_pending(&mut self) {
        if let Some(Pending {
            outcome: Outcome::Eat(state),
            ..
        }) = self.pending.take()
        {
            // The server already applied this key. Its preedit is superseded by the next full
            // state, but committed text must not be lost.
            self.shown_preedit = state.preedit();
            if let Some(c) = state.commit.filter(|c| !c.is_empty()) {
                self.carry_commit
                    .get_or_insert_with(String::new)
                    .push_str(&c);
            }
        }
    }

    fn evaluate(
        &mut self,
        engine: &mut impl Engine,
        gate: Gate,
        event: Option<KeyEvent>,
        now: Instant,
    ) -> Outcome {
        if gate.secure_mode {
            return Outcome::Pass(PassReason::SecureMode);
        }
        if gate.field.direct_input {
            return Outcome::Pass(PassReason::DirectField);
        }
        let Some(event) = event else {
            return Outcome::Pass(PassReason::Unmapped);
        };
        if !gate.open && !self.is_composing() && !is_mode_key(event.key) {
            return Outcome::Pass(PassReason::KeyboardClosed);
        }
        match engine.call(&Request::Key { event }, now) {
            Ok(Response::Composition { state }) if state.consumed => Outcome::Eat(state),
            Ok(Response::Composition { state }) => {
                // consumed=false means "nothing changed": a commit or a different preedit
                // cannot be shown without eating the key.
                if state.commit.as_deref().is_some_and(|c| !c.is_empty())
                    || state.preedit() != self.shown_preedit
                {
                    Outcome::Pass(PassReason::ContractViolation)
                } else {
                    Outcome::Pass(PassReason::NotConsumed)
                }
            }
            Ok(Response::Error { code, message }) => {
                Outcome::Pass(PassReason::ServerError(format!("{code:?}: {message}")))
            }
            Ok(other) => Outcome::Pass(PassReason::UnexpectedResponse(format!("{other:?}"))),
            Err(e) if self.is_composing() => Outcome::Finalize(e),
            Err(e) => Outcome::Pass(PassReason::Server(e)),
        }
    }
}

fn decision_of(o: &Outcome) -> TestDecision {
    TestDecision {
        eat: o.eats(),
        pass_reason: match o {
            Outcome::Pass(r) => Some(r.clone()),
            _ => None,
        },
    }
}

/// Whether `key` should be forwarded even when the keyboard is closed (for docs/tests).
pub fn forwarded_when_closed(key: Key) -> bool {
    is_mode_key(key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use kotoscope_core::InputSensitivity;
    use kotoscope_protocol::{InputMode, Modifiers, Segment};

    /// Scripted engine: records requests and answers from a queue.
    struct Script {
        calls: Vec<Request>,
        answers: Vec<Result<Response, IpcError>>,
    }

    impl Script {
        fn new(answers: Vec<Result<Response, IpcError>>) -> Self {
            Self {
                calls: vec![],
                answers,
            }
        }
    }

    impl Engine for Script {
        fn call(&mut self, req: &Request, _: Instant) -> Result<Response, IpcError> {
            self.calls.push(req.clone());
            assert!(!self.answers.is_empty(), "unexpected call {req:?}");
            self.answers.remove(0)
        }
    }

    fn normal() -> Gate {
        Gate {
            secure_mode: false,
            open: true,
            field: FieldPolicy {
                sensitivity: InputSensitivity::Normal,
                direct_input: false,
            },
        }
    }

    fn ev(c: char) -> Option<KeyEvent> {
        Some(KeyEvent {
            key: Key::Char(c),
            modifiers: Modifiers::default(),
        })
    }

    fn enter() -> Option<KeyEvent> {
        Some(KeyEvent {
            key: Key::Enter,
            modifiers: Modifiers::default(),
        })
    }

    fn preedit(text: &str) -> CompositionState {
        CompositionState {
            consumed: true,
            segments: vec![Segment {
                text: text.into(),
                reading: text.into(),
                focused: false,
                converted: false,
            }],
            cursor: text.chars().count() as u32,
            candidates: None,
            commit: None,
            mode: InputMode::Hiragana,
        }
    }

    fn composed(s: CompositionState) -> Result<Response, IpcError> {
        Ok(Response::Composition { state: s })
    }

    fn not_consumed() -> Result<Response, IpcError> {
        composed(CompositionState::default())
    }

    #[test]
    fn test_then_keydown_sends_the_key_once() {
        let mut e = Script::new(vec![composed(preedit("k"))]);
        let mut f = KeyFlow::new();
        let now = Instant::now();
        let t = f.test_key_down(&mut e, normal(), 0x4B, ev('k'), now);
        assert!(t.eat);
        // TSF may test the same key twice.
        assert!(f.test_key_down(&mut e, normal(), 0x4B, ev('k'), now).eat);
        let d = f.key_down(&mut e, normal(), 0x4B, ev('k'), now);
        assert!(d.eat);
        assert_eq!(d.apply.unwrap().preedit(), "k");
        assert_eq!(e.calls.len(), 1);
        assert!(f.is_composing());
        assert!(f.test_key_up(0x4B));
        assert!(f.key_up(0x4B));
        assert!(!f.key_up(0x4B));
    }

    #[test]
    fn keydown_without_test_still_works() {
        let mut e = Script::new(vec![composed(preedit("a"))]);
        let mut f = KeyFlow::new();
        let d = f.key_down(&mut e, normal(), 0x41, ev('a'), Instant::now());
        assert!(d.eat);
        assert_eq!(e.calls.len(), 1);
    }

    #[test]
    fn not_consumed_passes_to_the_app() {
        let mut e = Script::new(vec![not_consumed()]);
        let mut f = KeyFlow::new();
        let t = f.test_key_down(&mut e, normal(), 0x41, ev('a'), Instant::now());
        assert!(!t.eat);
        assert_eq!(t.pass_reason, Some(PassReason::NotConsumed));
        assert!(!f.test_key_up(0x41));
    }

    #[test]
    fn server_down_passes_keys_and_typing_continues() {
        let mut e = Script::new(vec![Err(IpcError::NotRunning), Err(IpcError::NotRunning)]);
        let mut f = KeyFlow::new();
        let now = Instant::now();
        for (vk, c) in [(0x41, 'a'), (0x42, 'b')] {
            let t = f.test_key_down(&mut e, normal(), vk, ev(c), now);
            assert!(!t.eat);
            assert_eq!(
                t.pass_reason,
                Some(PassReason::Server(IpcError::NotRunning))
            );
        }
    }

    #[test]
    fn server_lost_while_composing_finalizes_once_then_passes() {
        let mut e = Script::new(vec![
            composed(preedit("k")),
            Err(IpcError::Timeout),
            Err(IpcError::Unavailable {
                retry_in: std::time::Duration::from_millis(100),
            }),
        ]);
        let mut f = KeyFlow::new();
        let now = Instant::now();
        assert!(f.key_down(&mut e, normal(), 0x4B, ev('k'), now).eat);
        let t = f.test_key_down(&mut e, normal(), 0x41, ev('a'), now);
        assert!(t.eat, "eaten to finalize the orphaned composition");
        let d = f.key_down(&mut e, normal(), 0x41, ev('a'), now);
        assert!(d.finalize);
        assert_eq!(d.error, Some(IpcError::Timeout));
        assert!(!f.is_composing());
        let t = f.test_key_down(&mut e, normal(), 0x42, ev('b'), now);
        assert!(!t.eat);
    }

    #[test]
    fn password_fields_and_secure_mode_never_reach_the_server() {
        let mut e = Script::new(vec![]);
        let mut f = KeyFlow::new();
        let now = Instant::now();
        let pw = Gate {
            field: crate::field::classify_scopes(Some(&[crate::field::IS_PASSWORD])),
            ..normal()
        };
        assert_eq!(
            f.test_key_down(&mut e, pw, 0x41, ev('a'), now).pass_reason,
            Some(PassReason::DirectField)
        );
        let secure = Gate {
            secure_mode: true,
            ..normal()
        };
        assert_eq!(
            f.key_down(&mut e, secure, 0x42, ev('b'), now).pass_reason,
            Some(PassReason::SecureMode)
        );
        assert!(e.calls.is_empty());
    }

    #[test]
    fn closed_keyboard_only_forwards_mode_keys() {
        let mut e = Script::new(vec![composed(CompositionState {
            consumed: true,
            mode: InputMode::Hiragana,
            ..Default::default()
        })]);
        let mut f = KeyFlow::new();
        let closed = Gate {
            open: false,
            ..normal()
        };
        let now = Instant::now();
        assert_eq!(
            f.test_key_down(&mut e, closed, 0x41, ev('a'), now)
                .pass_reason,
            Some(PassReason::KeyboardClosed)
        );
        let toggle = Some(KeyEvent {
            key: Key::ToggleInputMode,
            modifiers: Modifiers::default(),
        });
        let d = f.key_down(&mut e, closed, 0x19, toggle, now);
        assert!(d.eat);
        assert_eq!(d.apply.unwrap().mode, InputMode::Hiragana);
        assert_eq!(e.calls.len(), 1);
    }

    #[test]
    fn unmapped_keys_pass_without_a_call() {
        let mut e = Script::new(vec![]);
        let mut f = KeyFlow::new();
        assert_eq!(
            f.test_key_down(&mut e, normal(), 0x10, None, Instant::now())
                .pass_reason,
            Some(PassReason::Unmapped)
        );
    }

    #[test]
    fn server_error_response_is_reported_and_key_passes() {
        let mut e = Script::new(vec![Ok(Response::Error {
            code: kotoscope_core::ErrorCode::Internal,
            message: "x".into(),
        })]);
        let mut f = KeyFlow::new();
        let t = f.test_key_down(&mut e, normal(), 0x41, ev('a'), Instant::now());
        assert!(!t.eat);
        assert!(matches!(t.pass_reason, Some(PassReason::ServerError(_))));
    }

    #[test]
    fn not_consumed_with_commit_is_a_contract_violation() {
        let mut e = Script::new(vec![composed(CompositionState {
            consumed: false,
            commit: Some("x".into()),
            ..Default::default()
        })]);
        let mut f = KeyFlow::new();
        assert_eq!(
            f.test_key_down(&mut e, normal(), 0x41, ev('a'), Instant::now())
                .pass_reason,
            Some(PassReason::ContractViolation)
        );
    }

    #[test]
    fn stale_pending_commit_is_carried_to_the_next_applied_state() {
        let mut committed = preedit("");
        committed.segments.clear();
        committed.commit = Some("確定".into());
        let mut e = Script::new(vec![composed(committed), composed(preedit("a"))]);
        let mut f = KeyFlow::new();
        let now = Instant::now();
        // OnTestKeyDown for Enter, but OnKeyDown never arrives.
        assert!(f.test_key_down(&mut e, normal(), 0x0D, enter(), now).eat);
        let d = f.key_down(&mut e, normal(), 0x41, ev('a'), now);
        let s = d.apply.unwrap();
        assert_eq!(s.commit.as_deref(), Some("確定"));
        assert_eq!(s.preedit(), "a");
    }

    #[test]
    fn reset_returns_unapplied_commit() {
        let mut committed = preedit("");
        committed.segments.clear();
        committed.commit = Some("x".into());
        let mut e = Script::new(vec![composed(committed)]);
        let mut f = KeyFlow::new();
        assert!(
            f.test_key_down(&mut e, normal(), 0x0D, enter(), Instant::now())
                .eat
        );
        assert_eq!(f.reset().as_deref(), Some("x"));
        assert!(!f.is_composing());
    }

    #[test]
    fn passed_keys_are_not_cached_for_the_next_press() {
        // 'a' passes while closed; the user opens the keyboard from the tray (no key event);
        // the next 'a' must be evaluated again, not answered from the old decision.
        let mut e = Script::new(vec![composed(preedit("あ"))]);
        let mut f = KeyFlow::new();
        let now = Instant::now();
        let closed = Gate {
            open: false,
            ..normal()
        };
        assert!(!f.test_key_down(&mut e, closed, 0x41, ev('a'), now).eat);
        assert!(f.test_key_down(&mut e, normal(), 0x41, ev('a'), now).eat);
        assert_eq!(e.calls.len(), 1);
    }

    #[test]
    fn mode_keys_forwarded_when_closed() {
        assert!(forwarded_when_closed(Key::Kana));
        assert!(!forwarded_when_closed(Key::Char('a')));
    }
}
