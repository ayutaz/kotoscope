//! Identifiers of the KotoScope text service. Generated once for KotoScope; never reuse them
//! for another product and never change them (they are persisted in the registry).

/// CLSID of the text input processor COM class.
pub const CLSID_TEXT_SERVICE: u128 = 0xC9C9590E_086F_4659_938E_83448A93A5C1;
/// Language profile GUID (ja-JP).
pub const GUID_PROFILE: u128 = 0xB34EE3C8_8809_42D9_ADA8_91DA94B86129;
/// Display attribute: raw kana input (not yet converted).
pub const GUID_ATTR_INPUT: u128 = 0xF21AD1A7_49DA_474D_BA8A_5933900920D6;
/// Display attribute: the focused, converted segment.
pub const GUID_ATTR_TARGET_CONVERTED: u128 = 0x521C968A_1619_435B_B5B2_7321CECF2CC0;
/// Display attribute: converted segments without focus.
pub const GUID_ATTR_CONVERTED: u128 = 0x8B62FE84_66B1_498B_AE29_89CAF86B6FEF;

/// `ITfUIElement::GetGUID` of the candidate list UI element.
pub const GUID_CANDIDATE_UI: u128 = 0x02C9906A_30DC_4E00_929C_B23AD332BF1E;

/// Registry form `{XXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXX}` (upper case).
pub fn guid_string(g: u128) -> String {
    format!(
        "{{{:08X}-{:04X}-{:04X}-{:04X}-{:012X}}}",
        (g >> 96) as u32,
        (g >> 80) as u16,
        (g >> 64) as u16,
        (g >> 48) as u16,
        g & 0xFFFF_FFFF_FFFF
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guid_strings_match_registry_format() {
        assert_eq!(
            guid_string(CLSID_TEXT_SERVICE),
            "{C9C9590E-086F-4659-938E-83448A93A5C1}"
        );
        assert_eq!(
            guid_string(GUID_PROFILE),
            "{B34EE3C8-8809-42D9-ADA8-91DA94B86129}"
        );
        assert_eq!(guid_string(1), "{00000000-0000-0000-0000-000000000001}");
    }

    #[test]
    fn guids_are_distinct() {
        let all = [
            CLSID_TEXT_SERVICE,
            GUID_PROFILE,
            GUID_ATTR_INPUT,
            GUID_ATTR_TARGET_CONVERTED,
            GUID_ATTR_CONVERTED,
            GUID_CANDIDATE_UI,
        ];
        for (i, a) in all.iter().enumerate() {
            for b in &all[i + 1..] {
                assert_ne!(a, b);
            }
        }
    }
}
