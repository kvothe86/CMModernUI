//! The club's Training screen, Overview tab, at 1280 wide and up: bigger row text, zebra rows on a
//! solid panel (no picture through the empty part), coloured morale words and condition, the form
//! "8-7-5-7-8" as five small bars. Known by its title "<Club> Training"; the cells by what they
//! say (a morale word, "79%", "8-7-5-7-8"), the heads by their words.

#![allow(static_mut_refs)]

use crate::*;

/// The screen is a club's Training screen (set by its title).
static mut ON: bool = false;
/// The head row's box, the list's panel, the rows' tops seen since the heads, the lowest row end.
static mut HEAD: (i32, i32) = (0, 0);
static mut PANEL: Option<(i32, i32, i32, i32)> = None;
static mut ROWS: Vec<i32> = Vec::new();
static mut ROWS_END: i32 = 0;
/// How many sizes up the row text goes: what the tightest cell allows (a smaller one found later
/// draws the screen again once).
static mut STEP: u32 = 3;

// (565-distinct from AREA, BACKGROUND and the see-through colours, so the picture stays out)
pub(crate) const SOLID: [u8; 3] = [0x1f, 0x23, 0x2a];
pub(crate) const ZEBRA: [u8; 3] = [0x2c, 0x32, 0x3b];
const HEADS: [&[u8]; 8] = [b"Inf", b"Name", b"Position", b"Age", b"Form", b"Morale", b"Cond.", b"Value"];

/// A new screen: everything forgotten.
pub unsafe fn forget() {
    ON = false;
    HEAD = (0, 0);
    PANEL = None;
    ROWS.clear();
    ROWS_END = 0;
    STEP = 3;
}

/// A full frame starts: the heads come first and begin the list again.
pub unsafe fn full_frame() {
    HEAD = (0, 0);
}

/// A screen title ("FC United Training"): this screen or not.
pub unsafe fn note_title(title: &[u8]) {
    let now = title.trim_ascii().ends_with(b" Training");
    if now != ON {
        ON = now;
        REDRAW = true; // (the list is drawn before the title)
    }
}

unsafe fn active() -> bool {
    ON && on(THEME_ON) && screen().0 >= 1280 && !MATCH
}

/// The list's panel: the smallest big one round the head, else where it stands at 1680x1050.
unsafe fn find_panel(x1: i32, y1: i32, x2: i32, y2: i32) -> (i32, i32, i32, i32) {
    let sw = screen().0;
    #[allow(static_mut_refs)]
    let found = PANELS.iter().filter(|p| p.0 <= x1 && p.2 >= x2 && p.1 <= y1 && p.3 >= y2 && p.3 - p.1 > 8 * (y2 - y1) && p.2 - p.0 > sw / 2 && p.0 >= bar_end(sw)).min_by_key(|p| (p.2 - p.0) * (p.3 - p.1));
    let t = TITLE;
    let p = found.copied().unwrap_or((t.0 + sx(24), y1 - sy(13), t.2 - sx(22), sy(880)));
    if trace() {
        log(&format!("training panel {p:?} (found {})", found.is_some()));
    }
    p
}

fn morale_colour(t: &[u8]) -> Option<[u8; 3]> {
    Some(match t {
        b"Superb" | b"Very Good" => [0x4c, 0xc0, 0x7a],
        b"Good" => [0x9c, 0xd0, 0x6c],
        b"Ok" | b"Okay" => GREY,
        b"Low" | b"Poor" => [0xe0, 0xa0, 0x40],
        b"Very Poor" | b"Abysmal" => [0xe0, 0x50, 0x48],
        _ => return None,
    })
}

/// "8-7-5-7-8": the games' marks, three or more.
fn form_marks(t: &[u8]) -> Option<Vec<i32>> {
    let parts: Vec<&[u8]> = t.split(|&c| c == b'-').collect();
    if parts.len() < 3 || !parts.iter().all(|p| !p.is_empty() && p.len() <= 2 && p.iter().all(u8::is_ascii_digit)) {
        return None;
    }
    parts.iter().map(|p| std::str::from_utf8(p).ok()?.parse::<i32>().ok()).collect()
}

/// A text of the screen. True: drawn here. False: the caller goes on with `font` (maybe bigger).
pub unsafe fn text(x1: i32, y1: i32, x2: i32, y2: i32, flags: u32, font: &mut u32, colour: u32, caret: i32, text: *const i8) -> bool {
    if !active() || caret >= 0 || text.is_null() || y2 - y1 >= 40 || *font >> 16 != 0xffff {
        return false;
    }
    let s = std::ffi::CStr::from_ptr(text).to_bytes();
    let t = s.trim_ascii();
    if t.is_empty() || s.starts_with(b"     ") {
        return false;
    }
    let h = y2 - y1;
    // the heads: a size up; the first of them starts the list again
    if HEADS.contains(&t) {
        if (y1, y2) != HEAD {
            HEAD = (y1, y2);
            ROWS.clear();
            ROWS_END = 0;
            let p = find_panel(x1, y1, x2, y2);
            PANEL = Some(p);
            fill(p.0 + 2, p.1 + 2, p.2 - 2, p.3 - 2, SOLID);
            fill(p.0 + 2, y2 + 2, p.2 - 2, y2 + 3, [0x3a, 0x41, 0x4c]);
        }
        *font = font_up(*font, text, x2 - x1 - 4, h, 1, 4);
        return false;
    }
    let (Some(p), true) = (PANEL, HEAD.1 > 0) else { return false };
    if y1 <= HEAD.0 || y2 > p.3 || x1 < p.0 || x2 > p.2 + 4 {
        return false;
    }
    // the row: its band when first seen (every other row lighter), then this cell's box again
    // (the game's own boxes may have been drawn over it)
    let k = match ROWS.iter().position(|&r| (r - y1).abs() <= 2) {
        Some(k) => k,
        None => {
            ROWS.push(y1);
            ROWS_END = ROWS_END.max(y2);
            fill(p.0 + 2, y1, p.2 - 2, y2, if ROWS.len() % 2 == 0 { ZEBRA } else { SOLID });
            ROWS.len() - 1
        }
    };
    let band = if k % 2 == 1 { ZEBRA } else { SOLID };
    // the status cell (Inj, Unh, Ctr...) left of the name: the caller's badge, in the bigger font
    let left = x1 < p.0 + (p.2 - p.0) / 5;
    let status = left && status_badge(t).is_some();
    let want = font_up(*font, text, x2 - x1 - 6, h - 3, 3, 4) - *font;
    if want < STEP && !status {
        REDRAW = true;
        STEP = want;
    }
    *font += STEP.min(want);
    if status {
        return false;
    }
    fill(x1, y1, x2, y2, band);
    let draw = game::<extern "C" fn(i32, i32, i32, i32, u32, u32, u32, *const i8, i32)>(TEXT_BOX_ORIG);
    let ink = |c: [u8; 3]| colour & !0xffff | rgb(c) as u32;
    // the form: five bars, the height by the mark (1..10), the colour as the attribute bars'
    if let Some(marks) = form_marks(t) {
        let n = marks.len() as i32;
        let bw = (((x2 - x1 - 6) / n) * 2 / 3).clamp(3, 9);
        let gap = (bw / 2).max(2);
        let left_x = (x1 + x2) / 2 - (n * bw + (n - 1) * gap) / 2;
        let top = y1 + 3;
        let full = (y2 - 3) - top;
        for (i, &m) in marks.iter().enumerate() {
            let bx = left_x + i as i32 * (bw + gap);
            fill(bx, top, bx + bw, y2 - 3, [0x36, 0x3c, 0x46]);
            let up = (full * m.clamp(1, 10) / 10).max(3);
            fill(bx, y2 - 3 - up, bx + bw, y2 - 3, level_colour(m.clamp(1, 10) * 2));
        }
        return true;
    }
    let c = if let Some(c) = morale_colour(t) {
        ink(c)
    } else if t == b"Inj" {
        ink([0xe0, 0x50, 0x48])
    } else if let Some(p) = t.strip_suffix(b"%").and_then(|v| std::str::from_utf8(v).ok()?.parse::<i32>().ok()) {
        ink(fit_colour(p))
    } else if left {
        ink([0xa8, 0xb4, 0xc4]) // the training kind
    } else {
        colour
    };
    draw(x1, y1, x2, y2, flags, *font, c, text, -1);
    true
}

/// The flip: the panel's empty part under the last row solid too.
pub unsafe fn flip() {
    if let (true, Some(p)) = (active(), PANEL) {
        if ROWS_END > 0 && ROWS_END < p.3 - 2 {
            fill(p.0 + 2, ROWS_END, p.2 - 2, p.3 - 2, SOLID);
        }
    }
}
