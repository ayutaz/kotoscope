//! The C ABI exactly as the macOS IME calls it (pointers in, JSON strings out).

use kotoscope_core::{
    ActiveContext, DictEntry, InputSensitivity, Layer, ProjectId, Reading, ReadingSource, TermKind,
};
use kotoscope_dictionary::{ProjectRecord, Store};
use kotoscope_ffi::{ks_engine_call, ks_engine_free, ks_engine_new, ks_string_free, ks_version};
use serde_json::Value;
use std::ffi::{c_char, CStr, CString};
use std::path::Path;

struct Handle(*mut kotoscope_ffi::KsEngine);

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: the pointer came from ks_engine_new and is freed once.
        unsafe { ks_engine_free(self.0) }
    }
}

fn open(dir: Option<&Path>) -> Handle {
    let c = dir.map(|d| CString::new(d.to_str().unwrap()).unwrap());
    let ptr = c.as_ref().map_or(std::ptr::null(), |c| c.as_ptr());
    // SAFETY: NULL or a valid NUL-terminated string.
    let h = unsafe { ks_engine_new(ptr) };
    assert!(!h.is_null());
    Handle(h)
}

fn call_raw(h: &Handle, req: &[u8]) -> Value {
    let req = CString::new(req).unwrap();
    // SAFETY: valid handle and NUL-terminated request.
    let out = unsafe { ks_engine_call(h.0, req.as_ptr()) };
    assert!(!out.is_null());
    // SAFETY: the engine returns a NUL-terminated UTF-8 string, freed below.
    let text = unsafe { CStr::from_ptr(out) }.to_str().unwrap().to_owned();
    unsafe { ks_string_free(out) };
    serde_json::from_str(&text).unwrap()
}

fn call(h: &Handle, req: &str) -> Value {
    call_raw(h, req.as_bytes())
}

const HELLO: &str = r#"{"type":"hello","client":"test","protocol_version":1}"#;

fn entry(surface: &str, reading: &str, layer: Layer) -> DictEntry {
    DictEntry::new(
        surface,
        vec![Reading::new(reading, ReadingSource::Lexicon, 0.9).unwrap()],
        TermKind::Project,
        layer,
    )
    .unwrap()
}

/// Data directory with project `alpha` active (as `kotoscope context activate alpha`).
fn data_dir() -> (tempfile::TempDir, std::path::PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path().join("data");
    let root = tmp.path().join("alpha");
    std::fs::create_dir_all(&root).unwrap();
    let store = Store::open(&data.join("kotoscope.db")).unwrap();
    store
        .upsert_project(&ProjectRecord {
            id: ProjectId::new("alpha").unwrap(),
            name: "alpha".into(),
            root: std::fs::canonicalize(&root)
                .unwrap()
                .to_string_lossy()
                .into_owned(),
            role: None,
            created_at: 1,
            updated_at: 1,
        })
        .unwrap();
    let l = Layer::project("alpha");
    store
        .apply_generation(&l, &[entry("KotoScope", "ことすこーぷ", l.clone())], "test")
        .unwrap();
    std::fs::write(
        data.join("state.json"),
        r#"{"active_project":"alpha","source":"manual"}"#,
    )
    .unwrap();
    (tmp, data)
}

fn selections(data: &Path) -> Vec<(String, u32)> {
    let ctx = ActiveContext {
        project: Some(ProjectId::new("alpha").unwrap()),
        sensitivity: InputSensitivity::Normal,
        ..Default::default()
    };
    Store::open(&data.join("kotoscope.db"))
        .unwrap()
        .selection_counts(&ctx, "ことすこーぷ")
        .unwrap()
}

#[test]
fn version_is_a_static_string() {
    let v = ks_version();
    assert!(!v.is_null());
    // SAFETY: static NUL-terminated string.
    let s = unsafe { CStr::from_ptr(v) }.to_str().unwrap();
    assert!(s.starts_with("kotoscope-ffi "), "{s}");
    assert!(s.contains("protocol 1"), "{s}");
    assert_eq!(ks_version(), v);
}

#[test]
fn hello_answers_protocol_version_1() {
    let (_tmp, data) = data_dir();
    let h = open(Some(&data));
    let r = call(&h, HELLO);
    assert_eq!(r["type"], "hello");
    assert_eq!(r["protocol_version"], 1);
    assert!(r["server"]
        .as_str()
        .unwrap()
        .starts_with("kotoscope-engine/"));
}

#[test]
fn null_arguments_return_null_or_do_nothing() {
    let (_tmp, data) = data_dir();
    let h = open(Some(&data));
    // SAFETY: NULL is explicitly allowed by the contract.
    unsafe {
        assert!(ks_engine_call(std::ptr::null_mut(), c"{}".as_ptr()).is_null());
        assert!(ks_engine_call(h.0, std::ptr::null()).is_null());
        ks_string_free(std::ptr::null_mut());
        ks_engine_free(std::ptr::null_mut());
    }
}

#[test]
fn non_utf8_data_dir_is_rejected_with_null() {
    let bad = [b'/', b't', 0xff, 0xfe, 0];
    // SAFETY: NUL-terminated byte string.
    let h = unsafe { ks_engine_new(bad.as_ptr() as *const c_char) };
    assert!(h.is_null());
}

#[test]
fn malformed_requests_get_error_json() {
    let (_tmp, data) = data_dir();
    let h = open(Some(&data));
    let r = call(&h, "{not json");
    assert_eq!(r["type"], "error");
    assert_eq!(r["code"], "parse");
    let r = call(&h, r#"{"type":"no_such_request"}"#);
    assert_eq!(r["type"], "error");
    assert_eq!(r["code"], "parse");
    let r = call_raw(&h, &[b'"', 0xff, b'"']);
    assert_eq!(r["type"], "error");
    assert_eq!(r["code"], "invalid_input");
    // The engine keeps working afterwards.
    assert_eq!(call(&h, HELLO)["type"], "hello");
}

#[test]
fn engine_that_failed_to_open_answers_hello_and_reports_the_error() {
    let tmp = tempfile::tempdir().unwrap();
    std::fs::write(tmp.path().join("config.toml"), "version = 2\n").unwrap();
    let h = open(Some(tmp.path()));
    let r = call(&h, HELLO);
    assert_eq!(r["type"], "hello");
    assert_eq!(r["protocol_version"], 1);
    let r = call(
        &h,
        r#"{"type":"lookup","reading":"ことすこーぷ","mode":"exact","limit":5}"#,
    );
    assert_eq!(r["type"], "error");
    assert_eq!(r["code"], "unsupported");
    assert!(
        r["message"].as_str().unwrap().contains("config version"),
        "{r}"
    );
    // A mismatching hello is still rejected.
    let r = call(&h, r#"{"type":"hello","client":"t","protocol_version":2}"#);
    assert_eq!(r["type"], "error");
}

#[test]
fn lookup_reports_the_layer_as_source() {
    let (_tmp, data) = data_dir();
    let h = open(Some(&data));
    call(&h, HELLO);
    let r = call(
        &h,
        r#"{"type":"set_context","app":"com.apple.TextEdit","sensitivity":"normal","path_hint":null}"#,
    );
    assert_eq!(r["type"], "ok");
    let r = call(
        &h,
        r#"{"type":"lookup","reading":"ことすこーぷ","mode":"exact","limit":8}"#,
    );
    assert_eq!(r["type"], "candidates");
    let c = r["candidates"].as_array().unwrap();
    assert_eq!(c.len(), 1);
    assert_eq!(c[0]["surface"], "KotoScope");
    assert_eq!(c[0]["source"], "project:alpha");
    assert_eq!(c[0]["reading"], "ことすこーぷ");
}

#[test]
fn commit_learns_only_after_a_normal_context() {
    let (_tmp, data) = data_dir();
    let h = open(Some(&data));
    call(&h, HELLO);
    let commit = r#"{"type":"commit","reading":"ことすこーぷ","surface":"KotoScope"}"#;
    // No context yet: Unknown → fail safe.
    assert_eq!(call(&h, commit)["type"], "ok");
    assert!(selections(&data).is_empty());
    call(
        &h,
        r#"{"type":"set_context","app":"com.apple.TextEdit","sensitivity":"sensitive"}"#,
    );
    assert_eq!(call(&h, commit)["type"], "ok");
    assert!(selections(&data).is_empty());
    call(
        &h,
        r#"{"type":"set_context","app":"com.apple.TextEdit","sensitivity":"normal"}"#,
    );
    assert_eq!(call(&h, commit)["type"], "ok");
    assert_eq!(selections(&data), [("KotoScope".to_string(), 1)]);
}

#[test]
fn many_calls_free_their_strings() {
    let (_tmp, data) = data_dir();
    let h = open(Some(&data));
    for _ in 0..1000 {
        assert_eq!(call(&h, r#"{"type":"status"}"#)["type"], "status");
    }
}
