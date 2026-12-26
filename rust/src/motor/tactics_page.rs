use super::*;
use std::ffi::CString;

// The tactics screen of the Modern UI (option `TacticsPitch`): a dark striped pitch, a shirt in the club's colours for
// each player's marker, his name and condition on a tag under it, and the season's figures (in a match his position and
// condition) in the list. The markers stay the game's own widgets, so clicking and dragging them does not change.

const GRASS: [i32; 3] = [0x1d, 0x3c, 0x2b];
const STRIPE: [i32; 3] = [0x23, 0x47, 0x33];
const LINE: [i32; 3] = [0xa8, 0xb8, 0xac];
const GREY: [i32; 3] = [0x78, 0x80, 0x8c];
const LIGHT: [i32; 3] = [0xd8, 0xdc, 0xe2];

/// The style of a marker drawn as a shirt: the number after the menu bar's pictures (`MenuIcon`).
pub(crate) const SHIRT: u32 = MENU_ICON | 20 << 24;

/// The colours of the pitch: grass, stripe, line.
pub(crate) unsafe fn tactics_pitch_colours() -> Option<[u32; 3]> {
    on(Opt::TacticsPitch).then(|| [text_word(GRASS), text_word(STRIPE), text_word(LINE)])
}

/// Whether a point of a shirt is in it: x from -0.5 to 0.5, y from 0 to 1; sleeves, a body, a V at the neck.
fn in_shirt(x: f32, y: f32) -> bool {
    let ax = x.abs();
    let neck = y < 0.14 && ax < 0.14 - y * 0.6;
    let sleeve = y >= 0.02 + (ax - 0.22).max(0.0) * 0.35 && y <= 0.4 - (ax - 0.32).max(0.0) * 0.5 && ax <= 0.5;
    !neck && (sleeve || ax <= 0.3 && (0.02..=1.0).contains(&y))
}

/// A shirt in the middle of a marker, in `body` with an edge in `trim`.
pub(crate) unsafe fn draw_shirt([x1, y1, x2, y2]: [i32; 4], body: u16, trim: u16) {
    let high = (y2 - y1) * 11 / 10;
    let wide = high * 11 / 10;
    let (left, top) = ((x1 + x2 - wide) / 2, (y1 + y2 - high) / 2);
    for (inset, colour) in [(0, trim), (1, body)] {
        let c = unpack_pixel(colour as u32, SCREEN_PIXEL_FORMAT).map(|v| v as i32);
        let (w, h) = ((wide - 2 * inset) as f32, (high - 2 * inset) as f32);
        let (from_x, from_y) = ((left + inset) as f32 - 0.5, (top + inset) as f32 - 0.5);
        paint_shape([left + inset, top + inset, left + wide - inset - 1, top + high - inset - 1], false, |x, y| {
            (c, sixteen(x, y, |x, y| in_shirt((x - from_x) / w - 0.5, (y - from_y) / h)))
        });
    }
}

/// The colour of a condition in percent.
pub(crate) fn condition_colour(percent: i32) -> [i32; 3] {
    match percent {
        90.. => [0x4c, 0xc0, 0x7a],
        60.. => GOLD,
        _ => [0xe0, 0x50, 0x48],
    }
}

/// The background and the letters of a tag: the condition on its colour made darker, a name on black.
fn tag_colours(condition: Option<i32>) -> ([i32; 3], [i32; 3]) {
    match condition {
        Some(v) => (condition_colour(v).map(|c| c * 62 / 100), [0xff, 0xff, 0xff]),
        None => ([0x12, 0x15, 0x19], [0xff, 0xff, 0xff]),
    }
}

/// "tag:name", "out:name" (grey: out of the match) or "cond:93": a text on a small round tag, as wide as the text, in the
/// middle of `rect`.
pub(crate) unsafe fn tag_drawing(text: &[u8], [x1, y1, x2, y2]: [i32; 4]) -> bool {
    let (letters, (back, colour)) = if let Some(name) = text.strip_prefix(b"tag:") {
        (name.to_vec(), tag_colours(None))
    } else if let Some(name) = text.strip_prefix(b"out:") {
        (name.to_vec(), (tag_colours(None).0, GREY))
    } else if let Some(v) = text.strip_prefix(b"cond:").and_then(|v| core::str::from_utf8(v).ok()?.parse::<i32>().ok()) {
        (format!("{v}%").into_bytes(), tag_colours(Some(v)))
    } else {
        return false;
    };
    let wide = (text_width(1, &letters) + 12).min(x2 - x1);
    let left = (x1 + x2 - wide) / 2;
    paint_shape([left, y1, left + wide, y2], true, |x, y| {
        (back, cm0102_base::hd::rim(3.5 - canvas::past_corner(x, y, (left, y1, left + wide + 1, y2 + 1), 3.5)))
    });
    text_line([left + 6, y1, left + wide, y2], 1, colour, &letters);
    true
}

/// The tags under the marker at (`cx`, `cy`): the name (the screens' text buffer) and the condition of row `row`.
pub(crate) unsafe fn tactics_tags(ts: usize, row: i8, cx: i32, cy: i32) {
    let name = core::slice::from_raw_parts(JOB_TEXT as *const u8, c_string_len(JOB_TEXT)).trim_ascii().to_vec();
    let mut tag = |text: Vec<u8>, top: i32| {
        let text = CString::new(text).unwrap_or_default();
        picture_item([(cx - 0x2d) as usize, top as usize, (cx + 0x2d) as usize, (top + 9) as usize], text.as_ptr() as usize);
    };
    let out = tactics_row_out(ts, row);
    if !name.is_empty() {
        tag([if out { &b"out:"[..] } else { b"tag:" }, &name[..]].concat(), cy + 8);
    }
    // an opponent's condition is not the manager's to see
    let own = exe::human_manager_current_controls_club(read_usize(ts + tactics_screen::CLUB), 0, 1) != 0;
    let condition = tactics_calls::slot_byte(0x8aafd0, ts, row);
    if own && !out && condition > 0 {
        tag(format!("cond:{condition}").into_bytes(), cy + 0x12);
    }
}

/// In a match, row `row`'s player is out of it: sent off, or injured (he keeps his place on the pitch).
pub(crate) unsafe fn tactics_row_out(ts: usize, row: i8) -> bool {
    on(Opt::TacticsPitch) && tactics_live_row(ts, row, 0).is_some_and(|mp| {
        read_u8(mp + match_player::POSITION) != 0xfb
            && (read_u8(mp + match_player::SENT_OFF) != 0
                || read_i8(mp + match_player::INJURY_MINUTE) > -1
                || read_i8(mp + match_player::MINUTE_LEFT_PITCH) > -1)
    })
}

/// The shirt of a player out of the match: washed grey, body and edge.
pub(crate) unsafe fn out_shirt() -> (u32, u32) {
    (text_word([0x6a, 0x6e, 0x74]), text_word([0x46, 0x4a, 0x50]))
}

/// Whether the list has the extra columns: in the condition and the match rating views.
pub(crate) unsafe fn tactics_has_figures(view: u8) -> bool {
    on(Opt::TacticsPitch) && matches!(view, 2 | 6)
}

/// The area of the extra columns over the right part of the names, with their headings in its first row.
pub(crate) unsafe fn tactics_figures_area(ts: usize, view: u8) -> u32 {
    // the list's own nine columns add up to 127 as well; in a match the positions of a substitute need a wide one
    let widths: [u8; 5] = if read_u32(ts + tactics_screen::MATCH) != 0 { [48, 2, 16, 8, 53] } else { [48, 9, 9, 8, 53] };
    let head = |area: u32, col: u32, text: &core::ffi::CStr, flags: u32| {
        tel26_area_text([area, col, 0, 1, 0, flags, 1, text_word(GREY), text.as_ptr() as u32]);
    };
    let heads = tel26_add_area(current_human_display(), [0x6e, 0x91, 0x1b8, 0x221, 5, widths.as_ptr() as u32, 0x15, 0, 1, 0, u32::MAX]);
    let names = if read_u32(ts + tactics_screen::MATCH) != 0 { [c"", c"Pos", c"Cond"] } else { [c"Av R", c"Tck", c"Drb"] };
    for (col, name) in names.iter().enumerate() {
        head(heads, col as u32 + 1, name, 0xc);
    }
    let widths_right: [u8; 4] = [92, 21, 11, 3];
    let right = tel26_add_area(current_human_display(), [0x6e, 0x91, 0x1b8, 0x221, 4, widths_right.as_ptr() as u32, 0x15, 0, 1, 0, u32::MAX]);
    if view == 2 {
        head(right, 1, c"Pos", 1);
        head(right, 2, c"Cond", 0xc);
    } else {
        head(right, 2, c"Rat", 0xc);
    }
    heads
}

/// The extra columns of row `k`: average rating, tackles and dribbles of the season; in a match his position and condition.
pub(crate) unsafe fn tactics_figures(ts: usize, k: i8, player: usize, area: u32, line: u32) {
    // an empty place in the line-up has no player
    let player_data = if player != 0 { Staff(player).player().addr() } else { 0 };
    if player_data == 0 {
        return;
    }
    let mut slot = 0u8;
    let playing = tactics_calls::slot_pitch_position(ts, k, &mut slot) != 0;
    let cell = |col: u32, colour: [i32; 3]| {
        tel26_area_text([area, col, line, 1, 0, 0xc, 1, text_word(if playing { colour } else { GREY }), JOB_TEXT as u32]);
    };
    if read_u32(ts + tactics_screen::MATCH) == 0 {
        let category = if exe::database_is_national_team(read_usize(ts + tactics_screen::CLUB)) != 0 { 5 } else { 6 };
        for (col, field) in [(1, 0x11), (2, 0xe), (3, 0xf)] {
            exe::playerstats_format_player_stat(read_usize(G_PLAYER_STATS), player_data, category, field, JOB_TEXT, 0x7d0, 1, 0, 1);
            cell(col, if col == 1 { GOLD } else { LIGHT });
        }
        return;
    }
    if playing {
        let position = exe::formation_get_slot_position(ts + tactics_screen::FORMATION, slot as u32, 0);
        exe::formation_get_position_abbreviation(position as u32, JOB_TEXT, 0x7d0, 0);
        cell(2, GOLD);
    } else {
        // a substitute: where he can play
        exe::database_format_player_positions(player_data, JOB_TEXT, 0x7d0, 1);
        cell(2, GREY);
    }
    let condition = tactics_calls::slot_byte(0x8aafd0, ts, k);
    if condition > 0 {
        copy_c_string(JOB_TEXT, format!("{condition}%\0").as_ptr() as usize);
        cell(3, condition_colour(condition as i32));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shirt_has_a_neck_and_sleeves() {
        assert!(in_shirt(0.0, 0.5) && in_shirt(0.45, 0.2) && in_shirt(-0.45, 0.2));
        assert!(!in_shirt(0.0, 0.03) && !in_shirt(0.45, 0.6));
    }

    #[test]
    fn a_condition_gets_its_colour() {
        assert_eq!(condition_colour(75), GOLD);
        assert_ne!(condition_colour(95), condition_colour(40));
    }
}
