use super::*;

/// Finds the person's contract with a club in the contract list (`this`, 80-byte records): the person has up to two
/// contract indices in the staff state table (79 bytes per person, +0 and +4) and the one whose club id (+4) matches
/// wins; if neither matches, retries with the linked B team when the club is the A team. Returns the contract record or
/// 0.
pub(crate) unsafe extern "thiscall" fn contract_with_club(this: usize, person: usize, club: usize) -> usize {
    if person == 0 || club == 0 {
        return 0;
    }
    let id = read_i32(person);
    if id >= read_i32(G_STAFF_COUNT) {
        return 0;
    }
    let e = read_usize(G_STAFF_STATE_TABLE).wrapping_add((id as usize).wrapping_mul(staff_state::SIZE));
    let i0 = read_i32(e);
    if i0 < 0 {
        return 0;
    }
    let base = read_usize(this);
    let r0 = base.wrapping_add((i0 as usize).wrapping_mul(80));
    if r0 == 0 {
        return 0;
    }
    let id_of = |q: usize| read_u32(q + 4);
    let id_club = read_u32(club);
    if id_of(r0) == id_club {
        return r0;
    }
    let i1 = read_i32(e + 4);
    let mut r1 = 0usize;
    if i1 >= 0 {
        r1 = base.wrapping_add((i1 as usize).wrapping_mul(80));
        if r1 != 0 && id_of(r1) == id_club {
            return r1;
        }
    }
    let mut target = club;
    let mut eh_a = person as u32; // the original reuses the argument’s slot
    let pc = exe::club_get_linked_b_team(club, &mut eh_a, 1);
    if pc != 0 && eh_a == 0 {
        target = pc;
    }
    let id_target = read_u32(target);
    if id_of(r0) == id_target {
        return r0;
    }
    if r1 != 0 && id_of(r1) == id_target {
        return r1;
    }
    0
}

/// Returns the low nibble of byte +0x4f of the contract between person `pessoa` and club `clube` (found by the contract
/// manager at [0xae1050]) minus 10 [inference: a contract type/level]. Null club or no contract: 0; national team (id
/// >= clubs - 2 x nations) or invalid person: the club pointer with its low byte cleared.
pub(crate) unsafe extern "C" fn contract_level(person: usize, club: usize) -> u32 {
    if club == 0 {
        return 0;
    }
    let limit = read_i32(G_CLUB_COUNT).wrapping_sub(2 * read_i32(G_NATION_COUNT));
    if read_i32(club) >= limit || read_i32(person) >= read_i32(G_STAFF_COUNT) {
        return club as u32 & !0xff;
    }
    let r = Contract(exe::contract_manager_get_contract_for_club(read_usize(G_CONTRACT_MANAGER), person, club));
    if r.is_null() {
        return 0;
    }
    ((r.squad_status() & 0xf) as u32).wrapping_sub(10)
}

/// Address of the 79-byte staff state record of person id in G_STAFF_STATE_TABLE (+0 = main contract index).
pub(crate) unsafe fn contract_manager_staff_state_record(id: usize) -> usize {
    read_usize(G_STAFF_STATE_TABLE).wrapping_add(id.wrapping_mul(staff_state::SIZE))
}

/// Copies a 0x50-byte contract record field by field from o to d like the original (dates via the date assign operator,
/// bit fields merged).
pub(crate) unsafe fn copy_contract(d: Contract, o: Contract) {
    for k in (0..0x1c).step_by(4) {
        write_usize(d.addr() + k, read_usize(o.addr() + k));
    }
    for k in 0x1c..0x21 {
        write_u8(d.addr() + k, read_u8(o.addr() + k));
    }
    d.set_release_fee(o.release_fee());
    let mut tmp = [0u8; 8];
    exe::date_operator_3d(d.addr() + contract::DATE_STARTED, (tmp.as_mut_ptr()) as usize, o.addr() + contract::DATE_STARTED);
    exe::date_operator_3d(d.addr() + contract::CONTRACT_EXPIRES, (tmp.as_mut_ptr()) as usize, o.addr() + contract::CONTRACT_EXPIRES);
    let s = o.contract_type();
    let cl = ((((s << 2) as i8 >> 2) as u8 ^ d.contract_type()) & 0x3f) ^ d.contract_type();
    let al = ((((s << 1) as i8 >> 1) as u8 ^ cl) & 0x40) ^ cl;
    d.set_contract_type(((al ^ s) & 0x7f) ^ s);
    d.set_previous_wage(o.previous_wage());
    d.set_squad_number(o.squad_number());
    d.set_club_appearances(((o.club_appearances() as u16)) as i16);
    for k in [0x3dusize, 0x3e, 0x3f] {
        write_u8(d.addr() + k, read_u8(o.addr() + k));
    }
    d.set_flags(((o.flags() as usize)) as u32);
    d.set_morale(((o.morale() as u8)) as i8);
    d.set_grievances(((o.grievances() as usize)) as u32);
    d.set_leaving_on_bosman(o.leaving_on_bosman());
    d.set_transfer_arranged_for(o.transfer_arranged_for());
    d.set_transfer_status(o.transfer_status());
    let s = o.squad_status();
    let a = ((d.squad_status() ^ s) & 0xf) ^ d.squad_status();
    d.set_squad_status(((a ^ s) & 0xf) ^ s);
}

/// Sets the contract type byte (+0x3d) from the job nibble (+0x4f >> 4): 1→75, 2→50, 3→40, 4/5/6/8→0, others untouched.
pub(crate) unsafe fn set_contract_type_from_job(c: Contract) {
    match c.squad_status() >> 4 {
        1 => c.set_happiness(0x4bu8 as i8),
        2 => c.set_happiness(0x32u8 as i8),
        3 => c.set_happiness(0x28u8 as i8),
        4 | 5 | 6 | 8 => c.set_happiness((0) as i8),
        _ => {}
    }
}

/// `CONTRACT_MANAGER::sign_contract(contract, job)` (no SEH), called by the transfer completion
/// (`exe::transfer_manager_move_player_to_club`), by the accepted offer (`complete_accepted_contract_offer`) and by the
/// staff screen: puts the person in the contract club, handles loans, and stores the contract with its value, payroll
/// and club change. A person without a club (`.club_job()`) outside a loan (`.contract_type()` = 5): added to the
/// contract club (`exe::database_add_staff_to_club` with today); on failure: 0. A new job outside a loan with no room
/// at the current club (`exe::database_club_has_room_for_job`): the cancelled-offer news
/// (`exe::contract_manager_post_offer_cancelled_no_space_news`) and 0. A human current club
/// (`exe::human_manager_is_human_club` with 1, 1): the scouts' lists (`FN_SCOUT_MANAGER_SYNC_SCOUT_LISTS`) and
/// `exe::training_manager_update_coach_assignments`. On a loan: a squad above 50, the cancelled-trial news
/// (`exe::contract_manager_post_trial_cancelled_news`) and 0; otherwise `exe::virtual_staff_remove_virtual_players`,
/// added with job 11, the end by the length (`exe::date_days_since` and `exe::date_add_days` from today), job 8 in the
/// high nibble of `.squad_status()`, the start today and `exe::staff_set_squad_flags`. The end is at least 4 weeks
/// after the start (`exe::date_add_weeks`); the end also goes to the person's `staff::DATE_EXPIRES_CLUB`. The place in
/// the array (+0 pointer, `contract_manager_fields::CONTRACT_CAPACITY` capacity,
/// `contract_manager_fields::CONTRACT_COUNT` count): the index from the 79-byte record; with a contract at the same
/// club, the old terms of `contract::SQUAD_NUMBER`..`contract::SQUAD_STATUS` stay (`contract::LEAVING_ON_BOSMAN` 0,
/// `contract::TRANSFER_ARRANGED_FOR` −1) and, in the nation of `KEY_NATION_PORTUGAL` for a non-EU player
/// (`exe::database_is_staff_eu_national`), when the person joined the club (`staff::DATE_JOINED_CLUB`) more than 100
/// weeks ago (today − 100 weeks, `exe::date_sub_weeks`), the second nationality (`staff::SECOND_NATION`) becomes that
/// nation's (with the 1st from `KEY_NATION_BRAZIL` or on a draw of 3); at another club, the type by the job,
/// `contract::LEAVING_ON_BOSMAN`/`contract::TRANSFER_ARRANGED_FOR`, `exe::staff_contract_reset_morale_state` and
/// `contract::CLUB_APPEARANCES` zeroed. Without a record: the first free slot (+0 = −1) gets the contract (type by the
/// job, `exe::staff_contract_reset_morale_state`), the record, the payroll (`exe::finance_update_wage_bill`) and 1;
/// otherwise at the end (grows by 100, realloc `exe::crt_realloc` or malloc `exe::crt_malloc`; without memory, box
/// 0x1637). Then: the value (`contract::WAGE`) in the person's `staff::WAGE`, the morale (+0x14,
/// `exe::staff_adjust_morale`) in type 2 with a player sheet, the payroll (`exe::finance_update_wage_bill`), and with a
/// new job the departure from the current club (`exe::database_remove_staff_from_club`) and the arrival at the contract
/// club (`exe::database_add_staff_to_club`); on failure: the box (0x1672, 0x167a) and 0.
/// Original: `CONTRACT_MANAGER::sign_contract` (0x4cf720, contract_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn sign_contract(this: usize, contract: usize, job: u32) -> u32 {
    let c = Contract(contract);
    let club = transfer_manager_club_by_id(c.club());
    let person = Staff(read_usize(G_STAFF_TABLE).wrapping_add(read_usize(c.addr()).wrapping_mul(staff::SIZE)));
    let loan = || c.contract_type() & 0x3f == 5;
    if person.club_job().is_null() && !loan() && exe::database_add_staff_to_club(club, person, job, G_CURRENT_DATE, 1, 0) == 0 {
        return 0;
    }
    if job as u8 != person.job_for_club() && !loan() && exe::database_club_has_room_for_job(person.club_job(), job, person) == 0 {
        exe::contract_manager_post_offer_cancelled_no_space_news(this, person, person.club_job());
        return 0;
    }
    if !person.club_job().is_null() && exe::human_manager_is_human_club(person.club_job(), 1, (1) as u32, (0) as u32, 0) != 0 {
        exe::scout_manager_sync_scout_lists(read_usize(G_SCOUT_MANAGER), person.club_job().manager().addr());
        exe::training_manager_update_coach_assignments(read_usize(G_TRAINING_MANAGER), person.club_job(), 0);
    }
    let mut tmp = [0u8; 8];
    let mut tmp2 = [0u8; 8];
    if loan() {
        covered!("cqg_1 loan");
        if ((exe::database_count_club_squad(club, 0, 0) as i8) as i32) + 1 > 0x32 {
            exe::contract_manager_post_trial_cancelled_news(this, person, club);
            return 0;
        }
        exe::virtual_staff_remove_virtual_players(read_usize(G_VIRTUAL_STAFF), transfer_manager_club_by_id(c.club()), 0);
        exe::database_add_staff_to_club(transfer_manager_club_by_id(c.club()), person, 0xb, G_CURRENT_DATE, 1, 0);
        let n = exe::date_days_since(c.addr() + contract::CONTRACT_EXPIRES, c.date_started() as u32, read_usize(c.addr() + contract::DATE_STARTED + 4) as u32);
        let end = exe::date_add_days(G_CURRENT_DATE, (tmp2.as_mut_ptr()) as usize, (n) as u32); // cqg1: the end by the duration
        exe::date_operator_3d(c.addr() + contract::CONTRACT_EXPIRES, (tmp.as_mut_ptr()) as usize, end);
        c.set_squad_status((c.squad_status() & 0xf) | 0x80);
        exe::date_operator_3d(c.addr() + contract::DATE_STARTED, (tmp.as_mut_ptr()) as usize, G_CURRENT_DATE);
        exe::staff_set_squad_flags(person, 1);
    }
    // the end at least 4 weeks after the start
    let (ini_dia, ini_ano) = ((c.date_started() as i16), c.date_started_year());
    let end_year = c.contract_expires_year() as u16;
    if ini_ano > end_year || (ini_ano == end_year && !(ini_dia < c.contract_expires())) {
        covered!("cqg_1 ends in 4 weeks");
        let p = exe::date_add_weeks(c.addr() + contract::DATE_STARTED, (tmp2.as_mut_ptr()) as *mut [u8; 8], 4); // cqg1: as 4 semanas
        exe::date_operator_3d(c.addr() + contract::CONTRACT_EXPIRES, (tmp.as_mut_ptr()) as usize, p);
    }
    exe::date_operator_3d(person.addr() + staff::DATE_EXPIRES_CLUB, (tmp.as_mut_ptr()) as usize, c.addr() + contract::CONTRACT_EXPIRES);
    let idx = read_usize(contract_manager_staff_state_record(read_usize(c.addr()))) as i32;
    if idx > -1 {
        let off = (idx as usize).wrapping_mul(0x50);
        let r = read_usize(this).wrapping_add(off);
        if read_usize(r + 4) == c.club() { // cqg1: the same club
            covered!("cqg_1 same club");
            let r = || read_usize(this).wrapping_add(off);
            c.set_squad_number(read_u8(r() + contract::SQUAD_NUMBER));
            for k in [0x3dusize, 0x3e, 0x3f, 0x44] {
                write_u8(c.addr() + k, read_u8(r() + k));
            }
            c.set_grievances(read_usize(r() + contract::GRIEVANCES) as u32);
            c.set_transfer_status(read_u8(r() + contract::TRANSFER_STATUS));
            c.set_leaving_on_bosman(0);
            c.set_transfer_arranged_for(u32::MAX as usize);
            let a = c.squad_status();
            c.set_squad_status(((read_u8(r() + contract::SQUAD_STATUS) ^ a) & 0xf) ^ a);
            let a = c.contract_type();
            c.set_contract_type(((((read_u8(r() + contract::CONTRACT_TYPE) << 1) as i8 >> 1) as u8 ^ a) & contract_type::RESERVE_SQUAD) ^ a);
            c.set_club_appearances(read_u16(r() + contract::CLUB_APPEARANCES) as i16);
            let nation = club.nation().addr();
            if nation != 0 && read_usize(nation) == read_usize(KEY_NATION_PORTUGAL) && exe::database_is_staff_eu_national(person, 0) == 0 {
                let p = exe::date_sub_weeks(G_CURRENT_DATE, (tmp2.as_mut_ptr()) as *mut [u8; 8], 0x64);
                let (day, year) = (read_i16(p), read_u16(p + cm_date::YEAR));
                let after = year > person.date_joined_club_year() || (year == person.date_joined_club_year() && day > (person.date_joined_club() as i16));
                if after {
                    let first = person.nation();
                    if (!first.is_null() && read_usize(first.addr()) == read_usize(KEY_NATION_BRAZIL)) || exe::utils_random(3) == 0 {
                        person.set_second_nation(Nation(read_usize(G_NATION_TABLE).wrapping_add(read_usize(KEY_NATION_PORTUGAL).wrapping_mul(nation::SIZE))));
                    }
                }
            }
        } else {
            set_contract_type_from_job(c);
            c.set_transfer_arranged_for(u32::MAX as usize);
            c.set_leaving_on_bosman(0);
            exe::staff_contract_reset_morale_state(c, person, transfer_manager_club_by_id(c.club()));
            c.set_club_appearances((0) as i16);
        }
        copy_contract(Contract(read_usize(this).wrapping_add(off)), c);
    } else {
        let count = read_usize(this + contract_manager_fields::CONTRACT_COUNT) as i32;
        let mut i = 0i32;
        while i < count {
            let r = read_usize(this).wrapping_add((i as usize).wrapping_mul(0x50));
            if read_usize(r) as i32 == -1 { // cqg1: the free place
                covered!("cqg_1 free slot");
                set_contract_type_from_job(c);
                c.set_leaving_on_bosman(0);
                c.set_transfer_arranged_for(u32::MAX as usize);
                exe::staff_contract_reset_morale_state(c, person, transfer_manager_club_by_id(c.club()));
                copy_contract(Contract(r), c);
                write_usize(contract_manager_staff_state_record(read_usize(r)), i as u32 as usize);
                let f = exe::financetable_get_club_finance(read_usize(G_FINANCE_TABLE), transfer_manager_club_by_id(c.club()));
                if f != 0 {
                    exe::finance_update_wage_bill(f);
                }
                return 1;
            }
            i += 1;
        }
        if count >= read_usize(this + contract_manager_fields::CONTRACT_CAPACITY) as i32 {
            let cap = (read_usize(this + contract_manager_fields::CONTRACT_CAPACITY) as u32).wrapping_add(0x64);
            write_usize(this + contract_manager_fields::CONTRACT_CAPACITY, cap as usize);
            let p = if read_usize(this) == 0 { exe::crt_malloc(cap.wrapping_mul(0x50)) } else { exe::crt_realloc(read_usize(this), cap.wrapping_mul(0x50)) };
            write_usize(this, p);
            if p == 0 {
                show_error_at(0x9a8190, 0x1637);
            }
        }
        set_contract_type_from_job(c);
        c.set_leaving_on_bosman(0);
        c.set_transfer_arranged_for(u32::MAX as usize);
        exe::staff_contract_reset_morale_state(c, person, transfer_manager_club_by_id(c.club()));
        c.set_club_appearances((0) as i16);
        write_usize(contract_manager_staff_state_record(read_usize(c.addr())), read_usize(this + contract_manager_fields::CONTRACT_COUNT));
        let n = read_usize(this + contract_manager_fields::CONTRACT_COUNT);
        let r = read_usize(this).wrapping_add(n.wrapping_mul(0x50));
        write_usize(this + contract_manager_fields::CONTRACT_COUNT, n.wrapping_add(1));
        copy_contract(Contract(r), c);
    }
    covered!("cqg_1 value on the person");
    person.set_wage(c.wage() as usize); // cqg1: the contract value in the person
    if c.contract_type() & 0x3f == 2 && !person.player().is_null() {
        exe::staff_adjust_morale(person, 0x14, 0);
    }
    let f = exe::financetable_get_club_finance(read_usize(G_FINANCE_TABLE), transfer_manager_club_by_id(c.club()));
    if f != 0 {
        exe::finance_update_wage_bill(f);
    }
    if job as u8 == person.job_for_club() {
        return 1;
    }
    if exe::database_remove_staff_from_club(person.club_job(), person, 0, 1, 0) == 0 {
        show_error_at(0x9a8190, 0x1672);
        return 0;
    }
    if exe::database_add_staff_to_club(transfer_manager_club_by_id(c.club()), person, job, person.addr() + staff::DATE_JOINED_CLUB, 1, 0) != 0 {
        return 1;
    }
    show_error_at(0x9a8190, 0x167a);
    0
}

/// Multiplies the three contract bonuses (+0x10, +0x14, +0x18) that are not -1 by f, truncated.
pub(crate) unsafe fn scale_contract_bonuses(c: Contract, f: f64) {
    for k in 0..3 {
        let a = c.addr() + contract::GOAL_BONUS + 4 * k;
        let v = read_i32(a);
        if v > -1 {
            write_u32(a, ftol(v as f64 * f) as u32);
        }
    }
}

/// `contract_manager_offer_contract(person, club_arg, out, slot, factor, mode)` (SEH frame for the local STAFF_CONTRACT
/// without a destructor; x87): the contract the club offers: the desired contract × factor, the minimum release fee,
/// the cap, the end date by age, the total by age and the value capped; returns the terms or makes the offer
/// (`exe::contract_manager_add_contract_offer`). Without a club, the club of the person's contract (the 79-byte record
/// in `G_STAFF_STATE_TABLE` → the 0x50-byte contract in `[[G_CONTRACT_MANAGER]]`, kept in `G_CONTRACT_LOOKUP_RESULT`);
/// none: 0. A national side (`exe::database_is_national_team`), a person retiring or retired
/// (`staff_state_status_flags::RETIREMENT_STATE`, bits 0x30 of `staff_state::STATUS_FLAGS` of the record), the club
/// itself outside types 11..15 (`exe::database_is_player_job` of `.job_for_club()`) with the club's list at 2 or
/// without staff (`club::MANAGER`) and manageable (`exe::club_can_be_managed`), a human club
/// (`exe::human_manager_is_human_club`) or a future transfer (`exe::transfer_manager_get_future_transfer`): 0. The
/// desired contract (`exe::staff_contract_set_to_desired_contract` into the local, with the status
/// `exe::shortlist_manager_get_squad_status_for_club`; a 3 with a current reputation (`.current_reputation()` of the
/// sheet) above 5250 becomes 2); a return equal to `rdata::F64_0`: 0. The wage (`contract::UNKNOWN`) and the value
/// (`contract::WAGE`) × factor. With a signing-on fee (`contract::MINIMUM_FEE_RC`): the minimum release fee
/// (`contract::RELEASE_FEE`) by the value of the slot's offer (`exe::transfer_offer_get_weighted_value`: in bands of 50
/// thousand, 1 million and 5 million) or 50 thousand without an offer (100 thousand below the 1st band); without a
/// signing-on fee, with `contract::RELEGATION_RC` or `contract::NON_PROMOTION_RC`, 50 thousand. The cap: the club's
/// maximum wage (`exe::finance_get_max_wage`, with the job from the high nibble of `contract::SQUAD_STATUS`) × (factor
/// + 1) × 0.5 for status 11, otherwise the staff one (`exe::finance_get_max_staff_wage`). The current contract with the
/// club (`exe::contract_manager_get_contract_for_club`). A player (`.player()`): the age in days
/// (`exe::date_days_since`) × k minus the sheet's weight (type 0x14 (`.goalkeeper()`) fixed, otherwise `.stamina()`,
/// `.natural_fitness()` and the person's `.professionalism()`): above `rdata::F64_34` (or a current contract with
/// nibble 6) the end next year (value × `rdata::F64_1_1`; bonus × `rdata::F64_1_25`); above `rdata::F64_31`, in 2 years
/// (bonus × `rdata::F64_1_3`); above `rdata::F64_29` with the club's reputation (`club::REPUTATION`) above the sheet's
/// (`.world_reputation()`) × `rdata::F64_1_2`, the year by age (bonus × `rdata::F64_1_5`). A value above 10 thousand
/// and an age above `rdata::F64_30`: the total (weeks to the end × value) against ability and age (pow `game_pow`):
/// reduces the value for each 52 weeks fewer or lowers the cap to total / weeks. A current contract that ends later: 0;
/// an injury (`FN_INJURY_GET_PLAYER_INJURY`) above 70 days (`injury_entry::DAYS_LEFT`) with `G_INJURY`: 0. With
/// `G_FIFA_TRANSFER_RULES_IN_FORCE` = 1, at most 5 years. A value above the cap × `rdata::F64_1_4`: 0; above the cap:
/// the wage and the bonuses × value / max(cap, 1) and the value = cap. The grievances cleared
/// (`exe::staff_contract_clear_all_grievances`). With `out`: copies the contract and 1; otherwise, in mode 2, or with a
/// current contract in mode 1 that ends after `G_CONTRACT_DATE_PLUS_365_DAYS` + 150 days (`exe::date_add_days`), the
/// offer (`exe::contract_manager_add_contract_offer`); 1.
/// Original: `contract_manager_offer_contract` (0x4cda70, contract_manager.cpp, thiscall, ret 0x1c).
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe extern "thiscall" fn contract_manager_offer_contract(this: usize, person: usize, club_arg: usize, out: usize, slot: i32, factor: f64, mode: u32) -> u32 {
    let out = Contract(out);
    let person = Staff(person);
    let injury: unsafe extern "thiscall" fn(usize, usize) -> usize = core::mem::transmute(FN_INJURY_GET_PLAYER_INJURY);

    // the local STAFF_CONTRACT (0x50 bytes; the original has it at [esp+0x38])
    let mut local = [0u32; 0x14];
    let c = local.as_mut_ptr() as usize;
    exe::new_staff_contract(c);
    let mut club = club_arg;
    if club == 0 {
        let k = if person.is_null() {
            0
        } else if (read_usize(person.addr()) as i32) < read_i32(G_STAFF_COUNT) {
            let idx = read_i32(read_usize(G_STAFF_STATE_TABLE).wrapping_add(read_usize(person.addr()).wrapping_mul(staff_state::SIZE)));
            if idx < 0 { 0 } else { (idx as usize).wrapping_mul(0x50).wrapping_add(read_usize(read_usize(G_CONTRACT_MANAGER))) }
        } else {
            0
        };
        write_u32(G_CONTRACT_LOOKUP_RESULT, k as u32);
        if k == 0 {
            return 0;
        }
        club = read_usize(G_CLUB_TABLE).wrapping_add(read_usize(k + 4).wrapping_mul(club::SIZE));
        if club == 0 {
            return 0;
        }
    }
    if exe::database_is_national_team(club) != 0 {
        return 0;
    }
    if read_u8(read_usize(G_STAFF_STATE_TABLE).wrapping_add(read_usize(person.addr()).wrapping_mul(staff_state::SIZE)) + staff_state::STATUS_FLAGS) & staff_state_status_flags::RETIREMENT_STATE != 0 {
        return 0;
    }
    if exe::database_is_player_job(person.job_for_club() as i8) == 0 && club == person.club_job().addr() {
        let list = read_usize(read_usize(read_usize(G_TRANSFER_MANAGER) + transfer_manager_fields::SHORTLIST_MANAGER) + shortlist_manager_fields::CLUB_SHORTLISTS);
        if read_u8(list.wrapping_add(read_usize(club).wrapping_mul(9)) + 4) == 2 || (read_usize(club + club::MANAGER) == 0 && exe::club_can_be_managed(club) != 0) {
            return 0;
        }
    }
    if exe::human_manager_is_human_club(club, 0, (1) as u8 as u32, 0 as u32, 0) != 0 {
        return 0;
    }
    if exe::transfer_manager_get_future_transfer(read_usize(G_TRANSFER_MANAGER), person, 0 as u32) != 0 {
        return 0;
    }
    write_u32(c + contract::CLUB, read_usize(club) as u32);
    let mut offer = 0usize;
    if slot != -1 {
        let p = exe::transfer_manager_get_offer_slot(read_usize(G_TRANSFER_MANAGER), slot);
        if p != 0 {
            offer = read_usize(p);
        }
    }
    let mut job: u8 = 0;
    let mut est = exe::shortlist_manager_get_squad_status_for_club(read_usize(read_usize(G_TRANSFER_MANAGER) + transfer_manager_fields::SHORTLIST_MANAGER), person, club, (&mut job) as *mut u8 as usize);
    if est == 3 && person.player().current_reputation() > 0x1482 {
        est = 2;
    }
    // simplification: the status and the job go in dwords with the high bytes of stack leftovers in the original; 0x85fc50 and
    // 0x597db0 leem o byte
    let r = exe::staff_contract_set_to_desired_contract(c, person, club, slot, est as u32, job as u32, 0, 0);
    if r as f64 == read_f64(rdata::F64_0) {
        return 0;
    }
    write_u32(c + contract::UNKNOWN, ftol(read_i32(c + contract::UNKNOWN) as f64 * factor) as u32);
    write_u32(c + contract::WAGE, ftol(read_i32(c + contract::WAGE) as f64 * factor) as u32);
    if read_u8(c + contract::MINIMUM_FEE_RC) != 0 {
        let mut floor: i32 = 0;
        if offer != 0 {
            let v = exe::transfer_offer_get_weighted_value(offer, 0, 0, 0, 0, 1);
            if v > 0x4c4b40 {
                floor = ftol((v - 0x4c4b40) as f64 * read_f64(rdata::F64_1_25) + read_f64(rdata::F64_8425000));
            } else if v > 0xf4240 {
                floor = ftol((v - 0xf4240) as f64 * read_f64(rdata::F64_1_5) + read_f64(rdata::F64_2425000));
            } else if v > 0xc350 {
                floor = ftol((v - 0xc350) as f64 * read_f64(rdata::F64_2_5) + read_f64(rdata::F64_100000));
            } else if read_i32(c + contract::RELEASE_FEE) < 0x186a0 {
                floor = 0x186a0;
            }
        } else if read_i32(c + contract::RELEASE_FEE) < 0xc350 {
            floor = 0xc350;
        }
        if read_i32(c + contract::RELEASE_FEE) < floor {
            write_u32(c + contract::RELEASE_FEE, floor as u32);
        }
    } else if (read_u8(c + contract::RELEGATION_RC) != 0 || read_u8(c + contract::NON_PROMOTION_RC) != 0) && read_i32(c + contract::RELEASE_FEE) < 0xc350 {
        write_u32(c + contract::RELEASE_FEE, 0xc350);
    }
    let mut ceiling: f64 = if job == 0xb {
        let nibble = (read_u8(c + contract::SQUAD_STATUS) >> 4) as u32;
        let f = exe::financetable_get_club_finance(read_usize(G_FINANCE_TABLE), club);
        let m = exe::finance_get_max_wage(f, person, nibble);
        (factor + read_f64(rdata::F64_1)) * read_f64(rdata::F64_0_5) * m as f64 // cqf3: the cap of status 11;
    } else {
        let f = exe::financetable_get_club_finance(read_usize(G_FINANCE_TABLE), club);
        exe::finance_get_max_staff_wage(f, job as i8) as f64
    };
    let current = Contract(exe::contract_manager_get_contract_for_club(this, person, club));
    let mut year = read_i16(G_CURRENT_DATE_YEAR) as u16;
    let sheet = person.player();
    if !sheet.is_null() {
        let days = exe::date_days_since(G_CURRENT_DATE, read_usize(person.addr() + staff::DATE_OF_BIRTH) as u32, person.date_of_birth_leap_year() as u32);
        let mut x = days as f64 * read_f64(rdata::F64_0_002739726027);
        if (sheet.goalkeeper() as u8) == 0x14 {
            x -= read_f64(rdata::F64_2);
        } else {
            let s = (sheet.stamina() as u8) as i8 as i32 + (sheet.natural_fitness() as u8) as i8 as i32 + (person.professionalism() as u8) as i8 as i32;
            x -= (s as f64 * read_f64(rdata::F64_0_3333333333) - read_f64(rdata::F64_15)) * read_f64(rdata::F64_0_4);
        }
        let end = |c: usize| read_u16(c + contract::CONTRACT_EXPIRES_YEAR) as u32;
        if x > read_f64(rdata::F64_34) || (!current.is_null() && current.squad_status() & 0xf0 == 0x60) {
            if end(c) > year as u32 + 1 {
                covered!("cqf_3 ends next year");
                write_u16(c + contract::CONTRACT_EXPIRES_YEAR, year.wrapping_add(1)); // cqf3: the end next year
                write_u32(c + contract::WAGE, ftol(read_i32(c + contract::WAGE) as f64 * read_f64(rdata::F64_1_1)) as u32);
            }
            scale_contract_bonuses(Contract(c), read_f64(rdata::F64_1_25));
        } else if x > read_f64(rdata::F64_31) {
            if end(c) > year as u32 + 2 {
                write_u16(c + contract::CONTRACT_EXPIRES_YEAR, year.wrapping_add(2));
                write_u32(c + contract::WAGE, ftol(read_i32(c + contract::WAGE) as f64 * read_f64(rdata::F64_1_1)) as u32);
            }
            scale_contract_bonuses(Contract(c), read_f64(rdata::F64_1_3));
        } else if x > read_f64(rdata::F64_29) && read_i16(club + club::REPUTATION) as f64 > sheet.world_reputation() as f64 * read_f64(rdata::F64_1_2) {
            let k = ftol(x + read_f64(rdata::F64_0_5)) as i8;
            if end(c) as i32 > (year as i32 - k as i32) + 0x22 {
                write_u16(c + contract::CONTRACT_EXPIRES_YEAR, year.wrapping_sub(k as i16 as u16).wrapping_add(0x22));
                write_u32(c + contract::WAGE, ftol(read_i32(c + contract::WAGE) as f64 * read_f64(rdata::F64_1_1)) as u32);
            }
            scale_contract_bonuses(Contract(c), read_f64(rdata::F64_1_5));
        }
        if read_i32(c + contract::WAGE) > 0x2710 && x > read_f64(rdata::F64_30) {
            let days_end = exe::date_days_since(c + contract::CONTRACT_EXPIRES, read_usize(G_CURRENT_DATE) as u32, read_usize(G_CURRENT_DATE_LEAP) as u32);
            let mut weeks = days_end / 7;
            let mut total = weeks.wrapping_mul(read_i32(c + contract::WAGE));
            let mut a = game_pow(sheet.current_reputation() as f64, read_f64(rdata::F64_2)) * read_f64(rdata::F64_0_0001333333333);
            if !(a < read_f64(rdata::F64_8000)) {
                a = 8000.0;
            }
            let mut b = game_pow(x - read_f64(rdata::F64_30), read_f64(rdata::F64_2));
            if !(b > read_f64(rdata::F64_1)) {
                b = 1.0;
            }
            let limit = ftol(game_pow(a, read_f64(rdata::F64_2)) / b);
            let reduces = (limit as f64 * read_f64(rdata::F64_1_5)) < total as f64;
            let mut done = false;
            if reduces {
                while weeks > 0x68 {
                    weeks -= 0x34;
                    write_u32(c + contract::WAGE, ftol(read_i32(c + contract::WAGE) as f64 * read_f64(rdata::F64_1_1)) as u32);
                    total = weeks.wrapping_mul(read_i32(c + contract::WAGE));
                    if limit >= total {
                        done = true;
                        break;
                    }
                }
            }
            if !done && total > limit {
                let q = limit / weeks;
                if (q as f64) < ceiling {
                    covered!("cqf_3 cap by total");
                    ceiling = q as f64; // cqf3: the cap by the total
                }
            }
        }
        year = read_i16(G_CURRENT_DATE_YEAR) as u16;
    }
    if !current.is_null() {
        if (current.contract_expires_year() as u16) >= read_u16(c + contract::CONTRACT_EXPIRES_YEAR) {
            return 0;
        }
        if read_usize(G_INJURY) != 0 {
            let l = injury(read_usize(G_INJURY), person.addr());
            if l != 0 && read_i16(injury(read_usize(G_INJURY), person.addr()) + injury_entry::DAYS_LEFT) > 0x46 {
                return 0;
            }
            year = read_i16(G_CURRENT_DATE_YEAR) as u16;
        }
    }
    if read_u8(G_FIFA_TRANSFER_RULES_IN_FORCE) == 1 && read_u16(c + contract::CONTRACT_EXPIRES_YEAR) as u32 > year as u32 + 5 {
        write_u16(c + contract::CONTRACT_EXPIRES_YEAR, year.wrapping_add(5));
    }
    let w = read_i32(c + contract::WAGE) as f64;
    if w > ceiling * read_f64(rdata::F64_1_4) {
        return 0;
    }
    if w > ceiling {
        covered!("cqf_3 above the cap");
        let den = if read_f64(rdata::F64_1) > ceiling { read_f64(rdata::F64_1) } else { ceiling };
        let ratio = w / den;
        write_u32(c + contract::UNKNOWN, ftol(read_i32(c + contract::UNKNOWN) as f64 * ratio) as u32);
        scale_contract_bonuses(Contract(c), ratio);
        write_u32(c + contract::WAGE, ftol(ceiling) as u32); // cqf3: the value at the cap
    }
    exe::staff_contract_clear_all_grievances(c, 0);
    if !out.is_null() {
        for k in (0..0x20).step_by(4) {
            write_u32(out.addr() + k, read_usize(c + k) as u32);
        }
        out.set_manager_job_rc(read_u8(c + contract::MANAGER_JOB_RC));
        out.set_release_fee((read_usize(c + contract::RELEASE_FEE) as u32) as usize);
        let mut tmp = [0u8; 8];
        exe::date_operator_3d(out.addr() + contract::DATE_STARTED, (tmp.as_mut_ptr()) as *mut u8 as usize, c + contract::DATE_STARTED);
        exe::date_operator_3d(out.addr() + contract::CONTRACT_EXPIRES, (tmp.as_mut_ptr()) as *mut u8 as usize, c + contract::CONTRACT_EXPIRES);
        // +0x35 by the original’s bit fields: 6 bits, 1 bit and 1 bit
        let cl = read_u8(c + contract::CONTRACT_TYPE);
        let dl = out.contract_type();
        let al = ((((cl << 2) as i8 >> 2) as u8 ^ dl) & 0x3f) ^ dl;
        let d2 = (((((cl << 1) as i8 >> 1) as u8 ^ al) & 0xc0) ^ cl ^ al) & 0x7f;
        out.set_previous_wage((read_usize(c + contract::PREVIOUS_WAGE) as u32) as usize);
        out.set_contract_type(d2 ^ cl);
        out.set_squad_number(read_u8(c + contract::SQUAD_NUMBER));
        out.set_club_appearances((read_i16(c + contract::CLUB_APPEARANCES) as u16) as i16);
        for k in [0x3dusize, 0x3e, 0x3f] {
            write_u8(out.addr() + k, read_u8(c + k));
        }
        out.set_flags(read_usize(c + contract::FLAGS) as u32);
        out.set_morale(read_u8(c + contract::MORALE) as i8);
        out.set_grievances(read_usize(c + contract::GRIEVANCES) as u32);
        out.set_leaving_on_bosman(read_u8(c + contract::LEAVING_ON_BOSMAN));
        out.set_transfer_arranged_for((read_usize(c + contract::TRANSFER_ARRANGED_FOR) as u32) as usize);
        out.set_transfer_status(read_u8(c + contract::TRANSFER_STATUS));
        out.set_squad_status(read_u8(c + contract::SQUAD_STATUS));
        return 1;
    }
    let mode = mode as u8;
    let enviar = if mode == 2 {
        true
    } else if current.is_null() || mode != 1 {
        false
    } else {
        let mut d = [0u8; 8];
        let p = exe::date_add_days(G_CONTRACT_DATE_PLUS_365_DAYS, (d.as_mut_ptr()) as *mut u8 as usize, 0x96);
        let (day, ano_d) = (read_i16(p), read_u16(p + cm_date::YEAR));
        let year_a = current.contract_expires_year() as u16;
        ano_d < year_a || (ano_d == year_a && day < current.contract_expires())
    };
    if enviar {
        // simplification: the role (+0x3d) goes in a dword with high bytes left over from edx in the original; 0x4cc490 reads the byte
        exe::contract_manager_add_contract_offer(this, (c) as usize as *mut u8, (slot) as i32 as usize, (u32::MAX) as u32 as usize, person.job_for_club() as u32, 0, 1, 0);
    }
    1
}

/// Adds delta to a signed byte (contract happiness +0x3d or morale +0x44) clamped to -100..100 like the original.
pub(crate) unsafe fn add_clamped_100(a: usize, delta: i32) {
    let v = read_i8(a);
    let s = v as i32 + delta;
    write_i8(a, if s > 100 { 100 } else if s < -100 { -100 } else { v.wrapping_add(delta as i8) });
}

/// Returns (this side's club, other club) of a match from +0x1c home / +0x20 away.
pub(crate) unsafe fn match_clubs_by_side(game: Fixture, side: usize) -> (usize, usize) {
    if side == 0 { (game.home_club().addr(), game.away_club().addr()) } else { (game.away_club().addr(), game.home_club().addr()) }
}

/// True when match byte +0x3a = 1 and the other club's reputation (+0x80) is below max(own rep × constant, own rep +
/// 1500): that side is skipped.
pub(crate) unsafe fn skip_side_by_reputation(game: Fixture, side: usize) -> bool {
    if (game.category() as i8) != 1 {
        return false;
    }
    let (meu, outro) = match_clubs_by_side(game, side);
    let r = read_i16(meu + club::REPUTATION) as i32;
    let x = r as f64 * read_f64(rdata::F64_1_25);
    let y = (r + 0x5dc) as f64;
    let m = if x > y { x } else { y };
    m > read_i16(outro + club::REPUTATION) as f64
}

/// Person (0x6e-byte record in G_STAFF_TABLE) of a match summary slot, or None when the original skips the slot (id -1
/// or out of range).
pub(crate) unsafe fn staff_of_summary_slot(slot: usize) -> Option<usize> {
    let id = read_i32(slot);
    if id == -1 || read_i32(slot + 4) == -1 {
        return None;
    }
    let p = read_usize(G_STAFF_TABLE).wrapping_add((id as usize).wrapping_mul(staff::SIZE));
    if p != 0 && read_i32(p) >= read_i32(G_STAFF_COUNT) {
        return None;
    }
    Some(p)
}

/// The three contract bonuses paid for a summary slot (Finance::pay_bonuses `0x599960`).
///
/// `+0x21` × `+0x10`, `+0x27` × `+0x14` and, with the summary word = 1 and `+0x22`, `+0x27` × `+0x18` (the original
/// routine uses `+0x27` again); each only when the byte and the value are positive.
///
/// No bonus in a friendly (`0x5c6710`), in a match of competition [`0x9cf684`] or for contract types 5 and 6.
pub(crate) unsafe fn match_bonuses_for_slot(game: Fixture, contract: Contract, slot: usize, word: i16) -> [Option<i32>; 3] {
    let slot = MatchRecordRow(slot);
    let comp = game.competition();
    if !comp.is_null() && (exe::friendly_is_friendly_competition(read_usize(G_FRIENDLY), comp) != 0 || read_usize(game.addr()) == read_usize(KEY_CLUB_COMP_RESERVE)) {
        return [None; 3];
    }
    let kind = contract.contract_type() & 0x3f;
    if kind == 6 || kind == 5 {
        return [None; 3];
    }
    let g = slot.goals() as i32;
    let a = slot.assists() as i32;
    let um = (g != 0 && contract.goal_bonus() > 0).then(|| g.wrapping_mul(contract.goal_bonus()));
    let two = (a != 0 && contract.assist_bonus() > 0).then(|| a.wrapping_mul(contract.assist_bonus()));
    let three = (word == 1 && slot.goals_conceded() != 0 && contract.clean_sheet_bonus() > 0).then(|| a.wrapping_mul(contract.clean_sheet_bonus()));
    [um, two, three]
}

/// `CONTRACT_MANAGER::update_after_match(game, summary)`, called by the closing of the day's match (`close_day_match`):
/// after each match, contract bonuses, happiness by minutes played, morale by a draw and by the result, and the
/// development and happiness of those left out. With the match's `.home_side_mark()` and `.away_side_mark()`, the
/// winner by the score (`.home_goals_extra_time()`/`.away_goals_extra_time()`; with `.home_goals_extra_time()` = −1,
/// `.home_goals()`/`.away_goals()`) and a copy of the 50 squad slots (`club::SQUAD`) of each club. First, per side
/// (club B of the partner `exe::club_get_linked_b_team` and the side skipped by reputation are left out), the 20 slots
/// of the summary (`match_stats_record::HOME_LINEUP` + side × 0x625, `match_record_row::SIZE` bytes): outside national
/// sides, the contract with the club (`exe::contract_manager_get_contract_for_club`) pays the bonuses
/// (match_bonuses_for_slot); the minutes (`.minute_off()` for starters, 90 without a value; 90 − `.minute_on()` for
/// substitutes) change the happiness (`contract::HAPPINESS`, minutes × 10 / 90, held at 50 below 50) or, for national
/// sides, the +9 of the 79-byte record; outside national sides and friendlies, the substitutes and the starters with
/// little playing time draw (2 × draw(30)) against the minutes: the happiness drops 4, `contract::UNHAPPY_FLAG` counts
/// and the morale drops (`exe::contract_manager_lower_match_morale`); otherwise `contract::MATCHES_LEFT_OUT` counts
/// (with 5 or more, outside the human club, squad mark 1 in `exe::staff_set_squad_flags`) and the morale rises
/// (`exe::contract_manager_raise_match_morale`). The winner (and the loser) draws (21 − `staff::AMBITION`) below 4 for
/// +3 (−3) on morale `contract::MORALE`; the person leaves the squad copy. Then, those left in the copy (with a player
/// sheet, a contract, without suspension `exe::discipline_is_player_banned`, injury
/// `exe::injury_get_player_injury_status`, national duty `exe::nationalteams_get_international_duty_club` or loan)
/// develop (`exe::update_player_reputation_after_match` with the average rating of `G_PLAYER_STATS`,
/// `player_stats_fields::RATING_SUM` / `player_stats_fields::RATED_COUNT` or `rdata::F64_6_8` with no rating, − 0.05
/// `rdata::F64_0_05`), `contract::UNHAPPY_FLAG` counts and, from 8 (14 with a partner), outside the human club and the
/// partner, they leave the first team (`exe::contract_manager_get_squad_placement` 2 or 4 →
/// `exe::contract_manager_toggle_squad_placement`); the happiness drops 8 and the morale drops.
/// Original: `CONTRACT_MANAGER::update_after_match` (0x4ca6d0, contract_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn update_after_match(this: usize, game: usize, summary: usize) {
    let game = Fixture(game);
    if (game.home_side_mark() as i8) == 0 || game.away_side_mark() == 0 {
        return;
    }
    // the original sets ecx = this before 0x4cb0a0 (stdcall in the Rust copy): thiscall with 3 on the stack serves both
    let (c47, c48) = (game.home_goals_extra_time(), game.away_goals_extra_time());
    let (a, b) = if c47 == -1 { (game.home_goals(), game.away_goals()) } else { (c47, c48) };
    let won = [(a > b) as u32, (a < b) as u32];
    let mut list = [[0usize; 50]; 2];
    for (side, l) in list.iter_mut().enumerate() {
        let c = match_clubs_by_side(game, side).0;
        core::ptr::copy_nonoverlapping((c + club::SQUAD) as *const usize, l.as_mut_ptr(), 50);
    }
    let mut eh_a = 0u32;
    for side in 0..2usize {
        let club = match_clubs_by_side(game, side).0;
        if exe::club_get_linked_b_team(club, &mut eh_a, 1) != 0 && eh_a == 0 {
            continue;
        }
        if skip_side_by_reputation(game, side) {
            continue;
        }
        let fin = exe::financetable_get_club_finance(read_usize(G_FINANCE_TABLE), club);
        let base = summary + side * 0x625;
        for k in 0..20usize {
            let slot = MatchRecordRow(base + match_stats_record::HOME_LINEUP + k * match_record_row::SIZE);
            let Some(person) = staff_of_summary_slot(slot.addr()) else { continue };
            let contract = if exe::database_is_national_team(club) != 0 {
                0
            } else {
                let c = exe::contract_manager_get_contract_for_club(this, person, club);
                if c == 0 {
                    continue;
                }
                for v in match_bonuses_for_slot(game, Contract(c), slot.addr(), read_i16(base + 0x154 + 2 * k)).into_iter().flatten() {
                    exe::finance_pay_bonuses(fin, v);
                }
                c
            };
            let minutos: i8 = if k < 11 {
                let v = slot.minute_off();
                if v > -1 { v } else { 0x5a }
            } else {
                let v = slot.minute_on();
                if v <= -1 {
                    0
                } else {
                    let e = 0x5a - v as i32;
                    if e <= 0 { 0 } else { e as i8 }
                }
            };
            if k < 11 || slot.minute_on() != -1 {
                let q = ((minutos as i32 * 10) / 90) as i8;
                if exe::database_is_national_team(club) != 0 {
                    let r = read_usize(G_STAFF_STATE_TABLE).wrapping_add(read_usize(person).wrapping_mul(staff_state::SIZE)) + 9;
                    write_i8(r, read_i8(r).wrapping_add(q));
                    if read_i8(r) > 100 {
                        write_i8(r, 100);
                    }
                } else {
                    let al = read_i8(contract + contract::HAPPINESS);
                    let s = al as i32 + q as i32;
                    write_i8(contract + contract::HAPPINESS, if al > 0x32 {
                        if s > 100 { 100 } else if s < -100 { -100 } else { al.wrapping_add(q) }
                    } else if s > 0x32 {
                        0x32
                    } else {
                        let v = al.wrapping_add(q);
                        if v > 100 { 100 } else if v < -100 { -100 } else { v }
                    });
                }
            }
            if exe::database_is_national_team(club) == 0 && (read_i32(game.addr()) < 0 || exe::friendly_is_friendly_competition(read_usize(G_FRIENDLY), game.competition()) == 0) {
                let testa = k >= 11 || !(minutos > 0x1e || slot.injured_off() != 0 || slot.final_stamina() < 0x46);
                let mal = testa && {
                    covered!("cqa_8 tests the morale");
                    let m = read_i8(contract + contract::MORALE) as i32;
                    let r1 = exe::utils_random(0x1e); // cqa8: the first morale random draw
                    let v = r1 as f64 + (read_f64(rdata::F64_45) - m as f64 * read_f64(rdata::F64_0_303030303));
                    let r2 = exe::utils_random(0x1e);
                    v - r2 as f64 > minutos as f64
                };
                let p = contract as *mut u8;
                if mal {
                    *p.add(0x3f) = 0;
                    if *p.add(0x3e) != 100 {
                        *p.add(0x3e) = (*p.add(0x3e)).wrapping_add(1);
                    }
                    add_clamped_100(contract + contract::HAPPINESS, -4);
                    exe::contract_manager_lower_match_morale(this, person, club, contract);
                } else {
                    *p.add(0x3e) = 0;
                    if *p.add(0x3f) != 100 {
                        *p.add(0x3f) = (*p.add(0x3f)).wrapping_add(1);
                    }
                    if read_i8(contract + contract::MATCHES_LEFT_OUT) >= 5 && exe::human_manager_is_human_club(club, 0, 1, 0, 0) == 0 {
                        exe::staff_set_squad_flags(person, 1);
                    }
                    exe::contract_manager_raise_match_morale(this, person, club, contract);
                }
            }
            if won[side] != 0 {
                covered!("cqa_8 winner morale");
                let r = exe::utils_random(0x15 - read_i8(person + staff::AMBITION) as i32); // cqa8: the winner random draw
                if r < 4 && contract != 0 {
                    add_clamped_100(contract + contract::MORALE, 3);
                }
            } else if won[1 - side] != 0 {
                let r = exe::utils_random(0x15 - read_i8(person + staff::AMBITION) as i32);
                if r < 4 && contract != 0 {
                    add_clamped_100(contract + contract::MORALE, -3);
                }
            }
            if let Some(x) = list[side].iter_mut().find(|x| **x == person) {
                *x = 0;
            }
        }
    }
    for side in 0..2usize {
        let (club, outro) = match_clubs_by_side(game, side);
        let limit: i8 = if exe::club_get_linked_b_team(club, core::ptr::null_mut(), 1) != 0 { 14 } else { 8 };
        if skip_side_by_reputation(game, side) {
            continue;
        }
        for i in 0..50usize {
            let person = list[side][i];
            if person == 0 || read_i32(person) >= read_i32(G_STAFF_COUNT) || read_usize(person + staff::PLAYER) == 0 || exe::database_is_national_team(club) != 0 {
                continue;
            }
            let contract = exe::contract_manager_get_contract_for_club(this, person, club);
            if contract == 0 {
                continue;
            }
            if read_i32(game.addr()) != -2 && exe::discipline_is_player_banned(read_usize(G_DISCIPLINE), person, game.competition(), 1, 0) != 0 {
                continue;
            }
            if exe::injury_get_player_injury_status(read_usize(G_INJURY), person) != 0 || exe::nationalteams_get_international_duty_club(read_usize(G_NATIONAL_TEAMS), person, G_CURRENT_DATE, club, 0, 0) != 0 {
                continue;
            }
            // on loan: the person’s second contract (+4 of the 79-byte record)
            let idx = read_i32(read_usize(G_STAFF_STATE_TABLE).wrapping_add(read_usize(person).wrapping_mul(staff_state::SIZE)) + 4);
            if idx >= 0 && (idx as usize).wrapping_mul(0x50).wrapping_add(read_usize(this)) != 0 {
                continue;
            }
            let m = read_usize(G_PLAYER_STATS);
            let x = read_f64(m + player_stats_fields::RATED_COUNT);
            let c = read_f64(rdata::F64_0);
            // fcomp + C3: equal or unordered goes to the constant
            let rating = if !(x < c || x > c) { read_f64(rdata::F64_6_8) } else { read_f64(m + player_stats_fields::RATING_SUM) / x };
            covered!("cqa_8 develops who was left out");
            exe::update_player_reputation_after_match(0, person, club, outro, game, (rating - read_f64(rdata::F64_0_05)) as f32, 0, 0); // cqa8: the progress of those left out;
            let p = contract as *mut u8;
            *p.add(0x3f) = 0;
            if *p.add(0x3e) != 100 {
                *p.add(0x3e) = (*p.add(0x3e)).wrapping_add(1);
            }
            if read_i8(contract + contract::UNHAPPY_FLAG) >= limit && exe::human_manager_is_human_club(club, 0, 1, 0, 0) == 0 && exe::club_get_linked_b_team(club, core::ptr::null_mut(), 1) == 0 {
                let l = exe::contract_manager_get_squad_placement(this, person, club);
                if l == 2 || l == 4 {
                    exe::contract_manager_toggle_squad_placement(this, person, club, 0);
                }
            }
            add_clamped_100(contract + contract::HAPPINESS, -8);
            exe::contract_manager_lower_match_morale(this, person, club, contract);
        }
    }
}

/// the morale of the player record (`.player_morale()`), for the screens
/// Original: `contract_manager_get_player_morale` (0x4cc2d0, contract_manager.cpp, stdcall).
pub(crate) unsafe extern "stdcall" fn contract_manager_get_player_morale(person: usize) -> u32 {
    let person = Staff(person);
    (person.addr() as u32 & 0xffff_ff00) | (person.player().player_morale() as u8) as u32
}

/// Copies the zero-terminated text at a (up to 0x400 bytes) into a Vec, for the text comparers.
pub(crate) unsafe fn c_string_bytes(a: usize) -> Vec<u8> {
    let s = core::slice::from_raw_parts(a as *const u8, 0x400);
    s[..s.iter().position(|&c| c == 0).unwrap_or(0x400)].to_vec()
}

/// `contract_manager_write_morale_text(person, out, _)` (stdcall, ret 0xc): writes the morale word into a text, for the
/// screens. The morale (`.player_morale()` of the sheet): below 4 "Very Low", 8 "Low", 12 "Ok", 15 "Good", 18 "Very
/// Good", otherwise "Superb", written to the output (`FN_LANGLIB_SPRINTF` with 0xad9c64).
/// Original: `contract_manager_write_morale_text` (0x4cc2e0, contract_manager.cpp, stdcall).
pub(crate) unsafe extern "stdcall" fn contract_manager_write_morale_text(person: usize, out: usize, _x: u32) {
    let person = Staff(person);
    let format: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_LANGLIB_SPRINTF);
    let m = person.player().player_morale();
    let f = if m < 4 {
        0x9a8320usize
    } else if m < 8 {
        0x9a82fc
    } else if m < 0xc {
        0x9a82dc
    } else if m < 0xf {
        0x9a82b8
    } else if m < 0x12 {
        0x9a8290
    } else {
        0x9a826c
    };
    format(out, f, 0xad9c64usize);
}

/// Main contract record (0x50 bytes in the contract manager) of a person via G_STAFF_STATE_TABLE, or 0 when none/out of
/// range.
pub(crate) unsafe fn main_contract_of_staff(person: Staff) -> usize {
    if person.is_null() || read_usize(person.addr()) as i32 >= read_usize(G_STAFF_COUNT) as i32 {
        return 0;
    }
    let i = read_usize(read_usize(G_STAFF_STATE_TABLE).wrapping_add(read_usize(person.addr()).wrapping_mul(staff_state::SIZE))) as i32;
    if i < 0 { 0 } else { (i as usize).wrapping_mul(0x50).wrapping_add(read_usize(read_usize(G_CONTRACT_MANAGER))) }
}

/// Caps value w at the contract release fee (+0x21) when the release clause is active, then truncates (_ftol).
pub(crate) unsafe fn cap_value_at_release_fee(contract: Contract, w: f64) -> i32 {
    if !contract.is_null() && exe::staff_contract_has_active_release_clause(contract) != 0 {
        let cl = (contract.release_fee() as i32) as f64;
        return ftol(if !(w >= cl) { w } else { cl });
    }
    ftol(w)
}

/// `CONTRACT_MANAGER::calc_player_value(person, club, mode, ability, _)`: the player value by peak age and age, record
/// ratings, ability as seen by the club manager, club nation, contract days left and release clause. The main contract
/// goes to `G_CONTRACT_LOOKUP_RESULT` and the contract with his club (`exe::contract_manager_get_contract_for_club`,
/// into the incoming `this`). Without a player sheet (`.player()`): the compensation
/// (`exe::transfer_manager_calc_compensation_fee` with 1) by the contract club, or 0. The base and the peak age by the
/// sheet's positions (`.attacker()`/`.attacking_midfielder()`/`.midfielder()`/`.defensive_midfielder()` ≥ 15: 13, 11,
/// 10, 9 million; goalkeeper `.goalkeeper()` = 20: 6 million, 33; otherwise 8 million; peak 28 or 29). The age factor
/// (peak − age, with the correction above `rdata::F64_5`) × the sheet's ratings (`player_sheet::FLAIR`, `.finishing()`,
/// `.vision()`, `player_sheet::PLAYER_PACE`, `player_sheet::LEADERSHIP`, outside goalkeepers) and
/// `.injury_proneness()`²; the reputation (`.home_reputation()`) limits the factor. The ability: without a club, the
/// current one (`.current_reputation()`); with a club, the one seen by the manager
/// (`exe::match_man_judge_player_ability` if `ability` = −1, with the seen reputation
/// `exe::database_get_staff_reputation_for_viewer`) × 50 + the reputation + up to 5000 × factor, ×
/// `rdata::F32_0_3333333433`, between 1 and 12000; the potential (`.world_reputation()`) above 5000 (and 8000) before
/// the peak pulls it up. Value = ability² × base × the table 0x9a7f30 (by age, with experience
/// `.int_apps()`/`.nation()`) × the club's nation (`.nation()`: `nation::STATE_OF_DEVELOPMENT` and
/// `nation::LEAGUE_STANDARD` or the division `.reputation()`; without a club, draw(3) + 1), with a floor. `mode`: the
/// nation `KEY_NATION_PORTUGAL` and the clause. Otherwise: the contract days (with the Bosman rule
/// `exe::transfer_manager_player_club_uses_bosman`) and the nations `KEY_NATION_PORTUGAL`, `KEY_NATION_FRANCE`,
/// `KEY_NATION_SOUTH_KOREA`; at the end the active release clause (`exe::staff_contract_has_active_release_clause`, in
/// `cap_value_at_release_fee`) limits it.
/// Original: `CONTRACT_MANAGER::calc_player_value` (0x4d0c60, contract_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn calc_player_value(this: usize, person: usize, club: usize, mode: u32, ability: u32, _x: u32) -> i32 {
    let person = Staff(person);
    let club = Club(club);
    let c1080 = Contract(main_contract_of_staff(person));
    write_usize(G_CONTRACT_LOOKUP_RESULT, c1080.addr());
    let transfer_manager_contract_club = if c1080.is_null() { 0 } else { (friendly_club_by_id(c1080.club())).addr() };
    let contract = Contract(exe::contract_manager_get_contract_for_club(this, person, transfer_manager_contract_club));
    let sheet = person.player();
    if sheet.is_null() {
        if transfer_manager_contract_club == 0 {
            return 0;
        }
        // the original sets ecx = [0xde1f54] (the Rust copy is stdcall): thiscall with 3 on the stack works for both
        return exe::transfer_manager_calc_compensation_fee(read_usize(G_TRANSFER_MANAGER), person, transfer_manager_contract_club, 1);
    }
    let (base, auge): (f64, i8) = if sheet.attacker() >= 0xf {
        (13_000_000.0, 0x1c) // cqa9: the base of those who play up front
    } else if sheet.attacking_midfielder() >= 0xf {
        (11_000_000.0, 0x1d)
    } else if sheet.midfielder() >= 0xf {
        (10_000_000.0, 0x1d)
    } else if sheet.defensive_midfielder() >= 0xf {
        (9_000_000.0, 0x1d)
    } else if sheet.goalkeeper() == 0x14 {
        (6_000_000.0, 0x21)
    } else {
        (8_000_000.0, 0x1d)
    };
    let age = person.age() as i8;
    let dif = auge as i32 - age as i32;
    let mut t = dif as f64;
    if t > read_f64(rdata::F64_5) {
        t = read_f64(rdata::F64_8) - t * read_f32(rdata::F32_0_5) as f64;
    }
    let a = ftol(t).wrapping_abs();
    let mut f = t * a as f64 * read_f32(rdata::F32_0_3333333433) as f64 * read_f64(rdata::F64_0_08333333333) + read_f64(rdata::F64_1);
    if sheet.goalkeeper() < 0xf {
        let rating = |o: usize, c: usize| (read_i8(sheet.addr() + o) as i32 - 0xf) as f64 * read_f64(c) + read_f64(rdata::F64_1);
        let fa = rating(player_sheet::FLAIR, 0x968ef8);
        let fb = sheet.finishing() as f64 * read_f64(rdata::F64_0_005) + read_f64(rdata::F64_1);
        let fc = sheet.vision() as f64 * read_f64(rdata::F64_0_003333333333) + read_f64(rdata::F64_1);
        let fd = rating(player_sheet::PLAYER_PACE, 0x968ef8);
        let fe = rating(player_sheet::LEADERSHIP, 0x968ef8);
        f = fa * (fb * f) * fc * fd * fe;
    }
    let q = sheet.injury_proneness() as i32;
    let factor = ((read_f64(rdata::F64_1_33) - (q * q) as f64 * read_f64(rdata::F64_0_05) * read_f64(rdata::F64_0_034)) * f) as f32;
    let mut r = sheet.home_reputation() as f64 * read_f64(rdata::F64_0_0003333333333) + read_f64(rdata::F64_0_17);
    if !(r >= read_f64(rdata::F64_1_1)) {
        r = read_f64(rdata::F64_1_1);
    }
    let x: f32 = if !(factor as f64 >= read_f64(rdata::F64_0_01)) {
        read_f64(rdata::F64_0_01) as f32
    } else if !(r >= factor as f64) {
        r as f32
    } else {
        factor
    };
    let mut v: u32 = if club.is_null() {
        sheet.current_reputation() as i32 as u32
    } else {
        let manager = club.manager().addr();
        let rep = (exe::database_get_staff_reputation_for_viewer(person, manager, 0) as u16) as i16 as i32;
        let h = if ability as u16 == 0xffff {
            exe::match_man_judge_player_ability(manager, person, club, 1, rep as i16) as u16
        } else {
            ability as u16
        };
        // only the ax of h × 50 counts (movsx afterwards); negative becomes 0
        let h50 = (h.wrapping_mul(50) as i16).max(0);
        let ceiling = if (rep as u32) < 0x1388 { rep as u32 } else { 0x1388 };
        let s = (h50 as i32).wrapping_add(rep) as u32;
        let y = ftol((s as f64 + ceiling as f64 * x as f64) * read_f32(rdata::F32_0_3333333433) as f64) as u32;
        if y <= 1 { 1 } else if y > 0x2ee0 { 0x2ee0 } else { y }
    };
    let pot = sheet.world_reputation();
    if pot > 0x1388 && (age as i32) < auge as i32 + 4 {
        let c = (v >> 1).wrapping_add(pot as i32 as u32).wrapping_sub(0x9c4);
        if c > v {
            v = c;
        }
        if pot > 0x1f40 && age <= auge {
            let z = pot as f64 * read_f64(rdata::F64_2_25) + (v >> 1) as f64 - read_f64(rdata::F64_12500);
            let e = v as f64;
            v = ftol(if z > e { z } else { e }) as u32;
        }
    }
    let vv = v.wrapping_mul(v) as f64 * base * read_f64(rdata::F64_1ENEG_08);
    let mut age_ef = age;
    let exp = person.int_apps();
    if exp != 0 && !person.nation().is_null() {
        let n = (person.nation().reputation() as i32).wrapping_mul(exp as i32) / 18;
        let n = n as i16 as i32;
        let m = if n < dif { n } else { dif };
        let sum = if m < 0 { 0 } else if n >= dif { dif } else { n };
        age_ef = age_ef.wrapping_add(sum as i8);
    }
    let mut i = auge.wrapping_sub(age_ef).wrapping_add(10); // cqa9: the table index by age
    if i < 0 {
        i = 0;
    } else if i >= 0x14 {
        i = 0x13;
    }
    let table = read_i8(0x9a7f30 + i as usize) as i32;
    let mut w = table as f64 * vv * read_f64(rdata::F64_0_01);
    let c890 = read_f64(rdata::F64_1);
    let k = if club.is_null() {
        (exe::utils_random(3) + 1) as f64
    } else {
        let div = club.division();
        let nat = club.nation().addr();
        if nat == 0 {
            c890
        } else {
            let mut t = read_i8(nat + nation::STATE_OF_DEVELOPMENT) as f64;
            if !(t >= c890) || t > read_f64(rdata::F64_3) {
                t = read_f64(rdata::F64_3);
            }
            if !div.is_null() {
                t = (t + c890) * read_f64(rdata::F64_0_5);
            }
            match club.professional_status() as i8  {
                2 => t = t + t,
                3 => t *= read_f64(rdata::F64_7_5),
                _ => {}
            }
            let n = if !div.is_null() { div.reputation() as i32 } else { read_i8(nat + nation::LEAGUE_STANDARD) as i32 };
            let e = n.wrapping_mul(n).wrapping_mul(25).wrapping_add(club.reputation() as i32);
            e as f64 / (t * read_f64(rdata::F64_1000))
        }
    };
    let dd = read_f64(rdata::F64_20) - k;
    let mut l = c890 - dd * dd * read_f64(rdata::F64_0_2) * read_f64(rdata::F64_0_02);
    if !(l >= read_f64(rdata::F64_0_1)) {
        l = read_f64(rdata::F64_0_1);
    } else if l > read_f64(rdata::F64_1_1) {
        l = read_f64(rdata::F64_1_1);
    }
    w = l * w;
    let k2 = k * k;
    if !(k2 * read_f64(rdata::F64_65000) >= w) {
        w = w * read_f64(rdata::F64_0_25) + k2 * read_f64(rdata::F64_32500);
    }
    let floor = k * read_f64(rdata::F64_5000);
    if !(w >= floor) {
        w = floor;
    }
    let nation_and = |g: usize| -> bool {
        let nat = club.nation().addr();
        !club.is_null() && nat != 0 && read_usize(nat) == read_usize(g)
    };
    // the nation [0x9cf434]: below [0x968e90] the curve with a floor, otherwise × [0x9689d8]
    let curva = |w: f64, floor: f64| -> f64 {
        if !(w >= read_f64(rdata::F64_6000000)) {
            let v = (w * read_f64(rdata::F64_1_666666667ENEG_07) * read_f64(rdata::F64_0_6) + read_f64(rdata::F64_0_3)) * w;
            if !(read_f64(rdata::F64_5000) > v) { v } else { floor }
        } else {
            w * read_f64(rdata::F64_0_9)
        }
    };
    if mode as u8 != 0 {
        if nation_and(KEY_NATION_PORTUGAL) {
            w = curva(w, 5000.0);
        }
        return cap_value_at_release_fee(contract, w);
    }
    let mut nations = true; // 0x4d1480 (the other nations) or 0x4d14ad (the [0x9cf434] one before)
    if contract.is_null() {
        w = read_f64(rdata::F64_0);
    } else {
        if exe::transfer_manager_player_club_uses_bosman(read_usize(G_TRANSFER_MANAGER), person) != 0 {
            let year = |a: usize| read_u16(a) as i32;
            let mut days = (year(contract.addr() + contract::CONTRACT_EXPIRES_YEAR) - year(G_CURRENT_DATE_YEAR)).wrapping_mul(365) + contract.contract_expires() as i32 - read_i16(G_CURRENT_DATE) as i32;
            if days < 1 {
                return 0;
            }
            let mut w2 = w;
            if club.addr() == transfer_manager_contract_club && contract.happiness() > 0 {
                if contract.contract_type() & 0x3f == 2 {
                    days = days + 7 * contract.happiness() as i32 + 0xc8;
                } else {
                    w2 = w * read_f64(rdata::F64_0_5);
                }
            }
            let x = days as f64 * read_f64(rdata::F64_0_001428571429);
            if days < 0x15e { // cqa9: o contrato curto
                w = w2 * x;
            } else {
                let mut dv = read_f64(rdata::F64_2_5) - x;
                if !(dv >= c890) {
                    dv = read_f32(rdata::F32_1) as f64;
                }
                if dv > read_f64(rdata::F64_2) {
                    dv = read_f32(rdata::F32_2) as f64;
                }
                w = w2 / dv;
            }
        }
        nations = false;
    }
    if !nations {
        // 0x4d14ad: zero (or unordered) value goes to the other nations; with no club, to the end
        if !(w < read_f64(rdata::F64_0) || w > read_f64(rdata::F64_0)) {
            nations = true;
        } else if club.is_null() {
            return cap_value_at_release_fee(contract, w);
        } else if nation_and(KEY_NATION_PORTUGAL) {
            w = curva(w, read_f64(rdata::F64_5000));
            return cap_value_at_release_fee(contract, w);
        } else {
            nations = true;
        }
    }
    if nations && !club.is_null() {
        if nation_and(KEY_NATION_FRANCE) {
            w *= read_f64(rdata::F64_0_8);
        } else if nation_and(KEY_NATION_SOUTH_KOREA) {
            w *= read_f64(rdata::F64_0_25);
            let c = read_f64(rdata::F64_125000);
            if w > c {
                w = ftol((w - c) * read_f64(rdata::F64_0_5) + c) as f64;
            }
            let c = read_f64(rdata::F64_250000);
            if w > c {
                w = ftol((w - c) * read_f64(rdata::F64_0_5) + c) as f64;
            }
        }
    }
    cap_value_at_release_fee(contract, w)
}

/// Memory regions the calc_player_value comparer watches: RNG state, date statics and the contract lookup global
/// 0xae1080.
pub(crate) fn player_value_regions() -> [(usize, usize); 11] {
    let (e, c) = (crate::rng::STATE_REGIONS, DATE_OP_STATICS);
    [e[0], e[1], (G_CONTRACT_LOOKUP_RESULT, 4), c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7]]
}

/// `contract_manager_write_morale_comparison_text(a, b, out, _)` (stdcall, ret 0x10): writes the morale difference of
/// two players as a word, for the comparison screen. The difference of the morales (`.player_morale()` of the sheets, a
/// − b, as a byte) becomes "Superior" (down to −14 and from 13), "Better" (−13 to −8 and 7 to 12), "Marginal" (−7 to −4
/// and 3 to 6) or "Same" (−3 to 2) in the output (`FN_LANGLIB_SPRINTF` with 0xad9c64); returns the difference (the game
/// reads al).
/// Original: `contract_manager_write_morale_comparison_text` (0x4cc3a0, contract_manager.cpp, stdcall).
pub(crate) unsafe extern "stdcall" fn contract_manager_write_morale_comparison_text(a: usize, b: usize, out: usize, _x: u32) -> u8 {
    let b = Staff(b);
    let a = Staff(a);
    let format: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_LANGLIB_SPRINTF);
    let dif = a.player().player_morale().wrapping_sub(b.player().player_morale());
    let f = if dif < -13 {
        0x9a8348usize
    } else if dif < -7 {
        0x9a83bc
    } else if dif < -3 {
        0x9a8394
    } else if dif < 3 {
        0x9a8370
    } else if dif < 7 {
        0x9a8394
    } else if dif < 13 {
        0x9a83bc
    } else {
        0x9a8348
    };
    format(out, f, 0xad9c64usize);
    dif as u8
}

/// `CONTRACT_MANAGER::get_squad_flags_for_club(person, club)`, called by the club screens: returns the squad flags the
/// club screen shows. The person's squad flags (`.playing_squad()` without the national side bits, & 0xf3), unless she
/// is on loan (second contract, +4 of the 79-byte record) to a club other than `club` or its partner
/// (`exe::club_get_linked_b_team`): with a partner, 1; otherwise 2 with bit 0x40 of `.contract_type()` of the main
/// contract (the reserve bit), 1 without. Without a club, the error box (`contract_manager.cpp 3032`) and 1. A null
/// person, or a loaned person without a main contract, faults on the null read, as in the original. The game reads al.
/// Original: `CONTRACT_MANAGER::get_squad_flags_for_club` (0x4cc130, contract_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn get_squad_flags_for_club(this: usize, person: usize, club: usize) -> u8 {
    let person = Staff(person);
    if club == 0 {
        show_error_at(0x9a8190, 0xbd8); // contract_manager.cpp
        return 1;
    }
    let general = || person.playing_squad() & 0xf3;
    if person.is_null() {
        return general(); // reads [0x5e] and faults, as the original
    }
    if read_usize(person.addr()) as i32 >= read_usize(G_STAFF_COUNT) as i32 {
        return general();
    }
    let reg = read_usize(G_STAFF_STATE_TABLE).wrapping_add(read_usize(person.addr()).wrapping_mul(staff_state::SIZE));
    let i = read_usize(reg + 4) as i32;
    if i < 0 {
        return general();
    }
    let c = Contract((i as usize).wrapping_mul(0x50).wrapping_add(read_usize(this)));
    if c.is_null() || c.club() == read_usize(club) {
        return general();
    }
    let p = exe::club_get_linked_b_team(club, core::ptr::null_mut(), 1);
    if p != 0 && c.club() == read_usize(p) {
        return general();
    }
    if exe::club_get_linked_b_team(club, core::ptr::null_mut(), 1) != 0 {
        return 1;
    }
    let i0 = read_usize(reg) as i32;
    // without a main contract the original reads [0x35] of the null contract and faults; so does this
    let c0 = Contract(if i0 < 0 { 0 } else { (i0 as usize).wrapping_mul(0x50).wrapping_add(read_usize(this)) });
    (c0.contract_type() & 0x40 != 0) as u8 + 1
}

/// Calls STAFF_CONTRACT::calc_contract_value (contract, person, offer) → value.
pub(crate) unsafe fn calc_contract_value(contract: usize, person: Staff, offer: usize) -> i32 {
    exe::staff_contract_calc_contract_value(contract, person, offer)
}

/// Writes a person's id into news slot 2 and the +0x33 keys of +4/+8/+0xc into slots 3-5.
pub(crate) unsafe fn set_news_staff_slots(n: usize, p: Staff) {
    exe::newsitem_set_slot(n, 2, read_usize(p.addr()) as u32);
    exe::newsitem_set_slot(n, 3, read_usize(p.first_name() + names::ID) as u32);
    exe::newsitem_set_slot(n, 4, read_usize(p.second_name() + names::ID) as u32);
    exe::newsitem_set_slot(n, 5, read_usize(p.common_name() + names::ID) as u32);
}

/// `CONTRACT_MANAGER::post_wants_new_contract_news(contract)` (SEH frame for the local news item), called by the daily
/// staff pass (0x5ce2d0): posts news item 0xbc2, that the player wants a new contract, to the club manager, unless he
/// is queued for a free transfer or in an offer. Without a contract: the "Error" box (line 0x2d91). A person queued for
/// a free transfer (`exe::transfer_manager_is_queued_for_free_transfer`), with offers
/// (`exe::transfer_manager_get_offers_for_player`) or offered in exchange
/// (`exe::transfer_manager_get_exchange_offers_for_player`): nothing. Otherwise news item 0xbc2 to the manager of the
/// contract club (`exe::news_send_to_club_manager`): the club, the person, the squad status (`.squad_status()` >> 4),
/// 0, the contract end (`.contract_expires()` signed day, `.contract_expires_year()` year), the wage (`.wage()`) and,
/// in slot 11, 1 if the loyalty (`.loyalty()`) is below 10, `.professionalism()` below 5 and the sheet's reputation
/// (`.world_reputation()`) above 4750.
/// Original: `post_wants_new_contract_news` (0x4d9f80, contract_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn post_wants_new_contract_news(this: usize, contract: usize) {
    let contract = Contract(contract);
    let _ = this;
    if contract.is_null() {
        return show_error_at(0x9a8190, 0x2d91);
    }
    let club = friendly_club_by_id(contract.club());
    let p = Staff((staff_records_staff_by_id(read_usize(contract.addr()))).addr());
    let tm = read_usize(G_TRANSFER_MANAGER);
    if exe::transfer_manager_is_queued_for_free_transfer(tm, p) != 0 || exe::transfer_manager_get_offers_for_player(tm, p, 0, 0) != 0 || exe::transfer_manager_get_exchange_offers_for_player(tm, p, 0) != 0 {
        return;
    }
    covered!("cpw_1 new contract news");
    let mut local = [0u32; 0x38]; // the local news item (0xe0 bytes)
    let n = local.as_mut_ptr() as usize;
    exe::new_newsitem(n, 0xbc2, 0);
    exe::newsitem_set_slot(n, 0, read_usize(club.addr()) as u32);
    set_news_staff_slots(n, p);
    exe::newsitem_set_slot(n, 6, (contract.squad_status() >> 4) as u32);
    exe::newsitem_set_slot(n, 7, 0);
    exe::newsitem_set_slot(n, 8, contract.contract_expires() as i32 as u32);
    exe::newsitem_set_slot(n, 9, contract.contract_expires_year() as u16 as u32);
    exe::newsitem_set_slot(n, 10, (contract.wage() as usize) as u32);
    let sheet = p.player();
    let reputed = ((p.loyalty() as u8) as i8) < 0xa && ((p.professionalism() as u8) as i8) < 5 && !sheet.is_null() && sheet.world_reputation() > 0x128e;
    exe::newsitem_set_slot(n, 11, reputed as u32);
    exe::news_send_to_club_manager(read_usize(G_NEWS), n, club);
}

// simplification: the news goes to the manager’s inbox (allocates): original only; the copy takes the branch.

/// `CONTRACT_MANAGER::post_transfer_request_withdrawn_news(contract, reason)` (SEH frame for the local news item):
/// posts news item 0xbc0 of a withdrawn transfer request, with the reason, to the club manager. Without a contract: the
/// "Error" box (line 0x2ba6). Otherwise news item 0xbc0 to the manager of the contract club
/// (`exe::news_send_to_club_manager`): the club, the person, the reason and, in slot 7, 1 if the contract's
/// `.matches_left_out()` is above 1.
/// Original: `post_transfer_request_withdrawn_news` (0x4d9460, contract_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn post_transfer_request_withdrawn_news(this: usize, contract: usize, reason: u32) {
    let contract = Contract(contract);
    let _ = this;
    if contract.is_null() {
        return show_error_at(0x9a8190, 0x2ba6);
    }
    covered!("cpw_1 request withdrawn");
    let mut local = [0u32; 0x38];
    let n = local.as_mut_ptr() as usize;
    exe::new_newsitem(n, 0xbc0, 0);
    let club = friendly_club_by_id(contract.club());
    let p = staff_records_staff_by_id(read_usize(contract.addr()));
    exe::newsitem_set_slot(n, 0, read_usize(club.addr()) as u32);
    set_news_staff_slots(n, p);
    exe::newsitem_set_slot(n, 6, reason);
    exe::newsitem_set_slot(n, 7, ((contract.matches_left_out() as i8) > 1) as u32);
    exe::news_send_to_club_manager(read_usize(G_NEWS), n, club);
}

// simplification: the news goes to the manager’s inbox (allocates): original only; the copy takes the branch.

/// Main contract of a person through CONTRACT_MANAGER::get_contract (`exe::contract_manager_get_contract`).
pub(crate) unsafe fn main_contract_via_manager(p: usize) -> usize {
    exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), p)
}

/// Calls Shortlist_Manager::staff_interest_in_joining_club → float interest of the person in joining the club.
pub(crate) unsafe fn staff_interest_in_club(list: usize, person: usize, club: Club, salary: u32, mode: u32, status: u32) -> f64 {
    exe::shortlist_manager_staff_interest_in_joining_club(list, person, club, salary, mode, status, (0) as u32)
}

/// The comparer's dry run: the copy runs without the loan offer (`make_loan_offer`) or the list update (`update_staff_status`), which
/// allocate and touch the lists; it returns −2 where it would make the offer and −3 where it would update the list.
pub(crate) static LOAN_OFFER_DRY_RUN: AtomicBool = AtomicBool::new(false);

/// True when 8-byte date a (day i16, year u16) is before date b, compared as the original does.
pub(crate) unsafe fn contract_manager_date_is_before(a: usize, b: usize) -> bool {
    let (aa, ab) = (read_i16(a + cm_date::YEAR) as u16, read_i16(b + cm_date::YEAR) as u16);
    aa < ab || (aa == ab && read_i16(a) < read_i16(b))
}

/// Calls `nation_allows_free_transfers` (cdecl): whether the nation is active / allows free transfers.
pub(crate) unsafe fn contract_manager_nation_allows_free_transfers(nation: usize) -> bool {
    exe::nation_allows_free_transfers(nation) != 0
}

/// `CONTRACT_MANAGER::post_contract_expiry_news(contract, period, bosman, warn)` (SEH frame for the local news item and
/// list), called by the contracts pass: posts news item 0xbbd of an expiring contract to the club manager and, if
/// asked, to interested clubs of active nations. Without a contract: the "Error" box (line 0x24f0). Otherwise news item
/// 0xbbd to the club's manager (`exe::news_send_to_club_manager`): the club, the person, the period (signed), `bosman`
/// and, in slot 8, whether the person has a player sheet (`.player()`). With `warn` (cancelled if the club's nation,
/// `.nation()`, is not active, `contract_manager_nation_allows_free_transfers`): the clubs interested in the player
/// (`exe::shortlist_manager_collect_interested_clubs` into a local LLIST, with 1, 1, 0) from another active nation also
/// get it.
/// Original: `post_contract_expiry_news` (0x4d6790, contract_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn post_contract_expiry_news(this: usize, contract: usize, period: u32, bosman: u32, warn: u32) {
    let contract = Contract(contract);
    let _ = this;
    if contract.is_null() {
        return show_error_at(0x9a8190, 0x24f0);
    }
    let mut local = [0u32; 0x38];
    let n = local.as_mut_ptr() as usize;
    exe::new_newsitem(n, 0xbbd, 0);
    let club = friendly_club_by_id(contract.club());
    let p = Staff((staff_records_staff_by_id(read_usize(contract.addr()))).addr());
    exe::newsitem_set_slot(n, 0, read_usize(club.addr()) as u32);
    set_news_staff_slots(n, p);
    exe::newsitem_set_slot(n, 6, period as u8 as i8 as i32 as u32);
    exe::newsitem_set_slot(n, 7, bosman);
    exe::newsitem_set_slot(n, 8, (!p.player().is_null()) as u32);
    let club_nation = club.nation().addr();
    let warn = if club_nation != 0 && !contract_manager_nation_allows_free_transfers(club_nation) { 0 } else { warn };
    exe::news_send_to_club_manager(read_usize(G_NEWS), n, club);
    if warn == 0 {
        return;
    }
    covered!("cpw_3 notify interested parties");
    let mut list = [0u8; 0xe];
    let l = Llist(list.as_mut_ptr() as usize);
    exe::new_llist(l);
    exe::shortlist_manager_collect_interested_clubs(read_usize(read_usize(G_TRANSFER_MANAGER) + transfer_manager_fields::SHORTLIST_MANAGER), p, l, 1, 1, 0);
    l.set_cursor(l.head());
    let mut x = exe::llist_get_next(l);
    while x != 0 {
        let id = read_usize(x + 4);
        if id != read_usize(club.addr()) {
            let nation = read_usize((friendly_club_by_id(id)).addr() + club::NATION);
            if nation != 0 && contract_manager_nation_allows_free_transfers(nation) {
                exe::news_send_to_club_manager(read_usize(G_NEWS), n, friendly_club_by_id(read_usize(x + 4)));
            }
        }
        x = exe::llist_get_next(l);
    }
    exe::drop_llist(l);
}

// simplification: the news item goes to the managers’ inboxes (allocates): original only; the copy takes the branch.

/// `CONTRACT_MANAGER::post_bosman_departure_news(contract, target)` (SEH frame for the local news item): posts news
/// item 0xbbe of a Bosman departure. Without a contract: the "Error" box (line 0x2611). Otherwise news item 0xbbe to
/// the club's manager (`exe::news_send_to_club_manager`): the club, the person and the destination club (−1 without
/// one).
/// Original: `post_bosman_departure_news` (0x4d6d70, contract_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn post_bosman_departure_news(this: usize, contract: usize, target: usize) {
    let contract = Contract(contract);
    let _ = this;
    if contract.is_null() {
        return show_error_at(0x9a8190, 0x2611);
    }
    covered!("cpw_3 departure under the Bosman ruling");
    let mut local = [0u32; 0x38];
    let n = local.as_mut_ptr() as usize;
    exe::new_newsitem(n, 0xbbe, 0);
    let club = friendly_club_by_id(contract.club());
    let p = staff_records_staff_by_id(read_usize(contract.addr()));
    exe::newsitem_set_slot(n, 0, read_usize(club.addr()) as u32);
    set_news_staff_slots(n, p);
    exe::newsitem_set_slot(n, 6, if target != 0 { read_usize(target) as u32 } else { 0xffff_ffff });
    exe::news_send_to_club_manager(read_usize(G_NEWS), n, club);
}

// simplification: the news goes to the manager’s inbox (allocates): original only; the copy takes the branch.

/// Address of the person's contract offer counter (byte +8 of the 79-byte staff state record).
pub(crate) unsafe fn contract_offer_counter(person: usize) -> usize {
    read_usize(G_STAFF_STATE_TABLE).wrapping_add(read_usize(person).wrapping_mul(staff_state::SIZE)).wrapping_add(8)
}

/// Assigns date origem to destino with the game's date operator (`exe::date_operator_3d`).
pub(crate) unsafe fn contract_manager_copy_date(target: usize, source: usize) {
    let mut t = [0u32; 2];
    exe::date_operator_3d(target, (&mut t) as *mut [u32; 2] as usize, source);
}

/// Finds the contract offer of person id from club in list l without moving the cursor; 0 if none.
pub(crate) unsafe fn find_contract_offer(l: Llist, id: usize, club: usize) -> usize {
    let mut in_the = l.head();
    let mut n = 0;
    while in_the != 0 && n < 100000 {
        let x = read_usize(in_the);
        if read_usize(x) == id && read_usize(x + 4) == club {
            return x;
        }
        in_the = read_usize(in_the + llist_node::NEXT);
        n += 1;
    }
    0
}

/// The comparer's dry run: the copy does not create or append to the list (`exe::crt_operator_new`, `exe::new_llist`, 0x68d0d0) and does not
/// call what comes after (`note_terms_offered_to_main_player`, `note_terms_offered_to_exchange_player`, `schedule_offer_decision`), which allocate, draw random numbers and change the offers.
pub(crate) static CONTRACT_OFFER_DRY_RUN: AtomicBool = AtomicBool::new(false);

/// `CONTRACT_MANAGER::add_contract_offer(terms, slot, value, mark, a5, decides, agreed)` (SEH frame without a
/// destructor), called by the loan offer (`make_loan_offer`), the stored offers (`resubmit_held_offers`), the lists
/// (`make_club_bids`), the negotiation (`contract_manager_offer_contract`) and the screen: updates the same club's
/// offer to the person or adds a new one to the list; marks the terms as offered on the transfer offer and, if asked,
/// schedules the decision. Computes today + 14 (`exe::date_add_days`, discarded) and builds a local 0x6f-byte record
/// (contract `exe::new_staff_contract`, date `exe::date_date_54a110`). With counted offers (+8 of the person's 79-byte
/// record in [0xae2d0c], `contract_offer_counter`) and a list (`contract_manager_fields::CONTRACT_OFFERS`), the offer
/// from the same club is updated: the terms (the inlined operator= `contract_manager_operator`),
/// `contract_offer::STATE` = 2 if `agreed` (otherwise 0), `contract_offer::OFFER_DATE` = today,
/// `contract_offer::TRANSFER_OFFER_SLOT` the slot, `contract_offer::TRANSFER_OFFER_SERIAL` the value,
/// `contract_offer::JOB` the mark, `contract_offer::DECISION_VALID` = 1 outside a type 6 contract. Otherwise the local
/// record gets the same (`contract_offer::RESERVED_RECORD` = −1, the rest left as the original leaves it) and goes into
/// the list (created when missing; `exe::llist_add_tail`), and the offer count goes up. With a slot, the offer
/// (`exe::transfer_manager_get_offer_slot`) of the same player marks the terms as offered
/// (`exe::transfer_manager_note_terms_offered_to_main_player`), otherwise the exchange player
/// (`exe::transfer_manager_note_terms_offered_to_exchange_player`); with `decides`, it schedules the decision
/// (`exe::contract_manager_schedule_offer_decision`).
/// Original: `add_contract_offer` (0x4cc490, contract_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn add_contract_offer(this: usize, terms: usize, slot: i32, value: u32, mark: u32, a5: u32, decides: u32, agreed: u32) {
    let terms = Contract(terms);
    let _ = a5;
    let mut quinzena = [0u32; 2];
    exe::date_add_days(G_CURRENT_DATE, (&mut quinzena) as *mut [u32; 2] as usize, 0xe);
    // simplification: bytes +0x67..+0x6e of the local record the original does not fill (stack leftover); the copy uses zero
    let mut record = [0u8; 0x6f];
    let r = record.as_mut_ptr() as usize;
    exe::new_staff_contract(r);
    exe::date_date_54a110(r + contract_offer::OFFER_DATE);
    let id = read_usize(terms.addr());
    let mut item = 0;
    if read_u8(contract_offer_counter(terms.addr())) != 0 && read_usize(this + contract_manager_fields::CONTRACT_OFFERS) != 0 {
        let club = terms.club();
        let l = read_usize(this + contract_manager_fields::CONTRACT_OFFERS);
        write_usize(l + llist::CURSOR, read_usize(l + llist::HEAD));
        let mut x = exe::llist_get_next(read_usize(this + contract_manager_fields::CONTRACT_OFFERS));
        while x != 0 {
            if read_usize(x) == id && read_usize(x + 4) == club {
                item = x;
                break;
            }
            x = exe::llist_get_next(read_usize(this + contract_manager_fields::CONTRACT_OFFERS));
        }
    }
    let tipo6 = terms.contract_type() & 0x3f == 6;
    if item != 0 {
        covered!("cpw_4 offer updated");
        // simplification: the original inlines operator= (0x4cc810) here; the copy calls its Rust version, the same writes
        contract_manager_operator(item, terms.addr());
        write_u8(item + contract_offer::STATE, if agreed != 0 { 2 } else { 0 });
        contract_manager_copy_date(item + contract_offer::OFFER_DATE, G_CURRENT_DATE);
        write_u32(item + contract_offer::TRANSFER_OFFER_SLOT, slot as u32);
        write_u32(item + contract_offer::TRANSFER_OFFER_SERIAL, value);
        write_u8(item + contract_offer::JOB, mark as u8);
        write_u8(item + contract_offer::DECISION_VALID, !tipo6 as u8);
    } else {
        exe::staff_contract_operator_3d(r, terms);
        write_u8(r + contract_offer::STATE, 0);
        contract_manager_copy_date(r + contract_offer::OFFER_DATE, G_CURRENT_DATE);
        write_u32(r + contract_offer::TRANSFER_OFFER_SERIAL, value);
        write_u32(r + contract_offer::TRANSFER_OFFER_SLOT, slot as u32);
        write_u8(r + contract_offer::JOB, mark as u8);
        write_u32(r + contract_offer::RESERVED_RECORD, 0xffff_ffff);
        write_u8(r + contract_offer::DECISION_VALID, !tipo6 as u8);
        if CONTRACT_OFFER_DRY_RUN.load(Relaxed) {
            core::ptr::copy_nonoverlapping(r as *const u8, core::ptr::addr_of_mut!(DRY_RUN_CONTRACT_OFFER_RECORD) as *mut u8, 0x6f);
        } else {
            if read_usize(this + contract_manager_fields::CONTRACT_OFFERS) == 0 {
                let p = exe::crt_operator_new(0xe);
                let l = if p != 0 { exe::new_llist(p) } else { 0 };
                write_u32(this + contract_manager_fields::CONTRACT_OFFERS, l as u32);
            }
            (exe::llist_add_tail(read_usize(this + contract_manager_fields::CONTRACT_OFFERS), r, 0x6f) as u32);
        }
        covered!("cpw_4 new offer");
        let c = contract_offer_counter(terms.addr()) as *mut u8;
        *c = (*c).wrapping_add(1); // cpw4: the offer counter of the person
    }
    if CONTRACT_OFFER_DRY_RUN.load(Relaxed) {
        return;
    }
    if slot != -1 {
        let tm = read_usize(G_TRANSFER_MANAGER);
        let v = exe::transfer_manager_get_offer_slot(tm, slot);
        if read_usize(read_usize(v) + offer::TARGET_STAFF_ID) == read_usize(terms.addr()) {
            covered!("cpw_4 terms to the player");
            exe::transfer_manager_note_terms_offered_to_main_player(read_usize(G_TRANSFER_MANAGER), slot); // cpw4: the terms offered to the player
        } else {
            exe::transfer_manager_note_terms_offered_to_exchange_player(read_usize(G_TRANSFER_MANAGER), slot, read_usize(terms.addr()) as u32);
        }
    }
    if decides != 0 {
        covered!("cpw_4 schedule decision");
        exe::contract_manager_schedule_offer_decision(this, read_usize(terms.addr()) as u32, (slot) as i32 as u32); // cpw4: the scheduled decision
    }
}

/// O registro que a cópia em ensaio acrescentaria à lista.
pub(crate) static mut DRY_RUN_CONTRACT_OFFER_RECORD: [u8; 0x6f] = [0; 0x6f];

/// `CONTRACT_MANAGER::remove_contract_offer_for_transfer(person, slot)`, called by the withdrawn and undone offers
/// (`reject_transfer_offer`, `withdraw_transfer_offer`, `exe::transfer_manager_cancel_club_offers`,
/// `hold_offers_at_window_close`, 0x8d0f70, `exe::transfer_manager_cancel_offers_for_released_player`): removes the
/// person's contract offer linked to the transfer slot and lowers the offer count. In the list of contract offers
/// (`contract_manager_fields::CONTRACT_OFFERS`; cursor restarted), the person's one with the slot
/// (`contract_offer::TRANSFER_OFFER_SLOT`). When found: with `contract_offer::RESERVED_RECORD` flagged, the original
/// `exe::player_regen_add_spare_non_player_record` of `G_PLAYER_REGEN` with `contract_offer::RESERVED_RECORD`,
/// `contract_offer::RESERVED_RECORD_ARG1` and `contract_offer::RESERVED_RECORD_ARG2`; if agreed
/// (`contract_offer::STATE` = 2), it clears the agreed-contract flag
/// (`exe::transfer_manager_clear_agreed_contract_flag`); removes it from the list (`exe::llist_remove`) and the
/// person's offer count (+8 of the 79-byte record) goes down.
/// Original: `remove_contract_offer_for_transfer` (0x4ccb30, contract_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn remove_contract_offer_for_transfer(this: usize, person: usize, slot: i32) {
    let l = Llist(read_usize(this + contract_manager_fields::CONTRACT_OFFERS));
    if l.is_null() {
        return;
    }
    l.set_cursor(l.head());
    let mut x = exe::llist_get_next(read_usize(this + contract_manager_fields::CONTRACT_OFFERS));
    while x != 0 {
        if read_usize(x) == read_usize(person) && read_usize(x + contract_offer::TRANSFER_OFFER_SLOT) as i32 == slot {
            break;
        }
        x = exe::llist_get_next(read_usize(this + contract_manager_fields::CONTRACT_OFFERS));
    }
    if x == 0 {
        return;
    }
    covered!("cpw_4 offer removed by the slot");
    if read_usize(x + contract_offer::RESERVED_RECORD) as i32 != -1 {
        exe::player_regen_add_spare_non_player_record(read_usize(G_PLAYER_REGEN), (read_usize(x + contract_offer::RESERVED_RECORD) as u32) as u32 as usize, (read_usize(x + contract_offer::RESERVED_RECORD_ARG1) as u32) as u32 as usize, (read_usize(x + contract_offer::RESERVED_RECORD_ARG2) as u32) as u32 as usize);
    }
    if read_u8(x + contract_offer::STATE) == 2 {
        exe::transfer_manager_clear_agreed_contract_flag(read_usize(G_TRANSFER_MANAGER), (person) as usize as *const u32);
    }
    exe::llist_remove(read_usize(this + contract_manager_fields::CONTRACT_OFFERS), x);
    let c = contract_offer_counter(person) as *mut u8;
    *c = (*c).wrapping_sub(1);
}

/// The lowest wage the person asks of the club (stdcall, ret 8; SEH frame without a destructor), for the contract
/// screen: the lower of the desired wages for squad status 1 and 2 at the club, at most 10 million. In a local contract
/// (`exe::new_staff_contract`), the desired one (`exe::staff_contract_set_to_desired_contract` with −1, status 1 and
/// then 2, 0xb), at most 10 million.
/// Original: `contract_manager_lowest_wage_demand` (0x4ce450, contract_manager.cpp, stdcall).
pub(crate) unsafe extern "stdcall" fn contract_manager_lowest_wage_demand(person: usize, club: usize) -> i32 {
    let mut local = [0u8; 0x50];
    let c = local.as_mut_ptr() as usize;
    exe::new_staff_contract(c);
    let mut smaller = 0x989680;
    let a = exe::staff_contract_set_to_desired_contract(c, person, club, -1, 1, 0xb, 0, 0);
    if a < smaller {
        smaller = a;
    }
    let b = exe::staff_contract_set_to_desired_contract(c, person, club, -1, 2, 0xb, 0, 0);
    if b < smaller { b } else { smaller }
}

/// `CONTRACT_MANAGER::handle_transfer_request(contract)` (SEH frame for the local news item): handles a player's
/// transfer request. A null contract: the "Error" box 0x2999. A person without a player sheet (`.player()`): nothing. A
/// human club (`exe::news_club_has_human_manager`): unless the person is queued for a free transfer
/// (`exe::transfer_manager_is_queued_for_free_transfer`) or has offers (`exe::transfer_manager_get_offers_for_player`,
/// `exe::transfer_manager_get_exchange_offers_for_player`), the request news item (0xbbf) built on the stack and sent
/// to the club's manager (`exe::news_send_to_club_manager`). At a computer club, outside squad status 1 (`.squad_status()` & 0xf0 = 0x10): if the value
/// (`exe::contract_manager_calc_player_value`) × 1.5 beats the asking price
/// (`exe::contract_manager_calc_asking_price`), the club lists him (`contract::TRANSFER_STATUS`: clears bit 2 and sets
/// 8; morale +12 in `exe::staff_adjust_morale`; the club lists `exe::shortlist_manager_add_player_to_club_shortlists`;
/// `exe::contract_manager_post_transfer_listed_news`). Otherwise a draw by the contract's morale (`contract::MORALE`)
/// and the loyalty (`.loyalty()`) against another of 50 gives the 0x10000 grievance
/// (`exe::staff_contract_apply_event_flags`); the person's morale drops 12 (`exe::staff_adjust_morale`) and
/// `contract::MORALE` grows by loyalty × 5 + 56, held at ±100.
/// Original: `CONTRACT_MANAGER::handle_transfer_request` (0x4d8610, contract_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn handle_transfer_request(this: usize, contract: usize) {
    let contract = Contract(contract);
    if contract.is_null() {
        return show_error_at(0x9a8190, 0x2999);
    }
    let club = read_usize(G_CLUB_TABLE).wrapping_add(contract.club().wrapping_mul(club::SIZE));
    let person = Staff(read_usize(G_STAFF_TABLE).wrapping_add(read_usize(contract.addr()).wrapping_mul(staff::SIZE)));
    if person.player().is_null() {
        return;
    }
    if exe::news_club_has_human_manager(read_usize(G_NEWS), club) != 0 {
        // the record serves the proof of CMRTE’s ”Deixar infeliz” (make unhappy) (31/10/2026; deixar_infeliz.py): rare call
        linha(&format!("transfer request at the human club: person {}", read_usize(contract.addr())));
        let tm = read_usize(G_TRANSFER_MANAGER);
        if exe::transfer_manager_is_queued_for_free_transfer(tm, person) != 0
            || exe::transfer_manager_get_offers_for_player(tm, person, 0usize, 0) != 0
            || exe::transfer_manager_get_exchange_offers_for_player(tm, person, 0usize) != 0
        {
            return;
        }
        let mut local = [0u32; 0x38]; // the local news item (0xe0 bytes)
        let n = local.as_mut_ptr() as usize;
        exe::new_newsitem(n, 0xbbf, 0);
        exe::newsitem_set_slot(n, 0, read_u32(club));
        exe::newsitem_set_slot(n, 2, read_u32(person.addr()));
        exe::newsitem_set_slot(n, 3, read_u32(person.first_name() + names::ID));
        exe::newsitem_set_slot(n, 4, read_u32(person.second_name() + names::ID));
        exe::newsitem_set_slot(n, 5, read_u32(person.common_name() + names::ID));
        exe::newsitem_set_slot(n, 6, contract.grievances());
        exe::newsitem_set_slot(n, 7, 0);
        exe::newsitem_set_slot(n, 8, 0);
        // the second draw only when the first is not 0 (the original's short circuit)
        let drawn = exe::utils_random(person.loyalty() as i32) == 0 || exe::utils_random(person.professionalism() as i32) == 0;
        let known = drawn && !person.player().is_null() && person.player().world_reputation() > 0x128e;
        exe::newsitem_set_slot(n, 9, known as u32);
        let nation = person.nation();
        exe::newsitem_set_slot(n, 0xa, if nation.addr() != 0 { read_u32(nation.addr()) } else { u32::MAX });
        exe::newsitem_set_slot(n, 0xb, ((person.age() as i8) > 0x20) as u32);
        exe::newsitem_set_slot(n, 0xc, exe::staff_contract_get_flags(contract));
        exe::news_send_to_club_manager(read_usize(G_NEWS), n, club);
        return;
    }
    if contract.squad_status() & 0xf0 != 0x10 {
        let a = exe::contract_manager_calc_asking_price(this, club, 0, person, 0, 1, 1);
        let v = exe::contract_manager_calc_player_value(this, person, club, 0, -1, 0);
        // the 1.5 is the double 0x968940
        if (v as f64) * 1.5 > a as f64 { // cps1: the value exceeds the price
            covered!("cps_1 listed by club");
            let m = (contract.addr() + contract::TRANSFER_STATUS) as *mut u8;
            if *m & 2 != 0 {
                *m &= 0xfd;
            }
            *m |= 8;
            exe::staff_adjust_morale(person, 0xc, 0);
            exe::shortlist_manager_add_player_to_club_shortlists(read_usize(read_usize(G_TRANSFER_MANAGER) + transfer_manager_fields::SHORTLIST_MANAGER), person, 1);
            exe::contract_manager_post_transfer_listed_news(this, person, club);
            return;
        }
    }
    let r = exe::utils_random((contract.morale() as u8) as i8 as i32 + ((person.loyalty() as u8) as i8 as i32 + 5) * 20);
    if r < exe::utils_random(0x32) { // cps1: the complaint random draw
        covered!("cps_1 request complaint");
        exe::staff_contract_apply_event_flags(contract, 0x10000, (0) as u32);
    }
    covered!("cps_1 request at computer club");
    exe::staff_adjust_morale(person, 0xffff_fff4, 0); // cps1: a moral cai 12
    // reread after the calls, as in the original (the 8-bit `imul` keeps the low byte)
    let al = (person.loyalty() as u8).wrapping_mul(5).wrapping_add(0x38);
    let cl = contract.morale() as u8;
    let s = cl as i8 as i32 + al as i8 as i32;
    let m = (contract.addr() + contract::MORALE) as *mut u8;
    *m = if s > 100 {
        100
    } else if s < -100 {
        0x9c
    } else {
        cl.wrapping_add(al)
    };
}

/// 1 for jobs 0, 6 to 0xd and 0xf (those holding a contract manager contract)
/// Original: `is_contract_staff_job` (0x4cbb20, contract_manager.cpp, stdcall, ret 4).
pub(crate) unsafe extern "stdcall" fn is_contract_staff_job(job: u32) -> u32 {
    matches!(job as u8, 0 | 6..=0xd | 0xf) as u32
}

/// 0 when the job (`.job_for_club()`) is a board job (1 to 4) at a club (`.club_job()`); otherwise 1
/// Original: `staff_is_not_board_member` (0x4cb960, contract_manager.cpp, stdcall, ret 4).
pub(crate) unsafe extern "stdcall" fn staff_is_not_board_member(person: usize) -> u32 {
    let person = Staff(person);
    let job = person.job_for_club();
    if (1..=4).contains(&job) && !person.club_job().is_null() {
        return 0;
    }
    1
}

// simplification: draws (0x90cfc0), adds to the list (0x842c00, 0x4d71b0), changes morale and complaints (which may call the request for
// new): original only; the copy takes the branches.

/// Calls one of the game's date comparison functions f (>, <, ==) on date a with date b by value.
pub(crate) unsafe fn call_date_compare(f: usize, a: usize, b: usize) -> u32 {
    let g: unsafe extern "thiscall" fn(usize, u32, u32) -> u32 = core::mem::transmute(f);
    g(a, read_u32(b), read_u32(b + 4))
}

/// `compare_decision_dates(a, b)` (cdecl): the qsort order of the decision dates (14-byte entries: +0 person, +4 date,
/// +0xc time slice of the day, +0xd type).
///
/// `a`'s date earlier (`exe::date_operator_3c`): −1; later (`exe::date_operator_3e`): 1; on the same day, `a`'s slice minus `b`'s (signed). Hot (the
/// qsort): no counter.
/// Original: `compare_decision_dates` (0x4dc910, contract_manager.cpp, cdecl).
pub(crate) unsafe extern "C" fn compare_decision_dates(a: usize, b: usize) -> i32 {
    if call_date_compare(0x456770, a + decision_date::DATE, b + decision_date::DATE) != 0 {
        return -1; // a before b
    }
    if call_date_compare(0x456740, a + decision_date::DATE, b + decision_date::DATE) != 0 {
        return 1;
    }
    read_u8(a + decision_date::SLICE) as i8 as i32 - read_u8(b + decision_date::SLICE) as i8 as i32
}

/// consumes the decision dates due by the given date and slice: each one becomes −1 and, for type 3, the person decides
/// on the contract offers; turned off (DESLIGADAS) from 2026-10-30 to 2026-10-31, when the test criterion changed and the list was emptied: the detour alone (without running the copy) made the career
/// in original mode leave the reference be54a138 (bisection of the 39 routines of batch 252): the detour changes the
/// stack residue a later original reads; since then the routine is hooked again
/// Original: `CONTRACT_MANAGER::process_due_decision_dates` (0x4cd9c0, contract_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn process_due_decision_dates(this: usize, data: usize, slice: u32) {
    let n = |c: usize| read_u32(c) as i32;
    if n(this + contract_manager_fields::DECISION_NEXT_INDEX) >= n(this + contract_manager_fields::DECISION_COUNT) {
        return;
    }
    loop {
        let e = (read_u32(this + contract_manager_fields::DECISION_DATES) as usize).wrapping_add((n(this + contract_manager_fields::DECISION_NEXT_INDEX) as usize).wrapping_mul(14));
        if call_date_compare(0x456740, e + decision_date::DATE, data) != 0 {
            return; // has not won yet
        }
        if call_date_compare(0x4a7f20, e + decision_date::DATE, data) != 0 && read_u8(e + decision_date::SLICE) as i8 > slice as u8 as i8 {
            return; // hoje, numa fatia depois desta
        }
        let id = n(e);
        if id != -1 {
            let person = (read_u32(G_STAFF_TABLE) as usize).wrapping_add((id as usize).wrapping_mul(staff::SIZE));
            write_i32(e, -1);
            if read_u8(e + decision_date::KIND) == 3 {
                covered!("cpp_1 decide offers");
                exe::contract_manager_resolve_contract_offers(this, person); // the person decides the offers
            }
        }
        let i = n(this + contract_manager_fields::DECISION_NEXT_INDEX) + 1;
        write_i32(this + contract_manager_fields::DECISION_NEXT_INDEX, i);
        if i >= n(this + contract_manager_fields::DECISION_COUNT) {
            return;
        }
    }
}

/// `CONTRACT_MANAGER::get_current_contract_offers(club, out)`: copies the club's open contract offers into a new array
/// of 111 bytes per offer and returns how many. It walks the offers list (`contract_manager_fields::CONTRACT_OFFERS`;
/// cursor reset, `exe::llist_get_next`) and copies each offer of the club (`contract_offer::CLUB_ID` = id) outside
/// states 5 and 6 (`contract_offer::CONTRACT_TYPE` & 0x3f) into a new vector of 111 bytes per offer, which grows by 20
/// at a time (realloc `exe::crt_realloc` with the capacity as a signed byte). Stores the vector in `out` and returns
/// how many (byte). After the realloc the original checks the list (`contract_manager_fields::CONTRACT_OFFERS`), not
/// the vector: only with a null list does it go to the "cannot allocate memory" box (line 0x64c) and return 0 with a
/// null output. The caller (0x598a06, the transfer budget) frees the vector.
/// Original: `CONTRACT_MANAGER::get_current_contract_offers` (0x4ca300, contract_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn get_current_contract_offers(this: usize, club: usize, out: usize) -> u8 {
    let mut n: i8 = 0;
    let mut cap: i8 = 0;
    let mut array: usize = 0;
    let list = Llist(read_u32(this + contract_manager_fields::CONTRACT_OFFERS) as usize);
    if !list.is_null() {
        list.set_cursor(((list.head() as u32)) as usize);
        let mut item = exe::llist_get_next(list);
        while item != 0 {
            let state = read_u8(item + contract_offer::CONTRACT_TYPE) & 0x3f;
            if read_u32(item + contract_offer::CLUB_ID) == read_u32(club) && state != 5 && state != 6 {
                if cap == n {
                    cap = cap.wrapping_add(20);
                    array = exe::crt_realloc(array, (cap as i32 * 111) as u32);
                    if read_u32(this + contract_manager_fields::CONTRACT_OFFERS) == 0 {
                        show_cannot_create_space_box(0x64c, 0x9a8220); // "cannot allocate memory"
                        write_u32(out, 0);
                        return 0;
                    }
                }
                covered!("cpp_1 club offer");
                core::ptr::copy(item as *const u8, array.wrapping_add((n as i32 * 111) as usize) as *mut u8, 111);
                n = n.wrapping_add(1);
            }
            item = exe::llist_get_next(read_u32(this + contract_manager_fields::CONTRACT_OFFERS) as usize);
        }
    }
    write_u32(out, array as u32);
    n as u8
}

/// Volatile byte read (so a missing main contract crashes like the original).
pub(crate) unsafe fn read_byte_volatile(a: usize) -> u8 {
    // simplification: volatile read because the original reads [0 + 0x35] when the main contract is missing (crashes like it)
    core::ptr::read_volatile(a as *const u8)
}

/// Address of the person's 79-byte staff state record (+0 main contract index, +4 loan contract index; -1 none).
pub(crate) unsafe fn staff_state_entry(person: Staff) -> usize {
    (read_u32(G_STAFF_STATE_TABLE) as usize).wrapping_add((read_u32(person.addr()) as usize).wrapping_mul(staff_state::SIZE))
}

/// Entry k (0x50 bytes) of the contract array starting at vetor.
pub(crate) fn contract_at_index(array: u32, k: i32) -> usize {
    (array as usize).wrapping_add((k as usize).wrapping_mul(0x50))
}

/// Club record (0x245 bytes) of id in G_CLUB_TABLE.
pub(crate) unsafe fn contract_manager_club_by_id(id: u32) -> Club {
    Club((read_u32(G_CLUB_TABLE) as usize).wrapping_add((id as usize).wrapping_mul(club::SIZE)))
}

/// Main contract of the person in the global CONTRACT_MANAGER (0 if none/out of range), also stored in the lookup
/// global 0xae1080.
pub(crate) unsafe fn main_contract_lookup(person: Staff) -> usize {
    let c = if read_u32(person.addr()) as i32 >= read_u32(G_STAFF_COUNT) as i32 {
        0
    } else {
        let k = read_u32(staff_state_entry(person)) as i32;
        if k < 0 { 0 } else { contract_at_index(read_u32(read_u32(G_CONTRACT_MANAGER) as usize), k) }
    };
    write_u32(G_CONTRACT_LOOKUP_RESULT, c as u32);
    c
}

/// Shows the contract_manager.cpp "Error" message box for source line `linha`, as the original routine does; the game
/// continues.
///
/// The text is "v%s %s.%s %d" at 0xae24d0 (`exe::crt_strtok` splits the path 0x9a8190, 0x90d130 the version; the original does
/// not pop its arguments, which are the rest of the format), then the box `exe::gui_show_message_box` and [0xb67a34] = 0.
pub(crate) unsafe fn show_contract_error_box(row: u32) {
    let version: unsafe extern "C" fn(*mut u8, *mut u8, u32) -> usize = core::mem::transmute(FN_UTILS_GET_VERSION_STRING);
    let format: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_CRT_SPRINTF);
    let (mut nome, mut ext) = ([0u8; 256], [0u8; 256]);
    exe::crt_strtok(0x9a8190, 0, 0, nome.as_mut_ptr(), ext.as_mut_ptr());
    let v = version(nome.as_mut_ptr(), ext.as_mut_ptr(), row);
    format(0xae24d0, 0x9870e8, v, nome.as_ptr(), ext.as_ptr(), row);
    exe::gui_show_message_box(0x9870e0, 0xae24d0, 0);
    write_u32(G_MOUSE_LEFT_BUTTON_DOWN, 0);
}

// The database routines all three call (by address; the ported ones go through the hook).
/// Calls the club's linked A/B team lookup (`exe::club_get_linked_b_team`); sets whether the club is the A team.
pub(crate) unsafe fn contract_manager_linked_b_team(club: usize, eh_a: *mut u32) -> usize {
    exe::club_get_linked_b_team(club, eh_a, 1)
}
/// Calls the exe's Staff set-squad-flags routine for the person.
pub(crate) unsafe fn set_squad_flags(person: Staff, squad: u32) {
    exe::staff_set_squad_flags(person, squad);
}
/// Calls Tactics remove_player_from_selection on G_TACTICS for the club and person.
pub(crate) unsafe fn remove_from_tactics_selection(club: usize, person: Staff, a: u32, b: u32) {
    exe::tactics_remove_player_from_selection(read_u32(G_TACTICS) as usize, club, person, a, b);
}
/// Calls PlayerStats archive_player_stats on G_PLAYER_STATS for the person and club.
pub(crate) unsafe fn contract_manager_archive_player_stats(person: Staff, a4: u32, club: i32) {
    exe::playerstats_archive_player_stats(read_u32(G_PLAYER_STATS) as usize, person, -1, 0, a4, club, 0);
}
/// Calls Database remove_staff_from_club (club, person, date, flags).
pub(crate) unsafe fn contract_manager_remove_staff_from_club(club: usize, person: Staff, data: usize, disable: u32, how_player: u32) {
    exe::database_remove_staff_from_club(club, person, data, disable, how_player);
}
/// Calls Database add_staff_to_club (club, person, job, date, flags).
pub(crate) unsafe fn add_staff_to_club(club: usize, person: Staff, job: u32, data: usize, reduzir: u32, write: u32) {
    exe::database_add_staff_to_club(club, person, job, data, reduzir, write);
}
/// Calls Database club_has_reserve_squad for the club.
pub(crate) unsafe fn club_has_reserve_squad(club: usize) -> u32 {
    exe::database_club_has_reserve_squad(club)
}
/// Recomputes the club's wage bill (Finance::update_wage_bill on its entry in G_FINANCE_TABLE).
pub(crate) unsafe fn update_club_wage_bill(club: usize) {
    exe::finance_update_wage_bill(exe::financetable_get_club_finance(read_u32(G_FINANCE_TABLE) as usize, club));
}
/// Assigns date origem to destino with the date operator (`exe::date_operator_3d`).
pub(crate) unsafe fn contract_manager_assign_date(target: usize, source: usize) {
    let mut ret = [0u8; 8];
    exe::date_operator_3d(target, (&mut ret) as *mut [u8; 8] as usize, source);
}

/// `CONTRACT_MANAGER::sign_loan_contract(contract)` (SEH frame with only a local date, no destructor): moves the person
/// to the loan club, marks the reserve bit in the main contract and stores the loan contract in her slot; recalculates
/// the wage bills. The person (+0) of the new loan contract and her club by the main contract (the record
/// `G_CONTRACT_LOOKUP_RESULT`); without it, nothing. Keeps the person's date `staff::DATE_JOINED_CLUB`, takes her off
/// the lists (`contract_manager_archive_player_stats` with the new club `.club()`), checks the main contract in the
/// array itself (without it, the box of line 0x16a9 and nothing more) and sets in it bit 0x40 of
/// `contract::CONTRACT_TYPE` (in the reserves): with a reserve team (`club_has_reserve_squad`), by the squad mark
/// `staff::PLAYING_SQUAD` & 1; with a partner club (`contract_manager_linked_b_team`), if the current club
/// (`.club_job()`) is not the owner; otherwise clears it. Notifies the new club
/// (`exe::virtual_staff_remove_virtual_players`), takes the person out of the current club's tactics
/// (`remove_from_tactics_selection` with 0 and 1), puts her into the new club as a player (`add_staff_to_club`, job 0xb
/// with today's date) and restores the date `staff::DATE_JOINED_CLUB`. The contract goes into the person's loan slot
/// (+4 of the 79-byte record): the one she already has; otherwise the first free one (−1) of the array, which takes the
/// index (and then the original leaves without redoing the wage bills); otherwise at the end (full: +100 slots, realloc
/// `exe::crt_realloc` or malloc `exe::crt_malloc`; without memory, the box of line 0x1708 and it goes on), through
/// STAFF_CONTRACT::operator= `contract_manager_operator`. Finally it redoes the wage bills of the owning club and the
/// new one.
/// Original: `CONTRACT_MANAGER::sign_loan_contract` (0x4d01e0, contract_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn sign_loan_contract(this: usize, contract: usize) {
    let contract = Contract(contract);
    let mut stored = [0u8; 8];
    exe::date_date_54a110((&mut stored) as *mut [u8; 8] as usize);
    let person = Staff((read_u32(G_STAFF_TABLE) as usize).wrapping_add((read_u32(contract.addr()) as usize).wrapping_mul(staff::SIZE)));
    let sheet = Contract(if person.is_null() { write_u32(G_CONTRACT_LOOKUP_RESULT, 0); 0 } else { main_contract_lookup(person) });
    if sheet.is_null() {
        return;
    }
    let owner = contract_manager_club_by_id(sheet.club() as u32);
    if owner.is_null() {
        return;
    }
    contract_manager_assign_date(stored.as_mut_ptr() as usize, person.addr() + staff::DATE_JOINED_CLUB);
    let new = contract_manager_club_by_id(contract.club() as u32);
    contract_manager_archive_player_stats(person, 1, read_u32(new.addr()) as i32);
    let main = Contract(if !person.is_null() && (read_u32(person.addr()) as i32) < read_u32(G_STAFF_COUNT) as i32 && (read_u32(staff_state_entry(person)) as i32) >= 0 {
        contract_at_index(read_u32(this), read_u32(staff_state_entry(person)) as i32)
    } else {
        0
    });
    if main.is_null() {
        show_contract_error_box(0x16a9);
        return;
    }
    covered!("cpp_2 sign loan");
    let m = main.addr() + contract::CONTRACT_TYPE;
    let reserve = if club_has_reserve_squad(owner.addr()) != 0 {
        read_byte_volatile(person.addr() + staff::PLAYING_SQUAD) & 1 == 0
    } else if contract_manager_linked_b_team(owner.addr(), core::ptr::null_mut()) != 0 {
        owner.addr() as u32 != (person.club_job().addr() as u32)
    } else {
        false
    };
    let cl = read_byte_volatile(m);
    write_u8(m, if reserve { cl | 0x40 } else { cl & 0xbf });
    exe::virtual_staff_remove_virtual_players(read_u32(G_VIRTUAL_STAFF) as usize, new, 0);
    remove_from_tactics_selection((person.club_job().addr() as u32) as usize, person, 0, 1);
    remove_from_tactics_selection((person.club_job().addr() as u32) as usize, person, 1, 1);
    add_staff_to_club(new.addr(), person, 0xb, G_CURRENT_DATE, 1, 0); // the player at the new club
    contract_manager_assign_date(person.addr() + staff::DATE_JOINED_CLUB, stored.as_ptr() as usize);
    let emp = read_u32(staff_state_entry(person) + 4) as i32;
    if emp > -1 {
        // simplification: the original copies inline, same as STAFF_CONTRACT::operator= (0x4cc810, ported)
        contract_manager_operator(contract_at_index(read_u32(this), emp), contract.addr());
    } else {
        let n = read_u32(this + contract_manager_fields::CONTRACT_COUNT) as i32;
        let array = read_u32(this);
        let mut i = 0i32;
        while i < n {
            if read_u32(contract_at_index(array, i)) as i32 == -1 {
                contract_manager_operator(contract_at_index(array, i), contract.addr());
                write_u32(staff_state_entry(person) + 4, i as u32);
                return; // the original exits without rebuilding the sheets
            }
            i += 1;
        }
        let cap = read_u32(this + contract_manager_fields::CONTRACT_CAPACITY) as i32;
        if n >= cap {
            let cap = cap + 100;
            write_u32(this + contract_manager_fields::CONTRACT_CAPACITY, cap as u32);
            let new_array = if array != 0 {
                exe::crt_realloc(array as usize, (cap * 0x50) as u32)
            } else {
                exe::crt_malloc((cap * 0x50) as u32)
            };
            write_u32(this, new_array as u32);
            if new_array == 0 {
                show_contract_error_box(0x1708);
            }
        }
        let n = read_u32(this + contract_manager_fields::CONTRACT_COUNT);
        write_u32(staff_state_entry(person) + 4, n);
        let target = contract_at_index(read_u32(this), n as i32);
        write_u32(this + contract_manager_fields::CONTRACT_COUNT, n + 1);
        exe::staff_contract_operator_3d(target, contract);
    }
    update_club_wage_bill(owner.addr());
    update_club_wage_bill(new.addr());
}

/// `CONTRACT_MANAGER::end_loan(person)`: takes the person out of the loan club, frees the loan contract, recalculates
/// the wage bills and returns her to the parent club with the squad mark. The loan club (`.club_job()`; null: the box
/// of line 0x1729), or its A team when it is the B team (`contract_manager_linked_b_team`). With the main contract in
/// the array itself (without it he is free; the original shows the box of line 0x1735): the record `G_CONTRACT_LOOKUP_RESULT` gives the owning club;
/// takes the person off the lists (`contract_manager_archive_player_stats` with the owner), the disputes
/// (`exe::discipline_restore_held_bans`), the loan club's tactics (`remove_from_tactics_selection` with 0 and 1); frees
/// the loan contract (−1 in the entry and in slot +4); removes her from the loan club's squad
/// (`contract_manager_remove_staff_from_club`); redoes the wage bills of the loan club and the owner; removes her from
/// the loan club's shortlist (`exe::shortlist_manager_find_club_shortlist_entry`,
/// `exe::shortlist_manager_update_staff_status` with 4). The person goes back to the owner (`.club_job()`) and to the
/// squad marks (`set_squad_flags`): with a reserve team (`club_has_reserve_squad`), 2 if the main contract has bit 0x40
/// of `contract::CONTRACT_TYPE`, otherwise 1; otherwise 1 and, with a partner club, she stays at the partner if she is
/// in its 50 slots. Status `staff::SQUAD_SELECTED_FOR` 0x10 becomes 4 (`euro_registration::PENDING_REREGISTRATION`).
/// Original: `CONTRACT_MANAGER::end_loan` (0x4d07e0, contract_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn end_loan(this: usize, person: usize) {
    let person = Staff(person);
    let mut club = (person.club_job().addr() as u32) as usize;
    if club == 0 {
        if on(Opt::SmarterLoans) {
            // as the daily pass does: only the loan contract goes
            core::mem::transmute::<usize, unsafe extern "thiscall" fn(usize, usize)>(0x4d0bd0)(this, person.addr());
            return;
        }
        show_contract_error_box(0x1729);
        return;
    }
    let mut eh_a = 0u32; // read only when 0x540a50 writes it
    if contract_manager_linked_b_team(club, &mut eh_a) != 0 && eh_a == 0 {
        club = contract_manager_linked_b_team(club, core::ptr::null_mut()); // o time A
    }
    let main = Contract(if !person.is_null() && (read_u32(person.addr()) as i32) < read_u32(G_STAFF_COUNT) as i32 && (read_u32(staff_state_entry(person)) as i32) >= 0 {
        contract_at_index(read_u32(this), read_u32(staff_state_entry(person)) as i32)
    } else {
        0
    });
    if main.is_null() {
        // fix (CORRECOES 31): the original shows the box and leaves the loan as it is, to be ended again the next day. With no
        // contract to go back to, he leaves the club he is lent to and is free
        let lent = person.club_job();
        fixed!("0x4d07e0", "the loan of player {} at club {} ends and he has no contract of his own: he is free", read_i32(person.addr()), read_i32(lent.addr()));
        remove_from_tactics_selection(lent.addr(), person, 0, 1);
        remove_from_tactics_selection(lent.addr(), person, 1, 1);
        contract_manager_remove_staff_from_club(lent.addr(), person, 0, 1, 0);
        remove_loan_contract(this, person.addr() as *const i32);
        person.set_club_job(Club(0));
        update_club_wage_bill(club);
        return;
    }
    covered!("cpp_2 end loan");
    let sheet = Contract(contract_at_index(read_u32(read_u32(G_CONTRACT_MANAGER) as usize), read_u32(staff_state_entry(person)) as i32));
    write_u32(G_CONTRACT_LOOKUP_RESULT, sheet.addr() as u32);
    let owner = if sheet.is_null() { 0 } else { (contract_manager_club_by_id(sheet.club() as u32)).addr() };
    contract_manager_archive_player_stats(person, 0, read_u32(owner) as i32);
    exe::discipline_restore_held_bans(read_u32(G_DISCIPLINE) as usize, person);
    remove_from_tactics_selection((person.club_job().addr() as u32) as usize, person, 0, 1);
    remove_from_tactics_selection((person.club_job().addr() as u32) as usize, person, 1, 1);
    let emp = read_u32(staff_state_entry(person) + 4) as i32;
    if emp != -1 {
        write_u32(contract_at_index(read_u32(this), emp), u32::MAX);
        write_u32(staff_state_entry(person) + 4, u32::MAX);
    }
    contract_manager_remove_staff_from_club((person.club_job().addr() as u32) as usize, person, 0, 1, 0);
    update_club_wage_bill(club);
    let f = main_contract_lookup(person);
    update_club_wage_bill(if f == 0 { 0 } else { (contract_manager_club_by_id(read_u32(f + contract::CLUB))).addr() });
    let list = read_u32(read_u32(G_TRANSFER_MANAGER) as usize + transfer_manager_fields::SHORTLIST_MANAGER) as usize;
    if exe::shortlist_manager_find_club_shortlist_entry(list, club, person, 0, 0) != 0 {
        (exe::shortlist_manager_update_staff_status(read_u32(read_u32(G_TRANSFER_MANAGER) as usize + transfer_manager_fields::SHORTLIST_MANAGER) as usize, person, club, 4, 0) as usize);
    }
    let f = main_contract_lookup(person);
    let owner_club = if f == 0 { 0 } else { (contract_manager_club_by_id(read_u32(f + contract::CLUB))).addr() };
    person.set_club_job(Club((owner_club as u32) as usize)); // the person returns to the owner
    if club_has_reserve_squad(owner_club) != 0 {
        set_squad_flags(person, if read_byte_volatile(main.addr() + contract::CONTRACT_TYPE) & 0x40 != 0 { 2 } else { 1 });
    } else {
        let partner = Club(contract_manager_linked_b_team((person.club_job().addr() as u32) as usize, core::ptr::null_mut()));
        set_squad_flags(person, 1);
        if !partner.is_null() {
            for k in 0..0x32 {
                if (partner.squad(k) as u32) as usize == person.addr() {
                    person.set_club_job(Club((partner.addr() as u32) as usize));
                }
            }
        }
    }
    if read_byte_volatile(person.addr() + staff::SQUAD_SELECTED_FOR) == 0x10 {
        person.set_squad_selected_for(euro_registration::PENDING_REREGISTRATION);
    }
}

/// `CONTRACT_MANAGER::toggle_squad_placement(person, club, out)`: moves the person between the club's first team and
/// reserves or between the club and its partner (A/B side), taking the loan contract into account; 0 with no room at
/// the destination. By the place (`exe::contract_manager_get_squad_placement`): 0 nothing. 1 and 2 (first team /
/// reserves at the club): on loan to another club (loan contract `contract::CLUB` with another club), it only clears
/// (1) or sets (2) bit 0x40 of `contract::CONTRACT_TYPE` of the main contract; otherwise squad mark 1 or 2
/// (`set_squad_flags`) and the club's tactics (`remove_from_tactics_selection` with 1 or 0). 3 (B team) and the others
/// (A team): the destination club is the club (3) or the partner (`contract_manager_linked_b_team`), stored in `out`;
/// with no room for the job (`staff::JOB_FOR_CLUB`, `exe::database_club_has_room_for_job`) it returns 0. On loan to
/// this club: she leaves the other's lists, squad and tactics and enters the destination with the job; with another
/// club's loan contract: toggles bit 0x40 and moves to the destination as a player (0xb); otherwise as the loaned one,
/// without storing. Returns 1 (also for a null club). Without a main contract the original reads [0x35] and crashes.
/// Original: `CONTRACT_MANAGER::toggle_squad_placement` (0x4cbd20, contract_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn toggle_squad_placement(this: usize, person: usize, club: usize, out: usize) -> u32 {
    let person = Staff(person);
    if club == 0 {
        return 1;
    }
    if out != 0 {
        write_u32(out, 0);
    }
    let l = exe::contract_manager_get_squad_placement(this, person, club);
    if l == 0 {
        return 1;
    }
    let in_band = |p: usize| p != 0 && (read_u32(p) as i32) < read_u32(G_STAFF_COUNT) as i32;
    // the loan contract (in the global CONTRACT_MANAGER) and the main one (in the array itself; 0 if none)
    let loan = |p: usize| {
        let k = read_u32(staff_state_entry(Staff(p)) + 4) as i32;
        if k < 0 { 0 } else { contract_at_index(read_u32(read_u32(G_CONTRACT_MANAGER) as usize), k) }
    };
    let main = |p: usize| {
        let k = read_u32(staff_state_entry(Staff(p))) as i32;
        if k < 0 { 0 } else { contract_at_index(read_u32(this), k) }
    };
    if l == 1 || l == 2 {
        if in_band(person.addr()) {
            let e = loan(person.addr());
            if e != 0 && read_u32(e + contract::CLUB) != read_u32(club) {
                let m = main(person.addr()) + contract::CONTRACT_TYPE;
                let cl = read_byte_volatile(m);
                write_u8(m, if l == 1 { cl & 0xbf } else { cl | 0x40 });
                return 1;
            }
        }
        covered!("cpp_2 change at the club");
        set_squad_flags(person, l as u32); // 1 principal, 2 reserva
        remove_from_tactics_selection(club, person, if l == 1 { 1 } else { 0 }, 1);
        return 1;
    }
    let (origem, target) = if l == 3 {
        (contract_manager_linked_b_team(club, core::ptr::null_mut()), club)
    } else {
        (club, contract_manager_linked_b_team(club, core::ptr::null_mut()))
    };
    if out != 0 {
        write_u32(out, target as u32);
    }
    // simplification: the original pushes the job in a register with garbage in the high bytes; 0x53b9a0 reads only the byte
    if exe::database_club_has_room_for_job(target, read_byte_volatile(person.addr() + staff::JOB_FOR_CLUB) as u32, person) == 0 {
        return 0;
    }
    if in_band(person.addr()) {
        let e = loan(person.addr());
        if e != 0 && read_u32(e + contract::CLUB) == read_u32(club) {
            // loaned to this club: passes from the other one to the destination with the role
            contract_manager_archive_player_stats(person, 0, -1);
            contract_manager_remove_staff_from_club(origem, person, 0, 1, 1);
            remove_from_tactics_selection(origem, person, 1, 1);
            remove_from_tactics_selection(origem, person, 0, 1);
            // simplification: the job goes with the high bytes of eax from 0x896c60; 0x53bd10 reads only the byte
            add_staff_to_club(target, person, read_byte_volatile(person.addr() + staff::JOB_FOR_CLUB) as u32, 0, 1, 1);
            return 1;
        }
        if in_band(person.addr()) && e != 0 {
            let m = main(person.addr()) + contract::CONTRACT_TYPE;
            let cl = read_byte_volatile(m);
            write_u8(m, if cl & 0x40 == 0 { cl | 0x40 } else { cl & 0xbf });
            covered!("cpp_2 change loaned");
            contract_manager_remove_staff_from_club(origem, person, 0, 0, 1);
            add_staff_to_club(target, person, 0xb, 0, 0, 1);
            return 1;
        }
    }
    covered!("cpp_2 change team");
    contract_manager_archive_player_stats(person, 0, -1);
    contract_manager_remove_staff_from_club(origem, person, 0, 1, 0);
    remove_from_tactics_selection(origem, person, 1, 1);
    remove_from_tactics_selection(origem, person, 0, 1);
    // simplification: the role goes with the high bytes of edx left by 0x896c60; 0x53bd10 reads only the byte
    add_staff_to_club(target, person, read_byte_volatile(person.addr() + staff::JOB_FOR_CLUB) as u32, 0, 1, 0);
    1
}

/// Volatile byte read (so a missing contract club crashes like the original).
pub(crate) unsafe fn read_u8_volatile(a: usize) -> u8 {
    // simplification: volatile because the original reads [0 + 0x53] when the contract’s club is missing (crashes like it)
    core::ptr::read_volatile(a as *const u8)
}

/// Club reputation as seen by a manager: weighted by the nation's league standard (or × 0.65 without nation), truncated
/// and capped above 0x203a.
pub(crate) unsafe fn perceived_club_reputation(club: Club) -> i16 {
    let r = club.reputation() as i32;
    let nation = Nation((club.nation().addr() as u32) as usize);
    let v = if !nation.is_null() {
        ftol((read_u8_volatile(nation.addr() + nation::LEAGUE_STANDARD) as i8 as i32 * r) as f64 * read_f64(rdata::F64_0_05))
    } else {
        ftol(r as f64 * read_f64(rdata::F64_0_65))
    } as i16;
    if v > 0x203a {
        (0x203a - ftol((v as i32 - 0x203a) as f64 * read_f64(rdata::F64_NEG_1_1))) as i16
    } else {
        v
    }
}

/// `staff_can_take_job(job, person)` (stdcall, ret 8): tells whether the person fits the job (6 to 15) by age, current
/// job and the player and non-player records; a null person: 0. Through the jump table 0x4cbaf4 (job − 6, 0..9;
/// outside: 0); 7, 12 and 14: 0; a null person: 0 (the non-player regen 0x7ab9f2 always asks with null). 6: aged 30
/// (`staff::AGE`) or more, a non-player (`.non_player()`), above 36, or with `staff::AMBITION` below 10 and the
/// player's `player_sheet::LEADERSHIP` 12 or more: 1; otherwise, a non-player in job 8, 6 or 5. 8: aged 30, a
/// non-player or above 36 or (`player_sheet::LEADERSHIP` ≥ 12 and `staff::AMBITION` < 10) outside jobs 5 and 10: 1;
/// otherwise as for 6. 9: a non-player in job 9. 10: a non-player in job 10 or with `staff::JOB_FOR_NATION` = 10. 11: a
/// player (`.player()`). 13 and 15: both player and non-player, or above 34, or aged 30 with `player_sheet::LEADERSHIP`
/// ≥ 12.
/// Original: `staff_can_take_job` (0x4cb990, contract_manager.cpp, stdcall, ret 8).
pub(crate) unsafe extern "stdcall" fn staff_can_take_job(job: u32, person: usize) -> u32 {
    let k = (job as u8 as i8 as i32).wrapping_sub(6);
    if k as u32 > 9 || k == 1 || k == 6 || k == 8 {
        return 0;
    }
    if person == 0 {
        covered!("cpp_4 null person");
        return 0; // null person
    }
    let p = Staff(person);
    let age = read_u8_volatile(p.addr() + staff::AGE) as i8;
    let not_player = p.non_player().addr() as u32;
    let function = read_u8_volatile(p.addr() + staff::JOB_FOR_CLUB);
    let strength = || read_u8_volatile((p.player().addr() as u32) as usize + player_sheet::LEADERSHIP) as i8; // +0x2f of the player
    // the common end (0x4cb9db): non-player in jobs 8, 6 or 5
    let common = || not_player != 0 && (function == 8 || function == 6 || function == 5);
    let r = match k {
        0 => {
            if age >= 0x1e {
                if not_player != 0 || age > 0x24 {
                    return 1;
                }
                if (read_u8_volatile(p.addr() + staff::AMBITION) as i8) < 0xa && strength() >= 0xc {
                    return 1;
                }
            }
            common()
        }
        2 => {
            if age < 0x1e {
                common()
            } else if not_player == 0 && age <= 0x24 && (strength() < 0xc || read_u8_volatile(p.addr() + staff::AMBITION) as i8 >= 0xa) {
                common()
            } else if function == 5 || function == 0xa {
                common()
            } else {
                true
            }
        }
        3 => not_player != 0 && function == 9,
        4 => not_player != 0 && (function == 0xa || read_u8_volatile(p.addr() + staff::JOB_FOR_NATION) == 0xa),
        5 => (p.player().addr() as u32) != 0,
        _ => {
            // 13 e 15
            let player = PlayerSheet((p.player().addr() as u32) as usize);
            !player.is_null() && (not_player != 0 || age > 0x22 || (age >= 0x1e && read_u8_volatile(player.addr() + player_sheet::LEADERSHIP) as i8 >= 0xc))
        }
    };
    r as u32
}

/// Days (0..400) from the date (day, unsigned year) to today (G_CURRENT_DATE), 365-day years.
pub(crate) unsafe fn contract_manager_days_since_date(day: usize, year: usize) -> i32 {
    let today = read_u16(G_CURRENT_DATE_YEAR) as i32;
    let a = read_u16(year) as i32;
    let d = (today - a) * 365 - read_i16(day) as i32 + read_i16(G_CURRENT_DATE) as i32;
    d.clamp(0, 400)
}

/// The morale drop (the original's byte `m`) after a bad match, or None when the routine exits without touching
/// anything (some null, the club's manager or assistant +0xcf/+0xd3, or outside job 0xb).
///
/// x = (rating +0xb − club reputation) + 50 × days at the club (since +0x3e, up to 400) + 417 × age − 31680. With the
/// contract days (since +0x2d) above 400 (never: the cap is 400) and age 24..31: + 250 × +0x57 + 5000; otherwise, with
/// +0x22 and the nation's reputation (+0x1a +0x8e) above 3500 and under 32 years old: + 250 × +0x57 + 25 × +0x22 +
/// 2500; otherwise by the contract band (+0x4f >> 4): 1: + 250 × +0x57 + 5000; 2: + 125 × +0x57 + 2500; 3: + 1000 ×
/// +0x3e; in these cases at most 15000.
///
/// y = 1 − x × (6.667e-4 if x < 0, otherwise 6e-5), between 0.1 and 10; m = ftol((+0x3e + 4) / y + 0.5) (byte). Double
/// precision; the constants come from .rdata.
pub(crate) unsafe fn match_morale_drop(person: Staff, club: Club, contract: Contract) -> Option<i8> {
    if contract.is_null() || club.is_null() || person.is_null() {
        return None;
    }
    if person.addr() == (club.manager().addr() as u32) as usize || person.addr() == (club.assistant_manager() as u32) as usize || read_u8_volatile(person.addr() + staff::JOB_FOR_CLUB) != 0xb {
        return None;
    }
    let a = contract_manager_days_since_date(person.addr() + staff::DATE_JOINED_CLUB, person.addr() + staff::DATE_JOINED_CLUB_YEAR);
    let b = contract_manager_days_since_date(contract.addr() + contract::CONTRACT_EXPIRES, contract.addr() + contract::CONTRACT_EXPIRES_YEAR);
    let age = read_u8_volatile(person.addr() + staff::AGE) as i8;
    let player = PlayerSheet((person.player().addr() as u32) as usize);
    let dif = player.current_reputation() as i32 - club.reputation() as i32;
    let mut x = ((dif as f64 + (a * 50) as f64) + age as f64 * read_f64(rdata::F64_417)) - read_f64(rdata::F64_31680);
    let c57 = read_u8_volatile(person.addr() + staff::AMBITION) as i8 as i32;
    let ceiling = read_f32(rdata::F32_15000) as f64;
    let limitar = |x: f64| if x >= ceiling { ceiling } else { x };
    let al = read_u8_volatile(person.addr() + staff::INT_APPS);
    if b > 0x190 && age > 0x17 && age < 0x20 {
        x = limitar(x + (c57 * 250) as f64 + read_f32(rdata::F32_5000) as f64); // never: b goes up to 400;
    } else if al != 0 && read_i16((person.nation().addr() as u32) as usize + nation::REPUTATION) > 0xdac && age < 0x20 {
        x = limitar(x + (c57 * 250 + al as i32 * 25) as f64 + read_f32(rdata::F32_2500) as f64);
    } else {
        match (read_u8_volatile(contract.addr() + contract::SQUAD_STATUS) >> 4) as i8 {
            1 => x = limitar(x + (c57 * 250) as f64 + read_f32(rdata::F32_5000) as f64),
            2 => x = limitar(x + (c57 * 125) as f64 + read_f32(rdata::F32_2500) as f64),
            3 => x = limitar(x + (read_u8_volatile(contract.addr() + contract::UNHAPPY_FLAG) as i8 as i32 * 1000) as f64),
            _ => {}
        }
    }
    let y = if !(x >= read_f64(rdata::F64_0)) { x * read_f64(rdata::F64_0_0006666666667) } else { x * read_f64(rdata::F64_6ENEG_05) };
    let mut y = read_f64(rdata::F64_1) - y;
    if !(y >= read_f64(rdata::F64_0_1)) {
        y = read_f64(rdata::F64_0_1);
    } else if y > read_f64(rdata::F64_10) {
        y = read_f64(rdata::F64_10);
    }
    let d = (read_u8_volatile(contract.addr() + contract::UNHAPPY_FLAG) as i8 as i32 + 4) as f64;
    Some(ftol(d / y + read_f64(rdata::F64_0_5)) as u8 as i8)
}

/// Morale minus m, clamped to -100..100 (byte sum when it fits).
pub(crate) fn lowered_morale(morale: i8, m: i8) -> i8 {
    let minus = m.wrapping_neg();
    let s = morale as i32 + minus as i32;
    if s > 100 {
        100
    } else if s < -100 {
        -100
    } else {
        morale.wrapping_add(minus)
    }
}

/// Club of the person's main contract (null if none); stores the contract in G_CONTRACT_LOOKUP_RESULT like the
/// original.
pub(crate) unsafe fn club_of_main_contract(person: Staff) -> Club {
    let c = Contract(if read_u32(person.addr()) as i32 >= read_u32(G_STAFF_COUNT) as i32 {
        0
    } else {
        let k = read_u32((read_u32(G_STAFF_STATE_TABLE) as usize).wrapping_add((read_u32(person.addr()) as usize).wrapping_mul(staff_state::SIZE))) as i32;
        if k < 0 { 0 } else { (read_u32(read_u32(G_CONTRACT_MANAGER) as usize) as usize).wrapping_add((k as usize).wrapping_mul(0x50)) }
    });
    write_u32(G_CONTRACT_LOOKUP_RESULT, c.addr() as u32);
    if c.is_null() { Club(0) } else { Club((read_u32(G_CLUB_TABLE) as usize).wrapping_add(((c.club() as u32) as usize).wrapping_mul(club::SIZE))) }
}

/// Whether the transfer window is open for the club of the person's contract.
///
/// The key nation index (`0x669340` of the club's nation; with no nation, the low byte of the club pointer that the
/// original routine reads from the argument slot) gives the two dates of table `0xb63d8a` (72 bytes per nation): true
/// when today is after the first and before the second.
pub(crate) unsafe fn transfer_window_open(person: Staff, club: Club) -> bool {
    let c1 = Club((club_of_main_contract(person)).addr());
    let k = if (c1.nation().addr() as u32) != 0 {
        let c2 = Club((club_of_main_contract(person)).addr());
        exe::key_nation_index_of_nation((c2.nation().addr() as u32) as usize)
    } else {
        // simplification: the original reads the low byte of the slot of the `clube` argument (the pointer), not an index
        club.addr() as u8 as i8
    };
    if k < 0 || k >= 0x23 {
        return false;
    }
    let t = G_LEAGUE_WORLD_CUP_START_DATE + (k as usize) * 0x48;
    let day = read_i16(G_CURRENT_DATE);
    let year = read_u16(G_CURRENT_DATE_YEAR);
    let year_of = |a: usize| read_u16(a);
    let after = (day > read_i16(t) && year == year_of(t + 2)) || year > year_of(t + 2);
    let before = (day < read_i16(t + 0xf) && year == year_of(t + 0x11)) || year < year_of(t + 0x11);
    after && before
}

/// `contract_manager_lower_match_morale(person, club, contract)`: lowers the player's contract morale after a poor
/// match (by rating, reputation, time at the club, age and contract band) and, with very low morale, may add the
/// wants-to-leave or lack-of-games grievance; injured, on loan or retiring clears the grievances. The drop `m`
/// (match_morale_drop). Injured (`exe::injury_get_player_injury_status`), on loan (loan contract), retiring
/// (`exe::player_regen_get_retirement_status`), under 18 or with `contract::LEAVING_ON_BOSMAN`: clears grievances 4 and
/// 0x10 (`exe::staff_contract_clear_grievances`). Otherwise, with m > 5 and morale − m below −30 − `staff::LOYALTY`:
/// above 21 years old, stronger (`.current_reputation()`) than the club and above 2250, or with potential
/// (`.world_reputation()`) above reputation − 1500 and above 500 with draw(`staff::AMBITION`) ≠ 0 and
/// `contract::HAPPINESS` negative: in the transfer window of the contract club, grievance 4
/// (`exe::staff_contract_clear_grievances` and `exe::staff_contract_apply_event_flags` with 4); in the first team
/// (`exe::contract_manager_get_squad_placement` = 1), rating above 1250, more than 23 years old and
/// draw(`staff::LOYALTY` + 5) = 0: grievance 0x10; up to 21 years old, in the first team with draw(`staff::AMBITION`) >
/// 5, stronger than the club and above 1250: grievance 0x10. Finally the happiness in the contract (`contract::MORALE`)
/// drops by m, kept between −100 and 100.
/// Original: `contract_manager_lower_match_morale` (0x4cb250, contract_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn contract_manager_lower_match_morale(this: usize, person: usize, club: usize, contract: usize) {
    let contract = Contract(contract);
    let person = Staff(person);
    let club = Club(club);
    let Some(m) = match_morale_drop(person, club, contract) else {
        return;
    };
    let loaned = || {
        if read_u32(person.addr()) as i32 >= read_u32(G_STAFF_COUNT) as i32 {
            return false;
        }
        let k = read_u32((read_u32(G_STAFF_STATE_TABLE) as usize).wrapping_add((read_u32(person.addr()) as usize).wrapping_mul(staff_state::SIZE)) + 4) as i32;
        k >= 0 && (read_u32(read_u32(G_CONTRACT_MANAGER) as usize) as usize).wrapping_add((k as usize).wrapping_mul(0x50)) != 0
    };
    let age = read_u8_volatile(person.addr() + staff::AGE) as i8;
    if exe::injury_get_player_injury_status(read_u32(G_INJURY) as usize, person) != 0 || loaned() || exe::player_regen_get_retirement_status(read_u32(G_PLAYER_REGEN) as usize, person) != 0
        || age < 0x12 || read_u8_volatile(contract.addr() + contract::LEAVING_ON_BOSMAN) != 0 {
        if contract.grievances() & 4 != 0 {
            exe::staff_contract_clear_grievances(contract, 4);
        }
        if read_u8_volatile(contract.addr() + contract::GRIEVANCES) & 0x10 != 0 {
            exe::staff_contract_clear_grievances(contract, 0x10);
        }
    } else if m > 5 && (read_u8_volatile(contract.addr() + contract::MORALE) as i8 as i32 - m as i32) < -30 - read_u8_volatile(person.addr() + staff::LOYALTY) as i8 as i32 {
        let player = PlayerSheet((person.player().addr() as u32) as usize);
        if age > 0x15 {
            let rating = player.current_reputation();
            if rating > club.reputation() && rating > 0x8ca {
                if transfer_window_open(person, club) {
                    covered!("cpp_4 complaint in the window");
                    exe::staff_contract_clear_grievances(contract, 4);
                    exe::staff_contract_apply_event_flags(contract, 4, 0);
                }
            } else {
                let mut done = false;
                if exe::contract_manager_get_squad_placement(this, person, club) == 1 && player.current_reputation() > 0x4e2 && age > 0x17
                    && random(read_u8_volatile(person.addr() + staff::LOYALTY) as i8 as i32 + 5) == 0 {
                    exe::staff_contract_clear_grievances(contract, 4);
                    exe::staff_contract_apply_event_flags(contract, 0x10, 0);
                    done = true;
                }
                if !done {
                    let pot = player.world_reputation();
                    if (pot as i32) > club.reputation() as i32 - 0x5dc && pot > 0x1f4
                        && random(read_u8_volatile(person.addr() + staff::AMBITION) as i8 as i32) != 0 && (read_u8_volatile(contract.addr() + contract::HAPPINESS) as i8) < 0
                        && transfer_window_open(person, club) {
                        exe::staff_contract_clear_grievances(contract, 4);
                        exe::staff_contract_apply_event_flags(contract, 4, 0);
                    }
                }
            }
        } else if exe::contract_manager_get_squad_placement(this, person, club) == 1 && random(read_u8_volatile(person.addr() + staff::AMBITION) as i8 as i32) > 5
            && player.current_reputation() > club.reputation() && player.current_reputation() > 0x4e2 {
            exe::staff_contract_clear_grievances(contract, 4);
            exe::staff_contract_apply_event_flags(contract, 0x10, 0);
        }
    }
    let p = (contract.addr() + contract::MORALE) as *mut i8;
    *p = lowered_morale(*p, m); // a moral cai
}

/// Address of the person's 79-byte staff state record (+0 main contract index, -1 none).
pub(crate) unsafe fn main_contract_slot(person: usize) -> usize {
    read_usize(G_STAFF_STATE_TABLE).wrapping_add(read_usize(person).wrapping_mul(staff_state::SIZE))
}

/// `CONTRACT_MANAGER::remove_contract(person)`: frees the person's main contract entry, puts −1 in her slot of the
/// 79-byte record and recalculates the wage bill of the contract's club. With the main contract (index in the person's
/// 79-byte record), it frees its entry (+0 = −1 in the CONTRACT_MANAGER's 0x50-byte vector), puts −1 in the person's
/// slot and redoes the wage bill (`exe::finance_update_wage_bill`) of the finances
/// (`exe::financetable_get_club_finance`) of the contract club (`.club()`). Without a contract: nothing.
/// Original: `CONTRACT_MANAGER::remove_contract` (0x4d0b50, contract_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn remove_contract(this: usize, person: usize) {
    let index = read_i32(main_contract_slot(person));
    if index == -1 {
        return;
    }
    let e = Contract(read_usize(this).wrapping_add((index as usize).wrapping_mul(0x50)));
    let id_club = e.club();
    write_usize(e.addr(), usize::MAX);
    let club = read_usize(G_CLUB_TABLE).wrapping_add(id_club.wrapping_mul(club::SIZE));
    covered!("cpo_2 remove contract");
    write_usize(main_contract_slot(person), usize::MAX); // the person is left without a contract
    let f = exe::financetable_get_club_finance(read_usize(G_FINANCE_TABLE), club);
    if f != 0 {
        exe::finance_update_wage_bill(f);
    }
}

/// `CONTRACT_MANAGER::resubmit_held_offers(id)`: resubmits the person's held offers as live offers, removes each one
/// from the list and returns how many. It walks the held offers list (`contract_manager_fields::HELD_OFFERS`) and, for
/// each one of person `id` (+0): with the transfer (`contract_offer::TRANSFER_OFFER_SLOT`,
/// `exe::transfer_manager_get_offer_slot` over `G_TRANSFER_MANAGER`) whose serial (`.serial()`) is the one the offer
/// kept (`contract_offer::TRANSFER_OFFER_SERIAL`), it sets state 0xf (`offer_status::COLLAPSED`) to 8
/// (`offer_status::AWAITING_PLAYER_DECISION`) and resubmits the offer (`exe::contract_manager_add_contract_offer` with
/// the slot, the serial, byte `contract_offer::JOB`, 1, 1, 0); without a transfer
/// (`contract_offer::TRANSFER_OFFER_SLOT` = −1) it resubmits with −1, −1. It removes the offer from the list
/// (`exe::llist_remove`) and counts it. Byte `contract_offer::JOB` is pushed in the whole register (the upper bits of
/// whatever was in it: the pointer read or −1). Returns how many.
/// Original: `CONTRACT_MANAGER::resubmit_held_offers` (0x4cf4a0, contract_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn resubmit_held_offers(this: usize, id: usize) -> u32 {
    let list = Llist(read_usize(this + contract_manager_fields::HELD_OFFERS));
    if list.is_null() {
        return 0;
    }
    list.set_cursor(list.head());
    let mut n = 0u32;
    let mut item = exe::llist_get_next(read_usize(this + contract_manager_fields::HELD_OFFERS));
    while item != 0 {
        if read_usize(item) == id {
            let t = read_usize(item + contract_offer::TRANSFER_OFFER_SLOT);
            let byte = read_u8(item + contract_offer::JOB) as u32;
            if t as i32 != -1 {
                let p = exe::transfer_manager_get_offer_slot(read_usize(G_TRANSFER_MANAGER), (t) as i32);
                if p != 0 {
                    let q = Offer(read_usize(p));
                    if !q.is_null() && q.serial() == read_usize(item + contract_offer::TRANSFER_OFFER_SERIAL) {
                        if q.status() == offer_status::COLLAPSED {
                            q.set_status(offer_status::AWAITING_PLAYER_DECISION);
                        }
                        covered!("cpo_2 resend offer");
                        exe::contract_manager_add_contract_offer(this, (item) as usize as *mut u8, t, read_usize(item + contract_offer::TRANSFER_OFFER_SERIAL), (q.addr() as u32 & 0xffff_ff00) | byte, 1, 1, 0); // with the transfer
                    }
                }
            } else {
                exe::contract_manager_add_contract_offer(this, (item) as usize as *mut u8, usize::MAX, usize::MAX, 0xffff_ff00 | byte, 1, 1, 0);
            }
            exe::llist_remove(read_usize(this + contract_manager_fields::HELD_OFFERS), item);
            n += 1;
        }
        item = exe::llist_get_next(read_usize(this + contract_manager_fields::HELD_OFFERS));
    }
    n
}

/// `contract_manager_season_end_month(club)` (stdcall, ret 4; SEH frame without a destructor on the normal path): the
/// (exe::date_get_month(0..11) as u32) of the date ten days after the end of the season of the club's nation.
///
/// The club's season end date (Date() `exe::date_date_54a110` and `key_nation_club_in_season` with 0), plus 10 days (`exe::date_add_days`), and its (exe::date_get_month(`exe::date_get_month`) as u32).
/// Returns the eax of `exe::date_get_month` (the month 0..11).
/// Original: `contract_manager_season_end_month` (0x4d45f0, contract_manager.cpp, stdcall, ret 4).
pub(crate) unsafe extern "stdcall" fn contract_manager_season_end_month(club: usize) -> u32 {
    let mut d1 = [0u32; 2];
    let mut d2 = [0u32; 2];
    exe::date_date_54a110((d1.as_mut_ptr()) as usize);
    exe::key_nation_club_in_season(club, 0, (d1.as_mut_ptr()) as *mut u32 as usize);
    let p = exe::date_add_days((d1.as_mut_ptr()) as usize, (d2.as_mut_ptr()) as usize, (0xa) as u32); // dez dias depois
    exe::date_get_month(p) as u32 
}

/// Shows the CONTRACT_MANAGER "cannot create space" box for a line and text; the game continues.
///
/// Text "v%s %s.%s %d (%s)" (version 0x90d130, name and extension of contract_manager.cpp 0x9a8190, `linha`, `texto`)
/// at 0xae24d0; the title "Memory Allocation Error" (0x9a8108) translated (0x66f4e0) at 0xae28bc, the body 0x9a7ff8
/// with the text at 0xae26c4, and the box `exe::gui_show_message_box`. The game continues ([0xb67a34] stays as it is).
pub(crate) unsafe fn show_cannot_create_space_box(row: u32, text: usize) {
    let version: unsafe extern "C" fn(*mut u8, *mut u8, u32, usize) -> usize = core::mem::transmute(FN_UTILS_GET_VERSION_STRING);
    let format: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_CRT_SPRINTF);
    let translate: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_LANGLIB_SPRINTF);
    let (mut nome, mut ext) = ([0u8; 256], [0u8; 256]);
    exe::crt_strtok(0x9a8190, 0, 0, nome.as_mut_ptr(), ext.as_mut_ptr());
    let s = version(nome.as_mut_ptr(), ext.as_mut_ptr(), row, text);
    format(0xae24d0, 0x9a8120, s, nome.as_ptr(), ext.as_ptr(), row, text);
    translate(0xae28bc, 0x9a8108);
    translate(0xae26c4, 0x9a7ff8, 0xae24d0usize);
    exe::gui_show_message_box(0xae28bc, 0xae26c4, 0);
}

/// `CONTRACT_MANAGER::get_free_staff_contract_space(so_in_end)`: returns the slot in the contract vector (0x50-byte
/// records at [this], capacity `contract_manager_fields::CONTRACT_CAPACITY`, count
/// `contract_manager_fields::CONTRACT_COUNT`). Without `so_in_end`, the first empty slot (person +0 = −1); otherwise
/// (or with no empty slot) the one at the end: when full it grows by 200 at a time (realloc `exe::crt_realloc`, or
/// malloc `exe::crt_malloc` without a vector; without memory, box 0x175 and −1) and the count goes up. Returns the
/// index. Both callers (the contract creation 0x4c7560 and `add_staff_contract`) pass 1.
/// Original: `CONTRACT_MANAGER::get_free_staff_contract_space` (0x4c79a0, contract_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn get_free_staff_contract_space(this: usize, so_in_end: u32) -> i32 {
    if so_in_end == 0 {
        let n = read_usize(this + contract_manager_fields::CONTRACT_COUNT) as i32;
        let p = read_usize(this);
        let mut i = 0i32;
        while i < n {
            if read_usize(p.wrapping_add((i as usize).wrapping_mul(0x50))) as i32 == -1 {
                return i;
            }
            i += 1;
        }
    }
    if read_usize(this + contract_manager_fields::CONTRACT_COUNT) == read_usize(this + contract_manager_fields::CONTRACT_CAPACITY) {
        let cap = read_usize(this + contract_manager_fields::CONTRACT_CAPACITY).wrapping_add(200);
        let p = read_usize(this);
        write_usize(this + contract_manager_fields::CONTRACT_CAPACITY, cap);
        let q = if p != 0 {
            exe::crt_realloc(p, cap.wrapping_mul(0x50) as u32)
        } else {
            exe::crt_malloc(cap.wrapping_mul(0x50) as u32)
        };
        write_usize(this, q);
        if q == 0 {
            show_cannot_create_space_box(0x175, 0x9a81c4);
            return -1;
        }
    }
    let n = read_usize(this + contract_manager_fields::CONTRACT_COUNT).wrapping_add(1);
    write_usize(this + contract_manager_fields::CONTRACT_COUNT, n); // one more slot
    (n as i32).wrapping_sub(1)
}

/// `CONTRACT_MANAGER::add_staff_contract(person, value)`: takes the appended slot for a new person (hired manager,
/// regen), links the person to it and generates the initial contract. The slot at the end
/// (`exe::contract_manager_get_free_staff_contract_space` with 1); without a slot, nothing. Links the person to the
/// slot (index +0 of her 0x4f-byte record in `G_STAFF_STATE_TABLE`), puts her id in the contract (+0) and generates the
/// initial contract (`exe::staff_contract_generate_initial_contract` with the value). Called by the manager hiring
/// (0x68f9c0, MANAGER_MANAGER::daily_update) and by the regen that signs with a club (`player_regen_sign_for_club`).
/// Returns the original's eax (that of `exe::staff_contract_generate_initial_contract`, or the negative index); the
/// callers do not read it.
/// Original: `CONTRACT_MANAGER::add_staff_contract` (0x4c7950, contract_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn add_staff_contract(this: usize, person: usize, value: u32) -> u32 {
    let i = exe::contract_manager_get_free_staff_contract_space(this, 1);
    if i < 0 {
        return i as u32;
    }
    covered!("cpl_4 person contract");
    write_usize(read_usize(G_STAFF_STATE_TABLE).wrapping_add(read_usize(person).wrapping_mul(staff_state::SIZE)), i as usize); // the person points to the slot
    let c = read_usize(this).wrapping_add((i as usize).wrapping_mul(0x50));
    write_usize(c, read_usize(person));
    exe::staff_contract_generate_initial_contract(c, person, value) // the person’s value
}

/// The reminder dates (type 2) that a type-1 decision date gets before it, from the contract morale; returns up to two
/// dates and the count.
///
/// With a player record (+0x61), L = contract morale (+0x44) + 100 (8 bits; the contract via the table [0xae2d0c], as
/// `exe::contract_manager_get_contract` inline: without a contract the original routine reads address 0x44 and crashes, as here); L ≤ 0x50 no
/// reminder; L > 0x96 one reminder L × 90 / 200 days before; and one L / 4 days before (without a player record, L =
/// 100).
///
/// The dates come from Date::sub_days (0x54c8e0), in the original's order.
pub(crate) unsafe fn decision_reminder_dates(this: usize, person: Staff, data: usize, kind: u8) -> ([[u8; 8]; 2], usize) {
    let mut v = [[0u8; 8]; 2];
    let mut k = 0usize;
    if kind != 1 {
        return (v, k);
    }
    let mut l: u8 = 100;
    if !person.player().is_null() {
        let id = read_usize(person.addr()) as i32;
        let c = Contract(if person.is_null() || id >= read_usize(G_STAFF_COUNT) as i32 {
            0
        } else {
            let i = read_usize(read_usize(G_STAFF_STATE_TABLE).wrapping_add((id as usize).wrapping_mul(staff_state::SIZE))) as i32;
            if i < 0 { 0 } else { read_usize(this).wrapping_add((i as usize).wrapping_mul(0x50)) }
        });
        l = (c.morale() as u8).wrapping_add(100);
        if l <= 0x50 {
            return (v, k);
        }
        if l > 0x96 {
            let mut t = [0u8; 8];
            let r = exe::date_sub_days(data, (t.as_mut_ptr()) as *mut u8 as usize, (l as u32 * 90) / 200);
            v[k] = core::ptr::read_unaligned(r as *const [u8; 8]);
            k += 1;
        }
    }
    let mut t = [0u8; 8];
    let r = exe::date_sub_days(data, (t.as_mut_ptr()) as *mut u8 as usize, (l as u32 * 50) / 200);
    v[k] = core::ptr::read_unaligned(r as *const [u8; 8]);
    k += 1;
    (v, k)
}

/// `CONTRACT_MANAGER::add_decision_date(person, data, slice, kind)`: appends an entry to the 14-byte decision date
/// vector; type 1 first adds type 2 reminders from the contract morale. Appends to the 14-byte vector
/// `contract_manager_fields::DECISION_DATES` (capacity `contract_manager_fields::DECISION_CAPACITY`, count
/// `contract_manager_fields::DECISION_COUNT`; it grows by 100 at a time when the count passes capacity − 4, realloc
/// `exe::crt_realloc` or malloc `exe::crt_malloc`; without memory, box 0x103e and nothing) the entry (person id +0,
/// date `decision_date::DATE`, time slice of the day `decision_date::SLICE`, type `decision_date::KIND`). Type 1 is
/// preceded by the type 2 reminders (`decision_reminder_dates`), without a slice (`decision_date::SLICE` is left as it
/// is). Called by the offers: the person's decision (`schedule_offer_decision`,
/// `exe::contract_manager_resolve_contract_offers`). The date copies (`exe::date_operator_3d`, with no other effect)
/// become 8-byte copies.
/// Original: `CONTRACT_MANAGER::add_decision_date` (0x4cd6d0, contract_manager.cpp, thiscall, ret 0x10).
pub(crate) unsafe extern "thiscall" fn add_decision_date(this: usize, person: usize, data: usize, slice: u32, kind: u32) {
    covered!("cpl_4 decision date");
    if read_usize(this + contract_manager_fields::DECISION_COUNT) as i32 > (read_usize(this + contract_manager_fields::DECISION_CAPACITY) as i32).wrapping_sub(4) {
        let cap = read_usize(this + contract_manager_fields::DECISION_CAPACITY).wrapping_add(100);
        write_usize(this + contract_manager_fields::DECISION_CAPACITY, cap);
        let p = read_usize(this + contract_manager_fields::DECISION_DATES);
        let q = if p != 0 {
            exe::crt_realloc(p, cap.wrapping_mul(14) as u32)
        } else {
            exe::crt_malloc(cap.wrapping_mul(14) as u32)
        };
        write_usize(this + contract_manager_fields::DECISION_DATES, q);
        if q == 0 {
            show_cannot_create_space_box(0x103e, 0x9a83e0);
            return;
        }
    }
    let (lembretes, k) = decision_reminder_dates(this, Staff(person), data, kind as u8);
    for d in &lembretes[..k] {
        let n = read_usize(this + contract_manager_fields::DECISION_COUNT);
        let e = read_usize(this + contract_manager_fields::DECISION_DATES).wrapping_add(n.wrapping_mul(14));
        write_usize(e, read_usize(person));
        core::ptr::write_unaligned((e + decision_date::DATE) as *mut [u8; 8], *d);
        write_u8(e + decision_date::KIND, 2);
        write_usize(this + contract_manager_fields::DECISION_COUNT, n.wrapping_add(1));
    }
    let n = read_usize(this + contract_manager_fields::DECISION_COUNT);
    let e = read_usize(this + contract_manager_fields::DECISION_DATES).wrapping_add(n.wrapping_mul(14));
    write_usize(e, read_usize(person));
    write_u8(e + decision_date::SLICE, slice as u8);
    core::ptr::write_unaligned((e + decision_date::DATE) as *mut [u8; 8], core::ptr::read_unaligned(data as *const [u8; 8]));
    write_u8(e + decision_date::KIND, kind as u8);
    write_usize(this + contract_manager_fields::DECISION_COUNT, n.wrapping_add(1)); // the decision date
}

// simplification: all three reallocate (and 0x4c7950 generates the contract through 0x85e960); they do not run twice. The comparer builds
// the plan beforehand, runs only the original and checks; Rust mode and the career prove the copies.

/// The person's contract with the club whose relegation clause (+0x1f = 1) is still to trigger, else 0.
pub(crate) unsafe fn contract_with_relegation_clause(this: usize, club: usize, p: usize) -> usize {
    if p == 0 || read_usize(p) as i32 >= read_usize(G_STAFF_COUNT) as i32 {
        return 0;
    }
    let i = read_usize(read_usize(G_STAFF_STATE_TABLE).wrapping_add(read_usize(p).wrapping_mul(staff_state::SIZE))) as i32;
    if i < 0 {
        return 0;
    }
    let c = Contract((i as usize).wrapping_mul(80).wrapping_add(read_usize(this)));
    if c.is_null() || c.club() != read_usize(club) || c.relegation_rc() != 1 {
        return 0;
    }
    c.addr()
}

/// The club and its linked B team (a B club or null gives none: the A club handles both).
pub(crate) unsafe fn club_and_b_team(club: usize) -> [usize; 2] {
    if club == 0 {
        return [0, 0];
    }
    let mut eh_a = 0u32;
    let p = exe::club_get_linked_b_team(club, &mut eh_a, 1);
    if p != 0 && eh_a == 0 {
        return [0, 0];
    }
    [club, p]
}

/// `CONTRACT_MANAGER::trigger_relegation_clauses(club, league)`: triggers the relegation clauses at a relegated club.
/// At the relegated club and at its partner (A/B team), each of the 50 staff and squad members (`club::SQUAD`) with a
/// relegation clause still to be triggered in the contract with the club (`.relegation_rc()` = 1) goes to 2 and the
/// news is posted (`exe::transfer_manager_post_release_clause_activated_news` over `G_TRANSFER_MANAGER` with type 3).
/// Original: `CONTRACT_MANAGER::trigger_relegation_clauses` (0x4cd030, contract_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn trigger_relegation_clauses(this: usize, club: usize, league: usize) {
    for c in club_and_b_team(club) {
        if c == 0 {
            continue;
        }
        for k in 0..50 {
            let p = read_usize(c + club::SQUAD + k * 4);
            let contract = Contract(contract_with_relegation_clause(this, c, p));
            if !contract.is_null() {
                covered!("cpk_3 relegation clause");
                contract.set_relegation_rc(2); // the triggered clause
                exe::transfer_manager_post_release_clause_activated_news(read_usize(G_TRANSFER_MANAGER), p, league, 3, contract);
            }
        }
    }
}

/// First contract offer in list l (cursor untouched) from person p (+0) to club c (+4).
pub(crate) unsafe fn first_offer_for_staff_club(l: usize, p: usize, c: usize) -> Option<usize> {
    list_items_capped(l).into_iter().find(|&e| read_usize(e) == p && read_usize(e + contract_offer::CLUB_ID) == c)
}

/// `CONTRACT_MANAGER::remove_contract_offer(person, club)`: removes the person's first offer to the club. The first
/// offer in the list (`contract_manager_fields::CONTRACT_OFFERS`) of the person to the club (ids): returns the record
/// reservation (`contract_offer::RESERVED_RECORD` ≠ −1: `exe::player_regen_add_spare_non_player_record` over
/// `G_PLAYER_REGEN` with `contract_offer::RESERVED_RECORD_ARG1`, `contract_offer::RESERVED_RECORD_ARG2`), clears the
/// agreed-contract flag if it was agreed (`contract_offer::STATE` = 2:
/// `exe::transfer_manager_clear_agreed_contract_flag`), leaves the list (`exe::llist_remove`) and the person's pending
/// count (+8 of the 79-byte record in `G_STAFF_STATE_TABLE`) drops by one.
/// Original: `CONTRACT_MANAGER::remove_contract_offer` (0x4cca70, contract_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn remove_contract_offer(this: usize, person: *const u32, club: *const u32) {
    let (c, p) = (*club as usize, *person as usize);
    let l = Llist(read_usize(this + contract_manager_fields::CONTRACT_OFFERS));
    if l.is_null() {
        return;
    }
    l.set_cursor(l.head());
    let mut e = exe::llist_get_next(l);
    while e != 0 && !(read_usize(e) == p && read_usize(e + contract_offer::CLUB_ID) == c) {
        e = exe::llist_get_next(l);
    }
    if e == 0 {
        return;
    }
    covered!("cpk_3 remove contract offer");
    let reserve = read_usize(e + contract_offer::RESERVED_RECORD);
    if reserve as i32 != -1 {
        exe::player_regen_add_spare_non_player_record(read_usize(G_PLAYER_REGEN), reserve, read_usize(e + contract_offer::RESERVED_RECORD_ARG1), read_usize(e + contract_offer::RESERVED_RECORD_ARG2));
    }
    if read_u8(e + contract_offer::STATE) == 2 {
        exe::transfer_manager_clear_agreed_contract_flag(read_usize(G_TRANSFER_MANAGER), person);
    }
    exe::llist_remove(l, e);
    let n = (read_usize(G_STAFF_STATE_TABLE).wrapping_add((*person as usize).wrapping_mul(staff_state::SIZE)) + 8) as *mut u8;
    *n = (*n).wrapping_sub(1); // one fewer pending
}

/// Calls LList::get_next on list l.
pub(crate) unsafe fn contract_manager_list_next(l: usize) -> usize {
    exe::llist_get_next(l)
}

/// Calls LList::remove of item e from list l.
pub(crate) unsafe fn list_remove(l: Llist, e: usize) {
    exe::llist_remove(l, e);
}

/// Pointer to the stored suspensions counter (+0x1c) of the 29-byte discipline record of id in [this+0x14].
pub(crate) unsafe fn stored_suspension_counter(this: usize, id: usize) -> *mut i8 {
    (read_usize(this + discipline_fields::PERSON_RECORDS).wrapping_add(id.wrapping_mul(29)) + discipline_record::HELD_BAN_COUNT) as *mut i8
}

/// Pointer to the pending offers byte (+8) of the person's 79-byte staff state record.
pub(crate) unsafe fn pending_offers_byte(id: usize) -> *mut u8 {
    (read_usize(G_STAFF_STATE_TABLE).wrapping_add(id.wrapping_mul(staff_state::SIZE)) + 8) as *mut u8
}

/// `CONTRACT_MANAGER::remove_pending_offers_for_staff(person)`: removes all of the person's pending offers. With the
/// offers list (`contract_manager_fields::CONTRACT_OFFERS`) and pending offers in the person's record (+8 of the
/// 79-byte one in [0xae2d0c]): clears the agreed-contract flag (`exe::transfer_manager_clear_agreed_contract_flag` over
/// `G_TRANSFER_MANAGER`) and, from the start of the list, removes each offer of the person (`list_remove`),
/// decrementing the byte, until it reaches zero.
/// Original: `CONTRACT_MANAGER::remove_pending_offers_for_staff` (0x4ccbf0, contract_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn remove_pending_offers_for_staff(this: usize, person: *const u32) {
    let l = Llist(read_usize(this + contract_manager_fields::CONTRACT_OFFERS));
    if l.is_null() || *pending_offers_byte(*person as usize) == 0 {
        return;
    }
    exe::transfer_manager_clear_agreed_contract_flag(read_usize(G_TRANSFER_MANAGER), person);
    l.set_cursor(l.head());
    let mut e = contract_manager_list_next(l.addr());
    while e != 0 {
        if read_usize(e) as u32 == *person {
            list_remove(l, e);
            let p = pending_offers_byte(*person as usize);
            *p = (*p).wrapping_sub(1);
            if *p == 0 {
                return; // the last pending one
            }
        }
        e = contract_manager_list_next(l.addr());
    }
}

/// First offer in list l (cursor untouched) matching the transfer offer's person and club and still without decision
/// (+0x62 = 0).
pub(crate) unsafe fn offer_to_schedule(l: usize, offer: Offer) -> Option<usize> {
    list_items_capped(l).into_iter().find(|&e| read_usize(e) == offer.target_staff_id() && read_usize(e + contract_offer::CLUB_ID) == offer.buyer_club_id() && *((e + contract_offer::DECISION_VALID) as *const u8) == 0)
}

/// 1 when the offered player's ability (+0xb of the player record) / 500 exceeds the offering club's reputation
/// (+0x80), else 0.
pub(crate) unsafe fn ability_above_club_reputation(offer: Offer) -> u32 {
    let person = Staff(read_usize(G_STAFF_TABLE).wrapping_add(offer.target_staff_id().wrapping_mul(staff::SIZE)));
    let hab = person.player().current_reputation() as i32 / 500;
    let club = Club(read_usize(G_CLUB_TABLE).wrapping_add(offer.buyer_club_id().wrapping_mul(club::SIZE)));
    (hab > club.reputation() as i32) as u32
}

/// `CONTRACT_MANAGER::schedule_decision_for_transfer(offer)`: marks the first still-undecided contract offer of the
/// person and club and schedules the decision. The first contract offer in the list
/// (`contract_manager_fields::CONTRACT_OFFERS`) of the person (`.target_staff_id()`) and the club (`.buyer_club_id()`)
/// of the transfer offer still without a decision (`contract_offer::DECISION_VALID`) is marked (1) and the person's
/// decision is scheduled (`exe::contract_manager_schedule_offer_decision` with slot `.slot_index()`). Returns whether
/// the person's ability / 500 exceeds the club's reputation.
/// Original: `CONTRACT_MANAGER::schedule_decision_for_transfer` (0x4cc930, contract_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn schedule_decision_for_transfer(this: usize, offer: usize) -> u32 {
    let offer = Offer(offer);
    let l = Llist(read_usize(this + contract_manager_fields::CONTRACT_OFFERS));
    l.set_cursor(l.head());
    let mut e = contract_manager_list_next(l.addr());
    while e != 0 {
        if read_usize(e) == offer.target_staff_id() && read_usize(e + contract_offer::CLUB_ID) == offer.buyer_club_id() && *((e + contract_offer::DECISION_VALID) as *const u8) == 0 {
            write_u8(e + contract_offer::DECISION_VALID, 1); // a oferta vale
            exe::contract_manager_schedule_offer_decision(this, offer.target_staff_id() as u32, offer.slot_index() as u32);
            break;
        }
        e = contract_manager_list_next(l.addr());
    }
    ability_above_club_reputation(offer)
}

/// `CONTRACT_MANAGER::remove_held_offers(person)`: removes from the held offers list
/// (`contract_manager_fields::HELD_OFFERS`; cursor `llist::CURSOR` back to the start `llist::HEAD`) every item
/// (`exe::llist_remove`) whose +0 is the id `person` (walked with `exe::llist_get_next`). Without a list: nothing.
/// Original: `CONTRACT_MANAGER::remove_held_offers` (0x4cf560, contract_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn remove_held_offers(this: usize, person: u32) {
    let l = Llist(read_usize(this + contract_manager_fields::HELD_OFFERS));
    if l.is_null() {
        return;
    }
    l.set_cursor(l.head());
    let mut e = exe::llist_get_next(l);
    while e != 0 {
        if read_usize(e) as u32 == person { // the person’s offer
            exe::llist_remove(l, e);
        }
        e = exe::llist_get_next(l);
    }
}

/// Whether a suspension of type `t` (type vector [this], 4 bytes each) applies at the loan club.
pub(crate) unsafe fn suspension_valid_at_club(this: usize, t: i8, club: Club) -> bool {
    ruling_body_covers_club(ruling_body_of_rule(this, t as u8), club)
}

/// Loan club and the 5-byte suspension slots of the player's discipline record that do not apply there (skipping the
/// 4th like the original).
pub(crate) unsafe fn suspensions_to_store(this: usize, sheet: usize, player: usize) -> (usize, Vec<u8>) {
    let club = read_usize(G_CLUB_TABLE).wrapping_add(read_usize(sheet + 4).wrapping_mul(club::SIZE));
    let reg = read_usize(this + discipline_fields::PERSON_RECORDS).wrapping_add(read_usize(player).wrapping_mul(29));
    let mut v = Vec::new();
    for k in 0..4u8 {
        let t = read_i8(reg + 5 * k as usize);
        if k == 3 || t == -1 {
            continue;
        }
        if !suspension_valid_at_club(this, t, Club(club)) {
            v.push(k);
        }
    }
    (reg, v)
}

/// Job a vacancy job code looks for: 6/8/9/10 itself, 13→6, 15→8, others none.
pub(crate) fn job_sought_by_slot(job: u32) -> Option<u32> {
    match job as u8 as i8 {
        6 | 8 | 9 | 10 => Some(job),
        13 => Some((job & !0xff) | 6),
        15 => Some((job & !0xff) | 8), // o 15 procura 8
        _ => None,
    }
}

/// First person in G_STAFF_TABLE without club, with the given job, a player record and the club's nation.
pub(crate) unsafe fn first_unemployed_staff(club: Club, job: u8) -> Option<usize> {
    let n = read_usize(G_STAFF_COUNT) as i32;
    let base = read_usize(G_STAFF_TABLE);
    (0..n.max(0) as usize).map(|i| base + i * 0x6e).find(|&p| {
        read_usize(p + staff::CLUB_JOB) == 0 && *((p + staff::JOB_FOR_CLUB) as *const u8) == job && read_usize(p + staff::NON_PLAYER) != 0 && read_usize(p + staff::NATION) == club.nation().addr()
    })
}

/// The person's contract as `get_squad_placement` finds it inline (null, out of range or no index → 0).
pub(crate) unsafe fn squad_contract_of_staff(object: usize, person: Staff) -> Contract {
    if person.is_null() {
        return Contract(0);
    }
    let id = read_u32(person.addr()) as i32;
    if id >= read_u32(G_STAFF_COUNT) as i32 {
        return Contract(0);
    }
    let i = read_u32((read_u32(G_STAFF_STATE_TABLE) as usize).wrapping_add((id as usize).wrapping_mul(staff_state::SIZE))) as i32;
    if i < 0 {
        return Contract(0);
    }
    Contract((read_u32(object) as usize).wrapping_add((i as usize).wrapping_mul(80)))
}

/// `CONTRACT_MANAGER::get_squad_placement(person, club)`: the person's place at `club`: 0 none, 1 reserves, 2 first
/// team, 3 at the linked B team, 4 at the main club with a B team. Only for player jobs (`.job_for_club()` other than
/// 12 and `exe::database_is_player_job`). At her own club (`.club_job()`) when it can have reserves
/// (`exe::database_club_has_reserve_squad`): 2 with bit 0 of `.playing_squad()`, otherwise 1. The partner club
/// (`FN_CLUB_GET_LINKED_B_TEAM` with 1; the output byte is the person's slot, which keeps her pointer if
/// `FN_CLUB_GET_LINKED_B_TEAM` does not write it): being A with `club` her own, 4; being B with `club` the partner A,
/// 3. Otherwise by the contract (`squad_contract_of_staff` finds it in `G_CONTRACT_MANAGER`, stored in
/// `G_CONTRACT_LOOKUP_RESULT`): the contract club, which is neither her own nor the partner already seen; with bit 6 of
/// the contract's `.contract_type()` (found again in [this]): at `club` with reserves, 1 with the bit and 2 without; or
/// with the partner (`FN_CLUB_GET_LINKED_B_TEAM`) being `club` (or the contract's being `club`), 3 with the bit and 4
/// without. The game reads only al.
/// Original: `CONTRACT_MANAGER::get_squad_placement` (0x4cbb60, contract_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn get_squad_placement(this: usize, person: usize, club: usize) -> u8 {
    let person = Staff(person);
    let kind = person.job_for_club() as i8;
    if kind == 12 || exe::database_is_player_job(kind) == 0 {
        return 0;
    }
    let partner: unsafe extern "C" fn(usize, *mut u32, u32) -> usize = core::mem::transmute(FN_CLUB_GET_LINKED_B_TEAM);
    let own = (person.club_job().addr() as u32) as usize;
    if own != 0 && own == club && exe::database_is_player_job(person.job_for_club() as i8) != 0 && exe::database_club_has_reserve_squad(club) != 0 {
        return if person.playing_squad() & 1 != 0 { 2 } else { 1 }; // main or reserves
    }
    let mut slot = person.addr() as u32; // the argument’s slot: 0x540a50 may not write it
    let mut b = 0usize;
    if own != 0 {
        b = partner(own, &mut slot, 1);
        if b != 0 {
            if slot != 0 {
                if club == (person.club_job().addr() as u32) as usize {
                    return 4;
                }
            } else if club == b {
                return 3;
            }
        }
    }
    let c = Contract((squad_contract_of_staff(read_u32(G_CONTRACT_MANAGER) as usize, person)).addr());
    write_usize(G_CONTRACT_LOOKUP_RESULT, c.addr()); // the contract record
    if c.is_null() {
        return 0;
    }
    let i = (c.club() as u32) as usize;
    let other = (read_u32(G_CLUB_TABLE) as usize).wrapping_add(i).wrapping_add(i.wrapping_mul(145).wrapping_mul(4));
    if other == 0 || other == (person.club_job().addr() as u32) as usize || other == b {
        return 0;
    }
    let c2 = Contract((squad_contract_of_staff(this, person)).addr());
    let mark = (c2.contract_type() << 1) as i8 >> 7; // o bit 6, estendido
    if other == club && exe::database_club_has_reserve_squad(club) != 0 {
        return if mark == 0 { 2 } else { 1 };
    }
    let p = partner(other, &mut slot, 1);
    if p == 0 || (p != club && other != club) {
        return 0;
    }
    if mark == 0 { 4 } else { 3 }
}

/// If the squad placement (`get_squad_placement`) is one of de, toggles it (`toggle_squad_placement`); else 0.
pub(crate) unsafe fn toggle_placement_if_in(this: usize, person: usize, club: usize, of: [u8; 2]) -> u32 {
    let l = exe::contract_manager_get_squad_placement(this, person, club);
    if l != of[0] && l != of[1] {
        return 0;
    }
    exe::contract_manager_toggle_squad_placement(this, person, club, 0)
}

/// in the reserves or at the B side (placement 1 or 3), swaps through `toggle_squad_placement`; else 0
/// Original: `CONTRACT_MANAGER::move_to_first_team` (0x4cc0b0, contract_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn move_to_first_team(this: usize, person: usize, club: usize) -> u32 {
    toggle_placement_if_in(this, person, club, [1, 3]) // reserves or B team
}

/// in the first team or at the club with a B side (placement 2 or 4), swaps through `toggle_squad_placement`; else 0
/// Original: `CONTRACT_MANAGER::move_to_reserves` (0x4cc0f0, contract_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn move_to_reserves(this: usize, person: usize, club: usize) -> u32 {
    toggle_placement_if_in(this, person, club, [2, 4]) // senior team or club with a B team
}

/// Comparer of move_to_first_team / move_to_reserves: side by side outside the toggle placements, original only inside.
pub(crate) unsafe fn compare_placement_toggle(i: usize, name: &str, this: usize, person: usize, club: usize, of: [u8; 2]) -> u32 {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, usize) -> u32>(i);
    let sheet = read_u32(G_CONTRACT_LOOKUP_RESULT);
    let l = exe::contract_manager_get_squad_placement(this, person, club);
    write_u32(G_CONTRACT_LOOKUP_RESULT, sheet);
    if l == of[0] || l == of[1] {
        return o(this, person, club);
    }
    let (r, n, igual, mo, mr) = crate::comparison::side_by_side_light(&[(G_CONTRACT_LOOKUP_RESULT, 4)], || o(this, person, club), || toggle_placement_if_in(this, person, club, of));
    SCOREBOARD.record(igual && r == n, || format!("{}({:x}, {:x}) place {} original={} rust={} {:x?} x {:x?}", name, person, club, l, r, n, mo, mr));
    r
}

/// `STAFF_CONTRACT::operator=`: copies the contract (0x50 bytes) from `source` field by field. Four dwords, three
/// dwords (+0x10), five bytes (+0x1c), `contract::RELEASE_FEE`, the start (`contract::DATE_STARTED`) and end
/// (`contract::CONTRACT_EXPIRES`) dates through `copy_record_date`, the bit-field byte `contract::CONTRACT_TYPE` in
/// three steps (6 bits, the 7th, the 8th: at the end it is `source`'s), `contract::PREVIOUS_WAGE`,
/// `contract::SQUAD_NUMBER`, `contract::CLUB_APPEARANCES`, `contract::HAPPINESS`, `contract::UNHAPPY_FLAG`,
/// `contract::MATCHES_LEFT_OUT`, `contract::FLAGS`, `contract::MORALE`, `contract::GRIEVANCES`,
/// `contract::LEAVING_ON_BOSMAN`, `contract::TRANSFER_ARRANGED_FOR`, `contract::TRANSFER_STATUS` and
/// `contract::SQUAD_STATUS` in two steps (low nibble and then the rest). Returns `this`.
/// Original: `STAFF_CONTRACT::operator=` (0x4cc810, contract_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn contract_manager_operator(this: usize, source: usize) -> usize {
    let source = Contract(source);
    let this = Contract(this);
    let d = |o: usize| write_u32(this.addr() + o, read_u32(source.addr() + o));
    let w = |o: usize| write_u16(this.addr() + o, read_u16(source.addr() + o));
    let b = |o: usize| write_u8(this.addr() + o, read_u8(source.addr() + o));
    for o in [0, 4, 8, 0xc, 0x10, 0x14, 0x18] {
        d(o);
    }
    for o in 0x1c..0x21 {
        b(o); // the five bytes
    }
    d(contract::RELEASE_FEE);
    copy_record_date(this.addr() + contract::DATE_STARTED, source.addr() + contract::DATE_STARTED);
    copy_record_date(this.addr() + contract::CONTRACT_EXPIRES, source.addr() + contract::CONTRACT_EXPIRES);
    let m = (this.addr() + contract::CONTRACT_TYPE) as *mut u8;
    let s = source.contract_type();
    let cl = ((((s << 2) as i8 >> 2) as u8 ^ *m) & 0x3f) ^ *m; // the low 6 bits
    *m = cl;
    let al = ((((source.contract_type() << 1) as i8 >> 1) as u8 ^ cl) & 0x40) ^ cl; // o 7º bit
    *m = al;
    let s = source.contract_type();
    *m = ((al ^ s) & 0x7f) ^ s; // o 8º bit
    d(contract::PREVIOUS_WAGE);
    b(contract::SQUAD_NUMBER);
    w(contract::CLUB_APPEARANCES);
    b(contract::HAPPINESS);
    b(contract::UNHAPPY_FLAG);
    b(contract::MATCHES_LEFT_OUT);
    d(contract::FLAGS);
    b(contract::MORALE);
    d(contract::GRIEVANCES);
    b(contract::LEAVING_ON_BOSMAN);
    d(contract::TRANSFER_ARRANGED_FOR);
    b(contract::TRANSFER_STATUS);
    let m = (this.addr() + contract::SQUAD_STATUS) as *mut u8;
    let c = *m;
    let al = ((source.squad_status() ^ c) & 0xf) ^ c; // o nibble baixo
    *m = al;
    let s = source.squad_status();
    *m = ((al ^ s) & 0xf) ^ s;
    this.addr()
}

/// `contract_manager_raise_match_morale(person, club, contract)` (stdcall, ret 0xc): raises the contract morale after a
/// match by the rating against the club reputation (up to 10), keeping morale between −100 and 100 and under the
/// grievance cap; clears grievances 4 and 0x10 and checks the request withdrawal. With the three and the player record
/// (`.player()`): x = (rating `.current_reputation()` − club reputation `.reputation()`) + 417 × `.age()` − 11680; y =
/// 1 + x × (6.6e-5 if x < 0, otherwise 6.6667e-5), between 0.01 and 2; the gain = ftol((`.matches_left_out()` + 5) /
/// y), at most 10. The cap: 100 (50 with grievance 2), −50 per grievance 1, 8, 0x20, 0x40, 0x80, 0x100 while the cap
/// does not go below −50. The morale (`contract::MORALE`) adds the gain within −100 and 100 and stays at or under the
/// cap. Without `.leaving_on_bosman()`: with gain > 5 and morale + gain > 0, or happiness (`.happiness()`) ≥ 75 − gain,
/// it clears grievances 4 and 0x10 (`exe::staff_contract_clear_grievances`). Finally it checks the withdrawal of the
/// request (`exe::staff_contract_check_transfer_request_withdrawal` with 0). Constants from .rdata; x87 in double
/// precision, like the other contract routines.
/// Original: `contract_manager_raise_match_morale` (0x4cb0a0, contract_manager.cpp, stdcall, ret 0xc).
pub(crate) unsafe extern "stdcall" fn contract_manager_raise_match_morale(person: usize, club: usize, contract: usize) {
    let contract = Contract(contract);
    let person = Staff(person);
    let club = Club(club);
    if contract.is_null() || club.is_null() || person.is_null() {
        return;
    }
    let player = PlayerSheet((person.player().addr() as u32) as usize);
    if player.is_null() {
        return;
    }
    let a = player.current_reputation() as i32 - club.reputation() as i32;
    let x = (a as f64 + (person.age() as u8) as i8 as f64 * read_f64(rdata::F64_417)) - read_f64(rdata::F64_11680);
    let mut y = (if x < read_f64(rdata::F64_0) { x * read_f64(rdata::F64_6_6ENEG_05) } else { x * read_f64(rdata::F64_6_666666667ENEG_05) }) + read_f64(rdata::F64_1);
    if y < read_f64(rdata::F64_0_01) {
        y = read_f64(rdata::F64_0_01);
    } else if y > read_f64(rdata::F64_2) {
        y = read_f64(rdata::F64_2);
    }
    let happiness = (contract.matches_left_out() as i8 as i32 + 5) as f64; // +0x3f + 5
    let mut gain = ftol(happiness / y) as u8 as i8;
    if gain > 10 {
        gain = 10;
    }
    let queixas = contract.grievances();
    let mut ceiling: i8 = if queixas & 2 != 0 { 50 } else { 100 };
    if queixas & 1 != 0 {
        ceiling = ceiling.wrapping_sub(50);
    }
    for q in [8u32, 0x20, 0x40, 0x80, 0x100] {
        if ceiling < -50 {
            break;
        }
        if queixas & q != 0 {
            ceiling = ceiling.wrapping_sub(50); // menos 50 por queixa
        }
    }
    let morale = (contract.addr() + contract::MORALE) as *mut i8;
    let cl = *morale;
    let s = cl as i32 + gain as i32;
    *morale = if s > 100 { 100 } else if s < -100 { -100 } else { cl.wrapping_add(gain) };
    if *morale > ceiling {
        *morale = ceiling;
    }
    if contract.leaving_on_bosman() == 0 {
        let apaga = if gain > 5 && *morale as i32 + gain as i32 > 0 {
            true
        } else {
            (contract.happiness() as u8) as i8 as i32 >= 75 - gain as i32
        };
        if apaga {
            if queixas & 4 != 0 {
                exe::staff_contract_clear_grievances(contract, 4);
            }
            if (contract.grievances() as u8) & 0x10 != 0 {
                exe::staff_contract_clear_grievances(contract, 0x10);
            }
        }
    }
    exe::staff_contract_check_transfer_request_withdrawal(contract, 0);
}

/// `CONTRACT_MANAGER::remove_talks_records(person, manager, club)`: removes the person's talks (and of the club and
/// manager, when given), moving the last one into the gap, then sorts again. In the talks vector
/// (`contract_manager_fields::TALKS_RECORDS`, `contract_manager_fields::TALKS_COUNT` records of 21 bytes), each one of
/// the person (+0 = id) and, when given, of the club (`contract_talks::CLUB_ID`) and the manager
/// (`contract_talks::MANAGER_ID`) is overwritten by the last one (5 dwords and a byte), the count goes down and the
/// same place is looked at again. If any are left, it sorts again (qsort `exe::crt_qsort` with 0x4dc970).
/// Original: `CONTRACT_MANAGER::remove_talks_records` (0x4ca1c0, contract_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn remove_talks_records(this: usize, person: usize, manager: usize, club: usize) {
    let n = (this + contract_manager_fields::TALKS_COUNT) as *mut i32;
    let mut i = 0i32;
    let mut off = 0usize;
    if *n > 0 {
        loop {
            let base = read_u32(this + contract_manager_fields::TALKS_RECORDS) as usize;
            let r = base.wrapping_add(off);
            let home = read_u32(r) == read_u32(person)
                && (club == 0 || read_u32(r + contract_talks::CLUB_ID) == read_u32(club)) // the club
                && (manager == 0 || read_u32(r + contract_talks::MANAGER_ID) == read_u32(manager));
            if home {
                let last = base.wrapping_add((*n as usize).wrapping_mul(21)).wrapping_sub(21);
                core::ptr::copy(last as *const u8, r as *mut u8, 21);
                *n -= 1;
                i -= 1;
                off = off.wrapping_sub(21);
            }
            i += 1;
            off = off.wrapping_add(21);
            if i >= *n {
                break;
            }
        }
    }
    if *n != 0 {
        exe::crt_qsort(read_u32(this + contract_manager_fields::TALKS_RECORDS) as usize, (*n) as u32, 0x15, 0x4dc970);
    }
}

/// Comparer: `exe::staff_contract_clear_grievances` and `check_transfer_request_withdrawal` change the complaints, the links and the transfer (they cannot run twice): only the
/// original runs; the proof is the career and the copy's branch in Rust mode.
// simplification: original only (153,222 calls); comparing would require separating morale from the end calls.

/// Address of person *id's 79-byte staff state record (+4 = loan contract index, -1 none).
pub(crate) unsafe fn loan_state_entry(id: *const i32) -> usize {
    (read_usize(G_STAFF_STATE_TABLE) as isize + *id as isize * (staff_state::SIZE as isize)) as usize
}

/// frees the person's loan contract slot, if any
/// Original: `CONTRACT_MANAGER::remove_loan_contract` (0x4d0bd0, contract_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn remove_loan_contract(manager: usize, id: *const i32) {
    let e = loan_state_entry(id);
    let slot = core::ptr::read_unaligned((e + 4) as *const i32);
    if slot != -1 {
        *((*(manager as *const usize) as isize + slot as isize * 80) as *mut i32) = -1;
        core::ptr::write_unaligned((loan_state_entry(id) + 4) as *mut i32, -1);
    }
}

/// Shortlist entry of club *clube (9 bytes per club in [manager+0xdc]: +0 slots, +4 mark).
pub(crate) unsafe fn club_shortlist(manager: usize, club: *const i32) -> usize {
    (read_usize(manager + shortlist_manager_fields::CLUB_SHORTLISTS) as isize + *club as isize * 9) as usize
}

/// Walks the contract manager's offer list (+0x34) from the start until achou accepts an offer; 0 if none.
pub(crate) unsafe fn find_manager_offer(manager: usize, found: impl Fn(usize) -> bool) -> usize {
    let list = Llist(read_usize(manager + contract_manager_fields::CONTRACT_OFFERS));
    if list.is_null() {
        return 0;
    }
    list.set_cursor(((list.head() as u32)) as usize);
    loop {
        let o = exe::llist_get_next(read_usize(manager + contract_manager_fields::CONTRACT_OFFERS));
        if o == 0 || found(o) {
            return o;
        }
    }
}

/// the person's contract offer for the club, in the contract manager's list
/// Original: `contract_offer` (0x4cc9e0, contract_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn contract_offer(manager: usize, person: i32, club: i32) -> usize {
    find_manager_offer(manager, |o| read_i32(o) == person && *((o + contract_offer::CLUB_ID) as *const i32) == club)
}

/// the person's agreed contract offer (state 2)
/// Original: `agreed_contract_offer` (0x4cca30, contract_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn agreed_contract_offer(manager: usize, person: i32) -> usize {
    find_manager_offer(manager, |o| read_i32(o) == person && *((o + contract_offer::STATE) as *const u8) == 2)
}

/// Memory regions the offer searches touch: the cursor of the manager's offer list.
pub(crate) unsafe fn offer_list_regions(manager: usize) -> Vec<(usize, usize)> {
    let list = read_usize(manager + contract_manager_fields::CONTRACT_OFFERS);
    if list == 0 { Vec::new() } else { vec![(list, 0xe)] }
}

/// Returns dword `contract::WAGE` (`.wage()`) of the contract record (0x50 bytes from [this]) of person `*p`, by the
/// index at +0 of the 79-byte record in `G_STAFF_STATE_TABLE`. 0 without a person, with an id outside `G_STAFF_COUNT`,
/// a negative index or a record at address 0.
/// Original: `contract_value` (0x4d0c20, contract_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn contract_value(t: usize, p: *const i32) -> u32 {
    if p.is_null() || *p >= read_i32(G_STAFF_COUNT) {
        return 0;
    }
    let k = read_i32(read_usize(G_STAFF_STATE_TABLE).wrapping_add((*p as usize).wrapping_mul(staff_state::SIZE)));
    if k < 0 {
        return 0;
    }
    let sheet = Contract(read_usize(t).wrapping_add(k as usize * 0x50));
    if sheet.is_null() {
        return 0;
    }
    sheet.wage() as u32 
}

/// `CONTRACT_MANAGER::schedule_offer_decision(id, slot)` (SEH only for the local date, with an empty destructor): finds
/// or creates the person's type 3 decision entry and sets the day and time slice of the answer: by the offer deadline,
/// or without an offer by today and the contract end; at most 14 days ahead. The person's type 3 decision entry
/// (find_type3_decision, with the limit of today + 14; without one, a new one at today + 1 + draw(5), slice 2, through
/// `exe::contract_manager_add_decision_date`). With the offer's slot (`exe::transfer_manager_get_offer_slot`): the
/// answer deadline (`exe::transfer_manager_get_offer_response_delay`: days × 3 + slices) against what is left (days
/// until the date × 3 + slices, `exe::date_days_since`); the smaller, at least 1, becomes the date (today + quotient of
/// ÷3) and the slice (+ remainder; passing 2 it goes to the next day); an offer with `offer::PRE_CONTRACT` and fewer
/// than 4 days: today + 4 + draw(2). Without a slot (−1): once the date is reached, it becomes today and the slice goes
/// up (up to the day's `G_CURRENT_DAY_SLICE`); if the person's contract ([this] + 80 × index from the 79-byte record)
/// ends before today + 180, today + 4 + draw(4). At the end, the date is no later than today + 14, and
/// `contract_manager_fields::DECISIONS_ADDED` goes up.
/// Original: `CONTRACT_MANAGER::schedule_offer_decision` (0x4cd230, contract_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn schedule_offer_decision(this: usize, id: i32, slot: i32) {
    let mut limit = [0u8; 8];
    injury_date_add_days(G_CURRENT_DATE, 0xe, &mut limit);
    let mut e = find_type3_decision(this, id, &limit, true);
    let person = read_usize(G_STAFF_TABLE).wrapping_add((id as usize).wrapping_mul(staff::SIZE));
    if e == 0 {
        covered!("cpr_10 new decision");
        let mut d = [0u8; 8];
        injury_date_add_days(G_CURRENT_DATE, (random(5) + 1) as u32, &mut d); // cpr10: the decision in 1 to 5 days
        exe::contract_manager_add_decision_date(this, person, d.as_ptr(), 2, 3);
        let n = read_usize(this + contract_manager_fields::DECISION_COUNT);
        e = read_usize(this + contract_manager_fields::DECISION_DATES).wrapping_add(n.wrapping_sub(1).wrapping_mul(14));
    }
    let data = e + decision_date::DATE;
    if slot != -1 {
        let of = exe::transfer_manager_get_offer_slot(read_usize(G_TRANSFER_MANAGER), slot);
        // simplification: the original passes the slots of both arguments as output; they start with their low bytes
        let (mut a, mut b) = (id as u8, slot as u8);
        exe::transfer_manager_get_offer_response_delay(read_usize(G_TRANSFER_MANAGER), read_usize(of), &mut a, &mut b);
        let target = a.wrapping_mul(3).wrapping_add(b) as i8;
        let foul = exe::date_days_since(data, read_usize(G_CURRENT_DATE) as u32, read_usize(G_CURRENT_DATE_LEAP) as u32);
        let mut f = read_u8(e + decision_date::SLICE).wrapping_sub(read_u8(G_CURRENT_DAY_SLICE)) as i8;
        let mut dl = foul as u8;
        if f < 0 {
            f = f.wrapping_add(3);
            dl = dl.wrapping_sub(1);
        }
        let current = dl.wrapping_mul(3).wrapping_add(f as u8) as i8;
        let x = if current < target { current.max(1) } else { target.max(1) } as i32;
        set_today_plus_days(data, (x / 3) as u32);
        advance_time_slice(e, ((x % 3) as u8).wrapping_add(read_u8(G_CURRENT_DAY_SLICE)) as i8);
        if read_u8(read_usize(of) + offer::PRE_CONTRACT) != 0 && exe::date_days_since(data, read_usize(G_CURRENT_DATE) as u32, read_usize(G_CURRENT_DATE_LEAP) as u32) < 4 {
            set_today_plus_days(data, (random(2) + 4) as u32);
        }
    } else {
        let (td, ta) = (read_i16(G_CURRENT_DATE), read_u16(G_CURRENT_DATE_YEAR));
        let (rd, ra) = (read_i16(data), read_u16(data + cm_date::YEAR));
        if ta > ra || (ta == ra && td >= rd) {
            injury_assign_date(data, G_CURRENT_DATE);
            let f = read_i8(e + decision_date::SLICE);
            if f as i32 <= read_u8(G_CURRENT_DAY_SLICE) as i32 {
                advance_time_slice(e, f.wrapping_add(1));
            }
        }
        let p = read_usize(G_STAFF_TABLE).wrapping_add((id as usize).wrapping_mul(staff::SIZE));
        if p != 0 && (read_usize(p) as i32) < read_usize(G_STAFF_COUNT) as i32 {
            let x = read_usize(read_usize(G_STAFF_STATE_TABLE).wrapping_add(read_usize(p).wrapping_mul(staff_state::SIZE))) as i32;
            let c = Contract(if x >= 0 { read_usize(this).wrapping_add((x as usize).wrapping_mul(0x50)) } else { 0 });
            if !c.is_null() {
                let mut t = [0u8; 8];
                let m = injury_date_add_days(G_CURRENT_DATE, 0xb4, &mut t);
                let (ma, ca) = (read_u16(m + cm_date::YEAR), (c.contract_expires_year() as u16));
                if ma > ca || (ma == ca && read_i16(m) > c.contract_expires()) {
                    set_today_plus_days(data, (random(4) + 4) as u32);
                }
            }
        }
    }
    let (td, ta) = (read_i16(G_CURRENT_DATE), read_u16(G_CURRENT_DATE_YEAR));
    let mut t = [0u8; 8];
    let m = exe::date_sub_days(data, (t.as_mut_ptr()) as *mut u8 as usize, 0xe);
    let ma = read_u16(m + cm_date::YEAR);
    if ta < ma || (ta == ma && td < read_i16(m)) {
        set_today_plus_days(data, 0xe);
    }
    write_u32(this + contract_manager_fields::DECISIONS_ADDED, read_usize(this + contract_manager_fields::DECISIONS_ADDED).wrapping_add(1) as u32);
}

/// the person's contract record (0x50 bytes)
/// Original: `contract_record` (0x4cf6d0, contract_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn contract_record(t: usize, p: *const i32) -> usize {
    if p.is_null() {
        return 0;
    }
    let id = *p;
    if id >= read_i32(G_STAFF_COUNT) {
        return 0;
    }
    let k = read_i32(read_usize(G_STAFF_STATE_TABLE).wrapping_add((id as usize).wrapping_mul(staff_state::SIZE)).wrapping_add(4));
    if k < 0 {
        return 0;
    }
    read_usize(t).wrapping_add(k as usize * 0x50)
}

/// Returns the category 1..8 of player `p` in contract `c`. Without a player sheet (`.player()`), 7; without a
/// contract, 4; a type 5 contract (`.contract_type()` & 0x3f), 8; otherwise by the squad status (`.squad_status()` >>
/// 4, 0..6; above, 7), the happiness (`.happiness()`, signed), the age (`.age()`), the ambition (`.ambition()`) and the
/// sheet's reputation (`player_sheet::CURRENT_REPUTATION`, `player_sheet::WORLD_REPUTATION`).
/// Original: `contract_category` (0x4ca470, contract_manager.cpp, stdcall).
pub(crate) unsafe extern "stdcall" fn contract_category(p: usize, c: usize) -> u8 {
    let c = Contract(c);
    let p = Staff(p);
    if p.is_null() {
        return 7;
    }
    let sheet = p.player();
    if sheet.is_null() {
        return 7;
    }
    if c.is_null() {
        return 4;
    }
    if c.contract_type() & 0x3f == 5 {
        return 8;
    }
    let k = c.squad_status() >> 4;
    let v = c.happiness();
    let age = p.age() as i8;
    let ambicao = p.ambition();
    let rep = |o: usize| read_i16(sheet.addr() + o);
    let low = |limit: i8| if v <= limit { 7 } else { 4 };
    match k {
        0 => {
            if age > 0x15 {
                if v > 0x4b { 1 } else if v >= 0x28 { 2 } else if v >= 10 { 3 } else { low(-30) }
            } else if v > 0 {
                5
            } else if v > -30 || ambicao > 5 {
                6
            } else {
                7
            }
        }
        1 => if v > 0x2d { 1 } else { (v <= 0x19) as u8 + 2 },
        2 => {
            let rating = ambicao as i32 * 25 - p.loyalty() as i32 * 10 + rep(player_sheet::WORLD_REPUTATION) as i32;
            if v > 0x4b && rating > 0x186a && age > 0x17 && age < 0x22 {
                1
            } else if v > 0x19 {
                2
            } else {
                (v <= 0) as u8 + 3
            }
        }
        3 => if v > 0x37 && age > 0x17 && age < 0x22 { 2 } else { (v <= 0) as u8 + 3 },
        4 => {
            if v > 0x41 && age > 0x17 {
                (age < 0x22) as u8 + 2
            } else if v > -30 {
                4
            } else if age >= 0x18 {
                7
            } else {
                5
            }
        }
        5 => {
            if age > 0x18 {
                if age > 0x22 { 4 } else if v > 0x4b { 2 } else if v > 0 { 3 } else { low(-30) }
            } else if ambicao > 5 && rep(player_sheet::CURRENT_REPUTATION) > 0x4e2 {
                5
            } else {
                6
            }
        }
        6 => {
            if age > 0x17 {
                if v > 0x4b { 1 } else if v > 0x1e { 2 } else if v > 0 { 3 } else { low(-50) }
            } else if rep(player_sheet::CURRENT_REPUTATION) > 0x4e2 && ambicao > 0xf {
                5
            } else {
                6
            }
        }
        _ => 7,
    }
}

/// `CONTRACT_MANAGER::post_transfer_listed_news(player, club)` (SEH frame for the local list), called by the transfer
/// request (`handle_transfer_request`), the player put up for sale (`transfer_list_player`), the news
/// (`exe::newsitem_auto_respond`) and 0x4dc3a0: posts news item 0xbea of a player on the transfer list, with the price
/// and the strongest interested clubs, to the interested human clubs. Without a player, a player sheet (`.player()`), a
/// club or the staff (`.manager()`): nothing. Without a contract with the club
/// (`exe::contract_manager_get_contract_for_club`): nothing. The news item 0xbea (local): 0 the club, 1 the player,
/// 2..4 his `names::ID` of `.first_name()`, `.second_name()` and `.common_name()`, 5 the staff, 6..8 its `names::ID`, 9
/// the contract `contract::GRIEVANCES`, 10 the high nibble of `contract::SQUAD_STATUS`, 11 the positions
/// (exe::formation_get_position_mask(`position_mask`) as i16), 12 a draw of 2 (`exe::utils_random`). The price: the
/// value (`.value()`) with a human club, when the player is not on the club's list (`exe::staff_is_transfer_listed`) or
/// the contract has nibble 1; otherwise the asking price (`FN_CONTRACT_MANAGER_CALC_ASKING_PRICE`) × (draw of 0x29 ×
/// `rdata::F64_0_01` + `rdata::F64_0_8`) truncated, rounded down to 10 thousand (between 10 thousand and 200 thousand,
/// exclusive), 100 thousand (below 1 million), 250 thousand (below 5 million) or 1 million; 13 the price. From 500
/// thousand up: the interested clubs (`exe::shortlist_manager_collect_interested_clubs`), up to 30, the computer ones
/// and the human ones with a budget (`exe::finance_get_transfer_budget`) ≥ price × `rdata::F64_1_1`; sorted by
/// reputation (`club::REPUTATION`); 14 = up to 3; 15.. the ids, with 1 (in place 13) if the 2nd repeats the 1st and 2
/// (in 12) if the 3rd repeats one of them; finally the "off the list" in the next place. The recipients
/// (`exe::transfer_manager_collect_player_news_recipients` with 0x21a, up to 30, with `G_TRANSFER_MANAGER` and the
/// sheet) and the delivery (`exe::news_send_to_club_manager`).
/// Original: `CONTRACT_MANAGER::post_transfer_listed_news` (0x4d71b0, contract_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn post_transfer_listed_news(this: usize, player: usize, club: usize) {
    let player = Staff(player);
    let club = Club(club);
    let request: unsafe extern "thiscall" fn(usize, usize, usize, usize, u32, u32, u32) -> i32 = core::mem::transmute(FN_CONTRACT_MANAGER_CALC_ASKING_PRICE);
    if player.is_null() || player.player().is_null() || club.is_null() || club.manager().addr() == 0 {
        return;
    }
    let c = exe::contract_manager_get_contract_for_club(this, player, club);
    let mut list = [0u8; 0x10];
    let l = Llist(list.as_mut_ptr() as usize);
    exe::new_llist(l);
    if c != 0 {
        let mut local = [0u32; 0x38]; // the local news item (0xe0 bytes)
        let n = local.as_mut_ptr() as usize;
        exe::new_newsitem(n, 0xbea, 0);
        exe::newsitem_set_slot(n, 0, read_usize(club.addr()) as u32);
        exe::newsitem_set_slot(n, 1, read_usize(player.addr()) as u32);
        exe::newsitem_set_slot(n, 2, read_usize(player.first_name() + names::ID) as u32);
        exe::newsitem_set_slot(n, 3, read_usize(player.second_name() + names::ID) as u32);
        exe::newsitem_set_slot(n, 4, read_usize(player.common_name() + names::ID) as u32);
        let com = club.manager().addr();
        exe::newsitem_set_slot(n, 5, read_usize(com) as u32);
        exe::newsitem_set_slot(n, 6, read_usize(club.manager().first_name() + names::ID) as u32);
        exe::newsitem_set_slot(n, 7, read_usize(club.manager().second_name() + names::ID) as u32);
        exe::newsitem_set_slot(n, 8, read_usize(club.manager().common_name() + names::ID) as u32);
        exe::newsitem_set_slot(n, 9, read_usize(c + contract::GRIEVANCES) as u32);
        exe::newsitem_set_slot(n, 10, (read_u8(c + contract::SQUAD_STATUS) >> 4) as u32);
        exe::newsitem_set_slot(n, 11, (exe::formation_get_position_mask(player.player()) as i16) as i32 as u32);
        covered!("cqf_2 listed player news");
        let s = exe::utils_random(2); // cqf2: the random draw of die 12
        exe::newsitem_set_slot(n, 12, s as u32);
        let away_of_list = (exe::staff_is_transfer_listed(player, club) == 0) as u32;
        let price = if exe::human_manager_is_human_club(club, 0, (1) as u32, (0) as u32, 0) != 0 && (away_of_list == 0 || read_u8(c + contract::SQUAD_STATUS) & 0xf0 == 0x10) {
            player.value() as i32
        } else {
            let p = request(this, club.addr(), 0, player.addr(), 0, 1, 1);
            let r = exe::utils_random(0x29);
            let v = ftol((r as f64 * read_f64(rdata::F64_0_01) + read_f64(rdata::F64_0_8)) * p as f64); // cqf2: the price of the news;
            if v > 0x2710 && v < 0x30d40 {
                v / 10000 * 10000
            } else if v < 1_000_000 {
                v / 100000 * 100000
            } else if v < 5_000_000 {
                v / 250000 * 250000
            } else {
                v / 1_000_000 * 1_000_000
            }
        };
        exe::newsitem_set_slot(n, 0xd, price as u32);
        if price >= 500_000 {
            covered!("cqf_2 interested in listed player");
            let mut clubs = [0usize; 30];
            let mut q: i8 = 0;
            exe::shortlist_manager_collect_interested_clubs(read_usize(read_usize(G_TRANSFER_MANAGER) + transfer_manager_fields::SHORTLIST_MANAGER), player, l, 1, 1, 0);
            l.set_cursor(l.head());
            let mut in_the = exe::llist_get_next(l);
            while in_the != 0 && q < 0x1e {
                let id = read_usize(in_the + 4);
                let can = if exe::human_manager_is_human_club(transfer_manager_club_by_id(id), 0, (1) as u32, (0) as u32, 0) == 0 {
                    true
                } else {
                    let f = exe::financetable_get_club_finance(read_usize(G_FINANCE_TABLE), transfer_manager_club_by_id(read_usize(in_the + 4)));
                    f != 0 && price as f64 * read_f64(rdata::F64_1_1) <= exe::finance_get_transfer_budget(f, 0, 0, 0, 1, 0) as f64
                };
                if can && read_usize(in_the + 4) as i32 > -1 {
                    clubs[q as usize] = (transfer_manager_club_by_id(read_usize(in_the + 4))).addr();
                    q += 1;
                }
                in_the = exe::llist_get_next(l);
            }
            let total = q as i32;
            let rep = |c: usize| read_i16(c + club::REPUTATION);
            let mut i = 0i32;
            while i < total - 1 {
                let mut j = i + 1;
                while j < total {
                    if rep(clubs[i as usize]) < rep(clubs[j as usize]) {
                        clubs.swap(i as usize, j as usize);
                    }
                    j += 1;
                }
                i += 1;
            }
            let m = if q >= 3 { 3 } else { total };
            exe::newsitem_set_slot(n, 0xe, m as u32);
            let mut place: i8 = 0xf;
            let mut k: i8 = 0;
            let end = loop {
                if k as i32 >= m {
                    break place;
                }
                if k == 1 && clubs[1] == clubs[0] {
                    exe::newsitem_set_slot(n, place - 2, 1);
                    break place;
                }
                if k == 2 && (clubs[2] == clubs[0] || clubs[2] == clubs[1]) {
                    exe::newsitem_set_slot(n, place - 3, 2);
                    break place;
                }
                exe::newsitem_set_slot(n, place, read_usize(clubs[k as usize]) as u32);
                place += 1;
                k += 1;
            };
            // simplification: the place goes in a dword with the high bytes of the price in the original; 0x785790 reads the byte
            exe::newsitem_set_slot(n, end, away_of_list);
            let mut dest = clubs;
            let qd = if read_usize(G_TRANSFER_MANAGER) != 0 && !player.player().is_null() {
                exe::transfer_manager_collect_player_news_recipients(read_usize(G_TRANSFER_MANAGER), player, 0x21a, dest.as_mut_ptr(), 0x1e) as i8
            } else {
                0
            };
            for &d in dest.iter().take(if qd > 0 { qd as usize } else { 0 }) {
                exe::news_send_to_club_manager(read_usize(G_NEWS), n, d);
            }
        }
    }
    exe::drop_llist(l);
}

/// `CONTRACT_MANAGER::schedule_loan_end(person, club)`, only from the transfers screen (0x8fbcc0): the person's loan
/// contract ends tomorrow (type 7) and, with a human manager at the relevant club, the early return. Without a person,
/// with an id outside the total or without the loan contract (+4 of the 79-byte record, in this's vector): the box
/// (line 0xe4a). Otherwise the end (`contract::CONTRACT_EXPIRES`) becomes tomorrow (`exe::date_add_days` with 1;
/// `exe::date_operator_3d`) and the type (`.contract_type()`) becomes 7 (bits 3..5 zeroed). The current contract (+0 of
/// the record, in the vector of `G_CONTRACT_MANAGER`) in `G_CONTRACT_LOOKUP_RESULT`: from `club`, the person's club
/// (`.club_job()`) with a human manager (`FN_NEWS_CLUB_HAS_HUMAN_MANAGER`, stdcall: ecx = [0xb7431c] is not read); from
/// another, the current contract's club (read again twice) with a human manager: the return
/// (`exe::contract_manager_post_loan_recall_news`: push club; push person; mov ecx, this).
/// Original: `CONTRACT_MANAGER::schedule_loan_end` (0x4ccca0, contract_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn schedule_loan_end(this: usize, person: usize, club: usize) {
    let person = Staff(person);
    let human_manager_record_checked: unsafe extern "stdcall" fn(usize) -> u32 = core::mem::transmute(FN_NEWS_CLUB_HAS_HUMAN_MANAGER);
    let c = Contract(if person.is_null() { 0 } else { staff_contract_by_field(person, 4, this) });
    if c.is_null() {
        show_error_box(0x9a8190, 0xe4a);
        return;
    }
    let mut tomorrow = [0u32; 2];
    let p = exe::date_add_days(G_CURRENT_DATE, (&mut tomorrow) as *mut [u32; 2] as usize, 1);
    let mut tmp = [0u8; 8];
    exe::date_operator_3d(c.addr() + contract::CONTRACT_EXPIRES, tmp.as_mut_ptr() as usize, p);
    c.set_contract_type((c.contract_type() & 0xc7) | 7);
    let a = staff_contract_by_field(person, 0, read_usize(G_CONTRACT_MANAGER));
    write_usize(G_CONTRACT_LOOKUP_RESULT, a);
    let current = if a == 0 { 0 } else { (transfer_manager_club_by_id(read_usize(a + contract::CLUB))).addr() };
    if club == current {
        let x = person.club_job();
        if x.is_null() || human_manager_record_checked(x.addr()) == 0 {
            return;
        }
    } else {
        let a = staff_contract_by_field(person, 0, read_usize(G_CONTRACT_MANAGER));
        write_usize(G_CONTRACT_LOOKUP_RESULT, a);
        if a == 0 || transfer_manager_club_by_id(read_usize(a + contract::CLUB)) == Club(0) {
            return;
        }
        let a = staff_contract_by_field(person, 0, read_usize(G_CONTRACT_MANAGER));
        write_usize(G_CONTRACT_LOOKUP_RESULT, a);
        let x = if a == 0 { 0 } else { (transfer_manager_club_by_id(read_usize(a + contract::CLUB))).addr() };
        if human_manager_record_checked(x) == 0 {
            return;
        }
    }
    exe::contract_manager_post_loan_recall_news(this, person, club);
}

/// `CONTRACT_MANAGER::post_contract_end_news(p, kind, amplo)` (SEH frame for the local LLIST and news item), called by
/// the end of a contract, trial or loan (0x4c7ac0): posts news item 0xbb9 to the club, the interested clubs or, for
/// famous players, the nation's managers or everyone. Without a contract or without its club: nothing. The news item
/// 0xbb9: the contract club, the person (the id and the three keys), the kind, the contract club for kind 6 (otherwise
/// −1) and `amplo`. Wide (`amplo`), with a player sheet: world reputation (`.world_reputation()`) above 7000, to all
/// managers (`exe::news_send_to_all_managers`); national (`.current_reputation()`) above 7000, to the managers of the
/// person's nation, of the club's and of the current club's (`.club_job()`) (`exe::news_send_to_nation_managers`) and
/// to the interested clubs (`interested_club_ids`) of other nations. Otherwise to the club, to the current club for
/// kind 6 and to the interested clubs (`exe::news_send_to_club_manager`).
/// Original: `post_contract_end_news` (0x4da590, contract_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn post_contract_end_news(this: usize, p: usize, kind: u32, amplo: u32) {
    let p = Staff(p);
    let c = contract_inline_lookup(p);
    if c == 0 || friendly_club_by_id(read_usize(c + contract::CLUB)) == Club(0) {
        return;
    }
    let mut list = [0u8; 0x10]; // a LLIST local (0xe bytes)
    let l = list.as_mut_ptr() as usize;
    exe::new_llist(l);
    covered!("cpx_4 contract end news");
    let mut local = [0u32; 0x38]; // the local news item (0xe0 bytes)
    let nt = local.as_mut_ptr() as usize;
    exe::new_newsitem(nt, 0xbb9, 0);
    let c = contract_inline_lookup(p);
    // the original reads the id at address 0 without a contract: does not happen, it has just found it
    let club = if c == 0 { 0 } else { (friendly_club_by_id(read_usize(c + contract::CLUB))).addr() };
    exe::newsitem_set_slot(nt, 0, read_usize(club) as u32);
    exe::newsitem_set_slot(nt, 2, read_usize(p.addr()) as u32);
    exe::newsitem_set_slot(nt, 3, read_usize(p.first_name() + names::ID) as u32);
    exe::newsitem_set_slot(nt, 4, read_usize(p.second_name() + names::ID) as u32);
    exe::newsitem_set_slot(nt, 5, read_usize(p.common_name() + names::ID) as u32);
    let kind = kind as u8;
    exe::newsitem_set_slot(nt, 6, kind as i8 as u32);
    let c = contract_inline_lookup(p);
    let club = if c == 0 { 0 } else { (friendly_club_by_id(read_usize(c + contract::CLUB))).addr() };
    if kind == 6 {
        // the contract’s club from the manager’s own table (+0), without storing it in [0xae1080]; with no contract, the original
        // reads address 4 (does not happen: it has just found it)
        let k = if p.is_null() || read_usize(p.addr()) as i32 >= read_usize(G_STAFF_COUNT) as i32 {
            -1
        } else {
            read_usize(read_usize(G_STAFF_STATE_TABLE).wrapping_add(read_usize(p.addr()).wrapping_mul(staff_state::SIZE))) as i32
        };
        let v = if k < 0 { read_usize(4) } else { read_usize(read_usize(this).wrapping_add((k as usize).wrapping_mul(0x50)) + 4) };
        exe::newsitem_set_slot(nt, 7, v as u32);
    } else {
        exe::newsitem_set_slot(nt, 7, u32::MAX);
    }
    exe::newsitem_set_slot(nt, 8, amplo);
    let sheet = p.player();
    let current = p.club_job();
    let nation = p.nation();
    let jornal = read_usize(G_NEWS);
    let mut default = true;
    if amplo != 0 && !sheet.is_null() {
        if sheet.world_reputation() > 0x1b58 {
            exe::news_send_to_all_managers(jornal, nt);
            default = false;
        } else if sheet.current_reputation() > 0x1b58 {
            default = false;
            exe::news_send_to_nation_managers(jornal, nt, nation);
            if nation != Nation(read_usize(club + club::NATION)) {
                exe::news_send_to_nation_managers(jornal, nt, read_usize(club + club::NATION));
            }
            if !current.is_null() && current.addr() != club {
                let n = current.nation().addr();
                if n != read_usize(club + club::NATION) && n != nation.addr() {
                    exe::news_send_to_nation_managers(jornal, nt, n);
                }
            }
            for id in interested_club_ids(p, Llist(l)) {
                if id == read_usize(club) || (kind == 6 && id == read_usize(p.club_job().addr())) {
                    continue;
                }
                let other = friendly_club_by_id(id);
                let n = other.nation().addr();
                if n != p.nation().addr() && n != p.club_job().nation().addr() && n != read_usize(club + club::NATION) {
                    exe::news_send_to_club_manager(read_usize(G_NEWS), nt, other);
                }
            }
        }
    }
    if default {
        exe::news_send_to_club_manager(jornal, nt, club);
        if kind == 6 {
            exe::news_send_to_club_manager(read_usize(G_NEWS), nt, p.club_job());
        }
        for id in interested_club_ids(p, Llist(l)) {
            if id == read_usize(club) || (kind == 6 && id == read_usize(p.club_job().addr())) {
                continue;
            }
            exe::news_send_to_club_manager(read_usize(G_NEWS), nt, friendly_club_by_id(id));
        }
    }
    exe::drop_llist(l);
}

/// The contracts' day, run at every slice of the day by the day loop (and while running to the start date).
///
/// `daily_update(&date, slice, people)` (the contract manager in ecx). Slice 0 recomputes the fixed dates
/// (`contract_day_fixed_dates`); slice 2 expires the contract talks (`contract_day_expire_talks`) and, with `people` =
/// 1, passes over every person (`contract_day_person`): on 31 December the "Updating game data" bar (one step every
/// 250 people, `exe::screenmanager_send_network_status_message` with staff count × 0.004 steps); before the full load
/// only the contracts ending today become type 1; otherwise the value (`contract_day_value`), the loan end
/// (`contract_day_loan_end`), with a player sheet the renewal before the rules change (`contract_day_rule_change`), a
/// type 2 contract ending after today + 182 with no loan the FIFA period (`contract_day_fifa_period`, then the next
/// person), a type 1 contract with no loan the expired contract (`contract_day_expired`), another type the Bosman rule,
/// the shortlists and the AI renewals (`contract_day_bosman`), and then the contract end on the day
/// (`contract_day_end`). Every slice ends with the decision dates (`contract_day_decisions` after the people pass, then
/// the re-sort and `process_due_decision_dates` 0x4cd9c0 with the date and the slice). The SEH frame only matters for
/// exceptions.
/// Original: `CONTRACT_MANAGER::daily_update` (0x4c7ac0, contract_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn contract_manager_daily_update(this: usize, date: usize, slice: u32, people: u32) {
    let mut table = read_usize(G_STAFF_TABLE);
    let mut d = [0u16; 4];
    let dec31 = exe::date_date_549f70(&mut d, 0x1f, 0xb, read_u16(date + 2) as u32, u32::MAX);
    let dec31 = contract_day_same(dec31, date);
    match slice as u8 {
        0 => contract_day_fixed_dates(date),
        2 => {
            contract_day_expire_talks(this, date);
            let steps = ftol(read_i32(G_STAFF_COUNT) as f64 * read_f64(rdata::F64_0_004));
            let mut progress: i32 = 0;
            let text: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_LANGLIB_SPRINTF);
            if dec31 {
                text(contract_day_globals::PROGRESS_TEXT, contract_day_globals::PROGRESS_FORMAT);
                exe::screenmanager_send_network_status_message(G_SCREEN_MANAGER, contract_day_globals::PROGRESS_TEXT, 0, steps as u32, -1);
            }
            let mut i: i32 = 0;
            while i < read_i32(G_STAFF_COUNT) && people as u8 == 1 {
                if dec31 && i % 250 == 0 {
                    progress += 1;
                    text(contract_day_globals::PROGRESS_TEXT, contract_day_globals::PROGRESS_FORMAT);
                    exe::screenmanager_send_network_status_message(G_SCREEN_MANAGER, contract_day_globals::PROGRESS_TEXT, progress, steps as u32, -1);
                }
                contract_day_person(this, date, Staff(table));
                i += 1;
                table += staff::SIZE;
            }
            crate::timed!("contracts: decisions", contract_day_decisions(this, date));
        }
        _ => {}
    }
    if read_i32(this + contract_manager_fields::DECISIONS_ADDED) != 0 {
        let k = read_i32(this + contract_manager_fields::DECISION_NEXT_INDEX);
        let n = read_i32(this + contract_manager_fields::DECISION_COUNT);
        let base = read_usize(this + contract_manager_fields::DECISION_DATES).wrapping_add((k as usize).wrapping_mul(14));
        exe::crt_qsort(base, (n - k) as u32, 14, contract_day_globals::COMPARE_DECISIONS);
        write_i32(this + contract_manager_fields::DECISIONS_ADDED, 0);
    }
    let f: unsafe extern "thiscall" fn(usize, usize, u32) = core::mem::transmute(FN_CONTRACT_MANAGER_PROCESS_DUE_DECISION_DATES); // process_due_decision_dates
    f(this, date, slice);
}

/// Comparer for `contract_manager_daily_update`: the original only (it offers contracts, writes news, queues free
/// transfers, draws random numbers and moves the decision dates; it cannot run twice).
pub(crate) unsafe extern "thiscall" fn compare_contract_manager_daily_update(this: usize, date: usize, slice: u32, people: u32) {
    original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, u32)>(IDX_CONTRACT_MANAGER_DAILY_UPDATE)(this, date, slice, people) // simplification: original only
}

/// Writes the headline or the body of the news that a person's contract expires in twelve, six, three, two or one
/// months or next week.
///
/// `write_contract_expiry_news_text(news, full, out)`: the name from slots 3-5 and 2 (mode 1). The body by the period
/// (slot 6, `CONTRACT_EXPIRY_TEMPLATES`; slot 7 not 0 the first template, else slot 8 not 0 the second, else the third;
/// period 7 the template 0x9aad3c; another period leaves the buffer as it was), each with 100 and the name; the link
/// to the club of slot 0 (full name) and to the person (0x7d7) when the names still match. The headline: 0x9aa520
/// ("... contract") with 100 and the name, and the person's link.
/// Original: `CONTRACT_MANAGER::write_contract_expiry_news_text` (0x4d6a00, contract_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn write_contract_expiry_news_text(_this: usize, news: usize, full: u32, out: usize) {
    let fmt = news_text_format();
    let slot = |k: u32| exe::newsitem_get_slot(news, k);
    let (club, person, s3, s4, s5, period, s7, s8) = (slot(0), slot(2), slot(3), slot(4), slot(5), slot(6), slot(7), slot(8));
    let mut name = [0u8; 0x12c];
    news_text_person_name(s3, s4, s5, &mut name, 1, person);
    let np = name.as_ptr() as usize;
    if full != 0 {
        match period as i32 {
            1..=6 => {
                let (a, b, c) = CONTRACT_EXPIRY_TEMPLATES[(period - 1) as usize];
                let t = if s7 != 0 { a } else if s8 != 0 { b } else { c };
                fmt(NEWS_TEXT_BUFFER, t, 100, np);
            }
            7 => {
                fmt(NEWS_TEXT_BUFFER, 0x9aad3c, 100, np);
            }
            _ => {} // the buffer keeps what it had
        }
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
        let c = club_at(club as i32 as isize);
        exe::text_add_link(out, (c.addr() + club::NAME) as *const u8, 0x7d5, c);
    } else {
        fmt(NEWS_TEXT_BUFFER, 0x9aa520, 100, np); // "<name>{s} contract"
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
    }
    news_text_link_person(out, &name, person, s3, s4, s5, 0x7d7);
}

/// Comparer for `write_contract_expiry_news_text`: the text side by side (`compare_text_writer`).
pub(crate) unsafe extern "thiscall" fn compare_write_contract_expiry_news_text(this: usize, news: usize, full: u32, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_WRITE_CONTRACT_EXPIRY_NEWS_TEXT);
    compare_text_writer(out, || o(this, news, full, out), |t| write_contract_expiry_news_text(this, news, full, t), || format!("write_contract_expiry_news_text(news {:#x}, full {})", news, full));
}

/// Writes the headline or the body of the news that a person leaves when his contract, trial or loan ends.
///
/// `write_contract_end_news_text(news, full, out)`: the club of slot 0, the person of slot 2 (name from slots 3-5, mode
/// 1), the kind of slot 6 (5 trial, 6 loan, 1 ...), the loan club of slot 7, "own" = slot 8 is 1, and whether the club of
/// slot 0 is the current human manager's (`G_SCREEN_RECORDS_MANAGER` of the current slot, its club +0x39). Headline: own
/// and not the human's club 0x9aeff4 ("<name> leaves <club>"); trial 0x9aefbc; loan 0x9aef88; neither kind 1 nor own
/// 0x9aef50 ("contract expires"); otherwise 0x9aef20 ("leaves club"). Body: trial 0x9aeec8; loan 0x9aee54 with the loan
/// club; kind 1 0x9aedc8; own: the human's club 0x9aed5c, otherwise 0x9aeccc with the club; else 0x9aec58. The person's
/// link (0x7da) when the names still match, then (body) the loan club's link when slot 7 ≠ −1, and the club's when slot
/// 0 ≠ −1.
/// Original: `CONTRACT_MANAGER::write_contract_end_news_text` (0x4daa00, contract_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn write_contract_end_news_text(_this: usize, news: usize, full: u32, out: usize) {
    let fmt = news_text_format();
    let slot = |k: u32| exe::newsitem_get_slot(news, k);
    let (club, person, s3, s4, s5) = (slot(0), slot(2), slot(3), slot(4), slot(5));
    let kind = slot(6) as u8;
    let loan_club = slot(7);
    let own = slot(8) == 1;
    let hm = Staff(read_usize(G_SCREEN_RECORDS_MANAGER + 0x300 * read_i16(G_SCREEN_MANAGER_CURRENT_SLOT) as isize as usize));
    let human_club = !hm.is_null() && hm.club_job().addr() != 0 && club == read_u32(hm.club_job().addr());
    let mut name = [0u8; 0x12c];
    news_text_person_name(s3, s4, s5, &mut name, 1, person);
    let np = name.as_ptr() as usize;
    let c0 = Club(club_at(club as i32 as isize).addr());
    if full == 0 {
        if own && !human_club {
            let g = (c0.short_gender_name() as i8) as i32;
            fmt(NEWS_TEXT_BUFFER, 0x9aeff4, g, g, np, c0.addr() + club::SHORT_NAME);
        } else if kind == 5 {
            fmt(NEWS_TEXT_BUFFER, 0x9aefbc, 100, np);
        } else if kind == 6 {
            fmt(NEWS_TEXT_BUFFER, 0x9aef88, 100, np);
        } else if kind != 1 && !own {
            fmt(NEWS_TEXT_BUFFER, 0x9aef50, 100, np);
        } else {
            fmt(NEWS_TEXT_BUFFER, 0x9aef20, np);
        }
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
        news_text_link_person(out, &name, person, s3, s4, s5, 0x7da);
        if club as i32 != -1 {
            news_text_link_club(out, club);
        }
        return;
    }
    if kind == 5 {
        fmt(NEWS_TEXT_BUFFER, 0x9aeec8, np);
    } else if kind == 6 {
        let c7 = Club(club_at(loan_club as i32 as isize).addr());
        let g = (c7.short_gender_name() as i8) as i32;
        fmt(NEWS_TEXT_BUFFER, 0x9aee54, g, g, np, c7.addr() + club::SHORT_NAME);
    } else if kind == 1 {
        fmt(NEWS_TEXT_BUFFER, 0x9aedc8, 100, np);
    } else if own {
        if human_club {
            fmt(NEWS_TEXT_BUFFER, 0x9aed5c, 100, np);
        } else {
            let g = (c0.short_gender_name() as i8) as i32;
            covered!("mke_5 contract end at the club");
            fmt(NEWS_TEXT_BUFFER, 0x9aeccc, g, g, 100, c0.addr() + club::SHORT_NAME, np);
        }
    } else {
        fmt(NEWS_TEXT_BUFFER, 0x9aec58, 100, np); // mke5: the contract end body
    }
    exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
    news_text_link_person(out, &name, person, s3, s4, s5, 0x7da);
    if loan_club as i32 != -1 {
        news_text_link_club(out, loan_club);
    }
    if club as i32 != -1 {
        news_text_link_club(out, club);
    }
}

/// Comparer for `write_contract_end_news_text`: the text side by side (`compare_text_writer`).
pub(crate) unsafe extern "thiscall" fn compare_write_contract_end_news_text(this: usize, news: usize, full: u32, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_WRITE_CONTRACT_END_NEWS_TEXT);
    compare_text_writer(out, || o(this, news, full, out), |t| write_contract_end_news_text(this, news, full, t), || format!("write_contract_end_news_text(news {:#x}, full {})", news, full));
}

/// The asking price for a player of a human club, as the computer's bids read it (`TRANSFER_OFFER::build_bid`
/// 0x8e5d60 and the shortlist and media routines, 9 call sites).
///
/// The player's main contract (`main_contract_of_staff`, kept in `G_CONTRACT_LOOKUP_RESULT`) gives his club; when that
/// club is not human (`exe::human_manager_is_human_club` with 0, 1) the "Error" box (contract_manager.cpp, line
/// 0x1f28) and the stored value (`.value()`). Otherwise the contract with that club (`exe::contract_manager_get_contract_for_club`):
/// none, not of type 2 (`.contract_type()` & 0x3f, a player contract) or leaving on a Bosman (`.leaving_on_bosman()`):
/// 0. The stored value, at most the release fee (`.release_fee()`) when the clause is active
/// (`exe::staff_contract_has_active_release_clause`), is the floor; the computed price
/// (`exe::contract_manager_calc_asking_price` with `seller`, `buyer`, no reason flags, adjust 1, flag 1) is raised to
/// that floor and limited by the active release fee. Transfer listed or requested
/// (`exe::staff_is_transfer_listed_or_requested`): the floor. Without bit 4 of `.transfer_status()` [inference: the
/// manager set the asking price]: the floor. By `.squad_status()` & 0xf0: 0x10 and 0x50 [inference: key players] the
/// computed price; 0x20 and 0x30 the mean of both (signed, truncated); the others the floor.
/// Original: `contract_manager_get_human_asking_price` (0x4d42d0, contract_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn get_human_asking_price(this: usize, seller: usize, buyer: usize, player: usize) -> i32 {
    let p = Staff(player);
    let main = main_contract_of_staff(p);
    write_usize(G_CONTRACT_LOOKUP_RESULT, main);
    let club = if main != 0 { club_at(Contract(main).club() as isize) } else { Club(0) };
    if exe::human_manager_is_human_club(club, 0, 1, 0, 0) == 0 {
        show_error_at(0x9a8190, 0x1f28);
        return p.value() as i32;
    }
    let c = Contract(exe::contract_manager_get_contract_for_club(this, p, club));
    if c.is_null() || c.contract_type() & 0x3f != 2 || c.leaving_on_bosman() != 0 {
        return 0;
    }
    covered!("mka_1 human asking price");
    let mut stored = p.value() as i32;
    if exe::staff_contract_has_active_release_clause(c) != 0 && stored >= c.release_fee() as i32 {
        stored = c.release_fee() as i32;
    }
    let mut price = exe::contract_manager_calc_asking_price(this, seller, buyer, p, 0, 1, 1);
    if price <= stored {
        price = stored;
    }
    if exe::staff_contract_has_active_release_clause(c) != 0 && price >= c.release_fee() as i32 {
        price = c.release_fee() as i32;
    }
    if exe::staff_is_transfer_listed_or_requested(p, 0usize) != 0 || c.transfer_status() & 4 == 0 {
        return stored;
    }
    covered!("mka_1 human asking price by status");
    match c.squad_status() & 0xf0 {
        0x10 | 0x50 => price,
        0x20 | 0x30 => price.wrapping_add(stored) / 2,
        _ => stored,
    }
}

/// Comparer for `get_human_asking_price`: side by side from the same draw state (the computed price may draw); a
/// player whose club is not human (the "Error" box) runs only in the original.
pub(crate) unsafe extern "thiscall" fn compare_get_human_asking_price(this: usize, seller: usize, buyer: usize, player: usize) -> i32 {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, usize, usize) -> i32>(IDX_GET_HUMAN_ASKING_PRICE);
    let main = main_contract_of_staff(Staff(player));
    let club = if main != 0 { club_at(Contract(main).club() as isize) } else { Club(0) };
    if exe::human_manager_is_human_club(club, 0, 1, 0, 0) == 0 {
        return o(this, seller, buyer, player);
    }
    let mut reg = crate::rng::STATE_REGIONS.to_vec();
    reg.push((G_CONTRACT_LOOKUP_RESULT, 4));
    let (r, n, equal, mo, mr) = crate::comparison::side_by_side(&reg, || o(this, seller, buyer, player),
        || crate::rng::without_counting(|| get_human_asking_price(this, seller, buyer, player)));
    SCOREBOARD.record(equal && r == n, || format!("get_human_asking_price(seller {:#x}, buyer {:#x}, player {:#x}) original={} rust={} {:x?} x {:x?}", seller, buyer, player, r, n, mo, mr));
    r
}

/// The asking price a club wants for one of its players (the fee it would accept), with the reasons for a refusal.
///
/// Called by the transfer request (0x4d8705), the board veto (0x696ec5), the human club's price
/// (`get_human_asking_price` 0x4d4429), the computer's bids (0x8e6533, 0x8e6554), the bid ladders of the transfer manager
/// (0x8c8291, 0x8c8c6e, 0x8cd391...), the shortlists and the screens. `seller` owns the player, `buyer` (may be 0) wants
/// him; `reasons` (may be null) receives bits; `adjust` turns on the recent-signing factor; `flag` the youngster floor.
/// In this order:
/// 1. No seller, no contract with him (`exe::contract_manager_get_contract_for_club`), not a player contract
///    (`.contract_type()` & 0x3f ≠ 2) or leaving on a Bosman (`.leaving_on_bosman()`): 0. A human seller
///    (`exe::human_manager_is_human_club` with 1, 1) whose manager is on holiday (`exe::human_manager_is_on_holiday`)
///    with the holiday option 0 set (`exe::human_manager_get_holiday_option`) and without bit 4 of `.transfer_status()`:
///    the stored value (`.value()`) at once.
/// 2. The league factor L: x = the nation's `.state_of_development()` (3 when outside 1..3); with a division,
///    x = (x + 1) / 2, × 4 (`.professional_status()` 2) or × 7.5 (3), and y = (division `.reputation()`² × 25 + club
///    `.reputation()`); without one, x × 2 or × 7.5 and y = (nation `.league_standard()`² × 25 + club reputation); no
///    nation: 1. L = 1 − (20 − y / (x × 1000))² × 0.2 / 60, between 0.1 and 1.1.
/// 3. The age factor A: above 28, (1 − (age − 28) × 0.1)² (the CRT pow, `game_pow`).
/// 4. Happiness h (`.happiness()`) and the shortfall s by squad role (`.squad_status()` >> 4): 1: max(75 − h, 0); 2 and 5:
///    max(50 − h, 0); 3: max(40 − h, 0); 4: max(25 − h, 0); 6: max(−h, 0); 7: h = −100, s = 0. A player absent without
///    leave (`exe::awol_is_player_awol`): s = 0, the adjust is off and h is at most −5 × the seller manager's
///    `.discipline()` (−100 without a manager).
/// 5. Morale M = 1 + morale (`.morale()`) × 1/300 (positive) or × 1/134 (otherwise); × 1.2 without grievances
///    (`.grievances()` = 0), × 0.8333 with them.
/// 6. The seen potential: `exe::match_man_judge_player_ability` (the seller's `.manager()`, kind 1, with the player's
///    `.current_reputation()` / 2 + `.potential_ability()` × 25); the value V = `exe::contract_manager_calc_player_value`
///    (player, seller, 0, seen, 0). V = 0: returns 0.
/// 7. The recent-signing factor C (adjust on, a computer seller, the player neither listed nor requesting
///    (`exe::staff_is_transfer_listed_or_requested`), role not 7 or 8): f = 7.5, 6 (role 2), 5.5 (3) or 3.5 (4 and 5);
///    d = the days since the player joined the club (`staff::DATE_JOINED_CLUB`), 121 to 365; C = f − d / (365 / (f − 1))
///    (f after 121 days or less, 1 after a year). Above 2: reason 0x100.
/// 8. Happiness factor H = (s / 2 + h) × 0.01167 + 1.4165; h ≥ 50 at a computer seller: × ((s / 2 + h)² / 50 × 0.006
///    + 0.7). Reasons: h > 60 → 0x200, h > 20 → 0x400.
/// 9. The finance factor G: the balance B (`exe::financetable_get_club_finance`, `.balance()`) against the table T at
///    0x9a7f48 by reputation / 500 (50 thousand to 25 million): B ≥ T: B / T; else ((B − T) / T + x) / (x + 1), x =
///    B × 1.25e-6 between 0 and 10. G = (that + n² × 0.05) + h × 0.002, n = the low nibble of the player's
///    `staff_state::STATUS_FLAGS` [inference: the knowledge level]; above 1: × 0.25 + 0.75, else × 0.2125 + 0.7875; at
///    least h × 0.0025 + 0.5, else at most 2.5.
/// 10. The buyer factor D (1 without a buyer); h' = h, or h × 1.5 when h > 20 without grievances: Celtic × Rangers
///     (`G_KEY_CLUB_GLASGOW_CELTIC`, `G_KEY_CLUB_GLASGOW_RANGERS`): h' × 0.04 + 2.3, at least 2.3; a league clash
///     (`exe::comp_util_get_league_clash_type`): h' / 30 + 2, at least 2, in the same city (the stadiums' `.city()`),
///     else h' × 0.02 + 1.6, at least 1.3; one of the seller's rivals (`.rival1()`..`.rival3()`): h' × 0.02 + 1.6 (same
///     city) or h' × 0.01 + 1.3, at least 1.3; these three set reason 0x800 when D ≥ 1.3. Same division, not
///     `KEY_CLUB_COMP_A_LOWER_DIVISION`: h' × 0.005 + 1, at least 1, reason 0x1000 above 1.3.
/// 11. Squad importance S (1): role 5 (key) sets reason 0x2000; otherwise, seen above k × 17 / 20 (k = reputation / 50
///     + 1), age below 25 and role below 7: role 6 sets 0x2000; else S = 1 + ftol((seen − k × 17 / 20) × k × 0.005) ×
///     0.04, at least 1; role 4 also multiplies H by S; S > 1.6 sets 0x2000.
/// 12. The multiplier Q = G × H × M × S × D × C, at most clamp(D² × C, 4.25, 10) and at most 6 × G.
/// 13. R = (`.current_reputation()` + `.home_reputation()`) × 0.3 + `.world_reputation()` × 0.4; e = (reputation + R −
///     4000) × 225 between 150 thousand and 2 million; E = ((1 + (R − (1.2 × reputation − 2000)) × R × 5e-8) × u + 100
///     − u) / 100, u = h / 2 + 50; above 1, E⁵; E between 1 and 3.
/// 14. The premium p = V × Q − V: negative, at least −0.4 V and −3 million; otherwise min(p × C, e × Q) × min(C², 25) ×
///     L × A, halved when listed or requesting, at most 50 million. Price = V + p; with E > 1, + L × A × t, t = price ×
///     E − price (above 5 million 0.625 t + 1.875 million, above 10 million 0.125 t + 8.75 million); at least 1000.
/// 15. A work permit needed (`exe::transfer_manager_player_needs_work_permit`): at most V. Listed or requesting, or
///     at a club with a linked B team (`exe::club_get_linked_b_team`, not the B side) and not role 1, 5, 2 or 3: the
///     reasons keep only 0x800 and the price is at most `.value()` × D.
/// 16. A computer seller with reason 0x800, reputation above 4250, age above 18, role not 7, wealth band
///     (`exe::finance_get_wealth_band`) not −1 or −2: at least (the player's club's `.reputation()` + 25000) × 100 when
///     below (the seller's reputation + 25000) × 100.
/// 17. At most max(3V, V + 5 million) × D × C.
/// 18. Above V with grievance bits 0x16b: the contract days left (`.contract_expires()`) pull the price towards V'
///     (V × days / 365 below a year): w = days × 0.0027 − 0.485 (0..1), p' = (1 − w) V' + w price; ratio = (V' + p') /
///     max(2 B D, 1) between 1 and 3, y = 1.375 − 0.375 ratio, price = (1 − y) V' + y p'.
/// 19. The seller's shortlist entry for the player (`exe::shortlist_manager_find_club_shortlist_entry` with 0, 1). A big
///     nation (England, Italy, Spain, France, Germany, Scotland, the USA, Japan, Holland, Portugal) with reputation
///     above 4000, league standard above 12 or reputation 7000, a finance object with a wealth band, the player neither
///     listed (`exe::staff_is_transfer_listed`) nor listed by request (`exe::staff_is_listed_by_request`): with the entry
///     targeting him (`.target_staff_id()`) or picked for a continental squad (`.squad_selected_for()` 2 with
///     `.continental_comp_id()` ≥ 0), the ladder A, else with an empty entry (target −1) the ladder B; the ladders
///     raise the price by role (1, 2, 3) with steps min(price + K, price × f), more for clubs above reputation 6750 or
///     a division above 15, less with grievances or low morale (`exe::date_days_since` of the contract end above 425 or
///     225 days), and again in the buyer's division; the youth step (A: below 25, B: below 22, roles not 6 or 7, seen ×
///     50 above the reputation): min(seen / (125 − morale / 4) × price, price − |age − 20| × 1333333 + 5 million).
///     Without the big-nation conditions and without an entry, above V: h < 60, 0.67 V + 0.33 price; else t = 1.27 −
///     h × 0.01, (1 − t) price + t V.
/// 20. The youngster floor (`flag`, age below 24, seen above 110, a nation, role not 7): si = seen, raised by pace +
///     acceleration, the physical score ((stamina × 1.2 + strength) × (2.6 − 0.07 age) + teamwork × 0.8 + work rate ×
///     1.2 + jumping × 0.75) and the dribbling and finishing ratings (`exe::staff_get_player_attribute` 11 and 12, ×
///     the same age factor); reputation / 1000 with the entry; by role reputation / 500 or / 670 (at least 121 for a
///     role 1 under 19); − reputation / 1000 above 20 with current ability below 45; training (`.training()`) above 10
///     with seen above 120; **the seller manager's `.youngsters()` − 10 at a computer club**; half of what is missing to
///     `.potential_ability()` when the player joined after the manager (`exe::date_operator_3e`). si above 120, at most
///     clamp(reputation × 0.0167 + 100, 150, 220): Y = (si² − 14400) × 250 × 0.6153846 + bonus (si above 150 with the
///     entry, reputation ≥ 2500 and league standard above 10: (min(4 si − 600, 200))² × 250 × reputation / 6000);
///     league standard below 13 or professional status 3: × r / 5250 (r the reputation, 0.75 r at status 3 below 5250,
///     pulled to 4000 + (r − 4000) / 5 below standard 5); grievances: × 0.75 (morale below −50), × 0.8 (0x800000),
///     × 0.95 (`exe::staff_contract_get_flags` 8), × 0.9 (1), × 0.9 (0x40); loyalty below 6 with professionalism below 10:
///     × 0.9 (negative morale), × 0.9 (buyer 750 above the seller's reputation); loyalty above 15 without negative morale:
///     × 1.1. The price is at least Y (reason 0x2000).
/// 21. The age cap (goalkeepers, `.goalkeeper()` 20, count 3 years less): 29 V + 5 million, 30 + 4, 31 + 3.25, 32 + 2.5,
///     33 + 1.75, 34 + 1, 35 + 0.5, 36 + 0.2, 37 + 0.1, 38 to 45 V.
/// 22. Portugal above V: below 6 million × (price × 1e-7 + 0.3), else × 0.9, at least V. South Korea above V and 50000:
///     (price − 50000) × 0.15 + 50000.
/// 23. The active release fee (`exe::staff_contract_has_active_release_clause`, `.release_fee()`) caps it.
/// Original: `contract_manager_calc_asking_price` (0x4d1600, contract_manager.cpp, thiscall, ret 0x18).
pub(crate) unsafe extern "thiscall" fn calc_asking_price(this: usize, seller: usize, buyer: usize, player: usize, reasons: *mut u16, adjust: u32, flag: u32) -> i32 {
    let seller = Club(seller);
    let buyer = Club(buyer);
    let p = Staff(player);
    let mark = |bits: u16| {
        if !reasons.is_null() {
            write_u16(reasons as usize, read_u16(reasons as usize) | bits);
        }
    };
    if seller.is_null() {
        return 0;
    }
    let contract = Contract(exe::contract_manager_get_contract_for_club(this, p, seller));
    if contract.is_null() || contract.contract_type() & 0x3f != 2 || contract.leaving_on_bosman() != 0 {
        return 0;
    }
    if exe::human_manager_is_human_club(seller, 1, 1, 0, 0) != 0
        && exe::human_manager_is_on_holiday(read_usize(G_HUMAN_MANAGER), exe::database_get_club_manager(seller)) != 0
        && exe::human_manager_get_holiday_option(read_usize(G_HUMAN_MANAGER), 0, exe::database_get_club_manager(seller)) != 0
        && contract.transfer_status() & 4 == 0 {
        covered!("mka_2 manager on holiday");
        return p.value() as i32;
    }
    let rep = seller.reputation() as i32;
    let nation = seller.nation();
    let division = seller.division();
    // the league factor (0x4d16ea..0x4d185a)
    let x0 = if nation.is_null() { 0.0 } else {
        let x = nation.state_of_development() as i8 as f64;
        if x < read_f64(rdata::F64_1) || x > read_f64(rdata::F64_3) { read_f64(rdata::F64_3) } else { x }
    };
    let league_y = if nation.is_null() {
        read_f64(rdata::F64_1)
    } else if !division.is_null() {
        let mut x = (x0 + read_f64(rdata::F64_1)) * read_f64(rdata::F64_0_5);
        match seller.professional_status() as i8 {
            2 => x *= read_f64(rdata::F64_4),
            3 => x *= read_f64(rdata::F64_7_5),
            _ => {}
        }
        let dr = division.reputation() as i32;
        dr.wrapping_mul(dr).wrapping_mul(25).wrapping_add(rep) as f64 / (x * read_f64(rdata::F64_1000))
    } else {
        let mut x = x0;
        match seller.professional_status() as i8 {
            2 => x = x + x,
            3 => x *= read_f64(rdata::F64_7_5),
            _ => {}
        }
        let ls = nation.league_standard() as i8 as i32;
        ls.wrapping_mul(ls).wrapping_mul(25).wrapping_add(rep) as f64 / (x * read_f64(rdata::F64_1000))
    };
    let z = read_f64(rdata::F64_20) - league_y;
    let mut league = read_f64(rdata::F64_1) - z * z * read_f64(rdata::F64_0_2) * read_f64(rdata::F64_0_01666666667);
    if league < read_f64(rdata::F64_0_1) {
        league = read_f64(rdata::F64_0_1);
    } else if league > read_f64(rdata::F64_1_1) {
        league = read_f64(rdata::F64_1_1);
    }
    // the age factor (0x4d185a)
    let age = p.age() as i8;
    let mut age_factor = read_f64(rdata::F64_1);
    if age > 28 {
        age_factor = game_pow(read_f64(rdata::F64_1) - (age as i32 - 28) as f64 * read_f64(rdata::F64_0_1), read_f64(rdata::F64_2));
    }
    // happiness and the shortfall by squad role (0x4d188e)
    let mut h = contract.happiness() as i16;
    let hi = h as i32;
    let mut short: i32 = match contract.squad_status() >> 4 {
        1 => (75 - hi).max(0),
        2 | 5 => (50 - hi).max(0),
        3 => (40 - hi).max(0),
        4 => (25 - hi).max(0),
        6 => (-hi).max(0),
        7 => {
            h = -100;
            0
        }
        _ => 0,
    };
    let adj: u8;
    if exe::awol_is_player_awol(read_usize(G_AWOL), p, 1) != 0 {
        covered!("mka_2 absent without leave");
        let manager = Staff(exe::database_get_club_manager(seller));
        if manager.is_null() {
            h = -100;
        } else if !manager.non_player().is_null() {
            let least = -5 * (manager.non_player().discipline() as i8 as i32);
            if h as i32 >= least {
                h = least as i16;
            }
        }
        short = 0;
        adj = 0;
    } else {
        adj = adjust as u8;
    }
    // morale (0x4d19cd)
    let morale = contract.morale();
    let per_point = if morale > 0 { read_f64(rdata::F64_0_003333333333) } else { read_f64(rdata::F64_0_007462686567) }; // 1/300, 1/134
    let mut morale_factor = morale as f64 * per_point + read_f64(rdata::F64_1);
    morale_factor *= if contract.grievances() == 0 { read_f64(rdata::F64_1_2) } else { read_f64(rdata::F64_0_8333333333) };
    // the seen potential and the value (0x4d1a13..0x4d1a69)
    let sheet = p.player();
    let seen_arg = (sheet.current_reputation() / 2).wrapping_add(sheet.potential_ability().wrapping_mul(25));
    let seen = exe::match_man_judge_player_ability(seller.manager(), p, seller, 1, seen_arg);
    let value = exe::contract_manager_calc_player_value(this, p, seller, 0, seen as i32, 0);
    if value == 0 {
        return 0;
    }
    // the recent-signing factor (0x4d1a6f..0x4d1b80)
    let mut signing = read_f64(rdata::F64_1);
    if adj != 0 && exe::human_manager_is_human_club(seller, 0, 1, 0, 0) == 0 && exe::staff_is_transfer_listed_or_requested(p, 0usize) == 0
        && contract.squad_status() & 0xf0 != 0x70 && contract.squad_status() & 0xf0 != 0x80 {
        covered!("mka_2 recent signing");
        let f = match contract.squad_status() >> 4 {
            2 => read_f32(rdata::F32_6), // 6.0
            3 => read_f32(rdata::F32_5_5),
            4 | 5 => read_f32(rdata::F32_3_5),
            _ => read_f32(rdata::F32_7_5),
        } as f64;
        let mut days = 365i32.wrapping_mul(read_u16(G_CURRENT_DATE_YEAR) as i32 - p.date_joined_club_year() as i32)
            .wrapping_sub((p.date_joined_club() as i16) as i32).wrapping_add(read_i16(G_CURRENT_DATE) as i32);
        if days <= 121 {
            days = 121;
        } else if days > 365 {
            days = 365;
        }
        signing = f - days as f64 / (read_f64(rdata::F64_365) / (f - read_f64(rdata::F64_1)));
        if signing > read_f64(rdata::F64_2) {
            mark(0x100);
        }
    }
    // the happiness factor (0x4d1b80..0x4d1c15)
    let hs = (short as i16 as i32) / 2 + h as i32;
    let mut happy = hs as f64 * read_f64(rdata::F64_0_01167) + read_f64(rdata::F64_1_4165); // 0.01167, 1.4165
    if h >= 50 && exe::human_manager_is_human_club(seller, 0, 1, 0, 0) == 0 {
        let k = hs.wrapping_mul(hs) / 50;
        happy = (k as f64 * read_f64(rdata::F64_0_006) + read_f64(rdata::F64_0_7)) * happy; // 0.006
    }
    if h > 60 {
        mark(0x200);
    } else if h > 20 {
        mark(0x400);
    }
    // the finance factor (0x4d1c15..0x4d1d74)
    let fin = exe::financetable_get_club_finance(read_usize(G_FINANCE_TABLE), seller);
    let balance = if fin == 0 { read_f64(rdata::F64_0) } else { Finance(fin).balance() as f64 };
    let band = read_f64((0x9a7f48isize + (rep / 500) as isize * 8) as usize);
    let rich = if balance < band {
        let r = (balance - band) / band;
        let mut x = balance * read_f64(rdata::F64_1_25ENEG_06); // 1.25e-6
        if read_f64(rdata::F64_0) > x {
            x = read_f64(rdata::F64_0);
        } else if read_f64(rdata::F64_10) < x {
            x = read_f64(rdata::F64_10);
        }
        (r + x) / (x + read_f64(rdata::F64_1))
    } else {
        balance / band
    };
    let hf = h as f64;
    let n = (read_u8(contract_manager_staff_state_record(read_i32(p.addr()) as usize) + staff_state::STATUS_FLAGS) & 0xf) as i32;
    let mut money = rich + (n * n) as f64 * read_f64(rdata::F64_0_05) + hf * read_f64(rdata::F64_0_002);
    money = if money > read_f64(rdata::F64_1) {
        money * read_f64(rdata::F64_0_25) + read_f64(rdata::F64_0_75)
    } else {
        money * read_f64(rdata::F64_0_2125) + read_f64(rdata::F64_0_7875) // 0.2125, 0.7875
    };
    let least = hf * read_f64(rdata::F64_0_0025) + read_f64(rdata::F64_0_5);
    if least > money {
        money = least;
    } else if read_f64(rdata::F64_2_5) < money {
        money = read_f64(rdata::F64_2_5);
    }
    // the buyer factor (0x4d1d74..0x4d2006)
    let mut dfac = read_f64(rdata::F64_1);
    if !buyer.is_null() {
        let h2 = (if h > 20 && contract.grievances() == 0 { ftol(hf * read_f64(rdata::F64_1_5)) as i16 } else { h }) as f64;
        let celtic = read_i32(G_KEY_CLUB_GLASGOW_CELTIC);
        let rangers = read_i32(G_KEY_CLUB_GLASGOW_RANGERS);
        let (b, s) = (read_i32(buyer.addr()), read_i32(seller.addr()));
        let same_city = !buyer.stadium().is_null() && !seller.stadium().is_null() && buyer.stadium().city() == seller.stadium().city();
        let floor = |d: f64, least: f64| if least > d { least } else { d };
        let clash = if (b == celtic || b == rangers) && (s == celtic || s == rangers) {
            covered!("mka_2 old firm");
            dfac = floor(h2 * read_f64(rdata::F64_0_04) + read_f64(rdata::F64_2_3), read_f64(rdata::F64_2_3)); // 2.3
            true
        } else if exe::comp_util_get_league_clash_type(buyer, seller) != 0 {
            covered!("mka_2 derby");
            dfac = if same_city {
                floor(h2 * read_f64(rdata::F64_0_03333333333) + read_f64(rdata::F64_2), read_f64(rdata::F64_2))
            } else {
                floor(h2 * read_f64(rdata::F64_0_02) + read_f64(rdata::F64_1_6), read_f64(rdata::F64_1_3))
            };
            true
        } else if buyer.addr() == seller.rival1() || buyer.addr() == seller.rival2() || buyer.addr() == seller.rival3() {
            covered!("mka_2 rival");
            dfac = if same_city {
                floor(h2 * read_f64(rdata::F64_0_02) + read_f64(rdata::F64_1_6), read_f64(rdata::F64_1_3))
            } else {
                floor(h2 * read_f64(rdata::F64_0_01) + read_f64(rdata::F64_1_3), read_f64(rdata::F64_1_3))
            };
            true
        } else {
            let bd = buyer.division();
            if !bd.is_null() && read_i32(bd.addr()) != read_i32(KEY_CLUB_COMP_A_LOWER_DIVISION) && bd == division {
                covered!("mka_2 same division");
                dfac = floor(h2 * read_f64(rdata::F64_0_005) + read_f64(rdata::F64_1), read_f64(rdata::F64_1));
                if dfac > read_f64(rdata::F64_1_3) {
                    mark(0x1000);
                }
            }
            false
        };
        if clash && !(dfac < read_f64(rdata::F64_1_3)) {
            mark(0x800);
        }
    }
    // squad importance (0x4d2006..0x4d2124)
    let k = ((rep / 50) + 1) as i16 as i32;
    let th = (k * 17) / 20;
    let mut importance = read_f64(rdata::F64_1);
    let status = contract.squad_status() & 0xf0;
    if !reasons.is_null() && status == 0x50 {
        mark(0x2000);
    } else if seen > th as i16 && age < 25 && (contract.squad_status() >> 4) < 7 {
        if !reasons.is_null() && status == 0x60 {
            mark(0x2000);
        } else {
            covered!("mka_2 squad importance");
            let rise = ftol((seen as i32 - th as i16 as i32) as f64 * (k as f64 * read_f64(rdata::F64_0_005))) as i16;
            importance = rise as f64 * read_f64(rdata::F64_0_04) + read_f64(rdata::F64_1);
            if importance < read_f64(rdata::F64_1) {
                importance = read_f64(rdata::F64_1);
            }
            if status == 0x40 {
                happy = happy * importance;
            }
            if importance > read_f64(rdata::F64_1_6) {
                mark(0x2000);
            }
        }
    }
    // the multiplier and its caps (0x4d2124..0x4d21bd)
    let mut cap = dfac * dfac * signing;
    if read_f64(rdata::F64_4_25) > cap { // 4.25
        cap = read_f64(rdata::F64_4_25);
    } else if read_f64(rdata::F64_10) < cap {
        cap = read_f64(rdata::F64_10);
    }
    let mut q = money * happy * morale_factor * importance * dfac * signing;
    if cap < q {
        q = cap;
    }
    if q > money * read_f64(rdata::F64_6) {
        q = money * read_f64(rdata::F64_6);
    }
    // the reputation terms (0x4d21bd..0x4d22fa)
    let r = ftol((sheet.current_reputation() as f64 + sheet.home_reputation() as f64) * read_f64(rdata::F64_0_3)
        + sheet.world_reputation() as f64 * read_f64(rdata::F64_0_4)) as i16 as i32;
    let mut e = rep.wrapping_add(r).wrapping_sub(4000).wrapping_mul(225);
    if e < 150_000 {
        e = 150_000;
    } else if e > 2_000_000 {
        e = 2_000_000;
    }
    let u = hf * read_f64(rdata::F64_0_5) + read_f64(rdata::F64_50);
    let v = (r as f64 - (rep as f64 * read_f64(rdata::F64_1_2) - read_f64(rdata::F64_2000))) * (r as f64 * read_f64(rdata::F64_5ENEG_08)); // 2000, 5e-8
    let mut ex = (((v + read_f64(rdata::F64_1)) * u + read_f64(rdata::F64_100)) - u) * read_f64(rdata::F64_0_01);
    if ex > read_f64(rdata::F64_1) {
        ex = game_pow(ex, read_f64(rdata::F64_5));
    }
    if read_f64(rdata::F64_1) > ex {
        ex = read_f64(rdata::F64_1);
    } else if read_f64(rdata::F64_3) < ex {
        ex = read_f64(rdata::F64_3);
    }
    // the premium (0x4d22fa..0x4d24aa)
    let ceiling = ftol(e as f64 * q);
    let vf = value as f64;
    let raw = ftol(vf * q - vf);
    let mut premium;
    if raw < 0 {
        let least = vf * read_f64(rdata::F64_NEG_0_4);
        premium = ftol(if raw as f64 > least { raw as f64 } else { least });
    } else {
        let a = raw as f64 * signing;
        let t = ftol(if a < ceiling as f64 { a } else { ceiling as f64 });
        let mut cc = signing * signing;
        if read_f64(rdata::F64_25) < cc {
            cc = read_f64(rdata::F64_25);
        }
        premium = ftol(cc * league * age_factor * t as f64);
    }
    if premium < -3_000_000 {
        premium = -3_000_000;
    } else {
        if premium > 0 && exe::staff_is_transfer_listed_or_requested(p, 0usize) != 0 {
            premium = ftol(premium as f64 * read_f64(rdata::F64_0_5));
        }
        if premium > 50_000_000 {
            premium = 50_000_000;
        }
    }
    covered!("mka_2 premium");
    let mut price = value.wrapping_add(premium);
    if ex > read_f64(rdata::F64_1) {
        covered!("mka_2 reputation premium");
        let pf = price as f64;
        let mut t = ftol(pf * ex - pf);
        if t > 5_000_000 {
            t = ftol(t as f64 * read_f64(rdata::F64_0_625) + read_f64(rdata::F64_1875000)); // 1875000
        }
        if t > 10_000_000 {
            t = ftol(t as f64 * read_f64(rdata::F64_0_125) + read_f64(rdata::F64_8750000)); // 8750000
        }
        price = price.wrapping_add(ftol(league * age_factor * t as f64));
    }
    if price < 1000 {
        price = 1000;
    }
    // the work permit, the listed player and the B team (0x4d24aa..0x4d2585)
    let at_value_teams_d = |price: i32| -> i32 {
        let a = p.value() as i32 as f64 * dfac;
        if a < price as f64 { ftol(a) } else { price }
    };
    if exe::transfer_manager_player_needs_work_permit(read_usize(G_TRANSFER_MANAGER), p, seller, 0) != 0 {
        if price >= value {
            price = value;
        }
    } else if exe::staff_is_transfer_listed_or_requested(p, 0usize) != 0 {
        covered!("mka_2 listed");
        if !reasons.is_null() {
            write_u16(reasons as usize, read_u16(reasons as usize) & 0x800);
        }
        price = at_value_teams_d(price);
    } else if !p.club_job().is_null() {
        let mut b_side: u32 = 0; // the original's slot is not initialized: the callee writes it whenever it returns a club
        if exe::club_get_linked_b_team(p.club_job(), &mut b_side, 1) != 0 && b_side == 0 && !matches!(status, 0x10 | 0x50 | 0x20 | 0x30) {
            if !reasons.is_null() {
                write_u16(reasons as usize, read_u16(reasons as usize) & 0x800);
            }
            price = at_value_teams_d(price);
        }
    }
    // the rich club's floor (0x4d2585..0x4d261f)
    if exe::human_manager_is_human_club(seller, 0, 1, 0, 0) == 0 && !reasons.is_null() && read_u16(reasons as usize) & 0x800 != 0
        && rep > 4250 && age > 18 && status != 0x70 && exe::finance_get_wealth_band(fin) != 0xff && exe::finance_get_wealth_band(fin) != 0xfe
        && price < rep.wrapping_add(25000).wrapping_mul(100) {
        covered!("mka_2 rich club floor");
        price = (p.club_job().reputation() as i32).wrapping_add(25000).wrapping_mul(100);
    }
    // at most max(3 V, V + 5 million) × D × C (0x4d261f..0x4d267e)
    let triple = value.wrapping_mul(3);
    let most = (if triple > value.wrapping_add(5_000_000) { triple } else { value.wrapping_add(5_000_000) }) as f64 * dfac * signing;
    if !((price as f64) < most) {
        price = ftol(most);
    }
    // the grievances and the contract days left (0x4d267e..0x4d27e7)
    if price > value && contract.grievances() & 0x16b != 0 {
        covered!("mka_2 grievances");
        let days = 365i32.wrapping_mul(contract.contract_expires_year() as u16 as i32 - read_u16(G_CURRENT_DATE_YEAR) as i32)
            .wrapping_add(contract.contract_expires() as i32).wrapping_sub(read_i16(G_CURRENT_DATE) as i32);
        let base = if days >= 365 { value } else { ftol(days as f64 * read_f64(rdata::F64_0_002739726027) * value as f64) };
        let mut w = days as f64 * read_f64(rdata::F64_0_0027) - read_f64(rdata::F64_0_485); // 0.0027, 0.485
        if read_f64(rdata::F64_0) > w {
            w = read_f64(rdata::F64_0);
        } else if read_f64(rdata::F64_1) < w {
            w = read_f64(rdata::F64_1);
        }
        let bf = base as f64;
        let pulled = ftol((read_f64(rdata::F64_1) - w) * bf + price as f64 * w);
        let mut x = balance * dfac;
        x = x + x;
        if read_f64(rdata::F64_1) > x {
            x = read_f64(rdata::F64_1);
        }
        let mut ratio = base.wrapping_add(pulled) as f64 / x;
        if read_f64(rdata::F64_1) > ratio {
            ratio = read_f64(rdata::F64_1);
        } else if read_f64(rdata::F64_3) < ratio {
            ratio = read_f64(rdata::F64_3);
        }
        let y = read_f64(rdata::F64_1_375) - ratio * read_f64(rdata::F64_0_375);
        price = ftol((read_f64(rdata::F64_1) - y) * bf + pulled as f64 * y);
    }
    // the big nations' ladders (0x4d27e7..0x4d3886)
    let entry = ShortlistSlot(exe::shortlist_manager_find_club_shortlist_entry(read_usize(read_usize(G_TRANSFER_MANAGER) + transfer_manager_fields::SHORTLIST_MANAGER), seller, p, 0, 1));
    let is = |g: usize| read_i32(nation.addr()) == read_i32(g);
    let big = rep > 4000 && !nation.is_null()
        && [KEY_NATION_ENGLAND, KEY_NATION_ITALY, KEY_NATION_SPAIN, KEY_NATION_FRANCE, KEY_NATION_GERMANY, KEY_NATION_SCOTLAND, KEY_NATION_UNITED_STATES, KEY_NATION_JAPAN, KEY_NATION_HOLLAND, KEY_NATION_PORTUGAL].iter().any(|&g| is(g))
        && ((nation.league_standard() as i8) > 12 || rep >= 7000)
        && fin != 0 && exe::finance_get_wealth_band(fin) != 0xff && exe::finance_get_wealth_band(fin) != 0xfe
        && exe::staff_is_transfer_listed(p, 0usize) == 0 && exe::staff_is_listed_by_request(p, 0usize) == 0;
    let same_div = || !buyer.is_null() && seller.division() == buyer.division();
    let days_left = || exe::date_days_since(contract.addr() + contract::CONTRACT_EXPIRES, read_u32(G_CURRENT_DATE), read_u32(G_CURRENT_DATE_LEAP));
    let youth = |price: i32, below: i8| -> i32 {
        if age < below && status != 0x70 && status != 0x60 && (seen as i32).wrapping_mul(50) > rep {
            covered!("mka_2 youth step");
            let ratio = seen as f64 / (125 - morale as i32 / 4) as f64;
            let lose = (age as i32 - 20).abs().wrapping_mul(1_333_333);
            let a = ratio * price as f64;
            let b = price.wrapping_sub(lose).wrapping_add(5_000_000) as f64;
            ftol(if a < b { a } else { b })
        } else {
            price
        }
    };
    let small_club = rep <= 6750 && (division.is_null() || division.reputation() <= 15);
    let g = contract.grievances();
    let target = if entry.is_null() { -2 } else { entry.target_staff_id() as i32 };
    if big && (target == read_i32(p.addr()) || (p.squad_selected_for() == 2 && seller.continental_comp_id() as i32 > -1)) {
        covered!("mka_2 ladder A");
        price = youth(price, 25);
        if small_club {
            if g != 0 && morale <= 0 {
                if g & 0x101 != 0 && days_left() > 425 {
                    match status {
                        0x10 => {
                            price = asking_step(price, 375_000, read_f64(rdata::F64_1_25));
                            if same_div() { price = asking_step(price, 50_000, read_f64(rdata::F64_1_05)); }
                        }
                        0x20 => {
                            price = asking_step(price, 200_000, read_f64(rdata::F64_1_2));
                            if same_div() { price = asking_step(price, 37_500, read_f64(rdata::F64_1_025)); }
                        }
                        _ => {}
                    }
                }
            } else {
                match status {
                    0x10 => {
                        price = asking_step(price, 750_000, read_f64(rdata::F64_1_75));
                        if same_div() { price = asking_step(price, 100_000, read_f64(rdata::F64_1_1)); }
                    }
                    0x20 => {
                        price = asking_step(price, 400_000, read_f64(rdata::F64_1_4));
                        if same_div() { price = asking_step(price, 75_000, read_f64(rdata::F64_1_075)); } // 1.075
                    }
                    0x30 => {
                        price = asking_step(price, 150_000, read_f64(rdata::F64_1_15));
                        if same_div() { price = asking_step(price, 25_000, read_f64(rdata::F64_1_025)); }
                    }
                    _ => {}
                }
            }
        } else if g != 0 && morale <= -50 {
            if g & 0x101 != 0 && days_left() > 425 {
                match status {
                    0x10 => {
                        price = asking_step_int(price, 2_500_000, 2);
                        if same_div() { price = asking_step_int(price, 1_000_000, 2); }
                    }
                    0x20 => {
                        price = asking_step(price, 1_500_000, read_f64(rdata::F64_1_5));
                        if same_div() { price = asking_step(price, 750_000, read_f64(rdata::F64_1_75)); }
                    }
                    0x30 => {
                        price = asking_step(price, 1_000_000, read_f64(rdata::F64_1_25));
                        if same_div() { price = asking_step(price, 400_000, read_f64(rdata::F64_1_25)); }
                    }
                    _ => {}
                }
            } else if !buyer.is_null() && days_left() > 225 && status != 0x70 && p.professionalism() > 5 && p.loyalty() > 5
                && !sheet.is_null() && sheet.current_reputation() > 6250 && contract.happiness() > p.loyalty().wrapping_neg()
                && age > 22 && age < 31 {
                price = asking_step(price, 1_000_000, read_f64(rdata::F64_1_25));
                if seller.division() == buyer.division() && exe::comp_util_get_league_clash_type(seller, buyer) != 0 {
                    price = asking_step(price, 400_000, read_f64(rdata::F64_1_25));
                }
            }
        } else {
            match status {
                0x10 => {
                    price = asking_step_int(price, 5_000_000, 5);
                    if same_div() { price = asking_step_int(price, 1_000_000, 2); }
                }
                0x20 => {
                    price = asking_step(price, 2_500_000, read_f64(rdata::F64_2_5));
                    if same_div() { price = asking_step(price, 750_000, read_f64(rdata::F64_1_75)); }
                }
                0x30 => {
                    price = asking_step_int(price, 1_500_000, 2);
                    if same_div() { price = asking_step(price, 400_000, read_f64(rdata::F64_1_4)); }
                }
                _ => {}
            }
        }
    } else if big && !entry.is_null() {
        if target == -1 {
            covered!("mka_2 ladder B");
            price = youth(price, 22);
            if small_club {
                if g == 0 || morale > 0 {
                    if status == 0x10 {
                        price = asking_step(price, 250_000, read_f64(rdata::F64_1_25));
                        if same_div() { price = asking_step(price, 50_000, read_f64(rdata::F64_1_05)); }
                    } else if status == 0x20 || contract.happiness() as i32 > 40 - p.loyalty() as i32 {
                        price = asking_step(price, 100_000, read_f64(rdata::F64_1_1));
                        if same_div() { price = asking_step(price, 25_000, read_f64(rdata::F64_1_025)); }
                    }
                }
            } else if g != 0 && morale <= 0 {
                if g & 0x101 != 0 && days_left() > 425 {
                    match status {
                        0x10 => {
                            price = asking_step(price, 500_000, read_f64(rdata::F64_1_25));
                            if same_div() { price = asking_step(price, 250_000, read_f64(rdata::F64_1_1)); }
                        }
                        0x20 => {
                            price = asking_step(price, 1_000_000, read_f64(rdata::F64_1_2));
                            if same_div() { price = asking_step(price, 200_000, read_f64(rdata::F64_1_05)); }
                        }
                        0x30 => {
                            price = asking_step(price, 750_000, read_f64(rdata::F64_1_15));
                            if same_div() { price = asking_step(price, 150_000, read_f64(rdata::F64_1_02)); }
                        }
                        _ => {}
                    }
                } else if days_left() > 225 && status != 0x70 && p.loyalty() as i32 + p.professionalism() as i32 > 10
                    && !sheet.is_null() && sheet.current_reputation() > 5250 && contract.happiness() > 10i8.wrapping_sub(p.loyalty())
                    && age > 22 && age < 31 {
                    price = asking_step(price, 750_000, read_f64(rdata::F64_1_15));
                    if same_div() { price = asking_step(price, 150_000, read_f64(rdata::F64_1_02)); }
                }
            } else {
                match status {
                    0x10 => {
                        price = asking_step_int(price, 2_000_000, 2);
                        if same_div() { price = asking_step(price, 100_000, read_f64(rdata::F64_1_1)); }
                    }
                    0x20 => {
                        price = asking_step(price, 1_500_000, read_f64(rdata::F64_1_5));
                        if same_div() { price = asking_step(price, 75_000, read_f64(rdata::F64_1_075)); } // 1.075
                    }
                    0x30 => {
                        price = asking_step(price, 1_000_000, read_f64(rdata::F64_1_5));
                        if same_div() { price = asking_step(price, 20_000, read_f64(rdata::F64_1_02)); }
                    }
                    _ => {}
                }
            }
        }
    } else if entry.is_null() && price > value {
        // no shortlist entry outside the big nations' conditions: the price comes back towards the value
        covered!("mka_2 pull to value");
        price = if h < 60 {
            ftol(value as f64 * read_f64(rdata::F64_0_67) + price as f64 * read_f64(rdata::F64_0_33))
        } else {
            let t = read_f64(rdata::F64_1_27) - hf * read_f64(rdata::F64_0_01); // 1.27
            ftol((read_f64(rdata::F64_1) - t) * price as f64 + value as f64 * t)
        };
    }
    // the youngster floor (0x4d3886..0x4d402e)
    if age < 24 && flag != 0 && seen > 110 && !nation.is_null() && status != 0x70 {
        let mut bonus: i32 = 0;
        let mut si = seen;
        if sheet.goalkeeper() != 20 {
            let af = read_f64(rdata::F64_2_6) - age as f64 * read_f64(rdata::F64_0_07); // 2.6, 0.07
            let pace = (sheet.player_pace() as u8).wrapping_add(sheet.acceleration() as u8) as i8;
            let physical = ftol((sheet.stamina() as f64 * read_f64(rdata::F64_1_2) + sheet.strength() as f64) * af
                + sheet.teamwork() as f64 * read_f64(rdata::F64_0_8) + sheet.work_rate() as f64 * read_f64(rdata::F64_1_2)
                + sheet.jumping() as f64 * read_f64(rdata::F64_0_75)) as i8;
            let mut dribbling = ftol(exe::staff_get_player_attribute(p, 11) as f64 * af) as i8;
            if dribbling >= 20 {
                dribbling = 20;
            }
            let mut finishing = ftol(exe::staff_get_player_attribute(p, 12) as f64 * af) as i8;
            if finishing >= 20 {
                finishing = 20;
            }
            let sq = |a: i8, b: i32| ((a as i32 - b) * (a as i32 - b)) as i16;
            let sqf = |a: i8, f: f64| ftol(((a as i32 - 15) * (a as i32 - 15)) as f64 * f) as i16;
            if pace == 40 {
                si = seen.wrapping_add(if physical > 85 { 15 } else if physical > 75 { 10 } else if physical > 65 { 8 } else if physical > 50 { 5 } else if physical > 35 { 3 } else { 0 });
                if dribbling > 15 { si = si.wrapping_add(sq(dribbling, 13)); }
                if finishing > 15 { si = si.wrapping_add(sq(finishing, 14)); }
            } else if pace > 34 {
                si = seen.wrapping_add(if physical > 75 { 8 } else if physical > 65 { 5 } else if physical > 50 { 3 } else if physical > 35 { 1 } else { 0 });
                if dribbling > 15 { si = si.wrapping_add(sq(dribbling, 15)); }
                if finishing > 15 { si = si.wrapping_add(sqf(finishing, read_f64(rdata::F64_0_8))); }
            } else if pace > 25 {
                si = seen.wrapping_add(if physical > 75 { 5 } else if physical > 65 { 3 } else if physical > 50 { 1 } else if physical < 35 { -3 } else { 0 });
                if dribbling > 15 { si = si.wrapping_add(sqf(dribbling, read_f64(rdata::F64_0_8))); }
                if finishing > 15 { si = si.wrapping_add(sqf(finishing, read_f64(rdata::F64_0_5))); }
            } else if pace < 15 {
                si = seen.wrapping_sub(if physical > 50 { 5 } else if physical > 35 { 8 } else { 10 });
            }
        }
        if !entry.is_null() && target == read_i32(p.addr()) {
            si = si.wrapping_add((rep / 1000) as i16);
        }
        match status {
            0x10 => {
                if age < 19 && (rep / 500 + si as i32) < 121 {
                    si = 121;
                } else {
                    si = si.wrapping_add((rep / 500) as i16);
                }
            }
            0x20 | 0x30 => si = si.wrapping_add((if age >= 19 { rep / 670 } else { rep / 500 }) as i16),
            0x40 if age < 19 => si = si.wrapping_add((rep / 670) as i16),
            _ => {}
        }
        if age > 20 && sheet.current_ability() < 45 {
            si = si.wrapping_add((rep / -1000) as i16);
        }
        if seen > 120 && seller.training() > 10 {
            si = si.wrapping_add(seller.training() as i16 - 10);
        }
        let manager = seller.manager();
        if !manager.is_null() && !manager.non_player().is_null() {
            if exe::human_manager_is_human_club(seller, 1, 1, 0, 0) == 0 {
                covered!("mka_2 manager youngsters");
                si = si.wrapping_add(manager.non_player().youngsters() as i16 - 10);
            }
            if exe::date_operator_3e(p.addr() + staff::DATE_JOINED_CLUB, manager.date_joined_club() as u32, manager.date_joined_club_leap_year() as u32) != 0 {
                let pa = sheet.potential_ability();
                if si < pa {
                    si = si.wrapping_add(ftol((pa as i32 - si as i32) as f64 * read_f64(rdata::F64_0_5)) as i16);
                }
            }
        }
        if si > 120 {
            covered!("mka_2 youngster floor");
            let mut c = rep as f64 * read_f64(rdata::F64_0_0167) + read_f64(rdata::F64_100); // 0.0167
            if read_f64(rdata::F64_150) > c {
                c = read_f64(rdata::F64_150);
            } else if read_f64(rdata::F64_220) < c {
                c = read_f64(rdata::F64_220);
            }
            let c = ftol(c) as i16;
            if si >= c {
                si = c;
            }
            if si > 150 && !entry.is_null() && rep >= 2500 && (nation.league_standard() as i8) > 10 {
                let mut t = (si as i32).wrapping_mul(4) - 600;
                if t >= 200 {
                    t = 200;
                }
                let t = t as i16 as i32;
                bonus = ftol(t.wrapping_mul(t).wrapping_mul(250) as f64 * (rep as f64 * read_f64(rdata::F64_0_0001666666667)));
            }
            let s2 = (si as i32).wrapping_mul(si as i32).wrapping_sub(14400).wrapping_mul(250);
            let mut y = ftol(s2 as f64 * read_f64(rdata::F64_0_6153846154) + bonus as f64); // 0.6153846
            let ls = nation.league_standard() as i8;
            if ls < 13 || seller.professional_status() as i8 == 3 {
                let mut r = seller.reputation();
                if seller.professional_status() as i8 == 3 && r < 5250 {
                    r = ftol(r as f64 * read_f64(rdata::F64_0_75)) as i16;
                }
                if ls < 5 && r > 4000 {
                    r = (4000 - ftol((r as i32 - 4000) as f64 * read_f64(rdata::F64_NEG_0_2))) as i16;
                }
                if r < 5250 {
                    y = ftol(r as f64 * read_f64(rdata::F64_0_0001904761905) * y as f64); // 1/5250
                }
            }
            if g != 0 {
                if morale < -50 {
                    y = ftol(y as f64 * read_f64(rdata::F64_0_75));
                }
                if g & 0x80_0000 != 0 {
                    y = ftol(y as f64 * read_f64(rdata::F64_0_8));
                }
                if exe::staff_contract_get_flags(contract) & 8 != 0 {
                    y = ftol(y as f64 * read_f64(rdata::F64_0_95));
                }
                let g2 = contract.grievances();
                if g2 & 1 != 0 {
                    y = ftol(y as f64 * read_f64(rdata::F64_0_9));
                }
                if g2 & 0x40 != 0 {
                    y = ftol(y as f64 * read_f64(rdata::F64_0_9));
                }
            }
            if p.loyalty() < 6 && p.professionalism() < 10 {
                if contract.morale() < 0 {
                    y = ftol(y as f64 * read_f64(rdata::F64_0_9));
                }
                if !buyer.is_null() && buyer.reputation() as i32 - 750 > rep {
                    y = ftol(y as f64 * read_f64(rdata::F64_0_9));
                }
            } else if p.loyalty() > 15 && contract.morale() >= 0 {
                y = ftol(y as f64 * read_f64(rdata::F64_1_1));
            }
            if price < y {
                price = y;
                mark(0x2000);
            }
        }
    }
    // the age cap (0x4d402e..0x4d4159)
    let mut a = age;
    if sheet.goalkeeper() == 20 {
        a = a.wrapping_sub(3);
    }
    let over = match a {
        29 => Some(5_000_000),
        30 => Some(4_000_000),
        31 => Some(3_250_000),
        32 => Some(2_500_000),
        33 => Some(1_750_000),
        34 => Some(1_000_000),
        35 => Some(500_000),
        36 => Some(200_000),
        37 => Some(100_000),
        38..=45 => Some(0),
        _ => None,
    };
    if let Some(over) = over {
        let most = value.wrapping_add(over);
        if price >= most {
            covered!("mka_2 age cap");
            price = most;
        }
    }
    // Portugal and South Korea (0x4d4159..0x4d422a)
    if !nation.is_null() {
        if is(KEY_NATION_PORTUGAL) {
            if price > value {
                let pf = price as f64;
                let x = if price < 6_000_000 {
                    (pf * read_f64(rdata::F64_1_666666667ENEG_07) * read_f64(rdata::F64_0_6) + read_f64(rdata::F64_0_3)) * pf
                } else {
                    pf * read_f64(rdata::F64_0_9)
                };
                price = ftol(if value as f64 > x { value as f64 } else { x });
            }
        } else if is(KEY_NATION_SOUTH_KOREA) && price > value && price > 50_000 {
            price = ftol(price.wrapping_sub(50_000) as f64 * read_f64(rdata::F64_0_15) + read_f64(rdata::F64_50000));
        }
    }
    if exe::staff_contract_has_active_release_clause(contract) != 0 && price >= contract.release_fee() as i32 {
        return contract.release_fee() as i32;
    }
    price
}

/// Comparer for `calc_asking_price`: side by side from the same draw state, checking the result, the reasons and the
/// regions of `calc_player_value` (the draw state, `G_CONTRACT_LOOKUP_RESULT` and the date statics).
pub(crate) unsafe extern "thiscall" fn compare_calc_asking_price(this: usize, seller: usize, buyer: usize, player: usize, reasons: *mut u16, adjust: u32, flag: u32) -> i32 {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, usize, usize, *mut u16, u32, u32) -> i32>(IDX_CALC_ASKING_PRICE);
    let mut reg = player_value_regions().to_vec();
    if !reasons.is_null() {
        reg.push((reasons as usize, 2));
    }
    let (r, n, equal, mo, mr) = crate::comparison::side_by_side_light(&reg, || o(this, seller, buyer, player, reasons, adjust, flag),
        || crate::rng::without_counting(|| calc_asking_price(this, seller, buyer, player, reasons, adjust, flag)));
    SCOREBOARD.record(equal && r == n, || format!("calc_asking_price(seller {:#x}, buyer {:#x}, player {:#x}, adjust {}, flag {}) original={} rust={} {:x?} x {:x?}", seller, buyer, player, adjust as u8, flag, r, n, mo, mr));
    r
}

/// The person decides on his contract offers (the decision date of type 3 fell due): each open offer gets a score and
/// the best one above 2.75 is accepted; the others are turned down.
///
/// k = (`professionalism` − `ambition` − 9 + `loyalty`) × 1/300. With a pending transfer offer
/// (`TRANSFER_MANAGER::player_has_pending_offer`): a new type 3 decision date two days from today
/// (`exe::contract_manager_add_decision_date` at the current slice) and nothing else. Otherwise the offers in
/// `contract_manager_fields::CONTRACT_OFFERS` for the person with `contract_offer::DECISION_VALID` set
/// (`choose_contract_offer`): a plain offer (`contract_offer::TRANSFER_OFFER_SLOT` −1) from a club that is not the one
/// of his contract (stored in `G_CONTRACT_LOOKUP_RESULT`), outside loans, is stale: removed from the list and from the
/// counter (byte +8 of the 79-byte record). State 2 (already agreed) marks an agreed offer; other states are skipped.
/// State 0: a loan (type 5) is worth the will (`staff_interest_in_joining_club`, loan 1, status 8) and a trial (type
/// 6) the will with the squad status the club gives (`get_squad_status_for_club`); taken at once when above the best
/// so far and at least 3.15. Any other: the squad status (high nibble of `contract::SQUAD_STATUS`) goes to the
/// transfer offer's entry for the person; the desired contract at the club (`exe::staff_contract_set_to_desired_contract`
/// with −1, the status and the job `contract_offer::JOB`); ratio = value(offer) / value(desired)
/// (`exe::staff_contract_calc_contract_value`, both against the desired) − k; the will is
/// `staff_interest_in_joining_club` for a player (no non-player sheet, or job 11), otherwise
/// `exe::staff_interest_in_job_at_club`, averaged with the first for a player job; an offer from the club of his
/// contract is a renewal: a ratio of at least 0.99 lifts a will up to 3.15 to 3.15; a ratio below 0.6 is 0. Refused
/// (0): a job other than plain player for someone without a non-player sheet when no spare record is left
/// (`PLAYER_REGEN::has_spare_non_player_record`), or a ratio above 0.5 with a work permit needed
/// (`exe::transfer_manager_player_needs_work_permit`) and the offer's end less than 90 days away. Each one goes into
/// two local lists (pointer, score). Then: ratio ≥ 0.9, or above 0.7 with a will above 3.5, lifts the will to at least
/// 3.15; above 0.8 with a will above 3.15 keeps it; otherwise turned down. Score = will × ratio; the highest above the
/// best so far is chosen; a renewal not chosen is remembered. An agreed offer, or a manager candidate for a vacancy
/// (`exe::manager_manager_is_vacancy_candidate`, with a non-player sheet), chooses nothing.
///
/// Second pass over the evaluated offers: the chosen one becomes state 2 (`Media::remove_transfer_interest`,
/// `TRANSFER_MANAGER::set_agreed_contract_flag`); the others state 1, with the rejected terms
/// (`TRANSFER_MANAGER::handle_player_rejected_terms`, the chosen offer as the third argument) when tied to a transfer
/// offer or the response news (`contract_manager_post_offer_response_news`, flag 1 for the turned-down renewal of a
/// player in job 11 when nothing is chosen). None chosen: a turned-down renewal sets bit 0x80 of
/// `staff_state::STATUS_FLAGS`. Chosen, outside loans and trials, with a score above 10: when random(max(40 − score,
/// 5)) < `loyalty` and the club has a manager (reputation above 4500, or random(4) = 0), the person comes to favour
/// the manager (random(2) ≠ 0, `exe::staff_add_favoured_staff`) or the club (`exe::staff_add_favoured_club`).
///
/// Third pass: with a chosen offer, an offer of the same club without a transfer completes the contract
/// (`TRANSFER_MANAGER::complete_accepted_contract_offer` with the local copy; on success, a staff job for someone
/// without a non-player sheet takes a spare record (`PLAYER_REGEN::take_spare_non_player_record`; an id outside
/// 0..=count shows the line 0x13b4 box), a human club of his contract updates the coaches and the scouts' lists, and
/// the player value is recomputed (`exe::contract_manager_calc_player_value`, `contract::TRANSFER_STATUS` bit 4 of
/// the copy)); it leaves the list (counter − 1, `exe::transfer_manager_clear_agreed_contract_flag`). With a transfer
/// it stays. An offer of another club leaves the list (into `contract_manager_fields::HELD_OFFERS` when the chosen one
/// has a transfer; its club into the third local list). With none chosen, every offer outside state 3 leaves. A failed
/// completion ends here. Finally: with a transfer, the accepted terms (`TRANSFER_MANAGER::handle_player_accepted_terms`
/// with the copy, the job dword and the clubs list; a spare record first for a staff job without a sheet), otherwise
/// the response news of the copy; bit 0x80 cleared. Defect of the original: the spare record id is accepted up to the
/// count itself (`> count` is the error, not `>=`).
/// Original: `CONTRACT_MANAGER::resolve_contract_offers` (0x4ce4e0, contract_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn resolve_contract_offers(this: usize, person: usize) {
    use resolve_offers_fns::*;
    let p = Staff(person);
    let mut chosen_buf = [0u8; 0x70]; // [esp+0x88]: the local copy of the chosen offer
    let chosen = Contract(chosen_buf.as_mut_ptr() as usize);
    exe::new_staff_contract(chosen);
    exe::date_date_54a110(chosen.addr() + contract_offer::OFFER_DATE);
    let mut buf = [[0u8; 0x10]; 3];
    let l1 = Llist(buf[0].as_mut_ptr() as usize); // the evaluated offers (pointers)
    let l2 = Llist(buf[1].as_mut_ptr() as usize); // their scores (doubles)
    let l3 = Llist(buf[2].as_mut_ptr() as usize); // the clubs of the other offers (ids)
    exe::new_llist(l1);
    exe::new_llist(l2);
    let mut desired_buf = [0u8; 0x50];
    let desired = desired_buf.as_mut_ptr() as usize;
    exe::new_staff_contract(desired);
    exe::new_llist(l3);
    'body: {
        if tm_call1(FN_PLAYER_HAS_PENDING_OFFER, person) != 0 {
            covered!("mkd_4 postponed");
            let mut d = [0u32; 2];
            exe::date_add_days(G_CURRENT_DATE, d.as_mut_ptr() as usize, 2);
            exe::contract_manager_add_decision_date(this, person, d.as_ptr() as *const u8, read_u8(G_CURRENT_DAY_SLICE) as u32, 3);
            break 'body;
        }
        let c = choose_contract_offer(this, p, desired, Some((l1, l2)));
        let best = c.best;
        // second pass: states, news, rejected terms
        l2.set_cursor(l2.head());
        l1.set_cursor(l1.head());
        loop {
            let node = exe::llist_get_next(l1);
            if node == 0 {
                break;
            }
            let _score = read_f64(exe::llist_get_next(l2));
            let o = read_usize(node);
            if o == best && !c.accepted {
                ContractOffer(o).set_state(2);
                remove_transfer_interest(person);
                tm_call1(FN_SET_AGREED_CONTRACT_FLAG, person);
            } else {
                ContractOffer(o).set_state(1);
                let slot = ContractOffer(o).transfer_offer_slot() as i32;
                if slot != -1 {
                    handle_player_rejected_terms(person, slot, best);
                } else {
                    let flag = c.rejected_own == o && !p.player().is_null() && read_u8(c.rejected_own + contract_offer::JOB) == 0xb && best == 0;
                    post_offer_response_news(this, o, flag as u32);
                }
            }
        }
        let state = read_usize(G_STAFF_STATE_TABLE).wrapping_add(read_usize(person).wrapping_mul(staff_state::SIZE));
        if best == 0 {
            if c.rejected_own != 0 {
                covered!("mkd_4 renewal turned down");
                write_u8(state + staff_state::STATUS_FLAGS, read_u8(state + staff_state::STATUS_FLAGS) | 0x80);
            }
        } else {
            // the original copies the chosen offer field by field (the dates through Date::operator=): the same 0x6f bytes
            core::ptr::copy_nonoverlapping(best as *const u8, chosen.addr() as *mut u8, OFFER_SIZE);
            let kind = chosen.contract_type() & 0x3f;
            if kind != 5 && kind != 6 && c.best_score > read_f64(rdata::F64_10) {
                let mut n = read_f64(rdata::F64_40) - c.best_score;
                if n < read_f64(rdata::F64_5) {
                    n = read_f64(rdata::F64_5);
                }
                let r = exe::utils_random(ftol(n));
                let id = read_i32(chosen.addr() + contract_offer::CLUB_ID);
                if (p.loyalty() as i32) > r && id > -1 {
                    let club = club_at(id as isize);
                    if !club.manager().is_null() && (club.reputation() as i16 > 0x1194 || exe::utils_random(4) == 0) {
                        covered!("mkd_4 favoured");
                        if exe::utils_random(2) != 0 {
                            exe::staff_add_favoured_staff(p, club.manager(), 1);
                        } else {
                            exe::staff_add_favoured_club(p, club, 1);
                        }
                    }
                }
            }
        }
        // third pass: complete, hold or drop the offers
        let list = || Llist(read_usize(this + contract_manager_fields::CONTRACT_OFFERS));
        let mut failed = false;
        l1.set_cursor(l1.head());
        loop {
            let node = exe::llist_get_next(l1);
            if node == 0 {
                break;
            }
            let o = read_usize(node);
            if best != 0 {
                let transfer = read_i32(chosen.addr() + contract_offer::TRANSFER_OFFER_SLOT);
                if read_usize(o + contract_offer::CLUB_ID) == read_usize(chosen.addr() + contract_offer::CLUB_ID) {
                    if transfer != -1 {
                        continue;
                    }
                    failed = tm_call1(FN_COMPLETE_ACCEPTED_CONTRACT_OFFER, chosen.addr()) == 0;
                    if !failed {
                        covered!("mkd_4 contract completed");
                        if exe::database_is_not_plain_player_job(read_u8(chosen.addr() + contract_offer::JOB) as i8) != 0 && p.non_player().is_null() {
                            let (mut id, mut nation, mut second) = (0i32, 0u32, 0u32);
                            take_spare_non_player_record(&mut id as *mut i32 as usize, &mut nation as *mut u32 as usize, &mut second as *mut u32 as usize);
                            if id < 0 || id > read_i32(G_NON_PLAYER_COUNT) {
                                show_contract_error_box(0x13b4);
                            } else {
                                p.set_non_player(NonPlayer(read_usize(G_NON_PLAYER_TABLE).wrapping_add((id as usize).wrapping_mul(0x44))));
                            }
                        }
                        let club = current_contract_club(p);
                        let mut flag = None;
                        if !club.is_null() && exe::human_manager_is_human_club(club, 1, 1, 0, 0) != 0 {
                            exe::training_manager_update_coach_assignments(read_usize(G_TRAINING_MANAGER), p.club_job(), 0);
                            exe::scout_manager_sync_scout_lists(read_usize(G_SCOUT_MANAGER), club.manager());
                            if chosen.transfer_status() & 4 != 0 && !p.player().is_null() {
                                flag = Some(1);
                            }
                        } else if !p.player().is_null() {
                            chosen.set_transfer_status(chosen.transfer_status() | 4);
                            flag = Some(0);
                        }
                        if let Some(f) = flag {
                            let v = exe::contract_manager_calc_player_value(this, p, club, 0, -1, f);
                            p.set_value(v as usize);
                        }
                    }
                    exe::llist_remove(list(), o);
                    resolve_offers_count_down(p);
                    exe::transfer_manager_clear_agreed_contract_flag(read_usize(G_TRANSFER_MANAGER), person as *const u32);
                    continue;
                }
                if transfer != -1 {
                    // held until the transfer goes through
                    if read_usize(this + contract_manager_fields::HELD_OFFERS) == 0 {
                        let m = exe::crt_operator_new(0xe);
                        let h = if m != 0 { exe::new_llist(m) } else { 0 };
                        write_usize(this + contract_manager_fields::HELD_OFFERS, h);
                    }
                    exe::llist_add_tail(read_usize(this + contract_manager_fields::HELD_OFFERS), o, OFFER_SIZE as u32);
                }
                exe::llist_add_tail(l3, o + contract_offer::CLUB_ID, 4);
            } else if ContractOffer(o).state() == 3 {
                continue;
            }
            exe::llist_remove(list(), o);
            resolve_offers_count_down(p);
        }
        if failed || best == 0 {
            break 'body;
        }
        let transfer = read_i32(chosen.addr() + contract_offer::TRANSFER_OFFER_SLOT);
        if transfer != -1 {
            covered!("mkd_4 accepted terms");
            if exe::database_is_not_plain_player_job(read_u8(chosen.addr() + contract_offer::JOB) as i8) != 0 && p.non_player().is_null() {
                take_spare_non_player_record(best + contract_offer::RESERVED_RECORD, best + contract_offer::RESERVED_RECORD_ARG1, best + contract_offer::RESERVED_RECORD_ARG2);
            }
            handle_player_accepted_terms(person, transfer, chosen.addr(), read_u32(chosen.addr() + contract_offer::JOB), l3.addr());
        } else {
            post_offer_response_news(this, chosen.addr(), 0);
        }
        let state = read_usize(G_STAFF_STATE_TABLE).wrapping_add(read_usize(person).wrapping_mul(staff_state::SIZE));
        write_u8(state + staff_state::STATUS_FLAGS, read_u8(state + staff_state::STATUS_FLAGS) & 0x7f);
    }
    exe::drop_llist(l3);
    exe::drop_llist(l2);
    exe::drop_llist(l1);
}

/// Comparer for `resolve_contract_offers`.
///
/// The decision allocates, draws, posts news and signs contracts (it cannot run twice), so only the original runs; the
/// plan is the copy's evaluation (`choose_contract_offer` without lists: nothing removed, the entries put back; the
/// generator, the lookup and the static dates restored). After the original: with nothing chosen, the person's contract
/// is the same (club, wage, end) and bit 0x80 of `staff_state::STATUS_FLAGS` is the old one plus the turned-down
/// renewal; with an offer chosen, the contract is either the same (a failed completion, a loan, a transfer still to go
/// through) or has the chosen club and wage, and the bit is cleared or untouched. With a pending transfer offer (the
/// decision is postponed) only the original runs.
pub(crate) unsafe extern "thiscall" fn compare_resolve_contract_offers(this: usize, person: usize) {
    use resolve_offers_fns::*;
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize)>(IDX_RESOLVE_CONTRACT_OFFERS);
    let p = Staff(person);
    if tm_call1(FN_PLAYER_HAS_PENDING_OFFER, person) != 0 {
        return o(this, person);
    }
    let mut regions = vec![(G_CONTRACT_LOOKUP_RESULT, 4usize)];
    regions.extend(TRANSFER_MANAGER_DATE_STATICS);
    regions.extend(crate::rng::STATE_REGIONS);
    let before = crate::comparison::MemorySnapshot::read(&regions);
    let mut desired_buf = [0u8; 0x50];
    let desired = desired_buf.as_mut_ptr() as usize;
    exe::new_staff_contract(desired);
    let plan = crate::rng::pause_trace(|| crate::rng::without_counting(|| choose_contract_offer(this, p, desired, None)));
    before.write_back();
    let terms = || {
        let c = get_contract(person);
        if c.is_null() { (usize::MAX, 0, 0) } else { (c.club(), c.wage(), read_u64(c.addr() + contract::CONTRACT_EXPIRES)) }
    };
    let state = read_usize(G_STAFF_STATE_TABLE).wrapping_add(read_usize(person).wrapping_mul(staff_state::SIZE)) + staff_state::STATUS_FLAGS;
    let (t0, bit0) = (terms(), read_u8(state) & 0x80);
    let chosen = if plan.best != 0 { Some((read_usize(plan.best + contract_offer::CLUB_ID), read_i32(plan.best + contract::WAGE))) } else { None };
    o(this, person);
    let (t1, bit1) = (terms(), read_u8(state) & 0x80);
    let same = match chosen {
        None => t1 == t0 && bit1 == (bit0 | if plan.rejected_own != 0 { 0x80 } else { 0 }),
        Some((club, wage)) => (t1 == t0 || (t1.0 == club && t1.1 == wage)) && (bit1 == 0 || bit1 == bit0),
    };
    SCOREBOARD.record(same, || format!(
        "resolve_contract_offers(person {:#x}): plan best {:?} score {} renewal turned down {} agreed {}; contract {:x?} -> {:x?}, bit {:#x} -> {:#x}",
        read_usize(person), chosen, plan.best_score, plan.rejected_own != 0, plan.accepted, t0, t1, bit0, bit1));
}

/// Two dates (day i16 at +0, year at +2) are the same day.
pub(crate) unsafe fn contract_day_same(a: usize, b: usize) -> bool {
    read_u16(a + 2) == read_u16(b + 2) && read_u16(a) == read_u16(b)
}

/// Slice 0: the fixed dates today + 7, 30, 60, 91, 121, 152, 182, 365, 550 and 1095 (`exe::date_add_days`, copied
/// with `exe::date_operator_3d`).
pub(crate) unsafe fn contract_day_fixed_dates(date: usize) {
    use contract_day_globals::*;
    let dates: [(usize, u32); 10] = [
        (G_CONTRACT_DATE_PLUS_7_DAYS, 7),
        (G_CONTRACT_DATE_PLUS_30_DAYS, 0x1e),
        (G_CONTRACT_DATE_PLUS_60_DAYS, 0x3c),
        (G_CONTRACT_DATE_PLUS_91_DAYS, 0x5b),
        (G_CONTRACT_DATE_PLUS_121_DAYS, 0x79),
        (G_CONTRACT_DATE_PLUS_152_DAYS, 0x98),
        (G_CONTRACT_DATE_PLUS_182_DAYS, 0xb6),
        (G_CONTRACT_DATE_PLUS_365_DAYS, 0x16d),
        (PLUS_550_DAYS, 0x226),
        (PLUS_1095_DAYS, 0x447),
    ];
    for (g, n) in dates {
        let mut t = [0u8; 8];
        let mut u = [0u8; 8];
        let r = exe::date_add_days(date, t.as_mut_ptr() as usize, n);
        exe::date_operator_3d(g, u.as_mut_ptr() as usize, r);
    }
}

/// The contract talks expire (25 − the person's loyalty) × 2 days after their date (+0xc): an expired record is
/// overwritten by the last one (21 bytes), the count goes down and the same place is looked at again; then the records
/// are sorted again (qsort with 0x4dc970).
pub(crate) unsafe fn contract_day_expire_talks(this: usize, date: usize) {
    let mut i: i32 = 0;
    let mut off: i32 = 0;
    while i < read_i32(this + contract_manager_fields::TALKS_COUNT) {
        let talks = read_usize(this + contract_manager_fields::TALKS_RECORDS);
        let rec = talks.wrapping_add(off as usize);
        let p = staff_at(read_i32(rec + 8) as isize);
        let days = (25 - p.loyalty() as i32) * 2; // mke2: the talks last (25 − loyalty) × 2 days
        let mut t = [0u8; 8];
        let end = exe::date_add_days(rec + contract_talks::DATE, t.as_mut_ptr() as usize, days as u32);
        if fill_slot_date_before(end, date) {
            let n = read_i32(this + contract_manager_fields::TALKS_COUNT);
            let last = talks.wrapping_add((n as usize).wrapping_mul(21)).wrapping_sub(21);
            core::ptr::copy(last as *const u8, rec as *mut u8, 21);
            write_i32(this + contract_manager_fields::TALKS_COUNT, n - 1);
            i -= 1;
            off -= 21;
            covered!("mke_2 talks expired");
        }
        i += 1;
        off += 21;
    }
    let n = read_i32(this + contract_manager_fields::TALKS_COUNT);
    if n != 0 {
        exe::crt_qsort(read_usize(this + contract_manager_fields::TALKS_RECORDS), n as u32, 21, contract_day_globals::COMPARE_TALKS);
    }
}

/// The value of the person: at a human club, a player (`exe::database_is_player_job`) with `TRANSFER_STATUS` bit 4 and
/// a sheet is valued again (`exe::contract_manager_calc_player_value` with 1), then capped by an active release fee;
/// at an AI club, a player only on odd days of the year, bit 4 set, valued with 0 and capped; a non-player every day
/// (bit 4 set, valued with 0, no cap); without a contract or a club, 0.
pub(crate) unsafe fn contract_day_value(this: usize, date: usize, p: Staff, club: Club, c: Contract) {
    let cap = |c: Contract| {
        if exe::staff_contract_has_active_release_clause(c) != 0 && (p.value() as i32) > (c.release_fee() as i32) {
            p.set_value(((c.release_fee() as i32)) as usize);
        }
    };
    if club.is_null() || c.is_null() {
        p.set_value((0) as usize);
        return;
    }
    let ts = c.addr() + contract::TRANSFER_STATUS;
    if exe::human_manager_is_human_club(club, 1, 1, 0, 0) != 0 && exe::database_is_player_job(p.job_for_club() as i8) != 0 {
        if read_u8(ts) & 4 != 0 && !p.player().is_null() {
            p.set_value((exe::contract_manager_calc_player_value(this, p, club, 0, -1, 1)) as usize);
        }
        cap(c);
        return;
    }
    if exe::database_is_player_job(p.job_for_club() as i8) != 0 {
        if (read_i16(date) as i32) % 2 == 0 { // mke2: the AI's players are valued on odd days
            return;
        }
        write_u8(ts, read_u8(ts) | 4);
        p.set_value((exe::contract_manager_calc_player_value(this, p, club, 0, -1, 0)) as usize);
        cap(c);
        return;
    }
    write_u8(ts, read_u8(ts) | 4);
    p.set_value((exe::contract_manager_calc_player_value(this, p, club, 0, -1, 0)) as usize);
}

/// The loan contract (index +4 of the 79-byte record) ending today: without a club job only the index becomes −1;
/// otherwise the end news 6 (outside contract type 7) and `end_loan` (0x4d07e0). Returns the loan contract (0 none).
pub(crate) unsafe fn contract_day_loan_end(this: usize, date: usize, p: Staff) -> Contract {
    let loan = contract_day_contract(this, p, 4);
    if loan.is_null() {
        return loan;
    }
    if contract_day_same(date, loan.addr() + contract::CONTRACT_EXPIRES) {
        if p.club_job().is_null() {
            write_i32(contract_manager_staff_state_record(read_usize(p.addr())) + 4, -1);
        } else {
            if loan.contract_type() & 0x3f != 7 {
                contract_day_end_news(this, p, 6, 0);
            }
            covered!("mke_2 loan ended");
            let f: unsafe extern "thiscall" fn(usize, usize) = core::mem::transmute(FN_CONTRACT_MANAGER_END_LOAN); // end_loan
            f(this, p.addr());
        }
    }
    loan
}

/// Before the transfer rules change (`G_TRANSFER_RULE_CHANGE_DATE` after today), for a person with a player sheet: the
/// six rule dates (today + 7, 30, 42, 60, 70, 91) are recomputed; a contract started over 180 days ago
/// (`exe::date_days_since`) and ending before today + 1095, when the change falls on one of those dates, at a club that
/// does not dislike him (`exe::club_dislikes_staff`) and whose manager does not (`exe::staff_is_disliked_by`), not human,
/// with the person under 32: status 1 renews (1.0); 2 and 3 with current reputation above 6750, or under 24 with
/// potential above 100; 5 with potential above 100.
pub(crate) unsafe fn contract_day_rule_change(this: usize, date: usize, p: Staff, club: Club, c: Contract) {
    use contract_day_globals::*;
    if !fill_slot_date_before(date, G_TRANSFER_RULE_CHANGE_DATE) {
        return;
    }
    let rules: [(usize, u32); 6] = [
        (RULE_PLUS_7_DAYS, 7),
        (RULE_PLUS_30_DAYS, 0x1e),
        (RULE_PLUS_42_DAYS, 0x2a),
        (RULE_PLUS_60_DAYS, 0x3c),
        (RULE_PLUS_70_DAYS, 0x46),
        (RULE_PLUS_91_DAYS, 0x5b),
    ];
    for (g, n) in rules {
        let mut t = [0u8; 8];
        let mut u = [0u8; 8];
        let r = exe::date_add_days(date, t.as_mut_ptr() as usize, n);
        exe::date_operator_3d(g, u.as_mut_ptr() as usize, r);
    }
    let s = c.addr() + contract::DATE_STARTED;
    if exe::date_days_since(date, read_u32(s), read_u32(s + 4)) <= 0xb4 {
        return;
    }
    if !fill_slot_date_before(c.addr() + contract::CONTRACT_EXPIRES, PLUS_1095_DAYS) {
        return;
    }
    if !rules.iter().any(|&(g, _)| contract_day_same(g, G_TRANSFER_RULE_CHANGE_DATE)) {
        return;
    }
    let disliked = exe::club_dislikes_staff(p, club) != 0;
    let m = club.manager();
    if !m.is_null() && exe::staff_is_disliked_by(p, m) != 0 {
        return;
    }
    if disliked || exe::human_manager_is_human_club(club, 0, 1, 0, 0) != 0 {
        return;
    }
    let age = p.age() as i8;
    if age >= 0x20 {
        return;
    }
    let sheet = p.player();
    let renew = match contract_day_status(c) {
        1 => true,
        2 | 3 => sheet.current_reputation() > 0x1a5e || (age < 0x18 && sheet.potential_ability() > 100),
        5 => sheet.potential_ability() > 100,
        _ => false,
    };
    if renew {
        covered!("mke_2 renewal before the rules change");
        contract_day_offer(this, p, 1.0);
    }
}

/// A type 2 contract ending after today + 182, not on loan: outside the FIFA protected period
/// (`exe::staff_contract_check_fifa_protected_period` 0 with the limit flag set), not retiring, a player (job 11): the
/// AI club (not human, under 32) renews by status (1 and 2: 1.0; 3: current reputation above 6750, or under 24 with
/// potential above 100; 5: potential above 100); with a human manager of the contract's club, the expiry news 7 (Bosman
/// by the age at today + 182). Always the next person afterwards.
pub(crate) unsafe fn contract_day_fifa_period(this: usize, p: Staff, club: Club, c: Contract) {
    let mut at_limit: u32 = 0;
    if exe::staff_contract_check_fifa_protected_period(c, 0usize, &mut at_limit as *mut u32 as usize, 0usize) != 0 || at_limit == 0 {
        return;
    }
    if contract_day_retiring(p) || p.job_for_club() != 0xb {
        return;
    }
    if exe::human_manager_is_human_club(club, 0, 1, 0, 0) == 0 {
        let age = p.age() as i8;
        if age < 0x20 {
            let sheet = p.player();
            let renew = match contract_day_status(c) {
                1 | 2 => true,
                3 => sheet.current_reputation() > 0x1a5e || (age < 0x18 && sheet.potential_ability() > 100),
                5 => sheet.potential_ability() > 100,
                _ => false,
            };
            if renew {
                covered!("mke_2 renewal at the FIFA limit");
                contract_day_offer(this, p, 1.0);
            }
        }
    }
    if contract_day_news_human(contract_day_club(c)) {
        let bosman = contract_day_bosman_at(p, G_CONTRACT_DATE_PLUS_182_DAYS);
        contract_day_expiry_news(this, c, 7, bosman, 1);
    }
}

/// A type 1 contract (expired) with no loan: 31 days after the end, a person who wants to leave
/// (`exe::staff_contract_wants_to_leave`) or leaves on a Bosman, with no offers, exchanges or queue: the end news 1 to a
/// human manager of the contract's club; jobs 12 (always), 13 and 15 (at an AI club) leave the club's squad (the 50
/// places of `club::SQUAD`) and become 5, 6 and 8; the others go to the free transfer queue.
pub(crate) unsafe fn contract_day_expired(this: usize, date: usize, p: Staff, c: Contract) -> ContractDayFlow {
    let mut t = [0u8; 8];
    let after = exe::date_add_days(c.addr() + contract::CONTRACT_EXPIRES, t.as_mut_ptr() as usize, 0x1f);
    if !fill_slot_date_before(after, date) {
        return ContractDayFlow::End;
    }
    if exe::staff_contract_wants_to_leave(c) == 0 && c.leaving_on_bosman() == 0 {
        return ContractDayFlow::End;
    }
    if !contract_day_no_offers(p) {
        return ContractDayFlow::End;
    }
    if contract_day_news_human(contract_day_club(c)) {
        contract_day_end_news(this, p, 1, 0);
    }
    let leave_squad = |p: Staff, job: u8| {
        let cj = p.club_job();
        if !cj.is_null() {
            for k in 0..50usize {
                let a = cj.addr() + club::SQUAD + k * 4;
                if read_usize(a) == p.addr() {
                    write_usize(a, 0);
                }
            }
        }
        p.set_job_for_club(job);
    };
    let job = p.job_for_club();
    if job == 0xc {
        leave_squad(p, 5);
        return ContractDayFlow::Next;
    }
    if job == 0xd && exe::human_manager_is_human_club(contract_day_club(c), 0, 1, 0, 0) == 0 {
        leave_squad(p, 6);
        return ContractDayFlow::Next;
    }
    if p.job_for_club() == 0xf && exe::human_manager_is_human_club(contract_day_club(c), 0, 1, 0, 0) == 0 {
        leave_squad(p, 8);
        return ContractDayFlow::Next;
    }
    covered!("mke_2 expired to the queue");
    contract_day_queue(p);
    ContractDayFlow::Next
}

/// The Bosman rule and the clubs' shortlists for a contract of another type. A player (sheet, job 11, not retiring, no
/// future transfer) already leaving on a Bosman goes on the shortlists on the odd bands (`exe::staff_contract_get_expiry_band`
/// 1, 3, .., 13). Otherwise, for a type 2 contract started over 93 days ago with no future transfer: inside the bands
/// window (band ≠ 0 and ≠ 14), not retiring, a player of the main contract's club (not a loan, with a nation): current
/// reputation above 3750, world above 1750, loyalty below 15, 19 to 30 years, the nation allows free transfers
/// (`exe::nation_allows_free_transfers`), not (at a club above 4750 and under 23), and wanting to leave or
/// `TRANSFER_STATUS` bit 8: he leaves on a Bosman (+0x49 = 1, bit 8 cleared), goes on the shortlists and the Bosman news
/// (0x4d6d70). When those fail, the odd bands put him on the shortlists, band 14 with random(20) = 0. Then the AI
/// renewals (`contract_day_renewals`).
pub(crate) unsafe fn contract_day_bosman(this: usize, date: usize, p: Staff, club: Club, c: Contract) -> ContractDayFlow {
    let tm = read_usize(G_TRANSFER_MANAGER);
    if !p.player().is_null() && p.job_for_club() == 0xb && !contract_day_retiring(p) && exe::transfer_manager_get_future_transfer(tm, p, 0) == 0 {
        if c.leaving_on_bosman() != 0 {
            let band = exe::staff_contract_get_expiry_band(c) as i8;
            if (1..=13).contains(&band) && band % 2 == 1 {
                contract_day_shortlist(p);
            }
            return ContractDayFlow::End;
        }
    } else if c.leaving_on_bosman() != 0 {
        return ContractDayFlow::End;
    }
    if exe::transfer_manager_get_future_transfer(tm, p, 0) != 0 || c.contract_type() & 0x3f != 2 {
        return ContractDayFlow::End;
    }
    let mut t = [0u8; 8];
    let ago = exe::date_sub_days(date, t.as_mut_ptr() as usize, 0x5d);
    if !fill_slot_date_before(c.addr() + contract::DATE_STARTED, ago) {
        return ContractDayFlow::End;
    }
    if exe::staff_contract_get_expiry_band(c) != 0xe && exe::staff_contract_get_expiry_band(c) != 0 && !contract_day_retiring(p) && !p.player().is_null() && p.job_for_club() == 0xb {
        let main = Contract(main_contract_lookup(p));
        if main.is_null() || main.contract_type() & 0x3f == 5 {
            return ContractDayFlow::Next;
        }
        let mc = contract_day_club(main);
        if mc.is_null() {
            return ContractDayFlow::Next;
        }
        let nation = mc.nation().addr();
        if nation == 0 {
            return ContractDayFlow::Next;
        }
        let sheet = p.player();
        let age = p.age() as i8;
        let cj = p.club_job();
        if sheet.current_reputation() > 0xea6
            && sheet.world_reputation() > 0x6d6
            && p.loyalty() < 15 // mke2: the Bosman needs loyalty below 15
            && age < 0x1f
            && age > 0x12
            && exe::nation_allows_free_transfers(nation) != 0
            && !(!cj.is_null() && cj.reputation() > 0x128e && age < 0x17)
            && (exe::staff_contract_wants_to_leave(c) != 0 || c.transfer_status() & 8 != 0)
        {
            c.set_leaving_on_bosman(1);
            c.set_transfer_status(c.transfer_status() & 0xf7);
            contract_day_shortlist(p);
            covered!("mke_2 leaves on a Bosman");
            let f: unsafe extern "thiscall" fn(usize, usize, usize) = core::mem::transmute(FN_CONTRACT_MANAGER_POST_BOSMAN_DEPARTURE_NEWS); // post_bosman_departure_news
            f(this, c.addr(), 0);
            return ContractDayFlow::Next;
        }
        let band = exe::staff_contract_get_expiry_band(c) as i8;
        if (1..=13).contains(&band) && band % 2 == 1 {
            contract_day_shortlist(p);
        } else if band == 14 && exe::utils_random(20) == 0 {
            contract_day_shortlist(p);
        }
    }
    contract_day_renewals(this, date, p, club, c);
    ContractDayFlow::End
}

/// The contract end on the day (today = `CONTRACT_EXPIRES`): a loan contract (type 5) gets the end news 5, the stats
/// archived (`exe::playerstats_archive_player_stats`), the main contract erased (its person −1, the index −1) and its
/// club's wage bill updated (`exe::finance_update_wage_bill`), the person out of the selections
/// (`exe::tactics_remove_player_from_selection` twice) and of the club (`exe::database_remove_staff_from_club`). Another
/// type becomes type 1; leaving on a Bosman, with no loan contract and no offers: the end news 2 and released at once
/// (`exe::transfer_manager_free_transfer_staff`).
pub(crate) unsafe fn contract_day_end(this: usize, date: usize, p: Staff, c: Contract) {
    if !contract_day_same(date, c.addr() + contract::CONTRACT_EXPIRES) {
        return;
    }
    if c.contract_type() & 0x3f == 5 {
        contract_day_end_news(this, p, 5, 0);
        exe::playerstats_archive_player_stats(read_usize(G_PLAYER_STATS), p, -1, 0, 0, -1, 0);
        let rec = contract_manager_staff_state_record(read_usize(p.addr()));
        let k = read_i32(rec);
        if k != -1 {
            let main = Contract(read_usize(this).wrapping_add((k as usize).wrapping_mul(0x50)));
            let cl = club_at((main.club() as i32) as isize);
            write_i32(main.addr(), -1);
            write_i32(rec, -1);
            let fin = exe::financetable_get_club_finance(read_usize(G_FINANCE_TABLE), cl);
            if fin != 0 {
                exe::finance_update_wage_bill(fin);
            }
        }
        covered!("mke_2 loan contract ended");
        exe::tactics_remove_player_from_selection(read_usize(G_TACTICS), p.club_job(), p, 0, 1);
        exe::tactics_remove_player_from_selection(read_usize(G_TACTICS), p.club_job(), p, 1, 1);
        exe::database_remove_staff_from_club(p.club_job(), p, 0usize, 1, 0);
        return;
    }
    c.set_contract_type((c.contract_type() & 0xc1) | 1);
    if c.leaving_on_bosman() == 0 {
        return;
    }
    if !contract_day_contract(this, p, 4).is_null() {
        return;
    }
    if exe::transfer_manager_get_offers_for_player(read_usize(G_TRANSFER_MANAGER), p, 0usize, 0) != 0 {
        return;
    }
    contract_day_end_news(this, p, 2, 1);
    covered!("mke_2 released on a Bosman");
    exe::transfer_manager_free_transfer_staff(read_usize(G_TRANSFER_MANAGER), p, p.club_job(), 0, -1, 0);
}

/// One person of the people pass (slice 2).
pub(crate) unsafe fn contract_day_person(this: usize, date: usize, p: Staff) {
    if read_u32(G_GAME_DATA_LOADED_FLAG) == 0 {
        // before the full load, a contract ending today only becomes type 1
        let c = contract_day_contract(this, p, 0);
        if !c.is_null() && contract_day_same(date, c.addr() + contract::CONTRACT_EXPIRES) {
            c.set_contract_type((c.contract_type() & 0xc1) | 1);
        }
        return;
    }
    let looked = Contract(main_contract_lookup(p));
    let club = if looked.is_null() { Club(0) } else { contract_day_club(looked) };
    contract_day_value(this, date, p, club, contract_day_contract(this, p, 0));
    let loan = contract_day_loan_end(this, date, p);
    let c = contract_day_contract(this, p, 0);
    if c.is_null() {
        return;
    }
    if !p.player().is_null() {
        contract_day_rule_change(this, date, p, club, c);
    }
    if fill_slot_date_before(G_CONTRACT_DATE_PLUS_182_DAYS, c.addr() + contract::CONTRACT_EXPIRES) && c.contract_type() & 0x3f == 2 && loan.is_null() {
        contract_day_fifa_period(this, p, club, c);
        return;
    }
    let flow = if c.contract_type() & 0x3f == 1 {
        if !contract_day_contract(this, p, 4).is_null() {
            ContractDayFlow::End
        } else {
            contract_day_expired(this, date, p, c)
        }
    } else {
        contract_day_bosman(this, date, p, club, c)
    };
    if flow == ContractDayFlow::End {
        contract_day_end(this, date, p, c);
    }
}

/// On days 36 and 200 of the year the decision dates already processed (`DECISION_NEXT_INDEX`) leave the array (the
/// pending ones move down, the dates with `exe::date_operator_3d`); then, when decisions were added (`DECISIONS_ADDED`),
/// the pending part is sorted again (qsort with 0x4dc910) and the counter is reset.
pub(crate) unsafe fn contract_day_decisions(this: usize, date: usize) {
    let day = read_i16(date);
    if day == 0x24 || day == 0xc8 {
        let n = read_i32(this + contract_manager_fields::DECISION_COUNT);
        let k = read_i32(this + contract_manager_fields::DECISION_NEXT_INDEX);
        if n > 0 && k < n {
            let base = read_usize(this + contract_manager_fields::DECISION_DATES);
            let mut dst = base;
            let mut src = base.wrapping_add((k as usize).wrapping_mul(14));
            let mut i = k;
            while i < read_i32(this + contract_manager_fields::DECISION_COUNT) {
                write_u32(dst, read_u32(src));
                let mut t = [0u8; 8];
                exe::date_operator_3d(dst + 4, t.as_mut_ptr() as usize, src + 4);
                write_u8(dst + decision_date::SLICE, read_u8(src + decision_date::SLICE));
                write_u8(dst + decision_date::KIND, read_u8(src + decision_date::KIND));
                dst += 14;
                src += 14;
                i += 1;
            }
            let k = read_i32(this + contract_manager_fields::DECISION_NEXT_INDEX);
            let n = read_i32(this + contract_manager_fields::DECISION_COUNT);
            write_i32(this + contract_manager_fields::DECISION_NEXT_INDEX, 0);
            write_i32(this + contract_manager_fields::DECISION_COUNT, n - k);
        }
    }
}

/// `price` + `add` against `price` × `factor`, the lesser truncated (_ftol), as the original's ladders of the big
/// nations do (0x4d2a23 and the 37 steps like it: fild of the integer sum, fild of the price × the factor, fcom).
pub(crate) fn asking_step(price: i32, add: i32, factor: f64) -> i32 {
    let a = price.wrapping_add(add) as f64;
    let b = price as f64 * factor;
    ftol(if a < b { a } else { b })
}

/// The lesser of `price` + `add` and `price` × `times`, in integers (0x4d2d3e: lea, add edi, edi; cmp; jge).
pub(crate) fn asking_step_int(price: i32, add: i32, teams: i32) -> i32 {
    let a = price.wrapping_add(add);
    let b = price.wrapping_mul(teams);
    if a >= b { b } else { a }
}

/// One less contract offer for the person (byte +8 of the 79-byte staff state record).
pub(crate) unsafe fn resolve_offers_count_down(person: Staff) {
    let c = contract_offer_counter(person.addr());
    write_u8(c, read_u8(c).wrapping_sub(1));
}

/// The first part of `resolve_contract_offers`: walks the person's offers and scores each one, keeping the best. With
/// `lists` (the real run) each evaluated offer goes into the first list (its pointer) and its score into the second,
/// the stale offers leave the contract manager's list and the transfer offer's entry gets the squad status; without
/// (`None`, the comparer's plan) nothing is changed: the removals are only counted and the entries' bytes are put
/// back. `desired` is the local STAFF_CONTRACT the desired contract is written into (reused from offer to offer, as in
/// the original).
pub(crate) unsafe fn choose_contract_offer(this: usize, person: Staff, desired: usize, lists: Option<(Llist, Llist)>) -> ContractOfferChoice {
    use resolve_offers_fns::*;
    // k = (professionalism − ambition − 9 + loyalty) × 1/300 (fild of the int, fmul 0x968e60)
    let numerator = person.professionalism() as i32 - person.ambition() as i32 + person.loyalty() as i32 - 9;
    let k = numerator as f64 * read_f64(rdata::F64_0_003333333333);
    let mut c = ContractOfferChoice { best: 0, best_score: 2.75, rejected_own: 0, accepted: false, removed: 0 };
    let mut own: i32 = numerator; // [esp+0x28]: the original's slot holds the numerator until the first renewal test
    let mut will = 0.0f64; // [esp+0x2c]
    let mut put_back: Vec<(usize, u8)> = Vec::new();
    let list = Llist(read_usize(this + contract_manager_fields::CONTRACT_OFFERS));
    if !list.is_null() {
        list.set_cursor(list.head());
        loop {
            let o = Contract(exe::llist_get_next(list));
            if o.is_null() {
                break;
            }
            let offer = ContractOffer(o.addr());
            if read_usize(o.addr()) != read_usize(person.addr()) || offer.decision_valid() == 0 {
                continue;
            }
            let club = club_at(offer.club_id() as isize);
            if offer.transfer_offer_slot() as i32 == -1 {
                // a plain offer from a club that is not the one of his contract (loans aside) is stale
                let current = current_contract_club(person);
                if current != club && offer.contract_type() & 0x3f != 5 {
                    covered!("mkd_4 stale offer");
                    c.removed += 1;
                    if lists.is_some() {
                        exe::llist_remove(list, o);
                        resolve_offers_count_down(person);
                    }
                    continue;
                }
            }
            match offer.state() {
                0 => {}
                2 => {
                    c.accepted = true;
                    continue;
                }
                _ => continue,
            }
            let sl = TransferManagerFields(read_usize(G_TRANSFER_MANAGER)).shortlist_manager();
            let kind = offer.contract_type() & 0x3f;
            let mut score: f64;
            let base: f64; // [esp+0x4c]: the desired contract's value against itself (0 for loans and trials)
            if kind == 5 || kind == 6 {
                // a loan (status 8) or a trial (the squad status the club would give): the will alone
                let status = if kind == 5 { 8 } else { exe::shortlist_manager_get_squad_status_for_club(sl, person, club, 0usize) as u32 };
                let sl = TransferManagerFields(read_usize(G_TRANSFER_MANAGER)).shortlist_manager();
                let w = exe::shortlist_manager_staff_interest_in_joining_club(sl, person, club, 0, 1, status, 0);
                if w <= c.best_score || w < read_f64(rdata::F64_3_15) {
                    score = 0.0;
                } else {
                    covered!("mkd_4 loan or trial");
                    score = w;
                    c.best_score = w;
                    c.best = o.addr();
                }
                base = 0.0;
            } else {
                let status = o.squad_status() >> 4;
                if offer.transfer_offer_slot() as i32 != -1 {
                    let slot = exe::transfer_manager_get_offer_slot(read_usize(G_TRANSFER_MANAGER), offer.transfer_offer_slot() as i32);
                    let e = find_offer_player_entry(read_usize(slot), person.addr());
                    if e != 0 {
                        if lists.is_none() {
                            put_back.push((e + 5, read_u8(e + 5)));
                        }
                        write_u8(e + 5, status);
                    }
                }
                let job = offer.mark();
                exe::staff_contract_set_to_desired_contract(desired, person, club, -1, status as u32, job as u32, 0, 0);
                base = exe::staff_contract_calc_contract_value(desired, person, desired) as f64;
                if base <= read_f64(rdata::F64_0) {
                    score = 0.0;
                } else {
                    // the ratio: the offer against the desired contract, less k
                    let v = exe::staff_contract_calc_contract_value(o, person, desired);
                    score = v as f64 / base - k; // mkd4: the ratio less k
                    let sl = TransferManagerFields(read_usize(G_TRANSFER_MANAGER)).shortlist_manager();
                    if person.non_player().is_null() || job == 0xb {
                        will = exe::shortlist_manager_staff_interest_in_joining_club(sl, person, club, 0, 0, status as u32, 0);
                    } else {
                        will = exe::staff_interest_in_job_at_club(sl, person, club, 0, job as u32, 0);
                        if exe::database_is_player_job(job as i8) != 0 {
                            let sl = TransferManagerFields(read_usize(G_TRANSFER_MANAGER)).shortlist_manager();
                            let w = exe::shortlist_manager_staff_interest_in_joining_club(sl, person, club, 0, 0, status as u32, 0);
                            will = (w + will) * read_f64(rdata::F64_0_5);
                        }
                    }
                    // a renewal (an offer from the club of his contract): a ratio of 0.99 lifts the will to 3.15
                    own = 0;
                    if !current_contract_club(person).is_null() {
                        let current = current_contract_club(person);
                        if read_usize(current.addr()) == offer.club_id() {
                            own = 1;
                            if score >= read_f64(F64_0_99) && will <= read_f64(rdata::F64_3_15) {
                                covered!("mkd_4 renewal floor");
                                will = 3.15; // mkd4: the renewal floor
                            }
                        }
                    }
                    if score < read_f64(rdata::F64_0_6) {
                        score = 0.0; // mkd4: the ratio cut
                    }
                }
            }
            // refusals: a staff job without a non-player sheet and no spare record; a work permit with under 90 days
            let job = offer.mark();
            if (exe::database_is_not_plain_player_job(job as i8) != 0 && person.non_player().is_null() && has_spare_non_player_record() == 0)
                || (score > read_f64(rdata::F64_0_5)
                    && exe::transfer_manager_player_needs_work_permit(read_usize(G_TRANSFER_MANAGER), person, club, 0) != 0
                    && exe::date_days_since(o.addr() + contract::CONTRACT_EXPIRES, read_u32(G_CURRENT_DATE), read_u32(G_CURRENT_DATE + 4)) < 0x5a)
            {
                covered!("mkd_4 refused");
                score = 0.0;
            }
            if let Some((l1, l2)) = lists {
                let at = o.addr();
                exe::llist_add_tail(l1, &at as *const usize as usize, 4);
                exe::llist_add_tail(l2, &score as *const f64 as usize, 8);
            }
            if base == read_f64(rdata::F64_0) {
                continue;
            }
            // the score: ratio ≥ 0.9, or > 0.7 with a will above 3.5, lifts the will to 3.15; > 0.8 with a will above
            // 3.15 keeps it; otherwise the offer is turned down
            let lift = if score >= read_f64(rdata::F64_0_9) {
                true
            } else if score > read_f64(rdata::F64_0_8) && will > read_f64(rdata::F64_3_15) {
                false
            } else if score > read_f64(rdata::F64_0_7) && will > read_f64(rdata::F64_3_5) {
                true
            } else {
                if own != 0 {
                    c.rejected_own = o.addr();
                }
                continue;
            };
            if lift && will <= read_f64(rdata::F64_3_15) {
                will = read_f64(rdata::F64_3_15);
            }
            let s = will * score;
            if s > c.best_score {
                covered!("mkd_4 best offer");
                c.best_score = s;
                c.best = o.addr();
            } else if own != 0 {
                c.rejected_own = o.addr();
            }
        }
    }
    for &(a, v) in put_back.iter().rev() {
        write_u8(a, v);
    }
    // an agreed offer, or a manager candidate for a vacancy: nothing is chosen
    if c.accepted || (!person.non_player().is_null() && exe::manager_manager_is_vacancy_candidate(read_usize(G_MANAGER_MANAGER), person) != 0) {
        c.best = 0;
    }
    c
}

/// The contract record of `person` in the manager's 0x50-byte array through the index at `field` of his 79-byte
/// state record (+0 the contract, +4 the loan); 0 for an id out of range or a negative index (the original's inline
/// lookup over `[this]`, which does not store the cached contract).
pub(crate) unsafe fn contract_day_contract(this: usize, person: Staff, field: usize) -> Contract {
    let id = read_i32(person.addr());
    if id >= read_i32(G_STAFF_COUNT) {
        return Contract(0);
    }
    let k = read_i32(contract_manager_staff_state_record(id as usize) + field);
    if k < 0 {
        return Contract(0);
    }
    Contract(read_usize(this).wrapping_add((k as usize).wrapping_mul(0x50)))
}

/// The club of a contract (`club_at` of its `contract::CLUB`, no check, as the original's inline arithmetic).
pub(crate) unsafe fn contract_day_club(c: Contract) -> Club {
    club_at((c.club() as i32) as isize)
}

/// The squad status of a contract: the high nibble of `contract::SQUAD_STATUS`.
pub(crate) unsafe fn contract_day_status(c: Contract) -> u8 {
    c.squad_status() >> 4
}

/// The AI renewal offer of the contracts' day: `exe::contract_manager_offer_contract` with no club, no output, slot −1,
/// the factor and mode 2. Returns its result.
pub(crate) unsafe fn contract_day_offer(this: usize, p: Staff, factor: f64) -> u32 {
    crate::timed!("contracts: renewal offer", exe::contract_manager_offer_contract(this, p, 0, 0, -1, factor, 2))
}

/// The person goes on the clubs' shortlists (`exe::shortlist_manager_add_player_to_club_shortlists` with 1).
pub(crate) unsafe fn contract_day_shortlist(p: Staff) {
    let sm = read_usize(read_usize(G_TRANSFER_MANAGER) + transfer_manager_fields::SHORTLIST_MANAGER);
    crate::timed!("contracts: offered to the clubs", exe::shortlist_manager_add_player_to_club_shortlists(sm, p, 1));
}

/// The contract expiry news (`post_contract_expiry_news` 0x4d6790, Rust; thiscall, ret 0x10) through its address.
pub(crate) unsafe fn contract_day_expiry_news(this: usize, c: Contract, period: u32, bosman: u32, warn: u32) {
    exe::contract_manager_post_contract_expiry_news(this, c, period, bosman, warn)
}

/// The contract end news (`post_contract_end_news` 0x4da590, Rust; thiscall, ret 0xc) through its address.
pub(crate) unsafe fn contract_day_end_news(this: usize, p: Staff, kind: u32, wide: u32) {
    exe::contract_manager_post_contract_end_news(this, p, kind, wide)
}

/// The free transfer queue (`queue_free_transfer` 0x8c16b0, Rust; thiscall, ret 0xc) with reason 1 and no
/// compensation (−1), through its address.
pub(crate) unsafe fn contract_day_queue(p: Staff) {
    exe::transfer_manager_queue_free_transfer(read_usize(G_TRANSFER_MANAGER), p, 1, u32::MAX);
}

/// Whether the expiry news speaks of a Bosman: the person is 24 or more at `date` (`exe::database_get_staff_age`) and
/// his club uses the Bosman ruling (`exe::transfer_manager_player_club_uses_bosman`).
pub(crate) unsafe fn contract_day_bosman_at(p: Staff, date: usize) -> u32 {
    (exe::database_get_staff_age(p, date as *const u16) >= 0x18 && exe::transfer_manager_player_club_uses_bosman(read_usize(G_TRANSFER_MANAGER), p) != 0) as u32
}

/// The person is retiring (`exe::player_regen_get_retirement_status` ≠ 0).
pub(crate) unsafe fn contract_day_retiring(p: Staff) -> bool {
    exe::player_regen_get_retirement_status(read_usize(G_PLAYER_REGEN), p) != 0
}

/// The club has a human manager for the news (`exe::news_club_has_human_manager`).
pub(crate) unsafe fn contract_day_news_human(club: Club) -> bool {
    exe::news_club_has_human_manager(read_usize(G_NEWS), club) != 0
}

/// No offer, exchange offer or free transfer queue entry for the person (`exe::transfer_manager_get_offers_for_player`,
/// `exe::transfer_manager_get_exchange_offers_for_player`, `exe::transfer_manager_is_queued_for_free_transfer`, in this
/// order, stopping at the first).
pub(crate) unsafe fn contract_day_no_offers(p: Staff) -> bool {
    let tm = read_usize(G_TRANSFER_MANAGER);
    exe::transfer_manager_get_offers_for_player(tm, p, 0usize, 0) == 0
        && exe::transfer_manager_get_exchange_offers_for_player(tm, p, 0usize) == 0
        && exe::transfer_manager_is_queued_for_free_transfer(tm, p) == 0
}

/// The AI renewal offers of a contract of another type (`contract_day_offer`, the factor by the path), in this order:
/// - 550 days left (`PLUS_550_DAYS`): a player job not retiring at an AI club, status 1-3 on his club's list: 1.0;
/// - 365 days left (or, on the game's first day, an end before that): a player job not retiring; exactly 365 days: the
///   expiry news 6 (Bosman by the age then); an AI club, status 1-3 or 5 on the list: 1.0, and when it is not made the
///   refusal (`contract_day_refusal`);
/// - bands 3 and 5 (152/121 days): a player job not retiring at an AI club: status 1-3 on the list 1.2 (off it 1.0), 4
///   and 5 1.0;
/// - band 1 (182 days), not retiring: a player gets the expiry news 5 (Bosman at today + 182, warned); another job the
///   news 5 to a human manager or else 1.0; then a player job at an AI club: status 1-3 on the list 1.1, off it 1.0, and
///   when it is not made the refusal with bit 0x80; status 4-6 1.0;
/// - band 7 (91 days), not retiring: a player at a club with a human manager gets the expiry news 1 (Bosman at today +
///   91); at an AI club status 1-2 on the list 1.3 (off it 1.0) with the refusal and bit 0x80 when not made, 3-5 1.1 /
///   1.0, 6 1.0; another job the news 1 to a human manager or else 1.0;
/// - bands 9 and 11 (60/30 days): a player job not retiring at an AI club by status (`contract_day_offer_by_status`);
/// - band 13 (7 days), not retiring: a player gets the expiry news 4 at a club with a human manager (Bosman at today +
///   7), otherwise by status; another job the news 4 to a human manager or else 1.0;
/// - the end reached (today not before the end): the contract becomes type 1 and the end news 2; a player who wants to
///   leave (or `TRANSFER_STATUS` bit 8) leaves on a Bosman and goes on the shortlists; otherwise, unless the main
///   contract's club has a human manager or the club is human: status 1-6 with a loan index (+4 of the 79-byte record ≠
///   −1) by status; another status: a transfer-listed player (`exe::staff_is_transfer_listed`) with a club, no offers,
///   exchanges or queue goes to the free transfer queue; another job at an AI club: 1.0.
pub(crate) unsafe fn contract_day_renewals(this: usize, date: usize, p: Staff, club: Club, c: Contract) {
    use contract_day_globals::*;
    let job = p.job_for_club();
    let player_job = |p: Staff| exe::database_is_player_job(p.job_for_club() as i8) != 0;
    let human = |c: Contract| exe::human_manager_is_human_club(contract_day_club(c), 0, 1, 0, 0) != 0;
    let is_player = !p.player().is_null() && job == 0xb;
    // 550 days
    if contract_day_same(PLUS_550_DAYS, c.addr() + contract::CONTRACT_EXPIRES) && player_job(p) && !contract_day_retiring(p) {
        if human(c) {
            return;
        }
        let st = contract_day_status(c);
        if st == 0 || st > 3 || !contract_day_on_list(contract_day_club(c), p) {
            return;
        }
        covered!("mke_2 renewal at 550 days");
        contract_day_offer(this, p, 1.0);
        return;
    }
    // 365 days
    let exp = c.addr() + contract::CONTRACT_EXPIRES;
    let at_365 = contract_day_same(G_CONTRACT_DATE_PLUS_365_DAYS, exp)
        || (contract_day_same(G_GAME_START_DATE, date) && fill_slot_date_before(exp, G_CONTRACT_DATE_PLUS_365_DAYS));
    if at_365 && player_job(p) && !contract_day_retiring(p) {
        if contract_day_same(G_CONTRACT_DATE_PLUS_365_DAYS, exp) {
            let bosman = contract_day_bosman_at(p, G_CONTRACT_DATE_PLUS_365_DAYS);
            contract_day_expiry_news(this, c, 6, bosman, 0);
        }
        if human(c) {
            return;
        }
        let st = contract_day_status(c);
        if st == 0 || !(st <= 3 || st == 5) || !contract_day_on_list(contract_day_club(c), p) {
            return;
        }
        if contract_day_offer(this, p, 1.0) == 0 {
            contract_day_refusal(this, p, club, c, false);
        }
        return;
    }
    // bands 3 and 5
    if (exe::staff_contract_get_expiry_band(c) == 3 || exe::staff_contract_get_expiry_band(c) == 5) && player_job(p) && !contract_day_retiring(p) {
        if human(c) {
            return;
        }
        match contract_day_status(c) {
            1..=3 => {
                let f = if contract_day_on_list(contract_day_club(c), p) { 1.2 } else { 1.0 };
                contract_day_offer(this, p, f);
            }
            4 | 5 => {
                contract_day_offer(this, p, 1.0);
            }
            _ => {}
        }
        return;
    }
    // band 1
    if exe::staff_contract_get_expiry_band(c) == 1 && !contract_day_retiring(p) {
        if is_player {
            let bosman = contract_day_bosman_at(p, G_CONTRACT_DATE_PLUS_182_DAYS);
            contract_day_expiry_news(this, c, 5, bosman, 1);
        } else if contract_day_news_human(contract_day_club(c)) {
            contract_day_expiry_news(this, c, 5, 0, 0);
        } else {
            contract_day_offer(this, p, 1.0);
        }
        if !player_job(p) || human(c) {
            return;
        }
        match contract_day_status(c) {
            1..=3 => {
                let f = if contract_day_on_list(contract_day_club(c), p) { 1.1 } else { 1.0 };
                if contract_day_offer(this, p, f) == 0 {
                    contract_day_refusal(this, p, club, c, true);
                }
            }
            4..=6 => {
                contract_day_offer(this, p, 1.0);
            }
            _ => {}
        }
        return;
    }
    // band 7
    if exe::staff_contract_get_expiry_band(c) == 7 && !contract_day_retiring(p) {
        if is_player {
            if contract_day_news_human(contract_day_club(c)) {
                let bosman = contract_day_bosman_at(p, G_CONTRACT_DATE_PLUS_91_DAYS);
                contract_day_expiry_news(this, c, 1, bosman, 0);
                return;
            }
            if !player_job(p) {
                return;
            }
            match contract_day_status(c) {
                1 | 2 => {
                    let f = if contract_day_on_list(contract_day_club(c), p) { 1.3 } else { 1.0 };
                    if contract_day_offer(this, p, f) == 0 {
                        contract_day_refusal(this, p, club, c, true);
                    }
                }
                3..=5 => {
                    let f = if contract_day_on_list(contract_day_club(c), p) { 1.1 } else { 1.0 };
                    contract_day_offer(this, p, f);
                }
                6 => {
                    contract_day_offer(this, p, 1.0);
                }
                _ => {}
            }
        } else if contract_day_news_human(contract_day_club(c)) {
            contract_day_expiry_news(this, c, 1, 0, 0);
        } else {
            contract_day_offer(this, p, 1.0);
        }
        return;
    }
    // bands 9 and 11
    if (exe::staff_contract_get_expiry_band(c) == 9 || exe::staff_contract_get_expiry_band(c) == 0xb) && player_job(p) && !contract_day_retiring(p) {
        if human(c) {
            return;
        }
        contract_day_offer_by_status(this, p, contract_day_club(c), contract_day_status(c));
        return;
    }
    // band 13
    if exe::staff_contract_get_expiry_band(c) == 0xd && !contract_day_retiring(p) {
        if is_player {
            if contract_day_news_human(contract_day_club(c)) {
                let bosman = contract_day_bosman_at(p, G_CONTRACT_DATE_PLUS_7_DAYS);
                contract_day_expiry_news(this, c, 4, bosman, 0);
                return;
            }
            contract_day_offer_by_status(this, p, contract_day_club(c), contract_day_status(c));
        } else if contract_day_news_human(contract_day_club(c)) {
            contract_day_expiry_news(this, c, 4, 0, 0);
        } else {
            contract_day_offer(this, p, 1.0);
        }
        return;
    }
    // the end reached
    if fill_slot_date_before(date, exp) {
        return;
    }
    c.set_contract_type((c.contract_type() & 0xc1) | 1);
    contract_day_end_news(this, p, 2, 0);
    if !is_player {
        if !human(c) {
            contract_day_offer(this, p, 1.0);
        }
        return;
    }
    if exe::staff_contract_wants_to_leave(c) != 0 || c.transfer_status() & 8 != 0 {
        c.set_leaving_on_bosman(1);
        c.set_transfer_status(c.transfer_status() & 0xf7);
        covered!("mke_2 leaves at the end");
        contract_day_shortlist(p);
        return;
    }
    let main = Contract(main_contract_lookup(p));
    if !main.is_null() && !contract_day_club(main).is_null() {
        let again = Contract(main_contract_lookup(p));
        let cl = if again.is_null() { Club(0) } else { contract_day_club(again) };
        if contract_day_news_human(cl) {
            return;
        }
    }
    if human(c) {
        return;
    }
    let st = contract_day_status(c);
    if (1..=6).contains(&st) {
        if read_i32(contract_manager_staff_state_record(read_usize(p.addr())) + 4) == -1 {
            return;
        }
        covered!("mke_2 renewal at the end");
        contract_day_offer_by_status(this, p, contract_day_club(c), st);
        return;
    }
    if !p.club_job().is_null() && !p.player().is_null() && p.job_for_club() == 0xb && exe::staff_is_transfer_listed(p, 0usize) != 0 && contract_day_no_offers(p) {
        covered!("mke_2 listed to the queue");
        contract_day_queue(p);
    }
}

/// The club's shortlist holds the person (`exe::shortlist_manager_find_club_shortlist_entry` of the transfer manager's
/// shortlist manager, with 0, 0).
pub(crate) unsafe fn contract_day_on_list(club: Club, p: Staff) -> bool {
    let sm = read_usize(read_usize(G_TRANSFER_MANAGER) + transfer_manager_fields::SHORTLIST_MANAGER);
    exe::shortlist_manager_find_club_shortlist_entry(sm, club, p, 0, 0) != 0
}

/// The refusal of a renewal the AI could not offer: a local contract offer (`exe::new_staff_contract`, its date at
/// +0x51 `exe::date_date_54a110`) for the person at `club`, type 2 (`contract::CONTRACT_TYPE` & 0xc2 | 2), the squad
/// status of his contract, +0x50 = 1, +0x59 = −1, +0x61 = his job; with `mark`, bit 0x80 of his 79-byte record's
/// `STATUS_FLAGS`; then the offer response news (0x4d49a0) with 1.
pub(crate) unsafe fn contract_day_refusal(this: usize, p: Staff, club: Club, c: Contract, mark: bool) {
    let mut o = [0u8; 0x80];
    let l = Contract(o.as_mut_ptr() as usize);
    exe::new_staff_contract(l);
    exe::date_date_54a110(l.addr() + contract_offer::OFFER_DATE);
    write_u32(l.addr(), read_u32(p.addr()));
    l.set_club((read_u32(club.addr())) as usize);
    l.set_contract_type((l.contract_type() & 0xc2) | 2);
    l.set_squad_status((l.squad_status() & 0xf) | (contract_day_status(c) << 4));
    write_u8(l.addr() + contract_offer::STATE, 1);
    write_i32(l.addr() + contract_offer::TRANSFER_OFFER_SLOT, -1);
    write_u8(l.addr() + contract_offer::JOB, p.job_for_club());
    if mark {
        let r = contract_manager_staff_state_record(read_usize(p.addr())) + staff_state::STATUS_FLAGS;
        write_u8(r, read_u8(r) | 0x80);
    }
    covered!("mke_2 renewal refused");
    let f: unsafe extern "thiscall" fn(usize, usize, u32) = core::mem::transmute(FN_CONTRACT_MANAGER_POST_OFFER_RESPONSE_NEWS); // post_offer_response_news
    f(this, l.addr(), 1);
}

/// The renewal by squad status of bands 9, 11 and 13 and of the end day: status 1-2 on his club's list 1.4, 3-5 on the
/// list 1.2, otherwise (and status 6) 1.0; status 0 or above 6 no offer.
pub(crate) unsafe fn contract_day_offer_by_status(this: usize, p: Staff, club: Club, st: u8) {
    match st {
        1 | 2 => {
            let f = if contract_day_on_list(club, p) { 1.4 } else { 1.0 }; // mke2: the late renewal of a key player
            contract_day_offer(this, p, f);
        }
        3..=5 => {
            let f = if contract_day_on_list(club, p) { 1.2 } else { 1.0 };
            contract_day_offer(this, p, f);
        }
        6 => {
            contract_day_offer(this, p, 1.0);
        }
        _ => {}
    }
}

/// What the person pass does after a step: go on to the contract end of the day, or go to the next person.
#[derive(PartialEq)]
pub(crate) enum ContractDayFlow {
    End,
    Next,
}

/// The body templates of the contract expiry news by the period (slot 6): (another club, own club, other), period 1 = 3
/// months, 2 = 2 months, 3 = next month, 4 = next week, 5 = 6 months, 6 = 12 months; period 7 has one template.
pub(crate) const CONTRACT_EXPIRY_TEMPLATES: [(usize, usize, usize); 6] = [
    (0x9aac74, 0x9aab88, 0x9aab30),
    (0x9aaa68, 0x9aa980, 0x9aa92c),
    (0x9aa86c, 0x9aa78c, 0x9aa740),
    (0x9aa680, 0x9aa5a0, 0x9aa554),
    (0x9aaf0c, 0x9aae24, 0x9aadd0),
    (0x9ab118, 0x9ab02c, 0x9aafd4),
];

/// What the evaluation of a person's contract offers decided (`choose_contract_offer`).
#[derive(Clone, Copy)]
pub(crate) struct ContractOfferChoice {
    /// the chosen offer (0 none)
    pub(crate) best: usize,
    /// its score (the will × the ratio; the will for a loan or a trial); starts at 2.75
    pub(crate) best_score: f64,
    /// the last offer of his own club that he turned down (0 none)
    pub(crate) rejected_own: usize,
    /// an offer already agreed (state 2) was found: nothing is chosen
    pub(crate) accepted: bool,
    /// how many stale offers were taken out of the list
    pub(crate) removed: u32,
}

/// Posts news item 3000 (0xbb8) that a person accepted or rejected a contract offer, with the offer's terms, and picks
/// the clubs that receive it.
///
/// `post_offer_response_news(offer, refused)` (the contract manager in ecx; SEH frame for the local list and news
/// item). The offer is a `ContractOffer` (the `Contract` terms and the offer fields); the person is `staff_at` of its
/// id, the club `club_at` of `contract_offer::CLUB_ID`, and his contract with the club
/// (`exe::contract_manager_get_contract_for_club`, possibly none). The slots: 0 the person's id, 1-3 his name ids, 4 the
/// club's id, 5 `.state()` (signed), 6-7 the contract end (`contract::CONTRACT_EXPIRES`, signed day and year), 8 the
/// linked transfer offer slot (`.transfer_offer_slot()`), 10 the low 6 bits of `.contract_type()` (signed), 11 1 when
/// the offer's `.mark()` is not a player job (`exe::database_is_player_job`). With a linked transfer offer (slot ≠ −1):
/// its record (`exe::transfer_manager_get_offer_slot`); an empty slot gives the "Error" box (line 0x20c3) and nothing
/// is sent; otherwise slot 9 is its `offer::SERIAL`. Slot 12 the reasons the shortlist interest returns
/// (`exe::shortlist_manager_staff_interest_in_joining_club` with wage 0, the 6-bit contract type and the squad status
/// `.squad_status()` >> 4; the value itself is dropped). Slots 13-16 the club manager's id and name ids (−1 without
/// one). Slot 17 by `offer_response_contract_end_code` (only with `refused`, which it may clear). Slot 18 0x420e9,
/// slot 19 random(3), slot 20 1 when there is a contract with the club and the offer is agreed (state 2), 21 the
/// mark (signed), 22 the wage (`contract::WAGE`), 23 `contract::UNKNOWN`, 24-25 the start date
/// (`contract::DATE_STARTED`), 26 `offer_response_veteran`, 27 bit 7 of the person's `staff_state::STATUS_FLAGS`.
/// Who gets it: when `refused` is still set, or the agreed renewal of a contract with fewer than 180 days left
/// (`exe::staff_contract_days_to_end_date`), the clubs the transfer manager picks for the player's news
/// (`exe::transfer_manager_collect_player_news_recipients`, 0x21a, up to 30; none without a player sheet);
/// otherwise the club, and for an agreed player contract (type 2) also the clubs interested in him
/// (`exe::shortlist_manager_collect_interested_clubs` with 1, 1, 0), each but the club itself.
/// Original: `contract_manager_post_offer_response_news` (0x4d49a0, contract_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn contract_manager_post_offer_response_news(this: usize, offer: usize, refused: u32) {
    let offer = Contract(offer);
    let mut refused = refused;
    let mut list = [0u8; 0xe];
    let l = Llist(list.as_mut_ptr() as usize);
    exe::new_llist(l);
    let terms = Contract(offer.addr());
    let o = ContractOffer(offer.addr());
    let p = staff_at(read_i32(offer.addr()) as isize);
    let club = club_at(o.club_id() as i32 as isize);
    let contract = Contract(exe::contract_manager_get_contract_for_club(this, p, club));
    let mut local = [0u32; 0x38]; // the local news item (0xe0 bytes)
    let n = local.as_mut_ptr() as usize;
    exe::new_newsitem(n, 0xbb8, 0);
    let set = |k: i8, v: u32| {
        exe::newsitem_set_slot(n, k, v);
    };
    set(0, read_u32(p.addr()));
    set(1, read_u32(p.first_name() + names::ID));
    set(2, read_u32(p.second_name() + names::ID));
    set(3, read_u32(p.common_name() + names::ID));
    set(4, o.club_id() as u32);
    set(5, o.state() as i8 as i32 as u32);
    set(6, terms.contract_expires() as i32 as u32);
    set(7, terms.contract_expires_year() as u16 as u32);
    set(8, o.transfer_offer_slot() as u32);
    let kind = ((terms.contract_type() << 2) as i8 >> 2) as i32; // sx07_1: the 6-bit contract type
    set(0xa, kind as u32);
    set(0xb, (exe::database_is_player_job(o.mark() as i8) == 0) as u32);
    if o.transfer_offer_slot() as i32 != -1 {
        let slot = Offer(read_usize(exe::transfer_manager_get_offer_slot(read_usize(G_TRANSFER_MANAGER), o.transfer_offer_slot() as i32)));
        if slot.is_null() {
            show_error_at(0x9a8190, 0x20c3);
            exe::drop_llist(l);
            return;
        }
        set(9, slot.serial() as u32);
    }
    let mut reasons = 0u32;
    let shortlists = read_usize(read_usize(G_TRANSFER_MANAGER) + transfer_manager_fields::SHORTLIST_MANAGER);
    exe::shortlist_manager_staff_interest_in_joining_club(shortlists, p, club, 0, kind as u8 as u32, (terms.squad_status() >> 4) as u32, (&mut reasons) as *mut u32 as u32);
    set(0xc, reasons);
    let manager = club.manager();
    if !manager.is_null() {
        set(0xd, read_u32(manager.addr()));
        set(0xe, read_u32(manager.first_name() + names::ID));
        set(0xf, read_u32(manager.second_name() + names::ID));
        set(0x10, read_u32(manager.common_name() + names::ID));
    } else {
        for k in 0xd..=0x10 {
            set(k, u32::MAX);
        }
    }
    let code = offer_response_contract_end_code(contract, &mut refused); // sx07_1: the contract end code
    set(0x11, code);
    set(0x12, 0x420e9);
    set(0x13, exe::utils_random(3) as u32); // sx07_1: the headline's draw
    let agreed = o.state() == 2;
    set(0x14, (!club.is_null() && !contract.is_null() && agreed) as u32);
    set(0x15, o.mark() as i8 as i32 as u32);
    set(0x16, terms.wage() as u32);
    set(0x17, terms.unknown());
    set(0x18, (offer.date_started() as i16) as i32 as u32);
    set(0x19, terms.date_started_year() as u16 as u32);
    set(0x1a, offer_response_veteran(p, terms));
    set(0x1b, (read_u8(contract_manager_staff_state_record(read_usize(p.addr())) + staff_state::STATUS_FLAGS) >> 7) as u32);
    if refused != 0 || (!club.is_null() && !contract.is_null() && exe::staff_contract_days_to_end_date(contract) < 0xb4 && agreed) {
        covered!("sx07_1 offer response to the transfer recipients");
        let tm = read_usize(G_TRANSFER_MANAGER);
        let mut clubs = [0usize; 0x1e];
        let k = if tm != 0 && !p.player().is_null() {
            exe::transfer_manager_collect_player_news_recipients(tm, p, 0x21a, clubs.as_mut_ptr(), 0x1e) as i8
        } else {
            0
        };
        for &c in clubs.iter().take(k.max(0) as usize) {
            offer_response_send(n, Club(c));
        }
    } else {
        covered!("sx07_1 offer response to the club");
        offer_response_send(n, club_at(o.club_id() as i32 as isize)); // sx07_1: the club gets it
        if agreed && terms.contract_type() & 0x3f == 2 {
            exe::shortlist_manager_collect_interested_clubs(shortlists, p, l, 1, 1, 0);
            l.set_cursor(l.head());
            let mut x = exe::llist_get_next(l);
            while x != 0 {
                let id = read_usize(x + 4);
                if id != o.club_id() {
                    offer_response_send(n, club_at(id as i32 as isize));
                }
                x = exe::llist_get_next(l);
            }
        }
    }
    exe::drop_llist(l);
}

/// Comparer for `contract_manager_post_offer_response_news`, as a dry run: the copy runs first without sending (it
/// keeps each send), then the original from the same random generator state. Compares the generator's state and the
/// news items that reached the human managers' inboxes (the only thing the delivery keeps:
/// `send_to_club_manager` only delivers to a human manager) with the copy's sends to clubs with a human manager. The
/// empty linked transfer offer (the "Error" box) runs the original only.
pub(crate) unsafe extern "thiscall" fn compare_contract_manager_post_offer_response_news(this: usize, offer: usize, refused: u32) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32)>(IDX_CONTRACT_MANAGER_POST_OFFER_RESPONSE_NEWS);
    let slot = ContractOffer(offer).transfer_offer_slot() as i32;
    if slot != -1 && read_usize(exe::transfer_manager_get_offer_slot(read_usize(G_TRANSFER_MANAGER), slot)) == 0 {
        return o(this, offer, refused);
    }
    let inboxes = human_inbox_positions();
    let rng = crate::comparison::MemorySnapshot::read(&crate::rng::STATE_REGIONS);
    OFFER_RESPONSE_NEWS_SENT.lock().unwrap_or_else(|e| e.into_inner()).clear();
    OFFER_RESPONSE_NEWS_DRY_RUN.store(true, Relaxed);
    crate::rng::pause_trace(|| crate::rng::without_counting(|| contract_manager_post_offer_response_news(this, offer, refused)));
    OFFER_RESPONSE_NEWS_DRY_RUN.store(false, Relaxed);
    let rng_rust = crate::comparison::MemorySnapshot::read(&crate::rng::STATE_REGIONS);
    let sent = core::mem::take(&mut *OFFER_RESPONSE_NEWS_SENT.lock().unwrap_or_else(|e| e.into_inner()));
    rng.write_back();
    o(this, offer, refused);
    let rng_original = crate::comparison::MemorySnapshot::read(&crate::rng::STATE_REGIONS);
    let staff_count = read_i32(G_STAFF_COUNT);
    let mut expected: Vec<Vec<u8>> = sent
        .iter()
        .filter(|(c, _)| {
            let m = Club(*c).manager();
            !m.is_null() && read_i32(m.addr()) >= staff_count.wrapping_sub(0x10)
        })
        .map(|(_, b)| {
            let mut b = b.clone();
            b[news_item::IMPORTANT] = 0;
            b
        })
        .collect();
    expected.sort();
    let delivered = offer_response_delivered(&inboxes);
    let same = rng_original == rng_rust && (inboxes.is_empty() || delivered == expected);
    SCOREBOARD.record(same, || {
        format!(
            "contract_manager_post_offer_response_news(offer {:#x}, refused {}) rng same {}; {} sends, human items original {:x?} rust {:x?}",
            offer,
            refused,
            rng_original == rng_rust,
            sent.len(),
            delivered,
            expected
        )
    });
}

/// Writes the headline or the body of news item 0xbb8, that a person accepted or rejected a contract or trial offer.
///
/// `write_offer_response_news_text(news, full, out)` (the contract manager in ecx, not read): reads the item
/// (`offer_text_read`). The headline (`full` = 0) by `offer_text_headline`; another state than 1, 2 or 3 gives the
/// "Error" box and writes nothing. The body: agreed (state 2) `offer_text_accepted_body`, rejected (state 1)
/// `offer_text_rejected_body`, state 3 0x9a841c (willing to negotiate, with the club's short name); another state
/// leaves the shared text buffer as it was. Then the text (`exe::text_set_string`) and the links (`offer_text_links`).
/// Defect of the original: the body of another state shows whatever the shared buffer had.
/// Original: `contract_manager_write_offer_response_news_text` (0x4d4fb0, contract_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn contract_manager_write_offer_response_news_text(_this: usize, news: usize, full: u32, out: usize) {
    covered!("sx07_2 offer response text");
    let mut t = offer_text_read(news);
    if full == 0 {
        if !offer_text_headline(&t) {
            return;
        }
    } else {
        match t.state {
            2 => offer_text_accepted_body(&mut t),
            1 => offer_text_rejected_body(&mut t),
            3 => {
                let (g, short) = t.short();
                news_text_format()(NEWS_TEXT_BUFFER, 0x9a841c, g, g, OfferText::ptr(&t.name), short);
            }
            _ => {}
        }
    }
    exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
    offer_text_links(&t, out);
}

/// Comparer for `contract_manager_write_offer_response_news_text`: the text side by side (`compare_text_writer`).
pub(crate) unsafe extern "thiscall" fn compare_contract_manager_write_offer_response_news_text(this: usize, news: usize, full: u32, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_CONTRACT_MANAGER_WRITE_OFFER_RESPONSE_NEWS_TEXT);
    compare_text_writer(
        out,
        || o(this, news, full, out),
        |t| contract_manager_write_offer_response_news_text(this, news, full, t),
        || format!("contract_manager_write_offer_response_news_text(news {:#x}, full {})", news, full),
    );
}

/// Sends the offer response news item to a club's manager (`exe::news_send_to_club_manager`), or keeps it in the dry
/// run.
pub(crate) unsafe fn offer_response_send(n: usize, club: Club) {
    if OFFER_RESPONSE_NEWS_DRY_RUN.load(Relaxed) {
        let bytes = (0..news_item::ID).map(|k| read_u8(n + k)).collect();
        OFFER_RESPONSE_NEWS_SENT.lock().unwrap_or_else(|e| e.into_inner()).push((club.addr(), bytes));
        return;
    }
    exe::news_send_to_club_manager(read_usize(G_NEWS), n, club);
}

/// Slot 0x11 of the offer response: with `refused` set, 0x3e7 when the current contract with the club ends before
/// `G_CONTRACT_DATE_PLUS_91_DAYS`, 0x3e8 when it ends before `G_CONTRACT_DATE_PLUS_365_DAYS`, otherwise 0 and `refused`
/// is cleared; without it, 0. The contract is read without a null check, as the original does.
pub(crate) unsafe fn offer_response_contract_end_code(contract: Contract, refused: &mut u32) -> u32 {
    if *refused == 0 {
        return 0;
    }
    let end = contract.addr() + contract::CONTRACT_EXPIRES;
    if !contract_manager_date_is_before(G_CONTRACT_DATE_PLUS_91_DAYS, end) {
        return 0x3e7;
    }
    if !contract_manager_date_is_before(G_CONTRACT_DATE_PLUS_365_DAYS, end) {
        return 0x3e8;
    }
    *refused = 0;
    0
}

/// Slot 0x1a of the offer response: an agreed player contract (type 2) of a player near the end of his career, by the
/// age he will have when the offer's contract ends (`exe::database_get_staff_age` on the offer's end date): a top
/// goalkeeper (`.goalkeeper()` = 20) over 37, or a defender, midfielder or attacker rated 15 or more over 36, 35 or 34.
pub(crate) unsafe fn offer_response_veteran(p: Staff, offer: Contract) -> u32 {
    let sheet = p.player();
    if sheet.is_null() || offer.contract_type() & 0x3f != 2 {
        return 0;
    }
    let end = (offer.addr() + contract::CONTRACT_EXPIRES) as *const u16;
    let age = || exe::database_get_staff_age(p, end);
    let veteran = (sheet.goalkeeper() == 0x14 && age() > 0x25)
        || (sheet.defender() >= 0xf && age() > 0x24)
        || (sheet.midfielder() >= 0xf && age() > 0x23)
        || (sheet.attacker() >= 0xf && age() > 0x22);
    veteran as u32
}

/// The news items that reached the human managers' inboxes since `before` (`human_inbox_positions`): the first
/// `news_item::ID` bytes of each, without `news_item::IMPORTANT`, which the delivery sets.
pub(crate) unsafe fn offer_response_delivered(before: &[(usize, i32, i32)]) -> Vec<Vec<u8>> {
    let news = read_usize(G_NEWS);
    let mut out = Vec::new();
    for &(e, start, next) in before {
        let (start_now, next_now) = (read_i32(e), read_i32(e + 4));
        if start_now == -1 || (start_now == start && next_now == next) {
            continue;
        }
        let mut k = if start_now == start { next } else { start_now };
        while k != next_now {
            let r = read_usize(news).wrapping_add((k as usize).wrapping_mul(NEWS_NEWS_RECORD_SIZE));
            let mut bytes: Vec<u8> = (0..news_item::ID).map(|j| read_u8(r + j)).collect();
            bytes[news_item::IMPORTANT] = 0;
            out.push(bytes);
            k += 1;
            if k == start_now + 0x64 {
                k = start_now;
            }
        }
    }
    out.sort();
    out
}

/// The 16 human inboxes (entry address, ring start, next slot), or none without the news object.
pub(crate) unsafe fn human_inbox_positions() -> Vec<(usize, i32, i32)> {
    let news = read_usize(G_NEWS);
    if news == 0 || read_usize(news + news_fields::HUMAN_INBOXES) == 0 {
        return Vec::new();
    }
    (0..0x10).map(|i| read_usize(news + news_fields::HUMAN_INBOXES) + i * 12).map(|e| (e, read_i32(e), read_i32(e + 4))).collect()
}

/// Reads the slots of news item 0xbb8 and prepares the names, the contract end date, the contract value and its years.
///
/// The slots: 0 the person, 1-3 his name ids, 4 the club, 5 the offer state, 6-7 the contract end, 10 the contract type
/// (5 a trial), 12 the reasons, 13 the club manager and 14-16 his name ids, 17 the contract end code, 18 0x420e9 for
/// the plain offer, 19 the draw, 20 the renewal, 21 the job, 22 the wage, 23 the signing value, 24-25 the contract
/// start, 26 the veteran, 27 the contract rebel. The days from the start to the end (365 per year, the days of the year
/// apart) give the value (whole weeks × the wage + slot 23; from 3,000,000 down to the million, above 1,000,000 down to
/// the half million, as money with `exe::cash_format_money`) and the years (days ÷ 365, rounded). "At home": the club
/// is the human manager's on screen. The names: the person's in modes 1 and 5, the manager's in mode 1 when there is one
/// (slot 13 not negative), the end date as a long date.
pub(crate) unsafe fn offer_text_read(news: usize) -> OfferText {
    let slot = |k: u32| exe::newsitem_get_slot(news, k);
    let person = slot(0);
    let names = [slot(1), slot(2), slot(3)];
    let club = club_at(slot(4) as i32 as isize);
    let state = slot(5) as u8;
    let age = read_i8(staff_at(person as i32 as isize).addr() + staff::AGE);
    let mut end = [0u16; 4];
    let (end_year, end_day) = (slot(7), slot(6));
    exe::new_date(end.as_mut_ptr() as usize, end_day, end_year);
    let trial = slot(0xa) as u8 == 5;
    let reasons = slot(0xc);
    let manager = slot(0xd) as i32;
    let manager_names = [slot(0xe), slot(0xf), slot(0x10)];
    let end_code = slot(0x11);
    let custom = slot(0x12) != 0x420e9;
    let draw = slot(0x13) as i32;
    let renewal = slot(0x14) != 0;
    let job = slot(0x15);
    let wage = slot(0x16) as i32;
    let signing = slot(0x17) as i32;
    let mut start = [0u16; 4];
    let (start_year, start_day) = (slot(0x19), slot(0x18));
    exe::new_date(start.as_mut_ptr() as usize, start_day, start_year);
    let days = ((end[1] as i32).wrapping_sub(start[1] as i32)).wrapping_mul(365).wrapping_sub(start[0] as i16 as i32).wrapping_add(end[0] as i16 as i32);
    let mut value = (days / 7).wrapping_mul(wage).wrapping_add(signing); // sx07_2: the contract value
    if value >= 3_000_000 {
        value = value / 1_000_000 * 1_000_000;
    } else if value > 1_000_000 {
        value = value / 500_000 * 500_000;
    }
    let mut t = OfferText {
        person,
        names,
        club,
        state,
        trial,
        reasons,
        manager,
        manager_names,
        end_code,
        custom,
        draw,
        renewal,
        job,
        wage,
        veteran: false,
        rebel: false,
        age,
        home: false,
        years: 0,
        value,
        name: [0; 0x190],
        surname: [0; 0x190],
        manager_name: [0; 0x190],
        end_date: [0; 0x12c],
        money: [0; 0x64],
        reason: [[0; 0xfa]; 5],
        joined: [0; 0x400],
        count: 0,
    };
    let amount = exe::cash_get_display_amount((&value) as *const i32 as *const u32, 6);
    exe::cash_format_money(t.money.as_mut_ptr() as usize, 0x64, amount, 6);
    t.years = ftol(days as f64 * read_f64(rdata::F64_0_002739726027) + read_f64(rdata::F64_0_5));
    t.veteran = slot(0x1a) != 0;
    t.rebel = slot(0x1b) != 0;
    let hm = Staff(read_usize(G_SCREEN_RECORDS_MANAGER + 0x300 * read_i16(G_SCREEN_MANAGER_CURRENT_SLOT) as isize as usize));
    t.home = !hm.is_null() && hm.club_job().addr() != 0 && read_u32(hm.club_job().addr()) == slot(4); // sx07_2: at home
    let [n1, n2, n3] = t.names;
    exe::database_format_name_from_ids(n1, n2, n3, t.name.as_mut_ptr(), 0x190, 1, person);
    exe::database_format_name_from_ids(n1, n2, n3, t.surname.as_mut_ptr(), 0x190, 5, person);
    if manager > -1 {
        let [m1, m2, m3] = t.manager_names;
        exe::database_format_name_from_ids(m1, m2, m3, t.manager_name.as_mut_ptr(), 0x190, 1, manager as u32);
    }
    exe::date_get_long_date_string(end.as_mut_ptr() as usize, t.end_date.as_mut_ptr() as usize, 0x12c, 0xff);
    t
}

/// The headline. Agreed (state 2): a trial 0x9aa414; a custom offer 0x9aa2a0; the renewal of a job 11 contract by the
/// draw (0 0x9aa320, 1 0x9aa368 with the years, otherwise 0x9aa3cc); away 0x9aa2d8 with the club; at home 0x9aa2a0.
/// Rejected (state 1 or 3): a trial 0x9aa26c; a custom offer 0x9aa234; the renewal of a job 11 contract: a contract
/// rebel 0x9aa1ec, otherwise by the draw (0 0x9aa104, 1 0x9aa154 with the years, otherwise 0x9aa1bc); away 0x9aa0bc with
/// the club; at home 0x9aa234. Another state: the "Error" box (line 0x223b) and nothing written (false).
pub(crate) unsafe fn offer_text_headline(t: &OfferText) -> bool {
    let fmt = news_text_format();
    let s = OfferText::ptr(&t.surname);
    let (g, short) = t.short();
    match t.state {
        2 => {
            if t.trial {
                fmt(NEWS_TEXT_BUFFER, 0x9aa414, s);
            } else if t.custom {
                fmt(NEWS_TEXT_BUFFER, 0x9aa2a0, s);
            } else if t.job == 0xb && t.renewal {
                match t.draw {
                    0 => fmt(NEWS_TEXT_BUFFER, 0x9aa320, g, g, s, short),
                    1 => fmt(NEWS_TEXT_BUFFER, 0x9aa368, g, g, s, t.years, short),
                    _ => fmt(NEWS_TEXT_BUFFER, 0x9aa3cc, g, g, short, s),
                };
            } else if !t.home {
                fmt(NEWS_TEXT_BUFFER, 0x9aa2d8, g, g, s, short); // sx07_2: accepts the club's offer
            } else {
                fmt(NEWS_TEXT_BUFFER, 0x9aa2a0, s);
            }
        }
        1 | 3 => {
            if t.trial {
                fmt(NEWS_TEXT_BUFFER, 0x9aa26c, s);
            } else if t.custom {
                fmt(NEWS_TEXT_BUFFER, 0x9aa234, s);
            } else if t.job == 0xb && t.renewal {
                if t.rebel {
                    fmt(NEWS_TEXT_BUFFER, 0x9aa1ec, s);
                } else {
                    match t.draw {
                        0 => fmt(NEWS_TEXT_BUFFER, 0x9aa104, g, g, s, short),
                        1 => fmt(NEWS_TEXT_BUFFER, 0x9aa154, g, g, s, t.years, short),
                        _ => fmt(NEWS_TEXT_BUFFER, 0x9aa1bc, s),
                    };
                }
            } else if !t.home {
                fmt(NEWS_TEXT_BUFFER, 0x9aa0bc, g, g, s, short);
            } else {
                fmt(NEWS_TEXT_BUFFER, 0x9aa234, s);
            }
        }
        _ => {
            show_error_at(0x9a8190, 0x223b);
            return false;
        }
    }
    true
}

/// The body of an agreed offer: a trial 0x9aa010 (end date); otherwise the reasons (`offer_text_accept_reasons`), then a
/// custom offer 0x9a8b64 (end date), with reasons `offer_text_accept_with_reasons`, without them
/// `offer_text_accept_plain`.
pub(crate) unsafe fn offer_text_accepted_body(t: &mut OfferText) {
    let fmt = news_text_format();
    let (g, short) = t.short();
    if t.trial {
        fmt(NEWS_TEXT_BUFFER, 0x9aa010, g, g, 100, OfferText::ptr(&t.name), short, OfferText::ptr(&t.end_date));
        return;
    }
    offer_text_accept_reasons(t);
    if t.custom {
        fmt(NEWS_TEXT_BUFFER, 0x9a8b64, g, g, 100, OfferText::ptr(&t.name), short, OfferText::ptr(&t.end_date));
    } else if t.count != 0 {
        offer_text_accept_with_reasons(t, t.reasons & 0x40 != 0);
    } else {
        offer_text_accept_plain(t);
    }
}

/// The body of a rejected offer (state 1): a trial 0x9a88e8 with the club's short name. Otherwise the
/// reasons: unhappy with the manager (reason bit 0x100, with a manager) and wanting to get away (bit 4), joined; the
/// person's name again (300 bytes). Away: with slot 17 = 0x3e7 0x9a87a0 / 0x9a8704, with 0x3e8 0x9a8650 / 0x9a85c0 (with
/// / without the reasons); otherwise (or at home) 0x9a852c / 0x9a84bc, all with the club's full name.
pub(crate) unsafe fn offer_text_rejected_body(t: &mut OfferText) {
    let fmt = news_text_format();
    if t.trial {
        let (g, short) = t.short();
        fmt(NEWS_TEXT_BUFFER, 0x9a88e8, g, g, OfferText::ptr(&t.name), short);
        return;
    }
    if t.reasons & 0x100 != 0 && t.manager > -1 {
        fmt(OfferText::ptr(&t.reason[0]), 0x9a8898, OfferText::ptr(&t.manager_name));
        t.count = 1;
    }
    if t.reasons & 4 != 0 {
        fmt(OfferText::ptr(&t.reason[t.count as usize]), 0x9a8860);
        t.count += 1;
    }
    offer_text_join_reasons(t);
    let [n1, n2, n3] = t.names;
    exe::database_format_name_from_ids(n1, n2, n3, t.name.as_mut_ptr(), 0x12c, 1, t.person);
    let (n, j) = (OfferText::ptr(&t.name), OfferText::ptr(&t.joined));
    let (gl, long) = t.long();
    let with = t.count != 0;
    match (t.home, t.end_code) {
        (false, 0x3e7) => {
            if with {
                fmt(NEWS_TEXT_BUFFER, 0x9a87a0, gl, gl, n, long, j)
            } else {
                fmt(NEWS_TEXT_BUFFER, 0x9a8704, gl, gl, n, long)
            }
        }
        (false, 0x3e8) => {
            if with {
                fmt(NEWS_TEXT_BUFFER, 0x9a8650, 100, gl, gl, n, long, j)
            } else {
                fmt(NEWS_TEXT_BUFFER, 0x9a85c0, 100, gl, gl, n, long)
            }
        }
        _ => {
            if with {
                fmt(NEWS_TEXT_BUFFER, 0x9a852c, gl, gl, n, long, j) // sx07_2: rejected with reasons
            } else {
                fmt(NEWS_TEXT_BUFFER, 0x9a84bc, gl, gl, n, long)
            }
        }
    };
}

/// The links: the club's short name (0x7d5); the person's two names (0x7d7) when the news item's names still match him
/// (`exe::database_staff_matches_names`); the manager's name (0x7d7) when there is one and his names still match.
pub(crate) unsafe fn offer_text_links(t: &OfferText, out: usize) {
    exe::text_add_link(out, (t.club.addr() + club::SHORT_NAME) as *const u8, 0x7d5, t.club);
    let p = staff_at(t.person as i32 as isize);
    let [n1, n2, n3] = t.names;
    if exe::database_staff_matches_names(p, n1, n2, n3, 0usize) != 0 {
        exe::text_add_link(out, t.name.as_ptr(), 0x7d7, p);
        exe::text_add_link(out, t.surname.as_ptr(), 0x7d7, p);
    }
    if t.manager > -1 {
        let m = staff_at(t.manager as isize);
        let [m1, m2, m3] = t.manager_names;
        if exe::database_staff_matches_names(m, m1, m2, m3, 0usize) != 0 {
            exe::text_add_link(out, t.manager_name.as_ptr(), 0x7d7, m);
        }
    }
}

/// Joins the reasons gathered so far into `joined`: one is copied (`"%s"`), two go into 0x9a9f28 ("... and ...").
pub(crate) unsafe fn offer_text_join_reasons(t: &mut OfferText) {
    let fmt = news_text_format();
    match t.count {
        1 => {
            let sprintf: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_CRT_SPRINTF);
            sprintf(OfferText::ptr(&t.joined), 0x991944, OfferText::ptr(&t.reason[0]));
        }
        2 => {
            fmt(OfferText::ptr(&t.joined), 0x9a9f28, OfferText::ptr(&t.reason[0]), OfferText::ptr(&t.reason[1]));
        }
        _ => {}
    }
}

/// The reasons of an agreed offer: the love for the club (reason bit 8; with bit 0x40 and a manager, also the
/// admiration for him), or, without bit 8, a player under 24 with bit 0x40 and a manager: the belief in him; joined.
pub(crate) unsafe fn offer_text_accept_reasons(t: &mut OfferText) {
    let fmt = news_text_format();
    let mn = OfferText::ptr(&t.manager_name);
    if t.reasons & 8 != 0 {
        fmt(OfferText::ptr(&t.reason[0]), 0x9a9ff0);
        t.count = 1;
        if t.reasons & 0x40 != 0 && t.manager > -1 {
            fmt(OfferText::ptr(&t.reason[1]), 0x9a9fa8, mn);
            t.count = 2;
        }
    } else if t.reasons & 0x40 != 0 && t.age < 0x18 && t.manager > -1 {
        fmt(OfferText::ptr(&t.reason[0]), 0x9a9f4c, mn);
        t.count = 1;
    }
    offer_text_join_reasons(t);
}

/// The body of an agreed offer with reasons. With the admiration bit (0x40) and the veteran: with a manager, above
/// (draw + 1) million 0x9a9e2c (years, money, reasons), otherwise 0x9a9d3c (end date, reasons); without a manager, above
/// that 0x9a9c48 for a contract rebel or 0x9a9b6c (years, money), otherwise 0x9a9aac (end date). Then (not a veteran,
/// or without bit 0x40 and not a veteran) with the love bit (8) and one reason, by the draw: 0 the renewal 0x9a9044 or
/// 0x9a8f8c (end date); 1 above 1,000,000 the renewal 0x9a948c (rebel) or 0x9a936c, else 0x9a9274, and up to 1,000,000
/// the renewal 0x9a9190 else 0x9a90fc (years); otherwise the renewal by the years (one: 0x9a998c for a rebel, 0x9a97bc;
/// more: 0x9a9858 for a rebel, 0x9a9710) or, a new contract, 0x9a9664 when the person's id ends in 0 and the wage is
/// 8,000 or more, else 0x9a95d4. Otherwise a rebel with a wage of 5,000 or more 0x9a8edc, else 0x9a8e50 (reasons).
pub(crate) unsafe fn offer_text_accept_with_reasons(t: &OfferText, admiration: bool) {
    let fmt = news_text_format();
    let (n, s, mo, j, d) = (OfferText::ptr(&t.name), OfferText::ptr(&t.surname), OfferText::ptr(&t.money), OfferText::ptr(&t.joined), OfferText::ptr(&t.end_date));
    let (g, short) = t.short();
    let (gl, long) = t.long();
    let threshold = t.draw.wrapping_mul(5).wrapping_add(5).wrapping_mul(200_000);
    if t.veteran {
        if admiration && t.manager > -1 {
            if t.value > threshold {
                fmt(NEWS_TEXT_BUFFER, 0x9a9e2c, g, g, n, short, t.years, mo, j);
            } else {
                fmt(NEWS_TEXT_BUFFER, 0x9a9d3c, g, g, 100, n, short, d, j);
            }
        } else if t.value > threshold {
            if t.rebel {
                fmt(NEWS_TEXT_BUFFER, 0x9a9c48, g, g, n, short, t.years, mo);
            } else {
                fmt(NEWS_TEXT_BUFFER, 0x9a9b6c, g, g, n, short, t.years, mo);
            }
        } else {
            fmt(NEWS_TEXT_BUFFER, 0x9a9aac, g, g, 100, n, short, d);
        }
        return;
    }
    if t.reasons & 8 != 0 && t.count == 1 {
        covered!("sx07_2 love for the club");
        match t.draw {
            0 => {
                let tpl = if t.renewal { 0x9a9044 } else { 0x9a8f8c };
                fmt(NEWS_TEXT_BUFFER, tpl, gl, gl, 100, n, long, d);
            }
            1 => {
                if t.value > 1_000_000 {
                    if t.renewal {
                        let tpl = if t.rebel { 0x9a948c } else { 0x9a936c };
                        fmt(NEWS_TEXT_BUFFER, tpl, gl, gl, long, n, t.years, mo, s);
                    } else {
                        fmt(NEWS_TEXT_BUFFER, 0x9a9274, gl, gl, n, t.years, long, mo);
                    }
                } else if t.renewal {
                    fmt(NEWS_TEXT_BUFFER, 0x9a9190, gl, gl, long, n, t.years);
                } else {
                    fmt(NEWS_TEXT_BUFFER, 0x9a90fc, gl, gl, n, t.years, long);
                }
            }
            _ => {
                if t.renewal {
                    match (t.rebel, t.years == 1) {
                        (true, true) => fmt(NEWS_TEXT_BUFFER, 0x9a998c, gl, gl, 100, gl, gl, long, n, s, long),
                        (true, false) => fmt(NEWS_TEXT_BUFFER, 0x9a9858, gl, gl, 100, gl, gl, long, n, t.years, s, long),
                        (false, true) => fmt(NEWS_TEXT_BUFFER, 0x9a97bc, gl, gl, long, n),
                        (false, false) => fmt(NEWS_TEXT_BUFFER, 0x9a9710, gl, gl, long, n, t.years),
                    };
                } else if (t.person as i32) % 10 == 0 && t.wage >= 0x1f40 {
                    fmt(NEWS_TEXT_BUFFER, 0x9a9664, 100, gl, gl, n, t.years, long);
                } else {
                    fmt(NEWS_TEXT_BUFFER, 0x9a95d4, gl, gl, n, t.years, long);
                }
            }
        }
    } else if t.rebel && t.wage >= 0x1388 {
        fmt(NEWS_TEXT_BUFFER, 0x9a8edc, gl, gl, n, t.years, long, j);
    } else {
        fmt(NEWS_TEXT_BUFFER, 0x9a8e50, gl, gl, n, long, j);
    }
}

/// The body of an agreed offer without reasons. A veteran's renewal 0x9a8d90 (end date). Otherwise a renewal or a new
/// contract above (draw + 1) million: when the draw is at least the person's id modulo 3 0x9a8cd0 or 0x9a8ab8
/// (years, money), else 0x9a8c1c or 0x9a8a04; up to that, the renewal 0x9a8b64 or the new contract 0x9a895c (end date).
/// A veteran's new contract takes the new contract's texts.
pub(crate) unsafe fn offer_text_accept_plain(t: &OfferText) {
    let fmt = news_text_format();
    let (n, mo, d) = (OfferText::ptr(&t.name), OfferText::ptr(&t.money), OfferText::ptr(&t.end_date));
    let (g, short) = t.short();
    if t.veteran && t.renewal {
        fmt(NEWS_TEXT_BUFFER, 0x9a8d90, g, g, 100, n, short, d);
        return;
    }
    let renewal = !t.veteran && t.renewal;
    let threshold = t.draw.wrapping_mul(5).wrapping_add(5).wrapping_mul(200_000);
    if t.value > threshold {
        if t.draw >= (t.person as i32) % 3 {
            let tpl = if renewal { 0x9a8cd0 } else { 0x9a8ab8 };
            fmt(NEWS_TEXT_BUFFER, tpl, g, g, n, short, t.years, mo);
        } else if renewal {
            fmt(NEWS_TEXT_BUFFER, 0x9a8c1c, g, g, short, n, t.years, mo);
        } else {
            fmt(NEWS_TEXT_BUFFER, 0x9a8a04, g, g, n, t.years, short, mo);
        }
    } else {
        let tpl = if renewal { 0x9a8b64 } else { 0x9a895c }; // sx07_2: the plain agreement
        fmt(NEWS_TEXT_BUFFER, tpl, g, g, 100, n, short, d);
    }
}

/// The comparer's dry run of `contract_manager_post_offer_response_news`: the copy builds the news item and keeps, for
/// every club it would send it to, the club and the item's bytes, instead of sending it.
pub(crate) static OFFER_RESPONSE_NEWS_DRY_RUN: AtomicBool = AtomicBool::new(false);

/// The sends the dry run kept: (club, the news item's first `news_item::ID` bytes).
pub(crate) static OFFER_RESPONSE_NEWS_SENT: std::sync::Mutex<Vec<(usize, Vec<u8>)>> = std::sync::Mutex::new(Vec::new());

/// What `write_offer_response_news_text` reads from news item 0xbb8 and prepares before writing (the original's frame).
pub(crate) struct OfferText {
    pub(crate) person: u32,
    pub(crate) names: [u32; 3],
    pub(crate) club: Club,
    pub(crate) state: u8,
    pub(crate) trial: bool,
    pub(crate) reasons: u32,
    pub(crate) manager: i32,
    pub(crate) manager_names: [u32; 3],
    pub(crate) end_code: u32,
    pub(crate) custom: bool,
    pub(crate) draw: i32,
    pub(crate) renewal: bool,
    pub(crate) job: u32,
    pub(crate) wage: i32,
    pub(crate) veteran: bool,
    pub(crate) rebel: bool,
    pub(crate) age: i8,
    pub(crate) home: bool,
    pub(crate) years: i32,
    pub(crate) value: i32,
    pub(crate) name: [u8; 0x190],
    pub(crate) surname: [u8; 0x190],
    pub(crate) manager_name: [u8; 0x190],
    pub(crate) end_date: [u8; 0x12c],
    pub(crate) money: [u8; 0x64],
    pub(crate) reason: [[u8; 0xfa]; 5],
    pub(crate) joined: [u8; 0x400],
    pub(crate) count: i8,
}

impl OfferText {
    pub(crate) fn ptr(b: &[u8]) -> usize {
        b.as_ptr() as usize
    }
    /// The club's short name and its gender (pushed twice).
    pub(crate) unsafe fn short(&self) -> (i32, usize) {
        (self.club.short_gender_name() as i8 as i32, self.club.addr() + club::SHORT_NAME)
    }
    /// The club's full name and its gender (pushed twice).
    pub(crate) unsafe fn long(&self) -> (i32, usize) {
        (self.club.gender_name() as i32, self.club.addr() + club::NAME)
    }
}

/// Rule: the contract manager written to the saved game. Decision dates added since the last sort
/// (`contract_manager_fields::DECISIONS_ADDED` set) are sorted from the next one to process to the end
/// (`exe::crt_qsort` with `contract_day_globals::COMPARE_DECISIONS`) and the mark cleared. contract.dat
/// (`exe::zopen`(save, "contract.dat", 1, 0x16, 4)) gets the talks (count and 21-byte records), the contracts (count
/// and 80-byte records), the decision dates (count and 14-byte records), the next decision index, the two offer lists
/// (count in 2 bytes and 111-byte offers) and the version byte 1, then is closed. Each failure shows the "Save Game
/// Error" box with its line (0x320f the file, 0x3216 to 0x3294 the blocks) and stops.
///
/// Defect of the original: after a failed write the file is left open (no `zclose`); the copy does the same.
/// Original: `CONTRACT_MANAGER::save_to_disk` (0x4dc3a0, contract_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn contract_manager_save_to_disk(this: usize, save: usize) {
    if read_u32(this + contract_manager_fields::DECISIONS_ADDED) != 0 {
        covered!("rx07_4 decision dates sorted");
        let next = read_u32(this + contract_manager_fields::DECISION_NEXT_INDEX);
        let first = read_usize(this + contract_manager_fields::DECISION_DATES).wrapping_add((next as usize).wrapping_mul(0xe));
        exe::crt_qsort(first, read_u32(this + contract_manager_fields::DECISION_COUNT).wrapping_sub(next), 0xe, contract_day_globals::COMPARE_DECISIONS);
        write_u32(this + contract_manager_fields::DECISIONS_ADDED, 0);
    }
    let mut z = exe::zopen(save, CONTRACT_DAT, 1, 0x16, 4);
    if z == 0 {
        return contract_save_error_box(0x320f, 0x9afbd0); // "unable to open save game"
    }
    if let Some((line, text)) = contract_write_file(this, z) {
        return contract_save_error_box(line, text);
    }
    covered!("rx07_4 contract.dat saved");
    exe::zclose(&mut z);
}

/// Comparer for `contract_manager_save_to_disk`: it writes the file once; only the original runs (the save proof
/// compares the written game).
pub(crate) unsafe extern "thiscall" fn compare_contract_manager_save_to_disk(this: usize, save: usize) {
    original_fn::<unsafe extern "thiscall" fn(usize, usize)>(IDX_CONTRACT_MANAGER_SAVE_TO_DISK)(this, save)
}

/// Rule: the contract manager destroyed with the game. The contract, decision date and talks arrays are freed
/// (`exe::crt_free`, when set) and each of the two offer lists destroyed (`exe::drop_llist`) and deleted
/// (`exe::crt_operator_delete`). The fields keep their values (the caller deletes the object).
/// Original: `CONTRACT_MANAGER::~CONTRACT_MANAGER` (0x4c74f0, contract_manager.cpp, thiscall, ret 0).
pub(crate) unsafe extern "thiscall" fn contract_manager_destructor(this: usize) {
    for field in [0, contract_manager_fields::DECISION_DATES, contract_manager_fields::TALKS_RECORDS] {
        let p = read_usize(this + field);
        if p != 0 {
            exe::crt_free(p);
        }
    }
    for field in [contract_manager_fields::CONTRACT_OFFERS, contract_manager_fields::HELD_OFFERS] {
        let list = read_usize(this + field);
        if list != 0 {
            covered!("rx07_4 offer list destroyed");
            exe::drop_llist(list);
            exe::crt_operator_delete(list);
        }
    }
}

/// Comparer for `contract_manager_destructor`: it frees; only the original runs.
pub(crate) unsafe extern "thiscall" fn compare_contract_manager_destructor(this: usize) {
    original_fn::<unsafe extern "thiscall" fn(usize)>(IDX_CONTRACT_MANAGER_DESTRUCTOR)(this)
}

/// Rule: the contract manager read from the saved game's contract.dat (`exe::zopen`(save, "contract.dat", 0, 0x16,
/// 4)), in the order `contract_manager_save_to_disk` writes it: the talks (saves above 0x3e000, `G_GAME_DATA_VERSION`
/// by its absolute value), the contracts (saves up to 0x3e032 in the old 76-byte layout, `convert_old_contracts`;
/// then each main contract relinked to its person), the decision dates and the next index, the two offer lists and the
/// version byte (missing in old saves: `fix_offer_ends_of_old_save`). The file is closed, the loan contracts checked
/// against the main ones (`check_loan_contracts`) and 1 returned. Any failure shows its box ("Load Game Error" or
/// "Memory Allocation Error", lines 0x30b5 to 0x319a) and returns 0.
///
/// The original builds a STAFF_CONTRACT and a Date on its stack for each offer list (0x85e410, 0x54a110) that nothing
/// reads; the copy leaves them out. Defects of the original: after a failure the file is left open (no `zclose`); the
/// old contracts are converted from a buffer never read (`convert_old_contracts`); the copy does the same.
/// Original: `CONTRACT_MANAGER::load_from_disk` (0x4db5c0, contract_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn contract_manager_load_from_disk(this: usize, save: usize) -> u32 {
    let mut z = exe::zopen(save, CONTRACT_DAT, 0, 0x16, 4);
    if z == 0 {
        contract_load_error_box(ContractLoadError::Read(0x30b5, 0x9af7d8)); // "unable to open save game"
        return 0;
    }
    if let Err(error) = contract_load_file(this, z) {
        contract_load_error_box(error);
        return 0;
    }
    exe::zclose(&mut z);
    check_loan_contracts(this);
    covered!("rx07_5 contract.dat loaded");
    1
}

/// Comparer for `contract_manager_load_from_disk`: the save is read once; only the original runs; then the counts must
/// fit their capacities and every main contract must name its person.
pub(crate) unsafe extern "thiscall" fn compare_contract_manager_load_from_disk(this: usize, save: usize) -> u32 {
    let r = original_fn::<unsafe extern "thiscall" fn(usize, usize) -> u32>(IDX_CONTRACT_MANAGER_LOAD_FROM_DISK)(this, save);
    if r == 1 {
        let mut wrong = Vec::new();
        for k in 0..read_i32(G_STAFF_COUNT).max(0) as usize {
            let c = loaded_main_contract(this, read_usize(G_STAFF_TABLE).wrapping_add(k * staff::SIZE));
            if c != 0 && read_usize(c) != k {
                wrong.push(k);
            }
        }
        let fits = read_u32(this + contract_manager_fields::CONTRACT_COUNT) <= read_u32(this + contract_manager_fields::CONTRACT_CAPACITY)
            && read_u32(this + contract_manager_fields::DECISION_NEXT_INDEX) <= read_u32(this + contract_manager_fields::DECISION_COUNT);
        SCOREBOARD.record(fits && wrong.is_empty(), || format!("contract_manager_load_from_disk: counts fit {}, main contracts naming another person {:?}", fits, &wrong[..wrong.len().min(20)]));
    }
    r
}

/// The "Save Game Error" box of contract_manager.cpp: the line and its text (title 0x9af90c, body 0x9af828).
pub(crate) unsafe fn contract_save_error_box(line: u32, text: usize) {
    award_load_error_box(CONTRACT_MANAGER_CPP, line, text, (0x9af90c, 0x9af828));
}

/// The contents of contract.dat in the order `CONTRACT_MANAGER::load_from_disk` reads them; the first failed write
/// gives its line and text.
pub(crate) unsafe fn contract_write_file(this: usize, z: usize) -> Option<(u32, usize)> {
    let blocks: [(usize, usize, u32, (u32, usize), (u32, usize)); 3] = [
        (contract_manager_fields::TALKS_COUNT, contract_manager_fields::TALKS_RECORDS, TALKS_RECORD_SIZE, (0x3216, 0x9afb7c), (0x3221, 0x9afb34)),
        (contract_manager_fields::CONTRACT_COUNT, 0, 0x50, (0x3229, 0x9afae4), (0x3234, 0x9afaa0)),
        (contract_manager_fields::DECISION_COUNT, contract_manager_fields::DECISION_DATES, 0xe, (0x323c, 0x9afa54), (0x3247, 0x9afa14)),
    ];
    for (count, array, size, count_error, array_error) in blocks {
        if !contract_write(this + count, 4, 1, z) {
            return Some(count_error);
        }
        let n = read_u32(this + count);
        if n != 0 && !contract_write(read_usize(this + array), size, n, z) {
            return Some(array_error);
        }
    }
    if !contract_write(this + contract_manager_fields::DECISION_NEXT_INDEX, 4, 1, z) {
        return Some((0x324f, 0x9af9cc)); // "cannot write current decision index"
    }
    for (list, count_line, offer_line) in [(contract_manager_fields::CONTRACT_OFFERS, 0x325e, 0x326c), (contract_manager_fields::HELD_OFFERS, 0x327d, 0x328b)] {
        if let Some(error) = contract_write_offer_list(read_usize(this + list), z, count_line, offer_line) {
            return Some(error);
        }
    }
    let version = CONTRACT_DAT_VERSION;
    if !contract_write(&version as *const u8 as usize, 1, 1, z) {
        return Some((0x3294, 0x9af91c)); // "cannot write version"
    }
    None
}

/// Shows the box of a failed load: "Load Game Error" (body 0x9af334, "The save game is corrupted...") or "Memory
/// Allocation Error" (body 0x9a7ff8), with the line and text of contract_manager.cpp.
pub(crate) unsafe fn contract_load_error_box(error: ContractLoadError) {
    match error {
        ContractLoadError::Read(line, text) => award_load_error_box(CONTRACT_MANAGER_CPP, line, text, (0x9af3e0, 0x9af334)),
        ContractLoadError::Memory(line, text) => award_load_error_box(CONTRACT_MANAGER_CPP, line, text, (0x9a8108, 0x9a7ff8)),
    }
}

/// The contracts of a save up to 0x3e032 (76-byte records) moved to the 80-byte layout: the first 0x40 bytes as they
/// are (the dates through `exe::date_operator_3d`, +0x39 left alone), the flags (+0x40) and grievances (+0x45)
/// zeroed, and the last bytes of the old record (+0x40 to +0x4b) moved to the new places.
///
/// Defect of the original: the old records are read into the new array, and the conversion reads the old buffer,
/// which was never filled (`old` is fresh from `malloc`); the copy does the same.
pub(crate) unsafe fn convert_old_contracts(this: usize, old: usize) {
    let mut k = 0i32;
    while k < read_i32(this + contract_manager_fields::CONTRACT_CAPACITY) {
        let (n, o) = (read_usize(this).wrapping_add(k as usize * 0x50), old.wrapping_add(k as usize * 0x4c));
        for off in (0..0x1c).step_by(4) {
            write_u32(n + off, read_u32(o + off));
        }
        for off in 0x1c..0x21 {
            write_u8(n + off, read_u8(o + off));
        }
        write_u32(n + contract::RELEASE_FEE, read_u32(o + contract::RELEASE_FEE));
        let mut scratch = [0u32; 2];
        exe::date_operator_3d(n + contract::DATE_STARTED, scratch.as_mut_ptr() as usize, o + contract::DATE_STARTED);
        exe::date_operator_3d(n + contract::CONTRACT_EXPIRES, scratch.as_mut_ptr() as usize, o + contract::CONTRACT_EXPIRES);
        // the original merges the type byte in three bit-field steps (bits 0..5, 6, 7), all from the old byte
        write_u8(n + contract::CONTRACT_TYPE, read_u8(o + contract::CONTRACT_TYPE));
        write_u32(n + contract::PREVIOUS_WAGE, read_u32(o + contract::PREVIOUS_WAGE));
        write_u8(n + contract::SQUAD_NUMBER, read_u8(o + contract::SQUAD_NUMBER));
        write_u16(n + contract::CLUB_APPEARANCES, read_u16(o + contract::CLUB_APPEARANCES));
        write_u8(n + contract::HAPPINESS, read_u8(o + contract::HAPPINESS));
        write_u8(n + contract::UNHAPPY_FLAG, read_u8(o + contract::UNHAPPY_FLAG));
        write_u8(n + contract::MATCHES_LEFT_OUT, read_u8(o + contract::MATCHES_LEFT_OUT));
        write_u32(n + contract::FLAGS, 0);
        write_u8(n + contract::MORALE, read_u8(o + old_contract::MORALE)); // the old morale
        write_u32(n + contract::GRIEVANCES, 0);
        write_u8(n + contract::LEAVING_ON_BOSMAN, read_u8(o + old_contract::LEAVING_ON_BOSMAN)); // the old Bosman flag
        write_u32(n + contract::TRANSFER_ARRANGED_FOR, read_u32(o + old_contract::TRANSFER_ARRANGED_FOR)); // the old transfer arranged for
        write_u8(n + contract::TRANSFER_STATUS, read_u8(o + old_contract::TRANSFER_STATUS)); // the old transfer status
        // two nibble merges that end with the whole old byte
        write_u8(n + contract::SQUAD_STATUS, read_u8(o + old_contract::SQUAD_STATUS)); // the old squad status
        k += 1;
    }
}

/// The main contract (staff state record +0) of person `s`, as the original reads it inline: 0 for a null person, an
/// id past the count or no contract.
pub(crate) unsafe fn loaded_main_contract(this: usize, s: usize) -> usize {
    if s == 0 || read_i32(s) >= read_i32(G_STAFF_COUNT) {
        return 0;
    }
    let i = read_i32(contract_manager_staff_state_record(read_usize(s)));
    if i < 0 { 0 } else { (i as usize).wrapping_mul(80).wrapping_add(read_usize(this)) }
}

/// Saves without the version byte: each current offer of a person whose second name is "Shevchenko" ends on 1 June
/// 2004; any other offer ending before 2000 ends on 1 June 2002.
pub(crate) unsafe fn fix_offer_ends_of_old_save(this: usize) {
    let list = read_usize(this + contract_manager_fields::CONTRACT_OFFERS);
    if list == 0 {
        return;
    }
    write_usize(list + llist::CURSOR, read_usize(list + llist::HEAD));
    let mut e = exe::llist_get_next(list);
    while e != 0 {
        let name = read_usize(read_usize(G_STAFF_TABLE).wrapping_add(read_usize(e).wrapping_mul(staff::SIZE)) + staff::SECOND_NAME);
        let year = if is_shevchenko(name) { Some(0x7d4) } else if read_u16(e + contract::CONTRACT_EXPIRES_YEAR) < 2000 { Some(0x7d2) } else { None }; // the offer's end year
        if let Some(year) = year {
            covered!("rx07_5 old offer end fixed");
            let (mut date, mut scratch) = ([0u16; 4], [0u32; 2]);
            let d = exe::date_date_549f70(&mut date, 1, 5, year, u32::MAX);
            exe::date_operator_3d(e + contract::CONTRACT_EXPIRES, scratch.as_mut_ptr() as usize, d); // the offer's contract end
        }
        e = exe::llist_get_next(list);
    }
}

/// After the load, for each person in the table: a loan contract (staff state record +4) next to a main one ends no
/// later than the main one (its end copied from the main contract when the main one ends first, years unsigned, days
/// signed); a loan contract without a main one is dropped: the person leaves every club squad (`club::SQUAD`, the clubs
/// before the national teams), the contract slot is freed (person -1) and the record's loan index cleared (-1).
pub(crate) unsafe fn check_loan_contracts(this: usize) {
    for k in 0..read_i32(G_STAFF_COUNT).max(0) as usize {
        let s = read_usize(G_STAFF_TABLE).wrapping_add(k * staff::SIZE);
        if s == 0 {
            continue;
        }
        let id = read_i32(s);
        if id >= read_i32(G_STAFF_COUNT) {
            continue;
        }
        let state = contract_manager_staff_state_record(id as usize);
        let loan_index = read_i32(state + 4);
        if loan_index < 0 {
            continue;
        }
        let loan = Contract((loan_index as usize).wrapping_mul(80).wrapping_add(read_usize(this)));
        if loan.is_null() {
            continue;
        }
        let main_index = read_i32(state);
        let main = Contract(if main_index < 0 { 0 } else { (main_index as usize).wrapping_mul(80).wrapping_add(read_usize(this)) });
        if !main.is_null() {
            let (my, ly) = ((main.contract_expires_year() as u16), (loan.contract_expires_year() as u16));
            if my < ly || (my == ly && main.contract_expires() < loan.contract_expires()) {
                covered!("rx07_5 loan end cut to the main contract");
                let mut scratch = [0u32; 2];
                exe::date_operator_3d(loan.addr() + contract::CONTRACT_EXPIRES, scratch.as_mut_ptr() as usize, main.addr() + contract::CONTRACT_EXPIRES);
            }
            continue;
        }
        covered!("rx07_5 loan without a main contract dropped");
        let clubs = read_i32(G_CLUB_COUNT).wrapping_sub(2 * read_i32(G_NATION_COUNT));
        for c in 0..clubs.max(0) as usize {
            for slot in 0..50 {
                let a = read_usize(G_CLUB_TABLE).wrapping_add(c * club::SIZE) + club::SQUAD + slot * 4;
                if read_usize(a) == s {
                    write_usize(a, 0);
                }
            }
        }
        let i = read_i32(state + 4);
        if i != -1 {
            write_i32((i as usize).wrapping_mul(80).wrapping_add(read_usize(this)) as usize, -1);
            write_i32(state + 4, -1);
        }
    }
}

/// The body of the load once contract.dat is open, in the file's order.
pub(crate) unsafe fn contract_load_file(this: usize, z: usize) -> Result<(), ContractLoadError> {
    use ContractLoadError::{Memory, Read};
    let version = read_i32(G_GAME_DATA_VERSION).wrapping_abs();
    if version > 0x3e000 {
        contract_read_counted(this, z, (0x30, contract_manager_fields::TALKS_COUNT, contract_manager_fields::TALKS_RECORDS, TALKS_RECORD_SIZE), true,
            [Read(0x30bf, 0x9af78c), Memory(0x30ca, 0x9af740), Read(0x30d2, 0x9af6f8)])?; // +0x30: the talks capacity
    }
    let new_layout = version > 0x3e032;
    let n = contract_read_counted(this, z, (contract_manager_fields::CONTRACT_CAPACITY, contract_manager_fields::CONTRACT_COUNT, 0, 0x50), new_layout,
        [Read(0x30db, 0x9af6b0), Memory(0x30e8, 0x9af668), Read(0x30f2, 0x9af624)])?;
    if n != 0 {
        if !new_layout {
            covered!("rx07_5 old contracts");
            let old = exe::crt_malloc(n.wrapping_mul(0x4c));
            if old == 0 {
                return Err(Memory(0x30fe, 0x9af5d8));
            }
            contract_read(read_usize(this), 0x4c, n, z, Read(0x3105, 0x9af624))?;
            convert_old_contracts(this, old);
            exe::crt_free(old);
        }
        relink_main_contracts(this);
    }
    contract_read_counted(this, z, (contract_manager_fields::DECISION_CAPACITY, contract_manager_fields::DECISION_COUNT, contract_manager_fields::DECISION_DATES, 0xe), true,
        [Read(0x3141, 0x9af58c), Memory(0x314e, 0x9af548), Read(0x3156, 0x9af508)])?;
    contract_read(this + contract_manager_fields::DECISION_NEXT_INDEX, 4, 1, z, Read(0x315e, 0x9af4c0))?;
    contract_read_offer_list(this, z, contract_manager_fields::CONTRACT_OFFERS, 0x3165, 0x3177, None)?;
    contract_read_offer_list(this, z, contract_manager_fields::HELD_OFFERS, 0x3183, 0x319a, Some(Memory(0x3190, 0x9af3fc)))?;
    let mut version_byte = 0u8;
    if exe::zread(&mut version_byte as *mut u8 as usize, 1, 1, z) == 0 {
        fix_offer_ends_of_old_save(this);
    }
    Ok(())
}

/// Writes `n` records of `size` bytes from `data` to the open file `z`; true when all went.
pub(crate) unsafe fn contract_write(data: usize, size: u32, n: u32, z: usize) -> bool {
    exe::zwrite(data, size, n, z) == n
}

/// Writes an offer list to contract.dat: its count (the list's word; 0 without a list) in 2 bytes, then each offer
/// (`CONTRACT_OFFER_SIZE` bytes) walked from the head. The failed count gives `count_line`, a failed offer `offer_line`.
pub(crate) unsafe fn contract_write_offer_list(list: usize, z: usize, count_line: u32, offer_line: u32) -> Option<(u32, usize)> {
    let mut count = 0u32; // the original's dword holds the word with garbage above it; only 2 bytes go
    if list != 0 {
        count = read_u16(list + llist::COUNT) as u32;
    }
    if !contract_write(&mut count as *mut u32 as usize, 2, 1, z) {
        return Some((count_line, 0x9af98c)); // "cannot write offers count"
    }
    if list == 0 {
        return None;
    }
    write_usize(list + llist::CURSOR, read_usize(list + llist::HEAD));
    let mut e = exe::llist_get_next(list);
    while e != 0 {
        if !contract_write(e, CONTRACT_OFFER_SIZE, 1, z) {
            return Some((offer_line, 0x9af954)); // "cannot write offer"
        }
        e = exe::llist_get_next(list);
    }
    None
}

/// Reads `n` records of `size` bytes from the open file `z` into `data`, else the error.
pub(crate) unsafe fn contract_read(data: usize, size: u32, n: u32, z: usize, error: ContractLoadError) -> Result<(), ContractLoadError> {
    if exe::zread(data, size, n, z) == n { Ok(()) } else { Err(error) }
}

/// A counted block of contract.dat: the count read into `capacity` (4 bytes) and copied to `used`; when not zero, an
/// array of `size`-byte records allocated (`exe::crt_malloc`) at `array` and, unless `read_records` is false, read in
/// one go. Returns the count.
pub(crate) unsafe fn contract_read_counted(this: usize, z: usize, (capacity, used, array, size): (usize, usize, usize, u32), read_records: bool,
                                           errors: [ContractLoadError; 3]) -> Result<u32, ContractLoadError> {
    contract_read(this + capacity, 4, 1, z, errors[0])?;
    let n = read_u32(this + capacity);
    write_u32(this + used, n);
    if n == 0 {
        return Ok(0);
    }
    let p = exe::crt_malloc(n.wrapping_mul(size));
    write_usize(this + array, p);
    if p == 0 {
        return Err(errors[1]);
    }
    if read_records {
        contract_read(p, size, n, z, errors[2])?;
    }
    Ok(n)
}

/// Each main contract names the person of the table slot that holds it (the slot index, written only when it differs).
pub(crate) unsafe fn relink_main_contracts(this: usize) {
    for k in 0..read_i32(G_STAFF_COUNT).max(0) as usize {
        let s = read_usize(G_STAFF_TABLE).wrapping_add(k * staff::SIZE);
        let c = loaded_main_contract(this, s);
        if c != 0 && read_usize(c) != k {
            covered!("rx07_5 contract relinked");
            write_usize(c, k);
        }
    }
}

/// An offer list of contract.dat: the count (2 bytes, signed); when not zero, a new list (`exe::crt_operator_new` of
/// 0xe and `exe::new_llist`) at `field` and the 111-byte offers appended (`exe::llist_add_tail`). Without memory, the
/// held list stops with `no_list` (the first list goes on with none).
pub(crate) unsafe fn contract_read_offer_list(this: usize, z: usize, field: usize, count_line: u32, offer_line: u32, in_the_list: Option<ContractLoadError>) -> Result<(), ContractLoadError> {
    let mut count = 0i16;
    contract_read(&mut count as *mut i16 as usize, 2, 1, z, ContractLoadError::Read(count_line, 0x9af480))?; // "cannot read offers count"
    if count == 0 {
        return Ok(());
    }
    let p = exe::crt_operator_new(0xe);
    let list = if p != 0 { exe::new_llist(p) } else { 0 };
    write_usize(this + field, list);
    if list == 0 {
        if let Some(error) = in_the_list {
            return Err(error);
        }
    }
    let mut offer = [0u8; CONTRACT_OFFER_SIZE as usize];
    let mut k = 0i16;
    while k < count {
        contract_read(offer.as_mut_ptr() as usize, CONTRACT_OFFER_SIZE, 1, z, ContractLoadError::Read(offer_line, 0x9af448))?; // "cannot read offer"
        exe::llist_add_tail(read_usize(this + field), offer.as_ptr() as usize, CONTRACT_OFFER_SIZE);
        k += 1;
    }
    Ok(())
}

/// Whether the C string at `s` is "Shevchenko" (0x9af3f0).
pub(crate) unsafe fn is_shevchenko(s: usize) -> bool {
    let mut k = 0;
    loop {
        let (a, b) = (read_u8(s + k), read_u8(0x9af3f0 + k));
        if a != b {
            return false;
        }
        if a == 0 {
            return true;
        }
        k += 1;
    }
}

/// "E:\dev\CM3\cm3 00-01\cm3\code\contract_manager.cpp" (the error boxes).
pub(crate) const CONTRACT_MANAGER_CPP: usize = 0x9a8190;

/// "contract.dat", the contract manager's file in the saved game.
pub(crate) const CONTRACT_DAT: usize = 0x9af818;

/// The size of a contract talks record (`contract_manager_fields::TALKS_RECORDS`).
pub(crate) const TALKS_RECORD_SIZE: u32 = 0x15;

/// The size of a contract offer in the two offer lists.
pub(crate) const CONTRACT_OFFER_SIZE: u32 = 0x6f;

/// The version byte the contract manager writes at the end of contract.dat.
pub(crate) const CONTRACT_DAT_VERSION: u8 = 1;

/// How a block of contract.dat failed: a short read ("Load Game Error") or an allocation ("Memory Allocation Error"),
/// with the line and the text of the box.
#[derive(Clone, Copy)]
pub(crate) enum ContractLoadError {
    Read(u32, usize),
    Memory(u32, usize),
}

/// Rule: the order of the contract talks records: a null record first, then by person (+0), club (+4) and manager
/// (+8), each as a signed difference (the original's `a - b`, wrapping).
/// Original: `compare_talks_records` (0x4dc970, contract_manager.cpp, cdecl).
pub(crate) unsafe extern "C" fn compare_talks_records(a: *const usize, b: *const usize) -> i32 {
    let (a, b) = (a as usize, b as usize);
    if a == 0 {
        return -1;
    }
    if b == 0 {
        return 1;
    }
    for off in [0, contract_talks::CLUB_ID] {
        let (x, y) = (read_i32(a + off), read_i32(b + off));
        if x != y {
            return x.wrapping_sub(y);
        }
    }
    read_i32(a + contract_talks::MANAGER_ID).wrapping_sub(read_i32(b + contract_talks::MANAGER_ID))
}

/// Rule: the contract talks record of a person, a club and a manager (ids at `person`, `club`, `manager`), by binary
/// search (`exe::crt_bsearch` with `compare_talks_records` over the sorted records); 0 when there is none or no
/// records yet.
/// Original: `CONTRACT_MANAGER::find_talks_record` (0x4ca2a0, contract_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn find_talks_record(this: usize, person: usize, manager: usize, club: usize) -> usize {
    let records = read_usize(this + contract_manager_fields::TALKS_RECORDS);
    if records == 0 {
        return 0;
    }
    let key = [read_u32(person), read_u32(club), read_u32(manager)];
    exe::crt_bsearch(key.as_ptr() as usize, records, read_u32(this + contract_manager_fields::TALKS_COUNT), TALKS_RECORD_BYTES as u32, contract_day_globals::COMPARE_TALKS)
}

/// Comparer for `find_talks_record`: side by side (both only read).
pub(crate) unsafe extern "thiscall" fn compare_find_talks_record(this: usize, person: usize, manager: usize, club: usize) -> usize {
    let r = original_fn::<unsafe extern "thiscall" fn(usize, usize, usize, usize) -> usize>(IDX_FIND_TALKS_RECORD)(this, person, manager, club);
    let n = find_talks_record(this, person, manager, club);
    SCOREBOARD.record(r == n, || format!("find_talks_record(person {}, manager {}, club {}) original={:#x} rust={:#x}", read_u32(person), read_u32(manager), read_u32(club), r, n));
    r
}

/// Rule: records that a club's manager talked to a person about a role (ids at `person`, `manager`, `club`). An
/// existing record for the three is left alone. Otherwise the records grow (20 at first, `exe::crt_malloc`; then 20
/// more when full, `exe::crt_realloc`; out of memory, the contract_manager.cpp box at line 0x5b1 or 0x5bc and the game
/// stops), the new record takes the three ids, today's date (`G_CURRENT_DATE`) and the role byte, the count (+0x2c)
/// goes up and the records are sorted again (`exe::crt_qsort` with `compare_talks_records`).
/// Original: `CONTRACT_MANAGER::add_talks_record` (0x4c9f60, contract_manager.cpp, thiscall, ret 0x10).
pub(crate) unsafe extern "thiscall" fn add_talks_record(this: usize, person: usize, manager: usize, club: usize, role: u32) {
    if read_usize(this + contract_manager_fields::TALKS_RECORDS) != 0 && find_talks_record(this, person, manager, club) != 0 {
        return;
    }
    let capacity = this + contract_manager_fields::TALKS_CAPACITY; // the talks capacity
    if read_usize(this + contract_manager_fields::TALKS_RECORDS) == 0 {
        let p = exe::crt_malloc(20 * TALKS_RECORD_BYTES as u32);
        write_usize(this + contract_manager_fields::TALKS_RECORDS, p);
        if p == 0 {
            fatal_error_at(0x9a8190, 0x5b1);
        }
        write_u32(capacity, 20);
    }
    if read_u32(capacity) == read_u32(this + contract_manager_fields::TALKS_COUNT) {
        let p = exe::crt_realloc(read_usize(this + contract_manager_fields::TALKS_RECORDS), read_u32(capacity).wrapping_add(20).wrapping_mul(TALKS_RECORD_BYTES as u32));
        write_usize(this + contract_manager_fields::TALKS_RECORDS, p);
        if p == 0 {
            fatal_error_at(0x9a8190, 0x5bc);
        }
        write_u32(capacity, read_u32(capacity).wrapping_add(20));
    }
    covered!("rx07_6 talks recorded");
    let n = read_u32(this + contract_manager_fields::TALKS_COUNT);
    let rec = read_usize(this + contract_manager_fields::TALKS_RECORDS) + n as usize * TALKS_RECORD_BYTES;
    write_u32(rec, read_u32(person));
    write_u32(rec + contract_talks::CLUB_ID, read_u32(club));
    let mut scratch = [0u32; 2];
    exe::date_operator_3d(rec + contract_talks::DATE, scratch.as_mut_ptr() as usize, G_CURRENT_DATE); // the talks date
    write_u8(rec + contract_talks::ROLE, role as u8); // the role talked about
    write_u32(rec + contract_talks::MANAGER_ID, read_u32(manager));
    write_u32(this + contract_manager_fields::TALKS_COUNT, n.wrapping_add(1));
    exe::crt_qsort(read_usize(this + contract_manager_fields::TALKS_RECORDS), n.wrapping_add(1), TALKS_RECORD_BYTES as u32, contract_day_globals::COMPARE_TALKS);
}

/// Comparer for `add_talks_record`: only the original (it reallocates and sorts); then the record of the three must
/// exist and, when it is new, carry today's date and the role.
pub(crate) unsafe extern "thiscall" fn compare_add_talks_record(this: usize, person: usize, manager: usize, club: usize, role: u32) {
    let existed = read_usize(this + contract_manager_fields::TALKS_RECORDS) != 0 && find_talks_record(this, person, manager, club) != 0;
    original_fn::<unsafe extern "thiscall" fn(usize, usize, usize, usize, u32)>(IDX_ADD_TALKS_RECORD)(this, person, manager, club, role);
    let rec = find_talks_record(this, person, manager, club);
    let ok = rec != 0 && (existed || (read_u32(rec + contract_talks::DATE) == read_u32(G_CURRENT_DATE) && read_u8(rec + contract_talks::ROLE) == role as u8));
    SCOREBOARD.record(ok, || format!("add_talks_record(person {}, manager {}, club {}, role {}) record {:#x} (existed {})", read_u32(person), read_u32(manager), read_u32(club), role as u8, rec, existed));
}

/// Rule: the job a contract offer to a person names. A player: 0xf (player-coach) with a coaching or goalkeeper
/// coaching rating of 10 or more on his non-player sheet, else 0xb (player). Anyone else: 9 without a non-player
/// sheet; 6 when his club job or national job is 5 or 0xc; his club job when he has a club and can take it
/// (`staff_can_take_job`), his national job when he has a national team and can take it, his club job again when he
/// can take it; else 8 with a coaching rating of 15 or more, else 9.
/// Original: `contract_manager_get_offer_job` (0x4d44e0, contract_manager.cpp, thiscall, ret 4; returns al).
pub(crate) unsafe extern "thiscall" fn get_offer_job(_this: usize, person: usize) -> u8 {
    let person = Staff(person);
    let s = person;
    let sheet = person.non_player().addr();
    if !s.player().is_null() {
        covered!("rx07_6 player offer job");
        return if sheet != 0 && coaching_rating_reaches(sheet, 10) { 0xf } else { 0xb };
    }
    if sheet == 0 {
        return 9;
    }
    let (club_job, nation_job) = (s.job_for_club(), person.job_for_nation());
    if matches!(club_job, 5 | 0xc) || matches!(nation_job, 5 | 0xc) {
        return 6;
    }
    if !s.club_job().is_null() && staff_can_take_job(club_job as u32, person.addr()) != 0 {
        return club_job;
    }
    if !s.national_job().is_null() && staff_can_take_job(nation_job as u32, person.addr()) != 0 {
        return nation_job;
    }
    if staff_can_take_job(club_job as u32, person.addr()) != 0 {
        return club_job;
    }
    if coaching_rating_reaches(sheet, 15) { 8 } else { 9 }
}

/// Rule: whether a person will discuss a new contract offer (`offer`, the person's id at +0 and the club's at +4) with
/// his own club. Yes (1) when he has no main contract, his contract has grievance 2, the offer comes from another club
/// or he is a non-player. No (0) when the offer's contract type is 0 (low 6 bits), he is leaving on a Bosman, he is
/// transfer listed or asked to be (`exe::staff_is_transfer_listed_or_requested`), or his squad status is 7 (high
/// nibble). Under 25, yes when his staff state flags (low nibble) and his grievances (other than 2 and 0x100) are
/// clear. No when he wants to leave (`exe::staff_contract_wants_to_leave`) or his transfer status has bit 8. Over 23,
/// left out fewer than 3 times, with happiness under -50 at a club with a manager who joined more than 150 days ago:
/// no. Otherwise yes.
/// Original: `CONTRACT_MANAGER::will_negotiate_offer` (0x4d4660, contract_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn will_negotiate_offer(this: usize, offer: usize) -> u32 {
    let person = Staff(read_usize(G_STAFF_TABLE).wrapping_add(read_usize(offer).wrapping_mul(staff::SIZE)));
    let c = offer_person_main_contract(this, person.addr());
    if c.is_null() || c.grievances() & 2 != 0 || c.club() != read_usize(offer + contract_offer::CLUB_ID) {
        return 1;
    }
    let s = person;
    if s.player().is_null() && person.non_player().addr() != 0 {
        return 1;
    }
    if read_u8(offer + contract_offer::CONTRACT_TYPE) & 0x3f == 0 || c.leaving_on_bosman() != 0
        || exe::staff_is_transfer_listed_or_requested(person, 0) != 0 || c.squad_status() & 0xf0 == 0x70 {
        return 0;
    }
    let age = person.age() as i8;
    if age < 0x19 { // rx07_6: under 25
        let flags = read_u8(contract_manager_staff_state_record(read_usize(person.addr())) + staff_state::STATUS_FLAGS);
        if flags & 0xf == 0 && c.grievances() & 0x1fd == 0 {
            covered!("rx07_6 young player will talk");
            return 1;
        }
    }
    if exe::staff_contract_wants_to_leave(c) != 0 || c.transfer_status() & 8 != 0 {
        return 0;
    }
    let club = club_at(c.club() as isize);
    if age > 0x17 && (c.matches_left_out() as i8) < 3 && c.happiness() < -50 && !club.manager().is_null() {
        let mut before = [0u32; 2];
        let d = exe::date_sub_days(G_CURRENT_DATE, before.as_mut_ptr() as usize, 0x96);
        let joined = club.manager().addr() + staff::DATE_JOINED_CLUB;
        let (dy, jy) = (read_u16(d + 2), read_u16(joined + 2));
        if dy > jy || (dy == jy && read_i16(d) > read_i16(joined)) {
            covered!("rx07_6 unhappy under an old manager");
            return 0;
        }
    }
    1
}

/// Rule: a new offer (`offer`) to a person takes the bonuses (+0x10, 3 dwords), the clauses and the start (+0x1c, 20
/// bytes) and the end date (+0x2d) of the person's current offer from the same club, when that offer (in
/// `contract_manager_fields::CONTRACT_OFFERS`, the first of the person to the club, walked with the list cursor) is
/// in state 3. Then its wage moves halfway to the value it had before (`exe::staff_contract_calc_contract_value`, the
/// value kept as an f32) until the new value is within 0.97 to 1.03 of it or the last step is at most 10.
/// Original: `CONTRACT_MANAGER::prefill_offer_from_pending` (0x4d4830, contract_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn prefill_offer_from_pending(this: usize, offer: usize) {
    let offer = Contract(offer);
    let person = read_usize(G_STAFF_TABLE).wrapping_add(read_usize(offer.addr()).wrapping_mul(staff::SIZE));
    let list = read_usize(this + contract_manager_fields::CONTRACT_OFFERS);
    if list == 0 {
        return;
    }
    write_usize(list + llist::CURSOR, read_usize(list + llist::HEAD));
    let mut pending = exe::llist_get_next(list);
    while pending != 0 && !(read_usize(pending) == read_usize(offer.addr()) && read_usize(pending + contract_offer::CLUB_ID) == read_usize(offer.addr() + contract_offer::CLUB_ID)) {
        pending = exe::llist_get_next(list);
    }
    if pending == 0 {
        return;
    }
    if read_u8(pending + contract_offer::STATE) != 3 {
        return;
    }
    covered!("rx07_6 offer prefilled");
    let target = exe::staff_contract_calc_contract_value(offer, person, 0) as f32;
    for off in (0x10..0x30).step_by(4) {
        write_u32(offer.addr() + off, read_u32(pending + off));
    }
    let mut scratch = [0u32; 2];
    exe::date_operator_3d(offer.addr() + contract::CONTRACT_EXPIRES, scratch.as_mut_ptr() as usize, pending + contract::CONTRACT_EXPIRES);
    let mut step = 100000.0f32;
    loop {
        let v = exe::staff_contract_calc_contract_value(offer, person, 0) as f64;
        let ratio = v / target as f64;
        if ratio >= read_f64(rdata::F64_0_97) && ratio <= read_f64(rdata::F64_1_03) { // 0x9690a0: 0.97
            return;
        }
        if step <= read_f32(rdata::F32_10) {
            return;
        }
        step = ((target as f64 - v) * read_f32(rdata::F32_0_5) as f64) as f32;
        offer.set_wage(ftol_x87(offer.wage() as f64 + step as f64));
    }
}

/// Comparer for `prefill_offer_from_pending`: side by side over the offer (0x6f bytes; the copy runs on a scratch copy
/// of it).
pub(crate) unsafe extern "thiscall" fn compare_prefill_offer_from_pending(this: usize, offer: usize) {
    let offer = Contract(offer);
    let mut copy = [0u8; 0x6f];
    core::ptr::copy_nonoverlapping(offer.addr() as *const u8, copy.as_mut_ptr(), 0x6f);
    prefill_offer_from_pending(this, copy.as_mut_ptr() as usize);
    original_fn::<unsafe extern "thiscall" fn(usize, usize)>(IDX_PREFILL_OFFER_FROM_PENDING)(this, offer.addr());
    let same = core::slice::from_raw_parts(offer.addr() as *const u8, 0x6f) == &copy[..];
    SCOREBOARD.record(same, || format!("prefill_offer_from_pending(person {}, club {}) wage original={} rust={}", read_u32(offer.addr()), read_u32(offer.addr() + 4),
        offer.wage(), i32::from_le_bytes([copy[0xc], copy[0xd], copy[0xe], copy[0xf]])));
}

/// The main contract (staff state record +0) of the person record `s` in this manager's contracts, as the screens'
/// helpers read it inline: a null contract for a null person, an id past `G_STAFF_COUNT` or no contract.
pub(crate) unsafe fn offer_person_main_contract(this: usize, s: usize) -> Contract {
    if s == 0 || read_i32(s) >= read_i32(G_STAFF_COUNT) {
        return Contract(0);
    }
    let i = read_i32(contract_manager_staff_state_record(read_usize(s)));
    if i < 0 { Contract(0) } else { Contract((i as usize).wrapping_mul(80).wrapping_add(read_usize(this))) }
}

/// Whether a coaching rating of the person's non-player sheet reaches `level`: the coaching or the goalkeeper coaching
/// (`exe::non_player_attribute_rating`).
pub(crate) unsafe fn coaching_rating_reaches(sheet: usize, level: i8) -> bool {
    exe::non_player_attribute_rating(sheet, read_i8(sheet + non_player::COACHING)) >= level
        || exe::non_player_attribute_rating(sheet, read_i8(sheet + non_player::COACHING_GKS)) >= level
}

/// The size of a contract talks record (`contract_manager_fields::TALKS_RECORDS`): +0 the person, +4 the club
/// (`contract_talks::CLUB_ID`), +8 the manager (`contract_talks::MANAGER_ID`), +0xc the date, +0x14 the role.
pub(crate) const TALKS_RECORD_BYTES: usize = 0x15;

/// Rule: the non-promotion clauses of a club that stayed down. At the club and at its linked B team (a B club hands
/// over to its A club: nothing is done), every squad member (`club::SQUAD`, 50 slots) whose main contract is with that
/// club and has a non-promotion clause still to trigger (`.non_promotion_rc()` = 1) that started at least 45 days ago
/// gets the clause triggered (2) and the release clause news is posted
/// (`exe::transfer_manager_post_release_clause_activated_news` over `G_TRANSFER_MANAGER`, with the league and type 0).
/// Original: `CONTRACT_MANAGER::trigger_non_promotion_clauses` (0x4cced0, contract_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn trigger_non_promotion_clauses(this: usize, club: usize, league: usize) {
    for c in club_and_b_team(club) {
        if c == 0 {
            continue;
        }
        for k in 0..50 {
            let p = Club(c).squad(k);
            let contract = main_contract_at_club(this, Club(c), p);
            if !contract.is_null() && non_promotion_clause_due(contract) {
                covered!("rx07_1 non-promotion clause");
                contract.set_non_promotion_rc(2); // the triggered clause
                exe::transfer_manager_post_release_clause_activated_news(read_usize(G_TRANSFER_MANAGER), p, league, 0, contract);
            }
        }
    }
}

/// Comparer for `trigger_non_promotion_clauses`: the plan before (each main contract's clause byte, 2 where due), then
/// only the original (the news goes to the clubs and is not posted twice); every byte must match the plan.
pub(crate) unsafe extern "thiscall" fn compare_trigger_non_promotion_clauses(this: usize, club: usize, league: usize) {
    let plan: Vec<(Contract, u8)> = main_contracts_of_club_and_b_team(this, club).into_iter()
        .map(|c| (c, if non_promotion_clause_due(c) { 2 } else { c.non_promotion_rc() })).collect();
    original_fn::<unsafe extern "thiscall" fn(usize, usize, usize)>(IDX_TRIGGER_NON_PROMOTION_CLAUSES)(this, club, league);
    let wrong: Vec<(usize, u8, u8)> = plan.iter().filter(|(c, v)| c.non_promotion_rc() != *v).map(|(c, v)| (c.addr(), *v, c.non_promotion_rc())).collect();
    SCOREBOARD.record(wrong.is_empty(), || format!("trigger_non_promotion_clauses({:x}) {} contracts, (contract, expected, original) {:x?}", club, plan.len(), wrong));
}

/// Rule: a club changing division forgets its pending division clauses. With `clear_numbers`, first every squad member
/// (`club::SQUAD`, 50 slots, a valid id) loses his squad number (`exe::squad_manager_set_squad_number` over
/// `G_SQUAD_MANAGER`, number 0); then, at the club and at its linked B team (a B club stops there), every main contract
/// with that club drops a relegation clause still to trigger (`.relegation_rc()` 1 -> 0) and a non-promotion clause
/// still to trigger (`.non_promotion_rc()` 1 -> 0).
/// Original: `CONTRACT_MANAGER::reset_division_clauses` (0x4cd120, contract_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn reset_division_clauses(this: usize, club: usize, clear_numbers: u32) {
    if club == 0 {
        return;
    }
    if clear_numbers != 0 {
        for k in 0..50 {
            let p = Club(club).squad(k);
            if p != 0 && read_i32(p) < read_i32(G_STAFF_COUNT) {
                covered!("rx07_1 squad number cleared");
                exe::squad_manager_set_squad_number(read_usize(G_SQUAD_MANAGER), p, club, 0);
            }
        }
    }
    for (contract, relegation, non_promotion) in division_clauses_after_reset(this, club) {
        covered!("rx07_1 division clauses reset");
        contract.set_relegation_rc(relegation);
        contract.set_non_promotion_rc(non_promotion);
    }
}

/// Comparer for `reset_division_clauses`: the plan before, then only the original (it clears the squad numbers through
/// the squad manager); each main contract's two clause bytes must match the plan.
pub(crate) unsafe extern "thiscall" fn compare_reset_division_clauses(this: usize, club: usize, clear_numbers: u32) {
    let plan = if club == 0 { Vec::new() } else { division_clauses_after_reset(this, club) };
    original_fn::<unsafe extern "thiscall" fn(usize, usize, u32)>(IDX_RESET_DIVISION_CLAUSES)(this, club, clear_numbers);
    let wrong: Vec<(usize, u8, u8, u8, u8)> = plan.iter().filter(|(c, r, n)| c.relegation_rc() != *r || c.non_promotion_rc() != *n)
        .map(|(c, r, n)| (c.addr(), *r, *n, c.relegation_rc(), c.non_promotion_rc())).collect();
    SCOREBOARD.record(wrong.is_empty(), || format!("reset_division_clauses({:x}, {}) {} contracts, (contract, expected rel/np, original rel/np) {:x?}", club, clear_numbers, plan.len(), wrong));
}

/// The person's main contract (the staff state record's first index) when it is with `club`, else a null contract:
/// a null person, an id past `G_STAFF_COUNT`, no contract index or a contract with another club give none.
pub(crate) unsafe fn main_contract_at_club(this: usize, club: Club, p: usize) -> Contract {
    if p == 0 || read_i32(p) >= read_i32(G_STAFF_COUNT) {
        return Contract(0);
    }
    let i = read_i32(contract_manager_staff_state_record(read_usize(p)));
    if i < 0 {
        return Contract(0);
    }
    let c = Contract((i as usize).wrapping_mul(80).wrapping_add(read_usize(this)));
    if c.is_null() || c.club() != read_usize(club.addr()) {
        return Contract(0);
    }
    c
}

/// The main contracts with the club and with its linked B team (none for a B club), in squad order.
pub(crate) unsafe fn main_contracts_of_club_and_b_team(this: usize, club: usize) -> Vec<Contract> {
    let mut out = Vec::new();
    for c in club_and_b_team(club) {
        if c != 0 {
            for k in 0..50 {
                let contract = main_contract_at_club(this, Club(c), Club(c).squad(k));
                if !contract.is_null() {
                    out.push(contract);
                }
            }
        }
    }
    out
}

/// Whether the non-promotion clause of contract `c` is due: still to trigger (`.non_promotion_rc()` = 1) and the
/// current date at least 45 days after the contract started (the years compared unsigned, then the days signed).
pub(crate) unsafe fn non_promotion_clause_due(c: Contract) -> bool {
    if c.non_promotion_rc() != 1 {
        return false;
    }
    let mut due = [0u32; 2];
    let r = exe::date_add_days(c.addr() + contract::DATE_STARTED, due.as_mut_ptr() as usize, 0x2d);
    let (year, day) = (read_u16(G_CURRENT_DATE + 2), read_i16(G_CURRENT_DATE));
    let (due_year, due_day) = (read_u16(r + 2), read_i16(r));
    year > due_year || (year == due_year && day >= due_day)
}

/// The division clauses each main contract with the club and its B team keeps after the reset: (contract, relegation
/// clause, non-promotion clause), a clause still to trigger (1) going to 0.
pub(crate) unsafe fn division_clauses_after_reset(this: usize, club: usize) -> Vec<(Contract, u8, u8)> {
    let clear = |v: u8| if v == 1 { 0 } else { v };
    main_contracts_of_club_and_b_team(this, club).into_iter().map(|c| (c, clear(c.relegation_rc()), clear(c.non_promotion_rc()))).collect()
}

/// Rule: the staff contracts of a new game. The manager gets an 80-byte contract per person (`G_STAFF_COUNT`, kept at
/// +4; none left: the "Memory Allocation Error" box at line 0xd7 and nothing else) and no contracts in use (+8). For
/// each person, in table order: bit 7 of the staff state record's flags (`staff_state::STATUS_FLAGS`) is cleared; his
/// value (`staff::VALUE`) is worked out (`exe::contract_manager_calc_player_value` with his club, 1, -1, 0); with a
/// club, the club contract end is set (`set_initial_club_contract_end`); with a national team, the national one
/// (`set_initial_national_contract_end`); with a club and a job that takes a contract (`job_takes_initial_contract`), a
/// free contract (`exe::contract_manager_get_free_staff_contract_space`) becomes his main one and is generated
/// (`exe::staff_contract_generate_initial_contract` with his value) and, for a player, the squad number of his player
/// sheet (clamped to 1..50) is kept negated in the contract.
///
/// The original builds a STAFF_CONTRACT on its stack (0x85e410) that nothing reads; the copy leaves it out.
/// Defect of the original: with no contract given to a player (no free space), the squad number goes to address 0x3a
/// (the null contract); the copy does the same.
/// Original: `CONTRACT_MANAGER::initialise_all_staff_contracts` (0x4c7560, contract_manager.cpp, thiscall, ret 0).
pub(crate) unsafe extern "thiscall" fn initialise_all_staff_contracts(this: usize) {
    let count = read_i32(G_STAFF_COUNT);
    write_i32(this + 4, count); // the contract capacity
    let contracts = exe::crt_malloc((count as usize).wrapping_mul(80) as u32);
    write_usize(this, contracts);
    if contracts == 0 {
        award_load_error_box(0x9a8190, 0xd7, 0x9a8134, (0x9a8108, 0x9a7ff8));
        return;
    }
    write_u32(this + 8, 0); // contracts in use
    for id in 0..count.max(0) as usize {
        let state = contract_manager_staff_state_record(id);
        write_u8(state + staff_state::STATUS_FLAGS, read_u8(state + staff_state::STATUS_FLAGS) & 0x7f);
        let s = Staff(read_usize(G_STAFF_TABLE).wrapping_add(id.wrapping_mul(staff::SIZE)));
        s.set_value(exe::contract_manager_calc_player_value(this, s, s.club_job(), 1, -1, 0) as usize);
        if !s.club_job().is_null() {
            set_initial_club_contract_end(s);
        }
        if !s.national_job().is_null() {
            set_initial_national_contract_end(s);
        }
        if s.club_job().is_null() || !job_takes_initial_contract(s.job_for_club()) {
            continue;
        }
        covered!("rx07_2 initial contract");
        let value = s.value();
        let k = exe::contract_manager_get_free_staff_contract_space(this, 1);
        if k >= 0 {
            let person = read_usize(s.addr());
            write_i32(contract_manager_staff_state_record(person), k);
            let c = (k as usize).wrapping_mul(80).wrapping_add(read_usize(this));
            write_usize(c, person);
            exe::staff_contract_generate_initial_contract(c, s, value as u32);
        }
        let sheet = s.player();
        if sheet.is_null() {
            continue;
        }
        let number = read_i8(sheet.addr() + 4).clamp(1, 50); // the player sheet's squad number
        let person = read_i32(s.addr());
        let mut c = 0usize;
        if person < read_i32(G_STAFF_COUNT) {
            let i = read_i32(contract_manager_staff_state_record(person as usize));
            if i >= 0 {
                c = (i as usize).wrapping_mul(80).wrapping_add(read_usize(this));
            }
        }
        write_i8(c + contract::SQUAD_NUMBER, number.wrapping_neg());
    }
}

/// Comparer for `initialise_all_staff_contracts`: only the original (it allocates and draws the contract ends); then
/// every person whose club job takes a contract must have a main contract that names him, and the contract count must
/// not pass the capacity.
pub(crate) unsafe extern "thiscall" fn compare_initialise_all_staff_contracts(this: usize) {
    original_fn::<unsafe extern "thiscall" fn(usize)>(IDX_INITIALISE_ALL_STAFF_CONTRACTS)(this);
    if read_usize(this) == 0 {
        return;
    }
    let mut wrong = Vec::new();
    for id in 0..read_i32(G_STAFF_COUNT).max(0) as usize {
        let s = Staff(read_usize(G_STAFF_TABLE).wrapping_add(id.wrapping_mul(staff::SIZE)));
        if s.club_job().is_null() || !job_takes_initial_contract(s.job_for_club()) {
            continue;
        }
        let i = read_i32(contract_manager_staff_state_record(id));
        if i < 0 || read_usize((i as usize).wrapping_mul(80).wrapping_add(read_usize(this))) != id {
            wrong.push(id);
        }
    }
    let (n, cap) = (read_i32(this + 8), read_i32(this + 4));
    SCOREBOARD.record(wrong.is_empty() && n <= cap, || format!("initialise_all_staff_contracts: {} contracts of {}, people without one {:?}", n, cap, &wrong[..wrong.len().min(20)]));
}

/// Rule: the contract manager of a new or loaded game. It waits for the game CD (`find_game_cd`, the no-CD patch read
/// at 0x4c7097 and 0x4c70d9), clears its 15 fields (the contract, decision and talks arrays with their counts, the
/// two offer lists) and sets the sixteen static contract dates to the current date plus 7, 30, 60, 91, 121, 152, 182,
/// 365, 550, 1095, 7, 30, 42, 60, 70 and 91 days (`CONTRACT_MANAGER_STATIC_DATES`); given a saved game, it loads
/// contract.dat (`FN_CONTRACT_MANAGER_LOAD_FROM_DISK`, the result ignored). Returns this.
/// Original: `CONTRACT_MANAGER::CONTRACT_MANAGER` (0x4c7040, contract_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn new_contract_manager(this: usize, save: usize) -> usize {
    find_game_cd(0x4c7097, 0x4c70d9);
    for field in CONTRACT_MANAGER_CLEARED_FIELDS {
        write_u32(this + field, 0);
    }
    covered!("rx07_3 contract dates");
    for (date, days) in CONTRACT_MANAGER_STATIC_DATES {
        let (mut later, mut scratch) = ([0u32; 2], [0u32; 2]);
        let d = exe::date_add_days(G_CURRENT_DATE, later.as_mut_ptr() as usize, days);
        exe::date_operator_3d(date, scratch.as_mut_ptr() as usize, d);
    }
    if save != 0 {
        covered!("rx07_3 contract manager loaded");
        let load: unsafe extern "thiscall" fn(usize, usize) -> u32 = core::mem::transmute(FN_CONTRACT_MANAGER_LOAD_FROM_DISK);
        load(this, save);
    }
    this
}

/// Comparer for `new_contract_manager`: only the original (it waits for the CD and may read the save); then the
/// sixteen dates must be the current date plus their days and, without a save, the fields cleared.
pub(crate) unsafe extern "thiscall" fn compare_new_contract_manager(this: usize, save: usize) -> usize {
    let r = original_fn::<unsafe extern "thiscall" fn(usize, usize) -> usize>(IDX_NEW_CONTRACT_MANAGER)(this, save);
    let wrong: Vec<usize> = CONTRACT_MANAGER_STATIC_DATES.iter().filter(|&&(date, days)| {
        let mut later = [0u32; 2];
        let d = exe::date_add_days(G_CURRENT_DATE, later.as_mut_ptr() as usize, days);
        read_u32(d) != read_u32(date)
    }).map(|&(date, _)| date).collect();
    let cleared = save != 0 || CONTRACT_MANAGER_CLEARED_FIELDS.iter().all(|&f| read_u32(this + f) == 0);
    SCOREBOARD.record(r == this && wrong.is_empty() && cleared, || format!("new_contract_manager(save {:#x}): dates off {:x?}, fields cleared {}", save, wrong, cleared));
    r
}

/// Rule: a human manager's contract offer to a player is cancelled because his squad has no room: news item 0xbc4 to
/// the club's manager (only a club with a human manager), with the person, his names and the club.
/// Original: `CONTRACT_MANAGER::post_offer_cancelled_no_space_news` (0x4d64e0, contract_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn post_offer_cancelled_no_space_news(_this: usize, person: usize, club: usize) {
    covered!("rx07_7 offer cancelled news");
    post_person_club_news(0xbc4, person, club);
}

/// Comparer for `post_offer_cancelled_no_space_news`: the news goes to the manager's inbox (allocates): only the
/// original runs.
pub(crate) unsafe extern "thiscall" fn compare_post_offer_cancelled_no_space_news(this: usize, person: usize, club: usize) {
    original_fn::<unsafe extern "thiscall" fn(usize, usize, usize)>(IDX_POST_OFFER_CANCELLED_NO_SPACE_NEWS)(this, person, club)
}

/// Rule: a player's proposed trial at a human manager's club is cancelled because the squad has no room: news item
/// 0xbbc to the club's manager (only a club with a human manager), with the person, his names and the club.
/// Original: `CONTRACT_MANAGER::post_trial_cancelled_news` (0x4dade0, contract_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn post_trial_cancelled_news(_this: usize, person: usize, club: usize) {
    covered!("rx07_7 trial cancelled news");
    post_person_club_news(0xbbc, person, club);
}

/// Comparer for `post_trial_cancelled_news`: only the original runs (the news goes to the inbox).
pub(crate) unsafe extern "thiscall" fn compare_post_trial_cancelled_news(this: usize, person: usize, club: usize) {
    original_fn::<unsafe extern "thiscall" fn(usize, usize, usize)>(IDX_POST_TRIAL_CANCELLED_NEWS)(this, person, club)
}

/// Rule: a loan is recalled or ended by `club`: news item 0xfb8 with the person and his names (slots 0 to 3), the club
/// he plays for (slot 4), his main contract's club (slot 5) and `club` (slot 6). It goes to the club on the other side:
/// when `club` is the one he plays for, to his main contract's club; otherwise to the one he plays for. Without a main
/// contract (`main_contract_lookup`, which also keeps it in `G_CONTRACT_LOOKUP_RESULT`), nothing.
/// Original: `CONTRACT_MANAGER::post_loan_recall_news` (0x4db0b0, contract_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn post_loan_recall_news(_this: usize, person: usize, club: usize) {
    let person = Staff(person);
    let main_club = |p: usize| {
        let c = Contract(main_contract_lookup(Staff(p)));
        if c.is_null() { 0 } else { club_at((c.club() as i32) as isize).addr() }
    };
    if person.is_null() {
        write_u32(G_CONTRACT_LOOKUP_RESULT, 0); // the lookup of a null person
        return;
    }
    if main_club(person.addr()) == 0 {
        return;
    }
    covered!("rx07_7 loan recall news");
    let mut local = [0u32; 0x38];
    let n = local.as_mut_ptr() as usize;
    exe::new_newsitem(n, 0xfb8, 0);
    set_news_person_name_slots(n, person.addr());
    let plays_for = person.club_job().addr();
    exe::newsitem_set_slot(n, 4, read_u32(plays_for));
    exe::newsitem_set_slot(n, 5, read_u32(main_club(person.addr())));
    exe::newsitem_set_slot(n, 6, read_u32(club));
    let to = if club == person.club_job().addr() { main_club(person.addr()) } else { person.club_job().addr() };
    exe::news_send_to_club_manager(read_usize(G_NEWS), n, to);
}

/// Comparer for `post_loan_recall_news`: only the original runs (the news goes to the inbox).
pub(crate) unsafe extern "thiscall" fn compare_post_loan_recall_news(this: usize, person: usize, club: usize) {
    original_fn::<unsafe extern "thiscall" fn(usize, usize, usize)>(IDX_POST_LOAN_RECALL_NEWS)(this, person, club)
}

/// Rule: a player seeks assurances about his future: news item 0xbc1 to his contract club's manager, unless he is
/// queued for a free transfer (`exe::transfer_manager_is_queued_for_free_transfer`), has offers
/// (`exe::transfer_manager_get_offers_for_player`) or is offered in an exchange
/// (`exe::transfer_manager_get_exchange_offers_for_player`), or his main contract (`main_contract_lookup`) is of type
/// 5. Slots: 0 the club, 2 to 5 the person and his names, 6 and 7 zero, 8 and 9 the contract's transfer status, 10
/// zero, 11 the person's age. Without a contract: the "Error" box (line 0x2c36).
/// Original: `CONTRACT_MANAGER::post_seeks_assurances_news` (0x4d9840, contract_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn post_seeks_assurances_news(_this: usize, contract: usize) {
    let contract = Contract(contract);
    if contract.is_null() {
        return show_error_at(0x9a8190, 0x2c36);
    }
    let club = club_at(contract.club() as isize);
    let p = staff_at(read_i32(contract.addr()) as isize);
    let tm = read_usize(G_TRANSFER_MANAGER);
    if exe::transfer_manager_is_queued_for_free_transfer(tm, p) != 0 || exe::transfer_manager_get_offers_for_player(tm, p, 0, 0) != 0
        || exe::transfer_manager_get_exchange_offers_for_player(tm, p, 0) != 0 {
        return;
    }
    let main = Contract(main_contract_lookup(p));
    if !main.is_null() && main.contract_type() & 0x3f == 5 {
        return;
    }
    covered!("rx07_8 seeks assurances news");
    let mut local = [0u32; 0x38]; // the local news item (0xe0 bytes)
    let n = local.as_mut_ptr() as usize;
    exe::new_newsitem(n, 0xbc1, 0);
    exe::newsitem_set_slot(n, 0, read_u32(club.addr()));
    set_news_staff_slots(n, p);
    exe::newsitem_set_slot(n, 6, 0);
    exe::newsitem_set_slot(n, 7, 0);
    let status = contract.transfer_status() as i8 as i32 as u32;
    exe::newsitem_set_slot(n, 8, status);
    exe::newsitem_set_slot(n, 9, status);
    exe::newsitem_set_slot(n, 10, 0);
    exe::newsitem_set_slot(n, 11, (p.age() as i8) as i32 as u32);
    exe::news_send_to_club_manager(read_usize(G_NEWS), n, club);
}

/// Comparer for `post_seeks_assurances_news`: only the original runs (the news goes to the inbox).
pub(crate) unsafe extern "thiscall" fn compare_post_seeks_assurances_news(this: usize, contract: usize) {
    original_fn::<unsafe extern "thiscall" fn(usize, usize)>(IDX_POST_SEEKS_ASSURANCES_NEWS)(this, contract)
}

/// Rule: the text of news item 0xbc4 (a contract offer cancelled for lack of squad space). The body: 0x9aa484 with the
/// club's short-name gender twice, its short name and the person's name (mode 1), linked to the club (short name,
/// 0x7d5); the headline: "<name>{} contract offer cancelled" (0x9aa448) with 100 and the name (mode 5). Then the
/// person's link (0x7d7) when the names still match.
/// Original: `CONTRACT_MANAGER::write_offer_cancelled_no_space_news_text` (0x4d65c0, contract_manager.cpp, thiscall,
/// ret 0xc).
pub(crate) unsafe extern "thiscall" fn write_offer_cancelled_no_space_news_text(_this: usize, news: usize, full: u32, out: usize) {
    let fmt = news_text_format();
    let (person, s1, s2, s3, club) = news_person_club_slots(news);
    let mut name = [0u8; 0x12c];
    let np = name.as_ptr() as usize;
    if full != 0 {
        news_text_person_name(s1, s2, s3, &mut name, 1, person);
        let c = club_at(club as i32 as isize);
        let gender = (c.short_gender_name() as i8) as i32;
        fmt(NEWS_TEXT_BUFFER, 0x9aa484, gender, gender, c.addr() + club::SHORT_NAME, np);
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
        exe::text_add_link(out, (c.addr() + club::SHORT_NAME) as *const u8, 0x7d5, c);
    } else {
        news_text_person_name(s1, s2, s3, &mut name, 5, person); // rx07_8: the headline name
        fmt(NEWS_TEXT_BUFFER, 0x9aa448, 100, np); // "<name>{} contract offer cancelled"
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
    }
    covered!("rx07_8 offer cancelled text");
    news_text_link_person(out, &name, person, s1, s2, s3, 0x7d7);
}

/// Comparer for `write_offer_cancelled_no_space_news_text`: the text side by side (`compare_text_writer`).
pub(crate) unsafe extern "thiscall" fn compare_write_offer_cancelled_no_space_news_text(this: usize, news: usize, full: u32, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_WRITE_OFFER_CANCELLED_NO_SPACE_NEWS_TEXT);
    compare_text_writer(out, || o(this, news, full, out), |t| write_offer_cancelled_no_space_news_text(this, news, full, t),
        || format!("write_offer_cancelled_no_space_news_text(news {:#x}, full {})", news, full));
}

/// Rule: the text of news item 0xbbc (a trial cancelled for lack of squad space). The person's name (mode 1). The body:
/// 0x9af07c with 100, the club's gender four times, the name and the club's name twice, linked to the club (name,
/// 0x7d5); the headline: "<name>{} trial cancelled" (0x9af040) with 100 and the name. Then the person's link (0x7d7)
/// when the names still match.
/// Original: `CONTRACT_MANAGER::write_trial_cancelled_news_text` (0x4daec0, contract_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn write_trial_cancelled_news_text(_this: usize, news: usize, full: u32, out: usize) {
    let fmt = news_text_format();
    let (person, s1, s2, s3, club) = news_person_club_slots(news);
    let mut name = [0u8; 0x12c];
    news_text_person_name(s1, s2, s3, &mut name, 1, person);
    let np = name.as_ptr() as usize;
    if full != 0 {
        let c = club_at(club as i32 as isize);
        let gender = c.gender_name() as i32;
        let club_name = c.addr() + club::NAME;
        fmt(NEWS_TEXT_BUFFER, 0x9af07c, 100, gender, gender, gender, gender, np, club_name, club_name);
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
        exe::text_add_link(out, club_name as *const u8, 0x7d5, c);
    } else {
        fmt(NEWS_TEXT_BUFFER, 0x9af040, 100, np); // "<name>{} trial cancelled"
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
    }
    covered!("rx07_8 trial cancelled text");
    news_text_link_person(out, &name, person, s1, s2, s3, 0x7d7);
}

/// Comparer for `write_trial_cancelled_news_text`: the text side by side (`compare_text_writer`).
pub(crate) unsafe extern "thiscall" fn compare_write_trial_cancelled_news_text(this: usize, news: usize, full: u32, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_WRITE_TRIAL_CANCELLED_NEWS_TEXT);
    compare_text_writer(out, || o(this, news, full, out), |t| write_trial_cancelled_news_text(this, news, full, t),
        || format!("write_trial_cancelled_news_text(news {:#x}, full {})", news, full));
}

/// Rule: the text of news item 0xfb8 (a loan recalled or ended): slots 0 the person, 1 to 3 his names, 4 the club he
/// plays for, 5 his main contract's club, 6 the club that ended it; the name in mode 1. The body, when the main club
/// recalls him (slot 6 = slot 5): 0x9af260 with the genders of the main club, of the loan club and of the main club
/// (twice each), the main club's short name, the name, the loan club's and the main club's short names; otherwise
/// 0x9af1b4 with the loan club's gender twice, 0, the main club's gender twice, the loan club's short name, the name
/// and the main club's short name; both clubs linked (short names, the loan club first). The headline: "<name>
/// recalled from loan" (0x9af178) or "<name>{} loan terminated" (0x9af13c, with 100). Then the person's link (0x7d7)
/// when the names still match.
/// Original: `CONTRACT_MANAGER::write_loan_recall_news_text` (0x4db2e0, contract_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn write_loan_recall_news_text(_this: usize, news: usize, full: u32, out: usize) {
    let fmt = news_text_format();
    let slot = |k: u32| exe::newsitem_get_slot(news, k);
    let (person, s1, s2, s3) = (slot(0), slot(1), slot(2), slot(3));
    let loan_club = if full != 0 { slot(4) } else { 0 };
    let (main_club, by) = (slot(5), slot(6));
    let mut name = [0u8; 0x12c];
    news_text_person_name(s1, s2, s3, &mut name, 1, person);
    let np = name.as_ptr() as usize;
    let recalled = by == main_club;
    if full != 0 {
        let (m, l) = (club_at(main_club as i32 as isize), club_at(loan_club as i32 as isize));
        let (gm, gl) = (m.gender_name() as i32, l.gender_name() as i32);
        let (ms, ls) = (m.addr() + club::SHORT_NAME, l.addr() + club::SHORT_NAME);
        if recalled {
            covered!("rx07_9 loan recalled text");
            fmt(NEWS_TEXT_BUFFER, 0x9af260, gm, gm, gl, gl, gm, gm, ms, np, ls, ms);
        } else {
            fmt(NEWS_TEXT_BUFFER, 0x9af1b4, gl, gl, 0, gm, gm, ls, np, ms);
        }
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
        news_text_link_club_field(out, l, club::SHORT_NAME);
        news_text_link_club_field(out, m, club::SHORT_NAME);
    } else {
        if recalled {
            fmt(NEWS_TEXT_BUFFER, 0x9af178, np); // "<name> recalled from loan"
        } else {
            fmt(NEWS_TEXT_BUFFER, 0x9af13c, 100, np); // "<name>{} loan terminated"
        }
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
    }
    news_text_link_person(out, &name, person, s1, s2, s3, 0x7d7);
}

/// Comparer for `write_loan_recall_news_text`: the text side by side (`compare_text_writer`).
pub(crate) unsafe extern "thiscall" fn compare_write_loan_recall_news_text(this: usize, news: usize, full: u32, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_WRITE_LOAN_RECALL_NEWS_TEXT);
    compare_text_writer(out, || o(this, news, full, out), |t| write_loan_recall_news_text(this, news, full, t),
        || format!("write_loan_recall_news_text(news {:#x}, full {})", news, full));
}

/// Rule: the text of news item 0xbbe (a player leaves at the end of his contract under the Bosman ruling): slots 0 his
/// club, 2 the person, 3 to 5 his names, 6 the club he joins (-1 none). The body (name mode 1): with a new club
/// 0x9ab2ec with the club's gender twice, the new club's gender twice, the name and both clubs' names; without one
/// 0x9ab258 with the club's gender twice, the name and its name; his club linked (name) and the new club too. The
/// headline (name mode 5): "<name> to join {}<club>{}" (0x9ab210, the new club's short-name gender twice and short
/// name) or "<name> to leave club" (0x9ab1e4), the new club linked (short name). Then the person's link (0x7d7) when
/// the names still match.
/// Original: `CONTRACT_MANAGER::write_bosman_departure_news_text` (0x4d6ee0, contract_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn write_bosman_departure_news_text(_this: usize, news: usize, full: u32, out: usize) {
    let fmt = news_text_format();
    let slot = |k: u32| exe::newsitem_get_slot(news, k);
    let (club, person, s3, s4, s5, target) = (slot(0), slot(2), slot(3), slot(4), slot(5), slot(6) as i32);
    let mut name = [0u8; 0x12c];
    let np = name.as_ptr() as usize;
    let t = club_at(target as isize);
    if full != 0 {
        news_text_person_name(s3, s4, s5, &mut name, 1, person);
        let c = club_at(club as i32 as isize);
        let g = c.gender_name() as i32;
        if target > -1 {
            covered!("rx07_9 bosman to a new club");
            let gt = t.gender_name() as i32;
            fmt(NEWS_TEXT_BUFFER, 0x9ab2ec, g, g, gt, gt, np, c.addr() + club::NAME, t.addr() + club::NAME);
        } else {
            fmt(NEWS_TEXT_BUFFER, 0x9ab258, g, g, np, c.addr() + club::NAME);
        }
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
        news_text_link_club_field(out, c, club::NAME);
        if target > -1 {
            news_text_link_club_field(out, t, club::NAME);
        }
    } else {
        news_text_person_name(s3, s4, s5, &mut name, 5, person);
        if target > -1 {
            let g = (t.short_gender_name() as i8) as i32;
            fmt(NEWS_TEXT_BUFFER, 0x9ab210, g, g, np, t.addr() + club::SHORT_NAME); // "<name> to join {}<club>{}"
        } else {
            fmt(NEWS_TEXT_BUFFER, 0x9ab1e4, np); // "<name> to leave club"
        }
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
        if target > -1 {
            news_text_link_club_field(out, t, club::SHORT_NAME);
        }
    }
    news_text_link_person(out, &name, person, s3, s4, s5, 0x7d7);
}

/// Comparer for `write_bosman_departure_news_text`: the text side by side (`compare_text_writer`).
pub(crate) unsafe extern "thiscall" fn compare_write_bosman_departure_news_text(this: usize, news: usize, full: u32, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_WRITE_BOSMAN_DEPARTURE_NEWS_TEXT);
    compare_text_writer(out, || o(this, news, full, out), |t| write_bosman_departure_news_text(this, news, full, t),
        || format!("write_bosman_departure_news_text(news {:#x}, full {})", news, full));
}

/// Rule: the text of news item 0xbc0 (a player withdraws his transfer request): slots 0 the club, 2 the person, 3 to 5
/// his names, 6 the reason, 7 whether he was left out. The body (name mode 1), by the reason's low byte: bit 1,
/// 0x9ad794 with the club's gender four times, the name and the club's name twice; bits 0x14 with slot 7 set, 0x9ad6b4;
/// otherwise 0x9ad608 (both with the gender twice, the name and the club's name); the club linked (name). The headline
/// (name mode 5): "<name> happy to stay" (0x9ad5dc). Then the person's link (0x7d7) when the names still match.
/// Original: `CONTRACT_MANAGER::write_transfer_request_withdrawn_news_text` (0x4d95e0, contract_manager.cpp, thiscall,
/// ret 0xc).
pub(crate) unsafe extern "thiscall" fn write_transfer_request_withdrawn_news_text(_this: usize, news: usize, full: u32, out: usize) {
    let fmt = news_text_format();
    let slot = |k: u32| exe::newsitem_get_slot(news, k);
    let (club, person, s3, s4, s5, reason, left_out) = (slot(0), slot(2), slot(3), slot(4), slot(5), slot(6) as u8, slot(7));
    let mut name = [0u8; 0x12c];
    let np = name.as_ptr() as usize;
    if full != 0 {
        news_text_person_name(s3, s4, s5, &mut name, 1, person);
        let c = club_at(club as i32 as isize);
        let g = c.gender_name() as i32;
        let club_name = c.addr() + club::NAME;
        if reason & 1 != 0 {
            covered!("rx07_9 request withdrawn reason 1");
            fmt(NEWS_TEXT_BUFFER, 0x9ad794, g, g, g, g, np, club_name, club_name);
        } else {
            covered!("rx07_9 request withdrawn other reason");
            let template = if reason & 0x14 != 0 && left_out != 0 { 0x9ad6b4 } else { 0x9ad608 };
            fmt(NEWS_TEXT_BUFFER, template, g, g, np, club_name);
        }
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
        news_text_link_club_field(out, c, club::NAME);
    } else {
        news_text_person_name(s3, s4, s5, &mut name, 5, person);
        fmt(NEWS_TEXT_BUFFER, 0x9ad5dc, np); // "<name> happy to stay"
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
    }
    news_text_link_person(out, &name, person, s3, s4, s5, 0x7d7);
}

/// Comparer for `write_transfer_request_withdrawn_news_text`: the text side by side (`compare_text_writer`).
pub(crate) unsafe extern "thiscall" fn compare_write_transfer_request_withdrawn_news_text(this: usize, news: usize, full: u32, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_WRITE_TRANSFER_REQUEST_WITHDRAWN_NEWS_TEXT);
    compare_text_writer(out, || o(this, news, full, out), |t| write_transfer_request_withdrawn_news_text(this, news, full, t),
        || format!("write_transfer_request_withdrawn_news_text(news {:#x}, full {})", news, full));
}

/// Rule: the text of news item 0xbc1 (a player seeks assurances): slots 0 the club, 2 the person, 3 to 5 his names, 6
/// whether there is more to say, 7 his squad role, 8 and 9 the old and new transfer statuses (-1 none), 10 whether
/// to add the closing sentence. The body (name mode 1): "<name> is seeking immediate assurances regarding his future."
/// (0x9ae604); with slot 6 set and a new status (not -1), the role sentence (`assurances_role_text`; a role outside 1
/// to 7 appends the buffer again) and, with slot 10, the closing sentence (new status bit 1: 0x9ada0c; role 1:
/// 0x9ad9e4; roles 2 and 3: 0x9ad8e8; else 0x9ad990), each appended (`exe::text_append_string`); the club linked
/// (name). The headline (name mode 5): "<name> seeks assurances" (0x9ad8b8). Then the person's link (0x7d7) when the
/// names still match.
/// Original: `CONTRACT_MANAGER::write_seeks_assurances_news_text` (0x4d9a90, contract_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn write_seeks_assurances_news_text(_this: usize, news: usize, full: u32, out: usize) {
    let fmt = news_text_format();
    let slot = |k: u32| exe::newsitem_get_slot(news, k);
    let (club, person, s3, s4, s5) = (slot(0), slot(2), slot(3), slot(4), slot(5));
    let (more, role, before, now, closing) = (slot(6), slot(7), slot(8), slot(9), slot(10));
    let _age = slot(11); // read and not used
    let mut name = [0u8; 0x12c];
    let np = name.as_ptr() as usize;
    if full != 0 {
        news_text_person_name(s3, s4, s5, &mut name, 1, person);
        fmt(NEWS_TEXT_BUFFER, 0x9ae604, np); // "<name> is seeking immediate assurances regarding his future."
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
        if more != 0 && now as i32 != -1 {
            covered!("rx07_10 assurances role sentence");
            if let Some(t) = assurances_role_text(before, now, role) {
                fmt(NEWS_TEXT_BUFFER, t);
            }
            exe::text_append_string(out, NEWS_TEXT_BUFFER);
            if closing != 0 {
                let t = if now & 1 != 0 { 0x9ada0c } else if role == 1 { 0x9ad9e4 } else if role == 2 || role == 3 { 0x9ad8e8 } else { 0x9ad990 };
                fmt(NEWS_TEXT_BUFFER, t);
                exe::text_append_string(out, NEWS_TEXT_BUFFER);
            }
        }
        let c = club_at(club as i32 as isize);
        exe::text_add_link(out, (c.addr() + club::NAME) as *const u8, 0x7d5, c);
    } else {
        news_text_person_name(s3, s4, s5, &mut name, 5, person);
        fmt(NEWS_TEXT_BUFFER, 0x9ad8b8, np); // "<name> seeks assurances"
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
    }
    covered!("rx07_10 assurances text");
    news_text_link_person(out, &name, person, s3, s4, s5, 0x7d7);
}

/// Comparer for `write_seeks_assurances_news_text`: the text side by side (`compare_text_writer`).
pub(crate) unsafe extern "thiscall" fn compare_write_seeks_assurances_news_text(this: usize, news: usize, full: u32, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_WRITE_SEEKS_ASSURANCES_NEWS_TEXT);
    compare_text_writer(out, || o(this, news, full, out), |t| write_seeks_assurances_news_text(this, news, full, t),
        || format!("write_seeks_assurances_news_text(news {:#x}, full {})", news, full));
}

/// Rule: the text of news item 0xbc2 (a player or his agent asks for a better contract): slots 0 the club, 2 the
/// person, 3 to 5 his names, 6 the squad status, 7 whether the item is already outdated, 8 to 10 the contract end and
/// wage it named, 11 whether his agent asks. The body: unless slot 7 is set, an outdated item
/// (`new_contract_news_outdated`) gets slot 7 set to 1 in the human manager's inbox (`exe::news_set_item_slot` with
/// the item's id); the name (mode 1) in the template by the status and who asks (`NEW_CONTRACT_TEXTS`), the club
/// linked (name). The headline (name mode 5): "<name> wants new contract" (0x9ae660). Then the person's link (0x7d7)
/// when the names still match.
/// Original: `CONTRACT_MANAGER::write_wants_new_contract_news_text` (0x4da190, contract_manager.cpp, thiscall, ret
/// 0xc).
pub(crate) unsafe extern "thiscall" fn write_wants_new_contract_news_text(this: usize, news: usize, full: u32, out: usize) {
    let fmt = news_text_format();
    let slot = |k: u32| exe::newsitem_get_slot(news, k);
    let (club, person, s3, s4, s5, status) = (slot(0), slot(2), slot(3), slot(4), slot(5), slot(6));
    let outdated = slot(7) as u8;
    let agent = slot(11) as u8;
    let mut name = [0u8; 0x12c];
    let np = name.as_ptr() as usize;
    if full != 0 {
        if outdated == 0 && new_contract_news_outdated(this, news, person, club) {
            covered!("rx07_11 outdated news marked");
            let manager = read_usize(G_SCREEN_RECORDS_MANAGER + 0x300 * read_i16(G_SCREEN_MANAGER_CURRENT_SLOT) as isize as usize);
            exe::news_set_item_slot(read_usize(G_NEWS), manager, read_usize(news + news_item::ID), 7, 1, news as u32); // +0xd6: the item's id
        }
        news_text_person_name(s3, s4, s5, &mut name, 1, person);
        let k = match status { 1 => 0, 2 => 1, 3 => 2, _ => 3 };
        if agent != 0 {
            fmt(NEWS_TEXT_BUFFER, NEW_CONTRACT_TEXTS[1][k], 100, np);
        } else {
            fmt(NEWS_TEXT_BUFFER, NEW_CONTRACT_TEXTS[0][k], np);
        }
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
        let c = club_at(club as i32 as isize);
        exe::text_add_link(out, (c.addr() + club::NAME) as *const u8, 0x7d5, c);
    } else {
        news_text_person_name(s3, s4, s5, &mut name, 5, person);
        fmt(NEWS_TEXT_BUFFER, 0x9ae660, np); // "<name> wants new contract"
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
    }
    covered!("rx07_11 new contract text");
    news_text_link_person(out, &name, person, s3, s4, s5, 0x7d7);
}

/// Comparer for `write_wants_new_contract_news_text`: the text side by side (`compare_text_writer`); the original runs
/// first, so its mark on the inbox item (slot 7, the same value) makes the copy skip it.
pub(crate) unsafe extern "thiscall" fn compare_write_wants_new_contract_news_text(this: usize, news: usize, full: u32, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_WRITE_WANTS_NEW_CONTRACT_NEWS_TEXT);
    compare_text_writer(out, || o(this, news, full, out), |t| write_wants_new_contract_news_text(this, news, full, t),
        || format!("write_wants_new_contract_news_text(news {:#x}, full {})", news, full));
}

/// Whether a person's job at his club (`staff::JOB_FOR_CLUB`) takes a contract when the game is created: 0, 6 to 13
/// and 15 (not 1 to 5 nor 14).
pub(crate) fn job_takes_initial_contract(job: u8) -> bool {
    matches!(job, 0 | 6..=13 | 15)
}

/// The club contract end of person `s` at the start of a new game: an unset one (31/1900) gets day 1 to 28 of the
/// month of the club's season date (`exe::key_nation_club_in_season`) plus 10 days, `1 + utils_random(6)` years after
/// the current year; then any end not past the game start plus 8 weeks moves on by 52 weeks until it is.
pub(crate) unsafe fn set_initial_club_contract_end(s: Staff) {
    let expires = s.addr() + staff::DATE_EXPIRES_CLUB;
    let mut scratch = [0u8; 8];
    if is_unset_database_date(expires) {
        let year = read_u16(G_CURRENT_DATE + 2) as u32;
        let mut season = [0u32; 2];
        exe::date_date_54a110(season.as_mut_ptr() as usize);
        exe::key_nation_club_in_season(s.club_job(), 0, season.as_mut_ptr() as usize);
        let mut later = [0u32; 2];
        let month = exe::date_get_month(exe::date_add_days(season.as_ptr() as usize, later.as_mut_ptr() as usize, 10)) as u32;
        let years = exe::utils_random(6) as u32;
        let day = (exe::utils_random(0x1c) as u8).wrapping_add(1) as i8 as i16 as u32;
        let mut end = [0u16; 4];
        let d = exe::date_date_549f70(&mut end, day, month, years.wrapping_add(year).wrapping_add(1), u32::MAX);
        exe::date_operator_3d(expires, scratch.as_mut_ptr() as usize, d);
    }
    loop {
        let mut limit = [0u8; 8];
        let t = exe::date_add_weeks(G_GAME_START_DATE, &mut limit, 8);
        let (ty, ey) = (read_u16(t + 2), read_u16(expires + 2));
        if !(ty > ey || (ty == ey && read_i16(t) > read_i16(expires))) {
            break;
        }
        covered!("rx07_2 contract end moved a year");
        let mut next = [0u8; 8];
        let n = exe::date_add_weeks(expires, &mut next, 0x34);
        exe::date_operator_3d(expires, scratch.as_mut_ptr() as usize, n);
    }
}

/// The national contract end of person `s` at the start of a new game: an unset one (31/1900) becomes 10 June,
/// `1 + utils_random(5)` years after the current year.
pub(crate) unsafe fn set_initial_national_contract_end(s: Staff) {
    let expires = s.addr() + staff::DATE_EXPIRES_NATION; // the national contract end (TCMDate after staff::DATE_JOINED_NATION)
    if !is_unset_database_date(expires) {
        return;
    }
    let year = read_u16(G_CURRENT_DATE + 2) as u32;
    let years = exe::utils_random(5) as u32;
    let mut end = [0u16; 4];
    let d = exe::date_date_549f70(&mut end, 10, 5, years.wrapping_add(year).wrapping_add(1), u32::MAX);
    let mut scratch = [0u8; 8];
    exe::date_operator_3d(expires, scratch.as_mut_ptr() as usize, d);
}

/// Slots 0 to 3 of a contract news item: the person's id and the ids of his first, second and common names.
pub(crate) unsafe fn set_news_person_name_slots(n: usize, person: usize) {
    let person = Staff(person);
    exe::newsitem_set_slot(n, 0, read_u32(person.addr()));
    exe::newsitem_set_slot(n, 1, read_u32(person.first_name() + names::ID));
    exe::newsitem_set_slot(n, 2, read_u32(person.second_name() + names::ID));
    exe::newsitem_set_slot(n, 3, read_u32(person.common_name() + names::ID));
}

/// News item `kind` of a person and a club with a human manager (`exe::news_club_has_human_manager`), sent to that
/// club's manager: the person and his names (slots 0 to 3) and the club (slot 4).
pub(crate) unsafe fn post_person_club_news(kind: u32, person: usize, club: usize) {
    if exe::news_club_has_human_manager(read_usize(G_NEWS), club) == 0 {
        return;
    }
    let mut local = [0u32; 0x38]; // the local news item (0xe0 bytes)
    let n = local.as_mut_ptr() as usize;
    exe::new_newsitem(n, kind, 0);
    set_news_person_name_slots(n, person);
    exe::newsitem_set_slot(n, 4, read_u32(club));
    exe::news_send_to_club_manager(read_usize(G_NEWS), n, club);
}

/// The person and the club of a news item with the person in slot 0, his names in slots 1 to 3 and the club in slot 4:
/// (person id, first, second, common, club id).
pub(crate) unsafe fn news_person_club_slots(news: usize) -> (u32, u32, u32, u32, u32) {
    let slot = |k: u32| exe::newsitem_get_slot(news, k);
    (slot(0), slot(1), slot(2), slot(3), slot(4))
}

/// Links a club's name at `field` (`club::NAME` or `club::SHORT_NAME`) to the club (`exe::text_add_link`, 0x7d5).
pub(crate) unsafe fn news_text_link_club_field(out: usize, c: Club, field: usize) {
    exe::text_add_link(out, (c.addr() + field) as *const u8, 0x7d5, c);
}

/// The template of the role sentence: by the transfer statuses (old `before`, new `now`) and the role 1 to 7; `None`
/// for any other role (the buffer then keeps the previous sentence).
pub(crate) fn assurances_role_text(before: u32, now: u32, role: u32) -> Option<usize> {
    let k = role.wrapping_sub(1) as usize;
    if k > 6 {
        return None;
    }
    let table = if before == now {
        &ASSURANCES_ROLE_TEXTS
    } else if now & 2 != 0 {
        &ASSURANCES_STATUS_TEXTS[0]
    } else if now & 1 != 0 {
        &ASSURANCES_STATUS_TEXTS[1]
    } else if before & 1 != 0 {
        &ASSURANCES_STATUS_TEXTS[2]
    } else if before & 2 != 0 {
        &ASSURANCES_STATUS_TEXTS[3]
    } else {
        &ASSURANCES_ROLE_TEXTS
    };
    Some(table[k])
}

/// Whether the inbox item of news `news` (the same item, the contract terms in slots 8 to 10) must be marked as no
/// longer current: the person's main contract no longer has the wage (slot 10) and end date (slots 8 day, 9 year) the
/// news named, or it does and the club (slot 0) has an offer for him (`contract_manager_fields::CONTRACT_OFFERS`,
/// walked with the list cursor). With no offer list, nothing.
pub(crate) unsafe fn new_contract_news_outdated(this: usize, news: usize, person: u32, club: u32) -> bool {
    let slot = |k: u32| exe::newsitem_get_slot(news, k);
    let mut end = [0u32; 2];
    let (year, day) = (slot(9), slot(8));
    exe::new_date(end.as_mut_ptr() as usize, day, year);
    let wage = slot(10);
    let s = read_usize(G_STAFF_TABLE).wrapping_add((person as usize).wrapping_mul(staff::SIZE));
    let id = if s == 0 { -1 } else { read_i32(s) };
    let mut c = 0usize;
    if s != 0 && id < read_i32(G_STAFF_COUNT) {
        let i = read_i32(contract_manager_staff_state_record(id as usize));
        if i >= 0 {
            c = (i as usize).wrapping_mul(80).wrapping_add(read_usize(read_usize(G_CONTRACT_MANAGER)));
        }
    }
    let end_day = read_u16(end.as_ptr() as usize);
    let end_year = read_u16(end.as_ptr() as usize + 2);
    if c == 0 || read_u32(c + contract::WAGE) != wage || read_u16(c + contract::CONTRACT_EXPIRES_YEAR) != end_year
        || read_u16(c + contract::CONTRACT_EXPIRES) != end_day {
        return true;
    }
    let list = read_usize(this + contract_manager_fields::CONTRACT_OFFERS);
    if list == 0 {
        return false;
    }
    write_usize(list + llist::CURSOR, read_usize(list + llist::HEAD));
    let mut e = exe::llist_get_next(list);
    while e != 0 {
        if read_i32(e) == id && read_u32(e + contract_offer::CLUB_ID) == club {
            return true;
        }
        e = exe::llist_get_next(list);
    }
    false
}

/// The unset date of the database (day 31 of 1900), checked year first, as the original compares with
/// `Date::Date(0x1f, 0x76c)`.
pub(crate) unsafe fn is_unset_database_date(date: usize) -> bool {
    read_u16(date + 2) == 0x76c && read_i16(date) == 0x1f
}

/// The sixteen static contract dates the constructor sets, in its order: (global, days after the current date).
pub(crate) const CONTRACT_MANAGER_STATIC_DATES: [(usize, u32); 16] = [
    (G_CONTRACT_DATE_PLUS_7_DAYS, 7),
    (G_CONTRACT_DATE_PLUS_30_DAYS, 0x1e),
    (G_CONTRACT_DATE_PLUS_60_DAYS, 0x3c),
    (G_CONTRACT_DATE_PLUS_91_DAYS, 0x5b),
    (G_CONTRACT_DATE_PLUS_121_DAYS, 0x79),
    (G_CONTRACT_DATE_PLUS_152_DAYS, 0x98),
    (G_CONTRACT_DATE_PLUS_182_DAYS, 0xb6),
    (G_CONTRACT_DATE_PLUS_365_DAYS, 0x16d),
    (contract_day_globals::PLUS_550_DAYS, 0x226),
    (contract_day_globals::PLUS_1095_DAYS, 0x447),
    (contract_day_globals::RULE_PLUS_7_DAYS, 7),
    (contract_day_globals::RULE_PLUS_30_DAYS, 0x1e),
    (contract_day_globals::RULE_PLUS_42_DAYS, 0x2a),
    (contract_day_globals::RULE_PLUS_60_DAYS, 0x3c),
    (contract_day_globals::RULE_PLUS_70_DAYS, 0x46),
    (contract_day_globals::RULE_PLUS_91_DAYS, 0x5b), // rx07_3: the last rule date
];

/// `CONTRACT_MANAGER::load_from_disk` thiscall(this, save) ret 4 -> 1 loaded, 0 failed.
pub(crate) const FN_CONTRACT_MANAGER_LOAD_FROM_DISK: usize = 0x4db5c0;

/// The 15 dwords of a contract manager (0x3c bytes) the constructor clears, in its order.
pub(crate) const CONTRACT_MANAGER_CLEARED_FIELDS: [usize; 15] = [0, 8, 4, 0x20, 0x24, 0x28, 0x2c, 0x30, 0xc, 0x14, 0x10, 0x18, 0x1c, 0x34, 0x38];

/// The sentence on the player's squad role in the seeks-assurances news, by the role (slot 7, 1 to 7): when the two
/// transfer statuses (slots 8 and 9) are the same or none of their bits below applies.
pub(crate) const ASSURANCES_ROLE_TEXTS: [usize; 7] = [0x9adbd8, 0x9adb9c, 0x9adb58, 0x9adb24, 0x9adad8, 0x9ada90, 0x9ada5c];

/// The same sentence when the new status (slot 9) has bit 2, bit 1, or the old status (slot 8) has bit 1, bit 2.
pub(crate) const ASSURANCES_STATUS_TEXTS: [[usize; 7]; 4] = [
    [0x9ae5c0, 0x9ae568, 0x9ae508, 0x9ae4b8, 0x9ae450, 0x9ae3ec, 0x9ae39c],
    [0x9ae358, 0x9ae2fc, 0x9ae29c, 0x9ae248, 0x9ae1dc, 0x9ae174, 0x9ae120],
    [0x9ae0d4, 0x9ae074, 0x9ae00c, 0x9adfb4, 0x9adf44, 0x9aded8, 0x9ade80],
    [0x9ade38, 0x9adddc, 0x9add78, 0x9add24, 0x9adcb8, 0x9adc50, 0x9adc00],
];

/// The body templates of the wants-new-contract news by the squad status (slot 6: 1, 2, 3, any other), when he asks
/// himself (slot 11 clear; the name only) and when his agent asks (slot 11 set; 100 and the name).
pub(crate) const NEW_CONTRACT_TEXTS: [[usize; 4]; 2] = [
    [0x9ae690, 0x9ae740, 0x9ae7f4, 0x9ae8a8],
    [0x9ae934, 0x9aea00, 0x9aead0, 0x9aeba0],
];

/// Writes the headline or the body of the news that a player is put on the transfer list, with his reasons, the fee
/// and the interested clubs.
///
/// `write_transfer_listed_news_text(news, full, out)`: the club of slot 0, the player of slot 1 (names from slots 2-4)
/// and the manager of slot 5 (names from slots 6-8), each named in 120 bytes in modes 1 and 5; the grievance flags of
/// slot 9, the squad status of slot 10, the position of slot 11 (`exe::formation_get_position_name`, 120 bytes; its
/// gender), a draw of slot 12, the fee of slot 13 (`news_text_money` of the fourth place), the interested clubs
/// (`transfer_listed_clubs`) and the "off the list" flag after them (0 when the manager put him up for sale).
/// The body, with the reasons (`transfer_listed_reasons`, only off the list) joined into 1024 bytes ("gave the reason
/// that he ...", "said that he ... and ...", "said he ..., ... and ...", "indicated that he <reason p%2> and <reason
/// 2+p%2>", or for five one of three phrases by the fee % 3):
/// - draw 0: "<club>'s <position> <name> has been ..." by the squad status (1: "sensationally put up for sale ...")
///   and the flag (0x9aba1c / 0x9abae8 / 0x9ab864 / 0x9ab930), or with the reasons (0x9abd20 / 0x9abbcc); then one
///   club "The news has already alerted the attention of <club>..." (0x9ab7c4), two or three "A projected fee of
///   around <fee> is unlikely to deter ..." (0x9ab6fc / 0x9ab618), otherwise by the fee % 6 "However, <name> will not
///   be allowed to leave for less than <fee>." (0x9ab550) or "<manager> is willing to do business at around <fee>."
///   (0x9ab5b8), appended;
/// - otherwise, with clubs and an odd fee − flags: "<club 1> are ready to spend around <fee> on ..." (0x9ac54c /
///   0x9ac674 by the flag); else "<club> boss <manager> has made his <position> <name> available ..." (0x9ac470, the
///   flag 0), "... has slapped a <fee> price tag on ..." (0x9ac368, squad status 1), "... has agreed to let <name> go
///   on the transfer list at his own request ..." (0x9abf7c without flags, 0x9ac09c with them, 0x9ac1e4 with reasons),
///   then one club "The news will be of interest to <club>..." (0x9abef4) or more "The likes of <club> and <club>..."
///   (0x9abe6c), appended.
/// The headline by ((flags / 5 + draw) × player) % 4 (signed): 0 "<name> put up for sale" (0x9ab3ec, flag 0 and player
/// % 20 > 5) or "<name> on the move" (0x9ab3c0); 1 "<name> set to leave <club>" (0x9ab41c); 2 "<manager> puts <name> on
/// transfer list" (0x9ab46c, flag 0) or "<manager> grants <name>'s transfer request" (0x9ab4c0); 3 "Unhappy <name>
/// transfer listed" (0x9ab518). The links: the club (long name), the player's two names, the manager and each
/// interested club (long and short names).
/// Original: `CONTRACT_MANAGER::write_transfer_listed_news_text` (0x4d7770, contract_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn write_transfer_listed_news_text(_this: usize, news: usize, full: u32, out: usize) {
    let slot = |k: u32| exe::newsitem_get_slot(news, k);
    let fmt = news_text_format();
    let (s0, person, ids) = (slot(0), slot(1), (slot(2), slot(3), slot(4)));
    let (manager, manager_ids) = (slot(5), (slot(6), slot(7), slot(8)));
    let (flags, squad) = (slot(9), slot(10) as i32);
    let mut position = [0u8; 0x78];
    let pp = position.as_mut_ptr() as usize;
    let gp = exe::write_position_name(slot(11), pp, 0x78, 1) as i8 as i32; // write_position_name (0x5461b0), as the original
    let (draw, fee, count) = (slot(12) as i32, slot(13), slot(14) as i32);
    let (places, off_list) = transfer_listed_clubs(news, fee, count);
    let (mut name1, mut name5, mut boss1, mut boss5) = ([0u8; 0x78], [0u8; 0x78], [0u8; 0x78], [0u8; 0x78]);
    news_text_name_n(ids, &mut name1, 1, person);
    news_text_name_n(ids, &mut name5, 5, person);
    news_text_name_n(manager_ids, &mut boss1, 1, manager);
    news_text_name_n(manager_ids, &mut boss5, 5, manager);
    let (n1, n5, b1, b5) = (name1.as_ptr() as usize, name5.as_ptr() as usize, boss1.as_ptr() as usize, boss5.as_ptr() as usize);
    let mut money = [0u8; 0x34];
    news_text_money(places[3] as u32, &mut money);
    let mp = money.as_ptr() as usize;
    let club = club_at(s0 as i32 as isize);
    let (cl, gc) = (club.addr() + club::NAME, club.gender_name() as i32);
    let interested = |k: usize| (places[k] + club::SHORT_NAME, read_i8(places[k] + club::SHORT_GENDER_NAME) as i32);
    let remainder = places[3] as i32;
    if full == 0 {
        let v = ((flags as i32 / 5).wrapping_add(draw)).wrapping_mul(person as i32) % 4;
        match v {
            0 => {
                let t = if off_list == 0 && person as i32 % 0x14 > 5 { 0x9ab3ec } else { 0x9ab3c0 }; // "put up for sale" / "on the move"
                fmt(NEWS_TEXT_BUFFER, t, n5)
            }
            1 => fmt(NEWS_TEXT_BUFFER, 0x9ab41c, gc, gc, n5, cl), // "<name> set to leave <club>"
            2 if off_list == 0 => fmt(NEWS_TEXT_BUFFER, 0x9ab46c, b5, n5), // "<manager> puts <name> on transfer list"
            2 => fmt(NEWS_TEXT_BUFFER, 0x9ab4c0, 0x64, b5, n5), // "<manager> grants <name>'s transfer request"
            _ => fmt(NEWS_TEXT_BUFFER, 0x9ab518, n5), // "Unhappy <name> transfer listed"
        };
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
    } else {
        let mut reasons = LeaveReasons::new();
        let mut said = [0u8; 0x400];
        let sp = said.as_mut_ptr() as usize;
        if off_list != 0 {
            reasons = transfer_listed_reasons(flags, person, count, club);
            let k = (person as i32 % 2) as usize;
            match reasons.count {
                1 => fmt(sp, 0x9ac914, reasons.at(0)), // "gave the reason that he <1>"
                2 => fmt(sp, 0x9ac8e0, reasons.at(0), reasons.at(1)), // "said that he <1> and <2>"
                3 => fmt(sp, 0x9ac8a0, reasons.at(0), reasons.at(1), reasons.at(2)), // "said he <1>, <2> and <3>"
                4 => fmt(sp, 0x9ac868, reasons.at(k), reasons.at(2 + k)), // "indicated that he <1> and <2>"
                5 => fmt(sp, [0x9ac778, 0x9ac7c4, 0x9ac810][match remainder % 3 { 0 => 0, 1 => 1, _ => 2 }]), // five reasons
                _ => 0,
            };
        }
        if draw == 0 {
            if reasons.count == 0 {
                let t = match (squad == 1, off_list != 0) {
                    (true, false) => 0x9aba1c, // "... sensationally put up for sale by boss <manager> today."
                    (true, true) => 0x9abae8, // "... after showdown talks with boss <manager> today."
                    (false, false) => 0x9ab864, // "... made available for transfer by his manager <manager>."
                    (false, true) => 0x9ab930, // "... at his own request after a meeting with manager <manager>."
                };
                fmt(NEWS_TEXT_BUFFER, t, gc, gc, gp, gp, cl, pp, n1, b1);
            } else {
                covered!("rxs1_6 transfer listed with the player's reasons");
                let t = if squad == 1 { 0x9abd20 } else { 0x9abbcc };
                fmt(NEWS_TEXT_BUFFER, t, gc, gc, gp, gp, cl, pp, n1, b1, n5, sp); // rxs1_6: listed with reasons
            }
            exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
            match count {
                1 => {
                    let (c0, g0) = interested(0);
                    fmt(NEWS_TEXT_BUFFER, 0x9ab7c4, g0, g0, c0, mp); // "The news has already alerted ..."
                }
                2 => {
                    let ((c0, g0), (c1, g1)) = (interested(0), interested(1));
                    fmt(NEWS_TEXT_BUFFER, 0x9ab6fc, g0, g0, g1, g1, mp, c0, c1); // "A projected fee ... the likes of ..."
                }
                3 => {
                    let ((c0, g0), (c1, g1), (c2, g2)) = (interested(0), interested(1), interested(2));
                    fmt(NEWS_TEXT_BUFFER, 0x9ab618, g0, g0, g1, g1, g2, g2, mp, c0, c1, c2);
                }
                _ if remainder % 6 < 3 => {
                    fmt(NEWS_TEXT_BUFFER, 0x9ab550, n5, mp); // "However, <name> will not be allowed ..."
                }
                _ => {
                    fmt(NEWS_TEXT_BUFFER, 0x9ab5b8, b5, mp); // "<manager> is willing to do business ..."
                }
            }
            news_text_append(out, NEWS_TEXT_BUFFER);
        } else if count != 0 && (remainder.wrapping_sub(flags as i32)) % 2 != 0 {
            let (c0, g0) = interested(0);
            if off_list == 0 {
                fmt(NEWS_TEXT_BUFFER, 0x9ac54c, g0, g0, gc, gc, gp, gp, c0, mp, n1, cl, pp, b1); // "<club> are ready to spend ..."
            } else {
                fmt(NEWS_TEXT_BUFFER, 0x9ac674, g0, g0, gc, gc, gp, gp, c0, mp, cl, pp, n1);
            }
            exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
        } else {
            if off_list == 0 {
                fmt(NEWS_TEXT_BUFFER, 0x9ac470, gc, gc, gp, gp, cl, b1, pp, n1, mp); // "... made his <position> <name> available ..."
            } else if squad == 1 {
                fmt(NEWS_TEXT_BUFFER, 0x9ac368, gc, gc, gp, gp, cl, b1, mp, n1, pp); // "... slapped a <fee> price tag ..."
            } else if reasons.count == 0 {
                if flags == 0 {
                    fmt(NEWS_TEXT_BUFFER, 0x9abf7c, gc, gc, 0x64, cl, b1, n1, b5, mp); // "... agreed to let <name> go ..."
                } else {
                    fmt(NEWS_TEXT_BUFFER, 0x9ac09c, gc, gc, 0x64, gp, gp, cl, b1, n1, b5, mp, pp);
                }
            } else {
                fmt(NEWS_TEXT_BUFFER, 0x9ac1e4, gc, gc, 0x64, cl, b1, n1, b5, mp, sp); // "... who at a press conference <reasons>."
            }
            exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
            if count == 1 {
                let (c0, g0) = interested(0);
                fmt(NEWS_TEXT_BUFFER, 0x9abef4, g0, g0, c0, n5); // "The news will be of interest to <club>..."
                news_text_append(out, NEWS_TEXT_BUFFER);
            } else if count > 1 {
                let ((c0, g0), (c1, g1)) = (interested(0), interested(1));
                fmt(NEWS_TEXT_BUFFER, 0x9abe6c, g0, g0, g1, g1, c0, c1); // "The likes of <club> and <club> ..."
                news_text_append(out, NEWS_TEXT_BUFFER);
            }
        }
    }
    news_text_link_club_field(out, club, club::NAME);
    let p = staff_at(person as i32 as isize);
    if exe::database_staff_matches_names(p, ids.0, ids.1, ids.2, 0usize) != 0 {
        exe::text_add_link(out, n1 as *const u8, 0x7d7, p);
        exe::text_add_link(out, n5 as *const u8, 0x7d7, p);
    }
    news_text_link_name_n(out, &boss1, manager, manager_ids);
    // at most the four places: the poster names three clubs at most
    for &c in places.iter().take(count.clamp(0, 4) as usize) {
        news_text_link_club_field(out, Club(c), club::NAME);
        news_text_link_club_field(out, Club(c), club::SHORT_NAME);
    }
}

/// Comparer for `write_transfer_listed_news_text`: the text side by side (`compare_text_writer`).
pub(crate) unsafe extern "thiscall" fn compare_write_transfer_listed_news_text(this: usize, news: usize, full: u32, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_WRITE_TRANSFER_LISTED_NEWS_TEXT);
    compare_text_writer(out, || o(this, news, full, out), |t| write_transfer_listed_news_text(this, news, full, t), || format!("write_transfer_listed_news_text(news {:#x}, full {})", news, full));
}

/// Writes the headline or the body of the news that a player or his agent requests a transfer, with his reasons and
/// the answer.
///
/// `write_transfer_request_news_text(news, full, out)`: the club of slot 0, the player of slot 2 (names from slots 3-5
/// into 300 bytes; mode 1 in the body, 5 in the headline), the answer of slots 7 (answered) and 8 (1 granted). The
/// headline: "<name> requests move" (0x9acb34) and the person's link (0x7d7). The body: the reasons
/// (`transfer_request_reasons` with the flags of slot 6, the agent of slot 9, the nation of slot 10, the flag of slot
/// 11 and slot 12) joined into 1024 bytes ("<1>", "<1> and <2>", "<1>, <2> and <3>", "said that amongst other things,
/// he <reason p%2> and <reason 2+p%2>", or for five "claimed that he would do anything to get away ..."). None: "<name>
/// is unhappy at <club> and has requested a transfer." (0x9acba4). More reasons than player % 3 + 2: "A furious <name>
/// has demanded a transfer from <club>. He <reasons>." (0x9ace88) without the agent or when (flags − player) % 3 = 0,
/// otherwise the agent "has demanded ... immediately" (0x9ad020 with the reasons up to three, 0x9acf20 "several very
/// good reasons"). Otherwise "<name> has requested to leave <club>. He <reasons>." (0x9acc1c) without the agent or when
/// (flags − player) % 3 ≠ 0, otherwise the agent "has requested ..." (0x9acdb0 up to three, 0x9acca4). The club's long
/// name and gender; with an answer, "The request has been granted." (0x9acb84) or "... turned down." (0x9acb60) is
/// appended. Then the links to the club (long name) and the person.
/// Original: `CONTRACT_MANAGER::write_transfer_request_news_text` (0x4d8990, contract_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn write_transfer_request_news_text(_this: usize, news: usize, full: u32, out: usize) {
    let slot = |k: u32| exe::newsitem_get_slot(news, k);
    let fmt = news_text_format();
    let (s0, person, ids) = (slot(0), slot(2), (slot(3), slot(4), slot(5)));
    let (flags, answered, granted, agent) = (slot(6), slot(7), slot(8) as i32, slot(9) as u8 != 0);
    let (nation_id, ending, extra) = (slot(10), slot(11) as u8 != 0, slot(12));
    let mut name = [0u8; 0x12c];
    let np = name.as_ptr() as usize;
    if full == 0 {
        news_text_name_n(ids, &mut name, 5, person);
        fmt(NEWS_TEXT_BUFFER, 0x9acb34, np); // "<name> requests move"
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
        news_text_link_name_n(out, &name, person, ids);
        return;
    }
    let club = club_at(s0 as i32 as isize);
    let reasons = transfer_request_reasons(flags, agent, club, ending, nation_id, extra);
    let mut said = [0u8; 0x400];
    let sp = said.as_mut_ptr() as usize;
    let k = (person as i32 % 2) as usize;
    match reasons.count {
        1 => {
            let crt_format: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_CRT_SPRINTF);
            crt_format(sp, 0x991944, reasons.at(0)); // "%s"
        }
        2 => {
            fmt(sp, 0x9a9f28, reasons.at(0), reasons.at(1)); // "<1> and <2>"
        }
        3 => {
            fmt(sp, 0x9ad1a0, reasons.at(0), reasons.at(1), reasons.at(2)); // "<1>, <2> and <3>"
        }
        4 => {
            fmt(sp, 0x9ad158, reasons.at(k), reasons.at(2 + k)); // "said that amongst other things, he <1> and <2>"
        }
        5 => {
            fmt(sp, 0x9ad100); // "claimed that he would do anything to get away ..."
        }
        _ => {}
    }
    let mut name5 = [0u8; 0x12c];
    news_text_name_n(ids, &mut name, 1, person);
    news_text_name_n(ids, &mut name5, 5, person);
    let n5 = name5.as_ptr() as usize;
    let (cl, gc) = (club.addr() + club::NAME, club.gender_name() as i32);
    let n = reasons.count as i32;
    let plain = !agent || (flags.wrapping_sub(person) as i32) % 3 == 0;
    if n == 0 {
        fmt(NEWS_TEXT_BUFFER, 0x9acba4, gc, gc, np, cl); // "<name> is unhappy at <club> and has requested a transfer."
    } else if person as i32 % 3 + 2 < n {
        if plain {
            fmt(NEWS_TEXT_BUFFER, 0x9ace88, gc, gc, np, cl, sp); // "A furious <name> has demanded a transfer ..."
        } else if n < 4 {
            fmt(NEWS_TEXT_BUFFER, 0x9ad020, 0x64, gc, gc, np, cl, n5, sp); // the agent has demanded, with the reasons
        } else {
            fmt(NEWS_TEXT_BUFFER, 0x9acf20, 0x64, gc, gc, np, cl, n5); // the agent: "several very good reasons"
        }
    } else if !agent || (flags.wrapping_sub(person) as i32) % 3 != 0 {
        covered!("rxs1_6 transfer request with the player's reasons");
        fmt(NEWS_TEXT_BUFFER, 0x9acc1c, gc, gc, np, cl, sp); // rxs1_6: requested to leave
    } else if n < 4 {
        fmt(NEWS_TEXT_BUFFER, 0x9acdb0, 0x64, gc, gc, np, cl, n5, sp); // the agent has requested, with the reasons
    } else {
        fmt(NEWS_TEXT_BUFFER, 0x9acca4, 0x64, gc, gc, np, cl, n5); // the agent: "unhappy ... for several reasons"
    }
    exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
    if answered != 0 {
        fmt(NEWS_TEXT_BUFFER, if granted == 1 { 0x9acb84 } else { 0x9acb60 }); // "The request has been granted / turned down."
        news_text_append(out, NEWS_TEXT_BUFFER);
    }
    news_text_link_club_field(out, club, club::NAME);
    news_text_link_name_n(out, &name, person, ids);
}

/// Comparer for `write_transfer_request_news_text`: the text side by side (`compare_text_writer`).
pub(crate) unsafe extern "thiscall" fn compare_write_transfer_request_news_text(this: usize, news: usize, full: u32, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_WRITE_TRANSFER_REQUEST_NEWS_TEXT);
    compare_text_writer(out, || o(this, news, full, out), |t| write_transfer_request_news_text(this, news, full, t), || format!("write_transfer_request_news_text(news {:#x}, full {})", news, full));
}

/// The reasons of the transfer listed news from the contract's grievance flags (`flags`), up to five: 1 "wants to move
/// to a bigger club"; 2 "is unhappy that his pay demands have not been met" (with 0x1000000) or "is unhappy with his
/// current contract"; 0x100 "feels he needs a new challenge in his career"; 0x10 one of three first team phrases by
/// the person's id `person` and the count of interested clubs `count` (signed remainders: person % 3 = count % 3
/// "wants regular...", person % 3 = count % 2 "needs to be playing regular...", otherwise "requires guaranteed...");
/// 0x20 "has found it impossible to adapt to life in <the club's nation>" (with a nation); 0x4000 "believes that he
/// should have been given a more important role in the team"; 0x20000 "wants return to <his nation>" (the person's
/// `.nation()`, short name).
pub(crate) unsafe fn transfer_listed_reasons(flags: u32, person: u32, count: i32, club: Club) -> LeaveReasons {
    let mut r = LeaveReasons::new();
    if flags & 1 != 0 {
        r.add(0x9acb14, &[]); // "wants to move to a bigger club"
    }
    if flags & 2 != 0 {
        r.add(if flags & 0x1000000 == 0 { 0x9acab8 } else { 0x9acae0 }, &[]); // "is unhappy with his current contract" / pay demands
    }
    if r.count < 5 && flags & 0x100 != 0 {
        r.add(0x9aca88, &[]); // "feels he needs a new challenge in his career"
    }
    if r.count < 5 && flags & 0x10 != 0 {
        let p = person as i32 % 3;
        r.add(if p == count % 3 { 0x9aca64 } else if p == count % 2 { 0x9aca34 } else { 0x9aca0c }, &[]); // first team football
    }
    if r.count < 5 && flags & 0x20 != 0 {
        let nation = club.nation();
        if !nation.is_null() {
            let g = (nation.gender_name() as i8) as i32 as usize;
            r.add(0x9ac9c0, &[g, g, nation.addr() + 4]); // "has found it impossible to adapt to life in <nation>"
        }
    }
    if r.count < 5 && flags & 0x4000 != 0 {
        r.add(0x9ac974, &[]); // "believes that he should have been given a more important role in the team"
    }
    if r.count < 5 && flags & 0x20000 != 0 {
        let home = staff_at(person as i32 as isize).nation();
        let g = (home.short_gender_name() as i8) as i32 as usize;
        r.add(0x9ac93c, &[g, g, home.addr() + nation::SHORT_NAME]); // "wants return to <home nation>"
    }
    r
}

/// The interested clubs of the transfer listed news (slot 14 the count, from slot 15 the ids) in the original's four
/// places, the fourth holding the fee of slot 13 unless a fourth club overwrites it; the slot after the clubs (the
/// "off the list" flag).
///
/// Defect of the original: the clubs go into an array of three followed by the fee, so a fourth club replaces the fee
/// (the money, the reasons and the remainders below then use the club's address) and more clubs write over other
/// locals. The poster names at most three, so it never happens; the copy keeps four places and ignores the rest.
pub(crate) unsafe fn transfer_listed_clubs(news: usize, fee: u32, count: i32) -> ([usize; 4], u32) {
    let mut places = [0usize, 0, 0, fee as usize];
    let mut k = 0;
    while k < count {
        let c = club_at(exe::newsitem_get_slot(news, 0xf + k as u32) as i32 as isize);
        if k < 4 {
            places[k as usize] = c.addr();
        }
        k += 1;
    }
    let after = if count > 0 { 0xf + count as u32 } else { 0xf };
    (places, exe::newsitem_get_slot(news, after))
}

/// The reasons of the transfer request news from the contract's grievance flags (`flags`), up to five, in the original's
/// order: 1 bigger club; 2 the agent's better contract (`agent`) or the contract / pay demands; 4 left out; 0x100 new
/// challenge; 8 a different manager; 0x10 regular first team football; 0x20000000 a more ambitious club (only at a club
/// with `.reputation()` below 6750); 0x20 impossible to adapt to life in the club's nation; 0x40 personal reasons; 0x80
/// allowed to talk to clubs; 0x200 treated unfairly; 0x4000 a more important role; 0x400 players not respected; 0x800
/// dislikes a teammate; 0x2000 your style of management; 0x800 again the assistant manager; 0x20000 homesick, or
/// "wants to end his career in <nation>" (with `ending` and a nation id ≠ −1: the nation's short name); 0x400000 the
/// club's finances; 0x2000000 his strongest position; 0x4000000 more than a bit part; 0x200000 more loyalty; 0x40000
/// without 1 the media spotlight; 0x80 of `extra` a manager who listens.
///
/// Defect of the original: "dislikes the assistant manager" tests the teammate's bit 0x800 again, so it only comes
/// with "dislikes one of his teammates" and no flag of its own gives it. The copy keeps it.
pub(crate) unsafe fn transfer_request_reasons(flags: u32, agent: bool, club: Club, ending: bool, nation_id: u32, extra: u32) -> LeaveReasons {
    let mut r = LeaveReasons::new();
    let bit = |b: u32| flags & b != 0;
    if bit(1) {
        r.add(0x9acb14, &[]); // "wants to move to a bigger club"
    }
    if bit(2) {
        let t = if agent { 0x9ad598 } else if bit(0x1000000) { 0x9acae0 } else { 0x9acab8 }; // the agent / pay demands / contract
        r.add(t, &[]);
    }
    for (b, t) in [(4, 0x9ad568), (0x100, 0x9aca88), (8, 0x9ad540), (0x10, 0x9aca64)] {
        if r.count < 5 && bit(b) {
            r.add(t, &[]); // left out, new challenge, different manager, regular first team football
        }
    }
    if club.reputation() < 0x1a5e && r.count < 5 && bit(0x20000000) {
        r.add(0x9ad518, &[]); // "wants to move to a more ambitious club"
    }
    if r.count < 5 && bit(0x20) {
        let nation = club.nation();
        if !nation.is_null() {
            let g = (nation.gender_name() as i8) as i32 as usize;
            r.add(0x9ad4cc, &[g, g, nation.addr() + 4]); // "is finding it impossible to adapt to life in <nation>"
        }
    }
    for (b, t) in [(0x40, 0x9ad4a8), (0x80, 0x9ad468), (0x200, 0x9ad444), (0x4000, 0x9ad40c), (0x400, 0x9ad3cc), (0x800, 0x9ad3ac), (0x2000, 0x9ad380), (0x800, 0x9ad360)] {
        if r.count < 5 && bit(b) {
            r.add(t, &[]); // personal reasons ... the assistant manager (the teammate's bit again)
        }
    }
    if r.count < 5 && bit(0x20000) {
        if !ending || nation_id == u32::MAX {
            r.add(0x9ad314, &[]); // "is homesick"
        } else {
            let home = Nation(nation_by_id(nation_id as usize));
            let g = (home.short_gender_name() as i8) as i32 as usize;
            r.add(0x9ad320, &[g, g, home.addr() + nation::SHORT_NAME]); // "wants to end his career in <nation>"
        }
    }
    for (b, t) in [(0x400000, 0x9ad2e0), (0x2000000, 0x9ad2b8), (0x4000000, 0x9ad284), (0x200000, 0x9ad248)] {
        if r.count < 5 && bit(b) {
            r.add(t, &[]); // finances, strongest position, bit part, loyalty
        }
    }
    if r.count < 5 && bit(0x40000) && !bit(1) {
        r.add(0x9ad224, &[]); // "wants to escape the media spotlight"
    }
    if r.count < 5 && extra & 0x80 != 0 {
        r.add(0x9ad1d8, &[]); // "wants to move to a club where the manager listens to his player's concerns"
    }
    r
}

/// The reasons a player gives for wanting to leave, as up to five strings of 250 bytes each, and how many there are.
pub(crate) struct LeaveReasons {
    pub(crate) text: [[u8; 0xfa]; 5],
    pub(crate) count: i8,
}

impl LeaveReasons {
    pub(crate) fn new() -> LeaveReasons {
        LeaveReasons { text: [[0; 0xfa]; 5], count: 0 }
    }

    /// Formats the next reason (`langlib_sprintf` with up to three arguments) and counts it.
    pub(crate) unsafe fn add(&mut self, template: usize, args: &[usize]) {
        let fmt = news_text_format();
        let at = self.text[self.count as usize].as_mut_ptr() as usize;
        match *args {
            [a, b, c] => fmt(at, template, a, b, c),
            _ => fmt(at, template),
        };
        self.count += 1;
    }

    /// The address of reason `k`.
    pub(crate) fn at(&self, k: usize) -> usize {
        self.text[k].as_ptr() as usize
    }
}
