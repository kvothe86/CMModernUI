use super::*;
use core::sync::atomic::{AtomicU8, Ordering::Relaxed};
use std::ffi::CString;

// The three panels under a player's attributes (option `ProfilePanels`): his reputation, his status (form, morale and
// condition, which leave the table above) and his positions. All of it is widgets, so a network client shows the same.

/// The height the panels need.
pub(crate) const PANELS_HEIGHT: i32 = 70;

/// The buttons of the profile: the positions panel's view (the value: 0 Positions, 1 Radar, 2 Growth) and More / Less.
pub(crate) const PROFILE_VIEW_BUTTON: u32 = 0x5d10;
pub(crate) const PROFILE_DETAILS_BUTTON: u32 = 0x5d11;

/// The view each human has picked, kept while he goes through the players.
static VIEWS: [AtomicU8; 16] = [const { AtomicU8::new(0) }; 16];

unsafe fn view() -> &'static AtomicU8 {
    &VIEWS[read_i16(G_SCREEN_MANAGER_CURRENT_SLOT) as usize & 15]
}

/// A click on one of them; false for any other widget.
pub(crate) unsafe fn profile_button_click(id: u32, value: u32) -> bool {
    match id {
        PROFILE_VIEW_BUTTON => view().store(value.min(2) as u8, Relaxed),
        PROFILE_DETAILS_BUTTON => crate::options::set(Opt::ProfileDetails as usize, !on(Opt::ProfileDetails)),
        _ => return false,
    }
    true
}

/// Where the panels do not fit above the season's table (small screens): the button More / Less at the right of the
/// positions line, and whether the panels take the table's place (option `ProfileDetails`). `top` and `bottom` are what
/// the screen has left before that table.
pub(crate) unsafe fn profile_details(s: Staff, tab: i32, mode: i32, top: i32, bottom: i32) -> bool {
    // the cases that show the attribute table (`staff_screens_draw_profile_tab`)
    let attributes = tab == 1 && s.job_for_club() != 2 && read_i32(s.addr()) < read_i32(G_STAFF_COUNT) - 0x10
        && (mode == 0 || mode == 2 && exe::scout_manager_find_club_search_entry(read_usize(G_SCOUT_MANAGER), s) == 0);
    if !on(Opt::ProfilePanels) || !attributes {
        return false;
    }
    let height = exe::font_get_height(2);
    let below = top + 12 * height + 4;
    if bottom - 5 - 7 * height - below >= PANELS_HEIGHT || bottom - below < PANELS_HEIGHT {
        return false;
    }
    let shown = on(Opt::ProfileDetails);
    let word = |c: [i32; 3]| pack_pixel(c[0] as u8, c[1] as u8, c[2] as u8, SCREEN_PIXEL_FORMAT) as u32;
    let label = if shown { c"Less" } else { c"More" };
    let y = bottom as u32 + 0x23; // the positions line's lower edge
    tel26_add_button([0x2c8, y - 0x19, 0x309, y - 5, 0x30, word([0x3a, 0x3f, 0x47]), 0xc, 1, word([0xd8, 0xdc, 0xe2]), label.as_ptr() as u32, PROFILE_DETAILS_BUTTON, 0]);
    shown
}

/// The recent ratings in the game's own text of a player's form, "7-7-6-7".
fn ratings(form: &str) -> Vec<i32> {
    form.split('-').filter_map(|g| g.trim().parse().ok()).collect()
}

/// Adds the panels between `top` and `bottom`; `manager` is who looks (masked attributes).
pub(crate) unsafe fn profile_panels(p: Staff, manager: usize, top: i32, bottom: i32) {
    let text_item: ManagerTextFn = core::mem::transmute(FN_SCREENMANAGER_ADD_TEXT_ITEM);
    let sheet = p.player();
    let row = ((bottom - top) / 5).min(20);
    let (grey, light, white) = ([0x9a, 0xa0, 0xa8], [0xd8, 0xdc, 0xe2], [0xff, 0xff, 0xff]);
    let word = |c: [i32; 3]| pack_pixel(c[0] as u8, c[1] as u8, c[2] as u8, SCREEN_PIXEL_FORMAT) as usize;
    // a text from x1 to x2 in line `line`: flags 1 left, 0x40 right, 0xc centred
    let put = |x1: i32, x2: i32, line: i32, style: u32, flags: usize, colour: [i32; 3], text: &str| {
        let text = CString::new(text).unwrap_or_default();
        let y = top + 2 + line * row;
        text_item(SCREEN_MANAGER, x1 as usize, y as usize, x2 as usize, (y + row - 1) as usize, style as usize, 0, flags, 2, word(colour), text.as_ptr() as usize, 1);
    };
    let picture = |rect: [i32; 4], text: String| {
        let text = CString::new(text).unwrap_or_default();
        picture_item(rect.map(|v| v as usize), text.as_ptr() as usize);
    };
    profile_area(0x6e, top as usize, 0x30c, bottom as usize, 1, 0, 1, 0, 2, 0, usize::MAX);

    put(116, 212, 0, 0, 1, grey, "REPUTATION");
    let reputation = [("World", player_sheet::WORLD_REPUTATION, GOLD), ("Current", player_sheet::CURRENT_REPUTATION, GREEN), ("Home", player_sheet::HOME_REPUTATION, RED)];
    let values = reputation.map(|(_, at, _)| read_u16(sheet.addr() + at) as i32);
    for (i, ((label, _, colour), value)) in reputation.into_iter().zip(values).enumerate() {
        put(116, 168, i as i32 + 1, 0, 1, colour, label);
        put(168, 212, i as i32 + 1, 0, 0x40, white, &if value >= 1000 { format!("{},{:03}", value / 1000, value % 1000) } else { value.to_string() });
    }
    picture([222, top + 4, 330, bottom - 4], format!("rings:{},{},{}", values[0], values[1], values[2]));

    put(345, 545, 0, 0, 1, grey, "PLAYER STATUS");
    let mut buffer = [0u8; 0x100];
    let mut extra = |code: u8| {
        buffer.fill(0);
        profile_extra_row_text(code, p, buffer.as_mut_ptr() as usize);
        buffer[..c_string_len(buffer.as_ptr() as usize)].iter().map(|&c| c as char).collect::<String>()
    };
    for (i, label) in ["Form", "Morale", "Condition"].into_iter().enumerate() {
        put(345, 405, i as i32 + 1, 0, 1, light, label);
    }
    let form = ratings(&extra(0xfe));
    if form.is_empty() {
        put(405, 545, 1, 0, 0xc, white, "-");
    }
    let tile = 140 / form.len().max(5) as i32;
    for (i, &rating) in form.iter().enumerate() {
        let x = 405 + i as i32 * tile;
        put(x, x + tile - 2, 1, level_tile(rating * 3 - 11), 0xc, white, &rating.to_string());
    }
    put(405, 543, 2, percent_bar(sheet.player_morale() as i32 * 5), 0xc, white, &extra(0xfd));
    let injured = exe::injury_get_player_injury_status(read_usize(G_INJURY), p) == 2;
    let condition = if injured { 0 } else { percent_bar(exe::injury_get_condition(read_usize(G_INJURY), p, 1) as i32) };
    put(405, 543, 3, condition, 0xc, white, &extra(0xfc));

    let rating = |at: usize| read_i8(sheet.addr() + at) as i32;
    // (a goalkeeper has no side)
    let fits = SPOTS.map(|s| if s.0 == player_sheet::GOALKEEPER { rating(s.0) } else { rating(s.0).min(rating(s.1)) });
    let best = (0..SPOTS.len()).max_by_key(|&i| (fits[i], rating(SPOTS[i].0))).unwrap_or(0);
    let spot = SPOTS[best];
    let (fit, fit_colour) = fit_word(fits[best]);
    let side = if spot.0 == player_sheet::GOALKEEPER { "-".to_string() } else { rating(spot.1).to_string() };
    // three tabs as the panel's heading
    let shown = view().load(Relaxed);
    for (k, (x1, x2, label)) in [(560, 592, c"Pos"), (594, 628, c"Radar"), (630, 670, c"Growth")].into_iter().enumerate() {
        let (face, ink) = if k as u8 == shown { (GOLD, [0x2b, 0x21, 0x05]) } else { ([0x2b, 0x30, 0x38], light) };
        tel26_add_button([x1, top as u32 + 1, x2, (top + row) as u32, 0x30, word(face) as u32, 0xc, 1, word(ink) as u32, label.as_ptr() as u32, PROFILE_VIEW_BUTTON, k as u32]);
    }
    if shown == 1 {
        // the radar of the eight groups, with the strongest, the weakest and the mean beside it
        let values: [i32; 31] = core::array::from_fn(|i| {
            let v = if read_u8(G_ATTRIBUTE_MASKING_ENABLED) != 0 {
                exe::staff_get_player_attribute_for_viewer(manager, p, i as u32 + 1)
            } else {
                exe::staff_compute_player_attribute(p, p.player(), i as u32 + 1)
            };
            v as i8 as i32
        });
        let groups = corners(&values);
        let names = RADAR.map(|g| g.0);
        let best = (0..8).rev().max_by_key(|&k| groups[k]).unwrap_or(0);
        let worst = (0..8).min_by_key(|&k| groups[k]).unwrap_or(0);
        let number = |tenths: i32| format!("{}.{}", tenths / 10, tenths % 10);
        let lines = [
            ("Position", light, spot.4.to_string()),
            ("Best", GREEN, format!("{} {}", names[best], number(groups[best]))),
            ("Worst", RED, format!("{} {}", names[worst], number(groups[worst]))),
            ("Average", light, number(groups.iter().sum::<i32>() / 8)),
        ];
        for (i, (label, colour, value)) in lines.into_iter().enumerate() {
            put(560, 598, i as i32 + 1, 0, 1, grey, label);
            put(598, 670, i as i32 + 1, 0, 1, colour, &value);
        }
        picture([672, top + 4, 774, bottom - 4], format!("radar:{}", groups.map(|v| v.to_string()).join(",")));
        return;
    }
    if shown == 2 {
        // his four key attributes month by month, each with its change
        let (keys, months) = own_news::growth(p.addr());
        for (i, (&a, colour)) in keys.iter().zip(GROWTH_COLOURS).enumerate() {
            let mut name = [0u8; 100];
            exe::database_get_player_attribute_name(a as u32 + 1, name.as_mut_ptr() as usize, 100, 0);
            let name: String = name[..c_string_len(name.as_ptr() as usize)].iter().map(|&c| c as char).collect();
            put(560, 636, i as i32 + 1, 0, 1, colour, &name);
            if let (Some(first), Some(last)) = (months.first(), months.last()) {
                let now = last.2[i] as i32;
                let value = if months.len() >= 2 { format!("{now} ({:+})", now - first.2[i] as i32) } else { now.to_string() };
                put(636, 670, i as i32 + 1, 0, 0x40, white, &value);
            }
        }
        if months.len() < 2 {
            for (line, text) in [(1, "Recorded month"), (2, "by month from"), (3, "now on")] {
                put(672, 774, line, 0, 0xc, grey, text);
            }
            return;
        }
        let (first, last) = (months[0], months[months.len() - 1]);
        let mut data = vec![first.1, first.0 % 100, last.1, last.0 % 100];
        data.extend(months.iter().flat_map(|m| m.2.map(|v| v as i32)));
        picture([672, top + 2, 774, bottom - 2], format!("grow:{}", data.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(",")));
        return;
    }
    for (i, (label, colour, value)) in [("Position", light, spot.4), ("Rating", fit_colour, fit), ("Role /20", light, &*rating(spot.0).to_string()), ("Side /20", light, &*side)].into_iter().enumerate() {
        put(560, 606, i as i32 + 1, 0, 1, grey, label);
        put(606, 668, i as i32 + 1, 0, 1, colour, value);
    }
    let list = fits.map(|f| f.to_string()).join(",");
    picture([672, top + 4, 774, bottom - 4], format!("pitch:{best},{list}"));
}

#[test]
fn the_form_gives_its_ratings() {
    assert_eq!(ratings("7-7-10-6-7"), [7, 7, 10, 6, 7]);
    assert!(ratings("-").is_empty());
}
