// The competition's statistics and history screens dressed (option `CompPages`): medals for the first three of a
// statistics list; its values as a rating pill, cards, or a bar against the leader; a cup, a promotion or relegation
// arrow for the league table's status letters; a cup and medals by the history's headings; a winner's titles so far.
//
// Each is a picture in a cell of the game's own list (it scrolls with it, a network client gets it), its text the whole
// of what is drawn: "cmp:place,<1..3>:<text>", "cmp:<r|y|c|g|a|b>,<bar %>,<value x 100>:<text>",
// "cmp:zone,<status>:<letters>", "cmp:head,<0..2>:<text>". Form pills, goal difference and crests are other options'.

use super::canvas::*;
use std::ffi::CString;

const PREFIX: &str = "cmp:";
const GOLD: [u8; 3] = [0xe0, 0xb8, 0x50];
const SILVER: [u8; 3] = [0xb8, 0xbc, 0xc4];
const BRONZE: [u8; 3] = [0xc0, 0x80, 0x4c];
const PALE: [u8; 3] = [0xd8, 0xdc, 0xe2];
const DARK: [u8; 3] = [0x10, 0x14, 0x1a];
const UP: [u8; 3] = [0x46, 0xc8, 0x6e];
const DOWN: [u8; 3] = [0xe8, 0x4c, 0x4c];
const PLAY_OFF: [u8; 3] = [0xe8, 0x9a, 0x2c];
const GOALS: [u8; 3] = [0x3e, 0x8a, 0x5a];
const ASSISTS: [u8; 3] = [0x3a, 0x6e, 0xb0];
const OTHER: [u8; 3] = [0x5a, 0x6a, 0x82];

/// A statistics value: "12", "7.25", or appearances as "starts (subs)", counted together.
pub(crate) fn number(t: &[u8]) -> Option<f32> {
    let s = std::str::from_utf8(t).ok()?.trim();
    // (digits only: "nan", "inf" are names, not numbers)
    if !s.as_bytes().first()?.is_ascii_digit() {
        return None;
    }
    match s.split_once(" (") {
        Some((a, b)) => Some(a.trim().parse::<f32>().ok()? + b.strip_suffix(')')?.trim().parse::<f32>().ok()?),
        None => s.parse().ok(),
    }
}

/// A C text's bytes.
unsafe fn said<'a>(text: usize) -> &'a [u8] {
    std::ffi::CStr::from_ptr(text as *const core::ffi::c_char).to_bytes()
}

/// The number in a C text (0: none).
pub(crate) unsafe fn cell_number(text: usize) -> f32 {
    number(said(text)).unwrap_or(0.0)
}

/// What a statistic's values are shown as, by its heading.
pub(crate) fn stat_kind(heading: &[u8]) -> char {
    let has = |w: &[u8]| heading.windows(w.len()).any(|x| x == w);
    if has(b"Rating") {
        'r'
    } else if has(b"Yellow") {
        'y'
    } else if has(b"Red Card") {
        'c'
    } else if has(b"Goals") {
        'g'
    } else if has(b"Assists") {
        'a'
    } else {
        'b'
    }
}

/// A statistics cell: the value at `text`, against the list's largest.
pub(crate) unsafe fn value_cell(kind: char, text: usize, most: f32) -> CString {
    let t = said(text);
    if is_form(t) {
        return CString::new([b"form:", t.trim_ascii()].concat()).unwrap_or_default(); // (drawn as in the league table)
    }
    let v = number(t).unwrap_or(0.0);
    let pct = if most > 0.0 { (v * 100.0 / most).round() as i32 } else { 0 };
    cell(&format!("{kind},{pct},{}", (v * 100.0).round() as i32), t)
}

/// Whether a value is a row of results: "WWDL-".
fn is_form(t: &[u8]) -> bool {
    let t = t.trim_ascii();
    t.len() > 1 && t.iter().all(|c| b"WDLX-".contains(c)) && t.iter().any(|&c| c != b'-')
}

/// A club's honour: 0 won, 1 runners-up, 2 third, `times` in all.
pub(crate) unsafe fn honour_cell(place: u8, times: usize, text: usize) -> CString {
    cell(&format!("honour,{place},{times}"), said(text).trim_ascii())
}

/// The colour of a result "2:1", read from the left side; None when it is no result.
pub(crate) unsafe fn result_colour(text: usize) -> Option<u32> {
    result_of(said(text)).map(|order| super::text_word(match order {
        core::cmp::Ordering::Greater => [0x3e, 0xa8, 0x6a],
        core::cmp::Ordering::Equal => [0x4c, 0x8c, 0xe0],
        core::cmp::Ordering::Less => [0xd0, 0x50, 0x48],
    }))
}

fn result_of(t: &[u8]) -> Option<core::cmp::Ordering> {
    let mut sides = t.trim_ascii().splitn(2, |c| b":-".contains(c)).map(|s| {
        let s = s.trim_ascii();
        let digits = s.iter().take_while(|c| c.is_ascii_digit()).count();
        std::str::from_utf8(&s[..digits]).ok()?.parse::<i32>().ok()
    });
    Some(sides.next()??.cmp(&sides.next()??))
}

/// The place of one of the first three.
pub(crate) unsafe fn place_cell(place: i32, text: usize) -> CString {
    cell(&format!("place,{place}"), said(text))
}

/// A table row's status (the row's status byte: 5 champions, 6..8 through, 0 promoted, 1 and 2 play-offs, 3 relegated).
pub(crate) unsafe fn zone_cell(status: u8, text: usize) -> CString {
    cell(&format!("zone,{status}"), said(text))
}

/// A history heading: 0 the winners, 1 the runners-up, 2 third place.
pub(crate) unsafe fn head_cell(place: u32, text: usize) -> CString {
    cell(&format!("head,{place}"), said(text))
}

fn cell(what: &str, text: &[u8]) -> CString {
    CString::new([format!("{PREFIX}{what}:").as_bytes(), text].concat()).unwrap_or_default()
}

/// The titles a winner had after the season of `rows[at]`: (season, winner) a row.
pub(crate) fn titles(rows: &[(i16, usize)], at: usize) -> usize {
    let (year, club) = rows[at];
    rows.iter().filter(|r| r.1 == club && r.0 <= year).count()
}

/// A small cup.
unsafe fn trophy(x: i32, y: i32, s: i32, c: [u8; 3]) {
    let (cx, stem) = (x + s / 2, (s / 10).max(1));
    fill(x + s / 5, y, x + s * 4 / 5, y + s * 2 / 5, c); // the bowl
    dot(cx, y + s * 2 / 5, s * 3 / 10, c);
    for side in [x, x + s * 4 / 5] {
        fill(side, y + s / 10, side + s / 5, y + s / 10 + stem, c); // the handles
        fill(side, y + s * 3 / 10, side + s / 5, y + s * 3 / 10 + stem, c);
    }
    fill(x, y + s / 10, x + stem, y + s * 3 / 10 + stem, c);
    fill(x + s - stem, y + s / 10, x + s, y + s * 3 / 10 + stem, c);
    fill(cx - stem, y + s * 3 / 5, cx + stem, y + s * 4 / 5, c); // the stem and the foot
    fill(x + s / 4, y + s * 4 / 5, x + s * 3 / 4, y + s * 9 / 10, c);
}

/// A small medal: a ribbon (two straps) and a disc in the place's colour.
unsafe fn medal(x: i32, y: i32, s: i32, c: [u8; 3]) {
    let w = (s / 6).max(1);
    fill(x + s / 4, y, x + s / 4 + w, y + s * 2 / 5, [0x3a, 0x5a, 0xa8]);
    fill(x + s * 3 / 4 - w, y, x + s * 3 / 4, y + s * 2 / 5, [0xc8, 0x40, 0x40]);
    dot(x + s / 2, y + s * 2 / 3, s / 3, c);
}

/// An arrow `s` high, up or down, around cx.
unsafe fn arrow(cx: i32, top: i32, s: i32, up: bool, c: [u8; 3]) {
    for row in 0..s {
        let half = if row < s / 2 { row + 1 } else { (s / 8).max(1) };
        let y = if up { top + row } else { top + s - 1 - row };
        fill(cx - half, y, cx + half, y + 1, c);
    }
}

/// Draws widget `item`'s text when it is one of these cells.
pub(crate) unsafe fn comp_pages_picture(_item: usize, text: &[u8], [x1, y1, x2, y2]: [i32; 4]) -> bool {
    let Some(rest) = text.strip_prefix(PREFIX.as_bytes()) else { return false };
    let Some(colon) = rest.iter().position(|&c| c == b':') else { return true };
    let (what, said) = (String::from_utf8_lossy(&rest[..colon]), &rest[colon + 1..]);
    let mut f = what.split(',');
    let kind = f.next().unwrap_or("");
    let mut n = || f.next().and_then(|v| v.parse::<i32>().ok()).unwrap_or(0);
    let (a, b) = (n(), n());
    let (w, h) = (x2 - x1 + 1, y2 - y1 + 1);
    let font = super::cup_draw::font_for(h - 2);
    let (cx, cy) = ((x1 + x2) / 2, (y1 + y2) / 2);
    match kind {
        // a match row's card: every other one lighter, a dark line under it
        "row" => {
            paint([x1, y1, x2, y2 - 1], |_, _| ([0x90, 0xb4, 0xdc], if a == 0 { 0.06 } else { 0.16 }));
            paint([x1, y2, x2, y2], |_, _| ([0; 3], 0.45));
        }
        "place" => {
            let c = [GOLD, SILVER, BRONZE][(a - 1).clamp(0, 2) as usize];
            let r = (h / 2 - 1).max(4);
            dot(cx, cy, r, c);
            text_at(cx, y1, y2, font, DARK, a.to_string().as_bytes(), 1);
        }
        "r" => {
            let c = if b >= 750 { [0x3e, 0xa8, 0x6a] } else if b >= 700 { [0xc8, 0xa8, 0x40] } else if b > 0 { [0xd0, 0x80, 0x40] } else { OTHER };
            let half = (text_width(font, said) / 2 + 8).min(w / 2);
            rounded(cx - half, y1 + 1, cx + half, y2 - 1, c, h / 2 - 1);
            text_at(cx, y1, y2, font, DARK, said, 1);
        }
        // cards as small cards, up to five, then "xN"
        "y" | "c" => {
            let c = if kind == "y" { [0xe8, 0xc8, 0x30] } else { [0xd8, 0x38, 0x38] };
            let cards = (b / 100).max(0);
            let cw = (h * 6 / 10).max(4);
            for k in 0..cards.min(5) {
                let x = x1 + 2 + k * (cw + 3);
                rounded(x, y1 + 2, x + cw, y2 - 2, c, 2);
            }
            if cards > 5 {
                text_at(x1 + 6 + 5 * (cw + 3), y1, y2, font, PALE, format!("x{cards}").as_bytes(), 0);
            } else if cards == 0 {
                text_at(cx, y1, y2, font, PALE, said, 1);
            }
        }
        "g" | "a" | "b" => {
            let c = match kind {
                "g" => GOALS,
                "a" => ASSISTS,
                _ => OTHER,
            };
            let len = (w - 2) * a.clamp(0, 100) / 100;
            if len > 0 {
                fill(x1 + 1, y1 + 2, x1 + len, y2 - 2, c);
            }
            text_at(x2 - 4, y1, y2, font, PALE, said, 2);
        }
        "zone" => {
            let s = (h * 8 / 10).max(8);
            let top = y1 + (h - s) / 2;
            match a {
                5 => trophy(cx - s / 2, top, s, GOLD),
                0 => arrow(cx, top, s, true, UP),
                3 => arrow(cx, top, s, false, DOWN),
                // through to the next round: a green disc
                6..=8 => {
                    dot(cx, cy, s / 2, [0x3e, 0xa8, 0x6a]);
                    draw_icon(0xE73E, cx, cy - s * 3 / 8, s * 3 / 4, [0xff, 0xff, 0xff]);
                }
                _ => {
                    let half = (text_width(1, b"PO") / 2 + 5).min(w / 2);
                    rounded(cx - half, y1 + 2, cx + half, y2 - 1, PLAY_OFF, h / 3);
                    text_at(cx, y1, y2, 1, DARK, b"PO", 1);
                }
            }
        }
        // the man of the match
        "star" => {
            let s = w.min(h) * 9 / 10;
            draw_icon(0xE735, cx, cy - s / 2, s, GOLD);
        }
        "honour" => {
            let size = h * 8 / 10;
            let (x, y) = (x1 + 6, y1 + (h - size) / 2);
            match a {
                0 => trophy(x, y, size, GOLD),
                1 => medal(x, y, size, SILVER),
                _ => medal(x, y, size, BRONZE),
            }
            text_at(x + size + 6, y1, y2, font, PALE, said, 0);
            if b > 1 {
                text_at(x + size + 14 + text_width(font, said), y1, y2, font, GOLD, format!("{b}x").as_bytes(), 0);
            }
        }
        "head" => {
            let size = h * 8 / 10;
            let tw = text_width(font, said);
            let x = (cx - (tw + size + 6) / 2).max(x1);
            let y = y1 + (h - size) / 2;
            match a {
                0 => trophy(x, y, size, GOLD),
                1 => medal(x, y, size, SILVER),
                _ => medal(x, y, size, BRONZE),
            }
            text_at(x + size + 6, y1, y2, font, PALE, said, 0);
        }
        // a record line, "cmp:rec,<font>:<crest>|<line>": the crest left of the text, the words in colour
        "rec" => {
            let Some(bar) = said.iter().position(|&c| c == b'|') else { return true };
            let (crest, line) = (&said[..bar], &said[bar + 1..]);
            if !crest.is_empty() {
                draw_crest(crest, x1 - (h - 2) - 4, y1 + 1, h - 2);
            }
            // (the game's font of the item, so the links stay over their words; its measure leaves out
            // trailing spaces: the words before, then each space)
            let font = a as u32;
            let space = text_width(font, b"a a") - text_width(font, b"aa");
            let mut at = 0;
            for (word, colour) in record_words(line) {
                let before = &line[..at];
                let kept = before.trim_ascii_end();
                text_at(x1 + text_width(font, kept) + (before.len() - kept.len()) as i32 * space, y1, y2, font, colour, word, 0);
                at += word.len() + 1;
            }
        }
        _ => {}
    }
    true
}

/// The words of a record line (split at each space, so empty ones count the spaces) and their colours: the
/// record's number gold, dates and joining words grey, a club in brackets light, names white.
fn record_words(line: &[u8]) -> Vec<(&[u8], [u8; 3])> {
    const GREY: [u8; 3] = [0x96, 0x9c, 0xa8];
    let words: Vec<&[u8]> = line.split(|&c| c == b' ').collect();
    let mut prev: &[u8] = b"-";
    let mut out = Vec::with_capacity(words.len());
    for (k, &w) in words.iter().enumerate() {
        let digits = w.iter().filter(|c| c.is_ascii_digit()).count();
        let season = w.len() > 4 && w.iter().all(|c| c.is_ascii_digit() || *c == b'/');
        let date = digits > 0 && (w.iter().filter(|&&c| c == b'.').count() == 2 || season);
        // (the record's own number: first in the line or after " - ", with no name after it)
        let name_next = words.get(k + 1).and_then(|n| n.first()).is_some_and(|c| c.is_ascii_uppercase() || *c >= 0xc0);
        let number = digits > 0 && w.iter().all(|c| c.is_ascii_digit() || b",.-%".contains(c)) && prev == b"-" && !name_next;
        let colour = if date || [&b"-"[..], b"v", b"to", b"/", b"(H)", b"(A)"].contains(&w) {
            GREY
        } else if number {
            GOLD
        } else if w.starts_with(b"(") || w.ends_with(b")") {
            PALE
        } else {
            [0xff, 0xff, 0xff]
        };
        if !w.is_empty() {
            prev = w;
        }
        out.push((w, colour));
    }
    out
}

/// Under `CompPages`: the text items a record line added to the Display (from item `from`) drawn in colour, with
/// the crest of the first club the Text links. The link items stay as they are, over the words.
pub(crate) unsafe fn dress_record(from: i16, text: *mut usize, font: u32) {
    let d = super::current_human_display();
    let mut crest: &[u8] = b"";
    let list = super::read_usize(text as usize + 4);
    if list != 0 && super::on(super::Opt::Crests) {
        super::write_u32(list + super::llist::CURSOR, super::read_u32(list + 2));
        loop {
            let link = super::exe::llist_get_next(list);
            if link == 0 {
                break;
            }
            if super::read_u32(link + super::text_link::KIND) == super::comp_screens::LINK_CLUB {
                crest = said(link);
                break;
            }
        }
    }
    for k in from..super::read_i16(d + super::display_list::ITEM_COUNT) {
        let item = super::display_item_at(d, k);
        let line = said(item + super::display_item::TEXT);
        if line.is_empty() {
            continue;
        }
        let mut s = format!("cmp:rec,{font}:").into_bytes();
        s.extend_from_slice(crest);
        s.push(b'|');
        s.extend_from_slice(line);
        // a widget's text holds 250 bytes; longer stays plain
        if s.len() > 250 {
            continue;
        }
        s.push(0);
        super::display_set_text(item, s.as_ptr(), 0);
        super::write_u32(item + super::display_item::STYLE, super::read_u32(item + super::display_item::STYLE) | super::PICTURE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn record_line_colours() {
        let c: Vec<_> = record_words(b"12 - Ajax v 1860 (H) 3.4.2002").into_iter().map(|w| w.1).collect();
        assert!(c[0] == GOLD && c[2] == [0xff; 3] && c[4] == [0xff; 3] && c[1] == c[3] && c[1] == c[5] && c[5] == c[6]);
    }

    #[test]
    fn values_and_titles() {
        assert_eq!((number(b" 7.25 "), number(b"3 (2)"), number(b"Ham")), (Some(7.25), Some(5.0), None));
        assert_eq!((stat_kind(b"Average Rating (Defenders)"), stat_kind(b"Goals Scored"), stat_kind(b"Yellow Cards")), ('r', 'g', 'y'));
        use core::cmp::Ordering::*;
        assert_eq!(["3:1", " 2:2 ", "0:1 aet", "v", "17.30"].map(|t| result_of(t.as_bytes())), [Some(Greater), Some(Equal), Some(Less), None, None]);
        assert!(is_form(b" WWDL-") && !is_form(b"-") && !is_form(b"12") && !is_form(b"---"));
        // newest or oldest first: the titles up to that season
        let rows = [(2001, 7), (2002, 9), (2003, 7)];
        assert_eq!((titles(&rows, 0), titles(&rows, 1), titles(&rows, 2)), (1, 1, 2));
    }
}
