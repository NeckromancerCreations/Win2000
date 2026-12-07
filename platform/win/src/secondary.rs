//! Taskbars on the other screens (`taskbar_on_every_screen` in settings.txt; Bevel95's own, as
//! Windows 2000 had one taskbar on the main screen only). Each other screen gets a bar along its
//! bottom with a Start button of its own (the Start menu opens on that screen) and the task
//! buttons of the windows on that screen, one button per window; Quick Launch, the notification
//! area and the clock stay on the main screen's bar, whose buttons are then only the main
//! screen's windows.
//!
//! A click does what a click on the main bar's button does (bring forward, minimize); a right
//! click opens the window's menu, on that screen. The bars live on the main bar's thread, are
//! appbars as the main bar is (maximized windows stop above them) and go when the main bar
//! steps aside (Ctrl+Win+T, Exit): Windows' own taskbars on those screens come back with it
//! (`explorer::restore` shows them all).

use std::cell::RefCell;
use std::ptr::{null, null_mut};

use bevel_core::fb::Framebuffer;
use bevel_core::paint::{self, Bar, Task};
use bevel_core::scale::upscale;
use bevel_core::tasks::{self, Click, ClickState, Group, TaskList, WindowInfo};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, EndPaint, EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, InvalidateRect, MONITOR_DEFAULTTONEAREST,
    MONITORINFO, MonitorFromWindow, PAINTSTRUCT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetCursorPos, HWND_TOPMOST, MA_NOACTIVATE, MONITORINFOF_PRIMARY, SW_SHOWNOACTIVATE,
    SWP_NOACTIVATE, SetWindowPos, ShowWindow, WM_ERASEBKGND, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_PAINT,
    WM_RBUTTONUP, WM_WINDOWPOSCHANGED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

use crate::bar::{BAR_HWND, with_app};
use crate::log::log;
use crate::util::wide;

/// The class of the other screens' bars.
pub const CLASS: &str = "Bevel95SecondaryBar";

/// One other screen's bar.
struct Second {
    hwnd: HWND,
    /// The screen it is on (the whole screen, screen pixels).
    monitor: RECT,
    /// Where it was put.
    placed: RECT,
    /// Its own whole-number size, from its screen's DPI (a 1080p screen beside a 4K one is drawn
    /// at 1x while the main bar is at 2x), or the size chosen in Taskbar Properties.
    scale: i32,
    list: TaskList,
    groups: Vec<Group>,
    layout: Option<bevel_core::layout::BarLayout>,
    /// The button the left mouse button went down on.
    pressed: Option<usize>,
    /// It stands behind other windows (a fullscreen window on its screen, or Always on top off).
    behind: bool,
    /// What it was last placed for: its height and whether it reserves the screen's bottom. The
    /// same again places nothing (each new place makes the shell tell every appbar, the main bar
    /// too, which places itself and these again).
    placed_for: Option<(i32, bool)>,
}

thread_local! {
    static BARS: RefCell<Vec<Second>> = const { RefCell::new(Vec::new()) };
}

fn same(a: &RECT, b: &RECT) -> bool {
    (a.left, a.top, a.right, a.bottom) == (b.left, b.top, b.right, b.bottom)
}

/// The screens other than the main one (whole screens).
fn other_screens() -> Vec<RECT> {
    unsafe extern "system" fn each(m: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> windows_sys::core::BOOL {
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        // SAFETY: `data` is the Vec below, alive for the whole enumeration; `m` is Windows'.
        unsafe {
            if GetMonitorInfoW(m, &mut info) != 0 && info.dwFlags & MONITORINFOF_PRIMARY == 0 {
                (*(data as *mut Vec<RECT>)).push(info.rcMonitor);
            }
        }
        1
    }
    let mut list: Vec<RECT> = Vec::new();
    // SAFETY: the callback only pushes into `list`, which outlives the call.
    unsafe { EnumDisplayMonitors(null_mut(), null(), Some(each), &mut list as *mut Vec<RECT> as LPARAM) };
    list
}

/// The screen a window is on (its restored place for a minimized one), as a whole-screen rect.
fn screen_of(hwnd: HWND) -> RECT {
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    // SAFETY: plain queries with a valid out-struct.
    unsafe { GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut info) };
    info.rcMonitor
}

/// Whether there are bars on other screens now.
pub fn any() -> bool {
    BARS.with(|b| !b.borrow().is_empty())
}

/// The DPI of the screen whose whole rectangle is `screen`.
fn dpi_of(screen: &RECT) -> u32 {
    use windows_sys::Win32::Graphics::Gdi::MonitorFromPoint;
    use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
    let middle = windows_sys::Win32::Foundation::POINT { x: (screen.left + screen.right) / 2, y: (screen.top + screen.bottom) / 2 };
    let (mut x, mut y) = (96, 96);
    // SAFETY: valid out-pointers; the point is on that screen.
    unsafe { GetDpiForMonitor(MonitorFromPoint(middle, MONITOR_DEFAULTTONEAREST), MDT_EFFECTIVE_DPI, &mut x, &mut y) };
    x
}

/// Makes, places or takes away the other screens' bars: one on each other screen while `on`,
/// none otherwise. `height_1x` is the bar's height at 1x; each bar's size comes from its own
/// screen's DPI (`scale_for_dpi`). A size chosen for the main bar (`chosen`, where the main
/// screen's own would be `main_auto`) carries over in proportion: 2x chosen on a 4K screen whose
/// own size is 2x gives 1x on a 1080p screen beside it. `auto_hide` keeps them from reserving
/// the screen's bottom (they stay shown).
pub fn sync(on: bool, height_1x: i32, chosen: Option<i32>, main_auto: i32, scale_for_dpi: fn(u32) -> i32, auto_hide: bool) {
    let screens = if on { other_screens() } else { Vec::new() };
    BARS.with(|bars| {
        let mut bars = bars.borrow_mut();
        // Bars whose screen went away.
        bars.retain(|b| {
            let keep = screens.iter().any(|s| same(s, &b.monitor));
            if !keep {
                crate::appbar::remove(b.hwnd);
                // SAFETY: our own window.
                unsafe { DestroyWindow(b.hwnd) };
            }
            keep
        });
        for screen in &screens {
            if bars.iter().any(|b| same(&b.monitor, screen)) {
                continue;
            }
            let class = wide(CLASS);
            // SAFETY: a registered class (`register`); the window is ours.
            let hwnd = unsafe {
                CreateWindowExW(
                    WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
                    class.as_ptr(),
                    null(),
                    WS_POPUP,
                    0,
                    0,
                    0,
                    0,
                    null_mut(),
                    null_mut(),
                    GetModuleHandleW(null()),
                    null(),
                )
            };
            if hwnd.is_null() {
                log("could not make the taskbar of another screen");
                continue;
            }
            bars.push(Second {
                hwnd,
                monitor: *screen,
                placed: RECT::default(),
                scale: 1,
                list: TaskList::new(false),
                groups: Vec::new(),
                layout: None,
                pressed: None,
                behind: false,
                placed_for: None,
            });
            log(&format!("a taskbar for the screen at {},{} ({}x{})", screen.left, screen.top, screen.right - screen.left, screen.bottom - screen.top));
        }
        for b in bars.iter_mut() {
            let own = scale_for_dpi(dpi_of(&b.monitor)).max(1);
            let scale = match chosen {
                Some(c) => ((c * own + main_auto.max(1) / 2) / main_auto.max(1)).max(1),
                None => own,
            };
            let height = height_1x * scale;
            if b.placed_for == Some((height, !auto_hide)) && b.scale == scale {
                continue;
            }
            b.scale = scale;
            b.placed_for = Some((height, !auto_hide));
            let rc = if auto_hide {
                crate::appbar::remove(b.hwnd);
                RECT { left: b.monitor.left, top: b.monitor.bottom - height, right: b.monitor.right, bottom: b.monitor.bottom }
            } else {
                crate::appbar::register(b.hwnd, 0);
                crate::appbar::place(b.hwnd, b.monitor, height)
            };
            b.placed = rc;
            b.behind = false;
            // SAFETY: our own window.
            unsafe {
                SetWindowPos(b.hwnd, HWND_TOPMOST, rc.left, rc.top, rc.right - rc.left, rc.bottom - rc.top, SWP_NOACTIVATE);
                ShowWindow(b.hwnd, SW_SHOWNOACTIVATE);
                InvalidateRect(b.hwnd, null(), 0);
            }
        }
    });
}

/// Takes every other screen's bar away (the main bar stepped aside or ends).
pub fn close_all() {
    sync(false, 0, None, 1, |_| 1, false);
}

/// Hands each window to the bar of its screen, and returns the windows the main bar shows: those
/// on the main screen (all of them while there are no other bars).
pub fn split(infos: Vec<WindowInfo>, front: u64) -> Vec<WindowInfo> {
    if !any() {
        return infos;
    }
    let placed: Vec<(WindowInfo, RECT)> = infos.into_iter().map(|w| {
        let s = screen_of(w.id as HWND);
        (w, s)
    }).collect();
    BARS.with(|bars| {
        for b in bars.borrow_mut().iter_mut() {
            let mine: Vec<WindowInfo> = placed.iter().filter(|(_, s)| same(s, &b.monitor)).map(|(w, _)| w.clone()).collect();
            let active = mine.iter().any(|w| w.id == front).then_some(front);
            let groups = b.list.update(&mine, active);
            if groups != b.groups {
                b.groups = groups;
                // SAFETY: our own window.
                unsafe { InvalidateRect(b.hwnd, null(), 0) };
            }
        }
    });
    let others: Vec<RECT> = BARS.with(|bars| bars.borrow().iter().map(|b| b.monitor).collect());
    placed.into_iter().filter(|(_, s)| !others.iter().any(|o| same(o, s))).map(|(w, _)| w).collect()
}

/// Each tick: a bar steps behind a fullscreen window on its screen (a game, a video), and comes
/// back on top when that window is no longer in front, as the main bar does (`fullscreen.rs`).
pub fn tick(always_on_top: bool) {
    let front = crate::window_list::active_window();
    let mut r = RECT::default();
    // SAFETY: plain queries.
    let covering = !front.is_null() && unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetWindowRect(front, &mut r) } != 0;
    BARS.with(|bars| {
        for b in bars.borrow_mut().iter_mut() {
            let fullscreen = covering
                && r.left <= b.monitor.left
                && r.top <= b.monitor.top
                && r.right >= b.monitor.right
                && r.bottom >= b.monitor.bottom;
            let want = fullscreen || !always_on_top;
            if want != b.behind {
                b.behind = want;
                let after = if fullscreen {
                    windows_sys::Win32::UI::WindowsAndMessaging::HWND_BOTTOM
                } else if always_on_top {
                    HWND_TOPMOST
                } else {
                    windows_sys::Win32::UI::WindowsAndMessaging::HWND_NOTOPMOST
                };
                // SAFETY: our own window.
                unsafe {
                    SetWindowPos(
                        b.hwnd,
                        after,
                        0,
                        0,
                        0,
                        0,
                        SWP_NOACTIVATE | windows_sys::Win32::UI::WindowsAndMessaging::SWP_NOMOVE | windows_sys::Win32::UI::WindowsAndMessaging::SWP_NOSIZE,
                    )
                };
            }
        }
    });
}

/// Repaints them all (the look, the size or an icon changed).
pub fn repaint_all() {
    BARS.with(|bars| {
        for b in bars.borrow().iter() {
            // SAFETY: our own window.
            unsafe { InvalidateRect(b.hwnd, null(), 0) };
        }
    });
}

fn paint(hwnd: HWND) {
    let mut ps = PAINTSTRUCT::default();
    // SAFETY: paired BeginPaint/EndPaint on our own window.
    let hdc = unsafe { BeginPaint(hwnd, &mut ps) };
    let groups = BARS.with(|bars| bars.borrow().iter().find(|b| b.hwnd == hwnd).map(|b| (b.groups.clone(), b.placed, b.scale)));
    let start_pressed = crate::popup::start_open_from(hwnd as usize);
    if let Some((groups, placed, scale)) = groups {
        let width = placed.right - placed.left;
        let layout = with_app(|app| {
            let width_1x = ((width + scale - 1) / scale).max(1);
            let mut fb = Framebuffer::new(width_1x, app.theme.bar.height, 0);
            let tasks = groups
                .iter()
                .map(|g| Task { title: g.label.clone(), icon: g.windows.first().and_then(|id| app.window_icon(*id)), state: g.state })
                .collect();
            let layout = paint::paint_strip(&mut fb, app.theme, &app.fonts(), &Bar { tasks, start_pressed, ..Bar::default() });
            crate::util::blit(hdc, &upscale(&fb, scale), width);
            (layout, scale)
        });
        if let Some((layout, _)) = layout {
            BARS.with(|bars| {
                if let Some(b) = bars.borrow_mut().iter_mut().find(|b| b.hwnd == hwnd) {
                    b.layout = Some(layout);
                }
            });
        }
    }
    // SAFETY: as above.
    unsafe { EndPaint(hwnd, &ps) };
}

/// The button under (x, y) (window pixels) of the bar `hwnd`.
fn button_at(hwnd: HWND, x: i32, y: i32) -> Option<usize> {
    BARS.with(|bars| {
        let bars = bars.borrow();
        let b = bars.iter().find(|b| b.hwnd == hwnd)?;
        let scale = b.scale.max(1);
        let layout = b.layout.as_ref()?;
        let i = layout.tasks.iter().position(|r| r.contains(x / scale, y / scale))?;
        Some(layout.first_task + i)
    })
}

/// The bar `hwnd`'s size and its screen (screen pixels).
fn size_of_bar(hwnd: HWND) -> Option<(i32, bevel_core::fb::Rect)> {
    BARS.with(|bars| {
        let bars = bars.borrow();
        let b = bars.iter().find(|b| b.hwnd == hwnd)?;
        let m = b.monitor;
        Some((b.scale.max(1), bevel_core::fb::Rect::new(m.left, m.top, m.right - m.left, m.bottom - m.top)))
    })
}

/// If (x, y) (window pixels) is on the bar `hwnd`'s Start button: the button on the screen, the
/// bar's size and its screen.
fn start_button_of(hwnd: HWND, x: i32, y: i32) -> Option<(bevel_core::fb::Rect, i32, bevel_core::fb::Rect)> {
    let placed = BARS.with(|bars| {
        let bars = bars.borrow();
        let b = bars.iter().find(|b| b.hwnd == hwnd)?;
        let s = b.scale.max(1);
        let r = b.layout.as_ref()?.start;
        (r.w > 0 && r.contains(x / s, y / s)).then(|| bevel_core::fb::Rect::new(b.placed.left + r.x * s, b.placed.top + r.y * s, r.w * s, r.h * s))
    })?;
    let (scale, screen) = size_of_bar(hwnd)?;
    Some((placed, scale, screen))
}

fn windows_of(hwnd: HWND, index: usize) -> Option<Vec<u64>> {
    BARS.with(|bars| bars.borrow().iter().find(|b| b.hwnd == hwnd)?.groups.get(index).map(|g| g.windows.clone()))
}

fn point(lparam: LPARAM) -> (i32, i32) {
    ((lparam & 0xFFFF) as i16 as i32, ((lparam >> 16) & 0xFFFF) as i16 as i32)
}

/// The other screens' bars' window procedure.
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
        WM_WINDOWPOSCHANGED => {
            crate::appbar::window_pos_changed(hwnd);
        }
        WM_LBUTTONDOWN => {
            let was_open = crate::popup::start_open_from(hwnd as usize);
            crate::popup::close(false);
            let (x, y) = point(lparam);
            // Its own Start button: the Start menu opens over it, on this screen, at this bar's
            // size (a second click closes it).
            if let Some((button, scale, screen)) = start_button_of(hwnd, x, y) {
                if !was_open {
                    let bar = BAR_HWND.load(std::sync::atomic::Ordering::SeqCst) as HWND;
                    crate::popup::open_start_from(bar, hwnd, button, scale, screen);
                }
                return 0;
            }
            let at = button_at(hwnd, x, y);
            BARS.with(|bars| {
                if let Some(b) = bars.borrow_mut().iter_mut().find(|b| b.hwnd == hwnd) {
                    b.pressed = at;
                }
            });
            if at.is_some() {
                // SAFETY: our own window; capture lets us see the release even off the bar.
                unsafe { SetCapture(hwnd) };
            }
            return 0;
        }
        WM_LBUTTONUP => {
            let (x, y) = point(lparam);
            let pressed = BARS.with(|bars| bars.borrow_mut().iter_mut().find(|b| b.hwnd == hwnd).and_then(|b| b.pressed.take()));
            // SAFETY: our own window.
            unsafe { ReleaseCapture() };
            if let Some(index) = pressed
                && button_at(hwnd, x, y) == Some(index)
                && let Some(windows) = windows_of(hwnd, index)
            {
                let front = crate::window_list::active_window();
                let front = (!front.is_null()).then_some(front as u64);
                let minimized = matches!(windows.as_slice(), [only] if crate::window_list::is_minimized(*only as HWND));
                match tasks::click(&windows, ClickState { front, minimized, list_was_open: false }) {
                    Click::Minimize(id) => crate::window_list::minimize(id as HWND),
                    Click::Activate(id) => crate::window_list::activate(id as HWND),
                    Click::Nothing | Click::OpenList => {}
                }
            }
            return 0;
        }
        WM_RBUTTONUP => {
            let (x, y) = point(lparam);
            if let Some(windows) = button_at(hwnd, x, y).and_then(|i| windows_of(hwnd, i)) {
                let mut at = windows_sys::Win32::Foundation::POINT::default();
                // SAFETY: a valid out-pointer.
                unsafe { GetCursorPos(&mut at) };
                let bar = BAR_HWND.load(std::sync::atomic::Ordering::SeqCst) as HWND;
                if let Some((scale, screen)) = size_of_bar(hwnd) {
                    crate::popup::open_on(scale, screen);
                }
                crate::popup::open_windows_menu(bar, windows, at.x, at.y);
            }
            return 0;
        }
        _ => {}
    }
    // SAFETY: the default handling of our own window's messages.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}
