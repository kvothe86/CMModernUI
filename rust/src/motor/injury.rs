use super::*;

/// Unidades da fita da lesao: a 0x68d0d0 recebe o registro montado na pilha (confere o conteudo).
pub(crate) static RECORD_INJURY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// True while the injure comparison is recording calls on its tape (RECORD_INJURY flag set and tape recording).
pub(crate) fn is_recording_injury() -> bool {
    RECORD_INJURY.load(std::sync::atomic::Ordering::Relaxed) && is_recording()
}

/// { `register_injury` } (ret 0xc, injury.cpp) with the list copy injected (0x68d0d0): records the player sheet's injury in the
/// object's injury list (+0x28), returning the resulting type and severity.
///
/// With no list, it is created first (`exe::crt_operator_new`(0xe) and `exe::new_llist`). Player sheet already in the list (by id): the same type adds to the
/// severity (+5, at most 100); another type keeps the more serious one. New player sheet: the record (id, type,
/// severity) goes into the list. Returns in `tipo` and `chance` what remained.
pub(crate) unsafe fn register_injury_with(this: usize, sheet: usize, kind: *mut u8, chance: *mut u8, call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32) {
    if let Some(task) = crate::parallel::task_index() {
        return register_injury_in_task(task, this, sheet, kind, chance);
    }
    if read_usize(this + injury_fields::MATCH_HIT_LIST) == 0 {
        covered!("injury new list");
        let p = exe::crt_operator_new(0xe);
        write_usize(this + injury_fields::MATCH_HIT_LIST, if p != 0 { exe::new_llist(p) } else { 0 });
    }
    let l = Llist(read_usize(this + injury_fields::MATCH_HIT_LIST));
    l.set_cursor(((l.head() as u32)) as usize);
    let id = read_u32(sheet);
    let mut e = exe::llist_get_next(l);
    while e != 0 && *(e as *const u32) != id {
        e = exe::llist_get_next(l);
    }
    if e == 0 {
        covered!("injury recorded");
        let mut r = [0u8; 6];
        r[..4].copy_from_slice(&id.to_le_bytes());
        r[4] = *kind;
        r[5] = *chance;
        request_buffers(&[(r.as_ptr() as usize, 6)], &[]);
        call(FN_LLIST_ADD_TAIL, l.addr(), [0, 6, 0, 0, 0]);
        return;
    }
    let (t, g) = ((e + 4) as *mut u8, (e + 5) as *mut u8);
    if *t == *kind {
        covered!("injury worsened");
        *g = if *chance as i8 as i32 + *g as i8 as i32 > 0x64 { 0x64 } else { (*chance).wrapping_add(*g) };
    } else if *chance as i8 > *g as i8 {
        covered!("injury more serious");
        *g = *chance;
        *t = *kind;
    }
    *kind = *t;
    *chance = *g;
}

/// Replays a recorded list-insert call (0x68d0d0) with the last requested block as the item.
pub(crate) unsafe fn dispatch_injury_list_call(routine: usize, this: usize, a: [u32; 5]) -> u32 {
    // 0x68d0d0: the block requested last (request_buffers) is the one that goes to the list
    let p = requested_buffers().take().map_or(0, |v| v.0[0].0);
    let f: unsafe extern "thiscall" fn(usize, usize, u32) = core::mem::transmute(routine);
    f(this, p, a[1]);
    0
}

/// the record's injury in the injury list (`injury_fields::MATCH_HIT_LIST` of [0xb63d28]): same injury adds the
/// severity (up to 100), another keeps the worse; a new record goes to the list (`FN_LLIST_ADD_TAIL`, the record built
/// on the stack checked by the tape). No list: it is created first
/// Original: `register_injury` (0x62be00, injury.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn register_injury(this: usize, sheet: usize, kind: *mut u8, chance: *mut u8) {
    register_injury_with(this, sheet, kind, chance, &mut |r, t, a| dispatch_injury_list_call(r, t, a))
}

/// A player's injury during the match: `0x6d0980` (ret 0x10, `match_eng.cpp`) with the copy into the injury list
/// (`0x68d0d0`) injected; decides and applies the injury of player `p` (fitness loss, leaving the pitch, counters).
///
/// With more than 3 injuries in the match (`+0xf639`), non-zero random draw(injuries) and random draw(500) prevent it;
/// with more than 6, never. A valid type: records it (`0x62be00`, which returns type and severity). `+0x55` = `o` (the
/// player who caused it loses 10 in `+0x31`).
///
/// Severity above 50: removes severity^2 from stamina (`+0x4d`) and marks `+0x1c`; otherwise removes random
/// draw(severity^2 / 2), writes random draw(that × 0.5) into `+0x59` and halves `+0xd5`.
///
/// Stamina below the limit: he leaves (`+0x8eb5`, `+0x1d`, `+0x1c`); otherwise he stops (`0x7160e0` with 5 or 3)
/// according to the person's strength (`+0x2d` × 25). Stamina is kept between 1 and the ceiling; when leaving, one more
/// injury in the match.
pub(crate) unsafe fn injure_with(m: Engine, kind: u32, chance: u32, p: MatchPlayer, o: usize, call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32) {
    let o = MatchPlayer(o);
    let n = m.injury_count();
    if n > 3 && random(n as i32) != 0 && random(0x1f4) != 0 {
        return;
    }
    if m.injury_count() > 6 {
        return;
    }
    let (mut t, mut g) = (kind as u8, chance as u8);
    if t as i8 > -1 {
        register_injury_with(read_usize(G_INJURY), p.staff().addr(), &mut t, &mut g, call);
    }
    p.set_injury_culprit(o.addr());
    if !o.is_null() {
        let q = (o.addr() + match_player::MATCH_TEMPER) as *mut i16;
        *q = (*q).wrapping_sub(10);
    }
    let stamina = (p.addr() + match_player::STAMINA) as *mut f32;
    let c = g as i8 as i32;
    let mut local = 0f32;
    if g as i8 > 0x32 {
        covered!("injury serious");
        p.set_injury_forces_off((1) as i8);
        *stamina = (*stamina as f64 - (c * c) as f64) as f32;
    } else {
        local = random(ftol((c * c) as f64 * read_f64(rdata::F64_0_5))) as f32;
        *stamina = (*stamina as f64 - local as f64) as f32;
        let r = random(ftol(local as f64 * read_f32(rdata::F32_0_5) as f64));
        p.set_stamina_boost(r as f32);
        let d5 = (p.addr() + match_player::STAMINA_ATTRIBUTE) as *mut f32;
        *d5 = (*d5 as f64 * read_f32(rdata::F32_0_5) as f64) as f32;
    }
    if !(*stamina as f64 >= read_f64(rdata::F64_5000)) {
        covered!("injury out of breath");
        m.set_substitution_pending((1) as i8);
        p.set_injury_pending((1) as i8);
        p.set_injury_forces_off((1) as i8);
    } else {
        let person = p.player();
        let v = (person.injury_proneness() as i32 * 25) as f64 + read_f64(rdata::F64_7100);
        if v > *stamina as f64 {
            covered!("injury to 5");
            write_2b(p.addr(), 5);
            m.set_substitution_pending((1) as i8);
            p.set_injury_pending((1) as i8);
        } else {
            write_2b(p.addr(), 3);
            if local >= read_f32(rdata::F32_500) && (p.injury_forces_off() as u8) != 0 {
                covered!("injury to 3 and leaves");
                m.set_substitution_pending((1) as i8);
                p.set_injury_pending((1) as i8);
            }
        }
    }
    let x = *stamina as f64;
    if !(x >= read_f64(rdata::F64_1)) {
        *stamina = read_f64(rdata::F64_1) as f32;
    } else if x > read_f64(rdata::F64_10000) {
        *stamina = read_f64(rdata::F64_10000) as f32;
    }
    if (m.substitution_pending() as u8) != 0 {
        m.set_injury_count((m.injury_count()).wrapping_add(1));
    }
}

/// Memory regions of the injury list (G_INJURY +0x28): pointer, header, nodes and 6-byte records, for the comparer.
pub(crate) unsafe fn injury_list_regions() -> Vec<(usize, usize)> {
    let mut reg = Vec::new();
    let owner = read_usize(G_INJURY);
    let list = if owner != 0 { read_usize(owner + injury_fields::MATCH_HIT_LIST) } else { 0 };
    if list != 0 {
        reg.extend([(owner + injury_fields::MATCH_HIT_LIST, 4), (list, 0xe)]);
        let mut in_the = read_usize(list + 2);
        for _ in 0..read_i16(list).max(0) {
            if in_the == 0 {
                break;
            }
            reg.push((in_the, 0xa));
            let e = read_usize(in_the);
            if e != 0 {
                reg.push((e, 6));
            }
            in_the = read_usize(in_the + 6);
        }
    }
    reg
}

/// Comparer for injure: runs the original and injure_with with call tapes over the engine, RNG and injury list regions
/// and records the result.
pub(crate) unsafe fn compare_injure_with_tape(m: usize, kind: u32, chance: u32, p: usize, o: usize) {
    let o = MatchPlayer(o);
    use std::sync::atomic::Ordering::Relaxed;
    let f = original_fn::<unsafe extern "thiscall" fn(usize, u32, u32, usize, usize)>(IDX_INJURE);
    let owner = read_usize(G_INJURY);
    if owner == 0 || read_usize(owner + injury_fields::MATCH_HIT_LIST) == 0 {
        // without a list, the original routine creates it (allocates): left without comparison
        return f(m, kind, chance, p, o.addr());
    }
    let mut reg = crate::rng::STATE_REGIONS.to_vec();
    reg.extend([(m, ENGINE_SIZE), (G_MOUSE_LEFT_BUTTON_DOWN, 4)]);
    if !o.is_null() {
        reg.push((o.addr() + match_player::MATCH_TEMPER, 2));
    }
    reg.extend(injury_list_regions());
    let write = RECORD_INJURY.swap(true, Relaxed);
    let (_, _, igual, sequencia, k) = compare_com_fita(reg, || f(m, kind, chance, p, o.addr()), |chamar| {
        injure_with(Engine(m), kind, chance, MatchPlayer(p), o.addr(), &mut |rotina, this, args| chamar(rotina, this, args, [0, u32::MAX, 0, 0, 0]))
    });
    RECORD_INJURY.store(write, Relaxed);
    SCOREBOARD.record(igual && sequencia, || format!("injure(kind {}, chance {}) {} chamadas: {}", kind as u8 as i8, chance as u8 as i8, k, tape_detail()));
}

/// can the player earn highlight `code` (0x1f40..0x21e4)? Not if the side already had it (table at engine +0x21e) or
/// the record is from outside; 0x219e..0x21b8 with rules on performance, goals, cards, time on the pitch and the
/// history search (`FN_MEDIA_HAS_LOGGED_STORY`, last 7 or 30 days). Compared side by side
/// Original: `player_highlight` (0x717470, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn player_highlight(p: usize, code: u32) -> u32 {
    let p = MatchPlayer(p);
    let m = p.engine();
    let today = G_CURRENT_DATE;
    let (mut d7, mut d30) = ([0u8; 8], [0u8; 8]);
    exe::date_sub_days(today, (&mut d7) as *mut [u8; 8] as usize, 7);
    exe::date_sub_days(today, (&mut d30) as *mut [u8; 8] as usize, 0x1e);
    let c = code as u16 as i16 as i32;
    if !(0x1f40..=0x21e4).contains(&c) {
        return 0;
    }
    let side = p.side() as i32;
    if *((m.addr() as isize + ((c + side * 1000) * 4) as isize - 0x7ae2) as *const u32) != 0 {
        return 0;
    }
    let sheet = p.staff();
    if !sheet.is_null() && *(sheet.addr() as *const i32) >= *(G_STAFF_COUNT as *const i32) {
        return 0;
    }
    let performance = p.match_rating() as i32;
    let b = |o: usize| read_i8(p.addr() + o);
    let minute = m.clock() as i32 / 11;
    let in_field = minute - b(match_player::MINUTE_ON) as i32;
    let limit = |t: i32| (t * 33 + 0xfa0).min(0x1964);
    // the common conditions: no goal, no card, +0x17 up to 8, +0x03 up to 2 and the performance up to the limit
    let common = || b(match_player::GOALS) == 0 && b(match_player::ASSISTS) == 0 && b(match_player::MATCH_FORM) <= 8 && (b(match_player::KEY_PASSES) as u8) <= 2 && performance <= limit(in_field);
    let search = |cod: u32, data: &[u8; 8]| {
        let f: unsafe extern "thiscall" fn(usize, usize, usize, i32, u32, *const [u8; 8]) -> u32 = core::mem::transmute(FN_MEDIA_HAS_LOGGED_STORY);
        f(*(G_MEDIA as *const usize), sheet.addr(), p.club(), -1, cod, data) != 0
    };
    let algum = |of: u32, ate: u32, data: &[u8; 8]| (of..=ate).any(|k| search(k as u16 as u32, data));
    let r = match c {
        0x219e => common() && (algum(0, 0x1d, &d7) || algum(0x1e, 0x27, &d7)),
        0x219f => performance >= random(0x7d0) + 0x1b58 && algum(0, 0x1d, &d7),
        0x21a0 => {
            if exe::date_days_since(today, *((sheet.addr() + player_sheet::TACKLING) as *const u32), *((sheet.addr() + player_sheet::VERSATILITY) as *const u32)) < 0x5a || performance <= random(0x7d0) + 0x1b58 {
                false
            } else {
                let f: unsafe extern "thiscall" fn(usize, usize) -> u32 = core::mem::transmute(FN_MEDIA_HAS_RESPONSE_TWO_FOR_PLAYER);
                f(*(G_MEDIA as *const usize), sheet.addr()) != 0
            }
        }
        0x21a1 | 0x21a2 => {
            let goals = b(match_player::SHOTS) as u8 as i32;
            if p.addr() != m.pass_receiver() || (m.assist_candidate() as u32) == 0 {
                false
            } else if c == 0x21a1 {
                if goals <= 4 || p.shot_quality() <= 0xfa {
                    false
                } else {
                    let r = random(6) + 12;
                    in_field / goals < r && search(0x52, &d7)
                }
            } else if goals >= 3 || goals == 0 {
                false
            } else {
                let r = random(0x19) + 0x32;
                minute > r && in_field / goals > 0x1e && search(0x52, &d7)
            }
        }
        0x21b0 => performance > random(1000) + 0x1f40 && search(0x34, &d7),
        0x21b1 => common() && search(0x34, &d7),
        0x21b2 => common() && search(0x33, &d30),
        0x21b3 => performance > random(1000) + 0x1f40 && search(0x33, &d30),
        0x21b4 => performance >= random(0x7d0) + 0x1b58 && algum(0x28, 0x3b, &d7),
        0x21b5 => performance > random(1000) + 0x1f40 && b(match_player::DEBUT) != 0,
        0x21b6 => {
            let yes = performance > random(0x7d0) + 0x1c52 && b(match_player::GOALS) == 1 && in_field > 0x41 && b(match_player::DEBUT) != 0;
            if yes {
                covered!("highlight mark 21b5");
                *((m.addr() + engine::HIGHLIGHTS_GIVEN + 0x9d4 + side as usize * 4000) as *mut u32) = 1;
            }
            yes
        }
        0x21b7 => b(match_player::DEBUT) != 0 && b(match_player::GOALS) == 0 && b(match_player::ASSISTS) == 0 && b(match_player::MATCH_FORM) <= 8 && (b(match_player::KEY_PASSES) as u8) <= 2 && in_field >= 0x37 && performance <= limit(in_field),
        0x21b8 => {
            performance < 0x1964
                && (b(match_player::FOULS) as u8 as i32) > random(3)
                && player_table(p.addr()) & 4 != 0
                && p.player().defender() as i32 > random(4) + 0xf
                && b(match_player::GOALS) == 0
                && (b(match_player::MATCH_FORM) as i32) < random(6)
                && in_field > random(0x32) + 0x1e
        }
        _ => true,
    };
    covered!(if r { "destaque sim" } else { "destaque nao" });
    r as u32
}

/// Returns the severity byte of injury type `tipo` from the injury types table (13 bytes per type at 0x9e7ad9); `this`
/// (the injury manager) is unused.
pub(crate) unsafe extern "thiscall" fn injury_severity(_injuries: usize, kind: i8) -> u8 {
    read_u8(0x9e7ad9 + kind as isize as usize * 13)
}

/// Returns the severity grade of the person's injury (31-byte record per id in the injury table `lesoes`, +0x13, at
/// least 1), or 0 without a person, without a player record (+0x61), with the id out of range or with no injury (+0x12
/// negative).
pub(crate) unsafe extern "thiscall" fn injury_grade(injuries: usize, person: usize) -> u8 {
    let person = Staff(person);
    if person.is_null() {
        return 0;
    }
    let id = read_i32(person.addr());
    if id >= read_i32(G_STAFF_COUNT) || person.player().is_null() {
        return 0;
    }
    let r = PhysicalRecord(read_usize(injuries) + (id as usize).wrapping_mul(31));
    if (r.recurring_type() as i8) <= -1 {
        return 0;
    }
    let g = r.recurrence_grade() as i8;
    if g > 1 { g as u8 } else { 1 }
}

/// The injury names of player_setup.cfg (the comparison, the characters compared, the text in .rdata and the type), in
/// the original routine's order. The last one, ARTHRITIS (8 characters, 0xa6b3a8), gives 0x4c, and none gives 0x4b.
pub(crate) const INJURY_NAMES: [(u32, usize, u8); 75] = [(4, 0xa6b840, 0), (3, 0xa6b83c, 1), (5, 0xa6b834, 2), (10, 0xa6b824, 3), (10, 0xa6b80c, 4), (10, 0xa6b7fc, 5), (10, 0xa6b7ec, 6), (10, 0xa6b7dc, 7), (10, 0xa6b7d0, 8), (10, 0xa6b7c0, 9), (10, 0xa6b7b4, 10), (15, 0xa6b7a0, 11), (15, 0xa6b788, 12), (10, 0xa6b778, 80), (10, 0xa6b768, 13), (10, 0xa6b758, 14), (10, 0xa6b74c, 15), (10, 0xa6b73c, 16), (10, 0xa6b730, 17), (10, 0xa6b71c, 18), (10, 0xa6b70c, 19), (10, 0xa6b6fc, 20), (10, 0xa6b6ec, 21), (10, 0xa6b6dc, 22), (10, 0xa6b6c8, 23), (10, 0xa6b6b4, 24), (10, 0xa6b6a0, 25), (10, 0xa6b690, 26), (10, 0xa6b678, 27), (10, 0xa6b664, 28), (10, 0xa6b654, 29), (10, 0xa6b644, 30), (10, 0xa6b634, 31), (10, 0xa6b628, 32), (10, 0xa6b618, 33), (10, 0xa6b608, 34), (10, 0xa6b5f8, 35), (10, 0xa6b5e4, 36), (5, 0xa6b5d8, 37), (10, 0xa6b5c8, 38), (10, 0xa6b5bc, 39), (10, 0xa6b5ac, 40), (10, 0xa6b5a0, 41), (14, 0xa6b590, 42), (10, 0xa6b584, 43), (10, 0xa6b574, 44), (10, 0xa6b564, 45), (10, 0xa6b554, 46), (5, 0xa6b548, 47), (10, 0xa6b538, 48), (10, 0xa6b52c, 49), (10, 0xa6b51c, 50), (10, 0xa6b50c, 52), (15, 0xa6b4fc, 53), (5, 0xa6b4f0, 54), (13, 0xa6b4e0, 55), (10, 0xa6b4d0, 56), (10, 0xa6b4c4, 57), (10, 0xa6b4b0, 58), (10, 0xa6b49c, 59), (10, 0xa6b48c, 60), (10, 0xa6b47c, 61), (10, 0xa6b46c, 62), (10, 0xa6b458, 63), (10, 0xa6b448, 64), (10, 0xa6b438, 65), (5, 0xa6b42c, 66), (10, 0xa6b420, 67), (5, 0xa6b414, 68), (5, 0xa6b408, 69), (13, 0xa6b3f8, 70), (10, 0xa6b3e8, 71), (19, 0xa6b3d4, 72), (10, 0xa6b3c0, 73), (10, 0xa6b3b4, 74)];

/// Calls the CRT strncmp (`exe::crt_strncmp`, cdecl).
pub(crate) unsafe fn strncmp(a: usize, b: usize, n: u32) -> i32 {
    exe::crt_strncmp(a, b, n)
}

/// The comparer's rehearsal: the copy runs without delivering the news item (`send_by_scope`, which allocates) and stops
/// before the walkout (`exe::awol_start_absence`, which adds to the list and sends a news item), keeping the decision.
pub(crate) static RECOVERY_NEWS_DRY_RUN: AtomicBool = AtomicBool::new(false);
pub(crate) static RECOVERY_NEWS_WOULD_GO_AWOL: AtomicBool = AtomicBool::new(false);

/// Address of the player's 31-byte physical record in the injury table ([this] + 31 × id).
pub(crate) unsafe fn physical_record_of_player(this: usize, p: usize) -> usize {
    read_usize(this).wrapping_add((read_i32(p) as isize * 31) as usize)
}

/// Calls a cdecl staff preference routine (likes/dislikes manager, remove from favourites/rejected) with person and
/// manager.
pub(crate) unsafe fn call_preference_routine(routine: usize, p: usize, manager: usize) -> u32 {
    let f: unsafe extern "C" fn(usize, usize) -> u32 = core::mem::transmute(routine);
    f(p, manager)
}

/// Calls a cdecl routine adding the manager to the person's favourites (`staff_add_favoured_staff`) or rejected (`exe::staff_add_disliked_staff`) list.
pub(crate) unsafe fn injury_add_to_preference_list(routine: usize, p: usize, manager: usize) {
    let f: unsafe extern "C" fn(usize, usize, u32) = core::mem::transmute(routine);
    f(p, manager, 1);
}

/// Removes the club manager from the player's rejected list and, with random(+0x59) > 5, adds him to the favourites.
pub(crate) unsafe fn like_manager_more(p: Staff, club: Club) {
    if club.manager().addr() != 0 && call_preference_routine(0x547840, p.addr(), club.manager().addr()) != 0 {
        call_preference_routine(0x547c50, p.addr(), club.manager().addr());
    }
    if club.manager().addr() != 0 && friendly_random(p.loyalty() as i32) > 5 {
        injury_add_to_preference_list(0x547a10, p.addr(), club.manager().addr());
    }
}

/// Posts the news of a player's return to light or full training; with a type 12 category, also resolves the outcome of
/// the treatment, the return and the holidays (contract grievances, happiness, liking for the manager, chance of going
/// absent and personality attribute changes).
///
/// `Injury::post_recovery_news(p, estagio, kind, force, days)`, from the returns to training (`post_due_recovery_news`)
/// and from the end of the injury (`end_player_injury`); SEH frame for the local news. Without a player: nothing;
/// without `force`, only for a club (`staff::CLUB_JOB`) with a human manager (`FN_NEWS_CLUB_HAS_HUMAN_MANAGER`). News
/// 2001 (`exe::new_newsitem`) with the stage, the type, the id, the three names, the birth date, the year and the days
/// (`exe::newsitem_set_slot`, data 0..8). Category type 12 (the table of 13-byte entries at 0x9e7ad9): random(32000)
/// and: type 'Q' (holidays): with a contract (`exe::contract_manager_get_contract`), player sheet and club, each
/// contract grievance (`contract::GRIEVANCES`: 0x20000, 0x20, 0x40) drops (`exe::staff_contract_clear_grievances`) with
/// random(`staff::PROFESSIONALISM`) > random(25); if none drops, random(`staff::PROFESSIONALISM`) 0 leads to the chance
/// of going absent (with the absences manager `G_AWOL` and `staff::LOYALTY` below 12, random(`staff::LOYALTY`) <
/// random(5): the absence `exe::awol_start_absence` with 4 and the news is not posted); otherwise the contract
/// happiness (`contract::MORALE`) rises 15 (−100..100) and, with a dropped flag, the manager likes him more
/// (`like_manager_more`, outcome 2); then random(`staff::PROFESSIONALISM` + `staff::LOYALTY`, − 5 with player sheet
/// value `player_sheet::CURRENT_REPUTATION` above 7250) < random(20) and random(4) adjusts `staff::AMBITION`,
/// `staff::TEMPERAMENT`, `player_sheet::WORK_RATE` of the player sheet and `staff::LOYALTY`. Stage 0, type 'M'
/// (treatment): 0 gives outcome 2 (form `physical_record::RECURRING_TYPE` = 0xff, `physical_record::RECURRENCE_GRADE` =
/// 0); below 5, outcome 1 (`physical_record::RECURRENCE_GRADE` = 0); otherwise outcome 0 and, with `staff::TEMPERAMENT`
/// below 5, the manager (`club::MANAGER`) may lose sympathy (`exe::staff_is_favoured_by`/`staff_remove_favoured_staff`,
/// random(`staff::TEMPERAMENT`) 0: rejected `exe::staff_add_disliked_staff`); `staff::LOYALTY` (or `staff::AMBITION`)
/// above 10: the manager likes him more. Stage 1, types 'O' and 'N': the outcome by the random draw, the form, and the
/// flag `staff_state::EXTRA_FLAGS` of the 79-byte record (`G_STAFF_STATE_TABLE`) is cleared. Data 9 (outcome) and 10;
/// delivery by the reach `force` (`exe::news_send_by_scope`: the club, the nation of the club or of the person
/// (`club::NATION`, `staff::NATION`), and her continent).
/// Original: `Injury::post_recovery_news` (0x630ee0, injury.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn post_recovery_news(this: usize, p: usize, estagio: u32, kind: u32, force: u32, days: u32) {
    if p == 0 {
        return;
    }
    if force as u8 == 0 {
        let club = read_usize(p + staff::CLUB_JOB);
        if club == 0 {
            return;
        }
        let human: unsafe extern "stdcall" fn(usize) -> u32 = core::mem::transmute(FN_NEWS_CLUB_HAS_HUMAN_MANAGER);
        if human(club) == 0 {
            return;
        }
    }
    let mut news = [0u8; 0xe8];
    let n = news.as_mut_ptr() as usize;
    exe::new_newsitem(n, 0x7d1, 0);
    let est = estagio as u8 as i8;
    let tp = kind as u8 as i8;
    exe::newsitem_set_slot(n, 0, est as i32 as u32);
    exe::newsitem_set_slot(n, 1, tp as i32 as u32);
    exe::newsitem_set_slot(n, 2, read_usize(p) as u32);
    exe::newsitem_set_slot(n, 3, read_usize(read_usize(p + staff::FIRST_NAME) + names::ID) as u32);
    exe::newsitem_set_slot(n, 4, read_usize(read_usize(p + staff::SECOND_NAME) + names::ID) as u32);
    exe::newsitem_set_slot(n, 5, read_usize(read_usize(p + staff::COMMON_NAME) + names::ID) as u32);
    exe::newsitem_set_slot(n, 6, *((p + staff::DATE_OF_BIRTH) as *const i16) as i32 as u32);
    exe::newsitem_set_slot(n, 7, *((p + staff::DATE_OF_BIRTH_YEAR) as *const u16) as u32);
    exe::newsitem_set_slot(n, 8, days as u16 as i16 as i32 as u32);
    let club = read_usize(p + staff::CLUB_JOB);
    let mut res: i8 = -1;
    let mut f1: i8 = 0;
    if *((0x9e7ad9 + tp as isize * 13) as *const u8) == 0xc {
        let s = friendly_random(32000) as i16;
        if tp == 0x51 {
            res = 0;
            let c = Contract(exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), p));
            if c.is_null() || read_usize(p + staff::PLAYER) == 0 || club == 0 {
                f1 = 1;
            } else {
                let mut fell = false;
                for marca in [0x20000u32, 0x20] {
                    if (c.grievances() as usize) as u32 & marca != 0 {
                        let a = friendly_random(read_i8(p + staff::PROFESSIONALISM) as i32);
                        let b = friendly_random(0x19);
                        if a > b {
                            exe::staff_contract_clear_grievances(c, marca);
                            fell = true;
                        }
                    }
                }
                let mut happy = fell;
                if (c.grievances() as usize) as u32 & 0x40 != 0 {
                    let a = friendly_random(read_i8(p + staff::PROFESSIONALISM) as i32);
                    let b = friendly_random(0x19);
                    if a > b {
                        exe::staff_contract_clear_grievances(c, 0x40);
                        fell = true;
                        happy = true;
                    }
                }
                if !happy && friendly_random(read_i8(p + staff::PROFESSIONALISM) as i32) != 0 {
                    happy = true;
                }
                let mut follow = true;
                if happy {
                    let v = c.morale() as i32 + 0xf; // cqf9: a felicidade sobe 15
                    covered!("cqf_9 happiness by holidays");
                    c.set_morale(if v > 100 { 100 } else if v < -100 { -100 } else { v as i8 });
                }
                if happy && fell {
                    res = 2;
                    like_manager_more(Staff(p), Club(club));
                } else {
                    if read_usize(G_AWOL) != 0 && read_i8(p + staff::LOYALTY) < 0xc {
                        let a = friendly_random(read_i8(p + staff::LOYALTY) as i32);
                        let b = friendly_random(5);
                        if a < b {
                            if RECOVERY_NEWS_DRY_RUN.load(Relaxed) {
                                RECOVERY_NEWS_WOULD_GO_AWOL.store(true, Relaxed);
                                return;
                            }
                            exe::awol_start_absence(read_usize(G_AWOL), p, club, 4);
                            return;
                        }
                    }
                    res = 0;
                    follow = true;
                }
                if follow {
                    let mut x = (read_i8(p + staff::PROFESSIONALISM) as i16).wrapping_add(read_i8(p + staff::LOYALTY) as i16);
                    f1 = 1;
                    if *((read_usize(p + staff::PLAYER) + player_sheet::CURRENT_REPUTATION) as *const i16) > 0x1c52 {
                        x = x.wrapping_sub(5);
                    }
                    let a = friendly_random(x as i32);
                    let b = friendly_random(0x14);
                    if a < b {
                        let r = friendly_random(4);
                        let f = read_usize(p + staff::PLAYER);
                        let subir_57 = |p: Staff| {
                            if p.ambition() < 0x14 {
                                *((p.addr() + staff::AMBITION) as *mut i8) += 1;
                            }
                        };
                        let descer_5d_44 = |p: Staff, f: usize| {
                            if p.temperament() > 1 {
                                *((p.addr() + staff::TEMPERAMENT) as *mut i8) -= 1;
                            }
                            if read_i8(f + player_sheet::WORK_RATE) > 1 {
                                *((f + player_sheet::WORK_RATE) as *mut i8) -= 1;
                            }
                        };
                        covered!("cqf_9 fitness by holidays");
                        if r == 0 {
                            subir_57(Staff(p)); // cqf9: random draw 0 raises +0x57
                            descer_5d_44(Staff(p), f);
                        } else if r == 1 {
                            subir_57(Staff(p));
                        } else {
                            descer_5d_44(Staff(p), f);
                        }
                        if r == 0 || r == 1 {
                            if read_i8(p + staff::LOYALTY) > 1 {
                                *((p + staff::LOYALTY) as *mut i8) -= 1;
                            }
                        }
                    }
                }
            }
        } else if est == 0 {
            if tp != 0x4d {
                res = -1;
            } else {
                let form = physical_record_of_player(this, p);
                let mut v: Option<i8> = None;
                covered!("cqf_9 treatment");
                if s == 0 { // cqf9: o tratamento dá certo
                    res = 2;
                    *((form + physical_record::RECURRING_TYPE) as *mut u8) = 0xff;
                    *((form + physical_record::RECURRENCE_GRADE) as *mut u8) = 0;
                    v = Some(read_i8(p + staff::LOYALTY));
                } else if s < 5 {
                    res = 1;
                    *((form + physical_record::RECURRENCE_GRADE) as *mut u8) = 0;
                    if read_i8(p + staff::LOYALTY) > 0xf {
                        v = Some(read_i8(p + staff::AMBITION));
                    }
                } else {
                    res = 0;
                    if read_i8(p + staff::TEMPERAMENT) < 5 {
                        f1 = -1;
                        if club != 0 {
                            if read_usize(club + club::MANAGER) != 0 && call_preference_routine(0x547810, p, read_usize(club + club::MANAGER)) != 0 {
                                call_preference_routine(0x547c10, p, read_usize(club + club::MANAGER));
                            }
                            if read_usize(club + club::MANAGER) != 0 && friendly_random(read_i8(p + staff::TEMPERAMENT) as i32) == 0 {
                                injury_add_to_preference_list(0x547af0, p, read_usize(club + club::MANAGER));
                            }
                        }
                    }
                }
                if let Some(v) = v {
                    if v > 10 {
                        f1 = 1;
                        if club != 0 {
                            like_manager_more(Staff(p), Club(club));
                        }
                    }
                }
            }
        } else {
            let form = physical_record_of_player(this, p);
            covered!("cqf_9 return from injury");
            if tp == 0x4f {
                if s < 30000 { // cqf9: a volta 'O' completa
                    res = 2;
                    *((form + physical_record::RECURRING_TYPE) as *mut u8) = 0xff;
                    *((form + physical_record::RECURRENCE_GRADE) as *mut u8) = 0;
                } else if friendly_random(5) != 0 {
                    res = 1;
                    *((form + physical_record::RECURRENCE_GRADE) as *mut u8) = 0;
                } else {
                    res = 3;
                    let a = form + physical_record::RECURRENCE_GRADE;
                    let r = friendly_random(4);
                    *(a as *mut u8) = (*(a as *const u8)).wrapping_add((r as u8).wrapping_add(1));
                }
            } else if tp == 0x4e {
                if s < 0x733c { // cqf9: a volta 'N' completa
                    res = 2;
                    *((form + physical_record::RECURRING_TYPE) as *mut u8) = 0xff;
                    *((form + physical_record::RECURRENCE_GRADE) as *mut u8) = 0;
                } else if s < 30000 {
                    res = 1;
                    *((form + physical_record::RECURRENCE_GRADE) as *mut u8) = 0;
                } else {
                    res = 0;
                }
            }
            let e = read_usize(G_STAFF_STATE_TABLE).wrapping_add((*(p as *const i32) as isize * (staff_state::SIZE as isize) + (staff_state::EXTRA_FLAGS as isize)) as usize);
            *(e as *mut u8) &= 0xfe; // cqf9: a marca +0xc cai
        }
    }
    exe::newsitem_set_slot(n, 9, res as i32 as u32);
    exe::newsitem_set_slot(n, 10, f1 as i32 as u32);
    if RECOVERY_NEWS_DRY_RUN.load(Relaxed) {
        return;
    }
    let nation = Nation(if club != 0 { read_usize(club + club::NATION) } else { read_usize(p + staff::NATION) });
    let continent = if !nation.is_null() { nation.continent() } else { 0 };
    exe::news_send_by_scope(read_usize(G_NEWS), n, club, 0, nation, continent, force);
}

/// Returns the translated injury category name and the name's gender in language 3.
///
/// `injury_get_category_name(category, text, size)` (stdcall, ret 0xc): the translated name (`FN_LANGLIB_SPRINTF`) of
/// injury category 0..12 (internal, foot, shin, knee, thigh, groin, upper body, hand, arm, shoulder, neck, head,
/// rehabilitation); otherwise the box (line 0x10e7). Returns 2 with language 3 (`exe::langlib_get_language`), otherwise
/// 0 (the name's gender). Size below 20: the box (line 0x10d0) and al zeroed.
/// Original: `injury_get_category_name` (0x630c50, injury.cpp, stdcall).
pub(crate) unsafe extern "stdcall" fn injury_get_category_name(category: u32, text: usize, size: i32) -> u32 {
    if size < 0x14 {
        show_error_at(0x9e7f28, 0x10d0);
        return 0;
    }
    const NOMES: [usize; 13] = [0x9e89ac, 0x9e89a0, 0x9e8994, 0x9e8988, 0x9e8978, 0x9e8968, 0x9e8954, 0x9e8948, 0x9e893c, 0x9e892c, 0x9e8920, 0x9e8914, 0x9e8904];
    let k = category as u8 as i8 as i32 as u32;
    if k <= 0xc {
        let translate: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_LANGLIB_SPRINTF);
        translate(text, NOMES[k as usize]);
    } else {
        show_error_at(0x9e7f28, 0x10e7);
    }
    if exe::langlib_get_language() == 3 { 2 } else { 0 }
}

/// Address of person id's 31-byte physical record in [this].
pub(crate) unsafe fn physical_record(this: usize, id: usize) -> usize {
    read_usize(this).wrapping_add(id.wrapping_mul(0x1f))
}

/// Address of injury i (0x30 bytes) in the array [this+4].
pub(crate) unsafe fn injury_entry(this: usize, i: usize) -> usize {
    read_usize(this + injury_fields::INJURY_ENTRIES).wrapping_add(i.wrapping_mul(0x30))
}

/// Person's contract via CONTRACT_MANAGER::get_contract, also stored in G_CONTRACT_LOOKUP_RESULT.
pub(crate) unsafe fn injury_main_contract_stored(p: usize) -> Contract {
    let c = exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), p);
    write_usize(G_CONTRACT_LOOKUP_RESULT, c);
    Contract(c)
}

/// Club record (0x245 bytes in G_CLUB_TABLE) of contract c (+4 = club id); 0 without contract.
pub(crate) unsafe fn injury_club_of_contract(c: usize) -> usize {
    if c == 0 { 0 } else { read_usize(G_CLUB_TABLE).wrapping_add(read_usize(c + 4).wrapping_mul(club::SIZE)) }
}

/// Offset of an injury type in the 13-byte-per-type injury table (base days, variable days, return-to-training %, can
/// recur).
pub(crate) fn injury_type_offset(kind: i8) -> usize {
    (kind as i32 * 13) as usize
}

/// Days until return to training (+0x2a): the type's percentage × duration, at most 60 days before the end.
pub(crate) unsafe fn return_to_training_days(kind: i8, days: i16) -> i16 {
    let pct = read_i8_as_i32(G_INJURY_TYPE_TRAINING_RETURN_PERCENT + injury_type_offset(kind));
    let x = ftol(pct as f64 * read_f64(rdata::F64_0_01) * days as f64) as i16;
    if (x as i32) + 0x3c < days as i32 { days.wrapping_sub(0x3c) } else { x }
}

/// Records an injury: replaces the previous one only for some types, finds or grows the slot, and records the match,
/// the length, the return to training, the date, the news, the recurrence, the national team, the relapse, the
/// retirement and the outbreak.
///
/// `Injury::add_injury(kind_arg, retroativa, p, game, surto, news, rec_arg, so_recorrencia)`, from the injuries day
/// (`injury_daily_update`), the physical effects of the match (`apply_match_effects`), the initial records
/// (`init_records`), the relapse (`roll_recurring_injury`), the illness outbreaks (`spread_illness_outbreaks`) and two
/// original routines; frame of 0x220 bytes without SEH. Null person (error box `injury.cpp 2185`), no player sheet
/// (`.player()`, `2198`) or type outside 0..0x51 (the type printed into the buffer 0xde1f64, then `2206`): the box and
/// −1; id beyond `G_STAFF_COUNT`: −1. The day's fitness
/// (`exe::injury_update_player_fitness`) and the training (`G_TRAINING_MANAGER`,
/// `exe::training_manager_update_player_training` with 0). Recurrence only: with a recurrence and a type that can recur
/// (`G_INJURY_TYPE_CAN_RECUR`), the record's relapse flag (`physical_record::RECURRING_TYPE` type,
/// `physical_record::RECURRENCE_GRADE`: 1 if random(rec / 10) and random(rec) both give zero with a negative rec; rec
/// if positive); −1. Otherwise, with an injury (`physical_record::CURRENT_INJURY` ≠ −1): only types 0x4d, 0x4e, 0x4f
/// and 0x51 replace it (the remaining days `days_left()` are kept, the old one goes to the history
/// `exe::file_llist_add_node` and the slot is freed). `physical_record::LAST_INJURY_TYPE` = type; the first free slot
/// (byte 0xff) of the vector `injury_fields::INJURY_ENTRIES` (count `injury_fields::INJURY_ENTRY_COUNT`) or 100 more
/// slots (realloc; out of memory, the box for line 0x909 and −1). The type in the slot; the match (through the home
/// club `home_club()` or the away club `away_club()` that has the person among the 50 of the squad `club::SQUAD`)
/// writes the match record at +1 (`exe::fill_match_record_from_fixture`), otherwise `injury_entry::MATCH_GOALS_FOR` = 0xff.
/// The club's best physio (`exe::non_player_attribute_rating` of the three `club::PHYSIOS` with
/// `non_player::PHYSIOTHERAPY`). Days = base (`G_INJURY_TYPE_BASE_DAYS`) + variable (`G_INJURY_TYPE_VARIABLE_DAYS`) ×
/// (35 − best) / 20 (minus a random draw of them if random(best + 5) > random(20); 0 for type 0x51) + the remaining
/// days of the old one (+ random draws by age and by proneness `injury_proneness()` of the player sheet, with base
/// above 10). The `staff_state::UNREST_LEVEL` of the 79-byte record goes up 1 for each zero of random(5 ×
/// `natural_fitness()` + 12), per day, up to 100. A current injury (`retroativa` 0): of 100 days, outside the human
/// club and outside the list, the club's flag 100 in the watch list (`shortlist_manager_fields::CLUB_SHORTLISTS`); days
/// ≥ random(50) + 30, the clubs targeting the player suspend it
/// (`exe::shortlist_manager_suspend_clubs_shortlisting_player`). `injury_entry::DAYS_OUT` = `injury_entry::DAYS_LEFT` =
/// days, `injury_entry::TRAINING_RETURN_DAYS` = `injury_entry::TRAINING_DAYS_LEFT` = the return to training (the type's
/// percentage, at most 60 days before the end; `return_to_training_days`); `injury_entry::DATE` = the date (today, or
/// today − random(days) − 1 when retroactive). The fitness again, the news (`exe::injury_post_injury_news`),
/// `physical_record::CURRENT_INJURY` = the slot, the recurrence, the national team
/// (`exe::nationalteams_withdraw_injured_player`), `physical_record::TRAINING_NEWS_SENT` = 0, the relapse
/// (`exe::injury_roll_recurring_injury`), the relapse count (from two: retirement
/// `exe::player_regen_schedule_injury_retirement` by random draw), the retirement by age and by a long return to
/// training, and the outbreak (`exe::injury_add_illness_outbreak`) for types 0, 1 and 2. Returns the slot.
/// Original: `Injury::add_injury` (0x62d250, injury.cpp, thiscall, ret 0x20).
pub(crate) unsafe extern "thiscall" fn add_injury(this: usize, kind_arg: u32, retroativa: u32, p: usize, game: usize, surto: u32, news: u32, rec_arg: u32, so_recorrencia: u32) -> i32 {
    let game = Fixture(game);
    let p = Staff(p);
    let kind = kind_arg as u8 as i8;
    if p.is_null() {
        show_error_at(0x9e7f28, 0x889); // injury.cpp
        return -1;
    }
    if read_usize(p.addr()) as i32 >= read_usize(G_STAFF_COUNT) as i32 {
        return -1;
    }
    if p.player().is_null() {
        show_error_at(0x9e7f28, 0x896);
        return -1;
    }
    if !(0..0x52).contains(&kind) {
        // the type goes into the mode name buffer first (sprintf with 0x9e7fbc), then the box
        let format: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_CRT_SPRINTF);
        format(0xde1f64, 0x9e7fbc, kind as i32);
        show_error_at(0x9e7f28, 0x89e);
        return -1;
    }
    exe::injury_update_player_fitness(this, p);
    if read_usize(G_TRAINING_MANAGER) != 0 {
        exe::training_manager_update_player_training(read_usize(G_TRAINING_MANAGER), p, 0);
    }
    let t = injury_type_offset(kind);
    let rec = rec_arg as u8 as i8;
    if so_recorrencia != 0 {
        if rec == 0 || read_usize(G_INJURY_TYPE_CAN_RECUR + t) == 0 {
            return -1;
        }
        if rec < 0 {
            if friendly_random(rec as i32 / 10) == 0 {
                let r = physical_record(this, read_usize(p.addr()));
                write_u8(r + physical_record::RECURRING_TYPE, kind as u8);
                write_u8(r + physical_record::RECURRENCE_GRADE, 1);
            }
            return -1;
        }
        let r = physical_record(this, read_usize(p.addr()));
        write_u8(r + physical_record::RECURRING_TYPE, kind as u8);
        write_u8(r + physical_record::RECURRENCE_GRADE, rec as u8);
        return -1;
    }
    let antiga = read_usize(physical_record(this, read_usize(p.addr())) + physical_record::CURRENT_INJURY) as i32;
    let mut remaining: u16 = 0; // the local’s low word (the high one is 0)
    if antiga != -1 {
        if !(kind == 0x4d || kind == 0x4e || kind == 0x4f || kind == 0x51) {
            return -1;
        }
        covered!("cqb_5 swaps the injury");
        let r = physical_record(this, read_usize(p.addr()));
        let l = InjuryEntry(injury_entry(this, antiga as usize));
        remaining = l.days_left() as u16;
        exe::file_llist_add_node(read_usize(this + injury_fields::INJURY_HISTORY), r + physical_record::HISTORY_FIRST, r + physical_record::HISTORY_LAST, (l.addr()) as usize as *const u8);
        write_u8(l.addr(), 0xff);
        write_i32(physical_record(this, read_usize(p.addr())) + physical_record::CURRENT_INJURY, -1);
    }
    write_u8(physical_record(this, read_usize(p.addr())) + physical_record::LAST_INJURY_TYPE, kind as u8);
    // the place
    let mut slot: i32 = -1;
    let array = read_usize(this + injury_fields::INJURY_ENTRIES);
    if array != 0 {
        let n = read_usize(this + injury_fields::INJURY_ENTRY_COUNT) as i32;
        let mut i = 0;
        while i < n {
            if read_u8(array + i as usize * 0x30) == 0xff {
                slot = i;
                break;
            }
            i += 1;
        }
    }
    if slot == -1 {
        let new = (read_usize(this + injury_fields::INJURY_ENTRY_COUNT) as i32).wrapping_add(100);
        let size = (new as usize).wrapping_mul(0x30);
        let v = if array != 0 {
            exe::crt_realloc(array, (size) as u32)
        } else {
            exe::crt_malloc((size) as u32)
        };
        write_usize(this + injury_fields::INJURY_ENTRIES, v);
        if v == 0 {
            show_error_at(0x9e7f28, 0x909); // injury.cpp
            return -1;
        }
        let old = read_usize(this + injury_fields::INJURY_ENTRY_COUNT) as i32;
        let mut i = old;
        while i < new {
            write_u8(read_usize(this + injury_fields::INJURY_ENTRIES) + i as usize * 0x30, 0xff);
            i += 1;
        }
        write_i32(this + injury_fields::INJURY_ENTRY_COUNT, new);
        slot = old;
    }
    let off = slot as usize * 0x30;
    write_u8(read_usize(this + injury_fields::INJURY_ENTRIES) + off, kind as u8);
    let mut of_match = false;
    if !game.is_null() {
        for k in 0..50usize {
            let mut club = game.home_club();
            let found = if club.squad(k) == p.addr() {
                true
            } else if read_usize(game.away_club().addr() + club::SQUAD + 4 * k) == p.addr() {
                club = game.away_club();
                true
            } else {
                false
            };
            if found {
                if !club.is_null() {
                    exe::fill_match_record_from_fixture(game, club, read_usize(this + injury_fields::INJURY_ENTRIES) + off + 1);
                    of_match = true;
                }
                break;
            }
        }
    }
    if !of_match {
        write_u8(read_usize(this + injury_fields::INJURY_ENTRIES) + off.addr() + injury_entry::MATCH_GOALS_FOR, 0xff);
    }
    // o melhor fisioterapeuta
    let mut best: i8 = 0;
    if !p.club_job().is_null() {
        for k in 0..3usize {
            let f = Staff(read_usize(p.club_job().addr() + club::PHYSIOS + 4 * k));
            if f.is_null() {
                continue;
            }
            let np = f.non_player();
            if np.is_null() {
                continue;
            }
            if exe::non_player_attribute_rating(np, np.physiotherapy() as i8) as i8 > best {
                let np = read_usize(read_usize(p.club_job().addr() + club::PHYSIOS + 4 * k) + staff::NON_PLAYER);
                best = exe::non_player_attribute_rating(np, read_u8(np + non_player::PHYSIOTHERAPY) as i8) as i8;
            }
        }
    }
    // the days
    covered!("cqb_5 duration");
    let mut extra = (read_i16(G_INJURY_TYPE_VARIABLE_DAYS + t) as i32).wrapping_mul(0x23 - best as i32) / 20; // cqb5: o fisioterapeuta encurta
    let s1 = friendly_random(best as i32 + 5);
    let s2 = friendly_random(0x14);
    if s1 > s2 {
        extra = extra.wrapping_sub(friendly_random(extra as i16 as i32));
    }
    if kind == 0x51 {
        extra = 0;
    }
    extra = extra.wrapping_add(remaining as i32);
    let age = (p.age() as u8) as i8;
    if kind != 0x51 && read_i16(G_INJURY_TYPE_BASE_DAYS + t) > 10 {
        if age > 0x1e {
            let ax = ((p.player().injury_proneness() as i32) as i16).wrapping_add(age as i16).wrapping_sub(0x23);
            if ax > 0 {
                extra = extra.wrapping_add(friendly_random(ax as i32));
            }
        }
        let al = (p.player().injury_proneness() as u8) as i8;
        if al > 10 {
            extra = extra.wrapping_add(friendly_random((al as i16 - 10) as i32));
        }
    }
    let days = read_i16(G_INJURY_TYPE_BASE_DAYS + t).wrapping_add(extra as i16);
    let n = days as i32;
    let mut i = 0;
    while i < n {
        let g = read_usize(G_STAFF_STATE_TABLE).wrapping_add(read_usize(p.addr()).wrapping_mul(staff_state::SIZE)) + staff_state::UNREST_LEVEL;
        if read_u8(g) >= 100 {
            break;
        }
        if friendly_random((p.player().natural_fitness() as i32) * 5 + 0xc) == 0 {
            let g = read_usize(G_STAFF_STATE_TABLE).wrapping_add(read_usize(p.addr()).wrapping_mul(staff_state::SIZE)) + staff_state::UNREST_LEVEL;
            write_u8(g, read_u8(g).wrapping_add(1));
        }
        i += 1;
    }
    if retroativa == 0 {
        let club = p.club_job();
        if !club.is_null() {
            if exe::human_manager_is_human_club(club, 0, (1) as u32, (0) as u32, 0) == 0 && days >= 100 {
                if exe::staff_is_transfer_listed(p, 0) == 0 && read_usize(G_TRANSFER_MANAGER) != 0 {
                    let tm = TransferManagerFields(read_usize(G_TRANSFER_MANAGER));
                    let m = read_usize(tm.shortlist_manager() + shortlist_manager_fields::CLUB_SHORTLISTS).wrapping_add(read_usize(p.club_job().addr()).wrapping_mul(9)) + 8;
                    write_u8(m, 100);
                }
            }
        }
        let s = friendly_random(0x32);
        if n >= s + 0x1e && read_usize(G_TRANSFER_MANAGER) != 0 && read_usize(read_usize(G_TRANSFER_MANAGER) + transfer_manager_fields::SHORTLIST_MANAGER) != 0 {
            covered!("cqb_5 suspends the targets");
            exe::shortlist_manager_suspend_clubs_shortlisting_player(read_usize(read_usize(G_TRANSFER_MANAGER) + transfer_manager_fields::SHORTLIST_MANAGER), p, (0) as u32); // cqb5: the clubs targeting him suspend
        }
    }
    write_i16(read_usize(this + injury_fields::INJURY_ENTRIES) + off.addr() + injury_entry::DAYS_OUT, days);
    write_i16(read_usize(this + injury_fields::INJURY_ENTRIES) + off.addr() + injury_entry::DAYS_LEFT, days);
    covered!("cqb_5 back to training");
    let return_days = return_to_training_days(kind, days); // cqb5: the return to training by percentage
    write_i16(read_usize(this + injury_fields::INJURY_ENTRIES) + off.addr() + injury_entry::TRAINING_RETURN_DAYS, return_days);
    write_i16(read_usize(this + injury_fields::INJURY_ENTRIES) + off.addr() + injury_entry::TRAINING_DAYS_LEFT, read_i16(read_usize(this + injury_fields::INJURY_ENTRIES) + off.addr() + injury_entry::TRAINING_RETURN_DAYS));
    let mut out = [0u8; 8];
    if retroativa != 0 {
        let s = friendly_random(n);
        let mut d = [0u8; 8];
        let r = exe::date_sub_days(G_CURRENT_DATE, (d.as_mut_ptr()) as *mut u8 as usize, (s + 1) as u32);
        exe::date_operator_3d(read_usize(this + injury_fields::INJURY_ENTRIES) + off.addr() + injury_entry::DATE, (out.as_mut_ptr()) as usize, r);
    } else {
        exe::date_operator_3d(read_usize(this + injury_fields::INJURY_ENTRIES) + off.addr() + injury_entry::DATE, (out.as_mut_ptr()) as usize, G_CURRENT_DATE);
    }
    exe::injury_update_player_fitness(this, p);
    exe::injury_post_injury_news(this, p, read_usize(this + injury_fields::INJURY_ENTRIES) + off.addr(), news);
    write_i32(physical_record(this, read_usize(p.addr())) + physical_record::CURRENT_INJURY, slot);
    if rec != 0 && read_usize(G_INJURY_TYPE_CAN_RECUR + t) != 0 {
        if rec < 0 {
            if friendly_random(rec as i32 / 10) == 0 {
                write_u8(physical_record(this, read_usize(p.addr())) + physical_record::RECURRING_TYPE, kind as u8);
                if friendly_random(rec as i32) == 0 {
                    write_u8(physical_record(this, read_usize(p.addr())) + physical_record::RECURRENCE_GRADE, 1);
                }
            }
        } else {
            write_u8(physical_record(this, read_usize(p.addr())) + physical_record::RECURRING_TYPE, kind as u8);
            write_u8(physical_record(this, read_usize(p.addr())) + physical_record::RECURRENCE_GRADE, rec as u8);
        }
    }
    if !p.national_job().is_null() && read_usize(G_NATIONAL_TEAMS) != 0 {
        exe::nationalteams_withdraw_injured_player(read_usize(G_NATIONAL_TEAMS), p, read_i16(read_usize(this + injury_fields::INJURY_ENTRIES) + off.addr() + injury_entry::DAYS_OUT) as u16 as u32);
    }
    write_u8(physical_record(this, read_usize(p.addr())) + physical_record::TRAINING_NEWS_SENT, 0);
    exe::injury_roll_recurring_injury(this, physical_record(this, read_usize(p.addr())), read_usize(this + injury_fields::INJURY_ENTRIES) + off.addr());
    let r = physical_record(this, read_usize(p.addr()));
    if read_u8(r + physical_record::RECURRING_TYPE) as i8 == kind && rec >= 0 {
        write_u8(r + physical_record::RECURRENCE_GRADE, read_u8(r + physical_record::RECURRENCE_GRADE).wrapping_add(1));
        let c = read_u8(physical_record(this, read_usize(p.addr())) + physical_record::RECURRENCE_GRADE) as i8;
        if c > 1 {
            let mut e = 200 - read_i16(G_INJURY_TYPE_BASE_DAYS + t) as i32;
            if e <= 5 {
                e = 5;
            }
            if rec > 0 {
                e /= rec as i32;
            }
            let s1 = friendly_random(c as i32);
            let s2 = friendly_random(e);
            if s1 > s2 && read_usize(G_PLAYER_REGEN) != 0 {
                covered!("cqb_5 retires through relapses");
                exe::player_regen_schedule_injury_retirement(read_usize(G_PLAYER_REGEN), p, read_i16(read_usize(this + injury_fields::INJURY_ENTRIES) + off.addr() + injury_entry::TRAINING_RETURN_DAYS));
            }
        }
    }
    // retirement by age and by a long return to training
    let return_days = || read_i16(read_usize(this + injury_fields::INJURY_ENTRIES) + off.addr() + injury_entry::TRAINING_RETURN_DAYS) as i32;
    let propensao = || p.player().injury_proneness() as i32;
    let years = || (p.age() as i8) as i32;
    let encerra = (age > 0x24 && return_days() > 0x78 - propensao() - years() && friendly_random(return_days()) > 0x5a - years())
        || (age > 0x21 && return_days() > 0x96 - propensao() - years() && friendly_random(return_days()) > 0x5a - years())
        || (age > 0x1f && return_days() > 0x12c - years() && friendly_random(return_days()) > 0xc8 - years())
        || (return_days() > 0x1f4 && friendly_random((p.player().natural_fitness() as i32) + 5) == 0);
    if encerra && read_usize(G_PLAYER_REGEN) != 0 {
        covered!("cqb_5 retires through injury");
        exe::player_regen_schedule_injury_retirement(read_usize(G_PLAYER_REGEN), p, read_i16(read_usize(this + injury_fields::INJURY_ENTRIES) + off.addr() + injury_entry::TRAINING_RETURN_DAYS));
    }
    if surto != 0 && (kind == 1 || kind == 0 || kind == 2) {
        let club = p.club_job();
        if !club.is_null() {
            exe::injury_add_illness_outbreak(this, (G_CURRENT_DATE) as usize as *mut [u8; 8], kind_arg, (read_usize(club.addr()) as i32) as i32 as usize, 0);
        }
    }
    slot
}

/// Posts injury news 2000 (the person, type, date, days, birth date and match): over 100 days, to everyone if the world
/// reputation is above 8000, otherwise to the interested clubs; up to 100, to the human club, the contract club and the
/// national team.
///
/// `injury_post_injury_news(p, l, arg)`. The function map gives it as stdcall: the original replaces ecx with
/// `G_TRANSFER_MANAGER` right at entry; the only call site, in `add_injury`, puts the Injury in ecx: thiscall with this
/// unused; ret 0xc; SEH frame without destructor. The interested clubs
/// (`exe::transfer_manager_collect_player_news_recipients` on `G_TRANSFER_MANAGER` with 0x5a, up to 30) and the
/// national team (`national_job()`) if it fits; news 0x7d0 (local): 0..3 the person (id and the `names::ID` of
/// `staff::FIRST_NAME`/`staff::SECOND_NAME`/`staff::COMMON_NAME`, 0 if missing), 4 = the type, 5/6 = the injury date
/// (`date()` signed, `date_year()` unsigned), 7 = the days (`days_out()`), 8/9 = the birth date (`date_of_birth()`,
/// `date_of_birth_year()`), 0xa..0xc = the match record (`match_club_id()`, `match_opponent_id()`, +9) or −1 with no
/// match (`match_mark()` = 0xff), 0xd = arg, 0xe = the club id or −1, 0xf = 0x420e9; the match in the news
/// (`exe::write_match_record_to_news` with byte 0x10). Over 100 days: with world reputation (`world_reputation()` of
/// the player sheet) above 8000, to everyone (`exe::news_send_to_all_managers`); otherwise to the interested clubs
/// (`exe::news_send_to_club_manager`). Up to 100: a human club (`exe::news_club_has_human_manager`), to the club; the
/// contract club (`injury_main_contract_stored`, `injury_club_of_contract`) if it is a different one; the national
/// team.
/// Original: `injury_post_injury_news` (0x62dca0, injury.cpp, thiscall (this sem uso), ret 0xc).
pub(crate) unsafe extern "thiscall" fn injury_post_injury_news(_this: usize, p: usize, l: usize, arg: u32) {
    let l = InjuryEntry(l);
    let p = Staff(p);
    covered!("cqb_5 injury news");
    let tm = read_usize(G_TRANSFER_MANAGER);
    let mut clubs = [0usize; 30];
    let mut n: i8 = 0;
    if tm != 0 {
        n = exe::transfer_manager_collect_player_news_recipients(tm, p, 0x5a, clubs.as_mut_ptr(), 0x1e) as i8;
    }
    let sel = p.national_job();
    if !sel.is_null() && (0..0x1e).contains(&n) {
        clubs[n as usize] = sel.addr();
        n += 1;
    }
    let mut local = [0u32; 0x38]; // the local news item (0xe0 bytes)
    let nw = local.as_mut_ptr() as usize;
    exe::new_newsitem(nw, 0x7d0, 0);
    exe::newsitem_set_slot(nw, 0, read_usize(p.addr()) as u32);
    for k in 1..4usize {
        let q = read_usize(p.addr() + staff::FIRST_NAME * k);
        exe::newsitem_set_slot(nw, k as i8, if q != 0 { read_usize(q + names::ID) as u32 } else { 0 });
    }
    exe::newsitem_set_slot(nw, 4, read_i8_as_i32(l.addr()) as u32);
    exe::newsitem_set_slot(nw, 5, l.date() as i32 as u32);
    exe::newsitem_set_slot(nw, 6, l.date_year() as u16 as u32);
    exe::newsitem_set_slot(nw, 7, l.days_out() as i32 as u32);
    exe::newsitem_set_slot(nw, 8, p.date_of_birth() as i32 as u32);
    exe::newsitem_set_slot(nw, 9, (p.date_of_birth_year() as i16) as u16 as u32);
    if l.match_mark() != 0xff {
        exe::newsitem_set_slot(nw, 0xa, l.match_club_id() as u32);
        exe::newsitem_set_slot(nw, 0xb, l.match_opponent_id() as u32);
        exe::newsitem_set_slot(nw, 0xc, read_usize(l.addr() + 9) as u32);
    } else {
        exe::newsitem_set_slot(nw, 0xa, u32::MAX);
        exe::newsitem_set_slot(nw, 0xb, u32::MAX);
        exe::newsitem_set_slot(nw, 0xc, u32::MAX);
    }
    exe::newsitem_set_slot(nw, 0xd, arg);
    let club = p.club_job();
    exe::newsitem_set_slot(nw, 0xe, if !club.is_null() { read_usize(club.addr()) as u32 } else { u32::MAX });
    exe::newsitem_set_slot(nw, 0xf, 0x420e9);
    let mut mark: u8 = 0x10;
    exe::write_match_record_to_news(l.addr() + 1, nw, &mut mark);
    let news = read_usize(G_NEWS);
    if l.days_out() > 100 {
        let f = p.player();
        if !f.is_null() && f.world_reputation() > 0x1f40 {
            exe::news_send_to_all_managers(read_usize(G_NEWS), nw);
        } else {
            let mut i: i8 = 0;
            while i < n {
                exe::news_send_to_club_manager(read_usize(G_NEWS), nw, clubs[i as usize]);
                i += 1;
            }
        }
        return;
    }
    if p.club_job().is_null() {
        return;
    }
    if exe::news_club_has_human_manager(news, p.club_job()) == 0 {
        return;
    }
    exe::news_send_to_club_manager(read_usize(G_NEWS), nw, p.club_job());
    let c = injury_main_contract_stored(p.addr());
    if !c.is_null() && injury_club_of_contract(c.addr()) != 0 {
        let x = injury_club_of_contract((injury_main_contract_stored(p.addr())).addr());
        if x != p.club_job().addr() {
            let y = injury_club_of_contract((injury_main_contract_stored(p.addr())).addr());
            exe::news_send_to_club_manager(read_usize(G_NEWS), nw, y);
        }
    }
    let sel = p.national_job();
    if !sel.is_null() {
        exe::news_send_to_club_manager(read_usize(G_NEWS), nw, sel);
    }
}

/// Adds delta to the byte at a (8-bit wrapping, like the original's add/dec).
pub(crate) unsafe fn add_to_byte(a: usize, delta: u8) {
    write_u8(a, read_u8(a).wrapping_add(delta));
}

/// Address of the 31-byte physical record of person index idx in [this].
pub(crate) unsafe fn physical_record_by_index(this: usize, idx: i32) -> usize {
    read_usize(this).wrapping_add((idx as u32).wrapping_mul(31) as usize)
}

/// True when the record's recurring injury type (+0x12) has the given category in the type table (0x9e7ad9).
pub(crate) unsafe fn is_recurring_category(this: usize, idx: i32, category: u8) -> bool {
    let r = read_i8(physical_record_by_index(this, idx) + physical_record::RECURRING_TYPE);
    r > -1 && *((0x9e7ad9 + (r as isize * 13) as usize) as *const u8) == category
}

/// The comparer's dry run: the copy runs only the training phase (without freeing the knock list, without the day-180
/// fitness, without the new injury or the end routines); `INJURY_DAILY_STOPPED` marks that it has reached a new injury
/// (`add_injury`, which allocates and sends a news item) or the fitness update for everyone.
pub(crate) static INJURY_DAILY_DRY_RUN: AtomicBool = AtomicBool::new(false);
pub(crate) static INJURY_DAILY_STOPPED: AtomicBool = AtomicBool::new(false);
/// What the copy left in the regions of the training phase, waiting for the original routine to reach the comeback news
/// items (`post_due_recovery_news`).
pub(crate) static mut INJURY_DAILY_PENDING_REGIONS: Option<(Vec<(usize, usize)>, crate::comparison::MemorySnapshot)> = None;

/// O switch dos tipos de lesão (tipo − 0xc, byte da tabela 0x62bcd8): 0 os do +0x1b/+0x36, 1 nenhuma lesão (0x14), 2 o
/// 0x1c, 3 o 0x2d, 4 os 0x3b e 0x3c, 5 só a lesão.
pub(crate) const INJURY_TYPE_CASES: [u8; 0x31] = [
    0, 5, 5, 5, 5, 5, 5, 5, 1, 5, 5, 0, 5, 5, 0, 0, 2, 5, 5, 0, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 3, 5, 5, 5, 5, 5, 5,
    5, 5, 5, 5, 5, 5, 5, 4, 4,
];

/// Daily injury update: frees the match knock list, lowers the injury counters, on day 180 of the first season updates
/// everyone's fitness, draws the training injuries on weekdays, then posts the return news and spreads the outbreaks.
///
/// `Injury::daily_update()`, from the day loop (0x5cccd0) and from advancing to the start date (0x5cc850), every day:
/// frees the match knock list (`injury_fields::MATCH_HIT_LIST`, `exe::drop_llist` and `exe::crt_operator_delete`); the
/// two counters (`injury_entry::DAYS_LEFT`, `injury_entry::TRAINING_DAYS_LEFT`) of each injury in the table (0x30 bytes
/// at `injury_fields::INJURY_ENTRIES`, count `injury_fields::INJURY_ENTRY_COUNT`) go down by one; on day 180 of the
/// first season (`exe::date_operator_3c` with the start date `G_GAME_START_DATE`), everyone's fitness
/// (`exe::injury_update_player_fitness`). Except on Saturday and Sunday (`exe::date_get_weekday`: 5 and 6), the
/// training injuries (`roll_training_injuries`): `G_STAFF_COUNT` / 150 random draws (at least 10) of a person: a player
/// (`.player()`) — otherwise the draw does not count — in jobs 11, 13 and 15 (`job_for_club()`), present
/// (`exe::awol_is_player_awol`), uninjured (`physical_record::CURRENT_INJURY` = −1), passing the risk draws (the player
/// sheet's `injury_proneness()`, the proneness `physical_record::PRONENESS` and the recurrence
/// `physical_record::RECURRING_TYPE`/`physical_record::RECURRENCE_GRADE` of the 31-byte record; rating 20
/// (`goalkeeper()`): random(5) against random(2)), one in three and proneness of 20: the category (the recurrence's, or
/// drawn by the bands 0x9e7f05/0x9e7f06), the type (`exe::injury_choose_injury_type`, serious in the first 1/14 of the
/// draws), the attributes the injury wears (`apply_injury_attribute_loss`: +0x1b, +0x36, +0x1d of the player sheet) and
/// the new injury (`exe::injury_add_injury`); outside the season (`exe::injury_player_in_close_season`) nothing;
/// category 7 with a rating below 15 does not count. At the end the return news (`exe::injury_post_due_recovery_news`)
/// and the illness outbreaks (`exe::injury_spread_illness_outbreaks`).
/// Original: `Injury::daily_update` (0x62b7b0, injury.cpp, thiscall, ret 0).
pub(crate) unsafe extern "thiscall" fn injury_daily_update(this: usize) {
    let list = read_usize(this + injury_fields::MATCH_HIT_LIST);
    if list != 0 {
        if !INJURY_DAILY_DRY_RUN.load(Relaxed) {
            exe::drop_llist(list);
            exe::crt_operator_delete(list);
        }
        write_u32(this + injury_fields::MATCH_HIT_LIST, 0);
    }
    let base = read_usize(this + injury_fields::INJURY_ENTRIES);
    let mut k = 0i32;
    while k < read_i32(this + injury_fields::INJURY_ENTRY_COUNT) {
        let e = base.wrapping_add((k as u32).wrapping_mul(0x30) as usize) + injury_entry::TRAINING_DAYS_LEFT;
        write_u16(e - 2, read_u16(e - 2).wrapping_sub(1));
        write_u16(e, read_u16(e).wrapping_sub(1));
        k += 1;
    }
    if exe::date_operator_3c(G_CURRENT_DATE, read_usize(G_GAME_START_DATE) as u32, read_usize(G_GAME_START_DATE_FLAGS) as u32) != 0 && read_i16(G_CURRENT_DATE) == 0xb4 {
        if INJURY_DAILY_DRY_RUN.load(Relaxed) {
            INJURY_DAILY_STOPPED.store(true, Relaxed);
            return;
        }
        let mut p = read_usize(G_STAFF_TABLE);
        let mut i = 0i32;
        while i < read_i32(G_STAFF_COUNT) {
            exe::injury_update_player_fitness(this, p);
            i += 1;
            p = p.wrapping_add(0x6e);
        }
    }
    if exe::date_get_weekday(G_CURRENT_DATE) as i16 != 6 && exe::date_get_weekday(G_CURRENT_DATE) as i16 != 5 { // cpw9: no training on Saturday and Sunday
        covered!("cpw_9 training day");
        roll_training_injuries(this);
    }
    if INJURY_DAILY_DRY_RUN.load(Relaxed) {
        return;
    }
    exe::injury_post_due_recovery_news(this);
    exe::injury_spread_illness_outbreaks(this);
}

/// The day's training injuries (middle of `injury_daily_update`): draws players and gives them injuries.
pub(crate) unsafe fn roll_training_injuries(this: usize) {
    let mut how_many = (read_i32(G_STAFF_COUNT) / 150) as i16; // cpw9: the training random draws
    if how_many < 10 {
        how_many = 10;
    }
    let total = how_many as i32;
    let graves = (total / 14) as i16 as i32;
    let mut i = 0i32;
    while i < total {
        let idx = friendly_random(read_i32(G_STAFF_COUNT));
        let p = Staff(read_usize(G_STAFF_TABLE).wrapping_add((idx as u32).wrapping_mul(staff::SIZE as u32) as usize));
        'proximo: {
            if p.player().is_null() {
                i -= 1; // not a player: the random roll does not count
                break 'proximo;
            }
            let job = p.job_for_club();
            if job != 0xb && job != 0xf && job != 0xd {
                break 'proximo;
            }
            if exe::awol_is_player_awol(read_usize(G_AWOL), p, 0) != 0 {
                break 'proximo;
            }
            if p.player().goalkeeper() == 0x14 {
                let r5 = friendly_random(5);
                let r2 = friendly_random(2);
                if r5 > r2 {
                    break 'proximo;
                }
            }
            let rec = physical_record_by_index(this, idx);
            if read_i32(rec + physical_record::CURRENT_INJURY) != -1 {
                break 'proximo;
            }
            if read_i8(rec + physical_record::RECURRING_TYPE) > -1 {
                let rec = physical_record_by_index(this, idx);
                let r = friendly_random(100);
                let lim = ((p.player().injury_proneness() as i32 - 3) * 5 + read_i8(rec + physical_record::PRONENESS) as i32 + read_i8(rec + physical_record::RECURRENCE_GRADE) as i32) * 2;
                if r > lim {
                    break 'proximo;
                }
            } else {
                let r = friendly_random(0xa0);
                let lim = ((p.player().injury_proneness() as i32 - 3) * 5 + read_i8(physical_record_by_index(this, idx) + physical_record::PRONENESS) as i32) * 2; // cpw9: the risk without recurrence
                if r > lim {
                    break 'proximo;
                }
                covered!("cpw_9 risk without recurrence");
            }
            if friendly_random(3) != 0 {
                break 'proximo;
            }
            let rec = physical_record_by_index(this, idx);
            if read_i8(rec + physical_record::PRONENESS) < 0x14 {
                break 'proximo;
            }
            let mut category: u8 = 0;
            let mut draw_category = true;
            if read_i8(rec + physical_record::RECURRING_TYPE) > -1 {
                let r1 = friendly_random(read_i8(rec + physical_record::RECURRENCE_GRADE) as i32 + 2);
                let r2 = friendly_random(3);
                if r1 > r2 {
                    let r = read_i8(physical_record_by_index(this, idx) + physical_record::RECURRING_TYPE) as isize;
                    category = read_u8(0x9e7ad9 + (r * 13) as usize);
                    draw_category = false;
                }
            }
            if draw_category {
                loop {
                    category = friendly_random(0xc) as u8;
                    if category == 0 && friendly_random(100) != 0 {
                        continue;
                    }
                    let c = category as i8 as isize * 3;
                    let n = read_i8(0x9e7f06 + c as usize) as i32 - read_i8(0x9e7f05 + c as usize) as i32 + 2;
                    if friendly_random(n) != 0 {
                        break;
                    }
                }
            }
            if p.player().goalkeeper() < 0xf && category == 7 {
                i -= 1;
                break 'proximo;
            }
            if exe::injury_player_in_close_season(p) != 0 {
                break 'proximo;
            }
            let grave: i8 = if i < graves { -1 } else { 0 };
            let kind = exe::injury_choose_injury_type(this, category as i8, grave, p);
            let k = (kind as i8 as i32).wrapping_sub(0xc);
            let case = if (k as u32) > 0x30 { 5 } else { INJURY_TYPE_CASES[k as usize] };
            if case == 1 {
                break 'proximo; // type 0x14: no injury
            }
            if INJURY_DAILY_DRY_RUN.load(Relaxed) {
                INJURY_DAILY_STOPPED.store(true, Relaxed);
                return;
            }
            apply_injury_attribute_loss(this, idx, p, category, case);
            // simplification: the original pushes the type in a dword whose upper bytes have no value; 0x62d250 reads a char
            (exe::injury_add_injury(this, kind as u32, 0, p, 0, 1, (0xffff_ffff) as u32 as i32, 0, 0) as i32);
        }
        i += 1;
    }
}

/// Applies the attribute losses an injury causes (cases 0, 2, 3, 4 of `injury_daily_update`'s switch) to the player record (+0x61).
pub(crate) unsafe fn apply_injury_attribute_loss(this: usize, idx: i32, p: Staff, category: u8, case: u8) {
    let sheet = || p.player();
    match case {
        0 => {
            let a = sheet().acceleration();
            if a == 0x14 {
                if is_recurring_category(this, idx, category) {
                    let f = sheet();
                    let r = friendly_random(3) as u8;
                    add_to_byte(f.addr() + player_sheet::ACCELERATION, 0xffu8.wrapping_sub(r));
                } else if friendly_random(3) != 0 {
                    let f = sheet();
                    let r = friendly_random(2) as u8;
                    add_to_byte(f.addr() + player_sheet::ACCELERATION, 0xffu8.wrapping_sub(r));
                }
            } else if a > 0xf && friendly_random(3) == 0 {
                add_to_byte(sheet().addr() + player_sheet::ACCELERATION, 0xff);
            }
            if sheet().player_pace() == 0x14 {
                if is_recurring_category(this, idx, category) {
                    let f = sheet();
                    let r = friendly_random(3) as u8;
                    add_to_byte(f.addr() + player_sheet::PLAYER_PACE, 0xffu8.wrapping_sub(r));
                } else if friendly_random(3) != 0 {
                    add_to_byte(sheet().addr() + player_sheet::PLAYER_PACE, 0xff);
                }
            } else if sheet().player_pace() > 0x11 && friendly_random(3) == 0 {
                // fix (DEFEITOS_DO_ORIGINAL 0x62b7b0): the original tests and lowers the acceleration (+0x1b) again here
                fixed!("0x62b7b0", "injury lowers pace {} (the original would lower acceleration {})", sheet().player_pace(), sheet().acceleration());
                add_to_byte(sheet().addr() + player_sheet::PLAYER_PACE, 0xff);
            }
        }
        2 => {
            if is_recurring_category(this, idx, category) && sheet().acceleration() == 0x14 && friendly_random(3) == 0 {
                add_to_byte(sheet().addr() + player_sheet::ACCELERATION, 0xff);
            }
        }
        3 => {
            let c = sheet().agility();
            if c == 0x14 {
                write_u8(sheet().addr() + player_sheet::AGILITY, 0x13);
            } else if c > 0xf && friendly_random(3) == 0 {
                add_to_byte(sheet().addr() + player_sheet::AGILITY, 0xff);
            }
        }
        4 => {
            let c = sheet().agility();
            if c == 0x14 {
                if friendly_random(3) != 0 {
                    add_to_byte(sheet().addr() + player_sheet::AGILITY, 0xff);
                }
            } else if c > 0xf && friendly_random(3) == 0 {
                add_to_byte(sheet().addr() + player_sheet::AGILITY, 0xff);
            }
        }
        _ => {}
    }
}

/// At the human managers' clubs, posts the light training return news and updates the daily fitness of injured players;
/// then processes the return queue: entries due today get the news and past entries leave the front.
///
/// `Injury::post_due_recovery_news()`, from the injuries day (`injury_daily_update`), every day; SEH frame only for the
/// local dates. At the clubs of the 16 human managers (the last 16 persons of `G_STAFF_TABLE`), each squad player (50
/// slots, `club.squad()`) who is injured (`physical_record::CURRENT_INJURY`): on the day when start
/// (`injury_entry::DATE`) + days to light training (`training_return_days()`, more than 5) is reached, the light
/// training return news (`exe::injury_post_recovery_news`, once: `physical_record::TRAINING_NEWS_SENT` of the 31-byte
/// record) and the day's fitness (`exe::injury_update_player_fitness`). Then the return queue
/// (`injury_fields::RECOVERY_NEWS_QUEUE`, 22 bytes: +0 date A, +8 date B, `recovery_news_entry::PERSON_ID` id,
/// `recovery_news_entry::FORCE_DELIVERY` and `recovery_news_entry::INJURY_TYPE` what the news carries, count
/// `injury_fields::RECOVERY_NEWS_COUNT`): those with date A today (bsearch `exe::crt_bsearch` with
/// `compare_call_up_records_by_date`, stepping back while not before today, `exe::date_operator_3e`) give the news with
/// the days between B and A (`exe::date_get_difference`); those with date B today (bsearch with
/// `injury_compare_entry_dates`) the full return news; those with date B already past leave the front of the queue.
/// Original: `Injury::post_due_recovery_news` (0x62e010, injury.cpp, thiscall, ret 0).
pub(crate) unsafe extern "thiscall" fn post_due_recovery_news(this: usize) {
    covered!("cpw_9 news back");
    for k in 0..0x10i32 {
        let n = read_i32(G_STAFF_COUNT);
        let s = Staff(read_usize(G_STAFF_TABLE).wrapping_add(((n - k - 1) as u32).wrapping_mul(staff::SIZE as u32) as usize));
        let club = s.club_job();
        if club.is_null() {
            continue;
        }
        for j in 0..50usize {
            let p = club.squad(j);
            if p == 0 || read_i32(p) >= read_i32(G_STAFF_COUNT) {
                continue;
            }
            let i = read_i32(physical_record_by_index(this, read_i32(p)) + physical_record::CURRENT_INJURY);
            if i == -1 {
                continue;
            }
            let inj = InjuryEntry(read_usize(this + injury_fields::INJURY_ENTRIES).wrapping_add((i as u32).wrapping_mul(0x30) as usize));
            let (day, year) = (read_i16(G_CURRENT_DATE), read_u16(G_CURRENT_DATE_YEAR));
            let mut t = [0u8; 8];
            let r = exe::date_add_days(inj.addr() + injury_entry::DATE, (t.as_mut_ptr()) as usize, (inj.training_return_days() as u16) as u32);
            if year == read_u16(r + 2) && day == read_i16(r) && inj.training_return_days() > 5 {
                let mark = physical_record_by_index(this, read_i32(p)) + physical_record::TRAINING_NEWS_SENT;
                if read_u8(mark) == 0 {
                    write_u8(mark, 1);
                    let days = (inj.days_out() as u16).wrapping_sub(inj.training_return_days() as u16);
                    // simplification: the upper bytes of the 8- and 16-bit arguments are uninitialized in the original; 0x630ee0 reads char/short
                    exe::injury_post_recovery_news(this, p, 0, read_u8(inj.addr()) as u32, 0, days as u32);
                }
            }
            exe::injury_update_player_fitness(this, p);
        }
    }
    if read_usize(this + injury_fields::RECOVERY_NEWS_QUEUE) == 0 {
        return;
    }
    let (mut d1, mut d2, mut t) = ([0u8; 8], [0u8; 8], [0u8; 8]);
    exe::date_date_54a110((d1.as_mut_ptr()) as usize);
    exe::date_date_54a110((d2.as_mut_ptr()) as usize);
    exe::date_operator_3d((d1.as_mut_ptr()) as usize, (t.as_mut_ptr()) as usize, G_CURRENT_DATE);
    exe::date_operator_3d((d2.as_mut_ptr()) as usize, (t.as_mut_ptr()) as usize, G_CURRENT_DATE);
    let pd1 = d1.as_ptr() as usize;
    let (d1dia, d1ano) = (read_i16(pd1), read_u16(pd1 + 2));
    let pd2 = d2.as_ptr() as usize;
    let (d2dia, d2ano) = (read_i16(pd2), read_u16(pd2 + 2));
    let last = || read_usize(this + injury_fields::RECOVERY_NEWS_QUEUE).wrapping_add((read_i32(this + injury_fields::RECOVERY_NEWS_COUNT) as u32).wrapping_mul(0x16) as usize).wrapping_sub(0x16);
    let person = |e: usize| read_usize(G_STAFF_TABLE).wrapping_add((read_usize(e) as u32).wrapping_mul(staff::SIZE as u32) as usize);
    // those with date A today
    let mut e = exe::crt_bsearch((d1.as_ptr()) as usize, read_usize(this + injury_fields::RECOVERY_NEWS_QUEUE), read_i32(this + injury_fields::RECOVERY_NEWS_COUNT) as u32, 0x16, 0x778e90);
    if e != 0 {
        if e > read_usize(this + injury_fields::RECOVERY_NEWS_QUEUE) {
            loop {
                e -= 0x16;
                let (day, year) = (read_i16(e), read_u16(e + 2));
                if year > d1ano || (year == d1ano && day > d1dia) || exe::date_operator_3e((d1.as_ptr()) as usize, read_usize(e) as u32, read_usize(e + 4) as u32) != 0 {
                    e += 0x16;
                    break;
                }
                if e <= read_usize(this + injury_fields::RECOVERY_NEWS_QUEUE) {
                    break;
                }
            }
        }
        while e <= last() {
            let (day, year) = (read_i16(e), read_u16(e + 2));
            if year > d1ano || (year == d1ano && day > d1dia) {
                break;
            }
            if exe::date_operator_3e((d1.as_ptr()) as usize, read_usize(e) as u32, read_usize(e + 4) as u32) != 0 {
                break;
            }
            let p = person(e + recovery_news_entry::PERSON_ID);
            let mut dif = [0u8; 8];
            exe::date_get_difference(e + 8, dif.as_mut_ptr(), read_usize(e) as u32, read_usize(e + 4) as u32);
            let pd = dif.as_ptr() as usize;
            let days = (read_u16(pd + 2) as u32).wrapping_mul(365).wrapping_add(read_u16(pd) as u32) as u16;
            exe::injury_post_recovery_news(this, p, 0, read_u8(e + recovery_news_entry::INJURY_TYPE) as u32, read_u8(e + recovery_news_entry::FORCE_DELIVERY) as u32, days as u32);
            e += 0x16;
        }
    }
    // those with date B today: the full loop
    let mut e = exe::crt_bsearch((d1.as_ptr()) as usize, read_usize(this + injury_fields::RECOVERY_NEWS_QUEUE), read_i32(this + injury_fields::RECOVERY_NEWS_COUNT) as u32, 0x16, 0x632040);
    if e == 0 {
        return;
    }
    let diferente = |b: usize| {
        let (day, year) = (read_i16(b), read_u16(b + 2));
        year != d2ano || day != d2dia
    };
    if e > read_usize(this + injury_fields::RECOVERY_NEWS_QUEUE) {
        loop {
            e -= 0x16;
            if diferente(e + 8) {
                e += 0x16;
                break;
            }
            if e <= read_usize(this + injury_fields::RECOVERY_NEWS_QUEUE) {
                break;
            }
        }
    }
    while e <= last() {
        if diferente(e + 8) {
            break;
        }
        let p = person(e + recovery_news_entry::PERSON_ID);
        exe::injury_post_recovery_news(this, p, 1, read_u8(e + recovery_news_entry::INJURY_TYPE) as u32, read_u8(e + recovery_news_entry::FORCE_DELIVERY) as u32, 0);
        e += 0x16;
    }
    // those whose date B has already passed leave the front of the queue
    let n = read_i32(this + injury_fields::RECOVERY_NEWS_COUNT);
    let mut remove: i16 = 0;
    if n > 0 {
        let (hd, ha) = (read_i16(G_CURRENT_DATE), read_u16(G_CURRENT_DATE_YEAR));
        let mut q = read_usize(this + injury_fields::RECOVERY_NEWS_QUEUE) + recovery_news_entry::FULL_RETURN_DATE_YEAR;
        let mut i = 0i32;
        while i < n {
            let year = read_u16(q);
            if ha < year || (ha == year && !(hd > read_i16(q - 2))) {
                break;
            }
            remove = remove.wrapping_add(1);
            i += 1;
            q += 0x16;
        }
        if remove != 0 && remove as i32 != n {
            let base = read_usize(this + injury_fields::RECOVERY_NEWS_QUEUE);
            let t = remove as i32 as usize;
            core::ptr::copy((base + t * 0x16) as *const u8, base as *mut u8, (n as usize - t) * 0x16);
        }
    }
    write_i32(this + injury_fields::RECOVERY_NEWS_COUNT, read_i32(this + injury_fields::RECOVERY_NEWS_COUNT).wrapping_sub(remove as i32));
}

// simplification: the second-leg news (0x630ee0) allocates and the day’s fitness touches the random roll: original only; the copy takes the
// branch. It is also the checkpoint of the training stage on the injuries day (compare_injury_daily_update).

/// (id, person) of a 0x49-byte match slot (id at -0x30), or None when no id or out of range.
pub(crate) unsafe fn staff_of_match_slot(slot: usize) -> Option<(i32, usize)> {
    let id = read_i32(slot - 0x30);
    if id == -1 {
        return None;
    }
    let person = (read_i32(G_STAFF_TABLE) as u32).wrapping_add((id as u32).wrapping_mul(staff::SIZE as u32)) as usize;
    if person != 0 && read_i32(person) >= read_i32(G_STAFF_COUNT) {
        return None;
    }
    Some((id, person))
}

/// Slot level used for match rhythm: +4 if not negative, else +0, else the match default (+0x4d) [inference].
pub(crate) unsafe fn slot_rhythm_level(fixture: MatchRecord, slot: usize) -> i8 {
    let b = read_i8(slot + 4);
    if b >= 0 {
        return b;
    }
    let b = read_i8(slot);
    if b >= 0 {
        b
    } else {
        fixture.minute() as i8 
    }
}

/// Applies a match's physical effects: for the 20 slots of each side, the recovery at a rate based on the slot's level
/// and condition; the person's knocks in the match list become injuries.
///
/// `Injury::apply_match_effects(game, fixture)`, from close_day_match (`close_day_match`) and from the simulated
/// statistics (0x84be20), for every match: for both sides of the match (`match_record::SIDE_SIZE` bytes from
/// `match_record::ROW_MINUTE_OFF`), the 20 slots of 0x49 bytes with a person (id at −0x30, `staff_of_match_slot`). The
/// rate: the level (0x5a in the first eleven with the match flag `no_statistics()`; otherwise the slot's
/// (`slot_rhythm_level`), minus +2 for the substitutes, which with 0xff gives 0) plus (10000 − condition +6) / 100, in
/// 32 bits (the level enters only in the low 16). A game without the flag `home_side_mark()`: half (16 bits). With it:
/// above 33 + random(3) years (`staff::AGE`), × 1.25 (`rdata::F64_1_25`, _ftol); otherwise below 23 − random(5),
/// double. Before the start of the game (`G_GAME_START_DATE` after today, `exe::date_operator_3e`): 0. The recovery
/// (`exe::injury_set_match_condition`) with the condition and the rate. With the knock (−0x11) and the match knock list
/// (`injury_fields::MATCH_HIT_LIST`): each knock of the person (type 7 only with player sheet
/// `player_sheet::GOALKEEPER` of 15 or more) has the severity by +5 (above 95: 2; above 66: 1; above 51: 0; otherwise
/// the previous knock's) and the injury type (`exe::injury_choose_injury_type`); a valid type: end of the current
/// injury (`exe::injury_end_player_injury`) and the new injury (`exe::injury_add_injury` with the game, or 0 for game
/// −2).
/// Original: `Injury::apply_match_effects` (0x62c080, injury.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn apply_match_effects(this: usize, game: usize, fixture: usize) {
    let fixture = MatchRecord(fixture);
    let game = Fixture(game);
    // simplification: the severity is a local of the original that carries over from one hit to the next; with no hit above 51 before,
    // the original reads a stack leftover and the copy uses 0 (the comparer leaves every match with a clash to the original).
    let mut severity: i8 = 0;
    for side in 0..2usize {
        let base = fixture.addr() + match_record::ROW_MINUTE_OFF + match_record::SIDE_SIZE * side;
        for k in 0..0x14i8 {
            let slot = base + 0x49 * k as usize;
            let Some((id, person)) = staff_of_match_slot(slot) else { continue };
            let mark = (fixture.no_statistics() as i8) != 0;
            let level: i8 = if k < 0xb {
                if mark { 0x5a } else { slot_rhythm_level(fixture, slot) }
            } else if read_u8(slot + 2) == 0xff {
                0
            } else {
                slot_rhythm_level(fixture, slot).wrapping_sub(read_i8(slot + 2))
            };
            let c = 0x2710i32.wrapping_sub(read_i16(slot + 6) as i32);
            // simplification: the original adds the whole ecx: the level in the low 16, the upper 16 of 10000 − condition
            let mut v = (c / 100).wrapping_add(((c as u32 & 0xffff_0000) | level as i16 as u16 as u32) as i32); // cpv8: o ritmo
            covered!("cpv_8 pace");
            if (game.home_side_mark() as i8) == 0 {
                covered!("cpv_8 half");
                v = (v as i16 as i32) / 2; // cpv8: without the match mark, half
            } else if read_i8(person + staff::AGE) as i32 > exe::utils_random(3) + 0x21 {
                v = ((v as i16 as i32) as f64 * read_f64(rdata::F64_1_25)) as i32;
            } else if (read_i8(person + staff::AGE) as i32) < 0x17 - exe::utils_random(5) {
                covered!("cpv_8 youngster");
                v = v.wrapping_add(v); // cpv8: the young player counts double
            }
            if exe::date_operator_3e(G_GAME_START_DATE, read_i32(G_CURRENT_DATE) as u32, read_i32(G_CURRENT_DATE_LEAP) as u32) != 0 {
                v = 0;
            }
            exe::injury_set_match_condition(this, person, read_i16(slot + 6), v as i16);
            if read_u8(slot - 0x11) == 0 || read_i32(this + injury_fields::MATCH_HIT_LIST) == 0 {
                continue;
            }
            let list = Llist(read_i32(this + injury_fields::MATCH_HIT_LIST) as usize);
            list.set_cursor(((list.head() as u32)) as usize);
            let mut e = exe::llist_get_next(read_i32(this + injury_fields::MATCH_HIT_LIST) as usize);
            while e != 0 {
                let kind = read_i8(e + 4);
                if read_i32(e) == id && (kind != 7 || read_i8(read_i32(person + staff::PLAYER) as usize + player_sheet::GOALKEEPER) >= 0xf) {
                    let g = read_i8(e + 5);
                    if g > 0x5f {
                        severity = 2;
                    } else if g > 0x41 {
                        severity = 1;
                    } else if g > 0x32 {
                        severity = 0;
                    }
                    let t = exe::injury_choose_injury_type(this, kind, severity, person);
                    if (t as i8) >= 0 {
                        covered!("cpv_8 collision becomes injury");
                        exe::injury_end_player_injury(this, person, 0);
                        let j = if read_i32(game.addr()) == -2 { 0 } else { game.addr() };
                        exe::injury_add_injury(this, t as u32, 0, person, j as u32, 1, -1, 0, 0);
                    }
                }
                e = exe::llist_get_next(read_i32(this + injury_fields::MATCH_HIT_LIST) as usize);
            }
        }
    }
}

/// True when the person has an entry in the match's injury list that reaches the injury (same check as `apply_match_effects`);
/// cursor restored.
pub(crate) unsafe fn has_injury_hit(this: usize, id: i32, person: Staff) -> bool {
    let list = Llist(read_i32(this + injury_fields::MATCH_HIT_LIST) as usize);
    let cursor = list.cursor() as u32;
    list.set_cursor(((list.head() as u32)) as usize);
    let mut found = false;
    let mut e = exe::llist_get_next(list);
    while e != 0 && !found {
        found = read_i32(e) == id && (read_i8(e + 4) != 7 || read_i8((person.player().addr() as i32) as usize + player_sheet::GOALKEEPER) >= 0xf);
        e = exe::llist_get_next(list);
    }
    list.set_cursor((cursor) as usize);
    found
}

/// Returns the match knock list (`injury_fields::MATCH_HIT_LIST`) item with the person's id, or 0.
///
/// `Injury::find_match_injury(person)`: the item of the match knock list (`injury_fields::MATCH_HIT_LIST`; cursor
/// restarts from the head, `set_cursor(head())`, `exe::llist_get_next`) with the person's id, or 0 (also with no list).
/// Used by the staff screens (0x870650, 0x885820).
/// Original: `Injury::find_match_injury` (0x62bf60, injury.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn find_match_injury(this: usize, person: usize) -> usize {
    let list = Llist(read_i32(this + injury_fields::MATCH_HIT_LIST) as usize);
    if list.is_null() {
        return 0;
    }
    list.set_cursor(((list.head() as u32)) as usize);
    let mut e = exe::llist_get_next(read_i32(this + injury_fields::MATCH_HIT_LIST) as usize);
    while e != 0 {
        if read_i32(e) == read_i32(person) {
            return e;
        }
        e = exe::llist_get_next(read_i32(this + injury_fields::MATCH_HIT_LIST) as usize);
    }
    0
}

/// 1 if the person's current injury (`exe::injury_get_player_injury` on `G_INJURY`) is a holiday (type 0x51)
/// Original: `Injury::is_player_on_holiday` (0x631550, injury.cpp, thiscall, ret 4 (this não é lido)).
pub(crate) unsafe extern "thiscall" fn is_player_on_holiday(_this: usize, person: usize) -> u8 {
    let e = exe::injury_get_player_injury(read_i32(G_INJURY) as usize, person);
    (e != 0 && *(e as *const u8) == 0x51) as u8
}

/// Address of person id's 31-byte physical record in [lesoes] (current injury at +0xe).
pub(crate) unsafe fn physical_record_of_id(injuries: usize, id: i32) -> usize {
    (read_i32(injuries) as u32).wrapping_add((id as u32).wrapping_mul(31)) as usize
}

/// Ends the person's current injury: the history (except holidays), the return news at a human club (when asked), entry
/// type 0xff and the record's `physical_record::CURRENT_INJURY` set to −1.
///
/// `Injury::end_player_injury(person, news)`, from the day's fitness (`update_player_fitness`, with news), from the
/// match knocks (`apply_match_effects`, without) and from the fitness restart (`injury_reset_player`, without): with a
/// current injury (`physical_record::CURRENT_INJURY` of the record, index into the 0x30-byte table at
/// `injury_fields::INJURY_ENTRIES`; −1 none): except holidays (type 0x51), the history
/// (`injury_fields::INJURY_HISTORY`, `exe::file_llist_add_node` with `physical_record::HISTORY_FIRST` and
/// `physical_record::HISTORY_LAST` of the record); with `news` and the person's club (`club_job()`) human
/// (`exe::human_manager_is_human_club`), the return news (`exe::injury_post_recovery_news` with 1 and the type). The
/// type becomes 0xff and `physical_record::CURRENT_INJURY` −1. Without a person: the error box (line 0xc87).
/// Original: `Injury::end_player_injury` (0x62e700, injury.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn end_player_injury(this: usize, person: usize, news: u32) {
    let person = Staff(person);
    if person.is_null() {
        show_error_at(0x9e7f28, 0xc87);
        return;
    }
    let id = read_i32(person.addr());
    if id >= read_i32(G_STAFF_COUNT) { // cpv10: the person id
        return;
    }
    if id >= read_i32(G_STAFF_COUNT) / 2 {
        covered!("cpv_10 top half");
    }
    let r = PhysicalRecord(physical_record_of_id(this, id));
    let i = r.current_injury();
    if i == -1 { // cpv10: the current injury
        return;
    }
    if i == 0 {
        covered!("cpv_10 zero entry");
    }
    let e = (read_i32(this + injury_fields::INJURY_ENTRIES) as u32).wrapping_add((i as u32).wrapping_mul(0x30)) as usize;
    if read_u8(e) != 0x51 {
        exe::file_llist_add_node(read_i32(this + injury_fields::INJURY_HISTORY) as usize, r.addr() + physical_record::HISTORY_FIRST, r.addr() + physical_record::HISTORY_LAST, e as *const u8);
    }
    let club = (person.club_job().addr() as i32) as usize;
    if news != 0 && club != 0 {
        if exe::human_manager_is_human_club(club, 0, 1, 0, 0) != 0 {
            // simplification: the original pushes the whole ecx with the type in the low byte; 0x630ee0 reads the byte
            exe::injury_post_recovery_news(this, person, 1, read_u8(e) as u32, 0, 0);
        }
    }
    covered!("cpv_10 end of injury");
    write_u8(e, 0xff); // cpv10: a entrada fica livre
    write_i32(physical_record_of_id(this, read_i32(person.addr())) + physical_record::CURRENT_INJURY, -1); // cpv10: no current injury
}

/// Memory regions `clear_inbox` writes: the box and, with a first news item, +0xd6..+0xde of the 100 news items.
pub(crate) unsafe fn news_box_regions(this: usize, caixa: usize) -> Vec<(usize, usize)> {
    let mut reg = vec![(caixa, 12)];
    let first = read_i32(caixa);
    if first != -1 {
        for k in 0..0x64u32 {
            reg.push(((read_i32(this) as u32).wrapping_add(k.wrapping_add(first as u32).wrapping_mul(0xdf)) as usize + news_item::ID, 8));
        }
    }
    reg
}

/// The person's injury status from the age of the current injury: 2 injured, 1 regaining fitness, 0 fit.
///
/// The current injury is the index at [this] + id × 31 + 0xe (−1 without an injury). The difference from the game date
/// to the injury date (+0x20 of the 48-byte record at [this+4], `exe::date_get_difference`) in years × 365 + days: below +0x2a, 2
/// (injured); below +0x28, 1 (regaining fitness); otherwise 0.
pub(crate) unsafe fn injury_status(this: usize, person: usize) -> u8 {
    let id = read_usize(person);
    let k = read_usize(read_usize(this).wrapping_add(id.wrapping_mul(31)) + physical_record::CURRENT_INJURY) as i32;
    if k == -1 {
        return 0;
    }
    let l = InjuryEntry(read_usize(this + injury_fields::INJURY_ENTRIES).wrapping_add((k as usize).wrapping_mul(48)));
    let mut t = [0u8; 8];
    exe::date_get_difference(G_CURRENT_DATE, t.as_mut_ptr(), read_usize(l.addr() + injury_entry::DATE) as u32, l.date_leap_year() as u32);
    let days = (read_u16(t.as_ptr() as usize + 2) as i32).wrapping_mul(365).wrapping_add(read_i16(t.as_ptr() as usize) as i32);
    if days < l.training_return_days() as i32 {
        return 2; // cpr10: lesionado
    }
    (days < l.days_out() as i32) as u8 // cpr10: recuperando a forma
}

/// updates the daily fitness (`update_player_fitness`) and returns 2 while the injury lasts, 1 while recovering match fitness and 0
/// when fit, by the gap from the injury date to the game date
/// Original: `Injury::get_player_injury_status` (0x62c400, injury.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn get_player_injury_status(this: usize, person: usize) -> u8 {
    if person == 0 {
        show_error_at(0x9e7f28, 0x556);
        return 0;
    }
    if read_usize(person) as i32 >= read_usize(G_STAFF_COUNT) as i32 {
        return 0;
    }
    exe::injury_update_player_fitness(this, person);
    injury_status(this, person)
}

/// Date d + n days into t (Date::add_days); returns the result.
pub(crate) unsafe fn injury_date_add_days(d: usize, n: u32, t: &mut [u8; 8]) -> usize {
    exe::date_add_days(d, (t.as_mut_ptr()) as usize, n)
}

/// Assigns the date at p to date d (`exe::date_operator_3d`).
pub(crate) unsafe fn injury_assign_date(d: usize, p: usize) {
    let mut t = [0u8; 8];
    exe::date_operator_3d(d, (t.as_mut_ptr()) as usize, p);
}

/// Sets date d = game date + n days.
pub(crate) unsafe fn set_today_plus_days(d: usize, n: u32) {
    let mut t = [0u8; 8];
    injury_assign_date(d, injury_date_add_days(G_CURRENT_DATE, n, &mut t));
}

/// Stores slice f in entry +0xc; above 2 subtracts 3 and moves the entry date (+4) to the next day.
pub(crate) unsafe fn advance_time_slice(e: usize, f: i8) {
    write_i8(e + decision_date::SLICE, f);
    if f > 2 {
        write_i8(e + decision_date::SLICE, f.wrapping_sub(3));
        let mut t = [0u8; 8];
        injury_assign_date(e + 4, injury_date_add_days(e + 4, 1, &mut t));
    }
}

/// Finds the person's type-3 decision entry in the 14-byte decision array ([this+0xc], count +0x14), optionally voiding
/// it; returns its address or 0.
///
/// From position +0x18, among the entries up to `limite` (year unsigned, day signed), the person's first type-3 entry
/// is voided (id −1; without `alterar` it is only skipped) and the search stops; then, from that position (or from
/// count − [this+0x1c], if larger), it finds the person's type-3 entry. Returns its address or 0.
pub(crate) unsafe fn find_type3_decision(this: usize, id: i32, limit: &[u8; 8], alterar: bool) -> usize {
    let count = read_usize(this + contract_manager_fields::DECISION_COUNT) as i32;
    let base = read_usize(this + contract_manager_fields::DECISION_DATES);
    let (la, ld) = (u16::from_le_bytes([limit[2], limit[3]]), i16::from_le_bytes([limit[0], limit[1]]));
    let mut i = read_usize(this + contract_manager_fields::DECISION_NEXT_INDEX) as i32;
    let mut cancelled = -1i32;
    while i < count {
        let r = base.wrapping_add((i as usize).wrapping_mul(14));
        let ra = read_u16(r + 6);
        if la < ra || (la == ra && ld < read_i16(r + decision_date::DATE)) {
            break;
        }
        if read_u8(r + decision_date::KIND) == 3 && read_usize(r) as i32 == id {
            if alterar {
                write_u32(r, u32::MAX);
            }
            cancelled = i;
            break;
        }
        i += 1;
    }
    let count = read_usize(this + contract_manager_fields::DECISION_COUNT) as i32;
    i = i.max(count.wrapping_sub(read_usize(this + contract_manager_fields::DECISIONS_ADDED) as i32));
    while i < count {
        let r = read_usize(this + contract_manager_fields::DECISION_DATES).wrapping_add((i as usize).wrapping_mul(14));
        if read_u8(r + decision_date::KIND) == 3 && read_usize(r) as i32 == id && i != cancelled {
            return r;
        }
        i += 1;
    }
    0
}

/// As datas estáticas da `exe::date_add_days`, da 0x54c8e0 e da `exe::date_days_since` (valor e guarda).
pub(crate) const INJURY_DATE_STATICS: [(usize, usize); 6] = [(G_ADD_DAYS_RESULT_DATE, 8), (0xae2469, 1), (G_SUB_DAYS_RESULT_DATE, 8), (0xae249e, 1), (G_DAYS_SINCE_SCRATCH_DATE, 8), (0xae2418, 1)];

/// Club record (0x245 bytes) of index i in G_CLUB_TABLE.
pub(crate) unsafe fn injury_club_by_index(i: i32) -> Club {
    Club(read_usize(G_CLUB_TABLE).wrapping_add((i as usize).wrapping_mul(club::SIZE)))
}

/// Calls Database is_national_team for the club.
pub(crate) unsafe fn injury_is_national_team(club: Club) -> bool {
    exe::database_is_national_team(club) != 0
}

/// Um surto (17 bytes, vetor [this+0x1c], capacidade +0x20, conta +0x24): +0 a data (8 bytes), +8 o tipo da doença,
/// +9 o índice do clube, +0xd o id da partida (−1 sem).
pub(crate) const OUTBREAK_SIZE: usize = 0x11;

/// Whether an illness outbreak of a type takes hold at the club (random draws as `add_illness_outbreak`; never type 4 or national
/// teams).
pub(crate) unsafe fn outbreak_takes_hold(kind: u8, club_i: i32) -> bool {
    if kind == 4 {
        return false;
    }
    if kind == 3 {
        if friendly_random(0xf) != 0 {
            return false;
        }
    } else if friendly_random(4) == 0 { // 1 in 4 is left out
        return false;
    }
    !injury_is_national_team(Club((injury_club_by_index(club_i)).addr()))
}

/// Stores an illness outbreak (date, type, club, fixture) if it takes hold (type 4 never; type 3 with 1 in 15, the
/// others with 3 in 4; outside national teams) and re-sorts the array by date.
///
/// `Injury::add_illness_outbreak(data, kind, club_i, fixture)`: the type is the low byte; if the outbreak takes hold
/// (`outbreak_takes_hold`), the vector (`injury_fields::OUTBREAKS`) grows by 30 when full
/// (`injury_fields::OUTBREAK_CAPACITY`; `exe::crt_realloc`, or `exe::crt_malloc` with no vector; out of memory, the
/// "Error" box for line 0xd01 and nothing), the outbreak is written at the end (date through `exe::date_operator_3d`)
/// and the vector is re-sorted by date (qsort `exe::crt_qsort` with `compare_call_up_records_by_date`).
/// Original: `Injury::add_illness_outbreak` (0x62e820, injury.cpp, thiscall, ret 0x10).
pub(crate) unsafe extern "thiscall" fn add_illness_outbreak(this: usize, data: usize, kind: u32, club_i: i32, fixture: usize) {
    let kind = kind as u8;
    if !outbreak_takes_hold(kind, club_i) {
        return;
    }
    covered!("cpp_8 new outbreak");
    let cap = read_i32(this + injury_fields::OUTBREAK_CAPACITY);
    if read_i32(this + injury_fields::OUTBREAK_COUNT) >= cap {
        let cap = cap.wrapping_add(30);
        write_i32(this + injury_fields::OUTBREAK_CAPACITY, cap);
        let size = (cap as u32).wrapping_mul(OUTBREAK_SIZE as u32);
        let v = read_usize(this + injury_fields::OUTBREAKS);
        let new = if v != 0 {
            exe::crt_realloc(v, size)
        } else {
            exe::crt_malloc(size)
        };
        write_usize(this + injury_fields::OUTBREAKS, new);
        if new == 0 {
            show_error_at(0x9e7f28, 0xd01);
            return;
        }
    }
    let e = read_usize(this + injury_fields::OUTBREAKS).wrapping_add((read_i32(this + injury_fields::OUTBREAK_COUNT) as usize).wrapping_mul(OUTBREAK_SIZE));
    let mut draft = [0u8; 8];
    exe::date_operator_3d(e, (draft.as_mut_ptr()) as usize, data);
    write_u8(e + 8, kind);
    write_i32(e + 9, club_i);
    let id = if fixture != 0 { read_i32(fixture) } else { -1 };
    write_i32(e + illness_outbreak::FIXTURE_ID, id);
    let n = read_i32(this + injury_fields::OUTBREAK_COUNT).wrapping_add(1);
    write_i32(this + injury_fields::OUTBREAK_COUNT, n);
    exe::crt_qsort(read_usize(this + injury_fields::OUTBREAKS), n as u32, OUTBREAK_SIZE as u32, 0x778e90);
}

/// Game date minus five days (Date::sub_days).
pub(crate) unsafe fn five_days_ago() -> [u8; 8] {
    let mut d = [0u8; 8];
    exe::date_sub_days(G_CURRENT_DATE, (&mut d) as *mut [u8; 8] as usize, 5); // five days ago
    d
}

/// True when date limit is after outbreak e's date (unsigned year, then signed day).
pub(crate) unsafe fn is_after_outbreak(limit: &[u8; 8], e: usize) -> bool {
    let day = i16::from_le_bytes([limit[0], limit[1]]);
    let year = u16::from_le_bytes([limit[2], limit[3]]);
    let year_and = read_i16(e + 2) as u16;
    year > year_and || (year == year_and && day > read_i16(e))
}

/// Spreads the illness outbreaks up to the first one after today: one older than five days is removed; the others make
/// random squad players of the club ill.
///
/// `Injury::spread_illness_outbreaks()`; SEH frame without destructor. It walks the outbreaks
/// (`injury_fields::OUTBREAKS`, sorted by date) up to the first one after today. One older than five days
/// (`five_days_ago`, `exe::date_sub_days`) is marked to leave; the others spread: type 3 only on the day itself, with 1
/// to 4 ill (random of 4, +1); the others 0 to 2 (random of 3). Outside national teams (`injury_is_national_team`), up
/// to 20 tries: one of the 50 squad slots (random of 50, `club::SQUAD`), a player (id below `G_STAFF_COUNT`) without
/// that illness (`last_injury_type()` of the 31-byte record at [this]) becomes ill (`exe::injury_add_injury`: the type
/// in the low byte of the outbreak's offset dword, as in the original; the outbreak's fixture,
/// `illness_outbreak::FIXTURE_ID`). At the end, those leaving go from the front of the vector (the others move down) and
/// the count (`injury_fields::OUTBREAK_COUNT`) drops.
/// Original: `Injury::spread_illness_outbreaks` (0x62e9e0, injury.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn spread_illness_outbreaks(this: usize) {
    let five = five_days_ago();
    let mut removidos: i32 = 0;
    let mut k: i32 = 0;
    let mut off: usize = 0;
    while k < read_i32(this + injury_fields::OUTBREAK_COUNT) {
        let e = read_usize(this + injury_fields::OUTBREAKS).wrapping_add(off);
        let hoje4 = read_usize(G_CURRENT_DATE) as u32;
        let (ano_e, ano_h) = (read_i16(e + 2) as u16, (hoje4 >> 16) as u16);
        if ano_h < ano_e || (ano_h == ano_e && (hoje4 as u16 as i16) < read_i16(e)) {
            break; // the first outbreak after today
        }
        if is_after_outbreak(&five, e) {
            covered!("cpp_8 old outbreak");
            removidos += 1;
        } else {
            let kind = read_u8(e + 8);
            let how_many = if kind == 3 {
                if read_usize(G_CURRENT_DATE) as u32 == read_usize(e) as u32 { Some((friendly_random(4) as u8).wrapping_add(1)) } else { None }
            } else {
                Some(friendly_random(3) as u8) // 0 a 2 doentes
            };
            if let Some(mut how_many) = how_many {
                covered!("cpp_8 spread");
                let club = Club((injury_club_by_index(read_i32(read_usize(this + injury_fields::OUTBREAKS).wrapping_add(off) + 9))).addr());
                if !injury_is_national_team(club) {
                    let mut t = 0;
                    while t < 0x14 && (how_many as i8) > 0 {
                        let slot = friendly_random(0x32) as i8 as isize;
                        let p = read_usize((club.addr() + club::SQUAD).wrapping_add((slot * 4) as usize));
                        if p != 0 && read_i32(p) < read_i32(G_STAFF_COUNT) {
                            let e = read_usize(this + injury_fields::OUTBREAKS).wrapping_add(off);
                            let doenca = read_u8(e + 8);
                            let record = PhysicalRecord(read_usize(this).wrapping_add((read_i32(p) as usize).wrapping_mul(31)));
                            if record.last_injury_type() != doenca {
                                exe::injury_add_injury(this, (off as u32 & 0xffff_ff00) | doenca as u32, 0, p, 0, 0, read_i32(e + illness_outbreak::FIXTURE_ID), 0, 0);
                                how_many = how_many.wrapping_sub(1);
                            }
                        }
                        t += 1;
                    }
                }
            }
        }
        k += 1;
        off += OUTBREAK_SIZE;
    }
    let n = read_i32(this + injury_fields::OUTBREAK_COUNT);
    if removidos != 0 && removidos != n {
        let base = read_usize(this + injury_fields::OUTBREAKS);
        core::ptr::copy((base + removidos as usize * OUTBREAK_SIZE) as *const u8, base as *mut u8, (n - removidos) as usize * OUTBREAK_SIZE);
    }
    write_i32(this + injury_fields::OUTBREAK_COUNT, n - removidos);
}

/// Tells whether the person is in the close season: 1 without a person; 1 when the club (without the
/// `club::CONTINENTAL_COMP_ID` mark) is out of its nation's season with less than 40 days to go and there is no future
/// national call-up; otherwise 0.
///
/// `injury_player_in_close_season(person)` (stdcall, ret 4; SEH frame without destructor): without a person, 1. With a
/// national team (`national_job()`), its date (`exe::nationalteams_get_squad_slot_record` on `G_NATIONAL_TEAMS`, the
/// national team's nation `nation()`, the class from `exe::national_teams_get_squad_slot` by bit 3 of
/// `playing_squad()`) after today counts as called up. Without a club (`club_job()`), called up, or a club with
/// `continental_comp_id()` ≠ −1: 0. Otherwise, out of the season of the club's nation (`exe::key_nation_club_in_season`
/// with the two dates) and with less than 40 days to go (`exe::date_days_since` from today to the second date, 16 bits
/// unsigned): 1; otherwise 0.
/// Original: `injury_player_in_close_season` (0x62ce30, injury.cpp, stdcall, ret 4).
pub(crate) unsafe extern "stdcall" fn injury_player_in_close_season(person: usize) -> u32 {
    let person = Staff(person);
    let mut start = [0u32; 2];
    let mut end = [0u32; 2];
    exe::date_date_54a110((start.as_mut_ptr()) as usize);
    exe::date_date_54a110((end.as_mut_ptr()) as usize);
    if person.is_null() {
        return 1;
    }
    let mut called_up = false;
    let national_team = person.national_job();
    if !national_team.is_null() {
        let k = exe::national_teams_get_squad_slot(national_team, (person.playing_squad() & 8) as u32);
        // simplification: the original pushes the argument’s dword with only the low byte replaced by al; 0x76e040 reads only the byte
        let q = exe::nationalteams_get_squad_slot_record(read_usize(G_NATIONAL_TEAMS), national_team.nation().addr(), k as u32);
        let lo = read_usize(q) as u32;
        let (year, ano_h) = ((lo >> 16) as u16, read_i16(G_CURRENT_DATE_YEAR) as u16);
        called_up = year > ano_h || (year == ano_h && (lo as u16 as i16) > read_i16(G_CURRENT_DATE));
    }
    let club = person.club_job();
    if club.is_null() || called_up || (club.continental_comp_id() as i32) != -1 {
        return 0;
    }
    if exe::key_nation_club_in_season(club, (start.as_mut_ptr()) as *mut u32 as usize, (end.as_mut_ptr()) as *mut u32 as usize) != 0 {
        return 0;
    }
    if club_plays_soon(club) {
        fixed!("0x62cf1e", "club {:#x} with a match to come is not in its close season", club.addr());
        return 0;
    }
    if (exe::date_days_since(G_CURRENT_DATE, end[0], end[1]) as u16) < 0x28 {
        return 1;
    }
    0
}

/// Club count without the national teams at the end of the array: [0xae235c] - 2 × [0xae2350].
pub(crate) unsafe fn injury_club_count_without_nations() -> i32 {
    read_i32(G_CLUB_COUNT).wrapping_sub(read_i32(G_NATION_COUNT).wrapping_mul(2))
}

/// Preseason days counting for initial fitness: 0 within the nation's season, else days since its start capped/folded
/// (40, 80 - days).
pub(crate) unsafe fn preseason_days(club: Club, start: &mut [u32; 2], end: &mut [u32; 2]) -> i32 {
    if exe::key_nation_club_in_season(club, (start.as_mut_ptr()) as *mut u32 as usize, (end.as_mut_ptr()) as *mut u32 as usize) != 0 {
        return 0;
    }
    let d = exe::date_days_since((start.as_mut_ptr()) as usize, read_usize(G_CURRENT_DATE) as u32, read_usize(G_CURRENT_DATE_LEAP) as u32);
    if d > 0x50 {
        0x28
    } else if d > 0x28 {
        (0x50u8.wrapping_sub(d as u8)) as i8 as i32
    } else {
        d
    }
}

/// Sets each squad player's initial fitness from the club's pre-season days; non-players leave the squad slot.
///
/// `Injury::init_squad_fitness()`; SEH frame without destructor. For each club (except national teams,
/// `injury_club_count_without_nations`), the pre-season days (`preseason_days`; 0 in season, up to 40); each of the 50
/// slots (`club::SQUAD`) with a person whose id is below `G_STAFF_COUNT`: a player (`.player()`): v = days − (player's
/// `natural_fitness()`)/2 − (person's `professionalism()`)/4 (signed, truncated), between 1 and 40, and the fitness (+8
/// of the 31-byte record at [this]) = 10000 − 75 × v; anyone who is not a player leaves the slot (0), and if their club
/// (`club_job()`) is this one: job (`job_for_club()`, `staff::JOB_FOR_CLUB`) 0xb becomes clubless and 8
/// (`job_kind::COACH`), 0xf becomes 8, 0xd becomes 6.
/// Original: `Injury::init_squad_fitness` (0x62a920, injury.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn init_squad_fitness(this: usize) {
    let mut start = [0u32; 2];
    let mut end = [0u32; 2];
    exe::date_date_54a110((start.as_mut_ptr()) as usize);
    exe::date_date_54a110((end.as_mut_ptr()) as usize);
    let base = read_usize(G_CLUB_TABLE);
    let mut i = 0i32;
    while i < injury_club_count_without_nations() {
        let club = Club(base.wrapping_add((i as usize).wrapping_mul(club::SIZE)));
        let days = preseason_days(club, &mut start, &mut end);
        for s in 0..50usize {
            let slot = club.addr() + club::SQUAD + 4 * s;
            let p = Staff(read_usize(slot));
            if p.is_null() || read_i32(p.addr()) >= read_i32(G_STAFF_COUNT) {
                continue;
            }
            let player = p.player();
            if !player.is_null() {
                covered!("cpp_9 initial form");
                let v = days - ((player.natural_fitness() as u8) as i8 as i32) / 2 - ((p.professionalism() as u8) as i8 as i32) / 4;
                let v = v.clamp(1, 0x28);
                let r = read_usize(this).wrapping_add((read_i32(p.addr()) as usize).wrapping_mul(31));
                write_u16(r + 8, (10000 - v * 75) as u16); // a forma inicial
            } else {
                if p.club_job() == club {
                    match p.job_for_club() {
                        0xb => {
                            p.set_club_job(Club(0));
                            p.set_job_for_club(job_kind::COACH);
                        }
                        0xf => *((p.addr() + staff::JOB_FOR_CLUB) as *mut u8) = 8,
                        0xd => *((p.addr() + staff::JOB_FOR_CLUB) as *mut u8) = 6,
                        _ => {}
                    }
                }
                write_usize(slot, 0);
            }
        }
        i += 1;
    }
}

/// Allocates every person's 31-byte injury record fully fit; players may get a recurring injury (1 in 10) or start
/// injured (1 in 100); the totals go to 0xde1f64.
///
/// `Injury::init_records()`: [this] = 31 bytes per person of `G_STAFF_COUNT` (`exe::crt_malloc`; out of memory, the
/// "Error" box for line 0x7d0 and nothing). Each record: today's date (`exe::date_operator_3d`), form and condition
/// 10000 (`physical_record::FORM`, `physical_record::CONDITION`), wear 0 (`physical_record::FATIGUE`), no injury
/// (`physical_record::CURRENT_INJURY` −1), no recurring injury (`physical_record::RECURRING_TYPE` 0xff), history −1
/// (`physical_record::HISTORY_FIRST`, `physical_record::HISTORY_LAST`), `physical_record::LAST_INJURY_TYPE` 0xff,
/// `physical_record::PRONENESS` 50. A player (`staff::PLAYER`): the type drawn from 82 with weight (+8 of the 13-byte
/// table at 0x9e7ad8) and 1 in 10 becomes recurring; 1 in 100 starts injured: category drawn from 12, type through
/// `exe::injury_choose_injury_type` (severity −1) and the new injury `exe::injury_add_injury`. At the end the two
/// totals in 0xde1f64 ("%d players with ...").
/// Original: `Injury::init_records` (0x62cf70, injury.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn init_records(this: usize) {
    let n = read_i32(G_STAFF_COUNT);
    let v = exe::crt_malloc((n as u32).wrapping_mul(31));
    write_usize(this, v);
    if v == 0 {
        show_error_at(0x9e7f28, 0x7d0);
        return;
    }
    let (mut recorrentes, mut iniciais) = (0i32, 0i32);
    let mut r = v;
    let mut person = read_usize(G_STAFF_TABLE);
    let mut i = 0i32;
    while i < read_i32(G_STAFF_COUNT) {
        let mut draft = [0u8; 8];
        exe::date_operator_3d(r, (draft.as_mut_ptr()) as usize, G_CURRENT_DATE);
        write_u16(r + physical_record::FATIGUE, 0);
        write_u16(r + 8, 10000);
        write_u16(r + physical_record::CONDITION, 10000);
        write_u8(r + physical_record::RECURRING_TYPE, 0xff);
        write_i32(r + physical_record::CURRENT_INJURY, -1);
        write_i32(r + physical_record::HISTORY_FIRST, -1);
        write_i32(r + physical_record::HISTORY_LAST, -1);
        write_u8(r + physical_record::LAST_INJURY_TYPE, 0xff);
        write_u8(r + physical_record::PRONENESS, 0x32);
        if read_usize(person + staff::PLAYER) != 0 {
            let t = friendly_random(0x52) as u8;
            if read_usize((0x9e7ae0usize).wrapping_add((t as i8 as isize * 13) as usize)) != 0 && friendly_random(10) == 0 {
                recorrentes += 1;
                write_u8(r + physical_record::RECURRING_TYPE, t);
            }
            if friendly_random(100) == 0 { // 1 in 100 starts injured
                covered!("cpp_9 initial injury");
                // simplification: the original pushes stack dwords with only the low byte written (the rest is garbage); 0x62d140
                // and 0x62d250 only read the byte: here they go clean
                let category = friendly_random(0xc) as u8;
                let kind = (exe::injury_choose_injury_type(this, (category as u32) as u32 as i8, (0xffff_ffff) as u32 as i8, person) as u32) as u8;
                exe::injury_add_injury(this, kind as u32, 1, person, 0, 1, -1, 0, 0);
                iniciais += 1;
            }
        }
        i += 1;
        person = person.wrapping_add(0x6e);
        r = r.wrapping_add(31);
    }
    let format: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_CRT_SPRINTF);
    format(0xde1f64, 0x9e7f98, recorrentes);
    format(0xde1f64, 0x9e7f74, iniciais);
}

/// Nation whose youth list the club joins (`build_nation_club_lists` rules), or 0 for national teams, no nation or excluded clubs.
pub(crate) unsafe fn injury_youth_list_nation(club: Club) -> usize {
    if injury_is_national_team(club) {
        return 0;
    }
    let nation = club.nation();
    if nation.is_null() || nation.continent() == 0 {
        return 0;
    }
    if on(Opt::RegensAnyClub) {
        // every club side counts, whatever its division
    } else if nation.league_selected() != 0 {
        covered!("cpp_9 key nation");
        if !(club.reputation() <= 2 && club.division().addr() != 0) { // nation with +0x11c
            return 0;
        }
    } else if club.division().addr() == 0 {
        return 0;
    }
    let id = read_usize(club.addr());
    if id == read_usize(G_KEY_CLUB_MLS_ALL_STARS_EAST) || id == read_usize(G_KEY_CLUB_MLS_ALL_STARS_WEST) {
        return 0;
    }
    nation.addr()
}

/// Address of person id's 31-byte physical record (+0x12 recurring type, +0x13 level, +0x14/+0x18 injury history
/// offsets).
pub(crate) unsafe fn injury_history_record(this: usize, id: usize) -> usize {
    read_usize(this).wrapping_add(id.wrapping_mul(31))
}

/// O que a `roll_recurring_injury` decide depois de sortear.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum RecurringInjuryOutcome {
    Nada,
    Marcada,
    Limpar(usize),
    Tratar(usize),
}

/// The plan of `0x62e500`: the random draws and the record marks for a recurring injury; the rest is left to the caller
/// (RecurringInjuryOutcome).
///
/// 1 in 20 (random draw 0x14) and injury `tipo` able to recur ([`0x9e7ae0` + 13 × `tipo`]): the record without a
/// recurring injury takes it (`+0x12` = `tipo`, `+0x13` = 0).
///
/// Of the records with a recurring injury (`+0x12` ≠ 0xff), the one with the highest score (random draw 0x65 − 5 ×
/// level − the player's person `+0x2d`; 100 without a player, signed bytes), stopping at the first with 95 or more.
///
/// Found: a club player (`+0x39`) with reputation (`+0x80`) above 4250, a club without a human (`0x600a50`) and 1 in 3
/// (random draw 3): treat; otherwise clear its mark.
pub(crate) unsafe fn plan_recurring_injury(this: usize, record: usize, injury: *const u8) -> RecurringInjuryOutcome {
    let record = PhysicalRecord(record);
    if record.recurring_type() != 0xff || read_usize((0x9e7ae0isize + *injury as i8 as isize * 13) as usize) == 0 {
        return RecurringInjuryOutcome::Nada;
    }
    let s = friendly_random(0x14);
    if s != 0 { // 1 in 20
        return RecurringInjuryOutcome::Nada;
    }
    covered!("cpm_5 recurring injury");
    record.set_recurrence_grade(s as u8);
    record.set_recurring_type(*injury);
    if read_i32(G_STAFF_COUNT) <= 0 {
        return RecurringInjuryOutcome::Marcada;
    }
    let (mut melhor, mut escolhido, mut person) = (0i8, 0usize, 0usize);
    let mut r = read_usize(this);
    let mut i = 0i32;
    while i < read_i32(G_STAFF_COUNT) {
        if read_u8(r + physical_record::RECURRING_TYPE) != 0xff {
            let p = Staff(read_usize(G_STAFF_TABLE).wrapping_add(i as usize * staff::SIZE));
            let v = friendly_random(0x65) as u8;
            let player = p.player();
            let rating = if player.is_null() { 0x64 } else { v.wrapping_add(read_u8(r + physical_record::RECURRENCE_GRADE).wrapping_mul(0xfb)).wrapping_sub(player.injury_proneness() as u8) };
            if rating as i8 > melhor {
                (melhor, escolhido, person) = (rating as i8, r, p.addr());
            }
            if melhor >= 0x5f { // strong enough: stop
                covered!("cpm_5 strong recurring");
                break;
            }
        }
        i += 1;
        r += 0x1f;
    }
    if escolhido == 0 {
        return RecurringInjuryOutcome::Marcada;
    }
    let club = Club(read_usize(person + staff::CLUB_JOB));
    if read_usize(person + staff::PLAYER) != 0 && !club.is_null() && club.reputation() > 0x109a {
        if exe::human_manager_is_human_club(club, 0, 1, 0, 0) == 0 && friendly_random(3) == 0 && person != 0 {
            return RecurringInjuryOutcome::Tratar(person);
        }
    }
    RecurringInjuryOutcome::Limpar(escolhido)
}

/// with 1 in 20, a recurring-capable injury becomes recurring in the record (`physical_record::RECURRING_TYPE` type,
/// `physical_record::RECURRENCE_GRADE` = 0); among the recurring records, the best score (roll 0x65 − 5 × level −
/// proneness, stops at 95): a player at a big club (reputation > 4250) without a human and 1 in 3 gets a new injury
/// 0x4d/0x4e/0x4f (`exe::injury_add_injury`); otherwise his mark is cleared; it was turned off (DESLIGADAS) from
/// 2026-10-29 to 2026-10-31 (the detour, even passing through, changed the stack residue a later original read: the
/// career left be54a138); since the test criterion changed and the list was emptied, the copy runs again
/// Original: `Injury::roll_recurring_injury` (0x62e500, injury.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn roll_recurring_injury(this: usize, record: usize, injury: *const u8) {
    match plan_recurring_injury(this, record, injury) {
        RecurringInjuryOutcome::Tratar(p) => {
            let id = read_usize(p) as i32;
            let kind = if id < read_i32(G_STAFF_COUNT) && read_usize(p + staff::PLAYER) != 0 {
                read_u8(injury_history_record(this, id as usize) + physical_record::RECURRING_TYPE)
            } else {
                0xff
            };
            let new: u8 = match kind {
                0x0b | 0x11 | 0x17 | 0x1e | 0x23 | 0x29 => 0x4e,
                0x0c | 0x0d | 0x12 | 0x14 | 0x19..=0x1c | 0x1f | 0x24 | 0x25 | 0x2c | 0x2d | 0x3b => 0x4f,
                _ => 0x4d,
            };
            exe::injury_add_injury(this, (record as u32 & 0xffff_ff00) | new as u32, 0, p, 0, 1, -1, 0, 0);
        }
        RecurringInjuryOutcome::Limpar(r) => {
            write_u8(r + physical_record::RECURRING_TYPE, 0xff);
            write_u8(r + physical_record::RECURRENCE_GRADE, 0);
        }
        _ => {}
    }
}

/// Clears the last entry of the person's injury history (`physical_record::HISTORY_LAST` of the 31-byte record = −1,
/// through `exe::file_llist_reset_last_offset`).
///
/// `Injury::reset_player_history(person)`: the person's injury history (31-byte record of the id at [this]) loses its
/// last entry (`exe::file_llist_reset_last_offset` on `injury_fields::INJURY_HISTORY`: `physical_record::HISTORY_LAST`
/// = −1). Returns what `exe::file_llist_reset_last_offset` returns. Null person: the fatal error box (`injury.cpp
/// 5241`), the game ends.
/// Original: `Injury::reset_player_history` (0x631f90, injury.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn reset_player_history(this: usize, person: usize) -> usize {
    if person == 0 {
        fatal_error_at(0x9e7f28, 0x1479);
    }
    let r = PhysicalRecord(injury_history_record(this, read_usize(person)));
    exe::file_llist_reset_last_offset(read_usize(this + injury_fields::INJURY_HISTORY), r.addr() + physical_record::HISTORY_FIRST, r.addr() + physical_record::HISTORY_LAST)
}

/// Resets a person's injury state: removes their items from the match knock list, ends the injury, rewinds the history
/// and restarts the 31-byte record; bit 0 of `staff_state::EXTRA_FLAGS` of the 79-byte record is cleared.
///
/// `Injury::reset_player(id)`: removes from list `injury_fields::MATCH_HIT_LIST` (from the start: `set_cursor(head())`)
/// each item with the id (`exe::llist_remove`); with an injury (`current_injury()` ≠ −1), ends it
/// (`exe::injury_end_player_injury`, no news); restarts the history (`exe::injury_reset_player_history`); the 31-byte
/// record restarts: today's date (`exe::date_operator_3d` of `G_CURRENT_DATE`), form and condition 10000
/// (`physical_record::FORM` +8, `set_condition`), wear 0 (`set_fatigue`), no injury (`set_current_injury(-1)`), no
/// recurring injury (`set_recurring_type(0xff)`), history −1 (`set_history_first`, `set_history_last`),
/// `set_last_injury_type(0xff)`. Bit 0 of `staff_state::EXTRA_FLAGS` of the 79-byte record (`G_STAFF_STATE_TABLE`) is
/// cleared. Returns the address of that byte.
/// Original: `Injury::reset_player` (0x62bfa0, injury.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn injury_reset_player(this: usize, id: u32) -> usize {
    covered!("cpm_5 reset player");
    if read_usize(this + injury_fields::MATCH_HIT_LIST) != 0 {
        let l = Llist(read_usize(this + injury_fields::MATCH_HIT_LIST));
        l.set_cursor(l.head());
        let mut e = exe::llist_get_next(read_usize(this + injury_fields::MATCH_HIT_LIST));
        while e != 0 {
            if read_usize(e) as u32 == id {
                exe::llist_remove(read_usize(this + injury_fields::MATCH_HIT_LIST), e);
            }
            e = exe::llist_get_next(read_usize(this + injury_fields::MATCH_HIT_LIST));
        }
    }
    let r = PhysicalRecord(injury_history_record(this, id as usize));
    let person = read_usize(G_STAFF_TABLE).wrapping_add((id as usize).wrapping_mul(staff::SIZE));
    if (r.current_injury() as usize) as i32 != -1 {
        exe::injury_end_player_injury(this, person, 0);
    }
    exe::injury_reset_player_history(this, read_usize(G_STAFF_TABLE).wrapping_add((id as usize).wrapping_mul(staff::SIZE)));
    let mut draft = [0u8; 8];
    exe::date_operator_3d(r, (draft.as_mut_ptr()) as usize, G_CURRENT_DATE); // today’s date
    write_u16(r.addr() + 8, 10000);
    r.set_condition(10000u16 as i16);
    r.set_fatigue(0); // no fatigue
    r.set_current_injury(-1);
    r.set_recurring_type(0xff);
    r.set_history_first(-1);
    r.set_history_last(-1);
    r.set_last_injury_type(0xff);
    let g = read_usize(G_STAFF_STATE_TABLE).wrapping_add((id as usize).wrapping_mul(staff_state::SIZE)) + staff_state::EXTRA_FLAGS;
    *(g as *mut u8) &= 0xfe;
    g
}

/// Applies a recovery day to person `p`'s 31-byte record (below −1000 in x87 with −0.0035 and 2.5; otherwise the rate
/// or a random draw).
///
/// In the 31-byte record (from [t]): `physical_record::CONDITION` receives `mark` (`set_condition`); the word
/// `physical_record::FATIGUE`, below −1000, rises by trunc((v × −0.0035 (`rdata::F64_NEG_0_0035`) − 2.5
/// (`rdata::F64_2_5`)) × `ritmo`); otherwise, below 1200 − (player sheet `player_sheet::WORK_RATE` + player sheet
/// `player_sheet::STAMINA` + person `staff::PROFESSIONALISM`, 16 bits), it rises by `ritmo`; otherwise, below 1250, it
/// rises by random(`ritmo`) + 1 (`exe::utils_random`). Null person or id outside `G_STAFF_COUNT`: nothing.
/// Original: `recover_injury` (0x62bd10, injury.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn recover_injury(t: usize, p: *const i32, mark: i16, ritmo: i16) {
    if p.is_null() || *p >= read_i32(G_STAFF_COUNT) {
        return;
    }
    let r = PhysicalRecord(read_usize(t).wrapping_add((*p as usize).wrapping_mul(31)));
    r.set_condition(mark);
    let e = (r.addr() + physical_record::FATIGUE) as *mut i16;
    let v = core::ptr::read_unaligned(e);
    if v < -1000 {
        let x = (v as f64 * read_f64(rdata::F64_NEG_0_0035) - read_f64(rdata::F64_2_5)) * ritmo as f64;
        core::ptr::write_unaligned(e, (x as i32).wrapping_add(v as i32) as i16);
        return;
    }
    let sheet = PlayerSheet(read_usize(p as usize + staff::PLAYER));
    let b = |a: usize| read_i8(a) as i16;
    let sum = b(sheet.addr() + player_sheet::WORK_RATE).wrapping_add(b(sheet.addr() + player_sheet::STAMINA)).wrapping_add(b(p as usize + staff::PROFESSIONALISM));
    if (v as i32) < 0x4b0 - sum as i32 {
        core::ptr::write_unaligned(e, v.wrapping_add(ritmo));
    } else if v < 0x4e2 {
        let s = exe::utils_random(ritmo as i32).wrapping_add(1) as i16;
        core::ptr::write_unaligned(e, core::ptr::read_unaligned(e).wrapping_add(s));
    }
}

compare_value!(compare_table_penalty, table_penalty, IDX_TABLE_PENALTY, (linha: i32, coluna: i8, tipo: i8) -> i32);

/// Returns the player's condition: form × condition / 10,000 (minimum 100, maximum 9000 while recovering), or as a
/// percentage (maximum 100).
///
/// `Injury::get_condition(player, in_percent)`: the player's condition: `condition()` (`physical_record::CONDITION`) ×
/// the form (`physical_record::FORM`, +8) / 10,000 from the id's 31-byte record [this], at least 100 and at most 9000
/// while he is recovering (`exe::injury_get_player_injury_status` = 1); as a percentage (× `rdata::F32_0_009999999776`
/// + `rdata::F64_0_5`, _ftol), at most 100. A person outside the players (`G_STAFF_COUNT`): 100 or 10,000. Null player:
/// 0.
/// Original: `Injury::get_condition` (0x62c590, injury.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn get_condition(this: usize, player: usize, in_percent: u32) -> u16 {
    if player == 0 {
        return 0;
    }
    let id = read_usize(player) as i32;
    if id >= read_usize(G_STAFF_COUNT) as i32 {
        return if in_percent != 0 { 100 } else { 10_000 };
    }
    let recuperando = exe::injury_get_player_injury_status(this, player) == 1;
    let r = PhysicalRecord(read_usize(this).wrapping_add((id as usize).wrapping_mul(31)));
    let v = r.condition() as i32 * read_i16(r.addr() + 8) as i32 / 10_000;
    let mut c = if recuperando && v as i16 >= 9000 {
        9000 // the ceiling for those recovering
    } else if v as i16 > 100 {
        v
    } else {
        100
    };
    if in_percent != 0 {
        c = ftol(c as i16 as f64 * read_f32(rdata::F32_0_009999999776) as f64 + read_f64(rdata::F64_0_5));
        if c as i16 > 100 {
            c = 100;
        }
    }
    c as u16
}

/// Updates the day's fitness (`exe::injury_update_player_fitness`) and returns the match condition (out of 10000, or as
/// a percentage).
///
/// `Injury::get_match_condition(player, in_percent)`: without a player, 0; an id outside the persons (`G_STAFF_COUNT`):
/// 10000 (100 as a percentage); otherwise it updates the day's fitness (`exe::injury_update_player_fitness`, once a
/// day) and returns the condition (31-byte record at [this], +0xa), as a percentage × 0.01f
/// (`rdata::F32_0_009999999776`) truncated. Only ax is the return value.
/// Original: `Injury::get_match_condition` (0x62c510, injury.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn get_match_condition(this: usize, player: usize, in_percent: u32) -> u16 {
    if player == 0 {
        return 0;
    }
    let id = read_i32(player);
    if id >= read_i32(G_STAFF_COUNT) {
        return if in_percent != 0 { 100 } else { 10000 };
    }
    exe::injury_update_player_fitness(this, player);
    let c = read_i16(read_usize(this).wrapping_add((read_i32(player) as usize).wrapping_mul(31)).wrapping_add(0xa));
    if in_percent != 0 {
        return ftol(c as f64 * read_f32(rdata::F32_0_009999999776) as f64) as u16; // in percent
    }
    c as u16
}

/// stores the player's training load in the fitness record
/// Original: `Injury::set_training_load` (0x62c660, injury.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn set_training_load(injuries: usize, id: *const i32, value: u8) {
    *training_load_byte(injuries, id) = value;
}

/// Updates a person's fitness once a day: the days since the last update become free, recovery, stopped (injury) or
/// holiday days, which raise or lower fitness (+8) and match condition (`physical_record::CONDITION`); stores today's
/// date.
///
/// `Injury::update_player_fitness(person)`; SEH frame only for the local statics. Once a day (if date +0 of the
/// person's 31-byte record at [this] is already today: nothing), called from the match condition
/// (`get_match_condition`), the injury state (`get_player_injury_status`), the injuries day (`injury_daily_update`) and
/// the return news (`post_due_recovery_news`): every person who plays, every day someone asks. T = days since the last
/// update (`days_since`). Injured (`current_injury()` in the 0x30-byte table at `injury_fields::INJURY_ENTRIES`): by
/// the days since the start (`injury_entry::DATE`) against `training_return_days()` and `days_out()`, the stopped days
/// (loss), recovery days or free days, with the end of the injury (`end_injury`) when it passes `days_out()`. Not
/// injured: free days, except with the national team with a future date
/// (`exe::national_teams_get_squad_slot`/`exe::nationalteams_get_squad_slot_record`) or at a club out of season
/// (`exe::key_nation_club_in_season`, cached in `G_FITNESS_UPDATE_CACHED_CLUB`/`G_FITNESS_UPDATE_CACHED_SEASON_FLAG`
/// with the dates `G_FITNESS_UPDATE_SEASON_START_DATE`/`G_FITNESS_UPDATE_SEASON_END_DATE`): holidays (byte
/// `staff_state::UNREST_LEVEL` of the 79-byte record rises when random(`professionalism()` / 3 + 2) is zero, up to
/// 50) and the pre-season return (15 days, or the middle of a random(2) with form × condition below 80%). The fitness
/// (+8): recovery of 1000 − 12 × (`proneness()` − natural (`natural_fitness()` of the player sheet), 0..100) per free
/// day, loss of 66 per stopped day, capped by natural fitness, stretches above 7000/9000/9850 shrunk (0x96af30,
/// 0x96bad0, 0x968968, 0x968918, 0x967880), and −55 per holiday day; the match condition (`condition()`) rises 500 ×
/// free days and 250 × recovery days times the tiredness factor (`fatigue()`).
///
/// Writes both and today's date.
/// Original: `Injury::update_player_fitness` (0x62c680, injury.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn update_player_fitness(this: usize, person: usize) {
    let person = Staff(person);
    init_static_date(1, G_FITNESS_UPDATE_CACHE_DATE, 0x62ce20);
    init_static_date(2, G_FITNESS_UPDATE_SEASON_START_DATE, 0x62ce10);
    init_static_date(4, G_FITNESS_UPDATE_SEASON_END_DATE, 0x62ce00);
    if person.is_null() {
        return;
    }
    let id = read_i32(person.addr());
    if id >= read_i32(G_STAFF_COUNT) {
        return;
    }
    let sheet = person.player();
    if sheet.is_null() {
        return;
    }
    let rec = PhysicalRecord(read_usize(this).wrapping_add((id as u32).wrapping_mul(31) as usize));
    if read_u16(rec.addr() + 2) == read_u16(G_CURRENT_DATE_YEAR) && read_i16(rec.addr()) == read_i16(G_CURRENT_DATE) {
        return; // already updated today
    }
    let t = days_since(rec.addr());
    let current = rec.current_injury();
    if current > read_i32(this + injury_fields::INJURY_ENTRY_COUNT) || current < -1 {
        rec.set_current_injury(-1);
    }
    // the free days (l38), recovering (l3c), stopped (l34) and on holiday (l30)
    let (mut l3c, mut l38, mut l34, mut l30) = (0i32, 0i32, 0i32, 0i32);
    let i = rec.current_injury();
    if i != -1 {
        let inj = InjuryEntry(read_usize(this + injury_fields::INJURY_ENTRIES).wrapping_add((i as u32).wrapping_mul(0x30) as usize));
        let e = days_since(inj.addr() + injury_entry::DATE);
        let s = inj.training_return_days() as i32;
        if e < s {
            l34 = t;
        } else {
            let f = inj.days_out() as i32;
            if e < f {
                if t < s.wrapping_add(e) {
                    l3c = e - s;
                    l34 = t - (e - s);
                } else {
                    l3c = t;
                }
            } else if t > e - s {
                l38 = t - f;
                l3c = (e - s) - l38;
                l34 = f - l3c;
                end_injury(this, person);
            } else {
                l38 = t;
                end_injury(this, person);
            }
        }
    } else {
        l38 = t;
        let national_team = person.national_job();
        let mut occupied = false;
        if !national_team.is_null() {
            let k = exe::national_teams_get_squad_slot(national_team, (person.playing_squad() & 8) as u32);
            // simplification: the original pushes the argument with al on top (the rest is the person pointer); only the byte counts
            let d = exe::nationalteams_get_squad_slot_record(read_usize(G_NATIONAL_TEAMS), national_team.nation().addr(), (person.addr() as u32 & 0xffff_ff00) | k as u32);
            let (year, hoje) = (read_u16(d + 2), read_u16(G_CURRENT_DATE_YEAR));
            occupied = if year > hoje {
                true
            } else if year < hoje {
                false
            } else {
                read_i16(d) > read_i16(G_CURRENT_DATE)
            };
        }
        let club = person.club_job();
        if !club.is_null() && !occupied {
            if club != Club(read_usize(G_FITNESS_UPDATE_CACHED_CLUB)) || read_u16(G_FITNESS_UPDATE_CACHE_DATE_YEAR) != read_u16(G_CURRENT_DATE_YEAR) || read_i16(G_FITNESS_UPDATE_CACHE_DATE) != read_i16(G_CURRENT_DATE) {
                let mut r = exe::key_nation_club_in_season(club, G_FITNESS_UPDATE_SEASON_START_DATE, G_FITNESS_UPDATE_SEASON_END_DATE);
                if r == 0 && club_plays_soon(club) {
                    fixed!("0x62c976", "club {:#x} with a match to come stays in season for fitness", club.addr());
                    r = 1;
                }
                write_u32(G_FITNESS_UPDATE_CACHED_SEASON_FLAG, (r == 0) as u32);
                write_usize(G_FITNESS_UPDATE_CACHED_CLUB, person.club_job().addr());
                manager_manager_copy_date(G_FITNESS_UPDATE_CACHE_DATE, G_CURRENT_DATE);
            }
            if read_i32(G_FITNESS_UPDATE_CACHED_SEASON_FLAG) != 0 {
                l38 = 0;
                let u6 = exe::date_days_since(G_CURRENT_DATE, read_usize(G_FITNESS_UPDATE_SEASON_END_DATE) as u32, read_usize(G_FITNESS_UPDATE_SEASON_END_DATE_LEAP) as u32) as u16;
                let u7 = exe::date_days_since(G_FITNESS_UPDATE_SEASON_START_DATE, read_usize(G_CURRENT_DATE) as u32, read_usize(G_CURRENT_DATE_LEAP) as u32) as u16;
                if u6 < u7 {
                    let lim = if (u6 as i32) < t { u6 as i32 } else { t };
                    l30 = lim;
                    l3c = t - lim;
                    for _ in 0..lim {
                        let g = read_usize(G_STAFF_STATE_TABLE).wrapping_add((read_i32(person.addr()) as u32).wrapping_mul(staff_state::SIZE as u32) as usize) + staff_state::UNREST_LEVEL;
                        if read_u8(g) >= 0x32 {
                            break;
                        }
                        if friendly_random(person.professionalism() as i32 / 3 + 2) == 0 {
                            write_u8(g, read_u8(g).wrapping_add(1));
                        }
                    }
                } else {
                    let mut x = u6 as i32 - (u7 as i32 + u6 as i32) / 2;
                    if x < 0 {
                        x = 0;
                    }
                    if t < x {
                        x = t;
                    }
                    l3c = x;
                    l34 = t - x;
                }
                if u7 < 0xf {
                    l38 = 0xf - u7 as i32;
                    l3c -= l38;
                    if l3c < 0 {
                        l3c = 0;
                    }
                } else {
                    let (f, mc) = (read_i16(rec.addr() + 8) as i32, rec.condition() as i32);
                    if mc.wrapping_mul(f) / 10000 < 8000 { // cpw8: form below 80% in pre-season
                        covered!("cpw_8 form draw");
                        let r = friendly_random(2);
                        l38 = (r + l3c) / 2;
                        l3c -= l38;
                    }
                }
            }
        }
    }
    // a forma
    let f = read_i16(rec.addr() + 8) as i32;
    let natural = sheet.natural_fitness();
    let mut v = rec.proneness().wrapping_sub(natural);
    if v < 0 {
        v = 0;
    } else if v > 100 {
        v = 100;
    }
    let s = (1000 - 12 * v as i32) as i16 as i32; // cpw8: the recovery per free day
    let half = s / 2;
    let n = natural as i32;
    let floor = ((n * 25 / 20 + 15) * 100) as i16 as i32;
    if l34 != 0 {
        covered!("cpw_8 loss");
    }
    let mut x = f.wrapping_sub(66i32.wrapping_mul(l34)); // cpw8: the loss per day out
    if x < floor {
        x = 4000;
    }
    let m = n * 16 / 20 + 0x54;
    let mut ceiling = m.wrapping_mul(100);
    if (ceiling as i16 as i32) < x {
        ceiling = x;
    }
    x = x.wrapping_add((half as i16 as i32).wrapping_mul(l3c));
    let teto16 = ceiling as i16 as i32;
    if x > teto16 {
        x = teto16;
    }
    if l38 != 0 {
        covered!("cpw_8 recovery");
    }
    x = x.wrapping_add(s.wrapping_mul(l38));
    if f > 0x267a {
        x = scale_above_base(x, f, 0x967880);
    } else if f > 0x2328 {
        x = scale_above_base(x, f, 0x968918);
        if x > 0x267a {
            x = scale_above_base(x, 0x267a, 0x968968);
        }
    } else if x > 0x1b58 {
        x = scale_above_base(x, 0x1b58, 0x96af30);
        if x > 0x2328 {
            x = scale_above_base(x, 0x2328, 0x96bad0);
        }
        if x > 0x267a {
            x = scale_above_base(x, 0x267a, 0x968968);
        }
    }
    if x > 10000 {
        x = 10000;
    }
    let mut form = x.wrapping_sub(55i32.wrapping_mul(l30));
    if form < floor {
        form = 5000;
    }
    let mut e2 = m;
    if (m as i16 as i32) < form {
        e2 = form;
    }
    let e16 = e2 as i16 as i32;
    if form > e16 {
        form = e16;
    }
    // the match condition, by the fatigue factor (+0xc)
    let cansaco = rec.fatigue();
    let mc = rec.condition() as i32;
    let ceiling_k = read_f64(rdata::F64_0_95);
    let k = if cansaco > 1000 {
        let kv = read_f64(rdata::F64_1_4) - cansaco as f64 * read_f64(rdata::F64_0_0004);
        if !(kv > ceiling_k) {
            kv
        } else if l3c > 0 {
            ceiling_k
        } else {
            kv
        }
    } else if l3c > 0 {
        ceiling_k
    } else {
        read_f64(rdata::F64_1)
    };
    let r1 = ftol(l38.wrapping_mul(500) as f64 * k);
    let r2 = ftol(l3c.wrapping_mul(250) as f64 * k);
    let mut cond = r2.wrapping_add(mc).wrapping_add(r1);
    if cond > 10000 {
        cond = 10000;
    }
    write_i16(rec.addr() + 8, form as i16);
    rec.set_condition(cond as i16);
    manager_manager_copy_date(rec.addr(), G_CURRENT_DATE);
}

/// Applies the day's wear to word +0xc of person `id`'s 31-byte record (age, draws of 25 and 13, goalkeeper cap).
///
/// From [t]: below −1000 it goes down 1; under 19 years old (`age()` of the person in `G_STAFF_TABLE`) and negative, it
/// is zeroed; otherwise, from −500 up and with age ≥ random(25) (`exe::utils_random`), it goes down 13, and in the
/// other cases it goes down random(13); a goalkeeper (player sheet position `goalkeeper()` = 20) stays up to 1050. Id
/// outside `G_STAFF_COUNT`: nothing.
/// Original: `daily_wear` (0x62c2f0, injury.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn daily_wear(t: usize, id: i32) {
    if id >= read_i32(G_STAFF_COUNT) {
        return;
    }
    let e = read_usize(t).wrapping_add((id as usize).wrapping_mul(31)).wrapping_add(0xc) as *mut i16;
    let v = core::ptr::read_unaligned(e);
    if v < -1000 {
        core::ptr::write_unaligned(e, v.wrapping_sub(1));
    }
    let p = Staff(read_usize(G_STAFF_TABLE).wrapping_add((id as usize).wrapping_mul(staff::SIZE)));
    let age = p.age() as i8;
    if age < 0x13 && core::ptr::read_unaligned(e) < 0 {
        core::ptr::write_unaligned(e, 0);
    } else if core::ptr::read_unaligned(e) >= -500 && age as i32 >= exe::utils_random(0x19) {
        core::ptr::write_unaligned(e, core::ptr::read_unaligned(e).wrapping_sub(0xd));
    } else {
        let r = exe::utils_random(0xd) as i16;
        core::ptr::write_unaligned(e, core::ptr::read_unaligned(e).wrapping_sub(r));
    }
    let sheet = p.player();
    if !sheet.is_null() && (sheet.goalkeeper() as u8) == 0x14 && core::ptr::read_unaligned(e) >= 0x41a {
        core::ptr::write_unaligned(e, 0x41a);
    }
}

/// draws the injury type for the body part and severity, keeping the current injury or preferring the recurring one
/// Original: `Injury::choose_injury_type` (0x62d140, injury.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn choose_injury_type(injuries: usize, category: i8, severity: i8, player: usize) -> u8 {
    let mut best: i8 = 0x64;
    let mut chosen: u8 = 0xff;
    let mut recorrente: u8 = 0xff;
    let a = exe::injury_get_player_injury(injuries, player);
    if a != 0 {
        let t = *(a as *const u8);
        if !matches!(t, 0 | 1 | 2 | 3 | 4 | 0x4c | 0x4d | 0x4e | 0x4f | 0x50 | 0x51) {
            return t;
        }
    }
    let kind = |k: i8, o: usize| *((0x9e7ad8 + o) as *const u8).offset(k as isize * 13);
    if player != 0 {
        let id = *(player as *const u32);
        let r = *((*(injuries as *const u32)).wrapping_add(id.wrapping_mul(31)).wrapping_add(0x12) as usize as *const u8);
        if r != 0xff && kind(r as i8, 1) as i8 == category {
            recorrente = r;
        }
    }
    let c = category as isize * 3;
    let mut bl = *((0x9e7f05 + c) as *const i8);
    let last = (0x9e7f06 + c) as *const i8;
    if bl > *last {
        return chosen;
    }
    loop {
        let g = kind(bl, 0xc) as i8;
        let serve = (severity == -1 || g == severity || g == -1) && severity != 3;
        if serve {
            let r = if bl as u8 == recorrente {
                (exe::utils_random(3) as u8).wrapping_sub(1) as i8
            } else {
                exe::utils_random(kind(bl, 2) as i8 as i32) as i8
            };
            if r < best {
                best = r;
                chosen = bl as u8;
            }
        }
        bl = bl.wrapping_add(1);
        if bl > *last {
            return chosen;
        }
    }
}

/// Compares the key date with that of a 0x16-byte return to training queue entry, for bsearch.
///
/// `injury_compare_entry_dates(key, item)` (cdecl), the bsearch (`exe::crt_bsearch`) order of the return to training queue
/// (0x16-byte entries) in Injury::post_due_recovery_news (`post_due_recovery_news`, every day): the date at +8 of the key before the
/// item's (`exe::date_operator_3c`), −1; after (`exe::date_operator_3e`), 1; equal, 0.
/// Original: `injury_compare_entry_dates` (0x632040, injury.cpp, cdecl).
pub(crate) unsafe extern "C" fn injury_compare_entry_dates(key: usize, item: usize) -> i32 {
    if exe::date_operator_3c(key + 8, read_usize(item + 8) as u32, read_usize(item + recovery_news_entry::FULL_RETURN_DATE_LEAP_YEAR) as u32) != 0 {
        return -1;
    }
    if exe::date_operator_3e(key + 8, read_usize(item + 8) as u32, read_usize(item + recovery_news_entry::FULL_RETURN_DATE_LEAP_YEAR) as u32) != 0 {
        return 1;
    }
    covered!("cps_9 same date");
    0 // cps9: the return of today found
}

/// Returns the player's recurring injury type, or 0xff when he has none or is not a player.
///
/// `Injury::get_recurring_injury_type(person)`, from the news (0x77bc80), the physio's assessment (0x7a2650) and the
/// screens: the type of the recurring injury (+0x12 of the person's 31-byte fitness record, at [this]); null person, id
/// from `G_STAFF_COUNT` on, or no player sheet (`.player()`): 0xff. The callers only read al.
/// Original: `Injury::get_recurring_injury_type` (0x62ed30, injury.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn get_recurring_injury_type(this: usize, person: usize) -> u8 {
    let person = Staff(person);
    if person.is_null() || read_usize(person.addr()) as i32 >= read_usize(G_STAFF_COUNT) as i32 || person.player().is_null() {
        return 0xff;
    }
    *((read_usize(this) + 31 * read_usize(person.addr())) as *const u8).add(0x12)
}

/// Writes the localised name of an injury type into a buffer, with or without an indefinite article.
///
/// `injury_get_type_name(kind, buffer, size, with_article)`: a buffer under 30 bytes shows the game's error box (line
/// 0xe8d). With the article (`with_article` 1) and a language other than 3 (`exe::langlib_get_language`), the name from
/// the table with the article; with `with_article` 0, or in language 3, the name from the table without it; any other
/// `with_article` outside language 3 writes nothing and gives the language. The name is translated
/// (`FN_LANGLIB_SPRINTF`), whose result is returned. A type outside 0..0x51 shows the box (line 0xf49 with the article,
/// 0xeec without).
/// Original: `injury_get_type_name` (0x62ef30, injury.cpp, thiscall, ret 0x10; `this` is not used).
pub(crate) unsafe extern "thiscall" fn injury_get_type_name(_this: usize, kind: u32, buffer: usize, size: i32, with_article: u32) -> i32 {
    let translate: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_LANGLIB_SPRINTF);
    if size < 0x1e {
        show_error_at(0x9e7f28, 0xe8d);
        return 0;
    }
    let k = kind as u8 as i8 as i32 as u32;
    let article = with_article as u8;
    if article != 0 {
        let language = exe::langlib_get_language();
        if language != 3 {
            if article != 1 {
                return language;
            }
            if k > 0x51 {
                show_error_at(0x9e7f28, 0xf49);
                return 0;
            }
            return translate(buffer, INJURY_TYPE_NAMES_WITH_ARTICLE[k as usize]);
        }
    }
    if k > 0x51 {
        show_error_at(0x9e7f28, 0xeec);
        return 0;
    }
    translate(buffer, INJURY_TYPE_NAMES[k as usize]) // sma9: the name without the article
}

/// Writes the text of the return to light training or full training news, with wording for illnesses, injuries,
/// treatments and holidays.
///
/// `injury_write_recovery_news_text(news, body, out)`, the text of news 2001 (`post_recovery_news`): slots 0 (the
/// stage: 0 light training, otherwise full training), 1 (the injury type), 2 (the person's id), 3..5 (the name ids), 6
/// and 7 (the birth date, `exe::new_date`), 8 (the days out), 9 (the outcome) and 10. The name
/// (`exe::database_format_name_from_ids`, 0x99 bytes, style 5 in the headline, 1 in the body). Light training: headline
/// 0x9e9bb8. Body by the type's category (the 13-byte type table at 0x9e7ad9): category 12 (treatments and holidays)
/// by the type ('Q' 0x9e9b50, 'P' 0x9e9a54, 'M' 0x9e99dc, 'N' 0x9e9954, 'O' 0x9e989c, others 0x9e9838 through the C
/// runtime's `sprintf`, untranslated); category 0 (illnesses) by the type (0 0x9e97e4, 1 0x9e9788, 2 0x9e9728, others
/// 0x9e96c0); others 0x9e9648 with the injury's name and gender: the category's name (`injury_get_category_name`) or,
/// for category 6, the type's (`injury_get_type_name` without the article and `injury_type_name_gender`); then
/// the expected time (`format_duration_text` of the days, approximate) appended in 0x9e95f0 (`exe::text_append_string`).
/// Full training: headline 0x9e95a4 for 'Q' with slot 10 = 3, otherwise 0x9e9568. Body (the name also in style 5):
/// category 12 by the type: 'Q' by slot 10 (2 0x9e94b4, 3 0x9e9460, others 0x9e9b50); 'M' by slot 10 (−1 0x9e9344, 1
/// 0x9e921c) or by the outcome (0 0x9e9150, others 0x9e9094); 'P' 0x9e8f9c; 'N' by the outcome (0 0x9e8f1c, others
/// 0x9e8e1c with both names); 'O' with outcome 2 by slot 10 (1 0x9e8d4c, others 0x9e8ce4), others 0x9e8c1c; other types
/// 0x9e8b98; category 0 by the type (0 0x9e8b48, 1 0x9e8af0, 2 0x9e8a94, others 0x9e8a30); others 0x9e89bc with the
/// injury's name and gender as above. Then the text (`exe::text_set_string`) and the person's link (0x7d7) when the
/// ids and the birth date still match (`exe::database_staff_matches_names`).
/// Original: `injury_write_recovery_news_text` (0x631580, injury.cpp, thiscall, ret 0xc; `this` only passed on).
pub(crate) unsafe extern "thiscall" fn injury_write_recovery_news_text(this: usize, news: usize, body: u32, out: usize) {
    let format: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_LANGLIB_SPRINTF);
    let crt_format: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_CRT_SPRINTF);
    let buf = 0xde1f64usize;
    let full = exe::newsitem_get_slot(news, 0) as u8 != 0;
    let kind = exe::newsitem_get_slot(news, 1) as u8;
    let id = exe::newsitem_get_slot(news, 2);
    let ids = [exe::newsitem_get_slot(news, 3), exe::newsitem_get_slot(news, 4), exe::newsitem_get_slot(news, 5)];
    let mut birth = [0u8; 8];
    let year = exe::newsitem_get_slot(news, 7);
    let day = exe::newsitem_get_slot(news, 6);
    exe::new_date(birth.as_mut_ptr() as usize, day, year);
    let days = exe::newsitem_get_slot(news, 8);
    let outcome = exe::newsitem_get_slot(news, 9) as i32;
    let extra = exe::newsitem_get_slot(news, 10) as i32;
    let mut name = [0u8; 0x99];
    let nm = name.as_ptr() as usize;
    let mut injury = [0u8; 0x34];
    let inj = injury.as_mut_ptr() as usize;
    let category = read_u8(0x9e7ad9 + (kind as i8 as isize * 13) as usize);
    // the injury's name and its gender: the category's, or the type's for category 6
    let injury_name = || -> i32 {
        let g = if category != 6 {
            injury_get_category_name(category as u32, inj, 0x32) as u8
        } else {
            injury_get_type_name(this, kind as u32, inj, 0x32, 0);
            injury_type_name_gender(this, kind)
        };
        g as i8 as i32
    };
    if body == 0 {
        exe::database_format_name_from_ids(ids[0], ids[1], ids[2], name.as_mut_ptr(), 0x99, 5, id);
        let headline = if !full { 0x9e9bb8 } else if kind == 0x51 && extra == 3 { 0x9e95a4 } else { 0x9e9568 };
        format(buf, headline, nm);
        exe::text_set_string(out, buf as *const u8);
    } else if !full {
        covered!("sma_9 light training body");
        exe::database_format_name_from_ids(ids[0], ids[1], ids[2], name.as_mut_ptr(), 0x99, 1, id);
        if category == 0xc {
            match kind {
                0x51 => format(buf, 0x9e9b50, nm),
                0x50 => format(buf, 0x9e9a54, nm),
                0x4d => format(buf, 0x9e99dc, nm),
                0x4e => format(buf, 0x9e9954, nm),
                0x4f => format(buf, 0x9e989c, nm),
                _ => crt_format(buf, 0x9e9838, nm),
            };
        } else if category == 0 {
            format(buf, match kind { 0 => 0x9e97e4, 1 => 0x9e9788, 2 => 0x9e9728, _ => 0x9e96c0 }, nm);
        } else {
            let g = injury_name();
            format(buf, 0x9e9648, g, g, nm, inj);
        }
        exe::text_set_string(out, buf as *const u8);
        let mut team = [0u8; 0x34];
        format_duration_text(days as u16 as i16 as i32, team.as_mut_ptr() as usize, 0x32, 1); // sma9: the approximate time
        format(buf, 0x9e95f0, team.as_ptr() as usize);
        exe::text_append_string(out, buf);
    } else {
        covered!("sma_9 full training body");
        exe::database_format_name_from_ids(ids[0], ids[1], ids[2], name.as_mut_ptr(), 0x99, 1, id);
        let mut formal = [0u8; 0x99];
        exe::database_format_name_from_ids(ids[0], ids[1], ids[2], formal.as_mut_ptr(), 0x99, 5, id);
        if category == 0xc {
            let text = match kind {
                0x51 => match extra { 2 => 0x9e94b4, 3 => 0x9e9460, _ => 0x9e9b50 },
                0x4d => match extra { -1 => 0x9e9344, 1 => 0x9e921c, _ => if outcome == 0 { 0x9e9150 } else { 0x9e9094 } },
                0x50 => 0x9e8f9c,
                0x4e => if outcome == 0 { 0x9e8f1c } else { 0 },
                0x4f => if outcome == 2 { if extra == 1 { 0x9e8d4c } else { 0x9e8ce4 } } else { 0x9e8c1c },
                _ => 0x9e8b98,
            };
            if text != 0 {
                format(buf, text, nm);
            } else {
                format(buf, 0x9e8e1c, nm, formal.as_ptr() as usize);
            }
        } else if category == 0 {
            format(buf, match kind { 0 => 0x9e8b48, 1 => 0x9e8af0, 2 => 0x9e8a94, _ => 0x9e8a30 }, nm);
        } else {
            let g = injury_name();
            format(buf, 0x9e89bc, g, g, nm, inj);
        }
        exe::text_set_string(out, buf as *const u8);
    }
    let person = read_usize(G_STAFF_TABLE).wrapping_add((id as usize).wrapping_mul(staff::SIZE));
    if exe::database_staff_matches_names(person, ids[0], ids[1], ids[2], birth.as_ptr() as usize) != 0 {
        exe::text_add_link(out, name.as_ptr(), 0x7d7, person);
    }
}

/// Comparer for `injury_get_type_name`: the buffer and the result side by side (a short buffer: only the original).
pub(crate) unsafe extern "thiscall" fn compare_injury_get_type_name(this: usize, kind: u32, buffer: usize, size: i32, with_article: u32) -> i32 {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, u32, usize, i32, u32) -> i32>(IDX_INJURY_GET_TYPE_NAME);
    if size < 0x1e || buffer == 0 {
        return o(this, kind, buffer, size, with_article);
    }
    let (r, n, same, _, _) = crate::comparison::side_by_side(&[(buffer, (size as usize).min(0x100))], || o(this, kind, buffer, size, with_article), || injury_get_type_name(this, kind, buffer, size, with_article));
    SCOREBOARD.record(same && r == n, || format!("injury_get_type_name({}, article {}) original={} rust={}", kind as u8 as i8, with_article as u8, r, n));
    r
}

/// Comparer for `injury_write_recovery_news_text` (`compare_text_writer`).
pub(crate) unsafe extern "thiscall" fn compare_injury_write_recovery_news_text(this: usize, news: usize, body: u32, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_INJURY_WRITE_RECOVERY_NEWS_TEXT);
    compare_text_writer(out, || o(this, news, body, out), |t| injury_write_recovery_news_text(this, news, body, t),
        || format!("injury_write_recovery_news_text(body {})", body));
}

/// The grammatical gender class of an injury type's name (`injury_get_type_name_gender`, 0x6306e0, original; thiscall,
/// ret 4, `this` not used: its prologue starts with a relative call, which the detours do not copy).
pub(crate) unsafe fn injury_type_name_gender(this: usize, kind: u8) -> u8 {
    exe::injury_get_type_name_gender(this, kind as u32)
}

/// The injury type names with the indefinite article ("a cold", "flu", "a twisted ankle"...), one per type 0..0x51.
pub(crate) const INJURY_TYPE_NAMES_WITH_ARTICLE: [usize; 0x52] = [
    0x9e88fc, 0x9e88f8, 0x9e88f0, 0x9e88e0, 0x9e88c4, 0x9e88b4, 0x9e88a0, 0x9e8890, 0x9e8880,
    0x9e8870, 0x9e8860, 0x9e8844, 0x9e8828, 0x9e8810, 0x9e8800, 0x9e87f0, 0x9e87e0, 0x9e87d0,
    0x9e87bc, 0x9e87ac, 0x9e879c, 0x9e878c, 0x9e877c, 0x9e8764, 0x9e8750, 0x9e8738, 0x9e8724,
    0x9e8708, 0x9e86f4, 0x9e86e4, 0x9e86d4, 0x9e86c0, 0x9e86b4, 0x9e87ac, 0x9e878c, 0x9e86a4,
    0x9e8690, 0x9e8680, 0x9e8670, 0x9e8660, 0x9e8650, 0x9e8640, 0x9e8630, 0x9e8624, 0x9e8614,
    0x9e8604, 0x9e85f0, 0x9e85e4, 0x9e85d4, 0x9e85c4, 0x9e85b0, 0x9e859c, 0x9e858c, 0x9e8578,
    0x9e8568, 0x9e8558, 0x9e8548, 0x9e8538, 0x9e8524, 0x9e850c, 0x9e84f8, 0x9e84e8, 0x9e84d8,
    0x9e84c4, 0x9e84b4, 0x9e84a4, 0x9e8494, 0x9e8484, 0x9e8478, 0x9e8468, 0x9e8458, 0x9e8444,
    0x9e842c, 0x9e8418, 0x9e8408, 0x9e83f4, 0x9e83e8, 0x9e83d8, 0x9e83c8, 0x9e83c0, 0x9e83b0,
    0x9e83a8,
];

/// The injury type names without the article ("cold", "flu", "twisted ankle"...), one per type 0..0x51.
pub(crate) const INJURY_TYPE_NAMES: [usize; 0x52] = [
    0x9e83a0, 0x9e88f8, 0x9e88f0, 0x9e88e0, 0x9e8388, 0x9e8378, 0x9e8368, 0x9e8358, 0x9e834c,
    0x9e833c, 0x9e8330, 0x9e8844, 0x9e8318, 0x9e8810, 0x9e8308, 0x9e82fc, 0x9e82ec, 0x9e82e0,
    0x9e82cc, 0x9e82c0, 0x9e879c, 0x9e82b4, 0x9e82a4, 0x9e8764, 0x9e8290, 0x9e8738, 0x9e8724,
    0x9e8708, 0x9e827c, 0x9e826c, 0x9e825c, 0x9e824c, 0x9e8240, 0x9e82c0, 0x9e82b4, 0x9e8230,
    0x9e821c, 0x9e8210, 0x9e8200, 0x9e81f4, 0x9e81e4, 0x9e81d8, 0x9e8630, 0x9e8624, 0x9e81c8,
    0x9e81b8, 0x9e81a8, 0x9e819c, 0x9e818c, 0x9e8180, 0x9e8170, 0x9e8160, 0x9e8150, 0x9e8140,
    0x9e8134, 0x9e8124, 0x9e8114, 0x9e8108, 0x9e80f4, 0x9e80e0, 0x9e80d0, 0x9e80c0, 0x9e80b0,
    0x9e809c, 0x9e808c, 0x9e807c, 0x9e8070, 0x9e8064, 0x9e8478, 0x9e8058, 0x9e8048, 0x9e8038,
    0x9e8024, 0x9e8010, 0x9e8004, 0x9e7ff4, 0x9e83e8, 0x9e83d8, 0x9e83c8, 0x9e83c0, 0x9e83b0,
    0x9e83a8,
];

/// Returns the address of a person's current injury entry, or 0 when he has none.
///
/// `Injury::get_player_injury(person)`: a null person shows the "Error" box (injury.cpp line 0xe3a) and returns 0; a
/// person id at or above `G_STAFF_COUNT` returns 0. Otherwise it runs the day's fitness update
/// (`exe::injury_update_player_fitness`, once a day) and returns the 0x30-byte entry of `injury_fields::INJURY_ENTRIES`
/// indexed by the 31-byte physical record's `physical_record::CURRENT_INJURY`, or 0 when that index is -1.
/// Original: `Injury::get_player_injury` (0x62ed70, injury.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn get_player_injury(this: usize, person: usize) -> usize {
    if person == 0 {
        show_error_at(0x9e7f28, 0xe3a); // "...\injury.cpp"
        return 0;
    }
    if read_i32(person) >= read_i32(G_STAFF_COUNT) {
        return 0;
    }
    exe::injury_update_player_fitness(this, person);
    let id = read_i32(person) as usize;
    let record = read_usize(this + injury_fields::PHYSICAL_RECORDS).wrapping_add(id.wrapping_mul(31));
    let k = read_i32(record + physical_record::CURRENT_INJURY);
    if k == -1 {
        return 0;
    }
    covered!("sx12_1 current injury");
    read_usize(this + injury_fields::INJURY_ENTRIES).wrapping_add((k as usize).wrapping_mul(0x30)) // sx12_1: the injury entry
}

/// Comparer for `get_player_injury`: the returned entry, side by side. The original runs first and does the day's
/// fitness update (with its draws), so the copy finds the day already done. A null person (the "Error" box): only the
/// original runs.
pub(crate) unsafe extern "thiscall" fn compare_get_player_injury(this: usize, person: usize) -> usize {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize) -> usize>(IDX_GET_PLAYER_INJURY);
    if person == 0 {
        return o(this, person);
    }
    let r = o(this, person);
    let n = get_player_injury(this, person);
    SCOREBOARD.record(r == n, || format!("get_player_injury(person {:#x}) original {:#x} rust {:#x}", person, r, n));
    r
}

/// Writes the injury state into the `injury.dat` item of a saved game.
///
/// `Injury::save(save)`: no container: the "Error" box (injury.cpp line 0x227). Opens `injury.dat` for writing
/// (`exe::zopen`; failing: the box, line 0x22f). Then, each write checked against its count, in order: the 31-byte
/// physical records (`injury_fields::PHYSICAL_RECORDS`, `G_STAFF_COUNT` of them; line 0x236), the injury slot count
/// (`injury_fields::INJURY_ENTRY_COUNT`; 0x23e) and the 0x30-byte injuries (`injury_fields::INJURY_ENTRIES`; 0x246),
/// the recovery news count (`injury_fields::RECOVERY_NEWS_COUNT`; 0x24e) and, when not zero, its 22-byte entries
/// (`injury_fields::RECOVERY_NEWS_QUEUE`; 0x259), the outbreak count (`injury_fields::OUTBREAK_COUNT`; 0x262) and,
/// when not zero, the 17-byte outbreaks (`injury_fields::OUTBREAKS`; 0x26e), the word count of the match knock list
/// (`injury_fields::MATCH_HIT_LIST`, an LLIST; 0 without a list; 0x27d) and, when not zero, each of its 6-byte
/// items from the first (`exe::llist_get_next`; 0x28f). A failed write shows the box with its line and closes the item
/// (`exe::zclose`); otherwise the item is closed at the end. Defect of the original: a failed write of a knock item
/// (line 0x28f) leaves the item open.
/// Original: `Injury::save` (0x62b2d0, injury.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn injury_save(this: usize, save: usize) {
    const FILE: usize = 0x9e7f28; // "...\injury.cpp"
    if save == 0 {
        show_error_at(FILE, 0x227);
        return;
    }
    let mut z = exe::zopen(save, 0x9e7f68usize, 1, 0x16, 4); // "injury.dat"
    if z == 0 {
        show_error_at(FILE, 0x22f);
        return;
    }
    covered!("sx12_5 injury save");
    let failed = |z: &mut usize, row: u32| {
        show_error_at(FILE, row);
        exe::zclose(z);
    };
    let staff = read_u32(G_STAFF_COUNT);
    if exe::zwrite(read_usize(this + injury_fields::PHYSICAL_RECORDS), 0x1f, staff, z) != read_u32(G_STAFF_COUNT) { // sx12_5: the physical records
        return failed(&mut z, 0x236);
    }
    if exe::zwrite(this + injury_fields::INJURY_ENTRY_COUNT, 4, 1, z) != 1 {
        return failed(&mut z, 0x23e);
    }
    let slots = read_u32(this + injury_fields::INJURY_ENTRY_COUNT);
    if exe::zwrite(read_usize(this + injury_fields::INJURY_ENTRIES), 0x30, slots, z) != read_u32(this + injury_fields::INJURY_ENTRY_COUNT) {
        return failed(&mut z, 0x246);
    }
    if exe::zwrite(this + injury_fields::RECOVERY_NEWS_COUNT, 4, 1, z) != 1 {
        return failed(&mut z, 0x24e);
    }
    let news = read_u32(this + injury_fields::RECOVERY_NEWS_COUNT);
    if news != 0 && exe::zwrite(read_usize(this + injury_fields::RECOVERY_NEWS_QUEUE), 0x16, news, z) != read_u32(this + injury_fields::RECOVERY_NEWS_COUNT) {
        return failed(&mut z, 0x259);
    }
    if exe::zwrite(this + injury_fields::OUTBREAK_COUNT, 4, 1, z) != 1 {
        return failed(&mut z, 0x262);
    }
    let outbreaks = read_u32(this + injury_fields::OUTBREAK_COUNT);
    if outbreaks != 0 && exe::zwrite(read_usize(this + injury_fields::OUTBREAKS), 0x11, outbreaks, z) != read_u32(this + injury_fields::OUTBREAK_COUNT) {
        return failed(&mut z, 0x26e); // sx12_5: the outbreaks
    }
    let list = read_usize(this + injury_fields::MATCH_HIT_LIST);
    let count: u16 = if list != 0 { read_u16(list + llist::COUNT) } else { 0 };
    if exe::zwrite(&count as *const u16 as usize, 2, 1, z) != 1 {
        return failed(&mut z, 0x27d);
    }
    if count != 0 {
        awol_llist_rewind(read_usize(this + injury_fields::MATCH_HIT_LIST));
        let mut item = exe::llist_get_next(read_usize(this + injury_fields::MATCH_HIT_LIST));
        while item != 0 {
            if exe::zwrite(item, 6, 1, z) != 1 {
                show_error_at(FILE, 0x28f); // the original leaves the item open here
                return;
            }
            item = exe::llist_get_next(read_usize(this + injury_fields::MATCH_HIT_LIST));
        }
    }
    exe::zclose(&mut z);
}

/// Comparer for `injury_save`: writes into the save container (cannot run twice); only the original runs, and the
/// copy is proven by the save proof (the `.qst` written with and without the batch, item by item).
pub(crate) unsafe extern "thiscall" fn compare_injury_save(this: usize, save: usize) {
    original_fn::<unsafe extern "thiscall" fn(usize, usize)>(IDX_INJURY_SAVE)(this, save)
}

/// Reads the injury state from the `injury.dat` item of a saved game; returns 1, or 0 after an error.
///
/// `Injury::load(save)`: no container: the "Error" box (injury.cpp line 0x15f) and 0; `injury.dat` not opened
/// (`exe::zopen`): line 0x167 and 0. Then, in order, each failing with the box, the item closed and 0: the physical
/// records (`injury_fields::PHYSICAL_RECORDS`, `malloc` of `G_STAFF_COUNT` x 31 bytes, line 0x16f; read, 0x177), the
/// injury slot count (`injury_fields::INJURY_ENTRY_COUNT`, 0x17f) and the 0x30-byte injuries
/// (`injury_fields::INJURY_ENTRIES`, `malloc`, 0x188). Saves older than data version 0x3e024 stored 0x2c bytes per
/// injury (each read alone, 0x196): the days left (`injury_entry::DAYS_LEFT`) and the training days left
/// (`injury_entry::TRAINING_DAYS_LEFT`) become the days from today (`G_CURRENT_DATE`, `Date::days_since`) to the
/// injury date plus `DAYS_OUT` and plus `TRAINING_RETURN_DAYS` (`Date::add_days`); newer ones store all 0x30 (0x1a5).
/// The recovery news count (+0x14, 0x1ae) and, when not zero, `injury_fields::RECOVERY_NEWS_COUNT` = it and the
/// 22-byte entries (`injury_fields::RECOVERY_NEWS_QUEUE`, `malloc`, 0x1bd; read, 0x1c5); the outbreak count
/// (`injury_fields::OUTBREAK_CAPACITY`, 0x1ce) and, when not zero, `injury_fields::OUTBREAK_COUNT` = it and the 17-byte
/// outbreaks (`injury_fields::OUTBREAKS`, `malloc`, 0x1de; read, 0x1e7); the word count of the match knock list (0x1f0)
/// and, when not zero, a new list (`injury_fields::MATCH_HIT_LIST`: the old one destroyed, `operator new` of 14 bytes,
/// `LLIST::LLIST`) and its 6-byte items (each read, 0x207, and added at the tail). The item closed, 1.
/// Original: `Injury::load` (0x62ab00, injury.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn injury_load(this: usize, save: usize) -> u32 {
    use injury_fields as f;
    const FILE: usize = 0x9e7f28; // "...\injury.cpp"
    if save == 0 {
        show_error_at(FILE, 0x15f);
        return 0;
    }
    let mut z = exe::zopen(save, 0x9e7f68usize, 0, 0x16, 4); // "injury.dat"
    if z == 0 {
        show_error_at(FILE, 0x167);
        return 0;
    }
    let failed = |z: &mut usize, row: u32| {
        show_error_at(FILE, row);
        exe::zclose(z);
        0
    };
    let records = exe::crt_malloc(read_u32(G_STAFF_COUNT).wrapping_mul(31));
    write_usize(this + f::PHYSICAL_RECORDS, records);
    if records == 0 {
        return failed(&mut z, 0x16f);
    }
    if exe::zread(records, 0x1f, read_u32(G_STAFF_COUNT), z) != read_u32(G_STAFF_COUNT) {
        return failed(&mut z, 0x177);
    }
    if exe::zread(this + f::INJURY_ENTRY_COUNT, 4, 1, z) != 1 {
        return failed(&mut z, 0x17f);
    }
    let entries = exe::crt_malloc(read_u32(this + f::INJURY_ENTRY_COUNT).wrapping_mul(0x30));
    write_usize(this + f::INJURY_ENTRIES, entries);
    if entries == 0 {
        return failed(&mut z, 0x188);
    }
    if saved_data_version() < 0x3e024 {
        covered!("sx12b_4 injuries of an old save");
        for k in 0..read_i32(this + f::INJURY_ENTRY_COUNT).max(0) as usize {
            let e = read_usize(this + f::INJURY_ENTRIES) + k * 0x30;
            if exe::zread(e, 0x2c, 1, z) != 1 {
                return failed(&mut z, 0x196);
            }
            for (days, left) in [(injury_entry::DAYS_OUT, injury_entry::DAYS_LEFT), (injury_entry::TRAINING_RETURN_DAYS, injury_entry::TRAINING_DAYS_LEFT)] {
                let mut end = [0u8; 8];
                let d = exe::date_add_days(e + injury_entry::DATE, end.as_mut_ptr() as usize, read_u16(e + days) as u32);
                let n = exe::date_days_since(d, read_u32(G_CURRENT_DATE), read_u32(G_CURRENT_DATE + 4));
                write_u16(read_usize(this + f::INJURY_ENTRIES) + k * 0x30 + left, n as u16);
            }
        }
    } else if exe::zread(entries, 0x30, read_u32(this + f::INJURY_ENTRY_COUNT), z) != read_u32(this + f::INJURY_ENTRY_COUNT) {
        return failed(&mut z, 0x1a5);
    }
    if exe::zread(this + injury_fields::RECOVERY_NEWS_CAPACITY, 4, 1, z) != 1 {
        return failed(&mut z, 0x1ae); // 0x14: the recovery news capacity [inference]
    }
    let news = read_u32(this + injury_fields::RECOVERY_NEWS_CAPACITY);
    if news != 0 {
        write_u32(this + f::RECOVERY_NEWS_COUNT, news); // sx12b_4: the recovery news count
        let queue = exe::crt_malloc(news.wrapping_mul(0x16));
        write_usize(this + f::RECOVERY_NEWS_QUEUE, queue);
        if queue == 0 {
            return failed(&mut z, 0x1bd);
        }
        if exe::zread(queue, 0x16, read_u32(this + injury_fields::RECOVERY_NEWS_CAPACITY), z) != read_u32(this + injury_fields::RECOVERY_NEWS_CAPACITY) {
            return failed(&mut z, 0x1c5);
        }
    }
    if exe::zread(this + f::OUTBREAK_CAPACITY, 4, 1, z) != 1 {
        return failed(&mut z, 0x1ce);
    }
    let outbreaks = read_u32(this + f::OUTBREAK_CAPACITY);
    if outbreaks != 0 {
        write_u32(this + f::OUTBREAK_COUNT, outbreaks);
        let array = exe::crt_malloc(outbreaks.wrapping_mul(0x11));
        write_usize(this + f::OUTBREAKS, array);
        if array == 0 {
            return failed(&mut z, 0x1de);
        }
        if exe::zread(array, 0x11, read_u32(this + f::OUTBREAK_CAPACITY), z) != read_u32(this + f::OUTBREAK_CAPACITY) {
            return failed(&mut z, 0x1e7);
        }
    }
    let mut knocks = 0i16;
    if exe::zread(&mut knocks as *mut i16 as usize, 2, 1, z) != 1 {
        return failed(&mut z, 0x1f0);
    }
    if knocks != 0 {
        let old = read_usize(this + f::MATCH_HIT_LIST);
        if old != 0 {
            exe::drop_llist(old);
            exe::crt_operator_delete(old);
        }
        let list = exe::crt_operator_new(0xe);
        write_usize(this + f::MATCH_HIT_LIST, if list != 0 { exe::new_llist(list) } else { 0 });
        let mut k = 0i16;
        while k < knocks {
            let mut item = [0u8; 6];
            if exe::zread(item.as_mut_ptr() as usize, 6, 1, z) != 1 {
                return failed(&mut z, 0x207);
            }
            exe::llist_add_tail(read_usize(this + f::MATCH_HIT_LIST), item.as_ptr() as usize, 6);
            k += 1;
        }
    }
    covered!("sx12b_4 injuries loaded");
    exe::zclose(&mut z);
    1
}

/// Comparer for `injury_load`: it allocates and reads the save item: it cannot run twice. Only the original runs; the
/// copy is proven by loading the holiday save (levas/N/CARGA).
pub(crate) unsafe extern "thiscall" fn compare_injury_load(this: usize, save: usize) -> u32 {
    original_fn::<unsafe extern "thiscall" fn(usize, usize) -> u32>(IDX_INJURY_LOAD)(this, save)
}

/// Builds the injury object, for a new game (`stream` 0) or from the saved game.
///
/// `Injury::Injury(stream)`: the CD search (`find_game_cd`, the no-CD patch read at 0x62a6cf and 0x62a713). The injury
/// history list (`injury_fields::INJURY_HISTORY`, "CM3_TEMP\injury_history.tmp", 0x2c-byte records,
/// `club_history_new_file_list`); none stops the game (injury.cpp line 0xb4). The injury array, its count, the recovery
/// news queue (+0x10, +0x14, `injury_fields::RECOVERY_NEWS_COUNT`), the outbreaks (array, capacity, count) and the match
/// hit list are zeroed (`injury_fields::PHYSICAL_RECORDS` is left as it was). With a `stream`, the state is read from
/// the saved game (`Injury::load`); otherwise, or when that fails, the records of a new game (`init_records`). Returns
/// this.
/// Original: `Injury::Injury` (0x62a680, injury.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn construct_injury(this: usize, stream: usize) -> usize {
    find_game_cd(0x62a6cf, 0x62a713);
    let history = club_history_new_file_list(0x9e7f54, 0x2c); // "injury_history.tmp"
    write_usize(this + injury_fields::INJURY_HISTORY, history);
    if history == 0 {
        fatal_error_at(0x9e7f28, 0xb4); // "...\injury.cpp"
    }
    use injury_fields as f;
    for field in [f::INJURY_ENTRIES, f::INJURY_ENTRY_COUNT, f::RECOVERY_NEWS_QUEUE, 0x14, f::RECOVERY_NEWS_COUNT, f::OUTBREAKS,
                  f::OUTBREAK_CAPACITY, f::OUTBREAK_COUNT, f::MATCH_HIT_LIST] {
        write_u32(this + field, 0); // 0x14: the recovery news capacity [inference]
    }
    if stream != 0 {
        let load: unsafe extern "thiscall" fn(usize, usize) -> u32 = core::mem::transmute(FN_INJURY_LOAD);
        if load(this, stream) != 0 {
            covered!("sx12b_2 injuries from the save");
            return this;
        }
    }
    covered!("sx12b_2 new injury records");
    init_records(this);
    this
}

/// Comparer for `construct_injury`: it searches the CD, opens the history file list and builds (or loads) the records:
/// it cannot run twice. Only the original runs; the copy is proven by the new career (Rust mode).
pub(crate) unsafe extern "thiscall" fn compare_construct_injury(this: usize, stream: usize) -> usize {
    original_fn::<unsafe extern "thiscall" fn(usize, usize) -> usize>(IDX_CONSTRUCT_INJURY)(this, stream)
}

pub(crate) const FN_INJURY_LOAD: usize = 0x62ab00;

/// Frees the injury object's state (the object itself is deleted by the caller).
///
/// `Injury::~Injury()`: frees (`free`) the physical records and the injuries when present, destroys the history file
/// list (`FILE_LLIST::~FILE_LLIST`, `operator delete`), frees the recovery news queue, destroys the match knock list
/// (`LLIST::~LLIST`, `operator delete`) and frees the outbreaks; nothing is zeroed.
/// Original: `Injury::~Injury` (0x62a8a0, injury.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn injury_destructor(this: usize) {
    use injury_fields as f;
    let free_field = |field: usize| {
        let p = read_usize(this + field);
        if p != 0 {
            exe::crt_free(p);
        }
    };
    let delete_field = |field: usize, destructor: usize| {
        let p = read_usize(this + field);
        if p != 0 {
            let destroy: unsafe extern "thiscall" fn(usize) = core::mem::transmute(destructor);
            destroy(p);
            exe::crt_operator_delete(p);
        }
    };
    free_field(f::PHYSICAL_RECORDS);
    free_field(f::INJURY_ENTRIES);
    delete_field(f::INJURY_HISTORY, 0x58e330); // FILE_LLIST::~FILE_LLIST
    free_field(f::RECOVERY_NEWS_QUEUE);
    delete_field(f::MATCH_HIT_LIST, FN_LLIST_DESTRUCTOR_LLIST);
    free_field(f::OUTBREAKS);
}

/// Comparer for `injury_destructor`: it frees the lists and arrays: only the original runs.
pub(crate) unsafe extern "thiscall" fn compare_injury_destructor(this: usize) {
    original_fn::<unsafe extern "thiscall" fn(usize)>(IDX_INJURY_DESTRUCTOR)(this)
}

/// Returns the list of a person's past injuries from the injury history file (`FILE_LLIST::get_nodes` of the history
/// list with the first node and count kept in his physical record, +0x14 and +0x18), or 0 when there is no history
/// list. A null person: the "Error" box (injury.cpp line 0xd88) and 0.
/// Original: `Injury::get_player_injury_history` (0x62ec20, injury.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn get_player_injury_history(this: usize, person: usize) -> usize {
    if person == 0 {
        show_error_at(0x9e7f28, 0xd88); // "...\injury.cpp"
        return 0;
    }
    let history = read_usize(this + injury_fields::INJURY_HISTORY);
    if history == 0 {
        return 0;
    }
    let record = read_usize(this + injury_fields::PHYSICAL_RECORDS) + read_u32(person) as usize * 31;
    covered!("sx12b_10 injury history");
    exe::file_llist_get_nodes(history, read_u32(record + physical_record::HISTORY_FIRST), read_u32(record + physical_record::HISTORY_LAST)) // the history's first node and count
}

/// Writes the name of a person's current injury, or "None", into `out`, after his daily fitness update.
///
/// `Injury::describe_player_injury(person, out, size, article)`: a null person: the "Error" box (line 0xe63). A person
/// id beyond the staff table (`G_STAFF_COUNT`, a human manager row): nothing, returning the staff count. Otherwise
/// `Injury::update_player_fitness` and `write_player_injury_name`.
/// Original: `Injury::describe_player_injury` (0x62ee30, injury.cpp, thiscall, ret 0x10).
pub(crate) unsafe extern "thiscall" fn describe_player_injury(this: usize, person: usize, out: usize, size: i32, article: u32) -> i32 {
    if person == 0 {
        show_error_at(0x9e7f28, 0xe63);
        return 0;
    }
    if read_i32(person) >= read_i32(G_STAFF_COUNT) {
        return read_i32(G_STAFF_COUNT); // eax as the comparison left it: the staff count
    }
    update_fitness(this, person);
    write_player_injury_name(this, person, out, size, article)
}

/// Writes the time until a person returns to training (or, with `full`, to full fitness) as text; with no injury the
/// buffer is emptied and 0 returned.
///
/// `Injury::format_days_out(person, out, size, full, style)`: a null person: the "Error" box (line 0x106d) and 0; an id
/// beyond the staff table: 0. Otherwise the daily fitness update (`Injury::update_player_fitness`); no current injury:
/// `out` emptied, 0; otherwise `write_days_out`.
/// Original: `Injury::format_days_out` (0x630af0, injury.cpp, thiscall, ret 0x14).
pub(crate) unsafe extern "thiscall" fn format_days_out(this: usize, person: usize, out: usize, size: u32, full: i8, style: u32) -> u32 {
    if person == 0 {
        show_error_at(0x9e7f28, 0x106d);
        return 0;
    }
    if read_i32(person) >= read_i32(G_STAFF_COUNT) {
        return 0;
    }
    update_fitness(this, person);
    let slot = injury_slot_of(this, person);
    if slot == -1 {
        write_u8(out, 0);
        return 0;
    }
    covered!("sx12b_10 days out");
    write_days_out(this, slot, out, size, full, style)
}

/// Writes into a Text the line saying in which match a player got injured: "Injured in <club>'s <score> win over /
/// defeat against / draw with <club>." (the score with the higher number first; the clubs' gender bytes for the
/// translation), the links to the two clubs, the competition's name in brackets when `comp_is_reserve_or_minor_comp`
/// answers yes for it, and a link from the score to the match when the match statistics keep it
/// (`Match_Stats::fixture_entry_matches`).
///
/// `injury_write_match_injury_text(record, text)`: the match record of an injury (clubs at +0x12 and +0x16, their goals
/// at +0x1a and +0x1b, the competition at +9, the date at +1/+3, the match at +0x1c).
/// Original: `injury_write_match_injury_text` (0x631dc0, injury.cpp, stdcall).
pub(crate) unsafe extern "stdcall" fn injury_write_match_injury_text(record: usize, text: usize) {
    let sprintf: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_LANGLIB_SPRINTF);
    let (a, b) = (club_at(read_i32(record + injury_entry::MATCH_CLUB_ID) as isize), club_at(read_i32(record + injury_entry::MATCH_OPPONENT_ID) as isize));
    let (ga, gb) = (read_i8(record + injury_entry::MATCH_GOALS_FOR) as i32, read_i8(record + injury_entry::MATCH_GOALS_AGAINST) as i32);
    let mut score = [0u8; 0xc];
    let (high, low, line) = if ga > gb {
        (ga, gb, 0x9e9cfc) // "... win over ..."
    } else if ga < gb {
        (gb, ga, 0x9e9c84) // "... defeat against ..."
    } else {
        (ga, gb, 0x9e9c10) // "... draw with ..." sx12b_10: the result word
    };
    sprintf(score.as_mut_ptr() as usize, 0x9e9d6c, high, low); // "<%d - Team Goals 1>-<%d - Team Goals 2>"
    let (gender_a, gender_b) = (read_i8(a.0 + club::SHORT_GENDER_NAME) as i32, read_i8(b.0 + club::SHORT_GENDER_NAME) as i32); // the short names' gender
    let (name_a, name_b) = (a.0 + club::SHORT_NAME, b.0 + club::SHORT_NAME); // the short names
    sprintf(0xde1f64, line, gender_a, gender_a, gender_b, gender_b, name_a, score.as_ptr(), name_b);
    exe::text_set_string(text, 0xde1f64 as *const u8);
    exe::text_add_link(text, name_a as *const u8, 0x7d5, a.0);
    exe::text_add_link(text, name_b as *const u8, 0x7d5, b.0);
    let comp = read_usize(G_CLUB_COMP_TABLE).wrapping_add((read_u32(record + 9) as usize).wrapping_mul(0x6b));
    if exe::comp_is_reserve_or_minor_comp(read_usize(G_RESERVE_COMP), comp) != 0 {
        sprintf(0xde1f64, 0x9e9bf4, comp + competition::SHORT_NAME); // " (<%s - Competition Name>)"
        exe::text_append_string(text, 0xde1f64usize);
    }
    if exe::match_stats_fixture_entry_matches(read_usize(G_MATCH_STATS), read_i32(record + injury_entry::MATCH_STATS_SLOT), read_i32(record + injury_entry::MATCH_CLUB_ID),
        read_i32(record + injury_entry::MATCH_OPPONENT_ID), read_u16(record + 1) as i32, read_u16(record + 3) as i32) != 0 {
        exe::text_add_link(text, score.as_ptr(), 0x7d3, read_u32(record + injury_entry::MATCH_STATS_SLOT) as usize);
    }
    covered!("sx12b_10 match injury line");
}

/// Comparer for `get_player_injury_history`: only the original (the history list it returns is a new allocation).
pub(crate) unsafe extern "thiscall" fn compare_get_player_injury_history(this: usize, person: usize) -> usize {
    original_fn::<unsafe extern "thiscall" fn(usize, usize) -> usize>(IDX_GET_PLAYER_INJURY_HISTORY)(this, person)
}

/// Comparer for `describe_player_injury`: the original runs (with the daily fitness update); then the copy writes the
/// name without the update into a buffer of its own; the texts and the returns are compared. A null person or a human
/// manager row: only the original.
pub(crate) unsafe extern "thiscall" fn compare_describe_player_injury(this: usize, person: usize, out: usize, size: i32, article: u32) -> i32 {
    let r = original_fn::<unsafe extern "thiscall" fn(usize, usize, usize, i32, u32) -> i32>(IDX_DESCRIBE_PLAYER_INJURY)(this, person, out, size, article);
    if person == 0 || out == 0 || read_i32(person) >= read_i32(G_STAFF_COUNT) {
        return r;
    }
    let mut copy = [0u8; 0x200];
    let n = write_player_injury_name(this, person, copy.as_mut_ptr() as usize, size, article);
    let original = core::ffi::CStr::from_ptr(out as *const core::ffi::c_char);
    let rust = core::ffi::CStr::from_ptr(copy.as_ptr() as *const core::ffi::c_char);
    SCOREBOARD.record(r == n && original == rust, || format!("Injury::describe_player_injury (player screens) original {:?} {} rust {:?} {}", original, r, rust, n));
    r
}

/// Comparer for `format_days_out`: as `compare_describe_player_injury` (the copy without the fitness update, into a
/// buffer of its own).
pub(crate) unsafe extern "thiscall" fn compare_format_days_out(this: usize, person: usize, out: usize, size: u32, full: i8, style: u32) -> u32 {
    let r = original_fn::<unsafe extern "thiscall" fn(usize, usize, usize, u32, i8, u32) -> u32>(IDX_FORMAT_DAYS_OUT)(this, person, out, size, full, style);
    if person == 0 || out == 0 || read_i32(person) >= read_i32(G_STAFF_COUNT) {
        return r;
    }
    let mut copy = [0u8; 0x200];
    let slot = injury_slot_of(this, person);
    let n = if slot == -1 { 0 } else { write_days_out(this, slot, copy.as_mut_ptr() as usize, size.min(0x200), full, style) };
    let original = core::ffi::CStr::from_ptr(out as *const core::ffi::c_char);
    let rust = core::ffi::CStr::from_ptr(copy.as_ptr() as *const core::ffi::c_char);
    SCOREBOARD.record(r == n && original == rust, || format!("Injury::format_days_out(full {}) (compare players screen) original {:?} rust {:?}", full, original, rust));
    r
}

/// Comparer for `injury_write_match_injury_text`: the Text side by side (`compare_text_writer`).
pub(crate) unsafe extern "stdcall" fn compare_injury_write_match_injury_text(record: usize, text: usize) {
    let o = original_fn::<unsafe extern "stdcall" fn(usize, usize)>(IDX_INJURY_WRITE_MATCH_INJURY_TEXT);
    compare_text_writer(text, || o(record, text), |t| injury_write_match_injury_text(record, t),
        || "injury_write_match_injury_text (compare players screen)".to_string());
}

/// The physical record of a person (31 bytes, `injury_fields::PHYSICAL_RECORDS` by id) and its current injury slot
/// (+0xe, -1 = none).
pub(crate) unsafe fn injury_slot_of(this: usize, person: usize) -> i32 {
    read_i32(read_usize(this + injury_fields::PHYSICAL_RECORDS) + read_u32(person) as usize * 31 + physical_record::CURRENT_INJURY)
}

/// `Injury::update_player_fitness` (thiscall(this, person), ret 4), called through the exe so that its own detour runs.
pub(crate) unsafe fn update_fitness(this: usize, person: usize) {
    exe::injury_update_player_fitness(this, person);
}

/// Writes the name of a person's current injury into `out` (`injury_get_type_name` of the injury's type, with `size`
/// and `article`), or the translated "None" when he has none; returns what the writer returns. Without the daily
/// fitness update (see `describe_player_injury`).
pub(crate) unsafe fn write_player_injury_name(this: usize, person: usize, out: usize, size: i32, article: u32) -> i32 {
    let slot = injury_slot_of(this, person);
    if slot == -1 {
        let text: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_LANGLIB_SPRINTF);
        return text(out, 0x9e7fd4, 0xad9c64usize); // "None<%s - COMMENT - no injury>"
    }
    let kind = read_u8(read_usize(this + injury_fields::INJURY_ENTRIES) + slot as usize * 0x30); // sx12b_10: the injury type
    let name: unsafe extern "thiscall" fn(usize, u32, usize, i32, u32) -> i32 = core::mem::transmute(FN_INJURY_GET_TYPE_NAME);
    name(this, kind as u32, out, size, article)
}

/// Writes the time left of a person's injury as text: the days until full fitness (`full`, `injury_entry::DAYS_OUT`)
/// or until he trains again (`injury_entry::TRAINING_RETURN_DAYS`), minus the days since the injury, by
/// `format_duration_text`; without a daily fitness update.
pub(crate) unsafe fn write_days_out(this: usize, slot: i32, out: usize, size: u32, full: i8, style: u32) -> u32 {
    let e = read_usize(this + injury_fields::INJURY_ENTRIES) + slot as usize * 0x30;
    let mut gap = [0u8; 8];
    exe::date_get_difference(G_CURRENT_DATE, gap.as_mut_ptr(), read_u32(e + injury_entry::DATE), read_u32(e + injury_entry::DATE_LEAP_YEAR));
    let elapsed = read_u16(gap.as_ptr() as usize + 2) as i32 * 365 + read_i16(gap.as_ptr() as usize) as i32; // years and days
    let total = if full != 0 { read_i16(e + injury_entry::DAYS_OUT) } else { read_i16(e + injury_entry::TRAINING_RETURN_DAYS) } as i32;
    let format: unsafe extern "C" fn(i32, usize, u32, u32) -> u32 = core::mem::transmute(FN_FORMAT_DURATION_TEXT);
    format(total - elapsed, out, size, style) // sx12b_10: the days left
}

/// rule: the gender class of an injury's name, which picks the article of the news text: in languages 9, 3 and 5 each
/// injury type has its own (a type out of the table, 1); in any other language, 0
///
/// `injury_get_type_name_gender(kind)` (the type as a signed byte), by the language (`exe::langlib_get_language`):
/// 9, 3 or 5, the type's entry in `INJURY_NAME_GENDER_LANGUAGE_9`, `_3` or `_5`, and 1 for a type outside 0..=0x4c
/// (negative too: the original's unsigned compare); otherwise 0. Only the low byte is the result; `this` (the injury
/// object) is not read.
/// Original: `Injury::get_type_name_gender` (0x6306e0, injury.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn injury_get_type_name_gender(_this: usize, kind: u32) -> u32 {
    covered!("rx13_5 injury name gender");
    // ponytail: the original asks for the language up to three times; the getter has no side effect, once is the same
    let table = match exe::langlib_get_language() {
        LANGUAGE_9 => &INJURY_NAME_GENDER_LANGUAGE_9,
        LANGUAGE_3 => &INJURY_NAME_GENDER_LANGUAGE_3,
        LANGUAGE_5 => &INJURY_NAME_GENDER_LANGUAGE_5,
        _ => return 0, // rx13_5: no gender
    };
    table.get(kind as u8 as i8 as i32 as u32 as usize).copied().unwrap_or(1) as u32
}

/// Comparer for `injury_get_type_name_gender`: the low byte, side by side.
pub(crate) unsafe extern "thiscall" fn compare_injury_get_type_name_gender(this: usize, kind: u32) -> u32 {
    let r = original_fn::<unsafe extern "thiscall" fn(usize, u32) -> u32>(IDX_INJURY_GET_TYPE_NAME_GENDER)(this, kind);
    let n = injury_get_type_name_gender(this, kind);
    SCOREBOARD.record(r as u8 == n as u8, || format!("injury_get_type_name_gender({}) original {} rust {}", kind as u8 as i8, r as u8, n as u8));
    r
}

/// The gender class of each injury type's name (0..=0x4c) in language 9, read from the original's jump table
/// 0x63074c (3 and 2 for a few names, 0 for none).
pub(crate) const INJURY_NAME_GENDER_LANGUAGE_9: [u8; 0x4d] = [
    1, 1, 1, 1, 0, 1, 1, 0, 1, 0, 0, 1, 1, 1, 0, 0, 1, 1, 1, 1, 1, 1, 1, 0, 1, 1,
    1, 1, 1, 1, 0, 0, 1, 1, 1, 1, 1, 1, 2, 1, 1, 1, 3, 3, 1, 1, 0, 1, 0, 1, 1, 1,
    1, 0, 0, 0, 0, 0, 1, 0, 1, 0, 0, 1, 1, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0, 1, 1,
];

/// The same in language 3 (the jump table 0x630880).
pub(crate) const INJURY_NAME_GENDER_LANGUAGE_3: [u8; 0x4d] = [
    2, 2, 1, 2, 2, 1, 0, 0, 1, 2, 1, 2, 2, 1, 1, 1, 2, 2, 1, 2, 2, 0, 0, 2, 2, 2,
    1, 2, 2, 2, 4, 1, 0, 2, 0, 2, 1, 2, 1, 2, 2, 2, 2, 1, 1, 2, 1, 2, 1, 2, 2, 0,
    2, 0, 2, 0, 0, 1, 2, 2, 2, 1, 2, 1, 1, 2, 2, 2, 1, 2, 0, 2, 0, 1, 1, 1, 2,
];

/// The same in language 5 (the jump table 0x6309b4).
pub(crate) const INJURY_NAME_GENDER_LANGUAGE_5: [u8; 0x4d] = [
    1, 2, 1, 2, 2, 2, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 2, 1, 1, 1, 1, 2, 2, 1, 2, 1,
    1, 3, 1, 4, 1, 1, 2, 1, 2, 1, 1, 2, 2, 2, 2, 1, 2, 4, 2, 2, 1, 1, 1, 2, 1, 1,
    1, 2, 1, 1, 2, 1, 1, 1, 1, 2, 1, 2, 4, 2, 1, 1, 2, 2, 2, 2, 1, 1, 2, 2, 2,
];

/// Whether the club (its first team) has a fixture in the next three weeks.
/// Fix (DEFEITOS_DO_ORIGINAL 0x62c976, 0x62cf1e, approved): the season of a club came only from its nation's dates, so
/// a club with a European final, a cup or a play-off after its league ended trained as in the close season and lost
/// fitness until the match; it stays in season while it still has a match to come.
pub(crate) unsafe fn club_plays_soon(club: Club) -> bool {
    type DateStep = unsafe extern "thiscall" fn(*const [u8; 8], *mut [u8; 8], u32) -> *const [u8; 8];
    let add_days: DateStep = core::mem::transmute(FN_DATE_ADD_DAYS);
    let today = &*(G_CURRENT_DATE as *const [u8; 8]);
    let (mut a, mut b) = ([0u8; 8], [0u8; 8]);
    let from = add_days(today, &mut a, 1);
    let to = add_days(today, &mut b, 21);
    let mut list = [0u8; 0xe];
    let l = list.as_mut_ptr() as usize;
    exe::new_llist(l);
    exe::fixture_manager_find_fixtures(read_usize(G_FIXTURE_MANAGER), read_u16(from as usize) as u32, read_u16(from as usize + 2) as u32,
        read_u16(to as usize) as u32, read_u16(to as usize + 2) as u32, read_u32(club.addr()), l, u32::MAX, (-2i32) as u32, 1);
    write_u32(l + llist::CURSOR, read_u32(l + llist::HEAD));
    let found = exe::llist_get_next(l) != 0;
    exe::drop_llist(l);
    found
}

thread_local! {
    /// The injuries registered by the task this thread runs (task, player id, type, severity), not yet in the list.
    /// Keyed by the call of `parallel::tasks` too: the pool's threads keep this from one call to the next, and the task
    /// numbers start again at every call.
    static TASK_INJURIES: core::cell::RefCell<((u64, usize), Vec<(u32, u8, u8)>)> = const { core::cell::RefCell::new(((u64::MAX, usize::MAX), Vec::new())) };
}

static INJURY_LIST_LOOKUP: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// performance (branch desempenho): `register_injury` in a match played on another thread. The list is shared: it is
/// looked up under a lock (its entries are of earlier days; a player plays one match a day) and a new injury is kept
/// with the task, and appended (`register_injury`) after all the tasks, in task order.
unsafe fn register_injury_in_task(task: usize, this: usize, sheet: usize, kind: *mut u8, chance: *mut u8) {
    let id = read_u32(sheet);
    let merge = |t: &mut u8, g: &mut u8| {
        if *t == *kind {
            *g = if *chance as i8 as i32 + *g as i8 as i32 > 0x64 { 0x64 } else { (*chance).wrapping_add(*g) };
        } else if *chance as i8 > *g as i8 {
            *g = *chance;
            *t = *kind;
        }
        *kind = *t;
        *chance = *g;
    };
    {
        let _lock = INJURY_LIST_LOOKUP.lock().unwrap_or_else(|e| e.into_inner());
        let list = read_usize(this + injury_fields::MATCH_HIT_LIST);
        if list != 0 {
            let l = Llist(list);
            l.set_cursor(l.head());
            let mut e = exe::llist_get_next(l);
            while e != 0 && read_u32(e) != id {
                e = exe::llist_get_next(l);
            }
            if e != 0 {
                return merge(&mut *((e + 4) as *mut u8), &mut *((e + 5) as *mut u8));
            }
        }
    }
    let key = crate::parallel::task_key().unwrap_or((u64::MAX, task));
    let pending = TASK_INJURIES.with(|c| {
        let mut c = c.borrow_mut();
        if c.0 != key {
            *c = (key, Vec::new());
        }
        if let Some(j) = c.1.iter().position(|x| x.0 == id) {
            let x = &mut c.1[j];
            merge(&mut x.1, &mut x.2);
            TASK_INJURIES_FINAL.lock().unwrap_or_else(|e| e.into_inner()).insert((task, j), (x.1, x.2));
            return true;
        }
        c.1.push((id, *kind, *chance));
        false
    });
    if pending {
        return;
    }
    let (sheet_addr, at) = (sheet, TASK_INJURIES.with(|c| c.borrow().1.len() - 1));
    crate::parallel::defer(Box::new(move || {
        let (mut k, mut g) = TASK_INJURIES_FINAL.lock().unwrap_or_else(|e| e.into_inner()).remove(&(task, at)).unwrap_or((0, 0));
        register_injury(this, sheet_addr, &mut k, &mut g);
    }));
    // the values may still change in this task (a second injury of the same player): read when the append runs
    TASK_INJURIES_FINAL.lock().unwrap_or_else(|e| e.into_inner()).insert((task, at), (*kind, *chance));
}

/// The final type and severity of each injury kept by a task, by (task, its index in the task).
static TASK_INJURIES_FINAL: std::sync::Mutex<std::collections::BTreeMap<(usize, usize), (u8, u8)>> = std::sync::Mutex::new(std::collections::BTreeMap::new());
