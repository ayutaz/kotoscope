//! Edit sessions and TSF range / compartment helpers.

use std::cell::RefCell;
use std::mem::ManuallyDrop;

use windows::core::{implement, Interface, Result, GUID};
use windows::Win32::Foundation::{E_FAIL, HWND, RECT};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::Variant::{VARIANT, VT_I4};
use windows::Win32::UI::TextServices::{
    ITfCompartment, ITfCompartmentMgr, ITfComposition, ITfCompositionSink, ITfContext,
    ITfContextComposition, ITfEditSession, ITfEditSession_Impl, ITfInputScope,
    ITfInsertAtSelection, ITfRange, GUID_COMPARTMENT_EMPTYCONTEXT,
    GUID_COMPARTMENT_KEYBOARD_DISABLED, GUID_PROP_ATTRIBUTE, GUID_PROP_INPUTSCOPE,
    INSERT_TEXT_AT_SELECTION_FLAGS, TF_AE_NONE, TF_ANCHOR_END, TF_ANCHOR_START,
    TF_CONTEXT_EDIT_CONTEXT_FLAGS, TF_DEFAULT_SELECTION, TF_IAS_QUERYONLY, TF_SELECTION,
    TF_SELECTIONSTYLE,
};
use windows_core::IUnknown;

use super::ObjectToken;
use crate::composition::{EditPlan, ALL_ATTRS};
use crate::field::{classify_context, FieldPolicy};

type SessionFn = Box<dyn FnOnce(u32) -> Result<()>>;

#[implement(ITfEditSession)]
struct EditSession {
    f: RefCell<Option<SessionFn>>,
    _token: ObjectToken,
}

impl ITfEditSession_Impl for EditSession_Impl {
    fn DoEditSession(&self, ec: u32) -> Result<()> {
        match self.f.borrow_mut().take() {
            Some(f) => f(ec),
            // TSF calls each session once; a second call is a contract violation.
            None => Err(E_FAIL.into()),
        }
    }
}

/// Request an edit session running `f` with the edit cookie.
pub(super) fn request(
    ctx: &ITfContext,
    tid: u32,
    flags: TF_CONTEXT_EDIT_CONTEXT_FLAGS,
    f: impl FnOnce(u32) -> Result<()> + 'static,
) -> Result<()> {
    let session: ITfEditSession = EditSession {
        f: RefCell::new(Some(Box::new(f))),
        _token: ObjectToken::new(),
    }
    .into();
    // Outer result: whether the request was accepted; inner HRESULT: the session's own result
    // (TF_S_ASYNC for queued async sessions, which `.ok()` treats as success).
    let hr = unsafe { ctx.RequestEditSession(tid, &session, flags)? };
    hr.ok()
}

fn utf16(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

/// `[start, end)` (UTF-16 offsets) inside `base`.
fn sub_range(ec: u32, base: &ITfRange, start: u32, end: u32) -> Result<ITfRange> {
    unsafe {
        let r = base.Clone()?;
        r.Collapse(ec, TF_ANCHOR_START)?;
        let mut moved = 0i32;
        r.ShiftEnd(ec, end as i32, &mut moved, std::ptr::null())?;
        r.ShiftStart(ec, start as i32, &mut moved, std::ptr::null())?;
        Ok(r)
    }
}

fn set_selection(ctx: &ITfContext, ec: u32, range: &ITfRange) -> Result<()> {
    let mut sel = TF_SELECTION {
        range: ManuallyDrop::new(Some(range.clone())),
        style: TF_SELECTIONSTYLE {
            ase: TF_AE_NONE,
            fInterimChar: false.into(),
        },
    };
    let r = unsafe { ctx.SetSelection(ec, std::slice::from_ref(&sel)) };
    unsafe { ManuallyDrop::drop(&mut sel.range) };
    r
}

/// Composition after applying a plan, plus where to put the candidate window.
pub(super) struct Applied {
    pub(super) composition: Option<ITfComposition>,
    pub(super) text_rect: Option<(HWND, RECT)>,
}

/// Apply `plan` to `ctx` inside a read/write edit session.
pub(super) fn apply_plan(
    ec: u32,
    ctx: &ITfContext,
    mut composition: Option<ITfComposition>,
    sink: &ITfCompositionSink,
    atoms: &[u32; 3],
    plan: &EditPlan,
) -> Result<Applied> {
    unsafe {
        let attr = ctx.GetProperty(&GUID_PROP_ATTRIBUTE)?;
        if let Some(commit) = &plan.commit {
            let text = utf16(commit);
            match composition.take() {
                Some(c) => {
                    let r = c.GetRange()?;
                    r.SetText(ec, 0, &text)?;
                    attr.Clear(ec, &r)?;
                    r.Collapse(ec, TF_ANCHOR_END)?;
                    set_selection(ctx, ec, &r)?;
                    c.EndComposition(ec)?;
                }
                None => {
                    let ins: ITfInsertAtSelection = ctx.cast()?;
                    let r =
                        ins.InsertTextAtSelection(ec, INSERT_TEXT_AT_SELECTION_FLAGS(0), &text)?;
                    r.Collapse(ec, TF_ANCHOR_END)?;
                    set_selection(ctx, ec, &r)?;
                }
            }
        }
        let Some(layout) = &plan.preedit else {
            if let Some(c) = composition.take() {
                let r = c.GetRange()?;
                r.SetText(ec, 0, &[])?;
                attr.Clear(ec, &r)?;
                c.EndComposition(ec)?;
            }
            return Ok(Applied {
                composition: None,
                text_rect: None,
            });
        };
        let c = match composition {
            Some(c) => c,
            None => {
                let ins: ITfInsertAtSelection = ctx.cast()?;
                let at = ins.InsertTextAtSelection(ec, TF_IAS_QUERYONLY, &[])?;
                let cc: ITfContextComposition = ctx.cast()?;
                cc.StartComposition(ec, &at, sink)?
            }
        };
        let r = c.GetRange()?;
        r.SetText(ec, 0, &utf16(&layout.text))?;
        attr.Clear(ec, &r)?;
        for span in &layout.spans {
            let atom = atoms[ALL_ATTRS.iter().position(|k| *k == span.kind).unwrap_or(0)];
            if atom == 0 {
                continue; // atoms unavailable (logged at activation)
            }
            let sr = sub_range(ec, &r, span.start, span.end)?;
            attr.SetValue(ec, &sr, &VARIANT::from(atom as i32))?;
        }
        let caret = sub_range(ec, &r, layout.caret, layout.caret)?;
        set_selection(ctx, ec, &caret)?;
        let text_rect = text_ext(ec, ctx, &r);
        Ok(Applied {
            composition: Some(c),
            text_rect,
        })
    }
}

/// Screen rectangle of `range` and the view's window (for the candidate window).
fn text_ext(ec: u32, ctx: &ITfContext, range: &ITfRange) -> Option<(HWND, RECT)> {
    unsafe {
        let view = ctx.GetActiveView().ok()?;
        let mut rect = RECT::default();
        let mut clipped = Default::default();
        view.GetTextExt(ec, range, &mut rect, &mut clipped).ok()?;
        let hwnd = view.GetWnd().unwrap_or_default();
        Some((hwnd, rect))
    }
}

/// End `composition` keeping its text (server lost / focus moved / deactivation).
pub(super) fn finalize(ec: u32, ctx: &ITfContext, composition: &ITfComposition) -> Result<()> {
    unsafe {
        let attr = ctx.GetProperty(&GUID_PROP_ATTRIBUTE)?;
        let r = composition.GetRange()?;
        attr.Clear(ec, &r)?;
        r.Collapse(ec, TF_ANCHOR_END)?;
        set_selection(ctx, ec, &r)?;
        composition.EndComposition(ec)
    }
}

/// Insert finalized text at the selection (used for commit text that could not be applied
/// through the normal key path).
pub(super) fn insert_text(ec: u32, ctx: &ITfContext, text: &str) -> Result<()> {
    unsafe {
        let ins: ITfInsertAtSelection = ctx.cast()?;
        let r = ins.InsertTextAtSelection(ec, INSERT_TEXT_AT_SELECTION_FLAGS(0), &utf16(text))?;
        r.Collapse(ec, TF_ANCHOR_END)?;
        set_selection(ctx, ec, &r)
    }
}

pub(super) fn compartment(owner: &impl Interface, id: &GUID) -> Result<ITfCompartment> {
    let mgr: ITfCompartmentMgr = owner.cast()?;
    unsafe { mgr.GetCompartment(id) }
}

/// `VT_I4` value of a compartment; `None` if unset (`VT_EMPTY`).
pub(super) fn read_i32(c: &ITfCompartment) -> Result<Option<i32>> {
    let v = unsafe { c.GetValue()? };
    if v.vt() == VT_I4 {
        Ok(Some(unsafe { v.Anonymous.Anonymous.Anonymous.lVal }))
    } else {
        Ok(None)
    }
}

pub(super) fn write_i32(c: &ITfCompartment, tid: u32, value: i32) -> Result<()> {
    unsafe { c.SetValue(tid, &VARIANT::from(value)) }
}

fn context_flag(ctx: &ITfContext, id: &GUID) -> bool {
    compartment(ctx, id)
        .and_then(|c| read_i32(&c))
        .map(|v| v.unwrap_or(0) != 0)
        .unwrap_or(false)
}

/// Input scopes at the selection. `Ok(vec![])` when the application declares none.
fn input_scopes(ec: u32, ctx: &ITfContext) -> Result<Vec<i32>> {
    unsafe {
        let mut sel = [TF_SELECTION::default()];
        let mut fetched = 0u32;
        ctx.GetSelection(ec, TF_DEFAULT_SELECTION, &mut sel, &mut fetched)?;
        let range = ManuallyDrop::take(&mut sel[0].range);
        let range = match (fetched, range) {
            (1, Some(r)) => r,
            _ => return Err(E_FAIL.into()),
        };
        let prop = ctx.GetAppProperty(&GUID_PROP_INPUTSCOPE)?;
        let value = prop.GetValue(ec, &range)?;
        if value.is_empty() {
            return Ok(Vec::new());
        }
        let unk = IUnknown::try_from(&value)?;
        let scope: ITfInputScope = unk.cast()?;
        let mut ptr = std::ptr::null_mut();
        let mut count = 0u32;
        scope.GetInputScopes(&mut ptr, &mut count)?;
        let out = if ptr.is_null() {
            Vec::new()
        } else {
            let v = std::slice::from_raw_parts(ptr, count as usize)
                .iter()
                .map(|s| s.0)
                .collect();
            CoTaskMemFree(Some(ptr.cast()));
            v
        };
        Ok(out)
    }
}

/// Classify the focused field (read-only edit session).
pub(super) fn classify(ec: u32, ctx: &ITfContext) -> (FieldPolicy, Option<windows::core::Error>) {
    let disabled = context_flag(ctx, &GUID_COMPARTMENT_KEYBOARD_DISABLED);
    let empty = context_flag(ctx, &GUID_COMPARTMENT_EMPTYCONTEXT);
    match input_scopes(ec, ctx) {
        Ok(scopes) => (classify_context(disabled, empty, Some(&scopes)), None),
        Err(e) => (classify_context(disabled, empty, None), Some(e)),
    }
}
