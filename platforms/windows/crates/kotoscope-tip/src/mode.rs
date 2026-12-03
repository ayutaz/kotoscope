//! Input mode ↔ TSF keyboard compartments.
//!
//! `GUID_COMPARTMENT_KEYBOARD_OPENCLOSE` (open/closed) and
//! `GUID_COMPARTMENT_KEYBOARD_INPUTMODE_CONVERSION` (`TF_CONVERSIONMODE_*`, same values as
//! IMM32 `IME_CMODE_*`) are shown by the system's input indicator.
//!
//! The server owns the mode. The TIP mirrors the server's mode into the compartments and, when the
//! user changes the compartments from outside (tray indicator, another IME API), tells the server
//! with the matching mode key. [`ModeSync`] prevents feedback loops.

use kotoscope_protocol::{InputMode, Key};

pub const TF_CONVERSIONMODE_ALPHANUMERIC: u32 = 0x0000;
pub const TF_CONVERSIONMODE_NATIVE: u32 = 0x0001;
pub const TF_CONVERSIONMODE_KATAKANA: u32 = 0x0002;
pub const TF_CONVERSIONMODE_FULLSHAPE: u32 = 0x0008;
pub const TF_CONVERSIONMODE_ROMAN: u32 = 0x0010;

const HIRAGANA: u32 =
    TF_CONVERSIONMODE_NATIVE | TF_CONVERSIONMODE_FULLSHAPE | TF_CONVERSIONMODE_ROMAN;
const KATAKANA: u32 = HIRAGANA | TF_CONVERSIONMODE_KATAKANA;

/// Compartment values for a mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Compartments {
    pub open: bool,
    pub conversion: u32,
}

pub fn compartments_for(mode: InputMode) -> Compartments {
    match mode {
        InputMode::Hiragana => Compartments {
            open: true,
            conversion: HIRAGANA,
        },
        InputMode::Katakana => Compartments {
            open: true,
            conversion: KATAKANA,
        },
        // Closed keyboard; keep the Japanese conversion bits so re-opening shows hiragana.
        InputMode::Direct => Compartments {
            open: false,
            conversion: HIRAGANA,
        },
    }
}

pub fn mode_from_compartments(c: Compartments) -> InputMode {
    if !c.open || c.conversion & TF_CONVERSIONMODE_NATIVE == 0 {
        InputMode::Direct
    } else if c.conversion & TF_CONVERSIONMODE_KATAKANA != 0 {
        InputMode::Katakana
    } else {
        InputMode::Hiragana
    }
}

/// Keeps the compartments and the server's mode in sync without loops.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModeSync {
    server_mode: InputMode,
}

/// What the text service should do after a compartment changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExternalChange {
    /// Nothing to do (the change came from ourselves or matches the server).
    None,
    /// Send this key to the server to switch its mode.
    SendKey(Key),
    /// The protocol cannot express this switch; restore the compartments to the server's mode.
    Revert(Compartments),
}

impl ModeSync {
    pub fn new(server_mode: InputMode) -> Self {
        Self { server_mode }
    }

    pub fn server_mode(&self) -> InputMode {
        self.server_mode
    }

    /// The server reported `mode`; returns compartment values to write if they must change.
    pub fn on_server_mode(&mut self, mode: InputMode) -> Option<Compartments> {
        if mode == self.server_mode {
            return None;
        }
        self.server_mode = mode;
        Some(compartments_for(mode))
    }

    /// The compartments changed (possibly by us). Decide how to reach the server's mode.
    pub fn on_compartments_changed(&self, c: Compartments) -> ExternalChange {
        let wanted = mode_from_compartments(c);
        if wanted == self.server_mode {
            return ExternalChange::None;
        }
        match wanted {
            InputMode::Direct => ExternalChange::SendKey(Key::Eisu),
            InputMode::Hiragana if self.server_mode == InputMode::Direct => {
                ExternalChange::SendKey(Key::Kana)
            }
            // Hiragana↔Katakana has no protocol key (see README: request to the engine owner).
            _ => ExternalChange::Revert(compartments_for(self.server_mode)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_modes() {
        for m in [InputMode::Hiragana, InputMode::Katakana, InputMode::Direct] {
            assert_eq!(mode_from_compartments(compartments_for(m)), m);
        }
        assert_eq!(compartments_for(InputMode::Hiragana).conversion, 0x19);
        assert_eq!(compartments_for(InputMode::Katakana).conversion, 0x1B);
    }

    #[test]
    fn open_but_alphanumeric_is_direct() {
        assert_eq!(
            mode_from_compartments(Compartments {
                open: true,
                conversion: TF_CONVERSIONMODE_ALPHANUMERIC
            }),
            InputMode::Direct
        );
    }

    #[test]
    fn server_mode_updates_compartments_once() {
        let mut s = ModeSync::new(InputMode::Hiragana);
        assert_eq!(s.on_server_mode(InputMode::Hiragana), None);
        let c = s.on_server_mode(InputMode::Direct).unwrap();
        assert!(!c.open);
        // Our own write fires the compartment sink: must not echo back to the server.
        assert_eq!(s.on_compartments_changed(c), ExternalChange::None);
    }

    #[test]
    fn external_changes_map_to_mode_keys() {
        let s = ModeSync::new(InputMode::Hiragana);
        assert_eq!(
            s.on_compartments_changed(compartments_for(InputMode::Direct)),
            ExternalChange::SendKey(Key::Eisu)
        );
        let d = ModeSync::new(InputMode::Direct);
        assert_eq!(
            d.on_compartments_changed(compartments_for(InputMode::Hiragana)),
            ExternalChange::SendKey(Key::Kana)
        );
        assert_eq!(
            s.on_compartments_changed(compartments_for(InputMode::Katakana)),
            ExternalChange::Revert(compartments_for(InputMode::Hiragana))
        );
    }
}
