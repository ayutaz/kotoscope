//! Reading the keyboard state for [`crate::keymap::map_key`].

use kotoscope_protocol::{KeyEvent, Modifiers};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, GetKeyboardLayout, GetKeyboardState, ToUnicodeEx, VK_CONTROL, VK_LWIN, VK_MENU,
    VK_RWIN, VK_SHIFT,
};

use crate::keymap::map_key;

fn down(vk: u16) -> bool {
    // High bit set = key is down.
    (unsafe { GetKeyState(vk as i32) } as u16) & 0x8000 != 0
}

pub(super) fn modifiers() -> Modifiers {
    Modifiers {
        shift: down(VK_SHIFT.0),
        ctrl: down(VK_CONTROL.0),
        alt: down(VK_MENU.0),
        meta: down(VK_LWIN.0) || down(VK_RWIN.0),
    }
}

/// Character the active layout produces for this key, without changing dead-key state.
fn layout_char(vk: u16, lparam: LPARAM) -> Option<char> {
    let scan = ((lparam.0 >> 16) & 0xFF) as u32;
    let mut state = [0u8; 256];
    unsafe { GetKeyboardState(&mut state) }.ok()?;
    let mut buf = [0u16; 8];
    // Flag 0x4: do not change the keyboard state (Windows 10 1607+), so dead keys survive.
    let n = unsafe {
        ToUnicodeEx(
            vk as u32,
            scan,
            &state,
            &mut buf,
            0x4,
            Some(GetKeyboardLayout(0)),
        )
    };
    if n <= 0 {
        return None;
    }
    let mut it = char::decode_utf16(buf[..n as usize].iter().copied());
    let c = it.next()?.ok()?;
    // Ligature keys producing several characters are left to the application.
    if it.next().is_some() {
        return None;
    }
    Some(c)
}

pub(super) fn key_event(wparam: WPARAM, lparam: LPARAM) -> (u16, Option<KeyEvent>) {
    let vk = wparam.0 as u16;
    (vk, map_key(vk, modifiers(), layout_char(vk, lparam)))
}
