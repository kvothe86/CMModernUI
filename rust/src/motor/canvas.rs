// What the big pages (dashboard, CM Challenge) are drawn with: boxes, lines, dots, texts and icons in screen pixels. While
// a page is only laid out (`dry`, where the screen is built) nothing is drawn: only what can be clicked is collected.

use super::cmui::latin1;
use super::{exe, icon_mask, pack_pixel, paint_mask, text_width as game_text_width, SCREEN_PIXEL_FORMAT};
use core::cell::Cell;
pub(crate) use super::on_edge;
pub(crate) use cm0102_base::hd;
use std::ffi::CString;

/// left, top, right, bottom in pixels.
pub(crate) type Rect = (i32, i32, i32, i32);

thread_local! { static DRY: Cell<bool> = const { Cell::new(false) }; }

/// Lays a page out without drawing it.
pub(crate) fn laid_out(page: impl FnOnce()) {
    DRY.set(true);
    page();
    DRY.set(false);
}

/// The page is only laid out, not drawn.
pub(crate) fn dry() -> bool {
    DRY.get()
}

pub(crate) fn wider(c: [u8; 3]) -> [i32; 3] {
    c.map(i32::from)
}

pub(crate) unsafe fn paint(rect: [i32; 4], shade: impl Fn(i32, i32) -> ([i32; 3], f32)) {
    if !dry() {
        super::paint(rect, shade);
    }
}

pub(crate) unsafe fn paint_shape(rect: [i32; 4], snapped: bool, shade: impl Fn(f32, f32) -> ([i32; 3], f32) + Sync) {
    if !dry() {
        super::paint_shape(rect, snapped, shade);
    }
}

pub(crate) unsafe fn tall(font: u32) -> i32 {
    exe::font_get_height(font as i32)
}

pub(crate) unsafe fn text_width(font: u32, text: &[u8]) -> i32 {
    game_text_width(font as usize, text)
}

/// The first of the fonts in which a text fits, else the last.
pub(crate) unsafe fn fit_font(fonts: &[u32], s: &[u8], width: i32) -> u32 {
    fonts.iter().copied().find(|&f| text_width(f, s) <= width).unwrap_or(fonts[fonts.len() - 1])
}

/// A line of text at x (`align` 0 its left, 1 its middle, 2 its right), in the middle of y1 to y2.
pub(crate) unsafe fn text_at(x: i32, y1: i32, y2: i32, font: u32, colour: [u8; 3], s: &[u8], align: i32) {
    if dry() {
        return;
    }
    let w = text_width(font, s);
    let left = x - w * align / 2;
    let text = CString::new(s).unwrap_or_default();
    let word = pack_pixel(colour[0], colour[1], colour[2], SCREEN_PIXEL_FORMAT) as u32;
    exe::gui_draw_text_box(left, y1, left + w + 4, y2, 1, font, word, text.as_ptr() as usize, -1);
}

/// As much of a text as fits in `width`.
pub(crate) unsafe fn clip_text(font: u32, s: &[u8], width: i32) -> Vec<u8> {
    let mut t = s.to_vec();
    while !t.is_empty() && text_width(font, &t) > width {
        t.pop();
    }
    t
}

pub(crate) unsafe fn fill(x1: i32, y1: i32, x2: i32, y2: i32, c: [u8; 3]) {
    paint([x1, y1, x2, y2], |_, _| (wider(c), 1.0));
}

pub(crate) unsafe fn dot(cx: i32, cy: i32, r: i32, c: [u8; 3]) {
    paint_shape([cx - r, cy - r, cx + r, cy + r], false, |x, y| (wider(c), hd::rim(r as f32 + 0.5 - (x - cx as f32).to(y - cy as f32))));
}

/// How far a pixel lies outside the round corners of a rectangle.
pub(crate) fn past_corner(x: f32, y: f32, r: Rect, radius: f32) -> f32 {
    let out = |p: f32, from: i32, to: i32| (from as f32 + radius - p - 0.5).max(p + 0.5 - to as f32 + radius).max(0.0);
    out(x, r.0, r.2).to(out(y, r.1, r.3))
}

/// The length of (x, y). For the drawing code: `f32::hypot` is a call into the C library, and one for every pixel made a
/// screen take 0.2 to 0.4 s.
pub(crate) trait Far {
    fn to(self, y: f32) -> f32;
}

impl Far for f32 {
    #[inline(always)]
    fn to(self, y: f32) -> f32 {
        (self * self + y * y).sqrt()
    }
}

pub(crate) unsafe fn rounded(x1: i32, y1: i32, x2: i32, y2: i32, c: [u8; 3], radius: i32) {
    paint_shape([x1, y1, x2 - 1, y2 - 1], true, |x, y| (wider(c), hd::rim(radius as f32 + 0.5 - past_corner(x, y, (x1, y1, x2, y2), radius as f32))));
}

/// A line `w` pixels wide.
pub(crate) unsafe fn seg(x0: f32, y0: f32, x1: f32, y1: f32, w: f32, c: [u8; 3]) {
    let (dx, dy) = (x1 - x0, y1 - y0);
    let length = (dx * dx + dy * dy).max(1e-6);
    let rect = [x0.min(x1) - w - 1.0, y0.min(y1) - w - 1.0, x0.max(x1) + w + 1.0, y0.max(y1) + w + 1.0].map(|v| v as i32);
    paint_shape(rect, false, |x, y| {
        let (px, py) = (x + 0.5, y + 0.5);
        let t = (((px - x0) * dx + (py - y0) * dy) / length).clamp(0.0, 1.0);
        (wider(c), hd::rim(w / 2.0 + 0.5 - (x0 + t * dx - px).to(y0 + t * dy - py)))
    });
}

/// A filled shape with these corners.
pub(crate) unsafe fn polygon(points: &[(f32, f32)], c: [u8; 3]) {
    let (mut x1, mut y1, mut x2, mut y2) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for &(x, y) in points {
        (x1, y1, x2, y2) = (x1.min(x), y1.min(y), x2.max(x), y2.max(y));
    }
    paint_shape([x1, y1, x2, y2].map(|v| v as i32), false, |x, y| {
        let (x, y) = (x + 0.5, y + 0.5);
        let mut inside = false;
        for (k, a) in points.iter().enumerate() {
            let b = points[(k + 1) % points.len()];
            if (a.1 > y) != (b.1 > y) && x < a.0 + (y - a.1) / (b.1 - a.1) * (b.0 - a.0) {
                inside = !inside;
            }
        }
        (wider(c), inside as i32 as f32)
    });
}

pub(crate) unsafe fn draw_crest(name: &[u8], x: i32, y: i32, size: i32) {
    if !dry() {
        super::draw_crest(name, x, y, size);
    }
}

/// An icon of Windows' icon font, its middle at cx.
pub(crate) unsafe fn draw_icon(code: u32, cx: i32, top: i32, size: i32, c: [u8; 3]) {
    if dry() || size < 4 {
        return;
    }
    paint_mask([cx - size / 2, top, size, size], &icon_mask(code, size), |size| icon_mask(code, size), |_, _| wider(c));
}

/// A text over more lines between x1 and x2, `*` around what is gold, ` | ` a new paragraph.
pub(crate) unsafe fn report_text(x1: i32, y1: i32, x2: i32, y2: i32, font: u32, line: i32, text: &[u8]) {
    let space = text_width(font, b"a a") - text_width(font, b"aa");
    let (mut x, mut y) = (x1, y1);
    for (k, part) in text.split(|&c| c == b'*').enumerate() {
        for word in part.split(|&c| c == b' ').filter(|w| !w.is_empty()) {
            if word == b"|" {
                (x, y) = (x1, y + line * 3 / 2);
                continue;
            }
            let w = text_width(font, word);
            if b".,:)".contains(&word[0]) && x > x1 {
                x -= space; // (it stays on the name before it)
            } else if x + w > x2 && x > x1 {
                (x, y) = (x1, y + line);
            }
            if y + line > y2 {
                return;
            }
            text_at(x, y, y + line, font, if k % 2 == 1 { [0xe0, 0xb8, 0x50] } else { [0xd8, 0xdc, 0xe2] }, word, 0);
            x += w + space;
        }
    }
}

/// The rectangle of the 800 x 600 layout on the screen, and back.
pub(crate) unsafe fn on_screen([x1, y1, x2, y2]: [i32; 4]) -> [i32; 4] {
    use super::{display_coords_scaled, scale_x_1080, scale_y_1080};
    if display_coords_scaled() { [scale_x_1080(x1), scale_y_1080(y1), scale_x_1080(x2), scale_y_1080(y2)] } else { [x1, y1, x2, y2] }
}

pub(crate) unsafe fn in_layout((x1, y1, x2, y2): Rect) -> [i32; 4] {
    if !super::display_coords_scaled() {
        return [x1, y1, x2, y2];
    }
    let (x, y) = (|x: i32| ((x - 127) * 256 + 325) / 650 + 90, |y: i32| (y * 256 + 230) / 460);
    [x(x1), y(y1), x(x2), y(y2)]
}

/// Puts a page's text on the screen as widgets that show nothing, a part each: a widget's text holds 256 bytes.
pub(crate) unsafe fn send_page(mark: &str, page: &str) {
    let sent: Vec<char> = page.replace('\t', "\u{1}").replace('\n', "\u{2}").chars().collect();
    for part in sent.chunks(240) {
        super::picture_at([0x64, 0x50, 0x65, 0x51], &format!("{mark}{}", part.iter().collect::<String>()));
    }
}

/// The page `send_page` put before widget `item`, which starts with `own` as do the pictures between them.
pub(crate) unsafe fn sent_page(item: usize, mark: &str, own: &str) -> String {
    use super::{display_item, display_list};
    let mut parts: Vec<&[u8]> = Vec::new();
    for back in 1.. {
        let text = item - back * display_list::ITEM_SIZE + display_item::TEXT;
        let text = core::slice::from_raw_parts(text as *const u8, super::c_string_len(text));
        if let Some(part) = text.strip_prefix(mark.as_bytes()) {
            parts.push(part);
        } else if !text.starts_with(own.as_bytes()) {
            break;
        }
    }
    parts.reverse();
    latin1(&parts.concat()).replace('\u{1}', "\t").replace('\u{2}', "\n")
}
