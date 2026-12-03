//! Named-pipe listener (Windows only).
//!
//! Status: implemented and type-checked by cross `cargo check`; runtime behaviour is verified by
//! `tests/pipe_roundtrip.rs` on the Windows CI runner and on real devices.
//!
//! Security (docs/research/native-ime-platforms.md 1.5, 3.2, 5.2):
//! - The security descriptor comes from [`kotoscope_win_ipc::engine_pipe_sddl`]: owner = the
//!   user, access for the user, SYSTEM and AppContainer apps, low-integrity writers allowed.
//! - The first instance is created with `FILE_FLAG_FIRST_PIPE_INSTANCE`. If the name already
//!   exists (our own server running, or another user squatting the name) binding fails with
//!   [`ServerError::AlreadyRunning`] instead of silently joining someone else's pipe.
//! - `PIPE_REJECT_REMOTE_CLIENTS` refuses connections from other machines.
//! - The server never impersonates clients (they connect with `SECURITY_IDENTIFICATION`).
//!
//! Concurrency: one synchronous-I/O thread per connection, at most
//! [`PipeServerConfig::max_instances`] instances (connected + waiting) at a time. When the limit
//! is reached the accept loop waits for a connection to end; meanwhile new clients get
//! `ERROR_PIPE_BUSY` and pass keys through.

use std::convert::Infallible;
use std::fs::File;
use std::os::windows::io::{AsRawHandle, FromRawHandle};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;

use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::{
    LocalFree, ERROR_ACCESS_DENIED, ERROR_NO_DATA, ERROR_PIPE_BUSY, ERROR_PIPE_CONNECTED, HANDLE,
    HLOCAL,
};
use windows::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};
use windows::Win32::Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS,
    PIPE_TYPE_BYTE, PIPE_WAIT,
};

use kotoscope_win_ipc::win::current_user_sid;
use kotoscope_win_ipc::{engine_pipe_name, engine_pipe_sddl, IpcError};

use crate::{
    serve_connection, validate_pipe_name, ConfigError, ConnectionSummary, HandlerFactory,
    PipeServerConfig, ServeError,
};

/// In/out buffer size hint per instance. Frames are small (one key, one composition state).
const PIPE_BUFFER_BYTES: u32 = 64 * 1024;

/// Errors that stop the server (or prevent it from starting).
#[derive(Debug, thiserror::Error)]
pub enum ServerError {
    #[error("invalid server configuration: {0}")]
    Config(#[from] ConfigError),
    #[error(transparent)]
    Ipc(#[from] IpcError),
    #[error(
        "pipe {name} already exists: kotoscope-server is already running for this user, \
         or another process owns the name"
    )]
    AlreadyRunning { name: String },
    #[error("security descriptor could not be built: {0}")]
    SecurityDescriptor(windows::core::Error),
    #[error("CreateNamedPipeW failed: {0}")]
    CreatePipe(windows::core::Error),
    #[error("ConnectNamedPipe failed: {0}")]
    Connect(windows::core::Error),
    #[error("could not start a connection thread: {0}")]
    Spawn(std::io::Error),
}

/// Security descriptor allocated by `ConvertStringSecurityDescriptorToSecurityDescriptorW`.
struct SecurityDescriptor(PSECURITY_DESCRIPTOR);

impl SecurityDescriptor {
    fn from_sddl(sddl: &str) -> windows::core::Result<Self> {
        let sddl = HSTRING::from(sddl);
        let mut sd = PSECURITY_DESCRIPTOR::default();
        // SAFETY: `sddl` is a NUL-terminated wide string that outlives the call; `sd` receives a
        // LocalAlloc'd descriptor that we free in Drop.
        unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                PCWSTR(sddl.as_ptr()),
                SDDL_REVISION_1,
                &mut sd,
                None,
            )?;
        }
        Ok(Self(sd))
    }

    fn attributes(&self) -> SECURITY_ATTRIBUTES {
        SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: self.0 .0,
            bInheritHandle: false.into(),
        }
    }
}

impl Drop for SecurityDescriptor {
    fn drop(&mut self) {
        if !self.0 .0.is_null() {
            // SAFETY: allocated by ConvertStringSecurityDescriptorToSecurityDescriptorW, freed once.
            // LocalFree failing on drop has no recovery path.
            let _ = unsafe { LocalFree(Some(HLOCAL(self.0 .0))) };
        }
    }
}

/// Counts live pipe instances (waiting or connected) against the configured limit.
struct Slots {
    live: Mutex<u32>,
    freed: Condvar,
    max: u32,
}

impl Slots {
    fn acquire(self: &Arc<Self>) -> Slot {
        // A poisoned lock means a connection thread panicked while updating a plain counter;
        // the counter itself is still consistent.
        let mut live = self.live.lock().unwrap_or_else(|p| p.into_inner());
        while *live >= self.max {
            live = self.freed.wait(live).unwrap_or_else(|p| p.into_inner());
        }
        *live += 1;
        Slot(Arc::clone(self))
    }
}

/// One acquired instance slot; released on drop (after the pipe handle is closed).
struct Slot(Arc<Slots>);

impl Drop for Slot {
    fn drop(&mut self) {
        let mut live = self.0.live.lock().unwrap_or_else(|p| p.into_inner());
        *live -= 1;
        self.0.freed.notify_one();
    }
}

/// A bound engine pipe: the first instance exists, so the name is ours until the server is
/// dropped. Call [`PipeServer::run`] to accept clients.
pub struct PipeServer {
    name: String,
    wide_name: HSTRING,
    security: SecurityDescriptor,
    slots: Arc<Slots>,
    // Field order matters on drop: the waiting instance is closed before its slot is released.
    first: Option<File>,
    first_slot: Option<Slot>,
}

// SAFETY: `SecurityDescriptor` owns a heap block that is only read (by CreateNamedPipeW) from the
// thread that currently owns the server; nothing else aliases it. All other fields are Send.
unsafe impl Send for PipeServer {}

impl PipeServer {
    /// Bind the engine pipe of the current user (`\\.\pipe\kotoscope-<SID>-engine`).
    pub fn bind_current_user(config: PipeServerConfig) -> Result<Self, ServerError> {
        let sid = current_user_sid()?;
        let name = engine_pipe_name(&sid)?;
        Self::bind(&name, &sid, config)
    }

    /// Bind `pipe_name`, owned by and restricted to `user_sid`. Tests pass a unique name.
    pub fn bind(
        pipe_name: &str,
        user_sid: &str,
        config: PipeServerConfig,
    ) -> Result<Self, ServerError> {
        validate_pipe_name(pipe_name)?;
        config.validate()?;
        let sddl = engine_pipe_sddl(user_sid, config.security)?;
        let security =
            SecurityDescriptor::from_sddl(&sddl).map_err(ServerError::SecurityDescriptor)?;
        let slots = Arc::new(Slots {
            live: Mutex::new(0),
            freed: Condvar::new(),
            max: config.max_instances,
        });
        let wide_name = HSTRING::from(pipe_name);
        let first_slot = slots.acquire();
        let first =
            create_instance(&wide_name, &security, config.max_instances, true).map_err(|e| {
                let code = e.code();
                if code == ERROR_ACCESS_DENIED.to_hresult() || code == ERROR_PIPE_BUSY.to_hresult()
                {
                    ServerError::AlreadyRunning {
                        name: pipe_name.to_owned(),
                    }
                } else {
                    ServerError::CreatePipe(e)
                }
            })?;
        Ok(Self {
            name: pipe_name.to_owned(),
            wide_name,
            security,
            slots,
            first: Some(first),
            first_slot: Some(first_slot),
        })
    }

    pub fn pipe_name(&self) -> &str {
        &self.name
    }

    /// Accept clients forever, serving each on its own thread with a handler from `factory`.
    ///
    /// `on_closed(id, result)` is called on the connection's thread when it ends; abnormal ends
    /// are `Err` and must be reported by the caller (their `Display` contains no request content).
    /// Returns only on a fatal error.
    pub fn run<F, L>(mut self, factory: F, on_closed: L) -> Result<Infallible, ServerError>
    where
        F: HandlerFactory,
        L: Fn(u64, &Result<ConnectionSummary, ServeError>) + Send + Sync + 'static,
    {
        let on_closed = Arc::new(on_closed);
        let max = self.slots.max;
        let mut next_id = 0u64;
        loop {
            let (pipe, slot) = match (self.first.take(), self.first_slot.take()) {
                (Some(pipe), Some(slot)) => (pipe, slot),
                _ => {
                    let slot = self.slots.acquire();
                    let pipe = create_instance(&self.wide_name, &self.security, max, false)
                        .map_err(ServerError::CreatePipe)?;
                    (pipe, slot)
                }
            };

            // SAFETY: `pipe` is a valid, non-overlapped pipe handle owned by `pipe`.
            let connected = unsafe { ConnectNamedPipe(HANDLE(pipe.as_raw_handle()), None) };
            if let Err(e) = connected {
                if e.code() == ERROR_NO_DATA.to_hresult() {
                    // The client connected and already closed before we got here. Close the
                    // instance before releasing its slot so the next CreateNamedPipeW fits.
                    drop(pipe);
                    drop(slot);
                    continue;
                }
                if e.code() != ERROR_PIPE_CONNECTED.to_hresult() {
                    return Err(ServerError::Connect(e));
                }
            }

            let id = next_id;
            next_id += 1;
            let handler = factory.create();
            let on_closed = Arc::clone(&on_closed);
            thread::Builder::new()
                .name(format!("kotoscope-conn-{id}"))
                .spawn(move || {
                    let mut handler = handler;
                    let mut pipe = pipe;
                    let result = serve_connection(&mut pipe, &mut handler);
                    if matches!(
                        result,
                        Err(ServeError::Rejected {
                            reply_error: None,
                            ..
                        })
                    ) {
                        // Let the client read the error reply before the handle goes away.
                        // A failure means the client is already gone; the rejection itself is
                        // reported through `on_closed` below.
                        let _ = pipe.sync_all();
                    }
                    drop(pipe);
                    drop(slot);
                    on_closed(id, &result);
                })
                .map_err(ServerError::Spawn)?;
        }
    }
}

/// Create one pipe instance (synchronous I/O, byte mode, local clients only).
fn create_instance(
    name: &HSTRING,
    security: &SecurityDescriptor,
    max_instances: u32,
    first: bool,
) -> windows::core::Result<File> {
    let mut open_mode = PIPE_ACCESS_DUPLEX;
    if first {
        open_mode |= FILE_FLAG_FIRST_PIPE_INSTANCE;
    }
    let attributes = security.attributes();
    // SAFETY: `name` is NUL-terminated and `attributes` points to a descriptor that outlives the
    // call. The returned handle is checked before use and then owned by the `File`.
    unsafe {
        let handle = CreateNamedPipeW(
            PCWSTR(name.as_ptr()),
            open_mode,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            max_instances,
            PIPE_BUFFER_BYTES,
            PIPE_BUFFER_BYTES,
            0,
            Some(&attributes),
        );
        if handle.is_invalid() {
            return Err(windows::core::Error::from_thread());
        }
        Ok(File::from_raw_handle(handle.0))
    }
}
