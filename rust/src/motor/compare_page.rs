use super::canvas::Far;
use super::*;
use std::ffi::CString;

// The compare screen as one page (option `ComparePage`): the attributes of both players side by side, a radar of them,
// where each can play and the season. The heading stays the game's. All of it is widgets, so a network client shows the
// same.

const P1: [i32; 3] = [0x4c, 0xc0, 0x7a];
const P2: [i32; 3] = [0xe0, 0x60, 0x58];
const GREY: [i32; 3] = [0x9a, 0xa0, 0xa8];
const LIGHT: [i32; 3] = [0xd8, 0xdc, 0xe2];
const WHITE: [i32; 3] = [0xff, 0xff, 0xff];

/// The corners of the radar, clockwise from the top: the name and the attributes (0 to 30, in the game's order).
pub(crate) const RADAR: [(&str, &[usize]); 8] = [
    ("Defending", &[18, 27, 22]), ("Physical", &[26, 25, 4]), ("Speed", &[20, 0, 2]), ("Vision", &[6, 21, 12]),
    ("Attacking", &[11, 19, 10]), ("Technique", &[29, 7, 24]), ("Aerial", &[14, 16]), ("Mental", &[8, 3, 9, 28, 30]),
];

/// The eight corners for a player's attributes, in tenths; one he may not see counts as nothing.
pub(crate) fn corners(values: &[i32; 31]) -> [i32; 8] {
    RADAR.map(|(_, group)| group.iter().map(|&i| values[i].clamp(0, 20)).sum::<i32>() * 10 / group.len() as i32)
}

/// Whether (x, y) lies in the polygon.
fn inside(points: &[(f32, f32)], x: f32, y: f32) -> bool {
    (0..points.len()).filter(|&i| {
        let (a, b) = (points[i], points[(i + 1) % points.len()]);
        (a.1 > y) != (b.1 > y) && x < a.0 + (y - a.1) / (b.1 - a.1) * (b.0 - a.0)
    }).count() % 2 == 1
}

/// Draws the radar: the eight corners of the first player, then of the second if there is one, in tenths.
pub(crate) unsafe fn radar([x1, y1, x2, y2]: [i32; 4], values: &[i32]) {
    if values.len() != 16 && values.len() != 8 {
        return;
    }
    let line = exe::font_get_height(1);
    let radius = (((x2 - x1) / 2 - text_width(1, b"Technique")).min((y2 - y1) / 2 - line - 2)).max(10) as f32;
    let (cx, cy) = ((x1 + x2) as f32 / 2.0, (y1 + y2) as f32 / 2.0);
    let corner = |k: usize, tenths: i32| {
        let turn = k as f32 * core::f32::consts::FRAC_PI_4;
        (cx + turn.sin() * radius * tenths as f32 / 200.0, cy - turn.cos() * radius * tenths as f32 / 200.0)
    };
    let shape = |points: Vec<(f32, f32)>, colour: [i32; 3], fill: f32| {
        let square = [(cx - radius) as i32 - 1, (cy - radius) as i32 - 1, (cx + radius) as i32 + 1, (cy + radius) as i32 + 1];
        paint_shape(square, false, |x, y| {
            let (x, y) = (x + 0.5, y + 0.5);
            let edge = (0..points.len()).map(|i| {
                let (a, b) = (points[i], points[(i + 1) % points.len()]);
                let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                let along = (((x - a.0) * dx + (y - a.1) * dy) / (dx * dx + dy * dy).max(0.01)).clamp(0.0, 1.0);
                (x - a.0 - along * dx).to(y - a.1 - along * dy)
            });
            let edge = edge.fold(f32::MAX, f32::min);
            (colour, cm0102_base::hd::rim(1.5 - edge).clamp(0.0, 1.0).max(if inside(&points, x, y) { fill } else { 0.0 }))
        });
    };
    for ring in [100, 150, 200] {
        shape((0..8).map(|k| corner(k, ring)).collect(), [0x4a, 0x50, 0x5a], 0.0);
    }
    for (side, colour) in [(8, P2), (0, P1)].into_iter().filter(|s| s.0 < values.len()) {
        shape((0..8).map(|k| corner(k, values[side + k])).collect(), colour, 0.27);
    }
    // (a single player's small radar in the profile: no names where they would lie over each other)
    if values.len() == 8 && radius < 2.0 * line as f32 {
        return;
    }
    for (k, (name, _)) in RADAR.iter().enumerate() {
        let (x, y) = corner(k, 200);
        let wide = text_width(1, name.as_bytes());
        let left = if k % 4 == 0 { x as i32 - wide / 2 } else if k < 4 { x as i32 + 5 } else { x as i32 - wide - 5 };
        let top = if k == 0 { y as i32 - line - 1 } else if k == 4 { y as i32 + 2 } else { y as i32 - line / 2 };
        text_line([left, top, left + wide + 2, top + line], 1, GREY, name.as_bytes());
    }
}

/// Whether the page is for these two: two different players of the database (else the game's own screen).
pub(crate) unsafe fn compare_page_fits(p1: usize, p2: usize, mode: i32) -> bool {
    let player = |p: usize| p != 0 && !Staff(p).player().is_null() && read_i32(p) < read_i32(G_STAFF_COUNT);
    on(Opt::ComparePage) && mode == 0 && p1 != p2 && player(p1) && player(p2)
}

/// The 31 attributes of both as the compare tables have them; 0 for a masked one.
unsafe fn shown_values() -> [[i32; 31]; 2] {
    let value = |table: usize, i: usize| if read_u8(COMPARE_MASKED + i * COMPARE_ROW) == 1 { 0 } else { read_i8(table + compare_table_row::VALUE + i * COMPARE_ROW) as i32 };
    [COMPARE_TABLE_FIRST, COMPARE_TABLE_SECOND].map(|table| core::array::from_fn(|i| value(table, i)))
}

/// The game's own compare screen (option `ComparePage` off): what the staff say, above y `bottom`, where the season's
/// table keeps 13 rows. Returns where that table ends now.
pub(crate) unsafe fn compare_opinions(p1: usize, p2: usize, mode: i32, bottom: i32) -> i32 {
    let player = |p: usize| p != 0 && !Staff(p).player().is_null() && read_i32(p) < read_i32(G_STAFF_COUNT);
    if !on(Opt::CompareReport) || mode != 0 || p1 == p2 || !player(p1) || !player(p2) {
        return bottom;
    }
    let said = super::scout_page::opinions([p1, p2], &shown_values());
    let mut lines: Vec<String> = said.iter().flat_map(|s| wrap(s, pixels(0x73, 0x307), |t| unsafe { text_width(1, &to_latin1(t)) })).collect();
    lines.truncate(((bottom - 0x73 - 13 * exe::font_get_height(2) - 8) / 10).max(0) as usize);
    if lines.is_empty() {
        return bottom;
    }
    let top = bottom - 10 * lines.len() as i32 - 4;
    tel26_add_area(current_human_display(), [0x6e, top as u32, 0x30c, bottom as u32, 1, [1u8].as_ptr() as u32, 1, 0, 2, 0, u32::MAX]);
    for (k, line) in lines.iter().enumerate() {
        let y = top + 2 + 10 * k as i32;
        picture_at([0x73, y, 0x307, y + 10], &format!("rich:{line}"));
    }
    top - 4
}

/// Builds the page under the heading of the compare screen.
pub(crate) unsafe fn compare_page(p1: usize, p2: usize) {
    const LEFT: i32 = 0x6e;
    const RIGHT: i32 = 0x30c;
    const TOP: i32 = 0x73;
    const SPLIT: i32 = 0x15a;
    const BOTTOM: i32 = 0x1fe;
    const MIDDLE: i32 = 0x230;
    let players = [Staff(p1), Staff(p2)];
    exe::training_manager_update_player_training(read_usize(G_TRAINING_MANAGER), players[0], 0);
    compare_screen_positions(p1, p2); // fills the tables with what the viewer knows
    let values = shown_values();

    let area = |x1: i32, y1: i32, x2: i32, y2: i32, weights: &[u8], rows: u32, style: u32| {
        tel26_add_area(current_human_display(), [x1 as u32, y1 as u32, x2 as u32, y2 as u32, weights.len() as u32, weights.as_ptr() as u32, rows, 0, style, 0, u32::MAX])
    };
    // flags 1 left, 0xc centred
    let put = |area: u32, col: u32, row: i32, style: u32, flags: u32, font: u32, colour: [i32; 3], text: &str| {
        let text = CString::new(text.chars().map(|c| c as u32 as u8).collect::<Vec<u8>>()).unwrap_or_default(); // the game's letters are Latin-1
        tel26_area_text([area, col, row as u32, style, 0, flags, font, text_word(colour), text.as_ptr() as u32]);
    };
    let latin1 = |p: usize| core::slice::from_raw_parts(p as *const u8, c_string_len(p)).iter().map(|&c| c as char).collect::<String>();
    for rect in [[LEFT, TOP, MIDDLE, SPLIT], [MIDDLE + 4, TOP, RIGHT, SPLIT], [LEFT, SPLIT + 4, MIDDLE, BOTTOM], [MIDDLE + 4, SPLIT + 4, RIGHT, BOTTOM]] {
        area(rect[0], rect[1], rect[2], rect[3], &[1], 1, 2);
    }

    // the attributes: three times name, first and second player; the better one in white
    let table = area(LEFT + 4, TOP + 2, MIDDLE - 4, SPLIT - 2, &[6, 2, 2, 6, 2, 2, 6, 2, 2], 12, 1);
    for block in 0..3u32 {
        put(table, block * 3, 0, 0, 1, 2, GOLD, if block == 0 { "ATTRIBUTES" } else { "" });
        put(table, block * 3 + 1, 0, 0, 0xc, 2, P1, "P1");
        put(table, block * 3 + 2, 0, 0, 0xc, 2, P2, "P2");
    }
    for i in 0..33 {
        let (col, row) = (i as u32 / 11 * 3, i as i32 % 11 + 1);
        if i >= 31 {
            (0..3).for_each(|k| put(table, col + k, row, 0, 1, 2, GREY, ""));
            continue;
        }
        put(table, col, row, 0, 1, 2, LIGHT, &format!("{}{}", if col > 0 { "  " } else { "" }, latin1(COMPARE_TABLE_FIRST + i * COMPARE_ROW)));
        for k in 0..2 {
            let (own, other) = (values[k][i], values[1 - k][i]);
            let (style, text) = if own > 0 { (level_tile(own), own.to_string()) } else { (0, "-".to_string()) };
            put(table, col + 1 + k as u32, row, style, 0xc, 2, if own < other { [0x2a, 0x2e, 0x34] } else { WHITE }, &text);
        }
    }

    let title = |x1: i32, y: i32, x2: i32, text: &str| put(area(x1, y, x2, y + 0x11, &[1], 1, 1), 0, 0, 0, 1, 2, GOLD, text);
    title(MIDDLE + 8, TOP + 2, RIGHT - 4, "ATTRIBUTE RADAR");
    let spokes = values.iter().flat_map(corners).map(|v| v.to_string()).collect::<Vec<_>>().join(",");
    let picture = |rect: [i32; 4], text: String| {
        let text = CString::new(text).unwrap_or_default();
        picture_item(rect.map(|v| v as usize), text.as_ptr() as usize);
    };
    picture([MIDDLE + 8, TOP + 0x14, RIGHT - 4, SPLIT - 0x4c], format!("radar:{spokes}"));
    // under it the eight groups in numbers, two beside each other, and who is which colour
    let numbers = values.map(|v| corners(&v));
    let groups = area(MIDDLE + 8, SPLIT - 0x4a, RIGHT - 4, SPLIT - 0x12, &[5, 2, 2, 1, 5, 2, 2], 4, 1);
    for (k, (name, _)) in RADAR.iter().enumerate() {
        let (col, row) = (k as u32 / 4 * 4, k as i32 % 4);
        put(groups, col, row, 0, 1, 1, GREY, name);
        for (side, colour) in [P1, P2].into_iter().enumerate() {
            put(groups, col + 1 + side as u32, row, 0, 0xc, 1, colour, &format!("{}.{}", numbers[side][k] / 10, numbers[side][k] % 10));
        }
    }
    let legend = area(MIDDLE + 8, SPLIT - 0x10, RIGHT - 4, SPLIT - 3, &[1, 1], 1, 1);
    for (k, (p, colour)) in players.into_iter().zip([P1, P2]).enumerate() {
        let mut name = [0u8; 0xc8];
        exe::database_format_staff_name(p, name.as_mut_ptr() as usize, 0xc8, 1);
        put(legend, k as u32, 0, 0, 0xc, 1, colour, &format!("P{} {}", k + 1, latin1(name.as_ptr() as usize)));
    }

    // where each of them can play: a pitch and his best spots
    title(LEFT + 4, SPLIT + 6, MIDDLE - 4, "POSITIONS");
    let half = (MIDDLE - LEFT) / 2;
    for (k, (p, colour)) in players.into_iter().zip([P1, P2]).enumerate() {
        let x = LEFT + 4 + k as i32 * half;
        let mut name = [0u8; 0xc8];
        exe::database_format_staff_name(p, name.as_mut_ptr() as usize, 0xc8, 1);
        put(area(x, SPLIT + 0x18, x + half - 8, SPLIT + 0x29, &[1], 1, 1), 0, 0, 0, 1, 2, colour, &latin1(name.as_ptr() as usize));
        let rating = |at: usize| read_i8(p.player().addr() + at) as i32;
        let fits = SPOTS.map(|s| if s.0 == player_sheet::GOALKEEPER { rating(s.0) } else { rating(s.0).min(rating(s.1)) });
        let best = (0..SPOTS.len()).max_by_key(|&i| (fits[i], rating(SPOTS[i].0))).unwrap_or(0);
        picture([x + 2, SPLIT + 0x2e, x + 0x80, SPLIT + 0x80], format!("pitch:{best},{}", fits.map(|f| f.to_string()).join(",")));
        let mut spots: Vec<usize> = (0..SPOTS.len()).filter(|&i| fits[i] >= 10).collect();
        spots.sort_by_key(|&i| -fits[i]);
        let list = area(x + 0x84, SPLIT + 0x2c, x + half - 8, SPLIT + 0x86, &[2, 5], 6, 1);
        for row in 0..6 {
            let (spot, (word, colour)) = spots.get(row).map_or(("", ("", GREY)), |&i| (SPOTS[i].4, fit_word(fits[i])));
            put(list, 0, row as i32, 0, 1, 1, LIGHT, spot);
            put(list, 1, row as i32, 0, 1, 1, colour, word);
        }
    }

    // the season
    let mut stats = [[[0u8; 0xc8]; 6]; 2];
    for (p, out) in players.iter().zip(&mut stats) {
        compare_screen_player_stats(p.addr(), out);
    }
    let keepers = read_u32(COMPARE_BOTH_GOALKEEPERS) != 0;
    // under it what the staff say, line by line
    let said = super::scout_page::opinions([p1, p2], &values);
    let mut y = SPLIT + 0x64;
    for line in said.iter().flat_map(|s| wrap(s, pixels(MIDDLE + 8, RIGHT - 6), |t| unsafe { text_width(1, &to_latin1(t)) })) {
        if y + 10 <= BOTTOM {
            picture_at([MIDDLE + 8, y, RIGHT - 2, y + 10], &format!("rich:{line}"));
        }
        y += 10;
    }
    let season = area(MIDDLE + 8, SPLIT + 6, RIGHT - 4, if said.is_empty() { BOTTOM - 4 } else { SPLIT + 0x62 }, &[5, 2, 2], if said.is_empty() { 7 } else { 6 }, 1);
    let rows = [("Appearances", 3), if keepers { ("Conceded", 2) } else { ("Goals", 1) }, ("Assists", 4), ("Man of Match", 5), ("Average rating", 0)];
    put(season, 0, 0, 0, 1, 2, GOLD, "SEASON");
    put(season, 1, 0, 0, 0xc, 2, P1, "P1");
    put(season, 2, 0, 0, 0xc, 2, P2, "P2");
    for (row, (label, stat)) in rows.into_iter().enumerate() {
        put(season, 0, row as i32 + 1, 0, 1, 2, LIGHT, label);
        for k in 0..2 {
            let text = latin1(stats[k][stat].as_ptr() as usize);
            // the average rating on its colour, as in the profile
            let rating = text.trim().parse::<f32>().ok().filter(|&r| stat == 0 && r > 0.0 && on(Opt::RatingColours));
            put(season, k as u32 + 1, row as i32 + 1, rating.map_or(0, |r| level_tile((r * 3.0 - 7.0) as i32)), 0xc, 2, WHITE, text.trim());
        }
    }
    if said.is_empty() {
        (0..3).for_each(|col| put(season, col, 6, 0, 1, 2, GREY, ""));
    }
}

#[test]
fn the_radar_averages_its_groups() {
    let mut values = [10; 31];
    (values[14], values[16]) = (16, -1); // "Aerial": one of the two may not be seen
    assert_eq!(corners(&values), [100, 100, 100, 100, 100, 100, 80, 100]);
    let square = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)];
    assert!(inside(&square, 5.0, 5.0) && !inside(&square, 15.0, 5.0));
}
