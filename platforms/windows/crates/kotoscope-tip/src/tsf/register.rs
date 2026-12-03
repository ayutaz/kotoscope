//! `DllRegisterServer` / `DllUnregisterServer` implementation (see `crate::registration`).

use windows::core::{Error, Interface, Result, GUID, HSTRING, PCWSTR};
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, E_FAIL, MAX_PATH};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::System::LibraryLoader::GetModuleFileNameW;
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteKeyW, RegDeleteTreeW, RegSetValueExW, HKEY,
    HKEY_LOCAL_MACHINE, KEY_WRITE, REG_OPTION_NON_VOLATILE, REG_SZ,
};
use windows::Win32::UI::Input::KeyboardAndMouse::HKL;
use windows::Win32::UI::TextServices::{
    CLSID_TF_CategoryMgr, CLSID_TF_InputProcessorProfiles, ITfCategoryMgr,
    ITfInputProcessorProfileMgr, ITfInputProcessorProfiles, GUID_TFCAT_DISPLAYATTRIBUTEPROVIDER,
    GUID_TFCAT_TIPCAP_COMLESS, GUID_TFCAT_TIPCAP_IMMERSIVESUPPORT,
    GUID_TFCAT_TIPCAP_INPUTMODECOMPARTMENT, GUID_TFCAT_TIPCAP_SYSTRAYSUPPORT,
    GUID_TFCAT_TIPCAP_UIELEMENTENABLED, GUID_TFCAT_TIP_KEYBOARD, TF_INPUTPROCESSORPROFILE,
    TF_PROFILETYPE_INPUTPROCESSOR,
};

use super::{dll_module, guid};
use crate::guids::{CLSID_TEXT_SERVICE, GUID_PROFILE};
use crate::registration::{
    clsid_key, com_server_values, utf16, Category, CATEGORIES, LANGID_JA_JP, PROFILE_DESCRIPTION,
};

fn category_guid(c: Category) -> GUID {
    match c {
        Category::TipKeyboard => GUID_TFCAT_TIP_KEYBOARD,
        Category::DisplayAttributeProvider => GUID_TFCAT_DISPLAYATTRIBUTEPROVIDER,
        Category::ImmersiveSupport => GUID_TFCAT_TIPCAP_IMMERSIVESUPPORT,
        Category::SystraySupport => GUID_TFCAT_TIPCAP_SYSTRAYSUPPORT,
        Category::UiElementEnabled => GUID_TFCAT_TIPCAP_UIELEMENTENABLED,
        Category::InputModeCompartment => GUID_TFCAT_TIPCAP_INPUTMODECOMPARTMENT,
        Category::ComLess => GUID_TFCAT_TIPCAP_COMLESS,
    }
}

fn dll_path() -> Result<String> {
    let mut buf = vec![0u16; MAX_PATH as usize];
    loop {
        let n = unsafe { GetModuleFileNameW(Some(dll_module()), &mut buf) } as usize;
        if n == 0 {
            return Err(Error::from_thread());
        }
        if n < buf.len() {
            return String::from_utf16(&buf[..n]).map_err(|_| Error::from(E_FAIL));
        }
        buf.resize(buf.len() * 2, 0);
    }
}

fn set_string(key: &str, name: Option<&str>, data: &str) -> Result<()> {
    unsafe {
        let mut hkey = HKEY::default();
        RegCreateKeyExW(
            HKEY_LOCAL_MACHINE,
            &HSTRING::from(key),
            None,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut hkey,
            None,
        )
        .ok()?;
        let bytes: Vec<u8> = data
            .encode_utf16()
            .chain(std::iter::once(0))
            .flat_map(u16::to_le_bytes)
            .collect();
        let name_h = name.map(HSTRING::from);
        let name_p = name_h
            .as_ref()
            .map_or(PCWSTR::null(), |h| PCWSTR(h.as_ptr()));
        let r = RegSetValueExW(hkey, name_p, None, REG_SZ, Some(&bytes)).ok();
        let c = RegCloseKey(hkey).ok();
        r.and(c)
    }
}

pub(super) fn register() -> Result<()> {
    let path = dll_path()?;
    for v in com_server_values(&path) {
        set_string(&v.key, v.name, &v.data)?;
    }
    let clsid = guid(CLSID_TEXT_SERVICE);
    unsafe {
        let profiles: ITfInputProcessorProfileMgr =
            CoCreateInstance(&CLSID_TF_InputProcessorProfiles, None, CLSCTX_INPROC_SERVER)?;
        // No icon resource yet: pass an empty icon file (the system shows a default).
        profiles.RegisterProfile(
            &clsid,
            LANGID_JA_JP,
            &guid(GUID_PROFILE),
            &utf16(PROFILE_DESCRIPTION),
            &[],
            0,
            HKL::default(),
            0,
            true,
            0,
        )?;
        let cats: ITfCategoryMgr =
            CoCreateInstance(&CLSID_TF_CategoryMgr, None, CLSCTX_INPROC_SERVER)?;
        for c in CATEGORIES {
            cats.RegisterCategory(&clsid, &category_guid(c), &clsid)?;
        }
    }
    Ok(())
}

/// Remove everything `register` created. Continues after individual failures and returns the
/// first error, so that one missing item does not leave the rest behind.
/// Whether TSF still knows our language profile. A 32-bit and a 64-bit DLL share one TSF
/// registration, so the second `DllUnregisterServer` must find nothing left and succeed.
unsafe fn tsf_profile_registered(mgr: &ITfInputProcessorProfileMgr) -> bool {
    let mut profile = TF_INPUTPROCESSORPROFILE::default();
    mgr.GetProfile(
        TF_PROFILETYPE_INPUTPROCESSOR,
        LANGID_JA_JP,
        &guid(CLSID_TEXT_SERVICE),
        &guid(GUID_PROFILE),
        HKL::default(),
        &mut profile,
    )
    .is_ok()
}

/// Remove everything `register` created. Continues after individual failures and returns the
/// first error, so that one failing item does not leave the rest behind. Idempotent: running it
/// when the TSF registration is already gone only removes the COM keys.
pub(super) fn unregister() -> Result<()> {
    let clsid = guid(CLSID_TEXT_SERVICE);
    let mut first_err: Option<Error> = None;
    let mut note = |r: Result<()>| {
        if let Err(e) = r {
            first_err.get_or_insert(e);
        }
    };
    unsafe {
        let mgr: Result<ITfInputProcessorProfileMgr> =
            CoCreateInstance(&CLSID_TF_InputProcessorProfiles, None, CLSCTX_INPROC_SERVER);
        match mgr {
            Ok(mgr) if tsf_profile_registered(&mgr) => {
                match CoCreateInstance::<_, ITfCategoryMgr>(
                    &CLSID_TF_CategoryMgr,
                    None,
                    CLSCTX_INPROC_SERVER,
                ) {
                    Ok(cats) => {
                        for c in CATEGORIES {
                            note(cats.UnregisterCategory(&clsid, &category_guid(c), &clsid));
                        }
                    }
                    Err(e) => note(Err(e)),
                }
                note(mgr.UnregisterProfile(&clsid, LANGID_JA_JP, &guid(GUID_PROFILE), 0));
                // Remove the text service itself (HKLM\SOFTWARE\Microsoft\CTF\TIP\{CLSID}).
                note(
                    mgr.cast::<ITfInputProcessorProfiles>()
                        .and_then(|p| p.Unregister(&clsid)),
                );
            }
            Ok(_) => {} // already removed (e.g. by the other-bitness DLL)
            Err(e) => note(Err(e)),
        }
        // RegDeleteTreeW removes the values and subkeys of the key but not the key itself;
        // RegDeleteKeyW then removes the (now empty) {CLSID} key.
        let key = HSTRING::from(clsid_key());
        let rc = RegDeleteTreeW(HKEY_LOCAL_MACHINE, &key);
        if rc != ERROR_FILE_NOT_FOUND {
            note(rc.ok());
        }
        let rc = RegDeleteKeyW(HKEY_LOCAL_MACHINE, &key);
        if rc != ERROR_FILE_NOT_FOUND {
            note(rc.ok());
        }
    }
    match first_err {
        Some(e) => Err(e),
        None => Ok(()),
    }
}
