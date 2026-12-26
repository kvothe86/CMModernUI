use super::*;

// A player's past on his profile: his last injuries and bans under the rows of Injuries & Bans (option
// `InjuryHistory`) and his moves under the rows of Transfer (option `TransferHistory`); the same lists as the History
// tab. All of it is widgets, so a network client shows the same.

/// The height of a list's title.
const TITLE: i32 = 18;

/// A line of a list: its date, what happened, the club it is about and what else there is to say.
struct Line {
    date: [u32; 2], // a copy of the GameDate: the list is freed before the lines are shown
    what: Vec<u8>,
    club: usize,
    more: Vec<u8>,
}

unsafe fn date_at(at: usize) -> [u32; 2] {
    [read_u32(at), read_u32(at + 4)]
}

/// The first `share` percent of a tab stays with the game's rows: where they end.
fn split(top: i32, bottom: i32, share: i32) -> i32 {
    top + (bottom - top) * share / 100
}

/// The text the game wrote into `buffer`, with a capital, short enough for a widget.
fn said(buffer: &[u8]) -> Vec<u8> {
    let mut text: Vec<u8> = buffer.iter().copied().take_while(|&c| c != 0).take(200).collect();
    if let Some(c) = text.first_mut() {
        *c = c.to_ascii_uppercase();
    }
    text
}

/// The newest `count` items of a list the game made for this call, as lines; the list is freed.
unsafe fn newest(list: usize, count: usize, line: impl Fn(usize) -> Line) -> Vec<Line> {
    if list == 0 {
        return Vec::new();
    }
    write_u32(list + llist::CURSOR, read_u32(list + 6));
    let lines = (0..count).map_while(|_| Some(exe::llist_get_prev(list)).filter(|&e| e != 0).map(&line)).collect();
    exe::drop_llist(list);
    exe::crt_operator_delete(list);
    lines
}

/// Adds a list: its title and its lines in the columns `weights` (date, club or what, more), or `empty`.
unsafe fn past_list(rect: [i32; 4], title: &[u8], empty: &[u8], weights: &[u8; 3], lines: &[Line]) {
    let [x1, top, x2, bottom] = rect;
    let text = |t: &[u8]| {
        let t = [b"  ", t, b"\0"].concat();
        core::ptr::copy_nonoverlapping(t.as_ptr(), JOB_TEXT as *mut u8, t.len());
    };
    let head = tel26_add_area(current_human_display(), [x1 as u32, top as u32, x2 as u32, (top + TITLE) as u32, 1, 0, 1, 0, 1, 0, u32::MAX]);
    text(title);
    staff_tab_cell(head, 0, 0, 2, 0, 1, 2, G_GUI_COLOUR_YELLOW, JOB_TEXT);
    let rows = rows_below(top, bottom);
    let area = tel26_add_area(current_human_display(), [x1 as u32, (top + TITLE) as u32, x2 as u32, bottom as u32, 3, weights.as_ptr() as u32, rows as u32, 0, 1, 0, u32::MAX]);
    for row in 0..rows as i32 {
        let Some(line) = lines.get(row as usize) else {
            history_tab_blank_row(area, row, 3);
            if row == 0 {
                text(empty);
                staff_tab_cell(area, 1, row, 2, 0, 1, 2, G_GUI_COLOUR_PALE_GREY, JOB_TEXT);
            }
            continue;
        };
        history_tab_date(line.date.as_ptr() as usize, JOB_TEXT);
        staff_tab_cell(area, 0, row, 2, 0, 0xc, 2, G_GUI_COLOUR_PALE_GREY, JOB_TEXT);
        if line.club != 0 {
            staff_tab_format()(JOB_TEXT, 0x987ff0usize, line.club + club::SHORT_NAME); // "  %s"
            staff_tab_button(area, 1, row, 2, 0, 1, 2, G_GUI_COLOUR_PALE_GREY, JOB_TEXT, 0x7d5, line.club as u32);
        } else {
            text(&line.what);
            staff_tab_cell(area, 1, row, 2, 0, 1, 2, G_GUI_COLOUR_PALE_GREY, JOB_TEXT);
        }
        text(&line.more);
        staff_tab_cell(area, 2, row, 2, 0, 1, 2, G_GUI_COLOUR_YELLOW, JOB_TEXT);
    }
}

/// How many lines a list between `top` and `bottom` has room for.
unsafe fn rows_below(top: i32, bottom: i32) -> u8 {
    staff_tab_rows(top + TITLE, bottom, 2)
}

/// The injuries and the bans of `p`, in the lower part of the tab; returns where the game's own rows end.
pub(crate) unsafe fn past_injuries(p: Staff, top: i32, bottom: i32) -> i32 {
    let middle = split(top, bottom, 48);
    let count = rows_below(middle + 4, bottom) as usize;
    let history: unsafe extern "thiscall" fn(usize, usize) -> usize = core::mem::transmute(FN_INJURY_GET_PLAYER_INJURY_HISTORY);
    let injuries = newest(history(read_usize(G_INJURY), p.addr()), count, |e| {
        let (mut name, mut out) = ([0u8; 200], [0u8; 200]);
        exe::injury_get_type_name(read_usize(G_INJURY), read_u8(e) as u32, name.as_mut_ptr() as usize, 200, 0);
        exe::format_duration_text(read_i16(e + injury_entry::DAYS_OUT) as i32, out.as_mut_ptr() as usize, 200, 0);
        Line { date: date_at(e + injury_entry::DATE), what: said(&name), club: 0, more: said(&out) }
    });
    let bans = newest(exe::discipline_get_ban_history(read_usize(G_DISCIPLINE), read_u32(p.addr())), count, |e| {
        let (mut name, mut reason) = ([0u8; 200], [0u8; 200]);
        exe::discipline_describe_ban(read_usize(G_DISCIPLINE), e, name.as_mut_ptr() as usize, 200);
        exe::discipline_get_reason_text(read_usize(G_DISCIPLINE), e, reason.as_mut_ptr() as usize, 200);
        Line { date: date_at(e + 4), what: said(&name), club: 0, more: said(&reason) }
    });
    past_list([0x6e, middle + 4, 0x1bb, bottom], b"INJURY HISTORY", b"No injuries on record", &[4, 9, 6], &injuries);
    past_list([0x1bf, middle + 4, 0x30c, bottom], b"BAN HISTORY", b"No bans on record", &[4, 7, 8], &bans);
    middle
}

/// The moves of `p`, in the lower part of the tab; returns where the game's own rows end.
pub(crate) unsafe fn past_moves(p: Staff, top: i32, bottom: i32) -> i32 {
    const MOVES: u32 = 4;
    let middle = split(top, bottom, 55);
    let records = read_usize(G_STAFF_RECORDS);
    let mut text = [0usize; 2];
    let t = text.as_mut_ptr();
    exe::new_text(t, 0);
    let moves = newest(exe::staff_records_get_staff_history(records, p, MOVES), rows_below(middle + 4, bottom) as usize, |e| {
        exe::staff_records_format_staff_history_entry(records, e, t);
        let sentence = read_usize(t as usize);
        let more = if sentence == 0 { Vec::new() } else { said(core::slice::from_raw_parts(sentence as *const u8, c_string_len(sentence))) };
        let id = read_i32(e + 8);
        Line { date: date_at(e), what: Vec::new(), club: if id > -1 { club_at(id as isize).addr() } else { 0 }, more }
    });
    exe::drop_text(t);
    past_list([0x6e, middle + 4, 0x30c, bottom], b"TRANSFER HISTORY", b"No moves on record", &[3, 6, 0xe], &moves);
    middle
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texts_fit_a_widget() {
        assert_eq!(said(b"twisted ankle\0rest"), b"Twisted ankle");
        assert_eq!(said(&[b'x'; 300]).len(), 200);
        assert_eq!(split(100, 300, 55), 210);
    }
}
