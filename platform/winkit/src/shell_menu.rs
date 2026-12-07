//! The shell's own entries on a file's menu: what programs add to Windows' right-click menu
//! (7-Zip, Open with, Send To, Scan with Microsoft Defender, ...), read from Windows' own context
//! menu for the files (IContextMenu, the "Show more options" menu of Windows 11) and shown in the
//! look's menu after its first group, as Windows 2000 put such entries there. The look's own
//! entries (Open, Cut, Copy, Create Shortcut, Delete, Rename, Properties) are not repeated.
//!
//! The context menu is Windows' and its programs': nothing of Explorer's is changed. Its object
//! lives (on the thread that made it, which must have COM: `com::init`) while the menu is open,
//! and an entry chosen is carried out by it (InvokeCommand). Entry names are never logged.

use std::ffi::c_void;
use std::ptr::null_mut;

use bevel_core::paint::{EntryKind, MenuEntry};
use windows_sys::Win32::Foundation::{HWND, POINT};
use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::UI::Shell::Common::ITEMIDLIST;
use windows_sys::Win32::UI::Shell::{CMF_EXTENDEDVERBS, CMF_NORMAL, CMINVOKECOMMANDINFO, GCS_VERBW, SHBindToParent, SHParseDisplayName};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreatePopupMenu, DestroyMenu, GetMenuItemCount, GetMenuItemInfoW, HMENU, MENUITEMINFOW, MFS_DISABLED, MFT_OWNERDRAW,
    MFT_SEPARATOR, MIIM_FTYPE, MIIM_ID, MIIM_STATE, MIIM_STRING, MIIM_SUBMENU, SW_SHOWNORMAL, WM_INITMENUPOPUP,
};
use windows_sys::core::GUID;

use crate::com::{method, release};
use crate::log::log;

const IID_SHELL_FOLDER: GUID = GUID::from_u128(0x000214E6_0000_0000_C000_000000000046);
const IID_CONTEXT_MENU: GUID = GUID::from_u128(0x000214E4_0000_0000_C000_000000000046);
const IID_CONTEXT_MENU2: GUID = GUID::from_u128(0x000214F4_0000_0000_C000_000000000046);

/// Method slots: IShellFolder's GetUIObjectOf; IContextMenu's QueryContextMenu, InvokeCommand,
/// GetCommandString; IContextMenu2's HandleMenuMsg.
const GET_UI_OBJECT_OF: usize = 10;
const QUERY_CONTEXT_MENU: usize = 3;
const INVOKE_COMMAND: usize = 4;
const GET_COMMAND_STRING: usize = 5;
const HANDLE_MENU_MSG: usize = 6;
const QUERY_INTERFACE: usize = 0;

type GetUiObjectOf = unsafe extern "system" fn(*mut c_void, HWND, u32, *const *const ITEMIDLIST, *const GUID, *mut u32, *mut *mut c_void) -> i32;
type QueryContextMenu = unsafe extern "system" fn(*mut c_void, HMENU, u32, u32, u32, u32) -> i32;
type InvokeCommand = unsafe extern "system" fn(*mut c_void, *const CMINVOKECOMMANDINFO) -> i32;
type GetCommandString = unsafe extern "system" fn(*mut c_void, usize, u32, *mut u32, *mut u8, u32) -> i32;
type HandleMenuMsg = unsafe extern "system" fn(*mut c_void, u32, usize, isize) -> i32;
type QueryInterface = unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> i32;

/// The first command id asked for (0 means "none" in a menu).
const FIRST: u32 = 1;
const LAST: u32 = 0x7FFF;

/// The verbs whose entries the look's own menu already has.
const OURS: [&str; 11] = ["open", "explore", "opennewwindow", "cut", "copy", "paste", "delete", "rename", "properties", "link", "find"];

/// One of the shell's entries: a command (`id`), a separator, or a submenu (`children`).
#[derive(Clone, Debug, Default)]
pub struct ShellEntry {
    pub label: String,
    pub id: u32,
    pub separator: bool,
    pub disabled: bool,
    pub children: Vec<ShellEntry>,
}

/// Windows' context menu for some files, while the look's menu is open.
pub struct ShellMenu {
    menu: *mut c_void,
    hmenu: HMENU,
    pub entries: Vec<ShellEntry>,
    /// The files it is for (to make it again on another thread: `invoke_apart`).
    paths: Vec<String>,
}

impl Drop for ShellMenu {
    fn drop(&mut self) {
        // SAFETY: our own menu handle and the reference we hold.
        unsafe {
            DestroyMenu(self.hmenu);
            release(self.menu);
        }
    }
}

/// Wide text, null-terminated.
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

impl ShellMenu {
    /// Windows' menu for the files `paths` (all in one folder; those in another folder than the
    /// first are left out), `owner` the window its dialogs belong to. None if the shell has none
    /// or nothing of it is left after the look's own entries.
    pub fn for_paths(owner: HWND, paths: &[String]) -> Option<ShellMenu> {
        if paths.is_empty() {
            return None;
        }
        crate::com::init();
        // SAFETY: documented shell calls with valid in/out pointers; every item list made is
        // freed, every reference taken released (the context menu's by Drop).
        unsafe {
            let mut full: Vec<*mut ITEMIDLIST> = Vec::new();
            for p in paths {
                let mut pidl = null_mut();
                if SHParseDisplayName(wide(p).as_ptr(), null_mut(), &mut pidl, 0, null_mut()) == 0 && !pidl.is_null() {
                    full.push(pidl);
                }
            }
            let free_all = |full: &[*mut ITEMIDLIST]| full.iter().for_each(|&p| CoTaskMemFree(p as *const c_void));
            let &first = full.first()?;
            let mut folder: *mut c_void = null_mut();
            let mut last: *mut ITEMIDLIST = null_mut();
            if SHBindToParent(first, &IID_SHELL_FOLDER, &mut folder, &mut last) != 0 || folder.is_null() {
                free_all(&full);
                return None;
            }
            // The others by their last part, when they share the first's folder.
            let mut children: Vec<*const ITEMIDLIST> = vec![last];
            for &p in &full[1..] {
                let mut other: *mut c_void = null_mut();
                let mut child: *mut ITEMIDLIST = null_mut();
                if SHBindToParent(p, &IID_SHELL_FOLDER, &mut other, &mut child) == 0 && !other.is_null() {
                    release(other);
                    children.push(child);
                }
            }
            let mut cm: *mut c_void = null_mut();
            let hr = method::<GetUiObjectOf>(folder, GET_UI_OBJECT_OF)(folder, owner, children.len() as u32, children.as_ptr(), &IID_CONTEXT_MENU, null_mut(), &mut cm);
            release(folder);
            free_all(&full);
            if hr != 0 || cm.is_null() {
                log(&format!("shell menu: the files have no context menu (error {hr:#x})"));
                return None;
            }
            let hmenu = CreatePopupMenu();
            if hmenu.is_null() {
                release(cm);
                return None;
            }
            let mut shell = ShellMenu { menu: cm, hmenu, entries: Vec::new(), paths: paths.to_vec() };
            if method::<QueryContextMenu>(cm, QUERY_CONTEXT_MENU)(cm, hmenu, 0, FIRST, LAST, CMF_NORMAL | CMF_EXTENDEDVERBS) < 0 {
                return None;
            }
            let entries = tidy(shell.read(hmenu, 0));
            if entries.iter().all(|e| e.separator) {
                return None;
            }
            log(&format!("shell menu: {} entries from Windows' menu", entries.iter().filter(|e| !e.separator).count()));
            shell.entries = entries;
            Some(shell)
        }
    }

    /// The entries of `hmenu` (a submenu: filled in first, as Windows asks a handler to).
    unsafe fn read(&self, hmenu: HMENU, depth: u32) -> Vec<ShellEntry> {
        let mut out = Vec::new();
        // SAFETY: our own menu handles; the buffer outlives each call.
        unsafe {
            let n = GetMenuItemCount(hmenu);
            for i in 0..n.max(0) as u32 {
                let mut text = [0u16; 260];
                let mut info = MENUITEMINFOW {
                    cbSize: size_of::<MENUITEMINFOW>() as u32,
                    fMask: MIIM_FTYPE | MIIM_STATE | MIIM_ID | MIIM_SUBMENU | MIIM_STRING,
                    dwTypeData: text.as_mut_ptr(),
                    cch: text.len() as u32 - 1,
                    ..Default::default()
                };
                if GetMenuItemInfoW(hmenu, i, 1, &mut info) == 0 {
                    continue;
                }
                if info.fType & MFT_SEPARATOR != 0 {
                    out.push(ShellEntry { separator: true, ..Default::default() });
                    continue;
                }
                if info.fType & MFT_OWNERDRAW != 0 {
                    continue; // drawn by its program: no words to show
                }
                let label = String::from_utf16_lossy(&text[..info.cch as usize]);
                let label = label.split('\t').next().unwrap_or("").trim().to_string();
                if label.is_empty() {
                    continue;
                }
                let disabled = info.fState & MFS_DISABLED != 0;
                if !info.hSubMenu.is_null() {
                    if depth > 0 {
                        continue; // one level of submenus, as the look's menus have
                    }
                    self.fill(info.hSubMenu, i);
                    let children = tidy(self.read(info.hSubMenu, depth + 1));
                    if !children.iter().all(|c| c.separator) {
                        out.push(ShellEntry { label, disabled, children, ..Default::default() });
                    }
                    continue;
                }
                if !(FIRST..=LAST).contains(&info.wID) || self.is_ours(info.wID) {
                    continue;
                }
                out.push(ShellEntry { label, id: info.wID, disabled, ..Default::default() });
            }
        }
        out
    }

    /// A submenu a handler fills when it opens (Send To, Open with): it is asked to now.
    fn fill(&self, sub: HMENU, index: u32) {
        let mut cm2: *mut c_void = null_mut();
        // SAFETY: the context menu we hold; a reference taken is released.
        unsafe {
            method::<QueryInterface>(self.menu, QUERY_INTERFACE)(self.menu, &IID_CONTEXT_MENU2, &mut cm2);
            if !cm2.is_null() {
                method::<HandleMenuMsg>(cm2, HANDLE_MENU_MSG)(cm2, WM_INITMENUPOPUP, sub as usize, index as isize);
                release(cm2);
            }
        }
    }

    /// Whether command `id` is one the look's own menu has (by its verb).
    fn is_ours(&self, id: u32) -> bool {
        let mut verb = [0u16; 64];
        // SAFETY: the context menu we hold; GCS_VERBW writes at most the size given.
        let ok = unsafe {
            method::<GetCommandString>(self.menu, GET_COMMAND_STRING)(self.menu, (id - FIRST) as usize, GCS_VERBW, null_mut(), verb.as_mut_ptr() as *mut u8, verb.len() as u32)
        } == 0;
        if !ok {
            return false;
        }
        let len = verb.iter().position(|&c| c == 0).unwrap_or(0);
        let verb = String::from_utf16_lossy(&verb[..len]).to_ascii_lowercase();
        OURS.contains(&verb.as_str())
    }

    /// Carries out command `id` (a `ShellEntry::id`) on a thread of its own, with no window of
    /// ours as its owner: a handler may wait inside it for the program it starts (7-Zip waits
    /// for 7zG to take the file names), and a dialog of that program owned by one of our windows
    /// would share our input and freeze with it. That thread makes Windows' menu for the same
    /// files again (a COM object stays on the thread that made it) and carries out the entry with
    /// the same words there.
    pub fn invoke_apart(&self, id: u32) {
        let Some(label) = label_of(&self.entries, id) else {
            return;
        };
        let paths = self.paths.clone();
        let spawned = std::thread::Builder::new().name("shell command".into()).spawn(move || {
            crate::com::init();
            let Some(again) = ShellMenu::for_paths(null_mut(), &paths) else {
                log("shell menu: Windows' menu could not be made again for the entry");
                return;
            };
            match label_of(&again.entries, id) {
                Some(l) if l == label => again.invoke(null_mut(), id),
                _ => log("shell menu: Windows' menu changed; the entry was not carried out"),
            }
            // A while for the handler's own messages before the thread ends.
            pump_for(std::time::Duration::from_secs(10));
        });
        if let Err(e) = spawned {
            log(&format!("shell menu: no thread for the entry: {e}"));
        }
    }

    /// Carries out command `id` (a `ShellEntry::id`), `owner` the window its dialogs belong to.
    fn invoke(&self, owner: HWND, id: u32) {
        let mut at = POINT::default();
        // SAFETY: a valid out-pointer.
        unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut at) };
        let info = CMINVOKECOMMANDINFO {
            cbSize: size_of::<CMINVOKECOMMANDINFO>() as u32,
            hwnd: owner,
            // The command by its offset, as MAKEINTRESOURCE.
            lpVerb: (id - FIRST) as usize as *const u8,
            nShow: SW_SHOWNORMAL,
            ..Default::default()
        };
        // SAFETY: the context menu we hold and a filled-in request.
        let hr = unsafe { method::<InvokeCommand>(self.menu, INVOKE_COMMAND)(self.menu, &info) };
        if hr != 0 {
            log(&format!("shell menu: the entry could not be carried out (error {hr:#x})"));
        }
    }
}

/// The words of command `id` among `entries` (submenus too).
fn label_of(entries: &[ShellEntry], id: u32) -> Option<String> {
    entries.iter().find_map(|e| if !e.separator && e.children.is_empty() && e.id == id { Some(e.label.clone()) } else { label_of(&e.children, id) })
}

/// Handles this thread's messages for `time`.
fn pump_for(time: std::time::Duration) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{DispatchMessageW, MSG, PM_REMOVE, PeekMessageW, TranslateMessage};
    let end = std::time::Instant::now() + time;
    while std::time::Instant::now() < end {
        let mut msg = MSG::default();
        // SAFETY: a valid out-pointer; this thread's own queue.
        unsafe {
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

/// No separator first, last or twice in a row.
fn tidy(entries: Vec<ShellEntry>) -> Vec<ShellEntry> {
    let mut out: Vec<ShellEntry> = Vec::new();
    for e in entries {
        if e.separator && out.last().is_none_or(|l| l.separator) {
            continue;
        }
        out.push(e);
    }
    while out.last().is_some_and(|l| l.separator) {
        out.pop();
    }
    out
}

/// The look's menu entries for `entries`.
pub fn menu_entries(entries: &[ShellEntry]) -> Vec<MenuEntry> {
    entries
        .iter()
        .map(|e| {
            if e.separator {
                return MenuEntry::separator();
            }
            let mut m = if e.children.is_empty() { MenuEntry::item(&e.label, None) } else { MenuEntry::submenu(&e.label, None) };
            m.disabled = e.disabled;
            m
        })
        .collect()
}

/// Where the shell's entries go in a look's menu of `look_len` entries: after its first group
/// (before its first separator), themselves between separators. Returns the combined entries and
/// the index of the first shell entry.
pub fn merge(look: Vec<MenuEntry>, shell: &[ShellEntry]) -> (Vec<MenuEntry>, usize) {
    let split = look.iter().position(|e| e.kind == EntryKind::Separator).unwrap_or(look.len());
    let mut out: Vec<MenuEntry> = look[..split].to_vec();
    out.push(MenuEntry::separator());
    let start = out.len();
    out.extend(menu_entries(shell));
    out.extend(look[split..].iter().cloned());
    (out, start)
}

/// What entry `index` of a merged menu is: the look's own entry `Ok(i)` (its index in the look's
/// menu), or the shell's top-level entry `Err(j)`.
pub fn which(index: usize, start: usize, shell_len: usize) -> Option<Result<usize, usize>> {
    if index + 1 < start {
        Some(Ok(index))
    } else if index + 1 == start {
        None // the separator before the shell's entries
    } else if index < start + shell_len {
        Some(Err(index - start))
    } else {
        Some(Ok(index - shell_len - 1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shell_entries_go_after_the_first_group() {
        let look = vec![MenuEntry::item("Open", None), MenuEntry::separator(), MenuEntry::item("Cut", None)];
        let shell = vec![ShellEntry { label: "7-Zip".into(), children: vec![ShellEntry { label: "Extract".into(), id: 5, ..Default::default() }], ..Default::default() }, ShellEntry { label: "Scan".into(), id: 9, ..Default::default() }];
        let (merged, start) = merge(look, &shell);
        let labels: Vec<&str> = merged.iter().map(|e| e.label.as_str()).collect();
        assert_eq!(labels, ["Open", "", "7-Zip", "Scan", "", "Cut"]);
        assert_eq!(start, 2);
        assert_eq!(which(0, start, 2), Some(Ok(0)));
        assert_eq!(which(1, start, 2), None);
        assert_eq!(which(2, start, 2), Some(Err(0)));
        assert_eq!(which(3, start, 2), Some(Err(1)));
        assert_eq!(which(4, start, 2), Some(Ok(1)));
        assert_eq!(which(5, start, 2), Some(Ok(2)));
    }

    #[test]
    fn no_stray_separators() {
        let sep = || ShellEntry { separator: true, ..Default::default() };
        let item = |l: &str| ShellEntry { label: l.into(), id: 1, ..Default::default() };
        let t = tidy(vec![sep(), item("a"), sep(), sep(), item("b"), sep()]);
        assert_eq!(t.iter().map(|e| e.separator).collect::<Vec<_>>(), [false, true, false]);
    }
}
