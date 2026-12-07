//! Win95 and Win98 bring the previous Solitaire game forward. Win2000 can open several games.

use std::cell::RefCell;
use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::Path;
use std::ptr::null;
use std::sync::OnceLock;

use bevel_winkit::log::{data_dir, log};
use bevel_winkit::util::wide;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::System::Threading::{
    CreateMutexW, ReleaseMutex,
};

static SCOPE: OnceLock<String> = OnceLock::new();
static WINDOW_MARKER: OnceLock<OwnedHandle> = OnceLock::new();
thread_local! {
    // The UI thread keeps the startup mutex from the initial check until its window exists.
    static STARTING: RefCell<Option<Startup>> = const { RefCell::new(None) };
}

/// The names of this copy's Solitaire (`copy::fingerprint` of its data folder, the one rule of
/// the fifth safety review of 2026-11-18, B1; it was a hash of the program's and the data folder's
/// paths that could differ between two builds of one copy).
fn scope(data: &Path) -> io::Result<String> {
    Ok(format!("Local\\Bevel95.Solitaire.{}", bevel_winkit::copy::fingerprint(data)))
}

fn mutex(name: &str) -> io::Result<OwnedHandle> {
    let name = wide(name);
    // SAFETY: the name is NUL-terminated. The successful call returns one owned handle.
    let raw = unsafe { CreateMutexW(null(), 0, name.as_ptr()) };
    if raw.is_null() { Err(io::Error::last_os_error()) } else { Ok(unsafe { OwnedHandle::from_raw_handle(raw) }) }
}

struct Startup(OwnedHandle);

impl Startup {
}

impl Drop for Startup {
    fn drop(&mut self) {
        // SAFETY: this guard is acquired and dropped on the UI thread.
        unsafe { ReleaseMutex(self.0.as_raw_handle()) };
    }
}

fn marker_name(scope: &str, pid: u32, window: HWND) -> String {
    format!("{scope}.{pid}.{:x}", window as usize)
}

// Each main window publishes a marker for its own process and handle. Window titles
// alone cannot distinguish another program, a test run, or a separate portable copy.

/// Windows 2000's Solitaire opens a new game window each time it is started: nothing to bring
/// forward. The copy's scope is still noted for the windows this one registers.
pub fn existing() -> bool {
    match scope(&data_dir()) {
        Ok(scope) => {
            SCOPE.get_or_init(|| scope);
        }
        Err(error) => log(&format!("Solitaire: could not identify this copy: {error}")),
    }
    false
}

pub fn ready(window: HWND) {
    if let Some(scope) = SCOPE.get() {
        match mutex(&marker_name(scope, std::process::id(), window)) {
            Ok(marker) => {
                let _ = WINDOW_MARKER.set(marker);
            }
            Err(error) => log(&format!("Solitaire: could not publish its window: {error}")),
        }
    }
    STARTING.with_borrow_mut(|slot| drop(slot.take()));
}

#[cfg(test)]
mod tests {
    
    

}
