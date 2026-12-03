//! Win32 implementation of the pipe client and shared helpers (Windows only).
//!
//! Status: Implemented; type-checked by cross `cargo check`; runtime behaviour is verified on the
//! Windows CI runner (pipe round-trip test in `kotoscope-server`) and on real devices.

use std::ffi::c_void;

use windows::core::{HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::{
    CloseHandle, LocalFree, ERROR_BROKEN_PIPE, ERROR_FILE_NOT_FOUND, ERROR_IO_PENDING,
    ERROR_PIPE_BUSY, ERROR_SUCCESS, HANDLE, HLOCAL, WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows::Win32::Security::Authorization::{
    ConvertSidToStringSidW, GetSecurityInfo, SE_KERNEL_OBJECT,
};
use windows::Win32::Security::{
    GetTokenInformation, TokenUser, OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID,
    TOKEN_QUERY, TOKEN_USER,
};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, ReadFile, WriteFile, FILE_FLAG_OVERLAPPED, FILE_GENERIC_READ, FILE_GENERIC_WRITE,
    FILE_SHARE_NONE, OPEN_EXISTING, SECURITY_IDENTIFICATION, SECURITY_SQOS_PRESENT,
};
use windows::Win32::System::Pipes::WaitNamedPipeW;
use windows::Win32::System::Threading::{
    CreateEventW, GetCurrentProcess, OpenProcessToken, WaitForSingleObject,
};
use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};

use crate::{engine_pipe_name, owner_matches, Connector, IpcError, Transport};

/// Owned Win32 handle closed on drop.
#[derive(Debug)]
pub struct OwnedHandle(pub HANDLE);

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: we own the handle and close it exactly once.
            // A failing CloseHandle on drop has no recovery path; it is not silently relied on.
            let _ = unsafe { CloseHandle(self.0) };
        }
    }
}

fn win_err(e: windows::core::Error) -> IpcError {
    IpcError::Io(format!("{e}"))
}

/// SID string (`S-1-5-21-...`) of the user owning the current process token.
///
/// Works inside AppContainer processes too (the token still carries the user SID).
pub fn current_user_sid() -> Result<String, IpcError> {
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).map_err(win_err)?;
        let token = OwnedHandle(token);
        let mut len = 0u32;
        // First call only reports the required size; it is expected to fail with
        // ERROR_INSUFFICIENT_BUFFER, and `len` tells us how much to allocate.
        if GetTokenInformation(token.0, TokenUser, None, 0, &mut len).is_ok() || len == 0 {
            return Err(IpcError::Io("GetTokenInformation size query failed".into()));
        }
        // u64 storage keeps TOKEN_USER properly aligned.
        let mut buf = vec![0u64; (len as usize).div_ceil(8)];
        GetTokenInformation(
            token.0,
            TokenUser,
            Some(buf.as_mut_ptr().cast::<c_void>()),
            len,
            &mut len,
        )
        .map_err(win_err)?;
        let user = &*(buf.as_ptr().cast::<TOKEN_USER>());
        sid_to_string(user.User.Sid)
    }
}

/// Convert a SID pointer to its string form.
///
/// # Safety
/// `sid` must point to a valid SID.
pub unsafe fn sid_to_string(sid: PSID) -> Result<String, IpcError> {
    let mut s = PWSTR::null();
    ConvertSidToStringSidW(sid, &mut s).map_err(win_err)?;
    let out = s
        .to_string()
        .map_err(|e| IpcError::Io(format!("SID is not UTF-16: {e}")));
    let _ = LocalFree(Some(HLOCAL(s.0.cast())));
    out
}

/// SID string of the owner of a kernel object handle.
fn handle_owner_sid(handle: HANDLE) -> Result<String, IpcError> {
    unsafe {
        let mut owner = PSID::default();
        let mut sd = PSECURITY_DESCRIPTOR::default();
        let rc = GetSecurityInfo(
            handle,
            SE_KERNEL_OBJECT,
            OWNER_SECURITY_INFORMATION,
            Some(&mut owner),
            None,
            None,
            None,
            Some(&mut sd),
        );
        if rc != ERROR_SUCCESS {
            return Err(IpcError::Io(format!("GetSecurityInfo failed: {}", rc.0)));
        }
        let r = sid_to_string(owner);
        let _ = LocalFree(Some(HLOCAL(sd.0)));
        r
    }
}

/// Per-call I/O timeout. A key must never hang the application: on timeout the key is passed
/// through and the connection is dropped (a late response would desynchronise the preedit).
pub const DEFAULT_IO_TIMEOUT_MS: u32 = 300;
/// How long to wait for a free pipe instance when all are busy.
pub const PIPE_BUSY_WAIT_MS: u32 = 100;

/// Client end of the engine pipe (overlapped I/O with timeout).
pub struct PipeTransport {
    pipe: OwnedHandle,
    event: OwnedHandle,
    timeout_ms: u32,
}

impl PipeTransport {
    /// Run one overlapped operation and wait for it with the timeout.
    fn complete(
        &mut self,
        start: impl FnOnce(HANDLE, *mut OVERLAPPED) -> windows::core::Result<()>,
    ) -> Result<u32, IpcError> {
        unsafe {
            let mut ov = OVERLAPPED {
                hEvent: self.event.0,
                ..Default::default()
            };
            if let Err(e) = start(self.pipe.0, &mut ov) {
                if e.code() == ERROR_BROKEN_PIPE.to_hresult() {
                    return Ok(0);
                }
                if e.code() != ERROR_IO_PENDING.to_hresult() {
                    return Err(win_err(e));
                }
            }
            let wait = WaitForSingleObject(self.event.0, self.timeout_ms);
            let mut n = 0u32;
            if wait == WAIT_OBJECT_0 {
                return match GetOverlappedResult(self.pipe.0, &ov, &mut n, false) {
                    Ok(()) => Ok(n),
                    Err(e) if e.code() == ERROR_BROKEN_PIPE.to_hresult() => Ok(0),
                    Err(e) => Err(win_err(e)),
                };
            }
            // Timed out (or wait failed): cancel and wait for the cancellation so that `ov`
            // is no longer referenced by the kernel when it goes out of scope.
            let _ = CancelIoEx(self.pipe.0, Some(&ov));
            let _ = GetOverlappedResult(self.pipe.0, &ov, &mut n, true);
            if wait == WAIT_TIMEOUT {
                Err(IpcError::Timeout)
            } else {
                Err(IpcError::Io(format!(
                    "WaitForSingleObject returned {}",
                    wait.0
                )))
            }
        }
    }
}

impl Transport for PipeTransport {
    fn send(&mut self, bytes: &[u8]) -> Result<(), IpcError> {
        let mut off = 0;
        while off < bytes.len() {
            let chunk = &bytes[off..];
            let n = self.complete(|h, ov| unsafe { WriteFile(h, Some(chunk), None, Some(ov)) })?;
            if n == 0 {
                return Err(IpcError::Closed);
            }
            off += n as usize;
        }
        Ok(())
    }

    fn recv(&mut self, buf: &mut [u8]) -> Result<usize, IpcError> {
        let n = self.complete(|h, ov| unsafe { ReadFile(h, Some(buf), None, Some(ov)) })?;
        Ok(n as usize)
    }
}

/// Connects to the current user's engine pipe and verifies its owner.
pub struct PipeConnector {
    pipe_name: HSTRING,
    own_sid: String,
    timeout_ms: u32,
}

impl PipeConnector {
    /// Connector for the current user's engine pipe.
    pub fn for_current_user() -> Result<Self, IpcError> {
        let sid = current_user_sid()?;
        let name = engine_pipe_name(&sid)?;
        Ok(Self::with_name(name, sid, DEFAULT_IO_TIMEOUT_MS))
    }

    /// Connector for an explicit pipe name (integration tests use a unique name per test).
    /// The owner check still requires the pipe to be owned by `own_sid`.
    pub fn with_name(pipe_name: impl AsRef<str>, own_sid: String, timeout_ms: u32) -> Self {
        Self {
            pipe_name: HSTRING::from(pipe_name.as_ref()),
            own_sid,
            timeout_ms,
        }
    }

    fn open(&self) -> windows::core::Result<HANDLE> {
        unsafe {
            CreateFileW(
                PCWSTR(self.pipe_name.as_ptr()),
                (FILE_GENERIC_READ | FILE_GENERIC_WRITE).0,
                FILE_SHARE_NONE,
                None,
                OPEN_EXISTING,
                // SECURITY_IDENTIFICATION: the server may identify but never impersonate us.
                FILE_FLAG_OVERLAPPED | SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION,
                None,
            )
        }
    }
}

impl Connector for PipeConnector {
    type Transport = PipeTransport;

    fn connect(&mut self) -> Result<PipeTransport, IpcError> {
        let handle = match self.open() {
            Ok(h) => h,
            Err(e) if e.code() == ERROR_FILE_NOT_FOUND.to_hresult() => {
                return Err(IpcError::NotRunning)
            }
            Err(e) if e.code() == ERROR_PIPE_BUSY.to_hresult() => {
                // All instances busy: wait briefly once, then give up for this key.
                unsafe { WaitNamedPipeW(PCWSTR(self.pipe_name.as_ptr()), PIPE_BUSY_WAIT_MS) }
                    .ok()
                    .map_err(|_| IpcError::Timeout)?;
                self.open().map_err(win_err)?
            }
            Err(e) => return Err(win_err(e)),
        };
        let pipe = OwnedHandle(handle);
        let owner = handle_owner_sid(pipe.0)?;
        if !owner_matches(&owner, &self.own_sid) {
            return Err(IpcError::OwnerMismatch);
        }
        let event = unsafe { CreateEventW(None, true, false, PCWSTR::null()) }.map_err(win_err)?;
        Ok(PipeTransport {
            pipe,
            event: OwnedHandle(event),
            timeout_ms: self.timeout_ms,
        })
    }
}
