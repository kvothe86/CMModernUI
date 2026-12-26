use super::*;

/// Sets the transfer windows: `+8` = the number of windows, and the table allocated into `+4`.
///
/// The table (`t`) holds 6-byte dates: `+0` the rule, `+1` the window number, `+2` the weekday the date moves to (0xff
/// none) [inference], `+3` the day, `+4` the month (0 = January), `+5` 1 at the start of the window and 0 at the end;
/// two dates per window. Allocated via `0x944e46`; out of memory, the box of line `linha` of source file `arquivo`.
pub(crate) unsafe fn set_transfer_windows(this: usize, n: u8, t: &[[u8; 6]], file: usize, row: u32) {
    write_u8(this + 8, n);
    let j = exe::crt_malloc((t.len() * 6) as u32);
    write_u32(this + 4, j as u32);
    if j == 0 {
        show_error_at(file, row);
        return;
    }
    for (k, r) in t.iter().enumerate() {
        core::ptr::copy_nonoverlapping(r.as_ptr(), (j + k * 6) as *mut u8, 6);
    }
}

/// Side-by-side comparer for transfer rules constructors: original on the object, copy on a scratch copy; fields and
/// windows must match.
pub(crate) unsafe fn compare_transfer_rules_ctor(name: &str, this: usize, o: impl FnOnce(), c: impl FnOnce(usize)) {
    let mut s = [0u8; 0x20];
    core::ptr::copy_nonoverlapping(this as *const u8, s.as_mut_ptr(), 0x19);
    o();
    let r = s.as_mut_ptr() as usize;
    c(r);
    let a = core::slice::from_raw_parts(this as *const u8, 0x19);
    let fields = a[..4] == s[..4] && a[8..] == s[8..0x19];
    let (ja, jb) = (read_u32(this + 4) as usize, read_u32(r + 4) as usize);
    let n = s[8] as usize * 12;
    let windows = if ja != 0 && jb != 0 {
        core::slice::from_raw_parts(ja as *const u8, n) == core::slice::from_raw_parts(jb as *const u8, n)
    } else {
        ja == jb
    };
    if jb != 0 {
        exe::crt_free(jb);
    }
    SCOREBOARD.record(fields && windows, || format!("{}: fields {} windows {}", name, fields, windows));
}

/// England's transfer window: from 2 June (moved to the Monday [inference]) to 26 March (moved to the Thursday
/// [inference]).
pub(crate) const ENGLAND_TRANSFER_WINDOWS: [[u8; 6]; 2] = [
    [0x07, 0x00, 0x01, 0x02, 0x05, 0x01], // cqk1: England opens in June
    [0x07, 0x00, 0x04, 0x1a, 0x02, 0x00],
];

/// the English rule (7): one transfer window, from 2 June (moved to the Monday [inference]) to 26 March (moved to the
/// Thursday [inference]); England's other rules (non-EU players, loans: 5 a season and 2 at once, same league) live in
/// the vtable 0x969f4c methods
/// Original: `ENGLAND_RULES::ENGLAND_RULES` (0x579b30, england_rules.cpp, thiscall, ret 0x14).
pub(crate) unsafe extern "thiscall" fn construct_england_rules(this: usize, a1: u32, a2: u32, a3: u32, a4: u32, a5: u32) -> usize {
    covered!("cqk_1 england");
    construct_nation_rules(this, [a1, a2, a3, a4, a5], 0x969f4c, 1, &ENGLAND_TRANSFER_WINDOWS, 0x9c4498, 0x4f);
    this
}

/// The USA's transfer window: from 7 January (moved to the Wednesday [inference]) to 15 August.
pub(crate) const USA_TRANSFER_WINDOWS: [[u8; 6]; 2] = [
    [0x19, 0x00, 0x03, 0x07, 0x00, 0x01],
    [0x19, 0x00, 0xff, 0x0f, 0x07, 0x00], // cqk1: the USA close in August
];

/// A janela da Austrália: de 11 de junho (andando para o sábado [inferência]) a 17 de abril.
pub(crate) const AUSTRALIA_TRANSFER_WINDOWS: [[u8; 6]; 2] = [
    [0x02, 0x00, 0x06, 0x0b, 0x05, 0x01], // cqk1: Australia opens in June
    [0x02, 0x00, 0xff, 0x11, 0x03, 0x00],
];

/// Club of a contract: club table + 0x245 x contract +4.
pub(crate) unsafe fn england_rules_club_of_contract(c: Contract) -> usize {
    read_usize(G_CLUB_TABLE).wrapping_add(c.club().wrapping_mul(club::SIZE))
}

/// The borrowing club's 16-byte entry in the season loans table ([[0xde1f54] + 0x91c] + id x 16; byte +0 is the count).
pub(crate) unsafe fn season_loans_entry(club: Club) -> usize {
    read_usize(read_usize(G_TRANSFER_MANAGER) + transfer_manager_fields::SEASON_LOAN_COUNTS).wrapping_add(read_usize(club.addr()).wrapping_mul(16))
}

/// Decides whether an English loan is allowed: refuses (0, with the message and the reason) between clubs of the same
/// English division (0x1d), with five loans this season (0x1e), with more than one player on loan from another club in
/// the squad (0x26) and outside the window (9); otherwise 1.
///
/// `ENGLAND_RULES::can_loan_player(club, player, msg, reason)`, through the nation's rules in
/// `TRANSFER_MANAGER::can_loan_player` (`transfer_manager_can_loan_player`). Without a contract
/// (`game_get_contract_and_store`; or without the contract's club, `england_rules_club_of_contract`): allowed. The
/// requesting club and the owner in the same English division (`KEY_CLUB_COMP_ENGLISH_PREMIER_DIVISION`): reason 0x1d.
/// Five loans in the season (the table `[[0xde1f54] + 0x91c]`, `season_loans_entry`): 0x1e. More than one player from
/// another club in the squad (the 50 slots, `club.squad()`, counted only with the player's id below `G_STAFF_COUNT`;
/// `exe::contract_manager_get_loan_contract`): 0x26. Outside the window (`exe::transfer_rules_find_open_window`): 9,
/// with the nation's adjective (`exe::nation_get_nationality_adjective`).
/// Original: `ENGLAND_RULES::can_loan_player` (0x579d60, england_rules.cpp, thiscall, ret 0x10).
pub(crate) unsafe extern "thiscall" fn england_rules_can_loan_player(this: usize, club: usize, player: usize, msg: usize, reason: *mut u16) -> u32 {
    let club = Club(club);
    // 0x66f4e0: the message text (push ...; push format; push destination; add esp, 0x14) -> variadic cdecl
    let text: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_LANGLIB_SPRINTF);
    let c = game_get_contract_and_store(player);
    if c == 0 || england_rules_club_of_contract(Contract(c)) == 0 {
        return 1;
    }
    let c2 = game_get_contract_and_store(player);
    let owner = Club(if c2 != 0 { england_rules_club_of_contract(Contract(c2)) } else { 0 });
    let comp = club.division().addr();
    if comp == owner.division().addr() && comp != 0 && read_usize(comp) == read_usize(KEY_CLUB_COMP_ENGLISH_PREMIER_DIVISION) && !on(Opt::TopDivisionLoans) {
        covered!("cqe_5 same division");
        if msg != 0 {
            let id = read_usize(KEY_CLUB_COMP_ENGLISH_PREMIER_DIVISION);
            let r = Competition(read_usize(G_CLUB_COMP_TABLE).wrapping_add(id.wrapping_mul(0x6b)));
            let g = r.gender_name() as i8 as i32;
            text(msg, 0x9c4590, g, g, r.addr() + competition::NAME);
        }
        if !reason.is_null() {
            *reason = 0x1d;
        }
        return 0;
    }
    if read_u8(season_loans_entry(club)) as i8 >= if on(Opt::TopDivisionLoans) { 9 } else { 5 } {
        // cqe5: cinco na temporada
        covered!("cqe_5 five in the season");
        if msg != 0 {
            let g = club.short_gender_name() as i8 as i32;
            text(msg, 0x9c4534, g, g, club.addr() + club::SHORT_NAME);
        }
        if !reason.is_null() {
            *reason = 0x1e;
        }
        return 0;
    }
    // 0x4cf6d0: push person; mov ecx, [0xae1050] -> thiscall, ret 4 (the loan contract)
    let mut n: i8 = 0;
    for k in 0..50usize {
        let p = club.squad(k);
        if p == 0 {
            continue;
        }
        if player != 0 && read_usize(player) as i32 >= read_usize(G_STAFF_COUNT) as i32 {
            continue;
        }
        if exe::contract_manager_get_loan_contract(read_usize(G_CONTRACT_MANAGER), p) == 0 {
            continue;
        }
        let cp = game_get_contract_and_store(p);
        let of = if cp != 0 { england_rules_club_of_contract(Contract(cp)) } else { 0 };
        if of != club.addr() {
            n = n.wrapping_add(1);
        }
    }
    if n > 1 { // cqe5: dois ao mesmo tempo
        covered!("cqe_5 two at the same time");
        if msg != 0 {
            let g = club.short_gender_name() as i8 as i32;
            text(msg, 0x9c44d4, g, g, club.addr() + club::SHORT_NAME);
        }
        if !reason.is_null() {
            *reason = 0x26;
        }
        return 0;
    }
    // 0x8e8e50: push 0; push 0xae2c90; mov ecx, edi (this) -> thiscall, ret 8 (a janela aberta hoje)
    if exe::transfer_rules_find_open_window(this, G_CURRENT_DATE, 0) != 0 {
        return 1;
    }
    covered!("cqe_5 outside the window");
    if msg != 0 {
        // 0x6181d0: push 2; push 100; push buffer; push nation; add esp, 0x10 -> cdecl (the nation’s adjective)
        let mut buf = [0u8; 100];
        exe::nation_get_nationality_adjective(read_usize(this + transfer_rules::NATION_ID), (buf.as_mut_ptr()) as *mut u8 as usize, 100, 2);
        text(msg, 0x987d38, 100, 100, buf.as_ptr());
    }
    if !reason.is_null() {
        *reason = 9;
    }
    0
}

/// adds 1 to the season loan count of the borrowing club when it is English
/// Original: `ENGLAND_RULES::record_loan` (0x579fd0, england_rules.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn record_loan(_this: usize, offer: usize) {
    let club = Club(read_usize(G_CLUB_TABLE).wrapping_add(read_usize(offer + 8).wrapping_mul(club::SIZE)));
    let nation = club.nation().addr();
    if nation != 0 && read_usize(nation) == read_usize(KEY_NATION_ENGLAND) {
        covered!("cqe_5 loan counted");
        let p = season_loans_entry(club);
        write_u8(p, read_u8(p).wrapping_add(1)); // cqe5: the season calculation
    }
}

/// On 20 June, resets the season loan count of every club of this rule set's nation.
///
/// `ENGLAND_RULES::daily_update(data)`, from the rules' daily pass: on 20 June (only the day of the year,
/// `exe::date_date_549f70` with 1998), the season count (`season_loans_entry`) of each club (`G_CLUB_COUNT` in
/// `G_CLUB_TABLE`) of these rules' nation (+0xa) goes back to zero.
/// Original: `ENGLAND_RULES::daily_update` (0x57a020, england_rules.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn england_rules_daily_update(this: usize, data: usize) {
    let mut d = [0u8; 8];
    let r = exe::date_date_549f70((d.as_mut_ptr() as usize) as usize as *mut [u16; 4], (0x14) as i32 as u32, (5) as i32 as u32, 0x7ce, (-1) as i32 as u32);
    if read_i16(data) != read_i16(r) {
        return;
    }
    let mut i: i32 = 0;
    while i < read_usize(G_CLUB_COUNT) as i32 {
        let club = Club(read_usize(G_CLUB_TABLE).wrapping_add((i as usize).wrapping_mul(club::SIZE)));
        if club.nation().addr() == read_usize(this + transfer_rules::NATION_ID) {
            write_u8(season_loans_entry(club), 0);
        }
        i += 1;
    }
}

/// Bytes of a message up to the zero (at most 0x200).
pub(crate) unsafe fn message_text(msg: usize) -> Vec<u8> {
    let mut v = Vec::new();
    if msg == 0 {
        return v;
    }
    for k in 0..0x200usize {
        let b = read_u8(msg + k);
        v.push(b);
        if b == 0 {
            break;
        }
    }
    v
}

/// Shared comparer for loan rules (can loan): side by side on return, [0xae1080] and reason; message checked by text
/// and restored to the original's.
pub(crate) unsafe fn england_rules_compare_can_loan(o: unsafe extern "thiscall" fn(usize, usize, usize, usize, *mut u16) -> u32, r: unsafe extern "thiscall" fn(usize, usize, usize, usize, *mut u16) -> u32, name: &str, this: usize, club: usize, player: usize, msg: usize, reason: *mut u16) -> u32 {
    let mut regions = vec![(G_CONTRACT_LOOKUP_RESULT, 4usize)];
    if !reason.is_null() {
        regions.push((reason as usize, 2));
    }
    let mut to = Vec::new();
    let mut tr = Vec::new();
    let (ro, rr, igual, mo, mr) = crate::comparison::side_by_side(&regions, || {
        let x = o(this, club, player, msg, reason);
        to = message_text(msg);
        x
    }, || {
        if msg != 0 {
            write_u8(msg, 0);
        }
        let x = r(this, club, player, msg, reason);
        tr = message_text(msg);
        x
    });
    if msg != 0 {
        core::ptr::copy_nonoverlapping(to.as_ptr(), msg as *mut u8, to.len());
    }
    SCOREBOARD.record(igual && ro == rr && to == tr, || format!("{}(rules {:#x}, club {:#x}, player {:#x}) original={} {:x?} {:?} rust={} {:x?} {:?}", name, this, club, player, ro, mo, String::from_utf8_lossy(&to), rr, mr, String::from_utf8_lossy(&tr)));
    ro
}

/// Returns the loan period: after 19 June and with the player under 24, the base rule period; otherwise from next month
/// to three months later.
///
/// `ENGLAND_RULES::get_loan_period(club, a2, start_month, start_year, end_month, end_year, player)`, called from the
/// loan period (`transfer_manager_get_loan_period`). After 19 June (only the day of the year, `exe::date_date_549f70`
/// with 1998) and with the player under 24 (`age()`): the base rule period (`exe::transfer_rules_get_loan_period`).
/// Otherwise it starts the following month (`exe::date_get_month`) and ends three months later.
/// Original: `ENGLAND_RULES::get_loan_period` (0x579c70, england_rules.cpp, thiscall, ret 0x1c).
pub(crate) unsafe extern "thiscall" fn england_rules_get_loan_period(this: usize, club: usize, a2: u32, start_month: *mut i8, start_year: *mut i16, end_month: *mut i8, end_year: *mut i16, player: usize) {
    let player = Staff(player);
    // 0x549f70: push -1; push 0x7ce; push 5; push 0x13; lea ecx, local -> thiscall, ret 0x10
    let mut d = [0u8; 8];
    exe::date_date_549f70((d.as_mut_ptr() as usize) as usize as *mut [u16; 4], (0x13) as i32 as u32, (5) as i32 as u32, 0x7ce, (-1) as i32 as u32);
    if on(Opt::LoansToSeasonEnd) || read_i16(G_CURRENT_DATE) > read_i16(d.as_ptr() as usize) && ((player.age() as u8) as i8) < 0x18 { // cqe6: abaixo de 24 anos
        covered!("cqe_6 england youth period");
        // 0x8e8bd0: the same 7 arguments pushed again; mov ecx, esi (this) -> thiscall, ret 0x1c
        exe::transfer_rules_get_loan_period(this, club, a2, start_month, start_year, end_month, end_year, player);
        return;
    }
    // 0x54cfb0: mov ecx, 0xae2c90 -> thiscall, ret 0 (today’s month)
    *start_month = (exe::date_get_month(G_CURRENT_DATE) as i8).wrapping_add(1); // cqe6: o mês seguinte (Inglaterra)
    *start_year = read_i16(G_CURRENT_DATE_YEAR);
    if *start_month > 0xb {
        *start_month = (*start_month).wrapping_sub(0xc);
        *start_year = (*start_year).wrapping_add(1);
    }
    covered!("cqe_6 england three months");
    *end_month = (*start_month).wrapping_add(3); // cqe6: three months
    *end_year = *start_year;
    if *end_month > 0xb {
        *end_month = (*end_month).wrapping_sub(0xc);
        *end_year = (*end_year).wrapping_add(1);
    }
}

/// England's squad limits of a match: three non-EU players (byte +5) in every competition.
///
/// `ENGLAND_RULES::fill_squad_restrictions(fixture, out)`, the vtable slot
/// `transfer_rules_vtable::FILL_SQUAD_RESTRICTIONS` of England: the 42-byte record `out` at 0xff (no limit) and byte
/// +5 [inference: the non-EU limit] 3. The fixture is not read.
/// Original: `ENGLAND_RULES::fill_squad_restrictions` (0x579c50, england_rules.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn england_rules_fill_squad_restrictions(_this: usize, _fixture: usize, out: usize) {
    covered!("sx21_5 england squad limits");
    // sx21_5: three non-EU players; without the limit the 3 lands in slot 1, as CM Patcher does
    let slot = if on(Opt::NoEnglishForeignLimit) { 1 } else { 5 };
    fill_squad_restrictions_with(out, &[(slot, 3)]);
}

/// Comparer for `england_rules_fill_squad_restrictions`.
pub(crate) unsafe extern "thiscall" fn compare_england_rules_fill_squad_restrictions(this: usize, fixture: usize, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, usize)>(IDX_ENGLAND_RULES_FILL_SQUAD_RESTRICTIONS);
    compare_squad_restrictions("england_rules_fill_squad_restrictions", o, england_rules_fill_squad_restrictions, this, fixture, out);
}

/// Why a player may not play an English match, or 0: cup-tied in the FA Cup or the League Cup (1), else the base
/// rules.
///
/// `ENGLAND_RULES::get_ineligibility_code(player, fixture)`, the vtable slot
/// `transfer_rules_vtable::GET_INELIGIBILITY_CODE` of England: in `KEY_CLUB_COMP_ENGLISH_FA_CUP` or
/// `KEY_CLUB_COMP_ENGLISH_LEAGUE_CUP`, a player who already played that cup for another club (`cup_tied_entry`) gets 1;
/// any other case, the base answer (`TRANSFER_RULES::get_ineligibility_code`).
/// Original: `ENGLAND_RULES::get_ineligibility_code` (0x57a090, england_rules.cpp, thiscall, ret 8, al).
pub(crate) unsafe extern "thiscall" fn england_rules_get_ineligibility_code(this: usize, player: usize, fixture: usize) -> u32 {
    if cup_tied_entry(player, fixture, &[KEY_CLUB_COMP_ENGLISH_FA_CUP, KEY_CLUB_COMP_ENGLISH_LEAGUE_CUP]) != 0 {
        covered!("sx21_5 england cup-tied");
        return 1; // sx21_5: cup-tied
    }
    base_ineligibility_code(this, player, fixture)
}

/// Comparer for `england_rules_get_ineligibility_code`.
pub(crate) unsafe extern "thiscall" fn compare_england_rules_get_ineligibility_code(this: usize, player: usize, fixture: usize) -> u32 {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, usize) -> u32>(IDX_ENGLAND_RULES_GET_INELIGIBILITY_CODE);
    compare_ineligibility("england_rules_get_ineligibility_code", o, england_rules_get_ineligibility_code, this, player, fixture)
}

/// Fills a 42-byte match squad restriction record: every byte 0xff (no limit), then the given bytes.
pub(crate) unsafe fn fill_squad_restrictions_with(out: usize, limits: &[(usize, u8)]) {
    for k in 0..42 {
        write_u8(out + k, 0xff);
    }
    for &(at, v) in limits {
        write_u8(out + at, v);
    }
}

/// Side-by-side comparer of a `fill_squad_restrictions` over the 42 bytes.
pub(crate) unsafe fn compare_squad_restrictions(name: &str, o: unsafe extern "thiscall" fn(usize, usize, usize), r: unsafe extern "thiscall" fn(usize, usize, usize), this: usize, fixture: usize, out: usize) {
    let (_, _, equal, mo, mr) = crate::comparison::side_by_side(&[(out, 42)], || o(this, fixture, out), || r(this, fixture, out));
    SCOREBOARD.record(equal, || format!("{}(fixture {:#x}) original={:x?} rust={:x?}", name, fixture, mo, mr));
}

/// The base eligibility (`TRANSFER_RULES::get_ineligibility_code`), the answer of every country's own version when
/// its rule does not apply.
pub(crate) unsafe fn base_ineligibility_code(this: usize, player: usize, fixture: usize) -> u32 {
    let f: unsafe extern "thiscall" fn(usize, usize, usize) -> u32 = core::mem::transmute(FN_TRANSFER_RULES_GET_INELIGIBILITY_CODE);
    f(this, player, fixture)
}

/// The player's statistics entry in the fixture's competition, when that competition is one of the `cups` keys and he
/// played in it for a club other than his current one (cup-tied); otherwise 0.
///
/// The fixture's `competition()` (none: 0), its id among `cups`; the player's sheet (`staff::PLAYER`, none: 0); his
/// entry in the competition's statistics (`exe::comp_stats_find_player_entry` on the Comp_Stats at +8 of the
/// competition's object in `G_COMP_OBJECT_TABLE`; none: 0); with a current club (`club_job()`; none: 0), the entry's
/// club id (+8) other than that club's.
pub(crate) unsafe fn cup_tied_entry(player: usize, fixture: usize, cups: &[usize]) -> usize {
    let comp = Fixture(fixture).competition().addr();
    if comp == 0 {
        return 0;
    }
    let id = read_u32(comp);
    if !cups.iter().any(|&k| read_u32(k) == id) {
        return 0;
    }
    let sheet = Staff(player).player().addr();
    if sheet == 0 {
        return 0;
    }
    let object = League(read_usize(read_usize(G_COMP_OBJECT_TABLE) + id as usize * 4));
    let entry = exe::comp_stats_find_player_entry(object.comp_stats(), sheet);
    let club = Staff(player).club_job().addr();
    if entry == 0 || club == 0 || read_u32(entry + 8) == read_u32(club) { // entry +8: the club he played for
        return 0;
    }
    entry
}

/// Comparer of a `get_ineligibility_code`: the code (al) of both and `G_CONTRACT_LOOKUP_RESULT`, side by side.
pub(crate) unsafe fn compare_ineligibility(name: &str, o: unsafe extern "thiscall" fn(usize, usize, usize) -> u32, r: unsafe extern "thiscall" fn(usize, usize, usize) -> u32, this: usize, player: usize, fixture: usize) -> u32 {
    let (ro, rr, equal, mo, mr) = crate::comparison::side_by_side(&[(G_CONTRACT_LOOKUP_RESULT, 4)], || o(this, player, fixture), || r(this, player, fixture));
    SCOREBOARD.record(equal && ro as u8 == rr as u8, || format!("{}(player {:#x}, fixture {:#x}) original={} {:x?} rust={} {:x?}", name, player, fixture, ro as u8, mo, rr as u8, mr));
    ro
}
