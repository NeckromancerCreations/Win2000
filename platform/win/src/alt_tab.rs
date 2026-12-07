//! Windows 2000's Alt+Tab switcher (`bevel_core::alt_tab`), in place of Windows 11's while
//! Bevel95's bar shows (`classic_alt_tab`). The keyboard hook (`keys.rs`) takes Alt+Tab and
//! tells the bar; the switcher lists the taskbar's windows front to back, the chosen one framed,
//! and brings it forward when Alt is let go. It never takes the focus.

use std::cell::RefCell;
use std::ptr::{null, null_mut};

use bevel_core::alt_tab::{self, Switcher};
use bevel_core::fb::{Framebuffer, Icon};
use bevel_core::scale::upscale;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{BeginPaint, EndPaint, InvalidateRect, PAINTSTRUCT};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, HWND_TOPMOST, MA_NOACTIVATE, SWP_NOACTIVATE, SWP_SHOWWINDOW,
    SendMessageTimeoutW, SetWindowPos, ICON_BIG, SMTO_ABORTIFHUNG, WM_ERASEBKGND, WM_GETICON, WM_MOUSEACTIVATE,
    WM_PAINT, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP, GCLP_HICON, GetClassLongPtrW, HICON,
};

use crate::bar::with_app;
use crate::log::log_win32;
use crate::util::{blit, rect_h, rect_w, wide};

pub const CLASS: &str = "Bevel95AltTab";

struct Open {
    hwnd: HWND,
    windows: Vec<HWND>,
    switcher: Switcher,
    scale: i32,
}

thread_local! {
    static OPEN: RefCell<Option<Open>> = const { RefCell::new(None) };
}

/// A window's 32×32 icon: its own large icon, its class's, else its program's.
fn big_icon(hwnd: HWND) -> Option<Icon> {
    let mut result = 0usize;
    // SAFETY: asking another program for its icon, giving up after 50 ms if it hangs; a
    // read-only class query.
    let handle = unsafe {
        let ok = SendMessageTimeoutW(hwnd, WM_GETICON, ICON_BIG as usize, 0, SMTO_ABORTIFHUNG, 50, &mut result);
        if ok != 0 && result != 0 { result } else { GetClassLongPtrW(hwnd, GCLP_HICON) }
    };
    if handle != 0 {
        return bevel_winkit::icon::icon_pixels_at(handle as HICON, 32);
    }
    bevel_winkit::shell::large_file_icon(&crate::window_list::program_path(hwnd))
}

/// Alt+Tab (`back`: with Shift): the switcher opens with the next window chosen (the last with
/// Shift), or, open, its choice moves on.
pub fn step(back: bool) {
    let moved = OPEN.with(|o| {
        let mut o = o.borrow_mut();
        let open = o.as_mut()?;
        open.switcher.step(back);
        Some(open.hwnd)
    });
    if let Some(hwnd) = moved {
        // SAFETY: our own window.
        unsafe { InvalidateRect(hwnd, null(), 0) };
        return;
    }
    // Front to back, as Windows lists them.
    let windows: Vec<HWND> = crate::window_list::taskbar_windows().into_iter().rev().collect();
    if windows.is_empty() {
        return;
    }
    let titles = windows.iter().map(|&h| crate::window_list::title(h)).collect();
    let icons = windows.iter().map(|&h| big_icon(h)).collect();
    let n = windows.len();
    let selected = if n == 1 { 0 } else if back { n - 1 } else { 1 };
    let switcher = Switcher { icons, titles, selected };
    let Some((scale, w, h, m)) = with_app(|app| {
        let (w, h) = alt_tab::size(&app.fonts(), n);
        (app.scale, w, h, app.monitor)
    }) else {
        return;
    };
    let (w, h) = (w * scale, h * scale);
    let (x, y) = (m.left + (rect_w(&m) - w) / 2, m.top + (rect_h(&m) - h) / 2);
    let class = wide(CLASS);
    // SAFETY: a registered class; shown without taking the focus.
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class.as_ptr(),
            null(),
            WS_POPUP,
            x,
            y,
            w,
            h,
            null_mut(),
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        )
    };
    if hwnd.is_null() {
        log_win32("CreateWindowExW(Alt+Tab)");
        return;
    }
    OPEN.with(|o| *o.borrow_mut() = Some(Open { hwnd, windows, switcher, scale }));
    // SAFETY: our own window.
    unsafe { SetWindowPos(hwnd, HWND_TOPMOST, x, y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW) };
}

/// Alt let go: the chosen window comes forward (`go`), or Esc: nothing does; the switcher closes.
pub fn finish(go: bool) {
    let Some(open) = OPEN.with(|o| o.borrow_mut().take()) else {
        return;
    };
    // SAFETY: our own window.
    unsafe { DestroyWindow(open.hwnd) };
    if go && let Some(&target) = open.windows.get(open.switcher.selected) {
        crate::window_list::activate(target);
    }
}

fn paint(hwnd: HWND) {
    let mut ps = PAINTSTRUCT::default();
    // SAFETY: paired BeginPaint/EndPaint on our own window.
    let hdc = unsafe { BeginPaint(hwnd, &mut ps) };
    OPEN.with(|o| {
        let o = o.borrow();
        let Some(open) = o.as_ref() else { return };
        with_app(|app| {
            let fonts = app.fonts();
            let (w, h) = alt_tab::size(&fonts, open.switcher.titles.len());
            let mut fb = Framebuffer::new(w, h, 0);
            alt_tab::paint(&mut fb, app.theme, &fonts, &open.switcher);
            let big = upscale(&fb, open.scale);
            blit(hdc, &big, big.width);
        });
    });
    // SAFETY: as above.
    unsafe { EndPaint(hwnd, &ps) };
}

/// The switcher's window procedure.
///
/// # Safety
/// Called by Windows for windows of `CLASS`.
pub unsafe extern "system" fn proc_(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
        WM_ERASEBKGND => return 1,
        WM_PAINT => {
            paint(hwnd);
            return 0;
        }
        _ => {}
    }
    // SAFETY: the default handling of our own window's messages.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}
