use super::*;

// Bars behind the values of a profile (option `AttributeBars`). The screen that adds the value puts its level, 1 to 20,
// in the free high bits of the widget's style; the style goes to a network client whole, so the client draws the same
// bar and each player's own option says whether it shows.

/// The level's place in `display_item::STYLE`, and the bit of an attribute: a scale that stretches the top, and a star.
const LEVEL_SHIFT: u32 = 24;
const ATTRIBUTE: u32 = 0x2000_0000;

/// The style bits of an attribute's value cell.
pub(crate) fn attribute_bar(value: i32) -> u32 {
    if value > 0 { (value.min(20) as u32) << LEVEL_SHIFT | ATTRIBUTE } else { 0 }
}

/// The style bits of a cell with a share, in percent.
pub(crate) fn percent_bar(percent: i32) -> u32 {
    ((percent / 5).clamp(1, 20) as u32) << LEVEL_SHIFT
}

/// The style bits of a cell that is filled whole in the colour of a level (levels 21 to 30 in the style).
pub(crate) fn level_tile(level: i32) -> u32 {
    (20 + (level / 2).clamp(1, 10) as u32) << LEVEL_SHIFT
}

/// The level of a cell with a red cross at its left and no bar (the levels of values end at 30).
const CROSS: u32 = 31;

/// The style bits of a cell with the red cross of an injured player.
pub(crate) fn cross_mark() -> u32 {
    CROSS << LEVEL_SHIFT
}

/// Draws that cross at the left of the widget when its style has the mark (from `picture_of_widget`, so it shows
/// without option `AttributeBars` too); its text stays as it is.
pub(crate) unsafe fn cross_of_widget(item: usize) { // (one call, in crests.rs)
    use display_item as d;
    if read_u32(item + d::STYLE) >> LEVEL_SHIFT & 0x1f != CROSS {
        return;
    }
    let (x1, y1, y2) = (read_i32(item + d::X1), read_i32(item + d::Y1), read_i32(item + d::Y2));
    let (middle, arm) = ((y1 + y2) / 2, ((y2 - y1) * 30 / 100).max(3));
    let (centre, half) = (x1 + arm + 3, (arm / 3).max(1));
    paint([centre - arm, middle - arm, centre + arm, middle + arm], |x, y| {
        ([0xd8, 0x30, 0x30], if (x - centre).abs() <= half || (y - middle).abs() <= half { 1.0 } else { 0.0 })
    });
}

/// Red, orange, olive, green: the colour of a level.
fn level_colour(level: i32) -> [i32; 3] {
    const STOPS: [(i32, [i32; 3]); 5] =
        [(1, [0xc8, 0x4e, 0x44]), (8, [0xd6, 0x86, 0x46]), (12, [0xc4, 0xb0, 0x4e]), (16, [0x7c, 0xb0, 0x58]), (20, [0x3e, 0xa8, 0x6a])];
    let k = STOPS.iter().position(|s| s.0 >= level).unwrap_or(4).max(1);
    let ((a, from), (b, to)) = (STOPS[k - 1], STOPS[k]);
    core::array::from_fn(|i| from[i] + (to[i] - from[i]) * (level - a) / (b - a))
}

/// The length of a bar in `width`; an attribute's scale starts at 7, so 15 to 20 is a third of it.
fn length(level: i32, width: i32, attribute: bool) -> i32 {
    match (attribute, level > 7) {
        (false, _) => width * level / 20,
        (_, true) => width * 8 / 100 + width * 92 / 100 * (level - 7) / 13,
        _ => width * 8 / 100 * level / 7,
    }
}

/// Whether (x, y), from the centre in radii, lies in a star with five points.
pub(crate) fn in_star(x: f32, y: f32) -> bool {
    star_edge(x, y) >= 0.0
}

/// How far (x, y) lies inside the star's edge (asked up to 16 times for a pixel: no angle functions here).
fn star_edge(x: f32, y: f32) -> f32 {
    // the sine and cosine of the points at 0, 72 and 144 degrees from the top; the other two are mirrored
    const POINTS: [(f32, f32); 3] = [(0.0, 1.0), (0.951_056_5, 0.309_017), (0.587_785_25, -0.809_017)];
    const HALF: (f32, f32) = (0.587_785_25, 0.809_017); // of half a fifth
    let (x, up) = (x.abs(), -y);
    let (mut along, mut across) = (f32::MIN, 0.0);
    for (sin, cos) in POINTS {
        let a = x * sin + up * cos;
        if a > along {
            (along, across) = (a, (x * cos - up * sin).abs());
        }
    }
    // the edge runs from the inner corner (0.42 out, half a fifth beside the point) to the point
    let (qx, qy) = (HALF.1 * along + HALF.0 * across, HALF.0 * along - HALF.1 * across);
    (HALF.1 - 0.42) * qy - HALF.0 * (qx - 0.42)
}

#[test]
fn star_as_the_angles_give() {
    let fifth = core::f32::consts::TAU / 5.0;
    for i in 0..40_000 {
        let (x, y) = ((i % 200) as f32 / 90.0 - 1.1, (i / 200) as f32 / 90.0 - 1.1);
        let turn = (x.atan2(-y).rem_euclid(fifth) - fifth / 2.0).abs();
        let (r, px, py) = (x.hypot(y), (fifth / 2.0).cos(), (fifth / 2.0).sin());
        let edge = (px - 0.42) * r * turn.sin() - py * (r * turn.cos() - 0.42);
        assert!((edge - star_edge(x, y)).abs() < 1e-5, "{x} {y}");
    }
}

/// Draws the bar of a widget whose face is drawn; false when it has none (style 0x1000010 is the separator of a menu).
pub(crate) unsafe fn bar_of_widget(item: usize) -> bool {
    use display_item as d;
    let style = read_u32(item + d::STYLE);
    let (level, attribute) = ((style >> LEVEL_SHIFT & 0x1f) as i32, style & ATTRIBUTE != 0);
    if level == 0 || level == CROSS as i32 || style & MENU_ICON != 0 || style == 0x1000010 {
        return false;
    }
    let (x1, y1, x2, y2) = (read_i32(item + d::X1), read_i32(item + d::Y1) + 2, read_i32(item + d::X2), read_i32(item + d::Y2) - 2);
    let size = (y2 - y1 - 1).max(6);
    let track = x2 - x1 + 1 - if attribute { size + 4 } else { 0 };
    let (level, filled) = if level > 20 { ((level - 20) * 2, track) } else { (level, length(level, track, attribute)) };
    let c = level_colour(level);
    // the bar brightens to its end
    paint([x1, y1, x1 + track - 1, y2], |x, _| {
        (if x - x1 < filled { c.map(|v| v * (75 * filled + 25 * (x - x1)) / (100 * filled)) } else { [0x24, 0x27, 0x2d] }, 1.0)
    });
    if attribute && level >= 19 {
        let star = if level == 20 { [0xe0, 0xb8, 0x50] } else { [0xc0, 0xc6, 0xd0] };
        let (radius, cx, cy) = (size as f32 / 2.0, x2 as f32 - size as f32 / 2.0, (y1 + y2) as f32 / 2.0);
        paint_shape([(x2 - size).max(x1), y1, x2, y2], false, |x, y| (star, sixteen(x, y, |x, y| in_star((x - cx) / radius, (y - cy) / radius))));
    }
    true
}

#[test]
fn bars_grow_and_stars_have_points() {
    assert_eq!(length(20, 1300, true), 1300);
    assert!((1..20).all(|v| length(v, 1300, true) < length(v + 1, 1300, true)));
    assert_eq!(attribute_bar(0), 0);
    assert_eq!((level_tile(-3) >> 24, level_tile(20) >> 24), (21, 30));
    assert_eq!(level_colour(20), [0x3e, 0xa8, 0x6a]);
    assert!(in_star(0.0, 0.0) && in_star(0.0, -0.95) && !in_star(0.0, 0.8)); // a point on top, none below
}
