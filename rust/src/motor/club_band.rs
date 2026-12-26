// The band of a club's screen (option `ClubHeader`): in the title's box the badge of the league at the left (a national
// team its flag), the club's crest at the right (`crest_of_widget`), the place in the league under the name, then the
// supporters' mood and the last five results. All of it is widgets, made on the host where the title is built.

use super::canvas::{rounded, text_at, text_width};
use super::cmui::form;
use super::*;
use std::ffi::CString;

/// How far the buttons in the title's box stand to the left, to leave the crest its place.
pub(crate) fn band_shift() -> u32 {
    if on(Opt::ClubHeader) { 0x5a } else { 0 }
}

/// The club's title is marked with its colours, as `dress_widget` does by the name: also a national team's.
unsafe fn mark_title(club: usize) {
    use display_list as l;
    let display = current_human_display();
    for k in (0..read_i16(display + l::ITEM_COUNT).max(0) as usize).rev() {
        let item = display + l::ITEMS + k * l::ITEM_SIZE;
        if is_title(item) {
            write_i32(item + display_item::MAX_LENGTH, colours_of_club(club) as i16 as i32);
            return;
        }
    }
}

/// The last five results that count, the oldest first: "WWDLW".
fn letters(results: &[form::Result_], left_out: impl Fn(i32) -> bool) -> String {
    let mut five: Vec<char> = results.iter().filter(|r| !r.friendly && !left_out(r.comp)).take(5).map(|r| match r.goals_for.cmp(&r.against) {
        core::cmp::Ordering::Greater => 'W',
        core::cmp::Ordering::Equal => 'D',
        core::cmp::Ordering::Less => 'L',
    }).collect();
    five.reverse();
    five.into_iter().collect()
}

/// "1st in " once the club has played a match of the running league.
unsafe fn place(club: usize) -> Option<String> {
    let (place, teams) = league_place(club)?;
    let league = read_usize(read_usize(G_COMP_OBJECT_TABLE) + read_i32(read_usize(club + club::DIVISION)) as usize * 4);
    let rows = read_usize(league + 0xb1);
    let own = (0..teams as usize).map(|k| rows + k * 0x3b).find(|&r| unsafe { read_usize(r) } == club)?;
    (read_i8(own + league_table_row::PLAYED) > 0).then(|| format!("{} in ", ordinal(place)))
}

/// Adds the band of `club` (`reserves`: its second team, which has none) after the title, in the title's text colour.
pub(crate) unsafe fn club_band(club: usize, reserves: i32, colour_text: u32) {
    if !on(Opt::ClubHeader) || reserves != 0 || club == 0 {
        return;
    }
    mark_title(club);
    const LOGO: [i32; 4] = [0x82, 0x0e, 0xb6, 0x42];
    if exe::database_is_national_team(club) != 0 {
        let nation = Club(club).nation().addr();
        if nation != 0 {
            picture_at(LOGO, &format!("flag:{}", from_latin1(core::slice::from_raw_parts((nation + club::NAME) as *const u8, 51))));
        }
    } else {
        let division = read_usize(club + club::DIVISION);
        if division != 0 {
            let name = |at: usize| unsafe { core::slice::from_raw_parts((division + at) as *const u8, c_string_len(division + at)).to_vec() };
            let (long, short) = (name(competition::NAME), name(competition::SHORT_NAME));
            if let Some(known) = [&long, &short].into_iter().find(|n| crest_known(n)) {
                picture_at(LOGO, &from_latin1(known));
            }
            let line = [place(club).unwrap_or_default().as_bytes(), &long[..]].concat();
            let line = CString::new(line).unwrap_or_default();
            // (a link only when the competition is running)
            let (id, data) = if history_tab_comp_loaded(read_usize(division)) { (0x7d0, division as u32) } else { (0, 0) };
            tel26_add_button([0xdd, 0x2c, 0x29d, 0x3b, 1, 0, 0xc, 3, colour_text, line.as_ptr() as u32, id, data]);
        }
    }
    let (day, year) = (read_i16(G_CURRENT_DATE) as i32, read_i16(G_CURRENT_DATE + 2) as i32);
    let start = if day >= 200 { (day - 200, year) } else { (day + 166, year - 1) };
    let results = form::played(read_i32(club), start, (day, year), 20);
    let five = letters(&results, |comp| unsafe { form::comp_name(comp) }.starts_with(b"Reserve"));
    let mood = own_news::mood_text(club);
    // (the calm look: gauge and form together in the middle under the name)
    let shift = if on(Opt::CalmLook) { 0x44 } else { 0 };
    if !five.is_empty() {
        // (in the middle under the name, or right of the gauge)
        let left = if mood.is_some() { 0x18f + shift } else { 0x188 + shift / 5 };
        picture_at([left, 0x3b, left + 0x3a, 0x45], &format!("form:{five}"));
    }
    if let Some(mood) = mood {
        picture_at([0x12a + shift, 0x3b, 0x19c + shift, 0x45], &mood);
    }
}

fn tint(mood: i32) -> [u8; 3] {
    match mood {
        70.. => [0x3e, 0xc0, 0x6a],
        50.. => [0x9a, 0xd0, 0x5a],
        30.. => [0xe0, 0xa0, 0x30],
        _ => [0xd8, 0x4c, 0x44],
    }
}

/// Draws the gauge, "mood:<0 to 100>|<word>"; false for another text.
pub(crate) unsafe fn club_band_picture(text: &[u8], [x1, y1, x2, y2]: [i32; 4]) -> bool {
    let Some(rest) = text.strip_prefix(b"mood:") else { return false };
    let Some(bar) = rest.iter().position(|&c| c == b'|') else { return true };
    let (mood, word) = (core::str::from_utf8(&rest[..bar]).ok().and_then(|t| t.parse::<i32>().ok()).unwrap_or(0), &rest[bar + 1..]);
    let (h, colour) = (y2 - y1 + 1, tint(mood));
    rounded(x1, y1, x2, y2, [0x1c, 0x20, 0x27], h / 4);
    text_at(x1 + 4, y1, y2, 1, [0xc8, 0xcd, 0xd4], b"FANS", 0);
    text_at(x2 - 4, y1, y2, 1, colour, word, 2);
    let (from, to) = (x1 + 9 + text_width(1, b"FANS"), x2 - 9 - text_width(1, word));
    let step = (to - from) / 5;
    for k in 0..if step > 2 { 5 } else { 0 } {
        let x = from + k * step;
        rounded(x, y1 + h / 4, x + step - 2, y2 - h / 4, if k < mood / 20 { colour } else { [0x2a, 0x31, 0x3c] }, 1);
    }
    true
}

#[test]
fn the_form_reads_from_old_to_new() {
    let game = |goals_for, against, friendly, comp| form::Result_ { opponent: 1, goals_for, against, home: true, day: 0, friendly, comp };
    let newest_first = [game(1, 0, false, 3), game(5, 0, true, 3), game(0, 0, false, 3), game(0, 9, false, 8), game(0, 2, false, 3)];
    assert_eq!(letters(&newest_first, |comp| comp == 8), "LDW");
}
