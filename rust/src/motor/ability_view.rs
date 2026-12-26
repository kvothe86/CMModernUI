//! The "Ability" view of the player search and of the squad (option `AbilityStars`), in the View menu: age, position and
//! the current and potential ability in stars; its heads sort. For the game the search's view is Other with a bit of our
//! own, the squad's Selection Info with one.
use super::*;

/// The squad view's bits: Ability (with Selection Info's 0x1000), and the status legend open over the list.
pub(crate) const SQUAD_BIT: u32 = 0x2000;
pub(crate) const LEGEND_BIT: u32 = 0x4000;
/// The sort bits of the Ability view's "Current" and "Potential": those of Morale and Condition, which it does not show.
pub(crate) const SQUAD_BY_CURRENT: u32 = 0x100;
pub(crate) const SQUAD_BY_POTENTIAL: u32 = 0x200;
/// The list's columns: number, status, name, position, age, current, potential, value.
pub(crate) const SQUAD_WEIGHTS: [u8; 13] = [5, 5, 0x18, 0xe, 6, 0x10, 0x10, 0, 0, 0, 0, 0, 0xa];

pub(crate) fn squad_shown(view: u32) -> bool {
    ability_stars_shown() && view & (SQUAD_BIT | 0x1000) == SQUAD_BIT | 0x1000
}

/// The squad's view after a click on an item of its View menu (`bit`) or on the legend's "?", and whether that is all
/// there is to it; the game's own views go on from the view without our bits.
fn squad_view(view: u32, bit: u32) -> (u32, bool) {
    match bit {
        LEGEND_BIT => (view ^ LEGEND_BIT, true),
        SQUAD_BIT => (view & !(0x103f | LEGEND_BIT) | 0x1000 | SQUAD_BIT, true),
        0x800 => (view & !LEGEND_BIT, false), // (Penalty Takers comes and goes over any view)
        _ => (view & !(SQUAD_BIT | LEGEND_BIT), false),
    }
}

/// The squad tab's click, before the game's: the Ability item and the "?" are ours (Some: the screen's answer).
pub(crate) unsafe fn squad_click(widget: u32) -> Option<i32> {
    if widget as i16 == -1 || get_screen_param(4) as u8 != 1 {
        return None;
    }
    let mut id = exe::display_get_widget_id(current_human_display(), widget);
    if id == 0 {
        id = read_u16(G_CURRENT_COMMAND_ID);
    }
    let bit = club_screen_data(widget);
    if id != 7 || bit == 0 {
        return None;
    }
    let (view, ours) = squad_view(get_screen_param(7) as u32, bit);
    set_screen_param(7, view as usize);
    ours.then_some(-11)
}

unsafe fn squad_ability(entry: usize, at: usize) -> i32 {
    let player = Staff(read_usize(entry)).player().addr();
    if player == 0 { -1 } else { read_i16(player + at) as i32 }
}

/// The squad list's orders by current and by potential ability, the best first.
pub(crate) unsafe extern "C" fn squad_by_current(a: usize, b: usize) -> i32 {
    (squad_ability(b, CURRENT) - squad_ability(a, CURRENT)) * 2 + (squad_ability(b, POTENTIAL) - squad_ability(a, POTENTIAL)).signum()
}

pub(crate) unsafe extern "C" fn squad_by_potential(a: usize, b: usize) -> i32 {
    (squad_ability(b, POTENTIAL) - squad_ability(a, POTENTIAL)) * 2 + (squad_ability(b, CURRENT) - squad_ability(a, CURRENT)).signum()
}

/// A player's current (column `col`, green) and potential (the next, gold) ability as stars, for a squad row.
pub(crate) unsafe fn squad_cells(t: &SquadTab, area: u32, player: usize, col: i32, row: i32) {
    let sheet = Staff(player).player().addr();
    if !ability_stars_shown() || sheet == 0 {
        return;
    }
    for (k, at, gold) in [(0, CURRENT, 0), (1, POTENTIAL, 1)] {
        let halves = ((read_i16(sheet + at) as i32).clamp(0, 200) + 10) / 20;
        let text = std::ffi::CString::new(format!("stars:{halves},{gold}")).unwrap_or_default();
        t.text(area, col + k, row, PICTURE, 0, 1, 1, 0, text.as_ptr() as usize);
    }
}

#[test]
fn the_squad_view_bits() {
    assert_eq!(squad_view(0x41, SQUAD_BIT), (0x3040, true));
    assert_eq!(squad_view(0x3040, 1), (0x1040, false));
    assert_eq!(squad_view(0x3040, LEGEND_BIT), (0x7040, true));
    assert_eq!(squad_view(0x7040, 0x800), (0x3040, false));
}

pub(crate) const BIT: u32 = 0x4000;
pub(crate) const WIDTHS: [u8; 13] = [6, 5, 0x16, 0x10, 5, 0xe, 0, 0xd, 0xd, 0, 0, 0, 0xa];

pub(crate) unsafe fn shown() -> bool {
    on(Opt::AbilityStars) && read_u32(read_usize(FINDER_VIEW_FLAGS)) & (BIT | 0x20) == BIT | 0x20
}

/// The View menu's "Other", then "Ability": the one that shows is ticked.
pub(crate) unsafe fn menu(area: u32) {
    let ability = shown();
    let flags = read_usize(FINDER_VIEW_FLAGS);
    let was = read_u32(flags);
    if ability {
        write_u32(flags, was & !0x20);
    }
    finder_view_option(0xa7e6c0, 0x20, area); // "  Other"
    write_u32(flags, was);
    if on(Opt::AbilityStars) {
        finder_entry(if ability { 0x2002 } else { 2 }, true, c"  Ability".as_ptr() as usize, 0x12, BIT, area);
    }
}

pub(crate) unsafe fn heads(area: u32) {
    for (col, text, align, sort) in [(3, c"   Club", 1, 8), (4, c"Age", 0xc, 0x2000), (5, c"   Position", 1, 0x40), (7, c"Current", 0xc, 0x10000), (8, c"Potential", 0xc, 0x20000)] {
        if col >= 7 && on(Opt::HideAbility) {
            continue;
        }
        copy_text(JOB_TEXT as *mut u8, text.as_ptr() as *const u8);
        finder_header(area, col, align, sort);
    }
}

pub(crate) unsafe fn cells(r: &FinderRow) {
    let format = finder_format();
    let left = [1, 0, 1, 2];
    if r.club != 0 {
        format(JOB_TEXT, 0x987ff0usize, r.club + club::SHORT_NAME); // "  %s"
        finder_cell_button(r, 3, left, job_colour(JOB_COLOUR_BDE8), JOB_TEXT, 0x7d5, r.club);
    } else {
        finder_lang()(JOB_TEXT, 0xa7e06cusize); // "  No Club"
        finder_cell(r, 3, left, job_colour(JOB_COLOUR_BDE8), JOB_TEXT);
    }
    format(JOB_TEXT, 0x98806cusize, read_i8(r.person + staff::AGE) as i32); // "%d"
    finder_cell(r, 4, [1, 0, 0xc, 2], job_colour(JOB_COLOUR_BDE8), JOB_TEXT);
    let player = read_usize(r.person + staff::PLAYER);
    if player == 0 {
        return;
    }
    let mut positions = [0u8; 0xc8];
    database_format_player_positions(player, positions.as_mut_ptr() as usize, 0xc8, 1);
    format(JOB_TEXT, 0x987ff0usize, positions.as_ptr() as usize); // "  %s"
    finder_cell(r, 5, left, job_colour(JOB_COLOUR_BDD4), JOB_TEXT);
    for (col, at, gold) in [(7, CURRENT, 0), (8, POTENTIAL, 1)].into_iter().filter(|_| !on(Opt::HideAbility)) {
        let halves = ((read_i16(player + at) as i32).clamp(0, 200) + 10) / 20;
        let text = std::ffi::CString::new(format!("stars:{halves},{gold}")).unwrap_or_default();
        finder_cell(r, col, [PICTURE, 0, 1, 1], 0, text.as_ptr() as usize);
    }
}

const CURRENT: usize = 5; // of a player record
const POTENTIAL: usize = 7;

/// The order of a click on the view's "Current" or "Potential", the best first; None for the game's own.
pub(crate) unsafe fn comparer(sort: u32) -> Option<usize> {
    match sort & 0x3fff_ffff {
        0x10000 if shown() => Some(by_current as *const () as usize),
        0x20000 if shown() => Some(by_potential as *const () as usize),
        _ => None,
    }
}

/// The ability at `at` of a result's player, -1 for a person who is none.
unsafe fn ability(entry: usize, at: usize) -> i32 {
    let player = read_usize(search_result_person(entry).addr() + staff::PLAYER);
    if player == 0 { -1 } else { read_i16(player + at) as i32 }
}

unsafe extern "C" fn by_current(a: usize, b: usize) -> i32 {
    ability(b, CURRENT) - ability(a, CURRENT)
}

unsafe extern "C" fn by_potential(a: usize, b: usize) -> i32 {
    ability(b, POTENTIAL) - ability(a, POTENTIAL)
}
