use super::*;

/// Day/year is after the date at `data` (unsigned year +2, signed day +0).
pub(crate) unsafe fn scout_manager_date_after(day: i16, year: u16, data: usize) -> bool {
    let (d, a) = (read_i16(data), read_i16(data + cm_date::YEAR) as u16);
    year > a || (year == a && day > d)
}

/// The dry run of `0x7f8750`: the copy only prunes the requests (in its own vector) and stops before the reports.
pub(crate) static SCOUT_DAILY_DRY_RUN: AtomicBool = AtomicBool::new(false);

/// Prunes a scouting request (0x11 bytes: +0 the club, +4 the player, +8 the date, +0x10 how many reports); returns
/// (remove, process).
///
/// A request is removed if the club is not human, if the player belongs to the club itself (+0x39 or the contract's),
/// if it is more than a year old, if it has 3 reports, or (after 30 days) if the player is injured (0x62c400 = 2).
///
/// Between 30 days and a year the request is processed (and removed), except for a player without a nation or from a
/// club that plays in the next 14 days, which stays.
pub(crate) unsafe fn judge_scout_request(request: usize, catorze: usize) -> (bool, bool, usize, usize, usize) {
    // 0x600a50: 5 pushes (club, 1, 1, 0, 0); add esp, 0x14 -> cdecl; 0x4cf5a0: push player; mov ecx, [0xae1050] ->
    // thiscall, ret 4; 0x54c5b0: push n; push &output; lea ecx, [pedido+8] -> thiscall, ret 8; 0x62c400: push player;
    // mov ecx, [0xb63d28] -> thiscall, ret 4 (al); 0x4cf5f0: push club; push player; mov ecx, [0xae1050] -> thiscall,
    // ret 8; 0x5acbe0: 9 pushes; mov ecx, [0xae2a58] -> thiscall, ret 0x24 (ax)
    let player = Staff((staff_records_staff_by_id(read_usize(request + scout_request::PLAYER_ID))).addr());
    let club = friendly_club_by_id(read_usize(request));
    if exe::human_manager_is_human_club(club, 1, 1, 0, 0) == 0 {
        return (true, false, 0, 0, 0);
    }
    let manager = club.manager().addr();
    if player.club_job() == club {
        return (true, false, 0, 0, 0);
    }
    let c = Contract(exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), player));
    write_usize(G_CONTRACT_LOOKUP_RESULT, c.addr());
    let of_contract = if !c.is_null() { friendly_club_by_id(c.club()) } else { Club(0) };
    if of_contract == club {
        return (true, false, 0, 0, 0);
    }
    let (day, year) = (read_i16(G_CURRENT_DATE), read_i16(G_CURRENT_DATE_YEAR) as u16);
    let mut t = [0u32; 2];
    let year_after = exe::date_add_days(request + scout_request::DATE, t.as_mut_ptr() as usize, 0x16d); // cqf12: um ano
    if scout_manager_date_after(day, year, year_after) {
        return (true, false, 0, 0, 0);
    }
    if (read_u8(request + scout_request::REPORT_COUNT) as i8) >= 3 { // cqf12: three reports
        return (true, false, 0, 0, 0);
    }
    let mut t2 = [0u32; 2];
    let month_after = exe::date_add_days(request + scout_request::DATE, t2.as_mut_ptr() as usize, 0x1e); // cqf12: trinta dias
    if !scout_manager_date_after(day, year, month_after) {
        return (false, false, 0, 0, 0);
    }
    if exe::injury_get_player_injury_status(read_usize(G_INJURY), player) == 2 {
        return (true, false, 0, 0, 0);
    }
    let seu = player.club_job();
    let mut nation = if !seu.is_null() { seu.nation().addr() } else { 0 };
    if nation == 0 {
        nation = player.nation().addr();
        if nation == 0 {
            return (false, false, 0, 0, 0);
        }
    }
    let mut direct = false;
    if !seu.is_null() {
        let k = Contract(exe::contract_manager_get_contract_for_club(read_usize(G_CONTRACT_MANAGER), player, seu));
        if !k.is_null() {
            let s = k.squad_status() & 0xf0;
            direct = s == 0x60 || s == 0x70 || s == 0;
        }
    }
    if !direct && !seu.is_null() {
        // does the player’s club play from today to 14 days later? (no list; the high part of the 2nd dword is stack leftover in the
        // original, and 0x5acbe0 only reads the low word)
        let last = read_usize(catorze) as u32;
        let last_high = read_u32(catorze + 2);
        let a1 = (last_high & 0xffff_0000) | day as u16 as u32;
        let a2 = year as u32;
        if ((exe::fixture_manager_find_fixtures(read_usize(G_FIXTURE_MANAGER), a1, a2, last, last_high, read_usize(seu.addr()) as u32, 0, (-1) as i32 as u32, (-2) as i32 as u32, 1) as u32) as i16) != 0 {
            return (false, false, 0, 0, 0);
        }
    }
    (true, true, player.addr(), manager, nation)
}

/// The scout manager's daily update, on day slice 2: prunes the scouting requests (non-human club, player already at
/// the club, older than a year, 3 reports, injured); a request older than 30 days becomes up to 3 reports from the
/// manager's scouts covering the player's nation and leaves; then the reports, the request order and one search tick on
/// every human manager list.
///
/// Ret 0; SEH frame for the local list and the dates: `SCOUT_MANAGER::daily_update()`, from the day (only on slice 2 of
/// the day, `G_CURRENT_DAY_SLICE`; otherwise 0). Prunes the scouting requests (`scout_manager_fields::SCOUT_REQUESTS`,
/// count `scout_manager_fields::SCOUT_REQUEST_COUNT`, 0x11 bytes; the removed one gets the last one), and the processed
/// request becomes up to 3 reports from the scouts of the club's manager (of the 10 lists,
/// `exe::scout_manager_get_search`, the one that covers the player's nation, `exe::player_search_scout_covers_nation`):
/// `exe::player_search_report_on_player` with −1000, mode 1, and the record (0x67 bytes) goes into the local list if
/// byte `scout_report::REPORT_MODE` ended ≥ 0. Then the reports (`exe::scout_manager_send_scout_reports`), the request
/// order (`exe::crt_qsort` with 0x7fc270) and one search (`exe::player_search_run_scout_day`) on each of the 10 lists
/// of the human managers (the last 16 persons with `.classification()` = 1). Returns 1.
/// Original: `SCOUT_MANAGER::daily_update` (0x7f8750, scout_manager.cpp, thiscall, ret 0).
pub(crate) unsafe extern "thiscall" fn scout_manager_daily_update(this: usize) -> u32 {
    // 0x68d020 / 0x68d040 / 0x54a110: lea ecx, local -> thiscall; 0x54c5b0: push 0xe; push &output; mov ecx, 0xae2c90
    let mut d14 = [0u32; 2];
    let catorze = d14.as_mut_ptr() as usize;
    exe::date_add_days(G_CURRENT_DATE, catorze, 0xe);
    // the report record (0x67 bytes) with the dates the original’s entry builds (+0, +0x2f, +0x47)
    let mut record = [0u8; 0x68];
    let reg = record.as_mut_ptr() as usize;
    exe::date_date_54a110(reg);
    exe::date_date_54a110(reg + scout_report::PLAYER_NAME_REF + 0x10);
    exe::date_date_54a110(reg + scout_report::SCOUT_NAME_REF + 0x10);
    let mut list = [0u8; 16];
    let l = list.as_mut_ptr() as usize;
    exe::new_llist(l);
    if read_u8(G_CURRENT_DAY_SLICE) != 2 {
        exe::drop_llist(l);
        return 0;
    }
    // 0x7f6cd0: push manager; push k; mov ecx, this -> thiscall, ret 8; 0x7b7490: push nation; mov ecx, list ->
    // thiscall, ret 4; 0x7b62a0: push 1; push 0; push 0; push 1; push −1000; push &record; push player; mov ecx, list
    // -> thiscall, ret 0x1c; 0x68d0d0: push 0x67; push &registro; lea ecx, local -> thiscall, ret 8; 0x7f9890: push
    // &local; mov ecx, this -> thiscall, ret 4; 0x945333 (qsort): 4 pushes; add esp, 0x10 -> cdecl; 0x7b3e20: mov ecx,
    // lista -> thiscall, ret 0
    let mut i: i32 = 0;
    while i < read_i32(this + scout_manager_fields::SCOUT_REQUEST_COUNT) {
        let request = read_usize(this + scout_manager_fields::SCOUT_REQUESTS) + i as usize * 0x11;
        let (tirar, processar, jogador, tecnico, nacao) = judge_scout_request(request, catorze);
        if processar && !SCOUT_DAILY_DRY_RUN.load(Relaxed) {
            covered!("cqf_12 request processed");
            let mut feitos: i8 = 0;
            for k in 0..10u32 {
                if feitos >= 3 { // cqf12: up to three reports
                    break;
                }
                let lo = exe::scout_manager_get_search(this, k, tecnico);
                if exe::player_search_scout_covers_nation(lo, nacao) != 0 {
                    exe::player_search_report_on_player(lo, jogador, reg, -1000, 1, 0, 0, 1);
                    feitos += 1;
                    if (read_u8(reg + scout_report::REPORT_MODE) as i8) > -1 {
                        covered!("cqf_12 request report");
                        exe::llist_add_tail(l, reg, 0x67);
                    }
                }
            }
        }
        if tirar {
            let n = read_i32(this + scout_manager_fields::SCOUT_REQUEST_COUNT);
            let base = read_usize(this + scout_manager_fields::SCOUT_REQUESTS);
            core::ptr::copy(base.wrapping_add((n as usize).wrapping_mul(0x11)).wrapping_sub(0x11) as *const u8, request as *mut u8, 0x11);
            write_i32(this + scout_manager_fields::SCOUT_REQUEST_COUNT, n - 1);
            i -= 1;
        }
        i += 1;
    }
    if SCOUT_DAILY_DRY_RUN.load(Relaxed) {
        exe::drop_llist(l);
        return 1;
    }
    exe::scout_manager_send_scout_reports(this, l);
    exe::crt_qsort(read_usize(this + scout_manager_fields::SCOUT_REQUESTS), read_i32(this + scout_manager_fields::SCOUT_REQUEST_COUNT) as u32, 0x11, 0x7fc270);
    for k in 0..0x10i32 {
        let p = Staff((staff_records_staff_by_id((read_i32(G_STAFF_COUNT) - k - 1) as usize)).addr());
        if p.classification() == 1 {
            covered!("cqf_12 human search");
            for j in 0..10u32 {
                exe::player_search_run_scout_day(exe::scout_manager_get_search(this, j, p)); // cqf12: the search of each list
            }
        }
    }
    exe::drop_llist(l);
    1
}

/// The record of the report news that `0x7f9a60` receives (player, club, how many).
///
/// It is enabled only in the comparer of `0x7f9890`, to check the original routine's groups.
pub(crate) static mut SCOUT_REPORT_GROUPS: Option<Vec<(u32, u32, u8)>> = None;

/// Copies the list records into an array, sorts it and sends one news item per run of the same player and club.
///
/// Ret 4: `SCOUT_MANAGER::send_scout_reports(list)`, from the scouts' day (`scout_manager_daily_update`) and from the
/// search (`scout_manager_scout_match`). With the list not empty (+0 count): a vector of count × 0x67
/// (`exe::crt_malloc`; out of memory, the box at line 0x7dd) with copies of the records, sorted (`exe::crt_qsort` with
/// 0x7fc2a0); each consecutive group of the same player (`scout_report::PLAYER_ID`) and the same club
/// (`scout_report::CLUB_ID`) becomes a report news item (`exe::scout_manager_send_scout_report_news` with the first one
/// and how many). Frees the vector (`exe::crt_free`). The list is left with its cursor at the start.
/// Original: `SCOUT_MANAGER::send_scout_reports` (0x7f9890, scout_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn send_scout_reports(this: usize, list: usize) {
    let list = Llist(list);
    let count = read_i16(list.addr());
    if count == 0 {
        return;
    }
    let n = count as i32;
    // 0x944e46 (malloc): push; add esp, 4 -> cdecl; 0x9452ca (free): push; add esp, 4 -> cdecl; 0x68d1b0: mov ecx, lista
    // -> thiscall; 0x945333: 4 pushes; add esp, 0x10 -> cdecl; 0x7f9a60: push quantos; push registro; mov ecx, this ->
    // thiscall, ret 8
    let v = exe::crt_malloc((n.wrapping_mul(0x67)) as u32);
    if v == 0 && n != 0 {
        show_error_at(0xa7b094, 0x7dd);
        return;
    }
    list.set_cursor(list.head());
    let mut dst = v;
    let mut item = exe::llist_get_next(list);
    while item != 0 {
        core::ptr::copy_nonoverlapping(item as *const u8, dst as *mut u8, 0x67);
        dst += 0x67;
        item = exe::llist_get_next(list);
    }
    exe::crt_qsort(v, (n) as u32, 0x67, 0x7fc2a0);
    let mut i: i32 = 0;
    while i < n {
        let r = v + i as usize * 0x67;
        let club_id = read_usize((friendly_club_by_id(read_usize(r + scout_report::CLUB_ID))).addr());
        let player_id = read_usize((staff_records_staff_by_id(read_usize(r + scout_report::PLAYER_ID))).addr());
        let start = i;
        let mut how_many: u8 = 1;
        let mut j = i + 1;
        while j < n {
            let s = v + j as usize * 0x67;
            if read_usize(s + scout_report::CLUB_ID) != club_id || read_usize(s + scout_report::PLAYER_ID) != player_id {
                break;
            }
            how_many = how_many.wrapping_add(1);
            j += 1;
            i += 1;
        }
        let first = v + start as usize * 0x67;
        if SCOUT_DAILY_DRY_RUN.load(Relaxed) {
            if let Some(g) = &mut *core::ptr::addr_of_mut!(SCOUT_REPORT_GROUPS) {
                g.push((read_usize(first + scout_report::PLAYER_ID) as u32, read_usize(first + scout_report::CLUB_ID) as u32, how_many));
            }
        } else {
            exe::scout_manager_send_scout_report_news(this, first, how_many as u32);
        }
        i += 1;
    }
    exe::crt_free(v);
}

/// Sends the 0x138e news item with up to 3 records, the scout, the match and the player's strengths for the club, to
/// the club's manager.
///
/// Ret 8; SEH frame for the local news item: `SCOUT_MANAGER::send_scout_report_news(r, how_many)`, from the reports
/// (`send_scout_reports`). News 0x138e (`exe::new_newsitem`): count (up to 3), `scout_report::REPORT_MODE`, the scouted
/// player (`exe::write_staff_name_ref_to_news` with `scout_report::PLAYER_NAME_REF`), `scout_report::PLAYER_AGE`,
/// `scout_report::POSITION_MASK`, club `scout_report::CLUB_ID`, the match data (`FN_WRITE_MATCH_RECORD_TO_NEWS`),
/// `scout_report::HAS_MATCH`, `scout_report::LEAGUE_MATCH`, `scout_report::ELIGIBILITY_NOTE`,
/// `scout_report::WORK_PERMIT_GRANTED`, from each of the records (`scout_report::SCOUT_NAME_REF` + 0x67 × k) +0xc, +0,
/// +4, +8 and +0x26 + 8 × +0x25, 0x420e9 and the player's (`scout_report::PLAYER_ID`) strengths for the club
/// (`exe::staff_get_player_strength_flags`); goes to the club's manager (`exe::news_send_to_club_manager`).
/// Original: `SCOUT_MANAGER::send_scout_report_news` (0x7f9a60, scout_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn send_scout_report_news(this: usize, r: usize, how_many: u32) {
    let _ = this;
    let n = (how_many as u8 as i8).min(3);
    let data: unsafe extern "C" fn(usize, usize, *mut u8) = core::mem::transmute(FN_WRITE_MATCH_RECORD_TO_NEWS);
    // 0x77bbe0: push 0; push 0x138e; lea ecx -> thiscall; 0x785790: push v; push k; lea ecx -> thiscall, ret 8; 0x7e5160
    // and 0x7e4de0: push &index; push &news; push record; add esp, 0xc -> cdecl; 0x546ab0: push club; push
    // player; add esp, 8 -> cdecl; 0x7861e0: push club; push &news; mov ecx, [0xb7431c] -> thiscall, ret 8
    let mut news = [0u32; 0x38];
    let nt = news.as_mut_ptr() as usize;
    exe::new_newsitem(nt, 0x138e, 0);
    exe::newsitem_set_slot(nt, (0) as u32 as i8, n as i32 as u32);
    let mut idx: u8 = 1;
    let pr = |idx: &mut u8, v: u32| {
        exe::newsitem_set_slot(nt, (*idx as u32) as u32 as i8, v);
        *idx = idx.wrapping_add(1);
    };
    pr(&mut idx, read_u8(r + scout_report::REPORT_MODE) as i8 as i32 as u32);
    exe::write_staff_name_ref_to_news(r + scout_report::PLAYER_NAME_REF, nt, &mut idx);
    pr(&mut idx, read_u8(r + scout_report::PLAYER_AGE) as i8 as i32 as u32);
    pr(&mut idx, read_i16(r + scout_report::POSITION_MASK) as i32 as u32);
    pr(&mut idx, read_usize(r + scout_report::CLUB_ID) as u32);
    data(r, nt, &mut idx);
    pr(&mut idx, read_usize(r + scout_report::HAS_MATCH) as u32);
    pr(&mut idx, read_usize(r + scout_report::LEAGUE_MATCH) as u32);
    pr(&mut idx, read_u8(r + scout_report::ELIGIBILITY_NOTE) as i8 as i32 as u32);
    pr(&mut idx, read_usize(r + scout_report::WORK_PERMIT_GRANTED) as u32);
    for k in 0..n.max(0) as usize {
        let p = r + scout_report::SCOUT_NAME_REF + k * 0x67;
        pr(&mut idx, read_usize(p + 0xc) as u32);
        pr(&mut idx, read_usize(p) as u32);
        pr(&mut idx, read_usize(p + 4) as u32);
        pr(&mut idx, read_usize(p + 8) as u32);
        pr(&mut idx, ((read_u8(p + 0x26) as i8 as i32) + (read_u8(p + 0x25) as i8 as i32) * 8) as u32);
    }
    pr(&mut idx, 0x420e9);
    let c = read_i32(r + scout_report::CLUB_ID);
    let club = if c > -1 { friendly_club_by_id(c as usize) } else { Club(0) };
    let k = idx;
    idx = idx.wrapping_add(1);
    let _ = idx;
    exe::newsitem_set_slot(nt, (k as u32) as u32 as i8, exe::staff_get_player_strength_flags(staff_records_staff_by_id(read_usize(r + scout_report::PLAYER_ID)), club));
    exe::news_send_to_club_manager(read_usize(G_NEWS), nt, friendly_club_by_id(read_usize(r + scout_report::CLUB_ID)));
}

/// Date r equals today's (year and day).
pub(crate) unsafe fn is_today(r: usize, today: usize) -> bool {
    read_u16(r + cm_date::YEAR) == read_u16(today + cm_date::YEAR) && read_i16(r) == read_i16(today)
}

/// Marks clubs with fixtures on date d, the day before and the day after, leaving d unchanged.
pub(crate) unsafe fn mark_clubs_three_days(this: usize, d: usize) {
    // 0x7775c0: push &data; mov ecx, edi -> thiscall, ret 4
    let (mut t, mut u) = ([0u8; 8], [0u8; 8]);
    let (pt, pu) = (t.as_mut_ptr() as usize, u.as_mut_ptr() as usize);
    covered!("cqc_12 marks the clubs");
    exe::nationalteams_mark_clubs_with_fixtures(this, d);
    exe::date_operator_3d(d, pu, exe::date_sub_days(d, pt, 1));
    exe::nationalteams_mark_clubs_with_fixtures(this, d);
    exe::date_operator_3d(d, pu, exe::date_add_days(d, pt, 2));
    exe::nationalteams_mark_clubs_with_fixtures(this, d);
    exe::date_operator_3d(d, pu, exe::date_sub_days(d, pt, 1));
}

/// The fixtures of list `l` (of the day two weeks from now): for each one, the national team call-ups (`select_squads_for_fixture`) and,
/// outside finals tournaments, the per-club call-up records.
///
/// Outside finals tournaments means the competition +0x14 is not one of the keys 0x9cf79c, 0x9cf7a0, 0x9cf7a4,
/// 0x9cf7a8, 0x9cf7ac, 0x9cf790, 0x9cf8a0, 0x9cf78c, 0x9cf964; with a home side that is not the B team (`exe::club_is_national_team`) and
/// mark +0x40: the players called up per club (`record_club_call_ups`) for both national teams.
///
/// With bit 0x200 of +0x4d, also those of the B teams (`exe::database_get_national_u21_team` of each one's nation +0x53) and, without it and with
/// 0x100, those of both with `b` = 1.
pub(crate) unsafe fn select_squads_for_fixtures(this: usize, l: Llist) {
    // 0x76bab0: push p; mov ecx, edi -> thiscall ret 4; 0x5409b0 e 0x53b4f0: push; add esp, 4 -> cdecl;
    // 0x7771c0: push p; push b; push time; mov ecx, edi -> thiscall ret 0xc
    l.set_cursor(l.head());
    let mut p = exe::llist_get_next(l);
    while p != 0 {
        covered!("cqc_12 calls up");
        exe::nationalteams_select_squads_for_fixture(this, p); // cqc12: the call-ups for the match
        let comp = read_usize(p + fixture::COMPETITION);
        let final_ = comp != 0 && is_major_finals(read_u32(comp));
        if !final_ && exe::club_is_national_team(read_usize(p + fixture::HOME_CLUB)) == 0 && *((p + fixture::HOME_SIDE_MARK) as *const u8) != 0 {
            exe::nationalteams_record_club_call_ups(this, read_usize(p + fixture::HOME_CLUB), 0, p);
            exe::nationalteams_record_club_call_ups(this, read_usize(p + fixture::AWAY_CLUB), 0, p);
            let f = read_u16(p + fixture::SQUAD_RULES);
            if f & squad_rules::U21_SQUAD_MATCH != 0 {
                let b1 = exe::database_get_national_u21_team(read_usize(read_usize(p + fixture::HOME_CLUB) + club::NATION));
                exe::nationalteams_record_club_call_ups(this, b1, 0, p);
                let b2 = exe::database_get_national_u21_team(read_usize(read_usize(p + fixture::AWAY_CLUB) + club::NATION));
                exe::nationalteams_record_club_call_ups(this, b2, 0, p);
            } else if f & 0x100 != 0 {
                exe::nationalteams_record_club_call_ups(this, read_usize(p + fixture::HOME_CLUB), 1, p);
                exe::nationalteams_record_club_call_ups(this, read_usize(p + fixture::AWAY_CLUB), 1, p);
            }
        }
        p = exe::llist_get_next(l);
    }
}

/// Number of items in the list at [this] whose day (+0x10) equals `dia`, without moving the cursor.
pub(crate) unsafe fn count_items_on_day(this: usize, day: i16) -> u32 {
    let l = Llist(read_usize(this));
    if l.is_null() {
        return 0;
    }
    let mut n = 0;
    let mut in_the = l.head();
    while in_the != 0 {
        if read_i16(read_usize(in_the) + call_up_entry::DUTY_END_DAY) == day {
            n += 1;
        }
        in_the = read_usize(in_the + llist_node::NEXT);
    }
    n
}

/// Index (0..15) of the current human manager; Err without manager, Ok(None) when out of range.
pub(crate) unsafe fn current_human_index() -> Result<Option<usize>, ()> {
    let t = read_usize(G_SCREEN_RECORDS_MANAGER.wrapping_add((read_i16(G_SCREEN_MANAGER_CURRENT_SLOT) as i32 as usize).wrapping_mul(0x300)));
    if t == 0 {
        return Err(());
    }
    let i = read_u8(t).wrapping_sub(read_u8(G_STAFF_COUNT)).wrapping_add(0x10) as i8;
    Ok(if (0..=0xf).contains(&i) { Some(i as usize) } else { None })
}

/// Search record k (0x2b0 bytes) of session s.
pub(crate) unsafe fn search_record(s: usize, k: i32) -> usize {
    s.wrapping_add((k as usize).wrapping_mul(0x2b0))
}

/// Tells whether the current search of the current human manager session has no club (+0x191 = −2).
///
/// Ret 0: `SCOUT_MANAGER::current_search_has_no_club()`, from the search screens (0x482a9b). The session of the human
/// manager whose turn it is (`[this + scout_manager_fields::EDIT_SESSIONS + 4 × index]`): the current search (the
/// signed byte at +0 of the session) without a club (+0x191 = −2). No manager or no session: 0; index out of range: the
/// box (`scout_manager.cpp 1108`) and 0.
/// Original: `SCOUT_MANAGER::current_search_has_no_club` (0x7f8420, scout_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn current_search_has_no_club(this: usize) -> u32 {
    let i = match current_human_index() {
        Err(()) => return 0,
        Ok(None) => {
            show_error_at(SCOUT_MANAGER_CPP, 0x454);
            return 0;
        }
        Ok(Some(i)) => i,
    };
    let s = read_usize(this + scout_manager_fields::EDIT_SESSIONS + i * 4);
    if s == 0 {
        return 0;
    }
    (read_usize(search_record(s, read_i8(s) as i32) + 0x191) as i32 == -2) as u32
}

/// Tells whether one of the 10 searches of the current human manager session is for the club.
///
/// Ret 4: `SCOUT_MANAGER::is_club_in_session_searches(club)`, from the screens (0x482aaf, 0x483040, 0x7b34e1). Any of
/// the 10 searches of the session of the human manager whose turn it is has the club (+0x191 = +0 of the club): 1. No
/// manager or no session: 0; index out of range: the box (`scout_manager.cpp 1152`) and 0.
/// Original: `SCOUT_MANAGER::is_club_in_session_searches` (0x7f8500, scout_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn is_club_in_session_searches(this: usize, club: usize) -> u32 {
    let i = match current_human_index() {
        Err(()) => return 0,
        Ok(None) => {
            show_error_at(SCOUT_MANAGER_CPP, 0x480);
            return 0;
        }
        Ok(Some(i)) => i,
    };
    let s = read_usize(this + scout_manager_fields::EDIT_SESSIONS + i * 4);
    if s == 0 {
        return 0;
    }
    let id = read_usize(club);
    // simplification: the original tests the counter against 0xff (never) to use the current search (+0); the counter stays
    (0..10).any(|k| read_usize(search_record(s, k) + 0x191) == id) as u32
}

/// The scouts at the match: for each human manager, the 10 scouts in a randomly drawn order; one for the playing club
/// starts the assignment, and each watches the match; at the end the reports go out.
///
/// Ret 8; SEH frame for the local LLIST `exe::new_llist`/`exe::drop_llist`: `SCOUT_MANAGER::scout_match(p, result)`,
/// from the closing of the day's match (`close_day_match`, Rust). For each of the last 16 person records
/// (`G_STAFF_TABLE`, 0x6e bytes, from the last backwards) with `.classification()` = 1 (the human manager): in a zeroed
/// vector of 10 marks (`exe::crt_calloc`), the 10 scouts in a random order (`exe::utils_random` of 10 until an unmarked
/// one is found); each one's record (`exe::scout_manager_get_search`) with `player_search_fields::ASSIGNED_OPPONENT`,
/// in a fixture with flags `.home_side_mark()` and `.away_side_mark()` and of the manager's club (`.club_job()` =
/// `.home_club()` or `.away_club()` of the fixture), starts the scouting (`exe::player_search_start_scout_assignment`
/// with −1, −1, −1, 0, 1); and watches the match (`exe::player_search_scout_match`, the reports into the local list).
/// The vector is freed (`exe::crt_free`). Finally the reports go out (`exe::scout_manager_send_scout_reports`) and the
/// list is destroyed. Returns 1.
/// Original: `SCOUT_MANAGER::scout_match` (0x7f8c00, scout_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn scout_manager_scout_match(this: usize, p: usize, result: usize) -> u32 {
    let p = Fixture(p);
    // calloc: push 4; push 0xa; add esp, 8 -> cdecl (10, 4); random draw: push 0xa; add esp, 4 -> cdecl; free: cdecl;
    // 0x7f6cd0: push pessoa; push qual; mov ecx, [this] -> thiscall ret 8; 0x7ae9c0: 5 pushes; mov ecx, registro ->
    // thiscall ret 0x14; 0x7b5be0: push &list; push result; push match; mov ecx, record -> thiscall ret 0xc;
    // 0x7f9890: push &lista; mov ecx, this -> thiscall ret 4; 0x68d020/0x68d040: lea ecx, lista -> thiscall
    let mut l = [0u8; 0x10];
    let list = l.as_mut_ptr() as usize;
    exe::new_llist(list);
    for k in 0..16i32 {
        let idx = (read_usize(G_STAFF_COUNT) as i32).wrapping_sub(k).wrapping_sub(1);
        let person = Staff(read_usize(G_STAFF_TABLE).wrapping_add((idx as usize).wrapping_mul(staff::SIZE)));
        if person.classification() != 1 {
            continue;
        }
        covered!("cqc_13 human scouts");
        let marks = exe::crt_calloc(10, 4);
        for _ in 0..10 { // cqc13: os 10 observadores
            let q = loop {
                let q = exe::utils_random(10) as i8; // cqc13: o observador sorteado
                if read_usize(marks.wrapping_add((q as isize * 4) as usize)) == 0 {
                    break q; // cqc13: one not yet marked
                }
            };
            write_u32(marks.wrapping_add((q as isize * 4) as usize), 1);
            // simplification: the original pushes the dword with the observer byte and stack leftover above; 0x7f6cd0 reads the
            // byte
            let r = exe::scout_manager_get_search(this, q as u8 as u32, person);
            if read_usize(r + player_search_fields::ASSIGNED_OPPONENT) != 0 && p.home_side_mark() != 0 && (p.away_side_mark() as u8) != 0 {
                let club = person.club_job();
                if p.home_club() == club || p.away_club() == club {
                    exe::player_search_start_scout_assignment(r, u32::MAX, u32::MAX, u32::MAX, 0, 1);
                }
            }
            exe::player_search_scout_match(r, p, result, list);
        }
        exe::crt_free(marks);
    }
    exe::scout_manager_send_scout_reports(this, list);
    exe::drop_llist(list);
    1
}

/// Index (0..15) of the given manager (null: current human); None when missing or out of range.
pub(crate) unsafe fn scout_manager_human_manager_index(manager: usize) -> Option<usize> {
    let t = if manager != 0 {
        manager
    } else {
        read_usize(G_SCREEN_RECORDS_MANAGER.wrapping_add((read_i16(G_SCREEN_MANAGER_CURRENT_SLOT) as i32 as usize).wrapping_mul(0x300)))
    };
    if t == 0 {
        return None;
    }
    let i = read_u8(t).wrapping_sub(read_u8(G_STAFF_COUNT)).wrapping_add(0x10) as i8;
    if (0..=0xf).contains(&i) { Some(i as usize) } else { None }
}

/// Returns the human manager's searches edit session.
///
/// Ret 4: `SCOUT_MANAGER::get_edit_session(manager)`, from building the search's known players (0x7afeb7). The human
/// manager's edit session (`scout_manager_fields::EDIT_SESSIONS` + 4 × index). No manager or index out of range: the
/// box (`scout_manager.cpp 222` and `232`) and 0.
/// Original: `SCOUT_MANAGER::get_edit_session` (0x7f6be0, scout_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn get_edit_session(this: usize, manager: usize) -> usize {
    let Some(i) = scout_manager_human_manager_index(manager) else {
        manager_error_box(manager, 0xde, 0xe8);
        return 0;
    };
    read_usize(this + scout_manager_fields::EDIT_SESSIONS + i * 4)
}

/// Stores the human manager's searches edit session and returns 1.
///
/// Ret 8: `SCOUT_MANAGER::set_edit_session(sessao, manager)`, from the search screens (0x8085bc, 0x812d88...). Writes
/// the session into `scout_manager_fields::EDIT_SESSIONS` + 4 × the manager's index and returns 1. No manager or index
/// out of range: the box (`scout_manager.cpp 184` and `194`) and 0.
/// Original: `SCOUT_MANAGER::set_edit_session` (0x7f6af0, scout_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn set_edit_session(this: usize, sessao: usize, manager: usize) -> u32 {
    let Some(i) = scout_manager_human_manager_index(manager) else {
        manager_error_box(manager, 0xb8, 0xc2);
        return 0;
    };
    write_usize(this + scout_manager_fields::EDIT_SESSIONS + i * 4, sessao);
    1
}

/// The error box of a manager guard: `no_manager` when there is no manager (none given and no human whose turn it is),
/// otherwise `out_of_range` (his slot outside 0..15).
pub(crate) unsafe fn manager_error_box(manager: usize, in_the_manager: u32, out_of_range: u32) {
    let m = if manager != 0 { manager } else { scout_manager_current_human_manager() };
    show_error_at(SCOUT_MANAGER_CPP, if m == 0 { in_the_manager } else { out_of_range });
}

/// The error box of a person / manager / slot guard: `lines` for no person, no manager (none given and no human whose
/// turn it is) and a slot outside 0..15.
pub(crate) unsafe fn person_manager_error_box(person: usize, manager: usize, lines: [u32; 3]) {
    if person == 0 {
        show_error_at(SCOUT_MANAGER_CPP, lines[0]);
    } else {
        manager_error_box(manager, lines[1], lines[2]);
    }
}

/// As datas estáticas da `exe::date_add_weeks` (valor e guarda) e da `exe::date_add_days`, 0x54c8e0 e `exe::date_days_since`.
pub(crate) const SCOUT_MANAGER_DATE_STATICS: [(usize, usize); 8] = [(G_ADD_DAYS_RESULT_DATE, 8), (0xae2469, 1), (G_SUB_DAYS_RESULT_DATE, 8), (0xae249e, 1), (G_ADD_WEEKS_RESULT_DATE, 8), (0xae2430, 1), (G_DAYS_SINCE_SCRATCH_DATE, 8), (0xae2418, 1)];

/// Body of Friendly::update_international_friendlies (`update_international_friendlies`); in dry run returns the (first entry, count) that would
/// go to `arrange_international_friendlies`.
pub(crate) unsafe fn update_friendlies_body(this: Friendly, dry_run: bool) -> Option<(usize, u32)> {
    // 0x54a110: thiscall(date) (lea ecx); 0x54c770: thiscall(0xae2c90, output, 0xc) (mov ecx, 0xae2c90; 2 push);
    // 0x68d080: thiscall(list) (mov ecx, list; no push); 0x945333: cdecl(array, count, size, comparison) (add esp,
    // 0x10); 0x5cbdd0: thiscall(entry, year) (mov ecx, entry; 1 push); 0x417c10: thiscall(destination, output, source)
    // (lea ecx, destination; 2 push); 0x946464: cdecl(key, array, count, 0x14, 0x5cc610) (add esp, 0x14); 0x456770 and
    // 0x456740: thiscall(data, baixo, alto) (lea ecx, data; 2 push); 0x5cbdf0: thiscall(this, primeira, quantas) (mov
    // ecx, esi; 2 push)
    // the search key: the date at +3, like the 20-byte entries (the original passes the local date − 3)
    let mut key = [0u8; 0x14];
    let d = key.as_mut_ptr() as usize + 3;
    exe::date_date_54a110(d);
    let mut lim = [0u8; 8];
    exe::date_add_weeks(G_CURRENT_DATE, &mut lim, 0xc); // cpy4: hoje + 12 semanas
    let today = read_u16(G_CURRENT_DATE);
    if today == 0 && !dry_run {
        covered!("cpy_4 year rollover");
        let mut i = 0i32;
        while i < read_usize(G_NATION_COUNT) as i32 {
            let l = read_usize(this.nation_lists().wrapping_add(i as usize * 4));
            if l != 0 {
                exe::llist_clear(l);
            }
            i += 1;
        }
        exe::crt_qsort(this.sorted_nations(), (this.sorted_nation_count() as usize) as u32, 4, 0x5cc5f0); // cpy4: the nations by reputation
        // the first World Cup year (year − 2 a multiple of 4) from this one; the high half of the dword the original adds is
        // stack leftover: here, zero
        let mut year = read_u16(G_CURRENT_DATE_YEAR) as u32;
        while ((year & 0xffff) as i32 - 2) % 4 != 0 {
            year = year.wrapping_add(1);
        }
        let mut k = 0i32;
        while k < (this.intl_date_count() as usize) as i32 {
            let e = this.intl_date_table().wrapping_add(k as usize * 0x14);
            let mut a = ((*((e + intl_date_entry::YEAR_OFFSET) as *const i8)) as i16 as u16 as u32).wrapping_add(year);
            if (a & 0xffff) as i32 - read_u16(G_CURRENT_DATE_YEAR) as i32 > 3 {
                a = a.wrapping_add(0xfffc);
            }
            exe::friendly_international_date_resolve(e, a);
            k += 1;
        }
        exe::crt_qsort(this.intl_date_table(), (this.intl_date_count() as usize) as u32, 0x14, 0x5cc610);
    }
    // the date of 0xdd6ec8 after today + 12 weeks: nothing
    let x_year = read_u16(G_GAME_START_DATE_YEAR);
    let l_year = core::ptr::read_unaligned(lim.as_ptr().add(2) as *const u16);
    if x_year > l_year || (x_year == l_year && *(G_GAME_START_DATE as *const i16) > core::ptr::read_unaligned(lim.as_ptr() as *const i16)) {
        return None;
    }
    if this.intl_last_day_done() as u32 == today as i16 as i32 as u32 {
        return None;
    }
    let mut lixo = [0u8; 8];
    exe::date_operator_3d(d, (&mut lixo) as *mut [u8; 8] as usize, lim.as_ptr() as usize);
    let base = this.intl_date_table();
    let n = this.intl_date_count() as usize;
    let p = exe::crt_bsearch(key.as_ptr() as usize, base, n as u32, 0x14, 0x5cc610);
    if p == 0 {
        return None;
    }
    let same = |e: usize| exe::date_operator_3c(d, read_usize(e + 3) as u32, read_usize(e + 7) as u32) == 0 && exe::date_operator_3e(d, read_usize(e + 3) as u32, read_usize(e + 7) as u32) == 0;
    // goes back to the first entry of the date
    let mut e = p;
    while e > base {
        if !same(e - 0x14) {
            break;
        }
        e -= 0x14;
    }
    let first = e;
    let last = base.wrapping_add(n.wrapping_mul(0x14)).wrapping_sub(0x14);
    let mut how_many = 0u32;
    while e <= last && same(e) {
        how_many += 1;
        e += 0x14;
    }
    if dry_run {
        return Some((first, how_many));
    }
    covered!("cpy_4 friendlies scheduled");
    exe::friendly_arrange_international_friendlies(this, first, how_many); // cpy4: schedule the friendlies of the date
    this.set_intl_last_day_done(read_u16(G_CURRENT_DATE));
    Some((first, how_many))
}

/// Index (id - G_STAFF_COUNT + 16) of the manager (null: current human) among the 16 humans; None on error.
pub(crate) unsafe fn manager_human_index(manager: usize) -> Option<usize> {
    let t = if manager != 0 {
        manager
    } else {
        read_usize(G_SCREEN_RECORDS_MANAGER.wrapping_add((read_i16(G_SCREEN_MANAGER_CURRENT_SLOT) as i32 as usize).wrapping_mul(0x300)))
    };
    if t == 0 {
        return None;
    }
    let i = (read_usize(t) as i32).wrapping_sub(read_usize(G_STAFF_COUNT) as i32).wrapping_add(0x10);
    if !(0..=0xf).contains(&i) {
        return None;
    }
    Some(i as usize)
}

/// Returns the list selected by the human manager (null: the current one).
///
/// Ret 4: `SCOUT_MANAGER::get_selected_list(manager)`, from the search screens (0x804248). The list chosen by the human
/// manager (byte at `scout_manager_fields::SELECTED_LISTS` + index). No manager or outside 0..15: the error box
/// (`scout_manager.cpp 300`, `310`) and 0xff.
/// Original: `SCOUT_MANAGER::get_selected_list` (0x7f6e30, scout_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn get_selected_list(this: usize, manager: usize) -> u8 {
    let Some(i) = manager_human_index(manager) else {
        manager_error_box(manager, 0x12c, 0x136);
        return 0xff;
    };
    read_u8(this + scout_manager_fields::SELECTED_LISTS + i)
}

/// Stores the list selected by the human manager (null: the current one).
///
/// Ret 8: `SCOUT_MANAGER::set_selected_list(list, manager)`, from the search screens (0x804460). Writes the chosen list
/// (byte) into `scout_manager_fields::SELECTED_LISTS` + the human manager's index and returns 1. No manager or outside
/// 0..15: the error box (`scout_manager.cpp 336`, `346`) and 0.
/// Original: `SCOUT_MANAGER::set_selected_list` (0x7f6f20, scout_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn set_selected_list(this: usize, list: u32, manager: usize) -> u32 {
    let Some(i) = manager_human_index(manager) else {
        manager_error_box(manager, 0x150, 0x15a);
        return 0;
    };
    write_u8(this + scout_manager_fields::SELECTED_LISTS + i, list as u8);
    1
}

/// Tells whether the fixture has a watched club or an available player with a scout request (at the club or national
/// side, not loaned out, injured, suspended or barred, and not yet played).
///
/// Ret 4: `SCOUT_MANAGER::fixture_has_scouted_player(fixture)` (from match_without_human
/// `exe::match_day_can_quick_simulate`): negative competition (+0), 0. A club of the watched list (static LLIST
/// `G_SCOUT_CLUB_TABLE_LIST`, cursor reset; +0 of the item) equal to `.home_club_id()` or `.away_club_id()` of the
/// fixture, 1. Then the scouting requests (`scout_manager_fields::SCOUT_REQUESTS`, 0x11 bytes, the person at +4, count
/// `scout_manager_fields::SCOUT_REQUEST_COUNT`, reread on each step): a person whose club (`.club_job()`) or national
/// side (`.national_job()`) is one of the two in the fixture (`.home_club()` first, then `.away_club()`), who is not
/// loaned out (`exe::transfer_manager_player_needs_work_permit`, outside a national side
/// `exe::database_is_national_team`), nor injured (`exe::injury_get_player_injury_status` = 2), nor suspended
/// (`exe::discipline_is_player_banned`), nor barred (`exe::nationalteams_get_international_duty_club`), and who has not
/// played yet (`exe::transfer_manager_get_ineligibility_code` = 0), gives 1. Otherwise 0.
/// Original: `SCOUT_MANAGER::fixture_has_scouted_player` (0x7f9720, scout_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn fixture_has_scouted_player(this: usize, fixture: usize) -> u32 {
    let fixture = Fixture(fixture);
    let (c1, c2) = (fixture.home_club(), fixture.away_club());
    if read_i32(fixture.addr()) < 0 {
        covered!("cps_8 negative competition");
        return 0; // cps8: negative competition
    }
    write_u32(G_SCOUT_CLUB_TABLE_LIST_CURSOR, read_usize(G_SCOUT_CLUB_TABLE_LIST_HEAD) as u32);
    let mut e = exe::llist_get_next(G_SCOUT_CLUB_TABLE_LIST);
    while e != 0 {
        let v = read_usize(e);
        if fixture.home_club_id() == v || fixture.away_club_id() == v {
            return 1;
        }
        e = exe::llist_get_next(G_SCOUT_CLUB_TABLE_LIST);
    }
    if read_usize(this + scout_manager_fields::SCOUT_REQUESTS) == 0 || read_i32(this + scout_manager_fields::SCOUT_REQUEST_COUNT) <= 0 {
        covered!("cps_8 no requests");
        return 0; // cps8: without scouting requests
    }
    let mut k = 0i32;
    while k < read_i32(this + scout_manager_fields::SCOUT_REQUEST_COUNT) {
        let id = read_i32(read_usize(this + scout_manager_fields::SCOUT_REQUESTS).wrapping_add(k as usize * 0x11) + 4);
        k += 1;
        if id <= -1 {
            continue;
        }
        let p = Staff(read_usize(G_STAFF_TABLE).wrapping_add((id as usize).wrapping_mul(staff::SIZE)));
        let (club, sel) = (p.club_job(), p.national_job());
        let x = if c1 == club || c1 == sel {
            c1
        } else if c2 == club || c2 == sel {
            c2
        } else {
            continue;
        };
        if (exe::database_is_national_team(x) as i32) == 0 && exe::transfer_manager_player_needs_work_permit(read_usize(G_TRANSFER_MANAGER), p, x, 0) != 0 {
            continue;
        }
        if exe::injury_get_player_injury_status(read_usize(G_INJURY), p) == 2 {
            continue;
        }
        if exe::discipline_is_player_banned(read_usize(G_DISCIPLINE), p, fixture.competition(), 1, 0) != 0 {
            continue;
        }
        if exe::nationalteams_get_international_duty_club(read_usize(G_NATIONAL_TEAMS), p, G_CURRENT_DATE, x, 0, 0) != 0 {
            continue;
        }
        if exe::transfer_manager_get_ineligibility_code(read_usize(G_TRANSFER_MANAGER), p, fixture) == 0 {
            return 1;
        }
    }
    0
}

/// The current human's manager record ([0xb74c26 + 0x300 x current screen slot]).
pub(crate) unsafe fn scout_manager_current_human_manager() -> usize {
    let k = read_i16(G_SCREEN_MANAGER_CURRENT_SLOT) as isize;
    read_usize((0xb74c26isize + 0x300 * k) as usize)
}

/// Tells whether the player is on the human's scouting shortlist (through the open edit session or the first type 1
/// search).
///
/// Ret 8: `SCOUT_MANAGER::is_player_shortlisted(person, manager)` (from the interested clubs
/// `collect_interested_clubs`, from the status `shortlist_manager_estimate_squad_status`, from `is_player_under_offer`
/// and from screens): null person, the "Error" box (line 0x231) and 0; without a manager, that of the human whose turn
/// it is (without him, the box at line 0x23b and 0). The human's slot (byte +0 of the manager − byte of `G_STAFF_COUNT`
/// + 16, signed, 0..15): with the edit session open (`[this + slot × 4 + scout_manager_fields::EDIT_SESSIONS]`), its
/// answer (`exe::searcheditsession_is_player_on_short_list`); otherwise the first of the 10 searches
/// (`exe::scout_manager_get_search`) of type 1 (`player_search_fields::LIST_TYPE`) answers
/// (`exe::player_search_contains_player`). Without it, 0.
/// Original: `SCOUT_MANAGER::is_player_shortlisted` (0x7f7490, scout_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn is_player_shortlisted(this: usize, person: usize, manager: usize) -> u32 {
    if person == 0 {
        show_error_at(0xa7b094, 0x231);
        return 0;
    }
    let m = if manager != 0 { manager } else { scout_manager_current_human_manager() };
    if m == 0 {
        show_error_at(0xa7b094, 0x23b);
        return 0;
    }
    let slot = read_u8(m).wrapping_sub(read_u8(G_STAFF_COUNT)).wrapping_add(0x10) as i8;
    if !(0..=15).contains(&slot) {
        return 0;
    }
    let s = read_usize(this + slot as usize * 4 + scout_manager_fields::EDIT_SESSIONS);
    if s != 0 {
        return exe::searcheditsession_is_player_on_short_list(s, person);
    }
    // simplification: the original pushes a local dword with the index only in the low byte; 0x7f6cd0 reads only that byte
    for i in 0..10u32 {
        let l = exe::scout_manager_get_search(this, i, m);
        if l != 0 && *((l + player_search_fields::LIST_TYPE) as *const u8) == 1 {
            let r = exe::player_search_contains_player(l, person);
            covered!("cps_8 scout list");
            return r; // cps8: the reply of the scout list
        }
    }
    0
}

// simplification: the history goes to the file (does not run twice) and the copy writes nothing else: original only; the
// copy takes the branch.

/// Returns the human manager's scouting record 0..9 (0x2b0 bytes).
///
/// Ret 8: scouting record `which` 0..9 of human manager `manager` (without him, the one whose turn it is in `[0xb74c26
/// + 0x300 × G_SCREEN_MANAGER_CURRENT_SLOT]`): the index (id − `G_STAFF_COUNT` + 16) × 10 + `which`, up to `[t+8]` − 1,
/// with 0x2b0 bytes each starting at `[t]`. `which` out of range, no manager or index out of range: the error box
/// (`scout_manager.cpp 255`, `265`, `275`) and 0.
/// Original: `scout_record` (0x7f6cd0, scout_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn scout_record(t: usize, which: i8, manager: *const i32) -> usize {
    let mut p = manager;
    if (0..=9).contains(&which) && p.is_null() {
        let team = read_i16(G_SCREEN_MANAGER_CURRENT_SLOT) as isize;
        p = core::ptr::read_unaligned((0xb74c26 + team * 0x300) as usize as *const *const i32);
    }
    if !(0..=9).contains(&which) || p.is_null() {
        show_error_at(SCOUT_MANAGER_CPP, if !(0..=9).contains(&which) { 0xff } else { 0x109 });
        return 0;
    }
    let i = ((*p).wrapping_sub(read_i32(G_STAFF_COUNT)).wrapping_add(0x10)).wrapping_mul(10).wrapping_add(which as i32);
    if i < 0 || i > read_i32(t + 8).wrapping_sub(1) {
        show_error_at(SCOUT_MANAGER_CPP, 0x113);
        return 0;
    }
    covered!("scout record");
    read_usize(t).wrapping_add(i as usize * 0x2b0)
}

/// Empties the list and adds the person of each scout request of the club; returns whether there is any.
///
/// Ret 8: `SCOUT_MANAGER::collect_club_scout_targets(club, list)`: with `list`, empties it (`exe::llist_clear`) and
/// adds (`exe::llist_add_tail`, 0x6e bytes) the person of each scouting request of club `*club`. Returns whether there
/// is any. Null club: 0 (the list stays empty).
/// Original: `SCOUT_MANAGER::collect_club_scout_targets` (0x7f9690, scout_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn collect_club_scout_targets(this: usize, club: *const u32, list: usize) -> u32 {
    if list != 0 {
        exe::llist_clear(list);
    }
    if club.is_null() {
        return 0;
    }
    let alvos = scouting_targets_of_club(this, *club);
    if list != 0 {
        for &p in &alvos {
            (exe::llist_add_tail(list, p, 0x6e) as u32);
        }
    }
    (!alvos.is_empty()) as u32
}

/// Removes a scout request: finds the request (club, person; 17 bytes), pulls the next ones up and sorts again
/// (0x7fc270); null club = the current human manager's club.
///
/// Ret 8: `SCOUT_MANAGER::remove_scout_request(person, club)`: a null club is that of the current human manager
/// (`[0xb74c26 + 0x300 × G_SCREEN_MANAGER_CURRENT_SLOT]`, `.club_job()`; without him, nothing). With the person,
/// searches (bsearch `crt_bsearch` with 0x7fc270, which reads only +0 club and +4 person; the key's default date at +8,
/// byte `scout_request::REPORT_COUNT` has no value and the copy uses zero) for the request in the vector
/// (`scout_manager_fields::SCOUT_REQUESTS`, `scout_manager_fields::SCOUT_REQUEST_COUNT` records of 17 bytes); found:
/// pulls the following ones up one place (+0, +4, the date +8 through `exe::date_operator_3d` and byte
/// `scout_request::REPORT_COUNT`), the count goes down and, if any remain, sorts again (qsort `media_crt_qsort`).
/// Original: `SCOUT_MANAGER::remove_scout_request` (0x7f8ee0, scout_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn remove_scout_request(this: usize, person: usize, club: usize) {
    let mut key = [0u8; 0x11];
    exe::date_date_54a110(key.as_mut_ptr() as usize + 8);
    let mut c = club;
    if c == 0 {
        let i = read_i16(G_SCREEN_MANAGER_CURRENT_SLOT) as i32;
        let manager = Staff(read_u32((0xb74c26 + i * 0x300) as usize) as usize); // the current human manager
        if manager.is_null() {
            return;
        }
        c = (manager.club_job().addr() as u32) as usize;
        if c == 0 {
            return;
        }
    }
    if person == 0 {
        return;
    }
    let id_club = if c != 0 { read_u32(c) } else { u32::MAX };
    key[..4].copy_from_slice(&id_club.to_le_bytes());
    key[4..8].copy_from_slice(&read_u32(person).to_le_bytes());
    let base = read_u32(this + scout_manager_fields::SCOUT_REQUESTS) as usize;
    let s = crt_bsearch(key.as_ptr() as usize, base, read_u32(this + scout_manager_fields::SCOUT_REQUEST_COUNT), 0x11, 0x7fc270);
    if s == 0 {
        return;
    }
    let mut k = ((s.wrapping_sub(base) as u32 as u64 * 0xf0f0f0f1) >> 36) as i32; // the place of the request
    while k < read_u32(this + scout_manager_fields::SCOUT_REQUEST_COUNT) as i32 - 1 {
        let r = (read_u32(this + scout_manager_fields::SCOUT_REQUESTS) as usize).wrapping_add(k as usize * 17);
        write_u32(r, read_u32(r + 0x11));
        write_u32(r + 4, read_u32(r + 0x15));
        let mut local = [0u8; 8];
        exe::date_operator_3d(r + 8, (&mut local) as *mut [u8; 8] as usize, r + 0x19);
        write_u8(r + scout_request::REPORT_COUNT, read_u8(r + 0x21));
        k += 1;
    }
    let n = read_u32(this + scout_manager_fields::SCOUT_REQUEST_COUNT).wrapping_sub(1);
    write_u32(this + scout_manager_fields::SCOUT_REQUEST_COUNT, n); // um pedido a menos
    if n != 0 {
        media_crt_qsort(read_u32(this + scout_manager_fields::SCOUT_REQUESTS) as usize, n as i32, 0x11, 0x7fc270);
    }
}

/// Tells whether the club can scout the nation: a poor (balance < 1,000,000) and small (reputation < 5000) club outside
/// the nation's region: 0; else 1.
///
/// Ret 8; `this` is not read: `SCOUT_MANAGER::can_club_scout_nation(nation, club)`: the club (or that of the human
/// whose turn it is) does not cover the nation only if it has finances (`exe::financetable_get_club_finance` on
/// `G_FINANCE_TABLE`) with a 64-bit balance below 1,000,000, reputation (`.reputation()`) below 5000 and the region
/// (`.actual_region()`) of its nation (`.nation()`) different from the region of `nation`: 0. Otherwise 1. No club at
/// all: the error box (`scout_manager.cpp 1723`) and 0.
/// Original: `SCOUT_MANAGER::can_club_scout_nation` (0x7f9190, scout_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn can_club_scout_nation(_this: usize, nation: usize, club: usize) -> u32 {
    let nation = Nation(nation);
    let c = Club(club_or_current_human(club));
    if c.is_null() {
        show_error_at(SCOUT_MANAGER_CPP, 0x6bb);
        return 0;
    }
    let f = exe::financetable_get_club_finance(read_usize(G_FINANCE_TABLE), c);
    if f != 0 && read_i64(f) < 1_000_000 && c.reputation() < 5000 {
        if c.nation().actual_region() != nation.actual_region() { // outside the region
            covered!("cpk_6 scout outside the region");
            return 0;
        }
    }
    1
}

/// Removes from the manager's scout lists the scouts no longer at the club and gives each club scout without a list the
/// first free list; with the edit session open, it refreshes the scouts.
///
/// Ret 4: `SCOUT_MANAGER::sync_scout_lists(manager)`, when the staff of the human club changes (leaving the post
/// `remove_staff_from_club` and the scouts' vacancy, staff transfers and signings). Without a manager, the human whose
/// turn it is; without him, the box at line 0x1ba and 0. Of the manager's 10 searches, the scout lists
/// (`player_search_fields::LIST_TYPE` = 4) whose scout (`search_scout`) is no longer a scout (`.job_for_club()` =
/// `job_kind::SCOUT`) of the manager's club (`.club_job()`) are left without a scout (`set_search_scout` with 0;
/// without a club, all of them; with a club, those without a scout stay as they are). With a club, each of the club's 7
/// scouts (`exe::database_get_club_scouts`) that has no list goes to the first scout list without a scout. Then the
/// manager's slot (byte +0 − byte of `G_STAFF_COUNT` + 16, 0..15; out of range, the box at line 0x212 and 0): with the
/// edit session open (`[this + slot × 4 + scout_manager_fields::EDIT_SESSIONS]`), it redoes the lists' scouts
/// (`exe::searcheditsession_refresh_scout_assignments`). Returns 1.
/// Original: `SCOUT_MANAGER::sync_scout_lists` (0x7f7270, scout_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn sync_scout_lists(this: usize, manager: usize) -> u32 {
    let m = Staff(if manager != 0 { manager } else { scout_manager_current_human_manager() });
    if m.is_null() {
        show_error_at(0xa7b094, 0x1ba);
        return 0;
    }
    let club = m.club_job();
    for i in 0..10u8 {
        let l = get_search(this, i, m);
        if l == 0 || read_u8(l + player_search_fields::LIST_TYPE) != 4 {
            continue;
        }
        let o = Staff(search_scout(l));
        if !club.is_null() {
            if o.is_null() || (o.club_job() == club && o.job_for_club() == job_kind::SCOUT) {
                continue;
            }
        }
        covered!("cqa_6 list without scout");
        set_search_scout(l, 0);
    }
    if !club.is_null() {
        let mut v = [0usize; 7];
        exe::database_get_club_scouts(club, v.as_mut_ptr());
        for &s in v.iter() {
            if s == 0 {
                continue;
            }
            let mut free: i8 = -1;
            let mut has = false;
            for i in 0..10u8 {
                let l = get_search(this, i, m);
                if l == 0 || read_u8(l + player_search_fields::LIST_TYPE) != 4 {
                    continue;
                }
                if search_scout(l) == s {
                    has = true;
                    break;
                }
                if search_scout(l) == 0 && free == -1 {
                    free = i as i8;
                }
            }
            if !has && free > -1 {
                covered!("cqa_6 scout in the free list");
                set_search_scout(get_search(this, free as u8, m), s);
            }
        }
    }
    let slot = read_u8(m.addr()).wrapping_sub(read_u8(G_STAFF_COUNT)).wrapping_add(0x10) as i8;
    if !(0..=15).contains(&slot) {
        show_error_at(0xa7b094, 0x212);
        return 0;
    }
    let s = read_usize(this + slot as usize * 4 + scout_manager_fields::EDIT_SESSIONS);
    if s != 0 {
        exe::searcheditsession_refresh_scout_assignments(s);
    }
    1
}

/// Returns the player's slot in the record of the human's search that scouts his club, or 0.
///
/// Ret 4: `SCOUT_MANAGER::find_club_search_entry(p)`, from the person and search screens (0x808540, 0x813210, 0x870650,
/// 0x87a510): without the human whose turn it is or without the person's club (`.club_job()`), 0. The human's slot
/// (byte +0 − byte of `G_STAFF_COUNT` + 16, 0..15; out of range, the box at line 0x4b5 and 0). The first of the 10
/// searches (`exe::scout_manager_get_search`) with the scouted club (`player_search_fields::ASSIGNED_CLUB`) equal to
/// the person's and its record (`player_search_fields::SCOUTED_CLUB_RECORD`) gives the person's slot in it
/// (`exe::player_search_find_or_claim_player_slot` without reserving); none, 0.
/// Original: `SCOUT_MANAGER::find_club_search_entry` (0x7f8610, scout_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn find_club_search_entry(this: usize, p: usize) -> usize {
    let p = Staff(p);
    let m = scout_manager_current_human_manager();
    if m == 0 || p.club_job().is_null() {
        return 0;
    }
    let slot = read_u8(m).wrapping_sub(read_u8(G_STAFF_COUNT)).wrapping_add(0x10) as i8;
    if !(0..=15).contains(&slot) {
        show_error_at(0xa7b094, 0x4b5);
        return 0;
    }
    for i in 0..10u32 {
        let l = exe::scout_manager_get_search(this, i, m);
        // simplification: the original reads +0x190 without checking the search (would crash with 0); here a null search does not count
        if l == 0 || read_usize(l + player_search_fields::ASSIGNED_CLUB) != read_usize(p.club_job().addr()) || read_usize(exe::scout_manager_get_search(this, i, m) + player_search_fields::SCOUTED_CLUB_RECORD) == 0 {
            continue;
        }
        return exe::player_search_find_or_claim_player_slot(read_usize(exe::scout_manager_get_search(this, i, m) + player_search_fields::SCOUTED_CLUB_RECORD), p, 0);
    }
    0
}

/// Writes the translated scout list name: Short List, Player Search, Staff Search or Scout #n.
///
/// `scout_manager_write_list_name(index, text, size)`, from the SCOUT_MANAGER constructor (0x7f6760) and from the
/// search screens. The translated name (`FN_LANGLIB_SPRINTF`) of list `index`: 0 "Short List", 1 "Player Search", 2
/// "Staff Search", 3..9 "Scout #<%d - number>" with `index` − 2. Returns 1. Index outside 0..9, null text or size below
/// 50: the error box (`scout_manager.cpp 3350`) and 0.
/// Original: `scout_manager_write_list_name` (0x7fc150, scout_manager.cpp, cdecl).
pub(crate) unsafe extern "C" fn scout_manager_write_list_name(index: u32, text: usize, size: i32) -> u32 {
    // 0x66f4e0: cdecl(text, format, ...) (add esp, 8 or 0xc)
    let k = index as u8 as i8;
    if !(0..=9).contains(&k) || text == 0 || size < 0x32 {
        show_error_at(SCOUT_MANAGER_CPP, 0xd16);
        return 0;
    }
    let translate: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_LANGLIB_SPRINTF);
    match k {
        0 => translate(text, 0xa7dd94),
        1 => translate(text, 0xa7dd84),
        2 => translate(text, 0xa7dd74),
        _ => translate(text, 0xa7dd5c, k as i32 - 2),
    };
    1
}

/// Tells whether the club (or the current human's) asked to scout the player, with fewer than 3 reports and, if asked,
/// with the date already due.
///
/// Ret 0xc: `SCOUT_MANAGER::has_scout_request(player, club, so_vencidos)`: whether the club (null: that of the human
/// whose turn it is, `[G_SCREEN_RECORDS_MANAGER + 0x300 × G_SCREEN_MANAGER_CURRENT_SLOT]` `staff::CLUB_JOB`) asked for
/// the player to be scouted: binary search (`FN_CRT_BSEARCH` with 0x7fc270) by the pair (club id, player id) in the
/// requests (`scout_manager_fields::SCOUT_REQUESTS`, count `scout_manager_fields::SCOUT_REQUEST_COUNT`, 17 bytes) with
/// fewer than 3 reports (`scout_request::REPORT_COUNT`, signed); with `so_vencidos`, only if the request date
/// (`scout_request::DATE`: day, `scout_request::DATE_YEAR`: year) is before today (`G_CURRENT_DATE`, unsigned year,
/// signed day). Returns 1 or 0. Null player: the error box (`scout_manager.cpp 1498`) and 0. The original's local date
/// (`exe::date_date_54a110`) only fills the key after the pair.
/// Original: `SCOUT_MANAGER::has_scout_request` (0x7f8d70, scout_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn has_scout_request(this: usize, player: usize, club: usize, so_vencidos: u32) -> u32 {
    if player == 0 {
        show_error_at(SCOUT_MANAGER_CPP, 0x5da);
        return 0;
    }
    let mut club = club;
    if club == 0 {
        let human = Staff(read_ptr(G_SCREEN_RECORDS_MANAGER + 0x300 * (read_i16(G_SCREEN_MANAGER_CURRENT_SLOT) as isize as usize)));
        if human.is_null() {
            return 0;
        }
        club = read_ptr(human.addr() + staff::CLUB_JOB);
        if club == 0 {
            return 0;
        }
    }
    let list = read_ptr(this + scout_manager_fields::SCOUT_REQUESTS);
    let found = if list == 0 {
        0
    } else {
        let search: unsafe extern "C" fn(*const u8, usize, u32, u32, usize) -> usize = core::mem::transmute(FN_CRT_BSEARCH);
        let mut key = [0u8; 16];
        (exe::date_date_54a110((key.as_mut_ptr().add(8)) as usize) as *mut u8);
        key[4..8].copy_from_slice(&read_u32(player).to_le_bytes());
        key[0..4].copy_from_slice(&read_u32(club).to_le_bytes());
        search(key.as_ptr(), list, read_u32(this + scout_manager_fields::SCOUT_REQUEST_COUNT), 0x11, 0x7fc270)
    };
    if found == 0 {
        covered!("cpq_12 without request");
        return 0; // no request
    }
    if read_i8(found + scout_request::REPORT_COUNT) >= 3 {
        return 0;
    }
    if so_vencidos != 0 {
        let year = read_u16(found + scout_request::DATE_YEAR);
        let today = read_u16(G_CURRENT_DATE_YEAR);
        if year > today {
            return 0;
        }
        if year == today && read_i16(found + scout_request::DATE) >= read_i16(G_CURRENT_DATE) {
            return 0;
        }
    }
    1
}

/// Static initialiser of the exe (in the CRT start-up, before WinMain, with the detours already installed by the DLL
/// load): builds the global list of scouted club records `G_SCOUT_CLUB_TABLE_LIST` empty (`LLIST::LLIST`) and registers
/// its destructor (`scout_manager_static_destroy_list_b74438`, a jump to `LLIST::~LLIST`) with `exe::crt_atexit`.
/// Original: `scout_manager_static_init_list_b74438` (0x7f6730, scout_manager.cpp, cdecl).
pub(crate) unsafe extern "C" fn scout_manager_static_init_list() {
    exe::new_llist(G_SCOUT_CLUB_TABLE_LIST);
    exe::crt_atexit(FN_SCOUT_CLUB_TABLE_LIST_DESTROY);
}

/// Comparer for `scout_manager_static_init_list`: the original runs (it registers the destructor once); the copy builds
/// an empty list into a local and its 14 bytes are compared with the global's.
pub(crate) unsafe extern "C" fn compare_scout_manager_static_init_list() {
    original_fn::<unsafe extern "C" fn()>(IDX_SCOUT_MANAGER_STATIC_INIT_LIST)();
    let mut copy = [0xa5u8; 14];
    exe::new_llist(copy.as_mut_ptr() as usize);
    let orig: [u8; 14] = core::array::from_fn(|k| read_u8(G_SCOUT_CLUB_TABLE_LIST + k));
    SCOREBOARD.record(copy == orig, || format!("scout_manager_static_init_list: original={:02x?} rust={:02x?}", orig, copy));
}

/// Destroys the scout manager: the 0x2b0-byte player searches at +0 (their count in the dword before the array) go
/// through `PLAYER_SEARCH::~PLAYER_SEARCH` (`exe::crt_vector_destructor_iterator`) and the block is deleted, +0 = 0;
/// the scout request array (`scout_manager_fields::SCOUT_REQUESTS`) is freed and zeroed.
/// Original: `SCOUT_MANAGER::~SCOUT_MANAGER` (0x7f6aa0, scout_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn scout_manager_destructor(this: usize) {
    let searches = read_usize(this);
    if searches != 0 {
        exe::crt_vector_destructor_iterator(searches, 0x2b0, read_u32(searches - 4), FN_PLAYER_SEARCH_DESTRUCTOR);
        exe::crt_operator_delete(searches - 4);
        write_usize(this, 0);
    }
    let requests = read_usize(this + scout_manager_fields::SCOUT_REQUESTS);
    if requests != 0 {
        exe::crt_free(requests);
        write_usize(this + scout_manager_fields::SCOUT_REQUESTS, 0);
    }
}

/// Comparer for `scout_manager_destructor`: it frees memory, so only the original runs; checked afterwards: both
/// pointers zeroed.
pub(crate) unsafe extern "thiscall" fn compare_scout_manager_destructor(this: usize) {
    original_fn::<unsafe extern "thiscall" fn(usize)>(IDX_SCOUT_MANAGER_DESTRUCTOR)(this);
    let (s, r) = (read_usize(this), read_usize(this + scout_manager_fields::SCOUT_REQUESTS));
    SCOREBOARD.record(s == 0 && r == 0, || format!("scout_manager_destructor({:#x}): searches {:#x} requests {:#x}", this, s, r));
}

/// `scout_manager_static_destroy_list_b74438` (0x7f6750): the atexit destructor of `G_SCOUT_CLUB_TABLE_LIST`.
pub(crate) const FN_SCOUT_CLUB_TABLE_LIST_DESTROY: usize = 0x7f6750;

/// `PLAYER_SEARCH::~PLAYER_SEARCH` (0x7ae4f0, player_search.cpp; thiscall).
pub(crate) const FN_PLAYER_SEARCH_DESTRUCTOR: usize = 0x7ae4f0;

/// Builds the scout manager: no compare players, the game CD required, no edit sessions, then the saved state or 160
/// fresh player searches.
///
/// `SCOUT_MANAGER::SCOUT_MANAGER(save)`, from creating the game (0x828a9a, no save) and from loading it (0x82bb1a): the
/// compare players 1 and 2 of the 16 human managers (+0x68 and +0xa8, 16 dwords each) zeroed; the game CD required
/// (`require_game_cd`, honouring the 1080 no-CD patch at 0x7f67d1/0x7f6815); the 16 edit sessions
/// (`scout_manager_fields::EDIT_SESSIONS`) zeroed. With a save of data version 0x3e025 or later (`G_GAME_DATA_VERSION`,
/// absolute value) whose `SCOUT_MANAGER::load` answers, nothing more. Otherwise 160 searches (+8 = 0xa0), no scout
/// requests (`SCOUT_REQUESTS`, capacity +0x60 and `SCOUT_REQUEST_COUNT` = 0), the array at +0 (out of memory: the box
/// at line 0x65 and `exit(-1)`), and for human manager m (the person `G_STAFF_COUNT` − 16 + m) his 10 lists k: owner m
/// (`set_manager`), slot k (`set_slot_index`), type 1, 2, 3 and then 4 (short list, player search, staff search and
/// scouts; `set_list_type`) and the translated list name at +0xb (`scout_manager_write_list_name`, 100 bytes); his
/// selected list (`SELECTED_LISTS` + m) = 1. Returns this.
/// Original: `SCOUT_MANAGER::SCOUT_MANAGER` (0x7f6760, scout_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn new_scout_manager(this: usize, save: usize) -> usize {
    for m in 0..16 {
        write_u32(this + scout_manager_fields::COMPARE_PLAYERS_1 + m * 4, 0); // compare player 1 of human manager m
        write_u32(this + scout_manager_fields::COMPARE_PLAYERS_2 + m * 4, 0); // compare player 2
    }
    require_game_cd(SCOUT_MANAGER_CD_DRIVE_TYPE_JUMP as *const u8, SCOUT_MANAGER_CD_FOUND_TEST as *const u8);
    for m in 0..16 {
        write_u32(this + scout_manager_fields::EDIT_SESSIONS + m * 4, 0);
    }
    if save != 0 && read_i32(G_GAME_DATA_VERSION).wrapping_abs() >= 0x3e025 && scout_manager_load(this, save) != 0 {
        return this;
    }
    covered!("sx19b_4 searches built");
    write_u32(this + 8, SCOUT_MANAGER_SEARCHES);
    write_u32(this + scout_manager_fields::SCOUT_REQUEST_COUNT, 0);
    write_u32(this + scout_manager_fields::SCOUT_REQUEST_CAPACITY, 0); // the scout request capacity
    write_u32(this + scout_manager_fields::SCOUT_REQUESTS, 0);
    let searches = scout_manager_new_searches(SCOUT_MANAGER_SEARCHES, 0x65);
    write_usize(this, searches);
    for m in 0..16usize {
        let manager = staff_at((m as i32 + read_i32(G_STAFF_COUNT) - 16) as isize).addr();
        for k in 0..10u8 {
            let s = searches + (m * 10 + k as usize) * 0x2b0;
            set_manager(s, manager);
            set_slot_index(s, k as i8);
            set_list_type(s, match k { 0 => 1, 1 => 2, 2 => 3, _ => 4 }); // sx19b_4: the list types
            scout_manager_write_list_name(k as u32, s + player_search_fields::TITLE, 100); // the list name (+0xb)
        }
        write_u8(this + scout_manager_fields::SELECTED_LISTS + m, 1);
    }
    this
}

/// Comparer for `new_scout_manager`: the CD check, the allocations and the searches' load run once, so only the
/// original runs; checked afterwards on a new game: 160 searches, no requests, each human's selected list 1.
pub(crate) unsafe extern "thiscall" fn compare_new_scout_manager(this: usize, save: usize) -> usize {
    let r = original_fn::<unsafe extern "thiscall" fn(usize, usize) -> usize>(IDX_NEW_SCOUT_MANAGER)(this, save);
    let ok = save != 0 || (r == this && read_usize(this) != 0 && read_u32(this + 8) == SCOUT_MANAGER_SEARCHES
        && read_u32(this + scout_manager_fields::SCOUT_REQUEST_COUNT) == 0
        && (0..16).all(|m| read_u8(this + scout_manager_fields::SELECTED_LISTS + m) == 1));
    SCOREBOARD.record(ok, || format!("new_scout_manager({:#x}): searches {} at {:#x}", this, read_u32(this + 8), read_usize(this)));
    r
}

/// Reads scout_manager.dat from a save archive into the search array, the scout request array and the selected lists.
///
/// `SCOUT_MANAGER::load(archive)`, from the constructor with a save: the item "scout_manager.dat" (`exe::zopen`,
/// reading); the search count (+8): none leaves +0 null, otherwise a new array (out of memory: the box at line 0x37b
/// and `exit(-1)`) and each search read (`PLAYER_SEARCH::load`; failing: the box at line 0x383, the item closed and 0);
/// the request count (`SCOUT_REQUEST_COUNT`, also the capacity +0x60) and, with any, a new array of 17-byte requests
/// (`exe::crt_malloc`) read whole; the 16 selected list bytes (`SELECTED_LISTS`). The item is closed and 1 returned.
/// No archive (line 0x361) or no item (0x369): the box and 0. A short read: the box with the field's line (0x370,
/// 0x3b3: the item closed; 0x38f, 0x39f, 0x3a7: the item left open, a defect of the original) and 0.
/// Original: `SCOUT_MANAGER::load` (0x7f7bb0, scout_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn scout_manager_load(this: usize, archive: usize) -> u32 {
    if archive == 0 {
        show_error_at(SCOUT_MANAGER_CPP, 0x361);
        return 0;
    }
    let mut item = exe::zopen(archive, SCOUT_MANAGER_DAT, 0, 0x16, 4);
    if item == 0 {
        show_error_at(SCOUT_MANAGER_CPP, 0x369);
        return 0;
    }
    let fail_and_close = |item: &mut usize, line: u32| {
        show_error_at(SCOUT_MANAGER_CPP, line);
        exe::zclose(item);
        0
    };
    if exe::zread(this + 8, 4, 1, item) != 1 {
        return fail_and_close(&mut item, 0x370);
    }
    let count = read_i32(this + 8);
    if count < 1 {
        write_usize(this, 0);
    } else {
        let searches = scout_manager_new_searches(count as u32, 0x37b);
        write_usize(this, searches);
        let load: unsafe extern "thiscall" fn(usize, usize) -> u32 = core::mem::transmute(FN_PLAYER_SEARCH_LOAD);
        let mut k = 0i32;
        while k < read_i32(this + 8) {
            if load(searches + k as usize * 0x2b0, item) == 0 {
                return fail_and_close(&mut item, 0x383);
            }
            k += 1;
        }
    }
    if exe::zread(this + scout_manager_fields::SCOUT_REQUEST_COUNT, 4, 1, item) != 1 {
        show_error_at(SCOUT_MANAGER_CPP, 0x38f);
        return 0;
    }
    let requests = read_u32(this + scout_manager_fields::SCOUT_REQUEST_COUNT);
    write_u32(this + scout_manager_fields::SCOUT_REQUEST_CAPACITY, requests); // the scout request capacity
    if requests == 0 {
        write_usize(this + scout_manager_fields::SCOUT_REQUESTS, 0);
    } else {
        covered!("sx19b_4 scout requests loaded");
        let array = exe::crt_malloc(requests.wrapping_mul(0x11));
        write_usize(this + scout_manager_fields::SCOUT_REQUESTS, array);
        if array == 0 {
            show_error_at(SCOUT_MANAGER_CPP, 0x39f);
            return 0;
        }
        if exe::zread(array, 0x11, requests, item) != read_u32(this + scout_manager_fields::SCOUT_REQUEST_COUNT) {
            show_error_at(SCOUT_MANAGER_CPP, 0x3a7);
            return 0;
        }
    }
    if exe::zread(this + scout_manager_fields::SELECTED_LISTS, 1, 0x10, item) != 0x10 {
        return fail_and_close(&mut item, 0x3b3);
    }
    exe::zclose(&mut item);
    1
}

/// Comparer for `scout_manager_load`: it reads the save, so only the original runs; checked afterwards: the capacity
/// equals the request count.
pub(crate) unsafe extern "thiscall" fn compare_scout_manager_load(this: usize, archive: usize) -> u32 {
    let r = original_fn::<unsafe extern "thiscall" fn(usize, usize) -> u32>(IDX_SCOUT_MANAGER_LOAD)(this, archive);
    let (n, c) = (read_u32(this + scout_manager_fields::SCOUT_REQUEST_COUNT), read_u32(this + scout_manager_fields::SCOUT_REQUEST_CAPACITY));
    SCOREBOARD.record(r == 0 || n == c, || format!("scout_manager_load({:#x}): {} requests, capacity {}", this, n, c));
    r
}

/// Writes the search array, the scout request array and the selected lists to scout_manager.dat in a save archive.
///
/// `SCOUT_MANAGER::save(archive)`, from saving the game (0x82ea57): the item "scout_manager.dat" (`exe::zopen`,
/// writing); the search count (+8) and each search (`PLAYER_SEARCH::save`); the request count
/// (`SCOUT_REQUEST_COUNT`) and the requests (17 bytes each; neither write is checked); the 16 selected list bytes
/// (`SELECTED_LISTS`). The item is closed and 1 returned. No archive (line 0x3ce) or no item (0x3d6): the box and 0;
/// a short write of the count (0x3dd), a search that fails (0x3eb) or a short write of the lists (0x3f9): the box, the
/// item closed and 0.
/// Original: `SCOUT_MANAGER::save` (0x7f8020, scout_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn scout_manager_save(this: usize, archive: usize) -> u32 {
    if archive == 0 {
        show_error_at(SCOUT_MANAGER_CPP, 0x3ce);
        return 0;
    }
    let mut item = exe::zopen(archive, SCOUT_MANAGER_DAT, 1, 0x16, 4);
    if item == 0 {
        show_error_at(SCOUT_MANAGER_CPP, 0x3d6);
        return 0;
    }
    let fail_and_close = |item: &mut usize, line: u32| {
        show_error_at(SCOUT_MANAGER_CPP, line);
        exe::zclose(item);
        0
    };
    if exe::zwrite(this + 8, 4, 1, item) != 1 {
        return fail_and_close(&mut item, 0x3dd);
    }
    let save: unsafe extern "thiscall" fn(usize, usize) -> u32 = core::mem::transmute(FN_PLAYER_SEARCH_SAVE);
    let mut k = 0i32;
    while k < read_i32(this + 8) {
        if save(read_usize(this) + k as usize * 0x2b0, item) == 0 {
            return fail_and_close(&mut item, 0x3eb);
        }
        k += 1;
    }
    exe::zwrite(this + scout_manager_fields::SCOUT_REQUEST_COUNT, 4, 1, item);
    exe::zwrite(read_usize(this + scout_manager_fields::SCOUT_REQUESTS), 0x11, read_u32(this + scout_manager_fields::SCOUT_REQUEST_COUNT), item);
    if exe::zwrite(this + scout_manager_fields::SELECTED_LISTS, 1, 0x10, item) != 0x10 { // sx19b_4: the selected lists written
        return fail_and_close(&mut item, 0x3f9);
    }
    exe::zclose(&mut item);
    1
}

/// Comparer for `scout_manager_save`: it writes the save, so only the original runs.
pub(crate) unsafe extern "thiscall" fn compare_scout_manager_save(this: usize, archive: usize) -> u32 {
    original_fn::<unsafe extern "thiscall" fn(usize, usize) -> u32>(IDX_SCOUT_MANAGER_SAVE)(this, archive)
}

/// A new array of `count` player searches (`operator new` with the count in the dword before them, each built by
/// `PLAYER_SEARCH::PLAYER_SEARCH`); out of memory: the scout_manager.cpp "Error" box at `line`, the fatal cleanup and
/// `exit(-1)`.
pub(crate) unsafe fn scout_manager_new_searches(count: u32, line: u32) -> usize {
    let block = exe::crt_operator_new(count.wrapping_mul(0x2b0).wrapping_add(4));
    if block != 0 {
        write_u32(block, count);
        exe::crt_vector_constructor_iterator(block + 4, 0x2b0, count, FN_PLAYER_SEARCH_CONSTRUCT, FN_PLAYER_SEARCH_DESTRUCT);
        return block + 4;
    }
    show_error_at(SCOUT_MANAGER_CPP, line);
    exe::game_fatal_cleanup();
    exe::shared_noop_ret0_5a8f60();
    exe::crt_exit(-1);
    0
}

/// "E:\dev\CM3\cm3 00-01\cm3\code\scout_manager.cpp" (the error box) and "scout_manager.dat" (its save archive item).
pub(crate) const SCOUT_MANAGER_CPP: usize = 0xa7b094;

pub(crate) const SCOUT_MANAGER_DAT: usize = 0xa7b0c4;

/// `PLAYER_SEARCH::PLAYER_SEARCH` (0x7ae390) and `PLAYER_SEARCH::~PLAYER_SEARCH` (0x7ae4f0), the vector iterators'
/// element constructor and destructor (thiscall).
pub(crate) const FN_PLAYER_SEARCH_CONSTRUCT: usize = 0x7ae390;

pub(crate) const FN_PLAYER_SEARCH_DESTRUCT: usize = 0x7ae4f0;

/// `PLAYER_SEARCH::load` (0x7b17e0) and `PLAYER_SEARCH::save` (0x7b2360): thiscall(search, archive item), ret 4.
pub(crate) const FN_PLAYER_SEARCH_LOAD: usize = 0x7b17e0;

pub(crate) const FN_PLAYER_SEARCH_SAVE: usize = 0x7b2360;

/// The 1080 exe's no-CD patch in this constructor: the drive type's `jne` and the found test.
pub(crate) const SCOUT_MANAGER_CD_DRIVE_TYPE_JUMP: usize = 0x7f67d1;

pub(crate) const SCOUT_MANAGER_CD_FOUND_TEST: usize = 0x7f6815;

/// Ten player searches for each of the sixteen human managers (0x2b0 bytes each).
pub(crate) const SCOUT_MANAGER_SEARCHES: u32 = 0xa0;

/// Writes the headline or body of a scout report news item (0x138e): who watched the player and where, what each
/// scout thinks of him and whether he can play here.
///
/// `SCOUT_MANAGER::write_scout_report_news_text(news, body, out)` reads the slots (`ScoutReportNews`). The player's
/// name in full (style 1) and short (style 5), always. Headline (short name): one scout "<player> impresses scout"
/// (0xa7dd2c, mode 2) or "Scout report on <player>" (0xa710f4); otherwise "Scouts impressed by" (0xa7dcf8, mode 2)
/// or "Scouts watch" (0xa7dccc); the player's link (0x7d7) when his names match. Body, into `NEWS_TEXT_BUFFER`:
/// - the position's name (`exe::write_position_name`, its gender); for a news item with the 0x420e9 marker and the
///   first scout's verdicts 3..5, the player's description instead (`exe::write_player_description`);
/// - the watch sentence (`scout_watch_sentence`), set as the text; with a stage, the stage's link (0x7d0) to the
///   competition;
/// - the opinions, appended (`lone_scout_opinion`, `scouts_opinions`);
/// - the eligibility, appended when written (`scout_eligibility_note`);
/// - the links: the player in full and short (0x7d7) when his names match; with a match the first club (0x7d5), the
///   score (0x7d3) when the fixture still matches (`exe::match_stats_fixture_entry_matches`) and the second club;
///   each scout in full and short when his names match.
/// Original: `SCOUT_MANAGER::write_scout_report_news_text` (0x7f9d10, scout_manager.cpp, thiscall, ret 0xc; `this` is not
/// used). Defect of the original: with several scouts, only the first check of each scout's category (verdict 5)
/// reads his own verdicts; the others read the first scout's.
pub(crate) unsafe extern "thiscall" fn write_scout_report_news_text(_this: usize, news: usize, body: u32, out: usize) {
    let r = ScoutReportNews::read(news);
    let buf = NEWS_TEXT_BUFFER;
    let (mut full, mut short) = ([0u8; 0xc8], [0u8; 0xc8]);
    r.player_name(&mut full, 1);
    r.player_name(&mut short, 5);
    let sp = short.as_ptr() as usize;
    if body == 0 {
        covered!("sbB_2 scout report headline");
        let tpl = match (r.count == 1, r.mode == 2) {
            (true, true) => 0xa7dd2c,   // "<player> impresses scout"
            (true, false) => 0xa710f4,  // "Scout report on <player>"
            (false, true) => 0xa7dcf8,  // "Scouts impressed by <player>"
            (false, false) => 0xa7dccc, // "Scouts watch <player>"
        };
        story_lang!(buf, tpl, sp);
        exe::text_set_string(out, buf as *const u8);
        if r.player_matches() {
            exe::text_add_link(out, short.as_ptr(), 0x7d7, r.player());
        }
        return;
    }
    covered!("sbB_2 scout report body");
    let mut position = [0u8; 0xc8];
    let pp = position.as_mut_ptr() as usize;
    let mut gender = exe::write_position_name(r.position, pp, 0xc8, 1);
    if !r.unmarked && ((3..=5).contains(&r.verdict[0]) || (3..=5).contains(&r.other_verdict[0])) {
        // the original passes a dword whose low byte is the gender and the rest the position mask's upper bytes
        gender = exe::write_player_description(read_i32(r.person.as_ptr() as usize + record_holder::STAFF_ID), r.position, r.strengths, pp, 0xc8,
            (r.position & 0xffff_ff00) | gender as u32, 1);
    }
    let words = ScoutWatchWords { full: full.as_ptr() as usize, position: pp, gender: gender as i8 as i32 };
    let mut score = [0u8; 0xc8];
    scout_watch_sentence(&r, &words, &mut score, out);
    if r.count == 1 {
        lone_scout_opinion(&r, out);
    } else {
        scouts_opinions(&r, sp, out);
    }
    scout_eligibility_note(&r, sp, out);
    if r.player_matches() {
        exe::text_add_link(out, full.as_ptr(), 0x7d7, r.player());
        exe::text_add_link(out, short.as_ptr(), 0x7d7, r.player());
    }
    if r.has_match != 0 {
        let (c1, c2) = (Club(r.game.club()), Club(r.game.opponent()));
        exe::text_add_link(out, (c1.addr() + club::NAME) as *const u8, 0x7d5, c1);
        let g = r.game.0.as_ptr() as usize;
        if exe::match_stats_fixture_entry_matches(read_usize(G_MATCH_STATS), r.game.fixture() as i32, read_i32(g + club_match_record::CLUB_ID), read_i32(g + club_match_record::OPPONENT_ID),
            read_i32(g), read_i32(g + 2)) != 0 {
            exe::text_add_link(out, score.as_ptr(), 0x7d3, r.game.fixture() as usize);
        }
        exe::text_add_link(out, (c2.addr() + club::NAME) as *const u8, 0x7d5, c2);
    }
    let (mut s_short, mut s_full) = ([0u8; 0xc8], [0u8; 0xc8]);
    for k in 0..r.count.clamp(0, 10) as usize {
        r.scout_name(k, s_short.as_mut_ptr() as usize, 5);
        r.scout_name(k, s_full.as_mut_ptr() as usize, 1);
        let s = r.scouts[k];
        let person = staff_at(s[3] as i32 as isize);
        if (s[3] as i32) > -1 && exe::database_staff_matches_names(person, s[0], s[1], s[2], 0usize) != 0 {
            exe::text_add_link(out, s_full.as_ptr(), 0x7d7, person);
            exe::text_add_link(out, s_short.as_ptr(), 0x7d7, person);
        }
    }
}

/// Comparer for `write_scout_report_news_text` (`compare_text_writer`).
pub(crate) unsafe extern "thiscall" fn compare_write_scout_report_news_text(this: usize, news: usize, body: u32, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_WRITE_SCOUT_REPORT_NEWS_TEXT);
    compare_text_writer(out, || o(this, news, body, out), |t| write_scout_report_news_text(this, news, body, t),
        || format!("write_scout_report_news_text(body {}, scouts {}, mode {})", body, exe::newsitem_get_slot(news, 0) as i32,
            exe::newsitem_get_slot(news, 1) as i32));
}

/// The first paragraph of the body, set as the text: who watched the player, and the match (its score "<more>-<fewer>"
/// into `score`, for the link).
///
/// Without a match: "<scout> has been watching <age> year old <position> <player> during recent weeks." (0xa7dc34) or
/// "<three> of your scouts have been watching ..." (0xa7db94, the count in words, `exe::utils_number_to_words`). With a
/// match, the score and the result for the first club (win, draw, defeat; goals compared signed): without a round,
/// a stage or a reserve flag `SCOUT_MATCH_TEXTS`; otherwise the stage's name (reserve: "reserve" with gender 0x64; else
/// `exe::comp_util_format_comp_stage_round_label`, "Friendly" lower-cased, its gender
/// `exe::comp_util_get_label_gender`) and `SCOUT_STAGE_MATCH_TEXTS`, then the stage's link (0x7d0) to the competition.
/// The clubs by their gender and full name; one scout by his full name, several by the count in words with the age,
/// the position and its gender. The draws with a stage take the stage's gender twice, except the several-scouts mode 2
/// one.
pub(crate) unsafe fn scout_watch_sentence(r: &ScoutReportNews, w: &ScoutWatchWords, score: &mut [u8; 0xc8], out: usize) {
    let buf = NEWS_TEXT_BUFFER;
    let one = r.count == 1;
    let mut scout = [0u8; 0xc8];
    let mut count_words = [0u8; 0x32];
    let (sc, cw) = (scout.as_mut_ptr() as usize, count_words.as_mut_ptr() as usize);
    let who = |scout_name: bool| {
        if scout_name {
            r.scout_name(0, sc, 1);
        } else {
            exe::utils_number_to_words(r.count, cw as *mut u8, 0x32, 0);
        }
    };
    let (pg, age) = (w.gender, r.age as i32);
    if r.has_match == 0 {
        covered!("sbB_2 no match");
        if one {
            who(true);
            story_lang!(buf, 0xa7dc34, pg, pg, sc, age, w.position, w.full);
        } else {
            who(false);
            story_lang!(buf, 0xa7db94, pg, pg, cw, age, w.position, w.full);
        }
        exe::text_set_string(out, buf as *const u8);
        return;
    }
    let g = r.game.0.as_ptr() as usize;
    let staged = read_u16(g + club_match_record::ROUND_PREFIX) != 0 || read_u16(g + club_match_record::ROUND_NAME) != 0 || r.reserve_match != 0;
    let scp = score.as_mut_ptr() as usize;
    let (goals1, goals2) = r.game.goals();
    story_crt!(scp, 0x98c114, goals1.max(goals2) as i32, goals1.min(goals2) as i32); // "%d-%d"
    let (c1, c2) = (Club(r.game.club()), Club(r.game.opponent()));
    let (g1, g2) = (c1.gender_name() as i32, c2.gender_name() as i32);
    let (n1, n2) = (c1.addr() + club::NAME, c2.addr() + club::NAME);
    let result = if goals1 > goals2 { 0 } else if goals1 == goals2 { 1 } else { 2 };
    let mode = (r.mode != 2) as usize;
    if !staged {
        covered!("sbB_2 match");
        if one {
            who(true);
            story_lang!(buf, SCOUT_MATCH_TEXTS[0][mode][result], 0x64, 0x64, g1, g1, g2, g2, w.full, sc, n1, scp, n2);
        } else {
            who(false);
            story_lang!(buf, SCOUT_MATCH_TEXTS[1][mode][result], pg, pg, g1, g1, g2, g2, cw, age, w.position, w.full, n1, scp, n2);
        }
        exe::text_set_string(out, buf as *const u8);
        return;
    }
    covered!("sbB_2 match with a stage");
    let mut stage = [0u8; 0xc8];
    let stp = stage.as_mut_ptr() as usize;
    let sg = if r.reserve_match != 0 {
        story_lang!(stp, 0xa74bd0); // "reserve"
        0x64
    } else {
        let (round, phase) = (read_u32(g + club_match_record::ROUND_PREFIX), read_u32(g + club_match_record::ROUND_NAME));
        exe::comp_util_format_comp_stage_round_label(0usize, round, phase, 1, stage.as_mut_ptr(), 0xc8);
        if stage[..9] == *b"Friendly\0" {
            stage[0] = b'f'; // "Friendly" -> "friendly"
        }
        exe::comp_util_get_label_gender(0, round, phase, 1) as i8 as i32
    };
    let tpl = SCOUT_STAGE_MATCH_TEXTS[!one as usize][mode][result];
    if one {
        who(true);
        if result == 1 {
            story_lang!(buf, tpl, 0x64, 0x64, g1, g1, sg, sg, g2, g2, w.full, sc, n1, scp, stp, n2);
        } else {
            story_lang!(buf, tpl, 0x64, 0x64, g1, g1, sg, g2, g2, w.full, sc, n1, scp, stp, n2);
        }
    } else {
        who(false);
        if result == 1 && mode == 1 {
            story_lang!(buf, tpl, pg, pg, g1, g1, sg, sg, g2, g2, cw, age, w.position, w.full, n1, scp, stp, n2);
        } else {
            story_lang!(buf, tpl, pg, pg, g1, g1, sg, g2, g2, cw, age, w.position, w.full, n1, scp, stp, n2);
        }
    }
    exe::text_set_string(out, buf as *const u8);
    exe::text_add_link(out, stage.as_ptr(), 0x7d0, r.game.comp());
}

/// The opinion of a lone scout, appended, by his two verdicts (a = value / 8, c = value % 8), checked in this order: a 5
/// "recommended as an excellent signing"; c 5 (a 3 or more, or below 3); a 4; c 4; a 3; c 3; then with his short name a
/// 2, c 2, a 1; else "not good enough to play for <club>" with the report club's short gender and short name.
pub(crate) unsafe fn lone_scout_opinion(r: &ScoutReportNews, out: usize) {
    let buf = NEWS_TEXT_BUFFER;
    let mut scout = [0u8; 0xc8];
    let sc = scout.as_mut_ptr() as usize;
    r.scout_name(0, sc, 5);
    let (a, c) = (r.verdict[0], r.other_verdict[0]);
    covered!("sbB_2 lone scout opinion");
    let tpl = if a == 5 {
        0xa7c800 // "He is recommended as an excellent signing."
    } else if c == 5 {
        if a >= 3 { 0xa7c7ac } else { 0xa7c76c }
    } else if a == 4 {
        0xa7c744
    } else if c == 4 {
        0xa7c70c
    } else if a == 3 {
        0xa7c6dc
    } else if c == 3 {
        0xa7c6ac
    } else {
        let tpl = if a == 2 {
            0xa7c654 // "<scout> feels the player may be a useful addition to your squad."
        } else if c == 2 {
            0xa7c5ec
        } else if a == 1 {
            0xa7c598
        } else {
            let club = r.club();
            let g = club.short_gender_name() as i8 as i32;
            story_lang!(buf, 0xa7c51c, g, g, sc, club.addr() + club::SHORT_NAME); // "<scout> does not believe ... <club>"
            exe::text_append_string(out, buf);
            return;
        };
        story_lang!(buf, tpl, sc);
        exe::text_append_string(out, buf);
        return;
    };
    story_lang!(buf, tpl);
    exe::text_append_string(out, buf);
}

/// The opinions of several scouts, one paragraph per category in order (`scout_category`), appended: one scout of
/// the category by his full name (`SCOUT_OPINION_TEXTS`; category 10 "not good enough to play for <club>", the report
/// club's short gender and short name); several by the list of their full names (`SCOUT_NAME_LISTS`) and
/// `SCOUTS_OPINION_TEXTS` (2 or more than 2; category 10: 0xa7b190 with 0x64 twice, 0xa7b254, with the player's short
/// name and the club). The lone scout's buffer is kept between categories, as the original's.
pub(crate) unsafe fn scouts_opinions(r: &ScoutReportNews, player: usize, out: usize) {
    let buf = NEWS_TEXT_BUFFER;
    let mut lone = [0u8; 0xc8];
    let scout = lone.as_mut_ptr() as usize;
    let n = r.count.clamp(0, 10) as usize;
    let mut category = [0u8; 10];
    let mut per = [0i8; 11];
    for k in 0..n {
        category[k] = scout_category(r, k);
        per[category[k] as usize] += 1;
    }
    let club = r.club();
    let (cg, cn) = (club.short_gender_name() as i8 as i32, club.addr() + club::SHORT_NAME);
    for cat in 0..11u8 {
        let many = per[cat as usize];
        if many == 1 {
            if let Some(k) = (0..n).find(|&k| category[k] == cat) {
                r.scout_name(k, scout, 1);
            }
            if cat < 10 {
                story_lang!(buf, SCOUT_OPINION_TEXTS[cat as usize], scout);
            } else {
                story_lang!(buf, 0xa7c10c, cg, cg, scout, cn); // "<scout> does not believe ... <club>"
            }
        } else if many > 1 {
            covered!("sbB_2 scouts opinions");
            let mut names = [[0u8; 0xc8]; 10];
            let mut j = 0;
            for k in (0..n).filter(|&k| category[k] == cat) {
                r.scout_name(k, names[j].as_mut_ptr() as usize, 1);
                j += 1;
            }
            let nm = |j: usize| names[j].as_ptr() as usize;
            let mut list = [0u8; 0x3e8];
            let lp = list.as_mut_ptr() as usize;
            match many {
                2 => story_lang!(lp, SCOUT_NAME_LISTS[0], nm(0), nm(1)),
                3 => story_lang!(lp, SCOUT_NAME_LISTS[1], nm(0), nm(1), nm(2)),
                4 => story_lang!(lp, SCOUT_NAME_LISTS[2], nm(0), nm(1), nm(2), nm(3)),
                5 => story_lang!(lp, SCOUT_NAME_LISTS[3], nm(0), nm(1), nm(2), nm(3), nm(4)),
                6 => story_lang!(lp, SCOUT_NAME_LISTS[4], nm(0), nm(1), nm(2), nm(3), nm(4), nm(5)),
                _ => story_lang!(lp, SCOUT_NAME_LIST_7, nm(0), nm(1), nm(2), nm(3), nm(4), nm(5), nm(6)),
            }
            if cat < 10 {
                let (two, more) = SCOUTS_OPINION_TEXTS[cat as usize];
                story_lang!(buf, if many > 2 { more } else { two }, lp);
            } else if many > 2 {
                story_lang!(buf, 0xa7b254, cg, cg, lp, player, cn);
            } else {
                story_lang!(buf, 0xa7b190, 0x64, 0x64, cg, cg, lp, player, cn);
            }
        } else {
            continue;
        }
        exe::text_append_string(out, buf);
    }
}

/// The eligibility paragraph, appended when written: 1 the work permit (granted or not; one scout without names,
/// several with the player's short name when granted); 2 the passport of the player's second nation ("British" for
/// England, Wales, Scotland and Northern Ireland, else its adjective, form 0x15) with his short name; else none.
pub(crate) unsafe fn scout_eligibility_note(r: &ScoutReportNews, player: usize, out: usize) {
    let buf = NEWS_TEXT_BUFFER;
    match r.eligibility {
        1 => {
            covered!("sbB_2 work permit");
            match (r.work_permit != 0, r.count == 1) {
                (true, true) => story_lang!(buf, 0xa711d0),
                (true, false) => story_lang!(buf, 0xa7b124, player),
                (false, true) => story_lang!(buf, 0xa71180),
                (false, false) => story_lang!(buf, 0xa7b0d8),
            }
        }
        2 => {
            covered!("sbB_2 passport");
            let nation = r.player().second_nation();
            let key = read_u32(nation.addr());
            let mut adjective = [0u8; 0xc8];
            let adj = adjective.as_mut_ptr() as usize;
            if [KEY_NATION_ENGLAND, KEY_NATION_WALES, KEY_NATION_SCOTLAND, KEY_NATION_NORTHERN_IRELAND].iter().any(|&k| key == read_u32(k)) {
                story_lang!(adj, 0xa712ac, 0xad9c64); // "British"
            } else {
                exe::nation_get_nationality_adjective(nation, adj, 0xc8, 0x15);
            }
            story_lang!(buf, 0xa71224, 0x64, 0x64, player, adj);
        }
        _ => write_u8(buf, 0),
    }
    if read_u8(buf) != 0 {
        exe::text_append_string(out, buf);
    }
}

/// The category of each scout of a multi-scout report: 0 his verdict 5, then by the FIRST scout's verdicts (the
/// original's defect) 1 a ≥ 3 and c 5, 2 a < 3 and c 5, 3 a 4, 4 c 4, 5 a 3, 6 c 3, 7 a 2, 8 c 2, 9 a 1, 10 else.
pub(crate) unsafe fn scout_category(r: &ScoutReportNews, k: usize) -> u8 {
    if r.verdict[k] == 5 {
        return 0;
    }
    let (a, c) = (r.verdict[0], r.other_verdict[0]);
    match () {
        _ if a >= 3 && c == 5 => 1,
        _ if a < 3 && c == 5 => 2,
        _ if a == 4 => 3,
        _ if c == 4 => 4,
        _ if a == 3 => 5,
        _ if c == 3 => 6,
        _ if a == 2 => 7,
        _ if c == 2 => 8,
        _ if a == 1 => 9,
        _ => 10,
    }
}

/// The slots of a scout report news item (0x138e), in the order `send_scout_report_news` writes them and
/// `write_scout_report_news_text` reads them.
pub(crate) struct ScoutReportNews {
    /// slot 0: how many scouts report (up to 3 from the sender; the copy reads at most 10, the original's array).
    pub(crate) count: i32,
    /// slot 1: `scout_report::REPORT_MODE` (2: the player impressed).
    pub(crate) mode: i32,
    /// the player's name ref (four ids, `read_staff_name_ref_from_news`) and the birth date behind it.
    pub(crate) person: [u8; 0x18],
    pub(crate) age: i8,
    pub(crate) position: u32,
    /// the club the report is for (`scout_report::CLUB_ID`).
    pub(crate) club_id: i32,
    /// the match record (`read_match_record_from_news`) and whether there was a match.
    pub(crate) game: BanMatch,
    pub(crate) has_match: u32,
    /// `scout_report::LEAGUE_MATCH`: the match was a reserve one ("reserve" as its stage).
    pub(crate) reserve_match: u32,
    /// `scout_report::ELIGIBILITY_NOTE`: 1 the work permit, 2 the passport.
    pub(crate) eligibility: i8,
    pub(crate) work_permit: u32,
    /// each scout: his name ref (three name ids and his id).
    pub(crate) scouts: [[u32; 4]; 10],
    /// each scout's two verdicts: the report value / 8 and % 8 (signed).
    pub(crate) verdict: [i8; 10],
    pub(crate) other_verdict: [i8; 10],
    /// the slot after the scouts is not the 0x420e9 marker (an older news item).
    pub(crate) unmarked: bool,
    pub(crate) strengths: u32,
}

impl ScoutReportNews {
    pub(crate) unsafe fn read(news: usize) -> Self {
        let mut idx: u8 = 0;
        let next = |idx: &mut u8| {
            let k = *idx;
            *idx = idx.wrapping_add(1);
            exe::newsitem_get_slot(news, k as u32)
        };
        let count = next(&mut idx) as i32;
        let mode = next(&mut idx) as i32;
        let mut person = [0u8; 0x18];
        person[0x10..].copy_from_slice(&BAN_DEFAULT_DATE);
        exe::read_staff_name_ref_from_news(news, &mut idx, person.as_mut_ptr());
        let age = next(&mut idx) as i8;
        let position = next(&mut idx);
        let club_id = next(&mut idx) as i32;
        let mut game = BanMatch([0u8; 0x20]);
        game.0[..8].copy_from_slice(&BAN_DEFAULT_DATE);
        exe::read_match_record_from_news(news, &mut idx, game.0.as_mut_ptr());
        let has_match = next(&mut idx);
        let reserve_match = next(&mut idx);
        let eligibility = next(&mut idx) as i8;
        let work_permit = next(&mut idx);
        let mut r = ScoutReportNews { count, mode, person, age, position, club_id, game, has_match, reserve_match, eligibility,
            work_permit, scouts: [[0; 4]; 10], verdict: [0; 10], other_verdict: [0; 10], unmarked: false, strengths: 0 };
        // ponytail: the original's arrays hold 10 scouts; the sender writes at most 3
        for k in 0..count.clamp(0, 10) as usize {
            let id = next(&mut idx);
            r.scouts[k] = [next(&mut idx), next(&mut idx), next(&mut idx), id];
            let v = next(&mut idx) as i32;
            r.verdict[k] = (v / 8) as i8;
            r.other_verdict[k] = (v % 8) as i8;
        }
        r.unmarked = next(&mut idx) != 0x420e9;
        r.strengths = next(&mut idx);
        r
    }

    pub(crate) unsafe fn player(&self) -> Staff {
        staff_at(read_i32(self.person.as_ptr() as usize + record_holder::STAFF_ID) as isize)
    }

    /// The player's name (style 1 full, 5 short) into a 0xc8-byte buffer.
    pub(crate) unsafe fn player_name(&self, buf: &mut [u8; 0xc8], style: u32) {
        let p = self.person.as_ptr() as usize;
        exe::database_format_name_from_ids(read_u32(p), read_u32(p + 4), read_u32(p + 8), buf.as_mut_ptr(), 0xc8, style, read_u32(p + record_holder::STAFF_ID));
    }

    /// The player's id is set and his names still match.
    pub(crate) unsafe fn player_matches(&self) -> bool {
        let p = self.person.as_ptr() as usize;
        read_i32(p + record_holder::STAFF_ID) > -1 && exe::database_staff_matches_names(self.player(), read_u32(p), read_u32(p + 4), read_u32(p + 8), p + record_holder::DATE) != 0
    }

    /// Scout `k`'s name (style 1 full, 5 short) into a 0xc8-byte buffer.
    pub(crate) unsafe fn scout_name(&self, k: usize, buf: usize, style: u32) {
        let s = self.scouts[k];
        exe::database_format_name_from_ids(s[0], s[1], s[2], buf as *mut u8, 0xc8, style, s[3]);
    }

    /// The report's club (`club_id`).
    pub(crate) unsafe fn club(&self) -> Club {
        club_at(self.club_id as isize)
    }
}

/// The opinion of one scout of a category (`scout_category` 0..9) in a multi-scout report; category 10 is the "not
/// good enough" one.
pub(crate) const SCOUT_OPINION_TEXTS: [u32; 10] = [0xa7c4cc, 0xa7c458, 0xa7c3f8, 0xa7c3b0, 0xa7c358, 0xa7c308, 0xa7c2b8, 0xa7c258, 0xa7c1e8, 0xa7c18c];

/// The opinion of several scouts of a category (0..9): (two scouts, more than two).
pub(crate) const SCOUTS_OPINION_TEXTS: [(u32, u32); 10] = [(0xa7bc0c, 0xa7bc78), (0xa7bae0, 0xa7bb70), (0xa7b9dc, 0xa7ba58), (0xa7b904, 0xa7b968),
    (0xa7b80c, 0xa7b880), (0xa7b730, 0xa7b798), (0xa7b64c, 0xa7b6b8), (0xa7b548, 0xa7b5c4), (0xa7b41c, 0xa7b4a8), (0xa7b310, 0xa7b390)];

/// The list of 2, 3, 4, 5, 6 scout names ("A and B", "A, B and C", ...), and of 7 for any other number.
pub(crate) const SCOUT_NAME_LISTS: [u32; 5] = [0xa7c0c0, 0xa7c04c, 0xa7bfb4, 0xa7bef4, 0xa7be04];

pub(crate) const SCOUT_NAME_LIST_7: u32 = 0xa7bcf0;

/// The watch sentence by the result (win, draw, defeat) of a match without a stage: [one scout, several][mode 2 or not].
pub(crate) const SCOUT_MATCH_TEXTS: [[[u32; 3]; 2]; 2] = [
    [[0xa7dae4, 0xa7d7d8, 0xa7d4c0], [0xa7da34, 0xa7d728, 0xa7d404]], // "<player> was spotted / watched by scout <scout> during ..."
    [[0xa7d954, 0xa7d648, 0xa7d318], [0xa7d888, 0xa7d57c, 0xa7d240]], // "<three> of your scouts were impressed with / watched ..."
];

/// The same with the match's stage: [one scout, several][mode 2 or not].
pub(crate) const SCOUT_STAGE_MATCH_TEXTS: [[[u32; 3]; 2]; 2] = [
    [[0xa7d180, 0xa7ce34, 0xa7cae0], [0xa7d0c0, 0xa7cd74, 0xa7ca14]],
    [[0xa7cfd0, 0xa7cc88, 0xa7c918], [0xa7cef4, 0xa7cbac, 0xa7c830]],
];

/// The player's full name, his position's text and its gender, for the watch sentence.
pub(crate) struct ScoutWatchWords {
    pub(crate) full: usize,
    pub(crate) position: usize,
    pub(crate) gender: i32,
}

/// Adds a player to a human manager's shortlist, through the open edit session when one exists.
///
/// `SCOUT_MANAGER::add_to_shortlist(person, manager)` (thiscall, ret 8), from the player screens (0x8898e5,
/// 0x88b0a8, 0x8be9ad, 0x8f49a9...). Without a manager, the human whose turn it is (`scout_manager_current_human_manager`).
/// With his edit session open (`scout_manager_fields::EDIT_SESSIONS` + 4 × slot), its answer
/// (`SearchEditSession::add_player_to_short_list`); otherwise the first of his 10 searches (`scout_record`) of type 1
/// (`player_search_fields::LIST_TYPE`, the short list) takes the player (`PLAYER_SEARCH::add_player`) and 1 is
/// returned; none: 0. No person (line 0x273), no manager (0x27d) or a slot outside 0..15 (0x287): the error box
/// (`scout_manager.cpp`) and 0.
/// Original: `SCOUT_MANAGER::add_to_shortlist` (0x7f75f0, scout_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn add_to_shortlist(this: usize, person: usize, manager: usize) -> u32 {
    match shortlist_change(this, person, manager, FN_SESSION_ADD_TO_SHORT_LIST, FN_SEARCH_ADD_PLAYER) {
        Some(r) => r,
        None => {
            person_manager_error_box(person, manager, [0x273, 0x27d, 0x287]);
            0
        }
    }
}

/// Comparer for `add_to_shortlist`: the player can be added once, so only the original runs; checked afterwards: a
/// player it answered 1 for is on the shortlist (`is_player_shortlisted`).
pub(crate) unsafe extern "thiscall" fn compare_add_to_shortlist(this: usize, person: usize, manager: usize) -> u32 {
    let r = original_fn::<unsafe extern "thiscall" fn(usize, usize, usize) -> u32>(IDX_ADD_TO_SHORTLIST)(this, person, manager);
    if r == 1 {
        let on = is_player_shortlisted(this, person, manager);
        SCOREBOARD.record(on == 1, || format!("SCOUT_MANAGER::add_to_shortlist (player screen, person {}): answered 1, on the shortlist {}", read_i32(person), on));
    }
    r
}

/// Removes a player from a human manager's shortlist, through the open edit session when one exists.
///
/// `SCOUT_MANAGER::remove_from_shortlist(person, manager)` (thiscall, ret 8), from the player screens (0x8c9d11,
/// 0x8f4c24). As `add_to_shortlist`, with `SearchEditSession::remove_player_from_short_list` and
/// `PLAYER_SEARCH::remove_player`; the error boxes at lines 0x31e, 0x328 and 0x332, and 0.
/// Original: `SCOUT_MANAGER::remove_from_shortlist` (0x7f7a20, scout_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn remove_from_shortlist(this: usize, person: usize, manager: usize) -> u32 {
    match shortlist_change(this, person, manager, FN_SESSION_REMOVE_FROM_SHORT_LIST, FN_SEARCH_REMOVE_PLAYER) {
        Some(r) => r,
        None => {
            person_manager_error_box(person, manager, [0x31e, 0x328, 0x332]);
            0
        }
    }
}

/// Comparer for `remove_from_shortlist`: only the original runs; checked afterwards: a player it answered 1 for is
/// off the shortlist.
pub(crate) unsafe extern "thiscall" fn compare_remove_from_shortlist(this: usize, person: usize, manager: usize) -> u32 {
    let r = original_fn::<unsafe extern "thiscall" fn(usize, usize, usize) -> u32>(IDX_REMOVE_FROM_SHORTLIST)(this, person, manager);
    if r == 1 {
        let on = is_player_shortlisted(this, person, manager);
        SCOREBOARD.record(on == 0, || format!("SCOUT_MANAGER::remove_from_shortlist (player screen, person {}): answered 1, on the shortlist {}", read_i32(person), on));
    }
    r
}

/// Stores a player as compare player 1 or 2 of a human manager, swapping the two when he already holds the other place.
///
/// `SCOUT_MANAGER::set_compare_player(person, manager, which)` (thiscall, ret 0xc), from the player comparison screen
/// (0x8f45c3). Without a manager, the human whose turn it is. Compare player 1 at +0x68 and 2 at +0xa8 (+ 4 × slot):
/// see `compare_players_after`. Returns 1. No person (line 0x2b7), no manager (0x2c1) or a slot outside 0..15
/// (0x2cb): the error box (`scout_manager.cpp`) and 0.
/// Original: `SCOUT_MANAGER::set_compare_player` (0x7f7780, scout_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn set_compare_player(this: usize, person: usize, manager: usize, which: u32) -> u32 {
    let m = if manager != 0 { manager } else { scout_manager_current_human_manager() };
    let slot = if person != 0 && m != 0 { human_slot(m) } else { None };
    let Some(i) = slot else {
        person_manager_error_box(person, manager, [0x2b7, 0x2c1, 0x2cb]);
        return 0;
    };
    let (a, b) = (this + scout_manager_fields::COMPARE_PLAYERS_1 + i * 4, this + scout_manager_fields::COMPARE_PLAYERS_2 + i * 4); // compare players 1 and 2 of the slot
    let (p1, p2) = compare_players_after(read_usize(a), read_usize(b), person, which as i8);
    write_usize(a, p1); // sx19b_6: compare player 1
    write_usize(b, p2);
    1
}

/// Comparer for `set_compare_player`: the expected pair is planned first, then only the original runs and both places
/// are checked.
pub(crate) unsafe extern "thiscall" fn compare_set_compare_player(this: usize, person: usize, manager: usize, which: u32) -> u32 {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, usize, u32) -> u32>(IDX_SET_COMPARE_PLAYER);
    let m = if manager != 0 { manager } else { scout_manager_current_human_manager() };
    let Some(i) = (if person != 0 && m != 0 { human_slot(m) } else { None }) else {
        return o(this, person, manager, which);
    };
    let (a, b) = (this + scout_manager_fields::COMPARE_PLAYERS_1 + i * 4, this + scout_manager_fields::COMPARE_PLAYERS_2 + i * 4);
    let plan = compare_players_after(read_usize(a), read_usize(b), person, which as i8);
    let r = o(this, person, manager, which);
    let got = (read_usize(a), read_usize(b));
    SCOREBOARD.record(r == 1 && got == plan, || format!("SCOUT_MANAGER::set_compare_player (player comparison screen, place {}): original {:#x?} expected {:#x?}", which as i8, got, plan));
    r
}

/// Returns compare player 1 or 2 of the current human manager.
///
/// `SCOUT_MANAGER::get_compare_player(which)` (thiscall, ret 4), from the player comparison screens (0x87065e,
/// 0x8765af, 0x879071, 0x888f20, 0x88c520...): the human whose turn it is; `which` 1: +0x68, otherwise +0xa8 (+ 4 ×
/// slot). No manager (line 0x2fa) or a slot outside 0..15 (0x304): the error box (`scout_manager.cpp`) and 0.
/// Original: `SCOUT_MANAGER::get_compare_player` (0x7f7920, scout_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn get_compare_player(this: usize, which: u32) -> usize {
    let m = scout_manager_current_human_manager();
    let Some(i) = (if m != 0 { human_slot(m) } else { None }) else {
        manager_error_box(0, 0x2fa, 0x304);
        return 0;
    };
    read_usize(this + if which as i8 == 1 { 0x68 } else { 0xa8 } + i * 4)
}

/// Comparer for `get_compare_player`: side by side.
pub(crate) unsafe extern "thiscall" fn compare_get_compare_player(this: usize, which: u32) -> usize {
    let ro = original_fn::<unsafe extern "thiscall" fn(usize, u32) -> usize>(IDX_GET_COMPARE_PLAYER)(this, which);
    let m = scout_manager_current_human_manager();
    if m != 0 && human_slot(m).is_some() {
        let rr = get_compare_player(this, which);
        SCOREBOARD.record(ro == rr, || format!("SCOUT_MANAGER::get_compare_player (player comparison screen, place {}): original {:#x} rust {:#x}", which as i8, ro, rr));
    }
    ro
}

/// Scopes the current search of the open edit session to a club when the search has no club yet.
///
/// `SCOUT_MANAGER::scope_current_search_to_club(&club)` (thiscall, ret 4), from the club screen's scout command
/// (0x482d72, the answer unused). The human whose turn it is (none: nothing); his edit session (none: nothing); its
/// current search (the signed byte at +0; the 0x2b0-byte searches from +1) with no club (+0x190 =
/// `player_search_fields::ASSIGNED_CLUB` = −2) takes the club (`PLAYER_SEARCH::set_assigned_club`). No club pointer
/// (line 0x415) or a slot outside 0..15 (0x427): the error box (`scout_manager.cpp`) and nothing else.
/// Original: `SCOUT_MANAGER::scope_current_search_to_club` (0x7f82f0, scout_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn scope_current_search_to_club(this: usize, club: *const u32) {
    let m = scout_manager_current_human_manager();
    if !club.is_null() && m == 0 {
        return;
    }
    let slot = if club.is_null() { None } else { human_slot(m) };
    let Some(i) = slot else {
        return show_error_at(SCOUT_MANAGER_CPP, if club.is_null() { 0x415 } else { 0x427 });
    };
    let session = read_usize(this + scout_manager_fields::EDIT_SESSIONS + i * 4);
    if session == 0 {
        return;
    }
    let search = search_record(session + 1, read_i8(session) as i32);
    if read_i32(search + player_search_fields::ASSIGNED_CLUB) == -2 {
        covered!("sx19b_6 search scoped to club");
        scout_call_1(FN_SEARCH_SET_ASSIGNED_CLUB, search, *club as usize);
    }
}

/// Comparer for `scope_current_search_to_club`: it changes the search once, so only the original runs.
pub(crate) unsafe extern "thiscall" fn compare_scope_current_search_to_club(this: usize, club: *const u32) {
    original_fn::<unsafe extern "thiscall" fn(usize, *const u32)>(IDX_SCOPE_CURRENT_SEARCH_TO_CLUB)(this, club);
}

/// Fills a list with national team duty competitions and drops each one whose match dates do not fall near today.
///
/// `SCOUT_MANAGER::collect_current_duty_comps(list)` (thiscall, ret 4; this is not read), from the search screen
/// (0x80925b): the list emptied (`exe::llist_clear`) and filled by the national teams
/// (`NationalTeams::collect_duty_competitions` of `G_NATIONAL_TEAMS`); walking it from the head, a node (a competition
/// id) is removed (`exe::llist_remove`) when the id is negative, the competition object (`G_COMP_OBJECT_TABLE`) is
/// missing or `duty_competition_is_current` says no. Returns 1. No list: the error box (`scout_manager.cpp 374`) and 0.
/// Original: `SCOUT_MANAGER::collect_current_duty_comps` (0x7f7010, scout_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn collect_current_duty_comps(_this: usize, list: usize) -> u32 {
    if list == 0 {
        show_error_at(SCOUT_MANAGER_CPP, 0x176);
        return 0;
    }
    exe::llist_clear(list);
    collect_duty_competitions(read_usize(G_NATIONAL_TEAMS), list);
    let l = Llist(list);
    l.set_cursor(l.head());
    let mut node = exe::llist_get_next(list);
    while node != 0 {
        let id = read_i32(node);
        let comp = if id > -1 { read_usize(read_usize(G_COMP_OBJECT_TABLE) + id as usize * 4) } else { 0 };
        if comp == 0 || !duty_competition_is_current(comp) {
            exe::llist_remove(list, node);
        }
        node = exe::llist_get_next(list);
    }
    1
}

/// Comparer for `collect_current_duty_comps`: the original fills the screen's list and the copy a local one (its nodes
/// freed afterwards); the competition ids in order.
pub(crate) unsafe extern "thiscall" fn compare_collect_current_duty_comps(this: usize, list: usize) -> u32 {
    let ro = original_fn::<unsafe extern "thiscall" fn(usize, usize) -> u32>(IDX_COLLECT_CURRENT_DUTY_COMPS)(this, list);
    if list != 0 {
        let mut local = [0u8; 14];
        let lp = local.as_mut_ptr() as usize;
        exe::new_llist(lp);
        let rr = collect_current_duty_comps(this, lp);
        let (io, ir) = (llist_ids(list), llist_ids(lp));
        exe::drop_llist(lp);
        SCOREBOARD.record(ro == rr && io == ir, || format!("SCOUT_MANAGER::collect_current_duty_comps (search screen): original {:?} rust {:?}", io, ir));
    }
    ro
}

/// Returns a status code for asking scouts to watch a player: 3 already requested, 0 covered by one of the manager's
/// searches, 1 possible, 4 out of the club's range, 2 not possible.
///
/// `SCOUT_MANAGER::get_scout_request_status(person, club)` (thiscall, ret 8), from the player screens (0x889880,
/// 0x88b043, always with club 0): without a club, the club job of the human whose turn it is (none: the box at line
/// 0x66b and 2). A request of the club for the person (`has_scout_request`, any date): 3. The nation looked at is the
/// one of the person's club (club job +0x53) or else his own (+0x1a); none: 2. Each of the manager's 10 searches
/// (`scout_record`): one with a scout (`get_scout`) and of type 4 counts; one whose scout covers the nation
/// (`scout_covers_nation`): 0. No counted search: 2; otherwise 1 when the club can scout the nation
/// (`can_club_scout_nation`), else 4. No person: the error box (`scout_manager.cpp 1629`) and 2.
/// Defect of the original: with a club given, the manager passed to `scout_record` is a stack dword never written (the
/// callers always pass 0; the copy uses the current human).
/// Original: `SCOUT_MANAGER::get_scout_request_status` (0x7f8ff0, scout_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn get_scout_request_status(this: usize, person: usize, club: usize) -> u8 {
    let person = Staff(person);
    let manager = Staff(scout_manager_current_human_manager());
    let club = if club != 0 { club } else if !manager.is_null() { manager.club_job().addr() } else { 0 };
    if person.is_null() || club == 0 {
        show_error_at(SCOUT_MANAGER_CPP, if person.is_null() { 0x65d } else { 0x66b });
        return 2;
    }
    if has_scout_request(this, person.addr(), club, 0) != 0 {
        return 3;
    }
    let job = person.club_job();
    let mut nation = if job.is_null() { 0 } else { job.nation().addr() }; // the club's nation
    if nation == 0 {
        nation = person.nation().addr(); // the person's nation
    }
    if nation == 0 {
        return 2;
    }
    let mut scouting = 0;
    for k in 0..10i8 {
        let s = scout_record(this, k, manager.addr() as *const i32);
        if get_scout(s) != 0 && read_u8(s + player_search_fields::LIST_TYPE) == 4 {
            scouting += 1;
        }
        if scout_covers_nation(s, nation) != 0 {
            covered!("sx19b_7 covered by a search");
            return 0;
        }
    }
    if scouting == 0 {
        return 2;
    }
    if can_club_scout_nation(this, nation, club) != 0 { 1 } else { 4 } // sx19b_7: in range
}

/// Comparer for `get_scout_request_status`: side by side.
pub(crate) unsafe extern "thiscall" fn compare_get_scout_request_status(this: usize, person: usize, club: usize) -> u8 {
    let ro = original_fn::<unsafe extern "thiscall" fn(usize, usize, usize) -> u8>(IDX_GET_SCOUT_REQUEST_STATUS)(this, person, club);
    let manager = Staff(scout_manager_current_human_manager());
    if person != 0 && club == 0 && !manager.is_null() && manager.club_job().addr() != 0 {
        let rr = get_scout_request_status(this, person, club);
        SCOREBOARD.record(ro == rr, || format!("SCOUT_MANAGER::get_scout_request_status (player screen, person {}): original {} rust {}", read_i32(person), ro, rr));
    }
    ro
}

/// Appends a scout request for a player by a club with today's date and no reports, growing the array in steps of ten.
///
/// `SCOUT_MANAGER::add_scout_request(&person_id, &club_id)` (thiscall, ret 8), from the player screen (0x88c419, club
/// 0): without a club, the club job of the human whose turn it is. Without an array, a new one of 10 requests
/// (`exe::crt_malloc` of 0xaa bytes; failing: the box at line 0x6f2 and `exit(-1)`), capacity +0x60 = 10; a full array
/// grows by 10 (`exe::crt_realloc`; failing: the box at line 0x6fe and `exit(-1)`). The new 17-byte request: the
/// player id (`scout_request::PLAYER_ID`), the club id (`CLUB_ID`), today (`DATE`, `Date::operator=` from
/// `G_CURRENT_DATE`), no reports (`REPORT_COUNT`); the count goes up and the array is sorted (`exe::crt_qsort` with
/// `SCOUT_REQUEST_ORDER`). No person (line 0x6da, checked first) or no club (0x6e8): the error box and nothing else.
/// Original: `SCOUT_MANAGER::add_scout_request` (0x7f9290, scout_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn add_scout_request(this: usize, person: *const u32, club: *const u32) {
    if person.is_null() {
        return show_error_at(SCOUT_MANAGER_CPP, 0x6da);
    }
    let club = if !club.is_null() {
        club
    } else {
        let m = Staff(scout_manager_current_human_manager());
        m.club_job().addr() as *const u32
    };
    if club.is_null() {
        return show_error_at(SCOUT_MANAGER_CPP, 0x6e8);
    }
    let requests = this + scout_manager_fields::SCOUT_REQUESTS;
    let capacity = this + scout_manager_fields::SCOUT_REQUEST_CAPACITY; // the scout request capacity
    let count = this + scout_manager_fields::SCOUT_REQUEST_COUNT;
    if read_usize(requests) == 0 {
        let p = exe::crt_malloc(0xaa);
        write_usize(requests, p);
        if p == 0 {
            scout_requests_out_of_memory(0x6f2);
        }
        write_u32(capacity, 10);
    }
    if read_u32(capacity) == read_u32(count) {
        let p = exe::crt_realloc(read_usize(requests), (read_u32(capacity) + 10).wrapping_mul(0x11));
        write_usize(requests, p);
        if p == 0 {
            scout_requests_out_of_memory(0x6fe);
        }
        write_u32(capacity, read_u32(capacity) + 10);
    }
    let r = read_usize(requests) + read_u32(count) as usize * 0x11;
    write_u32(r + scout_request::PLAYER_ID, *person);
    write_u32(r + scout_request::CLUB_ID, *club);
    let mut tmp = [0u8; 8];
    exe::date_operator_3d(r + scout_request::DATE, tmp.as_mut_ptr() as usize, G_CURRENT_DATE);
    write_u8(r + scout_request::REPORT_COUNT, 0); // sx19b_7: no reports yet
    let n = read_u32(count) + 1;
    write_u32(count, n);
    exe::crt_qsort(read_usize(requests), n, 0x11, SCOUT_REQUEST_ORDER);
}

/// Comparer for `add_scout_request`: the request can be added once, so only the original runs; checked afterwards: one
/// request more, and the pair is there with no reports.
pub(crate) unsafe extern "thiscall" fn compare_add_scout_request(this: usize, person: *const u32, club: *const u32) {
    let before = read_u32(this + scout_manager_fields::SCOUT_REQUEST_COUNT);
    original_fn::<unsafe extern "thiscall" fn(usize, *const u32, *const u32)>(IDX_ADD_SCOUT_REQUEST)(this, person, club);
    let m = Staff(scout_manager_current_human_manager());
    let c = if !club.is_null() { club } else if !m.is_null() { m.club_job().addr() as *const u32 } else { core::ptr::null() };
    if !person.is_null() && !c.is_null() {
        let key = [*c, *person];
        let n = read_u32(this + scout_manager_fields::SCOUT_REQUEST_COUNT);
        let r = exe::crt_bsearch(key.as_ptr() as usize, read_usize(this + scout_manager_fields::SCOUT_REQUESTS), n, 0x11, SCOUT_REQUEST_ORDER);
        SCOREBOARD.record(n == before + 1 && r != 0, || format!("SCOUT_MANAGER::add_scout_request (player screen, person {}): {} requests (before {}), found {:#x}", *person, n, before, r));
    }
}

/// Marks one scout report made on a request by resetting its date and raising its report count.
///
/// `SCOUT_MANAGER::record_scout_report(&person_id, &club_id)` (thiscall, ret 8), from the scouting of a search
/// (0x7b64a6, PLAYER_SEARCH): without a club, the club job of the human whose turn it is. The request of the pair
/// (`exe::crt_bsearch` with `SCOUT_REQUEST_ORDER`; none: nothing) gets the date 27/04/1969 (`Date::Date(0x1b, 4, 0x7b1,
/// −1)`, the "no date" of the scouting [inference]) and one report more (`scout_request::REPORT_COUNT`). No person
/// (line 0x71a, checked first) or no club (0x728): the error box and nothing else.
/// Original: `SCOUT_MANAGER::record_scout_report` (0x7f9520, scout_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn record_scout_report(this: usize, person: *const u32, club: *const u32) {
    if person.is_null() {
        return show_error_at(SCOUT_MANAGER_CPP, 0x71a);
    }
    let club = if !club.is_null() {
        club
    } else {
        let m = Staff(scout_manager_current_human_manager());
        m.club_job().addr() as *const u32
    };
    if club.is_null() {
        return show_error_at(SCOUT_MANAGER_CPP, 0x728);
    }
    let key = [*club, *person];
    let r = exe::crt_bsearch(key.as_ptr() as usize, read_usize(this + scout_manager_fields::SCOUT_REQUESTS),
        read_u32(this + scout_manager_fields::SCOUT_REQUEST_COUNT), 0x11, SCOUT_REQUEST_ORDER);
    if r == 0 {
        return;
    }
    covered!("sx19b_7 scout report counted");
    let (mut date, mut tmp) = ([0u16; 4], [0u8; 8]);
    let d = exe::date_date_549f70(&mut date, 0x1b, 4, 0x7b1, u32::MAX);
    exe::date_operator_3d(r + scout_request::DATE, tmp.as_mut_ptr() as usize, d);
    write_u8(r + scout_request::REPORT_COUNT, read_u8(r + scout_request::REPORT_COUNT).wrapping_add(1)); // sx19b_7: one report more
}

/// Comparer for `record_scout_report`: only the original runs; checked afterwards: the request (when there is one) has
/// one report more.
pub(crate) unsafe extern "thiscall" fn compare_record_scout_report(this: usize, person: *const u32, club: *const u32) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, *const u32, *const u32)>(IDX_RECORD_SCOUT_REPORT);
    let m = Staff(scout_manager_current_human_manager());
    let c = if !club.is_null() { club } else if !m.is_null() { m.club_job().addr() as *const u32 } else { core::ptr::null() };
    if person.is_null() || c.is_null() {
        return o(this, person, club);
    }
    let key = [*c, *person];
    let r = exe::crt_bsearch(key.as_ptr() as usize, read_usize(this + scout_manager_fields::SCOUT_REQUESTS),
        read_u32(this + scout_manager_fields::SCOUT_REQUEST_COUNT), 0x11, SCOUT_REQUEST_ORDER);
    let before = if r != 0 { read_u8(r + scout_request::REPORT_COUNT) } else { 0 };
    o(this, person, club);
    if r != 0 {
        let after = read_u8(r + scout_request::REPORT_COUNT);
        SCOREBOARD.record(after == before.wrapping_add(1), || format!("SCOUT_MANAGER::record_scout_report (person {}): reports {} -> {}", *person, before, after));
    }
}

/// Orders two scout request keys (qsort/bsearch): a null first is −1, a null second 1; then by the player id (+4) and
/// then the club id (+0), by subtraction.
/// Original: `scout_manager_compare_report_keys` (0x7fc270, scout_manager.cpp, cdecl).
pub(crate) unsafe extern "C" fn scout_manager_compare_report_keys(a: usize, b: usize) -> i32 {
    if a == 0 {
        return -1;
    }
    if b == 0 {
        return 1;
    }
    let (pa, pb) = (read_i32(a + scout_request::PLAYER_ID), read_i32(b + scout_request::PLAYER_ID));
    if pa != pb {
        return pa.wrapping_sub(pb); // sx19b_7: by the player first
    }
    read_i32(a + scout_request::CLUB_ID).wrapping_sub(read_i32(b + scout_request::CLUB_ID))
}

/// Comparer for `scout_manager_compare_report_keys`: side by side.
pub(crate) unsafe extern "C" fn compare_scout_manager_compare_report_keys(a: usize, b: usize) -> i32 {
    let ro = original_fn::<unsafe extern "C" fn(usize, usize) -> i32>(IDX_SCOUT_MANAGER_COMPARE_REPORT_KEYS)(a, b);
    let rr = scout_manager_compare_report_keys(a, b);
    SCOREBOARD.record(ro == rr, || format!("scout_manager_compare_report_keys: original {} rust {}", ro, rr));
    ro
}

/// Orders two 0x67-byte scout report records (qsort): a null first is −1, a null second 1; a record without a report
/// (`scout_report::REPORT_MODE` = 0xff) first (−1 when the first is one, else 1 when the second is); then by the player
/// (`PLAYER_ID`), the club (`CLUB_ID`), the current rating (`CURRENT_RATING`) and the potential rating
/// (`POTENTIAL_RATING`, signed bytes), by subtraction.
/// Original: `scout_manager_compare_report_records` (0x7fc2a0, scout_manager.cpp, cdecl).
pub(crate) unsafe extern "C" fn scout_manager_compare_report_records(a: usize, b: usize) -> i32 {
    if a == 0 {
        return -1;
    }
    if b == 0 {
        return 1;
    }
    if read_u8(a + scout_report::REPORT_MODE) == 0xff {
        return -1;
    }
    if read_u8(b + scout_report::REPORT_MODE) == 0xff {
        return 1;
    }
    for f in [scout_report::PLAYER_ID, scout_report::CLUB_ID] {
        let (x, y) = (read_i32(a + f), read_i32(b + f));
        if x != y {
            return x.wrapping_sub(y);
        }
    }
    let (x, y) = (read_i8(a + scout_report::CURRENT_RATING), read_i8(b + scout_report::CURRENT_RATING));
    if x != y {
        return x as i32 - y as i32;
    }
    read_i8(a + scout_report::POTENTIAL_RATING) as i32 - read_i8(b + scout_report::POTENTIAL_RATING) as i32
}

/// Comparer for `scout_manager_compare_report_records`: side by side.
pub(crate) unsafe extern "C" fn compare_scout_manager_compare_report_records(a: usize, b: usize) -> i32 {
    let ro = original_fn::<unsafe extern "C" fn(usize, usize) -> i32>(IDX_SCOUT_MANAGER_COMPARE_REPORT_RECORDS)(a, b);
    let rr = scout_manager_compare_report_records(a, b);
    SCOREBOARD.record(ro == rr, || format!("scout_manager_compare_report_records: original {} rust {}", ro, rr));
    ro
}

/// Clears all ten player searches that belong to one human manager when that manager leaves the game.
///
/// `SCOUT_MANAGER::clear_manager_lists(manager)` (thiscall, ret 4), from a human manager leaving (0x6b2ce2): each of
/// his 10 searches (`scout_record`) has its results cleared (`PLAYER_SEARCH::clear_results` with 1). The searches are
/// not checked for null.
/// Original: `SCOUT_MANAGER::clear_manager_lists` (0x7fc310, scout_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn clear_manager_lists(this: usize, manager: usize) {
    let clear: unsafe extern "thiscall" fn(usize, u32) -> u32 = core::mem::transmute(FN_PLAYER_SEARCH_CLEAR_RESULTS);
    for k in 0..10i8 {
        clear(scout_record(this, k, manager as *const i32), 1);
    }
}

/// Comparer for `clear_manager_lists`: it empties the lists once, so only the original runs; checked afterwards: the
/// ten searches have no results.
pub(crate) unsafe extern "thiscall" fn compare_clear_manager_lists(this: usize, manager: usize) {
    original_fn::<unsafe extern "thiscall" fn(usize, usize)>(IDX_CLEAR_MANAGER_LISTS)(this, manager);
    let left: Vec<u32> = (0..10i8).map(|k| scout_record(this, k, manager as *const i32)).filter(|&s| s != 0)
        .map(|s| read_u32(s + player_search_fields::RESULT_COUNT)).collect();
    SCOREBOARD.record(left.iter().all(|&n| n == 0), || format!("SCOUT_MANAGER::clear_manager_lists (manager leaving): results left {:?}", left));
}

/// A thiscall(object, argument) ret 4 exe routine by its address.
pub(crate) unsafe fn scout_call_1(f: usize, this: usize, a: usize) -> u32 {
    let f: unsafe extern "thiscall" fn(usize, usize) -> u32 = core::mem::transmute(f);
    f(this, a)
}

/// Puts the player on (or takes him off) the human manager's shortlist: through the open edit session, or on the first
/// of his 10 searches of type 1. Shared by `add_to_shortlist` and `remove_from_shortlist`.
pub(crate) unsafe fn shortlist_change(this: usize, person: usize, manager: usize, session_fn: usize, search_fn: usize) -> Option<u32> {
    let m = if manager != 0 { manager } else { scout_manager_current_human_manager() };
    if person == 0 || m == 0 {
        return None;
    }
    let slot = human_slot(m)?;
    let session = read_usize(this + scout_manager_fields::EDIT_SESSIONS + slot * 4);
    if session != 0 {
        return Some(scout_call_1(session_fn, session, person));
    }
    // simplification: the original passes the index in a stack dword with only the low byte written; scout_record
    // reads that byte
    for k in 0..10i8 {
        let s = scout_record(this, k, m as *const i32);
        if s != 0 && read_u8(s + player_search_fields::LIST_TYPE) == 1 {
            covered!("sx19b_6 short list search");
            scout_call_1(search_fn, s, person);
            return Some(1);
        }
    }
    Some(0)
}

/// The compare players 1 and 2 of human manager slot i after storing `person` as player `which` (1 or 2): when he
/// already holds the other place the two swap; otherwise he takes place `which` (any value but 1 means place 2).
pub(crate) fn compare_players_after(p1: usize, p2: usize, person: usize, which: i8) -> (usize, usize) {
    if (person == p1 && which == 2) || (person == p2 && which == 1) {
        (p2, p1)
    } else if which == 1 {
        (person, p2)
    } else {
        (p1, person)
    }
}

/// Whether a national team duty competition is near today: its first match date less 7 days is not after today and
/// its last match date less 7 days is not before today (`exe::date_sub_days`, compared with `G_CURRENT_DATE`). The
/// match dates come from `Comp::build_match_date_list` (20-byte entries, the date at +0xc), freed afterwards.
pub(crate) unsafe fn duty_competition_is_current(comp: usize) -> bool {
    let mut count = 0i32;
    let dates = exe::comp_build_match_date_list(comp, &mut count);
    let mut tmp = [0u8; 8];
    let first = date_bytes(exe::new_date(tmp.as_mut_ptr() as usize, read_u16(dates + match_date_entry::DAY) as u32, read_u16(dates + match_date_entry::YEAR) as u32));
    let last_entry = dates.wrapping_add((count as usize).wrapping_mul(20));
    let last = date_bytes(exe::new_date(tmp.as_mut_ptr() as usize, read_u16(last_entry - 8) as u32, read_u16(last_entry - 6) as u32));
    exe::crt_free(dates);
    if date_vs_today(date_bytes(exe::date_sub_days(first.as_ptr() as usize, tmp.as_mut_ptr() as usize, 7)), false) {
        return false;
    }
    !date_vs_today(date_bytes(exe::date_sub_days(last.as_ptr() as usize, tmp.as_mut_ptr() as usize, 7)), true) // sx19b_6: still current
}

/// The competition ids of a list, in order (walked with the list's cursor from the head).
pub(crate) unsafe fn llist_ids(list: usize) -> Vec<i32> {
    let l = Llist(list);
    let mut v = Vec::new();
    l.set_cursor(l.head());
    let mut node = exe::llist_get_next(list);
    while node != 0 {
        v.push(read_i32(node));
        node = exe::llist_get_next(list);
    }
    v
}

/// The fatal end of an allocation that failed: the scout_manager.cpp "Error" box, the fatal cleanup and `exit(-1)`.
pub(crate) unsafe fn scout_requests_out_of_memory(line: u32) {
    show_error_at(SCOUT_MANAGER_SOURCE, line);
    exe::game_fatal_cleanup();
    exe::shared_noop_ret0_5a8f60();
    exe::crt_exit(-1);
}

/// The report itself (`report_on_player`), for the game or as the comparer's dry run.
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn scout_report(run: &mut ScoutReportRun, this: usize, player: Staff, record: usize, bias: i32, mode: u8, fixture: Fixture, result: usize, side: u8) {
    let mut default_date = [0u8; 8];
    exe::date_date_54a110(default_date.as_mut_ptr() as usize);
    let scout = Staff(get_scout(this));
    let scout_club = scout.club_job(); // the original reads it without checking the scout
    if scout_club.is_null() {
        show_error_at(0xa701b0, 0x1015);
        return;
    }
    let owner = staff_at(read_i32(this + SCOUT_DAY_OWNER) as isize);
    if record != 0 {
        write_u8(record + scout_report::REPORT_MODE, 0xff);
    }
    let target = player_search_get_club_target_rating(scout_club.addr(), core::ptr::null_mut(), core::ptr::null()).clamp(1750, 35000);
    let mut strength_club = player_search_contract_club(player);
    if player.player().is_null() {
        return;
    }
    let record_report: unsafe extern "thiscall" fn(usize, usize, usize) = core::mem::transmute(FN_SCOUT_MANAGER_RECORD_SCOUT_REPORT);
    record_report(read_usize(G_SCOUT_MANAGER), player.addr(), scout_club.addr());
    if read_u8(G_ATTRIBUTE_MASKING_ENABLED) != 0 {
        let map = exe::fog_of_war_get_manager_map(read_usize(G_FOG_OF_WAR), owner);
        if map != 0 {
            run.day.raise_knowledge(map, player, scout);
        }
    }
    if !fixture.is_null() && read_u32(fixture.addr()) == read_u32(KEY_CLUB_COMP_RESERVE) {
        let stored = exe::fixture_manager_find_stored_fixture(read_usize(G_FIXTURE_MANAGER), fixture);
        if stored != 0 {
            run.set_league_category(stored);
        }
    }
    let (current, potential) = scout_report_worths(player, scout, bias);
    let bar = target as f64 * read_f64(rdata::F64_0_6);
    if current as f64 <= bar && potential as f64 <= bar && mode != 1 {
        return;
    }
    if scout_report_interest(player, scout_club) < read_f64(rdata::F64_3_15) && mode != 1 {
        return; // rx06_3: he would not come
    }
    let mut entry = [0u8; SCOUT_DAY_RESULT_SIZE];
    let e = entry.as_mut_ptr() as usize;
    exe::fill_staff_name_ref(player, e);
    let mut tmp = [0u32; 2];
    exe::date_operator_3d(e + search_result::NAME_REF_DATE, tmp.as_mut_ptr() as usize, default_date.as_ptr() as usize);
    exe::date_operator_3d(e + search_result::LAST_UPDATE_DATE, tmp.as_mut_ptr() as usize, G_CURRENT_DATE);
    write_i32(e + RESULT_CURRENT_WORTH, current);
    write_i32(e + RESULT_POTENTIAL_WORTH, potential);
    write_u8(e + RESULT_NOTE_RATING, player_search_note_rating(this, player));
    let reputation = scout_club.reputation() as i32;
    let grades = (scout_grade(current, target as f64, reputation, 10750), scout_grade(potential, target as f64, reputation, 10500));
    write_u8(e + RESULT_CURRENT_GRADE, grades.0);
    write_u8(e + RESULT_POTENTIAL_GRADE, grades.1);
    let top = scout_report_update_result(this, e);
    if grades.0 > 2 || grades.1 > 2 {
        scout_report_rumour(run, player, scout_club, &mut strength_club);
    }
    let tm = read_usize(G_TRANSFER_MANAGER);
    let needs = exe::transfer_manager_player_needs_work_permit(tm, player, scout_club, 1) != 0;
    let granted = !needs || exe::transfer_manager_is_work_permit_granted(tm, player, scout_club.nation(), 0usize, 0usize, 1) != 0;
    if mode != 0 && record != 0 {
        if !scout_report_fill_record(this, record, mode, player, scout, grades, fixture, result, side, (needs, granted)) {
            return; // not even the mark
        }
    } else if !top && read_u32(this + player_search_fields::ASSIGNED_OPPONENT) == 0 && (grades.0 >= 5 || grades.1 >= 5) {
        scout_report_news(run, this, player, scout, owner, grades, mode, fixture, result, side, (needs, granted), strength_club);
    }
    write_u32(this + SCOUT_DAY_REPORT_MARK, 0);
}

/// The 8 bytes of a date at `a`.
pub(crate) unsafe fn date_bytes(a: usize) -> [u8; 8] {
    core::array::from_fn(|k| read_u8(a + k))
}

/// Whether date `d` (day i16, year u16) is after today (`G_CURRENT_DATE`); with `before`, whether it is before today.
pub(crate) unsafe fn date_vs_today(d: [u8; 8], before: bool) -> bool {
    let (today_day, today_year) = (read_i16(G_CURRENT_DATE), read_u16(G_CURRENT_DATE + 2));
    let (day, year) = (i16::from_le_bytes([d[0], d[1]]), u16::from_le_bytes([d[2], d[3]]));
    if before {
        year < today_year || (year == today_year && day < today_day)
    } else {
        year > today_year || (year == today_year && day > today_day)
    }
}

/// `SearchEditSession::add_player_to_short_list` (0x804590) and `remove_player_from_short_list` (0x804670):
/// thiscall(session, person), ret 4.
pub(crate) const FN_SESSION_ADD_TO_SHORT_LIST: usize = 0x804590;

pub(crate) const FN_SESSION_REMOVE_FROM_SHORT_LIST: usize = 0x804670;

/// `PLAYER_SEARCH::add_player` (0x7af720), `remove_player` (0x7b1260) and `set_assigned_club` (0x7b3d50):
/// thiscall(search, argument), ret 4.
pub(crate) const FN_SEARCH_ADD_PLAYER: usize = 0x7af720;

pub(crate) const FN_SEARCH_REMOVE_PLAYER: usize = 0x7b1260;

pub(crate) const FN_SEARCH_SET_ASSIGNED_CLUB: usize = 0x7b3d50;

/// "E:\dev\CM3\cm3 00-01\cm3\code\scout_manager.cpp" (the error box).
pub(crate) const SCOUT_MANAGER_SOURCE: usize = 0xa7b094;

/// `PLAYER_SEARCH::clear_results` (0x7b14a0): thiscall(search, relink), ret 4.
pub(crate) const FN_PLAYER_SEARCH_CLEAR_RESULTS: usize = 0x7b14a0;

/// The bsearch/qsort order of the scout requests (`scout_manager_compare_report_keys`).
pub(crate) const SCOUT_REQUEST_ORDER: usize = 0x7fc270;

/// `SCOUT_MANAGER::record_scout_report` (0x7f9520, scout_manager.cpp, thiscall, ret 8): one report more on the
/// request of the pair (player, club).
pub(crate) const FN_SCOUT_MANAGER_RECORD_SCOUT_REPORT: usize = 0x7f9520;
