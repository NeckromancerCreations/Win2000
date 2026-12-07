//! Calculator's pictures cut from Windows (used by `core::calculator`): the Statistics Box's
//! picture (95 and 98 shared one, 2000 had its own; "#" ink), and Windows 95's Standard and
//! Scientific captions, cut from the Reference PC's True Color captures
//! (`win95-truecolor-calc-std-fresh`): its bold 10-point face is not today's MS Sans Serif.

use crate::{Art, Depth, Entry, Look, Rows};


#[rustfmt::skip]
const ICON_2000: Rows = Rows { w: 16, h: 16, palette: &[], rows: &[
    "................",
    "................",
    ".........####...",
    "#.......#######.",
    ".#.##.#.#rr#gg#.",
    "r...#...#rr#gg#.",
    ".r.rr.r.#R###g#.",
    "#...r...#######.",
    ".#.##.#.#bb#yy#.",
    "b...#...#bb#yy#.",
    ".b.bb.b.#B###y#.",
    "#...b...#######.",
    ".#.##.#.#.....#.",
    "....#...........",
    "................",
    "................",
] };

// Windows 95's captions, in core::calculator::form's BUTTONS order: where the ink starts in the button
// (up), and the ink, "#" in the caption's color.



#[rustfmt::skip]
pub(crate) const ENTRIES: &[Entry] = &[
    Entry { what: "calculator/statistics", looks: &[Look::Win2000], depth: Depth::TrueColor, art: Art::Rows(&ICON_2000) },
];
