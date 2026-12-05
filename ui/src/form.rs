//! A club's last results (switch `form_timeline`, the user's wish of 2026-11-07): read through
//! the game's FIXTURE_MANAGER::find_fixtures (0x5acbe0, as the club screen asks it, 0x454bdf),
//! drawn as a strip in the club header (opponent's crest over a W / D / L pill with the score) and
//! used by the match card (`card.rs`).
//!
//! A fixture (the list holds 0x4f-byte copies, freed with the list): +0xc the home club's index,
//! +0x10 the away club's, +0x28 the year, +0x2a the day of the year (the rebuild's
//! fixture_moves.rs `put_date`), +0x43 / +0x44 the home and away goals, 0xff before it is played
//! (the club screen's own test of +0x43, 0x454c0d; traced 2026-11-07 on the user's game: +0x2e /
//! +0x2f, first guessed, are part of another date).

use crate::*;

const FIXTURE_MANAGER: usize = 0xae2a58;
// A network client has no world of its own (`readable` there looks at the host's memory): the
// game's find_fixtures on the host's pointer crashed it (0x5abf36, night 7, 2026-11-07). On a
// client nothing is asked: no form there (ponytail: ask the host if the client wants it).
const FIND_FIXTURES: usize = 0x5acbe0; // thiscall(this, start day, start year, end day, end year, club index, List*, comp -1, type -2, side -1)
const LIST_NEW: usize = 0x68d020; // LLIST::LLIST, thiscall
const LIST_CLEAR: usize = 0x68d040; // LLIST teardown: frees its nodes and the copies
const GET_PREV: usize = 0x68d1d0;
const TODAY: usize = 0xae2c90;

/// One played match of a club: the opponent's club index, goals for and against, at home.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Result_ {
    pub opponent: i32,
    pub goals_for: i32,
    pub against: i32,
    pub home: bool,
    pub day: i32, // year * 366 + day of the year
    pub friendly: bool, // a friendly (not a league or cup match): the season card's biggest win leaves it out
    pub comp: i32,      // the competition's id (fixture +0): league or cup
}

const COMPS: usize = 0xae23d0; // the competition table (as challenge/mod.rs reads it): 0x6b a row, +4 the name
const COMP_COUNT: usize = 0xae2378;

/// The competition (id, fixture +0) is a friendly: the last 0x7f competitions are the friendly
/// mini leagues and cups (the rebuild's `is_friendly_competition`), or it is named Friendly.
unsafe fn is_friendly(comp: i32) -> bool {
    let (table, count) = (rd::<usize>(COMPS), rd::<i32>(COMP_COUNT));
    if comp < 0 || count <= 0 || comp >= count || !readable(table, count as usize * 0x6b) {
        return false;
    }
    comp >= count - 0x7f || latin1(&game_text(table + comp as usize * 0x6b + 4, 51)).to_lowercase().starts_with("friendly")
}

impl Result_ {
    /// 'W', 'D' or 'L'.
    pub fn letter(&self) -> u8 {
        match self.goals_for.cmp(&self.against) {
            std::cmp::Ordering::Greater => b'W',
            std::cmp::Ordering::Equal => b'D',
            std::cmp::Ordering::Less => b'L',
        }
    }
}

/// The last `max` played matches of the club (index), newest first, from the last 200 days.
/// Kept per club and day, for 20 s at most: the day's own match comes in once played (the
/// header kept the morning's form all evening, night 15).
#[allow(static_mut_refs)]
pub unsafe fn results(club: i32, max: usize) -> Vec<Result_> {
    static mut KEPT: Vec<(i32, i32, std::time::Instant, Vec<Result_>)> = Vec::new();
    let (day, year) = (rd::<i16>(TODAY) as i32, rd::<i16>(TODAY + 2) as i32);
    let today = year * 366 + day;
    if let Some(k) = KEPT.iter().find(|k| k.0 == club && k.1 == today && k.2.elapsed().as_secs() < 20) {
        return k.3.iter().take(max).copied().collect();
    }
    let (start_day, start_year) = if day >= 200 { (day - 200, year) } else { (day + 366 - 200, year - 1) };
    let out = played(club, (start_day, start_year), (day, year), 10);
    KEPT.retain(|k| k.1 == today && k.0 != club);
    if KEPT.len() < 64 {
        KEPT.push((club, today, std::time::Instant::now(), out.clone()));
    }
    out.into_iter().take(max).collect()
}

/// The club's (index) played matches between two dates (day of the year, year), newest first, at
/// most `max` (asked of the game each time: `results` keeps a day's).
pub unsafe fn played(club: i32, (start_day, start_year): (i32, i32), (day, year): (i32, i32), max: usize) -> Vec<Result_> {
    let fm = rd::<usize>(FIXTURE_MANAGER);
    let mut out = Vec::new();
    if club >= 0 && !remote::CLIENT && readable(fm, 16) && (1900..2200).contains(&year) && (1900..2200).contains(&start_year) {
        let mut list = [0u8; 64];
        let l = list.as_mut_ptr() as usize;
        game::<extern "thiscall" fn(usize)>(LIST_NEW)(l);
        game::<extern "thiscall" fn(usize, i32, i32, u32, u32, i32, usize, i32, i32, i32) -> i32>(FIND_FIXTURES)(fm, start_day, start_year, day as u32, year as u32, club, l, -1, -2, -1);
        // newest first: the cursor at the tail, then back (as history::newest)
        ((l + 10) as *mut u32).write_unaligned(((l + 6) as *const u32).read_unaligned());
        let prev = game::<extern "thiscall" fn(usize) -> usize>(GET_PREV);
        let mut seen = 0;
        while let Some(f) = Some(prev(l)).filter(|&f| f != 0) {
            seen += 1;
            if seen > 1000 || !readable(f, 0x4f) {
                break;
            }
            let (h, a) = (rd::<i32>(f + 0xc), rd::<i32>(f + 0x10));
            // (the score at +0x43 / +0x44, 0xff before it is played: traced on the user's game,
            // Dorking 3-0 on 1 January 2029 = 03 00; +0x45 / +0x46 seem the half-time score)
            let (hg, ag) = (rd::<u8>(f + 0x43), rd::<u8>(f + 0x44));
            let played = hg != 0xff && ag != 0xff;
            if trace() && out.len() < 12 {
                let raw: Vec<u8> = (0x24..0x4f).map(|o| rd::<u8>(f + o)).collect();
                log(&format!("form {club}: home {h} away {a} day {} {} played {played} bytes 0x24.. {raw:02x?}", rd::<i16>(f + 0x2a), rd::<i16>(f + 0x28)));
            }
            if !played || hg == 0xff || ag == 0xff || hg > 40 || ag > 40 || (h != club && a != club) {
                continue;
            }
            // (the club's reserve team shares its index: its matches came in, 0-4 and 4-4 on the
            // season card's last six, night 10; dash.rs filters the same way)
            if comp_name(rd::<i32>(f)).starts_with(b"Reserve") {
                continue;
            }
            let home = h == club;
            out.push(Result_ {
                opponent: if home { a } else { h },
                goals_for: if home { hg } else { ag } as i32,
                against: if home { ag } else { hg } as i32,
                home,
                day: rd::<i16>(f + 0x28) as i32 * 366 + rd::<i16>(f + 0x2a) as i32,
                friendly: is_friendly(rd::<i32>(f)),
                comp: rd::<i32>(f),
            });
            if out.len() >= max {
                break;
            }
        }
        game::<extern "thiscall" fn(usize)>(LIST_CLEAR)(l);
    }
    out.sort_by_key(|r| -r.day);
    out
}

/// A fixture as the dashboard export lists it: competition id (+0), home and away club indices,
/// the score (None before it is played), the date as (day of the year, year).
#[derive(Clone, Copy, Debug)]
pub struct Fixture {
    pub comp: i32,
    pub home: i32,
    pub away: i32,
    pub score: Option<(i32, i32)>,
    pub date: (i32, i32),
}

/// The club's (index) fixtures between two dates, played or not, oldest first.
pub unsafe fn fixtures(club: i32, (start_day, start_year): (i32, i32), (day, year): (i32, i32)) -> Vec<Fixture> {
    let fm = rd::<usize>(FIXTURE_MANAGER);
    let mut out = Vec::new();
    if club < 0 || remote::CLIENT || !readable(fm, 16) || !(1900..2200).contains(&year) || !(1900..2200).contains(&start_year) {
        return out;
    }
    let mut list = [0u8; 64];
    let l = list.as_mut_ptr() as usize;
    game::<extern "thiscall" fn(usize)>(LIST_NEW)(l);
    game::<extern "thiscall" fn(usize, i32, i32, u32, u32, i32, usize, i32, i32, i32) -> i32>(FIND_FIXTURES)(fm, start_day, start_year, day as u32, year as u32, club, l, -1, -2, -1);
    ((l + 10) as *mut u32).write_unaligned(((l + 6) as *const u32).read_unaligned());
    let prev = game::<extern "thiscall" fn(usize) -> usize>(GET_PREV);
    let mut seen = 0;
    while let Some(f) = Some(prev(l)).filter(|&f| f != 0) {
        seen += 1;
        if seen > 2000 || !readable(f, 0x4f) {
            break;
        }
        let (h, a) = (rd::<i32>(f + 0xc), rd::<i32>(f + 0x10));
        if h != club && a != club {
            continue;
        }
        let (hg, ag) = (rd::<u8>(f + 0x43), rd::<u8>(f + 0x44));
        let score = (hg != 0xff && ag != 0xff && hg <= 40 && ag <= 40).then_some((hg as i32, ag as i32));
        out.push(Fixture { comp: rd::<i32>(f), home: h, away: a, score, date: (rd::<i16>(f + 0x2a) as i32, rd::<i16>(f + 0x28) as i32) });
    }
    game::<extern "thiscall" fn(usize)>(LIST_CLEAR)(l);
    out.sort_by_key(|f| f.date.1 * 366 + f.date.0);
    out
}

/// Every fixture of a competition (its id) between two dates, the game's 79 bytes each:
/// find_fixtures with no team (-1) and the competition (0x5acbe0 then looks under the
/// competition's own kind only). The cup dashboard reads +0x2c the edition's year, +0x42 the
/// stage (a group, the league phase; 255 the rounds of no group), +0x34 the round or matchday.
pub unsafe fn comp_fixtures(comp: i32, (start_day, start_year): (i32, i32), (day, year): (i32, i32)) -> Vec<[u8; 0x4f]> {
    let fm = rd::<usize>(FIXTURE_MANAGER);
    let mut out = Vec::new();
    if comp < 0 || remote::CLIENT || !readable(fm, 16) || !(1900..2200).contains(&year) || !(1900..2200).contains(&start_year) {
        return out;
    }
    let mut list = [0u8; 64];
    let l = list.as_mut_ptr() as usize;
    game::<extern "thiscall" fn(usize)>(LIST_NEW)(l);
    game::<extern "thiscall" fn(usize, i32, i32, u32, u32, i32, usize, i32, i32, i32) -> i32>(FIND_FIXTURES)(fm, start_day, start_year, day as u32, year as u32, -1, l, comp, -2, -1);
    ((l + 10) as *mut u32).write_unaligned(((l + 6) as *const u32).read_unaligned());
    let prev = game::<extern "thiscall" fn(usize) -> usize>(GET_PREV);
    while let Some(f) = Some(prev(l)).filter(|&f| f != 0) {
        if out.len() > 5000 || !readable(f, 0x4f) {
            break;
        }
        if rd::<i32>(f) == comp {
            out.push(std::ptr::read_unaligned(f as *const [u8; 0x4f]));
        }
    }
    game::<extern "thiscall" fn(usize)>(LIST_CLEAR)(l);
    out
}

/// A competition's name by its id (the fixture's +0).
pub unsafe fn comp_name(comp: i32) -> Vec<u8> {
    let (table, count) = (rd::<usize>(COMPS), rd::<i32>(COMP_COUNT));
    if comp < 0 || comp >= count || !readable(table, count as usize * 0x6b) {
        return Vec::new();
    }
    game_text(table + comp as usize * 0x6b + 4, 51)
}

/// A competition's short name (+0x38, as a club's: after the name and a gender byte), else its name.
pub unsafe fn comp_short(comp: i32) -> Vec<u8> {
    let (table, count) = (rd::<usize>(COMPS), rd::<i32>(COMP_COUNT));
    if comp < 0 || comp >= count || !readable(table, count as usize * 0x6b) {
        return Vec::new();
    }
    let s = game_text(table + comp as usize * 0x6b + 0x38, 26);
    if s.iter().any(|c| c.is_ascii_alphabetic()) { s } else { comp_name(comp) }
}

/// A competition is a friendly (by its id).
pub unsafe fn friendly(comp: i32) -> bool {
    is_friendly(comp)
}

/// The club's (index) fixture of today, played or not: the home and away club indices.
pub unsafe fn today_fixture(club: i32) -> Option<(i32, i32)> {
    let fm = rd::<usize>(FIXTURE_MANAGER);
    let (day, year) = (rd::<i16>(TODAY) as i32, rd::<i16>(TODAY + 2) as i32);
    if club < 0 || remote::CLIENT || !readable(fm, 16) || !(1900..2200).contains(&year) {
        return None;
    }
    let mut list = [0u8; 64];
    let l = list.as_mut_ptr() as usize;
    game::<extern "thiscall" fn(usize)>(LIST_NEW)(l);
    game::<extern "thiscall" fn(usize, i32, i32, u32, u32, i32, usize, i32, i32, i32) -> i32>(FIND_FIXTURES)(fm, day, year, day as u32, year as u32, club, l, -1, -2, -1);
    ((l + 10) as *mut u32).write_unaligned(((l + 6) as *const u32).read_unaligned());
    let f = game::<extern "thiscall" fn(usize) -> usize>(GET_PREV)(l);
    let out = (f != 0 && readable(f, 0x4f)).then(|| (rd::<i32>(f + 0xc), rd::<i32>(f + 0x10))).filter(|m| m.0 == club || m.1 == club);
    game::<extern "thiscall" fn(usize)>(LIST_CLEAR)(l);
    out
}

/// A result's colours: W green, D blue-grey, L red.
pub fn colour(letter: u8) -> [u8; 3] {
    match letter {
        b'W' => [0x3e, 0xa8, 0x6a],
        b'D' => [0x6a, 0x7c, 0x96],
        _ => [0xd0, 0x50, 0x48],
    }
}

/// A club's (index) last five as letters, newest first: on a network client the host's (key 'f';
/// the client asking its own game crashed it, night 7), here the game's.
pub unsafe fn letters_of(club: i32) -> Vec<u8> {
    if remote::CLIENT {
        return ask_host(&key(b'f', &[club as u32])).unwrap_or_default();
    }
    // (no friendlies: a pre-season win still sat in the August form, night 15 play)
    results(club, 12).iter().filter(|r| !r.friendly).take(5).map(Result_::letter).collect()
}

/// The club header's form: the last five as small W / D / L pills in a row centred on `cx`
/// (y1..y2), oldest at the left; no crests or scores (user, 2026-11-07: ten crests and scores
/// beside the name were too much; those are on the match card).
pub unsafe fn mini(club: usize, cx: i32, y1: i32, y2: i32) {
    let index = ((club - rd::<usize>(CLUB_TABLE)) / CLUB_SIZE) as i32;
    let mut last = letters_of(index);
    if last.is_empty() || y2 - y1 < 8 {
        return;
    }
    last.reverse();
    let h = y2 - y1;
    let (w, gap) = (h * 14 / 10, 4);
    let font = SMALL_FONT.unwrap_or(0xffff0001);
    let x0 = cx - (last.len() as i32 * (w + gap) - gap) / 2;
    for (k, r) in last.iter().enumerate() {
        let x = x0 + k as i32 * (w + gap);
        pill(x, y1, x + w, y2, colour(*r));
        text_at(x + w / 2, y1, y2, font, [0xf4, 0xf6, 0xf8], &[*r], 1);
    }
}

/// The next five fixtures as difficulty chips (switch `next_five`, night 15), in the band's right
/// half: from `cx` (the band's centre) to `x2`, y1..y2.
/// Chips go right of the form pills, stopping short of the right-hand logo.
pub unsafe fn next_five(club: usize, cx: i32, x2: i32, y1: i32, y2: i32) {
    #[allow(static_mut_refs)]
    static mut KEPT: Vec<(i32, i32, std::time::Instant, Vec<(Vec<u8>, bool, bool, usize)>)> = Vec::new(); // (club, day, asked) -> chips (20 s: a match played today drops out): short, home, cup, level
    let (table, h) = (rd::<usize>(CLUB_TABLE), y2 - y1);
    if remote::CLIENT || h < 8 || club < table || !readable(club, 0x90) {
        return;
    }
    let index = ((club - table) / CLUB_SIZE) as i32;
    let (day, year) = (rd::<i16>(TODAY) as i32, rd::<i16>(TODAY + 2) as i32);
    let today = year * 366 + day;
    #[allow(static_mut_refs)]
    let kept = &mut KEPT;
    if !kept.iter().any(|k| k.0 == index && k.1 == today && k.2.elapsed().as_secs() < 20) {
        let end = if day + 90 >= 366 { (day + 90 - 366, year + 1) } else { (day + 90, year) };
        let own_league = rd::<i32>(club + 0x57);
        let own_place = challenge::league_place(club);
        let mut chips = Vec::new();
        for f in fixtures(index, (day, year), end) {
            if f.score.is_some() || is_friendly(f.comp) || comp_name(f.comp).starts_with(b"Reserve") || f.date.1 * 366 + f.date.0 < today {
                continue;
            }
            let (home, opp) = if f.home == index { (true, f.away) } else { (false, f.home) };
            let o = table + opp.max(0) as usize * CLUB_SIZE;
            if opp < 0 || !readable(o, 0x90) {
                continue;
            }
            // difficulty: places when both sit in one league table, else reputation (club +0x80)
            let level = match (own_place, challenge::league_place(o)) {
                (Some((a, n)), Some((b, _))) if rd::<i32>(o + 0x57) == own_league => {
                    let d = b - a; // positive: the opponent is lower down
                    if d >= n / 4 { 0 } else if d > -(n / 4) { 1 } else if d > -(n / 2) { 2 } else { 3 }
                }
                _ => {
                    let d = rd::<i16>(o + 0x80) as i32 - rd::<i16>(club + 0x80) as i32;
                    if d >= 1000 { 0 } else if d > -1000 { 1 } else if d > -2500 { 2 } else { 3 }
                }
            };
            let mut s = game_text(o + 0x38, 26);
            if s.is_empty() {
                s = game_text(o + 4, 51);
            }
            let s: Vec<u8> = s.iter().take(3).map(|b| b.to_ascii_uppercase()).collect();
            chips.push((s, home, f.comp != own_league, level));
            if chips.len() >= 5 {
                break;
            }
        }
        kept.retain(|k| k.1 == today && k.0 != index);
        if kept.len() < 64 {
            kept.push((index, today, std::time::Instant::now(), chips));
        }
    }
    let Some(k) = kept.iter().find(|k| k.0 == index && k.1 == today) else { return };
    let k = (k.0, k.1, &k.3);
    let (w, gap) = (h * 14 / 10, 4);
    let pills = results(index, 5).len() as i32;
    let font = SMALL_FONT.unwrap_or(0xffff0001);
    let mut x = cx + (pills * (w + gap) - gap) / 2 + 12;
    let stop = x2 - h * 4;
    for (s, home, cup, level) in k.2.iter() {
        let mut label = s.clone();
        label.extend_from_slice(if *home { b" h" } else { b" a" });
        let cw = text_width(font, &label) + 10;
        if x + cw > stop {
            break;
        }
        let c = [[0x2e, 0x9e, 0x5b], [0x5a, 0x6b, 0x7d], [0xd9, 0x8a, 0x1c], [0xc0, 0x39, 0x2b]][*level];
        if *cup {
            pill(x, y1, x + cw, y2, [0xe0, 0xb0, 0x30]); // gold top edge: the chip sits 2 px lower
            pill(x, y1 + 2, x + cw, y2, c);
        } else {
            pill(x, y1, x + cw, y2, c);
        }
        text_at(x + cw / 2, y1, y2, font, [0xf4, 0xf6, 0xf8], &label, 1);
        x += cw + gap;
    }
}

/// The club's Fixtures tab rows (night 15), read from the cells the game draws left to right:
/// date, opponent, H / A, competition, result. Per row: the opponent gets its crest, H / A a chip,
/// the result a pill by our outcome ("W 1-0": our goals first, with the H / A chip beside it that
/// reads better than the game's home:away order), the next unplayed row a lit band with a gold
/// edge. Returns true when it drew the cell itself. 1280 wide and up.
#[allow(static_mut_refs)]
pub unsafe fn fixture_cell(x1: i32, y1: i32, x2: i32, y2: i32, flags: u32, font: u32, t: &[u8]) -> bool {
    // (y of the row, date seen, home) of the row being drawn; the next game's row from the last frame / this one
    static mut ROW: (i32, bool, bool) = (0, false, false);
    static mut LAST_Y: i32 = 0;
    static mut NEXT_Y: i32 = 0;
    static mut NEXT_NEW: i32 = 0;
    // (this frame's rows and the last played one)
    static mut ROWS: Vec<i32> = Vec::new();
    static mut PLAYED: i32 = 0;
    let (sw, _) = screen();
    if sw < 1280 || font >> 16 != 0xffff || y2 - y1 < 12 || y2 - y1 > 40 || t.is_empty() {
        return false;
    }
    let is_date = t.len() >= 9 && t.len() <= 14 && [&b"Mon "[..], b"Tue ", b"Wed ", b"Thu ", b"Fri ", b"Sat ", b"Sun "].iter().any(|d| t.starts_with(d)) && t[4].is_ascii_digit();
    let left = |w: i32| if flags & 4 != 0 { (x1 + x2 - w) / 2 } else if flags & 2 != 0 { x2 - w } else { x1 };
    if is_date {
        if y1 <= LAST_Y {
            // (a new frame: the next game is the first row under the last played one)
            NEXT_NEW = if PLAYED > 0 { ROWS.iter().copied().find(|&y| y > PLAYED).unwrap_or(0) } else { 0 };
            if NEXT_NEW != NEXT_Y {
                NEXT_Y = NEXT_NEW;
                REDRAW = true;
            }
            ROWS.clear();
            PLAYED = 0;
        }
        ROWS.push(y1);
        LAST_Y = y1;
        ROW = (y1, true, false);
        if y1 == NEXT_Y {
            fill(x1, y1, sw * 1610 / 1680, y2, SELECTED);
            fill(x1, y1, x1 + 4, y2, GOLD);
        }
        return false;
    }
    if !ROW.1 || ROW.0 != y1 {
        // (a row ends where a text of another row comes: the Fixtures' last row, y 844, was kept
        // and a league table's row there got a second crest, night 16)
        ROW.1 = false;
        return false;
    }
    let h = y2 - y1;
    // the opponent: a small crest before the name
    // (short names too: "AZ", "NAC", "PSV" had none, user 2026-12-03; club_named keeps out the rest)
    if x1 > sw / 5 && x1 < sw / 2 && t.len() >= 2 && t.iter().any(|b| b.is_ascii_alphabetic()) {
        if club_named(t).is_some() {
            let size = h - 4;
            draw_crest(t, x1 - size - 4, y1 + 2, size);
        }
        return false;
    }
    // H / A as a chip
    if t == b"H" || t == b"A" {
        ROW.2 = t == b"H";
        let (cw, ch) = (h * 12 / 10, h - 6);
        let w = text_width(font, t);
        let cx = left(w) + w / 2;
        let (bg, fg) = if ROW.2 { ([0xc8, 0xd2, 0xe0], [0x20, 0x26, 0x30]) } else { ([0x2a, 0x31, 0x3c], [0xd8, 0xdf, 0xe8]) };
        rounded(cx - cw / 2, y1 + 3, cx + cw / 2, y1 + 3 + ch, bg, 4);
        put(cx - cw / 2, y1, cx + cw / 2, y2, 0xc, font, fg, &latin1(t));
        return true;
    }
    // the result at the right
    if x1 > sw * 3 / 4 {
        let s = latin1(t);
        if let Some((a, b)) = s.split_once(':').and_then(|(a, b)| Some((a.trim().parse::<i32>().ok()?, b.trim().parse::<i32>().ok()?))) {
            // (the game writes the club's own goals first, home or away: Hartlepool (a) 3:1 was a win)
            let (us, them) = (a, b);
            PLAYED = PLAYED.max(y1);
            let (letter, c) = if us > them { ("W", [0x2e, 0x9e, 0x5b]) } else if us == them { ("D", [0x5a, 0x6b, 0x7d]) } else { ("L", [0xc0, 0x39, 0x2b]) };
            let label = format!("{letter} {us}-{them}");
            let w = text_width(font, label.as_bytes()) + 16;
            let cx = left(text_width(font, t)) + text_width(font, t) / 2;
            rounded(cx - w / 2, y1 + 3, cx + w / 2, y2 - 3, c, 4);
            put(cx - w / 2, y1, cx + w / 2, y2, 0xc, font, [0xf4, 0xf6, 0xf8], &label);
            return true;
        }
    }
    false
}
