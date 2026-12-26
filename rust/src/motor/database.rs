use super::*;

/// Database.cpp's path, for the error boxes.
pub(crate) const DATABASE_CPP: usize = 0x9b5ac8;

/// The eng.lng name tables ([`G_ENGLISH_NAME_TABLES`]), loaded on first use as the `*_get_english_*` routines do: a
/// 0x40-byte object (`new`, the row pointers +0x20..+0x3c zeroed) filled by `eng_lng_load_tables`, stored even when
/// `new` failed (0). The original's SEH frame only frees the object if the load throws.
pub(crate) unsafe fn english_name_tables() -> usize {
    let mut t = read_usize(G_ENGLISH_NAME_TABLES);
    if t == 0 {
        t = exe::crt_operator_new(0x40);
        if t != 0 {
            for k in (0x20..0x40).step_by(4) {
                write_u32(t + k, 0);
            }
            eng_lng_load_tables(t);
        }
        write_usize(G_ENGLISH_NAME_TABLES, t);
    }
    t
}

/// does `b` have `a` among its three favourites (+0x9b, +0x9f, +0xa3)? Compared by the result
/// Original: `favourite_of` (0x547790, cdecl).
pub(crate) unsafe extern "C" fn favourite_of(a: usize, b: usize) -> u32 {
    if a == 0 || b == 0 {
        return 0;
    }
    [0x9b, 0x9f, 0xa3].iter().any(|&o| read_usize(b + o) == a) as u32
}

/// does `b` have `a` among its three rejected (+0xa7, +0xab, +0xaf)? Compared by the result
/// Original: `rejected_by` (0x5477d0, cdecl).
pub(crate) unsafe extern "C" fn rejected_by(a: usize, b: usize) -> u32 {
    if a == 0 || b == 0 {
        return 0;
    }
    [0xa7, 0xab, 0xaf].iter().any(|&o| read_usize(b + o) == a) as u32
}

/// Liga as unidades da fita do fechamento (`exe::update_player_reputation_after_match`, `exe::update_manager_reputation_after_match`, `exe::match_eng_compute_club_reputation` e o conteudo da 0x68d0d0).
pub(crate) static RECORD_WRAP_UP: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// True when the fechamento call taping is switched on (RECORD_WRAP_UP) and a recording tape is open.
pub(crate) fn is_recording_wrap_up_calls() -> bool {
    RECORD_WRAP_UP.load(std::sync::atomic::Ordering::Relaxed) && is_recording()
}

/// The match wrap-up: `0x6d1cc0` (cdecl, `match_eng.cpp`, called by the engine step `0x6b98c0`) with the calls that
/// touch things outside the engine injected.
///
/// Injected: `0x6d26b0` (each player's player sheet), `0x6d3610` and `0x6d3de0` (the reputations), `0x68d0d0` (copying
/// an event into list [`0xb67dc8`]).
///
/// With the day's event list (`+0x478e`) and the match (`+0x4792`, `+0x40` set), it walks the events (`0x68d1b0`):
/// `0x82` goes to the list; `0x1e` (offer?) by the score (`+0x43`/`+0x44`, a draw by the clubs' strength `+0x80` ×
/// 1.2/0.8) and by the manager on the other side (`+0xd3`, `0x544410` drawn against 20 or 5, `+0x14` > 5) marks the
/// event (`+0xe` 1, `+0xf` the manager) or compares it with the strength of the event's club (`+0x80` with two random
/// draws of 1000, or above 7000; on the other side, 1 in 4) and marks it (`+0xe` 0, `+0xf` −1); the others, of the
/// match player: for 6 by the marks `+0x24`/`+0x23`, for the rest with `+0x1b` < 7 by random draw(`+0x17`).
///
/// Then, per side, each player on the pitch (substitutes only if they came on, `+0x1f`) with a player sheet and a
/// contract: `0x6d26b0` with the rating `+0x1b`; with the list: outside national teams and friendlies, not being the
/// manager, a player who went off (`+0x20`) without being substituted back (`+0x22`) and with a contract (`+0x3d`) and
/// reputation (`+0xb` > 4250) may ask to leave (event 0xa, 0x4000000) by random draws of `+0x1a2`, `+0x5d`, stamina
/// (`+0x4d`) and `+0x57`/`+0x5b`; the unhappiness (−`+0x31`, +10 against the rival `+0xb3`/`+0xb7`/`+0xbb` or rejected
/// by the opponent `0x5477d0`, −10 if his favourite `0x547790`, +10/−20 by the preferences `0x547d30`/`0x547d60`)
/// against random draw((`+0x5a` × `+0x5b` × `+0x5d` + 20) × 100) generates event 0xb.
///
/// The average of the ratings by minutes played (90 in the fast engine; `+0x21`/`+0x20`/minute, minus the entry
/// `+0x1f`), −0.25 at home (`+0x18`) or +0.25 away, goes to `0x6d3610` and, outside national teams, `0x6d3de0`. Without
/// minutes the average is 0 (the original kept the previous side's, stack garbage for the 1st side; fixed).
pub(crate) unsafe fn match_wrap_up_with(m: Engine, call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32) {
    let contract: unsafe extern "thiscall" fn(usize, usize, usize) -> usize = core::mem::transmute(FN_CONTRACT_MANAGER_GET_CONTRACT_FOR_CLUB);
    let list_global = || read_usize(G_MATCH_DAY_PLAYER_INCIDENT_LIST);
    // puts a copy of the block (0x19 bytes) in the events list (the content is checked on the tape)
    let event = |call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32, p: usize| {
        request_buffers(&[(p, 0x19)], &[]);
        call(FN_LLIST_ADD_TAIL, list_global(), [0, 0x19, 0, 0, 0]);
    };
    let fixture = || m.r#match();
    let person_of = |id: i32| read_usize(G_STAFF_TABLE).wrapping_add(id as usize * staff::SIZE);
    let list = Llist(m.event_list());
    if !list.is_null() && list_global() != 0 && fixture() != 0 && read_i8(fixture() + fixture::HOME_SIDE_MARK) != 0 {
        list.set_cursor(((list.head() as u32)) as usize);
        let mut i: i8 = 0;
        while (i as i16) < read_i16(list.addr()) {
            let e = exe::llist_get_next(list);
            if e == 0 {
                break;
            }
            let kind = read_i16(e + match_incident::KIND);
            covered!("match_wrap_up day event");
            let mark = |value: u8, who: u32| {
                write_u8(e + match_incident::OUTCOME, value);
                write_u32(e + match_incident::RESPONDER_ID, who);
            };
            let pt = fixture();
            let club_ev = || read_usize(G_CLUB_TABLE).wrapping_add(read_usize(e + match_incident::CLUB_ID) * club::SIZE);
            let injury_word_0c = || read_i16(read_usize((person_of(read_i32(e))) + staff::PLAYER) + player_sheet::CURRENT_REPUTATION);
            if kind == 0x82 {
                event(call, e);
            } else if kind == 0x1e {
                let (c1c, c20) = (read_usize(pt + fixture::HOME_CLUB), read_usize(pt + fixture::AWAY_CLUB));
                if read_i8(e + match_incident::SIDE) != 0 {
                    let (a, b) = (read_i8(pt + fixture::HOME_GOALS), read_i8(pt + fixture::AWAY_GOALS));
                    let ok = b < a || (b == a && (read_i16(c1c + club::REPUTATION) as f64) < read_i16(c20 + club::REPUTATION) as f64 * read_f64(rdata::F64_0_7));
                    let t = read_usize(c20 + club::ASSISTANT_MANAGER);
                    if ok && t != 0 && read_usize(t + staff::NON_PLAYER) != 0 {
                        let x = read_usize(t + staff::NON_PLAYER);
                        let r1 = random((exe::non_player_attribute_rating(x, (read_i8(x + non_player::JUDGEMENT) as u8 as u32) as i8) as i8) as i32);
                        if r1 > random(0x14) && read_i8(x + non_player::DISCIPLINE) > 5 {
                            covered!("match_wrap_up offer accepted");
                            mark(1, read_u32(t));
                            event(call, e);
                        } else {
                            let rep = injury_word_0c();
                            let r = random(1000);
                            let strength = read_i16((club_ev()) + club::REPUTATION) as i32 - r + random(1000);
                            if rep as i32 > strength || rep > 7000 {
                                mark(0, u32::MAX);
                                event(call, e);
                            }
                        }
                    }
                } else {
                    let (a, b) = (read_i8(pt + fixture::HOME_GOALS), read_i8(pt + fixture::AWAY_GOALS));
                    let ok = b > a || (b == a && (read_i16(c20 + club::REPUTATION) as f64) < read_i16(c1c + club::REPUTATION) as f64 * read_f64(rdata::F64_0_6));
                    let t = read_usize(c1c + club::ASSISTANT_MANAGER);
                    if ok && t != 0 && read_usize(t + staff::NON_PLAYER) != 0 {
                        let x = read_usize(t + staff::NON_PLAYER);
                        if random((exe::non_player_attribute_rating(x, (read_i8(x + non_player::JUDGEMENT) as u8 as u32) as i8) as i8) as i32) > 5 && read_i8(x + non_player::DISCIPLINE) > 5 {
                            covered!("match_wrap_up offer accepted");
                            mark(1, read_u32(t));
                            event(call, e);
                        } else {
                            if injury_word_0c() > read_i16((club_ev()) + club::REPUTATION) && random(4) == 0 {
                                mark(0, u32::MAX);
                            }
                            event(call, e);
                        }
                    }
                }
            } else {
                let person = person_of(read_i32(e));
                if person != 0 {
                    // the event’s player on one of the two sides
                    let achar = |side: usize| (0..20usize).find(|&k| {
                        let p = m.player(side as i8, k).addr();
                        read_usize(p + match_player::STAFF) == person && read_i8(p + match_player::POSITION) >= 0
                    });
                    let found = achar(0).map(|k| (k, 0)).or_else(|| achar(1).map(|k| (k, 1)));
                    if let Some((k, side)) = found {
                        let p = m.player(side as i8, k).addr();
                        let vale = if kind == 6 {
                            covered!("match_wrap_up type 6 event");
                            read_i8(p + match_player::YELLOW_CARDS) == 2 || read_i8(p + match_player::RED_CARDS) != 0
                        } else {
                            read_i8(p + match_player::MATCH_GRADE) < 7 && random(read_i8(p + match_player::MATCH_FORM) as i32) == 0
                        };
                        if vale {
                            covered!("match_wrap_up player event");
                            mark(0, u32::MAX);
                            event(call, e);
                        }
                    }
                }
            }
            i = i.wrapping_add(1);
        }
    }
    let mut average = 0f64;
    for side in 0..2usize {
        let (mut soma, mut somap) = (0i32, 0i32);
        let pt = fixture();
        let (meu, outro) = if side == 0 { (read_usize(pt + fixture::HOME_CLUB), read_usize(pt + fixture::AWAY_CLUB)) } else { (read_usize(pt + fixture::AWAY_CLUB), read_usize(pt + fixture::HOME_CLUB)) };
        for k in 0..20usize {
            let p = m.player(side as i8, k).addr();
            if k > 10 && read_i8(p + match_player::MINUTE_ON) == -1 {
                continue;
            }
            let person = read_usize(p + match_player::STAFF);
            if person != 0 && read_usize(p + match_player::PLAYER) != 0 && *(person as *const i32) < read_i32(G_STAFF_COUNT) {
                call(FN_UPDATE_PLAYER_REPUTATION_AFTER_MATCH, p, [person as u32, meu as u32, outro as u32, (read_i8(p + match_player::MATCH_GRADE) as f32).to_bits(), read_u8(m.addr()) as u32 | 1 << 8]);
                if list_global() != 0 && exe::database_is_national_team(meu) == 0 && read_i8(pt + fixture::HOME_SIDE_MARK) != 0 {
                    let ct = Contract(contract(read_usize(G_CONTRACT_MANAGER), person, meu));
                    if !ct.is_null()
                        && meu != 0
                        && person != read_usize(meu + club::MANAGER)
                        && read_usize(pt + fixture::COMPETITION) != 0
                        && exe::friendly_is_friendly_competition(read_usize(G_FRIENDLY), read_usize(pt + fixture::COMPETITION)) == 0
                        && read_i8(p + match_player::MINUTE_OFF) != -1
                        && read_i8(p + match_player::INJURY_MINUTE) == -1
                        && ct.happiness() > 0
                        && read_i16(read_usize(p + match_player::PLAYER) + player_sheet::CURRENT_REPUTATION) > 0x109a
                        && fixture() != 0
                        && read_i8(fixture() + fixture::HOME_SIDE_MARK) != 0
                    {
                        let r1 = random(ftol(read_f32(p + match_player::CONFIDENCE) as f64));
                        if r1 > random(100) {
                            let r3 = random(read_i8(person + staff::TEMPERAMENT) as i32);
                            if r3 < random(10) {
                                let f = read_f32(p + match_player::STAMINA);
                                if ((random(0x5dc) + 0x1d4c) as f64) < f as f64 {
                                    let b5b = read_i8(person + staff::PROFESSIONALISM);
                                    if b5b < 6 && read_i8(person + staff::AMBITION) > 10 {
                                        let r6 = random(read_i8(person + staff::AMBITION) as i32);
                                        if random(b5b as i32) < r6 {
                                            covered!("match_wrap_up asks to leave");
                                            let mut ev = [0u8; 0x19];
                                            ev[..4].copy_from_slice(&read_u32(person).to_le_bytes());
                                            ev[4..8].copy_from_slice(&read_u32(meu).to_le_bytes());
                                            ev[8..12].copy_from_slice(&0x4000000u32.to_le_bytes());
                                            ev[0xd] = side as u8;
                                            ev[0xf..0x13].copy_from_slice(&u32::MAX.to_le_bytes());
                                            ev[0x13..0x15].copy_from_slice(&10u16.to_le_bytes());
                                            event(call, ev.as_ptr() as usize);
                                        }
                                    }
                                }
                            }
                        }
                    }
                    // a insatisfacao
                    let mut x = -(read_i16(p + match_player::MATCH_TEMPER) as i32);
                    if [0xb3, 0xb7, 0xbb].iter().any(|&o| read_usize(meu + o) == outro) {
                        x += 10;
                    }
                    if exe::club_dislikes_staff(person, outro) != 0 {
                        x += 10;
                    } else if exe::club_favours_staff(person, outro) != 0 {
                        x -= 10;
                    }
                    if exe::staff_dislikes_club(person, outro) != 0 {
                        x += 10;
                    } else if exe::staff_favours_club(person, outro) != 0 {
                        x -= 20;
                    }
                    let (a, b, c) = (read_i8(person + staff::PRESSURE) as i32, read_i8(person + staff::PROFESSIONALISM), read_i8(person + staff::TEMPERAMENT));
                    if b < 6 && c < 10 {
                        let r1 = random((a * b as i32 * c as i32 + 0x14) * 100);
                        if r1 < random(x + 0x32) {
                            covered!("match_wrap_up unhappy");
                            let mut ev = [0u8; 0x19];
                            ev[..4].copy_from_slice(&read_u32(person).to_le_bytes());
                            ev[4..8].copy_from_slice(&read_u32(meu).to_le_bytes());
                            ev[0xd] = side as u8;
                            ev[0xf..0x13].copy_from_slice(&u32::MAX.to_le_bytes());
                            ev[0x13..0x15].copy_from_slice(&11u16.to_le_bytes());
                            event(call, ev.as_ptr() as usize);
                        }
                    }
                }
            }
            // the minutes played
            let minute = (m.clock() as i32 / 11) as i8;
            let v: i8 = if k >= 11 {
                let c = read_i8(p + match_player::MINUTE_ON);
                if c == -1 {
                    continue;
                }
                let end = if read_i8(p + match_player::MINUTE_LEFT_PITCH) > -1 { read_i8(p + match_player::MINUTE_LEFT_PITCH) } else if read_i8(p + match_player::MINUTE_OFF) > -1 { read_i8(p + match_player::MINUTE_OFF) } else { minute };
                end.wrapping_sub(c)
            } else if read_u8(m.addr()) != 0 {
                0x5a
            } else if read_i8(p + match_player::MINUTE_LEFT_PITCH) > -1 {
                read_i8(p + match_player::MINUTE_LEFT_PITCH)
            } else if read_i8(p + match_player::MINUTE_OFF) > -1 {
                read_i8(p + match_player::MINUTE_OFF)
            } else {
                minute
            };
            if v == 0 {
                continue;
            }
            soma += v as i32;
            somap += read_i8(p + match_player::MATCH_GRADE) as i32 * v as i32;
        }
        // fix (DEFEITOS_DO_ORIGINAL 0x6d1cc0): a side without minutes kept the previous side's average (stack garbage
        // for the first side); it gets 0, as the copy already did for the first side
        if soma == 0 && side == 1 && average != 0.0 {
            fixed!("0x6d1cc0", "side without minutes: average 0 (the original would keep the other side's {})", average);
            average = 0.0;
        }
        if soma != 0 {
            let q = somap as f64 / soma as f64;
            average = if read_usize(pt + fixture::STADIUM) == read_usize(meu + club::STADIUM) { q - read_f64(rdata::F64_0_1) } else { q + read_f64(rdata::F64_0_2) };
        }
        covered!(if soma != 0 { "match_wrap_up media do lado" } else { "match_wrap_up lado sem minutos" });
        let value = (average as f32).to_bits();
        let alt = read_u8(m.addr()) as u32;
        call(FN_UPDATE_MANAGER_REPUTATION_AFTER_MATCH, m.addr() + engine::MATCH_MANAGERS + side * 0xd0, [meu as u32, outro as u32, pt as u32, value, alt | 1 << 8]);
        if exe::database_is_national_team(meu) == 0 {
            call(FN_MATCH_ENG_COMPUTE_CLUB_REPUTATION, m.addr(), [side as u32, value, alt | 1 << 8, 0, 0]);
        }
    }
}

/// Real dispatcher for the calls injected into fechamento: player/manager reputation updates (`exe::update_player_reputation_after_match`, `exe::update_manager_reputation_after_match`),
/// club reputation (`exe::match_eng_compute_club_reputation`) or adding the requested block to the incident list (0x68d0d0).
pub(crate) unsafe fn dispatch_wrap_up_call(routine: usize, this: usize, a: [u32; 5]) -> u32 {
    let m = |p: MatchPlayer| p.engine();
    match routine {
        0x6d26b0 => {
            let f: unsafe extern "C" fn(usize, usize, usize, usize, usize, f32, u32, u32) = core::mem::transmute(FN_UPDATE_PLAYER_REPUTATION_AFTER_MATCH);
            f(this, a[0] as usize, a[1] as usize, a[2] as usize, read_usize((m(MatchPlayer(this))).addr() + engine::MATCH), f32::from_bits(a[3]), a[4] & 0xff, (a[4] >> 8) & 0xff);
        }
        0x6d3610 => {
            let f: unsafe extern "C" fn(usize, usize, usize, usize, f32, u8, u8) = core::mem::transmute(FN_UPDATE_MANAGER_REPUTATION_AFTER_MATCH);
            f(this, a[0] as usize, a[1] as usize, a[2] as usize, f32::from_bits(a[3]), a[4] as u8, (a[4] >> 8) as u8);
        }
        0x6d3de0 => {
            let f: unsafe extern "C" fn(usize, i8, f32, u8, u8) = core::mem::transmute(FN_MATCH_ENG_COMPUTE_CLUB_REPUTATION);
            f(this, a[0] as u8 as i8, f32::from_bits(a[1]), a[2] as u8, (a[2] >> 8) as u8);
        }
        _ => {
            // 0x68d0d0: the block requested last (request_buffers) is the one that goes to the list
            let p = requested_buffers().take().map_or(0, |v| v.0[0].0);
            let f: unsafe extern "thiscall" fn(usize, usize, u32) = core::mem::transmute(FN_LLIST_ADD_TAIL);
            if crate::parallel::in_task() && this == read_usize(G_MATCH_DAY_PLAYER_INCIDENT_LIST) {
                // performance (branch desempenho): the day's incident list is shared; a match played on another
                // thread appends after all of them, in order
                let bytes = core::slice::from_raw_parts(p as *const u8, a[1] as usize).to_vec();
                let size = a[1];
                crate::parallel::defer(Box::new(move || f(this, bytes.as_ptr() as usize, size)));
                return 0;
            }
            f(this, p, a[1]);
        }
    }
    0
}

/// Zeroes 8 KB of stack just below the caller so the original routine called next runs with zeroed uninitialised locals
/// during comparison.
#[inline(never)]
pub(crate) fn zero_stack_below() {
    let mut a = [0u8; 0x2000];
    std::hint::black_box(&mut a);
}

/// Memory regions compared for fechamento: RNG state, the match engine, the day's incident list header/cursor and
/// each 0x19-byte incident in it.
pub(crate) unsafe fn wrap_up_regions(m: Engine) -> Vec<(usize, usize)> {
    let mut reg = crate::rng::STATE_REGIONS.to_vec();
    reg.extend([(m.addr(), ENGINE_SIZE), (G_MOUSE_LEFT_BUTTON_DOWN, 4)]);
    let list = m.event_list();
    if list != 0 {
        reg.push((list, 0xe));
        let mut in_the = read_usize(list + 2);
        for _ in 0..read_i16(list).max(0) {
            if in_the == 0 {
                break;
            }
            let e = read_usize(in_the);
            if e != 0 {
                reg.push((e, 0x19));
            }
            in_the = read_usize(in_the + 6);
        }
    }
    reg
}

/// Returns 1 when the given type byte is not 11, else 0 [inference: a competition/club type filter].
pub(crate) unsafe extern "C" fn type_not_11(kind: i8) -> u32 {
    (kind != 11) as u32
}

/// Returns 1 if type code `tipo` is 11, 12, 13 or 15, else 0 [inference: a class of club or competition types].
pub(crate) unsafe extern "C" fn type_11_to_15(kind: i8) -> u32 {
    matches!(kind, 11 | 12 | 13 | 15) as u32
}

/// Class of a national side for the national-teams blocks: 1 when `flag` is set, otherwise 2 for a nation's second team
/// and 0 for any other club.
pub(crate) unsafe extern "stdcall" fn national_side_class(club: usize, flag: u32) -> u8 {
    let and_second = exe::club_is_national_team(club) != 0;
    if flag != 0 {
        1
    } else if and_second {
        2
    } else {
        0
    }
}

/// Pointer to the per-person flag byte: [this+4] + staff id x 110 + k x 20 + 0x45.
pub(crate) unsafe fn person_flag_byte(this: usize, person: usize, k: i8) -> *mut u8 {
    read_usize(this + 4)
        .wrapping_add((read_i32(person) as usize).wrapping_mul(110))
        .wrapping_add((k as isize * 20) as usize)
        .wrapping_add(0x45) as *mut u8
}

/// Returns flag `k` of the person in the national-teams table (`this`; byte at [this+4] + id x 110 + k x 20 + 0x45).
pub(crate) unsafe extern "thiscall" fn read_person_mark(this: usize, person: usize, k: i8) -> u8 {
    *person_flag_byte(this, person, k)
}

/// Clears flag `k` of the person in the national-teams table (`this`; byte at [this+4] + id x 110 + k x 20 + 0x45).
pub(crate) unsafe extern "thiscall" fn clear_person_mark(this: usize, person: usize, k: i8) {
    *person_flag_byte(this, person, k) = 0;
}

/// the first record with +0 zero in table [`G_COMMON_NAME_TABLE`] (60 bytes, [`G_COMMON_NAME_COUNT`] records), cached
/// at `G_EMPTY_COMMON_NAME_INDEX`; with none, a random one (`random`)
/// Original: `free_record` (0x53a5b0, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn free_record() -> usize {
    let base = || read_usize(G_COMMON_NAME_TABLE);
    let mut i = read_i32(G_EMPTY_COMMON_NAME_INDEX);
    if i == -1 {
        let n = read_i32(G_COMMON_NAME_COUNT);
        match (0..n.max(0)).find(|&k| read_u8(base().wrapping_add(k as usize * 60)) == 0) {
            Some(k) => {
                write_i32(G_EMPTY_COMMON_NAME_INDEX, k);
                return base().wrapping_add(k as usize * 60);
            }
            None => i = random(n),
        }
    }
    base().wrapping_add((i as usize).wrapping_mul(60))
}

/// Pairs of globals with the ids of clubs A and B (Spanish B teams and others), in the order of the original's tests
/// (`exe::club_get_linked_b_team`); extracted from the disassembly.
pub(crate) const A_B_CLUB_PAIRS: [(usize, usize); 82] = [
    (0x9d012c, 0x9d0130), (0x9d0120, 0x9d0134), (0x9d0138, 0x9d013c), (0x9d0140, 0x9d0144), (0x9d0148, 0x9d014c), (0x9d0150, 0x9d0154),
    (0x9d0158, 0x9d015c), (0x9d0160, 0x9d0164), (0x9d0168, 0x9d016c), (0x9d0170, 0x9d0174), (0x9d0178, 0x9d017c), (0x9d0180, 0x9d0184),
    (0x9d0188, 0x9d018c), (0x9d0190, 0x9d0194), (0x9d0198, 0x9d019c), (G_KEY_CLUB_REAL_SOCIEDAD_C_F, G_KEY_CLUB_REAL_SOCIEDAD_C_F_B), (0x9d0254, 0x9d0258), (0x9d02e4, 0x9d0328),
    (0x9d03ac, 0x9d03b0), (0x9d03b4, 0x9d03b8), (0x9d03bc, 0x9d03c0), (0x9d03c4, 0x9d03c8), (0x9d0124, 0x9d03d4), (0x9d03d8, 0x9d03dc),
    (0x9d03e0, 0x9d03e4), (0x9d03e8, 0x9d03ec), (0x9d03f0, 0x9d03f4), (0x9d03f8, 0x9d03fc), (0x9d0400, 0x9d0404), (0x9d0408, 0x9d040c),
    (0x9d0410, 0x9d0414), (0x9d0418, 0x9d041c), (0xb63cdc, 0xb63c9c), (0xb63cbc, 0xb63ca0), (0xb63ce8, 0xb63cac), (0xb63cd8, 0xb63cd0),
    (0xb63cb4, 0xb63cb0), (0xb63cd4, 0xb63ca8), (0xb63ce4, 0xb63cec), (0xb63cf0, 0xb63cf8), (0xb63cc0, 0xb63d00), (0xb63cc8, 0xb63ccc),
    (0xb63ce0, 0xb63cb8), (0xb63cc4, 0xb63cf4), (0xb63cfc, 0xb63ca4), (0x9d02a4, 0x9d02a8), (0x9d02ac, 0x9d02b0), (0x9d02b4, 0x9d02b8),
    (0x9d02bc, 0x9d02c0), (0x9d02c4, 0x9d02c8), (0x9d02cc, 0x9d02d0), (0x9d02d4, 0x9d02d8), (0x9d02dc, 0x9d02e0), (0x9d0440, 0x9d0444),
    (0x9d0448, 0x9d044c), (0x9d0450, 0x9d0454), (0x9d0458, 0x9d045c), (0x9d0460, 0x9d0464), (0x9d0468, 0x9d046c), (0x9d0470, 0x9d0474),
    (0x9d0478, 0x9d047c), (0x9d0480, 0x9d0484), (0x9d0488, 0x9d048c), (0x9d0490, 0x9d0494), (0x9d0498, 0x9d049c), (0x9d04a0, 0x9d04a4),
    (0x9d04a8, 0x9d04ac), (0x9d04b0, 0x9d04b4), (0x9d04b8, 0x9d04bc), (0x9d04c0, 0x9d04c4), (0x9d04c8, 0x9d04cc), (0x9d04d0, 0x9d04d4),
    (0x9d04d8, 0x9d04dc), (0x9d04e0, 0x9d04e4), (0x9d04e8, 0x9d04ec), (0x9d04f0, 0x9d04f4), (0x9d04f8, 0x9d04fc), (0x9d0500, 0x9d0504),
    (0x9d0508, 0x9d050c), (0x9d0510, 0x9d0514), (0x9d0518, 0x9d051c), (0x9d0520, 0x9d0524),
];
pub(crate) const CLUB_PAIRS_B_A: [(usize, usize); 82] = [
    (0x9d0130, 0x9d012c), (0x9d0134, 0x9d0120), (0x9d013c, 0x9d0138), (0x9d0144, 0x9d0140), (0x9d014c, 0x9d0148), (0x9d0154, 0x9d0150),
    (0x9d015c, 0x9d0158), (0x9d0164, 0x9d0160), (0x9d016c, 0x9d0168), (0x9d0174, 0x9d0170), (0x9d017c, 0x9d0178), (0x9d0184, 0x9d0180),
    (0x9d018c, 0x9d0188), (0x9d0194, 0x9d0190), (0x9d019c, 0x9d0198), (G_KEY_CLUB_REAL_SOCIEDAD_C_F_B, G_KEY_CLUB_REAL_SOCIEDAD_C_F), (0x9d0258, 0x9d0254), (0x9d0328, 0x9d02e4),
    (0x9d03b0, 0x9d03ac), (0x9d03b8, 0x9d03b4), (0x9d03c0, 0x9d03bc), (0x9d03c8, 0x9d03c4), (0x9d03d4, 0x9d0124), (0x9d03dc, 0x9d03d8),
    (0x9d03e4, 0x9d03e0), (0x9d03ec, 0x9d03e8), (0x9d03f4, 0x9d03f0), (0x9d03fc, 0x9d03f8), (0x9d0404, 0x9d0400), (0x9d040c, 0x9d0408),
    (0x9d0414, 0x9d0410), (0x9d041c, 0x9d0418), (0xb63c9c, 0xb63cdc), (0xb63ca0, 0xb63cbc), (0xb63cac, 0xb63ce8), (0xb63cd0, 0xb63cd8),
    (0xb63cb0, 0xb63cb4), (0xb63ca8, 0xb63cd4), (0xb63cec, 0xb63ce4), (0xb63cf8, 0xb63cf0), (0xb63d00, 0xb63cc0), (0xb63ccc, 0xb63cc8),
    (0xb63cb8, 0xb63ce0), (0xb63cf4, 0xb63cc4), (0xb63ca4, 0xb63cfc), (0x9d02a8, 0x9d02a4), (0x9d02b0, 0x9d02ac), (0x9d02b8, 0x9d02b4),
    (0x9d02c0, 0x9d02bc), (0x9d02c8, 0x9d02c4), (0x9d02d0, 0x9d02cc), (0x9d02d8, 0x9d02d4), (0x9d02e0, 0x9d02dc), (0x9d0444, 0x9d0440),
    (0x9d044c, 0x9d0448), (0x9d0454, 0x9d0450), (0x9d045c, 0x9d0458), (0x9d0464, 0x9d0460), (0x9d046c, 0x9d0468), (0x9d0474, 0x9d0470),
    (0x9d047c, 0x9d0478), (0x9d0484, 0x9d0480), (0x9d048c, 0x9d0488), (0x9d0494, 0x9d0490), (0x9d049c, 0x9d0498), (0x9d04a4, 0x9d04a0),
    (0x9d04ac, 0x9d04a8), (0x9d04b4, 0x9d04b0), (0x9d04bc, 0x9d04b8), (0x9d04c4, 0x9d04c0), (0x9d04cc, 0x9d04c8), (0x9d04d4, 0x9d04d0),
    (0x9d04dc, 0x9d04d8), (0x9d04e4, 0x9d04e0), (0x9d04ec, 0x9d04e8), (0x9d04f4, 0x9d04f0), (0x9d04fc, 0x9d04f8), (0x9d0504, 0x9d0500),
    (0x9d050c, 0x9d0508), (0x9d0514, 0x9d0510), (0x9d051c, 0x9d0518), (0x9d0524, 0x9d0520),
];

/// Returns the linked club of `clube` (A team <-> B team), only for clubs of Spain, Germany or Portugal (and, with
/// `ativo`, only if the club's linked-club flag +0x244 is set). For an A club sets `*eh_a` = 1 and returns its B club;
/// for a B club sets `*eh_a` = 0 and returns its A club; a missing partner clears +0x244 and returns 0. Null club:
/// the error box `Database.cpp 17353` and 0.
pub(crate) unsafe extern "C" fn partner_club(club: usize, eh_a: *mut u32, active: u32) -> usize {
    let club = Club(club);
    if club.is_null() {
        database_error_box(0x43c9);
        return 0;
    }
    let nation = club.nation().addr();
    if nation == 0 || (active != 0 && (club.has_linked_club() as i8) == 0) {
        return 0;
    }
    let g = |a: usize| read_u32(a);
    let n = read_u32(nation);
    if n != g(KEY_NATION_SPAIN) && n != g(KEY_NATION_GERMANY) && n != g(KEY_NATION_PORTUGAL) {
        return 0;
    }
    let id = read_u32(club.addr());
    let partner = if let Some(&(_, b)) = A_B_CLUB_PAIRS.iter().find(|&&(a, _)| g(a) == id) {
        if !eh_a.is_null() {
            *eh_a = 1;
        }
        let v = g(b) as i32;
        (v != -1).then_some(v)
    } else if let Some(&(_, a)) = CLUB_PAIRS_B_A.iter().find(|&&(b, _)| g(b) == id) {
        if !eh_a.is_null() {
            *eh_a = 0;
        }
        let v = g(a) as i32;
        (v > -1).then_some(v)
    } else {
        return 0;
    };
    match partner {
        Some(v) => read_usize(G_CLUB_TABLE).wrapping_add((v as usize).wrapping_mul(club::SIZE)),
        None => {
            club.set_has_linked_club(0);
            0
        }
    }
}

/// Match engine: asks the engine's referee (+0xf5b2) to judge a foul of player `j` on `outro` (MatchOfficial foul
/// decision `exe::match_official_judge_tackle`), passing the foul type, who committed it and the out-parameters for card, severity and advantage.
/// Returns the referee's decision.
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe extern "thiscall" fn foul_in_engine(
    m: usize, j: usize, other: usize, kind: i8, who: i8, card: *mut u8, grav: *mut i8, advantage: *mut u8,
) -> u8 {
    let m = Engine(m);
    exe::match_official_judge_tackle(m.addr() + engine::REFEREE, j, other, kind, who, card, grav, advantage)
}

/// Returns holiday option `i` (byte +0x9b23 + i) of the human manager record for the person (or the current human
/// manager). Without a person or out of range: the error box (`human_manager.cpp 1937` without a
/// person, `1949` out of range) and 0.
pub(crate) unsafe extern "thiscall" fn manager_9b23(this: usize, i: i8, person: usize) -> u8 {
    match human_manager_record_checked(this, person) {
        Ok(r) => *((r as isize + (human_manager_record::HOLIDAY_OPTIONS as isize) + i as isize) as *const u8),
        Err(no_person) => {
            show_error_at(HUMAN_MANAGER_CPP, if no_person { 0x791 } else { 0x79d });
            0
        }
    }
}

/// Is the club among the person's favourite clubs (preference slots +0x04, +0x08, +0x0c)? Returns 1 or 0.
pub(crate) unsafe extern "C" fn likes_club(person: usize, club: usize) -> u32 {
    is_in_preferences(club, Staff(person), 4)
}

/// Is the club among the person's disliked clubs (preference slots +0x10, +0x14, +0x18)? Returns 1 or 0.
pub(crate) unsafe extern "C" fn dislikes_club(person: usize, club: usize) -> u32 {
    is_in_preferences(club, Staff(person), 0x10)
}

/// Club record of a nation's national team (or B team) at the end of the club table (581 bytes each), counted back
/// `nacoes_antes` nations. A null nation, club table or nation table: the error box `Database.cpp` at `first_line`,
/// `+ 7` or `+ 14` (the routine's three checks, in that order) and 0.
pub(crate) unsafe fn national_team_club(nation: usize, nations_before: i32, first_line: u32) -> usize {
    let base = read_usize(G_CLUB_TABLE);
    for (k, missing) in [nation == 0, base == 0, read_usize(G_NATION_TABLE) == 0].into_iter().enumerate() {
        if missing {
            database_error_box(first_line + 7 * k as u32);
            return 0;
        }
    }
    let i = read_i32(nation)
        .wrapping_sub(nations_before.wrapping_mul(read_i32(G_NATION_COUNT)))
        .wrapping_add(read_i32(G_CLUB_COUNT));
    base.wrapping_add((i as usize).wrapping_mul(581))
}

/// Returns the club record of nation `nacao`'s main national team (stored near the end of the club table).
pub(crate) unsafe extern "C" fn main_national_team(nation: usize) -> usize {
    national_team_club(nation, 2, 0x3346)
}

/// Returns the club record of the nation's B national team (the national sides sit at the end of the club table).
pub(crate) unsafe extern "C" fn b_national_team(nation: usize) -> usize {
    national_team_club(nation, 1, 0x3368)
}

/// Match engine: checks whether the ball is out of play; if so releases it, sets the restart (throw-in, goal kick or
/// corner, +0x8eb2) and the side taking it (+0x8eae), adds the commentary and returns 1; ball in play returns 0.
/// `lado_b` is the side that last touched it. Wrapper of `ball_out_with` with the real commentary call.
pub(crate) unsafe extern "thiscall" fn ball_out(this: usize, side_b: u8) -> u8 {
    ball_out_with(Engine(this), side_b, &mut |t, a| add_match_event(t, a))
}

/// Returns 1 if the club belongs to the second set of national teams (id at least club count minus nation count)
/// [inference: the under-21/B national sides]. A null club: the error box `Database.cpp 17320` and 0
/// (the real game calls it with a null club, so the box is part of the career).
pub(crate) unsafe extern "C" fn is_second_national_team(club: usize) -> u32 {
    if club == 0 {
        // the real game calls it with a null club: the box is part of the career
        database_error_box(0x43a8);
        return 0;
    }
    let limit = read_i32(G_CLUB_COUNT).wrapping_sub(read_i32(G_NATION_COUNT));
    (read_i32(club) >= limit) as u32
}

/// Aggregate score of a two-legged tie for side `lado_b` (`this` = match engine): writes into `casa`/`fora` this
/// match's goals (+0xf5bd, +0xf5f3) plus the first-leg goals from the fixture (+0x4b/+0x4c, 0xff = no first leg, sets
/// `ida`), sets `fase3` when the round variant is 3, and on a level aggregate (with optional `bonus` goal) decides on
/// away goals (`classificado`). Returns 1 if qualified on away goals, else home minus away (byte).
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe extern "thiscall" fn aggregate_score(this: usize, side_b: i8, home: *mut i8, away: *mut i8, qualified: *mut u8, first_leg: *mut u8, fase3: *mut u8, bonus: u8) -> u8 {
    let this = Engine(this);
    *home = 0;
    *away = 0;
    *qualified = 0;
    *first_leg = 0;
    *fase3 = 0;
    let (este, outro) = if side_b == 0 { (home, away) } else { (away, home) };
    let (bonus_este, bonus_outro): (i8, i8) = match (side_b == 0, bonus != 0) {
        (true, true) => (1, 0),
        (false, true) => (0, 1),
        _ => (0, 0),
    };
    *este = this.score();
    *outro = this.score_side1();
    let fixture = Fixture(this.r#match());
    if exe::comp_util_get_round_variant(fixture.round_name() as i32) == 3 {
        *fase3 = 1;
    }
    let first_leg_home = fixture.home_aggregate();
    if first_leg_home != -1 {
        *este = (*este).wrapping_add(first_leg_home);
        *outro = (*outro).wrapping_add(fixture.away_aggregate());
        *first_leg = 1;
        if *este as i32 + bonus_este as i32 == *outro as i32 + bonus_outro as i32 {
            let f = fixture.tie_rules();
            let team_ok = f & 0x4000 == 0 || this.period_end() > 0x3de;
            if f & 4 == 0 && team_ok {
                let goals_away = (this.score_side1() as u8) as i32;
                if side_b == 0 {
                    if goals_away + (bonus_este as i32) < first_leg_home as i32 {
                        *qualified = 1;
                    }
                } else if goals_away + (bonus_outro as i32) > first_leg_home as i32 {
                    *qualified = 1;
                }
            }
        }
    }
    if *qualified != 0 {
        1
    } else {
        (*home as u8).wrapping_sub(*away as u8)
    }
}

/// 1 if `alvo` is one of the three people at offset `base` of the person's STAFF_PREFERENCES record, else 0 (0 on any
/// null pointer).
pub(crate) unsafe fn is_in_preferences(target: usize, person: Staff, base: usize) -> u32 {
    if target == 0 || person.is_null() {
        return 0;
    }
    let pref = person.staff_preferences();
    if pref == 0 {
        return 0;
    }
    (0..3).any(|k| read_usize(pref + base + 4 * k) == target) as u32
}

/// Does `pessoa` like `alvo`? True if `alvo` is one of the three favoured people in the person's preferences record
/// (+0x1c, +0x20, +0x24). Returns 1 or 0.
pub(crate) unsafe extern "C" fn likes(target: usize, person: usize) -> u32 {
    is_in_preferences(target, Staff(person), 0x1c)
}

/// Does `pessoa` dislike `alvo`? True if `alvo` is one of the three disliked people in the person's preferences record
/// (+0x28, +0x2c, +0x30). Returns 1 or 0.
pub(crate) unsafe extern "C" fn dislikes(target: usize, person: usize) -> u32 {
    is_in_preferences(target, Staff(person), 0x28)
}

/// Formation: stores the value pointed to by `ficha` (or -1 with none) in the per-position table (+0x5bf + 4 x
/// position) and clears the changed flag (+0x187f). Returns 1.
pub(crate) unsafe extern "thiscall" fn mark_position(this: usize, position: i8, sheet: *const u32) -> u32 {
    let target = (this as isize + (formation_fields::DESIGNATED_PEOPLE as isize) + 4 * position as isize) as *mut u32;
    *target = if sheet.is_null() { u32::MAX } else { *sheet };
    write_u32(this + formation_fields::CHANGED_FLAG, 0);
    1
}

/// Reads the signed 16-bit value of cell k of a 3-byte-per-cell attribute vector (as built by `database_player_initialisation`).
pub(crate) fn attr_cell_value(v: &[u8; 189], k: isize) -> i16 {
    let i = (k * 3) as usize;
    i16::from_le_bytes([v[i], v[i + 1]])
}

/// Writes the signed 16-bit value of cell k of an attribute vector.
pub(crate) fn set_attr_cell_value(v: &mut [u8; 189], k: isize, x: i16) {
    let i = (k * 3) as usize;
    v[i..i + 2].copy_from_slice(&x.to_le_bytes());
}

/// Reads the weight byte of cell k of an attribute vector.
pub(crate) fn attr_cell_weight(v: &[u8; 189], k: isize) -> u8 {
    v[(k * 3) as usize + 2]
}

/// Weight that triggers a re-roll: 2 when cell 0 (goalkeeper) is at least 15, else 1.
pub(crate) fn reroll_weight(v: &[u8; 189]) -> u8 {
    if attr_cell_value(v, 0) >= 0xf { 2 } else { 1 }
}

/// Fills the 63 attribute-vector cells with terminators (value 0xff81, weight 0x81) as `database_player_initialisation` prepares them.
pub(crate) unsafe fn clear_attr_vector(v: usize) {
    for k in 0..63 {
        write_u16(v + 3 * k, 0xff81);
        write_u8(v + 3 * k + 2, 0x81);
    }
}

/// Age of a person at a date as `database_player_initialisation` computes it: date year byte minus birth year byte (+0x12), minus 1 if the
/// birth day-of-year (+0x10) is later.
pub(crate) unsafe fn age_at_date(p: Staff, data: usize) -> i8 {
    let a = read_u8(data + 2).wrapping_sub(p.date_of_birth_year() as u8);
    let d = p.date_of_birth() as i32 - read_i16(data) as i32;
    (if d > 0 { a.wrapping_sub(1) } else { a }) as i8
}

/// Free-agent (no club) reduction used by `database_player_initialisation`: x - x*0.25 when byte +0x22 is set, else x - x*0.6, truncated
/// [inference: constants at 0x9689e0/0x968e48].
pub(crate) unsafe fn free_agent_adjust(p: Staff, x: i16) -> i16 {
    let x = x as f64;
    let k = if p.int_apps() != 0 { 0x9689e0 } else { 0x968e48 };
    ftol(x - x * read_f64(k)) as i16
}

/// True if a <= x <= b.
pub(crate) fn in_range(x: i16, a: i16, b: i16) -> bool {
    x >= a && x <= b
}

/// `database_player_initialisation(data)`: prepares every person of the new game. Called once at creation (create_game
/// `exe::create_game`), with the "Player Initialisation" bar (`FN_LANGLIB_SPRINTF`,
/// `exe::screenmanager_send_network_status_message` at every 1% of the people).
///
/// For each person: common name (`staff::COMMON_NAME` = −2: the row stored in [`G_EMPTY_COMMON_NAME_INDEX`], the first
/// empty one or a random one), first and second name (−2: `exe::database_pick_first_name_for_nation`,
/// `exe::database_pick_second_name_for_nation`), the dates (`staff::DATE_JOINED_CLUB` joined club, +0x46, +0x31), the 8
/// person attributes (+0x56..`staff::TEMPERAMENT`, outside 1..20: drawn at random), the adjustment by the nation's
/// region (`nation::ACTUAL_REGION`), the missing nation (national team, club or drawn).
///
/// For the player (`staff::PLAYER`): the reputations (current `player_sheet::CURRENT_REPUTATION`, home
/// `player_sheet::HOME_REPUTATION`, world `player_sheet::WORLD_REPUTATION`, in that order, on a 1..200 scale: each
/// missing one from those that exist, otherwise from the ability or the club and nation reputations; home = current at
/// a club of his own nation or without a club; stored × 50 at the end), the potential
/// (`player_sheet::POTENTIAL_ABILITY`: −2/−1/0 rarely, by draws of 2000/750/100) and the current one
/// (`player_sheet::CURRENT_ABILITY`), the age (birth drawn when outside 14..50), the positions and sides in the vector
/// (`exe::database_player_to_attribute_vector`), and the attributes outside 1..20 from a template: the most similar
/// player among 250 drawn at random (global vectors
/// `G_PLAYER_INIT_ATTRIBUTE_VECTOR_A`/`G_PLAYER_INIT_ATTRIBUTE_VECTOR_B`, flag 0x9b59b8) or, without a template, by
/// ability.
///
/// For the non-player (`staff::NON_PLAYER`): the reputations (×50,
/// `non_player::WORLD_REPUTATION`/`non_player::CURRENT_REPUTATION`/`non_player::HOME_REPUTATION`),
/// `non_player::CURRENT_ABILITY`/`non_player::POTENTIAL_ABILITY`, `non_player::DIRECTNESS`, the template among 250
/// (`G_NON_PLAYER_ATTRIBUTE_VECTOR`/0xae2238, 0x9b59b9), the job (`staff::JOB_FOR_CLUB` 8/9/10), the famous names
/// (`exe::staff_name_equals`: `non_player::FORMATION`) and the missing job. At the end of each person, the age
/// (`staff::AGE`).
///
/// Then the second pass: the ability-relative vectors (×10 − ability, ±200, /2) and the normalisations
/// (`exe::staff_normalise_player_physical_attributes`, `exe::staff_normalise_player_attributes`,
/// `exe::staff_normalise_non_player_attributes`).
///
/// The stack vectors (0x54, 0x290) are only cleared on entry: what one person leaves carries over to the next, as in
/// the original; the best score ([esp+0x40], −31073 on entry) too. No people: the error box `Database.cpp 8682` and the
/// game exits (`database_fatal_error`); a null staff table with people faults in the original as in the copy. The local at [esp+0x114] (1, zeroed with a club of reputation 0) is never read.
/// Original: `database_player_initialisation` (0x535a80, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_player_initialisation(data: usize) {
    if read_i32(G_STAFF_COUNT) == 0 {
        database_fatal_error(0x21ea);
    }
    let text: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_LANGLIB_SPRINTF);
    let format: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_CRT_SPRINTF);
    let gi = |a: usize| read_i32(a);
    let rd = |a: usize| read_usize(a);
    let w = |a: usize| read_i16(a);
    let signed_byte_at = |a: usize| read_i8(a);
    let b = |a: usize| read_u8(a);
    let wd = |a: usize, v: usize| write_usize(a, v);
    let ww = |a: usize, v: i16| write_i16(a, v);
    let wb = |a: usize, v: u8| write_u8(a, v);
    // the random roll as a byte (al) and as a word (ax)
    let s8 = |n: i32| exe::utils_random(n) as i8;
    let s16 = |n: i32| exe::utils_random(n) as i16;
    let mut lixo = [[0u32; 2]; 12]; // the stack-passed dates (nobody reads them afterwards)
    let l = |k: usize, t: &mut [[u32; 2]; 12]| t[k].as_mut_ptr() as usize;

    let cent = gi(G_STAFF_COUNT) / 100;
    text(0xde1f64, 0x9b6414);
    exe::screenmanager_send_network_status_message(G_SCREEN_MANAGER, 0xde1f64, 0, 100, -1);
    let mut v1 = [0u8; 189];
    let mut v2 = [0u8; 189];
    clear_attr_vector(v1.as_mut_ptr() as usize);
    clear_attr_vector(v2.as_mut_ptr() as usize);
    let (mut barra, mut e0c, mut e10) = (0i8, 0i32, -0x7961i32);
    let (mut e19, mut e05, mut e11, mut e1a) = (0u8, 0u8, 0u8, 0u8);

    let mut i = 0i32;
    let mut p = rd(G_STAFF_TABLE);
    while i < gi(G_STAFF_COUNT) {
        // o nome comum
        if read_i32(p + staff::COMMON_NAME) == -2 {
            let mut k = gi(G_EMPTY_COMMON_NAME_INDEX);
            if k == -1 {
                let n = gi(G_COMMON_NAME_COUNT);
                let base = rd(G_COMMON_NAME_TABLE);
                let mut j = 0i32;
                let mut found = false;
                while j < n {
                    if b(base.wrapping_add((j as usize).wrapping_mul(0x3c))) == 0 {
                        write_i32(G_EMPTY_COMMON_NAME_INDEX, j);
                        found = true;
                        break;
                    }
                    j += 1;
                }
                k = if found { j } else { exe::utils_random(n) };
            }
            wd(p + staff::COMMON_NAME, rd(G_COMMON_NAME_TABLE).wrapping_add((k as usize).wrapping_mul(0x3c)));
        }
        if read_i32(p + staff::FIRST_NAME) == -2 {
            wd(p + staff::FIRST_NAME, exe::database_pick_first_name_for_nation(read_usize(p + staff::NATION)));
        }
        if read_i32(p + staff::SECOND_NAME) == -2 {
            wd(p + staff::SECOND_NAME, exe::database_pick_second_name_for_nation(read_usize(p + staff::NATION)));
        }
        // the joining of the club (+0x3e)
        if read_usize(p + staff::CLUB_JOB) == 0 {
            exe::date_operator_3d(p + staff::DATE_JOINED_CLUB, l(0, &mut lixo), data);
        }
        let year = w(p + staff::DATE_JOINED_CLUB_YEAR) as u16;
        if year < 0x7b2 {
            if read_usize(p + staff::CLUB_JOB) != 0 {
                exe::date_set(p + staff::DATE_JOINED_CLUB, 1, 0, 0x7cc, -1);
            } else {
                ww(p + staff::DATE_JOINED_CLUB, w(data));
                ww(p + staff::DATE_JOINED_CLUB_YEAR, w(data + 2));
            }
        } else if year == 0x7cc && read_i16(p + staff::DATE_JOINED_CLUB) == 1 && read_usize(p + staff::CLUB_JOB) != 0 {
            let nation = rd(read_usize(p + staff::CLUB_JOB) + club::NATION);
            if nation != 0 && gi(read_usize(nation + nation::CONTINENT)) == gi(KEY_CONTINENT_EUROPE) && exe::database_is_staff_eu_national(p, nation) == 0 {
                let a = w(data + 2);
                let r = exe::utils_random(2);
                let d = exe::new_date(l(1, &mut lixo), 1, (a as i32 - r - 1) as u32);
                exe::date_operator_3d(p + staff::DATE_JOINED_CLUB, l(2, &mut lixo), d);
            }
        }
        if read_usize(p + staff::CLUB_JOB) != 0 && rd(read_usize(p + staff::CLUB_JOB) + club::NATION) == 0 {
            wd(p + staff::CLUB_JOB, 0);
        }
        let d = exe::date_sub_weeks(G_GAME_START_DATE, (l(3, &mut lixo)) as *mut [u8; 8], 5);
        let (dd, da, pa) = (w(d), w(d + 2) as u16, w(p + staff::DATE_JOINED_CLUB_YEAR) as u16);
        if da < pa || (da == pa && dd < read_i16(p + staff::DATE_JOINED_CLUB)) {
            let d = exe::date_sub_weeks(G_GAME_START_DATE, (l(4, &mut lixo)) as *mut [u8; 8], 5);
            exe::date_operator_3d(p + staff::DATE_JOINED_CLUB, l(5, &mut lixo), d);
        }
        for &(o, k) in &[(0x46usize, 6usize), (0x31, 8)] {
            let a = w(p + o + 2) as u16;
            if a < 0x7cf || a > 0x7da {
                let d = exe::new_date(l(k, &mut lixo), 0x1f, 0x76c);
                if w(d + 2) != w(p + o + 2) || w(d) != w(p + o) {
                    let d = exe::new_date(l(k + 1, &mut lixo), 0x1f, 0x76c);
                    exe::date_operator_3d(p + o, l(10, &mut lixo), d);
                }
            }
        }
        // the bar, every 1%
        if e0c < cent {
            e0c += 1;
        } else {
            e0c = 0;
            barra = barra.wrapping_add(1);
            text(0xde1f64, 0x9b6414);
            exe::screenmanager_send_network_status_message(G_SCREEN_MANAGER, 0xde1f64, barra as i32, 100, -1);
        }
        // person attributes: −1 draws 5..20; outside 1..20, the smaller (min) or the average of two draws
        for &(o, min) in &[(0x56usize, true), (0x57, false), (0x58, false), (0x59, true), (0x5a, false), (0x5b, false), (0x5c, true)] {
            let v = signed_byte_at(p + o);
            if v < 1 || v > 20 {
                let n = if v == -1 {
                    s8(0x10).wrapping_add(5)
                } else {
                    let a = s8(0x14).wrapping_add(1);
                    let c = s8(0x14).wrapping_add(1);
                    if min {
                        if a <= c { a } else { c }
                    } else {
                        ((c as i32 + a as i32) / 2) as i8
                    }
                };
                wb(p + o, n as u8);
            }
        }
        let v = read_i8(p + staff::TEMPERAMENT);
        if v < 1 || v > 20 {
            let n = if v == -1 {
                s8(0xb).wrapping_add(10)
            } else {
                let a = s8(0xb).wrapping_add(5);
                let c = s8(0xb).wrapping_add(5);
                ((c as i32 + a as i32) / 2) as i8
            };
            wb(p + staff::TEMPERAMENT, n as u8);
        }
        // the adjustment by the nation’s region (+0x76)
        let nation = read_usize(p + staff::NATION);
        if nation != 0 {
            let minus = |o: usize, n: i32| wb(p + o, b(p + o).wrapping_sub(exe::utils_random(n) as u8));
            let more = |o: usize, n: i32| wb(p + o, b(p + o).wrapping_add(exe::utils_random(n) as u8));
            let t = read_i8(nation + nation::ACTUAL_REGION) as i32;
            if (t - 4) as u32 <= 9 {
                match t {
                    6 | 8 => minus(staff::SPORTSMANSHIP, 10),
                    4 | 0xb | 0xc | 0xd => {
                        if t != 0xb && t != 0xd {
                            minus(staff::SPORTSMANSHIP, 0xf);
                            minus(staff::TEMPERAMENT, 0xf);
                        }
                        if t != 0xd {
                            more(staff::SPORTSMANSHIP, 8);
                            more(staff::TEMPERAMENT, 8);
                        }
                        minus(staff::SPORTSMANSHIP, 5);
                        minus(staff::TEMPERAMENT, 5);
                    }
                    _ => {}
                }
            }
            for o in [0x5cusize, 0x5d] {
                let v = signed_byte_at(p + o);
                wb(p + o, if v < 1 { 1 } else if v > 20 { 20 } else { v as u8 });
            }
        }
        let t79 = rd(G_STAFF_STATE_TABLE).wrapping_add((i as usize).wrapping_mul(staff_state::SIZE)) + staff_state::STATUS_FLAGS;
        wb(t79, b(t79) & 0xf0);
        if read_usize(p + staff::NATION) == 0 {
            let s = read_usize(p + staff::NATIONAL_JOB);
            let c = read_usize(p + staff::CLUB_JOB);
            if s != 0 && read_usize(s + club::NATION) != 0 {
                wd(p + staff::NATION, read_usize(s + club::NATION));
            } else if c != 0 && read_usize(c + club::NATION) != 0 {
                wd(p + staff::NATION, read_usize(c + club::NATION));
            } else {
                let r = exe::utils_random(gi(G_NATION_COUNT));
                wd(p + staff::NATION, rd(G_NATION_TABLE).wrapping_add((r as usize).wrapping_mul(0x122)));
            }
        }

        let j = read_usize(p + staff::PLAYER);
        if j != 0 {
            // ---- the player: abilities (+0xb, +9, +0xd), potential (+7) and current (+5) ----
            let ca0 = read_i16(j + player_sheet::CURRENT_ABILITY);
            let mut e24 = read_i16(j + player_sheet::POTENTIAL_ABILITY);
            if exe::utils_random(2000) == 0 {
                e24 = -2;
            } else if exe::utils_random(0x2ee) == 0 {
                e24 = -1;
            } else if exe::utils_random(100) == 0 {
                e24 = 0;
            }
            let mut e34 = read_i16(j + player_sheet::WORLD_REPUTATION);
            let mut e2c = read_i16(j + player_sheet::HOME_REPUTATION);
            let mut e20 = read_i16(j + player_sheet::CURRENT_REPUTATION);
            wb(j + player_sheet::PLAYER_MORALE, 10);
            let nation = read_usize(p + staff::NATION);
            let mut rn = read_i8(nation + nation::REPUTATION);
            if rn == 0 {
                format(0xde1f64, 0x9b63f0, read_i16(nation + nation::REPUTATION) as i32);
                rn = s8(10).wrapping_add(1);
            }
            let rc: i8 = if read_usize(p + staff::CLUB_JOB) == 0 {
                s8(2).wrapping_add(1)
            } else {
                let v = signed_byte_at(read_usize(p + staff::CLUB_JOB) + club::REPUTATION);
                if v != 0 { v } else { s8(4).wrapping_add(1) }
            };
            let e30 = rc as i32;
            let di = ((((e30 * 3 + rn as i32) >> 2) * 10) as i16).min(0x50);
            if !in_range(e20, 1, 200) {
                let c = read_usize(p + staff::CLUB_JOB);
                let mut x: i16 = if in_range(e2c, 1, 200) && c != 0 && read_usize(p + staff::NATION) == read_usize(c + club::NATION) {
                    let r = s16(10);
                    let y = e2c.wrapping_sub(r).wrapping_add(s16(10));
                    if y < 1 { 1 } else if y > 200 { 200 } else { y }
                } else if in_range(e34, 1, 200) {
                    if e34 < 0xb4 { e34.wrapping_sub(s16(10)).wrapping_add(0x14) } else { s16(10).wrapping_add(0xaa) }
                } else if e24 == -1 && ca0 > 100 {
                    s16(0x28).wrapping_add(0x3c)
                } else if in_range(ca0, 1, 200) {
                    if ca0 > 0x4b { ca0.wrapping_sub(s16(0x32)) } else { s16(0x19).wrapping_add(1) }
                } else {
                    s16(di as i32).wrapping_add(1).min(0x19)
                };
                if read_usize(p + staff::CLUB_JOB) == 0 {
                    x = free_agent_adjust(Staff(p), x);
                }
                e20 = if x < 1 { 1 } else if x > 200 { 200 } else { x };
            }
            if !in_range(e2c, 1, 200) {
                let mut x: i16 = if in_range(e20, 1, 200) {
                    if e20 < 10 {
                        s16(5).wrapping_add(1)
                    } else if e20 > 0xbe {
                        s16(10).wrapping_add(0xb9)
                    } else {
                        let y = e20.wrapping_sub(s16(10));
                        y.wrapping_add(s16(10))
                    }
                } else if in_range(e34, 1, 200) {
                    if e34 > 0xb4 { s16(10).wrapping_add(0xb4) } else { e34.wrapping_sub(s16(10)).wrapping_add(0x14) }
                } else if e24 == -1 {
                    s16(0x14).wrapping_add(0x50)
                } else if in_range(ca0, 1, 200) {
                    if ca0 > 0x32 { ca0.wrapping_sub(s16(0x32)) } else { s16(0x19).wrapping_add(1) }
                } else {
                    s16(di as i32).wrapping_add(1).min(0x19)
                };
                if read_usize(p + staff::CLUB_JOB) == 0 {
                    x = free_agent_adjust(Staff(p), x);
                }
                e2c = if x < 1 { 1 } else if x > 200 { 200 } else { x };
            }
            if !in_range(e34, 1, 200) {
                let mut x: i16 = if in_range(e2c, 1, 200) {
                    if e2c > 100 { ftol(e2c as f64 * read_f64(rdata::F64_0_25)) as i16 } else { s16(3).wrapping_add(1) }
                } else if in_range(e20, 1, 200) {
                    ftol(e20 as f64 * read_f64(if e20 < 0xaf { 0x968f20 } else { 0x9689e0 })) as i16
                } else if in_range(ca0, 1, 200) {
                    let t = ftol(ca0 as f64 * read_f64(rdata::F64_0_25));
                    let r = exe::utils_random(t);
                    s16(r).wrapping_add(1)
                } else {
                    ((di as i32 / 3) as i16).min(5)
                };
                if read_usize(p + staff::CLUB_JOB) == 0 {
                    x = free_agent_adjust(Staff(p), x);
                }
                e34 = if x < 1 { 1 } else if x > 200 { 200 } else { x };
            }
            let c = read_usize(p + staff::CLUB_JOB);
            if c == 0 || read_usize(c + club::NATION) == read_usize(p + staff::NATION) {
                e2c = e20;
            }
            // the age (birth rolled outside 14..50)
            let mut age = age_at_date(Staff(p), data);
            if age < 0xe || age > 0x32 {
                let a18 = read_i16(p + staff::AGE);
                let year: u32 = if a18 > 0x76c { a18 as u16 as u32 } else if read_usize(p + staff::NON_PLAYER) != 0 { 0x7af } else { 0x7bc };
                let month = exe::utils_random(0xb);
                let day = exe::utils_random(0x1b) + 1;
                exe::date_set(p + staff::DATE_OF_BIRTH, day as u32, month as u32, year, -1);
                age = age_at_date(Staff(p), data);
            }
            ww(p + staff::AGE, age as i16);
            // o potencial (+7)
            let ceiling = |mut s: i16, ca0: i16| {
                if ca0 > s {
                    s = ca0;
                }
                if s < 10 { 10 } else if s > 200 { 200 } else { s }
            };
            if e24 == -2 {
                let mut s = if exe::utils_random(10) != 0 { s16(0x51).wrapping_add(0x78) } else { s16(0x29).wrapping_add(0xa0) };
                if exe::utils_random(0x14) == 0 {
                    s = s.wrapping_sub(s16(0x32));
                } else if s > 0xa5 {
                    s = s.wrapping_sub(s16(0x1e));
                }
                e24 = ceiling(s, ca0);
            } else if e24 == -1
                || (e24 > 0x8c && (age as i32) < exe::utils_random(0x1e) && ca0 < 0xaa && exe::utils_random(0x271a - e30) == 0)
            {
                let mut s = if exe::utils_random(10) != 0 { s16(0x51).wrapping_add(0x50) } else { s16(0x51).wrapping_add(0x78) };
                if exe::utils_random(0x14) == 0 {
                    s = s.wrapping_sub(s16(0x32));
                } else if s > 0x8c {
                    s = s.wrapping_sub(s16(0x1e));
                }
                e24 = ceiling(s, ca0);
            } else if !in_range(e24, 1, 200) || (age < 0x19 && exe::utils_random(0x19) == 0) {
                let mut k: i8 = if exe::utils_random(100) == 0 {
                    s8(0x15)
                } else if exe::utils_random(2) == 0 {
                    s8(6).wrapping_add(6)
                } else if exe::utils_random(2000) == 0 {
                    s8(0x14).wrapping_add(1)
                } else {
                    s8(7).wrapping_add(4)
                };
                if k < 1 || k > 20 {
                    k = s8(10).wrapping_add(3);
                }
                let r = s16(0x3c);
                let s = r.wrapping_add(w((0x9b5988isize + k as isize * 2) as usize).wrapping_sub(0x1e));
                e24 = ceiling(s, ca0);
            }
            // a atual (+5)
            let mut ca = ca0;
            if !in_range(ca0, 1, 200) {
                let k = s8(10).wrapping_add(0x14);
                let pa = e24 as i32;
                let a = s16(pa);
                let a = if a < 5 { 5 } else { a as i32 };
                let r = exe::utils_random(((pa >> 2) * a) / 200);
                let y = (10000 - e30) / 200;
                let c16 = (r + y * 2 + 3) as i16;
                let f = ((k as i32) - (age as i32)).abs().max(3);
                let v = pa - (((c16 as i32 * f) / 5) as i16 as i32);
                ca = if v > 200 { 200 } else if (v as i16) >= 1 { v as i16 } else { 1 };
                if ca == 1 && exe::utils_random(10) != 0 {
                    ca = s16(pa / 5).wrapping_add(1);
                }
            }
            if read_usize(p + staff::CLUB_JOB) == 0 && (read_u8(p + staff::INT_APPS) == 0 || age_at_date(Staff(p), data) > 0x20) {
                let r = exe::utils_random(6); // the original stores ca in [0x20] only for the fild
                let f = ftol(ca as f64 * read_f64(rdata::F64_NEG_0_1));
                ca = ca.wrapping_add(r.wrapping_mul(f) as i16);
                ca = if ca < 1 { 1 } else if ca > 200 { 200 } else { ca };
            }
            if ca > e24 {
                ca = e24.wrapping_sub(s16(0x28));
                if ca < 1 {
                    ca = s16(5).wrapping_add(1);
                }
            }
            ww(j + player_sheet::CURRENT_ABILITY, ca);
            ww(j + player_sheet::POTENTIAL_ABILITY, e24);
            ww(j + player_sheet::CURRENT_REPUTATION, e20.wrapping_mul(50));
            ww(j + player_sheet::HOME_REPUTATION, e2c.wrapping_mul(50));
            ww(j + player_sheet::WORLD_REPUTATION, e34.wrapping_mul(50));
            wb(rd(G_STAFF_STATE_TABLE).wrapping_add((gi(p) as usize).wrapping_mul(staff_state::SIZE)) + 9, 0x9c);
            // ---- the positions (cells 0..8) and the sides (9..11) ----
            exe::database_player_to_attribute_vector(j, p, v1.as_mut_ptr() as usize, &mut e19, &mut e05, &mut e11);
            if attr_cell_value(&v1, 0) > 0xf && attr_cell_value(&v1, 0) < 0x14 {
                set_attr_cell_value(&mut v1, 0, 0x14);
                for k in [1isize, 2, 3, 4, 5, 6, 10, 11, 9] {
                    set_attr_cell_value(&mut v1, k, 1);
                }
            }
            let rf = || (s8(6).wrapping_add(0xf)) as i16;
            // (a, c) = the starting values of cells 5 and 4 at the end of the positions
            let mut ac: Option<(i16, i16)> = None;
            let mut best: i8 = -1;
            let mut tem20 = false;
            for k in 0..8isize {
                let a = attr_cell_value(&v1, k);
                if a == 0x14 {
                    tem20 = true;
                    break;
                }
                if a > 5 && a < 0x14 && (best == -1 || a > attr_cell_value(&v1, best as isize)) {
                    best = k as i8;
                }
            }
            if !tem20 {
                if best > -1 {
                    set_attr_cell_value(&mut v1, best as isize, 0x14);
                } else if exe::utils_random(0x14) == 0 {
                    set_attr_cell_value(&mut v1, 0, 0x14);
                    for k in [1isize, 2, 3, 5, 6, 10, 11, 9] {
                        set_attr_cell_value(&mut v1, k, 1);
                    }
                    ac = Some((1, 1));
                } else {
                    let r = s16(0xb6);
                    // each draw band: the drawn cells (15..20, in this order) and those that become 20
                    let (sorteadas, vinte): (&[isize], &[isize]) = if r < 1 {
                        (&[], &[1])
                    } else if r < 7 {
                        (&[1], &[2])
                    } else if r < 0xb {
                        (&[1, 3], &[2])
                    } else if r < 0xf {
                        (&[1, 7], &[2])
                    } else if r < 0x10 {
                        (&[1, 3, 4], &[2])
                    } else if r < 0x11 {
                        (&[1, 7, 4], &[2])
                    } else if r < 0x25 {
                        (&[], &[2])
                    } else if r < 0x31 {
                        (&[3], &[2])
                    } else if r < 0x3d {
                        (&[7], &[2])
                    } else if r < 0x49 {
                        (&[7, 4], &[2])
                    } else if r < 0x55 {
                        (&[3, 4], &[2])
                    } else if r < 0x56 {
                        (&[6], &[2])
                    } else if r < 0x65 {
                        (&[3], &[4])
                    } else if r < 0x67 {
                        (&[3, 5], &[4])
                    } else if r < 0x6a {
                        (&[7, 5], &[4])
                    } else if r < 0x7e {
                        (&[], &[4])
                    } else if r < 0x8c {
                        (&[5], &[4])
                    } else if r < 0x8e {
                        (&[6, 5], &[4])
                    } else if r < 0x8f {
                        (&[6], &[4])
                    } else if r < 0x95 {
                        (&[], &[4, 5])
                    } else if r < 0x9b {
                        (&[6], &[5])
                    } else if r < 0xa1 {
                        (&[5], &[6])
                    } else {
                        (&[], &[6])
                    };
                    for &k in vinte {
                        set_attr_cell_value(&mut v1, k, 0x14);
                    }
                    for &k in sorteadas {
                        let x = rf();
                        set_attr_cell_value(&mut v1, k, x);
                    }
                }
            }
            if ac.is_none() {
                // the sides: right (9), left (10), center (11)
                if attr_cell_value(&v1, 0) != 0x14 {
                    let mut sides = true;
                    if attr_cell_value(&v1, 1) >= 0xf {
                        set_attr_cell_value(&mut v1, 11, 0x14);
                    } else if attr_cell_value(&v1, 7) >= 0xf && attr_cell_value(&v1, 9) < 0xf && attr_cell_value(&v1, 10) < 0xf {
                        if exe::utils_random(10) >= 3 {
                            set_attr_cell_value(&mut v1, 9, 0x14);
                            sides = false;
                        } else {
                            set_attr_cell_value(&mut v1, 10, 0x14);
                        }
                    }
                    while sides {
                        if attr_cell_value(&v1, 9) >= 0x14 || attr_cell_value(&v1, 10) >= 0x14 || attr_cell_value(&v1, 11) >= 0x14 {
                            break;
                        }
                        if exe::utils_random(0xb) < 4 || exe::utils_random(attr_cell_value(&v1, 11) as i32) > 5 {
                            set_attr_cell_value(&mut v1, 11, 0x14);
                        }
                        if exe::utils_random(0xb) > 8 || exe::utils_random(attr_cell_value(&v1, 10) as i32) > 5 {
                            set_attr_cell_value(&mut v1, 10, 0x14);
                        }
                        if exe::utils_random(0xb) < 4 || exe::utils_random(attr_cell_value(&v1, 9) as i32) > 5 {
                            set_attr_cell_value(&mut v1, 9, 0x14);
                            break;
                        }
                    }
                }
                let a = attr_cell_value(&v1, 5);
                let mut c = attr_cell_value(&v1, 4);
                if a >= 0xf && c < 0xf && attr_cell_value(&v1, 11) < 0xf {
                    c = a;
                }
                ac = Some((a, c));
            }
            let (a, c) = ac.unwrap();
            let m = (a as i32 / 2).max(c as i32);
            set_attr_cell_value(&mut v1, 4, m as i8 as i16);
            let m = (attr_cell_value(&v1, 1) as i32 / 2).max(attr_cell_value(&v1, 2) as i32);
            set_attr_cell_value(&mut v1, 2, m as i8 as i16);
            if attr_cell_value(&v1, 6) >= 0xf && attr_cell_value(&v1, 11) < 0xf {
                let x = s8(0xb).wrapping_add(10);
                let y = s8(7).wrapping_add(0xe) as i16;
                let v5 = attr_cell_value(&v1, 5);
                set_attr_cell_value(&mut v1, 5, (if y > v5 { y } else { v5 }) as i8 as i16);
                let v4 = attr_cell_value(&v1, 4);
                set_attr_cell_value(&mut v1, 4, (if x as i16 > v4 { x as i16 } else { v4 }) as i8 as i16);
            }
            // cells 12 and 13
            let one_twenty = || (s8(exe::utils_random(0x14)).wrapping_add(1)) as i16;
            let mut a = attr_cell_value(&v1, 12);
            let mut c = attr_cell_value(&v1, 13);
            let mut check_c = true;
            if a == 0x14 || c == 0x14 {
            } else if in_range(a, 1, 20) {
                if in_range(c, 1, 20) && c <= a {
                    a = 0x14;
                    set_attr_cell_value(&mut v1, 12, a);
                } else {
                    c = 0x14;
                    set_attr_cell_value(&mut v1, 13, c);
                    check_c = false;
                }
            } else if in_range(c, 1, 20) {
                a = 0x14;
                set_attr_cell_value(&mut v1, 12, a);
            } else if attr_cell_value(&v1, 10) > attr_cell_value(&v1, 9) {
                set_attr_cell_value(&mut v1, 12, 0x14);
                c = one_twenty();
                a = attr_cell_value(&v1, 12);
                set_attr_cell_value(&mut v1, 13, c);
            } else {
                set_attr_cell_value(&mut v1, 13, 0x14);
                let n = one_twenty();
                c = attr_cell_value(&v1, 13);
                set_attr_cell_value(&mut v1, 12, n);
                a = n;
            }
            if check_c && !in_range(c, 1, 20) {
                c = one_twenty();
                a = attr_cell_value(&v1, 12);
                set_attr_cell_value(&mut v1, 13, c);
            }
            if !in_range(a, 1, 20) {
                let n = one_twenty();
                c = attr_cell_value(&v1, 13);
                set_attr_cell_value(&mut v1, 12, n);
                a = n;
            }
            if a != 0x14 && c != 0x14 {
                if exe::utils_random(4) != 0 {
                    a = attr_cell_value(&v1, 12);
                    set_attr_cell_value(&mut v1, 13, 0x14);
                } else {
                    a = 0x14;
                    set_attr_cell_value(&mut v1, 12, a);
                }
            }
            // ---- attributes outside 1..20 (from cell 12 on): by the template ----
            let mut away = false;
            if a != -0x7f {
                let mut k = 12isize;
                loop {
                    let x = attr_cell_value(&v1, k);
                    if x < 1 || x > 20 {
                        away = true;
                        break;
                    }
                    k += 1;
                    if attr_cell_value(&v1, k) == -0x7f {
                        break;
                    }
                }
            }
            if away {
                let mut molde = 0usize;
                let mut count = 0xfai32;
                loop {
                    let r = exe::utils_random(gi(G_STAFF_COUNT));
                    let q = rd(G_STAFF_TABLE).wrapping_add((r as usize).wrapping_mul(staff::SIZE));
                    let cj = read_usize(q + staff::PLAYER);
                    if cj != 0 && in_range(w(cj + 5), 1, 200) {
                        let mut e35 = 0i8;
                        if b(0x9b59b8) != 0 {
                            clear_attr_vector(G_PLAYER_INIT_ATTRIBUTE_VECTOR_A);
                            clear_attr_vector(G_PLAYER_INIT_ATTRIBUTE_VECTOR_B);
                            wb(0x9b59b8, 0);
                        }
                        exe::database_player_to_attribute_vector(j, p, G_PLAYER_INIT_ATTRIBUTE_VECTOR_A, &mut e1a, core::ptr::null_mut(), core::ptr::null_mut());
                        exe::database_player_to_attribute_vector(cj, q, G_PLAYER_INIT_ATTRIBUTE_VECTOR_B, core::ptr::null_mut(), core::ptr::null_mut(), core::ptr::null_mut());
                        let dif = (read_i16(j + player_sheet::CURRENT_ABILITY) as i32 - w(cj + 5) as i32).abs();
                        let mut esc = ftol(dif as f64 * read_f64(rdata::F64_2_5));
                        let g0 = w(G_PLAYER_INIT_ATTRIBUTE_VECTOR_A);
                        let comparar = if g0 == 0x14 {
                            if w(G_PLAYER_INIT_ATTRIBUTE_VECTOR_B) == g0 {
                                esc = 0;
                                false
                            } else {
                                true
                            }
                        } else {
                            g0 != -0x7f
                        };
                        if comparar {
                            let mut o = 0isize;
                            loop {
                                let dv = w((0xae2114 + o) as usize);
                                if dv < 1 || dv > 20 {
                                    esc += 100;
                                } else {
                                    let sv = w((0xae2044 + o) as usize);
                                    if in_range(sv, 1, 20) {
                                        if e35 == 0 {
                                            esc += (g0 as i32 - w(G_PLAYER_INIT_ATTRIBUTE_VECTOR_B) as i32).abs() * 1000;
                                        } else if e35 < e1a as i8 {
                                            esc += (sv as i32 - dv as i32).abs() * 25;
                                        } else {
                                            esc += (sv as i32 - dv as i32).abs() * 16;
                                        }
                                    }
                                }
                                e35 = e35.wrapping_add(1);
                                o = e35 as isize * 3;
                                if w((0xae2044 + o) as usize) == -0x7f {
                                    break;
                                }
                            }
                        }
                        if esc < e10 || molde == 0 {
                            molde = cj;
                            e10 = esc;
                        }
                    }
                    count -= 1; // the 250 drawn
                    if count == 0 {
                        break;
                    }
                }
                let start = e19 as i8 as isize;
                if molde == 0 {
                    let mut k = start;
                    while attr_cell_value(&v1, k) != -0x7f {
                        let x = attr_cell_value(&v1, k);
                        if x < 1 || x > 20 {
                            let r = s8(7);
                            let c = r.wrapping_add(((read_i16(j + player_sheet::CURRENT_ABILITY) as i32 / 10) as i8).wrapping_sub(3));
                            let n = if c < 1 { s8(8).wrapping_add(1) as i16 } else if c > 20 { 0x14 } else { c as i16 };
                            set_attr_cell_value(&mut v1, k, n);
                            if attr_cell_weight(&v1, k) == reroll_weight(&v1) {
                                set_attr_cell_value(&mut v1, k, s16(5).wrapping_add(1));
                            }
                        }
                        k += 1;
                    }
                } else {
                    exe::database_player_to_attribute_vector(molde, p, v2.as_mut_ptr() as usize, core::ptr::null_mut(), core::ptr::null_mut(), core::ptr::null_mut());
                    let mut hj = read_i16(j + player_sheet::CURRENT_ABILITY);
                    if !in_range(hj, 1, 200) {
                        hj = s16(100).wrapping_add(1);
                    }
                    let mut hm = w(molde + 5);
                    if !in_range(hm, 1, 200) {
                        hm = hj;
                    }
                    let mut k = start;
                    while attr_cell_value(&v1, k) != -0x7f {
                        let x = attr_cell_value(&v1, k);
                        if in_range(x, 1, 20) {
                            if attr_cell_weight(&v1, k) == reroll_weight(&v1) {
                                set_attr_cell_value(&mut v1, k, (x as i32 - 10).max(1) as i8 as i16);
                            }
                        } else {
                            let t = attr_cell_value(&v2, k);
                            let n = if t > 0 && t < 0x15 {
                                let mut c: i8 = if k < e11 as i8 as isize {
                                    (((hj as i32 - hm as i32) / 10) as i8).wrapping_add(t as u8 as i8)
                                } else {
                                    let c = t as u8 as i8;
                                    if c <= 5 {
                                        c.wrapping_add(s8(5))
                                    } else if c >= 0xf {
                                        c.wrapping_sub(s8(4))
                                    } else {
                                        c
                                    }
                                };
                                c = c.wrapping_add(s8(6).wrapping_sub(3));
                                if c < 1 { s8(8).wrapping_add(1) as i16 } else if c > 20 { 0x14 } else { c as i16 }
                            } else {
                                let r = s8(0xb);
                                let c = r.wrapping_add(((read_i16(j + player_sheet::CURRENT_ABILITY) as i32 / 10) as i8).wrapping_sub(5));
                                if c < 1 { s8(8).wrapping_add(1) as i16 } else if c > 20 { 0x14 } else { c as i16 }
                            };
                            set_attr_cell_value(&mut v1, k, n);
                            let o = k * 3;
                            if o == 0x9c || o == 0x9f {
                                let x = attr_cell_value(&v1, k);
                                if x < 0xc {
                                    set_attr_cell_value(&mut v1, k, x.wrapping_add(s8(0xd - x as i32) as i16));
                                }
                            } else if (o == 0x6c || o == 0x6f || o == 0x78) && age < 0x16 && attr_cell_value(&v1, k) > 0xf {
                                let x = attr_cell_value(&v1, k).wrapping_sub(s8(5) as i16);
                                set_attr_cell_value(&mut v1, k, x);
                            }
                            if attr_cell_weight(&v1, k) == reroll_weight(&v1) {
                                set_attr_cell_value(&mut v1, k, s16(10).wrapping_add(1));
                            }
                        }
                        k += 1;
                    }
                }
            }
            (exe::database_attribute_vector_to_player(j, p, v1.as_mut_ptr() as usize) as u32);
            if read_u8(j + player_sheet::GOALKEEPER) == 0x14 && read_i8(j + player_sheet::JUMPING) < 8 {
                wb(j + player_sheet::JUMPING, (exe::utils_random(6) as u8).wrapping_add(5));
            }
        } else {
            // ---- non-player only: an age outside 29..75 randomizes the birth date ----
            let age = age_at_date(Staff(p), data);
            let (young, old) = if on(Opt::YoungAndOldStaff) { (0x14, 0x5a) } else { (0x1d, 0x4b) };
            if age < young || age > old {
                let a18 = read_i16(p + staff::AGE);
                let year: u32 = if a18 > 0x76c && a18 < 0x7af { a18 as u16 as u32 } else { (exe::utils_random(0x1a) + 0x794) as u32 };
                let month = exe::utils_random(0xb);
                let day = exe::utils_random(0x1b) + 1;
                exe::date_set(p + staff::DATE_OF_BIRTH, day as u32, month as u32, year, -1);
            }
            ww(p + staff::AGE, age_at_date(Staff(p), data) as i16);
        }

        let nj = NonPlayer(read_usize(p + staff::NON_PLAYER));
        if !nj.is_null() {
            // ---- the non-player: the reputations (+0xc, +0xa, +8) ----
            let a = nj.world_reputation().wrapping_mul(50);
            let di = nj.current_reputation().wrapping_mul(50);
            let bp = nj.home_reputation().wrapping_mul(50);
            ww(nj.addr() + non_player::CURRENT_REPUTATION, di);
            ww(nj.addr() + non_player::WORLD_REPUTATION, a);
            ww(nj.addr() + non_player::HOME_REPUTATION, bp);
            let rep = |x: usize| w(x + club::REPUTATION);
            let vezes = |x: usize, k: usize| ftol(rep(x) as f64 * read_f64(k)) as i16;
            if !in_range(a, 1, 10000) {
                let c = read_usize(p + staff::CLUB_JOB);
                let s = read_usize(p + staff::NATIONAL_JOB);
                ww(nj.addr() + non_player::WORLD_REPUTATION, if c != 0 && rep(c) > 0x1676 {
                    vezes(c, 0x969510)
                } else if s != 0 {
                    vezes(s, 0x968968)
                } else {
                    1
                });
            }
            let x = nj.world_reputation();
            let bx = if x < 1 { 1 } else if x > 10000 { 10000 } else { x };
            ww(nj.addr() + non_player::WORLD_REPUTATION, bx);
            if !in_range(di, 1, 10000) {
                let c = read_usize(p + staff::CLUB_JOB);
                let s = read_usize(p + staff::NATIONAL_JOB);
                ww(nj.addr() + non_player::CURRENT_REPUTATION, if in_range(bp, 1, 10000) {
                    bp
                } else if in_range(bx, 1, 10000) {
                    bx
                } else if c != 0 {
                    rep(c)
                } else if s != 0 {
                    vezes(s, 0x968978)
                } else {
                    1
                });
            }
            let x = nj.current_reputation();
            let di2 = if x < 1 { 1 } else if x > 10000 { 10000 } else { x };
            ww(nj.addr() + non_player::CURRENT_REPUTATION, di2);
            if !in_range(bp, 1, 10000) {
                let c = read_usize(p + staff::CLUB_JOB);
                let s = read_usize(p + staff::NATIONAL_JOB);
                ww(nj.addr() + non_player::HOME_REPUTATION, if in_range(di2, 1, 10000) {
                    di2
                } else if in_range(bx, 1, 10000) {
                    bx
                } else if c != 0 {
                    vezes(c, 0x9689d8)
                } else if s != 0 {
                    vezes(s, 0x968978)
                } else {
                    1
                });
            }
            let x = nj.home_reputation();
            ww(nj.addr() + non_player::HOME_REPUTATION, if x < 1 { 1 } else if x > 10000 { 10000 } else { x });
            let c = read_usize(p + staff::CLUB_JOB);
            if c == 0 || read_usize(c + club::NATION) == read_usize(p + staff::NATION) {
                ww(nj.addr() + non_player::HOME_REPUTATION, di2);
            }
            if !in_range(nj.current_ability(), 1, 200) {
                let c = read_usize(p + staff::CLUB_JOB);
                let s = read_usize(p + staff::NATIONAL_JOB);
                ww(nj.addr() + non_player::CURRENT_ABILITY, if c != 0 {
                    (rep(c) as i32 / 50) as i16
                } else if s != 0 {
                    (rep(s) as i32 / 50) as i16
                } else {
                    s16(100).wrapping_add(1)
                });
            }
            if !in_range(nj.potential_ability() as i16 , 1, 200) {
                let r = s16(200).wrapping_add(1);
                let x = nj.current_ability();
                ww(nj.addr() + non_player::POTENTIAL_ABILITY, if x > r { x } else { r });
            }
            let nation = read_usize(p + staff::NATION);
            if nation != 0 && (nj.directness() as u8) == 0 {
                let id = gi(nation);
                let home = [KEY_NATION_REPUBLIC_OF_IRELAND, KEY_NATION_ENGLAND, KEY_NATION_SCOTLAND, KEY_NATION_NORTHERN_IRELAND, KEY_NATION_WALES, KEY_NATION_NORWAY].iter().any(|&k| id == gi(k));
                let v = if home {
                    let x = 0xdu8.wrapping_sub(exe::utils_random(0xe) as u8);
                    x.wrapping_add(exe::utils_random(8) as u8)
                } else {
                    let x = 5u8.wrapping_sub(exe::utils_random(5) as u8);
                    x.wrapping_add(exe::utils_random(7) as u8)
                };
                wb(nj.addr() + non_player::DIRECTNESS, v);
            }
            // ---- attributes outside 1..20: from the template ----
            exe::database_non_player_to_attribute_vector(nj, p, v1.as_mut_ptr() as usize, core::ptr::null_mut());
            let mut away = false;
            if attr_cell_value(&v1, 0) != -0x7f {
                let mut k = 0isize;
                loop {
                    let x = attr_cell_value(&v1, k);
                    if x < 1 || x > 20 {
                        away = true;
                        break;
                    }
                    k += 1;
                    if attr_cell_value(&v1, k) == -0x7f {
                        break;
                    }
                }
            }
            if away {
                let c = read_usize(p + staff::CLUB_JOB);
                if read_u8(p + staff::JOB_FOR_CLUB) == 5 && c != 0 && rep(c) > 0x186a {
                    // the big club’s coach
                    let e_360 = || read_usize(p + staff::NATION) != 0 && gi(read_usize(p + staff::NATION)) == gi(KEY_NATION_ITALY);
                    let fora20 = |o: usize| signed_byte_at(nj.addr() + o) < 1 || signed_byte_at(nj.addr() + o) > 20;
                    if fora20(non_player::DIRECTNESS) {
                        wb(nj.addr() + non_player::DIRECTNESS, (if e_360() { s8(0x10).wrapping_add(1) } else { s8(0xe).wrapping_add(7) }) as u8);
                    }
                    if fora20(non_player::ATTACKING) {
                        let c = read_usize(p + staff::CLUB_JOB);
                        wb(nj.addr() + non_player::ATTACKING, (if rep(c) > 0x1e46 {
                            if e_360() { s8(4).wrapping_add(0xd) } else { s8(8).wrapping_add(0xd) }
                        } else {
                            s8(9).wrapping_add(0xc)
                        }) as u8);
                    }
                    if fora20(non_player::MOTIVATING) {
                        wb(nj.addr() + non_player::MOTIVATING, s8(0xd).wrapping_add(8) as u8);
                    }
                    if fora20(non_player::PRESSING) {
                        wb(nj.addr() + non_player::PRESSING, s8(0xd).wrapping_add(8) as u8);
                    }
                    if fora20(non_player::TACTICS) {
                        let c = read_usize(p + staff::CLUB_JOB);
                        wb(nj.addr() + non_player::TACTICS, (if rep(c) > 0x1e46 {
                            if e_360() { s8(7).wrapping_add(0xe) } else { s8(9).wrapping_add(0xc) }
                        } else {
                            s8(0xb).wrapping_add(0xa)
                        }) as u8);
                    }
                }
                let mut molde = 0usize;
                let mut best = e10;
                let mut count = 0xfai32;
                loop {
                    let r = exe::utils_random(gi(G_STAFF_COUNT));
                    let q = rd(G_STAFF_TABLE).wrapping_add((r as usize).wrapping_mul(staff::SIZE));
                    let cn = read_usize(q + staff::NON_PLAYER);
                    if cn != 0 && in_range(w(cn + 4), 1, 200) {
                        let mut e35 = 0i8;
                        if b(0x9b59b9) != 0 {
                            clear_attr_vector(G_NON_PLAYER_ATTRIBUTE_VECTOR);
                            clear_attr_vector(0xae2238);
                            wb(0x9b59b9, 0);
                        }
                        exe::database_non_player_to_attribute_vector(nj, p, G_NON_PLAYER_ATTRIBUTE_VECTOR, core::ptr::null_mut());
                        exe::database_non_player_to_attribute_vector(cn, q, 0xae2238, core::ptr::null_mut());
                        let dif = (nj.current_ability() as i32 - w(cn + 4) as i32).abs();
                        let mut esc = ftol(dif as f64 * read_f64(rdata::F64_2_5));
                        if w(G_NON_PLAYER_ATTRIBUTE_VECTOR) != -0x7f {
                            let mut o = 0isize;
                            loop {
                                let dv = w((0xae2238 + o) as usize);
                                if dv < 1 || dv > 20 {
                                    esc += 100;
                                } else {
                                    let sv = w((0xae18bc + o) as usize);
                                    if in_range(sv, 1, 20) {
                                        esc += (sv as i32 - dv as i32).abs() * 16;
                                    }
                                }
                                e35 = e35.wrapping_add(1);
                                o = e35 as isize * 3;
                                if w((0xae18bc + o) as usize) == -0x7f {
                                    break;
                                }
                            }
                        }
                        if esc < best || molde == 0 {
                            molde = cn;
                            best = esc;
                        }
                    }
                    count -= 1;
                    if count == 0 {
                        break;
                    }
                }
                e10 = best;
                if molde != 0 {
                    exe::database_non_player_to_attribute_vector(molde, p, v2.as_mut_ptr() as usize, core::ptr::null_mut());
                    let mut hn = nj.current_ability();
                    if !in_range(hn, 1, 200) {
                        hn = s16(100).wrapping_add(1);
                    }
                    let mut hm = w(molde + 4);
                    if !in_range(hm, 1, 200) {
                        hm = hn;
                    }
                    if attr_cell_value(&v1, 0) != -0x7f {
                        let mut k = 0isize;
                        loop {
                            let x = attr_cell_value(&v1, k);
                            if x < 1 || x > 20 {
                                let t = attr_cell_value(&v2, k);
                                let c = if in_range(t, 1, 20) {
                                    let d = (((hn as i32 - hm as i32) / 10) as i8).wrapping_add(t as u8 as i8);
                                    d.wrapping_add(s8(6).wrapping_sub(3))
                                } else {
                                    let r = s8(6);
                                    r.wrapping_add(((nj.current_ability() as i32 / 10) as i8).wrapping_sub(3))
                                };
                                set_attr_cell_value(&mut v1, k, if c < 1 { s8(8).wrapping_add(1) as i16 } else if c > 20 { 0x14 } else { c as i16 });
                            }
                            k += 1;
                            if attr_cell_value(&v1, k) == -0x7f {
                                break;
                            }
                        }
                    }
                } else if attr_cell_value(&v1, 0) != -0x7f {
                    let mut k = 0isize;
                    loop {
                        let x = attr_cell_value(&v1, k);
                        if x < 1 || x > 20 {
                            let r = s8(7);
                            let c = r.wrapping_add(((nj.current_ability() as i32 / 10) as i8).wrapping_sub(3));
                            set_attr_cell_value(&mut v1, k, if c < 1 { s8(8).wrapping_add(1) as i16 } else if c > 20 { 0x14 } else { c as i16 });
                        }
                        k += 1;
                        if attr_cell_value(&v1, k) == -0x7f {
                            break;
                        }
                    }
                }
            }
            (exe::database_attribute_vector_to_non_player(nj, p, v1.as_mut_ptr() as usize) as u32);
            // ---- the job: scout (9), physio (8), coach (10) ----
            let ate = |o: usize, max: i8, n: i32, base: u8| {
                if signed_byte_at(nj.addr() + o) > max {
                    wb(nj.addr() + o, (exe::utils_random(n) as u8).wrapping_add(base));
                }
            };
            let job = read_u8(p + staff::JOB_FOR_CLUB);
            if job == 9 && exe::utils_random(100) != 0 {
                let a17 = nj.judgement();
                wb(nj.addr() + non_player::BUSINESS, 1);
                wb(nj.addr() + non_player::PHYSIOTHERAPY, 1);
                if a17 < 5 {
                    wb(nj.addr() + non_player::JUDGEMENT, (exe::utils_random(5) as u8).wrapping_add(4));
                }
                if nj.judging_potential() < 4 {
                    wb(nj.addr() + non_player::JUDGING_POTENTIAL, (exe::utils_random(5) as u8).wrapping_add(3));
                }
                ate(non_player::COACHING, 8, 8, 1);
                ate(non_player::COACHING_GKS, 8, 8, 1);
                ate(non_player::COACHING_TECHNIQUE, 5, 5, 1);
                ate(non_player::DIRECTNESS, 5, 5, 1);
                ate(non_player::MARKING, 5, 5, 1);
            } else if job == 8 && exe::utils_random(100) != 0 {
                wb(nj.addr() + non_player::BUSINESS, 1);
                wb(nj.addr() + non_player::PHYSIOTHERAPY, 1);
            } else if job == 0xa && exe::utils_random(100) != 0 {
                let a1e = nj.physiotherapy() as i8;
                wb(nj.addr() + non_player::BUSINESS, 1);
                if a1e < 5 {
                    wb(nj.addr() + non_player::PHYSIOTHERAPY, (exe::utils_random(10) as u8).wrapping_add(4));
                }
                for o in [0x10usize, 0x11, 0x12, 0x13, 0x17, 0x18, 0x1a] {
                    ate(o, 5, 5, 1);
                }
            }
            // ---- the famous names (+0x43) ----
            let name = |s: usize| exe::staff_name_equals(p, s) != 0;
            if name(0x9b63e0) {
                wb(nj.addr() + non_player::FORMATION, 3);
                wb(nj.addr() + non_player::DIRECTNESS, 7);
                wb(nj.addr() + non_player::ATTACKING, 0x11);
            } else if name(0x9b63d0) || name(0x9b63c4) || name(0x9b63b4) || name(0x9b63a8) {
                wb(nj.addr() + non_player::FORMATION, 3);
            } else if name(0x9b6398) || name(0x9b6388) || name(0x9b6378) || name(0x9b6368) || name(0x9b635c) {
                wb(nj.addr() + non_player::FORMATION, 2);
            } else if name(0x9b634c) {
                wb(nj.addr() + non_player::FORMATION, 6);
            } else {
                let x = nj.formation();
                if x == 0 || x >= 10 {
                    let r = exe::utils_random(0x1a);
                    if (r as u32) <= 0x19 {
                        const TABELA: [u8; 26] = [0, 1, 1, 2, 2, 2, 2, 2, 2, 3, 3, 3, 3, 3, 3, 4, 4, 5, 5, 5, 6, 6, 6, 7, 7, 8];
                        wb(nj.addr() + non_player::FORMATION, TABELA[r as usize]);
                    }
                }
            }
            for k in 0..8 {
                wd(nj.addr() + non_player::GOALKEEPER + 4 * k, 0);
            }
            // ---- the missing role ----
            if read_u8(p + staff::JOB_FOR_CLUB) == 0 && read_u8(p + staff::JOB_FOR_NATION) == 0 {
                let (c21, c1b, a10, a11) = (nj.tactics(), (nj.motivating() as i8), nj.coaching(), nj.coaching_gks());
                wb(p + staff::JOB_FOR_CLUB, if read_usize(p + staff::PLAYER) != 0 {
                    0xb
                } else if c21 > 10 && c1b > 10 {
                    5
                } else if (a10 > 6 || a11 > 6) && c1b > 10 && c21 > 10 {
                    6
                } else if a10 <= 6 && a11 <= 6 {
                    9 + ((nj.physiotherapy() as i8) > 10) as u8
                } else {
                    8
                });
            }
        }
        ww(p + staff::AGE, age_at_date(Staff(p), data) as i16);
        i += 1;
        p += 110;
    }

    // ---- the second pass: the ability-relative vectors and the normalizations ----
    let mut v3 = [0u8; 189];
    let mut q = rd(G_STAFF_TABLE);
    let mut k = 0i32;
    while k < gi(G_STAFF_COUNT) {
        let jj = read_usize(q + staff::PLAYER);
        let nn = read_usize(q + staff::NON_PLAYER);
        if jj != 0 {
            clear_attr_vector(v3.as_mut_ptr() as usize);
            let (mut fim_l, mut fim_p, mut fim_q) = (0u8, 0u8, 0u8);
            exe::database_player_to_attribute_vector(jj, q, v3.as_mut_ptr() as usize, &mut fim_l, &mut fim_p, &mut fim_q);
            let a = fim_l.wrapping_add(2) as i8;
            let f = fim_q as i8;
            if a < f {
                for c in a as isize..f as isize {
                    let x = attr_cell_value(&v3, c).wrapping_mul(10).wrapping_sub(w(jj + 5));
                    let x = if x > 200 { 200 } else if x < -200 { -200 } else { x };
                    set_attr_cell_value(&mut v3, c, (x as i32 / 2) as i16);
                }
            }
            (exe::database_attribute_vector_to_player(jj, q, v3.as_mut_ptr() as usize) as u32);
            exe::staff_normalise_player_physical_attributes(q);
            exe::staff_normalise_player_attributes(q);
        }
        if nn != 0 {
            clear_attr_vector(v3.as_mut_ptr() as usize);
            let mut end = 0u8;
            exe::database_non_player_to_attribute_vector(nn, q, v3.as_mut_ptr() as usize, &mut end);
            let mut c = end as i8;
            while attr_cell_value(&v3, c as isize) != -0x7f {
                let x = attr_cell_value(&v3, c as isize).wrapping_mul(10).wrapping_sub(w(nn + 4));
                let x = if x > 200 { 200 } else if x < -200 { -200 } else { x };
                set_attr_cell_value(&mut v3, c as isize, (x as i32 / 2) as i16);
                c = c.wrapping_add(1);
            }
            (exe::database_attribute_vector_to_non_player(nn, q, v3.as_mut_ptr() as usize) as u32);
            exe::staff_normalise_non_player_attributes(q);
        }
        k += 1;
        q += 110;
    }
}

/// `database_format_name_from_strings(first, surname, common, text, size, style)`: writes the person's name into `text`
/// by style (byte) from the three strings (null or empty ones count as missing).
///
/// Styles 1 to 4: the common name, if any; otherwise, with first name and surname, 1 "%s %s", 2 "%c.%s", 3 "%s, %s"
/// (surname first), 4 "%s, %c"; otherwise the surname, otherwise the first name. 5: the common name, the surname or the
/// first name. 6: the initials ("%c" of the common name, "%c %c" of the first name and surname, "%c" of the surname or
/// the first name). 7: "%s %s" first, then the common name, the surname or the first name. With nothing: the empty
/// text. Returns 1.
///
/// Null text or size (word) < 0x69: the error box `Database.cpp 15626` and 0; style outside 1..7: the text emptied,
/// the box `15736` and 0 (the 0x200-byte locals serve only the box).
/// TapeCall through `database_format_name_from_ids` (already in Rust, through the game's address: the hook applies there too), through the
/// club screens (0x45ccf0) and through manager_manager.
/// Original: `database_format_name_from_strings` (0x53e2e0, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_format_name_from_strings(name: usize, surname: usize, common: usize, text: usize, size: u32, form: u32) -> u32 {
    let f = form as u8;
    if text == 0 || (size as u16 as i16) < 0x69 {
        database_error_box(0x3d0a);
        return 0;
    }
    if !(1..=7).contains(&f) {
        write_u8(text, 0);
        database_error_box(0x3d78);
        return 0;
    }
    let sprintf: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_CRT_SPRINTF);
    let (a, b, c) = (name, surname, common);
    let initial = |t: usize| read_i8(t) as i32;
    write_u8(text, 0);
    let two = is_nonempty_text(a) && is_nonempty_text(b);
    // what remains: the first full one in the list
    let one_of = |list: &[usize]| {
        if let Some(&t) = list.iter().find(|&&t| is_nonempty_text(t)) {
            copy_c_string(text, t);
        }
    };
    match f {
        7 => {
            if two {
                sprintf(text, 0x98f0b8, a, b); // "%s %s"
            } else {
                one_of(&[c, b, a]);
            }
        }
        6 => {
            if is_nonempty_text(c) {
                sprintf(text, 0x99ec1c, initial(c)); // "%c"
            } else if two {
                sprintf(text, 0x9b7418, initial(a), initial(b)); // "%c %c"
            } else if is_nonempty_text(b) {
                sprintf(text, 0x99ec1c, initial(b));
            } else if is_nonempty_text(a) {
                sprintf(text, 0x99ec1c, initial(a));
            }
        }
        5 => one_of(&[c, b, a]),
        _ => {
            if is_nonempty_text(c) {
                copy_c_string(text, c);
            } else if two {
                match f {
                    1 => { sprintf(text, 0x98f0b8, a, b); } // "%s %s" (dbu)
                    2 => { sprintf(text, 0x9b7410, initial(a), b); } // "%c.%s"
                    3 => { sprintf(text, 0x98f6ac, b, a); } // "%s, %s"
                    _ => { sprintf(text, 0x9b7408, b, initial(a)); } // "%s, %c"
                }
            } else {
                one_of(&[b, a]);
            }
        }
    }
    1
}

/// The texts of job roles 0..0x11 of `database_get_job_name` (code immediates, through the addresses in the exe): short lowercase,
/// short uppercase, full lowercase, full uppercase and the gender with language 4 (0: not written).
///
/// The short ones use the empty text 0xad9c64 ("<%s - COMMENT - short name>"); of the full ones, only the player's
/// (11). Role 14 does not exist (0).
pub(crate) const JOB_TITLE_TEXTS: [(usize, usize, usize, usize, u8); 18] = [
    (0x9b6b10, 0x9b6b38, 0x9b6af8, 0x9b6b04, 1), // unemployed
    (0x9b6ab0, 0x9b6ad4, 0x9b6aa4, 0x9b1234, 1), // chairman
    (0x9b6a54, 0x9b6a7c, 0x9b6a2c, 0x9b6a40, 4), // managing director
    (0x9b6780, 0x9b67a8, 0x9b6760, 0x9b6770, 1), // general manager
    (0x9b69dc, 0x9b6a04, 0x9b69ac, 0x9b69c4, 1), // director of football
    (0x9b6964, 0x9b6988, 0x9b695c, 0x9b6440, 4), // manager (dbu)
    (0x9b690c, 0x9b6934, 0x9b68f8, 0x9b642c, 4), // assistant manager
    (0x9b68a8, 0x9b68d0, 0x9b6878, 0x9b6890, 4), // reserve team manager
    (0x9b6830, 0x9b6854, 0x9b6828, 0x9b6448, 1), // coach
    (0x9b67e0, 0x9b6804, 0x9b67d0, 0x9b67d8, 4), // scout
    (0x9b6718, 0x9b673c, 0x9b6708, 0x9b6710, 1), // physio
    (0x9b66b8, 0x9b66e0, 0x9b6678, 0x9b6698, 1), // player
    (0x9b6628, 0x9b6650, 0x9b6608, 0x9b6618, 1), // player/manager
    (0x9b65b0, 0x9b65dc, 0x9b6578, 0x9b6594, 1), // player/assistant manager
    (0, 0, 0, 0, 0),
    (0x9b6530, 0x9b6554, 0x9b6510, 0x9b6520, 1), // player/coach
    (0x9b64c8, 0x9b64ec, 0x9b64a8, 0x9b64b8, 0), // retired player (no gender)
    (0x9b6460, 0x9b6484, 0x9b6450, 0x9b6450, 1), // pundit, “Media Pundit” in both
];

/// `database_get_job_name(job, short, upper, gender)`: the translated name (`FN_LANGLIB_SPRINTF`) of the job (signed
/// byte, 0..0x11 except 14) in the text [`G_JOB_NAME_BUFFER`], which is what it returns; short or full and lower or
/// upper case by the two ints.
///
/// With `gender` not null and the language (`exe::langlib_get_language`) 4, writes the gender: 4 for chief executive,
/// manager, assistant, reserve team manager and scout; 1 for the others; nothing for the retired. Job out of range: 0,
/// without writing.
///
/// Used in the club, contract, person and search screens, in the media (0x744f80, 0x74bbd0), in the regens (0x7a9650,
/// 0x7aa4c0) and in transfers (0x8d3520, 0x8dc370).
/// Original: `database_get_job_name` (0x53ad00, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_get_job_name(job: u32, short: u32, capital: u32, gender: usize) -> usize {
    let j = job as u8 as i8;
    if !(0..=0x11).contains(&j) || j == 14 {
        return 0;
    }
    let format: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_LANGLIB_SPRINTF);
    let (cm, cg, im, ig, g) = JOB_TITLE_TEXTS[j as usize];
    if short != 0 {
        format(G_JOB_NAME_BUFFER, if capital != 0 { cg } else { cm }, 0xad9c64usize);
    } else if j == 11 {
        format(G_JOB_NAME_BUFFER, if capital != 0 { ig } else { im }, 0xad9c64usize); // "<%s - COMMENT - job name>"
    } else {
        format(G_JOB_NAME_BUFFER, if capital != 0 { ig } else { im });
    }
    if g != 0 && gender != 0 && exe::langlib_get_language() == 4 {
        write_u8(gender, g);
    }
    G_JOB_NAME_BUFFER
}

/// The names of languages 1..64 of `database_get_language_name` (code immediates, by their addresses in the exe; 34 repeats Albanian), all
/// with the empty 0xad9c64 ("<%s - COMMENT - language>").
pub(crate) const LANGUAGE_NAMES: [usize; 64] = [
    0x9b73dc, 0x9b73bc, 0x9b7398, 0x9b7374, 0x9b7350, 0x9b7330, 0x9b7310, 0x9b72ec, // Albanian .. English
    0x9b72c8, 0x9b72a8, 0x9b7288, 0x9b7268, 0x9b7248, 0x9b7224, 0x9b7200, 0x9b71dc, // Finnish .. Japanese
    0x9b71bc, 0x9b719c, 0x9b7178, 0x9b7154, 0x9b7130, 0x9b710c, 0x9b70e8, 0x9b70c4, // Korean .. Spanish
    0x9b70a0, 0x9b707c, 0x9b705c, 0x9b7038, 0x9b7018, 0x9b6fb0, 0x9b6fd4, 0x9b6ff8, // Turkish .. Danish
    0x9b6f8c, 0x9b73dc, 0x9b6f68, 0x9b6f44, 0x9b6f24, 0x9b6f04, 0x9b6ee0, 0x9b6ebc, // Afrikaans, Albanian .. Georgian
    0x9b6e9c, 0x9b6e78, 0x9b6e58, 0x9b6e38, 0x9b6e18, 0x9b6df4, 0x9b6dcc, 0x9b6da8, // Hindi .. Lithuanian
    0x9b6d84, 0x9b6d60, 0x9b6d3c, 0x9b6d18, 0x9b6cf4, 0x9b6cd4, 0x9b6cb0, 0x9b6c90, // Macedonian .. Tajik
    0x9b6c70, 0x9b6c50, 0x9b6c30, 0x9b6c0c, 0x9b6bec, 0x9b6bc8, 0x9b6ba4, 0x9b6b84, // Tamil .. Zulu
];

/// `database_get_language_name(language)`: the translated name (`FN_LANGLIB_SPRINTF`) of the language (signed byte,
/// 1..64; otherwise "Unknown") in the text [0xae21d4] (100 bytes), which is what it returns.
///
/// Used in the search (0x813210) and in the person screen (0x87dd80).
/// Original: `database_get_language_name` (0x53cee0, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_get_language_name(language: u32) -> usize {
    let format: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_LANGLIB_SPRINTF);
    let x = language as u8 as i8;
    let s = if (1..=64).contains(&x) { LANGUAGE_NAMES[x as usize - 1] } else { 0x9b6b60 }; // Unknown (dbu)
    format(0xae21d4, s, 0xad9c64usize);
    0xae21d4
}

/// True if the text's first byte is 0.
pub(crate) unsafe fn is_empty_text(t: usize) -> bool {
    read_u8(t) == 0
}

/// `club_get_national_team_name(club, variant, text, size, style, quotes)`: the national team club name in `text` by
/// style (`form`, byte, 1..4; otherwise does not write).
///
/// The name is the one at `club::SHORT_NAME` with gender `short_gender_name()` (signed byte); in style 3, the one at +4
/// with gender `gender_name()`. Outside the national teams (id < [`G_CLUB_COUNT`] − 2 × [`G_NATION_COUNT`]): variant 0
/// copies the name (style 4: "Main Squad"); otherwise "Reserves" (styles 1 and 3), "Reserve" (2), "Reserve Squad" (4).
/// National team with variant: "B" or "'B'" (with `aspas`), in style 4 "B Squad"/"'B' Squad". Main national team (id <
/// clubs − nations): copies the name (style 4: "Squad"). The youth ones: under-21 or under-23 by the byte
/// [[`G_NATIONAL_TEAMS`] + `national_teams_fields::OLYMPIC_NATION_MARKS`] + the nation's id (`nation()`), "U21"/"U23"
/// (1), "Under 21"/"Under 23" (2), "Under 21's"/"Under 23's" (3), "Under 21 Squad"/"Under 23 Squad" (4). The formats go
/// to `FN_LANGLIB_SPRINTF` with (gender, gender, name). Returns 1.
///
/// Size < 0x47: the error box `Database.cpp 17935` and 0. Null club with style 1..4: the box `13471`, then the
/// original reads the null club's name and faults (the copy faults the same way). Used in the club, national team and manager
/// screens, in the match line-up (`match_screens_open_team_selection`, in Rust), in the hall of fame, in the printouts
/// and in Setup.
/// Original: `club_get_national_team_name` (0x542100, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn club_get_national_team_name(club: usize, variant: u32, text: usize, size: i32, form: u32, aspas: u32) -> u32 {
    let club = Club(club);
    let f = form as u8 as i8;
    if size < 0x47 {
        database_error_box(0x460f);
        return 0;
    }
    if (1..=4).contains(&f) && club.is_null() {
        // the original goes on with the null club as an ordinary one and faults reading its name
        database_error_box(0x349f);
        return core::ptr::read_volatile((club.addr() + 4) as *const u8) as u32;
    }
    if !(1..=4).contains(&f) {
        return 1;
    }
    let format: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_LANGLIB_SPRINTF);
    let id = read_usize(club.addr()) as i32;
    let nations = read_usize(G_NATION_COUNT) as i32;
    let clubs = read_usize(G_CLUB_COUNT) as i32;
    let (nome, g) = if f == 3 { (club.addr() + 4, club.gender_name() as i32) } else { (club.addr() + club::SHORT_NAME, (club.short_gender_name() as i8) as i32) };
    let formato = if id < clubs.wrapping_sub(nations.wrapping_mul(2)) {
        if variant == 0 {
            if f == 4 { Some(0x9b7634) } else { None } // Main Squad
        } else {
            Some([0x9b784c, 0x9b77ac, 0x9b784c, 0x9b770c][f as usize - 1]) // Reserves, Reserve, Reserves, Reserve Squad
        }
    } else if variant != 0 {
        Some(match (f == 4, aspas != 0) {
            (false, false) => 0x9b7814, // B
            (false, true) => 0x9b7830,  // 'B'
            (true, false) => 0x9b76c8,  // B Squad
            (true, true) => 0x9b76e8,   // 'B' Squad
        })
    } else if id < clubs.wrapping_sub(nations) {
        if f == 4 { Some(0x9b7658) } else { None } // Squad
    } else {
        let nation = read_usize(club.nation().addr());
        let sub23 = read_u8(nation.wrapping_add(read_usize(read_usize(G_NATIONAL_TEAMS) + national_teams_fields::OLYMPIC_NATION_MARKS))) != 0;
        Some(match (f, sub23) {
            (1, false) => 0x9b7734, // U21
            (1, true) => 0x9b7750,  // U23
            (2, false) => 0x9b776c, // Under 21 (dbu)
            (2, true) => 0x9b778c,  // Under 23
            (3, false) => 0x9b77cc, // Under 21's
            (3, true) => 0x9b77f0,  // Under 23's
            (_, false) => 0x9b7678, // Under 21 Squad
            (_, true) => 0x9b76a0,  // Under 23 Squad
        })
    };
    match formato {
        Some(s) => {
            format(text, s, g, g, nome);
        }
        None => {
            write_u8(text, 0);
            append_c_string(text, nome);
        }
    }
    1
}

/// Os nomes dos 31 atributos de jogador da `database_get_player_attribute_name` (imediatos do código, pelos endereços no exe): (abreviado, leva o
/// vazio 0xad9c64, inteiro, leva o vazio).
pub(crate) const PLAYER_ATTRIBUTE_NAMES: [(usize, bool, usize, bool); 31] = [
    (0x9b7b60, false, 0x9b7b50, false), // Acc / Acceleration
    (0x9b7af4, false, 0x9b7ae8, false), // Agg / Aggression
    (0x9b7ae4, false, 0x9b7adc, false), // Agi / Agility
    (0x9b7ad8, false, 0x9b7ac8, false), // Ant / Anticipation
    (0x9b7ac4, false, 0x9b7a98, true),  // Bal / Balance
    (0x9b7a94, false, 0x9b7a8c, false), // Bra / Bravery
    (0x9b7a88, false, 0x9b7a7c, false), // Cre / Creativity
    (0x9b7a78, false, 0x9b7a6c, false), // Cro / Crossing
    (0x9b7b30, true, 0x9b7b24, false),  // Dec / Decisions
    (0x9b7a68, false, 0x9b7a58, false), // Det / Determination
    (0x9b7a54, false, 0x9b7a48, false), // Dri / Dribbling
    (0x9b78d4, true, 0x9b78c8, false),  // Fin / Finishing
    (0x9b7a44, false, 0x9b7a3c, false), // Fla / Flair
    (0x9b7a38, false, 0x9b7a2c, false), // Han / Handling
    (0x9b7a28, false, 0x9b7a20, false), // Hea / Heading
    (0x98ea64, false, 0x9b7a14, false), // Inf / Influence
    (0x9b7a10, false, 0x9b7a08, false), // Jum / Jumping
    (0x9b7b04, true, 0x9b7af8, false),  // Lon / Long Shots
    (0x9b79d8, true, 0x9b79b0, true),   // Mar / Marking
    (0x9b7984, true, 0x9b7974, false),  // Off / Off The Ball
    (0x9b7970, false, 0x9b7968, false), // Pac / Pace
    (0x9b7964, false, 0x9b795c, false), // Pas / Passing
    (0x9b7958, false, 0x9b794c, false), // Pos / Positioning
    (0x9b792c, true, 0x9b7920, false),  // Ref / Reflexes
    (0x9b7900, true, 0x9b78f4, false),  // Set / Set Pieces
    (0x9b78c4, false, 0x9b78bc, false), // Sta / Stamina
    (0x9b78b8, false, 0x9b78ac, false), // Str / Strength
    (0x9b78a8, false, 0x9b789c, false), // Tac / Tackling
    (0x9b7898, false, 0x9b788c, false), // Tea / Teamwork
    (0x9b7888, false, 0x9b787c, false), // Tec / Technique
    (0x9b7878, false, 0x9b786c, false), // Wor / Work Rate
];

/// `database_get_player_attribute_name(attribute, text, size, abbreviated)`: clears the text and writes the translated
/// name (`FN_LANGLIB_SPRINTF`) of the player attribute (1..0x1f, signed byte), abbreviated (`abbreviated` not null) or
/// full; returns 1.
///
/// The map splits the routine at 0x542f48, which is just its middle: the real boundary goes up to
/// `staff_get_player_attribute`. Attribute out of range, null text or size (signed short) < 100: the error box
/// `Database.cpp 18237` and 0. Used in the club, search, person and training screens.
/// Original: `database_get_player_attribute_name` (0x5428a0, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_get_player_attribute_name(attribute: u32, text: usize, size: u32, abbreviated: u32) -> u32 {
    let x = attribute as u8 as i8;
    if !(1..=0x1f).contains(&x) || text == 0 || (size as u16 as i16) < 100 {
        database_error_box(0x473d);
        return 0;
    }
    let format: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_LANGLIB_SPRINTF);
    write_u8(text, 0);
    let (c, cv, l, lv) = PLAYER_ATTRIBUTE_NAMES[x as usize - 1];
    let (s, vazio) = if abbreviated != 0 { (c, cv) } else { (l, lv) }; // (dbu)
    if vazio {
        format(text, s, 0xad9c64usize);
    } else {
        format(text, s);
    }
    1
}

/// Appends one position to the position text built by `database_format_player_positions`: short or long form (translated via the global buffer
/// 0xde1f64) with a "/" separator, or a single letter only while the text is empty.
pub(crate) unsafe fn append_position_text(buf: usize, f: u8, short: usize, long: usize, long_empty: bool, letra: usize) {
    let format: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_LANGLIB_SPRINTF);
    match f {
        1 => {
            if !is_empty_text(buf) {
                append_c_string(buf, 0x9b7630); // "/"
            }
            format(0xde1f64, short, 0xad9c64usize);
            append_c_string(buf, 0xde1f64);
        }
        2 | 3 => {
            if !is_empty_text(buf) {
                append_c_string(buf, 0x9b7630);
            }
            if long_empty {
                format(0xde1f64, long, 0xad9c64usize);
            } else {
                format(0xde1f64, long);
            }
            append_c_string(buf, 0xde1f64);
        }
        _ => {
            if is_empty_text(buf) {
                append_c_string(buf, letra);
            }
        }
    }
}

/// As posições da `database_format_player_positions` (abreviado, inteiro, o inteiro leva o vazio, letra), imediatos do código.
pub(crate) const POSITION_GOALKEEPER: (usize, usize, bool, usize) = (0x9b7610, 0x9b7600, false, 0x9b760c); // GK, Goalkeeper, A
pub(crate) const POSITION_SWEEPER: (usize, usize, bool, usize) = (0x9b75e4, 0x9b75dc, false, 0x98b3f0); // SW, Sweeper, B
pub(crate) const POSITION_DEFENDER: (usize, usize, bool, usize) = (0x9b75c0, 0x9b75b0, false, 0x9b75bc); // D, Defender, C
pub(crate) const POSITION_DEFENSIVE_MIDFIELDER: (usize, usize, bool, usize) = (0x9b7588, 0x9b756c, false, 0x9b7584); // DM, Defensive Midfielder, D
pub(crate) const POSITION_ATTACKING_MIDFIELDER: (usize, usize, bool, usize) = (0x9b7544, 0x9b7528, false, 0x9b7540); // AM, Attacking Midfielder, F
pub(crate) const POSITION_MIDFIELDER: (usize, usize, bool, usize) = (0x9b7508, 0x9b74f8, false, 0x9b7504); // M, Midfielder, E
pub(crate) const POSITION_STRIKER: (usize, usize, bool, usize) = (0x9b74dc, 0x9b74d0, false, 0x9b74d8); // S, Striker, H
pub(crate) const POSITION_FORWARD: (usize, usize, bool, usize) = (0x9b74b4, 0x9b7484, true, 0x9b74b0); // F, Forward<%s>, G

/// `database_format_player_positions(player, text, size, style)`: the text of the player's positions (ratings
/// +0xf..+0x1a, signed bytes) by style (`form`, byte): 1 abbreviated ("D/DM RC"), 2 full with the sides in parentheses,
/// 3 full without the sides, 4 and others the letters.
///
/// The line (`append_position_text`): with the minimum rating going from 15 down to 10 (stopping when something is
/// found): goalkeeper (`goalkeeper()`), sweeper (`sweeper()`), defender (`defender()`), defensive midfielder
/// (`defensive_midfielder()`) or attacking midfielder (`attacking_midfielder()` and `midfielder()`) or midfielder
/// (`midfielder()`), and striker (`attacker()`; "forward" if also `attacking_midfielder()`, `right_side()`,
/// `left_side()` or `free_role()`). Goalkeeper at the rating: only the line. Nothing down to 10: attacking midfielder,
/// and with `attacking_midfielder()` ≥ 15 the original WRITES 15 into the player's `midfielder()` (`set_midfielder`; so
/// does the copy).
///
/// The sides (rating ≥ 15): right (+0x17), left (+0x18), centre (+0x19); style 1 abbreviated together, 2 full with a
/// slash, 4 the letters A, B, C only with empty sides. End: style 2 "%s (%s)", the others "%s %s" or just the line.
/// Returns 1.
///
/// The translated texts (`FN_LANGLIB_SPRINTF`) go through the global [0xde1f64] (the same use as the original). Null
/// text: the error box `Database.cpp 15956`; then the text is emptied and a null player gives `15967`, size (signed
/// short) < 30 `15975`; 0 in all three. The locals (line and sides, 2 KB each) are
/// written before being read. Used in the club, search, person, tactics and training screens and in the printouts.
/// Original: `database_format_player_positions` (0x53ee50, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_format_player_positions(player: usize, text: usize, size: u32, form: u32) -> u32 {
    let player = PlayerSheet(player);
    if text == 0 {
        database_error_box(0x3e54);
        return 0;
    }
    write_u8(text, 0);
    if player.is_null() || (size as u16 as i16) < 0x1e {
        database_error_box(if player.is_null() { 0x3e5f } else { 0x3e67 });
        return 0;
    }
    let format: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_LANGLIB_SPRINTF);
    let sprintf: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_CRT_SPRINTF);
    let f = form as u8;
    let mut row = [0u8; 0x7d0];
    let mut sides = [0u8; 0x7c0];
    let buf = row.as_mut_ptr() as usize;
    let pos = |p: (usize, usize, bool, usize)| append_position_text(buf, f, p.0, p.1, p.2, p.3);
    let mut minimum: u8 = 0xf;
    loop {
        write_u8(buf, 0);
        let t = minimum as i32;
        if (player.goalkeeper() as i32) >= t {
            pos(POSITION_GOALKEEPER);
        }
        if (player.sweeper() as i32) >= t {
            pos(POSITION_SWEEPER);
        }
        if (player.defender() as i32) >= t {
            pos(POSITION_DEFENDER);
        }
        if (player.defensive_midfielder() as i32) >= t {
            pos(POSITION_DEFENSIVE_MIDFIELDER);
        } else if (player.attacking_midfielder() as i32) >= t && (player.midfielder() as i32) >= t {
            pos(POSITION_ATTACKING_MIDFIELDER);
        } else if (player.midfielder() as i32) >= t {
            pos(POSITION_MIDFIELDER);
        }
        if (player.attacker() as i32) >= t {
            if (player.attacking_midfielder() as i32) >= t || (player.right_side() as i32) >= t || (player.left_side() as i32) >= t || (player.free_role() as i32) >= t {
                pos(POSITION_FORWARD);
            } else {
                pos(POSITION_STRIKER);
            }
        }
        if (player.goalkeeper() as i32) >= t {
            // goalkeeper: only the row (strcpy in the original; the text may be [0xde1f64] itself)
            write_u8(text, 0);
            append_c_string(text, buf);
            return 1;
        }
        minimum = minimum.wrapping_sub(1);
        if !is_empty_text(buf) || minimum < 0xa {
            break;
        }
    }
    if is_empty_text(buf) {
        if (player.attacking_midfielder() as i32) >= 0xf {
            player.set_midfielder(0xfu8 as i8); // the original writes to the player
        }
        if f == 2 || f == 3 {
            format(0xde1f64, POSITION_ATTACKING_MIDFIELDER.1);
        } else {
            format(0xde1f64, POSITION_ATTACKING_MIDFIELDER.0, 0xad9c64usize);
        }
        append_c_string(buf, 0xde1f64);
    }
    let side = sides.as_mut_ptr() as usize;
    let mut passes_left: u8 = 0xf;
    loop {
        write_u8(side, 0);
        for (o, curto, longo, letra) in [(0x17, 0x9b746c, 0x9b7464, 0x9b760c), (0x18, 0x9b744c, 0x9b7444, 0x98b3f0), (0x19, 0x9b7428, 0x9b7420, 0x9b75bc)] {
            if (read_i8(player.addr() + o) as i32) < 0xf {
                continue;
            }
            match f {
                1 => {
                    format(0xde1f64, curto, 0xad9c64usize); // R, L, C
                    append_c_string(side, 0xde1f64);
                }
                2 => {
                    if !is_empty_text(side) {
                        append_c_string(side, 0x9b7630);
                    }
                    format(0xde1f64, longo); // Right, Left, Centre
                    append_c_string(side, 0xde1f64);
                }
                4 => {
                    if is_empty_text(side) {
                        append_c_string(side, letra);
                    }
                }
                _ => {}
            }
        }
        // the original repeats the loop (from 15 to 10) while the sides stay empty; the ratings are the same
        passes_left = passes_left.wrapping_sub(1);
        if !is_empty_text(side) || passes_left < 0xa {
            break;
        }
    }
    if f == 2 && !is_empty_text(side) {
        sprintf(text, 0x9a3d8c, buf, side); // "%s (%s)" (dbu)
    } else if !is_empty_text(side) {
        sprintf(text, 0x98f0b8, buf, side); // "%s %s"
    } else {
        write_u8(text, 0); // strcpy in the original (the text may be [0xde1f64] itself)
        append_c_string(text, buf);
    }
    1
}

/// Text pointer is non-null and the text is not empty.
pub(crate) unsafe fn is_nonempty_text(t: usize) -> bool {
    t != 0 && *(t as *const u8) != 0
}

/// `database_format_name_from_ids(first, surname, common, text, size, style, person)`: looks up the name records (60
/// bytes) by index in tables [`G_FIRST_NAME_TABLE`], [`G_SECOND_NAME_TABLE`] and [`G_COMMON_NAME_TABLE`] (−1 or less:
/// null) and builds the text through `exe::database_format_name_from_strings` (with −1 at the end), which is what it
/// returns.
///
/// With `person` > −1 and [`G_HUMAN_MANAGER`]: if a human gave the person a nickname ([`G_STAFF_TABLE`] + `staff::SIZE`
/// × person; `exe::human_manager_has_nickname`) and it matches the names (`exe::database_staff_matches_names`), the
/// nickname (`exe::human_manager_get_nickname`) replaces the common name.
///
/// Null text or size (word) < 0x69: the error box `Database.cpp 15575` and 0. The 0x200-byte locals serve only the box message. Called
/// through the game's address. ~126 callers (news, screens, contracts).
/// Original: `database_format_name_from_ids` (0x53e140, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_format_name_from_ids(name: i32, surname: i32, common: i32, text: usize, size: u32, form: u32, person: i32) -> u32 {
    if text == 0 || (size as i16) < 0x69 {
        database_error_box(0x3cd7);
        return 0;
    }
    let record = |table: usize, i: i32| if i > -1 { read_usize(table).wrapping_add((i as usize).wrapping_mul(60)) } else { 0 };
    let (n, s) = (record(G_FIRST_NAME_TABLE, name), record(G_SECOND_NAME_TABLE, surname));
    let apelidos = read_usize(G_HUMAN_MANAGER);
    let mut third = None;
    if person > -1 && apelidos != 0 {
        let p = read_usize(G_STAFF_TABLE).wrapping_add((person as usize).wrapping_mul(staff::SIZE));
        if exe::human_manager_has_nickname(apelidos, p, 0) != 0 && exe::database_staff_matches_names(p, (name) as u32, (surname) as u32, (common) as u32, (0) as usize) != 0 {
            third = Some(exe::human_manager_get_nickname(apelidos, p, 0));
        }
    }
    let c = third.unwrap_or_else(|| record(G_COMMON_NAME_TABLE, common)); // o nome comum
    exe::database_format_name_from_strings(n, s, c, text, size, form, -1)
}

/// `database_format_official_name(official, text, size, style)`: the official's name (first name +4, surname +8) in
/// `text` by style (`form`, byte): 1 "%s %s", 2 "%c.%s", 3 "%s, %s" (surname first), 4 "%s, %c", 5 the surname only, 6
/// "%c %c" (the initials).
///
/// With one of the two missing: the surname (or the first name); in style 6, whichever initial exists. Official of
/// nation `official::NATION` with id equal to [`KEY_NATION_SPAIN`]: surname only, in any style. Returns 1.
///
/// Null official or text, size (word) < 0x69: the error box `Database.cpp 15815` and 0; style outside 1..6 (not
/// Spanish): the text emptied, the box `15913` and 0. Used in the events and
/// the match panel (`event_text`, `commentate_on_panel`, `draw_match_overview_panel`).
/// Original: `database_format_official_name` (0x53eab0, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_format_official_name(oficial: usize, text: usize, size: u32, form: u32) -> u32 {
    if oficial == 0 || text == 0 || (size as i16) < 0x69 {
        database_error_box(0x3dc7);
        return 0;
    }
    let (a, b) = (read_usize(oficial + 4), read_usize(oficial + 8));
    let nation = read_usize(oficial + official::NATION);
    let so_surname = nation != 0 && read_usize(nation) == read_usize(KEY_NATION_SPAIN);
    let f = form as u8;
    if !so_surname && !(1..=6).contains(&f) {
        write_u8(text, 0);
        database_error_box(0x3e29);
        return 0;
    }
    let sprintf: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_CRT_SPRINTF);
    let initial = |t: usize| read_i8(t) as i32;
    let copy = |t: usize| {
        let mut k = 0;
        loop {
            let c = read_u8(t + k);
            write_u8(text + k, c);
            if c == 0 {
                break;
            }
            k += 1;
        }
    };
    write_u8(text, 0);
    // what is left when one of the two is missing: the surname, otherwise the first name
    let um_so = || {
        if is_nonempty_text(b) {
            copy(b);
        } else if is_nonempty_text(a) {
            copy(a);
        }
    };
    let two = is_nonempty_text(a) && is_nonempty_text(b);
    if so_surname || f == 5 || (!two && f != 6) {
        um_so();
    } else {
        match f {
            1 => { sprintf(text, 0x98f0b8, a, b); } // "%s %s"
            2 => { sprintf(text, 0x9b7410, initial(a), b); } // "%c.%s"
            3 => { sprintf(text, 0x98f6ac, b, a); } // "%s, %s"
            4 => { sprintf(text, 0x9b7408, b, initial(a)); } // "%s, %c"
            _ => {
                if two {
                    sprintf(text, 0x9b7418, initial(a), initial(b)); // "%c %c"
                } else if is_nonempty_text(b) {
                    sprintf(text, 0x99ec1c, initial(b)); // "%c"
                } else if is_nonempty_text(a) {
                    sprintf(text, 0x99ec1c, initial(a));
                }
            }
        }
    }
    1
}

/// `position_mask_get_text(mask, text, upper)`: the translated position name of the mask (`FN_LANGLIB_SPRINTF` with
/// text 0xad9c64; the capitalised form if byte `capital` is not 0), and the gender by language.
///
/// In order: goalkeeper (1), support player (0x260/0x160/0x460), striker (0x40 with 0x700), wing back (0x88/0x808),
/// left winger (0x90/0xa0), right winger (0x810/0x820), central midfielder and attacking midfielder (0x100/0x200/0x400
/// with 0x18 or 0x20), centre back (0x204/0x104/0x404), left back (0x84), right back (0x804), sweeper (2), substitute
/// (0) and defender.
///
/// Returns the gender byte by language (`exe::langlib_get_language`): 2 gives 2 or 5, 5 gives 1, 4 gives 1 or 4, the
/// others 0 (substitute: always 0). Null text: 0. Used in the media (0x72d270) and in the person screen (0x87dd80).
/// Original: `position_mask_get_text` (0x5482f0, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn position_mask_get_text(mask: u32, text: usize, capital: u32) -> u8 {
    if text == 0 {
        return 0;
    }
    let format: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_LANGLIB_SPRINTF);
    let i = exe::langlib_get_language();
    let m = mask;
    let has = |x: u32| m & x == x;
    let middle = m & 0x700 != 0; // 0x100, 0x200 or 0x400
    // (lowercase, uppercase), gender with language 2 and with 4
    let (t, g2, g4): ((usize, usize), u8, u8) = if m & 1 != 0 {
        ((0x9b841c, 0x9b83f0), 2, 1) // goalkeeper
    } else if has(0x260) || has(0x160) || has(0x460) {
        ((0x9b7f60, 0x9b7f30), 5, 4) // support player
    } else if m & 0x40 != 0 && has(0x700) {
        ((0x9b83c4, 0x9b8398), 5, 4) // striker
    } else if has(0x88) || has(0x808) {
        ((0x9b7fbc, 0x9b7f90), 5, 1) // wing back
    } else if has(0x90) || has(0xa0) {
        ((0x9b8018, 0x9b7fe8), 5, 4) // left winger
    } else if has(0x810) || has(0x820) {
        ((0x9b8078, 0x9b8048), 5, 4) // right winger
    } else if middle && m & 0x18 != 0 {
        ((0x9b80dc, 0x9b80a8), 2, 1) // central midfielder
    } else if middle && m & 0x20 != 0 {
        ((0x9b8360, 0x9b8328), 2, 1) // attacking midfielder
    } else if has(0x204) || has(0x104) || has(0x404) {
        ((0x9b8140, 0x9b8110), 2, 1) // centre back
    } else if has(0x84) {
        ((0x9b82fc, 0x9b82d0), 2, 1) // left back
    } else if has(0x804) {
        ((0x9b82a4, 0x9b8278), 2, 1) // right back
    } else if m & 2 != 0 {
        ((0x9b824c, 0x9b8220), 2, 1) // sweeper
    } else if m == 0 {
        ((0x9b81f4, 0x9b81c8), 0, 0) // substitute (gender stays 0)
    } else {
        ((0x9b819c, 0x9b8170), 2, 1) // defender
    };
    format(text, if capital as u8 != 0 { t.1 } else { t.0 }, 0xad9c64);
    if m == 0 {
        return 0;
    }
    match i {
        2 => g2,
        5 => 1,
        4 => g4,
        _ => 0,
    }
}

/// `write_position_name(mask, text, size)`: the translated position name (`FN_LANGLIB_SPRINTF`; each one writes over
/// the previous; the last one written wins), counting the positions.
///
/// 1 goalkeeper, 2 sweeper, 4 centre back (with 0x200 without 0x80/0x800), defender (with 0x200) or full back, 8 wing
/// back (without 4 and 0x200) or defensive midfielder (with 0x200), 0x10 midfielder, 0x20 with none before (counts 1)
/// attacking midfielder (0x200), winger (0x80 and 0x800), left winger (0x80) or right winger, 0x40 with 0x200 striker;
/// more than 3: "utility player"; none: "player".
///
/// Returns the gender byte of the last one by language (`exe::langlib_get_language`): 2 gives 2 or 5, 5 gives 1, 4
/// gives 1 or 4; the others do not change it (starts at 0). Size < 30: the error box `Database.cpp 21281` and 0. Used in the media,
/// contracts, player search, scouts and transfers (0x8dc370).
/// Original: `write_position_name` (0x5461b0, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn write_position_name(mask: u32, text: usize, size: i32) -> u8 {
    if size < 0x1e {
        database_error_box(0x5321);
        return 0;
    }
    let format: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_LANGLIB_SPRINTF);
    let i = exe::langlib_get_language();
    let m = mask;
    let mut g = 0u8;
    // the text and the gender with language 2 and with 4 (5 always gives 1)
    let mut write = |s: usize, a: u8, c: u8| {
        format(text, s);
        match i {
            2 => g = a,
            5 => g = 1,
            4 => g = c,
            _ => {}
        }
    };
    let mut n = 0i8;
    if m & 1 != 0 {
        n = 1;
        write(0x9b7d5c, 2, 1); // goalkeeper
    }
    if m & 2 != 0 {
        n += 1;
        write(0x9b7d54, 2, 1); // sweeper
    }
    if m & 4 != 0 {
        n += 1;
        if m & 0x200 != 0 {
            if m & 0x80 == 0 && m & 0x800 == 0 {
                write(0x9b7d40, 2, 1); // central defender
            } else {
                write(0x9b7d28, 2, 1); // defender
            }
        } else {
            write(0x9b7d34, 5, 1); // full back
        }
    }
    if m & 8 != 0 {
        n += 1;
        if m & 4 == 0 && m & 0x200 == 0 {
            write(0x9b7d14, 5, 1); // attacking full back
        } else if m & 0x200 != 0 {
            write(0x9b7cfc, 2, 1); // defensive midfielder
        }
    }
    if m & 0x10 != 0 {
        n += 1;
        write(0x9b7cf0, 2, 1); // midfielder
    }
    if m & 0x20 != 0 && n == 0 {
        n = 1;
        if m & 0x200 != 0 {
            write(0x9b7cd8, 2, 1); // attacking midfielder
        } else if m & 0x80 != 0 {
            write(if m & 0x800 != 0 { 0x9b7cd0 } else { 0x9b7cc4 }, 5, 4); // winger, left winger
        } else {
            write(0x9b7cb4, 5, 4); // right winger
        }
    }
    if m & 0x40 != 0 && m & 0x200 != 0 {
        n += 1;
        write(0x9b7cac, 5, 4); // forward
    }
    if n > 3 {
        write(0x9b7c9c, 2, 1); // utility player
    }
    if n == 0 {
        write(0x9b7c94, 2, 1); // player
    }
    g
}

/// `write_player_description(person, position, strengths, text, size, gender)`: the player description
/// (`FN_LANGLIB_SPRINTF`) by strengths (`qualidades`, those of `staff_get_player_strength_flags`) and by the position
/// mask.
///
/// Forward (strengths 0x40): lethal finisher, finisher or pacy goalscorer (by the sum index + strengths % 3), poacher,
/// finisher or goalscorer (% 4), dynamic, powerful, strong, creative, exciting or skilful striker. Midfielder (position
/// 0x10): with 0x40000 "inspirational" and on top "free-scoring" (returns 0); playmaker, ball winner, dynamic,
/// hard-working, reliable, pacy. Strengths 2 (without 4): pacy or exciting full back; 4: pacy or technical defender.
///
/// Otherwise, by age (`age()` of the person [`G_STAFF_TABLE`] + `staff::SIZE` × index): veteran above index % 3 + 33
/// (without strength 1), rookie below index % 3 + 18 with `int_apps()` null and the sum % 3 = 0.
///
/// Returns the gender: with language 4, 1, 3 or 4 depending on the text; otherwise the byte `gender` (1 with language
/// 5, which the original also writes into the argument itself; the copy does not write). Size < 30: the error box
/// `Database.cpp 21564` and 0.
/// Original: `write_player_description` (0x5465a0, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn write_player_description(person: i32, position: u32, qualidades: u32, text: usize, size: i32, gender: u32) -> u8 {
    if size < 0x1e {
        database_error_box(0x543c);
        return 0;
    }
    let format: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_LANGLIB_SPRINTF);
    let i = exe::langlib_get_language();
    let g = if i == 5 { 1 } else { gender as u8 };
    let q = qualidades;
    let has = |m: u32| q & m == m;
    // the text and the gender with language 4
    let write = |s: usize, com_4: u8| {
        format(text, s);
        if i == 4 { com_4 } else { g }
    };
    let sum = person.wrapping_add(q as i32);
    if q & 0x40 != 0 {
        if has(0x2c0000) {
            return write(0x9b7f20, 1); // deadly attacker
        }
        if has(0x240000) {
            return write(if sum % 3 == 1 { 0x9b7f10 } else { 0x9b7efc }, 1); // pacey hitman, pacey goalscorer
        }
        if has(0xc0000) {
            return write(0x9b7ef0, 4); // goalpoacher
        }
        if has(0x40000) {
            if sum % 4 == 1 {
                return write(0x9b7ee8, 1); // hitman
            }
            return write(0x9b7ed4, 3); // prolific striker
        }
        for (m, s) in [(0x102000, 0x9b7ec4), (0x200800, 0x9b7eb0), (0x800, 0x9b7e9c), (0x1200, 0x9b7e88), (0x10000, 0x9b7e74)] {
            if has(m) {
                return write(s, 4); // dynamic, powerhouse, powerful, creative, exciting forward
            }
        }
        if has(0x1000) {
            return write(0x9b7e60, 1); // skilful attacker
        }
        return g;
    }
    if position & 0x10 != 0 {
        if has(0x40000) {
            if has(0x800200) {
                format(text, 0x9b7e44); // inspirational midfielder
            }
            format(text, 0x9b7e2c); // free-scoring midfielder
            return 0;
        }
        if q & 0x200 != 0 && position & 0x800 == 0 && position & 0x80 == 0 {
            return write(0x9b7e20, 1); // playmaker
        }
        for (m, s) in [(0x800000, 0x9b7e14), (0x102100, 0x9b7e00), (0x2000, 0x9b7de8), (0x8000, 0x9b7dd4), (0x200000, 0x9b7dc0)] {
            if has(m) {
                return write(s, 1); // ball-winner, dynamic, hard working, reliable, pacey midfielder
            }
        }
        return g;
    }
    if q & 2 != 0 && q & 4 == 0 {
        if has(0x200000) {
            return write(0x9b7db0, 1); // pacey full-back
        }
        if has(0x10000) {
            return write(0x9b7d9c, 1); // exciting full-back
        }
        return g;
    }
    if q & 4 != 0 {
        if has(0x200000) {
            return write(0x9b7d8c, 1); // pacey defender
        }
        if has(0x1200) {
            return write(0x9b7d78, 1); // cultured defender
        }
        return g;
    }
    if person <= -1 {
        return g;
    }
    let p = Staff(read_usize(G_STAFF_TABLE).wrapping_add((person as usize).wrapping_mul(staff::SIZE)));
    let age = (p.age() as i8) as i32;
    if q & 1 == 0 && age > person % 3 + 0x21 {
        return write(0x9b7d70, 4); // veteran
    }
    if sum % 3 != 0 || q & 1 != 0 {
        return g;
    }
    if age < person % 3 + 0x12 && p.int_apps() == 0 {
        return write(0x9b7d68, 4); // rookie
    }
    g
}

/// Score of colleague `o` as a favourite of `pessoa` at `clube` (filters and score of `staff_is_best_favoured_candidate`/`staff_pick_favoured_team_mate`: contract at
/// the club, reputation, not leaving, stats), or None if he does not qualify.
pub(crate) unsafe fn favourite_colleague_score(person: Staff, club: Club, o: Staff) -> Option<i32> {
    if o.player().is_null() {
        return None;
    }
    let id = read_usize(person.addr()) as i32;
    let oid = read_usize(o.addr()) as i32;
    if oid >= read_usize(G_STAFF_COUNT) as i32 || o == person || oid.wrapping_add(id) % 3 == 0 {
        return None;
    }
    let pref = person.staff_preferences();
    if pref != 0 && (0..3).any(|j| read_usize(pref + preferences::STAFF_DISLIKED_STAFF1 + 4 * j) == o.addr()) {
        return None; // rejected by the person
    }
    let contract = Contract(exe::contract_manager_get_contract_for_club(read_usize(G_CONTRACT_MANAGER), o, club));
    if contract.is_null() {
        return None;
    }
    let rep = o.player().current_reputation() as i32;
    if rep <= 0x109a || rep <= (club.reputation() as i32) - 0x2ee {
        return None;
    }
    if exe::transfer_manager_get_future_transfer(read_usize(G_TRANSFER_MANAGER), o, 0) != 0 || read_i16_as_i32(o.player().addr() + 5) <= 100 {
        return None;
    }
    let l0 = exe::playerstats_get_stat(read_usize(G_PLAYER_STATS), o.player(), 6, 0x11, 6.5) as f32 as f64; // fstp dword
    let m1 = exe::playerstats_get_stat(read_usize(G_PLAYER_STATS), o.player(), 6, 1, 6.5);
    let data = o.player();
    let mut n = data.current_reputation() as i32;
    if m1 > read_f32(rdata::F32_5) as f64 {
        let g = read_usize(G_PLAYER_STATS);
        let ratio = || {
            let d = read_f64(g + player_stats_fields::RATED_COUNT);
            if d == 0.0 || d.is_nan() { read_f64(rdata::F64_6_8) } else { read_f64(g + player_stats_fields::RATING_SUM) / d }
        };
        // fcompp: C0 (below or unordered) adds
        if !(ratio() + read_f64(rdata::F64_0_2) >= l0) {
            n += 500;
        } else if !(ratio() + read_f64(rdata::F64_0_1) >= l0) {
            n += 250;
        }
    }
    if pref != 0 && (0..3).any(|j| read_usize(pref + preferences::STAFF_FAVOURITE_STAFF1 + 4 * j) == o.addr()) {
        n += 1250; // already favorite
    }
    let c = data.consistency() as i32;
    if c == 20 {
        n += 75;
    } else if c > 15 {
        n += 50;
    }
    let a = o.professionalism() as i32;
    if a > 15 {
        n += 250;
    } else if a < 6 {
        n -= 100;
    }
    n += id.wrapping_add(oid) % 500; // desempate pelos ids (dbs)
    match contract.squad_status() >> 4 {
        1 => n += 750,
        2 => n += 300,
        3 => n += 150,
        _ => {}
    }
    let nation = person.nation();
    if nation != club.nation() && o.nation() == nation {
        if (contract.grievances() as usize) & 0x20020 != 0 {
            n += 1750;
        } else if exe::date_days_since(G_CURRENT_DATE, (person.date_joined_club()) as u32, (person.date_joined_club_leap_year()) as u32) < 350 && ((person.age() as i8) as i32) < 24 {
            n += 250;
        } else {
            n += 125;
        }
    }
    Some(n)
}

/// `staff_is_best_favoured_candidate(person, club, candidate)`: 1 if the candidate passes the favoured team mate
/// filters (those of `staff_pick_favoured_team_mate` without the position mask one) and none of the 50 in the club's
/// squad (`squad()`) has a strictly higher score (the `staff_pick_favoured_team_mate` score,
/// `favourite_colleague_score`); 0 otherwise.
///
/// First, the person's own filters: [`G_PLAYER_STATS`], id % 6 = r: `loyalty()` ≥ r + 6, `ambition()` ≤ 15 − r, age
/// (`FN_DATE_DAYS_SINCE`) ≥ id % 28 + 14. The original stores the candidate's score in the argument `person` itself and
/// a float in `candidate` (written before being read); the copy does not. Only `al`. Used in the media
/// (`process_transfer_squad_reactions`).
/// Original: `staff_is_best_favoured_candidate` (0x548810, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn staff_is_best_favoured_candidate(person: usize, club: usize, candidate: usize) -> u8 {
    let person = Staff(person);
    let club = Club(club);
    if person.is_null() || club.is_null() || candidate == 0 || read_usize(G_PLAYER_STATS) == 0 {
        return 0;
    }
    let id = read_usize(person.addr()) as i32;
    let r6 = id % 6;
    if (person.loyalty() as i32) < r6 + 6 || (person.ambition() as i32) > 15 - r6 {
        return 0;
    }
    if exe::date_days_since(G_CURRENT_DATE, (person.date_joined_club()) as usize as u32, (person.date_joined_club_leap_year()) as usize as u32) < id % 28 + 14 {
        return 0;
    }
    let target = match favourite_colleague_score(person, club, Staff(candidate)) {
        Some(n) => n,
        None => return 0,
    };
    for k in 0..50 {
        let o = club.squad(k);
        if o == 0 {
            continue;
        }
        if let Some(n) = favourite_colleague_score(person, club, Staff(o)) {
            if n > target {
                return 0; // there is a better one
            }
        }
    }
    1
}

/// Player stat average (PLAYERSTATS get_stat on [0xb74350]) for the person's player record, given stat type and
/// attribute, weight 6.5.
pub(crate) unsafe fn player_stat_average(person: Staff, kind: u32, attribute: u32) -> f64 {
    exe::playerstats_get_stat(read_usize(G_PLAYER_STATS), person.player().addr(), kind, attribute, 6.5)
}

/// Computed player attribute (`staff_compute_player_attribute`) of the person's player, as a signed byte.
pub(crate) unsafe fn computed_player_attribute(person: Staff, attribute: u32) -> i32 {
    exe::staff_compute_player_attribute(person, person.player(), attribute) as i8 as i32
}

/// Bit mask of the positions where the player is natural (rating 20) - goalkeeper, wing-backs, defenders, midfielders -
/// plus `soma` when the ten position ratings sum above 110.
pub(crate) unsafe fn natural_position_bits(j: usize, bits: [u32; 7], sum: u32) -> u32 {
    let b = |k: usize| signed_byte_at(j, k);
    let mut f = 0;
    if b(player_sheet::GOALKEEPER) == 20 {
        f |= bits[0];
    }
    if b(player_sheet::DEFENDER) == 20 {
        if b(player_sheet::CENTRAL) == 20 {
            f += bits[1];
        }
        if b(player_sheet::RIGHT_SIDE) == 20 || b(player_sheet::LEFT_SIDE) == 20 {
            f += bits[2];
        }
    }
    if b(player_sheet::DEFENSIVE_MIDFIELDER) == 20 && b(player_sheet::LEFT_SIDE) < 15 && b(player_sheet::RIGHT_SIDE) < 15 {
        f += bits[3];
    }
    if b(player_sheet::MIDFIELDER) == 20 && b(player_sheet::LEFT_SIDE) < 15 && b(player_sheet::RIGHT_SIDE) < 15 {
        f += bits[4];
    }
    if b(player_sheet::ATTACKING_MIDFIELDER) == 20 {
        f += bits[5];
    }
    if b(player_sheet::ATTACKER) == 20 {
        f += bits[6];
    }
    if (0x10..=0x19).map(b).sum::<i32>() > 110 {
        f += sum;
    }
    f
}

/// `staff_get_player_strength_flags(person, other)`: the strength bits of the player (`player()`) for the media,
/// scouts, search and transfers; `other` only needs to be non-null.
///
/// Natural positions (1, 4, 2, 8, 0x10, 0x20, 0x40, `natural_position_bits`), 0x1000000 if the nibble of
/// [`G_STAFF_STATE_TABLE`] + `staff_state::SIZE` × id + 0xb passes a draw(3) and
/// `exe::transfer_manager_get_future_transfer` ([`G_TRANSFER_MANAGER`]) gives 0, 0x80 by the sum of positions; then 19
/// draws (`exe::utils_random`) against the player's bytes, attributes (`computed_player_attribute`) and averages
/// (`player_stat_average`, weight 6.5, x87 in double precision with the `fstp dword` in between): 0x100
/// (`player_sheet::STAMINA`), 0x200 (`player_sheet::PASSING` plus the adjustment of averages 0x16/0xd/5/1), 0x800000
/// (average 0xe above 8), 0x400 (`player_sheet::POSITIONING`, `player_sheet::TACKLING` and average 0xe or attribute
/// 0x17 with averages 7 and 0x16), 0x800, 0x1000, 0x2000 (+0x2e, +0x40, +0x44), 0x4000, 0x20000, 0x100000, 0x200000,
/// 0x400000 (attributes 4, 0xd, 0x14, 0x15, 1), 0x8000 (`player_sheet::CONSISTENCY`), 0x10000 (attribute 0xb and
/// average 0xf), 0x40000 (reputation `current_reputation()` and averages 6/2 and 6/1), 0x80000 (averages 0x15, 0x10, 2
/// and 1).
///
/// The original stores floats in the arguments themselves (written before being read); the copy does not. Nulls: 0.
/// Original: `staff_get_player_strength_flags` (0x546ab0, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn staff_get_player_strength_flags(person: usize, other: usize) -> u32 {
    let person = Staff(person);
    if other == 0 || person.is_null() {
        return 0;
    }
    let j = || person.player();
    let b = |k: usize| signed_byte_at(j().addr(), k);
    let m = |kind: u32, attribute: u32| player_stat_average(person, kind, attribute);
    let mut f = natural_position_bits(j().addr(), [1, 4, 2, 8, 0x10, 0x20, 0x40], 0);
    let r = random(3);
    let id = read_usize(person.addr()) as u32;
    let nibble = (read_u8(read_usize(G_STAFF_STATE_TABLE).wrapping_add(id.wrapping_mul(staff_state::SIZE as u32) as usize).wrapping_add(0xb)) & 0xf) as i32;
    if nibble > r && read_usize(G_TRANSFER_MANAGER) != 0 && exe::transfer_manager_get_future_transfer(read_usize(G_TRANSFER_MANAGER), person, 0) == 0 {
        f += 0x1000000;
    }
    if !j().is_null() && (0x10..=0x19).map(b).sum::<i32>() > 110 {
        f += 0x80;
    }
    if b(player_sheet::STAMINA) > random(3) + 15 {
        f += 0x100;
    }
    let mut adjust = 0i32;
    if m(2, 0x16) > read_f32(rdata::F32_180) as f64 {
        let a = ftol(m(2, 0xd)) as i8 as i32;
        if a > 10 {
            adjust = ftol(a as f64 - read_f64(rdata::F64_65));
        }
        let x = (m(2, 5) * read_f32(rdata::F32_50) as f64) as f32; // fstp dword;
        adjust = adjust.wrapping_add(ftol(x as f64 / m(2, 1)));
    }
    if b(player_sheet::PASSING).wrapping_add(adjust) > random(50) {
        f += 0x200;
    }
    let v14 = m(2, 0xe);
    let v14f = v14 as f32; // fst dword
    if v14 > read_f64(rdata::F64_8) {
        f += 0x800000;
    }
    if b(player_sheet::POSITIONING) > random(50) && b(player_sheet::TACKLING) > random(50) {
        let mut yes = false;
        if v14f as f64 > read_f64(rdata::F64_0) {
            let r = random(10) + 5;
            yes = ftol(v14f as f64) as i8 as i32 > r;
        }
        if !yes && computed_player_attribute(person, 0x17) > random(5) + 15 {
            let x = m(2, 7) * read_f64(rdata::F64_150); // fstp qword;
            yes = m(2, 0x16) > x;
        }
        if yes {
            f += 0x400;
        }
    }
    for (k, bit) in [(0x2e, 0x800), (0x40, 0x1000), (0x44, 0x2000)] {
        if b(k) > random(5) + 15 {
            f += bit;
        }
    }
    for (a, bit) in [(4, 0x4000), (0xd, 0x20000), (0x14, 0x100000), (0x15, 0x200000), (1, 0x400000)] {
        if computed_player_attribute(person, a) > random(5) + 15 {
            f += bit;
        }
    }
    if b(player_sheet::CONSISTENCY) > random(3) + 16 {
        f += 0x8000;
    }
    if computed_player_attribute(person, 0xb) > random(4) + 14 {
        let x = m(2, 0xf); // fstp qword
        let r = random(20);
        if !(r as f64 * read_f64(rdata::F64_0_1) + read_f64(rdata::F64_7_5) >= x) {
            f += 0x10000;
        }
    }
    let v = m(2, 0x16);
    let limit = 1400 - (j().current_reputation() as i32) / 10;
    if !(limit as f64 >= v) {
        let a = m(6, 2) as f32;
        let c = m(6, 1) as f32;
        let r = random(3);
        if !((r as f64 * read_f64(rdata::F64_0_1) + read_f64(rdata::F64_0_5)) * c as f64 >= a as f64) {
            f += 0x40000;
        }
    }
    if !(m(2, 0x15) >= read_f64(rdata::F64_3)) && m(2, 0x10) > read_f64(rdata::F64_50) {
        let x = m(2, 2) * read_f64(rdata::F64_3); // fstp qword;
        if m(2, 1) > x {
            f += 0x80000;
        }
    }
    f
}

/// `staff_get_player_weakness_flags(person, club)`: the weakness bits of the player (`player()`) for the media.
///
/// Natural positions (0x20, 0x10, 0x40, 0x80, 0x100, 0x200, `natural_position_bits`), 0x800000 by the sum of positions;
/// then the draws (`exe::utils_random`, some with n = −50) against bytes of the person and of the player, attributes
/// (`computed_player_attribute`), averages (`player_stat_average`, weight 6.5) and the word `exe::injury_get_fatigue`
/// ([`G_INJURY`]): 1 (the person's `temperament()` and averages 0xb, 0xa and 1), 2 (`player_sheet::STAMINA` against a
/// draw of 4, 7, 8 or 11 by `player_sheet::NATURAL_FITNESS` and `exe::injury_get_fatigue`), 4 (starter, slot 0..10 of
/// `exe::tactics_find_selection_slot` on [`G_TACTICS`], with the `exe::match_man_score_player_for_selection` score of
/// the `exe::formation_get_slot_position` slot below 150 + draw(40)), 0x400, 0x800, 8, 0x1000, 0x2000, 0x4000, 0x8000,
/// 0x10000, 0x20000, 0x40000, 0x80000, 0x100000, 0x200000, 0x400000.
///
/// The original stores bytes and floats in the arguments themselves (written before being read; the slot passed to
/// `exe::formation_get_slot_position` is the `club` argument with the slot byte over it, and the copy builds it the
/// same way); the copy does not write into them. Nulls: 0. Used in the media (`exe::media_create_player_media_story`,
/// 0x487c70).
/// Original: `staff_get_player_weakness_flags` (0x5470d0, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn staff_get_player_weakness_flags(person: usize, club: usize) -> u32 {
    let person = Staff(person);
    if club == 0 || person.is_null() {
        return 0;
    }
    let j = || person.player();
    let b = |k: usize| signed_byte_at(j().addr(), k);
    let m = |kind: u32, attribute: u32| player_stat_average(person, kind, attribute);
    let mut f = natural_position_bits(j().addr(), [0, 0x20, 0x10, 0x40, 0x80, 0x100, 0x200], 0x800000);
    if (person.temperament() as i32) < random(4) + 5 && (b(player_sheet::AGGRESSION) > 15 || b(player_sheet::DIRTINESS) < 6) {
        let a = (m(2, 0xb) * read_f32(rdata::F32_3) as f64) as f32; // fstp dword;
        let s = (m(2, 0xa) + a as f64) as f32; // fstp dword
        if !(m(2, 1) * read_f32(rdata::F32_0_5) as f64 >= s as f64) {
            f += 1;
        }
    }
    let mut n = 4;
    let w = (exe::injury_get_fatigue(read_usize(G_INJURY), (read_usize(person.addr()) as i32) as i32 as u32) as i32) as i16 as i32;
    if w > random(1000) + 500 {
        n = 8;
    }
    if b(player_sheet::NATURAL_FITNESS) < random(12) {
        n += 3;
    }
    if b(player_sheet::STAMINA) < random(n) + 8 && b(player_sheet::GOALKEEPER) < 20 {
        f += 2;
    }
    let tactic = read_usize(G_TACTICS);
    let slot = exe::tactics_find_selection_slot(tactic, club, person, 0);
    if (slot as i8) > -1 && (slot as i8) < 11 {
        let formation = exe::tactics_get_club_tactic(tactic, club, 0);
        let home = exe::formation_get_slot_position(formation, (club as u32 & !0xff) | slot as u32, 0); // the argument with the slot byte
        let x = exe::match_man_score_player_for_selection(person, home as u32, 0x800, 0, -1, 0);
        if x < random(40) + 150 {
            f += 4;
        }
    }
    let mut adjust = 0i32;
    if m(2, 0x16) > read_f32(rdata::F32_180) as f64 {
        let a = ftol(m(2, 0xd)) as i8 as i32;
        if a > 10 {
            adjust = 70 - a;
        }
        let x = (m(2, 5) * read_f32(rdata::F32_NEG_50) as f64) as f32; // fstp dword;
        adjust = adjust.wrapping_add(ftol(x as f64 / m(2, 1)));
    }
    if b(player_sheet::PASSING) < random(-50).wrapping_add(adjust) {
        f += 0x400;
    }
    if b(player_sheet::POSITIONING) < random(-50) && b(player_sheet::TACKLING) < random(-50) {
        let v = m(2, 0xe);
        let vf = v as f32; // fst dword
        if v > read_f64(rdata::F64_0) {
            let r = random(10);
            if (ftol(vf as f64) as i8 as i32) < r {
                f += 0x800;
            }
        }
    }
    let bd = read_usize(G_INJURY);
    if bd != 0 {
        let w = (exe::injury_get_fatigue(bd, (read_usize(person.addr()) as i32) as i32 as u32) as i32) as i16 as i32;
        if w > random(500) + 750 {
            f += 8;
        }
    }
    if b(player_sheet::JUMPING) < random(15) {
        f += 0x1000;
    }
    if b(player_sheet::GOALKEEPER) < 20 { // the outfield players
        if b(player_sheet::TECHNIQUE) < random(10) {
            f += 0x2000;
        }
        if b(player_sheet::WORK_RATE) < random(12) {
            f += 0x4000;
        }
    }
    if b(player_sheet::ANTICIPATION) < random(-50) {
        f += 0x8000;
    }
    if b(player_sheet::GOALKEEPER) < 20 && b(player_sheet::DIRTINESS) + b(player_sheet::AGGRESSION) > random(20) + 25 {
        f += 0x10000;
    }
    if b(player_sheet::CONSISTENCY) < 12 - random(10) {
        f += 0x20000;
    }
    if b(player_sheet::DEFENDER) < 15 && computed_player_attribute(person, 0xb) > random(4) + 14 {
        let v = m(2, 0xf);
        let vf = v as f32; // fst dword
        if v > read_f64(rdata::F64_0) && computed_player_attribute(person, 0xb) as f64 * read_f64(rdata::F64_0_28) > vf as f64 {
            f += 0x40000;
        }
    }
    if b(player_sheet::FLAIR) > random(5) + 13 {
        f += 0x80000;
    }
    if m(2, 0x16) > read_f32(rdata::F32_180) as f64 {
        let a = computed_player_attribute(person, 0xc);
        let t = (m(2, 0x10) + a as f64 - read_f32(rdata::F32_10) as f64) as f32; // fstp dword;
        if (random(20) + 20) as f64 > t as f64 {
            let x = m(6, 2); // fstp qword
            if m(6, 1) * read_f64(rdata::F64_0_35) > x {
                f += 0x100000;
            }
        }
    }
    if !(m(2, 0x15) >= read_f64(rdata::F64_3)) && m(2, 0x10) > read_f64(rdata::F64_50) {
        f += 0x200000;
    }
    if computed_player_attribute(person, 0x14) < 7 || computed_player_attribute(person, 0x14) < read_i16_as_i32(j().addr() + 5) / 15 {
        f += 0x400000;
    }
    f
}

/// Side-by-side comparison of the original and the copy, with the random draw state; on divergence, re-runs once from
/// the same state and restores the first run's state.
///
/// `off_match_score` (via `exe::injury_get_player_injury`) draws a random number only on the player's first query and caches it: with that cache cold,
/// the original draws an extra number and the copy, which runs afterwards, does not, so the following draws come out
/// different. So, on divergence, it redoes the comparison once from the same state (now warm, the original without
/// counting) and restores the random draw state of the first run, which is the one the game continues with. Returns
/// both results, whether they are equal, and a diagnostic.
pub(crate) unsafe fn compare_with_rng_retry(o: impl Fn() -> u32, n: impl Fn() -> u32) -> (u32, u32, bool, String) {
    let before = crate::comparison::MemorySnapshot::read(&crate::rng::STATE_REGIONS);
    let (r, x, igual, _, _) = crate::comparison::side_by_side_light(&crate::rng::STATE_REGIONS, || o(),
        || crate::rng::without_counting(|| n()));
    if igual && r == x {
        return (r, x, true, String::new());
    }
    let after = crate::comparison::MemorySnapshot::read(&crate::rng::STATE_REGIONS);
    before.write_back();
    let (r2, x2, igual2, mo, mr) = crate::comparison::side_by_side_light(&crate::rng::STATE_REGIONS, || crate::rng::without_counting(|| o()),
        || crate::rng::without_counting(|| n()));
    after.write_back();
    (r, x, igual2 && r2 == x2, format!("1a {:x} x {:x}; 2a {:x} x {:x} {:x?} x {:x?}", r, x, r2, x2, mo, mr))
}

/// The B team linked to `clube` (club_get_linked_b_team `exe::club_get_linked_b_team` at the game's address, with `ativo` = 1): the
/// partner's record or 0; `eh_a` gets 1 (the club is the A team) or 0 (the club is the B team) when there is a partner.
///
/// When refused, `exe::club_get_linked_b_team` clears the club's mark +0x244: in the comparison the original routine comes first and the
/// copy finds the mark already cleared (also 0).
pub(crate) unsafe fn database_linked_b_team(club: usize, eh_a: *mut u32) -> usize {
    exe::club_get_linked_b_team(club, eh_a, 1)
}

/// `database_count_club_physios(club)`: how many of the 3 physios (`club::PHYSIOS`) of the club and of its linked B
/// team (`database_linked_b_team`) are valid people (not null, id +0 < [`G_STAFF_COUNT`], signed). Only `al`.
///
/// Null club: the error box `Database.cpp 14612` and 0. Used in the person screens (staff_screens, 0x8740c8 and
/// 0x87412b).
/// Original: `database_count_club_physios` (0x53c9b0, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_count_club_physios(club: usize) -> u8 {
    if club == 0 {
        database_error_box(0x3914);
        return 0;
    }
    let validos = |c: Club| {
        (0..3).filter(|k| {
            let p = read_usize(c.addr() + club::PHYSIOS + 4 * k);
            p != 0 && *(p as *const i32) < read_i32(G_STAFF_COUNT)
        }).count() as u8
    };
    let b = database_linked_b_team(club, core::ptr::null_mut());
    validos(Club(club)) + if b != 0 { validos(Club(b)) } else { 0 } // those of the club and of the B team (dbt)
}

/// `club_is_b_team(club)`: 1 if the club has a partner (`database_linked_b_team` with `active`) and is its B team
/// (`is_a` = 0), otherwise 0 (the whole eax).
///
/// The local `is_a` is only read when there is a partner, and then `database_linked_b_team` has written it. Null club:
/// the error box `Database.cpp 19564` and 0. Used in the person screen (staff_screens, 0x87272d).
/// Original: `club_is_b_team` (0x5448c0, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn club_is_b_team(club: usize) -> u32 {
    if club == 0 {
        database_error_box(0x4c6c);
        return 0;
    }
    let mut eh_a = 0u32;
    (database_linked_b_team(club, &mut eh_a) != 0 && eh_a == 0) as u32 // is the B (dbt)
}

/// `club_collect_non_playing_staff(club, out, max)`: puts into `out` the people outside the club's squad and then those
/// of the linked B team (`database_linked_b_team` with `active`), in job order: the 6 from +0xbf (manager, assistant,
/// ...) and the 15 from +0x19f (coaches, scouts, physios), the non-null ones, up to `max` (signed byte); returns how
/// many in `al`.
///
/// Null club: the error box `Database.cpp 19785` and 0. Used in the info tab of the club screen (club_screen_draw_info_tab
/// 0x460590, 0x4616fa).
/// Original: `club_collect_non_playing_staff` (0x544c70, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn club_collect_non_playing_staff(club: usize, out: *mut usize, max: u32) -> u8 {
    if club == 0 {
        database_error_box(0x4d49);
        return 0;
    }
    let max = max as i8;
    let mut n = 0i8;
    let b = database_linked_b_team(club, core::ptr::null_mut());
    for c in [club, b] {
        if c == 0 {
            continue;
        }
        for d in (0..6).map(|k| 0xbf + 4 * k).chain((0..15).map(|k| 0x19f + 4 * k)) {
            let p = read_usize(c + d);
            if p != 0 && n < max {
                *out.add(n as usize) = p; // (dbt)
                n += 1;
            }
        }
    }
    n as u8
}

/// `staff_is_player_attribute_visible(viewer, person, attribute)`: 1 if the viewer (`who_ve`) sees the person's
/// attribute (signed byte); in `al`.
///
/// Visible without any check: `who_ve` or `person` null, no fog table ([`G_FOG_OF_WAR`]), fog turned off
/// ([`G_ATTRIBUTE_MASKING_ENABLED`] = 0), no record for the viewer (fog_of_war `exe::fog_of_war_get_manager_map`,
/// thiscall on the table) or knowledge (`exe::fog_of_war_map_get_knowledge_level`, thiscall on the record) 3. Knowledge
/// 1 or 2: attributes 1, 0x11, 0x15, 0x1a and 0x1b always; the others by the remainder of the person's id by 4 (`m`):
/// the shifted attribute (0, 1, 2 or 3 depending on `m`) divisible by 4 (knowledge 1) or by 2 (knowledge 2), or the
/// next one (m = 0) / the same one (m ≠ 0) divisible by 3. Other knowledge: 0. Only `al`.
///
/// `exe::fog_of_war_map_get_knowledge_level` stores the last club found in [0xae1080] (the same value in both). Used in
/// the search and filter screens (search_screens, SearchFilters 0x807450), the person screen and the club screen.
/// Original: `staff_is_player_attribute_visible` (0x543280, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn staff_is_player_attribute_visible(who_ve: usize, person: usize, attribute: u32) -> u8 {
    let table = read_usize(G_FOG_OF_WAR);
    if who_ve == 0 || person == 0 || table == 0 || read_u8(G_ATTRIBUTE_MASKING_ENABLED) == 0 {
        return 1;
    }
    let f = exe::fog_of_war_get_manager_map(table, who_ve);
    if f == 0 {
        return 1;
    }
    let k = exe::fog_of_war_map_get_knowledge_level(f, person);
    if k == 3 {
        return 1;
    }
    if k != 1 && k != 2 {
        return 0;
    }
    let x = attribute as u8 as i8;
    if matches!(x, 1 | 0x11 | 0x15 | 0x1a | 0x1b) {
        return 1;
    }
    let x = x as i32;
    let divisor = if k == 2 { 2 } else { 4 }; // (dbt)
    let (a, b) = match read_i32(person) % 4 {
        0 => (x, x + 1),
        1 => (x + 1, x + 1),
        2 => (x + 2, x + 2),
        _ => (x + 3, x + 3),
    };
    (a % divisor == 0 || b % 3 == 0) as u8
}

/// `staff_get_player_attribute_for_viewer(viewer, person, attribute)`: the attribute (1 to 0x1f, signed byte) of the
/// person's player record (`player()`) as the viewer (`who_ve`) sees it.
///
/// With the fog on ([`G_ATTRIBUTE_MASKING_ENABLED`]), a viewer who has a record (`exe::fog_of_war_get_manager_map` on
/// [`G_FOG_OF_WAR`]) and does not see the attribute (`exe::staff_is_player_attribute_visible`, through the game's
/// address) gets 0xf9 (-7, "unknown"); otherwise the value of staff_compute_player_attribute
/// (`exe::staff_compute_player_attribute`). Only `al`. Null person or attribute out of range: the error box
/// `Database.cpp 18638` and 0xff. Used in the player comparison and the person profile (staff_screens 0x877470, 0x879ac0, 0x87a754).
/// Original: `staff_get_player_attribute_for_viewer` (0x543440, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn staff_get_player_attribute_for_viewer(who_ve: usize, person: usize, attribute: u32) -> u8 {
    let person = Staff(person);
    let x = attribute as u8 as i8;
    if person.is_null() || !(1..=0x1f).contains(&x) {
        database_error_box(0x48ce);
        return 0xff;
    }
    let player = person.player();
    if read_u8(G_ATTRIBUTE_MASKING_ENABLED) != 0 {
        if exe::fog_of_war_get_manager_map(read_usize(G_FOG_OF_WAR), who_ve) != 0 && exe::staff_is_player_attribute_visible(who_ve, person, attribute) == 0 {
            return 0xf9; // desconhecido (dbt)
        }
    }
    (exe::staff_compute_player_attribute(person, player, attribute) as u32) as u8
}

/// The names of the 12 manager attributes (abbreviated, full) of `database_get_non_player_attribute_name`, through the addresses of the texts in the
/// exe. The abbreviated 8th (man management) is a format with the text of [0xad9c64].
pub(crate) const STAFF_ATTRIBUTE_NAMES: [(usize, usize); 12] = [
    (0x9b7c90, 0x9b7c80), // Ada / Adaptability
    (0x9b7c7c, 0x9b7c64), // CGk / Coaching Goalkeepers
    (0x9b7c60, 0x9b7c44), // Coa / Coaching Outfield Players
    (0x9b7a68, 0x9b7a58), // Det / Determination
    (0x9b7c40, 0x9b7c28), // Jud / Judging Player Ability
    (0x9b7c24, 0x9b7c08), // JPt / Judging Player Potential
    (0x9b7c04, 0x9b7bf0), // Dis / Level of Discipline
    (0x9b7bcc, 0x9b7bbc), // Man<%s - COMMENT - man management> / Man Management
    (0x9b7bb8, 0x9b7bac), // Mot / Motivating
    (0x9b7ba8, 0x9b7b98), // Phy / Physiotherapy
    (0x9b7b94, 0x9b7b80), // Tct / Tactical Knowledge
    (0x9b7b7c, 0x9b7b64), // Yng / Working With Youngsters
];

/// `database_get_non_player_attribute_name(attribute, text, size, abbreviated)`: writes into `text` the name of the
/// manager attribute (1 to 12, signed byte), abbreviated or full, from the translated Langlib text
/// (`FN_LANGLIB_SPRINTF`, through the game's address); returns 1.
///
/// Attribute out of range, null text or size (signed short) below 100: the error box `Database.cpp 18872` and 0. Used in the
/// search screens (search_screens) and the person profile (staff_screens 0x87ad97).
/// Original: `database_get_non_player_attribute_name` (0x543b10, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_get_non_player_attribute_name(attribute: u32, text: usize, size: u32, abbreviated: u32) -> u32 {
    let x = attribute as u8 as i8;
    if !(1..=12).contains(&x) || text == 0 || (size as u16 as i16) < 100 {
        database_error_box(0x49b8);
        return 0;
    }
    let format: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_LANGLIB_SPRINTF);
    write_u8(text, 0);
    let (curto, longo) = STAFF_ATTRIBUTE_NAMES[x as usize - 1];
    if abbreviated == 0 {
        format(text, longo);
    } else if x == 8 {
        format(text, curto, 0xad9c64usize);
    } else {
        format(text, curto); // (dbt)
    }
    1
}

/// `database_compare_staff_by_surname(a, b)`: qsort comparison of person pointers by the style-4 name ("surname, first
/// name", `exe::database_format_staff_name` into 0x7d0 bytes) through the text comparison `exe::utils_string_compare`
/// (case-insensitive, `compare_text_nocase`).
///
/// A null person counts as the empty text (the original zeroes the first byte of both locals beforehand). Used in the
/// contract offer screen (contract_screens 0x4de5d0).
/// Original: `database_compare_staff_by_surname` (0x53ff60, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_compare_staff_by_surname(a: usize, b: usize) -> i32 {
    let mut na = [0u8; 0x7d0];
    let mut nb = [0u8; 0x7d0];
    let (pa, pb) = (read_usize(a), read_usize(b));
    if pa != 0 {
        exe::database_format_staff_name(pa, na.as_mut_ptr() as usize, 0x7d0, 4); // "sobrenome, nome" (dbt)
    }
    if pb != 0 {
        exe::database_format_staff_name(pb, nb.as_mut_ptr() as usize, 0x7d0, 4);
    }
    compare_text_nocase(na.as_ptr(), nb.as_ptr())
}

/// `database_compare_clubs_by_reputation(a, b)`: qsort comparison of club pointers by reputation (`reputation()`,
/// signed short; null club = 0), highest first: `a`'s lower: 1; higher: -1; equal: 0.
///
/// (0x540020, already in Rust, is the same order over ids.) Used in the club's teams menu (0x482070) and the Arrange
/// Friendlies tabs (find_screens 0x5a1480, 0x5a1e10, 0x5a2250).
/// Original: `database_compare_clubs_by_reputation` (0x53ffe0, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_compare_clubs_by_reputation(a: usize, b: usize) -> i32 {
    let injury_word_0c = |p: usize| {
        let c = Club(read_usize(p));
        if c.is_null() { 0 } else { c.reputation() }
    };
    let (ra, rb) = (injury_word_0c(a), injury_word_0c(b));
    if ra < rb {
        1 // the one with lower reputation afterwards (dbt)
    } else if ra > rb {
        -1
    } else {
        0
    }
}

/// `database_club_nation_is_eec(club)`: 1 if the club's nation (`nation()`) is not null and is in the EEC
/// (`group_membership()` = `nation_group::EEC`), otherwise 0 (the whole eax).
///
/// The club is not checked (the original reads its `nation()`). Used in the info tab of the club screen (club_screens
/// 0x462070, the foreigners).
/// Original: `database_club_nation_is_eec` (0x53d7d0, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_club_nation_is_eec(club: usize) -> u32 {
    let club = Club(club);
    let nation = club.nation();
    (!nation.is_null() && nation.group_membership() == nation_group::EEC) as u32 // in the EEC (dbt)
}

/// `get_regions_sorted_by_name(language)`: fills the global array of the 14 regions (`G_REGIONS_SORTED_BY_NAME`) with
/// 1..14, stores `language` (byte) in [`G_REGION_NAME_FORM`] and sorts it with the CRT qsort (`exe::crt_qsort`) using
/// the comparison `compare_region_names` (through the game's address); returns the array.
///
/// Used in the search screens (search_screens 0x80970c, 0x814b7e, 0x815d5e: the region filter).
/// Original: `get_regions_sorted_by_name` (0x545dc0, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn get_regions_sorted_by_name(language: u32) -> usize {
    for k in 0..14u8 {
        write_u8(G_REGIONS_SORTED_BY_NAME + k as usize, k + 1);
    }
    write_u8(G_REGION_NAME_FORM, language as u8);
    exe::crt_qsort(G_REGIONS_SORTED_BY_NAME, 14, 1, 0x545e00); // (dbt)
    G_REGIONS_SORTED_BY_NAME
}

/// `compare_region_names(a, b)`: qsort comparison of region bytes by name (`exe::get_region_name`, from index.cpp, into
/// 0xc8 bytes, in the language of [`G_REGION_NAME_FORM`]) through the text comparison `exe::utils_string_compare`
/// (case-insensitive, `compare_text_nocase`); null `a`: 1; null `b`: -1.
///
/// `exe::get_region_name` zeroes the first byte of the text before anything else (the locals are never read unset).
/// Called by `get_regions_sorted_by_name`.
/// Original: `compare_region_names` (0x545e00, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn compare_region_names(a: usize, b: usize) -> i32 {
    if a == 0 {
        return 1;
    }
    if b == 0 {
        return -1;
    }
    let language = read_u8(G_REGION_NAME_FORM) as u32;
    let mut na = [0u8; 0xc8];
    let mut nb = [0u8; 0xc8];
    exe::get_region_name(read_u8(a) as u32, na.as_mut_ptr() as usize, 0xc8, language);
    exe::get_region_name(read_u8(b) as u32, nb.as_mut_ptr() as usize, 0xc8, language);
    compare_text_nocase(na.as_ptr(), nb.as_ptr()) // (dbt)
}

/// `staff_get_opinion_link_staff(person, target)`: the person at the other end of the person's opinion link, or 0.
///
/// In the person's record ([`G_STAFF_STATE_TABLE`] + id × `staff_state::SIZE`; null person or id >= [`G_STAFF_COUNT`]:
/// 0), with a link (`staff_state::OPINION_LINK_STAFF_ID` ≠ -1): if the target is `staff_state::OPINION_LINK_FLAG`, the
/// person of index `OPINION_LINK_STAFF_ID` ([`G_STAFF_TABLE`] + 110 × index); otherwise, if the target is
/// `OPINION_LINK_FLAG` + 0x14, the one of index `OPINION_LINK_STAFF_ID` + 0x14; otherwise 0. Used in the transfers tab
/// of the person profile (staff_screens 0x87dd80).
/// Original: `staff_get_opinion_link_staff` (0x549dd0, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn staff_get_opinion_link_staff(person: usize, target: u32) -> usize {
    if person == 0 {
        return 0;
    }
    let id = read_i32(person);
    if id >= read_i32(G_STAFF_COUNT) {
        return 0;
    }
    let reg = read_usize(G_STAFF_STATE_TABLE).wrapping_add((id as usize).wrapping_mul(staff_state::SIZE));
    let read = |d: usize| read_u32(reg + d);
    let persons = read_usize(G_STAFF_TABLE);
    if read(staff_state::OPINION_LINK_STAFF_ID) == u32::MAX {
        return 0;
    }
    let index = if read(staff_state::OPINION_LINK_FLAG) == target {
        read(staff_state::OPINION_LINK_STAFF_ID)
    } else if read(staff_state::OPINION_LINK_FLAG + 0x14) == target {
        read(staff_state::OPINION_LINK_STAFF_ID + 0x14) // (dbt)
    } else {
        return 0;
    };
    persons.wrapping_add((index as usize).wrapping_mul(110))
}

/// True if the three-dword list at `lista` contains `quem`.
pub(crate) unsafe fn list3_contains(list: usize, who: usize) -> bool {
    (0..3).any(|k| read_usize(list + 4 * k) == who)
}

/// Core of the add-to-preferences routines: if already present do nothing; if in the opposite list remove it from
/// there; else put it in the first free slot, or with `forcar` replace a random slot (rand 3).
pub(crate) unsafe fn database_add_to_preference_list(list: usize, other: usize, who: usize, ja: bool, force: u32) {
    if ja {
        return;
    }
    if let Some(k) = (0..3).find(|&k| read_usize(other + 4 * k) == who) {
        write_usize(other + 4 * k, 0);
        return;
    }
    if let Some(k) = (0..3).find(|&k| read_usize(list + 4 * k) == 0) {
        write_usize(list + 4 * k, who);
        return;
    }
    if force == 0 {
        return;
    }
    let k = random(3);
    if (0..3).contains(&k) {
        write_usize(list + 4 * k as usize, who);
    }
}

/// Regions compared for the preference routines: RNG state plus the 24 bytes of favourite/disliked people at `base` (if
/// non-null).
pub(crate) unsafe fn preference_regions(base: usize) -> Vec<(usize, usize)> {
    let mut reg = crate::rng::STATE_REGIONS.to_vec();
    if base != 0 {
        reg.push((base, 24));
    }
    reg
}

/// puts the person among the three favoured staff of the club (`club::FAV_STAFF1`..+0xa3): already favoured, nothing;
/// disliked (`club::DIS_STAFF1`..+0xaf), stops being; otherwise the first free slot; no free slot and the third
/// argument set, a random slot (3) (`database_add_to_preference_list`)
/// Original: `club_add_favoured_staff` (0x547870, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn club_add_favoured_staff(club: usize, person: usize, force: u32) {
    let club = Club(club);
    if club.is_null() || person == 0 {
        return;
    }
    database_add_to_preference_list(club.addr() + club::FAV_STAFF1, club.addr() + club::DIS_STAFF1, person, list3_contains(club.addr() + club::FAV_STAFF1, person), force) // the club’s favourites
}

/// puts the person among the three disliked staff of the club (`club::DIS_STAFF1`..+0xaf): already disliked, nothing;
/// favoured (`club::FAV_STAFF1`..+0xa3), stops being; otherwise the first free slot; no free slot and the third
/// argument set, a random slot (3) (`database_add_to_preference_list`)
/// Original: `club_add_disliked_staff` (0x547940, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn club_add_disliked_staff(club: usize, person: usize, force: u32) {
    let club = Club(club);
    if club.is_null() || person == 0 {
        return;
    }
    database_add_to_preference_list(club.addr() + club::DIS_STAFF1, club.addr() + club::FAV_STAFF1, person, list3_contains(club.addr() + club::DIS_STAFF1, person), force) // the club’s rejected ones
}

/// puts the other person among the three favoured staff of the person (preferences `staff_preferences()`,
/// `preferences::STAFF_FAVOURITE_STAFF1`..+0x24): already favoured, nothing; disliked
/// (`preferences::STAFF_DISLIKED_STAFF1`..+0x30), stops being; otherwise the first free slot; no free slot and the
/// third argument set, a random slot (3) (`database_add_to_preference_list`)
/// Original: `staff_add_favoured_staff` (0x547a10, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn staff_add_favoured_staff(person: usize, other: usize, force: u32) {
    let person = Staff(person);
    if person.is_null() {
        return;
    }
    let pref = person.staff_preferences();
    if pref == 0 || other == 0 {
        return;
    }
    database_add_to_preference_list(pref + preferences::STAFF_FAVOURITE_STAFF1, pref + preferences::STAFF_DISLIKED_STAFF1, other, list3_contains(pref + preferences::STAFF_FAVOURITE_STAFF1, other), force) // the person’s favorites
}

/// `staff_add_disliked_club(person, club, force)`: puts the club among the person's three disliked clubs (preferences
/// `staff_preferences()`: `preferences::STAFF_DISLIKED_CLUBS1`/+0x14/+0x18).
///
/// The club already dislikes the person (`club::DIS_STAFF1`..+0xaf): nothing; the club is a favoured one
/// (`preferences::STAFF_FAVOURITE_CLUBS1`..+0xc): it stops being one and the routine stops; otherwise the first free
/// slot (without checking whether it is already among the disliked, as in the original); with no free slot, with
/// `force`, a random slot (`random`, 3). Null person, preferences or club: nothing.
///
/// Used in the daily person update (game_daily_staff_update 0x5ce2d0, two calls), `exe::fine_fine_player`,
/// MANAGER_MANAGER (0x69c030) and others.
/// Original: `staff_add_disliked_club` (0x547e70, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn staff_add_disliked_club(person: usize, club: usize, force: u32) {
    let person = Staff(person);
    let club = Club(club);
    if person.is_null() {
        return;
    }
    let pref = person.staff_preferences();
    if pref == 0 || club.is_null() {
        return;
    }
    if (0..3).any(|k| read_usize(club.addr() + club::DIS_STAFF1 + 4 * k) == person.addr()) {
        return;
    }
    if let Some(k) = (0..3).find(|&k| read_usize(pref + preferences::STAFF_FAVOURITE_CLUBS1 + 4 * k) == club.addr()) {
        write_usize(pref + preferences::STAFF_FAVOURITE_CLUBS1 + 4 * k, 0);
        return;
    }
    let list = pref + preferences::STAFF_DISLIKED_CLUBS1; // the rejected clubs
    if let Some(k) = (0..3).find(|&k| read_usize(list + 4 * k) == 0) {
        write_usize(list + 4 * k, club.addr());
        return;
    }
    if force == 0 {
        return;
    }
    let k = random(3);
    if (0..3).contains(&k) {
        write_usize(list + 4 * k as usize, club.addr());
    }
}

/// `staff_fade_staff_relationships(person)`: each of the three favoured people (preferences
/// `preferences::STAFF_FAVOURITE_STAFF1`..+0x24) present leaves when a draw (`random`) of (the person's `loyalty()`,
/// signed) + 15 gives 0; each of the three disliked ones (`preferences::STAFF_DISLIKED_STAFF1`..+0x30), with a draw of
/// 35 − (`temperament()`).
///
/// One draw per occupied slot, in order. Null person or preferences (`staff_preferences()`): nothing. Used in the daily
/// person update (game_daily_staff_update 0x5ce2d0).
/// Original: `staff_fade_staff_relationships` (0x547f90, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn staff_fade_staff_relationships(person: usize) {
    let person = Staff(person);
    if person.is_null() || person.staff_preferences() == 0 {
        return;
    }
    let pref = person.staff_preferences();
    for k in 0..3 {
        let v = pref + preferences::STAFF_FAVOURITE_STAFF1 + 4 * k;
        if read_usize(v) != 0 && random(person.loyalty() as i32 + 15) == 0 { // the favorites
            write_usize(v, 0);
        }
    }
    for k in 0..3 {
        let v = pref + preferences::STAFF_DISLIKED_STAFF1 + 4 * k;
        if read_usize(v) != 0 && random(35 - person.temperament() as i32) == 0 { // the rejected ones
            write_usize(v, 0);
        }
    }
}

/// `staff_get_disliked_staff(person, out, n)`: zeroes the byte `*n` (always, before checking the person) and copies to
/// `out` the disliked people present (preferences `staff_preferences()`,
/// `preferences::STAFF_DISLIKED_STAFF1`/+0x2c/+0x30), in order, counting in `*n`.
///
/// Null person, preferences or output: only the zero. Returns `n` (the original's eax); callers read only the byte.
/// Used in the daily person update (0x5ce2d0, two calls), MANAGER_MANAGER (0x693850), the media and the person screens.
/// Original: `staff_get_disliked_staff` (0x5480f0, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn staff_get_disliked_staff(person: usize, out: usize, n: usize) -> usize {
    let person = Staff(person);
    let count = n as *mut i8;
    *count = 0;
    if person.is_null() || person.staff_preferences() == 0 || out == 0 {
        return n;
    }
    let pref = person.staff_preferences();
    for k in 0..3 {
        let p = read_usize(pref + preferences::STAFF_DISLIKED_STAFF1 + 4 * k); // the rejected ones
        if p != 0 {
            *((out as isize + 4 * *count as isize) as *mut usize) = p;
            *count = (*count).wrapping_add(1);
        }
    }
    n
}

/// `staff_get_natural_position_mask(person)`: the mask of the positions where the player (person `player()`) is natural
/// (20).
///
/// No person or player: 0; goalkeeper (`player_sheet::GOALKEEPER`) 20: 1. Otherwise, by the player's signed bytes:
/// `player_sheet::LEFT_SIDE` (0x80; 0x180 with `player_sheet::CENTRAL` > 10), `player_sheet::RIGHT_SIDE` (0x800; plus
/// 0x400 with `CENTRAL` > 10), `CENTRAL` (0x700), +0x10 (2), +0x11 (4), +0x12 (0x18), +0x13 (0x38), +0x14 (0x30),
/// `player_sheet::ATTACKER` (0x40; plus 0x700 if none of +0x10..+0x14 is 20). With none: the first position from +0x10
/// to +0x14 at 15 or more gives 2, 4, 0x18, 0x38 or 0x30; `ATTACKER` at 15 or more gives 0x740 (0x40 if any of
/// +0x10..+0x14 is 20, which cannot happen there); otherwise 0x10.
///
/// The original stores three bytes in a local (written before being read) and one in the argument itself; the copy does
/// not. TapeCall at 37 points: the favoured team mate pick (`staff_pick_favoured_team_mate`, in the daily person
/// update), the match engine (`prepare_match`), the media
/// (`warn_squad_of_position_rival`/`process_transfer_squad_reactions`, `exe::media_create_player_media_story`), awards
/// (0x768cf0) and the person screens.
/// Original: `staff_get_natural_position_mask` (0x5481a0, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn staff_get_natural_position_mask(person: usize) -> u32 {
    let person = Staff(person);
    if person.is_null() {
        return 0;
    }
    let j = person.player();
    if j.is_null() {
        return 0;
    }
    let b = |k: usize| read_i8(j.addr() + k);
    if b(player_sheet::GOALKEEPER) == 20 {
        return 1;
    }
    let mut m = 0u32;
    if b(player_sheet::LEFT_SIDE) == 20 {
        m = if b(player_sheet::CENTRAL) > 10 { 0x180 } else { 0x80 };
    }
    if b(player_sheet::RIGHT_SIDE) == 20 {
        m |= if b(player_sheet::CENTRAL) > 10 { 0xc00 } else { 0x800 };
    }
    if b(player_sheet::CENTRAL) == 20 {
        m |= 0x700;
    }
    for (k, bit) in [(0x10, 2), (0x11, 4), (0x12, 0x18), (0x13, 0x38), (0x14, 0x30)] {
        if b(k) == 20 {
            m |= bit; // the full-back, the centre-back...
        }
    }
    let algum_20 = (0x10..=0x14).any(|k| b(k) == 20);
    if b(player_sheet::ATTACKER) == 20 {
        m |= 0x40;
        if !algum_20 {
            m |= 0x700;
        }
    }
    if m != 0 {
        return m;
    }
    for (k, r) in [(0x10, 2), (0x11, 4), (0x12, 0x18), (0x13, 0x38), (0x14, 0x30)] {
        if b(k) >= 15 {
            return r;
        }
    }
    if b(player_sheet::ATTACKER) >= 15 {
        return if algum_20 { 0x40 } else { 0x740 };
    }
    0x10
}

/// `club_count_squad_with_position_mask(club, mask)`: how many of the 50 in the squad (`squad()`) with a player record
/// (`player()`) have a natural position mask (`exe::staff_get_natural_position_mask`, through the game's address) equal
/// to `mask`.
///
/// Only `al` (the three callers, `warn_squad_of_position_rival` and `process_transfer_squad_reactions`, read the byte).
/// Used in the media.
/// Original: `club_count_squad_with_position_mask` (0x548150, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn club_count_squad_with_position_mask(club: usize, mask: u32) -> u8 {
    let club = Club(club);
    let mut n = 0u8;
    for k in 0..50 {
        let p = Staff(club.squad(k));
        if !p.is_null() && !p.player().is_null() && exe::staff_get_natural_position_mask(p) == mask { // the equal ones
            n = n.wrapping_add(1);
        }
    }
    n
}

/// `staff_pick_favoured_team_mate(person, club)`: the squad mate the person picks as favoured, or 0; the one with the
/// highest score.
///
/// Needs the person, the club and [`G_PLAYER_STATS`]; id % 6 = r: `loyalty()` ≥ r + 6, `ambition()` ≤ 15 − r and age
/// (`FN_DATE_DAYS_SINCE` on `G_CURRENT_DATE` with `date_joined_club()`/`date_joined_club_leap_year()`) ≥ id % 28 + 14.
///
/// Each of the 50 (`squad()`) with a player record, id below [`G_STAFF_COUNT`], not the person herself, (summed ids) %
/// 3 ≠ 0, not disliked by the person (`preferences::STAFF_DISLIKED_STAFF1`..+0x30), with `pressure()` ≥ 11 or a mask
/// (`exe::staff_get_natural_position_mask`) different from the person's, with a contract
/// (`exe::contract_manager_get_contract_for_club` on [`G_CONTRACT_MANAGER`]), reputation (the player's
/// `current_reputation()`) above 4250 and above (the club's `reputation()`) − 750, outside
/// `exe::transfer_manager_get_future_transfer` ([`G_TRANSFER_MANAGER`], 0) and with the player's +5 above 100 gets a
/// score: the reputation; +500/+250 if the average `exe::playerstats_get_stat`(6, 17, 6.5), rounded to float, beats the
/// ratio of [`G_PLAYER_STATS`] (`player_stats_fields::RATING_SUM`/`player_stats_fields::RATED_COUNT`, or 6.8
/// `rdata::F64_6_8`) + 0.2/+0.1 (`rdata::F64_0_2`/`rdata::F64_0_1`), when `exe::playerstats_get_stat`(6, 1, 6.5) is
/// above 5 (`rdata::F32_5`); +1250 if already favoured (`preferences::STAFF_FAVOURITE_STAFF1`); +75/+50 by the player's
/// `consistency()` (20 / above 15); +250/−100 by `professionalism()` (above 15 / below 6); + (summed ids) % 500;
/// +750/+300/+150 by the contract level (`squad_status()` >> 4 = 1/2/3); a compatriot (`nation()`) of a person from
/// outside the club's country (the club's `nation()`): +1750 with contract `grievances()` & 0x20020, otherwise +250
/// (age below 350 and `age()` below 24) or +125.
///
/// The one with the highest score is kept (strictly above −10000 and above the previous one). Calls go through the
/// game's address. All locals are written before being read (the original uses the argument itself as a cursor). Used
/// in the daily person update (game_daily_staff_update 0x5ce2d0) and the person screen (0x87dd80).
/// Original: `staff_pick_favoured_team_mate` (0x548da0, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn staff_pick_favoured_team_mate(person: usize, club: usize) -> usize {
    let person = Staff(person);
    let club = Club(club);
    if person.is_null() || club.is_null() || read_usize(G_PLAYER_STATS) == 0 {
        return 0;
    }
    let age: unsafe extern "thiscall" fn(usize, usize, usize) -> i32 = core::mem::transmute(FN_DATE_DAYS_SINCE);
    let id = read_usize(person.addr()) as i32;
    let r6 = id % 6;
    if (person.loyalty() as i32) < r6 + 6 || person.ambition() as i32 > 15 - r6 {
        return 0;
    }
    if age(G_CURRENT_DATE, person.date_joined_club(), person.date_joined_club_leap_year()) < id % 28 + 14 {
        return 0;
    }
    let (mut melhor, mut nota_melhor) = (0usize, -10000i32);
    for k in 0..50 {
        let o = Staff(club.squad(k));
        if o.is_null() || o.player().is_null() {
            continue;
        }
        let oid = read_usize(o.addr()) as i32;
        if oid >= read_usize(G_STAFF_COUNT) as i32 || o == person || oid.wrapping_add(id) % 3 == 0 {
            continue;
        }
        let pref = person.staff_preferences();
        if pref != 0 && (0..3).any(|j| read_usize(pref + preferences::STAFF_DISLIKED_STAFF1 + 4 * j) == o.addr()) {
            continue;
        }
        if o.pressure() < 11 && exe::staff_get_natural_position_mask(o) == exe::staff_get_natural_position_mask(person) {
            continue;
        }
        let contract = Contract(exe::contract_manager_get_contract_for_club(read_usize(G_CONTRACT_MANAGER), o, club));
        if contract.is_null() {
            continue;
        }
        let rep = o.player().current_reputation() as i32;
        if rep <= 0x109a || rep <= club.reputation() as i32 - 0x2ee {
            continue;
        }
        if exe::transfer_manager_get_future_transfer(read_usize(G_TRANSFER_MANAGER), o, 0) != 0 || read_i16(o.player().addr() + 5) <= 100 {
            continue;
        }
        let l0 = exe::playerstats_get_stat(read_usize(G_PLAYER_STATS), o.player(), 6, 0x11, 6.5) as f32 as f64; // fstp dword
        let m1 = exe::playerstats_get_stat(read_usize(G_PLAYER_STATS), o.player(), 6, 1, 6.5);
        let data = o.player();
        let mut rating = data.current_reputation() as i32;
        if m1 > read_f32(rdata::F32_5) as f64 {
            let g = read_usize(G_PLAYER_STATS);
            let ratio = || {
                let d = read_f64(g + player_stats_fields::RATED_COUNT);
                if d == 0.0 || d.is_nan() { read_f64(rdata::F64_6_8) } else { read_f64(g + player_stats_fields::RATING_SUM) / d }
            };
            // fcompp: C0 (below or unordered) adds
            if !(ratio() + read_f64(rdata::F64_0_2) >= l0) {
                rating += 500;
            } else if !(ratio() + read_f64(rdata::F64_0_1) >= l0) {
                rating += 250;
            }
        }
        if pref != 0 && (0..3).any(|j| read_usize(pref + preferences::STAFF_FAVOURITE_STAFF1 + 4 * j) == o.addr()) {
            rating += 1250; // already favorite
        }
        let c = data.consistency();
        if c == 20 {
            rating += 75;
        } else if c > 15 {
            rating += 50;
        }
        let a = o.professionalism();
        if a > 15 {
            rating += 250;
        } else if a < 6 {
            rating -= 100;
        }
        rating += oid.wrapping_add(id) % 500; // o desempate pelos ids
        match contract.squad_status() >> 4 {
            1 => rating += 750,
            2 => rating += 300,
            3 => rating += 150,
            _ => {}
        }
        let nation = person.nation();
        if nation != club.nation() && o.nation() == nation {
            if (contract.grievances() as usize) & 0x20020 != 0 {
                rating += 1750;
            } else if age(G_CURRENT_DATE, person.date_joined_club(), person.date_joined_club_leap_year()) < 350 && (person.age() as i8) < 24 {
                rating += 250;
            } else {
                rating += 125;
            }
        }
        if rating > nota_melhor {
            melhor = o.addr();
            nota_melhor = rating;
        }
    }
    melhor
}

/// Id (+0) of the club's nation (+0x53); None if club or nation is null.
pub(crate) unsafe fn database_club_nation_id(club: Club) -> Option<u32> {
    if club.is_null() {
        return None;
    }
    let nation = club.nation().addr();
    if nation == 0 {
        return None;
    }
    Some(read_u32(nation))
}

/// `club_nation_is_not_argentina(club)`: 1 if the club's nation (`database_club_nation_id`) does not have the id of the
/// Argentina key `KEY_NATION_ARGENTINA`; null club or nation: 0.
///
/// The answer goes in `al` and the rest of eax is that of the id (`setne al` after `mov eax, [eax]`), as in the
/// original. In the career: discipline (0x55e300), the daily manager update (manager_manager 0x6ab800) and the news
/// (0x782f70).
/// Original: `club_nation_is_not_argentina` (0x5487b0, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn club_nation_is_not_argentina(club: usize) -> u32 {
    match database_club_nation_id(Club(club)) {
        None => 0,
        Some(id) => (id & 0xffff_ff00) | (id != read_u32(KEY_NATION_ARGENTINA)) as u32, // a Argentina
    }
}

/// `club_nation_not_argentina_france_croatia(club)`: 1 if the club's nation (`database_club_nation_id`) does not have
/// the id of Argentina `KEY_NATION_ARGENTINA`, France `KEY_NATION_FRANCE` or Croatia `KEY_NATION_CROATIA`; null club or
/// nation: 0.
///
/// In `al`; the rest of eax is that of the id. In the career, through the daily manager update (manager_manager
/// 0x6ab800).
/// Original: `club_nation_not_argentina_france_croatia` (0x5487d0, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn club_nation_not_argentina_france_croatia(club: usize) -> u32 {
    match database_club_nation_id(Club(club)) {
        None => 0,
        Some(id) => {
            let keys = [KEY_NATION_ARGENTINA, KEY_NATION_FRANCE, KEY_NATION_CROATIA]; // Argentina, France, Croatia
            (id & 0xffff_ff00) | (!keys.iter().any(|&k| read_u32(k) == id)) as u32
        }
    }
}

/// 1 if the nation's id matches the id of any of the given KEY_* nations, else 0.
pub(crate) unsafe fn nation_is_one_of(nation: usize, keys: &[usize]) -> u32 {
    let id = read_u32(nation);
    keys.iter().any(|&k| read_u32(k) == id) as u32
}

/// `database_is_melanesian_nation(nation)`: 1 if the nation has the id of one of the keys
/// `KEY_NATION_PAPUA_NEW_GUINEA`, `KEY_NATION_SOLOMON_ISLANDS`, `KEY_NATION_NEW_CALEDONIA`, `KEY_NATION_FIJI`,
/// `KEY_NATION_VANUATU` (the Melanesian ones), otherwise 0.
///
/// Used in the Oceania cups (oceania_club_champ `oceania_club_champ_select_qualified_clubs`, oceania_nations 0x799e30).
/// Original: `database_is_melanesian_nation` (0x53d900, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_is_melanesian_nation(nation: usize) -> u32 {
    nation_is_one_of(nation, &[KEY_NATION_PAPUA_NEW_GUINEA, KEY_NATION_SOLOMON_ISLANDS, KEY_NATION_NEW_CALEDONIA, KEY_NATION_FIJI, KEY_NATION_VANUATU]) // Melanesian
}

/// `database_is_polynesian_nation(nation)`: 1 if the nation has the id of one of the keys `KEY_NATION_TONGA`,
/// `KEY_NATION_AMERICAN_SAMOA`, `KEY_NATION_TAHITI`, `KEY_NATION_COOK_ISLANDS`, `KEY_NATION_WESTERN_SAMOA` (the
/// Polynesian ones), otherwise 0 (the nation is not checked).
///
/// Used in the Oceania cups (oceania_club_champ `oceania_club_champ_select_qualified_clubs`, oceania_nations 0x799e30).
/// Original: `database_is_polynesian_nation` (0x53d940, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_is_polynesian_nation(nation: usize) -> u32 {
    let id = read_u32(nation);
    let keys = [KEY_NATION_TONGA, KEY_NATION_AMERICAN_SAMOA, KEY_NATION_TAHITI, KEY_NATION_COOK_ISLANDS, KEY_NATION_WESTERN_SAMOA]; // Polynesian
    keys.iter().any(|&k| read_u32(k) == id) as u32
}

/// `database_get_coaching_job_name(job, gender)`: the job name (signed byte) in the fixed text
/// `G_COACHING_JOB_NAME_BUFFER`, through the jump table 0x53acc8: 5 and 12 "Manager", 6 and 13 "Assistant Manager", 8
/// and 15 "Coach" (translated by `FN_LANGLIB_SPRINTF`); the others, empty text.
///
/// With `gender` not null and the language (`exe::langlib_get_language`) 4, writes into it 4 (manager, assistant) or 1
/// (coach). Returns `G_COACHING_JOB_NAME_BUFFER`. Used in the regeneration (player_regen 0x7a9650).
/// Original: `database_get_coaching_job_name` (0x53ac40, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_get_coaching_job_name(job: u32, gender: usize) -> usize {
    let (texto, marca) = match (job as i8 as i32).wrapping_sub(5) {
        0 | 7 => (0x9b6440usize, 4u8), // "Manager"
        1 | 8 => (0x9b642c, 4),        // "Assistant Manager"
        3 | 10 => (0x9b6448, 1),       // "Coach"
        _ => {
            write_u8(G_COACHING_JOB_NAME_BUFFER, 0);
            return G_COACHING_JOB_NAME_BUFFER;
        }
    };
    let format: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_LANGLIB_SPRINTF);
    format(G_COACHING_JOB_NAME_BUFFER, texto);
    if gender != 0 && exe::langlib_get_language() == 4 {
        write_u8(gender, marca);
    }
    G_COACHING_JOB_NAME_BUFFER
}

/// `database_format_years_between_dates(end, start, text, size)`: the full years between the dates (+0 day of year, +2
/// year, words): year(end) − year(start), minus 1 if the start day is later (signed); written into `text` with "%d"
/// (0x98806c) as an unsigned word (a negative becomes 65535). Returns 1.
///
/// Null text or size < 5: the error box `Database.cpp 16958` and 0; a null date: the text emptied, the box `16969`
/// (end) or `16977` (start) and 0. Used in the club and competition
/// records screens (0x44aa20, 0x4a5690, 0x4a7f50).
/// Original: `database_format_years_between_dates` (0x540340, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_format_years_between_dates(end: usize, start: usize, text: usize, size: i32) -> u32 {
    if text == 0 || size < 5 {
        database_error_box(0x423e);
        return 0;
    }
    if end == 0 || start == 0 {
        write_u8(text, 0);
        database_error_box(if end == 0 { 0x4249 } else { 0x4251 });
        return 0;
    }
    let mut years = read_i16(end + 2).wrapping_sub(read_i16(start + 2));
    if read_i16(start + 0) > read_i16(end + 0) {
        years = years.wrapping_sub(1); // the birthday has not come yet
    }
    let fmt: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_CRT_SPRINTF);
    fmt(text, 0x98806c, years as u16 as u32);
    1
}

/// Case-insensitive string compare (Utils string compare `exe::utils_string_compare` with (a, b, 1, 0)) used by the Database.cpp sorts.
pub(crate) unsafe fn compare_text_nocase(a: *const u8, b: *const u8) -> i32 {
    exe::utils_string_compare(a, b, 1, 0)
}

/// `database_compare_clubs_by_short_name(a, b)`: qsort comparison of club pointers by short name (`club::SHORT_NAME`)
/// through the text comparison `exe::utils_string_compare` (case-insensitive, `compare_text_nocase`); a null club
/// counts as the empty text.
///
/// The original copies both names to the stack before comparing; the copy compares in place
/// (`exe::utils_string_compare` only reads). Used in the club and search screens, in Setup (0x822260) and in the UEFA
/// seeding (0x906410).
/// Original: `database_compare_clubs_by_short_name` (0x540080, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_compare_clubs_by_short_name(a: usize, b: usize) -> i32 {
    let name = |p: usize| {
        let c = Club(read_usize(p));
        if c.is_null() { b"\0".as_ptr() } else { (c.addr() + club::SHORT_NAME) as *const u8 } // o nome curto
    };
    compare_text_nocase(name(a), name(b))
}

/// `database_compare_staff_by_full_name(a, b)`: qsort comparison of person pointers by the style-1 name ("first name
/// surname", `exe::database_format_staff_name` into 0x7d0 bytes) through the text comparison
/// `exe::utils_string_compare` (case-insensitive, `compare_text_nocase`); a null person counts as the empty text.
///
/// Used in the menu (0x7612c0) and the transfer manager (0x8e55f0).
/// Original: `database_compare_staff_by_full_name` (0x540270, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_compare_staff_by_full_name(a: usize, b: usize) -> i32 {
    let mut na = [0u8; 0x7d0];
    let mut nb = [0u8; 0x7d0];
    let (pa, pb) = (read_usize(a), read_usize(b));
    if pa != 0 {
        exe::database_format_staff_name(pa, na.as_mut_ptr() as usize, 0x7d0, 1); // "nome sobrenome"
    }
    if pb != 0 {
        exe::database_format_staff_name(pb, nb.as_mut_ptr() as usize, 0x7d0, 1);
    }
    compare_text_nocase(na.as_ptr(), nb.as_ptr())
}

/// `database_staff_matches_names(person, first, surname, common, date)`: 1 if the person, who must have a player record
/// (`player()`) or a non-player record (`non_player()`), matches: each non-null name (`staff::FIRST_NAME`,
/// `staff::SECOND_NAME`, `staff::COMMON_NAME`) has the requested id (`names::ID`) and, with `data`, the birth date
/// (`date_of_birth()` day, `date_of_birth_year()` year) is the same (the day and year words compared directly; the
/// original calls `Date::operator==`, `exe::date_operator_3d_3d`); otherwise 0.
///
/// Null person: the error box `Database.cpp 15760` and 0. Used by screens, regeneration and transfers (~137 callers).
/// Original: `database_staff_matches_names` (0x53e990, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_staff_matches_names(person: usize, name: u32, surname: u32, common: u32, data: usize) -> u32 {
    let person = Staff(person);
    if person.is_null() {
        database_error_box(0x3d90);
        return 0;
    }
    if person.player().is_null() && person.non_player().is_null() {
        return 0;
    }
    for (d, id) in [(4, name), (8, surname), (0xc, common)] {
        let n = read_usize(person.addr() + d);
        if n != 0 && read_u32(n + names::ID) != id {
            return 0; // the name does not match
        }
    }
    if data != 0 {
        if person.date_of_birth_year() != read_u16(data + 2) || (person.date_of_birth() as u16) != read_u16(data + 0) {
            return 0; // another date of birth
        }
    }
    1
}

/// Orders two clubs by the f64 coordinate at offset d of their stadium's (+0x69) city (+0x38): -1, 0 or 1; a missing
/// city uses [0x9689a0] for ca and 0 for cb.
pub(crate) unsafe fn order_by_city_coordinate(ca: usize, cb: usize, d: usize) -> i32 {
    let city = |c: Club| {
        let e = c.stadium();
        if e.is_null() { 0 } else { e.city() }
    };
    let (xa, xb) = (city(Club(ca)), city(Club(cb)));
    let x = if xa != 0 { read_f64(xa + d) } else { read_f64(rdata::F64_0) };
    let y = if xb != 0 { read_f64(xb + d) } else { 0.0 };
    if !(x >= y) {
        -1
    } else if x > y {
        1
    } else {
        0
    }
}

/// `database_compare_clubs_by_latitude(a, b)`: qsort comparison of club pointers by the latitude (+0x23, f64) of the
/// city (+0x38) of the stadium (+0x69), lowest first; no city: 0.
///
/// Null club: the error box `Database.cpp 16359` (latitude; longitude `16398`) and 0. Used in the cups drawn by region (eng_auto_cup `select_section_clubs`, cro_a1, fin_prm,
/// ita_ser_a, nor_prm, por_prm, spa_first, swe_cup).
/// Original: `database_compare_clubs_by_latitude` (0x53fd40, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_compare_clubs_by_latitude(a: usize, b: usize) -> i32 {
    let (ca, cb) = (read_usize(a), read_usize(b));
    if ca == 0 || cb == 0 {
        database_error_box(0x3fe7);
        return 0;
    }
    order_by_city_coordinate(ca, cb, 0x23) // a latitude
}

/// the same comparison by longitude (+0x2b, f64)
/// Original: `database_compare_clubs_by_longitude` (0x53fe50, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_compare_clubs_by_longitude(a: usize, b: usize) -> i32 {
    let (ca, cb) = (read_usize(a), read_usize(b));
    if ca == 0 || cb == 0 {
        database_error_box(0x400e);
        return 0;
    }
    order_by_city_coordinate(ca, cb, 0x2b) // a longitude
}

/// Counts how many of the 50 squad members (+0xd7) count for the three squad-strength queries by the /65 limit.
///
/// A member counts when: non-null person with a player record (+0x61) of `posicao`, no serious injury (INJURY `get_player_injury_status`
/// on [0xb63d28] ≠ 2), id (+0) < [0xae2364] (signed) and current ability (+5 of the player, signed short) above
/// `limite`.
///
/// The order of the tests is the original routine's (`get_player_injury_status` is only called for those of the position). 8-bit counter
/// (at most 50).
pub(crate) unsafe fn count_squad_above_ability(club: Club, limit: i32, position: impl Fn(usize) -> bool) -> u8 {
    let rd = |a: usize| read_usize(a);
    let mut n = 0u8;
    for k in 0..50 {
        let p = Staff(rd(club.addr() + club::SQUAD + 4 * k));
        if p.is_null() {
            continue;
        }
        let j = p.player();
        if j.is_null() || !position(j.addr()) || exe::injury_get_player_injury_status(rd(G_INJURY), p) == 2 {
            continue;
        }
        if read_i32(p.addr()) >= read_i32(G_STAFF_COUNT) {
            continue;
        }
        if read_i16(j.addr() + 5) as i32 > limit {
            n += 1;
        }
    }
    n
}

/// Ability threshold from club reputation: reputation/65 + 40, clamped to 40..teto.
pub(crate) unsafe fn squad_ability_threshold(club: Club, ceiling: i32) -> i32 {
    (club.reputation() as i32 / 65 + 40).clamp(40, ceiling)
}

/// The club's average per game of stat byte `campo` (goals per game) in its competition (+0x57).
///
/// The club's stats (COMP_STATS `exe::comp_stats_find_club_entry`, thiscall on +8 of the competition [[0xadadfc] + 4·id]); `None` with no
/// competition, no stats or no games (+4); otherwise byte `campo` / games (unsigned integers).
///
/// `exe::comp_stats_find_club_entry` sorts the competition table on the first call (mark +0x18) and stores the competition in [0xadae10]: in the
/// comparison the original comes first and the copy finds the table already sorted.
pub(crate) unsafe fn club_goals_per_game(club: Club, field: usize) -> Option<i32> {
    let rd = |a: usize| read_usize(a);
    let comp = club.division().addr();
    if comp == 0 {
        return None;
    }
    let c = rd(rd(G_COMP_OBJECT_TABLE).wrapping_add(rd(comp).wrapping_mul(4)));
    if c == 0 || rd(c + 8) == 0 {
        return None;
    }
    let e = exe::comp_stats_find_club_entry(rd(c + 8), club);
    if e == 0 {
        return None;
    }
    let games = read_u8(e + 4) as i32;
    if games == 0 {
        return None;
    }
    Some(read_u8(e + field) as i32 / games)
}

/// `club_has_enough_defenders(club)`: whether the club has enough good defenders. Null club: 0.
///
/// If the club concedes more than 1.35 goals a game (`rdata::F64_1_35`; goals conceded +0x6a of the statistics / games,
/// `club_goals_per_game`): 0. Otherwise 1 when more than 2 defenders (position `player_sheet::DEFENDER` = 20) without
/// serious injury are above the ability limit (reputation/65 + 40, from 40 to 145, `squad_ability_threshold`;
/// `count_squad_above_ability`). Only `al`. Only by the scout (PLAYER_SEARCH::run_scout_day
/// `exe::player_search_run_scout_day`, report on a club).
/// Original: `club_has_enough_defenders` (0x549100, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn club_has_enough_defenders(club: usize) -> u8 {
    if club == 0 {
        return 0;
    }
    if let Some(v) = club_goals_per_game(Club(club), 0x6a) {
        if v as f64 > read_f64(rdata::F64_1_35) {
            return 0; // a defesa toma gols demais
        }
    }
    let limit = squad_ability_threshold(Club(club), 0x91);
    (count_squad_above_ability(Club(club), limit, |j| read_u8(j + player_sheet::DEFENDER) == 20) > 2) as u8 // zagueiros (dbo)
}

/// 1 when more than 2 midfielders (`player_sheet::ATTACKING_MIDFIELDER`, `player_sheet::DEFENSIVE_MIDFIELDER` or
/// `player_sheet::MIDFIELDER` = 20) without serious injury are above the limit (reputation/65 + 40, 40 to 145,
/// `squad_ability_threshold`)
/// Original: `club_has_enough_midfielders` (0x549200, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn club_has_enough_midfielders(club: usize) -> u8 {
    if club == 0 {
        return 0;
    }
    let limit = squad_ability_threshold(Club(club), 0x91);
    let half = |j: usize| read_u8(j + player_sheet::ATTACKING_MIDFIELDER) == 20 || read_u8(j + player_sheet::DEFENSIVE_MIDFIELDER) == 20 || read_u8(j + player_sheet::MIDFIELDER) == 20;
    (count_squad_above_ability(Club(club), limit, half) > 2) as u8 // meias (dbo)
}

/// club scoring fewer than 1.5 goals a game (`rdata::F64_1_5`): 0; otherwise 1 when more than 1 striker
/// (`player_sheet::ATTACKER` = 20) without serious injury is above the limit (reputation/65 + 40, 40 to 150,
/// `squad_ability_threshold`)
/// Original: `club_has_enough_strikers` (0x5492c0, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn club_has_enough_strikers(club: usize) -> u8 {
    if club == 0 {
        return 0;
    }
    if let Some(v) = club_goals_per_game(Club(club), 0x69) {
        if (v as f64) < read_f64(rdata::F64_1_5) {
            return 0; // o ataque faz poucos gols
        }
    }
    let limit = squad_ability_threshold(Club(club), 0x96);
    (count_squad_above_ability(Club(club), limit, |j| read_u8(j + player_sheet::ATTACKER) == 20) > 1) as u8 // atacantes (dbo)
}

/// How many of the 50 in the squad (+0xd7) count: a non-null person with a player (+0x61) of `posicao`, not badly
/// injured (INJURY `get_player_injury_status` on [0xb63d28] ≠ 2), id (+0) < [0xae2364] (signed), current ability (the player's +5, signed
/// short) above `limite`, and the `extra` predicate (the player's attributes).
///
/// Like count_squad_above_ability but also requiring `extra`. In the original's order (`get_player_injury_status` only for those of the
/// position). 8-bit counter (at most 50).
pub(crate) unsafe fn count_squad_above_ability_with(club: Club, limit: i32, position: impl Fn(usize) -> bool, extra: impl Fn(usize) -> bool) -> u8 {
    let rd = |a: usize| read_usize(a);
    let mut n = 0u8;
    for k in 0..50 {
        let p = Staff(rd(club.addr() + club::SQUAD + 4 * k));
        if p.is_null() {
            continue;
        }
        let j = p.player();
        if j.is_null() || !position(j.addr()) || exe::injury_get_player_injury_status(rd(G_INJURY), p) == 2 {
            continue;
        }
        if read_i32(p.addr()) >= read_i32(G_STAFF_COUNT) {
            continue;
        }
        if read_i16(j.addr() + 5) as i32 > limit && extra(j.addr()) {
            n += 1;
        }
    }
    n
}

/// Club reputation (+0x80, signed 16-bit).
pub(crate) unsafe fn club_reputation(club: Club) -> i32 {
    club.reputation() as i32
}

/// `club_has_enough_hard_workers(club)`: null club: 0; otherwise 1 when more than 4 players (any position) without
/// serious injury are above the ability limit reputation/65 + 40 (from 40 to 140) with attribute
/// `player_sheet::WORK_RATE` (signed byte; the same one `club_has_ball_winning_midfielders` uses) above 14.
///
/// Only `al`. Only by the scout (PLAYER_SEARCH::run_scout_day `exe::player_search_run_scout_day`, report on a club).
/// Original: `club_has_enough_hard_workers` (0x5493c0, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn club_has_enough_hard_workers(club: usize) -> u8 {
    if club == 0 {
        return 0;
    }
    let limit = (club_reputation(Club(club)) / 65 + 40).clamp(40, 0x8c);
    let n = count_squad_above_ability_with(Club(club), limit, |_| true, |j| read_i8(j + player_sheet::WORK_RATE) > 14);
    (n > 4) as u8 // esforcados (dbo)
}

/// `club_has_fit_goalkeeper(club)`: 1 as soon as one of the 50 in the squad (`club::SQUAD`) is a person with a player
/// record (`player()`) who is a goalkeeper (`goalkeeper()` = 20), without serious injury
/// (`exe::injury_get_player_injury_status` on [`G_INJURY`] ≠ 2) and with id < [`G_STAFF_COUNT`]; none or null club: 0.
///
/// No ability limit. Only `al`. Only by the scout.
/// Original: `club_has_fit_goalkeeper` (0x549470, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn club_has_fit_goalkeeper(club: usize) -> u8 {
    let club = Club(club);
    if club.is_null() {
        return 0;
    }
    let rd = |a: usize| read_usize(a);
    for k in 0..50 {
        let p = Staff(rd(club.addr() + club::SQUAD + 4 * k));
        if p.is_null() {
            continue;
        }
        let j = p.player();
        if j.is_null() || (j.goalkeeper() as u8) != 20 || exe::injury_get_player_injury_status(rd(G_INJURY), p) == 2 {
            continue;
        }
        if read_i32(p.addr()) < read_i32(G_STAFF_COUNT) {
            return 1; // goalkeeper fit to play (dbo)
        }
    }
    0
}

/// 1 when more than 1 midfielder (`player_sheet::ATTACKING_MIDFIELDER`, `player_sheet::DEFENSIVE_MIDFIELDER` or
/// `player_sheet::MIDFIELDER`) without serious injury is above the limit (reputation/75 + 25, 40 to 135) with
/// attributes `player_sheet::WORK_RATE` and `player_sheet::TACKLING` above reputation/500 + 5 (at most 14)
/// (`count_squad_above_ability_with`)
/// Original: `club_has_ball_winning_midfielders` (0x549850, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn club_has_ball_winning_midfielders(club: usize) -> u8 {
    if club == 0 {
        return 0;
    }
    let rep = club_reputation(Club(club));
    let limit = (rep / 75 + 25).clamp(40, 0x87);
    let a = (rep / 500 + 5).min(14);
    let half = |j: usize| read_u8(j + player_sheet::ATTACKING_MIDFIELDER) == 20 || read_u8(j + player_sheet::DEFENSIVE_MIDFIELDER) == 20 || read_u8(j + player_sheet::MIDFIELDER) == 20;
    let n = count_squad_above_ability_with(Club(club), limit, half, |j| read_i8(j + player_sheet::WORK_RATE) as i32 > a && *((j + player_sheet::TACKLING) as *const i8) as i32 > a);
    (n > 1) as u8 // midfielders who steal the ball (dbo)
}

/// Counts how many of the 50 squad members (+0xd7) are natural at position `posicao` and good enough for the club's
/// reputation.
///
/// A member counts when: person with a player record (+0x61) at `posicao` (byte = 20), no serious injury (INJURY
/// `get_player_injury_status` on [0xb63d28] ≠ 2), id (+0) < [0xae2364] (signed), current ability (+5, signed short) above reputation/75 +
/// 25 (from 40 to 135) and `atributo` (signed byte) above reputation/500 + 5 (at most `teto`). Reputation: the club's
/// +0x80, signed short.
///
/// In the original routine's order. 8-bit counter (at most 50).
pub(crate) unsafe fn count_natural_at_position(club: Club, position: usize, attribute: usize, ceiling: i32) -> u8 {
    let rd = |a: usize| read_usize(a);
    let rep = club.reputation() as i32;
    let limit = (rep / 75 + 25).clamp(40, 0x87);
    let a = (rep / 500 + 5).min(ceiling);
    let mut n = 0u8;
    for k in 0..50 {
        let p = Staff(rd(club.addr() + club::SQUAD + 4 * k));
        if p.is_null() {
            continue;
        }
        let j = p.player();
        if j.is_null() || read_u8(j.addr() + position) != 20 || exe::injury_get_player_injury_status(rd(G_INJURY), p) == 2 {
            continue;
        }
        if read_i32(p.addr()) >= read_i32(G_STAFF_COUNT) {
            continue;
        }
        if read_i16(j.addr() + 5) as i32 > limit && *((j.addr() + attribute) as *const i8) as i32 > a {
            n += 1;
        }
    }
    n
}

/// 1 when at most 1 striker (+0x15 = 20) without serious injury is above the ability limit (reputation/75 + 25, 40 to
/// 135) with attribute +0x2e above reputation/500 + 5 (at most 13)
/// Original: `club_lacks_aerial_strikers` (0x5494d0, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn club_lacks_aerial_strikers(club: usize) -> u8 {
    if club == 0 {
        return 0;
    }
    (count_natural_at_position(Club(club), 0x15, 0x2e, 13) <= 1) as u8 // forwards in the air (dbo)
}

/// the same with defenders (+0x11 = 20) and attribute +0x2e (at most 13)
/// Original: `club_lacks_aerial_defenders` (0x5495b0, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn club_lacks_aerial_defenders(club: usize) -> u8 {
    if club == 0 {
        return 0;
    }
    (count_natural_at_position(Club(club), 0x11, 0x2e, 13) <= 1) as u8 // centre-backs in the air (dbo)
}

/// `club_lacks_fast_defenders(club)`: null club: 0; otherwise 1 when at most 1 defender (position +0x11 = 20) passes
/// the limits (as in the previous checks) with attribute +0x36 (pace) above reputation/500 + 5 (at most 10).
///
/// Only `al`. Only by the scout.
/// Original: `club_lacks_fast_defenders` (0x549690, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn club_lacks_fast_defenders(club: usize) -> u8 {
    if club == 0 {
        return 0;
    }
    (count_natural_at_position(Club(club), 0x11, 0x36, 10) <= 1) as u8 // zagueiros rapidos (dbo)
}

/// How many of the 50 in the squad (+0xd7) are a person with a player (+0x61) of `posicao`, not badly injured (INJURY
/// `get_player_injury_status` on [0xb63d28] ≠ 2), id (+0) < [0xae2364] (signed), current ability (+5, signed short) above reputation/75 +
/// 25 (from 40 to 135), and pass `extra` with the attribute threshold reputation/500 + 5 (at most `teto`).
///
/// Reputation: the club's +0x80, signed short. In the original's order. 8-bit counter (at most 50).
pub(crate) unsafe fn count_squad_by_rep_thresholds(club: Club, ceiling: i32, position: impl Fn(usize) -> bool, extra: impl Fn(usize, i32) -> bool) -> u8 {
    let rd = |a: usize| read_usize(a);
    let rep = club.reputation() as i32;
    let limit = (rep / 75 + 25).clamp(40, 0x87);
    let a = (rep / 500 + 5).min(ceiling);
    let mut n = 0u8;
    for k in 0..50 {
        let p = Staff(rd(club.addr() + club::SQUAD + 4 * k));
        if p.is_null() {
            continue;
        }
        let j = p.player();
        if j.is_null() || !position(j.addr()) || exe::injury_get_player_injury_status(rd(G_INJURY), p) == 2 {
            continue;
        }
        if read_i32(p.addr()) >= read_i32(G_STAFF_COUNT) {
            continue;
        }
        if read_i16(j.addr() + 5) as i32 > limit && extra(j.addr(), a) {
            n += 1;
        }
    }
    n
}

/// 1 when some striker (`player_sheet::ATTACKER` = 20) without serious injury is above the ability limit (reputation/75
/// + 25, 40 to 135) with attribute `player_sheet::PLAYER_PACE` above reputation/500 + 5 (at most 17)
/// (`count_squad_by_rep_thresholds`)
/// Original: `club_has_fast_striker` (0x549770, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn club_has_fast_striker(club: usize) -> u8 {
    if club == 0 {
        return 0;
    }
    let n = count_squad_by_rep_thresholds(Club(club), 17, |j| read_u8(j + player_sheet::ATTACKER) == 20, |j, a| read_i8(j + player_sheet::PLAYER_PACE) as i32 > a);
    (n > 0) as u8 // atacante rapido (dbo)
}

/// `club_has_two_creative_midfielders(club)`: null club: 0; otherwise 1 when more than 1 midfielder (position
/// `player_sheet::ATTACKING_MIDFIELDER`, `player_sheet::DEFENSIVE_MIDFIELDER` or `player_sheet::MIDFIELDER` = 20)
/// without serious injury passes the limits (`count_squad_by_rep_thresholds`) with attributes `player_sheet::VISION`
/// and `player_sheet::PASSING` (signed bytes) above reputation/500 + 5 (at most 14).
///
/// Only `al`. Only by the scout.
/// Original: `club_has_two_creative_midfielders` (0x549940, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn club_has_two_creative_midfielders(club: usize) -> u8 {
    if club == 0 {
        return 0;
    }
    let half = |j: usize| read_u8(j + player_sheet::ATTACKING_MIDFIELDER) == 20 || read_u8(j + player_sheet::DEFENSIVE_MIDFIELDER) == 20 || read_u8(j + player_sheet::MIDFIELDER) == 20;
    let n = count_squad_by_rep_thresholds(Club(club), 14, half, |j, a| read_i8(j + player_sheet::VISION) as i32 > a && *((j + player_sheet::PASSING) as *const i8) as i32 > a);
    (n > 1) as u8 // meias criativos (dbo)
}

/// `club_squad_strength_band(club, other)`: the squad strength band, 0..6. Null club: 3.
///
/// Gathers those in the squad (`club::SQUAD`) with a player record (`staff::PLAYER`) and id < [`G_STAFF_COUNT`] (read
/// once) into a local array of 50, sorts it with the CRT qsort (`exe::crt_qsort`) using the comparison
/// `compare_staff_by_player_ability_desc` (through the game's address) and sums the current ability (the player's +5)
/// of the first min(n − 1, 16). With nothing summed: by reputation (`reputation()`; > 7250: 6, > 5750: 5, > 4750: 4, >
/// 3250: 3, > 2250: 2, otherwise 1); otherwise by the average (> 155: 6, > 135: 5, > 110: 4, > 85: 3, > 60: 2, > 40: 1,
/// otherwise 0).
///
/// With `other` (the scout's club): its reputation > 7250 takes off 2 if the club's is < 4250 and the band > 2, and 1
/// more if the club's is < 7250 and the band > 0; otherwise, its reputation < 4250 adds 1 if the band < 5. In the same
/// competition (`division()` equal), a reputation gap (16 bits) > 1250 takes off 1 (band > 0, byte +4 of the table
/// [`G_CLUB_STATE_TABLE`] of 6 bytes per id: the other's ≥ 0 and the club's ≤ 0); < 1250 adds 1 (band < 5, the club's ≥
/// 0 and the other's ≤ 0). At the end, between 0 and 6. Only `al`. Only by the scout.
/// Original: `club_squad_strength_band` (0x549a30, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn club_squad_strength_band(club: usize, other: usize) -> u8 {
    let other = Club(other);
    let club = Club(club);
    if club.is_null() {
        return 3;
    }
    let rd = |a: usize| read_usize(a);
    let rd16 = |a: usize| read_i16(a);
    let id = |a: usize| read_i32(a);
    let total = read_i32(G_STAFF_COUNT);
    let mut v = [0usize; 50];
    let mut n = 0usize;
    for k in 0..50 {
        let p = rd(club.addr() + club::SQUAD + 4 * k);
        if p != 0 && read_usize(p + staff::PLAYER) != 0 && id(p) < total {
            v[n] = p;
            n += 1;
        }
    }
    exe::crt_qsort(v.as_mut_ptr() as usize, n as u32, 4, 0x549c30); // the best first (dbo)
    let m = (n as i32 - 1).clamp(0, 16) as usize;
    let mut sum = 0i32;
    for &p in &v[..m] {
        sum = sum.wrapping_add(rd16(read_usize(p + staff::PLAYER) + 5) as i32);
    }
    let rep = club.reputation();
    let mut f: i8 = if m == 0 {
        match rep {
            r if r > 0x1c52 => 6,
            r if r > 0x1676 => 5,
            r if r > 0x128e => 4,
            r if r > 0xcb2 => 3,
            r => (r > 0x8ca) as i8 + 1,
        }
    } else {
        match sum / m as i32 {
            x if x > 0x9b => 6,
            x if x > 0x87 => 5,
            x if x > 0x6e => 4,
            x if x > 0x55 => 3,
            x if x > 0x3c => 2,
            x => (x > 0x28) as i8,
        }
    };
    if !other.is_null() {
        let ro = other.reputation();
        if ro > 0x1c52 {
            if rep < 0x109a && f > 2 {
                f -= 2;
            }
            if rep < 0x1c52 && f > 0 {
                f -= 1;
            }
        } else if ro < 0x109a && f < 5 {
            f += 1; // the scout of a small club sees the stronger club (dbo)
        }
        if other.division() == club.division() {
            let d = ro.wrapping_sub(rep);
            let table = rd(G_CLUB_STATE_TABLE);
            let mark = |c: usize| read_i8(table.wrapping_add((id(c).wrapping_mul(6) as usize).wrapping_add(4)));
            if d > 0x4e2 && f > 0 && mark(other.addr()) >= 0 && mark(club.addr()) <= 0 {
                f -= 1;
            } else if d < 0x4e2 && f < 5 && mark(club.addr()) >= 0 && mark(other.addr()) <= 0 {
                f += 1;
            }
        }
    }
    f.clamp(0, 6) as u8
}

/// Club of the person's contract as `club_reputation_for_staff` finds it (contract via `exe::contract_manager_get_contract`, stored in G_CONTRACT_LOOKUP_RESULT; club
/// id at contract +4); 0 without contract.
pub(crate) unsafe fn database_club_of_contract(person: Staff) -> usize {
    let c = Contract(exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), person));
    write_usize(G_CONTRACT_LOOKUP_RESULT, c.addr());
    if c.is_null() {
        return 0;
    }
    read_usize(G_CLUB_TABLE).wrapping_add(c.club().wrapping_mul(club::SIZE))
}

/// +500 if the club is one of the person's three favourite clubs, -500 if one of the three disliked, else 0.
pub(crate) unsafe fn club_preference_bonus(club: Club, person: Staff) -> i32 {
    let pref = person.staff_preferences();
    if pref == 0 {
        return 0;
    }
    if (0..3).any(|k| read_usize(pref + preferences::STAFF_FAVOURITE_CLUBS1 + 4 * k) == club.addr()) {
        500
    } else if (0..3).any(|k| read_usize(pref + preferences::STAFF_DISLIKED_CLUBS1 + 4 * k) == club.addr()) {
        -500
    } else {
        0
    }
}

/// `club_reputation_for_staff(club, person)`: the club's reputation (`reputation()`) as seen by the person.
///
/// No division (`division()`): the reputation. With the division's league ([`G_COMP_OBJECT_TABLE`][id]) and the
/// division's reputation (the division's `reputation()`) × 500 above the club's: the position (`current_position()` of
/// `exe::comp_stats_find_club_entry` on the league's table `comp_stats()`; no row: 0) scaled to 20 clubs
/// (`club_count()`) gives the weight from table 0x9b59c0; with fewer than 20 games (+4 of the row) it is mixed with the
/// weight of the previous position (`last_position()`, if `last_division()` = `division()`; otherwise 1.3,
/// `rdata::F64_1_3`) × 0.05 (`rdata::F64_0_05`); if the person plays (`player()`) and the contract is with the club
/// (`database_club_of_contract`), adds the average `exe::playerstats_get_stat`(data, 6, 20, weight) and divides by 2,
/// and gets ±500 from the preferences (favoured or disliked club, `club_preference_bonus`); the weight becomes x = 14p
/// − 18 between 0 and 10 and the result is ((10 − x) × reputation + x × division × 500 (16 bits)) / 10 truncated, plus
/// the ±500. Otherwise: the reputation ±500 (a person who plays, with a contract at the club).
///
/// Callers read only `ax`; the rest of eax follows the original (the register left over on each path). Writes
/// [`G_CONTRACT_LOOKUP_RESULT`] (the contract found). Used in the daily person update (game_daily_staff_update
/// 0x5ce2d0, two calls).
/// Original: `club_reputation_for_staff` (0x545e90, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn club_reputation_for_staff(club: usize, person: usize) -> u32 {
    let person = Staff(person);
    let club = Club(club);
    let rep = club.reputation();
    let comp = club.division();
    if comp.is_null() {
        return rep as u16 as u32;
    }
    let league = League(read_usize(read_usize(G_COMP_OBJECT_TABLE).wrapping_add(read_usize(comp.addr()).wrapping_mul(4))));
    let division = comp.reputation();
    let high = (division as i32).wrapping_mul(500);
    if !league.is_null() && high > rep as i32 {
        let e = CompStatsClub(exe::comp_stats_find_club_entry(league.comp_stats(), club));
        if e.is_null() {
            return 0;
        }
        let n = league.club_count() as i32;
        let weight = |k: i32| read_f64(0x9b59c0 + 8 * k.clamp(0, 19) as usize);
        let mut position = e.current_position() as i32 - 1;
        if n != 0 && n != 20 {
            position = position * 20 / n;
        }
        let mut v = weight(position);
        let games = read_u8(e.addr() + 4) as i32;
        if games < 20 {
            let before = (club.last_position() as i8) as i32;
            let w = if club.last_division() != comp {
                read_f64(rdata::F64_1_3)
            } else if n != 0 && n != 20 {
                weight((before * 20 - 20) / n)
            } else if (1..21).contains(&before) {
                weight(before - 1)
            } else {
                read_f64(rdata::F64_1_3)
            };
            v = ((20 - games) as f64 * w + games as f64 * v) * read_f64(rdata::F64_0_05);
        }
        let mut bonus = 0;
        if !person.is_null() && !person.player().is_null() && database_club_of_contract(person) == club.addr() {
            let m = exe::playerstats_get_stat(read_usize(G_PLAYER_STATS), person.player(), 6, 0x14, v as f32);
            v = (m + v) * read_f64(rdata::F64_0_5);
            bonus = club_preference_bonus(club, person);
        }
        let mut x = v * read_f64(rdata::F64_14) - read_f64(rdata::F64_18); // o peso entre 0 e 10;
        let (baixo, teto) = (read_f64(rdata::F64_0), read_f64(rdata::F64_10));
        if baixo > x {
            x = baixo;
        } else if !(teto >= x) {
            x = teto; // fcomp: above the ceiling or NaN
        }
        let cx = (division as i32).wrapping_mul(500) as i16 as f64; // imul cx, cx, 0x1f4: 16 bits
        let r = ((teto - x) * rep as f64 + cx * x) * read_f64(rdata::F64_0_1);
        return (ftol(r) as u32).wrapping_add(bonus as u32);
    }
    // no league, or the club already at the division’s level: reputation ±500; the high part of eax is leftover
    let mut eax = if league.is_null() { comp.addr() } else { high as usize };
    let mut bonus = 0;
    if !person.is_null() {
        eax = person.player().addr();
        if eax != 0 {
            eax = database_club_of_contract(person);
            if eax == club.addr() {
                eax = person.staff_preferences();
                if eax != 0 {
                    bonus = club_preference_bonus(club, person); // the person’s clubs
                }
            }
        }
    }
    ((eax as u32 & 0xffff_0000) | rep as u16 as u32).wrapping_add(bonus as u32)
}

/// How many of the three people in the preference list at `base` belong (+0x39) to `clube`; 0 on null inputs.
pub(crate) unsafe fn count_preferred_people_at_club(person: Staff, club: usize, base: usize) -> u8 {
    if person.is_null() {
        return 0;
    }
    let pref = person.staff_preferences();
    if pref == 0 || club == 0 {
        return 0;
    }
    let mut n = 0u8;
    for k in 0..3 {
        let p = Staff(read_usize(pref + base + 4 * k));
        if !p.is_null() && p.club_job() == Club(club) {
            n = n.wrapping_add(1);
        }
    }
    n
}

/// how many of the three disliked staff (preferences +0x28..+0x30) are at the club (+0x39)
/// Original: `staff_count_disliked_staff_at_club` (0x547c90, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn staff_count_disliked_staff_at_club(person: usize, club: usize) -> u8 {
    count_preferred_people_at_club(Staff(person), club, 0x28) // the rejected ones
}

/// how many of the three favoured staff (preferences +0x1c..+0x24) are at the club (+0x39)
/// Original: `staff_count_favoured_staff_at_club` (0x547ce0, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn staff_count_favoured_staff_at_club(person: usize, club: usize) -> u8 {
    count_preferred_people_at_club(Staff(person), club, 0x1c) // the favorites
}

/// Zeroes the first of three dword slots that holds `alvo`.
pub(crate) unsafe fn remove_from_list3(reg: usize, target: usize) {
    for k in 0..3 {
        let a = (reg + 4 * k) as *mut usize;
        if core::ptr::read_unaligned(a) == target {
            core::ptr::write_unaligned(a, 0);
            return;
        }
    }
}

/// The person's STAFF_PREFERENCES pointer (+0x65), or 0 for a null person.
pub(crate) unsafe fn staff_preferences(person: Staff) -> usize {
    if person.is_null() {
        0
    } else {
        person.staff_preferences()
    }
}

/// `staff_remove_favoured_club(person, club)`: removes the club from the person's three favoured clubs (preferences
/// +4/+8/+0xc, the first one that matches).
///
/// Null person, preferences or club: nothing. Returns the original's eax (the preferences; null person: 0). Used in the
/// daily person update (0x5ce2d0), when the attachment to the club ends.
/// Original: `staff_remove_favoured_club` (0x547f50, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn staff_remove_favoured_club(person: usize, club: usize) -> usize {
    let pref = staff_preferences(Staff(person));
    if pref != 0 && club != 0 {
        remove_from_list3(pref + 4, club); // the favorite clubs
    }
    pref
}

/// `club_remove_favoured_staff(club, person)`: removes the person from the club's three favoured people
/// (`club::FAV_STAFF1`/+0x9f/+0xa3, the first one that matches, `remove_from_list3`).
///
/// Null club or person: nothing. Returns the club (the original's eax). Used in the dispute hearings
/// (DISPUTE::process_hearings 0x569ed0).
/// Original: `club_remove_favoured_staff` (0x547bd0, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn club_remove_favoured_staff(club: usize, person: usize) -> usize {
    let club = Club(club);
    if !club.is_null() && person != 0 {
        remove_from_list3(club.addr() + club::FAV_STAFF1, person); // the club’s favorites
    }
    club.addr()
}

/// `staff_remove_favoured_staff(person, target)`: removes the target from the person's three favoured people
/// (preferences `preferences::STAFF_FAVOURITE_STAFF1`/+0x20/+0x24, the first one that matches, `remove_from_list3`).
///
/// Null person, preferences or target: nothing. Returns the original's eax (the preferences; null person: 0). Used in
/// disputes (0x569ed0), squad relationships (game_update_squad_relationships `game_update_squad_relationships`, daily),
/// the return from injury (`post_recovery_news`), MANAGER_MANAGER (0x697a7a) and the media (0x75a340).
/// Original: `staff_remove_favoured_staff` (0x547c10, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn staff_remove_favoured_staff(person: usize, target: usize) -> usize {
    let pref = staff_preferences(Staff(person));
    if pref != 0 && target != 0 {
        remove_from_list3(pref + preferences::STAFF_FAVOURITE_STAFF1, target); // the favorite people
    }
    pref
}

/// `staff_remove_disliked_staff(person, target)`: clears the first of the person's three disliked people (preferences
/// `preferences::STAFF_DISLIKED_STAFF1`/+0x2c/+0x30) that is the target.
///
/// Null person, preferences or target: nothing. Returns the original's eax (the preferences; null person: 0). Used in
/// squad relationships (game_update_squad_relationships `game_update_squad_relationships`, daily), the return from
/// injury (`post_recovery_news`) and the media (0x7414ac, 0x75a340).
/// Original: `staff_remove_disliked_staff` (0x547c50, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn staff_remove_disliked_staff(person: usize, target: usize) -> usize {
    let person = Staff(person);
    if person.is_null() {
        return 0;
    }
    let pref = person.staff_preferences();
    if pref != 0 && target != 0 {
        let reg = pref + preferences::STAFF_DISLIKED_STAFF1; // the rejected people
        for k in 0..3 {
            let a = (reg + 4 * k) as *mut usize;
            if core::ptr::read_unaligned(a) == target {
                core::ptr::write_unaligned(a, 0);
                break;
            }
        }
    }
    pref
}

/// `staff_get_favoured_staff(person, array, n)`: zeroes the byte `n` and, with person, preferences and array not null,
/// copies the non-null favoured people (preferences +0x1c, +0x20, +0x24, in that order) to `array[n]`, adding 1 to `n`
/// for each (the first goes straight into `array[0]`).
///
/// Returns `n` (the original's eax). Used in MANAGER_MANAGER: the board's opinion of the squad (0x693850) and its
/// reaction to the match (`board_named_players_after_match`).
/// Original: `staff_get_favoured_staff` (0x548090, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn staff_get_favoured_staff(person: usize, array: usize, n: *mut i8) -> *mut i8 {
    *n = 0;
    if person == 0 {
        return n;
    }
    let pref = |p: Staff| p.staff_preferences();
    if pref(Staff(person)) == 0 || array == 0 {
        return n;
    }
    for (k, d) in [0x1cusize, 0x20, 0x24].into_iter().enumerate() { // the three favorites
        let p = core::ptr::read_unaligned((pref(Staff(person)) + d) as *const usize);
        if p != 0 {
            let i = if k == 0 { 0 } else { *n as isize };
            core::ptr::write_unaligned((array as isize + 4 * i) as *mut usize, p);
            *n = (*n).wrapping_add(1);
        }
    }
    n
}

/// `club_is_in_season(club)`: null club, 0; otherwise what `exe::key_nation_club_in_season`(club, null, null) returns
/// (1 = today is inside the season of the club's nation), the whole eax (the default contract
/// `exe::staff_contract_default_staff_contract` tests eax).
///
/// At creation: the people's default contract (CONTRACT_MANAGER::initialise_all_staff_contracts → 0x85e960 →
/// `exe::staff_contract_default_staff_contract`) and the default wage of the initial lists (0x83a1b0 →
/// `exe::staff_contract_calc_unset_default_wage`).
/// Original: `club_is_in_season` (0x547770, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn club_is_in_season(club: usize) -> u32 {
    if club == 0 {
        return 0;
    }
    exe::key_nation_club_in_season(club, 0, 0) // the season of the club’s nation
}

/// `club_is_in_major_nation(club)`: 1 if the club's nation (`nation()`) has the id (+0) of one of the index.cpp keys
/// England `KEY_NATION_ENGLAND`, France `KEY_NATION_FRANCE`, Germany `KEY_NATION_GERMANY`, Italy `KEY_NATION_ITALY`,
/// Spain `KEY_NATION_SPAIN` or Holland `KEY_NATION_HOLLAND`; null club or nation: 0.
///
/// Only `al` (the rest of eax is the nation's id). At creation, through the default contract
/// (`exe::staff_contract_default_staff_contract`) and the default wage (`exe::staff_contract_calc_unset_default_wage`).
/// Original: `club_is_in_major_nation` (0x549e50, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn club_is_in_major_nation(club: usize) -> u8 {
    let club = Club(club);
    if club.is_null() {
        return 0;
    }
    let nation = club.nation().addr();
    if nation == 0 {
        return 0;
    }
    let id = read_i32(nation);
    let keys = [KEY_NATION_ENGLAND, KEY_NATION_FRANCE, KEY_NATION_GERMANY, KEY_NATION_ITALY, KEY_NATION_SPAIN, KEY_NATION_HOLLAND]; // Netherlands (club)
    keys.iter().any(|&k| read_i32(k) == id) as u8
}

/// `nation_is_major_nation(nation)`: the same six-key test as `club_is_in_major_nation` on the id (+0) of the nation itself; null: 0.
///
/// Only `al`. In the career, through the youth regeneration (PLAYER_REGEN::regenerate_as_youth_player `regenerate_as_youth_player`).
/// Original: `nation_is_major_nation` (0x549ea0, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn nation_is_major_nation(nation: usize) -> u8 {
    if nation == 0 {
        return 0;
    }
    let id = read_i32(nation);
    let keys = [KEY_NATION_ENGLAND, KEY_NATION_FRANCE, KEY_NATION_GERMANY, KEY_NATION_ITALY, KEY_NATION_SPAIN, KEY_NATION_HOLLAND]; // Holland (nation)
    keys.iter().any(|&k| read_i32(k) == id) as u8
}

/// The person's 79-byte record in the staff state table (G_STAFF_STATE_TABLE) holding the two relationship links
/// (+0x27/+0x37, +0x3b/+0x4b); None for a null person or id >= staff count.
pub(crate) unsafe fn database_staff_state_record(person: usize) -> Option<usize> {
    if person == 0 {
        return None;
    }
    let id = read_i32(person);
    if id >= read_i32(G_STAFF_COUNT) {
        return None;
    }
    Some(read_usize(G_STAFF_STATE_TABLE).wrapping_add((id as usize).wrapping_mul(staff_state::SIZE)))
}

/// Reads an i32 at offset d of a staff state record.
pub(crate) unsafe fn read_state_i32(c: usize, d: usize) -> i32 {
    read_i32(c.wrapping_add(d))
}

/// Writes an i32 at offset d of a staff state record.
pub(crate) unsafe fn write_state_i32(c: usize, d: usize, v: i32) {
    write_i32(c.wrapping_add(d), v)
}

/// `staff_clear_opinion_links(person)`: −1 in both links (id and value) of the person's contract
/// (`staff_state::OPINION_LINK_STAFF_ID`, `staff_state::OPINION_LINK_FLAG`, and the same + 0x14); null person or id ≥
/// [`G_STAFF_COUNT`]: nothing (`database_staff_state_record`).
///
/// At creation, for each generated contract (0x85e960, through CONTRACT_MANAGER::initialise_all_staff_contracts); in
/// the career, in offers and complaints.
/// Original: `staff_clear_opinion_links` (0x549c90, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn staff_clear_opinion_links(person: usize) {
    if let Some(c) = database_staff_state_record(person) {
        for k in [0usize, 0x14] {
            write_state_i32(c, k + staff_state::OPINION_LINK_STAFF_ID, -1);
            write_state_i32(c, k + staff_state::OPINION_LINK_FLAG, -1); // the value of the empty link
        }
    }
}

/// `staff_add_opinion_link(person, other, value)`: with both people valid (not null, id < [`G_STAFF_COUNT`]), writes
/// the id of `other` and the `value` into the first link if it is empty (+0x27 = −1), otherwise into the second
/// (+0x3b/+0x4b, overwriting whatever is there).
///
/// In the career, through the contract events (`exe::staff_contract_apply_event_flags`).
/// Original: `staff_add_opinion_link` (0x549cf0, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn staff_add_opinion_link(person: usize, other: usize, value: i32) {
    let Some(c) = database_staff_state_record(person) else { return };
    if other == 0 {
        return;
    }
    let id = read_i32(other);
    if id >= read_i32(G_STAFF_COUNT) {
        return;
    }
    if read_state_i32(c, 0x27) == -1 {
        write_state_i32(c, 0x27, id);
        write_state_i32(c, 0x37, value);
    } else {
        write_state_i32(c, 0x3b, id); // the second link
        write_state_i32(c, 0x4b, value);
    }
}

/// `staff_remove_opinion_link(person, value)`: empties (−1 in the id and the value) the first link with that `value`
/// (+0x37) or, if not, the second (+0x4b); none with the value: nothing.
///
/// In the career, when the complaint passes (`check_transfer_request_withdrawal`, `exe::staff_contract_clear_grievances`).
/// Original: `staff_remove_opinion_link` (0x549d60, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn staff_remove_opinion_link(person: usize, value: i32) {
    let Some(c) = database_staff_state_record(person) else { return };
    if read_state_i32(c, 0x37) == value {
        write_state_i32(c, 0x27, -1);
        write_state_i32(c, 0x37, -1);
    } else if read_state_i32(c, 0x4b) == value {
        write_state_i32(c, 0x3b, -1); // empties the second link
        write_state_i32(c, 0x4b, -1);
    }
}

/// `database_get_club_assistant(club)`: the club's assistant (`assistant_manager()`); without one, that of the partner
/// A/B team (`exe::club_get_linked_b_team` with null and 1, which zeroes the club's flag +0x244 when it rejects the
/// partner); none: 0.
///
/// Null club: the error box `Database.cpp 14707` and 0. In the career, through the coach distribution
/// (`update_coach_assignments`, in hirings and transfers), the regeneration (`process_regen_queue`) and the screens.
/// Original: `database_get_club_assistant` (0x53cb80, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_get_club_assistant(club: usize) -> usize {
    let club = Club(club);
    if club.is_null() {
        database_error_box(0x3973);
        return 0;
    }
    let _rd = |a: usize| read_usize(a);
    let a = club.assistant_manager();
    if a != 0 {
        return a;
    }
    let p = Club(exe::club_get_linked_b_team(club, (0) as *mut u32, 1));
    if p.is_null() {
        return 0;
    }
    p.assistant_manager() // the partner’s assistant
}

/// `database_get_club_coaches(club, array)`: the club's 5 coaches (`club::COACHES`) into `array`.
///
/// Without an A/B partner (`FN_CLUB_GET_LINKED_B_TEAM` with null and 1): the 5 slots as they are. With a partner: the
/// club's non-null ones and then the partner's, up to 5; the rest zeroed only when the two together do not fill the 5.
/// 8-bit counter in the original (at most 5). Returns 1. Null club: the error box `Database.cpp 14743` and 0. In the
/// career, through the coach distribution (`update_coach_assignments`).
/// Original: `database_get_club_coaches` (0x53cc30, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_get_club_coaches(club: usize, array: *mut usize) -> u32 {
    let club = Club(club);
    if club.is_null() {
        database_error_box(0x3997);
        return 0;
    }
    let partner: unsafe extern "C" fn(usize, usize, u32) -> usize = core::mem::transmute(FN_CLUB_GET_LINKED_B_TEAM);
    let rd = |a: usize| read_usize(a);
    let p = Club(partner(club.addr(), 0, 1));
    if p.is_null() {
        for j in 0..5 {
            core::ptr::write_unaligned(array.add(j), rd(club.addr() + club::COACHES + 4 * j));
        }
        return 1;
    }
    let mut n = 0usize;
    for j in 0..5 {
        let t = rd(club.addr() + club::COACHES + 4 * j);
        if t != 0 {
            core::ptr::write_unaligned(array.add(n), t);
            n += 1;
        }
    }
    for j in 0..5 {
        if n >= 5 {
            return 1;
        }
        let t = rd(p.addr() + club::COACHES + 4 * j); // the partner’s coaches
        if t != 0 {
            core::ptr::write_unaligned(array.add(n), t);
            n += 1;
        }
    }
    for k in n..5 {
        core::ptr::write_unaligned(array.add(k), 0);
    }
    1
}

/// `database_count_club_coaches(club)`: how many of the club's 5 coaches (`coaches()`) are valid people (not null, id
/// (+0) < [`G_STAFF_COUNT`], signed) plus those of the partner A/B team (`exe::club_get_linked_b_team` with null and 1,
/// always called).
///
/// Only `al` (the rest of eax is the partner's). Null club: the error box `Database.cpp 14500` and 0. In the career, through
/// the regeneration queue (PLAYER_REGEN::process_regen_queue `process_regen_queue`).
/// Original: `database_count_club_coaches` (0x53c8d0, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_count_club_coaches(club: usize) -> u8 {
    if club == 0 {
        database_error_box(0x38a4);
        return 0;
    }
    let contar = |c: Club| {
        let total = read_i32(G_STAFF_COUNT);
        (0..5).filter(|&j| {
            let t = c.coaches(j);
            t != 0 && *(t as *const i32) < total // valid coach
        }).count() as u8
    };
    let mut n = contar(Club(club));
    let p = exe::club_get_linked_b_team(club, (0) as *mut u32, 1);
    if p != 0 {
        n = n.wrapping_add(contar(Club(p))); // and the partner’s
    }
    n
}

/// `nation_get_english_three_letter_name(nation)`: the nation's three-letter code, or its English one from eng.lng when
/// another language is loaded.
///
/// Language ([`G_DATABASE_NAMES_LANGUAGE`]) 0 or 1: its own code (+0x53). Otherwise the eng.lng table
/// ([`G_ENGLISH_NAME_TABLES`]): nations in 109-byte rows from `english_name_tables::NATION_ROWS`, by id (without
/// checking the count), the code at +0x4f of the row. SEH frame only on first use.
/// Original: `nation_get_english_three_letter_name` (0x5454c0, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn nation_get_english_three_letter_name(nation: usize) -> usize {
    let language = read_u32(G_DATABASE_NAMES_LANGUAGE);
    if language == 0 || language == 1 {
        return nation.wrapping_add(0x53); // nation abbreviation
    }
    let t = english_name_tables();
    if t == 0 {
        return 0;
    }
    let id = read_i32(nation);
    read_usize(t + english_name_tables::NATION_ROWS).wrapping_add((id as usize).wrapping_mul(109)).wrapping_add(0x4f) // abbreviation in the row
}

/// the competition's name, or its English one from eng.lng (83-byte rows: club ones by id, nation ones by id minus the
/// club count) when another language is loaded
/// Original: `comp_get_english_name` (0x5455a0, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn comp_get_english_name(comp: usize) -> usize {
    let language = read_u32(G_DATABASE_NAMES_LANGUAGE);
    if language == 0 || language == 1 {
        return comp.wrapping_add(4); // competition name
    }
    let t = english_name_tables();
    if t == 0 {
        return 0;
    }
    let id = read_i32(comp);
    let of_club = read_i32(t + english_name_tables::CLUB_COMP_COUNT);
    if id >= of_club {
        read_usize(t + english_name_tables::NATION_COMP_ROWS).wrapping_add((id.wrapping_sub(of_club) as usize).wrapping_mul(83)) // nation competition
    } else {
        read_usize(t + english_name_tables::CLUB_COMP_ROWS).wrapping_add((id as usize).wrapping_mul(83)) // club competition
    }
}

/// the staff competition's name, or its English one from eng.lng (79-byte rows, by id) when another language is loaded
/// Original: `staff_comp_get_english_name` (0x5456a0, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn staff_comp_get_english_name(comp: usize) -> usize {
    let language = read_u32(G_DATABASE_NAMES_LANGUAGE);
    if language == 0 || language == 1 {
        return comp.wrapping_add(4); // staff competition name
    }
    let t = english_name_tables();
    if t == 0 {
        return 0;
    }
    let id = read_i32(comp);
    read_usize(t + english_name_tables::STAFF_COMP_ROWS).wrapping_add((id as usize).wrapping_mul(79)) // staff competition in the table
}

/// Self-test (CM_AUTOTESTE=1 or =banco, comparison mode): neither the career nor the save goes through the eng.lng path
/// (the test game is in English).
///
/// 512 cases with language 0 to 13 and a fake eng.lng table (never null: the first use would load the real file), club
/// counts 0 to 9, ids −2 to 13; the globals are restored at the end.
pub unsafe fn autoteste_dbm_1() {
    let (t0, d0) = SCOREBOARD.counts();
    let mut s = TestRng(0x4442_4d31_6964_696f);
    let globais = [0x9b5984usize, G_ENGLISH_NAME_TABLES];
    let antes: Vec<usize> = globais.iter().map(|&a| *(a as *const usize)).collect();
    let mut tabela = [0usize; 16]; // the eng.lng table (new 0x40): +0 .. +0x1c counts, +0x20 .. +0x3c rows
    let mut record = [0u8; 0x60];
    for _ in 0..512 {
        let z = s.next_u64();
        *(G_DATABASE_NAMES_LANGUAGE as *mut u32) = (z % 14) as u32;
        tabela[5] = ((z >> 4) % 10) as usize;
        for k in 8..16 {
            tabela[k] = 0x1000_0000 * (k - 7) + ((z >> (8 + k)) as usize & 0xffff0);
        }
        *(G_ENGLISH_NAME_TABLES as *mut usize) = tabela.as_mut_ptr() as usize;
        *(record.as_mut_ptr() as *mut i32) = ((z >> 32) % 16) as i32 - 2;
        let r = record.as_ptr() as usize;
        compare_nation_get_english_three_letter_name(r);
        compare_comp_get_english_name(r);
        compare_staff_comp_get_english_name(r);
    }
    for (i, &a) in globais.iter().enumerate() {
        *(a as *mut usize) = antes[i];
    }
    let (t1, d1) = SCOREBOARD.counts();
    linha(&format!("database language (English names 1): SELFTEST {} cases, {} divergences", t1 - t0, d1 - d0));
}

/// `stadium_get_english_name(stadium)`: the stadium's name, or its English one from eng.lng when another language is
/// loaded.
///
/// Language ([`G_DATABASE_NAMES_LANGUAGE`]) 0 or 1: its own name (+4). Otherwise the eng.lng table
/// ([`G_ENGLISH_NAME_TABLES`]), 52-byte rows at [t + `english_name_tables::STADIUM_ROWS`], by id. SEH frame only on
/// first use (new 0x40 and the load 0x544fc0: `english_name_tables`).
/// Original: `stadium_get_english_name` (0x545990, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn stadium_get_english_name(stadium: usize) -> usize {
    let language = read_u32(G_DATABASE_NAMES_LANGUAGE);
    if language == 0 || language == 1 {
        return stadium.wrapping_add(4); // stadium name
    }
    let t = english_name_tables();
    if t == 0 {
        return 0;
    }
    let id = read_i32(stadium);
    read_usize(t + english_name_tables::STADIUM_ROWS).wrapping_add((id as usize).wrapping_mul(52)) // stadium in the table
}

/// Os nomes dos `.lng` no .rdata do exe por idioma: 0, 1, 11 e 12 "eng.lng"; 2 fra, 3 ger, 4 ita, 5 esp, 6 dan,
/// 7 hol, 8 nor, 9 por, 10 swe; os outros (13, negativos...) nenhum.
pub(crate) const LANGUAGE_FILES: [usize; 13] = [0x9b632c, 0x9b632c, 0x9b633c, 0x9b6334, 0x9b6324, 0x9b630c, 0x9b62fc,
    0x9b6344, 0x9b6314, 0x9b631c, 0x9b6304, 0x9b632c, 0x9b632c];

/// builds CM3_TEMP\<language>.lng (0, 1, 11 and 12: eng.lng; 2 to 10: fra, ger, ita, esp, dan, hol, nor, por, swe) and
/// tells whether it exists; any other language, 0
/// Original: `database_language_file_exists` (0x535930, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_language_file_exists(language: i32) -> i32 {
    let mut file = LANGUAGE_FILES.get(language as usize).copied();

    match file {
        Some(nome) => exe::utils_file_exists(exe::utils_build_file_path(0x987da0, nome)), // "CM3_TEMP"
        None => 0,
    }
}

/// Calls `soltar` on each non-null of the 8 eng.lng table rows (+0x20..+0x3c) of the table.
pub(crate) unsafe fn for_each_english_table(t: usize, mut soltar: impl FnMut(usize)) {
    for k in 0..8 {
        let p = read_usize(t + english_name_tables::CLUB_ROWS + 4 * k); // table row in English
        if p != 0 {
            soltar(p);
        }
    }
}

/// `eng_lng_free_tables(table)` (thiscall): `free` `exe::crt_free` on each of the 8 non-null rows, from +0x20 to +0x3c.
///
/// The pointers stay; the callers, `load_database` 0x528503 and the language switch 0x533aa6, delete the table with
/// `delete` `exe::crt_operator_delete` and zero [0xae2408].
/// Original: `eng_lng_free_tables` (0x544f30, Database.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn eng_lng_free_tables(t: usize) {
    for_each_english_table(t, |p| exe::crt_free(p));
}

/// Comparador: soltar duas vezes soltaria os mesmos blocos duas vezes.
// simplification: original only (like those of the 232nd); the copy is proved by autoteste_dbm_2 (the order of the loose blocks).

/// Self-test (CM_AUTOTESTE=1 or =banco, comparison mode).
///
/// (1) The stadium: 256 cases with language 0 to 13 and a fake eng.lng table (never null), ids −2 to 13.
///
/// (2) The language's `.lng`: languages −3 to 16 against the original (answer and built path).
///
/// (3) Freeing the tables: 64 fake tables with null or non-null rows chosen at random; the copy hands them to a list
/// (without freeing anything), which must be the non-null ones from +0x20 to +0x3c, in the original's order (the
/// original really frees them, so the two cannot both run).
///
/// The globals are restored at the end.
pub unsafe fn autoteste_dbm_2() {
    let (t0, d0) = SCOREBOARD.counts();
    let mut s = TestRng(0x4442_4d32_6573_7461);
    let globais = [0x9b5984usize, G_ENGLISH_NAME_TABLES];
    let antes: Vec<usize> = globais.iter().map(|&a| *(a as *const usize)).collect();
    let mut table = [0usize; 16];
    let mut registro = [0u8; 0x40];
    for _ in 0..256 {
        let z = s.next_u64();
        *(G_DATABASE_NAMES_LANGUAGE as *mut u32) = (z % 14) as u32;
        table[13] = 0x3000_0000 + ((z >> 8) as usize & 0xffff0);
        *(G_ENGLISH_NAME_TABLES as *mut usize) = table.as_mut_ptr() as usize;
        *(registro.as_mut_ptr() as *mut i32) = ((z >> 32) % 16) as i32 - 2;
        compare_stadium_get_english_name(registro.as_ptr() as usize);
    }
    for (i, &a) in globais.iter().enumerate() {
        *(a as *mut usize) = antes[i];
    }
    for idioma in -3..=16 {
        compare_database_language_file_exists(idioma);
    }
    for _ in 0..64 {
        let z = s.next_u64();
        for k in 0..8 {
            table[8 + k] = if (z >> k) & 1 == 0 { 0 } else { 0x1000_0000 * (k + 1) + ((z >> (8 + k)) as usize & 0xffff0) };
        }
        let expected: Vec<usize> = table[8..].iter().copied().filter(|&p| p != 0).collect();
        let mut soltos = Vec::new();
        for_each_english_table(table.as_ptr() as usize, |p| soltos.push(p));
        SCOREBOARD.record(soltos == expected, || format!("eng_lng_free_tables: soltos {:x?} esperados {:x?}", soltos, expected));
    }
    let (t1, d1) = SCOREBOARD.counts();
    linha(&format!("database language (stadium, .lng, release): SELFTEST {} cases, {} divergences", t1 - t0, d1 - d0));
}

/// Shows the Database.cpp error box ("v%s %s.%s %d" with the line) and clears G_MOUSE_LEFT_BUTTON_DOWN; the game
/// continues.
pub(crate) unsafe fn database_error_box(row: u32) {
    show_error_at(DATABASE_CPP, row);
}

/// Database.cpp error box followed by fatal cleanup and exit(-1).
pub(crate) unsafe fn database_fatal_error(row: u32) -> ! {
    let exit: unsafe extern "C" fn(i32) -> ! = core::mem::transmute(FN_CRT_EXIT);
    database_error_box(row);
    exe::game_fatal_cleanup();
    exe::shared_noop_ret0_5a8f60();
    exit(-1)
}

/// True for a club of England (KEY_NATION_ENGLAND) with reputation (+0x80) at most 500, which `database_generate_extra_non_playing_staff` and `database_trim_club_table`
/// treat separately.
pub(crate) unsafe fn is_weak_english_club(c: Club) -> bool {
    let nation = c.nation().addr();
    nation != 0 && read_i32(nation) == read_i32(KEY_NATION_ENGLAND) && c.reputation() <= 500
}

/// Initial check of `database_generate_extra_non_playing_staff`: the people with job 8 (+0x3d) and a club (+0x39) that are not in that club's 5 coach
/// slots (+0x19f) [inference: job 8 = coach].
pub(crate) unsafe fn coaches_missing_from_club() -> impl Iterator<Item = Staff> {
    (0..read_i32(G_STAFF_COUNT) as isize).map(|i| staff_at(i)).filter(|s| {
        let c = s.club_job();
        s.job_for_club() == job_kind::COACH && !c.is_null() && !(0..5).any(|j| c.coaches(j) == s.addr())
    })
}

/// Fills an extra staff person (row staff_count - generated - 17): first and second names for the nation and a common
/// name (stored row, first empty common name, or a random one); returns the record.
pub(crate) unsafe fn make_extra_staff(nation: usize, gerados: i32) -> usize {
    let s = Staff(read_usize(G_STAFF_TABLE).wrapping_add((read_i32(G_STAFF_COUNT) - gerados - 0x11) as usize * staff::SIZE));
    s.set_first_name(exe::database_pick_first_name_for_nation(nation));
    s.set_second_name(exe::database_pick_second_name_for_nation(nation));
    let common = |k: i32| read_usize(G_COMMON_NAME_TABLE).wrapping_add((k as usize).wrapping_mul(0x3c));
    let stored = read_i32(G_EMPTY_COMMON_NAME_INDEX);
    let name = if stored != -1 {
        common(stored)
    } else {
        let n = read_i32(G_COMMON_NAME_COUNT);
        match (0..n).find(|&j| read_u8(common(j)) == 0) {
            Some(j) => {
                write_i32(G_EMPTY_COMMON_NAME_INDEX, j);
                common(j)
            }
            None => common(exe::utils_random(n)),
        }
    };
    s.set_common_name(name);
    s.addr()
}

/// Sets the extra person's birth date (+0x10): year 1940 + rand(26), month rand(11), day rand(27)+1, drawn in that
/// order.
pub(crate) unsafe fn set_extra_staff_birth_date(s: Staff) {
    let year = exe::utils_random(0x1a) + 0x794; // 1940 + up to 25
    let month = exe::utils_random(0xb);
    let day = exe::utils_random(0x1b) + 1;
    exe::date_set(s.addr() + staff::DATE_OF_BIRTH, day as u32, month as u32, year as u32, -1);
}

/// `database_generate_extra_non_playing_staff()`: fills coaches, scouts and physios of the clubs of chosen nations by
/// reputation and creates unattached managers for clubs without one. Called once at creation (by 0x524d70 at the start
/// of the trims).
///
/// Checks the people with job 8 (`coaches_missing_from_club`; the original shows box 0x62f on the first one outside the
/// club's slots, without saying who, and carries on; here the log names each one and no box stops the player). Then, in each club that is not a national team (id < [`G_CLUB_COUNT`] − 2 × [`G_NATION_COUNT`]), is
/// not a weak club of key `KEY_NATION_ENGLAND` (`is_weak_english_club`), has a chosen nation
/// (`nation::LEAGUE_SELECTED`) and is not the A team of a pair (`exe::club_get_linked_b_team` with 1): tops up coaches
/// (+0x19f, 5, job 8), scouts (+0x1b3, 7, job 9) and physios (+0x1cf, 3, job 10) up to (reputation + 500) × slots /
/// 10000, between 1 and the number of slots, with people from the reserve rows (`make_extra_staff`, nation
/// `staff::NATION`, `staff::CLASSIFICATION` = 1, random birth date `set_extra_staff_birth_date`, names of the nation)
/// placed in the first free slot.
///
/// Finally, each club without a manager (`club::MANAGER`) that is a national team or (with nation, division
/// `club::DIVISION`, chosen nation and reputation ≠ 0) or with reputation > 7500, except the weak ones of
/// `KEY_NATION_ENGLAND`, gets a manager (job 5 in `staff::JOB_FOR_CLUB`, `staff::JOB_FOR_NATION` = 5) with no club and
/// no national team (he does not go into the slot).
///
/// Over 23,000: box (0x65f, 0x6aa, 0x6f5, 0x734) and 0. Writes "generated %ld extra non playing staff" to 0xde1f64 and
/// returns 1. The pair local is only read when `exe::club_get_linked_b_team` returns a partner.
/// Original: `database_generate_extra_non_playing_staff` (0x527240, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_generate_extra_non_playing_staff() -> u32 {
    let format: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_CRT_SPRINTF);
    let gi = |a: usize| read_i32(a);
    let rd = |a: usize| read_usize(a);
    let rep = |c: Club| c.reputation() as i32;
    let _byte = |a: usize| read_u8(a);
    for s in coaches_missing_from_club() {
        let text = |a: usize| if a == 0 { String::new() } else { c_string_bytes(a).iter().map(|&b| b as char).collect() };
        fixed!("0x527240", "coach {} ({} {}) is in none of the five places of his club, {}: the career goes on (the original shows an error box)",
            read_i32(s.addr()), text(s.first_name()), text(s.second_name()), text(s.club_job().addr() + club::NAME));
    }
    let national_team = |c: usize| gi(c) >= gi(G_CLUB_COUNT) - 2 * gi(G_NATION_COUNT);
    let mut gerados = 0i32;
    for &(d, k, cargo, row) in &[(0x19fusize, 5usize, 8u8, 0x65fu32), (0x1b3, 7, 9, 0x6aa), (0x1cf, 3, 10, 0x6f5)] {
        let mut i = 0i32;
        while i < gi(G_CLUB_COUNT) {
            let c = rd(G_CLUB_TABLE) + i as usize * club::SIZE;
            i += 1;
            if is_weak_english_club(Club(c)) || national_team(c) {
                continue;
            }
            let nation = read_usize(c + club::NATION);
            if nation == 0 || read_u8(nation + nation::LEAGUE_SELECTED) == 0 {
                continue;
            }
            let mut eh_a = 0u32;
            if exe::club_get_linked_b_team(c, &mut eh_a, 1) != 0 && eh_a != 0 {
                continue;
            }
            let mut has = (0..k).filter(|&j| rd(c + d + 4 * j) != 0).count() as i32;
            let target = ((rep(Club(c)) + 500) * k as i32 / 10000).clamp(1, k as i32); // the commission by reputation
            while has < target {
                has += 1;
                if gerados >= 23000 {
                    database_error_box(row);
                    return 0;
                }
                let s = make_extra_staff(read_usize(c + club::NATION), gerados);
                write_usize(s + staff::NATION, read_usize(c + club::NATION));
                write_u8(s + staff::CLASSIFICATION, 1);
                set_extra_staff_birth_date(Staff(s));
                if let Some(j) = (0..k).find(|&j| rd(c + d + 4 * j) == 0) {
                    write_usize(c + d + 4 * j, s);
                    write_usize(s + staff::CLUB_JOB, c);
                    write_u8(s + staff::JOB_FOR_CLUB, cargo);
                }
                gerados += 1;
            }
        }
    }
    let mut i = 0i32;
    while i < gi(G_CLUB_COUNT) {
        let c = rd(G_CLUB_TABLE) + i as usize * club::SIZE;
        i += 1;
        if is_weak_english_club(Club(c)) {
            continue;
        }
        let nation = read_usize(c + club::NATION);
        let vale = national_team(c) || (nation != 0 && read_usize(c + club::DIVISION) != 0 && read_u8(nation + nation::LEAGUE_SELECTED) != 0 && rep(Club(c)) != 0) || rep(Club(c)) > 7500;
        if !vale || read_usize(c + club::MANAGER) != 0 {
            continue;
        }
        if gerados >= 23000 {
            database_error_box(0x734);
            return 0;
        }
        let s = make_extra_staff(nation, gerados);
        write_u8(s + staff::CLASSIFICATION, 1);
        write_u8(s + staff::JOB_FOR_CLUB, 5); // coach without a club
        write_usize(s + staff::CLUB_JOB, 0);
        write_usize(s + staff::NATIONAL_JOB, 0);
        write_u8(s + staff::JOB_FOR_NATION, 5);
        set_extra_staff_birth_date(Staff(s));
        gerados += 1;
    }
    format(0xde1f64, 0x9b5b10, gerados);
    1
}

/// `database_trim_club_table(size)`: trims the club table by the database size. Called once at creation (create_game).
/// Small = size 1 or 2.
///
/// Per nation (calloc `exe::crt_calloc` of 0xd0 bytes per nation: 50 ids, count `nation_club_bucket::CLUB_COUNT`, index
/// of the lowest `nation_club_bucket::WEAKEST_SLOT`), the clubs with the highest reputation (`reputation()`, signed 16
/// bits): up to 20 (15 in the small one); a nation not chosen (`nation::LEAGUE_SELECTED`) and outside the 15 nation
/// keys: up to 5 (size 2) or 11 (size 1). Also kept: the clubs of people (+0x39, +0x24), those of the competition
/// histories (+0xa, +0xe, +0x12, in range) and, outside the small one, those of the history of people with a chosen
/// nation; the national teams; the club keys (`exe::remap_club_key_id` receives each id with the new row and returns 1
/// if it is a key); and those of chosen nations, except (in the small one) the weak ones of `KEY_NATION_ENGLAND`.
///
/// Swaps the club pointers (club +0xb3/+0xb7/+0xbb, person +0x39/+0x24, preferences +4..+0x18, people history +0xa,
/// competition history +0xa..+0x16) for the new ones (null for those removed), builds
/// [`G_CLUB_ENGLISH_NAME_INDEX_TABLE`] (new row → old id, malloc), compacts the table (id = new row), reallocs in place
/// (another address: box 0x4ca and the end) and writes "Club table has %d entries" to 0xde1f64.
///
/// Out of memory on new: returns at once, as the original does (no box). Then, without [`G_NATION_TABLE`]: the error
/// box `Database.cpp 1270`, the new block freed, and nothing else. Out of memory on the callocs: box and the end, as
/// the original.
/// Original: `database_trim_club_table` (0x5267c0, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_trim_club_table(size: u32) {
    covered!("creation trim the club table");
    let format: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_CRT_SPRINTF);
    let gi = |a: usize| read_i32(a);
    let rd = |a: usize| read_usize(a);
    let wi = |a: usize, v: i32| write_i32(a, v);
    let wr = |a: usize, v: usize| write_usize(a, v);
    let rep = |c: Club| c.reputation();
    let rep_id = |id: i32| rep(Club(rd(G_CLUB_TABLE).wrapping_add((id as usize).wrapping_mul(club::SIZE))));
    let _byte = |a: usize| read_u8(a);
    let new = exe::crt_operator_new((gi(G_CLUB_COUNT) as u32).wrapping_mul(4));
    if new == 0 {
        return;
    }
    if read_usize(G_NATION_TABLE) == 0 {
        database_error_box(0x4f6);
        exe::crt_operator_delete(new);
        return;
    }
    let t = size as u8;
    let pequena = t == 2 || t == 1;
    let marked = exe::crt_calloc(gi(G_CLUB_COUNT) as u32, 4);
    if marked == 0 {
        database_fatal_error(0x513);
    }
    let mark = |id: i32| wi(marked.wrapping_add((id as usize).wrapping_mul(4)), 1);
    let last = rd(G_CLUB_TABLE).wrapping_add((gi(G_CLUB_COUNT) as usize).wrapping_mul(club::SIZE)).wrapping_sub(581);
    let nations = exe::crt_calloc(gi(G_NATION_COUNT) as u32, 0xd0);
    if nations == 0 {
        database_fatal_error(0x51b);
    }
    let limit = if pequena { 15 } else { 20 }; // clubs per nation
    let keys = [KEY_NATION_ENGLAND, KEY_NATION_ITALY, KEY_NATION_GERMANY, KEY_NATION_SPAIN, KEY_NATION_FRANCE, KEY_NATION_NORWAY, KEY_NATION_BRAZIL, KEY_NATION_ARGENTINA, KEY_NATION_DENMARK, KEY_NATION_BELGIUM,
        KEY_NATION_HOLLAND, KEY_NATION_JAPAN, KEY_NATION_PORTUGAL, KEY_NATION_SCOTLAND, KEY_NATION_SWEDEN];
    let mut c = rd(G_CLUB_TABLE);
    while c <= last {
        let nation = read_usize(c + club::NATION);
        if nation != 0 {
            let id = gi(nation);
            let l = nations.wrapping_add((id as usize).wrapping_mul(0xd0));
            let cont = read_i32(l + nation_club_bucket::CLUB_COUNT);
            let strong = read_u8(nation + nation::LEAGUE_SELECTED) != 0 || keys.iter().any(|&k| id == gi(k));
            let enters = strong || match t {
                2 => cont <= 4,
                1 => cont <= 10,
                _ => true,
            };
            if enters {
                if cont < limit {
                    wi(l + cont as usize * 4, gi(c));
                    if cont == 0 || rep(Club(c)) < rep_id(gi(l + read_i32(l + nation_club_bucket::WEAKEST_SLOT) as usize * 4)) {
                        wi(l + nation_club_bucket::WEAKEST_SLOT, cont);
                    }
                    wi(l + nation_club_bucket::CLUB_COUNT, cont + 1);
                } else if rep(Club(c)) > rep_id(gi(l + read_i32(l + nation_club_bucket::WEAKEST_SLOT) as usize * 4)) {
                    wi(l + read_i32(l + nation_club_bucket::WEAKEST_SLOT) as usize * 4, gi(c));
                    for j in 0..cont {
                        if j == 0 || rep_id(gi(l + j as usize * 4)) < rep_id(gi(l + read_i32(l + nation_club_bucket::WEAKEST_SLOT) as usize * 4)) {
                            wi(l + nation_club_bucket::WEAKEST_SLOT, j);
                        }
                    }
                }
            }
        }
        c += 581;
    }
    let mut k = 0i32;
    while k < gi(G_NATION_COUNT) {
        let l = nations + k as usize * 0xd0;
        for j in 0..gi(l + nation_club_bucket::CLUB_COUNT) {
            mark(gi(l + j as usize * 4));
        }
        k += 1;
    }
    exe::crt_free(nations);
    let mut s = rd(G_STAFF_TABLE);
    let end = s.wrapping_add((gi(G_STAFF_COUNT) as usize).wrapping_mul(110)).wrapping_sub(110);
    while s <= end {
        for &d in &[0x39usize, 0x24] { // the person’s club and national team stay
            let p = rd(s + d);
            if p != 0 {
                mark(gi(p));
            }
        }
        s += 110;
    }
    let mut h = rd(G_CLUB_COMP_HISTORY_TABLE);
    let end = h.wrapping_add((gi(G_CLUB_COMP_HISTORY_COUNT) as usize).wrapping_mul(0x1a)).wrapping_sub(0x1a);
    while h <= end {
        for &d in &[0xausize, 0xe, 0x12] {
            let p = rd(h + d);
            if p != 0 {
                let id = gi(p);
                if id < gi(G_CLUB_COUNT) && id >= 0 {
                    mark(id);
                }
            }
        }
        h += 0x1a;
    }
    if !pequena {
        let mut h = rd(G_STAFF_HISTORY_TABLE);
        let end = h.wrapping_add((gi(G_STAFF_HISTORY_COUNT) as usize).wrapping_mul(0x11)).wrapping_sub(0x11);
        while h <= end {
            let club = Club(rd(h + staff_history::CLUB));
            let q = Staff(rd(h + 4));
            if !club.is_null() && !q.is_null() {
                let nq = q.nation();
                let nc = club.nation();
                if (!nq.is_null() && nq.league_selected() != 0) || (!nc.is_null() && nc.league_selected() != 0) {
                    mark(gi(club.addr()));
                }
            }
            h += 0x11;
        }
    }
    let table = rd(G_CLUB_TABLE);
    let mut target = table;
    let mut c = table;
    while c <= last {
        let id = gi(c);
        let stays = if exe::remap_club_key_id(id, (target.wrapping_sub(table) as i32) / 581) != 0
            || gi(marked.wrapping_add((id as usize).wrapping_mul(4))) != 0
            || id >= gi(G_CLUB_COUNT) - 2 * gi(G_NATION_COUNT)
        {
            true
        } else {
            let nation = read_usize(c + club::NATION);
            !(nation == 0 || read_u8(nation + nation::LEAGUE_SELECTED) == 0 || (gi(nation) == gi(KEY_NATION_ENGLAND) && rep(Club(c)) <= 500 && pequena))
        };
        let home = new.wrapping_add((id as usize).wrapping_mul(4));
        if stays {
            wr(home, target);
            target += 581;
        } else {
            wr(home, 0);
        }
        c += 581;
    }
    exe::crt_free(marked);
    // the club pointers by the new ones (the old id is at +0 of the target, still in the old place)
    let swap = |field: usize| {
        let p = rd(field);
        wr(field, if p == 0 { 0 } else { rd(new.wrapping_add((gi(p) as usize).wrapping_mul(4))) });
    };
    for &(cont, base, tam, campos) in &[
        (0xae235cusize, G_CLUB_TABLE, 581usize, &[0xb3usize, 0xb7, 0xbb][..]),
        (G_STAFF_COUNT, G_STAFF_TABLE, 110, &[0x39, 0x24][..]),
        (0xae2370, G_PREFERENCES_TABLE, 0x34, &[4, 8, 0xc, 0x10, 0x14, 0x18][..]),
        (G_STAFF_HISTORY_COUNT, G_STAFF_HISTORY_TABLE, 0x11, &[0xa][..]),
        (G_CLUB_COMP_HISTORY_COUNT, G_CLUB_COMP_HISTORY_TABLE, 0x1a, &[0xa, 0xe, 0x12, 0x16][..]),
    ] {
        let mut i = 0i32;
        while i < gi(cont) {
            for &d in campos {
                swap(rd(base) + i as usize * tam + d);
            }
            i += 1;
        }
    }
    let n = gi(G_CLUB_COUNT);
    let ficam = (0..n).filter(|&i| rd(new + i as usize * 4) != 0).count();
    let ids = exe::crt_malloc((ficam as u32) << 2);
    write_usize(G_CLUB_ENGLISH_NAME_INDEX_TABLE, ids);
    if ids == 0 {
        exe::crt_operator_delete(new);
        return;
    }
    let mut row = 0i32;
    for i in 0..n {
        let d = rd(new + i as usize * 4);
        if d != 0 {
            // forward over the table itself (destination ≤ source), like the original’s rep movsd
            core::ptr::copy((rd(G_CLUB_TABLE) + i as usize * club::SIZE) as *const u8, d as *mut u8, 581);
            wi(rd(G_CLUB_ENGLISH_NAME_INDEX_TABLE) + row as usize * 4, i);
            wi(d, row);
            row += 1;
        }
    }
    write_i32(G_CLUB_COUNT, row);
    let r = exe::crt_realloc(rd(G_CLUB_TABLE), (row as u32).wrapping_mul(club::SIZE as u32));
    write_usize(G_NAT_CLUB_TABLE, rd(G_CLUB_TABLE).wrapping_add(((row - gi(0xae2360)) as usize).wrapping_mul(club::SIZE)));
    if r != rd(G_CLUB_TABLE) {
        database_fatal_error(0x4ca);
    }
    exe::crt_operator_delete(new);
    format(0xde1f64, 0x9b5af4, gi(G_CLUB_COUNT));
}

/// `database_prune_comp_history_table()`: called once at creation. Compacts the club competition history
/// ([`G_CLUB_COMP_HISTORY_TABLE`], [`G_CLUB_COMP_HISTORY_COUNT`] rows of 26 bytes): a row stays if it has a competition
/// (+4) whose nation (`nation()`) is null or chosen (`league_selected()`), copied forward within the table itself.
///
/// realloc (`exe::crt_realloc`) to the new size, which becomes [`G_CLUB_COMP_HISTORY_TABLE`] (without checking the
/// address); [`G_CLUB_COMP_HISTORY_COUNT`] = rows; [`G_NATION_COMP_HISTORY_TABLE`] (the national teams part) = table +
/// (rows − [`G_NATION_COMP_HISTORY_COUNT`]) × 26; qsort (`exe::crt_qsort`) with `database_compare_comp_history_rows`.
/// Original: `database_prune_comp_history_table` (0x539ae0, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_prune_comp_history_table() {
    covered!("creation prune the competition history");
    let mut k = 0usize;
    let mut i = 0i32;
    while i < read_i32(G_CLUB_COMP_HISTORY_COUNT) {
        let l = read_usize(G_CLUB_COMP_HISTORY_TABLE) + i as usize * 0x1a;
        let comp = Competition(read_usize(l + 4));
        if !comp.is_null() {
            let nation = comp.nation();
            if nation.is_null() || nation.league_selected() != 0 { // a linha fica
                core::ptr::copy(l as *const u8, (read_usize(G_CLUB_COMP_HISTORY_TABLE) + k * 0x1a) as *mut u8, 0x1a);
                k += 1;
            }
        }
        i += 1;
    }
    let t = exe::crt_realloc(read_usize(G_CLUB_COMP_HISTORY_TABLE), (k * 0x1a) as u32);
    let national_teams = (k as i32).wrapping_sub(read_i32(G_NATION_COMP_HISTORY_COUNT));
    write_usize(G_CLUB_COMP_HISTORY_TABLE, t);
    write_i32(G_CLUB_COMP_HISTORY_COUNT, k as i32);
    write_usize(G_NATION_COMP_HISTORY_TABLE, t.wrapping_add((national_teams as usize).wrapping_mul(0x1a)));
    exe::crt_qsort(t, k as u32, 0x1a, 0x540780);
}

/// First differing byte between the original's and the port's memory snapshots: (address, original, port).
pub(crate) fn first_memory_difference(mo: &crate::comparison::MemorySnapshot, mr: &crate::comparison::MemorySnapshot) -> Option<(usize, u8, u8)> {
    mo.0.iter().zip(&mr.0).find_map(|((e, x), (_, y))| x.iter().zip(y).position(|(a, b)| a != b).map(|k| (e + k, x[k], y[k])))
}

// simplification: compacts and reallocates the club table, allocates [0xae23fc] and swaps the club keys; does not run twice
// times. Original only; the copy takes the branch and is proved by the save proof (the .qst has the trimmed table).

// simplification: compacts and reallocates the competition history; it does not run twice. Original only; the copy is proved
// by the save proof (the pruned history goes into the .qst).

/// As tabelas do banco: (ponteiro, quantidade, bytes por linha).
pub(crate) const DATABASE_TABLES: [(usize, usize, usize); 12] = [
    (G_CLUB_TABLE, G_CLUB_COUNT, 581), (G_NATION_TABLE, G_NATION_COUNT, 0x122), (G_OFFICIAL_TABLE, G_OFFICIAL_COUNT, 0x2b), (G_STADIUM_TABLE, G_STADIUM_COUNT, 0x4e),
    (G_PREFERENCES_TABLE, 0xae2370, 0x34), (G_NON_PLAYER_TABLE, G_NON_PLAYER_COUNT, 0x44), (G_STAFF_TABLE, G_STAFF_COUNT, 0x6e), (G_STAFF_COMP_TABLE, 0xae2388, 0x65),
    (G_STAFF_HISTORY_TABLE, G_STAFF_HISTORY_COUNT, 0x11), (G_CITY_TABLE, G_CITY_COUNT, 0x38), (G_CLUB_COMP_HISTORY_TABLE, G_CLUB_COMP_HISTORY_COUNT, 0x1a), (G_CLUB_COMP_TABLE, G_CLUB_COMP_COUNT, 0x6b),
];

/// Os campos de pessoa que, fora da faixa, abrem a caixa na `resolve_database_indexes`: (campo, teto, tabela, bytes, texto, linha).
pub(crate) const PERSON_RANGE_CHECK_FIELDS: [(usize, usize, usize, usize, usize, u32); 3] = [
    (0x61, G_PLAYER_DATA_COUNT, G_PLAYER_DATA_TABLE, 0x46, 0x9b60b4, 0x18f6), // player
    (0x65, 0xae2370, G_PREFERENCES_TABLE, 0x34, 0x9b6088, 0x1907), // preferences
    (0x69, G_NON_PLAYER_COUNT, G_NON_PLAYER_TABLE, 0x44, 0x9b605c, 0x1918), // non-player
];

/// `resolve_database_indexes(lenient)`: replaces every id field of the 12 tables with the record pointer (table + id ×
/// bytes). Called at load (load_database, with 0) and at save (save_database, after writing).
///
/// In the original's order and with its rules: negative → null; some with a "greater than the count" ceiling (an id
/// equal to the count passes), others "from the count on", others with no ceiling. Club: nation, divisions, stadiums,
/// colours, people and clubs (+0x53..+0xbb, inclusive ceiling; a log line in 0xde1f64 for high nation, last division
/// and stadium); squad `club::SQUAD` (50; with `leniente` = 0, from [`G_STAFF_COUNT`] on it becomes null, with a log
/// line above [`G_STAFF_COUNT`] + 0x52d), scouts, coaches, physios, directors, manager, chairman, assistant and the 20
/// selected (+0x1e0), with log lines. Then nations, referees, stadiums, preferences, non-players, people (player,
/// preferences and non-player out of range: log line, box and null), person competitions, people history, cities,
/// competition history and club competitions.
///
/// Fixed defects of the original: the club's high last division (`club::LAST_DIVISION`) zeroed
/// `club::RESERVE_DIVISION` (which later became competition 0) and stayed raw; the high neighbouring stadium
/// (`stadium::NEARBY_STADIUM`) zeroed the city (`stadium::CITY`) and stayed raw. Now the field itself becomes null. Does not read the target records nor
/// allocate.
/// Original: `resolve_database_indexes` (0x5315a0, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn resolve_database_indexes(leniente: u32) {
    let format: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_CRT_SPRINTF);
    let gi = |a: usize| read_i32(a);
    let rd = |a: usize| read_usize(a);
    let wr = |a: usize, v: usize| write_usize(a, v);
    let target = |base: usize, v: i32, size: usize| rd(base).wrapping_add((v as usize).wrapping_mul(size));
    // no cap: negative → null
    let a = |f: usize, base: usize, size: usize| {
        let v = gi(f);
        wr(f, if v < 0 { 0 } else { target(base, v, size) });
    };
    // inclusive ceiling: negative → null; above [ceiling] → Some(v), the caller decides; otherwise the record
    let b = |f: usize, ceiling: usize, base: usize, size: usize| -> Option<i32> {
        let v = gi(f);
        if v < 0 {
            wr(f, 0);
            None
        } else if v > gi(ceiling) {
            Some(v)
        } else {
            wr(f, target(base, v, size));
            None
        }
    };
    // exclusive ceiling: from [teto] up → Some(v), the caller decides; negative → null; otherwise the record
    let c = |f: usize, ceiling: usize, base: usize, size: usize| -> Option<i32> {
        let v = gi(f);
        if v >= gi(ceiling) {
            Some(v)
        } else {
            wr(f, if v < 0 { 0 } else { target(base, v, size) });
            None
        }
    };
    let rows = |count: usize, base: usize, size: usize, f: &dyn Fn(usize, i32)| {
        let mut i = 0i32;
        while i < gi(count) {
            f(rd(base) + i as usize * size, i);
            i += 1;
        }
    };
    rows(G_CLUB_COUNT, G_CLUB_TABLE, 581, &|e, i| {
        if let Some(v) = b(e + club::NATION, G_NATION_COUNT, G_NATION_TABLE, 0x122) {
            format(0xde1f64, 0x9b62b0, v);
            wr(e + club::NATION, 0);
        }
        if b(e + club::DIVISION, G_CLUB_COMP_COUNT, G_CLUB_COMP_TABLE, 0x6b).is_some() {
            wr(e + club::DIVISION, 0);
        }
        if let Some(v) = b(e + club::LAST_DIVISION, G_CLUB_COMP_COUNT, G_CLUB_COMP_TABLE, 0x6b) {
            format(0xde1f64, 0x9b6274, v);
            // fix (DEFEITOS_DO_ORIGINAL 0x5315a0): the original zeroes +0x60 (which then becomes competition 0) and
            // leaves +0x5b with the raw id; the field itself becomes null
            fixed!("0x5315a0", "club last division {} out of range: null", v);
            wr(e + club::LAST_DIVISION, 0);
        }
        if b(e + club::RESERVE_DIVISION, G_CLUB_COMP_COUNT, G_CLUB_COMP_TABLE, 0x6b).is_some() {
            wr(e + club::RESERVE_DIVISION, 0);
        }
        if let Some(v) = b(e + club::STADIUM, G_STADIUM_COUNT, G_STADIUM_TABLE, 0x4e) {
            format(0xde1f64, 0x9b6240, v);
            wr(e + club::STADIUM, 0);
        }
        for &(d, ceiling, base, size) in &[
            (0x6eusize, 0xae2358usize, G_STADIUM_TABLE, 0x4eusize),
            (0x83, 0xae2394, G_COLOUR_TABLE, 0x3a), (0x8b, 0xae2394, G_COLOUR_TABLE, 0x3a), (0x93, 0xae2394, G_COLOUR_TABLE, 0x3a),
            (0x87, 0xae2394, G_COLOUR_TABLE, 0x3a), (0x8f, 0xae2394, G_COLOUR_TABLE, 0x3a), (0x97, 0xae2394, G_COLOUR_TABLE, 0x3a),
            (0x9b, G_STAFF_COUNT, G_STAFF_TABLE, 0x6e), (0x9f, G_STAFF_COUNT, G_STAFF_TABLE, 0x6e), (0xa3, G_STAFF_COUNT, G_STAFF_TABLE, 0x6e),
            (0xa7, G_STAFF_COUNT, G_STAFF_TABLE, 0x6e), (0xab, G_STAFF_COUNT, G_STAFF_TABLE, 0x6e), (0xaf, G_STAFF_COUNT, G_STAFF_TABLE, 0x6e),
            (0xb3, G_CLUB_COUNT, G_CLUB_TABLE, 581), (0xb7, G_CLUB_COUNT, G_CLUB_TABLE, 581), (0xbb, G_CLUB_COUNT, G_CLUB_TABLE, 581),
        ] {
            if b(e + d, ceiling, base, size).is_some() {
                wr(e + d, 0);
            }
        }
        for j in 0..50 {
            let f = e + club::SQUAD + 4 * j;
            let v = gi(f);
            if leniente == 0 && v >= gi(G_STAFF_COUNT) { // the squad without the extra rows
                if v > gi(G_STAFF_COUNT) + 0x52d {
                    format(0xde1f64, 0x9b6218, i, v);
                }
                wr(f, 0);
            } else {
                wr(f, if v < 0 { 0 } else { target(G_STAFF_TABLE, v, 0x6e) });
            }
        }
        // scouts, coaches, physios, directors, coach, chairman, assistant, the 20 selected
        for &(d, k, texto) in &[(0x1b3usize, 7usize, 0x9b61f4usize), (0x19f, 5, 0x9b61d0), (0x1cf, 3, 0x9b61ac), (0xc3, 3, 0x9b6188),
            (0xcf, 1, 0x9b6164), (0xbf, 1, 0x9b6140), (0xd3, 1, 0x9b6110), (0x1e0, 20, 0x9b60dc)]
        {
            for j in 0..k {
                let f = e + d + 4 * j;
                if let Some(v) = c(f, G_STAFF_COUNT, G_STAFF_TABLE, 0x6e) {
                    format(0xde1f64, texto, i, v);
                    wr(f, 0);
                }
            }
        }
    });
    rows(G_NATION_COUNT, G_NATION_TABLE, 0x122, &|e, _| {
        for &(d, base, size) in &[(0x71usize, G_CONTINENT_TABLE, 0xc6usize), (0x7a, G_CITY_TABLE, 0x38), (0x80, G_STADIUM_TABLE, 0x4e),
            (0x90, G_COLOUR_TABLE, 0x3a), (0x98, G_COLOUR_TABLE, 0x3a), (0xa0, G_COLOUR_TABLE, 0x3a), (0x94, G_COLOUR_TABLE, 0x3a),
            (0x9c, G_COLOUR_TABLE, 0x3a), (0xa4, G_COLOUR_TABLE, 0x3a), (0x110, G_NATION_TABLE, 0x122), (0x114, G_NATION_TABLE, 0x122),
            (0x118, G_NATION_TABLE, 0x122)]
        {
            a(e + d, base, size);
        }
    });
    rows(G_OFFICIAL_COUNT, G_OFFICIAL_TABLE, 0x2b, &|e, _| {
        for &(d, base, size) in &[(4usize, G_FIRST_NAME_TABLE, 0x3cusize), (8, G_SECOND_NAME_TABLE, 0x3c), (0x16, G_NATION_TABLE, 0x122), (0x1a, G_CITY_TABLE, 0x38)] {
            a(e + d, base, size);
        }
    });
    rows(G_STADIUM_COUNT, G_STADIUM_TABLE, 0x4e, &|e, _| {
        if b(e + stadium::CITY, G_CITY_COUNT, G_CITY_TABLE, 0x38).is_some() {
            wr(e + stadium::CITY, 0);
        }
        if let Some(v) = b(e + stadium::NEARBY_STADIUM, G_STADIUM_COUNT, G_STADIUM_TABLE, 0x4e) {
            // fix (DEFEITOS_DO_ORIGINAL 0x5315a0): the original clears the city and leaves +0x48 with the raw id (the
            // save then reads [id] as an address); the field itself becomes null
            fixed!("0x5315a0", "stadium neighbour {} out of range: null", v);
            wr(e + stadium::NEARBY_STADIUM, 0);
        }
    });
    rows(0xae2370, G_PREFERENCES_TABLE, 0x34, &|e, _| {
        for d in (4..=0x18).step_by(4) {
            a(e + d, G_CLUB_TABLE, 581);
        }
        for d in (0x1c..=0x30).step_by(4) {
            a(e + d, G_STAFF_TABLE, 0x6e);
        }
    });
    rows(G_NON_PLAYER_COUNT, G_NON_PLAYER_TABLE, 0x44, &|e, _| {
        for d in (0x23..=0x3f).step_by(4) {
            if c(e + d, G_STAFF_COUNT, G_STAFF_TABLE, 0x6e).is_some() {
                wr(e + d, 0);
            }
        }
    });
    rows(G_STAFF_COUNT, G_STAFF_TABLE, 0x6e, &|e, i| {
        for &(d, base, size) in &[(4usize, G_FIRST_NAME_TABLE, 0x3cusize), (8, G_SECOND_NAME_TABLE, 0x3c), (0xc, G_COMMON_NAME_TABLE, 0x3c),
            (0x1a, G_NATION_TABLE, 0x122), (0x39, G_CLUB_TABLE, 581), (0x1e, G_NATION_TABLE, 0x122), (0x24, G_CLUB_TABLE, 581)]
        {
            a(e + d, base, size);
        }
        for &(d, ceiling, base, size, texto, row) in PERSON_RANGE_CHECK_FIELDS.iter() {
            if let Some(v) = c(e + d, ceiling, base, size) {
                format(0xde1f64, texto, i, v);
                database_error_box(row);
                wr(e + d, 0);
            }
        }
    });
    rows(0xae2388, G_STAFF_COMP_TABLE, 0x65, &|e, _| {
        for &(d, ceiling, base, size) in &[(0x53usize, 0xae234cusize, G_CONTINENT_TABLE, 0xc6usize), (0x57, G_NATION_COUNT, G_NATION_TABLE, 0x122),
            (0x5b, 0xae2394, G_COLOUR_TABLE, 0x3a), (0x5f, 0xae2394, G_COLOUR_TABLE, 0x3a)]
        {
            if c(e + d, ceiling, base, size).is_some() {
                wr(e + d, 0);
            }
        }
    });
    rows(G_STAFF_HISTORY_COUNT, G_STAFF_HISTORY_TABLE, 0x11, &|e, _| {
        a(e + 4, G_STAFF_TABLE, 0x6e);
        a(e + staff_history::CLUB, G_CLUB_TABLE, 581);
    });
    rows(G_CITY_COUNT, G_CITY_TABLE, 0x38, &|e, _| {
        a(e + city::NATION, G_NATION_TABLE, 0x122); // the city’s nation
    });
    rows(G_CLUB_COMP_HISTORY_COUNT, G_CLUB_COMP_HISTORY_TABLE, 0x1a, &|e, _| {
        a(e + 4, G_CLUB_COMP_TABLE, 0x6b);
        a(e + comp_history_row::CHAMPION, G_CLUB_TABLE, 581);
        a(e + comp_history_row::RUNNER_UP, G_CLUB_TABLE, 581);
        for &d in &[0x12usize, 0x16] {
            if b(e + d, G_CLUB_COUNT, G_CLUB_TABLE, 581).is_some() {
                wr(e + d, 0);
            }
        }
    });
    rows(G_CLUB_COMP_COUNT, G_CLUB_COMP_TABLE, 0x6b, &|e, _| {
        for &(d, base, size) in &[(0x5dusize, G_NATION_TABLE, 0x122usize), (0x59, G_CONTINENT_TABLE, 0xc6), (0x61, G_COLOUR_TABLE, 0x3a), (0x65, G_COLOUR_TABLE, 0x3a)] {
            a(e + d, base, size);
        }
    });
}

/// `database_sort_clubs_by_reputation(rebuild)`: called at creation, in load_game_data `load_game_data` (vector missing
/// from the save) and in the daily loop 0x5cccd0.
///
/// With `redo` (byte) ≠ 0, the vector [`G_CLUB_REPUTATION_ORDER`] receives the ids (+0) of the [`G_CLUB_COUNT`] clubs
/// in table order; then qsort (`exe::crt_qsort`) of the [`G_CLUB_COUNT`] ids with 0x540020 (by reputation).
/// Original: `database_sort_clubs_by_reputation` (0x53db40, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_sort_clubs_by_reputation(redo: u32) {
    let gi = |a: usize| read_i32(a);
    let rd = |a: usize| read_usize(a);
    if redo as u8 != 0 {
        let mut i = 0i32;
        while i < gi(G_CLUB_COUNT) {
            write_i32(rd(G_CLUB_REPUTATION_ORDER) + i as usize * 4, gi(rd(G_CLUB_TABLE) + i as usize * club::SIZE));
            i += 1;
        }
    }
    exe::crt_qsort(rd(G_CLUB_REPUTATION_ORDER), gi(G_CLUB_COUNT) as u32, 4, 0x540020); // all clubs by reputation
}

/// Frees a database table with GlobalFree when the database uses the shared block (G_DATABASE_SHARED_ALLOC_MODE), else
/// with CRT free.
pub(crate) unsafe fn free_database_table(table: usize) {
    if read_u32(G_DATABASE_SHARED_ALLOC_MODE) != 0 {
        let global_free: unsafe extern "system" fn(usize) -> usize = core::mem::transmute(read_usize(0x9670f4));
        global_free(table);
    } else {
        exe::crt_free(table);
    }
}

/// `database_free_staff_history_table()`: with the people history table ([`G_STAFF_HISTORY_TABLE`], 17 bytes) present,
/// frees it (`free_database_table`: 0x9670f4, GlobalFree in the shared database, or `exe::crt_free`, free, by the
/// database mode) and zeroes the pointer and the count [`G_STAFF_HISTORY_COUNT`].
///
/// TapeCall through PlayerStats::PlayerStats (0x7c0ccd): the history moves to `player stats history.tmp`. No stack
/// frame.
/// Original: `database_free_staff_history_table` (0x527ee0, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_free_staff_history_table() {
    let table = read_usize(G_STAFF_HISTORY_TABLE);
    if table == 0 {
        return;
    }
    covered!("database free people history");
    free_database_table(table);
    write_usize(G_STAFF_HISTORY_TABLE, 0);
    write_u32(G_STAFF_HISTORY_COUNT, 0);
}

/// Comparador: liberar duas vezes soltaria o mesmo bloco duas vezes.
// simplification: original only; the proof is the .qst (the table comes from the save) and the copy’s branch in Rust mode.

/// the same for the award (staff competition) history
/// Original: `database_free_staff_comp_history_table` (0x527f20, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_free_staff_comp_history_table() {
    let table = read_usize(G_STAFF_COMP_HISTORY_TABLE);
    if table == 0 {
        return;
    }
    covered!("database free award history");
    free_database_table(table);
    write_usize(G_STAFF_COMP_HISTORY_TABLE, 0);
    write_u32(G_STAFF_COMP_HISTORY_COUNT, 0);
}

/// Comparador: liberar duas vezes soltaria o mesmo bloco duas vezes.
// simplification: original only; the proof is the .qst (the table comes from the save) and the copy’s branch in Rust mode.

/// `database_grow_comp_history_table(n)`: `realloc` `exe::crt_realloc` of the competition history
/// ([`G_CLUB_COMP_HISTORY_TABLE`], 26 bytes) to [`G_CLUB_COMP_HISTORY_COUNT`] + `n` rows; out of memory returns 0 and
/// nothing changes.
///
/// Otherwise adds `n` to the count, stores the block, rebuilds the pointer to the national teams part
/// [`G_NATION_COMP_HISTORY_TABLE`] (from row [`G_NATION_COMP_HISTORY_COUNT`]) and clears the `n` new rows (+0 = the
/// row's index, the rest zero); returns 1. TapeCall through comp_util_add_history_record (0x4afd2c), at the end of a
/// competition. No stack frame.
/// Original: `database_grow_comp_history_table` (0x527f60, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_grow_comp_history_table(n: i32) -> u32 {
    covered!("database grow competition history");
    let total = (*(G_CLUB_COMP_HISTORY_COUNT as *const i32)).wrapping_add(n);
    let new = exe::crt_realloc(*(G_CLUB_COMP_HISTORY_TABLE as *const usize), (total as u32).wrapping_mul(26));
    if new == 0 {
        return 0;
    }
    *(G_CLUB_COMP_HISTORY_COUNT as *mut i32) = total;
    *(G_CLUB_COMP_HISTORY_TABLE as *mut usize) = new;
    let national_teams = total.wrapping_sub(*(G_NATION_COMP_HISTORY_COUNT as *const i32));
    *(G_NATION_COMP_HISTORY_TABLE as *mut usize) = new.wrapping_add((national_teams as usize).wrapping_mul(26));
    for k in 1..=n {
        let i = total.wrapping_sub(k);
        let row = new.wrapping_add((i as usize).wrapping_mul(26)) as *mut u8;
        core::ptr::write_bytes(row, 0, 26);
        core::ptr::write_unaligned(row as *mut i32, i); // the new row stores its own index
    }
    1
}

/// Comparer note: the `realloc` cannot be undone (growing twice would leave the table with 2n extra rows).
// simplification: original only; the proof is the .qst (the table goes into the save) and the copy’s branch in Rust mode.

/// qsort comparison of the club id vector (`database_sort_clubs_by_reputation`) by reputation, highest first.
///
/// By the reputation (+0x80, signed word) of the club ([`G_CLUB_TABLE`] + id × 581; id −1 or lower = reputation 0):
/// `a`'s lower than `b`'s: 1; higher: −1; equal: 0.
/// Original: `qsort comparator (club ids by reputation)` (0x540020, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn qsort_comparator_club_ids_by_reputation(a: usize, b: usize) -> i32 {
    let clubs = read_usize(G_CLUB_TABLE);
    let injury_word_0c = |p: usize| {
        let id = read_i32(p);
        if id > -1 { read_i16(clubs.wrapping_add((id as usize).wrapping_mul(581)).wrapping_add(0x80)) } else { 0 }
    };
    let (ra, rb) = (injury_word_0c(a), injury_word_0c(b));
    if ra < rb {
        1 // the lowest reputation afterwards
    } else if ra > rb {
        -1
    } else {
        0
    }
}

/// qsort comparison of squads (the trim of the joint A+B squad at `database_trim_senior_and_b_team_squads` and the MLS
/// all-star selections at `exe::usamlsallstars_select_squads`): person pointers.
///
/// A null person goes last (a null and b not: 1; a not and b null: −1; both: 0); then by the player's word
/// `current_reputation()` (person `player()`; no player, 0), highest first (b − a).
/// Original: `qsort comparator (squad by player +0xb)` (0x5402f0, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn qsort_comparator_squad_by_player_0xb(a: usize, b: usize) -> i32 {
    let pa = read_usize(a);
    let pb = read_usize(b);
    if pa == 0 {
        return (pb != 0) as i32;
    }
    if pb == 0 {
        return -1;
    }
    let ability = |p: Staff| {
        let j = p.player();
        if !j.is_null() { j.current_reputation() } else { 0 }
    };
    ability(Staff(pb)) as i32 - ability(Staff(pa)) as i32 // the largest first
}

/// qsort comparison of the squad in the team strength (club_squad_strength_band `club_squad_strength_band`): person
/// pointers.
///
/// No person or no player record (`player()`) in `a`: 1 (even if `b` is the same); in `b`: −1; then by current ability
/// (`current_ability()`, signed word) and, when tied, by the word `current_reputation()`, highest first (b − a).
/// Original: `compare_staff_by_player_ability_desc` (0x549c30, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn compare_staff_by_player_ability_desc(a: usize, b: usize) -> i32 {
    let player = |p: usize| {
        let s = Staff(read_usize(p));
        if s.is_null() { 0 } else { s.player().addr() }
    };
    let ja = PlayerSheet(player(a));
    if ja.is_null() {
        return 1;
    }
    let jb = PlayerSheet(player(b));
    if jb.is_null() {
        return -1;
    }
    if (ja.current_ability() as i32) != (jb.current_ability() as i32) {
        (jb.current_ability() as i32) - (ja.current_ability() as i32) // the highest current ability first
    } else {
        (jb.current_reputation() as i32) - (ja.current_reputation() as i32)
    }
}

/// Calls TRAINING_MANAGER remove_or_restore_training_progress on G_TRAINING_MANAGER for the person (devolver 0 removes,
/// 1 restores); nothing without a manager.
pub(crate) unsafe fn remove_or_restore_training(person: Staff, devolver: u32) {
    let manager = read_usize(G_TRAINING_MANAGER);
    if manager != 0 {
        exe::training_manager_remove_or_restore_training_progress(manager, person, devolver);
    }
}

/// Subtracts the mean of the player's signed bytes +0x2a and +0x3a from both (common tail of `staff_normalise_player_attributes`/`staff_normalise_player_physical_attributes`).
pub(crate) unsafe fn subtract_mean_2a_3a(player: PlayerSheet) {
    let (a, b) = ((player.addr() + player_sheet::HANDLING) as *mut u8, (player.addr() + player_sheet::REFLEXES) as *mut u8);
    let average = ((*a as i8 as i32 + *b as i8 as i32) / 2) as u8;
    *a = (*a).wrapping_sub(average);
    *b = (*b).wrapping_sub(average);
}

/// The shared rebalancing of `staff_normalise_player_attributes` and `staff_normalise_player_physical_attributes` over the player's attribute vector (`database_player_to_attribute_vector`: signed word + weight
/// per cell), on cells from `inicio` (end of the sides + 2) up to before `fim` (end of the weighted ones), excluding
/// those in `pular`.
///
/// Two passes: (1) limit 30, +5 per round, up to 12 cells with |value| ≤ limit (marked); the one with the highest value
/// outside the limit is also marked; (2) adds `alvo` − average to the marked ones (clamped to −125..125); in the 1st
/// pass, with the player's +0xf < 15, the unmarked positive ones go into the excess (cells 0x11 and 0x12 via
/// `excesso`), the rest are marked; with cell 0 < 15, those of weight 1 become −120; (3) with more than one in the
/// excess and sum > 85, takes (sum − 85) / count from the unmarked ones (minimum 0).
///
/// The original's frame is not read uninitialised: the cells of the range all come from `database_player_to_attribute_vector`.
pub(crate) unsafe fn rebalance_attr_vector(v: *mut u8, start: i8, end: i8, player: PlayerSheet, target: i32, skip: &[i8],
                                        excesso: impl Fn(i16) -> i32) {
    let w = |i: i8| core::ptr::read_unaligned(v.add(3 * i as usize) as *const i16);
    let pw = |i: i8, x: i16| core::ptr::write_unaligned(v.add(3 * i as usize) as *mut i16, x);
    let weight = |i: i8| *v.add(3 * i as usize + 2);
    let away = |c: i8| skip.contains(&c);
    let jovem = player.goalkeeper() < 0xf;
    let mut mark = [0u32; 64];
    for step_towards in 0..2 {
        let (mut quantas, mut soma) = (0i32, 0i32);
        let mut limit = 0x1ei32;
        let (mut total, mut n, mut melhor);
        loop {
            total = 0i32;
            n = 0i8;
            melhor = -1i8;
            if start < end {
                let mut c = start;
                while c < end {
                    if !away(c) {
                        let x = w(c);
                        if (x as i32).abs() <= limit as i16 as i32 {
                            total = total.wrapping_add(x as i32);
                            n = n.wrapping_add(1);
                            mark[c as usize] = 1;
                        } else {
                            mark[c as usize] = 0;
                            if melhor == -1 || x > w(melhor) {
                                melhor = c;
                            }
                        }
                    }
                    c += 1;
                }
                if n >= 12 {
                    break;
                }
            }
            // simplification: with inicio >= fim (or fewer than 12 cells) the original runs forever; the copy too
            limit += 5;
        }
        if melhor > -1 {
            mark[melhor as usize] = 1;
        }
        let delta = target.wrapping_sub(total / n as i32) as i16;
        let mut c = start;
        while c < end {
            if !away(c) && c != melhor {
                if mark[c as usize] == 1 {
                    pw(c, w(c).wrapping_add(delta).clamp(-0x7d, 0x7d));
                } else if step_towards == 0 && w(c) > 0 && jovem {
                    quantas += 1;
                    soma = soma.wrapping_add(if c == 0x11 || c == 0x12 { excesso(w(c)) } else { w(c) as i32 });
                } else {
                    mark[c as usize] = 1;
                }
                if w(0) < 0xf && weight(c) == 1 {
                    pw(c, -0x78);
                }
            }
            c += 1;
        }
        if quantas > 1 && soma > 0x55 {
            let remove = ((soma - 0x55) / quantas) as i16;
            let mut c = start;
            while c < end {
                if !away(c) && mark[c as usize] != 1 {
                    let x = w(c).wrapping_sub(remove);
                    pw(c, if x < 0 { 0 } else { x });
                }
                c += 1;
            }
        }
    }
}

/// Fills the player's attribute vector (`database_player_to_attribute_vector`) and returns the group ends (sides end, weighted end).
pub(crate) unsafe fn player_attr_vector(player: PlayerSheet, person: Staff, v: *mut u8) -> (u8, u8) {
    let (mut lados, mut posicoes, mut ponderados) = (0u8, 0u8, 0u8);
    exe::database_player_to_attribute_vector(player, person, v as usize, &mut lados, &mut posicoes, &mut ponderados);
    (lados, ponderados)
}

/// `staff_normalise_player_physical_attributes(person)`: lowers the physical attributes above the current ability and
/// rebalances the attribute vector.
///
/// With the player record (person `player()`): removes the training progress (`remove_or_restore_training`); cut =
/// (ability `current_ability()` / 2 − ftol(weighted sum of the physical attributes × [0x969528]) + 0x37) / 2, the sum
/// with the .rdata constants (`player_sheet::PLAYER_PACE`, `player_sheet::LEADERSHIP`, `player_sheet::JUMPING`,
/// `player_sheet::ACCELERATION`, `player_sheet::TEAMWORK`, `player_sheet::TECHNIQUE`, the lower of
/// `player_sheet::RIGHT_FOOT`/`player_sheet::LEFT_FOOT`, plus `player_sheet::WORK_RATE`); cut < −14: adds max(cut / 15,
/// −2) to +0x1b, +0x36, +0x40 and +0x44 (at least 1); target = cut − 20 − min((`PLAYER_PACE` × `ACCELERATION`) / 2 −
/// ability, 25) when it exceeds the ability, clamped to −40..0; vector (0xff81/0x81) through `player_attr_vector`,
/// `rebalance_attr_vector` without cells 0x18 and 0x1e (0x11/0x12 count double), back through
/// `exe::database_attribute_vector_to_player`; player `goalkeeper()` = 20: removes the averages of +0x2a/+0x3a
/// (`subtract_mean_2a_3a`) and the third of `player_sheet::ANTICIPATION`, `player_sheet::DECISIONS`,
/// `player_sheet::POSITIONING` (pair and trio averages); restores the training progress.
/// Original: `staff_normalise_player_physical_attributes` (0x538ec0, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn staff_normalise_player_physical_attributes(person: usize) {
    let person = Staff(person);
    if person.is_null() {
        return;
    }
    let player = person.player();
    if player.is_null() {
        return;
    }
    remove_or_restore_training(person, 0);
    let b = |d: usize| read_i8(player.addr() + d) as i32;
    let f = |x: i32, k: usize| ftol(x as f64 * read_f64(k));
    let smaller = b(player_sheet::RIGHT_FOOT).min(b(player_sheet::LEFT_FOOT));
    let t = f(b(player_sheet::PLAYER_PACE), 0x968940) - f(b(player_sheet::LEADERSHIP), 0x969548) - f(b(player_sheet::JUMPING), 0x969540) - f(b(player_sheet::ACCELERATION), 0x969538)
        + (f(b(player_sheet::TEAMWORK), 0x9689b0) - f(b(player_sheet::TECHNIQUE), 0x969548) - f(smaller, 0x969530)) + b(player_sheet::WORK_RATE);
    let ability = player.current_ability();
    let cut = (ability as i32 / 2 - f(t, 0x969528) + 0x37) / 2;
    if cut < -14 {
        let d = (cut / 15).max(-2);
        for off in [0x1b, 0x36, 0x40, 0x44] {
            let x = d + b(off);
            write_u8(player.addr() + off, if x < 1 { 1 } else { x as u8 });
        }
    }
    let mut s = cut - 0x14;
    let produto = ((b(player_sheet::PLAYER_PACE) * b(player_sheet::ACCELERATION)) / 2) as i16;
    if produto > ability {
        s -= (produto as i32 - ability as i32).min(0x19);
    }
    let target = if s < -40 { -40 } else if s > 0 { 0 } else { s }; // physical target
    let mut array = [0u8; 63 * 3];
    for c in array.chunks_exact_mut(3) {
        c.copy_from_slice(&[0x81, 0xff, 0x81]);
    }
    let v = array.as_mut_ptr();
    let (lados, ponderados) = player_attr_vector(player, person, v);
    rebalance_attr_vector(v, (lados as i8).wrapping_add(2), ponderados as i8, player, target, &[0x1e, 0x18],
        |x| 2 * x as i32);
    (exe::database_attribute_vector_to_player(player, person, v as usize) as u32);
    if player.goalkeeper() == 0x14 {
        subtract_mean_2a_3a(player);
        let third = ((b(player_sheet::ANTICIPATION) + b(player_sheet::DECISIONS) + b(player_sheet::POSITIONING)) / 3) as u8;
        for off in [0x1e, 0x39, 0x24] {
            write_u8(player.addr() + off, read_u8(player.addr() + off).wrapping_sub(third));
        }
    }
    remove_or_restore_training(person, 1);
}

/// A second name (60-byte row in [`G_SECOND_NAME_TABLE`]) by weight.
///
/// A nation with more than 10 second names (`nation_name_index` `nation_name_index::SECOND_NAME_COUNT`): 3 draws in its
/// range (from `nation_name_index::SECOND_NAME_START`), the one with the highest weight is kept (`names::WEIGHT`,
/// signed; starts at −1, and row 0 if none passes). No nation or up to 10: a draw over the whole table ([0xae239c], at
/// most 0x7fff). Only the CRT rand() (`scaled_crt_rand`). TapeCall through OfficialsManager::add_random_officials
/// (0x79c6b4), when creating the referees of a new game.
/// Original: `database_pick_second_name_by_weight` (0x53a0e0, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_pick_second_name_by_weight(nation: usize) -> usize {
    let row = |i: i32| read_usize(G_SECOND_NAME_TABLE).wrapping_add((i as usize).wrapping_mul(60));
    if nation != 0 {
        let e = nation_name_index(nation);
        let how_many = read_i32(e + nation_name_index::SECOND_NAME_COUNT);
        if how_many > 0xa {
            let start = read_i32(e + nation_name_index::SECOND_NAME_START);
            let (mut melhor, mut escolhido) = (-1i8, 0i32);
            for _ in 0..3 { // 3 weighted draws
                let i = scaled_crt_rand(how_many).wrapping_add(start);
                let weight = read_i8(row(i) + names::WEIGHT);
                if weight > melhor {
                    melhor = weight;
                    escolhido = i;
                }
            }
            return row(escolhido); // the second name with the highest weight
        }
    }
    row(scaled_crt_rand(name_count_capped(0xae239c)))
}

/// `staff_normalise_player_attributes(person)`: rebalances the player's attribute vector with target −20.
///
/// With the player record (person `player()`): removes the training progress (`remove_or_restore_training`), builds the
/// vector through `player_attr_vector` (without pre-filling: the cells used all come from it), `rebalance_attr_vector`
/// with target −20 in all cells of the range (12 cells within the limit, excess above 85 spread; 0x11/0x12 count
/// ftol(value × `rdata::F64_1_75`)), back through `exe::database_attribute_vector_to_player`; player `goalkeeper()` ≥
/// 15: removes the averages of +0x2a/+0x3a (`subtract_mean_2a_3a`); restores the training progress.
///
/// Runs at creation (after `staff_normalise_player_physical_attributes`), at load and in training.
/// Original: `staff_normalise_player_attributes` (0x538bc0, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn staff_normalise_player_attributes(person: usize) {
    let person = Staff(person);
    if person.is_null() {
        return;
    }
    let player = person.player();
    if player.is_null() {
        return;
    }
    remove_or_restore_training(person, 0);
    let mut array = [0u8; 63 * 3];
    let v = array.as_mut_ptr();
    let (lados, ponderados) = player_attr_vector(player, person, v);
    rebalance_attr_vector(v, (lados as i8).wrapping_add(2), ponderados as i8, player, -20, &[],
        |x| ftol(x as f64 * read_f64(rdata::F64_1_75)));
    (exe::database_attribute_vector_to_player(player, person, v as usize) as u32);
    if player.goalkeeper() >= 0xf {
        subtract_mean_2a_3a(player);
    }
    remove_or_restore_training(person, 1);
}

/// Competition record (107 bytes) in club_comp.dat / nation_comp.dat version 1 (104 in the file): `(deslocamento,
/// tamanho, quantos)` in file order.
///
/// Gaps at +0x37 and +0x52; size 0 = the reputation in one byte, u16 at +0x69.
pub(crate) const COMPETITION_V1_LAYOUT: [(usize, u32, usize); 7] = [(0, 4, 1), (4, 0x33, 1), (0x38, 0x1a, 1), (0x53, 4, 1), (0x57, 1, 2), (0x59, 4, 4), (0x69, 0, 1)];

/// Comparer: with `fread` (use_zip = 0), the original routine reads, the file is rewound (`fseek` `exe::crt_fseek` to the
/// position from `ftell` `exe::crt_ftell`) and the Rust routine reads again; it compares the records, the answer and where the
/// file stopped.
// simplification: with zread (the container) original only; the save is version 2 and does not get here.

/// the nation's name, or its English one from eng.lng (109-byte rows, by id) when another language is loaded
/// Original: `nation_get_english_name` (0x5453f0, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn nation_get_english_name(nation: usize) -> usize {
    let language = read_u32(G_DATABASE_NAMES_LANGUAGE);
    if language == 0 || language == 1 {
        return nation.wrapping_add(4); // language 0 or 1 (nation)
    }
    let t = english_name_tables();
    if t == 0 {
        return 0;
    }
    let id = read_i32(nation);
    read_usize(t + english_name_tables::NATION_ROWS).wrapping_add((id as usize).wrapping_mul(109))
}

/// `club_get_english_short_name(club)`: the club's short name, or its English one from eng.lng when another language is
/// loaded.
///
/// Language ([`G_DATABASE_NAMES_LANGUAGE`]) 0 or 1: its own short name (+0x38). Otherwise the eng.lng table
/// ([`G_ENGLISH_NAME_TABLES`], 79-byte rows from `english_name_tables::CLUB_ROWS`, the short name at +0x34 of the row):
/// through the id map [`G_CLUB_ENGLISH_NAME_INDEX_TABLE`] if present, otherwise by id if < the count (+0), otherwise 0.
/// Original: `club_get_english_short_name` (0x545770, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn club_get_english_short_name(club: usize) -> usize {
    let language = read_u32(G_DATABASE_NAMES_LANGUAGE);
    if language == 0 || language == 1 {
        return club.wrapping_add(0x38);
    }
    let t = english_name_tables();
    if t == 0 {
        return 0;
    }
    let rows = read_usize(t + english_name_tables::CLUB_ROWS);
    let id = read_i32(club);
    let map = read_usize(G_CLUB_ENGLISH_NAME_INDEX_TABLE);
    let i = if map != 0 {
        read_i32(map.wrapping_add((id as usize).wrapping_mul(4)))
    } else if id < read_i32(t) {
        id
    } else {
        return 0;
    };
    rows.wrapping_add((i as usize).wrapping_mul(79)).wrapping_add(0x34) // short name in the row
}

/// Self-test (`CM_AUTOTESTE=1`, comparison mode) of three routines that neither the career nor the save goes through
/// (the database is version 2; the test game is in English).
///
/// (1) The competitions converter: 64 cases with fixed seeds, from 1 to 6 records, a temporary file
/// (`autoteste_banco_v1c.tmp` in the game folder, deleted at the end) with random bytes (1 in 4 all zeros), whole (1 in
/// 3) or cut at a random point, with the buffer starting random.
///
/// (2) The English names: 256 cases with language 0, 1, 2, 3 or 13 and a fake `eng.lng` table (never null: the first
/// use would load the real file), with and without the id map, ids from −2 to 11 (in the map, from 0 to 7); the globals
/// are restored at the end.
pub unsafe fn autoteste_dbj_2() {
    const ARQ: &str = "autoteste_banco_v1c.tmp";
    let fopen: unsafe extern "C" fn(usize, usize) -> usize = core::mem::transmute(FN_CRT_FOPEN);
    let fclose: unsafe extern "C" fn(usize) -> i32 = core::mem::transmute(FN_CRT_FCLOSE);
    let (t0, d0) = SCOREBOARD.counts();
    let mut s = TestRng(0x5631_4442_4a32);
    let v1: usize = COMPETITION_V1_LAYOUT.iter().map(|&(_, t, q)| t.max(1) as usize * q).sum();
    for caso in 0..64u64 {
        let n = 1 + (s.next_u64() % 6) as usize;
        let total = n * v1;
        let corte = if caso % 3 == 0 { total } else { (s.next_u64() % (total as u64 + 1)) as usize };
        let bytes: Vec<u8> = (0..corte).map(|_| if caso % 4 == 1 { 0 } else { s.next_u64() as u8 }).collect();
        if std::fs::write(ARQ, &bytes).is_err() {
            continue;
        }
        let f = fopen(b"autoteste_banco_v1c.tmp\0".as_ptr() as usize, b"rb\0".as_ptr() as usize);
        if f == 0 {
            continue;
        }
        let mut buf: Vec<u8> = (0..n * 107).map(|_| s.next_u64() as u8).collect();
        compare_db_files_read_comps_v1(f, 0, buf.as_mut_ptr() as usize, n as u32);
        fclose(f);
    }
    let _ = std::fs::remove_file(ARQ);
    let globais = [0x9b5984usize, G_ENGLISH_NAME_TABLES, G_CLUB_ENGLISH_NAME_INDEX_TABLE];
    let antes: Vec<usize> = globais.iter().map(|&a| *(a as *const usize)).collect();
    let mut tabela = [0usize; 16]; // the eng.lng table (new 0x40): +0 how many clubs, +0x20 clubs, +0x2c nations
    let mut mapa = [0i32; 8];
    let mut record = [0u8; 0x40];
    for _ in 0..256 {
        let z = s.next_u64();
        *(G_DATABASE_NAMES_LANGUAGE as *mut u32) = [0u32, 1, 2, 3, 13][(z % 5) as usize];
        tabela[0] = ((z >> 4) % 10) as usize;
        tabela[8] = 0x1000_0000 + ((z >> 8) as usize & 0xffff0);
        tabela[11] = 0x2000_0000 + ((z >> 24) as usize & 0xffff0);
        *(G_ENGLISH_NAME_TABLES as *mut usize) = tabela.as_mut_ptr() as usize;
        for (k, m) in mapa.iter_mut().enumerate() {
            *m = ((z >> (40 + k)) % 9) as i32 - 1;
        }
        let com_mapa = (z >> 50) % 2 == 0;
        *(G_CLUB_ENGLISH_NAME_INDEX_TABLE as *mut usize) = if com_mapa { mapa.as_ptr() as usize } else { 0 };
        let id = if com_mapa { ((z >> 52) % 8) as i32 } else { ((z >> 52) % 14) as i32 - 2 };
        *(record.as_mut_ptr() as *mut i32) = id;
        compare_nation_get_english_name(record.as_ptr() as usize);
        compare_club_get_english_short_name(record.as_ptr() as usize);
    }
    for (i, &a) in globais.iter().enumerate() {
        *(a as *mut usize) = antes[i];
    }
    let (t1, d1) = SCOREBOARD.counts();
    linha(&format!("database v1 and English names: SELFTEST {} cases, {} divergences", t1 - t0, d1 - d0));
}

/// `database_trim_senior_and_b_team_squads()`: flags every club that has a partner team and trims each joint senior+B
/// squad to 48. Called once at creation (create_game 0x8282f1).
///
/// In each club, the flag `club::HAS_LINKED_CLUB` = has a partner (`FN_CLUB_GET_LINKED_B_TEAM` with 0) and the partner
/// has a nation (`nation()`). In the A team (`is_a`): the joint A+B squad (`exe::database_collect_club_squad` with
/// double: 100 pointers) in reputation order (qsort `exe::crt_qsort` with 0x5402f0); from the back to the front, while
/// the joint squad has more than 48, removes the person from her club (`exe::database_remove_staff_from_club` with the
/// club `staff::CLUB_JOB`, no date, detaching the person, not as a player), skipping the goalkeepers (player `player()`
/// with `goalkeeper()` ≥ 15, signed byte) while 3 or fewer remain.
///
/// Signed 8-bit counters, like the original's. No draw; the local `is_a` is only read when `FN_CLUB_GET_LINKED_B_TEAM`
/// returns a partner (and then it was written).
/// Original: `database_trim_senior_and_b_team_squads` (0x541e60, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_trim_senior_and_b_team_squads() {
    let partner: unsafe extern "C" fn(usize, *mut u32, u32) -> usize = core::mem::transmute(FN_CLUB_GET_LINKED_B_TEAM);
    let _rd = |a: usize| read_usize(a);
    let goalkeeper = |q: Staff| {
        let j = q.player();
        !j.is_null() && j.goalkeeper() >= 0xf
    };
    let mut club = read_usize(G_CLUB_TABLE);
    let mut i = 0i32;
    while i < read_i32(G_CLUB_COUNT) {
        let mut eh_a = 0u32;
        let p = Club(partner(club, &mut eh_a, 0));
        if p.is_null() || p.nation().addr() == 0 {
            write_u8(club + club::HAS_LINKED_CLUB, 0);
        } else {
            write_u8(club + club::HAS_LINKED_CLUB, 1);
            if eh_a != 0 {
                let mut v = [0usize; 100];
                exe::database_collect_club_squad(club, v.as_mut_ptr(), 1);
                exe::crt_qsort(v.as_mut_ptr() as usize, 100, 4, 0x5402f0);
                let (mut total, mut goleiros) = (0i8, 0i8);
                for &q in v.iter() {
                    if q != 0 {
                        total += 1;
                        if goalkeeper(Staff(q)) {
                            goleiros += 1;
                        }
                    }
                }
                let mut k = 99i8;
                while k >= 0 && total > if on(Opt::BTeams50Players) { 50 } else { 48 } { // the combined squad at 48
                    let q = v[k as usize];
                    if q != 0 {
                        let g = goalkeeper(Staff(q));
                        if !(g && goleiros < 3) {
                            if g {
                                goleiros -= 1;
                            }
                            exe::database_remove_staff_from_club(read_usize(q + staff::CLUB_JOB), q, 0, 1, 0);
                            total -= 1;
                        }
                    }
                    k -= 1;
                }
            }
        }
        i += 1;
        club += club::SIZE;
    }
}

/// `database_merge_b_team_staff()`: for every senior team with a B team, trims the B squad and moves the B backroom
/// staff to the senior club. Called once at creation (create_game 0x8283d9).
///
/// For each A team with a B partner (`exe::club_get_linked_b_team` with 1, which requires the `club::HAS_LINKED_CLUB`
/// flag from `database_trim_senior_and_b_team_squads`): counts the valid people (non-null pointer and id <
/// [`G_STAFF_COUNT`]) of the A squad (+0xd7, 50), sorts the B squad (`club::SQUAD`, qsort `exe::crt_qsort` with
/// 0x540130) and removes from B those beyond 50 in the joint total.
///
/// Then, in slots +0x19f (5, job 8), +0x1b3 (7, job 9) and +0x1cf (3, job 10): each valid person of B leaves it
/// (`exe::database_remove_staff_from_club`) and, while A has room, joins A (`exe::database_add_staff_to_club` with the
/// game date `G_CURRENT_DATE`, writing into the person). Manager (`club::MANAGER`, `manager()`): with both, B's just
/// leaves; only B's: leaves and joins A with his job (`job_for_club()`, read after leaving; the original pushes the
/// byte with garbage above it, and `exe::database_add_staff_to_club` uses only the byte), no date. Assistant
/// (`club::ASSISTANT_MANAGER`, `assistant_manager()`): with both, B's leaves. No draw.
/// Original: `database_merge_b_team_staff` (0x544970, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_merge_b_team_staff() {
    let rd = |a: usize| read_usize(a);
    let valid = |p: usize| p != 0 && *(p as *const i32) < read_i32(G_STAFF_COUNT);
    let contar = |c: usize, d: usize, k: usize| (0..k).filter(|&j| valid(rd(c + d + 4 * j))).count() as i32;
    let mut club = read_usize(G_CLUB_TABLE);
    let mut i = 0i32;
    while i < read_i32(G_CLUB_COUNT) {
        let mut eh_a = 0u32;
        let b = Club(exe::club_get_linked_b_team(club, &mut eh_a, 1));
        if !b.is_null() && eh_a != 0 {
            let mut n = contar(club, 0xd7, 50);
            exe::crt_qsort(b.addr() + club::SQUAD, 50, 4, 0x540130);
            for j in 0..50 {
                let p = rd(b.addr() + club::SQUAD + 4 * j);
                if valid(p) {
                    n += 1;
                    if n > 50 {
                        exe::database_remove_staff_from_club(b, p, 0, 1, 0);
                    }
                }
            }
            for &(d, k, cargo) in &[(0x19fusize, 5usize, 8u32), (0x1b3, 7, 9), (0x1cf, 3, 10)] {
                let mut n = contar(club, d, k);
                for j in 0..k {
                    let p = rd(b.addr() + d + 4 * j);
                    if valid(p) {
                        exe::database_remove_staff_from_club(b, p, 0, 1, 0);
                        if n < k as i32 { // the B team’s staff go to the A team
                            n += 1;
                            exe::database_add_staff_to_club(club, p, cargo, G_CURRENT_DATE, 1, 0);
                        }
                    }
                }
            }
            let tb = b.manager();
            if read_usize(club + club::MANAGER) != 0 && !tb.is_null() {
                exe::database_remove_staff_from_club(b, tb, 0, 1, 0);
            } else if !tb.is_null() {
                exe::database_remove_staff_from_club(b, tb, 0, 1, 0);
                exe::database_add_staff_to_club(club, tb, tb.job_for_club() as u32, 0, 1, 0);
            }
            if read_usize(club + club::ASSISTANT_MANAGER) != 0 && b.assistant_manager() != 0 {
                exe::database_remove_staff_from_club(b, b.assistant_manager(), 0, 1, 0);
            }
        }
        i += 1;
        club += club::SIZE;
    }
}

/// `database_build_nation_name_index()`: allocates and builds the per-nation index of the first, second and common name
/// tables. Called at creation (create_game 0x82836c) and when loading the game.
///
/// Allocates (malloc `exe::crt_malloc`) [`G_NATION_COUNT`] entries of 0x24 bytes in [`G_NATION_NAME_INDEX_TABLE`]:
/// first row (+0, +4, +8 = −1), weight total (+0xc, +0x10, +0x14 = 0) and count (+0x18, +0x1c, +0x20 = 0) of the first,
/// second and common names. Walks (`fill_nation_name_index`) the second names ([`G_SECOND_NAME_TABLE`], [0xae239c]),
/// the first names ([`G_FIRST_NAME_TABLE`], [0xae2398]) and the common names ([`G_COMMON_NAME_TABLE`],
/// [`G_COMMON_NAME_COUNT`]), 60-byte rows with the nation at `names::NATION` (0..[`G_NATION_COUNT`]) and the weight at
/// `names::WEIGHT` (signed byte): consecutive rows of the same nation form a group, written into the entry of the
/// nation's id (+0) when the nation changes.
///
/// Fixed defects of the original: the last group of each table was not written, and a nation with rows in two places
/// kept the last stretch (now the longest). Out of memory: the error box `Database.cpp 11343` and the
/// game exits.
/// Original: `database_build_nation_name_index` (0x539750, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_build_nation_name_index() {
    let nations = read_i32(G_NATION_COUNT);
    let t = exe::crt_malloc((nations as u32).wrapping_mul(0x24));
    write_usize(G_NATION_NAME_INDEX_TABLE, t);
    if t == 0 {
        database_fatal_error(0x2c4f);
    }
    fill_nation_name_index(t);
}

/// Body of `database_build_nation_name_index`: resets the per-nation name index table and, for the first/second/common name tables, records each
/// nation's first row, weight sum and count.
pub(crate) unsafe fn fill_nation_name_index(t: usize) {
    let mut k = 0i32;
    while k < read_i32(G_NATION_COUNT) {
        let e = t + k as usize * 0x24;
        for &(d, v) in &[(0usize, -1i32), (4, -1), (8, -1), (0xc, 0), (0x10, 0), (0x14, 0), (0x18, 0), (0x1c, 0), (0x20, 0)] {
            write_i32(e + d, v);
        }
        k += 1;
    }
    // (count, table, +first row, +sum of weights, +count), in the original’s order
    for &(qtd, tabela, d_inicio, d_soma, d_quantos) in &[
        (0xae239cusize, G_SECOND_NAME_TABLE, 4usize, 0x10usize, 0x1cusize),
        (0xae2398, G_FIRST_NAME_TABLE, 0, 0xc, 0x18),
        (G_COMMON_NAME_COUNT, G_COMMON_NAME_TABLE, 8, 0x14, 0x20),
    ] {
        let (mut atual, mut inicio, mut soma, mut how_many) = (0usize, -1i32, 0i32, 0i32);
        // fix (DEFEITOS_DO_ORIGINAL 0x539750, and the cm0102-bosman-edition row of 0x539750): the group is written
        // only when it is the nation's longest stretch (a nation with rows in two places kept the last one), and the
        // last group of the table is written too (the original never wrote it)
        let write_group = |atual: usize, inicio: i32, soma: i32, how_many: i32, last: bool| {
            let id = read_i32(atual);
            let e = read_usize(G_NATION_NAME_INDEX_TABLE).wrapping_add(id.wrapping_mul(0x24) as usize);
            let before = read_i32(e + d_quantos);
            if before >= how_many {
                fixed!("0x539750", "nation {} keeps its longest name stretch ({} rows, not {})", id, before, how_many);
                return;
            }
            if before > 0 || last {
                fixed!("0x539750", "nation {} name stretch of {} rows written{}", id, how_many, if last { " (the last group)" } else { "" });
            }
            write_i32(e + d_soma, soma);
            write_i32(e + d_inicio, inicio);
            write_i32(e + d_quantos, how_many); // group size
        };
        let mut l = 0i32;
        while l < read_i32(qtd) {
            let row = read_usize(tabela) + l as usize * 0x3c;
            let nation = read_i32(row + names::NATION);
            if nation > -1 && nation < read_i32(G_NATION_COUNT) {
                let record = read_usize(G_NATION_TABLE).wrapping_add((nation as usize).wrapping_mul(nation::SIZE));
                let weight = read_i8(row + names::WEIGHT) as i32;
                if atual == record {
                    soma = soma.wrapping_add(weight);
                    how_many += 1;
                } else {
                    if atual != 0 {
                        write_group(atual, inicio, soma, how_many, false);
                    }
                    inicio = l;
                    how_many = 1;
                    atual = record;
                    soma = weight;
                }
            }
            l += 1;
        }
        if atual != 0 {
            write_group(atual, inicio, soma, how_many, true);
        }
    }
}

/// The regions compared by the comparers of `database_trim_senior_and_b_team_squads` and `database_merge_b_team_staff`.
///
/// The whole club table (581 bytes per row: everyone's +0x244 mark and the pairs' slots) and the persons (110 bytes) in
/// the slots of the A and B clubs of the `exe::club_get_linked_b_team` pairs, the only ones the two routines remove, add or switch off
/// (`database_remove_staff_from_club` and `database_add_staff_to_club` only touch the club and the person).
pub(crate) unsafe fn ab_team_regions() -> Vec<(usize, usize)> {
    let table = read_usize(G_CLUB_TABLE);
    let n = read_i32(G_CLUB_COUNT);
    let mut regions = vec![(table, n.max(0) as usize * 581)];
    let mut persons = Vec::new();
    for &(a, b) in A_B_CLUB_PAIRS.iter() {
        for g in [a, b] {
            let row = read_i32(g);
            if row < 0 || row >= n {
                continue;
            }
            let c = table + row as usize * 581;
            for &(d, k) in &[(0xbfusize, 1usize), (0xc3, 3), (0xcf, 1), (0xd3, 1), (0xd7, 50), (0x19f, 5), (0x1b3, 7), (0x1cf, 3)] {
                for j in 0..k {
                    let p = read_usize(c + d + 4 * j);
                    if p != 0 {
                        persons.push(p);
                    }
                }
            }
        }
    }
    persons.sort_unstable();
    persons.dedup();
    regions.extend(persons.into_iter().map(|p| (p, 110)));
    regions
}

/// `database_remove_staff_from_club(club, person, date, detach, as_player)`: removes the person from the club slot her
/// job points to; 0 if she was not in the slot. Called at creation (the trims of
/// `database_trim_senior_and_b_team_squads`, `database_merge_b_team_staff` and 0x524d70) and in the career (transfers,
/// sackings).
///
/// National team = club id ≥ [`G_CLUB_COUNT`] − 2 × [`G_NATION_COUNT`]. With `data`: its 8 bytes go into the person
/// (`staff::DATE_JOINED_NATION` for a national team, otherwise `staff::DATE_JOINED_CLUB`; `exe::date_operator_3d`
/// copies +2, +0 and +4 and repeats into a local nobody reads), before looking at the job. Job = person
/// `job_for_nation()` (national team) or `job_for_club()` (byte); with `how_player`, 11, 12, 13 and 15 become 11 and
/// the others 0.
///
/// Slots (jump table 0x53c54c): 0 none; 1 +0xbf; 2..4 +0xc3 (3); 5 +0xcf and, for the senior national team (id <
/// [`G_CLUB_COUNT`] − [`G_NATION_COUNT`]), the under-21 side's `club::MANAGER` (`exe::database_get_national_u21_team`
/// with the nation `club::NATION`) if it is the same person; 6, 7 +0xd3; 8 +0x19f (5); 9 +0x1b3 (7); 10 +0x1cf (3); 11
/// squad +0xd7 (50); 12 +0xcf and the squad; 13 +0xd3 and the squad; 15 +0x19f and the squad; 14, above 15 or negative:
/// 0.
///
/// The slot that has the person (the first) is zeroed; person not in the slot: 0 (in 12, 13 and 15 the first slot,
/// already zeroed, stays so). With `disable`: clears the club in the person (`set_national_job` for a national team,
/// `set_club_job` for a club). Returns 1. Null club: 0. Null person: the error box `Database.cpp 14058` and 0.
/// Original: `database_remove_staff_from_club` (0x53c190, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_remove_staff_from_club(club: usize, person: usize, data: usize, disable: u32, how_player: u32) -> u32 {
    let club = Club(club);
    let person = Staff(person);
    if club.is_null() {
        return 0;
    }
    if person.is_null() {
        database_error_box(0x36ea);
        return 0;
    }
    let gi = |a: usize| read_i32(a);
    let national_team = || gi(club.addr()) >= gi(G_CLUB_COUNT).wrapping_sub(gi(G_NATION_COUNT).wrapping_mul(2));
    if data != 0 {
        let d = if national_team() { person.addr() + staff::DATE_JOINED_NATION } else { person.addr() + staff::DATE_JOINED_CLUB };
        write_u16(d + 2, read_u16(data + 2));
        write_u16(d, read_u16(data));
        write_u32(d + 4, read_u32(data + 4));
    }
    let mut job = if national_team() { person.job_for_nation() } else { person.job_for_club() };
    if how_player != 0 {
        job = if matches!(job, 0xb | 0xc | 0xd | 0xf) { 0xb } else { 0 };
    }
    let clear = |d: usize| write_usize(club.addr() + d, 0);
    // the first of the `k` slots starting at +d that holds the person, cleared; false if none does
    // fix (DEFEITOS_DO_ORIGINAL 0x53c190): the original clears only the first slot holding the person and leaves the
    // repeated ones as ghosts; every one is cleared
    let remove_of_home = |d: usize, k: usize| {
        let found: Vec<usize> = (0..k).filter(|&j| read_usize(club.addr() + (d + 4 * j)) == person.addr()).collect();
        if found.len() > 1 {
            fixed!("0x53c190", "person {:#x} cleared from {} slots of club {:#x} (the original would clear 1)", person.addr(), found.len(), club.addr());
        }
        for &j in &found {
            clear(d + 4 * j);
        }
        !found.is_empty()
    };
    let tirou = match job {
        0 => true,
        1 => remove_of_home(0xbf, 1),
        2..=4 => remove_of_home(0xc3, 3),
        5 => {
            let ok = remove_of_home(0xcf, 1);
            let id = gi(club.addr());
            let n = gi(G_CLUB_COUNT);
            if ok && id >= n.wrapping_sub(gi(G_NATION_COUNT).wrapping_mul(2)) && id < n.wrapping_sub(gi(G_NATION_COUNT)) {
                let s = Club(exe::database_get_national_u21_team(club.nation().addr()));
                if s.manager() == person {
                    write_usize(s.addr() + club::MANAGER, 0); // the U21 coach
                }
            }
            ok
        }
        6 | 7 => remove_of_home(0xd3, 1),
        8 => remove_of_home(0x19f, 5),
        9 => remove_of_home(0x1b3, 7),
        10 => remove_of_home(0x1cf, 3),
        11 => remove_of_home(0xd7, 50),
        12 => remove_of_home(0xcf, 1) && remove_of_home(0xd7, 50),
        13 => remove_of_home(0xd3, 1) && remove_of_home(0xd7, 50),
        15 => remove_of_home(0x19f, 5) && remove_of_home(0xd7, 50),
        _ => false,
    };
    if !tirou {
        return 0;
    }
    if disable != 0 {
        if national_team() {
            person.set_national_job(Club(0));
        } else {
            person.set_club_job(Club(0)); // detaches the person from the club
        }
    }
    1
}

/// `database_get_club_scouts(club, array)`: the 7 scouts (`club::SCOUTS`) of `club` into `array`.
///
/// Without an A/B partner (`exe::club_get_linked_b_team` with null and 1, which zeroes the club's flag +0x244 when it
/// rejects the partner): the 7 slots as they are. With a partner: the club's non-null ones and then the partner's, up
/// to 7; the rest zeroed only when the two together do not fill the 7. 8-bit counter in the original (at most 7).
/// Returns 1. Null club: the error box `Database.cpp 14805` and 0. In the career, through `sync_scout_lists` (the scouts'
/// lists, in transfers and hirings).
/// Original: `database_get_club_scouts` (0x53cd60, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_get_club_scouts(club: usize, array: *mut usize) -> u32 {
    let club = Club(club);
    if club.is_null() {
        database_error_box(0x39d5);
        return 0;
    }
    let rd = |a: usize| read_usize(a);
    let p = Club(exe::club_get_linked_b_team(club, core::ptr::null_mut(), 1));
    if p.is_null() {
        for j in 0..7 {
            core::ptr::write_unaligned(array.add(j), rd(club.addr() + club::SCOUTS + 4 * j));
        }
        return 1;
    }
    let mut n = 0usize;
    for j in 0..7 {
        let o = rd(club.addr() + club::SCOUTS + 4 * j);
        if o != 0 {
            core::ptr::write_unaligned(array.add(n), o);
            n += 1;
        }
    }
    for j in 0..7 {
        if n >= 7 {
            return 1;
        }
        let o = rd(p.addr() + club::SCOUTS + 4 * j); // the partner’s scouts
        if o != 0 {
            core::ptr::write_unaligned(array.add(n), o);
            n += 1;
        }
    }
    for k in n..7 {
        core::ptr::write_unaligned(array.add(k), 0);
    }
    1
}

/// As formas do adjetivo de `get_adjective_form_index` (tabelas de salto 0x545b2c/0x545b34, 0x545b58/0x545b60, 0x545b84,
/// 0x545c10, 0x545c9c e 0x545d28), índice 1..35. Os idiomas 3, 6, 7, 8 e 10 dão a mesma linha.
pub(crate) const ADJECTIVE_FORMS_COMMON: [u8; 35] = [
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
];
pub(crate) const ADJECTIVE_FORMS_LANGUAGE_4: [u8; 35] = [
    2, 3, 0, 2, 2, 3, 0, 0, 2, 0, 0, 0, 1, 1, 0, 1, 2, 3, 0, 3, 0, 0, 0, 2, 0, 0, 1, 2, 0, 0, 0, 0, 0, 0, 0,
];
pub(crate) const ADJECTIVE_FORMS_LANG5: [u8; 35] = [
    2, 3, 2, 2, 1, 3, 2, 1, 2, 2, 3, 1, 3, 3, 1, 3, 2, 3, 2, 4, 1, 1, 1, 2, 2, 1, 3, 2, 1, 1, 1, 1, 3, 2, 2,
];
pub(crate) const ADJECTIVE_FORMS_9: [u8; 35] = [
    1, 2, 1, 1, 0, 1, 1, 1, 1, 1, 2, 0, 2, 3, 1, 2, 2, 3, 1, 3, 0, 0, 0, 1, 1, 0, 2, 1, 0, 0, 0, 0, 1, 1, 0,
];

/// the adjective form (0..4) for index 1..35 in the inflecting languages 3..10 (jump tables); any other language or
/// index: 0xff
/// Original: `get_adjective_form_index` (0x545a60, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn get_adjective_form_index(index: u32, language: u32) -> u8 {
    let row = match language {
        3 | 6 | 7 | 8 | 10 => &ADJECTIVE_FORMS_COMMON,
        4 => &ADJECTIVE_FORMS_LANGUAGE_4,
        5 => &ADJECTIVE_FORMS_LANG5,
        9 => &ADJECTIVE_FORMS_9,
        _ => return 0xff,
    };
    let i = (index as u8 as i8 as i32).wrapping_sub(1) as u32; // the original’s ja compares unsigned
    if i > 0x22 {
        return 0xff;
    }
    row[i as usize]
}

/// the person's coaching attribute 1..12: `exe::staff_compute_non_player_attribute` with their non-player record
/// (`non_player()`). Null person or attribute outside 1..12: the error box `Database.cpp 19049` and 0xff.
/// Original: `staff_get_non_player_attribute` (0x543f30, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn staff_get_non_player_attribute(person: usize, attribute: u32) -> u8 {
    let person = Staff(person);
    let a = attribute as u8 as i8;
    if person.is_null() || !(1..=12).contains(&a) {
        database_error_box(0x4a69);
        return 0xff;
    }
    let not_player = person.non_player();
    exe::staff_compute_non_player_attribute(person, not_player, attribute)
}

/// the 1-to-20 rating of 2 × value + current ability × 0.1 (`player_attribute_rating` with the ability scaled down)
/// Original: `player_attribute_rating_with_scaled_ability` (0x5442f0, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn player_attribute_rating_with_scaled_ability(player: usize, value: u32) -> u32 {
    let ability = read_i16(player + 5) as f64;
    let v = (value as u8 as i8) as f64;
    attribute_rating(ability * read_f64(rdata::F64_0_1) + (v + v)) as u32
}

/// A first name (60-byte row in [`G_FIRST_NAME_TABLE`]) by weight.
///
/// A nation with more than 15 first names (`nation_name_index` `nation_name_index::FIRST_NAME_COUNT`): 3 draws in its
/// range, the one with the highest weight is kept (`names::WEIGHT`, signed; starts at −1, and row 0 if none passes). No
/// nation or up to 15: a draw over the whole table ([0xae2398], at most 0x7fff). Only the CRT rand()
/// (`scaled_crt_rand`).
/// Original: `database_pick_first_name_by_weight` (0x539b90, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_pick_first_name_by_weight(nation: usize) -> usize {
    let row = |i: i32| read_usize(G_FIRST_NAME_TABLE).wrapping_add((i as usize).wrapping_mul(60));
    if nation != 0 {
        let e = nation_name_index(nation);
        let how_many = read_i32(e + nation_name_index::FIRST_NAME_COUNT);
        if how_many > 0xf {
            let start = read_i32(e);
            let (mut melhor, mut escolhido) = (-1i8, 0i32);
            for _ in 0..3 { // 3 weighted draws
                let i = scaled_crt_rand(how_many).wrapping_add(start);
                let weight = read_i8(row(i) + names::WEIGHT);
                if weight > melhor {
                    melhor = weight;
                    escolhido = i;
                }
            }
            return row(escolhido);
        }
    }
    row(scaled_crt_rand(name_count_capped(0xae2398)))
}

/// The colours of `competition` in pixels (`exe::graphics_rgb_to_pixel` with bytes `colour::RED`, `colour::GREEN`,
/// `colour::BLUE` of the colour and format 0): `front` and `bottom`, which start with [`G_GUI_COLOUR_PALE_GREY`] and
/// [`G_GUI_COLOUR_DARK_BLUE`].
///
/// The colours come from the `nation()` record (its `foreground_colour1()` and `background_colour1()`) or, without it,
/// from the competition itself (`foreground_colour()` and `background_colour()`); a null colour leaves the default.
/// Returns 1. Null competition: the defaults, the error box `Database.cpp 13418` and 0.
/// Original: `database_get_comp_colours` (0x53b7c0, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_get_comp_colours(competition: usize, front: *mut u16, bottom: *mut u16) -> u32 {
    let competition = Competition(competition);
    // simplification: the original pushes dwords with only the low byte written (the rest is stack garbage);
    // 0x5e4800 does & 0xff on all three, so the extended bytes give the same pixel (as in 0x53b640)
    core::ptr::write_unaligned(front, read_u16(G_GUI_COLOUR_PALE_GREY));
    core::ptr::write_unaligned(bottom, read_u16(G_GUI_COLOUR_DARK_BLUE));
    if competition.is_null() {
        database_error_box(0x346a);
        return 0;
    }
    let owner = competition.nation();
    let (a, b) = if !owner.is_null() { (owner.foreground_colour1(), owner.background_colour1()) } else { (competition.foreground_colour(), competition.background_colour()) };
    let pixel = |c: usize| {
        exe::graphics_rgb_to_pixel(read_u8(c + colour::RED) as u32 , read_u8(c + colour::GREEN) as u32 , read_u8(c + colour::BLUE) as u32 , (0) as u32) as u16
    };
    if a != 0 {
        core::ptr::write_unaligned(front, pixel(a));
    }
    if b != 0 {
        core::ptr::write_unaligned(bottom, pixel(b));
    }
    1
}

/// True if any of the n club slots at clube+d is empty or already holds the person.
pub(crate) unsafe fn has_slot_for(club: usize, d: usize, n: usize, person: usize) -> bool {
    (0..n).any(|i| {
        let v = read_usize(club + d + 4 * i);
        v == 0 || v == person
    })
}

/// 1 if `club` has room for `person` in `job` (signed byte, jump table 0x53bcc8): an empty slot or one already theirs.
///
/// 1 +0xbf; 2..4 +0xc3 (3); 5 +0xcf; 6, 7 +0xd3; 8 +0x19f (5); 9 +0x1b3 (7); 10 +0x1cf (3); 11 squad +0xd7 (50); 12 and
/// 13: +0xcf / +0xd3 free or hers and room in the squad; 15: room in +0x19f and in the squad. Null club, null person, job
/// 14 or outside 1..15: the error box `Database.cpp 13502`, `13509` or `13700` and 0.
/// Original: `database_club_has_room_for_job` (0x53b9a0, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_club_has_room_for_job(club: usize, job: u32, person: usize) -> u32 {
    let c = job as u8 as i8;
    if club == 0 || person == 0 || !(1..=15).contains(&c) || c == 14 {
        database_error_box(if club == 0 { 0x34be } else if person == 0 { 0x34c5 } else { 0x3584 });
        return 0;
    }
    let slot = |d: usize, n: usize| has_slot_for(club, d, n, person);
    let has = match c {
        1 => slot(0xbf, 1),
        2..=4 => slot(0xc3, 3),
        5 => slot(0xcf, 1),
        6 | 7 => slot(0xd3, 1),
        8 => slot(0x19f, 5),
        9 => slot(0x1b3, 7),
        10 => slot(0x1cf, 3),
        11 => slot(0xd7, 50),
        12 => slot(0xcf, 1) && slot(0xd7, 50),
        13 => slot(0xd3, 1) && slot(0xd7, 50),
        _ => slot(0x19f, 5) && slot(0xd7, 50), // 15
    };
    has as u32
}

/// Puts the person in the first empty of the n club slots at clube+d; false if none.
pub(crate) unsafe fn fill_club_slot(club: usize, d: usize, n: usize, person: Staff) -> bool {
    let home = |i: usize| (club + d + 4 * i) as *mut usize;
    // fix (DEFEITOS_DO_ORIGINAL 0x53bd10, 0x4cbd20, 0x4d041f): the original does not check whether the person is
    // already in the list and puts a second copy in the next empty slot
    if (0..n).any(|i| core::ptr::read_unaligned(home(i)) == person.addr()) {
        fixed!("0x53bd10", "person {:#x} already in the list of club {:#x}: no second copy", person.addr(), club);
        return true;
    }
    match (0..n).find(|&i| core::ptr::read_unaligned(home(i)) == 0) {
        Some(i) => {
            core::ptr::write_unaligned(home(i), person.addr());
            true
        }
        None => false,
    }
}

/// Puts `person` at `club` in `job` (byte, jump table 0x53c14c), copies the date and writes club and job into the
/// person.
///
/// A person in the humans' range (id ≥ [`G_STAFF_COUNT`] − 16) only in job 5. With `data`: its 8 bytes go into the
/// person (`staff::DATE_JOINED_NATION` if the club is a national team, id ≥ [`G_CLUB_COUNT`] − 2 × [`G_NATION_COUNT`];
/// otherwise `staff::DATE_JOINED_CLUB`; `exe::date_operator_3d` copies +2, +0 and +4 and repeats into a local nobody
/// reads). With `reduzir`: jobs 11, 12, 13 and 15 become 11, the others 0. A player (`player()`) with current ability
/// (+5) > 85 at a club without a human manager (`exe::human_manager_is_human_club` with 0, 1, 0, 0): 6 becomes 13 and 8
/// becomes 15.
///
/// Slots: 1 `club::CHAIRMAN`; 2..4 +0xc3 (3); 5 `club::MANAGER`; 6, 7 `club::ASSISTANT_MANAGER`; 8 +0x19f (5); 9 +0x1b3
/// (7); 10 +0x1cf (3); 11 squad +0xd7 (50); 12 `club::MANAGER` and the squad (no room in the squad: 0 with
/// `club::MANAGER` already written); 13 `club::ASSISTANT_MANAGER` and the squad (no room in the squad, stays 6); 15
/// +0x19f and the squad (no room in the squad, stays 8); 0 none; 14 and outside: 0.
///
/// With `write`: club and job into the person (`set_national_job`/`set_job_for_nation` national team,
/// `set_club_job`/`set_job_for_club` club). Returns 1. Null club or person: the error box `Database.cpp 13728` or `13735` and 0.
/// Original: `database_add_staff_to_club` (0x53bd10, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_add_staff_to_club(club: usize, person: usize, job: u32, data: usize, write: u32, reduzir: u32) -> u32 {
    let person = Staff(person);
    if club == 0 || person.is_null() {
        database_error_box(if club == 0 { 0x35a0 } else { 0x35a7 });
        return 0;
    }
    let gi = |a: usize| read_i32(a);
    let national_team = || gi(club) >= gi(G_CLUB_COUNT).wrapping_sub(gi(G_NATION_COUNT).wrapping_mul(2));
    if gi(person.addr()) >= gi(G_STAFF_COUNT).wrapping_sub(16) && job as u8 != 5 {
        return 0;
    }
    if data != 0 {
        let d = if national_team() { person.addr() + staff::DATE_JOINED_NATION } else { person.addr() + staff::DATE_JOINED_CLUB };
        write_u16(d + 2, read_u16(data + 2));
        write_u16(d, read_u16(data));
        write_u32(d + 4, read_u32(data + 4));
    }
    let mut c = job as u8;
    if reduzir != 0 {
        c = if matches!(c, 0xb | 0xc | 0xd | 0xf) { 0xb } else { 0 };
    }
    if !person.player().is_null() {
        if exe::human_manager_is_human_club(club, 0, 1, 0, 0) == 0 {
            let player = person.player();
            if read_i16(player.addr() + 5) > 0x55 {
                if c == 6 {
                    c = 0xd;
                } else if c == 8 {
                    c = 0xf;
                }
            }
        }
    }
    let ocupar = |d: usize, n: usize| fill_club_slot(club, d, n, person);
    let unica = |d: usize| {
        let p = (club + d) as *mut usize;
        if core::ptr::read_unaligned(p) != 0 {
            return false;
        }
        core::ptr::write_unaligned(p, person.addr());
        true
    };
    let ok = match c as i8 {
        0 => true,
        1 => unica(club::CHAIRMAN),
        2..=4 => ocupar(0xc3, 3),
        5 => unica(club::MANAGER),
        6 | 7 => unica(club::ASSISTANT_MANAGER),
        8 => ocupar(0x19f, 5),
        9 => ocupar(0x1b3, 7),
        10 => ocupar(0x1cf, 3),
        11 => ocupar(0xd7, 50),
        12 => unica(club::MANAGER) && ocupar(0xd7, 50),
        13 => {
            if !unica(club::ASSISTANT_MANAGER) {
                return 0;
            }
            if !ocupar(0xd7, 50) {
                c = 6; // no room in the squad: stays only in cell +0xd3
            }
            true
        }
        15 => {
            if !ocupar(0x19f, 5) {
                return 0;
            }
            if !ocupar(0xd7, 50) {
                c = 8; // no squad slot: stays only at +0x19f
            }
            true
        }
        _ => false, // 14 and outside 0..15
    };
    if !ok {
        return 0;
    }
    if write != 0 {
        if national_team() {
            person.set_national_job(Club(club));
            person.set_job_for_nation(c);
        } else {
            person.set_club_job(Club(club));
            person.set_job_for_club(c); // club and club role
        }
    }
    if on(Opt::SquadGuard) {
        crate::tweaks::elenco::limpar(club, person.addr(), "on joining");
    }
    1
}

/// Person pointer in squad slot i (+0xd7) of the club.
pub(crate) unsafe fn squad_slot(club: Club, i: usize) -> usize {
    club.squad(i)
}

/// Person is non-null and its id is below the staff count.
pub(crate) unsafe fn is_valid_squad_person(p: usize) -> bool {
    p != 0 && *(p as *const i32) < read_i32(G_STAFF_COUNT)
}

/// How many valid people are in the squad of `club` (byte).
///
/// With an A/B partner (`exe::club_get_linked_b_team` with 1): `mode` 2 and an A club counts only the partner;
/// otherwise counts the club and, except for `mode` 1 with a B club, also the partner. Without a partner and with a
/// reserve team (`exe::database_club_has_reserve_squad`): only the people with the `mode` bits in the squad flags
/// (`staff::PLAYING_SQUAD`), if `mode` is not 0.
///
/// With `filter`, someone who has a loan contract record (`exe::contract_manager_get_loan_contract`) and a club
/// (`staff::CLUB_JOB`) other than `club` only counts if the contract's club (`exe::contract_manager_get_contract`,
/// stored in [`G_CONTRACT_LOOKUP_RESULT`]; `club()` = id) is also another one (the loanee filter). Null club: the
/// error box `Database.cpp 14382` and 0.
/// Original: `database_count_club_squad` (0x53c590, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_count_club_squad(club: usize, mode: u32, filter: u32) -> u8 {
    if club == 0 {
        database_error_box(0x382e);
        return 0;
    }
    let mode = mode as u8;
    let count = |c: usize, marks: u8| -> u8 {
        let mut n = 0u8;
        for i in 0..50 {
            let p = squad_slot(Club(c), i);
            if !is_valid_squad_person(p) || (marks != 0 && *((p + staff::PLAYING_SQUAD) as *const u8) & marks == 0) {
                continue;
            }
            if filter != 0 && exe::contract_manager_get_loan_contract(read_usize(G_CONTRACT_MANAGER), p) != 0
                && read_usize(p + staff::CLUB_JOB) != club {
                let k = Contract(exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), p));
                write_usize(G_CONTRACT_LOOKUP_RESULT, k.addr());
                let owner = if k.is_null() {
                    0
                } else {
                    read_usize(G_CLUB_TABLE).wrapping_add(((k.club() as u32) as usize).wrapping_mul(club::SIZE))
                };
                if owner == club {
                    continue;
                }
            }
            n = n.wrapping_add(1);
        }
        n
    };
    // simplification: the original passes the address of a local; 0x540a50 only returns a partner after writing it
    let mut eh_a = 0u32;
    let p = exe::club_get_linked_b_team(club, &mut eh_a, 1);
    if p == 0 {
        if exe::database_club_has_reserve_squad(club) != 0 {
            return count(club, mode);
        }
        return count(club, 0);
    }
    if mode == 2 && eh_a != 0 {
        return count(p, 0);
    }
    let n = count(club, 0);
    if mode == 1 && eh_a == 0 {
        return n;
    }
    n.wrapping_add(count(p, 0))
}

/// Copies the squad of `club` (50 pointers at +0xd7) into `array`.
///
/// Without an A/B partner (`exe::club_get_linked_b_team` with null and 1): the 50 as they are and, with `dobro`, 50
/// more zeros. With a partner: only the valid people of the club and then those of the partner, up to the limit (100
/// with `dobro`, otherwise 50), the rest up to the limit zeroed. Returns 1. Null club: the error box `Database.cpp 17863` and 0.
/// Original: `database_collect_club_squad` (0x541f90, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_collect_club_squad(club: usize, array: *mut usize, dobro: u32) -> u32 {
    if club == 0 {
        database_error_box(0x45c7);
        return 0;
    }
    let limit: i8 = if dobro != 0 { 100 } else { 50 };
    let p = exe::club_get_linked_b_team(club, core::ptr::null_mut(), 1);
    if p == 0 {
        for i in 0..50 {
            core::ptr::write_unaligned(array.add(i), squad_slot(Club(club), i));
        }
        if dobro != 0 {
            for i in 50..100 {
                core::ptr::write_unaligned(array.add(i), 0);
            }
        }
        return 1;
    }
    let mut n: i8 = 0;
    for i in 0..50 {
        let q = squad_slot(Club(club), i);
        if is_valid_squad_person(q) {
            core::ptr::write_unaligned(array.add(n as usize), q);
            n += 1;
        }
    }
    for i in 0..50 {
        if n >= limit {
            break;
        }
        let q = squad_slot(Club(p), i);
        if is_valid_squad_person(q) {
            core::ptr::write_unaligned(array.add(n as usize), q);
            n += 1;
        }
    }
    for k in n..limit {
        core::ptr::write_unaligned(array.add(k as usize), 0);
    }
    1
}

/// Whether `club` can be managed. Needs a nation (`club::NATION`).
///
/// National teams (id ≥ [`G_CLUB_COUNT`] − 2 × [`G_NATION_COUNT`], signed): only the senior ones (id < [`G_CLUB_COUNT`]
/// − [`G_NATION_COUNT`]); the original also asked for `nation::NUMBER_STAFF` > 150 (fixed). Clubs: with a competition (`club::DIVISION`),
/// not the B team of a pair (`exe::club_get_linked_b_team` with 1), with the competition in the vector
/// [[`G_COMP_OBJECT_TABLE`] + id × 4] (active) and the nation with bit 2 of `nation::LEAGUE_SELECTED`
/// (`league_selected::PLAYABLE`, flagged).
/// Original: `club_can_be_managed` (0x544820, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn club_can_be_managed(club: usize) -> u8 {
    let club = Club(club);
    if club.is_null() || club.nation().addr() == 0 {
        return 0;
    }
    let id = *(club.addr() as *const i32);
    let (n, total) = (*(G_NATION_COUNT as *const i32), *(G_CLUB_COUNT as *const i32));
    if id >= total.wrapping_sub(n.wrapping_add(n)) {
        // fix (DEFEITOS_DO_ORIGINAL 0x544859, approved): the senior team of any nation can be managed; the original
        // asked for more than 150 players at the game's creation and ~95 national teams never had a manager
        if id < total.wrapping_sub(n) && core::ptr::read_unaligned((club.nation().addr() + nation::NUMBER_STAFF) as *const i32) <= 0x96 {
            fixed!("0x544859", "senior national team {} with few players can be managed", id);
        }
        return (id < total.wrapping_sub(n)) as u8;
    }
    if club.division().addr() == 0 {
        return 0;
    }
    // simplification: the original uses the argument’s own place as output; it is only read with a partner, and by then it has been written
    let mut eh_a = 0u32;
    if exe::club_get_linked_b_team(club, &mut eh_a, 1) != 0 && eh_a == 0 {
        return 0; // time B
    }
    let table = *(G_COMP_OBJECT_TABLE as *const usize);
    if table == 0 {
        return 0;
    }
    let comp = *(club.division().addr() as *const i32);
    if *((table as isize).wrapping_add((comp as isize).wrapping_mul(4)) as *const u32) == 0 {
        return 0;
    }
    (on(Opt::ManageAnyTeam) || *((club.nation().addr() + nation::LEAGUE_SELECTED) as *const u8) & league_selected::PLAYABLE != 0) as u8
}

/// The inverse of `database_non_player_to_attribute_vector`: the low byte of each of the 21 three-byte cells of `array`
/// goes back to `not_player` (the coaching attributes +0x0e..+0x22) in the order `NON_PLAYER_ATTRIBUTE_ORDER`.
///
/// The person is not used. eax on exit: the vector with the last copied byte in the low byte (callers do not use it).
/// Original: `database_vector_to_non_player` (0x53a980, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_vector_to_non_player(not_player: usize, _person: usize, array: usize) -> u32 {
    let mut last = 0u8;
    for (k, &d) in NON_PLAYER_ATTRIBUTE_ORDER.iter().enumerate() {
        last = read_u8(array + 3 * k);
        write_u8(not_player + d, last);
    }
    (array as u32 & 0xffff_ff00) | last as u32
}

/// The inverse of `database_player_to_attribute_vector`: the low byte of cells 0..53 of `array` goes back to `player`
/// at the offsets of `ATTRIBUTE_VECTOR_CELLS`, and that of cell 54 to `person` `set_determination` (+0x58).
///
/// eax on exit: the vector with the last byte in the low byte (callers do not use it).
/// Original: `database_vector_to_player` (0x53aa10, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_vector_to_player(player: usize, person: usize, array: usize) -> u32 {
    let person = Staff(person);
    for (i, &(d, _)) in ATTRIBUTE_VECTOR_CELLS.iter().enumerate() {
        write_u8(player + d as usize, read_u8(array + 3 * i));
    }
    let last = read_u8(array + 3 * 54);
    person.set_determination((last) as i8);
    (array as u32 & 0xffff_ff00) | last as u32
}

/// Rebalances the attributes of the non-player (person `non_player()`) in two passes.
///
/// Builds the vector (63 cells 0xff81/0x81, filled by `exe::database_non_player_to_attribute_vector`, which returns the
/// cut 13) and, twice, starting from the cut: (1) with limit 40, +10 per round, up to 6 cells with |value| ≤ limit
/// (marked); cell 19 outside the limit is also marked; (2) adds −5 − mean to the marked ones (clamped to −125..125),
/// pulling the mean of the near-zero cells to −5; in the 1st pass the unmarked positive ones go into the excess sum,
/// the others are marked; with job `job_for_club()` or `job_for_nation()` = 10 (`job_kind::PHYSIO`), the cells stay ≤
/// −80 and cell 19 ≥ 0; (3) in the 1st pass, with sum > 28, takes (sum − 28) / count off the unmarked ones (minimum 0).
///
/// At the end, `exe::database_attribute_vector_to_non_player` writes back. Null person or non-player: nothing.
/// Original: `staff_normalise_non_player_attributes` (0x539490, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn staff_normalise_non_player_attributes(person: usize) {
    let person = Staff(person);
    if person.is_null() {
        return;
    }
    let nj = person.non_player();
    if nj.is_null() {
        return;
    }
    let mut array = [0u8; 63 * 3];
    for c in array.chunks_exact_mut(3) {
        c.copy_from_slice(&[0x81, 0xff, 0x81]);
    }
    let v = array.as_mut_ptr();
    let mut end = 0u8;
    exe::database_non_player_to_attribute_vector(nj, person, v as usize, &mut end);
    let w = |i: i8| core::ptr::read_unaligned(v.add(3 * i as usize) as *const i16);
    let pw = |i: i8, x: i16| core::ptr::write_unaligned(v.add(3 * i as usize) as *mut i16, x);
    let end = end as i8;
    let mut mark = [0u32; 64];
    let job_10 = person.job_for_club() == job_kind::PHYSIO || person.job_for_nation() == job_kind::PHYSIO;
    for step_towards in 0..2 {
        let bp = w(end);
        let (mut quantas, mut soma) = (0i32, 0i32);
        let mut limit = 0x28i32;
        let (mut total, mut n, mut melhor);
        loop {
            total = 0i32;
            n = 0i8;
            melhor = -1i8;
            if bp != -0x7f {
                let mut c = end;
                loop {
                    let x = w(c) as i32;
                    if x.abs() <= limit as i16 as i32 {
                        total += x;
                        n += 1;
                        mark[c as usize] = 1;
                    } else {
                        mark[c as usize] = 0;
                        if c == 0x13 && (melhor == -1 || w(0x13) > w(melhor)) {
                            melhor = 0x13;
                        }
                    }
                    c += 1;
                    if w(c) == -0x7f {
                        break;
                    }
                }
                if n >= 6 {
                    break;
                }
            }
            // simplification: with the cut cell = −127 the original loops forever; the copy too
            limit += 10;
        }
        if melhor > -1 {
            mark[melhor as usize] = 1;
        }
        let delta = (-5i32).wrapping_sub(total / n as i32) as i16;
        if bp != -0x7f {
            let mut c = end;
            loop {
                if c != melhor {
                    if mark[c as usize] == 1 {
                        let x = w(c).wrapping_add(delta);
                        pw(c, if x < -0x7d { -0x7d } else if x > 0x7d { 0x7d } else { x });
                    } else if step_towards == 0 && w(c) > 0 {
                        quantas += 1;
                        soma += w(c) as i32;
                    } else {
                        mark[c as usize] = 1;
                    }
                    if job_10 {
                        if c != 0x13 {
                            pw(c, w(c).min(-0x50));
                        } else {
                            pw(0x13, w(0x13).max(0));
                        }
                    }
                }
                c += 1;
                if w(c) == -0x7f {
                    break;
                }
            }
        }
        if w(end) != -0x7f {
            let mut c = end;
            while quantas != 0 && soma > 0x1c {
                if mark[c as usize] != 1 {
                    let x = w(c).wrapping_sub(((soma - 0x1c) / quantas) as i16);
                    pw(c, if x < 0 { 0 } else { x });
                }
                c += 1;
                if w(c) == -0x7f {
                    break;
                }
            }
        }
    }
    (exe::database_attribute_vector_to_non_player(nj, person, v as usize) as u32);
}

/// The fixed colours (index.cpp keys at 0x9cf178..0x9cf1fc, ids) and the family of each one, in the order of the
/// comparisons in `database_get_colour_family`.
pub(crate) const COLOUR_FAMILIES: [(usize, u8); 34] = [
    (KEY_COLOUR_BROWN_1, 10), (KEY_COLOUR_BROWN_2, 10), (KEY_COLOUR_BLACK, 1), (KEY_COLOUR_BLUE_5, 1), (KEY_COLOUR_WHITE, 2), (KEY_COLOUR_GREY_1, 3), (KEY_COLOUR_GREY_2, 3),
    (KEY_COLOUR_GREY_3, 3), (KEY_COLOUR_RED_1, 8), (KEY_COLOUR_RED_2, 8), (KEY_COLOUR_RED_3, 8), (KEY_COLOUR_RED_4, 8), (KEY_COLOUR_ORANGE_1, 9), (KEY_COLOUR_ORANGE_2, 9),
    (KEY_COLOUR_GOLD, 4), (KEY_COLOUR_YELLOW_1, 4), (KEY_COLOUR_YELLOW_2, 4), (KEY_COLOUR_AMBER, 4), (KEY_COLOUR_GREEN_1, 5), (KEY_COLOUR_GREEN_2, 5), (KEY_COLOUR_GREEN_3, 5),
    (KEY_COLOUR_GREEN_4, 5), (KEY_COLOUR_GREEN_5, 5), (KEY_COLOUR_BLUE_1, 6), (KEY_COLOUR_BLUE_2, 6), (KEY_COLOUR_BLUE_3, 6), (KEY_COLOUR_BLUE_4, 6), (KEY_COLOUR_CYAN_1, 6),
    (KEY_COLOUR_CYAN_2, 6), (KEY_COLOUR_PURPLE_1, 7), (KEY_COLOUR_PURPLE_2, 7), (KEY_COLOUR_PURPLE_3, 7), (KEY_COLOUR_PURPLE_4, 7), (KEY_COLOUR_PINK, 7),
];

/// Colour family of a colour record via COLOUR_FAMILIES; None if its id matches no key.
pub(crate) unsafe fn colour_family(colour: usize) -> Option<u8> {
    let id = read_u32(colour);
    COLOUR_FAMILIES.iter().find(|&&(a, _)| read_u32(a) == id).map(|&(_, f)| f)
}

/// the colour's family (1..10) from the index.cpp colour keys; no key matches: the error box `Database.cpp 17093` and
/// 2
/// Original: `database_get_colour_family` (0x540520, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_get_colour_family(colour: usize) -> u8 {
    match colour_family(colour) {
        Some(f) => f,
        None => {
            database_error_box(0x42c5);
            2
        }
    }
}

/// whether two colours clash (`exe::database_get_colour_family`): same family or the pairs 8-9, 8-7, 6-7 and family 6
/// against the colour keyed at [`KEY_COLOUR_PURPLE_3`]
/// Original: `database_colours_clash` (0x540490, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_colours_clash(a: usize, b: usize) -> u8 {
    let fa = exe::database_get_colour_family(a);
    let fb = exe::database_get_colour_family(b);
    let par = |x: u8, y: u8| (fa == x && fb == y) || (fb == x && fa == y);
    let key = read_u32(KEY_COLOUR_PURPLE_3);
    if fa == fb || par(8, 9) || par(8, 7) {
        return 1;
    }
    // family 6 against the key colour is an exception: they are not confused (the original exits with 0 before the 6/7 pair)
    if (fa == 6 && *(b as *const u32) == key) || (fb == 6 && *(a as *const u32) == key) {
        return 0;
    }
    par(6, 7) as u8
}

/// The coaching `attribute` (1..12) of `person`, from her `not_player` record (+0x69).
///
/// Direct: 1 person `adaptability()`, 4 person `determination()`, 7 non-player `discipline()`, 12 `youngsters()`. The
/// others (2 `non_player::COACHING_GKS`, 3 `non_player::COACHING`, 5 `non_player::JUDGEMENT`, 6
/// `non_player::JUDGING_POTENTIAL`, 8 `non_player::MAN_HANDLING`, 9 `non_player::MOTIVATING`, 10
/// `non_player::PHYSIOTHERAPY`, 11 `non_player::TACTICS`) through the 1-to-20 formula of
/// `exe::non_player_attribute_rating`: x = (word `current_ability()` + 2 × byte) × 0.05 + 10; (x + 0.1 x²) / 3 + 0.5,
/// clamped to 1..20 and truncated.
///
/// Null person or attribute outside 1..12: the error box `Database.cpp 19074`; null non-player: `19081`; −1 in both.
/// Original: `staff_compute_non_player_attribute` (0x543fd0, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn staff_compute_non_player_attribute(person: usize, not_player: usize, attribute: u32) -> u8 {
    let not_player = NonPlayer(not_player);
    let person = Staff(person);
    let a = attribute as u8 as i8;
    if person.is_null() || !(1..=12).contains(&a) || not_player.is_null() {
        database_error_box(if not_player.is_null() && !person.is_null() && (1..=12).contains(&a) { 0x4a89 } else { 0x4a82 });
        return 0xff;
    }
    let formula = |d: usize| {
        let b = read_i8(not_player.addr() + d) as f64;
        let x = (not_player.current_ability() as f64 + (b + b)) * 0.05 + 10.0;
        let y = (x * x * 0.1 + x) * read_f64(rdata::F64_0_3333333333) + 0.5;
        ftol(if !(y > 1.0) { 1.0 } else if !(y < 20.0) { 20.0 } else { y }) as u8
    };
    match a {
        1 => person.adaptability() as u8 ,
        2 => formula(non_player::COACHING_GKS),
        3 => formula(non_player::COACHING),
        4 => person.determination() as u8 ,
        5 => formula(non_player::JUDGEMENT),
        6 => formula(non_player::JUDGING_POTENTIAL),
        7 => not_player.discipline(),
        8 => formula(non_player::MAN_HANDLING),
        9 => formula(non_player::MOTIVATING),
        10 => formula(non_player::PHYSIOTHERAPY),
        11 => formula(non_player::TACTICS),
        _ => not_player.youngsters() as u8 ,
    }
}

/// CRT rand() scaled to n: rand * n / 0x8000 (64-bit arithmetic, low 32 bits).
pub(crate) unsafe fn scaled_crt_rand(n: i32) -> i32 {
    ((exe::crt_rand() as i64 * n as i64) / 0x8000) as i32
}

/// Name count in the global at `a` (first or second names), capped at 0x7fff.
pub(crate) unsafe fn name_count_capped(a: usize) -> i32 {
    let t = read_i32(a);
    if t > 0x7fff { 0x7fff } else { t }
}

/// Nation's entry in the name index table ([0xae2338] + id x 36: first rows and counts of first/second names).
pub(crate) unsafe fn nation_name_index(n: usize) -> usize {
    read_usize(G_NATION_NAME_INDEX_TABLE).wrapping_add((read_i32(n) as usize).wrapping_mul(36))
}

/// The nation that lends names to each language group (nation +0x77, 1..32): jump tables 0x53a060 and 0x53a528
/// (identical). Group 17 (0) draws at random between [0x9cf484] and [0x9cf404].
pub(crate) const LANGUAGE_GROUP_NATIONS: [usize; 32] = [
    KEY_NATION_ALBANIA, KEY_NATION_SAUDI_ARABIA, KEY_NATION_RUSSIA, KEY_NATION_CHINA, KEY_NATION_CROATIA, KEY_NATION_CZECH_REPUBLIC, KEY_NATION_HOLLAND, KEY_NATION_ENGLAND, KEY_NATION_FINLAND, KEY_NATION_FRANCE, KEY_NATION_GERMANY,
    KEY_NATION_GREECE, KEY_NATION_ISRAEL, KEY_NATION_HUNGARY, KEY_NATION_ITALY, KEY_NATION_JAPAN, 0, KEY_NATION_POLAND, KEY_NATION_PORTUGAL, KEY_NATION_ROMANIA, KEY_NATION_RUSSIA, KEY_NATION_NORWAY,
    KEY_NATION_CROATIA, KEY_NATION_SPAIN, KEY_NATION_TURKEY, KEY_NATION_BURMA, KEY_NATION_MALAYSIA, KEY_NATION_PERU, KEY_NATION_SLOVAKIA, KEY_NATION_SWEDEN, KEY_NATION_ICELAND, KEY_NATION_DENMARK,
];

/// For a nation with few names, picks a nation of the same language group with enough names; returns (count, first row)
/// or None to draw from the whole table.
///
/// This is the shared stretch of `database_pick_first_name_for_nation` (0x539df0..) and `database_pick_second_name_for_nation` (0x53a2be..) for a nation with up to 100 names and
/// a language group: the group's nation (table) if it has ≥ random(20) + 15 names in `conta`; otherwise up to 40
/// randomly drawn nations ([0xae2350], 0x122 bytes each at [0xae23a8]) until one of the same group with more than 5
/// first names (+0x18, in both cases) is found.
///
/// Returns (how many in `conta`, first in `inicio`) if the chosen nation has ≥ 5 names; otherwise `None` (draw from the
/// whole table).
pub(crate) unsafe fn name_donor_nation(nation: Nation, count: usize, start: usize) -> Option<(i32, i32)> {
    let g = |a: usize| read_i32(a);
    let nations = read_usize(G_NATION_TABLE);
    let nation_of = |id: i32| nations.wrapping_add((id as usize).wrapping_mul(nation::SIZE));
    let group = nation.first_language();
    let k = (group as i32).wrapping_sub(1) as u32;
    let mut esi = 0usize;
    let mut direct = false;
    if k <= 0x1f {
        let id = if k == 16 {
            if scaled_crt_rand(2) != 0 { g(KEY_NATION_SOUTH_KOREA) } else { g(KEY_NATION_NORTH_KOREA) }
        } else {
            g(LANGUAGE_GROUP_NATIONS[k as usize])
        };
        esi = nation_of(id);
        if esi != 0 {
            let minimum = scaled_crt_rand(0x14).wrapping_add(0xf);
            direct = g(nation_name_index(esi) + count) >= minimum;
        }
    }
    if !direct {
        for _ in 0..40 {
            esi = nation_of(scaled_crt_rand(g(G_NATION_COUNT)));
            if read_i8(esi + nation::FIRST_LANGUAGE) == group && g(nation_name_index(esi) + nation_name_index::FIRST_NAME_COUNT) > 5 {
                break;
            }
        }
        if esi == 0 {
            return None;
        }
    }
    let e = nation_name_index(esi);
    let how_many = g(e + count);
    if how_many < 5 {
        return None;
    }
    Some((how_many, g(e + start)))
}

/// Name accepted by `database_pick_first_name_for_nation`'s draw: null/empty yes; a single letter or one containing '.' no.
pub(crate) unsafe fn is_acceptable_name(name: usize) -> bool {
    if name == 0 || read_u8(name) == 0 {
        return true;
    }
    let s = core::ffi::CStr::from_ptr(name as *const core::ffi::c_char).to_bytes();
    s.len() != 1 && !s.contains(&b'.')
}

/// A first name (60-byte row in [`G_FIRST_NAME_TABLE`]) for `nation`.
///
/// No nation: a draw over the whole table. A nation with more than 100 first names
/// (`nation_name_index::FIRST_NAME_COUNT`): 20 draws in its range, the one with the highest weight (`names::WEIGHT`,
/// signed) among the accepted ones (`is_acceptable_name`) is kept. With up to 100: language group (`first_language()`)
/// 0 draws over the whole table, but returns the row of the SECOND names table ([`G_SECOND_NAME_TABLE`], as in the
/// original); otherwise borrows from `name_donor_nation` (the language group). Only the CRT rand() (`scaled_crt_rand`,
/// not `exe::utils_random`).
/// Original: `database_pick_first_name_for_nation` (0x539c60, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_pick_first_name_for_nation(nation: usize) -> usize {
    if on(Opt::OwnNames) {
        if let Some(n) = crate::tweaks::nomes::primeiro_nome(nation) {
            return n;
        }
    }
    let nation = Nation(nation);
    let row = |t: usize, i: i32| read_usize(t).wrapping_add((i as usize).wrapping_mul(60));
    if nation.is_null() {
        return row(G_FIRST_NAME_TABLE, scaled_crt_rand(name_count_capped(0xae2398)));
    }
    let e = nation_name_index(nation.addr());
    let how_many = read_i32(e + nation_name_index::FIRST_NAME_COUNT);
    if how_many > 100 {
        let start = read_i32(e);
        let (mut melhor, mut escolhido) = (-1i8, 0i32);
        for _ in 0..20 { // 20 rolls for the first name
            let i = scaled_crt_rand(how_many).wrapping_add(start);
            let name = row(G_FIRST_NAME_TABLE, i);
            let weight = read_i8(name + names::WEIGHT);
            if weight > melhor && is_acceptable_name(name) {
                melhor = weight;
                escolhido = i;
            }
        }
        return row(G_FIRST_NAME_TABLE, escolhido);
    }
    if (nation.first_language() as u8) == 0 {
        return row(G_SECOND_NAME_TABLE, scaled_crt_rand(name_count_capped(0xae2398)));
    }
    match name_donor_nation(nation, 0x18, 0) {
        Some((n, start)) => row(G_FIRST_NAME_TABLE, scaled_crt_rand(n).wrapping_add(start)),
        None => row(G_FIRST_NAME_TABLE, scaled_crt_rand(name_count_capped(0xae2398))),
    }
}

/// draws a second name for the nation, the same way
/// Original: `database_pick_second_name_for_nation` (0x53a1b0, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_pick_second_name_for_nation(nation: usize) -> usize {
    if on(Opt::OwnNames) {
        if let Some(n) = crate::tweaks::nomes::segundo_nome(nation) {
            return n;
        }
    }
    let nation = Nation(nation);
    let row = |i: i32| read_usize(G_SECOND_NAME_TABLE).wrapping_add((i as usize).wrapping_mul(60));
    if nation.is_null() {
        return row(scaled_crt_rand(name_count_capped(0xae239c)));
    }
    let e = nation_name_index(nation.addr());
    let how_many = read_i32(e + nation_name_index::SECOND_NAME_COUNT);
    if how_many > 100 {
        let start = read_i32(e + nation_name_index::SECOND_NAME_START);
        let (mut melhor, mut escolhido) = (-1i8, 0i32);
        for _ in 0..20 { // 20 random rolls of the second name
            let i = scaled_crt_rand(how_many).wrapping_add(start);
            let weight = read_i8(row(i) + names::WEIGHT);
            if weight > melhor {
                melhor = weight;
                escolhido = i;
            }
        }
        return row(escolhido);
    }
    if (nation.first_language() as u8) == 0 {
        return row(scaled_crt_rand(name_count_capped(0xae239c)));
    }
    match name_donor_nation(nation, 0x1c, 4) {
        Some((n, start)) => row(scaled_crt_rand(n).wrapping_add(start)),
        None => row(scaled_crt_rand(name_count_capped(0xae239c))),
    }
}

/// Text pointer is non-null and the text is not empty.
pub(crate) unsafe fn has_text(p: usize) -> bool {
    p != 0 && *(p as *const u8) != 0
}

/// strcpy of the formatted name into destino.
pub(crate) unsafe fn copy_formatted_name(target: usize, source: usize) {
    let mut i = 0;
    loop {
        let b = read_u8(source + i);
        write_u8(target + i, b);
        if b == 0 {
            break;
        }
        i += 1;
    }
}

/// Writes the name of `person` into `target` in `style` (byte, 1..7), with first name (+4), surname (+8) and common
/// name (`staff::COMMON_NAME`, or the nickname given by the human:
/// `exe::human_manager_has_nickname`/`exe::human_manager_get_nickname` on [`G_HUMAN_MANAGER`]).
///
/// 1 "first surname", 2 "F.surname", 3 "surname, first", 4 "surname, F", 5 a single name, 6 initials, 7 like 1 without
/// preferring the common name; always with fallbacks (whatever there is). Returns 1.
///
/// Null person or destination, size (i16) < 0x69: the error box `Database.cpp 15422` and 0; style outside 1..7:
/// the text emptied (after the nickname lookup), the box `15545` and 0.
/// Original: `database_format_staff_name` (0x53dba0, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_format_staff_name(person: usize, target: usize, size: u32, style: u32) -> u32 {
    let person = Staff(person);
    let e = style as u8;
    if person.is_null() || target == 0 || (size as i16) < 0x69 {
        database_error_box(0x3c3e);
        return 0;
    }
    let fmt: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_CRT_SPRINTF);
    let (nome, sobrenome) = (read_usize(person.addr() + 4), read_usize(person.addr() + 8));
    let apelidos = read_usize(G_HUMAN_MANAGER);
    let common = if apelidos != 0 && exe::human_manager_has_nickname(apelidos, person, (0) as u32) != 0 { exe::human_manager_get_nickname(apelidos, person, (0) as u32) } else { person.common_name() };
    write_u8(target, 0);
    if !(1..=7).contains(&e) {
        database_error_box(0x3cb9);
        return 0;
    }
    let (c, n, s) = (has_text(common), has_text(nome), has_text(sobrenome));
    let letra = |p: usize| read_i8(p) as i32;
    let copy = |p: usize| copy_formatted_name(target, p);
    // the original’s fallbacks test the common name again after the surname: no effect (it was already empty)
    match e {
        1 | 7 => {
            if e == 1 && c {
                copy(common);
            } else if n && s {
                fmt(target, 0x98f0b8, nome, sobrenome); // "%s %s"
            } else if s {
                copy(sobrenome);
            } else if c {
                copy(common);
            } else if n {
                copy(nome);
            }
        }
        2 | 3 | 4 => {
            if c {
                copy(common);
            } else if n && s {
                match e {
                    2 => fmt(target, 0x9b7410, letra(nome), sobrenome), // "%c.%s"
                    3 => fmt(target, 0x98f6ac, sobrenome, nome),        // "%s, %s"
                    _ => fmt(target, 0x9b7408, sobrenome, letra(nome)), // "%s, %c"
                };
            } else if s {
                copy(sobrenome);
            } else if n {
                copy(nome);
            }
        }
        5 => {
            if c {
                copy(common);
            } else if s {
                copy(sobrenome);
            } else if n {
                copy(nome);
            }
        }
        _ => {
            // 6: iniciais
            if c {
                fmt(target, 0x99ec1c, letra(common)); // "%c"
            } else if n && s {
                fmt(target, 0x9b7400, letra(nome), letra(sobrenome)); // "%c%c"
            } else if s {
                fmt(target, 0x99ec1c, letra(sobrenome));
            } else if n {
                fmt(target, 0x99ec1c, letra(nome));
            }
        }
    }
    1
}

/// The colours of `kit` (byte: 1 home `club::FORE_COLOUR1`/`club::BACK_COLOUR1`, 2 away +0x8b/+0x8f, 3 third
/// +0x93/+0x97; 2 and 3 with one of the two colours missing: the home ones swapped) of `club` as screen pixels
/// (`exe::graphics_rgb_to_pixel` with bytes `colour::RED`, `colour::GREEN`, `colour::BLUE` of the colour and format 0):
/// `front` and `bottom`, which start with [`G_GUI_COLOUR_BLUE`] and [`G_GUI_COLOUR_PALE_GREY`].
///
/// Any other kit: only the defaults. Returns 1. Null club: the defaults, the error box `Database.cpp 13328` and 0.
/// Original: `database_get_club_kit_colours` (0x53b640, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_get_club_kit_colours(club: usize, kit: u32, front: *mut u16, bottom: *mut u16) -> u32 {
    let club = Club(club);
    if club.is_null() {
        core::ptr::write_unaligned(front, read_u16(G_GUI_COLOUR_BLUE));
        core::ptr::write_unaligned(bottom, read_u16(G_GUI_COLOUR_PALE_GREY));
        database_error_box(0x3410);
        return 0;
    }
    // simplification: the original pushes dwords with only the low byte written (the rest is stack garbage);
    // 0x5e4800 does & 0xff on all three, so the extended bytes give the same pixel
    core::ptr::write_unaligned(front, read_u16(G_GUI_COLOUR_BLUE));
    core::ptr::write_unaligned(bottom, read_u16(G_GUI_COLOUR_PALE_GREY));
    let (a, b) = match kit as u8 {
        1 => (club.fore_colour1(), club.back_colour1()), // casa
        2 | 3 => {
            let d = if kit as u8 == 2 { 0x8b } else { 0x93 };
            let (a, b) = (read_usize(club.addr() + d), read_usize(club.addr() + (d + 4)));
            if a == 0 || b == 0 { (club.back_colour1(), club.fore_colour1()) } else { (a, b) }
        }
        _ => return 1,
    };
    let pixel = |c: usize| {
        exe::graphics_rgb_to_pixel(read_u8(c + colour::RED) as u32 , read_u8(c + colour::GREEN) as u32 , read_u8(c + colour::BLUE) as u32 , (0) as u32) as u16
    };
    if a != 0 {
        core::ptr::write_unaligned(front, pixel(a));
    }
    if b != 0 {
        core::ptr::write_unaligned(bottom, pixel(b));
    }
    1
}

/// The manager (`manager()`) of `club`; without one, that of the A/B partner (`FN_CLUB_GET_LINKED_B_TEAM` with 0 and
/// 1); without either, an ordinary club gives 0 and a national team (id ≥ [`G_CLUB_COUNT`] − [`G_NATION_COUNT`])
/// repeats with its nation's national team (`exe::database_get_national_team` with `club::NATION`: the under-21 side
/// reaches the senior one).
///
/// Null club (at the start or coming from `exe::database_get_national_team`): the error box `Database.cpp 14666` and
/// 0.
/// Original: `database_get_club_manager` (0x53ca90, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_get_club_manager(club: usize) -> usize {
    let partner: unsafe extern "C" fn(usize, u32, u32) -> usize = core::mem::transmute(FN_CLUB_GET_LINKED_B_TEAM);
    let manager = |c: Club| c.manager().addr();
    let mut c = club;
    loop {
        if c == 0 {
            database_error_box(0x394a);
            return 0;
        }
        let t = manager(Club(c));
        if t != 0 {
            return t; // the club’s manager
        }
        let p = partner(c, 0, 1);
        if p != 0 && manager(Club(p)) != 0 {
            return manager(Club(p));
        }
        if read_i32(c) < read_i32(G_CLUB_COUNT).wrapping_sub(read_i32(G_NATION_COUNT)) {
            return 0;
        }
        c = exe::database_get_national_team(read_usize(c + club::NATION));
    }
}

/// The name of `club` in English: its own name, or its English one from eng.lng when another language is loaded.
///
/// Language ([`G_DATABASE_NAMES_LANGUAGE`]) 0 or 1: its own name (+4). Otherwise the eng.lng table
/// ([`G_ENGLISH_NAME_TABLES`], 79-byte rows from `english_name_tables::CLUB_ROWS`): through the id map
/// [`G_CLUB_ENGLISH_NAME_INDEX_TABLE`] if present, otherwise by id if < the count (+0), otherwise 0.
/// Original: `club_get_english_name` (0x545880, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn club_get_english_name(club: usize) -> usize {
    let language = read_u32(G_DATABASE_NAMES_LANGUAGE);
    if language == 0 || language == 1 {
        return club.wrapping_add(4); // language 0 or 1
    }
    let t = english_name_tables();
    if t == 0 {
        return 0;
    }
    let rows = read_usize(t + english_name_tables::CLUB_ROWS);
    let id = read_i32(club);
    let map = read_usize(G_CLUB_ENGLISH_NAME_INDEX_TABLE);
    if map != 0 {
        let i = read_i32(map.wrapping_add((id as usize).wrapping_mul(4)));
        return rows.wrapping_add((i as usize).wrapping_mul(79));
    }
    if id < read_i32(t) {
        rows.wrapping_add((id as usize).wrapping_mul(79))
    } else {
        0
    }
}

/// Adds `delta` (signed byte) to the morale (`player_morale()`) of the player record (person `player()`), damped near
/// the ends; returns whether it changed.
///
/// Going up above 10, if random(21) (`exe::utils_random`) < morale + delta, adds only random(delta + 1); going down
/// below 10, if random((player `player_sheet::LEADERSHIP` + person `staff::PRESSURE` + person `staff::DETERMINATION`) /
/// 3) > morale + delta, adds random(delta − 1). Clamps to 1..20 (signed byte); with `limitar` and delta > 0, the link
/// with the club (`exe::contract_manager_get_contract_for_club`, person `club_job()`) with `contract::GRIEVANCES` not
/// null prevents going up. Returns 1 if the morale changed. Delta 0: 0, without reading anything.
/// Original: `staff_adjust_morale` (0x544710, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn staff_adjust_morale(person: usize, delta: u32, limitar: u32) -> u32 {
    let person = Staff(person);
    let d = delta as u8 as i8;
    if d == 0 {
        return 0;
    }
    let player = person.player();
    let morale = player.player_morale();
    let sum = morale as i32 + d as i32;
    let simples = morale.wrapping_add(d);
    let mut new = if d > 0 {
        if sum > 10 && exe::utils_random(0x15) < sum { morale.wrapping_add(exe::utils_random(d as i32 + 1) as i8) } else { simples }
    } else if sum < 10 {
        let b = |a: usize| read_i8(a) as i32;
        let ceiling = (b(player.addr() + player_sheet::LEADERSHIP) + b(person.addr() + staff::PRESSURE) + b(person.addr() + staff::DETERMINATION)) / 3;
        if exe::utils_random(ceiling) > sum { morale.wrapping_add(exe::utils_random(d as i32 - 1) as i8) } else { simples }
    } else {
        simples
    };
    new = if new < 1 { 1 } else if new > 20 { 20 } else { new };
    if limitar != 0 && d > 0 {
        let v = Contract(exe::contract_manager_get_contract_for_club(read_usize(G_CONTRACT_MANAGER), person, person.club_job()));
        if !v.is_null() && v.grievances() != 0 && new >= morale {
            new = morale;
        }
    }
    player.set_player_morale(new);
    (new != morale) as u32
}

/// The non-player's bytes (+0x0e..+0x22) in the order of the 21 cells of `database_non_player_to_attribute_vector`'s array (13 before the cut, 8 after).
pub(crate) const NON_PLAYER_ATTRIBUTE_ORDER: [usize; 21] = [
    0x0e, 0x0f, 0x12, 0x13, 0x14, 0x15, 0x16, 0x1a, 0x1c, 0x1d, 0x1f, 0x20, 0x22, 0x11, 0x10, 0x17, 0x18, 0x19, 0x1b,
    0x1e, 0x21,
];

/// Widens (movsx) the attributes of `not_player` (coaching attributes +0x0e..+0x22) into the low 16 bits of the 21
/// three-byte cells of `array` (the 3rd byte of each stays as it is) and writes 13 (the split) into `end` if not null.
///
/// The person is not used. eax on exit: the high 16 bits of the non-player pointer and the last widened attribute
/// (callers do not use it).
/// Original: `database_non_player_to_attribute_vector` (0x53a8b0, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_non_player_to_attribute_vector(not_player: usize, _person: usize, array: usize, end: *mut u8) -> u32 {
    let mut last = 0u16;
    for (k, &d) in NON_PLAYER_ATTRIBUTE_ORDER.iter().enumerate() {
        if k == 13 && !end.is_null() {
            *end = 0xd;
        }
        last = read_i8(not_player + d) as i16 as u16;
        write_u16(array + 3 * k, last);
    }
    (not_player as u32 & 0xffff_0000) | last as u32
}

/// Sets `squad` (byte) in the person's squad flags (`staff::PLAYING_SQUAD`): with club bits (& 3) keeps the national
/// team ones (& 0xc), otherwise keeps the club ones; then adds.
///
/// The original writes twice (the mask and the result). Returns the person (eax).
/// Original: `staff_set_squad_flags` (0x540980, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn staff_set_squad_flags(person: usize, squad: u32) -> usize {
    let person = Staff(person);
    let e = squad as u8;
    let p = (person.addr() + staff::PLAYING_SQUAD) as *mut u8;
    let mantem = if e & 3 != 0 { *p & 0xc } else { *p & 3 };
    *p = mantem;
    *p = mantem | e;
    person.addr()
}

/// qsort comparison of the competition history rows.
///
/// A row without a competition (+4) goes last (a without and b with: 1; a with and b without: −1; both without: 0);
/// then by the competition id (a − b); within the same one, by season (+8, word) from newest to oldest (b − a), unless
/// one of them is −1 (0).
/// Original: `database_compare_comp_history_rows` (0x540780, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_compare_comp_history_rows(a: usize, b: usize) -> i32 {
    let ca = read_usize(a + 4);
    if ca == 0 {
        return (read_usize(b + 4) != 0) as i32;
    }
    let cb = read_usize(b + 4);
    if cb == 0 {
        return -1;
    }
    let d = read_i32(ca).wrapping_sub(read_i32(cb));
    if d != 0 {
        return d; // by competition id
    }
    let ta = read_i16(a + 8);
    let tb = read_i16(b + 8);
    if ta == -1 || tb == -1 {
        return 0;
    }
    tb as i32 - ta as i32 // the newest season first
}

/// As 54 primeiras células do vetor de atributos (`database_player_to_attribute_vector`), na ordem em que a original grava:
/// (deslocamento no registro de jogador, peso). Peso 0 = o zero do começo.
pub(crate) const ATTRIBUTE_VECTOR_CELLS: [(u8, u8); 54] = [
    (0x0f, 0), (0x10, 0), (0x11, 0), (0x12, 0), (0x13, 0), (0x14, 0), (0x15, 0), (0x16, 0), (0x1a, 0),
    (0x17, 0), (0x18, 0), (0x19, 0),
    (0x30, 0), (0x3b, 0), (0x1e, 0), (0x23, 2), (0x24, 0), (0x26, 2), (0x27, 2), (0x2a, 1), (0x2b, 2),
    (0x31, 2), (0x32, 2), (0x33, 2), (0x35, 0), (0x37, 2), (0x38, 2), (0x39, 0), (0x3a, 0), (0x3e, 2),
    (0x41, 0), (0x43, 2),
    (0x28, 2), (0x22, 2), (0x29, 0), (0x40, 2), (0x3d, 0), (0x3c, 0), (0x36, 0), (0x2e, 0), (0x2f, 0),
    (0x25, 0), (0x1f, 0), (0x20, 0), (0x21, 0), (0x1b, 2), (0x1c, 0), (0x1d, 0), (0x2c, 0), (0x2d, 0),
    (0x42, 0), (0x3f, 2), (0x44, 2), (0x34, 0),
];

/// Widens the bytes of the `player` record into a vector of 63 three-byte cells (signed word + weight).
///
/// Zeroes the 63 weights; cells 0..53 by the table `ATTRIBUTE_VECTOR_CELLS` (positions 0..8, sides 9..11, then the
/// attributes, weight 2 on those that count and 1 on +0x2a); cell 54 is `determination()` (+0x58) of `person`. The
/// group ends go to the non-null outputs: positions 9, sides 0xc, weighted 0x20. Returns the vector (eax).
/// Original: `database_player_to_attribute_vector` (0x53a610, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_player_to_attribute_vector(player: usize, person: usize, array: usize, end_of_sides: *mut u8,
                                                   end_of_positions: *mut u8, end_of_the_weighted: *mut u8) -> usize {
    let person = Staff(person);
    for i in 0..0x3f {
        write_u8(array + 3 * i + 2, 0);
    }
    for (i, &(d, peso)) in ATTRIBUTE_VECTOR_CELLS.iter().enumerate() {
        write_i16(array + 3 * i, read_i8(player + d as usize) as i16);
        write_u8(array + 3 * i + 2, peso);
        match i {
            8 if !end_of_positions.is_null() => *end_of_positions = 9,
            11 if !end_of_sides.is_null() => *end_of_sides = 0xc,
            31 if !end_of_the_weighted.is_null() => *end_of_the_weighted = 0x20,
            _ => {}
        }
    }
    write_i16(array + 3 * 54, person.determination() as i16);
    array
}

/// whether the nation is England, Scotland, Ireland, Wales or Northern Ireland
/// Original: `nation_is_uk_or_ireland` (0x5446d0, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn nation_is_uk_or_ireland(nation: usize) -> u32 {
    let g = |a: usize| read_u32(a);
    let id = g(nation);
    (id == g(KEY_NATION_ENGLAND) || id == g(KEY_NATION_SCOTLAND) || id == g(KEY_NATION_REPUBLIC_OF_IRELAND) || id == g(KEY_NATION_WALES) || id == g(KEY_NATION_NORTHERN_IRELAND)) as u32
}

/// Os 23 clubes bascos de `database_is_basque_club` (ponteiros fixos da área 0x9d00a4..), na ordem da original.
pub(crate) const BASQUE_CLUBS: [usize; 23] = [
    0x9d0120, 0x9d0134, 0x9d02e4, 0x9d02e8, 0x9d02ec, 0x9d02f0, 0x9d02f4, 0x9d02f8, 0x9d02fc, 0x9d0304, 0x9d0308,
    0x9d030c, 0x9d0310, 0x9d0314, 0x9d0318, 0x9d031c, 0x9d0320, 0x9d0324, 0x9d0328, 0x9d032c, 0x9d0330, 0x9d0334,
    0x9d0338,
];

/// whether the club is Spanish and one of the 23 Basque clubs named in the code
/// Original: `database_is_basque_club` (0x53d7f0, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_is_basque_club(club: usize) -> u32 {
    let club = Club(club);
    let g = |a: usize| read_u32(a);
    if club.is_null() {
        return 0;
    }
    let nation = club.nation().addr();
    if nation == 0 || g(nation) != g(KEY_NATION_SPAIN) {
        return 0; // outside Spain
    }
    let id = g(club.addr());
    BASQUE_CLUBS.iter().any(|&a| id == g(a)) as u32
}

/// Contract link (`exe::contract_manager_get_contract_for_club`) of the person with the club; with no club given, uses the club of the person's contract
/// (stored in G_CONTRACT_LOOKUP_RESULT); returns (link, club) or (0, 0).
pub(crate) unsafe fn contract_link_for_club(person: usize, club: usize) -> (usize, usize) {
    let mut club = club;
    if club == 0 {
        let c = Contract(exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), person));
        write_usize(G_CONTRACT_LOOKUP_RESULT, c.addr());
        if c.is_null() {
            return (0, 0);
        }
        let id = (c.club() as u32) as usize;
        club = read_usize(G_CLUB_TABLE).wrapping_add(id.wrapping_mul(club::SIZE));
        if club == 0 {
            return (0, 0);
        }
    }
    (exe::contract_manager_get_contract_for_club(read_usize(G_CONTRACT_MANAGER), person, club), club)
}

/// whether the person's link with the club (or the contract club) is transfer listed by the club; job 0xf at a club
/// without a human manager does not count
/// Original: `staff_is_transfer_listed` (0x5444a0, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn staff_is_transfer_listed(person: usize, club: usize) -> u32 {
    let person = Staff(person);
    if person.is_null() {
        return 0;
    }
    let (v, club) = contract_link_for_club(person.addr(), club);
    if v == 0 || read_u8(v + contract::TRANSFER_STATUS) & 1 == 0 {
        return 0;
    }
    if exe::human_manager_is_human_club(club, 1, 1, 0, 0) == 0 && person.job_for_club() == job_kind::PLAYER_COACH {
        return 0;
    }
    1
}

/// whether the person's link with the club (or the contract club) is loan listed
/// Original: `staff_is_loan_listed` (0x544590, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn staff_is_loan_listed(person: usize, club: usize) -> u32 {
    if person == 0 {
        return 0;
    }
    let (v, _) = contract_link_for_club(person, club);
    (v != 0 && *((v + contract::TRANSFER_STATUS) as *const u8) & 2 != 0) as u32
}

/// 1 if the link (`exe::contract_manager_get_contract_for_club`) of `person` with `club` is transfer listed at request
/// (link `transfer_status()`, bit 8).
///
/// Without a club, the contract's club (`exe::contract_manager_get_contract` on [`G_CONTRACT_MANAGER`], stored in
/// [`G_CONTRACT_LOOKUP_RESULT`]; contract `club()` = id in table [`G_CLUB_TABLE`], 581 bytes per club).
/// Original: `staff_is_listed_by_request` (0x544600, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn staff_is_listed_by_request(person: usize, club: usize) -> u32 {
    if person == 0 {
        return 0;
    }
    let mut club = club;
    if club == 0 {
        let c = Contract(exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), person));
        write_usize(G_CONTRACT_LOOKUP_RESULT, c.addr());
        if c.is_null() {
            return 0;
        }
        let id = (c.club() as u32) as usize;
        club = read_usize(G_CLUB_TABLE).wrapping_add(id.wrapping_mul(club::SIZE));
        if club == 0 {
            return 0;
        }
    }
    let v = Contract(exe::contract_manager_get_contract_for_club(read_usize(G_CONTRACT_MANAGER), person, club));
    (!v.is_null() && v.transfer_status() & 8 != 0) as u32
}

/// the 1 to 20 rating of 2 × the attribute byte + the player's current ability
/// Original: `player_attribute_rating` (0x544380, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn player_attribute_rating(player: usize, value: u32) -> u32 {
    let ability = read_i16(player + 5) as i32;
    attribute_rating((ability + 2 * (value as u8 as i8 as i32)) as f64) as u32
}

/// 1 if `club` may have a reserve side.
///
/// Not: national teams (id ≥ [`G_CLUB_COUNT`] − [`G_NATION_COUNT`]), clubs with an A/B partner
/// (`FN_CLUB_GET_LINKED_B_TEAM` with null and 1); in the range of the second national sides (id ≥ [`G_CLUB_COUNT`] − 2
/// × [`G_NATION_COUNT`]), nation Spain, Norway, [`KEY_NATION_ITALY`], Brazil or Argentina, or continent (`continent()`)
/// [`KEY_CONTINENT_OCEANIA`] or [`KEY_CONTINENT_AFRICA`]; in the others, nation Spain, Germany or Portugal. Null club:
/// the error box `Database.cpp 18170` and 0.
/// Original: `database_club_has_reserve_squad` (0x542740, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_club_has_reserve_squad(club: usize) -> u32 {
    let club = Club(club);
    if club.is_null() {
        database_error_box(0x46fa);
        return 0;
    }
    let g = |a: usize| read_u32(a);
    let gi = |a: usize| read_i32(a);
    let id = gi(club.addr());
    if id >= gi(G_CLUB_COUNT).wrapping_sub(gi(G_NATION_COUNT)) {
        return 0; // national team
    }
    if exe::club_get_linked_b_team(club, (0) as u32 as *mut u32, 1) != 0 {
        return 0;
    }
    let nation = club.nation();
    if nation.is_null() {
        return 1;
    }
    let n = g(nation.addr());
    if id >= gi(G_CLUB_COUNT).wrapping_sub(gi(G_NATION_COUNT).wrapping_mul(2)) {
        if [KEY_NATION_SPAIN, KEY_NATION_NORWAY, KEY_NATION_ITALY, KEY_NATION_BRAZIL, KEY_NATION_ARGENTINA].iter().any(|&a| n == g(a)) {
            return 0;
        }
        let continent = nation.continent();
        if continent != 0 && (g(continent) == g(KEY_CONTINENT_OCEANIA) || g(continent) == g(KEY_CONTINENT_AFRICA)) {
            return 0;
        }
        return 1;
    }
    if n == g(KEY_NATION_SPAIN) || n == g(KEY_NATION_GERMANY) || n == g(KEY_NATION_PORTUGAL) {
        return 0; // Espanha, Alemanha, Portugal
    }
    1 // pode
}

/// How far `who_ve` (the viewer) stands from `person`, which picks the reputation.
///
/// 0 = same club or clubs of the same nation (`club_job()`, club `nation()`) → the home one; 2 = same nation
/// (`nation()`) or not foreign in it (`exe::database_is_staff_foreign`) → the current one; 3 = not foreign in the
/// nation of the person's club, or player reputation (`player()`, +9) + reputation of the viewer's club
/// (`reputation()`) ≥ 14000 → the average; 4 (no viewer, viewer among the last 16 ids (id ≥ [`G_STAFF_COUNT`] − 16) =
/// human managers, no data or no club) → the world one.
///
/// Only al is returned (callers use al).
/// Original: `database_get_reputation_scope` (0x5408c0, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_get_reputation_scope(person: usize, who_ve: usize) -> u8 {
    let who_ve = Staff(who_ve);
    let person = Staff(person);
    if who_ve.is_null() {
        return 4;
    }
    let club = person.club_job();
    if !club.is_null() {
        if club == who_ve.club_job() {
            return 0;
        }
        let other = who_ve.club_job();
        if !other.is_null() && club.nation() == other.nation() {
            return 0;
        }
    }
    let nation = person.nation();
    if nation == who_ve.nation() {
        return 2; // same nation
    }
    if exe::database_is_staff_foreign(who_ve, nation, 1) == 0 {
        return 2;
    }
    let club = person.club_job();
    if !club.is_null() && exe::database_is_staff_foreign(who_ve, club.nation().addr(), 1) == 0 {
        return 3;
    }
    if read_i32(who_ve.addr()) >= read_i32(G_STAFF_COUNT).wrapping_sub(16) {
        return 4;
    }
    let player = person.player();
    if player.is_null() {
        return 4;
    }
    let club_of_who_ve = who_ve.club_job();
    if club_of_who_ve.is_null() {
        return 4;
    }
    let sum = read_i16(player.addr() + 9) as i32 + club_of_who_ve.reputation() as i32;
    if sum >= 0x36b0 {
        3
    } else {
        4
    }
}

/// The reputation of `person` as seen by `who_ve`, by the scope (`exe::database_get_reputation_scope`): from the player
/// data (`player()`: home `player_sheet::HOME_REPUTATION` +9, current `player_sheet::CURRENT_REPUTATION` +0xb, world
/// `player_sheet::WORLD_REPUTATION` +0xd) or, with `not_player`, from the non-player data (`non_player()`:
/// `non_player::HOME_REPUTATION` +8, `non_player::CURRENT_REPUTATION` +0xa, `non_player::WORLD_REPUTATION` +0xc).
///
/// 4 → world, 2 → home, 0 → current, 3 → half the world + half the home, other → half the current + half the home
/// (truncating divisions). Only ax is returned.
/// Original: `database_get_staff_reputation_for_viewer` (0x5407e0, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_get_staff_reputation_for_viewer(person: usize, who_ve: usize, not_player: u32) -> u16 {
    let person = Staff(person);
    let e = exe::database_get_reputation_scope(person, who_ve);
    let (dados, atual) = if not_player != 0 {
        (person.non_player().addr(), 8)
    } else {
        (person.player().addr(), 9)
    };
    // r(0) atual, r(2) nacional, r(4) mundial
    let r = |d: usize| read_i16(dados + atual + d) as i32;
    (match e {
        4 => r(4),
        2 => r(0), // escopo 2: a atual
        0 => r(2),
        3 => r(4) / 2 + r(0) / 2,
        _ => r(2) / 2 + r(0) / 2,
    }) as u16
}

/// 1 if `person` is foreign in `nation` (null: 1).
///
/// Not foreign with the nation as first (`nation()`) or second nationality (`second_nation()`). With `groups`, also not
/// foreign: among England, Scotland, Wales, Northern Ireland and Ireland (British Isles); between Australia and
/// [`KEY_NATION_NEW_ZEALAND`]; in [`KEY_NATION_ITALY`] with the nation [`KEY_NATION_UKRAINE`]; and in Portugal someone
/// who is not from the EU (`exe::database_is_staff_eu_national`) with a contract (`exe::contract_manager_get_contract`
/// on [`G_CONTRACT_MANAGER`]) that started up to 1/1/1998 (Date `exe::date_date_549f70`; contract `date_started()` day,
/// `date_started_year()` year).
/// Original: `database_is_staff_foreign` (0x53d980, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_is_staff_foreign(person: usize, nation: usize, groups: u32) -> u32 {
    let person = Staff(person);
    let g = |a: usize| read_u32(a);
    if nation == 0 {
        return 1;
    }
    let n1 = person.nation();
    if n1 == Nation(nation) {
        return 0;
    }
    let n2 = person.second_nation();
    if n2 == Nation(nation) {
        return 0;
    }
    if groups == 0 {
        return 1;
    }
    let id = g(nation);
    // England, Scotland, Wales, Northern Ireland and Ireland
    let britanica = |x: u32| x == g(KEY_NATION_ENGLAND) || x == g(KEY_NATION_SCOTLAND) || x == g(KEY_NATION_WALES) || x == g(KEY_NATION_REPUBLIC_OF_IRELAND) || x == g(KEY_NATION_NORTHERN_IRELAND);
    if britanica(id) {
        if britanica(g(n1.addr())) {
            return 0;
        }
        if !n2.is_null() && britanica(g(n2.addr())) {
            return 0;
        }
    }
    if !n1.is_null() {
        let (x, y) = (g(KEY_NATION_AUSTRALIA), g(KEY_NATION_NEW_ZEALAND)); // Australia and its pair
        if (id == x || id == y) && (g(n1.addr()) == x || g(n1.addr()) == y) {
            return 0;
        }
    }
    if id == g(KEY_NATION_ITALY) && !n1.is_null() && g(n1.addr()) == g(KEY_NATION_UKRAINE) {
        return 0;
    }
    if id == g(KEY_NATION_PORTUGAL) && exe::database_is_staff_eu_national(person, 0) == 0 {
        let contract = Contract(exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), person));
        if !contract.is_null() {
            let mut d = [0u16; 4];
            let data = exe::date_date_549f70(&mut d, 1, 0, 0x7ce, 0xffff_ffff) as *const u16; // 1/1/1998
            let (day, year) = (core::ptr::read_unaligned(data), core::ptr::read_unaligned(data.add(1)));
            let year_of_contract = contract.date_started_year();
            if year > year_of_contract {
                return 0;
            }
            if year == year_of_contract && day as i16 > (contract.date_started() as i16) {
                return 0;
            }
        }
    }
    1 // estrangeira
}

/// The age of `person` in whole years on `data` (word +0 day of year, +2 year): year − birth year
/// (`date_of_birth_year()`), minus 1 if the birth day (`date_of_birth()`) has not come yet.
///
/// Null person: the error box `Database.cpp 12590` and 0xff. Only ax is returned (callers use al).
/// Original: `database_get_staff_age` (0x53ab90, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_get_staff_age(person: usize, data: *const u16) -> u16 {
    let person = Staff(person);
    if person.is_null() {
        database_error_box(0x312e);
        return 0xff; // the original sets only al: ah is what the box left in eax
    }
    let day_birth = person.date_of_birth() as i32;
    let years = core::ptr::read_unaligned(data.add(1)).wrapping_sub(person.date_of_birth_year());
    let years = if day_birth - core::ptr::read_unaligned(data as *const i16) as i32 > 0 {
        years.wrapping_sub(1) // has not had a birthday yet
    } else {
        years
    };
    // fix (DEFEITOS_DO_ORIGINAL 0x53ab90): the callers keep the signed byte (staff +0x18, movsx of al); from 128 the age
    // turned to -128 and every age test answered as for a child; as cm0102-bosman-edition does, 127 above 127
    if (years as i16) > 127 {
        fixed!("0x53ab90", "age {} kept at 127", years as i16);
        return 127;
    }
    years
}

/// whether the nation has free transfers: new FIFA rules, Brazil, or Europe except Poland, Turkey, Croatia and Russia
/// Original: `nation_allows_free_transfers` (0x544670, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn nation_allows_free_transfers(nation: usize) -> u32 {
    let nation = Nation(nation);
    let g = |a: usize| read_u32(a);
    if read_u8(G_FIFA_TRANSFER_RULES_IN_FORCE) == 1 {
        return 1;
    }
    let id = g(nation.addr());
    if id == g(KEY_NATION_BRAZIL) {
        return 1; // Brasil
    }
    let continent = nation.continent();
    if continent == 0 {
        return 0;
    }
    if id == g(KEY_NATION_POLAND) || id == g(KEY_NATION_TURKEY) || id == g(KEY_NATION_CROATIA) || id == g(KEY_NATION_RUSSIA) {
        return 0;
    }
    (g(continent) == g(KEY_CONTINENT_EUROPE)) as u32 // Europa
}

/// 1 if `person` counts as an EU national for a club of `nation_of_club`.
///
/// Nationality (`nation()`) or second nationality (`second_nation()`) with the EU mark (nation `group_membership()` =
/// `nation_group::EEC`) or Switzerland ([`KEY_NATION_SWITZERLAND`]); in Germany, any European (nation `continent()` =
/// the continent [`KEY_CONTINENT_EUROPE`] in table [`G_CONTINENT_TABLE`], 198 bytes); in [`KEY_NATION_ITALY`],
/// everyone; in Denmark, [`KEY_NATION_ICELAND`], Norway and [`KEY_NATION_LIECHTENSTEIN`].
/// Original: `database_is_staff_eu_national` (0x53d740, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_is_staff_eu_national(person: usize, nation_of_club: usize) -> u32 {
    let person = Staff(person);
    let g = |a: usize| read_u32(a);
    let n = person.nation();
    if n.group_membership() == nation_group::EEC { return 1; } // EU nationality
    let id = g(n.addr());
    if id == g(KEY_NATION_SWITZERLAND) {
        return 1;
    }
    let n2 = person.second_nation();
    if !n2.is_null() && n2.group_membership() == nation_group::EEC {
        return 1;
    }
    if nation_of_club == 0 {
        return 0;
    }
    let c = g(nation_of_club);
    if c == g(KEY_NATION_GERMANY) {
        let europa = read_usize(G_CONTINENT_TABLE).wrapping_add((g(KEY_CONTINENT_EUROPE) as usize).wrapping_mul(0xc6));
        if n.continent() == europa {
            return 1;
        }
    }
    if c == g(KEY_NATION_ITALY) {
        return 1;
    }
    if c == g(KEY_NATION_DENMARK) && (id == g(KEY_NATION_ICELAND) || id == g(KEY_NATION_NORWAY) || id == g(KEY_NATION_LIECHTENSTEIN)) {
        return 1;
    }
    0
}

/// 1 if the link (`exe::contract_manager_get_contract_for_club`) of `person` with `club` is transfer listed, by the
/// club or at request (link `transfer_status()`, bits 1 and 8).
///
/// Without a club, the contract's club (`exe::contract_manager_get_contract` on [`G_CONTRACT_MANAGER`], stored in
/// [`G_CONTRACT_LOOKUP_RESULT`]; contract `club()` = club id in table [`G_CLUB_TABLE`], 581 bytes per club).
/// Original: `staff_is_transfer_listed_or_requested` (0x544520, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn staff_is_transfer_listed_or_requested(person: usize, club: usize) -> u32 {
    if person == 0 {
        return 0;
    }
    let mut club = club;
    if club == 0 {
        let c = Contract(exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), person));
        write_usize(G_CONTRACT_LOOKUP_RESULT, c.addr());
        if c.is_null() {
            return 0;
        }
        let id = (c.club() as u32) as usize;
        club = read_usize(G_CLUB_TABLE).wrapping_add(id.wrapping_mul(club::SIZE));
        if club == 0 {
            return 0;
        }
    }
    let v = Contract(exe::contract_manager_get_contract_for_club(read_usize(G_CONTRACT_MANAGER), person, club));
    (!v.is_null() && v.transfer_status() & 9 != 0) as u32
}

/// 1-20 rating of a relative attribute value: x = v*0.05 + 10; (x^2*0.1 + x)/3 + 0.5, clamped 1..20, truncated.
pub(crate) unsafe fn attribute_rating(v: f64) -> u8 {
    let x = v * read_f64(rdata::F64_0_05) + read_f64(rdata::F64_10);
    let z = (x * x * read_f64(rdata::F64_0_1) + x) * read_f64(rdata::F64_0_3333333333) + read_f64(rdata::F64_0_5); // arredonda;
    let (minimo, maximo) = (read_f64(rdata::F64_1), read_f64(rdata::F64_20));
    ftol(if z > minimo {
        if z < maximo || on(Opt::AttributesOver20) {
            z
        } else {
            maximo
        }
    } else {
        minimo
    }) as u8
}

/// The player `attribute` (1..31) as 1 to 20.
///
/// Some are the byte of the `player` record; the relative ones give the rating (`attribute_rating`) of 2 × byte +
/// current ability (+5), or of 2 × byte + ability × 0.1 (`rdata::F64_0_1`) depending on the goalkeeper
/// (`player_sheet::GOALKEEPER`: = 20 or < 15); 10 is `determination()` (+0x58) of `person`; some go to
/// `exe::player_attribute_rating` (or `exe::player_attribute_rating_with_scaled_ability`). No person, no player or
/// attribute out of range: the error box `Database.cpp 18684` (no person or attribute) or `18691` (no player) and
/// 0xff. Only al is returned.
/// Original: `staff_compute_player_attribute` (0x543540, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn staff_compute_player_attribute(person: usize, player: usize, attribute: u32) -> u8 {
    let player = PlayerSheet(player);
    let person = Staff(person);
    let a = attribute as u8 as i8;
    if person.is_null() || !(1..=0x1f).contains(&a) || player.is_null() {
        database_error_box(if player.is_null() && !person.is_null() && (1..=0x1f).contains(&a) { 0x4903 } else { 0x48fc });
        return 0xff;
    }
    // simplification: the original pushes the whole register with the byte at the bottom; both only read the byte
    let byte = |d: usize| read_i8(player.addr() + d) as u8;
    let ability = read_i16(player.addr() + 5) as i32;
    let rating = |d: usize| attribute_rating((2 * read_i8(player.addr() + d) as i32 + ability) as f64);
    let rating_h = |d: usize| attribute_rating(ability as f64 * read_f64(rdata::F64_0_1) + (2 * read_i8(player.addr() + d) as i32) as f64);
    let goalkeeper = player.goalkeeper();
    match a {
        1 => byte(player_sheet::ACCELERATION),
        2 => byte(player_sheet::AGGRESSION),
        3 => byte(player_sheet::AGILITY),
        4 => rating(player_sheet::ANTICIPATION),
        5 => byte(player_sheet::BALANCE),
        6 => byte(player_sheet::BRAVERY),
        7 => if goalkeeper == 20 { rating_h(player_sheet::VISION) } else { rating(player_sheet::VISION) },
        8 => if goalkeeper == 20 { rating_h(player_sheet::CROSSING) } else { rating(player_sheet::CROSSING) },
        9 => rating(player_sheet::DECISIONS),
        10 => person.determination() as u8 ,
        11 => if goalkeeper == 20 { rating_h(player_sheet::DRIBBLING) } else { rating(player_sheet::DRIBBLING) },
        12 => if goalkeeper == 20 { exe::player_attribute_rating_with_scaled_ability(player, byte(player_sheet::FINISHING) as u32) } else { exe::player_attribute_rating(player, byte(player_sheet::FINISHING) as u32) },
        13 => byte(player_sheet::FLAIR),
        14 => if goalkeeper < 15 { rating_h(player_sheet::HANDLING) } else { rating(player_sheet::HANDLING) },
        15 => rating(player_sheet::HEADING),
        16 => byte(player_sheet::LEADERSHIP),
        17 => byte(player_sheet::JUMPING),
        18 => exe::player_attribute_rating(player, byte(player_sheet::LONG_SHOTS) as u32),
        19 => if goalkeeper == 20 { rating_h(player_sheet::MARKING) } else { rating(player_sheet::MARKING) },
        20 => if goalkeeper == 20 { rating_h(player_sheet::MOVEMENT) } else { rating(player_sheet::MOVEMENT) },
        21 => byte(player_sheet::PLAYER_PACE),
        22 => rating(player_sheet::PASSING),
        23 => rating(player_sheet::POSITIONING),
        24 => if goalkeeper < 15 { rating_h(player_sheet::REFLEXES) } else { exe::player_attribute_rating(player, byte(player_sheet::REFLEXES) as u32) },
        25 => byte(player_sheet::FREE_KICKS),
        26 => byte(player_sheet::STAMINA),
        27 => byte(player_sheet::STRENGTH),
        28 => exe::player_attribute_rating(player, byte(player_sheet::TACKLING) as u32),
        29 => byte(player_sheet::TEAMWORK),
        30 => byte(player_sheet::TECHNIQUE),
        _ => byte(player_sheet::WORK_RATE),
    }
}

/// a player attribute of the person, from the person's player data (`staff_compute_player_attribute`); null person
/// or attribute outside 1..0x1f: the error box `Database.cpp 18454` and 0xff
/// Original: `staff_get_player_attribute` (0x5431e0, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn staff_get_player_attribute(person: usize, attribute: u32) -> u8 {
    let person = Staff(person);
    let a = attribute as u8 as i8;
    if person.is_null() || !(1..=0x1f).contains(&a) {
        database_error_box(0x4816);
        return 0xff;
    }
    // the original routine pushes the whole argument, as it came
    exe::staff_compute_player_attribute(person, person.player(), attribute)
}

/// `save_database_for_game(save, a4, type)`: step 1 of `save_game_data`: `save_database(save, 1, a4, type)` (`exe::save_database`,
/// into the container), the database tables, returning its result.
///
/// Was turned off (DESLIGADAS) until 2026-10-31, when the test criterion changed and the list was emptied: save_database writes into index.dat 408 bytes of unset locals (pointer garbage,
/// from +0x5cb); called from this copy it runs on the private stack and the garbage written changes (proof of the save
/// of the 219th batch). It came back with the new criterion.
/// Original: `save_database_for_game` (0x524d30, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn save_database_for_game(save: usize, a4: u32, kind: u32) -> u32 {
    covered!("save write database");
    exe::save_database(save, 1, a4, kind)
}

// simplification: writes the database tables into the container; it does not run twice. Original only; the copy
// takes the branch and is proven by the save proof.

/// load_game_data step 2: load_database(save, shared, 1), the database read from the container
/// Original: `load_database_from_stream` (0x524d10, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn load_database_from_stream(save: usize, shared: u32) -> u32 {
    covered!("save load database");
    exe::load_database(save, shared, 1)
}

// simplification: loads the whole database from the container (allocates the tables); does not run twice. Only the
// original; the copy carries the branch (the load step of the save proof exercises it).

// simplification: destroys all subsystems and deletes the *.tmp; does not run twice. Original only; the
// the copy takes the branch and runs in Rust mode (career start, end of quick start).

/// reads global `G_DATABASE_NAMES_LANGUAGE`
/// Original: `database_global_9b5984` (0x535920, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_global_9b5984() -> u32 {
    read_u32(G_DATABASE_NAMES_LANGUAGE)
}

/// Appends the C string at `src` to the C string at `dst`.
pub(crate) unsafe fn append_c_string(dst: usize, src: usize) {
    copy_c_string(dst + c_string_len(dst), src);
}

/// Like `compare_com_comentarios`, also comparing the `extra` regions (besides the RNG state).
pub(crate) unsafe fn compare_with_commentary_at(extra: &[(usize, usize)], original: impl FnOnce(), rust: impl FnOnce(AddEventCall)) -> (bool, usize) {
    use std::sync::atomic::Ordering::Relaxed;
    // inside another comparison that is recording (a ported routine calls another that narrates, or a
    // tape recording is open): only the original runs, and its comments go into the outer recording
    if RECORDING_6D6F70.load(Relaxed) || is_recording() {
        original();
        return (true, 0);
    }
    TAPE_6D6F70.lock().unwrap_or_else(|e| e.into_inner()).clear();
    let tape_lock = core::cell::RefCell::new(Vec::new());
    let sequencia = core::cell::Cell::new(true);
    let mut reg = crate::rng::STATE_REGIONS.to_vec();
    reg.extend_from_slice(extra);
    let (_, _, igual, _, _) = crate::comparison::side_by_side(
        &reg,
        || {
            RECORDING_6D6F70.store(true, Relaxed);
            original();
            RECORDING_6D6F70.store(false, Relaxed);
            *tape_lock.borrow_mut() = core::mem::take(&mut *TAPE_6D6F70.lock().unwrap_or_else(|e| e.into_inner()));
        },
        || {
            let gravadas = tape_lock.borrow();
            let mut prox = gravadas.iter();
            crate::rng::without_counting(|| {
                rust(&mut |t, a| match prox.next() {
                    Some((gt, ga, depois)) if *gt == t && same_arguments(ga, &a) => depois.write_back(),
                    _ => sequencia.set(false),
                })
            });
            if prox.next().is_some() {
                sequencia.set(false);
            }
        },
    );
    let n = tape_lock.borrow().len();
    (igual && sequencia.get(), n)
}

pub(crate) fn same_arguments(a: &[u32; 7], b: &[u32; 7]) -> bool {
    (0..7).all(|i| a[i] & MASK_6D6F70[i] == b[i] & MASK_6D6F70[i])
}

/// 0x6d6f70 reads the 1st argument as a word and the 3rd to 6th as bytes: the rest is stack garbage.
pub(crate) const MASK_6D6F70: [u32; 7] = [0xffff, u32::MAX, 0xff, 0xff, 0xff, 0xff, u32::MAX];

/// `database_compare_staff_by_birth_date(a, b)`: qsort comparison of person pointers by date of birth, oldest first,
/// then by the style-4 name ("surname, first name").
///
/// The birth year (`date_of_birth_year()`, unsigned) decides first: `b`'s later, -1; earlier, 1. Then the day of the
/// year (`date_of_birth()`, signed) the same way. Same date: the two names (`exe::database_format_staff_name` into
/// 0x7d0 bytes, style 4) through the case-insensitive text comparison (`compare_text_nocase`). A null person counts as
/// the default `Date` (day 40 of 1972, `exe::date_date_54a110`) and the empty name. The community map calls the order
/// "youngest first"; the disassembly sorts the oldest first. Used by the squad numbers
/// (`SQUAD_MANAGER::allocate_squad_number` and the squad number list of squad_manager.cpp).
/// Original: `database_compare_staff_by_birth_date` (0x540130, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_compare_staff_by_birth_date(a: usize, b: usize) -> i32 {
    let birth = |p: usize| {
        let s = Staff(read_usize(p));
        if s.is_null() { (40i16, 1972u16) } else { (s.date_of_birth(), s.date_of_birth_year()) } // the default Date
    };
    let ((day_a, year_a), (day_b, year_b)) = (birth(a), birth(b));
    if year_b != year_a {
        return if year_b > year_a { -1 } else { 1 };
    }
    if day_b != day_a {
        return if day_b > day_a { -1 } else { 1 };
    }
    let mut name_a = [0u8; 0x7d0];
    let mut name_b = [0u8; 0x7d0];
    let (pa, pb) = (read_usize(a), read_usize(b));
    if pa != 0 {
        exe::database_format_staff_name(pa, name_a.as_mut_ptr() as usize, 0x7d0, 4); // "surname, first name"
    }
    if pb != 0 {
        exe::database_format_staff_name(pb, name_b.as_mut_ptr() as usize, 0x7d0, 4);
    }
    compare_text_nocase(name_a.as_ptr(), name_b.as_ptr())
}

/// Comparer for `database_compare_staff_by_birth_date`: the order of the original and of the copy.
pub(crate) unsafe extern "C" fn compare_database_compare_staff_by_birth_date(a: usize, b: usize) -> i32 {
    let r = original_fn::<unsafe extern "C" fn(usize, usize) -> i32>(IDX_DATABASE_COMPARE_STAFF_BY_BIRTH_DATE)(a, b);
    let n = database_compare_staff_by_birth_date(a, b);
    SCOREBOARD.record(r == n, || format!("database_compare_staff_by_birth_date({:x}, {:x}) original={} rust={}", a, b, r, n));
    r
}

/// `init_transfer_rule_change_date()`: static initialiser of the exe (runs in the CRT start-up, before WinMain, with
/// the detours already installed by the DLL load): sets `G_TRANSFER_RULE_CHANGE_DATE` to 31 August 2001 and registers
/// its destructor (`destroy_transfer_rule_change_date` 0x524d00, an empty body) with `exe::crt_atexit`.
///
/// The date is read by the daily game loop (the "new transfer system" news), the contracts signed before the change
/// (contract_manager, staff_contracts) and the contract screen.
/// Original: `init_transfer_rule_change_date` (0x524cd0, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn init_transfer_rule_change_date() {
    set_transfer_rule_change_date(G_TRANSFER_RULE_CHANGE_DATE);
    exe::crt_atexit(0x524d00usize); // destroy_transfer_rule_change_date: an empty body
}

/// Comparer for `init_transfer_rule_change_date`: the original runs (it registers the destructor once); the copy writes
/// the date into a local and its 8 bytes are compared with the global's.
pub(crate) unsafe extern "C" fn compare_init_transfer_rule_change_date() {
    original_fn::<unsafe extern "C" fn()>(IDX_INIT_TRANSFER_RULE_CHANGE_DATE)();
    let mut copy = [0u16; 4];
    set_transfer_rule_change_date(copy.as_mut_ptr() as usize);
    let original: [u16; 4] = core::array::from_fn(|k| read_u16(G_TRANSFER_RULE_CHANGE_DATE + 2 * k));
    SCOREBOARD.record(copy == original, || format!("init_transfer_rule_change_date: original={:x?} rust={:x?}", original, copy));
}

/// `staff_add_disliked_staff(person, other, force)`: puts `other` among the person's three disliked staff (preferences
/// `staff_preferences()`: `preferences::STAFF_DISLIKED_STAFF1`..+0x30).
///
/// Nothing when `other` is the person, or with a null person, preferences or other. Already disliked: nothing; one of
/// the three favoured staff (`preferences::STAFF_FAVOURITE_STAFF1`..+0x24): stops being one and the routine stops;
/// otherwise the first free disliked slot; with no free slot, with `force`, a random slot (`random`, 3)
/// (`database_add_to_preference_list`). Used after the match (the media's ratings of a player, the fights and the
/// reserves' complaints), by the injuries and the transfers.
/// Original: `staff_add_disliked_staff` (0x547af0, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn staff_add_disliked_staff(person: usize, other: usize, force: u32) {
    let person = Staff(person);
    if person.addr() == other || person.is_null() {
        return;
    }
    let pref = person.staff_preferences();
    if pref == 0 || other == 0 {
        return;
    }
    let disliked = pref + preferences::STAFF_DISLIKED_STAFF1;
    database_add_to_preference_list(disliked, pref + preferences::STAFF_FAVOURITE_STAFF1, other, list3_contains(disliked, other), force)
}

/// Comparer for `staff_add_disliked_staff`: the favoured and disliked staff (24 bytes) and the random generator, side by
/// side.
pub(crate) unsafe extern "C" fn compare_staff_add_disliked_staff(person: usize, other: usize, force: u32) {
    let o = original_fn::<unsafe extern "C" fn(usize, usize, u32)>(IDX_STAFF_ADD_DISLIKED_STAFF);
    let pref = if person != 0 { Staff(person).staff_preferences() } else { 0 };
    let reg = preference_regions(if pref != 0 { pref + preferences::STAFF_FAVOURITE_STAFF1 } else { 0 });
    let (_, _, same, mo, mr) = crate::comparison::side_by_side_light(&reg, || o(person, other, force),
        || crate::rng::without_counting(|| staff_add_disliked_staff(person, other, force)));
    SCOREBOARD.record(same, || format!("staff_add_disliked_staff({:x}, {:x}, {}) {:x?} x {:x?}", person, other, force, mo, mr));
}

/// `staff_add_favoured_club(person, club, force)`: puts the club among the person's three favoured clubs (preferences
/// `staff_preferences()`: `preferences::STAFF_FAVOURITE_CLUBS1`..+0xc).
///
/// Null person, preferences or club: nothing. The club already favours the person (`club::FAV_STAFF1`..+0xa3):
/// nothing; the club is one of the person's disliked clubs (`preferences::STAFF_DISLIKED_CLUBS1`..+0x18): it stops
/// being one and the routine stops; otherwise the first free favoured slot (without checking whether it is already
/// among the favoured, as in the original); with no free slot, with `force`, a random slot (`random`, 3)
/// (`database_add_to_preference_list`). Used after the match (the player pleased with his club) and by the transfers.
/// Original: `staff_add_favoured_club` (0x547d90, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn staff_add_favoured_club(person: usize, club: usize, force: u32) {
    let person = Staff(person);
    let club = Club(club);
    if person.is_null() {
        return;
    }
    let pref = person.staff_preferences();
    if pref == 0 || club.is_null() {
        return;
    }
    let club_favours_person = list3_contains(club.addr() + club::FAV_STAFF1, person.addr());
    database_add_to_preference_list(pref + preferences::STAFF_FAVOURITE_CLUBS1, pref + preferences::STAFF_DISLIKED_CLUBS1, club.addr(), club_favours_person, force)
}

/// Comparer for `staff_add_favoured_club`: the favoured and disliked clubs (24 bytes) and the random generator, side by
/// side.
pub(crate) unsafe extern "C" fn compare_staff_add_favoured_club(person: usize, club: usize, force: u32) {
    let o = original_fn::<unsafe extern "C" fn(usize, usize, u32)>(IDX_STAFF_ADD_FAVOURED_CLUB);
    let pref = if person != 0 { Staff(person).staff_preferences() } else { 0 };
    let reg = preference_regions(if pref != 0 { pref + preferences::STAFF_FAVOURITE_CLUBS1 } else { 0 });
    let (_, _, same, mo, mr) = crate::comparison::side_by_side_light(&reg, || o(person, club, force),
        || crate::rng::without_counting(|| staff_add_favoured_club(person, club, force)));
    SCOREBOARD.record(same, || format!("staff_add_favoured_club({:x}, {:x}, {}) {:x?} x {:x?}", person, club, force, mo, mr));
}

/// `eng_lng_load_tables(table)` (thiscall): opens CM3_TEMP\eng.lng (`exe::utils_build_file_path`, `exe::crt_fopen`
/// "rb"); missing file: the Database.cpp error box (line 0x4dd2) and 0.
///
/// Reads the format marker (`exe::utils_read_file_format_marker`: 0xf1fffff1 = big-endian file) and the 8-dword header
/// into +0..+0x1c of the table, byte-swapping each dword when big-endian. Counts that do not match the loaded tables
/// (`eng_lng_counts_match`): closes the file, error box (line 0x4df1) and 0. Otherwise, for each table in file order
/// (`ENG_LNG_TABLES`), `exe::crt_malloc`(count × row size) into its row pointer and, when it came, `exe::crt_fread` of
/// the rows (the row data is never swapped); closes the file and returns 1. Called once, on the first use of an
/// English name (`nation_get_english_name` and its sisters build the 0x40-byte object with the row pointers at zero
/// and keep it in [`G_ENGLISH_NAME_TABLES`]).
/// Original: `eng_lng_load_tables` (0x544fc0, Database.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn eng_lng_load_tables(t: usize) -> u32 {
    let path = exe::utils_build_file_path(0x987da0usize, 0x9b632cusize); // "CM3_TEMP", "eng.lng"
    let file = exe::crt_fopen(path, 0x98f928usize); // "rb"
    if file == 0 {
        database_error_box(0x4dd2);
        return 0;
    }
    let big_endian = exe::utils_read_file_format_marker(file) == 0xf1fffff1;
    exe::crt_fread(t, 0x20, 1, file);
    if big_endian {
        for k in 0..8 {
            write_u32(t + 4 * k, read_u32(t + 4 * k).swap_bytes());
        }
    }
    if !eng_lng_counts_match(t) {
        exe::crt_fclose(file);
        database_error_box(0x4df1);
        return 0;
    }
    for (count, rows, size) in ENG_LNG_TABLES {
        let n = read_u32(t + count);
        let p = exe::crt_malloc(n.wrapping_mul(size));
        write_usize(t + rows, p);
        if p != 0 {
            exe::crt_fread(p, size, n, file);
        }
    }
    exe::crt_fclose(file);
    1
}

/// Comparer for `eng_lng_load_tables`: the original loads into the game's object; the copy loads into a local
/// 0x40-byte object (row pointers at zero, as the callers build it). The answer, the header and each table's rows
/// must match; then the copy's rows are freed (`eng_lng_free_tables`).
pub(crate) unsafe extern "thiscall" fn compare_eng_lng_load_tables(t: usize) -> u32 {
    let r = original_fn::<unsafe extern "thiscall" fn(usize) -> u32>(IDX_ENG_LNG_LOAD_TABLES)(t);
    let mut copy = [0u8; 0x40];
    let c = copy.as_mut_ptr() as usize;
    let n = eng_lng_load_tables(c);
    let rows_equal = |count: usize, rows: usize, size: u32| {
        let (po, pc) = (read_usize(t + rows), read_usize(c + rows));
        let len = read_u32(t + count).wrapping_mul(size) as usize;
        (po == 0) == (pc == 0)
            && (po == 0 || core::slice::from_raw_parts(po as *const u8, len) == core::slice::from_raw_parts(pc as *const u8, len))
    };
    // without the file nothing is read: the game's header is still the garbage of `new`
    let header_equal = r == 0 || (0..0x20).all(|k| read_u8(t + k) == copy[k]);
    let tables_equal = r == 0 || ENG_LNG_TABLES.iter().all(|&(count, rows, size)| rows_equal(count, rows, size));
    SCOREBOARD.record(r == n && header_equal && tables_equal,
        || format!("eng_lng_load_tables: original={} rust={} header {} tables {}", r, n, header_equal, tables_equal));
    eng_lng_free_tables(c);
    r
}

/// Writes the date the new transfer rules come into force (31 August 2001) into `date` (8 bytes, `Date::Date`
/// `exe::date_date_549f70`(date, 31, 7, 2001, -1), months counted from 0).
pub(crate) unsafe fn set_transfer_rule_change_date(date: usize) {
    // 31 August 2001; without unprotected contracts, a year that never comes (CM Patcher's 0x77d1)
    let year = if on(Opt::NoUnprotectedContracts) { 0x77d1 } else { 0x7d1 };
    exe::date_date_549f70(date as *mut [u16; 4], 0x1f, 7, year, u32::MAX);
}

/// True when the eng.lng header counts match the loaded tables: continents, nations, cities, stadiums and staff
/// competitions one by one, and the club plus nation competitions against [`G_CLUB_COMP_COUNT`] − 127; the club
/// count (+0) is not checked.
pub(crate) unsafe fn eng_lng_counts_match(t: usize) -> bool {
    read_u32(t + 4) == read_u32(G_CONTINENT_COUNT)
        && read_u32(t + english_name_tables::NATION_COUNT) == read_u32(G_NATION_COUNT)
        && read_u32(t + english_name_tables::CITY_COUNT) == read_u32(G_CITY_COUNT)
        && read_u32(t + 8).wrapping_add(read_u32(t + english_name_tables::CLUB_COMP_COUNT)) == read_u32(G_CLUB_COMP_COUNT).wrapping_sub(0x7f)
        && read_u32(t + english_name_tables::STADIUM_COUNT) == read_u32(G_STADIUM_COUNT)
        && read_u32(t + english_name_tables::STAFF_COMP_COUNT) == read_u32(0xae2388) // staff competition count
}

/// The eight name tables of eng.lng in file order: (offset of the count in the header, offset of the row pointer in
/// the table object, row size). The counts are the 8 header dwords at +0..+0x1c; the rows go to +0x20..+0x3c.
pub(crate) const ENG_LNG_TABLES: [(usize, usize, u32); 8] = [
    (0x0, english_name_tables::CLUB_ROWS, 0x4f),        // clubs, 79 bytes
    (0x4, 0x24, 0xba),                                  // continents, 186 bytes
    (0x8, english_name_tables::NATION_COMP_ROWS, 0x53), // nation competitions, 83 bytes
    (0xc, english_name_tables::NATION_ROWS, 0x6d),      // nations, 109 bytes
    (0x18, english_name_tables::STADIUM_ROWS, 0x34),    // stadiums, 52 bytes
    (0x10, 0x30, 0x34),                                 // cities, 52 bytes
    (0x1c, english_name_tables::STAFF_COMP_ROWS, 0x4f), // staff competitions, 79 bytes
    (0x14, english_name_tables::CLUB_COMP_ROWS, 0x53),  // club competitions, 83 bytes
];

/// Loads the translated names of the database from the language's .lng in CM3_TEMP.
///
/// Nothing without the nation table or when the names are already in that language ([`G_DATABASE_NAMES_LANGUAGE`]).
/// English (0, 1, 11, 12): eng.lng, and the English-name tables object ([`G_ENGLISH_NAME_TABLES`], kept for the other
/// languages) is freed; the bar has 16 steps when `two_part_bar` (the first half of a switch), 8 otherwise. Any other
/// language first goes back to English (a call to itself with (0, 1)) and then reads its own file in the second half
/// of the bar (steps 9..16 of 16, without starting it again). An unknown language: the Database.cpp error box (line
/// 0x1e37), then the French names. The bar text is "Re-loading Database"; it starts at step 0 except in the second half.
///
/// The file missing: error box (line 0x1e48) and nothing else. Then the format marker and the 8-dword header (byte-
/// swapped in a big-endian file); counts that do not match the loaded tables (the check of `eng_lng_load_tables`): the
/// file is closed, error box (line 0x1e68), the language stays. Otherwise, in file order and a bar step after each:
/// clubs (`lng_load_club_names`), continents, the nation competitions (written to the club competition table before
/// its 127 reserve rows), nations, stadiums (name 51 bytes and clamped gender), cities (name 26 bytes, gender at +0x1e),
/// staff competitions (names only), club competitions; each table read whole into a `malloc` block or, failing that,
/// row by row. The file is closed, the last step shown, the language set, and the pundit list ([`G_PUNDIT_LIST`]), when
/// there is one, rebuilt in the new language (destroyed, deleted and a new one of 10 bytes built; 0 when `new` fails).
///
/// Defects of the original: an unknown language loads the French names after the error box; when the club row block
/// cannot be allocated with the English-name index, the loop runs over the file's count of clubs, not the table's.
/// Original: `database_load_language_names` (0x5339a0, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_load_language_names(language: u32, two_part_bar: u32) {
    if read_usize(G_NATION_TABLE) == 0 || read_u32(G_DATABASE_NAMES_LANGUAGE) == language {
        return;
    }
    covered!("sx08b_1 names reloaded");
    let mut path = [0u8; 0x104];
    let bar: u8;
    if language == 0 || (matches!(language, 1 | 11 | 12)) {
        copy_c_string(path.as_mut_ptr() as usize, exe::utils_build_file_path(0x987da0usize, LANGUAGE_FILES[0])); // "CM3_TEMP"
        bar = (two_part_bar != 0) as u8;
        let t = read_usize(G_ENGLISH_NAME_TABLES);
        if t != 0 {
            covered!("sx08b_1 english name tables freed");
            eng_lng_free_tables(t);
            exe::crt_operator_delete(t);
            write_usize(G_ENGLISH_NAME_TABLES, 0);
        }
    } else {
        let file = match LANGUAGE_FILES.get(language as usize).copied() {
            Some(f) => f,
            None => {
                covered!("sx08b_1 unknown language");
                database_error_box(0x1e37);
                LANGUAGE_FILES[2] // fra.lng
            }
        };
        database_load_language_names(0, 1); // back to the English names first
        copy_c_string(path.as_mut_ptr() as usize, exe::utils_build_file_path(0x987da0usize, file)); // "CM3_TEMP"
        bar = 2;
    }
    let langlib: unsafe extern "C" fn(usize, usize, ...) -> usize = core::mem::transmute(FN_LANGLIB_SPRINTF);
    let mut text = [0u8; 200];
    langlib(text.as_mut_ptr() as usize, 0x9b62e8usize); // "Re-loading Database"
    let total: u32 = if bar != 0 { 16 } else { 8 };
    let first: i32 = if bar >= 2 { 8 } else { 0 };
    let step = |k: i32| exe::screenmanager_send_network_status_message(G_SCREEN_MANAGER, text.as_ptr() as usize, first + k, total, -1);
    if bar < 2 {
        step(0);
    }
    let file = exe::crt_fopen(path.as_ptr() as usize, 0x98f928usize); // "rb"
    if file == 0 {
        database_error_box(0x1e48);
        return;
    }
    let big_endian = exe::utils_read_file_format_marker(file) == 0xf1fffff1;
    let mut header = [0u32; 8];
    exe::crt_fread(header.as_mut_ptr() as usize, 0x20, 1, file);
    if big_endian {
        for v in header.iter_mut() {
            *v = v.swap_bytes();
        }
    }
    if !eng_lng_counts_match(header.as_ptr() as usize) {
        exe::crt_fclose(file);
        database_error_box(0x1e68);
        return;
    }
    let count = |k: usize| header[k] as i32;
    lng_load_club_names(file, count(0), language);
    step(1);
    lng_for_each_row(file, count(1), 0xba, |k, row| lng_apply_continent_row(read_usize(G_CONTINENT_TABLE) + k as usize * 0xc6, row));
    step(2);
    // the nation competitions sit right before the 127 reserve rows of the club competition table
    let nation_comps = count(2);
    lng_for_each_row(file, nation_comps, 0x53, |k, row| {
        let id = k - nation_comps - 0x7f + read_i32(G_CLUB_COMP_COUNT);
        lng_apply_comp_row(read_usize(G_CLUB_COMP_TABLE).wrapping_add((id as usize).wrapping_mul(0x6b)), row);
    });
    step(3);
    lng_for_each_row(file, count(3), 0x6d, |k, row| lng_apply_nation_row(Nation(read_usize(G_NATION_TABLE) + k as usize * nation::SIZE), row));
    step(4);
    lng_for_each_row(file, count(6), 0x34, |k, row| {
        let s = read_usize(G_STADIUM_TABLE) + k as usize * stadium::SIZE;
        if read_u8(row) != 0 {
            lng_strncpy(s + stadium::NAME, row, 0x33);
        }
        write_u8(s + stadium::GENDER_NAME, read_u8(row + lng_name_row::GENDER_NAME));
        lng_clamp_gender(s + stadium::GENDER_NAME);
    });
    step(5);
    lng_for_each_row(file, count(4), 0x34, |k, row| {
        let c = read_usize(G_CITY_TABLE) + k as usize * 0x38; // city record, 56 bytes
        if read_u8(row) != 0 {
            lng_strncpy(c + 4, row, 0x1a); // name
        }
        write_u8(c + city::GENDER_NAME, read_u8(row + lng_name_row::GENDER_NAME));
        lng_clamp_gender(c + city::GENDER_NAME);
    });
    step(6);
    lng_for_each_row(file, count(7), 0x4f, |k, row| {
        let s = read_usize(G_STAFF_COMP_TABLE) + k as usize * 0x65; // staff competition record, 101 bytes
        lng_apply_named_row(s, row);
        lng_clamp_gender(s + competition::GENDER_NAME);
        lng_clamp_gender(s + competition::SHORT_GENDER_NAME);
    });
    step(7);
    lng_for_each_row(file, count(5), 0x53, |k, row| lng_apply_comp_row(read_usize(G_CLUB_COMP_TABLE) + k as usize * 0x6b, row));
    exe::crt_fclose(file);
    step(8);
    let pundits = read_usize(G_PUNDIT_LIST);
    write_u32(G_DATABASE_NAMES_LANGUAGE, language);
    if pundits == 0 {
        return;
    }
    covered!("sx08b_1 pundit list rebuilt");
    pundit_list_destruct(pundits);
    exe::crt_operator_delete(pundits);
    let p = exe::crt_operator_new(10);
    write_usize(G_PUNDIT_LIST, if p != 0 { pundit_list_construct(p, language) } else { 0 });
}

/// Comparer for `database_load_language_names`, side by side on the seven name tables: the original runs (its call to
/// itself for English passes through this comparer again and leaves the original's result), then the tables and the
/// names language go back to before and the copy runs from the same state (the English tables object the original
/// freed stays 0; the pundit list the original built is rebuilt by the copy). The tables, the language, the English
/// tables object and the pundit list must match; the game goes on with the original's tables.
pub(crate) unsafe extern "C" fn compare_database_load_language_names(language: u32, two_part_bar: u32) {
    let before = lng_snapshot();
    let language_before = read_u32(G_DATABASE_NAMES_LANGUAGE);
    original_fn::<unsafe extern "C" fn(u32, u32)>(IDX_DATABASE_LOAD_LANGUAGE_NAMES)(language, two_part_bar);
    let original = lng_snapshot();
    let (language_original, english_original, pundits_original) =
        (read_u32(G_DATABASE_NAMES_LANGUAGE), read_usize(G_ENGLISH_NAME_TABLES), read_usize(G_PUNDIT_LIST) != 0);
    lng_restore(&before);
    write_u32(G_DATABASE_NAMES_LANGUAGE, language_before);
    database_load_language_names(language, two_part_bar);
    let copy = lng_snapshot();
    let tables_equal = original == copy;
    let language_copy = read_u32(G_DATABASE_NAMES_LANGUAGE);
    SCOREBOARD.record(tables_equal && language_original == language_copy
            && (english_original == 0) == (read_usize(G_ENGLISH_NAME_TABLES) == 0)
            && pundits_original == (read_usize(G_PUNDIT_LIST) != 0),
        || format!("database_load_language_names({}, {}): tables equal {} (first differing table {:?}) language {} / {}",
            language, two_part_bar, tables_equal, original.iter().zip(&copy).position(|(a, b)| a != b), language_original, language_copy));
    lng_restore(&original);
    write_u32(G_DATABASE_NAMES_LANGUAGE, language_original);
}

/// `strncpy(dst, src, n)` of the game's CRT (pads with NULs up to `n`).
pub(crate) unsafe fn lng_strncpy(dst: usize, src: usize, n: u32) {
    exe::at_9466d0(dst, src as *const u8, n);
}

/// A gender byte of the names: a value below 1 (signed, the "none" 0xff included) becomes 0.
pub(crate) unsafe fn lng_clamp_gender(p: usize) {
    if read_i8(p) < 1 {
        write_u8(p, 0);
    }
}

/// The name, gender and short name of a record laid out like `TComp` (also `TClub`, `TNation`, `TStaffComp`: NAME +4,
/// GENDER_NAME +0x37, SHORT_NAME +0x38, its terminator +0x51, SHORT_GENDER_NAME +0x52) from a .lng row (name +0, gender
/// +0x33, short name +0x34, short gender +0x4e): an empty name keeps the old one; the gender is always taken; an empty
/// short name becomes the first 26 bytes of the name (terminated at +0x51) with the name's gender.
pub(crate) unsafe fn lng_apply_named_row(rec: usize, row: usize) {
    if read_u8(row) != 0 {
        lng_strncpy(rec + competition::NAME, row, 0x33);
    }
    write_u8(rec + competition::GENDER_NAME, read_u8(row + lng_name_row::GENDER_NAME));
    if read_u8(row + lng_name_row::SHORT_NAME) == 0 {
        lng_strncpy(rec + competition::SHORT_NAME, rec + competition::NAME, 0x1a);
        write_u8(rec + competition::SHORT_NAME + 0x19, 0); // the short name's last byte
        write_u8(rec + competition::SHORT_GENDER_NAME, read_u8(rec + competition::GENDER_NAME));
    } else {
        lng_strncpy(rec + competition::SHORT_NAME, row + lng_name_row::SHORT_NAME, 0x1a);
        write_u8(rec + competition::SHORT_GENDER_NAME, read_u8(row + lng_name_row::SHORT_GENDER_NAME));
    }
}

/// A competition from a .lng row of 83 bytes: the names (`lng_apply_named_row`), the three-letter name (+0x53 from row
/// +0x4f, when not empty) and both genders clamped.
pub(crate) unsafe fn lng_apply_comp_row(comp: usize, row: usize) {
    lng_apply_named_row(comp, row);
    if read_u8(row + lng_name_row::THREE_LETTER_NAME) != 0 {
        lng_strncpy(comp + competition::THREE_LETTER_NAME, row + lng_name_row::THREE_LETTER_NAME, 4); // three-letter name
    }
    lng_clamp_gender(comp + competition::GENDER_NAME);
    lng_clamp_gender(comp + competition::SHORT_GENDER_NAME);
}

/// Reads `n` rows of `size` bytes from the .lng file and hands each (index, row) to `apply`: all at once into a
/// `malloc` block, freed after; when `malloc` fails, one row at a time into a stack buffer (the original repeats each
/// loop for that case).
pub(crate) unsafe fn lng_for_each_row(file: usize, n: i32, size: u32, mut apply: impl FnMut(i32, usize)) {
    let rows = exe::crt_malloc((n as u32).wrapping_mul(size));
    if rows == 0 {
        covered!("sx08b_1 rows one by one");
        let mut row = [0u8; 0xba];
        for k in 0..n {
            exe::crt_fread(row.as_mut_ptr() as usize, size, 1, file);
            apply(k, row.as_ptr() as usize);
        }
        return;
    }
    exe::crt_fread(rows, size, n as u32, file);
    for k in 0..n {
        apply(k, rows + k as usize * size as usize);
    }
    exe::crt_free(rows);
}

/// The club names (79-byte rows). With the English-name index ([`G_CLUB_ENGLISH_NAME_INDEX_TABLE`], built by the
/// database cuts: club row → row of the file), club i takes file row index[i]: the whole block read, every club of the
/// table; without the block, one `fseek` per club (to 0x20 + index[i] × 79) for the file's count of clubs, then to the
/// end of the club rows. Without the index, club k takes file row k.
pub(crate) unsafe fn lng_load_club_names(file: usize, n: i32, language: u32) {
    let index = read_usize(G_CLUB_ENGLISH_NAME_INDEX_TABLE);
    if index == 0 {
        lng_for_each_row(file, n, 0x4f, |k, row| lng_apply_club_row(language, k, club_at(k as isize), row));
        return;
    }
    covered!("sx08b_1 club names through the index");
    let file_row = |i: i32| read_i32(index + 4 * i as usize);
    let rows = exe::crt_malloc((n as u32).wrapping_mul(0x4f));
    if rows != 0 {
        exe::crt_fread(rows, 0x4f, n as u32, file);
        let mut i = 0;
        while i < read_i32(G_CLUB_COUNT) {
            lng_apply_club_row(language, i, club_at(i as isize), rows.wrapping_add((file_row(i) as usize).wrapping_mul(0x4f)));
            i += 1;
        }
        exe::crt_free(rows);
        return;
    }
    let mut row = [0u8; 0x4f];
    for i in 0..n {
        exe::crt_fseek(file, file_row(i).wrapping_mul(0x4f).wrapping_add(0x20), 0);
        exe::crt_fread(row.as_mut_ptr() as usize, 0x4f, 1, file);
        lng_apply_club_row(language, i, club_at(i as isize), row.as_ptr() as usize);
    }
    exe::crt_fseek(file, n.wrapping_mul(0x4f).wrapping_add(0x20), 0);
}

/// A continent from a 186-byte row: name (+4, 26 bytes) when not empty, gender (+0x1e), the second name (+0x23, 26),
/// the three-letter name (+0x1f, 4), the long name (+0x3d, 101), its gender (+0xa2), another name (+0xa3, 26) and its
/// gender (+0xbd), each string only when not empty; the first gender clamped.
pub(crate) unsafe fn lng_apply_continent_row(c: usize, row: usize) {
    if read_u8(row) != 0 {
        lng_strncpy(c + 4, row, 0x1a); // name
    }
    write_u8(c + continent::GENDER_NAME, read_u8(row + lng_continent_row::GENDER_NAME)); // name gender
    if read_u8(row + lng_continent_row::ADJECTIVE) != 0 {
        lng_strncpy(c + continent::ADJECTIVE, row + lng_continent_row::ADJECTIVE, 0x1a); // continental name
    }
    if read_u8(row + lng_continent_row::THREE_LETTER_NAME) != 0 {
        lng_strncpy(c + continent::THREE_LETTER_NAME, row + lng_continent_row::THREE_LETTER_NAME, 4); // three-letter name
    }
    if read_u8(row + lng_continent_row::FEDERATION_NAME) != 0 {
        lng_strncpy(c + continent::FEDERATION_NAME, row + lng_continent_row::FEDERATION_NAME, 0x65); // federation name
    }
    write_u8(c + continent::FEDERATION_GENDER_NAME, read_u8(row + lng_continent_row::FEDERATION_GENDER_NAME)); // federation name gender
    if read_u8(row + lng_continent_row::FEDERATION_SHORT_NAME) != 0 {
        lng_strncpy(c + continent::FEDERATION_SHORT_NAME, row + lng_continent_row::FEDERATION_SHORT_NAME, 0x1a); // federation short name
    }
    write_u8(c + continent::FEDERATION_SHORT_GENDER_NAME, read_u8(row + lng_continent_row::FEDERATION_SHORT_GENDER_NAME)); // federation short name gender
    lng_clamp_gender(c + continent::GENDER_NAME);
}

/// A nation from a 109-byte row: the names (`lng_apply_named_row`), the three-letter name (+0x53 from row +0x4f) and
/// the nationality (+0x57 from row +0x53), each when not empty; both genders clamped.
pub(crate) unsafe fn lng_apply_nation_row(nat: Nation, row: usize) {
    let n = nat;
    lng_apply_named_row(n.addr(), row);
    if read_u8(row + lng_name_row::THREE_LETTER_NAME) != 0 {
        lng_strncpy(n.addr() + nation::THREE_LETTER_NAME, row + lng_name_row::THREE_LETTER_NAME, 4);
    }
    if read_u8(row + lng_name_row::NATIONALITY) != 0 {
        lng_strncpy(n.addr() + nation::NATIONALITY, row + lng_name_row::NATIONALITY, 0x1a);
    }
    lng_clamp_gender(n.addr() + nation::GENDER_NAME);
    lng_clamp_gender(n.addr() + nation::SHORT_GENDER_NAME);
}

/// A copy of the bytes of the seven name tables (empty for a table not allocated).
pub(crate) unsafe fn lng_snapshot() -> Vec<Vec<u8>> {
    LNG_NAME_TABLES.iter().map(|&(table, count, size)| {
        let (t, n) = (read_usize(table), read_i32(count).max(0) as usize);
        if t == 0 { Vec::new() } else { core::slice::from_raw_parts(t as *const u8, n * size).to_vec() }
    }).collect()
}

/// Puts the bytes of `lng_snapshot` back.
pub(crate) unsafe fn lng_restore(s: &[Vec<u8>]) {
    for (&(table, _, _), bytes) in LNG_NAME_TABLES.iter().zip(s) {
        let t = read_usize(table);
        if t != 0 {
            core::ptr::copy_nonoverlapping(bytes.as_ptr(), t as *mut u8, bytes.len());
        }
    }
}

/// A club from a .lng row of 79 bytes (`i` = its row in the club table). When the row has a name but no short name, a
/// club whose short name equals its name gets the new name as short name too, if it is shorter than 26 bytes. Then the
/// name (when not empty) and the gender; a short name in the row is taken with its gender; without one, the national
/// teams (the last 2 × nations rows) get the first 26 bytes of the name with the name's gender, and the other clubs keep
/// theirs and get the name's gender only when the short name's first letter equals the name's and the row's short
/// gender is 0xff ("none"), the row's short gender otherwise. Spanish names (language 5) turn a "none" gender into 1 and
/// a "none" short gender into the gender; the other languages clamp both.
pub(crate) unsafe fn lng_apply_club_row(language: u32, i: i32, club: Club, row: usize) {
    let c = club;
    if read_u8(row + lng_name_row::SHORT_NAME) == 0 && read_u8(row) != 0 && lng_c_str(c.addr() + club::NAME) == lng_c_str(c.addr() + club::SHORT_NAME) && lng_c_str(row).len() < 0x1a {
        covered!("sx08b_1 club short name follows the name");
        lng_strncpy(c.addr() + club::SHORT_NAME, row, 0x1a);
    }
    if read_u8(row) != 0 {
        lng_strncpy(c.addr() + club::NAME, row, 0x33);
    }
    c.set_gender_name((read_u8(row + lng_name_row::GENDER_NAME)) as i8);
    if read_u8(row + lng_name_row::SHORT_NAME) != 0 {
        lng_strncpy(c.addr() + club::SHORT_NAME, row + lng_name_row::SHORT_NAME, 0x1a);
        c.set_short_gender_name(read_u8(row + lng_name_row::SHORT_GENDER_NAME));
    } else if i >= read_i32(G_CLUB_COUNT) - 2 * read_i32(G_NATION_COUNT) {
        covered!("sx08b_1 national team short name from the name");
        lng_strncpy(c.addr() + club::SHORT_NAME, c.addr() + club::NAME, 0x1a);
        write_u8(c.addr() + club::SHORT_NAME + 0x19, 0); // the short name's last byte
        c.set_short_gender_name(c.gender_name() as u8);
    } else if c.short_name() == read_u8(c.addr() + club::NAME) && read_u8(row + lng_name_row::SHORT_GENDER_NAME) == 0xff {
        c.set_short_gender_name(c.gender_name() as u8);
    } else {
        c.set_short_gender_name(read_u8(row + lng_name_row::SHORT_GENDER_NAME));
    }
    if language == 5 {
        covered!("sx08b_1 spanish club genders");
        if (c.gender_name() as u8) == 0xff {
            c.set_gender_name(1u8 as i8);
        }
        if c.short_gender_name() == 0xff {
            c.set_short_gender_name(c.gender_name() as u8);
        }
    } else {
        lng_clamp_gender(c.addr() + club::GENDER_NAME);
        lng_clamp_gender(c.addr() + club::SHORT_GENDER_NAME);
    }
}

/// The C string at `p` (up to its NUL).
pub(crate) unsafe fn lng_c_str<'a>(p: usize) -> &'a [u8] {
    core::ffi::CStr::from_ptr(p as *const core::ffi::c_char).to_bytes()
}

/// The tables `database_load_language_names` rewrites: (table pointer, row count, record size).
pub(crate) const LNG_NAME_TABLES: [(usize, usize, usize); 7] = [
    (G_CLUB_TABLE, G_CLUB_COUNT, club::SIZE),
    (G_CONTINENT_TABLE, G_CONTINENT_COUNT, 0xc6),
    (G_NATION_TABLE, G_NATION_COUNT, nation::SIZE),
    (G_STADIUM_TABLE, G_STADIUM_COUNT, stadium::SIZE),
    (G_CITY_TABLE, G_CITY_COUNT, 0x38),
    (G_STAFF_COMP_TABLE, 0xae2388, 0x65), // staff competition count
    (G_CLUB_COMP_TABLE, G_CLUB_COMP_COUNT, 0x6b),
];

/// Cuts the staff, player, non-player and preferences tables by the database size option at the creation of a game.
///
/// Without the nation table: the Database.cpp box (line 0x282) and nothing else. First the extra backroom staff
/// (`database_generate_extra_non_playing_staff`); then a row map (`new`, one pointer per person id; nothing at all
/// when it fails) and the keep flags (`calloc`; fatal box 0x2a2 without them). For sizes other than 1 and 2, the best
/// staff of each nation are marked (`trim_mark_best_staff_per_nation`). Each person gets a new row in table order
/// (`trim_keeps_person`) or is cut (type 6, the reserves, always). The links of the other tables are moved to the new
/// rows (`trim_remap_staff_links`), the people and their sheets compacted (`trim_compact_staff`), the tables resized
/// with the "virtual" staff rows (`trim_resize_tables`); the last 10 non-player rows are copies of random kept ones.
/// The nations' staff counts are recounted (people with a player sheet), the 16 human manager rows moved to the end of
/// the table (after the virtual rows, ids renumbered), the virtual staff created (`trim_create_virtual_staff`) and the
/// summary lines written to the status text (the staff one overwritten by the player one, and printed with 1325 in
/// place of the virtual count).
///
/// Defects of the original: see `trim_keeps_person` (rows read in place of the person) and `trim_resize_tables` (the
/// guard grows the virtual count); with fewer than 16 virtual rows the move of the human manager rows overlaps itself.
/// Original: `database_trim_staff_tables` (0x524d70, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_trim_staff_tables(size: u32) {
    let old_count = read_i32(G_STAFF_COUNT);
    let map = exe::crt_operator_new((old_count as u32).wrapping_mul(4));
    if map == 0 {
        return;
    }
    if read_usize(G_NATION_TABLE) == 0 {
        database_error_box(0x282);
        exe::crt_operator_delete(map);
        return;
    }
    let wide = matches!(size as u8, 1 | 2);
    database_generate_extra_non_playing_staff();
    let keep_flags = exe::crt_calloc(read_u32(G_STAFF_COUNT), 4);
    if keep_flags == 0 {
        database_fatal_error(0x2a2);
    }
    let last = trim_staff(read_i32(G_STAFF_COUNT) - 1);
    if !wide {
        trim_mark_best_staff_per_nation(keep_flags, last);
    }
    let mut dest = read_usize(G_STAFF_TABLE);
    let mut p = dest;
    while p <= last {
        let id = read_i32(p) as usize;
        let row = if read_u8(p + staff::CLASSIFICATION) == 6 {
            0
        } else if trim_keeps_person(p, dest, size as u8, wide, keep_flags) {
            dest += staff::SIZE;
            dest - staff::SIZE
        } else {
            0
        };
        write_usize(map + 4 * id, row);
        p += staff::SIZE;
    }
    exe::crt_free(keep_flags);
    trim_remap_staff_links(map);
    let (kept, players, non_players, prefs) = trim_compact_staff(map);
    let virtual_staff = trim_resize_tables(size, read_i32(G_STAFF_COUNT), kept, players, non_players, prefs);
    for i in 0..10 {
        let from = read_usize(G_NON_PLAYER_TABLE) + exe::utils_random(non_players) as usize * 0x44;
        trim_copy_forward(read_usize(G_NON_PLAYER_TABLE) + (read_i32(G_NON_PLAYER_COUNT) - i - 1) as usize * 0x44, from, 0x44);
    }
    exe::crt_operator_delete(map);
    for k in 0..read_i32(G_NATION_COUNT).max(0) as usize {
        write_u32(read_usize(G_NATION_TABLE) + k * nation::SIZE + nation::NUMBER_STAFF, 0);
    }
    let mut i = 0;
    while i < read_i32(G_STAFF_COUNT) - virtual_staff {
        let s = Staff(trim_staff(i));
        let nation = s.nation();
        if s.player().addr() != 0 && !nation.is_null() {
            nation.set_number_staff(nation.number_staff() + 1);
        }
        i += 1;
    }
    let mut row = read_i32(G_STAFF_COUNT) - 0x10;
    while row < read_i32(G_STAFF_COUNT) {
        trim_copy_forward(trim_staff(row), trim_staff(row - virtual_staff), staff::SIZE);
        write_i32(trim_staff(row), row);
        row += 1;
    }
    trim_create_virtual_staff(virtual_staff);
    let format: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_CRT_SPRINTF);
    format(0xde1f64, 0x9b5a7c, read_i32(G_STAFF_COUNT), 0x52d); // "Staff table has %d(+%d Virtual) entries"
    format(0xde1f64, 0x9b5a60, read_i32(G_PLAYER_DATA_COUNT)); // "Player table has %d entries"
}

pub(crate) unsafe extern "C" fn compare_database_trim_staff_tables(size: u32) {
    original_fn::<unsafe extern "C" fn(u32)>(IDX_DATABASE_TRIM_STAFF_TABLES)(size)
}

/// Copies `bytes` bytes forward, a dword at a time and the rest a byte at a time (`rep movsd` then `movsw`/`movsb`):
/// the original's record copies, whose source and destination may overlap.
pub(crate) unsafe fn trim_copy_forward(dst: usize, src: usize, bytes: usize) {
    let mut k = 0;
    while k + 4 <= bytes {
        write_u32(dst + k, read_u32(src + k));
        k += 4;
    }
    while k < bytes {
        write_u8(dst + k, read_u8(src + k));
        k += 1;
    }
}

/// The person record with id `id` (the staff table before the cut, `staff::SIZE` bytes each).
pub(crate) unsafe fn trim_staff(id: i32) -> usize {
    read_usize(G_STAFF_TABLE).wrapping_add((id as usize).wrapping_mul(staff::SIZE))
}

/// The smaller databases (size not 1 or 2): each nation keeps its best non-players (up to weight × 10 / 15, by current
/// ability +4 of the non-player sheet) and its best players (up to weight × 100 / 15, by current ability of the
/// player sheet), the weight being the nation's reputation clamped to 5..15; those people are marked in `keep_flags`
/// (one dword per person id). The per-nation lists (0x1c8 bytes each: 10 non-player ids, count, weakest slot, 100
/// player ids, count, weakest slot) come from `calloc`; without them, the fatal Database.cpp box (line 0x2ad).
pub(crate) unsafe fn trim_mark_best_staff_per_nation(keep_flags: usize, last: usize) {
    let lists = exe::crt_calloc(read_u32(G_NATION_COUNT), 0x1c8);
    if lists == 0 {
        database_fatal_error(0x2ad);
    }
    let non_player_ability = |id: i32| read_i16(read_usize(trim_staff(id) + staff::NON_PLAYER) + non_player::CURRENT_ABILITY);
    let player_ability = |id: i32| read_i16(read_usize(trim_staff(id) + staff::PLAYER) + player_sheet::CURRENT_ABILITY);
    let mut p = read_usize(G_STAFF_TABLE);
    while p <= last {
        let nation = read_usize(p + staff::NATION);
        if nation != 0 {
            let l = lists + read_i32(nation) as usize * 0x1c8;
            let kind = read_u8(p + staff::CLASSIFICATION);
            let non_player = read_usize(p + staff::NON_PLAYER);
            if (kind == 1 || kind == 3) && non_player != 0 {
                let own = read_i16(non_player + non_player::CURRENT_ABILITY);
                trim_offer_to_list(l, l + trim_nation_list::NON_PLAYER_COUNT, l + trim_nation_list::NON_PLAYER_WEAKEST, trim_nation_weight(nation) * 10 / 15, read_i32(p), own, non_player_ability);
            }
            let player = PlayerSheet(read_usize(p + staff::PLAYER));
            if (kind == 2 || kind == 3) && !player.is_null() {
                let weight = trim_nation_weight(read_usize(p + staff::NATION));
                let own = player.current_ability();
                trim_offer_to_list(l + trim_nation_list::PLAYER_IDS, l + trim_nation_list::PLAYER_COUNT, l + trim_nation_list::PLAYER_WEAKEST, weight * 100 / 15, read_i32(p), own, player_ability);
            }
        }
        p += staff::SIZE;
    }
    for k in 0..read_i32(G_NATION_COUNT).max(0) as usize {
        let l = lists + k * 0x1c8;
        for (ids, count) in [(l, l + trim_nation_list::NON_PLAYER_COUNT), (l + trim_nation_list::PLAYER_IDS, l + trim_nation_list::PLAYER_COUNT)] {
            let mut i = 0;
            while i < read_i32(count) {
                write_u32(keep_flags + 4 * read_i32(ids + 4 * i as usize) as usize, 1);
                i += 1;
            }
        }
    }
    exe::crt_free(lists);
}

/// Whether the cut keeps person `p` (not of type 6), in the original's order of tests and draws (`exe::utils_random`).
/// `dest` is the row the next kept person will take; `size` the database size option, `wide` true for sizes 1 and 2.
///
/// Kept: marked in `keep_flags` (the best per nation), the 16 human manager rows at the end, Collin Samuel and Devon
/// Mitchell. Then, for the smaller sizes, a nation, second nation or club nation whose league is selected
/// (`nation::LEAGUE_SELECTED`); for sizes 1 and 2 the same with draws: the nation selected and (a club out of the lowest
/// division key or 1 in 20), the second nation selected with a club out of it and 1 in 50, the club's nation selected and
/// (out of it or 1 in 35). A national team manager or assistant (job 5 or 12). A club of reputation 7500 or more (sizes 1
/// and 2: also its nation's league standard above 10 and 1 in 3). International caps (sizes 1 and 2: only a non-player
/// of a club of a selected nation). For the smaller sizes, a non-player with ability 150 or potential 150 (or −1, −2),
/// home reputation 160 or current 155; then a non-player of world reputation 150 or a player of current ability 150;
/// except for size 2, a player of potential 150 (or −1, −2), home reputation 160 or current 155; a player of world
/// reputation 150.
///
/// Dropped (sizes 1 and 2): when the nation of the `dest` row has a league standard below 6; a person of China, Mexico,
/// the Czech Republic, South Africa, South Korea, Yugoslavia, Austria or Switzerland, 19 in 20. Size 2: when the `dest`
/// row's nation has a standard below 10 and the person has a player sheet with potential below 40, or 14 in 15
/// otherwise. Sizes 1 and 2: when the `dest` row's player sheet has potential below 80, 11 in 12. The rest kept by
/// chance: 1 in 30 for size 4, 1 in 75 for size 1, 1 in 100 for size 2, never for the others.
///
/// Defect of the original: three tests read the nation and the player sheet of the `dest` row (a person already kept
/// or about to be overwritten), not those of the person judged.
pub(crate) unsafe fn trim_keeps_person(p: usize, dest: usize, size: u8, wide: bool, keep_flags: usize) -> bool {
    let dest = Staff(dest);
    let p = Staff(p);
    let id = read_i32(p.addr());
    if read_u32(keep_flags + 4 * id as usize) != 0 || id >= read_i32(G_STAFF_COUNT) - 16 {
        return true;
    }
    if p.first_name() != 0 && p.second_name() != 0
        && (trim_has_names(p.addr(), 0x9b5ac0, 0x9b5ab8) || trim_has_names(p.addr(), 0x9b5ab0, 0x9b5aa4)) // "Collin" "Samuel", "Devon" "Mitchell"
    {
        covered!("sx08b_2 named exception kept");
        return true;
    }
    let random = |n: i32| exe::utils_random(n);
    let selected = |n: usize| n != 0 && read_u8(n + nation::LEAGUE_SELECTED) != 0;
    let nation = p.nation().addr();
    let second_nation = p.second_nation().addr();
    let club = p.club_job();
    // the club's division is the lowest one (the key) or missing; only asked with a club
    let lowest_division = || {
        let d = club.division().addr();
        d == 0 || read_i32(d) == read_i32(KEY_CLUB_COMP_A_LOWER_DIVISION)
    };
    let club_nation_selected = || !club.is_null() && selected(club.nation().addr());
    if !wide {
        if selected(nation) || selected(second_nation) || club_nation_selected() {
            return true;
        }
    } else if selected(nation) && ((!club.is_null() && !lowest_division()) || random(0x14) == 0)
        || selected(second_nation) && !club.is_null() && !lowest_division() && random(0x32) == 0
        || club_nation_selected() && (!lowest_division() || random(0x23) == 0)
    {
        return true;
    }
    if p.national_job().addr() != 0 && matches!(p.job_for_nation(), 5 | 0xc) {
        return true;
    }
    let big_club = !club.is_null() && club.reputation() >= 0x1d4c;
    if big_club && !wide {
        return true;
    }
    if wide && !club.is_null() {
        let club_nation = club.nation();
        if !club_nation.is_null() && (club_nation.league_standard() as i8) > 10 && club.reputation() >= 0x1d4c && random(3) == 0 {
            return true;
        }
    }
    let kind = p.classification();
    let non_player = p.non_player().addr();
    let player = p.player();
    let np_at_least = |o: usize, v: i16| (kind == 1 || kind == 3) && non_player != 0 && read_i16(non_player + o) >= v;
    let pl_at_least = |o: usize, v: i16| (kind == 2 || kind == 3) && !player.is_null() && read_i16(player.addr() + o) >= v;
    let unknown = |a: usize| matches!(read_i16(a), -1 | -2); // potential not set
    if p.int_apps() != 0 {
        if !wide {
            return true;
        }
    }
    if wide {
        if club_nation_selected() && kind == 1 {
            return true;
        }
    } else if np_at_least(non_player::CURRENT_ABILITY, 0x96)
        || (kind == 1 || kind == 3) && non_player != 0
            && (read_i16(non_player + non_player::POTENTIAL_ABILITY) >= 0x96 || unknown(non_player + non_player::POTENTIAL_ABILITY))
        || np_at_least(non_player::HOME_REPUTATION, 0xa0)
        || np_at_least(non_player::CURRENT_REPUTATION, 0x9b)
    {
        return true;
    }
    if np_at_least(non_player::WORLD_REPUTATION, 0x96) || pl_at_least(player_sheet::CURRENT_ABILITY, 0x96) {
        return true;
    }
    if size != 2
        && ((kind == 2 || kind == 3) && !player.is_null()
            && (player.potential_ability() >= 0x96 || unknown(player.addr() + player_sheet::POTENTIAL_ABILITY))
            || pl_at_least(player_sheet::HOME_REPUTATION, 0xa0)
            || pl_at_least(player_sheet::CURRENT_REPUTATION, 0x9b))
    {
        return true;
    }
    if pl_at_least(player_sheet::WORLD_REPUTATION, 0x96) {
        return true;
    }
    let dest_nation = dest.nation();
    if wide && !dest_nation.is_null() && (dest_nation.league_standard() as i8) < 6 {
        return false;
    }
    if wide && nation != 0 {
        let k = read_i32(nation);
        let minor = [KEY_NATION_CHINA, KEY_NATION_MEXICO, KEY_NATION_CZECH_REPUBLIC, KEY_NATION_SOUTH_AFRICA,
            KEY_NATION_SOUTH_KOREA, KEY_NATION_YUGOSLAVIA, KEY_NATION_AUSTRIA, KEY_NATION_SWITZERLAND];
        if minor.iter().any(|&key| read_i32(key) == k) && random(0x14) != 0 {
            return false;
        }
    }
    if size == 2 && !dest_nation.is_null() && (dest_nation.league_standard() as i8) < 10 && !player.is_null()
        && (player.potential_ability() < 0x28 || random(0xf) != 0)
    {
        return false;
    }
    if size == 1 || size == 2 {
        let dest_player = dest.player();
        if !dest_player.is_null() && dest_player.potential_ability() < 0x50 && random(0xc) != 0 {
            return false;
        }
    }
    match size {
        4 => random(0x1e) == 0,
        1 => random(0x4b) == 0,
        2 => random(100) == 0,
        _ => false,
    }
}

/// Points every staff link of the other tables at the person's new row (`map[old id]`, 0 when cut): the clubs'
/// favoured and disliked staff, chairman, manager, assistant, directors, squad, coaches, scouts and physios; the
/// non-players' 8 staff links (+0x23..+0x3f); the preferences' 6 staff links (+0x1c..+0x30); the staff history's
/// person (+4). The staff competition history keeps ids (+0x12, +0x22, +0x32): the id at the new row, −1 when negative
/// or cut.
pub(crate) unsafe fn trim_remap_staff_links(map: usize) {
    let remap = |a: usize| {
        let s = read_usize(a);
        write_usize(a, if s == 0 { 0 } else { read_usize(map + 4 * read_i32(s) as usize) });
    };
    let each = |table: usize, count: usize, size: usize, fields: &[usize]| {
        let mut i = 0;
        while i < read_i32(count) {
            for &f in fields {
                remap(read_usize(table) + i as usize * size + f);
            }
            i += 1;
        }
    };
    let mut club_fields = vec![club::FAV_STAFF1, club::FAV_STAFF1 + 4, club::FAV_STAFF1 + 8, club::DIS_STAFF1, club::DIS_STAFF1 + 4,
        club::DIS_STAFF1 + 8, club::CHAIRMAN, club::MANAGER, club::ASSISTANT_MANAGER];
    for (start, n) in [(club::DIRECTORS, 3), (club::SQUAD, 50), (club::COACHES, 5), (club::SCOUTS, 7), (club::PHYSIOS, 3)] {
        club_fields.extend((0..n).map(|k| start + 4 * k));
    }
    each(G_CLUB_TABLE, G_CLUB_COUNT, club::SIZE, &club_fields);
    each(G_NON_PLAYER_TABLE, G_NON_PLAYER_COUNT, 0x44, &[0x23, 0x27, 0x2b, 0x2f, 0x33, 0x37, 0x3b, 0x3f]); // staff links
    each(G_PREFERENCES_TABLE, 0xae2370, 0x34, &[0x1c, 0x20, 0x24, 0x28, 0x2c, 0x30]); // preferences count; staff links
    each(G_STAFF_HISTORY_TABLE, G_STAFF_HISTORY_COUNT, 0x11, &[4]); // the person
    let mut i = 0;
    while i < read_i32(G_STAFF_COMP_HISTORY_COUNT) {
        for f in [0x12, 0x22, 0x32] { // winner ids
            let a = read_usize(G_STAFF_COMP_HISTORY_TABLE) + i as usize * 0x3a + f;
            let id = read_i32(a);
            let row = if id < 0 { 0 } else { read_usize(map + 4 * id as usize) };
            write_i32(a, if row == 0 { -1 } else { read_i32(row) });
        }
        i += 1;
    }
}

/// Moves each kept person to its new row (`map[id]`) with the new id, and its player sheet, non-player sheet and
/// preferences to the next rows of their tables (each with its new id, the person pointing at it). Returns the new
/// counts: (staff, players, non-players, preferences).
pub(crate) unsafe fn trim_compact_staff(map: usize) -> (i32, i32, i32, i32) {
    let (mut kept, mut players, mut non_players, mut prefs) = (0, 0, 0, 0);
    let (mut player_row, mut non_player_row, mut prefs_row) =
        (read_usize(G_PLAYER_DATA_TABLE), read_usize(G_NON_PLAYER_TABLE), read_usize(G_PREFERENCES_TABLE));
    let mut k = 0;
    while k < read_i32(G_STAFF_COUNT) {
        let dest = read_usize(map + 4 * k as usize);
        if dest != 0 {
            trim_copy_forward(dest, trim_staff(k), staff::SIZE);
            write_i32(dest, kept);
            kept += 1;
            for (field, row, size, n) in [(staff::PLAYER, &mut player_row, 0x46, &mut players),
                (staff::NON_PLAYER, &mut non_player_row, 0x44, &mut non_players),
                (staff::STAFF_PREFERENCES, &mut prefs_row, 0x34, &mut prefs)]
            {
                let sheet = read_usize(dest + field);
                if sheet != 0 {
                    trim_copy_forward(*row, sheet, size);
                    write_i32(*row, *n);
                    *n += 1;
                    write_usize(dest + field, *row);
                    *row += size;
                }
            }
        }
        k += 1;
    }
    (kept, players, non_players, prefs)
}

/// The rows for "virtual" staff: kept × 2 % (sizes 1 and 2) or 1 % (truncated); when that plus the kept and 1325 passes
/// the old count, the count becomes old + kept + 1325 (0 if negative) — a defect of the original (the guard was meant
/// to shrink it). Sets the new counts (staff kept + virtual, players and preferences + virtual, non-players + 10) and
/// reallocates the four tables (staff and players with 1325 spare rows); a table that moves is the fatal Database.cpp
/// box (lines 0x18e..0x191). Returns the virtual count.
pub(crate) unsafe fn trim_resize_tables(size: u32, old_count: i32, kept: i32, players: i32, non_players: i32, prefs: i32) -> i32 {
    let share = f64::from_bits(if matches!(size, 1 | 2) { 0x3f947ae147ae147b } else { 0x3f847ae147ae147b }); // 0.02, 0.01
    let mut virtual_staff = (kept as f64 * share) as i32;
    if virtual_staff + kept + 0x52d > old_count {
        virtual_staff = old_count + kept + 0x52d;
        if virtual_staff < 0 {
            virtual_staff = 0;
        }
    }
    if on(Opt::YouthIntake) {
        virtual_staff = crate::tweaks::fornada::extra_do_corte(virtual_staff, kept, players, prefs);
    }
    write_i32(G_PLAYER_DATA_COUNT, virtual_staff + players);
    write_i32(G_STAFF_COUNT, kept + virtual_staff);
    write_i32(0xae2370, virtual_staff + prefs); // preferences count
    write_i32(G_NON_PLAYER_COUNT, non_players + 10);
    let count = |g: usize| read_i32(g) as u32;
    // performance (branch desempenho): the rows of the matches played at once kept too, when the table had them (a
    // shrink stays in place; a table that would grow is left as the original sizes it)
    let rows = |table: usize, n: u32, size: u32| {
        let with = (n + 0x52d + PARALLEL_VIRTUAL_ROWS as u32).wrapping_mul(size);
        if with as usize <= crate::vc6crt::msize(read_usize(table)) { with } else { (n + 0x52d).wrapping_mul(size) }
    };
    let moved = [
        (G_STAFF_TABLE, exe::crt_realloc(read_usize(G_STAFF_TABLE), rows(G_STAFF_TABLE, count(G_STAFF_COUNT), staff::SIZE as u32))),
        (G_PLAYER_DATA_TABLE, exe::crt_realloc(read_usize(G_PLAYER_DATA_TABLE), rows(G_PLAYER_DATA_TABLE, count(G_PLAYER_DATA_COUNT), 0x46))),
        (G_NON_PLAYER_TABLE, exe::crt_realloc(read_usize(G_NON_PLAYER_TABLE), count(G_NON_PLAYER_COUNT).wrapping_mul(0x44))),
        (G_PREFERENCES_TABLE, exe::crt_realloc(read_usize(G_PREFERENCES_TABLE), count(0xae2370).wrapping_mul(0x34))),
    ];
    for (row, (table, p)) in (0x18e..).zip(moved) {
        if p != read_usize(table) {
            database_fatal_error(row);
        }
    }
    virtual_staff
}

/// Fills the `virtual_staff` rows before the 16 human manager rows (from the end backwards): no names (−2), born on a
/// random day of 1982 (`exe::crt_rand` × 365 / 32768), the nation of a random kept person that has one (its staff count
/// +1), every link, date (the default date) and attribute cleared, job 11, playing squad 2, classification 2 (player);
/// the next player sheet and preferences row from the end of their tables. Preferences: 1 in 10 get as favourite club
/// the best of 50 random clubs of the nation (reputation + attendance). Player sheet: potential −2 in 1 of 100, else
/// −1 in 1 of 50, else 0; the rest 0.
pub(crate) unsafe fn trim_create_virtual_staff(virtual_staff: i32) {
    let count = read_i32(G_STAFF_COUNT);
    let mut temp = [0u8; 8];
    let set_date = |field: usize, date: usize, temp: &mut [u8; 8]| { exe::date_operator_3d(field, temp.as_mut_ptr() as usize, date); };
    for j in 0..virtual_staff {
        let row = count - j - 0x11;
        let s = Staff(trim_staff(row));
        write_i32(s.addr(), row);
        for f in [staff::FIRST_NAME, staff::SECOND_NAME, staff::COMMON_NAME] {
            write_i32(s.addr() + f, -2);
        }
        s.set_year_of_birth(0x7be);
        let day = ((exe::crt_rand() as i64 * 0x16d) / 0x8000) as u32;
        let mut birth = [0u8; 8];
        let d = exe::new_date(birth.as_mut_ptr() as usize, day, 0x7be);
        set_date(s.addr() + staff::DATE_OF_BIRTH, d, &mut temp);
        let nation = Nation(loop {
            let n = read_usize(trim_staff(exe::utils_random(read_i32(G_STAFF_COUNT) - virtual_staff - 0x10)) + staff::NATION);
            write_usize(s.addr() + staff::NATION, n);
            if n != 0 {
                break n;
            }
        });
        nation.set_number_staff(nation.number_staff() + 1);
        write_u32(s.addr() + staff::SECOND_NATION, 0);
        s.set_int_apps(0);
        s.set_int_goals(0);
        write_u32(s.addr() + staff::NATIONAL_JOB, 0);
        s.set_job_for_nation(0);
        let mut default_date = |field: usize| {
            let mut default = [0u8; 8];
            let d = exe::date_date_54a110(default.as_mut_ptr() as usize);
            set_date(s.addr() + field, d, &mut temp);
        };
        default_date(staff::DATE_JOINED_NATION);
        default_date(0x31); // the national job's second date
        write_u32(s.addr() + staff::CLUB_JOB, 0);
        s.set_job_for_club(0xb);
        default_date(staff::DATE_JOINED_CLUB);
        default_date(staff::DATE_EXPIRES_CLUB);
        s.set_wage((0) as usize);
        s.set_value((0) as usize);
        for f in staff::ADAPTABILITY..=staff::TEMPERAMENT {
            write_u8(s.addr() + f, 0);
        }
        s.set_playing_squad(2);
        s.set_classification(2);
        write_u8(s.addr() + staff::CLUB_VALUATION, 0); // the byte after the classification
        let player = PlayerSheet(read_usize(G_PLAYER_DATA_TABLE) + (read_i32(G_PLAYER_DATA_COUNT) - j - 1) as usize * 0x46);
        write_usize(s.addr() + staff::PLAYER, player.addr());
        let prefs_id = read_i32(0xae2370) - j - 1; // preferences count
        let prefs = read_usize(G_PREFERENCES_TABLE) + prefs_id as usize * 0x34;
        write_u32(s.addr() + staff::NON_PLAYER, 0);
        s.set_staff_preferences(prefs);
        s.set_squad_selected_for(0);
        write_i32(prefs, prefs_id);
        write_u32(prefs + preferences::STAFF_FAVOURITE_CLUBS1, 0);
        if exe::utils_random(10) == 0 {
            covered!("sx08b_2 virtual staff favourite club");
            let mut best = 0usize;
            for _ in 0..0x32 {
                let c = club_at(exe::utils_random(read_i32(G_CLUB_COUNT)) as isize).addr();
                let strength = |c: usize| read_i16(c + club::REPUTATION) as i32 + read_i32(c + club::ATTENDANCE);
                if read_usize(c + club::NATION) == s.nation().addr() && (best == 0 || strength(c) > strength(best)) {
                    best = c;
                }
            }
            write_usize(prefs + preferences::STAFF_FAVOURITE_CLUBS1, best);
        }
        for k in 0..11 {
            write_u32(prefs + 8 + 4 * k, 0); // the other preference slots
        }
        write_i32(player.addr(), read_i32(G_PLAYER_DATA_COUNT) - j - 1);
        write_u8(player.addr() + 4, 0); // the byte before the abilities
        player.set_current_ability(0u16 as i16);
        let potential: i16 = if exe::utils_random(100) == 0 { -2 } else if exe::utils_random(0x32) == 0 { -1 } else { 0 };
        player.set_potential_ability(potential);
        for f in [player_sheet::HOME_REPUTATION, player_sheet::CURRENT_REPUTATION, player_sheet::WORLD_REPUTATION] {
            write_u16(player.addr() + f, 0);
        }
        for k in player_sheet::GOALKEEPER..0x45 {
            write_u8(player.addr() + k, 0); // positions and attributes
        }
    }
}

/// The nation's reputation (+0x8e) clamped to 5..15, the size of its lists of best staff.
pub(crate) unsafe fn trim_nation_weight(nation: usize) -> i32 {
    let nation = Nation(nation);
    let r = nation.reputation();
    if r <= 5 { 5 } else if r as i32 >= 15 { 15 } else { r as i32 }
}

/// One of a nation's lists of best staff (`ids` at `list`, then the count and the slot of the weakest): while the list
/// has room (`cap`), the person goes in, and becomes the weakest when the list was empty or the person is weaker than
/// the weakest; when full, a person stronger than the weakest takes the weakest's slot and the weakest is searched
/// again from the start. `own` is the person's rating and `ability(id)` that of a listed person (signed).
pub(crate) unsafe fn trim_offer_to_list(list: usize, count_at: usize, weakest_at: usize, cap: i32, id: i32, own: i16, ability: impl Fn(i32) -> i16) {
    let n = read_i32(count_at);
    let weakest = || ability(read_i32(list + 4 * read_i32(weakest_at) as usize));
    if n < cap {
        write_i32(list + 4 * n as usize, id);
        if n == 0 || own < weakest() {
            write_i32(weakest_at, n);
        }
        write_i32(count_at, n + 1);
    } else if weakest() < own {
        write_i32(list + 4 * read_i32(weakest_at) as usize, id);
        for k in 0..n {
            if k == 0 || ability(read_i32(list + 4 * k as usize)) < weakest() {
                write_i32(weakest_at, k);
            }
        }
    }
}

/// True when the person's first and second names are those of `first` and `second` (C strings in the exe).
pub(crate) unsafe fn trim_has_names(p: usize, first: usize, second: usize) -> bool {
    let p = Staff(p);
    let s = |a: usize| core::ffi::CStr::from_ptr(a as *const core::ffi::c_char).to_bytes();
    s(p.first_name()) == s(first) && s(p.second_name()) == s(second)
}

/// Writes the whole database: into the saved game's container (`use_zip` ≠ 0; `zip_a`, `zip_b` go to `zopen`) or as
/// .dat files into the folder `folder`. Returns 1, or 0 when a file did not open or a write failed.
///
/// With the database in its linked form (`G_DATABASE_SHARED_ALLOC_MODE` ≠ 0), every pointer field of the club
/// competitions, clubs, nations, officials, stadiums, preferences, non-player sheets, people, staff competitions,
/// people history, cities and competition history first becomes the id of the record it points to (−1 when null; the
/// names give the id at `names::ID`). Then, with a progress step each, the 22 tables in a fixed order: the entry of
/// the table in the loaded index.dat (`g_index_dat_entries`, looked up by table id) is copied to the next slot of the
/// new index; a loaded table without an entry shows the "<table> table valid, but no entry in index.dat" box and is
/// not written; a loaded table with one is written to the file its entry names, with the entry's count, start (0)
/// and version (1 or 2) set. The clubs exclude the national teams (written as their own table), the club
/// competitions exclude the nation competitions and the reserve rows, which follow the nation competitions in their
/// file; the club competition history excludes the nations' rows. Preferences, non-player sheets and player sheets,
/// kept inside the staff file in the database, get their own file ("Preferences.dat", "nonplayer.dat", "player.dat")
/// when their entry names the staff's file, with the start at the position in it, and the preferences take table id
/// 22. Then index.dat (the reserve competition and manager counts, the 22 entries, a 1 byte, 460 bytes, the clubs'
/// English name index or −1, the database language), the pointers back (`resolve_database_indexes(1)`) and, into the
/// container, the `*.lng` files of the temporary folder. A failure stops the save, resolving the pointers back with
/// `resolve_database_indexes(0)`.
///
/// Defects of the original: the 460 bytes after the index.dat entries are its own stack, never set (the copy writes
/// zeros), and so are the entries of tables the loaded index lacks; the stadiums' box says "Continents"; when the
/// staff entry is missing, the preferences, non-players and players compare their file name with a slot picked by
/// an unset local (the copy then keeps the name); a failed write of the index.dat entries closes the file twice (the
/// copy closes it once); the temporary folder is copied into a 260-byte local without a bound (the copy cuts it).
/// Original: `save_database` (0x52dad0, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn save_database(folder: usize, use_zip: i32, zip_a: u32, zip_b: u32) -> u32 {
    covered!("rxdb_1 save database");
    let langlib: unsafe extern "C" fn(usize, usize, ...) -> usize = core::mem::transmute(FN_LANGLIB_SPRINTF);
    let mut text = [0u8; 0x68];
    let text = text.as_mut_ptr() as usize;
    langlib(text, DATABASE_SAVE_PROGRESS_TEXT);
    let progress = |step: i32| exe::screenmanager_send_network_status_message(G_SCREEN_MANAGER, text, step, DATABASE_SAVE_STEPS, -1);
    progress(0);
    if read_u32(G_DATABASE_SHARED_ALLOC_MODE) != 0 {
        database_save_pointers_to_ids();
    }
    let mut out = DatabaseSaveOutput {
        folder, use_zip, zip_a, zip_b,
        entries: [0; DATABASE_SAVE_INDEX_SLOTS * DATABASE_SAVE_ENTRY_SIZE],
        used: 0,
        staff_slot: None,
    };
    let mut saved = Ok(());
    for (k, t) in DATABASE_SAVE_TABLES.iter().enumerate() {
        progress(k as i32 + 1);
        saved = database_save_table(t, &mut out);
        if saved.is_err() {
            break;
        }
    }
    if saved.is_ok() {
        progress(DATABASE_SAVE_TABLES.len() as i32 + 1);
        saved = database_save_index(&mut out);
    }
    if saved.is_err() {
        if read_u32(G_DATABASE_SHARED_ALLOC_MODE) != 0 {
            resolve_database_indexes(0);
        }
        return 0;
    }
    if read_u32(G_DATABASE_SHARED_ALLOC_MODE) != 0 {
        resolve_database_indexes(1);
    }
    if use_zip != 0 {
        database_save_language_files(&out);
    }
    1
}

/// Comparer: writing the database twice would put every table twice into the container.
pub(crate) unsafe extern "C" fn compare_save_database(folder: usize, use_zip: i32, zip_a: u32, zip_b: u32) -> u32 {
    original_fn::<unsafe extern "C" fn(usize, i32, u32, u32) -> u32>(IDX_SAVE_DATABASE)(folder, use_zip, zip_a, zip_b) // simplification: original only
}

/// Turns every pointer field of the database back into the id of the record it points to (the id at +0, or at
/// `names::ID` for the name records; a null pointer becomes −1): the inverse of `resolve_database_indexes`.
pub(crate) unsafe fn database_save_pointers_to_ids() {
    covered!("rxdb_1 database pointers to ids");
    for &(table, count, size, fields) in DATABASE_SAVE_LINKED_TABLES.iter() {
        for i in 0..read_i32(count).max(0) as usize {
            let record = read_usize(table) + i * size;
            for &(offset, slots, id_at) in fields {
                for k in 0..slots {
                    let field = record + offset + 4 * k;
                    let target = read_usize(field);
                    write_i32(field, if target == 0 { -1 } else { read_i32(target + id_at) });
                }
            }
        }
    }
}

/// One table: its index.dat entry (when the database has one) goes to the next slot; a loaded table without an entry
/// shows the box; a loaded table with one is written to its file.
pub(crate) unsafe fn database_save_table(t: &DatabaseSaveTable, out: &mut DatabaseSaveOutput) -> Result<(), ()> {
    let found = database_save_find_entry(t.ids);
    let slot = out.used;
    if let Some(k) = found {
        core::ptr::copy((DATABASE_SAVE_INDEX_ENTRIES + k * DATABASE_SAVE_ENTRY_SIZE) as *const u8, out.entry(slot) as *mut u8, DATABASE_SAVE_ENTRY_SIZE);
        if t.kind == DatabaseSaveKind::Staff {
            out.staff_slot = Some(slot);
        }
    }
    if read_usize(t.table) != 0 {
        match found {
            None => {
                let format: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_CRT_SPRINTF);
                format(0xde1f64, t.no_entry_text, DATABASE_SAVE_INDEX_DAT);
                database_error_box(t.line);
            }
            Some(_) => database_save_table_file(t, out, slot)?,
        }
    }
    if found.is_some() {
        out.used += 1;
    }
    Ok(())
}

/// Writes index.dat: the reserve counts, the 22 entries, a 1 byte, 460 empty bytes, the clubs' English name index
/// (its length and the ids, or −1 without it) and the database language. Err when it did not open or the entries did
/// not go out.
pub(crate) unsafe fn database_save_index(out: &mut DatabaseSaveOutput) -> Result<(), ()> {
    covered!("rxdb_1 database index.dat");
    let f = out.open(DATABASE_SAVE_INDEX_DAT);
    if f == 0 {
        return Err(());
    }
    out.write(DATABASE_SAVE_RESERVE_COMP_COUNT, 4, 1, f);
    out.write(DATABASE_SAVE_RESERVE_MANAGER_COUNT, 4, 1, f);
    let entries = out.entry(0);
    if out.write(entries, DATABASE_SAVE_ENTRY_SIZE as u32, DATABASE_SAVE_INDEX_SLOTS as u32, f) != DATABASE_SAVE_INDEX_SLOTS as u32 {
        out.close(f); // the original closes the file twice here (see the routine's header)
        return Err(());
    }
    let one = 1u8;
    out.write(&one as *const u8 as usize, 1, 1, f);
    let tail = [0u8; DATABASE_SAVE_INDEX_TAIL];
    out.write(tail.as_ptr() as usize, DATABASE_SAVE_INDEX_TAIL as u32, 1, f);
    let english = read_usize(G_CLUB_ENGLISH_NAME_INDEX_TABLE);
    if english == 0 {
        let none = -1i32;
        out.write(&none as *const i32 as usize, 4, 1, f);
    } else {
        out.write(G_CLUB_COUNT, 4, 1, f);
        out.write(english, (read_i32(G_CLUB_COUNT) as u32).wrapping_mul(4), 1, f);
    }
    out.write(G_DATABASE_NAMES_LANGUAGE, 4, 1, f);
    out.close(f);
    Ok(())
}

/// Packs the language files of the temporary folder (`CM3_TEMP`) into the saved game.
pub(crate) unsafe fn database_save_language_files(out: &DatabaseSaveOutput) {
    let path = exe::utils_build_file_path(DATABASE_SAVE_TEMP_KEY, DATABASE_SAVE_EMPTY_TEXT);
    let mut folder = [0u8; 0x104];
    let n = c_string_len(path).min(folder.len() - 1);
    core::ptr::copy(path as *const u8, folder.as_mut_ptr(), n);
    exe::zadd_matching_files(out.folder as *const u8, folder.as_ptr(), DATABASE_SAVE_LNG_PATTERN, out.zip_a, out.zip_b);
}

/// The slot of the first index.dat entry of the database with one of `ids`.
pub(crate) unsafe fn database_save_find_entry(ids: &[i32]) -> Option<usize> {
    (0..DATABASE_SAVE_INDEX_SLOTS)
        .find(|&k| ids.contains(&read_i32(DATABASE_SAVE_INDEX_ENTRIES + k * DATABASE_SAVE_ENTRY_SIZE + DATABASE_SAVE_ENTRY_TABLE_ID)))
}

/// Opens the file of a table (its own one when it shares the staff's), fills its entry (count, start, version) and
/// writes the records. Err when the file did not open or the writer failed (the file closed).
pub(crate) unsafe fn database_save_table_file(t: &DatabaseSaveTable, out: &mut DatabaseSaveOutput, slot: usize) -> Result<(), ()> {
    let entry = out.entry(slot);
    if let DatabaseSaveKind::OwnFile(name, _) = t.kind {
        if let Some(staff) = out.staff_slot {
            let staff_entry = out.entry(staff);
            if database_save_same_name(entry, staff_entry) {
                copy_c_string(entry, name);
            }
        }
    }
    let f = out.open(entry);
    if f == 0 {
        return Err(());
    }
    let start = match t.kind {
        DatabaseSaveKind::OwnFile(_, id) => {
            if let Some(id) = id {
                write_i32(entry + DATABASE_SAVE_ENTRY_TABLE_ID, id);
            }
            if out.use_zip != 0 {
                let ztell: unsafe extern "C" fn(usize) -> i32 = core::mem::transmute(FN_DATABASE_SAVE_ZTELL);
                ztell(f)
            } else {
                exe::crt_ftell(f)
            }
        }
        _ => 0,
    };
    let n = (t.count)();
    write_i32(entry + DATABASE_SAVE_ENTRY_OFFSET, start);
    write_i32(entry + db_index_entry::VERSION, t.version);
    write_i32(entry + db_index_entry::RECORD_COUNT, n);
    let mut written = (t.writer)(f, out.use_zip, read_usize(t.table), n as u32) != 0;
    let reserve = read_i32(DATABASE_SAVE_RESERVE_COMP_COUNT);
    if written && t.kind == DatabaseSaveKind::NationComps && reserve >= 1 {
        // the reserve competition rows, at the end of the club competition table
        let first = read_i32(G_CLUB_COMP_COUNT).wrapping_sub(reserve) as usize;
        written = db_files_write_comps(f, out.use_zip, read_usize(G_CLUB_COMP_TABLE).wrapping_add(first.wrapping_mul(DATABASE_SAVE_COMP_SIZE)), reserve as u32) != 0;
    }
    out.close(f);
    if written { Ok(()) } else { Err(()) }
}

/// True when the C strings at `a` and `b` are equal.
pub(crate) unsafe fn database_save_same_name(a: usize, b: usize) -> bool {
    let n = c_string_len(a);
    n == c_string_len(b) && (0..n).all(|k| read_u8(a + k) == read_u8(b + k))
}

/// `g_index_dat_entries`: the 22 index.dat entries as the database loaded them (67 bytes each).
pub(crate) const DATABASE_SAVE_INDEX_ENTRIES: usize = 0xae1a80;

/// index.dat entry: the table id (4 bytes).
pub(crate) const DATABASE_SAVE_ENTRY_TABLE_ID: usize = 0x33;

/// index.dat entry: where the table starts in its file (4 bytes).
pub(crate) const DATABASE_SAVE_ENTRY_OFFSET: usize = 0x3b;

/// The bytes after the entries in index.dat (the original writes 460 bytes of its own stack there, never set).
pub(crate) const DATABASE_SAVE_INDEX_TAIL: usize = 0x1cc;

/// `g_reserve_manager_row_count`, written into the index.dat header.
pub(crate) const DATABASE_SAVE_RESERVE_MANAGER_COUNT: usize = 0xae2348;

/// "index.dat".
pub(crate) const DATABASE_SAVE_INDEX_DAT: usize = 0x9b5c48;

/// "Saving database" (the progress text, through the language library).
pub(crate) const DATABASE_SAVE_PROGRESS_TEXT: usize = 0x9b604c;

/// The progress steps: 0 at the start, one per table (1..22) and index.dat (23).
pub(crate) const DATABASE_SAVE_STEPS: u32 = 0x18;

/// "CM3_TEMP" and "": the temporary folder where the language files are.
pub(crate) const DATABASE_SAVE_TEMP_KEY: usize = 0x987da0;

pub(crate) const DATABASE_SAVE_EMPTY_TEXT: usize = 0xad9c64;

/// "*.lng": the language files packed into the saved game.
pub(crate) const DATABASE_SAVE_LNG_PATTERN: usize = 0x9b5b38;

/// `zipdir_ztell` (0x933170, cdecl(z)): the position in the container item (`position_in_container`).
pub(crate) const FN_DATABASE_SAVE_ZTELL: usize = 0x933170;

/// The tables whose pointers go back to ids, in the original's order: (table, count, record size, fields).
pub(crate) const DATABASE_SAVE_LINKED_TABLES: [(usize, usize, usize, &[DatabaseSaveIdField]); 12] = [
    (G_CLUB_COMP_TABLE, G_CLUB_COMP_COUNT, DATABASE_SAVE_COMP_SIZE, &DATABASE_SAVE_COMP_FIELDS),
    (G_CLUB_TABLE, G_CLUB_COUNT, club::SIZE, &DATABASE_SAVE_CLUB_FIELDS),
    (G_NATION_TABLE, G_NATION_COUNT, nation::SIZE, &DATABASE_SAVE_NATION_FIELDS),
    (G_OFFICIAL_TABLE, G_OFFICIAL_COUNT, 0x2b, &DATABASE_SAVE_OFFICIAL_FIELDS),
    (G_STADIUM_TABLE, G_STADIUM_COUNT, stadium::SIZE, &DATABASE_SAVE_STADIUM_FIELDS),
    (G_PREFERENCES_TABLE, DATABASE_SAVE_PREFERENCES_COUNT, 0x34, &DATABASE_SAVE_PREFERENCES_FIELDS),
    (G_NON_PLAYER_TABLE, G_NON_PLAYER_COUNT, 0x44, &DATABASE_SAVE_NON_PLAYER_FIELDS),
    (G_STAFF_TABLE, G_STAFF_COUNT, staff::SIZE, &DATABASE_SAVE_STAFF_FIELDS),
    (G_STAFF_COMP_TABLE, DATABASE_SAVE_STAFF_COMP_COUNT, 0x65, &DATABASE_SAVE_STAFF_COMP_FIELDS),
    (G_STAFF_HISTORY_TABLE, G_STAFF_HISTORY_COUNT, 0x11, &DATABASE_SAVE_STAFF_HISTORY_FIELDS),
    (G_CITY_TABLE, G_CITY_COUNT, 0x38, &DATABASE_SAVE_CITY_FIELDS),
    (G_CLUB_COMP_HISTORY_TABLE, G_CLUB_COMP_HISTORY_COUNT, 0x1a, &DATABASE_SAVE_COMP_HISTORY_FIELDS),
];

/// The 22 tables in the original's order (progress steps 1..22). The stadiums' box reuses the continents' text, as in
/// the original.
pub(crate) const DATABASE_SAVE_TABLES: [DatabaseSaveTable; 22] = {
    use DatabaseSaveKind::*;
    const fn t(ids: &'static [i32], table: usize, no_entry_text: usize, line: u32, version: i32, count: unsafe fn() -> i32,
               writer: DatabaseSaveWriter, kind: DatabaseSaveKind) -> DatabaseSaveTable {
        DatabaseSaveTable { ids, table, no_entry_text, line, version, count, writer, kind }
    }
    [
        t(&[3], G_CONTINENT_TABLE, 0x9b6020, 0x103b, 1, database_save_count_continents, db_files_write_continents, Plain),
        t(&[7], G_OFFICIAL_TABLE, 0x9b5ff4, 0x106c, 1, database_save_count_officials, db_files_write_officials, Plain),
        t(&[0xd], G_FIRST_NAME_TABLE, 0x9b5fc8, 0x109e, 1, database_save_count_first_names, db_files_write_or_read_records_0x3c, Plain),
        t(&[0xe], G_SECOND_NAME_TABLE, 0x9b5f98, 0x10d0, 1, database_save_count_second_names, db_files_write_or_read_records_0x3c, Plain),
        t(&[0xf], G_COMMON_NAME_TABLE, 0x9b5f68, 0x1102, 1, database_save_count_common_names, db_files_write_or_read_records_0x3c, Plain),
        t(&[0x15], G_CITY_TABLE, 0x9b5f40, 0x1134, 2, database_save_count_cities, db_files_write_cities, Plain),
        t(&[0], G_CLUB_TABLE, 0x9b5f18, 0x1166, 2, database_save_count_clubs, db_files_write_clubs, Plain),
        t(&[1], G_NAT_CLUB_TABLE, 0x9b5ee8, 0x1198, 2, database_save_count_national_teams, db_files_write_clubs, Plain),
        t(&[0xb], G_STAFF_COMP_TABLE, 0x9b5ebc, 0x11ca, 2, database_save_count_staff_comps, db_files_write_staff_comps, Plain),
        t(&[0xc], G_CLUB_COMP_TABLE, 0x9b5e90, 0x11fc, 2, database_save_count_club_comps, db_files_write_comps, Plain),
        t(&[0x10], DATABASE_SAVE_NATION_COMP_TABLE, 0x9b5e60, 0x122e, 2, database_save_count_nation_comps, db_files_write_comps, NationComps),
        t(&[0x12], G_STAFF_COMP_HISTORY_TABLE, 0x9b5e2c, 0x1268, 1, database_save_count_staff_comp_history, db_files_write_records_0x3a, Plain),
        t(&[0x13], G_CLUB_COMP_HISTORY_TABLE, 0x9b5df8, 0x129a, 1, database_save_count_club_comp_history, db_files_write_comp_history, Plain),
        t(&[0x14], G_NATION_COMP_HISTORY_TABLE, 0x9b5dc4, 0x12cc, 1, database_save_count_nation_comp_history, db_files_write_comp_history, Plain),
        t(&[2], G_COLOUR_TABLE, 0x9b5d9c, 0x12fe, 1, database_save_count_colours, db_files_write_records_0x3a, Plain),
        t(&[4], G_NATION_TABLE, 0x9b5d74, 0x1330, 2, database_save_count_nations, db_files_write_nations, Plain),
        t(&[5], G_STADIUM_TABLE, 0x9b6020, 0x1362, 1, database_save_count_stadiums, db_files_write_stadiums, Plain),
        t(&[6], G_STAFF_TABLE, 0x9b5d4c, 0x1394, 2, database_save_count_staff, db_files_write_staff, Staff),
        t(&[8, 0x16], G_PREFERENCES_TABLE, 0x9b5d18, 0x13c6, 1, database_save_count_preferences, db_files_write_staff_extra,
          OwnFile(0x9b5d08, Some(0x16))), // "Preferences.dat"
        t(&[9], G_NON_PLAYER_TABLE, 0x9b5cdc, 0x13ff, 2, database_save_count_non_players, db_files_write_players,
          OwnFile(0x9b5ccc, None)), // "nonplayer.dat"
        t(&[10], G_PLAYER_DATA_TABLE, 0x9b5ca4, 0x1437, 2, database_save_count_players, db_files_write_non_players,
          OwnFile(0x9b5c98, None)), // "player.dat"
        t(&[0x11], G_STAFF_HISTORY_TABLE, 0x9b5c68, 0x1470, 1, database_save_count_staff_history, db_files_write_staff_history, Plain),
    ]
};

/// Where the save goes and the index.dat entries built on the way.
pub(crate) struct DatabaseSaveOutput {
    pub(crate) folder: usize,
    pub(crate) use_zip: i32,
    pub(crate) zip_a: u32,
    pub(crate) zip_b: u32,
    pub(crate) entries: [u8; DATABASE_SAVE_INDEX_SLOTS * DATABASE_SAVE_ENTRY_SIZE],
    pub(crate) used: usize,
    pub(crate) staff_slot: Option<usize>,
}

impl DatabaseSaveOutput {
    pub(crate) fn entry(&mut self, slot: usize) -> usize {
        self.entries.as_mut_ptr() as usize + slot * DATABASE_SAVE_ENTRY_SIZE
    }

    /// Opens (creates) a file of the save: an item of the container or a file in the folder; 0 when it failed.
    pub(crate) unsafe fn open(&self, name: usize) -> usize {
        if self.use_zip != 0 {
            exe::zopen(self.folder, name, 1, self.zip_a, self.zip_b)
        } else {
            db_files_open_for_write(self.folder, name)
        }
    }

    pub(crate) unsafe fn write(&self, data: usize, size: u32, n: u32, f: usize) -> u32 {
        if self.use_zip != 0 {
            exe::zwrite(data, size, n, f)
        } else {
            exe::crt_fwrite(data, size, n, f)
        }
    }

    pub(crate) unsafe fn close(&self, f: usize) {
        if self.use_zip != 0 {
            let mut z = f;
            exe::zclose(&mut z);
        } else {
            exe::crt_fclose(f);
        }
    }
}

/// Number of index.dat entries (one per table file).
pub(crate) const DATABASE_SAVE_INDEX_SLOTS: usize = 22;

/// Size of an index.dat entry: the file name (51 bytes), the table id, the count, the offset and the version.
pub(crate) const DATABASE_SAVE_ENTRY_SIZE: usize = 0x43;

/// `g_nation_comp_table` (inside the club competition table).
pub(crate) const DATABASE_SAVE_NATION_COMP_TABLE: usize = 0xae23d8;

/// The size of a club competition record.
pub(crate) const DATABASE_SAVE_COMP_SIZE: usize = 0x6b;

pub(crate) const DATABASE_SAVE_COMP_FIELDS: [DatabaseSaveIdField; 4] = [
    (competition::NATION, 1, 0), (competition::CONTINENT, 1, 0), (competition::FOREGROUND_COLOUR, 1, 0),
    (competition::BACKGROUND_COLOUR, 1, 0),
];

pub(crate) const DATABASE_SAVE_CLUB_FIELDS: [DatabaseSaveIdField; 26] = [
    (club::NATION, 1, 0), (club::DIVISION, 1, 0), (club::LAST_DIVISION, 1, 0), (club::RESERVE_DIVISION, 1, 0),
    (club::STADIUM, 1, 0), (0x6e, 1, 0), // +0x6e: a second stadium (a stadium pointer for resolve_database_indexes)
    (club::FORE_COLOUR1, 1, 0), (club::FORE_COLOUR2, 1, 0), (club::FORE_COLOUR3, 1, 0),
    (club::BACK_COLOUR1, 1, 0), (club::BACK_COLOUR2, 1, 0), (club::BACK_COLOUR3, 1, 0),
    (club::FAV_STAFF1, 3, 0), (club::DIS_STAFF1, 3, 0), (club::RIVAL1, 1, 0), (club::RIVAL2, 1, 0), (club::RIVAL3, 1, 0),
    (club::SQUAD, 50, 0), (club::SCOUTS, 7, 0), (club::COACHES, 5, 0), (club::PHYSIOS, 3, 0), (club::DIRECTORS, 3, 0),
    (club::MANAGER, 1, 0), (club::CHAIRMAN, 1, 0), (club::ASSISTANT_MANAGER, 1, 0), (club::TEAM_SELECTED, 20, 0),
];

pub(crate) const DATABASE_SAVE_NATION_FIELDS: [DatabaseSaveIdField; 10] = [
    (nation::CONTINENT, 1, 0), (nation::CAPITAL_CITY, 1, 0), (nation::NATIONAL_STADIUM, 1, 0),
    (nation::FOREGROUND_COLOUR1, 1, 0), (nation::FOREGROUND_COLOUR1 + 8, 1, 0), (nation::FOREGROUND_COLOUR1 + 0x10, 1, 0),
    (nation::BACKGROUND_COLOUR1, 1, 0), (nation::BACKGROUND_COLOUR1 + 8, 1, 0), (nation::BACKGROUND_COLOUR1 + 0x10, 1, 0),
    (0x110, 3, 0), // +0x110..+0x118: three nation pointers (resolve_database_indexes)
];

pub(crate) const DATABASE_SAVE_OFFICIAL_FIELDS: [DatabaseSaveIdField; 4] = [
    (official::FIRST_NAME, 1, names::ID), (official::SECOND_NAME, 1, names::ID), (official::NATION, 1, 0), (official::CITY, 1, 0),
];

pub(crate) const DATABASE_SAVE_STADIUM_FIELDS: [DatabaseSaveIdField; 2] = [(stadium::CITY, 1, 0), (stadium::NEARBY_STADIUM, 1, 0)];

/// The six liked and disliked clubs and the six liked and disliked people.
pub(crate) const DATABASE_SAVE_PREFERENCES_FIELDS: [DatabaseSaveIdField; 1] = [(preferences::STAFF_FAVOURITE_CLUBS1, 12, 0)];

/// The eight people of the non-player sheet.
pub(crate) const DATABASE_SAVE_NON_PLAYER_FIELDS: [DatabaseSaveIdField; 1] = [(non_player::GOALKEEPER, 8, 0)];

pub(crate) const DATABASE_SAVE_STAFF_FIELDS: [DatabaseSaveIdField; 10] = [
    (staff::FIRST_NAME, 1, names::ID), (staff::SECOND_NAME, 1, names::ID), (staff::COMMON_NAME, 1, names::ID),
    (staff::NATION, 1, 0), (staff::SECOND_NATION, 1, 0), (staff::NATIONAL_JOB, 1, 0), (staff::CLUB_JOB, 1, 0),
    (staff::PLAYER, 1, 0), (staff::STAFF_PREFERENCES, 1, 0), (staff::NON_PLAYER, 1, 0),
];

/// +0x53 continent, +0x57 nation, +0x5b and +0x5f colours (as resolve_database_indexes reads them).
pub(crate) const DATABASE_SAVE_STAFF_COMP_FIELDS: [DatabaseSaveIdField; 1] = [(0x53, 4, 0)];

pub(crate) const DATABASE_SAVE_STAFF_HISTORY_FIELDS: [DatabaseSaveIdField; 2] = [(staff_history::STAFF_ID, 1, 0), (staff_history::CLUB, 1, 0)];

pub(crate) const DATABASE_SAVE_CITY_FIELDS: [DatabaseSaveIdField; 1] = [(city::NATION, 1, 0)];

pub(crate) const DATABASE_SAVE_COMP_HISTORY_FIELDS: [DatabaseSaveIdField; 5] = [
    (4, 1, 0), // +4: the competition
    (comp_history_row::CHAMPION, 1, 0), (comp_history_row::RUNNER_UP, 1, 0), (comp_history_row::THIRD_PLACE, 1, 0),
    (comp_history_row::HOST, 1, 0),
];

/// One table of the save: the ids its index.dat entry may have, the global holding it, the box text and line when the
/// entry is missing, the entry's version, the record count, the writer and the kind.
pub(crate) struct DatabaseSaveTable {
    pub(crate) ids: &'static [i32],
    pub(crate) table: usize,
    pub(crate) no_entry_text: usize,
    pub(crate) line: u32,
    pub(crate) version: i32,
    pub(crate) count: unsafe fn() -> i32,
    pub(crate) writer: DatabaseSaveWriter,
    pub(crate) kind: DatabaseSaveKind,
}

/// A pointer field of a database record turned back into the target's id: (offset, consecutive slots, where the id
/// is in the target record).
pub(crate) type DatabaseSaveIdField = (usize, usize, usize);

/// How a table goes out besides the plain write.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum DatabaseSaveKind {
    Plain,
    /// The staff: its entry is the one the three tables below compare their file name with.
    Staff,
    /// A table that the database keeps inside the staff file: when its entry names the staff's file, it gets its own
    /// file (the name), the table id (when given) and the position where it starts.
    OwnFile(usize, Option<i32>),
    /// The nation competitions, followed in the same file by the reserve competition rows.
    NationComps,
}

/// The writer of a table: `db_files_write_*(stream, use_zip, records, count)`, 1 when everything went out.
pub(crate) type DatabaseSaveWriter = unsafe extern "C" fn(usize, i32, usize, u32) -> i32;

pub(crate) unsafe fn database_save_count_continents() -> i32 { read_i32(G_CONTINENT_COUNT) }
pub(crate) unsafe fn database_save_count_officials() -> i32 { read_i32(G_OFFICIAL_COUNT) }
pub(crate) unsafe fn database_save_count_first_names() -> i32 { read_i32(DATABASE_SAVE_FIRST_NAME_COUNT) }
pub(crate) unsafe fn database_save_count_second_names() -> i32 { read_i32(DATABASE_SAVE_SECOND_NAME_COUNT) }
pub(crate) unsafe fn database_save_count_common_names() -> i32 { read_i32(G_COMMON_NAME_COUNT) }
pub(crate) unsafe fn database_save_count_cities() -> i32 { read_i32(G_CITY_COUNT) }
/// The clubs without the national teams at the end of the table.
pub(crate) unsafe fn database_save_count_clubs() -> i32 { read_i32(G_CLUB_COUNT).wrapping_sub(read_i32(DATABASE_SAVE_NAT_CLUB_COUNT)) }
pub(crate) unsafe fn database_save_count_national_teams() -> i32 { read_i32(DATABASE_SAVE_NAT_CLUB_COUNT) }
pub(crate) unsafe fn database_save_count_staff_comps() -> i32 { read_i32(DATABASE_SAVE_STAFF_COMP_COUNT) }
/// The club competitions without the reserve rows and the nation competitions.
pub(crate) unsafe fn database_save_count_club_comps() -> i32 {
    read_i32(G_CLUB_COMP_COUNT).wrapping_sub(read_i32(DATABASE_SAVE_RESERVE_COMP_COUNT)).wrapping_sub(read_i32(DATABASE_SAVE_NATION_COMP_COUNT))
}

pub(crate) unsafe fn database_save_count_nation_comps() -> i32 { read_i32(DATABASE_SAVE_NATION_COMP_COUNT) }
pub(crate) unsafe fn database_save_count_staff_comp_history() -> i32 { read_i32(G_STAFF_COMP_HISTORY_COUNT) }
/// The club competition history without the nation competitions' rows at the end.
pub(crate) unsafe fn database_save_count_club_comp_history() -> i32 {
    read_i32(G_CLUB_COMP_HISTORY_COUNT).wrapping_sub(read_i32(G_NATION_COMP_HISTORY_COUNT))
}

pub(crate) unsafe fn database_save_count_nation_comp_history() -> i32 { read_i32(G_NATION_COMP_HISTORY_COUNT) }
pub(crate) unsafe fn database_save_count_colours() -> i32 { read_i32(DATABASE_SAVE_COLOUR_COUNT) }
pub(crate) unsafe fn database_save_count_nations() -> i32 { read_i32(G_NATION_COUNT) }
pub(crate) unsafe fn database_save_count_stadiums() -> i32 { read_i32(G_STADIUM_COUNT) }
pub(crate) unsafe fn database_save_count_staff() -> i32 { read_i32(G_STAFF_COUNT) }
pub(crate) unsafe fn database_save_count_preferences() -> i32 { read_i32(DATABASE_SAVE_PREFERENCES_COUNT) }
pub(crate) unsafe fn database_save_count_non_players() -> i32 { read_i32(G_NON_PLAYER_COUNT) }
pub(crate) unsafe fn database_save_count_players() -> i32 { read_i32(G_PLAYER_DATA_COUNT) }
pub(crate) unsafe fn database_save_count_staff_history() -> i32 { read_i32(G_STAFF_HISTORY_COUNT) }

// ---------- cx11_12: the real 2001/02 Serie C2/B calendar (ita_ser_c2b.cpp) ----------

/// The 306 fixed matches of the 2001/02 Serie C2/B (day, month with 0 = January, year, home, away), with the club
/// names in the exe's `.rdata`, in the original routine's order (extracted from the disassembly and checked: the vector
/// positions go in steps of 16; the same extraction gives back `C1A_FIXTURES` exactly).
pub(crate) const SERIE_C2B_FIXTURES: [(u8, u8, u16, u32, u32); 306] = [
    (2, 8, 2001, 0x9ea82c, 0x9ea834), // Gubbio × Trento
    (2, 8, 2001, 0x9ea818, 0x9ea820), // Imolese × Fiorenzuola
    (2, 8, 2001, 0x9ea804, 0x9ea80c), // Mantova × Brescello
    (2, 8, 2001, 0x9ea7fc, 0x9d9860), // Mestre × San Marino
    (2, 8, 2001, 0x9ea7ec, 0x9ea7f4), // Rimini × Gualdo
    (2, 8, 2001, 0x9ea7d4, 0x9ea7e4), // Sambenedettese × Teramo
    (2, 8, 2001, 0x9ea7bc, 0x9ea7c8), // Sassuolo × Montichiari
    (2, 8, 2001, 0x9ea7a8, 0x9ea7b4), // Alto Adige × Poggese
    (2, 8, 2001, 0x9ea798, 0x9ea7a0), // Thiene × Faenza
    (9, 8, 2001, 0x9ea80c, 0x9ea7d4), // Brescello × Sambenedettese
    (9, 8, 2001, 0x9ea7a0, 0x9ea804), // Faenza × Mantova
    (9, 8, 2001, 0x9ea820, 0x9ea7ec), // Fiorenzuola × Rimini
    (9, 8, 2001, 0x9ea7f4, 0x9ea82c), // Gualdo × Gubbio
    (9, 8, 2001, 0x9ea7c8, 0x9ea7fc), // Montichiari × Mestre
    (9, 8, 2001, 0x9ea7b4, 0x9ea818), // Poggese × Imolese
    (9, 8, 2001, 0x9d9860, 0x9ea7bc), // San Marino × Sassuolo
    (9, 8, 2001, 0x9ea7e4, 0x9ea798), // Teramo × Thiene
    (9, 8, 2001, 0x9ea834, 0x9ea7a8), // Trento × Alto Adige
    (16, 8, 2001, 0x9ea82c, 0x9ea7a0), // Gubbio × Faenza
    (16, 8, 2001, 0x9ea818, 0x9ea7ec), // Imolese × Rimini
    (16, 8, 2001, 0x9ea804, 0x9ea7e4), // Mantova × Teramo
    (16, 8, 2001, 0x9ea7fc, 0x9ea80c), // Mestre × Brescello
    (16, 8, 2001, 0x9ea7d4, 0x9ea7b4), // Sambenedettese × Poggese
    (16, 8, 2001, 0x9d9860, 0x9ea7f4), // San Marino × Gualdo
    (16, 8, 2001, 0x9ea7bc, 0x9ea820), // Sassuolo × Fiorenzuola
    (16, 8, 2001, 0x9ea7a8, 0x9ea7c8), // Alto Adige × Montichiari
    (16, 8, 2001, 0x9ea798, 0x9ea834), // Thiene × Trento
    (23, 8, 2001, 0x9ea80c, 0x9ea798), // Brescello × Thiene
    (23, 8, 2001, 0x9ea7a0, 0x9d9860), // Faenza × San Marino
    (23, 8, 2001, 0x9ea820, 0x9ea7a8), // Fiorenzuola × Alto Adige
    (23, 8, 2001, 0x9ea7f4, 0x9ea7d4), // Gualdo × Sambenedettese
    (23, 8, 2001, 0x9ea7c8, 0x9ea804), // Montichiari × Mantova
    (23, 8, 2001, 0x9ea7b4, 0x9ea82c), // Poggese × Gubbio
    (23, 8, 2001, 0x9ea7ec, 0x9ea7bc), // Rimini × Sassuolo
    (23, 8, 2001, 0x9ea7e4, 0x9ea7fc), // Teramo × Mestre
    (23, 8, 2001, 0x9ea834, 0x9ea818), // Trento × Imolese
    (30, 8, 2001, 0x9ea7a0, 0x9ea7f4), // Faenza × Gualdo
    (30, 8, 2001, 0x9ea820, 0x9ea7e4), // Fiorenzuola × Teramo
    (30, 8, 2001, 0x9ea82c, 0x9ea7c8), // Gubbio × Montichiari
    (30, 8, 2001, 0x9ea7b4, 0x9ea80c), // Poggese × Brescello
    (30, 8, 2001, 0x9d9860, 0x9ea7d4), // San Marino × Sambenedettese
    (30, 8, 2001, 0x9ea7bc, 0x9ea818), // Sassuolo × Imolese
    (30, 8, 2001, 0x9ea7a8, 0x9ea7ec), // Alto Adige × Rimini
    (30, 8, 2001, 0x9ea798, 0x9ea804), // Thiene × Mantova
    (30, 8, 2001, 0x9ea834, 0x9ea7fc), // Trento × Mestre
    (7, 9, 2001, 0x9ea80c, 0x9ea7a0), // Brescello × Faenza
    (7, 9, 2001, 0x9ea7f4, 0x9ea834), // Gualdo × Trento
    (7, 9, 2001, 0x9ea818, 0x9ea7a8), // Imolese × Alto Adige
    (7, 9, 2001, 0x9ea804, 0x9d9860), // Mantova × San Marino
    (7, 9, 2001, 0x9ea7fc, 0x9ea82c), // Mestre × Gubbio
    (7, 9, 2001, 0x9ea7c8, 0x9ea820), // Montichiari × Fiorenzuola
    (7, 9, 2001, 0x9ea7ec, 0x9ea7b4), // Rimini × Poggese
    (7, 9, 2001, 0x9ea7d4, 0x9ea798), // Sambenedettese × Thiene
    (7, 9, 2001, 0x9ea7e4, 0x9ea7bc), // Teramo × Sassuolo
    (14, 9, 2001, 0x9ea7a0, 0x9ea7d4), // Faenza × Sambenedettese
    (14, 9, 2001, 0x9ea820, 0x9ea804), // Fiorenzuola × Mantova
    (14, 9, 2001, 0x9ea7f4, 0x9ea7fc), // Gualdo × Mestre
    (14, 9, 2001, 0x9ea82c, 0x9ea7ec), // Gubbio × Rimini
    (14, 9, 2001, 0x9ea7b4, 0x9ea7bc), // Poggese × Sassuolo
    (14, 9, 2001, 0x9d9860, 0x9ea80c), // San Marino × Brescello
    (14, 9, 2001, 0x9ea7a8, 0x9ea7e4), // Alto Adige × Teramo
    (14, 9, 2001, 0x9ea798, 0x9ea818), // Thiene × Imolese
    (14, 9, 2001, 0x9ea834, 0x9ea7c8), // Trento × Montichiari
    (21, 9, 2001, 0x9ea80c, 0x9ea7c8), // Brescello × Montichiari
    (21, 9, 2001, 0x9ea818, 0x9ea82c), // Imolese × Gubbio
    (21, 9, 2001, 0x9ea804, 0x9ea7f4), // Mantova × Gualdo
    (21, 9, 2001, 0x9ea7fc, 0x9ea7a0), // Mestre × Faenza
    (21, 9, 2001, 0x9ea7ec, 0x9d9860), // Rimini × San Marino
    (21, 9, 2001, 0x9ea7d4, 0x9ea7a8), // Sambenedettese × Alto Adige
    (21, 9, 2001, 0x9ea7bc, 0x9ea834), // Sassuolo × Trento
    (21, 9, 2001, 0x9ea7e4, 0x9ea7b4), // Teramo × Poggese
    (21, 9, 2001, 0x9ea798, 0x9ea820), // Thiene × Fiorenzuola
    (28, 9, 2001, 0x9ea7a0, 0x9ea7ec), // Faenza × Rimini
    (28, 9, 2001, 0x9ea7f4, 0x9ea80c), // Gualdo × Brescello
    (28, 9, 2001, 0x9ea82c, 0x9ea7bc), // Gubbio × Sassuolo
    (28, 9, 2001, 0x9ea7c8, 0x9ea7e4), // Montichiari × Teramo
    (28, 9, 2001, 0x9ea7b4, 0x9ea804), // Poggese × Mantova
    (28, 9, 2001, 0x9ea7d4, 0x9ea818), // Sambenedettese × Imolese
    (28, 9, 2001, 0x9d9860, 0x9ea798), // San Marino × Thiene
    (28, 9, 2001, 0x9ea7a8, 0x9ea7fc), // Alto Adige × Mestre
    (28, 9, 2001, 0x9ea834, 0x9ea820), // Trento × Fiorenzuola
    (4, 10, 2001, 0x9ea80c, 0x9ea7a8), // Brescello × Alto Adige
    (4, 10, 2001, 0x9ea820, 0x9ea7b4), // Fiorenzuola × Poggese
    (4, 10, 2001, 0x9ea818, 0x9ea7c8), // Imolese × Montichiari
    (4, 10, 2001, 0x9ea804, 0x9ea82c), // Mantova × Gubbio
    (4, 10, 2001, 0x9ea7fc, 0x9ea7d4), // Mestre × Sambenedettese
    (4, 10, 2001, 0x9ea7ec, 0x9ea834), // Rimini × Trento
    (4, 10, 2001, 0x9ea7bc, 0x9ea7a0), // Sassuolo × Faenza
    (4, 10, 2001, 0x9ea7e4, 0x9d9860), // Teramo × San Marino
    (4, 10, 2001, 0x9ea798, 0x9ea7f4), // Thiene × Gualdo
    (11, 10, 2001, 0x9ea7a0, 0x9ea7e4), // Faenza × Teramo
    (11, 10, 2001, 0x9ea7f4, 0x9ea820), // Gualdo × Fiorenzuola
    (11, 10, 2001, 0x9ea82c, 0x9ea80c), // Gubbio × Brescello
    (11, 10, 2001, 0x9ea7fc, 0x9ea7ec), // Mestre × Rimini
    (11, 10, 2001, 0x9ea7c8, 0x9ea798), // Montichiari × Thiene
    (11, 10, 2001, 0x9ea7b4, 0x9ea834), // Poggese × Trento
    (11, 10, 2001, 0x9ea7d4, 0x9ea804), // Sambenedettese × Mantova
    (11, 10, 2001, 0x9d9860, 0x9ea818), // San Marino × Imolese
    (11, 10, 2001, 0x9ea7a8, 0x9ea7bc), // Alto Adige × Sassuolo
    (18, 10, 2001, 0x9ea820, 0x9ea7d4), // Fiorenzuola × Sambenedettese
    (18, 10, 2001, 0x9ea818, 0x9ea7a0), // Imolese × Faenza
    (18, 10, 2001, 0x9ea804, 0x9ea7fc), // Mantova × Mestre
    (18, 10, 2001, 0x9ea7ec, 0x9ea7c8), // Rimini × Montichiari
    (18, 10, 2001, 0x9ea7bc, 0x9ea7f4), // Sassuolo × Gualdo
    (18, 10, 2001, 0x9ea7a8, 0x9ea82c), // Alto Adige × Gubbio
    (18, 10, 2001, 0x9ea7e4, 0x9ea80c), // Teramo × Brescello
    (18, 10, 2001, 0x9ea798, 0x9ea7b4), // Thiene × Poggese
    (18, 10, 2001, 0x9ea834, 0x9d9860), // Trento × San Marino
    (25, 10, 2001, 0x9ea80c, 0x9ea7bc), // Brescello × Sassuolo
    (25, 10, 2001, 0x9ea7a0, 0x9ea834), // Faenza × Trento
    (25, 10, 2001, 0x9ea7f4, 0x9ea7e4), // Gualdo × Teramo
    (25, 10, 2001, 0x9ea82c, 0x9ea820), // Gubbio × Fiorenzuola
    (25, 10, 2001, 0x9ea804, 0x9ea818), // Mantova × Imolese
    (25, 10, 2001, 0x9ea7fc, 0x9ea798), // Mestre × Thiene
    (25, 10, 2001, 0x9ea7c8, 0x9ea7b4), // Montichiari × Poggese
    (25, 10, 2001, 0x9ea7d4, 0x9ea7ec), // Sambenedettese × Rimini
    (25, 10, 2001, 0x9d9860, 0x9ea7a8), // San Marino × Alto Adige
    (2, 11, 2001, 0x9ea820, 0x9ea80c), // Fiorenzuola × Brescello
    (2, 11, 2001, 0x9ea82c, 0x9ea7e4), // Gubbio × Teramo
    (2, 11, 2001, 0x9ea818, 0x9ea7fc), // Imolese × Mestre
    (2, 11, 2001, 0x9ea7c8, 0x9ea7a0), // Montichiari × Faenza
    (2, 11, 2001, 0x9ea7b4, 0x9d9860), // Poggese × San Marino
    (2, 11, 2001, 0x9ea7ec, 0x9ea798), // Rimini × Thiene
    (2, 11, 2001, 0x9ea7bc, 0x9ea804), // Sassuolo × Mantova
    (2, 11, 2001, 0x9ea7a8, 0x9ea7f4), // Alto Adige × Gualdo
    (2, 11, 2001, 0x9ea834, 0x9ea7d4), // Trento × Sambenedettese
    (9, 11, 2001, 0x9ea80c, 0x9ea834), // Brescello × Trento
    (9, 11, 2001, 0x9ea7a0, 0x9ea7a8), // Faenza × Alto Adige
    (9, 11, 2001, 0x9ea7f4, 0x9ea7c8), // Gualdo × Montichiari
    (9, 11, 2001, 0x9ea804, 0x9ea7ec), // Mantova × Rimini
    (9, 11, 2001, 0x9ea7fc, 0x9ea7b4), // Mestre × Poggese
    (9, 11, 2001, 0x9ea7d4, 0x9ea82c), // Sambenedettese × Gubbio
    (9, 11, 2001, 0x9d9860, 0x9ea820), // San Marino × Fiorenzuola
    (9, 11, 2001, 0x9ea7e4, 0x9ea818), // Teramo × Imolese
    (9, 11, 2001, 0x9ea798, 0x9ea7bc), // Thiene × Sassuolo
    (16, 11, 2001, 0x9ea820, 0x9ea7a0), // Fiorenzuola × Faenza
    (16, 11, 2001, 0x9ea82c, 0x9d9860), // Gubbio × San Marino
    (16, 11, 2001, 0x9ea818, 0x9ea80c), // Imolese × Brescello
    (16, 11, 2001, 0x9ea7c8, 0x9ea7d4), // Montichiari × Sambenedettese
    (16, 11, 2001, 0x9ea7b4, 0x9ea7f4), // Poggese × Gualdo
    (16, 11, 2001, 0x9ea7ec, 0x9ea7e4), // Rimini × Teramo
    (16, 11, 2001, 0x9ea7bc, 0x9ea7fc), // Sassuolo × Mestre
    (16, 11, 2001, 0x9ea7a8, 0x9ea798), // Alto Adige × Thiene
    (16, 11, 2001, 0x9ea834, 0x9ea804), // Trento × Mantova
    (23, 11, 2001, 0x9ea80c, 0x9ea7ec), // Brescello × Rimini
    (23, 11, 2001, 0x9ea7a0, 0x9ea7b4), // Faenza × Poggese
    (23, 11, 2001, 0x9ea7f4, 0x9ea818), // Gualdo × Imolese
    (23, 11, 2001, 0x9ea804, 0x9ea7a8), // Mantova × Alto Adige
    (23, 11, 2001, 0x9ea7fc, 0x9ea820), // Mestre × Fiorenzuola
    (23, 11, 2001, 0x9ea7d4, 0x9ea7bc), // Sambenedettese × Sassuolo
    (23, 11, 2001, 0x9d9860, 0x9ea7c8), // San Marino × Montichiari
    (23, 11, 2001, 0x9ea7e4, 0x9ea834), // Teramo × Trento
    (23, 11, 2001, 0x9ea798, 0x9ea82c), // Thiene × Gubbio
    (6, 0, 2002, 0x9ea834, 0x9ea82c), // Trento × Gubbio
    (6, 0, 2002, 0x9ea820, 0x9ea818), // Fiorenzuola × Imolese
    (6, 0, 2002, 0x9ea80c, 0x9ea804), // Brescello × Mantova
    (6, 0, 2002, 0x9d9860, 0x9ea7fc), // San Marino × Mestre
    (6, 0, 2002, 0x9ea7f4, 0x9ea7ec), // Gualdo × Rimini
    (6, 0, 2002, 0x9ea7e4, 0x9ea7d4), // Teramo × Sambenedettese
    (6, 0, 2002, 0x9ea7c8, 0x9ea7bc), // Montichiari × Sassuolo
    (6, 0, 2002, 0x9ea7b4, 0x9ea7a8), // Poggese × Alto Adige
    (6, 0, 2002, 0x9ea7a0, 0x9ea798), // Faenza × Thiene
    (13, 0, 2002, 0x9ea7d4, 0x9ea80c), // Sambenedettese × Brescello
    (13, 0, 2002, 0x9ea804, 0x9ea7a0), // Mantova × Faenza
    (13, 0, 2002, 0x9ea7ec, 0x9ea820), // Rimini × Fiorenzuola
    (13, 0, 2002, 0x9ea82c, 0x9ea7f4), // Gubbio × Gualdo
    (13, 0, 2002, 0x9ea7fc, 0x9ea7c8), // Mestre × Montichiari
    (13, 0, 2002, 0x9ea818, 0x9ea7b4), // Imolese × Poggese
    (13, 0, 2002, 0x9ea7bc, 0x9d9860), // Sassuolo × San Marino
    (13, 0, 2002, 0x9ea798, 0x9ea7e4), // Thiene × Teramo
    (13, 0, 2002, 0x9ea7a8, 0x9ea834), // Alto Adige × Trento
    (20, 0, 2002, 0x9ea7a0, 0x9ea82c), // Faenza × Gubbio
    (20, 0, 2002, 0x9ea7ec, 0x9ea818), // Rimini × Imolese
    (20, 0, 2002, 0x9ea7e4, 0x9ea804), // Teramo × Mantova
    (20, 0, 2002, 0x9ea80c, 0x9ea7fc), // Brescello × Mestre
    (20, 0, 2002, 0x9ea7b4, 0x9ea7d4), // Poggese × Sambenedettese
    (20, 0, 2002, 0x9ea7f4, 0x9d9860), // Gualdo × San Marino
    (20, 0, 2002, 0x9ea820, 0x9ea7bc), // Fiorenzuola × Sassuolo
    (20, 0, 2002, 0x9ea7c8, 0x9ea7a8), // Montichiari × Alto Adige
    (20, 0, 2002, 0x9ea834, 0x9ea798), // Trento × Thiene
    (27, 0, 2002, 0x9ea798, 0x9ea80c), // Thiene × Brescello
    (27, 0, 2002, 0x9d9860, 0x9ea7a0), // San Marino × Faenza
    (27, 0, 2002, 0x9ea7a8, 0x9ea820), // Alto Adige × Fiorenzuola
    (27, 0, 2002, 0x9ea7d4, 0x9ea7f4), // Sambenedettese × Gualdo
    (27, 0, 2002, 0x9ea804, 0x9ea7c8), // Mantova × Montichiari
    (27, 0, 2002, 0x9ea82c, 0x9ea7b4), // Gubbio × Poggese
    (27, 0, 2002, 0x9ea7bc, 0x9ea7ec), // Sassuolo × Rimini
    (27, 0, 2002, 0x9ea7fc, 0x9ea7e4), // Mestre × Teramo
    (27, 0, 2002, 0x9ea818, 0x9ea834), // Imolese × Trento
    (3, 1, 2002, 0x9ea7f4, 0x9ea7a0), // Gualdo × Faenza
    (3, 1, 2002, 0x9ea7e4, 0x9ea820), // Teramo × Fiorenzuola
    (3, 1, 2002, 0x9ea7c8, 0x9ea82c), // Montichiari × Gubbio
    (3, 1, 2002, 0x9ea80c, 0x9ea7b4), // Brescello × Poggese
    (3, 1, 2002, 0x9ea7d4, 0x9d9860), // Sambenedettese × San Marino
    (3, 1, 2002, 0x9ea818, 0x9ea7bc), // Imolese × Sassuolo
    (3, 1, 2002, 0x9ea7ec, 0x9ea7a8), // Rimini × Alto Adige
    (3, 1, 2002, 0x9ea804, 0x9ea798), // Mantova × Thiene
    (3, 1, 2002, 0x9ea7fc, 0x9ea834), // Mestre × Trento
    (10, 1, 2002, 0x9ea7a0, 0x9ea80c), // Faenza × Brescello
    (10, 1, 2002, 0x9ea834, 0x9ea7f4), // Trento × Gualdo
    (10, 1, 2002, 0x9ea7a8, 0x9ea818), // Alto Adige × Imolese
    (10, 1, 2002, 0x9d9860, 0x9ea804), // San Marino × Mantova
    (10, 1, 2002, 0x9ea82c, 0x9ea7fc), // Gubbio × Mestre
    (10, 1, 2002, 0x9ea820, 0x9ea7c8), // Fiorenzuola × Montichiari
    (10, 1, 2002, 0x9ea7b4, 0x9ea7ec), // Poggese × Rimini
    (10, 1, 2002, 0x9ea798, 0x9ea7d4), // Thiene × Sambenedettese
    (10, 1, 2002, 0x9ea7bc, 0x9ea7e4), // Sassuolo × Teramo
    (17, 1, 2002, 0x9ea7d4, 0x9ea7a0), // Sambenedettese × Faenza
    (17, 1, 2002, 0x9ea804, 0x9ea820), // Mantova × Fiorenzuola
    (17, 1, 2002, 0x9ea7fc, 0x9ea7f4), // Mestre × Gualdo
    (17, 1, 2002, 0x9ea7ec, 0x9ea82c), // Rimini × Gubbio
    (17, 1, 2002, 0x9ea7bc, 0x9ea7b4), // Sassuolo × Poggese
    (17, 1, 2002, 0x9ea80c, 0x9d9860), // Brescello × San Marino
    (17, 1, 2002, 0x9ea7e4, 0x9ea7a8), // Teramo × Alto Adige
    (17, 1, 2002, 0x9ea818, 0x9ea798), // Imolese × Thiene
    (17, 1, 2002, 0x9ea7c8, 0x9ea834), // Montichiari × Trento
    (24, 1, 2002, 0x9ea7c8, 0x9ea80c), // Montichiari × Brescello
    (24, 1, 2002, 0x9ea82c, 0x9ea818), // Gubbio × Imolese
    (24, 1, 2002, 0x9ea7f4, 0x9ea804), // Gualdo × Mantova
    (24, 1, 2002, 0x9ea7a0, 0x9ea7fc), // Faenza × Mestre
    (24, 1, 2002, 0x9d9860, 0x9ea7ec), // San Marino × Rimini
    (24, 1, 2002, 0x9ea7a8, 0x9ea7d4), // Alto Adige × Sambenedettese
    (24, 1, 2002, 0x9ea834, 0x9ea7bc), // Trento × Sassuolo
    (24, 1, 2002, 0x9ea7b4, 0x9ea7e4), // Poggese × Teramo
    (24, 1, 2002, 0x9ea820, 0x9ea798), // Fiorenzuola × Thiene
    (3, 2, 2002, 0x9ea7ec, 0x9ea7a0), // Rimini × Faenza
    (3, 2, 2002, 0x9ea80c, 0x9ea7f4), // Brescello × Gualdo
    (3, 2, 2002, 0x9ea7bc, 0x9ea82c), // Sassuolo × Gubbio
    (3, 2, 2002, 0x9ea7e4, 0x9ea7c8), // Teramo × Montichiari
    (3, 2, 2002, 0x9ea804, 0x9ea7b4), // Mantova × Poggese
    (3, 2, 2002, 0x9ea818, 0x9ea7d4), // Imolese × Sambenedettese
    (3, 2, 2002, 0x9ea798, 0x9d9860), // Thiene × San Marino
    (3, 2, 2002, 0x9ea7fc, 0x9ea7a8), // Mestre × Alto Adige
    (3, 2, 2002, 0x9ea820, 0x9ea834), // Fiorenzuola × Trento
    (10, 2, 2002, 0x9ea7a8, 0x9ea80c), // Alto Adige × Brescello
    (10, 2, 2002, 0x9ea7b4, 0x9ea820), // Poggese × Fiorenzuola
    (10, 2, 2002, 0x9ea7c8, 0x9ea818), // Montichiari × Imolese
    (10, 2, 2002, 0x9ea82c, 0x9ea804), // Gubbio × Mantova
    (10, 2, 2002, 0x9ea7d4, 0x9ea7fc), // Sambenedettese × Mestre
    (10, 2, 2002, 0x9ea834, 0x9ea7ec), // Trento × Rimini
    (10, 2, 2002, 0x9ea7a0, 0x9ea7bc), // Faenza × Sassuolo
    (10, 2, 2002, 0x9d9860, 0x9ea7e4), // San Marino × Teramo
    (10, 2, 2002, 0x9ea7f4, 0x9ea798), // Gualdo × Thiene
    (24, 2, 2002, 0x9ea7e4, 0x9ea7a0), // Teramo × Faenza
    (24, 2, 2002, 0x9ea820, 0x9ea7f4), // Fiorenzuola × Gualdo
    (24, 2, 2002, 0x9ea80c, 0x9ea82c), // Brescello × Gubbio
    (24, 2, 2002, 0x9ea7ec, 0x9ea7fc), // Rimini × Mestre
    (24, 2, 2002, 0x9ea798, 0x9ea7c8), // Thiene × Montichiari
    (24, 2, 2002, 0x9ea834, 0x9ea7b4), // Trento × Poggese
    (24, 2, 2002, 0x9ea804, 0x9ea7d4), // Mantova × Sambenedettese
    (24, 2, 2002, 0x9ea818, 0x9d9860), // Imolese × San Marino
    (24, 2, 2002, 0x9ea7bc, 0x9ea7a8), // Sassuolo × Alto Adige
    (30, 2, 2002, 0x9ea7d4, 0x9ea820), // Sambenedettese × Fiorenzuola
    (30, 2, 2002, 0x9ea7a0, 0x9ea818), // Faenza × Imolese
    (30, 2, 2002, 0x9ea7fc, 0x9ea804), // Mestre × Mantova
    (30, 2, 2002, 0x9ea7c8, 0x9ea7ec), // Montichiari × Rimini
    (30, 2, 2002, 0x9ea7f4, 0x9ea7bc), // Gualdo × Sassuolo
    (30, 2, 2002, 0x9ea82c, 0x9ea7a8), // Gubbio × Alto Adige
    (30, 2, 2002, 0x9ea80c, 0x9ea7e4), // Brescello × Teramo
    (30, 2, 2002, 0x9ea7b4, 0x9ea798), // Poggese × Thiene
    (30, 2, 2002, 0x9d9860, 0x9ea834), // San Marino × Trento
    (7, 3, 2002, 0x9ea7bc, 0x9ea80c), // Sassuolo × Brescello
    (7, 3, 2002, 0x9ea834, 0x9ea7a0), // Trento × Faenza
    (7, 3, 2002, 0x9ea7e4, 0x9ea7f4), // Teramo × Gualdo
    (7, 3, 2002, 0x9ea820, 0x9ea82c), // Fiorenzuola × Gubbio
    (7, 3, 2002, 0x9ea818, 0x9ea804), // Imolese × Mantova
    (7, 3, 2002, 0x9ea798, 0x9ea7fc), // Thiene × Mestre
    (7, 3, 2002, 0x9ea7b4, 0x9ea7c8), // Poggese × Montichiari
    (7, 3, 2002, 0x9ea7ec, 0x9ea7d4), // Rimini × Sambenedettese
    (7, 3, 2002, 0x9ea7a8, 0x9d9860), // Alto Adige × San Marino
    (14, 3, 2002, 0x9ea80c, 0x9ea820), // Brescello × Fiorenzuola
    (14, 3, 2002, 0x9ea7e4, 0x9ea82c), // Teramo × Gubbio
    (14, 3, 2002, 0x9ea7fc, 0x9ea818), // Mestre × Imolese
    (14, 3, 2002, 0x9ea7a0, 0x9ea7c8), // Faenza × Montichiari
    (14, 3, 2002, 0x9d9860, 0x9ea7b4), // San Marino × Poggese
    (14, 3, 2002, 0x9ea798, 0x9ea7ec), // Thiene × Rimini
    (14, 3, 2002, 0x9ea804, 0x9ea7bc), // Mantova × Sassuolo
    (14, 3, 2002, 0x9ea7f4, 0x9ea7a8), // Gualdo × Alto Adige
    (14, 3, 2002, 0x9ea7d4, 0x9ea834), // Sambenedettese × Trento
    (21, 3, 2002, 0x9ea834, 0x9ea80c), // Trento × Brescello
    (21, 3, 2002, 0x9ea7a8, 0x9ea7a0), // Alto Adige × Faenza
    (21, 3, 2002, 0x9ea7c8, 0x9ea7f4), // Montichiari × Gualdo
    (21, 3, 2002, 0x9ea7ec, 0x9ea804), // Rimini × Mantova
    (21, 3, 2002, 0x9ea7b4, 0x9ea7fc), // Poggese × Mestre
    (21, 3, 2002, 0x9ea82c, 0x9ea7d4), // Gubbio × Sambenedettese
    (21, 3, 2002, 0x9ea820, 0x9d9860), // Fiorenzuola × San Marino
    (21, 3, 2002, 0x9ea818, 0x9ea7e4), // Imolese × Teramo
    (21, 3, 2002, 0x9ea7bc, 0x9ea798), // Sassuolo × Thiene
    (28, 3, 2002, 0x9ea7a0, 0x9ea820), // Faenza × Fiorenzuola
    (28, 3, 2002, 0x9d9860, 0x9ea82c), // San Marino × Gubbio
    (28, 3, 2002, 0x9ea80c, 0x9ea818), // Brescello × Imolese
    (28, 3, 2002, 0x9ea7d4, 0x9ea7c8), // Sambenedettese × Montichiari
    (28, 3, 2002, 0x9ea7f4, 0x9ea7b4), // Gualdo × Poggese
    (28, 3, 2002, 0x9ea7e4, 0x9ea7ec), // Teramo × Rimini
    (28, 3, 2002, 0x9ea7fc, 0x9ea7bc), // Mestre × Sassuolo
    (28, 3, 2002, 0x9ea798, 0x9ea7a8), // Thiene × Alto Adige
    (28, 3, 2002, 0x9ea804, 0x9ea834), // Mantova × Trento
    (5, 4, 2002, 0x9ea7ec, 0x9ea80c), // Rimini × Brescello
    (5, 4, 2002, 0x9ea7b4, 0x9ea7a0), // Poggese × Faenza
    (5, 4, 2002, 0x9ea818, 0x9ea7f4), // Imolese × Gualdo
    (5, 4, 2002, 0x9ea7a8, 0x9ea804), // Alto Adige × Mantova
    (5, 4, 2002, 0x9ea820, 0x9ea7fc), // Fiorenzuola × Mestre
    (5, 4, 2002, 0x9ea7bc, 0x9ea7d4), // Sassuolo × Sambenedettese
    (5, 4, 2002, 0x9ea7c8, 0x9d9860), // Montichiari × San Marino
    (5, 4, 2002, 0x9ea834, 0x9ea7e4), // Trento × Teramo
    (5, 4, 2002, 0x9ea82c, 0x9ea798), // Gubbio × Thiene
];

// ---------- rx12_16: Serie C2 and Serie D at the Italian turnover: the exchange and the regrouping (ita_ser_a.cpp) ----------

// rx04_1: the language library's state (Langlib.cpp) and the lookup of a translation.

/// Debug flag (u32): when set, `langlib_sprintf` puts "~" marks instead of the arguments [inference: never set].
pub(crate) const G_LANGLIB_MARK_ONLY: usize = 0xb679f4;
/// The scratch line (0x828 bytes): a record read from language.ldb, the argument pieces of `langlib_sprintf`.
pub(crate) const G_LANGLIB_LINE: usize = 0xb6619c;
/// The 10 pointers to the argument pieces in `G_LANGLIB_LINE` (split at the "~").
pub(crate) const G_LANGLIB_PIECES: usize = 0xb66174;
/// The grammar mark before an argument ("{upper}"), kept until the next space.
pub(crate) const G_LANGLIB_MODIFIER_BEFORE: usize = 0xb669c4;
/// The grammar mark after an argument ("\b{s}").
pub(crate) const G_LANGLIB_MODIFIER_AFTER: usize = 0xb671ec;

compare_order!(compare_langlib_compare_string_ptrs, langlib_compare_string_ptrs, IDX_LANGLIB_COMPARE_STRING_PTRS);

// rx04_5: the Norwegian and German forms of the player type words (Langlib.cpp, used by the grammar modifier).

// r7_01_1: the grammar modifier (Langlib.cpp): the entry, the rules of the ten languages (English, French, German,
// Italian, Spanish, Danish, Dutch, Norwegian, Portuguese, Swedish) and the languages without rules.

// ---- Portuguese

// ---- French

/// The six forms of a verb that only agrees in number: the plural for gender 3, the singular otherwise.
pub(crate) const fn french_verb(singular: usize, plural: usize) -> [usize; 6] {
    [singular, singular, singular, plural, singular, singular]
}

// ---------- cx11_12: the real 2001/02 Serie C2/B calendar (ita_ser_c2b.cpp) ----------

/// `g_reserve_comp_row_count`: the reserve competition rows at the end of the club competition table.
pub(crate) const DATABASE_SAVE_RESERVE_COMP_COUNT: usize = 0xae2344;

/// `g_nat_club_count`: the national teams at the end of the club table.
pub(crate) const DATABASE_SAVE_NAT_CLUB_COUNT: usize = 0xae2360;

/// `g_preferences_count`.
pub(crate) const DATABASE_SAVE_PREFERENCES_COUNT: usize = 0xae2370;

/// `g_nation_comp_count`.
pub(crate) const DATABASE_SAVE_NATION_COMP_COUNT: usize = 0xae2380;

/// `g_staff_comp_count`.
pub(crate) const DATABASE_SAVE_STAFF_COMP_COUNT: usize = 0xae2388;

/// `g_colour_count`.
pub(crate) const DATABASE_SAVE_COLOUR_COUNT: usize = 0xae2394;

/// `g_first_name_count`.
pub(crate) const DATABASE_SAVE_FIRST_NAME_COUNT: usize = 0xae2398;

/// `g_second_name_count`.
pub(crate) const DATABASE_SAVE_SECOND_NAME_COUNT: usize = 0xae239c;

/// Copies a 110-byte staff record (`staff::SIZE`) into another and returns the destination.
///
/// `Staff::operator=(src)` on `dest`: the fields one by one in the record's order, the five embedded dates through
/// `Date::operator=` (an 8-byte copy each); every byte of the record is copied. Called by the fake players' record
/// swap (`database_shuffle_player_records`) and by `VIRTUAL_STAFF::relocate_virtual_players` (0x90e9a0).
/// Original: `Staff::operator=` (0x5335f0, Database.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn staff_assign(dest: usize, src: usize) -> usize {
    covered!("rxs1_10 staff record copied");
    core::ptr::copy_nonoverlapping(src as *const u8, dest as *mut u8, staff::SIZE); // rxs1_10: the whole record
    dest
}

/// Comparer for `staff_assign`: side by side, the original into `dest` and the copy into a local record from the same
/// source; the bytes and the returned pointer must agree.
pub(crate) unsafe extern "thiscall" fn compare_staff_assign(dest: usize, src: usize) -> usize {
    let mut mine = [0u8; 0x6e];
    let r = original_fn::<unsafe extern "thiscall" fn(usize, usize) -> usize>(IDX_STAFF_ASSIGN)(dest, src);
    staff_assign(mine.as_mut_ptr() as usize, src);
    let theirs = core::slice::from_raw_parts(dest as *const u8, 0x6e);
    SCOREBOARD.record(r == dest && theirs == &mine[..], || format!("staff_assign(dest {:#x}, src {:#x}): original {:x?} rust {:x?}", dest, src, theirs, &mine[..]));
    r
}

/// Replaces the real people with fake ones ("Use Real Players: No", or the German setup flag).
///
/// `database_apply_fake_players()`, from the game setup: first the player records are shuffled
/// (`database_shuffle_player_records`); then every person with a nation gets a random first and second name of it
/// (`exe::database_pick_first_name_for_nation` / `..._second_name_...`, kept only when not empty) and the empty common
/// name (`free_record`); then the squad players' attributes are shuffled (`database_shuffle_squad_player_attributes`);
/// last, every person with a nation and a player sheet gets plausible caps and goals (`fake_player_caps`) and his
/// `staff::WAGE` and `staff::VALUE` zeroed.
/// Original: `database_apply_fake_players` (0x532e00, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_apply_fake_players() {
    let call = |f: usize| {
        let g: unsafe extern "C" fn() = core::mem::transmute(f);
        g()
    };
    call(FN_DATABASE_SHUFFLE_PLAYER_RECORDS);
    for k in 0..read_i32(G_STAFF_COUNT) {
        let s = staff_at(k as isize);
        let nation = s.nation().addr();
        if nation == 0 {
            continue;
        }
        let first = exe::database_pick_first_name_for_nation(nation);
        if first != 0 && read_u8(first) != 0 {
            s.set_first_name(first);
        }
        let second = exe::database_pick_second_name_for_nation(nation);
        if second != 0 && read_u8(second) != 0 {
            s.set_second_name(second);
        }
        s.set_common_name(free_record());
    }
    call(FN_DATABASE_SHUFFLE_SQUAD_PLAYER_ATTRIBUTES);
    for k in 0..read_i32(G_STAFF_COUNT) {
        let s = staff_at(k as isize);
        if s.nation().addr() == 0 || s.player().is_null() {
            continue;
        }
        fake_player_caps(s);
        s.set_wage((0) as usize);
        s.set_value((0) as usize);
    }
}

/// Comparer for `database_apply_fake_players`: the original only (it draws and rewrites the whole staff table once,
/// at the setup), then what it guarantees is checked: every person with a nation and a player sheet has no wage, no
/// value and no goals without caps.
pub(crate) unsafe extern "C" fn compare_database_apply_fake_players() {
    original_fn::<unsafe extern "C" fn()>(IDX_DATABASE_APPLY_FAKE_PLAYERS)(); // simplification: original only
    let bad = (0..read_i32(G_STAFF_COUNT)).map(|k| staff_at(k as isize)).find(|&s| {
        s.nation().addr() != 0 && !s.player().is_null()
            && ((s.wage() as u32) != 0 || (s.value() as u32) != 0
                || (s.int_apps() == 0 && s.int_goals() != 0))
    });
    SCOREBOARD.record(bad.is_none(), || format!("database_apply_fake_players: person {:#x} keeps a wage, a value or goals without caps", bad.map_or(0, |s| s.addr())));
}

/// Swaps the records of random pairs of players, keeping in place their ids, their club jobs, their abilities and, by
/// a coin, their dates of birth, when the nationality rules allow it.
///
/// `database_shuffle_player_records()`: staff count × 16 (`rdata::F64_16`, truncated) tries of two random people
/// (random(staff count) twice). A try counts when they differ, both have a player sheet (`staff::PLAYER`), both or
/// neither have a non-player sheet (`staff::NON_PLAYER`) and both have a club job (`staff::CLUB_JOB`). When the clubs'
/// nation (`club::NATION`) or division (`club::DIVISION`) differ, the two must have the same
/// `exe::database_is_staff_eu_national` (with 0) and each must pass `exe::database_is_staff_foreign` (his club's nation,
/// 1). Then the 110-byte records are swapped (the second through `Staff::operator=`), the ids (+0) and the club jobs
/// swapped back, with random(2) ≠ 0 the dates of birth swapped back too, and the current and potential abilities of
/// the two player sheets swapped (so the abilities stay with the record's place).
/// Original: `database_shuffle_player_records` (0x533080, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_shuffle_player_records() {
    let assign: unsafe extern "thiscall" fn(usize, usize) -> usize = core::mem::transmute(FN_STAFF_ASSIGN);
    let tries = ftol(read_i32(G_STAFF_COUNT) as f64 * read_f64(rdata::F64_16));
    let mut left = tries;
    while left > 0 {
        let (i, j) = (random(read_i32(G_STAFF_COUNT)), random(read_i32(G_STAFF_COUNT)));
        left -= 1;
        if i == j {
            continue;
        }
        let (a, b) = (staff_at(i as isize), staff_at(j as isize));
        if a.player().is_null() || b.player().is_null() {
            continue;
        }
        if (a.non_player().addr() != 0) != (b.non_player().addr() != 0) {
            continue;
        }
        let (ca, cb) = (a.club_job().addr(), b.club_job().addr());
        if ca == 0 || cb == 0 {
            continue;
        }
        let (na, nb) = (read_u32(ca + club::NATION), read_u32(cb + club::NATION));
        if na != nb || read_u32(ca + club::DIVISION) != read_u32(cb + club::DIVISION) {
            if exe::database_is_staff_eu_national(a, 0usize) != exe::database_is_staff_eu_national(b, 0usize)
                || exe::database_is_staff_foreign(a, na as usize, 1) == 0
                || exe::database_is_staff_foreign(b, nb as usize, 1) == 0
            {
                continue;
            }
        }
        covered!("rxs1_9 player records swapped");
        let mut kept = [0u8; 0x6e]; // record a, by value
        core::ptr::copy_nonoverlapping(a.addr() as *const u8, kept.as_mut_ptr(), 0x6e);
        core::ptr::copy_nonoverlapping(b.addr() as *const u8, a.addr() as *mut u8, 0x6e);
        assign(b.addr(), kept.as_ptr() as usize);
        for field in [0, staff::CLUB_JOB] {
            let (x, y) = (read_u32(a.addr() + field), read_u32(b.addr() + field));
            write_u32(a.addr() + field, y);
            write_u32(b.addr() + field, x);
        }
        if random(2) != 0 {
            let born = read_u64(a.addr() + staff::DATE_OF_BIRTH); // rxs1_9: the dates of birth stay
            write_u64(a.addr() + staff::DATE_OF_BIRTH, read_u64(b.addr() + staff::DATE_OF_BIRTH));
            write_u64(b.addr() + staff::DATE_OF_BIRTH, born);
        }
        let (pa, pb) = (a.player(), b.player());
        let (current, potential) = (pa.current_ability(), pa.potential_ability());
        pa.set_current_ability(pb.current_ability());
        pa.set_potential_ability(pb.potential_ability());
        pb.set_current_ability(current);
        pb.set_potential_ability(potential);
    }
}

/// Comparer for `database_shuffle_player_records`: the original only (thousands of draws over the staff table), then
/// what it guarantees is checked: every record keeps its id (+0) and its club job.
pub(crate) unsafe extern "C" fn compare_database_shuffle_player_records() {
    let place = |k: i32| {
        let s = staff_at(k as isize);
        (read_u32(s.addr()), (s.club_job().addr() as u32))
    };
    let before: Vec<(u32, u32)> = (0..read_i32(G_STAFF_COUNT)).map(place).collect();
    original_fn::<unsafe extern "C" fn()>(IDX_DATABASE_SHUFFLE_PLAYER_RECORDS)(); // simplification: original only
    let bad = (0..before.len() as i32).find(|&k| place(k) != before[k as usize]);
    SCOREBOARD.record(bad.is_none(), || format!("database_shuffle_player_records: the record at {} changed its id or club job", bad.unwrap_or(-1)));
}

/// Swaps attributes between random similar squad mates of every club, then rebalances every player.
///
/// `database_shuffle_squad_player_attributes()`: for each club (`G_CLUB_COUNT`), 100 tries of two random squad places
/// (random(50) twice, `club::SQUAD`). Both must be people with a player sheet; with caps (`staff::INT_APPS`) on either,
/// their `.current_ability()` may differ by 10 at most; their `staff::AGE` by 4 at most. Then, each with a coin
/// (random(2) ≠ 0): pace and acceleration swapped; stamina swapped; jumping and heading swapped (only when the first is
/// not a defender rated 20, tested before the coin); and always the current and potential abilities swapped. Last,
/// every person with a player sheet is rebalanced (`exe::staff_normalise_player_physical_attributes`, then
/// `exe::staff_normalise_player_attributes`).
/// Original: `database_shuffle_squad_player_attributes` (0x533710, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_shuffle_squad_player_attributes() {
    let swap_byte = |a: PlayerSheet, b: PlayerSheet, field: usize| {
        let x = read_u8(a.addr() + field);
        write_u8(a.addr() + field, read_u8(b.addr() + field));
        write_u8(b.addr() + field, x);
    };
    for c in 0..read_i32(G_CLUB_COUNT) {
        let club = club_at(c as isize);
        for _ in 0..100 {
            let i = random(0x32);
            let a = Staff(club.squad(i as usize));
            let j = random(0x32);
            let b = Staff(club.squad(j as usize));
            if a.is_null() || a.player().is_null() || b.is_null() || b.player().is_null() {
                continue;
            }
            let (pa, pb) = (a.player(), b.player());
            let capped = a.int_apps() != 0 || b.int_apps() != 0;
            if capped && (pa.current_ability() as i32 - pb.current_ability() as i32).abs() > 10 {
                continue;
            }
            if ((a.age() as i8) as i32 - (b.age() as i8) as i32).abs() > 4 {
                continue;
            }
            if random(2) != 0 {
                swap_byte(pa, pb, player_sheet::PLAYER_PACE);
                swap_byte(pa, pb, player_sheet::ACCELERATION);
            }
            if random(2) != 0 {
                swap_byte(pa, pb, player_sheet::STAMINA);
            }
            if pa.defender() != 0x14 && random(2) != 0 {
                swap_byte(pa, pb, player_sheet::JUMPING);
                swap_byte(pa, pb, player_sheet::HEADING);
            }
            covered!("rxs1_9 squad mates swap abilities");
            let (current, potential) = (pa.current_ability(), pa.potential_ability()); // rxs1_9: the abilities swapped
            pa.set_current_ability(pb.current_ability());
            pa.set_potential_ability(pb.potential_ability());
            pb.set_current_ability(current);
            pb.set_potential_ability(potential);
        }
    }
    for k in 0..read_i32(G_STAFF_COUNT) {
        let s = staff_at(k as isize);
        if !s.player().is_null() {
            exe::staff_normalise_player_physical_attributes(s);
            exe::staff_normalise_player_attributes(s);
        }
    }
}

/// Comparer for `database_shuffle_squad_player_attributes`: the original only (draws over every squad and rebalances
/// every player once, at the setup).
pub(crate) unsafe extern "C" fn compare_database_shuffle_squad_player_attributes() {
    original_fn::<unsafe extern "C" fn()>(IDX_DATABASE_SHUFFLE_SQUAD_PLAYER_ATTRIBUTES)() // simplification: original only
}

/// The international caps and goals of a fake player, made plausible for his age, ability and reputation.
///
/// Caps (`staff::INT_APPS`): none yet, a player with `.current_ability()` above 140 and `staff::AGE` above 20 gets a
/// random(3) with one chance in 4 (random(4) = 0); with caps, by his age today (`exe::database_get_staff_age` with
/// `G_CURRENT_DATE`): below 20, below 30 with ability below 80, or below 26 with `.home_reputation()` below 4750 lose
/// them; below 25 with more than 10 caps random(5); otherwise caps − random(caps). Goals (`staff::INT_GOALS`), when he
/// has some: none without caps; more than 4 and neither attacker nor attacking midfielder (rating 20) gives 1; more goals
/// than caps gives random(caps) to an attacker and none otherwise; else one chance in 3 (random(3) = 0) of
/// random(3) + 1 more, otherwise 1 + random(goals) fewer (the byte wraps). No caps, no goals.
pub(crate) unsafe fn fake_player_caps(s: Staff) {
    let p = s.player();
    let age = || exe::database_get_staff_age(s, G_CURRENT_DATE as *const u16);
    let mut caps = s.int_apps();
    if caps == 0 {
        if p.current_ability() > 0x8c && (s.age() as i8) > 0x14 && random(4) == 0 {
            caps = random(3) as u8;
        }
    } else if age() < 0x14 || (age() < 0x1e && p.current_ability() < 0x50) || (age() < 0x1a && p.home_reputation() < 0x128e) {
        caps = 0;
    } else if age() < 0x19 && caps > 10 {
        caps = random(5) as u8;
    } else {
        covered!("rxs1_9 fake player keeps fewer caps");
        caps = caps.wrapping_sub(random(caps as i32) as u8); // rxs1_9: fewer caps
    }
    s.set_int_apps(caps);
    let mut goals = s.int_goals();
    if goals != 0 {
        let striker = p.attacker() == 0x14;
        goals = if caps == 0 {
            0
        } else if goals > 4 && !striker && p.attacking_midfielder() != 0x14 {
            1
        } else if goals > caps {
            if striker { random(caps as i32) as u8 } else { 0 }
        } else if random(3) != 0 {
            goals.wrapping_add(0xffu8.wrapping_sub(random(goals as i32) as u8))
        } else {
            goals.wrapping_add(random(3) as u8 + 1)
        };
        s.set_int_goals(goals);
    }
    if caps == 0 {
        s.set_int_goals(0);
    }
}

/// `database_shuffle_player_records` (0x533080, cdecl()).
pub(crate) const FN_DATABASE_SHUFFLE_PLAYER_RECORDS: usize = 0x533080;

/// `database_shuffle_squad_player_attributes` (0x533710, cdecl()).
pub(crate) const FN_DATABASE_SHUFFLE_SQUAD_PLAYER_ATTRIBUTES: usize = 0x533710;

/// Loads the database from index.dat and the table files, from the Data folder (`from_save` = 0, fread) or from the
/// saved game's container (`from_save` ≠ 0, zread), in the linked layout (`shared` ≠ 0: a few big blocks with the
/// tables inside, spare rows for the people the game creates, and the ids turned into pointers at the end) or in the
/// separate one (`shared` = 0: one malloc per table, ids kept).
///
/// In order: the temporary folder's path; every table freed (`exe::database_free_all_tables`); the "Loading database"
/// progress bar (46 steps); the language files (see `load_db_language_files`); index.dat (see `load_db_read_index`;
/// missing or short: returns 0). Then `G_DATABASE_SHARED_ALLOC_MODE` = `shared` and the first pass over the 22 entries:
/// the separate layout (`load_db_allocate_separately`) or the linked one (`load_db_size_linked`, `load_db_place_linked`
/// and `load_db_fill_linked_rows`, with spare rows = 16 − `LOAD_DB_RESERVE_MANAGER_ROWS`). The second pass reads every
/// file into its table (`load_db_read_tables`; a missing file or a short read returns 0). The reserve rows become 127
/// and 16 in the linked layout (0 and 0 in the separate one); a version 1 staff.dat is converted
/// (`load_db_convert_staff_v1`); the linked layout resolves the ids (`resolve_database_indexes`(0)), the separate one
/// numbers the nation competitions and their history from 0. "duff.out" is deleted; every person but the last 16 and
/// the free ones is checked (`load_db_fix_person`); with no index extension the national teams and the reserve
/// divisions are fixed (`load_db_fix_clubs`); last, the fixed keys (`set_key_ids`). Returns 1.
/// Original: `load_database` (0x528540, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn load_database(source: usize, shared: u32, from_save: u32) -> u32 {
    covered!("r7_02_1 load database");
    let zip = from_save != 0;
    let mut temp = [0u8; 0x104];
    copy_text(temp.as_mut_ptr(), exe::utils_build_file_path(LOAD_DB_TEMP_KEY, LOAD_DB_EMPTY_TEXT) as *const u8);
    exe::database_free_all_tables();
    let progress_text: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_LANGLIB_SPRINTF);
    let mut text = [0u8; 0x100];
    progress_text(text.as_mut_ptr() as usize, LOAD_DB_PROGRESS_TEXT);
    load_db_progress(&text, 0);
    load_db_language_files(source, zip, &temp);
    let extension = match load_db_read_index(source, zip) {
        Some(e) => e,
        None => return 0,
    };
    let spare = 0x10 - read_i32(LOAD_DB_RESERVE_MANAGER_ROWS);
    load_db_progress(&text, 1);
    let mut step = 2;
    write_u32(G_DATABASE_SHARED_ALLOC_MODE, shared);
    if shared == 0 {
        covered!("r7_02_1 separate layout");
        LOAD_DB_LAST_SPARE.store(0, Relaxed);
        load_db_allocate_separately(&text, &mut step);
    } else {
        covered!("r7_02_1 linked layout");
        LOAD_DB_LAST_SPARE.store(spare.max(0) as usize, Relaxed);
        let blocks = load_db_size_linked(&text, &mut step, extension, spare);
        load_db_place_linked(&blocks);
        load_db_fill_linked_rows(extension, spare);
    }
    if !load_db_read_tables(&text, &mut step, source, zip) {
        return 0;
    }
    load_db_progress(&text, step);
    if read_u32(G_DATABASE_SHARED_ALLOC_MODE) == 0 {
        write_i32(LOAD_DB_RESERVE_COMP_ROWS, 0);
        write_i32(LOAD_DB_RESERVE_MANAGER_ROWS, 0);
    } else {
        write_i32(LOAD_DB_RESERVE_COMP_ROWS, LOAD_DB_RESERVE_COMPS);
        write_i32(LOAD_DB_RESERVE_MANAGER_ROWS, read_i32(LOAD_DB_RESERVE_MANAGER_ROWS).wrapping_add(spare));
    }
    LOAD_DB_LAST_V1_ROWS.store(read_i32(LOAD_DB_STAFF_V1_COUNT).max(0) as usize, Relaxed);
    if read_usize(LOAD_DB_STAFF_V1_TABLE) != 0 {
        covered!("r7_02_1 version 1 people converted");
        load_db_convert_staff_v1();
    }
    if read_u32(G_DATABASE_SHARED_ALLOC_MODE) != 0 {
        resolve_database_indexes(0);
    } else {
        for k in 0..read_i32(LOAD_DB_NATION_COMP_COUNT).max(0) {
            write_i32(read_usize(LOAD_DB_NATION_COMP_TABLE) + k as usize * 0x6b, k);
        }
        for k in 0..read_i32(G_NATION_COMP_HISTORY_COUNT).max(0) {
            write_i32(read_usize(G_NATION_COMP_HISTORY_TABLE) + k as usize * 0x1a, k);
        }
    }
    exe::crt_remove(LOAD_DB_DUFF_OUT as *const u8);
    let table = read_usize(G_STAFF_TABLE);
    let mut k = 0;
    while k < read_i32(G_STAFF_COUNT) {
        let p = Staff(table + k as usize * staff::SIZE);
        if read_i32(p.addr()) < read_i32(G_STAFF_COUNT) - 0x10 && p.classification() != 6 {
            load_db_fix_person(p.addr(), zip);
        }
        k += 1;
    }
    if extension == 0 {
        load_db_fix_clubs();
    }
    let set_key_ids: unsafe extern "C" fn() -> u32 =
        core::mem::transmute(LOAD_DB_SET_KEYS_NEXT.wrapping_add(exe_immediate(LOAD_DB_SET_KEYS_CALL as *const i32) as usize));
    set_key_ids();
    1
}

/// Comparer: the copy loads first (its own free of every table first) and the photo is taken; the draws and the empty
/// common name go back to before; then the original loads over it (freeing the copy's tables) and its photo is
/// compared, the pointers by the table and offset they point to. The original's database stays.
pub(crate) unsafe extern "C" fn compare_load_database(source: usize, shared: u32, from_save: u32) -> u32 {
    let o = original_fn::<unsafe extern "C" fn(usize, u32, u32) -> u32>(IDX_LOAD_DATABASE);
    // the fixed keys too: the copy ends with set_key_ids, which points them at its own tables; the original must start
    // from the keys it would have seen (batch 381: a club's reserve check read a freed key)
    let before = crate::comparison::MemorySnapshot::read(&[(0xde1f5c, 8), (0xad6c30, 4), (G_EMPTY_COMMON_NAME_INDEX, 4), (KEY_COLOUR_BLACK, 0xe88)]);
    let n = crate::rng::pause_trace(|| load_database(source, shared, from_save));
    let rust = load_db_photo();
    before.write_back();
    let r = o(source, shared, from_save);
    let original = load_db_photo();
    let difference = load_db_first_difference(&original, &rust);
    SCOREBOARD.record(r == n && difference.is_none(), || {
        format!("load_database(shared {}, save {}) original={} rust={} {}", shared, from_save, r, n, difference.clone().unwrap_or_default())
    });
    r
}

/// One step of the "Loading database" progress bar.
pub(crate) unsafe fn load_db_progress(text: &[u8], step: i32) {
    exe::screenmanager_send_network_status_message(G_SCREEN_MANAGER, text.as_ptr() as usize, step as i16 as i32, LOAD_DB_STEPS, -1);
}

/// The language files: from the saved game's container into the temporary folder (none: the configured language goes
/// back to 0), or every *.lng of the Data folder copied into it; then, when the configured language has no file, the
/// language goes back to 0 (English).
pub(crate) unsafe fn load_db_language_files(source: usize, zip: bool, temp: &[u8; 0x104]) {
    if zip {
        if exe::zextract_matching_files(source as *const u8, temp.as_ptr(), LOAD_DB_LNG_PATTERN) == 0 {
            exe::config_set_language(read_usize(G_CONFIG), 0);
        }
    } else {
        let copy: unsafe extern "C" fn(usize, usize) = core::mem::transmute(FN_UTILS_COPY_FILE);
        let mut path = [0u8; 0x104];
        let mut found = [0u8; 0x114];
        let mut target = [0u8; 0x104];
        exe::crt_makepath(path.as_mut_ptr(), 0usize, source, LOAD_DB_LNG_PATTERN, 0usize);
        let mut r = exe::file_find_first(path.as_ptr() as usize, found.as_mut_ptr() as usize, 0);
        while r == 0 {
            let name = found.as_ptr() as usize + file_find_state::FILE_NAME;
            exe::crt_makepath(path.as_mut_ptr(), 0usize, source, name, 0usize);
            copy_text(target.as_mut_ptr(), exe::utils_build_file_path(LOAD_DB_TEMP_KEY, name) as *const u8);
            copy(path.as_ptr() as usize, target.as_ptr() as usize);
            r = exe::file_find_next(found.as_mut_ptr());
        }
        exe::file_find_close(found.as_ptr() as usize);
    }
    let config = read_usize(G_CONFIG);
    if exe::database_language_file_exists(read_u32(config + 8)) == 0 {
        exe::config_set_language(read_usize(G_CONFIG), 0);
    }
}

/// index.dat: the two header counts, the 22 entries and, after them, an optional extension byte. With it: 460 bytes
/// skipped, the clubs' English name index (a count, −1 for none, then the count of 4-byte entries, malloc'ed into
/// `G_CLUB_ENGLISH_NAME_INDEX_TABLE`) and the names language; without it the names language is 0. Returns the
/// extension byte, or None when the file is missing or the header or the entries come short.
pub(crate) unsafe fn load_db_read_index(source: usize, zip: bool) -> Option<u8> {
    let f = LoadDbFile::open(source, LOAD_DB_INDEX_DAT, zip);
    if f.handle == 0 {
        return None;
    }
    if f.read(LOAD_DB_RESERVE_COMP_ROWS, 4, 1) != 1 || f.read(LOAD_DB_RESERVE_MANAGER_ROWS, 4, 1) != 1
        || f.read(LOAD_DB_INDEX, LOAD_DB_ENTRY_SIZE as u32, LOAD_DB_INDEX_SLOTS as u32) != LOAD_DB_INDEX_SLOTS as u32 {
        f.close();
        return None;
    }
    let mut extension = 0u8;
    f.read(&mut extension as *mut u8 as usize, 1, 1);
    LOAD_DB_LAST_NAME_INDEX.store(0, Relaxed);
    if extension == 0 {
        covered!("r7_02_1 index without extension");
        write_i32(G_DATABASE_NAMES_LANGUAGE, 0);
    } else {
        covered!("r7_02_1 index with extension");
        let mut skipped = [0u8; 0x1cc];
        f.read(skipped.as_mut_ptr() as usize, 0x1cc, 1);
        let mut n = 0u32;
        f.read(&mut n as *mut u32 as usize, 4, 1);
        if n != u32::MAX {
            let p = exe::crt_malloc(n << 2);
            write_usize(G_CLUB_ENGLISH_NAME_INDEX_TABLE, p);
            if p == 0 {
                database_fatal_error(0x917);
            }
            LOAD_DB_LAST_NAME_INDEX.store(n as usize, Relaxed);
            f.read(p, n.wrapping_mul(4), 1);
        }
        f.read(G_DATABASE_NAMES_LANGUAGE, 4, 1);
    }
    f.close();
    Some(extension)
}

/// The separate layout: each entry's table gets its own malloc (a null one stops the game with its line). The
/// reserve competition rows are zeroed at each entry; the people, the three name tables and their entries lose the
/// spare manager rows; the non-players and the preferences too, in their counts only.
pub(crate) unsafe fn load_db_allocate_separately(text: &[u8], step: &mut i32) {
    for k in 0..LOAD_DB_INDEX_SLOTS {
        load_db_progress(text, *step);
        *step += 1;
        write_i32(LOAD_DB_RESERVE_COMP_ROWS, 0);
        let e = LOAD_DB_INDEX + k * LOAD_DB_ENTRY_SIZE;
        let at = e + db_index_entry::RECORD_COUNT;
        let n = read_i32(at);
        let spare = read_i32(LOAD_DB_RESERVE_MANAGER_ROWS);
        let without_spare = |count: usize| {
            let m = read_i32(at).wrapping_sub(read_i32(LOAD_DB_RESERVE_MANAGER_ROWS));
            write_i32(at, m);
            write_i32(count, m);
            m
        };
        match read_i32(e + LOAD_DB_ENTRY_TABLE_ID) {
            0 => { load_db_add(G_CLUB_COUNT, n); load_db_malloc(G_CLUB_TABLE, n.wrapping_mul(club::SIZE as i32), 0x982); }
            1 => { load_db_add(LOAD_DB_NAT_CLUB_COUNT, n); load_db_malloc(G_NAT_CLUB_TABLE, n.wrapping_mul(club::SIZE as i32), 0x98b); }
            2 => { load_db_add(LOAD_DB_COLOUR_COUNT, n); load_db_malloc(G_COLOUR_TABLE, n.wrapping_mul(0x3a), 0x9af); }
            3 => { load_db_add(G_CONTINENT_COUNT, n); load_db_malloc(G_CONTINENT_TABLE, n.wrapping_mul(0xc6), 0x94c); }
            4 => { write_i32(G_NATION_COUNT, n); load_db_malloc(G_NATION_TABLE, n.wrapping_mul(nation::SIZE as i32), 0x9b8); }
            5 => { write_i32(G_STADIUM_COUNT, n); load_db_malloc(G_STADIUM_TABLE, n.wrapping_mul(0x4e), 0x9c1); }
            6 => {
                let m = without_spare(G_STAFF_COUNT);
                load_db_malloc(G_STAFF_TABLE, m.wrapping_mul(staff::SIZE as i32), 0x9cc);
                if read_i32(e + db_index_entry::VERSION) == 1 {
                    covered!("r7_02_1 separate version 1 people");
                    let v1 = without_spare(LOAD_DB_STAFF_V1_COUNT);
                    load_db_malloc(LOAD_DB_STAFF_V1_TABLE, v1.wrapping_mul(LOAD_DB_STAFF_V1_SIZE as i32), 0x9d8);
                }
            }
            7 => { load_db_add(G_OFFICIAL_COUNT, n); load_db_malloc(G_OFFICIAL_TABLE, n.wrapping_mul(0x2b), 0x955); }
            9 => { write_i32(G_NON_PLAYER_COUNT, n.wrapping_sub(spare)); load_db_malloc(G_NON_PLAYER_TABLE, n.wrapping_mul(0x44), 0x9ef); }
            10 => { write_i32(G_PLAYER_DATA_COUNT, n); load_db_malloc(G_PLAYER_DATA_TABLE, n.wrapping_mul(0x46), 0x9f8); }
            0xb => { load_db_add(LOAD_DB_STAFF_COMP_COUNT, n); load_db_malloc(G_STAFF_COMP_TABLE, n.wrapping_mul(0x65), 0x994); }
            0xc => { load_db_add(G_CLUB_COMP_COUNT, n); load_db_malloc(G_CLUB_COMP_TABLE, n.wrapping_mul(0x6b), 0x99d); }
            0xd => { let m = without_spare(LOAD_DB_FIRST_NAME_COUNT); load_db_malloc(G_FIRST_NAME_TABLE, m.wrapping_mul(0x3c), 0x95e); }
            0xe => { let m = without_spare(LOAD_DB_SECOND_NAME_COUNT); load_db_malloc(G_SECOND_NAME_TABLE, m.wrapping_mul(0x3c), 0x967); }
            0xf => { let m = without_spare(G_COMMON_NAME_COUNT); load_db_malloc(G_COMMON_NAME_TABLE, m.wrapping_mul(0x3c), 0x970); }
            0x10 => { load_db_add(LOAD_DB_NATION_COMP_COUNT, n); load_db_malloc(LOAD_DB_NATION_COMP_TABLE, n.wrapping_mul(0x6b), 0x9a6); }
            0x11 => { write_i32(G_STAFF_HISTORY_COUNT, n); load_db_malloc(G_STAFF_HISTORY_TABLE, n.wrapping_mul(0x11), 0xa03); }
            0x12 => { load_db_add(G_STAFF_COMP_HISTORY_COUNT, n); load_db_malloc(G_STAFF_COMP_HISTORY_TABLE, n.wrapping_mul(0x3a), 0xa0e); }
            0x13 => { load_db_add(G_CLUB_COMP_HISTORY_COUNT, n); load_db_malloc(G_CLUB_COMP_HISTORY_TABLE, n.wrapping_mul(0x1a), 0xa19); }
            0x14 => { load_db_add(G_NATION_COMP_HISTORY_COUNT, n); load_db_malloc(G_NATION_COMP_HISTORY_TABLE, n.wrapping_mul(0x1a), 0xa22); }
            0x15 => { load_db_add(G_CITY_COUNT, n); load_db_malloc(G_CITY_TABLE, n.wrapping_mul(0x38), 0x979); }
            0x16 => { write_i32(LOAD_DB_PREFERENCES_COUNT, n.wrapping_sub(spare)); load_db_malloc(G_PREFERENCES_TABLE, n.wrapping_mul(0x34), 0x9e6); }
            _ => {}
        }
    }
}

/// The linked layout, first pass: the counts and the bytes of each block. The people get the spare rows plus 0x5f05
/// (0x52d with the index extension), the non-players the spare rows plus 23,000 (none with the extension), the player
/// sheets 0x52d, the club competitions the 127 reserve rows and the name tables the spare rows. A version 1 staff.dat
/// gets its own 157-byte table, and the preferences theirs (the spare rows added).
pub(crate) unsafe fn load_db_size_linked(text: &[u8], step: &mut i32, extension: u8, spare: i32) -> LoadDbBlocks {
    let mut b = LoadDbBlocks::default();
    for k in 0..LOAD_DB_INDEX_SLOTS {
        load_db_progress(text, *step);
        *step += 1;
        let e = LOAD_DB_INDEX + k * LOAD_DB_ENTRY_SIZE;
        let n = read_i32(e + db_index_entry::RECORD_COUNT);
        let mul = |rows: i32, size: usize| rows.wrapping_mul(size as i32);
        match read_i32(e + LOAD_DB_ENTRY_TABLE_ID) {
            0 => { load_db_add(G_CLUB_COUNT, n); b.clubs = b.clubs.wrapping_add(mul(n, club::SIZE)); }
            1 => {
                load_db_add(LOAD_DB_NAT_CLUB_COUNT, n);
                load_db_add(G_CLUB_COUNT, n);
                b.clubs = b.clubs.wrapping_add(mul(n, club::SIZE));
            }
            2 => { load_db_add(LOAD_DB_COLOUR_COUNT, n); b.shared = b.shared.wrapping_add(mul(n, 0x3a)); }
            3 => { load_db_add(G_CONTINENT_COUNT, n); b.shared = b.shared.wrapping_add(mul(n, 0xc6)); }
            4 => { write_i32(G_NATION_COUNT, n); b.shared = b.shared.wrapping_add(mul(n, nation::SIZE)); }
            5 => { write_i32(G_STADIUM_COUNT, n); b.shared = b.shared.wrapping_add(mul(n, 0x4e)); }
            6 => {
                let rows = n.wrapping_add(spare).wrapping_add(if extension == 0 { 0x5f05 } else { LOAD_DB_STAFF_SLACK });
                write_i32(G_STAFF_COUNT, rows);
                // performance (branch desempenho): room for the virtual players of matches played at once
                b.staff = b.staff.wrapping_add(mul(rows.wrapping_add(PARALLEL_VIRTUAL_ROWS), staff::SIZE));
                if read_i32(e + db_index_entry::VERSION) == 1 {
                    covered!("r7_02_1 linked version 1 people");
                    write_i32(LOAD_DB_STAFF_V1_COUNT, n);
                    load_db_malloc(LOAD_DB_STAFF_V1_TABLE, mul(n, LOAD_DB_STAFF_V1_SIZE), 0xa7f);
                }
            }
            7 => load_db_add(G_OFFICIAL_COUNT, n),
            9 => {
                let rows = if extension == 0 { n.wrapping_add(spare).wrapping_add(LOAD_DB_FREE_PEOPLE) } else { n.wrapping_add(spare) };
                write_i32(G_NON_PLAYER_COUNT, rows);
                b.non_players = b.non_players.wrapping_add(mul(rows, 0x44));
            }
            10 => {
                let rows = n.wrapping_add(LOAD_DB_STAFF_SLACK);
                write_i32(G_PLAYER_DATA_COUNT, rows);
                b.player_data = b.player_data.wrapping_add(mul(rows.wrapping_add(PARALLEL_VIRTUAL_ROWS), 0x46)); // the same room
            }
            0xb => { load_db_add(LOAD_DB_STAFF_COMP_COUNT, n); b.shared = b.shared.wrapping_add(mul(n, 0x65)); }
            0xc => {
                load_db_add(G_CLUB_COMP_COUNT, n.wrapping_add(LOAD_DB_RESERVE_COMPS));
                b.shared = b.shared.wrapping_add(mul(n.wrapping_add(LOAD_DB_RESERVE_COMPS), 0x6b));
            }
            0xd => { load_db_add(LOAD_DB_FIRST_NAME_COUNT, n.wrapping_add(spare)); b.shared = b.shared.wrapping_add(mul(n.wrapping_add(spare), 0x3c)); }
            0xe => { load_db_add(LOAD_DB_SECOND_NAME_COUNT, n.wrapping_add(spare)); b.shared = b.shared.wrapping_add(mul(n.wrapping_add(spare), 0x3c)); }
            0xf => { load_db_add(G_COMMON_NAME_COUNT, n.wrapping_add(spare)); b.shared = b.shared.wrapping_add(mul(n.wrapping_add(spare), 0x3c)); }
            0x10 => {
                load_db_add(G_CLUB_COMP_COUNT, n);
                load_db_add(LOAD_DB_NATION_COMP_COUNT, n);
                b.shared = b.shared.wrapping_add(mul(n, 0x6b));
            }
            0x11 => { write_i32(G_STAFF_HISTORY_COUNT, n); b.staff_history = b.staff_history.wrapping_add(mul(n, 0x11)); }
            0x12 => { load_db_add(G_STAFF_COMP_HISTORY_COUNT, n); b.staff_comp_history = b.staff_comp_history.wrapping_add(mul(n, 0x3a)); }
            0x13 => { load_db_add(G_CLUB_COMP_HISTORY_COUNT, n); b.comp_history = b.comp_history.wrapping_add(mul(n, 0x1a)); }
            0x14 => {
                load_db_add(G_CLUB_COMP_HISTORY_COUNT, n);
                load_db_add(G_NATION_COMP_HISTORY_COUNT, n);
                b.comp_history = b.comp_history.wrapping_add(mul(n, 0x1a));
            }
            0x15 => { load_db_add(G_CITY_COUNT, n); b.shared = b.shared.wrapping_add(mul(n, 0x38)); }
            0x16 => {
                write_i32(LOAD_DB_PREFERENCES_COUNT, n.wrapping_add(spare));
                load_db_malloc(G_PREFERENCES_TABLE, mul(n.wrapping_add(spare), 0x34), 0xa8c);
            }
            _ => {}
        }
    }
    b
}

/// The linked layout, second pass: the blocks (the people history, the shared block and the staff competition history
/// through GlobalAlloc in the linked mode, the rest through malloc; any null stops the game, line 0xac6), then each
/// table inside the shared block in a fixed order (continents, the three name tables, cities, staff competitions,
/// club competitions with the nation competitions before the reserve rows, colours, nations, stadiums), the nation
/// competition history at the end of the competition history and the national teams at the end of the clubs. The
/// people and player sheet counts lose their 0x52d slack rows.
pub(crate) unsafe fn load_db_place_linked(b: &LoadDbBlocks) {
    write_usize(G_STAFF_HISTORY_TABLE, load_db_block(b.staff_history));
    write_usize(G_CONTINENT_TABLE, load_db_block(b.shared));
    write_usize(G_CLUB_TABLE, exe::crt_malloc(b.clubs as u32));
    write_usize(G_STAFF_TABLE, exe::crt_malloc(b.staff as u32));
    write_usize(G_PLAYER_DATA_TABLE, exe::crt_malloc(b.player_data as u32));
    write_usize(G_NON_PLAYER_TABLE, exe::crt_malloc(b.non_players as u32));
    write_usize(G_STAFF_COMP_HISTORY_TABLE, load_db_block(b.staff_comp_history));
    write_usize(G_CLUB_COMP_HISTORY_TABLE, exe::crt_malloc(b.comp_history as u32));
    write_usize(G_OFFICIAL_TABLE, exe::crt_malloc(read_i32(G_OFFICIAL_COUNT).wrapping_mul(0x2b) as u32));
    let blocks = [G_STAFF_HISTORY_TABLE, G_CONTINENT_TABLE, G_CLUB_TABLE, G_STAFF_TABLE, G_PLAYER_DATA_TABLE,
        G_NON_PLAYER_TABLE, G_STAFF_COMP_HISTORY_TABLE, G_CLUB_COMP_HISTORY_TABLE, G_OFFICIAL_TABLE];
    if blocks.iter().any(|&t| read_usize(t) == 0) {
        database_fatal_error(0xac6);
    }
    let base = read_usize(G_CONTINENT_TABLE);
    let count = |g: usize| read_i32(g) as isize;
    // each table starts where the previous one ends: (table, the previous table's rows, its record size)
    let mut at = 0isize;
    let mut place = |table: usize, rows: isize, size: isize| -> isize {
        at += rows * size;
        write_usize(table, (base as isize + at) as usize);
        at
    };
    place(G_FIRST_NAME_TABLE, count(G_CONTINENT_COUNT), 0xc6);
    place(G_SECOND_NAME_TABLE, count(LOAD_DB_FIRST_NAME_COUNT), 0x3c);
    place(G_COMMON_NAME_TABLE, count(LOAD_DB_SECOND_NAME_COUNT), 0x3c);
    place(G_CITY_TABLE, count(G_COMMON_NAME_COUNT), 0x3c);
    place(G_STAFF_COMP_TABLE, count(G_CITY_COUNT), 0x38);
    let comps = place(G_CLUB_COMP_TABLE, count(LOAD_DB_STAFF_COMP_COUNT), 0x65);
    let nation_rows = count(LOAD_DB_NATION_COMP_COUNT) + LOAD_DB_RESERVE_COMPS as isize;
    write_usize(LOAD_DB_NATION_COMP_TABLE, (base as isize + comps + (count(G_CLUB_COMP_COUNT) - nation_rows) * 0x6b) as usize);
    place(G_COLOUR_TABLE, count(G_CLUB_COMP_COUNT), 0x6b);
    place(G_NATION_TABLE, count(LOAD_DB_COLOUR_COUNT), 0x3a);
    place(G_STADIUM_TABLE, count(G_NATION_COUNT), nation::SIZE as isize);
    let history = read_usize(G_CLUB_COMP_HISTORY_TABLE) as isize;
    write_usize(G_NATION_COMP_HISTORY_TABLE, (history + (count(G_CLUB_COMP_HISTORY_COUNT) - count(G_NATION_COMP_HISTORY_COUNT)) * 0x1a) as usize);
    let clubs = read_usize(G_CLUB_TABLE) as isize;
    write_usize(G_NAT_CLUB_TABLE, (clubs + (count(G_CLUB_COUNT) - count(LOAD_DB_NAT_CLUB_COUNT)) * club::SIZE as isize) as usize);
    write_i32(G_STAFF_COUNT, read_i32(G_STAFF_COUNT).wrapping_sub(LOAD_DB_STAFF_SLACK));
    write_i32(G_PLAYER_DATA_COUNT, read_i32(G_PLAYER_DATA_COUNT).wrapping_sub(LOAD_DB_STAFF_SLACK));
}

/// The rows the linked layout adds: the 127 reserve competitions (id, empty names, no nation, continent or colours),
/// with no index extension the 23,000 free people (classification 6) with their free non-player sheets, and the spare
/// rows at the end of the people, the name tables (empty name, weight 1), the non-players and the preferences.
pub(crate) unsafe fn load_db_fill_linked_rows(extension: u8, spare: i32) {
    for i in 1..=LOAD_DB_RESERVE_COMPS {
        let row = read_i32(G_CLUB_COMP_COUNT) - i;
        let c = read_usize(G_CLUB_COMP_TABLE) + row as usize * 0x6b;
        write_i32(c, row);
        write_u8(c + competition::NAME, 0);
        write_u8(c + competition::SHORT_NAME, 0);
        write_u8(c + competition::THREE_LETTER_NAME, 0); // a byte the original zeroes
        write_u8(c + competition::CLUB_COMP_SCOPE, 0); // two bytes the original zeroes
        write_u8(c + competition::CLUB_COMP_SELECTED, 0);
        for o in [competition::CONTINENT, competition::NATION, competition::FOREGROUND_COLOUR, competition::BACKGROUND_COLOUR] {
            write_i32(c + o, -1);
        }
        write_u16(c + competition::REPUTATION, 0); // r7_02_1: reserve competition reputation
    }
    if extension == 0 {
        covered!("r7_02_1 free people rows");
        for i in 1..=LOAD_DB_FREE_PEOPLE {
            let row = read_i32(G_STAFF_COUNT) - i - spare;
            let sheet = read_i32(G_NON_PLAYER_COUNT) - i - spare;
            load_db_blank_person(row, [-1, -1, 0], -1, sheet, 6);
            load_db_blank_non_player(sheet);
        }
    }
    for i in 1..=spare {
        let names = [read_i32(LOAD_DB_FIRST_NAME_COUNT) - i, read_i32(LOAD_DB_SECOND_NAME_COUNT) - i, read_i32(G_COMMON_NAME_COUNT) - i];
        load_db_blank_person(read_i32(G_STAFF_COUNT) - i, names, read_i32(LOAD_DB_PREFERENCES_COUNT) - i, read_i32(G_NON_PLAYER_COUNT) - i, 0);
        for (table, row) in [(G_FIRST_NAME_TABLE, names[0]), (G_SECOND_NAME_TABLE, names[1]), (G_COMMON_NAME_TABLE, names[2])] {
            let n = read_usize(table) + row as usize * 0x3c;
            write_u8(n, 0);
            write_i32(n + names::ID, row);
            write_i32(n + names::NATION, -1);
            write_u8(n + names::WEIGHT, 1);
        }
        load_db_blank_non_player(read_i32(G_NON_PLAYER_COUNT) - i);
        if read_usize(G_PREFERENCES_TABLE) != 0 {
            let row = read_i32(LOAD_DB_PREFERENCES_COUNT) - i;
            let p = read_usize(G_PREFERENCES_TABLE) + row as usize * 0x34;
            write_i32(p, row);
            for o in (preferences::STAFF_FAVOURITE_CLUBS1..0x34).step_by(4) {
                write_i32(p + o, -1);
            }
        }
    }
}

/// The second pass over index.dat: each entry's file read into its table by the Db_files.cpp reader of its table id.
/// False when a file is missing or comes short.
pub(crate) unsafe fn load_db_read_tables(text: &[u8], step: &mut i32, source: usize, zip: bool) -> bool {
    for k in 0..LOAD_DB_INDEX_SLOTS {
        load_db_progress(text, *step);
        *step += 1;
        let e = LOAD_DB_INDEX + k * LOAD_DB_ENTRY_SIZE;
        let k_is_staff = read_i32(e + LOAD_DB_ENTRY_TABLE_ID) == 6 && read_usize(LOAD_DB_STAFF_V1_TABLE) == 0 && read_usize(G_STAFF_TABLE) != 0;
        let read = |table: usize, reader: LoadDbReader| load_db_read_table(source, zip, e, table, reader);
        let ok = match read_i32(e + LOAD_DB_ENTRY_TABLE_ID) {
            0 => read(G_CLUB_TABLE, db_files_read_clubs),
            1 => read(G_NAT_CLUB_TABLE, db_files_read_clubs),
            2 => read(G_COLOUR_TABLE, db_files_read_colours),
            3 => read(G_CONTINENT_TABLE, db_files_read_continents),
            4 => read(G_NATION_TABLE, db_files_read_nations),
            5 => read(G_STADIUM_TABLE, db_files_read_stadiums),
            6 if read_usize(LOAD_DB_STAFF_V1_TABLE) != 0 => read(LOAD_DB_STAFF_V1_TABLE, db_files_read_staff_v1),
            6 => read(G_STAFF_TABLE, db_files_read_staff),
            7 => read(G_OFFICIAL_TABLE, db_files_read_officials),
            9 => read(G_NON_PLAYER_TABLE, db_files_read_players),
            10 => read(G_PLAYER_DATA_TABLE, db_files_read_non_players),
            0xb => read(G_STAFF_COMP_TABLE, db_files_read_staff_comps),
            0xc => read(G_CLUB_COMP_TABLE, db_files_read_comps),
            0xd => read(G_FIRST_NAME_TABLE, db_files_read_names),
            0xe => read(G_SECOND_NAME_TABLE, db_files_read_names),
            0xf => read(G_COMMON_NAME_TABLE, db_files_read_names),
            0x10 => load_db_read_nation_comps(source, zip, e),
            0x11 => load_db_read_optional(source, zip, e, G_STAFF_HISTORY_TABLE, G_STAFF_HISTORY_COUNT, db_files_read_staff_history),
            0x12 => load_db_read_optional(source, zip, e, G_STAFF_COMP_HISTORY_TABLE, G_STAFF_COMP_HISTORY_COUNT, db_files_read_staff_comp_history),
            0x13 => read(G_CLUB_COMP_HISTORY_TABLE, db_files_read_comp_history),
            0x14 => read(G_NATION_COMP_HISTORY_TABLE, db_files_read_comp_history),
            0x15 => read(G_CITY_TABLE, db_files_read_cities),
            0x16 => read(G_PREFERENCES_TABLE, db_files_read_staff_extra),
            _ => true,
        };
        if !ok {
            return false;
        }
    }
    true
}

/// A version 1 staff.dat becomes the 110-byte people table: the fields copied from each 157-byte record (the player
/// sheet from +0x91, the non-player sheet from +0x99, the preferences moved out into a new preferences table of
/// 52-byte rows, one per person plus the spare rows, whose 12 links come from +0x61..+0x90), then the version 1
/// table freed. Without the people table, or with preferences already loaded, the game stops (0xf9b, 0xfa2).
/// Defect of the original: the converted people never get `staff::SQUAD_SELECTED_FOR` (heap leftovers stay there).
pub(crate) unsafe fn load_db_convert_staff_v1() {
    if read_usize(G_STAFF_TABLE) == 0 {
        database_fatal_error(0xf9b);
    }
    if read_usize(G_PREFERENCES_TABLE) != 0 {
        database_fatal_error(0xfa2);
    }
    let n = read_i32(LOAD_DB_STAFF_V1_COUNT);
    write_i32(LOAD_DB_PREFERENCES_COUNT, n.wrapping_add(read_i32(LOAD_DB_RESERVE_MANAGER_ROWS)));
    load_db_malloc(G_PREFERENCES_TABLE, read_i32(LOAD_DB_PREFERENCES_COUNT).wrapping_mul(0x34), 0xfaa);
    let copy = |to: usize, from: usize, bytes: usize| core::ptr::copy_nonoverlapping(from as *const u8, to as *mut u8, bytes);
    for k in 0..n.max(0) as usize {
        let p = Staff(read_usize(G_STAFF_TABLE) + k * staff::SIZE);
        let v = read_usize(LOAD_DB_STAFF_V1_TABLE) + k * LOAD_DB_STAFF_V1_SIZE;
        copy(p.addr(), v, 0x10); // id and the three names
        copy(p.addr() + staff::DATE_OF_BIRTH, v + staff::DATE_OF_BIRTH, 8);
        copy(p.addr() + staff::YEAR_OF_BIRTH, v + staff::YEAR_OF_BIRTH, 0xc); // year of birth, nations, international caps
        copy(p.addr() + staff::CLUB_JOB, v + staff::CLUB_JOB, 5);
        copy(p.addr() + staff::DATE_JOINED_CLUB, v + staff::DATE_JOINED_CLUB, 8);
        copy(p.addr() + staff::DATE_EXPIRES_CLUB, v + staff::DATE_EXPIRES_CLUB, 8);
        copy(p.addr() + staff::NATIONAL_JOB, v + staff::NATIONAL_JOB, 5);
        copy(p.addr() + staff::DATE_JOINED_NATION, v + staff::DATE_JOINED_NATION, 8);
        copy(p.addr() + staff::DATE_EXPIRES_NATION, v + staff::DATE_EXPIRES_NATION, 8); // the date the nation job ends
        copy(p.addr() + staff::WAGE, v + staff::WAGE, 0x12); // wage, value and the ten personality bytes
        write_i32(p.addr() + staff::PLAYER, read_i32(v + staff_v1::PLAYER));
        p.set_staff_preferences((k as i32) as usize);
        write_i32(p.addr() + staff::NON_PLAYER, read_i32(v + staff_v1::NON_PLAYER));
        write_u8(p.addr() + staff::CLASSIFICATION + 1, read_u8(v + staff::CLASSIFICATION + 1));
        let q = read_usize(G_PREFERENCES_TABLE) + k * 0x34;
        write_i32(q, k as i32);
        copy(q + preferences::STAFF_FAVOURITE_CLUBS1, v + staff_v1::PREFERENCES, 0x30);
    }
    for i in 1..=read_i32(LOAD_DB_RESERVE_MANAGER_ROWS) {
        let row = read_i32(LOAD_DB_PREFERENCES_COUNT) - i;
        let q = read_usize(G_PREFERENCES_TABLE) + row as usize * 0x34;
        write_i32(q, row);
        for o in (preferences::STAFF_FAVOURITE_CLUBS1..0x34).step_by(4) {
            write_i32(q + o, -1);
        }
    }
    let v = read_usize(LOAD_DB_STAFF_V1_TABLE);
    if v != 0 {
        exe::crt_free(v);
        write_usize(LOAD_DB_STAFF_V1_TABLE, 0);
        write_i32(LOAD_DB_STAFF_V1_COUNT, 0);
    }
}

/// The checks of one person after the load (all but the last 16 rows and the free rows, classification 6).
pub(crate) unsafe fn load_db_fix_person(p: usize, from_save: bool) {
    let p = Staff(p);
    let club = p.club_job().addr();
    if club != 0 && read_usize(club + club::NATION) == 0 {
        covered!("r7_02_1 person of an extinct club");
        let sprintf: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_CRT_SPRINTF);
        let mut name = [0u8; 200];
        exe::database_format_staff_name(p, name.as_mut_ptr() as usize, 200, 1);
        let nation = p.nation().addr();
        let nationality = if nation == 0 { LOAD_DB_EMPTY_TEXT } else { nation + nation::NATIONALITY };
        sprintf(LOAD_DB_LOG_LINE, LOAD_DB_LOG_EXTINCT_CLUB, name.as_ptr(), nationality, club + club::NAME);
        exe::database_remove_staff_from_club(club, p, 0usize, 1, 0);
        write_usize(p.addr() + staff::CLUB_JOB, 0);
    }
    let club = p.club_job().addr();
    if p.playing_squad() & 2 != 0 && club != 0 && exe::database_club_has_reserve_squad(club) == 0 {
        p.set_playing_squad(p.playing_squad() & 0xfd | 1);
    }
    if p.int_goals() != 0 && p.int_apps() == 0 {
        p.set_int_goals(0);
    }
    if p.club_job().addr() == 0 && p.national_job().addr() == 0 && p.non_player().addr() != 0 {
        let mut limit = [0u16; 4];
        exe::date_date_549f70(&mut limit, 1, 0, 0x7ce, u32::MAX);
        let joined_year = p.date_joined_club_year();
        if limit[1] > joined_year || (limit[1] == joined_year && limit[0] as i16 > (p.date_joined_club() as i16)) {
            covered!("r7_02_1 joined before 1998");
            let mut date = [0u16; 4];
            exe::date_date_549f70(&mut date, 1, 8, 0x7cd, u32::MAX);
            core::ptr::copy_nonoverlapping(date.as_ptr() as *const u8, (p.addr() + staff::DATE_JOINED_CLUB) as *mut u8, 8);
        }
    }
    if p.job_for_club() == 7 {
        p.set_job_for_club(6);
    }
    if p.job_for_nation() == 7 {
        p.set_job_for_nation(6);
    }
    if p.job_for_nation() == 5 && p.non_player().addr() == 0 {
        let team = p.national_job().addr();
        if team != 0 {
            write_usize(team + club::MANAGER, 0);
        }
        p.set_job_for_nation(0);
        write_usize(p.addr() + staff::NATIONAL_JOB, 0);
    }
    if p.national_job().addr() != 0 && p.job_for_nation() == 0 {
        write_usize(p.addr() + staff::NATIONAL_JOB, 0);
    }
    if p.nation().addr() == 0 {
        covered!("r7_02_1 person without nation");
        let club = p.club_job().addr();
        let team = p.national_job().addr();
        let nation = if club != 0 {
            read_usize(club + club::NATION)
        } else if team != 0 {
            read_usize(team + club::NATION)
        } else {
            read_usize(G_NATION_TABLE) + exe::utils_random(read_i32(G_NATION_COUNT)) as usize * nation::SIZE
        };
        write_usize(p.addr() + staff::NATION, nation);
        let sprintf: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_CRT_SPRINTF);
        let mut name = [0u8; 500];
        exe::database_format_staff_name(p, name.as_mut_ptr() as usize, 500, 1);
        sprintf(LOAD_DB_LOG_LINE, LOAD_DB_LOG_NO_NATION, name.as_ptr(), read_i32(p.addr()));
    }
    load_db_check_job(p.addr(), staff::JOB_FOR_CLUB);
    for o in [staff::FIRST_NAME, staff::SECOND_NAME, staff::COMMON_NAME] {
        if read_usize(p.addr() + o) == 0 {
            write_usize(p.addr() + o, load_db_empty_name());
        }
    }
    load_db_check_job(p.addr(), staff::JOB_FOR_NATION);
    let team = p.national_job().addr();
    if !from_save && p.non_player().addr() != 0 && team != 0 && p.job_for_nation() != 5 {
        covered!("r7_02_1 national job left");
        exe::database_remove_staff_from_club(team, p, 0usize, 1, 0);
        p.set_job_for_nation(0);
        write_usize(p.addr() + staff::NATIONAL_JOB, 0);
    }
    let job = p.job_for_nation() as i8;
    if job > 0 && (job <= 0xd || job == 0xf) {
        if p.nation().addr() == 0 {
            write_usize(p.addr() + staff::NATIONAL_JOB, 0);
            p.set_job_for_nation(0);
            load_db_warn(p.addr(), LOAD_DB_LOG_NEW_NO_NATION);
        } else if p.national_job().addr() == 0 {
            write_usize(p.addr() + staff::NATIONAL_JOB, 0);
            p.set_job_for_nation(0);
        }
    }
}

/// With no index extension: each national team (the last clubs, one per nation) gets half the reputation of its
/// nation's national team club (rounded toward zero), and a club whose division is named "Reserve" loses it.
pub(crate) unsafe fn load_db_fix_clubs() {
    let mut k = read_i32(G_CLUB_COUNT) - read_i32(G_NATION_COUNT);
    while k < read_i32(G_CLUB_COUNT) {
        let c = read_usize(G_CLUB_TABLE) + k as usize * club::SIZE;
        let team = Club(exe::database_get_national_team(read_usize(c + club::NATION)));
        write_i16(c + club::REPUTATION, (team.reputation() as i32 / 2) as i16);
        k += 1;
    }
    let mut k = 0;
    while k < read_i32(G_CLUB_COUNT) {
        let c = read_usize(G_CLUB_TABLE) + k as usize * club::SIZE;
        let division = read_usize(c + club::DIVISION);
        if division != 0 && load_db_same_text(division + competition::NAME, LOAD_DB_RESERVE_TEXT) {
            covered!("r7_02_1 reserve division cleared");
            write_usize(c + club::DIVISION, 0);
        }
        k += 1;
    }
}

pub(crate) unsafe fn load_db_photo() -> LoadDbPhoto {
    let bytes = |a: usize, n: usize| if a == 0 || n == 0 { Vec::new() } else { core::slice::from_raw_parts(a as *const u8, n).to_vec() };
    let mut parts = Vec::new();
    let mut ranges = Vec::new();
    for &(t, c, size) in LOAD_DB_PHOTO_TABLES.iter() {
        let base = read_usize(t);
        let len = if base == 0 { 0 } else { read_i32(c).max(0) as usize * size };
        ranges.push((base, len));
        parts.push((t, bytes(base, len)));
    }
    let index = read_usize(G_CLUB_ENGLISH_NAME_INDEX_TABLE);
    let len = LOAD_DB_LAST_NAME_INDEX.load(Relaxed) * 4;
    ranges.push((index, if index == 0 { 0 } else { len }));
    parts.push((G_CLUB_ENGLISH_NAME_INDEX_TABLE, bytes(index, len)));
    let mut globals = bytes(G_DATABASE_SHARED_ALLOC_MODE, 0xcc);
    let names_at = G_ENGLISH_NAME_TABLES - G_DATABASE_SHARED_ALLOC_MODE;
    globals[names_at..names_at + 4].copy_from_slice(&((read_usize(G_ENGLISH_NAME_TABLES) != 0) as u32).to_le_bytes());
    parts.push((G_DATABASE_SHARED_ALLOC_MODE, globals));
    parts.push((LOAD_DB_INDEX, bytes(LOAD_DB_INDEX, LOAD_DB_INDEX_SLOTS * LOAD_DB_ENTRY_SIZE)));
    parts.push((G_DATABASE_NAMES_LANGUAGE, bytes(G_DATABASE_NAMES_LANGUAGE, 4)));
    parts.push((G_EMPTY_COMMON_NAME_INDEX, bytes(G_EMPTY_COMMON_NAME_INDEX, 4)));
    parts.push((LOAD_DB_LOG_LINE, bytes(LOAD_DB_LOG_LINE, 0x80)));
    let mut photo = LoadDbPhoto { parts, ranges };
    let keep = |photo: &mut LoadDbPhoto, table: usize, size: usize, first: usize, rows: usize, set: &[(usize, usize)]| {
        let mut mask = vec![false; size];
        for &(o, n) in set {
            mask[o..o + n].iter_mut().for_each(|m| *m = true);
        }
        if let Some((_, v)) = photo.parts.iter_mut().find(|(t, _)| *t == table) {
            for r in first..(first + rows).min(v.len() / size) {
                let row = &mut v[r * size..(r + 1) * size];
                row.iter_mut().zip(mask.iter()).filter(|(_, m)| !**m).for_each(|(b, _)| *b = 0);
            }
        }
    };
    if read_u32(G_DATABASE_SHARED_ALLOC_MODE) != 0 {
        let comps = read_i32(G_CLUB_COMP_COUNT).max(0) as usize;
        let reserve = (LOAD_DB_RESERVE_COMPS as usize).min(comps);
        keep(&mut photo, G_CLUB_COMP_TABLE, 0x6b, comps - reserve, reserve, &LOAD_DB_RESERVE_COMP_SET);
        let spare = LOAD_DB_LAST_SPARE.load(Relaxed);
        for (table, count) in [(G_FIRST_NAME_TABLE, LOAD_DB_FIRST_NAME_COUNT), (G_SECOND_NAME_TABLE, LOAD_DB_SECOND_NAME_COUNT), (G_COMMON_NAME_TABLE, G_COMMON_NAME_COUNT)] {
            let n = read_i32(count).max(0) as usize;
            keep(&mut photo, table, 0x3c, n - spare.min(n), spare.min(n), &LOAD_DB_SPARE_NAME_SET);
        }
    }
    let converted = LOAD_DB_LAST_V1_ROWS.load(Relaxed);
    let all_but_squad: [(usize, usize); 1] = [(0, staff::SQUAD_SELECTED_FOR)];
    keep(&mut photo, G_STAFF_TABLE, staff::SIZE, 0, converted, &all_but_squad);
    photo
}

/// The first difference between the two photos that is not the same pointer (the same table and offset) in both.
pub(crate) fn load_db_first_difference(a: &LoadDbPhoto, b: &LoadDbPhoto) -> Option<String> {
    let word = |v: &[u8], s: usize| u32::from_le_bytes([v[s], v[s + 1], v[s + 2], v[s + 3]]);
    for ((label, x), (_, y)) in a.parts.iter().zip(b.parts.iter()) {
        if x.len() != y.len() {
            return Some(format!("{:#x}: {} x {} bytes", label, x.len(), y.len()));
        }
        let mut i = 0;
        while i < x.len() {
            if x[i] == y[i] {
                i += 1;
                continue;
            }
            let same_pointer = (i.saturating_sub(3)..=i).filter(|&s| s + 4 <= x.len()).find(|&s| {
                matches!((load_db_locate(word(x, s), &a.ranges), load_db_locate(word(y, s), &b.ranges)), (Some(m), Some(n)) if m == n)
            });
            match same_pointer {
                Some(s) => i = s + 4,
                None => return Some(format!("{:#x}+{:#x}: original={:02x} rust={:02x}", label, i, x[i], y[i])),
            }
        }
    }
    None
}

/// `malloc` into a table global; a null block stops the game with the Database.cpp box at `line`.
pub(crate) unsafe fn load_db_malloc(table: usize, bytes: i32, line: u32) -> usize {
    let p = exe::crt_malloc(bytes as u32);
    write_usize(table, p);
    if p == 0 {
        database_fatal_error(line);
    }
    p
}

/// A block of the linked layout: GlobalAlloc in the linked mode, malloc otherwise.
pub(crate) unsafe fn load_db_block(bytes: i32) -> usize {
    if read_u32(G_DATABASE_SHARED_ALLOC_MODE) != 0 { load_db_global_alloc(bytes) } else { exe::crt_malloc(bytes as u32) }
}

/// Adds `n` to a count global.
pub(crate) unsafe fn load_db_add(count: usize, n: i32) {
    write_i32(count, read_i32(count).wrapping_add(n));
}

/// A free person row of the linked layout: the id, no job, the default dates, born 1971 (0x7b3), the classification
/// (6 for the free rows, which the post-load checks skip) and the non-player sheet `non_player` (an id); `names`
/// (first, second, common) and `preferences` are ids or −1.
pub(crate) unsafe fn load_db_blank_person(row: i32, names: [i32; 3], preferences: i32, non_player: i32, classification: u8) {
    let p = Staff(read_usize(G_STAFF_TABLE) + row as usize * staff::SIZE);
    write_i32(p.addr(), row);
    p.set_first_name((names[0]) as usize);
    p.set_second_name((names[1]) as usize);
    p.set_common_name((names[2]) as usize);
    exe::date_date_54a110(p.addr() + staff::DATE_OF_BIRTH);
    p.set_year_of_birth(0x7b3); // r7_02_1: born 1971
    write_i32(p.addr() + staff::NATION, -1);
    write_i32(p.addr() + staff::SECOND_NATION, -1);
    p.set_int_apps(0);
    p.set_int_goals(0);
    write_i32(p.addr() + staff::NATIONAL_JOB, -1);
    p.set_job_for_nation(0);
    exe::date_date_54a110(p.addr() + staff::DATE_JOINED_NATION);
    exe::date_date_54a110(p.addr() + staff::DATE_EXPIRES_NATION); // the date the nation job ends
    write_i32(p.addr() + staff::CLUB_JOB, -1);
    p.set_job_for_club(0);
    exe::date_date_54a110(p.addr() + staff::DATE_JOINED_CLUB);
    exe::date_date_54a110(p.addr() + staff::DATE_EXPIRES_CLUB);
    p.set_wage((0) as usize);
    p.set_value((0) as usize);
    for o in staff::ADAPTABILITY..=staff::PLAYING_SQUAD {
        write_u8(p.addr() + o, 0);
    }
    p.set_classification(classification);
    write_u8(p.addr() + staff::CLASSIFICATION + 1, 0);
    write_i32(p.addr() + staff::PLAYER, -1);
    p.set_staff_preferences((preferences) as usize);
    write_i32(p.addr() + staff::NON_PLAYER, non_player);
    p.set_squad_selected_for(0);
}

/// A blank non-player sheet: the id, zero abilities and reputations, zero attributes, no tactics (−1) and 0 at the end.
pub(crate) unsafe fn load_db_blank_non_player(row: i32) {
    let p = read_usize(G_NON_PLAYER_TABLE) + row as usize * 0x44;
    write_i32(p, row);
    for o in (non_player::CURRENT_ABILITY..=non_player::WORLD_REPUTATION).step_by(2) {
        write_u16(p + o, 0);
    }
    for o in non_player::ATTACKING..=non_player::YOUNGSTERS {
        write_u8(p + o, 0);
    }
    for o in (non_player::GOALKEEPER..non_player::FORMATION).step_by(4) {
        write_i32(p + o, -1);
    }
    write_u8(p + non_player::FORMATION, 0);
}

/// One table file: opened by its entry's name, positioned at the entry's start and read by `reader` into the table in
/// `table` (nothing when the table is null). False when the file is missing or the reader comes short (the file is
/// closed): the load then returns 0.
pub(crate) unsafe fn load_db_read_table(source: usize, zip: bool, entry: usize, table: usize, reader: LoadDbReader) -> bool {
    let records = read_usize(table);
    if records == 0 {
        return true;
    }
    let f = LoadDbFile::open(source, entry, zip);
    if f.handle == 0 {
        return false;
    }
    f.seek(read_i32(entry + LOAD_DB_ENTRY_START));
    if reader(f.handle, zip as i32, records, entry) == 0 {
        f.close();
        return false;
    }
    f.close();
    true
}

/// The nation competitions and, with reserve competition rows in index.dat, as many more rows of the same file into
/// the reserve rows (through a local entry with the name, that count and the version; the original leaves its table id
/// and start unset, the reader does not read them).
pub(crate) unsafe fn load_db_read_nation_comps(source: usize, zip: bool, entry: usize) -> bool {
    let table = read_usize(LOAD_DB_NATION_COMP_TABLE);
    if table == 0 {
        return true;
    }
    let f = LoadDbFile::open(source, entry, zip);
    if f.handle == 0 {
        return false;
    }
    f.seek(read_i32(entry + LOAD_DB_ENTRY_START));
    if db_files_read_comps(f.handle, zip as i32, table, entry) == 0 {
        f.close();
        return false;
    }
    let reserve = read_i32(LOAD_DB_RESERVE_COMP_ROWS);
    if reserve > 0 {
        covered!("r7_02_1 reserve competitions from the file");
        let mut local = [0u8; LOAD_DB_ENTRY_SIZE];
        copy_text(local.as_mut_ptr(), entry as *const u8);
        write_i32(local.as_mut_ptr() as usize + db_index_entry::RECORD_COUNT, reserve);
        write_i32(local.as_mut_ptr() as usize + db_index_entry::VERSION, read_i32(entry + db_index_entry::VERSION));
        let rows = read_usize(G_CLUB_COMP_TABLE) + (read_i32(G_CLUB_COMP_COUNT) - LOAD_DB_RESERVE_COMPS) as usize * 0x6b;
        if db_files_read_comps(f.handle, zip as i32, rows, local.as_ptr() as usize) == 0 {
            f.close();
            return false;
        }
    }
    f.close();
    true
}

/// The people history and the staff competition history are optional: a missing file closes a null stream (a defect
/// of the original, copied) and frees the table, which stays empty.
pub(crate) unsafe fn load_db_read_optional(source: usize, zip: bool, entry: usize, table: usize, count: usize, reader: LoadDbReader) -> bool {
    if read_usize(table) == 0 {
        return true;
    }
    let f = LoadDbFile::open(source, entry, zip);
    if f.handle != 0 {
        f.seek(read_i32(entry + LOAD_DB_ENTRY_START));
        let ok = reader(f.handle, zip as i32, read_usize(table), entry) != 0;
        f.close();
        return ok;
    }
    covered!("r7_02_1 optional table missing");
    f.close();
    let p = read_usize(table);
    if p != 0 {
        if read_u32(G_DATABASE_SHARED_ALLOC_MODE) != 0 { load_db_global_free(p) } else { exe::crt_free(p) }
    }
    write_usize(table, 0);
    write_i32(count, 0);
    true
}

/// The default name of a person without one: the first empty common name (its row kept in
/// `G_EMPTY_COMMON_NAME_INDEX`), or a random common name when none is empty (drawn again each time).
pub(crate) unsafe fn load_db_empty_name() -> usize {
    let mut row = read_i32(G_EMPTY_COMMON_NAME_INDEX);
    if row == -1 {
        let n = read_i32(G_COMMON_NAME_COUNT);
        let table = read_usize(G_COMMON_NAME_TABLE);
        match (0..n.max(0)).find(|&k| read_u8(table + k as usize * 0x3c) == 0) {
            Some(k) => {
                write_i32(G_EMPTY_COMMON_NAME_INDEX, k);
                row = k;
            }
            None => {
                covered!("r7_02_1 random empty name");
                row = exe::utils_random(n);
            }
        }
    }
    read_usize(G_COMMON_NAME_TABLE).wrapping_add((row as isize * 0x3c) as usize)
}

/// Writes one warning into the load's text buffer, with the person's name.
pub(crate) unsafe fn load_db_warn(p: usize, format: usize) {
    let sprintf: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_CRT_SPRINTF);
    let mut name = [0u8; 500];
    exe::database_format_staff_name(p, name.as_mut_ptr() as usize, 500, 1);
    sprintf(LOAD_DB_LOG_LINE, format, name.as_ptr());
}

/// The check of a job byte (`job`: the club job or the nation job) against the sheets: a non-playing job (1..10)
/// without a non-player sheet and a player (11) without a player sheet lose the job (the player also leaves his club's
/// squad); a player-manager (12, 13, 15) without the non-player sheet becomes a player, and without the player sheet
/// loses the job. Each case writes its warning.
pub(crate) unsafe fn load_db_check_job(p: usize, job: usize) {
    let p = Staff(p);
    let in_the_sheet = |o: usize| read_usize(p.addr() + o) == 0;
    match read_i8(p.addr() + job) {
        1..=10 => {
            if in_the_sheet(staff::NON_PLAYER) {
                load_db_warn(p.addr(), LOAD_DB_LOG_NO_NON_PLAYER);
                write_u8(p.addr() + job, 0);
            }
        }
        11 => {
            if in_the_sheet(staff::PLAYER) {
                load_db_warn(p.addr(), LOAD_DB_LOG_NO_PLAYER);
                write_u8(p.addr() + job, 0);
                let club = p.club_job();
                if !club.is_null() {
                    for k in 0..50 {
                        if club.squad(k) == p.addr() {
                            club.set_squad(k, 0);
                        }
                    }
                }
            }
        }
        12 | 13 | 15 => {
            if in_the_sheet(staff::NON_PLAYER) {
                load_db_warn(p.addr(), LOAD_DB_LOG_DUO_NO_NON_PLAYER);
                write_u8(p.addr() + job, 11);
            }
            if in_the_sheet(staff::PLAYER) {
                load_db_warn(p.addr(), LOAD_DB_LOG_DUO_NO_PLAYER);
                write_u8(p.addr() + job, 0);
            }
        }
        _ => {}
    }
}

/// `strcmp(a, b) == 0`.
pub(crate) unsafe fn load_db_same_text(a: usize, b: usize) -> bool {
    let mut k = 0;
    loop {
        let (x, y) = (read_u8(a + k), read_u8(b + k));
        if x != y {
            return false;
        }
        if x == 0 {
            return true;
        }
        k += 1;
    }
}

/// The table and offset a pointer falls in (the end of a table counts), by the photo's ranges.
pub(crate) fn load_db_locate(p: u32, ranges: &[(usize, usize)]) -> Option<(usize, usize)> {
    let p = p as usize;
    ranges.iter().enumerate().find(|(_, &(b, n))| b != 0 && p >= b && p <= b + n).map(|(k, &(b, _))| (k, p - b))
}

/// `GlobalAlloc(0, bytes)` through the exe's import (the linked database blocks).
pub(crate) unsafe fn load_db_global_alloc(bytes: i32) -> usize {
    let f: unsafe extern "system" fn(u32, u32) -> usize = core::mem::transmute(read_usize(LOAD_DB_IAT_GLOBAL_ALLOC));
    f(0, bytes as u32)
}

/// `GlobalFree(p)` through the exe's import.
pub(crate) unsafe fn load_db_global_free(p: usize) {
    let f: unsafe extern "system" fn(usize) -> usize = core::mem::transmute(read_usize(LOAD_DB_IAT_GLOBAL_FREE));
    f(p);
}

/// `g_index_dat_entries`: the 22 index.dat entries (67 bytes: the file name, the table id +0x33, the count
/// `db_index_entry::RECORD_COUNT`, where the table starts +0x3b, the version `db_index_entry::VERSION`).
pub(crate) const LOAD_DB_INDEX: usize = 0xae1a80;

/// Number of index.dat entries.
pub(crate) const LOAD_DB_INDEX_SLOTS: usize = 22;

/// Size of an index.dat entry.
pub(crate) const LOAD_DB_ENTRY_SIZE: usize = 0x43;

/// index.dat entry: the table id (4 bytes).
pub(crate) const LOAD_DB_ENTRY_TABLE_ID: usize = 0x33;

/// index.dat entry: where the table starts in its file (4 bytes).
pub(crate) const LOAD_DB_ENTRY_START: usize = 0x3b;

/// `g_reserve_comp_row_count`: the reserve competition rows at the end of the club competition table.
pub(crate) const LOAD_DB_RESERVE_COMP_ROWS: usize = 0xae2344;

/// `g_reserve_manager_row_count`: the spare manager rows (index.dat header; 0x10 after a linked load).
pub(crate) const LOAD_DB_RESERVE_MANAGER_ROWS: usize = 0xae2348;

/// The people of a version 1 staff.dat (157 bytes each) before they are turned into 110-byte records: count and table.
pub(crate) const LOAD_DB_STAFF_V1_COUNT: usize = 0xae2400;

pub(crate) const LOAD_DB_STAFF_V1_TABLE: usize = 0xae2404;

/// Size of a version 1 person record.
pub(crate) const LOAD_DB_STAFF_V1_SIZE: usize = 0x9d;

/// The text buffer the load writes its warnings into (`sprintf`, never shown).
pub(crate) const LOAD_DB_LOG_LINE: usize = 0xde1f64;

/// The exe's imports of GlobalAlloc and GlobalFree (the DLL's allocator replaces them, see allocator.rs).
pub(crate) const LOAD_DB_IAT_GLOBAL_ALLOC: usize = 0x9670f0;

pub(crate) const LOAD_DB_IAT_GLOBAL_FREE: usize = 0x9670f4;

/// The call to `set_key_ids` at the end of the load: its displacement and the address after it (cm0102-1080.exe calls
/// its own entry 0x603834; the copy follows whatever the running exe calls).
pub(crate) const LOAD_DB_SET_KEYS_CALL: usize = 0x52d8fb;

pub(crate) const LOAD_DB_SET_KEYS_NEXT: usize = 0x52d8ff;

/// Texts: "Loading database", "index.dat", "*.lng", "CM3_TEMP", "", "duff.out", "Reserve".
pub(crate) const LOAD_DB_PROGRESS_TEXT: usize = 0x9b5c54;

pub(crate) const LOAD_DB_INDEX_DAT: usize = 0x9b5c48;

pub(crate) const LOAD_DB_LNG_PATTERN: usize = 0x9b5b38;

pub(crate) const LOAD_DB_TEMP_KEY: usize = 0x987da0;

pub(crate) const LOAD_DB_EMPTY_TEXT: usize = 0xad9c64;

pub(crate) const LOAD_DB_DUFF_OUT: usize = 0x9b5c3c;

pub(crate) const LOAD_DB_RESERVE_TEXT: usize = 0x9b5b40;

/// The warnings: "Staff %s (%s) belongs to extinct club (%s)", "'%s (%ld)' has no nation set", "No NON_PLAYER Data for
/// %s", "No PLAYER Data for %s", "(DUO) No NON_PLAYER Data for %s", "(DUO) No PLAYER Data for %s", "(NEW) No staff
/// nation set (despite national job) for %s".
pub(crate) const LOAD_DB_LOG_EXTINCT_CLUB: usize = 0x9b5c10;

pub(crate) const LOAD_DB_LOG_NO_NATION: usize = 0x9b5bf0;

pub(crate) const LOAD_DB_LOG_NO_NON_PLAYER: usize = 0x9b5bd4;

pub(crate) const LOAD_DB_LOG_NO_PLAYER: usize = 0x9b5bbc;

pub(crate) const LOAD_DB_LOG_DUO_NO_NON_PLAYER: usize = 0x9b5b9c;

pub(crate) const LOAD_DB_LOG_DUO_NO_PLAYER: usize = 0x9b5b80;

pub(crate) const LOAD_DB_LOG_NEW_NO_NATION: usize = 0x9b5b48;

/// The progress steps: 0, 1 after index.dat, one per entry in each of the two passes, and the last (46).
pub(crate) const LOAD_DB_STEPS: u32 = 0x2e;

/// The rows a linked load adds: the reserve competitions, the free people and non-player sheets (when index.dat has
/// no extension) and the slack of the people and player tables.
pub(crate) const LOAD_DB_RESERVE_COMPS: i32 = 0x7f;

pub(crate) const LOAD_DB_FREE_PEOPLE: i32 = 0x59d8;

pub(crate) const LOAD_DB_STAFF_SLACK: i32 = 0x52d;

/// The spare rows of the last load (the comparer masks the bytes the original never sets in them), the people of the
/// version 1 staff.dat and the entries of the clubs' English name index.
pub(crate) static LOAD_DB_LAST_SPARE: AtomicUsize = AtomicUsize::new(0);

pub(crate) static LOAD_DB_LAST_V1_ROWS: AtomicUsize = AtomicUsize::new(0);

pub(crate) static LOAD_DB_LAST_NAME_INDEX: AtomicUsize = AtomicUsize::new(0);

/// A table reader of Db_files.cpp: (stream, use_zip, records, index entry) → 0 on a short read.
pub(crate) type LoadDbReader = unsafe extern "C" fn(usize, i32, usize, usize) -> i32;

/// A database file: a C stream of the Data folder (fread) or an item of the saved game's container (zread).
#[derive(Clone, Copy)]
pub(crate) struct LoadDbFile {
    pub(crate) handle: usize,
    pub(crate) zip: bool,
}

impl LoadDbFile {
    /// Opens `name` in the folder (`db_files_open_for_read`) or in the container (`zopen`(source, name, 0, 0x15, 4)).
    pub(crate) unsafe fn open(source: usize, name: usize, zip: bool) -> LoadDbFile {
        let handle = if zip { exe::zopen(source, name, 0, 0x15, 4) } else { db_files_open_for_read(source, name) };
        LoadDbFile { handle, zip }
    }
    pub(crate) unsafe fn read(self, to: usize, size: u32, count: u32) -> u32 {
        if self.zip {
            exe::zread(to, size, count, self.handle)
        } else {
            exe::crt_fread(to, size, count, self.handle)
        }
    }
    pub(crate) unsafe fn seek(self, offset: i32) {
        if self.zip {
            buscar_no_conteiner(self.handle, offset, 0);
        } else {
            exe::crt_fseek(self.handle, offset, 0);
        }
    }
    pub(crate) unsafe fn close(self) {
        if self.zip {
            let mut handle = self.handle;
            exe::zclose(&mut handle);
        } else {
            exe::crt_fclose(self.handle);
        }
    }
}

/// The byte sizes of the linked layout, summed per block while the counts are set.
#[derive(Default)]
pub(crate) struct LoadDbBlocks {
    pub(crate) shared: i32,
    pub(crate) clubs: i32,
    pub(crate) staff: i32,
    pub(crate) non_players: i32,
    pub(crate) player_data: i32,
    pub(crate) staff_history: i32,
    pub(crate) staff_comp_history: i32,
    pub(crate) comp_history: i32,
}

/// The tables of the loaded database: (global table pointer, global count, record size). The national teams, the
/// nation competitions and their history (inside other tables in the linked layout) are listed on their own too.
pub(crate) const LOAD_DB_PHOTO_TABLES: [(usize, usize, usize); 22] = [
    (G_CONTINENT_TABLE, G_CONTINENT_COUNT, 0xc6), (G_NATION_TABLE, G_NATION_COUNT, nation::SIZE),
    (G_CITY_TABLE, G_CITY_COUNT, 0x38), (G_STADIUM_TABLE, G_STADIUM_COUNT, 0x4e), (G_CLUB_TABLE, G_CLUB_COUNT, club::SIZE),
    (G_NAT_CLUB_TABLE, LOAD_DB_NAT_CLUB_COUNT, club::SIZE), (G_STAFF_TABLE, G_STAFF_COUNT, staff::SIZE),
    (G_NON_PLAYER_TABLE, G_NON_PLAYER_COUNT, 0x44), (G_PLAYER_DATA_TABLE, G_PLAYER_DATA_COUNT, 0x46),
    (G_PREFERENCES_TABLE, LOAD_DB_PREFERENCES_COUNT, 0x34), (G_STAFF_HISTORY_TABLE, G_STAFF_HISTORY_COUNT, 0x11),
    (G_CLUB_COMP_TABLE, G_CLUB_COMP_COUNT, 0x6b), (LOAD_DB_NATION_COMP_TABLE, LOAD_DB_NATION_COMP_COUNT, 0x6b),
    (G_CLUB_COMP_HISTORY_TABLE, G_CLUB_COMP_HISTORY_COUNT, 0x1a), (G_NATION_COMP_HISTORY_TABLE, G_NATION_COMP_HISTORY_COUNT, 0x1a),
    (G_STAFF_COMP_TABLE, LOAD_DB_STAFF_COMP_COUNT, 0x65), (G_STAFF_COMP_HISTORY_TABLE, G_STAFF_COMP_HISTORY_COUNT, 0x3a),
    (G_OFFICIAL_TABLE, G_OFFICIAL_COUNT, 0x2b), (G_COLOUR_TABLE, LOAD_DB_COLOUR_COUNT, 0x3a),
    (G_FIRST_NAME_TABLE, LOAD_DB_FIRST_NAME_COUNT, 0x3c), (G_SECOND_NAME_TABLE, LOAD_DB_SECOND_NAME_COUNT, 0x3c),
    (G_COMMON_NAME_TABLE, G_COMMON_NAME_COUNT, 0x3c),
];

/// The bytes the original sets in a reserve competition row and in a spare name row (the rest is heap leftovers).
pub(crate) const LOAD_DB_RESERVE_COMP_SET: [(usize, usize); 6] = [(0, 5), (competition::SHORT_NAME, 1), (0x53, 1), (0x57, 2),
    (competition::CONTINENT, 0x10), (competition::REPUTATION, 2)];

pub(crate) const LOAD_DB_SPARE_NAME_SET: [(usize, usize); 2] = [(0, 1), (names::ID, 9)];

/// What the load leaves: each table, the clubs' English name index, the count and table globals, index.dat's entries,
/// the names language, the empty common name and the warning buffer; with the address ranges of the tables, for the
/// pointers. The bytes the original never sets are zeroed: the reserve competition rows and the spare name rows of
/// the linked layout but their set fields, and `staff::SQUAD_SELECTED_FOR` of the people converted from version 1.
pub(crate) struct LoadDbPhoto {
    pub(crate) parts: Vec<(usize, Vec<u8>)>,
    pub(crate) ranges: Vec<(usize, usize)>,
}

/// `g_nat_club_count`: the national teams at the end of the club table.
pub(crate) const LOAD_DB_NAT_CLUB_COUNT: usize = 0xae2360;

/// `g_preferences_count`.
pub(crate) const LOAD_DB_PREFERENCES_COUNT: usize = 0xae2370;

/// `g_nation_comp_count`: the nation competitions inside the club competition table.
pub(crate) const LOAD_DB_NATION_COMP_COUNT: usize = 0xae2380;

/// `g_staff_comp_count`.
pub(crate) const LOAD_DB_STAFF_COMP_COUNT: usize = 0xae2388;

/// `g_colour_count`.
pub(crate) const LOAD_DB_COLOUR_COUNT: usize = 0xae2394;

/// `g_first_name_count`.
pub(crate) const LOAD_DB_FIRST_NAME_COUNT: usize = 0xae2398;

/// `g_second_name_count`.
pub(crate) const LOAD_DB_SECOND_NAME_COUNT: usize = 0xae239c;

/// `g_nation_comp_table` (inside the club competition table).
pub(crate) const LOAD_DB_NATION_COMP_TABLE: usize = 0xae23d8;

/// Frees every database table (malloc or GlobalAlloc by the layout, see `database_free_all_tables_with`) and zeroes
/// the counts, then the clubs' English name index, the English names object, the names language (−1) and the *.lng
/// files copied into CM3_TEMP. Called by `load_database` before loading and by `load_game_data` and `free_game_data`.
/// Original: `database_free_all_tables` (0x528080, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn database_free_all_tables() {
    covered!("r7_02_2 free all tables");
    database_free_all_tables_with(&mut |r| match r {
        DatabaseRelease::Free(p) => exe::crt_free(p),
        DatabaseRelease::GlobalFree(p) => {
            let f: unsafe extern "system" fn(usize) -> usize = core::mem::transmute(read_usize(FREE_DB_IAT_GLOBAL_FREE));
            f(p);
        }
        DatabaseRelease::EnglishNames(t) => {
            eng_lng_free_tables(t);
            exe::crt_operator_delete(t);
        }
        DatabaseRelease::LanguageFiles => exe::utils_clear_temp_folder(FREE_DB_LNG_PATTERN),
    });
}

/// Loads the database from the Data folder: `load_database`(folder, shared, 0).
/// Original: `load_database_from_files` (0x524d50, Database.cpp, cdecl).
pub(crate) unsafe extern "C" fn load_database_from_files(folder: usize, shared: u32) -> u32 {
    covered!("r7_02_2 load database from files");
    exe::load_database(folder, shared, 0)
}

/// Comparer: the original frees; the copy runs on the globals as they were without letting go of anything (each block
/// is freed once); the table and count globals, the names language must match. The original's state stays.
pub(crate) unsafe extern "C" fn compare_database_free_all_tables() {
    let o = original_fn::<unsafe extern "C" fn()>(IDX_DATABASE_FREE_ALL_TABLES);
    let regions = [(G_DATABASE_SHARED_ALLOC_MODE, 0xcc), (G_DATABASE_NAMES_LANGUAGE, 4)];
    let (_, _, equal, mo, mr) = crate::comparison::side_by_side(&regions, || o(), || database_free_all_tables_with(&mut |_| {}));
    SCOREBOARD.record(equal, || format!("database_free_all_tables: {:x?}", first_memory_difference(&mo, &mr)));
}

/// Comparer: a pass-through; the load has its own comparer.
pub(crate) unsafe extern "C" fn compare_load_database_from_files(folder: usize, shared: u32) -> u32 {
    original_fn::<unsafe extern "C" fn(usize, u32) -> u32>(IDX_LOAD_DATABASE_FROM_FILES)(folder, shared)
}

/// The order and the rules of `database_free_all_tables`, with what is let go of handed to `release` (the comparer
/// runs it without letting go of anything). A table freed by the mode (GlobalFree in the linked mode, free otherwise)
/// or always by free; each freed table is zeroed with its count. In the linked mode the tables inside the shared
/// blocks are only zeroed with their counts.
pub(crate) unsafe fn database_free_all_tables_with(release: &mut dyn FnMut(DatabaseRelease)) {
    let linked = || read_u32(G_DATABASE_SHARED_ALLOC_MODE) != 0;
    let by_mode = |release: &mut dyn FnMut(DatabaseRelease), table: usize, counts: &[usize]| {
        let p = read_usize(table);
        if p != 0 {
            release(if linked() { DatabaseRelease::GlobalFree(p) } else { DatabaseRelease::Free(p) });
            write_usize(table, 0);
            counts.iter().for_each(|&c| write_i32(c, 0));
        }
    };
    by_mode(&mut *release, G_CONTINENT_TABLE, &[G_CONTINENT_COUNT]);
    by_mode(&mut *release, G_STAFF_HISTORY_TABLE, &[G_STAFF_HISTORY_COUNT]);
    by_mode(&mut *release, G_STAFF_COMP_HISTORY_TABLE, &[G_STAFF_COMP_HISTORY_COUNT]);
    let by_free = |release: &mut dyn FnMut(DatabaseRelease), table: usize, zeroed: &[usize]| {
        let p = read_usize(table);
        if p != 0 {
            release(DatabaseRelease::Free(p));
            write_usize(table, 0);
            zeroed.iter().for_each(|&c| write_i32(c, 0));
        }
    };
    by_free(&mut *release, G_CLUB_COMP_HISTORY_TABLE, &[G_CLUB_COMP_HISTORY_COUNT]);
    by_free(&mut *release, G_PREFERENCES_TABLE, &[0xae2370]); // the preferences count
    by_free(&mut *release, 0xae2404, &[0xae2400]); // the version 1 people and their count
    by_free(&mut *release, G_STAFF_TABLE, &[G_STAFF_COUNT]);
    by_free(&mut *release, G_PLAYER_DATA_TABLE, &[G_PLAYER_DATA_COUNT]);
    by_free(&mut *release, G_NON_PLAYER_TABLE, &[G_NON_PLAYER_COUNT]);
    by_free(&mut *release, G_OFFICIAL_TABLE, &[G_OFFICIAL_COUNT]);
    by_free(&mut *release, G_CLUB_TABLE, &[G_CLUB_COUNT, G_NAT_CLUB_TABLE, 0xae2360]); // with the national teams and their count
    if linked() {
        covered!("r7_02_2 linked tables zeroed");
        for t in [G_FIRST_NAME_TABLE, G_SECOND_NAME_TABLE, G_COMMON_NAME_TABLE, G_CITY_TABLE, G_STAFF_COMP_TABLE,
            G_CLUB_COMP_TABLE, 0xae23d8, G_NATION_COMP_HISTORY_TABLE, G_COLOUR_TABLE, G_NATION_TABLE, G_STADIUM_TABLE,
            G_NON_PLAYER_TABLE, G_PLAYER_DATA_TABLE] {
            write_usize(t, 0);
        }
        for c in [0xae2398, 0xae239c, G_COMMON_NAME_COUNT, G_CITY_COUNT, 0xae2388, G_CLUB_COMP_COUNT, 0xae2380,
            G_NATION_COMP_HISTORY_COUNT, 0xae2394, G_NATION_COUNT, G_STADIUM_COUNT, G_NON_PLAYER_COUNT, G_PLAYER_DATA_COUNT] {
            write_i32(c, 0);
        }
    } else {
        covered!("r7_02_2 separate tables freed");
        by_free(&mut *release, G_FIRST_NAME_TABLE, &[0xae2398]); // the first names: always free
        by_mode(&mut *release, G_SECOND_NAME_TABLE, &[0xae239c]);
        by_mode(&mut *release, G_COMMON_NAME_TABLE, &[G_COMMON_NAME_COUNT]);
        by_mode(&mut *release, G_CITY_TABLE, &[G_CITY_COUNT]);
        by_mode(&mut *release, G_STAFF_COMP_TABLE, &[0xae2388]);
        by_mode(&mut *release, G_CLUB_COMP_TABLE, &[G_CLUB_COMP_COUNT]);
        by_mode(&mut *release, 0xae23d8, &[0xae2380]); // the nation competitions
        by_mode(&mut *release, G_NATION_COMP_HISTORY_TABLE, &[G_NATION_COMP_HISTORY_COUNT]);
        by_mode(&mut *release, G_COLOUR_TABLE, &[0xae2394]);
        by_mode(&mut *release, G_NATION_TABLE, &[G_NATION_COUNT]);
        by_mode(&mut *release, G_STADIUM_TABLE, &[G_STADIUM_COUNT]);
        by_mode(&mut *release, G_NON_PLAYER_TABLE, &[G_NON_PLAYER_COUNT]);
        by_mode(&mut *release, G_PLAYER_DATA_TABLE, &[G_PLAYER_DATA_COUNT]);
    }
    let index = read_usize(G_CLUB_ENGLISH_NAME_INDEX_TABLE);
    if index != 0 {
        release(DatabaseRelease::Free(index));
        write_usize(G_CLUB_ENGLISH_NAME_INDEX_TABLE, 0);
    }
    let names = read_usize(G_ENGLISH_NAME_TABLES);
    if names != 0 {
        release(DatabaseRelease::EnglishNames(names));
        write_usize(G_ENGLISH_NAME_TABLES, 0);
    }
    write_i32(G_DATABASE_NAMES_LANGUAGE, -1);
    release(DatabaseRelease::LanguageFiles);
}

/// What `database_free_all_tables` lets go of: a malloc block, a GlobalAlloc block, the English names object
/// (`eng_lng_free_tables` and `delete`) and the *.lng files of the temporary folder.
#[derive(Clone, Copy)]
pub(crate) enum DatabaseRelease {
    Free(usize),
    GlobalFree(usize),
    EnglishNames(usize),
    LanguageFiles,
}

/// The import of GlobalFree (replaced by the DLL's allocator, see allocator.rs).
pub(crate) const FREE_DB_IAT_GLOBAL_FREE: usize = 0x9670f4;

/// "*.lng".
pub(crate) const FREE_DB_LNG_PATTERN: usize = 0x9b5b38;
