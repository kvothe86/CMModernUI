use super::canvas::Far;
use super::*;
use cm0102_base::{fina, hd};

// Drawings of the Modern UI that are a widget: a picture widget (`picture_item`) whose text is not a name in the crest
// pack but a drawing with its numbers, "rings:9850,9301,9301". A network client gets the text and draws the same.

type Colour = [i32; 3];
pub(crate) const GOLD: Colour = [0xe0, 0xb8, 0x50];
pub(crate) const GREEN: Colour = [0x3e, 0xc0, 0x6a];
pub(crate) const RED: Colour = [0xd0, 0x5c, 0x5c];
const EMPTY: Colour = [0x3a, 0x40, 0x49];

/// Where a player can play on the pitch (own goal left): the role and the side in `player_sheet`, x and y as parts of
/// the pitch, the name.
pub(crate) const SPOTS: [(usize, usize, f32, f32, &str); 17] = {
    use player_sheet::*;
    [
        (GOALKEEPER, CENTRAL, 0.05, 0.5, "GK"), (SWEEPER, CENTRAL, 0.13, 0.5, "SW"),
        (DEFENDER, LEFT_SIDE, 0.22, 0.2, "DL"), (DEFENDER, CENTRAL, 0.22, 0.5, "DC"), (DEFENDER, RIGHT_SIDE, 0.22, 0.8, "DR"),
        (WING_BACK, LEFT_SIDE, 0.33, 0.08, "WBL"), (WING_BACK, RIGHT_SIDE, 0.33, 0.92, "WBR"), (DEFENSIVE_MIDFIELDER, CENTRAL, 0.36, 0.5, "DMC"),
        (MIDFIELDER, LEFT_SIDE, 0.52, 0.2, "ML"), (MIDFIELDER, CENTRAL, 0.52, 0.5, "MC"), (MIDFIELDER, RIGHT_SIDE, 0.52, 0.8, "MR"),
        (ATTACKING_MIDFIELDER, LEFT_SIDE, 0.7, 0.2, "AML"), (ATTACKING_MIDFIELDER, CENTRAL, 0.7, 0.5, "AMC"), (ATTACKING_MIDFIELDER, RIGHT_SIDE, 0.7, 0.8, "AMR"),
        (ATTACKER, LEFT_SIDE, 0.86, 0.3, "FL"), (ATTACKER, CENTRAL, 0.88, 0.5, "FC"), (ATTACKER, RIGHT_SIDE, 0.86, 0.7, "FR"),
    ]
};

/// How well a player fits a spot (1 to 20), in a word and a colour.
pub(crate) fn fit_word(fit: i32) -> (&'static str, Colour) {
    match fit {
        18.. => ("Natural", GREEN),
        15..=17 => ("Accomplished", [0xa8, 0xc8, 0x50]),
        10..=14 => ("Competent", GOLD),
        5..=9 => ("Unconvincing", [0xd6, 0x86, 0x46]),
        _ => ("Awkward", [0x6a, 0x70, 0x78]),
    }
}

/// Blends a colour over each pixel of `rect` (both ends in it); `shade` gives the colour and its share, 0 to 1.
pub(crate) unsafe fn paint(rect: [i32; 4], shade: impl Fn(i32, i32) -> (Colour, f32)) {
    let Some(r) = on_the_screen(rect) else { return };
    let sharp = hd::on();
    let mut row = Vec::with_capacity((r[2] - r[0] + 1) as usize);
    hd::both(r, || paint_frame(r, |x, y| {
        let s = shade(x, y);
        if sharp {
            row.push(s);
            if x == r[2] {
                hd::cells(r, y, &row);
                row.clear();
            }
        }
        s
    }), || ());
}

/// A rectangle that lies on the screen, else None.
pub(crate) unsafe fn on_the_screen(rect: [i32; 4]) -> Option<[i32; 4]> {
    let mut r = [0i32; 4];
    (clip_rect_to_surface(rect[0], rect[1], rect[2], rect[3], &mut r) != 0).then_some(r)
}

/// `paint` in the frame only: the sharp picture gets it stretched, or from the caller (`hd::both`).
pub(crate) unsafe fn paint_frame(rect: [i32; 4], mut shade: impl FnMut(i32, i32) -> (Colour, f32)) {
    let Some(r) = on_the_screen(rect) else { return };
    let Some((surface, pitch)) = lock_back_buffer_pixels(&r, 0x21) else { return };
    for y in r[1]..=r[3] {
        for x in r[0]..=r[2] {
            let (c, share) = shade(x, y);
            if share > 0.0 {
                let share = share.min(1.0);
                let to = pixel_at(surface, pitch, x - r[0], y - r[1]);
                let under = fina::read(to);
                let mix = |k: usize| (c[k] as f32 * share + under[k] as f32 * (1.0 - share) + 0.5) as u8;
                fina::write(to, [mix(0), mix(1), mix(2)]);
            }
        }
    }
    unlock_back_buffer();
}

/// `paint` for what has slopes, curves or thin lines: `shade` is asked for points between the pixels too (a whole number
/// is the middle of a pixel) and draws the shape at the size it has on the monitor. Its shares go through `hd::rim`, thin
/// lines are `hd::thin` thick. `snapped`: the edges of `rect` are those of the shape.
pub(crate) unsafe fn paint_shape(rect: [i32; 4], snapped: bool, shade: impl Fn(f32, f32) -> (Colour, f32) + Sync) {
    let Some(r) = on_the_screen(rect) else { return };
    hd::both(r, || paint_frame(r, |x, y| shade(x as f32, y as f32)), || hd::paint(r, snapped, &shade));
}

/// In a shade of `shape`: whether a point lies on the thin edge of a rectangle.
#[inline(always)]
pub(crate) fn on_edge(x: f32, y: f32, [x1, y1, x2, y2]: [i32; 4]) -> bool {
    let thin = hd::thin() - 0.5;
    x < x1 as f32 + thin || x > x2 as f32 - thin || y < y1 as f32 + thin || y > y2 as f32 - thin
}

/// In a shade of `shape`: how many of 16 points round (x, y), as far apart as the shape is drawn fine, are in it.
#[inline(always)]
pub(crate) fn sixteen(x: f32, y: f32, inside: impl Fn(f32, f32) -> bool) -> f32 {
    let step = hd::step();
    (0..16).filter(|k| inside(x + ((k % 4) as f32 / 4.0 - 0.375) * step, y + ((k / 4) as f32 / 4.0 - 0.375) * step)).count() as f32 / 16.0
}

/// Paints a mask (shares of a colour, 0 to 255) of wide x high at (left, top): in the frame `mask`, in the sharp picture
/// what `sharp` makes at the size it gets there, `wide2` across. `colour` for a row of so many.
pub(crate) unsafe fn paint_mask([left, top, wide, high]: [i32; 4], mask: &[u8], sharp: impl FnOnce(i32) -> std::rc::Rc<Vec<u8>>, colour: impl Fn(i32, i32) -> Colour) {
    let Some(r) = on_the_screen([left, top, left + wide - 1, top + high - 1]) else { return };
    hd::both(r, || paint_frame(r, |x, y| (colour(y - top, high), mask[((y - top) * wide + x - left) as usize] as f32 / 255.0)), || {
        let wide2 = hd::size(wide);
        let mask = sharp(wide2);
        let high2 = mask.len() as i32 / wide2;
        let middle = |a: i32, b: i32, size: i32| a + (b - a - size) / 2;
        let (left2, top2) = (middle(hd::x(left), hd::x(left + wide), wide2), middle(hd::y(top), hd::y(top + high), high2));
        hd::stamp(left2, top2, wide2, high2, |x, y| (colour(y, high2), mask[(y * wide2 + x) as usize] as f32 / 255.0));
    });
}

/// The distance of a pixel from a point.
pub(crate) fn far(x: f32, y: f32, cx: i32, cy: i32) -> f32 {
    (x - cx as f32).to(y - cy as f32)
}

/// A ring of `width` pixels inside radius `r`, filled clockwise from the top for `share` of it.
unsafe fn ring(cx: i32, cy: i32, r: i32, width: i32, share: f32, colour: Colour) {
    let middle = r as f32 - width as f32 / 2.0;
    paint_shape([cx - r, cy - r, cx + r, cy + r], false, |x, y| {
        let turn = (x - cx as f32).atan2(cy as f32 - y).rem_euclid(core::f32::consts::TAU) / core::f32::consts::TAU;
        (if turn < share { colour } else { EMPTY }, hd::rim(width as f32 / 2.0 + 0.5 - (far(x, y, cx, cy) - middle).abs()))
    });
}

/// The three reputations, 0 to 10,000, as rings in one another.
unsafe fn rings([x1, y1, x2, y2]: [i32; 4], values: &[i32]) {
    let size = (x2 - x1).min(y2 - y1);
    for (i, (&value, colour)) in values.iter().zip([GOLD, GREEN, RED]).enumerate() {
        ring((x1 + x2) / 2, (y1 + y2) / 2, size / 2 - i as i32 * (size / 8 + 2), size / 8, value as f32 / 10000.0, colour);
    }
}

/// The lines of a pitch, own goal left; gives its width and height.
unsafe fn pitch_lines([x1, y1, x2, y2]: [i32; 4]) -> (i32, i32) {
    let (w, h) = (x2 - x1, (y2 - y1).min((x2 - x1) * 64 / 100));
    let (box_w, box_h, goal_w, goal_h) = (w * 16 / 100, h * 28 / 100, w * 6 / 100, h * 13 / 100);
    paint_shape([x1, y1, x2, y1 + h], true, |x, y| {
        let (x, y) = (x - x1 as f32, y - y1 as f32);
        let depth = x.min(w as f32 - x); // from the nearest goal line
        let off = (y - (h / 2) as f32).abs();
        let thin = hd::thin() / 2.0;
        let on = |v: f32, at: i32| (v - at as f32).abs() < thin;
        let area = |bw: i32, bh: i32| on(depth, bw) && off <= bh as f32 || on(off, bh) && depth <= bw as f32;
        let line = on_edge(x, y, [0, 0, w, h]) || on(x, w / 2) || area(box_w, box_h) || area(goal_w, goal_h);
        let circle = hd::rim(1.0 - (far(x, y, w / 2, h / 2) - (h * 15 / 100) as f32).abs());
        ([0x6a, 0x70, 0x78], if line { 1.0 } else { circle })
    });
    (w, h)
}

unsafe fn dot(cx: i32, cy: i32, r: i32, colour: Colour) {
    paint_shape([cx - r - 1, cy - r - 1, cx + r + 1, cy + r + 1], false, |x, y| (colour, hd::rim(r as f32 + 0.5 - far(x, y, cx, cy))));
}

/// A formation: the number of men on each of `SPOTS`, beside one another round the spot.
unsafe fn formation(rect: [i32; 4], men: &[i32]) {
    let (w, h) = pitch_lines(rect);
    let r = (h / 22).max(4);
    for (spot, &n) in SPOTS.iter().zip(men) {
        for k in 0..n {
            let y = spot.3 + (2 * k + 1 - n) as f32 * 0.09;
            let (cx, cy) = (rect[0] + (spot.2 * w as f32) as i32, rect[1] + (y * h as f32) as i32);
            dot(cx, cy, r + 2, [0x18, 0x1b, 0x20]);
            dot(cx, cy, r, if spot.4 == "GK" { GREEN } else { GOLD });
        }
    }
}

/// A pitch with a dot for each of `SPOTS`, coloured by the fit; the first value is the best spot.
unsafe fn pitch(rect: [i32; 4], values: &[i32]) {
    let Some((&best, fits)) = values.split_first() else { return };
    let (x1, y1) = (rect[0], rect[1]);
    let (w, h) = pitch_lines(rect);
    let r = (h / 19).max(3);
    for (i, (spot, &fit)) in SPOTS.iter().zip(fits).enumerate() {
        let (cx, cy) = (x1 + (spot.2 * w as f32) as i32, y1 + (spot.3 * h as f32) as i32);
        if i as i32 == best {
            dot(cx, cy, r + 5, GOLD);
            dot(cx, cy, r + 3, [0x18, 0x1b, 0x20]);
            dot(cx, cy, r + 2, [0x5a, 0xe8, 0x9a]);
        } else {
            dot(cx, cy, r, if fit >= 5 { fit_word(fit).1 } else { [0x2a, 0x2e, 0x34] });
        }
    }
}

/// Five stars from the left: the first value counts the halves that are full, the second picks the colour.
unsafe fn stars([x1, y1, x2, y2]: [i32; 4], values: &[i32]) {
    let &[halves, gold] = values else { return };
    let size = (y2 - y1 - 1).min((x2 - x1) / 6).max(6) & !1; // (even: rows differ by a pixel)
    let radius = size as f32 / 2.0;
    for i in 0..5 {
        let (x, y) = (x1 + size / 2 + i * (size + 4), (y1 + y2 - size) / 2);
        let (cx, cy) = (x as f32 + radius - 0.5, y as f32 + radius - 0.5);
        paint_shape([x, y, x + size, y + size], false, |px, py| {
            let full = 2 * i + 1 < halves || 2 * i + 1 == halves && px < cx;
            let colour = if !full { [0x4a, 0x50, 0x5a] } else if gold != 0 { GOLD } else { GREEN };
            (colour, sixteen(px, py, |x, y| in_star((x - cx) / radius, (y - cy) / radius)))
        });
    }
}

/// A team's last results, "WWDL-", a pill each (X is a draw on penalties); a dash is a match still to come.
unsafe fn form([x1, y1, x2, y2]: [i32; 4], letters: &str, middle: bool) {
    // (one size per resolution: the rows of a table differ by a pixel)
    let step = ((x2 - x1) / 5).min((y2 - y1).min(read_i32(SCREEN_HEIGHT) * 24 / 1080) * 11 / 10);
    let (wide, high) = (step - 3, (step * 8 / 10).min(y2 - y1 - 2));
    let (left, top) = (if middle { (x1 + x2 - 5 * step) / 2 } else { x2 - 5 * step }, (y1 + y2 - high) / 2);
    for (i, letter) in letters.chars().take(5).enumerate() {
        let (colour, letter) = match letter {
            'W' => ([0x3e, 0xa8, 0x6a], "W"),
            'D' | 'X' => ([0x4c, 0x8c, 0xe0], "D"),
            'L' => ([0xd0, 0x50, 0x48], "L"),
            _ => ([0x2c, 0x30, 0x36], ""),
        };
        let x = left + i as i32 * step;
        paint_shape([x, top, x + wide - 1, top + high - 1], true, |px, py| (colour, hd::rim(3.5 - canvas::past_corner(px, py, (x, top, x + wide, top + high), 3.0))));
        let inner = (wide - text_width(1, letter.as_bytes())) / 2;
        text_line([x + inner.max(0), y1, x + wide + 2, y2], 1, [0xff, 0xff, 0xff], letter.as_bytes());
    }
}

/// The colours of the profile's four growth lines.
pub(crate) const GROWTH_COLOURS: [Colour; 4] = [GOLD, [0x5a, 0xc8, 0x8c], [0x5a, 0x9c, 0xe8], [0xe8, 0x7a, 0x5a]];

/// The growth graph's scale: his own values, 2 either side and 6 at least (on 1..20 a +1 was a hair).
fn scale_of(values: &[i32]) -> (i32, i32) {
    let (mut low, mut high) = (values.iter().min().map_or(1, |v| v - 2), values.iter().max().map_or(20, |v| v + 2));
    while high - low < 6 {
        (low, high) = (low - 1, high + 1);
    }
    (low.max(1), high.min(20))
}

/// Four attributes month by month: the first month and year, the last ones, then four values a month.
unsafe fn growth([x1, y1, x2, y2]: [i32; 4], values: &[i32]) {
    if values.len() < 12 {
        return;
    }
    let (dates, values) = values.split_at(4);
    let months = values.len() / 4;
    let (low, high) = scale_of(values);
    let line = exe::font_get_height(1);
    let (left, right, top, bottom) = (x1 + text_width(1, b"20") + 4, x2 - 3, y1 + line / 2, y2 - line - 2);
    let at = |k: usize, v: i32| {
        (left as f32 + (right - left) as f32 * k as f32 / (months - 1) as f32, bottom as f32 - (bottom - top) as f32 * (v.clamp(low, high) - low) as f32 / (high - low).max(1) as f32)
    };
    let grey = [0x9a, 0xa0, 0xa8];
    for v in [low, (low + high) / 2, high] {
        let y = at(0, v).1 as i32;
        paint([left, y, right, y], |_, _| ([0x4a, 0x50, 0x5a], 1.0));
        text_line([x1, y - line / 2, left - 2, y + line / 2], 1, grey, v.to_string().as_bytes());
    }
    for (i, colour) in GROWTH_COLOURS.into_iter().enumerate() {
        for k in 1..months {
            let (a, b) = (at(k - 1, values[4 * (k - 1) + i]), at(k, values[4 * k + i]));
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            paint_shape([a.0 as i32, a.1.min(b.1) as i32 - 1, b.0 as i32, a.1.max(b.1) as i32 + 1], false, |x, y| {
                let along = (((x - a.0) * dx + (y - a.1) * dy) / (dx * dx + dy * dy).max(0.01)).clamp(0.0, 1.0);
                (colour, hd::rim(1.6 - (x - a.0 - along * dx).to(y - a.1 - along * dy)))
            });
        }
    }
    let month = |m: i32, y: i32| {
        const NAMES: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
        format!("{} {:02}", NAMES[(m.clamp(1, 12) - 1) as usize], y)
    };
    let (first, last) = (month(dates[0], dates[1]), month(dates[2], dates[3]));
    text_line([left, y2 - line, x2, y2], 1, grey, first.as_bytes());
    text_line([x2 - text_width(1, last.as_bytes()) - 1, y2 - line, x2 + 1, y2], 1, grey, last.as_bytes());
}

/// The numbers of a drawing's text after its name.
fn numbers(text: &str) -> Vec<i32> {
    text.split(',').filter_map(|v| v.trim().parse().ok()).collect()
}

/// Draws `text` in `rect` when it is a drawing; false when it is the name of a picture.
pub(crate) unsafe fn drawing_of_text(text: &[u8], rect: [i32; 4]) -> bool {
    if news_drawing(text, rect) || squad_drawing(text, rect) || tag_drawing(text, rect) || match_drawing(text, rect) || report_drawing(text, rect) {
        return true;
    }
    let Some((name, values)) = core::str::from_utf8(text).ok().and_then(|t| t.split_once(':')) else { return false };
    match name {
        "rings" => rings(rect, &numbers(values)),
        "pitch" => pitch(rect, &numbers(values)),
        "formation" => formation(rect, &numbers(values)),
        "stars" => stars(rect, &numbers(values)),
        "form" => form(rect, values, false),
        "formmid" => form(rect, values, true), // (under a centred heading)
        "radar" => radar(rect, &numbers(values)),
        "grow" => growth(rect, &numbers(values)),
        _ => return false, // "flag:Belgium" is in the pack
    }
    true
}

#[test]
fn a_drawing_reads_its_numbers() {
    assert_eq!(numbers("9850,9301,x,-1"), [9850, 9301, -1]);
    assert_eq!((scale_of(&[12, 13]), scale_of(&[19, 20]), scale_of(&[1])), ((9, 16), (16, 20), (1, 4)));
    assert_eq!((fit_word(20).0, fit_word(15).0, fit_word(1).0), ("Natural", "Accomplished", "Awkward"));
}
