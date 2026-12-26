use super::*;

/// bytes at VA 0x9cf11c in cm0102.exe (.data starts 0x987000; the lowest fixed key in chaves_uso.csv is 0x9cf178 (KEY_COLOUR_BLACK), whose initial bytes  (string in .data)
pub(crate) const HUMAN_MANAGER_CPP: usize = 0x9cf11c;
/// bytes at VA 0x9cf14c in cm0102.exe (.data starts 0x987000; the lowest fixed key in chaves_uso.csv is 0x9cf178 (KEY_COLOUR_BLACK), whose initial bytes  (string in .data)
pub(crate) const HUMAN_MANAGER_PRINT_FOLDER: usize = 0x9cf14c;
/// bytes at VA 0x9cf154 in cm0102.exe (.data starts 0x987000; the lowest fixed key in chaves_uso.csv is 0x9cf178 (KEY_COLOUR_BLACK), whose initial bytes  (string in .data)
pub(crate) const HUMAN_MANAGER_SEARCH_FOLDER: usize = 0x9cf154;
/// bytes at VA 0x9cf15c in cm0102.exe (.data starts 0x987000; the lowest fixed key in chaves_uso.csv is 0x9cf178 (KEY_COLOUR_BLACK), whose initial bytes  (string in .data)
pub(crate) const HUMAN_MANAGER_TACTICS_FOLDER: usize = 0x9cf15c;
/// bytes at VA 0x9cf164 in cm0102.exe (.data starts 0x987000; the lowest fixed key in chaves_uso.csv is 0x9cf178 (KEY_COLOUR_BLACK), whose initial bytes  (string in .data)
pub(crate) const HUMAN_MANAGER_DAT: usize = 0x9cf164;

/// Is the club run by a human manager who decides for it? The manager (`pessoa`, or the club's manager +0xcf) must be
/// the club's and one of the 16 human managers; unless `sem_tatica`, managers letting the computer decide (+0x9ace or
/// +0x9a01) are excluded; `forcar` or `qualquer` then means yes, else the national-team or reserve-team control flag
/// decides. If not and the club is a second national team, repeats with its nation's main national team. Returns 1 or
/// 0. A null club (also the nation's national team when repeating) shows the error box (`human_manager.cpp 2826`) and
/// gives 0.
pub(crate) unsafe extern "C" fn human_club(club: usize, without_tactic: u32, any: u8, person: usize, force: u32) -> u32 {
    let h = read_usize(G_HUMAN_MANAGER);
    let (mut club, mut any, mut person) = (club, any, person);
    loop {
        if club == 0 {
            show_error_at(HUMAN_MANAGER_CPP, 0xb0a);
            return 0;
        }
        if person == 0 {
            person = read_usize(club + club::MANAGER);
        }
        let manager = read_usize(club + club::MANAGER);
        if manager != 0 && person == manager && *(person as *const i32) >= read_i32(G_STAFF_COUNT).wrapping_sub(16) {
            let tactic = without_tactic == 0
                && (exe::human_manager_is_computer_controlled(h, person) != 0 || matches!(human_manager_record_checked(h, person), Ok(r) if read_u32(r + human_manager_record::ON_HOLIDAY) != 0));
            if !tactic {
                if force != 0 || any != 0 {
                    return 1;
                }
                let yes = if exe::database_is_national_team(club) != 0 { exe::human_manager_controls_all_national_teams(h, person, core::ptr::null_mut()) as u32 } else { exe::human_manager_controls_reserve_team(h, person) };
                if yes != 0 {
                    return 1;
                }
            }
        }
        if exe::club_is_national_team(club) == 0 {
            return 0;
        }
        any = 0;
        club = exe::database_get_national_team(read_usize(club + club::NATION));
    }
}

/// The person (or the current human manager) and his human manager record; None in the original's error cases.
pub(crate) unsafe fn person_and_human_record(this: usize, person: usize) -> Option<(usize, usize)> {
    let p = if person != 0 { person } else { *((0xb74c26 + 768 * *(0xb77c7a as *const i16) as isize) as *const usize) };
    if p == 0 {
        return None;
    }
    human_manager_record_checked(this, p).ok().map(|r| (p, r))
}

/// Returns the +0x9ace field (computer-controlled flag) of the human manager record for the person. Without a person
/// (`human_manager.cpp 1563`) or out of range (`1575`): the error box and 0.
pub(crate) unsafe extern "thiscall" fn manager_9ace(this: usize, person: usize) -> u32 {
    match human_record_or_error(this, person, 0x61b, 0x627) {
        Some(r) => read_u32(r + human_manager_record::COMPUTER_CONTROLLED),
        None => 0,
    }
}

/// Human manager: tells whether byte +0x9a06 of the human manager record of `pessoa` is set [inference: an on/off
/// option]. If the person's club (+0x24) belongs to a nation whose +0x88 is below 400, returns false and sets `*saida`
/// = 1; `*saida` otherwise starts at 0. Without a person (`human_manager.cpp 1204`) or out of range (`1216`): the error
/// box and 0.
pub(crate) unsafe extern "thiscall" fn manager_9a06(this: usize, person: usize, out: *mut u32) -> u8 {
    if !out.is_null() {
        *out = 0;
    }
    match human_record_or_error(this, person, 0x4b4, 0x4c0) {
        Some(r) => {
            let p = Staff(manager_or_current_human(person));
            let club = p.national_job();
            if !club.is_null() && club.nation().number_staff() < 400 {
                if !out.is_null() {
                    *out = 1;
                }
                return 0;
            }
            (read_u8(r + human_manager_record::CONTROLS_ALL_NATIONAL_TEAMS) != 0) as u8
        }
        None => 0,
    }
}

/// The human manager record of the person (`human_manager.cpp`).
///
/// The 16 human managers are the last 16 persons (index = id − number of persons in `0xae2364` + 16), 42,735-byte
/// records starting at `+0` of the object, count at `+4`. Without a person, it uses the current manager's (table
/// `0xb74c26`, 768 bytes per manager, index in the word `0xb77c7a`). `None`: no person at all, or index out of range
/// (the bool says which).
pub(crate) unsafe fn human_manager_record_checked(this: usize, person: usize) -> Result<usize, bool> {
    let mut person = person;
    if person == 0 {
        let current = *(G_SCREEN_MANAGER_CURRENT_SLOT as *const i16) as isize;
        person = *((0xb74c26 + 768 * current) as *const usize);
        if person == 0 {
            return Err(true);
        }
    }
    let i = (*(person as *const i32)).wrapping_sub(*(G_STAFF_COUNT as *const i32)).wrapping_add(16);
    if i < 0 || i > (*((this + 4) as *const i32)).wrapping_sub(1) {
        return Err(false);
    }
    Ok((*(this as *const usize)).wrapping_add((42735 * i) as usize))
}

/// Whether the human manager `person` is on holiday: `human_manager_record::ON_HOLIDAY` (+0x9a01) of his record (0 out
/// of range; community name `HUMAN_MANAGER::is_on_holiday`). With no person at all, clears the mouse-button global (the
/// original shows an error box) and returns 0.
pub(crate) unsafe extern "thiscall" fn is_on_holiday(this: usize, person: usize) -> u32 {
    match human_manager_record_checked(this, person) {
        Ok(r) => read_u32(r + human_manager_record::ON_HOLIDAY),
        Err(sem_pessoa) => {
            if sem_pessoa {
                write_u32(G_MOUSE_LEFT_BUTTON_DOWN, 0);
            }
            0
        }
    }
}

/// Is the byte +0x9a05 of the person's human-manager record set? Returns 1 or 0; with no valid person, clears 0xb67a34
/// and returns 0 (the original also shows an error box). Meaning of the flag unknown.
pub(crate) unsafe extern "thiscall" fn manager_9a05(this: usize, person: usize) -> u32 {
    match human_manager_record_checked(this, person) {
        Ok(r) => (read_u8(r + human_manager_record::CONTROLS_RESERVE_TEAM) != 0) as u32,
        Err(_) => {
            write_u32(G_MOUSE_LEFT_BUTTON_DOWN, 0);
            0
        }
    }
}

/// Converts a tactical cell code (high byte = row 1/2/4/8..., low byte = column) into its bit in the formation mask,
/// using a table copied from the game; unknown codes give 0.
pub(crate) unsafe extern "stdcall" fn square_bit(code: i16) -> u32 {
    match code {
        0x1 => 0x1, 0x82 => 0x2, 0x84 => 0x40, 0x88 => 0x800, 0x90 => 0x10000, 0xa0 => 0x200000, 0xc0 => 0x4000000,
        0x102 => 0x4, 0x104 => 0x80, 0x108 => 0x1000, 0x110 => 0x20000, 0x120 => 0x400000, 0x140 => 0x8000000,
        0x202 => 0x8, 0x204 => 0x100, 0x208 => 0x2000, 0x210 => 0x40000, 0x220 => 0x800000, 0x240 => 0x10000000,
        0x402 => 0x10, 0x404 => 0x200, 0x408 => 0x4000, 0x410 => 0x80000, 0x420 => 0x1000000, 0x440 => 0x20000000,
        0x802 | 0x804 => 0x400, 0x808 => 0x8000, 0x810 => 0x100000, 0x820 => 0x2000000, 0x840 => 0x40000000,
        _ => 0,
    }
}

/// Formation: splits a position mask `m` into its zone (first set bit among 1, 2, 4 ... 0x40, written to `setor`) and
/// its side (0x80, 0x100, 0x200 (also for bit 1), 0x400, 0x800, written to `lado`). Returns 1, or 0 if either part is
/// missing (clearing the mouse-button global; the original shows an error box).
pub(crate) unsafe extern "C" fn split_mask(m: u32, setor: *mut u16, side: *mut u16) -> u32 {
    match [1u16, 2, 4, 8, 0x10, 0x20, 0x40].iter().find(|&&b| m & b as u32 != 0) {
        Some(&b) => *setor = b,
        None => {
            write_u32(G_MOUSE_LEFT_BUTTON_DOWN, 0);
            return 0;
        }
    }
    let v = if m & 0x80 != 0 {
        0x80
    } else if m & 0x100 != 0 {
        0x100
    } else if m & 0x200 != 0 || m & 1 != 0 {
        0x200
    } else if m & 0x400 != 0 {
        0x400
    } else if m & 0x800 != 0 {
        0x800
    } else {
        write_u32(G_MOUSE_LEFT_BUTTON_DOWN, 0);
        return 0;
    };
    *side = v;
    1
}

/// The given manager or, if null, the current human ([0xb74c26 + 0x300 x slot]).
pub(crate) unsafe fn manager_or_current_human(manager: usize) -> usize {
    if manager != 0 {
        return manager;
    }
    read_usize((read_i16(0xb77c7a) as i32).wrapping_mul(0x300).wrapping_add(0xb74c26) as usize)
}

/// Index of the human manager record (id - [0xae2364] + 16) if within 0..count-1, else None (original error box).
pub(crate) unsafe fn human_manager_human_manager_index(this: usize, manager: usize) -> Option<usize> {
    let k = read_i32(manager).wrapping_sub(read_i32(G_STAFF_COUNT)).wrapping_add(0x10);
    if k < 0 || k > read_i32(this + 4).wrapping_sub(1) {
        return None;
    }
    Some(k as usize)
}

/// Human manager record k (0xa6ef bytes each from [this]).
pub(crate) unsafe fn human_manager_record_at(this: usize, k: usize) -> usize {
    read_usize(this).wrapping_add(k.wrapping_mul(0xa6ef))
}

/// Returns the tactic block (`0x1ecd` bytes) of the active slot of the human manager's record.
///
/// `HUMAN_MANAGER::get_active_tactic(manager)`, called by the team selection (`0x6db500`), the formation (`0x6e0230`),
/// the match day (`0x6b4360`), the club tactic (`0x896660`) and the screens. The tactic block of the active slot
/// (signed byte at `human_manager_record::ACTIVE_TACTIC_SLOT` of the record) of the manager (null: the current human).
/// No manager (`human_manager.cpp 301`) or out of range (`313`): the error box and 0.
/// Original: `HUMAN_MANAGER::get_active_tactic` (0x5fbd00, human_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn get_active_tactic(this: usize, manager: usize) -> usize {
    let t = manager_or_current_human(manager);
    if t == 0 {
        show_error_at(HUMAN_MANAGER_CPP, 0x12d);
        return 0;
    }
    let Some(k) = human_manager_human_manager_index(this, t) else {
        show_error_at(HUMAN_MANAGER_CPP, 0x139);
        return 0;
    };
    let slot = read_u8(human_manager_record_at(this, k) + human_manager_record::ACTIVE_TACTIC_SLOT) as i8 as i32;
    read_usize(this).wrapping_add(slot.wrapping_mul(0x1ecd) as usize).wrapping_add(k.wrapping_mul(0xa6ef))
}

/// Selects the human manager's active tactic slot: 4 for the second national team, 3 with reserve in a national team, 2
/// in a national team, 1 with reserve, 0 for the first team.
///
/// `HUMAN_MANAGER::select_tactic_slot(reserve, club, manager)`, by the same callers as `0x5fbd00`. Null manager: the
/// current human (with none, nothing); null club: the manager's (`.club_job()`). The active slot
/// (`human_manager_record::ACTIVE_TACTIC_SLOT` of the record): 4 in the second national team
/// (`exe::club_is_national_team`), 3 with `reserve` in a national team (`exe::database_is_national_team`), 2 in a
/// national team, 1 with `reserve`, 0 in the first team. Out of range: the error box (`human_manager.cpp 359`) and
/// nothing else.
/// Original: `HUMAN_MANAGER::select_tactic_slot` (0x5fbe20, human_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn select_tactic_slot(this: usize, reserve: u32, club: usize, manager: usize) {
    let t = Staff(manager_or_current_human(manager));
    if t.is_null() {
        return;
    }
    let Some(k) = human_manager_human_manager_index(this, t.addr()) else {
        return show_error_at(HUMAN_MANAGER_CPP, 0x167);
    };
    let club = if club != 0 { club } else { t.club_job().addr() };
    let slot: u8 = if club != 0 && exe::club_is_national_team(club) != 0 {
        4
    } else if reserve != 0 && club != 0 && exe::database_is_national_team(club) != 0 {
        3
    } else if club != 0 && exe::database_is_national_team(club) != 0 {
        2 // with `reserva` and outside the national team the original asks again (0x53b900 twice)
    } else if reserve != 0 {
        1
    } else {
        0
    };
    write_u8(human_manager_record_at(this, k) + human_manager_record::ACTIVE_TACTIC_SLOT, slot);
}

/// The watched match (79 bytes at [this] + 0x9ad4) of human manager i.
pub(crate) unsafe fn human_manager_watched_match_record(this: usize, i: usize) -> usize {
    read_usize(this).wrapping_add(0x9ad4).wrapping_add(i.wrapping_mul(0xa6ef))
}

/// Clears (79 bytes) the watched fixture of each active human manager who may no longer watch it. Returns 1.
///
/// `HUMAN_MANAGER::clear_invalid_watched_fixtures()`: for each of the 16 human managers (the last 16 of
/// `G_STAFF_TABLE`) that is active (`.classification()` ≠ 0) and can no longer watch his watched fixture
/// (`exe::human_manager_can_watch_fixture`), it zeroes its 79 bytes.
/// Original: `HUMAN_MANAGER::clear_invalid_watched_fixtures` (0x5fe8d0, human_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn clear_invalid_watched_fixtures(this: usize) -> u32 {
    for i in 0..0x10usize {
        let p = Staff(read_usize(G_STAFF_TABLE).wrapping_add(read_usize(G_STAFF_COUNT).wrapping_sub(0x10).wrapping_add(i).wrapping_mul(staff::SIZE)));
        if p.classification() == 0 {
            continue;
        }
        let f = human_manager_watched_match_record(this, i);
        if exe::human_manager_can_watch_fixture(this, f, p) == 0 {
            core::ptr::write_bytes(f as *mut u8, 0, 79); // the match is removed
        }
    }
    1
}

/// People in the scouting requests (0x11-byte entries at [this+0x5c]) of club id.
pub(crate) unsafe fn scouting_targets_of_club(this: usize, id: u32) -> Vec<usize> {
    let mut v = Vec::new();
    let mut k = 0i32;
    while k < read_usize(this + scout_manager_fields::SCOUT_REQUEST_COUNT) as i32 {
        let e = read_usize(this + scout_manager_fields::SCOUT_REQUESTS).wrapping_add(k as usize * 0x11);
        if read_usize(e) as u32 == id { // the club’s request
            v.push(read_usize(G_STAFF_TABLE).wrapping_add(read_usize(e + 4).wrapping_mul(staff::SIZE)));
        }
        k += 1;
    }
    v
}

/// Tells whether any of the active human managers chose to watch the fixture.
///
/// 1 if any of the 16 active human managers (110-byte records in `G_STAFF_TABLE`, from `G_STAFF_COUNT` − 16,
/// `.classification()` not zero) chose to watch `fixture` (`exe::human_manager_is_watching_fixture`); otherwise 0. Null
/// fixture: the error box (`human_manager.cpp 1701`) and 0.
/// Original: `HUMAN_MANAGER::is_fixture_watched` (0x5fe420, human_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn is_fixture_watched(this: usize, fixture: usize) -> u32 {
    if fixture == 0 {
        show_error_at(HUMAN_MANAGER_CPP, 0x6a5);
        return 0;
    }
    for k in 0..16i32 {
        let i = k.wrapping_add(read_i32(G_STAFF_COUNT)).wrapping_sub(0x10);
        let h = Staff(read_usize(G_STAFF_TABLE).wrapping_add((i as isize * (staff::SIZE as isize)) as usize));
        if h.classification() != 0 && exe::human_manager_is_watching_fixture(this, fixture, h) != 0 {
            return 1;
        }
    }
    0 // nobody watches
}

/// Index of human manager (or current one) for `has_nickname`: None without human, Some(None) out of range.
pub(crate) unsafe fn human_index_for_nickname(this: usize, human: usize) -> Option<Option<usize>> {
    let h = if human != 0 {
        human
    } else {
        *((0xb74c26 + 0x300 * *(0xb77c7a as *const i16) as isize) as *const usize)
    };
    if h == 0 {
        return None;
    }
    let i = (*(h as *const i32)).wrapping_sub(*(G_STAFF_COUNT as *const i32)).wrapping_add(0x10);
    if i < 0 || i > (*((this + 4) as *const i32)).wrapping_sub(1) {
        return Some(None);
    }
    Some(Some(i as usize))
}

/// Tells whether the human manager (or the current one) gave the person a nickname, by binary search in his list.
///
/// 1 if human manager `human` (0 = the current one) gave a nickname to the person with id [`person`]: binary search
/// (`exe::crt_bsearch` with `0x601a10`, items of `0x1e` bytes) in list `human_manager_record::NICKNAMES` (count at
/// `human_manager_record::NICKNAME_COUNT`) of his record (`0xa6ef` bytes in `[this]`). Null person or human, or empty
/// list: 0. Human out of range: the error box (`human_manager.cpp 2710`) and 0.
/// Original: `HUMAN_MANAGER::has_nickname` (0x600740, human_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn has_nickname(this: usize, person: usize, human: usize) -> u32 {
    if person == 0 {
        return 0;
    }
    let i = match human_index_for_nickname(this, human) {
        None => return 0,
        Some(None) => {
            show_error_at(HUMAN_MANAGER_CPP, 0xa96);
            return 0;
        }
        Some(Some(i)) => i,
    };
    let r = read_usize(this).wrapping_add(i.wrapping_mul(0xa6ef));
    let list = read_usize(r + human_manager_record::NICKNAMES);
    // the key: the id and a 0 byte (0x601a10 only compares the id)
    let key = [read_u32(person), 0u32];
    let found = if list == 0 { 0 } else { (exe::crt_bsearch((key.as_ptr()) as usize, list, read_u32(r + human_manager_record::NICKNAME_COUNT), 0x1e, 0x601a10) != 0) as u32 };
    found // apelido
}

/// The 42735-byte record of the human manager `pessoa`, or of the current human when null; None when the original
/// routine shows its error box.
///
/// With a null `pessoa`, it is the network player of the current human's slot, [0xb74c26 + 0x300 × slot]. The humans
/// are the last 16 persons: index = id − ([0xae2364] − 16), valid from 0 to [manager+4] − 1.
pub(crate) unsafe fn human_manager_record(manager: usize, person: usize) -> Option<usize> {
    let person = if person != 0 { person } else { *((0xb74c26 + *(0xb77c7a as *const i16) as isize * 0x300) as *const usize) };
    if person == 0 {
        return None;
    }
    let d = (*(person as *const i32)).wrapping_sub(*(G_STAFF_COUNT as *const i32)).wrapping_add(0x10);
    if d < 0 || d > *((manager + 4) as *const i32) - 1 {
        return None;
    }
    Some((*(manager as *const usize) as isize + d as isize * 42735) as usize)
}

/// the clock stamp stored when the human manager went on holiday; without a person (`human_manager.cpp 1407`) or out of
/// range (`1419`), the error box and 0
/// Original: `HUMAN_MANAGER::get_holiday_stamp` (0x5fdc30, human_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn get_holiday_stamp(manager: usize, person: usize) -> u32 {
    match human_record_or_error(manager, person, 0x57f, 0x58b) {
        Some(r) => read_u32(r + human_manager_record::HOLIDAY_STAMP),
        None => 0,
    }
}

/// the address of the human manager's saved line-up (16 pairs); without a person (`human_manager.cpp 2051`) or out of
/// range (`2063`), the error box and 0
/// Original: `HUMAN_MANAGER::get_saved_lineup` (0x5fed50, human_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn get_saved_lineup(manager: usize, person: usize) -> usize {
    match human_record_or_error(manager, person, 0x803, 0x80f) {
        Some(r) => r + human_manager_record::SAVED_LINEUP,
        None => 0,
    }
}

/// the club's assistant or, without one, the highest-reputation staff member
/// Original: `human_manager_get_stand_in_manager` (0x600e90, human_manager.cpp, cdecl).
pub(crate) unsafe extern "C" fn human_manager_get_stand_in_manager(club: usize) -> usize {
    let club = Club(club);
    let auxiliar = club.assistant_manager();
    if auxiliar != 0 {
        return auxiliar;
    }
    let injury_word_0c = |p: Staff| p.non_player().current_reputation();
    let mut best = 0usize;
    for k in 0..5 {
        let c = Staff(club.coaches(k));
        if c.is_null() || c.non_player().is_null() {
            continue;
        }
        if best == 0 || injury_word_0c(c) > injury_word_0c(Staff(best)) {
            best = c.addr();
        }
    }
    best
}

/// Tells whether the fixture is the one the human manager chose to watch.
///
/// Whether `fixture` is the one the human chose to watch: his record (the copy of the watched fixture at
/// `human_manager_record::WATCHED_FIXTURE`..) with the same `.time_slice()`, dates (`.day()`, `.year()`), competition
/// (`.comp_id()`), `.round_number()` and both sides (`.home_club_id()`, `.away_club_id()`). Null fixture
/// (`human_manager.cpp 1646`) or human out of range (`1668`): the error box and 0; no human at all: 0.
/// Original: `HUMAN_MANAGER::is_watching_fixture` (0x5fe290, human_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn is_watching_fixture(this: usize, fixture: usize, human: usize) -> u32 {
    let fixture = Fixture(fixture);
    if fixture.is_null() {
        show_error_at(HUMAN_MANAGER_CPP, 0x66e);
        return 0;
    }
    let r = match formation_watched_match_record(this, human) {
        Err(()) => {
            show_error_at(HUMAN_MANAGER_CPP, 0x684);
            return 0;
        }
        Ok(0) => return 0,
        Ok(r) => r,
    };
    let same = fixture.time_slice() == read_u8(r + human_manager_record::WATCHED_FIXTURE_TIME_SLICE)
        && fixture.day() == read_u16(r + human_manager_record::WATCHED_FIXTURE_DAY)
        && fixture.year() == read_u16(r + human_manager_record::WATCHED_FIXTURE_YEAR)
        && (fixture.comp_id() as u32) == read_u32(r + human_manager_record::WATCHED_FIXTURE)
        && (fixture.round_number() as u16) == read_u16(r + human_manager_record::WATCHED_FIXTURE_ROUND_NUMBER)
        && (fixture.home_club_id() as u32) == read_u32(r + human_manager_record::WATCHED_FIXTURE_HOME_CLUB_ID)
        && (fixture.away_club_id() as u32) == read_u32(r + human_manager_record::WATCHED_FIXTURE_AWAY_CLUB_ID);
    if same { 1 } else { 0 } // another match
}

/// Tells whether the human may watch the fixture: 1 when the fixture has a negative `.home_goals()` and neither it nor
/// the fixtures of that day (in each key-nation group) have a club of the human; otherwise 0.
///
/// `HUMAN_MANAGER::can_watch_fixture(fixture, human)`: the human (or, if null, the one of the current screen
/// `G_SCREEN_RECORDS_MANAGER` + 0x300 × `G_SCREEN_MANAGER_CURRENT_SLOT`) can watch the fixture if it has a negative
/// `.home_goals()`, neither of the two clubs (`fixture::HOME_CLUB`, `fixture::AWAY_CLUB`, with flags
/// `fixture::HOME_SIDE_MARK`, `fixture::AWAY_SIDE_MARK`) is his (`manager_manager_is_human_club`) and, in each group of
/// the key nations (`G_KEY_NATION_ACTIVE_COUNT`), no fixture in the list of its day (date `.year()`/`.day()`, time slot
/// `.time_slice()`; `FN_FIX_MAN_GET_FIXTURE_LIST_FOR_DATE`) has a club of his.
///
/// Null fixture: the "Error" box (`0x707`) and 0. Called by the clean-up of watched fixtures (`0x5fe8d0`) and by the
/// choice of the fixture (`0x5fe500`).
/// Original: `HUMAN_MANAGER::can_watch_fixture` (0x5fe700, human_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn can_watch_fixture(_this: usize, fixture: usize, human: usize) -> u32 {
    let fixture = Fixture(fixture);
    if fixture.is_null() {
        show_error_at(HUMAN_MANAGER_CPP, 0x707);
        return 0;
    }
    let mut human = human;
    if human == 0 {
        human = read_usize(G_SCREEN_RECORDS_MANAGER.wrapping_add((read_i16(G_SCREEN_MANAGER_CURRENT_SLOT) as isize as usize).wrapping_mul(0x300)));
        if human == 0 {
            return 0;
        }
    }
    if (fixture.home_goals() as u8) as i8 > -1 {
        return 0;
    }
    let dele = |p: usize| manager_manager_is_human_club(read_usize(p + fixture::HOME_CLUB), read_u8(p + fixture::HOME_SIDE_MARK), human) != 0
        || manager_manager_is_human_club(read_usize(p + fixture::AWAY_CLUB), read_u8(p + fixture::AWAY_SIDE_MARK), human) != 0;
    if dele(fixture.addr()) {
        return 0;
    }
    let list_of: unsafe extern "stdcall" fn(usize, u32, u32) -> usize = core::mem::transmute(FN_FIX_MAN_GET_FIXTURE_LIST_FOR_DATE);
    let mut group = 0u8;
    while (group as i8) < read_u8(G_KEY_NATION_ACTIVE_COUNT) as i8 {
        let mut d = [0u8; 8];
        let data = exe::new_date(d.as_mut_ptr() as usize, (fixture.day() as i16) as u16 as u32, (fixture.year() as i16) as u16 as u32);
        // simplification: the original pushes the group as a whole word (the upper bytes are stack leftover); 0x5ae6a0
        // passes the type (char) on and 0x5abf10 reads only the byte.
        let list = list_of(data, fixture.time_slice() as u32, group as u32);
        if list != 0 {
            write_u32(list + llist::CURSOR, read_usize(list + 2) as u32);
            let mut p = exe::llist_get_next(list);
            while p != 0 {
                if dele(p) {
                    return 0;
                }
                p = exe::llist_get_next(list);
            }
        }
        group = group.wrapping_add(1);
    }
    1
}

/// Removes the person's nickname from every human manager: in each one, finds the nickname (30 bytes), pulls the next
/// ones up, blanks the last one and lowers the count; then sorts the last manager's array.
///
/// `HUMAN_MANAGER::remove_nickname_from_all(id)`: in each non-null human manager (`[this]`, `[this+4]` records of
/// `0xa6ef` bytes; counter in a signed byte), with no nickname array (`human_manager_record::NICKNAMES`) it exits for
/// good; otherwise it searches (bsearch `crt_bsearch` with `0x601a10`, which reads only the id at `+0`; the key has
/// byte `+4` zeroed and the rest undefined, the port uses zero) for the nickname of person `*id` among the
/// `human_manager_record::NICKNAME_COUNT` 30-byte ones; if found: pulls the following ones up one place, the last one
/// gets id −1 and `+4` = 0 and the count goes down.
///
/// At the end it re-sorts (qsort, `media_crt_qsort`) only the array of the last manager seen (with no managers, `id`
/// stands in for the manager, as in the original).
/// Original: `HUMAN_MANAGER::remove_nickname_from_all` (0x5fff30, human_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn remove_nickname_from_all(this: usize, id: usize) {
    if id == 0 {
        return;
    }
    let mut last = id;
    if read_u32(this + 4) as i32 > 0 {
        let mut c = 0i8;
        loop {
            let g = (read_u32(this) as usize).wrapping_add((c as i32 as usize).wrapping_mul(0xa6ef));
            last = g;
            if g != 0 {
                if read_u32(g + human_manager_record::NICKNAMES) == 0 {
                    return;
                }
                let mut key = [0u8; 0x1e];
                key[..4].copy_from_slice(&read_u32(id).to_le_bytes());
                let array = read_u32(g + human_manager_record::NICKNAMES) as usize;
                let s = crt_bsearch(key.as_ptr() as usize, array, read_u32(g + human_manager_record::NICKNAME_COUNT), 0x1e, 0x601a10);
                if s != 0 {
                    let mut k = ((s.wrapping_sub(array) as u32 as u64 * 0x88888889) >> 36) as i32;
                    while k < read_u32(g + human_manager_record::NICKNAME_COUNT) as i32 - 1 {
                        let r = (read_u32(g + human_manager_record::NICKNAMES) as usize).wrapping_add(k as usize * 30);
                        core::ptr::copy((r + 30) as *const u8, r as *mut u8, 30); // o seguinte um lugar acima
                        k += 1;
                    }
                    let n = read_u32(g + human_manager_record::NICKNAME_COUNT) as usize;
                    let end = (read_u32(g + human_manager_record::NICKNAMES) as usize).wrapping_add(n.wrapping_mul(30));
                    write_u8(end - 0x1a, 0);
                    write_u32(end - 0x1e, u32::MAX);
                    write_u32(g + human_manager_record::NICKNAME_COUNT, (n as u32).wrapping_sub(1));
                }
            }
            c = c.wrapping_add(1);
            if c as i32 >= read_u32(this + 4) as i32 {
                break;
            }
        }
    }
    media_crt_qsort(read_u32(last + human_manager_record::NICKNAMES) as usize, read_u32(last + human_manager_record::NICKNAME_COUNT) as i32, 0x1e, 0x601a10);
}

/// Tells whether the current human manager runs the club (or, for second national teams, the nation's main team).
///
/// Does the current human manager run `club` (or, for second national teams, the nation's main national team,
/// `exe::database_get_national_team`)? He must be the club's manager (`club::MANAGER`); without `any`, he must not have
/// flags `human_manager_record::COMPUTER_CONTROLLED` (`exe::human_manager_is_computer_controlled`) or
/// `human_manager_record::ON_HOLIDAY` in the human record `G_HUMAN_MANAGER`; and then it is enough that `force` is set,
/// that the club is a national team (`exe::database_is_national_team`) or flag
/// `human_manager_record::CONTROLS_RESERVE_TEAM` (`exe::human_manager_controls_reserve_team`). Null club (also the nation's
/// national team when repeating): the error box (`human_manager.cpp 2879`) and 0.
/// Original: `human_runs_club` (0x600c90, human_manager.cpp, cdecl).
pub(crate) unsafe extern "C" fn human_runs_club(club: usize, any: u32, force: i8) -> u32 {
    let mut c = club;
    loop {
        if c == 0 {
            show_error_at(HUMAN_MANAGER_CPP, 0xb3f);
            return 0;
        }
        let team = read_i16(G_SCREEN_MANAGER_CURRENT_SLOT) as isize;
        let human = read_usize((0xb74c26 + team * 0x300) as usize);
        let manager = read_usize(c + club::MANAGER);
        'proximo: {
            if manager == 0 || human != manager {
                break 'proximo;
            }
            let humanos = read_usize(G_HUMAN_MANAGER);
            if any == 0 {
                if exe::human_manager_is_computer_controlled(humanos, human) != 0 {
                    break 'proximo;
                }
                let i = read_i32(human).wrapping_sub(read_i32(G_STAFF_COUNT)).wrapping_add(0x10);
                if i >= 0
                    && i <= read_i32(humanos + 4).wrapping_sub(1)
                    && read_u32(read_usize(humanos) + i as usize * 0xa6ef + human_manager_record::ON_HOLIDAY) != 0
                {
                    break 'proximo;
                }
            }
            if force != 0 || exe::database_is_national_team(c) != 0 || exe::human_manager_controls_reserve_team(humanos, human) != 0 {
                covered!("human runs the club");
                return 1;
            }
        }
        if exe::club_is_national_team(c) == 0 {
            return 0;
        }
        c = exe::database_get_national_team(read_usize(c + club::NATION));
    }
}

/// Stores `value` at `human_manager_record::HOLIDAY_STAMP` of the human manager record (`0xa6ef` bytes). Returns 1.
///
/// Writes `value` at `human_manager_record::HOLIDAY_STAMP` of the record of human manager `manager` (without one, the
/// current one at `[0xb74c26 + 0x300 × G_SCREEN_MANAGER_CURRENT_SLOT]`) among the humans `t` (`[t]`, `0xa6ef` bytes
/// each; the index is id − `G_STAFF_COUNT` + 16, up to `[t+4]` − 1). No manager (`human_manager.cpp 1446`) or index out of
/// range (`1458`): the error box and 0.
/// Original: `set_human_field` (0x5fdd30, human_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn set_human_field(t: usize, value: u32, manager: *const i32) -> u32 {
    let mut p = manager;
    if p.is_null() {
        let team = read_i16(G_SCREEN_MANAGER_CURRENT_SLOT) as isize;
        p = core::ptr::read_unaligned((0xb74c26 + team * 0x300) as usize as *const *const i32);
    }
    if p.is_null() {
        show_error_at(HUMAN_MANAGER_CPP, 0x5a6);
        return 0;
    }
    let i = (*p).wrapping_sub(read_i32(G_STAFF_COUNT)).wrapping_add(0x10);
    if i < 0 || i > read_i32(t + 4).wrapping_sub(1) {
        show_error_at(HUMAN_MANAGER_CPP, 0x5b2);
        return 0;
    }
    covered!("human data saved");
    write_u32(read_usize(t) + i as usize * 0xa6ef + human_manager_record::HOLIDAY_STAMP, value);
    1
}

/// Turns the human manager's holiday on or off, keeping the count of humans on holiday; when turning it on, answers
/// pending news.
///
/// `HUMAN_MANAGER::set_on_holiday(holiday, manager)`: with no manager, the current human (`G_SCREEN_RECORDS_MANAGER` +
/// 0x300 × `G_SCREEN_MANAGER_CURRENT_SLOT`); none: the box of line `0x41c`. The manager's index (id − `G_STAFF_COUNT` +
/// 16) outside 0..`[this+4]`: the box of line `0x428`. The holiday flag (`+0x9a01` of the `0xa6ef`-byte record in
/// `[this]`) becomes `holiday`, with the count of humans on holiday (`human_manager_fields::HOLIDAY_COUNT`) going up
/// when turned on and down when turned off; when turned on, the manager's pending news with the club
/// (`staff::CLUB_JOB`) and with the national team (`staff::NATIONAL_JOB`) are answered (`exe::news_auto_respond_all`);
/// with the day in `G_MATCH_DAY`, the day's interest (`exe::match_day_refresh_human_interest_flags`).
/// Original: `set_on_holiday` (0x5fd2f0, human_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn set_on_holiday(this: usize, holiday: u32, manager: usize) {
    let mut t = manager;
    if t == 0 {
        t = read_usize(G_SCREEN_RECORDS_MANAGER + 0x300 * (read_i16(G_SCREEN_MANAGER_CURRENT_SLOT) as isize as usize));
        if t == 0 {
            show_error_at(HUMAN_MANAGER_CPP, 0x41c);
            return;
        }
    }
    let i = (read_usize(t) as i32).wrapping_sub(read_usize(G_STAFF_COUNT) as i32).wrapping_add(0x10);
    if i < 0 || i > (read_usize(this + 4) as i32).wrapping_sub(1) {
        show_error_at(HUMAN_MANAGER_CPP, 0x428);
        return;
    }
    let mark = read_usize(this).wrapping_add((i as usize).wrapping_mul(0xa6ef)).wrapping_add(0x9a01);
    let count = (this + human_manager_fields::HOLIDAY_COUNT) as *mut i32;
    let before = read_usize(mark);
    if holiday != 0 {
        if before == 0 {
            *count = (*count).wrapping_add(1);
        }
    } else if before != 0 {
        *count = (*count).wrapping_sub(1);
    }
    write_u32(mark, holiday);
    covered!("cpy_13 human on holiday");
    if holiday != 0 {
        if read_usize(t + staff::CLUB_JOB) != 0 {
            exe::news_auto_respond_all(read_usize(G_NEWS), t, read_usize(t + staff::CLUB_JOB));
        }
        if read_usize(t + staff::NATIONAL_JOB) != 0 {
            exe::news_auto_respond_all(read_usize(G_NEWS), t, read_usize(t + staff::NATIONAL_JOB));
        }
    }
    let day = read_usize(G_MATCH_DAY);
    if day != 0 {
        exe::match_day_refresh_human_interest_flags(day);
    }
}

/// Writes every human manager record and the counts into the `human_manager.dat` item of a saved game; returns 1, or 0
/// after an error.
///
/// `HUMAN_MANAGER::save(save)`: no container: the "Error" box (human_manager.cpp line 0x916) and 0. Opens
/// `human_manager.dat` for writing (`exe::zopen`; failing: the box, line 0x91e, and 0). Writes the record count (+4;
/// failing: line 0x925, the item closed, 0). For each record (0xa6ef bytes from [this]), unchecked: the first two
/// tactic slots (2 × 0x1ecd), `human_manager_record::ON_HOLIDAY` (4), the dword at +0x9a05 (the two option bytes
/// `CONTROLS_RESERVE_TEAM`, `CONTROLS_ALL_NATIONAL_TEAMS` and two more), the draft contract (+0x9a09, 0x50), the two
/// offer pointers (+0x9a59, +0x9a5d), the dword +0x9a61, `HOLIDAY_STAMP`, `ACTIVE_TACTIC_SLOT` (1), the password
/// (+0x9a6a, 0x32) and its typed entry (+0x9a9c, 0x32), `COMPUTER_CONTROLLED`, the commentary speed (+0x9ad2, 2), the
/// watched fixture (`WATCHED_FIXTURE`, 0x4f), three folder paths, the first two with their four recent files
/// (+0x9ba8, 0x104; +0x9cac, 0x410; +0xa0bc, 0x104; +0xa1c0, 0x410; +0xa5d0, 0x104), the squad view (+0xa6d4, 0xf), the
/// five `HOLIDAY_OPTIONS`, the 16 `SAVED_LINEUP` pairs (8 bytes each), `NICKNAME_COUNT` and the 30-byte `NICKNAMES`.
/// Then the dwords +8 (line 0x94d) and +0xc (line 0x955), each failing with the item closed and 0; at the end, for each
/// record, the last three tactic slots (3 × 0x1ecd from slot 2, +0x3d9a), the item closed, 1.
/// Original: `HUMAN_MANAGER::save` (0x5ff9e0, human_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn human_manager_save(this: usize, save: usize) -> u32 {
    const FILE: usize = HUMAN_MANAGER_CPP; // "...\human_manager.cpp"
    if save == 0 {
        show_error_at(FILE, 0x916);
        return 0;
    }
    let mut z = exe::zopen(save, HUMAN_MANAGER_DAT, 1, 0x16, 4); // "human_manager.dat"
    if z == 0 {
        show_error_at(FILE, 0x91e);
        return 0;
    }
    let failed = |z: &mut usize, row: u32| {
        show_error_at(FILE, row);
        exe::zclose(z);
        0
    };
    if exe::zwrite(this + 4, 4, 1, z) != 1 {
        return failed(&mut z, 0x925);
    }
    covered!("sx12_5 human manager save");
    // (offset in the record, item size, item count), in the original's order
    const FIELDS: [(usize, u32, u32); 23] = [
        (0, 0x1ecd, 2), // the first two tactic slots
        (human_manager_record::ON_HOLIDAY, 4, 1),
        (human_manager_record::CONTROLS_RESERVE_TEAM, 4, 1), // the option bytes
        (0x9a09, 0x50, 1), // the draft contract
        (0x9a59, 4, 1), // the bid offer
        (0x9a5d, 4, 1), // the offer to confirm
        (0x9a61, 4, 1),
        (human_manager_record::HOLIDAY_STAMP, 4, 1),
        (human_manager_record::ACTIVE_TACTIC_SLOT, 1, 1),
        (0x9a6a, 1, 0x32), // the password
        (0x9a9c, 1, 0x32), // the typed password
        (human_manager_record::COMPUTER_CONTROLLED, 4, 1),
        (0x9ad2, 2, 1), // the commentary speed
        (human_manager_record::WATCHED_FIXTURE, 0x4f, 1),
        (0x9ba8, 1, 0x104), // a folder path
        (0x9cac, 1, 0x410), // its four recent files
        (0xa0bc, 1, 0x104), // a folder path
        (0xa1c0, 1, 0x410), // its four recent files
        (0xa5d0, 1, 0x104), // a folder path
        (0xa6d4, 0xf, 1), // the squad view
        (human_manager_record::HOLIDAY_OPTIONS, 1, 5),
        (human_manager_record::SAVED_LINEUP, 8, 0x10),
        (human_manager_record::NICKNAME_COUNT, 4, 1),
    ];
    for k in 0..read_i32(this + 4).max(0) as usize {
        let record = human_manager_record_at(this, k);
        for &(at, size, n) in FIELDS.iter() {
            exe::zwrite(record + at, size, n, z); // sx12_5: the record's fields
        }
        exe::zwrite(read_usize(record + human_manager_record::NICKNAMES), 0x1e, read_u32(record + human_manager_record::NICKNAME_COUNT), z);
    }
    if exe::zwrite(this + 8, 4, 1, z) != 1 {
        return failed(&mut z, 0x94d);
    }
    if exe::zwrite(this + human_manager_fields::HOLIDAY_COUNT, 4, 1, z) != 1 {
        return failed(&mut z, 0x955);
    }
    for k in 0..read_i32(this + 4).max(0) as usize {
        exe::zwrite(human_manager_record_at(this, k) + 2 * 0x1ecd, 0x1ecd, 3, z); // the last three tactic slots
    }
    exe::zclose(&mut z);
    1
}

/// Comparer for `human_manager_save`: only the original runs (the save container); proven by the save proof.
pub(crate) unsafe extern "thiscall" fn compare_human_manager_save(this: usize, save: usize) -> u32 {
    original_fn::<unsafe extern "thiscall" fn(usize, usize) -> u32>(IDX_HUMAN_MANAGER_SAVE)(this, save)
}

/// Resets a human manager's record to the defaults of a new manager; returns 1, or 0 after the "Error" box.
///
/// `HUMAN_MANAGER::reset_human_record(manager)`: null manager: the current human (`manager_or_current_human`); none:
/// the box (human_manager.cpp line 0xae); index out of range (`human_manager_human_manager_index`): line 0xba. It builds
/// the four folder paths "tactics", "search", "training" and "print" (0x90bea0) and, in each of the five tactic slots,
/// the preset tactic 0 (`exe::tactics_get_tactic_block`) with the screen state cleared, the tactics folder and no
/// recent files (`reset_tactic_slot`). A manager under computer control (`human_manager_record::COMPUTER_CONTROLLED`)
/// lowers the count at +8, one on holiday (`human_manager_record::ON_HOLIDAY`) the count at +0xc; the two pending offers
/// (+0x9a59, +0x9a5d) are destroyed (`drop_record_offer`). Then: not on holiday, Control Reserve Team off, the draft
/// contract (+0x9a09) a new `STAFF_CONTRACT` (copied field by field, the two dates by `exe::date_operator_3d`), no
/// offers, the dword +0x9a61 and `HOLIDAY_STAMP` 0, tactic slot 0, empty password and typed password, not under
/// computer control, the commentary speed 0x7d (Slow), no watched fixture (79 bytes), the search folder (+0x9ba8),
/// the training folder (+0xa0bc) and the print folder (+0xa5d0) with no recent files, the default squad view (+0xa6d4)
/// and no nicknames (+0xa6e3, +0xa6e7, `NICKNAME_COUNT`). The nickname array is dropped without being freed (a leak
/// when the record had nicknames).
/// Original: `HUMAN_MANAGER::reset_human_record` (0x5fb810, human_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn reset_human_record(this: usize, manager: usize) -> u32 {
    let mut contract = [0u8; 0x50];
    exe::new_staff_contract(contract.as_mut_ptr() as usize);
    let mut view = [0u8; 0xf];
    let defaults: unsafe extern "thiscall" fn(*mut u8) -> usize = core::mem::transmute(FN_SQUAD_VIEW_SETTINGS_DEFAULTS);
    defaults(view.as_mut_ptr());
    let m = manager_or_current_human(manager);
    if m == 0 {
        show_error_at(HUMAN_MANAGER_CPP, 0xae); // "...\human_manager.cpp"
        return 0;
    }
    let Some(k) = human_manager_human_manager_index(this, m) else {
        show_error_at(HUMAN_MANAGER_CPP, 0xba);
        return 0;
    };
    let record = human_manager_record_at(this, k);
    let folder = |name: usize| {
        let mut path = [0u8; 0x104];
        let build: unsafe extern "C" fn(usize, *mut u8) -> u32 = core::mem::transmute(FN_UTILS_BUILD_FOLDER_PATH);
        build(name, path.as_mut_ptr());
        path
    };
    let tactics = folder(HUMAN_MANAGER_TACTICS_FOLDER); // "tactics"
    let search = folder(HUMAN_MANAGER_SEARCH_FOLDER); // "search"
    let training = folder(0x9898f4); // "training"
    let print = folder(HUMAN_MANAGER_PRINT_FOLDER); // "print"
    for k in 0..5 {
        reset_tactic_slot(record + k * 0x1ecd, &tactics);
    }
    covered!("sx12_6 reset human record");
    if read_u32(record + human_manager_record::COMPUTER_CONTROLLED) != 0 {
        write_u32(this + 8, read_u32(this + 8).wrapping_sub(1));
    }
    if read_u32(record + human_manager_record::ON_HOLIDAY) != 0 {
        write_u32(this + human_manager_fields::HOLIDAY_COUNT, read_u32(this + human_manager_fields::HOLIDAY_COUNT).wrapping_sub(1));
    }
    drop_record_offer(record + human_manager_record::BID_OFFER);
    drop_record_offer(record + human_manager_record::CONFIRM_OFFER);
    write_u32(record + human_manager_record::ON_HOLIDAY, 0);
    write_u8(record + human_manager_record::CONTROLS_RESERVE_TEAM, 0);
    let draft = Contract(record + human_manager_record::DRAFT_CONTRACT); // the draft contract
    let c = Contract(contract.as_ptr() as usize);
    core::ptr::copy_nonoverlapping(c.addr() as *const u8, draft.addr() as *mut u8, 0x25);
    let mut t = [0u8; 8];
    exe::date_operator_3d(draft.addr() + contract::DATE_STARTED, t.as_mut_ptr() as usize, c.addr() + contract::DATE_STARTED);
    exe::date_operator_3d(draft.addr() + contract::CONTRACT_EXPIRES, t.as_mut_ptr() as usize, c.addr() + contract::CONTRACT_EXPIRES);
    core::ptr::copy_nonoverlapping((c.addr() + contract::CONTRACT_TYPE) as *const u8, (draft.addr() + contract::CONTRACT_TYPE) as *mut u8, 0x1b);
    for at in [0x9a59, 0x9a5d, 0x9a61, human_manager_record::HOLIDAY_STAMP] {
        write_u32(record + at, 0);
    }
    write_u8(record + human_manager_record::ACTIVE_TACTIC_SLOT, 0);
    write_u8(record + human_manager_record::PASSWORD, 0); // the password
    write_u8(record + human_manager_record::PASSWORD_ENTRY, 0); // the typed password
    write_u32(record + human_manager_record::COMPUTER_CONTROLLED, 0);
    write_u16(record + human_manager_record::COMMENTARY_SPEED, 0x7d); // sx12_6: the commentary speed, Slow
    core::ptr::write_bytes((record + human_manager_record::WATCHED_FIXTURE) as *mut u8, 0, 0x4f);
    for (at, path) in [(0x9ba8, &search), (0xa0bc, &training)] {
        exe::at_9466d0(record + at, path.as_ptr(), 0x104);
        write_u8(record + at + 0x103, 0);
        core::ptr::write_bytes((record + at + 0x104) as *mut u8, 0, 0x410); // no recent files
    }
    exe::at_9466d0(record + human_manager_record::PRINT_FOLDER, print.as_ptr(), 0x104);
    write_u8(record + 0xa6d3, 0);
    core::ptr::copy_nonoverlapping(view.as_ptr(), (record + human_manager_record::SQUAD_VIEW_SETTINGS) as *mut u8, 0xf); // the squad view
    write_u32(record + human_manager_record::NICKNAMES, 0);
    write_u32(record + human_manager_record::NICKNAME_CAPACITY, 0);
    write_u32(record + human_manager_record::NICKNAME_COUNT, 0);
    let sheet = Staff(m).non_player();
    if (on(Opt::ManagerSkillGrows)) && !sheet.is_null() {
        write_u16(sheet.addr() + non_player::CURRENT_ABILITY, 1);
        write_u16(sheet.addr() + non_player::POTENTIAL_ABILITY, 200);
    }
    1
}

/// By the option, once per match started in the first slice of a day: the ability of each human manager (the last 16
/// people) moves one step towards the average of his reputations on the scale of 1 to 200, never past his potential.
pub(crate) unsafe fn grow_human_managers() {
    if !(on(Opt::ManagerSkillGrows)) || read_u8(G_CURRENT_DAY_SLICE) != 0 {
        return;
    }
    for n in 0..0x10 {
        let sheet = staff_at(read_i32(G_STAFF_COUNT) as isize - n - 1).non_player();
        if sheet.is_null() {
            continue;
        }
        let at = |field: usize| read_u16(sheet.addr() + field);
        let sum = at(non_player::HOME_REPUTATION).wrapping_add(at(non_player::CURRENT_REPUTATION)).wrapping_add(at(non_player::WORLD_REPUTATION));
        let ability = at(non_player::CURRENT_ABILITY);
        let next = match ((sum as u32 + 0x60) >> 7).cmp(&(ability as u32)) {
            core::cmp::Ordering::Equal => continue,
            core::cmp::Ordering::Greater => ability + 1,
            core::cmp::Ordering::Less => ability - 1,
        };
        if next < at(non_player::POTENTIAL_ABILITY) {
            write_u16(sheet.addr() + non_player::CURRENT_ABILITY, next);
        }
    }
}

/// Comparer for `reset_human_record`: the whole record (0xa6ef bytes) and the two counts (+8, +0xc), side by side. With
/// an offer to destroy or the "Error" box, only the original runs.
pub(crate) unsafe extern "thiscall" fn compare_reset_human_record(this: usize, manager: usize) -> u32 {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize) -> u32>(IDX_RESET_HUMAN_RECORD);
    let m = manager_or_current_human(manager);
    let Some(k) = (if m != 0 { human_manager_human_manager_index(this, m) } else { None }) else {
        return o(this, manager);
    };
    let record = human_manager_record_at(this, k);
    if read_usize(record + human_manager_record::BID_OFFER) != 0 || read_usize(record + human_manager_record::CONFIRM_OFFER) != 0 {
        covered!("sx12_6 reset with offers only in the original");
        return o(this, manager);
    }
    // the draft contract (+0x9a09, 0x50 bytes) is left out: STAFF_CONTRACT::STAFF_CONTRACT (0x85e410) sets only a few
    // fields (+4, +8, the dates, +0x3b, +0x40, +0x45, +0x49..+0x4e) and the original copies the rest of that local, stack
    // leftovers, into the record (DEFEITOS_DO_ORIGINAL); the copy starts from a zeroed contract
    let regions = [(record, 0x9a09), (record + human_manager_record::BID_OFFER, 0xa6ef - 0x9a59), (this + 8, 8)];
    let (r, n, equal, mo, mr) = crate::comparison::side_by_side(&regions, || o(this, manager), || reset_human_record(this, manager));
    SCOREBOARD.record(equal && r == n, || format!("HUMAN_MANAGER::reset_human_record(record {}) original {} rust {}: {:?}", k, r, n, first_differences(&mo, &mr)));
    r
}

/// Resets one tactic slot of a human record (0x1ecd bytes at `slot`): the preset tactic 0, the cleared screen state, the
/// tactics folder and no recent files.
pub(crate) unsafe fn reset_tactic_slot(slot: usize, tactics_folder: &[u8; 0x104]) {
    let preset = exe::tactics_get_tactic_block(read_usize(G_TACTICS), 0, 0);
    core::ptr::copy_nonoverlapping(preset as *const u8, slot as *mut u8, 0x18e3); // the preset tactic
    for at in [0x18e3, 0x18e5, 0x18e7, 0x18e9] {
        write_u16(slot + at, 0); // the zone selections
    }
    write_u8(slot + human_tactic_slot::VIEW_MODE, 1); // the view mode: overview
    write_u8(slot + human_tactic_slot::PREV_VIEW_MODE, 1); // the previous view mode
    write_u32(slot + human_tactic_slot::SHOW_RUNS, 0); // Show Runs off
    exe::at_9466d0(slot + human_tactic_slot::TACTICS_FOLDER, tactics_folder.as_ptr(), 0x104); // strncpy: the tactics folder
    write_u8(slot + 0x19f4, 0);
    core::ptr::write_bytes((slot + human_tactic_slot::RECENT_TACTICS_FILES) as *mut u8, 0, 0x410); // no recent files
    core::ptr::write_bytes((slot + human_tactic_slot::SQUAD_NUMBERS) as *mut u8, 0xff, 0xc8); // 50 empty entries (-1)
}

/// Destroys a pending transfer offer of the record (the pointer at `at`): clears its first dword, then the offer's
/// destructor and `operator delete`.
pub(crate) unsafe fn drop_record_offer(at: usize) {
    if read_usize(at) == 0 {
        return;
    }
    write_u32(read_usize(at), 0);
    let offer = read_usize(at);
    if offer != 0 {
        exe::drop_transfer_offer(offer);
        exe::crt_operator_delete(offer);
    }
}

/// Fills the 15-byte squad view settings block with its defaults (`SQUAD_VIEW_SETTINGS` constructor, thiscall).
pub(crate) const FN_SQUAD_VIEW_SETTINGS_DEFAULTS: usize = 0x487810;

/// Builds the path of a game folder ("tactics", "search", ...) into a 0x104-byte buffer, creating the folder (cdecl).
pub(crate) const FN_UTILS_BUILD_FOLDER_PATH: usize = 0x90bea0;

/// Reads the human manager table from the `human_manager.dat` item of a saved game; returns 1, or 0 after an error.
///
/// `HUMAN_MANAGER::load(save)`: no container: the "Error" box (human_manager.cpp line 0x828) and 0; the item not
/// opened: line 0x830 and 0. The record count (`human_manager_fields::RECORD_COUNT`; failing: 0x837, the item closed,
/// 0) and the records (`operator new` of count x 0xa6ef + 4, the count first, `HUMAN_RECORD` constructors; none:
/// 0x840, closed, 0). For each record: the first two tactic slots (older than data version 0x3e021: each in the old
/// layout, `read_old_tactic_slot`), each with a team instruction word (+0x584) below 0x8000 given 0x20000
/// (`Formation::set_team_instruction`); the fields of `HUMAN_RECORD_SAVED_FIELDS` (unchecked); the 16 saved lineup
/// pairs (older than 0x3e005: 16 players, each with position -1); the nickname count (`NICKNAME_COUNT`, failing:
/// 0x892 and 0 with the item left open), the capacity (+0xa6e7) = it and, when not zero, the 30-byte nicknames
/// (`malloc`, 0x8a2; read, 0x8aa; both 0 with the item left open), otherwise no array. Then for each record: the two
/// offers cleared and, with a watched fixture's competition (+0x9ae8), its pointers rebuilt from the stored indices:
/// competition (`G_CLUB_COMP_TABLE` + [+0x9ad4] x 0x6b), the two clubs (+0x9af0, +0x9af4 from +0x9ae0, +0x9ae4,
/// `G_CLUB_TABLE`) and the stadium (+0x9aec from +0x9ad8, `G_STADIUM_TABLE`). Older than 0x3e001: the byte +0x59 of
/// the 16 human manager staff rows = 20. The dwords +8 (0x8d1) and `human_manager_fields::HOLIDAY_COUNT` (0x8d9), each
/// failing with the item closed and 0; for each record the last three tactic slots (old layout: `read_old_tactic_slot`
/// from the first buffer). The item closed, 1. Defects of the original: the three errors of the nicknames leave the
/// item open; the old [this] table is not freed.
/// Original: `HUMAN_MANAGER::load` (0x5fee50, human_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn human_manager_load(this: usize, save: usize) -> u32 {
    const FILE: usize = HUMAN_MANAGER_CPP; // "...\human_manager.cpp"
    if save == 0 {
        show_error_at(FILE, 0x828);
        return 0;
    }
    let mut z = exe::zopen(save, HUMAN_MANAGER_DAT, 0, 0x16, 4); // "human_manager.dat"
    if z == 0 {
        show_error_at(FILE, 0x830);
        return 0;
    }
    let failed = |z: &mut usize, row: u32| {
        show_error_at(FILE, row);
        exe::zclose(z);
        0
    };
    if exe::zread(this + human_manager_fields::RECORD_COUNT, 4, 1, z) != 1 {
        return failed(&mut z, 0x837);
    }
    let count = read_u32(this + human_manager_fields::RECORD_COUNT);
    let block = exe::crt_operator_new(count.wrapping_mul(0xa6ef).wrapping_add(4));
    let records = if block != 0 {
        write_u32(block, count);
        exe::crt_vector_constructor_iterator(block + 4, 0xa6ef, count, 0x5fb690usize, 0x5fb700usize); // HUMAN_RECORD: 0xa6ef bytes, constructor, destructor
        block + 4
    } else {
        0
    };
    write_usize(this, records);
    if records == 0 {
        return failed(&mut z, 0x840);
    }
    let record_count = || read_i32(this + human_manager_fields::RECORD_COUNT).max(0) as usize;
    for i in 0..record_count() {
        let record = human_manager_record_at(this, i);
        if saved_data_version() < 0x3e021 {
            covered!("sx12b_4 human tactics of an old save");
            for k in 0..2 {
                read_old_tactic_slot(z, k, record + k * 0x1ecd, k);
            }
        } else {
            exe::zread(record, 0x1ecd, 2, z);
        }
        for k in 0..2 {
            if read_i32(record + k * 0x1ecd + formation_fields::FLAGS) < 0x8000 { // sx12b_4: +0x584, the team instruction word
                exe::formation_set_team_instruction(record + k * 0x1ecd, 0x20000);
            }
        }
        for (field, size, n) in HUMAN_RECORD_SAVED_FIELDS {
            exe::zread(record + field, size, n, z);
        }
        if saved_data_version() < 0x3e005 {
            let mut players = [0u32; 0x10];
            exe::zread(players.as_mut_ptr() as usize, 4, 0x10, z);
            for (k, player) in players.iter().enumerate() {
                write_u32(record + human_manager_record::SAVED_LINEUP + 8 * k, *player);
                write_u32(record + human_manager_record::SAVED_LINEUP + 8 * k + 4, u32::MAX);
            }
        } else {
            exe::zread(record + human_manager_record::SAVED_LINEUP, 8, 0x10, z);
        }
        if exe::zread(record + human_manager_record::NICKNAME_COUNT, 4, 1, z) != 1 {
            show_error_at(FILE, 0x892); // the original leaves the item open here
            return 0;
        }
        write_u32(record + human_manager_record::NICKNAME_CAPACITY, read_u32(record + human_manager_record::NICKNAME_COUNT)); // the nickname capacity
        let n = read_u32(record + human_manager_record::NICKNAME_CAPACITY);
        if n != 0 {
            let list = exe::crt_malloc(n.wrapping_mul(0x1e));
            write_usize(record + human_manager_record::NICKNAMES, list);
            if list == 0 {
                show_error_at(FILE, 0x8a2);
                return 0;
            }
            if exe::zread(list, 0x1e, read_u32(record + human_manager_record::NICKNAME_COUNT), z) != read_u32(record + human_manager_record::NICKNAME_COUNT) {
                show_error_at(FILE, 0x8aa);
                return 0;
            }
        } else {
            write_usize(record + human_manager_record::NICKNAMES, 0);
        }
    }
    for i in 0..record_count() {
        let record = human_manager_record_at(this, i);
        write_u32(record + human_manager_record::BID_OFFER, 0); // the bid offer
        write_u32(record + human_manager_record::CONFIRM_OFFER, 0); // the confirm offer
        if read_usize(record + human_manager_record::WATCHED_FIXTURE_COMPETITION) != 0 {
            // the watched fixture's pointers from the indices the save keeps
            write_usize(record + human_manager_record::WATCHED_FIXTURE_COMPETITION, read_usize(G_CLUB_COMP_TABLE).wrapping_add((read_u32(record + human_manager_record::WATCHED_FIXTURE) as usize).wrapping_mul(0x6b)));
            write_usize(record + human_manager_record::WATCHED_FIXTURE_HOME_CLUB, club_at(read_i32(record + human_manager_record::WATCHED_FIXTURE_HOME_CLUB_ID) as isize).0);
            write_usize(record + human_manager_record::WATCHED_FIXTURE_AWAY_CLUB, club_at(read_i32(record + human_manager_record::WATCHED_FIXTURE_AWAY_CLUB_ID) as isize).0);
            write_usize(record + human_manager_record::WATCHED_FIXTURE_STADIUM, read_usize(G_STADIUM_TABLE).wrapping_add((read_u32(record + human_manager_record::WATCHED_FIXTURE_STADIUM_ID) as usize).wrapping_mul(stadium::SIZE)));
        }
    }
    if saved_data_version() < 0x3e001 {
        let staff = read_i32(G_STAFF_COUNT);
        for row in staff - 0x10..staff {
            write_u8(read_usize(G_STAFF_TABLE).wrapping_add((row as usize).wrapping_mul(staff::SIZE)) + staff::LOYALTY, 0x14);
        }
    }
    if exe::zread(this + 8, 4, 1, z) != 1 {
        return failed(&mut z, 0x8d1);
    }
    if exe::zread(this + human_manager_fields::HOLIDAY_COUNT, 4, 1, z) != 1 {
        return failed(&mut z, 0x8d9);
    }
    for i in 0..record_count() {
        let record = human_manager_record_at(this, i);
        if saved_data_version() < 0x3e021 {
            for m in 0..3 {
                read_old_tactic_slot(z, m, record + 0x3d9a + m * 0x1ecd, m);
            }
        } else {
            exe::zread(record + 0x3d9a, 0x1ecd, 3, z); // sx12b_4: the last three tactic slots
        }
    }
    covered!("sx12b_4 human managers loaded");
    exe::zclose(&mut z);
    1
}

/// Comparer for `human_manager_load`: it allocates and reads the save item: it cannot run twice. Only the original
/// runs; the copy is proven by loading the holiday save (levas/N/CARGA).
pub(crate) unsafe extern "thiscall" fn compare_human_manager_load(this: usize, save: usize) -> u32 {
    original_fn::<unsafe extern "thiscall" fn(usize, usize) -> u32>(IDX_HUMAN_MANAGER_LOAD)(this, save)
}

/// The absolute value of the saved game's data version (`G_GAME_DATA_VERSION`), as the loaders compare it.
pub(crate) unsafe fn saved_data_version() -> i32 {
    read_i32(G_GAME_DATA_VERSION).wrapping_abs()
}

/// Reads one tactic slot stored in the layout of saves older than data version 0x3e021 into `slot` (0x1ecd bytes).
///
/// The old slot (0x1e75 bytes) is read into the static buffer `OLD_TACTIC_BUFFER` + `buffer` x 0x1e75; its first 0x188b
/// bytes (the formation) are copied to the slot; then the eleven new 8-byte player entries at +0x188b each get the
/// dword at +0x588 + 4 x `which` of the slot (read again for each player) and 0, and the player instructions 8 and 2
/// are set (`Formation::set_player_instruction`); last, 0x642 bytes from the buffer's +0x188b go to the slot's +0x18e3.
/// Defects of the original: the old slot's tail is only 0x5ea bytes, so the copy takes 0x58 bytes of the next buffer
/// (past the third one: the globals from 0xb63c97) and writes 0x58 bytes past the slot (into the next one, or past the
/// fifth slot into the record's +0x9a01..); the dword it spreads over the players is picked by the slot's position in
/// its pass (`which`), not by the player.
pub(crate) unsafe fn read_old_tactic_slot(z: usize, buffer: usize, slot: usize, which: usize) {
    let old = OLD_TACTIC_BUFFER + buffer * OLD_TACTIC_SLOT_SIZE;
    exe::zread(old, OLD_TACTIC_SLOT_SIZE as u32, 1, z);
    core::ptr::copy(old as *const u8, slot as *mut u8, 0x188b);
    for j in 0..11usize {
        let legacy = read_u32(slot + formation_fields::LEGACY_POSITION_MARKS + 4 * which);
        write_u32(slot + formation_fields::PLAYER_INSTRUCTIONS + 8 * j, legacy);
        write_u32(slot + formation_fields::PLAYER_INSTRUCTIONS + 4 + 8 * j, 0);
        exe::formation_set_player_instruction(slot, j as i8, 8u64 << 32);
        exe::formation_set_player_instruction(slot, j as i8, 2u64 << 32);
    }
    core::ptr::copy((old + 0x188b) as *const u8, (slot + human_tactic_slot::ZONE_SELECTION) as *mut u8, 0x642);
}

/// The static buffer the human manager loader reads an old-layout tactic slot into (three of 0x1e75 bytes).
pub(crate) const OLD_TACTIC_BUFFER: usize = 0xb5e138;

pub(crate) const OLD_TACTIC_SLOT_SIZE: usize = 0x1e75;

/// The fields of a human record read from the save in order (offset, size, count), after its first two tactic slots
/// and before the saved lineup: the holiday flag, the option bytes, the draft contract, the two offers, +0x9a61, the
/// holiday stamp, the active slot, the password and its typed entry, the computer control flag, the commentary speed,
/// the watched fixture, the search, training and print folders with their recent files, the squad view and the five
/// holiday options.
pub(crate) const HUMAN_RECORD_SAVED_FIELDS: [(usize, u32, u32); 20] = [
    (0x9a01, 4, 1), (0x9a05, 4, 1), (0x9a09, 0x50, 1), (0x9a59, 4, 1), (0x9a5d, 4, 1), (0x9a61, 4, 1), (0x9a65, 4, 1),
    (0x9a69, 1, 1), (0x9a6a, 1, 0x32), (0x9a9c, 1, 0x32), (0x9ace, 4, 1), (0x9ad2, 2, 1), (0x9ad4, 0x4f, 1),
    (0x9ba8, 1, 0x104), (0x9cac, 1, 0x410), (0xa0bc, 1, 0x104), (0xa1c0, 1, 0x410), (0xa5d0, 1, 0x104), (0xa6d4, 0xf, 1),
    (0x9b23, 1, 5),
];

/// Builds the human manager table, for a new game (`stream` 0) or from the saved game.
///
/// `HUMAN_MANAGER::HUMAN_MANAGER(stream)`: the CD search (`find_game_cd`, the no-CD patch read at 0x5fb47f and
/// 0x5fb4c2). With a `stream`, the table is read from the saved game (`HUMAN_MANAGER::load`); when that works, nothing
/// else. Otherwise the count (`human_manager_fields::RECORD_COUNT`) is 16 and the records an array of 16 `HUMAN_RECORD`
/// (`operator new` of 16 x 0xa6ef + 4 bytes, the count in the first dword, the constructors and destructors by the
/// vector iterator); none: the "Error" box (human_manager.cpp line 0x4b) and nothing more. The records are then zeroed
/// and each one reset (`HUMAN_MANAGER::reset_human_record`) for the staff rows from the last one down (the 16 human
/// manager rows at the end of the staff table); the count at +8 and `human_manager_fields::HOLIDAY_COUNT` are 0.
/// Returns this.
/// Original: `HUMAN_MANAGER::HUMAN_MANAGER` (0x5fb430, human_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn construct_human_manager(this: usize, stream: usize) -> usize {
    find_game_cd(0x5fb47f, 0x5fb4c2);
    if stream != 0 {
        let load: unsafe extern "thiscall" fn(usize, usize) -> u32 = core::mem::transmute(FN_HUMAN_MANAGER_LOAD);
        if load(this, stream) != 0 {
            covered!("sx12b_2 human managers from the save");
            return this;
        }
    }
    write_u32(this + human_manager_fields::RECORD_COUNT, 0x10);
    let block = exe::crt_operator_new(0x10 * HUMAN_RECORD_SIZE as u32 + 4);
    let records = if block != 0 {
        write_u32(block, 0x10);
        exe::crt_vector_constructor_iterator(block + 4, HUMAN_RECORD_SIZE as u32, 0x10, FN_HUMAN_RECORD_CONSTRUCTOR, FN_HUMAN_RECORD_DESTRUCTOR);
        block + 4
    } else {
        0
    };
    write_usize(this, records);
    if records == 0 {
        show_error_at(HUMAN_MANAGER_CPP, 0x4b); // "...\human_manager.cpp"
        return this;
    }
    let count = read_i32(this + human_manager_fields::RECORD_COUNT);
    core::ptr::write_bytes(records as *mut u8, 0, (count as usize).wrapping_mul(HUMAN_RECORD_SIZE));
    let mut k = 0;
    while k < read_i32(this + human_manager_fields::RECORD_COUNT) {
        let row = read_i32(G_STAFF_COUNT) - k - 1;
        exe::human_manager_reset_human_record(this, read_usize(G_STAFF_TABLE).wrapping_add((row as usize).wrapping_mul(staff::SIZE))); // sx12b_2: each record reset
        k += 1;
    }
    covered!("sx12b_2 new human managers");
    write_u32(this + 8, 0); // the count of computer controlled managers
    write_u32(this + human_manager_fields::HOLIDAY_COUNT, 0);
    this
}

/// Builds one human record: its five tactic slots (each a Formation block, by the vector iterator), the draft contract
/// (+0x9a09, `STAFF_CONTRACT::STAFF_CONTRACT`) and the squad view settings (+0xa6d4, their defaults: 0x41, 8, 0x154a21,
/// 6, -1, -1). Returns the record.
/// Original: `HUMAN_RECORD::HUMAN_RECORD` (0x5fb690, human_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn construct_human_record(this: usize) -> usize {
    exe::crt_vector_constructor_iterator(this, HUMAN_TACTIC_SLOT_SIZE, 5, FN_HUMAN_TACTIC_SLOT_CONSTRUCTOR, 0x5a53c0usize); // the empty destructor
    exe::new_staff_contract(this + human_manager_record::DRAFT_CONTRACT); // the draft contract
    let defaults: unsafe extern "thiscall" fn(usize) -> usize = core::mem::transmute(FN_SQUAD_VIEW_SETTINGS_CONSTRUCT); // SQUAD_VIEW_SETTINGS::SQUAD_VIEW_SETTINGS
    defaults(this + human_manager_record::SQUAD_VIEW_SETTINGS); // sx12b_2: the squad view settings
    covered!("sx12b_2 human record");
    this
}

/// Comparer for `construct_human_manager`: it searches the CD, allocates and resets (or loads) the records: it cannot
/// run twice. Only the original runs; the copy is proven by the new career (Rust mode).
pub(crate) unsafe extern "thiscall" fn compare_construct_human_manager(this: usize, stream: usize) -> usize {
    original_fn::<unsafe extern "thiscall" fn(usize, usize) -> usize>(IDX_CONSTRUCT_HUMAN_MANAGER)(this, stream)
}

/// Comparer for `construct_human_record`: the record (0xa6ef bytes), side by side (the constructors only write it).
pub(crate) unsafe extern "thiscall" fn compare_construct_human_record(this: usize) -> usize {
    let o = original_fn::<unsafe extern "thiscall" fn(usize) -> usize>(IDX_CONSTRUCT_HUMAN_RECORD);
    let (r, n, equal, mo, mr) = crate::comparison::side_by_side(&[(this, HUMAN_RECORD_SIZE)], || o(this), || construct_human_record(this));
    SCOREBOARD.record(equal && r == n, || format!("HUMAN_RECORD::HUMAN_RECORD({:#x}): {:?}", this, first_differences(&mo, &mr)));
    r
}

/// `HUMAN_MANAGER::load` (thiscall(this, stream), ret 4, eax 1/0) and `Injury::load` (the same), called through the exe
/// so that their own detours run.
pub(crate) const FN_HUMAN_MANAGER_LOAD: usize = 0x5fee50;

/// The constructor and destructor of one human record and the constructor of one tactic slot.
pub(crate) const FN_HUMAN_RECORD_CONSTRUCTOR: usize = 0x5fb690;

pub(crate) const FN_HUMAN_RECORD_DESTRUCTOR: usize = 0x5fb700;

pub(crate) const FN_HUMAN_TACTIC_SLOT_CONSTRUCTOR: usize = 0x5fb720;

/// A human record (0xa6ef bytes) and one of its five tactic slots (0x1ecd bytes).
pub(crate) const HUMAN_RECORD_SIZE: usize = 0xa6ef;

pub(crate) const HUMAN_TACTIC_SLOT_SIZE: u32 = 0x1ecd;

/// Returns the address of the stored zone selection of the active tactic slot (+0x18e3 of the slot), which the tactics
/// screen saves and restores; no manager or out of range: the "Error" box (lines 0x18a, 0x196) and 0.
/// Original: `HUMAN_MANAGER::get_tactic_zone_selection_ptr` (0x5fc010, human_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn get_tactic_zone_selection_ptr(this: usize, manager: usize) -> usize {
    covered!("sx12_4 zone selection");
    active_tactic_slot_byte(this, manager, 0x18e3, (0x18a, 0x196)) // sx12_4: the zone selection
}

/// Returns the address of the previous zone selection of the active tactic slot (+0x18e7 of the slot); no manager or
/// out of range: the "Error" box (lines 0x1b0, 0x1bc) and 0.
/// Original: `HUMAN_MANAGER::get_tactic_prev_zone_selection_ptr` (0x5fc130, human_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn get_tactic_prev_zone_selection_ptr(this: usize, manager: usize) -> usize {
    active_tactic_slot_byte(this, manager, 0x18e7, (0x1b0, 0x1bc))
}

/// Returns the address of the tactics screen view mode byte of the active slot (+0x18eb: Overview, With Ball or Without
/// Ball); no manager or out of range: the "Error" box (lines 0x1d6, 0x1e2) and 0.
/// Original: `HUMAN_MANAGER::get_tactic_view_mode_ptr` (0x5fc250, human_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn get_tactic_view_mode_ptr(this: usize, manager: usize) -> usize {
    covered!("sx12_4 view mode");
    active_tactic_slot_byte(this, manager, 0x18eb, (0x1d6, 0x1e2)) // sx12_4: the view mode
}

/// Returns the address of the previous view mode byte of the active slot (+0x18ec); no manager or out of range: the
/// "Error" box (lines 0x1fc, 0x208) and 0.
/// Original: `HUMAN_MANAGER::get_tactic_prev_view_mode_ptr` (0x5fc370, human_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn get_tactic_prev_view_mode_ptr(this: usize, manager: usize) -> usize {
    active_tactic_slot_byte(this, manager, 0x18ec, (0x1fc, 0x208))
}

/// Returns the address of the Show Runs flag of the active tactic slot (+0x18ed); no manager or out of range: the
/// "Error" box (lines 0x222, 0x22e) and 0.
/// Original: `HUMAN_MANAGER::get_tactic_show_runs_ptr` (0x5fc490, human_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn get_tactic_show_runs_ptr(this: usize, manager: usize) -> usize {
    active_tactic_slot_byte(this, manager, 0x18ed, (0x222, 0x22e))
}

/// Returns the human manager's match commentary speed (the word at +0x9ad2 of his record; only ax is the return
/// value); no manager or out of range: the "Error" box (lines 0x39b, 0x3a7) and 0.
/// Original: `HUMAN_MANAGER::get_commentary_speed` (0x5fcff0, human_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn get_commentary_speed(this: usize, manager: usize) -> u16 {
    let Some(record) = human_record_or_error(this, manager, 0x39b, 0x3a7) else {
        return 0;
    };
    covered!("sx12_4 commentary speed");
    read_u16(record + human_manager_record::COMMENTARY_SPEED) // sx12_4: the commentary speed word
}

/// Stores the human manager's match commentary speed (the word at +0x9ad2 of his record); no manager or out of range:
/// the "Error" box (lines 0x3c1, 0x3cd) and nothing.
/// Original: `HUMAN_MANAGER::set_commentary_speed` (0x5fd100, human_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn set_commentary_speed(this: usize, speed: u16, manager: usize) {
    if let Some(record) = human_record_or_error(this, manager, 0x3c1, 0x3cd) {
        covered!("sx12_4 set commentary speed");
        write_u16(record + human_manager_record::COMMENTARY_SPEED, speed); // sx12_4: the commentary speed word
    }
}

/// Returns the address of the manager's draft contract offer block (+0x9a09, a STAFF_CONTRACT) used by the offer contract screens; no manager or out of range: the "Error" box (lines 0x50d, 0x519) and 0.
/// Original: `HUMAN_MANAGER::get_contract_offer` (0x5fd930, human_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn get_contract_offer(this: usize, manager: usize) -> usize {
    let Some(record) = human_record_or_error(this, manager, 0x50d, 0x519) else {
        return 0;
    };
    covered!("sx12_4 contract offer");
    record + human_manager_record::DRAFT_CONTRACT // sx12_4: the contract offer
}

/// Returns the address of the manager's pending transfer bid offer pointer (+0x9a59) used by the bid screen; no manager or out of range: the "Error" box (lines 0x533, 0x53f) and 0.
/// Original: `HUMAN_MANAGER::get_bid_offer_slot` (0x5fda30, human_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn get_bid_offer_slot(this: usize, manager: usize) -> usize {
    let Some(record) = human_record_or_error(this, manager, 0x533, 0x53f) else {
        return 0;
    };
    record + human_manager_record::BID_OFFER
}

/// Returns the address of the manager's transfer offer pointer (+0x9a5d) used by the confirm transfer screen; no manager or out of range: the "Error" box (lines 0x559, 0x565) and 0.
/// Original: `HUMAN_MANAGER::get_confirm_offer_slot` (0x5fdb30, human_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn get_confirm_offer_slot(this: usize, manager: usize) -> usize {
    let Some(record) = human_record_or_error(this, manager, 0x559, 0x565) else {
        return 0;
    };
    record + human_manager_record::CONFIRM_OFFER
}

/// Returns the address of the manager's password string (+0x9a6a), which the setup name screens and the file password checks use; no manager or out of range: the "Error" box (lines 0x5cf, 0x5db) and 0.
/// Original: `HUMAN_MANAGER::get_password` (0x5fde40, human_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn get_password(this: usize, manager: usize) -> usize {
    let Some(record) = human_record_or_error(this, manager, 0x5cf, 0x5db) else {
        return 0;
    };
    covered!("sx12_4 password");
    record + human_manager_record::PASSWORD // sx12_4: the password
}

/// Returns the address of the manager's 50-byte typed password buffer (+0x9a9c), which the password boxes compare with the stored password; no manager or out of range: the "Error" box (lines 0x5f5, 0x601) and 0.
/// Original: `HUMAN_MANAGER::get_password_entry` (0x5fdf40, human_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn get_password_entry(this: usize, manager: usize) -> usize {
    let Some(record) = human_record_or_error(this, manager, 0x5f5, 0x601) else {
        return 0;
    };
    record + human_manager_record::PASSWORD_ENTRY
}

/// Returns the address of the 15-byte block (+0xa6d4) where the manager keeps the squad screen view settings between visits; no manager or out of range: the "Error" box (lines 0x76a, 0x776) and 0.
/// Original: `HUMAN_MANAGER::get_squad_view_settings` (0x5fe950, human_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn get_squad_view_settings(this: usize, manager: usize) -> usize {
    let Some(record) = human_record_or_error(this, manager, 0x76a, 0x776) else {
        return 0;
    };
    covered!("sx12_4 squad view");
    record + human_manager_record::SQUAD_VIEW_SETTINGS // sx12_4: the squad view
}

/// Comparer for `get_tactic_zone_selection_ptr`.
pub(crate) unsafe extern "thiscall" fn compare_get_tactic_zone_selection_ptr(this: usize, manager: usize) -> usize {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize) -> usize>(IDX_GET_TACTIC_ZONE_SELECTION_PTR);
    compare_human_getter("get_tactic_zone_selection_ptr", this, manager, || o(this, manager), || get_tactic_zone_selection_ptr(this, manager))
}

/// Comparer for `get_tactic_prev_zone_selection_ptr`.
pub(crate) unsafe extern "thiscall" fn compare_get_tactic_prev_zone_selection_ptr(this: usize, manager: usize) -> usize {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize) -> usize>(IDX_GET_TACTIC_PREV_ZONE_SELECTION_PTR);
    compare_human_getter("get_tactic_prev_zone_selection_ptr", this, manager, || o(this, manager), || get_tactic_prev_zone_selection_ptr(this, manager))
}

/// Comparer for `get_tactic_view_mode_ptr`.
pub(crate) unsafe extern "thiscall" fn compare_get_tactic_view_mode_ptr(this: usize, manager: usize) -> usize {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize) -> usize>(IDX_GET_TACTIC_VIEW_MODE_PTR);
    compare_human_getter("get_tactic_view_mode_ptr", this, manager, || o(this, manager), || get_tactic_view_mode_ptr(this, manager))
}

/// Comparer for `get_tactic_prev_view_mode_ptr`.
pub(crate) unsafe extern "thiscall" fn compare_get_tactic_prev_view_mode_ptr(this: usize, manager: usize) -> usize {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize) -> usize>(IDX_GET_TACTIC_PREV_VIEW_MODE_PTR);
    compare_human_getter("get_tactic_prev_view_mode_ptr", this, manager, || o(this, manager), || get_tactic_prev_view_mode_ptr(this, manager))
}

/// Comparer for `get_tactic_show_runs_ptr`.
pub(crate) unsafe extern "thiscall" fn compare_get_tactic_show_runs_ptr(this: usize, manager: usize) -> usize {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize) -> usize>(IDX_GET_TACTIC_SHOW_RUNS_PTR);
    compare_human_getter("get_tactic_show_runs_ptr", this, manager, || o(this, manager), || get_tactic_show_runs_ptr(this, manager))
}

/// Comparer for `get_commentary_speed`: ax.
pub(crate) unsafe extern "thiscall" fn compare_get_commentary_speed(this: usize, manager: usize) -> u16 {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize) -> u16>(IDX_GET_COMMENTARY_SPEED);
    compare_human_getter("get_commentary_speed", this, manager, || o(this, manager), || get_commentary_speed(this, manager))
}

/// Comparer for `set_commentary_speed`: the word written, side by side; the "Error" box: only the original.
pub(crate) unsafe extern "thiscall" fn compare_set_commentary_speed(this: usize, speed: u16, manager: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, u16, usize)>(IDX_SET_COMMENTARY_SPEED);
    if !human_record_found(this, manager) {
        return o(this, speed, manager);
    }
    let k = human_manager_human_manager_index(this, manager_or_current_human(manager)).unwrap_or(0);
    let at = human_manager_record_at(this, k) + human_manager_record::COMMENTARY_SPEED;
    let (_, _, equal, mo, mr) = crate::comparison::side_by_side(&[(at, 2)], || o(this, speed, manager), || set_commentary_speed(this, speed, manager));
    SCOREBOARD.record(equal, || format!("HUMAN_MANAGER::set_commentary_speed({}) {:x?} x {:x?}", speed, mo, mr));
}

/// Comparer for `get_contract_offer`.
pub(crate) unsafe extern "thiscall" fn compare_get_contract_offer(this: usize, manager: usize) -> usize {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize) -> usize>(IDX_GET_CONTRACT_OFFER);
    compare_human_getter("get_contract_offer", this, manager, || o(this, manager), || get_contract_offer(this, manager))
}

/// Comparer for `get_bid_offer_slot`.
pub(crate) unsafe extern "thiscall" fn compare_get_bid_offer_slot(this: usize, manager: usize) -> usize {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize) -> usize>(IDX_GET_BID_OFFER_SLOT);
    compare_human_getter("get_bid_offer_slot", this, manager, || o(this, manager), || get_bid_offer_slot(this, manager))
}

/// Comparer for `get_confirm_offer_slot`.
pub(crate) unsafe extern "thiscall" fn compare_get_confirm_offer_slot(this: usize, manager: usize) -> usize {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize) -> usize>(IDX_GET_CONFIRM_OFFER_SLOT);
    compare_human_getter("get_confirm_offer_slot", this, manager, || o(this, manager), || get_confirm_offer_slot(this, manager))
}

/// Comparer for `get_password`.
pub(crate) unsafe extern "thiscall" fn compare_get_password(this: usize, manager: usize) -> usize {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize) -> usize>(IDX_GET_PASSWORD);
    compare_human_getter("get_password", this, manager, || o(this, manager), || get_password(this, manager))
}

/// Comparer for `get_password_entry`.
pub(crate) unsafe extern "thiscall" fn compare_get_password_entry(this: usize, manager: usize) -> usize {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize) -> usize>(IDX_GET_PASSWORD_ENTRY);
    compare_human_getter("get_password_entry", this, manager, || o(this, manager), || get_password_entry(this, manager))
}

/// Comparer for `get_squad_view_settings`.
pub(crate) unsafe extern "thiscall" fn compare_get_squad_view_settings(this: usize, manager: usize) -> usize {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize) -> usize>(IDX_GET_SQUAD_VIEW_SETTINGS);
    compare_human_getter("get_squad_view_settings", this, manager, || o(this, manager), || get_squad_view_settings(this, manager))
}

/// Clears the current human's squad numbers held by players who no longer belong to the team on view.
///
/// `HUMAN_MANAGER::prune_squad_numbers()`: the current human (none: the "Error" box, line 0xb90, and nothing); his
/// index is not checked. For each of the 50 numbers held, by the active tactic slot (read as
/// stored, 1 not folded into 0): slots 0 and 1 (the club) keep a player whose `.club_job()` is the human's; slot 2 (the
/// national team) one whose `.national_job()` is the human's and who is in its squad (`playing_squad::NATIONAL_SQUAD`);
/// slot 3 the same with `playing_squad::NATIONAL_B_SQUAD`; slot 4 (the under-21 side) one whose `.national_job()` is
/// the under-21 team of the nation of the human's national team (`exe::database_get_national_u21_team`) and in the
/// national squad; any other slot keeps everyone. The others' numbers become free (-1). Defect of the original: with no
/// national job the under-21 team is a stack dword never set (only read in slot 4, where the human has one).
/// Original: `HUMAN_MANAGER::prune_squad_numbers` (0x600ee0, human_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn prune_squad_numbers(this: usize) {
    let human = Staff(manager_or_current_human(0));
    if human.is_null() {
        show_error_at(HUMAN_MANAGER_CPP, 0xb90); // "...\human_manager.cpp"
        return;
    }
    let k = read_i32(human.addr()).wrapping_sub(read_i32(G_STAFF_COUNT)).wrapping_add(0x10) as usize;
    let record = human_manager_record_at(this, k);
    let table = squad_number_table(record);
    let under_21 = if human.national_job().is_null() {
        0 // the original leaves this dword unset
    } else {
        exe::database_get_national_u21_team(read_usize(human.national_job().addr() + club::NATION))
    };
    for n in 0..0x32usize {
        let id = read_i32(table + 4 * n);
        if id == -1 {
            continue;
        }
        let player = staff_at(id as isize);
        let keep = match read_i8(record + human_manager_record::ACTIVE_TACTIC_SLOT) {
            0 | 1 => player.club_job() == human.club_job(),
            2 => player.national_job() == human.national_job() && player.playing_squad() & playing_squad::NATIONAL_SQUAD != 0,
            3 => player.national_job() == human.national_job() && player.playing_squad() & playing_squad::NATIONAL_B_SQUAD != 0,
            4 => player.national_job().addr() == under_21 && player.playing_squad() & playing_squad::NATIONAL_SQUAD != 0,
            _ => true,
        };
        if !keep {
            covered!("sx12_8 prune squad number");
            write_i32(table + 4 * n, -1); // sx12_8: the number becomes free
        }
    }
}

/// Returns the player holding a squad number for the team on view, or 0 when it is free.
///
/// `HUMAN_MANAGER::get_squad_number_player(number, manager)`: no manager: the "Error" box (line 0xbf6); out of range:
/// 0xc02; a number outside 0..49: 0xc09; all give 0. Otherwise the person (`staff_at`) of the id in the table
/// (`squad_number_table`), or 0 for -1.
/// Original: `HUMAN_MANAGER::get_squad_number_player` (0x601070, human_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn get_squad_number_player(this: usize, number: i8, manager: usize) -> usize {
    let Some(table) = squad_numbers_or_error(this, manager, 0xbf6, 0xc02) else {
        return 0;
    };
    if !valid_squad_number(number) {
        show_error_at(HUMAN_MANAGER_CPP, 0xc09);
        return 0;
    }
    let id = read_i32(table + 4 * number as usize);
    if id == -1 {
        return 0;
    }
    covered!("sx12_8 squad number player");
    staff_at(id as isize).addr() // sx12_8: the holder
}

/// Gives a squad number to a player for the team on view.
///
/// `HUMAN_MANAGER::set_squad_number_player(number, player, manager)`: no manager: the "Error" box (line 0xc36); out of
/// range: 0xc42; a number outside 0..49: 0xc49; a null player: 0xc50. Otherwise the player's id goes into the table
/// (`squad_number_table`); a number he held before stays his.
/// Original: `HUMAN_MANAGER::set_squad_number_player` (0x601200, human_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn set_squad_number_player(this: usize, number: i8, player: usize, manager: usize) {
    let Some(table) = squad_numbers_or_error(this, manager, 0xc36, 0xc42) else {
        return;
    };
    if !valid_squad_number(number) {
        return show_error_at(HUMAN_MANAGER_CPP, 0xc49);
    }
    if player == 0 {
        return show_error_at(HUMAN_MANAGER_CPP, 0xc50);
    }
    covered!("sx12_8 set squad number");
    write_i32(table + 4 * number as usize, read_i32(player)); // sx12_8: the player's id
}

/// Frees the squad number a player holds for the team on view (the first one found).
///
/// `HUMAN_MANAGER::clear_player_squad_number(player, manager)`: no manager: the "Error" box (line 0xc75); out of range:
/// 0xc81; a null player: 0xc88. Otherwise the first of the 50 numbers holding his id becomes -1.
/// Original: `HUMAN_MANAGER::clear_player_squad_number` (0x6013c0, human_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn clear_player_squad_number(this: usize, player: usize, manager: usize) {
    let Some(table) = squad_numbers_or_error(this, manager, 0xc75, 0xc81) else {
        return;
    };
    if player == 0 {
        return show_error_at(HUMAN_MANAGER_CPP, 0xc88);
    }
    let id = read_i32(player);
    if let Some(n) = (0..0x32usize).find(|&n| read_i32(table + 4 * n) == id) {
        covered!("sx12_8 clear player squad number");
        write_i32(table + 4 * n, -1);
    }
}

/// Frees one squad number for the team on view.
///
/// `HUMAN_MANAGER::clear_squad_number(number, manager)`: no manager: the "Error" box (line 0xcb5); out of range: 0xcc1;
/// a number outside 0..49: 0xcc8. Otherwise the number becomes -1.
/// Original: `HUMAN_MANAGER::clear_squad_number` (0x601560, human_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn clear_squad_number(this: usize, number: i8, manager: usize) {
    let Some(table) = squad_numbers_or_error(this, manager, 0xcb5, 0xcc1) else {
        return;
    };
    if !valid_squad_number(number) {
        return show_error_at(HUMAN_MANAGER_CPP, 0xcc8);
    }
    write_i32(table + 4 * number as usize, -1);
}

/// Swaps the players of two squad numbers for the team on view.
///
/// `HUMAN_MANAGER::swap_squad_numbers(a, b, manager)`: no manager: the "Error" box (line 0xcef); out of range: 0xcfb;
/// either number outside 0..49: 0xd03. Otherwise the two ids change places.
/// Original: `HUMAN_MANAGER::swap_squad_numbers` (0x6016e0, human_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn swap_squad_numbers(this: usize, a: i8, b: i8, manager: usize) {
    let Some(table) = squad_numbers_or_error(this, manager, 0xcef, 0xcfb) else {
        return;
    };
    if !valid_squad_number(a) || !valid_squad_number(b) {
        return show_error_at(HUMAN_MANAGER_CPP, 0xd03);
    }
    covered!("sx12_8 swap squad numbers");
    let (pa, pb) = (table + 4 * a as usize, table + 4 * b as usize);
    let held = read_i32(pa);
    write_i32(pa, read_i32(pb));
    write_i32(pb, held); // sx12_8: the two holders swapped
}

/// Returns the squad number a player holds for the team on view (the first found, 0..49), or -1.
///
/// `HUMAN_MANAGER::get_player_squad_number(player, manager)`: no manager: the "Error" box (line 0xd2a); out of range:
/// 0xd36; a null player: 0xd3d; all give -1. Only al is the return value.
/// Original: `HUMAN_MANAGER::get_player_squad_number` (0x601880, human_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn get_player_squad_number(this: usize, player: usize, manager: usize) -> i8 {
    let Some(table) = squad_numbers_or_error(this, manager, 0xd2a, 0xd36) else {
        return -1;
    };
    if player == 0 {
        show_error_at(HUMAN_MANAGER_CPP, 0xd3d);
        return -1;
    }
    let id = read_i32(player);
    match (0..0x32usize).find(|&n| read_i32(table + 4 * n) == id) {
        Some(n) => {
            covered!("sx12_8 player squad number");
            n as i8 // sx12_8: the player's number
        }
        None => -1,
    }
}

/// Comparer for `prune_squad_numbers`: the current human's table, side by side.
pub(crate) unsafe extern "thiscall" fn compare_prune_squad_numbers(this: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize)>(IDX_PRUNE_SQUAD_NUMBERS);
    let human = manager_or_current_human(0);
    if human == 0 {
        return o(this);
    }
    let k = read_i32(human).wrapping_sub(read_i32(G_STAFF_COUNT)).wrapping_add(0x10) as usize;
    let table = squad_number_table(human_manager_record_at(this, k));
    let (_, _, equal, mo, mr) = crate::comparison::side_by_side(&[(table, 0xc8)], || o(this), || prune_squad_numbers(this));
    SCOREBOARD.record(equal, || format!("HUMAN_MANAGER::prune_squad_numbers: {:?}", first_differences(&mo, &mr)));
}

/// Comparer for `get_squad_number_player`: the return; a bad number (the "Error" box): only the original.
pub(crate) unsafe extern "thiscall" fn compare_get_squad_number_player(this: usize, number: i8, manager: usize) -> usize {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, i8, usize) -> usize>(IDX_GET_SQUAD_NUMBER_PLAYER);
    if !valid_squad_number(number) {
        return o(this, number, manager);
    }
    compare_human_getter("get_squad_number_player", this, manager, || o(this, number, manager), || get_squad_number_player(this, number, manager))
}

/// Comparer for `set_squad_number_player`.
pub(crate) unsafe extern "thiscall" fn compare_set_squad_number_player(this: usize, number: i8, player: usize, manager: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, i8, usize, usize)>(IDX_SET_SQUAD_NUMBER_PLAYER);
    compare_squad_writer("set_squad_number_player", this, manager, !valid_squad_number(number) || player == 0,
        || o(this, number, player, manager), || set_squad_number_player(this, number, player, manager));
}

/// Comparer for `clear_player_squad_number`.
pub(crate) unsafe extern "thiscall" fn compare_clear_player_squad_number(this: usize, player: usize, manager: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, usize)>(IDX_CLEAR_PLAYER_SQUAD_NUMBER);
    compare_squad_writer("clear_player_squad_number", this, manager, player == 0,
        || o(this, player, manager), || clear_player_squad_number(this, player, manager));
}

/// Comparer for `clear_squad_number`.
pub(crate) unsafe extern "thiscall" fn compare_clear_squad_number(this: usize, number: i8, manager: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, i8, usize)>(IDX_CLEAR_SQUAD_NUMBER);
    compare_squad_writer("clear_squad_number", this, manager, !valid_squad_number(number),
        || o(this, number, manager), || clear_squad_number(this, number, manager));
}

/// Comparer for `swap_squad_numbers`.
pub(crate) unsafe extern "thiscall" fn compare_swap_squad_numbers(this: usize, a: i8, b: i8, manager: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, i8, i8, usize)>(IDX_SWAP_SQUAD_NUMBERS);
    compare_squad_writer("swap_squad_numbers", this, manager, !valid_squad_number(a) || !valid_squad_number(b),
        || o(this, a, b, manager), || swap_squad_numbers(this, a, b, manager));
}

/// Comparer for `get_player_squad_number`: al; a null player (the "Error" box): only the original.
pub(crate) unsafe extern "thiscall" fn compare_get_player_squad_number(this: usize, player: usize, manager: usize) -> i8 {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, usize) -> i8>(IDX_GET_PLAYER_SQUAD_NUMBER);
    if player == 0 {
        return o(this, player, manager);
    }
    compare_human_getter("get_player_squad_number", this, manager, || o(this, player, manager) as u8, || get_player_squad_number(this, player, manager) as u8) as i8
}

/// Frees the human manager table.
///
/// `HUMAN_MANAGER::~HUMAN_MANAGER()`: with a table, for each record the two pending offers (+0x9a59, +0x9a5d) are
/// dropped (the offer's first dword zeroed, then `TRANSFER_OFFER::~TRANSFER_OFFER` and `operator delete`) and the
/// nickname array (`human_manager_record::NICKNAMES`) freed; then the records are destroyed (`HUMAN_RECORD::~HUMAN_RECORD`
/// by the vector iterator, the count in the dword before them) and the block deleted; the table pointer and
/// `human_manager_fields::RECORD_COUNT` zeroed. Without a table, nothing.
/// Original: `HUMAN_MANAGER::~HUMAN_MANAGER` (0x5fb730, human_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn human_manager_destructor(this: usize) {
    if read_usize(this) == 0 {
        return;
    }
    let mut k = 0;
    while k < read_i32(this + human_manager_fields::RECORD_COUNT) {
        let record = human_manager_record_at(this, k as usize);
        for offer in [0x9a59, 0x9a5d] {
            let p = read_usize(record + offer);
            if p != 0 {
                write_u32(p, 0);
                let p = read_usize(record + offer);
                if p != 0 {
                    exe::drop_transfer_offer(p);
                    exe::crt_operator_delete(p);
                }
            }
        }
        let nicknames = read_usize(record + human_manager_record::NICKNAMES);
        if nicknames != 0 {
            exe::crt_free(nicknames);
        }
        k += 1;
    }
    let records = read_usize(this);
    if records != 0 {
        exe::crt_vector_destructor_iterator(records, 0xa6ef, read_u32(records - 4), 0x5fb700usize); // HUMAN_RECORD::~HUMAN_RECORD
        exe::crt_operator_delete(records - 4);
    }
    write_usize(this, 0);
    write_u32(this + human_manager_fields::RECORD_COUNT, 0);
}

/// Destroys one human record: its five tactic slots by the vector iterator (the empty destructor).
/// Original: `HUMAN_RECORD::~HUMAN_RECORD` (0x5fb700, human_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn human_record_destructor(this: usize) {
    exe::crt_vector_destructor_iterator(this, 0x1ecd, 5, 0x5a53c0usize);
}

/// Comparer for `human_manager_destructor`: it frees the offers, nicknames and records: only the original runs.
pub(crate) unsafe extern "thiscall" fn compare_human_manager_destructor(this: usize) {
    original_fn::<unsafe extern "thiscall" fn(usize)>(IDX_HUMAN_MANAGER_DESTRUCTOR)(this)
}

/// Comparer for `human_record_destructor`: only the original (part of freeing the table).
pub(crate) unsafe extern "thiscall" fn compare_human_record_destructor(this: usize) {
    original_fn::<unsafe extern "thiscall" fn(usize)>(IDX_HUMAN_RECORD_DESTRUCTOR)(this)
}

/// Returns the human manager's folder path for a kind of file: tactics (1, the active tactic slot's, +0x18f1), search
/// (2, +0x9ba8), training (3, +0xa0bc), anything else print (+0xa5d0). No manager or out of range: the "Error" box
/// (human_manager.cpp lines 0x249, 0x255) and 0.
/// Original: `HUMAN_MANAGER::get_folder_path` (0x5fc5b0, human_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn get_folder_path(this: usize, manager: usize, kind: i8) -> usize {
    let Some(record) = human_record_or_error(this, manager, 0x249, 0x255) else {
        return 0;
    };
    match kind {
        FILE_KIND_TACTICS => record.wrapping_add(active_slot_offset(record)) + human_tactic_slot::TACTICS_FOLDER,
        FILE_KIND_TRAINING => record + human_manager_record::TRAINING_FOLDER,
        2 => record + human_manager_record::SEARCH_FOLDER, // sx12b_8: the search folder
        _ => record + human_manager_record::PRINT_FOLDER,
    }
}

/// Copies recent file `index` (0..3) of a kind into `out` (at least 0x104 bytes); with `strip`, a file in the kind's
/// own folder keeps only its name and extension. Returns 1.
///
/// `HUMAN_MANAGER::get_recent_file(index, out, size, strip, manager, kind)`: a null `out` or a `size` below 0x104: the
/// "Error" box (line 0x286) and 0. `out` is emptied; an index out of 0..3: line 0x291; no manager (null: the current
/// human): 0x29c; kind 4: 0x2a5; out of range: 0x2b0; each with 0. The path is copied from the kind's list
/// (`recent_files`). With `strip`, it is split (`_splitpath`); its drive and folder (`_makepath`) are compared, case
/// blind (`stricmp`), with the kind's folder (tactics: the active slot's +0x18f1; training +0xa0bc; any other the
/// search folder +0x9ba8) ended by "\"; when equal, `out` becomes the name and extension. Defect of the original: with
/// an empty folder it tests the byte before its buffer for the "\".
/// Original: `HUMAN_MANAGER::get_recent_file` (0x5fc760, human_manager.cpp, thiscall, ret 0x18).
pub(crate) unsafe extern "thiscall" fn get_recent_file(this: usize, index: i8, out: usize, size: i32, strip: u32, manager: usize,
                                                       kind: i8) -> u32 {
    const FILE: usize = HUMAN_MANAGER_CPP; // "...\human_manager.cpp"
    if out == 0 || size < PATH_SIZE as i32 {
        show_error_at(FILE, 0x286);
        return 0;
    }
    write_u8(out, 0);
    if !(0..4).contains(&index) {
        show_error_at(FILE, 0x291);
        return 0;
    }
    if manager_or_current_human(manager) == 0 {
        show_error_at(FILE, 0x29c);
        return 0;
    }
    if kind == FILE_KIND_REFUSED {
        show_error_at(FILE, 0x2a5);
        return 0;
    }
    let Some(k) = human_manager_human_manager_index(this, manager_or_current_human(manager)) else {
        show_error_at(FILE, 0x2b0);
        return 0;
    };
    let record = human_manager_record_at(this, k);
    match_screens_c_strcpy(out as *mut u8, (recent_files(record, kind) + index as usize * PATH_SIZE) as *const u8);
    if strip != 0 {
        let (mut drive, mut dir, mut name, mut ext) = ([0u8; 0x100], [0u8; 0x100], [0u8; 0x100], [0u8; 0x100]);
        exe::crt_strtok(out, drive.as_mut_ptr() as usize, dir.as_mut_ptr() as usize, name.as_mut_ptr(), ext.as_mut_ptr()); // _splitpath
        let mut where_ = [0u8; 0x104];
        exe::crt_makepath(where_.as_mut_ptr(), drive.as_ptr() as usize, dir.as_ptr() as usize, 0xad9c64usize, 0xad9c64usize); // "" ""
        let folder = match kind {
            FILE_KIND_TACTICS => record.wrapping_add(active_slot_offset(record)) + human_tactic_slot::TACTICS_FOLDER,
            FILE_KIND_TRAINING => record + human_manager_record::TRAINING_FOLDER,
            _ => record + human_manager_record::SEARCH_FOLDER,
        };
        let mut own = [0u8; 0x108];
        match_screens_c_strcpy(own.as_mut_ptr(), folder as *const u8);
        let n = own.iter().position(|&c| c == 0).unwrap_or(0);
        if n == 0 || own[n - 1] != b'\\' {
            match_screens_c_strcat(own.as_mut_ptr(), 0x9c3730 as *const u8); // "\"
        }
        if exe::crt_stricmp(where_.as_ptr() as usize, own.as_ptr() as usize) == 0 {
            covered!("sx12b_8 recent file in its own folder");
            exe::crt_makepath(out as *mut u8, 0xad9c64usize, 0xad9c64usize, name.as_ptr() as usize, ext.as_ptr() as usize); // sx12b_8: the bare name
        }
    }
    1
}

/// Puts a file path at the top of the four recent files of a kind: when it is already in the list it moves up from
/// there, otherwise the last one is dropped; the ones above move down one place (each copied with `strncpy` of 0x104
/// and cut at 0x103). Returns 1.
///
/// `HUMAN_MANAGER::add_recent_file(path, manager, kind)`: a null path: the "Error" box (line 0x328) and 0; no manager
/// (null: the current human): 0x333; kind 4: 0x33c; out of range: 0x347; each with 0. The path is looked for in the
/// list case blind (`stricmp`).
/// Original: `HUMAN_MANAGER::add_recent_file` (0x5fcb60, human_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn add_recent_file(this: usize, path: usize, manager: usize, kind: i8) -> u32 {
    const FILE: usize = HUMAN_MANAGER_CPP; // "...\human_manager.cpp"
    if path == 0 {
        show_error_at(FILE, 0x328);
        return 0;
    }
    if manager_or_current_human(manager) == 0 {
        show_error_at(FILE, 0x333);
        return 0;
    }
    if kind == FILE_KIND_REFUSED {
        show_error_at(FILE, 0x33c);
        return 0;
    }
    let Some(k) = human_manager_human_manager_index(this, manager_or_current_human(manager)) else {
        show_error_at(FILE, 0x347);
        return 0;
    };
    let entry = |i: usize| recent_files(human_manager_record_at(this, k), kind) + i * PATH_SIZE;
    let found = (0..4).find(|&i| exe::crt_stricmp(entry(i), path) == 0).unwrap_or(3); // sx12b_8: the place it leaves
    for i in (1..=found).rev() {
        exe::at_9466d0(entry(i), entry(i - 1) as *const u8, PATH_SIZE as u32);
        write_u8(entry(i) + PATH_SIZE - 1, 0);
    }
    exe::at_9466d0(entry(0), path as *const u8, PATH_SIZE as u32);
    write_u8(entry(0) + PATH_SIZE - 1, 0);
    covered!("sx12b_8 recent file added");
    1
}

/// Sets the human manager's Control Reserve Team option (`human_manager_record::CONTROLS_RESERVE_TEAM`) and, with a
/// match day running, refreshes its human interest flags; no manager or out of range: the "Error" box (lines 0x488,
/// 0x494).
/// Original: `HUMAN_MANAGER::set_controls_reserve_team` (0x5fd590, human_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn set_controls_reserve_team(this: usize, value: u8, manager: usize) {
    set_option_byte(this, value, manager, human_manager_record::CONTROLS_RESERVE_TEAM, (0x488, 0x494)); // sx12b_8: the reserve option
}

/// Sets the human manager's control all national teams option (`human_manager_record::CONTROLS_ALL_NATIONAL_TEAMS`)
/// and, with a match day running, refreshes its human interest flags; no manager or out of range: the "Error" box
/// (lines 0x4e4, 0x4f0).
/// Original: `HUMAN_MANAGER::set_controls_all_national_teams` (0x5fd810, human_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn set_controls_all_national_teams(this: usize, value: u8, manager: usize) {
    set_option_byte(this, value, manager, human_manager_record::CONTROLS_ALL_NATIONAL_TEAMS, (0x4e4, 0x4f0));
}

/// Sets or clears the human manager's computer control flag (`human_manager_record::COMPUTER_CONTROLLED`), keeping the
/// count of computer controlled managers (+8: one more when it turns on, one less when it turns off), and with a match
/// day running refreshes its human interest flags; no manager or out of range: the "Error" box (lines 0x642, 0x64e).
/// Original: `HUMAN_MANAGER::set_computer_controlled` (0x5fe140, human_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn set_computer_controlled(this: usize, flag: u32, manager: usize) {
    let Some(record) = human_record_or_error(this, manager, 0x642, 0x64e) else {
        return;
    };
    let was = read_u32(record + human_manager_record::COMPUTER_CONTROLLED);
    if flag != 0 && was == 0 {
        write_u32(this + 8, read_u32(this + 8).wrapping_add(1)); // sx12b_8: one more under computer control
    } else if flag == 0 && was != 0 {
        write_u32(this + 8, read_u32(this + 8).wrapping_sub(1));
    }
    write_u32(record + human_manager_record::COMPUTER_CONTROLLED, flag);
    let match_day = read_usize(G_MATCH_DAY);
    if match_day != 0 {
        exe::match_day_refresh_human_interest_flags(match_day);
    }
}

/// Stores (a fixture) or clears (null) the fixture the human manager watches (the 0x4f bytes at
/// `human_manager_record::WATCHED_FIXTURE`); returns 1, or 0 when refused.
///
/// `HUMAN_MANAGER::set_watched_fixture(fixture, manager)`: no manager (null: the current human): 0 with no box; out of
/// range: the "Error" box (line 0x6d9) and 0. A fixture the manager cannot watch (`HUMAN_MANAGER::can_watch_fixture`):
/// 0. A fixture of the live match day (`is_live_fixture`), or clearing while the watched one is of it: 0. Otherwise the
/// fixture is copied (or the block zeroed) and, with a match day running, its human interest flags refreshed; 1.
/// Original: `HUMAN_MANAGER::set_watched_fixture` (0x5fe500, human_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn set_watched_fixture(this: usize, fixture: usize, manager: usize) -> u32 {
    let m = manager_or_current_human(manager);
    if m == 0 {
        return 0;
    }
    let Some(k) = human_manager_human_manager_index(this, m) else {
        show_error_at(HUMAN_MANAGER_CPP, 0x6d9); // "...\human_manager.cpp"
        return 0;
    };
    let watched = human_manager_record_at(this, k) + human_manager_record::WATCHED_FIXTURE;
    if fixture != 0 {
        if exe::human_manager_can_watch_fixture(this, fixture, m) == 0 || is_live_fixture(fixture) {
            return 0;
        }
        core::ptr::copy(fixture as *const u8, watched as *mut u8, 0x4f);
    } else {
        if is_live_fixture(watched) {
            return 0; // sx12b_8: the live match stays watched
        }
        core::ptr::write_bytes(watched as *mut u8, 0, 0x4f);
    }
    let match_day = read_usize(G_MATCH_DAY);
    if match_day != 0 {
        exe::match_day_refresh_human_interest_flags(match_day);
    }
    1
}

/// Sets one holiday option byte of the human manager (`human_manager_record::HOLIDAY_OPTIONS` + option) and, for option
/// 3 turned on with the manager at a club (`staff` +0x39), saves the club's current selection: for each of the 16
/// `SAVED_LINEUP` pairs, the player in that slot of the club's tactic (`Tactics::get_selected_player`; none: -1, -1)
/// and, for the first eleven, his position (`Formation::get_slot_position` of the club's tactic,
/// `Tactics::get_club_tactic`), -1 for the substitutes. No manager (null: the current human) or out of range: the
/// "Error" box (lines 0x7bc, 0x7c8).
/// Original: `HUMAN_MANAGER::set_holiday_option` (0x5feb60, human_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn human_manager_set_holiday_option(this: usize, option: i8, value: u32, manager: usize) {
    let Some(record) = human_record_or_error(this, manager, 0x7bc, 0x7c8) else {
        return;
    };
    let m = Staff(manager_or_current_human(manager));
    write_u8(record.wrapping_add(option as isize as usize) + human_manager_record::HOLIDAY_OPTIONS, value as u8);
    let club = m.club_job().addr(); // the manager's club
    if option != 3 || value == 0 || club == 0 {
        return;
    }
    covered!("sx12b_8 holiday selection saved");
    let tactic = exe::tactics_get_club_tactic(read_usize(G_TACTICS), club, 0);
    for k in 0..0x10u32 {
        let pair = record + human_manager_record::SAVED_LINEUP + 8 * k as usize;
        let player = exe::tactics_get_selected_player(read_usize(G_TACTICS), m.club_job().addr(), k, 0);
        if player == 0 {
            write_u32(pair, u32::MAX);
            write_u32(pair + 4, u32::MAX);
            continue;
        }
        write_u32(pair, read_u32(player));
        let position = if k < 0xb { exe::formation_get_slot_position(tactic, k, 0) as i16 as i32 } else { -1 }; // sx12b_8: the slot position
        write_i32(pair + 4, position);
    }
}

/// Comparer for `get_folder_path`: the return (it only reads); the "Error" box: only the original.
pub(crate) unsafe extern "thiscall" fn compare_get_folder_path(this: usize, manager: usize, kind: i8) -> usize {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, i8) -> usize>(IDX_GET_FOLDER_PATH);
    if !human_record_found(this, manager) {
        return o(this, manager, kind);
    }
    let r = o(this, manager, kind);
    let n = get_folder_path(this, manager, kind);
    SCOREBOARD.record(r == n, || format!("HUMAN_MANAGER::get_folder_path(kind {}) (file screens) original {:#x} rust {:#x}", kind, r, n));
    r
}

/// Comparer for `get_recent_file`: the path written (0x104 bytes) and the return, side by side; a box: only the
/// original.
pub(crate) unsafe extern "thiscall" fn compare_get_recent_file(this: usize, index: i8, out: usize, size: i32, strip: u32, manager: usize,
                                                               kind: i8) -> u32 {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, i8, usize, i32, u32, usize, i8) -> u32>(IDX_GET_RECENT_FILE);
    if !recent_file_ok(this, index, out, size, manager, kind) {
        return o(this, index, out, size, strip, manager, kind);
    }
    let (r, n, equal, mo, mr) = crate::comparison::side_by_side(&[(out, PATH_SIZE)], || o(this, index, out, size, strip, manager, kind),
        || get_recent_file(this, index, out, size, strip, manager, kind));
    SCOREBOARD.record(equal && r == n, || format!("HUMAN_MANAGER::get_recent_file({}, strip {}, kind {}) (file screens): {:?}", index, strip, kind,
        first_differences(&mo, &mr)));
    r
}

/// Comparer for `add_recent_file`: the record and the return, side by side; a box: only the original.
pub(crate) unsafe extern "thiscall" fn compare_add_recent_file(this: usize, path: usize, manager: usize, kind: i8) -> u32 {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, usize, i8) -> u32>(IDX_ADD_RECENT_FILE);
    let m = manager_or_current_human(manager);
    if path == 0 || kind == FILE_KIND_REFUSED || !human_record_found(this, manager) {
        return o(this, path, manager, kind);
    }
    let record = human_manager_record_at(this, human_manager_human_manager_index(this, m).unwrap_or(0));
    let (r, n, equal, mo, mr) = crate::comparison::side_by_side(&[(record, 0xa6ef)], || o(this, path, manager, kind),
        || add_recent_file(this, path, manager, kind));
    SCOREBOARD.record(equal && r == n, || format!("HUMAN_MANAGER::add_recent_file(kind {}) (file screens): {:?}", kind, first_differences(&mo, &mr)));
    r
}

/// Comparer for `set_controls_reserve_team` (see `compare_human_option`).
pub(crate) unsafe extern "thiscall" fn compare_set_controls_reserve_team(this: usize, value: u8, manager: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, u8, usize)>(IDX_SET_CONTROLS_RESERVE_TEAM);
    compare_human_option("set_controls_reserve_team", this, manager, || o(this, value, manager), || set_controls_reserve_team(this, value, manager));
}

/// Comparer for `set_controls_all_national_teams` (see `compare_human_option`).
pub(crate) unsafe extern "thiscall" fn compare_set_controls_all_national_teams(this: usize, value: u8, manager: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, u8, usize)>(IDX_SET_CONTROLS_ALL_NATIONAL_TEAMS);
    compare_human_option("set_controls_all_national_teams", this, manager, || o(this, value, manager),
        || set_controls_all_national_teams(this, value, manager));
}

/// Comparer for `set_computer_controlled` (see `compare_human_option`).
pub(crate) unsafe extern "thiscall" fn compare_set_computer_controlled(this: usize, flag: u32, manager: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, u32, usize)>(IDX_SET_COMPUTER_CONTROLLED);
    compare_human_option("set_computer_controlled", this, manager, || o(this, flag, manager), || set_computer_controlled(this, flag, manager));
}

/// Comparer for `set_watched_fixture`: the record and the return, side by side; no manager or out of range: only the
/// original.
pub(crate) unsafe extern "thiscall" fn compare_set_watched_fixture(this: usize, fixture: usize, manager: usize) -> u32 {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, usize) -> u32>(IDX_SET_WATCHED_FIXTURE);
    if !human_record_found(this, manager) {
        return o(this, fixture, manager);
    }
    let m = manager_or_current_human(manager);
    let record = human_manager_record_at(this, human_manager_human_manager_index(this, m).unwrap_or(0));
    let (r, n, equal, mo, mr) = crate::comparison::side_by_side(&[(record, 0xa6ef)], || o(this, fixture, manager), || set_watched_fixture(this, fixture, manager));
    SCOREBOARD.record(equal && r == n, || format!("HUMAN_MANAGER::set_watched_fixture (watch match link) original {} rust {}: {:?}", r, n, first_differences(&mo, &mr)));
    r
}

/// Comparer for `human_manager_set_holiday_option` (see `compare_human_option`).
pub(crate) unsafe extern "thiscall" fn compare_human_manager_set_holiday_option(this: usize, option: i8, value: u32, manager: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, i8, u32, usize)>(IDX_HUMAN_MANAGER_SET_HOLIDAY_OPTION);
    compare_human_option("set_holiday_option", this, manager, || o(this, option, value, manager), || human_manager_set_holiday_option(this, option, value, manager));
}

/// Adds the nickname a human manager gives a person to his sorted list.
///
/// `HUMAN_MANAGER::add_nickname(person, text, manager)`: a null person: nothing. No manager (null: the current human)
/// or out of range: the "Error" box (human_manager.cpp lines 0x9b3, 0x9bf); a text over 26 characters: 0x9c7. Without
/// a list, one of 10 entries (`malloc` of 300; none stops the game, line 0x9d4); a full list grows by 10 (`realloc`;
/// none stops the game, 0x9e0). The entry (the person's id and the text, `strcpy`) goes at the end and the list is
/// sorted again (qsort with `compare_int_keys`). A person who already has a nickname gets a second entry.
/// Original: `HUMAN_MANAGER::add_nickname` (0x600090, human_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn add_nickname(this: usize, person: usize, text: usize, manager: usize) {
    if person == 0 {
        return;
    }
    let Some(record) = human_record_or_error(this, manager, 0x9b3, 0x9bf) else {
        return;
    };
    if nickname_too_long(text) {
        show_error_at(HUMAN_MANAGER_CPP, 0x9c7); // "...\human_manager.cpp"
        return;
    }
    if read_usize(record + human_manager_record::NICKNAMES) == 0 {
        let list = exe::crt_malloc(10 * NICKNAME_SIZE as u32);
        write_usize(record + human_manager_record::NICKNAMES, list);
        if list == 0 {
            fatal_error_at(HUMAN_MANAGER_CPP, 0x9d4);
        }
        write_u32(record + human_manager_record::NICKNAME_CAPACITY, 10); // the nickname capacity
    }
    if read_u32(record + human_manager_record::NICKNAME_CAPACITY) == read_u32(record + human_manager_record::NICKNAME_COUNT) {
        let list = exe::crt_realloc(read_usize(record + human_manager_record::NICKNAMES),
            read_u32(record + human_manager_record::NICKNAME_CAPACITY).wrapping_add(10).wrapping_mul(NICKNAME_SIZE as u32));
        write_usize(record + human_manager_record::NICKNAMES, list);
        if list == 0 {
            fatal_error_at(HUMAN_MANAGER_CPP, 0x9e0);
        }
        write_u32(record + human_manager_record::NICKNAME_CAPACITY, read_u32(record + human_manager_record::NICKNAME_CAPACITY).wrapping_add(10));
    }
    let n = read_u32(record + human_manager_record::NICKNAME_COUNT) as usize;
    let entry = read_usize(record + human_manager_record::NICKNAMES) + n * NICKNAME_SIZE;
    write_u32(entry, read_u32(person));
    match_screens_c_strcpy((entry + 4) as *mut u8, text as *const u8); // sx12b_9: the nickname text
    write_u32(record + human_manager_record::NICKNAME_COUNT, n as u32 + 1);
    exe::crt_qsort(read_usize(record + human_manager_record::NICKNAMES), n as u32 + 1, NICKNAME_SIZE as u32, FN_COMPARE_INT_KEYS);
    covered!("sx12b_9 nickname added");
}

/// Removes a person's nickname from a human manager's list: the entries after it move up one place, the last one gets
/// id -1 and an empty text, the count goes down and the list is sorted again. A null person, no list or no nickname for
/// the person: nothing. No manager (null: the current human) or out of range: the "Error" box (lines 0xa02, 0xa0e).
/// Original: `HUMAN_MANAGER::remove_nickname` (0x6003d0, human_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn remove_nickname(this: usize, person: usize, manager: usize) {
    if person == 0 {
        return;
    }
    let Some(record) = human_record_or_error(this, manager, 0xa02, 0xa0e) else {
        return;
    };
    let list = read_usize(record + human_manager_record::NICKNAMES);
    if list == 0 {
        return;
    }
    let found = find_nickname(record, person);
    if found == 0 {
        return;
    }
    let count = || read_u32(record + human_manager_record::NICKNAME_COUNT) as i32;
    let mut k = ((found.wrapping_sub(list)) / NICKNAME_SIZE) as i32;
    while k < count() - 1 {
        let e = read_usize(record + human_manager_record::NICKNAMES) + k as usize * NICKNAME_SIZE;
        core::ptr::copy((e + NICKNAME_SIZE) as *const u8, e as *mut u8, NICKNAME_SIZE); // sx12b_9: the next one moves up
        k += 1;
    }
    let end = read_usize(record + human_manager_record::NICKNAMES) + count() as usize * NICKNAME_SIZE;
    write_u8(end - NICKNAME_SIZE + 4, 0);
    write_u32(end - NICKNAME_SIZE, u32::MAX);
    write_u32(record + human_manager_record::NICKNAME_COUNT, (count() - 1) as u32);
    exe::crt_qsort(read_usize(record + human_manager_record::NICKNAMES), count() as u32, NICKNAME_SIZE as u32, FN_COMPARE_INT_KEYS);
    covered!("sx12b_9 nickname removed");
}

/// Returns the nickname a human manager gave a person (the text in his list), or 0: a null person, no list or no
/// nickname. No manager (null: the current human) or out of range: the "Error" box (lines 0xa4b, 0xa57) and 0.
/// Original: `HUMAN_MANAGER::get_nickname` (0x6005e0, human_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn get_nickname(this: usize, person: usize, manager: usize) -> usize {
    if person == 0 {
        return 0;
    }
    let Some(record) = human_record_or_error(this, manager, 0xa4b, 0xa57) else {
        return 0;
    };
    if read_usize(record + human_manager_record::NICKNAMES) == 0 {
        return 0;
    }
    let found = find_nickname(record, person);
    if found == 0 { 0 } else { found + 4 } // sx12b_9: the nickname text
}

/// Replaces the text of a person's nickname in a human manager's list (`strcpy`); a null person, no list or no
/// nickname: nothing. No manager (null: the current human) or out of range: the "Error" box (lines 0xaca, 0xad6); a
/// text over 26 characters: 0xade.
/// Original: `HUMAN_MANAGER::set_nickname` (0x600870, human_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn set_nickname(this: usize, person: usize, text: usize, manager: usize) {
    if person == 0 {
        return;
    }
    let Some(record) = human_record_or_error(this, manager, 0xaca, 0xad6) else {
        return;
    };
    if nickname_too_long(text) {
        show_error_at(HUMAN_MANAGER_CPP, 0xade);
        return;
    }
    if read_usize(record + human_manager_record::NICKNAMES) == 0 {
        return;
    }
    let found = find_nickname(record, person);
    if found != 0 {
        match_screens_c_strcpy((found + 4) as *mut u8, text as *const u8);
        covered!("sx12b_9 nickname changed");
    }
}

/// Orders two records by their leading int key for qsort and bsearch: a null a gives -1, a null b 1, equal keys 0,
/// otherwise a's key minus b's (32-bit).
/// Original: `compare_int_keys` (0x601a10, human_manager.cpp, cdecl).
pub(crate) unsafe extern "C" fn compare_int_keys(a: usize, b: usize) -> i32 {
    if a == 0 {
        return -1;
    }
    if b == 0 {
        return 1;
    }
    read_i32(a).wrapping_sub(read_i32(b)) // sx12b_9: the key difference
}

/// Comparer for `add_nickname`: it allocates or grows the list, so only the original runs; the entry it added is then
/// checked (the person's id and the text).
pub(crate) unsafe extern "thiscall" fn compare_add_nickname(this: usize, person: usize, text: usize, manager: usize) {
    original_fn::<unsafe extern "thiscall" fn(usize, usize, usize, usize)>(IDX_ADD_NICKNAME)(this, person, text, manager);
    if person == 0 || text == 0 || nickname_too_long(text) || !human_record_found(this, manager) {
        return;
    }
    let m = manager_or_current_human(manager);
    let Some(k) = human_manager_human_manager_index(this, m) else { return };
    let record = human_manager_record_at(this, k);
    let found = find_nickname(record, person);
    let ok = found != 0 && core::ffi::CStr::from_ptr((found + 4) as *const core::ffi::c_char) == core::ffi::CStr::from_ptr(text as *const core::ffi::c_char);
    SCOREBOARD.record(ok, || format!("HUMAN_MANAGER::add_nickname (staff screen nickname): the entry for {:#x} not found the given", read_u32(person)));
}

/// Comparer for `remove_nickname`: the list fields and the list, side by side; a box: only the original.
pub(crate) unsafe extern "thiscall" fn compare_remove_nickname(this: usize, person: usize, manager: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, usize)>(IDX_REMOVE_NICKNAME);
    let Some(regions) = nickname_regions(this, manager) else {
        return o(this, person, manager);
    };
    let (_, _, equal, mo, mr) = crate::comparison::side_by_side(&regions, || o(this, person, manager), || remove_nickname(this, person, manager));
    SCOREBOARD.record(equal, || format!("HUMAN_MANAGER::remove_nickname (staff screen nickname): {:?}", first_differences(&mo, &mr)));
}

/// Comparer for `get_nickname`: the answer (it only reads); a box: only the original.
pub(crate) unsafe extern "thiscall" fn compare_get_nickname(this: usize, person: usize, manager: usize) -> usize {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, usize) -> usize>(IDX_GET_NICKNAME);
    if person == 0 || !human_record_found(this, manager) {
        return o(this, person, manager);
    }
    let r = o(this, person, manager);
    let n = get_nickname(this, person, manager);
    SCOREBOARD.record(r == n, || format!("HUMAN_MANAGER::get_nickname (names) original {:#x} rust {:#x}", r, n));
    r
}

/// Comparer for `set_nickname`: the list fields and the list, side by side; a box: only the original.
pub(crate) unsafe extern "thiscall" fn compare_set_nickname(this: usize, person: usize, text: usize, manager: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, usize, usize)>(IDX_SET_NICKNAME);
    let regions = if person != 0 && !nickname_too_long(text) { nickname_regions(this, manager) } else { None };
    let Some(regions) = regions else {
        return o(this, person, text, manager);
    };
    let (_, _, equal, mo, mr) = crate::comparison::side_by_side(&regions, || o(this, person, text, manager), || set_nickname(this, person, text, manager));
    SCOREBOARD.record(equal, || format!("HUMAN_MANAGER::set_nickname (staff screen nickname): {:?}", first_differences(&mo, &mr)));
}

/// Comparer for `compare_int_keys`: the answer (it only reads).
pub(crate) unsafe extern "C" fn compare_compare_int_keys(a: usize, b: usize) -> i32 {
    let r = original_fn::<unsafe extern "C" fn(usize, usize) -> i32>(IDX_COMPARE_INT_KEYS)(a, b);
    let n = compare_int_keys(a, b);
    SCOREBOARD.record(r == n, || format!("compare_int_keys original {} rust {}", r, n));
    r
}

/// The record of a human manager (null: the current human, `manager_or_current_human`), or `None` after the original's
/// "Error" box: `missing` (human_manager.cpp line) when there is no manager at all, `out_of_range` when his index
/// (`human_manager_human_manager_index`) falls outside the table.
pub(crate) unsafe fn human_record_or_error(this: usize, manager: usize, missing: u32, out_of_range: u32) -> Option<usize> {
    let m = manager_or_current_human(manager);
    if m == 0 {
        show_error_at(HUMAN_MANAGER_CPP, missing); // "...\human_manager.cpp"
        return None;
    }
    match human_manager_human_manager_index(this, m) {
        Some(k) => Some(human_manager_record_at(this, k)),
        None => {
            show_error_at(HUMAN_MANAGER_CPP, out_of_range);
            None
        }
    }
}

/// Whether `human_record_or_error` would find the record (no "Error" box): the comparers run only the original
/// otherwise.
pub(crate) unsafe fn human_record_found(this: usize, manager: usize) -> bool {
    let m = manager_or_current_human(manager);
    m != 0 && human_manager_human_manager_index(this, m).is_some()
}

/// The address of a byte of the human manager's active tactic slot (0x1ecd bytes each, chosen by
/// `human_manager_record::ACTIVE_TACTIC_SLOT`, signed), at `offset` in the slot; 0 after the "Error" box.
pub(crate) unsafe fn active_tactic_slot_byte(this: usize, manager: usize, offset: usize, rows: (u32, u32)) -> usize {
    let Some(record) = human_record_or_error(this, manager, rows.0, rows.1) else {
        return 0;
    };
    let slot = read_i8(record + human_manager_record::ACTIVE_TACTIC_SLOT) as isize;
    record.wrapping_add((slot * 0x1ecd) as usize) + offset
}

/// Comparer for the human manager getters: when the record is found, the return side by side; otherwise (the "Error"
/// box) only the original runs.
pub(crate) unsafe fn compare_human_getter<R: PartialEq + core::fmt::LowerHex + Copy>(name: &str, this: usize, manager: usize,
    original: impl FnOnce() -> R, copy: impl FnOnce() -> R) -> R {
    if !human_record_found(this, manager) {
        return original();
    }
    let r = original();
    let n = copy();
    SCOREBOARD.record(r == n, || format!("HUMAN_MANAGER::{}(manager {:#x}) original {:#x} rust {:#x}", name, manager, r, n));
    r
}

/// The human manager's squad number table for the team on view: 50 player ids (-1 a free number) at +0x1e05 of the
/// active tactic slot (`human_manager_record::ACTIVE_TACTIC_SLOT`, signed), the reserve slot 1 sharing the first
/// team's (slot 0).
pub(crate) unsafe fn squad_number_table(record: usize) -> usize {
    let mut slot = read_i8(record + human_manager_record::ACTIVE_TACTIC_SLOT);
    if slot == 1 {
        slot = 0; // the reserves use the first team's numbers
    }
    record.wrapping_add((slot as isize * 0x1ecd) as usize) + human_tactic_slot::SQUAD_NUMBERS
}

/// The squad number table of a human manager (null: the current human), or `None` after the "Error" box
/// (`human_record_or_error`, sx12_4).
pub(crate) unsafe fn squad_numbers_or_error(this: usize, manager: usize, missing: u32, out_of_range: u32) -> Option<usize> {
    human_record_or_error(this, manager, missing, out_of_range).map(|r| unsafe { squad_number_table(r) })
}

/// Whether a squad number is one of the 50 (0..49, signed).
pub(crate) fn valid_squad_number(number: i8) -> bool {
    (0..0x32).contains(&number)
}

/// Runs a squad number writer side by side over the 50 numbers (200 bytes) of the team on view; the "Error" box (no
/// table, `box_too`): only the original.
pub(crate) unsafe fn compare_squad_writer(name: &str, this: usize, manager: usize, box_too: bool, original: impl FnOnce(), copy: impl FnOnce()) {
    let Some(table) = squad_table_for_comparison(this, manager).filter(|_| !box_too) else {
        return original();
    };
    let (_, _, equal, mo, mr) = crate::comparison::side_by_side(&[(table, 0xc8)], original, copy);
    SCOREBOARD.record(equal, || format!("HUMAN_MANAGER::{}: {:?}", name, first_differences(&mo, &mr)));
}

/// The record offset of the human manager's tactic slot block in use (`human_manager_record::ACTIVE_TACTIC_SLOT`,
/// signed, x 0x1ecd).
pub(crate) unsafe fn active_slot_offset(record: usize) -> usize {
    (read_i8(record + human_manager_record::ACTIVE_TACTIC_SLOT) as isize * 0x1ecd) as usize
}

/// The first of the four recent file paths of a kind in a human record (tactics: of the active slot, +0x19f5; training
/// +0xa1c0; the others, the search list +0x9cac).
pub(crate) unsafe fn recent_files(record: usize, kind: i8) -> usize {
    match kind {
        FILE_KIND_TACTICS => record.wrapping_add(active_slot_offset(record)) + human_tactic_slot::RECENT_TACTICS_FILES,
        FILE_KIND_TRAINING => record + human_manager_record::TRAINING_RECENT_FILES,
        _ => record + human_manager_record::SEARCH_RECENT_FILES,
    }
}

/// Sets one option byte of a human record (`option`) to `value` and, with a match day running (`G_MATCH_DAY`), refreshes
/// its human interest flags; no manager or out of range: the "Error" box with the given lines.
pub(crate) unsafe fn set_option_byte(this: usize, value: u8, manager: usize, option: usize, rows: (u32, u32)) {
    if let Some(record) = human_record_or_error(this, manager, rows.0, rows.1) {
        write_u8(record + option, value);
        let match_day = read_usize(G_MATCH_DAY);
        if match_day != 0 {
            exe::match_day_refresh_human_interest_flags(match_day);
        }
    }
}

/// Whether a fixture (0x4f bytes) is one of the live match day's: its day (+0x2a), year (+0x28) and time slice (+0x3f)
/// are today's (`G_CURRENT_DATE`, `G_CURRENT_DAY_SLICE`), with a match day running and its screen not showing.
pub(crate) unsafe fn is_live_fixture(fixture: usize) -> bool {
    let fixture = Fixture(fixture);
    fixture.day() as i32 == read_i16(G_CURRENT_DATE) as i32 && fixture.year() == read_u16(G_CURRENT_DATE_YEAR)
        && fixture.time_slice() == read_u8(G_CURRENT_DAY_SLICE) && read_usize(G_MATCH_DAY) != 0
        && read_u32(G_MATCH_DAY_SCREEN_SHOWING_FLAG) == 0
}

/// Whether `get_recent_file` passes its checks (no "Error" box).
pub(crate) unsafe fn recent_file_ok(this: usize, index: i8, out: usize, size: i32, manager: usize, kind: i8) -> bool {
    out != 0 && size >= PATH_SIZE as i32 && (0..4).contains(&index) && kind != FILE_KIND_REFUSED && human_record_found(this, manager)
}

/// Comparer of the option setters: the record (0xa6ef bytes) and the manager's counts (+8, +0xc), side by side, with the
/// match day's refresh run by both (it only rebuilds the flags from the records); a box: only the original.
pub(crate) unsafe fn compare_human_option(name: &str, this: usize, manager: usize, original: impl FnOnce(), copy: impl FnOnce()) {
    if !human_record_found(this, manager) {
        return original();
    }
    let m = manager_or_current_human(manager);
    let record = human_manager_record_at(this, human_manager_human_manager_index(this, m).unwrap_or(0));
    let (_, _, equal, mo, mr) = crate::comparison::side_by_side(&[(record, 0xa6ef), (this + 8, 8)], original, copy);
    SCOREBOARD.record(equal, || format!("HUMAN_MANAGER::{} (options screens): {:?}", name, first_differences(&mo, &mr)));
}

/// The human record's nickname entry for `person`, by binary search (`bsearch` with `compare_int_keys`; the key is the
/// id and a 0 byte), or 0.
pub(crate) unsafe fn find_nickname(record: usize, person: usize) -> usize {
    let key = [read_u32(person), 0u32];
    exe::crt_bsearch(key.as_ptr() as usize, read_usize(record + human_manager_record::NICKNAMES),
        read_u32(record + human_manager_record::NICKNAME_COUNT), NICKNAME_SIZE as u32, FN_COMPARE_INT_KEYS)
}

/// Whether a nickname text is too long (over 26 characters; a null text passes the check).
pub(crate) unsafe fn nickname_too_long(text: usize) -> bool {
    text != 0 && core::ffi::CStr::from_ptr(text as *const core::ffi::c_char).to_bytes().len() > NICKNAME_MAX
}

/// The nickname list of the human record a nickname routine works on, as regions for a side by side comparison: the
/// record's list fields and the list itself up to its capacity (with room for a growth of 10); None after the "Error"
/// box.
pub(crate) unsafe fn nickname_regions(this: usize, manager: usize) -> Option<Vec<(usize, usize)>> {
    if !human_record_found(this, manager) {
        return None;
    }
    let m = manager_or_current_human(manager);
    let record = human_manager_record_at(this, human_manager_human_manager_index(this, m)?);
    let mut regions = vec![(record + human_manager_record::NICKNAMES, 12)];
    let list = read_usize(record + human_manager_record::NICKNAMES);
    if list != 0 {
        regions.push((list, read_u32(record + human_manager_record::NICKNAME_CAPACITY) as usize * NICKNAME_SIZE));
    }
    Some(regions)
}

/// The squad number table the comparers compare (`None` when the original would show the "Error" box: only the
/// original runs then).
pub(crate) unsafe fn squad_table_for_comparison(this: usize, manager: usize) -> Option<usize> {
    if !human_record_found(this, manager) {
        return None;
    }
    let m = manager_or_current_human(manager);
    human_manager_human_manager_index(this, m).map(|k| unsafe { squad_number_table(human_manager_record_at(this, k)) })
}

/// The kinds of file a human manager keeps a folder and four recent files for (the `kind` byte of the routines):
/// 1 tactics (per tactic slot), 2 search, 3 training, anything else print; 4 is refused by the recent file routines.
pub(crate) const FILE_KIND_TACTICS: i8 = 1;

pub(crate) const FILE_KIND_TRAINING: i8 = 3;

pub(crate) const FILE_KIND_REFUSED: i8 = 4;

/// One folder or recent file path (0x104 bytes).
pub(crate) const PATH_SIZE: usize = 0x104;

/// One nickname entry (30 bytes): the person id (+0) and the nickname text (+4, up to 26 characters).
pub(crate) const NICKNAME_SIZE: usize = 0x1e;

pub(crate) const NICKNAME_MAX: usize = 0x1a;

/// `compare_int_keys`, the order of the nickname list (by person id), called through the exe by qsort and bsearch.
pub(crate) const FN_COMPARE_INT_KEYS: usize = 0x601a10;

/// Builds one tactic slot of a human manager record: only the Formation block at its start (`formation_new`: the
/// default 4-4-2 named "Uninitialised"); the rest of the slot is left as it is. Returns the slot.
/// Original: `HUMAN_TACTIC_SLOT::HUMAN_TACTIC_SLOT` (0x5fb720, human_manager.cpp, thiscall, ret 0).
pub(crate) unsafe extern "thiscall" fn construct_human_tactic_slot(this: usize) -> usize {
    covered!("rx15_2 human tactic slot");
    formation_new(this); // rx15_2: the slot's formation
    this
}

/// Comparer for `construct_human_tactic_slot`: side by side over the whole slot.
pub(crate) unsafe extern "thiscall" fn compare_construct_human_tactic_slot(this: usize) -> usize {
    let o = original_fn::<unsafe extern "thiscall" fn(usize) -> usize>(IDX_CONSTRUCT_HUMAN_TACTIC_SLOT);
    let (r, n, same, mo, mr) = crate::comparison::side_by_side(&[(this, HUMAN_TACTIC_SLOT_SIZE as usize)], || o(this), || construct_human_tactic_slot(this));
    SCOREBOARD.record(same && r == n, || format!("HUMAN_TACTIC_SLOT::HUMAN_TACTIC_SLOT({:#x}): {:?}", this, first_differences(&mo, &mr)));
    r
}
