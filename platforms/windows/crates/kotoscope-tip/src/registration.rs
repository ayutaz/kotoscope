//! What `DllRegisterServer` / `DllUnregisterServer` write (docs/research/native-ime-platforms.md 1.3).
//!
//! - COM: `HKLM\SOFTWARE\Classes\CLSID\{CLSID}` and `InprocServer32` (`ThreadingModel=Apartment`;
//!   not stated by the TSF docs, but used by SampleIME, azooKey-Windows and chewing).
//! - TSF: `ITfInputProcessorProfileMgr::RegisterProfile` (ja-JP) and `ITfCategoryMgr::RegisterCategory`
//!   for every category below. Unregistration removes each category individually, then the profile,
//!   then the COM keys.

use crate::guids::{guid_string, CLSID_TEXT_SERVICE};

/// ja-JP.
pub const LANGID_JA_JP: u16 = 0x0411;
/// Name shown in Settings > Language and in the input indicator.
pub const PROFILE_DESCRIPTION: &str = "KotoScope";
pub const COM_DESCRIPTION: &str = "KotoScope Text Input Processor";
pub const THREADING_MODEL: &str = "Apartment";

/// TSF categories the text service registers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Category {
    /// `GUID_TFCAT_TIP_KEYBOARD` (required).
    TipKeyboard,
    /// `GUID_TFCAT_DISPLAYATTRIBUTEPROVIDER` (required for underlines).
    DisplayAttributeProvider,
    /// `GUID_TFCAT_TIPCAP_IMMERSIVESUPPORT` (store apps; required by the IME requirements).
    ImmersiveSupport,
    /// `GUID_TFCAT_TIPCAP_SYSTRAYSUPPORT`.
    SystraySupport,
    /// `GUID_TFCAT_TIPCAP_UIELEMENTENABLED` (UILess candidate list).
    UiElementEnabled,
    /// `GUID_TFCAT_TIPCAP_INPUTMODECOMPARTMENT`.
    InputModeCompartment,
    /// `GUID_TFCAT_TIPCAP_COMLESS`.
    ComLess,
}

/// Registered categories. `GUID_TFCAT_TIPCAP_SECUREMODE` is deliberately absent: the behaviour
/// required on the secure desktop (logon / UAC) is unverified, so KotoScope does not run there.
pub const CATEGORIES: [Category; 7] = [
    Category::TipKeyboard,
    Category::DisplayAttributeProvider,
    Category::ImmersiveSupport,
    Category::SystraySupport,
    Category::UiElementEnabled,
    Category::InputModeCompartment,
    Category::ComLess,
];

/// One registry value under `HKEY_LOCAL_MACHINE`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegValue {
    pub key: String,
    /// `None` = the key's default value.
    pub name: Option<&'static str>,
    pub data: String,
}

/// `SOFTWARE\Classes\CLSID\{...}` (relative to HKLM). Deleted recursively on unregister.
pub fn clsid_key() -> String {
    format!(
        r"SOFTWARE\Classes\CLSID\{}",
        guid_string(CLSID_TEXT_SERVICE)
    )
}

/// COM in-proc server values for the DLL at `dll_path`.
pub fn com_server_values(dll_path: &str) -> Vec<RegValue> {
    let key = clsid_key();
    let inproc = format!(r"{key}\InprocServer32");
    vec![
        RegValue {
            key,
            name: None,
            data: COM_DESCRIPTION.into(),
        },
        RegValue {
            key: inproc.clone(),
            name: None,
            data: dll_path.into(),
        },
        RegValue {
            key: inproc,
            name: Some("ThreadingModel"),
            data: THREADING_MODEL.into(),
        },
    ]
}

/// UTF-16 without terminator (RegisterProfile takes explicit lengths).
pub fn utf16(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn com_values() {
        let v = com_server_values(r"C:\Program Files\KotoScope\kotoscope_tip.dll");
        assert_eq!(
            v[0].key,
            r"SOFTWARE\Classes\CLSID\{C9C9590E-086F-4659-938E-83448A93A5C1}"
        );
        assert_eq!(v[0].name, None);
        assert_eq!(
            v[1],
            RegValue {
                key:
                    r"SOFTWARE\Classes\CLSID\{C9C9590E-086F-4659-938E-83448A93A5C1}\InprocServer32"
                        .into(),
                name: None,
                data: r"C:\Program Files\KotoScope\kotoscope_tip.dll".into(),
            }
        );
        assert_eq!(v[2].name, Some("ThreadingModel"));
        assert_eq!(v[2].data, "Apartment");
    }

    #[test]
    fn categories_cover_required_and_exclude_secure_mode() {
        for required in [
            Category::TipKeyboard,
            Category::DisplayAttributeProvider,
            Category::ImmersiveSupport,
        ] {
            assert!(CATEGORIES.contains(&required));
        }
        let mut seen = Vec::new();
        for c in CATEGORIES {
            assert!(!seen.contains(&c), "duplicate {c:?}");
            seen.push(c);
        }
    }

    #[test]
    fn profile_language_is_japanese() {
        assert_eq!(LANGID_JA_JP, 0x0411);
        assert_eq!(utf16("Koto").len(), 4);
    }
}
