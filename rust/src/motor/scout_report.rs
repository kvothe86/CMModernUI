// The scout's report on another club (option `ScoutReport`, a button on its squad screen): the shape its manager likes, the
// eleven to expect, who to watch and where to hurt them, as the sharpest scout of the manager's club sees it. And what the
// assistant and two coaches say of two players on the compare page (option `CompareReport`). Screens of the game's own,
// built on the host.

use super::cmui::assistant::{coaching, SPECIALITIES};
use super::scout_stars::{grown, score};
use super::team_report::FORMATIONS;
use super::*;
use std::ffi::CString;

/// The value of the button, with the action id of the assistant's menu.
pub(crate) const SCOUT_REPORT: u32 = 13;

const WHITE: [i32; 3] = [0xff, 0xff, 0xff];
const LIGHT: [i32; 3] = [0xd8, 0xdc, 0xe2];

/// The club of the manager at the current screen, 0 none.
unsafe fn own_club() -> usize {
    let manager = tel26_slot_manager();
    if manager.is_null() { 0 } else { manager.club_job().addr() }
}

/// The button in the first cell of `area`, free on another club's squad screen.
pub(crate) unsafe fn scout_button(t: &SquadTab, area: u32) {
    let own = own_club();
    if on(Opt::ScoutReport) && t.reserves == 0 && own != 0 && own != t.club && exe::human_manager_current_controls_club(t.club, 0, 1) == 0 {
        copy_text(0xde1f64 as *mut u8, c"Scout Report".as_ptr() as *const u8);
        t.button(area, 0, 0, 0x30, squad_colour(0xae317e), 0xc, 1, squad_colour(0xae3184), 0xde1f64, ASSISTANT_ACTION, SCOUT_REPORT as usize);
    }
}

pub(crate) unsafe fn scout_report_open(club: usize) {
    if exe::screenmanager_open_screen(G_SCREEN_MANAGER, scout_report_draw as usize, scout_report_input as usize, 0, 0usize, 0) != 0 {
        set_screen_param(0, club);
    }
}

unsafe extern "C" fn scout_report_input(widget: u32) -> i32 {
    comp_click_menubar(widget)
}

/// The manager's way of playing, by his attacking mind and his directness.
fn style(attacking: i8, direct: i8) -> &'static str {
    match (attacking, direct) {
        (15.., 15..) => "direct, attacking football",
        (15.., ..=5) => "patient, attacking football",
        (15.., _) => "attacking football",
        (..=5, 15..) => "cautious football with long balls forward",
        (..=5, _) => "cautious football",
        (_, 15..) => "direct football",
        (_, ..=5) => "patient football",
        _ => "balanced football",
    }
}

/// How strong they are, by their points more than ours.
fn level(gap: f64) -> &'static str {
    match gap {
        g if g > 8.0 => "a lot stronger than us",
        g if g > 3.0 => "stronger than us",
        g if g >= -3.0 => "about our level",
        g if g >= -8.0 => "weaker than us",
        _ => "a lot weaker than us",
    }
}

/// The mean score of a club's best eleven.
unsafe fn strength(club: usize) -> f64 {
    let mut all: Vec<f64> = Vec::new();
    for s in squad_players(club) {
        all.push(score(s, read_i16(Staff(s).player().addr() + 5)));
    }
    all.sort_by(|a, b| b.total_cmp(a));
    all.truncate(11);
    all.iter().sum::<f64>() / all.len().max(1) as f64
}

/// The line of a place: 0 defence, 1 midfield, 2 attack.
fn line_of(place: &str) -> usize {
    match place {
        "GK" | "SW" | "DL" | "DC" | "DR" | "WBL" | "WBR" => 0,
        p if p.starts_with("AM") || p.starts_with('F') => 2,
        _ => 1,
    }
}

struct Seen { club: String, boss: String, shape: &'static str, style: &'static str, level: &'static str, eleven: Vec<Man>, missing: Vec<(String, &'static str)> }

/// The report in words, *..* around what matters.
fn words(r: &Seen) -> Vec<String> {
    let mut text = vec![
        format!("*{}* should line up in a *{}*, the shape *{}* prefers, and play {}.", r.club, r.shape, r.boss, r.style),
        format!("I rate them *{}*.", r.level),
    ];
    let mut best: Vec<&Man> = r.eleven.iter().collect();
    best.sort_by(|a, b| b.score.total_cmp(&a.score));
    if let [a, b, ..] = best[..] {
        text.push(format!("Watch out for *{}* ({}) and *{}* ({}).", a.name, a.place, b.name, b.place));
    }
    let mean = |line: usize| {
        let own: Vec<f64> = r.eleven.iter().filter(|m| line_of(m.place) == line).map(|m| m.score).collect();
        (!own.is_empty()).then(|| own.iter().sum::<f64>() / own.len() as f64)
    };
    let weakest = (0..3).filter_map(|l| Some((l, mean(l)?))).min_by(|a, b| a.1.total_cmp(&b.1));
    if let Some((line, _)) = weakest {
        if let Some(man) = best.iter().rev().find(|m| line_of(m.place) == line) {
            text.push(format!("Their {} is the weakest part of the side, and *{}* at {} is the man to target.", ["defence", "midfield", "attack"][line], man.name, man.place));
        }
    }
    text.push(if r.missing.is_empty() {
        "They have no one of note missing.".into()
    } else {
        format!("Missing: {}.", r.missing.iter().map(|(name, why)| format!("*{name}* ({why})")).collect::<Vec<_>>().join(", "))
    });
    text
}

/// The sharpest scout of a club, else its assistant.
unsafe fn scout_of(club: usize) -> Option<(usize, Judge)> {
    let mut best: Option<(usize, Judge)> = None;
    for k in 0..7 {
        let scout = read_usize(club + club::SCOUTS + 4 * k);
        if let Some(judge) = Judge::new(scout, false) {
            if best.as_ref().is_none_or(|b| judge.ability > b.1.ability) {
                best = Some((scout, judge));
            }
        }
    }
    if best.is_some() {
        return best;
    }
    let assistant = exe::database_get_club_assistant(club);
    Some((assistant, Judge::new(assistant, false)?))
}

/// The report on `club` for `own`, and who made it.
unsafe fn seen(club: usize, own: usize) -> Option<(String, Seen)> {
    let (scout, judge) = scout_of(own)?;
    let boss = [club::MANAGER, club::ASSISTANT_MANAGER].map(|at| unsafe { read_usize(club + at) }).into_iter().find(|&b| b != 0).unwrap_or(0);
    let record = if boss == 0 { 0 } else { Staff(boss).non_player().addr() };
    let mind = |at: usize| if record == 0 { 0 } else { unsafe { read_i8(record + at) } };
    let (attacking, direct) = if record == 0 { (10, 10) } else { (mind(0xe), mind(0x13)) };
    let &(shape, spots) = (mind(0x43) as usize).checked_sub(1).and_then(|k| FORMATIONS[..9].get(k)).unwrap_or(&FORMATIONS[2]);
    let places: [&'static str; 11] = core::array::from_fn(|k| if k == 0 { "GK" } else { spots[k - 1] });
    let side = Side { club, team: 0, fixture: 0, with_reserves: true };
    let eye = Eye { pick: Pick::Best, judge };
    let mut pool = side.candidates();
    // the banned for their league's matches stay out too; the ban check takes such a player out of a human club's
    // selection, which is put back
    let division = read_usize(club + club::DIVISION);
    let selection: [usize; 20] = core::array::from_fn(|k| unsafe { read_usize(club + club::TEAM_SELECTED + 4 * k) });
    let banned: Vec<usize> = squad_players(club).into_iter()
        .filter(|&s| division != 0 && exe::discipline_is_player_banned(read_usize(G_DISCIPLINE), s, division, 1, 0) != 0)
        .collect();
    selection.iter().enumerate().for_each(|(k, &s)| unsafe { write_usize(club + club::TEAM_SELECTED + 4 * k, s) });
    pool.retain(|c| !banned.contains(&c.staff));
    let mut eleven = Vec::new();
    for (choice, place) in eye.eleven(&pool, &places).into_iter().zip(places) {
        if let Some(i) = choice {
            let staff = pool[i].staff;
            eleven.push(Man { staff, name: known_name(staff), place, score: eye.judge.score_at(staff, place) });
        }
    }
    // the injured and banned who are as good as the weakest of them
    let lowest = eleven.iter().map(|m| m.score).fold(f64::MAX, f64::min);
    let mut missing = Vec::new();
    for staff in squad_players(club) {
        let hurt = !side.available(staff);
        if hurt || banned.contains(&staff) {
            let c = Candidate::new(staff);
            let best = places.iter().filter(|p| (**p == "GK") == unsafe { c.keeper() }).map(|p| unsafe { eye.quality(&c, p) }).fold(0.0, f64::max);
            if best >= lowest {
                missing.push((best, known_name(staff), if hurt { "injured" } else { "banned" }));
            }
        }
    }
    missing.sort_by(|a, b| b.0.total_cmp(&a.0));
    missing.truncate(4);
    let text = |at: usize| from_latin1(unsafe { core::slice::from_raw_parts(at as *const u8, c_string_len(at)) });
    let seen = Seen {
        club: text(club + club::SHORT_NAME),
        boss: if boss == 0 { "their manager".into() } else { known_name(boss) },
        shape, style: style(attacking, direct), level: level(strength(club) - strength(own)), eleven,
        missing: missing.into_iter().map(|m| (m.1, m.2)).collect(),
    };
    Some((full_name(scout), seen))
}

/// A line of text in an area's cell.
pub(super) unsafe fn cell(area: u32, column: u32, row: usize, flags: u32, font: u32, colour: [i32; 3], text: &str) {
    let text = CString::new(to_latin1(text)).unwrap_or_default();
    tel26_area_text([area, column, row as u32, 1, 0, flags, font, text_word(colour), text.as_ptr() as u32]);
}

/// An area with columns; style 1 plain, 2 a panel of the look.
pub(super) unsafe fn columns([x1, y1, x2, y2]: [i32; 4], weights: &[u8], rows: usize, style: u32) -> u32 {
    tel26_add_area(current_human_display(), [x1 as u32, y1 as u32, x2 as u32, y2 as u32, weights.len() as u32, weights.as_ptr() as u32, rows as u32, 0, style, 0, u32::MAX])
}

/// The background, the title "<name><end>" in the club's colours, the menu bar and a line under it; returns the colours.
pub(super) unsafe fn club_page(club: usize, end: &str, under: &str) -> (u32, u32) {
    exe::background_set_club_picture(club, 0, 0);
    let (mut fore, mut back) = (0, 0);
    exe::database_get_club_kit_colours(club, 1, &mut fore, &mut back);
    let name = core::slice::from_raw_parts((club + club::SHORT_NAME) as *const u8, c_string_len(club + club::SHORT_NAME));
    let title = CString::new([name, end.as_bytes()].concat()).unwrap_or_default();
    exe::screenmanager_add_screen_title(G_SCREEN_MANAGER, back, fore, title.as_ptr() as usize);
    exe::menubar_build(4, 0);
    let under = CString::new(to_latin1(under)).unwrap_or_default();
    exe::screenmanager_add_screen_subtitle(G_SCREEN_MANAGER, under.as_ptr() as usize, 1);
    (fore, back)
}

unsafe extern "C" fn scout_report_draw() {
    let (club, own) = (get_screen_param(0), own_club());
    let Some((by, r)) = (if own == 0 { None } else { seen(club, own) }) else {
        club_page(club, " Scout Report", "There is no one to write a report.");
        return tel26_back_next();
    };
    let (fore, back) = club_page(club, " Scout Report", &format!("{by} expects a {}", r.shape));
    const TOP: i32 = 0x8c;
    const BOTTOM: i32 = 0x21c;

    // the eleven in a list
    const LEFT: i32 = 0x6b;
    const RIGHT: i32 = 0x138;
    const ROW: i32 = 14;
    columns([LEFT, TOP, RIGHT, BOTTOM], &[1], 1, 2);
    let list = columns([LEFT + 4, TOP, RIGHT - 4, TOP + 12 * ROW], &[6, 17, 9], 12, 1);
    cell(list, 1, 0, 1, 1, GOLD, "Expected Eleven");
    for (k, man) in r.eleven.iter().enumerate() {
        cell(list, 0, k + 1, 0xc, 1, GOLD, man.place);
        let name = CString::new(to_latin1(&man.name)).unwrap_or_default();
        tel26_area_button([list, 1, k as u32 + 1, 1, 0, 1, 1, text_word(WHITE), name.as_ptr() as u32, 0x7d7, man.staff as u32]);
        let y = TOP + (k as i32 + 1) * ROW;
        picture_at([RIGHT - 0x3a, y + 2, RIGHT - 4, y + ROW - 2], &format!("stars:{},1", half_stars(man.score)));
    }

    // on the pitch
    let (x1, x2) = (0x13e, 0x221);
    picture_at([x1, TOP, x2, BOTTOM], "grass:");
    let places: Vec<&str> = r.eleven.iter().map(|m| m.place).collect();
    for (man, (across, down)) in r.eleven.iter().zip(places_on_pitch(&places)) {
        let (cx, cy) = (x1 + ((x2 - x1) as f32 * across) as i32, TOP + ((BOTTOM - TOP) as f32 * down) as i32);
        let left = (cx - 0x1e).clamp(x1 + 1, x2 - 0x3d);
        let shirt = if man.place == "GK" { (text_word([0x1c, 0x8c, 0x3c]), text_word([0x10, 0x20, 0x14])) } else { (back & 0xffff, fore & 0xffff) };
        picture_at([left, cy - 0x14, left + 0x3c, cy + 0x18], &format!("man:{}|{}|{}|{}|{}", shirt.0, shirt.1, man.place, man.score.clamp(0.0, 100.0).round(), man.name));
    }

    // what he says
    const TEXT: i32 = 0x226;
    const END: i32 = 0x309;
    columns([TEXT, TOP, END, BOTTOM], &[1], 1, 2);
    cell(columns([TEXT + 6, TOP, END - 4, TOP + 14], &[1], 1, 1), 0, 0, 1, 2, GOLD, "Scout's View");
    let mut y = TOP + 18;
    for part in words(&r) {
        for line in wrap(&part, pixels(TEXT + 6, END - 6), |t| unsafe { text_width(1, &to_latin1(t)) }) {
            if y + 10 <= BOTTOM {
                picture_at([TEXT + 6, y, END - 2, y + 10], &format!("rich:{line}"));
            }
            y += 10;
        }
        y += 6;
    }
    tel26_back_next();
}

/// What one of the staff says of two players: `now` and `future` their scores as he sees them, `edge` who he prefers in
/// what he looks at most, and that phrase.
fn opinion(who: &str, job: &str, [a, b]: [&str; 2], now: [f64; 2], future: [f64; 2], edge: Option<(usize, &str)>) -> String {
    let first = (now[1] > now[0]) as usize; // the better one
    let (better, worse) = ([a, b][first], [a, b][1 - first]);
    let gap = now[first] - now[1 - first];
    let mut text = format!("*{who}* ({job}): ") + &match gap {
        g if g < 2.0 => format!("there is little between *{a}* and *{b}*"),
        g if g < 6.0 => format!("*{better}* is a little better than *{worse}*"),
        _ => format!("*{better}* is clearly the better player"),
    };
    if future[1 - first] - future[first] > 2.0 {
        text += &format!(", but *{worse}* has more to come");
    } else if let Some((k, what)) = edge {
        let join = if k == first && gap >= 2.0 { "also" } else { "but" };
        text += &format!(", {join} {what} I would take *{}*", [a, b][k]);
    }
    text + "."
}

/// The three attributes of each speciality (`SPECIALITIES`) in the compare table, which is in the order of the alphabet.
const LOOKS_AT: [[usize; 3]; 4] = [[29, 10, 21], [11, 19, 17], [3, 8, 22], [9, 30, 28]];

/// What the assistant and the two sharpest coaches of the viewer's club say of two players; `values` their attributes as
/// the compare page shows them (0 not known).
pub(crate) unsafe fn opinions(players: [usize; 2], values: &[[i32; 31]; 2]) -> Vec<String> {
    let club = own_club();
    if !on(Opt::CompareReport) || club == 0 {
        return Vec::new();
    }
    let mut coaches: Vec<(usize, Judge)> = Vec::new();
    for k in 0..5 {
        let coach = read_usize(club + club::COACHES + 4 * k);
        if let Some(judge) = Judge::new(coach, false) {
            coaches.push((coach, judge));
        }
    }
    coaches.sort_by(|a, b| b.1.ability.total_cmp(&a.1.ability));
    coaches.truncate(2);
    let assistant = exe::database_get_club_assistant(club);
    let mut staff: Vec<(&str, usize, Judge)> = Judge::new(assistant, false).map(|j| ("assistant", assistant, j)).into_iter().collect();
    staff.extend(coaches.into_iter().filter(|c| c.0 != assistant).map(|(c, j)| ("coach", c, j)));

    let names = players.map(|p| unsafe { known_name(p) });
    let mut said = Vec::new();
    for (job, who, judge) in staff {
        let (mut now, mut future) = ([0.0; 2], [0.0; 2]);
        for (k, &p) in players.iter().enumerate() {
            let player = Staff(p).player().addr();
            let (ca, pa) = (read_i16(player + 5), read_i16(player + 7));
            let miss = |subject: u64, skill: f64| fixed_error(judge.id, unsafe { read_i32(p) }, subject) * (20.0 - skill).max(0.0) * 0.7;
            now[k] = score(p, ca) + miss(0, judge.ability);
            future[k] = score(p, grown(ca, pa, read_i16(p + staff::AGE))) + miss(1, judge.potential);
        }
        let record = Staff(who).non_player().addr();
        let skill = |k: usize| {
            let (at, converted, ..) = SPECIALITIES[k];
            unsafe { if converted { coaching(who, at) } else { read_i8(record + at) as f64 } }
        };
        let best = (0..4).max_by(|&a, &b| skill(a).total_cmp(&skill(b))).unwrap_or(0);
        let sum = |k: usize| LOOKS_AT[best].iter().map(|&i| values[k][i]).sum::<i32>();
        let known = LOOKS_AT[best].iter().all(|&i| values[0][i] > 0 && values[1][i] > 0);
        let edge = (known && (sum(0) - sum(1)).abs() >= 3).then(|| ((sum(1) > sum(0)) as usize, SPECIALITIES[best].2));
        said.push(opinion(&known_name(who), job, [&names[0], &names[1]], now, future, edge));
    }
    said
}

#[test]
fn he_says_who_to_watch_and_to_target() {
    let man = |name: &str, place, score| Man { staff: 0, name: name.into(), place, score };
    let mut r = Seen { club: "Ajax".into(), boss: "Bos".into(), shape: "4-4-2", style: style(15, 3), level: level(5.0), missing: Vec::new(),
        eleven: vec![man("Ay", "GK", 80.0), man("Bee", "DC", 50.0), man("Cee", "MC", 70.0), man("Dee", "FC", 78.0)] };
    let text = words(&r).join(" ");
    assert!(text.contains("*Ajax* should line up in a *4-4-2*") && text.contains("patient, attacking football") && text.contains("*stronger than us*"));
    assert!(text.contains("*Ay* (GK) and *Dee* (FC)") && text.contains("Their defence is the weakest part of the side, and *Bee* at DC"));
    r.missing.push(("Eff".into(), "injured"));
    assert!(words(&r).join(" ").ends_with("Missing: *Eff* (injured)."));
}

#[test]
fn the_staff_speak_their_mind() {
    let say = |now, future, edge| opinion("Kok", "coach", ["Asante", "Bos"], now, future, edge);
    assert_eq!(say([70.0, 60.0], [70.0, 80.0], None), "*Kok* (coach): *Asante* is clearly the better player, but *Bos* has more to come.");
    assert_eq!(say([60.0, 60.5], [60.0, 60.0], Some((1, "on the ball"))), "*Kok* (coach): there is little between *Asante* and *Bos*, but on the ball I would take *Bos*.");
    assert_eq!(say([70.0, 60.0], [70.0, 60.0], Some((0, "in attitude"))), "*Kok* (coach): *Asante* is clearly the better player, also in attitude I would take *Asante*.");
}
