//! Application identity sent with `SetContext`.
//!
//! The TIP runs inside the application's process, so `GetModuleFileNameW(NULL)` is the target
//! application's executable (research 3.1; real-device confirmation pending). Only the lower-cased
//! file name is sent, never the full path (it can contain the user name).

use kotoscope_protocol::Request;

use crate::field::FieldPolicy;

/// Lower-cased executable file name from a Win32 path, e.g. `notepad.exe`.
pub fn exe_name_from_path(path: &str) -> Option<String> {
    let name = path.rsplit(['\\', '/']).next()?.trim();
    if name.is_empty() {
        return None;
    }
    Some(name.to_lowercase())
}

/// `SetContext` for the focused field. `path_hint` is never inferred by the TIP.
pub fn set_context_request(app: Option<String>, field: FieldPolicy) -> Request {
    Request::SetContext {
        app,
        sensitivity: field.sensitivity,
        path_hint: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kotoscope_core::InputSensitivity;

    #[test]
    fn exe_names() {
        assert_eq!(
            exe_name_from_path(r"C:\Windows\System32\Notepad.exe").as_deref(),
            Some("notepad.exe")
        );
        assert_eq!(
            exe_name_from_path(r"\\?\C:\Program Files\Microsoft VS Code\Code.exe").as_deref(),
            Some("code.exe")
        );
        assert_eq!(
            exe_name_from_path("WindowsTerminal.exe").as_deref(),
            Some("windowsterminal.exe")
        );
        assert_eq!(exe_name_from_path(r"C:\dir\"), None);
        assert_eq!(exe_name_from_path(""), None);
    }

    #[test]
    fn set_context_carries_sensitivity_and_no_path() {
        let r = set_context_request(
            Some("msedge.exe".into()),
            FieldPolicy {
                sensitivity: InputSensitivity::Sensitive,
                direct_input: true,
            },
        );
        assert_eq!(
            r,
            Request::SetContext {
                app: Some("msedge.exe".into()),
                sensitivity: InputSensitivity::Sensitive,
                path_hint: None
            }
        );
    }
}
