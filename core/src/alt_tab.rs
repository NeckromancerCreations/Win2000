//! Windows 2000's Alt+Tab switcher ("CoolSwitch"): a raised gray box in the middle of the
//! screen with an icon for each window, up to seven to a row, a frame around the one chosen, and
//! that window's title in a sunken box under them. Held Alt and each Tab move the frame on;
//! letting go of Alt brings that window forward.
//!
//! PROVISIONAL: the sizes are as remembered from Windows 2000, not yet measured on the
//! Reference PC.

use crate::fb::{Framebuffer, Icon, Rect};
use crate::text::Fonts;
use crate::theme::Theme;

/// Icons to a row.
pub const PER_ROW: usize = 7;
/// Each icon's cell: the 32×32 icon and the room around it for the frame.
const CELL: i32 = 43;
/// The window's edge (raised, two pixels) and the space inside it.
const EDGE: i32 = 2;
const PAD: i32 = 8;
/// Between the icons and the title box.
const GAP: i32 = 4;

/// What the switcher shows.
#[derive(Clone, Debug, Default)]
pub struct Switcher {
    pub icons: Vec<Option<Icon>>,
    pub titles: Vec<String>,
    pub selected: usize,
}

impl Switcher {
    /// The frame moves to the next window (`back`: the one before), round the ends.
    pub fn step(&mut self, back: bool) {
        let n = self.titles.len().max(1);
        self.selected = if back { (self.selected + n - 1) % n } else { (self.selected + 1) % n };
    }
}

/// Columns and rows of icons for `count` windows.
fn grid(count: usize) -> (i32, i32) {
    let count = count.max(1);
    (count.min(PER_ROW) as i32, count.div_ceil(PER_ROW) as i32)
}

fn title_h(fonts: &Fonts) -> i32 {
    fonts.regular.height + 8
}

/// The switcher's size at 1× for `count` windows.
pub fn size(fonts: &Fonts, count: usize) -> (i32, i32) {
    let (cols, rows) = grid(count);
    let w = 2 * (EDGE + PAD) + cols * CELL;
    let h = 2 * (EDGE + PAD) + rows * CELL + GAP + title_h(fonts);
    (w, h)
}

/// Paints the switcher filling `fb` (sized by `size`).
pub fn paint(fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts, s: &Switcher) {
    let c = &theme.colors;
    let outer = Rect::new(0, 0, fb.width, fb.height);
    fb.fill(outer, c.face);
    fb.frame(outer, c.light, c.dark_shadow);
    fb.frame(outer.inset(1, 1, 1, 1), c.highlight, c.shadow);
    let (_, rows) = grid(s.titles.len());
    let x0 = EDGE + PAD;
    let y0 = EDGE + PAD;
    for (i, icon) in s.icons.iter().enumerate() {
        let (col, row) = ((i % PER_ROW) as i32, (i / PER_ROW) as i32);
        let cell = Rect::new(x0 + col * CELL, y0 + row * CELL, CELL, CELL);
        if i == s.selected {
            // The chosen window's icon: framed in the selection color, two pixels thick.
            fb.frame(cell.inset(1, 1, 1, 1), c.menu_highlight, c.menu_highlight);
            fb.frame(cell.inset(2, 2, 2, 2), c.menu_highlight, c.menu_highlight);
        }
        if let Some(icon) = icon {
            crate::colors16::draw_picture(fb, theme, icon, cell.x + (CELL - icon.width) / 2, cell.y + (CELL - icon.height) / 2);
        }
    }
    // The title, in a sunken box across the bottom.
    let box_y = y0 + rows * CELL + GAP;
    let title_box = Rect::new(x0, box_y, fb.width - 2 * x0, title_h(fonts));
    fb.frame(title_box, c.shadow, c.highlight);
    fb.frame(title_box.inset(1, 1, 1, 1), c.dark_shadow, c.light);
    if let Some(title) = s.titles.get(s.selected) {
        let inside = title_box.inset(4, 0, 4, 0);
        let text = fonts.regular.elide(title, inside.w);
        let w = fonts.regular.measure(&text);
        fonts.regular.draw(fb, inside.x + (inside.w - w) / 2, title_box.y + (title_box.h - fonts.regular.height) / 2, &text, c.text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seven_icons_to_a_row() {
        assert_eq!(grid(3), (3, 1));
        assert_eq!(grid(7), (7, 1));
        assert_eq!(grid(8), (7, 2));
        assert_eq!(grid(0), (1, 1));
    }

    #[test]
    fn tab_and_shift_tab_go_round() {
        let mut s = Switcher { icons: vec![None; 3], titles: vec!["a".into(), "b".into(), "c".into()], selected: 2 };
        s.step(false);
        assert_eq!(s.selected, 0);
        s.step(true);
        assert_eq!(s.selected, 2);
    }
}
