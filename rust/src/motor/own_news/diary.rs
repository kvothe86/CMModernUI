// What is written down by month in `cmui_diary_<game>.tsv` next to the host's exe: each human club's balance (`B` lines:
// club index, year, month, balance), its players' attributes (`A`: staff id, year, month, the 31), the chief scout's
// assignment (`S`: club index, year, month, line, scout, three players); and the daily round of all who write news.
use super::super::{sponsor, stadium_page};
use super::*;

static mut FILE: String = String::new();
/// The lines that no part reads, kept as they are.
static mut OTHERS: Vec<String> = Vec::new();
static mut BALANCES: Vec<(usize, i32, i32, i64)> = Vec::new();
/// The human clubs' players' 31 attributes by month (the growth graph): staff id, year, month.
pub(super) static mut ATTRS: Vec<(i32, i32, i32, [u8; 31])> = Vec::new();
/// The scouts' monthly assignments: club seed, year, month, the line looked for, the scout's id,
/// the three players' staff ids (`S` lines).
static mut SCOUTED: Vec<(usize, i32, i32, usize, i32, Vec<i32>)> = Vec::new();

/// The month's assignment of a club's chief scout: the line where
/// the club's best player is weakest (`KEY_ATTRIBUTES`), and three players for it who look better
/// through the scout's eye (`scout::seen_score`), 17 to 31, worth no more than the transfer funds
/// and a quarter (or the squad's average value without funds), at no human club, not suggested in
/// the three months before. The scout: of the club's seven (+0x1b3), the best judge.
unsafe fn assign(club: usize, seed: usize, year: i32, month: i32) -> Option<(usize, i32, Vec<i32>)> {
    let scout = (0..7).map(|k| rd::<usize>(club + 0x1b3 + 4 * k)).filter(|&s| readable(s, 0x6e)).filter_map(|s| scout::margin(s).map(|m| (m, s))).min_by(|a, b| a.0.total_cmp(&b.0))?.1;
    let judge = Judge::new(scout, false)?;
    let squad: Vec<usize> = challenge::squad_of(club).into_iter().filter(|&s| readable(rd::<usize>(s + 0x61), 70) && plays_for(s, club)).collect();
    // the club's best at each line, as the scout sees him
    let best = |line: usize| squad.iter().filter(|&&s| key_line(rd::<usize>(s + 0x61)) == line).filter_map(|&s| scout::seen_by(&judge, s)).fold(0.0f64, f64::max);
    let line = (0..KEY_ATTRIBUTES.len()).min_by(|&a, &b| best(a).total_cmp(&best(b)))?;
    let bar = best(line);
    let funds = finreport::figures(club).map_or(0, |f| f.1);
    let values: Vec<i64> = squad.iter().map(|&s| ((s + 0x52) as *const i32).read_unaligned() as i64).collect();
    let limit = (funds * 5 / 4).max(values.iter().sum::<i64>() / values.len().max(1) as i64);
    let before: Vec<i32> = SCOUTED.iter().filter(|a| a.0 == seed && (a.1 * 12 + a.2) >= year * 12 + month - 3).flat_map(|a| a.5.clone()).collect();
    let humans: Vec<usize> = challenge::human_list().iter().map(|h| rd::<usize>(h.0 + 0x39)).collect();
    let (base, count) = (rd::<usize>(STAFF_TABLE), rd::<i32>(STAFF_COUNT).max(0) as usize);
    let (day, today_year) = (rd::<i16>(TODAY) as i32, rd::<i16>(TODAY + 2) as i32);
    // (every player of the game, on all cores)
    let look = |k: usize| unsafe {
        let s = base + k * 0x6e;
        let player = rd::<usize>(s + 0x61);
        if player == 0 || key_line(player) != line {
            return None;
        }
        let (here, value) = (rd::<usize>(s + 0x39), rd::<i32>(s + 0x52) as i64);
        if here == club || humans.contains(&here) || before.contains(&rd::<i32>(s)) || value > limit || !(17..=31).contains(&age_of(s, day, today_year)) {
            return None;
        }
        scout::seen_by(&judge, s).filter(|&v| v > bar).map(|seen| (seen, rd::<i32>(s)))
    };
    let part = count.div_ceil(std::thread::available_parallelism().map_or(1, |n| n.get())).max(1);
    let mut found: Vec<(f64, i32)> = std::thread::scope(|t| {
        let parts: Vec<_> = (0..count).step_by(part).map(|from| t.spawn(move || (from..(from + part).min(count)).filter_map(look).collect::<Vec<_>>())).collect();
        parts.into_iter().flat_map(|p| p.join().unwrap_or_default()).collect()
    });
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    Some((line, rd::<i32>(scout), found.into_iter().take(3).map(|f| f.1).collect()))
}

/// A club's assignments, newest first: (year, month, line, scout id, staff ids).
pub(super) unsafe fn scouted(seed: usize) -> Vec<(i32, i32, usize, i32, Vec<i32>)> {
    let mut out: Vec<(i32, i32, usize, i32, Vec<i32>)> = SCOUTED.iter().filter(|a| a.0 == seed).map(|a| (a.1, a.2, a.3, a.4, a.5.clone())).collect();
    out.sort_by_key(|a| std::cmp::Reverse((a.0, a.1)));
    out
}

fn scouted_line(a: &(usize, i32, i32, usize, i32, Vec<i32>)) -> String {
    format!("S\t{}\t{}\t{}\t{}\t{}\t{}\n", a.0, a.1, a.2, a.3, a.4, a.5.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(","))
}

fn parse_scouted(text: &str) -> Vec<(usize, i32, i32, usize, i32, Vec<i32>)> {
    text.lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            if f.len() != 7 || f[0] != "S" {
                return None;
            }
            Some((f[1].parse().ok()?, f[2].parse().ok()?, f[3].parse().ok()?, f[4].parse().ok()?, f[5].parse().ok()?, f[6].split(',').filter_map(|x| x.parse().ok()).collect()))
        })
        .collect()
}

/// The attributes that show a player's growth, by his best line: the player record's rating for that line, and four attributes (indexes into
/// ATTRIBUTE_NAMES).
pub(super) const KEY_ATTRIBUTES: [(&str, usize, [usize; 4]); 6] = [
    ("Goalkeeper", 15, [13, 23, 22, 3]),     // Handling, Reflexes, Positioning, Anticipation
    ("Defender", 17, [27, 18, 14, 22]),      // Tackling, Marking, Heading, Positioning
    ("Defensive midfielder", 18, [27, 21, 22, 30]), // Tackling, Passing, Positioning, Work Rate
    ("Midfielder", 19, [21, 6, 29, 25]),     // Passing, Creativity, Technique, Stamina
    ("Attacking midfielder", 20, [6, 10, 21, 29]), // Creativity, Dribbling, Passing, Technique
    ("Forward", 21, [11, 19, 20, 14]),       // Finishing, Off The Ball, Pace, Heading
];

/// A player's line for the growth graph: the best of the six ratings (player record +15..+21).
pub(super) unsafe fn key_line(player: usize) -> usize {
    (0..KEY_ATTRIBUTES.len()).max_by_key(|&k| rd::<i8>(player + KEY_ATTRIBUTES[k].1)).unwrap_or(5)
}

/// The month-end balances recorded of a club (its index): year, month, balance, oldest first.
#[allow(static_mut_refs)]
pub(crate) unsafe fn balances(seed: usize) -> Vec<(i32, i32, i64)> {
    let mut out: Vec<(i32, i32, i64)> = BALANCES.iter().filter(|r| r.0 == seed).map(|r| (r.1, r.2, r.3)).collect();
    out.sort();
    out
}

/// What the profile's Growth view shows of a player: the four key attributes of his line (indexes from 0) and their
/// values in the last twelve months recorded, (year, month, values), oldest first.
#[allow(static_mut_refs)]
pub(crate) unsafe fn growth(staff: usize) -> ([usize; 4], Vec<(i32, i32, [u8; 4])>) {
    let keys = KEY_ATTRIBUTES[key_line(rd::<usize>(staff + 0x61))].2;
    if !ready() {
        return (keys, Vec::new());
    }
    let id = rd::<i32>(staff);
    let mut months: Vec<(i32, i32, [u8; 4])> = ATTRS.iter().filter(|r| r.0 == id).map(|r| (r.1, r.2, keys.map(|a| r.3[a]))).collect();
    months.sort();
    months.drain(..months.len().saturating_sub(12));
    (keys, months)
}

/// Month 1..12 of a day of the year (0-based, 29 February counted in a leap year).
pub(crate) fn month_of(day: i32, year: i32) -> i32 {
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let mut left = day.max(0);
    for (k, days) in [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31].into_iter().enumerate() {
        let days = days + (leap && k == 1) as i32;
        if left < days {
            return k as i32 + 1;
        }
        left -= days;
    }
    12
}

fn month_before(year: i32, month: i32) -> (i32, i32) {
    if month == 1 { (year - 1, 12) } else { (year, month - 1) }
}

fn parse(text: &str) -> Vec<(usize, i32, i32, i64)> {
    text.lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            (f.len() == 5 && f[0] == "B").then(|| Some((f[1].parse().ok()?, f[2].parse().ok()?, f[3].parse().ok()?, f[4].parse().ok()?)))?
        })
        .collect()
}

/// The file's `A` lines: `A<TAB>staff id<TAB>year<TAB>month<TAB>31 values, comma separated`.
fn parse_attrs(text: &str) -> Vec<(i32, i32, i32, [u8; 31])> {
    text.lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            if f.len() != 5 || f[0] != "A" {
                return None;
            }
            let v: Vec<u8> = f[4].split(',').filter_map(|x| x.parse().ok()).collect();
            Some((f[1].parse().ok()?, f[2].parse().ok()?, f[3].parse().ok()?, v.try_into().ok()?))
        })
        .collect()
}

fn attrs_line(r: &(i32, i32, i32, [u8; 31])) -> String {
    format!("A\t{}\t{}\t{}\t{}\n", r.0, r.1, r.2, r.3.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(","))
}

/// Sets a month's balance; whether it changed.
fn set(rows: &mut Vec<(usize, i32, i32, i64)>, club: usize, year: i32, month: i32, balance: i64) -> bool {
    match rows.iter_mut().find(|r| r.0 == club && r.1 == year && r.2 == month) {
        Some(r) if r.3 == balance => false,
        Some(r) => {
            r.3 = balance;
            true
        }
        None => {
            rows.push((club, year, month, balance));
            true
        }
    }
}

/// Reads the game's file when it is not the one read last; false: no file to keep things in.
pub(crate) unsafe fn ready() -> bool {
    let Some(file) = side_files::file("cmui_diary") else { return false };
    if file != FILE {
        let Some(text) = side_files::read_text(&file) else { return false };
        fill(&text);
        FILE = file;
    }
    true
}

unsafe fn fill(text: &str) {
    BALANCES = parse(text);
    ATTRS = parse_attrs(text);
    SCOUTED = parse_scouted(text);
    stadium_page::load(text);
    sponsor::load(text);
    OTHERS = other_lines(text);
}

pub(super) unsafe fn forget() {
    fill("");
    FILE.clear();
}

/// Writes the file now (an order on the stadium's page).
pub(crate) unsafe fn save_now() {
    if !FILE.is_empty() {
        save();
    }
}

/// Once a day, where the human managers' turn begins: what is kept by month, then who writes.
pub(crate) unsafe fn tick() {
    let writers = [Opt::MonthlyNews, Opt::Milestones, Opt::Fans, Opt::SeasonReview, Opt::PlReport, Opt::Stadium].map(|o| on(o));
    // (with the game: another one, or this one loaded again, on the same date is taken for what it is)
    static mut DAY: (i16, i16, u32) = (0, 0, 0);
    let today = (rd::<i16>(TODAY), rd::<i16>(TODAY + 2), side_files::game());
    if !writers.contains(&true) || today == DAY || today.1 < 1900 || rd::<i32>(STAFF_COUNT) <= 0 {
        return;
    }
    if !ready() {
        return;
    }
    DAY = today;
    let (year, month) = (today.1 as i32, month_of(today.0 as i32, today.1 as i32));
    if writers[0] {
        cheesecorner::tick(year, month);
    }
    let mut changed = stadium_page::tick(year, month);
    for (staff, _) in challenge::human_list() {
        let club = rd::<usize>(staff + 0x39);
        let (Some(seed), Some((balance, this_month, last_month))) = (reports::seed_of(club), reports::balance_now(club)) else { continue };
        if !BALANCES.iter().any(|r| r.0 == seed) {
            let before = month_before(year, month);
            let two = month_before(before.0, before.1);
            BALANCES.push((seed, before.0, before.1, balance - this_month));
            BALANCES.push((seed, two.0, two.1, balance - this_month - last_month));
        }
        changed |= set(&mut BALANCES, seed, year, month, balance);
        if !SCOUTED.iter().any(|a| a.0 == seed && a.1 == year && a.2 == month) {
            if let Some((line, scout, ids)) = assign(club, seed, year, month) {
                SCOUTED.push((seed, year, month, line, scout, ids));
                changed = true;
            }
        }
        for s in challenge::squad_of(club) {
            if rd::<usize>(s + 0x61) == 0 {
                continue;
            }
            let (id, now) = (rd::<i32>(s), attributes(s));
            match ATTRS.iter_mut().rev().find(|r| r.0 == id && r.1 == year && r.2 == month) {
                Some(r) if r.3 == now => {}
                Some(r) => (r.3, changed) = (now, true),
                None => {
                    ATTRS.push((id, year, month, now));
                    changed = true;
                }
            }
        }
    }
    if changed {
        save();
    }
    if writers[0] {
        staff::tick(year, month);
    }
    if writers[1] {
        milestones::tick(year, month);
    }
    if writers[2] {
        fans::tick(year, month);
    }
    if writers[3] {
        season::tick();
    }
}

/// The lines of a file that no part here reads.
fn other_lines(text: &str) -> Vec<String> {
    text.lines().filter(|l| !l.is_empty() && !["B\t", "A\t", "S\t"].iter().any(|k| l.starts_with(k)) && !stadium_page::own_line(l)).map(String::from).collect()
}

unsafe fn save() {
    let own = BALANCES.iter().map(|r| format!("B\t{}\t{}\t{}\t{}\n", r.0, r.1, r.2, r.3)).chain(ATTRS.iter().map(attrs_line)).chain(SCOUTED.iter().map(scouted_line));
    let text: String = own.chain([stadium_page::lines(), sponsor::lines()]).chain(OTHERS.iter().map(|l| format!("{l}\n"))).collect();
    side_files::write(&FILE, text);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn months_and_the_file() {
        assert_eq!((month_of(0, 2026), month_of(31, 2026), month_of(59, 2026), month_of(59, 2028), month_of(364, 2026)), (1, 2, 3, 2, 12));
        assert_eq!(month_before(2027, 1), (2026, 12));
        // a line that no part reads stays; the ground's are the stadium's own
        assert_eq!(other_lines("B\t1\t2\t3\t4\nG\t5\t1\t2\t3\nA\tx\nP\t7\n"), ["P\t7"]);
        let mut rows = parse("B\t17\t2026\t7\t-4835944\nB\t17\t2026\t6\t100\nnoise\n");
        assert_eq!(rows.len(), 2);
        assert!(!set(&mut rows, 17, 2026, 7, -4835944) && set(&mut rows, 17, 2026, 7, -1) && set(&mut rows, 17, 2026, 8, 5));
    }
}
