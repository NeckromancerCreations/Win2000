//! What Windows 2000's personalized menus go by: which programs were started lately. Bevel95
//! keeps its own record (`start-usage.txt` beside settings.txt; Windows' own is not read): each
//! program by its shortcut's name, the day it was first seen in the Programs menu and the day it
//! was last started from the Start menu, Quick Launch or the desktop.
//!
//! A program shows in the menus when it was started in the last `USED_DAYS` days, or first seen
//! in the last `NEW_DAYS` (a newly installed program shows, as in Windows 2000); the rest wait
//! behind the chevron.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use bevel_core::programs::{Folder, Item};

use crate::log::{data_dir, log};

/// Started within this many days: shown.
const USED_DAYS: i64 = 30;
/// First seen within this many days: shown (new).
const NEW_DAYS: i64 = 7;

fn file() -> PathBuf {
    data_dir().join("start-usage.txt")
}

fn today() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| (d.as_secs() / 86_400) as i64).unwrap_or(0)
}

/// A program's key: its shortcut's name without the extension, in lower case (the same program
/// on the desktop and in the Start menu has the same).
pub fn key(path: &str) -> String {
    let name = Path::new(path).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| path.to_string());
    name.to_lowercase()
}

/// first seen, last used (0: never), by key.
type Record = HashMap<String, (i64, i64)>;

fn read() -> Option<Record> {
    let text = bevel_winkit::state_file::read(&file()).text()?;
    Some(
        text.lines()
            .filter_map(|line| {
                let mut parts = line.splitn(3, ' ');
                let first = parts.next()?.parse().ok()?;
                let used = parts.next()?.parse().ok()?;
                Some((parts.next()?.to_string(), (first, used)))
            })
            .collect(),
    )
}

fn write(record: &Record) {
    let mut lines: Vec<String> = record.iter().map(|(k, (f, u))| format!("{f} {u} {k}")).collect();
    lines.sort();
    let text: String = lines.into_iter().map(|l| l + "\n").collect();
    if let Err(e) = bevel_winkit::state_file::save(&file(), &text) {
        log(&format!("start usage: could not be saved ({e})"));
    }
}

fn items(folder: &Folder, out: &mut Vec<String>) {
    out.extend(folder.items.iter().map(|i| key(&i.target)));
    for f in &folder.folders {
        items(f, out);
    }
}

/// The Programs menu as the personalized menus show it, and the whole of it with what they hide
/// marked; the programs not seen before are noted as new.
pub fn personalize(programs: &Folder) -> (Folder, Folder) {
    let now = today();
    let mut record = read().unwrap_or_default();
    let mut all = Vec::new();
    items(programs, &mut all);
    let mut added = false;
    for k in all {
        record.entry(k).or_insert_with(|| {
            added = true;
            (now, 0)
        });
    }
    if added {
        write(&record);
    }
    let recent = |item: &Item| {
        record.get(&key(&item.target)).is_none_or(|&(first, used)| now - used <= USED_DAYS || now - first <= NEW_DAYS)
    };
    (programs.personalized(&recent), programs.marked(&recent))
}

/// A program was started (a shortcut or program path): it shows in the menus again.
pub fn used(path: &str) {
    let lower = path.to_ascii_lowercase();
    if !(lower.ends_with(".lnk") || lower.ends_with(".exe") || lower.ends_with(".url")) {
        return;
    }
    let mut record = read().unwrap_or_default();
    let now = today();
    let entry = record.entry(key(path)).or_insert((now, 0));
    if entry.1 == now {
        return;
    }
    entry.1 = now;
    write(&record);
}

#[cfg(test)]
mod tests {
    #[test]
    fn programs_are_known_by_their_shortcuts_name() {
        assert_eq!(super::key(r"C:\ProgramData\Microsoft\Windows\Start Menu\Programs\Firefox.lnk"), "firefox");
        assert_eq!(super::key(r"C:\Users\Me\Desktop\FireFox.lnk"), "firefox");
    }
}
