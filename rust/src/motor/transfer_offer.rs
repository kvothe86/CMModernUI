use super::*;

/// whether the transfer offer is closed (by its state and, in state 0xf, by its phase)
/// Original: `transfer_offer_closed` (0x8d0d90, transfer_offer.cpp, stdcall).
pub(crate) unsafe extern "system" fn transfer_offer_closed(o: usize) -> u32 {
    let o = Offer(o);
    match o.status() {
        2 | 3 | 4 | 0x10 | 0x14 => 1,
        0xf => (o.response_round() >= 3) as u32,
        _ => 0,
    }
}

/// Resets an offer record for a loan of `staff` to `club`.
///
/// `TRANSFER_OFFER::init_loan_offer(staff, club)`. Without the person or the club, the game's error box (line 0x485)
/// and nothing more. Otherwise: not known to the player (`offer::PLAYER_AWARE` 0), no exchange list, job 11
/// (`offer::JOB_TYPE`), the buyer's id (`offer::BUYER_CLUB_ID`) and the person's (`offer::TARGET_STAFF_ID`), no fee,
/// the clauses empty with 10 games (`offer::APPEARANCE_GAMES`, `offer::INTERNATIONAL_GAMES`), serial and negotiation
/// −1, no sell-on or instalments, status 0, no terms, response round or pre-contract, a loan (`offer::OFFER_TYPE` 1),
/// the completion timing's low nibble cleared (+0 and the high nibble kept).
/// Original: `TRANSFER_OFFER::init_loan_offer` (0x8e7810, transfer_offer.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn init_loan_offer(this: usize, staff: usize, club: usize) {
    if staff == 0 || club == 0 {
        show_error_at(record_utils_consts::TRANSFER_OFFER_CPP, 0x485);
        return;
    }
    covered!("mwg_8 loan offer");
    write_u8(this + offer::PLAYER_AWARE, 0);
    write_u32(this, 0);
    write_u8(this + offer::JOB_TYPE, 0xb);
    write_usize(this + offer::EXCHANGE_PLAYERS, 0);
    write_u32(this + offer::BUYER_CLUB_ID, read_u32(club));
    write_u32(this + offer::FEE, 0);
    write_u8(this + offer::APPEARANCE_GAMES, 10); // mwg8: the appearance clause's games
    write_u8(this + offer::INTERNATIONAL_GAMES, 10);
    write_u32(this + offer::APPEARANCE_FEE, 0);
    write_i32(this + offer::NEGOTIATION_INDEX, -1);
    write_i32(this + offer::SERIAL, -1);
    write_u32(this + offer::INTERNATIONAL_FEE, 0);
    write_u8(this + offer::SELL_ON_PERCENT, 0);
    write_u8(this + offer::INSTALMENTS, 0);
    write_u8(this + offer::STATUS, 0);
    write_u8(this + offer::TERMS_STATE, 0);
    write_u8(this + offer::RESPONSE_ROUND, 0);
    write_u8(this + offer::PRE_CONTRACT, 0);
    write_u32(this + offer::TARGET_STAFF_ID, read_u32(staff));
    write_u8(this + offer::OFFER_TYPE, 1);
    write_u8(this + offer::COMPLETION_TIMING, read_u8(this + offer::COMPLETION_TIMING) & 0xf0);
}

/// Comparer for `init_loan_offer`: side by side over the offer's 0x41 bytes.
pub(crate) unsafe extern "thiscall" fn compare_init_loan_offer(this: usize, staff: usize, club: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, usize)>(IDX_INIT_LOAN_OFFER);
    let regions = [(this, offer::INSTALMENTS + 1)];
    let (_, _, equal, mo, mr) = crate::comparison::side_by_side(&regions, || o(this, staff, club), || init_loan_offer(this, staff, club));
    SCOREBOARD.record(equal, || format!("init_loan_offer(staff {:x}, club {:x}) original={:x?} rust={:x?}", staff, club, mo, mr));
}

/// Returns the default loan period of a nation's rules: from next month to the season end month of the club's nation,
/// this year if that month is still ahead of the start, otherwise next year.
///
/// `TRANSFER_RULES::get_loan_period(club, a2, start_month, start_year, end_month, end_year, player)`, the vtable slot
/// `transfer_rules_vtable::GET_LOAN_PERIOD` of the nations without their own (and called by
/// `england_rules_get_loan_period` after 19 June for players under 24), from `transfer_manager_get_loan_period`. The
/// start is today's month (`exe::date_get_month` of `G_CURRENT_DATE`) + 1 of this year (`G_CURRENT_DATE_YEAR`); past
/// December, January of the next year. The end month is the season end month of the club's nation
/// (`exe::contract_manager_season_end_month`: push club; mov ecx, `[G_CONTRACT_MANAGER]` -> thiscall, ret 4). Start
/// month below it: the end year is the start year; otherwise today's year + 1 (so a loan starting in the season end
/// month itself runs for a whole year). `a2` and `player` are not read.
/// Original: `TRANSFER_RULES::get_loan_period` (0x8e8bd0, transfer_rules.cpp, thiscall, ret 0x1c).
pub(crate) unsafe extern "thiscall" fn transfer_rules_get_loan_period(_this: usize, club: usize, _a2: u32, start_month: *mut i8, start_year: *mut i16, end_month: *mut i8, end_year: *mut i16, _player: usize) {
    *start_month = (exe::date_get_month(G_CURRENT_DATE) as i8).wrapping_add(1);
    *start_year = read_i16(G_CURRENT_DATE_YEAR);
    if *start_month > 0xb {
        *start_month = 0;
        *start_year = (*start_year).wrapping_add(1);
    }
    let end = exe::contract_manager_season_end_month(read_usize(G_CONTRACT_MANAGER), club) as i8;
    *end_month = end; // mkc1: the season end month
    covered!("mkc_1 base loan period");
    if *start_month < end {
        *end_year = *start_year;
    } else {
        *end_year = read_i16(G_CURRENT_DATE_YEAR).wrapping_add(1);
    }
}

pub(crate) unsafe extern "thiscall" fn compare_transfer_rules_get_loan_period(this: usize, club: usize, a2: u32, start_month: *mut i8, start_year: *mut i16, end_month: *mut i8, end_year: *mut i16, player: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, *mut i8, *mut i16, *mut i8, *mut i16, usize)>(IDX_TRANSFER_RULES_GET_LOAN_PERIOD);
    let regions = [(start_month as usize, 1usize), (start_year as usize, 2), (end_month as usize, 1), (end_year as usize, 2)];
    let (_, _, equal, mo, mr) = crate::comparison::side_by_side(&regions, || o(this, club, a2, start_month, start_year, end_month, end_year, player), || transfer_rules_get_loan_period(this, club, a2, start_month, start_year, end_month, end_year, player));
    SCOREBOARD.record(equal, || format!("transfer_rules_get_loan_period(rules {:#x}, club {:#x}) original={:x?} rust={:x?}", this, club, mo, mr));
}

/// Tells whether the date falls in a transfer window of the rules and gives that window: the first window (12 bytes
/// each, the table at +4, the count byte at +8) that contains the date (`exe::transfer_window_contains_date`); found:
/// the window in `out` (if given) and 1. None found: 0 when the rules have windows; rules without any window (Denmark,
/// for example) are always open: `out` = 0 and 1. The count is read again after each window.
///
/// `TRANSFER_RULES::find_open_window(date, out)`, from the nations' `can_loan_player`/`can_sign_player`/
/// `can_make_offer`/`can_end_loan` (England, Australia, Norway, Turkey, Finland, France, Ireland, Spain, Japan,
/// Portugal, Germany, Belgium, Argentina) and from `find_next_window_open_date` (each day of the next year).
/// Original: `TRANSFER_RULES::find_open_window` (0x8e8e50, transfer_rules.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn transfer_rules_find_open_window(this: usize, date: usize, out: u32) -> u32 {
    let mut k: i8 = 0;
    let mut count = read_u8(this + 8) as i8;
    while k < count {
        let window = read_usize(this + 4) + k as i32 as usize * 12;
        if exe::transfer_window_contains_date(this, date, window) != 0 {
            if out != 0 {
                write_usize(out as usize, window);
            }
            return 1;
        }
        count = read_u8(this + 8) as i8;
        k += 1;
    }
    if count != 0 {
        covered!("mkc_1 no open window");
        return 0; // mkc1: windows, none open
    }
    if out != 0 {
        write_usize(out as usize, 0);
    }
    1
}

pub(crate) unsafe extern "thiscall" fn compare_transfer_rules_find_open_window(this: usize, date: usize, out: u32) -> u32 {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32) -> u32>(IDX_TRANSFER_RULES_FIND_OPEN_WINDOW);
    let regions: Vec<(usize, usize)> = if out != 0 { vec![(out as usize, 4)] } else { Vec::new() };
    let (ro, rr, equal, mo, mr) = crate::comparison::side_by_side(&regions, || o(this, date, out), || transfer_rules_find_open_window(this, date, out));
    SCOREBOARD.record(equal && ro == rr, || format!("transfer_rules_find_open_window(rules {:#x}, date {:#x}) original={} {:x?} rust={} {:x?}", this, date, ro, mo, rr, mr));
    ro
}

/// Tells whether a date falls in a transfer window: the window's two 6-byte dates (+0 opens, +6 closes: weekday +2, day
/// +3, month `transfer_window::MONTH`) taken in the date's year (`exe::transfer_window_get_date`: push year; push out;
/// mov ecx, window date -> thiscall, ret 8). A window that wraps the new year (opening month above the closing month,
/// as England's June to March) is open from the opening to the end of the year and from the start of the year to the
/// closing: the opening before the date + 1 day (`exe::date_add_days`) or the closing after the date − 1 day
/// (`exe::date_sub_days`), both ends included. Otherwise the opening before the date + 1 and the closing after the date
/// − 1. The rules (`this`) are not read.
/// Original: `transfer_window_contains_date` (0x8e8c40, transfer_rules.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn transfer_window_contains_date(_this: usize, date: usize, window: usize) -> u32 {
    let year = read_i16(date + cm_date::YEAR) as u16 as u32;
    let (mut t1, mut t2) = ([0u8; 8], [0u8; 8]);
    let open = exe::transfer_window_get_date(window, t1.as_mut_ptr() as usize, year);
    let (od, oy) = (read_i16(open), read_i16(open + cm_date::YEAR) as u16);
    let after = exe::date_add_days(date, t2.as_mut_ptr() as usize, 1);
    let opened = window_date_before(od, oy, after);
    if read_u8(window + transfer_window::MONTH) as i8 > read_u8(window + 6 + transfer_window::MONTH) as i8 {
        if opened {
            return 1;
        }
        covered!("mkc_1 wrapped window end");
        // mkc1: the wrapped window, from the start of the year to the closing
    } else if !opened {
        return 0;
    }
    let close = exe::transfer_window_get_date(window + 6, t1.as_mut_ptr() as usize, year);
    let (cd, cy) = (read_i16(close), read_i16(close + cm_date::YEAR) as u16);
    let before = exe::date_sub_days(date, t2.as_mut_ptr() as usize, 1);
    let (bd, by) = (read_i16(before), read_i16(before + cm_date::YEAR) as u16);
    (cy > by || (cy == by && cd > bd)) as u32
}

/// True if date `(day, year)` is before the date at `b` (year compared unsigned first, then the day signed), as the
/// window and loan routines compare their 8-byte dates.
pub(crate) unsafe fn window_date_before(day: i16, year: u16, b: usize) -> bool {
    let by = read_i16(b + cm_date::YEAR) as u16;
    year < by || (year == by && day < read_i16(b))
}

/// Reads a transfer offer from the saved game: the 0x41-byte record, its rival offer list and its exchange players.
///
/// `TRANSFER_OFFER::load(stream, offers)`. The record (`exe::zread`, 0x41 bytes) and a word count; then that many offer
/// slot indices: an index below this offer's own `offer::SLOT_INDEX` names an offer already loaded (`offers[index]`,
/// whose rival list this offer shares: +0 takes that list; a missing one shows the box, line 0x99); every index also
/// goes into a new list of its own (`exe::llist_add_tail`, 4 bytes), which becomes the rival list when none was shared
/// and is otherwise emptied and freed. A count with no `offers` shows the box (line 0x7a). Then another word count and
/// that many 7-byte exchange player nodes into a new `offer::EXCHANGE_PLAYERS` list (none: 0). A short read shows the
/// box (lines 0x69, 0x70, 0x8d, 0xbe, 0xd0) and stops there.
/// Original: `TRANSFER_OFFER::load` (0x8e5790, transfer_offer.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn transfer_offer_load(this: usize, stream: usize, offers: usize) {
    let this = Offer(this);
    const FILE: usize = 0xa9e318; // transfer_offer.cpp
    if exe::zread(this, 0x41, 1, stream) != 1 {
        show_error_at(FILE, 0x69);
        return;
    }
    let mut count = 0i16;
    if exe::zread(&mut count as *mut i16 as usize, 2, 1, stream) != 1 {
        show_error_at(FILE, 0x70);
        return;
    }
    if count != 0 {
        if offers == 0 {
            show_error_at(FILE, 0x7a);
            return;
        }
        write_u32(this.addr(), 0); // the rival offer list
        let list = transfer_offer_new_list();
        let mut k = 0i16;
        while k < count {
            let mut index = 0i32;
            if exe::zread(&mut index as *mut i32 as usize, 4, 1, stream) != 1 {
                show_error_at(FILE, 0x8d);
                return;
            }
            if index < this.slot_index() as i32 { // sx21b_5: an offer loaded before shares its list
                let earlier = read_usize(offers + index as usize * 4);
                if earlier == 0 {
                    show_error_at(FILE, 0x99);
                } else {
                    covered!("sx21b_5 shared rival list");
                    write_u32(this.addr(), read_u32(earlier));
                }
            }
            exe::llist_add_tail(list, &mut index as *mut i32 as usize, 4);
            k += 1;
        }
        if read_u32(this.addr()) == 0 {
            write_usize(this.addr(), list);
        } else {
            exe::llist_clear(list);
            if list != 0 {
                exe::drop_llist(list);
                exe::crt_operator_delete(list);
            }
        }
    }
    if exe::zread(&mut count as *mut i16 as usize, 2, 1, stream) != 1 {
        show_error_at(FILE, 0xbe);
        return;
    }
    if count == 0 {
        write_u32(this.addr() + offer::EXCHANGE_PLAYERS, 0);
        return;
    }
    let list = transfer_offer_new_list();
    write_usize(this.addr() + offer::EXCHANGE_PLAYERS, list);
    let mut k = 0i16;
    while k < count {
        let mut node = [0u8; 8];
        if exe::zread(node.as_mut_ptr() as usize, 7, 1, stream) != 1 {
            show_error_at(FILE, 0xd0);
            return;
        }
        covered!("sx21b_5 exchange player loaded");
        exe::llist_add_tail(this.exchange_players().addr(), node.as_mut_ptr() as usize, 7); // sx21b_5: 7-byte nodes
        k += 1;
    }
}

/// Comparer for `transfer_offer_load`: only the original (it reads the saved game's stream and allocates); the copy
/// is proven by loading the holiday save with and without the batch.
pub(crate) unsafe extern "thiscall" fn compare_transfer_offer_load(this: usize, stream: usize, offers: usize) {
    original_fn::<unsafe extern "thiscall" fn(usize, usize, usize)>(IDX_TRANSFER_OFFER_LOAD)(this, stream, offers)
}

/// Writes a transfer offer to the saved game: the 0x41-byte record, its rival offer list and its exchange players.
///
/// `TRANSFER_OFFER::save(stream)`: the record (`exe::zwrite`, 0x41 bytes); the rival list's count (a word, 0 without
/// a list) and each of its 4-byte entries; the exchange list's count and each of its 7-byte nodes. A short write shows
/// the box (lines 0xee, 0x102, 0x110, 0x125, 0x133) and stops there.
/// Original: `TRANSFER_OFFER::save` (0x8e5b30, transfer_offer.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn transfer_offer_save(this: usize, stream: usize) {
    let this = Offer(this);
    const FILE: usize = 0xa9e318; // transfer_offer.cpp
    if exe::zwrite(this, 0x41, 1, stream) != 1 {
        show_error_at(FILE, 0xee);
        return;
    }
    for (list, size, count_line, node_line) in [(read_usize(this.addr()), 4u32, 0x102, 0x110), (this.exchange_players().addr(), 7, 0x125, 0x133)] {
        let mut count = if list != 0 { read_u16(list) } else { 0 };
        if exe::zwrite(&mut count as *mut u16 as usize, 2, 1, stream) != 1 {
            show_error_at(FILE, count_line);
            return;
        }
        if list == 0 {
            continue;
        }
        let l = Llist(list);
        l.set_cursor(l.head());
        loop {
            let d = exe::llist_get_next(l);
            if d == 0 {
                break;
            }
            covered!("sx21b_5 list entry saved");
            if exe::zwrite(d, size, 1, stream) != 1 { // sx21b_5: one entry
                show_error_at(FILE, node_line);
                return;
            }
        }
    }
}

/// Comparer for `transfer_offer_save`: only the original (it writes into the saved game's stream); the copy is proven
/// by the saved game written with and without the batch.
pub(crate) unsafe extern "thiscall" fn compare_transfer_offer_save(this: usize, stream: usize) {
    original_fn::<unsafe extern "thiscall" fn(usize, usize)>(IDX_TRANSFER_OFFER_SAVE)(this, stream)
}

/// A new empty list (`operator new(0xe)` and `LLIST::LLIST`), or 0 when the allocation fails.
pub(crate) unsafe fn transfer_offer_new_list() -> usize {
    let p = exe::crt_operator_new(0xe);
    if p != 0 { exe::new_llist(p) } else { 0 }
}

/// Builds the base transfer rules of a nation, a continent or the whole world.
///
/// `TRANSFER_RULES::TRANSFER_RULES(rule, nation, continent, _a4, _a5)`, from every country's constructor and from the
/// transfer manager's set-up. The vtable 0x970458, the rule number (+9, a byte). With a nation index (above -1): the
/// nation record (`G_NATION_TABLE` + index x `nation::SIZE`) in `transfer_rules::NATION_ID`, its continent
/// (`nation::CONTINENT`) in `transfer_rules::CONTINENT_ID` and `transfer_rules::SCOPE` 1. Otherwise, with a continent
/// index (above -1): no nation, the continent record (`G_CONTINENT_TABLE` + index x 0xc6) and scope 2. Otherwise
/// neither, scope 4. Always: the window table (+4) and `transfer_rules::SKIP_CONTRACT_TYPE_5_INELIGIBILITY` cleared,
/// `transfer_rules::FOREIGN_PLAYER_LIMIT` 50 and `transfer_rules::NON_EU_PLAYER_LIMIT` 30. The window count (+8) is left
/// for the country to set; the last two arguments are not read. Returns the object.
/// Original: `TRANSFER_RULES::TRANSFER_RULES` (0x8e84a0, transfer_offer.cpp, thiscall, ret 0x14).
pub(crate) unsafe extern "thiscall" fn construct_transfer_rules(this: usize, rule: u32, nation: i32, continent: i32, _a4: u32, _a5: u32) -> usize {
    covered!("sx21_1 base rules");
    write_u8(this + 9, rule as u8);
    write_u32(this, 0x970458); // the TRANSFER_RULES vtable
    let scope;
    if nation > -1 {
        let n = Nation(read_usize(G_NATION_TABLE).wrapping_add((nation as usize).wrapping_mul(nation::SIZE)));
        write_usize(this + transfer_rules::NATION_ID, n.addr());
        write_usize(this + transfer_rules::CONTINENT_ID, n.continent());
        scope = 1;
    } else {
        write_usize(this + transfer_rules::NATION_ID, 0);
        if continent > -1 {
            write_usize(this + transfer_rules::CONTINENT_ID, read_usize(G_CONTINENT_TABLE).wrapping_add((continent as usize).wrapping_mul(0xc6))); // the 198-byte continent record
            scope = 2;
        } else {
            write_usize(this + transfer_rules::CONTINENT_ID, 0);
            scope = 4;
        }
    }
    write_u32(this + 4, 0);
    write_u32(this + transfer_rules::SKIP_CONTRACT_TYPE_5_INELIGIBILITY, 0);
    write_u8(this + transfer_rules::SCOPE, scope);
    write_u8(this + transfer_rules::FOREIGN_PLAYER_LIMIT, 0x32); // sx21_1: 50 foreign players
    write_u8(this + transfer_rules::NON_EU_PLAYER_LIMIT, 0x1e);
    this
}

/// Comparer for `construct_transfer_rules` (`compare_transfer_rules_ctor`: the original on the object, the copy on a
/// copy of its first bytes).
pub(crate) unsafe extern "thiscall" fn compare_construct_transfer_rules(this: usize, rule: u32, nation: i32, continent: i32, a4: u32, a5: u32) -> usize {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, u32, i32, i32, u32, u32) -> usize>(IDX_CONSTRUCT_TRANSFER_RULES);
    let mut r = 0usize;
    compare_transfer_rules_ctor("construct_transfer_rules", this, || r = o(this, rule, nation, continent, a4, a5), |s| {
        construct_transfer_rules(s, rule, nation, continent, a4, a5);
    });
    r
}

/// Whether a club may sign a player: refuses a foreign player when the squad already holds the foreign limit (0x14), a
/// non-EU player in a European nation when it holds the non-EU limit (0x15), and any signing outside the windows (9).
///
/// `TRANSFER_RULES::can_sign_player(club, player, _a3, date, reason)`, the vtable slot
/// `transfer_rules_vtable::CAN_SIGN_PLAYER`. The limits are `transfer_rules::FOREIGN_PLAYER_LIMIT` and
/// `transfer_rules::NON_EU_PLAYER_LIMIT`, with two exceptions by the club: a Turkish club (`KEY_NATION_TURKEY`) outside
/// the Turkish Premier Division (`KEY_CLUB_COMP_TURKISH_PREMIER_DIVISION`, or without a division) has a foreign limit
/// of 0; a Spanish club (`KEY_NATION_SPAIN`) has a non-EU limit of 4 in the First Division, 3 in the Second and 0
/// elsewhere. A player foreign to the club's nation (`exe::database_is_staff_foreign(player, nation, 1)`), with a limit
/// other than 0xff: when the squad's foreign players reach the limit (`squad_count_reaches`), reason 0x14 and 0. In a
/// rule set whose nation (`transfer_rules::NATION_ID`) is in Europe (`KEY_CONTINENT_EUROPE`), a foreign player who is
/// not an EU national (`exe::database_is_staff_eu_national(player, club nation)`), with a non-EU limit other than
/// 0xff: when the squad's foreign non-EU players reach it, reason 0x15 and 0. Then the windows
/// (`date_in_transfer_window`): outside them, reason 9 and 0; otherwise 1. `_a3` is not read.
/// Defect of the original: the squad count asks `database_is_staff_eu_national` with nation 0 instead of the club's
/// nation, unlike the check of the player being signed.
/// Original: `TRANSFER_RULES::can_sign_player` (0x8e8560, transfer_offer.cpp, thiscall, ret 0x14).
pub(crate) unsafe extern "thiscall" fn transfer_rules_can_sign_player(this: usize, club: usize, player: usize, _a3: u32, date: usize, reason: *mut u16) -> u32 {
    let club = Club(club);
    let mut non_eu_limit = read_u8(this + transfer_rules::NON_EU_PLAYER_LIMIT) as i8;
    let mut foreign_limit = read_u8(this + transfer_rules::FOREIGN_PLAYER_LIMIT) as i8;
    let nation = read_u32(club.nation().addr());
    let division = club.division().addr();
    let in_division = |key: usize| division != 0 && read_u32(division) == read_u32(key);
    if nation == read_u32(KEY_NATION_TURKEY) && !in_division(KEY_CLUB_COMP_TURKISH_PREMIER_DIVISION) {
        foreign_limit = 0;
    } else if nation == read_u32(KEY_NATION_SPAIN) {
        non_eu_limit = if in_division(KEY_CLUB_COMP_SPANISH_FIRST_DIVISION) {
            4
        } else if in_division(KEY_CLUB_COMP_SPANISH_SECOND_DIVISION) {
            3
        } else {
            0
        };
    }
    let foreign = |p: usize| exe::database_is_staff_foreign(p, club.nation().addr(), 1) != 0;
    if on(Opt::NoForeignLimits) {
        foreign_limit = 50;
    }
    if player != 0 && foreign(player) && foreign_limit != -1 && squad_count_reaches(club, foreign_limit, foreign) {
        covered!("sx21_1 foreign limit");
        if !reason.is_null() {
            *reason = 0x14; // sx21_1: the foreign limit
        }
        return 0;
    }
    let rules_nation = Nation(read_usize(this + transfer_rules::NATION_ID));
    let continent = if !rules_nation.is_null() { rules_nation.continent() } else { 0 };
    if continent != 0 && read_u32(continent) == read_u32(KEY_CONTINENT_EUROPE) && player != 0 && foreign(player)
        && exe::database_is_staff_eu_national(player, club.nation().addr()) == 0 && non_eu_limit != -1
        && squad_count_reaches(club, non_eu_limit, |p| foreign(p) && exe::database_is_staff_eu_national(p, 0usize) == 0) {
        covered!("sx21_1 non-EU limit");
        if !reason.is_null() {
            *reason = 0x15;
        }
        return 0;
    }
    if date_in_transfer_window(this, date) {
        return 1;
    }
    covered!("sx21_1 sign outside the window");
    if !reason.is_null() {
        *reason = 9;
    }
    0
}

/// Comparer for `transfer_rules_can_sign_player`.
pub(crate) unsafe extern "thiscall" fn compare_transfer_rules_can_sign_player(this: usize, club: usize, player: usize, a3: u32, date: usize, reason: *mut u16) -> u32 {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, usize, u32, usize, *mut u16) -> u32>(IDX_TRANSFER_RULES_CAN_SIGN_PLAYER);
    compare_rule_check("transfer_rules_can_sign_player", reason, || o(this, club, player, a3, date, reason), || transfer_rules_can_sign_player(this, club, player, a3, date, reason), || format!("rules {:#x}, club {:#x}, player {:#x}", this, club, player))
}

/// Whether a club may take part in an offer: refuses when the move would leave the club with more foreign players than
/// the foreign limit (0x14), and a buying club outside the windows (9).
///
/// `TRANSFER_RULES::can_make_offer(offer, club, date, reason)`, the vtable slot `transfer_rules_vtable::CAN_MAKE_OFFER`.
/// The limit is `transfer_rules::FOREIGN_PLAYER_LIMIT`, 0 for a Turkish club (`KEY_NATION_TURKEY`) outside the Turkish
/// Premier Division. The players the move brings in, foreign to the club's nation (`exe::database_is_staff_foreign(p,
/// nation, 1)`): as the buyer (`offer.buyer_club_id()` = the club's id), the target (`offer.target_staff_id()`) counts 1,
/// and any foreign exchange player in the offer (`offer.exchange_players()`, walked with `exe::llist_get_next` from its
/// head) skips the check; as the seller, the foreign exchange players count, less 1 when the target is foreign, and
/// none skips the check. With a positive count, the squad (`club.squad()`, no id check) is counted on top of it, the
/// others starting at minus the count: as soon as the total passes the limit, reason 0x14 and 0; the scan stops when
/// the others pass 50 - limit. Then, for the buyer only, the windows (`date_in_transfer_window`): outside them,
/// reason 9 and 0; otherwise 1.
/// Original: `TRANSFER_RULES::can_make_offer` (0x8e8800, transfer_offer.cpp, thiscall, ret 0x10).
pub(crate) unsafe extern "thiscall" fn transfer_rules_can_make_offer(this: usize, offer: usize, club: usize, date: usize, reason: *mut u16) -> u32 {
    let club = Club(club);
    let offer = Offer(offer);
    let mut limit = read_u8(this + transfer_rules::FOREIGN_PLAYER_LIMIT) as i8;
    let division = club.division().addr();
    // fix (DEFEITOS_DO_ORIGINAL 0x8e8827, community luke_transfer_offer_protection_patch): the original reads the
    // club's nation (+0x53) without checking it; no nation takes the "not Turkish" branch
    if club.nation().addr() == 0 {
        fixed!("0x8e8827", "club {:#x} without a nation in can_make_offer", club.addr());
    }
    if club.nation().addr() != 0 && read_u32(club.nation().addr()) == read_u32(KEY_NATION_TURKEY) && (division == 0 || read_u32(division) != read_u32(KEY_CLUB_COMP_TURKISH_PREMIER_DIVISION)) {
        limit = 0;
    }
    let foreign = |p: usize| exe::database_is_staff_foreign(p, club.nation().addr(), 1) != 0;
    let buyer = read_usize(club.addr()) == offer.buyer_club_id();
    let list = offer.exchange_players().addr();
    // the exchange players in the offer: Some(foreign) for each, from the head
    let next = || {
        let d = exe::llist_get_next(list);
        if d == 0 { None } else { Some(foreign(staff_at(read_i32(d) as isize).addr())) }
    };
    let mut count: i8 = 0;
    let mut check = true;
    if buyer {
        if foreign(staff_at(offer.target_staff_id() as isize).addr()) {
            count = 1;
        }
        if list != 0 {
            write_u32(list + llist::CURSOR, read_u32(list + llist::HEAD));
            while let Some(f) = next() {
                if f {
                    check = false; // a foreign exchange player skips the limit
                    break;
                }
            }
        }
    } else if list == 0 {
        check = false;
    } else {
        write_u32(list + llist::CURSOR, read_u32(list + llist::HEAD));
        while let Some(f) = next() {
            if f {
                count = count.wrapping_add(1);
            }
        }
        if count == 0 {
            check = false;
        } else if foreign(staff_at(offer.target_staff_id() as isize).addr()) {
            count = count.wrapping_sub(1);
        }
    }
    if check && count > 0 {
        let mut others = count.wrapping_neg();
        for k in 0..50usize {
            let p = club.squad(k);
            if p != 0 && foreign(p) {
                count = count.wrapping_add(1);
            } else {
                others = others.wrapping_add(1);
            }
            if count > limit || others as i32 > 0x32 - limit as i32 {
                break;
            }
        }
        if count > limit {
            covered!("sx21_1 offer over the foreign limit");
            if !reason.is_null() {
                *reason = 0x14; // sx21_1: offer over the foreign limit
            }
            return 0;
        }
    }
    if read_usize(club.addr()) != offer.buyer_club_id() || date_in_transfer_window(this, date) {
        return 1;
    }
    covered!("sx21_1 offer outside the window");
    if !reason.is_null() {
        *reason = 9;
    }
    0
}

/// Comparer for `transfer_rules_can_make_offer` (the walk of the exchange list moves only its cursor, reset first).
pub(crate) unsafe extern "thiscall" fn compare_transfer_rules_can_make_offer(this: usize, offer: usize, club: usize, date: usize, reason: *mut u16) -> u32 {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, usize, usize, *mut u16) -> u32>(IDX_TRANSFER_RULES_CAN_MAKE_OFFER);
    compare_rule_check("transfer_rules_can_make_offer", reason, || o(this, offer, club, date, reason), || transfer_rules_can_make_offer(this, offer, club, date, reason), || format!("rules {:#x}, offer {:#x}, club {:#x}", this, offer, club))
}

/// Why a player may not play a match under the base rules, or 0: a contract of type 5 (3) and the loan restrictions
/// against the clubs of the match (10 and 11).
///
/// `TRANSFER_RULES::get_ineligibility_code(player, fixture)`, the vtable slot
/// `transfer_rules_vtable::GET_INELIGIBILITY_CODE`, and the base answer of the countries' own versions. Unless
/// `transfer_rules::SKIP_CONTRACT_TYPE_5_INELIGIBILITY` is set, a match that is neither reserve nor minor
/// (`exe::comp_is_reserve_or_minor_comp` on `G_RESERVE_COMP`) nor friendly (`exe::friendly_is_friendly_competition` on
/// `G_FRIENDLY`), with the fixture's `competition()`: a player whose contract (`exe::contract_manager_get_contract`)
/// has type 5 (`contract_type()` & 0x3f) gives 3. Then a player on loan (`exe::contract_manager_get_loan_contract`):
/// not in a national team's match (`exe::database_is_national_team` of the home club), and only when his current club
/// (`club_job()`) plays the match. When the loan's byte +0x1c is 0 [inference: may play in every competition], a
/// competition that is neither of the club's divisions (`division()`, `last_division()`) nor friendly nor reserve or
/// minor gives 10. When the loan's byte +0x1d is 0 [inference: may play against his own club], a match against the
/// club that owns him (the club of his contract, kept in `G_CONTRACT_LOOKUP_RESULT`) gives 11. Otherwise 0.
/// Original: `TRANSFER_RULES::get_ineligibility_code` (0x8e8a60, transfer_offer.cpp, thiscall, ret 8, al).
pub(crate) unsafe extern "thiscall" fn transfer_rules_get_ineligibility_code(this: usize, player: usize, fixture: usize) -> u32 {
    let game = Fixture(fixture);
    let comp = || game.competition().addr();
    let reserve = |c: usize| exe::comp_is_reserve_or_minor_comp(read_usize(G_RESERVE_COMP), c) != 0;
    let friendly = |c: usize| exe::friendly_is_friendly_competition(read_usize(G_FRIENDLY), c) != 0;
    let contract = || exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), player);
    if read_u32(this + transfer_rules::SKIP_CONTRACT_TYPE_5_INELIGIBILITY) == 0 && !reserve(comp()) && !friendly(comp())
        && contract() != 0 && Contract(contract()).contract_type() & 0x3f == 5 {
        covered!("sx21_2 contract type 5");
        return 3; // sx21_2: contract type 5
    }
    let lc = Contract(exe::contract_manager_get_loan_contract(read_usize(G_CONTRACT_MANAGER), player));
    if lc.is_null() || exe::database_is_national_team(game.home_club().addr()) != 0 {
        return 0;
    }
    let club = Staff(player).club_job();
    if club != game.home_club() && club != game.away_club() {
        return 0;
    }
    if lc.non_promotion_rc() == 0 { // the loan may not play in other competitions [inference]
        let c = comp();
        if c != club.division().addr() && c != club.last_division().addr() && !friendly(c) && !reserve(comp()) {
            covered!("sx21_2 loan outside the club's leagues");
            return 0xa;
        }
    }
    if lc.minimum_fee_rc() != 0 { // the loan may play against his own club [inference]
        return 0;
    }
    if game.home_club().addr() == game_club_of_contract(game_get_contract_and_store(player)).addr()
        || game.away_club().addr() == game_club_of_contract(game_get_contract_and_store(player)).addr() {
        covered!("sx21_2 loan against his own club");
        return 0xb; // sx21_2: against the owning club
    }
    0
}

/// Comparer for `transfer_rules_get_ineligibility_code`: the code (al) and `G_CONTRACT_LOOKUP_RESULT`, side by side.
pub(crate) unsafe extern "thiscall" fn compare_transfer_rules_get_ineligibility_code(this: usize, player: usize, fixture: usize) -> u32 {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, usize) -> u32>(IDX_TRANSFER_RULES_GET_INELIGIBILITY_CODE);
    let (ro, rr, equal, mo, mr) = crate::comparison::side_by_side(&[(G_CONTRACT_LOOKUP_RESULT, 4)], || o(this, player, fixture), || transfer_rules_get_ineligibility_code(this, player, fixture));
    SCOREBOARD.record(equal && ro as u8 == rr as u8, || format!("transfer_rules_get_ineligibility_code(player {:#x}, fixture {:#x}) original={} {:x?} rust={} {:x?}", player, fixture, ro as u8, mo, rr as u8, mr));
    ro
}

/// Days from today to the close of the transfer window open today, or 365 when none is open.
///
/// `TRANSFER_RULES::get_days_until_window_closes()`, from the transfer window news of the transfer manager. The first
/// window of the table (+4, count +8) that holds today (`exe::transfer_window_contains_date` with `G_CURRENT_DATE`):
/// its closing date (the second 6-byte date of the window, `exe::transfer_window_get_date`) in this year
/// (`G_CURRENT_DATE_YEAR`); when that date is after yesterday (`exe::date_sub_days` of today by 1, compared by year,
/// then by day of the year), the closing date of this year, otherwise of next year; the days from today to it
/// (`exe::date_days_since` on the closing date). Without an open window, 365 (in ax).
/// Original: `TRANSFER_RULES::get_days_until_window_closes` (0x8e8ed0, transfer_offer.cpp, thiscall, ret 0, ax).
pub(crate) unsafe extern "thiscall" fn transfer_rules_get_days_until_window_closes(this: usize) -> u32 {
    let n = read_u8(this + 8) as i8;
    let window = (0..(n.max(0) as usize)).map(|k| read_usize(this + 4) + k * 12).find(|&w| exe::transfer_window_contains_date(this, G_CURRENT_DATE, w) != 0);
    let Some(w) = window else {
        return 0x16d; // sx21_2: no window open: 365
    };
    let year = read_u16(G_CURRENT_DATE_YEAR) as u32;
    let (mut close, mut yesterday, mut target) = ([0u8; 8], [0u8; 8], [0u8; 8]);
    let c = exe::transfer_window_get_date(w + 6, close.as_mut_ptr() as usize, year);
    let (close_day, close_year) = (read_i16(c), read_u16(c + 2));
    let y = exe::date_sub_days(G_CURRENT_DATE, yesterday.as_mut_ptr() as usize, 1);
    let after = close_year > read_u16(y + 2) || (close_year == read_u16(y + 2) && close_day > read_i16(y));
    covered!("sx21_2 days to the close");
    let d = exe::transfer_window_get_date(w + 6, target.as_mut_ptr() as usize, if after { year } else { year + 1 }); // sx21_2: next year's close
    exe::date_days_since(d, read_u32(G_CURRENT_DATE), read_u32(G_CURRENT_DATE_LEAP)) as u32
}

/// Comparer for `transfer_rules_get_days_until_window_closes`: the days (ax) of both.
pub(crate) unsafe extern "thiscall" fn compare_transfer_rules_get_days_until_window_closes(this: usize) -> u32 {
    let r = original_fn::<unsafe extern "thiscall" fn(usize) -> u32>(IDX_TRANSFER_RULES_GET_DAYS_UNTIL_WINDOW_CLOSES)(this);
    let c = transfer_rules_get_days_until_window_closes(this);
    SCOREBOARD.record(r as u16 == c as u16, || format!("transfer_rules_get_days_until_window_closes(rules {:#x}) original={} rust={}", this, r as u16, c as u16));
    r
}

/// Destroys a transfer rules object: the base vtable back and the window table freed.
///
/// `TRANSFER_RULES::~TRANSFER_RULES()`: the vtable 0x970458 and, when the window table (+4) exists, `exe::crt_free` of
/// it (the pointer is left as it was).
/// Original: `TRANSFER_RULES::~TRANSFER_RULES` (0x8e8540, transfer_offer.cpp, thiscall, ret 0).
pub(crate) unsafe extern "thiscall" fn destroy_transfer_rules(this: usize) {
    covered!("sx21_2 rules destroyed");
    write_u32(this, 0x970458);
    let t = read_usize(this + 4);
    if t != 0 {
        exe::crt_free(t);
    }
}

/// Comparer for `destroy_transfer_rules`: only the original (it frees memory).
pub(crate) unsafe extern "thiscall" fn compare_destroy_transfer_rules(this: usize) {
    original_fn::<unsafe extern "thiscall" fn(usize)>(IDX_DESTROY_TRANSFER_RULES)(this)
}

/// Posts the transfer deadline news item (0xfb2) of a window to the managers the rule set covers.
///
/// `TRANSFER_RULES::post_deadline_news(window, kind, year)`, the vtable slot `transfer_rules_vtable::POST_DEADLINE_NEWS`,
/// from the transfer manager's window news. The window's date in `year` (`exe::transfer_window_get_date`); a local news
/// item 0xfb2 (`news_item_fns`) with slot 0 the rule number (+9), 1 the kind (the deadline state: 0 passed, 1 today, 2
/// in a week, 3 lifted), 2 the window number (+1 of the window), 3 the date's day of the year, 4 its year, 5 the nation
/// id (-1 without a nation). Sent to the managers of the nation's clubs (`exe::news_send_to_nation_club_managers`),
/// else of the continent (`exe::news_send_to_continent_managers`, `transfer_rules::CONTINENT_ID`), else to all
/// managers (`exe::news_send_to_all_managers`).
/// Original: `TRANSFER_RULES::post_deadline_news` (0x8e9080, transfer_offer.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn transfer_rules_post_deadline_news(this: usize, window: usize, kind: u32, year: u32) {
    covered!("sx21_3 deadline news");
    let mut date = [0u8; 8];
    exe::transfer_window_get_date(window, date.as_mut_ptr() as usize, year);
    let (build, set) = news_item_fns();
    let mut local = [0u32; 0x38]; // the local news item (0xe0 bytes)
    let n = local.as_mut_ptr() as usize;
    build(n, 0xfb2, 0);
    set(n, 0, read_u8(this + 9) as i8 as u32);
    set(n, 1, kind as u8 as i8 as u32);
    set(n, 2, read_u8(window + 1) as i8 as u32);
    set(n, 3, read_i16(date.as_ptr() as usize) as u32);
    set(n, 4, read_u16(date.as_ptr() as usize + 2) as u32);
    let nation = read_usize(this + transfer_rules::NATION_ID);
    set(n, 5, if nation != 0 { read_u32(nation) } else { u32::MAX });
    send_rules_news(this, n);
}

/// Comparer for `transfer_rules_post_deadline_news`: only the original (it posts the news).
pub(crate) unsafe extern "thiscall" fn compare_transfer_rules_post_deadline_news(this: usize, window: usize, kind: u32, year: u32) {
    original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, u32)>(IDX_TRANSFER_RULES_POST_DEADLINE_NEWS)(this, window, kind, year)
}

/// Writes the transfer deadline headline, or with `story` the story naming the nation's clubs, into a news text.
///
/// `TRANSFER_RULES::write_deadline_news_text(news, story, text)`, the vtable slot
/// `transfer_rules_vtable::WRITE_DEADLINE_NEWS_TEXT`, and the base text of the countries' own versions. The deadline
/// state is the news item's slot 1 (`exe::newsitem_get_slot`). The story (`story` set): the format for the state (0
/// 0x98a020 passed, 1 0x989f20 today, 2 0x989e70 in a week, 3 0x98a148 lifted) with the nationality adjective of the
/// nation in slot 5 (`format_with_nationality`). The headline: "Transfer deadline" (0xa9e3a0), "Transfer deadline
/// today" (0xa9e388), "Transfer deadline in one week" (0xa9e368) or "Transfer deadline lifted" (0xa9e34c). Either goes
/// from the shared buffer into the text (`exe::text_set_string`); another state writes nothing. The rule set is not
/// read.
/// Original: `TRANSFER_RULES::write_deadline_news_text` (0x8e91b0, transfer_offer.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn transfer_rules_write_deadline_news_text(_this: usize, news: usize, story: u32, text: usize) {
    let state = exe::newsitem_get_slot(news, 1) as u8;
    if story != 0 {
        let nation = exe::newsitem_get_slot(news, 5);
        let fmt = match state {
            0 => 0x98a020,
            1 => 0x989f20,
            2 => 0x989e70, // sx21_3: the story a week before
            3 => 0x98a148,
            _ => return,
        };
        covered!("sx21_3 deadline story");
        format_with_nationality(fmt, nation);
    } else {
        let fmt = match state {
            0 => 0xa9e3a0,
            1 => 0xa9e388,
            2 => 0xa9e368, // sx21_3: the headline a week before
            3 => 0xa9e34c,
            _ => return,
        };
        covered!("sx21_3 deadline headline");
        let sprintf: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_LANGLIB_SPRINTF);
        sprintf(BACKGROUND_TEXT, fmt);
    }
    exe::text_set_string(text, BACKGROUND_TEXT as *const u8);
}

/// Comparer for `transfer_rules_write_deadline_news_text` (`compare_text_writer`).
pub(crate) unsafe extern "thiscall" fn compare_transfer_rules_write_deadline_news_text(this: usize, news: usize, story: u32, text: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_TRANSFER_RULES_WRITE_DEADLINE_NEWS_TEXT);
    compare_text_writer(text, || o(this, news, story, text), |t| transfer_rules_write_deadline_news_text(this, news, story, t), || format!("transfer_rules_write_deadline_news_text(rules {:#x}, story {})", this, story));
}

/// Builds an empty transfer offer: its due date and no lists.
///
/// `TRANSFER_OFFER::TRANSFER_OFFER()`: the Date at `offer::DUE_DATE` (`exe::date_date_54a110`), then the rival offer list
/// (+0) and `offer::EXCHANGE_PLAYERS` (+4) at 0. Returns the offer.
/// Original: `TRANSFER_OFFER::TRANSFER_OFFER` (0x8e5680, transfer_offer.cpp, thiscall, ret 0).
pub(crate) unsafe extern "thiscall" fn construct_transfer_offer(this: usize) -> usize {
    let this = Offer(this);
    covered!("sx21_33 empty offer");
    exe::date_date_54a110(this.addr() + offer::DUE_DATE); // sx21_33: the due date
    write_u32(this.addr(), 0); // the rival offer list
    write_u32(this.addr() + offer::EXCHANGE_PLAYERS, 0); // sx21_33: no exchange players
    this.addr()
}

/// Comparer for `construct_transfer_offer`: side by side over the lists and the due date.
pub(crate) unsafe extern "thiscall" fn compare_construct_transfer_offer(this: usize) -> usize {
    let this = Offer(this);
    let o = original_fn::<unsafe extern "thiscall" fn(usize) -> usize>(IDX_CONSTRUCT_TRANSFER_OFFER);
    let (ro, rr, equal, mo, mr) = crate::comparison::side_by_side(&[(this.addr(), 8), (this.addr() + offer::DUE_DATE, 8)], || o(this.addr()), || construct_transfer_offer(this.addr()));
    SCOREBOARD.record(equal && ro == rr, || format!("construct_transfer_offer(offer {:#x}) original={:x?} rust={:x?}", this.addr(), mo, mr));
    ro
}

/// The sum of an offer's two clause amounts, counting only positive ones.
///
/// `TRANSFER_OFFER::get_clause_total()`: `offer.appearance_fee()` when above 0 plus `offer.international_fee()` when above
/// 0.
/// Original: `TRANSFER_OFFER::get_clause_total` (0x8e7ef0, transfer_offer.cpp, thiscall, ret 0).
pub(crate) unsafe extern "thiscall" fn transfer_offer_get_clause_total(this: usize) -> i32 {
    covered!("sx21_33 clause total");
    let o = Offer(this);
    let (a, b) = (o.appearance_fee() as i32, o.international_fee() as i32);
    (if a > 0 { a } else { 0 }) + if b > 0 { b } else { 0 } // sx21_33: only positive clauses
}

/// Comparer for `transfer_offer_get_clause_total`: the value of both.
pub(crate) unsafe extern "thiscall" fn compare_transfer_offer_get_clause_total(this: usize) -> i32 {
    let r = original_fn::<unsafe extern "thiscall" fn(usize) -> i32>(IDX_TRANSFER_OFFER_GET_CLAUSE_TOTAL)(this);
    let c = transfer_offer_get_clause_total(this);
    SCOREBOARD.record(r == c, || format!("transfer_offer_get_clause_total(offer {:#x}) original={} rust={}", this, r, c));
    r
}

/// The contract talks status of a player in an offer: the target's, or an exchange player's; 4 when he is not in it.
///
/// `TRANSFER_OFFER::get_player_talks_status(player_id)`: the target (`offer.target_staff_id()`): when the offer is
/// withdrawn (`offer.status()` 3), `offer::TERMS_STATE` becomes 4 (collapsed) first; returns `offer.terms_state()`.
/// Otherwise the exchange player with that id (`offer.exchange_players()`, walked with `exe::llist_get_next` from the
/// head): his `exchange_player::TERMS_STATE`; none: 4.
/// Original: `TRANSFER_OFFER::get_player_talks_status` (0x8e7f10, transfer_offer.cpp, thiscall, ret 4, al).
pub(crate) unsafe extern "thiscall" fn transfer_offer_get_player_talks_status(this: usize, player: u32) -> u32 {
    let o = Offer(this);
    if player as usize == o.target_staff_id() {
        if o.status() == 3 {
            covered!("sx21_33 withdrawn offer talks collapse");
            o.set_terms_state(4); // sx21_33: the talks collapse
        }
        return o.terms_state() as u32;
    }
    let list = o.exchange_players().addr();
    if list != 0 {
        write_u32(list + llist::CURSOR, read_u32(list + llist::HEAD));
        loop {
            let d = exe::llist_get_next(list);
            if d == 0 {
                break;
            }
            if read_u32(d) == player {
                return read_u8(d + exchange_player::TERMS_STATE) as u32;
            }
        }
    }
    4
}

/// Comparer for `transfer_offer_get_player_talks_status`: the status (al) and the terms byte, side by side.
pub(crate) unsafe extern "thiscall" fn compare_transfer_offer_get_player_talks_status(this: usize, player: u32) -> u32 {
    let this = Offer(this);
    let o = original_fn::<unsafe extern "thiscall" fn(usize, u32) -> u32>(IDX_TRANSFER_OFFER_GET_PLAYER_TALKS_STATUS);
    let (ro, rr, equal, mo, mr) = crate::comparison::side_by_side(&[(this.addr() + offer::TERMS_STATE, 1)], || o(this.addr(), player), || transfer_offer_get_player_talks_status(this.addr(), player));
    SCOREBOARD.record(equal && ro as u8 == rr as u8, || format!("transfer_offer_get_player_talks_status(offer {:#x}, player {}) original={} {:x?} rust={} {:x?}", this.addr(), player, ro as u8, mo, rr as u8, mr));
    ro
}

/// The exchange list entry of an offer for a player, or 0 when he is not part of it.
///
/// `TRANSFER_OFFER::find_exchange_player(player)`: the entries of `offer.exchange_players()` (walked with
/// `exe::llist_get_next` from the head) whose id (+0) is the player's (`[player]`); none or no list: 0.
/// Original: `TRANSFER_OFFER::find_exchange_player` (0x8e82f0, transfer_offer.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn transfer_offer_find_exchange_player(this: usize, player: usize) -> usize {
    let list = Offer(this).exchange_players().addr();
    if list == 0 {
        return 0;
    }
    write_u32(list + llist::CURSOR, read_u32(list + llist::HEAD));
    loop {
        let d = exe::llist_get_next(list);
        if d == 0 {
            return 0;
        }
        if read_u32(d) == read_u32(player) { // sx21_34: the entry of this player
            covered!("sx21_34 exchange player found");
            return d;
        }
    }
}

/// Comparer for `transfer_offer_find_exchange_player`: the entry of both.
pub(crate) unsafe extern "thiscall" fn compare_transfer_offer_find_exchange_player(this: usize, player: usize) -> usize {
    let r = original_fn::<unsafe extern "thiscall" fn(usize, usize) -> usize>(IDX_TRANSFER_OFFER_FIND_EXCHANGE_PLAYER)(this, player);
    let c = transfer_offer_find_exchange_player(this, player);
    SCOREBOARD.record(r == c, || format!("transfer_offer_find_exchange_player(offer {:#x}, player {:#x}) original={:#x} rust={:#x}", this, player, r, c));
    r
}

/// An offer's total worth: the fee, the clauses, the sell-on share and the exchange players.
///
/// `TRANSFER_OFFER::get_total_value(fee_only, no_exchange, valued, with_sell_on)`: the fee (`offer.fee()`); without
/// `fee_only`, the positive clauses (`offer.appearance_fee()`, `offer.international_fee()`) and, with `with_sell_on` and a
/// positive `offer.sell_on_percent()`, that share of the target's `staff::VALUE` (divided by 100, toward zero). Without
/// `no_exchange`, each exchange player (`offer.exchange_players()`, from the head): with `valued`, the contract manager's
/// valuation (`exe::contract_manager_calc_player_value(.., target, 0, 0, -1, 0)`); otherwise his `staff::VALUE`.
/// Defect of the original: with `valued`, each exchange player adds the valuation of the target, not his own.
/// Original: `TRANSFER_OFFER::get_total_value` (0x8e7a70, transfer_offer.cpp, thiscall, ret 0x10).
pub(crate) unsafe extern "thiscall" fn transfer_offer_get_total_value(this: usize, fee_only: u32, no_exchange: u32, valued: u32, with_sell_on: u32) -> i32 {
    let o = Offer(this);
    let target = staff_at(o.target_staff_id() as isize);
    let mut total = o.fee() as i32;
    if fee_only == 0 {
        let (a, b) = (o.appearance_fee() as i32, o.international_fee() as i32);
        if a > 0 {
            total = total.wrapping_add(a);
        }
        if b > 0 {
            total = total.wrapping_add(b);
        }
        let share = o.sell_on_percent() as i8;
        if share > 0 && with_sell_on != 0 {
            covered!("sx21_34 sell-on share");
            total = total.wrapping_add((target.value() as i32).wrapping_mul(share as i32) / 100); // sx21_34: the sell-on share
        }
    }
    let list = o.exchange_players().addr();
    if list != 0 && no_exchange == 0 {
        write_u32(list + llist::CURSOR, read_u32(list + llist::HEAD));
        loop {
            let d = exe::llist_get_next(list);
            if d == 0 {
                break;
            }
            covered!("sx21_34 exchange player worth");
            total = total.wrapping_add(if valued != 0 {
                exe::contract_manager_calc_player_value(read_usize(G_CONTRACT_MANAGER), target, 0usize, 0, -1, 0)
            } else {
                read_i32(staff_at(read_i32(d) as isize).addr() + staff::VALUE)
            });
        }
    }
    total
}

/// Comparer for `transfer_offer_get_total_value`: the value of both.
pub(crate) unsafe extern "thiscall" fn compare_transfer_offer_get_total_value(this: usize, fee_only: u32, no_exchange: u32, valued: u32, with_sell_on: u32) -> i32 {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, u32, u32, u32, u32) -> i32>(IDX_TRANSFER_OFFER_GET_TOTAL_VALUE);
    let (r, c, _, _, _) = crate::comparison::side_by_side(&crate::rng::STATE_REGIONS, || o(this, fee_only, no_exchange, valued, with_sell_on), || transfer_offer_get_total_value(this, fee_only, no_exchange, valued, with_sell_on));
    SCOREBOARD.record(r == c, || format!("transfer_offer_get_total_value(offer {:#x}, {}, {}, {}, {}) original={} rust={}", this, fee_only, no_exchange, valued, with_sell_on, r, c));
    r
}

/// Destroys a transfer offer: it leaves the rival offer list shared by the player's offers (freeing it when it was the
/// last one) and frees its exchange player list.
///
/// `TRANSFER_OFFER::~TRANSFER_OFFER()`: the rival list (+0): with one entry, emptied (`exe::llist_clear`) and freed
/// (`exe::crt_operator_delete`); otherwise the offer's slot (`offer::SLOT_INDEX`) is taken out of it
/// (`exe::llist_remove`). Then `offer.exchange_players()`, when present, emptied and freed.
/// Original: `TRANSFER_OFFER::~TRANSFER_OFFER` (0x8e5710, transfer_offer.cpp, thiscall, ret 0).
pub(crate) unsafe extern "thiscall" fn destroy_transfer_offer(this: usize) {
    let this = Offer(this);
    covered!("sx21_34 offer destroyed");
    let rivals = read_usize(this.addr());
    if rivals != 0 {
        if read_u16(rivals + llist::COUNT) == 1 {
            exe::llist_clear(rivals);
            exe::crt_operator_delete(rivals);
        } else {
            exe::llist_remove(rivals, this.addr() + offer::SLOT_INDEX);
        }
    }
    let list = this.exchange_players().addr();
    if list != 0 {
        exe::llist_clear(list);
        exe::crt_operator_delete(list);
    }
}

/// Comparer for `destroy_transfer_offer`: only the original (it frees memory).
pub(crate) unsafe extern "thiscall" fn compare_destroy_transfer_offer(this: usize) {
    original_fn::<unsafe extern "thiscall" fn(usize)>(IDX_DESTROY_TRANSFER_OFFER)(this)
}

/// Resets an offer as a cash bid of `fee` by `club` for `player`; between clubs of the same division, a famous player
/// may hear of it (one chance in 20).
///
/// `TRANSFER_OFFER::init_transfer_offer(player, club, fee)`. Without a player or a club: the transfer_offer.cpp line
/// 0x4b1 box and nothing else. `offer::PLAYER_AWARE`: 1 when the player's club (the club of his contract, kept in
/// `G_CONTRACT_LOOKUP_RESULT`) is in the bidding club's `division()`, `exe::utils_random(20)` draws 0 and his
/// `current_reputation()` is above 7000; otherwise 0. Then: no lists (+0, `offer::EXCHANGE_PLAYERS`), the buyer
/// (`offer::BUYER_CLUB_ID`) and target (`offer::TARGET_STAFF_ID`) ids, `offer::APPEARANCE_GAMES` and
/// `offer::INTERNATIONAL_GAMES` 10, `offer::JOB_TYPE` 0xb, `offer::NEGOTIATION_INDEX` and `offer::SERIAL` -1,
/// `offer::FEE`, the low nibble of `offer::COMPLETION_TIMING` cleared, and `offer::OFFER_TYPE`, both clause amounts,
/// `offer::SELL_ON_PERCENT`, `offer::INSTALMENTS`, `offer::STATUS`, `offer::TERMS_STATE`, `offer::RESPONSE_ROUND` and
/// `offer::PRE_CONTRACT` at 0.
/// Original: `TRANSFER_OFFER::init_transfer_offer` (0x8e78f0, transfer_offer.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn init_transfer_offer(this: usize, player: usize, club: usize, fee: u32) {
    let this = Offer(this);
    if player == 0 || club == 0 {
        show_error_at(0xa9e318, 0x4b1);
        return;
    }
    let o = this;
    let seller = game_club_of_contract(game_get_contract_and_store(player));
    let mut aware = 0;
    if seller.addr() != 0 && game_club_of_contract(game_get_contract_and_store(player)).division().addr() == Club(club).division().addr()
        && exe::utils_random(0x14) == 0 && Staff(player).player().current_reputation() > 0x1b58 { // sx21_35: a famous player
        covered!("sx21_35 the player hears of the bid");
        aware = 1;
    }
    o.set_player_aware(aware);
    write_u32(this.addr(), 0); // the rival offer list
    write_u32(this.addr() + offer::EXCHANGE_PLAYERS, 0);
    o.set_buyer_club_id(read_usize(club));
    o.set_target_staff_id(read_usize(player));
    o.set_appearance_games(0xa);
    o.set_international_games(0xa); // sx21_35: ten games for each clause
    o.set_job_type(0xb);
    o.set_negotiation_index(usize::MAX);
    o.set_serial(usize::MAX);
    o.set_fee(fee as usize);
    o.set_offer_type(0);
    o.set_appearance_fee(0);
    o.set_international_fee(0);
    o.set_sell_on_percent(0);
    o.set_instalments(0);
    o.set_status(0);
    o.set_terms_state(0);
    o.set_response_round(0);
    o.set_pre_contract(0);
    o.set_completion_timing(o.completion_timing() & 0xf0);
}

/// Comparer for `init_transfer_offer`: side by side over the 0x41-byte offer, `G_CONTRACT_LOOKUP_RESULT` and the random
/// generator.
pub(crate) unsafe extern "thiscall" fn compare_init_transfer_offer(this: usize, player: usize, club: usize, fee: u32) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, usize, u32)>(IDX_INIT_TRANSFER_OFFER);
    let mut regions = vec![(this, 0x41usize), (G_CONTRACT_LOOKUP_RESULT, 4)];
    regions.extend_from_slice(&crate::rng::STATE_REGIONS);
    let (_, _, equal, mo, mr) = crate::comparison::side_by_side(&regions, || o(this, player, club, fee), || init_transfer_offer(this, player, club, fee));
    SCOREBOARD.record(equal, || format!("init_transfer_offer(offer {:#x}, player {:#x}, club {:#x}, fee {}) original={:x?} rust={:x?}", this, player, club, fee, mo, mr));
}

/// Whether `date` falls inside one of the rule set's transfer windows (`exe::transfer_window_contains_date` on each
/// 12-byte window of the table at +4, count at +8). A rule set without windows (count 0) allows any date; a negative
/// count (never seen) refuses.
pub(crate) unsafe fn date_in_transfer_window(this: usize, date: usize) -> bool {
    let n = read_u8(this + 8) as i8;
    for k in 0..(n.max(0) as usize) {
        if exe::transfer_window_contains_date(this, date, read_usize(this + 4) + k * 12) != 0 {
            return true;
        }
    }
    n == 0
}

/// Counts the squad (the 50 slots of `club.squad()`) for `can_sign_player`: a player with an id below `G_STAFF_COUNT`
/// for whom `counted` holds adds to the count, anyone else to the others. True as soon as the count reaches `limit`;
/// the scan stops once the others pass 50 - `limit`.
pub(crate) unsafe fn squad_count_reaches(club: Club, limit: i8, counted: impl Fn(usize) -> bool) -> bool {
    let (mut count, mut others) = (0i8, 0i8);
    for k in 0..50usize {
        let p = club.squad(k);
        if p != 0 && read_i32(p) < read_i32(G_STAFF_COUNT) && counted(p) {
            count = count.wrapping_add(1);
        } else {
            others = others.wrapping_add(1);
        }
        if count == limit {
            return true;
        }
        if others as i32 > 0x32 - limit as i32 {
            break;
        }
    }
    count == limit
}

/// Side-by-side comparer of a transfer rule check with a reason (`can_sign_player`, `can_make_offer`): the return,
/// the reason word and `G_CONTRACT_LOOKUP_RESULT`.
pub(crate) unsafe fn compare_rule_check(name: &str, reason: *mut u16, o: impl FnOnce() -> u32, r: impl FnOnce() -> u32, what: impl Fn() -> String) -> u32 {
    let mut regions = vec![(G_CONTRACT_LOOKUP_RESULT, 4usize)];
    if !reason.is_null() {
        regions.push((reason as usize, 2));
    }
    let (ro, rr, equal, mo, mr) = crate::comparison::side_by_side(&regions, o, r);
    SCOREBOARD.record(equal && ro == rr, || format!("{}({}) original={} {:x?} rust={} {:x?}", name, what(), ro, mo, rr, mr));
    ro
}

/// Sends a rule set's news item: to the managers of its nation's clubs, else of its continent, else to all.
pub(crate) unsafe fn send_rules_news(this: usize, n: usize) {
    let nation = read_usize(this + transfer_rules::NATION_ID);
    let continent = read_usize(this + transfer_rules::CONTINENT_ID);
    if nation != 0 {
        exe::news_send_to_nation_club_managers(read_usize(G_NEWS), n, nation);
    } else if continent != 0 {
        exe::news_send_to_continent_managers(read_usize(G_NEWS), n, continent);
    } else {
        exe::news_send_to_all_managers(read_usize(G_NEWS), n);
    }
}

/// Writes into the shared buffer (0xde1f64) the format `fmt` with the nationality adjective (form 2, 100 bytes,
/// `exe::nation_get_nationality_adjective`) of the nation with index `nation` (`G_NATION_TABLE`).
pub(crate) unsafe fn format_with_nationality(fmt: usize, nation: u32) {
    let text: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_LANGLIB_SPRINTF);
    let mut adjective = [0u8; 100];
    let record = read_usize(G_NATION_TABLE).wrapping_add((nation as usize).wrapping_mul(nation::SIZE));
    exe::nation_get_nationality_adjective(record, adjective.as_mut_ptr() as usize, 100, 2);
    text(BACKGROUND_TEXT, fmt, 100, 100, adjective.as_ptr());
}

/// An offer's worth as the selling club weighs it: the fee, the clauses discounted by the chance that they will be paid,
/// the sell-on share by the player's expected growth, the exchange players, and the whole scaled down by how badly the
/// seller needs the money now when the fee comes in instalments.
///
/// `TRANSFER_OFFER::get_weighted_value(fee_only, no_exchange, valued, with_instalments, with_sell_on)`. The target is
/// `staff_at(offer.target_staff_id())`; the seller is the club of his contract (`contract_club_of`: none, or a type-5
/// contract, gives no club). With `offer.job_type()` 0xb and a club job, his club's view of the player: `now` =
/// `exe::match_man_judge_player_ability(club.manager(), target, club, 2, player.current_reputation())` and `future` =
/// the same with mode 1 and `now * 50`; otherwise both 0. With a seller, `with_instalments` and a positive
/// `offer.instalments()`, the seller's wealth band (`exe::finance_get_wealth_band`) sets the whole-offer factor and the
/// clause factor: band -2: 0.1 and 0.5; band -1: 0.3 and 0.75; band 0: 0.9 under 7 instalments, 0.7 up to 12, 0.4 from
/// 13 (clauses 1.0); band 1: 0.9 above 12 instalments; otherwise 1.0 and 1.0.
/// Unless `fee_only` (and only for a player): the appearance clause adds `amount * (1 - games * 0.005) * clause
/// factor`; the international clause, for a player under 28 with no caps whose `future * 65` beats his nation's
/// reputation, adds `amount * min(0.75, (1 - |age - 24| / 15) * (1 - games * 0.005) * (excess * 0.001333 + 0.3)) *
/// clause factor`; with `with_sell_on` and `now < future * 0.8`, the sell-on share adds `value * share * (future -
/// now) / 33 * clause factor / 100`. Each term is truncated (`_ftol`) as it is added.
/// Unless `no_exchange`, each exchange player adds his `staff::VALUE`, or with `valued` the contract manager's valuation
/// (`exe::contract_manager_calc_player_value(.., player, 0, 0, -1, 0)`). The result: the total times the whole-offer
/// factor, truncated.
/// Original: `TRANSFER_OFFER::get_weighted_value` (0x8e7b50, transfer_offer.cpp, thiscall, ret 0x14).
pub(crate) unsafe extern "thiscall" fn transfer_offer_get_weighted_value(this: usize, fee_only: u32, no_exchange: u32, valued: u32, with_instalments: u32, with_sell_on: u32) -> i32 {
    let o = Offer(this);
    let target = staff_at(o.target_staff_id() as isize);
    let seller = Club(contract_club_of(target.addr()));
    let age = target.age() as i8;
    let mut total = o.fee() as i32;
    let (mut now, mut future) = (0i16, 0i16);
    let club = target.club_job();
    // fix (DEFEITOS_DO_ORIGINAL 0x8e7bec, community Transfer_Offer_Protection_Patch): the original reads the player
    // data (+0x61) without checking it; a person without them crashed the game
    if o.job_type() == 0xb && club.addr() != 0 && target.player().addr() == 0 {
        fixed!("0x8e7bec", "offer target {:#x} without player data: no ability judged", target.addr());
    }
    if o.job_type() == 0xb && club.addr() != 0 && target.player().addr() != 0 {
        now = exe::match_man_judge_player_ability(club.manager(), target, club, 2, target.player().current_reputation());
        future = exe::match_man_judge_player_ability(club.manager(), target, club, 1, (now as i32).wrapping_mul(50) as i16);
    }
    let (mut offer_factor, mut clause_factor) = (1.0f32, 1.0f64);
    let instalments = o.instalments() as i8;
    if seller.addr() != 0 && with_instalments != 0 && instalments > 0 {
        let band = exe::finance_get_wealth_band(exe::financetable_get_club_finance(read_usize(G_FINANCE_TABLE), seller)) as i8;
        match band {
            -2 => {
                covered!("sx21b_1 the poorest seller");
                (offer_factor, clause_factor) = (0.1, 0.5); // sx21b_1: the poorest seller
            }
            -1 => (offer_factor, clause_factor) = (0.3, 0.75),
            0 => offer_factor = if instalments < 7 { 0.9 } else if instalments < 13 { 0.7 } else { 0.4 },
            1 => {
                if instalments > 12 {
                    offer_factor = 0.9;
                }
            }
            _ => {}
        }
    }
    if fee_only == 0 && target.player().addr() != 0 {
        let appearance = o.appearance_fee() as i32;
        if appearance > 0 {
            let games = o.appearance_games() as i8 as f64;
            total = total.wrapping_add(ftol((read_f64(rdata::F64_1) - games * read_f64(rdata::F64_0_005)) * appearance as f64 * clause_factor));
        }
        let international = o.international_fee() as i32;
        let excess = || (future as i32).wrapping_mul(65) - target.nation().reputation() as i32;
        if international > 0 && target.int_apps() == 0 && age < 0x1c && excess() > 0 {
            covered!("sx21b_1 international clause weighed");
            let excess = excess();
            let by_age = read_f64(rdata::F64_1) - ((age as i32 - 0x18) as f64).abs() * read_f64(rdata::F64_0_06666666667);
            let by_games = read_f64(rdata::F64_1) - (o.international_games() as i8) as f64 * read_f64(rdata::F64_0_005);
            let by_rating = excess as f64 * read_f64(rdata::F64_0_001333333333) + read_f64(rdata::F64_0_3); // 0.0013333 a point
            let mut chance = by_age * (by_games * by_rating);
            if chance > read_f64(rdata::F64_0_75) { // sx21b_1: the chance is capped at 0.75
                chance = read_f64(rdata::F64_0_75);
            }
            total = total.wrapping_add(ftol(international as f64 * chance * clause_factor));
        }
        let share = o.sell_on_percent() as i8;
        if share > 0 && with_sell_on != 0 && (now as f64) < future as f64 * read_f64(rdata::F64_0_8) {
            covered!("sx21b_1 sell-on share weighed");
            let stake = (target.value() as i32).wrapping_mul(share as i32) as f64;
            let growth = (future as i32 - now as i32) as f64 * read_f64(rdata::F64_0_0303030303); // 1/33 a point
            total = total.wrapping_add(ftol(stake * growth * clause_factor * read_f64(rdata::F64_0_01)));
        }
    }
    let list = o.exchange_players();
    if list.addr() != 0 && no_exchange == 0 {
        list.set_cursor(list.head());
        loop {
            let d = exe::llist_get_next(list);
            if d == 0 {
                break;
            }
            let player = staff_at(read_i32(d) as isize);
            total = total.wrapping_add(if valued != 0 {
                exe::contract_manager_calc_player_value(read_usize(G_CONTRACT_MANAGER), player, 0usize, 0, -1, 0)
            } else {
                player.value() as i32
            });
        }
    }
    ftol(total as f64 * offer_factor as f64)
}

/// Comparer for `transfer_offer_get_weighted_value`: the value, `G_CONTRACT_LOOKUP_RESULT` and the random generator,
/// side by side.
pub(crate) unsafe extern "thiscall" fn compare_transfer_offer_get_weighted_value(this: usize, fee_only: u32, no_exchange: u32, valued: u32, with_instalments: u32, with_sell_on: u32) -> i32 {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, u32, u32, u32, u32, u32) -> i32>(IDX_TRANSFER_OFFER_GET_WEIGHTED_VALUE);
    let mut regions = vec![(G_CONTRACT_LOOKUP_RESULT, 4usize)];
    regions.extend_from_slice(&crate::rng::STATE_REGIONS);
    let (r, c, equal, _, _) = crate::comparison::side_by_side(&regions, || o(this, fee_only, no_exchange, valued, with_instalments, with_sell_on),
        || transfer_offer_get_weighted_value(this, fee_only, no_exchange, valued, with_instalments, with_sell_on));
    SCOREBOARD.record(equal && r == c, || format!("transfer_offer_get_weighted_value(offer {:#x}, {}, {}, {}, {}, {}) original={} rust={}", this, fee_only, no_exchange, valued, with_instalments, with_sell_on, r, c));
    r
}

/// Moves part of a big fee into a clause or a sell-on share when the buying club cannot afford twice the fee and the
/// player still has growth ahead.
///
/// `TRANSFER_OFFER::restructure_fee_into_clauses(player, unused, club)`. Only for a player whose potential ability is
/// at least 25 above his current ability, and only when the offer has no sell-on share and no clauses yet, and the
/// club's transfer budget (`exe::finance_get_transfer_budget(.., 0, 0, 0, 1, 0)`, 64-bit) is at most twice the fee.
/// A club with a reputation under 15 (`club::REPUTATION`) facing a player whose current reputation in thousands
/// (toward zero) is more than 2 above it: the fee drops to 80% and the sell-on share becomes 20%. Otherwise, a capless
/// player above 4250 current reputation from a nation above 5000 reputation: an international clause of 30% of the fee
/// after 10 caps; or a player whose reputation in thousands is more than 3 below the club's: an appearance clause of
/// 30% after 20 games; either way the fee drops to 80%. Every amount is truncated (`_ftol`).
/// Original: `TRANSFER_OFFER::restructure_fee_into_clauses` (0x8e8330, transfer_offer.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn transfer_offer_restructure_fee_into_clauses(this: usize, player: usize, _unused: u32, club: usize) {
    let (o, p, club) = (Offer(this), Staff(player), Club(club));
    let sheet = p.player();
    if sheet.addr() == 0 || (sheet.potential_ability() as i32 - sheet.current_ability() as i32) < 0x19 {
        return;
    }
    if o.sell_on_percent() != 0 || o.international_fee() != 0 || o.appearance_fee() != 0 {
        return;
    }
    let fee = o.fee() as i32;
    let budget = exe::finance_get_transfer_budget(exe::financetable_get_club_finance(read_usize(G_FINANCE_TABLE), club), 0, 0, 0usize, 1, 0);
    if budget > fee.wrapping_mul(2) as i64 {
        return;
    }
    let fee_f = fee as f64;
    let reputation = club.reputation();
    let rating_gap = (sheet.current_reputation() as i32 / 1000) - reputation as i32;
    if reputation < 0xf && rating_gap > 2 {
        covered!("sx21b_1 sell-on share instead of fee");
        o.set_fee(ftol(fee_f * read_f64(rdata::F64_0_8)) as usize);
        o.set_sell_on_percent(0x14); // sx21b_1: a 20% sell-on share
        return;
    }
    let nation = p.nation();
    if nation.addr() != 0 && nation.reputation() > 0x1388 && sheet.current_reputation() > 0x109a && p.int_apps() == 0 {
        covered!("sx21b_1 international clause instead of fee");
        o.set_international_fee(ftol(fee_f * read_f64(rdata::F64_0_3)) as usize);
        o.set_international_games(0xa);
    } else if rating_gap < -3 {
        covered!("sx21b_1 appearance clause instead of fee");
        o.set_appearance_fee(ftol(fee_f * read_f64(rdata::F64_0_3)) as usize);
        o.set_appearance_games(0x14); // sx21b_1: twenty games for the appearance clause
    } else {
        return;
    }
    o.set_fee(ftol(fee_f * read_f64(rdata::F64_0_8)) as usize);
}

/// Comparer for `transfer_offer_restructure_fee_into_clauses`: the 0x41-byte offer, side by side.
pub(crate) unsafe extern "thiscall" fn compare_transfer_offer_restructure_fee_into_clauses(this: usize, player: usize, unused: u32, club: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_TRANSFER_OFFER_RESTRUCTURE_FEE_INTO_CLAUSES);
    let (_, _, equal, mo, mr) = crate::comparison::side_by_side(&[(this, 0x41usize)], || o(this, player, unused, club),
        || transfer_offer_restructure_fee_into_clauses(this, player, unused, club));
    SCOREBOARD.record(equal, || format!("transfer_offer_restructure_fee_into_clauses(offer {:#x}, player {:#x}, club {:#x}) original={:x?} rust={:x?}", this, player, club, mo, mr));
}

/// Fills an offer for a player from a buying club: the fee from the asking price, the valuation and the ceiling, the
/// clauses, the instalments, and the contract offer of a pre-contract; 1 when the bid stands.
///
/// `TRANSFER_OFFER::build_bid(player, club, slot, max_fee, pre_contract, out)`. Without a player or a club: the
/// transfer_offer.cpp line 0x154 box and 0. The offer starts empty (`bid_player_aware` with one chance in 20; the
/// buyer and target ids, `pre_contract`, the slot's job or 0xb, no lists, clauses of 10 games, no fee; `*out` = 0).
/// A human buyer (`exe::human_manager_is_human_club`): his last transfer bid for the player
/// (`exe::transfer_manager_find_club_offer_for_player`), unless a pre-contract, is copied (`bid_copy_human_offer`);
/// without one the fee is the player's value, at most the transfer budget. A computer buyer: a compensation deal
/// (`exe::shortlist_manager_is_compensation_deal`) or a player free to leave at the end of his contract
/// (`player_club_uses_bosman`) becomes a pre-contract (`bid_pre_contract`) unless a contract of a type other than 1,
/// 3 or 5 holds a player slot without a deal; otherwise the fee is worked out: `bid_asking_price`, `bid_valuation`,
/// `bid_spread_fee`, `bid_fee_under_ceiling`, `bid_settle_fee` and `bid_afford`. Every bid ends in `bid_finish`.
/// Defect of the original: a refused pre-contract leaves `*out` pointing at the freed contract offer.
/// Original: `TRANSFER_OFFER::build_bid` (0x8e5d60, transfer_offer.cpp, thiscall, ret 0x18).
pub(crate) unsafe extern "thiscall" fn transfer_offer_build_bid(this: usize, player: usize, club: usize, slot: usize, max_fee: i32, pre_contract: u8, out: *mut usize) -> u32 {
    let this = Offer(this);
    if player == 0 || club == 0 {
        show_error_at(0xa9e318, 0x154);
        return 0;
    }
    let mut b = Bid {
        o: this, player: Staff(player), club: Club(club), slot, max_fee, out, contract: 0, seller: Club(0),
        asking: 0, asking_cap: -1, diff: 0, valuation: 0, crisis_weighed: false, clauses_set: false,
    };
    let o = b.o;
    o.set_player_aware(bid_player_aware(&b, 0x14));
    write_u32(this.addr(), 0); // the rival offer list
    write_u32(this.addr() + offer::EXCHANGE_PLAYERS, 0);
    o.set_buyer_club_id(read_usize(club));
    o.set_target_staff_id(read_usize(player));
    b.contract = game_get_contract_and_store(player);
    o.set_pre_contract(pre_contract);
    o.set_job_type(if slot != 0 { read_u8(slot) } else { 0xb });
    o.set_negotiation_index(usize::MAX);
    o.set_serial(usize::MAX);
    this.set_offer_kind(((this.offer_kind() as u32) & !0xf) as usize);
    o.set_offer_type(0);
    o.set_appearance_fee(0);
    o.set_appearance_games(0xa);
    o.set_international_fee(0);
    o.set_international_games(0xa);
    o.set_sell_on_percent(0);
    o.set_instalments(0);
    o.set_status(0);
    o.set_terms_state(0);
    o.set_response_round(0);
    o.set_completion_timing(o.completion_timing() & 0xf0);
    o.set_fee(0);
    if !out.is_null() {
        *out = 0;
    }
    let end = if exe::human_manager_is_human_club(b.club, 0, 1, 0, 0) != 0 {
        let existing = exe::transfer_manager_find_club_offer_for_player(read_usize(G_TRANSFER_MANAGER), b.player, b.club, 1);
        if existing != 0 && Offer(existing).offer_type() == 0 && o.pre_contract() == 0 {
            bid_copy_human_offer(&mut b, existing);
        } else {
            covered!("sx21b_2 human club bids the value");
            o.set_fee(b.player.value());
            let fin = exe::financetable_get_club_finance(read_usize(G_FINANCE_TABLE), b.club);
            let budget = exe::finance_get_transfer_budget(fin, player as u32, 0, 0usize, 1, 0) as i32;
            if o.fee() as i32 > budget {
                o.set_fee(budget as usize);
            }
        }
        BidEnd::Settle
    } else {
        bid_by_computer(&mut b)
    };
    match end {
        BidEnd::Settle => bid_finish(&mut b),
        BidEnd::Drop => bid_drop(&mut b),
        BidEnd::Fail => 0,
    }
}

/// Comparer for `transfer_offer_build_bid`: side by side over the 0x41-byte offer, `*out`, `G_CONTRACT_LOOKUP_RESULT`
/// and the random generator. When the original allocated (an exchange list kept, or a contract offer in `*out`), the
/// copy cannot run again: only the original.
pub(crate) unsafe extern "thiscall" fn compare_transfer_offer_build_bid(this: usize, player: usize, club: usize, slot: usize, max_fee: i32, pre_contract: u8, out: *mut usize) -> u32 {
    let club = Club(club);
    let this = Offer(this);
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, usize, usize, i32, u8, *mut usize) -> u32>(IDX_TRANSFER_OFFER_BUILD_BID);
    let mut regions = vec![(this.addr(), 0x41usize), (G_CONTRACT_LOOKUP_RESULT, 4)];
    regions.extend_from_slice(&crate::rng::STATE_REGIONS);
    if !out.is_null() {
        regions.push((out as usize, 4));
    }
    // the club valuation (0x840d80, from 0x8e65c2) draws and stores [[club + 0xcf] + 0x69] the first time: restored, or
    // the copy finds it set and draws once less than the original (batch 356's real game)
    if !club.is_null() && club.manager().addr() != 0 {
        regions.push((club.manager().addr() + staff::NON_PLAYER, 4));
    }
    // the player's first injury query of the day runs the day's fitness update (0x62c680), which draws (0x62ca4f,
    // 0x62cb18) and caches it: the original, run first, did it and the copy found it done, one or two draws short
    // (batch 356's real game). Run here first, both sides find the day done (as compare_warn_squad_of_position_rival).
    if player != 0 {
        exe::injury_get_player_injury_status(read_usize(G_INJURY), player);
    }
    let before = crate::comparison::MemorySnapshot::read(&regions);
    let r = o(this.addr(), player, club.addr(), slot, max_fee, pre_contract, out);
    if (this.exchange_players().addr() as u32) != 0 || (!out.is_null() && *out != 0) {
        return r;
    }
    let after = crate::comparison::MemorySnapshot::read(&regions);
    before.write_back();
    let c = crate::rng::pause_trace(|| transfer_offer_build_bid(this.addr(), player, club.addr(), slot, max_fee, pre_contract, out));
    let mine = crate::comparison::MemorySnapshot::read(&regions);
    after.write_back();
    let equal = after == mine;
    SCOREBOARD.record(equal && r == c, || format!("transfer_offer_build_bid(offer {:#x}, player {:#x}, club {:#x}, slot {:#x}, max {}, pre {}) original={} {:x?} rust={} {:x?}",
        this.addr(), player, club.addr(), slot, max_fee, pre_contract, r, after, c, mine));
    r
}

/// The player hears of the bid: a player above `utils_random(3000) + 4000` current reputation, for a slot type under
/// 8, whose contract's club is in the bidding club's division, with one chance in `chance`.
pub(crate) unsafe fn bid_player_aware(b: &Bid, chance: i32) -> u8 {
    let p = b.player;
    if p.player().addr() == 0 || b.slot == 0 || b.slot_type() >= 8 {
        return 0;
    }
    let mark = exe::utils_random(0xbb8) + 0xfa0;
    if p.player().current_reputation() as i32 <= mark {
        return 0;
    }
    if game_club_of_contract(game_get_contract_and_store(p.addr())).addr() == 0 {
        return 0;
    }
    if game_club_of_contract(game_get_contract_and_store(p.addr())).division().addr() != b.club.division().addr() {
        return 0;
    }
    covered!("sx21b_2 the player may hear of the bid");
    (exe::utils_random(chance) == 0) as u8 // sx21b_2: the player hears of the bid
}

/// A human club bidding again: the offer copies the club's last bid for the player, and its exchange players are
/// checked again (still the buyer's, not on loan, players, and in no other deal than this one).
pub(crate) unsafe fn bid_copy_human_offer(b: &mut Bid, existing: usize) {
    let existing = Offer(existing);
    let o = Offer(b.o.addr());
    for k in [0usize, 4, 8, 0xc] {
        write_u32(o.addr() + k, read_u32(existing.addr() + k));
    }
    o.set_terms_state(existing.terms_state());
    o.set_job_type(existing.job_type());
    let mut tmp = [0u8; 8];
    exe::date_operator_3d(o.addr() + offer::DUE_DATE, tmp.as_mut_ptr() as usize, existing.addr() + offer::DUE_DATE);
    o.set_due_slice(existing.due_slice());
    for k in [offer::FEE, offer::SLOT_INDEX, offer::SERIAL, offer::NEGOTIATION_INDEX] {
        write_u32(o.addr() + k, read_u32(existing.addr() + k));
    }
    for k in [offer::OFFER_TYPE, offer::STATUS, offer::PLAYER_AWARE, offer::RESPONSE_ROUND, offer::PRE_CONTRACT] {
        write_u8(o.addr() + k, read_u8(existing.addr() + k));
    }
    o.set_completion_timing((o.completion_timing() & 0xf0) | (existing.completion_timing() & 0xf));
    o.set_offer_kind((((o.offer_kind() as u32) & !0xf) | ((existing.offer_kind() as u32) & 0xf)) as usize);
    for k in [offer::APPEARANCE_FEE, offer::INTERNATIONAL_FEE] {
        write_u32(o.addr() + k, read_u32(existing.addr() + k));
        write_u8(o.addr() + k + 4, read_u8(existing.addr() + k + 4));
    }
    o.set_sell_on_percent(existing.sell_on_percent());
    o.set_instalments(existing.instalments());
    covered!("sx21b_2 human club bids again");
    b.o.set_player_aware(bid_player_aware(b, 3));
    b.o.set_negotiation_index(usize::MAX);
    b.o.set_serial(usize::MAX);
    b.o.set_terms_state(0);
    b.o.set_status(0);
    b.o.set_response_round(0);
    o.set_offer_kind(((o.offer_kind() as u32) & !0xf) as usize);
    b.o.set_completion_timing(b.o.completion_timing() & 0xf0);
    b.o.set_pre_contract(0);
    write_u32(o.addr(), 0); // the rival offer list
    if (o.exchange_players().addr() as u32) != 0 {
        bid_rebuild_exchange_list(b, existing.addr());
    }
}

/// A computer club takes a player at the end of his contract: a new contract offer (`STAFF_CONTRACT`, 0x50 bytes, into
/// `*out`) through `exe::contract_manager_offer_contract(player, club, contract, -1, 1.0, 2)`. Without `out`: no bid.
/// Refused: the contract offer is freed (but `*out` keeps the freed pointer: a defect of the original) and no bid.
pub(crate) unsafe fn bid_pre_contract(b: &mut Bid) -> BidEnd {
    if b.out.is_null() {
        return BidEnd::Fail;
    }
    let sc = exe::crt_operator_new(0x50);
    let sc = if sc != 0 { exe::new_staff_contract(sc) } else { 0 };
    *b.out = sc;
    if exe::contract_manager_offer_contract(read_usize(G_CONTRACT_MANAGER), b.player, b.club.addr() as u32, sc as u32, -1, 1.0, 2) == 0 {
        if *b.out != 0 {
            exe::crt_operator_delete(*b.out);
        }
        return BidEnd::Fail;
    }
    covered!("sx21b_2 pre-contract offered");
    b.o.set_pre_contract(1);
    BidEnd::Settle
}

/// The asking price, the asking cap and the difference of the seller's terms, for a player slot: a human seller's
/// asking price (`exe::contract_manager_get_human_asking_price`), and when he is transfer-listed the cap
/// `max(asking / 3, asking - 1500000)`; any other seller's asking price with and without his terms
/// (`exe::contract_manager_calc_asking_price(.., 0, 1, 1|0)`). Not a player slot: 0. An active release clause below the
/// asking price replaces it (and marks the offer kind 1).
pub(crate) unsafe fn bid_asking_price(b: &mut Bid) -> BidEnd {
    let mut asking = 0;
    if b.player_slot() {
        if b.player.player().addr() == 0 {
            return BidEnd::Fail;
        }
        let cm = read_usize(G_CONTRACT_MANAGER);
        if b.seller.addr() != 0 && exe::human_manager_is_human_club(b.seller, 0, 1, 0, 0) != 0 {
            asking = exe::contract_manager_get_human_asking_price(cm, b.seller, b.club, b.player);
            b.asking = asking;
            if exe::staff_is_transfer_listed(b.player, 0usize) != 0 {
                covered!("sx21b_2 listed by a human seller");
                b.asking_cap = core::cmp::max(asking / 3, asking.wrapping_sub(0x16e360)); // sx21b_2: a third, or 1.5 million off
            }
        } else {
            asking = exe::contract_manager_calc_asking_price(cm, b.seller, b.club, b.player, 0, 1, 1);
            b.asking = asking;
            b.diff = asking.wrapping_sub(exe::contract_manager_calc_asking_price(cm, b.seller, b.club, b.player, 0, 1, 0));
        }
    } else {
        b.asking = 0;
    }
    let c = b.contract;
    if c != 0 && exe::staff_contract_has_active_release_clause(c) != 0 && asking > Contract(c).release_fee() as i32 {
        covered!("sx21b_2 release clause below the asking price");
        b.asking = Contract(c).release_fee() as i32;
        let kind = b.o.offer_kind() as u32;
        write_u32(b.o.addr() + offer::OFFER_KIND, (kind & 0xffff_fff1) | 1);
    }
    BidEnd::Settle
}

/// The buyer's valuation (`exe::shortlist_manager_value_player_for_club(club, player, slot, &_, -1, 1)`, player slots
/// only), cut for a seller in financial crisis (`finance::CRISIS_STATE` 1): to the asking price when it is below both
/// (the valuation and the player's worth: `exe::contract_manager_calc_player_value` for a human seller, `staff::VALUE`
/// otherwise), else to that worth when the valuation reaches it.
pub(crate) unsafe fn bid_valuation(b: &mut Bid) {
    b.valuation = 0;
    if !b.player_slot() {
        return;
    }
    let sm = read_usize(read_usize(G_TRANSFER_MANAGER) + transfer_manager_fields::SHORTLIST_MANAGER);
    let mut scratch = 0i32;
    b.valuation = exe::shortlist_manager_value_player_for_club(sm, b.club, b.player, b.slot, &mut scratch, -1, 1);
    let seller = b.seller;
    if seller.addr() == 0 {
        return;
    }
    let ft = read_usize(G_FINANCE_TABLE);
    if exe::financetable_get_club_finance(ft, seller) == 0 || Finance(exe::financetable_get_club_finance(ft, seller)).crisis_state() != 1 {
        return;
    }
    covered!("sx21b_2 seller in crisis");
    let cm = read_usize(G_CONTRACT_MANAGER);
    let worth = || exe::contract_manager_calc_player_value(cm, b.player, seller, 0, -1, 0);
    if exe::human_manager_is_human_club(seller, 0, 1, 0, 0) != 0 {
        let w = worth();
        let least = if b.valuation < w { b.valuation } else { worth() };
        if b.asking < least {
            b.valuation = b.asking;
        } else if b.valuation >= worth() {
            b.valuation = worth();
        }
    } else {
        let value = b.player.value() as i32;
        let least = if b.valuation < value { b.valuation } else { value };
        if b.asking < least {
            b.valuation = b.asking;
        } else if b.valuation >= value {
            b.valuation = value;
        }
    }
    b.crisis_weighed = true;
}

/// A rich buyer and a poor seller spread a big fee (above `utils_random(1000000)`): the factor starts at 2.0 (0.75 for
/// an English or Scottish buyer), times the buyer's band (-2: 2.5, -1: 1.5, 0: 0.8, 1: 0.4, 2: 0.1) and the seller's
/// (-2: 0.1, -1: 0.4, 0: 0.8, 1: 1.5, 2: 2.5); above 3.0: 24 instalments and the valuation, the fee and the ceiling
/// times 5/3; above 2.4: 18 and 10/7; above 1.6: 12 and 1.25; above 1.0: 6 and 10/9.
pub(crate) unsafe fn bid_spread_fee(b: &mut Bid) {
    if b.seller.addr() == 0 || b.o.fee() as i32 <= exe::utils_random(0xf4240) {
        return;
    }
    let nation = read_u32(b.club.nation().addr());
    covered!("sx21b_2 big fee spread");
    let mut factor: f64 = if nation == read_u32(KEY_NATION_ENGLAND) || nation == read_u32(KEY_NATION_SCOTLAND) { 0.75 } else { 2.0 }; // sx21b_2: British buyers spread less
    let ft = read_usize(G_FINANCE_TABLE);
    let buyer_band = exe::finance_get_wealth_band(exe::financetable_get_club_finance(ft, b.club)) as i8;
    let k = match buyer_band {
        -2 => Some(rdata::F64_2_5),
        -1 => Some(rdata::F64_1_5),
        0 => Some(rdata::F64_0_8),
        1 => Some(rdata::F64_0_4),
        2 => Some(rdata::F64_0_1),
        _ => None,
    };
    if let Some(k) = k {
        factor *= read_f64(k);
    }
    let seller_band = exe::finance_get_wealth_band(exe::financetable_get_club_finance(ft, b.seller)) as i8;
    let k = match seller_band {
        -2 => Some(rdata::F64_0_1),
        -1 => Some(rdata::F64_0_4),
        0 => Some(rdata::F64_0_8),
        1 => Some(rdata::F64_1_5),
        2 => Some(rdata::F64_2_5),
        _ => None,
    };
    if let Some(k) = k {
        factor *= read_f64(k);
    }
    let (instalments, scale) = if factor > read_f64(rdata::F64_3) {
        covered!("sx21b_2 24 instalments");
        (0x18, rdata::F64_1_666666667) // sx21b_2: 24 instalments
    } else if factor > read_f64(rdata::F64_2_4) { // 2.4
        (0x12, 0x970440) // 18 instalments, 10/7
    } else if factor > read_f64(rdata::F64_1_6) {
        (0xc, rdata::F64_1_25)
    } else if factor > read_f64(rdata::F64_1) {
        (6, rdata::F64_1_111111111)
    } else {
        return;
    };
    b.o.set_instalments(instalments);
    let s = read_f64(scale);
    b.valuation = ftol(b.valuation as f64 * s);
    b.o.set_fee(ftol(b.o.fee() as i32 as f64 * s) as usize);
    b.max_fee = ftol(b.max_fee as f64 * s);
}

/// The asking price out of reach of the ceiling (1.4 times the ceiling below it, or 1.2 times with the seller's terms
/// mattering): for a player slot of type 0xa, of type 8 for a player under 28, or with terms that matter, the bid
/// becomes the ceiling with clauses: a candidate international (as in `bid_international_clause`, without the age
/// draw): an international clause of the larger of 75% of the fee and 85% of the terms' difference, an appearance
/// clause after 30 to 50 games (5 to 15%) and a sell-on share (0 to 25%); an uncapped player otherwise: an appearance
/// clause after 10 to 50 games (10 to 20%) and a share (0 to 25%); any other player: an appearance clause after 30 to
/// 50 games (5 to 15%) and a share (5 to 25%). The share is the higher draw when 75% of the asking price is below the
/// terms' difference (then the appearance clause is capped, `bid_cap_appearance`, except for the last case). Both
/// the candidate's and the uncapped player's test read the asking price as the double `bid_fee_under_ceiling` stored
/// (0x8e69d9, [esp+0x24]) and the difference as a double (0x8e6e9a and 0x8e6df9).
pub(crate) unsafe fn bid_clauses_out_of_reach(b: &mut Bid) -> BidEnd {
    if !b.player_slot() {
        return BidEnd::Fail;
    }
    let t = b.slot_type();
    if !(t == 0xa || (t == 8 && (b.player.age() as i8) < 0x1c) || b.diff != 0) {
        return BidEnd::Fail;
    }
    b.clauses_set = true;
    let p = b.player;
    let fee = b.o.fee() as i32;
    let reputation = p.nation().reputation();
    if reputation > 0x1388 && p.int_apps() == 0 {
        let job = p.national_job();
        let candidate = (reputation as f64) < p.player().home_reputation() as f64 * read_f64(rdata::F64_0_7692307692)
            || (job.addr() != 0 && exe::club_is_national_team(job) != 0);
        if candidate {
            covered!("sx21b_2 out of reach: candidate international");
            let by_fee = fee as f64 * read_f64(rdata::F64_0_75);
            let by_terms = b.diff as f64 * read_f64(rdata::F64_0_85);
            b.o.set_international_fee(ftol(if by_fee > by_terms { by_fee } else { by_terms }) as usize);
            b.o.set_international_games(0xa);
            let games = bid_draw(3, 3, 10);
            b.o.set_appearance_games(games as u8);
            let r = exe::utils_random(0xb) + 5;
            b.o.set_appearance_fee(bid_clause_amount(r, fee, games) as usize);
            let first = exe::utils_random(6).wrapping_mul(5) as i8;
            let second = exe::utils_random(6).wrapping_mul(5) as i8;
            let (share, higher) = bid_pick_share(b, first, second, b.diff as f64);
            b.o.set_sell_on_percent(share as u8);
            if higher {
                bid_cap_appearance(b);
            }
        } else {
            covered!("sx21b_2 out of reach: uncapped player");
            let games = bid_draw(5, 1, 10);
            b.o.set_appearance_games(games as u8);
            let r = exe::utils_random(0xb) + 0xa;
            b.o.set_appearance_fee(bid_clause_amount(r, fee, games) as usize);
            let first = exe::utils_random(6).wrapping_mul(5) as i8;
            let second = exe::utils_random(6).wrapping_mul(5) as i8;
            let (share, higher) = bid_pick_share(b, first, second, b.diff as f64);
            b.o.set_sell_on_percent(share as u8); // sx21b_2: the uncapped player's share
            if higher {
                bid_cap_appearance(b);
            }
        }
    } else {
        covered!("sx21b_2 out of reach: other player");
        let games = bid_draw(3, 3, 10);
        b.o.set_appearance_games(games as u8);
        let r = exe::utils_random(0xb) + 5;
        b.o.set_appearance_fee(bid_clause_amount(r, fee, games) as usize);
        let first = bid_draw(5, 1, 5);
        let second = bid_draw(5, 1, 5);
        let (share, _) = bid_pick_share(b, first, second, b.diff as f64);
        b.o.set_sell_on_percent(share as u8);
    }
    BidEnd::Settle
}

/// The fee against the ceiling: a ceiling below the fee (not -1) wins. With an asking cap, the fee is the lower of the
/// cap and the fee, without instalments, and at most the ceiling. Otherwise the fee is the ceiling and the clauses
/// make up for it: out of reach (`bid_clauses_out_of_reach`) when 1.4 times the ceiling is below the asking price or
/// 1.2 times is below it with terms that matter; within reach (`bid_clauses_within_reach`) from a ceiling of 100000
/// with 1.2 times still below the asking price, for a player slot and a player with a nation.
pub(crate) unsafe fn bid_fee_under_ceiling(b: &mut Bid) -> BidEnd {
    let ceiling = b.max_fee;
    if ceiling <= -1 || ceiling >= b.o.fee() as i32 {
        return BidEnd::Settle;
    }
    if b.asking_cap > -1 {
        covered!("sx21b_2 asking cap under the ceiling");
        b.o.set_fee(core::cmp::min(b.asking_cap, b.o.fee() as i32) as usize);
        b.o.set_instalments(0);
        if b.o.fee() as i32 > ceiling {
            b.o.set_fee(ceiling as usize);
        }
        return BidEnd::Settle;
    }
    let asking = b.asking as f64;
    b.o.set_fee(ceiling as usize);
    if ceiling as f64 * read_f64(rdata::F64_1_4) < asking {
        return bid_clauses_out_of_reach(b);
    }
    let near = ceiling as f64 * read_f64(rdata::F64_1_2);
    if near < asking && b.diff != 0 {
        return bid_clauses_out_of_reach(b);
    }
    if ceiling < 0x186a0 || !(near < asking) || !b.player_slot() || b.player.nation().addr() == 0 {
        return BidEnd::Settle;
    }
    covered!("sx21b_2 clauses within reach");
    bid_clauses_within_reach(b);
    BidEnd::Settle
}

/// The fee against the buyer's valuation and the highest rival bid (`find_highest_offer_for_player`, refused, and only
/// without the crisis weighing: its total worth; otherwise -1). A fee up to 1.25 times the valuation must stay above
/// 1.2 times the rival bid, or there is no bid. A valuation below 75% of the fee (and at least 40%), with no clauses
/// yet, for a player slot of type 0xa or of type 8 under 28, sets clauses and gives no bid (the next round bids with
/// them). Otherwise a valuation below the fee becomes the fee, raised toward the ceiling by the slot's price ratio
/// (with a games clause one time in 2, `bid_appearance_by_ratio`, else half of it on the fee) and at most the asking
/// price; a fee below 1.2 times the rival bid rises to it, unless that passes the valuation (no bid).
pub(crate) unsafe fn bid_settle_fee(b: &mut Bid) -> BidEnd {
    let tm = read_usize(G_TRANSFER_MANAGER);
    let highest: unsafe extern "thiscall" fn(usize, usize, usize) -> usize = core::mem::transmute(FN_TRANSFER_MANAGER_FIND_HIGHEST_OFFER_FOR_PLAYER);
    let h = highest(tm, b.player.addr(), b.club.addr());
    b.diff = if h != 0 && Offer(h).status() == 2 && !b.crisis_weighed { exe::transfer_offer_get_total_value(h, 0, 0, 0, 1) } else { -1 };
    let fee = b.o.fee() as i32;
    let (f, v) = (fee as f64, b.valuation as f64);
    if b.valuation <= fee && !(f * read_f64(rdata::F64_0_8) > v) {
        return if b.diff as f64 * read_f64(rdata::F64_1_2) <= f { BidEnd::Settle } else { BidEnd::Drop };
    }
    if !(f * read_f64(rdata::F64_0_75) < v) && !b.clauses_set && b.player_slot() {
        if f * read_f64(rdata::F64_0_4) > v {
            return BidEnd::Drop;
        }
        let t = b.slot_type();
        if !(t == 0xa || (t == 8 && (b.player.age() as i8) < 0x1c)) {
            return BidEnd::Drop;
        }
        bid_clauses_for_next_round(b, fee);
        return BidEnd::Fail;
    }
    if b.valuation < fee {
        let s = ShortlistSlot(b.slot);
        if fee < b.max_fee && b.slot != 0 && s.valuation() != 0 && !b.clauses_set && read_u8(b.slot) == 0xb {
            let q = s.price() as f64 / s.valuation() as f64;
            let mut ratio = q as f32;
            if q < read_f64(rdata::F64_0_05) {
                ratio = 0.05;
            }
            if ratio as f64 > read_f64(rdata::F64_0_75) {
                ratio = 0.75;
            }
            let room = b.max_fee.wrapping_sub(b.o.fee() as i32);
            if exe::utils_random(2) != 0 {
                bid_appearance_by_ratio(b, ratio, room);
            } else {
                covered!("sx21b_2 half the room on the fee");
                b.valuation = b.valuation.wrapping_add(ftol(room as f64 * ratio as f64 * read_f32(rdata::F32_0_5) as f64));
            }
            if b.valuation > b.asking {
                b.valuation = b.asking;
            }
        }
        b.o.set_fee(b.valuation as usize);
        return BidEnd::Settle;
    }
    let rival = b.diff as f64 * read_f64(rdata::F64_1_2);
    if f < rival {
        covered!("sx21b_2 fee raised over the rival bid");
        b.o.set_fee(ftol(rival) as usize);
        if b.o.fee() as i32 > b.valuation {
            return BidEnd::Drop;
        }
    }
    BidEnd::Settle
}

/// The money: the buyer's transfer budget must cover the fee (or no bid). An active release clause below 1.05 times
/// the fee settles it: no clauses and the release fee. Otherwise, for no slot or a player slot,
/// `restructure_fee_into_clauses(player, seller, club)`.
pub(crate) unsafe fn bid_afford(b: &mut Bid) -> BidEnd {
    let fin = exe::financetable_get_club_finance(read_usize(G_FINANCE_TABLE), b.club);
    if exe::finance_get_transfer_budget(fin, b.player.addr() as u32, 0, 0usize, 1, 0) < b.o.fee() as i32 as i64 {
        covered!("sx21b_2 the buyer cannot afford it");
        return BidEnd::Fail;
    }
    let c = b.contract;
    if c != 0 && exe::staff_contract_has_active_release_clause(c) != 0 {
        if (Contract(c).release_fee() as i32 as f64) < b.o.fee() as i32 as f64 * read_f64(rdata::F64_1_05) {
            covered!("sx21b_2 the release fee is paid");
            b.o.set_appearance_fee(0);
            b.o.set_international_fee(0);
            b.o.set_sell_on_percent(0);
            b.o.set_fee(Contract(c).release_fee());
        }
    } else if b.slot == 0 || read_u8(b.slot) == 0xb {
        let restructure: unsafe extern "thiscall" fn(usize, usize, usize, usize) = core::mem::transmute(FN_TRANSFER_OFFER_RESTRUCTURE_FEE_INTO_CLAUSES);
        restructure(b.o.addr(), b.player.addr(), b.seller.addr(), b.club.addr());
    }
    BidEnd::Settle
}

/// The last checks of a bid: the ceiling (5000 for a ceiling under 5000 and a player with a value); when the move
/// happens (`offer::COMPLETION_TIMING`: 3 at the contract's end for a pre-contract, 5 with a compensation fee when the
/// FIFA protected period does not apply); `exe::transfer_manager_can_sign_player` (a refusal other than 9: no bid);
/// the timing 0 for a signable player without a contract offer, otherwise 1 for timing 0 and 4 for timing 3; no club
/// of the contract makes it a pre-contract, which pays the compensation fee unless the timing is 5.
pub(crate) unsafe fn bid_finish(b: &mut Bid) -> u32 {
    let ceiling = b.max_fee;
    if ceiling != -1 {
        let limit = if ceiling < 0x1388 && b.player.value() as i32 > 0 { 0x1388 } else { ceiling };
        if limit > -1 && b.o.fee() as i32 > limit {
            return bid_drop(b);
        }
    }
    let mut date = [read_u32(G_CURRENT_DATE), read_u32(G_CURRENT_DATE + 4)];
    let date_addr = date.as_mut_ptr() as usize;
    let out = b.out;
    let tm = read_usize(G_TRANSFER_MANAGER);
    let has_offer = !out.is_null() && *out != 0;
    let player_job = || exe::database_is_player_job(b.player.job_for_club() as i8) != 0;
    if has_offer && player_job() && b.contract != 0 {
        covered!("sx21b_2 pre-contract timing");
        b.o.set_completion_timing((b.o.completion_timing() & 0xf3) | 3);
        let mut tmp = [0u8; 8];
        exe::date_operator_3d(date_addr, tmp.as_mut_ptr() as usize, b.contract + contract::CONTRACT_EXPIRES);
        if exe::staff_contract_check_fifa_protected_period(b.contract, b.club, 0usize, 0usize) == 0 {
            b.o.set_fee(exe::transfer_manager_calc_compensation_fee(tm, b.player, b.club, 0) as usize);
            b.o.set_completion_timing((b.o.completion_timing() & 0xf5) | 5);
        }
    }
    let seller = contract_club_of(b.player.addr());
    let mut refusal = 0u16;
    let ok = exe::transfer_manager_can_sign_player(tm, b.club, date_addr, b.player, seller, 1, &mut refusal);
    if ok == 0 && refusal != 9 {
        covered!("sx21b_2 the club cannot sign him");
        if !out.is_null() {
            if *out != 0 {
                exe::crt_operator_delete(*out);
            }
            *out = 0;
        }
        return 0;
    }
    let has_offer = !out.is_null() && *out != 0;
    if !has_offer && player_job() && ok != 0 {
        b.o.set_completion_timing(b.o.completion_timing() & 0xf0);
    } else if player_job() {
        let t = b.o.completion_timing();
        if t & 0xf == 0 {
            b.o.set_completion_timing((t & 0xf1) | 1);
        } else if t & 0xf == 3 {
            b.o.set_completion_timing((t & 0xf4) | 4);
        }
    }
    if contract_club_of(b.player.addr()) == 0 {
        covered!("sx21b_2 no club: pre-contract");
        b.o.set_pre_contract(1);
    }
    if b.o.pre_contract() != 0 && b.o.completion_timing() & 0xf != 5 {
        b.o.set_fee(exe::transfer_manager_calc_compensation_fee(tm, b.player, b.club, 1) as usize);
    }
    1
}

/// No bid: the contract offer (`*out`) is freed and cleared; 0.
pub(crate) unsafe fn bid_drop(b: &mut Bid) -> u32 {
    if !b.out.is_null() {
        if *b.out != 0 {
            exe::crt_operator_delete(*b.out);
        }
        *b.out = 0;
    }
    0
}

/// A computer club's bid: the pre-contract or the worked-out fee (see `transfer_offer_build_bid`).
pub(crate) unsafe fn bid_by_computer(b: &mut Bid) -> BidEnd {
    let sm = read_usize(read_usize(G_TRANSFER_MANAGER) + transfer_manager_fields::SHORTLIST_MANAGER);
    let mut compensation = 0i32;
    let deal = exe::shortlist_manager_is_compensation_deal(sm, b.slot, b.contract, b.club, &mut compensation);
    let free = deal == 0 || exe::transfer_manager_player_club_uses_bosman(read_usize(G_TRANSFER_MANAGER), b.player) != 0;
    if b.slot != 0 && free {
        let c = Contract(b.contract);
        let held = !c.is_null() && read_u8(b.slot) == 0xb && !matches!(c.contract_type() & 0x3f, 1 | 3 | 5);
        if !(held && deal == 0) {
            return bid_pre_contract(b);
        }
    }
    // 0x8e644d: the club of the player's contract, whatever its type (a type-5 contract too); only the last checks
    // (0x8e762b, 0x8e7706) leave type 5 out (batch 356's real game)
    b.seller = game_club_of_contract(game_get_contract_and_store(b.player.addr()));
    if let BidEnd::Fail = bid_asking_price(b) {
        return BidEnd::Fail;
    }
    bid_valuation(b);
    b.o.set_fee(b.asking as usize);
    bid_spread_fee(b);
    match bid_fee_under_ceiling(b) {
        BidEnd::Settle => {}
        end => return end,
    }
    match bid_settle_fee(b) {
        BidEnd::Settle => {}
        end => return end,
    }
    bid_afford(b)
}

/// `(utils_random(n) + add) * mul` in a byte, as the original's `inc al` / `imul cl`.
pub(crate) unsafe fn bid_draw(n: i32, add: u8, mul: u8) -> i8 {
    (exe::utils_random(n) as u8).wrapping_add(add).wrapping_mul(mul) as i8
}

/// A games clause worth `r` percent of the fee, grown by the games it waits for: `r * fee / (100 - games * 2/3)`.
pub(crate) unsafe fn bid_clause_amount(r: i32, fee: i32, games: i8) -> i32 {
    ftol(r as f64 * fee as f64 / (read_f64(rdata::F64_100) - games as f64 * read_f64(rdata::F64_0_6666666667)))
}

/// The exchange players of the copied bid, again: a new list with those still the buyer's (`club` of the contract),
/// not on loan nor on a type-5 contract, in a player job (`job_for_club()` 0xb), and either in no other offer or in a
/// single exchange offer that is for this same target; each node is copied with its byte +4 cleared. An empty list is
/// freed.
pub(crate) unsafe fn bid_rebuild_exchange_list(b: &mut Bid, existing: usize) {
    let existing = Offer(existing);
    let o = Offer(b.o.addr());
    let mut deals = [0u8; 0x10];
    let deals_list = deals.as_mut_ptr() as usize;
    exe::new_llist(deals_list);
    let fresh = exe::crt_operator_new(0xe);
    write_usize(o.addr() + offer::EXCHANGE_PLAYERS, if fresh != 0 { exe::new_llist(fresh) } else { 0 });
    let old = existing.exchange_players();
    old.set_cursor(old.head());
    loop {
        let d = exe::llist_get_next(old);
        if d == 0 {
            break;
        }
        let pl = staff_at(read_i32(d) as isize);
        if game_club_of_contract(game_get_contract_and_store(pl.addr())).addr() != b.club.addr() {
            continue;
        }
        if exe::contract_manager_get_loan_contract(read_usize(G_CONTRACT_MANAGER), pl) != 0 {
            continue;
        }
        let c = Contract(game_get_contract_and_store(pl.addr()));
        if !c.is_null() && c.contract_type() & 0x3f == 5 {
            continue;
        }
        if pl.job_for_club() != 0xb {
            continue;
        }
        let tm = read_usize(G_TRANSFER_MANAGER);
        if exe::transfer_manager_get_offers_for_player(tm, pl, 0usize, 0) != 0 || exe::transfer_manager_get_exchange_offers_for_player(tm, pl, deals_list) != 0 {
            let dl = Llist(deals_list);
            if dl.count() != 1 {
                continue;
            }
            dl.set_cursor(dl.head());
            let e = exe::llist_get_next(dl);
            let other = Offer(read_usize(exe::transfer_manager_get_offer_slot(tm, read_i32(e))));
            if (other.target_staff_id() as u32) != read_u32(b.player.addr()) {
                continue;
            }
        }
        covered!("sx21b_2 exchange player kept");
        let mut node = [0u8; 7];
        core::ptr::copy_nonoverlapping(d as *const u8, node.as_mut_ptr(), 7);
        node[4] = 0;
        exe::llist_add_tail(o.exchange_players().addr(), node.as_mut_ptr() as usize, 7);
    }
    let list = o.exchange_players().addr();
    if read_u16(list) == 0 {
        if list != 0 {
            exe::drop_llist(list);
            exe::crt_operator_delete(list);
        }
        write_usize(o.addr() + offer::EXCHANGE_PLAYERS, 0);
    }
    exe::drop_llist(deals_list);
}

/// The international clause of a capped-to-be player: a nation above 5000 reputation, fewer than 5 caps, and either a
/// home reputation that makes him a candidate (`nation reputation < home reputation * 10/13`) or a national team job;
/// under `utils_random(4) + 25` years: one cap and 5 to 10% of the fee for an uncapped player one time in 5, else 10
/// caps and 5 to 15%.
pub(crate) unsafe fn bid_international_clause(b: &mut Bid) {
    let p = b.player;
    let nation = p.nation();
    let reputation = nation.reputation();
    if reputation <= 0x1388 || p.int_apps() >= 5 {
        return;
    }
    if !((reputation as f64) < p.player().home_reputation() as f64 * read_f64(rdata::F64_0_7692307692)) { // 10/13
        let job = p.national_job();
        if job.addr() == 0 || exe::club_is_national_team(job) == 0 {
            return;
        }
    }
    if p.age() as i8 as i32 >= exe::utils_random(4) + 0x19 {
        return;
    }
    b.clauses_set = true;
    let fee = b.o.fee() as i32;
    if p.int_apps() == 0 && exe::utils_random(5) == 0 {
        covered!("sx21b_2 one-cap clause");
        let r = exe::utils_random(6) + 5;
        b.o.set_international_fee(ftol(r as f64 * fee as f64 * read_f64(rdata::F64_0_01)) as usize);
        b.o.set_international_games(1);
    } else {
        let r = exe::utils_random(0xb) + 5;
        b.o.set_international_fee(ftol(r as f64 * fee as f64 * read_f64(rdata::F64_0_01)) as usize);
        b.o.set_international_games(0xa); // sx21b_2: ten caps
    }
}

/// The clauses of a bid cut down to the ceiling while the asking price stays within reach: the international clause;
/// an appearance clause when the international one is below `utils_random(fee / 8)`, for a slot of type 0xa, one time
/// in 2; a sell-on share (5 to 25%, the lower of two draws) when both clauses are below another such draw, for a slot
/// of type 0xa or a player under `28 - utils_random(20)`; with none of the three, an appearance clause when a draw on
/// the slot's price beats one on 67% of its valuation.
pub(crate) unsafe fn bid_clauses_within_reach(b: &mut Bid) {
    bid_international_clause(b);
    let fee = b.o.fee() as i32;
    if (b.o.international_fee() as i32) < exe::utils_random(fee / 8) && b.slot_type() == 0xa && exe::utils_random(2) != 0 {
        covered!("sx21b_2 appearance clause within reach");
        b.clauses_set = true;
        let games = bid_draw(5, 1, 10);
        b.o.set_appearance_games(games as u8);
        let r = exe::utils_random(0xb) + 5;
        b.o.set_appearance_fee(bid_clause_amount(r, fee, games) as usize);
    }
    let clauses = (b.o.appearance_fee() as i32).wrapping_add(b.o.international_fee() as i32);
    if clauses < exe::utils_random(fee / 8) && (b.slot_type() == 0xa || (b.player.age() as i8 as i32) < 0x1c - exe::utils_random(0x14)) {
        covered!("sx21b_2 sell-on share within reach");
        b.clauses_set = true;
        let first = bid_draw(5, 1, 5);
        let second = bid_draw(5, 1, 5);
        b.o.set_sell_on_percent(core::cmp::min(first, second) as u8);
    }
    if b.o.international_fee() != 0 || b.o.appearance_fee() != 0 || b.o.sell_on_percent() != 0 {
        return;
    }
    let s = ShortlistSlot(b.slot);
    let on_valuation = exe::utils_random(ftol(s.valuation() as f64 * read_f64(rdata::F64_0_67)));
    if exe::utils_random(s.price()) > on_valuation {
        covered!("sx21b_2 appearance clause on the slot's price");
        b.clauses_set = true;
        let games = bid_draw(5, 1, 10);
        b.o.set_appearance_games(games as u8);
        let r = exe::utils_random(0xb) + 5;
        b.o.set_appearance_fee(bid_clause_amount(r, fee, games) as usize);
    }
}

/// The share picked from two draws: the higher when 75% of the asking price is below `against`, else the lower.
pub(crate) unsafe fn bid_pick_share(b: &Bid, first: i8, second: i8, against: f64) -> (i8, bool) {
    let higher = b.asking as f64 * read_f64(rdata::F64_0_75) < against;
    (if higher { core::cmp::max(first, second) } else { core::cmp::min(first, second) }, higher)
}

/// The appearance clause cut to `games * 30000 + asking`, or to `clause * diff / max(asking, 10000)` when lower.
pub(crate) unsafe fn bid_cap_appearance(b: &Bid) {
    let floor = core::cmp::max(b.asking, 0x2710);
    let games = b.o.appearance_games() as i8 as i32;
    let by_games = games.wrapping_mul(30000).wrapping_add(b.asking);
    let by_terms = (b.o.appearance_fee() as i32).wrapping_mul(b.diff) / floor;
    b.o.set_appearance_fee(core::cmp::min(by_games, by_terms) as usize);
}

/// The games clause from the slot's price ratio: `10 / ratio * 0.1` games in tens, between 20 and 100 and then in
/// tens between 10 and 50; the amount is the room to the ceiling times the ratio, at most `games * 30000`.
pub(crate) unsafe fn bid_appearance_by_ratio(b: &mut Bid, ratio: f32, room: i32) {
    covered!("sx21b_2 appearance clause by the price ratio");
    let g = ftol(read_f32(rdata::F32_10) as f64 / ratio as f64 * read_f32(rdata::F32_0_1000000015) as f64) as i8 as i32 * 10;
    let g = g.clamp(0x14, 0x64) as u8 as i8 as i32;
    let games = ((g / 10) * 10).clamp(0xa, 0x32);
    b.o.set_appearance_games(games as u8);
    let amount = room as f64 * ratio as f64;
    let cap = games.wrapping_mul(30000) as f32;
    b.o.set_appearance_fee(ftol(if amount < cap as f64 { amount } else { cap as f64 }) as usize);
}

/// Clauses for a fee well above the valuation (set before giving up on this round): a candidate international: 75% of
/// the fee after 10 caps, an appearance clause after 30 to 70 games (5 to 15%) and a share (0 to 25%, the lower of two
/// draws); an uncapped player: an appearance clause after 10 to 50 games (10 to 20%) and a share (0 to 25%); any other
/// player: an appearance clause after 30 to 50 games (5 to 15%) and a share (5 to 25%).
pub(crate) unsafe fn bid_clauses_for_next_round(b: &mut Bid, fee: i32) {
    let p = b.player;
    let reputation = p.nation().reputation();
    let (games, r, first, second);
    if reputation > 0x1388 && p.int_apps() == 0 {
        let job = p.national_job();
        if (reputation as f64) < p.player().home_reputation() as f64 * read_f64(rdata::F64_0_7692307692) || (job.addr() != 0 && exe::club_is_national_team(job) != 0) {
            covered!("sx21b_2 next round: international clause");
            b.o.set_international_fee(ftol(fee as f64 * read_f64(rdata::F64_0_75)) as usize);
            b.o.set_international_games(0xa);
            games = bid_draw(5, 3, 10);
            b.o.set_appearance_games(games as u8);
            r = exe::utils_random(0xb) + 5;
        } else {
            games = bid_draw(5, 1, 10);
            b.o.set_appearance_games(games as u8);
            r = exe::utils_random(0xb) + 0xa;
        }
        b.o.set_appearance_fee(bid_clause_amount(r, fee, games) as usize);
        first = exe::utils_random(6).wrapping_mul(5) as i8;
        second = exe::utils_random(6).wrapping_mul(5) as i8;
    } else {
        covered!("sx21b_2 next round: other player");
        games = bid_draw(3, 3, 10);
        b.o.set_appearance_games(games as u8);
        r = exe::utils_random(0xb) + 5;
        b.o.set_appearance_fee(bid_clause_amount(r, fee, games) as usize);
        first = bid_draw(5, 1, 5);
        second = bid_draw(5, 1, 5);
    }
    b.o.set_sell_on_percent(core::cmp::min(first, second) as u8);
}

/// `TRANSFER_MANAGER::find_highest_offer_for_player` (thiscall(player, club), ret 8; Rust, hooked).
pub(crate) const FN_TRANSFER_MANAGER_FIND_HIGHEST_OFFER_FOR_PLAYER: usize = 0x8cc930;

/// `TRANSFER_OFFER::restructure_fee_into_clauses` (thiscall(player, seller, club), ret 0xc; item sx21b_1).
pub(crate) const FN_TRANSFER_OFFER_RESTRUCTURE_FEE_INTO_CLAUSES: usize = 0x8e8330;

/// Where a piece of `build_bid` leaves it.
pub(crate) enum BidEnd {
    /// The bid is made (the last checks run).
    Settle,
    /// No bid: the contract offer (`*out`) is freed and cleared, 0.
    Drop,
    /// No bid: 0, `*out` left as it is.
    Fail,
}

/// Builds a transfer offer as a bid (the offer screens).
///
/// `TRANSFER_OFFER::TRANSFER_OFFER(a1..a5)`: the Date at `offer::DUE_DATE` (`exe::date_date_54a110`), then
/// `exe::transfer_offer_build_bid` with the five arguments and a last 0. Returns the offer.
/// Original: `TRANSFER_OFFER::TRANSFER_OFFER` (0x8e56a0, transfer_offer.cpp, thiscall, ret 0x14).
pub(crate) unsafe extern "thiscall" fn construct_transfer_offer_bid(this: usize, a1: usize, a2: usize, a3: usize, a4: u32, a5: u32) -> usize {
    let this = Offer(this);
    covered!("sx21_36 bid offer built");
    exe::date_date_54a110(this.addr() + offer::DUE_DATE);
    exe::transfer_offer_build_bid(this, a1, a2, a3, a4, a5, core::ptr::null_mut()); // sx21_36: no terms out
    this.addr()
}

/// Comparer for `construct_transfer_offer_bid`: only the original (the bid draws and builds a contract offer).
pub(crate) unsafe extern "thiscall" fn compare_construct_transfer_offer_bid(this: usize, a1: usize, a2: usize, a3: usize, a4: u32, a5: u32) -> usize {
    original_fn::<unsafe extern "thiscall" fn(usize, usize, usize, usize, u32, u32) -> usize>(IDX_CONSTRUCT_TRANSFER_OFFER_BID)(this, a1, a2, a3, a4, a5)
}

/// Whether two offers have the same terms: the fee, the clauses, the sell-on share, the instalments, the completion
/// timing and the exchange players.
///
/// `TRANSFER_OFFER::has_same_terms(other)`, from the offer screens. The amounts are compared as displayed
/// (`exe::cash_get_display_amount` with flags 4). The fees differ: 0. The appearance clause (amount or games) differs and
/// either amount is positive: 0; the same for the international clause. The `offer.sell_on_percent()` differs and
/// either is positive: 0; the same for `offer.instalments()`. The low nibble of `offer.completion_timing()` differs: 0.
/// Exchange players: neither has a list, 1; only one has a list, or the counts differ, 0; each of the other offer's
/// players (walked with `exe::llist_get_next`) must be in this offer's list (searched from its head each time), else
/// 0; otherwise 1.
/// Original: `TRANSFER_OFFER::has_same_terms` (0x8e7f70, transfer_offer.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn transfer_offer_has_same_terms(this: usize, other: usize) -> u32 {
    let (a, b) = (Offer(this), Offer(other));
    let shown = |v: usize| {
        let cash = v as u32;
        exe::cash_get_display_amount(&cash as *const u32, 4)
    };
    if shown(b.fee()) != shown(a.fee()) {
        return 0;
    }
    if (shown(b.appearance_fee()) != shown(a.appearance_fee()) || b.appearance_games() != a.appearance_games())
        && ((b.appearance_fee() as i32) > 0 || (a.appearance_fee() as i32) > 0) {
        return 0;
    }
    if (shown(b.international_fee()) != shown(a.international_fee()) || b.international_games() != a.international_games())
        && ((b.international_fee() as i32) > 0 || (a.international_fee() as i32) > 0) {
        return 0;
    }
    let differs = |x: u8, y: u8| x != y && ((x as i8) > 0 || (y as i8) > 0);
    if differs(b.sell_on_percent(), a.sell_on_percent()) || differs(b.instalments(), a.instalments()) {
        return 0;
    }
    if (b.completion_timing() ^ a.completion_timing()) & 0xf != 0 { // sx21_36: the completion timing
        return 0;
    }
    let (lb, la) = (b.exchange_players().addr(), a.exchange_players().addr());
    if lb == 0 || la == 0 {
        return (lb == 0 && la == 0) as u32;
    }
    if read_u16(lb + llist::COUNT) != read_u16(la + llist::COUNT) {
        return 0;
    }
    write_u32(lb + llist::CURSOR, read_u32(lb + llist::HEAD));
    loop {
        let x = exe::llist_get_next(lb);
        if x == 0 {
            break;
        }
        write_u32(la + llist::CURSOR, read_u32(la + llist::HEAD));
        loop {
            let y = exe::llist_get_next(la);
            if y == 0 {
                return 0;
            }
            if read_u32(x) == read_u32(y) {
                break;
            }
        }
    }
    covered!("sx21_36 same terms");
    1
}

/// Comparer for `transfer_offer_has_same_terms`: the answer of both.
pub(crate) unsafe extern "thiscall" fn compare_transfer_offer_has_same_terms(this: usize, other: usize) -> u32 {
    let r = original_fn::<unsafe extern "thiscall" fn(usize, usize) -> u32>(IDX_TRANSFER_OFFER_HAS_SAME_TERMS)(this, other);
    let c = transfer_offer_has_same_terms(this, other);
    SCOREBOARD.record(r == c, || format!("transfer_offer_has_same_terms(offer {:#x}, other {:#x}) original={} rust={}", this, other, r, c));
    r
}

/// Takes a player out of an offer's exchange list: the fee grows by his value and his count of offers he is part of
/// goes down.
///
/// `TRANSFER_OFFER::remove_exchange_player(player)`. Without an exchange list: the transfer_offer.cpp line 0x677 box.
/// Otherwise each entry with his id is taken out (`exe::llist_remove`, the walk going on with `exe::llist_get_next`);
/// an emptied list is cleared and freed (`exe::llist_clear`, `exe::crt_operator_delete`) and `offer::EXCHANGE_PLAYERS`
/// set to 0. The fee (`offer::FEE`) grows by his valuation (`exe::contract_manager_calc_player_value(.., player, his
/// club, 0, -1, 0)`, his club the club of his contract, kept in `G_CONTRACT_LOOKUP_RESULT`), and byte +2 of his 8-byte
/// record in the transfer manager's `transfer_manager_fields::PERSON_FLAGS` [inference: the offers he is an exchange
/// player in] goes down by one.
/// Original: `TRANSFER_OFFER::remove_exchange_player` (0x8e81a0, transfer_offer.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn transfer_offer_remove_exchange_player(this: usize, player: usize) {
    let this = Offer(this);
    let o = this;
    let list = o.exchange_players().addr();
    if list == 0 {
        show_error_at(0xa9e318, 0x677);
        return;
    }
    covered!("sx21_36 exchange player removed");
    write_u32(list + llist::CURSOR, read_u32(list + llist::HEAD));
    loop {
        let d = exe::llist_get_next(list);
        if d == 0 {
            break;
        }
        if read_u32(d) == read_u32(player) {
            exe::llist_remove(list, d);
        }
    }
    let list = o.exchange_players().addr();
    if read_u16(list + llist::COUNT) == 0 {
        exe::llist_clear(list);
        exe::crt_operator_delete(list);
        write_u32(this.addr() + offer::EXCHANGE_PLAYERS, 0);
    }
    let club = game_club_of_contract(game_get_contract_and_store(player));
    let value = exe::contract_manager_calc_player_value(read_usize(G_CONTRACT_MANAGER), player, club, 0, -1, 0);
    o.set_fee((o.fee() as i32).wrapping_add(value) as usize); // sx21_36: his value goes into the fee
    let count = read_usize(read_usize(G_TRANSFER_MANAGER) + transfer_manager_fields::PERSON_FLAGS) + read_usize(player) * 8 + 2;
    write_u8(count, read_u8(count).wrapping_sub(1));
}

/// Comparer for `transfer_offer_remove_exchange_player`: only the original (it frees the list); the fee and the count
/// are left to the career.
pub(crate) unsafe extern "thiscall" fn compare_transfer_offer_remove_exchange_player(this: usize, player: usize) {
    original_fn::<unsafe extern "thiscall" fn(usize, usize)>(IDX_TRANSFER_OFFER_REMOVE_EXCHANGE_PLAYER)(this, player)
}
