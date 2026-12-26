use super::canvas::{clip_text, fill, rounded, tall, text_at, text_width};
use super::cmui::form;
use super::match_card::{league_place, ordinal};
use super::*;
use std::ffi::CString;

// The Next Match tab as a match preview (option `MatchCard`, 1280 wide and up): a head-to-head band under the title
// (crests, home side first, league places, last five) and, right of the game's rows, both sides' last ten league and
// cup matches as bars. Also the lit row of the next match in the Fixtures tab. All of it is picture widgets whose text
// holds what is drawn, so a network client draws the same.

/// The height of the band and where the game's table ends beside the bars, in the 800 x 600 layout.
pub(crate) const BAND: usize = 0x40;
pub(crate) const TABLE_RIGHT: usize = 0x1f4;

const PANEL: [u8; 3] = [0x20, 0x23, 0x28];
const WHITE: [u8; 3] = [0xf4, 0xf6, 0xf8];
const MUTED: [u8; 3] = [0x9a, 0xa4, 0xb4];
const GOLD: [u8; 3] = [0xe0, 0xb8, 0x50];
const THEIRS: [u8; 3] = [0x6a, 0x9c, 0xd8];
const NAMES: [&str; 5] = ["Wins", "Draws", "Defeats", "Goals for", "Goals against"];

/// One club of the preview.
struct Side {
    club: usize,
    name: Vec<u8>,
    place: String,
    /// The last five, the oldest first.
    last: String,
    /// Of the last ten: wins, draws, defeats, goals for, goals against.
    stats: [i32; 5],
}

pub(crate) struct Preview {
    /// The home side first.
    sides: [Side; 2],
    /// Which of them is the club of the screen.
    ours: usize,
    competition: Vec<u8>,
}

/// Wins, draws, defeats, goals for and against of (for, against) results.
fn totals(results: &[(i32, i32)]) -> [i32; 5] {
    results.iter().fold([0; 5], |mut t, &(f, a)| {
        t[if f > a { 0 } else if f == a { 1 } else { 2 }] += 1;
        t[3] += f;
        t[4] += a;
        t
    })
}

/// The last five of (for, against) results given newest first, as "LDW", the oldest first.
fn last_five(results: &[(i32, i32)]) -> String {
    results.iter().take(5).rev().map(|&(f, a)| if f > a { 'W' } else if f == a { 'D' } else { 'L' }).collect()
}

unsafe fn text_of(at: usize) -> Vec<u8> {
    core::slice::from_raw_parts(at as *const u8, c_string_len(at)).to_vec()
}

unsafe fn side(club: usize) -> Side {
    let (day, year) = (read_i16(G_CURRENT_DATE) as i32, read_i16(G_CURRENT_DATE + 2) as i32);
    let start = if day >= 200 { (day - 200, year) } else { (day + 166, year - 1) };
    let results: Vec<(i32, i32)> = form::played(read_i32(club), start, (day, year), 40)
        .iter().filter(|r| !r.friendly).take(10).map(|r| (r.goals_for, r.against)).collect();
    let place = if exe::database_is_national_team(club) != 0 { None } else { league_place(club) };
    Side {
        club,
        name: text_of(club + club::SHORT_NAME),
        place: place.map_or(String::new(), |(p, n)| format!("{} of {n}", ordinal(p))),
        last: last_five(&results),
        stats: totals(&results),
    }
}

/// The preview of `club`'s match; None with the option off, for a reserve side or on a small screen.
pub(crate) unsafe fn preview(club: usize, reserves: usize, fixture: Fixture) -> Option<Preview> {
    let (home, away) = (fixture.home_club().addr(), fixture.away_club().addr());
    if !on(Opt::MatchCard) || reserves != 0 || read_i32(SCREEN_WIDTH) < 1280 || home == 0 || away == 0 {
        return None;
    }
    Some(Preview { sides: [side(home), side(away)], ours: (club != home) as usize, competition: form::comp_name(fixture.comp_id()) })
}

/// A picture widget with `text` at `rect`.
unsafe fn widget(rect: [usize; 4], mut text: Vec<u8>) {
    text.truncate(250);
    let text = CString::new(text).unwrap_or_default();
    picture_item(rect, text.as_ptr() as usize);
}

impl Preview {
    /// Whether both sides have matches for the bars.
    pub(crate) fn has_bars(&self) -> bool {
        self.sides.iter().all(|s| !s.last.is_empty())
    }

    /// The head-to-head band from `y` down.
    pub(crate) unsafe fn band(&self, y: usize) {
        let [a, b] = &self.sides;
        let text = [&b"nm.band:"[..], &a.name, b"|", a.place.as_bytes(), b"|", a.last.as_bytes(), b"|", &b.name, b"|", b.place.as_bytes(), b"|",
            b.last.as_bytes(), b"|", &self.competition].concat();
        widget([0x6e, y, 0x30c, y + BAND], text);
        for (k, side) in self.sides.iter().enumerate() {
            let x = if k == 0 { 0x74 } else { 0x2d6 };
            picture_item([x, y + 8, x + 0x30, y + BAND - 8], side.club + club::SHORT_NAME);
        }
    }

    /// The bars beside the table, from `y` down.
    pub(crate) unsafe fn bars(&self, y: usize, bottom: usize) {
        let [a, b] = &self.sides;
        let numbers = |s: &Side| s.stats.map(|v| v.to_string()).join(",");
        let text = [&b"nm.bars:"[..], &a.name, b"|", &b.name, format!("|{}|{}|{}", self.ours, numbers(a), numbers(b)).as_bytes()].concat();
        widget([TABLE_RIGHT + 6, y, 0x30c, (y + 6 * 0x1a).min(bottom)], text);
    }
}

/// The largest of the fonts that is at most `high` tall and in which the text is at most `wide`.
pub(crate) unsafe fn font_for(s: &[u8], wide: i32, high: i32) -> u32 {
    [5u32, 3, 2].into_iter().find(|&f| tall(f) <= high && text_width(f, s) <= wide).unwrap_or(1)
}

unsafe fn band([x1, y1, x2, y2]: [i32; 4], text: &[u8]) {
    let parts: Vec<&[u8]> = text.split(|&c| c == b'|').collect();
    let [name_a, place_a, last_a, name_b, place_b, last_b, competition] = parts[..] else { return };
    let (w, h) = (x2 - x1, y2 - y1);
    rounded(x1, y1, x2, y2, PANEL, 6);
    let inset = w * 64 / 670; // (past the crests)
    let centre = w * 22 / 100;
    let room = w / 2 - inset - centre / 2;
    let (name_h, small_h, pill_h) = (h * 36 / 100, h * 24 / 100, h * 26 / 100);
    let name_font = font_for(name_a, room, name_h).min(font_for(name_b, room, name_h));
    let small = font_for(b"00th of 00", room, small_h);
    for (at_left, name, place, last) in [(true, name_a, place_a, last_a), (false, name_b, place_b, last_b)] {
        let (x, align) = if at_left { (x1 + inset, 0) } else { (x2 - inset, 2) };
        let mut y = y1 + h * 4 / 100;
        text_at(x, y, y + name_h, name_font, WHITE, &clip_text(name_font, name, room), align);
        y += name_h;
        text_at(x, y, y + small_h, small, MUTED, place, align);
        y += small_h + h * 4 / 100;
        let wide = pill_h * 13 / 10;
        let from = if at_left { x } else { x - last.len() as i32 * (wide + 3) + 3 };
        for (k, &r) in last.iter().enumerate() {
            let px = from + k as i32 * (wide + 3);
            rounded(px, y, px + wide, y + pill_h, form::colour(r), pill_h / 3);
            text_at(px + wide / 2, y, y + pill_h, small.min(2), WHITE, &[r], 1);
        }
    }
    let mid = x1 + w / 2;
    let big = font_for(b"v", centre, h * 45 / 100);
    text_at(mid, y1 + h * 8 / 100, y1 + h * 50 / 100, big, MUTED, b"v", 1);
    let under = font_for(competition, centre, h * 30 / 100);
    text_at(mid, y1 + h * 55 / 100, y1 + h * 85 / 100, under, GOLD, &clip_text(under, competition, centre), 1);
}

unsafe fn bars([x1, y1, x2, y2]: [i32; 4], text: &[u8]) {
    let parts: Vec<&[u8]> = text.split(|&c| c == b'|').collect();
    let [name_a, name_b, ours, a, b] = parts[..] else { return };
    let numbers = |v: &[u8]| -> Vec<i32> { v.split(|&c| c == b',').filter_map(|n| core::str::from_utf8(n).ok()?.parse().ok()).collect() };
    let (a, b) = (numbers(a), numbers(b));
    if a.len() != 5 || b.len() != 5 {
        return;
    }
    let (w, row) = (x2 - x1, (y2 - y1) / 6);
    rounded(x1, y1, x2, y2, PANEL, 6);
    let font = font_for(b"Goals against", w / 3 - 8, row * 9 / 10).min(3);
    let label = NAMES.iter().map(|n| text_width(font, n.as_bytes())).max().unwrap_or(0) + 12;
    let value = text_width(font, b"99") + 6;
    let longest = (w / 2 - label / 2 - value - 14).max(10);
    let mid = x1 + w / 2;
    let tint = |left: bool| if (ours == b"0") == left { GOLD } else { THEIRS };
    let half = w / 2 - text_width(font, b"Last 10") / 2 - 12;
    text_at(x1 + 6, y1, y1 + row, font, tint(true), &clip_text(font, name_a, half), 0);
    text_at(x2 - 6, y1, y1 + row, font, tint(false), &clip_text(font, name_b, half), 2);
    text_at(mid, y1, y1 + row, font, MUTED, b"Last 10", 1);
    for (k, name) in NAMES.iter().enumerate() {
        let y = y1 + (k as i32 + 1) * row;
        let scale = a[k].max(b[k]).max(1);
        text_at(mid, y, y + row, font, MUTED, name.as_bytes(), 1);
        let high = row * 40 / 100;
        let top = y + (row - high) / 2;
        let (left, right) = (mid - label / 2, mid + label / 2);
        let (la, lb) = (longest * a[k] / scale, longest * b[k] / scale);
        if la > 1 {
            rounded(left - la, top, left, top + high, tint(true), 3);
        }
        if lb > 1 {
            rounded(right, top, right + lb, top + high, tint(false), 3);
        }
        text_at(left - longest - 6, y, y + row, font, WHITE, a[k].to_string().as_bytes(), 2);
        text_at(right + longest + 6, y, y + row, font, WHITE, b[k].to_string().as_bytes(), 0);
    }
}

/// Draws a widget of this file (the band, the bars, the next match's row in the fixtures); false for any other.
pub(crate) unsafe fn next_match_picture(text: &[u8], rect: [i32; 4]) -> bool {
    let [x1, y1, x2, y2] = rect;
    if let Some(rest) = text.strip_prefix(b"nm.band:") {
        band(rect, rest);
    } else if let Some(rest) = text.strip_prefix(b"nm.bars:") {
        bars(rect, rest);
    } else if text == b"nm.next:row" {
        fill(x1, y1, x2, y2, [0x34, 0x3e, 0x50]);
    } else if text == b"nm.next:edge" {
        fill(x1, y1, x2, y2, GOLD);
    } else {
        return false;
    }
    true
}

#[test]
fn ten_results_add_up() {
    let newest_first = [(2, 0), (1, 1), (0, 3), (4, 1), (0, 0), (1, 0)];
    assert_eq!(totals(&newest_first), [3, 2, 1, 8, 5]);
    assert_eq!(last_five(&newest_first), "DWLDW");
}
