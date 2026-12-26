use super::*;

// The buttons of the menu bar on the large screen (option `ModernLook`): a thin edge, a coloured picture and under it
// the label in capitals, all labels in one size. The widgets are the game's own, with their picture's number in the
// style (`menu_style`), so a network client draws the same. At 800 x 600 `menu_icon_of_widget` and the game's text do it.

type Colour = [i32; 3];

const LABEL: Colour = [0xd8, 0xdc, 0xe2];
const GO_ON: Colour = [0xe0, 0xb8, 0x50];
const SWITCHED_OFF: Colour = [0x78, 0x80, 0x8c];
/// In Windows from 10 on; without it Windows takes another one, and the size below comes out smaller.
const FACE: &str = "Bahnschrift SemiBold SemiConden"; // (a face's name is cut at 31 characters)
/// The word that decides the size of all labels: the longest one in the bar.
const LONGEST: &str = "COMPETITIONS";

/// The pictures in the order of `MenuIcon`, up to `Forward`: the code in the icon font and the colour.
const ICONS: [(u32, Colour); 17] = [
    (0xf5b0, [0x6c, 0xc0, 0x5a]),  // continue
    (0xea8c, [0x8c, 0xb4, 0xdc]),  // the manager
    (0x1f3c6, [0xf0, 0xc0, 0x4a]), // competitions
    (0xe774, [0x5a, 0xa8, 0xe0]),  // nations & clubs
    (0xe721, [0xb4, 0xc6, 0xd6]),  // find
    (0xe748, [0xe0, 0x9a, 0x50]),  // change player
    (0xf8b0, [0xa0, 0xaa, 0xb6]),  // game options
    (0xe9d9, [0x6c, 0xc0, 0x5a]),  // latest scores
    (0xe8fa, [0x8c, 0xb4, 0xdc]),  // add manager
    (0xe8bd, [0x7c, 0xcf, 0xc0]),  // chat
    (0xe72c, [0xe0, 0x9a, 0x50]),  // restart
    (0xe7e8, [0xd8, 0x5c, 0x50]),  // exit
    (0xea37, [0x6c, 0xc0, 0x5a]),  // tactics
    (0xec4a, [0x5a, 0xa8, 0xe0]),  // commentary speed
    (0xf8ae, [0xe8, 0xb0, 0x48]),  // pause
    (0xedd9, GO_ON),               // back
    (0xedda, GO_ON),               // forward
];

/// Whether the bar has these buttons.
pub(crate) unsafe fn new_menu_bar() -> bool {
    on(Opt::ModernLook) && display_coords_scaled()
}

/// The style of a button that has a picture in the new bar only.
pub(crate) unsafe fn new_bar_style(style: usize, icon: MenuIcon) -> usize {
    if new_menu_bar() { menu_style(style, icon) } else { style }
}

/// The face of a button or a box of the bar; `lit`: pressed, chosen or under the mouse, the last with a gold edge.
pub(crate) unsafe fn menu_tile([x1, y1, x2, y2]: [i32; 4], lit: bool, hover: bool) {
    const RADIUS: f32 = 3.0;
    let face = if lit { ([0x34, 0x48, 0x5e], 0.8) } else { ([0x0d, 0x17, 0x22], 0.7) };
    let edge = if hover { (GO_ON, 0.9) } else { ([0x52, 0x6a, 0x84], 0.8) };
    paint_shape([x1, y1, x2, y2], true, |x, y| {
        let past = canvas::past_corner(x, y, (x1, y1, x2 + 1, y2 + 1), RADIUS);
        if past > RADIUS {
            (edge.0, 0.0)
        } else if on_edge(x, y, [x1, y1, x2, y2]) || past > RADIUS - cm0102_base::hd::thin() {
            edge
        } else {
            face
        }
    });
}

/// Draws the picture and the label of a button of the bar; false: no such button, the game writes its text.
pub(crate) unsafe fn menu_button(item: usize, text_colour: u16) -> bool {
    use display_item as d;
    let style = read_u32(item + d::STYLE);
    if style & MENU_ICON == 0 || !new_menu_bar() {
        return false;
    }
    let Some(&(code, colour)) = ICONS.get((style >> 24 & 0x1f).wrapping_sub(1) as usize) else { return false };
    let (x1, y1, x2, y2) = (read_i32(item + d::X1), read_i32(item + d::Y1), read_i32(item + d::X2), read_i32(item + d::Y2));
    let (width, height) = (x2 - x1 + 1, y2 - y1 + 1);
    let size = height * 34 / 100;
    if size < 6 || width < 30 {
        return false;
    }
    let text = core::ffi::CStr::from_ptr((item + d::TEXT) as *const _).to_bytes();
    let off = read_u32(item + d::TEXT_FLAGS) & 0x20 != 0;
    let top = y1 + if text.is_empty() { (height - size) / 2 } else { height * 9 / 100 };
    let c = if off { SWITCHED_OFF } else { colour };
    draw_mask(Mask::Icon(code), size, [x1 + (width - size) / 2, top, size], c.map(|v| (v * 5 / 4).min(255)), c.map(|v| v * 4 / 5));
    if !text.is_empty() && text.iter().all(u8::is_ascii_digit) {
        // the last seconds before the game goes on: large, in the game's font and colour
        let c = unpack_pixel(text_colour as u32, SCREEN_PIXEL_FORMAT);
        canvas::text_at((x1 + x2) / 2, y1 + height / 5, y2 + height / 5, read_u16(item + d::FONT) as u32, c, text, 1);
        return true;
    }
    let room = width - 10;
    let high = label_size(room, height * 24 / 100);
    let lines = two_lines(&cmui::latin1(text).to_uppercase(), |s| text_extent(s, FACE, high, 600));
    let c = if off {
        SWITCHED_OFF
    } else if style >> 24 & 0x1f == MenuIcon::Continue as u32 || style >> 24 & 0x1f == MenuIcon::Scores as u32 {
        GO_ON
    } else {
        LABEL
    };
    let foot = y1 + height * (if lines.len() > 1 { 68 } else { 80 }) / 100; // where the first line stands
    for (k, line) in lines.into_iter().enumerate() {
        draw_mask(Mask::Line(line), high, [x1 + 5, foot + k as i32 * (high + 1) - high, room], c, c);
    }
    true
}

/// A label in at most two lines: as the text has them, else broken where the wider half is narrowest.
fn two_lines(text: &str, width: impl Fn(&str) -> i32) -> Vec<String> {
    let given: Vec<&str> = text.split('\n').map(str::trim).filter(|l| !l.is_empty()).collect();
    if given.len() == 2 {
        return given.into_iter().map(str::to_string).collect();
    }
    let words: Vec<&str> = text.split_whitespace().collect();
    (1..words.len())
        .map(|k| vec![words[..k].join(" "), words[k..].join(" ")])
        .min_by_key(|l| width(&l[0]).max(width(&l[1])))
        .unwrap_or_else(|| vec![words.join(" ")])
}

/// A picture `from` pixels wide made `to` wide: a label too long for its button gets narrower letters of the same height.
fn narrower(mask: &[u8], from: usize, to: usize) -> Vec<u8> {
    mask.chunks(from)
        .flat_map(|row| {
            (0..to).map(move |x| {
                let part = &row[x * from / to..((x + 1) * from).div_ceil(to)];
                (part.iter().map(|&v| v as usize).sum::<usize>() / part.len()) as u8
            })
        })
        .collect()
}

#[derive(Clone, PartialEq)]
enum Mask {
    Icon(u32),
    Line(String),
}

/// The largest size, at most `most`, in which the longest word fits in `room`; kept, as every button asks for it.
unsafe fn label_size(room: i32, most: i32) -> i32 {
    thread_local! { static SIZE: core::cell::Cell<([i32; 2], i32)> = const { core::cell::Cell::new(([0; 2], 0)) }; }
    let (asked, size) = SIZE.get();
    if asked == [room, most] {
        return size;
    }
    let size = (8..=most).rev().find(|&h| text_extent(LONGEST, FACE, h, 600) <= room).unwrap_or(8);
    SIZE.set(([room, most], size));
    size
}

/// A picture `high` × `high`, or a line of a label in letters of `high` pixels, `wide` across; kept for the next time.
unsafe fn mask_of(what: Mask, high: i32, wide: i32) -> std::rc::Rc<Vec<u8>> {
    type Kept = Vec<((Mask, i32, i32), std::rc::Rc<Vec<u8>>)>;
    thread_local! { static MASKS: core::cell::RefCell<Kept> = const { core::cell::RefCell::new(Vec::new()) }; }
    let key = (what, high, wide);
    if let Some(m) = MASKS.with_borrow(|masks| masks.iter().find(|m| m.0 == key).map(|m| m.1.clone())) {
        return m;
    }
    let mask = match &key.0 {
        Mask::Icon(code) => {
            let glyph = char::from_u32(*code).unwrap_or(' ').to_string();
            text_mask(&glyph, icon_face(*code), high * 9 / 10, 700, [high, high], 0)
        }
        Mask::Line(text) => {
            let need = text_extent(text, FACE, high, 600) + 2;
            let mask = text_mask(text, FACE, high, 600, [need.max(wide), high * 5 / 4], high);
            if need > wide { narrower(&mask, need as usize, wide as usize) } else { mask }
        }
    };
    let mask = std::rc::Rc::new(mask);
    MASKS.with_borrow_mut(|masks| {
        if masks.len() >= 200 {
            masks.clear(); // (the names of a season's opponents)
        }
        masks.push((key, mask.clone()));
    });
    mask
}

/// Paints a mask (`mask_of`) `wide` across, from one colour at its top to another at its foot.
unsafe fn draw_mask(what: Mask, size: i32, [left, top, wide]: [i32; 3], from: Colour, to: Colour) {
    let mask = mask_of(what.clone(), size, wide);
    paint_mask([left, top, wide, mask.len() as i32 / wide], &mask, |wide| mask_of(what, cm0102_base::hd::size(size), wide),
        |down, high| [0, 1, 2].map(|k| from[k] + (to[k] - from[k]) * down / high));
}

#[test]
fn menu_labels_fit_in_two_lines() {
    let lines = |s: &str| two_lines(s, |l| l.chars().count() as i32);
    assert_eq!(lines("COMPETITIONS"), ["COMPETITIONS"]);
    assert_eq!(lines("NATIONS & CLUBS"), ["NATIONS", "& CLUBS"]);
    assert_eq!(lines("ASTON VILLA TACTICS"), ["ASTON VILLA", "TACTICS"]);
    assert_eq!(lines("JAN VAN\nDEN BERG"), ["JAN VAN", "DEN BERG"]);
    assert_eq!(lines(""), [""]);
    // two rows of three pixels to two: every pixel counts
    assert_eq!(narrower(&[0, 90, 30, 60, 60, 60], 3, 2), [45, 60, 60, 60]);
}
