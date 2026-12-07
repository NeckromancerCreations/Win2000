//! Windows 2000's balloon tips (`bevel_core::balloon`) for programs' notification icons
//! (`classic_balloons`): one at a time, over the clock with its tail on the icon, gone after
//! ten seconds or at a click (the program is told which, as Explorer tells it). The window is
//! layered with a see-through color, so outside the rounded corners and the tail the screen
//! shows and clicks go through. It never takes the focus. The text is never logged.

use std::cell::RefCell;
use std::ptr::{null, null_mut};

use bevel_core::balloon::{self, Balloon, SEE_THROUGH, Shape};
use bevel_core::fb::Framebuffer;
use bevel_core::scale::upscale;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{BeginPaint, EndPaint, PAINTSTRUCT};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Shell::{NIN_BALLOONHIDE, NIN_BALLOONSHOW, NIN_BALLOONTIMEOUT, NIN_BALLOONUSERCLICK};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, HWND_TOPMOST, KillTimer, LWA_COLORKEY, MA_NOACTIVATE, SWP_NOACTIVATE,
    SWP_SHOWWINDOW, SetLayeredWindowAttributes, SetTimer, SetWindowPos, WM_ERASEBKGND, WM_LBUTTONUP, WM_MOUSEACTIVATE,
    WM_PAINT, WM_TIMER, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

use crate::bar::with_app;
use crate::log::{log, log_win32};
use crate::tray::Key;
use crate::util::{blit, wide};

pub const CLASS: &str = "Bevel95Balloon";
/// How long a balloon stays (Windows 2000's shortest).
const SHOWN_MS: u32 = 10_000;
const GONE_TIMER: usize = 1;
/// NIIF_USER: the balloon shows the program's own icon.
const NIIF_USER: u32 = 4;

struct Open {
    hwnd: HWND,
    key: Key,
    balloon: Balloon,
    shape: Shape,
    scale: i32,
}

thread_local! {
    static OPEN: RefCell<Option<Open>> = const { RefCell::new(None) };
}

/// A program's NIF_INFO: its balloon shows (replacing any other), or with no text goes away.
pub fn show(key: Key, title: &str, text: &str, flags: u32) {
    close(None);
    if text.is_empty() {
        return;
    }
    let Some(anchor) = crate::tray::icon_rect(key) else {
        return;
    };
    let icon = if flags & 0xF == NIIF_USER { crate::tray::picture_of(key) } else { None };
    let b = Balloon { title: title.to_string(), text: text.to_string(), icon };
    let Some((scale, shape, m, down)) = with_app(|app| {
        let down = true;
        // The tail's root near the balloon's right end, as Windows 2000's over the clock.
        let probe = balloon::shape(&app.fonts(), &b, down, i32::MAX);
        (app.scale, probe, app.monitor, down)
    }) else {
        return;
    };
    let s = scale.max(1);
    let point_x = (anchor.left + anchor.right) / 2;
    let (w, h) = (shape.w * s, shape.h * s);
    let x = (point_x - shape.tail_x * s).min(m.right - w).max(m.left);
    let shape = with_app(|app| balloon::shape(&app.fonts(), &b, down, (point_x - x) / s)).unwrap_or(shape);
    let y = if down { anchor.top - h } else { anchor.bottom };
    let class = wide(CLASS);
    // SAFETY: a registered class; shown without taking the focus.
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED,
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
        log_win32("CreateWindowExW(balloon)");
        return;
    }
    // The see-through color as a COLORREF (0x00BBGGRR): magenta reads the same both ways.
    let key_color = ((SEE_THROUGH & 0xFF) << 16) | (SEE_THROUGH & 0xFF00) | ((SEE_THROUGH >> 16) & 0xFF);
    // SAFETY: our own window and timer.
    unsafe {
        SetLayeredWindowAttributes(hwnd, key_color, 255, LWA_COLORKEY);
        SetTimer(hwnd, GONE_TIMER, SHOWN_MS, None);
    }
    OPEN.with(|o| *o.borrow_mut() = Some(Open { hwnd, key, balloon: b, shape, scale: s }));
    // SAFETY: our own window.
    unsafe { SetWindowPos(hwnd, HWND_TOPMOST, x, y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW) };
    crate::tray::balloon_event(key, NIN_BALLOONSHOW);
    log("balloon: a program's balloon shows");
}

/// An icon went away: so does its balloon.
pub fn gone(key: Key) {
    let mine = OPEN.with(|o| o.borrow().as_ref().is_some_and(|o| o.key == key));
    if mine {
        close(Some(NIN_BALLOONHIDE));
    }
}

/// Takes the balloon away, telling its program `why` (if anything).
fn close(why: Option<u32>) {
    let Some(open) = OPEN.with(|o| o.borrow_mut().take()) else {
        return;
    };
    // SAFETY: our own window and timer.
    unsafe {
        KillTimer(open.hwnd, GONE_TIMER);
        DestroyWindow(open.hwnd);
    }
    if let Some(why) = why {
        crate::tray::balloon_event(open.key, why);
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
            let mut fb = Framebuffer::new(open.shape.w, open.shape.h, SEE_THROUGH);
            balloon::paint(&mut fb, app.theme, &app.fonts(), &open.balloon, &open.shape);
            let big = upscale(&fb, open.scale);
            blit(hdc, &big, big.width);
        });
    });
    // SAFETY: as above.
    unsafe { EndPaint(hwnd, &ps) };
}

/// The balloon's window procedure.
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
        WM_TIMER if wparam == GONE_TIMER => {
            close(Some(NIN_BALLOONTIMEOUT));
            return 0;
        }
        WM_LBUTTONUP => {
            close(Some(NIN_BALLOONUSERCLICK));
            return 0;
        }
        _ => {}
    }
    // SAFETY: the default handling of our own window's messages.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}
