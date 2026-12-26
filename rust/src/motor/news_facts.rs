use super::cmui::form;
use super::match_card::{league_place, ordinal, season_results};
use super::*;
use std::ffi::CString;

// Under a short story of the inbox (option `NewsFacts`): facts about its subject, the first player it links, else the
// first club. Ordinary text cells and the "form:" pills, so a network client gets them from the host as they are.

/// The height of a row in the 800 x 600 layout.
const ROW: i32 = 18;

const GOLD: [i32; 3] = [0xe0, 0xb8, 0x50];
const MUTED: [i32; 3] = [0x9a, 0xa4, 0xb4];
const LIGHT: [i32; 3] = [0xe4, 0xe7, 0xeb];

unsafe fn string(at: usize) -> Vec<u8> {
    core::slice::from_raw_parts(at as *const u8, c_string_len(at)).to_vec()
}

/// The facts about a player, a line each; an unknown value has no line.
unsafe fn player(staff: usize) -> Vec<(&'static str, Vec<u8>)> {
    let s = Staff(staff);
    let club = s.club_job().addr();
    let mut lines: Vec<(&'static str, Vec<u8>)> = Vec::new();
    let mut add = |label: &'static str, value: Vec<u8>| {
        if !value.is_empty() {
            lines.push((label, value));
        }
    };
    if club != 0 {
        add("Club", string(club + club::SHORT_NAME));
    }
    let age = s.age() as i8;
    if age > 0 {
        add("Age", age.to_string().into_bytes());
    }
    add("Position", cmui::positions_text(staff));
    // value and contract end as the profile's strip writes them
    let mut text = [0u8; 0xc8];
    let at = text.as_mut_ptr() as usize;
    let written = |b: &[u8; 0xc8]| b.iter().copied().take_while(|&c| c != 0).collect::<Vec<u8>>();
    if s.value() as i32 > 0 {
        exe::cash_format_money(at, 0xc8, exe::cash_get_display_amount(&(s.value() as u32), 6), 6);
        add("Value", written(&text));
    }
    let contract = Contract(exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), s));
    if !contract.is_null() && read_i16(contract.addr() + contract::CONTRACT_EXPIRES + 2) > 1900 {
        text = [0; 0xc8];
        date_get_numeric_date_string((contract.addr() + contract::CONTRACT_EXPIRES) as *const GameDate, at, 0xc8, 0xff);
        add("Contract ends", written(&text));
    }
    // the condition only of the manager's own players, as in the squad list
    if club != 0 && exe::human_manager_current_controls_club(club, 0, 1) != 0 {
        let injured = exe::injury_get_player_injury_status(read_usize(G_INJURY), staff) == 2;
        let fit = exe::injury_get_condition(read_usize(G_INJURY), staff, 1) as i32;
        add("Condition", if injured { b"Injured".to_vec() } else { format!("{fit}%").into_bytes() });
    }
    // this season, all senior club games
    let apps = challenge::season_stat(staff, 6, 1) as i32;
    if apps > 0 {
        add("Appearances", apps.to_string().into_bytes());
        add("Goals", (challenge::season_stat(staff, 6, 2) as i32).to_string().into_bytes());
        let rating = challenge::season_stat(staff, 6, 0x11);
        if rating > 0.0 {
            add("Average rating", format!("{rating:.2}").into_bytes());
        }
    }
    lines
}

/// The next match within two months: "Dunmere (home), 4 Jan 2002".
unsafe fn next_match(club: usize) -> Option<Vec<u8>> {
    let index = read_i32(club);
    let (day, year) = (read_i16(G_CURRENT_DATE) as i32, read_i16(G_CURRENT_DATE + 2) as i32);
    let end = if day + 60 >= 365 { (day + 60 - 365, year + 1) } else { (day + 60, year) };
    let f = form::fixtures(index, (day, year), end).into_iter().find(|f| f.score.is_none() && !form::comp_name(f.comp).starts_with(b"Reserve"))?;
    let home = f.home == index;
    let other = if home { f.away } else { f.home };
    if other < 0 {
        return None;
    }
    let when = cmui::day_text(f.date.1 * 366 + f.date.0);
    Some([string(club_at(other as isize).addr() + club::SHORT_NAME), format!(" ({}), {when}", if home { "home" } else { "away" }).into_bytes()].concat())
}

/// The facts about a club; the line "Last five" holds the letters of its pills, the oldest first.
unsafe fn club_lines(club: usize) -> Vec<(&'static str, Vec<u8>)> {
    let mut lines = Vec::new();
    let national = exe::database_is_national_team(club) != 0;
    let division = if national { 0 } else { read_usize(club + club::DIVISION) };
    if division != 0 {
        let mut league = string(division + competition::SHORT_NAME);
        if let Some((place, teams)) = league_place(club) {
            league.extend(format!(", {} of {teams}", ordinal(place)).into_bytes());
        }
        lines.push(("League", league));
    }
    let mut last: Vec<char> = season_results(read_i32(club), 5).iter().map(|r| r.letter()).collect();
    last.reverse();
    if !last.is_empty() {
        lines.push(("Last five", last.iter().collect::<String>().into_bytes()));
    }
    if let Some(next) = next_match(club) {
        lines.push(("Next match", next));
    }
    let manager = exe::database_get_club_manager(club);
    if manager != 0 {
        lines.push(("Manager", cmui::staff_name(manager)));
    }
    lines
}

/// Draws the facts of the story's subject in the room between `from` (where its text ends) and `to`, against the
/// bottom; nothing when they do not fit.
pub(crate) unsafe fn draw(story: &news_story::Story, left: i32, from: i32, to: i32) {
    if !on(Opt::NewsFacts) {
        return;
    }
    let (person, club) = story.subject();
    // (a player's lines side by side in two columns, a club's long ones under each other)
    let (name, lines, across, weights): (_, _, usize, &[u8]) = if person != 0 {
        (cmui::staff_name(person), player(person), 2, &[3, 4, 3, 4])
    } else if club != 0 {
        (string(club + club::SHORT_NAME), club_lines(club), 1, &[1, 5])
    } else {
        return;
    };
    let rows = 1 + lines.len().div_ceil(across);
    let top = to - rows as i32 * ROW - 2;
    if lines.is_empty() || top < from {
        return;
    }
    let right = 0x306;
    let area = |y: i32, high: i32, weights: &[u8], rows: usize| {
        tel26_add_area(current_human_display(), [left as u32, y as u32, right as u32, (y + high) as u32, weights.len() as u32, weights.as_ptr() as u32, rows as u32, 0, 1, 0, u32::MAX])
    };
    let font = if read_i32(SCREEN_WIDTH) >= 1280 { 2 } else { 1 };
    let put = |area: u32, col: usize, row: usize, colour: [i32; 3], text: &[u8]| {
        let text = CString::new(text).unwrap_or_default();
        tel26_area_text([area, col as u32, row as u32, 0, 0, 1, font, text_word(colour), text.as_ptr() as u32]);
    };
    let head = area(top, ROW, &[1], 1);
    put(head, 0, 0, GOLD, &name);
    let table = area(top + ROW, (rows as i32 - 1) * ROW, weights, rows - 1);
    for k in 0..(rows - 1) * across {
        let (col, row) = (k % across * 2, k / across);
        let (label, value) = lines.get(k).map_or(("", &b""[..]), |l| (l.0, &l.1[..]));
        put(table, col, row, MUTED, label.as_bytes());
        put(table, col + 1, row, LIGHT, if label == "Last five" { b"" } else { value });
    }
    // the last five as pills, in the value's column (a club's table: one column of 1 to 5)
    if let Some(k) = lines.iter().position(|l| l.0 == "Last five") {
        let x = left + (right - left) / 6 + 4;
        let y = top + ROW + k as i32 * ROW + 2;
        let text = CString::new([b"form:", &lines[k].1[..]].concat()).unwrap_or_default();
        picture_item([x, y, x + 0x3c, y + 0xd].map(|v| v as usize), text.as_ptr() as usize);
    }
}
