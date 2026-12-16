//! The national pool (switch `national_pool`, the user's wish of 2026-11-07, reworked 2026-12-15):
//! for a national team manager, every player whose first nationality is the team's country (the
//! game's search leaves out the low reputations, and its nation filter has no entry for some
//! countries, Cameroon), as the assistant rates them, by position group, sortable by any column.
//! Per row three boxes call him up to, or drop him from, the A, B and under-21 squads, as the
//! player profile's "Call Up To / Remove From" does once its dialog is confirmed (0x778fd0 asks,
//! 0x779610 does it): the game's own check 0x76db00 first (its reason shown when it says no),
//! out of his old squad (0x7762f0), into the new one (0x776250). "Assistant picks squads" picks
//! A, then the under-21s, then B for the human's tactic (`assistant::national_squad`). From the
//! squad screen's Assistant menu, "National pool", when the team is a national team.

use crate::*;

const SENIOR_SIDE: usize = 0x53b3d0; // cdecl(nation) -> its senior side (club record)
const U21_SIDE: usize = 0x53b4f0; // cdecl(nation) -> its under-21 side, 0 none
const CAN_CHANGE: usize = 0x76db00; // stdcall(nation, kind, Staff*, adding, char *reason, len) -> 0 when not allowed
const CALL_UP: usize = 0x776250; // stdcall(nation, kind, Staff*): into the side's list, squad bit 4 (A, U21) or 8 (B)
const DROP: usize = 0x7762f0; // stdcall(nation, kind, Staff*): out of the side's selections and list
/// At most this many a position group for a big country (the best by the assistant's eye).
const PER_GROUP: usize = 100;
/// The squads the assistant fills (the game's limit for a match that is not in a finals tournament).
const SQUAD_SIZE: usize = 22;
/// The squad codes here: 0 none, 1 A, 2 B, 3 under-21 (the game's kind is the code less one).
const SQUADS: [&str; 3] = ["A", "B", "U21"];

#[derive(Clone)]
struct Man {
    staff: usize,
    name: Vec<u8>,
    positions: Vec<u8>,
    group: usize,
    age: i32,
    club: Vec<u8>,
    caps: i32,
    goals: i32,
    score: i32,
    squad: u8,
}

static mut OPEN: bool = false;
/// The national pool is up (over the game's screen).
pub(crate) fn page_open() -> bool {
    unsafe { OPEN }
}
static mut TEAM: usize = 0;
static mut MEN: Vec<Man> = Vec::new();
static mut FILTER: usize = 0; // 0 all, 1..=4 a group
static mut IN_SQUAD: u8 = 0; // 0 all, 1 in a squad, 2 not in one
static mut SORT: (usize, bool) = (5, true); // column, descending
static mut PAGE: usize = 0;
static mut HAS_U21: bool = true;
/// What the last change or the assistant said (the game's reason when it said no).
static mut MESSAGE: Vec<u8> = Vec::new();
/// This frame's click spots (rect, what).
static mut SPOTS: Vec<((i32, i32, i32, i32), Spot)> = Vec::new();

#[derive(Clone, Copy, PartialEq)]
enum Spot {
    Back,
    Filter(usize),
    InSquad,
    Prev,
    Next,
    Sort(usize),
    Auto,
    Squad(usize, u8), // the staff, the squad code clicked
}

// A network client: the list is gathered on the host, key 'n' (team, a request number, then
// pairs: staff and the squad he is to be in, 0 none; staff 0 with 9: the assistant's pick). A
// pair names where a man ends up, not a flip, so asking again does no harm.
/// Client: the key whose answer is awaited (empty: none), the request count.
static mut KEY: Vec<u8> = Vec::new();
static mut BACK_HOVER: bool = false;
static mut ASKS: u32 = 0;
const AUTO: u32 = 9;

/// Opens the pool of the national team `team`.
#[allow(static_mut_refs)]
pub unsafe fn open(team: usize) {
    (OPEN, TEAM, FILTER, IN_SQUAD, PAGE, SORT) = (true, team, 0, 0, 0, (5, true));
    MESSAGE.clear();
    if remote::CLIENT {
        MEN.clear();
        ask(&[]);
    } else {
        refresh();
    }
}

#[allow(static_mut_refs)]
unsafe fn refresh() {
    MEN = gather(TEAM);
    HAS_U21 = u21_side(TEAM) != 0;
}

/// Client: the list asked again, with changes to make first.
#[allow(static_mut_refs)]
unsafe fn ask(changes: &[(usize, u32)]) {
    ASKS += 1;
    let mut args = vec![TEAM as u32, ASKS];
    for &(s, c) in changes {
        args.extend([s as u32, c]);
    }
    KEY = key(b'n', &args);
}

/// Host: a client's key 'n' (team, number, changes), while its channel is served (the game's
/// calls take the served channel's manager): flags (1 an under-21 side), the message, then the
/// pool, each man: staff u32, group, age, caps, goals, score, squad (u8 each), then name,
/// positions and club (u8 length, Latin-1).
pub unsafe fn remote(args: &[usize]) -> Vec<u8> {
    let team = args.first().copied().unwrap_or(0);
    if !readable(team, 0x5b) {
        return Vec::new();
    }
    let mut message = Vec::new();
    for pair in args.get(2..).unwrap_or(&[]).chunks_exact(2).take(20) {
        message = if pair[0] == 0 && pair[1] == AUTO as usize {
            auto_pick(team)
        } else if valid_staff(pair[0]) && pair[1] <= 3 {
            set_squad(team, pair[0], pair[1] as u8).err().unwrap_or_default()
        } else {
            message
        };
    }
    let mut out = vec![(u21_side(team) != 0) as u8, message.len().min(255) as u8];
    out.extend(&message[..message.len().min(255)]);
    for m in gather(team) {
        out.extend((m.staff as u32).to_le_bytes());
        out.extend([m.group as u8, m.age.clamp(0, 255) as u8, m.caps.clamp(0, 255) as u8, m.goals.clamp(0, 255) as u8, m.score.clamp(0, 100) as u8, m.squad]);
        for t in [&m.name, &m.positions, &m.club] {
            out.push(t.len().min(255) as u8);
            out.extend(&t[..t.len().min(255)]);
        }
    }
    out
}

/// Client: the host's answer read back (an under-21 side, the message, the men).
fn parse(v: &[u8]) -> (bool, Vec<u8>, Vec<Man>) {
    let (Some(&flags), Some(&n)) = (v.first(), v.get(1)) else { return (true, Vec::new(), Vec::new()) };
    let message = v.get(2..2 + n as usize).unwrap_or(&[]).to_vec();
    let (mut men, mut at) = (Vec::new(), 2 + n as usize);
    while at + 10 <= v.len() {
        let staff = u32::from_le_bytes(v[at..at + 4].try_into().unwrap()) as usize;
        let b = &v[at + 4..at + 10];
        at += 10;
        let mut texts = Vec::new();
        for _ in 0..3 {
            let Some(&n) = v.get(at) else { return (flags & 1 != 0, message, men) };
            let Some(t) = v.get(at + 1..at + 1 + n as usize) else { return (flags & 1 != 0, message, men) };
            texts.push(t.to_vec());
            at += 1 + n as usize;
        }
        let club = texts.pop().unwrap();
        let positions = texts.pop().unwrap();
        let name = texts.pop().unwrap();
        men.push(Man { staff, name, positions, group: b[0] as usize, age: b[1] as i32, club, caps: b[2] as i32, goals: b[3] as i32, score: b[4] as i32, squad: b[5] });
    }
    (flags & 1 != 0, message, men)
}

#[cfg(test)]
#[test]
fn pool_bytes() {
    let mut v = vec![1, 2];
    v.extend(b"ok");
    v.extend(0x1234u32.to_le_bytes());
    v.extend([2, 27, 40, 3, 81, 3, 3]);
    v.extend(b"Bos");
    v.extend([2]);
    v.extend(b"DC");
    v.extend([4]);
    v.extend(b"Ajax");
    let (u21, message, men) = parse(&v);
    assert_eq!((u21, &message[..], men.len(), men[0].staff, men[0].age, men[0].score, men[0].squad, &men[0].club[..]), (true, &b"ok"[..], 1, 0x1234, 27, 81, 3, &b"Ajax"[..]));
}

/// Client: the host's answer, when it came, taken in. True: something new to draw.
#[allow(static_mut_refs)]
unsafe fn take_answer() -> bool {
    if !remote::CLIENT || KEY.is_empty() {
        return false;
    }
    let Some(v) = ask_host(&KEY) else { return false };
    KEY.clear();
    let message;
    (HAS_U21, message, MEN) = parse(&v);
    if !message.is_empty() {
        MESSAGE = message;
    }
    true
}

unsafe fn nation_of(team: usize) -> usize {
    rd::<usize>(team + 0x53)
}

unsafe fn u21_side(team: usize) -> usize {
    let nation = nation_of(team);
    if readable(nation, 55) { game::<extern "C" fn(usize) -> usize>(U21_SIDE)(nation) } else { 0 }
}

/// The squad a player is in for the team's nation (0 none, 1 A, 2 B, 3 under-21), as the call-up
/// dialog reads it (0x778fd0): his national side (+0x24), the under-21 side or squad bit 4 (A)
/// of +0x5e, else B.
unsafe fn squad_of(team: usize, staff: usize) -> u8 {
    let side = rd::<usize>(staff + 0x24);
    let nation = nation_of(team);
    if side == 0 || !readable(nation, 55) {
        return 0;
    }
    if side == u21_side(team) {
        3
    } else if side == game::<extern "C" fn(usize) -> usize>(SENIOR_SIDE)(nation) {
        if rd::<u8>(staff + 0x5e) & 4 != 0 { 1 } else { 2 }
    } else {
        0
    }
}

/// Puts a player in squad `to` (0 out of every squad), as the profile's call-up does; Err: the
/// game's reason why not.
unsafe fn set_squad(team: usize, staff: usize, to: u8) -> Result<(), Vec<u8>> {
    let now = squad_of(team, staff);
    if now == to {
        return Ok(());
    }
    let nation = nation_of(team);
    if !readable(nation, 55) || to > 3 {
        return Err(b"No nation".to_vec());
    }
    let mut reason = [0u8; 2000];
    let can = game::<extern "stdcall" fn(usize, i32, usize, i32, *mut u8, i32) -> i32>(CAN_CHANGE);
    let said = |r: &[u8; 2000]| {
        let t = r.split(|&c| c == 0).next().unwrap_or(&[]).to_vec();
        if t.is_empty() { b"The squad cannot change now".to_vec() } else { t }
    };
    if now != 0 && can(nation, now as i32 - 1, staff, 0, reason.as_mut_ptr(), 2000) == 0 {
        return Err(said(&reason));
    }
    if to != 0 && can(nation, to as i32 - 1, staff, 1, reason.as_mut_ptr(), 2000) == 0 {
        return Err(said(&reason));
    }
    if now != 0 {
        game::<extern "stdcall" fn(usize, i32, usize)>(DROP)(nation, now as i32 - 1, staff);
    }
    if to != 0 {
        game::<extern "stdcall" fn(usize, i32, usize)>(CALL_UP)(nation, to as i32 - 1, staff);
    }
    log(&format!("national pool: {} from {now} to {to}", latin1(&staff_name(staff))));
    Ok(())
}

/// The assistant picks the A squad, then the under-21s (21 or younger), then B from the rest,
/// each for the human's tactic; those not picked leave the squad. The note for the screen.
unsafe fn auto_pick(team: usize) -> Vec<u8> {
    let men = gather(team);
    let mut used: Vec<usize> = Vec::new();
    let mut counts = Vec::new();
    let mut refused: Vec<Vec<u8>> = Vec::new();
    let u21 = u21_side(team) != 0;
    for code in [1u8, 3, 2] {
        if code == 3 && !u21 {
            continue;
        }
        let pool: Vec<usize> = men.iter().filter(|m| !used.contains(&m.staff) && (code != 3 || m.age <= 21)).map(|m| m.staff).collect();
        let pick = assistant::national_squad(team, &pool, SQUAD_SIZE);
        if pick.is_empty() {
            return b"The assistant could not read your tactic.".to_vec();
        }
        // out first (room in the squad), then in
        for m in &men {
            if squad_of(team, m.staff) == code && !pick.contains(&m.staff) {
                if let Err(r) = set_squad(team, m.staff, 0) {
                    refused.push(r);
                }
            }
        }
        let mut n = 0;
        for &s in &pick {
            match set_squad(team, s, code) {
                Ok(()) => n += 1,
                Err(r) => refused.push(r),
            }
        }
        used.extend(&pick);
        counts.push(format!("{} {n}", SQUADS[code as usize - 1]));
    }
    let mut note = format!("Assistant: {}.", counts.join(", "));
    if let Some(r) = refused.first() {
        note += &format!(" {} not changed: {}", refused.len(), latin1(r));
    }
    to_latin1(&note)
}

/// The country's players, best first in each group.
unsafe fn gather(team: usize) -> Vec<Man> {
    let nation = nation_of(team);
    if !readable(nation, 55) {
        return Vec::new();
    }
    // (by the nation's name: a team's nation record and a player's need not be one object)
    let target = game_text(nation + 4, 51);
    let judge = assistant::assistant_of(team).unwrap_or(0);
    // (the stand-in judge of a national team reads perfectly, as its pick and report)
    let _perfect = scout::perfect_if(true);
    let (base, count) = (rd::<usize>(STAFF_TABLE), rd::<i32>(STAFF_COUNT));
    let (day, year) = (rd::<i16>(0xae2c90) as i32, rd::<i16>(0xae2c92) as i32);
    let mut known: Vec<(usize, bool)> = Vec::new();
    let mut groups: [Vec<Man>; 4] = Default::default();
    for k in 0..count.max(0) as usize {
        let s = base + k * 0x6e;
        let n = rd::<usize>(s + 0x1a);
        let ours = match known.iter().find(|x| x.0 == n) {
            Some(x) => x.1,
            None => {
                let ours = n != 0 && readable(n, 55) && game_text(n + 4, 51) == target;
                known.push((n, ours));
                ours
            }
        };
        let player = ((s + 0x61) as *const usize).read_unaligned();
        if !ours || !readable(player, 70) {
            continue;
        }
        let positions = positions_text(s);
        let group = match assistant::line_rank_of(&positions) {
            0 => 0,
            1 | 2 => 1,
            3..=5 => 2,
            _ => 3,
        };
        let score = if judge != 0 { scout::seen_score(s, judge, None).unwrap_or(0.0) } else { 0.0 };
        let club = rd::<usize>(s + 0x39);
        // (year 1900: only the year is known, at +0x18, as coach.rs; read as born 1900 he was 126
        // and never in the U21, review 2026-12-16)
        let born = rd::<i16>(s + 0x12) as i32;
        let (born, born_day) = if born == 1900 { (rd::<u16>(s + 0x18) as i32, 0) } else { (born, rd::<i16>(s + 0x10) as i32) };
        let age = if (1901..2200).contains(&born) { year - born - (day < born_day) as i32 } else { 0 };
        groups[group].push(Man {
            staff: s,
            name: staff_name(s),
            positions,
            group,
            age,
            club: if club != 0 && readable(club, 0x40) { game_text(club + 4, 51) } else { b"Free agent".to_vec() },
            caps: rd::<u8>(s + 0x22) as i32,
            goals: rd::<u8>(s + 0x23) as i32,
            score: score.clamp(0.0, 100.0).round() as i32,
            squad: squad_of(team, s),
        });
    }
    let mut out = Vec::new();
    for mut g in groups {
        g.sort_by_key(|m| -m.score);
        // (squad members always in, past the group's cut)
        out.extend(g.into_iter().enumerate().filter(|(k, m)| *k < PER_GROUP || m.squad != 0).map(|(_, m)| m));
    }
    out
}

/// The pool of a national team for the dashboard export: (name, positions, age, club, caps,
/// goals, the assistant's score 0..100, in a squad), best first in each position group.
pub(crate) unsafe fn pool_rows(team: usize) -> Vec<(Vec<u8>, Vec<u8>, i32, Vec<u8>, i32, i32, i32, bool)> {
    gather(team).into_iter().map(|m| (m.name, m.positions, m.age, m.club, m.caps, m.goals, m.score, m.squad != 0)).collect()
}

/// The order of the rows by a column (0 name, 1 position, 2 age, 3 club, 4 caps, 5 rating, 6 squad).
fn sort_men(men: &mut [Man], (col, desc): (usize, bool)) {
    men.sort_by(|a, b| {
        let o = match col {
            0 => a.name.cmp(&b.name),
            1 => a.group.cmp(&b.group).then(a.positions.cmp(&b.positions)),
            2 => a.age.cmp(&b.age),
            3 => a.club.cmp(&b.club),
            4 => (a.caps, a.goals).cmp(&(b.caps, b.goals)),
            6 => (a.squad == 0, a.squad).cmp(&(b.squad == 0, b.squad)).reverse(),
            _ => a.score.cmp(&b.score),
        };
        if desc { o.reverse() } else { o }.then(b.score.cmp(&a.score))
    });
}

#[test]
fn sorted_by_a_column() {
    let man = |name: &[u8], age: i32, score: i32, squad: u8| Man { staff: 0, name: name.to_vec(), positions: Vec::new(), group: 0, age, club: Vec::new(), caps: 0, goals: 0, score, squad };
    let mut v = vec![man(b"B", 30, 70, 0), man(b"A", 20, 80, 2), man(b"C", 25, 60, 1)];
    sort_men(&mut v, (2, false));
    assert_eq!(v.iter().map(|m| m.age).collect::<Vec<_>>(), [20, 25, 30]);
    sort_men(&mut v, (5, true));
    assert_eq!(v.iter().map(|m| m.score).collect::<Vec<_>>(), [80, 70, 60]);
    sort_men(&mut v, (6, true));
    assert_eq!(v.iter().map(|m| m.squad).collect::<Vec<_>>(), [1, 2, 0]);
}

/// The rows the filters leave, in the chosen order.
#[allow(static_mut_refs)]
unsafe fn shown() -> Vec<Man> {
    let mut v: Vec<Man> = MEN.iter().filter(|m| (FILTER == 0 || m.group + 1 == FILTER) && match IN_SQUAD { 1 => m.squad != 0, 2 => m.squad == 0, _ => true }).cloned().collect();
    sort_men(&mut v, SORT);
    v
}

/// A box clicked: the man to that squad, or out of it when he is in it.
#[allow(static_mut_refs)]
unsafe fn click_squad(staff: usize, code: u8) {
    let Some(man) = MEN.iter_mut().find(|m| m.staff == staff) else { return };
    let to = if man.squad == code { 0 } else { code };
    if remote::CLIENT {
        man.squad = to; // (shown at once; the host's list follows)
        return ask(&[(staff, to as u32)]);
    }
    MESSAGE = match set_squad(TEAM, staff, to) {
        Ok(()) => Vec::new(),
        Err(r) => [&staff_name(staff)[..], b": ", &r].concat(),
    };
    refresh();
}

/// The pool over the whole screen (the flip pass).
#[allow(static_mut_refs)]
pub unsafe fn draw() {
    if !OPEN {
        return;
    }
    take_answer();
    SPOTS.clear();
    let (sw, sh) = screen();
    // (the game's content area: the menu bar at the left stays the game's and works, a click on it
    // closes the pool; user 2026-11-07, "more part of the game")
    let left = bar_end(sw);
    fill(left, 0, sw - 1, sh - 1, BACKGROUND);
    let my = (sh / 60).max(8); // the margin above and below
    let m = left + my; // the left edge of everything
    let (f1, f2, f3, f5) = (0xffff0001u32, 0xffff0002u32, 0xffff0003u32, 0xffff0005u32);
    let (white, muted) = ([0xf4, 0xf6, 0xf8], [0x8a, 0x94, 0xa4]);
    let line = (sh / 36).max(16);
    // a title band as the game's screens have one: the crest at the left, the title centred, a gold
    // line under it
    let band = (sh / 10).max(56);
    fill(m, my, sw - my, my + band, AREA);
    fill(m, my + band - 3, sw - my, my + band, GOLD);
    let crest = band - 14;
    if readable(TEAM, 0x40) {
        draw_crest(&game_text(TEAM + 4, 51), m + 12, my + 6, crest);
        text_at((m + sw - my) / 2, my + 4, my + band * 55 / 100, f5, white, &[game_text(TEAM + 4, 51).as_slice(), b" - National Pool"].concat(), 1);
    }
    let sub: &[u8] = if MESSAGE.is_empty() {
        if small_screen() { b"A / B / U21: call up or drop" } else { b"Every player of the country, rated by your assistant - A / B / U21 calls him up or drops him" }
    } else {
        &MESSAGE
    };
    text_at((m + sw - my) / 2, my + band * 55 / 100, my + band - 6, f2, if MESSAGE.is_empty() { muted } else { GOLD }, &clip_text(f2, sub, sw - my - m - crest - 40), 1);
    // the filters, the squad counts, the pages, the assistant
    let mut x = m;
    let top = my + band + 12;
    let tab = |x: i32, w: i32, label: &[u8], on: bool, spot: Spot| {
        let r = (x, top, x + w, top + line + 6);
        fill(r.0, r.1, r.2, r.3, if on { [0x3a, 0x5a, 0x86] } else { [0x24, 0x28, 0x30] });
        text_at((r.0 + r.2) / 2, r.1, r.3, f2, if on { GOLD } else { white }, &clip_text(f2, label, w - 6), 1);
        SPOTS.push((r, spot));
    };
    let unit = (sw - m) / 26; // (64 px at 1680)
    for (k, label) in ["All", "GK", "DEF", "MID", "ATT"].iter().enumerate() {
        tab(x, unit, label.as_bytes(), FILTER == k, Spot::Filter(k));
        x += unit + 6;
    }
    let squad_word: &[u8] = match IN_SQUAD { 1 => b"In a squad", 2 => b"Not in a squad", _ => b"All players" };
    tab(x + 6, unit * 2 + 10, squad_word, IN_SQUAD != 0, Spot::InSquad);
    x += unit * 2 + 22;
    let count = |c: u8| MEN.iter().filter(|m| m.squad == c).count();
    let counts = if HAS_U21 { format!("A {}  B {}  U21 {}", count(1), count(2), count(3)) } else { format!("A {}  B {}", count(1), count(2)) };
    let rows = shown();
    let per = ((sh - top - line * 4 - 2 * my - sh / 20) / (line + 4)).max(5) as usize;
    let pages = rows.len().div_ceil(per).max(1);
    PAGE = PAGE.min(pages - 1);
    let rx = sw - my;
    let auto_w = unit * 3 + 10;
    tab(rx - auto_w, auto_w, if small_screen() { b"Assistant picks" } else { b"Assistant picks squads" }, false, Spot::Auto);
    let nx = rx - auto_w - 12 - unit;
    tab(nx, unit, b">", false, Spot::Next);
    text_at(nx - 10, top, top + line + 6, f2, muted, format!("{} / {}", PAGE + 1, pages).as_bytes(), 2);
    let px = nx - unit * 2 - 10;
    tab(px, unit, b"<", false, Spot::Prev);
    text_at(x, top, top + line + 6, f2, GOLD, &clip_text(f2, counts.as_bytes(), px - x - 10), 0);
    // the list: three squad boxes, then the columns (a header click sorts; again turns it round)
    let ly = top + line + 18;
    let w = sw - my - m;
    let bw = line * 3 / 2;
    let boxes = if HAS_U21 { 3 } else { 2 };
    let x0 = m + 6 + boxes * (bw + 4) + 10;
    let cols = [x0, x0 + (w - x0 + m) * 28 / 100, x0 + (w - x0 + m) * 40 / 100, x0 + (w - x0 + m) * 47 / 100, x0 + (w - x0 + m) * 75 / 100, x0 + (w - x0 + m) * 88 / 100];
    let header = |label: &[u8], x: i32, x2: i32, col: usize| {
        let on = SORT.0 == col;
        let arrow: &[u8] = if !on { b"" } else if SORT.1 { b" v" } else { b" ^" };
        text_at(x, ly, ly + line, f1, if on { GOLD } else { muted }, &[label, arrow].concat(), 0);
        SPOTS.push(((x, ly, x2, ly + line), Spot::Sort(col)));
    };
    header(b"Squad", m + 6, x0 - 6, 6);
    for (k, label) in ["Name", "Position", "Age", "Club", "Caps / goals", "Rating"].iter().enumerate() {
        header(label.as_bytes(), cols[k], if k + 1 < cols.len() { cols[k + 1] - 6 } else { sw - my }, if k == 5 { 5 } else { k });
    }
    let mut y = ly + line + 2;
    let colour = [[0x3e, 0xa8, 0x6a], [0x3a, 0x7a, 0xc0], [0x9a, 0x6a, 0xc8]];
    for man in rows.iter().skip(PAGE * per).take(per) {
        fill(m, y, sw - my, y + line + 2, [0x1e, 0x21, 0x26]);
        for k in 0..boxes as usize {
            let bx = m + 6 + k as i32 * (bw + 4);
            let b = (bx, y + 2, bx + bw, y + line);
            let on = man.squad == k as u8 + 1;
            fill(b.0, b.1, b.2, b.3, if on { colour[k] } else { [0x2c, 0x32, 0x3c] });
            text_at((b.0 + b.2) / 2, b.1, b.3, f1, if on { white } else { muted }, SQUADS[k].as_bytes(), 1);
            SPOTS.push((b, Spot::Squad(man.staff, k as u8 + 1)));
        }
        text_at(cols[0], y, y + line, f3, white, &clip_text(f3, &man.name, cols[1] - cols[0] - 10), 0);
        text_at(cols[1], y, y + line, f2, GOLD, &clip_text(f2, &man.positions, cols[2] - cols[1] - 6), 0);
        text_at(cols[2], y, y + line, f2, white, man.age.to_string().as_bytes(), 0);
        text_at(cols[3], y, y + line, f2, white, &clip_text(f2, &man.club, cols[4] - cols[3] - 10), 0);
        text_at(cols[4], y, y + line, f2, white, format!("{} / {}", man.caps, man.goals).as_bytes(), 0);
        let c = if man.score >= 75 { [0x4c, 0xc0, 0x7a] } else if man.score >= 60 { GOLD } else { [0xe0, 0x88, 0x58] };
        text_at(cols[5], y, y + line, f3, c, format!("{}%", man.score).as_bytes(), 0);
        y += line + 4;
    }
    if rows.is_empty() {
        let waiting = remote::CLIENT && !KEY.is_empty();
        text_at((m + sw) / 2, ly + line * 3, ly + line * 4, f3, muted, if waiting { b"Asking the host...".as_slice() } else { b"No player of the country found" }, 1);
    }
    // Back: the full width at the bottom, as the game's screens have it
    // (user 2026-11-13 polish: at 1680 rounded, a 20 px margin; the click rect is this one)
    let edge = if small_screen() { my } else { 20 };
    let back = (if small_screen() { m } else { m.max(20) }, sh - edge - sh / 18, sw - edge, sh - edge);
    let bc = if !small_screen() && BACK_HOVER { [0x3a, 0x5a, 0x86] } else { [0x2c, 0x46, 0x6a] };
    if small_screen() {
        fill(back.0, back.1, back.2, back.3, bc);
    } else {
        rounded(back.0, back.1, back.2, back.3, bc, 6);
    }
    text_at((back.0 + back.2) / 2, back.1, back.3, f3, WHITE, b"Back", 1);
    SPOTS.push((back, Spot::Back));
}

/// The mouse while the pool is open: it takes every click. Some(redraw).
#[allow(static_mut_refs)]
pub unsafe fn input(mx: i32, my: i32, released: bool) -> Option<bool> {
    if !OPEN {
        return None;
    }
    // (the menu bar stays the game's: a click there closes the pool and goes on to the game)
    if mx < bar_end(screen().0) {
        if released {
            OPEN = false;
            MEN.clear();
        }
        return None;
    }
    *(LEFT_CLICK as *mut u32) = 0;
    *(assistant::RIGHT_CLICK as *mut u32) = 0;
    // (a client's list on its way: drawn again when something came)
    let came = remote::CLIENT && !KEY.is_empty() && (std::mem::take(&mut remote::ARRIVED) | remote::hold_over());
    // (Back lights up under the mouse, at 1680 only)
    let over_back = !small_screen() && SPOTS.iter().any(|s| matches!(s.1, Spot::Back) && (s.0 .0..=s.0 .2).contains(&mx) && (s.0 .1..=s.0 .3).contains(&my));
    let hover_changed = std::mem::replace(&mut BACK_HOVER, over_back) != over_back;
    if !released {
        return Some(came || hover_changed);
    }
    let Some(&(_, spot)) = SPOTS.iter().find(|s| (s.0 .0..=s.0 .2).contains(&mx) && (s.0 .1..=s.0 .3).contains(&my)) else { return Some(false) };
    match spot {
        Spot::Back => {
            OPEN = false;
            MEN.clear();
        }
        Spot::Filter(k) => (FILTER, PAGE) = (k, 0),
        Spot::InSquad => (IN_SQUAD, PAGE) = ((IN_SQUAD + 1) % 3, 0),
        Spot::Prev => PAGE = PAGE.saturating_sub(1),
        Spot::Next => PAGE += 1,
        // (a new column starts the natural way: names and clubs A..Z, numbers high first)
        Spot::Sort(c) => SORT = if SORT.0 == c { (c, !SORT.1) } else { (c, !matches!(c, 0 | 1 | 3)) },
        Spot::Auto => {
            if remote::CLIENT {
                MESSAGE = b"Asking the assistant...".to_vec();
                ask(&[(0, AUTO)]);
            } else {
                MESSAGE = auto_pick(TEAM);
                refresh();
            }
        }
        Spot::Squad(staff, code) => click_squad(staff, code),
    }
    Some(true)
}
