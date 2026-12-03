//! Windows virtual-key → [`kotoscope_protocol::Key`] mapping.
//!
//! The Win32 layer supplies the virtual key, the modifier state (`GetKeyState`) and the character
//! the active keyboard layout produces for the key (`ToUnicodeEx`), so this table is
//! layout-independent and testable on any OS.

use kotoscope_protocol::{Key, KeyEvent, Modifiers};

// Virtual-key codes (WinUser.h).
pub const VK_BACK: u16 = 0x08;
pub const VK_TAB: u16 = 0x09;
pub const VK_RETURN: u16 = 0x0D;
pub const VK_SHIFT: u16 = 0x10;
pub const VK_CONTROL: u16 = 0x11;
pub const VK_MENU: u16 = 0x12;
pub const VK_CAPITAL: u16 = 0x14;
/// 半角/全角 (Kanji) key.
pub const VK_KANJI: u16 = 0x19;
pub const VK_ESCAPE: u16 = 0x1B;
/// 変換 key.
pub const VK_CONVERT: u16 = 0x1C;
/// 無変換 key.
pub const VK_NONCONVERT: u16 = 0x1D;
pub const VK_SPACE: u16 = 0x20;
pub const VK_PRIOR: u16 = 0x21;
pub const VK_NEXT: u16 = 0x22;
pub const VK_END: u16 = 0x23;
pub const VK_HOME: u16 = 0x24;
pub const VK_LEFT: u16 = 0x25;
pub const VK_UP: u16 = 0x26;
pub const VK_RIGHT: u16 = 0x27;
pub const VK_DOWN: u16 = 0x28;
pub const VK_DELETE: u16 = 0x2E;
pub const VK_LWIN: u16 = 0x5B;
pub const VK_RWIN: u16 = 0x5C;
pub const VK_F6: u16 = 0x75;
pub const VK_F7: u16 = 0x76;
pub const VK_F8: u16 = 0x77;
pub const VK_F9: u16 = 0x78;
pub const VK_F10: u16 = 0x79;
pub const VK_LSHIFT: u16 = 0xA0;
pub const VK_RMENU: u16 = 0xA5;
pub const VK_PACKET: u16 = 0xE7;
/// 英数 key (JIS, IME on).
pub const VK_DBE_ALPHANUMERIC: u16 = 0xF0;
/// カタカナ key.
pub const VK_DBE_KATAKANA: u16 = 0xF1;
/// ひらがな key.
pub const VK_DBE_HIRAGANA: u16 = 0xF2;
/// 半角/全角 sent as OEM_AUTO / OEM_ENLW by the JIS keyboard driver.
pub const VK_OEM_AUTO: u16 = 0xF3;
pub const VK_OEM_ENLW: u16 = 0xF4;

/// Keys that only change modifier / lock state.
pub fn is_modifier_only(vk: u16) -> bool {
    matches!(
        vk,
        VK_SHIFT | VK_CONTROL | VK_MENU | VK_CAPITAL | VK_LWIN | VK_RWIN | VK_LSHIFT..=VK_RMENU
    )
}

/// Keys that turn the IME on/off or switch modes; they are forwarded to the engine even while the
/// keyboard is closed (direct input), so the user can turn Japanese input back on.
pub fn is_mode_key(key: Key) -> bool {
    matches!(key, Key::ToggleInputMode | Key::Kana | Key::Eisu)
}

/// Map a key press. `ch` is the character the layout produces for this key with the current
/// modifier state (`None` for dead keys / non-character keys). Returns `None` for keys the engine
/// never needs (modifiers, 無変換, touch-keyboard packets): those always go to the application.
pub fn map_key(vk: u16, modifiers: Modifiers, ch: Option<char>) -> Option<KeyEvent> {
    if is_modifier_only(vk) {
        return None;
    }
    let named = match vk {
        VK_BACK => Some(Key::Backspace),
        VK_TAB => Some(Key::Tab),
        VK_RETURN => Some(Key::Enter),
        VK_ESCAPE => Some(Key::Escape),
        // 変換 behaves like Space (start conversion / next candidate) in Japanese IMEs.
        VK_SPACE | VK_CONVERT => Some(Key::Space),
        VK_PRIOR => Some(Key::PageUp),
        VK_NEXT => Some(Key::PageDown),
        VK_END => Some(Key::End),
        VK_HOME => Some(Key::Home),
        VK_LEFT => Some(Key::Left),
        VK_UP => Some(Key::Up),
        VK_RIGHT => Some(Key::Right),
        VK_DOWN => Some(Key::Down),
        VK_DELETE => Some(Key::Delete),
        VK_F6 => Some(Key::F6),
        VK_F7 => Some(Key::F7),
        VK_F8 => Some(Key::F8),
        VK_F9 => Some(Key::F9),
        VK_F10 => Some(Key::F10),
        VK_KANJI | VK_OEM_AUTO | VK_OEM_ENLW => Some(Key::ToggleInputMode),
        VK_DBE_ALPHANUMERIC => Some(Key::Eisu),
        VK_DBE_HIRAGANA | VK_DBE_KATAKANA => Some(Key::Kana),
        VK_NONCONVERT | VK_PACKET => return None,
        _ => None,
    };
    if let Some(key) = named {
        return Some(KeyEvent { key, modifiers });
    }
    let printable = ch.filter(|c| !c.is_control());
    match printable {
        // AltGr (reported as Ctrl+Alt) producing a character: plain character input.
        Some(c) if modifiers.ctrl && modifiers.alt => Some(KeyEvent {
            key: Key::Char(c),
            modifiers: Modifiers {
                ctrl: false,
                alt: false,
                ..modifiers
            },
        }),
        Some(c) if !modifiers.ctrl && !modifiers.alt => Some(KeyEvent {
            key: Key::Char(c),
            modifiers,
        }),
        // Shortcuts (Ctrl+A, Alt+1, ...): report the base key so the engine can decide; it
        // normally answers consumed=false and the application receives the shortcut.
        _ if (modifiers.ctrl || modifiers.alt)
            && (matches!(vk, 0x30..=0x39) || matches!(vk, 0x41..=0x5A)) =>
        {
            Some(KeyEvent {
                key: Key::Char((vk as u8).to_ascii_lowercase() as char),
                modifiers,
            })
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m() -> Modifiers {
        Modifiers::default()
    }

    #[test]
    fn printable_characters_come_from_the_layout() {
        assert_eq!(
            map_key(0x4B, m(), Some('k')),
            Some(KeyEvent {
                key: Key::Char('k'),
                modifiers: m()
            })
        );
        let shift = Modifiers { shift: true, ..m() };
        assert_eq!(map_key(0x4B, shift, Some('K')).unwrap().key, Key::Char('K'));
        // JIS layout: Shift+2 is '"', the table must not assume US.
        assert_eq!(map_key(0x32, shift, Some('"')).unwrap().key, Key::Char('"'));
        // OEM minus key → '-' (長音 in romaji input)
        assert_eq!(map_key(0xBD, m(), Some('-')).unwrap().key, Key::Char('-'));
    }

    #[test]
    fn named_keys() {
        let cases = [
            (VK_BACK, Key::Backspace),
            (VK_TAB, Key::Tab),
            (VK_RETURN, Key::Enter),
            (VK_ESCAPE, Key::Escape),
            (VK_SPACE, Key::Space),
            (VK_CONVERT, Key::Space),
            (VK_PRIOR, Key::PageUp),
            (VK_NEXT, Key::PageDown),
            (VK_HOME, Key::Home),
            (VK_END, Key::End),
            (VK_LEFT, Key::Left),
            (VK_RIGHT, Key::Right),
            (VK_UP, Key::Up),
            (VK_DOWN, Key::Down),
            (VK_DELETE, Key::Delete),
            (VK_F6, Key::F6),
            (VK_F7, Key::F7),
            (VK_F8, Key::F8),
            (VK_F9, Key::F9),
            (VK_F10, Key::F10),
            (VK_KANJI, Key::ToggleInputMode),
            (VK_OEM_AUTO, Key::ToggleInputMode),
            (VK_OEM_ENLW, Key::ToggleInputMode),
            (VK_DBE_ALPHANUMERIC, Key::Eisu),
            (VK_DBE_HIRAGANA, Key::Kana),
            (VK_DBE_KATAKANA, Key::Kana),
        ];
        for (vk, key) in cases {
            // Named keys ignore whatever character ToUnicode reported (e.g. '\r', ' ').
            assert_eq!(
                map_key(vk, m(), Some(' ')).map(|e| e.key),
                Some(key),
                "vk {vk:#x}"
            );
        }
    }

    #[test]
    fn modifiers_are_preserved_on_named_keys() {
        let shift = Modifiers { shift: true, ..m() };
        assert_eq!(map_key(VK_LEFT, shift, None).unwrap().modifiers, shift);
    }

    #[test]
    fn modifier_only_and_ignored_keys_are_not_mapped() {
        for vk in [
            VK_SHIFT,
            VK_CONTROL,
            VK_MENU,
            VK_CAPITAL,
            VK_LWIN,
            VK_RWIN,
            VK_LSHIFT,
            0xA1,
            0xA2,
            0xA3,
            0xA4,
            VK_RMENU,
            VK_NONCONVERT,
            VK_PACKET,
        ] {
            assert_eq!(map_key(vk, m(), None), None, "vk {vk:#x}");
        }
        // F1 and other unmapped keys without a character
        assert_eq!(map_key(0x70, m(), None), None);
    }

    #[test]
    fn control_characters_are_not_chars() {
        let ctrl = Modifiers { ctrl: true, ..m() };
        // Ctrl+A: ToUnicode yields U+0001; we report the base letter with ctrl set.
        assert_eq!(
            map_key(0x41, ctrl, Some('\u{1}')),
            Some(KeyEvent {
                key: Key::Char('a'),
                modifiers: ctrl
            })
        );
        // Ctrl + OEM key without a printable char → not mapped.
        assert_eq!(map_key(0xBA, ctrl, Some('\u{1d}')), None);
        // DEL (0x7f) from some layouts is a control char.
        assert_eq!(map_key(0x99, m(), Some('\u{7f}')), None);
    }

    #[test]
    fn altgr_produces_plain_characters() {
        let altgr = Modifiers {
            ctrl: true,
            alt: true,
            ..m()
        };
        assert_eq!(
            map_key(0x45, altgr, Some('€')),
            Some(KeyEvent {
                key: Key::Char('€'),
                modifiers: m()
            })
        );
    }

    #[test]
    fn mode_keys() {
        assert!(is_mode_key(Key::ToggleInputMode));
        assert!(is_mode_key(Key::Kana));
        assert!(is_mode_key(Key::Eisu));
        assert!(!is_mode_key(Key::Space));
    }
}
