//! UILess candidate list (`ITfCandidateListUIElement`).
//!
//! Applications in UILess mode (typically full-screen games) draw candidates themselves: TSF calls
//! `BeginUIElement`, and if it returns `pbShow = FALSE` the TIP must not draw its own window.
//! This element exposes the server's candidate list read-only. `ITfCandidateListUIElementBehavior`
//! (selection / finalize from the application) is not implemented yet because the protocol has no
//! "select candidate N" request (see README: request to the engine owner).

use std::cell::RefCell;
use std::rc::Rc;

use kotoscope_protocol::CandidateWindow as Candidates;
use windows::core::{implement, Result, BSTR, GUID};
use windows::Win32::Foundation::{E_FAIL, E_INVALIDARG, E_NOTIMPL};
use windows::Win32::UI::TextServices::{
    ITfCandidateListUIElement, ITfCandidateListUIElement_Impl, ITfDocumentMgr, ITfUIElement_Impl,
    TF_CLUIE_COUNT, TF_CLUIE_CURRENTPAGE, TF_CLUIE_DOCUMENTMGR, TF_CLUIE_PAGEINDEX,
    TF_CLUIE_SELECTION, TF_CLUIE_STRING,
};
use windows_core::BOOL;

use super::{guid, ObjectToken};
use crate::candidates::{page_starts, PAGE_SIZE};
use crate::guids::GUID_CANDIDATE_UI;

#[derive(Default)]
pub(super) struct ElementData {
    pub(super) candidates: Option<Candidates>,
    pub(super) document: Option<ITfDocumentMgr>,
    pub(super) shown: bool,
}

pub(super) type SharedElementData = Rc<RefCell<ElementData>>;

#[implement(ITfCandidateListUIElement)]
pub(super) struct CandidateListElement {
    data: SharedElementData,
    _token: ObjectToken,
}

impl CandidateListElement {
    pub(super) fn create(data: SharedElementData) -> ITfCandidateListUIElement {
        Self {
            data,
            _token: ObjectToken::new(),
        }
        .into()
    }
}

impl ITfUIElement_Impl for CandidateListElement_Impl {
    fn GetDescription(&self) -> Result<BSTR> {
        Ok(BSTR::from("KotoScope candidates"))
    }
    fn GetGUID(&self) -> Result<GUID> {
        Ok(guid(GUID_CANDIDATE_UI))
    }
    fn Show(&self, show: BOOL) -> Result<()> {
        self.data.borrow_mut().shown = show.as_bool();
        Ok(())
    }
    fn IsShown(&self) -> Result<BOOL> {
        Ok(self.data.borrow().shown.into())
    }
}

impl ITfCandidateListUIElement_Impl for CandidateListElement_Impl {
    fn GetUpdatedFlags(&self) -> Result<u32> {
        // Every update replaces the whole list.
        Ok(TF_CLUIE_DOCUMENTMGR
            | TF_CLUIE_COUNT
            | TF_CLUIE_SELECTION
            | TF_CLUIE_STRING
            | TF_CLUIE_PAGEINDEX
            | TF_CLUIE_CURRENTPAGE)
    }
    fn GetDocumentMgr(&self) -> Result<ITfDocumentMgr> {
        self.data
            .borrow()
            .document
            .clone()
            .ok_or_else(|| E_FAIL.into())
    }
    fn GetCount(&self) -> Result<u32> {
        Ok(self
            .data
            .borrow()
            .candidates
            .as_ref()
            .map_or(0, |c| c.items.len() as u32))
    }
    fn GetSelection(&self) -> Result<u32> {
        Ok(self
            .data
            .borrow()
            .candidates
            .as_ref()
            .map_or(0, |c| c.selected))
    }
    fn GetString(&self, index: u32) -> Result<BSTR> {
        let d = self.data.borrow();
        d.candidates
            .as_ref()
            .and_then(|c| c.items.get(index as usize))
            .map(|c| BSTR::from(c.surface.as_str()))
            .ok_or_else(|| E_INVALIDARG.into())
    }
    fn GetPageIndex(&self, pindex: *mut u32, size: u32, page_count: *mut u32) -> Result<()> {
        let total = self
            .data
            .borrow()
            .candidates
            .as_ref()
            .map_or(0, |c| c.items.len());
        let starts = page_starts(total);
        if page_count.is_null() {
            return Err(E_INVALIDARG.into());
        }
        unsafe { *page_count = starts.len() as u32 };
        if !pindex.is_null() {
            for (i, s) in starts.iter().take(size as usize).enumerate() {
                unsafe { *pindex.add(i) = *s };
            }
        }
        Ok(())
    }
    fn SetPageIndex(&self, _pindex: *const u32, _count: u32) -> Result<()> {
        // Paging is fixed (PAGE_SIZE) and driven by the server.
        Err(E_NOTIMPL.into())
    }
    fn GetCurrentPage(&self) -> Result<u32> {
        Ok(self
            .data
            .borrow()
            .candidates
            .as_ref()
            .map_or(0, |c| c.selected / PAGE_SIZE as u32))
    }
}
