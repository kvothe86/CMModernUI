// What the Modern UI reads of the game: the parts of the loose DLL (ui/src: form.rs, challenge, finreport.rs) that only
// look, taken over as they were. The addresses are the game's own, the same in this edition; a call to one of them comes
// out at the Rust routine. Everything here runs where the world is: on a client of a network game no screen is built.

extern "system" {
    fn VirtualQuery(addr: usize, info: *mut [usize; 7], size: usize) -> usize;
}

pub(crate) const TODAY: usize = 0xae2c90; // Date: i16 day of the year, i16 year
pub(crate) const STAFF_TABLE: usize = 0xae23bc;
pub(crate) const STAFF_COUNT: usize = 0xae2364;
pub(crate) const CLUB_TABLE: usize = 0xae23b4;
pub(crate) const CLUB_COUNT: usize = 0xae235c;
pub(crate) const CLUB_SIZE: usize = 581;
pub(crate) const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const IS_NATIONAL_TEAM: usize = 0x53b900;
const FORMAT_POSITIONS: usize = 0x53ee50;

/// A routine of the game by its address.
pub(crate) unsafe fn game<F>(addr: usize) -> F {
    core::mem::transmute_copy(&addr)
}

pub(crate) fn readable(addr: usize, len: usize) -> bool {
    mapped(addr, len)
}

pub(crate) unsafe fn rd<T: Copy>(addr: usize) -> T {
    (addr as *const T).read_unaligned()
}

/// A text of the game of at most `max` bytes.
pub(crate) unsafe fn game_text(addr: usize, max: usize) -> Vec<u8> {
    if !readable(addr, max) {
        return Vec::new();
    }
    core::slice::from_raw_parts(addr as *const u8, max).split(|&c| c == 0).next().unwrap_or(&[]).to_vec()
}

pub(crate) fn latin1(b: &[u8]) -> std::borrow::Cow<'static, str> {
    std::borrow::Cow::Owned(b.iter().map(|&c| c as char).collect())
}

/// A date of the game (day of the year from 0, year, leap flag) as day, month from 0 and year.
pub(crate) unsafe fn day_month(date: usize) -> (i32, usize, i32) {
    let (mut day, year, leap) = (rd::<i16>(date) as i32, rd::<i16>(date + 2) as i32, rd::<i32>(date + 4) != 0);
    for (m, len) in [31, 28 + leap as i32, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31].into_iter().enumerate() {
        if day < len {
            return (day + 1, m, year);
        }
        day -= len;
    }
    (31, 11, year)
}

/// Whether `len` bytes at `addr` are committed, readable memory of this process.
pub(crate) fn mapped(addr: usize, len: usize) -> bool {
    // readable regions seen in the last 50 ms (a squad cell checked 50 players' names with a
    // VirtualQuery each, for every small text on screen: lists slowed to a crawl)
    // ponytail: 16 regions, round robin; memory freed within 50 ms of a look would be trusted
    static mut SEEN: ([(usize, usize); 16], usize, Option<std::time::Instant>) = ([(0, 0); 16], 0, None);
    if addr <= 0x10000 {
        return false;
    }
    unsafe {
        #[allow(static_mut_refs)]
        let seen = &mut SEEN;
        if seen.2.is_none_or(|t| t.elapsed().as_millis() > 50) {
            *seen = ([(0, 0); 16], 0, Some(std::time::Instant::now()));
        }
        let end = addr.saturating_add(len);
        if seen.0.iter().any(|&(a, b)| addr >= a && end <= b) {
            return true;
        }
        let mut info = [0usize; 7]; // MEMORY_BASIC_INFORMATION: base, alloc base, alloc protect, size, state, protect, type
        let ok = VirtualQuery(addr, &mut info, 28) != 0
            && info[4] == 0x1000 // MEM_COMMIT
            && info[5] & 0x66 != 0 // PAGE_READONLY | PAGE_READWRITE | PAGE_EXECUTE_READ | PAGE_EXECUTE_READWRITE
            && info[5] & 0x100 == 0; // (not PAGE_GUARD)
        if ok {
            seen.0[seen.1] = (info[0], info[0] + info[3]);
            seen.1 = (seen.1 + 1) % 16;
        }
        ok && end <= info[0] + info[3]
    }
}

/// A national team's record (the rows after the clubs, nat_club.dat), as the game tells.
pub(crate) unsafe fn national_team(club: usize) -> bool {
    game::<extern "C" fn(usize) -> u32>(IS_NATIONAL_TEAM)(club) & 0xff != 0
}

/// The name a staff member goes by: the common name, else first and second.
pub(crate) unsafe fn staff_name(staff: usize) -> Vec<u8> {
    let name = |at: usize| {
        let p = rd::<usize>(staff + at);
        if readable(p, 1) { game_text(p, 51) } else { Vec::new() }
    };
    let common = name(0xc);
    if !common.is_empty() { common } else { [name(4), b" ".to_vec(), name(8)].concat() }
}

/// A player's positions as the game writes them ("D/DM RC"), the host's words in a network client.
pub(crate) unsafe fn positions_text(staff: usize) -> Vec<u8> {
    let player = if readable(staff + 0x61, 4) { rd::<usize>(staff + 0x61) } else { 0 };
    if !readable(player, 27) {
        return Vec::new();
    }
    let mut buf = [0u8; 0xc8];
    game::<extern "C" fn(usize, *mut u8, i32, i32) -> i32>(FORMAT_POSITIONS)(player, buf.as_mut_ptr(), 0xc8, 1);
    buf.split(|&c| c == 0).next().unwrap().to_vec()
}

/// A person in the staff table.
pub(crate) unsafe fn valid_staff(s: usize) -> bool {
    let (base, count) = (rd::<usize>(STAFF_TABLE), rd::<i32>(STAFF_COUNT).max(0) as usize);
    s >= base && (s - base) % 0x6e == 0 && (s - base) / 0x6e < count
}

pub(crate) mod form {
    use super::*;

    const FIXTURE_MANAGER: usize = 0xae2a58;
    const FIND_FIXTURES: usize = 0x5acbe0; // thiscall(this, start day, start year, end day, end year, club index, List*, comp -1, type -2, side -1)
    const LIST_NEW: usize = 0x68d020; // LLIST::LLIST, thiscall
    const LIST_CLEAR: usize = 0x68d040; // LLIST teardown: frees its nodes and the copies
    const GET_PREV: usize = 0x68d1d0;
    const COMPS: usize = 0xae23d0; // the competition table: 0x6b a row, +4 the name
    const COMP_COUNT: usize = 0xae2378;

/// The competition (id, fixture +0) is a friendly: the last 0x7f competitions are the friendly
/// mini leagues and cups (the rebuild's `is_friendly_competition`), or it is named Friendly.
pub(crate) unsafe fn is_friendly(comp: i32) -> bool {
    let (table, count) = (rd::<usize>(COMPS), rd::<i32>(COMP_COUNT));
    if comp < 0 || count <= 0 || comp >= count || !readable(table, count as usize * 0x6b) {
        return false;
    }
    comp >= count - 0x7f || latin1(&game_text(table + comp as usize * 0x6b + 4, 51)).to_lowercase().starts_with("friendly")
}

/// A fixture as the dashboard export lists it: competition id (+0), home and away club indices,
/// the score (None before it is played), the date as (day of the year, year).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Fixture {
    pub(crate) comp: i32,
    /// Of its statistics, -1 none.
    pub(crate) slot: i32,
    pub(crate) home: i32,
    pub(crate) away: i32,
    pub(crate) score: Option<(i32, i32)>,
    pub(crate) date: (i32, i32),
}

/// The club's (index) fixtures between two dates, played or not, oldest first.
pub(crate) unsafe fn fixtures(club: i32, (start_day, start_year): (i32, i32), (day, year): (i32, i32)) -> Vec<Fixture> {
    let fm = rd::<usize>(FIXTURE_MANAGER);
    let mut out = Vec::new();
    if club < 0 || !readable(fm, 16) || !(1900..2200).contains(&year) || !(1900..2200).contains(&start_year) {
        return out;
    }
    let mut list = [0u8; 64];
    let l = list.as_mut_ptr() as usize;
    game::<extern "thiscall" fn(usize)>(LIST_NEW)(l);
    game::<extern "thiscall" fn(usize, i32, i32, u32, u32, i32, usize, i32, i32, i32) -> i32>(FIND_FIXTURES)(fm, start_day, start_year, day as u32, year as u32, club, l, -1, -2, -1);
    ((l + 10) as *mut u32).write_unaligned(((l + 6) as *const u32).read_unaligned());
    let prev = game::<extern "thiscall" fn(usize) -> usize>(GET_PREV);
    let mut seen = 0;
    while let Some(f) = Some(prev(l)).filter(|&f| f != 0) {
        seen += 1;
        if seen > 2000 || !readable(f, 0x4f) {
            break;
        }
        let (h, a) = (rd::<i32>(f + 0xc), rd::<i32>(f + 0x10));
        if h != club && a != club {
            continue;
        }
        let (hg, ag) = (rd::<u8>(f + 0x43), rd::<u8>(f + 0x44));
        let score = (hg != 0xff && ag != 0xff && hg <= 40 && ag <= 40).then_some((hg as i32, ag as i32));
        out.push(Fixture { comp: rd::<i32>(f), slot: rd::<i32>(f + 8), home: h, away: a, score, date: (rd::<i16>(f + 0x2a) as i32, rd::<i16>(f + 0x28) as i32) });
    }
    game::<extern "thiscall" fn(usize)>(LIST_CLEAR)(l);
    out.sort_by_key(|f| f.date.1 * 366 + f.date.0);
    out
}

/// Every fixture of a competition (its id) between two dates, the game's 79 bytes each:
/// find_fixtures with no team (-1) and the competition (0x5acbe0 then looks under the
/// competition's own kind only). The cup dashboard reads +0x2c the edition's year, +0x42 the
/// stage (a group, the league phase; 255 the rounds of no group), +0x34 the round or matchday.
pub(crate) unsafe fn comp_fixtures(comp: i32, (start_day, start_year): (i32, i32), (day, year): (i32, i32)) -> Vec<[u8; 0x4f]> {
    let fm = rd::<usize>(FIXTURE_MANAGER);
    let mut out = Vec::new();
    if comp < 0 || !readable(fm, 16) || !(1900..2200).contains(&year) || !(1900..2200).contains(&start_year) {
        return out;
    }
    let mut list = [0u8; 64];
    let l = list.as_mut_ptr() as usize;
    game::<extern "thiscall" fn(usize)>(LIST_NEW)(l);
    game::<extern "thiscall" fn(usize, i32, i32, u32, u32, i32, usize, i32, i32, i32) -> i32>(FIND_FIXTURES)(fm, start_day, start_year, day as u32, year as u32, -1, l, comp, -2, -1);
    ((l + 10) as *mut u32).write_unaligned(((l + 6) as *const u32).read_unaligned());
    let prev = game::<extern "thiscall" fn(usize) -> usize>(GET_PREV);
    while let Some(f) = Some(prev(l)).filter(|&f| f != 0) {
        if out.len() > 5000 || !readable(f, 0x4f) {
            break;
        }
        if rd::<i32>(f) == comp {
            out.push(core::ptr::read_unaligned(f as *const [u8; 0x4f]));
        }
    }
    game::<extern "thiscall" fn(usize)>(LIST_CLEAR)(l);
    out
}

/// A competition's name by its id (the fixture's +0).
pub(crate) unsafe fn comp_name(comp: i32) -> Vec<u8> {
    let (table, count) = (rd::<usize>(COMPS), rd::<i32>(COMP_COUNT));
    if comp < 0 || comp >= count || !readable(table, count as usize * 0x6b) {
        return Vec::new();
    }
    game_text(table + comp as usize * 0x6b + 4, 51)
}

/// A competition's short name (+0x38, as a club's: after the name and a gender byte), else its name.
pub(crate) unsafe fn comp_short(comp: i32) -> Vec<u8> {
    let (table, count) = (rd::<usize>(COMPS), rd::<i32>(COMP_COUNT));
    if comp < 0 || comp >= count || !readable(table, count as usize * 0x6b) {
        return Vec::new();
    }
    let s = game_text(table + comp as usize * 0x6b + 0x38, 26);
    if s.iter().any(|c| c.is_ascii_alphabetic()) { s } else { comp_name(comp) }
}

/// A competition is a friendly (by its id).
pub(crate) unsafe fn friendly(comp: i32) -> bool {
    is_friendly(comp)
}

/// A result's colours: W green, D blue-grey, L red.
pub(crate) fn colour(letter: u8) -> [u8; 3] {
    match letter {
        b'W' => [0x3e, 0xa8, 0x6a],
        b'D' => [0x6a, 0x7c, 0x96],
        _ => [0xd0, 0x50, 0x48],
    }
}

/// One played match of a club: the opponent's club index, goals for and against, at home.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Result_ {
    pub(crate) opponent: i32,
    pub(crate) goals_for: i32,
    pub(crate) against: i32,
    pub(crate) home: bool,
    pub(crate) day: i32, // year * 366 + day of the year
    pub(crate) friendly: bool, // a friendly (not a league or cup match): the season card's biggest win leaves it out
    pub(crate) comp: i32,      // the competition's id (fixture +0): league or cup
}

/// The club's (index) played matches between two dates (day of the year, year), newest first, at
/// most `max` (asked of the game each time: `results` keeps a day's).
pub(crate) unsafe fn played(club: i32, (start_day, start_year): (i32, i32), (day, year): (i32, i32), max: usize) -> Vec<Result_> {
    let fm = rd::<usize>(FIXTURE_MANAGER);
    let mut out = Vec::new();
    if club >= 0 && readable(fm, 16) && (1900..2200).contains(&year) && (1900..2200).contains(&start_year) {
        let mut list = [0u8; 64];
        let l = list.as_mut_ptr() as usize;
        game::<extern "thiscall" fn(usize)>(LIST_NEW)(l);
        game::<extern "thiscall" fn(usize, i32, i32, u32, u32, i32, usize, i32, i32, i32) -> i32>(FIND_FIXTURES)(fm, start_day, start_year, day as u32, year as u32, club, l, -1, -2, -1);
        // newest first: the cursor at the tail, then back (as history::newest)
        ((l + 10) as *mut u32).write_unaligned(((l + 6) as *const u32).read_unaligned());
        let prev = game::<extern "thiscall" fn(usize) -> usize>(GET_PREV);
        let mut seen = 0;
        while let Some(f) = Some(prev(l)).filter(|&f| f != 0) {
            seen += 1;
            if seen > 1000 || !readable(f, 0x4f) {
                break;
            }
            let (h, a) = (rd::<i32>(f + 0xc), rd::<i32>(f + 0x10));
            // (the score at +0x43 / +0x44, 0xff before it is played: traced on a game,
            // Dorking 3-0 on 1 January 2029 = 03 00; +0x45 / +0x46 seem the half-time score)
            let (hg, ag) = (rd::<u8>(f + 0x43), rd::<u8>(f + 0x44));
            let played = hg != 0xff && ag != 0xff;
            if !played || hg == 0xff || ag == 0xff || hg > 40 || ag > 40 || (h != club && a != club) {
                continue;
            }
            // (the club's reserve team shares its index: its matches came in, 0-4 and 4-4 on the
            // season card's last six; dash.rs filters the same way)
            if comp_name(rd::<i32>(f)).starts_with(b"Reserve") {
                continue;
            }
            let home = h == club;
            out.push(Result_ {
                opponent: if home { a } else { h },
                goals_for: if home { hg } else { ag } as i32,
                against: if home { ag } else { hg } as i32,
                home,
                day: rd::<i16>(f + 0x28) as i32 * 366 + rd::<i16>(f + 0x2a) as i32,
                friendly: is_friendly(rd::<i32>(f)),
                comp: rd::<i32>(f),
            });
            if out.len() >= max {
                break;
            }
        }
        game::<extern "thiscall" fn(usize)>(LIST_CLEAR)(l);
    }
    out.sort_by_key(|r| -r.day);
    out
}

}

pub(crate) const FORMAT_NAME: usize = 0x53dba0; // database_format_staff_name(staff, out, size, style), cdecl
pub(crate) const PLAYER_STATS: usize = 0xb74350; // PlayerStats*
pub(crate) const FORMAT_STAT: usize = 0x7c25b0; // thiscall(stats, player, cat, field, buf, len, subs, apps, zero)
pub(crate) const CHANNEL_MANAGER: usize = 0xb74c26; // Staff* of each network channel's human manager, 0x300 apart

/// The network channel of the human whose screen is built.
pub(crate) unsafe fn channel() -> usize {
    rd::<i16>(0xb77c7a).max(0) as usize
}

/// The file of a game that a part keeps, next to the game; one the Modern UI had put away (`cmui_archive`) comes back.
pub(crate) fn game_file(kind: &str, game: u32, ext: &str) -> String {
    let file = format!("{kind}_{game:08x}.{ext}");
    if !std::path::Path::new(&file).exists() {
        let _ = std::fs::rename(format!("cmui_archive/{file}"), &file);
    }
    file
}

/// Text a game function wrote into a buffer.
pub(crate) fn buffer_text(buf: &[u8]) -> String {
    latin1(buf.split(|&c| c == 0).next().unwrap_or(&[])).trim().to_string()
}

/// A game day as "12 Nov 2025" (the CM Challenge Season tab's dates too).
pub(crate) fn day_text(day: i32) -> String {
    let (year, mut d) = (day / 366, day % 366);
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    for (m, len) in [31, 28 + leap as i32, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31].into_iter().enumerate() {
        if d < len {
            return format!("{} {} {year}", d + 1, MONTHS[m]);
        }
        d -= len;
    }
    format!("31 Dec {year}")
}

/// The 1..20 value the game shows for an intrinsic attribute (0x544380 in role, 0x5442f0 out of
/// role, 0x544410 for non-players), in the exe's order of operations.
pub(crate) fn shown(intrinsic: i8, ability: i16, in_role: bool) -> f64 {
    let ability = if in_role { f64::from(ability) } else { f64::from(ability) * 0.1 };
    let t = (ability + 2.0 * f64::from(intrinsic)) * 0.05 + 10.0;
    ((t * t * 0.1 + t) * (1.0 / 3.0) + 0.5).clamp(1.0, 20.0).trunc()
}

pub(crate) mod comp {
    pub(crate) const HISTORY: usize = 0xae23d4; // the competitions' season results, 26 bytes a row:
    pub(crate) const HISTORY_COUNT: usize = 0xae237c; // +4 ClubComp*, +8 i16 season, +0xa winner, +0xe runner-up
}

pub(crate) mod history {
    use super::*;

    pub(crate) const STAFF_RECORDS: usize = 0xdd7f00; // Staff_Records*
    pub(crate) const STAFF_LIST: usize = 0x86de70; // thiscall(records, Staff*, mask) -> LLIST* or 0
    const FORMAT_ENTRY: usize = 0x86e0b0; // thiscall(records, node, Text*)
    const TEXT_NEW: usize = 0x4ae590; // thiscall(Text*, initial): +0 the string
    const TEXT_FREE: usize = 0x4ae630; // thiscall(Text*)
    const GET_PREV: usize = 0x68d1d0; // thiscall(LLIST*) -> item or 0
    const LIST_FREE: usize = 0x68d040; // thiscall(LLIST*)
    const DELETE: usize = 0x944c94; // cdecl(pointer)

/// The items of a list the game made for this call, newest first.
pub(crate) unsafe fn newest(list: usize) -> Vec<usize> {
    let mut items = Vec::new();
    if list == 0 {
        return items;
    }
    ((list + 10) as *mut u32).write_unaligned(((list + 6) as *const u32).read_unaligned());
    let prev = game::<extern "thiscall" fn(usize) -> usize>(GET_PREV);
    while let Some(item) = Some(prev(list)).filter(|&i| i != 0) {
        items.push(item);
    }
    items
}

/// Frees a list `newest` read (its items go with it).
pub(crate) unsafe fn free(list: usize) {
    if list != 0 {
        game::<extern "thiscall" fn(usize)>(LIST_FREE)(list);
        game::<extern "C" fn(usize)>(DELETE)(list);
    }
}

/// The game's own sentence for a history record.
pub(crate) unsafe fn sentence(records: usize, item: usize) -> Vec<u8> {
    let mut object = [0usize; 2];
    let text = object.as_mut_ptr() as usize;
    game::<extern "thiscall" fn(usize, usize) -> usize>(TEXT_NEW)(text, 0);
    game::<extern "thiscall" fn(usize, usize, usize)>(FORMAT_ENTRY)(records, item, text);
    // (not game_text: a short string on the heap's last bytes before a free page reads as none)
    let said = if object[0] != 0 { core::ffi::CStr::from_ptr(object[0] as *const core::ffi::c_char).to_bytes().to_vec() } else { Vec::new() };
    game::<extern "thiscall" fn(usize)>(TEXT_FREE)(text);
    said
}

}

pub(crate) mod assistant {
    use super::*;

    const SLOT_POSITION: usize = 0x5b2ae0; // Formation::get_slot_position(slot, attacking) -> u16 code
    pub(crate) const ACTIVE_TACTIC: usize = 0x5fbd00; // HUMAN_MANAGER::get_active_tactic(human or 0) -> Formation*
    pub(crate) const HUMAN_MANAGER: usize = 0xb63c98;
    pub(crate) const CLUB_ASSISTANT: usize = 0x53cb80; // cdecl(club) -> Staff*

/// A slot's label from its position code (checked against the squad screen's boxes): role bit
/// 0x1 GK, 0x2 SW, 0x4 D, 0x8 DM (on a side a wing back), 0x10 M, 0x20 AM, 0x40 F; side 0x80
/// left, 0x800 right, else centre (0x100 / 0x400 the two central spots).
pub(crate) fn label_of(code: u32) -> Vec<u8> {
    let side = if code & 0x80 != 0 { "L" } else if code & 0x800 != 0 { "R" } else { "C" };
    let label = match code & 0x7f {
        0x1 => "GK".to_string(),
        0x2 => "SW".to_string(),
        0x4 => format!("D{side}"),
        0x8 if side != "C" => format!("WB{side}"),
        0x8 => "DMC".to_string(),
        0x10 => format!("M{side}"),
        0x20 => format!("AM{side}"),
        0x40 => format!("F{side}"),
        _ => "MC".to_string(), // ponytail: an unknown role read as a centre midfielder
    };
    label.into_bytes()
}

/// A coaching attribute of a staff member as shown (1..20): non-player record +0x69, CA at +4.
pub(crate) unsafe fn coaching(staff: usize, at: usize) -> f64 {
    let np = rd::<usize>(staff + 0x69);
    shown(rd::<i8>(np + at), rd::<i16>(np + 4), true)
}

/// The eleven slots' labels of a formation, then nine bench slots.
pub(crate) unsafe fn formation_slots(formation: usize) -> Vec<Vec<u8>> {
    let mut slots: Vec<Vec<u8>> = (0..11).map(|k| label_of(game::<extern "thiscall" fn(usize, i32, i32) -> u32>(SLOT_POSITION)(formation, k, 0))).collect();
    slots.extend((1..=9).map(|n| format!("SB{n}").into_bytes()));
    slots
}

/// What a coach looks at most, by the coaching attribute he is best at (non-player offset, as the
/// game keeps it or converted, what he would say) and the players' attributes that go with it.
pub(crate) const SPECIALITIES: [(usize, bool, &str, [&str; 3]); 4] = [
    (0x12, false, "on the ball", ["Technique", "Dribbling", "Passing"]),
    (0xe, false, "in front of goal", ["Finishing", "Off The Ball", "Long Shots"]),
    (0x21, true, "in reading the game", ["Anticipation", "Decisions", "Positioning"]),
    (0x1b, true, "in attitude", ["Determination", "Work Rate", "Teamwork"]),
];

/// The players picked for a club's next match, by place.
pub(crate) unsafe fn selection(club: usize) -> [usize; 20] {
    core::array::from_fn(|k| super::super::exe::tactics_get_selected_player(rd::<usize>(super::super::G_TACTICS), club, k as u32, 0))
}
}

pub(crate) mod finreport {
    use super::*;

    const FINANCE_TABLE: usize = 0xae2a38; // FinanceTable*
    const FINANCE_FOR_CLUB: usize = 0x5a0590; // thiscall(table, Club*) -> record*
    const TRANSFER_BUDGET: usize = 0x598800; // thiscall(record, player, add_squad, out*, fog, deduct) -> i64
    const RECORD: usize = 359;
    const CASH_SET: usize = 0x4671a0; // thiscall(Cash*, amount)
    const CASH_CONVERT: usize = 0x43f460; // thiscall(Cash*, flags) -> i64: in the shown currency, rounded as the flags say
    const CASH_TEXT: usize = 0x450aa0; // thiscall(Cash*, out, size, flags): 0x22 the whole number

/// "28 January 2004" from the game's day of the year (0-based, 29 February counted in a leap year).
pub(crate) fn date_text(day: i32, year: i32) -> String {
    const MONTHS: [(&str, i32); 12] = [("January", 31), ("February", 28), ("March", 31), ("April", 30), ("May", 31), ("June", 30), ("July", 31), ("August", 31), ("September", 30), ("October", 31), ("November", 30), ("December", 31)];
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let mut left = day.max(0);
    for (k, (name, days)) in MONTHS.iter().enumerate() {
        let days = days + (leap && k == 1) as i32;
        if left < days {
            return format!("{} {} {}", left + 1, name, year);
        }
        left -= days;
    }
    format!("31 December {year}")
}

/// How the game shows money: its currency's symbol, and what 1 of the game's units comes to in it
/// (read off the game's own formatter once, `game_money`; the tests use euro at 1).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Money {
    pub(crate) symbol: String,
    pub(crate) rate: f64,
}

/// The game's currency: what its own formatter makes of 1,000,000 (the finance screens' call).
pub(crate) unsafe fn game_money() -> Money {
    let mut cash = [0u32; 4];
    let mut out = [0u8; 0x7d0];
    game::<extern "thiscall" fn(*mut u32, i32)>(CASH_SET)(cash.as_mut_ptr(), 1_000_000);
    game::<extern "thiscall" fn(*mut u32, *mut u8, i32, i32)>(CASH_TEXT)(cash.as_mut_ptr(), out.as_mut_ptr(), 0x7d0, 0x22);
    let shown = latin1(out.split(|&c| c == 0).next().unwrap_or(&[])).into_owned();
    let symbol: String = shown.chars().take_while(|c| !c.is_ascii_digit()).filter(|c| !"()-".contains(*c)).collect();
    let digits: String = shown.chars().filter(char::is_ascii_digit).collect();
    let rate = digits.parse::<f64>().map_or(1.0, |d| d / 1e6);
    Money { symbol: if symbol.is_empty() { "E".into() } else { symbol }, rate: if rate > 0.0 { rate } else { 1.0 } }
}

/// A club's bank balance and transfer funds in the game's units, and how the game shows money.
pub(crate) unsafe fn figures(club: usize) -> Option<(i64, i64, Money)> {
    let table = rd::<usize>(FINANCE_TABLE);
    if table == 0 {
        return None;
    }
    let record = game::<extern "thiscall" fn(usize, usize) -> usize>(FINANCE_FOR_CLUB)(table, club);
    if !readable(record, RECORD) {
        return None;
    }
    let money = game_money();
    let raw = game::<extern "thiscall" fn(usize, usize, i32, usize, i32, i32) -> i64>(TRANSFER_BUDGET)(record, 0, 0, 0, 1, 0).max(0);
    let mut cash = [raw as u32, 0, 0, 0];
    let shown = game::<extern "thiscall" fn(*mut u32, i32) -> i64>(CASH_CONVERT)(cash.as_mut_ptr(), 6).max(0);
    Some((rd::<i64>(record), (shown as f64 / money.rate).round() as i64, money))
}
}
