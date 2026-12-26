use super::*;

/// The three European cups of squad registration, in order: the Champions League, the UEFA Cup and the Cup Winners' Cup
/// [inference] (the keys of the competition ids).
pub(crate) const EUROPEAN_REGISTRATION_CUPS: [usize; 3] = [KEY_CLUB_COMP_UEFA_EUROPEAN_CHAMPIONS_LEAGUE, KEY_CLUB_COMP_UEFA_CUP, KEY_CLUB_COMP_INTER_TOTO_CUP];

/// Gets the competition's club list via its virtual +0x58 (stage), calls f for each club and frees the list.
pub(crate) unsafe fn for_each_comp_club(comp: usize, step: u32, mut cada: impl FnMut(usize)) {
    let metodo: unsafe extern "thiscall" fn(usize, *mut usize, u32) -> u16 = core::mem::transmute(read_u32(read_u32(comp) as usize + 0x58) as usize);
    let mut list = 0usize;
    let n = metodo(comp, &mut list, step) as i16 as i32;
    for i in 0..n.max(0) as usize {
        cada(read_u32(list + 4 * i) as usize);
    }
    if list != 0 {
        exe::crt_free(list);
    }
}

/// `SQUAD_MANAGER::process_euro_registration`: stage `step` (byte) of the European cup registration. At the first stage
/// everyone's registration is cleared; at each stage each club in the Champions League, the UEFA Cup or the third cup
/// [inference: the Cup Winners' Cup] picks its registered players; human-managed clubs get the news and pick
/// themselves. In the career, stage 3 runs in 2002 (not in 2001).
///
/// At stage 1, the registration year (+0, word) becomes the game year ([`G_CURRENT_DATE_YEAR`]) and the registration
/// mark (`staff::SQUAD_SELECTED_FOR`) of every person with a contract (0x6e-byte records, `staff_at`, up to
/// [`G_STAFF_COUNT`]) is zeroed.
///
/// Then, in each of the three cups (`EUROPEAN_REGISTRATION_CUPS`; the competition through table
/// [`G_COMP_OBJECT_TABLE`]), each club of the list (method +0x58 with the stage, `for_each_comp_club`) that is in it
/// (`club::CONTINENTAL_COMP_ID` = the id): with a human manager (`exe::news_club_has_human_manager`, ecx = [`G_NEWS`])
/// gets the registration news (`exe::squad_manager_send_euro_registration_news`(this, club, id, step), original);
/// otherwise the registration is done (`exe::squad_manager_select_euro_registered_players`(club, step, 0), with ecx =
/// [`G_SQUAD_MANAGER`]).
/// Original: `SQUAD_MANAGER::process_euro_registration` (0x85a9b0, squad_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn process_euro_registration(this: usize, step: u32) {
    if step as u8 == 1 {
        write_u16(this, read_u16(G_CURRENT_DATE_YEAR));
        let mut i = 0i32;
        while i < read_u32(G_STAFF_COUNT) as i32 {
            let m = (staff_at(i as isize).addr() + staff::SQUAD_SELECTED_FOR) as *mut u8;
            if *m != 0 {
                *m = 0;
            }
            i += 1;
        }
    }
    for &chave in EUROPEAN_REGISTRATION_CUPS.iter() {
        let id = read_u32(chave);
        let comp = read_u32(read_u32(G_COMP_OBJECT_TABLE) as usize + 4 * id as usize) as usize;
        if comp == 0 {
            continue;
        }
        for_each_comp_club(comp, step, |c| {
            if c == 0 || read_u32(c + club::CONTINENTAL_COMP_ID) != id {
                return;
            }
            if exe::news_club_has_human_manager(read_u32(G_NEWS) as usize, c) != 0 {
                exe::squad_manager_send_euro_registration_news(this, c, id, step);
            } else {
                covered!("cqn_3 registers the club");
                exe::squad_manager_select_euro_registered_players(read_u32(G_SQUAD_MANAGER) as usize, c, step, 0); // cqn3: enters the club
            }
        });
    }
}

/// True if contract `k` (non-null) counts at club `c`: the contract's club (+4, id) is `c` itself ([c] = id), or it is
/// the club returned by `exe::club_get_linked_b_team`(c, 0, 1) (cdecl with 3 arguments, verified: push 1; push 0; push club; add esp, 0xc)
/// [inference: the parent club of a B team].
///
/// The contract's id is re-read after the call, as in the original.
pub(crate) unsafe fn contract_valid_for_club(k: usize, c: usize) -> bool {
    if read_u32(k + 4) == read_u32(c) {
        return true;
    }
    let p = exe::club_get_linked_b_team(c, (0) as *mut u32, 1);
    let id = read_u32(k + 4) as usize;
    (read_u32(G_CLUB_TABLE) as usize).wrapping_add(id.wrapping_mul(club::SIZE)) == p
}

/// `SQUAD_MANAGER::get_squad_number` (this is not read): the squad number (char, negative at clubs without a human
/// manager) of person `p` at club `c`. The number lives in the contract (`contract::SQUAD_NUMBER`); the club's contract
/// counts (or the parent club's [inference: B team]) and, failing it, the loan contract.
///
/// Missing either, 0. A person outside the table of contracted people (id ≥ [`G_STAFF_COUNT`]): byte +4 of the player
/// sheet (`player()`). Otherwise the contract (`exe::contract_manager_get_contract`, thiscall on
/// [`G_CONTRACT_MANAGER`], push person), if the person is a player (`exe::database_is_player_job` with
/// `job_for_club()`, cdecl of 1) and the contract is valid at the club (`contract_valid_for_club`): the contract's
/// `contract::SQUAD_NUMBER`; otherwise the loan contract (`exe::contract_manager_get_loan_contract`, thiscall on
/// [`G_CONTRACT_MANAGER`], push person), if valid at the club: its `contract::SQUAD_NUMBER`; otherwise 0.
/// Original: `SQUAD_MANAGER::get_squad_number` (0x85a760, squad_manager.cpp, thiscall, ret 8 (this não lido)).
pub(crate) unsafe extern "thiscall" fn get_squad_number(_this: usize, p: usize, c: usize) -> i8 {
    let p = Staff(p);
    if p.is_null() || c == 0 {
        return 0;
    }
    if read_u32(p.addr()) as i32 >= read_u32(G_STAFF_COUNT) as i32 {
        return read_i8((p.player().addr() as u32) as usize + 4);
    }
    let k = exe::contract_manager_get_contract(read_u32(G_CONTRACT_MANAGER) as usize, p);
    if k != 0 && exe::database_is_player_job(p.job_for_club() as i8) != 0 && contract_valid_for_club(k, c) {
        covered!("cql_1 contract number");
        return read_i8(k + contract::SQUAD_NUMBER); // cql1: the contract number
    }
    let k = exe::contract_manager_get_loan_contract(read_u32(G_CONTRACT_MANAGER) as usize, p);
    if k != 0 && contract_valid_for_club(k, c) {
        return read_i8(k + contract::SQUAD_NUMBER);
    }
    0
}

/// `SQUAD_MANAGER::club_uses_squad_numbers` (this is not read): 1 if the club uses fixed squad numbers.
///
/// The competition of the club's division (the id in [`division()`], the object in table [`G_COMP_OBJECT_TABLE`])
/// exists and has bit 2 of +0x52 (read as `short_gender_name()`) and, with `other` (Comp*, e.g. a cup), the other
/// competition (the one in the table by id [other]) also has the bit. No division or no competition, 0; no club, the
/// error box at line 0x4b0 and 0.
/// Original: `SQUAD_MANAGER::club_uses_squad_numbers` (0x85add0, squad_manager.cpp, thiscall, ret 8 (this não lido)).
pub(crate) unsafe extern "thiscall" fn club_uses_squad_numbers(_this: usize, c: usize, other: usize) -> u32 {
    let c = Club(c);
    if c.is_null() {
        show_error_at(0xa82b88, 0x4b0);
        return 0;
    }
    let div = (c.division().addr() as u32) as usize;
    if div == 0 {
        return 0;
    }
    let table = read_u32(G_COMP_OBJECT_TABLE) as usize;
    let comp = League(read_u32(table + read_u32(div) as usize * 4) as usize);
    if comp.is_null() {
        return 0;
    }
    if comp.squad_flags() & squad_flags::FIXED_SQUAD_NUMBERS == 0 {
        return 0;
    }
    if other != 0 {
        let comp2 = League(read_u32(table + read_u32(other) as usize * 4) as usize);
        if comp2.squad_flags() & squad_flags::FIXED_SQUAD_NUMBERS == 0 {
            return 0;
        }
    }
    covered!("cql_1 uses numbers");
    1 // cql1: usa números
}

/// `SQUAD_MANAGER::set_squad_number` (this is not read): writes the squad number `n` (char from −50 to 50; outside
/// that, the error box at line 0x332).
///
/// Written to `contract::SQUAD_NUMBER` of person `p`'s contract (`exe::contract_manager_get_contract`) if it is valid
/// at club `c` (`contract_valid_for_club`), otherwise to that of the loan contract
/// (`exe::contract_manager_get_loan_contract`) if it is valid at the club. No person or no club, nothing.
/// Original: `SQUAD_MANAGER::set_squad_number` (0x85a850, squad_manager.cpp, thiscall, ret 0xc (this não lido)).
pub(crate) unsafe extern "thiscall" fn set_squad_number(_this: usize, p: usize, c: usize, n: u32) {
    if p == 0 || c == 0 {
        return;
    }
    let n = n as u8 as i8;
    let last = 50;
    if !(-last..=last).contains(&n) {
        show_error_at(0xa82b88, 0x332);
        return;
    }
    let k = exe::contract_manager_get_contract(read_u32(G_CONTRACT_MANAGER) as usize, p);
    if k != 0 && contract_valid_for_club(k, c) {
        covered!("cql_1 writes into contract");
        write_i8(k + contract::SQUAD_NUMBER, n); // cql1: writes to the contract
        return;
    }
    let k = exe::contract_manager_get_loan_contract(read_u32(G_CONTRACT_MANAGER) as usize, p);
    if k != 0 && contract_valid_for_club(k, c) {
        write_i8(k + contract::SQUAD_NUMBER, n);
    }
}

/// True if the person's id is below G_STAFF_COUNT (in the table of contracted people).
pub(crate) unsafe fn is_contracted_staff(p: usize) -> bool {
    (read_u32(p) as i32) < read_u32(G_STAFF_COUNT) as i32
}

/// The preferred squad numbers (index = number − 1) by the positions of player sheet `f` (position ratings from 1 to
/// 20, "good" = 15 or more).
///
/// Goalkeeper (+0xf): 1; defender or sweeper (+0x11, +0x10): 2 if he plays on the right (+0x17), 3 if on the left
/// (+0x18), otherwise 4, 5 or 6; defensive midfielder, midfielder or attacking midfielder (+0x12, +0x13, +0x14): 6, 7
/// or 8; forward (+0x15): 8, 9, 10 or 11. Ends with 0xff.
///
/// None of the positions good: `None` (the original then reads the 4-byte list with no value on the stack, see
/// `compare_allocate_squad_number`).
pub(crate) unsafe fn preferred_squad_numbers(f: usize) -> Option<[u8; 5]> {
    let b = |o: usize| read_i8(f + o) >= 15;
    if b(player_sheet::GOALKEEPER) {
        return Some([0, 0xff, 0xff, 0xff, 0xff]);
    }
    if b(player_sheet::DEFENDER) || b(player_sheet::SWEEPER) {
        if b(player_sheet::RIGHT_SIDE) {
            return Some([1, 0xff, 0xff, 0xff, 0xff]);
        }
        if b(player_sheet::LEFT_SIDE) {
            return Some([2, 0xff, 0xff, 0xff, 0xff]);
        }
        return Some([3, 4, 5, 0xff, 0xff]);
    }
    if b(player_sheet::MIDFIELDER) || b(player_sheet::DEFENSIVE_MIDFIELDER) || b(player_sheet::ATTACKING_MIDFIELDER) {
        return Some([5, 6, 7, 0xff, 0xff]);
    }
    if b(player_sheet::ATTACKER) {
        return Some([7, 8, 9, 10, 0xff]);
    }
    None
}

/// `SQUAD_MANAGER::allocate_squad_number`: gives a squad number to person `p` arriving at club `c`: the first free
/// number for his position; goalkeeper 1; defender 2 (right back), 3 (left) or 4 to 6; defensive, central and attacking
/// midfielder 6 to 8; striker 8 to 11 (good position = rating 15 or more).
///
/// Marks the numbers taken by the squad (`exe::database_collect_club_squad`(c, list, 0), cdecl of 3; the list sorted by
/// age with qsort `exe::crt_qsort` and 0x540130; anyone outside the table of contracted people (`is_contracted_staff`)
/// or without a player sheet does not count) with each one's number (`exe::squad_manager_get_squad_number`, absolute
/// value). If `p` is in the table and has no number yet: the first free number among the position's preferred ones
/// (`preferred_squad_numbers`); otherwise the first free one from 12 to 50; and, if still without a number, the highest
/// free one from 11 down. The number goes positive for a club with a human manager
/// (`exe::human_manager_is_human_club`(c, 0, 1, 0, 0), cdecl of 5) and negative for the others
/// (`exe::squad_manager_set_squad_number`). No person, nothing.
/// Original: `SQUAD_MANAGER::allocate_squad_number` (0x85a470, squad_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn allocate_squad_number(this: usize, c: usize, p: usize) {
    let p = Staff(p);
    if p.is_null() {
        return;
    }
    let mut used = [0u8; 50];
    let mut list = [0usize; 50];
    exe::database_collect_club_squad(c, list.as_mut_ptr(), 0);
    exe::crt_qsort(list.as_mut_ptr() as usize, 0x32, 4, 0x540130);
    for q in list.iter_mut() {
        let x = Staff(*q);
        if x.is_null() {
            continue;
        }
        if (x.player().addr() as u32) == 0 {
            *q = 0;
            continue;
        }
        if is_contracted_staff(x.addr()) {
            let n = (exe::squad_manager_get_squad_number(this, x, c) as i32).abs() as u8;
            if n != 0 {
                used[(n as i8 as isize - 1) as usize] = 1;
            }
        }
    }
    if !is_contracted_staff(p.addr()) || exe::squad_manager_get_squad_number(this, p, c) != 0 {
        return;
    }
    // fix (DEFEITOS_DO_ORIGINAL 0x85a556, community danny_bhoy67 protection): the original reads the player sheet
    // (+0x61) and its positions without checking it; no sheet, no number
    if p.player().addr() == 0 {
        fixed!("0x85a556", "person {:#x} without a player sheet: no squad number", p.addr());
        return;
    }
    let pref = preferred_squad_numbers((p.player().addr() as u32) as usize).unwrap_or([0xff; 5]);
    // the number with the club’s sign: positive with a human manager, negative without
    let sign = |k: u8| -> u32 {
        if exe::human_manager_is_human_club(c, 0, 1, 0, 0) != 0 {
            k.wrapping_add(1) as u32
        } else {
            0xffu8.wrapping_sub(k) as u32
        }
    };
    let mut b = 0usize;
    while pref[b] != 0xff {
        let k = pref[b];
        if used[k as i8 as usize] == 0 {
            exe::squad_manager_set_squad_number(this, p, c, sign(k));
            used[k as usize] = 1;
            covered!("cql_2 position number");
            return; // cql2: the position number
        }
        b += 1;
        if b >= 5 {
            break;
        }
    }
    if let Some(k) = (11u8..50).find(|&k| used[k as usize] == 0) {
        exe::squad_manager_set_squad_number(this, p, c, sign(k));
        used[k as usize] = 1;
    }
    if exe::squad_manager_get_squad_number(this, p, c) != 0 {
        return;
    }
    if let Some(k) = (0u8..=10).rev().find(|&k| used[k as usize] == 0) {
        exe::squad_manager_set_squad_number(this, p, c, sign(k));
    }
}

/// Memory regions: byte +0x3a of the club and loan contracts of the given people, plus the error-box flag [0xb67a34].
pub(crate) unsafe fn squad_number_regions(ps: &[usize]) -> Vec<(usize, usize)> {
    let mut reg = vec![(0xb67a34usize, 4usize)];
    for &p in ps {
        if p == 0 {
            continue;
        }
        for k in [exe::contract_manager_get_contract(read_u32(G_CONTRACT_MANAGER) as usize, p), exe::contract_manager_get_loan_contract(read_u32(G_CONTRACT_MANAGER) as usize, p)] {
            if k != 0 && !reg.contains(&(k + contract::SQUAD_NUMBER, 1)) {
                reg.push((k + contract::SQUAD_NUMBER, 1));
            }
        }
    }
    reg
}

/// The slots of the reference line-up that `assign_club_squad_numbers` passes to 0x6e2000: the 11 starters and the 9 substitutes, each
/// with the positions that fit (masks: 1 goalkeeper, 4/0x10/0x40 the sectors, 0x80..0x800 the bands [inference]).
pub(crate) const SQUAD_MANAGER_REFERENCE_LINEUP_SLOTS: [u16; 20] = [
    0x1, 0x804, 0x84, 0x210, 0x204, 0x204, 0x810, 0x210, 0x240, 0x240, 0x90, // cql2: os titulares
    0x10, 0x1, 0x4, 0x40, 0x40, 0x10, 0x4, 0x40, 0x4, // the reserves
];

/// the rule: the squad (with the linked B team) is ordered by the reference line-up (11 starters and 9 substitutes) and
/// the rest by age; whoever already has a number keeps it unless it is repeated (without `keep`, a starter's number, 1
/// to 11, only stays with the first 11 and a reserve's only with the others); whoever has none gets his order number if
/// free; from the 22nd on, without a contract with the club or with a youth/amateur contract [inference: types 6 and
/// 7], he gets no number; the first 40 still without one get one by the new-arrival rule; at the end the kept numbers
/// are rewritten (positive with a human manager, otherwise −1, −2... in number order)
/// Original: `SQUAD_MANAGER::assign_club_squad_numbers` (0x859fe0, squad_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn assign_club_squad_numbers(this: usize, c: usize, keep: u32) {
    let c = Club(c);
    let pick: AssignPositionsFn = core::mem::transmute(FN_MATCH_MAN_ASSIGN_PLAYERS_TO_POSITIONS);
    let mut stored = [0usize; 50]; // by number − 1
    let mut order = [0usize; 50];
    let mut all = [0usize; 50];
    let mut n = 0usize;
    for k in 0..50 {
        let x = (c.squad(k) as u32) as usize;
        if x != 0 && is_contracted_staff(x) {
            all[n] = x;
            n += 1;
        }
    }
    let l = Club(exe::club_get_linked_b_team(c, (0) as *mut u32, 1));
    if !l.is_null() {
        for k in 0..50 {
            if n >= 50 {
                break;
            }
            let x = (l.squad(k) as u32) as usize;
            if x != 0 && is_contracted_staff(x) {
                all[n] = x;
                n += 1;
            }
        }
    }
    let slots = SQUAD_MANAGER_REFERENCE_LINEUP_SLOTS;
    covered!("cql_2 picks the team");
    pick(all.as_ptr() as usize, n as u32, slots.as_ptr() as usize, 0xb, 9, order.as_mut_ptr() as usize, 0x5840, c.addr(), 0, 0, 0, 0, 0, 0, 0);
    let mut free = 0usize;
    for &x in all[..n].iter() {
        if order[..20].contains(&x) {
            continue;
        }
        while free < 50 && order[free] != 0 {
            free += 1;
        }
        if free < 50 {
            order[free] = x;
        }
    }
    exe::crt_qsort(order[20..].as_mut_ptr() as usize, 0x1e, 4, 0x540130);
    let mut a = 0usize;
    for b in 0..50 {
        let x = order[b];
        if x == 0 || b <= a {
            continue;
        }
        while a < b && order[a] != 0 {
            a += 1;
        }
        if a < b {
            order[a] = x;
            a += 1;
            order[b] = 0;
        }
    }
    // `vez` = −1, −2... (char), the order of each one; `k` = 1, 2... the same order as a positive number
    for i in 0..50usize {
        let team = (-1 - i as i32) as i8;
        let x = order[i];
        if x == 0 {
            continue;
        }
        if team < -21 {
            let ct = exe::contract_manager_get_contract_for_club(read_u32(G_CONTRACT_MANAGER) as usize, x, c);
            let t = if ct != 0 { read_u8(ct + contract::SQUAD_STATUS) & 0xf0 } else { 0 };
            if ct == 0 || t == 0x60 || t == 0x70 {
                exe::squad_manager_set_squad_number(this, x, c, 0);
                continue;
            }
        }
        let nb = (exe::squad_manager_get_squad_number(this, x, c) as i32).abs() as u8 as i8;
        if nb == 0 {
            if stored[i] == 0 {
                stored[i] = x;
                exe::squad_manager_set_squad_number(this, x, c, team as u8 as u32);
            }
            continue;
        }
        let slot = (nb as isize - 1) as usize;
        if stored[slot] != 0 {
            exe::squad_manager_set_squad_number(this, x, c, 0);
            continue;
        }
        if keep != 0 {
            exe::squad_manager_set_squad_number(this, x, c, nb.wrapping_neg() as u8 as u32);
        } else if (nb < 12 && team < -11) || (nb >= 12 && team > -12) {
            covered!("cql_2 loses the number");
            exe::squad_manager_set_squad_number(this, x, c, 0); // cql2: the out-of-place number
            continue;
        }
        if nb > 0 {
            stored[slot] = x;
        }
    }
    for b in 0..40usize {
        let x = order[b];
        if x == 0 {
            continue;
        }
        let ct = exe::contract_manager_get_contract_for_club(read_u32(G_CONTRACT_MANAGER) as usize, x, c);
        if ct == 0 {
            continue;
        }
        let t = read_u8(ct + contract::SQUAD_STATUS) & 0xf0;
        if t == 0x60 || t == 0x70 {
            continue;
        }
        if exe::squad_manager_get_squad_number(this, x, c) == 0 {
            exe::squad_manager_allocate_squad_number(this, c, x);
        }
    }
    if exe::human_manager_is_human_club(c, 0, 1, 0, 0) != 0 {
        for (k, &x) in stored.iter().enumerate() {
            if x != 0 {
                exe::squad_manager_set_squad_number(this, x, c, k as u32 + 1);
            }
        }
    } else {
        let mut v = -1i8;
        for &x in stored.iter() {
            if x != 0 {
                covered!("cql_2 rewrites negative");
                exe::squad_manager_set_squad_number(this, x, c, v as u8 as u32); // cql2: regrava negativo
            }
            v = v.wrapping_sub(1);
        }
    }
}

/// The leagues that the original `init_new_game` asked to number (recorded by the comparer of `assign_league_squad_numbers` while the comparer of
/// `init_new_game` runs the original), to check the copy's plan.
pub(crate) static mut SQUAD_NUMBERS_PLAN: Option<Vec<usize>> = None;

/// Calls f for each competition in G_COMP_OBJECT_TABLE that is a league division and uses squad numbers (bit 2 of
/// +0x52), as `init_new_game` numbers them.
pub(crate) unsafe fn for_each_numbered_league(mut cada: impl FnMut(usize)) {
    let mut i = 0i32;
    while i < read_u32(G_COMP_OBJECT_COUNT) as i32 {
        let c = League(read_u32(read_u32(G_COMP_OBJECT_TABLE) as usize + 4 * i as usize) as usize);
        if !c.is_null() && exe::comp_util_is_league_division(read_u32((c.competition().addr() as u32) as usize) as i32) != 0 && c.squad_flags() & 2 != 0 {
            covered!("cql_3 numbers the league");
            cada(c.addr()); // cql3: numera a liga
        }
        i += 1;
    }
}

/// the rule: at the start of the game, each division league that uses squad numbers (bit 2 of its options) is numbered
/// from the database
/// Original: `SQUAD_MANAGER::init_new_game` (0x859dc0, squad_manager.cpp, thiscall, ret 0).
pub(crate) unsafe extern "thiscall" fn init_new_game(this: usize) {
    write_u16(this, 0);
    for_each_numbered_league(|c| exe::squad_manager_assign_league_squad_numbers(this, c, 1, 0));
}

/// `SQUAD_MANAGER::assign_league_squad_numbers`: numbers the clubs of league `league` (except B teams); a human-managed
/// club is not numbered by the game.
///
/// The list comes from the competition's method +0x58, thiscall(league, &list, 0), returning the count in ax; the list
/// is freed at the end by `exe::crt_free`. In 1998 (`G_CURRENT_DATE_YEAR`) `initial` always applies. Skips the B team
/// (`exe::club_get_linked_b_team`(club, &parent, 1) with the club linked and parent = 0). A club with a human manager
/// (`exe::news_club_has_human_manager`, with ecx = [`G_NEWS`]) without `automatico`: the squad's negative numbers
/// (`exe::database_collect_club_squad`(club, list, 0)) become positive (`exe::squad_manager_set_squad_number`) and the
/// manager gets the squad numbers request (`exe::squad_manager_send_squad_numbers_request_news`, original). Otherwise:
/// with `initial`, each player of the squad (from the table of contracted people, id below [`G_STAFF_COUNT`], and with
/// a player sheet, `staff::PLAYER`) first gets the database number (+4 of the player sheet, between 0 and 50); and the
/// squad is numbered (`exe::squad_manager_assign_club_squad_numbers`(club, 1)).
/// Original: `SQUAD_MANAGER::assign_league_squad_numbers` (0x859e20, squad_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn assign_league_squad_numbers(this: usize, league: usize, mut initial: u32, automatico: u32) {
    if read_u16(G_CURRENT_DATE_YEAR) == 0x7ce {
        initial = 1;
    }
    let clubs: unsafe extern "thiscall" fn(usize, *mut usize, u32) -> u16 = core::mem::transmute(read_u32(read_u32(league) as usize + 0x58) as usize);
    let mut list = 0usize;
    let n = clubs(league, &mut list, 0) as i16 as i32;
    for i in 0..n.max(0) as usize {
        let c = read_u32(list + 4 * i) as usize;
        let mut main = 0u32;
        if exe::club_get_linked_b_team(c, &mut main, 1) != 0 && main == 0 {
            continue;
        }
        let mut sq = [0usize; 50];
        exe::database_collect_club_squad(c, sq.as_mut_ptr(), 0);
        if exe::news_club_has_human_manager(read_u32(G_NEWS) as usize, c) != 0 && automatico == 0 {
            for &p in sq.iter() {
                if p != 0 && exe::squad_manager_get_squad_number(this, p, c) < 0 {
                    exe::squad_manager_set_squad_number(this, p, c, (exe::squad_manager_get_squad_number(this, p, c) as u8).wrapping_neg() as u32);
                }
            }
            exe::squad_manager_send_squad_numbers_request_news(this, c);
            continue;
        }
        if initial != 0 {
            for &p in sq.iter() {
                if p == 0 || read_u32(p) as i32 >= read_u32(G_STAFF_COUNT) as i32 {
                    continue;
                }
                let f = read_u32(p + staff::PLAYER) as usize;
                if f == 0 {
                    continue;
                }
                let b = read_i8(f + 4);
                let k = if b < 0 { 0 } else if b > 0x32 { 0x32 } else { b as i32 };
                covered!("cql_3 bench number");
                exe::squad_manager_set_squad_number(this, p, c, k as u32); // cql3: the bench number
            }
        }
        exe::squad_manager_assign_club_squad_numbers(this, c, 1);
    }
    if list != 0 {
        exe::crt_free(list);
    }
}

/// The slots of `select_euro_registered_players`'s reference lineup: the 11 starters and up to 14 substitutes (those of `assign_club_squad_numbers`,
/// `SQUAD_MANAGER_REFERENCE_LINEUP_SLOTS`, up to the 19th; the 20th here is a goalkeeper's).
pub(crate) const EURO_REFERENCE_LINEUP_SLOTS: [u16; 25] = [
    0x1, 0x804, 0x84, 0x210, 0x204, 0x204, 0x810, 0x210, 0x240, 0x240, 0x90, // the starters
    0x10, 0x1, 0x4, 0x40, 0x40, 0x10, 0x4, 0x40, 0x1, 0x4, 0x40, 0x40, 0x10, 0x4, // the reserves
];

/// `SQUAD_MANAGER::select_euro_registered_players` (this is not read): the registration of club `c` for the European
/// cups at stage `step` (1 is the first; `mark` [inference: list A or B]), through the person's registration mark
/// (`staff::SQUAD_SELECTED_FOR`: 1 or 2 registered, 4 and 8 other marks).
///
/// From the squad (`exe::database_collect_club_squad`(c, list, 0)), the candidates are those in the table of contracted
/// people (id below [`G_STAFF_COUNT`]), without a type-5 contract (`contract_type()` & 0x3f; the contract found
/// (`FN_CONTRACT_MANAGER_GET_CONTRACT`) stays in [`G_CONTRACT_LOOKUP_RESULT`]), without a loan contract
/// (`exe::contract_manager_get_loan_contract`) and without marks 8 and 0x10 (`SQUAD_SELECTED_FOR` & 0x18); outside
/// stage 1, mark 1 drops to 0 and 4 becomes 2, and the 2s are counted. The reference line-up
/// (`FN_MATCH_MAN_ASSIGN_PLAYERS_TO_POSITIONS` with `EURO_REFERENCE_LINEUP_SLOTS`, the 11 starters and 14 substitutes,
/// or 9 at stage 1 without `mark`) picks the best. At stage 3, up to 2 registered players (2) left out of the line-up
/// lose the registration (they go to 4 with `mark`, otherwise 0) and the count drops (to a minimum of 21). Then each
/// selected player: at stage 1, is registered (1 with `mark`, otherwise 2) and counted; at the others, anyone not yet 2
/// and without mark 8 is registered the same way while the count is below the line-up's places. Returns the count of
/// registered players (char).
/// Original: `SQUAD_MANAGER::select_euro_registered_players` (0x85aae0, squad_manager.cpp, thiscall, ret 0xc (this não lido)).
pub(crate) unsafe extern "thiscall" fn select_euro_registered_players(_this: usize, c: usize, step: u32, mark: u32) -> u8 {
    let contract: unsafe extern "thiscall" fn(usize, usize) -> usize = core::mem::transmute(FN_CONTRACT_MANAGER_GET_CONTRACT);
    let pick: AssignPositionsFn = core::mem::transmute(FN_MATCH_MAN_ASSIGN_PLAYERS_TO_POSITIONS);
    let step = step as u8;
    let mut sq = [0usize; 50];
    exe::database_collect_club_squad(c, sq.as_mut_ptr(), 0);
    let reservas: u8 = if step == 1 { if mark != 0 { 0xe } else { 9 } } else { 0xe };
    let mut cand = [0usize; 50];
    let mut n = 0u8;
    let mut count = 0i8;
    let mut tirados = 0i8;
    let m6d = |p: Staff| (p.addr() + staff::SQUAD_SELECTED_FOR) as *mut u8;
    for &p in sq.iter() {
        if p == 0 || read_u32(p) as i32 >= read_u32(G_STAFF_COUNT) as i32 {
            continue;
        }
        let k = Contract(contract(read_u32(G_CONTRACT_MANAGER) as usize, p));
        write_u32(G_CONTRACT_LOOKUP_RESULT, k.addr() as u32);
        if !k.is_null() && k.contract_type() & 0x3f == 5 {
            continue;
        }
        if exe::contract_manager_get_loan_contract(read_u32(G_CONTRACT_MANAGER) as usize, p) != 0 || *m6d(Staff(p)) & 0x18 != 0 {
            continue;
        }
        cand[n as i8 as usize] = p;
        n = n.wrapping_add(1);
        let a = *m6d(Staff(p));
        if a == 0 || step == 1 {
            continue;
        }
        if a == 1 {
            *m6d(Staff(p)) = 0;
        } else if a == 4 {
            *m6d(Staff(p)) = 2;
        }
        if *m6d(Staff(p)) == 2 {
            count = count.wrapping_add(1);
        }
    }
    let slots = EURO_REFERENCE_LINEUP_SLOTS;
    let mut esc = [0usize; 50];
    pick(cand.as_ptr() as usize, n as u32, slots.as_ptr() as usize, 0xb, reservas as u32, esc.as_mut_ptr() as usize, 0x5840, c, 0, 0, 0, 0, 0, 0, 0);
    if step == 3 {
        let mut d = 0i8;
        while d < n as i8 && tirados < 2 {
            let p = cand[d as usize];
            if p != 0 && *m6d(Staff(p)) == 2 && !esc[..0x19].contains(&p) {
                *m6d(Staff(p)) = if mark != 0 { 4 } else { 0 };
                tirados += 1;
                count = count.wrapping_sub(1);
                if count <= 0x15 {
                    count = 0x15;
                }
            }
            d += 1;
        }
    }
    let total = reservas as i8 as i32 + 0xb;
    let mut b = 0i32;
    while b < total {
        let p = esc[b as usize];
        if p != 0 {
            let v = if mark != 0 { 1 } else { 2 };
            if step == 1 {
                covered!("cql_3 registers in stage 1");
                *m6d(Staff(p)) = v; // cql3: inscreve
                count = count.wrapping_add(1);
            } else {
                let a = *m6d(Staff(p));
                if a != 2 && a & 8 == 0 && (count as i32) < total {
                    covered!("cql_3 registers later");
                    *m6d(Staff(p)) = v; // cql3: inscreve depois
                    count = count.wrapping_add(1);
                }
            }
        }
        b = (b as i8).wrapping_add(1) as i32;
    }
    count as u8
}

/// `SQUAD_MANAGER::save(save)`: writes the squad manager's u16 at +0 into the `squad_manager.dat` item, widened to 4
/// bytes (the original zeroes eax before the `mov ax`), and returns 1.
///
/// Error on opening or writing: the "Error" box (squad_manager.cpp 0x68, 0x6f) and 0, without closing the item. Does
/// not check for a null container (`exe::zopen` receives it as it comes).
/// Original: `SQUAD_MANAGER::save` (0x859cc0, squad_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn squad_manager_save(this: usize, save: usize) -> u32 {
    covered!("cpx_5 save squad manager");
    let mut v = read_u16(this) as u32; // cpx5: the squad manager value
    let mut z = exe::zopen(save, 0xa82bc0, 1, 0x16, 4);
    if z == 0 {
        show_error_at(0xa82b88, 0x68);
        return 0;
    }
    if exe::zwrite(&mut v as *mut u32 as usize, 4, 1, z) != 1 {
        show_error_at(0xa82b88, 0x6f);
        return 0;
    }
    exe::zclose(&mut z);
    1
}

/// `SQUAD_MANAGER::load(save)`: reads the squad manager's stored value from the `squad_manager.dat` item of the save
/// container (`exe::zopen`(save, name, 0, 0x16, 4), cdecl): 4 bytes (`exe::zread`) of which the low word goes to +0
/// (the registration year, written by `process_euro_registration`); then the item is closed (`exe::zclose`) and 1.
/// Error on opening or reading: the "Error" box (squad_manager.cpp 0x43, 0x4a) and 0, the item left open after a short
/// read (as `squad_manager_save`).
/// Original: `SQUAD_MANAGER::load` (0x859bc0, squad_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn squad_manager_load(this: usize, save: usize) -> u32 {
    let mut z = exe::zopen(save, 0xa82bc0, 0, 0x16, 4); // "squad_manager.dat"
    if z == 0 {
        show_error_at(0xa82b88, 0x43);
        return 0;
    }
    let mut v = 0u32;
    if exe::zread(&mut v as *mut u32 as usize, 4, 1, z) != 1 {
        show_error_at(0xa82b88, 0x4a);
        return 0;
    }
    covered!("cx15_14 squad manager loaded");
    write_u16(this, v as u16);
    exe::zclose(&mut z);
    1
}

/// Comparer for `squad_manager_load`: it reads the save container (it cannot run twice), so only the original runs;
/// then the plan: 1.
pub(crate) unsafe extern "thiscall" fn compare_squad_manager_load(this: usize, save: usize) -> u32 {
    let r = original_fn::<unsafe extern "thiscall" fn(usize, usize) -> u32>(IDX_SQUAD_MANAGER_LOAD)(this, save);
    SCOREBOARD.record(r == 1, || format!("squad_manager_load({:#x}) returned {}", this, r));
    r
}

/// Builds the squad manager: the CD check (`find_game_cd`, the no-CD patch read at 0x859ade and 0x859b21), the
/// registration year (+0, short) 0 and, with a saved game (`save`), the year read from it (`SQUAD_MANAGER::load`, its
/// result not looked at). A new game sets the year later (`FN_SQUAD_MANAGER_INIT_NEW_GAME`). Returns this.
/// Original: `SQUAD_MANAGER::SQUAD_MANAGER` (0x859aa0, squad_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn new_squad_manager(this: usize, save: usize) -> usize {
    find_game_cd(0x859ade, 0x859b21);
    write_u16(this, 0); // +0: the registration year
    if save != 0 {
        covered!("sbI_4 squad manager from the saved game");
        let load: unsafe extern "thiscall" fn(usize, usize) -> u32 = core::mem::transmute(FN_SQUAD_MANAGER_LOAD_SBI);
        load(this, save); // sbI_4: the year from the saved game
    }
    this
}

/// Comparer for `new_squad_manager`: only the original runs (it waits for the CD and reads the saved game); without a
/// saved game the year must be 0.
pub(crate) unsafe extern "thiscall" fn compare_new_squad_manager(this: usize, save: usize) -> usize {
    let r = original_fn::<unsafe extern "thiscall" fn(usize, usize) -> usize>(IDX_NEW_SQUAD_MANAGER)(this, save);
    SCOREBOARD.record(r == this && (save != 0 || read_u16(this) == 0),
        || format!("new_squad_manager(save {:#x}): returned {:#x}, year {}", save, r, read_u16(this)));
    r
}

pub(crate) const FN_SQUAD_MANAGER_LOAD_SBI: usize = 0x859bc0; // SQUAD_MANAGER::load thiscall(this, save) ret 4 -> 1/0

/// Sends a club's manager the news 0x18 asking for the squad numbers list (slots: 0 the club id, 1 = 0, the list not
/// yet submitted). `this` is not read.
///
/// SEH frame only for the local news item (0xe0 bytes), no destructor on the normal path. Called by
/// `assign_league_squad_numbers` for a human-managed club. `exe::new_newsitem` (lea ecx, local; push 0; push 0x18 ->
/// thiscall, ret 8), `exe::newsitem_set_slot` (thiscall, ret 8), `exe::news_send_to_club_manager` (ecx = [`G_NEWS`];
/// 2 pushes -> thiscall, ret 8).
/// Original: `SQUAD_MANAGER::send_squad_numbers_request_news` (0x85aec0, squad_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn send_squad_numbers_request_news(_this: usize, club: usize) {
    covered!("cx15_6 squad numbers request");
    let mut n = [0u8; 0xe0];
    let p = n.as_mut_ptr() as usize;
    exe::new_newsitem(p, 0x18, 0);
    exe::newsitem_set_slot(p, 0, read_u32(club));
    exe::newsitem_set_slot(p, 1, 0);
    exe::news_send_to_club_manager(read_usize(G_NEWS), p, club);
}

/// Writes the text of the squad numbers request (news 0x18) into Text `text`: the club is club index slot 0 (its short
/// name and short-name gender). The body (`body` not 0) is "<club> have been requested to submit their squad numbers
/// list for the forthcoming season." (0xa82c34) and, when slot 1 is set, the line "The list has been submitted."
/// (0xa82c14) appended (`exe::text_append_string`); the headline is "<club> squad numbers to be decided" (0xa82bd4).
/// Each line goes to the global text buffer 0xde1f64 (`FN_LANGLIB_SPRINTF`, cdecl, the gender twice first), then
/// `exe::text_set_string` and the club link (0x7d5). `this` is not read.
///
/// Called by the news text dispatcher (`NewsItem::write_text`, type 0x18).
/// Original: `SQUAD_MANAGER::write_squad_numbers_news_text` (0x85af40, squad_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn write_squad_numbers_news_text(_this: usize, news: usize, body: u32, text: usize) {
    let lang_sprintf: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_LANGLIB_SPRINTF);
    let c = club_at(exe::newsitem_get_slot(news, 0) as i32 as isize);
    let submitted = exe::newsitem_get_slot(news, 1);
    let g = c.short_gender_name() as i8 as i32;
    let name = c.addr() + club::SHORT_NAME;
    lang_sprintf(0xde1f64, if body != 0 { 0xa82c34 } else { 0xa82bd4 }, g, g, name);
    exe::text_set_string(text, 0xde1f64 as *const u8);
    exe::text_add_link(text, name as *const u8, 0x7d5, c);
    if body != 0 && submitted != 0 {
        covered!("cx15_6 squad numbers list submitted");
        lang_sprintf(0xde1f64, 0xa82c14);
        exe::text_append_string(text, 0xde1f64);
    }
}

/// Sends a club's manager the European registration news 0x19 of registration `step` in competition `comp_id`, unless
/// the club already has 25 registered players (`euro_registered_count`) and the step is not the third. The places:
/// 25, or at the third step the registered count plus two, at most 25. An Intertoto club
/// (`KEY_CLUB_COMP_INTER_TOTO_CUP`) is told about the UEFA Cup (`KEY_CLUB_COMP_UEFA_CUP`). Slots: 0 the club id, 1 the
/// competition id, 2 the step (signed byte), 3 = 0, 4 the places, 5 the registered count, 6 = 0 (signed bytes). `this`
/// is not read.
///
/// SEH frame only for the local news item (0xe0 bytes), no destructor on the normal path. Called by
/// `process_euro_registration` for a human-managed club. The news calls as in `send_squad_numbers_request_news`.
/// Original: `SQUAD_MANAGER::send_euro_registration_news` (0x85b020, squad_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn send_euro_registration_news(_this: usize, club: usize, comp_id: u32, step: u32) {
    let step = step as u8 as i8;
    let count = euro_registered_count(club);
    if count == 25 && step != 3 {
        return;
    }
    let full = if on(Opt::EuroSquad30) { 30 } else { 25 };
    let places = if step == 3 && count as i32 + 2 <= 25 { (count as i32 + 2) as i8 } else { full };
    covered!("cx15_6 euro registration news");
    let comp = if comp_id == read_u32(KEY_CLUB_COMP_INTER_TOTO_CUP) { read_u32(KEY_CLUB_COMP_UEFA_CUP) } else { comp_id };
    let mut n = [0u8; 0xe0];
    let p = n.as_mut_ptr() as usize;
    exe::new_newsitem(p, 0x19, 0);
    exe::newsitem_set_slot(p, 0, read_u32(club));
    exe::newsitem_set_slot(p, 1, comp);
    exe::newsitem_set_slot(p, 2, step as i32 as u32);
    exe::newsitem_set_slot(p, 3, 0);
    exe::newsitem_set_slot(p, 4, places as i32 as u32);
    exe::newsitem_set_slot(p, 5, count as i32 as u32);
    exe::newsitem_set_slot(p, 6, 0);
    exe::news_send_to_club_manager(read_usize(G_NEWS), p, club);
}

/// Comparers: the senders deliver news (they cannot run twice), so only the original runs; the text side by side
/// (`compare_text_writer`).
pub(crate) unsafe extern "thiscall" fn compare_send_squad_numbers_request_news(this: usize, club: usize) {
    original_fn::<unsafe extern "thiscall" fn(usize, usize)>(IDX_SEND_SQUAD_NUMBERS_REQUEST_NEWS)(this, club)
}

pub(crate) unsafe extern "thiscall" fn compare_write_squad_numbers_news_text(this: usize, news: usize, body: u32, text: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_WRITE_SQUAD_NUMBERS_NEWS_TEXT);
    compare_text_writer(text, || o(this, news, body, text), |t| write_squad_numbers_news_text(this, news, body, t),
        || format!("write_squad_numbers_news_text(news {:#x}, body {})", news, body));
}

pub(crate) unsafe extern "thiscall" fn compare_send_euro_registration_news(this: usize, club: usize, comp_id: u32, step: u32) {
    original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, u32)>(IDX_SEND_EURO_REGISTRATION_NEWS)(this, club, comp_id, step)
}

/// Writes the text of the European registration news (type 0x19) into Text `text`. `this` is not read.
///
/// The headline (`body` 0), by the step (slot 2): "<club> to register players for" the qualifying phase (1, 0xa82d3c),
/// the next phase (2, 0xa82cf4) or the later stages (3, 0xa82cac), with the club link (0x7d5); any other step leaves
/// the text untouched. The body, with the club (short name and gender, link 0x7d5) and the competition (short name and
/// gender, link 0x7d0):
/// - step 1: the request to register at most the places (slot 4) for the qualifying phase (0xa834dc); when the
///   registration was made (slot 3) and the count (slot 6) is not negative, "<n> players were registered." (0xa834a8)
///   appended;
/// - step 2: `group_stage_line` and, when the registration was made, `group_stage_done_line` appended;
/// - step 3: by 25 − registered: from 2, two additional and two replacement players (0xa82dc4); 0, two additional
///   players (0xa82f34); 1, one additional and two replacement players (0xa82e7c); a negative difference falls to the
///   first; when the registration was made, "The registration list for this season has been finalised." (0xa82d88);
/// - any other step: the text untouched.
/// Each line goes to the global text buffer 0xde1f64 (`FN_LANGLIB_SPRINTF`, cdecl, the club's gender twice and the
/// competition's twice first), then `exe::text_set_string` or `exe::text_append_string`.
///
/// Called by the news text dispatcher (`NewsItem::write_text`, type 0x19).
/// Original: `SQUAD_MANAGER::write_euro_registration_news_text` (0x85b190, squad_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn write_euro_registration_news_text(_this: usize, news: usize, body: u32, text: usize) {
    let lang_sprintf: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_LANGLIB_SPRINTF);
    if body == 0 {
        let c = club_at(exe::newsitem_get_slot(news, 0) as i32 as isize);
        let format = match exe::newsitem_get_slot(news, 2) as u8 {
            1 => 0xa82d3c,
            2 => 0xa82cf4,
            3 => 0xa82cac,
            _ => return,
        };
        let g = c.short_gender_name() as i8 as i32;
        let name = c.addr() + club::SHORT_NAME;
        lang_sprintf(0xde1f64, format, g, g, name);
        exe::text_set_string(text, 0xde1f64 as *const u8);
        exe::text_add_link(text, name as *const u8, 0x7d5, c);
        return;
    }
    let r = read_euro_registration_news(news);
    let (cg, kg) = (r.club.short_gender_name() as i8 as i32, r.comp.short_gender_name() as i8 as i32);
    let (club_name, comp_name) = (r.club.addr() + club::SHORT_NAME, r.comp.short_name_addr());
    match r.step {
        1 => {
            covered!("cx15_7 qualifying phase request");
            lang_sprintf(0xde1f64, 0xa834dc, cg, cg, kg, kg, club_name, r.places as i32, comp_name);
        }
        2 => match group_stage_line(&r) {
            (format, None) => {
                lang_sprintf(0xde1f64, format, cg, cg, kg, kg, club_name, comp_name);
            }
            (format, Some(n)) => {
                lang_sprintf(0xde1f64, format, cg, cg, kg, kg, club_name, n, comp_name);
            }
        },
        3 => {
            let left = 25 - r.registered as i32;
            let format = if left >= 2 {
                0xa82dc4
            } else if left as u8 == 0 {
                0xa82f34
            } else if left as u8 == 1 {
                0xa82e7c
            } else {
                0xa82dc4
            };
            lang_sprintf(0xde1f64, format, cg, cg, kg, kg, club_name, comp_name);
        }
        _ => return,
    }
    exe::text_set_string(text, 0xde1f64 as *const u8);
    exe::text_add_link(text, club_name as *const u8, 0x7d5, r.club);
    exe::text_add_link(text, comp_name as *const u8, 0x7d0, r.comp);
    if r.made == 0 {
        return;
    }
    match r.step {
        1 => {
            if r.done < 0 {
                return;
            }
            lang_sprintf(0xde1f64, 0xa834a8, r.done as i32);
        }
        2 => group_stage_done_line(&r, lang_sprintf),
        _ => {
            lang_sprintf(0xde1f64, 0xa82d88);
        }
    }
    exe::text_append_string(text, 0xde1f64);
}

/// Comparer for `write_euro_registration_news_text`: side by side (`compare_text_writer`).
pub(crate) unsafe extern "thiscall" fn compare_write_euro_registration_news_text(this: usize, news: usize, body: u32, text: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_WRITE_EURO_REGISTRATION_NEWS_TEXT);
    compare_text_writer(text, || o(this, news, body, text), |t| write_euro_registration_news_text(this, news, body, t),
        || format!("write_euro_registration_news_text(news {:#x}, body {})", news, body));
}

/// The number of players of a club registered for Europe: the club's squad (`exe::database_collect_club_squad`, 50
/// people, cdecl) counted where the person is real (id below [`G_STAFF_COUNT`], signed), has a registration mark
/// (`squad_selected_for()`) and the mark has neither bit 3 nor bit 4 (0x18), in a byte.
pub(crate) unsafe fn euro_registered_count(club: usize) -> i8 {
    let mut squad = [0usize; 50];
    exe::database_collect_club_squad(club, squad.as_mut_ptr(), 0);
    let mut count = 0i8;
    for &p in squad.iter() {
        let s = Staff(p);
        if p != 0 && (read_i32(p) < read_i32(G_STAFF_COUNT)) && s.squad_selected_for() != 0 && s.squad_selected_for() & 0x18 == 0 {
            count = count.wrapping_add(1);
        }
    }
    count
}

/// Reads the slots of the registration news in the original's order (0 to 6): the club by index (slot 0) and the
/// competition record by id (slot 1, 0x6b-byte records from [`G_CLUB_COMP_TABLE`]).
pub(crate) unsafe fn read_euro_registration_news(news: usize) -> EuroRegistrationNews {
    let club = club_at(exe::newsitem_get_slot(news, 0) as i32 as isize);
    let comp = Competition(read_usize(G_CLUB_COMP_TABLE).wrapping_add((exe::newsitem_get_slot(news, 1) as usize).wrapping_mul(0x6b)));
    let step = exe::newsitem_get_slot(news, 2) as u8 as i8;
    let made = exe::newsitem_get_slot(news, 3);
    let places = exe::newsitem_get_slot(news, 4) as u8 as i8;
    let registered = exe::newsitem_get_slot(news, 5) as u8 as i8;
    let done = exe::newsitem_get_slot(news, 6) as u8 as i8;
    EuroRegistrationNews { club, comp, step, made, places, registered, done }
}

/// The body line of the second step (the first group stage of the Champions League, `KEY_CLUB_COMP_UEFA_EUROPEAN_CHAMPIONS_LEAGUE`,
/// or the first three rounds of the other cups) and its number: one more player (no number), or with players already
/// registered the difference of the places and the registered, otherwise the places.
pub(crate) unsafe fn group_stage_line(r: &EuroRegistrationNews) -> (usize, Option<i32>) {
    let champions_league = read_u32(r.comp.addr()) == read_u32(KEY_CLUB_COMP_UEFA_EUROPEAN_CHAMPIONS_LEAGUE);
    let left = r.places as i32 - r.registered as i32;
    // (one more, n more, n players): the Champions League's group stage, the other cups' first three rounds
    let formats = if champions_league { (0xa8340c, 0xa83360, 0xa832b8) } else { (0xa8321c, 0xa8316c, 0xa830c4) };
    if left == 1 {
        (formats.0, None)
    } else if r.registered != 0 {
        (formats.1, Some(left))
    } else {
        (formats.2, Some(r.places as i32))
    }
}

/// The closing line of the second step, when the registration was made (slot 3): none (0xa8309c), one more (0xa83074),
/// n more (0xa8303c) when players were already registered, n (0xa8300c) otherwise; a negative count gives an empty
/// line (the empty string 0xad9c64 copied into the buffer).
pub(crate) unsafe fn group_stage_done_line(r: &EuroRegistrationNews, lang_sprintf: unsafe extern "C" fn(usize, usize, ...) -> i32) {
    match r.done {
        0 => {
            lang_sprintf(0xde1f64, 0xa8309c);
        }
        1 => {
            lang_sprintf(0xde1f64, 0xa83074);
        }
        n if n < 0 => {
            covered!("cx15_7 registration count negative");
            write_u8(0xde1f64, 0); // strcpy of the empty string 0xad9c64
        }
        n => {
            lang_sprintf(0xde1f64, if r.registered != 0 { 0xa8303c } else { 0xa8300c }, n as i32);
        }
    }
}

/// The slots of the European registration news 0x19 (`send_euro_registration_news`) that its text reads.
pub(crate) struct EuroRegistrationNews {
    pub(crate) club: Club,
    pub(crate) comp: Competition,
    pub(crate) step: i8,
    /// Slot 3, a dword: whether the registration was made (the "registered" lines follow).
    pub(crate) made: u32,
    pub(crate) places: i8,
    pub(crate) registered: i8,
    /// Slot 6: how many players were registered (−1 or below: none counted).
    pub(crate) done: i8,
}
