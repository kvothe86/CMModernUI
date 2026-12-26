// Kits (option `Kits`): a club's home and away kit drawn on one shirt (`kit.bin`) in a design, two colours and a maker.
// The manager designs his own club's on a screen of its own, the Kit Designer (the squad screen's Assistant menu, the
// club's General Info); another club's kits are only shown there. Applied kits can be changed again from the next 1 June,
// and on the day itself. Every other club wears its real kit (`kits_real.txt`) or its own colours (club +0x83, three pairs
// of foreground and background). The shirts on the tactics pitch are those the club wears in the match: away from home its
// home kit unless that clashes with the home side's, then the away kit, then the third.
//
// Kept per game in `cmui_kits_<game>.txt` next to the host's exe, the file of the Modern UI for the original game. The
// page goes on the screen as text (`send_page`), so a network client draws the same.
#![allow(static_mut_refs)]

use super::canvas::*;
use super::cmui::*;
use super::{challenge, club_history_action, club_screen_data, comp_click_menubar, exe, get_screen_param, pack_pixel, picture_at, set_screen_param, side_files, sponsor, tel26_add_button, tel26_back_next, to_latin1,
    G_SCREEN_MANAGER, SCREEN_PIXEL_FORMAT};
use crate::options::{on, Opt};
use core::cell::RefCell;
use std::ffi::CString;

static KIT: &[u8; 256 * 256 * 3] = include_bytes!("kit.bin"); // light, alpha, class of the cloth
static SHORTS: &[u8; 256 * 256 * 3] = include_bytes!("shorts.bin");
static SOCKS: &[u8; 256 * 256 * 3] = include_bytes!("socks.bin");
const N: i32 = 256;

const GOLD: [u8; 3] = [0xe0, 0xb8, 0x50];
const WHITE: [u8; 3] = [0xf0, 0xf2, 0xf4];
const LIGHT: [u8; 3] = [0xd8, 0xdc, 0xe2];
const GREY: [u8; 3] = [0x9a, 0xa0, 0xa8];

const DATA: &str = "kitx:";
const PAGE: &str = "kitp:";
/// The kit worn by the shirts of a tactics screen, a widget before them.
const SHIRTS: &str = "kitw:";
const BOX: [i32; 4] = [0x64, 0x50, 0x319, 0x226];
const CLICK: i32 = 0x35;
/// What a click is, its number in the low byte.
const TAB: usize = 1;
const PRIMARY: usize = 2;
const SECONDARY: usize = 3;
const DESIGN: usize = 4;
const TURN: usize = 5;
const MAKER: usize = 6;
const APPLY: usize = 7;
/// The screen's parameters: the club, the kit edited, the page of designs, the two kits (`kit_word`), what Apply said.
const P_CLUB: u32 = 0;
const P_TAB: u32 = 1;
const P_PAGE: u32 = 2;
const P_KITS: u32 = 3;
const P_SAID: u32 = 5;
const SAVED_NOW: usize = 1;
const WAIT: usize = 2;
const NOT_SAVED: usize = 3;

type RealKits = (Vec<u8>, [Option<Dressed>; 2]);

/// Paints w x h pixels: `pixel` gives the colour and how much of it (0 to 255) at a column and row. For pictures made at
/// the frame's size: the sharp picture (`cm0102_base::hd`) shows them stretched.
pub(super) unsafe fn blend(x: i32, y: i32, w: i32, h: i32, pixel: impl Fn(i32, i32) -> ([u8; 3], u32)) {
    if w > 0 && h > 0 && !dry() {
        super::paint_frame([x, y, x + w - 1, y + h - 1], |px, py| {
            let (c, a) = pixel(px - x, py - y);
            (wider(c), a as f32 / 255.0)
        });
    }
}

/// `blend` for what can be asked for points between the pixels: the middle of the first is 0.5, `step` (`hd::step`) the
/// distance to the next. Drawn at the size it has on the monitor.
pub(super) unsafe fn blend_shape(x: i32, y: i32, w: i32, h: i32, pixel: impl Fn(f32, f32) -> ([u8; 3], u32) + Sync) {
    if w > 0 && h > 0 {
        paint_shape([x, y, x + w - 1, y + h - 1], true, |px, py| {
            let (c, a) = pixel(px - x as f32 + 0.5, py - y as f32 + 0.5);
            (wider(c), a as f32 / 255.0)
        });
    }
}

pub(crate) const COLOURS: [(&str, [u8; 3]); 22] = [
    ("Club Default", [0, 0, 0]),
    ("White", [0xf2, 0xf2, 0xf0]),
    ("Black", [0x1a, 0x1a, 0x1c]),
    ("Claret", [0x7a, 0x1e, 0x34]),
    ("Orange", [0xf0, 0x7a, 0x1a]),
    ("Gold", [0xd8, 0xae, 0x3a]),
    ("Green", [0x1c, 0x8a, 0x3e]),
    ("Mint", [0x9a, 0xe0, 0xc0]),
    ("Sky Blue", [0x7c, 0xb8, 0xe8]),
    ("Royal Blue", [0x1e, 0x4c, 0xb8]),
    ("Navy", [0x16, 0x22, 0x48]),
    ("Purple", [0x5e, 0x2c, 0x8c]),
    ("Pink", [0xec, 0x8c, 0xb4]),
    ("Silver", [0xb8, 0xbc, 0xc2]),
    ("Charcoal", [0x44, 0x48, 0x4e]),
    ("Cream", [0xee, 0xe4, 0xc8]),
    ("Yellow", [0xf6, 0xd8, 0x1c]),
    ("Lime", [0x9c, 0xd8, 0x2a]),
    ("Teal", [0x16, 0x84, 0x84]),
    ("Turquoise", [0x2c, 0xc4, 0xc4]),
    ("Lavender", [0xb4, 0xa4, 0xe0]),
    ("Red", [0xd8, 0x1c, 0x2c]),
];

/// The chips left to right: Red before Claret.
const CHIP_ORDER: [u8; 22] = [0, 1, 2, 21, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20];

pub(crate) const DESIGNS: [&str; 24] = [
    "Club Default", "Trim", "Stripes", "Hoops", "Sash", "Halves", "Quarters", "Chevron", "Chest Band", "Pinstripes",
    "Contrast Sleeves", "Central Stripe", "Thin Vertical Stripes", "Wide Vertical Stripes", "Asymmetrical Stripes",
    "Thin Hoops", "Wide Hoops", "Double Central Stripe", "Offset Stripe", "Double Sash", "Faded Stripes",
    "Gradient Fade", "Geometric Pattern", "Subtle Tonal Pattern",
];

unsafe fn short_name(font: u32, name: &str, w: i32) -> Vec<u8> {
    let whole = name.as_bytes().to_vec();
    if text_width(font, &whole) <= w {
        return whole;
    }
    let words: Vec<&str> = name.split(' ').collect();
    let last = words.len() - 1;
    words.iter().enumerate().map(|(i, s)| if i < last { format!("{}.", &s[..1]) } else { s.to_string() }).collect::<Vec<_>>().join(" ").into_bytes()
}

pub(crate) const MAKERS: [&str; 12] = ["None", "Nikkie", "Adodis", "Panther", "Umbra", "New Balanse", "Kappo", "Macroni", "Castor", "Hommel", "Jomo", "Reebak"];

/// A kit as chosen: design, primary and secondary colour (indexes into `COLOURS`), maker.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Kit {
    pub(crate) design: u8,
    pub(crate) colours: [u8; 2],
    pub(crate) maker: u8,
}

/// A kit with its colours: what is drawn.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Dressed {
    pub(crate) design: u8,
    pub(crate) c: [[u8; 3]; 2],
    pub(crate) maker: u8,
}

/// The club's own kit: design 0 (Club Default) and the club's colours. (As drawn, a `Dressed`
/// design 0 is plain, 24 the broad central band of the real-kits table.)
const DEFAULT: Kit = Kit { design: 0, colours: [0, 0], maker: 0 };

const REAL_TABLE: &str = include_str!("kits_real.txt");

static mut REAL: Option<Vec<RealKits>> = None;

fn parse_kit(s: &str) -> Option<Dressed> {
    let f: Vec<&str> = s.trim().split(',').collect();
    let hex = |t: &str| (t.len() == 6).then(|| u32::from_str_radix(t, 16).ok()).flatten().map(|v| [(v >> 16) as u8, (v >> 8) as u8, v as u8]);
    (f.len() == 3).then_some(())?;
    Some(Dressed { design: f[0].parse::<u8>().ok().filter(|&d| d <= 24)?, c: [hex(f[1])?, hex(f[2])?], maker: 0 })
}

fn parse_real(text: &str) -> Vec<RealKits> {
    text.lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            (f.len() >= 2).then(|| (to_latin1(f[0].trim()), [parse_kit(f[1]), f.get(2).and_then(|s| parse_kit(s))]))
        })
        .collect()
}

#[cfg(test)]
#[test]
fn real_kits_parse() {
    let v = parse_real("# x\nAjax\t24,FFFFFF,D2122E\t0,1E4CB8,F6D81C\nBad\t99,FFFFFF,000000\n");
    assert_eq!(v[0].1[0], Some(Dressed { design: 24, c: [[255; 3], [0xd2, 0x12, 0x2e]], maker: 0 }));
    assert!(v[1].1[0].is_none());
    // every line of the shipped table reads
    for (k, l) in REAL_TABLE.lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty()).enumerate() {
        assert!(parse_real(l).first().is_some_and(|r| r.1[0].is_some()), "line {k}: {l}");
    }
}

/// The real kit `k` (0 home, 1 away) of the club, by its name.
unsafe fn real_kit(club: usize, k: usize) -> Option<Dressed> {
    let name = game_text(club + 4, 51);
    REAL.get_or_insert_with(|| parse_real(REAL_TABLE)).iter().find(|r| r.0 == name).and_then(|r| r.1[k])
}

/// A club's applied kits: home, away, and the kit season (the year of the 1 June it falls after)
/// and day they were applied.
#[derive(Clone, Copy)]
struct Saved {
    kits: [Kit; 2],
    season: i32,
    day: (i32, i32),
}

// ---- what a club wears ----

static mut FILE: String = String::new();
static mut SAVED: Vec<(usize, Saved)> = Vec::new();

unsafe fn saved(club: usize) -> Option<Saved> {
    load();
    let k = club_index(club)?;
    SAVED.iter().find(|s| s.0 == k).map(|s| s.1)
}

/// The kit season of a date: the year of the last 1 June.
fn kit_season(day: i32, year: i32) -> i32 {
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    if day >= 151 + leap as i32 { year } else { year - 1 }
}

unsafe fn today() -> (i32, i32) {
    (rd::<i16>(TODAY) as i32, rd::<i16>(TODAY + 2) as i32)
}

/// The kits of this game from its file (read again when the game changes).
unsafe fn load() {
    let Some(file) = side_files::file("cmui_kits") else { return };
    if file == FILE {
        return;
    }
    let Some(text) = side_files::read_text(&file) else { return };
    SAVED.clear();
    for l in text.lines() {
        let f: Vec<i32> = l.split(['\t', ',']).filter_map(|x| x.parse().ok()).collect();
        if f.len() == 12 && f[0] >= 0 {
            let kit = |o: usize| Kit { design: (f[o] as u8).min(23), colours: [(f[o + 1] as u8).min(21), (f[o + 2] as u8).min(21)], maker: (f[o + 3] as u8).min(11) };
            SAVED.push((f[0] as usize, Saved { kits: [kit(1), kit(5)], season: f[9], day: (f[10], f[11]) }));
        }
    }
    FILE = file;
}

unsafe fn save() {
    let k = |k: &Kit| format!("{},{},{},{}", k.design, k.colours[0], k.colours[1], k.maker);
    let out: String = SAVED.iter().map(|(c, s)| format!("{c}\t{}\t{}\t{}\t{},{}\n", k(&s.kits[0]), k(&s.kits[1]), s.season, s.day.0, s.day.1)).collect();
    side_files::write(&FILE, out);
}

/// Another game: its kits are read when they are asked for.
pub(crate) unsafe fn forget() {
    SAVED.clear();
    FILE.clear();
}

pub(super) unsafe fn club_index(club: usize) -> Option<usize> {
    let base = rd::<usize>(CLUB_TABLE);
    (club >= base && readable(club, CLUB_SIZE)).then(|| (club - base) / CLUB_SIZE)
}

fn kit_word(k: &Kit) -> u32 {
    u32::from_le_bytes([k.design, k.colours[0], k.colours[1], k.maker])
}

fn word_kit(w: u32) -> Kit {
    let b = w.to_le_bytes();
    Kit { design: b[0].min(23), colours: [b[1].min(21), b[2].min(21)], maker: b[3].min(11) }
}

/// The club's kit pair `k` (0 home, 1 away, 2 third) from its record: (foreground, background).
unsafe fn club_pair(club: usize, k: usize) -> Option<[[u8; 3]; 2]> {
    let mut out = [[0u8; 3]; 2];
    for (i, o) in out.iter_mut().enumerate() {
        let c = rd::<usize>(club + 0x83 + 4 * (2 * k + i));
        if !readable(c, 58) {
            return None;
        }
        *o = [rd::<u8>(c + 55), rd::<u8>(c + 56), rd::<u8>(c + 57)];
    }
    Some(out)
}

pub(crate) unsafe fn first_team(club: usize) -> Option<usize> {
    // (by record and name: another save loaded may put another club at the same record)
    static mut SEEN: Vec<(usize, String, Option<usize>)> = Vec::new();
    let name = latin1(&game_text(club + 4, 51)).into_owned();
    if let Some(s) = SEEN.iter().find(|s| s.0 == club && s.1 == name) {
        return s.2;
    }
    let mut senior = 1u32;
    let other = exe::club_get_linked_b_team(club, &mut senior, 0);
    let linked = (other != 0 && readable(other, CLUB_SIZE)).then_some((other, senior));
    let found = if let Some((other, senior)) = linked {
        (senior == 0).then_some(other)
    } else {
        // (by name when the game pairs none)
        reserve_core(&name).and_then(|core| {
        let (base, count) = (rd::<usize>(CLUB_TABLE), rd::<i32>(CLUB_COUNT).max(0) as usize);
        let names: Vec<(usize, String)> = (0..count).map(|k| base + k * CLUB_SIZE).filter(|&c| c != club).map(|c| (c, latin1(&game_text(c + 4, 51)).into_owned())).collect();
        let word = |n: &str| n.ends_with(&format!(" {core}")) || n.starts_with(&format!("{core} ")) || n.contains(&format!(" {core} "));
        names.iter().find(|n| n.1 == core).or_else(|| names.iter().filter(|n| reserve_core(&n.1).is_none() && word(&n.1)).min_by_key(|n| n.1.len())).map(|n| n.0)
        })
    };
    SEEN.push((club, name, found));
    found
}

/// A reserve side's first-team name ("Jong PSV": "PSV"), None: not a reserve side.
fn reserve_core(name: &str) -> Option<String> {
    if let Some(r) = name.strip_prefix("Jong ") {
        return Some(r.trim().to_string());
    }
    [" B", " II", " 2", " Reserves", " U21", " U23", " U19", " U18", " U17", " Amateure", " Castilla", " Atlètic"].iter().find_map(|s| name.strip_suffix(s)).map(|r| r.trim().to_string()).filter(|r| !r.is_empty())
}

#[cfg(test)]
#[test]
fn reserve_names() {
    assert_eq!(reserve_core("Jong Ajax").as_deref(), Some("Ajax"));
    assert_eq!(reserve_core("Bayern München II").as_deref(), Some("Bayern München"));
    assert_eq!(reserve_core("Willem II Tilburg"), None);
    assert_eq!(reserve_core("PSV"), None);
}

/// The club's own kit `k` as its record has it: the body in the background colour, the trim in the
/// foreground; an away kit it lacks is its home kit the other way round. A reserve side without a
/// real kit of its own wears its first team's.
unsafe fn club_default(club: usize, k: usize) -> Dressed {
    if let Some(real) = (k < 2).then(|| real_kit(club, k)).flatten() {
        return real;
    }
    if let Some(first) = first_team(club) {
        return kit_of(first, k);
    }
    let pair = club_pair(club, k).or_else(|| club_pair(club, 0).map(|[f, b]| if k == 0 { [f, b] } else { [b, f] })).unwrap_or([[0xe8; 3], [0x26, 0x52, 0x8e]]);
    Dressed { design: 1, c: [pair[1], pair[0]], maker: 0 }
}

/// A chosen kit's colours (Club Default: the club's own for that kit).
unsafe fn dress(club: usize, k: usize, kit: Kit) -> Dressed {
    dressed(club_default(club, k), kit)
}

/// The kit `kit` on a club whose own is `own`.
fn dressed(own: Dressed, kit: Kit) -> Dressed {
    let c = |i: usize| if kit.colours[i] == 0 { own.c[i] } else { COLOURS[kit.colours[i] as usize].1 };
    Dressed { design: if kit.design == 0 { own.design } else { kit.design }, c: [c(0), c(1)], maker: kit.maker }
}

/// The kit `k` (0 home, 1 away, 2 third) the club has.
unsafe fn kit_of(club: usize, k: usize) -> Dressed {
    match (k, saved(club)) {
        (0 | 1, Some(s)) => dress(club, k, s.kits[k]),
        _ => club_default(club, k),
    }
}

/// How much of the shirt the secondary colour covers, roughly, by design.
fn share(design: u8) -> f32 {
    match design {
        0 => 0.0,
        1 => 0.06,
        2 | 3 | 5 | 6 | 13 | 16 | 21 => 0.5,
        4 | 7 | 8 | 11 | 18 => 0.18,
        9 | 23 => 0.12,
        10 => 0.3,
        12 | 15 | 20 => 0.4,
        14 | 19 | 22 => 0.28,
        17 => 0.2,
        24 => 0.37,
        _ => 0.3,
    }
}

/// What the kit looks like from afar: its colours mixed by how much of it each covers.
fn look(k: &Dressed) -> [u8; 3] {
    let s = share(k.design);
    [0, 1, 2].map(|i| (k.c[0][i] as f32 * (1.0 - s) + k.c[1][i] as f32 * s) as u8)
}

/// Two kits too alike to tell apart on the pitch (the "redmean" colour distance of their looks).
pub(crate) fn clash(a: &Dressed, b: &Dressed) -> bool {
    redmean(look(a), look(b)) < 150.0
}

fn redmean(x: [u8; 3], y: [u8; 3]) -> f32 {
    let r = (x[0] as f32 + y[0] as f32) / 2.0;
    let d = [0, 1, 2].map(|i| x[i] as f32 - y[i] as f32);
    ((2.0 + r / 256.0) * d[0] * d[0] + 4.0 * d[1] * d[1] + (2.0 + (255.0 - r) / 256.0) * d[2] * d[2]).sqrt()
}

const COLOUR_TABLE: usize = 0xae23ec; // the game's Colour records (colour.dat, 58 bytes, red / green / blue at +55)

const COLOUR_COUNT: usize = 0xae2394;

/// The game's own colour record nearest to `c`: a club's record points at these.
unsafe fn game_colour(c: [u8; 3]) -> Option<usize> {
    let (base, n) = (rd::<usize>(COLOUR_TABLE), rd::<i32>(COLOUR_COUNT).clamp(0, 4096) as usize);
    let rgb = |r: usize| [rd::<u8>(r + 55), rd::<u8>(r + 56), rd::<u8>(r + 57)];
    (0..n).map(|i| base + i * 58).filter(|&r| readable(r, 58)).min_by(|&a, &b| redmean(rgb(a), c).total_cmp(&redmean(rgb(b), c)))
}

unsafe fn set_club_colours(club: usize, kits: [Kit; 2]) {
    for (k, kit) in kits.iter().enumerate() {
        for (i, slot) in [(0, 1), (1, 0)] {
            let chosen = kit.colours[i] as usize;
            if chosen == 0 {
                continue;
            }
            if let Some(r) = game_colour(COLOURS[chosen].1) {
                ((club + 0x83 + 4 * (2 * k + slot)) as *mut usize).write_unaligned(r);
            }
        }
    }
}

#[cfg(test)]
#[test]
fn kits_clash_by_their_look() {
    let k = |design: u8, a: [u8; 3], b: [u8; 3]| Dressed { design, c: [a, b], maker: 0 };
    let (red, white, blue, black) = ([0xc8, 0x10, 0x2e], [0xf2, 0xf2, 0xf0], [0x1e, 0x4c, 0xb8], [0x1a, 0x1a, 0x1c]);
    assert!(clash(&k(1, red, white), &k(1, [0xb0, 0x18, 0x30], black)));
    assert!(!clash(&k(1, red, white), &k(1, blue, white)));
    assert!(!clash(&k(1, white, black), &k(1, black, white)));
    // (black and white stripes look grey: they clash with neither plain white nor plain black)
    assert!(!clash(&k(2, white, black), &k(0, white, white)));
    assert_eq!(kit_season(150, 2027), 2026);
    assert_eq!(kit_season(151, 2027), 2027);
}

/// The kit the club wears in a match: at home its home kit; away its home kit unless that clashes
/// with the home side's, then the away kit, then the third.
pub(crate) unsafe fn for_match(club: usize, home: usize) -> Dressed {
    let own = kit_of(club, 0);
    if home == 0 || home == club || !readable(home, CLUB_SIZE) {
        return own;
    }
    let theirs = kit_of(home, 0);
    if !clash(&own, &theirs) {
        return own;
    }
    let away = kit_of(club, 1);
    if !clash(&away, &theirs) {
        return away;
    }
    let third = kit_of(club, 2);
    if !clash(&third, &theirs) { third } else { away }
}

/// The keeper's kit against the outfield kit: green, orange when that is green-ish; white trim.
pub(crate) fn keeper(k: &Dressed) -> Dressed {
    let [r, g, b] = look(k);
    let c = if g as i32 > r as i32 + 30 && g as i32 > b as i32 + 30 { [0xe8, 0x8a, 0x20] } else { [0x2a, 0x9a, 0x3a] };
    Dressed { design: 1, c: [c, [0xf4; 3]], maker: k.maker }
}

fn lum(c: [u8; 3]) -> i32 {
    c[0] as i32 * 3 + c[1] as i32 * 6 + c[2] as i32
}

/// How far `c` stands out from the part of the chest it stands out from least.
fn stands_out(k: &Dressed, c: [u8; 3]) -> i32 {
    [0.36, 0.43, 0.5, 0.57, 0.64].iter().map(|&u| (lum(c) - lum(cloth(k.design, k.c, u, 0.45, 1))).abs()).min().unwrap_or(0)
}

/// The plain square behind the number on a shirt whose pattern leaves no colour readable (stripes), as on real ones.
fn number_patch(k: &Dressed) -> Option<[u8; 3]> {
    let ink = number_colour(k);
    let far = |c: [u8; 3]| (lum(c) - lum(ink)).abs();
    (stands_out(k, ink) < 700).then(|| if far(k.c[0]) >= far(k.c[1]) { k.c[0] } else { k.c[1] })
}

#[cfg(test)]
#[test]
fn numbers_are_readable_on_stripes() {
    let kit = |design, c| Dressed { design, c, maker: 0 };
    let red_white = kit(2, [[0xc8, 0x10, 0x10], [0xf4; 3]]);
    assert_eq!(number_patch(&red_white), Some([0xf4; 3]));
    assert_eq!(number_patch(&kit(0, [[0xc8, 0x10, 0x10], [0xf4; 3]])), None);
    let black_white = kit(2, [[0x10; 3], [0xf4; 3]]);
    let p = number_patch(&black_white).unwrap();
    assert!((lum(p) - lum(number_colour(&black_white))).abs() > 1500);
}

pub(crate) fn number_colour(k: &Dressed) -> [u8; 3] {
    let stands_out = |c: [u8; 3]| stands_out(k, c);
    let (dark, light) = ([0x10, 0x12, 0x14], [0xf4; 3]);
    if stands_out(k.c[1]) > 900 {
        k.c[1]
    } else if stands_out(dark) >= stands_out(light) {
        dark
    } else {
        light
    }
}

fn mix(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    let t = t.clamp(0.0, 1.0);
    [0, 1, 2].map(|i| (a[i] as f32 * (1.0 - t) + b[i] as f32 * t) as u8)
}

/// The colour of the cloth at (u, v) of the shirt picture (0..1, v down) of class 1 body, 2
/// sleeve, 3 collar and cuffs: the design's pattern. The body runs from u 0.23 to 0.77, the
/// collar's foot at v 0.1, the hem at 0.9.
fn cloth(design: u8, c: [[u8; 3]; 2], u: f32, v: f32, class: u8) -> [u8; 3] {
    let [a, b] = c;
    let x = u - 0.5;
    let y = (v - 0.1) / 0.8; // 0 at the collar's foot, 1 at the hem
    let pick = |second: bool| if second { b } else { a };
    let stripes = |w: f32| ((x / w + 0.5).floor() as i32).rem_euclid(2) == 1;
    let hoops = |h: f32| ((y / h).floor() as i32).rem_euclid(2) == 1;
    // (a band from the left shoulder down to the right hip, its centre line at offset `o`)
    let sash = |o: f32, w: f32| (x * 0.83 - (y - 0.5) * 0.56 - o).abs() < w;
    if class == 3 {
        return if design == 0 { a } else { b };
    }
    // (most patterns leave the sleeves plain; halves, quarters and the tonal ones run onto them)
    if class == 2 && !matches!(design, 5 | 6 | 21 | 22 | 23) {
        return pick(design == 10);
    }
    match design {
        2 => pick(stripes(0.078)),
        3 => pick(hoops(0.14)),
        4 => pick(sash(0.0, 0.07)),
        5 => pick(x > 0.0),
        6 => pick((x > 0.0) != (y > 0.42)),
        7 => pick({ let d = y - 0.12 - x.abs() * 0.9; (0.0..0.1).contains(&d) }),
        8 => pick((0.2..0.36).contains(&y)),
        9 => pick((x / 0.045).rem_euclid(1.0) < 0.16),
        11 => pick(x.abs() < 0.055),
        12 => pick(stripes(0.04)),
        13 => pick(stripes(0.12)),
        14 => pick(x < 0.0 && stripes(0.06)),
        15 => pick(hoops(0.07)),
        16 => pick(hoops(0.25)),
        17 => pick((0.03..0.075).contains(&x.abs())),
        18 => pick((0.09..0.16).contains(&x)),
        19 => pick(sash(-0.07, 0.035) || sash(0.07, 0.035)),
        20 => if stripes(0.078) { mix(a, b, 1.0 - y) } else { a },
        21 => mix(a, b, y),
        22 => {
            // (diamonds: a checker on the diagonals, the second colour light on it)
            let (p, q) = (((x + y * 0.6) / 0.09).floor() as i32, ((x - y * 0.6) / 0.09).floor() as i32);
            if (p + q).rem_euclid(2) == 1 { mix(a, b, 0.4) } else { a }
        }
        23 => if ((x - y * 0.5) / 0.03).rem_euclid(2.0) < 1.0 { mix(a, b, 0.14) } else { a },
        24 => pick(x.abs() < 0.1),
        _ => a,
    }
}

/// A computer club's maker, the same all kit season. ponytail: a hash of club and season, every
/// maker alike; by reputation if the big clubs should wear the big names.
unsafe fn ai_maker(club: usize) -> u8 {
    let (d, y) = today();
    let h = (club_index(club).unwrap_or(club) as u64 + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ (kit_season(d, y) as u64).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    ((h >> 33) % 11) as u8 + 1
}

/// The year from whose 1 June the club's kits can change again, when they cannot now.
unsafe fn locked_until(club: usize) -> Option<i32> {
    let s = saved(club)?;
    let (day, year) = today();
    (kit_season(day, year) <= s.season && s.day != (day, year)).then_some(s.season + 1)
}

/// The kits applied to a club: kept in the game's kits file, the club's colours set.
unsafe fn store(club: usize, kits: [Kit; 2]) -> Result<(), usize> {
    if locked_until(club).is_some() {
        return Err(WAIT);
    }
    let (Some(k), false) = (club_index(club), FILE.is_empty()) else {
        return Err(NOT_SAVED);
    };
    let (day, year) = today();
    SAVED.retain(|s| s.0 != k);
    SAVED.push((k, Saved { kits, season: kit_season(day, year), day: (day, year) }));
    save();
    set_club_colours(club, kits);
    Ok(())
}

/// The maker a club wears this kit season (an index into `MAKERS`): its applied kits', else a computer club's own pick.
pub(super) unsafe fn maker_of(club: usize) -> u8 {
    match saved(club) {
        Some(s) if s.kits[0].maker != 0 => s.kits[0].maker,
        _ if sponsor::human_clubs().contains(&club) => 0,
        _ => ai_maker(club),
    }
}

fn kit_text(k: &Dressed) -> String {
    let [a, b] = k.c.map(|c| format!("{:02X}{:02X}{:02X}", c[0], c[1], c[2]));
    format!("{},{a},{b},{}", k.design, k.maker)
}

fn text_kit(s: &str) -> Option<Dressed> {
    let (kit, maker) = s.rsplit_once(',')?;
    Some(Dressed { maker: maker.parse::<u8>().ok()?.min(11), ..parse_kit(kit)? })
}

// ---- the shirts on the tactics pitch ----

/// The kit on the shirts drawn next, and the faces of the field players' and the keeper's shirts.
static mut WORN: Option<(Dressed, u32, u32)> = None;

/// Puts before a tactics screen's shirts what `club` wears against the home side `home` (0 no match); `field` and `keeper`
/// are the faces the shirts get. Returns the colour of the numbers on them.
pub(crate) unsafe fn kits_on_pitch(club: usize, home: usize, field: u32, keeper: u32) -> u32 {
    let kit = for_match(club, home);
    picture_at([0x64, 0x50, 0x65, 0x51], &format!("{SHIRTS}{}|{}|{}", kit_text(&kit), field & 0xffff, keeper & 0xffff));
    let c = number_colour(&kit);
    pack_pixel(c[0], c[1], c[2], SCREEN_PIXEL_FORMAT) as u32
}

fn read_worn(text: &str) -> Option<(Dressed, u32, u32)> {
    let mut f = text.split('|');
    Some((text_kit(f.next()?)?, f.next()?.parse().ok()?, f.next()?.parse().ok()?))
}

/// Draws a shirt of the tactics pitch in its club's kit; false when it has another face (a change on its way).
pub(crate) unsafe fn kits_shirt([x1, y1, x2, y2]: [i32; 4], face: u16) -> bool {
    let Some((kit, field, keeper)) = WORN.filter(|_| on(Opt::Kits)) else { return false };
    if face as u32 != field && face as u32 != keeper {
        return false;
    }
    draw_marker(&kit, face as u32 != field, x1, y1, x2, y2);
    true
}

// ---- the screen ----

/// The page as it goes on the screen.
struct Sheet {
    club: String,
    /// Another club's kits, nothing to change.
    view: bool,
    tab: usize,
    page: usize,
    message: String,
    sponsor: String,
    edit: [Kit; 2],
    /// The club's own kits (Club Default) and the colours of its record.
    own: [Dressed; 2],
    pair: [[[u8; 3]; 2]; 2],
}

impl Sheet {
    fn text(&self) -> String {
        let mut out = format!("{}\t{}\t{}\t{}\t{}\t{}", self.club, self.view as u8, self.tab, self.page, self.message, self.sponsor);
        for k in 0..2 {
            let pair = Dressed { design: 0, c: self.pair[k], maker: 0 };
            out += &format!("\n{}\t{}\t{}", kit_word(&self.edit[k]), kit_text(&self.own[k]), kit_text(&pair));
        }
        out
    }

    fn of_text(text: &str) -> Option<Sheet> {
        let lines: Vec<Vec<&str>> = text.lines().map(|l| l.split('\t').collect()).collect();
        if lines.len() != 3 || lines[0].len() != 6 || lines[1..].iter().any(|l| l.len() != 3) {
            return None;
        }
        let kit = |k: usize| Some((word_kit(lines[k][0].parse().ok()?), text_kit(lines[k][1])?, text_kit(lines[k][2])?.c));
        let (home, away) = (kit(1)?, kit(2)?);
        let h = &lines[0];
        Some(Sheet {
            club: h[0].into(),
            view: h[1] == "1",
            tab: h[2].parse::<usize>().ok()?.min(1),
            page: h[3].parse::<usize>().ok()?.min(1),
            message: h[4].into(),
            sponsor: h[5].into(),
            edit: [home.0, away.0],
            own: [home.1, away.1],
            pair: [home.2, away.2],
        })
    }
}

#[cfg(test)]
#[test]
fn the_page_reads_back() {
    let kit = Kit { design: 7, colours: [3, 21], maker: 11 };
    assert_eq!(word_kit(kit_word(&kit)), kit);
    let own = Dressed { design: 24, c: [[255; 3], [0xd2, 0x12, 0x2e]], maker: 0 };
    let s = Sheet { club: "Ajax".into(), view: false, tab: 1, page: 0, message: "Saved".into(), sponsor: String::new(), edit: [kit, DEFAULT], own: [own; 2], pair: [own.c; 2] };
    let back = Sheet::of_text(&s.text()).unwrap();
    assert_eq!(back.text(), s.text());
    assert!(back.edit[0] == kit && back.own[1] == own && back.tab == 1 && !back.view);
    assert_eq!(read_worn(&format!("{}|7|9", kit_text(&own))), Some((own, 7, 9)));
}

thread_local! {
    /// While the page is laid out (nothing drawn), what can be clicked and where.
    static HITS: RefCell<Option<Vec<(Rect, usize)>>> = const { RefCell::new(None) };
}

fn hit(r: Rect, what: usize, n: usize) {
    HITS.with_borrow_mut(|h| if let Some(h) = h { h.push((r, what << 8 | n)) });
}

/// The manager at the screen has this club.
pub(super) unsafe fn own_club(club: usize) -> bool {
    club != 0 && exe::database_is_national_team(club) == 0 && exe::human_manager_current_controls_club(club, 0, 1) != 0
}

/// Opens the Kit Designer of the manager's own club, or the kits of another.
pub(crate) unsafe fn kits_open(club: usize) {
    if club == 0 || exe::screenmanager_open_screen(G_SCREEN_MANAGER, kits_draw as usize, kits_input as usize, 0, 0usize, 0) == 0 {
        return;
    }
    let mut edit = saved(club).map_or([DEFAULT; 2], |s| s.kits);
    // (one maker for both kits)
    let maker = if edit[0].maker != 0 { edit[0].maker } else if edit[1].maker != 0 { edit[1].maker } else if own_club(club) { 0 } else { maker_of(club) };
    edit.iter_mut().for_each(|k| k.maker = maker);
    for (k, v) in [(P_CLUB, club), (P_TAB, 0), (P_PAGE, 0), (P_KITS, kit_word(&edit[0]) as usize), (P_KITS + 1, kit_word(&edit[1]) as usize), (P_SAID, 0)] {
        set_screen_param(k, v);
    }
}

unsafe extern "C" fn kits_input(widget: u32) -> i32 {
    if widget as i16 != -1 && club_history_action(widget) as i32 == CLICK {
        let value = club_screen_data(widget) as usize;
        click(value >> 8, value & 0xff);
        return -11;
    }
    comp_click_menubar(widget)
}

unsafe fn click(what: usize, n: usize) {
    let club = get_screen_param(P_CLUB);
    if !own_club(club) {
        return;
    }
    let tab = get_screen_param(P_TAB).min(1);
    let mut kits = [0, 1].map(|k| word_kit(get_screen_param(P_KITS + k) as u32));
    match what {
        TAB => set_screen_param(P_TAB, n),
        TURN => set_screen_param(P_PAGE, n),
        PRIMARY => kits[tab].colours[0] = n as u8,
        SECONDARY => kits[tab].colours[1] = n as u8,
        DESIGN => kits[tab].design = n as u8,
        MAKER => kits.iter_mut().for_each(|k| k.maker = n as u8),
        _ => {}
    }
    for k in 0..2 {
        set_screen_param(P_KITS + k as u32, kit_word(&kits[k]) as usize);
    }
    if what == APPLY {
        set_screen_param(P_SAID, store(club, kits).err().unwrap_or(SAVED_NOW));
    } else if get_screen_param(P_SAID) == SAVED_NOW {
        set_screen_param(P_SAID, 0);
    }
}

unsafe extern "C" fn kits_draw() {
    let club = get_screen_param(P_CLUB);
    let own = own_club(club);
    exe::background_set_club_picture(club, 0, 0);
    let (mut fore, mut back) = (0xffffu32, 0u32);
    exe::database_get_club_kit_colours(club, 1, &mut fore, &mut back);
    let (day, year) = today();
    let season = kit_season(day, year);
    let name = game_text(club + 4, 51);
    let title = if own { " - Kit Designer".to_string() } else { format!(" - Kits {season}/{:02}", (season + 1) % 100) };
    let title = CString::new([&name[..], title.as_bytes()].concat()).unwrap_or_default();
    exe::screenmanager_add_screen_title(G_SCREEN_MANAGER, back, fore, title.as_ptr() as usize);
    exe::menubar_build(4, 0);
    let league = rd::<usize>(club + 0x57);
    if readable(league, 55) {
        let league = CString::new(game_text(league + 4, 51)).unwrap_or_default();
        exe::screenmanager_add_screen_subtitle(G_SCREEN_MANAGER, league.as_ptr() as usize, 1);
    }

    let locked = locked_until(club);
    let message = match (get_screen_param(P_SAID), locked) {
        (SAVED_NOW, _) => "Saved".to_string(),
        (WAIT, Some(y)) => format!("Wait until 1 June to change your kit (1 June {y})."),
        (NOT_SAVED, _) => "Could not save".to_string(),
        (_, Some(y)) => format!("Applied this season: the kit can be changed again from 1 June {y}."),
        _ => format!("Note: Applying will lock your chosen kit designs until 1 June {}", season + 1),
    };
    let own_kits = [club_default(club, 0), club_default(club, 1)];
    let sheet = Sheet {
        club: latin1(&name).into_owned(),
        view: !own,
        tab: get_screen_param(P_TAB).min(1),
        page: get_screen_param(P_PAGE).min(1),
        message,
        sponsor: if on(Opt::Stadium) { sponsor::current(club).unwrap_or_default() } else { String::new() },
        edit: [0, 1].map(|k| word_kit(get_screen_param(P_KITS + k) as u32)),
        own: own_kits,
        pair: [0, 1].map(|k| club_pair(club, k).unwrap_or(own_kits[k].c)),
    };
    send_page(DATA, &sheet.text());
    picture_at(BOX, PAGE);
    HITS.set(Some(Vec::new()));
    laid_out(|| draw_page(&sheet, on_screen(BOX)));
    let hits = HITS.take().unwrap_or_default();
    tel26_back_next();
    if own {
        for (rect, value) in hits {
            let [x1, y1, x2, y2] = in_layout(rect).map(|v| v as u32);
            tel26_add_button([x1, y1, x2, y2, 1, 0, 1, 1, 0, c"".as_ptr() as u32, CLICK as u32, value as u32]);
        }
        let (label, face, ink) = match locked {
            Some(y) => (format!("Locked Until 1 June {y}"), [0x3a, 0x3e, 0x46], GREY),
            None => ("Apply (Locks Until 1 June)".to_string(), [0x40, 0x77, 0x4f], WHITE),
        };
        let word = |c: [u8; 3]| pack_pixel(c[0], c[1], c[2], SCREEN_PIXEL_FORMAT) as u32;
        let label = CString::new(label).unwrap_or_default();
        // in the place of Next, which has nothing to go to from here
        tel26_add_button([0x26b, 0x22c, 0x315, 0x24d, 0x30, word(face), 0xc, 1, word(ink), label.as_ptr() as u32, CLICK as u32, (APPLY << 8) as u32]);
    }
}

/// Draws widget `item` when it is the kit page or tells a tactics screen's kit.
pub(crate) unsafe fn kits_picture(item: usize, text: &[u8], rect: [i32; 4]) -> bool {
    if let Some(worn) = text.strip_prefix(SHIRTS.as_bytes()) {
        WORN = read_worn(&latin1(worn));
        return true;
    }
    if text == PAGE.as_bytes() {
        if let Some(sheet) = Sheet::of_text(&sent_page(item, DATA, PAGE)) {
            draw_page(&sheet, rect);
        }
    }
    text == PAGE.as_bytes() || text.starts_with(DATA.as_bytes())
}

/// The page: a note strip with the lock and the sponsor, Edit Home / Edit Away, the two kits side by side (shirt, shorts,
/// socks), then designs, colours and makers in three panels; another club's kits with three cards under them. The measures
/// are those of a 1280 x 800 picture whose part (118, 100) to (1257, 738) fills the box.
unsafe fn draw_page(p: &Sheet, [left, top, right, bottom]: [i32; 4]) {
    let hx = |px: i32| left + (px - 118) * (right - left) / 1139;
    let vl = |py: i32| py * (bottom - top) / 638;
    let vy = |py: i32| top + (py - 100) * (bottom - top) / 638;
    let (f1, f2, f3, f5, f6) = (1, 2, 3, 5, 6);
    let r = vl(4).max(3);
    let line_gold = [0xd8, 0xb6, 0x76];
    let name = to_latin1(&p.club);
    blend_shape(left, top, right - left, bottom - top, |_, y| (mix([0x2f, 0x10, 0x40], [0x40, 0x26, 0x52], y / (bottom - top) as f32), 255));
    let (n1, n2) = (vy(108), vy(143));
    rounded(hx(130), n1, hx(1245), n2, [0x2a, 0x43, 0x62], r);
    let mut sponsor_x = hx(1236);
    if !p.sponsor.is_empty() {
        let s = to_latin1(&p.sponsor.to_uppercase());
        text_at(sponsor_x, n1, n2, f3, WHITE, &s, 2);
        sponsor_x -= text_width(f3, &s) + 8;
        text_at(sponsor_x, n1, n2, f2, GREY, b"Current Sponsor:", 2);
        sponsor_x -= text_width(f2, b"Current Sponsor:") + 20;
    }
    if p.view {
        let note = [name.as_slice(), b" wears these kits this season"].concat();
        text_at(hx(141), n1, n2, f2, WHITE, &clip_text(f2, &note, sponsor_x - hx(141)), 0);
    } else {
        let icon = (n2 - n1) * 56 / 100;
        warning(hx(141), (n1 + n2) / 2, icon);
        let note = p.message.clone().into_bytes();
        let nx = hx(141) + icon + icon / 2;
        text_at(nx, n1, n2, f2, GOLD, &clip_text(f2, &note, sponsor_x - nx), 0);
    }
    // Edit Home Kit / Edit Away Kit
    let (t1, t2) = (vy(157), vy(189));
    for (k, label) in [b"Edit Home Kit".as_slice(), b"Edit Away Kit"].iter().enumerate().filter(|_| !p.view) {
        let (x1, x2) = if k == 0 { (hx(536), hx(688)) } else { (hx(689), hx(838)) };
        let chosen = p.tab == k;
        if chosen {
            rounded(x1, t1, x2, t2, line_gold, r);
            rounded(x1 + 1, t1 + 1, x2 - 1, t2 - 1, [0x2e, 0x35, 0x45], r - 1);
        } else {
            rounded(x1, t1, x2, t2, [0x33, 0x44, 0x60], r);
        }
        text_at((x1 + x2) / 2, t1, t2, fit_font(&[f3, f2, f1], label, x2 - x1 - 8), if chosen { GOLD } else { WHITE }, label, 1);
        hit((x1, t1, x2, t2), TAB, k as usize);
    }
    // the two kits side by side, the one being edited marked; a click on the other edits it
    let worn = [0, 1].map(|k| dressed(p.own[k], p.edit[k]));
    // (looking at another club's: the kits take the room of the toggle and the three panels)
    let (k1, kh, kc, k2) = if p.view { (vy(157), vy(189), vy(528), vy(560)) } else { (vy(197), vy(229), vy(466), vy(498)) };
    for k in 0..2 {
        let (x1, x2) = if k == 0 { (hx(130), hx(680)) } else { (hx(696), hx(1245)) };
        panel((x1, k1, x2, k2), kh, [0x38, 0x49, 0x65], r);
        fill(x1 + 1, kc, x2 - 1, kc + 1, [0x45, 0x4d, 0x64]);
        fill(x1 + 1, kc + 1, x2 - 1, k2 - r, [0x22, 0x23, 0x38]);
        let title: &[u8] = if k == 0 { b"HOME KIT" } else { b"AWAY KIT" };
        let (chip, chip_bg, chip_ink): (&[u8], [u8; 3], [u8; 3]) = if p.tab == k { (b"EDITING", [0xd8, 0xae, 0x3a], [0x29, 0x1e, 0x00]) } else { (b"VIEWING", [0x33, 0x3e, 0x50], [0xaa, 0xb4, 0xc4]) };
        let (tw, cw) = (text_width(f3, title), if p.view { -10 } else { text_width(f1, chip) + 14 });
        let tx = (x1 + x2 - tw - 10 - cw) / 2;
        text_at(tx, k1, kh, f3, WHITE, title, 0);
        if !p.view {
            let (c1, c2) = (k1 + (kh - k1) * 24 / 100, kh - (kh - k1) * 24 / 100);
            rounded(tx + tw + 10, c1, tx + tw + 10 + cw, c2, chip_bg, 2);
            text_at(tx + tw + 10 + cw / 2, c1, c2, f1, chip_ink, chip, 1);
        }
        // shirt, shorts over socks: as wide as the shirt and a half
        let h = ((kc - kh) * 86 / 100).min((x2 - x1) * 88 / 149);
        kit_group(&worn[k], &name, &p.sponsor, (x1 + x2 - h * 149 / 100) / 2, kh + (kc - kh - h) / 2, h);
        let kit = p.edit[k];
        // (a Club Default colour by the name nearest the club's own)
        let named = |i: usize| if kit.colours[i] == 0 { colour_name(worn[k].c[i]) } else { COLOURS[kit.colours[i] as usize].0 };
        // (the pattern worn, Club Default's too: PSV's "Stripes", not "Club Default")
        let what = format!("{} - {} / {}", design_name(worn[k].design), named(0), named(1)).into_bytes();
        let maker = MAKERS[worn[k].maker as usize].as_bytes();
        let parts: [(&[u8], [u8; 3]); 5] = [(b"Design: ", GREY), (&what, WHITE), (b"|", GREY), (b"Maker: ", GREY), (maker, WHITE)];
        let all: Vec<u8> = parts.iter().flat_map(|p| p.0.iter().copied()).collect();
        let font = fit_font(&[f2, f1], &all, x2 - x1 - 12);
        segments((x1 + x2) / 2, kc + 1, k2, font, &parts, 1);
        if !p.view {
            hit((x1, k1, x2, k2), TAB, k as usize);
        }
    }
    if p.view {
        // three cards under the kits: the shirt sponsor, both kits' colours, the maker
        let (b1, bh, b2) = (vy(574), vy(606), vy(730));
        let cards = [(hx(130), hx(522), b"SHIRT SPONSOR".as_slice()), (hx(536), hx(967), b"KIT COLOURS"), (hx(982), hx(1245), b"KIT MANUFACTURER")];
        for &(x1, x2, t) in &cards {
            panel((x1, b1, x2, b2), bh, [0x3a, 0x4c, 0x64], r);
            text_at((x1 + x2) / 2, b1, bh, fit_font(&[f3, f2, f1], t, x2 - x1 - 10), GOLD, t, 1);
        }
        let (pad, y1, y2) = (vl(10), bh + vl(10), b2 - vl(10));
        // (the sponsor's own logo on a white board, as on an advertising board; its name else)
        let (x1, x2) = (cards[0].0 + pad * 2, cards[0].1 - pad * 2);
        match p.sponsor.as_str() {
            s if !s.is_empty() => {
                rounded(x1, y1, x2, y2, [0xf6, 0xf6, 0xf4], r);
                if !sponsor::draw_logo(s, (x1 + pad, y1 + pad / 2, x2 - pad, y2 - pad / 2), false) {
                    let t = to_latin1(&s.to_uppercase());
                    text_at((x1 + x2) / 2, y1, y2, fit_font(&[f6, f5, f3, f2], &t, x2 - x1 - 2 * pad), [0x1a, 0x1a, 0x1c], &t, 1);
                }
            }
            _ => text_at((x1 + x2) / 2, y1, y2, f3, GREY, b"None", 1),
        }
        // (each kit: two swatches and their names)
        let (x1, x2) = (cards[1].0 + pad * 2, cards[1].1 - pad * 2);
        let row = (y2 - y1) / 2;
        for k in 0..2 {
            let (ry1, ry2) = (y1 + k as i32 * row, y1 + (k as i32 + 1) * row);
            let sw = (ry2 - ry1) * 55 / 100;
            let sy = (ry1 + ry2 - sw) / 2;
            text_at(x1, ry1, ry2, f2, GREY, if k == 0 { b"Home" } else { b"Away" }, 0);
            let sx = x1 + text_width(f2, b"Away") + pad * 2;
            for i in 0..2 {
                let x = sx + i as i32 * (sw + pad / 2);
                rounded(x - 1, sy - 1, x + sw + 1, sy + sw + 1, [0x4f, 0x54, 0x6a], 3);
                rounded(x, sy, x + sw, sy + sw, worn[k].c[i], 3);
            }
            let named = |i: usize| if p.edit[k].colours[i] == 0 { colour_name(worn[k].c[i]) } else { COLOURS[p.edit[k].colours[i] as usize].0 };
            let t = format!("{} / {}", named(0), named(1)).into_bytes();
            let tx = sx + 2 * sw + pad * 2;
            text_at(tx, ry1, ry2, f3, WHITE, &clip_text(f3, &t, x2 - tx), 0);
        }
        // (the maker's whole logo in white, its name under it)
        let (x1, x2) = (cards[2].0 + pad * 2, cards[2].1 - pad * 2);
        let maker = MAKERS[p.edit[0].maker as usize];
        let ny = y2 - (y2 - y1) * 22 / 100;
        if p.edit[0].maker == 0 {
            text_at((x1 + x2) / 2, y1, y2, f3, GREY, b"None", 1);
        } else {
            if !sponsor::draw_logo_ink(maker, (x1, y1, x2, ny - pad / 2), WHITE) {
                text_at((x1 + x2) / 2, y1, ny, f5, WHITE, maker.as_bytes(), 1);
            }
            text_at((x1 + x2) / 2, ny, y2, f2, LIGHT, maker.as_bytes(), 1);
        }
        return;
    }
    // the three panels: designs, colours, makers
    let (b1, bh, b2) = (vy(514), vy(546), vy(730));
    let side: &[u8] = if p.tab == 0 { b"Home" } else { b"Away" };
    for (x1, x2, t) in [(hx(130), hx(522), b"KIT DESIGNS - 24 PATTERNS".as_slice()), (hx(536), hx(967), b"KIT COLOURS"), (hx(982), hx(1245), b"KIT MANUFACTURER")] {
        panel((x1, b1, x2, b2), bh, [0x3a, 0x4c, 0x64], r);
        text_at((x1 + x2) / 2, b1, bh, fit_font(&[f3, f2, f1], t, x2 - x1 - 10), GOLD, t, 1);
    }
    // designs: 12 a page, 6 a row, the pager under them
    let (a1, a2) = (hx(140), hx(513));
    let gap = ((a2 - a1) / 34).max(3);
    let tw = (a2 - a1 - 5 * gap) / 6;
    let (ty0, th, gy) = (vy(554), vy(621) - vy(554), vl(7).max(3));
    for i in 0..12usize {
        let design = (p.page * 12 + i) as u8;
        let (x, y) = (a1 + (i as i32 % 6) * (tw + gap), ty0 + (i as i32 / 6) * (th + gy));
        let chosen = p.edit[p.tab].design == design;
        rounded(x, y, x + tw, y + th, if chosen { line_gold } else { [0x4f, 0x54, 0x6a] }, 3);
        let e = if chosen { 2 } else { 1 };
        rounded(x + e, y + e, x + tw - e, y + th - e, if chosen { [0x4b, 0x47, 0x3e] } else { [0x26, 0x2a, 0x40] }, 2);
        let pic = (tw * 82 / 100).min(th * 64 / 100);
        draw(&dressed(p.own[p.tab], Kit { design, ..p.edit[p.tab] }), x + (tw - pic) / 2, y + th * 4 / 100, pic, 255);
        let label = short_name(f1, DESIGNS[design as usize], tw - 4);
        text_at(x + tw / 2, y + th * 4 / 100 + pic, y + th - 1, f1, WHITE, &clip_text(f1, &label, tw - 4), 1);
        hit((x, y, x + tw, y + th), DESIGN, design as usize);
    }
    let (p1, p2) = (vy(700), vy(722));
    let bx = p2 - p1;
    let (l1, l2) = (b"Designs 1 - 12".as_slice(), b"13 - 24".as_slice());
    let sep = space(f1) * 5;
    let total = bx * 2 + 16 + text_width(f1, l1) + sep + text_width(f1, l2);
    let mut x = (hx(130) + hx(522) - total) / 2;
    rounded(x, p1, x + bx, p2, [0x99, 0x8c, 0x58], 3);
    text_at(x + bx / 2, p1, p2, f2, [0x1a, 0x1a, 0x1c], b"<", 1);
    let start = x;
    x += bx + 8;
    text_at(x, p1, p2, f1, if p.page == 0 { WHITE } else { GREY }, l1, 0);
    x += text_width(f1, l1);
    hit((start, p1, x, p2), TURN, 0 as usize);
    bar(x + sep / 2, p1, p2, GREY);
    x += sep;
    let start = x;
    text_at(x, p1, p2, f1, if p.page == 1 { WHITE } else { GREY }, l2, 0);
    x += text_width(f1, l2) + 8;
    rounded(x, p1, x + bx, p2, [0x99, 0x8c, 0x58], 3);
    text_at(x + bx / 2, p1, p2, f2, [0x1a, 0x1a, 0x1c], b">", 1);
    hit((start, p1, x + bx, p2), TURN, 1 as usize);
    // colours: the primary, a line, the secondary; each its label, 22 chips, what is chosen
    let (c1, c2) = (hx(549), hx(955));
    let cg = ((c2 - c1) / 140).max(2);
    let cw = (c2 - c1 - 21 * cg) / 22;
    fill(c1, vy(637), c2, vy(637) + 1, [0x34, 0x3a, 0x52]);
    for (k, (base, title, short)) in [(560, b"Primary".as_slice(), b"Primary: ".as_slice()), (649, b"Secondary", b"Secondary: ")].into_iter().enumerate() {
        let label = [side, b" ", title, b" Colour"].concat();
        text_at(c1, vy(base), vy(base + 18), f2, WHITE, &label, 0);
        let (y1, y2) = (vy(base + 26), vy(base + 44));
        for (slot, &i) in CHIP_ORDER.iter().enumerate() {
            let (i, c) = (i as usize, &COLOURS[i as usize].1);
            let x = c1 + slot as i32 * (cw + cg);
            let chosen = p.edit[p.tab].colours[k] == i as u8;
            if chosen {
                rounded(x - 3, y1 - 3, x + cw + 3, y2 + 3, WHITE, 3);
                rounded(x - 1, y1 - 1, x + cw + 1, y2 + 1, [0x21, 0x24, 0x37], 2);
            }
            if i == 0 {
                // (Club Default: the club's own pair, split on the diagonal)
                let ([a, b], (w_, h_)) = (p.pair[p.tab], (cw, y2 - y1));
                fill(x, y1, x + cw, y2, a);
                blend_shape(x, y1, w_, h_, |col, row| if col * h_ as f32 + row * w_ as f32 > (w_ * h_) as f32 { (b, 255) } else { ([0; 3], 0) });
            } else {
                rounded(x, y1, x + cw, y2, *c, 2);
            }
            hit((x, y1, x + cw, y2), if k == 0 { PRIMARY } else { SECONDARY }, i);
        }
        let chosen = p.edit[p.tab].colours[k] as usize;
        let value = if chosen == 0 { format!("Club Default ({})", colour_name(worn[p.tab].c[k])) } else { COLOURS[chosen].0.to_string() };
        segments(c1, vy(base + 50), vy(base + 68), f2, &[(short, GREY), (value.as_bytes(), WHITE)], 0);
    }
    // makers: 4 a row, their logos in white
    let (m1, m2) = (hx(991), hx(1237));
    let mg = ((m2 - m1) / 28).max(3);
    let mw = (m2 - m1 - 3 * mg) / 4;
    let (my1, my2) = (vy(554), vy(722));
    let mh = (my2 - my1 - 2 * mg) / 3;
    for (i, maker) in MAKERS.iter().enumerate() {
        let (x, y) = (m1 + (i as i32 % 4) * (mw + mg), my1 + (i as i32 / 4) * (mh + mg));
        let chosen = p.edit[p.tab].maker == i as u8;
        rounded(x, y, x + mw, y + mh, if chosen { line_gold } else { [0x4f, 0x54, 0x6a] }, 3);
        let e = if chosen { 2 } else { 1 };
        rounded(x + e, y + e, x + mw - e, y + mh - e, if chosen { [0x50, 0x48, 0x3b] } else { [0x26, 0x2a, 0x40] }, 2);
        let ink = if chosen { WHITE } else { [0xdc, 0xe0, 0xe8] };
        if i == 0 || !sponsor::draw_logo_ink(maker, (x + mw / 8, y + mh / 6, x + mw - mw / 8, y + mh - mh / 6), ink) {
            let font = fit_font(&[f2, f1], maker.as_bytes(), mw - 6);
            text_at(x + mw / 2, y, y + mh, font, if chosen { GOLD } else { WHITE }, &clip_text(font, maker.as_bytes(), mw - 6), 1);
        }
        hit((x, y, x + mw, y + mh), MAKER, i as u8 as usize);
    }
}

/// The kit on the shirt, `size` square at (x, y), faded to `fade` (0..255).
unsafe fn draw(k: &Dressed, x: i32, y: i32, size: i32, fade: u32) {
    if size < 4 {
        return;
    }
    if size > N {
        return blend_shape(x, y, size, size, |col, row| {
            let (u, v) = (col / size as f32, row / size as f32);
            let (fx, fy) = (u * N as f32 - 0.5, v * N as f32 - 0.5);
            let (x0, y0) = (fx.floor() as i32, fy.floor() as i32);
            let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
            // (each of the four template pixels coloured by its own class, then mixed: cuffs and
            // collar without steps)
            let (mut alpha, mut acc) = (0.0f32, [0.0f32; 3]);
            let xx = u - 0.5;
            // folds: two long soft diagonals and a crease under each arm; the sides darker
            let fold = (((xx * 9.0 + v * 5.0) * 1.7).sin() * ((v * 4.0 - xx * 3.0) * 1.3).cos()) * 0.06;
            let side = ((xx.abs() - 0.17) / 0.1).clamp(0.0, 1.0) * 0.16;
            let pit = (1.0 - ((v - 0.3).abs() / 0.08).min(1.0)) * ((xx.abs() - 0.2) / 0.07).clamp(0.0, 1.0) * 0.12;
            for (dx, dy, wgt) in [(0, 0, (1.0 - tx) * (1.0 - ty)), (1, 0, tx * (1.0 - ty)), (0, 1, (1.0 - tx) * ty), (1, 1, tx * ty)] {
                let (sx, sy) = ((x0 + dx).clamp(0, N - 1), (y0 + dy).clamp(0, N - 1));
                let p = &KIT[((sy * N + sx) * 3) as usize..][..3];
                if p[1] == 0 || p[2] == 0 {
                    continue;
                }
                let a = p[1] as f32 * wgt;
                let light = p[0] as f32 * if p[2] == 1 { 1.0 + fold - side - pit } else { 1.0 };
                let base = cloth(k.design, k.c, u, v, p[2]);
                for i in 0..3 {
                    acc[i] += ((base[i] as f32).max(30.0) * light / 205.0).min(255.0) * a;
                }
                alpha += a;
            }
            if alpha < 1.0 {
                return ([0; 3], 0);
            }
            (acc.map(|v| (v / alpha) as u8), (alpha.min(255.0) as u32) * fade / 255)
        });
    }
    // (samples a side: enough that a small shirt's pattern is averaged, not aliased)
    let ss = (N / size).clamp(2, 4);
    blend_shape(x, y, size, size, |col, row| {
        let (mut acc, mut a, step) = ([0u32; 3], 0u32, cm0102_base::hd::step());
        for sy in 0..ss {
            for sx in 0..ss {
                let u = (col + ((sx as f32 + 0.5) / ss as f32 - 0.5) * step) / size as f32;
                let v = (row + ((sy as f32 + 0.5) / ss as f32 - 0.5) * step) / size as f32;
                let (tx, ty) = (((u * N as f32) as i32).min(N - 1), ((v * N as f32) as i32).min(N - 1));
                let p = &KIT[((ty * N + tx) * 3) as usize..][..3];
                if p[1] == 0 || p[2] == 0 {
                    continue;
                }
                let base = cloth(k.design, k.c, u, v, p[2]);
                let light = p[0] as u32;
                for i in 0..3 {
                    acc[i] += ((base[i] as u32).max(30) * light / 205).min(255) * p[1] as u32;
                }
                a += p[1] as u32;
            }
        }
        if a == 0 {
            return ([0; 3], 0);
        }
        (acc.map(|v| (v / a) as u8), a / (ss * ss) as u32 * fade / 255)
    });
}

/// A shirt for a player's marker (the tactics pitch, the team report): the kit, or the keeper's.
pub(crate) unsafe fn draw_marker(k: &Dressed, keeper_shirt: bool, x1: i32, y1: i32, x2: i32, y2: i32) {
    let size = (y2 - y1) * 5 / 4;
    let k = if keeper_shirt { keeper(k) } else { *k };
    let (x, y) = ((x1 + x2 - size) / 2, (y1 + y2 - size) / 2);
    draw(&k, x, y, size, 255);
    if let Some(c) = number_patch(&k) {
        let (w, h) = (size * 40 / 100, size * 36 / 100);
        rounded(x + (size - w) / 2, y + (size - h) / 2, x + (size + w) / 2, y + (size + h) / 2, c, size / 16);
    }
}

unsafe fn panel((x1, y1, x2, y2): (i32, i32, i32, i32), head: i32, band: [u8; 3], r: i32) {
    rounded(x1, y1, x2, y2, [0x4f, 0x54, 0x6a], r);
    rounded(x1 + 1, y1 + 1, x2 - 1, y2 - 1, [0x21, 0x24, 0x37], r - 1);
    rounded(x1 + 1, y1 + 1, x2 - 1, head, band, r - 1);
    fill(x1 + 1, head - r, x2 - 1, head, band);
}

/// Texts in their colours one after the other: from `x` (align 0), round it (1) or up to it (2).
/// The game's text drops spaces at the ends and has no "|": spaces are counted here, a part "|"
/// is a thin line with air round it.
unsafe fn segments(x: i32, y1: i32, y2: i32, font: u32, parts: &[(&[u8], [u8; 3])], align: i32) {
    let sp = space(font);
    let width = |t: &[u8]| if t == b"|" { sp * 5 } else { text_width(font, t.trim_ascii()) + (t.len() - t.trim_ascii().len()) as i32 * sp };
    let w: i32 = parts.iter().map(|p| width(p.0)).sum();
    let mut x = match align {
        1 => x - w / 2,
        2 => x - w,
        _ => x,
    };
    for (t, c) in parts {
        if *t == b"|" {
            bar(x + sp * 5 / 2, y1, y2, *c);
        } else {
            let lead = (t.len() - t.trim_ascii_start().len()) as i32;
            text_at(x + lead * sp, y1, y2, font, *c, t.trim_ascii(), 0);
        }
        x += width(t);
    }
}

/// A space's width in `font`.
unsafe fn space(font: u32) -> i32 {
    (text_width(font, b"a a") - text_width(font, b"aa")).max(2)
}

/// A divider "|": a 1 px line at x, 45 % of y1..y2 high.
unsafe fn bar(x: i32, y1: i32, y2: i32, c: [u8; 3]) {
    let h = (y2 - y1) * 45 / 100;
    fill(x, (y1 + y2 - h) / 2, x + 1, (y1 + y2 + h) / 2, c);
}

/// A drawn design's name (`Dressed`: 0 plain, 24 the real kits' broad central band).
fn design_name(d: u8) -> &'static str {
    match d {
        0 => "Plain",
        24 => "Central Band",
        d => DESIGNS.get(d as usize).copied().unwrap_or("Plain"),
    }
}

/// The nearest named colour (a Club Default colour told by name).
fn colour_name(c: [u8; 3]) -> &'static str {
    COLOURS[1..].iter().min_by(|a, b| redmean(a.1, c).total_cmp(&redmean(b.1, c))).map_or("", |n| n.0)
}

/// The note strip's warning sign: a gold triangle `s` wide with a dark "!", from x, round cy.
unsafe fn warning(x: i32, cy: i32, s: i32) {
    let h = s * 88 / 100;
    blend_shape(x, cy - h / 2, s, h, |cf, rf| {
        let half = rf / h as f32 * s as f32 / 2.0;
        let d = (cf - s as f32 / 2.0).abs();
        let a = (cm0102_base::hd::rim(half - d + 0.5).clamp(0.0, 1.0) * 255.0) as u32;
        let v = rf / h as f32;
        let mark = d < s as f32 / 13.0 + 0.5 && ((0.36..0.68).contains(&v) || (0.76..0.88).contains(&v));
        (if mark { [0x2a, 0x43, 0x62] } else { GOLD }, a)
    });
}

/// Black on a light colour, white on a dark one.
fn contrast(c: [u8; 3]) -> [u8; 3] {
    if c[0] as u32 * 3 + c[1] as u32 * 6 + c[2] as u32 > 1400 { [0x1a, 0x1a, 0x1c] } else { [0xf4, 0xf6, 0xf8] }
}

/// The crest and the maker on the shirt `big` square at (bx, by), the club sponsor across the chest.
unsafe fn chest(d: &Dressed, name: &[u8], sponsor: &str, bx: i32, by: i32, big: i32) {
    let cs = big * 11 / 100;
    let ink = number_colour(d);
    draw_crest(name, bx + big * 58 / 100, by + big * 24 / 100, cs);
    if d.maker != 0 {
        let r = (bx + big * 28 / 100, by + big * 23 / 100, bx + big * 44 / 100, by + big * 37 / 100);
        if !sponsor::draw_ink_cut(MAKERS[d.maker as usize], r, ink, 50) {
            let small = if big > 260 { 2 } else { 1 };
            text_at(r.0, r.1, r.3, small, ink, MAKERS[d.maker as usize].as_bytes(), 0);
        }
    }
    if !sponsor.is_empty() {
        let r = (bx + big * 31 / 100, by + big * 39 / 100, bx + big * 69 / 100, by + big * 50 / 100);
        let busy = share(d.design) >= 0.18 && redmean(d.c[0], d.c[1]) > 150.0;
        let on_shirt = |n: &str| {
            if !busy {
                return sponsor::draw_ink_cut(n, r, ink, 25);
            }
            let o = (big / 220).max(1);
            for (dx, dy) in [(-o, 0), (o, 0), (0, -o), (0, o)] {
                sponsor::draw_ink_cut(n, (r.0 + dx, r.1 + dy, r.2 + dx, r.3 + dy), [0x14, 0x16, 0x1a], 25);
            }
            sponsor::draw_ink_cut(n, r, [0xf8; 3], 25)
        };
        if !on_shirt(sponsor) {
            let t = to_latin1(&sponsor.to_uppercase());
            let font = fit_font(&[3, 2, 1], &t, big * 40 / 100);
            text_at(bx + big / 2, by + big * 39 / 100, by + big * 50 / 100, font, ink, &t, 1);
        }
    }
}

unsafe fn kit_group(d: &Dressed, name: &[u8], sponsor: &str, x: i32, y: i32, h: i32) {
    draw(d, x, y, h, 255);
    chest(d, name, sponsor, x, y, h);
    let (a, b) = (d.c[0], d.c[1]);
    let (s, ss) = (h * 49 / 100, h * 53 / 100);
    let px = x + h;
    let (kx, ky) = (px + (s - ss) / 2, y + s * 103 / 100);
    piece(SHORTS, [a, a, b, b], px, y, s);
    piece(SOCKS, [b, b, a, a], kx, ky, ss);
    let cs = s * 15 / 100;
    draw_crest(name, px + s * 22 / 100, y + s * 62 / 100, cs);
    if d.maker != 0 {
        let maker = MAKERS[d.maker as usize];
        sponsor::draw_ink_cut(maker, (px + s * 57 / 100, y + s * 57 / 100, px + s * 83 / 100, y + s * 81 / 100), contrast(a), 50);
        for u in [37, 63] {
            sponsor::draw_ink_cut(maker, (kx + ss * (u - 10) / 100, ky + ss * 25 / 100, kx + ss * (u + 10) / 100, ky + ss * 39 / 100), contrast(b), 50);
        }
    }
}

/// A template (`kit_template.py`) `size` square at (x, y), each class in its colour, read smoothly
/// between its pixels with the template's light.
unsafe fn piece(tpl: &[u8], c: [[u8; 3]; 4], x: i32, y: i32, size: i32) {
    if size < 4 {
        return;
    }
    blend_shape(x, y, size, size, |col, row| {
        let (fx, fy) = (col / size as f32 * N as f32 - 0.5, row / size as f32 * N as f32 - 0.5);
        let (x0, y0) = (fx.floor() as i32, fy.floor() as i32);
        let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
        let (mut alpha, mut acc) = (0.0f32, [0.0f32; 3]);
        for (dx, dy, wgt) in [(0, 0, (1.0 - tx) * (1.0 - ty)), (1, 0, tx * (1.0 - ty)), (0, 1, (1.0 - tx) * ty), (1, 1, tx * ty)] {
            let (qx, qy) = ((x0 + dx).clamp(0, N - 1), (y0 + dy).clamp(0, N - 1));
            let p = &tpl[((qy * N + qx) * 3) as usize..][..3];
            if p[1] == 0 || p[2] == 0 {
                continue;
            }
            let a = p[1] as f32 * wgt;
            let base = c[p[2] as usize];
            for i in 0..3 {
                acc[i] += ((base[i] as f32).max(30.0) * p[0] as f32 / 205.0).min(255.0) * a;
            }
            alpha += a;
        }
        if alpha < 1.0 {
            return ([0; 3], 0);
        }
        (acc.map(|v| (v / alpha) as u8), alpha.min(255.0) as u32)
    });
}
