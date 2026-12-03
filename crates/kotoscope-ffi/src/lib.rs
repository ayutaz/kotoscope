//! C ABI of the KotoScope engine for the macOS InputMethodKit front-end.
//!
//! Contract (`platforms/macos/Sources/CKotoScope/include/kotoscope.h`): requests and
//! responses are `kotoscope-protocol` messages encoded as UTF-8 JSON.
//!
//! - `NULL` is returned only for invalid arguments (NULL pointers, a non UTF-8 data
//!   directory). Every other failure is an `{"type":"error",...}` response.
//! - If the engine cannot be opened (e.g. an invalid `config.toml`), `ks_engine_new` still
//!   returns a handle: it answers `hello` normally and every other request with the error
//!   that prevented opening, so the IME can show why KotoScope candidates are missing.
//! - Panics never cross the C boundary: they are caught and reported as `internal` errors.
//! - A handle may be used from several threads (calls are serialized by a mutex), but the
//!   macOS IME calls it from the main thread only.

use kotoscope_core::{ErrorCode, KotoError};
use kotoscope_engine::{Engine, EngineOptions, SERVER_NAME};
use kotoscope_protocol::{from_json, to_json, FrameError, Request, Response, PROTOCOL_VERSION};
use std::ffi::{c_char, CStr, CString};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;
use std::sync::{Mutex, PoisonError};

/// Opaque engine handle (`KsEngine` in `kotoscope.h`).
pub struct KsEngine {
    inner: Mutex<State>,
}

enum State {
    Ready(Box<Engine>),
    /// `Engine::open` failed; requests other than `hello` get this error.
    Failed(KotoError),
}

impl State {
    fn handle(&mut self, req: Request) -> Response {
        match self {
            State::Ready(engine) => engine.handle(req),
            State::Failed(err) => match req {
                Request::Hello {
                    protocol_version, ..
                } if protocol_version == PROTOCOL_VERSION => Response::Hello {
                    server: SERVER_NAME.to_string(),
                    protocol_version: PROTOCOL_VERSION,
                },
                Request::Hello {
                    protocol_version, ..
                } => error(
                    ErrorCode::Unsupported,
                    format!(
                        "protocol version {protocol_version} is not supported (engine speaks {PROTOCOL_VERSION})"
                    ),
                ),
                _ => error(
                    err.code,
                    format!("KotoScope engine failed to open: {}", err.message),
                ),
            },
        }
    }
}

fn error(code: ErrorCode, message: impl Into<String>) -> Response {
    Response::Error {
        code,
        message: message.into(),
    }
}

/// Last resort when a response cannot be serialized (cannot happen for protocol types).
const INTERNAL_ERROR_JSON: &CStr =
    c"{\"type\":\"error\",\"code\":\"internal\",\"message\":\"failed to encode the response\"}";

/// Encode a response as a heap C string owned by the caller (`ks_string_free`).
fn into_c_string(r: &Response) -> *mut c_char {
    match to_json(r).ok().and_then(|j| CString::new(j).ok()) {
        Some(c) => c.into_raw(),
        None => INTERNAL_ERROR_JSON.to_owned().into_raw(),
    }
}

/// Run `f`, turning a panic into an `internal` error response.
fn guarded(f: impl FnOnce() -> Response) -> Response {
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(r) => r,
        Err(payload) => {
            let what = payload
                .downcast_ref::<&str>()
                .map(|s| s.to_string())
                .or_else(|| payload.downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "unknown panic".to_string());
            error(
                ErrorCode::Internal,
                format!("KotoScope engine panicked: {what}"),
            )
        }
    }
}

/// Parse and answer one JSON request.
fn respond(engine: &KsEngine, request: &[u8]) -> Response {
    let text = match std::str::from_utf8(request) {
        Ok(t) => t,
        Err(e) => {
            return error(
                ErrorCode::InvalidInput,
                format!("request is not valid UTF-8: {e}"),
            )
        }
    };
    let req: Request = match from_json(text) {
        Ok(r) => r,
        Err(FrameError::TooLarge(n)) => {
            return error(
                ErrorCode::LimitExceeded,
                format!("request of {n} bytes is too large"),
            )
        }
        Err(FrameError::Malformed(m)) => {
            return error(ErrorCode::Parse, format!("malformed request: {m}"))
        }
    };
    // A poisoned mutex means an earlier call panicked; the engine has no invariant that a
    // panic in the middle of a request could break, so keep serving.
    let mut state = engine.inner.lock().unwrap_or_else(PoisonError::into_inner);
    state.handle(req)
}

/// Create an engine for the KotoScope data directory `data_dir` (UTF-8).
///
/// `NULL` selects the default directory (`KOTOSCOPE_HOME`, else the OS data directory,
/// the same as the `kotoscope` CLI). Returns `NULL` only if `data_dir` is not valid UTF-8.
///
/// # Safety
/// `data_dir` must be `NULL` or point to a NUL-terminated string that stays valid during
/// the call. The returned handle must be released with [`ks_engine_free`].
#[no_mangle]
pub unsafe extern "C" fn ks_engine_new(data_dir: *const c_char) -> *mut KsEngine {
    let result = catch_unwind(|| {
        let opts = if data_dir.is_null() {
            EngineOptions::resolve(None)
        } else {
            // SAFETY: non-NULL and NUL-terminated per the contract above.
            let raw = unsafe { CStr::from_ptr(data_dir) };
            match raw.to_str() {
                Ok(s) => EngineOptions::resolve(Some(Path::new(s))),
                Err(_) => return None,
            }
        };
        let state = match opts.and_then(Engine::open) {
            Ok(e) => State::Ready(Box::new(e)),
            Err(e) => State::Failed(e),
        };
        Some(Box::new(KsEngine {
            inner: Mutex::new(state),
        }))
    });
    match result {
        Ok(Some(b)) => Box::into_raw(b),
        Ok(None) => std::ptr::null_mut(),
        Err(payload) => {
            let msg = payload
                .downcast_ref::<&str>()
                .map(|s| s.to_string())
                .or_else(|| payload.downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "unknown panic".to_string());
            Box::into_raw(Box::new(KsEngine {
                inner: Mutex::new(State::Failed(KotoError::internal(format!(
                    "engine panicked while opening: {msg}"
                )))),
            }))
        }
    }
}

/// Release an engine. `NULL` is ignored.
///
/// # Safety
/// `engine` must be `NULL` or a handle returned by [`ks_engine_new`] that was not freed
/// yet, and no other thread may be using it.
#[no_mangle]
pub unsafe extern "C" fn ks_engine_free(engine: *mut KsEngine) {
    if engine.is_null() {
        return;
    }
    // SAFETY: the pointer came from Box::into_raw in ks_engine_new (contract above).
    let engine = unsafe { Box::from_raw(engine) };
    // Dropping closes the database; never unwind into C.
    let _dropped = catch_unwind(AssertUnwindSafe(move || drop(engine)));
}

/// Answer one request. `request_json` is a `kotoscope-protocol` `Request` as UTF-8 JSON;
/// the result is a `Response` as JSON, to be released with [`ks_string_free`].
///
/// Returns `NULL` only if `engine` or `request_json` is `NULL`.
///
/// # Safety
/// `engine` must be a live handle from [`ks_engine_new`]; `request_json` must point to a
/// NUL-terminated string that stays valid during the call.
#[no_mangle]
pub unsafe extern "C" fn ks_engine_call(
    engine: *mut KsEngine,
    request_json: *const c_char,
) -> *mut c_char {
    if engine.is_null() || request_json.is_null() {
        return std::ptr::null_mut();
    }
    // SAFETY: non-NULL, live and NUL-terminated per the contract above. Only a shared
    // reference is taken; mutation goes through the mutex.
    let (engine, request) = unsafe { (&*engine, CStr::from_ptr(request_json)) };
    let response = guarded(|| respond(engine, request.to_bytes()));
    into_c_string(&response)
}

/// Release a string returned by [`ks_engine_call`]. `NULL` is ignored.
///
/// # Safety
/// `s` must be `NULL` or a string returned by [`ks_engine_call`] that was not freed yet.
#[no_mangle]
pub unsafe extern "C" fn ks_string_free(s: *mut c_char) {
    if s.is_null() {
        return;
    }
    // SAFETY: allocated by CString::into_raw in ks_engine_call (contract above).
    drop(unsafe { CString::from_raw(s) });
}

static VERSION: &CStr = match CStr::from_bytes_with_nul(
    concat!(
        "kotoscope-ffi ",
        env!("CARGO_PKG_VERSION"),
        " (protocol 1)\0"
    )
    .as_bytes(),
) {
    Ok(v) => v,
    Err(_) => c"kotoscope-ffi",
};

/// Library version, e.g. `kotoscope-ffi 0.1.0 (protocol 1)`. A static string: do not free.
#[no_mangle]
pub extern "C" fn ks_version() -> *const c_char {
    VERSION.as_ptr()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panics_become_internal_error_responses() {
        let r = guarded(|| panic!("boom"));
        assert_eq!(
            r,
            error(ErrorCode::Internal, "KotoScope engine panicked: boom")
        );
        let r = guarded(|| std::panic::panic_any(String::from("owned")));
        assert!(
            matches!(r, Response::Error { code: ErrorCode::Internal, ref message } if message.ends_with("owned"))
        );
        let r = guarded(|| std::panic::panic_any(7_u8));
        assert!(
            matches!(r, Response::Error { code: ErrorCode::Internal, ref message } if message.ends_with("unknown panic"))
        );
    }

    #[test]
    fn a_poisoned_handle_keeps_answering() {
        let d = tempfile::tempdir().unwrap();
        let e = KsEngine {
            inner: Mutex::new(State::Ready(Box::new(
                Engine::open(EngineOptions::new(d.path())).unwrap(),
            ))),
        };
        let poisoned = catch_unwind(AssertUnwindSafe(|| {
            let _g = e.inner.lock().unwrap();
            panic!("poison");
        }));
        assert!(poisoned.is_err());
        assert!(e.inner.is_poisoned());
        let r = respond(&e, br#"{"type":"status"}"#);
        assert!(matches!(r, Response::Status { .. }), "{r:?}");
    }

    #[test]
    fn version_matches_the_protocol() {
        let v = VERSION.to_str().unwrap();
        assert_eq!(
            v,
            format!(
                "kotoscope-ffi {} (protocol {PROTOCOL_VERSION})",
                env!("CARGO_PKG_VERSION")
            )
        );
    }

    #[test]
    fn oversized_requests_are_limit_errors() {
        let e = KsEngine {
            inner: Mutex::new(State::Failed(KotoError::internal("x"))),
        };
        let big = vec![b' '; kotoscope_protocol::MAX_FRAME_BYTES + 1];
        let r = respond(&e, &big);
        assert!(matches!(
            r,
            Response::Error {
                code: ErrorCode::LimitExceeded,
                ..
            }
        ));
    }
}
