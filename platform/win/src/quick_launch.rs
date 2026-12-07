//! Windows 2000's Quick Launch toolbar: small buttons right of the Start button, one for each
//! shortcut in a folder (`%LOCALAPPDATA%\Bevel95\Quick Launch`, beside a portable copy for a
//! portable copy). A click starts the shortcut; files dropped on the bar and "Pin to Quick
//! Launch" on a task button's menu add shortcuts to that folder; Delete on a button's menu takes
//! one away. Anything put into the folder by hand shows too (the bar looks again every two
//! seconds).
//!
//! The first time the folder is made it starts with the programs pinned to Windows' own taskbar
//! (copies of the shortcuts in `%APPDATA%\Microsoft\Internet Explorer\Quick Launch\User
//! Pinned\TaskBar`), so the bar starts out with what the owner already pinned. Windows' own pins
//! are only read, never changed.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use bevel_core::fb::Icon;
use bevel_core::theme::Era;

use crate::log::{data_dir, log};

/// One button: the shortcut (or any file) it starts, its name and its picture.
#[derive(Clone, Debug)]
pub struct Item {
    pub path: PathBuf,
    pub name: String,
    pub icon: Option<Icon>,
}

/// The folder whose shortcuts the buttons are.
pub fn folder() -> PathBuf {
    data_dir().join("Quick Launch")
}

/// What the folder held at the last look (names and times), to tell whether to read it again.
pub type Seen = Vec<(String, Option<SystemTime>)>;

/// The folder's files as they are now: name and time of each, sorted by name as Windows 2000
/// showed them.
fn listing(dir: &Path) -> Seen {
    let mut seen: Seen = std::fs::read_dir(dir)
        .map(|entries| {
            entries
                .flatten()
                .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
                .map(|e| (e.file_name().to_string_lossy().into_owned(), e.metadata().ok().and_then(|m| m.modified().ok())))
                .filter(|(name, _)| shown(name))
                .collect()
        })
        .unwrap_or_default();
    seen.sort_by_key(|(name, _)| name.to_lowercase());
    // The order the buttons were dragged into first; any not in it after them, by name.
    let order = order();
    seen.sort_by_key(|(name, _)| order.iter().position(|o| o.eq_ignore_ascii_case(name)).unwrap_or(usize::MAX));
    seen
}

/// The buttons' order as dragged: `quick-launch-order.txt` beside settings.txt, one file name a
/// line.
fn order_file() -> PathBuf {
    data_dir().join("quick-launch-order.txt")
}

fn order() -> Vec<String> {
    bevel_winkit::state_file::read(&order_file())
        .text()
        .map(|t| t.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect())
        .unwrap_or_default()
}

/// Keeps the buttons' order after a drag (`items` as they now stand).
pub fn save_order(items: &[Item]) {
    let text: String = items.iter().filter_map(|i| i.path.file_name()).map(|n| format!("{}\n", n.to_string_lossy())).collect();
    match bevel_winkit::state_file::save(&order_file(), &text) {
        Ok(()) => log("Quick Launch: the buttons' order was kept"),
        Err(e) => log(&format!("Quick Launch: the buttons' order could not be kept ({e})")),
    }
}

/// Whether a file of the folder gets a button (desktop.ini and other hidden helpers do not).
fn shown(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    !lower.starts_with('.') && lower != "desktop.ini" && lower != "thumbs.db"
}

/// The name a button's tooltip shows: the file's name without ".lnk" or ".url".
pub fn label(file_name: &str) -> String {
    let lower = file_name.to_ascii_lowercase();
    match [".lnk", ".url", ".pif", ".scf"].iter().find(|ext| lower.ends_with(*ext)) {
        Some(ext) => file_name[..file_name.len() - ext.len()].to_string(),
        None => file_name.to_string(),
    }
}

/// Windows' own taskbar pins (read only).
fn windows_pins() -> Option<PathBuf> {
    let appdata = std::env::var_os("APPDATA")?;
    Some(PathBuf::from(appdata).join(r"Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar"))
}

/// Makes the folder the first time, with copies of Windows' taskbar pins in it.
fn make_folder(dir: &Path) {
    if dir.exists() {
        return;
    }
    if let Err(e) = std::fs::create_dir_all(dir) {
        log(&format!("Quick Launch: its folder could not be made ({e})"));
        return;
    }
    let mut copied = 0;
    if let Some(pins) = windows_pins()
        && let Ok(entries) = std::fs::read_dir(&pins)
    {
        for e in entries.flatten() {
            let name = e.file_name();
            if e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk")) && std::fs::copy(e.path(), dir.join(&name)).is_ok() {
                copied += 1;
            }
        }
    }
    log(&format!("Quick Launch: folder made, with {copied} of Windows' taskbar pins"));
}

/// The buttons, read again only if the folder changed since `seen` (then `seen` is updated).
pub fn read_if_changed(era: Era, seen: &mut Seen) -> Option<Vec<Item>> {
    let dir = folder();
    make_folder(&dir);
    let now = listing(&dir);
    if &now == seen {
        return None;
    }
    let items = now
        .iter()
        .map(|(name, _)| {
            let path = dir.join(name);
            let icon = crate::start_menu::file_icon(era, &path.to_string_lossy());
            Item { path, name: label(name), icon }
        })
        .collect();
    *seen = now;
    Some(items)
}

/// Takes a button away: its shortcut leaves the folder. Only files in the Quick Launch folder
/// are ever removed.
pub fn remove(path: &Path) {
    if path.parent() != Some(folder().as_path()) {
        return;
    }
    match std::fs::remove_file(path) {
        Ok(()) => log("Quick Launch: a button was taken away"),
        Err(e) => log(&format!("Quick Launch: a button could not be taken away ({e})")),
    }
}

/// Adds a button for each of `paths` (programs, documents, folders or shortcuts), then posts
/// `message` to `bar` so it reads the folder again.
pub fn add(paths: Vec<String>, bar: windows_sys::Win32::Foundation::HWND, message: u32) {
    let bar = bar as usize;
    bevel_winkit::file_ops::add_named_shortcuts(folder(), paths, move |made| {
        log(&format!("Quick Launch: {made} button(s) added"));
        // SAFETY: posting to the bar window (a stale handle only fails).
        unsafe { windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(bar as _, message, 0, 0) };
    });
}

/// Whether a program can be pinned: a real program file (not Windows' frame for Store apps,
/// whose windows all belong to one host program).
pub fn can_pin(program: &str) -> bool {
    let lower = program.to_ascii_lowercase();
    !program.is_empty() && lower.ends_with(".exe") && !lower.ends_with("\\applicationframehost.exe") && Path::new(program).is_file()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_leave_the_shortcut_extension_out() {
        assert_eq!(label("Notepad.lnk"), "Notepad");
        assert_eq!(label("Bevel95 site.URL"), "Bevel95 site");
        assert_eq!(label("notes.txt"), "notes.txt");
    }

    #[test]
    fn helpers_of_the_folder_get_no_button() {
        assert!(!shown("desktop.ini"));
        assert!(!shown("Desktop.ini"));
        assert!(shown("Firefox.lnk"));
    }

    #[test]
    fn store_app_frames_are_not_pinned() {
        assert!(!can_pin(r"C:\Windows\System32\ApplicationFrameHost.exe"));
        assert!(!can_pin(""));
        assert!(!can_pin(r"C:\nowhere\none.exe"));
    }
}
