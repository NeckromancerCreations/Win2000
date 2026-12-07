//! Copy icon layout from Windows: reads where Windows' own desktop shows each icon, through the
//! shell's documented interfaces (IShellWindows finds the desktop's browser, its active view's
//! IFolderView gives every item's position and the grid's spacing), and hands the cells to the
//! desktop, which places its own icons to match (`Desktop::copy_layout`).
//!
//! Called through the interfaces' method tables, like audio.rs; nothing is written to Windows'
//! desktop. File names are never logged.

use std::ffi::c_void;
use std::ptr::null_mut;

use windows_sys::Win32::Foundation::{HWND, POINT};
use windows_sys::Win32::Graphics::Gdi::{ClientToScreen, GetMonitorInfoW, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromPoint};
use windows_sys::Win32::System::Com::{CLSCTX_LOCAL_SERVER, CoCreateInstance, CoTaskMemFree};
use windows_sys::Win32::UI::Shell::Common::{ITEMIDLIST, STRRET};
use windows_sys::Win32::UI::Shell::StrRetToStrW;
use windows_sys::core::{GUID, HRESULT, PWSTR};

use bevel_winkit::com::{method, release};

use crate::log::log;

const CLSID_SHELL_WINDOWS: GUID = GUID::from_u128(0x9BA05972_F6A8_11CF_A442_00A0C90A8F39);
const IID_SHELL_WINDOWS: GUID = GUID::from_u128(0x85CB6900_4D95_11CF_960C_0080C7F4EE85);
const IID_SERVICE_PROVIDER: GUID = GUID::from_u128(0x6D5140C1_7436_11CE_8034_00AA006009FA);
const SID_TOP_LEVEL_BROWSER: GUID = GUID::from_u128(0x4C96BE40_915C_11CF_99D3_00AA004AE837);
const IID_SHELL_BROWSER: GUID = GUID::from_u128(0x000214E2_0000_0000_C000_000000000046);
const IID_FOLDER_VIEW: GUID = GUID::from_u128(0xCDE725B0_CCC9_4519_917E_325D72FAB4CE);
const IID_ENUM_ID_LIST: GUID = GUID::from_u128(0x000214F2_0000_0000_C000_000000000046);
const IID_SHELL_FOLDER: GUID = GUID::from_u128(0x000214E6_0000_0000_C000_000000000046);

/// Method slots (IUnknown takes 0 to 2). IShellWindows (an IDispatch, 3 to 6): get_Count,
/// Item, _NewEnum, Register, RegisterPending, Revoke, OnNavigate, OnActivated, FindWindowSW.
/// IServiceProvider: QueryService. IShellBrowser (an IOleWindow: GetWindow 3,
/// ContextSensitiveHelp 4): ten more, then QueryActiveShellView. IFolderView:
/// GetCurrentViewMode, SetCurrentViewMode, GetFolder, Item, ItemCount, Items,
/// GetSelectionMarkedItem, GetFocusedItem, GetItemPosition, GetSpacing. IEnumIDList: Next.
/// IShellFolder: ParseDisplayName to GetUIObjectOf, then GetDisplayNameOf.
const QUERY_INTERFACE: usize = 0;
const FIND_WINDOW_SW: usize = 15;
const QUERY_SERVICE: usize = 3;
const QUERY_ACTIVE_SHELL_VIEW: usize = 15;
const GET_WINDOW: usize = 3;
const GET_FOLDER: usize = 5;
const ITEMS: usize = 8;
const GET_ITEM_POSITION: usize = 11;
const GET_SPACING: usize = 12;
const NEXT: usize = 3;
const GET_DISPLAY_NAME_OF: usize = 11;

const SWC_DESKTOP: i32 = 8;
const SWFO_NEEDDISPATCH: i32 = 1;
const SVGIO_ALLVIEW: u32 = 2;
const SHGDN_FORPARSING: u32 = 0x8000;

type QueryInterface = unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT;
type FindWindowSW = unsafe extern "system" fn(*mut c_void, *const [u8; 24], *const [u8; 24], i32, *mut i32, i32, *mut *mut c_void) -> HRESULT;
type QueryService = unsafe extern "system" fn(*mut c_void, *const GUID, *const GUID, *mut *mut c_void) -> HRESULT;
type QueryActiveShellView = unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> HRESULT;
type GetWindow = unsafe extern "system" fn(*mut c_void, *mut HWND) -> HRESULT;
type GetFolder = unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT;
type Items = unsafe extern "system" fn(*mut c_void, u32, *const GUID, *mut *mut c_void) -> HRESULT;
type GetItemPosition = unsafe extern "system" fn(*mut c_void, *const ITEMIDLIST, *mut POINT) -> HRESULT;
type GetSpacing = unsafe extern "system" fn(*mut c_void, *mut POINT) -> HRESULT;
type Next = unsafe extern "system" fn(*mut c_void, u32, *mut *mut ITEMIDLIST, *mut u32) -> HRESULT;
type GetDisplayNameOf = unsafe extern "system" fn(*mut c_void, *const ITEMIDLIST, u32, *mut STRRET) -> HRESULT;

/// Windows' layout: each icon's id (as the desktop names its items) and its cell on Windows'
/// grid of the main screen, and that grid's size in cells.
pub struct Layout {
    pub icons: Vec<(String, i32, i32)>,
    pub grid: (i32, i32),
}

/// Windows' own name for a desktop item to the id Bevel95's desktop gives it: a file's path as
/// it is; the system icons by their shell folder.
fn our_id(parsing: &str) -> Option<String> {
    let lower = parsing.to_ascii_lowercase();
    let system = match lower.as_str() {
        "::{20d04fe0-3aea-1069-a2d8-08002b30309d}" => Some("::my-computer"),
        "::{645ff040-5081-101b-9f08-00aa002f954e}" => Some("::recycle-bin"),
        "::{450d8fba-ad25-11d0-98a8-0800361b1103}" | "::{59031a47-3f72-44a7-89c5-5595fe6b30ee}" => Some("::my-documents"),
        _ => None,
    };
    match system {
        Some(s) => Some(s.to_string()),
        // Other shell folders (Network, Control Panel...) have no icon on our desktop.
        None if lower.starts_with("::") => None,
        None => Some(parsing.to_string()),
    }
}

/// A cell index on a grid of `spacing` from `origin`, rounded to the nearest.
fn cell(v: i32, origin: i32, spacing: i32) -> i32 {
    let d = v - origin;
    if d < 0 { 0 } else { (d + spacing / 2) / spacing }
}

/// Reads Windows' desktop layout (COM must be usable on the calling thread). `None` if Explorer's
/// desktop could not be reached.
pub fn read() -> Option<Layout> {
    // SAFETY: documented COM calls with valid in/out pointers; every reference obtained is
    // released before returning, and every item list and string the shell allocated is freed.
    unsafe {
        let mut windows: *mut c_void = null_mut();
        let hr = CoCreateInstance(&CLSID_SHELL_WINDOWS, null_mut(), CLSCTX_LOCAL_SERVER, &IID_SHELL_WINDOWS, &mut windows);
        if hr != 0 || windows.is_null() {
            log(&format!("copy layout: Explorer's window list is not there (error {hr:#x})"));
            return None;
        }
        let empty = [0u8; 24];
        let mut hwnd = 0i32;
        let mut dispatch: *mut c_void = null_mut();
        let hr = method::<FindWindowSW>(windows, FIND_WINDOW_SW)(windows, &empty, &empty, SWC_DESKTOP, &mut hwnd, SWFO_NEEDDISPATCH, &mut dispatch);
        release(windows);
        if hr != 0 || dispatch.is_null() {
            log(&format!("copy layout: Windows' desktop was not found (error {hr:#x})"));
            return None;
        }
        let view = folder_view(dispatch);
        release(dispatch);
        let (view, view_window) = view?;
        let layout = layout_of(view, view_window);
        release(view);
        layout
    }
}

/// The desktop's IFolderView and its window, from its browser's dispatch object.
unsafe fn folder_view(dispatch: *mut c_void) -> Option<(*mut c_void, HWND)> {
    // SAFETY: as `read`.
    unsafe {
        let mut provider: *mut c_void = null_mut();
        method::<QueryInterface>(dispatch, QUERY_INTERFACE)(dispatch, &IID_SERVICE_PROVIDER, &mut provider);
        if provider.is_null() {
            log("copy layout: the desktop has no service provider");
            return None;
        }
        let mut browser: *mut c_void = null_mut();
        method::<QueryService>(provider, QUERY_SERVICE)(provider, &SID_TOP_LEVEL_BROWSER, &IID_SHELL_BROWSER, &mut browser);
        release(provider);
        if browser.is_null() {
            log("copy layout: the desktop's browser was not found");
            return None;
        }
        let mut shell_view: *mut c_void = null_mut();
        method::<QueryActiveShellView>(browser, QUERY_ACTIVE_SHELL_VIEW)(browser, &mut shell_view);
        release(browser);
        if shell_view.is_null() {
            log("copy layout: the desktop has no view");
            return None;
        }
        let mut view_window: HWND = null_mut();
        method::<GetWindow>(shell_view, GET_WINDOW)(shell_view, &mut view_window);
        let mut view: *mut c_void = null_mut();
        method::<QueryInterface>(shell_view, QUERY_INTERFACE)(shell_view, &IID_FOLDER_VIEW, &mut view);
        release(shell_view);
        if view.is_null() {
            log("copy layout: the desktop's view has no folder view");
            return None;
        }
        Some((view, view_window))
    }
}

unsafe fn layout_of(view: *mut c_void, view_window: HWND) -> Option<Layout> {
    // SAFETY: as `read`.
    unsafe {
        let mut spacing = POINT::default();
        method::<GetSpacing>(view, GET_SPACING)(view, &mut spacing);
        if spacing.x <= 0 || spacing.y <= 0 {
            log("copy layout: Windows' icon spacing is unknown");
            return None;
        }
        // The view's positions are in its window's pixels; its origin on the screen.
        let mut origin = POINT::default();
        if !view_window.is_null() {
            ClientToScreen(view_window, &mut origin);
        }
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        GetMonitorInfoW(MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY), &mut info);
        let work = info.rcWork;
        let grid = (((work.right - work.left) / spacing.x).max(1), ((work.bottom - work.top) / spacing.y).max(1));

        let mut folder: *mut c_void = null_mut();
        method::<GetFolder>(view, GET_FOLDER)(view, &IID_SHELL_FOLDER, &mut folder);
        let mut list: *mut c_void = null_mut();
        method::<Items>(view, ITEMS)(view, SVGIO_ALLVIEW, &IID_ENUM_ID_LIST, &mut list);
        if folder.is_null() || list.is_null() {
            log("copy layout: the desktop's items could not be listed");
            for p in [folder, list] {
                if !p.is_null() {
                    release(p);
                }
            }
            return None;
        }
        let (mut icons, mut elsewhere) = (Vec::new(), 0);
        loop {
            let mut item: *mut ITEMIDLIST = null_mut();
            let mut got = 0u32;
            if method::<Next>(list, NEXT)(list, 1, &mut item, &mut got) != 0 || got == 0 || item.is_null() {
                break;
            }
            let mut at = POINT::default();
            let placed = method::<GetItemPosition>(view, GET_ITEM_POSITION)(view, item, &mut at) == 0;
            let mut name = STRRET::default();
            let mut text: PWSTR = null_mut();
            let named = method::<GetDisplayNameOf>(folder, GET_DISPLAY_NAME_OF)(folder, item, SHGDN_FORPARSING, &mut name) == 0
                && StrRetToStrW(&mut name, item, &mut text) == 0
                && !text.is_null();
            let parsing = if named {
                let len = (0..).take_while(|&i| *text.add(i) != 0).count();
                let s = String::from_utf16_lossy(std::slice::from_raw_parts(text, len));
                CoTaskMemFree(text as *const c_void);
                Some(s)
            } else {
                None
            };
            CoTaskMemFree(item as *const c_void);
            let (Some(parsing), true) = (parsing, placed) else { continue };
            let (x, y) = (at.x + origin.x, at.y + origin.y);
            if x < work.left || y < work.top || x >= work.right || y >= work.bottom {
                // On another screen: our desktop's icons are on the main one only.
                elsewhere += 1;
                continue;
            }
            if let Some(id) = our_id(&parsing) {
                icons.push((id, cell(x, work.left, spacing.x), cell(y, work.top, spacing.y)));
            }
        }
        release(list);
        release(folder);
        log(&format!(
            "copy layout: read {} icons from Windows' desktop ({} on other screens), its grid {}x{} of {}x{} pixels",
            icons.len(),
            elsewhere,
            grid.0,
            grid.1,
            spacing.x,
            spacing.y
        ));
        Some(Layout { icons, grid })
    }
}

#[cfg(test)]
mod tests {
    use super::{cell, our_id};

    #[test]
    fn windows_names_become_our_ids() {
        assert_eq!(our_id("::{20D04FE0-3AEA-1069-A2D8-08002B30309D}").as_deref(), Some("::my-computer"));
        assert_eq!(our_id("::{645FF040-5081-101B-9F08-00AA002F954E}").as_deref(), Some("::recycle-bin"));
        assert_eq!(our_id("::{59031a47-3f72-44a7-89c5-5595fe6b30ee}").as_deref(), Some("::my-documents"));
        assert_eq!(our_id("::{F02C1A0D-BE21-4350-88B0-7367FC96EF3C}"), None);
        assert_eq!(our_id("C:\\Users\\Me\\Desktop\\Game.lnk").as_deref(), Some("C:\\Users\\Me\\Desktop\\Game.lnk"));
    }

    #[test]
    fn positions_round_to_the_nearest_cell() {
        assert_eq!(cell(2, 0, 100), 0);
        assert_eq!(cell(103, 0, 100), 1);
        assert_eq!(cell(260, 0, 100), 3);
        assert_eq!(cell(-5, 0, 100), 0);
        assert_eq!(cell(1930, 1920, 100), 0);
    }
}
