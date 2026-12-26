use super::*;
use cm0102_base::hd;

/// Computes a 1..20 value from the person's word +4 and `nivel`: x = (w + 2 x nivel) x 0.05 + 10, then (x + 0.1 x^2) /
/// 3 + 0.5, clamped to 1..20 and truncated [inference: how well the person's attribute is known, fog of war].
pub(crate) unsafe extern "C" fn chance_to_know(person: usize, level: i8) -> i32 {
    let x = (read_i16(person + 4) as f64 + (level as f64 + level as f64)) * 0.05 + 10.0;
    let y = (x * x * 0.1 + x) * read_f64(rdata::F64_0_3333333333) + 0.5;
    ftol(if !(y > 1.0) { 1.0 } else if !(y < 20.0) { 20.0 } else { y })
}

/// Fog of war: records knowledge of `pessoa` (9-byte records in [this], by id): stamps today's date at +1 and raises
/// the knowledge level (+0). Without a scout/observer (`fonte` +0x69) the level becomes 3 (fully known); with one,
/// below level 3 a roll on the observer's judging rating decides whether the level goes up by one, jumps to 2 or to 3.
pub(crate) unsafe extern "thiscall" fn know_person(this: usize, person: usize, font: usize) {
    let font = Staff(font);
    if person == 0 || read_i32(person) >= read_i32(G_STAFF_COUNT) {
        return;
    }
    let reg = read_usize(this).wrapping_add((read_i32(person) as usize).wrapping_mul(9));
    let mut data = [0u8; 8];
    exe::date_operator_3d(reg + 1, data.as_mut_ptr() as usize, G_CURRENT_DATE);
    let obs = NonPlayer(if font.is_null() { 0 } else { font.non_player().addr() });
    let level = reg as *mut u8;
    if obs.is_null() {
        *level = 3;
        return;
    }
    if *level == 3 {
        return;
    }
    let c = exe::non_player_attribute_rating(obs, obs.judgement()) as i8;
    let r = random(c as i32) as i8;
    *level = if c < 15 && r == 0 {
        (*level).wrapping_add(1)
    } else if *level == 0 && r < 6 {
        2
    } else {
        3
    };
}

/// After a match (attribute masking / fog of war): for each side whose club is controlled by a human manager that has a
/// knowledge map, every valid player among the 20 lineup slots of the match data (substitutes only if used, +0x32 !=
/// 0xff) becomes known to that manager (`exe::fog_of_war_map_raise_knowledge`).
pub(crate) unsafe extern "stdcall" fn fog_after_match(fixture: usize, data: usize) {
    let n = || read_i32(G_STAFF_COUNT);
    for side in 0..2usize {
        let club = Club(read_usize(fixture + if side == 0 { 0x20 } else { 0x1c }));
        if exe::human_manager_is_human_club(club, 0, (1) as u32, (0) as u32, 0) == 0 {
            continue;
        }
        let q = club.manager().addr();
        if q == 0 {
            continue;
        }
        let k = n().wrapping_sub(read_i32(q)) as usize;
        let obj = read_usize(read_usize(G_FOG_OF_WAR).wrapping_add(k.wrapping_mul(4)).wrapping_sub(4));
        if obj == 0 {
            continue;
        }
        for slot in 0..20usize {
            let e = MatchRecordRow(data + side * match_record::SIDE_SIZE + match_record::ROW_STAFF_ID + slot * match_record_row::SIZE);
            let i = read_i32(e.addr());
            if i == -1 || read_i32(e.addr() + 4) == -1 || (slot > 10 && (e.minute_on() as u8) == 0xff) {
                continue;
            }
            let p = read_usize(G_STAFF_TABLE).wrapping_add((i as usize).wrapping_mul(staff::SIZE));
            if p == 0 || read_i32(p) < n() {
                exe::fog_of_war_map_raise_knowledge(obj, p, 0);
            }
        }
    }
}

/// The daily fog of war update: each of the sixteen human manager maps that exists runs its daily knowledge update.
///
/// `this` holds 16 map pointers; each non-null one gets FOG_OF_WAR_MAP::daily_update (`FN_FOG_OF_WAR_MAP_DAILY_UPDATE`,
/// thiscall, ret 0), in slot order.
/// Original: `FOG_OF_WAR::daily_update` (0x5afce0, fog_of_war.cpp, thiscall, ret 0).
pub(crate) unsafe extern "thiscall" fn fog_of_war_daily_update(this: usize) {
    let update: unsafe extern "thiscall" fn(usize) = core::mem::transmute(FN_FOG_OF_WAR_MAP_DAILY_UPDATE);
    for k in 0..16 {
        let map = read_usize(this + k * 4);
        if map != 0 {
            covered!("mwg_17 fog of war map");
            update(map);
        }
    }
}

/// Comparer for `fog_of_war_daily_update`.
pub(crate) unsafe extern "thiscall" fn compare_fog_of_war_daily_update(this: usize) {
    let before: Vec<usize> = (0..16).map(|k| read_usize(this + k * 4)).collect();
    original_fn::<unsafe extern "thiscall" fn(usize)>(IDX_FOG_OF_WAR_DAILY_UPDATE)(this);
    let same = (0..16).all(|k| read_usize(this + k * 4) == before[k]);
    SCOREBOARD.record(same, || format!("fog_of_war_daily_update({:#x}): the maps changed", this));
}

/// FOG_OF_WAR_MAP::daily_update (thiscall, ret 0): one human manager's map's daily knowledge update.
pub(crate) const FN_FOG_OF_WAR_MAP_DAILY_UPDATE: usize = 0x5b0260;

/// Rule: the fog of war starts with no maps; with attribute masking on and a save to load, the maps come from the save,
/// and when that fails each human manager gets a fresh map.
///
/// `FOG_OF_WAR::FOG_OF_WAR(save)`: clears the 16 map slots. With attribute masking on (`G_ATTRIBUTE_MASKING_ENABLED`)
/// and a save, `FOG_OF_WAR::load(save)`; when it returns 0, each of the 16 people at the end of the table
/// (`G_STAFF_COUNT - k - 1`, k = 0..15) whose classification is 1 (a human manager) gets a map through
/// `FOG_OF_WAR::add_manager_map`. A new game passes no save and starts with no maps (the human managers get theirs when
/// they are added). Returns `this`.
/// Original: `FOG_OF_WAR::FOG_OF_WAR` (0x5af630, fog_of_war.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn fog_of_war_new(this: usize, save: usize) -> usize {
    for k in 0..FOG_MAP_SLOTS {
        write_usize(this + 4 * k, 0);
    }
    if read_u8(G_ATTRIBUTE_MASKING_ENABLED) == 0 || save == 0 {
        return this;
    }
    let load: unsafe extern "thiscall" fn(usize, usize) -> u32 = core::mem::transmute(FN_FOG_OF_WAR_LOAD);
    if load(this, save) != 0 { // sx10_1: the maps came from the save
        return this;
    }
    covered!("sx10_1 fresh maps after a failed load");
    let add: unsafe extern "thiscall" fn(usize, usize) = core::mem::transmute(FN_FOG_OF_WAR_ADD_MANAGER_MAP);
    for k in 0..FOG_MAP_SLOTS {
        let person = fog_human_slot_person(k);
        if person.classification() == 1 {
            add(this, person.addr());
        }
    }
    this
}

/// Comparer for `fog_of_war_new`.
///
/// It reads the save item and allocates the maps: it cannot run twice. Only the original runs; the copy is proven by
/// the save proof (the holiday save loaded with and without the routines, levas/N/CARGA) and by the career, which
/// builds the object at the game creation.
pub(crate) unsafe extern "thiscall" fn compare_fog_of_war_new(this: usize, save: usize) -> usize {
    original_fn::<unsafe extern "thiscall" fn(usize, usize) -> usize>(IDX_FOG_OF_WAR_NEW)(this, save)
}

/// Rule: reads the fog of war from the save; saves older than fog.dat give each human manager a fresh map.
///
/// `FOG_OF_WAR::load(save)`: with a data version (`G_GAME_DATA_VERSION`, absolute value) below 0x3e036, for each of the
/// 16 people at the end of the table that is a human manager (classification 1), a new map for that manager
/// (`new FOG_OF_WAR_MAP(manager)`) in the manager's slot, whatever attribute masking says; returns 1. Otherwise: no save:
/// the fog_of_war.cpp 0x99 box and 0. The "fog.dat" item of the save (`zopen` with 0, 0x16, 4; missing: the 0xa1 box and
/// 0). The masking flag (1 byte into `G_ATTRIBUTE_MASKING_ENABLED`; short: the 0xa7 box and 0). Masking off: the item
/// closed and 1. Masking on: for each slot a presence word (short: the 0xb8 box and 0); 0 empties the slot; otherwise a
/// new map without a manager goes in the slot (allocation failed: the 0xc4 box, every map freed as in the destructor,
/// and 0) and reads itself (`FOG_OF_WAR_MAP::load`; failed: the 0xd1 box, every map freed, the item closed and 0). Then
/// the item is closed and 1.
///
/// Defects of the original: the 0xa7, 0xb8 and 0xc4 failures return without closing the save item; freeing the maps
/// after a failure leaves the slots pointing at the freed maps; maps already in the slots are overwritten without being
/// freed.
/// Original: `FOG_OF_WAR::load` (0x5af6e0, fog_of_war.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn fog_of_war_load(this: usize, save: usize) -> u32 {
    if read_i32(G_GAME_DATA_VERSION).wrapping_abs() < FOG_DAT_VERSION {
        covered!("sx10_1 save without fog.dat");
        for k in 0..FOG_MAP_SLOTS {
            let person = fog_human_slot_person(k);
            if person.classification() != 1 || person.is_null() {
                continue;
            }
            let slot = read_i32(G_STAFF_COUNT).wrapping_sub(read_i32(person.addr())).wrapping_sub(1);
            write_usize(this.wrapping_add((slot as usize).wrapping_mul(4)), fog_map_new(person.addr()));
        }
        return 1;
    }
    if save == 0 {
        show_error_at(FOG_OF_WAR_CPP, 0x99);
        return 0;
    }
    let mut z = exe::zopen(save, FOG_DAT, 0, 0x16, 4);
    if z == 0 {
        show_error_at(FOG_OF_WAR_CPP, 0xa1);
        return 0;
    }
    if exe::zread(G_ATTRIBUTE_MASKING_ENABLED, 1, 1, z) != 1 {
        show_error_at(FOG_OF_WAR_CPP, 0xa7);
        return 0;
    }
    if read_u8(G_ATTRIBUTE_MASKING_ENABLED) == 0 {
        exe::zclose(&mut z);
        return 1; // sx10_1: masking off, nothing more in fog.dat
    }
    covered!("sx10_1 maps read from the save");
    let map_load: unsafe extern "thiscall" fn(usize, usize) -> u32 = core::mem::transmute(FN_FOG_OF_WAR_MAP_LOAD);
    for k in 0..FOG_MAP_SLOTS {
        let slot = this + 4 * k;
        let mut present: u32 = 0;
        if exe::zread(&mut present as *mut u32 as usize, 4, 1, z) != 1 {
            show_error_at(FOG_OF_WAR_CPP, 0xb8);
            return 0;
        }
        if present == 0 {
            write_usize(slot, 0);
            continue;
        }
        let map = fog_map_new(0);
        write_usize(slot, map);
        if map == 0 {
            show_error_at(FOG_OF_WAR_CPP, 0xc4);
            fog_free_maps(this);
            return 0;
        }
        if map_load(map, z) == 0 {
            show_error_at(FOG_OF_WAR_CPP, 0xd1);
            fog_free_maps(this);
            exe::zclose(&mut z);
            return 0;
        }
    }
    exe::zclose(&mut z);
    1
}

/// Comparer for `fog_of_war_load`.
///
/// It reads the save item and allocates the maps: it cannot run twice. Only the original runs; the copy is proven by
/// loading the holiday save in the save proof (levas/N/CARGA).
pub(crate) unsafe extern "thiscall" fn compare_fog_of_war_load(this: usize, save: usize) -> u32 {
    original_fn::<unsafe extern "thiscall" fn(usize, usize) -> u32>(IDX_FOG_OF_WAR_LOAD)(this, save)
}

/// Rule: a map is read back from fog.dat in the order it was written: its manager, then the knowledge of every person.
///
/// `FOG_OF_WAR_MAP::load(file)`: the manager's id (4 bytes; short: the fog_of_war.cpp 0x230 box and 0); an id below 0
/// or above `G_STAFF_COUNT`: the 0x235 box and 0; otherwise the map's manager (+4) is that person. Then the knowledge
/// grid (+0): `G_STAFF_COUNT` entries of 9 bytes (the level and the date it was last raised); short: the 0x23e box and
/// 0. Returns 1.
///
/// Defect of the original: an id equal to `G_STAFF_COUNT` is accepted and points one record past the table.
/// Original: `FOG_OF_WAR_MAP::load` (0x5b0010, fog_of_war.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn fog_of_war_map_load(this: usize, file: usize) -> u32 {
    let mut owner: i32 = 0;
    if exe::zread(&mut owner as *mut i32 as usize, 4, 1, file) != 1 {
        show_error_at(FOG_OF_WAR_CPP, 0x230);
        return 0;
    }
    if owner < 0 || owner > read_i32(G_STAFF_COUNT) {
        show_error_at(FOG_OF_WAR_CPP, 0x235);
        return 0;
    }
    covered!("sx10_1 map read");
    write_usize(this + 4, staff_at(owner as isize).addr()); // +4: the map's manager
    let count = read_u32(G_STAFF_COUNT);
    if exe::zread(read_usize(this), 9, count, file) != read_u32(G_STAFF_COUNT) { // +0: the knowledge grid
        show_error_at(FOG_OF_WAR_CPP, 0x23e);
        return 0;
    }
    1
}

/// Comparer for `fog_of_war_map_load`.
///
/// It reads the open save item: it cannot run twice. Only the original runs; the copy is proven by loading a save made
/// with attribute masking on.
pub(crate) unsafe extern "thiscall" fn compare_fog_of_war_map_load(this: usize, file: usize) -> u32 {
    original_fn::<unsafe extern "thiscall" fn(usize, usize) -> u32>(IDX_FOG_OF_WAR_MAP_LOAD)(this, file)
}

/// Rule: the fog of war goes into the save as the attribute masking flag and, when masking is on, a presence word and
/// the map of each of the 16 slots.
///
/// `FOG_OF_WAR::save(save)`: no save: the fog_of_war.cpp 0xf5 box. The "fog.dat" item of the save (`zopen` with 1,
/// 0x16, 4; none: the 0xfd box). The masking flag (`G_ATTRIBUTE_MASKING_ENABLED`, 1 byte; short: the 0x103 box).
/// Masking off: the item closed. Masking on: for each slot, a presence word 1 and the map (`FOG_OF_WAR_MAP::save`) when
/// it holds one, otherwise a word 0 (a short write: the 0x116 or 0x11f box); then the item is closed.
///
/// Defect of the original: after a failed write (0x103, 0x116, 0x11f) the item is left open.
/// Original: `FOG_OF_WAR::save` (0x5afad0, fog_of_war.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn fog_of_war_save(this: usize, save: usize) {
    let (present, absent): (u32, u32) = (1, 0);
    if save == 0 {
        show_error_at(FOG_OF_WAR_CPP, 0xf5);
        return;
    }
    let mut z = exe::zopen(save, FOG_DAT, 1, 0x16, 4);
    if z == 0 {
        show_error_at(FOG_OF_WAR_CPP, 0xfd);
        return;
    }
    if exe::zwrite(G_ATTRIBUTE_MASKING_ENABLED, 1, 1, z) != 1 { // sx10_2: the masking flag
        show_error_at(FOG_OF_WAR_CPP, 0x103);
        return;
    }
    if read_u8(G_ATTRIBUTE_MASKING_ENABLED) == 0 { // sx10_2: masking off, nothing more
        exe::zclose(&mut z);
        return;
    }
    covered!("sx10_2 maps written");
    let map_save: unsafe extern "thiscall" fn(usize, usize) = core::mem::transmute(FN_FOG_OF_WAR_MAP_SAVE);
    for k in 0..FOG_MAP_SLOTS {
        let map = read_usize(this + 4 * k);
        if map != 0 {
            if exe::zwrite(&present as *const u32 as usize, 4, 1, z) != 1 {
                show_error_at(FOG_OF_WAR_CPP, 0x116);
                return;
            }
            map_save(map, z);
        } else if exe::zwrite(&absent as *const u32 as usize, 4, 1, z) != 1 {
            show_error_at(FOG_OF_WAR_CPP, 0x11f);
            return;
        }
    }
    exe::zclose(&mut z);
}

/// Comparer for `fog_of_war_save`.
///
/// It writes the save item: it cannot run twice. Only the original runs; the copy is proven by the save proof (the
/// fog.dat item of the .qst written with and without the routines).
pub(crate) unsafe extern "thiscall" fn compare_fog_of_war_save(this: usize, save: usize) {
    original_fn::<unsafe extern "thiscall" fn(usize, usize)>(IDX_FOG_OF_WAR_SAVE)(this, save)
}

/// Rule: a map goes into fog.dat as its manager's id and the knowledge of every person.
///
/// `FOG_OF_WAR_MAP::save(file)`: the id of the map's manager (+4; 4 bytes; short: the fog_of_war.cpp 0x254 box), then
/// the knowledge grid (+0): `G_STAFF_COUNT` entries of 9 bytes (short: the 0x25b box). The caller does not look at the
/// result.
/// Original: `FOG_OF_WAR_MAP::save` (0x5b0170, fog_of_war.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn fog_of_war_map_save(this: usize, file: usize) {
    let owner: i32 = read_i32(read_usize(this + 4)); // +4: the map's manager
    if exe::zwrite(&owner as *const i32 as usize, 4, 1, file) != 1 {
        show_error_at(FOG_OF_WAR_CPP, 0x254);
        return;
    }
    covered!("sx10_2 map written");
    let count = read_u32(G_STAFF_COUNT);
    if exe::zwrite(read_usize(this), 9, count, file) != read_u32(G_STAFF_COUNT) { // +0: the knowledge grid
        show_error_at(FOG_OF_WAR_CPP, 0x25b);
    }
}

/// Comparer for `fog_of_war_map_save`.
///
/// It writes the open save item: it cannot run twice. Only the original runs; the copy is proven by saving a game with
/// attribute masking on.
pub(crate) unsafe extern "thiscall" fn compare_fog_of_war_map_save(this: usize, file: usize) {
    original_fn::<unsafe extern "thiscall" fn(usize, usize)>(IDX_FOG_OF_WAR_MAP_SAVE)(this, file)
}

/// Rule: destroying the fog of war frees every map and its knowledge grid.
///
/// `FOG_OF_WAR::~FOG_OF_WAR()`: for each of the 16 slots that holds a map, its knowledge grid (+0) is freed and zeroed
/// and the map deleted (`fog_free_maps`). The slots are not cleared; the caller (free_game_data 0x82ffd4) deletes the
/// object right after.
/// Original: `FOG_OF_WAR::~FOG_OF_WAR` (0x5af6a0, fog_of_war.cpp, thiscall, ret 0).
pub(crate) unsafe extern "thiscall" fn fog_of_war_destructor(this: usize) {
    fog_free_maps(this);
}

/// Comparer for `fog_of_war_destructor`.
///
/// It frees the maps: it cannot run twice. Only the original runs; the copy runs when a game is freed (leaving it,
/// loading another save).
pub(crate) unsafe extern "thiscall" fn compare_fog_of_war_destructor(this: usize) {
    original_fn::<unsafe extern "thiscall" fn(usize)>(IDX_FOG_OF_WAR_DESTRUCTOR)(this)
}

/// A new fog of war map for `manager` (0: none), as the original's `new FOG_OF_WAR_MAP(manager)`: 8 bytes from
/// `operator new` and the map constructor (FOG_OF_WAR_MAP::FOG_OF_WAR_MAP 0x5aff00, thiscall ret 4); 0 when the
/// allocation fails.
pub(crate) unsafe fn fog_map_new(manager: usize) -> usize {
    const FOG_OF_WAR_MAP_NEW: usize = 0x5aff00; // FOG_OF_WAR_MAP::FOG_OF_WAR_MAP, thiscall(map, manager) ret 4
    let map = exe::crt_operator_new(8);
    if map == 0 {
        return 0;
    }
    let new: unsafe extern "thiscall" fn(usize, usize) -> usize = core::mem::transmute(FOG_OF_WAR_MAP_NEW);
    new(map, manager)
}

/// The person at `k` places from the end of the people table, where the 16 human managers live.
pub(crate) unsafe fn fog_human_slot_person(k: usize) -> Staff {
    staff_at((read_i32(G_STAFF_COUNT) as isize).wrapping_sub(k as isize).wrapping_sub(1))
}

/// Frees every map of the fog of war: for each of the 16 slots that holds a map, its knowledge grid (+0, `free`, the
/// field zeroed) and the map itself (`operator delete`). The slots keep pointing at the freed maps. The body of the
/// destructor, also run inline by `FOG_OF_WAR::load` after a failure.
pub(crate) unsafe fn fog_free_maps(this: usize) {
    for k in 0..FOG_MAP_SLOTS {
        let map = read_usize(this + 4 * k);
        if map == 0 {
            continue;
        }
        let grid = read_usize(map);
        if grid != 0 {
            exe::crt_free(grid);
            write_usize(map, 0);
        }
        exe::crt_operator_delete(map);
    }
}

/// The source path of fog_of_war.cpp, for the error boxes ("E:\dev\CM3\cm3 00-01\cm3\code\fog_of_war.cpp").
pub(crate) const FOG_OF_WAR_CPP: usize = 0x9cc27c;

/// The name of the fog of war item in the save archive: "fog.dat".
pub(crate) const FOG_DAT: usize = 0x9cc274;

/// The fog of war object holds one map pointer per human manager: 16 slots, the manager with id `id` at slot
/// `G_STAFF_COUNT - id - 1` (the human managers are the last people of the table).
pub(crate) const FOG_MAP_SLOTS: usize = 16;

/// The first data version whose saves carry fog.dat; older saves get fresh maps for their human managers.
pub(crate) const FOG_DAT_VERSION: i32 = 0x3e036;

/// FOG_OF_WAR::load (thiscall(fog, save) ret 4, 1 on success).
pub(crate) const FN_FOG_OF_WAR_LOAD: usize = 0x5af6e0;

/// FOG_OF_WAR_MAP::load (thiscall(map, file) ret 4, 1 on success).
pub(crate) const FN_FOG_OF_WAR_MAP_LOAD: usize = 0x5b0010;

/// FOG_OF_WAR_MAP::save (thiscall(map, file) ret 4; its result is not used).
pub(crate) const FN_FOG_OF_WAR_MAP_SAVE: usize = 0x5b0170;

/// Rule: a new map holds, for every person, what the manager knows of him at the start.
///
/// `FOG_OF_WAR_MAP::FOG_OF_WAR_MAP(manager)`: the knowledge grid (+0) of `G_STAFF_COUNT` entries of 9 bytes (`malloc`).
/// With the grid and a manager: the manager (+4), the progress text "Initialising game data" (`langlib_sprintf`) shown
/// at 0 of the people count; then each person, in table order, gets today's date (`G_CURRENT_DATE`) at +1 of his entry
/// and the level `fog_of_war_initial_knowledge_level(manager, person)` at +0, the progress moving every 1000 people; at
/// the end, the progress at the count. Returns `this`.
///
/// Defect of the original: without a grid or without a manager the manager field (+4) is left as it was (the load path
/// builds maps without a manager and reads the manager afterwards).
/// Original: `FOG_OF_WAR_MAP::FOG_OF_WAR_MAP` (0x5aff00, fog_of_war.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn fog_of_war_map_new(this: usize, manager: usize) -> usize {
    let grid = exe::crt_malloc((read_i32(G_STAFF_COUNT) as u32).wrapping_mul(9));
    write_usize(this, grid); // +0: the knowledge grid
    if grid == 0 || manager == 0 {
        return this;
    }
    write_usize(this + 4, manager); // +4: the map's manager
    let mut text = [0u8; 0xc8];
    story_lang!(text.as_mut_ptr(), FOG_INITIALISING_TEXT);
    let progress = |done: i32| {
        exe::screenmanager_send_network_status_message(G_SCREEN_MANAGER, text.as_ptr() as usize, done, read_u32(G_STAFF_COUNT), -1)
    };
    progress(0);
    let initial: unsafe extern "thiscall" fn(usize, usize, usize) -> u8 = core::mem::transmute(FN_FOG_OF_WAR_INITIAL_KNOWLEDGE_LEVEL);
    let mut person = read_usize(G_STAFF_TABLE);
    let mut k: i32 = 0;
    while k < read_i32(G_STAFF_COUNT) {
        let mut copy = [0u8; 8];
        exe::date_operator_3d(read_usize(this) + 9 * k as usize + 1, copy.as_mut_ptr() as usize, G_CURRENT_DATE);
        let level = initial(this, read_usize(this + 4), person);
        write_u8(read_usize(this) + 9 * k as usize, level); // sx10_3: the starting level
        if k % 1000 == 0 {
            progress(k);
        }
        k += 1;
        person += staff::SIZE;
    }
    let count = read_i32(G_STAFF_COUNT);
    progress(count);
    this
}

/// Comparer for `fog_of_war_map_new`.
///
/// It allocates the grid and moves the progress bar: it cannot run twice. Only the original runs; the copy is proven by
/// a game with attribute masking on (the copy builds each human manager's map).
pub(crate) unsafe extern "thiscall" fn compare_fog_of_war_map_new(this: usize, manager: usize) -> usize {
    original_fn::<unsafe extern "thiscall" fn(usize, usize) -> usize>(IDX_FOG_OF_WAR_MAP_NEW)(this, manager)
}

/// Rule: a human manager gets his own map, in the slot of his place at the end of the people table.
///
/// `FOG_OF_WAR::add_manager_map(manager)`: no manager: nothing. Otherwise a new map for him (`operator new` of 8 bytes
/// and the map constructor; a failed allocation leaves 0) in slot `G_STAFF_COUNT - id - 1`, over whatever was there.
/// Original: `FOG_OF_WAR::add_manager_map` (0x5afd70, fog_of_war.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn fog_of_war_add_manager_map(this: usize, manager: usize) {
    if manager == 0 {
        return;
    }
    let slot = read_i32(G_STAFF_COUNT).wrapping_sub(read_i32(manager)).wrapping_sub(1);
    let map = exe::crt_operator_new(8);
    let map = if map == 0 {
        0
    } else {
        let new: unsafe extern "thiscall" fn(usize, usize) -> usize = core::mem::transmute(FN_FOG_OF_WAR_MAP_NEW);
        new(map, manager)
    };
    write_usize(this.wrapping_add((slot as usize).wrapping_mul(4)), map);
}

/// Comparer for `fog_of_war_add_manager_map`.
///
/// It allocates the map: it cannot run twice. Only the original runs; the copy is proven by adding a human manager to a
/// game with attribute masking on.
pub(crate) unsafe extern "thiscall" fn compare_fog_of_war_add_manager_map(this: usize, manager: usize) {
    original_fn::<unsafe extern "thiscall" fn(usize, usize)>(IDX_FOG_OF_WAR_ADD_MANAGER_MAP)(this, manager)
}

/// Rule: every day a manager forgets a little of whom he has not seen for 540 days, never below what he always knows.
///
/// `FOG_OF_WAR_MAP::daily_update()`: for each person, in table order: a known entry (level ≠ 0) last raised more than
/// 540 days before today (`Date::days_since` on `G_CURRENT_DATE`) gets today's date and its level lowered by one; then
/// the level is raised to `fog_of_war_minimum_knowledge_level(manager, person)` when below it (signed bytes).
/// Original: `FOG_OF_WAR_MAP::daily_update` (0x5b0260, fog_of_war.cpp, thiscall, ret 0).
pub(crate) unsafe extern "thiscall" fn fog_of_war_map_daily_update(this: usize) {
    let minimum: unsafe extern "thiscall" fn(usize, usize, usize) -> u8 = core::mem::transmute(FN_FOG_OF_WAR_MINIMUM_KNOWLEDGE_LEVEL);
    let entry = |k: i32| read_usize(this) + 9 * k as usize;
    let mut person = read_usize(G_STAFF_TABLE);
    let mut k: i32 = 0;
    while k < read_i32(G_STAFF_COUNT) {
        let e = entry(k);
        if read_u8(e) != 0 && exe::date_days_since(G_CURRENT_DATE, read_u32(e + 1), read_u32(e + 5)) > FOG_FORGET_AFTER_DAYS { // sx10_3: forgotten after 540 days
            covered!("sx10_3 knowledge forgotten");
            let mut copy = [0u8; 8];
            exe::date_operator_3d(entry(k) + 1, copy.as_mut_ptr() as usize, G_CURRENT_DATE);
            write_u8(entry(k), read_u8(entry(k)).wrapping_sub(1));
        }
        let floor = minimum(this, read_usize(this + 4), person) as i8;
        if (read_u8(entry(k)) as i8) < floor {
            write_u8(entry(k), floor as u8);
        }
        k += 1;
        person += staff::SIZE;
    }
}

/// Comparer for `fog_of_war_map_daily_update`: side by side over the knowledge grid and the contract lookup global.
pub(crate) unsafe extern "thiscall" fn compare_fog_of_war_map_daily_update(this: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize)>(IDX_FOG_OF_WAR_MAP_DAILY_UPDATE);
    let regions = [(read_usize(this), 9 * read_i32(G_STAFF_COUNT).max(0) as usize), (G_CONTRACT_LOOKUP_RESULT, 4)];
    let (_, _, same, mo, mr) = crate::comparison::side_by_side(&regions, || o(this), || fog_of_war_map_daily_update(this));
    SCOREBOARD.record(same, || format!("fog_of_war_map_daily_update({:#x}): {:?}", this, first_differences(&mo, &mr)));
}

/// Rule: how well a human manager knows a person right now.
///
/// `FOG_OF_WAR_MAP::get_knowledge_level(person)`: no person or a map without a manager (+4): 0. A person beyond the
/// table (`G_STAFF_COUNT`) or attribute masking off: 3 (fully known). Also 3 when the manager has a club and the person
/// is at it, or the person's contract club (`get_contract`, left in `G_CONTRACT_LOOKUP_RESULT`) is the manager's club;
/// when both have the same national team job; when both have clubs and the person's linked club
/// (`club_get_linked_b_team`) is the manager's club. Otherwise the level stored for the person (+0 of his 9-byte entry).
/// Original: `FOG_OF_WAR_MAP::get_knowledge_level` (0x5b02f0, fog_of_war.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn fog_of_war_map_get_knowledge_level(this: usize, person: usize) -> u8 {
    let person = Staff(person);
    if person.is_null() || read_usize(this + 4) == 0 {
        return 0;
    }
    let manager = Staff(read_usize(this + 4)); // +4: the map's manager
    if read_i32(person.addr()) >= read_i32(G_STAFF_COUNT) || read_u8(G_ATTRIBUTE_MASKING_ENABLED) == 0 {
        return FOG_FULLY_KNOWN;
    }
    if !manager.club_job().is_null() {
        if person.club_job() == manager.club_job() || fog_contract_club(person) == manager.club_job().addr() {
            covered!("sx10_3 known at the manager's club");
            return FOG_FULLY_KNOWN;
        }
    }
    if !person.national_job().is_null() && person.national_job() == manager.national_job() { // sx10_3: same national team
        return FOG_FULLY_KNOWN;
    }
    if !person.club_job().is_null() && !manager.club_job().is_null() && fog_linked_club(person.club_job().addr()) == manager.club_job().addr() {
        return FOG_FULLY_KNOWN;
    }
    read_u8(read_usize(this).wrapping_add((read_i32(person.addr()) as usize).wrapping_mul(9)))
}

/// Rule: what a manager knows of a person when his map is made: everything of non-players, his national team, famous
/// people, older ones of his division and players who were at his club; partly those linked to his nation; nothing of
/// the rest.
///
/// `fog_of_war_initial_knowledge_level(manager, person)`, in order:
/// - a person without a player sheet: 3; the same national team job as the manager: 3;
/// - the links: the person's nation is the manager's (same nation); the manager's club and the person's club are in the
///   same nation, or the manager's national team club is in the person's club's nation (national link); the person's
///   club is in the manager's nation; the manager's club is in the person's nation; both clubs in the same division;
/// - famous (`fog_is_famous`; for this routine the player sheet's world reputation): 3; same division and older than
///   19: 3; at the manager's club less than 2 years ago (`player_stats_years_since_at_club`): 3;
/// - national link: `fog_initial_by_standing` with age 21; the person's club in the manager's nation: with age 23;
/// - neither the same nation nor the manager's club in the person's nation: 1 when the manager's national team is of a
///   nation with fewer than 1000 people and that nation is the person's, otherwise 0;
/// - otherwise `fog_initial_by_standing` with age 23.
/// Original: `fog_of_war_initial_knowledge_level` (0x5b03e0, fog_of_war.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn fog_of_war_initial_knowledge_level(_this: usize, manager: usize, person: usize) -> u8 {
    let (manager, person) = (Staff(manager), Staff(person));
    if person.player().is_null() {
        return FOG_FULLY_KNOWN;
    }
    let same_nation = person.nation() == manager.nation();
    if !person.national_job().is_null() && person.national_job() == manager.national_job() {
        return FOG_FULLY_KNOWN;
    }
    let (manager_club, person_club) = (manager.club_job(), person.club_job());
    let national_link = (!manager_club.is_null() && !person_club.is_null() && manager_club.nation() == person_club.nation())
        || (!manager.national_job().is_null() && !person_club.is_null() && manager.national_job().nation() == person_club.nation());
    let club_in_manager_nation = !person_club.is_null() && person_club.nation() == manager.nation();
    let manager_club_in_person_nation = !manager_club.is_null() && manager_club.nation() == person.nation();
    let same_division = !manager_club.is_null() && !person_club.is_null() && manager_club.division() == person_club.division();
    if fog_is_famous(person) {
        covered!("sx10_3 famous person");
        return FOG_FULLY_KNOWN;
    }
    if same_division && (person.age() as i8) > 0x13 { // sx10_3: older players of the division
        return FOG_FULLY_KNOWN;
    }
    if fog_was_at_club_within(person, manager_club, 2) {
        return FOG_FULLY_KNOWN;
    }
    if national_link {
        return fog_initial_by_standing(person, manager, 0x15);
    }
    if club_in_manager_nation {
        return fog_initial_by_standing(person, manager, 0x17);
    }
    if !same_nation && !manager_club_in_person_nation {
        let team = manager.national_job();
        if !team.is_null() {
            let nation = team.nation();
            if !nation.is_null() && nation.number_staff() < FOG_SMALL_NATION_STAFF && nation == person.nation() {
                return 1;
            }
        }
        return 0;
    }
    fog_initial_by_standing(person, manager, 0x17)
}

/// Rule: the least a manager keeps knowing of a person, however long since he saw him: everything of famous people, his
/// own players (and those of the linked clubs) and his national team; less of his division, his nation and the clubs
/// around.
///
/// `fog_of_war_minimum_knowledge_level(manager, person)`, in order:
/// - the links: the same nation; both clubs in the same nation; the manager's club in the person's nation; the person's
///   club in the manager's nation; both clubs in the same division;
/// - famous (`fog_is_famous`): 3; the person at the manager's club: 3; the same national team job: 3; the person's
///   contract club (`get_contract`, left in `G_CONTRACT_LOOKUP_RESULT`) is the manager's club: 3 (also when both are
///   none); the club linked to the person's club, or to his contract club (`club_get_linked_b_team`), is the manager's
///   club: 3;
/// - same division: 2;
/// - clubs in the same nation: `fog_minimum_by_standing`; the same nation or the manager's club in the person's nation:
///   the same;
/// - the person's club in the manager's nation: 1 with a reputation above 0x109a, otherwise 0;
/// - otherwise 0.
/// Original: `fog_of_war_minimum_knowledge_level` (0x5b06e0, fog_of_war.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn fog_of_war_minimum_knowledge_level(_this: usize, manager: usize, person: usize) -> u8 {
    let (manager, person) = (Staff(manager), Staff(person));
    let (manager_club, person_club) = (manager.club_job(), person.club_job());
    let same_nation = manager.nation() == person.nation();
    let clubs_same_nation = !manager_club.is_null() && !person_club.is_null() && manager_club.nation() == person_club.nation();
    let manager_club_in_person_nation = !manager_club.is_null() && manager_club.nation() == person.nation();
    let club_in_manager_nation = !person_club.is_null() && person_club.nation() == manager.nation();
    let same_division = !manager_club.is_null() && !person_club.is_null() && manager_club.division() == person_club.division();
    if fog_is_famous(person) {
        covered!("sx10_3 famous person kept");
        return FOG_FULLY_KNOWN;
    }
    if !person_club.is_null() && person_club == manager_club {
        return FOG_FULLY_KNOWN;
    }
    if !person.national_job().is_null() && person.national_job() == manager.national_job() {
        return FOG_FULLY_KNOWN;
    }
    if fog_contract_club(person) == manager.club_job().addr() {
        return FOG_FULLY_KNOWN;
    }
    if !person.club_job().is_null() && fog_linked_club(person.club_job().addr()) == manager.club_job().addr() {
        return FOG_FULLY_KNOWN;
    }
    if fog_contract_club(person) != 0 {
        let club = fog_contract_club(person);
        if fog_linked_club(club) == manager.club_job().addr() {
            return FOG_FULLY_KNOWN;
        }
    }
    if same_division {
        return 2; // sx10_3: the division floor
    }
    if clubs_same_nation {
        if let Some(level) = fog_minimum_by_standing(person) {
            return level;
        }
    }
    if same_nation || manager_club_in_person_nation {
        if let Some(level) = fog_minimum_by_standing(person) {
            return level;
        }
    }
    if club_in_manager_nation {
        return fog_reputation_above(person, FOG_KNOWN_REPUTATION) as u8;
    }
    0
}

/// Sets the font mode used for the interface text.
///
/// After the folder lookup (`font_find_folder_once`), stores `mode` in `G_FONT_MODE` when it is below the number of
/// font files. Defect of the original: the test meant -2, -1 or a file index, but every negative mode passes (a mode
/// below -2 is compared with the file count too).
/// Original: `font_set_mode` (0x5b1f30, fog_of_war.cpp, cdecl).
pub(crate) unsafe extern "C" fn font_set_mode(mode: i32) {
    font_find_folder_once();
    if mode < read_u16(font_files::COUNT) as i32 {
        covered!("sx10_12 font mode set");
        write_i32(G_FONT_MODE, mode);
    }
}

/// Returns the number of font files found in the FONTS folder (after the folder lookup).
/// Original: `font_get_file_count` (0x5b1fc0, fog_of_war.cpp, cdecl).
pub(crate) unsafe extern "C" fn font_get_file_count() -> u32 {
    font_find_folder_once();
    read_u16(font_files::COUNT) as u32
}

/// Writes a font mode's display name into `buffer` (`size` bytes, always terminated).
///
/// After the folder lookup: -2 the langlib text "Futuristic", -1 "Traditional" (both formatted into the shared buffer
/// 0xde1f64 first); a file index below the count, with the table allocated, the entry's full font name, or its file
/// name when the file has none; anything else an empty string. The copy is `strncpy` of `size` bytes, then the last byte
/// zeroed.
/// Original: `font_get_mode_name` (0x5b2040, fog_of_war.cpp, cdecl).
pub(crate) unsafe extern "C" fn font_get_mode_name(mode: i32, buffer: usize, size: i32) {
    use font_files as ff;
    font_find_folder_once();
    let name = if mode == ff::MODE_FUTURISTIC || mode == ff::MODE_TRADITIONAL {
        let langlib: unsafe extern "C" fn(usize, usize, ...) -> usize = core::mem::transmute(FN_LANGLIB_SPRINTF);
        langlib(ff::MODE_NAME_BUFFER, if mode == ff::MODE_FUTURISTIC { ff::FUTURISTIC } else { ff::TRADITIONAL }, ff::EMPTY_TEXT);
        ff::MODE_NAME_BUFFER
    } else {
        let table = read_usize(ff::TABLE);
        if table == 0 || mode < 0 || mode >= read_u16(ff::COUNT) as i32 {
            write_u8(buffer, 0);
            return;
        }
        let entry = table + mode as usize * ff::ENTRY_SIZE;
        covered!("sx10_12 font file name");
        let full = read_usize(entry + ff::ENTRY_FULL_NAME);
        if full != 0 { full } else { read_usize(entry + ff::ENTRY_FILE_NAME) }
    };
    exe::at_9466d0(buffer, name as *const u8, size as u32);
    write_u8(buffer.wrapping_add(size as usize).wrapping_sub(1), 0);
}

/// Lists the TrueType files of the FONTS folder in the font file table; returns 1 when at least one was listed.
///
/// Every file matching "*.tt?" in `font_files::FOLDER` (`file_find_first`/`file_find_next`, at most 100 files counted)
/// whose extension is .ttf, .ttc or .t2k (`font_is_font_extension`; .t2k never matches the pattern) and that opens
/// ("rb") gets an entry: its file name (`_strdup`), face index 0 and the full font name read from the file
/// (`font_read_full_name`, 0 when none). The entries are gathered in a local table of 100 and copied into a new table
/// (`operator new`, `font_files::TABLE`) at the end; no file listed returns 0 and allocates nothing.
///
/// The original loops a second time on each listed file with face index 1 and stops at the index test (collections are
/// never walked): that pass only rebuilds a local path and is left out.
///
/// Defects of the original: the count (`font_files::COUNT`) is not reset, so a second scan after a failed allocation
/// would append after entries the local table never filled; the duplicated file name leaks for files skipped by the
/// extension or that fail to open.
/// Original: `font_scan_folder` (0x5b2170, fog_of_war.cpp, cdecl).
pub(crate) unsafe extern "C" fn font_scan_folder() -> u32 {
    use font_files as ff;
    let mut pattern = [0u8; 0x104];
    exe::crt_makepath(pattern.as_mut_ptr(), 0usize, ff::FOLDER, ff::PATTERN, 0usize);
    let mut find = [0u8; 0x114];
    let mut table = [0u8; ff::MAX_FILES as usize * ff::ENTRY_SIZE];
    if exe::file_find_first(pattern.as_ptr() as usize, find.as_mut_ptr() as usize, 0) == 0 {
        loop {
            font_scan_file(find.as_ptr() as usize + file_find_state::FILE_NAME, &mut table);
            if read_u16(ff::COUNT) == ff::MAX_FILES || exe::file_find_next(find.as_mut_ptr()) != 0 {
                break;
            }
        }
    }
    exe::file_find_close(find.as_mut_ptr() as usize);
    let count = read_u16(ff::COUNT) as usize;
    if count == 0 {
        return 0;
    }
    let bytes = count * ff::ENTRY_SIZE;
    let copy = exe::crt_operator_new(bytes as u32);
    write_usize(ff::TABLE, copy);
    if copy == 0 {
        return 0;
    }
    core::ptr::copy_nonoverlapping(table.as_ptr(), copy as *mut u8, bytes);
    covered!("sx10_12 font folder scanned");
    1
}

/// Converts the four big-endian dwords of a TrueType table directory record (tag, checksum, offset, length) to host
/// order in place; returns 1.
/// Original: `ttf_swap_table_record` (0x5b25a0, fog_of_war.cpp, thiscall on the record).
pub(crate) unsafe extern "thiscall" fn ttf_swap_table_record(record: usize) -> u32 {
    for k in 0..4 {
        write_u32(record + 4 * k, read_u32(record + 4 * k).swap_bytes());
    }
    1
}

/// Converts the three big-endian words of a TrueType 'name' table header (format, count, string offset) to host order;
/// returns 1.
/// Original: `ttf_swap_name_table_header` (0x5b2650, fog_of_war.cpp, thiscall on the header).
pub(crate) unsafe extern "thiscall" fn ttf_swap_name_table_header(header: usize) -> u32 {
    for k in 0..3 {
        write_u16(header + 2 * k, read_u16(header + 2 * k).swap_bytes());
    }
    1
}

/// Converts the six big-endian words of a TrueType name record (platform, encoding, language, name id, length,
/// offset) to host order; returns 1.
/// Original: `ttf_swap_name_record` (0x5b2680, fog_of_war.cpp, thiscall on the record).
pub(crate) unsafe extern "thiscall" fn ttf_swap_name_record(record: usize) -> u32 {
    for k in 0..6 {
        write_u16(record + 2 * k, read_u16(record + 2 * k).swap_bytes());
    }
    1
}

/// Reads the string of a TrueType name record into `buffer` when the record has the wanted name id.
///
/// `file` points to the open `FILE *`. Another name id (word +6), a length (word +8) that leaves nothing after capping it
/// at `size` - 1, no file, a failed seek to storage + record offset (word +0xa) or a short read: 0. Otherwise the
/// string is terminated and the result is 1 when it does not start with a zero byte (the UTF-16 names of the Windows
/// platform start with one and are rejected).
/// Original: `ttf_read_name_string` (0x5b26e0, fog_of_war.cpp, cdecl).
pub(crate) unsafe extern "C" fn ttf_read_name_string(file: usize, record: usize, name_id: i32, storage: u32, buffer: usize, size: i32) -> u32 {
    if read_u16(record + 6) as i32 != name_id as i16 as i32 {
        return 0;
    }
    let length = (read_u16(record + 8) as i32).min(size.wrapping_sub(1));
    if length <= 0 {
        return 0;
    }
    let f = read_usize(file);
    if f == 0
        || exe::crt_fseek(f, (read_u16(record + ttf_name_record::STRING_OFFSET) as u32).wrapping_add(storage) as i32, 0) != 0
        || exe::crt_fread(buffer, length as u32, 1, f) != 1
    {
        return 0;
    }
    write_u8(buffer + length as usize, 0);
    (read_u8(buffer) != 0) as u32
}

/// Seeks the open font file (`*file`) to `offset` and reads one block of `size` bytes into `buffer`; 1 when the block
/// was read, 0 without a file, on a failed seek or a short read.
/// Original: `font_file_read_at` (0x5b2770, fog_of_war.cpp, cdecl).
pub(crate) unsafe extern "C" fn font_file_read_at(file: usize, offset: u32, buffer: usize, size: u32) -> u32 {
    let f = read_usize(file);
    if f == 0 || exe::crt_fseek(f, offset as i32, 0) != 0 {
        return 0;
    }
    (exe::crt_fread(buffer, size, 1, f) == 1) as u32
}

/// Comparer for `font_set_mode`: before the folder was scanned only the original runs (the scan allocates the table
/// and duplicates the names); afterwards side by side on the font mode.
pub(crate) unsafe extern "C" fn compare_font_set_mode(mode: i32) {
    let original = original_fn::<unsafe extern "C" fn(i32)>(IDX_FONT_SET_MODE);
    if read_u32(font_files::SCANNED) == 0 {
        return original(mode);
    }
    let (_, _, equal, mo, mr) = crate::comparison::side_by_side(&[(G_FONT_MODE, 4)], || original(mode), || font_set_mode(mode));
    SCOREBOARD.record(equal, || format!("font_set_mode({}): {:?}", mode, first_differences(&mo, &mr)));
}

/// Comparer for `font_get_file_count` (only the original before the scan, as `compare_font_set_mode`).
pub(crate) unsafe extern "C" fn compare_font_get_file_count() -> u32 {
    let original = original_fn::<unsafe extern "C" fn() -> u32>(IDX_FONT_GET_FILE_COUNT);
    if read_u32(font_files::SCANNED) == 0 {
        return original();
    }
    let (o, r) = (original(), font_get_file_count());
    SCOREBOARD.record(o == r, || format!("font_get_file_count: original {} copy {}", o, r));
    o
}

/// Comparer for `font_get_mode_name`: side by side on the buffer (only the original before the scan or with an
/// unusual size).
pub(crate) unsafe extern "C" fn compare_font_get_mode_name(mode: i32, buffer: usize, size: i32) {
    let original = original_fn::<unsafe extern "C" fn(i32, usize, i32)>(IDX_FONT_GET_MODE_NAME);
    if read_u32(font_files::SCANNED) == 0 || !(1..=0x1000).contains(&size) {
        return original(mode, buffer, size);
    }
    let (_, _, equal, mo, mr) = crate::comparison::side_by_side(&[(buffer, size as usize)], || original(mode, buffer, size),
        || font_get_mode_name(mode, buffer, size));
    SCOREBOARD.record(equal, || format!("font_get_mode_name({}) (options screen font name): {:?}", mode, first_differences(&mo, &mr)));
}

/// Comparer for `font_scan_folder`: it allocates the table and duplicates the names; only the original runs (its
/// helpers are compared on their own as it calls them). The copy is proven in Rust mode (the font list in the
/// preferences).
pub(crate) unsafe extern "C" fn compare_font_scan_folder() -> u32 {
    original_fn::<unsafe extern "C" fn() -> u32>(IDX_FONT_SCAN_FOLDER)()
}

/// Comparer for `ttf_swap_table_record`: side by side on the 16 bytes.
pub(crate) unsafe extern "thiscall" fn compare_ttf_swap_table_record(record: usize) -> u32 {
    let original = original_fn::<unsafe extern "thiscall" fn(usize) -> u32>(IDX_TTF_SWAP_TABLE_RECORD);
    let (o, r, equal, mo, mr) = crate::comparison::side_by_side(&[(record, 16)], || original(record), || ttf_swap_table_record(record));
    SCOREBOARD.record(equal && o == r, || format!("ttf_swap_table_record: {:?}", first_differences(&mo, &mr)));
    o
}

/// Comparer for `ttf_swap_name_table_header`: side by side on the 6 bytes.
pub(crate) unsafe extern "thiscall" fn compare_ttf_swap_name_table_header(header: usize) -> u32 {
    let original = original_fn::<unsafe extern "thiscall" fn(usize) -> u32>(IDX_TTF_SWAP_NAME_TABLE_HEADER);
    let (o, r, equal, mo, mr) = crate::comparison::side_by_side(&[(header, 6)], || original(header), || ttf_swap_name_table_header(header));
    SCOREBOARD.record(equal && o == r, || format!("ttf_swap_name_table_header: {:?}", first_differences(&mo, &mr)));
    o
}

/// Comparer for `ttf_swap_name_record`: side by side on the 12 bytes.
pub(crate) unsafe extern "thiscall" fn compare_ttf_swap_name_record(record: usize) -> u32 {
    let original = original_fn::<unsafe extern "thiscall" fn(usize) -> u32>(IDX_TTF_SWAP_NAME_RECORD);
    let (o, r, equal, mo, mr) = crate::comparison::side_by_side(&[(record, 12)], || original(record), || ttf_swap_name_record(record));
    SCOREBOARD.record(equal && o == r, || format!("ttf_swap_name_record: {:?}", first_differences(&mo, &mr)));
    o
}

/// Comparer for `ttf_read_name_string`: side by side on the buffer (both seek to the same absolute offset, so the
/// file is left where the original left it); only the original with an unusual size.
pub(crate) unsafe extern "C" fn compare_ttf_read_name_string(file: usize, record: usize, name_id: i32, storage: u32, buffer: usize, size: i32) -> u32 {
    let original = original_fn::<unsafe extern "C" fn(usize, usize, i32, u32, usize, i32) -> u32>(IDX_TTF_READ_NAME_STRING);
    if !(1..=0x1000).contains(&size) {
        return original(file, record, name_id, storage, buffer, size);
    }
    let (o, r, equal, mo, mr) = crate::comparison::side_by_side(&[(buffer, size as usize)],
        || original(file, record, name_id, storage, buffer, size), || ttf_read_name_string(file, record, name_id, storage, buffer, size));
    SCOREBOARD.record(equal && o == r, || format!("ttf_read_name_string(id {}): original {} copy {} {:?}", read_u16(record + 6), o, r, first_differences(&mo, &mr)));
    o
}

/// Comparer for `font_file_read_at`: side by side on the block (an absolute seek each time).
pub(crate) unsafe extern "C" fn compare_font_file_read_at(file: usize, offset: u32, buffer: usize, size: u32) -> u32 {
    let original = original_fn::<unsafe extern "C" fn(usize, u32, usize, u32) -> u32>(IDX_FONT_FILE_READ_AT);
    if !(1..=0x1000).contains(&size) {
        return original(file, offset, buffer, size);
    }
    let (o, r, equal, mo, mr) = crate::comparison::side_by_side(&[(buffer, size as usize)],
        || original(file, offset, buffer, size), || font_file_read_at(file, offset, buffer, size));
    SCOREBOARD.record(equal && o == r, || format!("font_file_read_at({:#x}, {}): original {} copy {} {:?}", offset, size, o, r, first_differences(&mo, &mr)));
    o
}

/// Builds a FONT: looks for the FONTS folder once (`font_find_folder_once`), then allocates its zeroed 0x23-byte
/// state (`operator new`, no check) into +0. Returns the object. Runs for the global FONT array before `main` (the
/// exe's static constructors), when the hooks may not be in place yet.
/// Original: `FONT::FONT` (0x5b0ab0, fog_of_war.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn font_constructor(this: usize) -> usize {
    font_find_folder_once();
    let state = exe::crt_operator_new(font_state::SIZE);
    write_usize(this, state);
    core::ptr::write_bytes(state as *mut u8, 0, font_state::SIZE as usize);
    this
}

/// Destroys a FONT: unloads it (`FONT::unload`) and frees the state block.
/// Original: `FONT::~FONT` (0x5b0b40, fog_of_war.cpp, thiscall; its prologue has the call: RELATIVAS (0x5b0b40, 3)).
pub(crate) unsafe extern "thiscall" fn font_destructor(this: usize) {
    font_unload_via_exe(this);
    exe::crt_operator_delete(read_usize(this));
}

/// Loads the font file of slot `which` into memory and opens a T2K stream on it; returns 1, or 0 on any failure.
///
/// Unloads first (`FONT::unload`). The path is the FONTS folder + the chosen file (`font_file_for`), or the built-in
/// file's path under SI_DATA (`utils_build_file_path`, copied to 0x104 bytes and terminated). The extension must be
/// .ttf, .ttc or .t2k and the face index 0 (a font inside a collection is refused). The file ("rb") is measured
/// (`fseek` to the end, `ftell`; 0 bytes fails), read whole into a new buffer (`FILE_BUFFER`) and closed; then a T2K
/// memory handler and an input stream on the buffer, and `LOADED` = 1. The scaler is only built by
/// `FONT::set_style_and_size`.
///
/// Defect of the original: when the second seek or the read fails, the buffer stays allocated until the next unload.
/// Original: `FONT::load_font_file` (0x5b0b60, fog_of_war.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn font_load_font_file(this: usize, which: i32) -> u32 {
    let state = read_usize(this);
    font_unload_via_exe(this);
    let (name, face, in_folder) = font_file_for(which);
    let mut path = [0u8; 0x104];
    if in_folder {
        exe::crt_makepath(path.as_mut_ptr(), 0usize, font_files::FOLDER, name, 0usize);
    } else {
        exe::at_9466d0(path.as_mut_ptr() as usize, exe::utils_build_file_path(font_files::SI_DATA, name) as *const u8, 0x104);
        path[0x103] = 0;
    }
    let mut ext = [0u8; 0x100];
    exe::crt_strtok(path.as_ptr() as usize, 0usize, 0usize, core::ptr::null_mut(), ext.as_mut_ptr());
    if !font_is_font_extension(&ext) || face != 0 {
        return 0;
    }
    let file = exe::crt_fopen(path.as_ptr() as usize, font_files::READ_BINARY);
    if file == 0 {
        return 0;
    }
    let size = if exe::crt_fseek(file, 0, 2) == 0 { exe::crt_ftell(file) } else { 0 };
    if size == 0 {
        exe::crt_fclose(file);
        return 0;
    }
    let buffer = exe::crt_operator_new(size as u32);
    write_usize(state + font_state::FILE_BUFFER, buffer);
    let read = exe::crt_fseek(file, 0, 0) == 0 && exe::crt_fread(buffer, size as u32, 1, file) == 1;
    exe::crt_fclose(file);
    if !read {
        return 0;
    }
    let mut err = 0u32;
    let new_mem: unsafe extern "C" fn(*mut u32) -> usize = core::mem::transmute(FN_T2K_NEW_MEM_HANDLER);
    let new_stream: unsafe extern "C" fn(usize, usize, i32, *mut u32) -> usize = core::mem::transmute(FN_T2K_NEW_INPUT_STREAM);
    let mem = new_mem(&mut err);
    write_usize(state + font_state::MEM_HANDLER, mem);
    write_usize(state + font_state::STREAM, new_stream(mem, buffer, size, &mut err));
    write_u32(state + font_state::LOADED, 1); // sx10_13: the font is loaded
    covered!("sx10_13 font file loaded");
    1
}

/// Releases everything a FONT holds and zeroes its state block.
///
/// Each cached glyph's bitmap and the glyph itself (`operator delete`), the cache array (`free`), then the T2K scaler,
/// the sfnt font, the input stream and the memory handler, then the file buffer (`operator delete`); finally the 0x23
/// bytes of the state are zeroed (the block stays allocated).
/// Original: `FONT::unload` (0x5b1940, fog_of_war.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn font_unload(this: usize) {
    use font_state as fs;
    SHARP_GLYPHS.with_borrow_mut(|g| g.1.clear());
    let state = read_usize(this);
    let mut k = 0i16;
    while (k as i32) < read_i32(state + fs::GLYPH_COUNT) {
        let glyph = read_usize(read_usize(state + fs::GLYPH_CACHE) + 4 * k as usize);
        if read_usize(glyph + font_glyph::BITMAP) != 0 {
            exe::crt_operator_delete(read_usize(glyph + font_glyph::BITMAP));
        }
        exe::crt_operator_delete(glyph);
        k = k.wrapping_add(1);
    }
    if read_usize(state + fs::GLYPH_CACHE) != 0 {
        exe::crt_free(read_usize(state + fs::GLYPH_CACHE));
    }
    let mut err = 0u32;
    for (field, release) in [(fs::SCALER, FN_T2K_DELETE_SCALER), (fs::SFNT, FN_T2K_DELETE_SFNT), (fs::STREAM, FN_T2K_DELETE_INPUT_STREAM)] {
        if read_usize(state + field) != 0 {
            let f: unsafe extern "C" fn(usize, *mut u32) = core::mem::transmute(release);
            f(read_usize(state + field), &mut err);
        }
    }
    if read_usize(state + fs::MEM_HANDLER) != 0 {
        let f: unsafe extern "C" fn(usize) = core::mem::transmute(FN_T2K_DELETE_MEM_HANDLER);
        f(read_usize(state + fs::MEM_HANDLER));
    }
    if read_usize(state + fs::FILE_BUFFER) != 0 {
        exe::crt_operator_delete(read_usize(state + fs::FILE_BUFFER));
    }
    core::ptr::write_bytes(state as *mut u8, 0, fs::SIZE as usize);
}

/// Gets the T2K scaler ready for a style and a pixel size.
///
/// When there is no scaler or the bold bits (0x1, 0x2) of `flags` differ from the state's `STYLE`, the scaler and the
/// sfnt font are deleted and rebuilt: a new sfnt font on the stream, emboldened by 1.25 (bit 1) or 1.5 (bit 2), a new
/// scaler, its settings words set to 3 and 1, and `PIXEL_SIZE` = 0. When the slant bits (0x4, 0x8) differ or the low
/// byte of `size` is not `PIXEL_SIZE`, the scaler gets a new transformation at 96 × 96 dpi: the matrix (size × 65536,
/// slant, 0, size × 65536), the slant from `font_slant`. Finally `STYLE` = the low word of `flags` and `PIXEL_SIZE` =
/// the low byte of `size`.
/// Original: `FONT::set_style_and_size` (0x5b1a00, fog_of_war.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn font_set_style_and_size(this: usize, flags: u32, size: u32) {
    use font_state as fs;
    let state = read_usize(this);
    let style = flags as u16;
    let mut err = 0u32;
    let scaler = read_usize(state + fs::SCALER);
    if scaler == 0 || (read_u16(state + fs::STYLE) ^ style) & 3 != 0 {
        if scaler != 0 {
            let delete: unsafe extern "C" fn(usize, *mut u32) = core::mem::transmute(FN_T2K_DELETE_SCALER);
            delete(scaler, &mut err);
        }
        if read_usize(state + fs::SFNT) != 0 {
            let delete: unsafe extern "C" fn(usize, *mut u32) = core::mem::transmute(FN_T2K_DELETE_SFNT);
            delete(read_usize(state + fs::SFNT), &mut err);
        }
        let mut bold = [T2K_BOLD_STYLE_FUNC, T2K_BOLD_METRICS_FUNC, 0];
        let params = if style & 3 != 0 {
            bold[2] = if style & 1 != 0 { 0x14000 } else { 0x18000 };
            bold.as_ptr() as usize
        } else {
            0
        };
        let new_sfnt: unsafe extern "C" fn(usize, u32, u32, usize, usize, *mut u32) -> usize = core::mem::transmute(FN_T2K_NEW_SFNT);
        let new_scaler: unsafe extern "C" fn(usize, usize, *mut u32) -> usize = core::mem::transmute(FN_T2K_NEW_SCALER);
        let font = new_sfnt(read_usize(state + fs::MEM_HANDLER), 2, 0, read_usize(state + fs::STREAM), params, &mut err);
        write_usize(state + fs::SFNT, font);
        let scaler = new_scaler(read_usize(font + t2k_scaler::SFNT_MEM), font, &mut err);
        write_usize(state + fs::SCALER, scaler);
        write_u16(read_usize(scaler + t2k_scaler::SETTINGS) + tt_font::CMAP_PLATFORM, 3);
        write_u16(read_usize(scaler + t2k_scaler::SETTINGS) + tt_font::CMAP_ENCODING, 1);
        write_u8(state + fs::PIXEL_SIZE, 0);
        covered!("sx10_13 font scaler rebuilt");
    }
    if (read_u16(state + fs::STYLE) ^ style) & 0xc != 0 || size as u8 != read_u8(state + fs::PIXEL_SIZE) {
        let pixels = (size & 0xff) << 16;
        let matrix = [pixels, font_slant(style, size & 0xff) as u32, 0, pixels];
        let transform: unsafe extern "C" fn(usize, u32, u32, u32, *const u32, u32, *mut u32) = core::mem::transmute(FN_T2K_NEW_TRANSFORMATION);
        transform(read_usize(state + fs::SCALER), 0, 0x60, 0x60, matrix.as_ptr(), 1, &mut err);
    }
    write_u16(state + fs::STYLE, style);
    write_u8(state + fs::PIXEL_SIZE, size as u8);
}

/// Finds a rendered glyph in the FONT's glyph cache, or renders it, and returns it.
///
/// The cache is searched in order for the character (low word of `ch`), the size (low byte) and the same low five bits
/// of `flags`; a hit moves to the front (move-to-front) and is returned. A miss takes a new slot: with 256 glyphs the
/// last one (the least recently used) is reused (its bitmap freed), otherwise the array grows by one (`realloc`) and a
/// new glyph is allocated (`operator new`, 0x21 bytes); either way it goes to the front. T2K renders the character
/// (grey levels) and the glyph takes the scaler's metrics, flags, size and character and a copy of the bitmap
/// (`font_glyph_copy`), or with flag 0x10 a blurred copy 4 pixels wider and taller (`font_glyph_blur`); the scaler's
/// memory is then purged.
/// Original: `FONT::get_cached_glyph` (0x5b1ba0, fog_of_war.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn font_get_cached_glyph(this: usize, flags: u32, size: u32, ch: u32) -> usize {
    use font_state as fs;
    let state = read_usize(this);
    let count = read_i32(state + fs::GLYPH_COUNT);
    let slot = |k: i32| read_usize(state + fs::GLYPH_CACHE) + 4 * k as usize;
    let to_front = |k: i32, glyph: usize| {
        for j in (1..=k).rev() {
            write_usize(slot(j), read_usize(slot(j - 1)));
        }
        write_usize(slot(0), glyph);
    };
    for k in 0..count {
        let glyph = read_usize(slot(k));
        if read_u16(glyph + font_glyph::CHAR) == ch as u16 && read_u8(glyph + font_glyph::PIXEL_SIZE) == size as u8
            && (read_u8(glyph + font_glyph::FLAGS) ^ flags as u8) & 0x1f == 0
        {
            to_front(k, glyph);
            return glyph;
        }
    }
    let glyph = if count == fs::GLYPH_CACHE_MAX {
        let oldest = read_usize(slot(count - 1));
        if read_usize(oldest + font_glyph::BITMAP) != 0 {
            exe::crt_operator_delete(read_usize(oldest + font_glyph::BITMAP));
        }
        oldest
    } else {
        write_i32(state + fs::GLYPH_COUNT, count + 1);
        write_usize(state + fs::GLYPH_CACHE, exe::crt_realloc(read_usize(state + fs::GLYPH_CACHE), (count as u32 + 1) * 4));
        exe::crt_operator_new(font_glyph::SIZE)
    };
    to_front(read_u16(state + fs::GLYPH_COUNT).wrapping_sub(1) as i16 as i32, glyph);
    let scaler = read_usize(state + fs::SCALER);
    let mut err = 0u32;
    let render: unsafe extern "C" fn(usize, u32, u32, u32, u32, u32, *mut u32) = core::mem::transmute(FN_T2K_RENDER_GLYPH);
    render(scaler, ch & 0xffff, 0, 0, 5, 2, &mut err);
    let grow = if flags & 0x10 != 0 { 4 } else { 0 };
    write_i32(glyph + font_glyph::LEFT, read_i32(scaler + t2k_scaler::HORIZONTAL_LEFT)); // 0xa8, the font code's "left"
    write_i32(glyph + font_glyph::TOP, read_i32(scaler + t2k_scaler::TOP));
    write_i32(glyph + font_glyph::WIDTH, read_i32(scaler + t2k_scaler::WIDTH) + grow);
    write_i32(glyph + font_glyph::ROW_BYTES, read_i32(scaler + t2k_scaler::ROW_BYTES) + grow);
    write_i32(glyph + font_glyph::HEIGHT, read_i32(scaler + t2k_scaler::HEIGHT) + grow);
    write_i32(glyph + font_glyph::ADVANCE, read_i32(scaler + t2k_scaler::ADVANCE));
    write_u16(glyph + font_glyph::FLAGS, flags as u16);
    write_u8(glyph + font_glyph::PIXEL_SIZE, size as u8);
    write_u16(glyph + font_glyph::CHAR, ch as u16);
    let bytes = read_i32(glyph + font_glyph::HEIGHT).wrapping_mul(read_i32(glyph + font_glyph::ROW_BYTES));
    let bitmap = exe::crt_operator_new(bytes as u32);
    write_usize(glyph + font_glyph::BITMAP, bitmap);
    if grow != 0 {
        font_glyph_blur(glyph, scaler);
    } else {
        core::ptr::copy_nonoverlapping(read_usize(scaler + t2k_scaler::BITMAP) as *const u8, bitmap as *mut u8, bytes as usize);
    }
    let purge: unsafe extern "C" fn(usize, u32, *mut u32) = core::mem::transmute(FN_T2K_PURGE_MEMORY);
    purge(scaler, 1, &mut err);
    glyph
}

/// Returns the width in whole pixels of the text `text` (zero-terminated 16-bit characters) in a style and size.
///
/// Not loaded: 0 (in the low word; the original leaves the state pointer's high word in eax). Otherwise sets the style
/// and size (`FONT::set_style_and_size`) and adds, for each character's glyph (`FONT::get_cached_glyph`, control
/// characters included), its advance, except for the last character, which adds the extent of its ink ((left +
/// 64 × width) × 1024 - 1, 16.16); the total is rounded to whole pixels ((total + 0x8000) >> 16).
/// Original: `FONT::get_text_width` (0x5b18a0, fog_of_war.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn font_get_text_width(this: usize, flags: u32, size: u32, text: usize) -> i32 {
    let state = read_usize(this);
    if read_u32(state + font_state::LOADED) == 0 {
        return (state & 0xffff_0000) as i32;
    }
    font_set_style_via_exe(this, flags, size);
    let mut total: i32 = 0;
    let mut k: i16 = 0;
    loop {
        let ch = read_u16(text + 2 * k as usize);
        if ch == 0 {
            break;
        }
        let glyph = font_glyph_via_exe(this, flags, size, ch as u32);
        total = if read_u16(text + 2 * (k as usize + 1)) != 0 {
            total.wrapping_add(read_i32(glyph + font_glyph::ADVANCE))
        } else {
            let ink = (read_i32(glyph + font_glyph::WIDTH) << 6).wrapping_add(read_i32(glyph + font_glyph::LEFT)) << 10;
            total.wrapping_add(ink).wrapping_sub(1) // sx10_13: the last character's ink
        };
        k = k.wrapping_add(1);
    }
    covered!("sx10_13 text width");
    total.wrapping_add(0x8000) >> 16
}

/// Comparer for `font_constructor`: it allocates the state; only the original runs.
pub(crate) unsafe extern "thiscall" fn compare_font_constructor(this: usize) -> usize {
    original_fn::<unsafe extern "thiscall" fn(usize) -> usize>(IDX_FONT_CONSTRUCTOR)(this)
}

/// Comparer for `font_destructor`: it frees; only the original runs.
pub(crate) unsafe extern "thiscall" fn compare_font_destructor(this: usize) {
    original_fn::<unsafe extern "thiscall" fn(usize)>(IDX_FONT_DESTRUCTOR)(this)
}

/// Comparer for `font_load_font_file`: it reads a file and builds T2K objects; only the original runs.
pub(crate) unsafe extern "thiscall" fn compare_font_load_font_file(this: usize, which: i32) -> u32 {
    original_fn::<unsafe extern "thiscall" fn(usize, i32) -> u32>(IDX_FONT_LOAD_FONT_FILE)(this, which)
}

/// Comparer for `font_unload`: it frees; only the original runs.
pub(crate) unsafe extern "thiscall" fn compare_font_unload(this: usize) {
    original_fn::<unsafe extern "thiscall" fn(usize)>(IDX_FONT_UNLOAD)(this)
}

/// Comparer for `font_set_style_and_size`: it rebuilds T2K objects; only the original runs.
pub(crate) unsafe extern "thiscall" fn compare_font_set_style_and_size(this: usize, flags: u32, size: u32) {
    original_fn::<unsafe extern "thiscall" fn(usize, u32, u32)>(IDX_FONT_SET_STYLE_AND_SIZE)(this, flags, size)
}

/// Comparer for `font_get_cached_glyph`: it allocates and renders through T2K; only the original runs.
pub(crate) unsafe extern "thiscall" fn compare_font_get_cached_glyph(this: usize, flags: u32, size: u32, ch: u32) -> usize {
    original_fn::<unsafe extern "thiscall" fn(usize, u32, u32, u32) -> usize>(IDX_FONT_GET_CACHED_GLYPH)(this, flags, size, ch)
}

/// Comparer for `font_get_text_width`: the original, then the copy (the second pass finds every glyph cached, in the
/// same final cache order); the callers keep the low word.
pub(crate) unsafe extern "thiscall" fn compare_font_get_text_width(this: usize, flags: u32, size: u32, text: usize) -> i32 {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, u32, u32, usize) -> i32>(IDX_FONT_GET_TEXT_WIDTH)(this, flags, size, text);
    let r = font_get_text_width(this, flags, size, text);
    SCOREBOARD.record(o as i16 == r as i16, || format!("font_get_text_width(flags {:#x}, size {}): original {} copy {}", flags, size, o as i16, r as i16));
    o
}

/// Draws the zero-terminated 16-bit text `text` on a 15 or 16-bit surface with the FONT, alpha-blending each glyph from
/// the glyph cache; returns 1, or 0 when no font file is loaded.
///
/// `flags`: 0x80 first draws the text as a drop shadow (the same call with 0x80 off, 0x10 blur and 0x40 tint on, black,
/// no callback; every flag above bit 15 is dropped too), then the text itself with 0x80 off; otherwise the style and
/// size are set (`FONT::set_style_and_size`). 0x100 draws each glyph mirrored, 0x200 draws '|' as a space; 0x20 embosses
/// (`font_paint_emboss`), 0x40 tints (`font_paint_tint`), otherwise the colour blends (`font_paint_blend`). The colour is
/// a pixel of the display format (`font_unpack`).
///
/// The pen starts at (x, y) in 16.16 and the baseline is y plus the scaler's two vertical metrics. Each character below
/// 0x20 draws nothing and does not move the pen; any other gets its glyph (`FONT::get_cached_glyph` with the flags and
/// size); with a callback, the character's box (pen, y + metric B, pen + advance, y + metric A, each rounded) is offered
/// first and a non-zero answer skips the drawing. The glyph is clipped (`font_clip_glyph`), painted and the pen moves by
/// its advance. After the text, the callback (if any) gets the empty box at the pen.
/// Original: `FONT::draw_text` (0x5b0d80, fog_of_war.cpp, thiscall, ret 0x20).
pub(crate) unsafe extern "thiscall" fn font_draw_text(this: usize, surface: usize, x: i32, y: i32, flags: u32, size: u32, colour: u32, text: usize, callback: usize) -> u32 {
    let state = read_usize(this);
    if read_u32(state + font_state::LOADED) == 0 {
        return 0;
    }
    let flags = if flags & DRAW_SHADOW != 0 {
        let flags = flags & 0xff7f;
        covered!("sx10_14 text shadow");
        font_draw_text(this, surface, x, y, flags | 0x50, size, 0, text, 0);
        flags
    } else {
        font_set_style_via_exe(this, flags, size);
        flags
    };
    let scaler = read_usize(state + font_state::SCALER);
    let top = (y as i16 as i32) << 16;
    let baseline = read_i32(scaler + t2k_scaler::METRIC_B).wrapping_add(read_i32(scaler + t2k_scaler::METRIC_A)).wrapping_add(top);
    let round = |v: i32| v.wrapping_add(0x8000) >> 16;
    let callback: Option<DrawTextCallback> = if callback != 0 { Some(core::mem::transmute(callback)) } else { None };
    let paint_colour = font_unpack(colour as u16);
    let start = (x as i16 as i32) << 16;
    let sharp = flags & (DRAW_EMBOSS | DRAW_TINT | DRAW_MIRROR | 0x10) == 0 && hd::on() && hd::is_frame(read_usize(surface + font_surface::PIXELS));
    if sharp {
        let (glyphs, end) = sharp_line(this, flags, size, text, start);
        let (row, tall) = (round(baseline), size as i32 & 0xff);
        let rect = [round(start) - tall, row - 2 * tall, round(end) + tall, row + 2 * tall];
        hd::both(rect, || draw_text_in_frame(this, surface, flags, size, paint_colour, text, callback, start, baseline, top),
            || sharp_text(this, flags, size, &glyphs, baseline, paint_colour));
    } else {
        draw_text_in_frame(this, surface, flags, size, paint_colour, text, callback, start, baseline, top);
    }
    covered!("sx10_14 text drawn");
    1
}

/// The glyphs of `font_draw_text`, from the pen `pen`.
#[allow(clippy::too_many_arguments)]
unsafe fn draw_text_in_frame(this: usize, surface: usize, flags: u32, size: u32, paint_colour: (i32, i32, i32), text: usize, callback: Option<DrawTextCallback>, mut pen: i32, baseline: i32, top: i32) {
    let state = read_usize(this);
    let round = |v: i32| v.wrapping_add(0x8000) >> 16;
    let metric = |field: usize| round(read_i32(read_usize(state + font_state::SCALER) + field).wrapping_add(top));
    let mirrored = flags & DRAW_MIRROR != 0;
    let pitch = read_i32(surface + font_surface::PITCH);
    let mut k: i16 = 0;
    loop {
        let mut ch = read_u16(text + 2 * k as usize);
        if ch == 0 {
            break;
        }
        let mut advance = 0;
        if ch >= 0x20 {
            if flags & DRAW_BAR_AS_SPACE != 0 && ch == b'|' as u16 {
                ch = b' ' as u16;
            }
            let glyph = font_glyph_via_exe(this, flags, size, ch as u32);
            advance = read_i32(glyph + font_glyph::ADVANCE);
            let skipped = match callback {
                Some(f) => f(round(pen), metric(t2k_scaler::METRIC_B), round(advance.wrapping_add(pen)), metric(t2k_scaler::METRIC_A)) != 0,
                None => false,
            };
            if !skipped {
                if let Some(clip) = font_clip_glyph(glyph, surface, pen, baseline, mirrored) {
                    let step = if mirrored { -1 } else { 1 };
                    if flags & DRAW_EMBOSS != 0 {
                        font_walk_glyph(glyph, surface, &clip, step, |p, a, px, py| font_paint_emboss(p, a, px, py, pitch));
                    } else if flags & DRAW_TINT != 0 {
                        font_walk_glyph(glyph, surface, &clip, step, |p, a, _, _| font_paint_tint(p, a, paint_colour));
                    } else {
                        font_walk_glyph(glyph, surface, &clip, step, |p, a, _, _| font_paint_blend(p, a, paint_colour));
                    }
                }
            }
        }
        pen = pen.wrapping_add(advance);
        k = k.wrapping_add(1);
    }
    if let Some(f) = callback {
        f(round(pen), metric(t2k_scaler::METRIC_B), round(pen), metric(t2k_scaler::METRIC_A));
    }
}

/// The characters of a text that show, each with its pen (16.16) from `pen`, and the pen after the last.
unsafe fn sharp_line(this: usize, flags: u32, size: u32, text: usize, mut pen: i32) -> (Vec<(u16, i32)>, i32) {
    let mut glyphs = Vec::new();
    for k in 0..0x7fff {
        let ch = match read_u16(text + 2 * k) {
            0 => break,
            0x7c if flags & DRAW_BAR_AS_SPACE != 0 => 0x20,
            ch => ch,
        };
        if ch >= 0x20 {
            glyphs.push((ch, pen));
            pen = pen.wrapping_add(read_i32(font_glyph_via_exe(this, flags, size, ch as u32) + font_glyph::ADVANCE));
        }
    }
    (glyphs, pen)
}

/// A glyph as large as it stands in the sharp picture (`cm0102_base::hd`): left and top in 1/64 pixels, a row's bytes.
struct SharpGlyph {
    left: i32,
    top: i32,
    wide: i32,
    high: i32,
    row: i32,
    shares: Vec<u8>,
}

thread_local! {
    /// The picture's scale, then by font, style, size and character. Emptied with another scale or when a font goes.
    static SHARP_GLYPHS: core::cell::RefCell<(f32, std::collections::HashMap<(usize, u8, u8, u16), SharpGlyph>)> = core::cell::RefCell::new((0.0, std::collections::HashMap::new()));
}

/// Draws the glyphs of a text into the sharp picture, made at the size they have there. The font's scaler makes them, and
/// is set back to the game's size.
unsafe fn sharp_text(this: usize, flags: u32, size: u32, text: &[(u16, i32)], baseline: i32, colour: (i32, i32, i32)) {
    let scale = hd::scale();
    let state = read_usize(this);
    let scaler = read_usize(state + font_state::SCALER);
    let mut err = 0u32;
    let mut other_size = false;
    SHARP_GLYPHS.with_borrow_mut(|(of, glyphs)| {
        if *of != scale {
            glyphs.clear();
            *of = scale;
        }
        let foot = (baseline as f32 / 65536.0 * scale).round();
        for &(ch, pen) in text {
            let glyph = glyphs.entry((this, flags as u8 & 0xf, size as u8, ch)).or_insert_with(|| {
                if !other_size {
                    let pixels = ((size & 0xff) as f32 * scale * 65536.0) as u32;
                    let matrix = [pixels, (font_slant(flags as u16, size & 0xff) as f32 * scale) as i32 as u32, 0, pixels];
                    let transform: unsafe extern "C" fn(usize, u32, u32, u32, *const u32, u32, *mut u32) = core::mem::transmute(FN_T2K_NEW_TRANSFORMATION);
                    transform(scaler, 0, 0x60, 0x60, matrix.as_ptr(), 1, &mut err);
                    other_size = true;
                }
                let render: unsafe extern "C" fn(usize, u32, u32, u32, u32, u32, *mut u32) = core::mem::transmute(FN_T2K_RENDER_GLYPH);
                render(scaler, ch as u32, 0, 0, 5, 2, &mut err);
                let of = |field: usize| read_i32(scaler + field);
                let (row, high) = (of(t2k_scaler::ROW_BYTES), of(t2k_scaler::HEIGHT));
                let count = (row * high).max(0) as usize;
                let shares = if count == 0 { Vec::new() } else { core::slice::from_raw_parts(read_usize(scaler + t2k_scaler::BITMAP) as *const u8, count).to_vec() };
                let glyph = SharpGlyph { left: of(t2k_scaler::HORIZONTAL_LEFT), top: of(t2k_scaler::TOP), wide: of(t2k_scaler::WIDTH).min(row), high, row, shares };
                let purge: unsafe extern "C" fn(usize, u32, *mut u32) = core::mem::transmute(FN_T2K_PURGE_MEMORY);
                purge(scaler, 1, &mut err);
                glyph
            });
            let left = (pen as f32 / 65536.0 * scale + glyph.left as f32 / 64.0).round() as i32;
            let top = (foot - glyph.top as f32 / 64.0).round() as i32;
            hd::stamp(left, top, glyph.wide, glyph.high, |x, y| ([colour.0, colour.1, colour.2], glyph.shares[(y * glyph.row + x) as usize] as f32 / 126.0));
        }
    });
    if other_size {
        write_u8(state + font_state::PIXEL_SIZE, 0);
        font_set_style_via_exe(this, flags, size);
    }
}

pub(crate) unsafe extern "thiscall" fn compare_font_draw_text(this: usize, surface: usize, x: i32, y: i32, flags: u32, size: u32, colour: u32, text: usize, callback: usize) -> u32 {
    let original = original_fn::<unsafe extern "thiscall" fn(usize, usize, i32, i32, u32, u32, u32, usize, usize) -> u32>(IDX_FONT_DRAW_TEXT);
    let pixels = read_usize(surface + font_surface::PIXELS);
    let bytes = 2 * read_i32(surface + font_surface::PITCH) as i64 * read_i16(surface + font_surface::HEIGHT) as i64;
    if callback != 0 || pixels == 0 || bytes <= 0 || bytes > 0x0400_0000 {
        return original(this, surface, x, y, flags, size, colour, text, callback);
    }
    let (o, r, equal, mo, mr) = crate::comparison::side_by_side(&[(pixels, bytes as usize)],
        || original(this, surface, x, y, flags, size, colour, text, callback),
        || font_draw_text(this, surface, x, y, flags, size, colour, text, callback));
    SCOREBOARD.record(equal && o == r, || format!("font_draw_text(at {},{} flags {:#x} size {} colour {:#x}): original {} copy {} {:?}",
        x as i16, y as i16, flags, size, colour as u16, o, r, first_differences(&mo, &mr)));
    o
}

/// The club of a person's contract, as the original works it out inline: `CONTRACT_MANAGER::get_contract` (its result
/// left in `G_CONTRACT_LOOKUP_RESULT`) and the club of the contract's club id; no contract: 0.
pub(crate) unsafe fn fog_contract_club(person: Staff) -> usize {
    let c = Contract(exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), person));
    write_usize(G_CONTRACT_LOOKUP_RESULT, c.addr());
    if c.is_null() {
        return 0;
    }
    club_at(c.club() as i32 as isize).addr()
}

/// The B team (or first team) linked to `club` (`club_get_linked_b_team(club, &out, 1)`).
pub(crate) unsafe fn fog_linked_club(club: usize) -> usize {
    let mut out: u32 = 0;
    exe::club_get_linked_b_team(club, &mut out, 1)
}

/// Whether `person` was at `club` less than `years` years ago (never there: no).
pub(crate) unsafe fn fog_was_at_club_within(person: Staff, club: Club, years: i16) -> bool {
    if club.is_null() || person.is_null() {
        return false;
    }
    let y = fog_years_since_at_club(person, club);
    y != -1 && y < years
}

/// The person's current reputation, of the player sheet or else of the non-player sheet, is above `limit`.
pub(crate) unsafe fn fog_reputation_above(person: Staff, limit: i16) -> bool {
    if !person.player().is_null() {
        return person.player().current_reputation() > limit;
    }
    let sheet = person.non_player();
    !sheet.is_null() && sheet.current_reputation() > limit
}

/// The person is known everywhere: an international of a big nation (the nation's reputation / 10, truncated, times
/// the caps, above 8.5) or a world reputation above 0x1482 (the player sheet's, or else the non-player sheet's). With
/// no person or no nation both checks are skipped.
pub(crate) unsafe fn fog_is_famous(person: Staff) -> bool {
    if person.is_null() || person.nation().is_null() {
        return false;
    }
    let score = (person.nation().reputation() as i32 / 10) as f64 * person.int_apps() as f64;
    if score > FOG_FAMOUS_CAPS_SCORE {
        return true;
    }
    if !person.player().is_null() {
        return person.player().world_reputation() > FOG_FAMOUS_WORLD_REPUTATION;
    }
    let sheet = person.non_player();
    !sheet.is_null() && sheet.world_reputation() > FOG_FAMOUS_WORLD_REPUTATION
}

/// The level from reputation, age and the manager's club, the same block for several of the links of
/// `fog_of_war_initial_knowledge_level`: a reputation above 0x109a: 3; older than `age_limit`: 2; at the manager's club
/// less than 3 years ago: 2; otherwise 1.
pub(crate) unsafe fn fog_initial_by_standing(person: Staff, manager: Staff, age_limit: i8) -> u8 {
    if fog_reputation_above(person, FOG_KNOWN_REPUTATION) {
        return FOG_FULLY_KNOWN;
    }
    if (person.age() as i8) > age_limit {
        return 2;
    }
    if fog_was_at_club_within(person, manager.club_job(), 3) {
        return 2;
    }
    1
}

/// The floor from reputation and age, the same block for two of the links of `fog_of_war_minimum_knowledge_level`: a
/// reputation above 0x109a: 2; older than 21: 1; otherwise none (the next link decides).
pub(crate) unsafe fn fog_minimum_by_standing(person: Staff) -> Option<u8> {
    if fog_reputation_above(person, FOG_KNOWN_REPUTATION) {
        return Some(2);
    }
    if (person.age() as i8) > 0x15 {
        return Some(1);
    }
    None
}

/// The FONTS folder lookup that `FONT::FONT`, `font_set_mode`, `font_get_file_count` and `font_get_mode_name` each do
/// inline: unless already scanned, the folder is SI_DATA\FONTS, else CM3_DATA\FONTS (`utils_build_file_path`), copied
/// into `font_files::FOLDER` (0x104 bytes, the last one zeroed) and scanned (`font_scan_folder`, through the exe); a
/// scan that lists a file marks the folder scanned. Without either folder the path is emptied and nothing is scanned
/// (the next call looks again).
pub(crate) unsafe fn font_find_folder_once() {
    use font_files as ff;
    if read_u32(ff::SCANNED) != 0 {
        return;
    }
    let mut path = exe::utils_build_file_path(ff::SI_DATA, ff::FONTS);
    if path == 0 {
        path = exe::utils_build_file_path(ff::CM3_DATA, ff::FONTS);
    }
    if path == 0 {
        write_u8(ff::FOLDER, 0);
        return;
    }
    exe::at_9466d0(ff::FOLDER, path as *const u8, 0x104);
    write_u8(ff::FOLDER + 0x103, 0);
    let scan: unsafe extern "C" fn() -> u32 = core::mem::transmute(FN_FONT_SCAN_FOLDER);
    if scan() != 0 {
        write_u32(ff::SCANNED, 1);
    }
}

/// Whether a file extension is one of the font files the game reads: ".ttf", ".ttc" or ".t2k" (`stricmp`).
pub(crate) unsafe fn font_is_font_extension(ext: &[u8]) -> bool {
    use font_files as ff;
    [ff::EXT_TTF, ff::EXT_TTC, ff::EXT_T2K].iter().any(|&e| exe::crt_stricmp(ext.as_ptr() as usize, e) == 0)
}

/// One file found by `font_scan_folder`: the entry at the current count of the local table, when the file is a font
/// file that opens; the count goes up by one.
pub(crate) unsafe fn font_scan_file(found_name: usize, table: &mut [u8]) {
    use font_files as ff;
    let name = exe::at_952f5b(found_name as *const u8);
    if name == 0 {
        return;
    }
    let mut path = [0u8; 0x104];
    let mut ext = [0u8; 0x100];
    exe::crt_makepath(path.as_mut_ptr(), 0usize, ff::FOLDER, name, 0usize);
    exe::crt_strtok(path.as_ptr() as usize, 0usize, 0usize, core::ptr::null_mut(), ext.as_mut_ptr());
    if !font_is_font_extension(&ext) {
        return;
    }
    let mut file = exe::crt_fopen(path.as_ptr() as usize, ff::READ_BINARY);
    if file == 0 {
        return;
    }
    let count = read_u16(ff::COUNT);
    let entry = table.as_mut_ptr() as usize + count as usize * ff::ENTRY_SIZE;
    write_usize(entry + ff::ENTRY_FILE_NAME, name);
    write_u16(entry + ff::ENTRY_FACE_INDEX, 0);
    write_usize(entry + ff::ENTRY_FULL_NAME, font_read_full_name(&mut file));
    exe::crt_fclose(file);
    write_u16(ff::COUNT, count.wrapping_add(1)); // sx10_12: one more font file
}

/// The full font name of an open TrueType file, `_strdup`ed, or 0.
///
/// Reads the offset table at the start of the file (12 bytes; the number of tables is the big-endian word at +4; none
/// gives 0), then each 16-byte table record (`font_file_read_at` at 12 + 16 × k, converted by
/// `ttf_swap_table_record`) until the 'name' table: its header (6 bytes at the table's offset, `ttf_swap_name_table_header`)
/// gives the record count and the string storage (table offset + string offset); each 12-byte name record
/// (`ttf_swap_name_record`) is read with `ttf_read_name_string` for name id 4 into a 255-byte buffer, and the first
/// non-empty one is the name. A record or table that cannot be read is skipped.
pub(crate) unsafe fn font_read_full_name(file: &mut usize) -> usize {
    use font_files as ff;
    let fp = &mut *file as *mut usize as usize;
    let mut head = [0u8; 12];
    if exe::crt_fseek(*file, 0, 0) != 0 || exe::crt_fread(head.as_mut_ptr() as usize, 12, 1, *file) != 1 {
        return 0;
    }
    let tables = u16::from_be_bytes([head[4], head[5]]);
    let mut record = [0u32; 4];
    let mut header = [0u16; 3];
    let mut name_record = [0u16; 6];
    let mut text = [0u8; 0x100];
    for k in 0..tables as u32 {
        if font_file_read_at(fp, 12 + 16 * k, record.as_mut_ptr() as usize, 16) == 0
            || ttf_swap_table_record(record.as_mut_ptr() as usize) == 0
            || record[0] != ff::TAG_NAME
        {
            continue;
        }
        let table_offset = record[2];
        if font_file_read_at(fp, table_offset, header.as_mut_ptr() as usize, 6) == 0
            || ttf_swap_name_table_header(header.as_mut_ptr() as usize) == 0
        {
            continue;
        }
        let storage = (header[2] as u32).wrapping_add(table_offset);
        for r in 0..header[1] as u32 {
            if font_file_read_at(fp, table_offset + 6 + 12 * r, name_record.as_mut_ptr() as usize, 12) == 0
                || ttf_swap_name_record(name_record.as_mut_ptr() as usize) == 0
            {
                continue;
            }
            if ttf_read_name_string(fp, name_record.as_ptr() as usize, ff::NAME_ID_FULL_NAME as i32, storage, text.as_mut_ptr() as usize, 0xff) != 0 {
                covered!("sx10_12 full font name");
                return exe::at_952f5b(text.as_ptr());
            }
        }
    }
    0
}

pub(crate) unsafe fn font_unload_via_exe(font: usize) {
    let unload: unsafe extern "thiscall" fn(usize) = core::mem::transmute(FN_FONT_UNLOAD);
    unload(font);
}

pub(crate) unsafe fn font_set_style_via_exe(font: usize, flags: u32, size: u32) {
    let set: unsafe extern "thiscall" fn(usize, u32, u32) = core::mem::transmute(FN_FONT_SET_STYLE_AND_SIZE);
    set(font, flags, size);
}

pub(crate) unsafe fn font_glyph_via_exe(font: usize, flags: u32, size: u32, ch: u32) -> usize {
    let glyph: unsafe extern "thiscall" fn(usize, u32, u32, u32) -> usize = core::mem::transmute(FN_FONT_GET_CACHED_GLYPH);
    glyph(font, flags, size, ch)
}

/// The file a FONT loads for slot `which` (0 small, 1 medium, 2 large, 3 symbol) and whether it comes from the FONTS
/// folder: with a chosen font file (`G_FONT_MODE` ≥ 0) the slots 0 to 2 (and any other number) use that file's entry
/// (name and face index); otherwise, and always for the symbol slot, the built-in T2K/TrueType file in SI_DATA (face
/// index 0).
pub(crate) unsafe fn font_file_for(which: i32) -> (usize, u16, bool) {
    let mode = read_i32(G_FONT_MODE);
    let builtin = match which {
        1 => FONT_FILE_MEDIUM,
        2 => FONT_FILE_LARGE,
        3 => return (FONT_FILE_SYMBOL, 0, false),
        _ => FONT_FILE_SMALL,
    };
    if mode < 0 {
        return (builtin, 0, false);
    }
    let entry = read_usize(font_files::TABLE) + mode as usize * font_files::ENTRY_SIZE;
    (read_usize(entry + font_files::ENTRY_FILE_NAME), read_u16(entry + font_files::ENTRY_FACE_INDEX), true)
}

/// The slant of a scaler transformation: `(int)(sin(angle) × size × 65536)` on the x87 with the game's `_ftol`, the
/// angle π/12 for style bit 4 and π/6 for bit 8 (the constants read from the exe); no slant gives sin(0) = 0.
pub(crate) unsafe fn font_slant(style: u16, size: u32) -> i32 {
    let factor = if style & 4 != 0 {
        rdata::F64_0_08333333333
    } else if style & 8 != 0 {
        rdata::F64_0_1666666667
    } else {
        return 0;
    };
    // [0] size, [1] _ftol, [2] the result, [3] π, [4] the factor, [5] 65536.0
    let mut m: [u32; 6] = [size, CRT_FTOL_ADDRESS, 0, 0x96a798, factor as u32, 0x96a7a0];
    core::arch::asm!(
        "mov eax, dword ptr [edi + 12]",
        "fld qword ptr [eax]",
        "mov eax, dword ptr [edi + 16]",
        "fmul qword ptr [eax]",
        "fsin",
        "fimul dword ptr [edi]",
        "mov eax, dword ptr [edi + 20]",
        "fmul qword ptr [eax]",
        "call dword ptr [edi + 4]",
        "mov dword ptr [edi + 8], eax",
        in("edi") m.as_mut_ptr(),
        clobber_abi("C"),
    );
    m[2] as i32
}

/// The blurred glyph of flag 0x10 (the drop shadow): each byte of the bigger bitmap is the sum of a 5 × 5 window of the
/// scaler's bitmap, placed 2 pixels right and down, divided by 25 (truncated).
///
/// As in the original, the window is walked row by row from 2 above and column by column from 2 to the left, and a walk
/// stops (instead of skipping) at the first row or column before the start or past the end of the new bitmap: so the two
/// top rows and the two left columns stay 0 and the blur is lopsided. Inside the window only the pixels of the source
/// (rows and columns 2 to its size + 1) count.
pub(crate) unsafe fn font_glyph_blur(glyph: usize, scaler: usize) {
    let (width, height) = (read_i32(glyph + font_glyph::WIDTH), read_i32(glyph + font_glyph::HEIGHT));
    let (src_w, src_h) = (read_i32(scaler + t2k_scaler::WIDTH), read_i32(scaler + t2k_scaler::HEIGHT));
    let (src, src_row) = (read_usize(scaler + t2k_scaler::BITMAP), read_i32(scaler + t2k_scaler::ROW_BYTES));
    let mut out = read_usize(glyph + font_glyph::BITMAP);
    for r in 0..height {
        for c in 0..width {
            let mut sum: i32 = 0;
            for dy in -2..=2 {
                let rr = r + dy;
                if rr < 0 || rr >= height {
                    break;
                }
                for dx in -2..=2 {
                    let cc = c + dx;
                    if cc < 0 || cc >= width {
                        break;
                    }
                    if rr >= 2 && rr < src_h + 2 && cc >= 2 && cc < src_w + 2 {
                        sum += read_u8(src.wrapping_add(((rr - 2) * src_row + cc - 2) as usize)) as i32; // sx10_13: the window's pixel
                    }
                }
            }
            write_u8(out, (sum as i16 as i32 / 25) as u8);
            out += 1;
        }
    }
}

/// The three 8-bit components (red, green, blue) of a 16-bit pixel in the display format, as the original unpacks
/// them: the low 3 bits of each component are zero (the green keeps 2 more in 5-6-5).
pub(crate) unsafe fn font_unpack(pixel: u16) -> (i32, i32, i32) {
    let p = pixel as u32;
    let blue = (p << 3) as u8 as i32;
    if read_u32(FONT_PIXEL_GREEN_MASK) == 0x7e0 {
        ((p >> 8) as u8 as i32 & 0xf8, (p >> 3) as u8 as i32 & 0xfc, blue)
    } else {
        ((p >> 7) as u8 as i32 & 0xf8, (p >> 2) as u8 as i32 & 0xf8, blue)
    }
}

/// Places a glyph at the pen (16.16) on the baseline (16.16) and clips it to the surface; None when nothing shows.
///
/// The box: x from (pen + (left + 32) × 1024) >> 16 over `WIDTH` pixels, y from (baseline + (32 - top) × 1024) >> 16
/// over `HEIGHT` rows (16-bit arithmetic as in the original). Outside the surface: None; otherwise the box is clamped
/// to it and the bitmap walk starts at the clamped row and at the clamped left column, or the right one when mirrored.
///
/// Defect of the original: a mirrored glyph cut by the right edge starts its walk from the clipped right column, so
/// its visible part is shifted.
pub(crate) unsafe fn font_clip_glyph(glyph: usize, surface: usize, pen: i32, baseline: i32, mirrored: bool) -> Option<GlyphClip> {
    let x = (read_i32(glyph + font_glyph::LEFT).wrapping_add(0x20) << 10).wrapping_add(pen) >> 16;
    let y = ((0x20i32.wrapping_sub(read_i32(glyph + font_glyph::TOP)) << 10).wrapping_add(baseline)) >> 16;
    let (x, y) = (x as i16, y as i16);
    let right = (read_u16(glyph + font_glyph::WIDTH) as i16).wrapping_add(x).wrapping_sub(1);
    let bottom = (read_u16(glyph + font_glyph::HEIGHT) as i16).wrapping_add(y).wrapping_sub(1);
    let (width, height) = (read_i16(surface + font_surface::WIDTH), read_i16(surface + font_surface::HEIGHT));
    if x >= width || right < 0 || y >= height || bottom < 0 {
        return None;
    }
    let clip = GlyphClip { x0: x.max(0), x1: right.min(width - 1), y0: y.max(0), y1: bottom.min(height - 1), source: 0 };
    let start = (if mirrored { clip.x1 } else { clip.x0 }) as i32;
    let row = (clip.y0 as i32 - y as i32).wrapping_mul(read_i32(glyph + font_glyph::ROW_BYTES));
    let source = read_usize(glyph + font_glyph::BITMAP).wrapping_add(row.wrapping_sub(x as i32).wrapping_add(start) as usize);
    Some(GlyphClip { source, ..clip })
}

/// Walks the clipped glyph: for each surface pixel (x, y) of the box, row by row, the glyph's coverage byte (stepping
/// backwards in the bitmap when mirrored) goes to `paint` with the pixel's address when it is not 0.
pub(crate) unsafe fn font_walk_glyph(glyph: usize, surface: usize, clip: &GlyphClip, step: isize, mut paint: impl FnMut(usize, i32, i16, i16)) {
    let (pixels, pitch) = (read_usize(surface + font_surface::PIXELS), read_i32(surface + font_surface::PITCH));
    let row_bytes = read_i32(glyph + font_glyph::ROW_BYTES) as isize;
    let mut row_source = clip.source as isize;
    for y in clip.y0..=clip.y1 {
        let line = pixels.wrapping_add(2 * (y as i32).wrapping_mul(pitch) as usize);
        let mut source = row_source;
        for x in clip.x0..=clip.x1 {
            let alpha = read_u8(source as usize) as i32;
            if alpha != 0 {
                paint(line.wrapping_add(2 * x as usize), alpha, x, y);
            }
            source += step;
        }
        row_source += row_bytes;
    }
}

/// The plain drawing: each pixel mixed towards the text colour by the coverage.
pub(crate) unsafe fn font_paint_blend(pixel: usize, alpha: i32, colour: (i32, i32, i32)) {
    let [r, g, b] = cm0102_base::fina::read(pixel).map(i32::from);
    cm0102_base::fina::write(pixel, [font_mix(r, colour.0, alpha) as u8, font_mix(g, colour.1, alpha) as u8, font_mix(b, colour.2, alpha) as u8]); // sx10_14: the text pixel
}

/// Flag 0x40 (the shadow pass): each pixel mixed towards the average of itself and the colour.
pub(crate) unsafe fn font_paint_tint(pixel: usize, alpha: i32, colour: (i32, i32, i32)) {
    let [r, g, b] = cm0102_base::fina::read(pixel).map(i32::from);
    let tint = |under: i32, ink: i32| font_mix(under, (ink + under) >> 1, alpha) as u8;
    cm0102_base::fina::write(pixel, [tint(r, colour.0), tint(g, colour.1), tint(b, colour.2)]);
}

/// Flag 0x20 (embossed): the pixel is lightened towards 7/5 of itself (capped at 255) and, when it is not on the
/// surface's first row or column, the pixel up and to the left darkened towards 3/5 of itself, both by the coverage.
pub(crate) unsafe fn font_paint_emboss(pixel: usize, alpha: i32, x: i16, y: i16, pitch: i32) {
    let light = |c: i32| font_mix(c, (c * 7 / 5).min(0xff), alpha);
    let (r, g, b) = font_unpack(read_u16(pixel));
    write_u16(pixel, font_pack(light(r), light(g), light(b)));
    if x != 0 && y != 0 {
        let corner = pixel.wrapping_add(2 * (-1 - pitch) as usize);
        let dark = |c: i32| font_mix(c, c * 3 / 5, alpha);
        let (r, g, b) = font_unpack(read_u16(corner));
        write_u16(corner, font_pack(dark(r), dark(g), dark(b)));
    }
}

/// How many years since `person` was at `club` (`player_stats_years_since_at_club`): 0 there now, -1 never.
pub(crate) unsafe fn fog_years_since_at_club(person: Staff, club: Club) -> i16 {
    let years: unsafe extern "stdcall" fn(usize, usize) -> i16 = core::mem::transmute(FN_PLAYER_STATS_YEARS_SINCE_AT_CLUB);
    years(person.addr(), club.addr())
}

/// Packs three components (their low bytes) into a 16-bit pixel in the display format.
pub(crate) unsafe fn font_pack(red: i32, green: i32, blue: i32) -> u16 {
    let (r, g, b) = (red as u8 as u16, green as u8 as u16, blue as u8 as u16);
    if read_u32(FONT_PIXEL_GREEN_MASK) == 0x7e0 {
        ((r & 0xf8) << 8) | ((g & 0xfc) << 3) | (b >> 3)
    } else {
        ((r & 0xf8) << 7) | ((g & 0xf8) << 2) | (b >> 3)
    }
}

/// Mixes a component towards `target` by `alpha` / 126 (truncated).
pub(crate) fn font_mix(current: i32, target: i32, alpha: i32) -> i32 {
    (current * (FULL_INK - alpha) + target * alpha) / FULL_INK
}

/// FOG_OF_WAR_MAP::FOG_OF_WAR_MAP (thiscall(map, manager) ret 4, returns the map).
pub(crate) const FN_FOG_OF_WAR_MAP_NEW: usize = 0x5aff00;

/// fog_of_war_initial_knowledge_level (thiscall(map, manager, person) ret 8, the level in al).
pub(crate) const FN_FOG_OF_WAR_INITIAL_KNOWLEDGE_LEVEL: usize = 0x5b03e0;

/// fog_of_war_minimum_knowledge_level (thiscall(map, manager, person) ret 8, the level in al).
pub(crate) const FN_FOG_OF_WAR_MINIMUM_KNOWLEDGE_LEVEL: usize = 0x5b06e0;

/// player_stats_years_since_at_club (stdcall(person, club), the years as a word; -1 never there).
pub(crate) const FN_PLAYER_STATS_YEARS_SINCE_AT_CLUB: usize = 0x7c6e30;

/// "Initialising game data", the progress text while a map is built.
pub(crate) const FOG_INITIALISING_TEXT: usize = 0x9cc2ac;

/// A knowledge level drops by one when it was last raised more than this many days ago.
pub(crate) const FOG_FORGET_AFTER_DAYS: i32 = 0x21c;

/// The knowledge levels: 0 unknown, 1 and 2 partly known, 3 fully known.
pub(crate) const FOG_FULLY_KNOWN: u8 = 3;

/// Above this reputation (`current_reputation`, player or non-player) a person is known nationally.
pub(crate) const FOG_KNOWN_REPUTATION: i16 = 0x109a;

/// Above this world reputation a person is known everywhere.
pub(crate) const FOG_FAMOUS_WORLD_REPUTATION: i16 = 0x1482;

/// Above this score (the nation's reputation / 10 × the person's caps) an international is known everywhere.
pub(crate) const FOG_FAMOUS_CAPS_SCORE: f64 = 8.5;

/// A national team's nation with fewer people than this in the database is small enough for its manager to know all
/// of its people.
pub(crate) const FOG_SMALL_NATION_STAFF: i32 = 1000;

/// font_scan_folder (cdecl, no arguments): lists the TrueType files of the FONTS folder.
pub(crate) const FN_FONT_SCAN_FOLDER: usize = 0x5b2170;

/// The T2K library in the exe (cdecl; every call ends with a pointer to an error code the game never reads)
/// [inference: the names, from the T2K API and the arguments].
pub(crate) const FN_T2K_NEW_MEM_HANDLER: usize = 0x9441a0; // (&err) -> mem

pub(crate) const FN_T2K_DELETE_MEM_HANDLER: usize = 0x944300; // (mem)

pub(crate) const FN_T2K_NEW_INPUT_STREAM: usize = 0x9416c0; // (mem, data, size, &err) -> stream

pub(crate) const FN_T2K_DELETE_INPUT_STREAM: usize = 0x941760; // (stream, &err)

pub(crate) const FN_T2K_NEW_SFNT: usize = 0x942ff0; // (mem, 2, 0, stream, style params or 0, &err) -> font

pub(crate) const FN_T2K_DELETE_SFNT: usize = 0x943f30; // (font, &err)

pub(crate) const FN_T2K_NEW_SCALER: usize = 0x93dd90; // (font mem, font, &err) -> scaler

pub(crate) const FN_T2K_DELETE_SCALER: usize = 0x93fa90; // (scaler, &err)

pub(crate) const FN_T2K_NEW_TRANSFORMATION: usize = 0x93de70; // (scaler, 0, 0x60, 0x60, &matrix, 1, &err)

pub(crate) const FN_T2K_RENDER_GLYPH: usize = 0x93e8c0; // (scaler, char, 0, 0, 5, 2, &err)

pub(crate) const FN_T2K_PURGE_MEMORY: usize = 0x93e780; // (scaler, 1, &err)

/// The emboldening style functions and their strength (1.25 for style bit 1, 1.5 for bit 2) [inference].
pub(crate) const T2K_BOLD_STYLE_FUNC: u32 = 0x93d870;

pub(crate) const T2K_BOLD_METRICS_FUNC: u32 = 0x93d820;

/// FONT methods called through the exe (each hooked in this item).
pub(crate) const FN_FONT_UNLOAD: usize = 0x5b1940; // thiscall(font)

pub(crate) const FN_FONT_SET_STYLE_AND_SIZE: usize = 0x5b1a00; // thiscall(font, flags, size) ret 8

pub(crate) const FN_FONT_GET_CACHED_GLYPH: usize = 0x5b1ba0; // thiscall(font, flags, size, char) ret 0xc -> glyph

/// The built-in font files (in SI_DATA) and the C runtime's `_ftol`.
pub(crate) const FONT_FILE_SMALL: usize = 0x9cc30c; // "small.t2k"

pub(crate) const FONT_FILE_MEDIUM: usize = 0x9cc2e8; // "medium.t2k"

pub(crate) const FONT_FILE_LARGE: usize = 0x9cc2f4; // "large.t2k"

pub(crate) const FONT_FILE_SYMBOL: usize = 0x9cc300; // "symbol.ttf"

pub(crate) const CRT_FTOL_ADDRESS: u32 = 0x945640;

/// The green mask of the display's pixel format (0x7e0: 5-6-5, otherwise 5-5-5).
pub(crate) const FONT_PIXEL_GREEN_MASK: usize = 0xae316c;

/// The `FONT::draw_text` flags read by the drawing itself (the low five bits go to the glyph: bold, slant, blur 0x10).
pub(crate) const DRAW_EMBOSS: u32 = 0x20;

pub(crate) const DRAW_TINT: u32 = 0x40;

pub(crate) const DRAW_SHADOW: u32 = 0x80;

pub(crate) const DRAW_MIRROR: u32 = 0x100;

pub(crate) const DRAW_BAR_AS_SPACE: u32 = 0x200;

/// The callback a caller may give `FONT::draw_text` (cdecl): the box of each character (left, top, right, bottom, the
/// two vertical metrics) and a last empty box at the pen's end; a non-zero answer skips drawing that character.
pub(crate) type DrawTextCallback = unsafe extern "C" fn(i32, i32, i32, i32) -> i32;

/// The coverage scale of the glyph bitmaps (a byte of 126 is full ink).
pub(crate) const FULL_INK: i32 = 0x7e;

/// The part of a glyph that falls on the surface: the clipped box on the surface and where the walk starts in the
/// glyph's bitmap.
pub(crate) struct GlyphClip {
    pub(crate) x0: i16,
    pub(crate) x1: i16,
    pub(crate) y0: i16,
    pub(crate) y1: i16,
    /// The bitmap byte of (x0, y0) for the walk (the mirrored walk starts at the right end).
    pub(crate) source: usize,
}
