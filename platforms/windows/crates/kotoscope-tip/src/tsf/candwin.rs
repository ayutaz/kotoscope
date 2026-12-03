//! Candidate window drawn by the TIP itself (Win32 + GDI).
//!
//! IME requirements (research 1.2): owned popup whose owner is `ITfContextView::GetWnd`
//! (fallback `GetFocus()`), `EVENT_OBJECT_IME_SHOW/HIDE/CHANGE` via `NotifyWinEvent`, no DPI
//! awareness declaration by the IME. Not yet done: UIA AutomationId `IME_Candidate_Window` and
//! InputPane avoidance (see README "既知の制限").

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Once;

use windows::core::{w, Result, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateSolidBrush, DeleteObject, EndPaint, FillRect, GetDC, GetStockObject,
    GetSysColor, GetSysColorBrush, GetTextExtentPoint32W, GetTextMetricsW, InvalidateRect,
    ReleaseDC, SelectObject, SetBkMode, SetTextColor, TextOutW, COLOR_HIGHLIGHT,
    COLOR_HIGHLIGHTTEXT, COLOR_WINDOW, COLOR_WINDOWTEXT, DEFAULT_GUI_FONT, HDC, PAINTSTRUCT,
    TEXTMETRICW, TRANSPARENT,
};
use windows::Win32::UI::Accessibility::NotifyWinEvent;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, IsWindow, LoadCursorW, RegisterClassExW,
    SetWindowPos, ShowWindow, CHILDID_SELF, CS_IME, EVENT_OBJECT_IME_CHANGE, EVENT_OBJECT_IME_HIDE,
    EVENT_OBJECT_IME_SHOW, HWND_TOPMOST, IDC_ARROW, MA_NOACTIVATE, OBJID_CLIENT, SWP_NOACTIVATE,
    SWP_SHOWWINDOW, SW_HIDE, WM_MOUSEACTIVATE, WM_PAINT, WNDCLASSEXW, WS_BORDER, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

use super::{debug_log, dll_module};
use crate::candidates::CandidatePage;

const CLASS_NAME: PCWSTR = w!("KotoScopeCandidateWindow");
const PADDING: i32 = 4;

thread_local! {
    /// Page shown by each candidate window of this (apartment) thread.
    static PAGES: RefCell<HashMap<isize, CandidatePage>> = RefCell::new(HashMap::new());
}

fn register_class() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| unsafe {
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_IME,
            lpfnWndProc: Some(wndproc),
            hInstance: dll_module().into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: CLASS_NAME,
            ..Default::default()
        };
        if RegisterClassExW(&wc) == 0 {
            debug_log(&format!(
                "RegisterClassExW failed: {}",
                windows::core::Error::from_thread()
            ));
        }
    });
}

fn line(row: &crate::candidates::CandidateRow) -> Vec<u16> {
    let mut s = format!("{} {}", row.label, row.text);
    if let Some(a) = &row.annotation {
        s.push_str(&format!("  [{a}]"));
    }
    s.encode_utf16().collect()
}

fn footer(page: &CandidatePage) -> Vec<u16> {
    format!("{}/{}", page.selected + 1, page.total)
        .encode_utf16()
        .collect()
}

unsafe fn row_height(hdc: HDC) -> i32 {
    let mut tm = TEXTMETRICW::default();
    if GetTextMetricsW(hdc, &mut tm).as_bool() {
        tm.tmHeight + tm.tmExternalLeading + 2
    } else {
        18
    }
}

unsafe fn paint(hwnd: HWND) {
    let mut ps = PAINTSTRUCT::default();
    let hdc = BeginPaint(hwnd, &mut ps);
    let page = PAGES.with(|p| p.borrow().get(&(hwnd.0 as isize)).cloned());
    if let Some(page) = page {
        let old = SelectObject(hdc, GetStockObject(DEFAULT_GUI_FONT));
        SetBkMode(hdc, TRANSPARENT);
        let h = row_height(hdc);
        FillRect(hdc, &ps.rcPaint, GetSysColorBrush(COLOR_WINDOW));
        let mut y = PADDING;
        for (i, row) in page.rows.iter().enumerate() {
            let text = line(row);
            if i == page.selected_row {
                let r = RECT {
                    left: 0,
                    top: y - 1,
                    right: ps.rcPaint.right.max(2000),
                    bottom: y + h - 1,
                };
                let brush = CreateSolidBrush(COLORREF(GetSysColor(COLOR_HIGHLIGHT)));
                FillRect(hdc, &r, brush);
                let _ = DeleteObject(brush.into());
                SetTextColor(hdc, COLORREF(GetSysColor(COLOR_HIGHLIGHTTEXT)));
            } else {
                SetTextColor(hdc, COLORREF(GetSysColor(COLOR_WINDOWTEXT)));
            }
            let _ = TextOutW(hdc, PADDING, y, &text);
            y += h;
        }
        SetTextColor(hdc, COLORREF(GetSysColor(COLOR_WINDOWTEXT)));
        let _ = TextOutW(hdc, PADDING, y, &footer(&page));
        SelectObject(hdc, old);
    }
    let _ = EndPaint(hwnd, &ps);
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            paint(hwnd);
            LRESULT(0)
        }
        // Never take focus away from the application.
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

/// One candidate window per text service instance.
pub(super) struct CandidateWindow {
    hwnd: Option<HWND>,
    visible: bool,
}

impl CandidateWindow {
    pub(super) fn new() -> Self {
        Self {
            hwnd: None,
            visible: false,
        }
    }

    fn ensure(&mut self, owner: Option<HWND>) -> Result<HWND> {
        if let Some(h) = self.hwnd {
            // Destroyed together with its owner window: forget it and create a new one.
            if unsafe { IsWindow(Some(h)) }.as_bool() {
                return Ok(h);
            }
            PAGES.with(|p| p.borrow_mut().remove(&(h.0 as isize)));
            self.hwnd = None;
            self.visible = false;
        }
        register_class();
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
                CLASS_NAME,
                PCWSTR::null(),
                WS_POPUP | WS_BORDER,
                0,
                0,
                1,
                1,
                owner,
                None,
                Some(dll_module().into()),
                None,
            )?
        };
        self.hwnd = Some(hwnd);
        Ok(hwnd)
    }

    /// Show `page` below `anchor` (screen coordinates of the composition text).
    pub(super) fn show(
        &mut self,
        page: CandidatePage,
        anchor: RECT,
        owner: Option<HWND>,
    ) -> Result<()> {
        let hwnd = self.ensure(owner)?;
        let (w, h) = unsafe {
            let hdc = GetDC(Some(hwnd));
            let old = SelectObject(hdc, GetStockObject(DEFAULT_GUI_FONT));
            let rh = row_height(hdc);
            let mut width = 0;
            for row in &page.rows {
                let t = line(row);
                let mut sz = Default::default();
                if GetTextExtentPoint32W(hdc, &t, &mut sz).as_bool() {
                    width = width.max(sz.cx);
                }
            }
            SelectObject(hdc, old);
            ReleaseDC(Some(hwnd), hdc);
            (
                width + PADDING * 2 + 2,
                rh * (page.rows.len() as i32 + 1) + PADDING * 2,
            )
        };
        PAGES.with(|p| p.borrow_mut().insert(hwnd.0 as isize, page));
        unsafe {
            SetWindowPos(
                hwnd,
                Some(HWND_TOPMOST),
                anchor.left,
                anchor.bottom + 2,
                w,
                h,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            )?;
            let _ = InvalidateRect(Some(hwnd), None, true);
            let event = if self.visible {
                EVENT_OBJECT_IME_CHANGE
            } else {
                EVENT_OBJECT_IME_SHOW
            };
            NotifyWinEvent(event, hwnd, OBJID_CLIENT.0, CHILDID_SELF as i32);
        }
        self.visible = true;
        Ok(())
    }

    pub(super) fn hide(&mut self) {
        if let (Some(hwnd), true) = (self.hwnd, self.visible) {
            unsafe {
                let _ = ShowWindow(hwnd, SW_HIDE);
                NotifyWinEvent(
                    EVENT_OBJECT_IME_HIDE,
                    hwnd,
                    OBJID_CLIENT.0,
                    CHILDID_SELF as i32,
                );
            }
            self.visible = false;
        }
    }

    pub(super) fn destroy(&mut self) {
        self.hide();
        if let Some(hwnd) = self.hwnd.take() {
            PAGES.with(|p| p.borrow_mut().remove(&(hwnd.0 as isize)));
            if !unsafe { IsWindow(Some(hwnd)) }.as_bool() {
                return; // already destroyed with its owner
            }
            if let Err(e) = unsafe { DestroyWindow(hwnd) } {
                debug_log(&format!("DestroyWindow(candidate) failed: {e}"));
            }
        }
    }
}
