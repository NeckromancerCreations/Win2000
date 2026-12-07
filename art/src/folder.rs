//! The pictures of Windows 95's folder windows (used by `core::folder::art`): each kind of drive,
//! Control Panel and Printers as My Computer showed them, 32×32 and 16×16. They are the 16-color
//! icons in the Reference PC's shell32.dll (group ids 6 to 13, 36 and 38, dumped by
//! `tools/dev/icons.ps1`): Windows 95 draws those files' colors exactly.
//!
//! And the pictures of Explorer's tree (used by `core::folder::tree_art`), from the Reference PCs'
//! own files (dumped by `tools/dev/icons.ps1`, turned into rows by `tools/dev/icon2rust.ps1`):
//! Windows 95's 16×16 closed and open folder (shell32.dll groups 4 and 5), its Desktop (explorer.exe
//! 103) and Printers (shell32 38); and each Windows' Explorer picture (explorer.exe 101: 95's
//! 16-color image, 98's and 2000's 256-color one, matched against `*-truecolor-tree-start`).

use crate::{Art, Depth, Entry, Look, Rows};

















#[rustfmt::skip]
const W95_CLOSED_FOLDER_16: Rows = Rows {
    w: 16,
    h: 16,
    palette: &[(b'a', 0x808080), (b'b', 0xC0C0C0), (b'c', 0xFFFF00), (b'd', 0xFFFFFF), (b'e', 0x000000)],
    rows: &[
        "................",
        "..aaaaa.........",
        ".abcbcba........",
        "abcbcbcbaaaaaa..",
        "addddddddddddae.",
        "adcbcbcbcbcbcae.",
        "adbcbcbcbcbcbae.",
        "adcbcbcbcbcbcae.",
        "adbcbcbcbcbcbae.",
        "adcbcbcbcbcbcae.",
        "adbcbcbcbcbcbae.",
        "adcbcbcbcbcbcae.",
        "aaaaaaaaaaaaaae.",
        ".eeeeeeeeeeeeee.",
        "................",
        "................",
    ],
};

#[rustfmt::skip]
const W95_OPEN_FOLDER_16: Rows = Rows {
    w: 16,
    h: 16,
    palette: &[(b'a', 0x808080), (b'b', 0xFFFFFF), (b'c', 0xC0C0C0), (b'd', 0xFFFF00), (b'e', 0x000000)],
    rows: &[
        "................",
        "...aaaaa........",
        "..abbbbba.......",
        ".abcdcdcbaaaaaa.",
        ".abdcdcdcbbbbbae",
        ".abcdcdcdcdcdcae",
        "aaaaaaaaaaaaadae",
        "abbbbbbbbbbaecae",
        "abcdcdcdcdcdeaae",
        ".abcdcdcdcdcaeae",
        ".abdcdcdcdcdceae",
        "..abdcdcdcdcdaee",
        "..aaaaaaaaaaaaee",
        "...eeeeeeeeeeeee",
        "................",
        "................",
    ],
};

#[rustfmt::skip]
const W95_DESKTOP_16: Rows = Rows {
    w: 16,
    h: 16,
    palette: &[(b'a', 0x008080), (b'b', 0x000000), (b'c', 0x00FFFF), (b'd', 0x808080), (b'e', 0xC0C0C0), (b'f', 0xFFFFFF), (b'g', 0x808000), (b'h', 0xFFFF00)],
    rows: &[
        ".......ab.......",
        ".......aabb.....",
        ".......aab.bb...",
        "......acaab..bb.",
        ".....bbbbbbb...b",
        "..............b.",
        "..............b.",
        ".............b..",
        "..dddddddddddbdb",
        "..dedffbeggeeeeb",
        ".dedfffbeghggbeb",
        ".dedffbeghhhhbdb",
        "debbbbbebbbbbddb",
        "dffffffffffffdb.",
        "ddddddddddddddb.",
        "bbbbbbbbbbbbbb..",
    ],
};

#[rustfmt::skip]
const W95_PRINTERS_16: Rows = Rows {
    w: 16,
    h: 16,
    palette: &[(b'a', 0x808080), (b'b', 0xFFFF00), (b'c', 0xC0C0C0), (b'd', 0xFFFFFF), (b'e', 0x000000), (b'f', 0x00FF00), (b'g', 0xFF0000)],
    rows: &[
        "................",
        "..aaaaa.........",
        ".abcbcba........",
        "abcbcbcbaaaaaa..",
        "addddddddddddae.",
        "adbcbcbcaabcbae.",
        "adcbcbcaddebcae.",
        "adbcbcaddebcbae.",
        "adcbaafgeaebcae.",
        "adbcaddaaaecbae.",
        "adcbeecaeecbcae.",
        "adbcbceebcbcbae.",
        "aaaaaaaaaaaaaae.",
        ".eeeeeeeeeeeeee.",
        "................",
        "................",
    ],
};



#[rustfmt::skip]
const W2000_EXPLORER_16: Rows = Rows {
    w: 16,
    h: 16,
    palette: &[(b'a', 0x999900), (b'b', 0x040404), (b'c', 0xF1F1F1), (b'd', 0xFFFFCC), (b'e', 0xFFFF99), (b'f', 0xCCCC66), (b'g', 0xFFCC99), (b'h', 0x868686), (b'i', 0xFFFFFF), (b'j', 0x00FFFF), (b'k', 0xC0C0C0), (b'l', 0x808000), (b'm', 0x0000FF), (b'n', 0x000080)],
    rows: &[
        "................",
        "..aaaaab........",
        ".acddeeab.......",
        "afffffffaaaaaa..",
        "addghhbhddddefb.",
        "adghijibheeegfb.",
        "adhijijkbgegefb.",
        "adhjijkjbggegfb.",
        "adhijkjkbgegefb.",
        "adghkjkbhlgegfb.",
        "adeghbbhkmmggfb.",
        "adgegeggnjmmgfb.",
        "afffffffanjmmab.",
        ".bbbbbbbbbnjmmb.",
        "...........njmb.",
        "............bb..",
    ],
};

// The close button's "X" of 98's and 2000's Explorer bar: 8 by 7, as both bars drew it ("#" ink).
#[rustfmt::skip]
const TREE_CLOSE: Rows = Rows { w: 8, h: 7, palette: &[], rows: &[
    "##....##", ".##..##.", "..####..", "...##...", "..####..", ".##..##.", "##....##",
] };

// Windows 98's line under a web view title: `wvline.gif` (168 × 1 in four colors), which the core
// stretches as Internet Explorer did.

#[rustfmt::skip]
pub(crate) const ENTRIES: &[Entry] = &[
    Entry { what: "tree/closed-folder-16", looks: &[Look::Win95], depth: Depth::TrueColor, art: Art::Rows(&W95_CLOSED_FOLDER_16) },
    Entry { what: "tree/open-folder-16", looks: &[Look::Win95], depth: Depth::TrueColor, art: Art::Rows(&W95_OPEN_FOLDER_16) },
    Entry { what: "tree/desktop-16", looks: &[Look::Win95], depth: Depth::TrueColor, art: Art::Rows(&W95_DESKTOP_16) },
    Entry { what: "tree/printers-16", looks: &[Look::Win95], depth: Depth::TrueColor, art: Art::Rows(&W95_PRINTERS_16) },
    Entry { what: "tree/explorer-16", looks: &[Look::Win2000], depth: Depth::TrueColor, art: Art::Rows(&W2000_EXPLORER_16) },
    Entry { what: "tree/close", looks: &[Look::Win98, Look::Win2000], depth: Depth::TrueColor, art: Art::Rows(&TREE_CLOSE) },
];
