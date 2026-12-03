//! Turning a server [`CompositionState`] into TSF edits and display attributes.
//!
//! TSF ranges are measured in UTF-16 code units (ACP), while the protocol's cursor counts Unicode
//! scalar values, so all offsets are converted here.

use kotoscope_protocol::{CompositionState, Segment};

use crate::guids::{GUID_ATTR_CONVERTED, GUID_ATTR_INPUT, GUID_ATTR_TARGET_CONVERTED};

/// Display attribute kinds (mapped to `TF_DISPLAYATTRIBUTE.bAttr`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AttrKind {
    /// Raw kana being typed (`TF_ATTR_INPUT`).
    Input,
    /// Focused segment during conversion (`TF_ATTR_TARGET_CONVERTED`).
    TargetConverted,
    /// Other converted segments (`TF_ATTR_CONVERTED`).
    Converted,
}

/// Underline style (`TF_DA_LINESTYLE`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineStyle {
    Solid,
    Dot,
}

/// Static description of one display attribute.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AttrInfo {
    pub kind: AttrKind,
    pub guid: u128,
    pub description: &'static str,
    pub line_style: LineStyle,
    pub bold_line: bool,
    /// `TF_DA_ATTR_INFO` value.
    pub tf_attr: i32,
}

pub const ALL_ATTRS: [AttrKind; 3] = [
    AttrKind::Input,
    AttrKind::TargetConverted,
    AttrKind::Converted,
];

pub fn attr_info(kind: AttrKind) -> AttrInfo {
    match kind {
        AttrKind::Input => AttrInfo {
            kind,
            guid: GUID_ATTR_INPUT,
            description: "KotoScope: input",
            line_style: LineStyle::Dot,
            bold_line: false,
            tf_attr: 0, // TF_ATTR_INPUT
        },
        AttrKind::TargetConverted => AttrInfo {
            kind,
            guid: GUID_ATTR_TARGET_CONVERTED,
            description: "KotoScope: target converted",
            line_style: LineStyle::Solid,
            bold_line: true,
            tf_attr: 1, // TF_ATTR_TARGET_CONVERTED
        },
        AttrKind::Converted => AttrInfo {
            kind,
            guid: GUID_ATTR_CONVERTED,
            description: "KotoScope: converted",
            line_style: LineStyle::Solid,
            bold_line: false,
            tf_attr: 2, // TF_ATTR_CONVERTED
        },
    }
}

pub fn attr_by_guid(guid: u128) -> Option<AttrInfo> {
    ALL_ATTRS
        .into_iter()
        .map(attr_info)
        .find(|a| a.guid == guid)
}

pub fn segment_kind(seg: &Segment) -> AttrKind {
    match (seg.converted, seg.focused) {
        (true, true) => AttrKind::TargetConverted,
        (true, false) => AttrKind::Converted,
        (false, _) => AttrKind::Input,
    }
}

/// A run of the preedit with one attribute, in UTF-16 offsets `[start, end)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub start: u32,
    pub end: u32,
    pub kind: AttrKind,
}

/// Preedit text with attribute spans and caret, ready for TSF.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreeditLayout {
    pub text: String,
    pub utf16_len: u32,
    pub spans: Vec<Span>,
    /// Caret position in UTF-16 units.
    pub caret: u32,
}

fn utf16_len(s: &str) -> u32 {
    s.encode_utf16().count() as u32
}

/// UTF-16 offset of the `scalar_index`-th Unicode scalar of `text` (clamped to the end).
pub fn scalar_to_utf16(text: &str, scalar_index: u32) -> u32 {
    text.chars()
        .take(scalar_index as usize)
        .map(|c| c.len_utf16() as u32)
        .sum()
}

/// Layout of the preedit, or `None` when there is no composition.
pub fn preedit_layout(state: &CompositionState) -> Option<PreeditLayout> {
    let text = state.preedit();
    if text.is_empty() {
        return None;
    }
    let mut spans: Vec<Span> = Vec::new();
    let mut pos = 0u32;
    for seg in &state.segments {
        let len = utf16_len(&seg.text);
        if len == 0 {
            continue;
        }
        let kind = segment_kind(seg);
        match spans.last_mut() {
            // Merge adjacent runs with the same attribute (fewer TSF property ranges).
            Some(last) if last.kind == kind && last.end == pos => last.end = pos + len,
            _ => spans.push(Span {
                start: pos,
                end: pos + len,
                kind,
            }),
        }
        pos += len;
    }
    Some(PreeditLayout {
        caret: scalar_to_utf16(&text, state.cursor).min(pos),
        utf16_len: pos,
        text,
        spans,
    })
}

/// What the edit session has to do for one server response.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditPlan {
    /// Text to insert and finalize (replacing the current composition, if any).
    pub commit: Option<String>,
    /// Composition to show afterwards; `None` = end/clear the composition.
    pub preedit: Option<PreeditLayout>,
}

pub fn plan_edit(state: &CompositionState) -> EditPlan {
    EditPlan {
        commit: state.commit.clone().filter(|c| !c.is_empty()),
        preedit: preedit_layout(state),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seg(text: &str, converted: bool, focused: bool) -> Segment {
        Segment {
            text: text.into(),
            reading: text.into(),
            focused,
            converted,
        }
    }

    #[test]
    fn segment_attributes() {
        assert_eq!(segment_kind(&seg("か", false, false)), AttrKind::Input);
        assert_eq!(segment_kind(&seg("か", false, true)), AttrKind::Input);
        assert_eq!(
            segment_kind(&seg("蚊", true, true)),
            AttrKind::TargetConverted
        );
        assert_eq!(segment_kind(&seg("蚊", true, false)), AttrKind::Converted);
    }

    #[test]
    fn attr_table_is_consistent() {
        for k in ALL_ATTRS {
            let a = attr_info(k);
            assert_eq!(a.kind, k);
            assert_eq!(attr_by_guid(a.guid), Some(a));
        }
        assert_eq!(attr_by_guid(0), None);
        assert_eq!(attr_info(AttrKind::Input).line_style, LineStyle::Dot);
        assert!(attr_info(AttrKind::TargetConverted).bold_line);
    }

    #[test]
    fn layout_uses_utf16_offsets_and_merges_runs() {
        let state = CompositionState {
            consumed: true,
            segments: vec![
                seg("𠮷野家", true, true), // 𠮷 is a surrogate pair
                seg("で", true, false),
                seg("を", true, false),
                seg("たべ", false, false),
            ],
            cursor: 7,
            ..Default::default()
        };
        let l = preedit_layout(&state).unwrap();
        assert_eq!(l.text, "𠮷野家でをたべ");
        assert_eq!(l.utf16_len, 8);
        assert_eq!(
            l.spans,
            vec![
                Span {
                    start: 0,
                    end: 4,
                    kind: AttrKind::TargetConverted
                },
                Span {
                    start: 4,
                    end: 6,
                    kind: AttrKind::Converted
                },
                Span {
                    start: 6,
                    end: 8,
                    kind: AttrKind::Input
                },
            ]
        );
        assert_eq!(l.caret, 8);
    }

    #[test]
    fn caret_inside_surrogate_text() {
        assert_eq!(scalar_to_utf16("𠮷a", 1), 2);
        assert_eq!(scalar_to_utf16("𠮷a", 0), 0);
        assert_eq!(scalar_to_utf16("𠮷a", 99), 3);
        let state = CompositionState {
            segments: vec![seg("あ𠮷", false, false)],
            cursor: 1,
            ..Default::default()
        };
        assert_eq!(preedit_layout(&state).unwrap().caret, 1);
    }

    #[test]
    fn empty_composition_has_no_layout() {
        assert_eq!(preedit_layout(&CompositionState::default()), None);
        let s = CompositionState {
            segments: vec![seg("", false, false)],
            ..Default::default()
        };
        assert_eq!(preedit_layout(&s), None);
    }

    #[test]
    fn plan_commit_then_new_preedit() {
        let s = CompositionState {
            consumed: true,
            commit: Some("変換".into()),
            segments: vec![seg("k", false, false)],
            cursor: 1,
            ..Default::default()
        };
        let p = plan_edit(&s);
        assert_eq!(p.commit.as_deref(), Some("変換"));
        assert_eq!(p.preedit.unwrap().text, "k");
    }

    #[test]
    fn plan_cancel_clears_composition() {
        let p = plan_edit(&CompositionState {
            consumed: true,
            commit: Some(String::new()),
            ..Default::default()
        });
        assert_eq!(
            p,
            EditPlan {
                commit: None,
                preedit: None
            }
        );
    }
}
