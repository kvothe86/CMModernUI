use super::*;

/// Builds the Europe-wide transfer rules: the base rules, the Europe vtable and a cleared window count.
///
/// `EUROPE_RULES::EUROPE_RULES(a1..a5)`, once, when the transfer manager builds its rules (0x8d26fd). The base
/// constructor (`exe::new_transfer_rules`) with the five arguments, then the vtable 0x96a188 and the byte +8 (the
/// transfer window count) at 0; the window table (+4) stays as the base left it. Returns the object.
/// Original: `EUROPE_RULES::EUROPE_RULES` (0x583280, european_awards.cpp, thiscall, ret 0x14).
pub(crate) unsafe extern "thiscall" fn construct_europe_rules(this: usize, a1: u32, a2: u32, a3: u32, a4: u32, a5: u32) -> usize {
    covered!("sx03_3 europe rules");
    exe::new_transfer_rules(this, a1, a2, a3, a4, a5);
    write_u32(this, 0x96a188); // sx03_3: the Europe vtable
    write_u8(this + 8, 0);
    this
}

/// Comparer for `construct_europe_rules` (`compare_transfer_rules_ctor`: the original on the object, the copy on a
/// copy of its first bytes).
pub(crate) unsafe extern "thiscall" fn compare_construct_europe_rules(this: usize, a1: u32, a2: u32, a3: u32, a4: u32, a5: u32) -> usize {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, u32, u32, u32, u32, u32) -> usize>(IDX_CONSTRUCT_EUROPE_RULES);
    let mut r = 0usize;
    compare_transfer_rules_ctor("construct_europe_rules", this, || r = o(this, a1, a2, a3, a4, a5), |s| {
        construct_europe_rules(s, a1, a2, a3, a4, a5);
    });
    r
}

/// The default squad limits of a match: none.
///
/// `TRANSFER_RULES::fill_squad_restrictions(fixture, out)`, the vtable slot `transfer_rules_vtable::FILL_SQUAD_RESTRICTIONS`
/// of the rules without limits of their own (Europe's among them). The 42-byte restriction record `out` is filled with
/// 0xff (ten dwords and a word); the fixture is not read.
/// Original: `TRANSFER_RULES::fill_squad_restrictions` (0x5832c0, european_awards.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn default_squad_restrictions(_this: usize, _fixture: usize, out: usize) {
    covered!("sx03_3 default squad restrictions");
    for k in 0..42 { // sx03_3: the 42-byte record
        write_u8(out + k, 0xff);
    }
}

/// Comparer for `default_squad_restrictions`: side by side over the 42 bytes.
pub(crate) unsafe extern "thiscall" fn compare_default_squad_restrictions(this: usize, fixture: usize, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, usize)>(IDX_DEFAULT_SQUAD_RESTRICTIONS);
    let (_, _, equal, mo, mr) = crate::comparison::side_by_side(&[(out, 42)], || o(this, fixture, out), || default_squad_restrictions(this, fixture, out));
    SCOREBOARD.record(equal, || format!("default_squad_restrictions original={:x?} rust={:x?}", mo, mr));
}

/// Why a player may not play a European match, or 0: the base rules, plus the UEFA rule that a player over 19
/// already in the squad of another club's European campaign is cup-tied (8).
///
/// `EUROPE_RULES::get_ineligibility_code(player, fixture)`, the vtable slot
/// `transfer_rules_vtable::GET_INELIGIBILITY_CODE` of the Europe rules. The base answer
/// (`TRANSFER_RULES::get_ineligibility_code`) for: a virtual person (id at or above `G_STAFF_COUNT`); a player under
/// 20 (`staff::AGE`, signed byte; a missing player is read anyway, as in the original); the Super Cup; a competition
/// that is not the Intertoto, the UEFA Cup, the Champions League or the Cup Winners' Cup; a competition whose season
/// year (`cup::YEAR` of its object in `G_COMP_OBJECT_TABLE`) is not the word at the start of the squad manager
/// (`G_SQUAD_MANAGER`). Otherwise, by the round (`fixture::ROUND_NAME`, without its variant digit:
/// `exe::comp_util_get_base_round_id`): in the Intertoto, round 0x96 gives the European rule and the others the base
/// answer; elsewhere rounds 0xe6 and 0xa0 give 0 and the others the European rule. The European rule: 8 when the
/// player's `staff::SQUAD_SELECTED_FOR` is not 2, else 0.
/// Original: `EUROPE_RULES::get_ineligibility_code` (0x5832e0, european_awards.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn europe_rules_get_ineligibility_code(this: usize, player: usize, fixture: usize) -> u32 {
    let base = || {
        let f: unsafe extern "thiscall" fn(usize, usize, usize) -> u32 = core::mem::transmute(FN_TRANSFER_RULES_GET_INELIGIBILITY_CODE);
        f(this, player, fixture)
    };
    let person = Staff(player);
    if player != 0 && read_i32(player) >= read_i32(G_STAFF_COUNT) {
        return base();
    }
    if (person.age() as i8) < 0x14 { // sx03_3: players under 20
        return base();
    }
    let game = Fixture(fixture);
    let comp = read_u32(game.competition().addr());
    if comp == read_u32(KEY_CLUB_COMP_EUROPEAN_SUPER_CUP) {
        return base();
    }
    let european = [KEY_CLUB_COMP_INTER_TOTO_CUP, KEY_CLUB_COMP_UEFA_CUP, KEY_CLUB_COMP_UEFA_EUROPEAN_CHAMPIONS_LEAGUE, KEY_CLUB_COMP_EUROPEAN_CUP_WINNERS_CUP];
    if !european.iter().any(|&k| read_u32(k) == comp)
        || on(Opt::JanuarySigningsInEurope) && comp == read_u32(KEY_CLUB_COMP_UEFA_EUROPEAN_CHAMPIONS_LEAGUE) {
        return base();
    }
    let object = read_usize(read_usize(G_COMP_OBJECT_TABLE) + comp as usize * 4);
    if Cup(object).year() as i32 != read_u16(read_usize(G_SQUAD_MANAGER)) as i32 {
        return base();
    }
    let round = || exe::comp_util_get_base_round_id(game.round_name() as u16 as u32) as u16;
    if comp == read_u32(KEY_CLUB_COMP_INTER_TOTO_CUP) {
        if round() != 0x96 {
            return base();
        }
    } else if round() == 0xe6 || round() == 0xa0 {
        covered!("sx03_3 rounds outside the rule");
        return 0;
    }
    covered!("sx03_3 cup-tied rule");
    if person.squad_selected_for() != 2 { 8 } else { 0 } // sx03_3: cup-tied
}

/// Comparer for `europe_rules_get_ineligibility_code`: the code (al) of both.
pub(crate) unsafe extern "thiscall" fn compare_europe_rules_get_ineligibility_code(this: usize, player: usize, fixture: usize) -> u32 {
    let r = original_fn::<unsafe extern "thiscall" fn(usize, usize, usize) -> u32>(IDX_EUROPE_RULES_GET_INELIGIBILITY_CODE)(this, player, fixture);
    let c = europe_rules_get_ineligibility_code(this, player, fixture);
    SCOREBOARD.record(r as u8 == c as u8, || format!("europe_rules_get_ineligibility_code(player {:#x}, fixture {:#x}) original={} rust={}", player, fixture, r as u8, c as u8));
    r
}

/// TRANSFER_RULES::get_ineligibility_code (0x8e8a60, thiscall(player, fixture), ret 8, al): the base eligibility.
pub(crate) const FN_TRANSFER_RULES_GET_INELIGIBILITY_CODE: usize = 0x8e8a60;

/// rule: the European awards object belongs to no nation; from a saved game it loads its awards, otherwise it creates
/// them
///
/// `nation_awards_construct` with `EUROPEAN_AWARDS`: the `NationAwards` base, the vtable, no nation record, the id 2
/// and the type 2; with a file, the saved awards; when they do not load (or without a file),
/// `EuropeanAwards::init_awards(file)`. Returns this.
/// Original: `EuropeanAwards::EuropeanAwards` (0x583400, european_awards.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn european_awards_construct(this: usize, file: usize) -> usize {
    covered!("rx13_1 european awards object");
    nation_awards_construct(this, &EUROPEAN_AWARDS, file, core::mem::transmute(FN_EUROPEAN_AWARDS_INIT))
}

/// rule: Europe has four awards of the year, the goalkeeper, the defender, the midfielder and the striker of the year,
/// each with national reputation 8000 and world reputation 7000, for players, with no club competition
///
/// The count +8 = 4 and the table (the error box at line 0x60 without it), then the four year awards
/// (`nation_awards_build`): nation id, slot, the staff competition of `EUROPEAN_YEAR_AWARDS`, 8000, 7000, no club
/// competition (−1), kind 1, no scope, option 0, the file, for players. The original counts the slot index only when an
/// award's new succeeds (so one failed new shifts the rest); the copy keeps the fixed slots.
/// Original: `EuropeanAwards::init_awards` (0x583480, european_awards.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn european_awards_init(this: usize, file: usize) {
    let n = read_u32(this + nation_awards_fields::NATION_ID);
    let specs: Vec<AwardSpec> = EUROPEAN_YEAR_AWARDS.iter().enumerate()
        .map(|(k, &(key, _))| AwardSpec::Year([n, k as u32, read_u32(key), 8000, 7000, u32::MAX, 1, 0, 0, file as u32, 1])) // rx13_1: 8000 and 7000
        .collect();
    covered!("rx13_1 european awards built");
    nation_awards_build(this, &specs, EUROPEAN_AWARDS_CPP, 0x60);
}

/// rule: on 16 June of every season but 2001, the best three European players of the year by position: the
/// goalkeepers, the defenders, the midfielders and the strikers, from the world year ratings
///
/// Nothing when today's year is 2001 (`cm_date::YEAR` 0x7d1). On 16 June (`awards_day_is`(16, month 5)): a local
/// record list (`exe::new_llist`), then for each award of `EUROPEAN_YEAR_AWARDS` in order the top three
/// (`FN_NATION_AWARDS_AWARD_TOP_THREE_FROM_RATINGS`(today, the award, the award manager's world year ratings +0x10,
/// `KEY_CONTINENT_EUROPE`, the position mask, 1, the list)), and the list freed (`exe::drop_llist`). No base month
/// check.
/// Original: `EuropeanAwards::daily_update` (0x5836a0, european_awards.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn european_awards_daily_update(this: usize, today: usize) {
    if read_u16(today + cm_date::YEAR) == 0x7d1 {
        return;
    }
    if !awards_day_is(today, 0x10, 5) { // rx13_1: 16 June
        return;
    }
    covered!("rx13_1 european awards given");
    let mut list = [0u8; 0xe];
    let list = list.as_mut_ptr() as usize;
    exe::new_llist(list);
    let top_three: unsafe extern "thiscall" fn(usize, usize, usize, usize, u32, i32, u32, usize) = core::mem::transmute(FN_NATION_AWARDS_AWARD_TOP_THREE_FROM_RATINGS);
    let ratings = read_usize(read_usize(G_AWARD_MANAGER) + award_manager_fields::WORLD_YEAR_RATINGS); // the world year ratings
    for (k, &(_, mask)) in EUROPEAN_YEAR_AWARDS.iter().enumerate() {
        top_three(this, today, nation_award(this, k), ratings, read_u32(KEY_CONTINENT_EUROPE), mask, 1, list); // rx13_1: one shared list
    }
    exe::drop_llist(list);
}

pub(crate) unsafe extern "thiscall" fn compare_european_awards_construct(this: usize, file: usize) -> usize {
    let r = original_fn::<unsafe extern "thiscall" fn(usize, usize) -> usize>(IDX_EUROPEAN_AWARDS_CONSTRUCT)(this, file);
    compare_nation_awards_built(r, this, file, &EUROPEAN_AWARDS, 4, "european_awards_construct")
}

pub(crate) unsafe extern "thiscall" fn compare_european_awards_init(this: usize, file: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize)>(IDX_EUROPEAN_AWARDS_INIT);
    compare_nation_awards_init(this, || o(this, file), "european_awards_init");
}

/// Only the original (the awards are given once and post news).
pub(crate) unsafe extern "thiscall" fn compare_european_awards_daily_update(this: usize, today: usize) {
    original_fn::<unsafe extern "thiscall" fn(usize, usize)>(IDX_EUROPEAN_AWARDS_DAILY_UPDATE)(this, today)
}

/// "E:\dev\CM3\cm3 00-01\cm3\code\award\european_awards.cpp" (the error boxes).
pub(crate) const EUROPEAN_AWARDS_CPP: usize = 0x9c48c8;

/// `EuropeanAwards::init_awards(file)` (0x583480, thiscall, ret 4), through its hook.
pub(crate) const FN_EUROPEAN_AWARDS_INIT: usize = 0x583480;

/// The European awards' class: the vtable 0x96a1bc, no nation record, nation id 2, type 2, no month ratings.
pub(crate) const EUROPEAN_AWARDS: NationAwardsClass = NationAwardsClass { vtable: 0x96a1bc, nation_key: None, nation_id: 2, kind: 2, month_ratings: None };

/// The four European player awards of the year in table order (goalkeeper, defender, midfielder, striker) with the
/// position mask each one's top three is chosen from.
pub(crate) const EUROPEAN_YEAR_AWARDS: [(usize, i32); 4] = [
    (KEY_STAFF_COMP_EUROPEAN_GOALKEEPER_OF_THE_YEAR, 1),
    (KEY_STAFF_COMP_EUROPEAN_DEFENDER_OF_THE_YEAR, 6),
    (KEY_STAFF_COMP_EUROPEAN_MIDFIELDER_OF_THE_YEAR, 0x38),
    (KEY_STAFF_COMP_EUROPEAN_STRIKER_OF_THE_YEAR, 0x40),
];

/// Rule: an empty body that drops one argument.
///
/// `shared_noop_ret4(a)`: does nothing. Slot `comp_vtable::PAY_STAGE_PRIZE_MONEY` of the competitions, slots
/// `transfer_rules_vtable::DAILY_UPDATE`, `RECORD_TRANSFER` and `RECORD_LOAN` of the nations without their own transfer
/// rules (25 vtables), and slots of the awards and ruling bodies.
/// Original: `shared_noop_ret4` (0x583470, european_awards.cpp, thiscall, ret 0x4).
pub(crate) unsafe extern "thiscall" fn shared_noop_ret4(_this: usize, _a: u32) {}

/// Comparer for `shared_noop_ret4`: the original, then the copy (both empty).
pub(crate) unsafe extern "thiscall" fn compare_shared_noop_ret4(this: usize, a: u32) {
    original_fn::<unsafe extern "thiscall" fn(usize, u32)>(IDX_SHARED_NOOP_RET4)(this, a);
    shared_noop_ret4(this, a);
}
