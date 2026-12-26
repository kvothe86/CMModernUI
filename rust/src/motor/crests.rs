use super::*;
use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::sync::Mutex;

// Crests and competition logos (option `Crests`), drawn as part of the widget that names the club: a widget whose click
// opens a club (`LINK_CLUB`) and a screen's title. The name comes from the widget's text, so a network client, which has
// the widgets but not the database, draws the same.

/// The click command that opens a club's screen (`display_item::ID`).
const LINK_CLUB: u32 = 0x7d5;
/// The font of a screen's title (`screen_manager_add_screen_title`).
const TITLE_FONT: u16 = 7;
/// The scaled pictures kept, then all go and it starts again.
const KEPT: usize = 2000;

/// The Modern UI's pack: "CMU2", the count, 4 bytes, then per name 52 bytes (a C string), the offset and the side; a
/// picture is side × side × (RGB565, alpha).
struct Pack {
    file: File,
    index: HashMap<Vec<u8>, (u32, usize)>,
    scaled: HashMap<(u32, i32, i32), Vec<[u8; 4]>>,
}

fn open_pack() -> Option<Pack> {
    let mut file = File::open("Data\\cmui_crests.bin").ok()?;
    let mut head = [0u8; 12];
    file.read_exact(&mut head).ok()?;
    if &head[..4] != b"CMU2" {
        return None;
    }
    let mut table = vec![0u8; u32::from_le_bytes(head[4..8].try_into().unwrap()) as usize * 60];
    file.read_exact(&mut table).ok()?;
    let word = |e: &[u8], at: usize| u32::from_le_bytes(e[at..at + 4].try_into().unwrap());
    let mut index: HashMap<Vec<u8>, (u32, usize)> = table.chunks(60).map(|e| (e[..52].split(|&c| c == 0).next().unwrap().to_vec(), (word(e, 52), word(e, 56) as usize))).collect();
    // (names of the original database that a pack may write otherwise)
    for (old, new) in [("Holland", "Netherlands"), ("China PR", "China"), ("Taiwan", "Chinese Taipei"), ("Timor", "Timor-Leste")] {
        for kind in ["", "flag:"] {
            if let Some(&picture) = index.get(format!("{kind}{new}").as_bytes()) {
                index.entry(format!("{kind}{old}").into_bytes()).or_insert(picture);
            }
        }
    }
    Some(Pack { file, index, scaled: HashMap::new() })
}

/// The part (left, top, width, height) of an `n` × `n` picture that has anything in it.
fn filled(px: &[u8], n: usize) -> [usize; 4] {
    let some = |k: usize| px[k * 3 + 2] > 0;
    let rows: Vec<usize> = (0..n).filter(|r| (0..n).any(|c| some(r * n + c))).collect();
    let columns: Vec<usize> = (0..n).filter(|c| (0..n).any(|r| some(r * n + c))).collect();
    match (&rows[..], &columns[..]) {
        ([top, ..], [left, ..]) => [*left, *top, columns[columns.len() - 1] - left + 1, rows[rows.len() - 1] - top + 1],
        _ => [0, 0, n, n],
    }
}

/// A part of an `n` pixels wide picture at `w` × `h`: each pixel the average of what lies under it, by its alpha.
fn scale(px: &[u8], n: usize, [left, top, wide, high]: [usize; 4], w: usize, h: usize) -> Vec<[u8; 4]> {
    let span = |d: usize, from: usize, long: usize, size: usize| from + d * long / size..from + ((d + 1) * long).div_ceil(size);
    let mut out = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            let (mut sum, mut alpha, mut count) = ([0u32; 3], 0u32, 0u32);
            for sy in span(y, top, high, h) {
                for sx in span(x, left, wide, w) {
                    let p = &px[(sy * n + sx) * 3..][..3];
                    let (c, a) = (u16::from_le_bytes([p[0], p[1]]) as u32, p[2] as u32);
                    for (s, v) in sum.iter_mut().zip([(c >> 11) * 255 / 31, (c >> 5 & 63) * 255 / 63, (c & 31) * 255 / 31]) {
                        *s += v * a;
                    }
                    alpha += a;
                    count += 1;
                }
            }
            let c = sum.map(|s| (s / alpha.max(1)) as u8);
            out.push([c[0], c[1], c[2], (alpha / count) as u8]);
        }
    }
    out
}

static PACK: Mutex<Option<Option<Pack>>> = Mutex::new(None);

/// The picture of `name` at `size` x `size`: red, green, blue, how solid.
pub(crate) fn crest_picture(name: &[u8], size: i32) -> Option<Vec<[u8; 4]>> {
    let mut pack = PACK.lock().unwrap();
    let pack = pack.get_or_insert_with(open_pack).as_mut()?;
    let &(at, side) = pack.index.get(name)?;
    let mut px = vec![0u8; side * side * 3];
    pack.file.seek(SeekFrom::Start(at as u64)).ok()?;
    pack.file.read_exact(&mut px).ok()?;
    Some(scale(&px, side, [0, 0, side, side], size as usize, size as usize))
}

/// Whether the pack has a picture of that name.
pub(crate) fn crest_known(name: &[u8]) -> bool {
    PACK.lock().unwrap().get_or_insert_with(open_pack).as_ref().is_some_and(|p| p.index.contains_key(name))
}

/// Draws the picture of `name` in the square at (x, y); false when the pack has none. A flag is 3 by 2, whatever its own
/// shape, so a column of flags is even.
pub(crate) unsafe fn draw_crest(name: &[u8], x: i32, y: i32, size: i32) -> bool {
    if name.starts_with(b"flag:") {
        let high = size * 2 / 3;
        return draw_stretched(name, x, y + (size - high) / 2, size, high);
    }
    draw_stretched(name, x, y, size, size)
}

unsafe fn draw_stretched(name: &[u8], x: i32, y: i32, w: i32, h: i32) -> bool {
    let mut pack = PACK.lock().unwrap();
    let Some(pack) = pack.get_or_insert_with(open_pack) else { return false };
    let Some(&(at, side)) = pack.index.get(name) else { return false };
    use cm0102_base::hd;
    let (w2, h2) = (hd::size(w), hd::size(h)); // (in the sharp picture)
    if !pack.scaled.contains_key(&(at, w, h)) || hd::on() && !pack.scaled.contains_key(&(at, w2, h2)) {
        let mut px = vec![0u8; side * side * 3];
        if pack.file.seek(SeekFrom::Start(at as u64)).and_then(|_| pack.file.read_exact(&mut px)).is_err() {
            return false;
        }
        if pack.scaled.len() >= KEPT {
            pack.scaled.clear();
        }
        let part = if name.starts_with(b"flag:") { filled(&px, side) } else { [0, 0, side, side] };
        pack.scaled.insert((at, w, h), scale(&px, side, part, w as usize, h as usize));
        if hd::on() {
            pack.scaled.insert((at, w2, h2), scale(&px, side, part, w2 as usize, h2 as usize));
        }
    }
    let picture = &pack.scaled[&(at, w, h)];
    let mut r = [0i32; 4];
    if clip_rect_to_surface(x, y, x + w - 1, y + h - 1, &mut r) == 0 {
        return true;
    }
    let Some((surface, pitch)) = lock_back_buffer_pixels(&r, 0x21) else { return true };
    let (mut solid, mut lost) = (0, 0);
    if w >= 36 {
        for py in r[1]..=r[3] {
            for px in r[0]..=r[2] {
                let p = picture[((py - y) * w + px - x) as usize];
                if p[3] > 200 {
                    let under = unpack_pixel(read_u16(pixel_at(surface, pitch, px - r[0], py - r[1])) as u32, SCREEN_PIXEL_FORMAT);
                    solid += 1;
                    lost += swallowed(&p, &under) as i32;
                }
            }
        }
    }
    let white = lost * 10 > solid * 9; // a dark crest on a dark title: all in white, as such badges have it themselves
    hd::both(r, || for py in r[1]..=r[3] {
        for px in r[0]..=r[2] {
            let mut p = picture[((py - y) * w + px - x) as usize];
            if white {
                p[..3].fill(255);
            }
            if p[3] > 0 {
                let to = pixel_at(surface, pitch, px - r[0], py - r[1]);
                let under = cm0102_base::fina::read(to);
                let mix = |k: usize| ((p[k] as u32 * p[3] as u32 + under[k] as u32 * (255 - p[3] as u32)) / 255) as u8;
                cm0102_base::fina::write(to, [mix(0), mix(1), mix(2)]);
            }
        }
    }, || {
        let picture = &pack.scaled[&(at, w2, h2)];
        let middle = |a: i32, b: i32, size: i32| a + (b - a - size) / 2;
        hd::stamp(middle(hd::x(x), hd::x(x + w), w2), middle(hd::y(y), hd::y(y + h), h2), w2, h2, |px, py| {
            let p = picture[(py * w2 + px) as usize];
            (if white { [255; 3] } else { [p[0], p[1], p[2]].map(i32::from) }, p[3] as f32 / 255.0)
        });
    });
    unlock_back_buffer();
    true
}

/// Whether a crest's pixel can't be told from the dark one under it.
fn swallowed(p: &[u8], under: &[u8]) -> bool {
    let light = |c: &[u8]| (c[0] as i32 * 3 + c[1] as i32 * 6 + c[2] as i32) / 10;
    light(under) < 70 && (light(p) - light(under)).abs() < 45
}

#[test]
fn a_dark_crest_is_lost_on_a_dark_title_only() {
    let navy = [10, 20, 90, 255];
    assert!(swallowed(&navy, &[10, 25, 60]));
    assert!(!swallowed(&navy, &[250, 250, 250]) && !swallowed(&[220, 30, 30, 255], &[10, 25, 60]));
}

/// The style bit of a widget that is a picture: its text is the name in the pack, or a drawing (`drawing_of_text`), and
/// is never shown.
pub(crate) const PICTURE: u32 = 0x4000_0000;

/// Adds a picture to the screen in `rect` (the square in its middle), by its name in the pack.
pub(crate) unsafe fn picture_item(rect: [usize; 4], name: usize) {
    let text_item: ManagerTextFn = core::mem::transmute(FN_SCREENMANAGER_ADD_TEXT_ITEM);
    text_item(SCREEN_MANAGER, rect[0], rect[1], rect[2], rect[3], PICTURE as usize, 0, 0xc, 1, 0, name, 1);
}

/// Draws a widget that is a picture (one of the pack with option `Crests`); false when it is another widget.
pub(crate) unsafe fn picture_of_widget(item: usize) -> bool {
    use display_item as d;
    super::cross_of_widget(item); // the injured player's cross, under the cell's text
    if read_u32(item + d::STYLE) & PICTURE == 0 {
        return false;
    }
    let (x1, y1, x2, y2) = (read_i32(item + d::X1), read_i32(item + d::Y1), read_i32(item + d::X2), read_i32(item + d::Y2));
    let name = core::slice::from_raw_parts((item + d::TEXT) as *const u8, c_string_len(item + d::TEXT));
    if !news_story::story_picture(item, name, [x1, y1, x2, y2]) && !dashboard_picture(item, name, [x1, y1, x2, y2]) && !challenge_picture(item, name, [x1, y1, x2, y2]) && !coach_picture(item, name, [x1, y1, x2, y2]) && !own_news_picture(item, name, [x1, y1, x2, y2]) && !cup_draw_picture(item, name, [x1, y1, x2, y2]) && !ceefax_picture(item, name, [x1, y1, x2, y2]) && !pl_report_picture(item, name, [x1, y1, x2, y2]) && !comp_pages_picture(item, name, [x1, y1, x2, y2]) && !kits_picture(item, name, [x1, y1, x2, y2]) && !stadium_picture(item, name, [x1, y1, x2, y2]) && !super::club_band::club_band_picture(name, [x1, y1, x2, y2]) && !super::next_match::next_match_picture(name, [x1, y1, x2, y2]) && !match_card_picture(name, [x1, y1, x2, y2]) && !drawing_of_text(name, [x1, y1, x2, y2]) && on(Opt::Crests) {
        // (a flag in a row of a list: its height is what counts, its width half as much again)
        let size = if name.starts_with(b"flag:") { (x2 - x1 + 1).min((y2 - y1 + 1) * 5 / 4) } else { (x2 - x1).min(y2 - y1) + 1 };
        crest_or_shield(item, name, (x1 + x2 + 1 - size) / 2, (y1 + y2 + 1 - size) / 2, size);
    }
    true
}

/// The crest of a widget whose face is drawn and whose text comes next; returns how far that text moves to the right
/// (negative: the room it leaves at the right, for a text aligned there).
pub(crate) unsafe fn crest_of_widget(item: usize) -> i32 {
    use display_item as d;
    let (x1, y1, x2, y2) = (read_i32(item + d::X1), read_i32(item + d::Y1), read_i32(item + d::X2), read_i32(item + d::Y2));
    let height = y2 - y1 + 1;
    let text = core::slice::from_raw_parts((item + d::TEXT) as *const u8, c_string_len(item + d::TEXT)).trim_ascii();
    if text.is_empty() || height < 12 {
        return 0;
    }
    if is_title(item) {
        let size = height * 7 / 8;
        let name = if crest_known(text) { text } else { title_name(text) };
        // (a club's own screen has the badge of its league there, `club_band`)
        let left = if on(Opt::ClubHeader) && title_has_club(item) { x2 - height / 2 - size } else { x1 + height * 9 / 10 }; // (clear of the button that opens the related pages)
        crest_or_shield(item, name, left, y1 + (height - size) / 2, size);
    } else if is_club_link(item) && read_u32(item + d::TEXT_FLAGS) & 0x41 != 0 {
        let size = height - 2;
        let right = read_u32(item + d::TEXT_FLAGS) & 0x40 != 0; // (the home side of a match row)
        let wide = exe::font_text_width(read_u16(item + d::FONT) as i32, (item + d::TEXT) as *const u8);
        if wide + size + 4 <= x2 - x1 && crest_or_shield(item, without_count(text), if right { x2 - 1 - size } else { x1 + 2 }, y1 + 1, size) {
            let room = size + 4 + if on(Opt::ModernLook) && wide + size + 8 <= x2 - x1 { 4 } else { 0 };
            return if right { -room } else { room };
        }
    }
    0
}

#[test]
fn a_scaled_picture_keeps_its_colour_and_edge() {
    // left half red and solid, right half empty
    let px: Vec<u8> = (0..16).flat_map(|k| if k % 4 < 2 { [0x00, 0xf8, 255] } else { [0, 0, 0] }).collect();
    assert_eq!(scale(&px, 4, [0, 0, 4, 4], 2, 2), [[255, 0, 0, 255], [0, 0, 0, 0], [255, 0, 0, 255], [0, 0, 0, 0]]);
    assert_eq!(scale(&px, 4, [0, 0, 4, 4], 1, 1), [[255, 0, 0, 127]]);
    assert_eq!(filled(&px, 4), [0, 0, 2, 4]);
}

// A club without a crest in the pack gets a shield in its colours with three letters; a nation's three-letter code gets
// the nation's flag. Both are settled where the widget is made (`dress_widget`, at the end of `Guio::init`), since a
// network client has the widgets only: the flag's name becomes the text, the shield's colours go in the widget's length
// limit (`display_item::MAX_LENGTH`, 16 bits over the network, used by text entries alone), three bits a channel.

/// A club's name without the number of its titles behind it ("Bayern Munich (7)", the lists of winners).
fn without_count(text: &[u8]) -> &[u8] {
    let text = text.strip_suffix(b" or").unwrap_or(text); // (a cup tie whose club is not known yet)
    match text.iter().rposition(|&c| c == b'(') {
        Some(at) if at > 1 && text[at - 1] == b' ' && text.len() > at + 2 && text.ends_with(b")")
            && text[at + 1..text.len() - 1].iter().all(u8::is_ascii_digit) => &text[..at - 1],
        _ => text,
    }
}

#[test]
fn a_winner_keeps_its_crest() {
    assert_eq!(without_count(b"Bayern Munich (7)"), b"Bayern Munich");
    assert_eq!(without_count(b"Vitesse (BFA)"), b"Vitesse (BFA)");
    assert_eq!(without_count(b"Ajax ()"), b"Ajax ()");
    assert_eq!(without_count(b"T.N.S. or"), b"T.N.S.");
}

/// Whether a widget is the name of a club: its squad, or 0x7d6, the plain name in the fixtures and the latest scores.
unsafe fn is_club_link(item: usize) -> bool {
    matches!(read_u32(item + display_item::ID), LINK_CLUB | 0x7d6)
}

/// The clubs by their two names, and the club table they were read from.
type ClubNames = (usize, i32, HashMap<Vec<u8>, usize>);
static CLUB_NAMES: Mutex<Option<ClubNames>> = Mutex::new(None);

unsafe fn text_of(at: usize) -> Vec<u8> {
    core::slice::from_raw_parts(at as *const u8, c_string_len(at)).trim_ascii().to_vec()
}

/// Whether a title is a club's own screen, with its place and form under the name (`dress_widget` gave it the club's colours).
pub(crate) unsafe fn title_has_club(item: usize) -> bool {
    is_title(item) && read_u32(item + display_item::MAX_LENGTH) as u16 != 0
}

/// The club of a name, long or short (the first of two that share it); none on a network client.
pub(crate) unsafe fn club_of_name(name: &[u8]) -> Option<usize> {
    let (table, count) = (read_usize(G_CLUB_TABLE), read_i32(G_CLUB_COUNT));
    if table == 0 || count <= 0 {
        return None;
    }
    let mut names = CLUB_NAMES.lock().unwrap();
    if names.as_ref().is_none_or(|n| (n.0, n.1) != (table, count)) {
        let mut all = HashMap::new();
        // (the last rows are the national teams)
        for k in 0..(count - read_i32(G_NATION_COUNT).max(0)).max(0) as usize {
            let c = table + k * club::SIZE;
            for field in [club::NAME, club::SHORT_NAME] {
                all.entry(text_of(c + field)).or_insert(c);
            }
        }
        all.remove(&b""[..]);
        *names = Some((table, count, all));
    }
    names.as_ref()?.2.get(name).copied()
}

/// Two colours in 16 bits: 3, 3 and 2 bits each. The first over the second must be readable.
fn two_colours(shirt: [u8; 3], ink: [u8; 3]) -> u16 {
    let light = |c: [u8; 3]| (c[0] as i32 * 3 + c[1] as i32 * 6 + c[2] as i32) / 10;
    let ink = if (light(shirt) - light(ink)).abs() >= 60 { ink } else if light(shirt) < 128 { [255; 3] } else { [0; 3] };
    let short = |c: [u8; 3]| ((c[0] as u16 * 7 + 127) / 255) << 5 | ((c[1] as u16 * 7 + 127) / 255) << 2 | (c[2] as u16 * 3 + 127) / 255;
    short(shirt) << 8 | short(ink)
}

fn long_colour(c: u16) -> [i32; 3] {
    [(c >> 5 & 7) as i32 * 255 / 7, (c >> 2 & 7) as i32 * 255 / 7, (c & 3) as i32 * 255 / 3]
}

pub(crate) unsafe fn colours_of_club(c: usize) -> u16 {
    let (mut fore, mut back) = (0u32, 0u32);
    exe::database_get_club_kit_colours(c, 1, &mut fore, &mut back);
    two_colours(unpack_pixel(back & 0xffff, SCREEN_PIXEL_FORMAT), unpack_pixel(fore & 0xffff, SCREEN_PIXEL_FORMAT))
}

/// The club or competition in a title: "Real Madrid Dashboard", "PSV - Season Review".
fn title_name(text: &[u8]) -> &[u8] {
    let text = text.windows(3).position(|w| w == b" - ").map_or(text, |k| &text[..k]);
    [&b" Dashboard"[..], b" Team Report", b" History", b" Reserve Tactics", b" Tactics", b" Training", b" Reserves"].iter().find_map(|end| text.strip_suffix(*end)).unwrap_or(text)
}

/// Whether a widget is a screen's title.
pub(crate) unsafe fn is_title(item: usize) -> bool {
    use display_item as d;
    read_u16(item + d::FONT) == TITLE_FONT && read_u32(item + d::TEXT_FLAGS) & 1 == 0 && read_i16(item + d::AREA) == -1 && read_u32(item + d::STYLE) & 0x30 == 0x30
}

/// A new widget: a nation's code becomes its flag, a club without a crest gets the colours of its shield.
pub(crate) unsafe fn dress_widget(item: usize) {
    use display_item as d;
    // (a widget from the host is dressed already; a network client has no clubs to do it with)
    if !on(Opt::Crests) || from_host() || read_u32(item + d::FLAGS) & 8 != 0 {
        return;
    }
    let (link, style) = (is_club_link(item), read_u32(item + d::STYLE));
    if !link && style & PICTURE == 0 && !is_title(item) {
        return;
    }
    let mut text = text_of(item + d::TEXT);
    if is_title(item) && !crest_known(&text) {
        text = title_name(&text).to_vec();
    } else if link {
        text = without_count(&text).to_vec();
    }
    if link && text.len() == 3 && read_u32(item + d::TEXT_FLAGS) & 1 == 0 {
        let (nations, count) = (read_usize(G_NATION_TABLE), read_i32(G_NATION_COUNT));
        for n in (0..if nations == 0 { 0 } else { count.max(0) as usize }).map(|k| nations + k * 0x122) {
            if core::slice::from_raw_parts((n + nation::THREE_LETTER_NAME) as *const u8, 4) == [&text[..], b"\0"].concat() {
                let flag = [b"flag:", &text_of(n + club::NAME)[..]].concat();
                if crest_known(&flag) {
                    copy_c_string(item + d::TEXT, [&flag[..], b"\0"].concat().as_ptr() as usize);
                    write_u32(item + d::STYLE, PICTURE);
                }
                return;
            }
        }
    }
    let own_title = is_title(item) && text == text_of(item + d::TEXT); // (a club's own screen, `title_has_club`)
    let shield = if text.is_empty() || !own_title && crest_known(&text) { None } else { club_of_name(&text) };
    write_i32(item + d::MAX_LENGTH, shield.map_or(0, |c| colours_of_club(c) as i16 as i32));
}

/// A widget that got its club after it was made (the latest scores): the colours of its shield go to it, here and on the
/// clients, in the high half of its text flags, which the game leaves 0. A club with a crest needs none.
pub(crate) unsafe fn shield_later(sm: usize, widget: u32, team: usize) {
    if on(Opt::Crests) && !crest_known(&text_of(team + club::SHORT_NAME)) {
        exe::screenmanager_set_widget_text_flags(sm, widget, (colours_of_club(team) as u32) << 16);
    }
}

/// The crest of the pack, else the shield whose colours the widget carries (0 none).
pub(crate) unsafe fn crest_or_shield(item: usize, name: &[u8], x: i32, y: i32, size: i32) -> bool {
    let colours = read_u32(item + display_item::MAX_LENGTH) as u16;
    draw_crest(name, x, y, size) || colours != 0 && {
        draw_shield(&letters_of_club(name), colours, x, y, size);
        true
    }
}

/// Three capitals for a club: the first letters of three words or more, else the start of the first word that is no
/// "FC", "SV" and the like.
fn letters_of_club(name: &[u8]) -> Vec<u8> {
    let plain = |c: u8| match c {
        b'A'..=b'Z' => c,
        b'a'..=b'z' => c - 32,
        0xc0..=0xc6 | 0xe0..=0xe6 => b'A',
        0xc7 | 0xe7 => b'C',
        0xc8..=0xcb | 0xe8..=0xeb => b'E',
        0xcc..=0xcf | 0xec..=0xef => b'I',
        0xd1 | 0xf1 => b'N',
        0xd2..=0xd6 | 0xd8 | 0xf2..=0xf6 | 0xf8 => b'O',
        0xd9..=0xdc | 0xf9..=0xfc => b'U',
        0xdd | 0xfd | 0xff => b'Y',
        _ => b' ',
    };
    let words: Vec<Vec<u8>> = name.split(|c| b" -./".contains(c)).map(|w| w.iter().map(|&c| plain(c)).filter(|&c| c != b' ').collect()).filter(|w: &Vec<u8>| !w.is_empty()).collect();
    let real: Vec<&Vec<u8>> = words.iter().filter(|w| w.len() > 2).collect();
    match real.len() {
        0 => words.concat().into_iter().take(3).collect(),
        1 | 2 => real[0][..3].to_vec(),
        _ => real.iter().take(3).map(|w| w[0]).collect(),
    }
}

/// The capitals in 3 x 5 dots, a row in three bits, the top row highest.
const DOTS: [u16; 26] = [0o25755, 0o65656, 0o34443, 0o65556, 0o74647, 0o74644, 0o34553, 0o55755, 0o72227, 0o11152, 0o55655, 0o44447, 0o57755, 0o65555,
    0o25552, 0o65644, 0o25563, 0o65655, 0o34216, 0o72222, 0o55557, 0o55552, 0o55775, 0o55255, 0o55222, 0o71247];

/// A shield with letters, each pixel from nine points in it.
unsafe fn draw_shield(letters: &[u8], colours: u16, x: i32, y: i32, size: i32) {
    let (shirt, ink) = (long_colour(colours >> 8), long_colour(colours & 0xff));
    let inside = |u: f32, v: f32, edge: f32| {
        let (half, end) = (0.44 - edge, 0.98 - edge);
        let below = ((v - 0.5) / (end - 0.5)).max(0.0);
        v >= 0.02 + edge && v <= end && (u - 0.5).abs() <= half * (1.0 - below * below).max(0.0).sqrt()
    };
    let wide = letters.len() as f32 * 4.0 - 1.0;
    let dot = |u: f32, v: f32| {
        let (c, r) = ((u - 0.5) / 0.062 + wide / 2.0, (v - 0.2) / 0.082);
        if c < 0.0 || c >= wide || !(0.0..5.0).contains(&r) {
            return false;
        }
        let (k, column) = (c as usize / 4, c as u16 % 4);
        column < 3 && DOTS[(letters[k] - b'A') as usize] >> ((4 - r as u16) * 3 + 2 - column) & 1 != 0
    };
    paint_shape([x, y, x + size - 1, y + size - 1], false, |px, py| {
        let (mut sum, mut hits, step) = ([0i32; 3], 0, cm0102_base::hd::step());
        for k in 0..9 {
            let part = |k: i32| (k as f32 - 1.0) / 3.0 * step + 0.5;
            let (u, v) = (px - x as f32 + part(k % 3), py - y as f32 + part(k / 3));
            let (u, v) = (u / size as f32, v / size as f32);
            if inside(u, v, 0.0) {
                let c = if !inside(u, v, 0.06) || dot(u, v) { ink } else { shirt };
                sum = [sum[0] + c[0], sum[1] + c[1], sum[2] + c[2]];
                hits += 1;
            }
        }
        (sum.map(|s| s / hits.max(1)), hits as f32 / 9.0)
    });
}

#[test]
fn a_title_names_its_club() {
    let titles = [&b"Real Madrid Dashboard"[..], b"Real Madrid - Season Review", b"PSV Reserve Tactics", b"Friendlies"];
    assert_eq!(titles.map(title_name), [&b"Real Madrid"[..], b"Real Madrid", b"PSV", b"Friendlies"]);
}

#[test]
fn a_club_without_a_crest_gets_letters_and_colours() {
    let letters = |s: &str| String::from_utf8(letters_of_club(&to_latin1(s))).unwrap();
    assert_eq!(["Kotwica", "FC Éibar", "Real Unión", "United of Manchester City", "B.68"].map(letters), ["KOT", "EIB", "REA", "UMC", "B"]);
    let c = two_colours([0, 0, 255], [0, 0, 250]); // unreadable: white letters
    assert_eq!((long_colour(c >> 8), long_colour(c & 0xff)), ([0, 0, 255], [255; 3]));
}
