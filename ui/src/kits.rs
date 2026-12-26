//! Kits (switch `kits`, user 2026-12-15, after the idea of Azmaster87's Kit Designer patch; no
//! code or art of his): a club's home and away kits drawn on one shirt (`kit.bin`, from a Gemini
//! picture by `kit_template.py`) in a design, two colours and a manufacturer. The human's club
//! designs its own in the Kit Designer (squad screen's Assistant menu, "Kit designer"): 20 colours
//! and Club Default, 24 designs on two pages, 12 manufacturers, Apply; once applied a kit can be
//! changed again from the next 1 June ("Wait until 1 June to change your kit.", as his), and on
//! the day it was applied. Every other club wears its own colours (club +0x83, three pairs of
//! foreground and background). The tactics pitch dresses the eleven in the kit the club wears in
//! its next match: away from home its home kit unless it clashes with the home side's, then the
//! away kit, then the third. Kept per game in `cmui_kits_<game>.txt`, on this machine only.

use crate::*;

const KIT: &[u8; 256 * 256 * 3] = include_bytes!("kit.bin");
const SHORTS: &[u8; 256 * 256 * 3] = include_bytes!("shorts.bin");
const SOCKS: &[u8; 256 * 256 * 3] = include_bytes!("socks.bin");
const N: i32 = 256;
const TODAY: usize = 0xae2c90; // i16 day of the year (0-based), i16 year

/// The colours to choose from (index 0: the club's own).
/// (Red came last, 2026-12-16, so saved kits keep their indexes; the chips show it beside Claret: CHIP_ORDER)
pub const COLOURS: [(&str, [u8; 3]); 22] = [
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

pub const DESIGNS: [&str; 24] = [
    "Club Default", "Trim", "Stripes", "Hoops", "Sash", "Halves", "Quarters", "Chevron", "Chest Band", "Pinstripes",
    "Contrast Sleeves", "Central Stripe", "Thin Vertical Stripes", "Wide Vertical Stripes", "Asymmetrical Stripes",
    "Thin Hoops", "Wide Hoops", "Double Central Stripe", "Offset Stripe", "Double Sash", "Faded Stripes",
    "Gradient Fade", "Geometric Pattern", "Subtle Tonal Pattern",
];

/// A design's name in `w`: whole, else the leading words as initials ("C. Sleeves"; 800x600 cut
/// "Contrast S", 2026-12-15).
unsafe fn short_name(font: u32, name: &str, w: i32) -> Vec<u8> {
    let whole = name.as_bytes().to_vec();
    if text_width(font, &whole) <= w {
        return whole;
    }
    let words: Vec<&str> = name.split(' ').collect();
    let last = words.len() - 1;
    words.iter().enumerate().map(|(i, s)| if i < last { format!("{}.", &s[..1]) } else { s.to_string() }).collect::<Vec<_>>().join(" ").into_bytes()
}

pub const MAKERS: [&str; 12] = ["None", "Nikkie", "Adodis", "Panther", "Umbra", "New Balanse", "Kappo", "Macroni", "Castor", "Hommel", "Jomo", "Reebak"];

/// A kit as chosen: design, primary and secondary colour (indexes into `COLOURS`), maker.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Kit {
    pub design: u8,
    pub colours: [u8; 2],
    pub maker: u8,
}

/// A kit with its colours: what is drawn.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Dressed {
    pub design: u8,
    pub c: [[u8; 3]; 2],
    pub maker: u8,
}

/// The club's own kit: design 0 (Club Default) and the club's colours. (As drawn, a `Dressed`
/// design 0 is plain, 24 the broad central band of the real-kits table.)
const DEFAULT: Kit = Kit { design: 0, colours: [0, 0], maker: 0 };

/// The real kits (user 2026-12-15: "alle huidige teams zo realistisch mogelijk"): `kits_real.txt`,
/// lines of club name (as the database spells it), home and away kit as `design,RRGGBB,RRGGBB`.
const REAL_TABLE: &str = include_str!("kits_real.txt");
static mut REAL: Option<Vec<(Vec<u8>, [Option<Dressed>; 2])>> = None;

fn parse_kit(s: &str) -> Option<Dressed> {
    let f: Vec<&str> = s.trim().split(',').collect();
    let hex = |t: &str| (t.len() == 6).then(|| u32::from_str_radix(t, 16).ok()).flatten().map(|v| [(v >> 16) as u8, (v >> 8) as u8, v as u8]);
    (f.len() == 3).then_some(())?;
    Some(Dressed { design: f[0].parse::<u8>().ok().filter(|&d| d <= 24)?, c: [hex(f[1])?, hex(f[2])?], maker: 0 })
}

fn parse_real(text: &str) -> Vec<(Vec<u8>, [Option<Dressed>; 2])> {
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
#[allow(static_mut_refs)]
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

static mut FILE: String = String::new();
static mut SAVED: Vec<(usize, Saved)> = Vec::new();

/// The kits of this game from its file (read again when the game changes).
#[allow(static_mut_refs)]
unsafe fn load() {
    let Some(game) = challenge::game_number() else { return };
    let file = crate::tidy::path("cmui_kits", game, "txt");
    if file == FILE {
        return;
    }
    SAVED.clear();
    for l in std::fs::read_to_string(&file).unwrap_or_default().lines() {
        let f: Vec<i32> = l.split(['\t', ',']).filter_map(|x| x.parse().ok()).collect();
        if f.len() == 12 && f[0] >= 0 {
            let kit = |o: usize| Kit { design: (f[o] as u8).min(23), colours: [(f[o + 1] as u8).min(21), (f[o + 2] as u8).min(21)], maker: (f[o + 3] as u8).min(11) };
            SAVED.push((f[0] as usize, Saved { kits: [kit(1), kit(5)], season: f[9], day: (f[10], f[11]) }));
        }
    }
    FILE = file;
}

#[allow(static_mut_refs)]
unsafe fn save() {
    let k = |k: &Kit| format!("{},{},{},{}", k.design, k.colours[0], k.colours[1], k.maker);
    let out: String = SAVED.iter().map(|(c, s)| format!("{c}\t{}\t{}\t{}\t{},{}\n", k(&s.kits[0]), k(&s.kits[1]), s.season, s.day.0, s.day.1)).collect();
    let _ = std::fs::write(&FILE, out);
}

unsafe fn club_index(club: usize) -> Option<usize> {
    let base = rd::<usize>(CLUB_TABLE);
    (club >= base && readable(club, CLUB_SIZE)).then(|| (club - base) / CLUB_SIZE)
}

#[allow(static_mut_refs)]
unsafe fn saved(club: usize) -> Option<Saved> {
    // (a client: the host keeps the kits; `load` asks the game for the managers' names and careers,
    // game code that crashed a client on Kits and tactics, user 2026-12-18)
    if remote::CLIENT {
        return state(club)?.saved;
    }
    load();
    let k = club_index(club)?;
    SAVED.iter().find(|s| s.0 == k).map(|s| s.1)
}

/// A club's kits as a network client has them from the host (key `z`): a human's club, the
/// applied kits, this season's sponsor.
struct State {
    human: bool,
    saved: Option<Saved>,
    sponsor: Option<String>,
}

fn kit_word(k: &Kit) -> u32 {
    u32::from_le_bytes([k.design, k.colours[0], k.colours[1], k.maker])
}

fn word_kit(w: u32) -> Kit {
    let b = w.to_le_bytes();
    Kit { design: b[0].min(23), colours: [b[1].min(21), b[2].min(21)], maker: b[3].min(11) }
}

/// The host's answer to a client's `z` (club, mode, two kits): mode 1 applies the kits first, to
/// the client's own club only. Human flag, 1 and the saved record (else 0 and zeros), sponsor.
pub(crate) unsafe fn remote(club: usize, mode: usize, kits: [u32; 2], own: bool) -> Option<Vec<u8>> {
    if !prefetch::valid_club(club) {
        return None;
    }
    if mode == 1 && own {
        let r = store(club, [word_kit(kits[0]), word_kit(kits[1])]);
        log(&format!("kits: a client's kits for {club:#x}: {r:?}"));
    }
    let mut out = vec![sponsor::human_clubs().contains(&club) as u8];
    match saved(club) {
        Some(s) => {
            out.push(1);
            for v in [kit_word(&s.kits[0]), kit_word(&s.kits[1]), s.season as u32, s.day.0 as u32, s.day.1 as u32] {
                out.extend(v.to_le_bytes());
            }
        }
        None => out.extend([0u8; 21]),
    }
    out.extend(to_latin1(&sponsor::current(club).unwrap_or_default()));
    Some(out)
}

fn decode_state(v: &[u8]) -> Option<State> {
    (v.len() >= 22).then_some(())?;
    let w = |at: usize| u32::from_le_bytes(v[at..at + 4].try_into().unwrap());
    let saved = (v[1] == 1).then(|| Saved { kits: [word_kit(w(2)), word_kit(w(6))], season: w(10) as i32, day: (w(14) as i32, w(18) as i32) });
    let s: String = v[22..].iter().map(|&c| c as char).collect();
    Some(State { human: v[0] == 1, saved, sponsor: (!s.is_empty()).then_some(s) })
}

#[cfg(test)]
#[test]
fn client_state_reads() {
    let k = Kit { design: 7, colours: [3, 21], maker: 11 };
    assert_eq!(word_kit(kit_word(&k)), k);
    let mut v = vec![1u8, 1];
    for x in [kit_word(&k), kit_word(&DEFAULT), 2026, 151, 2027] {
        v.extend((x as u32).to_le_bytes());
    }
    v.extend(b"Brentjens");
    let s = decode_state(&v).unwrap();
    assert!(s.human && s.saved.unwrap().kits[0] == k && s.saved.unwrap().day == (151, 2027) && s.sponsor.as_deref() == Some("Brentjens"));
    let mut none = vec![0u8; 22];
    none[0] = 0;
    assert!(decode_state(&none).unwrap().saved.is_none() && decode_state(&none).unwrap().sponsor.is_none());
}

unsafe fn state(club: usize) -> Option<State> {
    decode_state(&ask_host(&key(b'z', &[club as u32, 0, 0, 0]))?)
}

/// A club's sponsor on a client (`sponsor::current`: the host's).
pub(crate) unsafe fn client_sponsor(club: usize) -> Option<String> {
    state(club)?.sponsor
}

/// A human manager's club (a client asks the host: its human list is game code).
pub(crate) unsafe fn is_human(club: usize) -> bool {
    if remote::CLIENT { state(club).is_some_and(|s| s.human) } else { sponsor::human_clubs().contains(&club) }
}

/// The kit season of a date: the year of the last 1 June.
fn kit_season(day: i32, year: i32) -> i32 {
    if diary::month_of(day, year) >= 6 { year } else { year - 1 }
}

unsafe fn today() -> (i32, i32) {
    (rd::<i16>(TODAY) as i32, rd::<i16>(TODAY + 2) as i32)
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

/// The first team of a reserve side ("Jong Ajax", "Barcelona B", "Bayern München II", "X U23"),
/// as the game pairs them (user 2026-12-16: a Jong team wears its first team's kit and has no
/// sponsor of its own); else by name: the club named so, else the shortest one with that name as
/// a word ("Jong Utrecht": FC Utrecht).
// ponytail: cached per club record + name
pub(crate) const LINKED_CLUB: usize = 0x540a50;
#[allow(static_mut_refs)]
pub(crate) unsafe fn first_team(club: usize) -> Option<usize> {
    // (a network client: `club` is the host's address, and 0x540a50 run here read the client's own
    // memory there and crashed the client on Kits and tactics, user 2026-12-18: the host answers)
    if remote::CLIENT {
        return ask_host(&key(b'j', &[club as u32])).and_then(|v| word(&v)).filter(|&f| f != 0);
    }
    // (by record and name: another save loaded may put another club at the same record)
    static mut SEEN: Vec<(usize, String, Option<usize>)> = Vec::new();
    let name = latin1(&game_text(club + 4, 51)).into_owned();
    if let Some(s) = SEEN.iter().find(|s| s.0 == club && s.1 == name) {
        return s.2;
    }
    // the game's own pair first (club_get_linked_b_team 0x540a50, cdecl(club, *senior, in_league):
    // the other club, *senior 1 when this one is the first team; the user 2026-12-16: "het spel
    // weet wel welke teams gekoppeld zijn")
    let mut senior = 1i32;
    let other = game::<extern "C" fn(usize, *mut i32, i32) -> usize>(LINKED_CLUB)(club, &mut senior, 0);
    let linked = (other != 0 && readable(other, CLUB_SIZE)).then_some((other, senior));
    let found = if let Some((other, senior)) = linked {
        (senior == 0).then_some(other)
    } else {
        // (by name when the game pairs none)
        reserve_core(&name).and_then(|core| {
        let (base, count) = (rd::<usize>(CLUB_TABLE), rd::<i32>(0xae235c).max(0) as usize);
        let names: Vec<(usize, String)> = (0..count).map(|k| base + k * CLUB_SIZE).filter(|&c| c != club).map(|c| (c, latin1(&game_text(c + 4, 51)).into_owned())).collect();
        let word = |n: &str| n.ends_with(&format!(" {core}")) || n.starts_with(&format!("{core} ")) || n.contains(&format!(" {core} "));
        names.iter().find(|n| n.1 == core).or_else(|| names.iter().filter(|n| reserve_core(&n.1).is_none() && word(&n.1)).min_by_key(|n| n.1.len())).map(|n| n.0)
        })
    };
    SEEN.push((club, name, found));
    found
}

/// Switch 48 `no_b_signings`: the pair check in `Shortlist_Manager::assess_club_squad` 0x83cb40
/// (call 0x540a50 at 0x83cc04, cdecl(club, *senior, 1)). The game leaves the B side of a pair out
/// of the AI shortlist; a reserve side the game pairs none with (or whose pair flag +0x244 is
/// unset: NickDLL's sides, user 2026-12-20 "het 2e team de hele tijd gevuld ... Alleen de youth
/// intake") is answered as a B side too, so it signs nobody and fills only from the intake.
pub unsafe extern "C" fn shortlist_link(club: usize, senior: *mut i32, flag: i32) -> usize {
    let other = game::<extern "C" fn(usize, *mut i32, i32) -> usize>(LINKED_CLUB)(club, senior, flag);
    if other != 0 {
        return other;
    }
    match first_team(club) {
        Some(first) if !senior.is_null() => {
            *senior = 0;
            // (once per club, to see it work: night 19)
            static mut LOGGED: Vec<usize> = Vec::new();
            #[allow(static_mut_refs)]
            if !LOGGED.contains(&club) {
                LOGGED.push(club);
                crate::log(&format!("no B signings: {} left out of the AI shortlist (first team {})", latin1(&game_text(club + 4, 51)), latin1(&game_text(first + 4, 51))));
            }
            first
        }
        _ => 0,
    }
}

/// A reserve side's first-team name ("Jong PSV": "PSV"), None: not a reserve side.
fn reserve_core(name: &str) -> Option<String> {
    if let Some(r) = name.strip_prefix("Jong ") {
        return Some(r.trim().to_string());
    }
    [" B", " II", " 2", " Reserves", " U21", " U23", " U19", " U18", " U17", " Amateure", " Castilla", " Atlètic"].iter().find_map(|s| name.strip_suffix(s)).map(|r| r.trim().to_string()).filter(|r| !r.is_empty())
}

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
    let own = club_default(club, k);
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
pub fn clash(a: &Dressed, b: &Dressed) -> bool {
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

/// The club's own home and away colours in its record set to the kits chosen (user 2026-12-16, as
/// Azmaster's Kit Designer did): the game's headers and club screens follow, and the save keeps
/// them. The body colour is the record's background, the trim its foreground (`club_pair`).
/// ponytail: Club Default leaves the record as it is (the old colours are not kept), so going back
/// means picking them by hand; keep the originals in `cmui_kits_*.txt` if that is ever missed.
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
pub unsafe fn for_match(club: usize, home: usize) -> Dressed {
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

/// The kit the club on the tactics screen wears in the match it shows (the next one, or the live
/// one): None when the switch is off.
pub unsafe fn worn(club: usize) -> Option<Dressed> {
    if !on(KITS) || club == 0 || !readable(club, CLUB_SIZE) {
        return None;
    }
    let ts = screen_param(0);
    let fixture = if mapped(ts, 0xde5) { assistant::next_fixture(Some(ts), club) } else { 0 };
    let home = if fixture != 0 { rd::<usize>(fixture + 0x1c) } else { 0 };
    // ponytail: one kit kept per (club, home side, day): eleven shirts a frame read no file
    let key = (club, home, today());
    if let Some((_, d)) = WORN.filter(|w| w.0 == key) {
        return Some(d);
    }
    let d = for_match(club, home);
    // (a client: not kept, the host's kits may come a moment later)
    if !remote::CLIENT {
        WORN = Some((key, d));
    }
    Some(d)
}

static mut WORN: Option<((usize, usize, (i32, i32)), Dressed)> = None;

/// The keeper's kit against the outfield kit: green, orange when that is green-ish; white trim.
pub fn keeper(k: &Dressed) -> Dressed {
    let [r, g, b] = look(k);
    let c = if g as i32 > r as i32 + 30 && g as i32 > b as i32 + 30 { [0xe8, 0x8a, 0x20] } else { [0x2a, 0x9a, 0x3a] };
    Dressed { design: 1, c: [c, [0xf4; 3]], maker: k.maker }
}

/// The shirt numbers' colour on the kit: its secondary colour when that stands out on the whole
/// chest, else white or black, whichever stands out more (on Ajax's red band over white: black,
/// not white on the white beside the band, user 2026-12-15).
pub fn number_colour(k: &Dressed) -> [u8; 3] {
    let lum = |c: [u8; 3]| c[0] as i32 * 3 + c[1] as i32 * 6 + c[2] as i32;
    let chest: Vec<i32> = [0.36, 0.43, 0.5, 0.57, 0.64].iter().map(|&u| lum(cloth(k.design, k.c, u, 0.45, 1))).collect();
    let stands_out = |c: [u8; 3]| chest.iter().map(|l| (lum(c) - l).abs()).min().unwrap_or(0);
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

/// The kit on the shirt, `size` square at (x, y), faded to `fade` (0..255).
pub unsafe fn draw(k: &Dressed, x: i32, y: i32, size: i32, fade: u32) {
    if size < 4 {
        return;
    }
    // (larger than the 128 template, the Kit Designer's big shirt: the template read smoothly
    // between its pixels, and soft folds and side shading over the body, user 2026-12-15: the
    // blocky shirt looked amateurish)
    if size > N {
        return blend(x, y, size, size, |col, row| {
            let (u, v) = ((col as f32 + 0.5) / size as f32, (row as f32 + 0.5) / size as f32);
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
                return (0, 0);
            }
            (rgb565(acc.map(|v| (v / alpha) as u8)), (alpha.min(255.0) as u32) * fade / 255)
        });
    }
    // (samples a side: enough that a small shirt's pattern is averaged, not aliased)
    let ss = (N / size).clamp(2, 4);
    blend(x, y, size, size, |col, row| {
        let (mut acc, mut a) = ([0u32; 3], 0u32);
        for sy in 0..ss {
            for sx in 0..ss {
                let u = (col as f32 + (sx as f32 + 0.5) / ss as f32) / size as f32;
                let v = (row as f32 + (sy as f32 + 0.5) / ss as f32) / size as f32;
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
            return (0, 0);
        }
        (rgb565(acc.map(|v| (v / a) as u8)), a / (ss * ss) as u32 * fade / 255)
    });
}

/// A shirt for a player's marker (the tactics pitch, the team report): the kit, or the keeper's.
pub unsafe fn draw_marker(k: &Dressed, keeper_shirt: bool, x1: i32, y1: i32, x2: i32, y2: i32) {
    let size = (y2 - y1) * 5 / 4;
    let k = if keeper_shirt { keeper(k) } else { *k };
    draw(&k, (x1 + x2 - size) / 2, (y1 + y2 - size) / 2, size, 255);
}

// ---- the Kit Designer ----

static mut OPEN: bool = false;
static mut CLUB: usize = 0;
static mut TAB: usize = 0; // 0 home, 1 away
static mut EDIT: [Kit; 2] = [DEFAULT; 2];
static mut PAGE: usize = 0; // designs 1-12, 13-24
static mut MESSAGE: Vec<u8> = Vec::new();
static mut SPOTS: Vec<((i32, i32, i32, i32), Spot)> = Vec::new();

#[derive(Clone, Copy)]
enum Spot {
    Back,
    Tab(usize),
    Primary(u8),
    Secondary(u8),
    Design(u8),
    Page(usize),
    Maker(u8),
    Apply,
}

/// The Kit Designer is up.
pub(crate) fn page_open() -> bool {
    unsafe { OPEN }
}

/// Opens the Kit Designer for the human's club.
#[allow(static_mut_refs)]
pub unsafe fn open(club: usize) {
    (OPEN, CLUB, TAB, PAGE, VIEW) = (true, club, 0, 0, false);
    EDIT = saved(club).map_or([DEFAULT; 2], |s| s.kits);
    // (one maker for both kits, user 2026-12-16; a save from before keeps the home kit's, else the away's)
    let maker = if EDIT[0].maker != 0 { EDIT[0].maker } else { EDIT[1].maker };
    (EDIT[0].maker, EDIT[1].maker) = (maker, maker);
    MESSAGE = locked_until(club).map(|y| format!("Applied this season: the kit can be changed again from 1 June {y}.").into_bytes()).unwrap_or_default();
}

/// Another club's kits to look at (General Info's Kits button, user 2026-12-16): its two kits,
/// sponsor and maker, nothing to change. A computer club wears its own maker (`ai_maker`).
#[allow(static_mut_refs)]
pub unsafe fn open_view(club: usize, human: bool) {
    open(club);
    VIEW = true;
    MESSAGE.clear();
    if EDIT[0].maker == 0 && !human {
        let m = ai_maker(club);
        (EDIT[0].maker, EDIT[1].maker) = (m, m);
    }
}

/// The maker a club wears this kit season (an index into `MAKERS`): its applied kits', else a
/// computer club's own pick, else none (a human club that chose none).
pub unsafe fn maker_of(club: usize) -> u8 {
    match saved(club) {
        Some(s) if s.kits[0].maker != 0 => s.kits[0].maker,
        _ if is_human(club) => 0,
        _ => ai_maker(club),
    }
}

/// The page only shows another club's kits (`open_view`).
static mut VIEW: bool = false;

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
#[allow(static_mut_refs)]
unsafe fn store(club: usize, kits: [Kit; 2]) -> Result<(), String> {
    if let Some(y) = locked_until(club) {
        return Err(format!("Wait until 1 June to change your kit (1 June {y})."));
    }
    let (Some(k), false) = (club_index(club), FILE.is_empty()) else {
        return Err("Could not save".into());
    };
    let (day, year) = today();
    SAVED.retain(|s| s.0 != k);
    SAVED.push((k, Saved { kits, season: kit_season(day, year), day: (day, year) }));
    save();
    set_club_colours(club, kits);
    WORN = None;
    Ok(())
}

#[allow(static_mut_refs)]
unsafe fn apply() {
    // (a client: the host keeps and applies them, its own club only; CLUB is the host's address)
    if remote::CLIENT {
        if let Some(y) = locked_until(CLUB) {
            MESSAGE = format!("Wait until 1 June to change your kit (1 June {y}).").into_bytes();
            return;
        }
        let k = key(b'z', &[CLUB as u32, 1, kit_word(&EDIT[0]), kit_word(&EDIT[1])]);
        remote::forget(&k);
        let _ = ask_host(&k);
        remote::forget(&key(b'z', &[CLUB as u32, 0, 0, 0]));
        MESSAGE = b"Saved".to_vec();
        return;
    }
    MESSAGE = match store(CLUB, EDIT) {
        Ok(()) => b"Saved".to_vec(),
        Err(e) => e.into_bytes(),
    };
}

/// The Kit Designer over the content area (the flip pass), as Nano Banana's mockup 2 the user chose
/// (2026-12-16: "alles van style 2 inclusief broekjes sokken, etc het moet precies zoals die
/// mockup zijn", `ui\private\kitmock\mock2.png`): the header with the league's logo and the crest,
/// a note strip with the lock and the sponsor, Edit Home / Edit Away, the two kits side by side
/// (shirt, shorts, socks), then designs, colours and makers in three panels, Back and Apply. Every
/// measure is the mockup's (1280x800, the content from x 97) scaled to the screen.
#[allow(static_mut_refs)]
pub unsafe fn draw_page() {
    if !OPEN {
        return;
    }
    SPOTS.clear();
    let (sw, sh) = screen();
    let left = bar_end(sw);
    let hx = |px: i32| left + (px - 97) * (sw - left) / 1183;
    let vy = |py: i32| py * sh / 800;
    let (f1, f2, f3, f5, f6) = (0xffff0001u32, 0xffff0002u32, 0xffff0003u32, 0xffff0005u32, 0xffff0006u32);
    let r = (sh / 200).max(3);
    let line_gold = [0xd8, 0xb6, 0x76];
    // the page: the skin's purple, darker at the top
    for y in (0..sh).step_by(2) {
        fill(left, y, sw - 1, y + 1, mix([0x2f, 0x10, 0x40], [0x40, 0x26, 0x52], y as f32 / sh as f32));
    }
    let name = game_text(CLUB + 4, 51);
    // the header: the league's logo, the title over the league's name, the crest
    let (h1, h2) = (vy(13), vy(94));
    fill(hx(113), h1, hx(1262), h2, [0x69, 0x60, 0x73]);
    fill(hx(113) + 1, h1 + 1, hx(1262) - 1, h2 - 1, [0, 0, 0]);
    let logo = (h2 - h1) * 76 / 100;
    let league = rd::<usize>(CLUB + 0x57);
    let league = readable(league, 55).then_some(league);
    if let Some(l) = league {
        let key = latin1(&game_text(l + 4, 51)).into_owned();
        draw_crest(key.as_bytes(), hx(150), (h1 + h2 - logo) / 2, logo);
    }
    draw_crest(&name, hx(1228) - logo, (h1 + h2 - logo) / 2, logo);
    let mid = (hx(113) + hx(1262)) / 2;
    let room = hx(1100) - hx(260);
    // (another club's kits: "Kits 2026/27", nothing designed there)
    let title = if VIEW {
        let (d, y) = today();
        let s = kit_season(d, y);
        [name.as_slice(), format!(" - Kits {s}/{:02}", (s + 1) % 100).as_bytes()].concat()
    } else {
        [name.as_slice(), b" - Kit Designer"].concat()
    };
    text_at(mid, h1 + vy(6), (h1 + h2) / 2 + vy(5), stadium::fit(&[f6, f5, f3], &title, room), WHITE, &title, 1);
    if let Some(l) = league {
        let sub = game_text(l + 4, 51);
        text_at(mid, (h1 + h2) / 2 + vy(3), h2 - vy(5), stadium::fit(&[f3, f2], &sub, room), WHITE, &sub, 1);
    }
    // the note strip: the lock (or what Apply said), the shirt sponsor at the right
    let (n1, n2) = (vy(108), vy(143));
    rounded(hx(130), n1, hx(1245), n2, [0x2a, 0x43, 0x62], r);
    let locked = locked_until(CLUB);
    let year = locked.unwrap_or_else(|| {
        let (d, y) = today();
        kit_season(d, y) + 1
    });
    let mut sponsor_x = hx(1236);
    if on(STADIUM) {
        if let Some(s) = stadium::sponsor_of(CLUB) {
            let s = to_latin1(&s.to_uppercase());
            text_at(sponsor_x, n1, n2, f3, WHITE, &s, 2);
            sponsor_x -= text_width(f3, &s) + 8;
            text_at(sponsor_x, n1, n2, f2, GREY, b"Current Sponsor:", 2);
            sponsor_x -= text_width(f2, b"Current Sponsor:") + 20;
        }
    }
    if VIEW {
        let note = [name.as_slice(), b" wears these kits this season"].concat();
        text_at(hx(141), n1, n2, f2, WHITE, &clip_text(f2, &note, sponsor_x - hx(141)), 0);
    } else {
        let icon = (n2 - n1) * 56 / 100;
        warning(hx(141), (n1 + n2) / 2, icon);
        let note = if MESSAGE.is_empty() { format!("Note: Applying will lock your chosen kit designs until 1 June {year}").into_bytes() } else { MESSAGE.clone() };
        let nx = hx(141) + icon + icon / 2;
        text_at(nx, n1, n2, f2, GOLD, &clip_text(f2, &note, sponsor_x - nx), 0);
    }
    // Edit Home Kit / Edit Away Kit
    let (t1, t2) = (vy(157), vy(189));
    for (k, label) in [b"Edit Home Kit".as_slice(), b"Edit Away Kit"].iter().enumerate().filter(|_| !VIEW) {
        let (x1, x2) = if k == 0 { (hx(536), hx(688)) } else { (hx(689), hx(838)) };
        let chosen = TAB == k;
        if chosen {
            rounded(x1, t1, x2, t2, line_gold, r);
            rounded(x1 + 1, t1 + 1, x2 - 1, t2 - 1, [0x2e, 0x35, 0x45], r - 1);
        } else {
            rounded(x1, t1, x2, t2, [0x33, 0x44, 0x60], r);
        }
        text_at((x1 + x2) / 2, t1, t2, stadium::fit(&[f3, f2, f1], label, x2 - x1 - 8), if chosen { GOLD } else { WHITE }, label, 1);
        SPOTS.push(((x1, t1, x2, t2), Spot::Tab(k)));
    }
    // the two kits side by side, the one being edited marked; a click on the other edits it
    let dressed = [dress(CLUB, 0, EDIT[0]), dress(CLUB, 1, EDIT[1])];
    // (looking at another club's: the kits take the room of the toggle and the three panels)
    let (k1, kh, kc, k2) = if VIEW { (vy(157), vy(189), vy(528), vy(560)) } else { (vy(197), vy(229), vy(466), vy(498)) };
    for k in 0..2 {
        let (x1, x2) = if k == 0 { (hx(130), hx(680)) } else { (hx(696), hx(1245)) };
        panel((x1, k1, x2, k2), kh, [0x38, 0x49, 0x65], r);
        fill(x1 + 1, kc, x2 - 1, kc + 1, [0x45, 0x4d, 0x64]);
        fill(x1 + 1, kc + 1, x2 - 1, k2 - r, [0x22, 0x23, 0x38]);
        let title: &[u8] = if k == 0 { b"HOME KIT" } else { b"AWAY KIT" };
        let (chip, chip_bg, chip_ink): (&[u8], [u8; 3], [u8; 3]) = if TAB == k { (b"EDITING", [0xd8, 0xae, 0x3a], [0x29, 0x1e, 0x00]) } else { (b"VIEWING", [0x33, 0x3e, 0x50], [0xaa, 0xb4, 0xc4]) };
        let (tw, cw) = (text_width(f3, title), if VIEW { -10 } else { text_width(f1, chip) + 14 });
        let tx = (x1 + x2 - tw - 10 - cw) / 2;
        text_at(tx, k1, kh, f3, WHITE, title, 0);
        if !VIEW {
            let (c1, c2) = (k1 + (kh - k1) * 24 / 100, kh - (kh - k1) * 24 / 100);
            rounded(tx + tw + 10, c1, tx + tw + 10 + cw, c2, chip_bg, 2);
            text_at(tx + tw + 10 + cw / 2, c1, c2, f1, chip_ink, chip, 1);
        }
        // shirt, shorts over socks: as wide as the shirt and a half
        let h = ((kc - kh) * 86 / 100).min((x2 - x1) * 88 / 149);
        kit_group(&dressed[k], &name, (x1 + x2 - h * 149 / 100) / 2, kh + (kc - kh - h) / 2, h);
        let kit = EDIT[k];
        // (a Club Default colour by the name nearest the club's own)
        let named = |i: usize| if kit.colours[i] == 0 { colour_name(dressed[k].c[i]) } else { COLOURS[kit.colours[i] as usize].0 };
        // (the pattern worn, Club Default's too: PSV's "Stripes", not "Club Default")
        let what = format!("{} - {} / {}", design_name(dressed[k].design), named(0), named(1)).into_bytes();
        let maker = MAKERS[dressed[k].maker as usize].as_bytes();
        let parts: [(&[u8], [u8; 3]); 5] = [(b"Design: ", GREY), (&what, WHITE), (b"|", GREY), (b"Maker: ", GREY), (maker, WHITE)];
        let all: Vec<u8> = parts.iter().flat_map(|p| p.0.iter().copied()).collect();
        let font = stadium::fit(&[f2, f1], &all, x2 - x1 - 12);
        segments((x1 + x2) / 2, kc + 1, k2, font, &parts, 1);
        if !VIEW {
            SPOTS.push(((x1, k1, x2, k2), Spot::Tab(k)));
        }
    }
    if VIEW {
        // three cards under the kits: the shirt sponsor, both kits' colours, the maker
        let (b1, bh, b2) = (vy(574), vy(606), vy(730));
        let cards = [(hx(130), hx(522), b"SHIRT SPONSOR".as_slice()), (hx(536), hx(967), b"KIT COLOURS"), (hx(982), hx(1245), b"KIT MANUFACTURER")];
        for &(x1, x2, t) in &cards {
            panel((x1, b1, x2, b2), bh, [0x3a, 0x4c, 0x64], r);
            text_at((x1 + x2) / 2, b1, bh, stadium::fit(&[f3, f2, f1], t, x2 - x1 - 10), GOLD, t, 1);
        }
        let (pad, y1, y2) = (vy(10), bh + vy(10), b2 - vy(10));
        // (the sponsor's own logo on a white board, as on an advertising board; its name else)
        let (x1, x2) = (cards[0].0 + pad * 2, cards[0].1 - pad * 2);
        match stadium::sponsor_of(CLUB).filter(|_| on(STADIUM)) {
            Some(s) => {
                rounded(x1, y1, x2, y2, [0xf6, 0xf6, 0xf4], r);
                if !sponsor::draw_logo(&s, (x1 + pad, y1 + pad / 2, x2 - pad, y2 - pad / 2), false) {
                    let t = to_latin1(&s.to_uppercase());
                    text_at((x1 + x2) / 2, y1, y2, stadium::fit(&[f6, f5, f3, f2], &t, x2 - x1 - 2 * pad), [0x1a, 0x1a, 0x1c], &t, 1);
                }
            }
            None => text_at((x1 + x2) / 2, y1, y2, f3, GREY, b"None", 1),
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
                rounded(x, sy, x + sw, sy + sw, dressed[k].c[i], 3);
            }
            let named = |i: usize| if EDIT[k].colours[i] == 0 { colour_name(dressed[k].c[i]) } else { COLOURS[EDIT[k].colours[i] as usize].0 };
            let t = format!("{} / {}", named(0), named(1)).into_bytes();
            let tx = sx + 2 * sw + pad * 2;
            text_at(tx, ry1, ry2, f3, WHITE, &clip_text(f3, &t, x2 - tx), 0);
        }
        // (the maker's whole logo in white, its name under it)
        let (x1, x2) = (cards[2].0 + pad * 2, cards[2].1 - pad * 2);
        let maker = MAKERS[EDIT[0].maker as usize];
        let ny = y2 - (y2 - y1) * 22 / 100;
        if EDIT[0].maker == 0 {
            text_at((x1 + x2) / 2, y1, y2, f3, GREY, b"None", 1);
        } else {
            if !sponsor::draw_logo_ink(maker, (x1, y1, x2, ny - pad / 2), WHITE) {
                text_at((x1 + x2) / 2, y1, ny, f5, WHITE, maker.as_bytes(), 1);
            }
            text_at((x1 + x2) / 2, ny, y2, f2, LIGHT, maker.as_bytes(), 1);
        }
        let (g1, g2) = (vy(744), vy(790));
        rounded(hx(115), g1, hx(1260), g2, [0x28, 0x43, 0x61], r);
        text_at((hx(115) + hx(1260)) / 2, g1, g2, f3, WHITE, b"Back", 1);
        SPOTS.push(((hx(115), g1, hx(1260), g2), Spot::Back));
        return;
    }
    // the three panels: designs, colours, makers
    let (b1, bh, b2) = (vy(514), vy(546), vy(730));
    let side: &[u8] = if TAB == 0 { b"Home" } else { b"Away" };
    for (x1, x2, t) in [(hx(130), hx(522), b"KIT DESIGNS - 24 PATTERNS".as_slice()), (hx(536), hx(967), b"KIT COLOURS"), (hx(982), hx(1245), b"KIT MANUFACTURER")] {
        panel((x1, b1, x2, b2), bh, [0x3a, 0x4c, 0x64], r);
        text_at((x1 + x2) / 2, b1, bh, stadium::fit(&[f3, f2, f1], t, x2 - x1 - 10), GOLD, t, 1);
    }
    // designs: 12 a page, 6 a row, the pager under them
    let (a1, a2) = (hx(140), hx(513));
    let gap = ((a2 - a1) / 34).max(3);
    let tw = (a2 - a1 - 5 * gap) / 6;
    let (ty0, th, gy) = (vy(554), vy(621) - vy(554), vy(7).max(3));
    for i in 0..12usize {
        let design = (PAGE * 12 + i) as u8;
        let (x, y) = (a1 + (i as i32 % 6) * (tw + gap), ty0 + (i as i32 / 6) * (th + gy));
        let chosen = EDIT[TAB].design == design;
        rounded(x, y, x + tw, y + th, if chosen { line_gold } else { [0x4f, 0x54, 0x6a] }, 3);
        let e = if chosen { 2 } else { 1 };
        rounded(x + e, y + e, x + tw - e, y + th - e, if chosen { [0x4b, 0x47, 0x3e] } else { [0x26, 0x2a, 0x40] }, 2);
        let pic = (tw * 82 / 100).min(th * 64 / 100);
        draw(&dress(CLUB, TAB, Kit { design, ..EDIT[TAB] }), x + (tw - pic) / 2, y + th * 4 / 100, pic, 255);
        let label = short_name(f1, DESIGNS[design as usize], tw - 4);
        text_at(x + tw / 2, y + th * 4 / 100 + pic, y + th - 1, f1, WHITE, &clip_text(f1, &label, tw - 4), 1);
        SPOTS.push(((x, y, x + tw, y + th), Spot::Design(design)));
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
    text_at(x, p1, p2, f1, if PAGE == 0 { WHITE } else { GREY }, l1, 0);
    x += text_width(f1, l1);
    SPOTS.push(((start, p1, x, p2), Spot::Page(0)));
    bar(x + sep / 2, p1, p2, GREY);
    x += sep;
    let start = x;
    text_at(x, p1, p2, f1, if PAGE == 1 { WHITE } else { GREY }, l2, 0);
    x += text_width(f1, l2) + 8;
    rounded(x, p1, x + bx, p2, [0x99, 0x8c, 0x58], 3);
    text_at(x + bx / 2, p1, p2, f2, [0x1a, 0x1a, 0x1c], b">", 1);
    SPOTS.push(((start, p1, x + bx, p2), Spot::Page(1)));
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
            let chosen = EDIT[TAB].colours[k] == i as u8;
            if chosen {
                rounded(x - 3, y1 - 3, x + cw + 3, y2 + 3, WHITE, 3);
                rounded(x - 1, y1 - 1, x + cw + 1, y2 + 1, [0x21, 0x24, 0x37], 2);
            }
            if i == 0 {
                // (Club Default: the club's own pair, split on the diagonal)
                let ([a, b], (w_, h_)) = (club_pair(CLUB, TAB).unwrap_or(dressed[TAB].c), (cw, y2 - y1));
                fill(x, y1, x + cw, y2, a);
                blend(x, y1, w_, h_, |col, row| if col * h_ + row * w_ > w_ * h_ { (rgb565(b), 255) } else { (0, 0) });
            } else {
                rounded(x, y1, x + cw, y2, *c, 2);
            }
            SPOTS.push(((x, y1, x + cw, y2), if k == 0 { Spot::Primary(i as u8) } else { Spot::Secondary(i as u8) }));
        }
        let chosen = EDIT[TAB].colours[k] as usize;
        let value = if chosen == 0 { format!("Club Default ({})", colour_name(dressed[TAB].c[k])) } else { COLOURS[chosen].0.to_string() };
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
        let chosen = EDIT[TAB].maker == i as u8;
        rounded(x, y, x + mw, y + mh, if chosen { line_gold } else { [0x4f, 0x54, 0x6a] }, 3);
        let e = if chosen { 2 } else { 1 };
        rounded(x + e, y + e, x + mw - e, y + mh - e, if chosen { [0x50, 0x48, 0x3b] } else { [0x26, 0x2a, 0x40] }, 2);
        let ink = if chosen { WHITE } else { [0xdc, 0xe0, 0xe8] };
        if i == 0 || !sponsor::draw_logo_ink(maker, (x + mw / 8, y + mh / 6, x + mw - mw / 8, y + mh - mh / 6), ink) {
            let font = stadium::fit(&[f2, f1], maker.as_bytes(), mw - 6);
            text_at(x + mw / 2, y, y + mh, font, if chosen { GOLD } else { WHITE }, &clip_text(font, maker.as_bytes(), mw - 6), 1);
        }
        SPOTS.push(((x, y, x + mw, y + mh), Spot::Maker(i as u8)));
    }
    // Back and Apply at the foot
    let (g1, g2) = (vy(744), vy(790));
    rounded(hx(115), g1, hx(683), g2, [0x28, 0x43, 0x61], r);
    text_at((hx(115) + hx(683)) / 2, g1, g2, f3, WHITE, b"Back", 1);
    SPOTS.push(((hx(115), g1, hx(683), g2), Spot::Back));
    let apply: Vec<u8> = match locked {
        Some(y) => format!("Locked Until 1 June {y}").into_bytes(),
        None => b"Apply (Locks Until 1 June)".to_vec(),
    };
    rounded(hx(694), g1, hx(1260), g2, if locked.is_some() { [0x3a, 0x3e, 0x46] } else { [0x40, 0x77, 0x4f] }, r);
    text_at((hx(694) + hx(1260)) / 2, g1, g2, stadium::fit(&[f3, f2], &apply, hx(1260) - hx(694) - 10), if locked.is_some() { GREY } else { WHITE }, &apply, 1);
    SPOTS.push(((hx(694), g1, hx(1260), g2), Spot::Apply));
}

/// A panel as the mockup draws them: a thin light edge, a dark body, a lighter band on top down to
/// `head`.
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
fn bar(x: i32, y1: i32, y2: i32, c: [u8; 3]) {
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
    blend(x, cy - h / 2, s, h, |c, r| {
        let (cf, rf) = (c as f32 + 0.5, r as f32 + 0.5);
        let half = rf / h as f32 * s as f32 / 2.0;
        let d = (cf - s as f32 / 2.0).abs();
        let a = ((half - d + 0.5).clamp(0.0, 1.0) * 255.0) as u32;
        let v = rf / h as f32;
        let mark = d < s as f32 / 13.0 + 0.5 && ((0.36..0.68).contains(&v) || (0.76..0.88).contains(&v));
        (rgb565(if mark { [0x2a, 0x43, 0x62] } else { GOLD }), a)
    });
}

/// Black on a light colour, white on a dark one.
fn contrast(c: [u8; 3]) -> [u8; 3] {
    if c[0] as u32 * 3 + c[1] as u32 * 6 + c[2] as u32 > 1400 { [0x1a, 0x1a, 0x1c] } else { [0xf4, 0xf6, 0xf8] }
}

/// The crest and the maker on the shirt `big` square at (bx, by), the club sponsor across the chest.
unsafe fn chest(d: &Dressed, name: &[u8], bx: i32, by: i32, big: i32) {
    let cs = big * 11 / 100;
    let ink = number_colour(d);
    draw_crest(name, bx + big * 58 / 100, by + big * 24 / 100, cs);
    if d.maker != 0 {
        // (the maker's mark alone, in one colour, as the mockup: the name under it blurs this small)
        let r = (bx + big * 28 / 100, by + big * 23 / 100, bx + big * 44 / 100, by + big * 37 / 100);
        if !sponsor::draw_ink_cut(MAKERS[d.maker as usize], r, ink, 50) {
            let small = if big > 260 { 0xffff0002 } else { 0xffff0001 };
            text_at(r.0, r.1, r.3, small, ink, MAKERS[d.maker as usize].as_bytes(), 0);
        }
    }
    // (the club sponsor across the chest in the number's colour, as the mockup, without its tagline;
    // over stripes, hoops, halves and the like white with a dark edge, as real clubs print it)
    if on(STADIUM) {
        let r = (bx + big * 31 / 100, by + big * 39 / 100, bx + big * 69 / 100, by + big * 50 / 100);
        let busy = share(d.design) >= 0.18 && redmean(d.c[0], d.c[1]) > 150.0;
        let on_shirt = |n: &String| {
            if !busy {
                return sponsor::draw_ink_cut(n, r, ink, 25);
            }
            let o = (big / 220).max(1);
            for (dx, dy) in [(-o, 0), (o, 0), (0, -o), (0, o)] {
                sponsor::draw_ink_cut(n, (r.0 + dx, r.1 + dy, r.2 + dx, r.3 + dy), [0x14, 0x16, 0x1a], 25);
            }
            sponsor::draw_ink_cut(n, r, [0xf8; 3], 25)
        };
        if let Some(name) = stadium::sponsor_of(CLUB).filter(|n| !on_shirt(n)) {
            let t = to_latin1(&name.to_uppercase());
            let font = stadium::fit(&[0xffff0003, 0xffff0002, 0xffff0001], &t, big * 40 / 100);
            text_at(bx + big / 2, by + big * 39 / 100, by + big * 50 / 100, font, ink, &t, 1);
        }
    }
}

/// The whole kit as the Kit Designer shows it (mockup 2): the shirt `h` square at (x, y), at its
/// right the shorts (body in the primary colour, side stripes and trim in the secondary) over the
/// socks (the other way round); the crest and the maker on the shirt and the shorts, the maker on
/// the socks. 1.49 h wide.
unsafe fn kit_group(d: &Dressed, name: &[u8], x: i32, y: i32, h: i32) {
    draw(d, x, y, h, 255);
    chest(d, name, x, y, h);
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
    blend(x, y, size, size, |col, row| {
        let (fx, fy) = ((col as f32 + 0.5) / size as f32 * N as f32 - 0.5, (row as f32 + 0.5) / size as f32 * N as f32 - 0.5);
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
            return (0, 0);
        }
        (rgb565(acc.map(|v| (v / alpha) as u8)), alpha.min(255.0) as u32)
    });
}

/// The mouse while the Kit Designer is open: it takes every click. Some(redraw).
#[allow(static_mut_refs)]
pub unsafe fn input(mx: i32, my: i32, released: bool) -> Option<bool> {
    if !OPEN {
        return None;
    }
    if mx < bar_end(screen().0) {
        if released {
            OPEN = false;
        }
        return None;
    }
    *(LEFT_CLICK as *mut u32) = 0;
    *(assistant::RIGHT_CLICK as *mut u32) = 0;
    if !released {
        return Some(false);
    }
    let Some(&(_, spot)) = SPOTS.iter().find(|s| (s.0 .0..=s.0 .2).contains(&mx) && (s.0 .1..=s.0 .3).contains(&my)) else { return Some(false) };
    match spot {
        Spot::Back => OPEN = false,
        Spot::Tab(k) => TAB = k,
        Spot::Primary(c) => EDIT[TAB].colours[0] = c,
        Spot::Secondary(c) => EDIT[TAB].colours[1] = c,
        Spot::Design(d) => EDIT[TAB].design = d,
        Spot::Page(p) => PAGE = p,
        Spot::Maker(k) => (EDIT[0].maker, EDIT[1].maker) = (k, k),
        Spot::Apply => apply(),
    }
    if !matches!(spot, Spot::Apply | Spot::Back) && MESSAGE.as_slice() == b"Saved" {
        MESSAGE.clear();
    }
    Some(true)
}

/// Every design in two kits to a picture, for a look at them (`cargo test kit_sheet -- --ignored`
/// writes kit_sheet.ppm in the working folder).
#[cfg(test)]
#[test]
#[ignore]
fn kit_sheet() {
    let (s, cols) = (96usize, 8usize);
    let rows = 6;
    let mut img = vec![60u8; s * cols * s * rows * 3];
    let kits = [[[0xc8, 0x10, 0x2e], [0xf2, 0xf2, 0xf0]], [[0x16, 0x22, 0x48], [0xd8, 0xae, 0x3a]]];
    for (n, (design, c)) in (0..24u8).flat_map(|d| kits.iter().map(move |c| (d, *c))).enumerate() {
        let (ox, oy) = ((n % cols) * s, (n / cols) * s);
        for row in 0..s {
            for col in 0..s {
                let (u, v) = ((col as f32 + 0.5) / s as f32, (row as f32 + 0.5) / s as f32);
                let (tx, ty) = ((u * N as f32) as usize, (v * N as f32) as usize);
                let p = &KIT[(ty * N as usize + tx) * 3..][..3];
                if p[2] == 0 {
                    continue;
                }
                let base = cloth(design, c, u, v, p[2]);
                let at = ((oy + row) * s * cols + ox + col) * 3;
                for i in 0..3 {
                    let lit = ((base[i] as u32).max(30) * p[0] as u32 / 205).min(255);
                    img[at + i] = ((lit * p[1] as u32 + 60 * (255 - p[1] as u32)) / 255) as u8;
                }
            }
        }
    }
    let mut out = format!("P6 {} {} 255\n", s * cols, s * rows).into_bytes();
    out.extend(img);
    std::fs::write("kit_sheet.ppm", out).unwrap();
}
