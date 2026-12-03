//! Per-connection request loop, independent of the OS transport.
//!
//! Protocol rules enforced here (the handler never sees a violating request):
//! - The first request must be `Hello` with exactly [`PROTOCOL_VERSION`]; otherwise an error
//!   response is sent and the connection is closed.
//! - A frame larger than [`MAX_FRAME_BYTES`] or a payload that is not a valid request is answered
//!   with an error response, then the connection is closed (the stream cannot be trusted).
//! - End of stream between frames is a normal close; inside a frame it is an error.
//!
//! Privacy: nothing derived from request payloads (keys, readings, surfaces, parser messages that
//! quote input) is put into [`ServeError`], so its `Display` output is safe for the lifecycle log.

use std::fmt;
use std::io::{self, Read, Write};

use kotoscope_core::ErrorCode;
use kotoscope_protocol::{
    encode_frame, from_json, FrameDecoder, FrameError, Request, Response, MAX_FRAME_BYTES,
    PROTOCOL_VERSION,
};

use crate::handler::RequestHandler;

/// Read buffer size for one `read` call.
const READ_CHUNK: usize = 8 * 1024;

/// Why the server closed a connection on its own initiative.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Rejection {
    /// The first request was not `Hello`.
    NotHello,
    /// `Hello` carried a different protocol version.
    VersionMismatch { client: u32 },
    /// A frame header announced more than [`MAX_FRAME_BYTES`].
    FrameTooLarge(usize),
    /// The payload was not UTF-8 JSON of a known request. Details are deliberately dropped:
    /// parser messages can quote the input.
    Malformed,
}

impl fmt::Display for Rejection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Rejection::NotHello => f.write_str("the first request must be hello"),
            Rejection::VersionMismatch { client } => write!(
                f,
                "protocol version {client} is not supported (server speaks {PROTOCOL_VERSION})"
            ),
            Rejection::FrameTooLarge(n) => {
                write!(
                    f,
                    "frame of {n} bytes exceeds the limit of {MAX_FRAME_BYTES}"
                )
            }
            Rejection::Malformed => f.write_str("malformed request"),
        }
    }
}

impl Rejection {
    fn error_response(&self) -> Response {
        let code = match self {
            Rejection::NotHello | Rejection::Malformed => ErrorCode::InvalidInput,
            Rejection::VersionMismatch { .. } => ErrorCode::Unsupported,
            Rejection::FrameTooLarge(_) => ErrorCode::LimitExceeded,
        };
        Response::Error {
            code,
            message: self.to_string(),
        }
    }
}

/// A connection that ended abnormally.
#[derive(Debug)]
pub enum ServeError {
    /// Reading from or writing to the stream failed.
    Io(io::Error),
    /// The peer closed the stream in the middle of a frame.
    Truncated { pending_bytes: usize },
    /// The server rejected the peer (an error response was sent first, unless `reply_error`
    /// says why it could not be delivered).
    Rejected {
        reason: Rejection,
        reply_error: Option<io::Error>,
    },
}

impl fmt::Display for ServeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ServeError::Io(e) => write!(f, "connection I/O failed: {e}"),
            ServeError::Truncated { pending_bytes } => write!(
                f,
                "peer closed the connection inside a frame ({pending_bytes} bytes pending)"
            ),
            ServeError::Rejected {
                reason,
                reply_error: None,
            } => write!(f, "connection rejected: {reason}"),
            ServeError::Rejected {
                reason,
                reply_error: Some(e),
            } => write!(
                f,
                "connection rejected: {reason} (error reply not delivered: {e})"
            ),
        }
    }
}

impl std::error::Error for ServeError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            ServeError::Io(e) => Some(e),
            ServeError::Rejected {
                reply_error: Some(e),
                ..
            } => Some(e),
            _ => None,
        }
    }
}

/// Counters of a connection that ended normally (no request content).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ConnectionSummary {
    /// Requests answered, including `Hello`.
    pub requests: u64,
}

/// Serve one connection until the peer closes it.
///
/// Returns `Ok` when the peer closed the stream between frames, and `Err` for every other end
/// of the connection; the caller decides how to report it.
pub fn serve_connection<S, H>(
    stream: &mut S,
    handler: &mut H,
) -> Result<ConnectionSummary, ServeError>
where
    S: Read + Write,
    H: RequestHandler + ?Sized,
{
    let mut decoder = FrameDecoder::new();
    // Bytes pushed into the decoder that are not yet part of a returned frame.
    let mut pending = 0usize;
    let mut handshaken = false;
    let mut summary = ConnectionSummary::default();
    let mut buf = vec![0u8; READ_CHUNK];

    loop {
        // Answer every complete frame already buffered.
        loop {
            let payload = match decoder.next_frame() {
                Ok(Some(p)) => p,
                Ok(None) => break,
                Err(FrameError::TooLarge(n)) => {
                    return Err(reject(stream, Rejection::FrameTooLarge(n)))
                }
                Err(FrameError::Malformed(_)) => return Err(reject(stream, Rejection::Malformed)),
            };
            pending -= 4 + payload.len();
            let Some(req) = parse_request(&payload) else {
                return Err(reject(stream, Rejection::Malformed));
            };

            let response = match (&req, handshaken) {
                (
                    Request::Hello {
                        protocol_version, ..
                    },
                    false,
                ) => {
                    if *protocol_version != PROTOCOL_VERSION {
                        return Err(reject(
                            stream,
                            Rejection::VersionMismatch {
                                client: *protocol_version,
                            },
                        ));
                    }
                    handshaken = true;
                    handler.handle(req)
                }
                (_, false) => return Err(reject(stream, Rejection::NotHello)),
                (Request::Hello { .. }, true) => Response::Error {
                    code: ErrorCode::InvalidInput,
                    message: "duplicate hello on an established connection".to_owned(),
                },
                (_, true) => handler.handle(req),
            };
            send(stream, &response).map_err(ServeError::Io)?;
            summary.requests += 1;
        }

        let n = match stream.read(&mut buf) {
            Ok(n) => n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(ServeError::Io(e)),
        };
        if n == 0 {
            return if pending == 0 {
                Ok(summary)
            } else {
                Err(ServeError::Truncated {
                    pending_bytes: pending,
                })
            };
        }
        decoder.push(&buf[..n]);
        pending += n;
    }
}

fn parse_request(payload: &[u8]) -> Option<Request> {
    let text = std::str::from_utf8(payload).ok()?;
    from_json::<Request>(text).ok()
}

/// Encode and write one response. A response that cannot be framed (e.g. larger than
/// [`MAX_FRAME_BYTES`]) is replaced by an error response so the client stays in sync and learns
/// about the failure.
fn send<S: Write>(stream: &mut S, response: &Response) -> io::Result<()> {
    let frame = match encode_frame(response) {
        Ok(f) => f,
        Err(e) => {
            let code = match e {
                FrameError::TooLarge(_) => ErrorCode::LimitExceeded,
                FrameError::Malformed(_) => ErrorCode::Internal,
            };
            let fallback = Response::Error {
                code,
                message: format!("response could not be encoded: {e}"),
            };
            encode_frame(&fallback).map_err(|e| io::Error::other(e.to_string()))?
        }
    };
    stream.write_all(&frame)?;
    stream.flush()
}

/// Send the error response for `reason` and build the matching [`ServeError`].
fn reject<S: Write>(stream: &mut S, reason: Rejection) -> ServeError {
    let reply_error = send(stream, &reason.error_response()).err();
    ServeError::Rejected {
        reason,
        reply_error,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kotoscope_core::InputSensitivity;
    use kotoscope_protocol::{CompositionState, Key, KeyEvent, Modifiers};
    use std::collections::VecDeque;

    /// In-memory stream: reads come from scripted chunks (then EOF), writes are collected.
    #[derive(Default)]
    struct MemStream {
        input: VecDeque<io::Result<Vec<u8>>>,
        output: Vec<u8>,
        fail_writes: bool,
    }

    impl MemStream {
        fn with_bytes(bytes: Vec<u8>, chunk: usize) -> Self {
            Self {
                input: bytes.chunks(chunk).map(|c| Ok(c.to_vec())).collect(),
                ..Default::default()
            }
        }

        fn responses(&self) -> Vec<Response> {
            let mut d = FrameDecoder::new();
            d.push(&self.output);
            let mut out = Vec::new();
            while let Some(r) = d.next_message::<Response>().unwrap() {
                out.push(r);
            }
            out
        }
    }

    impl Read for MemStream {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            match self.input.pop_front() {
                None => Ok(0),
                Some(Err(e)) => Err(e),
                Some(Ok(mut chunk)) => {
                    let n = chunk.len().min(buf.len());
                    buf[..n].copy_from_slice(&chunk[..n]);
                    if n < chunk.len() {
                        self.input.push_front(Ok(chunk.split_off(n)));
                    }
                    Ok(n)
                }
            }
        }
    }

    impl Write for MemStream {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            if self.fail_writes {
                return Err(io::Error::new(io::ErrorKind::BrokenPipe, "pipe closed"));
            }
            self.output.extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    /// Records requests and answers Hello / everything else with Ok (or a scripted response).
    #[derive(Default)]
    struct Recorder {
        seen: Vec<Request>,
        next: Option<Response>,
    }

    impl RequestHandler for Recorder {
        fn handle(&mut self, req: Request) -> Response {
            self.seen.push(req.clone());
            if let Some(r) = self.next.take() {
                return r;
            }
            match req {
                Request::Hello { .. } => Response::Hello {
                    server: "recorder".into(),
                    protocol_version: PROTOCOL_VERSION,
                },
                _ => Response::Ok,
            }
        }
    }

    fn hello() -> Request {
        Request::Hello {
            client: "test".into(),
            protocol_version: PROTOCOL_VERSION,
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

    fn frames(reqs: &[Request]) -> Vec<u8> {
        reqs.iter().flat_map(|r| encode_frame(r).unwrap()).collect()
    }

    fn error_code(r: &Response) -> ErrorCode {
        match r {
            Response::Error { code, .. } => *code,
            other => panic!("expected error, got {other:?}"),
        }
    }

    #[test]
    fn hello_then_requests_then_eof() {
        let reqs = [hello(), Request::Status, key('a')];
        let mut s = MemStream::with_bytes(frames(&reqs), usize::MAX);
        let mut h = Recorder::default();
        let summary = serve_connection(&mut s, &mut h).unwrap();
        assert_eq!(summary, ConnectionSummary { requests: 3 });
        assert_eq!(h.seen, reqs);
        assert_eq!(s.responses().len(), 3);
        assert!(matches!(s.responses()[0], Response::Hello { .. }));
    }

    #[test]
    fn byte_by_byte_delivery_is_reassembled() {
        let reqs = [hello(), key('k'), key('a'), Request::Reset];
        let mut s = MemStream::with_bytes(frames(&reqs), 1);
        let mut h = Recorder::default();
        assert_eq!(serve_connection(&mut s, &mut h).unwrap().requests, 4);
        assert_eq!(h.seen, reqs);
        assert_eq!(s.responses().len(), 4);
    }

    #[test]
    fn frames_split_across_odd_chunks_are_reassembled() {
        let reqs = [hello(), key('x'), Request::Status, key('y')];
        let mut s = MemStream::with_bytes(frames(&reqs), 7);
        let mut h = Recorder::default();
        assert_eq!(serve_connection(&mut s, &mut h).unwrap().requests, 4);
        assert_eq!(h.seen, reqs);
    }

    #[test]
    fn eof_before_any_request_is_a_normal_close() {
        let mut s = MemStream::default();
        let mut h = Recorder::default();
        assert_eq!(serve_connection(&mut s, &mut h).unwrap().requests, 0);
        assert!(s.output.is_empty());
    }

    #[test]
    fn request_before_hello_is_rejected_and_handler_not_called() {
        let mut s = MemStream::with_bytes(frames(&[Request::Status, hello()]), usize::MAX);
        let mut h = Recorder::default();
        let e = serve_connection(&mut s, &mut h).unwrap_err();
        assert!(matches!(
            e,
            ServeError::Rejected {
                reason: Rejection::NotHello,
                reply_error: None
            }
        ));
        assert!(h.seen.is_empty());
        let resp = s.responses();
        assert_eq!(resp.len(), 1, "connection closed after the error");
        assert_eq!(error_code(&resp[0]), ErrorCode::InvalidInput);
    }

    #[test]
    fn protocol_version_mismatch_is_rejected() {
        let bad = Request::Hello {
            client: "future".into(),
            protocol_version: PROTOCOL_VERSION + 1,
        };
        let mut s = MemStream::with_bytes(frames(&[bad, Request::Status]), usize::MAX);
        let mut h = Recorder::default();
        let e = serve_connection(&mut s, &mut h).unwrap_err();
        assert!(matches!(
            e,
            ServeError::Rejected {
                reason: Rejection::VersionMismatch { client },
                ..
            } if client == PROTOCOL_VERSION + 1
        ));
        assert!(h.seen.is_empty());
        let resp = s.responses();
        assert_eq!(resp.len(), 1);
        assert_eq!(error_code(&resp[0]), ErrorCode::Unsupported);
    }

    #[test]
    fn oversized_frame_is_rejected_without_buffering_it() {
        let mut bytes = frames(&[hello()]);
        bytes.extend_from_slice(&((MAX_FRAME_BYTES as u32) + 1).to_le_bytes());
        let mut s = MemStream::with_bytes(bytes, usize::MAX);
        let mut h = Recorder::default();
        let e = serve_connection(&mut s, &mut h).unwrap_err();
        assert!(matches!(
            e,
            ServeError::Rejected {
                reason: Rejection::FrameTooLarge(n),
                ..
            } if n == MAX_FRAME_BYTES + 1
        ));
        let resp = s.responses();
        assert_eq!(resp.len(), 2);
        assert_eq!(error_code(&resp[1]), ErrorCode::LimitExceeded);
    }

    #[test]
    fn malformed_payload_is_rejected_without_leaking_its_content() {
        let payload = br#"{"type":"commit","reading":"himitsu-no-pasuwado","surface":42}"#;
        let mut bytes = frames(&[hello()]);
        bytes.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        bytes.extend_from_slice(payload);
        let mut s = MemStream::with_bytes(bytes, usize::MAX);
        let mut h = Recorder::default();
        let e = serve_connection(&mut s, &mut h).unwrap_err();
        assert!(matches!(
            e,
            ServeError::Rejected {
                reason: Rejection::Malformed,
                ..
            }
        ));
        assert!(!e.to_string().contains("himitsu"), "{e}");
        let resp = s.responses();
        assert_eq!(resp.len(), 2);
        assert_eq!(error_code(&resp[1]), ErrorCode::InvalidInput);
        if let Response::Error { message, .. } = &resp[1] {
            assert!(!message.contains("himitsu"), "{message}");
        }
    }

    #[test]
    fn invalid_utf8_payload_is_rejected() {
        let mut bytes = frames(&[hello()]);
        bytes.extend_from_slice(&2u32.to_le_bytes());
        bytes.extend_from_slice(&[0xff, 0xfe]);
        let mut s = MemStream::with_bytes(bytes, usize::MAX);
        let e = serve_connection(&mut s, &mut Recorder::default()).unwrap_err();
        assert!(matches!(
            e,
            ServeError::Rejected {
                reason: Rejection::Malformed,
                ..
            }
        ));
    }

    #[test]
    fn eof_inside_a_frame_is_an_error() {
        let mut bytes = frames(&[hello(), key('a')]);
        bytes.truncate(bytes.len() - 3);
        let mut s = MemStream::with_bytes(bytes, usize::MAX);
        let mut h = Recorder::default();
        let e = serve_connection(&mut s, &mut h).unwrap_err();
        assert!(matches!(e, ServeError::Truncated { pending_bytes } if pending_bytes > 0));
        assert_eq!(h.seen.len(), 1);
    }

    #[test]
    fn eof_inside_a_frame_header_is_an_error() {
        let mut bytes = frames(&[hello()]);
        bytes.extend_from_slice(&[1, 0]);
        let mut s = MemStream::with_bytes(bytes, usize::MAX);
        let e = serve_connection(&mut s, &mut Recorder::default()).unwrap_err();
        assert!(matches!(e, ServeError::Truncated { pending_bytes: 2 }));
    }

    #[test]
    fn read_errors_are_returned() {
        let mut s = MemStream::with_bytes(frames(&[hello()]), usize::MAX);
        s.input
            .push_back(Err(io::Error::new(io::ErrorKind::ConnectionReset, "reset")));
        let e = serve_connection(&mut s, &mut Recorder::default()).unwrap_err();
        assert!(matches!(e, ServeError::Io(ref io) if io.kind() == io::ErrorKind::ConnectionReset));
    }

    #[test]
    fn interrupted_reads_are_retried() {
        let mut s = MemStream::default();
        s.input
            .push_back(Err(io::Error::new(io::ErrorKind::Interrupted, "signal")));
        s.input.push_back(Ok(frames(&[hello()])));
        let summary = serve_connection(&mut s, &mut Recorder::default()).unwrap();
        assert_eq!(summary.requests, 1);
    }

    #[test]
    fn write_errors_are_returned() {
        let mut s = MemStream::with_bytes(frames(&[hello()]), usize::MAX);
        s.fail_writes = true;
        let e = serve_connection(&mut s, &mut Recorder::default()).unwrap_err();
        assert!(matches!(e, ServeError::Io(ref io) if io.kind() == io::ErrorKind::BrokenPipe));
    }

    #[test]
    fn undeliverable_rejection_reports_both_errors() {
        let mut s = MemStream::with_bytes(frames(&[Request::Status]), usize::MAX);
        s.fail_writes = true;
        let e = serve_connection(&mut s, &mut Recorder::default()).unwrap_err();
        assert!(matches!(
            e,
            ServeError::Rejected {
                reason: Rejection::NotHello,
                reply_error: Some(_)
            }
        ));
        assert!(e.to_string().contains("not delivered"));
    }

    #[test]
    fn duplicate_hello_is_answered_with_error_and_connection_continues() {
        let reqs = [hello(), hello(), Request::Status];
        let mut s = MemStream::with_bytes(frames(&reqs), usize::MAX);
        let mut h = Recorder::default();
        let summary = serve_connection(&mut s, &mut h).unwrap();
        assert_eq!(summary.requests, 3);
        assert_eq!(h.seen, [hello(), Request::Status]);
        let resp = s.responses();
        assert_eq!(error_code(&resp[1]), ErrorCode::InvalidInput);
        assert_eq!(resp[2], Response::Ok);
    }

    #[test]
    fn unencodable_response_becomes_an_error_response() {
        let huge = "x".repeat(MAX_FRAME_BYTES + 1);
        let reqs = [hello(), key('a'), Request::Status];
        let mut s = MemStream::with_bytes(frames(&reqs), usize::MAX);
        let mut h = Recorder::default();
        // Answer Hello normally, then return an oversized response for the key.
        struct Huge(Recorder, Option<Response>);
        impl RequestHandler for Huge {
            fn handle(&mut self, req: Request) -> Response {
                let is_key = matches!(req, Request::Key { .. });
                let r = self.0.handle(req);
                if is_key {
                    self.1.take().unwrap_or(r)
                } else {
                    r
                }
            }
        }
        h.next = None;
        let mut huge_handler = Huge(
            h,
            Some(Response::Composition {
                state: CompositionState {
                    commit: Some(huge),
                    ..Default::default()
                },
            }),
        );
        let summary = serve_connection(&mut s, &mut huge_handler).unwrap();
        assert_eq!(summary.requests, 3);
        let resp = s.responses();
        assert_eq!(resp.len(), 3);
        assert_eq!(error_code(&resp[1]), ErrorCode::LimitExceeded);
        assert_eq!(resp[2], Response::Ok);
    }

    #[test]
    fn handler_sees_context_after_handshake() {
        let ctx = Request::SetContext {
            app: Some("code.exe".into()),
            sensitivity: InputSensitivity::Normal,
            path_hint: None,
        };
        let reqs = [hello(), ctx.clone()];
        let mut s = MemStream::with_bytes(frames(&reqs), 5);
        let mut h = Recorder::default();
        serve_connection(&mut s, &mut h).unwrap();
        assert_eq!(h.seen[1], ctx);
    }
}
