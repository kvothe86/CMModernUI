//! A cup's draw (user 2026-12-01): a "... groups drawn" story (domestic cups, European and
//! international cups, their qualifying groups: the game writes draw stories for groups only)
//! shows every group of the phase just drawn under its text when they fit, else a gold Full Draw
//! button opens them on a page of the whole screen. The groups come from the cup's fixtures,
//! teams joined by their matches (the dashboard's way, `dashboard::cup_shape`, left untouched on
//! the user's word): the phase whose first match is the next one to come.
//! Host key 'w' (record): the groups as lines of club indices, so a client draws them too.

use crate::*;

type Rect = (i32, i32, i32, i32);

static mut OPEN: bool = false;
static mut OPENED_AT: Option<std::time::Instant> = None;
/// The page's competition record and whether its story numbers its groups ("Group 13").
static mut PAGE: (usize, bool) = (0, false);
/// This frame's places that answer the mouse (a club; 0: Close), and the one under it.
static mut HITS: Vec<(Rect, usize)> = Vec::new();
static mut UNDER: Option<usize> = None;
/// The news story's Full Draw button this frame: its box, the competition record, numbered.
pub static mut CHIP: Option<(Rect, usize, bool)> = None;
/// The last groups worked out: record, day, the groups (club indices).
static mut CACHE: Option<(usize, i32, Vec<Vec<i32>>)> = None;

const CARD: [u8; 3] = [0x1a, 0x20, 0x2a];
const CARD_LOW: [u8; 3] = [0x14, 0x19, 0x21];
const EDGE: [u8; 3] = [0x2e, 0x36, 0x44];
const EDGE_OWN: [u8; 3] = [0xb0, 0x8c, 0x30];
const PAGE_BG: [u8; 3] = [0x0e, 0x12, 0x18];
const DIM: [u8; 3] = [0x8a, 0x92, 0x9e];
const LIT: [u8; 3] = [0x26, 0x30, 0x3e];
const F1: u32 = 0xffff0001;

pub fn page_open() -> bool {
    unsafe { OPEN }
}

/// A story of a draw: its title.
pub fn is_draw(head: &[u8]) -> bool {
    head.ends_with(b"groups drawn")
}

unsafe fn today() -> (i32, i32) {
    (rd::<i16>(0xae2c90) as i32, rd::<i16>(0xae2c92) as i32)
}

/// The groups of the competition's next phase (club indices), from its fixtures (host).
unsafe fn compute(record: usize) -> Vec<Vec<i32>> {
    let (day, year) = today();
    if !readable(record, 60) || !(1900..2200).contains(&year) {
        return Vec::new();
    }
    let comp = rd::<i32>(record);
    // (a fixture: +0xc home, +0x10 away, +0x28 year, +0x2a day, +0x42 stage, as cm_of reads it)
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

/// The game files a World Cup group (2002: the eighth) under stage 255 with the knockout rounds:
/// its rounds share their teams (three or more) and never repeat a pairing. They move to a free
/// stage (returned with the rounds), lettered first (the game numbers it Group 1). A fixture:
/// (key, stage, round, home, away).
fn stage_255_group(raw: &[(i32, u8, u8, i32, i32)]) -> (u8, Vec<u8>) {
    let spare = (0..255u8).rev().find(|s| !raw.iter().any(|m| m.1 == *s)).unwrap_or(254);
    let mut by_teams: std::collections::BTreeMap<Vec<i32>, Vec<u8>> = Default::default();
    for rd in raw.iter().filter(|m| m.1 == 255).map(|m| m.2).collect::<std::collections::BTreeSet<u8>>() {
        let mut t: Vec<i32> = raw.iter().filter(|m| m.1 == 255 && m.2 == rd).flat_map(|m| [m.3, m.4]).collect();
        t.sort();
        t.dedup();
        by_teams.entry(t).or_default().push(rd);
    }
    let moved: Vec<u8> = by_teams
        .into_iter()
        .filter(|(t, rds)| {
            let mut pairs: Vec<(i32, i32)> = raw.iter().filter(|m| m.1 == 255 && rds.contains(&m.2)).map(|m| (m.3.min(m.4), m.3.max(m.4))).collect();
            let n = pairs.len();
            pairs.sort();
            pairs.dedup();
            t.len() >= 3 && rds.len() >= 2 && pairs.len() == n
        })
        .flat_map(|(_, rds)| rds)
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
    // (pairs are a knockout round, not a group: the World Cup's round of 16 starts within the
    // three weeks)
    groups.retain(|g| g.2.len() >= 3);
    // ponytail: the game's group order guessed as stage, first match, lowest club index; right only once checked in the game
    // (the stage 255 group is the game's first: the Dutch Cup's AFC 34 group is Group 1, so
    // Roermond's stage 11 is Group 13 as its story says; the 2002 World Cup's is Group A,
    // Denmark's)
    groups.sort_by_key(|g| (!(g.0 == spare && any_moved), g.0, g.1, g.2[0]));
    groups.into_iter().map(|g| g.2).collect()
}

/// What the host gives for key 'w': a line a group, its clubs' indices.
pub unsafe fn remote(record: usize) -> Option<Vec<u8>> {
    let text: Vec<String> = compute(record).iter().map(|g| g.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(",")).collect();
    Some(text.join("\n").into_bytes())
}

/// The groups: their names and clubs (records), the host's answer kept per record and day.
#[allow(static_mut_refs)]
pub unsafe fn groups(record: usize, numbered: bool) -> Vec<(String, Vec<usize>)> {
    let day = today().0;
    let cached = CACHE.as_ref().filter(|c| c.0 == record && c.1 == day).map(|c| c.2.clone());
    let gs = match cached {
        Some(g) => g,
        None => {
            let Some(raw) = ask_host(&key(b'w', &[record as u32])) else { return Vec::new() };
            let g: Vec<Vec<i32>> = String::from_utf8_lossy(&raw).lines().map(|l| l.split(',').filter_map(|v| v.parse().ok()).collect::<Vec<i32>>()).filter(|g| !g.is_empty()).collect();
            CACHE = Some((record, day, g.clone()));
            g
        }
    };
    let (base, count) = (rd::<usize>(CLUB_TABLE), rd::<i32>(CLUB_COUNT));
    let letters = !numbered && gs.len() <= 26;
    gs.iter()
        .enumerate()
        .map(|(k, g)| {
            let name = if gs.len() == 1 { "Group".to_string() } else if letters { format!("Group {}", (b'A' + k as u8) as char) } else { format!("Group {}", k + 1) };
            (name, g.iter().filter(|&&i| (0..count).contains(&i)).map(|&i| base + i as usize * CLUB_SIZE).filter(|&c| readable(c, 0x5b)).collect())
        })
        .collect()
}

unsafe fn tall(f: u32) -> i32 {
    game::<extern "C" fn(i32) -> i32>(0x5e5cd0)((f & 0xffff) as i32)
}

/// A club's short name (its long one when it has none).
unsafe fn short_name(club: usize) -> Vec<u8> {
    Some(game_text(club + 0x38, 26)).filter(|s| !s.is_empty()).unwrap_or_else(|| game_text(club + 4, 51))
}

/// A grid's height: `n` groups of up to `teams` in `cols` columns, rows `rh`, headers `hh`, gap `g`.
fn height(n: usize, teams: usize, cols: i32, rh: i32, hh: i32, g: i32) -> i32 {
    let rows = (n as i32 + cols - 1) / cols;
    rows * (hh + teams as i32 * rh + g / 2) + (rows - 1) * g
}

/// The groups in a grid in `r`: a card a group (its name, then its clubs with their crests), the
/// reader's club and its group in gold. Each club's row goes into `hits`.
unsafe fn grid(r: Rect, gs: &[(String, Vec<usize>)], cols: i32, rh: i32, fonts: &[u32], head: u32, g: i32, hits: &mut Vec<(Rect, usize)>) {
    let own = human_club_ptr().unwrap_or(0);
    let teams = gs.iter().map(|g| g.1.len()).max().unwrap_or(0) as i32;
    let hh = tall(head) + 8;
    let cw = (r.2 - r.0 - g * (cols - 1)) / cols;
    let ch = hh + teams * rh + g / 2;
    // one font for every name: the largest the longest name fits in (user 2026-12-01: a font a
    // name was a mess of sizes)
    let pad = (cw / 20).clamp(4, 10);
    let room = cw - 2 * pad - 2 - rh * 70 / 100 - 6;
    let names: Vec<Vec<u8>> = gs.iter().flat_map(|g| g.1.iter()).map(|&c| short_name(c)).collect();
    let font = fonts.iter().copied().find(|&f| names.iter().all(|n| text_width(f, n) <= room)).unwrap_or(F1);
    let (mx, my) = (*(MOUSE_X as *const i32), *(MOUSE_Y as *const i32));
    for (k, (name, clubs)) in gs.iter().enumerate() {
        let (c, w) = (k as i32 % cols, k as i32 / cols);
        let (x, y) = (r.0 + c * (cw + g), r.1 + w * (ch + g));
        let mine = clubs.contains(&own);
        stadium::gradient((x, y, x + cw, y + ch), CARD, CARD_LOW, if mine { EDGE_OWN } else { EDGE }, 6);
        text_at(x + pad, y + 2, y + hh, head, GOLD, &to_latin1(&name.to_uppercase()), 0);
        fill(x + pad, y + hh, x + cw - pad, y + hh, EDGE);
        let crest = rh * 70 / 100;
        for (i, &club) in clubs.iter().enumerate() {
            let (ya, yb) = (y + hh + i as i32 * rh, y + hh + (i as i32 + 1) * rh);
            let row = (x + 2, ya + 1, x + cw - 2, yb - 1);
            let lit = (row.0..row.2).contains(&mx) && (row.1..row.3).contains(&my);
            if lit {
                rounded(row.0, row.1, row.2, row.3, LIT, 4);
            }
            hits.push((row, club));
            if club == own {
                fill(x + 2, ya + 3, x + 4, yb - 3, GOLD);
            }
            let mut tx = x + pad + 2;
            if draw_crest(&game_text(club + 4, 51), tx, (ya + yb - crest) / 2, crest) {
                tx += crest + 6;
            }
            text_at(tx, ya, yb, font, if club == own { GOLD } else if lit { WHITE } else { LIGHT }, &short_name(club), 0);
        }
    }
}

/// The story's groups under its text, in `r` (the room between the text and the chips): true
/// when they fit and were drawn; else the caller shows the Full Draw button.
pub unsafe fn inline(r: Rect, gs: &[(String, Vec<usize>)], font: u32, small: u32) -> bool {
    let teams = gs.iter().map(|g| g.1.len()).max().unwrap_or(0);
    if gs.is_empty() || teams == 0 {
        return false;
    }
    let cols = (gs.len() as i32).min(4);
    let g = 10;
    let hh = tall(small) + 8;
    for f in [font, small, F1] {
        let rh = tall(f) + 8;
        if height(gs.len(), teams, cols, rh, hh, g) <= r.3 - r.1 {
            let mut hits = Vec::new();
            grid(r, gs, cols, rh, &[f, small, F1], small, g, &mut hits);
            return true;
        }
    }
    false
}

/// The gold Full Draw button at x on the chips' row (r1..r2): its box.
pub unsafe fn button(x: i32, r1: i32, r2: i32, font: u32, record: usize, numbered: bool) -> Rect {
    let w = text_width(font, b"Full Draw") + 36;
    let r = (x, r1 + 4, x + w, r2 - 4);
    let (mx, my) = (*(MOUSE_X as *const i32), *(MOUSE_Y as *const i32));
    let lit = (r.0..r.2).contains(&mx) && (r.1..r.3).contains(&my);
    pill(r.0, r.1, r.2, r.3, if lit { [0xf2, 0xcc, 0x66] } else { GOLD });
    text_at((r.0 + r.2) / 2, r1, r2, font, [0x14, 0x14, 0x14], b"Full Draw", 1);
    CHIP = Some((r, record, numbered));
    r
}

/// The page: a header with the competition and Close, every group over the rest of the screen.
#[allow(static_mut_refs)]
pub unsafe fn flip() {
    if !OPEN {
        return;
    }
    let (record, numbered) = PAGE;
    let gs = groups(record, numbered);
    let (sw, sh) = screen();
    let left = bar_end(sw);
    fill(left, 0, sw - 1, sh - 1, PAGE_BG);
    let m = (sh / 88).max(6);
    let bar = sh * 8 / 100;
    fill(left, 0, sw - 1, bar, [0x11, 0x16, 0x1e]);
    fill(left, bar, sw - 1, bar + 1, EDGE);
    let name = if readable(record, 60) { game_text(record + 4, 51) } else { Vec::new() };
    let mut tx = left + m * 2;
    let cs = bar - m;
    if draw_crest(&name, tx, (bar - cs) / 2, cs) {
        tx += cs + m * 2;
    }
    let (big, mid, small) = (teletext::font_for(sh / 26), teletext::font_for(sh / 44), teletext::font_for(sh / 60));
    text_at(tx, 2, bar * 62 / 100, big, WHITE, &name.to_ascii_uppercase(), 0);
    let teams: usize = gs.iter().map(|g| g.1.len()).sum();
    text_at(tx, bar * 56 / 100, bar - 2, small, DIM, &to_latin1(&format!("THE DRAW  -  {} groups, {teams} teams", gs.len())), 0);
    let mut hits: Vec<(Rect, usize)> = Vec::new();
    let b = (sw - m * 2 - sw / 10, m, sw - m * 2, bar - m);
    let lit = UNDER.and_then(|u| HITS.get(u)).is_some_and(|h| h.1 == 0);
    stadium::gradient(b, if lit { [0x3a, 0x62, 0xa0] } else { [0x2c, 0x50, 0x8a] }, if lit { [0x26, 0x44, 0x74] } else { [0x1c, 0x36, 0x62] }, [0x3e, 0x66, 0xa8], 6);
    text_at((b.0 + b.2) / 2, b.1, b.3, mid, WHITE, b"Close", 1);
    hits.push((b, 0));
    let area = (left + m * 2, bar + m * 2, sw - m * 2, sh - m * 2);
    let most = gs.iter().map(|g| g.1.len()).max().unwrap_or(0);
    if gs.is_empty() || most == 0 {
        text_at((area.0 + area.2) / 2, area.1, area.1 + 40, mid, DIM, b"The groups are not known yet.", 1);
    } else {
        // the biggest rows that fit, in as few columns as will do
        let g = m * 2;
        let hh = tall(small) + 10;
        let fit = (8..=(sh / 36).max(8)).rev().step_by(2).find_map(|px| {
            let rh = tall(teletext::font_for(px)) + px / 2 + 4;
            (gs.len().min(4) as i32..=12).find(|&c| height(gs.len(), most, c, rh, hh, g) <= area.3 - area.1 && (area.2 - area.0) / c >= 150).map(|c| (c, rh, px))
        });
        // ponytail: past 12 columns of the smallest rows the last groups are cut; no cup that big seen
        let (cols, rh, px) = fit.unwrap_or((12, tall(F1) + 6, 8));
        let fonts: Vec<u32> = (8..=px).rev().map(|p| teletext::font_for(p)).collect();
        grid(area, &gs, cols, rh, &fonts, small, g, &mut hits);
    }
    HITS = hits;
}

/// The mouse: the news story's Full Draw opens the page; while it is open it takes every click
/// but the menu bar's (which leaves it): Close, a club (opened by the news screen's input).
#[allow(static_mut_refs)]
pub unsafe fn input(mx: i32, my: i32, released: bool) -> Option<bool> {
    let inside = |r: Rect| (r.0..r.2).contains(&mx) && (r.1..r.3).contains(&my);
    if !OPEN {
        let (r, record, numbered) = CHIP?;
        if !inside(r) {
            return None;
        }
        *(LEFT_CLICK as *mut u32) = 0;
        if released {
            (OPEN, PAGE, UNDER, OPENED_AT) = (true, (record, numbered), None, Some(std::time::Instant::now()));
            HITS.clear();
            CHIP = None;
        }
        return Some(true);
    }
    if mx < bar_end(screen().0) {
        if released {
            OPEN = false;
            REDRAW = true;
        }
        return None;
    }
    *(LEFT_CLICK as *mut u32) = 0;
    *(assistant::RIGHT_CLICK as *mut u32) = 0;
    let under = HITS.iter().position(|h| inside(h.0));
    let moved = std::mem::replace(&mut UNDER, under) != under;
    if !released || OPENED_AT.is_some_and(|t| t.elapsed().as_millis() < 300) {
        return Some(moved);
    }
    match under.map(|k| HITS[k].1) {
        Some(0) => OPEN = false,
        Some(club) => {
            PENDING_CLUB = (0, club);
            OPEN = false;
        }
        None => return Some(moved),
    }
    REDRAW = true;
    Some(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draw_titles() {
        assert!(is_draw(b"Dutch Cup groups drawn"));
        assert!(is_draw(b"Champions League Phase 2 groups drawn"));
        assert!(!is_draw(b"2002/03 Premier Division fixture list"));
    }

    /// The 2002 World Cup as the game files it: groups A..G in stages 0..6, the eighth in stage
    /// 255 rounds 0..2 (a day earlier), the round of 16 stage 7, quarter-finals on in stage 255.
    #[test]
    fn world_cup_eighth_group() {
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
        assert_eq!(gs.len(), 8);
        assert_eq!(gs[0], vec![28, 29, 30, 31]);
        assert_eq!(gs[1], vec![0, 1, 2, 3]);
    }

    #[test]
    fn grid_height() {
        // 8 groups of 4 in 4 columns: two rows of cards
        assert_eq!(height(8, 4, 4, 20, 30, 10), 2 * (30 + 80 + 5) + 10);
        assert_eq!(height(3, 4, 4, 20, 30, 10), 30 + 80 + 5);
    }
}
