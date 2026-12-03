//! Win32 / COM layer of the text service (Windows only).
//!
//! Status: Implemented. Type-checked with `cargo check --target {x86_64,aarch64}-pc-windows-msvc`;
//! building, `regsvr32` and real typing are verified on Windows CI / real devices only.

mod candwin;
mod display;
mod edit;
mod factory;
mod keys;
mod register;
mod service;
mod uielement;

use std::ffi::c_void;
use std::sync::atomic::{AtomicIsize, AtomicUsize, Ordering};

use windows::core::{GUID, HRESULT, PCWSTR};
use windows::Win32::Foundation::{
    CLASS_E_CLASSNOTAVAILABLE, E_POINTER, HINSTANCE, HMODULE, S_FALSE, S_OK,
};
use windows::Win32::System::Diagnostics::Debug::OutputDebugStringW;
use windows::Win32::System::SystemServices::DLL_PROCESS_ATTACH;
use windows_core::{IUnknown, Interface, BOOL};

use crate::guids::CLSID_TEXT_SERVICE;

/// Module handle of this DLL (set in `DllMain`).
static DLL_INSTANCE: AtomicIsize = AtomicIsize::new(0);
/// Live COM objects + `LockServer` locks; `DllCanUnloadNow` needs both at zero.
static OBJECTS: AtomicUsize = AtomicUsize::new(0);
static LOCKS: AtomicUsize = AtomicUsize::new(0);

pub(crate) fn dll_module() -> HMODULE {
    HMODULE(DLL_INSTANCE.load(Ordering::Acquire) as *mut c_void)
}

/// RAII counter for live COM objects (embed in every `#[implement]` struct).
pub(crate) struct ObjectToken;

impl ObjectToken {
    pub(crate) fn new() -> Self {
        OBJECTS.fetch_add(1, Ordering::AcqRel);
        ObjectToken
    }
}

impl Drop for ObjectToken {
    fn drop(&mut self) {
        OBJECTS.fetch_sub(1, Ordering::AcqRel);
    }
}

pub(crate) fn lock_server(lock: bool) {
    if lock {
        LOCKS.fetch_add(1, Ordering::AcqRel);
    } else {
        LOCKS.fetch_sub(1, Ordering::AcqRel);
    }
}

pub(crate) fn guid(g: u128) -> GUID {
    GUID::from_u128(g)
}

/// Diagnostics for debuggers (DebugView). Never pass key contents or document text here.
pub(crate) fn debug_log(msg: &str) {
    let w: Vec<u16> = format!("[kotoscope-tip] {msg}\n")
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    unsafe { OutputDebugStringW(PCWSTR(w.as_ptr())) };
}

#[no_mangle]
extern "system" fn DllMain(instance: HINSTANCE, reason: u32, _reserved: *mut c_void) -> BOOL {
    if reason == DLL_PROCESS_ATTACH {
        DLL_INSTANCE.store(instance.0 as isize, Ordering::Release);
    }
    true.into()
}

/// # Safety
/// Called by COM with valid pointers.
#[no_mangle]
pub unsafe extern "system" fn DllGetClassObject(
    rclsid: *const GUID,
    riid: *const GUID,
    ppv: *mut *mut c_void,
) -> HRESULT {
    if rclsid.is_null() || riid.is_null() || ppv.is_null() {
        return E_POINTER;
    }
    *ppv = std::ptr::null_mut();
    if *rclsid != guid(CLSID_TEXT_SERVICE) {
        return CLASS_E_CLASSNOTAVAILABLE;
    }
    let factory: IUnknown = factory::ClassFactory::new().into();
    factory.query(riid, ppv)
}

#[no_mangle]
pub extern "system" fn DllCanUnloadNow() -> HRESULT {
    if OBJECTS.load(Ordering::Acquire) == 0 && LOCKS.load(Ordering::Acquire) == 0 {
        S_OK
    } else {
        S_FALSE
    }
}

#[no_mangle]
pub extern "system" fn DllRegisterServer() -> HRESULT {
    match register::register() {
        Ok(()) => S_OK,
        Err(e) => {
            debug_log(&format!("DllRegisterServer failed: {e}"));
            // Leave nothing half-registered; report the original error.
            if let Err(u) = register::unregister() {
                debug_log(&format!(
                    "rollback after failed registration also failed: {u}"
                ));
            }
            e.code()
        }
    }
}

#[no_mangle]
pub extern "system" fn DllUnregisterServer() -> HRESULT {
    match register::unregister() {
        Ok(()) => S_OK,
        Err(e) => {
            debug_log(&format!("DllUnregisterServer failed: {e}"));
            e.code()
        }
    }
}
