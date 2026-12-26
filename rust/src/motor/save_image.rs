// "Save image" on the pages one wants to share (the season review, the P&L report, the contract planner, the staff's
// reports): the page as a PNG in the game folder's Screenshots, on the machine whose button was clicked. The pages note
// where they drew themselves (`page`), so a network client saves what it sees: its click stays with it (`client_click`).

use super::canvas::{dry, rounded, tall, text_at, text_width, Rect};
use super::*;
use std::sync::Mutex;

/// The click command of the button.
const SAVE_IMAGE: u32 = 0x5f2;

/// The page drawn last: where (right and bottom not in it) and its file's name.
static PAGE: Mutex<Option<(Rect, String)>> = Mutex::new(None);

/// A page drew itself in `r`: what Save image writes now, and the file's name.
pub(crate) fn page(r: Rect, kind: &str, club: &str, when: &str) {
    if !dry() {
        *PAGE.lock().unwrap() = Some((r, file_name(kind, club, when)));
    }
}

fn file_name(kind: &str, club: &str, when: &str) -> String {
    let club: String = club.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    let when: String = when.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' }).collect();
    format!("{kind}_{club}_{when}")
}

/// The button, in the title left of the crest, in its colour.
pub(crate) unsafe fn button(back: u32) {
    let ink = if unpack_pixel(back & 0xffff, SCREEN_PIXEL_FORMAT).iter().map(|&c| c as u32).sum::<u32>() < 0x180 { 0xffff } else { 0 };
    tel26_add_button([0x25e, 0xf, 0x2b7, 0x23, 0x30, back, 0xc, 1, ink, c"Save image".as_ptr() as u32, SAVE_IMAGE, 0]);
}

/// A page's input: true when the click was the button. A network player's click that reaches the host saves nothing here.
pub(crate) unsafe fn input(widget: u32) -> bool {
    if widget as i16 == -1 || tel26_item_id(widget as i16) as u32 != SAVE_IMAGE {
        return false;
    }
    if !menubar_command_remote() {
        save();
    }
    true
}

/// The network client's loop, before a click on its Display `d` goes to the host: true when it was the button.
pub(crate) unsafe fn client_click(d: usize, click: u32) -> bool {
    if click as i16 == -1 || read_u32(display_item_at(d, click as i16) + display_item::ID) != SAVE_IMAGE {
        return false;
    }
    save();
    true
}

/// Writes the page and says so at its foot (until the screen is drawn again).
unsafe fn save() {
    let Some((r, name)) = PAGE.lock().unwrap().clone() else { return };
    let path = format!("Screenshots\\{name}.png");
    let written = grab(r).is_some_and(|(w, h, rgb)| {
        let _ = std::fs::create_dir_all("Screenshots");
        std::fs::write(&path, png(w, h, &rgb)).is_ok()
    });
    note(r, &if written { format!("Saved: {path}") } else { "Could not save the picture".to_string() });
}

/// A line at the foot of `r`, until the screen is drawn again.
pub(crate) unsafe fn note(r: Rect, text: &str) {
    let note = to_latin1(text);
    let (cx, w, h) = ((r.0 + r.2) / 2, text_width(2, &note) / 2 + 12, tall(2) + 10);
    let (y1, y2) = (r.3 - h - 6, r.3 - 6);
    rounded(cx - w, y1, cx + w, y2, [0x14, 0x18, 0x1c], 6);
    text_at(cx, y1, y2, 2, [0xe0, 0xb8, 0x50], &note, 1);
    exe::graphics_flip_rect((cx - w) as u32, y1 as u32, (cx + w) as u32, y2 as u32);
}

/// A part of the back buffer as RGB rows: width, height, pixels.
unsafe fn grab((x1, y1, x2, y2): Rect) -> Option<(u32, u32, Vec<u8>)> {
    let mut r = [0i32; 4];
    if clip_rect_to_surface(x1, y1, x2 - 1, y2 - 1, &mut r) == 0 {
        return None;
    }
    let (surface, pitch) = lock_back_buffer_pixels(&r, 0x11)?;
    let mut rgb = Vec::new();
    for y in 0..=r[3] - r[1] {
        for x in 0..=r[2] - r[0] {
            rgb.extend(unpack_pixel(read_u16(pixel_at(surface, pitch, x, y)) as u32, SCREEN_PIXEL_FORMAT));
        }
    }
    unlock_back_buffer();
    Some(((r[2] - r[0] + 1) as u32, (r[3] - r[1] + 1) as u32, rgb))
}

pub(crate) fn crc(data: &[u8]) -> u32 {
    let mut c = !0u32;
    for &b in data {
        c ^= b as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 };
        }
    }
    !c
}

/// A PNG of RGB rows, without a compression library: zlib "stored" blocks (a few MB; any viewer opens it).
pub(crate) fn png(w: u32, h: u32, rgb: &[u8]) -> Vec<u8> {
    let chunk = |out: &mut Vec<u8>, kind: &[u8], data: &[u8]| {
        out.extend((data.len() as u32).to_be_bytes());
        let start = out.len();
        out.extend(kind);
        out.extend(data);
        let c = crc(&out[start..]);
        out.extend(c.to_be_bytes());
    };
    // the rows, each with filter byte 0
    let mut raw = Vec::with_capacity(rgb.len() + h as usize);
    for row in rgb.chunks((w * 3) as usize) {
        raw.push(0);
        raw.extend(row);
    }
    let mut z = vec![0x78, 0x01];
    let blocks: Vec<&[u8]> = raw.chunks(65535).collect();
    for (k, b) in blocks.iter().enumerate() {
        z.push((k + 1 == blocks.len()) as u8);
        z.extend((b.len() as u16).to_le_bytes());
        z.extend((!(b.len() as u16)).to_le_bytes());
        z.extend(*b);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &v in &raw {
        a = (a + v as u32) % 65521;
        b = (b + a) % 65521;
    }
    z.extend((b << 16 | a).to_be_bytes());
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut head = w.to_be_bytes().to_vec();
    head.extend(h.to_be_bytes());
    head.extend([8, 2, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &head);
    chunk(&mut out, b"IDAT", &z);
    chunk(&mut out, b"IEND", &[]);
    out
}

#[cfg(test)]
#[test]
fn a_png_and_its_name() {
    let p = png(2, 1, &[255, 0, 0, 0, 0, 255]);
    assert_eq!(&p[..8], b"\x89PNG\r\n\x1a\n");
    // (IEND's CRC is fixed: AE 42 60 82; IHDR: 2 x 1, 8 bits, RGB)
    assert_eq!(&p[p.len() - 4..], &[0xae, 0x42, 0x60, 0x82]);
    assert_eq!(&p[16..29], &[0, 0, 0, 2, 0, 0, 0, 1, 8, 2, 0, 0, 0]);
    assert_eq!(file_name("pl", "FC Twente", "28 January 2004"), "pl_FCTwente_28_January_2004");
}
