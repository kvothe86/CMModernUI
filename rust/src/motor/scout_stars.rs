// Scout stars (option `ScoutStars`): the Rec stars of the player search by the weights of `player_score.rs`, against the
// squad of the scout's own club, as the search's scout sees the players (his judging of ability for now, of potential for
// later). A "Scout %" stands at the end of the Name column; "Rec" sorts by it.

use super::*;
use std::collections::HashMap;
use std::sync::Mutex;

const SEARCHES: usize = 10;
const SEARCH_SIZE: usize = 0x2b0;

/// The rated players of the search screen being built: staff index and score.
static RATED: Mutex<Option<HashMap<i32, i32>>> = Mutex::new(None);

/// A player's score where he plays best at an ability, no one's eye in it.
pub(crate) unsafe fn score(staff: usize, ability: i16) -> f64 {
    let player = Staff(staff).player().addr();
    best_column_score(core::slice::from_raw_parts(player as *const u8, 70), core::slice::from_raw_parts(staff as *const u8, 0x6e), ability)
}

/// The ability a player grows to: his potential when 20 or younger, his own from 28.
pub(crate) fn grown(ability: i16, potential: i16, age: i16) -> i16 {
    ability + ((potential.max(ability) - ability) as f64 * ((28.0 - age as f64) / 8.0).clamp(0.0, 1.0)) as i16
}

/// The scores where 2, 3, 4 and 5 stars begin, against the scores of a squad: 5 as good as its second best, 4 its fifth, 3
/// its eleventh, 2 within 8 points of that. None for a squad of fewer than eleven.
fn against(mut squad: Vec<f64>) -> Option<[f64; 4]> {
    squad.sort_by(|a, b| b.total_cmp(a));
    (squad.len() >= 11).then(|| [squad[10] - 8.0, squad[10], squad[4], squad[1]])
}

/// The same against every player of the game: 30, 70, 90 and 98 in a hundred are worse.
unsafe fn against_all() -> Option<[f64; 4]> {
    let (base, count) = (read_usize(G_STAFF_TABLE), read_i32(G_STAFF_COUNT).max(0) as usize);
    let part = count.div_ceil(std::thread::available_parallelism().map_or(1, |n| n.get())).max(1);
    let mut all: Vec<f64> = std::thread::scope(|s| {
        let parts: Vec<_> = (0..count).step_by(part).map(|from| {
            s.spawn(move || {
                (from..(from + part).min(count)).map(|k| base + k * 0x6e).filter_map(|p| unsafe {
                    let player = Staff(p).player();
                    (!player.is_null()).then(|| score(p, read_i16(player.addr() + 5)))
                }).collect::<Vec<f64>>()
            })
        }).collect();
        parts.into_iter().flat_map(|p| p.join().unwrap_or_default()).collect()
    });
    all.sort_by(f64::total_cmp);
    (!all.is_empty()).then(|| [0.30, 0.70, 0.90, 0.98].map(|q| all[((all.len() - 1) as f64 * q) as usize]))
}

/// Gives the players the scouts of this session have rated their stars and their score. Players no scout has seen, and
/// searches when no one can judge, keep the game's.
pub(crate) unsafe fn scout_stars(session: usize) {
    let mut rated = HashMap::new();
    let search = |k: usize| session + 1 + k * SEARCH_SIZE;
    let scouts: Vec<usize> = (0..SEARCHES).map(|k| exe::player_search_get_scout(search(k))).collect();
    let ability = |s: usize| unsafe { Judge::new(s, false) }.map_or(0.0, |j| j.ability);
    // a search of the manager's own has no scout: the sharpest one of the others judges it, else the club's best
    let sharpest = scouts.iter().copied().filter(|&s| s != 0).max_by(|&a, &b| ability(a).total_cmp(&ability(b))).or_else(|| {
        let manager = tel26_slot_manager();
        let club = if manager.is_null() { 0 } else { manager.club_job().addr() };
        if club == 0 {
            return None;
        }
        let own = (0..7).map(|k| unsafe { read_usize(club + 0x1b3 + 4 * k) }).filter(|&s| s != 0);
        own.max_by(|&a, &b| ability(a).total_cmp(&ability(b))).or(Some(unsafe { exe::database_get_club_assistant(club) })).filter(|&s| s != 0)
    });
    let mut everyone = None;
    for (k, own) in scouts.iter().enumerate() {
        let (list, count) = (read_usize(search(k) + 0x1ee), read_i32(search(k) + 0x1f6));
        if list == 0 || count <= 0 {
            continue;
        }
        let Some(scout) = Some(*own).filter(|&s| s != 0).or(sharpest) else { continue };
        let Some(judge) = Judge::new(scout, false) else { continue };
        let club = Staff(scout).club_job().addr();
        let squad = if club == 0 { Vec::new() } else { squad_players(club) };
        let squad = against(squad.into_iter().map(|s| score(s, read_i16(Staff(s).player().addr() + 5))).collect());
        let Some(cuts) = squad.or_else(|| *everyone.get_or_insert_with(|| unsafe { against_all() })) else { continue };
        let stars = |score: f64| 1 + cuts.iter().filter(|&&c| score >= c).count() as u8;
        for e in (0..count as usize).map(|i| list + i * 0x2d) {
            let (now, later) = (e + search_result::CURRENT_GRADE, e + search_result::POTENTIAL_GRADE);
            let who = read_i32(e + search_result::STAFF_ID);
            if read_u8(now) == 0 && read_u8(later) == 0 || who < 0 || who >= read_i32(G_STAFF_COUNT) {
                continue;
            }
            let staff = read_usize(G_STAFF_TABLE) + who as usize * 0x6e;
            let player = Staff(staff).player().addr();
            if player == 0 {
                continue;
            }
            let miss = |subject: u64, skill: f64| fixed_error(judge.id, unsafe { read_i32(staff) }, subject) * (20.0 - skill).max(0.0) * 0.7;
            let (ca, pa) = (read_i16(player + 5), read_i16(player + 7));
            let seen = score(staff, ca) + miss(0, judge.ability);
            let future = score(staff, grown(ca, pa, read_i16(staff + 0x18))) + miss(1, judge.potential);
            write_u8(now, stars(seen));
            write_u8(later, stars(future).max(stars(seen)));
            rated.entry(who).or_insert(seen.clamp(0.0, 100.0).round() as i32);
        }
    }
    *RATED.lock().unwrap() = Some(rated);
}

/// A rated player's score by his staff index.
fn scout_score(who: i32) -> Option<i32> {
    RATED.lock().unwrap().as_ref()?.get(&who).copied()
}

/// The order of the "Rec" column: the best score first, players without one last.
pub(crate) unsafe extern "C" fn compare_results_by_scout(a: *const usize, b: *const usize) -> i32 {
    let score = |e: *const usize| scout_score(unsafe { read_i32(e as usize + search_result::STAFF_ID) }).unwrap_or(-1);
    match score(b) - score(a) {
        0 => search_results_compare_names(a as usize, b as usize),
        d => d,
    }
}

/// The score of a row's player at the end of his name's cell; "Scout %" over it in row 0 of the heads.
pub(crate) unsafe fn scout_score_cell(area: u32, row: u32, who: Option<i32>) {
    let text = match who {
        None if RATED.lock().unwrap().as_ref().is_some_and(|r| !r.is_empty()) => "Scout %".to_string(),
        Some(who) => match scout_score(who) {
            Some(score) => format!("{score}%"),
            None => return,
        },
        None => return,
    };
    // a row's score on a coloured pill in the Modern UI
    let (style, text) = if who.is_some() && search_styled() { (PICTURE, format!("spill:{text}")) } else { (1, text) };
    let text = std::ffi::CString::new(text).unwrap_or_default();
    tel26_area_text([area, 2, row, style, 0, 0xa, 1, text_word([0xf4, 0xf6, 0xf8]), text.as_ptr() as u32]);
}

#[test]
fn stars_and_growth() {
    let cuts = against((50..70).map(f64::from).collect()).unwrap();
    assert_eq!(cuts, [51.0, 59.0, 65.0, 68.0]);
    assert!(against(vec![60.0; 10]).is_none());
    assert_eq!((grown(100, 180, 18), grown(100, 180, 24), grown(100, 180, 30), grown(100, 90, 18)), (180, 140, 100, 100));
}
