// A cup's draw (option `CupDraw`): a "... groups drawn" story shows every group of the phase just drawn under its text
// when they fit, else a gold Full Draw button opens them on a screen of their own. The groups come from the cup's
// fixtures, teams joined by their matches: the phase whose first match is the next one to come. (The game writes draw
// stories for groups only.)
//
// The page as sent: `H` competition, teams; `G` a group's name; `C` a club: short name, name, the reader's (0 / 1),
// its index in the club table. Drawing uses only this, so a network client draws the same.

use super::canvas::*;
use super::cmui::*;
use super::{c_string_len, comp_click_menubar, crest_known, exe, get_screen_param, list_rewind, news_text_clear, news_write_text, pack_pixel, picture_at, read_u32, read_usize, set_screen_param,
    tel26_add_button, tel26_back_next, tel26_slot_manager, to_latin1, G_SCREEN_MANAGER, SCREEN_PIXEL_FORMAT, TEXT_LINKS, TEXT_LINK_DATA, TEXT_LINK_KIND};
use crate::options::{on, Opt};
use core::cell::RefCell;
use std::ffi::CString;

/// The click commands of the story's Full Draw button: groups lettered, groups numbered ("Group 13").
pub(crate) const FULL_DRAW: u16 = 0x5f6;
pub(crate) const FULL_DRAW_NUMBERED: u16 = 0x5f7;
const COMP_LINK: u32 = 0x7d0;
const CLUB_SCREEN: u32 = 0x7d5;
const DATA: &str = "cupx:";
/// A picture of the groups: `cup:p` the whole page, `cup:i` under a story.
const PAGE: &str = "cup:";
const FRAME: [i32; 4] = [0x64, 0x30, 0x319, 0x22a];

const CARD: [u8; 3] = [0x1a, 0x20, 0x2a];
const CARD_LOW: [u8; 3] = [0x14, 0x19, 0x21];
const EDGE: [u8; 3] = [0x2e, 0x36, 0x44];
const EDGE_OWN: [u8; 3] = [0xb0, 0x8c, 0x30];
const PAGE_BG: [u8; 3] = [0x0e, 0x12, 0x18];
const DIM: [u8; 3] = [0x8a, 0x92, 0x9e];
const GOLD: [u8; 3] = [0xe0, 0xb8, 0x50];
const LIGHT: [u8; 3] = [0xd8, 0xdc, 0xe2];
const WHITE: [u8; 3] = [0xf0, 0xf2, 0xf4];

thread_local! {
    /// While the groups are laid out, each club's row and its index.
    static HITS: RefCell<Option<Vec<(Rect, usize)>>> = const { RefCell::new(None) };
}

// ---- the data (host) ----

/// A story of a draw: its headline.
pub(crate) fn is_draw(head: &[u8]) -> bool {
    head.trim_ascii_end().ends_with(b"groups drawn")
}

/// The groups of the competition's next phase (club indices), from its fixtures.
unsafe fn compute(record: usize) -> Vec<Vec<i32>> {
    let (day, year) = (rd::<i16>(TODAY) as i32, rd::<i16>(TODAY + 2) as i32);
    if !readable(record, 60) || !(1900..2200).contains(&year) {
        return Vec::new();
    }
    let comp = rd::<i32>(record);
    // (a fixture: +0xc home, +0x10 away, +0x28 year, +0x2a day, +0x34 round, +0x42 stage)
    let i16_at = |r: &[u8; 0x4f], o: usize| i16::from_le_bytes([r[o], r[o + 1]]) as i32;
    let i32_at = |r: &[u8; 0x4f], o: usize| i32::from_le_bytes([r[o], r[o + 1], r[o + 2], r[o + 3]]);
    let now = year * 366 + day;
    let raw: Vec<(i32, u8, u8, i32, i32)> = form::comp_fixtures(comp, (0, year - 1), (365, year + 1))
        .iter()
        .map(|r| (i16_at(r, 0x28) * 366 + i16_at(r, 0x2a), r[0x42], r[0x34], i32_at(r, 0xc), i32_at(r, 0x10)))
        .filter(|m| m.0 > now && m.3 >= 0 && m.4 >= 0)
        .collect();
    let (spare, moved) = stage_255_group(&raw);
    let ms: Vec<(i32, u8, i32, i32)> = raw.iter().map(|m| (m.0, if m.1 == 255 && moved.contains(&m.2) { spare } else { m.1 }, m.3, m.4)).collect();
    compute_groups(&ms, spare, !moved.is_empty())
}

/// The game files a World Cup group (2002: the eighth) under stage 255 with the knockout rounds: its rounds share
/// their teams (three or more) and never repeat a pairing. They move to a free stage (returned with the rounds),
/// lettered first (the game numbers it Group 1). A fixture: (key, stage, round, home, away).
fn stage_255_group(raw: &[(i32, u8, u8, i32, i32)]) -> (u8, Vec<u8>) {
    let spare = (0..255u8).rev().find(|s| !raw.iter().any(|m| m.1 == *s)).unwrap_or(254);
    let mut by_teams: std::collections::BTreeMap<Vec<i32>, Vec<u8>> = Default::default();
    for round in raw.iter().filter(|m| m.1 == 255).map(|m| m.2).collect::<std::collections::BTreeSet<u8>>() {
        let mut t: Vec<i32> = raw.iter().filter(|m| m.1 == 255 && m.2 == round).flat_map(|m| [m.3, m.4]).collect();
        t.sort();
        t.dedup();
        by_teams.entry(t).or_default().push(round);
    }
    let moved: Vec<u8> = by_teams
        .into_iter()
        .filter(|(t, rounds)| {
            let mut pairs: Vec<(i32, i32)> = raw.iter().filter(|m| m.1 == 255 && rounds.contains(&m.2)).map(|m| (m.3.min(m.4), m.3.max(m.4))).collect();
            let n = pairs.len();
            pairs.sort();
            pairs.dedup();
            t.len() >= 3 && rounds.len() >= 2 && pairs.len() == n
        })
        .flat_map(|(_, rounds)| rounds)
        .collect();
    (spare, moved)
}

/// The groups of the next phase from future fixtures (key, stage, home, away).
fn compute_groups(ms: &[(i32, u8, i32, i32)], spare: u8, any_moved: bool) -> Vec<Vec<i32>> {
    // the phase: the stages whose matches start within three weeks of the next match
    let Some(first) = ms.iter().map(|m| m.0).min() else { return Vec::new() };
    let stages: Vec<u8> = ms.iter().filter(|m| m.0 <= first + 21 && m.1 != 255).map(|m| m.1).collect();
    let mut groups: Vec<(u8, i32, Vec<i32>)> = Vec::new();
    for &(key, st, h, a) in ms.iter().filter(|m| stages.contains(&m.1)) {
        let found: Vec<usize> = (0..groups.len()).filter(|&g| groups[g].0 == st && (groups[g].2.contains(&h) || groups[g].2.contains(&a))).collect();
        let mut merged = (st, key, vec![h, a]);
        for &g in found.iter().rev() {
            let old = groups.remove(g);
            merged.1 = merged.1.min(old.1);
            merged.2.extend(old.2);
        }
        merged.2.sort();
        merged.2.dedup();
        groups.push(merged);
    }
    // (pairs are a knockout round, not a group: the World Cup's round of 16 starts within the three weeks)
    groups.retain(|g| g.2.len() >= 3);
    // ponytail: the game's group order guessed as stage, first match, lowest club index; right only once checked in
    // the game (the stage 255 group is the game's first)
    groups.sort_by_key(|g| (!(g.0 == spare && any_moved), g.0, g.1, g.2[0]));
    groups.into_iter().map(|g| g.2).collect()
}

/// A group's name: letters unless the story numbers them or there are more than the alphabet.
fn group_name(k: usize, count: usize, numbered: bool) -> String {
    match count {
        1 => "Group".to_string(),
        2..=26 if !numbered => format!("Group {}", (b'A' + k as u8) as char),
        _ => format!("Group {}", k + 1),
    }
}

/// The page of a competition's draw, for the manager whose screen it is.
unsafe fn page_of(record: usize, numbered: bool) -> String {
    let groups = compute(record);
    let (base, count) = (rd::<usize>(CLUB_TABLE), rd::<i32>(CLUB_COUNT));
    let manager = tel26_slot_manager();
    let own = if manager.addr() == 0 { 0 } else { manager.club_job().addr() };
    let name = if readable(record, 60) { latin1(&game_text(record + 4, 51)).into_owned() } else { String::new() };
    let teams: usize = groups.iter().map(Vec::len).sum();
    let mut page = format!("H\t{name}\t{teams}");
    for (k, g) in groups.iter().enumerate() {
        page += &format!("\nG\t{}", group_name(k, groups.len(), numbered));
        for &i in g.iter().filter(|&&i| (0..count).contains(&i)) {
            let club = base + i as usize * CLUB_SIZE;
            if !readable(club, 0x5b) {
                continue;
            }
            let long = latin1(&game_text(club + 4, 51)).into_owned();
            let short = Some(latin1(&game_text(club + 0x38, 26)).into_owned()).filter(|s| !s.is_empty()).unwrap_or_else(|| long.clone());
            page += &format!("\nC\t{short}\t{long}\t{}\t{i}", (club == own) as u8);
        }
    }
    page
}

// ---- the drawing (every machine) ----

struct Club {
    short: Vec<u8>,
    long: Vec<u8>,
    own: bool,
    index: usize,
}

struct Draw {
    name: Vec<u8>,
    teams: usize,
    groups: Vec<(String, Vec<Club>)>,
}

fn read_page(page: &str) -> Draw {
    let mut d = Draw { name: Vec::new(), teams: 0, groups: Vec::new() };
    for l in page.lines() {
        let f: Vec<&str> = l.split('\t').collect();
        let at = |k: usize| f.get(k).copied().unwrap_or("");
        match at(0) {
            "H" => (d.name, d.teams) = (to_latin1(at(1)), at(2).parse().unwrap_or(0)),
            "G" => d.groups.push((at(1).to_string(), Vec::new())),
            "C" => {
                if let Some(g) = d.groups.last_mut() {
                    g.1.push(Club { short: to_latin1(at(1)), long: to_latin1(at(2)), own: at(3) == "1", index: at(4).parse().unwrap_or(0) });
                }
            }
            _ => {}
        }
    }
    d
}

/// The largest game font no taller than `h`.
pub(crate) unsafe fn font_for(h: i32) -> u32 {
    (1..=7u32).filter(|&n| tall(n) <= h).max_by_key(|&n| tall(n)).unwrap_or(1)
}

/// A panel shaded from `top` to `bottom` with round corners and a one pixel edge.
pub(crate) unsafe fn gradient(r: Rect, top: [u8; 3], bottom: [u8; 3], edge: [u8; 3], radius: i32) {
    let corner = radius as f32;
    paint_shape([r.0, r.1, r.2 - 1, r.3 - 1], true, |x, y| {
        let past = past_corner(x, y, r, corner);
        let at_edge = on_edge(x, y, [r.0, r.1, r.2 - 1, r.3 - 1]) || past > corner + 0.5 - hd::thin();
        let down = (y - r.1 as f32) / (r.3 - r.1).max(1) as f32;
        let face = core::array::from_fn(|i| (top[i] as f32 * (1.0 - down) + bottom[i] as f32 * down) as i32);
        (if at_edge { wider(edge) } else { face }, hd::rim(corner + 0.5 - past))
    });
}

/// A grid's height: `n` groups of up to `teams` in `cols` columns, rows `rh`, headers `hh`, gap `g`.
fn height(n: usize, teams: usize, cols: i32, rh: i32, hh: i32, g: i32) -> i32 {
    let rows = (n as i32 + cols - 1) / cols;
    rows * (hh + teams as i32 * rh + g / 2) + (rows - 1) * g
}

/// The groups in a grid in `r`: a card a group (its name, then its clubs with their crests), the reader's club and its
/// group in gold.
unsafe fn grid(r: Rect, d: &Draw, cols: i32, rh: i32, fonts: &[u32], head: u32, g: i32) {
    let teams = d.groups.iter().map(|g| g.1.len()).max().unwrap_or(0) as i32;
    let hh = tall(head) + 8;
    let cw = (r.2 - r.0 - g * (cols - 1)) / cols;
    let ch = hh + teams * rh + g / 2;
    // one font for every name: the largest the longest name fits in
    let pad = (cw / 20).clamp(4, 10);
    let room = cw - 2 * pad - 2 - rh * 70 / 100 - 6;
    let font = fonts.iter().copied().find(|&f| d.groups.iter().all(|g| g.1.iter().all(|c| text_width(f, &c.short) <= room))).unwrap_or(1);
    for (k, (name, clubs)) in d.groups.iter().enumerate() {
        let (c, w) = (k as i32 % cols, k as i32 / cols);
        let (x, y) = (r.0 + c * (cw + g), r.1 + w * (ch + g));
        let mine = clubs.iter().any(|c| c.own);
        gradient((x, y, x + cw, y + ch), CARD, CARD_LOW, if mine { EDGE_OWN } else { EDGE }, 6);
        text_at(x + pad, y + 2, y + hh, head, GOLD, &to_latin1(&name.to_uppercase()), 0);
        fill(x + pad, y + hh, x + cw - pad, y + hh, EDGE);
        let crest = rh * 70 / 100;
        for (i, club) in clubs.iter().enumerate() {
            let (ya, yb) = (y + hh + i as i32 * rh, y + hh + (i as i32 + 1) * rh);
            HITS.with_borrow_mut(|h| if let Some(h) = h { h.push(((x + 2, ya + 1, x + cw - 2, yb - 1), club.index)) });
            if club.own {
                fill(x + 2, ya + 3, x + 4, yb - 3, GOLD);
            }
            let mut tx = x + pad + 2;
            if on(Opt::Crests) && crest_known(&club.long) {
                draw_crest(&club.long, tx, (ya + yb - crest) / 2, crest);
                tx += crest + 6;
            }
            text_at(tx, ya, yb, font, if club.own { GOLD } else { LIGHT }, &club.short, 0);
        }
    }
}

/// The groups under a story, in `r`: true when they fit.
unsafe fn inline(r: Rect, d: &Draw) -> bool {
    let teams = d.groups.iter().map(|g| g.1.len()).max().unwrap_or(0);
    if teams == 0 {
        return false;
    }
    let cols = (d.groups.len() as i32).min(4);
    let g = 10;
    let hh = tall(1) + 8;
    for f in [2, 1] {
        let rh = tall(f) + 8;
        if height(d.groups.len(), teams, cols, rh, hh, g) <= r.3 - r.1 {
            grid(r, d, cols, rh, &[f, 1], 1, g);
            return true;
        }
    }
    false
}

/// The whole page in `r`: the competition and its crest, every group under them.
unsafe fn whole(r: Rect, d: &Draw) {
    let (sw, sh) = (r.2 - r.0, r.3 - r.1);
    fill(r.0, r.1, r.2 - 1, r.3 - 1, PAGE_BG);
    let m = (sh / 88).max(6);
    let bar = sh * 9 / 100;
    fill(r.0, r.1, r.2 - 1, r.1 + bar, [0x11, 0x16, 0x1e]);
    fill(r.0, r.1 + bar, r.2 - 1, r.1 + bar + 1, EDGE);
    let mut tx = r.0 + m * 2;
    let cs = bar - m;
    if on(Opt::Crests) && crest_known(&d.name) {
        draw_crest(&d.name, tx, r.1 + (bar - cs) / 2, cs);
        tx += cs + m * 2;
    }
    let (big, mid, small) = (font_for(sh / 26), font_for(sh / 44), font_for(sh / 60));
    text_at(tx, r.1 + 2, r.1 + bar * 62 / 100, big, WHITE, &d.name.to_ascii_uppercase(), 0);
    text_at(tx, r.1 + bar * 56 / 100, r.1 + bar - 2, small, DIM, &to_latin1(&format!("THE DRAW  -  {} groups, {} teams", d.groups.len(), d.teams)), 0);
    let area = (r.0 + m * 2, r.1 + bar + m * 2, r.2 - m * 2, r.3 - m * 2);
    let most = d.groups.iter().map(|g| g.1.len()).max().unwrap_or(0);
    if most == 0 {
        text_at((area.0 + area.2) / 2, area.1, area.1 + 40, mid, DIM, b"The groups are not known yet.", 1);
        return;
    }
    // the biggest rows that fit, in as few columns as will do
    let g = m * 2;
    let hh = tall(small) + 10;
    let narrow = (sw / 6).min(150);
    let fit = (8..=(sh / 36).max(8)).rev().step_by(2).find_map(|px| {
        let rh = tall(font_for(px)) + px / 2 + 4;
        (d.groups.len().min(4) as i32..=12).find(|&c| height(d.groups.len(), most, c, rh, hh, g) <= area.3 - area.1 && (area.2 - area.0) / c >= narrow).map(|c| (c, rh, px))
    });
    // ponytail: past 12 columns of the smallest rows the last groups are cut; no cup that big seen
    let (cols, rh, px) = fit.unwrap_or((12, tall(1) + 6, 8));
    let fonts: Vec<u32> = (8..=px).rev().map(|p| font_for(p)).collect();
    grid(area, d, cols, rh, &fonts, small, g);
}

/// Draws widget `item` when it is a picture of the groups: its text comes from the widgets before it.
pub(crate) unsafe fn cup_draw_picture(item: usize, text: &[u8], [x1, y1, x2, y2]: [i32; 4]) -> bool {
    if text.starts_with(DATA.as_bytes()) {
        return true;
    }
    let Some(kind) = text.strip_prefix(PAGE.as_bytes()) else { return false };
    let d = read_page(&sent_page(item, DATA, PAGE));
    if kind == b"p" {
        whole((x1, y1, x2, y2), &d);
    } else {
        inline((x1, y1, x2, y2), &d);
    }
    true
}

/// Puts the picture of the page in `place` with a button over each club.
unsafe fn put(page: &str, place: [i32; 4], kind: &str) {
    send_page(DATA, page);
    picture_at(place, &format!("{PAGE}{kind}"));
    let [x1, y1, x2, y2] = on_screen(place);
    let d = read_page(page);
    HITS.set(Some(Vec::new()));
    laid_out(|| {
        if kind == "p" {
            whole((x1, y1, x2, y2), &d);
        } else {
            inline((x1, y1, x2, y2), &d);
        }
    });
    let (base, count) = (rd::<usize>(CLUB_TABLE), rd::<i32>(CLUB_COUNT));
    for (rect, k) in HITS.take().unwrap_or_default() {
        if k < count.max(0) as usize {
            let [x1, y1, x2, y2] = in_layout(rect).map(|v| v as u32);
            tel26_add_button([x1, y1, x2, y2, 1, 0, 1, 1, 0, c"".as_ptr() as u32, CLUB_SCREEN, (base + k * CLUB_SIZE) as u32]);
        }
    }
}

// ---- the story ----

/// The competition a story's text links to, and whether it numbers its groups.
unsafe fn linked(text: &[usize; 2]) -> (usize, bool) {
    let said = text[0];
    let numbered = said != 0 && core::slice::from_raw_parts(said as *const u8, c_string_len(said)).windows(7).any(|w| w.starts_with(b"Group ") && w[6].is_ascii_digit());
    let list = read_usize(text.as_ptr() as usize + TEXT_LINKS);
    let mut record = 0;
    if list != 0 {
        list_rewind(list);
        loop {
            let e = exe::llist_get_next(list);
            if e == 0 {
                break;
            }
            if read_u32(e + TEXT_LINK_KIND) == COMP_LINK {
                record = read_u32(e + TEXT_LINK_DATA) as usize;
                break;
            }
        }
    }
    (record, numbered)
}

/// Under the open story `item` (its text ends at layout height `from`, its box at `to`): the groups when they fit,
/// else the Full Draw button.
pub(crate) unsafe fn story(item: usize, manager: usize, left: i32, from: i32, to: i32) {
    if !on(Opt::CupDraw) || item == 0 {
        return;
    }
    let mut text = [0usize; 2];
    exe::new_text(text.as_mut_ptr(), 0usize);
    news_write_text(item, manager, &mut text, 0, 0);
    let head = text[0] != 0 && is_draw(core::slice::from_raw_parts(text[0] as *const u8, c_string_len(text[0])));
    let (record, numbered) = if head {
        news_text_clear(&mut text);
        news_write_text(item, manager, &mut text, 1, 0);
        linked(&text)
    } else {
        (0, false)
    };
    exe::drop_text(text.as_mut_ptr());
    if record == 0 {
        return;
    }
    let place = [left, from + 4, 0x30c, to];
    let page = page_of(record, numbered);
    let [x1, y1, x2, y2] = on_screen(place);
    let mut fits = false;
    if place[3] > place[1] {
        let d = read_page(&page);
        laid_out(|| fits = inline((x1, y1, x2, y2), &d));
    }
    if fits {
        put(&page, place, "i");
    } else {
        let gold = pack_pixel(GOLD[0], GOLD[1], GOLD[2], SCREEN_PIXEL_FORMAT) as u32;
        let id = if numbered { FULL_DRAW_NUMBERED } else { FULL_DRAW };
        tel26_add_button([0x2a0, (to - 0x16) as u32, 0x308, (to - 2) as u32, 0x30, gold, 0xc, 1, 0, c"Full Draw".as_ptr() as u32, id as u32, record as u32]);
    }
}

// ---- the screen ----

/// Opens the draw's page of a competition record.
pub(crate) unsafe fn open(record: usize, numbered: bool) {
    if record == 0 || exe::screenmanager_open_screen(G_SCREEN_MANAGER, draw_screen as usize, input as usize, 0, 0usize, 0) == 0 {
        return;
    }
    set_screen_param(0, record);
    set_screen_param(1, numbered as usize);
}

unsafe extern "C" fn input(widget: u32) -> i32 {
    comp_click_menubar(widget)
}

unsafe extern "C" fn draw_screen() {
    let record = get_screen_param(0);
    exe::background_set_comp_picture(record, 0, 0);
    let (mut fore, mut back) = (0u32, 0u32);
    exe::database_get_comp_colours(record, &mut fore, &mut back);
    let name = if readable(record, 60) { game_text(record + 4, 51) } else { Vec::new() };
    let title = CString::new([name, b" - The Draw".to_vec()].concat()).unwrap_or_default();
    exe::screenmanager_add_screen_title(G_SCREEN_MANAGER, back, fore, title.as_ptr() as usize);
    exe::menubar_build(4, 0);
    put(&page_of(record, get_screen_param(1) != 0), FRAME, "p");
    tel26_back_next();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The 2002 World Cup as the game files it: groups A..G in stages 0..6, the eighth in stage 255 rounds 0..2 (a day
    /// earlier), the round of 16 stage 7, quarter-finals on in stage 255.
    #[test]
    fn world_cup_eighth_group() {
        assert!(is_draw(b"Champions League Phase 2 groups drawn") && !is_draw(b"2002/03 Premier Division fixture list"));
        let mut raw = Vec::new();
        for g in 0..8u8 {
            let (st, t) = (if g == 7 { 255 } else { g }, g as i32 * 4);
            for (rd, pairs) in [[(0, 1), (2, 3)], [(0, 2), (1, 3)], [(0, 3), (1, 2)]].iter().enumerate() {
                for &(a, b) in pairs {
                    raw.push((163 + rd as i32 * 6 + g as i32 / 2 - if g == 7 { 4 } else { 0 }, st, rd as u8, t + a, t + b));
                }
            }
        }
        for k in 0..8 {
            raw.push((179 + k / 2, 7, 0, k * 4, k * 4 + 5));
        }
        for (rd, n) in [(3u8, 8), (4, 4), (5, 2), (6, 2)] {
            for k in 0..n / 2 {
                raw.push((185 + rd as i32 * 3, 255, rd, k * 2, k * 2 + 1));
            }
        }
        let (spare, moved) = stage_255_group(&raw);
        assert_eq!(moved, vec![0, 1, 2]);
        let ms: Vec<(i32, u8, i32, i32)> = raw.iter().map(|m| (m.0, if m.1 == 255 && moved.contains(&m.2) { spare } else { m.1 }, m.3, m.4)).collect();
        let gs = compute_groups(&ms, spare, true);
        assert_eq!((gs.len(), &gs[0], &gs[1]), (8, &vec![28, 29, 30, 31], &vec![0, 1, 2, 3]));
        assert_eq!(height(8, 4, 4, 20, 30, 10), 2 * (30 + 80 + 5) + 10);
    }
}
