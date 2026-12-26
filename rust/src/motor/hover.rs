use super::display_item as d;
use super::*;

// What the mouse stands on lights up (option `ModernLook`): the clickable pictures (chips, tiles, rows of the news) and the
// clickable places without a face of their own (the words of a story, the rows of a page). The game lights its own buttons
// itself. The screen under the light is kept and put back before anything is drawn over it.

struct Lit {
    item: usize,
    rect: [i32; 4],
    under: usize,
}

static mut LIT: Option<Lit> = None;
/// The widget under the mouse that may light up, noted by the hit test; the last one drawn wins.
static mut UNDER_MOUSE: usize = 0;

unsafe fn rect_of(item: usize) -> [i32; 4] {
    [read_i32(item + d::X1), read_i32(item + d::Y1), read_i32(item + d::X2), read_i32(item + d::Y2)]
}

unsafe fn may_light(item: usize) -> bool {
    let style = read_u32(item + d::STYLE);
    let [x1, y1, x2, y2] = rect_of(item);
    // (not a page that is one large button)
    read_u32(item + d::ID) != 0 && (style & PICTURE != 0 || style & 0x30 == 0 && read_u8(item + d::TEXT) == 0)
        && (x2 - x1) as i64 * (y2 - y1) as i64 * 5 < read_i32(SCREEN_WIDTH) as i64 * read_i32(SCREEN_HEIGHT) as i64
}

/// The hit test found the mouse on a clickable widget.
pub(crate) unsafe fn hover_on(item: usize) {
    if on(Opt::ModernLook) {
        if may_light(item) {
            UNDER_MOUSE = item;
        } else if let Some(card) = match_card_of(item) {
            UNDER_MOUSE = card;
        }
    }
}

/// The card (`match_row_card`) of the match row a link stands in.
unsafe fn match_card_of(item: usize) -> Option<usize> {
    let a = read_i16(item + d::AREA);
    if a == -1 || !matches!(read_u32(item + d::ID), 0x7d2 | 0x7d3 | 0x7d5 | 0x7d6) {
        return None;
    }
    let ar = guio_area_of(item, a);
    (0..read_i16(ar + guio_area_fields::ITEM_LIST_COUNT).max(0) as usize)
        .map(|k| read_i16(ar + guio_area_fields::ITEM_LIST + k * 2))
        .take_while(|&k| k != -1)
        .map(|k| read_usize(item + guio_more::ITEMS) + k as usize * display_list::ITEM_SIZE)
        .find(|&i| read_u32(i + d::STYLE) & PICTURE != 0 && read_i32(i + d::ROW) == read_i32(item + d::ROW)
            && core::slice::from_raw_parts((i + d::TEXT) as *const u8, 8) == b"cmp:row,")
}

/// Before something is drawn in `rect`: a light there goes off.
#[allow(static_mut_refs)]
pub(crate) unsafe fn hover_before(rect: [i32; 4]) {
    if LIT.as_ref().is_some_and(|l| rect[0] <= l.rect[2] && rect[2] >= l.rect[0] && rect[1] <= l.rect[3] && rect[3] >= l.rect[1]) {
        hover_off();
    }
}

pub(crate) unsafe fn hover_before_item(item: usize) {
    hover_before(rect_of(item));
}

/// The whole screen is drawn anew: what was under the light is out of date.
#[allow(static_mut_refs)]
pub(crate) unsafe fn hover_forget() {
    UNDER_MOUSE = 0;
    if let Some(l) = LIT.take() {
        exe::gui_free_image(l.under);
    }
}

/// Puts the screen back as it was without the light.
#[allow(static_mut_refs)]
pub(crate) unsafe fn hover_off() {
    if let Some(l) = LIT.take() {
        exe::gui_restore_screen_image(l.rect[0], l.rect[1], l.under);
        exe::gui_free_image(l.under);
        exe::graphics_flip_rect(l.rect[0] as u32, l.rect[1] as u32, l.rect[2] as u32, l.rect[3] as u32);
    }
}

/// After the hit test: the light goes to the widget it noted, or off.
#[allow(static_mut_refs)]
pub(crate) unsafe fn hover_moved() {
    let item = core::mem::take(&mut UNDER_MOUSE);
    let rect = if item == 0 { [0; 4] } else { rect_of(item) };
    if LIT.as_ref().map_or(item == 0, |l| l.item == item && l.rect == rect) {
        return;
    }
    hover_off();
    let mut r = [0i32; 4];
    if item == 0 || clip_rect_to_surface(rect[0], rect[1], rect[2], rect[3], &mut r) == 0 {
        return;
    }
    let under = exe::gui_save_screen_image(r[0], r[1], r[2], r[3], 0usize);
    if under != 0 {
        if core::slice::from_raw_parts((item + d::TEXT) as *const u8, 8) == b"cmp:row," {
            // a match: a gold frame round its row
            paint_shape(r, true, |x, y| if on_edge(x, y, r) { ([0xe0, 0xb8, 0x50], 1.0) } else { ([0xe0, 0xb8, 0x50], 0.10) });
        } else {
            paint(r, |_, _| ([0xff; 3], 0.16));
        }
        exe::graphics_flip_rect(r[0] as u32, r[1] as u32, r[2] as u32, r[3] as u32);
        LIT = Some(Lit { item, rect, under });
    }
}
