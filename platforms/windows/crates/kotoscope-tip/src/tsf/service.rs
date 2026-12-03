//! The text service COM object.
//!
//! Re-entrancy rule: never hold the `RefCell` borrow of [`State`] across a TSF call that can call
//! back into this object (edit sessions, compartment writes, UI element calls).

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

use kotoscope_protocol::{
    CandidateWindow as Candidates, CompositionState, KeyEvent, Request, Response,
};
use kotoscope_win_ipc::win::PipeConnector;
use kotoscope_win_ipc::{Client, IpcError};
use windows::core::{implement, Interface, Ref, Result, GUID};
use windows::Win32::Foundation::{HWND, LPARAM, MAX_PATH, RECT, WPARAM};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::System::LibraryLoader::GetModuleFileNameW;
use windows::Win32::UI::Input::KeyboardAndMouse::GetFocus;
use windows::Win32::UI::TextServices::{
    CLSID_TF_CategoryMgr, IEnumTfDisplayAttributeInfo, ITfCategoryMgr, ITfCompartmentEventSink,
    ITfCompartmentEventSink_Impl, ITfComposition, ITfCompositionSink, ITfCompositionSink_Impl,
    ITfContext, ITfDisplayAttributeInfo, ITfDisplayAttributeProvider,
    ITfDisplayAttributeProvider_Impl, ITfDocumentMgr, ITfKeyEventSink, ITfKeyEventSink_Impl,
    ITfKeystrokeMgr, ITfSource, ITfTextInputProcessorEx, ITfTextInputProcessorEx_Impl,
    ITfTextInputProcessor_Impl, ITfThreadMgr, ITfThreadMgrEventSink, ITfThreadMgrEventSink_Impl,
    ITfUIElementMgr, GUID_COMPARTMENT_KEYBOARD_INPUTMODE_CONVERSION,
    GUID_COMPARTMENT_KEYBOARD_OPENCLOSE, GUID_PROP_ATTRIBUTE, TF_ES_ASYNCDONTCARE, TF_ES_READ,
    TF_ES_READWRITE, TF_ES_SYNC, TF_TMAE_SECUREMODE,
};
use windows_core::{IUnknown, IUnknownImpl, BOOL};

use super::candwin::CandidateWindow;
use super::display::{DisplayAttributeInfo, EnumDisplayAttributeInfo};
use super::edit::{self, compartment, read_i32, write_i32};
use super::uielement::{CandidateListElement, ElementData, SharedElementData};
use super::{debug_log, guid, keys, ObjectToken};
use crate::app::{exe_name_from_path, set_context_request};
use crate::candidates::page_of;
use crate::composition::{attr_info, plan_edit, ALL_ATTRS};
use crate::field::FieldPolicy;
use crate::keyflow::{Engine, Gate, KeyFlow, PassReason};
use crate::mode::{Compartments, ExternalChange, ModeSync};
use kotoscope_protocol::InputMode;

const CLIENT_NAME: &str = concat!("kotoscope-tip/", env!("CARGO_PKG_VERSION"));

/// Engine used when no pipe client exists (e.g. the user SID could not be read).
struct NoClient;

impl Engine for NoClient {
    fn call(&mut self, _: &Request, _: Instant) -> std::result::Result<Response, IpcError> {
        Err(IpcError::Internal(
            "pipe client unavailable in this process",
        ))
    }
}

struct UiElement {
    id: u32,
    show: bool,
}

struct State {
    thread_mgr: Option<ITfThreadMgr>,
    tid: u32,
    secure_mode: bool,
    thread_sink_cookie: Option<u32>,
    compartment_sinks: Vec<(ITfSource, u32)>,
    key_sink_advised: bool,
    composition: Option<ITfComposition>,
    client: Option<Client<PipeConnector>>,
    flow: KeyFlow,
    field: FieldPolicy,
    open: bool,
    /// True while we write the keyboard compartments ourselves (their OnChange is ignored).
    writing_compartments: bool,
    mode: ModeSync,
    app: Option<String>,
    atoms: [u32; 3],
    text_rect: Option<(HWND, RECT)>,
    window: CandidateWindow,
    element_data: SharedElementData,
    element: Option<UiElement>,
}

impl State {
    fn new() -> Self {
        Self {
            thread_mgr: None,
            tid: 0,
            secure_mode: false,
            thread_sink_cookie: None,
            compartment_sinks: Vec::new(),
            key_sink_advised: false,
            composition: None,
            client: None,
            flow: KeyFlow::new(),
            field: FieldPolicy::UNKNOWN,
            open: true,
            writing_compartments: false,
            // The server starts in hiragana mode (protocol default).
            mode: ModeSync::new(InputMode::Hiragana),
            app: None,
            atoms: [0; 3],
            text_rect: None,
            window: CandidateWindow::new(),
            element_data: Rc::new(RefCell::new(ElementData::default())),
            element: None,
        }
    }

    fn gate(&self) -> Gate {
        Gate {
            secure_mode: self.secure_mode,
            open: self.open,
            field: self.field,
        }
    }
}

#[implement(
    ITfTextInputProcessorEx,
    ITfKeyEventSink,
    ITfThreadMgrEventSink,
    ITfCompositionSink,
    ITfDisplayAttributeProvider,
    ITfCompartmentEventSink
)]
pub(crate) struct TextService {
    st: RefCell<State>,
    _token: ObjectToken,
}

impl TextService {
    pub(crate) fn create() -> IUnknown {
        TextService {
            st: RefCell::new(State::new()),
            _token: ObjectToken::new(),
        }
        .into()
    }
}

fn log_pass(reason: &PassReason) {
    match reason {
        PassReason::Server(IpcError::Unavailable { .. })
        | PassReason::SecureMode
        | PassReason::DirectField
        | PassReason::KeyboardClosed
        | PassReason::Unmapped
        | PassReason::NotConsumed => {}
        other => debug_log(&format!("key passed to application: {other:?}")),
    }
}

fn exe_name() -> Option<String> {
    let mut buf = vec![0u16; MAX_PATH as usize * 4];
    let n = unsafe { GetModuleFileNameW(None, &mut buf) } as usize;
    if n == 0 || n >= buf.len() {
        return None;
    }
    exe_name_from_path(&String::from_utf16_lossy(&buf[..n]))
}

fn register_attr_atoms() -> Result<[u32; 3]> {
    let cats: ITfCategoryMgr =
        unsafe { CoCreateInstance(&CLSID_TF_CategoryMgr, None, CLSCTX_INPROC_SERVER)? };
    let mut atoms = [0u32; 3];
    for (i, kind) in ALL_ATTRS.iter().enumerate() {
        atoms[i] = unsafe { cats.RegisterGUID(&guid(attr_info(*kind).guid))? };
    }
    Ok(atoms)
}

impl TextService_Impl {
    fn this<I: Interface>(&self) -> I
    where
        TextService_Impl: windows_core::ComObjectInterface<I>,
    {
        self.to_object().to_interface()
    }

    fn activate(&self, tm: &ITfThreadMgr, tid: u32, flags: u32) -> Result<()> {
        let secure = flags & TF_TMAE_SECUREMODE != 0;
        let client = if secure {
            None // never talk to the server from the secure desktop
        } else {
            match PipeConnector::for_current_user() {
                Ok(c) => Some(Client::new(c, CLIENT_NAME)),
                Err(e) => {
                    debug_log(&format!("pipe client unavailable: {e}"));
                    None
                }
            }
        };
        let atoms = register_attr_atoms().unwrap_or_else(|e| {
            debug_log(&format!("display attributes unavailable: {e}"));
            [0; 3]
        });
        {
            let mut st = self.st.borrow_mut();
            st.thread_mgr = Some(tm.clone());
            st.tid = tid;
            st.secure_mode = secure;
            st.client = client;
            st.app = exe_name();
            st.atoms = atoms;
        }
        unsafe {
            let source: ITfSource = tm.cast()?;
            let cookie = source.AdviseSink(
                &ITfThreadMgrEventSink::IID,
                &self.this::<ITfThreadMgrEventSink>(),
            )?;
            self.st.borrow_mut().thread_sink_cookie = Some(cookie);

            let keystrokes: ITfKeystrokeMgr = tm.cast()?;
            keystrokes.AdviseKeyEventSink(tid, &self.this::<ITfKeyEventSink>(), true)?;
            self.st.borrow_mut().key_sink_advised = true;

            for id in [
                GUID_COMPARTMENT_KEYBOARD_OPENCLOSE,
                GUID_COMPARTMENT_KEYBOARD_INPUTMODE_CONVERSION,
            ] {
                let c = compartment(tm, &id)?;
                let src: ITfSource = c.cast()?;
                let cookie = src.AdviseSink(
                    &ITfCompartmentEventSink::IID,
                    &self.this::<ITfCompartmentEventSink>(),
                )?;
                self.st.borrow_mut().compartment_sinks.push((src, cookie));
            }
        }
        let current = self.read_compartments(tm)?;
        self.st.borrow_mut().open = current.open;
        // Bring the server to the compartments' mode (e.g. the keyboard starts closed).
        self.on_compartments(current);
        let focus = unsafe { tm.GetFocus() }.ok();
        self.on_focus(focus);
        Ok(())
    }

    fn deactivate(&self) -> Result<()> {
        let mut first_err: Option<windows::core::Error> = None;
        if let Err(e) = self.finalize_composition(None, TF_ES_SYNC | TF_ES_READWRITE) {
            debug_log(&format!("finalizing composition on deactivate failed: {e}"));
        }
        self.hide_candidates();
        let (tm, tid, thread_cookie, comp_sinks, key_sink) = {
            let mut st = self.st.borrow_mut();
            st.window.destroy();
            (
                st.thread_mgr.take(),
                st.tid,
                st.thread_sink_cookie.take(),
                std::mem::take(&mut st.compartment_sinks),
                std::mem::replace(&mut st.key_sink_advised, false),
            )
        };
        let mut note = |r: Result<()>| {
            if let Err(e) = r {
                first_err.get_or_insert(e);
            }
        };
        for (src, cookie) in comp_sinks {
            note(unsafe { src.UnadviseSink(cookie) });
        }
        if let Some(tm) = &tm {
            if key_sink {
                note(
                    tm.cast::<ITfKeystrokeMgr>()
                        .and_then(|k| unsafe { k.UnadviseKeyEventSink(tid) }),
                );
            }
            if let Some(cookie) = thread_cookie {
                note(
                    tm.cast::<ITfSource>()
                        .and_then(|s| unsafe { s.UnadviseSink(cookie) }),
                );
            }
        }
        *self.st.borrow_mut() = State::new();
        match first_err {
            Some(e) => Err(e),
            None => Ok(()),
        }
    }

    fn read_compartments(&self, tm: &ITfThreadMgr) -> Result<Compartments> {
        let open = read_i32(&compartment(tm, &GUID_COMPARTMENT_KEYBOARD_OPENCLOSE)?)?;
        let conv = read_i32(&compartment(
            tm,
            &GUID_COMPARTMENT_KEYBOARD_INPUTMODE_CONVERSION,
        )?)?;
        Ok(Compartments {
            open: open.unwrap_or(0) != 0,
            conversion: conv.unwrap_or(0) as u32,
        })
    }

    fn write_compartments(&self, c: Compartments) -> Result<()> {
        let (tm, tid) = {
            let st = self.st.borrow();
            (st.thread_mgr.clone(), st.tid)
        };
        let Some(tm) = tm else { return Ok(()) };
        // Each write fires OnChange synchronously; the intermediate state (one compartment
        // written, the other not yet) must not be interpreted as a user action.
        self.st.borrow_mut().writing_compartments = true;
        let r = (|| {
            write_i32(
                &compartment(&tm, &GUID_COMPARTMENT_KEYBOARD_INPUTMODE_CONVERSION)?,
                tid,
                c.conversion as i32,
            )?;
            write_i32(
                &compartment(&tm, &GUID_COMPARTMENT_KEYBOARD_OPENCLOSE)?,
                tid,
                c.open as i32,
            )
        })();
        let mut st = self.st.borrow_mut();
        st.writing_compartments = false;
        r?;
        st.open = c.open;
        Ok(())
    }

    /// The keyboard compartments changed (by the user via the tray, or by us).
    fn on_compartments(&self, c: Compartments) {
        let change = {
            let mut st = self.st.borrow_mut();
            st.open = c.open;
            st.mode.on_compartments_changed(c)
        };
        match change {
            ExternalChange::None => {}
            ExternalChange::Revert(back) => {
                if let Err(e) = self.write_compartments(back) {
                    debug_log(&format!("restoring compartments failed: {e}"));
                }
            }
            ExternalChange::SendKey(key) => {
                let event = KeyEvent {
                    key,
                    modifiers: Default::default(),
                };
                match self.call(&Request::Key { event }) {
                    Ok(Response::Composition { state }) if state.consumed => {
                        let ctx = self.focused_context();
                        if let Some(ctx) = ctx {
                            if let Err(e) = self.apply_state(
                                &ctx,
                                &state,
                                TF_ES_ASYNCDONTCARE | TF_ES_READWRITE,
                            ) {
                                debug_log(&format!("applying mode switch failed: {e}"));
                            }
                        } else {
                            self.after_apply(&state);
                        }
                    }
                    Ok(Response::Composition { .. }) => {}
                    Ok(other) => debug_log(&format!("mode key: unexpected response {other:?}")),
                    Err(e) => debug_log(&format!("mode key not delivered: {e}")),
                }
            }
        }
    }

    fn call(&self, req: &Request) -> std::result::Result<Response, IpcError> {
        let mut st = self.st.borrow_mut();
        if st.secure_mode {
            return Err(IpcError::Internal("secure mode"));
        }
        match st.client.as_mut() {
            Some(c) => c.call(req, Instant::now()),
            None => NoClient.call(req, Instant::now()),
        }
    }

    fn focused_context(&self) -> Option<ITfContext> {
        let tm = self.st.borrow().thread_mgr.clone()?;
        unsafe { tm.GetFocus().ok()?.GetTop().ok() }
    }

    /// Focus moved to `doc` (or nowhere): reclassify the field and tell the server.
    fn on_focus(&self, doc: Option<ITfDocumentMgr>) {
        let ctx = doc.and_then(|d| unsafe { d.GetTop() }.ok());
        let Some(ctx) = ctx else {
            self.st.borrow_mut().field = FieldPolicy::UNKNOWN;
            return;
        };
        let tid = self.st.borrow().tid;
        let this = self.to_object();
        let c2 = ctx.clone();
        let r = edit::request(&ctx, tid, TF_ES_ASYNCDONTCARE | TF_ES_READ, move |ec| {
            let (field, err) = edit::classify(ec, &c2);
            if let Some(e) = err {
                debug_log(&format!("input scope unavailable (field = Unknown): {e}"));
            }
            this.set_field(field);
            Ok(())
        });
        if let Err(e) = r {
            debug_log(&format!("field classification session refused: {e}"));
            self.set_field(FieldPolicy::UNKNOWN);
        }
    }

    fn set_field(&self, field: FieldPolicy) {
        let app = {
            let mut st = self.st.borrow_mut();
            st.field = field;
            st.app.clone()
        };
        match self.call(&set_context_request(app, field)) {
            Ok(Response::Ok) => {}
            Ok(other) => debug_log(&format!("SetContext: unexpected response {other:?}")),
            Err(IpcError::Unavailable { .. }) => {}
            Err(e) => debug_log(&format!("SetContext not delivered: {e}")),
        }
    }

    /// Apply a server state to the document, then mirror mode and candidates.
    fn apply_state(
        &self,
        ctx: &ITfContext,
        state: &CompositionState,
        flags: windows::Win32::UI::TextServices::TF_CONTEXT_EDIT_CONTEXT_FLAGS,
    ) -> Result<()> {
        let plan = plan_edit(state);
        let tid = self.st.borrow().tid;
        let this = self.to_object();
        let c2 = ctx.clone();
        let sink: ITfCompositionSink = self.this();
        let r = edit::request(ctx, tid, flags, move |ec| {
            let (comp, atoms) = {
                let st = this.st.borrow();
                (st.composition.clone(), st.atoms)
            };
            let applied = edit::apply_plan(ec, &c2, comp, &sink, &atoms, &plan);
            let mut st = this.st.borrow_mut();
            match applied {
                Ok(a) => {
                    st.composition = a.composition;
                    st.text_rect = a.text_rect;
                    Ok(())
                }
                Err(e) => {
                    // The document may hold a partial edit; forget our composition handle so the
                    // next key starts cleanly, and report the failure.
                    st.composition = None;
                    Err(e)
                }
            }
        });
        self.after_apply(state);
        r
    }

    fn after_apply(&self, state: &CompositionState) {
        let update = self.st.borrow_mut().mode.on_server_mode(state.mode);
        if let Some(c) = update {
            if let Err(e) = self.write_compartments(c) {
                debug_log(&format!("updating compartments failed: {e}"));
            }
        }
        self.update_candidates(state.candidates.as_ref());
    }

    /// End our composition keeping its text, in `ctx` (or the composition's own context).
    fn finalize_composition(
        &self,
        ctx: Option<&ITfContext>,
        flags: windows::Win32::UI::TextServices::TF_CONTEXT_EDIT_CONTEXT_FLAGS,
    ) -> Result<()> {
        let (comp, tid, carry) = {
            let mut st = self.st.borrow_mut();
            (st.composition.take(), st.tid, st.flow.reset())
        };
        let Some(comp) = comp else {
            if let Some(text) = carry {
                if let Some(ctx) = ctx.cloned().or_else(|| self.focused_context()) {
                    let c2 = ctx.clone();
                    return edit::request(&ctx, tid, flags, move |ec| {
                        edit::insert_text(ec, &c2, &text)
                    });
                }
                debug_log("unapplied commit text dropped: no context to insert into");
            }
            return Ok(());
        };
        let ctx = match ctx {
            Some(c) => c.clone(),
            None => unsafe { comp.GetRange()?.GetContext()? },
        };
        let c2 = ctx.clone();
        edit::request(&ctx, tid, flags, move |ec| {
            if let Some(text) = &carry {
                edit::insert_text(ec, &c2, text)?;
            }
            edit::finalize(ec, &c2, &comp)
        })
    }

    fn update_candidates(&self, candidates: Option<&Candidates>) {
        let Some(list) = candidates.filter(|c| !c.items.is_empty()) else {
            self.hide_candidates();
            return;
        };
        let (tm, data, existing) = {
            let st = self.st.borrow();
            (
                st.thread_mgr.clone(),
                st.element_data.clone(),
                st.element.as_ref().map(|e| (e.id, e.show)),
            )
        };
        {
            let mut d = data.borrow_mut();
            d.candidates = Some(list.clone());
            d.document = tm.as_ref().and_then(|t| unsafe { t.GetFocus() }.ok());
        }
        let ui_mgr = tm.as_ref().and_then(|t| t.cast::<ITfUIElementMgr>().ok());
        let show = match (existing, &ui_mgr) {
            (Some((id, show)), Some(mgr)) => {
                if let Err(e) = unsafe { mgr.UpdateUIElement(id) } {
                    debug_log(&format!("UpdateUIElement failed: {e}"));
                }
                show
            }
            (None, Some(mgr)) => {
                let element = CandidateListElement::create(data.clone());
                let mut show = BOOL::from(true);
                let mut id = 0u32;
                match unsafe { mgr.BeginUIElement(&element, &mut show, &mut id) } {
                    Ok(()) => {
                        data.borrow_mut().shown = show.as_bool();
                        self.st.borrow_mut().element = Some(UiElement {
                            id,
                            show: show.as_bool(),
                        });
                        show.as_bool()
                    }
                    Err(e) => {
                        debug_log(&format!("BeginUIElement failed, drawing own window: {e}"));
                        true
                    }
                }
            }
            (_, None) => true,
        };
        if !show {
            return; // UILess: the application draws the candidates.
        }
        let Some(page) = page_of(list) else { return };
        let mut st = self.st.borrow_mut();
        let (owner, anchor) = match st.text_rect {
            Some((hwnd, rect)) if !hwnd.is_invalid() => (Some(hwnd), rect),
            Some((_, rect)) => (Some(unsafe { GetFocus() }), rect),
            None => (Some(unsafe { GetFocus() }), RECT::default()),
        };
        if let Err(e) = st.window.show(page, anchor, owner) {
            debug_log(&format!("candidate window failed: {e}"));
        }
    }

    fn hide_candidates(&self) {
        let (tm, element) = {
            let mut st = self.st.borrow_mut();
            st.window.hide();
            st.element_data.borrow_mut().candidates = None;
            (st.thread_mgr.clone(), st.element.take())
        };
        if let (Some(tm), Some(el)) = (tm, element) {
            match tm.cast::<ITfUIElementMgr>() {
                Ok(mgr) => {
                    if let Err(e) = unsafe { mgr.EndUIElement(el.id) } {
                        debug_log(&format!("EndUIElement failed: {e}"));
                    }
                }
                Err(e) => debug_log(&format!("ITfUIElementMgr unavailable: {e}")),
            }
        }
    }
}

impl ITfTextInputProcessor_Impl for TextService_Impl {
    fn Activate(&self, ptim: Ref<ITfThreadMgr>, tid: u32) -> Result<()> {
        self.ActivateEx(ptim, tid, 0)
    }

    fn Deactivate(&self) -> Result<()> {
        self.deactivate()
    }
}

impl ITfTextInputProcessorEx_Impl for TextService_Impl {
    fn ActivateEx(&self, ptim: Ref<ITfThreadMgr>, tid: u32, flags: u32) -> Result<()> {
        let tm = ptim.ok()?.clone();
        if let Err(e) = self.activate(&tm, tid, flags) {
            debug_log(&format!("ActivateEx failed: {e}"));
            if let Err(d) = self.deactivate() {
                debug_log(&format!("cleanup after failed activation failed: {d}"));
            }
            return Err(e);
        }
        Ok(())
    }
}

impl ITfKeyEventSink_Impl for TextService_Impl {
    fn OnSetFocus(&self, _foreground: BOOL) -> Result<()> {
        Ok(())
    }

    fn OnTestKeyDown(&self, _pic: Ref<ITfContext>, wparam: WPARAM, lparam: LPARAM) -> Result<BOOL> {
        let (vk, event) = keys::key_event(wparam, lparam);
        let d = {
            let mut guard = self.st.borrow_mut();
            let st = &mut *guard;
            let gate = st.gate();
            match st.client.as_mut() {
                Some(c) => st.flow.test_key_down(c, gate, vk, event, Instant::now()),
                None => st
                    .flow
                    .test_key_down(&mut NoClient, gate, vk, event, Instant::now()),
            }
        };
        if let Some(r) = &d.pass_reason {
            log_pass(r);
        }
        Ok(d.eat.into())
    }

    fn OnKeyDown(&self, pic: Ref<ITfContext>, wparam: WPARAM, lparam: LPARAM) -> Result<BOOL> {
        let (vk, event) = keys::key_event(wparam, lparam);
        let d = {
            let mut guard = self.st.borrow_mut();
            let st = &mut *guard;
            let gate = st.gate();
            match st.client.as_mut() {
                Some(c) => st.flow.key_down(c, gate, vk, event, Instant::now()),
                None => st
                    .flow
                    .key_down(&mut NoClient, gate, vk, event, Instant::now()),
            }
        };
        if let Some(r) = &d.pass_reason {
            log_pass(r);
        }
        let ctx = pic.ok().ok().cloned();
        if d.finalize {
            debug_log(&format!(
                "server lost while composing ({:?}); finalizing visible text",
                d.error
            ));
            if let Err(e) = self.finalize_composition(ctx.as_ref(), TF_ES_SYNC | TF_ES_READWRITE) {
                debug_log(&format!("finalize failed: {e}"));
            }
            self.hide_candidates();
        }
        if let (Some(state), Some(ctx)) = (&d.apply, &ctx) {
            if let Err(e) = self.apply_state(ctx, state, TF_ES_SYNC | TF_ES_READWRITE) {
                debug_log(&format!("applying composition failed: {e}"));
            }
        }
        Ok(d.eat.into())
    }

    fn OnTestKeyUp(&self, _pic: Ref<ITfContext>, wparam: WPARAM, _lparam: LPARAM) -> Result<BOOL> {
        Ok(self.st.borrow().flow.test_key_up(wparam.0 as u16).into())
    }

    fn OnKeyUp(&self, _pic: Ref<ITfContext>, wparam: WPARAM, _lparam: LPARAM) -> Result<BOOL> {
        Ok(self.st.borrow_mut().flow.key_up(wparam.0 as u16).into())
    }

    fn OnPreservedKey(&self, _pic: Ref<ITfContext>, _rguid: *const GUID) -> Result<BOOL> {
        // No preserved keys are registered.
        Ok(false.into())
    }
}

impl ITfThreadMgrEventSink_Impl for TextService_Impl {
    fn OnInitDocumentMgr(&self, _pdim: Ref<ITfDocumentMgr>) -> Result<()> {
        Ok(())
    }
    fn OnUninitDocumentMgr(&self, _pdim: Ref<ITfDocumentMgr>) -> Result<()> {
        Ok(())
    }
    fn OnSetFocus(&self, focus: Ref<ITfDocumentMgr>, _prev: Ref<ITfDocumentMgr>) -> Result<()> {
        let composing = self.st.borrow().composition.is_some();
        if composing {
            if let Err(e) = self.finalize_composition(None, TF_ES_ASYNCDONTCARE | TF_ES_READWRITE) {
                debug_log(&format!("finalize on focus change failed: {e}"));
            }
            match self.call(&Request::Reset) {
                Ok(_) | Err(IpcError::Unavailable { .. }) => {}
                Err(e) => debug_log(&format!("Reset not delivered: {e}")),
            }
        }
        self.hide_candidates();
        self.on_focus(focus.cloned());
        Ok(())
    }
    fn OnPushContext(&self, _pic: Ref<ITfContext>) -> Result<()> {
        Ok(())
    }
    fn OnPopContext(&self, _pic: Ref<ITfContext>) -> Result<()> {
        Ok(())
    }
}

impl ITfCompositionSink_Impl for TextService_Impl {
    fn OnCompositionTerminated(&self, ec: u32, comp: Ref<ITfComposition>) -> Result<()> {
        let carry = {
            let mut st = self.st.borrow_mut();
            st.composition = None;
            st.text_rect = None;
            st.flow.reset()
        };
        if let Ok(comp) = comp.ok() {
            if let Ok(range) = unsafe { comp.GetRange() } {
                if let Ok(ctx) = unsafe { range.GetContext() } {
                    if let Err(e) = unsafe { ctx.GetProperty(&GUID_PROP_ATTRIBUTE) }
                        .and_then(|p| unsafe { p.Clear(ec, &range) })
                    {
                        debug_log(&format!("clearing attributes failed: {e}"));
                    }
                    if let Some(text) = carry {
                        if let Err(e) = edit::insert_text(ec, &ctx, &text) {
                            debug_log(&format!("inserting carried commit failed: {e}"));
                        }
                    }
                }
            }
        }
        self.hide_candidates();
        // The application ended the composition: the server must drop its preedit too.
        match self.call(&Request::Reset) {
            Ok(_) | Err(IpcError::Unavailable { .. }) => {}
            Err(e) => debug_log(&format!("Reset not delivered: {e}")),
        }
        Ok(())
    }
}

impl ITfDisplayAttributeProvider_Impl for TextService_Impl {
    fn EnumDisplayAttributeInfo(&self) -> Result<IEnumTfDisplayAttributeInfo> {
        Ok(EnumDisplayAttributeInfo::new(0).into())
    }
    fn GetDisplayAttributeInfo(&self, guid: *const GUID) -> Result<ITfDisplayAttributeInfo> {
        if guid.is_null() {
            return Err(windows::Win32::Foundation::E_INVALIDARG.into());
        }
        DisplayAttributeInfo::for_guid(unsafe { &*guid })
    }
}

impl ITfCompartmentEventSink_Impl for TextService_Impl {
    fn OnChange(&self, rguid: *const GUID) -> Result<()> {
        if rguid.is_null() {
            return Ok(());
        }
        let id = unsafe { *rguid };
        if id != GUID_COMPARTMENT_KEYBOARD_OPENCLOSE
            && id != GUID_COMPARTMENT_KEYBOARD_INPUTMODE_CONVERSION
        {
            return Ok(());
        }
        let tm = {
            let st = self.st.borrow();
            if st.writing_compartments {
                return Ok(());
            }
            st.thread_mgr.clone()
        };
        let Some(tm) = tm else {
            return Ok(());
        };
        let c = self.read_compartments(&tm)?;
        self.on_compartments(c);
        Ok(())
    }
}
