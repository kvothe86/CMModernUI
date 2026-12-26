use super::cmui::form;
use super::*;
use crate::options::{on, Opt};
use std::ffi::CString;

// The profile of a human manager (option `ManagerProfile`). The game has none: it keeps the Profile tab shut for them.
// The attributes come from his career record, his squad and his last matches; the formation and the style from the
// tactics he started those matches with, which the match reports hold.

/// How many of his last matches count.
const MATCHES: usize = 30;

/// Whether `p` is a human manager whose profile is shown.
pub(crate) unsafe fn human_profile(p: Staff) -> bool {
    if p.is_null() || !on(Opt::ManagerProfile) {
        return false;
    }
    let (id, count) = (read_i32(p.addr()), read_i32(G_STAFF_COUNT));
    (count - 0x10..count).contains(&id) && read_u8(p.addr() + 0x5f) == 1
}

/// What a manager's attributes are worked out from.
#[derive(Default)]
struct Career {
    games: f32,
    wins: f32,
    draws: f32,
    scored: f32,
    conceded: f32,
    leagues: f32,
    cups: f32,
    awards: f32,
    jobs: f32,
    deals: f32,
    spent: f32,
    earned: f32,
    /// Of his squad: the average morale and the share of players up to 21.
    morale: f32,
    young: f32,
    /// Cards a match in his last matches, a red one as three.
    cards: f32,
}

/// The attributes, 1 to 20, by the game's numbers for them. Everybody starts at 5 and grows into what his results say:
/// halfway after 40 matches.
fn attributes(c: &Career) -> [(u32, i32); 11] {
    let a = |total: f32| total / c.games.max(1.0);
    let line = |x: f32, low: f32, high: f32| 1.0 + 19.0 * ((x - low) / (high - low)).clamp(0.0, 1.0);
    let trade = c.spent + c.earned;
    let raw = [
        (1, line(c.jobs, 0.0, 6.0)),                                               // adaptability: clubs and countries
        (2, line(a(c.conceded), 2.3, 0.4)),                                        // coaching goalkeepers
        (3, line(a(c.scored), 0.0, 2.8)),                                          // coaching
        (4, line(a(3.0 * c.leagues + 2.0 * c.cups + c.awards) * 45.0, -1.0, 5.0)), // determination: prizes a season
        (5, line(c.deals, 0.0, 80.0)),                                             // judging ability: players traded
        (6, if trade > 0.0 { line(c.earned / trade, 0.0, 1.0) } else { 5.0 }),     // judging potential: sold for more
        (7, line(c.cards, 3.5, 0.0)),                                              // discipline
        (8, line(c.morale, 1.0, 20.0)),                                            // man management
        (9, line(a(c.wins), 0.0, 0.75)),                                           // motivating
        (11, line(a(3.0 * c.wins + c.draws), 0.0, 2.5)),                           // tactical knowledge
        (12, line(c.young, 0.0, 0.5)),                                             // working with youngsters
    ];
    raw.map(|(k, v)| (k, (5.0 + (v - 5.0) * c.games / (c.games + 40.0)).round() as i32))
}

/// A match he managed: the shape he started with, his team instructions, the cards.
struct Played {
    shape: String,
    places: [&'static str; 11],
    flags: u32,
    cards: u32,
}

/// The values from the most to the least frequent, each with its number; of equals the first in the list first.
fn most<T: PartialEq>(all: impl Iterator<Item = T>) -> Vec<(T, usize)> {
    let mut counts: Vec<(T, usize)> = Vec::new();
    for v in all {
        match counts.iter_mut().find(|c| c.0 == v) {
            Some(c) => c.1 += 1,
            None => counts.push((v, 1)),
        }
    }
    counts.sort_by_key(|c| core::cmp::Reverse(c.1));
    counts
}

/// His last matches with a report, the newest first.
unsafe fn last_matches(p: Staff) -> Vec<Played> {
    use match_record_team as t;
    let (day, year) = (read_i16(G_CURRENT_DATE) as i32, read_i16(G_CURRENT_DATE + 2) as i32);
    let stats = read_usize(G_MATCH_STATS);
    let mut games: Vec<form::Fixture> = Vec::new();
    for club in [p.club_job().addr(), p.national_job().addr()] {
        if club != 0 {
            let index = (club - read_usize(G_CLUB_TABLE)) / club::SIZE;
            games.extend(form::fixtures(index as i32, (day, year - 1), (day, year)));
        }
    }
    games.sort_by_key(|f| core::cmp::Reverse(f.date.1 * 366 + f.date.0));
    let mut record = vec![0u8; MATCH_STATS_RECORD_SIZE as usize];
    let r = record.as_mut_ptr() as usize;
    let mut out = Vec::new();
    for f in games.iter().filter(|f| f.score.is_some() && f.slot >= 0) {
        if exe::match_stats_fixture_entry_matches(stats, f.slot, f.home, f.away, f.date.0, f.date.1) == 0 || exe::match_stats_read_match_record(stats, f.slot as u32, r) == 0 {
            continue;
        }
        let sides = [0, 1].map(|k| r + match_record::HOME_TEAM + k * match_record::SIDE_SIZE);
        let Some(side) = sides.into_iter().find(|s| read_i32(s + t::MANAGER_ID) == read_i32(p.addr())) else { continue };
        let places = core::array::from_fn(|k| slot_label(read_u16(side + t::FORMATION_X + 2 * k) as u32));
        out.push(Played {
            shape: shape(&places),
            places,
            flags: read_u32(side + t::TACTICS_FLAGS),
            cards: read_u8(side + t::YELLOW_CARDS) as u32 + 3 * read_u8(side + t::RED_CARDS) as u32,
        });
        if out.len() == MATCHES {
            break;
        }
    }
    out
}

unsafe fn career(p: Staff, played: &[Played]) -> Career {
    use manager_record as m;
    let mut c = Career { cards: played.iter().map(|g| g.cards).sum::<u32>() as f32 / played.len().max(1) as f32, ..Default::default() };
    let r = exe::staff_records_get_manager_record(read_usize(G_STAFF_RECORDS), p, 1);
    if r != 0 {
        let word = |at: usize| read_i16(r + at) as f32;
        (c.games, c.wins, c.draws) = (word(m::GAMES), word(m::WINS), word(m::DRAWS));
        (c.scored, c.conceded) = (read_i32(r + m::GOALS_FOR) as f32, read_i32(r + m::GOALS_AGAINST) as f32);
        (c.leagues, c.cups, c.awards) = (word(m::LEAGUES_WON), word(m::CUPS_WON), word(m::AWARDS));
        c.jobs = read_u8(r + m::CLUB_JOBS) as f32 + read_u8(r + m::NATIONAL_JOBS) as f32;
        c.deals = word(m::PLAYERS_BOUGHT) + word(m::PLAYERS_SOLD);
        (c.spent, c.earned) = (read_i64(r + m::PURCHASES_TOTAL) as f32, read_i64(r + m::SALES_TOTAL) as f32);
    }
    let club = [p.club_job().addr(), p.national_job().addr()].into_iter().find(|&c| c != 0).unwrap_or(0);
    let squad: Vec<Staff> = if club != 0 { challenge::squad_of(club).into_iter().map(Staff).filter(|s| !s.player().is_null()).collect() } else { Vec::new() };
    let n = squad.len().max(1) as f32;
    // without a squad: the start value, nothing to judge him by
    c.morale = if squad.is_empty() { 5.0 } else { squad.iter().map(|s| s.player().player_morale() as f32).sum::<f32>() / n };
    c.young = if squad.is_empty() { 0.1 } else { squad.iter().filter(|s| s.age() as i8 <= 21).count() as f32 / n };
    c
}

/// The style in words from the team instructions he used most, and what he asks for in most matches.
fn style_of(flags: &[u32]) -> (String, Vec<&'static str>) {
    let pick = |group: &[(u32, &'static str)]| most(flags.iter().filter_map(|f| group.iter().find(|g| f & g.0 != 0).map(|g| g.1))).first().map_or("", |c| c.0);
    let mentality = pick(&[(0x20000, "Normal"), (0x8000, "Defensive"), (0x10000, "Attacking")]);
    let passing = pick(&[(1, "mixed passing"), (2, "short passing"), (4, "direct passing"), (8, "long passing")]);
    let mostly = |bit: u32| 2 * flags.iter().filter(|f| *f & bit != 0).count() > flags.len();
    let other = [
        (0x100, "Likes his players to close down the opposition"),
        (0x400, "Likes to play the offside trap"),
        (0x1000, "Likes to play on the counter attack"),
        (0x4000, "Likes to get men behind the ball"),
    ];
    (format!("{mentality}, {passing}"), other.into_iter().filter(|o| mostly(o.0)).map(|o| o.1).collect())
}

/// The Profile tab of a human manager between `top` and `bottom`, in the tables of the other managers' profiles.
pub(crate) unsafe fn human_profile_tab(top: i32, bottom: i32, p: Staff) {
    let area = |r: [i32; 4], columns: &[u8], rows: i32| {
        tel26_add_area(current_human_display(), [r[0] as u32, r[1] as u32, r[2] as u32, r[3] as u32, columns.len() as u32, columns.as_ptr() as u32, rows as u32, 0, 1, 0, u32::MAX])
    };
    let cell = |area: u32, col: u32, row: i32, style: u32, align: u32, colour: usize, text: &str| {
        let text = CString::new(to_latin1(text)).unwrap_or_default();
        staff_tab_cell(area, col, row, style, 0, align, 2, colour, text.as_ptr() as usize);
    };
    let played = last_matches(p);
    let career = career(p, &played);

    let mut rows: Vec<(String, i32)> = attributes(&career)
        .into_iter()
        .map(|(k, v)| {
            let mut name = [0u8; 100];
            exe::database_get_non_player_attribute_name(k, name.as_mut_ptr() as usize, 100, 0);
            (from_latin1(&name), v)
        })
        .collect();
    rows.sort();
    let half = (rows.len() as i32 + 1) / 2;
    let line = (exe::font_get_height(2) * 3 / 2).min((bottom - top) / 14); // room between the rows, where there is room
    let height = line * half;
    let table = area([0x6e, top, 0x30c, top + height], &[3, 2, 3, 2], half);
    for k in 0..2 * half {
        let (col, row) = ((k / half * 2) as u32, k % half);
        if let Some((name, v)) = rows.get(k as usize) {
            cell(table, col, row, 2, 1, G_GUI_COLOUR_PALE_GREY, &format!("  {name}"));
            cell(table, col + 1, row, 2 | attribute_bar(*v), 0xc, G_GUI_COLOUR_YELLOW, &v.to_string());
        } else {
            cell(table, col, row, 2, 1, G_GUI_COLOUR_PALE_GREY, "  Matches Managed");
            cell(table, col + 1, row, 2, 0xc, JOB_COLOUR_BDD4, &career.games.to_string());
        }
    }

    let mut lines: Vec<(&str, String)> = Vec::new();
    let mut places = None;
    let mut flags: Vec<u32> = played.iter().map(|g| g.flags).collect();
    let shapes = most(played.iter().map(|g| g.shape.as_str()));
    if let Some((first, n)) = shapes.first() {
        lines.push(("Preferred Formation", format!("{first}   ({n} of the last {})", played.len())));
        places = played.iter().find(|g| g.shape == *first).map(|g| g.places);
        let also: Vec<String> = shapes[1..].iter().take(3).map(|(s, n)| format!("{s} ({n})")).collect();
        lines.push(("Also Plays", if also.is_empty() { "-".into() } else { also.join(",  ") }));
    } else {
        let employed = !p.club_job().is_null() || !p.national_job().is_null();
        let tactic = if employed { exe::human_manager_get_active_tactic(read_usize(G_HUMAN_MANAGER), p) } else { 0 };
        let mut text = "-".to_string();
        if tactic != 0 {
            flags.push(read_u32(tactic + formation_fields::FLAGS));
            let now = core::array::from_fn(|k| slot_label(exe::formation_get_slot_position(tactic, k as u32, 0) as u32));
            text = shape(&now) + "   (tactic now)";
            places = Some(now);
        }
        lines.push(("Preferred Formation", text));
    }
    let (style, other) = style_of(&flags);
    lines.push(("Preferred Style", if flags.is_empty() { "-".into() } else { style }));
    lines.push(("Other", other.first().unwrap_or(&"-").to_string()));
    lines.extend(other.iter().skip(1).map(|o| ("", o.to_string())));
    // the words left, the formation on a pitch right
    let y = top + height + 5;
    let count = (bottom - y) / line;
    let split = if places.is_some() { 0x1e8 } else { 0x30c };
    let table = area([0x6e, y, split, bottom], &[4, 7], count);
    for row in 0..count {
        let (label, text) = lines.get(row as usize).map_or(("", ""), |l| (l.0, &l.1));
        cell(table, 0, row, 2, 1, G_GUI_COLOUR_PALE_GREY, &format!("  {label}"));
        cell(table, 1, row, 2, 1, G_GUI_COLOUR_YELLOW, &format!("  {text}"));
    }
    if let Some(places) = places {
        profile_area(split as usize + 5, y as usize, 0x30c, bottom as usize, 1, 0, 1, 0, 2, 0, usize::MAX);
        let men = SPOTS.map(|s| places.iter().filter(|p| **p == s.4).count().to_string()).join(",");
        let text = CString::new(format!("formation:{men}")).unwrap_or_default();
        let (h, x1, x2) = ((bottom - y - 16).min(170), split + 17, 0x30c - 12);
        let y1 = y + (bottom - y - h) / 2;
        picture_item([x1, y1, x2, y1 + h].map(|v| v as usize), text.as_ptr() as usize);
    }
}

#[test]
fn a_manager_grows_with_his_results() {
    let of = |c: &Career, k: u32| attributes(c).iter().find(|a| a.0 == k).unwrap().1;
    assert!(attributes(&Career::default()).iter().all(|a| a.1 == 5));
    let good = Career { games: 400.0, wins: 280.0, draws: 60.0, scored: 900.0, conceded: 300.0, leagues: 6.0, cups: 5.0, jobs: 2.0, morale: 17.0, ..Default::default() };
    let bad = Career { games: 400.0, wins: 60.0, draws: 80.0, scored: 300.0, conceded: 800.0, jobs: 2.0, morale: 6.0, ..Default::default() };
    for k in [2, 3, 4, 8, 9, 11] {
        assert!(of(&good, k) > 12 && of(&bad, k) < 10, "{k}: {} {}", of(&good, k), of(&bad, k));
    }
    assert_eq!(most(["4-4-2", "4-3-3", "4-3-3"].into_iter())[0], ("4-3-3", 2));
    assert_eq!(style_of(&[0x22a91, 0x12b92, 0x12b92]), ("Attacking, short passing".into(), vec!["Likes his players to close down the opposition"]));
    assert_eq!(shape(&[1, 0x84, 0x104, 0x404, 0x804, 0x90, 0x110, 0x410, 0x810, 0x140, 0x440].map(slot_label)), "4-4-2");
}
