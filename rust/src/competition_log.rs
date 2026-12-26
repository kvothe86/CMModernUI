//! The competitions of a test career (branch desempenho, Lucas 18/12/2026: "whether the competitions took place, with
//! all their participants"): every match of a match day closed by `play_the_day` is counted by competition (matches,
//! distinct clubs, goals), and each calendar year's table goes to the log when the next year starts, with the seconds
//! the year took, and at the stop. Only in the tests' simulation (`CM_PARAR_EM`). `competicoes_log.py` compares two
//! careers' tables.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;

use crate::registro::linha;

#[derive(Default)]
struct Comp {
    name: String,
    matches: u32,
    goals: u32,
    clubs: BTreeSet<i32>,
}

struct Year {
    year: u16,
    started: f64,
    comps: BTreeMap<i32, Comp>,
}

static YEAR: Mutex<Option<Year>> = Mutex::new(None);

#[link(name = "kernel32")]
extern "system" {
    fn GetProcessTimes(process: isize, creation: *mut u64, exit: *mut u64, kernel: *mut u64, user: *mut u64) -> i32;
    fn GetCurrentProcess() -> isize;
    fn GetSystemTimeAsFileTime(t: *mut u64);
}

/// Seconds since the process started (its creation time), so the start-up (the game's creation) is counted too.
fn since_process_start() -> f64 {
    unsafe {
        let (mut c, mut e, mut k, mut u, mut now) = (0u64, 0u64, 0u64, 0u64, 0u64);
        GetProcessTimes(GetCurrentProcess(), &mut c, &mut e, &mut k, &mut u);
        GetSystemTimeAsFileTime(&mut now);
        now.saturating_sub(c) as f64 / 1e7
    }
}

fn on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("CM_PARAR_EM").is_ok())
}

unsafe fn c_string(p: usize) -> String {
    let mut v = Vec::new();
    for i in 0..60 {
        let b = *((p + i) as *const u8);
        if b == 0 {
            break;
        }
        v.push(b);
    }
    v.iter().map(|&b| b as char).collect()
}

/// A match closed: `comp` the competition record (0: none), the clubs' records and the goals.
pub unsafe fn record(comp: usize, home: usize, away: usize, goals: (i8, i8)) {
    if !on() {
        return;
    }
    let year = *(0xae2c90usize as *const u16).add(1); // G_CURRENT_DATE: [day, year]
    let mut g = YEAR.lock().unwrap_or_else(|e| e.into_inner());
    if g.as_ref().map(|y| y.year) != Some(year) {
        match g.take() {
            Some(old) => dump(&old, "year over"),
            None => linha(&format!("competitions: the first match closed at {:.1} s since the process started (the start-up)", since_process_start())),
        }
        *g = Some(Year { year, started: since_process_start(), comps: BTreeMap::new() });
    }
    let y = g.as_mut().unwrap();
    let id = if comp == 0 { -1 } else { *(comp as *const i32) };
    let e = y.comps.entry(id).or_default();
    if e.name.is_empty() {
        e.name = if comp == 0 { "(no competition)".into() } else { c_string(comp + 4) };
    }
    e.matches += 1;
    e.goals += goals.0.max(0) as u32 + goals.1.max(0) as u32;
    for c in [home, away] {
        if c != 0 {
            e.clubs.insert(*(c as *const i32));
        }
    }
}

fn dump(y: &Year, why: &str) {
    let now = since_process_start();
    linha(&format!("competitions {} ({}): {} competitions, {} matches, the year took {:.1} s (at {:.1} s since the start)",
        y.year, why, y.comps.len(), y.comps.values().map(|c| c.matches).sum::<u32>(), now - y.started, now));
    for (id, c) in &y.comps {
        linha(&format!("competition {} {} | {} | matches {} clubs {} goals {}", y.year, id, c.name, c.matches, c.clubs.len(), c.goals));
    }
}

/// At the simulation's stop: the year so far.
pub fn at_the_stop() {
    if let Some(y) = YEAR.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        dump(y, "at the stop");
    }
}

/// Test only (`CM_TABLECHECK=1`): every league table against how it stood at the last call. `clubs`: the two whose result
/// just went in; any other row that changed (not to nothing played: a new season) goes to the log, and so does a row of
/// theirs that did not get exactly one match.
pub unsafe fn watch_tables(place: &str, clubs: Option<(usize, usize)>) {
    type Row = [u8; 0x26]; // +0x11 to +0x36 of a row: total, home and away
    static TABLES: Mutex<BTreeMap<usize, BTreeMap<usize, Row>>> = Mutex::new(BTreeMap::new());
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if !*ON.get_or_init(|| std::env::var("CM_TABLECHECK").is_ok()) {
        return;
    }
    use crate::motor::{League, league_table_row, G_COMP_OBJECT_COUNT, G_COMP_OBJECT_TABLE};
    let word = |p: usize| (p as *const usize).read_unaligned();
    let mut all = TABLES.lock().unwrap_or_else(|e| e.into_inner());
    let (list, count) = (word(G_COMP_OBJECT_TABLE), word(G_COMP_OBJECT_COUNT));
    for k in 0..count {
        let comp = word(list + 4 * k);
        if comp == 0 || word(comp + 4) == 0 {
            continue;
        }
        let l = League(comp);
        if l.comp_type() != 2 || l.table() == 0 {
            continue;
        }
        let now: BTreeMap<usize, Row> = (0..l.club_count().max(0) as usize)
            .map(|i| l.table() + i * league_table_row::SIZE)
            .map(|r| (word(r), ((r + league_table_row::PLAYED) as *const Row).read_unaligned()))
            .collect();
        let before = all.insert(k, now.clone()).unwrap_or_default();
        for (club, row) in &now {
            let Some(old) = before.get(club).filter(|o| *o != row && *club != 0 && row[0] != 0) else { continue };
            let own = clubs.is_some_and(|(h, a)| h == *club || a == *club);
            if own && row[0] == old[0].wrapping_add(1) && row[0] == row[0xe].wrapping_add(row[0x1c]) {
                continue;
            }
            let d = 0xae2c90usize as *const u16;
            linha(&format!("table check {}-{} {place}: {} {}: {old:02x?} became {row:02x?}, clubs {:x?}", *d.add(1), *d, c_string(word(comp + 4) + 4), c_string(club + 0x38), clubs));
        }
    }
}
