//! The startup and exit sounds: Windows 2000 played its logon sound as the desktop came up and its
//! logoff sound on the way out. Bevel95 has no copy of them (they are Windows' own recordings), so
//! it plays the files you put beside it: `sounds\startup.wav` and `sounds\shutdown.wav` in its
//! folder (for Windows 2000's own, copy `Windows Logon Sound.wav` and `Windows Logoff Sound.wav`
//! from a Windows 2000 PC's `WINNT\Media`). No file, no sound.

use std::os::windows::ffi::OsStrExt;
use std::path::PathBuf;
use std::ptr::null_mut;

use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_FILENAME, SND_NODEFAULT, SND_SYNC};

use crate::log::{data_dir, log};

/// `sounds\<name>` in Bevel95's folder, if it is there.
fn file(name: &str) -> Option<PathBuf> {
    let path = data_dir().join("sounds").join(name);
    path.is_file().then_some(path)
}

fn play(name: &str, wait: bool) {
    let Some(path) = file(name) else { return };
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    let how = SND_FILENAME | SND_NODEFAULT | if wait { SND_SYNC } else { SND_ASYNC };
    // SAFETY: a null-terminated path that lives through the call (PlaySound copies it for an
    // asynchronous sound before returning).
    if unsafe { PlaySoundW(wide.as_ptr(), null_mut(), how) } == 0 {
        log(&format!("sounds: {name} could not be played"));
    }
}

/// The startup sound, while the bar comes up (does not wait for it).
pub fn startup() {
    play("startup.wav", false);
}

/// The exit sound, after Windows' taskbar is back (waits for it to end, then the program ends).
pub fn shutdown() {
    play("shutdown.wav", true);
}
