use super::*;

/// Common start of the Scottish/Irish/Spanish loan rules: None (allowed) without contract or contract club, else the
/// owning club via a second contract lookup (0 if not found).
pub(crate) unsafe fn loan_owner_club(player: usize) -> Option<usize> {
    let c = game_get_contract_and_store(player);
    if c == 0 || england_rules_club_of_contract(Contract(c)) == 0 {
        return None;
    }
    let c2 = game_get_contract_and_store(player);
    Some(if c2 != 0 { england_rules_club_of_contract(Contract(c2)) } else { 0 })
}

/// Loan refusal "outside the window" (reason 9) with the rules nation's adjective (+0xa) in the message.
pub(crate) unsafe fn refuse_outside_window(this: usize, msg: usize, reason: *mut u16) -> u32 {
    if msg != 0 {
        // 0x6181d0: push 2; push 100; push buffer; push nation; add esp, 0x10 -> cdecl
        let adjective: unsafe extern "C" fn(usize, *mut u8, u32, u32) = core::mem::transmute(FN_NATION_GET_NATIONALITY_ADJECTIVE);
        // 0x66f4e0: push ...; push format; push destination; add esp, 0x14 -> variadic cdecl
        let text: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_LANGLIB_SPRINTF);
        let mut buf = [0u8; 100];
        adjective(read_usize(this + transfer_rules::NATION_ID), buf.as_mut_ptr(), 100, 2);
        text(msg, 0x987d38, 100, 100, buf.as_ptr());
    }
    if !reason.is_null() {
        *reason = 9;
    }
    0
}

/// Loan refusal with reason m and text formato built from the record's byte +0x37 and name at +4.
pub(crate) unsafe fn refuse_loan(msg: usize, reason: *mut u16, formato: usize, r: usize, m: u16) -> u32 {
    let r = Nation(r);
    if msg != 0 {
        let text: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_LANGLIB_SPRINTF);
        let g = r.gender_name() as i8 as i32;
        text(msg, formato, g, g, r.addr() + 4);
    }
    if !reason.is_null() {
        *reason = m;
    }
    0
}

/// refuses (0x1d) between two clubs of the same Scottish division
/// Original: `SCOTLAND_RULES::can_loan_player` (0x7f6650, scotland_rules.cpp, thiscall, ret 0x10).
pub(crate) unsafe extern "thiscall" fn scotland_rules_can_loan_player(_this: usize, club: usize, player: usize, msg: usize, reason: *mut u16) -> u32 {
    let club = Club(club);
    let owner = Club(match loan_owner_club(player) {
        None => return 1,
        Some(d) => d,
    });
    let comp = club.division().addr();
    if comp == owner.division().addr() && comp != 0 && read_usize(comp) == read_usize(KEY_CLUB_COMP_SCOTTISH_PREMIER_DIVISION) && !on(Opt::TopDivisionLoans) {
        covered!("cqe_6 scotland same division");
        let r = read_usize(G_CLUB_COMP_TABLE).wrapping_add(read_usize(KEY_CLUB_COMP_SCOTTISH_PREMIER_DIVISION).wrapping_mul(0x6b));
        return refuse_loan(msg, reason, 0x9c4590, r, 0x1d);
    }
    1
}

/// Returns the Scottish loan period: it starts next month; under 22 it ends in the season end exe::date_get_month(this
/// year or next), otherwise three months later.
///
/// `SCOTLAND_RULES::get_loan_period(a1, a2, start_month, start_year, end_month, end_year, player)`: it starts in the
/// following month; the end is the season end month of nation a1 (`exe::contract_manager_season_end_month` on
/// [`G_CONTRACT_MANAGER`]) for those under 22 (`age()`), this year if the start comes before it, otherwise the
/// following year; for the others, three months after the start.
/// Original: `SCOTLAND_RULES::get_loan_period` (0x7f6530, scotland_rules.cpp, thiscall, ret 0x1c).
pub(crate) unsafe extern "thiscall" fn scotland_rules_get_loan_period(_this: usize, a1: usize, _a2: u32, start_month: *mut i8, start_year: *mut i16, end_month: *mut i8, end_year: *mut i16, player: usize) {
    let player = Staff(player);
    // 0x54cfb0: mov ecx, 0xae2c90 -> thiscall, ret 0
    *start_month = (exe::date_get_month(G_CURRENT_DATE) as i8).wrapping_add(1);
    *start_year = read_i16(G_CURRENT_DATE_YEAR);
    if *start_month > 0xb {
        *start_month = (*start_month).wrapping_sub(0xc);
        *start_year = (*start_year).wrapping_add(1);
    }
    // 0x4d45f0: push a1; mov ecx, [0xae1050] -> thiscall, ret 4 (the month the season ends)
    let e = exe::contract_manager_season_end_month(read_usize(G_CONTRACT_MANAGER), a1) as i8;
    *end_month = e;
    if on(Opt::LoansToSeasonEnd) || ((player.age() as u8) as i8) < 0x16 {
        covered!("cqe_6 scotland until end of season");
        if *start_month < e {
            *end_year = *start_year;
        } else {
            *end_year = read_i16(G_CURRENT_DATE_YEAR).wrapping_add(1);
        }
        return;
    }
    *end_month = (*start_month).wrapping_add(3);
    *end_year = *start_year;
    if *end_month > 0xb {
        *end_month = (*end_month).wrapping_sub(0xc);
        *end_year = (*end_year).wrapping_add(1);
    }
}

/// Constructs the Scottish transfer rules (rule 21): one window, from 30 May (moved to the Saturday [inference]) to 30
/// March (moved to the Thursday [inference]); dword `transfer_rules::SKIP_CONTRACT_TYPE_5_INELIGIBILITY` = 1.
///
/// `SCOTLAND_RULES::SCOTLAND_RULES`; SEH frame only for the `new`, no destructor on the normal path. The Scotland
/// transfer rules (rule 21): the base (`exe::new_transfer_rules`, through `construct_nation_rules`), the vtable
/// 0x96f838, 1 window from `SCOTLAND_TRANSFER_WINDOWS` and dword `transfer_rules::SKIP_CONTRACT_TYPE_5_INELIGIBILITY` =
/// 1. Returns the object.
/// Original: `SCOTLAND_RULES::SCOTLAND_RULES` (0x7f6390, scotland_rules.cpp, thiscall, ret 0x14).
pub(crate) unsafe extern "thiscall" fn construct_scotland_rules(this: usize, a1: u32, a2: u32, a3: u32, a4: u32, a5: u32) -> usize {
    covered!("cqk_3 scotland");
    construct_nation_rules(this, [a1, a2, a3, a4, a5], 0x96f838, 1, &SCOTLAND_TRANSFER_WINDOWS, 0xa7b058, 0x50);
    write_u32(this + transfer_rules::SKIP_CONTRACT_TYPE_5_INELIGIBILITY, 1);
    this
}

/// Scotland's squad limits of a match: the reserve age rule for Premier Division clubs, and an age rule in the Premier
/// Division.
///
/// `SCOTLAND_RULES::fill_squad_restrictions(fixture, out)`: the 42-byte record at 0xff. When the id of the fixture's
/// `competition()` is `KEY_CLUB_COMP_RESERVE` and the home club's `division()` is
/// `KEY_CLUB_COMP_SCOTTISH_PREMIER_DIVISION`: byte +0x16 21, +0x17 3 [inference: an age limit and how many may be
/// older] and the dword +0x26 the reserve key's value. Otherwise, when that id is the Premier Division's: byte +6 21,
/// +8 2 [inference: the same pair of the first block] and +0x26 the Premier Division key's value.
/// Original: `SCOTLAND_RULES::fill_squad_restrictions` (0x7f64c0, scotland_rules.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn scotland_rules_fill_squad_restrictions(_this: usize, fixture: usize, out: usize) {
    covered!("sx21_17 scotland squad limits");
    fill_squad_restrictions_with(out, &[]);
    let game = Fixture(fixture);
    let id = read_u32(game.competition().addr());
    let premier = read_u32(KEY_CLUB_COMP_SCOTTISH_PREMIER_DIVISION);
    if id == read_u32(KEY_CLUB_COMP_RESERVE) {
        let division = game.home_club().division().addr();
        if division != 0 && read_u32(division) == premier {
            write_u8(out + 0x16, 0x15);
            write_u8(out + 0x17, 3); // sx21_17: three older reserves
            write_u32(out + 0x26, read_u32(KEY_CLUB_COMP_RESERVE));
            return;
        }
    }
    if id == premier {
        write_u8(out + 6, 0x15);
        write_u8(out + 8, 2); // sx21_17: two in the Premier Division
        write_u32(out + 0x26, read_u32(KEY_CLUB_COMP_SCOTTISH_PREMIER_DIVISION));
    }
}

/// Comparer for `scotland_rules_fill_squad_restrictions`.
pub(crate) unsafe extern "thiscall" fn compare_scotland_rules_fill_squad_restrictions(this: usize, fixture: usize, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, usize)>(IDX_SCOTLAND_RULES_FILL_SQUAD_RESTRICTIONS);
    compare_squad_restrictions("scotland_rules_fill_squad_restrictions", o, scotland_rules_fill_squad_restrictions, this, fixture, out);
}

/// Why a player may not play a Scottish match, or 0: cup-tied in the Scottish Cup or the League Cup before the round
/// two after his last appearance (1), else the base rules.
///
/// `SCOTLAND_RULES::get_ineligibility_code(player, fixture)`, the vtable slot
/// `transfer_rules_vtable::GET_INELIGIBILITY_CODE` of Scotland: in `KEY_CLUB_COMP_SCOTTISH_CUP` or
/// `KEY_CLUB_COMP_SCOTTISH_LEAGUE_CUP`, a player who played that cup for another club (`cup_tied_entry`) gets 1 while
/// the fixture's `round_number()` is below the entry's byte +0x1c (signed) [inference: the last round he played] plus
/// 2; any other case, the base answer (`base_ineligibility_code`).
/// Original: `SCOTLAND_RULES::get_ineligibility_code` (0x7f65d0, scotland_rules.cpp, thiscall, ret 8, al).
pub(crate) unsafe extern "thiscall" fn scotland_rules_get_ineligibility_code(this: usize, player: usize, fixture: usize) -> u32 {
    let entry = cup_tied_entry(player, fixture, &[KEY_CLUB_COMP_SCOTTISH_CUP, KEY_CLUB_COMP_SCOTTISH_LEAGUE_CUP]);
    if entry != 0 && (Fixture(fixture).round_number() as i32) < read_u8(entry + comp_stats_player::NEW_MARK) as i8 as i32 + 2 { // sx21_17: two rounds later
        covered!("sx21_17 scotland cup-tied");
        return 1;
    }
    base_ineligibility_code(this, player, fixture)
}

/// Comparer for `scotland_rules_get_ineligibility_code` (`compare_ineligibility`).
pub(crate) unsafe extern "thiscall" fn compare_scotland_rules_get_ineligibility_code(this: usize, player: usize, fixture: usize) -> u32 {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, usize) -> u32>(IDX_SCOTLAND_RULES_GET_INELIGIBILITY_CODE);
    compare_ineligibility("scotland_rules_get_ineligibility_code", o, scotland_rules_get_ineligibility_code, this, player, fixture)
}
