//! Wire protocol between KotoScope IME front-ends and the engine.
//!
//! The same message types travel over two transports:
//! - **macOS**: the InputMethodKit app links the Rust engine statically and calls the C ABI
//!   (`kotoscope-ffi`) with JSON-encoded [`Request`]s, receiving JSON [`Response`]s.
//! - **Windows**: the TSF text input processor (loaded into every app process) talks to
//!   `kotoscope-server.exe` over a per-user named pipe using length-prefixed JSON frames
//!   ([`encode_frame`] / [`FrameDecoder`]).
//!
//! Keep this crate dependency-light: it is linked into the TSF DLL.

use kotoscope_core::{ErrorCode, InputSensitivity};
use serde::{Deserialize, Serialize};

/// Bump on any incompatible change. Peers must reject mismatching major versions.
pub const PROTOCOL_VERSION: u32 = 1;
/// Upper bound for one frame payload (bytes). Larger frames are rejected (DoS guard).
pub const MAX_FRAME_BYTES: usize = 1024 * 1024;

/// How a reading is matched against the dictionary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LookupMode {
    Exact,
    Prefix,
}

/// Input mode of the IME.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InputMode {
    /// Japanese (romaji → hiragana composition, conversion enabled).
    #[default]
    Hiragana,
    /// Full-width katakana composition.
    Katakana,
    /// Direct input (IME passes keys through).
    Direct,
}

/// Logical key, already mapped from platform virtual keys by the front-end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "key", content = "value", rename_all = "snake_case")]
pub enum Key {
    /// A printable character as produced by the keyboard layout (e.g. 'k', 'A', '-', '1').
    Char(char),
    Backspace,
    Delete,
    Enter,
    Space,
    Escape,
    Tab,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    PageUp,
    PageDown,
    /// F6..F10 conversions (hiragana / katakana / half-width / full-width alnum / half alnum).
    F6,
    F7,
    F8,
    F9,
    F10,
    /// Hankaku/Zenkaku or Ctrl+Space style toggle.
    ToggleInputMode,
    /// JIS "英数" key (macOS) / IME off.
    Eisu,
    /// JIS "かな" key (macOS) / IME on.
    Kana,
}

/// Modifier state for a key event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Modifiers {
    #[serde(default)]
    pub shift: bool,
    #[serde(default)]
    pub ctrl: bool,
    #[serde(default)]
    pub alt: bool,
    /// Command (macOS) / Windows key.
    #[serde(default)]
    pub meta: bool,
}

/// A key press.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyEvent {
    #[serde(flatten)]
    pub key: Key,
    #[serde(default)]
    pub modifiers: Modifiers,
}

/// One candidate shown to the user.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CandidateDto {
    pub surface: String,
    pub reading: String,
    /// Short annotation shown next to the candidate (e.g. "project", "user").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub annotation: Option<String>,
    /// Layer the candidate came from, e.g. "project:kotoscope", "global", "engine".
    pub source: String,
    pub score: f32,
}

/// A segment (文節) of the preedit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Segment {
    /// Text currently displayed for this segment (reading or converted surface).
    pub text: String,
    /// Kana reading of the segment.
    pub reading: String,
    /// Whether this segment has focus (shown with the "target converted" attribute).
    pub focused: bool,
    /// Whether the segment is converted (vs raw kana input).
    pub converted: bool,
}

/// Candidate window state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CandidateWindow {
    pub items: Vec<CandidateDto>,
    pub selected: u32,
}

/// Result of processing a key event on the engine side.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct CompositionState {
    /// `false` = the front-end must pass the key to the application unchanged.
    pub consumed: bool,
    /// Segments of the preedit (empty = no composition).
    pub segments: Vec<Segment>,
    /// Caret position within the preedit, in Unicode scalar values.
    pub cursor: u32,
    /// Candidate window to show, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub candidates: Option<CandidateWindow>,
    /// Text to commit (insert) into the application before showing the new preedit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    pub mode: InputMode,
}

impl CompositionState {
    /// Concatenated preedit text.
    pub fn preedit(&self) -> String {
        self.segments.iter().map(|s| s.text.as_str()).collect()
    }
}

/// Requests from a front-end to the engine.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Request {
    /// Handshake. Must be the first request on a connection.
    Hello {
        client: String,
        protocol_version: u32,
    },
    /// The focused application / field changed.
    SetContext {
        /// macOS bundle id or lowercased Windows exe name.
        app: Option<String>,
        sensitivity: InputSensitivity,
        /// Optional working-directory hint (from integrations); never inferred from window titles.
        #[serde(default)]
        path_hint: Option<String>,
    },
    /// Dictionary lookup for candidate injection (used by the macOS front-end, which composes
    /// with its own kana-kanji engine and merges KotoScope candidates).
    Lookup {
        reading: String,
        mode: LookupMode,
        limit: u32,
    },
    /// The user committed `surface` for `reading` (learning, if the context allows it).
    Commit { reading: String, surface: String },
    /// Engine-side composition (used by the Windows front-end).
    Key { event: KeyEvent },
    /// Cancel any composition.
    Reset,
    /// Reload dictionaries if they changed on disk.
    Reload,
    /// Engine status (active project, layers, sizes).
    Status,
    // ---- Added after protocol version 1 was first published. Additive only: older engines
    // answer these with `Response::Error` (unknown request), older clients never send them.
    /// Engine-side composition: switch the input mode directly (e.g. from a language-bar
    /// button). Answered with `Response::Composition`; switching to `Direct` commits.
    SetMode { mode: InputMode },
    /// Engine-side composition: select candidate `index` (0-based, in the shown candidate
    /// window) of the focused segment, e.g. a mouse click. Answered with
    /// `Response::Composition`; `consumed == false` when no candidate window is shown.
    SelectCandidate { index: u32 },
    /// Engine-side composition settings. Omitted fields are left unchanged.
    SetConfig {
        /// Show the first conversion candidate in the preedit while typing.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        live_conversion: Option<bool>,
    },
    /// Engine-side composition: commit what is shown (focus moved away, the application
    /// requested completion). Answered with `Response::Composition`.
    CommitComposition,
}

/// Responses from the engine.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Response {
    Hello {
        server: String,
        protocol_version: u32,
    },
    Ok,
    Candidates {
        candidates: Vec<CandidateDto>,
    },
    Composition {
        state: CompositionState,
    },
    Status {
        project: Option<String>,
        layers: Vec<String>,
        entries: u64,
        index_version: u64,
        /// Whether learning / context capture is currently allowed.
        learning_allowed: bool,
        /// Whether engine-side composition (`Key` requests) can convert general Japanese
        /// text to kanji. `Some(false)`: only KotoScope dictionary words, kana and
        /// alphanumeric forms (ADR-0007, no general kana-kanji engine yet). `None`: not
        /// reported (older engines; the field is omitted from JSON).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        general_conversion: Option<bool>,
    },
    Error {
        code: ErrorCode,
        message: String,
    },
}

/// Errors produced while framing / parsing messages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FrameError {
    TooLarge(usize),
    Malformed(String),
}

impl std::fmt::Display for FrameError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FrameError::TooLarge(n) => write!(f, "frame of {n} bytes exceeds {MAX_FRAME_BYTES}"),
            FrameError::Malformed(m) => write!(f, "malformed message: {m}"),
        }
    }
}
impl std::error::Error for FrameError {}

/// Serialize a message as JSON.
pub fn to_json<T: Serialize>(msg: &T) -> Result<String, FrameError> {
    serde_json::to_string(msg).map_err(|e| FrameError::Malformed(e.to_string()))
}

/// Parse a JSON message.
pub fn from_json<'a, T: Deserialize<'a>>(s: &'a str) -> Result<T, FrameError> {
    if s.len() > MAX_FRAME_BYTES {
        return Err(FrameError::TooLarge(s.len()));
    }
    serde_json::from_str(s).map_err(|e| FrameError::Malformed(e.to_string()))
}

/// Encode a message as a frame: u32 little-endian payload length + JSON payload.
pub fn encode_frame<T: Serialize>(msg: &T) -> Result<Vec<u8>, FrameError> {
    let json = to_json(msg)?;
    if json.len() > MAX_FRAME_BYTES {
        return Err(FrameError::TooLarge(json.len()));
    }
    let mut out = Vec::with_capacity(4 + json.len());
    out.extend_from_slice(&(json.len() as u32).to_le_bytes());
    out.extend_from_slice(json.as_bytes());
    Ok(out)
}

/// Incremental frame decoder for stream transports (named pipes).
#[derive(Debug, Default)]
pub struct FrameDecoder {
    buf: Vec<u8>,
}

impl FrameDecoder {
    pub fn new() -> Self {
        Self::default()
    }

    /// Append received bytes.
    pub fn push(&mut self, bytes: &[u8]) {
        self.buf.extend_from_slice(bytes);
    }

    /// Pop the next complete frame payload, if any.
    pub fn next_frame(&mut self) -> Result<Option<Vec<u8>>, FrameError> {
        if self.buf.len() < 4 {
            return Ok(None);
        }
        let len = u32::from_le_bytes([self.buf[0], self.buf[1], self.buf[2], self.buf[3]]) as usize;
        if len > MAX_FRAME_BYTES {
            return Err(FrameError::TooLarge(len));
        }
        if self.buf.len() < 4 + len {
            return Ok(None);
        }
        let payload = self.buf[4..4 + len].to_vec();
        self.buf.drain(..4 + len);
        Ok(Some(payload))
    }

    /// Pop and parse the next complete message, if any.
    pub fn next_message<T: for<'de> Deserialize<'de>>(&mut self) -> Result<Option<T>, FrameError> {
        match self.next_frame()? {
            None => Ok(None),
            Some(p) => {
                let s =
                    std::str::from_utf8(&p).map_err(|e| FrameError::Malformed(e.to_string()))?;
                from_json(s).map(Some)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn request_json_shape_is_stable() {
        let r = Request::Lookup {
            reading: "くばねてす".into(),
            mode: LookupMode::Prefix,
            limit: 5,
        };
        assert_eq!(
            to_json(&r).unwrap(),
            r#"{"type":"lookup","reading":"くばねてす","mode":"prefix","limit":5}"#
        );
        let k = Request::Key {
            event: KeyEvent {
                key: Key::Char('k'),
                modifiers: Modifiers::default(),
            },
        };
        let j = to_json(&k).unwrap();
        assert_eq!(
            j,
            r#"{"type":"key","event":{"key":"char","value":"k","modifiers":{"shift":false,"ctrl":false,"alt":false,"meta":false}}}"#
        );
        assert_eq!(from_json::<Request>(&j).unwrap(), k);
        let e: Request = from_json(r#"{"type":"key","event":{"key":"enter"}}"#).unwrap();
        assert_eq!(
            e,
            Request::Key {
                event: KeyEvent {
                    key: Key::Enter,
                    modifiers: Modifiers::default()
                }
            }
        );
    }

    #[test]
    fn set_context_defaults() {
        let r: Request = from_json(
            r#"{"type":"set_context","app":"com.microsoft.VSCode","sensitivity":"normal"}"#,
        )
        .unwrap();
        assert_eq!(
            r,
            Request::SetContext {
                app: Some("com.microsoft.VSCode".into()),
                sensitivity: InputSensitivity::Normal,
                path_hint: None
            }
        );
    }

    #[test]
    fn error_response_roundtrip() {
        let r = Response::Error {
            code: ErrorCode::InvalidInput,
            message: "bad".into(),
        };
        let j = to_json(&r).unwrap();
        assert_eq!(
            j,
            r#"{"type":"error","code":"invalid_input","message":"bad"}"#
        );
        assert_eq!(from_json::<Response>(&j).unwrap(), r);
    }

    #[test]
    fn frames_roundtrip_in_pieces() {
        let msgs = vec![
            Request::Status,
            Request::Reset,
            Request::Commit {
                reading: "らぐ".into(),
                surface: "RAG".into(),
            },
        ];
        let mut bytes = Vec::new();
        for m in &msgs {
            bytes.extend(encode_frame(m).unwrap());
        }
        let mut dec = FrameDecoder::new();
        let mut out = Vec::new();
        for chunk in bytes.chunks(3) {
            dec.push(chunk);
            while let Some(m) = dec.next_message::<Request>().unwrap() {
                out.push(m);
            }
        }
        assert_eq!(out, msgs);
    }

    #[test]
    fn oversized_frame_is_rejected() {
        let mut dec = FrameDecoder::new();
        dec.push(&((MAX_FRAME_BYTES as u32) + 1).to_le_bytes());
        assert!(matches!(dec.next_frame(), Err(FrameError::TooLarge(_))));
    }

    #[test]
    fn preedit_concatenates_segments() {
        let s = CompositionState {
            consumed: true,
            segments: vec![
                Segment {
                    text: "PostgreSQL".into(),
                    reading: "ぽすとぐれす".into(),
                    focused: true,
                    converted: true,
                },
                Segment {
                    text: "を".into(),
                    reading: "を".into(),
                    focused: false,
                    converted: false,
                },
            ],
            ..Default::default()
        };
        assert_eq!(s.preedit(), "PostgreSQLを");
    }

    #[test]
    fn added_requests_have_stable_json_shapes() {
        let cases = [
            (
                Request::SetMode {
                    mode: InputMode::Direct,
                },
                r#"{"type":"set_mode","mode":"direct"}"#,
            ),
            (
                Request::SelectCandidate { index: 2 },
                r#"{"type":"select_candidate","index":2}"#,
            ),
            (
                Request::SetConfig {
                    live_conversion: Some(true),
                },
                r#"{"type":"set_config","live_conversion":true}"#,
            ),
            (
                Request::SetConfig {
                    live_conversion: None,
                },
                r#"{"type":"set_config"}"#,
            ),
            (
                Request::CommitComposition,
                r#"{"type":"commit_composition"}"#,
            ),
        ];
        for (req, json) in cases {
            assert_eq!(to_json(&req).unwrap(), json);
            assert_eq!(from_json::<Request>(json).unwrap(), req);
        }
        // Omitted optional settings mean "leave unchanged".
        assert_eq!(
            from_json::<Request>(r#"{"type":"set_config"}"#).unwrap(),
            Request::SetConfig {
                live_conversion: None
            }
        );
    }

    #[test]
    fn status_can_state_that_general_conversion_is_unavailable() {
        let status = Response::Status {
            project: None,
            layers: vec![],
            entries: 0,
            index_version: 0,
            learning_allowed: false,
            general_conversion: Some(false),
        };
        let json = to_json(&status).unwrap();
        assert_eq!(
            json,
            r#"{"type":"status","project":null,"layers":[],"entries":0,"index_version":0,"learning_allowed":false,"general_conversion":false}"#
        );
        assert_eq!(from_json::<Response>(&json).unwrap(), status);
    }

    #[test]
    fn existing_message_shapes_are_unchanged() {
        // Byte-for-byte JSON of messages that existed before the additions (Swift / TIP peers).
        let status = Response::Status {
            project: Some("alpha".into()),
            layers: vec!["user".into(), "global".into()],
            entries: 3,
            index_version: 1,
            learning_allowed: true,
            general_conversion: None,
        };
        let old_json = r#"{"type":"status","project":"alpha","layers":["user","global"],"entries":3,"index_version":1,"learning_allowed":true}"#;
        assert_eq!(to_json(&status).unwrap(), old_json);
        assert_eq!(from_json::<Response>(old_json).unwrap(), status);
        for (req, json) in [
            (Request::Status, r#"{"type":"status"}"#),
            (Request::Reset, r#"{"type":"reset"}"#),
            (Request::Reload, r#"{"type":"reload"}"#),
            (
                Request::Commit {
                    reading: "らぐ".into(),
                    surface: "RAG".into(),
                },
                r#"{"type":"commit","reading":"らぐ","surface":"RAG"}"#,
            ),
        ] {
            assert_eq!(to_json(&req).unwrap(), json);
        }
    }

    proptest! {
        #[test]
        fn decoder_never_panics(bytes in proptest::collection::vec(any::<u8>(), 0..64)) {
            let mut d = FrameDecoder::new();
            d.push(&bytes);
            let _ = d.next_message::<Request>();
        }
    }
}
