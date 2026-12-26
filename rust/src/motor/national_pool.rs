// The national pool (option `NationalPool`, in the Assistant menu of a national team): every player of the country by group
// and column, with three boxes a man that call him up to the A, B or under-21 squad or drop him, as the "Call Up To" dialog
// of his profile does once it is confirmed (0x778fd0 asks, 0x779610 does it). The assistant can pick all three squads for
// the tactic in use. A screen of the game's own, in pages: a display holds 1199 widgets.

use super::cmui::{positions_text, rd, TODAY};
use super::scout_page::{cell, club_page, columns};
use super::scout_stars::score;
use super::*;
use std::ffi::CString;
use std::sync::Mutex;

/// The value of the menu item, with the action id of the assistant's menu.
pub(crate) const NATIONAL_POOL: u32 = 14;

/// The ids of this screen: a command (its value the kind and a number), and a box of squad 1 to 3 (its value the player).
const COMMAND: i32 = 0x38;
const BOX: i32 = 0x38; // plus the squad
const FILTER: u32 = 1;
const IN_SQUAD: u32 = 2;
const SORT: u32 = 3;
const TURN: u32 = 4;
const AUTO: u32 = 5;
// the screen's parameters: 0 the team, then these
const P_FILTER: u32 = 1; // 0 all, 1 to 4 a group
const P_IN_SQUAD: u32 = 2; // 0 all, 1 in a squad, 2 in none
const P_SORT: u32 = 3; // the column, plus 0x100 from high to low
const P_PAGE: u32 = 4;

/// The best of a group for a big country, and the size of a squad the assistant picks.
const PER_GROUP: usize = 100;
const SQUAD_SIZE: usize = 22;
const ROWS: usize = 25;
/// Squad 1 A, 2 B, 3 under-21 (the game's kind is one less); 0 none.
const SQUADS: [&str; 3] = ["A", "B", "U21"];
const FACES: [[i32; 3]; 3] = [[0x3e, 0xa8, 0x6a], [0x3a, 0x7a, 0xc0], [0x9a, 0x6a, 0xc8]];
const HEADS: [&str; 7] = ["Name", "Position", "Age", "Club", "Caps/Gls", "Rating", "Squad"];

/// What the last change led to, by team.
static NOTES: Mutex<Vec<(usize, String)>> = Mutex::new(Vec::new());

fn note(team: usize, text: String) {
    let mut notes = NOTES.lock().unwrap();
    notes.retain(|n| n.0 != team);
    notes.push((team, text));
}

struct Man { staff: usize, name: String, positions: String, group: usize, age: i32, club: String, caps: u8, goals: u8, score: i32, squad: u32 }

/// 0 keeper, 1 defence, 2 midfield, 3 attack, by the game's text of his positions ("D/DM RC").
fn group_of(positions: &str) -> usize {
    match positions {
        p if p.starts_with("GK") => 0,
        p if p.starts_with("DM") => 2,
        p if p.starts_with("SW") || p.starts_with('D') || p.starts_with("WB") => 1,
        p if p.starts_with('M') || p.starts_with("AM") => 2,
        _ => 3,
    }
}

unsafe fn nation_of(team: usize) -> usize {
    read_usize(team + club::NATION)
}

/// The squad a player is in, as the call-up dialog reads it.
unsafe fn squad_of(nation: usize, staff: usize) -> u32 {
    let side = Staff(staff).national_job().addr();
    if side == 0 {
        0
    } else if side == exe::database_get_national_u21_team(nation) {
        3
    } else if side == exe::database_get_national_team(nation) {
        if read_u8(staff + staff::PLAYING_SQUAD) & 4 != 0 { 1 } else { 2 }
    } else {
        0
    }
}

/// Puts a player in squad `to`, 0 in none; the game's reason when it does not allow it.
unsafe fn set_squad(nation: usize, staff: usize, to: u32) -> Result<(), String> {
    let (now, teams) = (squad_of(nation, staff), read_usize(G_NATIONAL_TEAMS));
    if now == to {
        return Ok(());
    }
    for (squad, joining) in [(now, 0), (to, 1)] {
        let mut reason = [0u8; 0x7d0];
        if squad != 0 && exe::national_teams_can_change_squad(teams, nation, squad - 1, staff, joining, reason.as_mut_ptr() as u32, 0x7d0) == 0 {
            let said = from_latin1(&reason);
            return Err(if said.is_empty() { "The squad cannot change now.".into() } else { said });
        }
    }
    if now != 0 {
        exe::nationalteams_remove_player_from_squad(teams, nation, now - 1, staff);
    }
    if to != 0 {
        exe::nationalteams_add_player_to_squad(teams, nation, to - 1, staff);
    }
    Ok(())
}

/// The country's players, the best of each group first; who is in a squad always.
unsafe fn gather(team: usize) -> Vec<Man> {
    let nation = nation_of(team);
    if nation == 0 {
        return Vec::new();
    }
    let text = |at: usize| from_latin1(unsafe { core::slice::from_raw_parts(at as *const u8, c_string_len(at)) });
    // (by the name: a team's nation and a player's need not be the same record)
    let target = text(nation + club::NAME);
    let nations = (0..read_i32(G_NATION_COUNT).max(0) as usize).map(|k| unsafe { read_usize(G_NATION_TABLE) } + k * 0x122);
    let ours: Vec<usize> = nations.filter(|&n| text(n + club::NAME) == target).chain([nation]).collect();
    let (day, year) = (rd::<i16>(TODAY) as i32, rd::<i16>(TODAY + 2) as i32);
    let mut groups: [Vec<Man>; 4] = Default::default();
    for s in (0..read_i32(G_STAFF_COUNT).max(0) as usize).map(|k| unsafe { read_usize(G_STAFF_TABLE) } + k * staff::SIZE) {
        let player = Staff(s).player();
        if player.is_null() || !ours.contains(&read_usize(s + staff::NATION)) {
            continue;
        }
        let positions = from_latin1(&positions_text(s));
        let club = Staff(s).club_job().addr();
        let group = group_of(&positions);
        groups[group].push(Man {
            staff: s, name: full_name(s), positions, group,
            age: super::dashboard::age_of(s, day, year),
            club: if club != 0 { text(club + club::SHORT_NAME) } else { "Free agent".into() },
            caps: read_u8(s + staff::INT_APPS), goals: read_u8(s + staff::INT_GOALS),
            score: score(s, read_i16(player.addr() + 5)).clamp(0.0, 100.0).round() as i32,
            squad: squad_of(nation, s),
        });
    }
    let mut all = Vec::new();
    for mut g in groups {
        g.sort_by_key(|m| -m.score);
        all.extend(g.into_iter().enumerate().filter(|(k, m)| *k < PER_GROUP || m.squad != 0).map(|(_, m)| m));
    }
    all
}

/// The order by a column (`HEADS`), plus 0x100 from high to low.
fn sort_men(men: &mut [Man], by: usize) {
    men.sort_by(|a, b| {
        let o = match by & 0xff {
            0 => a.name.cmp(&b.name),
            1 => (a.group, &a.positions).cmp(&(b.group, &b.positions)),
            2 => a.age.cmp(&b.age),
            3 => a.club.cmp(&b.club),
            4 => (a.caps, a.goals).cmp(&(b.caps, b.goals)),
            6 => (b.squad == 0, b.squad).cmp(&(a.squad == 0, a.squad)), // (A, B, under-21, none from high to low)
            _ => a.score.cmp(&b.score),
        };
        if by & 0x100 != 0 { o.reverse() } else { o }.then(b.score.cmp(&a.score))
    });
}

/// Twenty-two for the places of the tactic: the eleven, three keepers in all, then the next best place by place.
unsafe fn best_squad(eye: &Eye, pool: &[Candidate], places: &[&'static str]) -> Vec<usize> {
    let mut taken: Vec<usize> = eye.eleven(pool, places).into_iter().flatten().collect();
    let next = |place: &str, taken: &[usize]| {
        (0..pool.len()).filter(|i| !taken.contains(i) && (place == "GK") == unsafe { pool[*i].keeper() })
            .map(|i| (i, unsafe { eye.quality(&pool[i], place) })).max_by(|a, b| a.1.total_cmp(&b.1)).map(|b| b.0)
    };
    while taken.iter().filter(|&&i| pool[i].keeper()).count() < 3 {
        let Some(i) = next("GK", &taken) else { break };
        taken.push(i);
    }
    let outfield: Vec<&str> = places.iter().copied().filter(|p| *p != "GK").collect();
    while !outfield.is_empty() && taken.len() < SQUAD_SIZE {
        let before = taken.len();
        for place in &outfield {
            if taken.len() < SQUAD_SIZE {
                taken.extend(next(place, &taken));
            }
        }
        if taken.len() == before {
            break;
        }
    }
    taken.into_iter().map(|i| pool[i].staff).collect()
}

/// The assistant picks the A squad, the under-21s, then B from the rest; who is not picked leaves. His note.
unsafe fn auto_pick(team: usize) -> String {
    let nation = nation_of(team);
    let (Some(judge), Some(places)) = (Judge::new(tel26_slot_manager().addr(), true), tactic_labels()) else {
        return "There is no one to pick the squads.".into();
    };
    let eye = Eye { pick: Pick::Best, judge };
    let men = gather(team);
    let (mut used, mut counts, mut refused): (Vec<usize>, Vec<String>, Vec<String>) = Default::default();
    for squad in [1u32, 3, 2] {
        if squad == 3 && exe::database_get_national_u21_team(nation) == 0 {
            continue;
        }
        let mut pool = Vec::new();
        for m in &men {
            if !used.contains(&m.staff) && (squad != 3 || m.age <= 21) && exe::injury_get_player_injury_status(read_usize(G_INJURY), m.staff) != 2 {
                pool.push(Candidate::new(m.staff));
            }
        }
        let picked = best_squad(&eye, &pool, &places);
        for m in &men {
            if squad_of(nation, m.staff) == squad && !picked.contains(&m.staff) {
                refused.extend(set_squad(nation, m.staff, 0).err());
            }
        }
        let mut n = 0;
        for &staff in &picked {
            match set_squad(nation, staff, squad) {
                Ok(()) => n += 1,
                Err(why) => refused.push(why),
            }
        }
        used.extend(picked);
        counts.push(format!("{} {n}", SQUADS[squad as usize - 1]));
    }
    let first = refused.first().map_or(String::new(), |why| format!(" {} not changed: {why}", refused.len()));
    format!("Assistant: {}.{first}", counts.join(", "))
}

pub(crate) unsafe fn national_pool_open(team: usize) {
    if exe::screenmanager_open_screen(G_SCREEN_MANAGER, national_pool_draw as usize, national_pool_input as usize, 0, 0usize, 0) == 0 {
        return;
    }
    note(team, String::new());
    for (k, v) in [(0, team), (P_FILTER, 0), (P_IN_SQUAD, 0), (P_SORT, 0x105), (P_PAGE, 0)] {
        set_screen_param(k, v);
    }
}

unsafe extern "C" fn national_pool_input(widget: u32) -> i32 {
    if widget as i16 != -1 {
        let (id, value) = (club_history_action(widget), club_screen_data(widget));
        let team = get_screen_param(0);
        // (the manager may have lost the job since)
        let own = exe::human_manager_current_controls_club(team, 0, 1) != 0;
        if id == COMMAND {
            let n = (value & 0xffff) as usize;
            match value >> 16 {
                FILTER => set_screen_param(P_FILTER, n),
                IN_SQUAD => set_screen_param(P_IN_SQUAD, (get_screen_param(P_IN_SQUAD) + 1) % 3),
                SORT => {
                    // the same column again: the other way; numbers start from high
                    let now = get_screen_param(P_SORT);
                    set_screen_param(P_SORT, if now & 0xff == n { now ^ 0x100 } else if matches!(n, 4..=6) { n | 0x100 } else { n });
                }
                AUTO if own => note(team, auto_pick(team)),
                _ => {}
            }
            set_screen_param(P_PAGE, if value >> 16 == TURN { n } else { 0 });
            return -11;
        }
        if (BOX + 1..=BOX + 3).contains(&id) {
            let (staff, squad) = (value as usize, (id - BOX) as u32);
            if own && cmui::valid_staff(staff) {
                let nation = nation_of(team);
                let to = if squad_of(nation, staff) == squad { 0 } else { squad };
                note(team, set_squad(nation, staff, to).err().map_or(String::new(), |why| format!("{}: {why}", known_name(staff))));
            }
            return -11;
        }
    }
    comp_click_menubar(widget)
}

unsafe extern "C" fn national_pool_draw() {
    let team = get_screen_param(0);
    let mut men = gather(team);
    let count = |squad: u32| men.iter().filter(|m| m.squad == squad).count();
    let said = NOTES.lock().unwrap().iter().find(|n| n.0 == team).map(|n| n.1.clone()).unwrap_or_default();
    let under = if said.is_empty() { format!("Squads: A {}, B {}, U21 {}", count(1), count(2), count(3)) } else { said };
    club_page(team, " National Pool", &under);
    let u21 = exe::database_get_national_u21_team(nation_of(team)) != 0;

    let (filter, in_squad, sort) = (get_screen_param(P_FILTER), get_screen_param(P_IN_SQUAD), get_screen_param(P_SORT));
    men.retain(|m| (filter == 0 || m.group + 1 == filter) && (in_squad == 0 || (m.squad != 0) == (in_squad == 1)));
    sort_men(&mut men, sort);
    let pages = men.len().div_ceil(ROWS).max(1);
    let page = get_screen_param(P_PAGE).min(pages - 1);

    let press = |area: u32, column: usize, row: usize, face: [i32; 3], ink: [i32; 3], text: &str, id: i32, value: u32| {
        let text = CString::new(to_latin1(text)).unwrap_or_default();
        tel26_area_button([area, column as u32, row as u32, 0x30, text_word(face), 0xc, 1, text_word(ink), text.as_ptr() as u32, id as u32, value]);
    };
    const DARK: [i32; 3] = [0x24, 0x28, 0x30];
    const CHOSEN: [i32; 3] = [0x3a, 0x5a, 0x86];
    const LIGHT: [i32; 3] = [0xd8, 0xdc, 0xe2];
    let bar = columns([0x6e, 0x76, 0x30c, 0x89], &[4, 4, 4, 4, 4, 8, 4, 5, 4, 12], 1, 1);
    for (k, label) in ["All", "GK", "DEF", "MID", "ATT"].iter().enumerate() {
        press(bar, k, 0, if filter == k { CHOSEN } else { DARK }, if filter == k { GOLD } else { LIGHT }, label, COMMAND, FILTER << 16 | k as u32);
    }
    press(bar, 5, 0, if in_squad != 0 { CHOSEN } else { DARK }, LIGHT, ["All Players", "In A Squad", "Not In A Squad"][in_squad.min(2)], COMMAND, IN_SQUAD << 16);
    if page > 0 {
        press(bar, 6, 0, DARK, LIGHT, "<", COMMAND, TURN << 16 | (page - 1) as u32);
    }
    cell(bar, 7, 0, 0xc, 1, LIGHT, &format!("{} / {pages}", page + 1));
    if page + 1 < pages {
        press(bar, 8, 0, DARK, LIGHT, ">", COMMAND, TURN << 16 | (page + 1) as u32);
    }
    press(bar, 9, 0, [0x7a, 0x5c, 0x1e], LIGHT, "Assistant Picks Squads", COMMAND, AUTO << 16);

    columns([0x6b, 0x8c, 0x30f, 0x21e], &[1], 1, 2);
    let list = columns([0x6e, 0x8c, 0x30c, 0x21e], &[16, 8, 4, 14, 6, 5, 3, 3, 4], ROWS + 1, 1);
    for (k, head) in HEADS.iter().enumerate() {
        // the column it is sorted by: gold, with which way
        let sorted = sort & 0xff == k;
        let arrow = if !sorted { "" } else if sort & 0x100 != 0 { " v" } else { " ^" };
        press(list, k, 0, DARK, if sorted { GOLD } else { LIGHT }, &format!("{head}{arrow}"), COMMAND, SORT << 16 | k as u32);
    }
    if men.is_empty() {
        cell(list, 0, 1, 1, 1, LIGHT, "No player of the country found");
    }
    for (row, m) in men.iter().skip(page * ROWS).take(ROWS).enumerate() {
        let row = row + 1;
        let name = CString::new(to_latin1(&m.name)).unwrap_or_default();
        tel26_area_button([list, 0, row as u32, 1, 0, 1, 1, text_word(if m.squad != 0 { GOLD } else { [0xff; 3] }), name.as_ptr() as u32, 0x7d7, m.staff as u32]);
        cell(list, 1, row, 1, 1, LIGHT, &m.positions);
        cell(list, 2, row, 0xc, 1, LIGHT, &m.age.to_string());
        cell(list, 3, row, 1, 1, LIGHT, &m.club);
        cell(list, 4, row, 0xc, 1, LIGHT, &format!("{}/{}", m.caps, m.goals));
        let rating = if m.score >= 75 { [0x4c, 0xc0, 0x7a] } else if m.score >= 60 { GOLD } else { [0xe0, 0x88, 0x58] };
        cell(list, 5, row, 0xc, 1, rating, &format!("{}%", m.score));
        for squad in 1..=if u21 { 3 } else { 2 } {
            let face = if m.squad == squad { FACES[squad as usize - 1] } else { DARK };
            press(list, 5 + squad as usize, row, face, if m.squad == squad { [0xff; 3] } else { [0x9a, 0xa0, 0xa8] }, SQUADS[squad as usize - 1], BOX + squad as i32, m.staff as u32);
        }
    }
    tel26_back_next();
}

#[test]
fn the_pool_sorts_and_groups() {
    let man = |name: &str, age, score, squad| Man { staff: 0, name: name.into(), positions: String::new(), group: 0, age, club: String::new(), caps: 0, goals: 0, score, squad };
    let mut men = [man("B", 30, 70, 0), man("A", 20, 80, 2), man("C", 25, 60, 1)];
    sort_men(&mut men, 2);
    assert_eq!(men.iter().map(|m| m.age).collect::<Vec<_>>(), [20, 25, 30]);
    sort_men(&mut men, 0x105);
    assert_eq!(men.iter().map(|m| m.score).collect::<Vec<_>>(), [80, 70, 60]);
    sort_men(&mut men, 0x106);
    assert_eq!(men.iter().map(|m| m.squad).collect::<Vec<_>>(), [1, 2, 0]);
    assert_eq!(["GK", "D/DM RC", "DM C", "WB L", "AM/F C", "F C", "S C"].map(group_of), [0, 1, 2, 1, 2, 3, 3]);
}
