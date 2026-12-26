use super::*;

/// tactics.cpp's path, for the error boxes.
pub(crate) const TACTICS_CPP: usize = 0xa8b908;

/// who takes set piece `kind` (0..4) on `side` (0..1): the cell (dword) in the club's tactics row
/// (`FN_TACTICS_GET_CLUB_TACTICS_INDEX`) at `tactics_fields::ROWS` + row × 0x91 + `tactics_row::SET_PIECE_TAKERS` +
/// (side + type × 2) × 4. Above `G_STAFF_COUNT` + 0x52d it becomes −1; negative, 0; a person (0x6e bytes at
/// `G_STAFF_TABLE`) without `.player()` clears the cell; from the club (`.club_job()`), in a national team
/// (`exe::database_is_national_team`) or with link `exe::nationalteams_is_national_or_all_star_team` they are returned;
/// otherwise it clears. Null club, type or side out of range: the error box (`tactics.cpp` 1445, 1453, 1461) and 0.
/// Compared side by side (the cell)
/// Original: `stored_taker` (0x897990, tactics.cpp (544 bytes, called by the taker choice 0x6ceb90), thiscall, ret 0x10).
pub(crate) unsafe extern "thiscall" fn stored_taker(this: usize, club: usize, kind: u32, side: u32, human: u32) -> usize {
    let (t, l) = (kind as u8 as i8, side as u8 as i8);
    if club == 0 || !(0..=4).contains(&t) || !(0..=1).contains(&l) {
        show_error_at(TACTICS_CPP, if club == 0 { 0x5a5 } else if !(0..=4).contains(&t) { 0x5ad } else { 0x5b5 });
        return 0;
    }
    let row: unsafe extern "stdcall" fn(usize, u32) -> i32 = core::mem::transmute(FN_TACTICS_GET_CLUB_TACTICS_INDEX);
    let k = row(club, human);
    if k == -1 {
        covered!("taker without row");
        return 0;
    }
    let cell = read_usize(this + tactics_fields::ROWS).wrapping_add(k as usize * 0x91 + tactics_row::SET_PIECE_TAKERS + (l as i32 + t as i32 * 2) as usize * 4) as *mut i32;
    let v = *cell;
    if v > read_i32(G_STAFF_COUNT).wrapping_add(0x52d) {
        covered!("taker beyond the people");
        *cell = -1;
        return 0;
    }
    if v <= -1 {
        covered!("taker empty");
        return 0;
    }
    let person = Staff(read_usize(G_STAFF_TABLE).wrapping_add(v as usize * staff::SIZE));
    if (person.player().addr() as u32) == 0 {
        covered!("taker without record");
        *cell = -1;
        return 0;
    }
    if person.club_job() == Club(club) {
        covered!("taker of the club");
        return person.addr();
    }
    if exe::database_is_national_team(club) != 0 || exe::nationalteams_is_national_or_all_star_team(read_usize(G_NATIONAL_TEAMS), club) != 0 {
        covered!("taker from outside the club");
        return person.addr();
    }
    covered!("taker left the club");
    *cell = -1;
    0
}

/// Saves or restores the club's 20 instructions (dwords of the tactics row + 2) in one of 16 slots of 0x5c bytes
/// (+0x30; used count at `tactics_fields::UNDO_COUNT`), the current human's (`[G_SCREEN_RECORDS_MANAGER +
/// [G_SCREEN_MANAGER_CURRENT_SLOT] × 0x300]`; `G_STAFF_COUNT` − id − 1); when saving, the instructions become −1.
/// Compared side by side (the slots and the row). Ret 0x10: saves (`volta` 0) or restores (`volta` != 0) the club's 20
/// instructions (dwords at `tactics_fields::ROWS` + row × 0x91 + 2, the row from `FN_TACTICS_GET_CLUB_TACTICS_INDEX`
/// with `person`) in one of the 16 spaces of 0x5c bytes starting at +0x30 (club +0x30, person +0x34, used +0x38,
/// instructions +0x3c; used count at `tactics_fields::UNDO_COUNT`). The space is that of the human whose turn it is
/// (`[G_SCREEN_RECORDS_MANAGER + [G_SCREEN_MANAGER_CURRENT_SLOT] × 0x300]`): `G_STAFF_COUNT` - his id - 1, in 0..16.
/// Saving (with `usar`), marks the space and copies; then the 20 instructions become -1. Restoring with `usar`, the
/// space of the same club and person goes back to the table and is freed; without `usar`, frees all the spaces of the
/// club and person. Null club: the error box (`tactics.cpp 981`) and 0; row -1: 0; otherwise 1.
/// Original: `store_instructions` (0x896fe0, tactics.cpp (624 bytes, called by the engine step 0x6b98c0 and others), thiscall, ret 0x10).
pub(crate) unsafe extern "thiscall" fn store_instructions(this: usize, club: usize, person: u32, usar: u32, restore: u32) -> u32 {
    if club == 0 {
        show_error_at(TACTICS_CPP, 0x3d5);
        return 0;
    }
    let row: unsafe extern "stdcall" fn(usize, u32) -> i32 = core::mem::transmute(FN_TACTICS_GET_CLUB_TACTICS_INDEX);
    let k = row(club, person);
    if k == -1 {
        return 0;
    }
    let instruction = |i: usize| read_usize(this + tactics_fields::ROWS).wrapping_add(k as usize * 0x91 + 2 + 4 * i) as *mut u32;
    let ocupados = (this + tactics_fields::UNDO_COUNT) as *mut u8;
    // the space of the current human, if any
    let espaco = || {
        let human = read_usize(G_SCREEN_RECORDS_MANAGER + read_i16(G_SCREEN_MANAGER_CURRENT_SLOT) as isize as usize * 0x300);
        if human == 0 {
            return None;
        }
        let e = read_i32(G_STAFF_COUNT).wrapping_sub(read_i32(human)).wrapping_sub(1);
        if (0..16).contains(&e) { Some(this + e as usize * 0x5c) } else { None }
    };
    if restore == 0 {
        if usar != 0 {
            if let Some(s) = espaco() {
                covered!("instructions stored");
                if read_u32(s + 0x38) == 0 {
                    *ocupados = (*ocupados).wrapping_add(1);
                }
                write_u32(s + 0x30, club as u32);
                write_u32(s + 0x34, person);
                write_u32(s + 0x38, 1);
                for i in 0..20 {
                    write_u32(s + 0x3c + 4 * i, *instruction(i));
                }
            }
        }
        covered!("instructions deleted");
        for i in 0..20 {
            *instruction(i) = u32::MAX;
        }
        return 1;
    }
    if usar != 0 {
        if let Some(s) = espaco() {
            if read_u32(s + 0x38) != 0 && *((s + 0x30) as *mut u32) == club as u32 && *((s + 0x34) as *mut u32) == person {
                covered!("instructions returned");
                for i in 0..20 {
                    *instruction(i) = read_u32(s + 0x3c + 4 * i);
                }
            }
            if read_u32(s + 0x38) != 0 {
                *ocupados = (*ocupados).wrapping_sub(1);
            }
            write_u32(s + 0x38, 0);
        }
        return 1;
    }
    if *ocupados != 0 {
        for e in 0..16 {
            let s = this + e * 0x5c;
            if read_u32(s + 0x38) != 0 && *((s + 0x30) as *mut u32) == club as u32 && *((s + 0x34) as *mut u32) == person {
                covered!("instructions released");
                write_u32(s + 0x38, 0);
                *ocupados = (*ocupados).wrapping_sub(1);
            }
        }
    }
    1
}

/// copies the club's tactics row (0x91 bytes at `tactics_fields::ROWS`, row from `FN_TACTICS_GET_CLUB_TACTICS_INDEX`)
/// to the destination. Null club: the error box (`tactics.cpp 1912`) and 0; row -1: 0. Compared side by side
/// Original: `read_tactics_row` (0x8983f0, tactics.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn read_tactics_row(this: usize, club: usize, target: *mut u8, human: u32) -> u32 {
    if club == 0 {
        show_error_at(TACTICS_CPP, 0x778);
        return 0;
    }
    let row: unsafe extern "stdcall" fn(usize, u32) -> i32 = core::mem::transmute(FN_TACTICS_GET_CLUB_TACTICS_INDEX);
    let k = row(club, human);
    if k == -1 {
        return 0;
    }
    covered!("tactics line read");
    core::ptr::copy(read_usize(this + tactics_fields::ROWS).wrapping_add(k as usize * 0x91) as *const u8, target, 0x91);
    1
}

/// the reverse, writes the 0x91 bytes into the row (row -1 or beyond the total `tactics_fields::ROW_COUNT`: 0). Called
/// by `store_tactic` (`store_tactic`). Null club: the error box (`tactics.cpp 1949`) and 0. Compared side by side
/// Original: `write_tactics_row` (0x8984d0, tactics.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn write_tactics_row(this: usize, club: usize, source: *const u8, human: u32) -> u32 {
    if club == 0 {
        show_error_at(TACTICS_CPP, 0x79d);
        return 0;
    }
    let row: unsafe extern "stdcall" fn(usize, u32) -> i32 = core::mem::transmute(FN_TACTICS_GET_CLUB_TACTICS_INDEX);
    let k = row(club, human);
    if k == -1 || k >= read_i32(this + tactics_fields::ROW_COUNT) {
        return 0;
    }
    covered!("tactics line saved");
    core::ptr::copy(source, read_usize(this + tactics_fields::ROWS).wrapping_add(k as usize * 0x91) as *mut u8, 0x91);
    1
}

/// Memory regions of the tactics copy routines: the source/destination (0x91 bytes) and the club's tactics row, if any,
/// plus the RNG global.
pub(crate) unsafe fn tactics_row_regions(this: usize, club: usize, p: usize, human: u32) -> Vec<(usize, usize)> {
    let row: unsafe extern "stdcall" fn(usize, u32) -> i32 = core::mem::transmute(FN_TACTICS_GET_CLUB_TACTICS_INDEX);
    let k = row(club, human);
    let mut reg = vec![(G_MOUSE_LEFT_BUTTON_DOWN, 4), (p, 0x91)];
    if k != -1 && k < read_i32(this + tactics_fields::ROW_COUNT) {
        reg.push((read_usize(this + tactics_fields::ROWS).wrapping_add(k as usize * 0x91), 0x91));
    }
    reg
}

/// `0x6beeb0` (match_eng.cpp, called by the engine step `engine_loop`) with the calls that change things outside the engine
/// injected (0x6d6f70 commentary, `injure` injures; and those of the player exit 0x6cda20): the match simulated without
/// highlights, in periods of two rounds (counter +0x8ed0, period code +0x8ed4), including extra time, penalties and
/// ratings.
///
/// Per period: the teams' strength (0x6c0c60) with four pairs limited between half and double side 1, and the side that
/// starts (random(2)).
///
/// Per round, for the side in turn: three attacks (the third only if the side wins the strength draw) with a duel of
/// one active player (+0xc5 + 20 against the other's strength); the second duel (0x6c2880, +0xdd + 15) and the third
/// (+0xad + 15); the wear (0x6c2750, +0xb9 + 20); the other side's cards (sending-off 0x6c2310 mode 4, yellow mode 2,
/// the second yellow sends off; more than 4 sent off and the match is abandoned, 3 × 0); the incident type; the score
/// factor (difference, 1, 0.65 after 60 minutes or 0.75), the contest (0x6c06b0/0x6c07a0 or 0x6c0a70) and, with an
/// advantage, the shot (0x6c23f0, 0x6c0890/0x6c0980) and the goal (0x6c2050; goalkeepers `player_table`; comments 0x1fcc or
/// 0x1fcf, or 0x1fce on a missed penalty).
///
/// At minutes 45, 90, 105 and 120 it writes the scores (+0x45, +0x43, +0x47) and decides extra time, golden goal (+0x38
/// & 0x80) and penalties (+0x49/+0x4a, random(5)); the aggregate (+0x4b/+0x4c).
///
/// Afterwards: the home goal (random(4) with the score level), the injuries of the last side in turn (`injure`), the
/// ratings (friendly −2: adjustment by the club's reputation) and the counters +0xf5e2/+0xf618.
pub(crate) unsafe fn quick_simulation_with(m: usize, call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32) {
    let more = |p: *mut u8| *p = (*p).wrapping_add(1);
    let mais16 = |p: *mut i16| *p = (*p).wrapping_add(1);
    let word = |o: usize, side: usize| read_i16(m + o + 2 * side) as i32;
    let jog = |side: usize, i: i8| Engine(m).player(side as i8, i as usize).addr();
    let add = |p: MatchPlayer, d: i16| {
        let q = (p.addr() + match_player::MATCH_RATING) as *mut i16;
        *q = (*q).wrapping_add(d);
    };
    let pt = || read_usize(m + engine::MATCH);
    let pb = |o: usize| (read_usize(m + engine::MATCH) + o) as *mut i8;
    let goals = |side: usize| read_u8(m + engine::SCORE + side * 0x36) as i32;
    let narrate = |call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32, code: u32, c: u8, side: usize| {
        call(FN_MATCH_EVENTS_ADD_EVENT, read_usize(m + engine::COMMENTATOR), [code, m as u32, c as u32, side as u32, u32::MAX]);
    };
    // active goalkeepers (table 1) of the side concede the goal
    let goleiros = |side: usize| {
        for i in 0..20 {
            let q = jog(side, i);
            if read_i8(q + match_player::POSITION) >= 0 && player_table(q) == 1 {
                more((q + match_player::GOALS_CONCEDED) as *mut u8);
            }
        }
    };
    let mut end = false;
    let mut decides = false;
    let mut local_28 = 0u8;
    let mut side = 0usize;
    write_i16(m + engine::CLOCK, 0);
    write_i16(m + engine::PERIOD_END, 0x1ef);
    let penalties = 'periodo: loop {
        team_strength(m, 0);
        team_strength(m, 1);
        for o in [0x1da, 0x1de, 0x1e2, 0x1e6] {
            let (a, x) = (read_i16(m + o) as f64, read_i16(m + o + 2) as f64);
            let middle = x * read_f64(rdata::F64_0_5);
            if !(a >= middle) {
                write_i16(m + o, ftol(middle) as i16);
            } else if a > x + x {
                write_i16(m + o, ftol(x + x) as i16);
            }
        }
        let c7 = random(2) as u8;
        let mut round = 0u8;
        'rodadas: while read_u8(m + engine::GOLDEN_GOAL_SCORED) == 0 {
            side = if c7 != 0 { round as usize } else { (round == 0) as usize };
            let other = (side == 0) as usize;
            let strong = || random(word(engine::TEAM_STRENGTH_2, side) + word(engine::TEAM_STRENGTH, side)) > random(word(engine::TEAM_STRENGTH, other) + word(engine::TEAM_STRENGTH_2, other));
            // the three attacks (the third by strength)
            for k in 0..3 {
                if k >= 2 && !strong() {
                    continue;
                }
                mais16((m + engine::PASSES + side * 0x36) as *mut i16);
                let mut t = 0u8;
                let i = loop {
                    let i = random(0x14) as i8;
                    t += 1;
                    if t >= 0x78 || read_i8(jog(side, i) + match_player::POSITION) >= 0 {
                        break i;
                    }
                };
                if t >= 0x78 {
                    end = true;
                    break;
                }
                let p = jog(side, i);
                let f = (read_f32(p + match_player::PASSING) as f64 + read_f32(rdata::F32_20) as f64) as f32;
                let r = random((word(engine::TEAM_STRENGTH, other) + 200) / 19);
                if !(r as f64 >= f as f64) {
                    mais16((m + engine::PASSES_COMPLETED + side * 0x36) as *mut i16);
                    add(MatchPlayer(p), 0x28);
                } else {
                    add(MatchPlayer(p), -0x1e);
                }
            }
            if strong() {
                mais16((m + engine::TACKLES + side * 0x36) as *mut i16);
                let c = choose_by_role_b(m, side as u32);
                if c == 0xff {
                    end = true;
                    break 'rodadas;
                }
                let p = jog(side, c as i8);
                let f = (read_f32(p + match_player::TACKLING) as f64 + read_f32(rdata::F32_15) as f64) as f32;
                let r = random(word(engine::TEAM_STRENGTH_2, other) / 5);
                if !(r as f64 >= f as f64) {
                    add(MatchPlayer(p), 0x28);
                    mais16((m + engine::TACKLES_WON + side * 0x36) as *mut i16);
                } else {
                    add(MatchPlayer(p), -10);
                }
            }
            if strong() {
                mais16((m + engine::HEADERS + side * 0x36) as *mut i16);
                let mut t = 0u8;
                let i = loop {
                    let i = random(0x14) as i8;
                    t += 1;
                    if t >= 0x78 {
                        end = true;
                        break 'rodadas;
                    }
                    if read_i8(jog(side, i) + match_player::POSITION) >= 0 {
                        break i;
                    }
                };
                let p = jog(side, i);
                let f = (read_f32(p + match_player::JUMPING) as f64 + read_f32(rdata::F32_15) as f64) as f32;
                let r = random((word(engine::TEAM_STRENGTH + 0x18, other) + 100) / 7);
                if !(r as f64 >= f as f64) {
                    mais16((m + engine::HEADERS_WON + side * 0x36) as *mut i16);
                    add(MatchPlayer(p), 0x14);
                } else {
                    add(MatchPlayer(p), -8);
                }
            }
            if random(10) == 0 {
                more((m + engine::THROW_INS + side * 0x36) as *mut u8);
            }
            let p = jog(side, choose_by_role(m, side as u32) as i8);
            let v = ftol(read_f32(p + match_player::MOVEMENT) as f64 + read_f32(rdata::F32_20) as f64);
            if random(v) < random(2) {
                add(MatchPlayer(p), -0xf);
                more((m + engine::OFFSIDES + side * 0x36) as *mut u8);
            }
            // the other side’s cards, or the type of the move
            local_28 = 0;
            let mut c20 = false;
            if random(word(engine::TEAM_STRENGTH + 0x10, other)) > random(0x640) {
                let mo = m + other * 0x36;
                more((mo + engine::SIDE_FOUL_TALLY) as *mut u8);
                let send_off = |c: u8, call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32| {
                    let p = jog(other, c as i8);
                    more((p + match_player::RED_CARDS) as *mut u8);
                    more((mo + engine::RED_CARDS) as *mut u8);
                    player_left_pitch_with(Engine(m), MatchPlayer(p), 1, call);
                    team_strength(m, other as i8);
                    narrate(call, event::SENT_OFF, c, other);
                };
                if random(word(engine::TEAM_STRENGTH + 0x10, other)) > random(0x61a8) {
                    covered!("quick simulation sending off");
                    let c = choose_by_condition(m, other as i8, 4);
                    add(MatchPlayer(jog(other, c as i8)), -0xfa);
                    send_off(c, call);
                } else if random(word(engine::TEAM_STRENGTH + 0x10, other)) > random(0x6a4) {
                    covered!("quick simulation give_yellow_card");
                    let c = choose_by_condition(m, other as i8, 2);
                    let p = jog(other, c as i8);
                    add(MatchPlayer(p), -0x32);
                    more((p + match_player::YELLOW_CARDS) as *mut u8);
                    more((mo + engine::YELLOW_CARDS) as *mut u8);
                    if read_i8(p + match_player::YELLOW_CARDS) == 2 {
                        covered!("quick simulation second give_yellow_card");
                        send_off(c, call);
                    }
                    if read_u8(mo + engine::RED_CARDS) > 4 {
                        // abandonment: 3 x 0 for the side whose turn it is
                        covered!("quick simulation abandonment");
                        end = true;
                        write_u8(m + engine::SCORE + other * 0x36, 0);
                        let g = (m + engine::SCORE + side * 0x36) as *mut u8;
                        if *g <= 3 {
                            *g = 3;
                        }
                        let (x, y) = if side != 0 { (3, 0) } else { (0, 3) };
                        *pb(fixture::HOME_GOALS) = x;
                        *pb(fixture::AWAY_GOALS) = y;
                        if *pb(fixture::HOME_AGGREGATE) != -1 && *pb(fixture::HOME_GOALS) as i32 + *pb(fixture::HOME_AGGREGATE) as i32 == *pb(fixture::AWAY_AGGREGATE) as i32 + *pb(fixture::AWAY_GOALS) as i32 {
                            *pb(fixture::HOME_GOALS) = (*pb(fixture::HOME_GOALS)).wrapping_add(1);
                            more((m + engine::SCORE) as *mut u8);
                        }
                        break 'rodadas;
                    }
                }
                if random(0x1e) != 0 {
                    c20 = true;
                    more((mo + engine::SET_PIECES) as *mut u8);
                } else {
                    local_28 = 1;
                }
            } else if random(word(engine::TEAM_STRENGTH_2, side)) > random(3000) {
                c20 = true;
                more((m + engine::CORNER_KICKS + side * 0x36) as *mut u8);
            }
            // the score factor
            let d = goals(side) - goals(other);
            let goal_difference = if side == 0 { *pb(fixture::HOME_AGGREGATE) as i32 - *pb(fixture::AWAY_AGGREGATE) as i32 } else { *pb(fixture::AWAY_AGGREGATE) as i32 - *pb(fixture::HOME_AGGREGATE) as i32 };
            let x = if goal_difference + d > 3 {
                d as f64
            } else if goals(side) + goals(other) != 0 {
                read_f32(rdata::F32_1) as f64
            } else if read_i16(m + engine::CLOCK) > 0x3c {
                read_f32(rdata::F32_0_6499999762) as f64
            } else {
                read_f32(rdata::F32_0_75) as f64
            };
            let (v, repartir_outro): (f64, unsafe extern "thiscall" fn(usize, i8, i16)) = if c20 {
                (word(engine::TEAM_STRENGTH + 0x18, other) as f64 * x * read_f64(rdata::F64_6_1), split_c)
            } else {
                (word(engine::TEAM_STRENGTH, other) as f64 * x * read_f64(rdata::F64_4_8), split_b)
            };
            let r1 = random(ftol(v));
            let l24 = random(word(engine::TEAM_STRENGTH_2, side)).wrapping_sub(r1) as i16;
            if l24 > 0 {
                split_a(m, side as i8, 0x1c);
                repartir_outro(m, other as i8, -0x14);
            } else {
                split_a(m, side as i8, -6);
                repartir_outro(m, other as i8, 0x28);
            }
            // o chute
            if l24 > 0 && random(goals(1) + goals(0)) <= 3 {
                let ml = m + side * 0x36;
                if local_28 != 0 {
                    more((ml + engine::SIDE_SUMMARY) as *mut u8);
                }
                more((ml + engine::SHOTS) as *mut u8);
                let c8 = choose_by_role_e(m, side as u32, c20 as u32) as i8;
                let a = if c20 { random(word(engine::TEAM_STRENGTH + 0x14, side)) } else { random(word(engine::TEAM_STRENGTH + 0x8, side) * (local_28 as i32 + 1)) };
                let us = a as i16 as i32;
                if us + 0xa5 > random(0x172) + (0x168 - l24 as i32) {
                    more((ml + engine::SHOTS_ON_TARGET) as *mut u8);
                    if c20 {
                        split_d(m, side as i8, a as i16);
                    } else {
                        split_e(m, side as i8, a as i16);
                    }
                    if us + 0x2d > random((7 - local_28 as i32 * 3) * word(engine::TEAM_STRENGTH + 0xc, other)) {
                        covered!("quick simulation goal");
                        let c9 = choose_by_role_c(m, side as u32, local_28 as u32);
                        let p = jog(side, c9 as i8);
                        more((p + match_player::GOALS) as *mut u8);
                        add(MatchPlayer(p), 0x1db);
                        goleiros(other);
                        if local_28 != 0 {
                            covered!("quick simulation penalty goal");
                            narrate(call, event::SCORED_PENALTY, c9, side);
                            more((ml + engine::PENALTY_GOALS) as *mut u8);
                            more((p + match_player::PENALTIES_TAKEN) as *mut u8);
                            more((p + match_player::PENALTIES_SCORED) as *mut u8);
                        } else {
                            narrate(call, event::GOAL_ONE, c9, side);
                            if c20 {
                                let o = match random(4) {
                                    0 | 1 => 0xf5c3,
                                    2 => 0xf5c5,
                                    _ => 0xf5c4,
                                };
                                more((ml + o) as *mut u8);
                            }
                        }
                        if c8 > -1 {
                            let q = jog(side, c8);
                            more((q + match_player::ASSISTS) as *mut u8);
                            add(MatchPlayer(q), 0x15e);
                        }
                        more((m + engine::GOALS_CONCEDED + other * 0x36) as *mut u8);
                        more((ml + engine::SCORE) as *mut u8);
                        for (s, delta) in [(side, 0x4b), (other, -0x43)] {
                            for i in 0..20 {
                                let q = jog(s, i);
                                if read_i8(q + match_player::POSITION) >= 0 {
                                    add(MatchPlayer(q), delta);
                                }
                            }
                        }
                        if decides {
                            covered!("quick simulation golden goal");
                            write_u8(m + engine::GOLDEN_GOAL_SCORED, 1);
                            break 'rodadas;
                        }
                    } else {
                        split_f(m, other as i8, 0xe1);
                        if local_28 != 0 {
                            covered!("quick simulation penalty missed");
                            let c = choose_by_role_c(m, side as u32, local_28 as u32);
                            narrate(call, event::MISSED_PENALTY, c, side);
                            let p = jog(side, c as i8);
                            more((p + match_player::PENALTIES_TAKEN) as *mut u8);
                            add(MatchPlayer(p), -500);
                        }
                    }
                }
            }
            round += 1;
            if round >= 2 {
                break;
            }
        }
        // the end of the period
        mais16((m + engine::CLOCK) as *mut i16);
        let t = read_i16(m + engine::CLOCK);
        let w38 = read_u16(pt() + fixture::TIE_RULES);
        let same_in_aggregate = |a: usize, x: usize| *pb(a) as i32 + *pb(fixture::HOME_AGGREGATE) as i32 == *pb(fixture::AWAY_AGGREGATE) as i32 + *pb(x) as i32;
        if end {
            let (a, x) = if t <= 0x5a { (0x43, 0x44) } else { (0x47, 0x48) };
            *pb(a) = goals(0) as i8;
            *pb(x) = goals(1) as i8;
            let desempata = if *pb(fixture::HOME_AGGREGATE) != -1 { same_in_aggregate(0x43, 0x44) } else { *pb(fixture::HOME_GOALS) == *pb(fixture::AWAY_GOALS) && w38 & 0xa3 != 0 };
            if desempata {
                *pb(a) = (*pb(a)).wrapping_add(1);
            }
            break 'periodo false;
        }
        if read_u8(m + engine::GOLDEN_GOAL_SCORED) != 0 {
            *pb(fixture::HOME_GOALS_EXTRA_TIME) = goals(0) as i8;
            *pb(fixture::AWAY_GOALS_EXTRA_TIME) = goals(1) as i8;
            break 'periodo false;
        }
        match t {
            0x2d => {
                write_i16(m + engine::PERIOD_END, 0x3de);
                *pb(fixture::HOME_GOALS_HALF_TIME) = goals(0) as i8;
                *pb(fixture::AWAY_GOALS_HALF_TIME) = goals(1) as i8;
            }
            0x5a => {
                *pb(fixture::HOME_GOALS) = goals(0) as i8;
                *pb(fixture::AWAY_GOALS) = goals(1) as i8;
                write_i16(m + engine::PERIOD_END, 0x483);
                let aggregate = *pb(fixture::HOME_AGGREGATE) != -1;
                if (aggregate && !same_in_aggregate(0x43, 0x44)) || (!aggregate && *pb(fixture::HOME_GOALS) != *pb(fixture::AWAY_GOALS)) {
                    break 'periodo false;
                }
                if w38 & fixture_tie_rules::GOLDEN_GOAL != 0 {
                    covered!("quick simulation extra time with golden goal");
                    decides = true;
                    continue 'periodo;
                }
                if w38 & fixture_tie_rules::EXTRA_TIME != 0 {
                    covered!("quick simulation extra time");
                    continue 'periodo;
                }
                if aggregate && w38 & 4 == 0 && *pb(fixture::AWAY_GOALS) != *pb(fixture::HOME_AGGREGATE) && w38 & 0x4000 == 0 {
                    break 'periodo false;
                }
                break 'periodo w38 & 0x21 != 0;
            }
            0x69 => *((m + engine::PERIOD_END) as *mut i16) = 0x528,
            0x78 => {
                *pb(fixture::HOME_GOALS_EXTRA_TIME) = goals(0) as i8;
                *pb(fixture::AWAY_GOALS_EXTRA_TIME) = goals(1) as i8;
                if *pb(fixture::HOME_AGGREGATE) != -1 {
                    if !same_in_aggregate(0x47, 0x48) || (w38 & 0x4000 != 0 && *pb(fixture::AWAY_GOALS_EXTRA_TIME) != *pb(fixture::HOME_AGGREGATE)) {
                        break 'periodo false;
                    }
                } else if *pb(fixture::HOME_GOALS_EXTRA_TIME) != *pb(fixture::AWAY_GOALS_EXTRA_TIME) {
                    break 'periodo false;
                }
                break 'periodo w38 & 0x21 != 0;
            }
            _ => {}
        }
    };
    if penalties {
        covered!("quick simulation penalties");
        random(5);
        random(5);
        *pb(fixture::HOME_PENALTIES) = random(5) as i8;
        random(5);
        random(5);
        *pb(fixture::AWAY_PENALTIES) = random(5) as i8;
        if *pb(fixture::HOME_PENALTIES) == *pb(fixture::AWAY_PENALTIES) {
            let o = if random(2) != 0 { 0x49 } else { 0x4a };
            *pb(o) = (*pb(o)).wrapping_add(1);
        }
    }
    // o agregado
    if *pb(fixture::HOME_AGGREGATE) != -1 {
        let (a, x) = if *pb(fixture::HOME_GOALS_EXTRA_TIME) != -1 { (0x47, 0x48) } else { (0x43, 0x44) };
        *pb(fixture::HOME_AGGREGATE) = (*pb(fixture::HOME_AGGREGATE)).wrapping_add(*pb(a));
        *pb(fixture::AWAY_AGGREGATE) = (*pb(fixture::AWAY_AGGREGATE)).wrapping_add(*pb(x));
    }
    // the home goal
    let c1 = Club(read_usize((pt()) + fixture::HOME_CLUB));
    if !c1.is_null() && read_usize((pt()) + fixture::COMPETITION) == c1.division().addr() && (*pb(fixture::HOME_GOALS) as i32 + *pb(fixture::AWAY_GOALS) as i32) < 5 && *pb(fixture::HOME_GOALS) == *pb(fixture::AWAY_GOALS) && random(4) == 0 {
        let (r0, r1) = (c1.reputation() as i32, read_i16(read_usize((pt()) + fixture::AWAY_CLUB) + club::REPUTATION) as i32);
        let s = if r0 > r1 { Some(0) } else if r0 + 0xfa < r1 { Some(1) } else { None };
        if let Some(s) = s {
            covered!("quick simulation home goal");
            more((m + engine::SHOTS + s * 0x36) as *mut u8);
            let c = choose_by_role_c(m, s as u32, local_28 as u32);
            let p = jog(s, c as i8);
            more((p + match_player::GOALS) as *mut u8);
            add(MatchPlayer(p), 0x1db);
            goleiros(1 - s);
            narrate(call, event::GOAL_ONE, c, s);
        }
    }
    // the injuries (two passes over the last side of the turn)
    if read_i32(pt()) != -2 {
        for _ in 0..2 {
            for i in 0..20 {
                let p = jog(side, i);
                let person = PlayerSheet(read_usize(p + match_player::PLAYER));
                if read_i8(p + match_player::POSITION) < 0 || person.is_null() {
                    continue;
                }
                let f = read_f32(p + match_player::STAMINA);
                let mut cl = (person.injury_proneness() as u8).wrapping_mul(2).wrapping_add(5);
                if !(f >= read_f32(rdata::F32_6750)) {
                    cl = cl.wrapping_add(0xf);
                } else if !(f >= read_f32(rdata::F32_8000)) {
                    cl = cl.wrapping_add(5);
                }
                if random(cl as i8 as i32) < random(400) {
                    continue;
                }
                let comp = read_usize((pt()) + fixture::COMPETITION);
                let league = read_usize(G_FRIENDLY + 0);
                let ceiling = if comp == 0 || (league != 0 && is_friendly(league, comp) != 0) { 0x5b } else { 0x66 };
                let g = random(ceiling) as u8;
                let kind = match random(10) {
                    0 => 1,
                    1..=3 => 3,
                    4..=6 => 4,
                    7..=9 => 5,
                    _ => continue,
                };
                covered!("quick simulation injury");
                call(FN_CM3_MATCH_ENGINE_INJURE_PLAYER, m, [kind, g as u32, p as u32, 0, 0]);
            }
        }
    }
    // the ratings
    for s in 0..2 {
        for i in 0..20i8 {
            let p = jog(s, i);
            let q = (p + match_player::MATCH_RATING) as *mut i16;
            if read_i32(pt()) == -2 && i < 11 {
                covered!("quick simulation friendly rating");
                let club = Club(if s != 0 { read_usize((pt()) + fixture::AWAY_CLUB) } else { read_usize((pt()) + fixture::HOME_CLUB) });
                let a = (read_i16(p + match_player::EFFECTIVE_ABILITY) as f64 - read_f64(rdata::F64_40)) * read_f64(rdata::F64_50);
                let r = club.reputation() as f64 * read_f64(rdata::F64_1_6) - read_f64(rdata::F64_6000);
                let v = ftol(((a - r) * read_f64(rdata::F64_2ENEG_05) + read_f64(rdata::F64_1)) * *q as f64) as i16;
                *q = v.clamp(0xdac, 0x2ee0);
            }
            let n = (ftol((*q as i32 + 0x1770) as f64 * read_f64(rdata::F64_0_0004) + read_f64(rdata::F64_1_83)) as i8).clamp(1, 10);
            write_i8(p + match_player::MATCH_GRADE, n);
            write_u32(p + match_player::STAMINA_CEILING, read_u32(p + match_player::STAMINA));
        }
    }
    for (a, x) in [(0xf5e2, 0xf5e4), (0xf618, 0xf61a)] {
        if read_i16(m + a) < 10 {
            covered!("quick simulation counter reset");
            write_i16(m + a, 0x14);
            write_i16(m + x, (random(6) + 12) as i16);
        } else if read_i16(m + a) == read_i16(m + x) {
            covered!("quick simulation counter equal");
            let r = random(3);
            write_i16(m + x, read_i16(m + x).wrapping_add((-1i32).wrapping_sub(r) as i16));
        }
    }
}

/// Club's tactics row index (0x8982b0) and its start in the table at +0x601 (0x91 bytes per row), or None for row −1.
pub(crate) unsafe fn tactics_row_of_club(this: usize, club: usize, human: u32) -> Option<usize> {
    let row: unsafe extern "stdcall" fn(usize, u32) -> i32 = core::mem::transmute(FN_TACTICS_GET_CLUB_TACTICS_INDEX);
    let l = row(club, human);
    (l != -1).then(|| read_usize(this + tactics_fields::ROWS).wrapping_add((l as usize).wrapping_mul(0x91)))
}

/// Returns the squad slot (0..19) of the club's tactics row whose person id matches the id stored at +0x52 of the row
/// (the designated player, captain per the function map [inference]); none: -1 with `menos_um`, else 0; no row: 0. A
/// null club: the error box (`tactics.cpp 1269`) and 0.
/// Original: `marked_slot` (0x897590, tactics.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn marked_slot(this: usize, club: usize, human: u32, minus_one: u32) -> i8 {
    if club == 0 {
        show_error_at(TACTICS_CPP, 0x4f5);
        return 0;
    }
    let Some(row) = tactics_row_of_club(this, club, human) else { return 0 };
    let persons = read_usize(G_STAFF_TABLE);
    for slot in 0..20usize {
        let i = read_i32(row + tactics_row::SELECTION + 4 * slot);
        if i != -1 && *(persons.wrapping_add((i as usize).wrapping_mul(110)) as *const i32) == read_i32(row + tactics_row::CAPTAIN) {
            return slot as i8;
        }
    }
    -((minus_one != 0) as i8)
}

/// Sets the captain in the club's tactic: stores in the tactics row (+0x52) the person index of slot `vaga` (0..19).
/// Returns 1 if the slot was filled, 0 if empty (-1) or the row is missing; a null club or bad slot: the error box
/// (`tactics.cpp 1351`, `1359`) and 0.
/// Original: `mark_slot` (0x897760, tactics.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn mark_slot(this: usize, club: usize, slot: i8, human: u32) -> u32 {
    if club == 0 || !(0..20).contains(&slot) {
        show_error_at(TACTICS_CPP, if club == 0 { 0x547 } else { 0x54f });
        return 0;
    }
    let Some(row) = tactics_row_of_club(this, club, human) else { return 0 };
    let i = read_i32(row + tactics_row::SELECTION + 4 * slot as usize);
    if i == -1 {
        return 0;
    }
    write_i32(row + tactics_row::CAPTAIN, i);
    1
}

/// Returns the person (staff table 0xae23bc, 110 bytes each) referenced by the club's tactics row at +0x56 + 4 x `qual`
/// (0 or 1); 0 when the index is negative or the club has no row. Null club or `qual` out of range: the error box
/// (`tactics.cpp 1610`, `1618`) and 0.
/// Original: `row_person` (0x897dc0, tactics.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn row_person(this: usize, club: usize, which: i8, human: u32) -> usize {
    if club == 0 || !(0..2).contains(&which) {
        show_error_at(TACTICS_CPP, if club == 0 { 0x64a } else { 0x652 });
        return 0;
    }
    let Some(row) = tactics_row_of_club(this, club, human) else { return 0 };
    let i = read_i32(row + tactics_row::PLAYMAKER + 4 * which as usize);
    if i < 0 {
        return 0;
    }
    read_usize(G_STAFF_TABLE).wrapping_add(staff::SIZE * i as usize)
}

/// Returns the club's row in the tactics table: for a human-managed club with `humano` set, -1 for a second national
/// team, else the human manager's row after the clubs (staff count - manager id - 1, +15 for a national team; out of
/// range: the error box, `tactics.cpp 1858` without a manager and `1877` out of range, and the club id); in other cases
/// the club id.
/// Original: `Tactics::get_club_tactics_index` (0x8982b0, tactics.cpp, stdcall, ret 8).
pub(crate) unsafe extern "stdcall" fn tactics_row(club: usize, human: u32) -> i32 {
    let club = Club(club);
    if exe::human_manager_is_human_club(club, 1, (1) as u32, (0) as u32, 0) != 0 && human != 0 {
        if exe::club_is_national_team(club) != 0 {
            return -1;
        }
        let manager = club.manager().addr();
        if manager == 0 {
            show_error_at(TACTICS_CPP, 0x742);
            return read_i32(club.addr());
        }
        let clubs = read_i32(G_CLUB_COUNT);
        let base = read_i32(G_STAFF_COUNT).wrapping_sub(read_i32(manager));
        let i = base.wrapping_add(if exe::database_is_national_team(club) != 0 { 0xf } else { -1 }).wrapping_add(clubs);
        if i < 0 || i >= clubs.wrapping_add(0x20) {
            show_error_at(TACTICS_CPP, 0x755);
            return read_i32(club.addr());
        }
        return i;
    }
    read_i32(club.addr())
}

/// Returns byte `pos` (0..10) of the club's tactics row (index from 0x8982b0, for the human manager when `humano`) in
/// the table at +0x601 (0x91 bytes per row, from +0x86); row -1: 0. Null club or position out of range: the error box
/// (`tactics.cpp 1705`, `1713`) and 0.
/// Original: `tactics_byte` (0x898040, tactics.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn tactics_byte(this: usize, club: usize, pos: i8, human: u32) -> u8 {
    if club == 0 || !(0..=10).contains(&pos) {
        show_error_at(TACTICS_CPP, if club == 0 { 0x6a9 } else { 0x6b1 });
        return 0;
    }
    let row: unsafe extern "stdcall" fn(usize, u32) -> i32 = core::mem::transmute(FN_TACTICS_GET_CLUB_TACTICS_INDEX);
    let l = row(club, human);
    if l == -1 {
        return 0;
    }
    let table = read_usize(this + tactics_fields::ROWS);
    read_u8(table.wrapping_add((l as usize).wrapping_mul(0x91)) + tactics_row::SHOOTOUT_ORDER + pos as usize)
}

/// Row of the tactic statistics table ([this], 0x28 bytes per tactic) used by the club: word +0 of the club's 0x91-byte
/// tactics row.
pub(crate) unsafe fn tactic_stats_row(this: usize, club: Club) -> usize {
    let id = read_usize(club.addr());
    let k = read_i16(read_usize(this + tactics_fields::ROWS).wrapping_add(id.wrapping_mul(0x91))) as i32;
    read_usize(this).wrapping_add((k as isize * 0x28) as usize)
}

/// Returns x as f64, or 1.0 when x < 1.
pub(crate) fn at_least_one(x: i16) -> f64 {
    if x < 1 { 1.0 } else { x as f64 }
}

/// At the end of a match with no human, adds to each club's tactic row (0x28 bytes) the games, wins, draws, losses,
/// goals and points (3 per win, 1 per draw) and redoes the three double ratios
/// (`tactic_stats::ALL_OUT_ATTACK_SCORE`/`tactic_stats::ATTACK_SCORE`/`tactic_stats::DEFENSIVE_SCORE`) that the AI
/// formation choice reads. Ret 4: `Tactics::record_tactic_result(game)`, from the end of each match in the engine loop
/// (0x6ba9a0, with the aggregate score; fixture +0 ≠ −2). Null match: the box at line 0x1f9 and 0. Home side
/// (`fixture::HOME_CLUB`) or away side (`fixture::HOME_CLUB` + 4) managed by a human
/// (`exe::human_manager_is_human_club` with 0, 1, 0, 0; cdecl 5): 0. Otherwise, for each side (null club: the box at
/// line 0x20a and continues), the match record for the club (`exe::fill_match_record_from_fixture`, into a local record
/// that starts with the default date `exe::date_date_54a110`) is added to the club's tactic row (tactic_stats_row): +2
/// matches, +4 wins (+3 points in `tactic_stats::POINTS`), +6 draws (+1 point), +8 defeats, `tactic_stats::GOALS_FOR`
/// goals for (+0x19 of the record, signed), `tactic_stats::GOALS_AGAINST` against (+0x1a); with p = matches, a = for, b
/// = against and c = points (each at least 1), q = c/p, g = a/p, h = g·q², r = p/b:
/// `tactic_stats::ALL_OUT_ATTACK_SCORE` = r·h·g, `tactic_stats::ATTACK_SCORE` = r·g·q²·q,
/// `tactic_stats::DEFENSIVE_SCORE` = r·r·h (the order of the x87 operations). The computer's formation choice
/// (`exe::match_man_choose_computer_tactic`) reads +2 and the three ratios. Returns 1.
/// Original: `Tactics::record_tactic_result` (0x896290, tactics.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn record_tactic_result(this: usize, game: usize) -> u32 {
    let game = Fixture(game);
    if game.is_null() {
        show_error_at(0xa8b908, 0x1f9);
        return 0;
    }
    for k in 0..2 {
        let c = read_usize(game.addr() + fixture::HOME_CLUB + 4 * k);
        if c != 0 && exe::human_manager_is_human_club(c, 0, 1, 0, 0) != 0 {
            return 0;
        }
    }
    let mut reg = [0u8; 0x20];
    let pr = reg.as_mut_ptr() as usize;
    exe::date_date_54a110(pr);
    for k in 0..2 {
        let c = read_usize(game.addr() + fixture::HOME_CLUB + 4 * k);
        if c == 0 {
            show_error_at(0xa8b908, 0x20a);
            continue;
        }
        let l = tactic_stats_row(this, Club(c));
        exe::fill_match_record_from_fixture(game, c, pr);
        covered!("cpz_5 tactic row");
        // the other matches played at once choose their formations by this table: a match adds to it after all of them,
        // in task order (which of them had already ended was left to the threads' timing)
        let (pro, contra) = (reg[0x19] as i8, reg[0x1a] as i8);
        crate::parallel::defer(Box::new(move || unsafe { add_tactic_result(l, pro, contra) }));
    }
    1
}

/// One match's goals for and against added to a row of the tactic statistics (see `record_tactic_result`).
unsafe fn add_tactic_result(l: usize, pro: i8, contra: i8) {
    write_i16(l + 2, read_i16(l + 2).wrapping_add(1));
    if pro > contra {
        write_i16(l + 4, read_i16(l + 4).wrapping_add(1));
        write_i16(l + tactic_stats::POINTS, read_i16(l + tactic_stats::POINTS).wrapping_add(3)); // cpz5: a win is worth 3 points
    } else if pro == contra {
        write_i16(l + 6, read_i16(l + 6).wrapping_add(1));
        write_i16(l + tactic_stats::POINTS, read_i16(l + tactic_stats::POINTS).wrapping_add(1));
    } else {
        write_i16(l + 8, read_i16(l + 8).wrapping_add(1));
    }
    write_i16(l + tactic_stats::GOALS_FOR, read_i16(l + tactic_stats::GOALS_FOR).wrapping_add(pro as i16)); // cpz5: the goals for
    write_i16(l + tactic_stats::GOALS_AGAINST, read_i16(l + tactic_stats::GOALS_AGAINST).wrapping_add(contra as i16));
    let a = at_least_one(read_i16(l + tactic_stats::GOALS_FOR));
    let b = at_least_one(read_i16(l + tactic_stats::GOALS_AGAINST));
    let c = at_least_one(read_i16(l + tactic_stats::POINTS));
    let p = at_least_one(read_i16(l + 2));
    let q = c / p;
    let q2 = q * q;
    let g = a / p;
    let h = g * q2;
    let r = p / b;
    write_f64(l + tactic_stats::ALL_OUT_ATTACK_SCORE, r * h * g);
    write_f64(l + tactic_stats::ATTACK_SCORE, r * g * q2 * q); // cpz5: the ratio of the normal stance
    write_f64(l + tactic_stats::DEFENSIVE_SCORE, r * r * h);
}

/// Returns the captain stored (`tactics_row::CAPTAIN`) in the club and team row of the tactics table; no row, 0. Ret 8:
/// `Tactics::get_captain(club, team)`, from the tactic screens (0x8a7440). Null club: the box at line 0x527 and 0. The
/// club's row (`exe::tactics_get_club_tactics_index`, thiscall(this, club, team), ret 8; −1: 0); returns dword
/// `tactics_row::CAPTAIN` of the row's 0x91-byte record in the tactics table (`tactics_fields::ROWS`).
/// Original: `Tactics::get_captain` (0x8976a0, tactics.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn get_captain(this: usize, club: usize, team: u32) -> u32 {
    if club == 0 {
        show_error_at(0xa8b908, 0x527);
        return 0;
    }
    let k = exe::tactics_get_club_tactics_index(this, club, team);
    if k == -1 {
        return 0;
    }
    read_usize(read_usize(this + tactics_fields::ROWS).wrapping_add((k as isize * 0x91) as usize) + tactics_row::CAPTAIN) as u32
}

/// Writes the captain (`tactics_row::CAPTAIN`) in the club and team row of the tactics table and returns 1; no row, 0.
/// Ret 0xc: `Tactics::set_captain(club, &person, team)`, when applying the changes of the tactic screen (0x8a80d0).
/// Null club: the box at line 0x579; null pointer: that of 0x581; 0. The club's row
/// (`exe::tactics_get_club_tactics_index`; −1: 0); writes the pointed dword into `tactics_row::CAPTAIN` of the row's
/// record (`tactics_fields::ROWS`) and returns 1.
/// Original: `Tactics::set_captain` (0x897880, tactics.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn set_captain(this: usize, club: usize, person: usize, team: u32) -> u32 {
    if club == 0 {
        show_error_at(0xa8b908, 0x579);
        return 0;
    }
    if person == 0 {
        show_error_at(0xa8b908, 0x581);
        return 0;
    }
    let k = exe::tactics_get_club_tactics_index(this, club, team);
    if k == -1 {
        return 0;
    }
    let p = read_usize(this + tactics_fields::ROWS).wrapping_add((k as isize * 0x91) as usize) + tactics_row::CAPTAIN;
    write_u32(p, read_u32(person));
    1
}

/// Club's row in the tactics table (FN_TACTICS_GET_CLUB_TACTICS_INDEX, stdcall(club, human)); −1 without one.
pub(crate) unsafe fn club_tactics_index(club: usize, human: u32) -> i32 {
    let f: unsafe extern "stdcall" fn(usize, u32) -> i32 = core::mem::transmute(FN_TACTICS_GET_CLUB_TACTICS_INDEX);
    f(club, human)
}

/// Start of tactics row l (0x91 bytes each, from [this+0x601]).
pub(crate) unsafe fn tactics_row_start(this: usize, l: i32) -> usize {
    read_usize(this + tactics_fields::ROWS).wrapping_add(l.wrapping_mul(0x91) as usize)
}

/// Clears the undo copies (16 × 0x5c bytes at this+0x30) of the club and team and decrements the count at +0x5f0.
pub(crate) unsafe fn drop_undo_copies(this: usize, club: usize, team: u32) {
    if read_u8(this + tactics_fields::UNDO_COUNT) == 0 {
        return;
    }
    for k in 0..0x10usize {
        let e = this + tactics_fields::UNDO_SLOTS + k * 0x5c;
        if read_usize(e + undo_slot::IN_USE) != 0 && read_usize(e) == club && read_usize(e + undo_slot::TEAM) as u32 == team {
            write_u32(e + undo_slot::IN_USE, 0);
            write_u8(this + tactics_fields::UNDO_COUNT, read_u8(this + tactics_fields::UNDO_COUNT).wrapping_sub(1));
        }
    }
}

/// Memory regions of the club's lineup routines: its tactics row (if any) and the undo copies with their count.
pub(crate) unsafe fn lineup_regions(this: usize, club: usize, team: u32) -> Vec<(usize, usize)> {
    let mut reg = vec![(this + tactics_fields::UNDO_SLOTS, 0x5c1)];
    let l = club_tactics_index(club, team);
    if l != -1 {
        reg.push((tactics_row_start(this, l), 0x91));
    }
    reg
}

/// Removes a player from the selection: empties (−1) the selection slots holding the person; with roles, also the two
/// extra slots and the set-piece takers; the undo copies of the club and team are dropped; 1 when removed from a slot
/// or set piece. Ret 0x10: `Tactics::remove_player_from_selection(club, person, team, papeis)`, from the contracts
/// (change of place in the squad, loan and its end), from leaving the squad, from the automatic line-up
/// (`select_automatically`), from the national sides, from retirement and from the transfers. No tactic row
/// (`club_tactics_index`): 0. The 20 line-up slots (+2 of the row, ids) with the person (id at +0) become −1. With
/// `papeis`: the two extra slots (+0x56, +0x5a: `exe::tactics_get_playmaker` and `exe::tactics_set_playmaker`) and the
/// takers of the five set pieces on both sides (`exe::tactics_get_set_piece_taker` and
/// `exe::tactics_set_set_piece_taker`) that are that person are emptied. The undo copies of the club and team are
/// dropped (`drop_undo_copies`). Returns 1 if it removed the person from a slot or set piece. Null club or person: the
/// error box (`tactics.cpp 845`, `853`) and 0.
/// Original: `Tactics::remove_player_from_selection` (0x896c60, tactics.cpp, thiscall, ret 0x10).
pub(crate) unsafe extern "thiscall" fn remove_player_from_selection(this: usize, club: usize, person: usize, team: u32, papeis: u32) -> u32 {
    if club == 0 || person == 0 {
        show_error_at(TACTICS_CPP, if club == 0 { 0x34d } else { 0x355 });
        return 0;
    }
    let l = club_tactics_index(club, team);
    if l == -1 {
        return 0;
    }
    let mut found = 0;
    for k in 0..20usize { // cpx9: the line-up slots
        let slot = tactics_row_start(this, l) + 2 + 4 * k;
        if read_i32(slot) == read_i32(person) {
            covered!(if k < 11 { "cpx_9 tirou titular" } else { "cpx_9 tirou reserva" });
            write_u32(slot, u32::MAX); // cpx9: the place stays empty
            found = 1;
        }
    }
    if papeis != 0 {
        // simplification: the original pushes the type and the side with leftovers in the high bytes (the row offset and the stack);
        // the calls read only the low byte, and the copy passes clean values
        for qual in 0..2u32 {
            if exe::tactics_get_playmaker(this, club, (qual) as i8, team) == person {
                exe::tactics_set_playmaker(this, club, qual, 0, team);
            }
        }
        for kind in 0..5u32 {
            for lado in 0..2u32 {
                if exe::tactics_get_set_piece_taker(this, club, (kind) as i32, (lado) as i32, (team) as i32) == person {
                    covered!("cpx_9 taker removed");
                    exe::tactics_set_set_piece_taker(this, club, kind, lado, 0, team);
                    found = 1;
                }
            }
        }
    }
    drop_undo_copies(this, club, team);
    found
}

/// Swaps the ids of two selection slots (0..19) and drops the undo copies of the club and team. Ret 0x10:
/// `Tactics::swap_selection_slots(club, a, b, team)`, from the squad screen (0x46835e). Slots `a` and `b` (signed
/// bytes, 0..19): swaps the ids of the two line-up slots (`tactics_row::SELECTION` + 4 × slot of the tactic row,
/// `exe::utils_swap_bytes` with 4 bytes) and the undo copies of the club and team are dropped (`drop_undo_copies`);
/// returns 1. No row (`club_tactics_index`): 0. Null club or slot out of range: the error box (`tactics.cpp 1215` the
/// club, `1223` slot `a`, `1231` slot `b`) and 0.
/// Original: `Tactics::swap_selection_slots` (0x8973e0, tactics.cpp, thiscall, ret 0x10).
pub(crate) unsafe extern "thiscall" fn swap_selection_slots(this: usize, club: usize, a: u32, b: u32, team: u32) -> u32 {
    let (va, vb) = (a as u8 as i8, b as u8 as i8);
    if club == 0 || !(0..=0x13).contains(&va) || !(0..=0x13).contains(&vb) {
        show_error_at(TACTICS_CPP, if club == 0 { 0x4bf } else if !(0..=0x13).contains(&va) { 0x4c7 } else { 0x4cf });
        return 0;
    }
    let l = club_tactics_index(club, team);
    if l == -1 {
        return 0;
    }
    let start = tactics_row_start(this, l);
    exe::utils_swap_bytes((start + tactics_row::SELECTION + 4 * va as usize) as *mut i32, (start + tactics_row::SELECTION + 4 * vb as usize) as *mut i32, 4);
    drop_undo_copies(this, club, team);
    1
}

/// Returns 1 when the current human holds the selection undo copy of this club and team. Ret 8:
/// `Tactics::has_selection_undo(club, team)`, from the squad screen (0x458a58). With copies
/// (`tactics_fields::UNDO_COUNT`) and the human whose turn it is (`[0xb74c26 + 0x300 × (i16)[0xb77c7a]]`): his copy
/// (index `G_STAFF_COUNT` − id − 1, from 0 to 15, in `tactics_fields::UNDO_SLOTS`) exists (`undo_slot::IN_USE`) and is
/// of this club (+0) and team (`undo_slot::TEAM`): 1; otherwise 0.
/// Original: `Tactics::has_selection_undo` (0x897250, tactics.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn has_selection_undo(this: usize, club: usize, team: u32) -> u32 {
    if read_u8(this + tactics_fields::UNDO_COUNT) == 0 {
        return 0;
    }
    let t = read_usize((read_i16(0xb77c7a) as i32).wrapping_mul(0x300).wrapping_add(0xb74c26) as usize);
    if t == 0 {
        return 0;
    }
    let k = read_i32(G_STAFF_COUNT).wrapping_sub(read_i32(t)).wrapping_sub(1);
    if !(0..0x10).contains(&k) {
        return 0;
    }
    let e = this + tactics_fields::UNDO_SLOTS + k as usize * 0x5c;
    (read_usize(e + undo_slot::IN_USE) != 0 && read_usize(e) == club && read_usize(e + undo_slot::TEAM) as u32 == team) as u32
}

/// Club's row in the tactics table (FN_TACTICS_GET_CLUB_TACTICS_INDEX); −1 without one (duplicate of club_tactics_index).
pub(crate) unsafe fn club_tactics_row(club: usize, team: u32) -> i32 {
    let row: unsafe extern "stdcall" fn(usize, u32) -> i32 = core::mem::transmute(FN_TACTICS_GET_CLUB_TACTICS_INDEX);
    row(club, team)
}

/// Address of dword cell c of tactics row k: [this + 0x601] + 0x91 × k + c.
pub(crate) unsafe fn tactics_cell(this: usize, k: i32, c: usize) -> usize {
    (read_u32(this + tactics_fields::ROWS) as usize).wrapping_add((k as isize * 0x91) as usize).wrapping_add(c)
}

/// The club's selection slot in the tactics table becomes empty (−1) and the stored slots of the same club and team are
/// released. Ret 0xc: `Tactics::clear_selection_slot(club, slot, team)`: slot (0..=19) of the club's line-up in the
/// tactics table (row from `club_tactics_row`, dword at +2 + 4 × slot) becomes −1 and, with stored spaces
/// (`tactics_fields::UNDO_COUNT`), those of the same club and team (16 spaces of 0x5c bytes starting at
/// `tactics_fields::UNDO_SLOTS`: club +0, team `undo_slot::TEAM`, used `undo_slot::IN_USE`) are released
/// (`undo_slot::IN_USE` = 0, `tactics_fields::UNDO_COUNT` − 1). Returns 1; no row, 0. Null club or slot out of range:
/// the error box (`tactics.cpp 936`, `944`) and 0.
/// Original: `Tactics::clear_selection_slot` (0x896e90, tactics.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn clear_selection_slot(this: usize, club: usize, slot: u32, team: u32) -> u32 {
    let v = slot as u8 as i8;
    if club == 0 || !(0..=0x13).contains(&v) {
        show_error_at(TACTICS_CPP, if club == 0 { 0x3a8 } else { 0x3b0 });
        return 0;
    }
    let k = club_tactics_row(club, team);
    if k == -1 {
        return 0;
    }
    covered!("cpq_13 clear slot");
    write_i32(tactics_cell(this, k, 2 + 4 * v as usize), -1); // the place
    if read_u8(this + tactics_fields::UNDO_COUNT) != 0 {
        for e in 0..16 {
            let a = this + tactics_fields::UNDO_SLOTS + 0x5c * e;
            if read_u32(a + undo_slot::IN_USE) != 0 && read_u32(a) as usize == club && read_u32(a + undo_slot::TEAM) == team {
                write_u32(a + undo_slot::IN_USE, 0);
                write_u8(this + tactics_fields::UNDO_COUNT, read_u8(this + tactics_fields::UNDO_COUNT).wrapping_sub(1));
            }
        }
    }
    1
}

/// Stores the taker of a set piece (first or second choice); without a person, clears it and the second choice moves up
/// to the first. Ret 0x14: `Tactics::set_set_piece_taker(club, role, choice, person, team)`: taker `choice` (0..=1) of
/// set piece `role` (0..=4) in the club's tactic row (`club_tactics_row`; dword at +0x5e + 4 × (choice + 2 × role)).
/// With `person` (pointer to the id), writes the id. Without it, the cell becomes −1 and, if it is the first choice,
/// the next one with a taker (> −1) moves up to it and becomes −1. Returns 1; no row, 0. Null club, role or choice out
/// of range: the error box (`tactics.cpp 1541`, `1549`, `1557`) and 0.
/// Original: `Tactics::set_set_piece_taker` (0x897bb0, tactics.cpp, thiscall, ret 0x14).
pub(crate) unsafe extern "thiscall" fn set_set_piece_taker(this: usize, club: usize, role: u32, choice: u32, person: usize, team: u32) -> u32 {
    let (p, e) = (role as u8 as i8, choice as u8 as i8);
    if club == 0 || !(0..=4).contains(&p) || !(0..=1).contains(&e) {
        show_error_at(TACTICS_CPP, if club == 0 { 0x605 } else if !(0..=4).contains(&p) { 0x60d } else { 0x615 });
        return 0;
    }
    let k = club_tactics_row(club, team);
    if k == -1 {
        return 0;
    }
    let cell = |j: i8| tactics_cell(this, k, 0x5e + 4 * (j as i32 + 2 * p as i32) as usize) as *mut i32;
    if person != 0 {
        core::ptr::write_unaligned(cell(e), read_u32(person) as i32);
        return 1;
    }
    covered!("cpq_13 taker cleared");
    core::ptr::write_unaligned(cell(e), -1); // no taker
    if e < 1 {
        let mut j = e + 1;
        while j < 2 {
            let c = core::ptr::read_unaligned(cell(j));
            if c > -1 {
                covered!("cpq_13 taker moves up");
                core::ptr::write_unaligned(cell(e), c);
                core::ptr::write_unaligned(cell(j), -1);
                return 1;
            }
            j += 1;
        }
    }
    1
}

/// the formation record (0x18e3 bytes) in the two tables. Index out of range: the error box (`tactics.cpp 613`) and 0.
/// Original: `formation_record` (0x896570, tactics.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn formation_record(t: usize, f: i16, human: u32) -> usize {
    let primeiras = read_i32(t + tactics_fields::PRESET_TACTIC_COUNT);
    let limit = if human != 0 { primeiras } else { read_i32(t + tactics_fields::CUSTOM_TACTIC_COUNT).wrapping_add(primeiras) };
    let f = f as i32;
    if f < 0 || f >= limit {
        show_error_at(TACTICS_CPP, 0x265);
        return 0;
    }
    if f < primeiras {
        read_usize(t + tactics_fields::PRESET_TACTICS).wrapping_add(f as usize * formation_fields::SIZE)
    } else {
        read_usize(t + tactics_fields::CUSTOM_TACTICS).wrapping_add((f - primeiras) as usize * formation_fields::SIZE)
    }
}

compare_value!(compare_formation_record, formation_record, IDX_FORMATION_RECORD, (f: i16, humano: u32) -> usize);

/// Sets the two extra slots (`tactics_row::PLAYMAKER`, `tactics_row::SECOND_PLAYMAKER`) of the club's row. Ret 0x10:
/// the two extra slots (`tactics_row::PLAYMAKER` and `tactics_row::SECOND_PLAYMAKER`) of the row of `club` in the
/// tactics table (`FN_TACTICS_GET_CLUB_TACTICS_INDEX` with `human`; no row, 0): with `person`, `*person` goes into slot
/// `which` 0/1; without it, the slot becomes −1 and, for slot 0, slot 1 moves down to 0 and becomes −1. Returns 1. Null
/// `club` or `which` out of range: the error box (`tactics.cpp 1653`, `1661`) and 0.
/// Original: `extra_tactic_slot` (0x897ee0, tactics.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn extra_tactic_slot(t: usize, club: usize, which: i8, person: *const u32, human: u32) -> u32 {
    if club == 0 || !(0..=1).contains(&which) {
        show_error_at(TACTICS_CPP, if club == 0 { 0x675 } else { 0x67d });
        return 0;
    }
    let tactics_row: unsafe extern "stdcall" fn(usize, u32) -> i32 = core::mem::transmute(FN_TACTICS_GET_CLUB_TACTICS_INDEX);
    let l = tactics_row(club, human);
    if l == -1 {
        return 0;
    }
    let row = table_row(t, l);
    let home = (row + tactics_row::PLAYMAKER + 4 * which as usize) as *mut u32;
    if !person.is_null() {
        covered!("extra slot saved");
        core::ptr::write_unaligned(home, *person);
        return 1;
    }
    covered!("extra slot deleted");
    core::ptr::write_unaligned(home, u32::MAX);
    if which == 0 {
        let second = read_u32(row + tactics_row::SECOND_PLAYMAKER);
        write_u32(row + tactics_row::PLAYMAKER, second);
        write_u32(row + tactics_row::SECOND_PLAYMAKER, u32::MAX);
    }
    1
}

/// Returns the club's tactic: for a human club (without +0x9a01 or with holiday option 2), the slot for the team and
/// the manager's active block; otherwise, by the index in the club row, the preset block (below the preset count) or
/// the club's own. Ret 8: `Tactics::get_club_tactic(club, team)`, from the formation of each match
/// (`exe::match_man_choose_computer_tactic`), from the player's weaknesses (`staff_get_player_weakness_flags`), from
/// the media and from the screens. A human club (`exe::human_manager_is_human_club` with 1, 1) whose manager
/// (`.manager()`) does not have +0x9a01 (`exe::human_manager_is_on_holiday`) or has holiday option 2
/// (`exe::human_manager_get_holiday_option`): the slot for the team (`exe::human_manager_select_tactic_slot`) and his
/// active block (`exe::human_manager_get_active_tactic`). For the others, the index (signed word) in the club's row (id
/// × 0x91 in `tactics_fields::ROWS`): below the count of preset tactics (`tactics_fields::PRESET_TACTIC_COUNT`) the
/// preset block (`tactics_fields::PRESET_TACTICS`), otherwise its own (`tactics_fields::CUSTOM_TACTICS`, index −
/// count); blocks of `formation_fields::SIZE` (0x18e3) bytes. Null club: the error box (`tactics.cpp 639`) and 0.
/// Original: `Tactics::get_club_tactic` (0x896660, tactics.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn get_club_tactic(this: usize, club: usize, team: u32) -> usize {
    let club = Club(club);
    if club.is_null() {
        show_error_at(TACTICS_CPP, 0x27f);
        return 0;
    }
    if exe::human_manager_is_human_club(club, 1, (1) as u32, (0) as u32, 0) != 0 {
        let manager = read_usize(G_HUMAN_MANAGER);
        if exe::human_manager_is_on_holiday(manager, club.manager().addr()) == 0 || exe::human_manager_get_holiday_option(manager, 2, club.manager().addr()) != 0 {
            covered!("cpx_8 human tactic");
            exe::human_manager_select_tactic_slot(manager, (team) as i32, club, club.manager().addr()); // cpx8: the slot by team
            return exe::human_manager_get_active_tactic(manager, club.manager().addr());
        }
    }
    let id = read_i32(club.addr());
    let index = read_i16(read_usize(this + tactics_fields::ROWS).wrapping_add(id.wrapping_mul(0x91) as usize)) as i32;
    let prontas = read_i32(this + tactics_fields::PRESET_TACTIC_COUNT);
    if index < prontas { // cpx8: preset or own tactic
        covered!("cpx_8 preset tactic");
        read_usize(this + tactics_fields::PRESET_TACTICS).wrapping_add(index.wrapping_mul(formation_fields::SIZE as i32) as usize) // cpx8: o bloco pronto
    } else {
        covered!("cpx_8 own tactic");
        read_usize(this + tactics_fields::CUSTOM_TACTICS).wrapping_add(index.wrapping_sub(prontas).wrapping_mul(formation_fields::SIZE as i32) as usize) // cpx8: the own block
    }
}

/// Returns the club's selection slot (0..19) holding the player, or 0xff. Ret 0xc: the slot (0..19) of the club's
/// line-up where the person is: the club's tactic row (`FN_TACTICS_GET_CLUB_TACTICS_INDEX` with `team`; -1 returns 0)
/// and the 20 slots (dwords at `tactics_fields::ROWS` + row × 0x91 + 2) compared with the id; not there: 0xff. Null
/// club or person: the error box (`tactics.cpp 1162`, `1170`) and 0.
/// Original: `Tactics::find_selection_slot` (0x8972c0, tactics.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn find_selection_slot(tactic: usize, club: usize, person: *const i32, team: u32) -> u8 {
    if club == 0 || person.is_null() {
        show_error_at(TACTICS_CPP, if club == 0 { 0x48a } else { 0x492 });
        return 0;
    }
    let row: unsafe extern "stdcall" fn(usize, u32) -> i32 = core::mem::transmute(FN_TACTICS_GET_CLUB_TACTICS_INDEX);
    let k = row(club, team);
    if k == -1 {
        return 0;
    }
    let id = *person;
    let slots = read_usize(tactic + tactics_fields::ROWS).wrapping_add((k as usize).wrapping_mul(0x91) + 2);
    match (0..20).find(|&i| read_i32(slots + 4 * i) == id) {
        Some(i) => i as u8,
        None => 0xff,
    }
}

/// Stores the person in slot 0..19 of the club's row (`FN_TACTICS_GET_CLUB_TACTICS_INDEX`) and clears the club's
/// pending instructions. Ret 0x10: writes `*person` into slot `slot` 0..19 of the row of `club`
/// (`FN_TACTICS_GET_CLUB_TACTICS_INDEX` with `human`; no row, 0) and deletes, among the 16 pending instructions
/// (`tactics_fields::UNDO_SLOTS`, 0x5c bytes: club, human `undo_slot::TEAM`, active `undo_slot::IN_USE`), the active
/// ones of that club and `human`, decrementing counter `tactics_fields::UNDO_COUNT`. Returns 1. Null `club` or
/// `person`, slot out of range: the error box (`tactics.cpp 789` the club, `797` the slot, `805` the person) and 0.
/// Original: `set_tactic_slot` (0x896a90, tactics.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn set_tactic_slot(t: usize, club: usize, slot: i8, person: *const u32, human: u32) -> u32 {
    if club == 0 || !(0..=19).contains(&slot) || person.is_null() {
        show_error_at(TACTICS_CPP, if club == 0 { 0x315 } else if !(0..=19).contains(&slot) { 0x31d } else { 0x325 });
        return 0;
    }
    let tactics_row: unsafe extern "stdcall" fn(usize, u32) -> i32 = core::mem::transmute(FN_TACTICS_GET_CLUB_TACTICS_INDEX);
    let l = tactics_row(club, human);
    if l == -1 {
        return 0;
    }
    write_u32(table_row(t, l) + 2 + 4 * slot as usize, *person);
    let pendentes = (t + tactics_fields::UNDO_COUNT) as *mut u8;
    if *pendentes != 0 {
        for k in 0..16 {
            let e = t + tactics_fields::UNDO_SLOTS + 0x5c * k;
            let active = (e + undo_slot::IN_USE) as *mut u32;
            if *active != 0 && *(e as *const usize) == club && *((e + undo_slot::TEAM) as *const u32) == human {
                *active = 0;
                *pendentes = (*pendentes).wrapping_sub(1);
            }
        }
    }
    1
}

/// Returns the slot's person; without a record, or from another nation in a national side, the slot becomes −1. Ret
/// 0xc: the person (in `G_STAFF_TABLE`, 0x6e bytes) of slot `slot` 0..19 of the row of `club`; 0 with no row or an
/// empty (negative) slot. A slot with a person without a player sheet (`.player()`), or, in a national side
/// (`exe::database_is_national_team`), a person without a nation (`.national_job()`) or from another nation (+0x53,
/// read as `.three_letter_name()`): the slot becomes −1 and returns 0. Null `club` or slot out of range: the error box
/// (`tactics.cpp 721`, `729`) and 0.
/// Original: `tactic_slot_person` (0x8968f0, tactics.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn tactic_slot_person(t: usize, club: usize, slot: i8, human: u32) -> usize {
    let club = Club(club);
    if club.is_null() || !(0..=19).contains(&slot) {
        show_error_at(TACTICS_CPP, if club.is_null() { 0x2d1 } else { 0x2d9 });
        return 0;
    }
    let tactics_row: unsafe extern "stdcall" fn(usize, u32) -> i32 = core::mem::transmute(FN_TACTICS_GET_CLUB_TACTICS_INDEX);
    let l = tactics_row(club.addr(), human);
    if l == -1 {
        return 0;
    }
    let home = (table_row(t, l) + 2 + 4 * slot as usize) as *mut i32;
    let id = core::ptr::read_unaligned(home);
    if id <= -1 {
        return 0;
    }
    let persons = read_usize(G_STAFF_TABLE);
    let p = Staff(persons.wrapping_add((id as usize).wrapping_mul(staff::SIZE)));
    if p.player().is_null() {
        core::ptr::write_unaligned(home, -1);
        return 0;
    }
    if exe::database_is_national_team(club) != 0 {
        let national = p.national_job();
        if national.is_null() || national.nation() != club.nation() {
            core::ptr::write_unaligned(home, -1);
            return 0;
        }
    }
    p.addr()
}

/// stores the formation in the club row. Null club or formation out of range: the error box (`tactics.cpp 677`, `685`)
/// and 0.
/// Original: `set_tactic_formation` (0x8967d0, tactics.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn set_tactic_formation(t: usize, club: usize, formation: i16, human: u32) -> u32 {
    let limit = read_i32(t + tactics_fields::PRESET_TACTIC_COUNT)
        .wrapping_add(read_i32(t + tactics_fields::CUSTOM_TACTIC_COUNT))
        .wrapping_sub(1);
    if club == 0 || formation < 0 || formation as i32 > limit {
        show_error_at(TACTICS_CPP, if club == 0 { 0x2a5 } else { 0x2ad });
        return 0;
    }
    let tactics_row: unsafe extern "stdcall" fn(usize, u32) -> i32 = core::mem::transmute(FN_TACTICS_GET_CLUB_TACTICS_INDEX);
    let l = tactics_row(club, human);
    if l == -1 {
        return 0;
    }
    write_i16(table_row(t, l), formation);
    1
}

/// Rule: the tactics store is built once at the start of a game: the 28 formations the AI clubs use and the 17 preset
/// formations come from the CM3_TACTICS files (or from the saved game), and each club and human manager gets an empty
/// selection row.
///
/// `Tactics::Tactics(saved)`: the CD check (`tactics_check_cd`); the 16 undo slots (`tactics_fields::UNDO_SLOTS`, 0x5c
/// bytes each) get their dword +8 zeroed and `tactics_fields::UNDO_COUNT` = 0. With `saved` (the saved game's path) and
/// the tactics loaded from it (0x8985c0: push saved; ecx = this -> thiscall, ret 4; nonzero), that is all. Otherwise:
/// `tactics_fields::CUSTOM_TACTIC_COUNT` = 28 and `tactics_fields::CUSTOM_TACTICS` = a new array of 28 formations
/// (`new_formation_array`); each file of `CUSTOM_TACTIC_FILES` in turn: while fewer than the count are loaded, it is
/// loaded into the next slot (`load_tactic_file`) and counts when the load succeeds; with the count already reached,
/// the file's error box (`show_error_at` with tactics.cpp, its line); at the end, fewer than the count loaded: the box at
/// line 0x92. The same with `tactics_fields::PRESET_TACTIC_COUNT` = 17, `tactics_fields::PRESET_TACTICS` and
/// `PRESET_TACTIC_FILES` (end box at line 0xb4), each loaded preset getting its display name copied over its name (+0).
/// Then `tactics_fields::ROW_COUNT` = `G_CLUB_COUNT` + 32 rows of 0x91 bytes (`tactics_fields::ROWS`,
/// `exe::crt_malloc`; out of memory: the box at line 0xc3 and return), each 0, 0 and then 0x8f bytes of 0xff (no
/// selection, captain, playmakers, set piece or shoot-out takers); the per-tactic statistics (`tactics_fields::
/// TACTIC_STATS`, +4 = 28 + 17 records of 0x28 bytes, `exe::crt_operator_new`; out of memory: the box at line 0xe2 and
/// return), each zeroed with its index in the first word; and the 9 constants `TACTICS_CONSTANTS` at +0xc..+0x2c.
/// Returns this.
/// Original: `Tactics::Tactics` (0x893dc0, tactics.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn construct_tactics(this: usize, saved: usize) -> usize {
    tactics_check_cd();
    for k in 0..0x10 {
        write_u32(this + tactics_fields::UNDO_SLOTS + 8 + 0x5c * k, 0);
    }
    write_u8(this + tactics_fields::UNDO_COUNT, 0);
    if saved != 0 && exe::tactics_read_from_save(this, saved) != 0 {
        covered!("gra_23 tactics from the saved game");
        return this;
    }
    covered!("gra_23 tactics from the files");
    write_u32(this + tactics_fields::CUSTOM_TACTIC_COUNT, 0x1c);
    write_usize(this + tactics_fields::CUSTOM_TACTICS, new_formation_array(0x1c));
    let mut loaded: i32 = 0;
    for &(file, line) in CUSTOM_TACTIC_FILES.iter() {
        if loaded < read_i32(this + tactics_fields::CUSTOM_TACTIC_COUNT) {
            let slot = read_usize(this + tactics_fields::CUSTOM_TACTICS) + loaded as usize * formation_fields::SIZE;
            if load_tactic_file(slot, file) != 0 {
                loaded += 1; // gra23: a loaded AI formation
            }
        } else {
            show_error_at(0xa8b908, line);
        }
    }
    if loaded < read_i32(this + tactics_fields::CUSTOM_TACTIC_COUNT) {
        show_error_at(0xa8b908, 0x92);
    }
    write_u32(this + tactics_fields::PRESET_TACTIC_COUNT, 0x11);
    write_usize(this + tactics_fields::PRESET_TACTICS, new_formation_array(0x11));
    let mut loaded: i32 = 0;
    for &(file, name, line) in PRESET_TACTIC_FILES.iter() {
        if loaded < read_i32(this + tactics_fields::PRESET_TACTIC_COUNT) {
            let slot = read_usize(this + tactics_fields::PRESET_TACTICS) + loaded as usize * formation_fields::SIZE;
            if load_tactic_file(slot, file) != 0 {
                let mut b = 0;
                loop {
                    let ch = read_u8(name + b);
                    write_u8(slot + b, ch); // gra23: the preset's display name (inline strcpy, the zero included)
                    if ch == 0 {
                        break;
                    }
                    b += 1;
                }
                loaded += 1;
            }
        } else {
            show_error_at(0xa8b908, line);
        }
    }
    if loaded < read_i32(this + tactics_fields::PRESET_TACTIC_COUNT) {
        show_error_at(0xa8b908, 0xb4);
    }
    let rows = read_i32(G_CLUB_COUNT).wrapping_add(0x20);
    write_i32(this + tactics_fields::ROW_COUNT, rows);
    let r = exe::crt_malloc((rows as u32).wrapping_mul(0x91));
    write_usize(this + tactics_fields::ROWS, r);
    if r == 0 {
        show_error_at(0xa8b908, 0xc3);
        return this;
    }
    for k in 0..rows.max(0) as usize {
        let row = r + k * 0x91;
        write_u16(row, 0);
        for b in 2..0x91 {
            write_u8(row + b, 0xff); // gra23: an empty selection row
        }
    }
    let n = read_i32(this + tactics_fields::CUSTOM_TACTIC_COUNT).wrapping_add(read_i32(this + tactics_fields::PRESET_TACTIC_COUNT));
    write_i32(this + 4, n);
    let s = exe::crt_operator_new((n as u32).wrapping_mul(0x28));
    write_usize(this + tactics_fields::TACTIC_STATS, s);
    if s == 0 {
        show_error_at(0xa8b908, 0xe2);
        return this;
    }
    for k in 0..n.max(0) as usize {
        for b in (0..0x28).step_by(4) {
            write_u32(s + k * 0x28 + b, 0);
        }
        write_u16(s + k * 0x28, k as u16);
    }
    for (k, &c) in TACTICS_CONSTANTS.iter().enumerate() {
        write_u32(this + 0xc + 4 * k, c);
    }
    this
}

/// Comparer for `construct_tactics`. With a saved game only the original runs (the save is read once). In a new game
/// the original builds the real store and the copy builds a second one in a scratch object; the counts, the loaded
/// formations (`tactic_block_bytes`), the rows, the statistics, the undo slots and the constants must be equal; the
/// copy's arrays are then freed (the formations with their destructor, as `delete[]`).
pub(crate) unsafe extern "thiscall" fn compare_construct_tactics(this: usize, saved: usize) -> usize {
    let r = original_fn::<unsafe extern "thiscall" fn(usize, usize) -> usize>(IDX_CONSTRUCT_TACTICS)(this, saved);
    if saved != 0 {
        return r;
    }
    let scratch = vec![0u8; 0x609];
    let c = scratch.as_ptr() as usize;
    let rc = construct_tactics(c, 0);
    let summary = |t: usize| -> Vec<u8> {
        let mut v = Vec::new();
        let custom = read_i32(t + tactics_fields::CUSTOM_TACTIC_COUNT);
        let preset = read_i32(t + tactics_fields::PRESET_TACTIC_COUNT);
        let rows = read_i32(t + tactics_fields::ROW_COUNT);
        let stats = read_i32(t + 4);
        for x in [custom, preset, rows, stats] {
            v.extend_from_slice(&x.to_le_bytes());
        }
        v.extend((0xc..0x30).map(|b| read_u8(t + b)));
        for k in 0..0x10 {
            v.extend_from_slice(&read_u32(t + tactics_fields::UNDO_SLOTS + 8 + 0x5c * k).to_le_bytes());
        }
        v.push(read_u8(t + tactics_fields::UNDO_COUNT));
        for (arr, n) in [(read_usize(t + tactics_fields::CUSTOM_TACTICS), custom), (read_usize(t + tactics_fields::PRESET_TACTICS), preset)] {
            if arr != 0 {
                for k in 0..n.max(0) as usize {
                    v.extend(tactic_block_bytes(arr + k * formation_fields::SIZE));
                }
            }
        }
        let rw = read_usize(t + tactics_fields::ROWS);
        if rw != 0 {
            v.extend((0..rows.max(0) as usize * 0x91).map(|b| read_u8(rw + b)));
        }
        let st = read_usize(t + tactics_fields::TACTIC_STATS);
        if st != 0 {
            v.extend((0..stats.max(0) as usize * 0x28).map(|b| read_u8(st + b)));
        }
        v
    };
    let (mo, mr) = (summary(this), summary(c));
    for (field, count) in [(tactics_fields::CUSTOM_TACTICS, tactics_fields::CUSTOM_TACTIC_COUNT), (tactics_fields::PRESET_TACTICS, tactics_fields::PRESET_TACTIC_COUNT)] {
        let a = read_usize(c + field);
        if a != 0 {
            exe::crt_vector_destructor_iterator(a, formation_fields::SIZE as u32, read_u32(c + count), 0x5a53c0);
            exe::crt_operator_delete(a - 4);
        }
    }
    if read_usize(c + tactics_fields::ROWS) != 0 {
        exe::crt_free(read_usize(c + tactics_fields::ROWS));
    }
    if read_usize(c + tactics_fields::TACTIC_STATS) != 0 {
        exe::crt_operator_delete(read_usize(c + tactics_fields::TACTIC_STATS));
    }
    let first = mo.iter().zip(mr.iter()).position(|(a, b)| a != b);
    SCOREBOARD.record(r == this && rc == c && mo == mr, || format!("construct_tactics({:#x}): {} and {} bytes compared, first different at {:?}", this, mo.len(), mr.len(), first));
    r
}

/// The CD check of the tactics store: among the drives (GetLogicalDriveStringsA, 200 bytes) the first CD drive
/// (GetDriveTypeA = 5, always asked) holding "<root>cm0102.exe" (`exe::file_find_first`; on the others the search is
/// closed, `exe::file_find_close`); none: the "Insert CD" box (langlib_sprintf of 0x987df4 and 0x987dc4, the box with
/// 1) and again, forever, in the original. Corrected (Lucas, 15/12/2026): the Rust version never asks for the CD, so
/// every copy takes the path of the portable copy (cm0102-1080), where the drive type's `jne` is a `nop` and the found
/// test a `xor`: the first drive counts and is "found".
pub(crate) unsafe fn tactics_check_cd() {
    let drives: unsafe extern "system" fn(u32, *mut u8) -> u32 = core::mem::transmute(read_usize(0x9670f8));
    let kind: unsafe extern "system" fn(usize) -> u32 = core::mem::transmute(read_usize(0x967100));
    let format: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_CRT_SPRINTF);
    let text: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_LANGLIB_SPRINTF);
    // correction decided by Lucas on 15/12/2026: the Rust version never asks for the CD; every copy takes the portable path
    // (cm0102-1080: the drive type's jump at 0x893e25 is a nop, the found test at 0x893e67 a xor)
    let (any_drive, always_found) = (true, true);
    loop {
        // simplification: the buffer starts zeroed; the original would only read garbage with more than 200 bytes of drives
        let mut list = [0u8; 0x100];
        if drives(200, list.as_mut_ptr()) != 0 && list[0] != 0 {
            let mut i = 0usize;
            loop {
                let root = list.as_ptr() as usize + i;
                let t = kind(root);
                if any_drive || t == 5 {
                    let (mut name, mut found) = ([0u8; 0x104], [0u8; 0x114]);
                    let nm = name.as_mut_ptr() as usize;
                    format(nm, 0x987e00, root, 0x63u32, 0x6du32, 0x30u32, 0x31u32, 0x30u32, 0x32u32, 0x2eu32, 0x65u32, 0x78u32, 0x65u32);
                    let f = found.as_mut_ptr() as usize;
                    if exe::file_find_first(nm, f, 0) == 0 || always_found {
                        return;
                    }
                    exe::file_find_close(f);
                }
                // simplification: the original walks with an i8 (steps of 4): it would only pass 127 with more than 32 drives
                i += 4;
                if list[i] == 0 {
                    break;
                }
            }
        }
        let (mut title, mut msg) = ([0u8; 0x100], [0u8; 0x100]);
        text(title.as_mut_ptr() as usize, 0x987df4);
        text(msg.as_mut_ptr() as usize, 0x987dc4);
        exe::gui_show_message_box(title.as_ptr() as usize, msg.as_ptr() as usize, 1);
    }
}

/// A new array of `n` formations of `formation_fields::SIZE` bytes, as `new Formation[n]` does: `exe::crt_operator_new`(4
/// + n × size) with the count in the first dword and the constructor 0x5b27c0 run on each
/// (`exe::crt_vector_constructor_iterator`, destructor 0x5a53c0); out of memory, 0.
pub(crate) unsafe fn new_formation_array(n: u32) -> usize {
    let p = exe::crt_operator_new(n.wrapping_mul(formation_fields::SIZE as u32).wrapping_add(4));
    if p == 0 {
        return 0;
    }
    write_u32(p, n);
    exe::crt_vector_constructor_iterator(p + 4, formation_fields::SIZE as u32, n, 0x5b27c0, 0x5a53c0);
    p + 4
}

/// Loads CM3_TACTICS\`file` into formation `slot` (`exe::utils_build_file_path`(0x9ccae4 "CM3_TACTICS", file), cdecl;
/// `Formation::load_from_disk`(path, 0, 1) 0x5b5d10: 3 pushes; ecx = the slot -> thiscall: not quiet, obfuscated).
pub(crate) unsafe fn load_tactic_file(slot: usize, file: usize) -> u32 {
    exe::formation_load_from_disk(slot, exe::utils_build_file_path(0x9ccae4, file), 0, 1)
}

/// The bytes of a loaded formation that the comparer looks at: the name (+0, up to its zero) and the fields
/// `Formation::load_from_disk` writes (password, creator, positions, display order, coordinates, flags, marking types,
/// the position lookup, the mask and flags at +0x187b..+0x188b and the player instructions), not the padding the
/// allocation leaves.
pub(crate) unsafe fn tactic_block_bytes(f: usize) -> Vec<u8> {
    let mut v = Vec::new();
    let mut k = 0;
    while k < 0x33 && read_u8(f + k) != 0 {
        v.push(read_u8(f + k));
        k += 1;
    }
    for &(o, n) in &[(0x33usize, 0x32usize), (0x65, 200), (0x12d, 0x16), (0x143, 0xb), (0x14e, 0x16), (0x164, 0x420), (0x584, 4), (0x5b4, 0xb), (0x5eb, 0x1290), (0x187b, 0x10), (0x188b, 0x58)] {
        v.extend((0..n).map(|b| read_u8(f + o + b)));
    }
    v
}

/// Row `linha` of the tactics table of object `t` ([t+0x601], 0x91 bytes per row: the formation
/// word and 20 slots of 4 bytes from +2).
pub(crate) unsafe fn table_row(t: usize, row: i32) -> usize {
    read_usize(t + tactics_fields::ROWS).wrapping_add((row as usize).wrapping_mul(0x91))
}

/// The regions the three can touch: the club's row in the table (if any) and the pending
/// instructions with the counter (+0x30..+0x5f1).
pub(crate) unsafe fn table_regions(t: usize, club: usize, human: u32) -> Vec<(usize, usize)> {
    let mut r = vec![(t + tactics_fields::UNDO_SLOTS, 0x5c1)];
    if club != 0 {
        let tactics_row: unsafe extern "stdcall" fn(usize, u32) -> i32 = core::mem::transmute(FN_TACTICS_GET_CLUB_TACTICS_INDEX);
        let l = tactics_row(club, human);
        if l != -1 {
            r.push((table_row(t, l), 0x91));
        }
    }
    r
}

/// The 28 formation files of `tactics_fields::CUSTOM_TACTICS`, in load order: the name in CM3_TACTICS (a string of the
/// exe) and the source line of its error box. (442_wide.pct is loaded twice, as in the original.)
pub(crate) const CUSTOM_TACTIC_FILES: [(usize, u32); 28] = [
    (0xa8b934, 0x71), // 352_v1.pct
    (0xa8b8fc, 0x72), // 442_v1.pct
    (0xa8b8f0, 0x73), // 532_v1.pct
    (0xa8b8e4, 0x74), // 442_v4.pct
    (0xa8b8d8, 0x75), // 532_v2.pct
    (0xa8b8cc, 0x76), // 532_v3.pct
    (0xa8b8c0, 0x77), // 532_v4.pct
    (0xa8b8b4, 0x78), // 352_v2.pct
    (0xa8b8a8, 0x79), // 532_v5.pct
    (0xa8b89c, 0x7a), // 532_v6.pct
    (0xa8b890, 0x7b), // 532_v7.pct
    (0xa8b884, 0x7c), // 532_v9.pct
    (0xa8b878, 0x7d), // 442_v8.pct
    (0xa8b868, 0x7e), // sweeper_v1.pct
    (0xa8b858, 0x7f), // 442_push.pct
    (0xa8b840, 0x80), // defensive_counter.pct
    (0xa8b834, 0x81), // 4312_v1.pct
    (0xa8b828, 0x82), // 424_v1.pct
    (0xa8b81c, 0x83), // 442_v10.pct
    (0xa8b80c, 0x84), // 442_wide.pct
    (0xa8b800, 0x85), // 4132.pct
    (0xa8b7f0, 0x87), // 343_default.pct
    (0xa8b7e0, 0x88), // 451_default.pct
    (0xa8b80c, 0x89), // 442_wide.pct
    (0xa8b7cc, 0x8a), // sweeper_default.pct
    (0xa8b7b8, 0x8b), // 451_defensive.pct
    (0xa8b7a4, 0x8c), // 343_defensive.pct
    (0xa8b794, 0x8d), // 451_norway.pct
];

/// The 17 formation files of `tactics_fields::PRESET_TACTICS`, in load order: the file, the display name copied over
/// the loaded name (strings of the exe) and the source line of its error box.
pub(crate) const PRESET_TACTIC_FILES: [(usize, usize, u32); 17] = [
    (0xa8b784, 0xa782b0, 0x9d), // 442_default.pct, "4-4-2"
    (0xa8b768, 0xa8b758, 0x9e), // 442_defensive_default.pct, "4-4-2 Defensive"
    (0xa8b858, 0xa8b748, 0x9f), // 442_push.pct, "4-4-2 Attacking"
    (0xa8b730, 0xa8b720, 0xa0), // 442_diamond_default.pct, "4-4-2 Diamond"
    (0xa8b7f0, 0xa1594c, 0xa1), // 343_default.pct, "3-4-3"
    (0xa8b710, 0xa78298, 0xa2), // 352_default.pct, "3-5-2"
    (0xa8b6f4, 0xa8b6e4, 0xa3), // 352_defensive_default.pct, "3-5-2 Defensive"
    (0xa8b6c8, 0xa1593c, 0xa4), // 352_attacking_default.pct, "3-5-2 Attacking"
    (0xa8b6b4, 0xa7828c, 0xa5), // 41212_default.pct, "4-1-2-1-2"
    (0xa8b6a4, 0xa782a0, 0xa6), // 424_default.pct, "4-2-4"
    (0xa8b694, 0xa782a8, 0xa7), // 433_default.pct, "4-3-3"
    (0xa8b7e0, 0xa78284, 0xa8), // 451_default.pct, "4-5-1"
    (0xa8b684, 0xa782b8, 0xa9), // 532_default.pct, "5-3-2"
    (0xa8b668, 0xa8b658, 0xaa), // 532_defensive_default.pct, "5-3-2 Defensive"
    (0xa8b63c, 0xa8b62c, 0xab), // 532_attacking_default.pct, "5-3-2 Attacking"
    (0xa8b7cc, 0x9b75dc, 0xac), // sweeper_default.pct, "Sweeper"
    (0xa8b800, 0xa8b624, 0xad), // 4132.pct, "4-1-3-2"
];

/// The 9 dwords the tactics store writes at +0xc..+0x2c (constants of the original, meaning unknown).
pub(crate) const TACTICS_CONSTANTS: [u32; 9] = [0x280e8a89, 0x280e8b81, 0x281b06c1, 0x381506c1, 0x2a2a06c1, 0x281b2381, 0x288a26c1, 0x101f06c1, 0x381b0381];

/// Writes the tactics store into the saved game: without a save the error box (line 0x96c) and 0; the "tactics.dat"
/// item (missing: line 0x974 and 0); the custom tactic count and blocks (0x18e3 bytes), the preset count and blocks,
/// the club row count and rows (0x91 bytes), the statistics count (+4) and records (0x28 bytes from `[+0]`) and the
/// ten default values from +8; closes the item and returns 1. A short write shows the box (lines 0x97b to 0x9bb),
/// closes the item and returns 0.
/// Original: `Tactics::write_to_save` (0x8995d0, tactics.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn tactics_write_to_save(this: usize, save: usize) -> u32 {
    use tactics_fields as f;
    if save == 0 {
        show_error_at(TACTICS_SOURCE, 0x96c);
        return 0;
    }
    let mut z = zip_open_item(save, 0xa8b940); // "tactics.dat"
    if z == 0 {
        show_error_at(TACTICS_SOURCE, 0x974);
        return 0;
    }
    covered!("sx20_9 save tactics");
    let parts: [(usize, u32, u32, u32); 9] = [
        (this + f::CUSTOM_TACTIC_COUNT, 4, 1, 0x97b),
        (read_usize(this + f::CUSTOM_TACTICS), TACTIC_BLOCK_SIZE, read_u32(this + f::CUSTOM_TACTIC_COUNT), 0x983),
        (this + f::PRESET_TACTIC_COUNT, 4, 1, 0x98b),
        (read_usize(this + f::PRESET_TACTICS), TACTIC_BLOCK_SIZE, read_u32(this + f::PRESET_TACTIC_COUNT), 0x993),
        (this + f::ROW_COUNT, 4, 1, 0x99b),
        (read_usize(this + f::ROWS), TACTICS_ROW_SIZE, read_u32(this + f::ROW_COUNT), 0x9a3), // sx20_9: the club rows
        (this + 4, 4, 1, 0x9ab), // the statistics count
        (read_usize(this + f::TACTIC_STATS), TACTIC_STATS_SIZE, read_u32(this + 4), 0x9b3),
        (this + 8, 4, 10, 0x9bb), // the ten default values
    ];
    for (data, size, count, line) in parts {
        if zip_write(data, size, count, z) != count {
            show_error_at(TACTICS_SOURCE, line);
            zip_close(&mut z);
            return 0;
        }
    }
    zip_close(&mut z);
    1
}

/// Frees the tactics store: the custom and preset tactic blocks (`tactics_free_blocks`), the club rows (`free`) and
/// the per-tactic statistics (`delete`), each with its pointer and count cleared.
/// Original: `Tactics::free_data` (0x8961e0, tactics.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn tactics_free_data(this: usize) {
    use tactics_fields as f;
    tactics_free_blocks(this, f::CUSTOM_TACTICS, f::CUSTOM_TACTIC_COUNT);
    tactics_free_blocks(this, f::PRESET_TACTICS, f::PRESET_TACTIC_COUNT);
    if read_usize(this + f::ROWS) != 0 {
        exe::crt_free(read_usize(this + f::ROWS));
        write_usize(this + f::ROWS, 0);
        write_usize(this + f::ROW_COUNT, 0);
    }
    covered!("sx20_9 tactics freed");
    if read_usize(this + f::TACTIC_STATS) != 0 {
        exe::crt_operator_delete(read_usize(this + f::TACTIC_STATS));
        write_usize(this + f::TACTIC_STATS, 0);
        write_usize(this + 4, 0); // the statistics count
    }
}

/// Comparer for `tactics_write_to_save`.
pub(crate) unsafe extern "thiscall" fn compare_tactics_write_to_save(this: usize, save: usize) -> u32 {
    // simplification: writes into the save container (cannot run twice); the copy is proven by the save proof
    original_fn::<unsafe extern "thiscall" fn(usize, usize) -> u32>(IDX_TACTICS_WRITE_TO_SAVE)(this, save)
}

/// Comparer for `tactics_free_data`.
pub(crate) unsafe extern "thiscall" fn compare_tactics_free_data(this: usize) {
    // simplification: frees memory (cannot run twice)
    original_fn::<unsafe extern "thiscall" fn(usize)>(IDX_TACTICS_FREE_DATA)(this)
}

/// Frees an array of tactic blocks built with `new[]` (the `eh vector destructor iterator` with the empty 0x5a53c0
/// over the count stored just before it, then `delete` of the allocation) and clears the pointer and its count.
pub(crate) unsafe fn tactics_free_blocks(this: usize, blocks: usize, count: usize) {
    let p = read_usize(this + blocks);
    if p == 0 {
        return;
    }
    exe::crt_vector_destructor_iterator(p, TACTIC_BLOCK_SIZE, read_u32(p - 4), 0x5a53c0usize);
    exe::crt_operator_delete(p - 4);
    write_usize(this + blocks, 0);
    write_usize(this + count, 0);
}

/// tactics.cpp, the source path of the error boxes.
pub(crate) const TACTICS_SOURCE: usize = 0xa8b908;

/// The size of a tactic block (`tactics_fields::CUSTOM_TACTICS`, `PRESET_TACTICS`), of a club tactics row and of a
/// per-tactic statistics record.
pub(crate) const TACTIC_BLOCK_SIZE: u32 = 0x18e3;

pub(crate) const TACTICS_ROW_SIZE: u32 = 0x91;

pub(crate) const TACTIC_STATS_SIZE: u32 = 0x28;

/// Stores the selection slot (-1 to 19) of the player who takes shoot-out kick `kick` (0 to 10) in the club's
/// tactics row (`Tactics::get_club_tactics_index` with `human_slot`) and returns 1; no club, a kick or slot out of
/// range show the error box (lines 0x6d4, 0x6dc, 0x6e4) and return 0; a club without a row returns 0.
/// Original: `Tactics::set_shootout_taker_slot` (0x898150, tactics.cpp, thiscall, ret 0x10).
pub(crate) unsafe extern "thiscall" fn tactics_set_shootout_taker_slot(this: usize, club: usize, kick: i8, slot: i8, human_slot: u32) -> u32 {
    if club == 0 {
        show_error_at(0xa8b908, 0x6d4); // tactics.cpp
        return 0;
    }
    if !(0..=10).contains(&kick) {
        show_error_at(0xa8b908, 0x6dc); // tactics.cpp
        return 0;
    }
    if !(-1..=19).contains(&slot) {
        show_error_at(0xa8b908, 0x6e4); // tactics.cpp
        return 0;
    }
    let row = exe::tactics_get_club_tactics_index(this, club, human_slot);
    if row == -1 {
        return 0;
    }
    let at = read_usize(this + tactics_fields::ROWS).wrapping_add((row as usize).wrapping_mul(TACTICS_ROW_BYTES));
    write_i8(at + TACTICS_ROW_SHOOTOUT_TAKERS + kick as usize, slot); // sx20_15: the taker's slot
    1
}

/// Comparer for `tactics_set_shootout_taker_slot`: side by side over the club's tactics row.
pub(crate) unsafe extern "thiscall" fn compare_tactics_set_shootout_taker_slot(this: usize, club: usize, kick: i8, slot: i8, human_slot: u32) -> u32 {
    let original = original_fn::<unsafe extern "thiscall" fn(usize, usize, i8, i8, u32) -> u32>(IDX_TACTICS_SET_SHOOTOUT_TAKER_SLOT);
    if club == 0 || !(0..=10).contains(&kick) || !(-1..=19).contains(&slot) {
        return original(this, club, kick, slot, human_slot); // the error box: once
    }
    let row = exe::tactics_get_club_tactics_index(this, club, human_slot);
    if row == -1 {
        return original(this, club, kick, slot, human_slot);
    }
    let at = read_usize(this + tactics_fields::ROWS).wrapping_add((row as usize).wrapping_mul(TACTICS_ROW_BYTES));
    let (r, c, same, mo, mr) = crate::comparison::side_by_side(&[(at, TACTICS_ROW_BYTES)],
        || original(this, club, kick, slot, human_slot), || tactics_set_shootout_taker_slot(this, club, kick, slot, human_slot));
    SCOREBOARD.record(same && r == c, || format!("tactics_set_shootout_taker_slot(kick {}, slot {}) original={} rust={} {:?}", kick, slot, r, c, first_differences(&mo, &mr)));
    r
}

/// The slot (0..15) of a human manager record (its id byte − `G_STAFF_COUNT` byte + 16, signed), when in range.
pub(crate) unsafe fn human_slot(manager: usize) -> Option<usize> {
    let i = read_u8(manager).wrapping_sub(read_u8(G_STAFF_COUNT)).wrapping_add(0x10) as i8;
    if (0..=0xf).contains(&i) { Some(i as usize) } else { None }
}

/// A club's tactics row (`tactics_fields::ROWS`, 0x91 bytes) and the first of its eleven shoot-out taker slots.
pub(crate) const TACTICS_ROW_BYTES: usize = 0x91;

pub(crate) const TACTICS_ROW_SHOOTOUT_TAKERS: usize = 0x86;

/// Loads the tactics store from tactics.dat in the saved game.
///
/// `Tactics::read_from_save(save)`: no save, the "Error" box of line 0x7c8 and 0; opens tactics.dat (`exe::zopen` with
/// 0, 0x16, 4; failing, the box of line 0x7d0 and 0). Then `tactics_read_file`: the clubs' own tactic blocks and the
/// presets (`tactics_read_blocks`: count, a new formation array and the blocks; old saves' blocks converted), the club
/// rows (`tactics_read_rows`: count + 16 allocated, count read; old 0x89-byte rows converted), the statistics count
/// (+4) and records (0x28 bytes, `exe::crt_operator_new`), the ten default values (+8), the 16 extra rows
/// (`tactics_read_extra_rows`) and, last, every staff id in the rows at or above the staff count cleared to -1. Closes
/// the file and returns 1. A failed step shows the "Error" box with its line (`tel26_error_box`, which also clears the
/// left mouse button flag), closes the file and returns 0.
///
/// Defects of the original: the extra rows are read after the ten defaults, where today's save has nothing, so every
/// load adds 16 empty rows to the count, and the next save writes them all (the row count grows by 16 at each save and
/// load) [inference: from `Tactics::write_to_save`, sx20_9]; a full read of them leaves the count as it was; in old
/// saves the extra rows are converted and then reset whole; the old rows' scratch array leaks when the second malloc
/// fails; a failure leaves the arrays allocated so far. The copy does the same, without the dead conversion.
/// Original: `Tactics::read_from_save` (0x8985c0, tactics.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn tactics_read_from_save(this: usize, save: usize) -> u32 {
    if save == 0 {
        tel26_error_box(TACTICS_SOURCE, 0x7c8);
        return 0;
    }
    let mut z = exe::zopen(save, 0xa8b940usize, 0, 0x16, 4); // "tactics.dat"
    if z == 0 {
        tel26_error_box(TACTICS_SOURCE, 0x7d0);
        return 0;
    }
    let loaded = match tactics_read_file(this, z) {
        Ok(()) => 1,
        Err(line) => {
            tel26_error_box(TACTICS_SOURCE, line);
            0
        }
    };
    exe::zclose(&mut z);
    loaded
}

/// Comparer for `tactics_read_from_save`: the original only (it allocates and reads the stream). The proof is the load
/// of the saved game with and without the routine.
pub(crate) unsafe extern "thiscall" fn compare_tactics_read_from_save(this: usize, save: usize) -> u32 {
    original_fn::<unsafe extern "thiscall" fn(usize, usize) -> u32>(IDX_TACTICS_READ_FROM_SAVE)(this, save)
}

/// Reads a tactic block array: the count (`count`), a new array of that many formations (`new_formation_array`) at
/// `blocks`, then the blocks. Below `TACTICS_CURRENT_VERSION` each block is 0x188b bytes and is converted: its 11 old
/// 4-byte position marks (+0x588) become the 8-byte `tactics_fields::POSITION_MARKS` (high half 0) and every position
/// gets the player instructions 8 << 32 and 2 << 32 (`exe::formation_set_player_instruction`). Each block then gets
/// `tactics_mark_loaded_block`. The error lines: (count, memory, old block, blocks).
pub(crate) unsafe fn tactics_read_blocks(this: usize, z: usize, blocks: usize, count: usize, lines: [u32; 4]) -> Result<(), u32> {
    if !tactics_read(this + count, 4, 1, z) {
        return Err(lines[0]);
    }
    let array = new_formation_array(read_u32(this + count));
    write_usize(this + blocks, array);
    if array == 0 {
        return Err(lines[1]);
    }
    if game_data_version() < TACTICS_CURRENT_VERSION {
        covered!("rxg_2 old tactic blocks converted");
        let mut k = 0;
        while k < read_i32(this + count) {
            let block = read_usize(this + blocks) + k as usize * formation_fields::SIZE;
            if !tactics_read(block, 0x188b, 1, z) {
                return Err(lines[2]);
            }
            for position in 0..11u8 {
                let mark = block + tactics_fields::POSITION_MARKS + position as usize * 8;
                write_u32(mark, read_u32(block + formation_fields::LEGACY_POSITION_MARKS + position as usize * 4)); // +0x588: the old 4-byte marks
                write_u32(mark + 4, 0);
                exe::formation_set_player_instruction(block, position as i8, 8 << 32);
                exe::formation_set_player_instruction(block, position as i8, 2 << 32);
            }
            tactics_mark_loaded_block(block);
            k += 1;
        }
        return Ok(());
    }
    let n = read_u32(this + count);
    if !tactics_read(array, formation_fields::SIZE as u32, n, z) {
        return Err(lines[3]);
    }
    let mut k = 0;
    while k < read_i32(this + count) {
        tactics_mark_loaded_block(read_usize(this + blocks) + k as usize * formation_fields::SIZE);
        k += 1;
    }
    Ok(())
}

/// Reads the club rows: the count, then `count + 16` rows of 0x91 bytes allocated and `count` read; below
/// `TACTICS_CURRENT_VERSION` they come as 0x89-byte rows into a scratch array and are converted
/// (`tactics_convert_old_row`; the scratch array is freed, but not when the second malloc fails).
pub(crate) unsafe fn tactics_read_rows(this: usize, z: usize) -> Result<(), u32> {
    use tactics_fields as f;
    if !tactics_read(this + f::ROW_COUNT, 4, 1, z) {
        return Err(0x853);
    }
    let n = read_u32(this + f::ROW_COUNT);
    if game_data_version() >= TACTICS_CURRENT_VERSION {
        let rows = exe::crt_malloc(n.wrapping_add(TACTICS_EXTRA_ROWS).wrapping_mul(TACTICS_ROW_SIZE));
        write_usize(this + f::ROWS, rows);
        if rows == 0 {
            return Err(0x88c);
        }
        if !tactics_read(rows, TACTICS_ROW_SIZE, read_u32(this + f::ROW_COUNT), z) {
            return Err(0x894);
        }
        return Ok(());
    }
    let old = exe::crt_malloc(n.wrapping_add(TACTICS_EXTRA_ROWS).wrapping_mul(OLD_TACTICS_ROW_SIZE));
    if old == 0 {
        return Err(0x85f);
    }
    let n = read_u32(this + f::ROW_COUNT);
    if !tactics_read(old, OLD_TACTICS_ROW_SIZE, n, z) {
        return Err(0x867);
    }
    let rows = exe::crt_malloc(n.wrapping_add(TACTICS_EXTRA_ROWS).wrapping_mul(TACTICS_ROW_SIZE));
    write_usize(this + f::ROWS, rows);
    if rows == 0 {
        return Err(0x870);
    }
    covered!("rxg_2 old tactics rows converted");
    let mut k = 0;
    while k < read_i32(this + f::ROW_COUNT) {
        tactics_convert_old_row(old + k as usize * OLD_TACTICS_ROW_SIZE as usize, rows + k as usize * TACTICS_ROW_SIZE as usize);
        k += 1;
    }
    exe::crt_free(old);
    Ok(())
}

/// The 16 extra rows after the ten defaults, read after the `count` rows already there (0x89-byte ones into a scratch
/// array below `TACTICS_CURRENT_VERSION`, freed after). A short read adds 16 to the count and makes those rows empty
/// (`tactics_reset_row`; the original first copies the old rows over them and then resets them whole); a full read
/// leaves the count as it was.
pub(crate) unsafe fn tactics_read_extra_rows(this: usize, z: usize) -> Result<(), u32> {
    use tactics_fields as f;
    let count = read_u32(this + f::ROW_COUNT);
    let full = if game_data_version() >= TACTICS_CURRENT_VERSION {
        tactics_read(read_usize(this + f::ROWS) + count as usize * TACTICS_ROW_SIZE as usize, TACTICS_ROW_SIZE, TACTICS_EXTRA_ROWS, z)
    } else {
        let old = exe::crt_malloc(count.wrapping_add(TACTICS_EXTRA_ROWS).wrapping_mul(OLD_TACTICS_ROW_SIZE));
        if old == 0 {
            return Err(0x8c2);
        }
        let full = tactics_read(old + count as usize * OLD_TACTICS_ROW_SIZE as usize, OLD_TACTICS_ROW_SIZE, TACTICS_EXTRA_ROWS, z);
        exe::crt_free(old);
        full
    };
    if !full {
        covered!("rxg_2 extra tactics rows reset");
        let first = read_i32(this + f::ROW_COUNT);
        write_i32(this + f::ROW_COUNT, first.wrapping_add(TACTICS_EXTRA_ROWS as i32));
        for k in first..read_i32(this + f::ROW_COUNT) {
            tactics_reset_row(read_usize(this + f::ROWS) + k as usize * TACTICS_ROW_SIZE as usize); // rxg_2: an extra row
        }
    }
    Ok(())
}

/// The contents of tactics.dat in the order `Tactics::write_to_save` writes them; the first failed step gives its line.
pub(crate) unsafe fn tactics_read_file(this: usize, z: usize) -> Result<(), u32> {
    use tactics_fields as f;
    covered!("rxg_2 tactics loaded");
    tactics_read_blocks(this, z, f::CUSTOM_TACTICS, f::CUSTOM_TACTIC_COUNT, [0x7d7, 0x7e0, 0x7ed, 0x803])?;
    tactics_read_blocks(this, z, f::PRESET_TACTICS, f::PRESET_TACTIC_COUNT, [0x815, 0x81e, 0x82b, 0x841])?;
    tactics_read_rows(this, z)?;
    if !tactics_read(this + 4, 4, 1, z) {
        return Err(0x89d); // the statistics count
    }
    let stats = exe::crt_operator_new(read_u32(this + 4).wrapping_mul(TACTIC_STATS_SIZE));
    write_usize(this + f::TACTIC_STATS, stats);
    if stats == 0 {
        return Err(0x8a6);
    }
    if !tactics_read(stats, TACTIC_STATS_SIZE, read_u32(this + 4), z) {
        return Err(0x8ae);
    }
    if !tactics_read(this + 8, 4, 10, z) {
        return Err(0x8b6); // the ten default values
    }
    tactics_read_extra_rows(this, z)?;
    tactics_drop_unknown_staff(this);
    Ok(())
}

/// Reads `size` × `n` bytes; false when fewer came.
pub(crate) unsafe fn tactics_read(data: usize, size: u32, n: u32, z: usize) -> bool {
    exe::zread(data, size, n, z) == n
}

/// A tactic block's team instruction 0x20000 when its flags are below 0x8000 (signed), as each loaded block gets.
pub(crate) unsafe fn tactics_mark_loaded_block(block: usize) {
    if read_i32(block + formation_fields::FLAGS) < 0x8000 {
        exe::formation_set_team_instruction(block, 0x20000);
    }
}

/// An empty tactics row, as the store builds it: the tactic index 0, the captain 0 and every other slot -1.
pub(crate) unsafe fn tactics_reset_row(row: usize) {
    for b in 0..TACTICS_ROW_SIZE as usize {
        write_u8(row + b, 0);
    }
    for b in (2..tactics_row::CAPTAIN).chain(tactics_row::PLAYMAKER..TACTICS_ROW_SIZE as usize) {
        write_u8(row + b, 0xff);
    }
}

/// Converts an old 0x89-byte row to today's 0x91-byte one: the tactic index, the 20 selection slots and the captain as
/// they are, the two playmaker slots -1, and the set piece and shoot-out takers moved up by 8.
pub(crate) unsafe fn tactics_convert_old_row(old: usize, row: usize) {
    for b in 0..tactics_row::PLAYMAKER {
        write_u8(row + b, read_u8(old + b));
    }
    write_i32(row + tactics_row::PLAYMAKER, -1);
    write_i32(row + tactics_row::SECOND_PLAYMAKER, -1);
    for b in tactics_row::PLAYMAKER..OLD_TACTICS_ROW_SIZE as usize {
        write_u8(row + b + 8, read_u8(old + b));
    }
}

/// Every staff id kept in the rows (the 20 selection slots, the two playmakers and the 10 set piece takers) that is
/// not below the staff count (signed) becomes -1.
pub(crate) unsafe fn tactics_drop_unknown_staff(this: usize) {
    use tactics_fields as f;
    let staff = read_i32(G_STAFF_COUNT);
    let mut k = 0;
    while k < read_i32(this + f::ROW_COUNT) {
        let row = read_usize(this + f::ROWS) + k as usize * TACTICS_ROW_SIZE as usize;
        let slots = (0..20).map(|s| tactics_row::SELECTION + 4 * s)
            .chain([tactics_row::PLAYMAKER, tactics_row::SECOND_PLAYMAKER])
            .chain((0..10).map(|s| tactics_row::SET_PIECE_TAKERS + 4 * s));
        for slot in slots {
            if read_i32(row + slot) >= staff {
                write_i32(row + slot, -1);
            }
        }
        k += 1;
    }
}

/// The 0x89-byte tactics row of saves below `TACTICS_CURRENT_VERSION` (no playmaker slots).
pub(crate) const OLD_TACTICS_ROW_SIZE: u32 = 0x89;

/// The extra rows read after the statistics (one per human manager slot).
pub(crate) const TACTICS_EXTRA_ROWS: u32 = 0x10;

/// Data version from which the saved tactics blocks, rows and extra rows are in today's format.
pub(crate) const TACTICS_CURRENT_VERSION: i32 = 0x3e021;
