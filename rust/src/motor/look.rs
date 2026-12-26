use super::*;

#[path = "menu_bar_look.rs"]
mod menu_bar_look;
pub(crate) use self::menu_bar_look::{menu_button, new_bar_style, new_menu_bar};

// The look of the Modern UI (option `ModernLook`): the interface colours, the background picture and the faces of the
// widgets. It is part of the drawing routines themselves: a widget knows whether it is a menu row, highlighted or a
// button, so nothing is drawn over a finished screen, and a network client, which draws the same widgets, looks the same.

use cm0102_base::hd;

type Rgb = [u8; 3];

const SIDEBAR: Rgb = [0x1c, 0x28, 0x34];
const BOX: Rgb = [0x12, 0x1a, 0x24];
const SELECTED: Rgb = [0x4c, 0x42, 0x24];
const GOLD: Rgb = [0xe0, 0xb8, 0x50];
const LIGHT: Rgb = [0xd8, 0xdc, 0xe2];
const MUTED: Rgb = [0x78, 0x80, 0x8c];
/// The text of a switched off button.
const OFF_TEXT: Rgb = [0x98, 0xa0, 0xac];
const BUTTON: Rgb = [0x2b, 0x47, 0x66];
const BUTTON_PRESSED: Rgb = [0x3a, 0x5c, 0x82];
const MENU_ROW: [Rgb; 2] = [[0x20, 0x2b, 0x37], [0x26, 0x32, 0x40]];
/// The faces from top to bottom, and their thin edges.
const BUTTON_FACE: [Rgb; 2] = [[0x3a, 0x57, 0x76], [0x1e, 0x32, 0x4a]];
const PRESSED_FACE: [Rgb; 2] = [[0x4c, 0x70, 0x98], [0x2c, 0x48, 0x68]];
const OFF_FACE: [Rgb; 2] = [[0x20, 0x28, 0x32], [0x17, 0x1e, 0x27]];
const STEEL: Rgb = [0x5e, 0x7c, 0x9a];
const PALE_GOLD: Rgb = [0xc2, 0xa2, 0x58];
/// The panels, and the slot of a player in the squad table with its edge.
pub(crate) const GLASS: [i32; 3] = [0x13, 0x1c, 0x27];
pub(crate) const SLOT: Rgb = [0x1c, 0x21, 0x28];
const SLOT_EDGE: Rgb = [0x4a, 0x5a, 0x6e];
/// The thin edge of a list or a page.
const PANEL_EDGE: Rgb = [0x5a, 0x74, 0x90];
/// The colour of a title that asks for the dark header with a gold line (CM Challenge); any other keeps its club's colours.
pub(crate) unsafe fn dark_header() -> u16 {
    pixel(SIDEBAR)
}
/// Its place in the 800 x 600 layout (`screen_manager_add_screen_title`; the profile and the news make it as an area).
const HEADER: [i32; 4] = [0x64, 0xa, 0x316, 0x46];

/// The interface colour words (`gui_init_palette_colours`) and the colour each one gets.
const COLOURS: &[(usize, Rgb)] = &[
    (0xaebe04, [0x26, 0x34, 0x44]), // dark blue: panels and title bars
    (0xaebdd6, [0x1f, 0x2a, 0x36]), // navy
    (0xaebdf0, [0x4a, 0x50, 0x5a]), // blue
    (0xaebdde, [0x5a, 0x62, 0x6e]), // azure
    (0xae3192, [0x24, 0x2f, 0x3c]), // dark purple
    (0xae3148, [0x36, 0x44, 0x54]), // purple
    (0xaebdec, GOLD),               // yellow
    (0xaebdee, [0xf0, 0xd8, 0x98]), // pale yellow
    (0xae3152, LIGHT),              // cyan
    (0xaebde8, [0xb8, 0xc0, 0xca]), // pale cyan
    (0xae3150, [0x26, 0x29, 0x2f]), // dark green: dialogs
];
/// `gui_add_tab_bar` makes its colour once: the flag that it did, and the colour.
const TAB_COLOUR_MADE: usize = 0xb0be34;
const TAB_COLOUR: usize = 0xb0be36;

unsafe fn pixel(c: Rgb) -> u16 {
    pack_pixel(c[0], c[1], c[2], SCREEN_PIXEL_FORMAT)
}

/// Whether `colour` is one of the greys the exes give their buttons (0x8410, or 0x5acb with the darker buttons).
unsafe fn is_button_grey(colour: u16) -> bool {
    colour == read_u16(G_GUI_COLOUR_GREY) || colour == pixel([0x84, 0x82, 0x84]) || colour == pixel([0x5a, 0x59, 0x5a])
}

/// The interface colours, after the game set its own.
pub(crate) unsafe fn look_colours() {
    for &(word, c) in COLOURS {
        write_u16(word, pixel(c));
    }
    write_u8(TAB_COLOUR_MADE, 1);
    write_u16(TAB_COLOUR, pixel(SIDEBAR));
}

/// A panel of the game: no gradients (a downward one, the menu bar's, in the bar's colour), the selected row dark gold,
/// a grey one (scroll bars) steel blue.
pub(crate) unsafe fn look_panel(flags: u32, colour: u32) -> (u32, u32) {
    if flags & 0x1e == 8 {
        (flags & !8 | 0x10, pixel(SIDEBAR) as u32)
    } else if flags & 0x1e == 4 {
        (flags & !4 | 0x10, colour)
    } else if flags == 0x210 {
        (flags, pixel(SELECTED) as u32)
    } else if colour as u16 == pixel([0, 0x38, 0]) {
        (flags, pixel(BOX) as u32) // the boxes over a screen: the game settings
    } else if flags == 0x30 && colour as u16 == pixel([0, 0x30, 0x70]) {
        (flags, pixel(BOX) as u32) // and a question
    } else if flags & !0x40 == 0x30 && is_button_grey(colour as u16) {
        (flags, pixel(if flags & 0x40 != 0 { BUTTON_PRESSED } else { BUTTON }) as u32)
    } else {
        (flags, colour)
    }
}

/// The dark glass of a panel: the picture behind it shows through (`options::picture_percent`). A large one has a thin edge.
pub(crate) unsafe fn look_glass(rect: [i32; 4]) {
    let [x1, y1, x2, y2] = rect;
    let framed = x2 - x1 >= 200 && y2 - y1 >= 36;
    let edge = PANEL_EDGE.map(|v| v as i32);
    let glass = 1.0 - crate::options::picture_percent() as f32 / 100.0;
    let high = (y2 - y1).max(1);
    if !framed {
        return paint(rect, |_, _| (GLASS, glass));
    }
    paint_shape(rect, true, |x, y| {
        let past = canvas::past_corner(x, y, (x1, y1, x2 + 1, y2 + 1), 6.0);
        if on_edge(x, y, rect) || past > 6.5 - hd::thin() {
            (edge, hd::rim(6.5 - past).clamp(0.0, 0.9))
        } else {
            (GLASS.map(|v| v + 9 - (14.0 * (y - y1 as f32) / high as f32) as i32), glass) // (a little lighter at the top)
        }
    });
}

/// A face with round corners from the first colour at the top to the second at the bottom, in a thin edge.
unsafe fn face([x1, y1, x2, y2]: [i32; 4], [top, bottom]: [Rgb; 2], edge: Rgb, radius: i32, share: f32) {
    let (high, r) = ((y2 - y1).max(1), radius as f32);
    paint_shape([x1, y1, x2, y2], true, |x, y| {
        let past = canvas::past_corner(x, y, (x1, y1, x2 + 1, y2 + 1), r);
        if on_edge(x, y, [x1, y1, x2, y2]) || past > r + 0.5 - hd::thin() {
            return (edge.map(|v| v as i32), hd::rim(r + 0.5 - past));
        }
        let down = (y - y1 as f32) / high as f32;
        let c = |k: usize| (top[k] as f32 + (bottom[k] as f32 - top[k] as f32) * down + 4.0).clamp(0.0, 255.0) as i32;
        ([c(0), c(1), c(2)], share)
    });
}

/// Whether a rectangle on the screen is the whole header.
unsafe fn is_header(rect: [i32; 4]) -> bool {
    rect.iter().zip(canvas::on_screen(HEADER)).all(|(a, b)| (a - b).abs() <= 2)
}

/// Draws the face of a screen's header, a widget or an area; false when it is something else.
pub(crate) unsafe fn look_header(rect: [i32; 4], style: u32, colour: u16) -> bool {
    if style & 0x30 != 0x30 || !is_header(rect) {
        return false;
    }
    let [x1, y1, x2, y2] = rect;
    if colour != dark_header() {
        let c = unpack_pixel(colour as u32, SCREEN_PIXEL_FORMAT);
        let foot = if c.iter().all(|&v| v >= 0xb0) { 88 } else { 66 }; // (a white one stays white)
        if on(Opt::CalmLook) {
            // the club's colour a little softer, nearly flat
            let grey = c.iter().map(|&v| v as i32).sum::<i32>() / 3;
            let soft = |percent: i32| c.map(|v| ((v as i32 * 90 + grey * 10) / 100 * percent / 100) as u8);
            face(rect, [soft(96), soft(foot.max(78))], PALE_GOLD, 6, 1.0);
            return true;
        }
        face(rect, [c.map(|v| (v as i32 + (255 - v as i32) * 14 / 100) as u8), c.map(|v| (v as i32 * foot / 100) as u8)], PALE_GOLD, 6, 1.0);
        return true;
    }
    exe::graphics_draw_rect(x1, y1, x2, y2, 4, pixel(SIDEBAR) as u32);
    exe::graphics_draw_rect(x1, y2 - ((y2 - y1) / 30).max(1), x2, y2, 4, pixel(GOLD) as u32);
    true
}

/// Every second row of a list a little lighter (option `CalmLook`). A list made of several areas over each other gets
/// them once, from the first.
pub(crate) unsafe fn stripe_rows(area: usize) {
    use area_fields as a;
    let is_list = |at: usize| {
        read_u32(at + a::IS_OPEN) != 0 && read_u8(at + a::ROW_COUNT) >= 8 && read_u8(at + a::COLUMN_COUNT) >= 3 && read_i16(at + a::OWNER_ITEM) == -1
            && read_u32(at + a::FLAGS) & area_fields_flags::GRID_ONLY == 0
    };
    let rect = |at: usize| [0, 4, 8, 0xc].map(|k| read_i32(at + k));
    let [x1, y1, x2, y2] = rect(area);
    if !on(Opt::CalmLook) || !on(Opt::ModernLook) || !is_list(area) || x2 - x1 < 200 {
        return;
    }
    let first = area - read_i16(area + a::AREA_INDEX) as usize * display_list::AREA_SIZE;
    for k in 0..read_i16(area + a::AREA_INDEX) as usize {
        let other = first + k * display_list::AREA_SIZE;
        let [ox1, oy1, ox2, oy2] = rect(other);
        if is_list(other) && ox1 < x2 && x1 < ox2 && oy1 < y2 && y1 < oy2 {
            return;
        }
    }
    // (only down to the last row with something in it, and only a real list: more than two texts a row)
    let texts = || (0..read_i16(area + a::ITEM_COUNT)).map(|k| area_list_item(area, k)).filter(|&item| read_u8(item + display_item::TEXT) != 0);
    let last = texts().map(|item| read_i32(item + display_item::ROW)).max().unwrap_or(0);
    if texts().count() as i32 <= 2 * (last + 1) {
        return;
    }
    for row in (1..(read_u8(area + a::ROW_COUNT) as i32).min(last + 1) as usize).step_by(2) {
        let (top, foot) = (y1 + read_i32(area + a::ROW_STARTS + row * 4), y1 + read_i32(area + a::ROW_ENDS + row * 4));
        paint([x1 + 1, top, x2 - 1, foot.min(y2)], |_, _| ([0xb0, 0xc8, 0xe8], 0.055));
    }
}

unsafe fn rect_of(item: usize) -> [i32; 4] {
    use display_item as d;
    [read_i32(item + d::X1), read_i32(item + d::Y1), read_i32(item + d::X2), read_i32(item + d::Y2)]
}

/// Whether a widget stands in the header (a button may start above it), and is no row of a menu that opens over it.
unsafe fn in_header(item: usize) -> bool {
    let ([left, _, right, bottom], [x1, _, x2, y2]) = (canvas::on_screen(HEADER), rect_of(item));
    let area = read_i16(item + display_item::AREA);
    x1 >= left - 2 && x2 <= right + 2 && y2 <= bottom + 2 && (area == -1 || read_i16(guio_area_of(item, area) + area_fields::OWNER_ITEM) == -1)
}

/// How far a header's title moves up: under it stand the place in the table, the form and the like.
pub(crate) unsafe fn look_title_lift(item: usize) -> i32 {
    let [x1, y1, x2, y2] = rect_of(item);
    if is_title(item) && is_header([x1, y1, x2, y2]) && (read_u16(item + display_item::COLOUR) == dark_header() || title_has_club(item)) { (y2 - y1) / 8 } else { 0 }
}

/// The text colour of a choice that is not the chosen one, in the settings boxes: the game's green, light grey in the look.
pub(crate) unsafe fn look_option() -> u16 {
    if on(Opt::ModernLook) { pixel([0xb8, 0xc0, 0xca]) } else { exe::graphics_rgb_to_pixel(0, 0xc0, 0, 0) as u16 }
}

/// The face and the text of the chosen one in a list.
pub(crate) unsafe fn look_selected() -> [u16; 2] {
    [pixel(SELECTED), pixel(GOLD)]
}

/// A selected tile in white (a white club's colour), which becomes dark gold.
unsafe fn is_white_tile(style: u32, colour: u16) -> bool {
    style & 0x103e == 0x30 && style & 0x840 != 0 && unpack_pixel(colour as u32, SCREEN_PIXEL_FORMAT).iter().all(|&c| c >= 0xd0)
}

/// The font of a widget's text: on the large screen the tabs and buttons get it up to two sizes larger, as far as it fits (not font 0, the symbols).
pub(crate) unsafe fn look_font(item: usize) -> u16 {
    use display_item as d;
    let font = read_u16(item + d::FONT);
    let [x1, y1, x2, y2] = rect_of(item);
    let (width, height) = (x2 - x1 + 1, y2 - y1 + 1);
    let tab = is_tab(read_u32(item + d::STYLE), read_u16(item + d::COLOUR));
    let centred = read_u32(item + d::TEXT_FLAGS) & 0x45 == 4;
    if font == 0 || !display_coords_scaled() || height < 30 || !centred || read_u32(item + d::FLAGS) & 8 != 0 || !(tab || look_is_button(item)) || in_header(item) {
        return font;
    }
    let room = width - if read_i16(item + guio_more::POPUP_AREA) != -1 { 44 } else { 12 }; // (the arrow, and as much on the other side)
    (font + 1..=(font + 2).min(4)).rev()
        .find(|&f| exe::font_text_width(f as usize, (item + d::TEXT) as *const u8) <= room && exe::font_get_height(f as i32) <= height - 4)
        .unwrap_or(font)
}

/// The arrow of a widget that opens a menu: two strokes, on the side and in the direction of the game's own glyph.
pub(crate) unsafe fn look_chevron(item: usize, glyph: usize, at_left: bool, dx: i32, dy: i32, colour: u32) {
    use display_item as d;
    let [x1, y1, x2, y2] = rect_of(item);
    let alone = read_u8(item + d::TEXT) == 0;
    let s = (if display_coords_scaled() { 5 } else { 3 }) * (if alone { 3 } else { 2 }) / 2;
    let x = dx + if read_u8(item + d::TEXT) == 0 { (x1 + x2) / 2 } else if at_left { x1 + 2 * s } else { x2 - 2 * s };
    let x = if on(Opt::CalmLook) && !alone && look_is_button(item) { x + if at_left { s } else { -s } } else { x };
    let y = dy + (y1 + y2) / 2;
    let light = look_is_button(item) || is_tab(read_u32(item + d::STYLE), read_u16(item + d::COLOUR));
    let c = if light { LIGHT } else { unpack_pixel(look_glyph(x, y, colour), SCREEN_PIXEL_FORMAT) };
    let (x, y, s, h) = (x as f32 + 0.5, y as f32 + 0.5, s as f32, s as f32 / 2.0);
    // the tip, and the two ends
    let [tip, a, b] = match glyph {
        GLYPH_POPUP_ABOVE => [(0.0, -h), (-s, h), (s, h)],
        GLYPH_POPUP_BELOW => [(0.0, h), (-s, -h), (s, -h)],
        GLYPH_POPUP_LEFT => [(-h, 0.0), (h, -s), (h, s)],
        _ => [(h, 0.0), (-h, -s), (-h, s)],
    };
    for end in [a, b] {
        canvas::seg(x + end.0, y + end.1, x + tip.0, y + tip.1, 1.7, c);
    }
}

/// Whether the face of a widget lets through what is behind it, which must be kept: a button with round corners, a tab.
pub(crate) unsafe fn look_keeps_back(item: usize) -> bool {
    look_is_button(item) || is_tab(read_u32(item + display_item::STYLE), read_u16(item + guio_fields::COLOUR))
}

unsafe fn is_tab(style: u32, colour: u16) -> bool {
    style & 0x103e == 0x30 && colour == pixel(SIDEBAR)
}

/// The colour of a dropdown menu around its rows.
pub(crate) unsafe fn look_menu_frame() -> u16 {
    pixel([0x4e, 0x56, 0x63])
}

/// A text box: the engraved text of a switched off button does not show on a dark face, it becomes plain grey text.
pub(crate) unsafe fn look_text_box(flags: u32, colour: u32) -> (u32, u32) {
    if flags & 0x20 != 0 { (flags & !0x20, pixel(OFF_TEXT) as u32) } else { (flags, colour) }
}

/// The colour of a glyph (an arrow, a mark): black does not show on a dark face.
pub(crate) unsafe fn look_glyph(x: i32, y: i32, colour: u32) -> u32 {
    let dark = || unpack_pixel(read_back_buffer_pixel(x, y) as u32, SCREEN_PIXEL_FORMAT).iter().all(|&c| c < 0x80);
    if colour as u16 == read_u16(G_GUI_COLOUR_BLACK) && dark() { pixel(LIGHT) as u32 } else { colour }
}

/// The pictures of the menu bar's buttons: Windows' own icon font (Segoe Fluent Icons, on Windows 10 Segoe MDL2 Assets,
/// with the same codes) and a trophy of Segoe UI Symbol.
#[derive(Clone, Copy)]
#[repr(u32)]
pub(crate) enum MenuIcon { Continue = 1, Manager, Competitions, Nations, Find, ChangePlayer, Options, Scores, AddManager, Chat, Restart, Exit, Tactics, Speed, Pause, Back, Forward, Challenge, Coach }
const ICON_CODES: [u32; 19] = [0xe768, 0xe77b, 0x1f3c6, 0xe774, 0xe721, 0xe748, 0xe713, 0xe9d9, 0xe8fa, 0xe8bd, 0xe72c, 0xe7e8, 0xea37, 0xec4a, 0xe769, 0xedd9, 0xedda, 0xe735, 0xe99a];
/// The style bit of a menu bar button with a picture; its number stands where a bar has its level (`bars.rs`).
pub(crate) const MENU_ICON: u32 = 0x8000_0000;

/// The style bit of a button of a big menu (`gui_add_menu_buttons`): the look draws a thin line round it.
pub(crate) const LINED: u32 = 0x2000_0000; // (an attribute of level 0: no bar)

pub(crate) unsafe fn line_round(item: usize) {
    use display_item as d;
    let (x1, y1, x2, y2) = (read_i32(item + d::X1), read_i32(item + d::Y1), read_i32(item + d::X2), read_i32(item + d::Y2));
    let colour = pixel([0x4a, 0x52, 0x5e]) as u32;
    for (far, a, b, c, e) in [(false, x1, y1, x2, y1), (true, x1, y2, x2, y2), (false, x1, y1, x1, y2), (true, x2, y1, x2, y2)] {
        hd::at_far_end(far, || exe::graphics_draw_rect(a, b, c, e, 4, colour));
    }
}

/// The style of a menu bar button with its picture.
pub(crate) unsafe fn menu_style(style: usize, icon: MenuIcon) -> usize {
    if on(Opt::ModernLook) { style | MENU_ICON as usize | (icon as usize) << 24 } else { style }
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateFontW(h: i32, w: i32, esc: i32, orient: i32, weight: i32, italic: u32, underline: u32, strike: u32, charset: u32, out: u32, clip: u32, quality: u32, pitch: u32, face: *const u16) -> usize;
    fn CreateCompatibleDC(dc: usize) -> usize;
    fn CreateDIBSection(dc: usize, info: *const [u32; 11], usage: u32, bits: *mut *mut u32, section: usize, offset: u32) -> usize;
    fn SelectObject(dc: usize, object: usize) -> usize;
    fn DeleteObject(object: usize) -> i32;
    fn DeleteDC(dc: usize) -> i32;
    fn SetTextColor(dc: usize, colour: u32) -> u32;
    fn SetBkMode(dc: usize, mode: i32) -> i32;
    fn SetTextAlign(dc: usize, align: u32) -> u32;
    fn TextOutW(dc: usize, x: i32, y: i32, text: *const u16, count: i32) -> i32;
    fn GetTextExtentPoint32W(dc: usize, text: *const u16, count: i32, size: *mut [i32; 2]) -> i32;
}

/// A font of Windows with letters of `high` pixels, smooth.
unsafe fn windows_font(face: &str, high: i32, weight: i32) -> usize {
    let face: Vec<u16> = face.encode_utf16().chain([0]).collect();
    CreateFontW(-high, 0, 0, 0, weight, 0, 0, 0, 1, 0, 0, 4, 0, face.as_ptr()) // default charset, smooth
}

/// The width in pixels of a text in a font of Windows.
unsafe fn text_extent(text: &str, face: &str, high: i32, weight: i32) -> i32 {
    let text: Vec<u16> = text.encode_utf16().collect();
    let dc = CreateCompatibleDC(0);
    let font = windows_font(face, high, weight);
    let old = SelectObject(dc, font);
    let mut size = [0i32; 2];
    GetTextExtentPoint32W(dc, text.as_ptr(), text.len() as i32, &mut size);
    SelectObject(dc, old);
    DeleteObject(font);
    DeleteDC(dc);
    size[0]
}

/// A line of text in the middle of `w` × `h` pixels, from the top or (`foot` not 0) standing on that row, as shares of
/// its colour (0 to 255).
unsafe fn text_mask(text: &str, face: &str, high: i32, weight: i32, [w, h]: [i32; 2], foot: i32) -> Vec<u8> {
    let text: Vec<u16> = text.encode_utf16().collect();
    let dc = CreateCompatibleDC(0);
    let mut bits: *mut u32 = core::ptr::null_mut();
    let bitmap = CreateDIBSection(dc, &[40, w as u32, -h as u32, 1 | 32 << 16, 0, 0, 0, 0, 0, 0, 0], 0, &mut bits, 0, 0);
    let mut mask = vec![0u8; (w * h) as usize];
    if !bits.is_null() {
        let font = windows_font(face, high, weight);
        let (old_bitmap, old_font) = (SelectObject(dc, bitmap), SelectObject(dc, font));
        SetBkMode(dc, 1); // transparent
        SetTextColor(dc, 0xff_ffff);
        SetTextAlign(dc, if foot == 0 { 6 } else { 30 }); // centred, from the top or on the base line
        TextOutW(dc, w / 2, foot, text.as_ptr(), text.len() as i32);
        for (i, m) in mask.iter_mut().enumerate() {
            *m = (*bits.add(i) >> 8) as u8;
        }
        SelectObject(dc, old_font);
        SelectObject(dc, old_bitmap);
        DeleteObject(font);
    }
    DeleteObject(bitmap);
    DeleteDC(dc);
    mask
}

fn icon_face(code: u32) -> &'static str {
    if code > 0xffff {
        "Segoe UI Symbol"
    } else if std::path::Path::new("C:\\Windows\\Fonts\\SegoeIcons.ttf").exists() {
        "Segoe Fluent Icons"
    } else {
        "Segoe MDL2 Assets"
    }
}

/// A glyph of the icon font in `size` × `size` pixels, as shares of its colour (0 to 255); kept for the next time.
pub(crate) unsafe fn icon_mask(code: u32, size: i32) -> std::rc::Rc<Vec<u8>> {
    type Kept = Vec<((u32, i32), std::rc::Rc<Vec<u8>>)>;
    thread_local! { static MASKS: core::cell::RefCell<Kept> = const { core::cell::RefCell::new(Vec::new()) }; }
    MASKS.with_borrow_mut(|masks| {
        if let Some(m) = masks.iter().find(|m| m.0 == (code, size)) {
            return m.1.clone();
        }
        let glyph = char::from_u32(code).unwrap_or(' ').to_string();
        let mask = std::rc::Rc::new(text_mask(&glyph, icon_face(code), size * 9 / 10, 400, [size, size], 0));
        masks.push(((code, size), mask.clone()));
        mask
    })
}

/// Draws the picture of a menu bar button in the colour of its text; returns how far that text moves down.
pub(crate) unsafe fn menu_icon_of_widget(item: usize, colour: u16) -> i32 {
    use display_item as d;
    let style = read_u32(item + d::STYLE);
    let Some(&code) = ICON_CODES.get((style >> 24 & 0x1f).wrapping_sub(1) as usize).filter(|_| style & MENU_ICON != 0) else { return 0 };
    let (x1, y1, x2, y2) = (read_i32(item + d::X1), read_i32(item + d::Y1), read_i32(item + d::X2), read_i32(item + d::Y2));
    let height = y2 - y1;
    let size = height * 32 / 100;
    if size < 6 {
        return 0;
    }
    let above = if read_u8(item + d::TEXT) == 0 { (height - size) / 2 } else { height * 9 / 100 };
    let (left, top) = ((x1 + x2 - size) / 2, y1 + above);
    let c = unpack_pixel(colour as u32, SCREEN_PIXEL_FORMAT).map(|v| v as i32);
    paint_mask([left, top, size, size], &icon_mask(code, size), |size| icon_mask(code, size), |_, _| c);
    height * 20 / 100 // the middle of one or two lines at 70% of the tile, clear of the picture
}

/// Whether a widget gets a button's flat face with round corners (what is behind it must be kept): a grey one, one in the
/// header whatever its colour, and a black one that opens a menu.
pub(crate) unsafe fn look_is_button(item: usize) -> bool {
    use display_item as d;
    let colour = read_u16(item + d::COLOUR);
    read_u32(item + d::STYLE) & !0x40 == 0x30
        && (is_button_grey(colour)
            || read_u32(item + d::FLAGS) & 2 != 0 && read_i16(item + d::AREA) == -1 && in_header(item)
            || colour == read_u16(G_GUI_COLOUR_BLACK) && read_i16(item + guio_more::POPUP_AREA) != -1)
}

/// The pink of the manager's name in the menu with CM Patcher's patch (option `CyanManagerName`).
pub(crate) const PATCHED_NAME_COLOUR: u16 = 0xe0d0;

/// `letters`, or white or near-black where they are too near `back` to read (NEC: green on red).
pub(crate) fn legible(back: [i32; 3], letters: [i32; 3]) -> [i32; 3] {
    let light = |c: [i32; 3]| (c[0] * 299 + c[1] * 587 + c[2] * 114) / 1000;
    if (light(back) - light(letters)).abs() >= 90 {
        letters
    } else if light(back) > 140 {
        [0x14, 0x16, 0x1a]
    } else {
        [0xf0, 0xf2, 0xf4]
    }
}

/// `legible` for two colours of the screen's 16 bits.
pub(crate) unsafe fn legible_pixel(back: u16, letters: u16) -> u16 {
    let rgb = |c: u16| unpack_pixel(c as u32, SCREEN_PIXEL_FORMAT).map(i32::from);
    let read = legible(rgb(back), rgb(letters));
    if read == rgb(letters) { letters } else { pixel(read.map(|v| v as u8)) }
}

#[test]
fn letters_too_near_their_ground_change() {
    let (red, green, yellow, white) = ([200, 0, 0], [0, 96, 0], [255, 215, 0], [0xf0, 0xf2, 0xf4]);
    assert_eq!((legible(red, green), legible(red, yellow), legible(yellow, white)), (white, yellow, [0x14, 0x16, 0x1a]));
}

/// The colour of a widget's text, its face drawn: the names in the menu bar are yellow, black on a dark face is light, another dark one (switched off) grey.
pub(crate) unsafe fn look_text(item: usize) -> u16 {
    use display_item as d;
    let text = read_u16(item + d::TEXT_COLOUR);
    if read_u32(item + d::STYLE) & 0xff00_0000 == SHIRT {
        return text; // the number on a shirt
    }
    if text == PATCHED_NAME_COLOUR || read_u32(item + d::STYLE) & MENU_ICON != 0 && text == read_u16(MENUBAR_HEADING_COLOUR) {
        return pixel(GOLD);
    }
    if is_white_tile(read_u32(item + d::STYLE), read_u16(item + d::COLOUR)) {
        return pixel(GOLD);
    }
    if in_header(item) && !look_is_button(item) {
        // a club's or competition's colour too near its header's (the Belgian league: black on red): white or near-black
        let back = read_back_buffer_pixel(read_i32(item + d::X1) + 9, (read_i32(item + d::Y1) + read_i32(item + d::Y2)) / 2);
        let read = legible_pixel(back, text);
        if read != text {
            return read;
        }
    }
    let below = |c: u16, limit: u8| unpack_pixel(c as u32, SCREEN_PIXEL_FORMAT).iter().all(|&v| v < limit);
    // (a pressed button is not dark enough for the test)
    let dark = look_is_button(item) || below(read_back_buffer_pixel(read_i32(item + d::X1) + 3, read_i32(item + d::Y1) + 3), 0x80);
    if look_is_button(item) && in_header(item) && text != read_u16(G_GUI_COLOUR_YELLOW) {
        pixel([0xf0, 0xf2, 0xf4]) // in the header no club colours
    } else if !below(text, 0x60) || !dark {
        text
    } else if text == read_u16(G_GUI_COLOUR_BLACK) {
        pixel(LIGHT)
    } else {
        pixel(MUTED)
    }
}

/// Draws the face of a menu row, a tab, a cell or a button in the look; false: another widget, the game draws it.
pub(crate) unsafe fn look_widget(item: usize, style: u32, colour: u16) -> bool {
    use display_item as d;
    let (x1, y1, x2, y2) = (read_i32(item + d::X1), read_i32(item + d::Y1), read_i32(item + d::X2), read_i32(item + d::Y2));
    let area = read_i16(item + d::AREA);
    if style & 0xff00_0000 == SHIRT {
        if !kits_shirt([x1, y1, x2, y2], colour) {
            draw_shirt([x1, y1, x2, y2], colour, read_u16(item + d::TEXT_COLOUR));
        }
    } else if area == -1 && look_header([x1, y1, x2, y2], style, colour) {
    } else if area == -1 && on(Opt::CalmLook) && is_bar_status(item) {
        if read_u8(item + d::TEXT) == 0 {
            return false;
        }
        let more = (x2 - x1) / 14; // as wide as the menu's own tiles
        menu_bar_look::menu_tile([x1 - more, y1, x2 + more, y2], false, false);
    } else if style & 0x1000 != 0 && style & 0x30 == 0x20 {
        // a button of the menu bar: a dark tile with a thin edge
        if new_menu_bar() {
            menu_bar_look::menu_tile([x1, y1, x2, y2], style & 0x40 != 0, read_u32(item + d::HIGHLIGHTED) != 0);
            return true;
        }
        let face = if style & 0x40 != 0 { ([0x3a, 0x40, 0x49], 0.7) } else { ([0x08, 0x0a, 0x0d], 0.6) };
        paint_shape([x1, y1, x2, y2], true, |x, y| if on_edge(x, y, [x1, y1, x2, y2]) { ([0x3a, 0x40, 0x49], 0.8) } else { face });
    } else if area != -1 && read_i16(guio_area_of(item, area) + area_fields::OWNER_ITEM) != -1 && style & 0x10 != 0 {
        let lit = read_u32(item + d::HIGHLIGHTED) != 0;
        let face = if lit { SELECTED } else { MENU_ROW[read_u32(item + d::ROW) as usize & 1] };
        exe::graphics_draw_rect(x1, y1, x2, y2, 4, pixel(face) as u32);
        if lit {
            exe::graphics_draw_rect(x1, y1, x1 + 2, y2, 4, pixel(GOLD) as u32);
        }
    } else if look_is_button(item) {
        // (under the mouse or pressed: lighter, with a gold edge)
        if style & 0x40 != 0 {
            face([x1 + 1, y1 + 1, x2 - 1, y2 - 1], PRESSED_FACE, GOLD, 5, 1.0);
        } else if read_u32(item + d::TEXT_FLAGS) & 0x20 != 0 {
            // switched off: an empty dark one with a thin edge
            face([x1 + 1, y1 + 1, x2 - 1, y2 - 1], OFF_FACE, [0x38, 0x45, 0x54], 5, 1.0);
        } else {
            let edge = if is_bottom_bar(y1) { PALE_GOLD } else { STEEL };
            face([x1 + 1, y1 + 1, x2 - 1, y2 - 1], BUTTON_FACE, edge, 5, 1.0);
        }
    } else if is_versus(item) {
        // the "VS" between two clubs: a small open badge
        let (x, y) = ((x1 + x2) / 2, (y1 + y2) / 2);
        let h = (y2 - y1) * 2 / 5;
        face([x - 5 * h / 2, y - h, x + 5 * h / 2, y + h], [[0x22, 0x31, 0x42], [0x15, 0x1f, 0x2b]], STEEL, h, 0.9);
    } else if style & 0x1000 == 0 && style & 0x3e == 0x30 {
        // a tab or a cell with raised edges: flat, one pixel free around it; the open tab is dark gold with a gold line
        if is_tab(style, colour) {
            let r = [x1 + 1, y1 + 1, x2 - 1, y2 - 1];
            if style & 0x800 != 0 {
                face(r, [[0x5a, 0x4e, 0x2c], [0x2e, 0x2a, 0x1c]], PALE_GOLD, 5, 0.92);
            } else {
                face(r, [[0x26, 0x37, 0x4a], [0x16, 0x21, 0x2e]], [0x48, 0x5e, 0x76], 5, 0.92);
            }
        } else {
            let face = if is_white_tile(style, colour) { pixel(SELECTED) } else { colour };
            exe::graphics_draw_rect(x1 + 1, y1 + 1, x2 - 1, y2 - 1, 4, face as u32);
        }
        if colour == pixel(SLOT) {
            exe::graphics_draw_rect(x1 + 1, y1 + 1, x2 - 1, y2 - 1, 2, pixel(SLOT_EDGE) as u32);
        }
        if style & 0x800 != 0 {
            exe::graphics_draw_rect(x1 + 5, y2 - 3, x2 - 5, y2 - 2, 4, pixel(GOLD) as u32);
        }
    } else {
        return false;
    }
    true
}

/// The text at the foot of the menu bar ("You Have News", "Player Waiting").
unsafe fn is_bar_status(item: usize) -> bool {
    use display_item as d;
    let [_, y1, x2, _] = rect_of(item);
    new_menu_bar() && read_u32(item + d::STYLE) & 0x3e == 0 && x2 < 130 && is_bottom_bar_or_above(y1)
}

unsafe fn is_bottom_bar_or_above(y: i32) -> bool {
    let foot = canvas::on_screen([0x64, 0x226, 0x316, 0x24e]);
    y >= foot[1] - 4 && y <= foot[3]
}

/// Whether something at `y` stands in the bar with Back and Next at the foot of a screen.
pub(crate) unsafe fn is_bottom_bar(y: i32) -> bool {
    (y - canvas::on_screen([0x64, 0x22b, 0x316, 0x24e])[1]).abs() <= 2
}

/// The buttons at the foot of a screen or a pop-up (Back and Next, Cancel and Ok) take no more room than they need: the
/// first at the left end, the last at the right end, one between them in the middle. Their place on the screen, so the
/// mouse finds them there too.
pub(crate) unsafe fn look_bottom_buttons(area: usize, item: usize) {
    use display_item as d;
    let columns = read_u8(area + area_fields::COLUMN_COUNT);
    if !on(Opt::ModernLook) || !(1..=3).contains(&columns) || read_u8(area + area_fields::ROW_COUNT) != 1 || !look_is_button(item) {
        return;
    }
    // ponytail: by the English texts, as the arrows below
    let ends: [&[u8]; 7] = [b"Back", b"Next", b"Previous", b"Groups", b"Cancel", b"Ok", b"Close"];
    if !is_bottom_bar(read_i32(item + d::Y1)) && !ends.contains(&core::ffi::CStr::from_ptr((item + d::TEXT) as *const i8).to_bytes()) {
        return;
    }
    let (x1, x2, high) = (read_i32(item + d::X1), read_i32(item + d::X2), read_i32(item + d::Y2) - read_i32(item + d::Y1));
    let text = exe::font_text_width(4, (item + d::TEXT) as *const u8);
    let wide = (high * 5).max(text + high * 2).min(x2 - x1);
    let (left, right) = (read_i32(area), read_i32(area + 8));
    if columns > 1 && x1 - left < high {
        write_i32(item + d::X2, x1 + wide);
    } else if right - x2 < high { // (Ok alone too: it stands where Ok always stands)
        write_i32(item + d::X1, x2 - wide);
    } else {
        write_i32(item + d::X1, (left + right - wide) / 2);
        write_i32(item + d::X2, (left + right + wide) / 2);
    }
}

/// A button alone on the foot bar (no area around it) takes the place it has in a row of two: Back left, Ok right.
pub(crate) unsafe fn look_lone_button(item: usize) {
    use display_item as d;
    if !on(Opt::ModernLook) || !is_bottom_bar(read_i32(item + d::Y1)) || !look_is_button(item) {
        return;
    }
    let (x1, x2, high) = (read_i32(item + d::X1), read_i32(item + d::X2), read_i32(item + d::Y2) - read_i32(item + d::Y1));
    let wide = (high * 5).min(x2 - x1);
    match core::ffi::CStr::from_ptr((item + d::TEXT) as *const i8).to_bytes() {
        b"Back" | b"Cancel" => write_i32(item + d::X2, x1 + wide),
        b"Ok" | b"Done" | b"Close" | b"Next" => write_i32(item + d::X1, x2 - wide),
        _ => {}
    }
}

/// Whether a widget is the "VS" of a match still to be played.
unsafe fn is_versus(item: usize) -> bool {
    use display_item as d;
    read_u32(item + d::STYLE) == 1 && core::slice::from_raw_parts((item + d::TEXT) as *const u8, 3) == b"VS\0"
}

/// The arrows of the Back and Next buttons, beside their text.
pub(crate) unsafe fn look_back_next(item: usize, font: u16, dx: i32, dy: i32) {
    use display_item as d;
    // ponytail: by the English texts (the game runs in English); by the widget's id if a translation comes
    let side = match core::ffi::CStr::from_ptr((item + d::TEXT) as *const i8).to_bytes() {
        b"Back" => -1.0f32,
        b"Next" => 1.0,
        _ => return,
    };
    if !look_is_button(item) {
        return;
    }
    let [x1, y1, x2, y2] = rect_of(item);
    let s = if display_coords_scaled() { 6.0f32 } else { 4.0 };
    let half = exe::font_text_width(font as usize, (item + d::TEXT) as *const u8) as f32 / 2.0;
    let x = (x1 + x2) as f32 / 2.0 + dx as f32 + side * (half + 2.5 * s);
    let y = (y1 + y2) as f32 / 2.0 + dy as f32 + 0.5;
    let c = if read_u32(item + d::TEXT_FLAGS) & 0x20 != 0 { OFF_TEXT } else { LIGHT };
    for end in [-s, s] {
        canvas::seg(x - side * s / 2.0, y + end, x + side * s / 2.0, y, 1.8, c);
    }
}

/// The face behind a season's year in a list of winners.
pub(crate) unsafe fn look_year() -> u16 {
    if on(Opt::ModernLook) { pixel([0x24, 0x38, 0x50]) } else { read_u16(G_GUI_COLOUR_DARK_BLUE) }
}

/// The face behind the shirt number of a substitute, darker than that of the eleven.
pub(crate) unsafe fn look_bench() -> u32 {
    if on(Opt::ModernLook) { pixel([0x16, 0x20, 0x2c]) as u32 } else { exe::graphics_rgb_to_pixel(0, 0, 0x40, 0) }
}

/// The place of the button in a header that opens the related pages: larger in the look.
pub(crate) unsafe fn look_related() -> [u32; 4] {
    if on(Opt::ModernLook) { [0x69, 0xe, 0x82, 0x28] } else { [0x69, 0xf, 0x78, 0x23] }
}

/// Fills `rect` in `colour` with corners of `radius`, their edge blended with what is there.
unsafe fn round_face(rect: [i32; 4], colour: Rgb, radius: i32) {
    let mut r = [0i32; 4];
    if clip_rect_to_surface(rect[0], rect[1], rect[2], rect[3], &mut r) == 0 {
        return;
    }
    let Some((surface, pitch)) = lock_back_buffer_pixels(&r, 0x21) else { return };
    let (w, h) = (r[2] - r[0] + 1, r[3] - r[1] + 1);
    for y in 0..h {
        for x in 0..w {
            let at = pixel_at(surface, pitch, x, y);
            let cover = corner_cover(x, y, w, h, radius);
            if cover == 256 {
                cm0102_base::fina::write(at, colour);
            } else if cover > 0 {
                let under = cm0102_base::fina::read(at);
                let m = |k: usize| ((colour[k] as u32 * cover + under[k] as u32 * (256 - cover)) >> 8) as u8;
                cm0102_base::fina::write(at, [m(0), m(1), m(2)]);
            }
        }
    }
    unlock_back_buffer();
}

/// How much of pixel (x, y) a `w` × `h` box with corners of `radius` covers, 0 to 256.
fn corner_cover(x: i32, y: i32, w: i32, h: i32, radius: i32) -> u32 {
    let past = |v: i32, size: i32| (radius as f32 - v as f32 - 0.5).max(v as f32 + 0.5 - (size - radius) as f32).max(0.0);
    let (dx, dy) = (past(x, w), past(y, h));
    ((radius as f32 + 0.5 - (dx * dx + dy * dy).sqrt()).clamp(0.0, 1.0) * 256.0) as u32
}

#[test]
fn corners_are_round_and_the_middle_is_full() {
    assert_eq!(corner_cover(0, 0, 40, 20, 6), 0);
    assert_eq!(corner_cover(39, 19, 40, 20, 6), 0);
    assert_eq!(corner_cover(20, 0, 40, 20, 6), 256);
    assert_eq!(corner_cover(0, 10, 40, 20, 6), 256);
}
