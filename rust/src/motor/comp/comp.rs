use super::*;

/// Tells whether club `clube` takes part in competition `this` (returns 1/0). National teams from another continent
/// than the competition's (+4 -> +0x59) and clubs of nations from another continent are rejected, a club of the host
/// nation whose division (+0x57) is the competition itself is accepted; otherwise it searches the competition and its
/// stages (+0xc, count +0x30): the participant list of the latest group stage (type 2 at +0x43, table at +0xb1,
/// 0x3b-byte rows) or of the current stage (+0xa7, 6-byte entries), with the entry count at +0x3e.
pub(crate) unsafe extern "thiscall" fn club_in_competition(this: usize, club: usize) -> u8 {
    let this = League(this);
    let base = this.competition().addr();
    let d = |p: usize, o: usize| read_usize(p + o);
    let limit = read_i32(G_CLUB_COUNT).wrapping_sub(read_i32(G_NATION_COUNT));
    let nation = d(club, 0x53);
    if read_i32(club) >= limit {
        let continent = d(base, 0x59);
        if continent != 0 && (nation == 0 || d(nation, 0x71) != continent) {
            return 0;
        }
    } else if nation != 0 {
        if nation == d(base, 0x5d) && d(club, 0x57) != 0 && d(club, 0x57) == base {
            return 1;
        }
        if d(nation, 0x71) != d(base, 0x59) {
            return 0;
        }
    }
    let n = this.current_stage() as i32;
    let (mut group, mut outra) = (0usize, 0usize);
    let mut i = -1i32;
    while i <= n {
        let stage = League(if i == -1 { this.addr() } else { d(d(this.addr(), league::STAGES), 4 * i as usize) });
        if (stage.comp_type() as i8) == 2 {
            group = stage.addr();
        } else {
            outra = stage.addr();
        }
        let (f, table, step_towards) = if group != 0 { (group, 0xb1, 0x3b) } else { (outra, 0xa7, 6) };
        let how_many = read_i16(f + league::CLUB_COUNT);
        let list = d(f, table);
        let mut k = 0i16;
        while k < how_many {
            if d(list, step_towards * k as usize) == club {
                return 1;
            }
            k += 1;
        }
        i += 1;
    }
    0
}

/// Returns 1 if the club's id matches one of the nine fixed international-tournament keys (World Cup, Olympic
/// tournament, European Championship, Copa America, African Cup of Nations, Asian Cup, Oceania Nations Cup, Asian Games
/// tournament, Confederations Cup), else 0; a null club gives 0.
pub(crate) unsafe extern "stdcall" fn special_club(club: usize) -> u32 {
    if club == 0 {
        return 0;
    }
    let id = read_u32(club);
    [KEY_CLUB_COMP_FIFA_WORLD_CUP, KEY_CLUB_COMP_FOOTBALL_TOURNAMENT_OF_THE_OLYMPIC_GAMES, KEY_CLUB_COMP_EUROPEAN_FOOTBALL_CHAMPIONSHIP, KEY_CLUB_COMP_COPA_AMERICA, KEY_CLUB_COMP_AFRICAN_CUP_OF_NATIONS, KEY_CLUB_COMP_ASIAN_CUP, KEY_CLUB_COMP_OCEANIA_NATIONS_CUP, KEY_CLUB_COMP_FOOTBALL_TOURNAMENT_OF_THE_ASIAN_GAMES, KEY_CLUB_COMP_CONFEDERATIONS_CUP]
        .iter()
        .any(|&a| read_u32(a) == id) as u32
}

/// Calls the league's vtable slot 0xa4 with no arguments [inference: finalizes the season standings and marks
/// promoted/relegated clubs, +0x37].
pub(crate) unsafe fn finalize_league_table(league: League) {
    let f: unsafe extern "thiscall" fn(usize) = core::mem::transmute(read_usize(read_usize(league.addr()) + league_vtable::RECORD_FINAL_POSITIONS));
    f(league.addr())
}

// simplification: closes seasons and moves clubs between leagues (contracts, managers, news): does not run twice; only the
// original. The copy takes the branch.

/// Sends the prize money news to the club's human manager, only when the prize is at least 50 × the club reputation:
/// the competition, the amount, the position, the round, the kind and, with the fixture, the opponent and whether the
/// club won.
///
/// `Comp::send_prize_money_news(club, amount (i64), position, round, fixture, kind)`, ret 0x1c; SEH frame only for the
/// local news item. To the club's human manager (`club_has_human_manager`), with an amount of at least 50 × the
/// reputation (`.reputation()`), news 0x1a (`exe::new_newsitem`): 0 the competition (`[this+4]`), 1 the amount, 2 the
/// club, 3 the position, 4 the round, 7 the kind; with the fixture, 5 the opponent and 6 whether the club won
/// (`.home_result_mark()`/`.away_result_mark()` the penalty shoot-out winner [inference], otherwise
/// `.home_aggregate()`/`.away_aggregate()`, otherwise `.home_goals()`/`.away_goals()` the score); without it, −1 and 0.
/// Delivered to him (`exe::news_send_to_club_manager`).
/// Original: `Comp::send_prize_money_news` (0x48e3e0, comp.cpp, thiscall, ret 0x1c).
pub(crate) unsafe extern "thiscall" fn send_prize_money_news(this: usize, club: usize, lo: u32, hi: i32, position: u32, round: u32, fixture: usize, kind: u32) {
    let fixture = Fixture(fixture);
    let club = Club(club);
    if !club_has_human_manager(club.addr()) {
        return;
    }
    let minimum = club.reputation() as i64 * 50;
    let value = ((hi as i64) << 32) | lo as i64;
    if value < minimum {
        return;
    }
    covered!("cqp_1 prize news");
    let mut n = [0u8; 0xe8];
    let p = n.as_mut_ptr() as usize;
    exe::new_newsitem(p, 0x1a, 0);
    exe::newsitem_set_slot(p, (0) as u32 as i8, read_usize(read_usize(this + 4)) as u32);
    exe::newsitem_set_slot(p, (1) as u32 as i8, lo);
    exe::newsitem_set_slot(p, (2) as u32 as i8, read_usize(club.addr()) as u32);
    exe::newsitem_set_slot(p, (3) as u32 as i8, position as u8 as i8 as i32 as u32);
    exe::newsitem_set_slot(p, (4) as u32 as i8, round as u16 as i16 as i32 as u32);
    exe::newsitem_set_slot(p, (7) as u32 as i8, kind as u8 as i8 as i32 as u32);
    let _b = |a: usize| read_i8(a);
    let won = if !fixture.is_null() {
        if fixture.home_club() == club {
            exe::newsitem_set_slot(p, (5) as u32 as i8, read_usize(fixture.away_club().addr()) as u32);
            fixture.home_result_mark() != result_mark::NONE || fixture.home_aggregate() > fixture.away_aggregate() || fixture.home_goals() > fixture.away_goals()
        } else {
            exe::newsitem_set_slot(p, (5) as u32 as i8, read_usize(fixture.home_club().addr()) as u32);
            fixture.away_result_mark() != result_mark::NONE || fixture.home_aggregate() < fixture.away_aggregate() || fixture.home_goals() < fixture.away_goals()
        }
    } else {
        exe::newsitem_set_slot(p, (5) as u32 as i8, u32::MAX);
        false
    };
    exe::newsitem_set_slot(p, (6) as u32 as i8, won as u32);
    exe::news_send_to_club_manager(read_usize(G_NEWS), p, club);
}

// simplification: delivers the news (allocates); original only. The copy takes the branch.

/// Sends the TV rights news to the club's human manager: the club, the competition, the amount and the year.
///
/// `Comp::send_tv_rights_news(club, value)`, ret 8; SEH frame only for the local news item. To the club's human manager
/// (`club_has_human_manager`), news 0x1f (`exe::new_newsitem`): 0 the club, 1 the competition (`.competition()`), 2 the
/// amount, 3 the competition year (`.year()`), delivered to him (`exe::news_send_to_club_manager`).
/// Original: `Comp::send_tv_rights_news` (0x48ea40, comp.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn send_tv_rights_news(this: usize, club: usize, value: u32) {
    let this = League(this);
    if !club_has_human_manager(club) {
        return;
    }
    covered!("cqp_1 tv news");
    let mut n = [0u8; 0xe8];
    let p = n.as_mut_ptr() as usize;
    exe::new_newsitem(p, 0x1f, 0);
    exe::newsitem_set_slot(p, (0) as u32 as i8, read_usize(club) as u32);
    exe::newsitem_set_slot(p, (1) as u32 as i8, read_usize(this.competition().addr()) as u32);
    exe::newsitem_set_slot(p, (2) as u32 as i8, value);
    exe::newsitem_set_slot(p, (3) as u32 as i8, this.year() as i32 as u32);
    exe::news_send_to_club_manager(read_usize(G_NEWS), p, club);
}

// simplification: delivers the news (allocates); original only. The copy takes the branch.

/// In the top competition, tells whether it and every competition down the chain are complete.
///
/// Ret 0, method +0xc of the competitions: `Comp::all_stages_complete()`: only in the top competition
/// (`.upper_division_id()` ≤ −1), it and each one in the chain below (`league::LOWER_DIVISION_ID`, the index into
/// `[G_COMP_OBJECT_TABLE]`) must be complete (`comp_vtable::CHECK_COMPLETE` with 1, 1: push 1; push 1; mov ecx ->
/// thiscall, ret 8); returns 1 or 0 (in al).
/// Original: `Comp::all_stages_complete` (0x48ce10, comp.cpp, thiscall, ret 0).
pub(crate) unsafe extern "thiscall" fn all_stages_complete(this: usize) -> u8 {
    let this = League(this);
    if ((this.upper_division_id() as usize) as i32) > -1 {
        return 0;
    }
    let completa = |c: usize| -> u8 {
        let f: unsafe extern "thiscall" fn(usize, u32, u32) -> u8 = core::mem::transmute(read_usize(read_usize(c) + comp_vtable::CHECK_COMPLETE));
        f(c, 1, 1)
    };
    if completa(this.addr()) == 0 {
        return 0;
    }
    let mut i = this.lower_division_id() as i32;
    while i >= 0 {
        let c = read_usize(read_usize(G_COMP_OBJECT_TABLE) + i as usize * 4);
        // fix (DEFEITOS_DO_ORIGINAL 0x48ce46, community Teebo78_ProtectionPatch): the original calls the method of a
        // null entry (a competition not loaded); as the patch does, the chain counts as complete
        if c == 0 {
            fixed!("0x48ce46", "competition {} of the chain not loaded: chain complete", i);
            return 1;
        }
        if completa(c) == 0 {
            return 0;
        }
        covered!("cqh_6 lower league complete");
        i = read_usize(c + league::LOWER_DIVISION_ID) as i32; // cqh6: the lower league
    }
    1
}

/// Builds the vector of the distinct clubs of all stages (up to 200) and returns the count.
///
/// Ret 8, method +0x58 of the competitions: `Comp::collect_club_list(&list, _)`: a vector of 200 pointers
/// (`exe::crt_malloc`(0x320); out of memory: the box at line 0x681, a null list and 0) with the distinct clubs of all
/// stages (−1 the competition itself up to `.current_stage()`; the others in `.stages()`): in a league
/// (`league::COMP_TYPE` = 2) those of table `league::TABLE` (rows of `league_table_row::SIZE` bytes), otherwise those
/// of `cup::TEAM_TABLE` (6 bytes), skipping null and repeated ones, up to 200; stores the vector in `list` and returns
/// the count (word, in ax).
/// Original: `Comp::collect_club_list` (0x48e1c0, comp.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn comp_collect_club_list(this: usize, list: *mut usize, _x: u32) -> u16 {
    let this = League(this);
    let v = exe::crt_malloc(0x320);
    if v == 0 {
        show_error_at(0x99b80c, 0x681);
        *list = 0;
        return 0;
    }
    let mut n = 0i16;
    let mut s = -1i8;
    while s as i32 <= this.current_stage() as i32 {
        let f = League(if s == -1 { this.addr() } else { read_usize(this.stages() + (s as i32 * 4) as usize) });
        let league = f.comp_type() == 2;
        let mut i = 0i16;
        while i < f.club_count() {
            let club = if league { read_usize(f.table() + i as usize * league_table_row::SIZE) } else { read_usize(read_usize(f.addr() + cup::TEAM_TABLE) + i as usize * 6) };
            if club != 0 && !(0..n).any(|k| read_usize(v + k as usize * 4) == club) && n < 0xc8 { // cqh6: up to 200 clubs
                covered!("cqh_6 club in the list");
                write_u32(v + n as usize * 4, club as u32); // cqh6: the club in the list
                n += 1;
            }
            i += 1;
        }
        s = s.wrapping_add(1);
    }
    *list = v;
    n as u16
}

/// Finds the stage id, the status and the round the club reached, searching from the last stage back.
///
/// Ret 0x10: `Comp::find_club_progress(club, &stage_id, &round, &status)`: over the stages from the last
/// (`.current_stage()`) to the first (−1 the competition itself; the others in `.stages()`), skipping those with id
/// (`league::STAGE_ID`) 0x3fc: in a league (`league::COMP_TYPE` = 2), the club's table row (`exe::league_get_table_row`
/// push i; mov ecx, stage -> thiscall, ret 4): stage_id = the id (`league::STAGE_ID`) and status =
/// `league_table_row::STATUS` of the row, and returns; in a cup, the last team of table `cup::TEAM_TABLE` (6 bytes)
/// that is the club gives stage_id = the id (`cup::STAGE_LABEL`) and status = +5, and the round is the first round
/// (from `cup::CURRENT_ROUND` − 1 backwards, `cup::ROUND_TABLE` with `cup_round::SIZE` (0x68) bytes, the ties of
/// `cup::TIE_TABLES` with 0x35 bytes) with a tie in which the team plays (+0 or +2): round = +7 of the round, and
/// returns.
/// Original: `Comp::find_club_progress` (0x48cc70, comp.cpp, thiscall, ret 0x10).
pub(crate) unsafe extern "thiscall" fn find_club_progress(this: usize, club: usize, stage_id: *mut i16, round: *mut i16, status: *mut u8) {
    let this = League(this);
    let mut f = this.current_stage() as i32;
    while f >= -1 {
        let s = League(if f > -1 { read_usize(this.stages() + f as usize * 4) } else { this.addr() });
        if s.stage_id() != 0x3fc {
            if s.comp_type() == 2 {
                let mut i = 0i8;
                while (i as i16) < s.club_count() {
                    if read_usize(exe::league_get_table_row(s, i as i32)) == club {
                        *stage_id = s.stage_id();
                        *status = read_u8(exe::league_get_table_row(s, i as i32) + league_table_row::STATUS);
                        return;
                    }
                    i = i.wrapping_add(1);
                }
            } else {
                let mut team: i16 = -1;
                let mut k = 0i16;
                while k < read_i16(s.addr() + cup::TEAM_COUNT) {
                    let t = read_usize(s.addr() + cup::TEAM_TABLE) + k as usize * 6;
                    if read_usize(t) == club {
                        *stage_id = read_i16(s.addr() + cup::STAGE_LABEL);
                        covered!("cqh_6 cup progress");
                        *status = read_u8(t + 5); // cqh6: the team’s situation
                        team = k;
                    }
                    k += 1;
                }
                if team != -1 {
                    let mut r = (read_u8(s.addr() + cup::CURRENT_ROUND) as i8 as i16).wrapping_sub(1);
                    while r >= 0 {
                        let n = read_i16(read_usize(s.addr() + cup::ROUND_TABLE) + r as usize * cup_round::SIZE + cup_round::TIES);
                        let confrontos = read_usize(read_usize(s.addr() + cup::TIE_TABLES) + r as usize * 4);
                        let mut j = 0i16;
                        while j < n {
                            let c = confrontos.wrapping_add((j as i32 * 0x35) as usize);
                            if read_i16(c) == team || read_i16(c + 2) == team {
                                *round = read_i16(read_usize(s.addr() + cup::ROUND_TABLE) + r as usize * 0x68 + 7);
                                return;
                            }
                            j += 1;
                        }
                        r -= 1;
                    }
                }
            }
        }
        f -= 1;
    }
}

/// Address of tie p (0x35 bytes) of cup round r (per-round arrays at [+0xad]).
pub(crate) unsafe fn cup_tie(cup: Cup, r: i32, p: i32) -> usize {
    read_usize(cup.tie_tables() + (r as isize * 4) as usize).wrapping_add((p as isize * 0x35) as usize)
}

/// Address of cup round r (0x68 bytes in table [+0xa3]).
pub(crate) unsafe fn comp_cup_round(cup: Cup, r: i32) -> usize {
    cup.round_table().wrapping_add((r as isize * 0x68) as usize)
}

/// Stage k of the competition as the original reads it: -1 itself, 0..+0x30 from [+0xc]; out of range shows the
/// comp.cpp box and returns 0.
pub(crate) unsafe fn comp_stage(comp: League, k: i32) -> usize {
    if k < -1 || k > comp.current_stage() as i32 {
        show_error_at(0x99b80c, 0x36e);
        return 0;
    }
    if k == -1 { comp.addr() } else { read_usize(comp.stages() + k as usize * 4) }
}

/// From the given stage backwards, returns the index of the first stage of the same group.
///
/// Ret 4: `Comp::get_first_stage_of_group(k)`, used by the competition screens (0x4947a0): from stage `k` backwards,
/// while the stages have the same group (`exe::comp_util_get_parent_stage_id` of the id `league::STAGE_ID`: push id;
/// add esp, 4 -> cdecl) and the index is greater than −1, the index of the first of them (k itself when it has no
/// group).
/// Original: `Comp::get_first_stage_of_group` (0x48d2b0, comp.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn get_first_stage_of_group(this: usize, k: i32) -> i32 {
    let mut e = k;
    let g = exe::comp_util_get_parent_stage_id(read_i16(comp_stage(League(this), e) + league::STAGE_ID) as i32);
    if g > -1 && e > -1 {
        loop {
            let f = League(comp_stage(League(this), e - 1));
            if exe::comp_util_get_parent_stage_id(f.stage_id() as i32) != g {
                break;
            }
            e -= 1;
            if e <= -1 {
                break;
            }
        }
    }
    e
}

/// Returns the first stage not finished (for a cup not yet started, the start of its group); with all finished, the
/// start of the last one's group.
///
/// Ret 0: `Comp::get_current_stage()`, used by the competition screens (0x48f8e0): the first stage (−1 the competition
/// itself, up to `.current_stage()`) that has not finished (`comp_vtable::CHECK_COMPLETE` with (0, 1) = 0); if it is a
/// cup (`league::COMP_TYPE` = 1) that has not started (`cup::CURRENT_ROUND` = 0), goes back to the start of its group
/// through the previous stage (`exe::comp_util_get_parent_stage_id` and `exe::comp_get_stage`: push k; mov ecx, this ->
/// thiscall, ret 4). All finished: the start of the last one's group. Invalid stage at the end: the box at line 0x36e
/// and the competition itself; null stage: the competition itself.
/// Original: `Comp::get_current_stage` (0x48cec0, comp.cpp, thiscall, ret 0).
pub(crate) unsafe extern "thiscall" fn get_current_stage(this: usize) -> usize {
    let this = League(this);
    let go_back = |s0: i32| -> i32 {
        let mut s = s0;
        let g = exe::comp_util_get_parent_stage_id(read_i16(comp_stage(this, s) + league::STAGE_ID) as i32);
        if g > -1 && s > -1 {
            loop {
                let f = exe::comp_get_stage(this, s - 1);
                if exe::comp_util_get_parent_stage_id(read_i16(f + league::STAGE_ID) as i32) != g {
                    break;
                }
                s -= 1;
                if s <= -1 {
                    break;
                }
            }
        }
        s
    };
    let end = |s: i32| -> usize {
        if s < -1 || s > this.current_stage() as i32 {
            show_error_at(0x99b80c, 0x36e);
            return this.addr();
        }
        let f = if s == -1 { this.addr() } else { read_usize(this.stages() + s as usize * 4) };
        if f != 0 { f } else { this.addr() }
    };
    let mut e: i32 = -1;
    if this.current_stage() as i32 >= -1 {
        loop {
            let f = comp_stage(this, e);
            let acabou: unsafe extern "thiscall" fn(usize, u32, u32) -> u32 = core::mem::transmute(read_usize(read_usize(f) + comp_vtable::CHECK_COMPLETE));
            if acabou(f, 0, 1) as u8 == 0 {
                if f == 0 {
                    break;
                }
                if read_u8(f + league::COMP_TYPE) == 1 && read_u8(f + cup::CURRENT_ROUND) == 0 && e > -1 {
                    return end(go_back(e - 1));
                }
                return f;
            }
            e += 1;
            if e > this.current_stage() as i32 {
                break;
            }
        }
    }
    end(go_back(this.current_stage() as i32))
}

/// Address of entry k (72 bytes) of the 35 key nations table at 0xb63d60 (+0 nation, +0x14 active index).
pub(crate) fn key_nation_entry(k: i8) -> usize {
    G_LEAGUE_TABLE + k as i32 as usize * 72
}

/// Index k of the nation in the key nations table (active nation entry), or None.
pub(crate) unsafe fn find_key_nation_index(nation: usize) -> Option<i8> {
    let mut k: i8 = 0;
    while k < 0x23 {
        let e = Nation(read_usize(key_nation_entry(k)));
        if !e.is_null() && e.league_selected() != 0 && e.addr() == nation {
            return Some(k);
        }
        k += 1;
    }
    None
}

/// the active index of the club's nation among the active key nations; otherwise 0 for a national team and 3 for a club
/// (the type used by the fixture search and the date clash check)
/// Original: `comp_active_key_nation_of_club` (0x48dee0, comp.cpp, cdecl).
pub(crate) unsafe extern "C" fn comp_active_key_nation_of_club(club: usize) -> u8 {
    let club = Club(club);
    let nation = club.nation().addr();
    if nation != 0 {
        if let Some(k) = find_key_nation_index(nation) {
            covered!("cqb_12 club key nation");
            return read_u8(key_nation_entry(k) + key_nation_record::ACTIVE_INDEX); // cqb12: the active index of the club’s nation
        }
    }
    // 0x53b900: push club; add esp, 4 -> cdecl
    if exe::database_is_national_team(club) != 0 {
        return 0;
    }
    covered!("cqb_12 club without key nation");
    3 // cqb12: club outside the key nations
}

/// the active index of the stadium city's nation among the active key nations, or 3
/// Original: `comp_active_key_nation_of_stadium` (0x48df40, comp.cpp, cdecl).
pub(crate) unsafe extern "C" fn comp_active_key_nation_of_stadium(stadium: usize) -> u8 {
    let stadium = Stadium(stadium);
    let u = |a: usize| read_usize(a);
    if stadium.is_null() || stadium.city() == 0 || u(stadium.city() + city::NATION) == 0 {
        return 3;
    }
    match find_key_nation_index(u(stadium.city() + city::NATION)) {
        Some(k) => {
            covered!("cqb_12 stadium key nation");
            read_u8(key_nation_entry(k) + key_nation_record::ACTIVE_INDEX) // cqb12: the active index of the stadium’s nation
        }
        None => 3,
    }
}

/// Index of the key nations entry whose active index (+0x14) is ativo, if any.
pub(crate) unsafe fn key_nation_by_active_index(active: i8) -> Option<i8> {
    (0..0x23i8).find(|&k| read_i8(key_nation_entry(k) + key_nation_record::ACTIVE_INDEX) == active)
}

/// the first key nation table entry with that active index; none, the error box and 3
/// Original: `comp_key_nation_entry_from_active_index` (0x48dcd0, comp.cpp, cdecl).
pub(crate) unsafe extern "C" fn comp_key_nation_entry_from_active_index(active: i8) -> i32 {
    match key_nation_by_active_index(active) {
        Some(k) => k as i32,
        None => {
            show_error_at(0x99b80c, 0x543); // "E:\dev\CM3\cm3 00-01\cm3\code\comp\comp.cpp"
            3
        }
    }
}

/// Club c's national call-up record in [this + 0x20] (6 bytes: entries, capacity, count), if the club counts (in range,
/// marked nation, not the excluded one).
pub(crate) unsafe fn club_callup_record(this: usize, c: Club) -> Option<usize> {
    let n = (read_usize(G_CLUB_COUNT) as i32).wrapping_sub((read_usize(G_NATION_COUNT) as i32).wrapping_mul(2));
    let id = read_usize(c.addr()) as i32;
    if id >= n || id < 0 {
        return None;
    }
    let nation = c.nation();
    if nation.is_null() || nation.league_selected() == 0 || read_usize(nation.addr()) == read_usize(KEY_NATION_BRAZIL) {
        return None;
    }
    Some(read_usize(this + national_teams_fields::CLUB_CALL_UP_RECORDS).wrapping_add(6 * id as usize))
}

/// Adds `conta` call-ups for club `c` on date `d` (day at +0, year at +2).
///
/// If there is an entry with the same date, the count is added to it; otherwise a new entry is created (when the array
/// is full, 3 more slots are added via `exe::crt_realloc`) with the date and the count, and the array is re-sorted by date (qsort
/// `exe::crt_qsort` with `compare_call_up_records_by_date`). Out of memory: the error box (line 0x21c8) and false (the routine stops).
pub(crate) unsafe fn add_club_callups(this: usize, c: usize, count: u8, d: *mut u8) -> bool {
    let rec = match club_callup_record(this, Club(c)) {
        Some(r) => r,
        None => return true,
    };
    let how_many = *((rec + 5) as *const i8);
    let (day, year) = (core::ptr::read_unaligned(d as *const u16), core::ptr::read_unaligned((d as usize + 2) as *const u16));
    let mut k: i8 = 0;
    while k < how_many {
        let e = read_usize(rec).wrapping_add(9 * k as i32 as usize);
        if core::ptr::read_unaligned((e + 2) as *const u16) == year && core::ptr::read_unaligned(e as *const u16) == day {
            covered!("cpw_13 sum at the date");
            *((e + 8) as *mut u8) = (*((e + 8) as *const u8)).wrapping_add(count); // cpw13: adds to the date
            return true;
        }
        k += 1;
    }
    if how_many == *((rec + 4) as *const i8) {
        let cap = (*((rec + 4) as *const u8)).wrapping_add(3);
        *((rec + 4) as *mut u8) = cap;
        let v = exe::crt_realloc(read_usize(rec), (cap as i8 as i32 * 9) as u32);
        core::ptr::write_unaligned(rec as *mut usize, v);
        if v == 0 {
            show_error_at(0xa5b2a4, 0x21c8);
            return false;
        }
    }
    let q = *((rec + 5) as *const i8) as i32;
    let e = read_usize(rec).wrapping_add(9 * q as usize);
    let mut t = [0u8; 8];
    exe::date_operator_3d(e, (t.as_mut_ptr()) as usize, (d) as usize);
    covered!("cpw_13 new record");
    *((e + 8) as *mut u8) = count; // cpw13: the count of the new record
    let q = (*((rec + 5) as *const i8)).wrapping_add(1);
    *((rec + 5) as *mut i8) = q;
    exe::crt_qsort(read_usize(rec), q as i32 as u32, 9, 0x778e90);
    true
}

/// True when some club that `record_club_call_ups` may add to has its call-up array full (capacity = count), so it may reallocate.
pub(crate) unsafe fn callup_array_full(this: usize, team: Club) -> bool {
    (0..0x32usize).any(|i| {
        let s = Staff(team.squad(i));
        if s.is_null() || read_usize(s.addr()) as i32 >= read_usize(G_STAFF_COUNT) as i32 || s.club_job().is_null() {
            return false;
        }
        match club_callup_record(this, s.club_job()) {
            Some(rec) => read_i8(rec + 4) == read_i8(rec + 5),
            None => false,
        }
    })
}

/// forwards the match importance query to the fixture's stage (`fixture::STAGE_INDEX`; virtual
/// `comp_vtable::GET_MATCH_IMPORTANCE`)
/// Original: `Comp::get_fixture_match_importance` (0x48e190, comp.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn get_fixture_match_importance(this: usize, p: usize, a: u32, b: u32) -> u32 {
    let p = Fixture(p);
    let this = League(this);
    let stage = p.stage_index();
    let c = if stage == 0xff { this.addr() } else { read_usize(this.stages().wrapping_add(4 * (stage as i8 as i32) as usize)) };
    let f: unsafe extern "thiscall" fn(usize, usize, u32, u32) -> u32 = core::mem::transmute(read_usize(read_usize(c) + comp_vtable::GET_MATCH_IMPORTANCE));
    f(c, p.addr(), a, b)
}

/// returns stage k of the competition (-1 = itself); out of range, the error box and 0
/// Original: `Comp::get_stage` (0x48d200, comp.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn get_stage(this: usize, k: i32) -> usize {
    let this = League(this);
    if k < -1 || k > this.current_stage() as i32 {
        show_error_at(0x99b80c, 0x36e); // comp.cpp
        return 0;
    }
    if k == -1 {
        return this.addr();
    }
    read_usize(this.stages().wrapping_add(4 * k as usize))
}

/// Returns the active key of the key nation that owns the fixture: by the competition's nation, by the nations of the
/// clubs in a friendly, 0 for the World Cup, 1 for national side tournaments.
///
/// `comp_active_key_nation_of_fixture(comp, fixture)`, the key of the FIXTURE_MANAGER match lists (add_fixture
/// `add_fixture`, find_fixtures `find_fixtures`, ...), of the quick simulation (`exe::match_day_can_quick_simulate`)
/// and of the FIFA ranking weight (`exe::fifa_rankings_record_match_result`). Friendly
/// (`exe::friendly_is_friendly_competition` over `[G_FRIENDLY]`) or reserves (`[KEY_CLUB_COMP_RESERVE]`) with the given
/// fixture and its competition being the friendly one (`[G_FRIENDLY]`+4) or the reserves one: with either side a
/// national side (`exe::database_is_national_team` of the clubs `.home_club()`/`.away_club()`), 1; different nations
/// (`.nation()`) or outside the selection (`.league_selected()`), 3; the nation in the table of the 35 key nations
/// (`G_LEAGUE_TABLE`, 72 bytes each, selected in `.league_selected()`), byte +0x14 of the row; otherwise 0 with the
/// home side a national side and 3 without. Otherwise, a nation's competition (`.nation()`): byte +0x14 of its row, or
/// 3. Without a nation: World Cup and qualifiers (`exe::key_nation_is_world_cup_comp`), 0; international tournament
/// (`exe::key_nation_is_international_comp`), 1; otherwise the key nation index (`exe::key_nation_index_of_comp`).
/// TapeCall on every fixture searched: no counter.
/// Original: `comp_active_key_nation_of_fixture` (0x48dd70, comp.cpp, cdecl).
pub(crate) unsafe extern "C" fn comp_active_key_nation_of_fixture(comp: usize, fixture: usize) -> u8 {
    let fixture = Fixture(fixture);
    let comp = Competition(comp);
    let row = |nation: usize| (0..0x23usize).find(|&k| {
        let n = Nation(read_usize(G_LEAGUE_TABLE + 72 * k));
        !n.is_null() && n.league_selected() != 0 && n.addr() == nation
    });
    let nation = comp.nation();
    let reservas = read_usize(KEY_CLUB_COMP_RESERVE);
    if (exe::friendly_is_friendly_competition(read_usize(G_FRIENDLY), comp) != 0 || read_usize(comp.addr()) == reservas) && !fixture.is_null() {
        let pc = fixture.competition();
        if pc == Competition(read_usize(read_usize(G_FRIENDLY) + 4)) || read_usize(pc.addr()) == reservas {
            if exe::database_is_national_team(fixture.home_club()) != 0 || exe::database_is_national_team(fixture.away_club()) != 0 {
                return 1;
            }
            let home = fixture.home_club();
            let a = home.nation();
            if a != fixture.away_club().nation() || a.league_selected() == 0 {
                return 3;
            }
            if let Some(k) = row(a.addr()) {
                return read_u8(0xb63d74 + 72 * k); // cpt3: the friendly’s nation
            }
            return if exe::database_is_national_team(home) != 0 { 0 } else { 3 };
        }
    }
    if !comp.nation().is_null() {
        return match row(nation.addr()) {
            Some(k) => read_u8(0xb63d74 + 72 * k), // cpt3: the competition’s key nation
            None => 3,
        };
    }
    if exe::key_nation_is_world_cup_comp(comp) != 0 {
        return 0; // cpt3: Copa do Mundo e eliminatorias
    }
    if exe::key_nation_is_international_comp(comp) != 0 {
        return 1; // cpt3: torneio internacional
    }
    exe::key_nation_index_of_comp(comp)
}

/// Tells whether a round's fixtures are known: the stage is a league, or the round is before the current one, or it is
/// the current last round with code 0x8c.
///
/// Ret 8: `Comp::are_round_fixtures_known(stage, round)`: the stage (−1 = the competition itself; above
/// `.current_stage()`: 0; below −1: the box at line 0x36e and the stage read as null, which faults as in the original)
/// is a league (`.comp_type()` = `comp_type::LEAGUE`): 1. Otherwise 1 if the round is before the current one
/// (`.current_round()`, byte) or is the current one, the last (`.round_count()` − 1) and with code 0x8c (+7 of its
/// 0x68-byte record in `.round_table()`); otherwise 0.
/// Original: `Comp::are_round_fixtures_known` (0x48d410, comp.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn are_round_fixtures_known(this: usize, stage: i32, round: i32) -> u32 {
    let this = League(this);
    if stage > this.current_stage() as i32 {
        return 0;
    }
    // below -1: the box and, as in the original, the stage taken as 0 (the read below then faults on the null stage)
    let c = Cup(if stage < -1 {
        show_error_at(0x99b80c, 0x36e); // comp.cpp
        0
    } else if stage == -1 {
        this.addr()
    } else {
        read_usize(this.stages().wrapping_add(4 * stage as usize))
    });
    if c.comp_type() == comp_type::LEAGUE {
        return 1;
    }
    let current = (c.current_round() as i8) as i32;
    if round < current {
        return 1;
    }
    if round != current {
        return 0;
    }
    let n = c.round_count() as i32;
    if current != n - 1 {
        return 0;
    }
    let code = read_i16(c.round_table().wrapping_add((0x68 * (n - 1)) as usize) + 7);
    (code == 0x8c) as u32
}

/// Returns 1 when the match round (`fixture::ROUND_NAME`) ends in 0 or is 1000 or above, else 0.
///
/// Ret 8: `Comp::counts_for_fixture_clash(game, other)` (virtual +0x60 of the competitions, used by the date clash
/// check `collect_day_clashes`): 1 if the units digit (`exe::comp_util_get_round_variant`) of the round
/// (`fixture::ROUND_NAME`, signed) is 0 (a round of 1000 or more also gives 0), otherwise 0. `other` is not read.
/// Original: `Comp::counts_for_fixture_clash` (0x48e360, comp.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn counts_for_fixture_clash(_this: usize, game: usize, _other: usize) -> u32 {
    let game = Fixture(game);
    (exe::comp_util_get_round_variant(game.round_name() as i32) == 0) as u32
}

/// Builds the Comp base object: the Comp vtable, no statistics, stages, entrant book or second buffer (+0x10, +0x18),
/// no division above or below and no fixed stadium (−1), no prize fund, no stages and the current stage −1, every count
/// and code word 0 (+0x34 too), played by club sides, active (`ACTIVE` dword 1), 5 substitutes named and 3 substitutions
/// allowed, not closed, the discipline rule 0xff, the importance 20 and no squad flags. Returns the object.
/// Original: `Comp::Comp` (0x48c580, comp.cpp, thiscall, ret 0).
pub(crate) unsafe extern "thiscall" fn new_comp(this: usize) -> usize {
    let this = League(this);
    let comp = this;
    write_u32(this.addr(), COMP_VTABLE);
    write_u32(this.addr() + league::AVERAGE_POINTS, 0); // the second owned buffer, freed by the destructor
    write_u16(this.addr() + league::AVERAGE_POINTS_COUNT, 0); // a code word [inference]
    comp.set_club_sides(1);
    comp.set_lower_division_id(usize::MAX);
    comp.set_upper_division_id(-1);
    comp.set_stage_id(0);
    comp.set_importance(0x14);
    comp.set_prize_fund(0);
    comp.set_season_closed(0);
    write_u32(this.addr() + league::STORED_RESULTS, 0); // an owned pointer [inference]
    comp.set_comp_stats(0);
    comp.set_stages(0);
    comp.set_current_stage(usize::MAX);
    comp.set_stage_count(0);
    comp.set_active(1);
    comp.set_club_count(0);
    comp.set_squad_flags(0);
    comp.set_substitutes_named(5);
    comp.set_substitutions_allowed(3);
    comp.set_entrant_book(0);
    comp.set_entrant_capacity(0);
    comp.set_entrant_count(0);
    comp.set_entrants_are_qualifiers(0);
    comp.set_fixed_stadium_id(usize::MAX);
    comp.set_discipline_rule(0xff);
    this.addr()
}

/// Writes the competition's substitute rules into a fixture: a stage (`STAGE_INDEX` not 0xff) whose parent competition
/// (the object of its competition id in `G_COMP_OBJECT_TABLE`) exists defers to the parent's `SET_FIXTURE_SUBSTITUTES`;
/// otherwise the low nibble of the fixture's `SQUAD_RULES` word becomes the substitutes named and the next nibble the
/// substitutions allowed (each & 0xf), the other bits kept.
/// Original: `Comp::set_fixture_substitutes` (0x48f2d0, comp.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn comp_set_fixture_substitutes(this: usize, fixture: usize) {
    let comp = League(this);
    if comp.stage_index() != 0xff {
        let table = read_usize(G_COMP_OBJECT_TABLE);
        if table != 0 {
            let parent = read_usize(table + read_u32(comp.competition().addr()) as usize * 4);
            if parent != 0 {
                covered!("cx01_1 substitutes from the parent");
                let set: unsafe extern "thiscall" fn(usize, usize) = core::mem::transmute(read_usize(read_usize(parent) + comp_vtable::SET_FIXTURE_SUBSTITUTES));
                set(parent, fixture);
                return;
            }
        }
    }
    covered!("cx01_1 substitutes of the competition");
    let fixture = Fixture(fixture);
    let mut named = (comp.substitutes_named() & 0xf) as u16;
    let mut allowed = (comp.substitutions_allowed() & 0xf) as u16;
    if on(Opt::SevenSubs) {
        named = named.max(7);
    }
    if on(Opt::NineSubsFiveUsed) {
        (named, allowed) = (9, 5);
    }
    fixture.set_squad_rules((fixture.squad_rules() & 0xff00) | allowed << 4 | named);
}

/// Comparer for `new_comp`: the original and the copy build the object from the same bytes; the 0x53 bytes of the
/// Comp base and the return must match.
pub(crate) unsafe extern "thiscall" fn compare_new_comp(this: usize) -> usize {
    let o = original_fn::<unsafe extern "thiscall" fn(usize) -> usize>(IDX_NEW_COMP);
    let (r, n, same, mo, mr) = crate::comparison::side_by_side(&[(this, 0x53)], || o(this), || new_comp(this));
    SCOREBOARD.record(same && r == n, || format!("new_comp({:#x}): original {:x?} rust {:x?}", this, mo, mr));
    r
}

/// Comparer for `comp_set_fixture_substitutes`: the fixture's `SQUAD_RULES` word must match.
pub(crate) unsafe extern "thiscall" fn compare_comp_set_fixture_substitutes(this: usize, fixture: usize) {
    let fixture = Fixture(fixture);
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize)>(IDX_COMP_SET_FIXTURE_SUBSTITUTES);
    let (_, _, same, mo, mr) = crate::comparison::side_by_side(&[(fixture.addr() + fixture::SQUAD_RULES, 2)], || o(this, fixture.addr()), || comp_set_fixture_substitutes(this, fixture.addr()));
    SCOREBOARD.record(same, || format!("comp_set_fixture_substitutes({:#x}, {:#x}): original {:x?} rust {:x?}", this, fixture.addr(), mo, mr));
}

/// Writes the news text of a club's fate in a competition into Text `text`.
///
/// `Comp::build_fate_news_text(club, outcome, _, stage_name, fixture, next_stage, _, verdict, body, text)` (thiscall, ret
/// 0x28; the third and seventh arguments are not read). With a fixture (a cup tie) the text is the shared cup line:
/// with `body`, `comp_util_write_cup_tie_result_news(club, fixture, verdict, outcome, next_stage, text)`, otherwise
/// `comp_util_write_cup_win_or_defeat_news(club, fixture, outcome, text)`. Without one, by the `outcome` byte: 5 the
/// club wins the competition, 0 promotion, 1 reaches the play-offs, 2 drops into the play-offs, 3 relegated. The line
/// is printed into the global text buffer 0xde1f64 (`FN_LANGLIB_SPRINTF`) with the club's short name and gender (club
/// index `club`) and, in the body, the competition's long name and gender (in the headline of a title, its short name
/// and gender; the other headlines carry only the club); then `exe::text_set_string` and the links: the club (0x7d5)
/// and the competition name (0x7d0), except in the other headlines and, for the body of a title, when the competition
/// is a friendly one (`exe::friendly_is_friendly_competition`).
/// fix (DEFEITOS_DO_ORIGINAL 0x48c6d0): for any other outcome the original writes "ERROR: No league fate yet for <short
/// name>". Who goes through to another stage (6, 7) or is out (−2) gets the game's own line for it
/// (`comp_util_write_group_qualify_news`), with the stage's name when it has one; the rest have nothing to say.
/// Original: `Comp::build_fate_news_text` (0x48c6d0, comp.cpp, thiscall, ret 0x28).
pub(crate) unsafe extern "thiscall" fn comp_build_fate_news_text(this: usize, club: i32, outcome: u32, _a3: u32, stage_name: u32, fixture: usize, next_stage: u32,
    _a7: u32, verdict: u32, body: u32, text: usize) {
    if fixture != 0 {
        if body != 0 {
            covered!("cx01_2 fate: cup tie result");
            exe::comp_util_write_cup_tie_result_news(club as u32, fixture as u32, verdict, outcome, next_stage, text);
        } else {
            covered!("cx01_2 fate: cup win or defeat");
            exe::comp_util_write_cup_win_or_defeat_news(club as u32, fixture as u32, outcome, text);
        }
        return;
    }
    let lang_sprintf: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_LANGLIB_SPRINTF);
    let comp = League(this).competition();
    let c = club_at(club as isize);
    let cg = c.short_gender_name() as i8 as i32;
    let team = c.addr() + club::SHORT_NAME;
    let (long, kg) = (comp.name_addr(), comp.gender_name() as i8 as i32);
    // (body format, headline format)
    let formats = match outcome as u8 {
        5 => (0x98acec, 0x989da4), // wins the competition
        0 => (0x99b744, 0x99b710), // promotion
        1 => (0x99b698, 0x99b664), // reaches the play-offs
        2 => (0x99b5e8, 0x99b5b0), // drops into the play-offs
        3 => (0x99b540, 0x99b510), // relegated
        _ => {
            covered!("cx01_2 fate: no fate");
            fixed!("0x48c6d0", "competition {}, club {}: the news of outcome {} (the original would write \"No league fate yet\")", read_i32(comp.addr()), club, outcome as u8 as i8);
            let named = body != 0 && (1..0x800).contains(&(stage_name as u16 as i16));
            exe::comp_util_write_group_qualify_news(club as u32, stage_name, comp, outcome as u8 as i8 as i32, named as u32, text);
            return;
        }
    };
    if body != 0 {
        covered!("cx01_2 fate: body");
        lang_sprintf(0xde1f64, formats.0, cg, cg, kg, kg, team, long);
        exe::text_set_string(text, 0xde1f64 as *const u8);
        exe::text_add_link(text, team as *const u8, 0x7d5, c);
        if outcome as u8 == 5 && exe::friendly_is_friendly_competition(read_usize(G_FRIENDLY), comp) != 0 {
            return;
        }
        exe::text_add_link(text, long as *const u8, 0x7d0, comp);
    } else if outcome as u8 == 5 {
        covered!("cx01_2 fate: title headline");
        let (short, sg) = (comp.short_name_addr(), comp.short_gender_name() as i8 as i32);
        lang_sprintf(0xde1f64, formats.1, cg, cg, sg, sg, team, short);
        exe::text_set_string(text, 0xde1f64 as *const u8);
        exe::text_add_link(text, team as *const u8, 0x7d5, c);
        exe::text_add_link(text, short as *const u8, 0x7d0, comp);
    } else {
        covered!("cx01_2 fate: headline");
        lang_sprintf(0xde1f64, formats.1, cg, cg, team);
        exe::text_set_string(text, 0xde1f64 as *const u8);
        exe::text_add_link(text, team as *const u8, 0x7d5, c);
    }
}

/// Writes the prize money news (type 0x1a) into Text `out`.
///
/// `Comp::write_prize_money_news_text(news, body, out)` (thiscall, ret 0xc). The news slots: 1 the amount, 2 the club
/// index, 3 the final position (byte), 4 the round, 5 the opponent's club index, 6 whether the club won (byte), 7 the
/// kind (byte). The amount is shown through `news_money_text`. The headline (`body` 0) is the club and the amount
/// (format 0x99b844), with the club link (0x7d5). The body: with a final position above 0, the club, the amount, the
/// position as an ordinal (`exe::utils_format_ordinal(position, −1)`) and the competition's long name (0x99bc18);
/// otherwise with a round, the club, the amount and the competition, stage and round label in form 1
/// (`exe::comp_util_format_comp_stage_round_label`, 300 bytes, gendered by `exe::comp_util_get_label_gender`, 0x99bb78);
/// otherwise kind 1 (0x99bad8) or 2 (0x99ba2c) the club, the amount and the competition's long name; otherwise, with
/// an opponent (index above −1), the club, the amount, the opponent and the competition (0x99b95c when the club won,
/// else 0x99b88c), and with none nothing at all. Each line goes to the global text buffer 0xde1f64
/// (`FN_LANGLIB_SPRINTF`) with the genders first, then `exe::text_set_string` and the links: the club (0x7d5), the
/// opponent (0x7d5) and the competition name or the label (0x7d0, the competition).
/// Original: `Comp::write_prize_money_news_text` (0x48e590, comp.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn comp_write_prize_money_news_text(this: usize, news: usize, body: u32, out: usize) {
    let lang_sprintf: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_LANGLIB_SPRINTF);
    let comp = League(this).competition();
    let amount = exe::newsitem_get_slot(news, 1);
    let c = club_at(exe::newsitem_get_slot(news, 2) as i32 as isize);
    let cg = c.short_gender_name() as i8 as i32;
    let team = c.addr() + club::SHORT_NAME;
    if body == 0 {
        covered!("cx01_2 prize money headline");
        let money = news_money_text(amount);
        lang_sprintf(0xde1f64, 0x99b844, cg, cg, team, money.as_ptr() as usize);
        exe::text_set_string(out, 0xde1f64 as *const u8);
        exe::text_add_link(out, team as *const u8, 0x7d5, c);
        return;
    }
    let position = exe::newsitem_get_slot(news, 3) as i8;
    let round = exe::newsitem_get_slot(news, 4);
    let opponent = exe::newsitem_get_slot(news, 5) as i32;
    let won = exe::newsitem_get_slot(news, 6) as i8;
    let kind = exe::newsitem_get_slot(news, 7) as i8;
    let money = news_money_text(amount);
    let (long, kg) = (comp.name_addr(), comp.gender_name() as i8 as i32);
    if position > 0 {
        covered!("cx01_2 prize money for a position");
        let ordinal = exe::utils_format_ordinal(position as i32, -1);
        lang_sprintf(0xde1f64, 0x99bc18, cg, cg, kg, kg, team, money.as_ptr() as usize, ordinal, long);
    } else if round as u16 != 0 {
        covered!("cx01_2 prize money for a round");
        let mut label = [0u8; 0x12c];
        exe::comp_util_format_comp_stage_round_label(comp, 0, round, 1, label.as_mut_ptr(), 0x12c);
        let lg = exe::comp_util_get_label_gender(comp.addr() as u32, 0, round, 1) as i8 as i32;
        lang_sprintf(0xde1f64, 0x99bb78, cg, cg, lg, lg, team, money.as_ptr() as usize, label.as_ptr() as usize);
        exe::text_set_string(out, 0xde1f64 as *const u8);
        exe::text_add_link(out, team as *const u8, 0x7d5, c);
        exe::text_add_link(out, label.as_ptr(), 0x7d0, comp);
        return;
    } else if kind == 1 || kind == 2 {
        covered!("cx01_2 prize money for a title or runners up");
        lang_sprintf(0xde1f64, if kind == 1 { 0x99bad8 } else { 0x99ba2c }, cg, cg, kg, kg, team, money.as_ptr() as usize, long);
    } else if opponent > -1 {
        covered!("cx01_2 prize money for a match");
        let o = club_at(opponent as isize);
        let og = o.short_gender_name() as i8 as i32;
        let rival = o.addr() + club::SHORT_NAME;
        lang_sprintf(0xde1f64, if won != 0 { 0x99b95c } else { 0x99b88c }, cg, cg, og, og, kg, kg, team, money.as_ptr() as usize, rival, long);
        exe::text_set_string(out, 0xde1f64 as *const u8);
        exe::text_add_link(out, team as *const u8, 0x7d5, c);
        exe::text_add_link(out, rival as *const u8, 0x7d5, o);
        exe::text_add_link(out, long as *const u8, 0x7d0, comp);
        return;
    } else {
        return;
    }
    exe::text_set_string(out, 0xde1f64 as *const u8);
    exe::text_add_link(out, team as *const u8, 0x7d5, c);
    exe::text_add_link(out, long as *const u8, 0x7d0, comp);
}

/// Writes the TV rights news (type 0x1f) into Text `out`.
///
/// `Comp::write_tv_rights_news_text(news, body, out)` (thiscall, ret 0xc). The news slots: 0 the club index, 2 the
/// amount, 3 the season year. The amount is shown through `news_money_text`. The headline (`body` 0) is the club and
/// the amount (format 0x99bcd4), with the club link (0x7d5). The body is the club, the amount, the competition's short
/// name and the season (`exe::key_nation_format_club_season(year, club, buffer, 20)`), format 0x99bd1c, with the club
/// (0x7d5) and the competition's short name (0x7d0) links. The lines go to the global text buffer 0xde1f64
/// (`FN_LANGLIB_SPRINTF`) with the genders first, then `exe::text_set_string`.
/// Original: `Comp::write_tv_rights_news_text` (0x48eb00, comp.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn comp_write_tv_rights_news_text(this: usize, news: usize, body: u32, out: usize) {
    let lang_sprintf: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_LANGLIB_SPRINTF);
    let c = club_at(exe::newsitem_get_slot(news, 0) as i32 as isize);
    let amount = exe::newsitem_get_slot(news, 2);
    let cg = c.short_gender_name() as i8 as i32;
    let team = c.addr() + club::SHORT_NAME;
    if body == 0 {
        covered!("cx01_2 tv rights headline");
        let money = news_money_text(amount);
        lang_sprintf(0xde1f64, 0x99bcd4, cg, cg, team, money.as_ptr() as usize);
        exe::text_set_string(out, 0xde1f64 as *const u8);
        exe::text_add_link(out, team as *const u8, 0x7d5, c);
        return;
    }
    covered!("cx01_2 tv rights body");
    let year = exe::newsitem_get_slot(news, 3);
    let money = news_money_text(amount);
    let mut season = [0u8; 0x14];
    exe::key_nation_format_club_season(year, c, season.as_mut_ptr() as usize, 0x14);
    let comp = League(this).competition();
    let (short, sg) = (comp.short_name_addr(), comp.short_gender_name() as i8 as i32);
    lang_sprintf(0xde1f64, 0x99bd1c, cg, cg, sg, sg, team, money.as_ptr() as usize, short, season.as_ptr() as usize);
    exe::text_set_string(out, 0xde1f64 as *const u8);
    exe::text_add_link(out, team as *const u8, 0x7d5, c);
    exe::text_add_link(out, short as *const u8, 0x7d0, comp);
}

/// Comparer for `comp_build_fate_news_text`: the original into the real Text and the copy into a local one
/// (`compare_text_writer`).
pub(crate) unsafe extern "thiscall" fn compare_comp_build_fate_news_text(this: usize, club: i32, outcome: u32, a3: u32, a4: u32, fixture: usize, next_stage: u32,
    a7: u32, verdict: u32, body: u32, text: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, i32, u32, u32, u32, usize, u32, u32, u32, u32, usize)>(IDX_COMP_BUILD_FATE_NEWS_TEXT);
    compare_text_writer(text, || o(this, club, outcome, a3, a4, fixture, next_stage, a7, verdict, body, text),
        |t| comp_build_fate_news_text(this, club, outcome, a3, a4, fixture, next_stage, a7, verdict, body, t),
        || format!("comp_build_fate_news_text({:#x}, club {}, outcome {}, fixture {:#x}, body {})", this, club, outcome as u8, fixture, body));
}

/// Comparer for `comp_write_prize_money_news_text` (`compare_text_writer`).
pub(crate) unsafe extern "thiscall" fn compare_comp_write_prize_money_news_text(this: usize, news: usize, body: u32, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_COMP_WRITE_PRIZE_MONEY_NEWS_TEXT);
    compare_text_writer(out, || o(this, news, body, out), |t| comp_write_prize_money_news_text(this, news, body, t),
        || format!("comp_write_prize_money_news_text({:#x}, news {:#x}, body {})", this, news, body));
}

/// Comparer for `comp_write_tv_rights_news_text` (`compare_text_writer`).
pub(crate) unsafe extern "thiscall" fn compare_comp_write_tv_rights_news_text(this: usize, news: usize, body: u32, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_COMP_WRITE_TV_RIGHTS_NEWS_TEXT);
    compare_text_writer(out, || o(this, news, body, out), |t| comp_write_tv_rights_news_text(this, news, body, t),
        || format!("comp_write_tv_rights_news_text({:#x}, news {:#x}, body {})", this, news, body));
}

/// Posts the news (type 0x23) of a club relegated because of its parent club, or refused promotion, to the managers of
/// this competition's division and of the other competition's.
///
/// `Comp::send_promotion_relegation_override_news(other, club, parent, kind)` (thiscall, ret 0x10; SEH frame only for
/// the local news item). Without a club, the comp.cpp error box (line 0x897) and nothing else. Otherwise a local news
/// item 0x23 (`exe::new_newsitem`) with slot 0 this competition's id, 1 the club's id, 2 the parent club's id and 3 the
/// other competition record's id (−1 for none), 4 the kind (sign-extended byte: 1 relegated because of the parent
/// club, 2 not promoted); delivered to this competition's division managers (`exe::news_send_to_division_managers`)
/// and, with another competition, to its division's too.
/// Original: `Comp::send_promotion_relegation_override_news` (0x48ece0, comp.cpp, thiscall, ret 0x10).
pub(crate) unsafe extern "thiscall" fn comp_send_promotion_relegation_override_news(this: usize, other: usize, club: usize, parent: usize, kind: u32) {
    if club == 0 {
        show_error_at(0x99b80c, 0x897); // "E:\dev\CM3\cm3 00-01\cm3\code\comp\comp.cpp"
        return;
    }
    covered!("cx01_3 override news");
    let comp = League(this).competition();
    let id_or_none = |p: usize| if p != 0 { read_u32(p) } else { u32::MAX };
    let mut n = [0u8; 0xe8];
    let p = n.as_mut_ptr() as usize;
    exe::new_newsitem(p, 0x23, 0);
    exe::newsitem_set_slot(p, 0, read_u32(comp.addr()));
    exe::newsitem_set_slot(p, 1, read_u32(club));
    exe::newsitem_set_slot(p, 2, id_or_none(parent));
    exe::newsitem_set_slot(p, 3, id_or_none(other));
    exe::newsitem_set_slot(p, 4, kind as u8 as i8 as i32 as u32);
    exe::news_send_to_division_managers(read_usize(G_NEWS), p, comp);
    if other != 0 {
        exe::news_send_to_division_managers(read_usize(G_NEWS), p, other);
    }
}

/// Writes the promotion and relegation override news (type 0x23) into Text `out`.
///
/// `Comp::write_promotion_relegation_override_news_text(news, body, out)` (thiscall, ret 0xc). The news slots: 1 the
/// club index, 2 the parent club index, 3 the other competition's id, 4 the kind (byte). Kind 1, a reserve club
/// relegated because of its parent club: the body has the club, this competition's long name, the parent club and the
/// other competition's short name (format 0x99bf24), with links to the club and the parent club (0x7d5) and to both
/// competitions (0x7d0, the other one's record as the data); the headline has the club and this competition's short
/// name (0x99be0c), linked. Kind 2, a promotion refused: the body has the club and this competition's long name
/// (0x99be70), linked; the headline only the club (0x99bddc), linked. Any other kind writes nothing. The lines go to
/// the global text buffer 0xde1f64 (`FN_LANGLIB_SPRINTF`) with the genders first, then `exe::text_set_string`.
/// Fixed defects of the original: in the kind 1 body this competition's long name went with its short name's gender
/// (+0x52), and the other competition's link carried the competition record at the parent club's index as its data.
/// Original: `Comp::write_promotion_relegation_override_news_text` (0x48ee40, comp.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn comp_write_promotion_relegation_override_news_text(this: usize, news: usize, body: u32, out: usize) {
    let lang_sprintf: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_LANGLIB_SPRINTF);
    let kind = exe::newsitem_get_slot(news, 4) as u8;
    if kind != 1 && kind != 2 {
        return;
    }
    let comp = League(this).competition();
    let c = club_at(exe::newsitem_get_slot(news, 1) as i32 as isize);
    if body != 0 && kind == 1 {
        covered!("cx01_3 override text: reserve club relegated");
        let parent = club_at(exe::newsitem_get_slot(news, 2) as i32 as isize);
        let other = competition_record(exe::newsitem_get_slot(news, 3));
        let (team, rival) = (c.addr() + club::SHORT_NAME, parent.addr() + club::SHORT_NAME);
        let (cg, pg) = (c.short_gender_name() as i8 as i32, parent.short_gender_name() as i8 as i32);
        // fix (same routine as DEFEITOS_DO_ORIGINAL 0x48ee40): the long name below went with the short name's gender
        let kg = comp.gender_name() as i8 as i32;
        let og = other.short_gender_name() as i8 as i32;
        lang_sprintf(0xde1f64, 0x99bf24, cg, cg, kg, kg, pg, pg, og, og, team, comp.name_addr(), rival, other.short_name_addr());
        exe::text_set_string(out, 0xde1f64 as *const u8);
        exe::text_add_link(out, team as *const u8, 0x7d5, c);
        exe::text_add_link(out, rival as *const u8, 0x7d5, parent);
        exe::text_add_link(out, comp.name_addr() as *const u8, 0x7d0, comp);
        // fix (DEFEITOS_DO_ORIGINAL 0x48ee40): the original's link carried the competition record at the parent CLUB's
        // index (slot 2 × 0x6b), not the other competition's (slot 3)
        fixed!("0x48ee40", "reserve relegation news: the link opens competition {:#x}", other.addr());
        exe::text_add_link(out, other.short_name_addr() as *const u8, 0x7d0, other);
        return;
    }
    let team = c.addr() + club::SHORT_NAME;
    let cg = c.short_gender_name() as i8 as i32;
    let name = match (body != 0, kind) {
        (true, _) => {
            covered!("cx01_3 override text: promotion refused");
            lang_sprintf(0xde1f64, 0x99be70, cg, cg, comp.gender_name() as i8 as i32, comp.gender_name() as i8 as i32, team, comp.name_addr());
            Some(comp.name_addr())
        }
        (false, 1) => {
            covered!("cx01_3 override text: relegated headline");
            let sg = comp.short_gender_name() as i8 as i32;
            lang_sprintf(0xde1f64, 0x99be0c, cg, cg, sg, sg, team, comp.short_name_addr());
            Some(comp.short_name_addr())
        }
        _ => {
            covered!("cx01_3 override text: not promoted headline");
            lang_sprintf(0xde1f64, 0x99bddc, cg, cg, team);
            None
        }
    };
    exe::text_set_string(out, 0xde1f64 as *const u8);
    exe::text_add_link(out, team as *const u8, 0x7d5, c);
    if let Some(name) = name {
        exe::text_add_link(out, name as *const u8, 0x7d0, comp);
    }
}

/// Stores a club's three stage codes in the competition statistics: a stage (`STAGE_INDEX` not 0xff) passes the call on
/// to its parent competition's `SET_CLUB_PROGRESS` (the object of its competition id in `G_COMP_OBJECT_TABLE`, not
/// checked for null); otherwise the club's entry in the statistics (`exe::comp_stats_find_club_entry`) gets the codes as
/// its current, best and worst positions. The second argument is not read.
/// Original: `Comp::set_club_progress` (0x48e380, comp.cpp, thiscall, ret 0x14).
pub(crate) unsafe extern "thiscall" fn comp_set_club_progress(this: usize, club: usize, arg: u32, current: u32, best: u32, worst: u32) {
    let comp = League(this);
    if comp.stage_index() != 0xff {
        covered!("cx01_3 progress to the parent");
        let parent = read_usize(read_usize(G_COMP_OBJECT_TABLE) + read_u32(comp.competition().addr()) as usize * 4);
        let set: unsafe extern "thiscall" fn(usize, usize, u32, u32, u32, u32) = core::mem::transmute(read_usize(read_usize(parent) + comp_vtable::SET_CLUB_PROGRESS));
        set(parent, club, arg, current, best, worst);
        return;
    }
    covered!("cx01_3 progress in the statistics");
    let entry = exe::comp_stats_find_club_entry(comp.comp_stats(), club);
    write_progress_codes(entry, current as u8, best as u8, worst as u8);
}

/// Comparer for `comp_send_promotion_relegation_override_news`: it delivers the news (cannot run twice); only the
/// original runs.
pub(crate) unsafe extern "thiscall" fn compare_comp_send_promotion_relegation_override_news(this: usize, other: usize, club: usize, parent: usize, kind: u32) {
    original_fn::<unsafe extern "thiscall" fn(usize, usize, usize, usize, u32)>(IDX_COMP_SEND_PROMOTION_RELEGATION_OVERRIDE_NEWS)(this, other, club, parent, kind)
}

/// Comparer for `comp_write_promotion_relegation_override_news_text` (`compare_text_writer`).
pub(crate) unsafe extern "thiscall" fn compare_comp_write_promotion_relegation_override_news_text(this: usize, news: usize, body: u32, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_COMP_WRITE_PROMOTION_RELEGATION_OVERRIDE_NEWS_TEXT);
    compare_text_writer(out, || o(this, news, body, out), |t| comp_write_promotion_relegation_override_news_text(this, news, body, t),
        || format!("comp_write_promotion_relegation_override_news_text({:#x}, news {:#x}, body {})", this, news, body));
}

/// Comparer for `comp_set_club_progress`: the three position bytes of the club's entry in the statistics of the
/// competition that keeps them (this one, or the parent for a stage) side by side; with no statistics or no entry,
/// only the original runs.
pub(crate) unsafe extern "thiscall" fn compare_comp_set_club_progress(this: usize, club: usize, arg: u32, current: u32, best: u32, worst: u32) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, u32, u32, u32)>(IDX_COMP_SET_CLUB_PROGRESS);
    let comp = League(this);
    let owner = if comp.stage_index() != 0xff {
        League(read_usize(read_usize(G_COMP_OBJECT_TABLE) + read_u32(comp.competition().addr()) as usize * 4))
    } else {
        comp
    };
    let stats = if owner.is_null() { 0 } else { owner.comp_stats() };
    let entry = if stats != 0 { exe::comp_stats_find_club_entry(stats, club) } else { 0 };
    if entry == 0 {
        return o(this, club, arg, current, best, worst);
    }
    let (_, _, same, mo, mr) = crate::comparison::side_by_side(&[(entry + comp_stats_club::CURRENT_POSITION, 3)], || o(this, club, arg, current, best, worst),
        || comp_set_club_progress(this, club, arg, current, best, worst));
    SCOREBOARD.record(same, || format!("comp_set_club_progress({:#x}, club {:#x}, {}, {}, {}): original {:x?} rust {:x?}", this, club, current as u8, best as u8, worst as u8, mo, mr));
}

/// Tells whether a club is still in contention in a competition (1/0).
///
/// Never in contention (0) when there is no reserve competition object (`G_RESERVE_COMP`) or the competition is a
/// reserve or minor one (`exe::comp_is_reserve_or_minor_comp`), nor when there is no friendly object (`G_FRIENDLY`) or
/// the competition is a friendly one. A stage (`STAGE_INDEX` not 0xff) answers 1. Otherwise 0 when the club's entry in
/// the statistics has equal best and worst positions other than 0 (its place is decided); then the stages are searched
/// from the current one (`CURRENT_STAGE`, as a signed byte) back to the competition itself (−1): in a cup stage
/// (`COMP_TYPE` 1) a club in the team table (6-byte entries, `TEAM_COUNT`) answers 1; in a league stage (2) a club in
/// the table (`league_table_row::SIZE` rows, `CLUB_COUNT`) answers 0 when its status is decided (0xfe, 7, 6 or 5),
/// otherwise whether its best and worst possible positions still differ. A club found nowhere, or a current stage below
/// −1, answers 1.
/// Original: `Comp::is_club_still_in_contention` (0x48f150, comp.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn comp_is_club_still_in_contention(this: usize, club: usize) -> u32 {
    let comp = League(this);
    let reserve = read_usize(G_RESERVE_COMP);
    if reserve == 0 || exe::comp_is_reserve_or_minor_comp(reserve, comp.competition()) != 0 {
        return 0;
    }
    let friendly = read_usize(G_FRIENDLY);
    if friendly == 0 || exe::friendly_is_friendly_competition(friendly, comp.competition()) != 0 {
        return 0;
    }
    if comp.stage_index() != 0xff {
        return 1;
    }
    if comp.comp_stats() != 0 {
        let entry = CompStatsClub(exe::comp_stats_find_club_entry(comp.comp_stats(), club));
        if !entry.is_null() && entry.best_position() == entry.worst_position() && entry.best_position() != 0 {
            covered!("cx01_4 contention: place decided");
            return 0;
        }
    }
    let mut k = comp.current_stage() as u8 as i8;
    while k >= -1 {
        let stage = League(if k == -1 { this } else { read_usize(comp.stages() + k as isize as usize * 4) });
        let n = stage.club_count(); // the cup's TEAM_COUNT at the same offset
        match stage.comp_type() {
            1 => {
                let teams = Cup(stage.addr()).team_table();
                for i in 0..n.max(0) as usize {
                    if teams != 0 && read_usize(teams + 6 * i) == club {
                        covered!("cx01_4 contention: in a cup");
                        return 1;
                    }
                }
            }
            2 => {
                for i in 0..n.max(0) as usize {
                    let table = stage.table();
                    if table != 0 && read_usize(table + league_table_row::SIZE * i) == club {
                        covered!("cx01_4 contention: in a league");
                        let row = table + league_table_row::SIZE * i;
                        return match read_u8(row + league_table_row::STATUS) {
                            0xfe | 7 | 6 | 5 => 0,
                            _ => (read_u8(row + league_table_row::BEST_POSSIBLE_POSITION) != read_u8(row + league_table_row::WORST_POSSIBLE_POSITION)) as u32,
                        };
                    }
                }
            }
            _ => {}
        }
        k -= 1;
    }
    1
}

/// Writes into `out` (8 bytes) the date of the competition's first scheduled entry and returns `out`.
///
/// Asks the competition for its whole schedule (`comp_vtable::CREATE_SCHEDULE` with stage −1). With one, the first
/// entry's date: in a league-style schedule (the flag set by the call) the day word +0 and the year word +2, otherwise
/// the day word +3 and the signed year byte +5, each year relative to the competition's `YEAR`
/// (`exe::new_date`), copied over the default date (`exe::date_date_54a110`, `exe::date_operator_3d`); the schedule is
/// freed. Without one, the default date.
/// Original: `Comp::get_first_schedule_date` (0x48f340, comp.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn comp_get_first_schedule_date(this: usize, out: usize) -> usize {
    let comp = League(this);
    let mut date = [0u8; 8];
    exe::date_date_54a110(date.as_mut_ptr() as usize);
    let (mut rounds, mut extra, mut league) = (0i16, 0i16, 0i32);
    let schedule: unsafe extern "thiscall" fn(usize, i32, *mut i16, *mut i16, *mut i32) -> usize = core::mem::transmute(read_usize(read_usize(this) + comp_vtable::CREATE_SCHEDULE));
    let s = schedule(this, -1, &mut rounds, &mut extra, &mut league);
    if s != 0 {
        let (day, year) = if league != 0 {
            covered!("cx01_4 first date of a league schedule");
            (read_u16(s), read_u16(s + 2).wrapping_add(comp.year() as u16))
        } else {
            covered!("cx01_4 first date of a cup schedule");
            (read_u16(s + 3), (read_u8(s + 5) as i8 as i16 as u16).wrapping_add(comp.year() as u16))
        };
        let (mut first, mut scratch) = ([0u8; 8], [0u8; 8]);
        exe::new_date(first.as_mut_ptr() as usize, day as u32, year as u32);
        exe::date_operator_3d(date.as_mut_ptr() as usize, scratch.as_mut_ptr() as usize, first.as_ptr() as usize);
        exe::crt_free(s);
    }
    core::ptr::copy_nonoverlapping(date.as_ptr(), out as *mut u8, 8);
    out
}

/// Comparer for `comp_is_club_still_in_contention` (the value).
pub(crate) unsafe extern "thiscall" fn compare_comp_is_club_still_in_contention(this: usize, club: usize) -> u32 {
    let r = original_fn::<unsafe extern "thiscall" fn(usize, usize) -> u32>(IDX_COMP_IS_CLUB_STILL_IN_CONTENTION)(this, club);
    let n = comp_is_club_still_in_contention(this, club);
    SCOREBOARD.record(r == n, || format!("comp_is_club_still_in_contention({:#x}, club {:#x}): original {} rust {}", this, club, r, n));
    r
}

/// Comparer for `comp_get_first_schedule_date`: the original into `out` and the copy into a local date; the 8 bytes and
/// the return (the copy's own local) must match. A cup must not build its round table twice (the Cup.cpp box): there
/// only the original runs.
pub(crate) unsafe extern "thiscall" fn compare_comp_get_first_schedule_date(this: usize, out: usize) -> usize {
    let r = original_fn::<unsafe extern "thiscall" fn(usize, usize) -> usize>(IDX_COMP_GET_FIRST_SCHEDULE_DATE)(this, out);
    if League(this).comp_type() != 2 {
        return r;
    }
    let mut mine = [0u8; 8];
    let n = comp_get_first_schedule_date(this, mine.as_mut_ptr() as usize);
    let theirs = core::slice::from_raw_parts(out as *const u8, 8);
    SCOREBOARD.record(r == out && n == mine.as_ptr() as usize && theirs == mine, || format!("comp_get_first_schedule_date({:#x}): original {:x?} rust {:x?}", this, theirs, mine));
    r
}

/// An amount of money as the news show it: `Cash::get_display_amount` (flags 6) formatted by `cash_format_money` into a
/// 30-byte buffer.
pub(crate) unsafe fn news_money_text(amount: u32) -> [u8; 0x1e] {
    let mut money = [0u8; 0x1e];
    exe::cash_format_money(money.as_mut_ptr() as usize, 0x1e, exe::cash_get_display_amount(&amount, 6), 6);
    money
}

/// The competition record with id `id` (`G_CLUB_COMP_TABLE`, 0x6b bytes each).
pub(crate) unsafe fn competition_record(id: u32) -> Competition {
    Competition(read_usize(G_CLUB_COMP_TABLE).wrapping_add((id as usize).wrapping_mul(0x6b)))
}

/// The Comp base vtable.
pub(crate) const COMP_VTABLE: u32 = 0x9689e8;

/// Destroys the Comp base object (`drop_comp_buffers`).
/// Original: `Comp::~Comp` (0x48c650, comp.cpp, thiscall, ret 0).
pub(crate) unsafe extern "thiscall" fn drop_comp(this: usize) {
    covered!("cx01_14 comp destroyed");
    drop_comp_buffers(this);
}

/// The scalar deleting destructor of a plain Comp: its buffers (`drop_comp_buffers`) and, with bit 0 of `flags`, the
/// object itself (`exe::crt_operator_delete`). Returns the object.
/// Original: `Comp::scalar_deleting_destructor` (0x48c600, comp.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn delete_comp(this: usize, flags: u32) -> usize {
    drop_comp_buffers(this);
    if flags as u8 & 1 != 0 {
        exe::crt_operator_delete(this);
    }
    this
}

/// The comparers of the destructors and of the two base virtuals: they free memory or show the error box (cannot run
/// twice); only the original runs.
pub(crate) unsafe extern "thiscall" fn compare_drop_comp(this: usize) {
    original_fn::<unsafe extern "thiscall" fn(usize)>(IDX_DROP_COMP)(this)
}

pub(crate) unsafe extern "thiscall" fn compare_delete_comp(this: usize, flags: u32) -> usize {
    original_fn::<unsafe extern "thiscall" fn(usize, u32) -> usize>(IDX_DELETE_COMP)(this, flags)
}

/// Writes a club's progress in a competition into `out` (of `size` bytes): a stage that belongs to a group set
/// (`exe::comp_util_get_parent_stage_id` not −1) gives "Qualified From Groups" (status 0, 6, 7 or 8; gendered by the
/// competition's long name) or "Group Stage"; otherwise status 1 gives "Winners"; with no stage nor round, status 2
/// "Runners Up" and 3 "Third Placed"; anything else the stage and round name (`exe::comp_util_format_stage_round_name`).
/// A buffer under 30 bytes shows the comp.cpp error box (line 0x1d5). The texts go through `FN_LANGLIB_SPRINTF`.
/// Original: `Comp::write_progress_text` (0x48cab0, comp.cpp, thiscall, ret 0x18).
pub(crate) unsafe extern "thiscall" fn comp_write_progress_text(_this: usize, out: usize, size: i32, stage: u32, round: u32, status: u32, comp: usize) {
    if size < 0x1e {
        show_error_at(COMP_SOURCE_FILE, 0x1d5);
        return;
    }
    let lang_sprintf: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_LANGLIB_SPRINTF);
    let (stage, round, status) = (stage as u16 as i16, round as u16 as i16, status as u8);
    if exe::comp_util_get_parent_stage_id(stage as i32) != -1 {
        if matches!(status, 0 | 6 | 7 | 8) {
            let gender = Competition(comp).gender_name() as i8 as i32;
            lang_sprintf(out, 0x99b7d8, gender, 0xad9c64usize); // "Qualified {}<%s - Ignore>From Groups"
        } else {
            lang_sprintf(out, 0x99b800); // "Group Stage"
        }
        return;
    }
    let fixed = match status {
        1 => Some(0x99b7d0usize), // "Winners"
        2 if stage == 0 && round == 0 => Some(0x99b7c4), // "Runners Up"
        3 if stage == 0 && round == 0 => Some(0x99b7b4), // "Third Placed"
        _ => None,
    };
    match fixed {
        Some(text) => {
            lang_sprintf(out, text);
        }
        None => {
            exe::comp_util_format_stage_round_name(stage as i32, round as i32, out, size as u32, 0);
        }
    }
}

/// Writes a short label for a club into `out` and returns `out`: first an empty text; then, in the friendly competition
/// itself (the friendly object's competition record) or, elsewhere, in its main competition's stage `stage` (−1 the
/// main one; outside −1..`CURRENT_STAGE` the comp.cpp error box, line 0x607), a league stage gives the club's table
/// position as an ordinal (`exe::utils_format_ordinal`; a club not found gives the club count, an empty table 0); a club
/// competition (`CLUB_SIDES` 1 of this one) gives its division's three-letter name, a national one (2) its nation's.
/// Original: `Comp::get_club_label_text` (0x48dfa0, comp.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn comp_get_club_label_text(this: usize, out: usize, club: usize, stage: i32) -> usize {
    let comp = League(this);
    let sprintf: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_CRT_SPRINTF);
    sprintf(out, 0xad9c64); // the empty text
    let friendly = read_usize(G_FRIENDLY);
    let owner = if friendly != 0 && comp.competition().addr() == read_usize(friendly + 4) {
        comp
    } else {
        let main = League(read_usize(read_usize(G_COMP_OBJECT_TABLE) + read_u32(comp.competition().addr()) as usize * 4));
        if stage < -1 || stage > main.current_stage() as i32 {
            show_error_at(COMP_SOURCE_FILE, 0x607);
            return out;
        }
        if stage > -1 { League(read_usize(main.stages() + 4 * stage as usize)) } else { main }
    };
    let copy = |text: usize| core::ptr::copy_nonoverlapping(text as *const u8, out as *mut u8, c_string_bytes(text).len() + 1);
    if owner.comp_type() == 2 {
        let mut position = 0i32;
        let mut k = 0i32;
        while k < owner.club_count() as i32 {
            position = k + 1;
            if read_usize(exe::league_get_table_row(owner, k)) == club {
                break;
            }
            k += 1;
        }
        covered!("cx01_15 club label: league position");
        copy(exe::utils_format_ordinal(position, -1));
        return out;
    }
    match comp.club_sides() {
        1 => {
            let division = Club(club).division();
            if !division.is_null() {
                copy(division.addr() + club::NATION); // the division's three-letter name [inference]
            }
        }
        2 => {
            let nation = Club(club).nation();
            if !nation.is_null() {
                copy(nation.addr() + nation::THREE_LETTER_NAME);
            }
        }
        _ => {}
    }
    out
}

/// Builds a date-sorted list of every match day of every stage of the competition and returns it (null when there is
/// none, `*count` then left at 1000).
///
/// `Comp::build_match_date_list(&count)` (thiscall, ret 4; SEH frame only for the dates). `*count` = 1000 and a list
/// of 1000 20-byte entries (`exe::crt_malloc`; none: the comp.cpp error box, line 0x3dd, and null). For each stage from
/// −1 below `STAGE_COUNT`, its schedule (`comp_vtable::CREATE_SCHEDULE`): a league schedule (0x41-byte rounds) gives,
/// per round, the round's slot dates (`add_round_slot_dates` from +0xb, code 0) and its own date (day +0, year +2,
/// relative to `YEAR`); a cup schedule (0x68-byte rounds) gives, per round, the slot dates of a round with the 0x100
/// tie rule (from +0x29, with the round code), then for a two-legged round its date with the code + 3 and the date
/// +0x22 days later with the code + 4, or else its date with the code. The schedule is freed. With entries, `*count` =
/// their number, the list shrunk to them (`exe::crt_realloc`; failing: the box of line 0x497 and null) and sorted
/// (`exe::crt_qsort` with `comp_compare_fixture_list_entries`).
/// Defect of the original: the list holds 1000 entries and is not bounds checked.
/// Original: `Comp::build_match_date_list` (0x48d500, comp.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn comp_build_match_date_list(this: usize, count: usize) -> usize {
    let comp = League(this);
    write_u32(count, 1000);
    let list = exe::crt_malloc(1000 * 0x14);
    if list == 0 {
        show_error_at(COMP_SOURCE_FILE, 0x3dd);
        return 0;
    }
    let mut n = 0usize;
    let mut stage = -1i32;
    while stage < comp.stage_count() as i32 {
        let schedule: unsafe extern "thiscall" fn(usize, i32, *mut i16, *mut i16, *mut i32) -> usize = core::mem::transmute(read_usize(read_usize(this) + comp_vtable::CREATE_SCHEDULE));
        let (mut rounds, mut label, mut league) = (0i16, 0i16, 0i32);
        let s = schedule(this, stage, &mut rounds, &mut label, &mut league);
        if s != 0 {
            for r in 0..rounds.max(0) as usize {
                let mut date = [0u8; 8];
                let d = date.as_mut_ptr() as usize;
                if league != 0 {
                    let rec = s + r * 0x41;
                    exe::new_date(d, read_u16(rec) as u32, read_u16(rec + 2).wrapping_add(comp.year() as u16) as u32);
                    add_round_slot_dates(list, &mut n, comp, stage, r as i32, d, rec + league_round_date::TV_SLOT_KIND, read_u8(rec + 4), label, 0);
                    write_match_date_entry(list, &mut n, comp, stage, r as i32, d, label, 0);
                } else {
                    let round = CupRound(s + r * cup_round::SIZE);
                    exe::new_date(d, round.day() as u16 as u32, (round.year_offset() as i8 as i16).wrapping_add(comp.year()) as u16 as u32);
                    if round.tie_rules() as u16 & 0x100 != 0 {
                        add_round_slot_dates(list, &mut n, comp, stage, r as i32, d, round.addr() + cup_round::SLOT_CODE, round.time_slice(), label, round.round_code());
                    }
                    if round.legs() == 2 {
                        write_match_date_entry(list, &mut n, comp, stage, r as i32, d, label, round.round_code().wrapping_add(3));
                        let (mut later, mut scratch, mut second) = ([0u8; 8], [0u8; 8], [0u8; 8]);
                        exe::date_date_54a110(second.as_mut_ptr() as usize);
                        let l = exe::date_add_days(d, later.as_mut_ptr() as usize, round.leg_gap_days() as i8 as i16 as u16 as u32);
                        exe::date_operator_3d(second.as_mut_ptr() as usize, scratch.as_mut_ptr() as usize, l);
                        write_match_date_entry(list, &mut n, comp, stage, r as i32, second.as_ptr() as usize, label, round.round_code().wrapping_add(4));
                    } else {
                        write_match_date_entry(list, &mut n, comp, stage, r as i32, d, label, round.round_code());
                    }
                }
            }
            exe::crt_free(s);
        }
        stage += 1;
    }
    if n == 0 {
        return 0;
    }
    covered!("cx01_15 match date list");
    write_u32(count, n as u32);
    let list = exe::crt_realloc(list, (n * 0x14) as u32);
    if list == 0 {
        show_error_at(COMP_SOURCE_FILE, 0x497);
        return 0;
    }
    exe::crt_qsort(list, n as u32, 0x14, 0x48da90usize); // comp_compare_fixture_list_entries
    list
}

/// qsort order of two match date entries: the earlier year, then day; then the competition of higher reputation; then
/// the stage and round labels (form 1, written into the two shared text buffers by
/// `exe::comp_util_format_comp_stage_round_label`), as an unsigned byte comparison (−1, 0 or 1).
/// Original: `comp_compare_fixture_list_entries` (0x48da90, comp.cpp, cdecl).
pub(crate) unsafe extern "C" fn comp_compare_fixture_list_entries(a: *const usize, b: *const usize) -> i32 {
    let (a, b) = (a as usize, b as usize);
    for at in [0xe, 0xc] {
        let (x, y) = (read_i16(a + at), read_i16(b + at));
        if x != y {
            return if x > y { 1 } else { -1 };
        }
    }
    let reputation = |e: usize| read_i16(read_usize(G_CLUB_COMP_TABLE) + read_u32(e + 8) as usize * 0x6b + competition::REPUTATION) as i32;
    let by_reputation = reputation(b) - reputation(a);
    if by_reputation != 0 {
        return by_reputation;
    }
    // simplification: the original pushes the label words with stale high halves; the label reads the words
    exe::comp_util_format_comp_stage_round_label(0usize, read_u16(a + match_date_entry::STAGE_LABEL) as u32, read_u16(a + match_date_entry::ROUND_CODE) as u32, 1, 0xde1f64 as *mut u8, 1000);
    exe::comp_util_format_comp_stage_round_label(0usize, read_u16(b + match_date_entry::STAGE_LABEL) as u32, read_u16(b + match_date_entry::ROUND_CODE) as u32, 1, SECOND_TEXT_BUFFER as *mut u8, 1000);
    match c_string_bytes(0xde1f64).cmp(&c_string_bytes(SECOND_TEXT_BUFFER)) {
        core::cmp::Ordering::Equal => 0,
        core::cmp::Ordering::Less => -1,
        core::cmp::Ordering::Greater => 1,
    }
}

/// Comparer for `comp_write_progress_text`: the original into `out` and the copy into a local buffer of the same size;
/// the texts must match (a buffer under 30 bytes, the error box: only the original).
pub(crate) unsafe extern "thiscall" fn compare_comp_write_progress_text(this: usize, out: usize, size: i32, stage: u32, round: u32, status: u32, comp: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, i32, u32, u32, u32, usize)>(IDX_COMP_WRITE_PROGRESS_TEXT);
    if size < 0x1e {
        return o(this, out, size, stage, round, status, comp);
    }
    let mut mine = vec![0u8; size as usize];
    comp_write_progress_text(this, mine.as_mut_ptr() as usize, size, stage, round, status, comp);
    o(this, out, size, stage, round, status, comp);
    let (a, b) = (c_string_bytes(out), c_string_bytes(mine.as_ptr() as usize));
    SCOREBOARD.record(a == b, || format!("comp_write_progress_text(stage {}, round {}, status {}): original {:?} rust {:?}", stage as i16, round as i16, status as u8,
        String::from_utf8_lossy(&a), String::from_utf8_lossy(&b)));
}

/// Comparer for `comp_get_club_label_text`: the original into `out` and the copy into a local buffer; the texts and the
/// returns (each its own buffer) must match. A stage out of range (the error box): only the original.
pub(crate) unsafe extern "thiscall" fn compare_comp_get_club_label_text(this: usize, out: usize, club: usize, stage: i32) -> usize {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, usize, i32) -> usize>(IDX_COMP_GET_CLUB_LABEL_TEXT);
    let mut mine = [0u8; 0x100];
    let main = League(read_usize(read_usize(G_COMP_OBJECT_TABLE) + read_u32(League(this).competition().addr()) as usize * 4));
    if !main.is_null() && (stage < -1 || stage > main.current_stage() as i32) {
        return o(this, out, club, stage);
    }
    let n = comp_get_club_label_text(this, mine.as_mut_ptr() as usize, club, stage);
    let r = o(this, out, club, stage);
    let (a, b) = (c_string_bytes(out), c_string_bytes(mine.as_ptr() as usize));
    SCOREBOARD.record(r == out && n == mine.as_ptr() as usize && a == b, || format!("comp_get_club_label_text({:#x}, club {:#x}, stage {}): original {:?} rust {:?}", this, club, stage,
        String::from_utf8_lossy(&a), String::from_utf8_lossy(&b)));
    r
}

/// Comparer for `comp_build_match_date_list`: the original's list and the copy's (freed afterwards) must hold the same
/// entries and counts.
pub(crate) unsafe extern "thiscall" fn compare_comp_build_match_date_list(this: usize, count: usize) -> usize {
    let r = original_fn::<unsafe extern "thiscall" fn(usize, usize) -> usize>(IDX_COMP_BUILD_MATCH_DATE_LIST)(this, count);
    let theirs = read_u32(count);
    let mut mine_count = 0u32;
    let n = comp_build_match_date_list(this, &mut mine_count as *mut u32 as usize);
    let entries = |p: usize, k: u32| if p != 0 { core::slice::from_raw_parts(p as *const u8, k as usize * 0x14).to_vec() } else { Vec::new() };
    let same = (r == 0) == (n == 0) && theirs == mine_count && entries(r, theirs) == entries(n, mine_count);
    if n != 0 {
        exe::crt_free(n);
    }
    SCOREBOARD.record(same, || format!("comp_build_match_date_list({:#x}): original {} entries, rust {}", this, theirs, mine_count));
    r
}

/// The Comp base part of the destructors: the Comp vtable back, the entrant book (+0x14) freed (left as it is) and the
/// second owned buffer (+0x18) freed and cleared.
pub(crate) unsafe fn drop_comp_buffers(this: usize) {
    let this = League(this);
    let comp = this;
    write_u32(this.addr(), 0x9689e8); // the Comp vtable
    if comp.entrant_book() != 0 {
        exe::crt_free(comp.entrant_book());
    }
    if read_usize(this.addr() + league::AVERAGE_POINTS) != 0 {
        exe::crt_free(read_usize(this.addr() + league::AVERAGE_POINTS));
        write_usize(this.addr() + league::AVERAGE_POINTS, 0);
    }
}

/// One 20-byte entry of the match date list: +0 the stage, +4 the round, +8 the competition id, +0xc the day, +0xe the
/// year, +0x10 the stage label (the schedule's extra word) and +0x12 the round code.
pub(crate) unsafe fn write_match_date_entry(list: usize, n: &mut usize, comp: League, stage: i32, round: i32, date: usize, label: i16, code: i16) {
    let e = list + *n * 0x14;
    write_i32(e, stage);
    write_i32(e + 4, round);
    write_u32(e + 8, read_u32(comp.competition().addr()));
    write_u16(e + match_date_entry::DAY, read_u16(date));
    write_u16(e + match_date_entry::YEAR, read_u16(date + 2));
    write_i16(e + match_date_entry::STAGE_LABEL, label);
    write_i16(e + match_date_entry::ROUND_CODE, code);
    *n += 1;
}

/// The extra match days of a round: up to eight 7-byte slots from `slots` (a slot type 0xff ends them); a slot of type
/// 3 moves the round date to its weekday (`exe::date_get_nearest_weekday` with the slot's signed byte −2) and, unless
/// that is the same day with the same time slice as the round (`time_slice`), gives an entry with `code`.
pub(crate) unsafe fn add_round_slot_dates(list: usize, n: &mut usize, comp: League, stage: i32, round: i32, date: usize, slots: usize, team_slice: u8, label: i16, code: i16) {
    let mut moved = [0u8; 8];
    exe::date_date_54a110(moved.as_mut_ptr() as usize);
    for k in 0..8 {
        let slot = slots + 7 * k;
        match read_u8(slot) {
            0xff => break,
            3 => {
                // simplification: the original pushes the weekday word with stale high bytes; the date routine reads the word
                exe::date_get_nearest_weekday(date, read_u8(slot - 2) as i8 as i16 as u16 as u32, moved.as_mut_ptr() as usize);
                let m = moved.as_ptr() as usize;
                if read_u16(m) == read_u16(date) && read_u16(m + 2) == read_u16(date + 2) && read_u8(slot - 1) == team_slice {
                    continue;
                }
                write_match_date_entry(list, n, comp, stage, round, m, label, code);
            }
            _ => {}
        }
    }
}

/// The second shared text buffer (after 0xde1f64), used by the fixture list order.
pub(crate) const SECOND_TEXT_BUFFER: usize = 0xde234c;

/// "E:\dev\CM3\cm3 00-01\cm3\code\comp\comp.cpp" and "...\comp_util.cpp", for the error boxes.
pub(crate) const COMP_SOURCE_FILE: usize = 0x99b80c;

/// qsort order of two relegation average rows: the higher points average first; an unordered pair (NaN) or a lower
/// average after; equal averages by the club pointer, ascending (the difference of the pointers).
/// Original: `comp_compare_average_rows` (0x48f410, comp.cpp, cdecl).
pub(crate) unsafe extern "C" fn comp_compare_average_rows(a: *const usize, b: *const usize) -> i32 {
    let (a, b) = (a as usize, b as usize);
    let (x, y) = (read_f32(a + AVERAGE_ROW_POINTS_AVERAGE), read_f32(b + AVERAGE_ROW_POINTS_AVERAGE));
    if x > y {
        return -1;
    }
    if !(x >= y) {
        return 1;
    }
    covered!("cx01_8 averages equal");
    read_u32(a).wrapping_sub(read_u32(b)) as i32
}

/// qsort order of two relegation average rows by the points of one season column (`AVERAGE_SORT_SEASON`, 0..3; any
/// other answers 0): more points first, equal points by the club pointer, ascending.
/// Defect of the original: column 3 reads the word at +0x13, past the 0x13-byte row (the next row's first bytes).
/// Original: `comp_compare_average_rows_by_season` (0x48f450, comp.cpp, cdecl).
pub(crate) unsafe extern "C" fn comp_compare_average_rows_by_season(a: *const usize, b: *const usize) -> i32 {
    let (a, b) = (a as usize, b as usize);
    let season = read_i8(AVERAGE_SORT_SEASON);
    if !(0..=3).contains(&season) {
        return 0;
    }
    let column = AVERAGE_ROW_SEASON_POINTS + 3 * season as usize;
    let (x, y) = (read_i16(a + column), read_i16(b + column));
    if x > y {
        return -1;
    }
    if x < y {
        return 1;
    }
    covered!("cx01_8 season points equal");
    read_u32(a).wrapping_sub(read_u32(b)) as i32
}

/// The relegation average row (0x13 bytes): the club +0, the points average +4 (float) and, from +0xa, the season
/// columns 3 bytes apart, each beginning with its points word.
pub(crate) const AVERAGE_ROW_POINTS_AVERAGE: usize = 0x4;

pub(crate) const AVERAGE_ROW_SEASON_POINTS: usize = 0xa;

/// The season column the by-season order compares (a signed byte the Argentine second division sets to 2).
pub(crate) const AVERAGE_SORT_SEASON: usize = 0xadae04;

/// Rule: a competition without its own save has nothing extra to write.
///
/// `shared_noop_ret4_48cea0(file)`: does nothing and drops its argument. Slot 0x24 of 147 competition vtables (the
/// extra save data), slot `comp_vtable::SAVE_TO_TEMP_FILE` of Comp itself and slot 0x10 of the Korean awards.
/// Original: `shared_noop_ret4_48cea0` (0x48cea0, comp.cpp, thiscall, ret 0x4).
pub(crate) unsafe extern "thiscall" fn comp_shared_noop_ret4(_this: usize, _file: usize) {}

/// Rule: a competition without its own load has nothing extra to read and reports 0.
///
/// `shared_return_zero_ret4(file)`: returns 0 and drops its argument. Slot 0x20 of 147 competition vtables (the extra
/// load data) and slot 0x18 of Comp itself.
/// Original: `shared_return_zero_ret4` (0x48ceb0, comp.cpp, thiscall, ret 0x4).
pub(crate) unsafe extern "thiscall" fn comp_shared_return_zero_ret4(_this: usize, _file: usize) -> u32 {
    0
}

/// Comparer for `comp_shared_noop_ret4`: the original, then the copy (both empty).
pub(crate) unsafe extern "thiscall" fn compare_comp_shared_noop_ret4(this: usize, file: usize) {
    original_fn::<unsafe extern "thiscall" fn(usize, usize)>(IDX_COMP_SHARED_NOOP_RET4)(this, file);
    comp_shared_noop_ret4(this, file);
}

/// Rule: a match of a competition without its own rule has importance 20.
///
/// `Comp::get_match_importance(fixture, side, out)`: returns 20 in `al` (only the low byte is written) and leaves `out`
/// alone. Slot `comp_vtable::GET_MATCH_IMPORTANCE` of Comp, Friendly, the two France sub-competitions and the two
/// CD-check placeholders; League and Cup override it. The only reader is `get_fixture_match_importance` (0x48e190),
/// called by `record_match_result`, which returns early for friendlies.
/// Original: `Comp::get_match_importance` (0x48c5f0, comp.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn comp_get_match_importance(_this: usize, _fixture: usize, _side: u32, _out: usize) -> u8 {
    20
}

/// Rule: a competition without its own schedule has none.
///
/// `Comp::create_schedule(stage, &rounds, &extra, &league)`: returns null and writes none of the three outputs. Slot
/// `comp_vtable::CREATE_SCHEDULE` of Comp, Friendly, the two France sub-competitions and the two CD-check placeholders;
/// League and Cup override it.
/// Original: `Comp::create_schedule` (0x48c6a0, comp.cpp, thiscall, ret 0x10).
pub(crate) unsafe extern "thiscall" fn comp_create_schedule(_this: usize, _stage: u32, _rounds: usize, _extra: usize, _league: usize) -> usize {
    0
}

/// Rule: a competition without its own announcements announces nothing.
///
/// `Comp::announce_team_status(a, b, c, d, e)`: returns 0 and touches nothing. Slot
/// `comp_vtable::ANNOUNCE_TEAM_STATUS` of Comp, Friendly, the two France sub-competitions and the two CD-check
/// placeholders; League and Cup override it (and call their own).
/// Original: `Comp::announce_team_status` (0x48c6b0, comp.cpp, thiscall, ret 0x14).
pub(crate) unsafe extern "thiscall" fn comp_announce_team_status(_this: usize, _a: u32, _b: u32, _c: u32, _d: u32, _e: u32) -> u32 {
    0
}

/// Rule: the base competition takes a result without recording anything and reports it accepted.
///
/// `Comp::add_result(fixture, flag)`: returns 1 and touches nothing. Only the vtable of Comp itself (0x9689e8, slot
/// `comp_vtable::ADD_RESULT`) holds it; every live competition (League, Cup and their subclasses) overrides the slot,
/// so it could only run on an object between the Comp constructor and its subclass's, and no virtual call happens there.
/// Original: `Comp::add_result` (0x48c690, comp.cpp, thiscall, ret 0x8).
pub(crate) unsafe extern "thiscall" fn comp_add_result(_this: usize, _fixture: usize, _flag: u32) -> u32 {
    1
}

/// Rule: the base competition is never complete.
///
/// `Comp::check_complete(a, b)`: returns 0 in `al` (`xor al, al`: only the low byte is written). Only the vtable of
/// Comp itself (0x9689e8, slot `comp_vtable::CHECK_COMPLETE`) holds it; League, Cup and the other live competitions
/// override it.
/// Original: `Comp::check_complete` (0x48ce60, comp.cpp, thiscall, ret 0x8).
pub(crate) unsafe extern "thiscall" fn comp_check_complete(_this: usize, _a: u32, _b: u32) -> u8 {
    0
}

/// Rule: the base competition has nothing to do on a day and reports success.
///
/// `Comp::update_for_date(date)` (the date passed as two dwords): returns 1 in `al` (only the low byte is written).
/// Only the vtable of Comp itself (0x9689e8, slot `comp_vtable::UPDATE_FOR_DATE`) holds it; League, Cup and the other
/// live competitions override it.
/// Original: `Comp::update_for_date` (0x48ce80, comp.cpp, thiscall, ret 0x8).
pub(crate) unsafe extern "thiscall" fn comp_update_for_date(_this: usize, _day: u32, _year: u32) -> u8 {
    1
}

/// Rule: a shared body that returns 1.
///
/// `shared_return_one()`: returns 1 in `eax` and pops nothing (so it serves thiscall slots with no arguments and cdecl
/// calls alike). Slot `comp_vtable::SET_UP_RULES` of Comp, Friendly and the two France sub-competitions, and called
/// cdecl with the two colours of a kit by the kit choice (`kit`, 0x6d47e0) only after `shared_return_zero` (0x48ce70)
/// returned non-zero, which it never does.
/// Original: `shared_return_one` (0x48ce90, comp.cpp, thiscall, ret 0).
pub(crate) unsafe extern "thiscall" fn comp_shared_return_one(_this: usize) -> u32 {
    1
}

/// Rule: a competition without its own rule records nothing in the staff records for a club's status.
///
/// `Comp::update_staff_records_for_status(a, b, c, d, e, f)`: returns 0 and touches nothing. Slot
/// `comp_vtable::UPDATE_STAFF_RECORDS_FOR_STATUS` of Comp, Friendly, the Irish super cup, the two France
/// sub-competitions and the two CD-check placeholders; League and Cup override it.
/// Original: `Comp::update_staff_records_for_status` (0x48c6c0, comp.cpp, thiscall, ret 0x18).
pub(crate) unsafe extern "thiscall" fn comp_update_staff_records_for_status(_this: usize, _a: u32, _b: u32, _c: u32, _d: u32, _e: u32, _f: u32) -> u32 {
    0
}

/// Rule: the default table layout of a competition is 2.
///
/// `Comp::get_table_layout_type()`: returns 2 in `al` (only the low byte is written). Slot 0x50 of 182 competition
/// vtables; the competition history screens read it to add the Winners tab and choose its columns.
/// Original: `Comp::get_table_layout_type` (0x48e180, comp.cpp, thiscall, ret 0).
pub(crate) unsafe extern "thiscall" fn comp_get_table_layout_type(_this: usize) -> u8 {
    2
}

/// Rule: a shared body that returns 0.
///
/// `shared_return_zero()`: returns 0 in `eax` and pops nothing (so it serves thiscall slots with no arguments and cdecl
/// calls alike). Slot 0x2c of 183 competition vtables: the season reset test that `game_season_update_pass` (0x5d5ae0)
/// asks of every competition before its season update (non-zero: the competition is skipped), also read by
/// `update_transfer_window_news` (0x8c6bc0); and called cdecl with the two colours of each kit by the kit choice
/// (`kit`, 0x6d47e0), where non-zero would call `shared_return_one` on them (which changes nothing).
/// Original: `shared_return_zero` (0x48ce70, comp.cpp, thiscall, ret 0).
pub(crate) unsafe extern "thiscall" fn comp_shared_return_zero(_this: usize) -> u32 {
    covered!("fz_a_8 shared zero");
    0 // fz_a_8: the shared zero
}
