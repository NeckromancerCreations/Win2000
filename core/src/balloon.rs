//! Windows 2000's balloon tips: what a program says from its notification icon
//! (Shell_NotifyIcon with NIF_INFO) in a pale yellow balloon with rounded corners and a tail
//! pointing at the icon, a bold title over the text. A click anywhere on it closes it.
//!
//! PROVISIONAL: the sizes are as remembered from Windows 2000, not yet measured on the
//! Reference PC. Windows 2000's own pictures for "information", "warning" and "error" are not
//! in Bevel95's art; a balloon shows a picture only when the program gives one (its own icon).

use crate::fb::{Framebuffer, Icon, Rect};
use crate::text::Fonts;
use crate::theme::Theme;

/// The color the balloon's window leaves see-through (outside the corners and the tail).
pub const SEE_THROUGH: u32 = 0x00FF_00FF;
/// The text wraps at this width.
const TEXT_W: i32 = 260;
const PAD_X: i32 = 10;
const PAD_Y: i32 = 8;
/// Between the title and the text, and between a picture and the title.
const GAP: i32 = 5;
const RADIUS: i32 = 7;
/// The tail: this tall and this wide where it meets the balloon.
pub const TAIL: i32 = 16;

/// What a balloon says.
#[derive(Clone, Debug, Default)]
pub struct Balloon {
    pub title: String,
    pub text: String,
    pub icon: Option<Icon>,
}

/// Where the parts of a balloon go, at 1×.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shape {
    pub w: i32,
    pub h: i32,
    /// The rounded body (the tail is outside it).
    pub body: Rect,
    /// Where the tail meets the body, from the left; its point is straight below (or above).
    pub tail_x: i32,
    /// The tail points down (the bar is below), else up.
    pub down: bool,
}

fn lines(fonts: &Fonts, b: &Balloon) -> Vec<String> {
    b.text.split('\n').flat_map(|para| crate::dialog::wrap(fonts.regular, para.trim_end_matches('\r'), TEXT_W)).collect()
}

/// The balloon's shape for `b`, its tail pointing down (or up) at `tail_x` from its left
/// (clamped so the tail stays under the straight part of the edge).
pub fn shape(fonts: &Fonts, b: &Balloon, down: bool, tail_x: i32) -> Shape {
    let text_lines = lines(fonts, b);
    let text_w = text_lines.iter().map(|l| fonts.regular.measure(l)).max().unwrap_or(0);
    let icon_w = b.icon.as_ref().map_or(0, |i| i.width + GAP);
    let title_w = if b.title.is_empty() { 0 } else { icon_w + fonts.bold.measure(&b.title) };
    let title_h = if b.title.is_empty() { 0 } else { fonts.bold.height.max(b.icon.as_ref().map_or(0, |i| i.height)) + GAP };
    let w = 2 * PAD_X + text_w.max(title_w).max(4 * RADIUS);
    let body_h = 2 * PAD_Y + title_h + text_lines.len() as i32 * fonts.regular.height;
    let body = Rect::new(0, if down { 0 } else { TAIL }, w, body_h);
    let tail_x = tail_x.clamp(RADIUS + 1, w - RADIUS - TAIL - 1);
    Shape { w, h: body_h + TAIL, body, tail_x, down }
}

/// Whether (x, y) is part of the balloon (body or tail).
fn inside(s: &Shape, x: i32, y: i32) -> bool {
    let b = s.body;
    if b.contains(x, y) {
        // The corners: outside a circle of RADIUS around each corner's center.
        let cx = if x < b.x + RADIUS { b.x + RADIUS } else if x >= b.right() - RADIUS { b.right() - RADIUS - 1 } else { x };
        let cy = if y < b.y + RADIUS { b.y + RADIUS } else if y >= b.bottom() - RADIUS { b.bottom() - RADIUS - 1 } else { y };
        let (dx, dy) = (x - cx, y - cy);
        return dx * dx + dy * dy <= RADIUS * RADIUS;
    }
    // The tail: a right triangle, its upright edge at tail_x, its point TAIL away from the body.
    let d = if s.down { y - b.bottom() } else { b.y - 1 - y };
    (0..TAIL).contains(&d) && x >= s.tail_x && x < s.tail_x + TAIL - d
}

/// Paints the balloon filling `fb` (made `shape.w` × `shape.h`): `SEE_THROUGH` around it.
pub fn paint(fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts, b: &Balloon, s: &Shape) {
    let c = &theme.colors;
    for y in 0..s.h {
        for x in 0..s.w {
            let color = if !inside(s, x, y) {
                SEE_THROUGH
            } else if [(0, -1), (0, 1), (-1, 0), (1, 0)].iter().any(|&(dx, dy)| !inside(s, x + dx, y + dy)) {
                c.tip_border
            } else {
                c.tip_face
            };
            fb.set(x, y, color);
        }
    }
    let mut y = s.body.y + PAD_Y;
    let x = s.body.x + PAD_X;
    if !b.title.is_empty() {
        let mut tx = x;
        let line_h = fonts.bold.height.max(b.icon.as_ref().map_or(0, |i| i.height));
        if let Some(icon) = &b.icon {
            crate::colors16::draw_picture(fb, theme, icon, x, y + (line_h - icon.height) / 2);
            tx += icon.width + GAP;
        }
        fonts.bold.draw(fb, tx, y + (line_h - fonts.bold.height) / 2, &b.title, c.tip_text);
        y += line_h + GAP;
    }
    for line in lines(fonts, b) {
        fonts.regular.draw(fb, x, y, &line, c.tip_text);
        y += fonts.regular.height;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(down: bool) -> Shape {
        Shape { w: 100, h: 60, body: Rect::new(0, if down { 0 } else { TAIL }, 100, 44), tail_x: 60, down }
    }

    #[test]
    fn the_tail_points_at_the_icon() {
        let d = s(true);
        assert!(inside(&d, 60, 44 + TAIL - 1), "the point, straight below the root");
        assert!(!inside(&d, 59, 50) && !inside(&d, 70, 59));
        let u = s(false);
        assert!(inside(&u, 60, 0) && inside(&u, 70, TAIL - 1));
    }

    #[test]
    fn corners_are_round() {
        let d = s(true);
        assert!(!inside(&d, 0, 0) && !inside(&d, 99, 43));
        assert!(inside(&d, 50, 0) && inside(&d, 0, 20));
    }
}
