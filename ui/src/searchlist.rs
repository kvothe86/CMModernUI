//! Find > Player results ("Players Matching ..."), at 1280 wide and up: a solid panel with zebra
//! rows, row text as big as it fits, the hidden search's score as a coloured pill, positions light
//! blue, "No Club" / "No Division" grey. Known by its list title; cells by what they say. Name cells
//! are left to the caller (scout.rs puts its % after them at the flip), the Ability view is left alone.

#![allow(static_mut_refs)]

use crate::training::{SOLID, ZEBRA};
use crate::*;

static mut ON: bool = false;
/// The title's lower edge (the list is below it), the list's panel, whether this full frame has
/// filled it yet.
static mut TITLE_Y2: i32 = 0;
static mut PANEL: Option<(i32, i32, i32, i32)> = None;
static mut NEED: bool = true;
static mut ROWS: Vec<i32> = Vec::new();
static mut ROWS_END: i32 = 0;
static mut LAST_Y: i32 = i32::MIN;
/// How many sizes up the row text goes (the tightest cell decides; a smaller one found later draws
/// the screen again once).
static mut STEP: u32 = 2;

pub unsafe fn forget() {
    ON = false;
    TITLE_Y2 = 0;
    PANEL = None;
    NEED = true;
    ROWS.clear();
    ROWS_END = 0;
    LAST_Y = i32::MIN;
    STEP = 2;
}

/// A full frame starts: the panel is filled again at the first row.
pub unsafe fn full_frame() {
    NEED = true;
    ROWS.clear();
    ROWS_END = 0;
    LAST_Y = i32::MIN;
}

unsafe fn active() -> bool {
    ON && on(THEME_ON) && screen().0 >= 1280 && !MATCH
}

/// The right end of the bands: the list's scroll bar stays the game's.
unsafe fn right_of(p: (i32, i32, i32, i32)) -> i32 {
    p.2 - sx(30)
}

fn pill_colour(score: f32) -> [u8; 3] {
    match score {
        s if s >= 65.0 => [0x2e, 0x7d, 0x52],
        s if s >= 60.0 => [0x5a, 0x9a, 0x48],
        s if s >= 55.0 => [0x9a, 0x7a, 0x30],
        _ => [0x4a, 0x50, 0x58],
    }
}

/// "67.4": a score, one decimal.
fn score_of(t: &[u8]) -> Option<f32> {
    let (a, b) = std::str::from_utf8(t).ok()?.split_once('.')?;
    (!a.is_empty() && a.len() <= 3 && b.len() == 1 && a.bytes().chain(b.bytes()).all(|c| c.is_ascii_digit())).then(|| std::str::from_utf8(t).unwrap().parse::<f32>().unwrap_or(0.0))
}

/// A text of the screen. True: drawn here. False: the caller goes on with `font` (maybe bigger).
pub unsafe fn text(x1: i32, y1: i32, x2: i32, y2: i32, flags: u32, font: &mut u32, colour: u32, caret: i32, text: *const i8) -> bool {
    if text.is_null() || caret >= 0 {
        return false;
    }
    let s = std::ffi::CStr::from_ptr(text).to_bytes();
    let t = s.trim_ascii();
    if t.starts_with(b"Players Matching") && y1 < screen().1 / 3 {
        TITLE_Y2 = y2;
        if !ON {
            ON = true;
            REDRAW = true; // (the list may come before the title)
        }
        return false;
    }
    if !active() || t.is_empty() || y2 - y1 >= 40 || *font >> 16 != 0xffff || s.starts_with(b"     ") || y1 <= TITLE_Y2 || y1 >= screen().1 * 95 / 100 {
        return false;
    }
    // (the Ability view's cells are drawn by `ability_text`)
    if on(SEARCH_ABILITY) && SEARCH && search_view_bits().is_some_and(|p| rd::<u32>(p as usize) & ABILITY_VIEW != 0) {
        return false;
    }
    let h = y2 - y1;
    if NEED {
        let sw = screen().0;
        let found = PANELS.iter().filter(|p| p.0 <= x1 && p.2 >= x2 && p.1 <= y1 && p.3 >= y2 && p.1 >= TITLE_Y2 - sy(10) && p.3 - p.1 > 8 * h && p.2 - p.0 > sw / 2 && p.0 >= bar_end(sw)).min_by_key(|p| (p.2 - p.0) * (p.3 - p.1));
        if trace() {
            log(&format!("searchlist panel {found:?} for cell {x1},{y1}-{x2},{y2}"));
        }
        let Some(&p) = found else { return false };
        PANEL = Some(p);
        NEED = false;
        fill(p.0 + 2, p.1 + 2, right_of(p), p.3 - 2, SOLID);
    }
    let Some(p) = PANEL else { return false };
    if y2 > p.3 || x1 < p.0 || x2 > p.2 + 4 {
        return false;
    }
    let k = match ROWS.iter().position(|&r| (r - y1).abs() <= 2) {
        Some(k) => k,
        None => {
            ROWS.push(y1);
            ROWS.len() - 1
        }
    };
    ROWS_END = ROWS_END.max(y2);
    let band = if k % 2 == 1 { ZEBRA } else { SOLID };
    if LAST_Y != y1 {
        LAST_Y = y1;
        fill(p.0 + 2, y1, right_of(p), y2, band);
    }
    // (height less 7: a gap between the rows)
    let want = font_up(*font, text, x2 - x1 - 6, h - 7, 2, 5) - *font;
    if want < STEP {
        STEP = want;
        REDRAW = true;
    }
    *font += STEP.min(want);
    fill(x1, y1, x2.min(right_of(p)), y2, band);
    // a name: the caller draws it (scout.rs notes it for its %)
    if t.contains(&b',') {
        return false;
    }
    let draw = game::<extern "C" fn(i32, i32, i32, i32, u32, u32, u32, *const i8, i32)>(TEXT_BOX_ORIG);
    let ink = |c: [u8; 3]| colour & !0xffff | rgb(c) as u32;
    if let Some(score) = score_of(t) {
        let w = text_width(*font, t);
        let cx = (x1 + x2) / 2;
        pill(cx - w / 2 - 8, y1 + 2, cx + w / 2 + 8, y2 - 2, pill_colour(score));
        draw(x1, y1, x2, y2, 0xc, *font, ink(WHITE), text, -1);
        return true;
    }
    let c = if is_position(t) {
        CELL_TEXT
    } else if t == b"No Club" || t == b"No Division" {
        [0x7c, 0x88, 0x96]
    } else {
        LIGHT
    };
    draw(x1, y1, x2, y2, flags, *font, ink(c), text, -1);
    true
}

/// The private lists' extra cells (local::after_text draws positions, score and age after the name
/// cell, in the game's font): the font as this screen's rows have it.
pub unsafe fn grown(font: u32) -> u32 {
    if active() && PANEL.is_some() && font >> 16 == 0xffff { font + STEP } else { font }
}

/// A position cell of those: light blue here, gold elsewhere.
pub unsafe fn pos_cell(x: i32, y1: i32, y2: i32, font: u32, pos: &[u8]) {
    let on_screen = active() && PANEL.is_some();
    text_at(x, y1, y2, font, if on_screen { CELL_TEXT } else { GOLD }, pos, 0);
}

/// A score cell of those: a coloured pill here, light blue text elsewhere.
pub unsafe fn score_cell(x: i32, y1: i32, y2: i32, font: u32, score: f64) {
    let s = format!("{score:.1}");
    if !(active() && PANEL.is_some()) {
        return text_at(x, y1, y2, font, [0x9c, 0xc4, 0xe8], s.as_bytes(), 0);
    }
    let w = text_width(font, s.as_bytes());
    pill(x - 7, y1 + 3, x + w + 9, y2 - 3, pill_colour(score as f32));
    text_at(x + 1, y1, y2, font, WHITE, s.as_bytes(), 0);
}

/// The flip: the panel under the last row solid too.
pub unsafe fn flip() {
    if let (true, Some(p)) = (active(), PANEL) {
        if ROWS_END > 0 && ROWS_END < p.3 - 2 {
            fill(p.0 + 2, ROWS_END, right_of(p), p.3 - 2, SOLID);
        }
    }
}
