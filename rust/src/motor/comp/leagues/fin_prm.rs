use super::*;

/// Adds v to the month and year expense accumulators of a finance record and subtracts it from the i64 balance.
pub(crate) unsafe fn charge_expense(fin: Finance, month: usize, year: usize, v: i32) {
    add_to_i32(fin.addr() + month, v);
    add_to_i32(fin.addr() + year, v);
    write_i64(fin.addr(), balance(fin).wrapping_sub(v as i64));
}

/// Calls FN_HUMAN_MANAGER_IS_HUMAN_CLUB (`exe::human_manager_is_human_club`) with (club, 0, 1, 0, 0).
pub(crate) unsafe fn fin_prm_is_human_club(club: Club) -> u32 {
    exe::human_manager_is_human_club(club, 0, 1, 0, 0)
}

/// Finance record (0x167 bytes) of the club, using the linked parent when the club is a B team (`exe::club_get_linked_b_team`); writes the
/// original's local flag.
pub(crate) unsafe fn finance_of_parent_club(this: usize, club: Club, a: &mut u32) -> Finance {
    let p = exe::club_get_linked_b_team(club, a, 1);
    let c = if p != 0 && *a == 0 { p } else { club.addr() };
    Finance(read_usize(this).wrapping_add((read_i32(c) as u32).wrapping_mul(0x167) as usize))
}

/// Posts the stadium works / training news (FN_FINANCE_POST_STADIUM_WORKS_NEWS) with club, value and type.
pub(crate) unsafe fn post_works_news(this: usize, club: Club, value: i32, kind: i32) {
    exe::finance_post_stadium_works_news(this, club, value, kind);
}

/// Posts the refused/cancelled works news (FN_FINANCE_POST_WORKS_CANCELLED_NEWS, may draw random numbers).
pub(crate) unsafe fn post_works_refused_news(this: usize, club: Club, subject: i32, reason: i32) {
    exe::finance_post_works_cancelled_news(this, club, subject, reason);
}

/// Club's row in the MANAGER_MANAGER board table ([[G_MANAGER_MANAGER]] + id × 0x49); byte +2 holds the board requests
/// (bit 6 stadium, bit 7 training ground).
pub(crate) unsafe fn board_requests_row(club: Club) -> usize {
    read_usize(read_usize(G_MANAGER_MANAGER)).wrapping_add((read_i32(club.addr()) as u32).wrapping_mul(0x49) as usize)
}

/// True if the club's manager (club::MANAGER) is one of the 16 human managers.
pub(crate) unsafe fn fin_prm_has_human_manager(club: Club) -> bool {
    let t = club.manager().addr();
    t != 0 && read_i32(t) >= read_i32(G_STAFF_COUNT).wrapping_sub(0x10)
}

/// Ends the financial season for the clubs of a key nation: after the game start date, for each club with a league and
/// an active nation or reputation 5000 whose row is the given key nation, the club's season end runs, and the season
/// totals (`finance::SEASON_PLAYERS_BOUGHT`) move to last season (`finance::LAST_SEASON_TOTALS`) and are cleared; stops
/// at the first national team club.
///
/// The asserts cite finance.CPP. `FinanceTable::end_season_for_nation(entry)`, called from the season loop (0x5d5ae0,
/// on the day before the season start of the key nation `entry` of table 0xb63d60, 72 bytes each). Nothing before the
/// game start date (`[G_GAME_START_DATE]` after today, `exe::date_operator_3c`: ecx = `G_CURRENT_DATE`; 2 pushes; no
/// add esp -> thiscall, ret 8). Without an entry: the error box (line 0x1612). For each club of the table (0x245
/// bytes; it stops at the first one that is a national team, `exe::database_is_national_team`: push; add esp, 4 ->
/// cdecl) with a league (`club::DIVISION`) and an active (`.league_selected()`) nation (`club::NATION`) or a reputation
/// (`club::REPUTATION`) of 5000, whose row (`exe::key_nation_index_of_club`: push; add esp, 4 -> cdecl) is the entry:
/// the club's season end (`exe::financetable_season_end_club_update`: ecx = table; push club -> thiscall, ret 4) and
/// the year's totals (`finance::SEASON_PLAYERS_BOUGHT`, 0x50 bytes) move into the previous year's
/// (`finance::LAST_SEASON_TOTALS`) and are cleared, in the record whose index equals the club's.
/// Original: `FinanceTable::end_season_for_nation` (0x59cdd0, fin_prm.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn fin_prm_end_season_for_nation(this: usize, entry: usize) {
    if exe::date_operator_3c(G_CURRENT_DATE, read_usize(G_GAME_START_DATE) as u32, read_usize(G_GAME_START_DATE_FLAGS) as u32) != 0 {
        return;
    }
    if entry == 0 {
        return show_error_at(0x9c8784, 0x1612); // fin_prm.cpp
    }
    let mut club = read_usize(G_CLUB_TABLE);
    let mut k = 0i32;
    let mut desloc = 0usize;
    while k < read_i32(G_CLUB_COUNT) {
        if exe::database_is_national_team(club) != 0 {
            return;
        }
        let nation = Nation(read_usize(club + club::NATION));
        if read_usize(club + club::DIVISION) != 0 && !nation.is_null() {
            let active = nation.league_selected() != 0;
            if active || read_i16(club + club::REPUTATION) >= 0x1388 { // cqc1: the club of an inactive nation by reputation
                let l = exe::key_nation_index_of_club(club) as i8 as i32;
                if (0xb63d60 + l * 72) as usize == entry {
                    if !active && read_i16(club + club::REPUTATION) < 0x1770 {
                        covered!("cqc_1 inactive nation below 6000");
                    }
                    exe::financetable_season_end_club_update(this, club);
                    let f = read_usize(this).wrapping_add(desloc);
                    core::ptr::copy_nonoverlapping((f + finance::SEASON_PLAYERS_BOUGHT) as *const u8, (f + finance::LAST_SEASON_TOTALS) as *mut u8, 0x50); // cqc1: the year totals move to the previous year
                    core::ptr::write_bytes((f + finance::SEASON_PLAYERS_BOUGHT) as *mut u8, 0, 0x50);
                }
            }
        }
        k += 1;
        desloc += 0x167;
        club += club::SIZE;
    }
}

/// The club's financial season end: ground purchase (20 million, from an owner in crisis), the squeeze, the AI club
/// training facilities by random draw, undersoil heating (1.5 million) and roof (7.5 million), expansion or seating by
/// balance and average attendance, the human's board requests (stadium and training) and the dividend by reputation,
/// balance and chairman, with a random draw.
///
/// `FinanceTable::season_end_club_update(club)`, called from the nation's season end (`fin_prm_end_season_for_nation`).
/// National team: nothing; no club: the national team check's own box, then fin_prm.cpp's boxes of lines 0x20b5
/// and 0x168a. The finances through the partner
/// (`finance_of_parent_club`, `exe::club_get_linked_b_team`) and the balance (the low word, i32). With a stadium
/// (`.stadium()`):
///
/// - not the owner (`.own_stadium()` = 0), with a league (`.division()`) and a balance above 35 million: buys the
/// stadium for 20 million (`finance::MONTH_GROUND_COSTS`, `finance::SEASON_GROUND_COSTS`, balance;
/// `.set_own_stadium(1)`; news 4, `post_works_news`), alone or from the owner (another club with the same stadium and
/// `.own_stadium()`), if its finances are in crisis (`.crisis_state()` = 1 or 2): the owner stops being one
/// (`.set_own_stadium(0)`) and receives the 20 million (`.month_other_income()`, `.season_other_income()`, balance;
/// news 5);
///
/// - owner and with a league: the squeeze (`.squeeze_counter()` above 10, balance above 750 thousand) charges 10 −
/// squeeze × 10000; the training facilities (`.training()` below 20) of an AI club with a manager
/// (`upgrade_ai_training_ground`: `.manager()`, its `.non_player()` with `.youngsters()`) go up by random(40), charged
/// to the club's own finances (level × 50000 + 75000, then up to 20 or one more level by reputation and balance); the
/// human's stadium request (bit 6 of +2 of the manager row, `board_requests_row`) becomes the notice; the undersoil
/// heating (stadium `.under_soil_heating()`, 1.5 million, news 6) and the roof (`.covered()`, 7.5 million); the
/// expansion (by balance × 0.2, or × 0.1 when `.professional_status()` = `professional_status::PROFESSIONAL`, up to the
/// ceiling `.expansion_capacity()` and a third of it; news 1 and 2) when the average attendance
/// (`exe::comp_stats_find_club_entry` from the league table: ecx = `[comp + 8]`; push club; no add esp -> thiscall)
/// exceeds 0.92 of the capacity (`.capacity()`), by reputation or by the notice; otherwise the seating
/// (`.seating_capacity()`) by random(20) and the league's reputation (`.division().reputation()`), by balance × 0.2 /
/// 75 (news 3); the ceiling goes up by 1500 below 30 thousand places; the refusal (`post_works_refused_news`) to the
/// human who asked.
///
/// Then, the human's training facilities request (bit 7): above (500 − reputation) × 500, the upgrade
/// (`exe::financetable_upgrade_training_facilities`: ecx = table; push club -> thiscall, ret 4; news 8), otherwise the
/// refusal; and the dividend (`pay_dividend`: `.month_dividends()`, `.season_dividends()`, balance; news
/// `exe::finance_post_dividend_news`: ecx = table; 2 pushes -> thiscall, ret 8) by reputation, balance and chairman
/// (`.chairman()`), with random(501) in the two larger branches.
/// Original: `FinanceTable::season_end_club_update` (0x59cfa0, fin_prm.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn season_end_club_update(this: usize, club_addr: usize) {
    let club = Club(club_addr);
    if exe::database_is_national_team(club) != 0 {
        return;
    }
    if club.is_null() {
        // (database.cpp's box came from the check above) fin_prm.cpp's two boxes, as the original
        show_error_at(0x9c8784, 0x20b5);
        return show_error_at(0x9c8784, 0x168a);
    }
    let mut local = 0u32; // the original’s [esp + 0x20] (the owner’s 0x540a50 and the average attendance)
    let mut a = 0u32;
    let fin = Finance((finance_of_parent_club(this, club, &mut a)).addr());
    if fin.is_null() {
        return show_error_at(0x9c8784, 0x168a);
    }
    // the original reads only the low dword of the 64-bit balance
    let mut cash = fin.balance() as i32;
    let mut asked = false;
    let stadium = club.stadium();
    'works: {
        if stadium.is_null() {
            break 'works;
        }
        if club.own_stadium() == 0 && !club.division().is_null() {
            // a tenant club buys the ground from the club that owns it
            if cash <= 0x2160ec0 {
                break 'works;
            }
            let mut owner = Club(0);
            let mut other = Club(read_usize(G_CLUB_TABLE));
            let mut k = 0i32;
            while k < read_i32(G_CLUB_COUNT) {
                if other != club && other.stadium() == stadium && other.own_stadium() != 0 {
                    owner = other;
                    break;
                }
                k += 1;
                other = Club(other.addr() + club::SIZE);
            }
            let owner_fin = if !owner.is_null() { Finance((finance_of_parent_club(this, owner, &mut local)).addr()) } else { Finance(0) };
            if owner.is_null() || owner_fin.is_null() {
                club.set_own_stadium(1);
                charge_expense(fin, finance::MONTH_GROUND_COSTS, finance::SEASON_GROUND_COSTS, 20_000_000);
                post_works_news(this, club, read_i32(club.stadium().addr()), 4);
            } else if owner_fin.crisis_state() == 1 || owner_fin.crisis_state() == 2 {
                club.set_own_stadium(1);
                owner.set_own_stadium(0);
                charge_expense(fin, finance::MONTH_GROUND_COSTS, finance::SEASON_GROUND_COSTS, 20_000_000);
                owner_fin.set_month_other_income(owner_fin.month_other_income().wrapping_add(20_000_000));
                owner_fin.set_season_other_income(owner_fin.season_other_income().wrapping_add(20_000_000));
                owner_fin.set_balance(owner_fin.balance().wrapping_add(20_000_000));
                post_works_news(this, club, read_i32(club.stadium().addr()), 4);
                post_works_news(this, owner, read_i32(club.stadium().addr()), 5);
            }
            break 'works;
        }
        if club.own_stadium() == 0 || club.division().is_null() {
            break 'works;
        }
        let squeeze = fin.squeeze_counter() as i8;
        if cash > 0xb71b0 && squeeze > 10 {
            let v = 10i32.wrapping_sub((squeeze as i32).wrapping_mul(10000));
            fin.set_season_ground_costs(fin.season_ground_costs().wrapping_add(v));
            cash = cash.wrapping_sub(v);
            fin.set_month_ground_costs(fin.month_ground_costs().wrapping_add(v));
            fin.set_balance(fin.balance().wrapping_sub(v as i64));
        }
        upgrade_ai_training_ground(this, club, cash);
        let requests = board_requests_row(club) + 2;
        if read_u8(requests) & 0x40 != 0 && fin_prm_is_human_club(club) != 0 {
            asked = true;
            *(requests as *mut u8) &= 0xbf;
        }
        let ground = club.stadium();
        if !ground.is_null() {
            if cash > 0x10b0760 && club.reputation() > 0x1d4c && ground.capacity() > 0x61a8 && ground.under_soil_heating() == 0 {
                ground.set_under_soil_heating(1);
                charge_expense(fin, finance::MONTH_GROUND_COSTS, finance::SEASON_GROUND_COSTS, 1_500_000);
                post_works_news(this, club, read_i32(club.stadium().addr()), 6);
                break 'works;
            }
            if cash > 0x47868c0 && club.reputation() > 0x2422 && ground.capacity() > 0xe09c && club.training() as u8 == 0x14 && ground.covered() == 0 {
                ground.set_covered(1);
                charge_expense(fin, finance::MONTH_GROUND_COSTS, finance::SEASON_GROUND_COSTS, 7_500_000);
                break 'works;
            }
        }
        let can = cash > 0x501bd0 || (fin_prm_is_human_club(club) != 0 && cash.wrapping_add((club.reputation() as i32).wrapping_mul(1000)) > 0x501bd0);
        if !can {
            if asked {
                post_works_refused_news(this, club, 2, -1);
            }
            break 'works;
        }
        let league = club.division();
        if !league.is_null() {
            let comp = read_usize(read_usize(G_COMP_OBJECT_TABLE).wrapping_add(read_usize(league.addr()).wrapping_mul(4)));
            if comp != 0 && read_usize(comp + 8) != 0 {
                let l = exe::comp_stats_find_club_entry(read_usize(comp + 8), club);
                if l != 0 && read_u8(l + 5) != 0 {
                    local = read_i32(l + 6).wrapping_div(read_u8(l + 5) as i32) as u32;
                }
            }
        }
        let ground = club.stadium();
        let cap = ground.capacity();
        if cap > 0x1e848 {
            break 'works;
        }
        let rep = club.reputation();
        let expand = asked
            || (cap as f64 * read_f64(rdata::F64_0_92)) < (local as i16 as i32) as f64
            || (rep.wrapping_mul(2) as i32 > cap && rep > 0x109a);
        if !expand {
            if friendly_random(0x14).wrapping_add(5) >= club.division().reputation() as i32 {
                break 'works;
            }
            let ground = club.stadium();
            let free = ground.capacity().wrapping_sub(ground.seating_capacity());
            if free <= 0 {
                break 'works;
            }
            let t = ftol(cash as f64 * read_f64(rdata::F64_0_2));
            let mut v = ((t / 75) as i16 as i32 / 500) as i16 as i32 * 500;
            if v >= free {
                v = free;
            }
            if (v as i16) < 0x1f4 {
                if ground.capacity() >= 0x7530 {
                    break 'works;
                }
                ground.set_expansion_capacity(ground.expansion_capacity().wrapping_add(0x5dc));
                post_works_refused_news(this, club, 2, 2);
                break 'works;
            }
            let v = v as i16 as i32;
            ground.set_capacity(ground.capacity().wrapping_add(v));
            let s = club.stadium();
            s.set_seating_capacity(s.seating_capacity().wrapping_add(v));
            covered!("cqc_1 seats");
            charge_expense(fin, finance::MONTH_GROUND_COSTS, finance::SEASON_GROUND_COSTS, (v / 1000 + 1).wrapping_mul(50000).wrapping_add(v.wrapping_mul(75))); // cqc1: os lugares sentados
            post_works_news(this, club, v, 3);
            break 'works;
        }
        let professional = club.professional_status() == professional_status::PROFESSIONAL;
        let base = if cash > 0x1312d00 {
            if professional { 16000 } else { 21000 }
        } else if professional {
            ftol(cash as f64 * read_f64(rdata::F64_0_1)) / 125
        } else {
            ftol(cash as f64 * read_f64(rdata::F64_0_2)) / 50
        };
        let lim = (base as i16 as i32) / 500 * 500;
        let ceiling = ground.expansion_capacity();
        let mut v = lim;
        if (lim as i16 as i32).wrapping_add(cap) > ceiling {
            let dif = ceiling.wrapping_sub(cap);
            v = if dif < 0 { 0 } else { dif };
        }
        let mut third = ceiling / 3;
        if third < 0x1388 {
            third = 0x1388;
        }
        let mut n = v as i16 as i32;
        if n >= third {
            n = third;
        }
        if (n as i16) < 0x3e8 {
            if cap < 0x7530 {
                ground.set_expansion_capacity(ground.expansion_capacity().wrapping_add(0x5dc));
            }
            if asked {
                post_works_refused_news(this, club, 2, 2);
            }
            break 'works;
        }
        let n = n as i16 as i32;
        ground.set_capacity(n.wrapping_add(cap));
        if professional {
            let s = club.stadium();
            s.set_seating_capacity(s.seating_capacity().wrapping_add(n));
            charge_expense(fin, finance::MONTH_GROUND_COSTS, finance::SEASON_GROUND_COSTS, (n / 1000 + 1).wrapping_mul(6000).wrapping_add(n).wrapping_mul(125));
            post_works_news(this, club, n, 1);
        } else {
            charge_expense(fin, finance::MONTH_GROUND_COSTS, finance::SEASON_GROUND_COSTS, n.wrapping_add((n / 1000 + 1).wrapping_mul(1000)).wrapping_mul(50));
            post_works_news(this, club, n, 2);
        }
    }
    let requests = board_requests_row(club) + 2;
    if read_u8(requests) & 0x80 != 0 {
        if cash > (500 - club.reputation() as i32).wrapping_mul(500) {
            exe::financetable_upgrade_training_facilities(this, club);
            post_works_news(this, club, -1, 8);
        } else {
            post_works_refused_news(this, club, 8, -1);
        }
        *((board_requests_row(club) + 2) as *mut u8) &= 0x7f;
    }
    pay_dividend(this, club, fin);
}

/// End-of-season training ground upgrade for AI clubs (part of `season_end_club_update`): raises club::TRAINING by chance and
/// reputation and charges the cost to the club's own finances.
pub(crate) unsafe fn upgrade_ai_training_ground(this: usize, club: Club, goal_difference: i32) {
    let manager = club.manager();
    if manager.is_null() || club.reputation() == 0 || (club.training() as u8) as i8 >= 0x14 || manager.non_player().is_null() {
        return;
    }
    if fin_prm_is_human_club(club) != 0 {
        return;
    }
    let q = ((club.reputation() as i32) / 500) as i8 as i32 + 8;
    if ((club.training() as u8) as i8 as i32) <= q || goal_difference <= 0x225510 {
        return;
    }
    if friendly_random(0x28) >= (club.manager().non_player().youngsters() as u8) as i8 as i32 {
        return;
    }
    let level = (club.addr() + club::TRAINING) as *mut i8;
    let own = || read_usize(this).wrapping_add((read_i32(club.addr()) as u32).wrapping_mul(0x167) as usize);
    let cl = *level;
    let cost = (cl as i32) * 50000 + 75000;
    if cl < 0x14 {
        *level = cl + 1;
    }
    charge_expense(Finance(own()), 0x8c, 0x12c, cost);
    let cl = *level;
    let rep = club.reputation();
    if cl < 0x14 && (rep > 0x203a || balance(Finance(own())) > 0xe4e1c0) {
        let cost = (4_500_000 - 200_000 * cl as i32).max(1_000_000);
        *level = 0x14;
        charge_expense(Finance(own()), 0x8c, 0x12c, cost);
        return;
    }
    if (cl < 0x10 && rep > 0x1482) || (cl < 0x14 && rep > 0x1c52) {
        let cost = (cl as i32) * 50000 + 75000;
        *level = cl + 1;
        charge_expense(Finance(own()), 0x8c, 0x12c, cost);
    }
}

/// End-of-season dividend (part of `season_end_club_update`) by the i64 balance, reputation, PLC flag and chairman, charged to the
/// finance record.
pub(crate) unsafe fn pay_dividend(this: usize, club: Club, fin: Finance) {
    let rep = club.reputation() as i32;
    let mut lim = rep.wrapping_mul(8000);
    if lim < 0x7a120 {
        lim = 0x7a120;
    }
    let s = balance(fin);
    let v;
    if s > lim as i64 && club.plc() != 0 {
        let r = friendly_random(0x1f5);
        if (rep as i16) < 0xfa0 {
            v = r.wrapping_add(0x5dc).wrapping_mul(rep).max(0xc350);
        } else {
            v = r.wrapping_add(0x7d0).wrapping_mul(rep);
        }
    } else {
        let mut s16 = rep as i16;
        let presence = club.chairman();
        if !presence.is_null() && !presence.non_player().is_null() {
            let e = (7i16.wrapping_sub((presence.loyalty() as u8) as i8 as i16)).wrapping_mul(3).wrapping_sub((presence.non_player().resources() as u8) as i8 as i16);
            s16 = (rep as i16).wrapping_add(e.wrapping_mul(5));
            if s16 < 0x1f4 {
                s16 = 0x1f4;
            }
        }
        let sv = s16 as i32;
        if s > sv.wrapping_mul(6000) as i64 {
            let r = friendly_random(0x1f5);
            if club.reputation() < 0xfa0 {
                covered!("cqc_1 small club dividend by chairman");
                v = r.wrapping_add(0x3e8).wrapping_mul(rep); // cqc1: the small club’s dividend by the chairman
            } else {
                v = r.wrapping_add(0x5dc).wrapping_mul(rep);
            }
        } else if s > sv.wrapping_mul(3000) as i64 {
            v = if club.reputation() < 0xfa0 { rep.wrapping_mul(500) } else { rep.wrapping_mul(750) };
        } else {
            return;
        }
    }
    covered!("cqc_1 dividend");
    fin.set_month_dividends(fin.month_dividends().wrapping_add(v));
    fin.set_season_dividends(fin.season_dividends().wrapping_add(v));
    write_i64(fin.addr(), balance(fin).wrapping_sub(v as i64)); // cqc1: the dividend leaves the balance
    exe::finance_post_dividend_news(this, club, v);
}

/// Sends news 0x177c with the club id, the amount and the `.plc()` flag to the club's manager.
///
/// SEH frame only for the local news item, no destructor on the normal path. `FinanceTable::news_dividend(club,
/// value)`, called from the club's season end (`season_end_club_update`). News 0x177c (`exe::new_newsitem`: ecx =
/// local; 2 pushes -> thiscall, ret 8) with the club id, the amount and the `.plc()` flag (`exe::newsitem_set_slot`:
/// ecx = local; 2 pushes -> thiscall, ret 8), delivered to the club's manager (`exe::news_send_to_club_manager`: ecx =
/// `[G_NEWS]`; 2 pushes -> thiscall, ret 8).
/// Original: `FinanceTable::news_dividend` (0x59fe10, fin_prm.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn news_dividend(_this: usize, club: usize, value: i32) {
    let club = Club(club);
    let mut n = [0u8; 0xe0];
    let p = n.as_mut_ptr() as usize;
    exe::new_newsitem(p, 0x177c, 0);
    exe::newsitem_set_slot(p, 0, read_usize(club.addr()) as u32);
    exe::newsitem_set_slot(p, 1, value as u32);
    exe::newsitem_set_slot(p, 2, club.plc() as i8 as i32 as u32);
    exe::news_send_to_club_manager(read_usize(G_NEWS), p, club);
}

/// Multiplies v by the exe double constant at k and truncates (_ftol).
pub(crate) unsafe fn mul_exe_f64(v: i32, k: usize) -> i32 {
    ftol(v as f64 * read_f64(k))
}

/// Calls FN_HUMAN_MANAGER_IS_HUMAN_CLUB (`exe::human_manager_is_human_club`) with (club, a, 1, 0, 0) (passes argument a as the second parameter).
pub(crate) unsafe fn is_human_club_with(club: Club, a: u32) -> u32 {
    exe::human_manager_is_human_club(club, a, 1, 0, 0)
}

/// True if the club is a national team (`exe::database_is_national_team`).
pub(crate) unsafe fn fin_prm_is_national_team(club: Club) -> bool {
    exe::database_is_national_team(club) != 0
}

/// Person's contract wage via CONTRACT_MANAGER (`contract_value`, FN_CONTRACT_MANAGER_GET_WAGE), signed.
pub(crate) unsafe fn contract_wage(person: Staff) -> i32 {
    exe::contract_manager_get_wage(read_usize(G_CONTRACT_MANAGER), person) as i32
}

/// Wage bonus for big-spending clubs (England, Italy or Spain, reputation above 4750, wealth band 0..2) by wage factor
/// w and the PLC flag.
pub(crate) unsafe fn big_spender_bonus(club: Club, band: i8, w: i32) -> i32 {
    let nation = club.nation().addr();
    if nation == 0 {
        return 0;
    }
    let n = read_i32(nation);
    if n != read_i32(KEY_NATION_ENGLAND) && n != read_i32(KEY_NATION_ITALY) && n != read_i32(KEY_NATION_SPAIN) {
        return 0;
    }
    if club.reputation() <= 0x128e || !(band == 2 || band == 1 || band == 0) {
        return 0;
    }
    let w16 = w as i16;
    let x = w16 as i32;
    let (base, oito) = if club.plc() != 0 { (0x4e2, 0x2710) } else { (0x2ee, 0x1770) };
    if w16 < 0x1676 || band == 0 {
        x.wrapping_sub(base).wrapping_mul(6)
    } else if band == 1 {
        x.wrapping_mul(8).wrapping_sub(oito)
    } else {
        x.wrapping_sub(base).wrapping_mul(10)
    }
}

/// Wage cap of a human manager from the non-player reputations (+0xb, +0xd), experience (+5), the person's age, flag
/// and job.
pub(crate) unsafe fn human_manager_wage_cap(person: Staff, np: PlayerSheet, job: i8) -> i32 {
    let age = (person.age() as u8) as i8;
    let mark = person.int_apps() != 0;
    let cx = np.current_reputation();
    let manager = job < 4 && job != 0 && job != 7;
    if cx < 0xea6 {
        let ax = np.current_ability();
        if ax < 0x3c {
            if age <= 0x17 { 0x1388 } else { 0x1388 + 0x9c4 }
        } else if ax < 0x64 {
            if (job >= 4 || job == 0) && age < 0x18 { 0x2710 } else { 0x3a98 }
        } else {
            0x61a8
        }
    } else if cx < 0x1482 {
        if np.current_ability() >= 0x64 { 0x7530 } else { 0x7530 - 5000 }
    } else if cx < 0x1c52 {
        if age > 0x22 && np.current_ability() < 0x78 {
            if manager { 0x927c } else { 0x7ef4 }
        } else {
            let cx2 = np.current_ability();
            if cx2 < 0x8c && np.world_reputation() < 0xea6 {
                0x9c40 + if mark { 0x1388 } else { 0 }
            } else if manager {
                if mark { 0xe09c } else if cx2 >= 0x8c { 0x13880 } else { 0x13880 - 15000 }
            } else {
                0xafc8
            }
        }
    } else if np.world_reputation() < 0x1a5e {
        0x186a0 + if mark { 0x61a8 } else { 0 }
    } else {
        0x2ab98
    }
}

/// Computes the highest wage the club can offer: by reputation, wealth band and nation table; with a person, by the
/// current contract, reputation squared, the roles, the human ceiling, the market, the contract near its end and the
/// chairman; without a person, by the wage table less the payroll and budget per week, with the floor, the league and
/// the nation; adjustments for clubs with `.professional_status()` 1 and 2, the league minimum + 100 and the lower of
/// both ceilings.
///
/// The asserts cite finance.CPP; 0x14ac bytes with x87. `person.get_max_wage(job_arg)`, called from the contract and
/// transfer offers, the screens and the wage bill (`update_wage_bill`, without a person and with role −1). Club with
/// `.professional_status()` = `professional_status::AMATEUR`: 0. The wage factor by reputation (/ 50, plus the wealth
/// band `wealth_band` and the nation's wage table: 0x9c8498 small nations, 0x9c8548 medium, 0x9c85f8 France and clubs
/// with `.plc()`, 0x9c86a8 the others) × 47.6 (ceiling 10000). With a person: the value of the contract at the club
/// (`contract_wage`, up to 2 × the finances' ceiling `.wage_ceiling()`, at least that; a non-player without a player
/// record (`.non_player()` without `.player()`) limited by role `.job_for_club()`), the bonus for the one who pays more
/// (`big_spender_bonus`), reputation² × 0.25 × 0.0001 + the floor `.highest_wage()`, the rules for roles 1 to 3, the
/// human's ceiling (`human_manager_wage_cap`), the nation (Basque club `exe::database_is_basque_club`, the market from
/// the transfer manager's table `[G_TRANSFER_MANAGER]` → `shortlist_manager_fields::CLUB_SHORTLISTS`, the contract near
/// its end `exe::date_days_since`), the chairman (`.chairman()`: the liking `exe::staff_is_favoured_by` and the
/// favourite `exe::club_favours_staff`, the profile `.business()`, the manager `.manager()`) and roles 1 to 6. Without
/// a person: the nation factor (`.league_standard()` / 20 × the type `.state_of_development()`, for type 1 nations),
/// the league (`.division()` and `.last_division()`, its reputation `.reputation()` cubed), the table by (factor / 10)
/// minus (`.wage_bill()` − (factor³ × nation / divisor + balance × 1.3) / 52), with the floor 0x9c83e8 or 0x9c8338, the
/// band and the nation. Then the club with `.professional_status()` 1 and 2, the league minimum + 100 and the lower of
/// the two.
/// Original: `Finance::get_max_wage` (0x5968d0, fin_prm.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn get_max_wage(fin: usize, person: usize, job_arg: u32) -> i32 {
    let fin = Finance(fin);
    let person = Staff(person);
    let mut job = job_arg as u8;
    let club = club_at(fin.club_id() as i32 as isize);
    // fix (DEFEITOS_DO_ORIGINAL 0x5968ee, 0x597019): the original keeps only eax of ftol(1.3 x balance) and adds in 32
    // bits before dividing by 52; above ~1.65 billion the club's maximum wage came out wrong; 64 bits here
    let budget = ftol_i64(read_i64(fin.addr()) as f64 * read_f64(rdata::F64_1_3));
    let mut league: i32 = 100;
    let mut factor: f64 = 0.25; // [esp + 0x3c]: 0x3fd00000_00000000
    let mut contract: usize = 0;
    if club.professional_status() == professional_status::AMATEUR {
        return 0;
    }
    let rep = club.reputation();
    let mut di: i32 = rep as i32 / 50;
    let band: i8 = if fin_prm_is_national_team(club) { 0 } else { wealth_band(fin) };
    let nation = club.nation();
    let e = |g: usize| read_i32(nation.addr()) == read_i32(g);
    let wage_table: usize = if nation.is_null() || e(KEY_NATION_WALES) || e(KEY_NATION_REPUBLIC_OF_IRELAND) || e(KEY_NATION_NORTHERN_IRELAND) || e(KEY_NATION_AUSTRALIA) {
        0x9c8498
    } else if [KEY_NATION_JAPAN, KEY_NATION_SWEDEN, KEY_NATION_CROATIA, KEY_NATION_POLAND, KEY_NATION_NORWAY, KEY_NATION_UNITED_STATES, KEY_NATION_PORTUGAL, KEY_NATION_DENMARK, KEY_NATION_FINLAND, KEY_NATION_SCOTLAND, KEY_NATION_GERMANY].iter().any(|&g| e(g)) {
        0x9c8548
    } else if e(KEY_NATION_FRANCE) || (club.plc() != 0 && band != 2 && band != 1) {
        0x9c85f8
    } else {
        0x9c86a8
    };
    let default = wage_table == 0x9c86a8;
    match band {
        0 => {
            if rep > 0x1676 {
                di = if default { (rep as i32 - 0x186a) / 25 + 0x73 } else { di + 5 };
            }
        }
        1 => {
            di = if rep <= 0x1482 { di + 5 } else if default { (rep as i32 - 0x1482) / 25 + 0x69 } else { di + 10 };
        }
        2 => {
            di = if rep <= 0x128e { di + 10 } else if default { (rep as i32 - 0x128e) / 25 + 0x5f } else { di + 0xf };
        }
        _ => {}
    }
    let mut s = ftol((di as i16) as f64 * read_f64(rdata::F64_47_6));
    if (s as i16) > 0x2710 {
        s = 0x2710;
    }
    if (di as i16) > 0xd2 {
        di = 0xd2;
    }
    let human = is_human_club_with(club, 0);
    if human != 0 && job == 0xff {
        contract = exe::contract_manager_get_contract_for_club(read_usize(G_CONTRACT_MANAGER), person, club);
        if contract != 0 {
            job = read_u8(contract + contract::SQUAD_STATUS) >> 4;
        }
    }
    let mut r: i32; // [esp + 0x18]: the ceiling that comes out
    let b20: i32;
    if !person.is_null() {
        r = 0;
        if person.club_job() == club {
            r = contract_wage(person);
            let t = fin.wage_ceiling().wrapping_mul(2);
            if r > t {
                r = t;
            }
        }
        if fin.wage_ceiling() > r {
            r = fin.wage_ceiling();
        }
        if !person.non_player().is_null() && person.player().is_null() {
            let cap = match (person.job_for_club() as i8 as i32).wrapping_sub(5) {
                0 | 1 | 2 => 0x88b8,
                3 => 0x4e20,
                4 => 0x5dc,
                5 => 0x3e8,
                _ => 0x2ee,
            };
            if r > cap {
                r = cap;
            }
        }
        b20 = big_spender_bonus(club, band, s);
    } else {
        let mut f = factor;
        if !nation.is_null() {
            let mut dl = nation.state_of_development() as i8;
            if dl < 1 {
                dl = 1;
            } else if dl > 3 {
                dl = 3;
            }
            let bl = nation.league_standard() as i8;
            let q = bl as i32 as f64 / (dl as i32 * 20) as f64;
            f = q;
            if dl == 1 {
                let m = if e(KEY_NATION_ENGLAND) || e(KEY_NATION_ITALY) || e(KEY_NATION_SPAIN) || e(KEY_NATION_JAPAN) {
                    read_f64(rdata::F64_1)
                } else if e(KEY_NATION_UNITED_STATES) {
                    read_f64(rdata::F64_0_75)
                } else {
                    let (k, tres) = if e(KEY_NATION_GERMANY) || e(KEY_NATION_FRANCE) || e(KEY_NATION_SCOTLAND) || e(KEY_NATION_HOLLAND) {
                        (0x96a5d0, false)
                    } else if e(KEY_NATION_BRAZIL) || e(KEY_NATION_ARGENTINA) || e(KEY_NATION_SWEDEN) || e(KEY_NATION_BELGIUM) || e(KEY_NATION_PORTUGAL) {
                        (0x96a5d8, false)
                    } else if e(KEY_NATION_DENMARK) || e(KEY_NATION_NORWAY) || e(KEY_NATION_FINLAND) {
                        (0x969510, true)
                    } else {
                        (0x968e80, false)
                    };
                    let d16 = di as i16 as i32;
                    if d16 <= (bl as i32).wrapping_mul(10) {
                        read_f64(k)
                    } else {
                        let div = if bl < 1 { 1 } else { bl as i32 };
                        let mut m = d16 as f64 / div as f64 * read_f64(rdata::F64_0_1) * read_f64(k);
                        if tres && !(m <= read_f64(rdata::F64_0_75)) {
                            m = read_f64(rdata::F64_0_75);
                        } else if !(m <= read_f64(rdata::F64_1)) {
                            m = read_f64(rdata::F64_1);
                        }
                        m
                    }
                };
                f = q * m;
            }
            factor = f;
            let lc = club.division();
            if !lc.is_null() {
                let d2 = club.last_division();
                let c16 = lc.reputation();
                let cubo = |x: i32| x.wrapping_mul(x).wrapping_mul(x);
                let v = if !d2.is_null() && d2.reputation() > c16 {
                    let t1 = ftol(cubo(c16 as i32) as f64 * f * read_f64(rdata::F64_NEG_1_25));
                    let t2 = ftol(cubo(d2.reputation() as i32) as f64 * f * read_f64(rdata::F64_1_25));
                    t2.wrapping_sub(t1)
                } else {
                    ftol(cubo(c16 as i32) as f64 * f * read_f64(rdata::F64_2_5))
                };
                league = if v < 0xc8 { 0xc8 } else { v };
            }
        }
        let d16 = di as i16 as i32;
        let mut q10 = (200 - d16) / 10;
        if q10 < 1 {
            q10 = 1;
        }
        let a = d16 as f64;
        let t = ftol(a * a * a * f / q10 as f64);
        covered!("cqc_2 ceiling by the table");
        if (t as i64 + budget) as i32 as i64 != t as i64 + budget {
            fixed!("0x597019", "maximum wage from {} in 64 bits (the original would take {})", t as i64 + budget, t.wrapping_add(budget as i32));
        }
        let minus = fin.wage_bill().wrapping_sub(((t as i64 + budget) / 52) as i32); // cqc2: the payroll and the budget per week
        let idx = ((d16 / 10) * 8) as isize as usize;
        let vv = read_i64(wage_table.wrapping_add(idx)).wrapping_sub(minus as i64) as f64 * f;
        let floor = read_i64((if default { 0x9c83e8usize } else { 0x9c8338 }).wrapping_add(idx)) as f64 * f;
        r = if vv <= floor { ftol(floor) } else { ftol(vv) };
        if !fin_prm_is_national_team(club) {
            match wealth_band(fin) {
                1 => r = mul_exe_f64(r, 0x9689b8),
                2 => r = mul_exe_f64(r, 0x9689c0),
                _ => {}
            }
            if !nation.is_null() {
                let ita_esp = e(KEY_NATION_ITALY) || e(KEY_NATION_SPAIN);
                if ita_esp {
                    if rep > 0x1e46 {
                        r = mul_exe_f64(r, 0x9689b8);
                    }
                } else if e(KEY_NATION_ENGLAND) && rep > 0x1e46 {
                    r = mul_exe_f64(r, 0x968fa0);
                }
                if club.plc() == 0 && rep > 0x1e46 && ita_esp {
                    r = mul_exe_f64(r, 0x9689b8);
                }
            }
        }
        b20 = big_spender_bonus(club, band, s);
    }
    if !person.is_null() {
        let repf = rep as i32 as f64;
        let t = repf * repf * factor * read_f64(rdata::F64_0_0001) + fin.highest_wage() as f64;
        let v = contract_wage(person);
        s = if (v as f64) < t {
            covered!("cqc_2 ceiling by injury_word_0c");
            ftol(repf * repf * factor * read_f64(rdata::F64_0_0001) + fin.highest_wage() as f64) // cqc2: reputation squared;
        } else {
            contract_wage(person)
        };
        let np = person.player();
        let c = job as i8;
        if !np.is_null() && np.current_reputation() > 0x1482 && (c == 3 || c == 2 || c == 1) && ((person.age() as u8) as i8) < 0x20 {
            let np2 = || person.player();
            if c == 3 {
                let bf = b20 as f64;
                let lim = bf * read_f64(rdata::F64_0_8);
                if (r as f64) < lim {
                    r = if is_human_club_with(club, 0) == 0 && !np2().is_null() && np2().current_reputation() > 0x1c52 { ftol(bf * read_f64(rdata::F64_0_9)) } else { ftol(lim) };
                }
            } else if c == 2 {
                let lim = b20 as f64 * read_f64(rdata::F64_0_9);
                if (r as f64) < lim {
                    r = if is_human_club_with(club, 0) == 0 && !np2().is_null() && np2().current_reputation() > 0x1e46 { b20 } else { ftol(lim) };
                }
            } else if r < b20 {
                r = b20;
            }
        }
        if is_human_club_with(club, 0) != 0 {
            let np = person.player();
            if !np.is_null() {
                let ceiling = human_manager_wage_cap(person, np, job as i8);
                if ceiling < r {
                    r = ceiling.wrapping_sub(ftol(r.wrapping_sub(ceiling) as f64 * read_f64(rdata::F64_NEG_0_1)));
                }
            }
        }
        let np = person.player();
        if !np.is_null() {
            if !nation.is_null() && (e(KEY_NATION_ITALY) || e(KEY_NATION_ENGLAND) || e(KEY_NATION_GERMANY) || e(KEY_NATION_FRANCE) || e(KEY_NATION_SPAIN)) {
                if exe::database_is_basque_club(club) != 0 {
                    s = mul_exe_f64(s, 0x9689b8);
                }
                let tm = read_usize(G_TRANSFER_MANAGER);
                if tm != 0 {
                    let rr = club.reputation();
                    let div: i32 = if rr < 0x3e8 { 0x3e8 } else { rr as i32 };
                    let table = read_usize(read_usize(tm + transfer_manager_fields::SHORTLIST_MANAGER) + shortlist_manager_fields::CLUB_SHORTLISTS);
                    let x = read_i16(table.wrapping_add((read_i32(club.addr()) as usize).wrapping_mul(9)) + 5) as i32;
                    let mut m = x as f64 / div as f64;
                    if !(read_f64(rdata::F64_1) < m || read_f64(rdata::F64_1) == m) {
                        m = read_f64(rdata::F64_1);
                    } else if read_f64(rdata::F64_1_2) < m {
                        m = read_f64(rdata::F64_1_2);
                    }
                    s = ftol(s as f64 * m);
                }
                // the contract near its end (0x54cdb0: lea ecx, contract + 0x2d; push [0xae2c94]; push [0xae2c90] ->
                // thiscall, ret 8), less than 200 days
                let near = || {
                    contract != 0 && person.club_job() == club && exe::date_days_since(contract + contract::CONTRACT_EXPIRES, read_usize(G_CURRENT_DATE) as u32, read_usize(G_CURRENT_DATE_LEAP) as u32) < 0xc8
                };
                let rr = club.reputation();
                let k: Option<usize> = if rr > 0x186a {
                    let np = person.player();
                    if near() {
                        let np = person.player();
                        if np.world_reputation() > 0x1482 {
                            Some(0x968978)
                        } else {
                            let ax = np.current_reputation();
                            let cl = read_u8(contract + contract::SQUAD_STATUS) & 0xf0;
                            if ax > 0x1c52 {
                                Some(0x9689c0)
                            } else if (cl == 0x30 && ax > 0x1482) || cl == 0x10 || cl == 0x20 {
                                Some(0x9689b8)
                            } else {
                                None
                            }
                        }
                    } else if np.world_reputation() > 0x1482 {
                        Some(0x9689c0)
                    } else if np.current_reputation() > 0x1a5e {
                        Some(0x9689b8)
                    } else {
                        None
                    }
                } else if rr > 0x109a {
                    if near() {
                        let cx = person.player().current_reputation();
                        let al = read_u8(contract + contract::SQUAD_STATUS) & 0xf0;
                        if cx > 0x1a5e {
                            Some(0x9689b8)
                        } else if (al == 0x30 && cx > 0x1482) || al == 0x10 || al == 0x20 {
                            Some(0x968f88)
                        } else {
                            None
                        }
                    } else if person.player().current_reputation() > 0x1e46 {
                        Some(0x968f88)
                    } else {
                        None
                    }
                } else {
                    None
                };
                if let Some(k) = k {
                    s = mul_exe_f64(s, k);
                }
            }
            let presence = club.chairman().addr();
            if presence != 0 && read_usize(presence + staff::NON_PLAYER) != 0 && (club.reputation() as i32) < person.player().current_reputation() as i32 + 0x4e2 {
                covered!("cqc_2 chairman");
                s = ftol(((read_u8(presence + staff::AMBITION) as i8 as i32) as f64 * read_f64(rdata::F64_0_01) + read_f64(rdata::F64_0_9)) * s as f64); // cqc2: o presidente;
                // 0x547810 (push pres; push person; add esp, 8 -> cdecl), 0x547790 (push club; push person; add esp, 8 -> cdecl)
                if exe::staff_is_favoured_by(person, presence) != 0 || exe::club_favours_staff(person, club) != 0 {
                    s = ftol((((club.chairman().ambition() as u8) as i8 as i32) as f64 * read_f64(rdata::F64_0_01) + read_f64(rdata::F64_1)) * s as f64);
                }
                let presence = club.chairman().addr();
                let pc = NonPlayer(read_usize(presence + staff::NON_PLAYER));
                let perfil = pc.business() as i8;
                if perfil < 6 {
                    let t = club.manager().addr();
                    let k = if t != 0 && (read_u8(t + staff::AMBITION) as i8) > 0xf && read_usize(t + staff::NON_PLAYER) != 0 && read_i16(read_usize(t + staff::NON_PLAYER) + non_player::CURRENT_REPUTATION) > 0x1c52 { 0x9689c0 } else { 0x9689b8 };
                    s = mul_exe_f64(s, k);
                } else if perfil > 0xf {
                    s = mul_exe_f64(s, 0x9689d0);
                }
                if club.plc() == 0 && ((pc.resources() as u8) as i8) > 0xf && (read_u8(presence + staff::AMBITION) as i8) > 0xf {
                    let rr = club.reputation();
                    let k = if rr >= 0xabe && person.player().current_reputation() >= 0x1c52 {
                        if rr < 0x1676 { 0x9689c0 } else { 0x96a5a8 }
                    } else {
                        0x9689b8
                    };
                    s = mul_exe_f64(s, k);
                }
            }
            let c = job as i8;
            let np = person.player();
            match c {
                1 => s = mul_exe_f64(s, 0x968928),
                2 => {
                    if is_human_club_with(club, 1) == 0 && np.current_reputation() > 0x1a5e {
                        s = mul_exe_f64(s, 0x968928);
                    } else {
                        s = ftol(s as f64);
                        let ok = is_human_club_with(club, 1) != 0 || {
                            let np = person.player();
                            !np.is_null() && np.current_reputation() < 0x1e46
                        };
                        if ok && s > 0x14c08 {
                            s = ftol(s.wrapping_sub(0x14c08) as f64 * read_f64(rdata::F64_0_2) + read_f64(rdata::F64_85000));
                        }
                    }
                }
                3 => {
                    if is_human_club_with(club, 1) == 0 && np.current_reputation() > 0x1a5e {
                        s = mul_exe_f64(s, 0x968928);
                    } else {
                        s = mul_exe_f64(s, 0x9689d0);
                        if s > 0xd6d8 {
                            s = 0xd6d8;
                        }
                    }
                }
                4 => {
                    let k = if is_human_club_with(club, 1) == 0 && np.current_reputation() > 0x1a5e { 0x9689d0 } else { 0x969040 };
                    s = mul_exe_f64(s, k);
                    if s > 0x927c {
                        s = 0x927c;
                    }
                }
                5 => {
                    s = if s > 0xc80 { ftol(s.wrapping_sub(0xc80) as f64 * read_f64(rdata::F64_0_3) + read_f64(rdata::F64_1920)) } else { mul_exe_f64(s, 0x968e48) };
                    if s > 0x30d4 {
                        s = 0x30d4;
                    }
                }
                6 => {
                    s = if s > 0xc80 { ftol(s.wrapping_sub(0xc80) as f64 * read_f64(rdata::F64_0_15) + read_f64(rdata::F64_1600)) } else { mul_exe_f64(s, 0x968968) };
                    if s > 0x203a {
                        s = 0x203a;
                    }
                }
                _ => {}
            }
        }
    } else {
        let x = (s as i16) as i32 as f64;
        s = ftol(x * x * factor * read_f64(rdata::F64_0_0001) + fin.highest_wage() as f64);
        if s < b20 {
            s = ftol(s as f64 * read_f64(rdata::F64_0_75) + b20 as f64 * read_f64(rdata::F64_0_25));
        }
        if !fin_prm_is_national_team(club) && !nation.is_null() {
            if e(KEY_NATION_GERMANY) || e(KEY_NATION_FRANCE) {
                match wealth_band(fin) {
                    1 => s = mul_exe_f64(s, 0x9689b8),
                    2 => s = mul_exe_f64(s, 0x9689c0),
                    _ => {}
                }
            } else if e(KEY_NATION_ITALY) || e(KEY_NATION_ENGLAND) || e(KEY_NATION_SPAIN) {
                match wealth_band(fin) {
                    0 => {
                        if club.reputation() > 0x109a {
                            s = mul_exe_f64(s, 0x968fa0);
                        }
                    }
                    1 => s = mul_exe_f64(s, 0x9689b8),
                    2 => s = mul_exe_f64(s, 0x9689c0),
                    _ => {}
                }
            }
        }
    }
    let kind = club.professional_status();
    if kind == 1 {
        if s < 0xfa {
            s = 0xfa;
        }
        if club.reputation() < 0x8ca && s > 0x834 {
            s = ftol((s as f64 - read_f32(rdata::F32_2100) as f64) * read_f64(rdata::F64_0_2) + read_f64(rdata::F64_2100));
        }
    } else if kind == 2 {
        s = mul_exe_f64(s, 0x969040);
        if club.reputation() < 0xabe && s > 0x4b0 {
            s = ftol((s as f64 - read_f32(rdata::F32_1200) as f64) * read_f64(rdata::F64_0_2) + read_f64(rdata::F64_1200));
        }
        if s < 0x96 {
            s = 0x96;
        }
    }
    if s < league.wrapping_add(100) {
        s = league.wrapping_add(100);
    }
    if league > r {
        return league;
    }
    if s >= r { r } else { s }
}

/// Sends news 0x177d with the club id, the amount and the works type to the club's manager.
///
/// SEH frame only for the local news item, no destructor on the normal path. `FinanceTable::news_ground_works(club,
/// value, kind)`, called from the club's season end (`season_end_club_update`: stadium purchase, heating, expansion and
/// seating, training facilities) and from the week's events (`process_club_finance_events`). News 0x177d
/// (`exe::new_newsitem`: lea ecx, local; push 0; push 0x177d -> thiscall, ret 8) with the club id, the amount and the
/// kind (signed byte; `exe::newsitem_set_slot`: lea ecx, local; 2 pushes -> thiscall, ret 8), delivered to the club's
/// manager (`exe::news_send_to_club_manager`: ecx = `[G_NEWS]`; push club; push &local -> thiscall, ret 8).
/// Original: `FinanceTable::news_ground_works` (0x59ffb0, fin_prm.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn news_ground_works(_this: usize, club: usize, value: u32, kind: u32) {
    let mut n = [0u8; 0xe0];
    let p = n.as_mut_ptr() as usize;
    exe::new_newsitem(p, 0x177d, 0);
    exe::newsitem_set_slot(p, 0, read_usize(club) as u32);
    exe::newsitem_set_slot(p, 1, value);
    exe::newsitem_set_slot(p, 2, kind as u8 as i8 as i32 as u32);
    exe::news_send_to_club_manager(read_usize(G_NEWS), p, club);
}

/// Sends news 0x1788 with the subject and the reason (2, or a random draw of 2) to the club's manager; no club,
/// nothing.
///
/// SEH frame only for the local news item, no destructor on the normal path. `FinanceTable::news_request_refused(club,
/// subject, reason)`, called from the club's season end (`season_end_club_update`: the stadium or training facilities
/// request refused). No club, nothing. News 0x1788 (`exe::new_newsitem`) with the subject (signed word) in data slot 1
/// and, in data slot 2, reason 2 or random(2) (`exe::utils_random`: push 2; add esp, 4 -> cdecl; the signed word),
/// delivered to the club's manager (`exe::news_send_to_club_manager`).
/// Original: `FinanceTable::news_request_refused` (0x59fae0, fin_prm.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn news_request_refused(_this: usize, club: usize, subject: u32, reason: u32) {
    if club == 0 {
        return;
    }
    let mut n = [0u8; 0xe0];
    let p = n.as_mut_ptr() as usize;
    exe::new_newsitem(p, 0x1788, 0);
    exe::newsitem_set_slot(p, 1, subject as u16 as i16 as i32 as u32);
    let v = if reason as u16 == 2 { 2 } else { exe::utils_random(2) };
    exe::newsitem_set_slot(p, 2, v as u16 as i16 as i32 as u32);
    exe::news_send_to_club_manager(read_usize(G_NEWS), p, club);
}

/// Returns the number of clubs (G_CLUB_COUNT).
pub(crate) unsafe fn club_count() -> u32 {
    read_u32(G_CLUB_COUNT)
}

/// writes the finances of every club into the finance.dat item (0x167 bytes × [`G_CLUB_COUNT`] (`club_count()`) from
/// [this]); no container, nothing; on error the "Error" box (finance.CPP 0x115e, 0x1166) without closing the item
/// Original: `FinanceTable::save_finance_dat` (0x59b3b0, fin_prm.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn save_finance_dat(this: usize, save: usize) {
    covered!("cpx_5 save finances");
    if save == 0 {
        return;
    }
    let mut z = exe::zopen(save, 0x9c87b0, 1, 0x16, 4);
    if z == 0 {
        show_error_at(0x9c8784, 0x115e);
        return;
    }
    if exe::zwrite(read_usize(this), 0x167, club_count(), z) != club_count() { // cpx5: the finance records
        show_error_at(0x9c8784, 0x1166);
        return;
    }
    exe::zclose(&mut z);
}

/// Reads the finances of every club from the finance.dat item into `[this]` and returns 1; no container, 0; on error
/// the "Error" box (0x1137, 0x113f) and 0 (the constructor then rebuilds the finances from scratch).
///
/// `FinanceTable::load_from_save(save)`: reads from the `finance.dat` item (`exe::zopen`, reading) the finances of all
/// clubs, 0x167 bytes × `[G_CLUB_COUNT]` (`club_count()`), into `[this]`, and returns 1. No container: 0 with no box;
/// error on open or short read: the "Error" box (finance.CPP 0x1137, 0x113f), 0, and the item stays open (as the
/// original). With 0, the constructor (0x59a55c) rebuilds each club's finances from scratch (0x5961d0).
/// Original: `FinanceTable::load_from_save` (0x59b2a0, fin_prm.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn load_from_save(this: usize, save: usize) -> u32 {
    covered!("cpx_5 load finances");
    if save == 0 {
        return 0;
    }
    let mut z = exe::zopen(save, 0x9c87b0, 0, 0x16, 4);
    if z == 0 {
        show_error_at(0x9c8784, 0x1137);
        return 0;
    }
    if exe::zread(read_usize(this), 0x167, club_count(), z) != club_count() {
        show_error_at(0x9c8784, 0x113f);
        return 0;
    }
    exe::zclose(&mut z);
    1 // cpx5: loaded (the constructor does not redo the finances)
}

/// The finance record (0x167 bytes) of the match club in `campo` (`+0x1c` home, `+0x20` away), found the way the
/// original routine finds it without `0x5a0590`.
///
/// Uses the partner club (`0x540a50`: 3 pushes; add esp, 0xc -> cdecl(club, &a, 1)) if it exists and the club is the B
/// team (a = 0), and [table] + id × 0x167. Some(0) without a club; None if it is a national team (`0x53b900`: push; add
/// esp, 4 -> cdecl): the original routine exits without doing anything.
pub(crate) unsafe fn match_club_finance(table: usize, fixture: Fixture, field: usize) -> Option<usize> {
    let club = read_usize(fixture.addr() + field);
    if club == 0 {
        return Some(0);
    }
    if exe::database_is_national_team(club) != 0 {
        return None;
    }
    let mut eh_a = 0u32;
    let p = exe::club_get_linked_b_team(club, &mut eh_a, 1);
    let c = if p != 0 && eh_a == 0 { p } else { club };
    Some(read_usize(table).wrapping_add((read_i32(c) as usize).wrapping_mul(0x167)))
}

/// Signed division truncated toward zero, as the original's magic-number divisions.
pub(crate) fn div_trunc(a: i32, b: i32) -> i32 {
    a.wrapping_div(b)
}

/// Processes a match's money: the TV money by attendance (1.75 × attendance), the gate receipts (`.gate_receipts()` of
/// the result), the match costs and the home club's expenses (with random draws), the competition TV money by stage or
/// type, divided by the nation type; in the home club's league, TV 3/4 and 1/4, the net to the home club and the
/// stadium upkeep; outside it, half of each to both.
///
/// `FinanceTable::process_match_income(fixture, result)`, called from the closing of the day's match
/// (`close_day_match`). No result (line 0xf5f) or no fixture (line 0xf64): the error box and nothing else. A national team on either side: nothing
/// (`match_club_finance`). The amounts: with attendance (`.attendance()` of the result), the TV by attendance (1 /
/// (random(10) + 2) as an integer, which is 0, plus 1.75, × attendance) and the gate receipts (`.gate_receipts()`); the
/// match costs (when neither club has `.professional_status()` = `professional_status::PROFESSIONAL`: attendance ×
/// 0.25; otherwise by bands of attendance or of the capacity `stadium::CAPACITY` of the fixture's stadium `.stadium()`,
/// with a floor of 500 by flag `.home_side_mark()`); the home club's expenses (with `.professional_status()` =
/// `professional_status::PROFESSIONAL`: random + attendance × 1.25 + reputation / 2 + 300, × 1.25 above 4750, or
/// random(400) + attendance × 1.25 + 600 without reputation; otherwise two random draws + attendance); the competition
/// TV money by stage (`.stage()`) or type (`.category()`: finals by the reputations, 6 and 4 by the competition's
/// `.reputation()`); all divided by the nation type (`.state_of_development()`: 2 and 3) and once more in Wales and the
/// Irelands. In the home club's league (`.division()` = `.competition()`, not at a neutral ground `.neutral_venue()`):
/// TV 3/4 to the home club and 1/4 to the away club (+0x158, +0xb8, balance), the net to the home club (+0x140, +0xa0,
/// balance) and, with its own stadium (`.own_stadium()`, `.stadium()`), the upkeep ((random(15) + 1) × 0.01 + 0.85) ×
/// the stadium's `stadium::CAPACITY` (`finance::SEASON_GROUND_COSTS`, `finance::MONTH_GROUND_COSTS`, subtracted from
/// the balance). Outside it: half of each to both.
/// Original: `FinanceTable::process_match_income` (0x59a5d0, fin_prm.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn process_match_income(table: usize, fixture: usize, result: usize) {
    let result = MatchRecord(result);
    let fixture = Fixture(fixture);
    if result.is_null() || fixture.is_null() {
        return show_error_at(0x9c8784, if result.is_null() { 0xf5f } else { 0xf64 }); // fin_prm.cpp
    }
    let Some(mandante) = match_club_finance(table, fixture, 0x1c) else { return };
    let Some(visitante) = match_club_finance(table, fixture, 0x20) else { return };
    let (mut tv, mut publico, mut renda) = (0i32, 0i32, 0i32);
    if (result.attendance() as i32) != 0 {
        publico = result.attendance() as i32;
        renda = result.gate_receipts();
        let q = div_trunc(1, friendly_random(10).wrapping_add(2));
        covered!("cqb_1 paying attendance");
        tv = ftol((q as f64 + read_f64(rdata::F64_1_75)) * publico as f64); // cqb1: TV by attendance (1,75);
    }
    let home = fixture.home_club();
    let away = fixture.away_club();
    let mut cost; // the original’s ebp
    if home.professional_status() != professional_status::PROFESSIONAL && away.professional_status() != professional_status::PROFESSIONAL {
        cost = ftol(publico as f64 * read_f64(rdata::F64_0_25));
    } else {
        let est = fixture.stadium();
        let x = if est == 0 {
            let k = if publico > 20000 {
                0x96a6a0
            } else if publico > 10000 {
                0x96a698
            } else if publico > 5000 {
                0x968e48
            } else {
                0x968968
            };
            publico as f64 * read_f64(k)
        } else {
            let cap = read_i32(est + stadium::CAPACITY);
            let k = if cap > 17500 {
                0x968fe0
            } else if cap > 12500 {
                0x968968
            } else if cap > 5000 {
                if publico < 5000 { 0x968e00 } else { 0x96a6a8 }
            } else {
                0x969510
            };
            cap as f64 * read_f64(k)
        };
        cost = ftol(x);
        if fixture.home_side_mark() != 0 && cost < 500 {
            cost = 500;
        }
    }
    let home = fixture.home_club();
    let mut gastos; // the original’s [esp+0x10] (starts with the attendance)
    if home.professional_status() == professional_status::PROFESSIONAL {
        let rep = home.reputation();
        if rep != 0 {
            let r = friendly_random(0xc8);
            let x = (r as f64 + publico as f64 * read_f64(rdata::F64_1_25)) + rep as f64 * read_f64(rdata::F64_0_5) + read_f64(rdata::F64_300);
            gastos = ftol(x);
            if rep > 0x128e {
                gastos = ftol(gastos as f64 * read_f64(rdata::F64_1_25));
            }
        } else {
            let r = friendly_random(0x190);
            gastos = ftol((r as f64 + publico as f64 * read_f64(rdata::F64_1_25)) + read_f64(rdata::F64_600));
        }
    } else {
        let rep = home.reputation();
        let r1 = if rep != 0 { friendly_random(ftol(rep as i32 as f64 * read_f64(rdata::F64_0_25))) } else { friendly_random(0xfa) };
        let r1f = r1 as f32; // fstp dword: the first roll stored as float
        let r2 = friendly_random(0xfa);
        gastos = ftol((r2 as f64 + r1f as f64) + publico as f64);
    }
    let mut money = 0i32; // the original’s [esp+0x1c]
    let kind_ok = match (fixture.stage() as i8 as i32).wrapping_add(1) as u32 {
        1 => {
            money = 25000;
            true
        }
        2 => {
            money = 75000;
            true
        }
        3 => {
            money = 125000;
            true
        }
        _ => false, // 0 (stage −1) and outside the table: by type
    };
    if !kind_ok {
        let t = fixture.category();
        if t == 8 || t == 7 {
            let sum = home.reputation() as i32 + away.reputation() as i32;
            money = if sum > 10000 {
                125000
            } else if sum <= 7500 {
                25000
            } else {
                75000
            };
        } else if t == 6 || t == 4 {
            let w = fixture.competition().reputation();
            let m = if w > 5 { w as i32 } else { 5 };
            money = div_trunc(m.wrapping_mul(if t == 6 { 125000 } else { 25000 }), 20);
        }
    }
    let nation = home.nation();
    let kind = if !nation.is_null() { nation.state_of_development() as i8 } else { 3 };
    if kind == 2 {
        money = div_trunc(money, 5);
        tv = div_trunc(tv, 2);
        cost = div_trunc(cost, 4);
        gastos = div_trunc(gastos, 2);
    } else if kind != 1 {
        money = div_trunc(money, 10);
        tv = div_trunc(tv, 10);
        cost = div_trunc(cost, 15);
        gastos = div_trunc(gastos, 10);
    }
    if !home.is_null() && !nation.is_null() {
        let n = read_i32(nation.addr());
        if n == read_i32(KEY_NATION_WALES) || n == read_i32(KEY_NATION_REPUBLIC_OF_IRELAND) || n == read_i32(KEY_NATION_NORTHERN_IRELAND) {
            money = div_trunc(money, 5);
            tv = div_trunc(tv, 2);
            cost = div_trunc(cost, 4);
            gastos = div_trunc(gastos, 2);
        }
    }
    let net = tv.wrapping_sub(gastos).wrapping_sub(cost).wrapping_add(renda);
    let add = |fin: usize, a: usize, b: usize, v: i32| {
        fin_prm_add_i32(fin + a, v);
        fin_prm_add_i32(fin + b, v);
        add_to_balance(Finance(fin), v as i64);
    };
    if fixture.neutral_venue() == 0 && fixture.home_club().division() == fixture.competition() {
        let x = money as f64;
        add(mandante, 0x158, 0xb8, ftol(x * read_f64(rdata::F64_0_75)));
        add(visitante, 0x158, 0xb8, ftol(x * read_f64(rdata::F64_0_25)));
        covered!("cqb_1 net to the home side");
        add(mandante, 0x140, 0xa0, net); // cqb1: the net to the home side
        let home = fixture.home_club();
        let est = home.stadium().addr();
        if home.own_stadium() != 0 && est != 0 {
            let base = read_i32(est + stadium::CAPACITY);
            let r = friendly_random(0xf).wrapping_add(1);
            let c = ftol((r as f64 * read_f64(rdata::F64_0_01) + read_f64(rdata::F64_0_85)) * base as f64);
            fin_prm_add_i32(mandante + finance::SEASON_GROUND_COSTS, c);
            fin_prm_add_i32(mandante + finance::MONTH_GROUND_COSTS, c);
            add_to_balance(Finance(mandante), -(c as i64));
        }
        return;
    }
    let half = ftol(money as f64 * read_f64(rdata::F64_0_5));
    add(mandante, 0x158, 0xb8, half);
    add(visitante, 0x158, 0xb8, half);
    let l2 = div_trunc(net, 2);
    add(mandante, 0x140, 0xa0, l2);
    add(visitante, 0x140, 0xa0, l2);
}

/// Computes the gate receipts: the price by the home club's reputation (/ 500; × 0.5 in friendlies, + 3 or + 4 in
/// competitions) × attendance, less the finance discount in the home club's league; at a neutral ground, by the
/// competition's `.reputation()`; adjusted by nation type, league, key clubs and the nation `KEY_NATION_GERMANY`.
///
/// `FinanceTable::calc_gate_receipts(fixture, attendance)`, called from the fixture record (`fill_match_record`, the
/// result's +0x38, which `process_match_income` adds to the home club's net). No fixture: the error box (line 0x10a6) and 0;
/// no attendance: 0; national team at home: 0. At a neutral ground (`.neutral_venue()`) of competition
/// `.competition()`: (its `.reputation()` + 8) × attendance. Otherwise the price by the home club's reputation
/// (`.reputation()` / 500): without a competition or in a friendly (`exe::friendly_is_friendly_competition`: push comp;
/// ecx = `[G_FRIENDLY]`; no add esp -> thiscall, ret 4), × 0.5 × attendance; otherwise + 4 (one of the clubs with
/// `.professional_status()` = `professional_status::PROFESSIONAL`) or + 3, × attendance; in the home club's league
/// (`.division()`), minus the discount (the finances' float `finance::SEASON_TICKET_RATIO`) × the amount. Then by the
/// nation type (`.state_of_development()`: 2 → /4; 3 → /10), × 1.25 in the league of `KEY_CLUB_COMP_ITALIAN_SERIE_A` or
/// by the clubs of `G_KEY_CLUB_CHELSEA` (1.5), `G_KEY_CLUB_ARSENAL` and `G_KEY_CLUB_TOTTENHAM_HOTSPUR` (1.3),
/// `G_KEY_CLUB_EVERTON` (0.75) and `G_KEY_CLUB_LIVERPOOL` (0.9), and × 1.2 in the nation of `KEY_NATION_GERMANY`.
/// Original: `FinanceTable::calc_gate_receipts` (0x59af40, fin_prm.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn calc_gate_receipts(table: usize, fixture: usize, attendance: i32) -> i32 {
    let fixture = Fixture(fixture);
    if fixture.is_null() {
        show_error_at(0x9c8784, 0x10a6); // fin_prm.cpp
        return 0;
    }
    if attendance == 0 {
        return 0;
    }
    let Some(fin) = match_club_finance(table, fixture, 0x1c) else { return 0 };
    let comp = fixture.competition();
    let mut v: i32;
    if fixture.neutral_venue() != 0 && !comp.is_null() {
        v = (comp.reputation() as i32).wrapping_add(8).wrapping_mul(attendance);
    } else {
        let home = fixture.home_club();
        covered!("cqb_1 price by injury_word_0c");
        let price = div_trunc(home.reputation() as i32, 500); // cqb1: the price by reputation
        let friendly = !comp.is_null() && {
            exe::friendly_is_friendly_competition(read_usize(G_FRIENDLY), comp) != 0
        };
        if comp.is_null() || friendly {
            v = ftol(price as f64 * read_f64(rdata::F64_0_5) * attendance as f64);
        } else if home.professional_status() == professional_status::PROFESSIONAL || fixture.away_club().professional_status() == professional_status::PROFESSIONAL {
            v = price.wrapping_add(4).wrapping_mul(attendance);
        } else {
            v = price.wrapping_add(3).wrapping_mul(attendance);
        }
        if fin != 0 && home.division() == comp {
            let desconto = read_f32(fin + finance::SEASON_TICKET_RATIO) as f64;
            v = ftol(v as f64 - desconto * v as f64);
        }
    }
    let home = fixture.home_club();
    let nation = home.nation();
    let kind = if !nation.is_null() { nation.state_of_development() as i8 } else { 3 };
    if kind == 2 {
        v = div_trunc(v, 4);
    } else if kind != 1 {
        v = div_trunc(v, 10);
    }
    let league = home.division().addr();
    let k = if league != 0 && read_i32(league) == read_i32(KEY_CLUB_COMP_ITALIAN_SERIE_A) {
        Some(0x968928)
    } else {
        let id = read_i32(home.addr());
        if id == read_i32(G_KEY_CLUB_CHELSEA) {
            Some(0x968940)
        } else if id == read_i32(G_KEY_CLUB_ARSENAL) {
            Some(0x968de8)
        } else if id == read_i32(G_KEY_CLUB_EVERTON) {
            Some(0x969040)
        } else if id == read_i32(G_KEY_CLUB_LIVERPOOL) {
            Some(0x9689d8)
        } else if id == read_i32(G_KEY_CLUB_TOTTENHAM_HOTSPUR) {
            Some(0x968de8)
        } else {
            None
        }
    };
    if let Some(k) = k {
        v = ftol(v as f64 * read_f64(k));
    }
    if !nation.is_null() && read_i32(nation.addr()) == read_i32(KEY_NATION_GERMANY) {
        v = ftol(v as f64 * read_f64(rdata::F64_1_2));
    }
    v
}

/// adds the fine to the season (`.season_fines()`) and month (`.month_fines()`) fines and takes it from the balance
/// Original: `Finance::pay_league_fine` (0x599850, fin_prm.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn pay_league_fine(this: usize, value: i32) {
    let this = Finance(this);
    this.set_season_fines(this.season_fines().wrapping_add(value));
    this.set_month_fines(this.month_fines().wrapping_add(value));
    add_to_balance(this, -(value as i64));
}

/// Returns the finance i64 balance (+0) split as (low u32, high i32).
pub(crate) unsafe fn balance_halves(fin: Finance) -> (u32, i32) {
    (read_u32(fin.addr()), read_i32(fin.addr() + finance::BALANCE + 4))
}

/// Adds v to finance fields +0x154 and +0xb4 and to the i64 balance.
pub(crate) unsafe fn credit_income(fin: Finance, v: i32) {
    fin.set_season_other_income(fin.season_other_income().wrapping_add(v));
    fin.set_month_other_income(fin.month_other_income().wrapping_add(v));
    credit_balance(fin, v);
}

/// True if the club's nation is Sweden, Norway or Denmark (event value drops to one third).
pub(crate) unsafe fn is_scandinavian_club(club: Club) -> bool {
    let nation = club.nation().addr();
    if nation == 0 {
        return false;
    }
    let n = read_i32(nation);
    n == read_i32(KEY_NATION_SWEDEN) || n == read_i32(KEY_NATION_NORWAY) || n == read_i32(KEY_NATION_DENMARK)
}

/// Tries a cash boost for the club: outside seven nations and `.professional_status()` 2 and 3, the divisor by wealth
/// band and reputation; with the chairman record, three random draws (against `non_player::BUSINESS`, the debt and 750
/// × `non_player::RESOURCES`) give (3 × (`non_player::RESOURCES`)² + 750) × reputation + 1 million plus the balance;
/// without it, two draws give (reputation + 1000) × 1000; a third in three nations; then the money, the news by type
/// and the end of the crisis.
///
/// `FinanceTable::try_finance_boost_event(club, fin)`, called from the week's events pass
/// (`process_club_finance_events`). Outside Wales, the Irelands and the nations of `KEY_NATION_NORWAY`,
/// `KEY_NATION_DENMARK`, `KEY_NATION_SWEDEN` and `KEY_NATION_BELGIUM`, and without `.professional_status()` at 2 or 3.
/// The divisor by the band (`wealth_band`): rich 0.001; 0 by reputation (up to 4250: 0.0125 with the chairman's
/// (`.chairman()`) `.ambition()` and the record's (`.non_player()`) `non_player::RESOURCES` above 15, otherwise 0.0075;
/// up to 6250: 0.05 or 0.025 the same way; above: 0.025); −1: 0.1 above 5250, 0.075 above 3250, 0.025; −2: 0.125 above
/// 3750, 0.075. With the chairman's record: random(its `non_player::BUSINESS`) above random(30 / divisor),
/// random(`non_player::RESOURCES` × 1 million) above the debt and reputation below 750 × `non_player::RESOURCES`: (3 ×
/// (`non_player::RESOURCES`)² + 750) × reputation + 1 million, plus the low balance (less if the balance is negative),
/// with the ceiling of reputation² + 1.5 million below 2000. Without it: random(15000 / divisor) below the reputation
/// and random(8) zero: (reputation + 1000) × 1000. A third in the nations of `is_scandinavian_club`
/// (`KEY_NATION_SWEDEN`, `KEY_NATION_NORWAY` and `KEY_NATION_DENMARK`). Into `.season_other_income()`,
/// `.month_other_income()` and the balance (`credit_income`); the news (`post_finance_boost_news`,
/// `exe::finance_post_finance_boost_news`) by type (by the budget `transfer_budget`, the flag `.plc()` and random draws
/// of 4: 3, 5, 6, 7 with `.set_plc(1)`, or 1); with the record, its `.resources()` drops by 1 above 5; ends the crisis
/// (`.set_crisis_state(0)`); returns 1.
/// Original: `FinanceTable::try_finance_boost_event` (0x59e050, fin_prm.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn try_finance_boost_event(this: usize, club: usize, fin: usize) -> u32 {
    let fin = Finance(fin);
    let club = Club(club);
    if !club.is_null() {
        let nation = club.nation().addr();
        if nation != 0 {
            let n = read_i32(nation);
            if [KEY_NATION_WALES, KEY_NATION_REPUBLIC_OF_IRELAND, KEY_NATION_NORTHERN_IRELAND, KEY_NATION_NORWAY, KEY_NATION_DENMARK, KEY_NATION_SWEDEN, KEY_NATION_BELGIUM].iter().any(|&g| n == read_i32(g)) {
                return 0;
            }
            let m = club.professional_status();
            if m == 2 || m == 3 {
                return 0;
            }
        }
    }
    let rep = club.reputation();
    let presence = club.chairman();
    let strong = |a: usize, b: usize| a != 0 && b != 0; // (pointers checked before the bytes)
    let div = match wealth_band(fin) {
        -2 => read_f64(if rep > 0xea6 { 0x968fd0 } else { 0x96a730 }),
        -1 => read_f64(if rep > 0x1482 { 0x967880 } else if rep > 0xcb2 { 0x96a730 } else { 0x967878 }),
        0 => {
            if rep <= 0x109a {
                let sheet = if !presence.is_null() { presence.non_player() } else { NonPlayer(0) };
                if strong(presence.addr(), sheet.addr()) && presence.ambition() > 0xf && sheet.resources() > 0xf {
                    read_f64(rdata::F64_0_0125)
                } else {
                    covered!("cqb_2 low band 0 divisor");
                    read_f64(rdata::F64_0_0075) // cqb2: the divisor of low-reputation band 0;
                }
            } else if rep < 0x186a {
                let sheet = if !presence.is_null() { presence.non_player() } else { NonPlayer(0) };
                if strong(presence.addr(), sheet.addr()) && sheet.resources() > 0xf && presence.ambition() > 0xf {
                    read_f64(rdata::F64_0_05)
                } else {
                    read_f64(rdata::F64_0_025)
                }
            } else {
                read_f64(rdata::F64_0_025)
            }
        }
        _ => read_f64(rdata::F64_0_001),
    };
    let sheet = if !presence.is_null() { presence.non_player() } else { NonPlayer(0) };
    let value;
    if !presence.is_null() && !sheet.is_null() {
        covered!("cqb_2 with the record");
        let r1 = friendly_random(ftol(read_f64(rdata::F64_30) / div)); // cqb2: the random draw with the player sheet;
        let r2 = friendly_random(sheet.business() as i8 as i32);
        if r2 <= r1 {
            return 0;
        }
        let (lo, hi) = balance_halves(fin);
        let n = read_i8(club.chairman().non_player().addr() + non_player::RESOURCES) as i32;
        let r3 = friendly_random(n.wrapping_mul(1_000_000)) as i64;
        let debt = ((hi as i64) << 32 | lo as i64).wrapping_neg();
        if r3 <= debt {
            return 0;
        }
        let rep = rep as i32;
        let n = read_i8(club.chairman().non_player().addr() + non_player::RESOURCES) as i32;
        if rep >= n.wrapping_mul(750) {
            return 0;
        }
        // simplification: the original does pow(+0x20, 2.0) (0x945ff0); the square of a byte is exact in both
        let mut v = ftol(((n as f64 * n as f64) * read_f64(rdata::F64_3) + read_f64(rdata::F64_750)) * rep as f64 + read_f64(rdata::F64_1000000));
        v = if hi < 0 { v.wrapping_sub(lo as i32) } else { v.wrapping_add(lo as i32) };
        if club.reputation() < 0x7d0 {
            let ceiling = rep.wrapping_mul(rep).wrapping_add(0x16e360);
            if v > ceiling {
                v = ceiling;
            }
        }
        if is_scandinavian_club(club) {
            v /= 3;
        }
        value = v;
    } else {
        covered!("cqb_2 without the record");
        let r = friendly_random(ftol(read_f64(rdata::F64_15000) / div)); // cqb2: the random draw without the player sheet;
        if rep as i32 <= r {
            return 0;
        }
        if friendly_random(8) != 0 {
            return 0;
        }
        let mut v = (club.reputation() as i32).wrapping_add(1000).wrapping_mul(1000);
        if is_scandinavian_club(club) {
            v /= 3;
        }
        value = v;
    }
    credit_income(fin, value);
    let budget = transfer_budget(fin) as i32;
    let mark = club.plc();
    let with_sheet = !presence.is_null() && !sheet.is_null();
    let mut kind = 0u32;
    if budget <= 0 && mark == 0 {
        kind = 3;
    } else if mark != 0 && friendly_random(4) == 0 {
        kind = 5;
    }
    if kind == 0 {
        if friendly_random(4) == 0 {
            if with_sheet {
                let r2 = club.reputation() as i32;
                let t = ftol(r2.wrapping_mul(r2) as f64 * read_f64(rdata::F64_0_3));
                if value < t && value > 50000 {
                    kind = 6;
                }
            } else {
                kind = 6;
            }
        }
    }
    if kind == 0 {
        let nation = club.nation().addr();
        if club.plc() == 0 && club.reputation() > 0x128e && friendly_random(4) == 0
            && (!with_sheet || (nation != 0 && read_i32(nation) != read_i32(KEY_NATION_ITALY)))
        {
            post_finance_boost_news(this, club, value, budget as u32, 7);
            club.set_plc(1);
            kind = 7;
        } else {
            kind = 1;
        }
    }
    if kind != 7 {
        post_finance_boost_news(this, club, value, budget as u32, kind);
    }
    if with_sheet {
        let f = club.chairman().non_player();
        let x = f.resources();
        if x > 5 {
            f.set_resources(x - 1);
        }
    }
    fin.set_crisis_state(0);
    1
}

/// The comparer of the rare finance events, as a dry run (model RARE_FINANCE_EVENT_DRY_RUN: the copy without the news
/// item or the budget, which allocate; without the chairman change in `try_board_takeover`).
///
/// The copy and the original start from the same state (the finance record, the random draw and the `extras`). With no
/// event: everything equal; with an event: the return value, the balance, +0xb4, +0x154, +0x165 and the `conferir`
/// regions (the news type and the +0x82 mark depend on the budget, and so do the random draws after it).
pub(crate) unsafe fn compare_rare_finance_event(name: &str, fin: usize, extras: &[(usize, usize)], check: &[usize], original: impl FnOnce() -> u32, copy: impl FnOnce() -> u32) -> u32 {
    let mut regions = vec![(fin, 0x167)];
    regions.extend(crate::rng::STATE_REGIONS);
    regions.extend_from_slice(extras);
    let before = crate::comparison::MemorySnapshot::read(&regions);
    RARE_FINANCE_EVENT_DRY_RUN.store(true, Relaxed);
    let n = crate::rng::pause_trace(|| crate::rng::without_counting(copy));
    RARE_FINANCE_EVENT_DRY_RUN.store(false, Relaxed);
    let mr = crate::comparison::MemorySnapshot::read(&regions);
    before.write_back();
    let r = original();
    let mo = crate::comparison::MemorySnapshot::read(&regions);
    let same = if r == 0 && n == 0 {
        mo == mr
    } else {
        let (a, b) = (&mo.0[0].1, &mr.0[0].1);
        let fields = r == n && a[..8] == b[..8] && a[0xb4..0xb8] == b[0xb4..0xb8] && a[0x154..0x158] == b[0x154..0x158] && a[0x165] == b[0x165];
        fields && check.iter().all(|&k| mo.0[3 + k].1 == mr.0[3 + k].1)
    };
    SCOREBOARD.record(same, || format!("{}(fin {:#x}) original={} {:x?} rust={} {:x?}", name, fin, r, mo, n, mr));
    r
}

/// Tries a board takeover of an indebted club: the divisor by band and the factor by reputation and league; random
/// draws by the chairman record and by 15000 / divisor; (reputation + 1000) × 1000 less the balance (or just what
/// clears the balance); with the record, the new chairman (drawn nation, names and record); the news (type 2) and the
/// end of the crisis.
///
/// `FinanceTable::try_board_takeover(club, fin)`, called from the week's events pass (`process_club_finance_events`,
/// clubs in debt). The divisor by the band (`wealth_band`: −2: 0.4 above reputation 4250, otherwise 0.25; −1: 0.2 or
/// 0.05; others: 0.001) and the factor (reputation × 0.002 / the `.reputation()` of league `.division()`, at least
/// 0.75; without a league 0.5). With the chairman's (`.chairman()`) record (`staff::NON_PLAYER`): random(its
/// `.wing_back()`) zero; without it: random(20) zero. Then random(15000 / divisor) below reputation × factor:
/// (reputation + 1000) × 1000 minus the low balance; above 40 million, with the reputation below random(2500) + 2000,
/// only what clears the balance. Into `.month_other_income()`, `.season_other_income()` and the balance; with the
/// record, the new chairman: the nation (`staff::NATION`: the club's if random(1000) ≠ 0, otherwise a drawn one), the
/// names (`exe::database_pick_first_name_for_nation`, `exe::database_get_empty_common_name`,
/// `exe::database_pick_second_name_for_nation`) and the record (+0x1d, +0xf, +0x16, +0x20 = random(20) + 1;
/// `non_player::RESOURCES` drawn again if it came out below 5); the news (`post_finance_boost_news`,
/// `exe::finance_post_finance_boost_news`, type 2, with the budget `transfer_budget`); ends the crisis
/// (`.set_crisis_state(0)`); returns 1.
/// Original: `FinanceTable::try_board_takeover` (0x59e940, fin_prm.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn try_board_takeover(this: usize, club: usize, fin: usize) -> u32 {
    let fin = Finance(fin);
    let club = Club(club);
    let rep = club.reputation();
    let div = match wealth_band(fin) {
        -2 => if rep > 0x109a { 0.4f64 } else { 0.25 },
        -1 => if rep > 0x109a { 0.2 } else { 0.05 },
        _ => 0.001,
    };
    let league = club.division();
    let mut factor = if !league.is_null() {
        let k = rep as i32 as f64 * read_f64(rdata::F64_0_002) / league.reputation() as i32 as f64;
        if !(k >= read_f64(rdata::F64_0_75)) { read_f64(rdata::F64_0_75) } else { k } // fcomp: smaller or unordered (NaN) becomes 0.75;
    } else {
        0.5
    };
    let presence = club.chairman().addr();
    let sheet = PlayerSheet(if presence != 0 { read_usize(presence + staff::NON_PLAYER) } else { 0 });
    let with_sheet = presence != 0 && !sheet.is_null();
    let first = if with_sheet { friendly_random(sheet.wing_back() as i32) } else { friendly_random(0x14) };
    if first != 0 {
        return 0;
    }
    factor *= club.reputation() as i32 as f64;
    let r = friendly_random(ftol(read_f64(rdata::F64_15000) / div));
    if r as f64 >= factor {
        return 0;
    }
    covered!("cqb_2 chairman change");
    let (lo, _) = balance_halves(fin);
    let mut v = (club.reputation() as i32).wrapping_add(1000).wrapping_mul(1000).wrapping_sub(lo as i32);
    if v > 0x2625a00 {
        let s = friendly_random(0x9c4);
        if (club.reputation() as i32) < s.wrapping_add(0x7d0) {
            v = (balance_halves(fin).0 as i32).wrapping_neg();
        }
    }
    fin.set_month_other_income(fin.month_other_income().wrapping_add(v));
    fin.set_season_other_income(fin.season_other_income().wrapping_add(v));
    credit_balance(fin, v);
    let budget = transfer_budget(fin);
    if with_sheet && !RARE_FINANCE_EVENT_DRY_RUN.load(Relaxed) {
        let presence = club.chairman().addr();
        let nation = club.nation().addr();
        let new = if nation != 0 && friendly_random(0x3e8) != 0 {
            nation
        } else {
            let k = friendly_random(read_i32(G_NATION_COUNT));
            read_usize(G_NATION_TABLE).wrapping_add((k as usize).wrapping_mul(nation::SIZE))
        };
        write_usize(presence + staff::NATION, new);
        // 0x539c60, 0x53a5b0, 0x53a1b0: push nation; call (add esp, 0xc after the three) -> cdecl(nation)
        let x = exe::database_pick_first_name_for_nation(club.chairman().nation().addr()) as u32;
        club.chairman().set_first_name((x) as usize);
        let x = exe::database_get_empty_common_name(club.chairman().nation().addr()) as u32;
        club.chairman().set_common_name((x) as usize);
        let x = exe::database_pick_second_name_for_nation(club.chairman().nation().addr()) as u32;
        club.chairman().set_second_name((x) as usize);
        if !club.chairman().non_player().is_null() {
            for o in [0x1dusize, 0xf, 0x16, 0x20] {
                let x = (friendly_random(0x14) as u8).wrapping_add(1);
                write_u8(club.chairman().non_player().addr() + o, x);
            }
            if club.chairman().non_player().resources() < 5 {
                let x = (friendly_random(0x14) as u8).wrapping_add(1);
                write_u8(club.chairman().non_player().addr() + non_player::RESOURCES, x);
            }
        }
    }
    post_finance_boost_news(this, club, v, budget, 2);
    fin.set_crisis_state(0);
    1
}

/// adds the amount to the season (`.season_other_costs()`) and month (`.month_other_costs()`) other costs and takes it
/// from the balance
/// Original: `Finance::pay_other_costs` (0x5999e0, fin_prm.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn pay_other_costs(this: usize, value: i32) {
    let this = Finance(this);
    this.set_season_other_costs(this.season_other_costs().wrapping_add(value));
    this.set_month_other_costs(this.month_other_costs().wrapping_add(value));
    add_to_balance(this, -(value as i64));
}

/// Recomputes the wage bill: sums the squad wages (less the other club's share for loanees) and the staff wages into
/// the wage bill (`finance::WAGE_BILL`) and the highest wage (`finance::HIGHEST_WAGE`); with fewer than 15 players, the
/// missing places at a wage by reputation; plus reputation² × a factor by club type and nation; the wage ceiling
/// (`finance::WAGE_CEILING`) by `get_max_wage`.
///
/// `Finance::update_wage_bill()`, called from the daily finance pass (0x59b9c0, on Saturdays, clubs with a nation),
/// contract signing (`sign_contract`), the daily contracts pass (0x4c7ac0), loans (`sign_loan_contract`, `end_loan`)
/// and the wage bills at creation (`refresh_all_wage_bills`). Clears the highest wage (`finance::HIGHEST_WAGE`) and the
/// bill (`finance::WAGE_BILL`) and sums the wages (the contract's `contract::WAGE`) of the 50 squad slots (`.squad(k)`;
/// contract with the club `exe::contract_manager_get_contract_for_club`; wage −1: the default wage
/// `exe::staff_contract_default_staff_contract` truncated; on loan (`exe::contract_manager_get_loan_contract`) outside
/// type 6 (`contract::CONTRACT_TYPE`): minus the other contract's wage) and of the staff (+0x19f × 5, +0x1b3 × 7,
/// +0x1cf × 3, contract `exe::contract_manager_get_contract`). Squad with fewer than 15 slots filled: the missing ones
/// at a wage by reputation (`.reputation()`: above 4750, rep − 1950; above 2250, (rep − 2250) × 0.5 + 550; otherwise
/// rep × 0.25; outside type 1 (`.professional_status()` = `professional_status::PROFESSIONAL`), × 0.5; divided by the
/// nation type (`nation::STATE_OF_DEVELOPMENT`, between 1 and 3)). Plus reputation² × k (type 1: England and Italy
/// 0.001 / 0.0008 / 0.0006 above 5250 / 3250; others 0.0004; outside type 1: 0.0002 above 3250, otherwise 0.0001),
/// truncated. The wage ceiling (`finance::WAGE_CEILING`) is redone by Finance::get_max_wage (`FN_FINANCE_GET_MAX_WAGE`,
/// 0, −1).
/// Original: `Finance::update_wage_bill` (0x598370, finance.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn update_wage_bill(this: usize) {
    let this = Finance(this);
    let ceiling: unsafe extern "thiscall" fn(usize, u32, i32) -> i32 = core::mem::transmute(FN_FINANCE_GET_MAX_WAGE);
    write_i32(this.addr() + finance::HIGHEST_WAGE, 0);
    this.set_wage_bill(0);
    let club = Club(read_usize(G_CLUB_TABLE).wrapping_add(read_usize(this.addr() + finance::CLUB_ID).wrapping_mul(club::SIZE)));
    let mut ocupadas: i8 = 0;
    for k in 0..50usize {
        let p = club.squad(k);
        if p == 0 {
            continue;
        }
        ocupadas = ocupadas.wrapping_add(1);
        let c = exe::contract_manager_get_contract_for_club(read_usize(G_CONTRACT_MANAGER), p, club);
        if c == 0 {
            continue;
        }
        let mut w = read_i32(c + contract::WAGE);
        if w == -1 {
            w = ftol(exe::staff_contract_default_staff_contract(c, p, club, 0, (-1) as i32 as u32, 0xb, 0));
        }
        if exe::contract_manager_get_loan_contract(read_usize(G_CONTRACT_MANAGER), p) != 0 && read_u8(c + contract::CONTRACT_TYPE) & 0x3f != 6 {
            w = w.wrapping_sub(read_i32(exe::contract_manager_get_loan_contract(read_usize(G_CONTRACT_MANAGER), p) + contract::WAGE)); // the share of the other contract
        }
        if w > read_i32(this.addr() + finance::HIGHEST_WAGE) {
            write_i32(this.addr() + finance::HIGHEST_WAGE, w);
        }
        this.set_wage_bill(this.wage_bill().wrapping_add(w));
    }
    // the staff: the sum goes to the payroll after the three lists (the same sum, in 32 bits)
    let mut staff = 0i32;
    for (base, n) in [(0x19fusize, 5usize), (0x1b3, 7), (0x1cf, 3)] {
        for k in 0..n {
            let p = read_usize(club.addr() + base + 4 * k);
            if p == 0 {
                continue;
            }
            let c = exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), p);
            if c == 0 {
                continue;
            }
            let w = read_i32(c + contract::WAGE);
            if w > read_i32(this.addr() + finance::HIGHEST_WAGE) {
                write_i32(this.addr() + finance::HIGHEST_WAGE, w);
            }
            staff = staff.wrapping_add(w);
        }
    }
    if staff != 0 {
        covered!("cpz_11 staff payroll");
        this.set_wage_bill(this.wage_bill().wrapping_add(staff)); // cpz11: the staff on the payroll
    }
    let tipo1 = club.professional_status() == professional_status::PROFESSIONAL;
    let rep = club.reputation() as i32;
    if ocupadas < 15 {
        let mut v = if rep > 0x128e {
            rep - 0x79e
        } else if rep > 0x8ca {
            ftol((rep - 0x8ca) as f64 * read_f64(rdata::F64_0_5) + read_f64(rdata::F64_550))
        } else {
            ftol(rep as f64 * read_f64(rdata::F64_0_25))
        };
        if !tipo1 {
            v = ftol(v as f64 * read_f64(rdata::F64_0_5));
        }
        let nation = club.nation().addr();
        if nation != 0 {
            let t = (read_u8(nation + nation::STATE_OF_DEVELOPMENT) as i8).clamp(1, 3) as i32;
            v = v.wrapping_div(t);
        }
        let foul = 15 - ocupadas as i32;
        this.set_wage_bill(this.wage_bill().wrapping_add(foul.wrapping_mul(v)));
    }
    let k = if tipo1 {
        let nation = club.nation().addr();
        let grande = nation != 0 && (read_i32(nation) == read_i32(KEY_NATION_ENGLAND) || read_i32(nation) == read_i32(KEY_NATION_ITALY));
        if !grande {
            0x96a608
        } else if rep > 0x1482 {
            0x96a350
        } else if rep > 0xcb2 {
            0x96a618
        } else {
            0x96a610
        }
    } else if rep > 0xcb2 {
        0x96a600
    } else {
        0x96a5c0
    };
    covered!("cpz_11 payroll by injury_word_0c");
    let folha = ftol(rep.wrapping_mul(rep) as f64 * read_f64(k) + this.wage_bill() as f64); // cpz11: the reputation on the payroll
    this.set_wage_bill(folha);
    let t = ceiling(this.addr(), 0, -1);
    write_i32(this.addr() + finance::WAGE_CEILING, t);
}

/// at game creation, the wage bill of every club up to the first national team
/// Original: `FinanceTable::refresh_all_wage_bills` (0x59cf50, finance.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn refresh_all_wage_bills(this: usize) {
    let mut fin = read_usize(this);
    let mut i = 0i32;
    while i < read_i32(G_CLUB_COUNT) {
        let club = read_usize(G_CLUB_TABLE).wrapping_add((i as usize).wrapping_mul(club::SIZE));
        if exe::database_is_national_team(club) != 0 {
            break;
        }
        exe::finance_update_wage_bill(fin);
        fin = fin.wrapping_add(0x167);
        i += 1;
    }
}

/// Returns the days until the season start of the club's nation, inside the season ticket window (up to two months
/// before); flags whether the season year has come.
///
/// `finance_get_days_to_season_start(club, &passed)`, called from the daily finance pass (0x59b9c0; ecx holds the
/// table, which it does not read): days until the start of the season of the club's nation (72-byte row at 0xb63d60 via
/// `exe::key_nation_index_of_club`; without a row, the "Error" box at line 0x1185 and 0). `passed` = 1 if today's year
/// (`G_CURRENT_DATE_YEAR`) reaches the season year (2002 with `key_nation_record::SPLIT_SEASON_FLAG`, otherwise the
/// year of the game start `G_GAME_START_DATE_YEAR` + 1). Start month (`key_nation_record::START_MONTH`) below 2: in the
/// start year (`key_nation_record::START_DATE_YEAR`), only after month 12 − start month; in another year, only before
/// the start month; otherwise, only 0..2 months before the start. Inside the window, the days until the start date
/// (`key_nation_record::START_DATE`, `exe::date_days_since`) if positive; outside, 0.
/// Original: `finance_get_days_to_season_start` (0x59b4c0, finance.cpp, thiscall, ret 8 (o ecx não é lido)).
pub(crate) unsafe extern "thiscall" fn finance_get_days_to_season_start(_this: usize, club: usize, passed: *mut u32) -> i32 {
    *passed = 0;
    let k = exe::key_nation_index_of_club(club) as i8;
    if k < 0 {
        show_error_at(0x9c8784, 0x1185);
        return 0;
    }
    let e = 0xb63d60usize.wrapping_add((k as isize * 72) as usize);
    let year: u16 = if read_usize(e + key_nation_record::SPLIT_SEASON_FLAG) != 0 { 0x7d2 } else { (read_i16(G_GAME_START_DATE_YEAR) as u16).wrapping_add(1) };
    if read_i16(G_CURRENT_DATE_YEAR) as u16 >= year {
        *passed = 1;
    }
    let start = read_u8(e + key_nation_record::START_MONTH) as i8;
    let year_of_start = read_i16(e + key_nation_record::START_DATE_YEAR) as u16;
    let month = exe::date_get_month(G_CURRENT_DATE) as i8;
    let window = if start < 2 {
        if year_of_start == read_i16(G_CURRENT_DATE_YEAR) as u16 {
            month as i32 > 12 - start as i32
        } else {
            month < start
        }
    } else {
        let d = start.wrapping_sub(month);
        (0..=2).contains(&d)
    };
    if !window {
        return 0;
    }
    let r = exe::date_days_since(e + key_nation_record::START_DATE, read_usize(G_CURRENT_DATE) as u32, read_usize(G_CURRENT_DATE_LEAP) as u32);
    if r > 0 {
        covered!("cpz_11 days until the season");
        return r; // cpz11: the days until the season
    }
    0
}

/// Adds v to the i64 at address a.
pub(crate) unsafe fn fin_prm_add_i64(a: Finance, v: i64) {
    write_i64(a.addr(), read_i64(a.addr()).wrapping_add(v));
}

/// Adds v to the i32 at address a.
pub(crate) unsafe fn fin_prm_add_i32(a: usize, v: i32) {
    write_i32(a, read_i32(a).wrapping_add(v));
}

/// Builds an i64 from low and high dwords.
pub(crate) fn i64_from_halves(low: u32, high: u32) -> i64 {
    ((high as u64) << 32 | low as u64) as i64
}

/// Adds the amount (64 bits) to the sales of the month (`.month_players_sold()`) and of the year
/// (`.season_players_sold()`) and to the balance.
///
/// `amount.add_players_sold()` (64-bit amount), called from the transfer payment
/// (TRANSFER_MANAGER::pay_fee_and_record_clauses `pay_fee_and_record_clauses` and the instalments 0x8caf.., 0x8cb3..)
/// and from the previous clubs' share (`pay_former_club_fee_cuts`): adds the amount to the sales of the month
/// (`.month_players_sold()`) and of the year (`.season_players_sold()`), in 64 bits, and to the balance (i64 at +0,
/// `fin_prm_add_i64`).
/// Original: `Finance::add_players_sold` (0x599800, finance.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn add_players_sold(this: usize, low: u32, high: u32) {
    let this = Finance(this);
    let v = i64_from_halves(low, high);
    this.set_month_players_sold(this.month_players_sold().wrapping_add(v));
    this.set_season_players_sold(this.season_players_sold().wrapping_add(v));
    if v != 0 {
        covered!("cpz_12 sale received"); // only a nonzero value changes the balance
    }
    fin_prm_add_i64(this, v); // cpz12: the sale enters the balance
}

/// Adds the amount (64 bits) to the purchases of the month (`.month_players_bought()`) and of the year
/// (`.season_players_bought()`) and takes it from the balance.
///
/// `amount.pay_players_bought()` (64-bit amount), called from the transfer payment (`pay_fee_and_record_clauses`) and
/// the instalments (0x8caf.., 0x8cb3..): adds the amount to the purchases of the month (`.month_players_bought()`) and
/// of the year (`.season_players_bought()`), in 64 bits, and subtracts it from the balance.
/// Original: `Finance::pay_players_bought` (0x599890, finance.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn pay_players_bought(this: usize, low: u32, high: u32) {
    let this = Finance(this);
    let v = i64_from_halves(low, high);
    this.set_month_players_bought(this.month_players_bought().wrapping_add(v));
    this.set_season_players_bought(this.season_players_bought().wrapping_add(v));
    if v != 0 {
        covered!("cpz_12 purchase paid"); // only a nonzero value changes the balance
    }
    fin_prm_add_i64(this, v.wrapping_neg()); // cpz12: the purchase leaves the balance
}

/// Adds the amount to the signing-on fees of the month (`.month_sign_on_fees()`) and of the year
/// (`.season_sign_on_fees()`) and takes it from the balance.
///
/// `amount.pay_sign_on_fee()`, called from an accepted contract offer (`complete_accepted_contract_offer`) and from the
/// player's change of club (`exe::transfer_manager_move_player_to_club`): adds the amount to the signing-on fees of the
/// year (`.season_sign_on_fees()`) and of the month (`.month_sign_on_fees()`) and subtracts it from the balance
/// (sign-extended).
/// Original: `Finance::pay_sign_on_fee` (0x5998e0, finance.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn pay_sign_on_fee(this: usize, value: i32) {
    let this = Finance(this);
    this.set_season_sign_on_fees(this.season_sign_on_fees().wrapping_add(value));
    this.set_month_sign_on_fees(this.month_sign_on_fees().wrapping_add(value));
    if value != 0 {
        covered!("cpz_12 signing-on fees paid"); // only a nonzero value changes the balance
    }
    fin_prm_add_i64(this, (value as i64).wrapping_neg()); // cpz12: the signing-on fees leave the balance
}

/// Adds v to the i64 balance at +0 of a finance record.
pub(crate) unsafe fn add_to_balance(fin: Finance, v: i64) {
    write_i64(fin.addr(), read_i64(fin.addr()).wrapping_add(v));
}

/// Adds the amount to the prize money of the month (`.month_prize_money()`) and of the year (`.season_prize_money()`)
/// and to the balance.
///
/// `amount.add_prize_money()`, called from the cups (Cup::process_fixture `exe::cup_process_fixture`,
/// EuropeanCup::process_fixture `process_fixture`, the stage draws), the end of the leagues (League::pay_prize_money
/// `pay_prize_money`) and the season honours: adds the amount to the prize money of the year (`.season_prize_money()`)
/// and of the month (`.month_prize_money()`) and to the balance.
/// Original: `Finance::add_prize_money` (0x5999a0, finance.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn add_prize_money(this: usize, value: i32) {
    let this = Finance(this);
    this.set_season_prize_money(this.season_prize_money().wrapping_add(value));
    this.set_month_prize_money(this.month_prize_money().wrapping_add(value));
    if value != 0 {
        covered!("cpz_13 prize received"); // only a nonzero value changes the balance
    }
    add_to_balance(this, value as i64); // cpz13: the prize enters the balance
}

/// Adds the amount to the TV income of the month (`.month_tv_revenue()`) and of the year (`.season_tv_revenue()`) and
/// to the balance.
///
/// `amount.add_tv_revenue()`, called only from the league TV rights (League::pay_tv_rights `pay_tv_rights`, when each
/// league's table is built for the new season): adds the amount to the TV income of the year (`.season_tv_revenue()`)
/// and of the month (`.month_tv_revenue()`) and to the balance.
/// Original: `Finance::add_tv_revenue` (0x5987c0, finance.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn add_tv_revenue(this: usize, value: i32) {
    let this = Finance(this);
    this.set_season_tv_revenue(this.season_tv_revenue().wrapping_add(value));
    this.set_month_tv_revenue(this.month_tv_revenue().wrapping_add(value));
    if value != 0 {
        covered!("cpz_13 TV money received"); // only a nonzero value changes the balance
    }
    add_to_balance(this, value as i64); // cpz13: the TV money enters the balance
}

/// adds the amount to the wages of the month (`.month_wages()`) and of the year (`.season_wages()`) and takes it from
/// the balance (the free release compensation)
/// Original: `Finance::pay_wages` (0x599920, finance.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn pay_wages(this: usize, value: i32) {
    let this = Finance(this);
    this.set_season_wages(this.season_wages().wrapping_add(value));
    this.set_month_wages(this.month_wages().wrapping_add(value));
    if value != 0 {
        covered!("cpz_13 wages paid"); // only a nonzero value changes the balance
    }
    add_to_balance(this, (value as i64).wrapping_neg()); // cpz13: the salary leaves the balance
}

/// Adds v to the i32 at address a (duplicate of fin_prm_add_i32).
pub(crate) unsafe fn add_to_i32(a: usize, v: i32) {
    write_i32(a, read_i32(a).wrapping_add(v));
}

/// Adds sign-extended v to the i64 balance at +0 of a finance record (i32 amount).
pub(crate) unsafe fn add_i32_to_balance(fin: usize, v: i32) {
    let s = read_i64(fin);
    write_i64(fin, s.wrapping_add(v as i64));
}

/// Returns the club's finance record (0x167 bytes) in FinanceTable this: [this] + club id × 0x167.
pub(crate) unsafe fn fin_prm_club_finance(this: usize, club: Club) -> usize {
    read_usize(this).wrapping_add((read_usize(club.addr()) as u32).wrapping_mul(0x167) as usize)
}

/// Adds the weekly merchandising income: attendance × reputation × factor (by the chairman's business level or by
/// reputation; Japan one step up), × (random(11) + 95)%, added to `finance::MONTH_MERCHANDISING`,
/// `finance::SEASON_MERCHANDISING` and the balance.
///
/// `FinanceTable::add_weekly_merchandising_income(club)`, called from the daily finance pass (0x59b9c0, on day 6 of the
/// week, league clubs). The base: with the chairman (`.chairman()`) and his non-player record (`.non_player()`), the
/// business level (`.business()`) × 25 + the reputation (`.reputation()`), × 0.65 truncated if byte `.own_stadium()` is
/// zero, picks the factor by 5500 and 4000; without them, the reputation picks it by 5250 and 3750 (one step higher in
/// the nation of Japan `KEY_NATION_JAPAN`). Attendance (`.attendance()`) × reputation × factor, truncated; ×
/// (random(11) + 95) × 0.01, truncated, added to `finance::MONTH_MERCHANDISING`, `finance::SEASON_MERCHANDISING` and
/// the balance.
/// Original: `FinanceTable::add_weekly_merchandising_income` (0x59b7e0, finance.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn add_weekly_merchandising_income(this: usize, club: usize) {
    let club = Club(club);
    let other = club.chairman();
    let est = NonPlayer(if !other.is_null() { other.non_player().addr() } else { 0 });
    let rep = club.reputation() as i32;
    let factor = if !est.is_null() {
        let s = (est.business() as i8 as i32).wrapping_mul(25);
        let mut v = rep.wrapping_add(s);
        if club.own_stadium() == 0 {
            v = ftol(v as f64 * read_f64(rdata::F64_0_65));
        }
        if v > 0x157c {
            0x96a6d0
        } else if v > 0xfa0 {
            0x96a6c8
        } else {
            0x96a6b8
        }
    } else {
        let nation = club.nation().addr();
        let japao = nation != 0 && read_i32(nation) == read_i32(KEY_NATION_JAPAN);
        if rep > 0x1482 {
            if japao { 0x96a6c0 } else { 0x96a6d0 }
        } else if rep > 0xea6 {
            if japao { 0x96a6d0 } else { 0x96a6c8 }
        } else if japao {
            0x96a6c8
        } else {
            0x96a6b8
        }
    };
    let base = ftol(club.attendance() as f64 * rep as f64 * read_f64(factor));
    covered!("cpv_5 merchandising");
    let r = friendly_random(0xb); // cpv5: the merchandising random draw
    let v = ftol((r + 0x5f).wrapping_mul(base) as f64 * read_f64(rdata::F64_0_01));
    let v = v.wrapping_add(crate::motor::shop::extra(club.addr(), v)); // (option `Stadium`)
    let fin = fin_prm_club_finance(this, club);
    add_to_i32(fin + finance::SEASON_MERCHANDISING, v);
    add_to_i32(fin + finance::MONTH_MERCHANDISING, v);
    add_i32_to_balance(fin, v);
}

/// Sells season tickets: stadium of at least 1500 places; demand by the manager-table value, attendance and reputation,
/// up to 87.5% of the places; new holders by the step fraction (`.season_ticket_step()`) and a random draw; ratio at
/// `finance::SEASON_TICKET_RATIO`; income (with apply) by price, nation type and key clubs; the shop with two random
/// draws by reputation.
///
/// `apply.sell_season_tickets()`, called from the daily finance pass (0x59b9c0, on day 6 of the week, when
/// finance_get_days_to_season_start `finance_get_days_to_season_start` says the season is still to start). The club by
/// id (`.club_id()`, 0x245-byte record); a stadium (`.stadium()`) with fewer than 1500 places (`stadium::CAPACITY`)
/// uses reputation × 2.5 (minimum 1500). The demand: the club's value in the managers' manager (`[[G_MANAGER_MANAGER]]`
/// + 73·id + 8) × 0.0001 (minimum 0.15) × attendance (`.attendance()`), × reputation × 0.00025 (minimum 0.5), capped at
/// 87.5% of the places (1250 without a stadium). Above those already sold (`.season_tickets_sold()`): the step
/// (`.season_ticket_step()`, up to 8) picks the fraction (0x9c8758) of the difference, × (random(11) + 95) / 100 = the
/// new ones; the sold/places ratio goes to `.season_ticket_ratio()` (f32, up to 0.875). The income (price by reputation
/// × new ones; /4 or /10 by the nation type `.state_of_development()`; × 1.25 in Serie A, Chelsea 1.5, Arsenal and
/// Tottenham 1.3, Everton 0.75, Liverpool 0.9, Germany 1.2) is added only with `apply` (`.month_season_tickets()`,
/// `.season_season_tickets()` and the balance); then (random(rep) + random(rep) + 1) × 0.001 + 1, × new ones, into
/// `.season_merchandising()`, `.month_merchandising()` and the balance.
/// Original: `Finance::sell_season_tickets` (0x599a20, finance.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn sell_season_tickets(this: usize, apply: i32) {
    let this = Finance(this);
    let id = this.club_id();
    let club = Club(read_usize(G_CLUB_TABLE).wrapping_add(id.wrapping_mul(club::SIZE)));
    if club.is_null() {
        // as the original: no error box; it goes on with a manager-table value of 0 and faults reading the null club's
        // attendance
        core::ptr::read_volatile((club.addr() + club::ATTENDANCE) as *const i32);
        return;
    }
    let rep = club.reputation() as i32;
    let est = club.stadium().addr();
    if est != 0 && read_i32(est + stadium::CAPACITY) < 0x5dc {
        write_i32(est + stadium::CAPACITY, ftol(rep as f64 * read_f64(rdata::F64_2_5)));
        let est = club.stadium().addr();
        if read_i32(est + stadium::CAPACITY) < 0x5dc {
            write_i32(est + stadium::CAPACITY, 0x5dc);
        }
    }
    let manager = read_usize(read_usize(G_MANAGER_MANAGER));
    let value = read_i16(manager.wrapping_add((read_usize(club.addr()) as u32).wrapping_mul(73) as usize) + 8);
    let mut f = value as f64 * read_f64(rdata::F64_0_0001);
    if !(f > read_f64(rdata::F64_0_15)) {
        f = read_f64(rdata::F64_0_15);
    }
    let t = ftol(club.attendance() as f64 * f);
    let mut g = rep as f64 * read_f64(rdata::F64_0_00025);
    if !(g > read_f64(rdata::F64_0_5)) {
        g = read_f64(rdata::F64_0_5);
    }
    let u = ftol(t as f64 * g);
    let est = club.stadium().addr();
    let ceiling = |e: usize| if e != 0 { read_i32(e + stadium::CAPACITY) as f64 * read_f64(rdata::F64_0_875) } else { read_f64(rdata::F64_1250) };
    let n = ftol(if (u as f64) < ceiling(est) { u as f64 } else { ceiling(est) });
    if n == 0 {
        return;
    }
    let ja = this.season_tickets_sold();
    if ja >= n {
        return;
    }
    let mut step_towards = (this.season_ticket_step() as i8).wrapping_add(1);
    if step_towards < 0 || step_towards > 8 {
        step_towards = 8;
    }
    this.set_season_ticket_step((step_towards) as u8);
    let b = ftol(n.wrapping_sub(ja) as f64 * read_f32(0x9c8758 + step_towards as usize * 4) as f64);
    covered!("cpv_5 tickets sold");
    let r = friendly_random(0xb);
    let new = (r + 0x5f).wrapping_mul(b) / 100;
    let total = ja.wrapping_add(new);
    this.set_season_tickets_sold(total); // cpv5: os ingressos vendidos
    let price = ftol((rep as f64 * read_f64(rdata::F64_0_002) + read_f64(rdata::F64_4)) * read_f64(rdata::F64_20));
    let mut income = price.wrapping_mul(new);
    let est = club.stadium().addr();
    let places = if est != 0 { read_i32(est + stadium::CAPACITY) } else { 0 };
    let den = if places != 0 { places as f64 * read_f64(rdata::F64_0_875) } else { read_f64(rdata::F64_1250) };
    let ratio = total as f64 / den;
    this.set_season_ticket_ratio(ratio as f32);
    if ratio > read_f64(rdata::F64_0_875) {
        write_u32(this.addr() + finance::SEASON_TICKET_RATIO, 0x3f600000);
    }
    let nation = club.nation();
    let kind = if !nation.is_null() { nation.state_of_development() as i8 } else { 3 };
    match kind {
        1 => {}
        2 => income /= 4,
        _ => income /= 10,
    }
    let league = club.division().addr();
    let cid = read_i32(club.addr());
    let factor = if league != 0 && read_i32(league) == read_i32(KEY_CLUB_COMP_ITALIAN_SERIE_A) {
        0x968928
    } else if cid == read_i32(G_KEY_CLUB_CHELSEA) {
        0x968940
    } else if cid == read_i32(G_KEY_CLUB_ARSENAL) {
        0x968de8
    } else if cid == read_i32(G_KEY_CLUB_EVERTON) {
        0x969040
    } else if cid == read_i32(G_KEY_CLUB_LIVERPOOL) {
        0x9689d8
    } else if cid == read_i32(G_KEY_CLUB_TOTTENHAM_HOTSPUR) {
        0x968de8
    } else if !nation.is_null() && read_i32(nation.addr()) == read_i32(KEY_NATION_GERMANY) {
        0x968978
    } else {
        0
    };
    if factor != 0 {
        income = ftol(income as f64 * read_f64(factor));
    }
    if apply != 0 { // cpv5: the ticket revenue
        this.set_month_season_tickets(this.month_season_tickets().wrapping_add(income));
        this.set_season_season_tickets(this.season_season_tickets().wrapping_add(income));
        add_i32_to_balance(this.addr(), income);
    }
    let r1 = friendly_random(rep);
    let r2 = friendly_random(rep); // cpv5: the second shop random draw
    let k = r1.wrapping_add(r2).wrapping_add(1);
    let v = ftol((k as f64 * read_f64(rdata::F64_0_001) + read_f64(rdata::F64_1)) * new as f64);
    this.set_season_merchandising(this.season_merchandising().wrapping_add(v));
    this.set_month_merchandising(this.month_merchandising().wrapping_add(v));
    add_i32_to_balance(this.addr(), v);
}

/// Charges a works cost to the club's finance record (+0x8c, +0x12c and minus the balance).
pub(crate) unsafe fn charge_works_cost(this: usize, club: Club, cost: i32) {
    let fin = fin_prm_club_finance(this, club);
    add_to_i32(fin + finance::SEASON_GROUND_COSTS, cost);
    add_to_i32(fin + finance::MONTH_GROUND_COSTS, cost);
    add_i32_to_balance(fin, cost.wrapping_neg());
}

/// Raises the training facilities level (`club::TRAINING`) by reputation (up to 20); each step charges the works to
/// `finance::MONTH_GROUND_COSTS`, `finance::SEASON_GROUND_COSTS` and the balance (`charge_works_cost`).
///
/// `FinanceTable::upgrade_training_facilities(club)`, called from the club's season end (`season_end_club_update`, with
/// the training request approved by the board). The level (`club::TRAINING`) goes up by 2 (1 from 19) and charges level
/// × 50000 + 75000. Then, below 20: with reputation (`.reputation()`) above 8250, it goes to 20 and charges (22 −
/// level) × 250000 (minimum 2 million); below 14 with reputation above 5250, it goes up by 4 (minimum 16) and charges
/// 3.5 million − level × 150000 (minimum 1 million); below 16 with reputation above 4250, or below 20 with reputation
/// above 7250: above 7250 it goes to 20, otherwise up by 2 (minimum 12), and charges the new level × 50000 + 75000.
/// Ceiling 20.
/// Original: `FinanceTable::upgrade_training_facilities` (0x59b630, finance.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn upgrade_training_facilities(this: usize, club: usize) {
    let club = Club(club);
    let level = (club.addr() + club::TRAINING) as *mut i8;
    let cost = (*level as i32).wrapping_mul(50000).wrapping_add(75000);
    *level = if *level < 0x13 { (*level).wrapping_add(2) } else { (*level).wrapping_add(1) };
    charge_works_cost(this, club, cost);
    let n = *level;
    let rep = club.reputation();
    let second = if n < 0x14 && rep > 0x203a {
        *level = 0x14;
        Some((0x16 - n as i32).wrapping_mul(250000).max(2000000))
    } else if n < 0xe && rep > 0x1482 {
        let c = 3500000i32.wrapping_sub((n as i32).wrapping_mul(150000)).max(1000000);
        *level = n.wrapping_add(4);
        if *level < 0x10 {
            *level = 0x10;
        }
        Some(c)
    } else if (n < 0x10 && rep > 0x109a) || (n < 0x14 && rep > 0x1c52) {
        if rep > 0x1c52 {
            *level = 0x14;
        } else {
            *level = n.wrapping_add(2);
            if *level < 0xc {
                *level = 0xc;
            }
        }
        Some((*level as i32).wrapping_mul(50000).wrapping_add(75000))
    } else {
        None
    };
    if let Some(c) = second {
        charge_works_cost(this, club, c);
    }
    if *level > 0x14 {
        *level = 0x14;
    }
}

/// Returns the i64 balance at +0 of a finance record.
pub(crate) unsafe fn balance(fin: Finance) -> i64 {
    read_i64(fin.addr())
}

/// Adds sign-extended v to the i64 balance at +0 of a finance record (duplicate of add_i32_to_balance).
pub(crate) unsafe fn credit_balance(fin: Finance, v: i32) {
    write_i64(fin.addr(), balance(fin).wrapping_add(v as i64));
}

/// Returns the finance record's wealth band (FN_FINANCE_GET_WEALTH_BAND), signed.
pub(crate) unsafe fn wealth_band(fin: Finance) -> i8 {
    exe::finance_get_wealth_band(fin) as i8
}

/// Calls a weekly finance event routine (thiscall(table, club, finance)); returns 1 if it happened.
pub(crate) unsafe fn run_weekly_event(routine: usize, this: usize, club: Club, fin: usize) -> u32 {
    let f: unsafe extern "thiscall" fn(usize, usize, usize) -> u32 = core::mem::transmute(routine);
    f(this, club.addr(), fin)
}

/// The comparer's dry run: the copy runs without the news item (`exe::finance_post_finance_boost_news`) and without the funding (0x598800), which
/// allocate and cannot run twice.
pub(crate) static RARE_FINANCE_EVENT_DRY_RUN: AtomicBool = AtomicBool::new(false);

/// Posts the finance event news (FN_FINANCE_POST_FINANCE_BOOST_NEWS); nothing in rehearsal.
pub(crate) unsafe fn post_finance_boost_news(this: usize, club: Club, value: i32, budget: u32, kind: u32) {
    if RARE_FINANCE_EVENT_DRY_RUN.load(Relaxed) {
        return;
    }
    exe::finance_post_finance_boost_news(this, club, value, budget, kind);
}

/// Transfer budget for the news (Finance::get_transfer_budget 0x598800 with 0, 0, 0, 1, 0); 0 in rehearsal.
pub(crate) unsafe fn transfer_budget(fin: Finance) -> u32 {
    if RARE_FINANCE_EVENT_DRY_RUN.load(Relaxed) {
        return 0;
    }
    exe::finance_get_transfer_budget(fin, 0, 0, 0, 1, 0) as u32 
}

/// Posts the end-of-crisis news (`exe::finance_post_receivers_appeased_news`, receivers appeased) for the club id.
pub(crate) unsafe fn post_receivers_appeased(this: usize, club: Club) {
    exe::finance_post_receivers_appeased_news(this, read_usize(club.addr()) as u32);
}

/// Resets the finance state (+0x165) to 0 from 1 or 2; from 1 (crisis) posts the end-of-crisis news first.
pub(crate) unsafe fn leave_crisis(this: usize, club: Club, fin: Finance) {
    let s = fin.crisis_state();
    if s == 1 {
        post_receivers_appeased(this, club);
    }
    if s == 1 || s == 2 {
        fin.set_crisis_state(0);
    }
}

/// A maxed training ground (club::TRAINING = 20) drops one level on random(10) = 0 if reputation is below 7250.
pub(crate) unsafe fn decay_training_ground(club: Club) {
    let level = (club.addr() + club::TRAINING) as *mut i8;
    if *level == 0x14 && club.reputation() < 0x1c52 && friendly_random(10) == 0 {
        *level = (*level).wrapping_sub(1);
    }
}

/// Processes the club's finance events by the finance band: ends or opens the crisis (`finance::CRISIS_STATE`), moves
/// the squeeze counter (`finance::SQUEEZE_COUNTER`), tries the boost, the debt, the injection and the board takeover,
/// wears the training ground; with squeeze above 50, removes the heating or closes 10% of the places.
///
/// `FinanceTable::process_club_finance_events(club, week)`, called from the daily finance pass (0x59b9c0: at the turn
/// of the week with week = 1 for every league club with reputation 5000 or an active nation; on other days only for the
/// club in crisis, with week = random zero). The club's finances (from partner A, `exe::club_get_linked_b_team`) and
/// the band (`wealth_band`): 2 and 1 (rich) and 0 end the crisis (`finance::CRISIS_STATE`, `leave_crisis`) and lower
/// the squeeze counter (`finance::SQUEEZE_COUNTER`) to 5/0/10; 1 and 0 try the boost (`try_finance_boost_event`), the
/// debt (`try_board_debt_payment`) and the injection (`try_cash_injection`); −1 sets state 2, raises the squeeze by
/// byte `.own_stadium()`, wears the training facilities (`decay_training_ground`) and tries the debt, the injection and
/// the board takeover (`try_board_takeover`); −2 enters the crisis (news `exe::finance_post_financial_crisis_news`,
/// clears flag `.plc()`, and at the human club `exe::human_manager_is_human_club` lowers the value of the squad
/// contracts through `exe::contract_manager_calc_player_value`, setting bit 4 of `.transfer_status()`) or, already in
/// crisis, tries the takeover, the injection and the boost, wears the facilities and raises the squeeze by 3. Then,
/// with an active league (`[G_COMP_OBJECT_TABLE]`) and squeeze above 50: removes the heating
/// (`stadium::UNDER_SOIL_HEATING`, `FN_FINANCE_POST_STADIUM_WORKS_NEWS`) of a club with reputation below 4250, or
/// closes 10% of the places (`stadium::CAPACITY` to `stadium::EXPANSION_CAPACITY`,
/// `exe::finance_post_stand_closed_news`, squeeze 20); the training facilities drop by random draw.
/// Original: `FinanceTable::process_club_finance_events` (0x59ed70, finance.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn process_club_finance_events(this: usize, club: usize, week: u32) {
    let club = Club(club);
    if club.is_null() {
        // the box, then the original goes on with null finances: the wealth band (0x5986b0) faults reading their club id
        show_error_at(0x9c8784, 0x20b5); // fin_prm.cpp
        core::ptr::read_volatile((club.addr() + 8) as *const i32);
        return;
    }
    let mut eh_a: u32 = 0;
    let p = exe::club_get_linked_b_team(club, &mut eh_a, 1);
    let c = if p != 0 && eh_a == 0 { p } else { club.addr() };
    let fin = read_usize(this).wrapping_add((read_usize(c) as u32).wrapping_mul(0x167) as usize);
    let aperto = (fin + finance::SQUEEZE_COUNTER) as *mut i8;
    match wealth_band(Finance(fin)) {
        -1 => {
            let s = read_u8(fin + finance::CRISIS_STATE);
            if s != 2 {
                if s == 1 {
                    post_receivers_appeased(this, club);
                }
                write_u8(fin + finance::CRISIS_STATE, 2);
            }
            if week == 0 {
                return;
            }
            if club.own_stadium() != 0 {
                *aperto = (*aperto).wrapping_add(1);
            }
            decay_training_ground(club);
            if run_weekly_event(0x59dd40, this, club, fin) == 0 && run_weekly_event(0x59e5a0, this, club, fin) == 0 {
                run_weekly_event(0x59e940, this, club, fin);
            }
        }
        -2 => {
            if read_u8(fin + finance::CRISIS_STATE) != 1 {
                exe::finance_post_financial_crisis_news(this, club);
                if club.plc() != 0 {
                    club.set_plc(0);
                }
                write_u8(fin + finance::CRISIS_STATE, 1);
                if exe::human_manager_is_human_club(club, 1, (1) as u32, (0) as u32, 0) == 0 {
                    return;
                }
                let mut squad = [0usize; 64];
                exe::database_collect_club_squad(club, squad.as_mut_ptr(), 0);
                for &j in squad.iter().take(50) {
                    if j == 0 || read_usize(j + staff::PLAYER) == 0 {
                        continue;
                    }
                    let g = read_usize(G_CONTRACT_MANAGER);
                    let k = exe::contract_manager_get_contract(g, j);
                    write_usize(G_CONTRACT_LOOKUP_RESULT, k);
                    let owner = if k != 0 { read_usize(G_CLUB_TABLE).wrapping_add(read_usize(k + 4).wrapping_mul(club::SIZE)) } else { 0 };
                    let ct = Contract(exe::contract_manager_get_contract_for_club(read_usize(G_CONTRACT_MANAGER), j, owner));
                    if owner == club.addr() && !ct.is_null() {
                        let v = exe::contract_manager_calc_player_value(read_usize(G_CONTRACT_MANAGER), j, owner, 0, -1, 1);
                        if v < read_i32(j + staff::VALUE) {
                            ct.set_transfer_status(ct.transfer_status() | 4);
                            write_i32(j + staff::VALUE, v);
                        }
                    }
                }
                return;
            }
            if week == 0 {
                return;
            }
            if run_weekly_event(0x59e940, this, club, fin) == 0 && run_weekly_event(0x59e5a0, this, club, fin) == 0 {
                run_weekly_event(0x59e050, this, club, fin);
            }
            decay_training_ground(club);
            if club.own_stadium() != 0 {
                *aperto = (*aperto).wrapping_add(3);
            }
        }
        1 => {
            leave_crisis(this, club, Finance(fin));
            if week == 0 {
                return;
            }
            if *aperto > 0 {
                *aperto -= 1;
            }
            if run_weekly_event(0x59e050, this, club, fin) == 0 && run_weekly_event(0x59dd40, this, club, fin) == 0 {
                run_weekly_event(0x59e5a0, this, club, fin);
            }
        }
        2 => {
            leave_crisis(this, club, Finance(fin));
            if week == 0 {
                return;
            }
            if *aperto > 5 {
                *aperto -= 1;
            }
        }
        _ => {
            leave_crisis(this, club, Finance(fin));
            if week == 0 {
                return;
            }
            if *aperto > 10 {
                *aperto -= 1;
            }
            covered!("cpv_6 boost in band 0");
            let ok = run_weekly_event(0x59e050, this, club, fin) != 0; // cpv6: the boost in band 0
            if !ok && run_weekly_event(0x59dd40, this, club, fin) == 0 {
                run_weekly_event(0x59e5a0, this, club, fin);
            }
        }
    }
    // a crise prolongada
    let league = club.division().addr();
    if league == 0 || read_i32(read_usize(G_COMP_OBJECT_TABLE) + read_usize(league).wrapping_mul(4)) == 0 || *aperto <= 0x32 {
        return;
    }
    let est = club.stadium().addr();
    if est == 0 {
        return;
    }
    let level = (club.addr() + club::TRAINING) as *mut i8;
    if read_u8(est + stadium::UNDER_SOIL_HEATING) != 0 && club.reputation() < 0x109a {
        exe::finance_post_stadium_works_news(this, club, (0) as u32 as i32, (7) as u32 as i32);
        club.stadium().set_under_soil_heating(0);
        let n = *level;
        if n == 0x14 {
            let r = friendly_random(4) as u8;
            *level = (*level).wrapping_add(0xffu8.wrapping_sub(r) as i8);
            return;
        }
        if n <= 1 || friendly_random(n as i32) == 0 {
            return;
        }
        *level = (*level).wrapping_sub(1);
        return;
    }
    let places = read_i32(est + stadium::CAPACITY);
    if places <= 0xabe || friendly_random(club.reputation() as i32) >= places {
        return;
    }
    let t = ftol(places as f64 * read_f64(rdata::F64_0_1)) as i16 as i32;
    let dez = (t / 10).wrapping_mul(10);
    let close = dez as i16 as i32;
    let rest = read_i32(est + stadium::SEATING_CAPACITY);
    let tirou = if rest > close {
        write_i32(est + stadium::SEATING_CAPACITY, rest - close);
        1
    } else {
        0
    };
    exe::finance_post_stand_closed_news(this, club, dez, tirou);
    let est = club.stadium().addr();
    add_to_i32(est + stadium::CAPACITY, close.wrapping_neg());
    let est = club.stadium().addr();
    add_to_i32(est + stadium::EXPANSION_CAPACITY, close);
    *aperto = 0x14;
    let n = *level;
    if n > 0xf {
        let r = friendly_random(5) as u8;
        *level = (*level).wrapping_add(0xffu8.wrapping_sub(r) as i8);
        return;
    }
    if n <= 7 && (n <= 1 || friendly_random(n as i32) == 0) {
        return;
    }
    *level = (*level).wrapping_sub(1);
}

// simplification: calls originals that roll, allocate news items and touch contracts: original only; the copy takes the branch.

/// Tries a board payment of a poor club's debt (band −2/−1, or 0 with a low balance): after three random draws, the
/// board pays 450, 300 or 150 × reputation and sends the news.
///
/// `FinanceTable::try_board_debt_payment(club, fin)`, called from the events pass (`process_club_finance_events`). Band
/// (`wealth_band`) −2, −1 (divisor 2, or 0.4 with reputation of 3500), or 0 with reputation up to 3500 and a balance
/// below 25 × reputation (0.4); the others: 0. random(7000) + 3500 above the reputation; random(6 / divisor) zero;
/// random(the resources `.resources()` of the non-player record `.non_player()` of the chairman `.chairman()`, or 10)
/// not zero. The board pays 450 × reputation (below 1250 with a balance below −450 × reputation), 300 × (balance below
/// −300 × reputation) or 150 ×: into `.season_other_income()`, `.month_other_income()` and the balance; the news
/// (`post_finance_boost_news`, `exe::finance_post_finance_boost_news`, type 4); returns 1.
/// Original: `FinanceTable::try_board_debt_payment` (0x59dd40, finance.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn try_board_debt_payment(this: usize, club: usize, fin: usize) -> u32 {
    let fin = Finance(fin);
    let club = Club(club);
    let rep = club.reputation() as i32;
    let div = match wealth_band(fin) {
        -2 => 2.0f64,
        -1 => {
            if rep >= 0xdac {
                0.4
            } else {
                2.0
            }
        }
        0 => {
            if rep > 0xdac || balance(fin) >= rep.wrapping_mul(25) as i64 {
                return 0;
            }
            0.4
        }
        _ => return 0,
    };
    covered!("cpv_6 debt draw");
    let r = friendly_random(7000); // cpv6: the debt random draw
    if rep >= r.wrapping_add(0xdac) {
        return 0;
    }
    let n = ftol(read_f64(rdata::F64_6) / div);
    let other = club.chairman();
    if !other.is_null() && !other.non_player().is_null() {
        if friendly_random(n) != 0 {
            return 0;
        }
        let est = club.chairman().non_player();
        if friendly_random((est.resources() as u8) as i8 as i32) == 0 {
            return 0;
        }
    } else {
        if friendly_random(n) != 0 {
            return 0;
        }
        if friendly_random(10) == 0 {
            return 0;
        }
    }
    let rep = club.reputation() as i32;
    let goal_difference = balance(fin);
    let value = if rep < 0x4e2 && goal_difference < rep.wrapping_mul(-450) as i64 {
        rep.wrapping_mul(450)
    } else if goal_difference >= rep.wrapping_mul(-300) as i64 {
        rep.wrapping_mul(150)
    } else {
        rep.wrapping_mul(300)
    };
    fin.set_season_other_income(fin.season_other_income().wrapping_add(value));
    fin.set_month_other_income(fin.month_other_income().wrapping_add(value));
    credit_balance(fin, value);
    post_finance_boost_news(this, club, value, 0, 4);
    1
}

/// Comparer of the weekly finance events: the copy in rehearsal mode (no news item and no budget) and the original
/// routine from the same state (finance record and random draws).
///
/// With no event: everything equal, including the random draws. With an event: the return value and the fields the
/// event writes (balance, +0xb4, +0x154, +0x165), because the original's news item and budget may draw and write.
pub(crate) unsafe fn compare_finance_event(name: &str, fin: usize, original: impl FnOnce() -> u32, copy: impl FnOnce() -> u32) -> u32 {
    let mut regions = vec![(fin, 0x167)];
    regions.extend(crate::rng::STATE_REGIONS);
    let before = crate::comparison::MemorySnapshot::read(&regions);
    RARE_FINANCE_EVENT_DRY_RUN.store(true, Relaxed);
    let n = crate::rng::pause_trace(|| crate::rng::without_counting(copy));
    RARE_FINANCE_EVENT_DRY_RUN.store(false, Relaxed);
    let mr = crate::comparison::MemorySnapshot::read(&regions);
    before.write_back();
    let r = original();
    let mo = crate::comparison::MemorySnapshot::read(&regions);
    let same = if r == 0 && n == 0 {
        mo == mr
    } else {
        let (a, b) = (&mo.0[0].1, &mr.0[0].1);
        r == n && a[..8] == b[..8] && a[0xb4..0xb8] == b[0xb4..0xb8] && a[0x154..0x158] == b[0x154..0x158] && a[0x165] == b[0x165]
    };
    SCOREBOARD.record(same, || format!("{}(fin {:#x}) original={} {:x?} rust={} {:x?}", name, fin, r, mo, n, mr));
    r
}

/// Tries a cash injection for a club of reputation 4750 outside Wales and the Irelands: random draws by the band and
/// the chairman (`.chairman()`); the amount by reputation, up to 10% of the debt and 4 million; news and end of the
/// crisis.
///
/// `FinanceTable::try_cash_injection(club, fin)`, called from the events pass (`process_club_finance_events`).
/// Reputation (`.reputation()`) of 4750, without flag `.plc()`, outside Wales and the Irelands. Divisor by the band
/// (`wealth_band`; −2: 0.25; −1: 0.1; others: 0.001). With the chairman's (`.chairman()`) non-player record
/// (`.non_player()`): random(30 / divisor) below the business level (`.business()`) and the resources `.resources()`
/// above random(5) + 10: (20 × resources + 150) × reputation + 750000; without it: random(4 / divisor) zero: (5 ×
/// reputation + 15000) × 50. Debt above 10 × the amount: 10% of the debt. Ceiling: reputation² + 1.5 million below
/// 2000; otherwise 4 million (+1 if the amount exceeds reputation² / 4). Into `.season_other_income()`,
/// `.month_other_income()` and the balance; the news (`post_finance_boost_news`,
/// `exe::finance_post_finance_boost_news`, type 3, with the budget `transfer_budget`); ends the crisis
/// (`.set_crisis_state(0)`); returns 1.
/// Original: `FinanceTable::try_cash_injection` (0x59e5a0, finance.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn try_cash_injection(this: usize, club: usize, fin: usize) -> u32 {
    let fin = Finance(fin);
    let club = Club(club);
    if club.reputation() < 0x128e { // cpv6: the injection filter
        return 0;
    }
    if club.plc() != 0 {
        return 0;
    }
    if !club.is_null() {
        let nation = club.nation().addr();
        if nation != 0 {
            let n = read_i32(nation);
            if n == read_i32(KEY_NATION_WALES) || n == read_i32(KEY_NATION_REPUBLIC_OF_IRELAND) || n == read_i32(KEY_NATION_NORTHERN_IRELAND) {
                return 0;
            }
        }
    }
    covered!("cpv_6 injection evaluated");
    let div = match wealth_band(fin) {
        -2 => read_f64(rdata::F64_0_25),
        -1 => read_f64(rdata::F64_0_1),
        _ => read_f64(rdata::F64_0_001),
    };
    let rep = club.reputation() as i32;
    let other = club.chairman();
    let mut value;
    if !other.is_null() && !other.non_player().is_null() && club.plc() == 0 {
        let r = friendly_random(ftol(read_f64(rdata::F64_30) / div));
        let est = club.chairman().non_player();
        if (est.business() as i8 as i32) <= r {
            return 0;
        }
        let e = (club.chairman().non_player().resources() as u8) as i8 as i32;
        if e <= friendly_random(5).wrapping_add(10) {
            return 0;
        }
        value = e.wrapping_mul(20).wrapping_add(0x96).wrapping_mul(rep).wrapping_add(0xb71b0);
    } else {
        if friendly_random(ftol(read_f64(rdata::F64_4) / div)) != 0 {
            return 0;
        }
        if club.plc() != 0 {
            return 0;
        }
        value = rep.wrapping_mul(5).wrapping_add(0x3a98).wrapping_mul(50);
    }
    let goal_difference = balance(fin);
    if (value.wrapping_mul(10) as i64) < goal_difference.wrapping_neg() {
        value = ftol(-(goal_difference as f64 * read_f64(rdata::F64_0_1)));
    }
    if club.reputation() < 0x7d0 {
        let ceiling = rep.wrapping_mul(rep).wrapping_add(0x16e360);
        if value > ceiling {
            value = ceiling;
        }
    } else {
        let greater = (value as f64 > rep.wrapping_mul(rep) as f64 * read_f64(rdata::F64_0_25)) as i32;
        if value > 0x3d0900 + greater {
            value = 0x3d0900 + greater;
        }
    }
    fin.set_season_other_income(fin.season_other_income().wrapping_add(value));
    fin.set_month_other_income(fin.month_other_income().wrapping_add(value));
    credit_balance(fin, value);
    let budget = transfer_budget(fin);
    post_finance_boost_news(this, club, value, budget, 3);
    fin.set_crisis_state(0);
    1
}

/// Returns the highest weekly wage the club offers a staff member for a job: default by job, nation level
/// (`.league_standard()`) / type, key nation adjustments, league weight × 0.2, finance band, club ceiling
/// (`.wage_ceiling()`) and job range.
///
/// `job.get_max_staff_wage()`, used by renewal (`contract_manager_offer_contract`), interest in the job
/// (`exe::staff_interest_in_job_at_club`) and the contract screens. Club by id (`.club_id()`); type 3
/// (`.professional_status()` = `professional_status::AMATEUR`): 0. The default by job (5 to 7: 35000; 8: 20000; 9:
/// 1500; 10: 1000; others: 750); national team (`exe::database_is_national_team`): the default. Without a nation
/// (`.nation()`): default × 0.25. With a nation: the level (`.league_standard()`) / (20 × type
/// `.state_of_development()` between 1 and 3) × default; in type 1, England, Italy and Spain × 1.05 with reputation
/// above 7250, Japan nothing, USA above 1750 with 0.75 of the excess, and the other groups with the excess above
/// 2500/1250/750 by the factor (0.75/0.75/0.3, or reputation/50 / level × 0.1 × it, up to 1); with a league
/// (`.division()`), × the league weight (`.reputation()`) × 0.2. By the finance band (`exe::finance_get_wealth_band`):
/// −2 × 0.75, −1 × 0.95, 1 × 1.5, 2 × 2. Limited to the club's ceiling (`.wage_ceiling()`) and to the job's range.
/// Original: `Finance::get_max_staff_wage` (0x597db0, finance.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn get_max_staff_wage(this: usize, job: i8) -> i32 {
    let this = Finance(this);
    let id = this.club_id();
    let club = Club(read_usize(G_CLUB_TABLE).wrapping_add(id.wrapping_mul(club::SIZE)));
    if club.professional_status() == professional_status::AMATEUR {
        return 0;
    }
    let r50 = club.reputation() as i32 / 50;
    let idx = (job as i32).wrapping_sub(5);
    let default: i32 = match idx {
        0..=2 => 35000,
        3 => 20000,
        4 => 1500,
        5 => 1000,
        _ => 750,
    };
    if exe::database_is_national_team(club) != 0 {
        return default;
    }
    let nation = club.nation();
    let mut w;
    if nation.is_null() {
        w = ftol(default as f64 * read_f64(rdata::F64_0_25));
    } else {
        let kind = (nation.state_of_development() as i8).clamp(1, 3);
        let k = nation.league_standard() as i8 as i32;
        w = ftol(k as f64 / (kind as i32 * 20) as f64 * default as f64);
        if kind == 1 {
            let n = read_i32(nation.addr());
            let e = |a: usize| n == read_i32(a);
            if e(KEY_NATION_ENGLAND) || e(KEY_NATION_ITALY) || e(KEY_NATION_SPAIN) {
                if club.reputation() > 0x1c52 {
                    covered!("cpv_7 big club");
                    w = ftol(w as f64 * read_f64(rdata::F64_1_05)); // cpv7: the big club of England, Italy and Spain;
                }
            } else if e(KEY_NATION_JAPAN) {
            } else if e(KEY_NATION_UNITED_STATES) {
                if w > 0x6d6 {
                    w = ftol(w.wrapping_sub(0x6d6) as f64 * read_f64(rdata::F64_0_75) + read_f64(rdata::F64_1750));
                }
            } else {
                let (base, limiar, soma) = if e(KEY_NATION_GERMANY) || e(KEY_NATION_FRANCE) || e(KEY_NATION_SCOTLAND) || e(KEY_NATION_HOLLAND) {
                    (0x969040, 0x9c4, 0x9690b0)
                } else if e(KEY_NATION_SWEDEN) || e(KEY_NATION_DENMARK) || e(KEY_NATION_BELGIUM) || e(KEY_NATION_PORTUGAL) {
                    (0x969040, 0x4e2, 0x96a5e8)
                } else {
                    (0x968e80, 0x2ee, 0x96a5f0)
                };
                let mut f = read_f64(base);
                if r50 > k.wrapping_mul(10) {
                    let d = if k >= 1 { k } else { 1 };
                    f = r50 as f64 / d as f64 * read_f64(rdata::F64_0_1) * read_f64(base);
                }
                if w > limiar {
                    if f > read_f64(rdata::F64_1) {
                        f = read_f64(rdata::F64_1);
                    }
                    w = ftol(w.wrapping_sub(limiar) as f64 * f + read_f64(soma));
                }
            }
        }
        let league = club.division();
        if !league.is_null() {
            covered!("cpv_7 league weight");
            w = ftol(league.reputation() as f64 * w as f64 * read_f64(rdata::F64_0_2)); // cpv7: the league weight;
        }
    }
    match exe::finance_get_wealth_band(this) as i8 {
        -2 => w = ftol(w as f64 * read_f64(rdata::F64_0_75)),
        -1 => w = ftol(w as f64 * read_f64(rdata::F64_0_95)),
        1 => w = ftol(w as f64 * read_f64(rdata::F64_1_5)),
        2 => w = w.wrapping_add(w),
        _ => {}
    }
    let ceiling = this.wage_ceiling();
    if ceiling < w {
        w = ceiling;
    }
    let (min, max) = match idx {
        0 => (0x6d6, 0x88b8),
        1 | 2 => (0x1f4, 0x4e20),
        3 => (0xfa, 0x1d4c),
        4 => (0x7d, 0x7d0),
        5 => (0x7d, 0x5dc),
        _ => (0x7d, 0x3e8),
    };
    if w > max {
        max
    } else if w < min {
        min
    } else {
        w.min(0x3d090)
    }
}

/// Adds the amount to the bonus expenses (+0x138 and +0x98) and takes it from the balance.
///
/// `amount.pay_bonuses()`, called from the contracts' end of match (CONTRACT_MANAGER::update_after_match
/// `update_after_match`, three calls): adds the amount to the bonus expenses (+0x138 and +0x98) and subtracts it from the balance
/// (i64 at +0, sign-extended).
/// Original: `Finance::pay_bonuses` (0x599960, finance.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn pay_bonuses(this: usize, value: i32) {
    for o in [0x138usize, 0x98] {
        write_i32(this + o, read_i32(this + o).wrapping_add(value));
    }
    covered!("cpv_7 bonuses paid");
    let s = read_i64(this);
    write_i64(this, s.wrapping_sub(value as i64)); // cpv7: the bonus leaves the balance
}

/// wage ceiling (`.wage_ceiling()`) × (percentage + 100)%, truncated
/// Original: `Finance::adjust_max_wage` (0x598340, finance.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn adjust_max_wage(this: usize, percentage: i8) {
    let this = Finance(this);
    let v = ftol((percentage as i32 + 100) as f64 * read_f64(rdata::F64_0_01) * this.wage_ceiling() as f64);
    this.set_wage_ceiling(v);
}

/// Returns the club's wealth band: national team, 0; by the 64-bit balance against the club reputation R: above 2500·R
/// + 5,000,000, 2; above 1000·R + 3,500,000, 1; below −2,500,000 − 1500·R, −2; below −250·R (R < 5000) or (3750 −
/// R)·1000, −1; otherwise 0.
///
/// `Finance::get_wealth_band()`, the band of the club's (`.club_id()`, array 0xae23b4, `club_at`) balance (64 bits at
/// +0/+4) by the reputation R (`.reputation()`), used by transfers, the board, the managers, the finances and the
/// postponement. National team (`exe::database_is_national_team`): 0. Above 2500·R + 5,000,000: 2; above 1000·R +
/// 3,500,000: 1; below −2,500,000 − 1500·R: −2; below −250·R (R < 5000) or (3750 − R)·1000 (R ≥ 5000): −1; otherwise 0.
/// Original: `Finance::get_wealth_band` (0x5986b0, finance.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn get_wealth_band(this: usize) -> u8 {
    let this = Finance(this);
    let id = this.club_id() as u32;
    let club = club_at(id as isize);
    if exe::database_is_national_team(club) != 0 {
        return 0;
    }
    let rep = club.reputation();
    let r = rep as i32;
    let goal_difference = read_i64(this.addr());
    if goal_difference > r.wrapping_mul(2500).wrapping_add(5_000_000) as i64 {
        covered!("cpu_7 rich");
        return 2; // cpu7: a faixa rica
    }
    if goal_difference > r.wrapping_mul(1000).wrapping_add(3_500_000) as i64 {
        covered!("cpu_7 comfortable");
        return 1; // cpu7: the comfortable range
    }
    if goal_difference < (-2_500_000i32).wrapping_sub(r.wrapping_mul(1500)) as i64 {
        return 0xfe;
    }
    let devendo = if rep < 0x1388 { r.wrapping_mul(-250) } else { (0xea6 - r).wrapping_mul(1000) };
    if goal_difference < devendo as i64 {
        covered!("cpu_7 in debt");
        return 0xff; // cpu7: a faixa devendo
    }
    0
}

/// The Finnish turnover, led by the Veikkausliiga: the promotion and relegation chain (with 0), the two unnamed Finnish
/// steps 0x595f00 and 0x596050 [inference: the First Division groups refreshed and regrouped], the Veikkausliiga rebuilt
/// for the next year (rules, the 12-club table, fixtures, order), then the Ykkönen turnover, the predicted positions,
/// the board expectations and the referee renewal.
///
/// `FinPrm::start_new_season()`: `top_division_turnover` with, before, virtual
/// `league_vtable::PROCESS_PROMOTION_RELEGATION_CHAIN`(0) and the direct calls 0x595f00 and 0x596050 (thiscall, ret 0);
/// the table `FinPrm::create_table` (0x595b70) and the boxes of fin_prm.cpp (0x9c8254) at 0x1c7, 0x1ce, 0x1d4, 0x1db;
/// after, the Ykkönen's start_new_season (`KEY_CLUB_COMP_FINNISH_FIRST_DIVISION`, called without a null check).
/// Original: `FinPrm::start_new_season` (0x595d40, fin_prm.cpp, thiscall, ret 0).
pub(crate) unsafe extern "thiscall" fn fin_prm_start_new_season(this: usize) -> u32 {
    let this = League(this);
    top_division_turnover(this, || {
        covered!("mwe_14 finnish turnover");
        promotion_relegation_chain(this, 0); // mwe14: the Finnish chain
        call_on_league(0x595f00, this);
        call_on_league(0x596050, this);
    }, 0x595b70, 0x9c8254, [0x1c7, 0x1ce, 0x1d4, 0x1db], || {
        bra_nat_first_call_virtual_no_args(comp_by_global(KEY_CLUB_COMP_FINNISH_FIRST_DIVISION), comp_vtable::START_NEW_SEASON); // mwe14: the Ykkonen turnover
    })
}

/// Comparer for `fin_prm_start_new_season`: only the original runs (it frees, allocates and moves clubs); the year must
/// go up by one (`compare_state_league_new_season`).
pub(crate) unsafe extern "thiscall" fn compare_fin_prm_start_new_season(this: usize) -> u32 {
    let o = original_fn::<unsafe extern "thiscall" fn(usize) -> u32>(IDX_FIN_PRM_START_NEW_SEASON);
    compare_state_league_new_season("fin_prm_start_new_season", League(this), || o(this))
}

/// Sets up the rules of the Finnish Premier Division (Veikkausliiga, 12 clubs): three legs (33 rounds), 3 points for a
/// win; nobody goes up, the 11th plays the relegation play-off and the 12th goes down to the Ykkönen; 7 substitutes and
/// 3 substitutions.
///
/// `FinPrm::set_up_rules()`: the writes of `finnish_premier_rules` and the main-stage round table (virtual
/// `comp_vtable::CREATE_SCHEDULE`: push 0; push &+0x3a; push &+0xa9; push −1; mov ecx -> thiscall, ret 0x10) into
/// `league::ROUND_DATES`. Returns 1.
/// Original: `FinPrm::set_up_rules` (0x595c90, fin_prm.cpp, thiscall, ret 0).
pub(crate) unsafe extern "thiscall" fn fin_prm_set_up_rules(this: usize) -> u32 {
    covered!("mwe_5 veikkausliiga rules");
    eng_prm_apply_league_rules(League(this), &finnish_premier_rules())
}

/// Comparer for `fin_prm_set_up_rules`: the dry run of `eng_prm_compare_league_rules`.
pub(crate) unsafe extern "thiscall" fn compare_fin_prm_set_up_rules(this: usize) -> u32 {
    let o = original_fn::<unsafe extern "thiscall" fn(usize) -> u32>(IDX_FIN_PRM_SET_UP_RULES);
    eng_prm_compare_league_rules("fin_prm_set_up_rules", League(this), finnish_premier_rules(), || o(this), || fin_prm_set_up_rules(this))
}

/// Creates the Finnish Premier Division table: 12 clubs, those of the division in database order; the prize fund by a
/// share of 35,000 per place; no TV money.
///
/// `FinPrm::create_table()`: the same body (`eng_prm_fill_league_table`) with 12 rows,
/// `KEY_CLUB_COMP_FINNISH_PREMIER_DIVISION`, the box of fin_prm.cpp (0x9c8254) line 0x157 and the share 35,000.
/// Original: `FinPrm::create_table` (0x595b70, fin_prm.cpp, thiscall, ret 0).
pub(crate) unsafe extern "thiscall" fn fin_prm_create_table(this: usize) -> u32 {
    covered!("mwe_6 veikkausliiga table");
    eng_prm_fill_league_table(League(this), 0xc, 0x9c8254, 0x157, KEY_CLUB_COMP_FINNISH_PREMIER_DIVISION, 0x88b8, || ()) // mwe6: the Veikkausliiga prize share
}

/// Comparer for `fin_prm_create_table`.
pub(crate) unsafe extern "thiscall" fn compare_fin_prm_create_table(this: usize) -> u32 {
    let o = original_fn::<unsafe extern "thiscall" fn(usize) -> u32>(IDX_FIN_PRM_CREATE_TABLE);
    eng_prm_compare_league_table("fin_prm_create_table", League(this), 0xc, KEY_CLUB_COMP_FINNISH_PREMIER_DIVISION, 0x88b8, || o(this))
}

/// The Veikkausliiga schedule: 33 rounds (12 clubs, three legs), from 29 April to 28 October, on Sundays, Wednesdays and Mondays; no TV slots and no play-offs (main stage only).
///
/// `FinPrm::create_schedule(stage, &rounds, &extra, &league)`: at stage −1 (0xff), `*league` = 1 (when given), 33 rounds,
/// extra 0 and the table (`exe::crt_malloc` of 0x861 = 33 × 0x41; out of memory: the box of fin_prm.cpp (0x9c8254) line 0xb3 and 0),
/// filled round by round from `VEIKKAUSLIIGA_ROUNDS` (`eng_first_set_league_rounds`: League round date `exe::league_round_set_date`(t,
/// i, day, month, years, weekday, code, year, 0) and the TV slots `exe::league_round_set_match_slot`(t, i, j, a, b,
/// c, 0), the list closed by (−1, −1, −1); both cdecl); the year is the league's (`.year()`, the original pushes the
/// word with garbage above it: the date only reads the word). Any other stage: 0 and nothing written. 
/// Original: `FinPrm::create_schedule` (0x5954b0, fin_prm.cpp, thiscall, ret 0x10).
pub(crate) unsafe extern "thiscall" fn fin_prm_create_schedule(this: usize, stage: u32, rounds: *mut i16, extra: *mut i16, league: *mut i32) -> usize {
    if stage as u8 != 0xff {
        return 0;
    }
    if !league.is_null() {
        *league = 1;
    }
    *rounds = 0x21;
    *extra = 0;
    let t = exe::crt_malloc(0x861);
    if t == 0 {
        show_error_at(0x9c8254, 0xb3);
        return 0;
    }
    covered!("mwe_12 veikkausliiga schedule");
    let year = (League(this).year() as u16) as u32;
    eng_first_set_league_rounds(t, year, 0, &VEIKKAUSLIIGA_ROUNDS); // mwe12: the Veikkausliiga rounds
    t
}

/// Comparer for `fin_prm_create_schedule`: side by side (`compare_league_round_table`: the original with the caller's outputs, the copy
/// with its own; the outputs and the written round bytes equal; the copy's table freed).
pub(crate) unsafe extern "thiscall" fn compare_fin_prm_create_schedule(this: usize, stage: u32, rounds: *mut i16, extra: *mut i16, league: *mut i32) -> usize {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, u32, *mut i16, *mut i16, *mut i32) -> usize>(IDX_FIN_PRM_CREATE_SCHEDULE);
    compare_league_round_table("fin_prm_create_schedule", stage, rounds, extra, league, || o(this, stage, rounds, extra, league), |r, e, l| fin_prm_create_schedule(this, stage, r, e, l))
}

/// The club's transfer budget: how much it can spend now, as an i64 (the bank balance minus the reserves the board
/// keeps, with floors and caps by reputation, nation and the human manager's knowledge of the player).
///
/// Called by the computer's bids (`TRANSFER_OFFER::build_bid` 0x8e5d60 and its neighbours), the shortlists (budget per
/// open slot), the board (`manager_manager.cpp`, funds requests, the veto), the finance events and the screens: 37 call
/// sites, every day of the window for every computer club that bids. In this order:
/// 1. The start is the balance (`.balance()`); with `add_listed` the value (`.value()`) of each of the 50 squad places
///    (`.squad(k)`) whose person is transfer listed (`exe::staff_is_transfer_listed`) is added.
/// 2. `adjusted` (when given) = 0.
/// 3. With `pending` and a human club (`exe::human_manager_is_human_club` with 1, 1): the club's future transfers
///    (TRANSFER_MANAGER::get_club_future_transfer_list 0x8ccb80, rows of `budget_list_rows`): a purchase adds its fee
///    to the money committed (except the `player` himself); a sale in stage 3 to 6 takes its fee off the committed
///    money (once per person) and the wage of the person's contract at the club (`exe::contract_manager_get_contract_for_club`)
///    off the wages. Defect of the original: after a repeated person it reads the contract of the row after the first
///    match, not of this row. Then the open contract offers (CONTRACT_MANAGER::get_current_contract_offers 0x4ca300,
///    except the closed ones, state 4): each offer adds its wage and its fee; a person already contracted to the club
///    (main contract `exe::contract_manager_get_contract`, kept in `G_CONTRACT_LOOKUP_RESULT`) takes his current wage
///    off. Both lists are freed (`exe::crt_free`).
/// 4. A club without a league (`.division()`, or one without its competition object in `G_COMP_OBJECT_TABLE`) returns
///    the start.
/// 5. The board's multiplier m: the chairman's (`.chairman()`) `.business()` + 6, minus (`.ambition()` − 15) when the
///    ambition is above 15; 16 without a chairman or his sheet; +5 for a German club (`KEY_NATION_GERMANY`).
/// 6. The reserve: m × (weekly wage bill `.wage_bill()` + the wages of step 3 − ⅔ × `.instalment_balance()`) comes off.
/// 7. The ground (`.stadium()`, `.capacity()` × m): owned (`.own_stadium()`), by reputation (`.reputation()`) above
///    5750, 4250 or (professional club, `.professional_status()` 1) 1250, 1.25, 1.15 or 1.05 × that comes off, else
///    1 ×; rented, 2 ×; no ground, 2500 × m.
/// 8. Training (`.training()` t): 200·t, 500·(t − 2) from 6 or 2000·(t − 12) from 16, × m × 0.25, comes off.
/// 9. Reputation r: r × m comes off; attendance (`.attendance()`) × r × m × 0.0005 (0.001 from 4000) comes in.
/// 10. With a nation: the league's reputation (`.division()` `.reputation()`) squared × 5000 (England, Italy, Spain),
///     2500 (Germany, France) or 750 comes in; r² × m × 0.001 (own ground) or 0.0005 comes in.
/// 11. In a continental competition (`.continental_comp_id()` ≠ −1) and professional: 300·r × 1 (England, Germany,
///     Italy, France, Scotland, Spain), 0.65 (Holland, Sweden, Belgium, Portugal, Turkey), 0.35 (Denmark, Norway) or
///     0.5 (others); 0 without a nation.
/// 12. The committed money S = max(fees, 0) + max(0, net season spending (`.season_players_bought()` −
///     `.season_players_sold()`, low dword) − 8 million) comes off. If still positive: below 10% of the balance it
///     becomes that 10% (at most 2.5 million); otherwise the soft cap Z = r² × 0.5 (× q² when the manager's
///     (`.manager()`) `.current_reputation()` / r = q is below 1, q at least 0.5), at least the balance − 10 million
///     (− 15 million in Germany or without a nation) and, at a PLC (`.plc()`), without a nation or in Sweden, Norway,
///     the USA, Portugal, Denmark, Finland, Scotland, Turkey or Germany, at most 40 (35) million − S; at least 50000;
///     above Z only 10% of the excess is kept.
/// 13. The funds the board granted (`G_MANAGER_MANAGER` row, `.extra_funds_granted()`) come in.
/// 14. Above reputation 5000, at least (200·r − 1 million) × league reputation / 17 (then at least 50000); below 3500,
///     at most 500·r (professional) or 250·r; never negative.
/// 15. By nation: Sweden, Norway, Denmark, Wales, the USA, Finland, both Irelands and Argentina halve it and keep 10%
///     above 2.5 million; Belgium and Portugal keep 25% above 15 million; Brazil 25% above 2.5 million; Germany,
///     France, Scotland and Holland 25% above 17.5 million.
/// 16. With `player`, `fog`, attribute masking (`G_ATTRIBUTE_MASKING_ENABLED`), the fog of war (`G_FOG_OF_WAR`) and a
///     human club (with 0, 1): the manager's knowledge of the player (`exe::fog_of_war_get_manager_map`,
///     `exe::fog_of_war_map_get_knowledge_level`) sets V: level 3 leaves the budget as it is; 2: r² × 0.04; 1: r² ×
///     0.01 (league standard below 9 and r below 4250) or 0.02; 0: r² × 0.005 or 0.01. V × the manager's reputation
///     ratio (0.1 to 1), × the league standard × 0.05 (0.25 to 1); with the balance negative, the player's
///     (`.player()`) `.current_reputation()` / r (0.15 to 0.85) × 0.65 (the original's ratio replaced V,
///     so V is 0 and the budget ends at an eighth when that is at most 125000, else 0); for a non-player V × 0.65. Above
///     V the budget becomes V + an eighth of the excess, at most 1.75 V when that passes 125000, and `adjusted` = 1.
/// Original: `Finance::get_transfer_budget` (0x598800, fin_prm.cpp, thiscall, ret 0x14).
pub(crate) unsafe extern "thiscall" fn get_transfer_budget(fin: usize, player: usize, add_listed: u32, adjusted: *mut u32, fog: u32, pending: u32) -> i64 {
    // fix (DEFEITOS_DO_ORIGINAL 0x599135): 23 callers keep only eax of the 64-bit budget (negative becomes 0); as
    // cm0102-bosman-edition does, the budget is limited to 2,147,483,647
    let b = transfer_budget_64(fin, player, add_listed, adjusted, fog, pending);
    if b > i32::MAX as i64 {
        fixed!("0x599135", "transfer budget {} limited to 2147483647", b);
        return i32::MAX as i64;
    }
    b
}

/// The body of `get_transfer_budget`, in 64 bits.
pub(crate) unsafe fn transfer_budget_64(fin: usize, player: usize, add_listed: u32, adjusted: *mut u32, fog: u32, pending: u32) -> i64 {
    use budget_list_rows::*;
    let fin = Finance(fin);
    let club = club_at(fin.club_id() as isize);
    let mut budget = fin.balance();
    let mut fees: i32 = 0;
    let mut wages: i32 = 0;
    if add_listed != 0 {
        for k in 0..50 {
            let s = club.squad(k);
            if s != 0 && read_i32(s) < read_i32(G_STAFF_COUNT) && exe::staff_is_transfer_listed(s, 0usize) != 0 {
                covered!("mka_1 listed squad value");
                budget = budget.wrapping_add(Staff(s).value() as i32 as i64);
            }
        }
    }
    if !adjusted.is_null() {
        *adjusted = 0;
    }
    if pending != 0 && exe::human_manager_is_human_club(club, 1, 1, 0, 0) != 0 {
        covered!("mka_1 pending deals");
        // ponytail: no exe:: wrapper for these two list builders yet
        let mut list: usize = 0;
        let n = exe::transfer_manager_get_club_future_transfer_list(read_usize(G_TRANSFER_MANAGER), club, &mut list) as i8 as i32;
        for i in 0..n.max(0) as usize {
            let row = list + i * FUTURE_SIZE;
            let person_id = read_i32(row + FUTURE_PERSON_ID);
            if read_u32(row + FUTURE_OUTGOING) == 0 {
                if player == 0 || person_id != read_i32(player) {
                    fees = fees.wrapping_add(read_i32(row + FUTURE_FEE));
                }
                continue;
            }
            if !(3..=6).contains(&read_u8(row + FUTURE_STAGE)) {
                continue;
            }
            let mut j = 0usize;
            let mut repeated = false;
            while j < i && !repeated {
                repeated = read_i32(list + j * FUTURE_SIZE + FUTURE_PERSON_ID) == person_id;
                j += 1;
            }
            if !repeated {
                fees = fees.wrapping_sub(read_i32(row + FUTURE_FEE));
            }
            // fix (CORRECOES §5, 0x598800): after a repeated person the original took the contract of the row after
            // the first repeat; the wage comes off once per person, as the fee
            if repeated {
                fixed!("0x598800 wage", "person {} repeated in the future transfers: wage taken off once", person_id);
                continue;
            }
            let who = staff_at(person_id as isize);
            let c = exe::contract_manager_get_contract_for_club(read_usize(G_CONTRACT_MANAGER), who, club);
            if c != 0 {
                wages = wages.wrapping_sub(Contract(c).wage());
            }
        }
        if list != 0 {
            exe::crt_free(list);
        }
        let mut offers: usize = 0;
        let n = exe::contract_manager_get_current_contract_offers(read_usize(G_CONTRACT_MANAGER), club, &mut offers) as i8 as i32;
        for i in 0..n.max(0) as usize {
            let row = offers + i * OFFER_SIZE;
            if read_u8(row + OFFER_STATE) == 4 {
                continue;
            }
            let who = staff_at(read_i32(row + OFFER_PERSON_ID) as isize);
            let c = exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), who);
            write_usize(G_CONTRACT_LOOKUP_RESULT, c);
            let at = if c != 0 { club_at(Contract(c).club() as isize).addr() } else { 0 };
            if at == club.addr() {
                let c2 = exe::contract_manager_get_contract_for_club(read_usize(G_CONTRACT_MANAGER), who, club);
                if c2 != 0 {
                    wages = wages.wrapping_sub(Contract(c2).wage());
                }
            }
            wages = wages.wrapping_add(read_i32(row + OFFER_WAGE));
            fees = fees.wrapping_add(read_i32(row + OFFER_FEE));
        }
        if offers != 0 {
            exe::crt_free(offers);
        }
    }
    let division = club.division();
    if division.is_null() || read_usize(read_usize(G_COMP_OBJECT_TABLE).wrapping_add((read_i32(division.addr()) as usize).wrapping_mul(4))) == 0 {
        return budget;
    }
    let chairman = club.chairman();
    let mut m: i8 = if !chairman.is_null() && !chairman.non_player().is_null() {
        let mut v = (chairman.non_player().business() as i8).wrapping_add(6);
        let ambition = chairman.ambition();
        if ambition > 15 {
            v = v.wrapping_add(15i8.wrapping_sub(ambition));
        }
        v
    } else {
        16
    };
    let nation = club.nation();
    let is = |g: usize| !nation.is_null() && read_i32(nation.addr()) == read_i32(g);
    if is(KEY_NATION_GERMANY) {
        m = m.wrapping_add(5);
    }
    covered!("mka_1 board reserve");
    let m = m as i32;
    let mf = m as f64;
    let wage_base = fin.wage_bill().wrapping_add(wages) as f64;
    budget = budget.wrapping_sub(ftol_i64((wage_base - fin.instalment_balance() as f64 * read_f64(rdata::F64_0_6666666667)) * mf));
    let rep = club.reputation();
    let r = rep as i32;
    let stadium = club.stadium();
    if !stadium.is_null() {
        let seats = stadium.capacity().wrapping_mul(m);
        if club.own_stadium() != 0 {
            if rep > 0x1676 {
                budget = budget.wrapping_add(ftol_i64(seats as f64 * read_f64(rdata::F64_NEG_1_25)));
            } else if rep > 0x109a {
                budget = budget.wrapping_add(ftol_i64(seats as f64 * read_f64(rdata::F64_NEG_1_15))); // -1.15
            } else if rep > 0x4e2 && club.professional_status() == 1 {
                budget = budget.wrapping_add(ftol_i64(seats as f64 * read_f64(rdata::F64_NEG_1_05))); // -1.05
            } else {
                budget = budget.wrapping_sub(seats as i64);
            }
        } else {
            budget = budget.wrapping_sub(seats.wrapping_mul(2) as i64);
        }
    } else {
        budget = budget.wrapping_sub(m.wrapping_mul(2500) as i64);
    }
    let t = club.training() as i32;
    let training = if t < 6 {
        t.wrapping_mul(m).wrapping_mul(200)
    } else if t < 16 {
        (t - 2).wrapping_mul(m).wrapping_mul(500)
    } else {
        (t - 12).wrapping_mul(m).wrapping_mul(2000)
    };
    budget = budget.wrapping_sub(ftol(training as f64 * read_f64(rdata::F64_0_25)) as i64);
    budget = budget.wrapping_sub(r.wrapping_mul(m) as i64);
    let crowd = club.attendance().wrapping_mul(r) as f64 * mf;
    budget = budget.wrapping_add(ftol_i64(crowd * if rep < 0xfa0 { read_f64(rdata::F64_0_0005) } else { read_f64(rdata::F64_0_001) })); // 0.0005
    if !nation.is_null() {
        let dr = division.reputation() as i32;
        let k = if is(KEY_NATION_ENGLAND) || is(KEY_NATION_ITALY) || is(KEY_NATION_SPAIN) {
            5000
        } else if is(KEY_NATION_GERMANY) || is(KEY_NATION_FRANCE) {
            2500
        } else {
            750
        };
        budget = budget.wrapping_add(dr.wrapping_mul(dr).wrapping_mul(k) as i64);
    }
    let r2 = r.wrapping_mul(r) as f64;
    budget = budget.wrapping_add(ftol_i64(r2 * mf * if club.own_stadium() != 0 { read_f64(rdata::F64_0_001) } else { read_f64(rdata::F64_0_0005) }));
    if club.continental_comp_id() != 0xffff_ffff && club.professional_status() == 1 {
        let base = r.wrapping_mul(300);
        let add = if nation.is_null() {
            0
        } else if [KEY_NATION_ENGLAND, KEY_NATION_GERMANY, KEY_NATION_ITALY, KEY_NATION_FRANCE, KEY_NATION_SCOTLAND, KEY_NATION_SPAIN].iter().any(|&g| is(g)) {
            base
        } else if [KEY_NATION_HOLLAND, KEY_NATION_SWEDEN, KEY_NATION_BELGIUM, KEY_NATION_PORTUGAL, KEY_NATION_TURKEY].iter().any(|&g| is(g)) {
            ftol(base as f64 * read_f64(rdata::F64_0_65))
        } else if is(KEY_NATION_DENMARK) || is(KEY_NATION_NORWAY) {
            ftol(base as f64 * read_f64(rdata::F64_0_35))
        } else {
            ftol(base as f64 * read_f64(rdata::F64_0_5))
        };
        budget = budget.wrapping_add(add as i64);
    }
    // the committed money: the fees of step 3 and the season's net spending above 8 million
    // fix (DEFEITOS_DO_ORIGINAL 0x599135): the original keeps the low dword of the net spending (cdq of eax) and of
    // the committed money; 64 bits here
    let net = fin.season_players_bought().wrapping_sub(fin.season_players_sold());
    if net as i32 as i64 != net {
        fixed!("0x599135", "net season spending {} in 64 bits (the original would take {})", net, net as i32);
    }
    let over = (if net > 0 { net as i64 } else { 0 }) - 8_000_000;
    let over = if over >= 0 { over } else { 0 };
    let committed = (fees.max(0) as i64).wrapping_add(over);
    budget = budget.wrapping_sub(committed);
    if budget > 0 {
        let balance = fin.balance();
        let tenth = balance as f64 * read_f64(rdata::F64_0_1);
        if (budget as f64) < tenth {
            covered!("mka_1 tenth of the balance");
            let top = read_f64(rdata::F64_2500000); // 2.5 million
            budget = ftol_i64(if tenth < top { tenth } else { top });
        } else {
            let mut cap = ftol(r2 * read_f64(rdata::F64_0_5)) as i64;
            let manager = club.manager();
            if !manager.is_null() && rep != 0 && !manager.non_player().is_null() {
                let mut q = manager.non_player().current_reputation() as f64 / r as f64;
                if q < read_f64(rdata::F64_1) {
                    if q < read_f64(rdata::F64_0_5) {
                        q = read_f32(rdata::F32_0_5) as f64;
                    }
                    cap = ftol(cap as f64 * q * q) as i64;
                }
            }
            let small = club.plc() != 0 || nation.is_null()
                || [KEY_NATION_SWEDEN, KEY_NATION_NORWAY, KEY_NATION_UNITED_STATES, KEY_NATION_PORTUGAL, KEY_NATION_DENMARK, KEY_NATION_FINLAND, KEY_NATION_SCOTLAND, KEY_NATION_TURKEY, KEY_NATION_GERMANY].iter().any(|&g| is(g));
            let fair = on(Opt::NoCountryBias);
            // the option: no small-market ceiling, Germany's floor as the others'
            let small = small && !fair;
            let (floor, top) = if !nation.is_null() && (fair || !is(KEY_NATION_GERMANY)) { (10_000_000, 40_000_000) } else { (15_000_000, 35_000_000) };
            // fix (DEFEITOS_DO_ORIGINAL 0x599135): the original takes the floor "balance - 10 million" in 32 bits
            // (mov ecx,[eax]; sub ecx,0x989680): above ~2.157 billion it went negative and the budget fell to ~1/10
            if cap < balance.wrapping_sub(floor) {
                if (balance as i32).wrapping_sub(floor as i32) as i64 != balance - floor {
                    fixed!("0x599135", "budget floor {} in 64 bits (the original would take {})", balance - floor, (balance as i32).wrapping_sub(floor as i32));
                }
                cap = balance.wrapping_sub(floor);
            }
            if small && cap > (top as i64).wrapping_sub(committed) {
                cap = (top as i64).wrapping_sub(committed);
            }
            if cap < 50000 {
                cap = 50000;
            }
            if budget > cap {
                covered!("mka_1 soft cap");
                budget = ftol_i64(budget.wrapping_sub(cap as i64) as f64 * read_f64(rdata::F64_0_1) + cap as f64);
            }
        }
    }
    let mm = read_usize(G_MANAGER_MANAGER);
    if mm != 0 && !club.is_null() {
        budget = budget.wrapping_add(BoardRecord(board_row_of(mm, club)).extra_funds_granted() as i32 as i64);
    }
    if rep > 5000 {
        let least = ftol_i64((r as f64 * read_f64(rdata::F64_200) - read_f64(rdata::F64_1000000)) * division.reputation() as f64 * read_f64(rdata::F64_0_05882352941)); // 1/17
        if budget < least {
            budget = if least < 50000 { 50000 } else { least };
        }
    }
    if rep < 0xdac {
        let most = r.wrapping_mul(if club.professional_status() == 1 { 500 } else { 250 }) as i64;
        if budget > most {
            budget = most;
        }
    }
    if budget < 0 {
        budget = 0;
    }
    let keep = |b: i64, above: i64, part: f64, base: usize| -> i64 {
        if b > above { ftol_i64(b.wrapping_sub(above) as f64 * part + read_f64(base)) } else { b }
    };
    if on(Opt::SmarterLoans) && crate::tweaks::mercado::sem_teto_nacao() {
        // the tweak's `budget_caps = off` (0x599307): no scaling by country
    } else if [KEY_NATION_SWEDEN, KEY_NATION_NORWAY, KEY_NATION_DENMARK, KEY_NATION_WALES, KEY_NATION_UNITED_STATES, KEY_NATION_FINLAND, KEY_NATION_REPUBLIC_OF_IRELAND, KEY_NATION_NORTHERN_IRELAND, KEY_NATION_ARGENTINA].iter().any(|&g| is(g))
        && !(on(Opt::NoCountryBias) && is(KEY_NATION_DENMARK)) {
        covered!("mka_1 small market");
        budget = keep(budget / 2, 2_500_000, read_f64(rdata::F64_0_1), 0x96a650);
    } else if is(KEY_NATION_BELGIUM) || is(KEY_NATION_PORTUGAL) {
        budget = keep(budget, 15_000_000, read_f64(rdata::F64_0_25), 0x96a630);
    } else if is(KEY_NATION_BRAZIL) {
        budget = keep(budget, 2_500_000, read_f64(rdata::F64_0_25), 0x96a650);
    } else if !on(Opt::NoCountryBias) && (is(KEY_NATION_GERMANY) || is(KEY_NATION_FRANCE) || is(KEY_NATION_SCOTLAND) || is(KEY_NATION_HOLLAND)) {
        budget = keep(budget, 17_500_000, read_f64(rdata::F64_0_25), 0x96a638);
    }
    if player == 0 || fog == 0 || read_u8(G_ATTRIBUTE_MASKING_ENABLED) == 0 || read_usize(G_FOG_OF_WAR) == 0
        || exe::human_manager_is_human_club(club, 0, 1, 0, 0) == 0 {
        return budget;
    }
    let map = exe::fog_of_war_get_manager_map(read_usize(G_FOG_OF_WAR), club.manager());
    if map == 0 {
        return budget;
    }
    covered!("mka_1 human knowledge");
    let level = exe::fog_of_war_map_get_knowledge_level(map, player) as i8;
    let rf = r as f64;
    let small_league = !nation.is_null() && (nation.league_standard() as i8) < 9 && rep < 0x109a;
    let mut v: i32 = match level {
        3 => budget as i32,
        1 => ftol(rf * rf * if small_league { read_f64(rdata::F64_0_01) } else { read_f64(rdata::F64_0_02) }),
        2 => ftol(rf * rf * read_f64(rdata::F64_0_04)),
        _ => ftol(rf * rf * if small_league { read_f64(rdata::F64_0_005) } else { read_f64(rdata::F64_0_01) }),
    };
    let manager = club.manager();
    if !manager.is_null() && !manager.non_player().is_null() && rep != 0 {
        let mut q = manager.non_player().current_reputation() as f64 / rf;
        if q > read_f64(rdata::F64_1) {
            q = read_f64(rdata::F64_1);
        } else if q < read_f64(rdata::F64_0_1) {
            q = read_f64(rdata::F64_0_1);
        }
        v = ftol(v as f64 * q);
    }
    if !club.division().is_null() {
        let mut l = (club.nation().league_standard() as i8) as f64 * read_f64(rdata::F64_0_05);
        if l < read_f64(rdata::F64_0_25) {
            l = read_f64(rdata::F64_0_25);
        } else if l > read_f64(rdata::F64_1) {
            l = read_f64(rdata::F64_1);
        }
        v = ftol(v as f64 * l);
    }
    if fin.balance() < 0 && rep != 0 {
        let sheet = Staff(player).player();
        let base = if !sheet.is_null() {
            let mut q = sheet.current_reputation() as f64 / rf;
            if q < read_f64(rdata::F64_0_15) {
                q = read_f64(rdata::F64_0_15);
            } else if q > read_f64(rdata::F64_0_85) {
                q = read_f64(rdata::F64_0_85);
            }
            // fix (CORRECOES §5, 0x598800): the original's ratio replaced V instead of scaling it (V became 0)
            fixed!("0x598800 ratio", "negative balance: V {} scaled by {:.2}", v, q);
            q * v as f64
        } else {
            v as f64
        };
        v = ftol(base * read_f64(rdata::F64_0_65));
    }
    if level != 3 && budget > v as i64 {
        covered!("mka_1 knowledge cap");
        let mut b = v.wrapping_sub(ftol(budget.wrapping_sub(v as i64) as f64 * read_f64(rdata::F64_NEG_0_125))) as i64; // -0.125
        if b > 125_000 {
            let most = ftol(v as f64 * read_f64(rdata::F64_1_75)) as i64;
            if b > most {
                b = most;
            }
        }
        budget = b;
        if !adjusted.is_null() {
            *adjusted = 1;
        }
    }
    budget
}

/// Comparer for `get_transfer_budget`: side by side from the same draw state (the lists the callees allocate are
/// freed by each run), checking the result, `adjusted` and `G_CONTRACT_LOOKUP_RESULT`.
pub(crate) unsafe extern "thiscall" fn compare_get_transfer_budget(fin: usize, player: usize, add_listed: u32, adjusted: *mut u32, fog: u32, pending: u32) -> i64 {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, *mut u32, u32, u32) -> i64>(IDX_GET_TRANSFER_BUDGET);
    let mut reg = crate::rng::STATE_REGIONS.to_vec();
    reg.push((G_CONTRACT_LOOKUP_RESULT, 4));
    if !adjusted.is_null() {
        reg.push((adjusted as usize, 4));
    }
    let (r, n, equal, mo, mr) = crate::comparison::side_by_side(&reg, || o(fin, player, add_listed, adjusted, fog, pending),
        || crate::rng::without_counting(|| get_transfer_budget(fin, player, add_listed, adjusted, fog, pending)));
    SCOREBOARD.record(equal && r == n, || format!("get_transfer_budget(fin {:#x}, player {:#x}, {}, {}, {}) original={} rust={} {:x?} x {:x?}", fin, player, add_listed, fog, pending, r, n, mo, mr));
    r
}

/// The rule writes of the Finnish Premier Division (Veikkausliiga, 12 clubs), in the original's order.
///
/// Three legs (33 rounds), 3 points for a win and 1 for a draw, league matches, no match rule flags and no round draw
/// rules, club sides; tie-breaks goal difference, goals for and code 3; nobody goes up, no promotion play-off, 1 club
/// to the relegation play-off (the 11th, against the First Division) and 1 relegated; `league::LEAGUE_FLAGS` = 3 (the
/// champion status and promotion status 0); 7 substitutes named, 3 substitutions, no division above, the First
/// Division below and the squad flags 2.
pub(crate) unsafe fn finnish_premier_rules() -> Vec<(usize, u8, u32)> {
    let mut v = vec![(league::LEGS, 2, 3)];
    v.extend_from_slice(&[(league::WIN_POINTS, 1, 3), (league::DRAW_POINTS, 1, 1), (league::MATCH_CATEGORY, 1, 2), (league::MATCH_RULES, 2, 0), (league::ROUND_DRAW_RULES, 2, 0), (league::CLUB_SIDES, 1, 1)]);
    v.extend_from_slice(&[(league::TIEBREAKS, 1, 1), (league::TIEBREAKS + 1, 1, 2), (league::TIEBREAKS + 2, 1, 3)]);
    v.extend_from_slice(&[(league::PROMOTED_COUNT, 1, 0), (league::PROMOTION_PLAYOFF_COUNT, 1, 0), (league::RELEGATION_PLAYOFF_COUNT, 1, 1)]);
    v.push((league::RELEGATED_COUNT, 1, 1)); // mwe5: the Veikkausliiga relegates 1
    v.extend_from_slice(&[(league::LEAGUE_FLAGS, 2, 3), (league::SUBSTITUTES_NAMED, 1, 7), (league::SUBSTITUTIONS_ALLOWED, 1, 3), (league::UPPER_DIVISION_ID, 4, 0xffff_ffff)]);
    v.extend_from_slice(&[(league::LOWER_DIVISION_ID, 4, read_usize(KEY_CLUB_COMP_FINNISH_FIRST_DIVISION) as u32), (league::SQUAD_FLAGS, 1, 2)]);
    v
}

/// _ftol (0x945640) keeping the whole 64-bit result (edx:eax), for the callers that use both halves; out of range or
/// NaN gives the x87 integer indefinite.
pub(crate) fn ftol_i64(x: f64) -> i64 {
    if x.is_finite() && x.abs() < 9.223372036854775808e18 { x as i64 } else { i64::MIN }
}

/// The Veikkausliiga: the 33 rounds (three legs of 12 clubs), from late April to late October, on Sundays (weekday 6),
/// Wednesdays (2) and Mondays (0) (the midweek ones with code 2); the first and the last on a Saturday (5); no TV slots.
pub(crate) const VEIKKAUSLIIGA_ROUNDS: [EngFirstScheduleRound; 33] = [
    (29, 3, 0, 5, 1, &[(-1, -1, -1)]), // 0: 29/abr
    (3, 4, 0, 2, 2, &[(-1, -1, -1)]), // 1: 3/mai
    (10, 4, 0, 2, 2, &[(-1, -1, -1)]), // 2: 10/mai
    (15, 4, 0, 0, 2, &[(-1, -1, -1)]), // 3: 15/mai
    (21, 4, 0, 6, 1, &[(-1, -1, -1)]), // 4: 21/mai
    (24, 4, 0, 2, 2, &[(-1, -1, -1)]), // 5: 24/mai
    (28, 4, 0, 6, 1, &[(-1, -1, -1)]), // 6: 28/mai
    (31, 4, 0, 2, 2, &[(-1, -1, -1)]), // 7: 31/mai
    (7, 5, 0, 2, 2, &[(-1, -1, -1)]), // 8: 7/jun
    (14, 5, 0, 2, 2, &[(-1, -1, -1)]), // 9: 14/jun
    (19, 5, 0, 0, 2, &[(-1, -1, -1)]), // 10: 19/jun
    (26, 5, 0, 0, 2, &[(-1, -1, -1)]), // 11: 26/jun
    (3, 6, 0, 0, 2, &[(-1, -1, -1)]), // 12: 3/jul
    (9, 6, 0, 6, 1, &[(-1, -1, -1)]), // 13: 9/jul
    (12, 6, 0, 2, 2, &[(-1, -1, -1)]), // 14: 12/jul
    (16, 6, 0, 6, 1, &[(-1, -1, -1)]), // 15: 16/jul
    (19, 6, 0, 2, 2, &[(-1, -1, -1)]), // 16: 19/jul
    (26, 6, 0, 2, 2, &[(-1, -1, -1)]), // 17: 26/jul
    (30, 6, 0, 6, 1, &[(-1, -1, -1)]), // 18: 30/jul
    (2, 7, 0, 2, 2, &[(-1, -1, -1)]), // 19: 2/ago
    (6, 7, 0, 6, 1, &[(-1, -1, -1)]), // 20: 6/ago
    (13, 7, 0, 6, 1, &[(-1, -1, -1)]), // 21: 13/ago
    (20, 7, 0, 6, 1, &[(-1, -1, -1)]), // 22: 20/ago
    (27, 7, 0, 6, 1, &[(-1, -1, -1)]), // 23: 27/ago
    (6, 8, 0, 2, 2, &[(-1, -1, -1)]), // 24: 6/set
    (10, 8, 0, 6, 1, &[(-1, -1, -1)]), // 25: 10/set
    (17, 8, 0, 6, 1, &[(-1, -1, -1)]), // 26: 17/set
    (20, 8, 0, 2, 2, &[(-1, -1, -1)]), // 27: 20/set
    (1, 9, 0, 6, 1, &[(-1, -1, -1)]), // 28: 1/out
    (15, 9, 0, 6, 1, &[(-1, -1, -1)]), // 29: 15/out
    (22, 9, 0, 6, 1, &[(-1, -1, -1)]), // 30: 22/out
    (25, 9, 0, 2, 2, &[(-1, -1, -1)]), // 31: 25/out
    (28, 9, 0, 5, 1, &[(-1, -1, -1)]), // 32: 28/out (mwe12: the Veikkausliiga last round)
];

/// Runs the daily finance pass of every club.
///
/// Nothing before the game start date (`G_GAME_START_DATE`). On 16/05/2004 Brighton (key 0x9d025c) moves to
/// Falmer and Everton (`G_KEY_CLUB_EVERTON`) to the Kings Dock (`finance_move_to_new_stadium`). Then, club by club up
/// to the first national team: a club whose books do not run (`club_has_finances`) but has a nation gets its balance
/// clamped by the professional status (`finance_clamp_balance`); one whose books run pays the week on Sundays (weekday
/// 6, `finance_weekly_pass`). On the last day of a month every club with books runs the month end
/// (`finance_month_end`) and the whole pass ends at the first national team; on the other days the clubs in crisis or
/// in administration run their finance events (`finance_daily_events`).
/// Defect of the original: on 16/05/2004 the Kings Dock move looks for Southampton's fixtures (`[0x9d0260]`), not
/// Everton's, so Everton's home fixtures keep the old ground.
/// Original: `FinanceTable::daily_update` (0x59b9c0, fin_prm.cpp (finance.CPP), thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn finance_daily_update(this: usize, today: usize) {
    let (start_day, start_year) = (read_i16(G_GAME_START_DATE), read_u16(G_GAME_START_DATE + 2));
    let (day, year) = (read_i16(today), read_u16(today + 2));
    if start_year > year || (start_year == year && start_day > day) {
        return;
    }
    let mut moving_day = [0u16; 4];
    let d = exe::date_date_549f70(&mut moving_day, 16, 5, 2004, u32::MAX);
    if read_u16(d + 2) == year && read_i16(d) == day {
        finance_stadium_moves(today);
    }
    for k in 0..read_i32(G_CLUB_COUNT).max(0) as usize {
        let club = club_at(k as isize);
        if club.nation().is_null() {
            continue;
        }
        if exe::database_is_national_team(club) != 0 {
            break;
        }
        let fin = finance_at(this, k);
        if !club_has_finances(club) {
            finance_clamp_balance(club, fin);
        } else if exe::date_get_weekday(today) as u16 == 6 {
            finance_weekly_pass(this, club, fin);
        }
    }
    let mut tomorrow = [0u16; 4];
    let next = exe::date_add_days(today, &mut tomorrow as *mut [u16; 4] as usize, 1);
    let month_end = exe::date_get_month(today) != exe::date_get_month(next);
    for k in 0..read_i32(G_CLUB_COUNT).max(0) as usize {
        let club = club_at(k as isize);
        if exe::database_is_national_team(club) != 0 {
            return;
        }
        if !club_has_finances(club) {
            continue;
        }
        if month_end {
            finance_month_end(this, club, finance_at(this, k));
        } else {
            finance_daily_events(this, club, finance_at(this, k));
        }
    }
}

/// Comparer for `finance_daily_update`: only the original runs (the pass sends news, fixes contracts and runs every
/// club's finance events). On a month end it checks what no later call undoes: the last club that the month pass
/// reaches has its month block (`finance::MONTH_PLAYERS_BOUGHT`, 0x50 bytes) zeroed.
pub(crate) unsafe extern "thiscall" fn compare_finance_daily_update(this: usize, today: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize)>(IDX_FINANCE_DAILY_UPDATE);
    let (start_day, start_year) = (read_i16(G_GAME_START_DATE), read_u16(G_GAME_START_DATE + 2));
    let (day, year) = (read_i16(today), read_u16(today + 2));
    let mut tomorrow = [0u16; 4];
    let next = exe::date_add_days(today, &mut tomorrow as *mut [u16; 4] as usize, 1);
    if start_year > year || (start_year == year && start_day > day) || exe::date_get_month(today) == exe::date_get_month(next) {
        return o(this, today);
    }
    let mut last = None;
    for k in 0..read_i32(G_CLUB_COUNT).max(0) as usize {
        let club = club_at(k as isize);
        if exe::database_is_national_team(club) != 0 {
            break;
        }
        let mut b_team: u32 = 0;
        if club_has_finances(club) && !(exe::club_get_linked_b_team(club, &mut b_team, 1) != 0 && b_team == 0) {
            last = Some(k);
        }
    }
    o(this, today);
    if let Some(k) = last {
        let block = finance_at(this, k).addr() + finance::MONTH_PLAYERS_BOUGHT;
        let zeroed = core::slice::from_raw_parts(block as *const u8, 0x50).iter().all(|&x| x == 0);
        SCOREBOARD.record(zeroed, || format!("finance_daily_update(day {}, year {}) club {}: the month block was not zeroed", day, year, k));
    }
}

/// Sets up a club's finance record at the start of the game.
///
/// The club's id goes to `finance::CLUB_ID`; a national team gets a zero balance, highest wage, wage bill and
/// instalments and nothing else. A semi-professional club (status 3) whose division or reserve division has a
/// competition object becomes status 2. The season ticket ratio starts at 0.1. The balance: with cash
/// (`club::CASH`) under 1.5 × reputation², or for Rushden (the name's first 6 letters), the cash + random(cash / 10) -
/// random(cash / 10); otherwise the table by reputation (`starting_balance_base`; 0 without a nation) and, when
/// positive, league standard² / 19 × base × 0.05 / the state of development (from 1 to 3), at most reputation² × 0.5,
/// a third for status 2 and a fifth for status 3; a negative one becomes 50000 on random(2); then + random(B × 0.2) -
/// random(B × 0.2); in South Korea above 250000 the excess is halved. The squeeze counter starts at 10 without an own
/// ground or in wealth band 0, 5 in bands 1 and 2, else 15; the crisis state at 0; every month, last month, season and
/// last season total (+0x20 to +0x160) at 0; the season tickets at 0 with the sales step at 3. The wage ceiling: only
/// in England, Italy and Spain, reputation above 4750 and wealth band 1 or 2: v = 2 × reputation - 4750 (band 2),
/// 2 × reputation - 5250 above 5250 or reputation + 250 (band 1), in 16 bits; a plc (`club::PLC`) gets (v - 1250) × 6
/// under 5750, else v × 8 - 10000 in band 1 or (v - 1250) × 10; any other the same from 750 and 6000; else 0.
/// Without a club: the error box (finance.CPP 0x8e) and the game ends.
/// Original: `Finance::init_for_club` (0x5961d0, fin_prm.cpp (finance.CPP), thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn init_for_club(this: usize, club: usize) {
    let (fin, club) = (Finance(this), Club(club));
    if club.is_null() {
        fatal_error_at(0x9c8784, 0x8e);
    }
    fin.set_club_id(read_usize(club.addr()));
    if exe::database_is_national_team(club) != 0 {
        write_i64(fin.addr() + finance::BALANCE, 0);
        fin.set_highest_wage(0);
        fin.set_wage_bill(0);
        fin.set_instalment_balance(0);
        return;
    }
    let comps = read_usize(G_COMP_OBJECT_TABLE);
    let has_object = |c: Competition| !c.is_null() && comps != 0 && read_usize(comps + read_i32(c.addr()) as usize * 4) != 0;
    if club.professional_status() == 3 && (has_object(club.division()) || has_object(club.reserve_division())) {
        club.set_professional_status(2);
    }
    fin.set_season_ticket_ratio(0.1);
    let balance = starting_balance(fin, club);
    write_i64(fin.addr() + finance::BALANCE, ftol_i64(balance));
    let band = get_wealth_band(fin.addr()) as i8;
    fin.set_squeeze_counter(match band {
        _ if club.own_stadium() == 0 => 10,
        0 => 10,
        1 | 2 => 5,
        _ => 15,
    });
    fin.set_crisis_state(0);
    core::ptr::write_bytes((fin.addr() + finance::LAST_MONTH_TOTALS) as *mut u8, 0, 0x140); // last month, month, season and last season totals
    fin.set_season_tickets_sold(0);
    fin.set_season_ticket_step(3);
    fin.set_instalment_balance(0);
    fin.set_wage_ceiling(starting_wage_ceiling(club, band));
}

/// Builds the finance table: after the CD check (`find_game_cd`; the no-CD patch of the running exe is honoured), one
/// finance record per club (`operator new`, the count in front, `FINANCE_SIZE` bytes each); without memory the error
/// box (finance.CPP 0xf1d) and the table stays empty. From a save (`save` not 0) the records are loaded
/// (`FinanceTable::load_from_save`); when that fails, or for a new game, each club's record is set up
/// (`Finance::init_for_club`), in club order. Returns `this`.
/// Original: `FinanceTable::FinanceTable` (0x59a370, fin_prm.cpp (finance.CPP), thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn new_finance_table(this: usize, save: usize) -> usize {
    find_game_cd(0x59a3c3, 0x59a406);
    let count = read_i32(G_CLUB_COUNT);
    let mem = exe::crt_operator_new((count as u32).wrapping_mul(FINANCE_SIZE as u32).wrapping_add(4));
    let mut table = 0;
    if mem != 0 {
        write_i32(mem, count);
        table = mem + 4;
        exe::crt_vector_constructor_iterator(table, FINANCE_SIZE as u32, count as u32, 0x5961c0, FN_SHARED_NOOP_RET0_5A8F60); // Finance::Finance, the empty destructor
    }
    write_usize(this, table);
    if table == 0 {
        show_error_at(0x9c8784, 0xf1d);
        return this;
    }
    if save != 0 && load_from_save(this, save) != 0 {
        return this;
    }
    for k in 0..read_i32(G_CLUB_COUNT).max(0) as usize {
        init_for_club(table + k * FINANCE_SIZE, club_at(k as isize).addr());
    }
    this
}

/// Raises a club's ground to a competition's minimum seats and capacity; returns 1 when done (or nothing to do), 0
/// when not done.
///
/// No national team, no stadium: 0. The seats to add are the minimum seats - the seating (`stadium::SEATING_CAPACITY`),
/// at least 0. An all-seater requirement (minimum seats = minimum capacity) adds also the standing places over the
/// minimum (capacity - seating, when the capacity is above the minimum) and no capacity; otherwise the capacity to add
/// is the minimum capacity - the capacity - the seats, at least 0. Nothing to add: 1. When the seats to add pass the
/// seating, the converted places are the excess, at most the standing places. The cost: (6000 × (seats / 1000 + 1) +
/// seats) × 125 + 75 × converted (16 bits) + 50 × capacity.
/// When optional, a ground above 120000 is not touched (0). The expansion capacity (`stadium::EXPANSION_CAPACITY`)
/// grows to at least capacity + capacity to add + seats. When optional: with a chairman with a non-player record, a
/// cost not under the balance must be under 500000 × his resources (`.resources()`), else his resources grow by 1 (up
/// to 20) and nothing more is done (0); without one, a cost not under the balance and of 1000000 or more is refused on
/// random(5) not 0. Done: the capacity grows by capacity to add + seats and the seating by seats + converted (16 bits); with the chairman, random(resources) = 0 with a cost above the
/// balance and under 500000 × resources makes the board pay it (other income, month and season, and the balance); the
/// cost goes to the month's and season's ground costs and out of the balance; the manager gets the plans news (kind 0
/// when only converting places, else 1), and an all-seater requirement makes the seating the whole capacity. The
/// mandatory way does it without asking.
/// Original: `Finance::upgrade_stadium_for_league` (0x599e00, fin_prm.cpp (finance.CPP), thiscall, ret 0x10).
pub(crate) unsafe extern "thiscall" fn upgrade_stadium_for_league(this: usize, min_seats: i32, min_capacity: i32, comp: u32, optional: u8) -> u8 {
    let fin = Finance(this);
    let club = club_at(fin.club_id() as isize);
    if exe::database_is_national_team(club) != 0 {
        return 0;
    }
    let stadium = club.stadium();
    if stadium.is_null() {
        return 0;
    }
    let seating = stadium.seating_capacity();
    let capacity = stadium.capacity();
    let mut seats = (min_seats - seating).max(0);
    let mut more = 0;
    let mut converted = 0;
    if min_seats == min_capacity {
        // fix (DEFEITOS_DO_ORIGINAL 0x599e9d, approved): with an all-seater rule the original added the standing places
        // to the seats still missing and grew the capacity by the sum, counting the seats twice (and charging them as
        // new); now the standing places are converted (capacity unchanged) and only the seats above the capacity are new
        if capacity > min_seats && capacity - seating > 0 {
            fixed!("0x599e9d", "all-seater: {} standing places converted, {} new seats (the original would build {})", capacity - seating, (min_seats - capacity).max(0), seats + capacity - seating);
        }
        converted = (capacity - seating).max(0);
        seats = (min_seats - capacity).max(0);
    } else {
        more = (min_capacity - capacity - seats).max(0);
    }
    if seats == 0 && more == 0 && converted == 0 {
        return 1;
    }
    if min_seats != min_capacity && seats > seating && capacity - seating > 0 {
        converted = (seats - seating).min(capacity - seating);
    }
    if optional != 0 && capacity > 120000 {
        return 0;
    }
    let target = capacity.wrapping_add(more).wrapping_add(seats);
    if stadium.expansion_capacity() < target {
        stadium.set_expansion_capacity(target);
    }
    let cost = (6000i32.wrapping_mul(seats / 1000 + 1).wrapping_add(seats)).wrapping_mul(125)
        .wrapping_add(75 * converted as i16 as i32)
        .wrapping_add(more.wrapping_mul(50));
    let balance = read_i64(fin.addr() + finance::BALANCE);
    if optional != 0 {
        let chairman = club.chairman();
        let np = if !chairman.is_null() { chairman.non_player() } else { NonPlayer(0) };
        if !np.is_null() {
            if cost as i64 >= balance && cost >= 500000 * np.resources() as i32 {
                if np.resources() < 20 {
                    np.set_resources(np.resources() + 1);
                }
                return 0;
            }
        } else if cost as i64 >= balance && cost >= 1_000_000 && exe::utils_random(5) != 0 {
            return 0;
        }
        grow_stadium(stadium, more, seats, converted);
        if !np.is_null() && exe::utils_random(np.resources() as i32) == 0 && cost as i64 > balance && cost < 500000 * np.resources() as i32 {
            covered!("sbA_2 board pays the ground works");
            add_to_i32(fin.addr() + finance::SEASON_OTHER_INCOME, cost);
            add_to_i32(fin.addr() + finance::MONTH_OTHER_INCOME, cost);
            add_i32_to_balance(fin.addr(), cost);
        }
    } else {
        grow_stadium(stadium, more, seats, converted);
    }
    add_to_i32(fin.addr() + finance::MONTH_GROUND_COSTS, cost);
    add_to_i32(fin.addr() + finance::SEASON_GROUND_COSTS, cost);
    add_i32_to_balance(fin.addr(), cost.wrapping_neg());
    let kind = if converted as i16 != 0 && more == 0 { 0 } else { 1 };
    let news: unsafe extern "thiscall" fn(usize, u32, u32, u32) = core::mem::transmute(FN_FINANCE_POST_GROUND_UPGRADE_PLANS_NEWS);
    news(read_usize(G_FINANCE_TABLE), fin.club_id() as u32, comp, kind);
    if min_seats == min_capacity {
        let s = club.stadium();
        s.set_seating_capacity(s.capacity());
    }
    1
}

/// Comparer for `init_for_club`: side by side on the finance record, the club's professional status and the random
/// state (the copy without counting the draws). Without a club only the original runs (it ends the game).
pub(crate) unsafe extern "thiscall" fn compare_init_for_club(this: usize, club: usize) {
    let club = Club(club);
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize)>(IDX_INIT_FOR_CLUB);
    if club.is_null() {
        return o(this, club.addr());
    }
    let mut regions = vec![(this, FINANCE_SIZE), (club.addr() + club::PROFESSIONAL_STATUS, 1)];
    regions.extend(crate::rng::STATE_REGIONS);
    let (_, _, equal, mo, mr) = crate::comparison::side_by_side(&regions, || o(this, club.addr()), || crate::rng::without_counting(|| init_for_club(this, club.addr())));
    SCOREBOARD.record(equal, || format!("init_for_club(fin {:#x}, club {:#x}) original={:x?} rust={:x?}", this, club.addr(), mo, mr));
}

/// Comparer for `new_finance_table`: only the original runs (it allocates the table and draws each club's balance);
/// it checks the table it leaves: one record per club, the count in front.
pub(crate) unsafe extern "thiscall" fn compare_new_finance_table(this: usize, save: usize) -> usize {
    let r = original_fn::<unsafe extern "thiscall" fn(usize, usize) -> usize>(IDX_NEW_FINANCE_TABLE)(this, save);
    let table = read_usize(this);
    SCOREBOARD.record(r == this && table != 0 && read_i32(table - 4) == read_i32(G_CLUB_COUNT),
        || format!("new_finance_table(save {:#x}): table {:#x}, count {}", save, table, if table != 0 { read_i32(table - 4) } else { -1 }));
    r
}

/// Comparer for `upgrade_stadium_for_league`: side by side on the finance record, the stadium, the chairman's
/// resources and the random state (the copy without counting the draws), with the result. The plans news goes only to
/// a human manager: with one (or a national team, or no stadium) only the original runs.
pub(crate) unsafe extern "thiscall" fn compare_upgrade_stadium_for_league(this: usize, min_seats: i32, min_capacity: i32, comp: u32, optional: u8) -> u8 {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, i32, i32, u32, u8) -> u8>(IDX_UPGRADE_STADIUM_FOR_LEAGUE);
    let club = club_at(Finance(this).club_id() as isize);
    let stadium = club.stadium();
    if stadium.is_null() || exe::database_is_national_team(club) != 0 || fin_prm_has_human_manager(club) {
        return o(this, min_seats, min_capacity, comp, optional);
    }
    let mut regions = vec![(this, FINANCE_SIZE), (stadium.addr(), stadium::SIZE)];
    let chairman = club.chairman();
    if !chairman.is_null() && !chairman.non_player().is_null() {
        regions.push((chairman.non_player().addr() + non_player::RESOURCES, 1));
    }
    regions.extend(crate::rng::STATE_REGIONS);
    let fix = core::cell::Cell::new(false);
    let (ro, rr, equal, mo, mr) = crate::comparison::side_by_side(&regions, || o(this, min_seats, min_capacity, comp, optional), || {
        let (v, acted) = crate::comparison::with_fix_check(|| crate::rng::without_counting(|| upgrade_stadium_for_league(this, min_seats, min_capacity, comp, optional)));
        fix.set(acted);
        v
    });
    // the approved fix 0x599e9d (an all-seater converts the standing places) is not a divergence
    SCOREBOARD.record((equal && ro == rr) || fix.get(), || format!("upgrade_stadium_for_league(fin {:#x}, {}, {}, comp {}, optional {}) original={} {:x?} rust={} {:x?}",
        this, min_seats, min_capacity, comp, optional, ro, mo, rr, mr));
    ro
}

/// The club's finance record in the finance table `this`: the k-th one, in club order.
pub(crate) unsafe fn finance_at(this: usize, k: usize) -> Finance {
    Finance(read_usize(this).wrapping_add(k.wrapping_mul(FINANCE_SIZE)))
}

/// Whether the finance pass runs a club's books: it has a division and a nation, and in a nation with its league
/// selected the division is not the lower division key (`KEY_CLUB_COMP_A_LOWER_DIVISION`); in a nation without it, the
/// club's reputation is at least 5000.
pub(crate) unsafe fn club_has_finances(club: Club) -> bool {
    let division = club.division();
    let nation = club.nation();
    if division.is_null() || nation.is_null() {
        return false;
    }
    if nation.league_selected() != 0 {
        read_i32(division.addr()) != read_i32(KEY_CLUB_COMP_A_LOWER_DIVISION)
    } else {
        club.reputation() >= 5000
    }
}

/// The two stadium moves of 16/05/2004: Brighton to the first stadium named "Falmer" (6 letters) and Everton to the
/// first not yet built (`stadium::CAPACITY` below -10000) named "Kings Do" (8 letters), each only when the key club
/// exists and is not there already.
pub(crate) unsafe fn finance_stadium_moves(today: usize) {
    let brighton = read_i32(0x9d025c); // the Brighton and Hove Albion key
    let everton = read_i32(G_KEY_CLUB_EVERTON);
    if brighton == -1 || everton == -1 {
        return;
    }
    let (count, stadiums) = (read_i32(G_STADIUM_COUNT), read_usize(G_STADIUM_TABLE));
    let stadium_at = |k: i32| Stadium(stadiums.wrapping_add((k as usize).wrapping_mul(stadium::SIZE)));
    let falmer = (0..count).find(|&k| exe::crt_strncmp(stadium_at(k).addr() + stadium::NAME, 0x9c87c8, 6) == 0); // "Falmer"
    if let Some(k) = falmer {
        let club = club_at(brighton as isize);
        if read_i32(club.stadium().addr()) != k {
            club.set_own_stadium(1);
            club.set_stadium(stadium_at(k));
            // (reputation above, attendance added, minimum attendance)
            finance_move_to_new_stadium(club, [(3000, 2750, 12500), (1500, 1750, 7500), (i16::MIN as i32, 1250, 5750)], 3750, 30000, brighton, today);
        }
    }
    let kings_dock = (0..count).find(|&k| stadium_at(k).capacity() < -10000 && exe::crt_strncmp(stadium_at(k).addr() + stadium::NAME, 0x9c87bc, 8) == 0); // "Kings Dock"
    if let Some(k) = kings_dock {
        let club = club_at(everton as isize);
        let old = club.stadium();
        if read_i32(old.addr()) != k {
            club.set_own_stadium(1);
            old.set_capacity(old.capacity().wrapping_neg());
            let new = stadium_at(k);
            club.set_stadium(new);
            if new.capacity() < 0 {
                new.set_capacity(new.capacity().wrapping_neg());
            }
            // the defect: the fixtures searched are Southampton's (`[0x9d0260]`)
            finance_move_to_new_stadium(club, [(6750, 7500, 35000), (5250, 5000, 22500), (i16::MIN as i32, 2750, 17750)], 4250, 55000, read_i32(0x9d0260), today);
        }
    }
}

/// After a club moved to a new stadium: its attendance grows by the first reputation step it passes (at least that
/// step's minimum), the minimum and maximum attendances are set, the manager gets the news 0x177f (slots: 0 the club,
/// 1 the stadium's city, 2 the stadium) and the home fixtures of `fixtures_club` from today to day 200 of next year
/// move to the new stadium (`FIXTURE_MANAGER::remove_fixture`, stadium and its id, `add_fixture` with 1).
pub(crate) unsafe fn finance_move_to_new_stadium(club: Club, steps: [(i32, i32, i32); 3], min: i32, max: i32, fixtures_club: i32, today: usize) {
    let rep = club.reputation() as i32;
    let &(_, add, floor) = steps.iter().find(|s| rep > s.0).unwrap_or(&steps[2]);
    club.set_attendance(club.attendance().wrapping_add(add).max(floor));
    club.set_min_attendance(min);
    club.set_max_attendance(max);
    let stadium = club.stadium();
    let mut item = [0u8; NEWS_NEWS_ITEM_SIZE + 1];
    let it = item.as_mut_ptr() as usize;
    exe::new_newsitem(it, 0x177f, 0);
    exe::newsitem_set_slot(it, 0, read_u32(club.addr()));
    exe::newsitem_set_slot(it, 1, read_u32(stadium.city()));
    exe::newsitem_set_slot(it, 2, read_u32(stadium.addr()));
    exe::news_send_to_club_manager(read_usize(G_NEWS), it, club);
    let mut list = [0u8; 0x10];
    let l = list.as_mut_ptr() as usize;
    exe::new_llist(l);
    let (day, year) = (read_u16(today) as u32, read_u16(today + 2) as u32);
    // simplification: the original pushes day and year with whatever its registers held above the low word
    exe::fixture_manager_find_fixtures(read_usize(G_FIXTURE_MANAGER), day, year, 200, year + 1, fixtures_club as u32, l, u32::MAX, (-2i32) as u32, u32::MAX);
    write_u32(l + llist::CURSOR, read_u32(l + llist::HEAD));
    loop {
        let f = Fixture(exe::llist_get_next(l));
        if f.is_null() {
            break;
        }
        if f.home_club() == club {
            exe::fixture_manager_remove_fixture(read_usize(G_FIXTURE_MANAGER), f);
            f.set_stadium(club.stadium().addr());
            f.set_stadium_id((read_i32(club.stadium().addr())) as usize);
            exe::fixture_manager_add_fixture(read_usize(G_FIXTURE_MANAGER), f, 1);
        }
    }
    exe::drop_llist(l);
}

/// The balance of a club whose books do not run is kept in a band by its professional status
/// (`club::PROFESSIONAL_STATUS`): 2, ±250000 with a reputation above 2500, else ±25000; 3, from -10000 to 2500; any
/// other, ±2250000, but past either end a random(5) of 0 swaps it to the other side (175000 below, -175000 above).
pub(crate) unsafe fn finance_clamp_balance(club: Club, fin: Finance) {
    let b = read_i64(fin.addr() + finance::BALANCE);
    let set = |v: i64| write_i64(fin.addr() + finance::BALANCE, v);
    match club.professional_status() as i8 {
        2 => {
            let band = if club.reputation() > 2500 { 250_000 } else { 25_000 };
            if b < -band {
                set(-band);
            } else if b > band {
                set(band);
            }
        }
        3 => {
            if b < -10_000 {
                set(-10_000);
            } else if b > 2500 {
                set(2500);
            }
        }
        _ => {
            if b < -2_250_000 {
                covered!("sbA_1 balance below the band");
                set(if exe::utils_random(5) != 0 { -2_250_000 } else { 175_000 });
            } else if b > 2_250_000 {
                set(if exe::utils_random(5) != 0 { 2_250_000 } else { -175_000 });
            }
        }
    }
}

/// Sunday's books of a club: the wage bill is recalculated (`Finance::update_wage_bill`) and paid (season and month
/// wages, out of the balance); the weekly merchandising comes in; while the season is still to start
/// (`finance_get_days_to_season_start`) season tickets are sold with the days passed, else the tickets sold and the
/// sales step go back to 0.
pub(crate) unsafe fn finance_weekly_pass(this: usize, club: Club, fin: Finance) {
    update_wage_bill(fin.addr());
    let wages = fin.wage_bill();
    add_to_i32(fin.addr() + finance::SEASON_WAGES, wages);
    add_to_i32(fin.addr() + finance::MONTH_WAGES, wages);
    sub_i32_from_balance(fin, wages);
    add_weekly_merchandising_income(this, club.addr());
    // simplification: the original leaves its local unset (finance_get_days_to_season_start always writes it)
    let mut passed = 0u32;
    if finance_get_days_to_season_start(this, club.addr(), &mut passed) != 0 {
        sell_season_tickets(fin.addr(), passed as i32);
    } else {
        fin.set_season_tickets_sold(0);
        fin.set_season_ticket_step(0);
    }
}

/// The month end of a club with books, in order: the players' unrest of a club in crisis
/// (`finance_crisis_unrest`), the stadium's covered stands and undersoil heating, the training ground, the gate
/// receipts of a club in a division without a competition object, the bank interest (`finance_bank_interest`), the
/// board's other costs and the sponsorship (`finance_other_costs_and_sponsors`), the plc's other income, the ground
/// maintenance (`finance_ground_maintenance`), the finance events of the month (`FinanceTable::process_club_finance_events`
/// with 1) and the month rollover: the month block (`finance::MONTH_PLAYERS_BOUGHT`, 0x50 bytes) is copied to last
/// month's (+0x20) and zeroed.
pub(crate) unsafe fn finance_month_end(this: usize, club: Club, fin: Finance) {
    let mut b_team: u32 = 0;
    if exe::club_get_linked_b_team(club, &mut b_team, 1) != 0 && b_team == 0 {
        return;
    }
    let rep = club.reputation() as i32;
    if get_wealth_band(fin.addr()) == 0xfe && exe::utils_random(rep) > exe::utils_random(20000) {
        finance_crisis_unrest(club);
    }
    let stadium = club.stadium();
    if !stadium.is_null() {
        let mut cost = if stadium.covered() != 0 { 12500 } else { 0 };
        if stadium.under_soil_heating() != 0 {
            cost += if rep > 4500 { 12500 } else { 7500 };
        }
        if cost != 0 {
            finance_add_ground_cost(fin, cost);
        }
    }
    let t = club.training() as i32;
    let training = if t < 6 {
        t.wrapping_mul(400)
    } else if t < 16 {
        (t - 2).wrapping_mul(1000)
    } else if t >= 20 && rep >= 6250 {
        40000
    } else {
        (t - 12).wrapping_mul(4000)
    };
    finance_add_ground_cost(fin, training);
    let division_id = read_i32(club.division().addr()) as usize;
    if read_usize(read_usize(G_COMP_OBJECT_TABLE) + division_id * 4) == 0 {
        let v = ftol(rep.wrapping_mul(club.attendance()) as f64 * read_f64(rdata::F64_0_005));
        add_to_i32(fin.addr() + finance::SEASON_GATE_RECEIPTS, v);
        add_to_i32(fin.addr() + finance::MONTH_GATE_RECEIPTS, v);
        add_i32_to_balance(fin.addr(), v);
    }
    finance_bank_interest(club, fin);
    finance_other_costs_and_sponsors(club, fin);
    if club.plc() != 0 {
        let x = (exe::utils_random(100) + 1) as f64 * read_f64(rdata::F64_0_01) + read_f64(rdata::F64_0_75);
        let v = finance_reputation_income(rep, x, 5000);
        add_to_i32(fin.addr() + finance::MONTH_OTHER_INCOME, v);
        add_to_i32(fin.addr() + finance::SEASON_OTHER_INCOME, v);
        add_i32_to_balance(fin.addr(), v);
    }
    finance_ground_maintenance(club, fin);
    process_club_finance_events(this, club.addr(), 1);
    let block = fin.addr() + finance::MONTH_PLAYERS_BOUGHT;
    core::ptr::copy(block as *const u8, (fin.addr() + finance::LAST_MONTH_TOTALS) as *mut u8, 0x50); // +0x20: last month's block
    core::ptr::write_bytes(block as *mut u8, 0, 0x50);
}

/// A day that is not a month end: a club in crisis or in administration (`finance::CRISIS_STATE` 1 or 2) runs its
/// finance events, weekly with a chance of 1 in max((11000 - reputation) / 1000, 10)
/// (`FinanceTable::process_club_finance_events`). A club below 4250 of reputation in a division without a competition
/// object (id from 1 to the club competition count - 2) is left out.
pub(crate) unsafe fn finance_daily_events(this: usize, club: Club, fin: Finance) {
    let comps = read_usize(G_COMP_OBJECT_TABLE);
    let id = read_i32(club.division().addr());
    if comps != 0 && id > 0 && id < read_i32(G_CLUB_COMP_COUNT) - 1 && club.reputation() < 4250 && read_usize(comps + id as usize * 4) == 0 {
        return;
    }
    if matches!(fin.crisis_state(), 1 | 2) {
        let n = ((11000 - club.reputation() as i32) / 1000).max(10);
        let week = (exe::utils_random(n) == 0) as u32;
        process_club_finance_events(this, club.addr(), week);
    }
}

/// The starting balance of a club by its reputation, from the table at 0x9c8290 (21 doubles, one per 500 of
/// reputation, from -450000 to 27500000): row reputation / 500 - 1, at least 0.
pub(crate) unsafe fn starting_balance_base(reputation: i16) -> f64 {
    let row = ((reputation as i32 / 500) as u8).wrapping_sub(1) as i8;
    read_f64(0x9c8290 + row.max(0) as usize * 8)
}

/// The starting balance (before truncation): see `init_for_club`.
pub(crate) unsafe fn starting_balance(fin: Finance, club: Club) -> f64 {
    let cash = club.cash();
    let rep = club.reputation() as f64;
    let from_cash = |cash: i32| {
        let a = exe::utils_random(cash / 10);
        let b = exe::utils_random(cash / 10);
        b.wrapping_sub(a) as f64 + cash as f64
    };
    if cash != 0 && (cash as f64) < rep * rep * read_f64(rdata::F64_1_5) {
        return from_cash(cash);
    }
    if exe::crt_strncmp(club.addr() + club::NAME, 0x9c877c, 6) == 0 { // "Rushden"
        covered!("sbA_2 Rushden starting balance");
        return from_cash(cash);
    }
    let nation = club.nation();
    let mut b = 0.0;
    if !nation.is_null() {
        b = starting_balance_base(club.reputation());
        if b > 0.0 {
            let n = (nation.state_of_development() as i8 as f64).clamp(read_f64(rdata::F64_1), read_f64(rdata::F64_3));
            let standard = nation.league_standard() as i8 as i32;
            b = (standard.wrapping_mul(standard) as f64 * read_f64(rdata::F64_0_05263157895)) * (b * read_f64(rdata::F64_0_05)) / n;
            let own = club_at(fin.club_id() as isize).reputation() as i32;
            let most = ftol(own.wrapping_mul(own) as f64 * read_f64(rdata::F64_0_5)) as f64;
            if b > most {
                b = most;
            }
            match club.professional_status() as i8 {
                2 => b *= read_f64(rdata::F64_0_3333333333),
                3 => b *= read_f64(rdata::F64_0_2),
                _ => {}
            }
        }
        if b < 0.0 && exe::utils_random(2) != 0 {
            b = 50000.0;
        }
    }
    let spread = ftol(b * read_f64(rdata::F64_0_2));
    let r1 = exe::utils_random(spread);
    let r2 = exe::utils_random(spread);
    let mut v = r1.wrapping_sub(r2) as f64 + b;
    if !nation.is_null() && read_i32(nation.addr()) == read_i32(KEY_NATION_SOUTH_KOREA) && v > read_f64(rdata::F64_250000) {
        covered!("sbA_2 South Korea balance halved");
        let top = read_f64(rdata::F64_250000);
        v = ftol((v - top) * read_f64(rdata::F64_0_5) + top) as f64;
    }
    v
}

/// The starting wage ceiling: see `init_for_club`.
pub(crate) unsafe fn starting_wage_ceiling(club: Club, band: i8) -> i32 {
    let nation = club.nation();
    if nation.is_null() {
        return 0;
    }
    let id = read_i32(nation.addr());
    if id != read_i32(KEY_NATION_ENGLAND) && id != read_i32(KEY_NATION_ITALY) && id != read_i32(KEY_NATION_SPAIN) {
        return 0;
    }
    let rep = club.reputation();
    if rep <= 4750 || !matches!(band, 1 | 2) {
        return 0;
    }
    let v = if band == 2 {
        rep.wrapping_mul(2).wrapping_sub(4750)
    } else if rep > 5250 {
        rep.wrapping_mul(2).wrapping_sub(5250)
    } else {
        rep.wrapping_add(250)
    } as i32;
    let (low, high) = if club.plc() != 0 { (1250, 10000) } else { (750, 6000) };
    if v < 5750 {
        (v - low) * 6
    } else if band == 1 {
        v * 8 - high
    } else {
        (v - low) * 10
    }
}

/// The ground works: the capacity grows by capacity + seats and the seating by seats + converted (each sum in 16
/// bits, sign-extended).
pub(crate) unsafe fn grow_stadium(stadium: Stadium, more: i32, seats: i32, converted: i32) {
    stadium.set_capacity(stadium.capacity().wrapping_add(more.wrapping_add(seats) as i16 as i32));
    stadium.set_seating_capacity(stadium.seating_capacity().wrapping_add(seats.wrapping_add(converted) as i16 as i32));
}

/// Subtracts `v` from the i64 balance at `finance::BALANCE` (the amount sign-extended).
pub(crate) unsafe fn sub_i32_from_balance(fin: Finance, v: i32) {
    add_i32_to_balance(fin.addr(), v.wrapping_neg());
}

/// A ground cost: added to the season's and the month's ground costs and taken from the balance.
pub(crate) unsafe fn finance_add_ground_cost(fin: Finance, v: i32) {
    add_to_i32(fin.addr() + finance::SEASON_GROUND_COSTS, v);
    add_to_i32(fin.addr() + finance::MONTH_GROUND_COSTS, v);
    sub_i32_from_balance(fin, v);
}

/// An income by the reputation and a factor `x`: with the reputation above `above`, reputation × x; else
/// x × (reputation² × 0.0002 + 50), truncated.
pub(crate) unsafe fn finance_reputation_income(rep: i32, x: f64, above: i32) -> i32 {
    if rep > above {
        ftol(rep as f64 * x)
    } else {
        let r = rep as f64;
        ftol(x * (r * r * read_f64(rdata::F64_0_0002) + read_f64(rdata::F64_50)))
    }
}

/// The unrest of a club in crisis (wealth band -2, won by random(reputation) over random(20000)): the media post the
/// financial trouble news and each of the 50 squad slots whose player, under contract with the club, is not on loan
/// (`contract::SQUAD_STATUS` high nibble 0x70) nor listed may ask to leave: the weight starts at 10 (15 under 21, 13
/// under 24, 11 over 32; from 24 to 32, 5 for a first team, rotation or backup player of reputation above 3250 under
/// 4750 or under the club's), + 21 - loyalty and, when the manager dislikes him, + 20 - professionalism, with ambition
/// above 15; + loyalty × -0.5 when the manager favours him; - 3 with reputation above 5750 and ambition under 10;
/// - pressure (all in 16 bits); random(weight) over random(20) sets the contract's event flag 0x400000.
pub(crate) unsafe fn finance_crisis_unrest(club: Club) {
    post_financial_trouble_news(read_usize(G_MEDIA), club.addr());
    for i in 0..50 {
        let player = Staff(club.squad(i));
        if player.is_null() || player.player().is_null() {
            continue;
        }
        let contract = Contract(exe::contract_manager_get_contract_for_club(read_usize(G_CONTRACT_MANAGER), player, club));
        if contract.is_null() || contract.squad_status() & 0xf0 == 0x70 || exe::staff_is_transfer_listed_or_requested(player, club) != 0 {
            continue;
        }
        let age = player.age() as i8; // the original reads one byte
        let reputation = player.player().current_reputation();
        let mut w: i16 = if age < 21 {
            15
        } else if age < 24 {
            13
        } else if age > 32 {
            11
        } else if matches!(contract.squad_status() & 0xf0, 0x10 | 0x20 | 0x30) && reputation > 3250 && (reputation < 4750 || reputation < club.reputation()) {
            5
        } else {
            10
        };
        let manager = club.manager().addr();
        if player.ambition() > 15 {
            w = w.wrapping_add(21 - player.loyalty() as i16);
            if exe::staff_is_disliked_by(manager, player) != 0 {
                w = w.wrapping_add(20 - player.professionalism() as i16);
            }
        }
        if exe::staff_is_favoured_by(manager, player) != 0 {
            w = w.wrapping_add(ftol(player.loyalty() as f64 * read_f64(rdata::F64_NEG_0_5)) as i16);
        }
        if reputation > 5750 && player.ambition() < 10 {
            w = w.wrapping_sub(3);
        }
        w = w.wrapping_sub(player.pressure() as i16);
        if exe::utils_random(w as i32) > exe::utils_random(20) {
            covered!("sbA_1 crisis unrest");
            exe::staff_contract_apply_event_flags(contract, 0x400000, 0);
        }
    }
}

/// The month's bank interest: a positive balance earns 0.25% (into +0xb0 and +0x150, the interest received); a
/// negative one or 0 pays 1.2% above -1000 × reputation, 1.8% above -2500 × reputation, else 2.4% (into +0x84 and
/// +0x124, the interest paid), truncated.
pub(crate) unsafe fn finance_bank_interest(club: Club, fin: Finance) {
    let b = read_i64(fin.addr() + finance::BALANCE);
    if b > 0 {
        let v = ftol(b as f64 * read_f64(rdata::F64_0_0025));
        add_to_i32(fin.addr() + finance::SEASON_INTEREST_RECEIVED, v); // season interest received
        add_to_i32(fin.addr() + finance::MONTH_INTEREST_RECEIVED, v); // month interest received
        add_i32_to_balance(fin.addr(), v);
        return;
    }
    let rep = club.reputation() as i32;
    let rate = if b > rep.wrapping_mul(-1000) as i64 {
        0x96a718 // 0.012
    } else if b > rep.wrapping_mul(-2500) as i64 {
        0x96a710 // 0.018
    } else {
        0x96a708 // 0.024
    };
    let v = ftol(-(b as f64 * read_f64(rate)));
    add_to_i32(fin.addr() + finance::MONTH_INTEREST_PAID, v); // month interest paid
    add_to_i32(fin.addr() + finance::SEASON_INTEREST_PAID, v); // season interest paid
    sub_i32_from_balance(fin, v);
}

/// The board's other costs and the sponsorship of the month. A factor f (f32) = random(n) + 1, × 0.01 + 1.5, with n =
/// (31 - the chairman's business) × 10 (150 without a chairman with a non-player record), doubled when random(business
/// + 1) (random(11)) is 0: the costs are (reputation + 125) × f for a professional club (status 1), else (reputation +
/// 50) × f × 0.25, into the month's and season's other costs (+0x80, +0x120), out of the balance. Then x = random(m) +
/// 1, × 0.01 + 1.5, with m = business × 10 (100): the sponsorship is (reputation + 50) × x for a professional club of
/// reputation 5000 or more, else x × (reputation² × 0.0002 + 50), into +0xa4 and +0x144, onto the balance.
pub(crate) unsafe fn finance_other_costs_and_sponsors(club: Club, fin: Finance) {
    let rep = club.reputation() as i32;
    let chairman = club.chairman();
    let business = if !chairman.is_null() && !chairman.non_player().is_null() { Some(chairman.non_player().business() as i8 as i32) } else { None };
    let (n, odds) = match business {
        Some(b) => ((31 - b) * 10, b + 1),
        None => (150, 11),
    };
    let f = ((exe::utils_random(n) + 1) as f64 * read_f64(rdata::F64_0_01) + read_f64(rdata::F64_1_5)) as f32;
    let f = if exe::utils_random(odds) == 0 { f as f64 + f as f64 } else { f as f64 };
    let costs = if club.professional_status() == 1 {
        ftol((rep + 125) as f64 * f)
    } else {
        ftol((rep + 50) as f64 * f * read_f64(rdata::F64_0_25))
    };
    add_to_i32(fin.addr() + finance::MONTH_OTHER_COSTS, costs);
    add_to_i32(fin.addr() + finance::SEASON_OTHER_COSTS, costs);
    sub_i32_from_balance(fin, costs);
    let m = business.map_or(100, |b| b * 10);
    let x = (exe::utils_random(m) + 1) as f64 * read_f64(rdata::F64_0_01) + read_f64(rdata::F64_1_5);
    let sponsors = if club.professional_status() == 1 && rep >= 5000 {
        ftol((rep + 50) as f64 * x)
    } else {
        finance_reputation_income(rep, x, i32::MAX)
    };
    add_to_i32(fin.addr() + finance::MONTH_SPONSORSHIP, sponsors); // month sponsorship
    add_to_i32(fin.addr() + finance::SEASON_SPONSORSHIP, sponsors); // season sponsorship
    add_i32_to_balance(fin.addr(), sponsors);
}

/// The month's ground maintenance, x × A truncated, into the month's and season's ground costs, out of the balance.
/// A professional club (status 1): a ground it does not own costs capacity × 1.5, no ground 2500; its own ground the
/// capacity × the factor (`finance_ground_factor`), × 0.8 in Germany (`KEY_NATION_GERMANY`), × 1.35, 1.25, 1.15 or 1.05
/// with reputation above 7250, 5750, 4250 or 1250; x = (random(25) + 1) × 0.01 + 0.75. Any other: a ground it does
/// not own costs its capacity, its own the capacity × 0.45 in crisis (state 1) or × 0.5, no ground 1000; above 750 it
/// becomes 750 - (A - 750) × -0.1 truncated; x = (random(25) + 1) × 0.01 + 0.6.
pub(crate) unsafe fn finance_ground_maintenance(club: Club, fin: Finance) {
    let stadium = club.stadium();
    let rep = club.reputation() as i32;
    let state = fin.crisis_state();
    let (a, base) = if club.professional_status() == 1 {
        let a = if club.own_stadium() == 0 && !stadium.is_null() {
            ftol(stadium.capacity() as f64 * read_f64(rdata::F64_1_5))
        } else if stadium.is_null() {
            2500
        } else {
            let cap = stadium.capacity();
            let mut a = match finance_ground_factor(state, cap) {
                Some(f) => ftol(cap as f64 * read_f64(f)),
                None => cap,
            };
            let nation = club.nation();
            if !nation.is_null() && read_i32(nation.addr()) == read_i32(KEY_NATION_GERMANY) {
                a = ftol(a as f64 * read_f64(rdata::F64_0_8));
            }
            let tier = if rep > 7250 {
                rdata::F64_1_35
            } else if rep > 5750 {
                rdata::F64_1_25
            } else if rep > 4250 {
                rdata::F64_1_15
            } else if rep > 1250 {
                rdata::F64_1_05
            } else {
                0
            };
            if tier != 0 {
                a = ftol(a as f64 * read_f64(tier));
            }
            a
        };
        (a, rdata::F64_0_75)
    } else {
        let mut a = if club.own_stadium() == 0 && !stadium.is_null() {
            stadium.capacity()
        } else if !stadium.is_null() {
            ftol(stadium.capacity() as f64 * read_f64(if state == 1 { rdata::F64_0_45 } else { rdata::F64_0_5 }))
        } else {
            1000
        };
        if a > 750 {
            a = 750 - ftol((a - 750) as f64 * read_f64(rdata::F64_NEG_0_1));
        }
        (a, rdata::F64_0_6)
    };
    let x = (exe::utils_random(25) + 1) as f64 * read_f64(rdata::F64_0_01) + read_f64(base);
    finance_add_ground_cost(fin, ftol(x * a as f64));
}

/// The stadium's capacity factor of a professional club that owns its ground, by the financial state
/// (`finance::CRISIS_STATE`) and the capacity steps 70000, 50000, 27500, 21000 and 10000 (0 = None: the capacity as it
/// is).
pub(crate) unsafe fn finance_ground_factor(state: u8, capacity: i32) -> Option<usize> {
    let step = [70000, 50000, 27500, 21000, 10000].iter().position(|&s| capacity > s).unwrap_or(5);
    let row: [usize; 6] = match state {
        0 => [0x96a700, 0x968fa8, 0x96a6f8, 0x96a5a8, 0, 0x96a678], // 1.425 1.375 1.325 1.125 (1) 0.875
        1 => [0x96a6f8, 0x96a6f0, 0x96a6e0, 0x96a6d8, 0x969520, 0x96a6a0], // 1.325 1.275 1.225 0.975 0.85 0.725
        _ => [0x968fa8, 0x96a6f8, 0x96a6f0, 0x968fa0, 0x9689d8, 0x96a6e8], // 1.375 1.325 1.275 1.025 0.9 0.775
    };
    if row[step] == 0 { None } else { Some(row[step]) }
}

/// The size of a club's finance record in the finance table (`[G_FINANCE_TABLE]`, one per club, by club id).
pub(crate) const FINANCE_SIZE: usize = 0x167;

/// `finance_post_ground_upgrade_plans_news(club id, competition, kind)` (0x5a0410, thiscall on the finance table, ret
/// 0xc): the manager's news that the board plans the ground works a competition requires.
pub(crate) const FN_FINANCE_POST_GROUND_UPGRADE_PLANS_NEWS: usize = 0x5a0410;

/// Destroys the Finnish Premier Division (`drop_plain_league` with the vtable 0x96a4c0).
/// Original: `FinPrm::~FinPrm` (0x595420, fin_prm.cpp, thiscall, ret 0).
pub(crate) unsafe extern "thiscall" fn drop_fin_prm(this: usize) {
    covered!("cx10_1 finnish premier destroyed");
    drop_plain_league((League(this)).addr(), 0x96a4c0);
}

/// The scalar deleting destructor of the Finnish Premier Division (`delete_through`).
/// Original: `FinPrm::scalar_deleting_destructor` (0x595400, fin_prm.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn delete_fin_prm(this: usize, flags: u32) -> usize {
    delete_through(this, flags, 0x595420)
}

/// Destroys the finance table: with a record array, the array block (the count dword just before it) is freed with
/// the operator delete, its pointer left as it is. The original first runs the CRT vector destructor iterator over the
/// records with Finance::~Finance (0x5a8f60), an empty body: the copy does not call it.
/// Original: `FinanceTable::~FinanceTable` (0x59a5a0, fin_prm.cpp (finance.CPP), thiscall, ret 0).
pub(crate) unsafe extern "thiscall" fn drop_finance_table(this: usize) {
    let records = read_usize(this);
    if records != 0 {
        exe::crt_operator_delete(records - 4);
    }
}

/// Comparers of the destructors: they free memory (they cannot run twice); only the original runs.
pub(crate) unsafe extern "thiscall" fn compare_drop_fin_prm(this: usize) {
    original_fn::<unsafe extern "thiscall" fn(usize)>(IDX_DROP_FIN_PRM)(this)
}

pub(crate) unsafe extern "thiscall" fn compare_delete_fin_prm(this: usize, flags: u32) -> usize {
    original_fn::<unsafe extern "thiscall" fn(usize, u32) -> usize>(IDX_DELETE_FIN_PRM)(this, flags)
}

pub(crate) unsafe extern "thiscall" fn compare_drop_finance_table(this: usize) {
    original_fn::<unsafe extern "thiscall" fn(usize)>(IDX_DROP_FINANCE_TABLE)(this)
}

/// Posts the board finance news 0x1779 (slots: 0 the club id, 1 `amount`, 2 `budget`, 3 `kind` as a signed byte).
/// Nothing is sent for a club of professional status 3. A takeover (kind 2) or a PLC flotation (kind 7) of a club with a
/// nation goes to every manager of the nation (`exe::news_send_to_nation_managers`); any other goes to the club's
/// manager (`exe::news_send_to_club_manager`).
///
/// SEH frame only for the local news item, no destructor on the normal path. Called from the finance boost
/// (`try_finance_boost_event`), the board takeover and the cash injection. `exe::new_newsitem` (lea ecx, local; push 0;
/// push 0x1779 -> thiscall, ret 8), `exe::newsitem_set_slot` (2 pushes -> thiscall, ret 8), the two senders (ecx =
/// `[G_NEWS]`; 2 pushes -> thiscall, ret 8).
/// Original: `finance_post_finance_boost_news` (0x59f300, fin_prm.cpp (finance.CPP), thiscall, ret 0x10).
pub(crate) unsafe extern "thiscall" fn finance_post_finance_boost_news(_this: usize, club: usize, amount: u32, budget: u32, kind: u32) {
    let club = Club(club);
    let kind = kind as u8 as i8;
    let mut n = [0u8; 0xe0];
    let p = finance_news_item(&mut n, 0x1779, read_u32(club.addr()));
    exe::newsitem_set_slot(p, 1, amount);
    exe::newsitem_set_slot(p, 2, budget);
    exe::newsitem_set_slot(p, 3, kind as i32 as u32);
    if club.professional_status() == 3 {
        return;
    }
    if (kind == 2 || kind == 7) && !club.nation().is_null() {
        covered!("cx10_5 boost news to the nation");
        exe::news_send_to_nation_managers(read_usize(G_NEWS), p, club.nation());
    } else {
        exe::news_send_to_club_manager(read_usize(G_NEWS), p, club);
    }
}

/// Posts the news 0x177a that the safety inspector closed part of the ground (slots: 0 the club id, 1 the stadium id or
/// -1 without a stadium, 2 `seats` as a signed word, 3 `kind` as a signed byte) to the club's manager.
///
/// SEH frame only for the local news item, no destructor on the normal path. Called from the week's finance events
/// (`process_club_finance_events`, squeeze above 50). `exe::new_newsitem`, `exe::newsitem_set_slot` and
/// `exe::news_send_to_club_manager` as in the boost news.
/// Original: `finance_post_stand_closed_news` (0x59f900, fin_prm.cpp (finance.CPP), thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn finance_post_stand_closed_news(_this: usize, club: usize, seats: u32, kind: u32) {
    let club = Club(club);
    let mut n = [0u8; 0xe0];
    let p = finance_news_item(&mut n, 0x177a, read_u32(club.addr()));
    let stadium = club.stadium();
    exe::newsitem_set_slot(p, 1, if stadium.is_null() { 0xffff_ffff } else { read_u32(stadium.addr()) });
    exe::newsitem_set_slot(p, 2, seats as u16 as i16 as i32 as u32);
    exe::newsitem_set_slot(p, 3, kind as u8 as i8 as i32 as u32);
    exe::news_send_to_club_manager(read_usize(G_NEWS), p, club);
}

/// Posts the news 0x177b that the club is in financial crisis (slots: 0 the club id, 1 the wording, random(2) as a
/// signed word) to the club's manager.
///
/// SEH frame only for the local news item, no destructor on the normal path. Called from the week's finance events
/// (`process_club_finance_events`, finance band -2). `exe::utils_random` (push 2; add esp, 4 -> cdecl).
/// Original: `finance_post_financial_crisis_news` (0x59fc60, fin_prm.cpp (finance.CPP), thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn finance_post_financial_crisis_news(_this: usize, club: usize) {
    covered!("cx10_5 financial crisis news");
    let mut n = [0u8; 0xe0];
    let p = finance_news_item(&mut n, 0x177b, read_u32(club));
    let wording = exe::utils_random(2) as u16 as i16 as i32;
    exe::newsitem_set_slot(p, 1, wording as u32);
    exe::news_send_to_club_manager(read_usize(G_NEWS), p, club);
}

/// Comparers: the posters send news (they cannot run twice); only the original runs.
pub(crate) unsafe extern "thiscall" fn compare_finance_post_finance_boost_news(this: usize, club: usize, amount: u32, budget: u32, kind: u32) {
    original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, u32, u32)>(IDX_FINANCE_POST_FINANCE_BOOST_NEWS)(this, club, amount, budget, kind)
}

pub(crate) unsafe extern "thiscall" fn compare_finance_post_stand_closed_news(this: usize, club: usize, seats: u32, kind: u32) {
    original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, u32)>(IDX_FINANCE_POST_STAND_CLOSED_NEWS)(this, club, seats, kind)
}

pub(crate) unsafe extern "thiscall" fn compare_finance_post_financial_crisis_news(this: usize, club: usize) {
    original_fn::<unsafe extern "thiscall" fn(usize, usize)>(IDX_FINANCE_POST_FINANCIAL_CRISIS_NEWS)(this, club)
}

/// Posts the news 0x1783 that the club's bankers are satisfied (slot 0 the club id) to the club's manager.
///
/// SEH frame only for the local news item, no destructor on the normal path. Called from the week's finance events
/// (`leave_crisis`, out of the crisis). `exe::new_newsitem` (lea ecx, local; push 0; push 0x1783 -> thiscall, ret 8),
/// `exe::newsitem_set_slot` (thiscall, ret 8), `exe::news_send_to_club_manager` (ecx = `[G_NEWS]`; push club; push
/// &local -> thiscall, ret 8) with the club of the id (`club_at`).
/// Original: `finance_post_receivers_appeased_news` (0x5a02f0, fin_prm.cpp (finance.CPP), thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn finance_post_receivers_appeased_news(_this: usize, club_id: u32) {
    covered!("cx10_6 receivers appeased news");
    let mut n = [0u8; 0xe0];
    let p = n.as_mut_ptr() as usize;
    exe::new_newsitem(p, 0x1783, 0);
    exe::newsitem_set_slot(p, 0, club_id);
    exe::news_send_to_club_manager(read_usize(G_NEWS), p, club_at(club_id as i32 as isize));
}

/// Posts the news 0x1780 that the board plans to enlarge or redevelop the ground so the club can enter a competition
/// (slots: 0 the club id, 1 `comp`, 2 `kind` as a signed byte) to the club's manager.
///
/// SEH frame only for the local news item, no destructor on the normal path. Called twice from the stadium upgrade for
/// a league's minimums (`Finance::upgrade_stadium_for_league`, 0x599e00). Calls as in the receivers news.
/// Original: `finance_post_ground_upgrade_plans_news` (0x5a0410, fin_prm.cpp (finance.CPP), thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn finance_post_ground_upgrade_plans_news(_this: usize, club_id: u32, comp: u32, kind: u32) {
    let mut n = [0u8; 0xe0];
    let p = n.as_mut_ptr() as usize;
    exe::new_newsitem(p, 0x1780, 0);
    exe::newsitem_set_slot(p, 0, club_id);
    exe::newsitem_set_slot(p, 1, comp);
    exe::newsitem_set_slot(p, 2, kind as u8 as i8 as i32 as u32);
    exe::news_send_to_club_manager(read_usize(G_NEWS), p, club_at(club_id as i32 as isize));
}

/// Comparers: the posters send news (they cannot run twice), only the original runs; the constructor side by side,
/// the original on the record and the copy on a local 16-byte record (the Date's 8 bytes and the return).
pub(crate) unsafe extern "thiscall" fn compare_finance_post_receivers_appeased_news(this: usize, club_id: u32) {
    original_fn::<unsafe extern "thiscall" fn(usize, u32)>(IDX_FINANCE_POST_RECEIVERS_APPEASED_NEWS)(this, club_id)
}

pub(crate) unsafe extern "thiscall" fn compare_finance_post_ground_upgrade_plans_news(this: usize, club_id: u32, comp: u32, kind: u32) {
    original_fn::<unsafe extern "thiscall" fn(usize, u32, u32, u32)>(IDX_FINANCE_POST_GROUND_UPGRADE_PLANS_NEWS)(this, club_id, comp, kind)
}

/// Writes the headline or the body of the news that the safety inspector closed part of the ground (slots: 1 the
/// stadium id or -1, 2 the seats, 3 the kind as a signed byte).
///
/// The headline: "Stand closed" with a kind, else "Terracing closed due to lack of maintainance". The body: with a
/// stadium, a kind and seating (`stadium::SEATING_CAPACITY`), the west stand closed, seating reduced by the seats; a
/// kind and no seating, the north stand closed and no seats left; no kind, the east terrace closed and the capacity
/// (`stadium::CAPACITY`) minus the seats. Without a stadium: a kind, by the seating of the record before the table (see
/// the defect), the west stand with the kind as the number, or the north stand; no kind, the west stand and no seats
/// left. No links.
/// Defect of the original: without a stadium (id -1) the body reads the seating of the record before the stadium table
/// (`[G_STADIUM_TABLE] - 0xe`) and prints the kind (1) as the remaining seating.
/// Original: `FinanceTable::write_stand_closed_news_text` (0x59f9c0, fin_prm.cpp (finance.CPP), thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn write_stand_closed_news_text(_this: usize, news: usize, full: u32, out: usize) {
    let fmt = news_text_format();
    finance_news_text(out, |buf| {
        if full == 0 {
            if exe::newsitem_get_slot(news, 3) != 0 {
                fmt(buf, 0x9c9300); // "Stand closed"
            } else {
                fmt(buf, 0x9c92d0); // "Terracing closed due to lack of maintainance"
            }
            return;
        }
        let stadium_id = exe::newsitem_get_slot(news, 1) as i32;
        let seats = exe::newsitem_get_slot(news, 2) as i32;
        let kind = exe::newsitem_get_slot(news, 3) as u8 as i8 as i32;
        if stadium_id != -1 {
            let s = Stadium(read_usize(G_STADIUM_TABLE).wrapping_add((stadium_id as isize as usize).wrapping_mul(stadium::SIZE)));
            if kind != 0 {
                if s.seating_capacity() != 0 {
                    fmt(buf, 0x9c9250, seats); // the west stand, seating reduced by <seats>
                } else {
                    fmt(buf, 0x9c9158); // the north stand, no seats remaining
                }
            } else if !s.is_null() {
                covered!("cx10_7 east terrace closed");
                fmt(buf, 0x9c91cc, s.capacity().wrapping_sub(seats)); // the east terrace, capacity down to <n>
            } else {
                fmt(buf, 0x9c9158);
            }
        } else if kind != 0 {
            if read_i32(read_usize(G_STADIUM_TABLE).wrapping_sub(0xe)) != 0 {
                fmt(buf, 0x9c90d0, kind); // the west stand, seating down to <kind>
            } else {
                fmt(buf, 0x9c9064); // the north stand, no seats remaining
            }
        } else {
            fmt(buf, 0x9c8ff0); // the west stand, no seats remaining
        }
    });
}

/// Writes the headline or the body of the news that stadium or training works are shelved, cancelled or refused
/// (slots: 1 the subject, 2 the reason).
///
/// Subjects 1 to 4 and 6 are the stadium, any other the training ground. The headline: for the stadium, reason 0
/// "Stadium Expansion plans shelved", 1 "Stadium Expansion cancelled", other "Local council blocks planning
/// permission"; else "Training ground improvements cancelled". The body: for the stadium, reason 0 or 1 the expansion
/// on hold for lack of funding, other the planning permission denied; else the training plans cancelled for lack of
/// funds. Both slots are read for the headline too. No links.
/// Original: `FinanceTable::write_works_cancelled_news_text` (0x59fb90, fin_prm.cpp (finance.CPP), thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn write_works_cancelled_news_text(_this: usize, news: usize, full: u32, out: usize) {
    let fmt = news_text_format();
    let subject = exe::newsitem_get_slot(news, 1) as i32;
    let reason = exe::newsitem_get_slot(news, 2) as i32;
    let stadium = subject > 0 && (subject <= 4 || subject == 6);
    finance_news_text(out, |buf| {
        if full == 0 {
            let line = match (stadium, reason) {
                (true, 0) => 0x9c9484, // "Stadium Expansion plans shelved"
                (true, 1) => 0x9c94a4, // "Stadium Expansion cancelled"
                (true, _) => 0x9c94c0, // "Local council blocks planning permission"
                (false, _) => 0x9c945c, // "Training ground improvements cancelled"
            };
            fmt(buf, line);
        } else if stadium {
            covered!("cx10_7 stadium works cancelled body");
            fmt(buf, if (0..=1).contains(&reason) { 0x9c93f0 } else { 0x9c9370 });
        } else {
            fmt(buf, 0x9c9310); // the training plans cancelled
        }
    });
}

/// Writes the headline or the body of the financial crisis news (slots: 0 the club id, 1 the wording as a signed word).
///
/// The headline: "Receivers called in" with a wording, else "Club in financial crisis". The body: wording 0, the
/// club's board called an emergency meeting; 1, receivers appointed (both: the club can no longer refuse offers); the
/// club's link (long name, 0x7d5) is added before the text is set.
/// Defect of the original: a wording other than 0 or 1 formats nothing and the text is whatever its stack buffer held
/// (the wording is random(2), so it never happens); the copy leaves it empty.
/// Original: `FinanceTable::write_financial_crisis_news_text` (0x59fcf0, fin_prm.cpp (finance.CPP), thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn write_financial_crisis_news_text(_this: usize, news: usize, full: u32, out: usize) {
    let fmt = news_text_format();
    let mut text = [0u8; FINANCE_TEXT_SIZE];
    let buf = text.as_mut_ptr() as usize;
    if full == 0 {
        if exe::newsitem_get_slot(news, 1) as u16 != 0 {
            fmt(buf, 0x9c96a4); // "Receivers called in"
        } else {
            fmt(buf, 0x9c9688); // "Club in financial crisis"
        }
    } else {
        let id = exe::newsitem_get_slot(news, 0);
        let wording = exe::newsitem_get_slot(news, 1) as u16 as i16;
        let (name, g) = club_long_name_by_id(id);
        match wording {
            0 => fmt(buf, 0x9c94ec, g, g, name), // the emergency board meeting
            1 => fmt(buf, 0x9c95c4, g, g, name), // the receivers appointed
            _ => 0,
        };
        let club = club_at(id as i32 as isize);
        exe::text_add_link(out, (club.addr() + club::NAME) as *const u8, 0x7d5, club);
    }
    exe::text_set_string(out, buf as *const u8);
}

pub(crate) unsafe extern "thiscall" fn compare_write_stand_closed_news_text(this: usize, news: usize, full: u32, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_WRITE_STAND_CLOSED_NEWS_TEXT);
    compare_text_writer(out, || o(this, news, full, out), |t| write_stand_closed_news_text(this, news, full, t),
        || format!("write_stand_closed_news_text(news {:#x}, full {})", news, full));
}

pub(crate) unsafe extern "thiscall" fn compare_write_works_cancelled_news_text(this: usize, news: usize, full: u32, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_WRITE_WORKS_CANCELLED_NEWS_TEXT);
    compare_text_writer(out, || o(this, news, full, out), |t| write_works_cancelled_news_text(this, news, full, t),
        || format!("write_works_cancelled_news_text(news {:#x}, full {})", news, full));
}

pub(crate) unsafe extern "thiscall" fn compare_write_financial_crisis_news_text(this: usize, news: usize, full: u32, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_WRITE_FINANCIAL_CRISIS_NEWS_TEXT);
    compare_text_writer(out, || o(this, news, full, out), |t| write_financial_crisis_news_text(this, news, full, t),
        || format!("write_financial_crisis_news_text(news {:#x}, full {})", news, full));
}

/// Writes the headline or the body of the shareholder dividend news (slots: 1 the amount, 2 the PLC flag as a byte).
///
/// The headline: "Shareholders dividend payout". The body: the board announces dividends totalling the amount, shown
/// through `Cash::get_display_amount` (flags 4) and `cash_format_money` (0x3e8 bytes, flags 4). Both slots are read;
/// the PLC flag picks between two calls with the same line, so it changes nothing. No links. The text goes through a
/// local buffer (`FINANCE_TEXT_SIZE`).
/// Original: `FinanceTable::write_dividend_news_text` (0x59feb0, fin_prm.cpp (finance.CPP), thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn write_dividend_news_text(_this: usize, news: usize, full: u32, out: usize) {
    let fmt = news_text_format();
    finance_news_text(out, |buf| {
        if full == 0 {
            fmt(buf, 0x9c9720); // "Shareholders dividend payout"
            return;
        }
        let amount = exe::newsitem_get_slot(news, 1);
        let _plc = exe::newsitem_get_slot(news, 2) as u8;
        let mut money = [0u8; 0x3e8];
        let mp = money.as_mut_ptr() as usize;
        exe::cash_format_money(mp, 0x3e8, exe::cash_get_display_amount(&amount, 4), 4);
        fmt(buf, 0x9c96b8, mp); // "The board have announced dividends totalling <amount> ..."
    });
}

/// Writes the headline or the body of the stadium works news (slots: 1 the number, 2 the kind as a signed byte).
///
/// The headline by kind: 4 "Stadium purchase announced", 5 "Shock stadium sale announced", 6 "Undersoil heating
/// installed", 7 "Stadium Facilities reduced", 8 "Training facility upgraded", any other "Stadium expansion plans
/// announced". The body by kind: 1 the stadium enlarged by the number of seats, 2 the standing area for that many
/// supporters, 3 that many seats installed, 4 the purchase, 5 the sale and 6 the undersoil heating of the stadium whose
/// id is the number (its name), 7 the heating failed and not repaired, 8 the training facilities completed. No links.
/// Defect of the original: a body kind outside 1..8 formats nothing and the text is whatever its stack buffer held; the
/// copy leaves it empty.
/// Original: `FinanceTable::write_stadium_works_news_text` (0x5a0050, fin_prm.cpp (finance.CPP), thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn write_stadium_works_news_text(_this: usize, news: usize, full: u32, out: usize) {
    let fmt = news_text_format();
    finance_news_text(out, |buf| {
        if full == 0 {
            let line = match exe::newsitem_get_slot(news, 2) as u8 as i8 {
                4 => 0x9c9b9c, // "Stadium purchase announced"
                5 => 0x9c9bb8, // "Shock stadium sale announced"
                6 => 0x9c9b80, // "Undersoil heating installed"
                7 => 0x9c9bd8, // "Stadium Facilities reduced"
                8 => 0x9c9b64, // "Training facility upgraded"
                _ => 0x9c9b40, // "Stadium expansion plans announced"
            };
            fmt(buf, line);
            return;
        }
        let number = exe::newsitem_get_slot(news, 1);
        let kind = exe::newsitem_get_slot(news, 2) as u8 as i8;
        match kind {
            1 => fmt(buf, 0x9c987c, number), // enlarge the stadium by <n> seats
            2 => fmt(buf, 0x9c9800, number), // the standing area for <n> more supporters
            3 => fmt(buf, 0x9c97ac, number), // install <n> seats
            4 | 5 | 6 => {
                covered!("cx10_8 stadium works body with the stadium");
                let (name, g) = stadium_name(number);
                let line = match kind {
                    4 => 0x9c98cc, // the purchase
                    5 => 0x9c9958, // the sale
                    _ => 0x9c9a00, // the undersoil heating
                };
                fmt(buf, line, g, g, name)
            }
            7 => fmt(buf, 0x9c9ac8), // the heating failed
            8 => fmt(buf, 0x9c9740), // the training facilities completed
            _ => 0,
        };
    });
}

/// Writes the headline or the body of the club relocation news (slots: 0 the club id, 1 read and unused, 2 the stadium
/// id).
///
/// The headline: "Club relocation plans completed". The body: the club's board (long name) announces the move to its
/// new stadium (name). No links.
/// Original: `FinanceTable::write_club_relocation_news_text` (0x5a0230, fin_prm.cpp (finance.CPP), thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn write_club_relocation_news_text(_this: usize, news: usize, full: u32, out: usize) {
    let fmt = news_text_format();
    finance_news_text(out, |buf| {
        if full == 0 {
            fmt(buf, 0x9c9cf0); // "Club relocation plans completed"
            return;
        }
        let club_id = exe::newsitem_get_slot(news, 0);
        exe::newsitem_get_slot(news, 1);
        let stadium_id = exe::newsitem_get_slot(news, 2);
        let (sname, sg) = stadium_name(stadium_id);
        let (cname, cg) = club_long_name_by_id(club_id);
        fmt(buf, 0x9c9bf4, cg, cg, sg, sg, cname, sname); // the club's move to its new stadium
    });
}

pub(crate) unsafe extern "thiscall" fn compare_write_dividend_news_text(this: usize, news: usize, full: u32, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_WRITE_DIVIDEND_NEWS_TEXT);
    compare_text_writer(out, || o(this, news, full, out), |t| write_dividend_news_text(this, news, full, t),
        || format!("write_dividend_news_text(news {:#x}, full {})", news, full));
}

pub(crate) unsafe extern "thiscall" fn compare_write_stadium_works_news_text(this: usize, news: usize, full: u32, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_WRITE_STADIUM_WORKS_NEWS_TEXT);
    compare_text_writer(out, || o(this, news, full, out), |t| write_stadium_works_news_text(this, news, full, t),
        || format!("write_stadium_works_news_text(news {:#x}, full {})", news, full));
}

pub(crate) unsafe extern "thiscall" fn compare_write_club_relocation_news_text(this: usize, news: usize, full: u32, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_WRITE_CLUB_RELOCATION_NEWS_TEXT);
    compare_text_writer(out, || o(this, news, full, out), |t| write_club_relocation_news_text(this, news, full, t),
        || format!("write_club_relocation_news_text(news {:#x}, full {})", news, full));
}

/// Writes the headline or the body of the news that the club's bankers are satisfied (slot 0 the club id).
///
/// The headline: "Receivers appeased". The body: the club's bankers (long name) let it refuse and negotiate transfer
/// offers again. No links.
/// Original: `FinanceTable::write_receivers_appeased_news_text` (0x5a0380, fin_prm.cpp (finance.CPP), thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn write_receivers_appeased_news_text(_this: usize, news: usize, full: u32, out: usize) {
    let fmt = news_text_format();
    finance_news_text(out, |buf| {
        if full == 0 {
            fmt(buf, 0x9c9da0); // "Receivers appeased"
            return;
        }
        let (name, g) = club_long_name_by_id(exe::newsitem_get_slot(news, 0));
        fmt(buf, 0x9c9d10, g, g, name); // the bankers let the club refuse offers again
    });
}

/// Writes the headline or the body of the news that the board plans to enlarge or redevelop the ground to enter a
/// competition (slots: 1 the club competition id, 2 the kind as a signed byte).
///
/// The headline: "Stadium expansion plans announced". The body: kind 0, plans to redevelop the stadium; 1, to enlarge
/// it; both to allow entry into the competition (long name and gender from the club competition table
/// `G_CLUB_COMP_TABLE`, 0x6b bytes a record). No links.
/// Defect of the original: a kind other than 0 or 1 formats nothing and the text is whatever its stack buffer held; the
/// copy leaves it empty.
/// Original: `FinanceTable::write_ground_upgrade_plans_news_text` (0x5a04c0, fin_prm.cpp (finance.CPP), thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn write_ground_upgrade_plans_news_text(_this: usize, news: usize, full: u32, out: usize) {
    let fmt = news_text_format();
    finance_news_text(out, |buf| {
        if full == 0 {
            fmt(buf, 0x9c9b40); // "Stadium expansion plans announced"
            return;
        }
        let comp_id = exe::newsitem_get_slot(news, 1);
        let kind = exe::newsitem_get_slot(news, 2) as u8 as i8;
        let comp = read_usize(G_CLUB_COMP_TABLE).wrapping_add((comp_id as i32 as isize as usize).wrapping_mul(0x6b)); // the club competition record size
        let (name, g) = (comp + competition::NAME, read_u8(comp + competition::GENDER_NAME) as i8 as i32 as u32);
        match kind {
            0 => fmt(buf, 0x9c9db4, g, g, name), // redevelop the stadium to enter <comp>
            1 => fmt(buf, 0x9c9e34, g, g, name), // enlarge the stadium to enter <comp>
            _ => 0,
        };
    });
}

pub(crate) unsafe extern "thiscall" fn compare_write_receivers_appeased_news_text(this: usize, news: usize, full: u32, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_WRITE_RECEIVERS_APPEASED_NEWS_TEXT);
    compare_text_writer(out, || o(this, news, full, out), |t| write_receivers_appeased_news_text(this, news, full, t),
        || format!("write_receivers_appeased_news_text(news {:#x}, full {})", news, full));
}

pub(crate) unsafe extern "thiscall" fn compare_write_ground_upgrade_plans_news_text(this: usize, news: usize, full: u32, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_WRITE_GROUND_UPGRADE_PLANS_NEWS_TEXT);
    compare_text_writer(out, || o(this, news, full, out), |t| write_ground_upgrade_plans_news_text(this, news, full, t),
        || format!("write_ground_upgrade_plans_news_text(news {:#x}, full {})", news, full));
}

/// Writes the headline or the body of the board's finance news (slots: 0 the club id, 1 the first amount, 2 the second
/// amount, 3 the kind).
///
/// The headline by the kind: 1 "Transfer funds made available", 2 "New Board take control of" the club (short name,
/// with its link), 3 and 4 the first amount and "Cash Injection", 5 "Share issue announced", 6 "New sponsorship deal
/// announced", 7 the club (short name, link) "become a PLC". The body, with the two amounts as money (flag 4): kind 1,
/// a second amount above the club's reputation² × 0.025 (truncated) reads, above 50000, both amounts and else the
/// first; at or below it, a negative or a not negative wording with the first; kind 2, the new board of the club (long
/// name, link), with the second amount when it is above 50000 and above that limit, else with the first when it is
/// above 50000, else alone; kinds 3 to 6 one wording each with the first amount; kind 7 the club becoming a PLC (long
/// name, link).
/// Defect of the original: a kind outside 1 to 7 formats nothing and the text is whatever its stack buffer held (the
/// kinds the game posts are 1 to 7); the copy leaves it empty.
/// Original: `FinanceTable::write_finance_boost_news_text` (0x59f3e0, fin_prm.cpp (finance.CPP), thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn write_finance_boost_news_text(_this: usize, news: usize, full: u32, out: usize) {
    let fmt = news_text_format();
    let mut text = [0u8; FINANCE_TEXT_SIZE];
    let buf = text.as_mut_ptr() as usize;
    if full == 0 {
        let id = exe::newsitem_get_slot(news, 0);
        let first = exe::newsitem_get_slot(news, 1);
        let kind = exe::newsitem_get_slot(news, 3);
        let club = club_at(id as i32 as isize);
        let short = club.addr() + club::SHORT_NAME;
        let g = club.short_gender_name() as i8 as i32 as u32;
        match kind {
            1 => { fmt(buf, 0x9c8f98); } // "Transfer funds made available"
            2 => {
                fmt(buf, 0x9c8f60, g, g, short); // "New Board take control of {}<%s - Club (eg. Everton)>{}"
                exe::text_add_link(out, short as *const u8, 0x7d5, club);
            }
            3 | 4 => {
                let mut money = [0u8; 1000];
                finance_news_money(first, &mut money);
                fmt(buf, 0x9c8f00, money.as_ptr()); // "<%s - Cash Amount (eg. $2 million)> Cash Injection"
            }
            5 => { fmt(buf, 0x9c8fb8); } // "Share issue announced"
            6 => { fmt(buf, 0x9c8fd0); } // "New sponsorship deal announced"
            7 => {
                fmt(buf, 0x9c8f34, g, g, short); // "{}<%s - Club (eg. Everton)>{} become a PLC"
                exe::text_add_link(out, short as *const u8, 0x7d5, club);
            }
            _ => {}
        }
    } else {
        let id = exe::newsitem_get_slot(news, 0);
        let first = exe::newsitem_get_slot(news, 1);
        let second = exe::newsitem_get_slot(news, 2) as i32;
        let kind = exe::newsitem_get_slot(news, 3);
        let (mut a, mut b) = ([0u8; 1000], [0u8; 1000]);
        finance_news_money(first, &mut a);
        finance_news_money(second as u32, &mut b);
        let (a, b) = (a.as_ptr() as usize, b.as_ptr() as usize);
        let club = club_at(id as i32 as isize);
        let rep = club.reputation() as f64;
        let limit = || ftol(rep * rep * read_f64(rdata::F64_0_025));
        let (name, g) = club_long_name_by_id(id);
        match kind {
            1 => {
                if second > limit() {
                    if second > 50000 {
                        fmt(buf, 0x9c8ca4, a, b); // injected, now <b> available
                    } else {
                        fmt(buf, 0x9c8c10, a); // injected, only a very small amount
                    }
                } else if second < 0 {
                    fmt(buf, 0x9c8b78, a); // injected into the accounts, still in debt
                } else {
                    fmt(buf, 0x9c8ac8, a); // injected into the club, very little left
                }
            }
            2 => {
                if second > 50000 && second > limit() {
                    covered!("sbA_3 new board with funds");
                    fmt(buf, 0x9c8a00, g, g, name, b); // new board, debts cleared, <b> available
                } else if first as i32 > 50000 {
                    fmt(buf, 0x9c8934, g, g, name, a); // new board with <a>
                } else {
                    fmt(buf, 0x9c8878, g, g, name); // new board, a financial package agreed
                }
                exe::text_add_link(out, name as *const u8, 0x7d5, club);
            }
            3 => { fmt(buf, 0x9c8d90, a); } // the board paid <a> of the debts
            4 => { fmt(buf, 0x9c8d2c, a); } // injected for the running costs
            5 => { fmt(buf, 0x9c8e08, a); } // <a> from new shares
            6 => { fmt(buf, 0x9c8e7c, a); } // a new sponsorship deal of <a>
            7 => {
                fmt(buf, 0x9c87d0, g, g, name); // the club became a PLC
                exe::text_add_link(out, name as *const u8, 0x7d5, club);
            }
            _ => {}
        }
    }
    exe::text_set_string(out, buf as *const u8);
}

pub(crate) unsafe extern "thiscall" fn compare_write_finance_boost_news_text(this: usize, news: usize, full: u32, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_WRITE_FINANCE_BOOST_NEWS_TEXT);
    compare_text_writer(out, || o(this, news, full, out), |t| write_finance_boost_news_text(this, news, full, t),
        || format!("write_finance_boost_news_text(news {:#x}, full {})", news, full));
}

/// A local news item of `kind` (`exe::new_newsitem` with 0) with the club id in data slot 0, as the finance news
/// posters build it; the 0xe0-byte frame of the original's local NewsItem.
pub(crate) unsafe fn finance_news_item(n: &mut [u8; 0xe0], kind: u32, club_id: u32) -> usize {
    let p = n.as_mut_ptr() as usize;
    exe::new_newsitem(p, kind, 0);
    exe::newsitem_set_slot(p, 0, club_id);
    p
}

/// Runs `write` on a zeroed local text buffer of the finance news writers and gives it to Text `out`
/// (`exe::text_set_string`). A line the original never formats leaves its stack buffer as it was; the copy leaves it
/// empty (see each writer's defect).
pub(crate) unsafe fn finance_news_text(out: usize, write: impl FnOnce(usize)) {
    let mut text = [0u8; FINANCE_TEXT_SIZE];
    let tp = text.as_mut_ptr() as usize;
    write(tp);
    exe::text_set_string(out, tp as *const u8);
}

/// A cash amount as the finance news show it: `Cash::get_display_amount` with flag 4 and `cash_format_money` into a
/// 1000-byte buffer.
pub(crate) unsafe fn finance_news_money(amount: u32, buf: &mut [u8; 1000]) {
    let cash = [amount];
    exe::cash_format_money(buf.as_mut_ptr() as usize, 1000, exe::cash_get_display_amount(cash.as_ptr(), 4), 4);
}

/// The size of the local text buffer of the finance news text writers (`_chkstk` 0x1388).
pub(crate) const FINANCE_TEXT_SIZE: usize = 0x1388;

/// Rule: at the Finnish turnover, the play-off winners and the four clubs kept by the Ykkönen go into the Ykkönen, and
/// the Ykkönen's relegated clubs (its North group table and its South group stage) go down to the Kakkonen North.
///
/// The Ykkönen (`G_COMP_OBJECT_TABLE` by `KEY_CLUB_COMP_FINNISH_FIRST_DIVISION`): each team of its play-off cup (stage
/// slot 2, `Cup::team_table`, 6-byte entries, 16-bit index up to `.team_count()`) whose outcome byte (+5) is 1 and whose
/// division (`club::DIVISION`, not checked for null) is not the Ykkönen's record (`league::COMPETITION`) is moved there
/// (League::move_club_to_division `exe::league_move_club_to_division`(this, club, record, 1), thiscall, ret 0xc). Then,
/// for the Ykkönen's own table and for its stage 0, each row with `league_table_row::STATUS` 3 goes down
/// (League::relegate_club_to_division `exe::league_relegate_club_to_division`(this, club, the record of
/// `KEY_CLUB_COMP_FINNISH_SECOND_DIVISION_NORTH`, 1)). Last, the four clubs whose indices are at
/// `FIN_FIRST_KEPT_CLUBS` are moved to the Ykkönen's record (without checking where they are).
/// Original: `FinPrm::refresh_first_division_clubs` (0x595f00, fin_prm.cpp, thiscall: ecx = the Veikkausliiga, ret 0).
pub(crate) unsafe extern "thiscall" fn fin_prm_refresh_first_division_clubs(this: usize) {
    let first = League(comp_by_global(KEY_CLUB_COMP_FINNISH_FIRST_DIVISION));
    let play_off = Cup(read_usize(first.stages() + 8));
    let mut k: i16 = 0;
    while k < play_off.team_count() {
        let entry = play_off.team_table() + 6 * k as usize;
        let club = read_usize(entry);
        if read_u8(entry + 5) == 1 && read_usize(club + club::DIVISION) != first.competition().addr() {
            covered!("sbE_1 finnish play-off winner up");
            exe::league_move_club_to_division(this, club, first.competition(), 1);
        }
        k += 1;
    }
    for group in [-1i8, 0] {
        let g = if group == -1 { first } else { League(read_usize(first.stages() + 4 * group as usize)) };
        let mut k: i16 = 0;
        while k < g.club_count() {
            let row = LeagueTableRow(g.table() + k as usize * league_table_row::SIZE);
            if row.status() == 3 { // sbE_1: the Ykkonen's relegated clubs
                exe::league_relegate_club_to_division(this, row.club() as usize, comp_record_of(KEY_CLUB_COMP_FINNISH_SECOND_DIVISION_NORTH), 1);
            }
            k += 1;
        }
    }
    for i in 0..4 {
        let club = club_at(read_i32(first.addr() + FIN_FIRST_KEPT_CLUBS + 4 * i) as isize);
        exe::league_move_club_to_division(this, club, comp_record_of(KEY_CLUB_COMP_FINNISH_FIRST_DIVISION), 1);
    }
}

/// Comparer for `fin_prm_refresh_first_division_clubs`: only the original runs (it moves clubs between divisions);
/// afterwards the four kept clubs must be in the Ykkönen.
pub(crate) unsafe extern "thiscall" fn compare_fin_prm_refresh_first_division_clubs(this: usize) {
    original_fn::<unsafe extern "thiscall" fn(usize)>(IDX_FIN_PRM_REFRESH_FIRST_DIVISION_CLUBS)(this);
    let first = League(comp_by_global(KEY_CLUB_COMP_FINNISH_FIRST_DIVISION));
    let wrong: Vec<usize> = (0..4).map(|i| club_at(read_i32(first.addr() + FIN_FIRST_KEPT_CLUBS + 4 * i) as isize))
        .filter(|c| c.division().addr() != comp_record_of(KEY_CLUB_COMP_FINNISH_FIRST_DIVISION)).map(|c| c.addr()).collect();
    SCOREBOARD.record(wrong.is_empty(), || format!("fin_prm_refresh_first_division_clubs({:#x}): kept clubs outside the Ykkonen {:x?}", this, wrong));
}

/// Rule: the Ykkönen's clubs are split into its two groups by latitude: sorted from south to north, the first ten go
/// to the South group and the rest to the North group.
///
/// `finnish_first_division_clubs` (up to 20) sorted by `exe::crt_qsort`(list, n, 4, 0x53fd40) (cdecl; 0x53fd40 is the
/// comparer of the clubs' city latitude [inference: from the map's purpose]); then each club's `club::RESERVE_DIVISION`
/// (here the regional group) is the record of `KEY_CLUB_COMP_FINNISH_FIRST_DIVISION_SOUTH` for the first ten (16-bit
/// index) and of `KEY_CLUB_COMP_FINNISH_FIRST_DIVISION_NORTH` for the others. The object it is called on is not read.
/// Original: `FinPrm::assign_first_division_groups` (0x596050, fin_prm.cpp, thiscall, ret 0).
pub(crate) unsafe extern "thiscall" fn fin_prm_assign_first_division_groups(_this: usize) {
    let north = comp_record_of(KEY_CLUB_COMP_FINNISH_FIRST_DIVISION_NORTH);
    let south = comp_record_of(KEY_CLUB_COMP_FINNISH_FIRST_DIVISION_SOUTH);
    let mut list = finnish_first_division_clubs();
    exe::crt_qsort(list.as_mut_ptr() as usize, list.len() as u32, 4, 0x53fd40usize);
    covered!("sbE_1 finnish groups by latitude");
    for (k, &club) in list.iter().enumerate() {
        let group = if k < 10 { south } else { north }; // sbE_1: the ten southernmost
        write_usize(club + club::RESERVE_DIVISION, group);
    }
}

/// Comparer for `fin_prm_assign_first_division_groups`: side by side on the reserve division of the Ykkönen's clubs
/// (the sort only reads, so both run).
pub(crate) unsafe extern "thiscall" fn compare_fin_prm_assign_first_division_groups(this: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize)>(IDX_FIN_PRM_ASSIGN_FIRST_DIVISION_GROUPS);
    let regions: Vec<(usize, usize)> = finnish_first_division_clubs().iter().map(|&c| (c + club::RESERVE_DIVISION, 4)).collect();
    let (_, _, same, mo, mr) = crate::comparison::side_by_side(&regions, || o(this), || fin_prm_assign_first_division_groups(this));
    SCOREBOARD.record(same, || format!("fin_prm_assign_first_division_groups: original={:x?} rust={:x?}", mo, mr));
}

/// Rule: Finnish promotion and relegation: the final positions of the Veikkausliiga, the Ykkönen and the Ykkönen's
/// stage 0 recorded, and the marked clubs swapped between the Veikkausliiga and each of the two.
///
/// Virtual `league_vtable::RECORD_FINAL_POSITIONS` on the objects of `KEY_CLUB_COMP_FINNISH_PREMIER_DIVISION` and
/// `KEY_CLUB_COMP_FINNISH_FIRST_DIVISION` and on the Ykkönen's stage 0; League::promote_and_relegate
/// (`exe::league_promote_and_relegate`(this, above, below, 1, 1, −1, −1), thiscall, ret 0x18) Veikkausliiga / Ykkönen
/// and Veikkausliiga / Ykkönen stage 0, whose eax is returned. The argument is not read.
/// Original: `FinPrm::process_promotion_relegation_chain` (0x596110, fin_prm.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn fin_prm_process_promotion_relegation_chain(this: usize, _pairs: u32) -> u32 {
    let premier = || comp_by_global(KEY_CLUB_COMP_FINNISH_PREMIER_DIVISION);
    let first = || comp_by_global(KEY_CLUB_COMP_FINNISH_FIRST_DIVISION);
    bra_nat_first_call_virtual_no_args(premier(), league_vtable::RECORD_FINAL_POSITIONS);
    bra_nat_first_call_virtual_no_args(first(), league_vtable::RECORD_FINAL_POSITIONS);
    bra_nat_first_call_virtual_no_args(read_usize(League(first()).stages()), league_vtable::RECORD_FINAL_POSITIONS);
    covered!("sbE_1 finnish promotion and relegation");
    exe::league_promote_and_relegate(this, premier(), first(), 1, 1, -1, -1); // sbE_1: the Veikkausliiga and the Ykkonen
    exe::league_promote_and_relegate(this, premier(), read_usize(League(first()).stages()), 1, 1, -1, -1)
}

/// Comparer for `fin_prm_process_promotion_relegation_chain`: only the original runs (it moves clubs between divisions).
pub(crate) unsafe extern "thiscall" fn compare_fin_prm_process_promotion_relegation_chain(this: usize, pairs: u32) -> u32 {
    original_fn::<unsafe extern "thiscall" fn(usize, u32) -> u32>(IDX_FIN_PRM_PROCESS_PROMOTION_RELEGATION_CHAIN)(this, pairs)
}

/// Rule: the Finnish Premier Division (Veikkausliiga) at career creation: the Finnish league discipline rule and, with
/// no saved state, the clubs of the Ykkönen's North and South groups gathered into the Ykkönen (their group kept as the
/// reserve division), then the rules, the table, the fixtures, the order, the statistics and the predicted positions.
///
/// `open_nation_division` with `FIN_PRM_DIVISION`; loaded: done. Otherwise `move_group_clubs_to_division` of
/// `KEY_CLUB_COMP_FINNISH_FIRST_DIVISION_NORTH` and `_SOUTH` into `KEY_CLUB_COMP_FINNISH_FIRST_DIVISION`,
/// `build_new_nation_division` and, when it went through, League::set_predicted_positions
/// (`exe::league_set_predicted_positions`). Returns this.
/// Original: `FinPrm::FinPrm` (0x595170, fin_prm.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn construct_fin_prm(this: usize, year: u32, record: usize) -> usize {
    let l = League(this);
    if open_nation_division(l, year, record, &FIN_PRM_DIVISION, || {}) {
        return this;
    }
    covered!("sbE_2 new veikkausliiga");
    move_group_clubs_to_division(&[KEY_CLUB_COMP_FINNISH_FIRST_DIVISION_NORTH, KEY_CLUB_COMP_FINNISH_FIRST_DIVISION_SOUTH], KEY_CLUB_COMP_FINNISH_FIRST_DIVISION); // sbE_2: the Ykkonen groups gathered
    if build_new_nation_division(l, &FIN_PRM_DIVISION) {
        exe::league_set_predicted_positions(l);
    }
    this
}

/// Comparer for `construct_fin_prm`: only the original runs (`compare_nation_division_ctor`); afterwards, in a new
/// league, no club may still be in the Ykkönen's North or South group.
pub(crate) unsafe extern "thiscall" fn compare_construct_fin_prm(this: usize, year: u32, record: usize) -> usize {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, u32, usize) -> usize>(IDX_CONSTRUCT_FIN_PRM);
    let loaded = league_will_load_saved_state(record);
    let r = compare_nation_division_ctor("construct_fin_prm", League(this), year, record, &FIN_PRM_DIVISION, || o(this, year, record));
    if !loaded {
        let groups = [read_u32(KEY_CLUB_COMP_FINNISH_FIRST_DIVISION_NORTH), read_u32(KEY_CLUB_COMP_FINNISH_FIRST_DIVISION_SOUTH)];
        let left = (0..injury_club_count_without_nations()).map(|i| club_at(i as isize)).filter(|c| !c.division().is_null() && groups.contains(&read_u32(c.division().addr()))).count();
        SCOREBOARD.record(left == 0, || format!("construct_fin_prm({:#x}): {} clubs left in the Ykkonen groups", this, left));
    }
    r
}

/// The Ykkönen clubs in database order (16-bit index up to `G_CLUB_COUNT`, at most 20): those whose division
/// (`club::DIVISION`) has the id of `KEY_CLUB_COMP_FINNISH_FIRST_DIVISION`.
pub(crate) unsafe fn finnish_first_division_clubs() -> Vec<usize> {
    let mut v = Vec::new();
    let mut i: i16 = 0;
    while (i as i32) < read_i32(G_CLUB_COUNT) && v.len() < 0x14 {
        let c = club_at(i as isize);
        let d = c.division().addr();
        if d != 0 && read_u32(d) == read_u32(KEY_CLUB_COMP_FINNISH_FIRST_DIVISION) {
            v.push(c.addr());
        }
        i = i.wrapping_add(1);
    }
    v
}

/// The fixed start of a nation division's constructor: League::League (`exe::new_league`, thiscall, ret 0), the
/// competition record (`league::COMPETITION`), the vtable, the year (`league::YEAR`, word), the discipline rule and the
/// class's own fields (`before_load`); then the saved state (League::load_from_temp_file
/// `exe::league_load_from_temp_file`(this, 1), thiscall, ret 4). Returns true when it loaded.
pub(crate) unsafe fn open_nation_division(this: League, year: u32, record: usize, p: &NationDivision, before_load: impl FnOnce()) -> bool {
    exe::new_league(this);
    write_usize(this.addr() + league::COMPETITION, record);
    write_usize(this.addr(), p.vtable);
    this.set_year(year as u16 as i16);
    this.set_discipline_rule(p.discipline);
    before_load();
    exe::league_load_from_temp_file(this, 1) != 0
}

/// The new league of a nation division's constructor: the stage index 0xff, the current stage −1, the stage count and
/// the stage vector (`exe::crt_malloc` of 4 per stage, unchecked; 0 without stages); then the rules, the table (direct
/// calls, thiscall, ret 0), the fixtures (`exe::league_create_fixtures`), the order (`exe::league_sort_table`(this, 0))
/// and the statistics (operator new of 0x5ce, `exe::new_comp_stats`) into `league::COMP_STATS`; the first step that
/// fails shows the box of its line and gives false. The same steps as `construct_nation_division`, for the
/// constructors that do something else between the load and these steps or after them.
pub(crate) unsafe fn build_new_nation_division(this: League, p: &NationDivision) -> bool {
    let set_up_rules: unsafe extern "thiscall" fn(usize) -> u32 = core::mem::transmute(p.set_up_rules);
    let create_table: unsafe extern "thiscall" fn(usize) -> u32 = core::mem::transmute(p.create_table);
    this.set_stage_index(stage_index::MAIN);
    this.set_current_stage(0xffff_ffff);
    this.set_stage_count(p.stages as usize);
    this.set_stages(if p.stages != 0 { exe::crt_malloc(p.stages * 4) } else { 0 });
    let step = |done: bool, k: usize| {
        if !done {
            show_error_at(p.source_file, p.box_lines[k]);
        }
        done
    };
    if !step(set_up_rules(this.addr()) != 0, 0) || !step(create_table(this.addr()) != 0, 1)
        || !step(exe::league_create_fixtures(this) != 0, 2) || !step(exe::league_sort_table(this, 0) != 0, 3) {
        return false;
    }
    let e = exe::crt_operator_new(0x5ce);
    let s = if e != 0 { exe::new_comp_stats(e, this) } else { 0 };
    this.set_comp_stats(s);
    if s == 0 {
        show_error_at(p.source_file, p.box_lines[4]);
        return false;
    }
    true
}

/// Moves into the division of key `target` every club (index up to `injury_club_count_without_nations`, read again at
/// each step) whose division (`club::DIVISION`) has the id of one of the `groups` keys: its old division is kept as its
/// reserve division (`club::RESERVE_DIVISION`) and the target's competition record becomes its division.
pub(crate) unsafe fn move_group_clubs_to_division(groups: &[usize], target: usize) {
    let mut i = 0i32;
    while i < injury_club_count_without_nations() {
        let c = club_at(i as isize);
        let d = c.division();
        if !d.is_null() && groups.iter().any(|&g| read_u32(d.addr()) == read_u32(g)) {
            c.set_reserve_division(d);
            c.set_division(Competition(comp_record_of(target)));
        }
        i += 1;
    }
}

/// The Ykkönen field holding the indices of four clubs (four dwords) [inference: the four clubs the Ykkönen's
/// create_play_off_stages (0x594080) keeps for the Premier Division].
pub(crate) const FIN_FIRST_KEPT_CLUBS: usize = 0xee;

/// The Finnish Premier Division (Veikkausliiga) as a nation division: no bench written, the Finnish league discipline
/// rule, no stages; FinPrm::set_up_rules and FinPrm::create_table; fin_prm.cpp (0x9c8254) with the boxes of the rules,
/// the table, the fixtures, the order and the statistics.
pub(crate) const FIN_PRM_DIVISION: NationDivision = NationDivision {
    vtable: 0x96a4c0,
    bench: None,
    discipline: discipline_rule::FINLAND_LEAGUE,
    stages: 0,
    set_up_rules: 0x595c90,
    create_table: 0x595b70,
    source_file: 0x9c8254,
    box_lines: [0x59, 0x60, 0x67, 0x70, 0x77],
};

/// Stores a club's three progress codes in its statistics entry (`store_club_progress`), the worst code 11 becoming 12;
/// the current and best codes stay.
///
/// `set_club_progress(club, stage, current, best, worst)` (virtual `comp_vtable::SET_CLUB_PROGRESS`, ret 0x14), the
/// codes are bytes; the stage is not read.
/// Original: `FinPrm::set_club_progress` (0x596020, fin_prm.cpp, thiscall, ret 0x14).
pub(crate) unsafe extern "thiscall" fn fin_prm_set_club_progress(this: usize, club: usize, _stage: u32, current: u32, best: u32, worst: u32) {
    let mut worst = worst as u8;
    if worst == 0xb {
        covered!("cx10_11 finnish worst code 11");
        worst = 0xc;
    }
    store_club_progress(this, club, current as u8, best as u8, worst);
}

pub(crate) unsafe extern "thiscall" fn compare_fin_prm_set_club_progress(this: usize, club: usize, stage: u32, current: u32, best: u32, worst: u32) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, u32, u32, u32)>(IDX_FIN_PRM_SET_CLUB_PROGRESS);
    compare_club_progress("fin_prm_set_club_progress", this, club, stage, || o(this, club, stage, current, best, worst),
        || fin_prm_set_club_progress(this, club, stage, current, best, worst));
}
