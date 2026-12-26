use super::*;
use cm0102_base::hd;

// The squad's positions view as a table (option `SquadTable`): two columns of players, each with his position, ability in
// stars, average rating, condition, goals and appearances. All of a player's values are one picture widget
// ("squad:AM/F|RLC|7|7.11|98%|3|12"), so a network client draws the same.

type Colour = [i32; 3];

/// The widths of the cells of two players: slot, status, name, values.
pub(crate) static SQUAD_WIDTHS: [u8; 8] = [4, 3, 17, 33, 4, 3, 17, 33];
/// Where each value's column ends, in percent of the cell, and its head.
const COLUMNS: [(i32, &str); 6] = [(26, "Pos"), (45, "CA"), (59, "Av R"), (73, "Cond"), (85, "Gls"), (100, "Apps")];
/// The text that draws the heads; another club's has no condition.
pub(crate) const SQUAD_HEADS: &core::ffi::CStr = c"squad:heads";
pub(crate) const SQUAD_HEADS_OTHER: &core::ffi::CStr = c"squad:others";

/// The squad list's status codes (`get_player_status_code`; 8 is 6 and 9 is 7 too): the badge's colour, whether its text
/// is dark, what it means. In the legend's order.
const STATUSES: [(i32, &str, Colour, bool, &str); 21] = [
    (6, "Inj", [0xdc, 0x26, 0x26], false, "injured"),
    (5, "Sus", [0x0b, 0x0b, 0x0c], false, "suspended"), // (red letters on black, as a red card)
    (0xa, "Yel", [0xfa, 0xcc, 0x15], true, "one card from a ban"),
    (0x16, "Tir", [0xf5, 0x9e, 0x0b], true, "tired"),
    (0x15, "Abs", [0x25, 0x63, 0xeb], false, "away on international duty"),
    (3, "Ine", [0x47, 0x55, 0x69], false, "ineligible"),
    (2, "Cup", [0x94, 0xa3, 0xb8], true, "ineligible for the cup match"),
    (1, "Wpm", [0x0e, 0x74, 0x90], false, "work permit"),
    (7, "Fgn", [0xa1, 0x62, 0x07], false, "foreigner (foreign player rule)"),
    (0x13, "Unh", [0x7f, 0x1d, 0x1d], false, "unhappy"),
    (0x11, "Ret", [0x57, 0x53, 0x4e], false, "retiring"),
    (0xe, "Lst", [0x7c, 0x3a, 0xed], false, "transfer listed"),
    (0xd, "Req", [0xc2, 0x41, 0x0c], false, "asked for a transfer"),
    (0xb, "Bid", [0x15, 0x80, 0x3d], false, "a bid received"),
    (0xc, "Wnt", [0x10, 0xb9, 0x81], true, "wanted by another club"),
    (0x18, "Trn", [0x0f, 0x76, 0x6e], false, "transfer agreed"),
    (0x14, "Fut", [0x43, 0x38, 0xca], false, "moves at a later date"),
    (0xf, "Loa", [0xa2, 0x1c, 0xaf], false, "on loan"),
    (0x12, "Bos", [0xdb, 0x27, 0x77], false, "free at the end of his contract"),
    (0x10, "Ctr", [0x03, 0x69, 0xa1], false, "contract talks"),
    (0x17, "Sct", [0x4d, 0x7c, 0x0f], false, "scouted by you"),
];

/// The colours of a status code's badge and of its text.
fn badge(status: i32) -> Option<(Colour, Colour)> {
    let status = match status {
        8 => 6,
        9 => 7,
        s => s,
    };
    STATUSES.iter().find(|s| s.0 == status).map(|s| (s.2, if s.0 == 5 { [0xf8, 0x51, 0x51] } else if s.3 { [0x11, 0x18, 0x27] } else { [0xff; 3] }))
}

/// The squad list's look: status badges, the best three, fitness beside the positions.
pub(crate) fn squad_look_on() -> bool {
    on(Opt::ModernLook) || on(Opt::SquadTable)
}

/// The current and potential ability are shown in stars.
pub(crate) fn ability_stars_shown() -> bool {
    on(Opt::AbilityStars) && !on(Opt::HideAbility)
}

/// A club's three best players, by what they can do where they play best (no one's eye in it).
pub(crate) unsafe fn best_three(club: usize) -> Vec<usize> {
    let mut squad: Vec<(f64, usize)> = (0..50)
        .map(|k| Club(club).squad(k))
        .filter(|&s| {
            let p = Staff(s);
            !p.is_null() && !p.player().is_null() && (p.club_job().addr() == club || p.national_job().addr() == club)
        })
        .map(|s| (super::scout_stars::score(s, Staff(s).player().current_ability()), s))
        .collect();
    squad.sort_by(|a, b| b.0.total_cmp(&a.0));
    squad.into_iter().take(3).map(|s| s.1).collect()
}

/// A star player's name as the list has it, for the star drawn after it; empty for another.
unsafe fn star_name(player: Staff, star: bool) -> Vec<u8> {
    let mut name = [0u8; 0xc8];
    if star {
        exe::database_format_staff_name(player.addr(), name.as_mut_ptr() as usize, 0xc8, 4);
    }
    name.into_iter().take_while(|&c| c != 0).collect()
}

/// The text of a position cell with the player's condition at its right (the list without the table).
pub(crate) unsafe fn squad_fit_text(player: Staff, club: usize, star: bool) -> std::ffi::CString {
    let mut out = [0u8; 0x7d0];
    let at = out.as_mut_ptr() as usize;
    squad_positions(player.player().addr(), at, 0x7d0);
    let positions = core::slice::from_raw_parts(at as *const u8, c_string_len(at)).trim_ascii();
    let own = exe::human_manager_current_controls_club(club, 0, 1) != 0;
    let condition = if own { format!("{}%", exe::injury_get_condition(read_usize(G_INJURY), player, 1) as i32) } else { String::new() };
    let text = [b"squad:fit|", positions, b"|", condition.as_bytes(), b"|", &star_name(player, star)].concat();
    std::ffi::CString::new(text).unwrap_or_default()
}

const LINE: Colour = [0x34, 0x38, 0x40];
const GREY: Colour = [0x8a, 0x90, 0x98];

/// Appearances as one number: "25 (10)", starts and as a substitute, is 35; anything else as it is.
fn all_apps(text: &str) -> String {
    let sum: u32 = text.split(|c: char| !c.is_ascii_digit()).filter_map(|p| p.parse::<u32>().ok()).sum();
    if text.contains(|c: char| c.is_ascii_digit()) { sum.to_string() } else { text.trim().to_string() }
}

/// The text of a player's value cell; the condition only for a club a human runs.
pub(crate) unsafe fn squad_table_text(player: Staff, club: usize, star: bool) -> std::ffi::CString {
    let sheet = player.player().addr();
    let mut out = [0u8; 0x7d0];
    let at = out.as_mut_ptr() as usize;
    let read = || core::slice::from_raw_parts(at as *const u8, c_string_len(at)).trim_ascii().iter().map(|&c| c as char).collect::<String>();
    squad_positions(sheet, at, 0x7d0);
    let positions = read();
    let (role, sides) = positions.rsplit_once(' ').unwrap_or((&positions, ""));
    let stat = |field: u32| {
        squad_stat(sheet, 6, field, at);
        read()
    };
    let (goals, apps, rating) = (stat(2), all_apps(&stat(1)), stat(0x11));
    let own = exe::human_manager_current_controls_club(club, 0, 1) != 0;
    let condition = if own { format!("{}%", exe::injury_get_condition(read_usize(G_INJURY), player, 1) as i32) } else { String::new() };
    let halves = if ability_stars_shown() { ((read_i16(sheet + player_sheet::CURRENT_ABILITY) as i32).clamp(0, 200) + 10) / 20 } else { 0 };
    let text = [format!("squad:{role}|{sides}|{halves}|{rating}|{condition}|{goals}|{apps}|").into_bytes(), star_name(player, star)].concat();
    std::ffi::CString::new(text).unwrap_or_default()
}

/// The option, on a screen with room for it (at 800 x 600 the game's own list).
pub(crate) fn squad_table_on() -> bool {
    on(Opt::SquadTable) && unsafe { display_coords_scaled() }
}

/// How far a name of the squad table stands from the status badge before it (option `CalmLook`).
const NAME_INDENT: i32 = 5;

pub(crate) unsafe fn squad_name_indent(item: usize) -> i32 {
    use display_item as d;
    let area = read_i16(item + d::AREA);
    if area == -1 || !on(Opt::CalmLook) || !squad_table_on() || read_u8(item + d::TEXT) == 0 || !matches!(read_i32(item + guio_more::COLUMN), 2 | 6) {
        return 0;
    }
    let a = guio_area_of(item, area);
    let own = read_u8(a + area_fields::COLUMN_COUNT) == 8 && (0..8).all(|k| read_u8(a + area_fields::COLUMN_WEIGHTS + k) == SQUAD_WIDTHS[k]);
    if own { NAME_INDENT } else { 0 }
}

/// The colours of a status cell ("Inj", "Wnt" ...) and of its text by its code; none keeps the game's.
pub(crate) unsafe fn squad_status_colour(status: i32) -> Option<(u32, u32)> {
    badge(status).filter(|_| squad_look_on()).map(|(colour, ink)| (text_word(colour), text_word(ink)))
}

/// The colour of a name in the squad list: a player out on loan or gone (in the club's list, at another club now) in
/// violet, one on loan here in teal; else `colour`, the game's.
pub(crate) unsafe fn squad_name_colour(player: Staff, club: usize, colour: u32) -> u32 {
    if !on(Opt::ModernLook) {
        return colour;
    }
    let job = player.club_job().addr();
    if job != club && player.national_job().addr() != club {
        // (no club at all: released, no loan)
        return if job != 0 { text_word([0xb8, 0xa4, 0xe8]) } else { colour };
    }
    let loan = exe::contract_manager_get_loan_contract(read_usize(G_CONTRACT_MANAGER), player);
    if loan != 0 && read_u32(loan + contract::CLUB) == read_u32(club) { text_word([0x6e, 0xd6, 0xc4]) } else { colour }
}

/// Draws a player's values, or the heads above them, in their columns; false for another text.
pub(crate) unsafe fn squad_drawing(text: &[u8], [x1, y1, x2, y2]: [i32; 4]) -> bool {
    let Some(values) = text.strip_prefix(b"squad:") else { return false };
    let end = |k: usize| if k == 0 { x1 } else { x1 + (x2 - x1) * COLUMNS[k - 1].0 / 100 };
    let centred = |k: usize, font: usize, colour: Colour, text: &[u8]| {
        let left = (end(k) + end(k + 1) - text_width(font, text)) / 2;
        text_line([left, y1, left + 0x100, y2], font, colour, text);
    };
    if values == b"heads" || values == b"others" {
        let shown = |k: usize| !(k == 1 && !ability_stars_shown()) && !(k == 3 && values == b"others");
        for (k, (_, head)) in COLUMNS.iter().enumerate().filter(|(k, _)| shown(*k)) {
            centred(k, 1, GREY, head.as_bytes());
        }
        return true;
    }
    if values == b"legend" {
        legend([x1, y1, x2, y2]);
        return true;
    }
    let values: Vec<&[u8]> = values.split(|&c| c == b'|').collect();
    let w = x2 - x1;
    if let &[b"fit", positions, condition, name] = &values[..] {
        // (the number and the name are left of this cell: 5 and 30 to its 16 in the list's columns)
        star_row([x1 - w * (6 + 5 + 30) / 16, x1 - w * 30 / 16, x1, x2], [y1, y2], name);
        let wide = text_width(1, condition);
        let font = if text_width(3, positions) + wide + 8 > w { 1 } else { 3 };
        text_line([x1 + 2, y1, x2 - wide - 4, y2], font, GOLD, positions);
        let percent = core::str::from_utf8(condition).ok().and_then(|v| v.trim_end_matches('%').parse().ok()).unwrap_or(0);
        text_line([x2 - wide - 2, y1, x2 + 8, y2], 1, condition_colour(percent), condition);
        return true;
    }
    let &[role, sides, halves, rating, condition, goals, apps, name] = &values[..] else { return false };
    star_row([x1 - w * (4 + 3 + 17) / 33, x1 - w * 17 / 33, x1, x2], [y1, y2], name);
    let number = |v: &[u8]| core::str::from_utf8(v).ok().and_then(|v| v.trim_end_matches('%').trim().parse::<f32>().ok());
    paint_shape([x1, y1, x2, y2], true, |x, y| {
        let thin = hd::thin();
        (LINE, (y > y2 as f32 + 0.5 - thin || (0..=6).any(|k| (x - end(k) as f32).abs() < thin / 2.0)) as i32 as f32)
    });
    let small = text_width(1, sides);
    // a long role, "SW/D/DM", in the small size: the sides stay clear of it
    let font = if text_width(3, role) + small + 16 > end(1) - x1 { 1 } else { 3 };
    text_line([x1 + 8, y1, end(1), y2], font, GOLD, role);
    text_line([end(1) - 6 - small, y1, end(1) + 0x40, y2], 1, [0xd8, 0xdc, 0xe2], sides);
    let halves = number(halves).unwrap_or(0.0) as i32;
    if halves > 0 {
        let size = ((y2 - y1) * 55 / 100).min((end(2) - end(1) - 24) / 5);
        let y = (y1 + y2 - size) / 2;
        drawing_of_text(format!("stars:{halves},1").as_bytes(), [end(1) + 6, y, end(2) - 2, y + size + 1]);
    }
    let shade = match number(rating) {
        None => GREY,
        Some(v) if v >= 7.5 => [0x4c, 0xc0, 0x7a],
        Some(v) if v >= 7.0 => GOLD,
        Some(_) => [0xd8, 0xdc, 0xe2],
    };
    centred(2, 3, shade, rating);
    let shade = condition_colour(number(condition).unwrap_or(0.0) as i32);
    centred(3, 3, shade, condition);
    centred(4, 3, [0xd8, 0xdc, 0xe2], goals);
    centred(5, 3, [0xd8, 0xdc, 0xe2], apps);
    true
}

/// A star player (`name` not empty): his row a little gold, from `left`, and a gold star after his name, which starts
/// at `from` in the cell that ends at `to`.
unsafe fn star_row([left, from, to, right]: [i32; 4], [y1, y2]: [i32; 2], name: &[u8]) {
    if name.is_empty() {
        return;
    }
    paint([left, y1, right, y2], |_, _| (GOLD, 0.14));
    let size = (y2 - y1) * 7 / 10;
    let from = if on(Opt::CalmLook) && squad_table_on() { from + NAME_INDENT } else { from };
    let x = (from + text_width(if on(Opt::BiggerText) { 4 } else { 3 }, name) + 8).min(to - size - 1);
    let (y, radius) = ((y1 + y2 - size) / 2, size as f32 / 2.0);
    let (cx, cy) = (x as f32 + radius - 0.5, y as f32 + radius - 0.5);
    paint_shape([x, y, x + size, y + size], false, |px, py| (GOLD, sixteen(px, py, |x, y| in_star((x - cx) / radius, (y - cy) / radius))));
}

/// The panel with every status code and what it means, in three columns (two where those do not fit).
unsafe fn legend([x1, y1, x2, y2]: [i32; 4]) {
    paint_shape([x1, y1, x2, y2], true, |x, y| {
        let two = 2.0 * hd::thin() - 0.5;
        let edge = x < x1 as f32 + two || x > x2 as f32 - two || y < y1 as f32 + two || y > y2 as f32 - two;
        (if edge { LINE } else { [0x1d, 0x21, 0x27] }, 1.0)
    });
    let tag = STATUSES.iter().map(|s| text_width(1, s.1.as_bytes())).max().unwrap_or(30) + 14;
    let widest = STATUSES.iter().map(|s| text_width(1, s.4.as_bytes())).max().unwrap_or(200) + tag + 24;
    let columns = if widest * 3 <= x2 - x1 - 24 { 3 } else { 2 };
    let lines = (STATUSES.len() as i32 + columns - 1) / columns;
    let row = ((y2 - y1 - 16) / lines).clamp(12, 40);
    for (k, s) in STATUSES.iter().enumerate() {
        let (x, y) = (x1 + 12 + k as i32 / lines * ((x2 - x1 - 24) / columns), y1 + 8 + k as i32 % lines * row);
        let (colour, ink) = badge(s.0).unwrap_or((GREY, [0xff; 3]));
        paint([x, y + 1, x + tag, y + row - 2], |_, _| (colour, 1.0));
        let left = x + (tag - text_width(1, s.1.as_bytes())) / 2;
        text_line([left, y + 1, x + tag + 8, y + row - 2], 1, ink, s.1.as_bytes());
        text_line([x + tag + 10, y + 1, x + widest, y + row - 2], 1, [0xd8, 0xdc, 0xe2], s.4.as_bytes());
    }
}

#[test]
fn every_status_has_a_badge_of_its_own() {
    for code in (1..=0x18).filter(|&c| c != 4) {
        assert!(badge(code).is_some(), "{code}");
    }
    assert!(STATUSES.iter().enumerate().all(|(k, a)| STATUSES[..k].iter().all(|b| a.2 != b.2 && a.0 != b.0)));
}

#[test]
fn appearances_add_up() {
    assert_eq!(["25 (10)", "0 (1)", "13", "-"].map(all_apps), ["35", "1", "13", "-"]);
}
