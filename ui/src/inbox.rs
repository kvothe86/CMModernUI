//! The news screen as an inbox (part of the `news` switch, user 2026-11-30, mockup
//! `ui\docs\news_inbox_mockup.html`): the list down the left, the story on the right, Respond in
//! gold under the story (friends: "Respond was hard to see"). The build, news_screens_build_news_screen
//! (0x7881e0), lays the screen out in 800x600 grid units (the same in every resolution's exe; the
//! game scales at drawing): its calls that place the list, the filter, Next Unread, the story and
//! Respond are pointed here and get the new boxes. Asm: `re\decomp\0x7881e0.asm`.
//!
//! The game's layout, from the list's top T (under the tabs, ~126): list 110..780 x T..T+0x5a,
//! filter 0x195..0x28f and Next Unread 0x28f..0x30c at T+0x5f (20 high), Respond 0x6e..0xeb on that
//! row, the story's header 0x6e..0x30c at T+0x78 (0x23 high), its body from T+0xa0 down.

use crate::*;

const BUILD: usize = 0x7881e0;
const BUILD_LEN: usize = 4256;
const ADD_AREA: usize = 0x55fba0; // Display::add_area, thiscall, 11 stack args
const ADD_ITEM: usize = 0x55f990; // Display::add_item, thiscall, 18 stack args
const ADD_TEXT_ITEM: usize = 0x803fd0; // ScreenManager::add_text_item, thiscall, 11 stack args
const ADD_TEXT_BUTTON: usize = 0x804030; // ScreenManager, a text item with a handler, 12 stack args
const AREA_TEXT: usize = 0x4aeaf0; // Text into an area (area, x1, x2, ...), thiscall, 8 stack args
/// `mov eax, 0x5a` (0x78872f): the list's height the build counts its rows by (90 / row height).
const ROWS_HEIGHT: usize = 0x788730;

/// The list's column and the story's (grid units): the list wider on a small screen, its rows one line.
fn left() -> (i32, i32) {
    if small_screen() { (110, 400) } else { (110, 370) }
}

fn right() -> (i32, i32) {
    if small_screen() { (410, 780) } else { (380, 780) }
}
/// A button row's height (the filter's, Next Unread's) and the gap under it.
const BAR: i32 = 20;
const GAP: i32 = 4;
/// Next Unread's width, at the right of the second row.
const NEXT_W: i32 = 85;
/// A large screen: the filter, Teletext, Mark all read and Next Unread on one row (user
/// 2026-12-01, a mockup: one row of list more); the filter's label then this wide, Next Unread that.
/// (off again, user 2026-12-01: the filter is a field to type in, and on one row it lost its
/// room; the label, the buttons and the field fought over the row in three tries. The two rows of
/// before, the field full width on the first.)
pub(crate) fn one_row() -> bool {
    false
}
const FILTER_W: i32 = 54;
const NEXT_W1: i32 = 72;

/// Where Teletext starts on the button row (pixels): past the filter when the row is one.
pub fn buttons_left() -> i32 {
    px((left().0 + if one_row() { FILTER_W + GAP } else { 0 }, 0, 0, 0)).0
}

static mut ACTIVE: bool = false;
/// The right end of the game's news list rows (pixels, the largest seen: `news::row`).
pub static mut LIST_RIGHT: i32 = 0;
/// The list's top (the game's T) and the story's bottom, as the last build had them.
static mut TOP: i32 = 126;
static mut BOTTOM: i32 = 501;
/// Respond this build: its box (grid units), its label, whether it is a button (the game's text
/// form, 0x803fd0, is no button).
static mut RESPOND: Option<((i32, i32, i32, i32), Vec<u8>, bool)> = None;
/// When Respond was placed (the list's area clears only an older one).
static mut PLACED: Option<std::time::Instant> = None;
/// The game's label buffer the build writes Respond's words into.
const LABEL: usize = 0xde1f64;
/// The list's columns: date, headline (the game's 1:4 left the headline too little room).
static WIDTHS: [u8; 2] = [2, 7];

pub unsafe fn install() {
    let code = BUILD as *const u8;
    if *code.add(ROWS_HEIGHT - 1 - BUILD) != 0xb8 || rd::<i32>(ROWS_HEIGHT) != 0x5a {
        log("inbox: the news build is not the one known, left alone");
        return;
    }
    patch_calls(BUILD, BUILD_LEN, ADD_AREA, area as usize, 6);
    patch_calls(BUILD, BUILD_LEN, ADD_ITEM, item as usize, 2);
    patch_calls(BUILD, BUILD_LEN, ADD_TEXT_ITEM, text_item as usize, 2);
    patch_calls(BUILD, BUILD_LEN, ADD_TEXT_BUTTON, text_button as usize, 2);
    patch_calls(BUILD, BUILD_LEN, AREA_TEXT, area_text as usize, 3);
    ACTIVE = true;
}

pub unsafe fn active() -> bool {
    ACTIVE
}

fn px(r: (i32, i32, i32, i32)) -> (i32, i32, i32, i32) {
    let (w, h) = screen();
    (r.0 * w / 800, r.1 * h / 600, r.2 * w / 800, r.3 * h / 600)
}

/// The left edge of the list column and the story column, in pixels.
pub fn list_left() -> i32 {
    px((left().0, 0, 0, 0)).0
}

/// Whether a text at x (pixels) is in the story column of the news screen.
pub unsafe fn in_story(x: i32) -> bool {
    // Right of where the game's own list rows end, as the game's layout had it with "below the
    // selected row" (`y1 > SELECTED_ROW.0`): measured, not worked out from the 800 grid, which is
    // off on the user's screen (the game drew "Dunmere Reserves win" from x 785, px() put the
    // story column at 798, the list's rows end at 717: trace 2026-12-01). Before any row is
    // seen: the list column's right edge from the grid.
    let edge = if LIST_RIGHT > 0 { LIST_RIGHT } else { px((left().1, 0, 0, 0)).0 };
    ACTIVE && news::list_now() && x > edge
}

/// The news' Respond on screen now: its box in pixels, its label, whether it is a button.
#[allow(static_mut_refs)]
pub unsafe fn respond() -> Option<((i32, i32, i32, i32), Vec<u8>, bool)> {
    let shown = ACTIVE && news::list_now();
    // (else the game's own button in the header, for the story it was drawn with: pixels)
    let story = crate::SELECTED_ROW.2.as_slice();
    RESPOND.as_ref().filter(|_| shown).map(|r| (px(r.0), r.1.clone(), r.2)).or_else(|| GAME_BUTTON.as_ref().filter(|b| shown && b.2 == story).map(|b| (b.0, b.1.clone(), true)))
}

/// A button the game drew in the story's header itself (its box in pixels, its label, the story).
pub static mut GAME_BUTTON: Option<((i32, i32, i32, i32), Vec<u8>, Vec<u8>)> = None;

/// The list's row count for its height: rows of ROW grid units (two lines each, the headline and
/// its category, `news::inbox_row`). The build counts its rows as 0x5a / the font's height (it pads
/// and scrolls by that count): that made the same count for the next build.
/// (one line on a small screen: 23 grid units were 23 px at 800x600, two lines did not fit)
fn row() -> i32 {
    if small_screen() { 16 } else { 23 }
}
const FONT_HEIGHT: usize = 0x5e5cd0; // font_get_height(font), cdecl

unsafe fn list_rows(rows: i32, height: i32) -> i32 {
    let n = (height / row()).clamp(1, 0xff);
    let fh = game::<extern "C" fn(i32) -> i32>(FONT_HEIGHT)(2).max(1);
    let counted = n * fh + fh / 2;
    if rd::<i32>(ROWS_HEIGHT) != counted {
        let mut old = 0;
        VirtualProtect(ROWS_HEIGHT as *mut u8, 4, 0x40, &mut old);
        (ROWS_HEIGHT as *mut i32).write_unaligned(counted);
        VirtualProtect(ROWS_HEIGHT as *mut u8, 4, old, &mut old);
    }
    rows & !0xff | n
}

#[allow(clippy::too_many_arguments)]
extern "thiscall" fn area(this: usize, x1: i32, y1: i32, x2: i32, y2: i32, cols: i32, widths: usize, rows: i32, extra: usize, a: u32, b: u32, c: i32) -> i32 {
    unsafe {
        let (mut r, mut widths, mut rows) = ((x1, y1, x2, y2), widths, rows);
        if (x1, x2, cols) == (0x6e, 0x30c, 2) {
            // the list: under the filter row and Teletext / Mark all read (cmui's, `news::mark_button`)
            TOP = y1;
            // (only a Respond of an earlier build: a contract offer's build adds its button before
            // the list, and the reset here lost "Offer Contract" under the story header, so the
            // signing could not be finished and Continue stayed grey on a client, night 17)
            // ponytail: a build is one synchronous call, 50 ms apart means another build
            #[allow(static_mut_refs)]
            if PLACED.is_none_or(|t| t.elapsed().as_millis() > 50) {
                RESPOND = None;
            }
            let top = TOP + if one_row() { BAR + GAP } else { 2 * (BAR + GAP) };
            rows = list_rows(rows, BOTTOM - top);
            widths = WIDTHS.as_ptr() as usize;
            r = (left().0, top, left().1, BOTTOM);
        } else if (x1, x2) == (0x195, 0x28f) {
            // the filter: the column's width, or its label's on one row
            // (one row: next to nothing, its dark box gone; the label is cmui's, before Teletext)
            r = (left().0, TOP, if one_row() { left().0 + 2 } else { left().1 }, TOP + BAR);
        } else if (x1, x2) == (0x6e, 0x30c) && y2 - y1 == 0x23 {
            r = (right().0, TOP, right().1, TOP + 0x23); // the story's header
        } else if (x1, x2) == (0x6e, 0x30c) && y1 > TOP + 0x78 {
            // the story's body, down to the game's bottom
            BOTTOM = y2;
            let (top, bottom) = (TOP + 0x28, y2);
            rows = rows & !0xff | ((rows & 0xff) * (bottom - top) / (y2 - y1).max(1)).clamp(1, 0xff);
            r = (right().0, top, right().1, bottom);
        }
        game::<extern "thiscall" fn(usize, i32, i32, i32, i32, i32, usize, i32, usize, u32, u32, i32) -> i32>(ADD_AREA)(this, r.0, r.1, r.2, r.3, cols, widths, rows, extra, a, b, c)
    }
}

/// Respond as a button (the game's 0x6e..0xeb on the filter row): the story header's right.
#[allow(clippy::too_many_arguments)]
extern "thiscall" fn item(this: usize, flags: u32, x1: i32, y1: i32, x2: i32, y2: i32, a6: u32, a7: u32, a8: u32, a9: u32, a10: u32, a11: u32, a12: u32, a13: u32, a14: u32, a15: u32, a16: u32, a17: u32, a18: u32) -> i32 {
    unsafe {
        if trace() {
            log(&format!("inbox item {x1},{y1}-{x2},{y2} flags {flags:#x}"));
        }
        let r = if (x1, x2) == (0x6e, 0xeb) { place_respond(true) } else { (x1, y1, x2, y2) };
        game::<extern "thiscall" fn(usize, u32, i32, i32, i32, i32, u32, u32, u32, u32, u32, u32, u32, u32, u32, u32, u32, u32, u32) -> i32>(ADD_ITEM)(this, flags, r.0, r.1, r.2, r.3, a6, a7, a8, a9, a10, a11, a12, a13, a14, a15, a16, a17, a18)
    }
}

/// Respond's box at the story header's top right (grid units), its words from the game's buffer.
unsafe fn place_respond(button: bool) -> (i32, i32, i32, i32) {
    // (on the date's row, right: on the headline's row it left a long headline ("Cambridge Utd
    // offer you the position of manager") a third of the others' size, night 14)
    let r = if small_screen() { (right().1 - 150, TOP + 8, right().1 - 12, TOP + 27) } else { (right().1 - 150, TOP + 17, right().1 - 12, TOP + 31) };
    let label: Vec<u8> = std::ffi::CStr::from_ptr(LABEL as *const i8).to_bytes().iter().copied().take(40).collect();
    RESPOND = Some((r, label, button));
    PLACED = Some(std::time::Instant::now());
    r
}

/// Next Unread (0x28f..0x30c) at the right of the second row; Respond's text forms in the header.
unsafe fn moved(x1: i32, y1: i32, x2: i32, y2: i32, button: bool) -> (i32, i32, i32, i32) {
    if trace() {
        log(&format!("inbox text item {x1},{y1}-{x2},{y2} button {button} label {:?}", latin1(std::ffi::CStr::from_ptr(LABEL as *const i8).to_bytes())));
    }
    match (x1, x2) {
        (0x28f, 0x30c) if one_row() => (left().1 - NEXT_W1, TOP, left().1, TOP + BAR),
        (0x28f, 0x30c) => (left().1 - NEXT_W, TOP + BAR + GAP, left().1, TOP + 2 * BAR + GAP),
        (0x6e, 0xeb) => place_respond(button),
        _ => (x1, y1, x2, y2),
    }
}

#[allow(clippy::too_many_arguments)]
extern "thiscall" fn text_item(this: usize, x1: i32, y1: i32, x2: i32, y2: i32, a5: u32, a6: u32, a7: u32, a8: u32, a9: u32, a10: u32, a11: u32) -> i32 {
    unsafe {
        let r = moved(x1, y1, x2, y2, false);
        game::<extern "thiscall" fn(usize, i32, i32, i32, i32, u32, u32, u32, u32, u32, u32, u32) -> i32>(ADD_TEXT_ITEM)(this, r.0, r.1, r.2, r.3, a5, a6, a7, a8, a9, a10, a11)
    }
}

#[allow(clippy::too_many_arguments)]
extern "thiscall" fn text_button(this: usize, x1: i32, y1: i32, x2: i32, y2: i32, a5: u32, a6: u32, a7: u32, a8: u32, a9: u32, a10: u32, a11: u32, a12: u32) -> i32 {
    unsafe {
        let r = moved(x1, y1, x2, y2, true);
        game::<extern "thiscall" fn(usize, i32, i32, i32, i32, u32, u32, u32, u32, u32, u32, u32, u32) -> i32>(ADD_TEXT_BUTTON)(this, r.0, r.1, r.2, r.3, a5, a6, a7, a8, a9, a10, a11, a12)
    }
}

/// The story's title and text lines (x 0x78..): moved with their areas into the story column.
#[allow(clippy::too_many_arguments)]
extern "thiscall" fn area_text(this: usize, area: i32, x1: i32, x2: i32, a4: u32, a5: u32, a6: u32, a7: u32, a8: u32) -> i32 {
    unsafe {
        // (the title, a7 3: it ends before Respond, or its link, "van den Herik", took Respond's click)
        let x2 = if x1 == 0x78 && a7 == 3 { right().1 - 154 } else { x2 };
        let x1 = if x1 == 0x78 { x1 + right().0 - 0x6e } else { x1 };
        game::<extern "thiscall" fn(usize, i32, i32, i32, u32, u32, u32, u32, u32) -> i32>(AREA_TEXT)(this, area, x1, x2, a4, a5, a6, a7, a8)
    }
}
