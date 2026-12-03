//! `IClassFactory` for the text service.

use std::ffi::c_void;

use windows::core::{implement, Ref, GUID};
use windows::Win32::Foundation::{CLASS_E_NOAGGREGATION, E_POINTER};
use windows::Win32::System::Com::{IClassFactory, IClassFactory_Impl};
use windows_core::{IUnknown, Interface, BOOL};

use super::service::TextService;
use super::{lock_server, ObjectToken};

#[implement(IClassFactory)]
pub(crate) struct ClassFactory {
    _token: ObjectToken,
}

impl ClassFactory {
    pub(crate) fn new() -> Self {
        Self {
            _token: ObjectToken::new(),
        }
    }
}

impl IClassFactory_Impl for ClassFactory_Impl {
    fn CreateInstance(
        &self,
        outer: Ref<IUnknown>,
        riid: *const GUID,
        ppv: *mut *mut c_void,
    ) -> windows::core::Result<()> {
        if ppv.is_null() || riid.is_null() {
            return Err(E_POINTER.into());
        }
        unsafe { *ppv = std::ptr::null_mut() };
        if outer.is_some() {
            return Err(CLASS_E_NOAGGREGATION.into());
        }
        let service: IUnknown = TextService::create();
        unsafe { service.query(riid, ppv) }.ok()
    }

    fn LockServer(&self, lock: BOOL) -> windows::core::Result<()> {
        lock_server(lock.as_bool());
        Ok(())
    }
}
