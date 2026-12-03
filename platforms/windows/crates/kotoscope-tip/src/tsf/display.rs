//! `ITfDisplayAttributeInfo` / `IEnumTfDisplayAttributeInfo` for the three preedit attributes.

use std::cell::Cell;

use windows::core::{implement, Result, BSTR, GUID};
use windows::Win32::Foundation::{E_INVALIDARG, E_NOTIMPL, E_POINTER, S_FALSE};
use windows::Win32::UI::TextServices::{
    IEnumTfDisplayAttributeInfo, IEnumTfDisplayAttributeInfo_Impl, ITfDisplayAttributeInfo,
    ITfDisplayAttributeInfo_Impl, TF_CT_NONE, TF_DA_ATTR_INFO, TF_DA_COLOR, TF_DISPLAYATTRIBUTE,
    TF_LS_DOT, TF_LS_SOLID,
};

use super::{guid, ObjectToken};
use crate::composition::{attr_by_guid, attr_info, AttrInfo, AttrKind, LineStyle, ALL_ATTRS};

pub(super) fn tf_attribute(a: &AttrInfo) -> TF_DISPLAYATTRIBUTE {
    let none = TF_DA_COLOR {
        r#type: TF_CT_NONE,
        ..Default::default()
    };
    TF_DISPLAYATTRIBUTE {
        crText: none,
        crBk: none,
        lsStyle: match a.line_style {
            LineStyle::Solid => TF_LS_SOLID,
            LineStyle::Dot => TF_LS_DOT,
        },
        fBoldLine: a.bold_line.into(),
        crLine: none,
        bAttr: TF_DA_ATTR_INFO(a.tf_attr),
    }
}

#[implement(ITfDisplayAttributeInfo)]
pub(super) struct DisplayAttributeInfo {
    info: AttrInfo,
    _token: ObjectToken,
}

impl DisplayAttributeInfo {
    pub(super) fn new(kind: AttrKind) -> Self {
        Self {
            info: attr_info(kind),
            _token: ObjectToken::new(),
        }
    }

    pub(super) fn for_guid(g: &GUID) -> Result<ITfDisplayAttributeInfo> {
        let a = attr_by_guid(g.to_u128()).ok_or(windows::core::Error::from(E_INVALIDARG))?;
        Ok(Self::new(a.kind).into())
    }
}

impl ITfDisplayAttributeInfo_Impl for DisplayAttributeInfo_Impl {
    fn GetGUID(&self) -> Result<GUID> {
        Ok(guid(self.info.guid))
    }
    fn GetDescription(&self) -> Result<BSTR> {
        Ok(BSTR::from(self.info.description))
    }
    fn GetAttributeInfo(&self, pda: *mut TF_DISPLAYATTRIBUTE) -> Result<()> {
        if pda.is_null() {
            return Err(E_POINTER.into());
        }
        unsafe { *pda = tf_attribute(&self.info) };
        Ok(())
    }
    fn SetAttributeInfo(&self, _pda: *const TF_DISPLAYATTRIBUTE) -> Result<()> {
        // Attributes are fixed; user customisation is not supported.
        Err(E_NOTIMPL.into())
    }
    fn Reset(&self) -> Result<()> {
        Ok(())
    }
}

#[implement(IEnumTfDisplayAttributeInfo)]
pub(super) struct EnumDisplayAttributeInfo {
    index: Cell<usize>,
    _token: ObjectToken,
}

impl EnumDisplayAttributeInfo {
    pub(super) fn new(index: usize) -> Self {
        Self {
            index: Cell::new(index),
            _token: ObjectToken::new(),
        }
    }
}

impl IEnumTfDisplayAttributeInfo_Impl for EnumDisplayAttributeInfo_Impl {
    fn Clone(&self) -> Result<IEnumTfDisplayAttributeInfo> {
        Ok(EnumDisplayAttributeInfo::new(self.index.get()).into())
    }

    fn Next(
        &self,
        count: u32,
        out: *mut Option<ITfDisplayAttributeInfo>,
        fetched: *mut u32,
    ) -> Result<()> {
        if out.is_null() {
            return Err(E_POINTER.into());
        }
        let mut n = 0u32;
        while n < count && self.index.get() < ALL_ATTRS.len() {
            let info: ITfDisplayAttributeInfo =
                DisplayAttributeInfo::new(ALL_ATTRS[self.index.get()]).into();
            unsafe { out.add(n as usize).write(Some(info)) };
            self.index.set(self.index.get() + 1);
            n += 1;
        }
        if !fetched.is_null() {
            unsafe { *fetched = n };
        }
        if n == count {
            Ok(())
        } else {
            Err(windows::core::Error::from_hresult(S_FALSE))
        }
    }

    fn Reset(&self) -> Result<()> {
        self.index.set(0);
        Ok(())
    }

    fn Skip(&self, count: u32) -> Result<()> {
        let next = self.index.get() + count as usize;
        self.index.set(next.min(ALL_ATTRS.len()));
        if next <= ALL_ATTRS.len() {
            Ok(())
        } else {
            Err(windows::core::Error::from_hresult(S_FALSE))
        }
    }
}
