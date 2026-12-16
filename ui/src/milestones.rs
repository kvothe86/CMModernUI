//! Birthdays and club milestones of the human clubs' players as news items (switch `milestones`,
//! night 15). Milestones: league games (50, 100 .. 300) and league goals (25, 50 .. 150) for the
//! club, summed over his career table (the game's own 0x7c3e40, as its 0x7c3a40 "games for a club"
//! does; the league is the second of the six running records, the first byte its games, the
//! third its goals).
#[allow(unused_imports)]
use crate::*;

const TODAY: usize = 0xae2c90; // Date: i16 day of the year (0-based), i16 year
const PLAYER_STATS: usize = 0xb74350; // the player stats manager
const CAREER: usize = 0x7c3e40; // thiscall(manager, Staff*, int* lines) -> table of lines of 43 bytes (malloc), 6 a season and club
const FREE: usize = 0x9452ca; // cdecl(pointer)
const GAMES: [i32; 6] = [50, 100, 150, 200, 250, 300];
const GOALS: [i32; 5] = [25, 50, 75, 100, 150];

/// The file name in use, the day last done (year x 366 + day), the birthdays posted (staff id,
/// year), the milestones seen: (kind 0 games / 1 goals, staff id, club id, highest step handled).
static mut FILE: String = String::new();
static mut LAST: i32 = -1;
static mut DONE: Vec<(i32, i32)> = Vec::new();
static mut STEPS: Vec<(u8, i32, i32, i32)> = Vec::new();

#[allow(static_mut_refs)]
unsafe fn load() {
    let Some(game) = challenge::game_number() else { return };
    let file = crate::tidy::path("cmui_milestones", game, "txt");
    if file == FILE {
        return;
    }
    DONE.clear();
    STEPS.clear();
    LAST = -1;
    for l in std::fs::read_to_string(&file).unwrap_or_default().lines() {
        let f: Vec<&str> = l.split('\t').collect();
        let n = |k: usize| f.get(k).and_then(|v| v.parse::<i32>().ok());
        match f.first().copied() {
            Some("birthday") => {
                if let (Some(id), Some(year)) = (n(1), n(2)) {
                    DONE.push((id, year));
                }
            }
            Some(k @ ("games" | "goals")) => {
                if let (Some(id), Some(club), Some(step)) = (n(1), n(2), n(3)) {
                    STEPS.push(((k == "goals") as u8, id, club, step));
                }
            }
            _ => {}
        }
    }
    FILE = file;
}

#[allow(static_mut_refs)]
unsafe fn save() {
    let mut out: String = DONE.iter().map(|(id, year)| format!("birthday\t{id}\t{year}\n")).collect();
    for (kind, id, club, step) in &STEPS {
        out += &format!("{}\t{id}\t{club}\t{step}\n", if *kind == 0 { "games" } else { "goals" });
    }
    let _ = std::fs::write(&FILE, out);
}

/// (day of the month, month 0..11) of a 0-based day of the year.
fn date_of(day: i32, year: i32) -> (i32, usize) {
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let mut left = day.max(0);
    for (m, len) in [31, 28 + leap as i32, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31].into_iter().enumerate() {
        if left < len {
            return (left + 1, m);
        }
        left -= len;
    }
    (31, 11)
}

/// His league games and goals for a club over the years, from the game's own career table.
/// None when it can't be read.
unsafe fn league_for(s: usize, club_id: i32) -> Option<(i32, i32)> {
    let stats = rd::<usize>(PLAYER_STATS);
    if !readable(stats, 4) || !readable(rd::<usize>(s + 0x61), 70) {
        return None;
    }
    let mut lines = 0i32;
    let table = game::<extern "thiscall" fn(usize, usize, *mut i32) -> usize>(CAREER)(stats, s, &mut lines);
    if table == 0 {
        return None;
    }
    let mut out = None;
    if (0..=6000).contains(&lines) && readable(table, lines as usize * 43) {
        let (mut games, mut goals) = (0, 0);
        // (each season and club: six lines, the second is the league)
        for g in 0..lines as usize / 6 {
            let l = table + (g * 6 + 1) * 43;
            if rd::<i32>(l + 2) == club_id {
                games += rd::<u8>(l + 6) as i32;
                goals += rd::<u8>(l + 8) as i32;
            }
        }
        out = Some((games, goals));
    }
    game::<extern "cdecl" fn(usize)>(FREE)(table);
    out
}

/// The daily tick (host): once a game day, the birthdays and the club milestones of every human
/// club's players, at most three items a day. A 29 February birthday is kept on the 28th in the
/// years without one. A milestone seen for the first time (a new game, a loaded old save, a new
/// signing) is only remembered, never posted.
#[allow(static_mut_refs)]
pub unsafe fn tick(year: i32, _month: i32) {
    load();
    if FILE.is_empty() {
        return;
    }
    let day = rd::<i16>(TODAY) as i32;
    let key = year * 366 + day;
    if key == LAST {
        return;
    }
    LAST = key;
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let (td, tm) = date_of(day, year);
    let (mut posted, mut changed) = (0, false);
    for (staff, _) in challenge::human_list() {
        let club = rd::<usize>(staff + 0x39);
        if !readable(club, 0x5b) {
            continue;
        }
        let (club_id, club_name) = (rd::<i32>(club), latin1(&game_text(club + 4, 51)).to_string());
        for s in challenge::squad_of(club) {
            if !readable(s, 0x6e) || !readable(rd::<usize>(s + 0x61), 70) {
                continue;
            }
            let id = rd::<i32>(s);
            let name = latin1(&staff_name(s)).replace(['=', ';', '\t'], " ");
            if name.trim().is_empty() {
                continue;
            }
            // the birthday
            let (bd, bm, by) = day_month(s + 0x10);
            // (1900: only the year is known, no day to keep)
            let today = bm == tm && bd == td || (bm, bd) == (1, 29) && !leap && (tm, td) == (1, 28);
            if posted < 3 && today && by != 1900 && (1850..year).contains(&by) && !DONE.contains(&(id, year)) {
                let age = year - by;
                // (years at the club: the day he joined, staff +0x3e, when it makes sense)
                let (jd, jy) = (rd::<i16>(s + 0x3e) as i32, rd::<i16>(s + 0x40) as i32);
                let years = year - jy - (day < jd) as i32;
                let years = if (1..=age).contains(&years) && jy > 1900 { years } else { 0 };
                let at = if years >= 2 { format!(" He has been with {club_name} for {years} years.") } else { String::new() };
                let body = match (id as u32).wrapping_add(year as u32) % 3 {
                    0 => format!("{name} turns {age} today.{at}\n\nThe squad has promised to go easy on him in training."),
                    1 => format!("Many happy returns to {name}, who celebrates his {} birthday.{at}\n\nThe dressing room is already planning the cake.", ordinal(age)),
                    _ => format!("It is {name}'s birthday: he is {age} today.{at}\n\nA good day for a goal, the lads say."),
                };
                let head: String = format!("Happy birthday, {name}").chars().take(60).collect();
                staff::post(staff, club, &head, body, None, &[(name.clone(), id)]);
                DONE.push((id, year));
                posted += 1;
                changed = true;
                log(&format!("milestones: birthday {name} ({id}) {age} at {club_name}"));
            }
            // the milestones
            let Some((games, goals)) = league_for(s, club_id) else { continue };
            for (kind, value, steps) in [(0u8, games, GAMES.as_slice()), (1, goals, GOALS.as_slice())] {
                let step = steps.iter().copied().filter(|&t| t <= value).max().unwrap_or(0);
                let Some(seen) = STEPS.iter_mut().find(|e| (e.0, e.1, e.2) == (kind, id, club_id)) else {
                    STEPS.push((kind, id, club_id, step));
                    changed = true;
                    continue;
                };
                if step <= seen.3 || posted >= 3 {
                    continue;
                }
                seen.3 = step;
                changed = true;
                posted += 1;
                let (what, short) = if kind == 0 { ("games", "league games") } else { ("goals", "league goals") };
                let head: String = format!("{name}: {step} {what} for {club_name}").chars().take(60).collect();
                let body = match (id as u32).wrapping_add(step as u32) % 3 {
                    0 => format!("{name} has now played {step} {short} for {club_name}.\n\nA milestone the club is happy to mark."),
                    1 => format!("A landmark day for {name}: {step} {short} for {club_name}, and counting.\n\nThe supporters will be pleased to see him keep going."),
                    _ => format!("{name} reaches {step} {short} for {club_name}.\n\nNot bad for a man who still has plenty to give."),
                };
                let body = if kind == 1 { body.replace("played", "scored").replace("reaches", "now has").replace("keep going", "keep scoring") } else { body };
                staff::post(staff, club, &head, body, None, &[(name.clone(), id)]);
                log(&format!("milestones: {step} {short} {name} ({id}) at {club_name}"));
            }
        }
    }
    if changed {
        save();
    }
}

fn ordinal(n: i32) -> String {
    let suffix = match (n % 10, n % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{n}{suffix}")
}
