use super::*;
use cm0102_base::hd;

/// National team club of the nation with the given id (database_get_national_team).
pub(crate) unsafe fn national_team_of_nation_id(id: usize) -> usize {
    exe::database_get_national_team(read_usize(G_NATION_TABLE) + id * nation::SIZE)
}

/// The 12 nations of the 2001 Copa América, in list order (the groups interleaved: A in slots 0, 3, 6 and 9; B in 1, 4,
/// 7 and 10; C in 2, 5, 8 and 11): the globals of the nations' ids.
pub(crate) const COPA_AMERICA_2001_NATIONS: [usize; 12] = [
    KEY_NATION_COLOMBIA, KEY_NATION_BRAZIL, KEY_NATION_COSTA_RICA, KEY_NATION_CHILE, // cqs12: slots 0 to 3 (Colombia in 0)
    KEY_NATION_MEXICO, KEY_NATION_HONDURAS, KEY_NATION_ECUADOR, KEY_NATION_PERU, // cqs12: slots 4 to 7 (Mexico in 4, Peru in 7)
    KEY_NATION_URUGUAY, KEY_NATION_VENEZUELA, KEY_NATION_PARAGUAY, KEY_NATION_BOLIVIA, // cqs12: slots 8 to 11 (Bolivia in 11)
];

/// `GoldCup::set_up_team_list()` (`set_up_team_list`, thiscall, ret 0, goldcup.cpp): the 12 teams, sorted by reputation; returns
/// 1, or 0 on failure.
///
/// +0xf2 = 12 and the list at +0xee (`exe::crt_malloc`(0x30): push; add esp, 4 -> cdecl; out of memory, the error box for line
/// 0x37b and returns 0). In 2001 (+0x40 = 0x7d1): the 12 fixed ones (COPA_AMERICA_2001_NATIONS, each via `exe::database_get_national_team`) and
/// returns 1, unsorted.
///
/// In other years: the Copa America hosts ([0x9cf7a8]) of the year (`find_hosts` HostCountry::find_hosts on [0xb5e134]:
/// push 1; push &second; push &first; push year; push competition -> thiscall, ret 0x14; both start at −1; returns how
/// many, signed byte) go first; then, in nation order ([0xae23a8], [0xae2350] of them, i as a word) and while the list
/// is not full (+0xf2), the nations of continent [0x9cfa1c] (+0x71, its +0) and the guests: in 1999 (0x7cf) [0x9cf36c],
/// in other years [0x9cf280]; and always Mexico ([0x9cf3d0]); each one enters if it is not the nation of a host (+0x53
/// of the national team).
///
/// Without 12: the error box for line 0x3bc and returns 0; with 12, the list is sorted by reputation (qsort `exe::crt_qsort`
/// with 0x4b07d0: 4 pushes; add esp -> cdecl) and returns 1.
pub(crate) unsafe fn build_gold_cup_team_list(this: League) -> u32 {
    write_usize(this.addr() + goldcup::DRAWN_CLUB_COUNT, 0xc);
    let list = exe::crt_malloc(0x30);
    write_usize(this.addr() + goldcup::DRAWN_CLUBS, list);
    if list == 0 {
        show_error_at(0x9cd640, 0x37b);
        return 0;
    }
    let year = this.year() as u16;
    if year == 0x7d1 {
        covered!("cqs_12 2001 national teams");
        for (k, &g) in COPA_AMERICA_2001_NATIONS.iter().enumerate() {
            write_usize(read_usize(this.addr() + goldcup::DRAWN_CLUBS) + k * 4, national_team_of_nation_id(read_usize(g)));
        }
        return 1;
    }
    let mut ids = [-1i32; 2];
    let (a, b) = ids.split_at_mut(1);
    // simplification: the original pushes eax with the year in the low 16 bits and leftovers in the high ones; 0x5fa730 only reads the word
    let how_many = exe::hostcountry_find_hosts(read_usize(G_HOST_COUNTRY), read_usize(KEY_CLUB_COMP_COPA_AMERICA), year as u32, a.as_mut_ptr(), b.as_mut_ptr(), 1) as u8 as i8;
    let mut k = 0i16;
    while k < how_many as i16 {
        write_usize(read_usize(this.addr() + goldcup::DRAWN_CLUBS) + k as usize * 4, national_team_of_nation_id(ids[k as usize] as usize));
        k += 1;
    }
    let mut i = 0i16;
    let mut nation = read_usize(G_NATION_TABLE);
    while (i as i32) < read_usize(G_NATION_COUNT) as i32 && (k as i32) < read_usize(this.addr() + goldcup::DRAWN_CLUB_COUNT) as i32 {
        let continent = read_usize(nation + nation::CONTINENT);
        let id = read_usize(nation);
        let enters = (continent != 0 && read_usize(continent) == read_usize(KEY_CONTINENT_SOUTH_AMERICA))
            || (year == 0x7cf && id == read_usize(KEY_NATION_JAPAN))
            || (year != 0x7cf && id == read_usize(KEY_NATION_CANADA))
            || id == read_usize(KEY_NATION_MEXICO);
        if enters {
            let l = read_usize(this.addr() + goldcup::DRAWN_CLUBS);
            let sede = (0..how_many.max(0) as usize).any(|j| read_usize(read_usize(l + j * 4) + club::NATION) == nation);
            if !sede {
                write_usize(read_usize(this.addr() + goldcup::DRAWN_CLUBS) + k as usize * 4, exe::database_get_national_team(nation));
                k += 1;
            }
        }
        i = i.wrapping_add(1);
        nation += 0x122;
    }
    if k as i32 != read_usize(this.addr() + goldcup::DRAWN_CLUB_COUNT) as i32 {
        show_error_at(0x9cd640, 0x3bc);
        return 0;
    }
    exe::crt_qsort(read_usize(this.addr() + goldcup::DRAWN_CLUBS), k as i32 as u32, 4, 0x4b07d0);
    1
}

/// rule: the Copa América has 12 nations; in 2001 a fixed list (the groups interleaved in the places: A = Colombia,
/// Chile, Ecuador and Venezuela; B = Brazil, Mexico, Peru and Paraguay; C = Costa Rica, Honduras, Uruguay and Bolivia);
/// in other years the hosts first, then the South American nations and the guests (Japan in 1999 [inference: the nation
/// of `KEY_NATION_JAPAN`], in other years that of `KEY_NATION_CANADA`, and Mexico always), without repeating the hosts,
/// up to 12, sorted by reputation; without 12, an error
/// Original: `GoldCup::set_up_team_list` (0x5e1cd0, goldcup.cpp, thiscall, ret 0).
pub(crate) unsafe extern "thiscall" fn set_up_team_list(this: usize) -> u32 {
    build_gold_cup_team_list(League(this))
}

/// The predicted positions of the Copa América, in order of reputation of the 12 teams.
pub(crate) const COPA_AMERICA_PREDICTED_PLACES: [u32; 12] = [1, 2, 3, 3, 5, 5, 5, 5, 9, 0xa, 0xa, 0xa];

/// Rule: the Copa América predicted positions by reputation: 1, 2, 3, 3, four 5ths, 9 and three 10ths.
///
/// `GoldCup::set_predicted_positions()` (virtual +0x5c): without statistics (+8), the error box at line 0x419 and
/// return; a copy of the list `goldcup::DRAWN_CLUBS` (`exe::crt_malloc`(`goldcup::DRAWN_CLUB_COUNT` × 4); out of
/// memory, the error box at line 0x421 and return), sorted by reputation (qsort `exe::crt_qsort` with 0x4b07d0,
/// `goldcup::DRAWN_CLUB_COUNT` items), and each one's predicted position in the statistics
/// (`exe::comp_stats_set_club_final_position` Comp_Stats::set_club_final_position: push position; push club; mov ecx,
/// [+8] -> thiscall, ret 8): 1, 2, 3, 3, four 5, 9 and three 10 (the first 12 of the copy); the copy freed
/// (`exe::crt_free`).
/// Original: `GoldCup::set_predicted_positions` (0x5e2340, goldcup.cpp, thiscall, ret 0).
pub(crate) unsafe extern "thiscall" fn goldcup_set_predicted_positions(this: usize) {
    if read_usize(this + 8) == 0 {
        return show_error_at(0x9cd640, 0x419);
    }
    let v = exe::crt_malloc((read_usize(this + goldcup::DRAWN_CLUB_COUNT) << 2) as u32);
    if v == 0 {
        return show_error_at(0x9cd640, 0x421);
    }
    let n = read_usize(this + goldcup::DRAWN_CLUB_COUNT) << 2;
    core::ptr::copy_nonoverlapping(read_usize(this + goldcup::DRAWN_CLUBS) as *const u8, v as *mut u8, n);
    exe::crt_qsort(v, read_usize(this + goldcup::DRAWN_CLUB_COUNT) as u32, 4, 0x4b07d0);
    covered!("cqs_12 copa america expected");
    for (k, &p) in COPA_AMERICA_PREDICTED_PLACES.iter().enumerate() {
        exe::comp_stats_set_club_final_position(read_usize(this + 8), read_usize(v + k * 4), p);
    }
    exe::crt_free(v);
}

// simplification: the statistic finds or creates each national team’s entry (allocates): does not run twice. Original only; the plan:
// the list sorted by reputation first, and then the position (+0x72 of the entry, 0x4a4850 Comp_Stats::find_club_entry) of
// each of the 12 equal to the band’s.

/// Rule: the Copa América is every 2 years: when it ends, the table and stages are undone, the season goes to the
/// statistics history, the year goes up 2 and the rules are set up again.
///
/// `GoldCup::start_new_season()` (virtual +8), the next Copa América: `.set_season_closed(0)`, the cup table freed
/// (`exe::league_free_table` League::free_table: push 0; mov ecx, this -> thiscall, ret 4), the round table
/// `.round_dates()` freed (`exe::crt_free`) and zeroed, the season archived in the statistics
/// (`exe::comp_stats_archive_season_and_reset` Comp_Stats::archive_season_and_reset: push 1; mov ecx, `.comp_stats()`
/// -> thiscall, ret 4), stages 0..`.current_stage()` of `.stages()` destroyed (virtual 0 of each with 1: the destructor
/// that frees), the year `.year()` goes up 2, `.set_active(0)`, `.set_current_stage()` = −1 and the rules again
/// (virtual `comp_vtable::SET_UP_RULES`, thiscall, ret 0; 0: the error box at line 0x28b).
/// Original: `GoldCup::start_new_season` (0x5e1530, goldcup.cpp, thiscall, ret 0).
pub(crate) unsafe extern "thiscall" fn goldcup_start_new_season(this: usize) {
    let this = League(this);
    this.set_season_closed(0);
    exe::league_free_table(this, 0);
    if this.round_dates() != 0 {
        exe::crt_free(this.round_dates());
        this.set_round_dates(0);
    }
    if this.comp_stats() != 0 {
        exe::comp_stats_archive_season_and_reset(this.comp_stats(), 1);
    }
    if (this.current_stage() as i32) >= 0 {
        let mut i = 0i32;
        loop {
            let f = read_usize(this.stages() + i as usize * 4);
            if f != 0 {
                let destroy: unsafe extern "thiscall" fn(usize, u32) -> usize = core::mem::transmute(read_usize(read_usize(f)));
                destroy(f, 1);
            }
            i += 1;
            if i > this.current_stage() as i32 {
                break;
            }
        }
    }
    covered!("cqs_12 copa america new season");
    this.set_year(this.year().wrapping_add(2)); // cqs12: the Copa América every 2 years
    this.set_active(0);
    this.set_current_stage(usize::MAX);
    let rules: unsafe extern "thiscall" fn(usize) -> u32 = core::mem::transmute(read_usize(read_usize(this.addr()) + comp_vtable::SET_UP_RULES));
    if rules(this.addr()) == 0 {
        show_error_at(0x9cd640, 0x28b);
    }
}

// simplification: frees the tables and destroys the stages: does not run twice. Original only; the plan: the year goes up 2, +0x45 = 0,
// +0x30 = −1, +0xba = 0 and +0x4c = 0 (the rules write the round table again at +0xba: only checked that it exists
// when there was one before).

/// Team k of the drawn list (+0xee).
pub(crate) unsafe fn drawn_team(this: League, k: usize) -> usize {
    read_usize(read_usize(this.addr() + goldcup::DRAWN_CLUBS) + k * 4) // cqr13: o sorteado k
}

/// Rule: the Copa América has 12 nations in 3 groups of 4 (single round, 3/1 points, two qualify from each group plus
/// the two best thirds to the quarter-finals); the draw is on the start day (20 March of the cup year, moved to weekday
/// 5) and only on the call without `full`: the list of 12, the predicted positions, group A in the cup's own table, the
/// fixtures and groups B and C as stages; before that day the cup does not even run the league day.
///
/// `GoldCup::update_for_date(today, full)` (virtual +0x14; SEH frame only for the local dates, no destructor), the Copa
/// América's day. The draw date is that of 0x549ef0(`.next_draw_day()`, `.next_draw_year_offset()` + `.year()`) (lea
/// ecx, local; push year; push day -> thiscall, ret 8, pure: the day of the year and the year). Before it (today's year
/// lower, unsigned; or the same year and today's day lower, signed) the routine returns 0 without the league day. On
/// the draw day, if the draw is not done (`.active()` = 0) and WITHOUT `full` (the original draws only on the call with
/// full = 0): the list of the 12 national teams (`exe::goldcup_set_up_team_list`: mov ecx -> thiscall, ret 0), the
/// predicted positions (virtual `comp_vtable::SET_PREDICTED_POSITIONS`, thiscall, ret 0), the first group's table
/// (`exe::goldcup_create_group_table`, thiscall, ret 0; 0: the error box at line 0x3e7), the fixtures
/// (`exe::league_create_fixtures` League::create_fixtures, thiscall, ret 0; 0: the error box at line 0x3ed), the sorted
/// table (`exe::league_sort_table` push 0; mov ecx -> thiscall, ret 4; 0: the error box at line 0x3f4) (an error
/// returns 0 without the league day), the stages of groups 0 and 1 (`exe::goldcup_create_group_stage`: push g; mov ecx
/// -> thiscall, ret 4), the list `goldcup::DRAWN_CLUBS` freed (`exe::crt_free`: push; add esp, 4 -> cdecl) and zeroed,
/// `goldcup::DRAWN_CLUB_COUNT` = 0 and `.set_active(1)`. Then the league day (`exe::league_update_for_date`: push full;
/// push today; mov ecx, this -> thiscall, ret 8), whose return value it passes on.
/// Original: `GoldCup::update_for_date` (0x5e2120, goldcup.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn goldcup_update_for_date(this: usize, today: usize, full: u32) -> u32 {
    let this = League(this);
    let day = this.next_draw_day() as u16; // cqr13: the draw day
    let year = (this.next_draw_year_offset() as u16).wrapping_add(this.year() as u16);
    let day_of_today = read_u16(today);
    let year_of_today = read_u16(today + 2);
    // simplification: in the two passes before the draw and on errors the original returns only al = 0 (the rest of eax is leftover from the
    // earlier calls); the caller reads the byte
    if year_of_today < year || (year_of_today == year && (day_of_today as i16) < day as i16) {
        return 0;
    }
    if year_of_today == year && day_of_today == day && this.active() == 0 && full == 0 {
        covered!("cqr_13 copa america draw");
        exe::goldcup_set_up_team_list(this);
        let predicted: unsafe extern "thiscall" fn(usize) = core::mem::transmute(read_usize(read_usize(this.addr()) + comp_vtable::SET_PREDICTED_POSITIONS));
        predicted(this.addr());
        if exe::goldcup_create_group_table(this) == 0 {
            show_error_at(0x9cd640, 0x3e7);
            return 0;
        }
        if exe::league_create_fixtures(this) == 0 {
            show_error_at(0x9cd640, 0x3ed);
            return 0;
        }
        if exe::league_sort_table(this, 0) == 0 {
            show_error_at(0x9cd640, 0x3f4);
            return 0;
        }
        for g in 0..2i32 {
            exe::goldcup_create_group_stage(this, g);
        }
        exe::crt_free(read_usize(this.addr() + goldcup::DRAWN_CLUBS));
        write_usize(this.addr() + goldcup::DRAWN_CLUBS, 0);
        write_usize(this.addr() + goldcup::DRAWN_CLUB_COUNT, 0);
        this.set_active(1);
    }
    exe::league_update_for_date(this, today, full) as u32 
}

// simplification: the list, the predictions, the tables, the matches and the league day do not run twice. Original only; the plan in the
// draw day (the copy’s condition): +0x45 = 1, the list +0xee and +0xf2 zeroed, the first group’s table and the two
// stages created, and the current stage (+0x30) is the last of them (1).

/// Rule: group A of the Copa América has 4 nations, drawn entries 0, 3, 6 and 9 (the groups are interleaved in the
/// list), each in the row of its order; human managers get the group draw news.
///
/// `GoldCup::create_group_table()`, group A of the Copa América: 4 teams (`.set_club_count()`), the table
/// `.set_table()` (`exe::crt_malloc`(0xec): push 0xec; add esp, 4 -> cdecl; 4 rows of 0x3b bytes; out of memory, the
/// error box at line 0x1d4 and returns 0), each row i with drawn entry 3i (`goldcup::DRAWN_CLUBS`: the groups
/// interleaved) (`exe::league_init_table_row` League::init_table_row: push 0; push 0; push national team; push i; mov
/// ecx, this -> thiscall, ret 0x10), the group draw news (`exe::league_send_group_draw_news`: mov ecx, this ->
/// thiscall, ret 0) and returns 1.
/// Original: `GoldCup::create_group_table` (0x5e11e0, goldcup.cpp, thiscall, ret 0).
pub(crate) unsafe extern "thiscall" fn goldcup_create_group_table(this: usize) -> u32 {
    let this = League(this);
    this.set_club_count(4);
    let t = exe::crt_malloc(0xec);
    this.set_table(t);
    if t == 0 {
        show_error_at(0x9cd640, 0x1d4);
        return 0;
    }
    let mut i = 0i8;
    while (i as i16) < this.club_count() {
        covered!("cqr_13 first group row");
        // simplification: the index goes in a dword whose 3 high bytes are stack leftovers; 0x687430 reads only the byte (char)
        exe::league_init_table_row(this, i as u8 as u32, drawn_team(this, i as usize * 3), 0, 0);
        i = i.wrapping_add(1);
    }
    exe::league_send_group_draw_news(this);
    1
}

// simplification: the table is allocated (and each row allocates the history) and the news goes to the managers: does not run twice. Only the
// original; the plan: returns 1, 4 teams and in row i (0x3b bytes) the drawn 3i with position i (+4).

/// Rule: groups B and C of the Copa América are league stages with drawn entries g + 1, g + 4, g + 7 and g + 10, the
/// cup's rules and year and the cup's round table for the group (6, 10 and 13 July); human managers get the news.
///
/// `GoldCup::create_group_stage(g)` (SEH frame only for the stage's new: no destructor on the normal path), the stage
/// of group g + 1 (g = 0 and 1, on the draw day). The teams in a vector of 4 pointers (`exe::crt_malloc`(0x10): push;
/// add esp, 4 -> cdecl; out of memory, the error box at line 0x2bf and 0): drawn entries g + 1, g + 4, g + 7 and g + 10
/// (`goldcup::DRAWN_CLUBS`); the round table through virtual `comp_vtable::CREATE_SCHEDULE` (push 0; push &id; push
/// &rounds; push g; mov ecx, this -> thiscall, ret 0x10); the stage (`exe::crt_operator_new`(0xee) push; add esp, 4 ->
/// cdecl; the League_Stage constructor `FN_LEAGUE_STAGE_LEAGUE_STAGE`, thiscall, ret 0x58, 22 arguments: the cup, 4,
/// the vector, 1, `.competition()`, the round table, the rounds (word), `.win_points()`, `.draw_points()`,
/// `.match_category()`, &`league::TIEBREAKS`, &`league::PROMOTED_COUNT`, the year `.year()` (word), g, the id (word),
/// `.importance()`, 4, 0, `.league_flags()` (word), −1, 0, 2; the original pushes the words and bytes with garbage in
/// the high bytes, which the constructor does not read: the copy passes clean values) into `.stages()`[g]; the vector
/// and the round table freed (`exe::crt_free`). No stage: the error box at line 0x2d6 and 0. With it:
/// `.set_current_stage(g)`, the group news (`exe::league_send_group_draw_news` on the stage) and 1.
/// Original: `GoldCup::create_group_stage` (0x5e16b0, goldcup.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn goldcup_create_group_stage(this: usize, g: i32) -> u32 {
    let this = League(this);
    #[allow(clippy::type_complexity)]
    let construct: unsafe extern "thiscall" fn(usize, usize, u32, usize, u32, usize, usize, u32, u32, u32, u32, usize, usize, u32, u32, u32, u32, u32, u32, u32, i32, u32, u32) -> usize =
        core::mem::transmute(FN_LEAGUE_STAGE_LEAGUE_STAGE);
    let teams = exe::crt_malloc(0x10);
    if teams == 0 {
        show_error_at(0x9cd640, 0x2bf);
        return 0;
    }
    for n in 0..4usize {
        covered!("cqr_13 group team");
        write_usize(teams + n * 4, drawn_team(this, (g + 1) as usize + n * 3)); // cqr13: the team in the group slot
    }
    let rounds_of_cup: unsafe extern "thiscall" fn(usize, i32, *mut i16, *mut i16, usize) -> usize = core::mem::transmute(read_usize(read_usize(this.addr()) + comp_vtable::CREATE_SCHEDULE));
    let (mut rodadas, mut id) = (0i16, 0i16);
    let table = rounds_of_cup(this.addr(), g, &mut rodadas, &mut id, 0);
    let p = exe::crt_operator_new(0xee);
    let stage = if p != 0 {
        construct(
            p,
            this.addr(),
            4,
            teams,
            1,
            this.competition().addr(),
            table,
            rodadas as u16 as u32,
            this.win_points() as u32 ,
            this.draw_points() as u32 ,
            this.match_category() as u32 ,
            this.addr() + league::TIEBREAKS,
            this.addr() + league::PROMOTED_COUNT,
            this.year() as u16 as u32,
            g as u32,
            id as u16 as u32,
            this.importance() as u32 ,
            4,
            0,
            this.league_flags() as u16 as u32,
            -1,
            0,
            2,
        )
    } else {
        0
    };
    write_usize(this.stages() + g as usize * 4, stage);
    exe::crt_free(teams);
    exe::crt_free(table);
    let f = read_usize(this.stages() + g as usize * 4);
    if f == 0 {
        show_error_at(0x9cd640, 0x2d6);
        return 0;
    }
    this.set_current_stage(g as usize);
    exe::league_send_group_draw_news(f);
    1
}

// simplification: the stage is allocated and the news goes to the managers: does not run twice. Original only; the plan: returns 1 with the
// stage at [+0xc][g], +0x30 = g, the stage with 4 teams and the cup year and, in its table (+0xb1, rows of 0x3b bytes), the
// drawn g + 1, g + 4, g + 7 and g + 10 (in any order: the constructor sorts the table).

/// One operation of building the round table, in the original routine's order.
///
/// `D` the date of a group round (`league_round_set_date`: round, day, month with 0 = January, years to add, weekday, code, value;
/// records of 0x41 bytes), `L` a match of the group round (`store_round_match`: round, match, a, b, c, value), `S` the draw of a
/// cup round (`cup_set_round_draw_date`: round, day, month, years, weekday; records of 0x68 bytes), `J` the match of the cup round
/// (`cup_set_round_match_date`: round, day, month, years, weekday, time, home side), `E` a day of the tie (`cup_set_round_match_day`: round, slot,
/// weekday, time, code, home side) and `B`/`W`/`X` writing a byte/word/dword at the given offset of the table.
#[derive(Clone, Copy)]
pub(crate) enum GoldcupScheduleOp {
    D(i32, i32, i32, i32, i32, i32, i32),
    L(i32, i32, i32, i32, i32, u32),
    S(u32, u32, u32, u32, u32),
    J(u32, u32, u32, u32, u32, u32, u32),
    E(i32, i32, i32, i32, i32, u32),
    B(usize, u8),
    W(usize, u16),
    X(usize, u32),
}
pub(crate) use GoldcupScheduleOp::{B as Cqp12B, D as Cqp12D, E as Cqp12E, J as Cqp12J, L as Cqp12L, S as Cqp12S, W as Cqp12W, X as Cqp12X};

/// Describes one stage of virtual +0x3c (`create_schedule(fase, &rodadas, &extra, &é_liga)`).
///
/// It holds the é_liga written (if requested), the rounds, the extra (only if the pointer is not null, when
/// `extra_checa`), the table size, the error-box line when out of memory, the common operations and the stage's own
/// operations (the matches of each group) and the counter name. `None`: the stage returns 0 without writing anything.
#[derive(Clone, Copy)]
pub(crate) struct GoldcupStagePlan {
    pub(crate) league: i32,
    pub(crate) rounds: i16,
    pub(crate) extra: i16,
    pub(crate) extra_check: bool,
    pub(crate) size: u32,
    pub(crate) row: u32,
    pub(crate) ops: &'static [GoldcupScheduleOp],
    pub(crate) ops2: &'static [GoldcupScheduleOp],
    pub(crate) name: &'static str,
}

/// Builds the round table of tournament phase `f`, or returns 0 without it.
///
/// It writes the outputs, the table (`exe::crt_malloc`; when out of memory, the error box `linha` of source file `arquivo` and
/// 0) and the operations in order. The cup year (+0x40) goes as clean 16 bits to `league_round_set_date` (the original routine pushes
/// the register with garbage in the high 16 bits; `league_round_set_date` only uses the word) and signed to the cup routines.
pub(crate) unsafe fn build_phase_table(this: League, f: Option<GoldcupStagePlan>, rodadas: *mut i16, extra: *mut i16, liga: *mut i32, file: usize) -> usize {
    let f = match f {
        Some(f) => f,
        None => return 0,
    };
    if !liga.is_null() {
        *liga = f.league;
    }
    *rodadas = f.rounds;
    if !f.extra_check || !extra.is_null() {
        *extra = f.extra;
    }
    let t = exe::crt_malloc(f.size);
    if t == 0 {
        show_error_at(file, f.row);
        return 0;
    }
    covered!(f.name);
    let ano16 = (this.year() as u16) as u32;
    let ano = this.year() as i32 as u32;
    for op in f.ops.iter().chain(f.ops2.iter()) {
        match *op {
            Cqp12D(r, day, mes, anos, sem, cod, v) => {
                exe::league_round_set_date(t, r, day, mes, anos, sem, cod, ano16, v);
            }
            Cqp12L(r, j, a, b, c, v) => exe::league_round_set_match_slot(t, r, j, a, b, c, v),
            Cqp12S(r, day, mes, anos, sem) => {
                exe::cup_set_round_draw_date(t, r, day, mes, anos, sem, ano);
            }
            Cqp12J(r, day, mes, anos, sem, hora, mando) => {
                exe::cup_set_round_match_date(t, r, day, mes, anos, sem, hora, ano, mando);
            }
            Cqp12E(r, slot, sem, hora, cod, mando) => {
                exe::cup_set_round_match_day(t, r, slot, sem, hora, cod, mando);
            }
            Cqp12B(o, v) => *((t + o) as *mut u8) = v,
            Cqp12W(o, v) => write_u16(t + o, v),
            Cqp12X(o, v) => write_u32(t + o, v),
        }
    }
    t
}

/// The bytes the phase operations write into table t, in operation order.
pub(crate) unsafe fn phase_table_written_bytes(ops: &[GoldcupScheduleOp], ops2: &[GoldcupScheduleOp], t: usize) -> Vec<u8> {
    let mut v = Vec::new();
    let mut pega = |a: usize, n: usize| v.extend_from_slice(core::slice::from_raw_parts((t + a) as *const u8, n));
    for op in ops.iter().chain(ops2.iter()) {
        match *op {
            Cqp12D(r, ..) => {
                pega(r as usize * 0x41, 5);
                pega(r as usize * league_round_date::SIZE + league_round_date::VENUE_VALUE, 4);
            }
            Cqp12L(r, j, ..) => pega(r as usize * 0x41 + 5 + j as usize * 7, 7),
            Cqp12S(r, ..) => pega(r as usize * 0x68, 3),
            Cqp12J(r, ..) => {
                pega(r as usize * 0x68 + 3, 4);
                pega(r as usize * cup_round::SIZE + cup_round::VENUE_VALUE, 4);
            }
            Cqp12E(r, slot, ..) => pega(r as usize * cup_round::SIZE + cup_round::SLOT_VENUE + slot as usize * 7, 7),
            Cqp12B(o, _) => pega(o, 1),
            Cqp12W(o, _) => pega(o, 2),
            Cqp12X(o, _) => pega(o, 4),
        }
    }
    v
}

/// Side-by-side comparer for a phase table.
///
/// The original routine runs with the caller's outputs, the copy with its own outputs that start with the same values,
/// both from the same [0xb67a34]; the outputs and the bytes written to the two tables must be equal; the copy's table
/// is freed (`exe::crt_free`).
///
/// In the stage without a table only the original runs (neither writes anything; the outputs may not even exist).
pub(crate) unsafe fn compare_phase_table(name: &str, stage: u32, f: Option<GoldcupStagePlan>, rounds: *mut i16, extra: *mut i16, league: *mut i32,
    o: impl FnOnce() -> usize, c: impl FnOnce(*mut i16, *mut i16, *mut i32) -> usize) -> usize {
    let f = match f {
        Some(f) => f,
        None => {
            let a = o();
            SCOREBOARD.record(a == 0, || format!("{}(stage {}) returned {:#x}", name, stage as u8 as i8, a));
            return a;
        }
    };
    let (mut r2, mut e2) = (*rounds, if extra.is_null() { 0 } else { *extra });
    let mut l2 = if league.is_null() { 0 } else { *league };
    let reg = [(0xb67a34usize, 4usize)];
    let (a, b, igual, _, _) = crate::comparison::side_by_side(&reg, o, || c(&mut r2, if extra.is_null() { core::ptr::null_mut() } else { &mut e2 },
        if league.is_null() { core::ptr::null_mut() } else { &mut l2 }));
    let outs = *rounds == r2 && (extra.is_null() || *extra == e2) && (league.is_null() || *league == l2);
    let table = if a != 0 && b != 0 { phase_table_written_bytes(f.ops, f.ops2, a) == phase_table_written_bytes(f.ops, f.ops2, b) } else { a == 0 && b == 0 };
    if b != 0 {
        exe::crt_free(b);
    }
    SCOREBOARD.record(igual && outs && table, || format!("{}(stage {}): outs {} ({} x {}) table {}", name, stage as u8 as i8, outs, *rounds, r2, table));
    a
}

/// A Copa América, as três rodadas de cada grupo (6, 10 e 13 de julho, código 1, valor 1) com o jogo 2 vazio.
pub(crate) const COPA_AMERICA_GROUP_DATE_OPS: [GoldcupScheduleOp; 6] = [
    Cqp12D(0, 6, 6, 0, 3, 1, 1), Cqp12L(0, 2, -1, -1, -1, 0), Cqp12D(1, 0xa, 6, 0, 0, 1, 1),
    Cqp12L(1, 2, -1, -1, -1, 0), Cqp12D(2, 0xd, 6, 0, 3, 1, 1), Cqp12L(2, 2, -1, -1, -1, 0),
];
/// A Copa América, os jogos do grupo da fase −1.
pub(crate) const COPA_AMERICA_GROUP_GAMES: [GoldcupScheduleOp; 6] = [
    Cqp12L(0, 0, 2, 2, 3, 4), Cqp12L(0, 1, 3, 2, 3, 0x80), Cqp12L(1, 0, 6, 1, 3, 0x100), Cqp12L(1, 1, 6, 2, 3, 0x40),
    Cqp12L(2, 0, 2, 1, 3, 4), Cqp12L(2, 1, 2, 2, 3, 0x80),
];
/// A Copa América, os jogos do grupo da fase 0.
pub(crate) const COPA_AMERICA_GROUP_B_MATCHES: [GoldcupScheduleOp; 6] = [
    Cqp12L(0, 0, 4, 1, 3, 0x40), Cqp12L(0, 1, 4, 2, 3, 0x100), Cqp12L(1, 0, 0, 1, 3, 4), Cqp12L(1, 1, 0, 2, 3, 0x80),
    Cqp12L(2, 0, 3, 1, 3, 0x40), Cqp12L(2, 1, 3, 2, 3, 0x100),
];
/// A Copa América, os jogos do grupo da fase 1.
pub(crate) const COPA_AMERICA_GROUP_C_OPS: [GoldcupScheduleOp; 6] = [
    Cqp12L(0, 0, 5, 1, 3, 0x80), Cqp12L(0, 1, 5, 2, 3, 4), Cqp12L(1, 0, 1, 1, 3, 0x100), Cqp12L(1, 1, 1, 2, 3, 0x40),
    Cqp12L(2, 0, 4, 1, 3, 4), Cqp12L(2, 1, 4, 2, 3, 0x80),
];
/// A Copa América, o mata-mata em jogo único: quartas em 16/7 (com os confrontos fixos), semifinal em 19/7, final em 23/7 e terceiro lugar em 22/7.
pub(crate) const COPA_AMERICA_KNOCKOUT_OPS: [GoldcupScheduleOp; 80] = [
    Cqp12S(0, 0xf, 6, 0, 5), Cqp12J(0, 0x10, 6, 0, 6, 1, 1), Cqp12E(0, 0, 6, 2, 3, 4), Cqp12E(0, 1, 6, 1, 3, 0x40),
    Cqp12E(0, 2, 0, 1, 3, 0x100), Cqp12E(0, 3, 0, 2, 3, 0x80), Cqp12E(0, 4, -1, -1, -1, 0), Cqp12W(0x7, 0x78),
    Cqp12W(0x9, 0), Cqp12W(0xb, 0), Cqp12W(0xd, 0x103), Cqp12B(0x17, 0xa), Cqp12W(0x18, 8), Cqp12W(0x1a, 4),
    Cqp12W(0x1c, 8), Cqp12W(0xf, 0), Cqp12W(0x1e, 0), Cqp12B(0x20, 0), Cqp12B(0x21, 1), Cqp12B(0x22, 0),
    Cqp12X(0x5c, 0), Cqp12X(0x60, 0), Cqp12X(0x64, 0), Cqp12S(1, 0x12, 6, 0, 1), Cqp12J(1, 0x13, 6, 0, 2, 1, 1),
    Cqp12E(1, 0, 2, 1, 3, 0x40), Cqp12E(1, 1, 2, 2, 3, 4), Cqp12E(1, 2, -1, -1, -1, 0), Cqp12W(0x6f, 0x82),
    Cqp12W(0x71, 1), Cqp12W(0x73, 0), Cqp12W(0x75, 0x103), Cqp12B(0x7f, 0xa), Cqp12W(0x80, 4), Cqp12W(0x82, 2),
    Cqp12W(0x84, 0), Cqp12W(0x77, 0), Cqp12W(0x86, 0), Cqp12B(0x88, 0), Cqp12B(0x89, 1), Cqp12B(0x8a, 0),
    Cqp12X(0xc4, 0), Cqp12X(0xc8, 0), Cqp12X(0xcc, 0), Cqp12S(2, 0x14, 6, 0, 3), Cqp12J(2, 0x17, 6, 0, 6, 1, 4),
    Cqp12W(0xd7, 0x96), Cqp12W(0xd9, 2), Cqp12W(0xdb, 0), Cqp12W(0xdd, 3), Cqp12B(0xe7, 0xa), Cqp12W(0xe8, 2),
    Cqp12W(0xea, 1), Cqp12W(0xec, 0), Cqp12W(0xdf, 0), Cqp12W(0xee, 0), Cqp12B(0xf0, 0), Cqp12B(0xf1, 1),
    Cqp12B(0xf2, 0), Cqp12X(0x12c, 0), Cqp12X(0x130, 0), Cqp12X(0x134, 0), Cqp12S(3, 0x14, 6, 0, 3),
    Cqp12J(3, 0x16, 6, 0, 5, 1, 0x80), Cqp12W(0x150, 2), Cqp12W(0x141, 3), Cqp12W(0x145, 3), Cqp12W(0x13f, 0x8c),
    Cqp12W(0x143, 0), Cqp12B(0x14f, 0xa), Cqp12W(0x152, 1), Cqp12W(0x154, 0), Cqp12W(0x147, 0), Cqp12W(0x156, 0),
    Cqp12B(0x158, 0), Cqp12B(0x159, 1), Cqp12B(0x15a, 0), Cqp12X(0x194, 0), Cqp12X(0x198, 0), Cqp12X(0x19c, 0),
];
/// A Copa Africana, as três rodadas de cada grupo (8, 12 e 16 de fevereiro) com o jogo 2 vazio.
pub(crate) const AFRICAN_NATIONS_GROUP_ROUNDS: [GoldcupScheduleOp; 6] = [
    Cqp12D(0, 8, 1, 0, 6, 1, 1), Cqp12L(0, 2, -1, -1, -1, 0), Cqp12D(1, 0xc, 1, 0, 3, 1, 1),
    Cqp12L(1, 2, -1, -1, -1, 0), Cqp12D(2, 0x10, 1, 0, 0, 1, 1), Cqp12L(2, 2, -1, -1, -1, 0),
];
/// A Copa Africana, os jogos do grupo da fase −1.
pub(crate) const AFRICAN_NATIONS_GROUP_A_OPS: [GoldcupScheduleOp; 6] = [
    Cqp12L(0, 0, 5, 1, 3, 4), Cqp12L(0, 1, 6, 1, 3, 0x40), Cqp12L(1, 0, 2, 1, 3, 4), Cqp12L(1, 1, 2, 2, 3, 0x40),
    Cqp12L(2, 0, 6, 1, 3, 4), Cqp12L(2, 1, 6, 1, 3, 0x40),
];
/// A Copa Africana, os jogos do grupo da fase 0.
pub(crate) const AFRICAN_NATIONS_GROUP_GAMES: [GoldcupScheduleOp; 6] = [
    Cqp12L(0, 0, 0, 1, 3, 4), Cqp12L(0, 1, 0, 2, 3, 0x40), Cqp12L(1, 0, 3, 1, 3, 4), Cqp12L(1, 1, 3, 2, 3, 0x40),
    Cqp12L(2, 0, 0, 1, 3, 4), Cqp12L(2, 1, 0, 1, 3, 0x40),
];
/// A Copa Africana, os jogos do grupo da fase 1.
pub(crate) const AFRICAN_NATIONS_GROUP_C_MATCHES: [GoldcupScheduleOp; 6] = [
    Cqp12L(0, 0, 6, 1, 3, 0x80), Cqp12L(0, 1, 6, 2, 3, 0x80), Cqp12L(1, 0, 2, 2, 3, 0x80),
    Cqp12L(1, 1, 3, 2, 3, 0x80), Cqp12L(2, 0, 0, 2, 3, 0x80), Cqp12L(2, 1, 0, 2, 3, 0x40),
];
/// A Copa Africana, os jogos do grupo da fase 2.
pub(crate) const AFRICAN_NATIONS_GROUP_D_OPS: [GoldcupScheduleOp; 6] = [
    Cqp12L(0, 0, 0, 2, 3, 0x80), Cqp12L(0, 1, 1, 2, 3, 0x80), Cqp12L(1, 0, 4, 1, 3, 0x80),
    Cqp12L(1, 1, 4, 2, 3, 0x80), Cqp12L(2, 0, 1, 1, 3, 0x40), Cqp12L(2, 1, 1, 1, 3, 0x80),
];
/// A Copa Africana, o mata-mata em jogo único: quartas em 21/2, semifinal em 25/2, final em 28/2 e terceiro lugar em 27/2.
pub(crate) const AFRICAN_NATIONS_KNOCKOUT_OPS: [GoldcupScheduleOp; 80] = [
    Cqp12S(0, 0x12, 1, 0, 2), Cqp12J(0, 0x15, 1, 0, 5, 1, 1), Cqp12E(0, 0, 4, 2, 3, 0x80), Cqp12E(0, 1, 5, 1, 3, 4),
    Cqp12E(0, 2, 5, 2, 3, 0x40), Cqp12E(0, 3, 6, 1, 3, 0x40), Cqp12E(0, 4, -1, -1, -1, 0), Cqp12W(0x7, 0x78),
    Cqp12W(0x9, 0), Cqp12W(0xb, 0), Cqp12W(0xd, 0x303), Cqp12B(0x17, 0xa), Cqp12W(0x18, 8), Cqp12W(0x1a, 4),
    Cqp12W(0x1c, 8), Cqp12W(0xf, 0), Cqp12W(0x1e, 0), Cqp12B(0x20, 0), Cqp12B(0x21, 1), Cqp12B(0x22, 0),
    Cqp12X(0x5c, 0), Cqp12X(0x60, 0), Cqp12X(0x64, 0), Cqp12S(1, 0x17, 1, 0, 0), Cqp12J(1, 0x19, 1, 0, 2, 1, 1),
    Cqp12E(1, 0, 2, 1, 3, 4), Cqp12E(1, 1, 2, 2, 3, 0x80), Cqp12E(1, 2, -1, -1, -1, 0), Cqp12W(0x6f, 0x82),
    Cqp12W(0x71, 1), Cqp12W(0x73, 0), Cqp12W(0x75, 0x303), Cqp12B(0x7f, 0xa), Cqp12W(0x80, 4), Cqp12W(0x82, 2),
    Cqp12W(0x84, 0), Cqp12W(0x77, 0), Cqp12W(0x86, 0), Cqp12B(0x88, 0), Cqp12B(0x89, 1), Cqp12B(0x8a, 0),
    Cqp12X(0xc4, 0), Cqp12X(0xc8, 0), Cqp12X(0xcc, 0), Cqp12S(2, 0x1a, 1, 0, 3), Cqp12J(2, 0x1c, 1, 0, 5, 1, 4),
    Cqp12W(0xd7, 0x96), Cqp12W(0xd9, 2), Cqp12W(0xdb, 0), Cqp12W(0xdd, 0x203), Cqp12B(0xe7, 0xa), Cqp12W(0xe8, 2),
    Cqp12W(0xea, 1), Cqp12W(0xec, 0), Cqp12W(0xdf, 0), Cqp12W(0xee, 0), Cqp12B(0xf0, 0), Cqp12B(0xf1, 1),
    Cqp12B(0xf2, 0), Cqp12X(0x12c, 0), Cqp12X(0x130, 0), Cqp12X(0x134, 0), Cqp12S(3, 0x1a, 1, 0, 3),
    Cqp12J(3, 0x1b, 1, 0, 4, 2, 0x40), Cqp12W(0x13f, 0x8c), Cqp12W(0x141, 3), Cqp12W(0x143, 0), Cqp12W(0x145, 0x203),
    Cqp12B(0x14f, 0xa), Cqp12W(0x150, 2), Cqp12W(0x152, 1), Cqp12W(0x154, 0), Cqp12W(0x147, 0), Cqp12W(0x156, 0),
    Cqp12B(0x158, 0), Cqp12B(0x159, 1), Cqp12B(0x15a, 0), Cqp12X(0x194, 0), Cqp12X(0x198, 0), Cqp12X(0x19c, 0),
];
/// The Confederations Cup: the three rounds of each group (29 July, 1 and 4 August) with match 2 empty.
pub(crate) const CONFED_CUP_GROUP_ROUNDS: [GoldcupScheduleOp; 6] = [
    Cqp12D(0, 0x1d, 6, 0, 5, 2, 1), Cqp12L(0, 2, -1, -1, -1, 0), Cqp12D(1, 1, 7, 0, 1, 1, 1),
    Cqp12L(1, 2, -1, -1, -1, 0), Cqp12D(2, 4, 7, 0, 4, 2, 1), Cqp12L(2, 2, -1, -1, -1, 0),
];
/// The Confederations Cup: the group matches of stage −1.
pub(crate) const CONFED_CUP_GROUP_A_OPS: [GoldcupScheduleOp; 6] = [
    Cqp12L(0, 0, 6, 1, 3, 4), Cqp12L(0, 1, 6, 2, 3, 0x40), Cqp12L(1, 0, 1, 1, 3, 4), Cqp12L(1, 1, 1, 2, 3, 0x40),
    Cqp12L(2, 0, 3, 1, 3, 4), Cqp12L(2, 1, 3, 2, 3, 0x40),
];
/// The Confederations Cup: the group matches of stage 0.
pub(crate) const CONFED_CUP_GROUP_GAMES: [GoldcupScheduleOp; 6] = [
    Cqp12L(0, 0, 5, 1, 3, 0x40), Cqp12L(0, 1, 5, 2, 3, 4), Cqp12L(1, 0, 2, 1, 3, 0x40), Cqp12L(1, 1, 2, 2, 3, 4),
    Cqp12L(2, 0, 4, 1, 3, 4), Cqp12L(2, 1, 4, 2, 3, 0x40),
];
/// The Confederations Cup: the single-match knockout, with the semi-final on 6 August, the final on 9 August and the
/// third-place match on 8 August.
pub(crate) const CONFED_CUP_KNOCKOUT: [GoldcupScheduleOp; 57] = [
    Cqp12S(0, 5, 7, 0, 5), Cqp12J(0, 6, 7, 0, 6, 1, 1), Cqp12E(0, 0, 6, 1, 3, 0x40), Cqp12E(0, 1, 6, 1, 3, 4),
    Cqp12E(0, 2, -1, -1, -1, 0), Cqp12W(0x7, 0x82), Cqp12W(0x9, 0), Cqp12W(0xb, 0), Cqp12W(0xd, 0x383),
    Cqp12B(0x17, 0xa), Cqp12W(0x18, 4), Cqp12W(0x1a, 2), Cqp12W(0x1c, 4), Cqp12W(0xf, 0), Cqp12W(0x1e, 0),
    Cqp12B(0x20, 0), Cqp12B(0x21, 1), Cqp12B(0x22, 0), Cqp12X(0x5c, 0), Cqp12X(0x60, 0), Cqp12X(0x64, 0),
    Cqp12S(1, 7, 7, 0, 0), Cqp12J(1, 9, 7, 0, 2, 1, 4), Cqp12W(0x6f, 0x96), Cqp12W(0x71, 1), Cqp12W(0x73, 0),
    Cqp12W(0x75, 0x83), Cqp12B(0x7f, 0xa), Cqp12W(0x80, 2), Cqp12W(0x82, 1), Cqp12W(0x84, 0), Cqp12W(0x77, 0),
    Cqp12W(0x86, 0), Cqp12B(0x88, 0), Cqp12B(0x89, 1), Cqp12B(0x8a, 0), Cqp12X(0xc4, 0), Cqp12X(0xc8, 0),
    Cqp12X(0xcc, 0), Cqp12S(2, 7, 7, 0, 0), Cqp12J(2, 8, 7, 0, 1, 1, 0x40), Cqp12W(0xd7, 0x8c), Cqp12W(0xd9, 2),
    Cqp12W(0xdb, 0), Cqp12W(0xdd, 0x83), Cqp12B(0xe7, 0xa), Cqp12W(0xe8, 2), Cqp12W(0xea, 1), Cqp12W(0xec, 0),
    Cqp12W(0xdf, 0), Cqp12W(0xee, 0), Cqp12B(0xf0, 0), Cqp12B(0xf1, 1), Cqp12B(0xf2, 0), Cqp12X(0x12c, 0),
    Cqp12X(0x130, 0), Cqp12X(0x134, 0),
];

/// Copa America phase description by signed phase byte (groups below 2, knockout at 2).
pub(crate) fn copa_america_phase(stage: u32) -> Option<GoldcupStagePlan> {
    let f = stage as u8 as i8;
    if f < 2 {
        let games: &'static [GoldcupScheduleOp] = match f {
            -1 => &COPA_AMERICA_GROUP_GAMES,
            0 => &COPA_AMERICA_GROUP_B_MATCHES,
            1 => &COPA_AMERICA_GROUP_C_OPS,
            _ => &[],
        };
        Some(GoldcupStagePlan { league: 1, rounds: 3, extra: (f as i16).wrapping_add(0x420), extra_check: false, size: 0xc3, row: 0x9c,
            ops: &COPA_AMERICA_GROUP_DATE_OPS, ops2: games, name: "cqp_12 grupos da copa america" })
    } else if f == 2 {
        Some(GoldcupStagePlan { league: 0, rounds: 4, extra: 0, extra_check: false, size: 0x1a0, row: 0xd6,
            ops: &COPA_AMERICA_KNOCKOUT_OPS, ops2: &[], name: "cqp_12 mata-mata da copa america" })
    } else {
        None
    }
}

/// rule: the Copa América has three groups (stages −1, 0 and 1, ids 0x41f to 0x421) of three rounds on 6, 10 and 13
/// July, each round with the group's two fixed matches (pairings and venue); the knockout (stage 2) in single matches:
/// quarter-finals on 16/7 with fixed pairings (the two best third-placed teams [inference]), semi-final on 19/7, third
/// place on 22/7 and final on 23/7 (venue 4, neutral ground [inference]); category 10; tie-break 0x103 up to the
/// semi-final and 3 in the final; no prizes
/// Original: `GoldCup::create_schedule` (0x5e0900, goldcup.cpp, thiscall, ret 0x10).
pub(crate) unsafe extern "thiscall" fn goldcup_create_schedule(this: usize, stage: u32, rounds: *mut i16, extra: *mut i16, league: *mut i32) -> usize {
    build_phase_table(League(this), copa_america_phase(stage), rounds, extra, league, 0x9cd640)
}

/// African Nations Cup phase description (groups below 3, knockout at 3).
pub(crate) fn african_nations_phase(stage: u32) -> Option<GoldcupStagePlan> {
    let f = stage as u8 as i8;
    if f < 3 {
        let games: &'static [GoldcupScheduleOp] = match f {
            -1 => &AFRICAN_NATIONS_GROUP_A_OPS,
            0 => &AFRICAN_NATIONS_GROUP_GAMES,
            1 => &AFRICAN_NATIONS_GROUP_C_MATCHES,
            2 => &AFRICAN_NATIONS_GROUP_D_OPS,
            _ => &[],
        };
        Some(GoldcupStagePlan { league: 1, rounds: 3, extra: (f as i16).wrapping_add(0x3e9), extra_check: false, size: 0xc3, row: 0x9e,
            ops: &AFRICAN_NATIONS_GROUP_ROUNDS, ops2: games, name: "cqp_12 grupos da copa africana" })
    } else if f == 3 {
        Some(GoldcupStagePlan { league: 0, rounds: 4, extra: 0, extra_check: false, size: 0x1a0, row: 0xe0,
            ops: &AFRICAN_NATIONS_KNOCKOUT_OPS, ops2: &[], name: "cqp_12 mata-mata da copa africana" })
    } else {
        None
    }
}

/// Confederations Cup phase description (groups below 1, knockout at 1).
pub(crate) fn confed_cup_phase(stage: u32) -> Option<GoldcupStagePlan> {
    let f = stage as u8 as i8;
    if f < 1 {
        let games: &'static [GoldcupScheduleOp] = match f {
            -1 => &CONFED_CUP_GROUP_A_OPS,
            0 => &CONFED_CUP_GROUP_GAMES,
            _ => &[],
        };
        Some(GoldcupStagePlan { league: 1, rounds: 3, extra: (f as i16).wrapping_add(0x3e9), extra_check: false, size: 0xc3, row: 0x95,
            ops: &CONFED_CUP_GROUP_ROUNDS, ops2: games, name: "cqp_12 grupos da copa das confederacoes" })
    } else if f == 1 {
        Some(GoldcupStagePlan { league: 0, rounds: 3, extra: 0, extra_check: false, size: 0x138, row: 0xc7,
            ops: &CONFED_CUP_KNOCKOUT, ops2: &[], name: "cqp_12 mata-mata da copa das confederacoes" })
    } else {
        None
    }
}

/// Writes the byte/word rule fields of a national-team tournament league; the win points (+0xc2) come separately.
pub(crate) unsafe fn goldcup_write_rule_fields(this: usize, fields: &[(usize, u8, u32)], win: u8) {
    for &(o, n, v) in fields {
        if n == 1 {
            write_u8(this + o, if o == 0xc2 { win } else { v as u8 });
        } else {
            write_u16(this + o, v as u16);
        }
    }
}

/// First word of Date(day, month, competition year + offset, weekday).
pub(crate) unsafe fn competition_date_word(this: League, day: u32, month: u32, year: i16, week: u32) -> u16 {
    let mut d = [0u8; 8];
    // simplification: the year goes in a register with garbage in the high 16 bits; 0x549f70 reads it as a word
    let a = this.year().wrapping_add(year) as u16 as u32;
    exe::date_date_549f70((d.as_mut_ptr()) as *mut [u16; 4], day, month, a, week);
    core::ptr::read_unaligned(d.as_ptr() as *const u16)
}

/// Runs the original set_up_rules and checks the fields, +0xb6 date, +0xb8 and return value 1.
pub(crate) unsafe fn check_set_up_rules(name: &str, this: usize, fields: &[(usize, u8, u32)], data: (u32, u32, i16, u32), b8: u16, o: impl FnOnce() -> u32) -> u32 {
    let this = League(this);
    let word = competition_date_word(this, data.0, data.1, data.2, data.3);
    let r = o();
    let mut errados: [(usize, u32); 4] = [(0, 0); 4];
    let mut k = 0;
    for &(off, n, v) in fields {
        let (lido, v) = if n == 1 { (read_u8(this.addr() + off) as u32, v & 0xff) } else { (read_u16(this.addr() + off) as u32, v & 0xffff) };
        if lido != v && k < 4 {
            errados[k] = (off, lido);
            k += 1;
        }
    }
    let b6 = this.next_draw_day() as u16;
    let lido8 = this.next_draw_year_offset() as u16;
    SCOREBOARD.record(r == 1 && k == 0 && b6 == word && lido8 == b8, || format!("{}({:#x}) returned {} fields errados {:x?} date {:#x} prevista {:#x} +0xb8 {:#x}", name, this.addr(), r, &errados[..k], b6, word, lido8));
    r
}

pub(crate) const COPA_AMERICA_RULE_FIELDS: [(usize, u8, u32); 15] = [(0xc2, 1, 3), (0xc7, 1, 3), (0x4a, 1, 3), (0x3c, 2, 1), (0xc3, 1, 1), (0xc4, 1, 0xa), (0x43, 1, 2),
    (0xc5, 1, 1), (0xc6, 1, 2), (0xc8, 1, 0), (0xbe, 1, 2), (0xbf, 1, 0), (0xc0, 1, 0), (0xc1, 1, 0), (0x49, 1, 7)];

/// rule: the Copa America groups are single round robin, 3 points a win and 1 a draw, tiebreak by codes 1, 2 and 3
/// [inference: goal difference, goals for, wins]; two qualifiers per group; national teams; category 10 on each match;
/// 7 substitutes and 3 changes; the date of 20 of month 2 of the competition year on weekday 5 [inference: the draw
/// date]
/// Original: `GoldCup::set_up_rules` (0x5e12d0, goldcup.cpp, thiscall, ret 0).
pub(crate) unsafe extern "thiscall" fn goldcup_set_up_rules(this: usize) -> u32 {
    covered!("cqk_10 copa america rules");
    let win = 3; // cqk10: the win in the Copa América groups
    goldcup_write_rule_fields(this, &COPA_AMERICA_RULE_FIELDS, win);
    let day = 0x14; // cqk10: the day of the Copa América date
    let word = competition_date_word(League(this), day, 2, 0, 5);
    finish_rules_setup(League(this), word, 0)
}

// simplification: virtual +0x3c allocates the rounds table: it does not run twice. Original only; the plan checks the rules.

pub(crate) const AFRICAN_NATIONS_RULE_FIELDS: [(usize, u8, u32); 14] = [(0x43, 1, 2), (0xc6, 1, 2), (0xbe, 1, 2), (0xc2, 1, 3), (0xc7, 1, 3), (0x4a, 1, 3), (0x3c, 2, 1),
    (0xc3, 1, 1), (0xc4, 1, 0xa), (0xc5, 1, 1), (0xbf, 1, 0), (0xc0, 1, 0), (0xc1, 1, 0), (0x49, 1, 7)];

// simplification: virtual +0x3c allocates the rounds table: it does not run twice. Original only; the plan checks the rules.

pub(crate) const OCEANIA_RULE_FIELDS: [(usize, u8, u32); 14] = [(0xc2, 1, 3), (0xc7, 1, 3), (0x4a, 1, 3), (0x43, 1, 2), (0xc6, 1, 2), (0x3c, 2, 1), (0xc3, 1, 1),
    (0xc4, 1, 0xa), (0xc5, 1, 1), (0xbe, 1, 1), (0xbf, 1, 0), (0xc0, 1, 0), (0xc1, 1, 0), (0x49, 1, 7)];

// simplification: virtual +0x3c allocates the rounds table: it does not run twice. Original only; the plan checks the rules.

/// rule: the Copa América moves on one stage when the current one ends; after the 2 group stages (on reaching 2) it
/// builds the knockout; going past the last stage is an error
/// Original: `GoldCup::advance_stage` (0x5e1620, goldcup.cpp, thiscall, ret 0).
pub(crate) unsafe extern "thiscall" fn goldcup_advance_stage(this: usize) {
    con_merc_cup_advance_stage_cqs11_next_stage(League(this), 0x9cd640, 0x29d, 2, 0x5e18a0, "cqs_11 mata-mata da copa america");
}

/// rule: the Copa America follows the African Nations Cup rule with two group stages (the knockout at stage 2)
/// Original: `GoldCup::update_staff_records_for_status` (0x5e13b0, goldcup.cpp, thiscall, ret 0x18).
pub(crate) unsafe extern "thiscall" fn goldcup_update_staff_records_for_status(this: usize, club: usize, outcome: u32, stage: u32, _a4: u32, game: usize, a6: u32) -> u32 {
    national_tournament_staff_records(1, League(this), club, outcome, stage, game, a6, 2)
}

/// rule: the news text of a nation's Copa América fate: in the group stages (stage below 2) only the quarter-final
/// qualification (fate 6) has a text, "<team> qualify for quarter finals"; in the knockout (stage 2) the win, the
/// runners-up place, the third and fourth places, the elimination ("knocked out of") and any other fate ("through to
/// next round in") of the competition; from stage 3 on there is no text
///
/// The arguments: the club index `club_index` in [`G_CLUB_TABLE`] (`club::SIZE` each), the fate byte `fate`, the stage
/// byte `stage` (signed), four values passed on (`a3`..`a7`), `full_sentence` and the Text `text`.
///
/// Stage below 2: fate other than 6 writes nothing. With `full_sentence`, the shared qualification sentence 0x4b4590
/// (club_index, a3, the competition record `league::COMPETITION`, 6, full_sentence, text: 6 pushes; add esp, 0x18 ->
/// cdecl). Otherwise `langlib_sprintf` (`FN_LANGLIB_SPRINTF`, cdecl, variadic) into the shared buffer 0xde1f64 of
/// template 0x98737c with the club's gender (`club::SHORT_GENDER_NAME`, signed byte, twice) and short name
/// (`club::SHORT_NAME`), set as the text (`exe::text_set_string`: push; mov ecx, text -> thiscall, ret 4) with the
/// club's link (`exe::text_add_link`(text, short name, 0x7d5, club): 3 pushes -> thiscall, ret 0xc).
///
/// Stage 2: with `full_sentence`, the shared knockout sentence 0x4b0b80 (club_index, a4, a7, fate, a5, text: cdecl).
/// Otherwise the template of `copa_america_fate_template` with the club's gender twice, the competition's gender
/// (`competition::SHORT_GENDER_NAME`) twice, the club's and the competition's short names, set as the text, with the
/// club's link (0x7d5) and the competition's (`competition::SHORT_NAME`, 0x7d0, the record).
/// Original: `GoldCup::build_fate_news_text` (0x5e0f50, goldcup.cpp, thiscall, ret 0x28).
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe extern "thiscall" fn goldcup_build_fate_news_text(this: usize, club_index: u32, fate: u32, stage: u32, a3: u32, a4: u32, a5: u32, a6: u32, a7: u32, full_sentence: u32, text: usize) {
    let this = League(this);
    let _ = a6;
    let comp = this.competition().addr();
    let club = Club(read_usize(G_CLUB_TABLE).wrapping_add((club_index as usize).wrapping_mul(club::SIZE)));
    let sprintf: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_LANGLIB_SPRINTF);
    let club_gender = club.short_gender_name() as i8 as i32;
    let s = stage as u8 as i8;
    // simplification: on the paths without text the original leaves al with the stage or the fate byte; the callers do not read it
    if s < 2 {
        if fate as u8 != 6 {
            return;
        }
        covered!("cqz_14 copa america quarter finals");
        if full_sentence != 0 {
            let sentence: unsafe extern "C" fn(u32, u32, usize, u32, u32, usize) = core::mem::transmute(FN_COMP_UTIL_WRITE_GROUP_QUALIFY_NEWS);
            sentence(club_index, a3, comp, 6, full_sentence, text);
            return;
        }
        sprintf(0xde1f64, 0x98737c, club_gender, club_gender, club.addr() + club::SHORT_NAME);
        exe::text_set_string(text, 0xde1f64 as *const u8);
        exe::text_add_link(text, (club.addr() + club::SHORT_NAME) as *const u8, 0x7d5, club);
        return;
    }
    if s != 2 {
        return;
    }
    covered!("cqz_14 copa america knockout fate");
    if full_sentence != 0 {
        let sentence: unsafe extern "C" fn(u32, u32, u32, u32, u32, usize) = core::mem::transmute(FN_COMP_UTIL_WRITE_CUP_TIE_RESULT_NEWS);
        sentence(club_index, a4, a7, fate, a5, text);
        return;
    }
    let comp_gender = read_u8(comp + competition::SHORT_GENDER_NAME) as i8 as i32;
    sprintf(0xde1f64, copa_america_fate_template(fate as u8), club_gender, club_gender, comp_gender, comp_gender, club.addr() + club::SHORT_NAME, comp + competition::SHORT_NAME);
    exe::text_set_string(text, 0xde1f64 as *const u8);
    exe::text_add_link(text, (club.addr() + club::SHORT_NAME) as *const u8, 0x7d5, club);
    exe::text_add_link(text, (comp + competition::SHORT_NAME) as *const u8, 0x7d0, comp);
}

/// Comparer for `goldcup_build_fate_news_text`: side by side into two Texts (`compare_text_writer`).
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe extern "thiscall" fn compare_goldcup_build_fate_news_text(this: usize, club_index: u32, fate: u32, stage: u32, a3: u32, a4: u32, a5: u32, a6: u32, a7: u32, full_sentence: u32, text: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, u32, u32, u32, u32, u32, u32, u32, u32, u32, usize)>(IDX_GOLDCUP_BUILD_FATE_NEWS_TEXT);
    compare_text_writer(text, || o(this, club_index, fate, stage, a3, a4, a5, a6, a7, full_sentence, text),
        |t| goldcup_build_fate_news_text(this, club_index, fate, stage, a3, a4, a5, a6, a7, full_sentence, t),
        || format!("goldcup_build_fate_news_text(club {}, fate {}, stage {}, full {})", club_index, fate as u8, stage as u8 as i8, full_sentence));
}

/// The Copa América at career creation: the edition is the game's own year, moved to the first odd year (1997, 1999,
/// 2001...: in a 2001 game, July 2001); vtable 0x96b400, 3 stages, the rules GoldCup::set_up_rules (0x5e12d0) and the
/// error boxes of lines 0x56 and 0x5d (`build_nations_tournament`).
/// Original: `GoldCup::GoldCup` (0x5e0660, goldcup.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn construct_goldcup(this: usize, year: u32, record: usize) -> usize {
    covered!("cqw_10 copa america");
    let edition = nations_cup_edition(year as i16, 1); // cqw10: the Copa América in an odd year
    build_nations_tournament(League(this), edition, record, 0x96b400, 3, 0x5e12d0, 0x9cd640, (0x56, 0x5d))
}

/// Comparer for `construct_goldcup`.
pub(crate) unsafe extern "thiscall" fn compare_construct_goldcup(this: usize, year: u32, record: usize) -> usize {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, u32, usize) -> usize>(IDX_CONSTRUCT_GOLDCUP);
    compare_nations_tournament_ctor("construct_goldcup", League(this), record, 0x96b400, nations_cup_edition(year as i16, 1), || o(this, year, record))
}

/// The Copa América fate templates of the knockout (stage 2), by fate byte: 1 win, 2 runners-up, 3 third place, 4
/// fourth place, 0xff knocked out; any other, "through to next round" (0x987198).
pub(crate) fn copa_america_fate_template(fate: u8) -> usize {
    match fate {
        1 => 0x98732c, // cqz14: "win"
        2 => 0x9872c8,
        3 => 0x987264,
        4 => 0x987200,
        0xff => 0x98713c,
        _ => 0x987198,
    }
}

/// The Copa América knockout (stage 2): the eight quarter-finalists are the three group winners, the three
/// runners-up and the two best thirds, in a shuffled draw.
///
/// The thirds are ranked in a temporary League_Stage of 3 teams (`exe::crt_operator_new`(0xee); League_Stage::
/// League_Stage `FN_LEAGUE_STAGE_LEAGUE_STAGE`, thiscall, ret 0x58: the cup, 3, no list, 0, `.competition()`, no table,
/// 0, `.win_points()`, `.draw_points()`, 0, &`league::TIEBREAKS`, &`league::PROMOTED_COUNT`, `.year()`, −2, 0, 0, 1, 0,
/// 2, −1, 0, 2; the new is not checked): its row g + 1 is a copy of row 2 of group g's table with the position history
/// pointer cleared, and the table is sorted (`exe::league_sort_table`(stage, 0)). A vector of 8 (`exe::crt_malloc`(0x20);
/// out of memory: the box at line 0x30b and nothing more): A's winner and runner-up, B's, C's, then the two best thirds.
/// The worst third goes out of the statistics (the cup's virtual `comp_vtable::SET_CLUB_PROGRESS`(club, −1, 3, 3, 3)).
/// Each group then updates its positions and statuses (its virtual `league_vtable::UPDATE_POSITIONS_AND_STATUS`,
/// thiscall, ret 0) and announces through its own virtual `comp_vtable::ANNOUNCE_TEAM_STATUS` (5 pushes, thiscall):
/// its third, when one of the two best, through (6, one more place in its `league::PROMOTED_COUNT`), otherwise out
/// (−2); its fourth always out (−2). The temporary stage is destroyed (virtual 0 with 1), the vector shuffled
/// (`exe::comp_util_shuffle_pointer_array`(vector, 8), cdecl) and the knockout built (`nations_knockout_from`, stage
/// 2, 8 teams; no stage: the box at line 0x35e).
/// Original: `GoldCup::create_knockout_stage` (0x5e18a0, goldcup.cpp, thiscall, ret 0).
pub(crate) unsafe extern "thiscall" fn goldcup_create_knockout_stage(this: usize) {
    let this = League(this);
    #[allow(clippy::type_complexity)]
    let construct: unsafe extern "thiscall" fn(usize, usize, u32, usize, u32, usize, usize, u32, u32, u32, u32, usize, usize, u32, u32, u32, u32, u32, u32, u32, i32, u32, u32) -> usize =
        core::mem::transmute(FN_LEAGUE_STAGE_LEAGUE_STAGE);
    let league = this;
    let p = exe::crt_operator_new(0xee);
    let thirds = if p != 0 {
        construct(p, this.addr(), 3, 0, 0, league.competition().addr(), 0, 0, league.win_points() as u32, league.draw_points() as u32, 0, this.addr() + league::TIEBREAKS,
            this.addr() + league::PROMOTED_COUNT, league.year() as u16 as u32, (-2i32) as u32, 0, 0, 1, 0, 2, -1, 0, 2)
    } else {
        0
    };
    // the original reads the temporary stage's table without checking the new (a null stage faults, as here)
    for g in -1i8..2 {
        let row = League(thirds).table() + (g + 1) as usize * league_table_row::SIZE;
        let third = League(copa_america_group(league, g)).table() + 2 * league_table_row::SIZE; // cx07_2: the third of each group
        core::ptr::copy_nonoverlapping(third as *const u8, row as *mut u8, league_table_row::SIZE);
        write_usize(row + league_table_row::POSITION_HISTORY, 0);
    }
    exe::league_sort_table(thirds, 0);
    let teams = exe::crt_malloc(0x20);
    if teams == 0 {
        return show_error_at(GOLDCUP_SOURCE, 0x30b);
    }
    let mut k = 0usize;
    for g in -1i8..2 {
        let group = copa_america_group(league, g);
        for r in 0..2 {
            write_usize(teams + k * 4, table_row_club(group, r));
            k += 1;
        }
    }
    let best_thirds = 2; // cx07_2: the best thirds that go through
    for r in 0..best_thirds {
        write_usize(teams + (6 + r as usize) * 4, table_row_club(thirds, r));
    }
    covered!("cx07_2 copa america quarter-finalists");
    let progress: unsafe extern "thiscall" fn(usize, usize, i32, u32, u32, u32) = core::mem::transmute(read_usize(read_usize(this.addr()) + comp_vtable::SET_CLUB_PROGRESS));
    progress(this.addr(), table_row_club(thirds, 2), -1, 3, 3, 3);
    for g in -1i8..2 {
        let group = copa_america_group(league, g);
        let update: unsafe extern "thiscall" fn(usize) = core::mem::transmute(read_usize(read_usize(group) + league_vtable::UPDATE_POSITIONS_AND_STATUS));
        update(group);
        let announce: unsafe extern "thiscall" fn(usize, usize, u32, u32, u32, u32) = core::mem::transmute(read_usize(read_usize(group) + comp_vtable::ANNOUNCE_TEAM_STATUS));
        // simplification: the original pushes a dword whose low byte is the group and whose high bytes are stack
        // leftovers; the announcement reads the byte
        let third = table_row_club(group, 2);
        if third != table_row_club(thirds, 0) && third != table_row_club(thirds, 1) {
            announce(group, third, 0xfe, g as u8 as u32, 0, 0);
        } else {
            covered!("cx07_2 third through");
            write_u8(group + league::PROMOTED_COUNT, read_u8(group + league::PROMOTED_COUNT).wrapping_add(1));
            announce(group, third, 6, g as u8 as u32, 0, 0);
        }
        announce(group, table_row_club(group, 3), 0xfe, g as u8 as u32, 0, 0);
    }
    if thirds != 0 {
        let destroy: unsafe extern "thiscall" fn(usize, u32) = core::mem::transmute(read_usize(read_usize(thirds) + comp_vtable::SCALAR_DELETING_DESTRUCTOR));
        destroy(thirds, 1);
    }
    exe::comp_util_shuffle_pointer_array(teams, 8);
    nations_knockout_from(league, 2, 8, teams, GOLDCUP_SOURCE, 0x35e);
}

/// Comparer for `goldcup_create_knockout_stage`: only the original (the stages allocate, the draw is shuffled and the
/// first round drawn, the statuses announced); then the plan (`check_nations_knockout`).
pub(crate) unsafe extern "thiscall" fn compare_goldcup_create_knockout_stage(this: usize) {
    original_fn::<unsafe extern "thiscall" fn(usize)>(IDX_GOLDCUP_CREATE_KNOCKOUT_STAGE)(this);
    check_nations_knockout("goldcup_create_knockout_stage", League(this), 2);
}

/// Stores a nation's progress in the Copa América statistics (`group_championship_progress` of cx04_5): in the group
/// stages (below 2) current 1, 2→5, 3→9, 4→10; best 1, 2, 3→1, 4→10; worst 1, 2→5, 3→9, 4→10; afterwards as they
/// come.
/// Original: `GoldCup::set_club_progress` (0x5e2500, goldcup.cpp, thiscall, ret 0x14).
pub(crate) unsafe extern "thiscall" fn goldcup_set_club_progress(this: usize, club: usize, stage: u32, current: u32, best: u32, worst: u32) {
    covered!("cx07_2 copa america progress");
    group_championship_progress(this, club, stage, current, best, worst, 2, [[5, 5, 9, 0xa], [1, 1, 1, 0xa], [5, 5, 9, 0xa]]); // cx07_2: the Copa América codes
}

/// Comparer for `goldcup_set_club_progress`: side by side on the 3 bytes of the nation's entry
/// (`compare_group_championship_progress` of cx04_5).
pub(crate) unsafe extern "thiscall" fn compare_goldcup_set_club_progress(this: usize, club: usize, stage: u32, current: u32, best: u32, worst: u32) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, u32, u32, u32)>(IDX_GOLDCUP_SET_CLUB_PROGRESS);
    compare_group_championship_progress("goldcup_set_club_progress", this, club, || o(this, club, stage, current, best, worst),
        || goldcup_set_club_progress(this, club, stage, current, best, worst));
}

/// The knockout stage `stage` of a national-team tournament from the `count` teams in the vector `teams`: the round
/// table through the virtual `comp_vtable::CREATE_SCHEDULE` (push 0; push &id; push &rounds; push stage; mov ecx ->
/// thiscall, ret 0x10), the stage (`exe::crt_operator_new`(0xb2); Cup_Stage::Cup_Stage `FN_CUP_STAGE_CUP_STAGE`,
/// thiscall, ret 0x3c: the tournament, `count`, the vector, the rounds, `.competition()`, the round table, `.year()`,
/// `stage`, 4, the stage id, 0x14, 0, 0, 0, 0; the words with garbage in the high bytes, which the constructor does not
/// read) into `.stages()`[stage]; the vector and the round table freed (`exe::crt_free`). No stage: the box at line
/// `line` of `file`. Otherwise its first round is set up (`exe::cup_set_up_round`(stage, 0)) and
/// `.set_current_stage(stage)`.
pub(crate) unsafe fn nations_knockout_from(this: League, stage: u32, count: u32, teams: usize, file: usize, line: u32) {
    #[allow(clippy::type_complexity)]
    let construct: unsafe extern "thiscall" fn(usize, usize, u32, usize, u32, usize, usize, u32, u32, u32, u32, u32, u32, u32, u32, u32) -> usize =
        core::mem::transmute(FN_CUP_STAGE_CUP_STAGE);
    let create: unsafe extern "thiscall" fn(usize, u32, *mut i16, *mut i16, usize) -> usize = core::mem::transmute(read_usize(read_usize(this.addr()) + comp_vtable::CREATE_SCHEDULE));
    let (mut rounds, mut id) = (0i16, 0i16);
    let table = create(this.addr(), stage, &mut rounds, &mut id, 0);
    let p = exe::crt_operator_new(0xb2);
    let knockout = if p != 0 {
        construct(p, this.addr(), count, teams, rounds as u16 as u32, this.competition().addr(), table, this.year() as u16 as u32, stage, 4, id as u16 as u32, 0x14, 0, 0, 0, 0)
    } else {
        0
    };
    write_usize(this.stages() + stage as usize * 4, knockout);
    exe::crt_free(teams);
    exe::crt_free(table);
    let knockout = read_usize(this.stages() + stage as usize * 4);
    if knockout == 0 {
        return show_error_at(file, line);
    }
    exe::cup_set_up_round(knockout, 0);
    this.set_current_stage(stage as usize);
}

/// The plan of a knockout builder that only the original runs: the stage at `.stages()`[stage] and
/// `.current_stage()` = stage.
pub(crate) unsafe fn check_nations_knockout(name: &str, this: League, stage: usize) {
    let ok = this.stages() != 0 && read_usize(this.stages() + stage * 4) != 0 && this.current_stage() == stage;
    SCOREBOARD.record(ok, || format!("{}({:#x}): stage {} (knockout expected at {})", name, this.addr(), this.current_stage() as i32, stage));
}

/// The table of group `g` of the Copa América: group A (−1) is the cup's own table, B and C the stages 0 and 1.
/// The club of row `row` of a league's table (League::get_table_row, the club at the row's start); the same helper as
/// the cx05_3 item's, which is still held in the queue (28/11/2026: cx07_2 came in calling it).
pub(crate) unsafe fn table_row_club(league: usize, row: i32) -> usize {
    read_usize(exe::league_get_table_row(league, row) + league_table_row::CLUB)
}

pub(crate) unsafe fn copa_america_group(this: League, g: i8) -> usize {
    if g == -1 { this.addr() } else { read_usize(this.stages() + g as usize * 4) }
}

/// The file name of goldcup.cpp for the error boxes.
pub(crate) const GOLDCUP_SOURCE: usize = 0x9cd640;

/// Destroys the Copa América (`drop_nations_tournament` of cx05_1 with its vtable).
/// Original: `GoldCup::~GoldCup` (0x5e0840, goldcup.cpp, thiscall, ret 0).
pub(crate) unsafe extern "thiscall" fn drop_goldcup(this: usize) {
    covered!("cx07_1 copa america destroyed");
    drop_nations_tournament(League(this), GOLDCUP_VTABLE);
}

/// The scalar deleting destructor of the Copa América: `GoldCup::~GoldCup` and, with bit 0 of `flags`, the object
/// (`delete_through` of cx03_3).
/// Original: `GoldCup::scalar_deleting_destructor` (0x5e0820, goldcup.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn delete_goldcup(this: usize, flags: u32) -> usize {
    delete_through(this, flags, 0x5e0840)
}

/// Comparers of the destructors and of the base virtuals: they free memory or show the error box (cannot run twice);
/// only the original runs.
pub(crate) unsafe extern "thiscall" fn compare_drop_goldcup(this: usize) {
    original_fn::<unsafe extern "thiscall" fn(usize)>(IDX_DROP_GOLDCUP)(this)
}

pub(crate) unsafe extern "thiscall" fn compare_delete_goldcup(this: usize, flags: u32) -> usize {
    original_fn::<unsafe extern "thiscall" fn(usize, u32) -> usize>(IDX_DELETE_GOLDCUP)(this, flags)
}

/// Builds the static array of four T2K font objects at 0xaebdf4 (the C runtime's vector constructor with
/// FONT::FONT 0x5b0ab0 and FONT::~FONT 0x5b0b40, 4 bytes each) and registers its destructor
/// (`t2k_fonts_static_destroy`) with atexit. Runs once, before the game's main.
/// Original: `t2k_fonts_static_init` (0x5e25d0, goldcup.cpp, cdecl).
pub(crate) unsafe extern "C" fn t2k_fonts_static_init() -> i32 {
    exe::crt_vector_constructor_iterator(0xaebdf4, 4, 4, 0x5b0ab0, 0x5b0b40);
    exe::crt_atexit(0x5e2600)
}

/// Destroys the static array of four T2K font objects at 0xaebdf4 (the C runtime's vector destructor with
/// FONT::~FONT 0x5b0b40). Runs at program exit.
/// Original: `t2k_fonts_static_destroy` (0x5e2600, goldcup.cpp, cdecl).
pub(crate) unsafe extern "C" fn t2k_fonts_static_destroy() {
    exe::crt_vector_destructor_iterator(0xaebdf4, 4, 4, 0x5b0b40);
}

/// Restores the primary surface and then the back buffer when DirectDraw reports them lost (IsLost, slot 0x60; Restore,
/// slot 0x6c), unless the display is off.
/// Original: `graphics_restore_lost_surfaces` (0x5e2e50, goldcup.cpp, cdecl).
pub(crate) unsafe extern "C" fn graphics_restore_lost_surfaces() {
    if read_u32(DISPLAY_OFF) != 0 {
        return;
    }
    for surface in [PRIMARY_SURFACE, BACK_BUFFER] {
        let s = read_usize(surface);
        if s != 0 && com_call0(s, 0x60) != 0 {
            covered!("cx07_11 surface restored");
            com_call0(read_usize(surface), 0x6c);
        }
    }
}

/// Returns the full screen flag that the display init stored.
/// Original: `graphics_is_full_screen` (0x5e2ea0, goldcup.cpp, cdecl).
pub(crate) unsafe extern "C" fn graphics_is_full_screen() -> u32 {
    read_u32(FULL_SCREEN)
}

/// Orders the rectangle (x0, y0)-(x1, y1) into `out` (left, top, right, bottom) and clamps it to the screen (0 to the
/// width or height − 1). Returns 1 when it lay fully inside, 0 when it was clamped, when the display is off or without
/// `out` (then nothing is written).
/// Original: `clip_rect_to_surface` (0x5e3680, goldcup.cpp, cdecl).
pub(crate) unsafe extern "C" fn clip_rect_to_surface(x0: i32, y0: i32, x1: i32, y1: i32, out: *mut [i32; 4]) -> u32 {
    if read_u32(DISPLAY_OFF) != 0 || out.is_null() {
        return 0;
    }
    let o = &mut *out;
    *o = [x0.min(x1), y0.min(y1), x0.max(x1), y0.max(y1)];
    let mut inside = 1;
    if o[0] < 0 {
        o[0] = 0;
        inside = 0;
    }
    if o[1] < 0 {
        o[1] = 0;
        inside = 0;
    }
    let right = read_i32(SCREEN_WIDTH) - 1;
    if o[2] > right {
        o[2] = right;
        inside = 0;
    }
    let bottom = read_i32(SCREEN_HEIGHT) - 1;
    if o[3] > bottom {
        o[3] = bottom;
        inside = 0;
    }
    inside
}

/// Returns the area of the overlap of the rectangles `a` and `b` (left, top, right, bottom, passed by value), or 0 when
/// they do not overlap.
/// Original: `rect_overlap_area` (0x5e7f00, goldcup.cpp, cdecl).
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe extern "C" fn rect_overlap_area(a0: i32, a1: i32, a2: i32, a3: i32, b0: i32, b1: i32, b2: i32, b3: i32) -> i32 {
    let w = a2.min(b2).wrapping_sub(a0.max(b0)).max(0);
    let h = a3.min(b3).wrapping_sub(a1.max(b1)).max(0);
    w.wrapping_mul(h)
}

/// Frees an image: its pixel buffer (+0xc, cleared) and then the image header itself; nothing without an image.
/// Original: `gui_free_image` (0x5e42b0, goldcup.cpp, cdecl).
pub(crate) unsafe extern "C" fn gui_free_image(image: usize) {
    if image == 0 {
        return;
    }
    cm0102_base::fina::forget(image);
    let pixels = read_usize(image + gui_image::PIXELS); // the image's pixel buffer
    if pixels != 0 {
        exe::crt_free(pixels);
        write_usize(image + gui_image::PIXELS, 0);
    }
    exe::crt_free(image);
}

/// Returns the current mouse cursor mode.
/// Original: `get_cursor_mode` (0x5e8160, goldcup.cpp, cdecl).
pub(crate) unsafe extern "C" fn get_cursor_mode() -> u32 {
    read_u32(CURSOR_MODE)
}

/// Sets the mouse cursor for mode 0, 1 or 2 when the mode changes: the cursor hidden (ShowCursor 0), the mode stored,
/// the mode's cursor set (another mode sets none) and the cursor shown again.
/// Original: `set_cursor_mode` (0x5e8170, goldcup.cpp, cdecl).
pub(crate) unsafe extern "C" fn set_cursor_mode(mode: u32) {
    if read_u32(CURSOR_MODE) == mode {
        return;
    }
    user32_show_cursor(0);
    write_u32(CURSOR_MODE, mode);
    if let Some(cursor) = cursor_of_mode(mode) {
        user32_set_cursor(cursor);
    }
    user32_show_cursor(1);
}

/// Sets the cursor of the current mode again (hidden and shown around it) when the system's cursor (GetCursor) is a
/// different one; another mode does nothing.
/// Original: `reapply_cursor_mode` (0x5e81e0, goldcup.cpp, cdecl).
pub(crate) unsafe extern "C" fn reapply_cursor_mode() {
    let Some(cursor) = cursor_of_mode(read_u32(CURSOR_MODE)) else { return };
    if user32_get_cursor() == cursor {
        return;
    }
    user32_show_cursor(0);
    user32_set_cursor(cursor);
    user32_show_cursor(1);
}

/// Stores the flag that makes the screen flip hide and redraw the cursor around each update.
/// Original: `set_software_cursor_flag` (0x5e8280, goldcup.cpp, cdecl).
pub(crate) unsafe extern "C" fn set_software_cursor_flag(on: u32) {
    write_u32(SOFTWARE_CURSOR, on);
}

/// Shuts the display down: the saved system cursor set back (when there is one) and forgotten; the three game cursors
/// destroyed (DestroyCursor) and cleared; the clipper released (slot 8) and cleared; DirectDraw's display mode restored
/// (RestoreDisplayMode, slot 0x4c), DirectDraw released and cleared; the main window hidden (ShowWindow 0), destroyed
/// and cleared; the glyph bitmaps of characters 0x20 to 0xff of the seven bitmap fonts (slots 1 to 7) freed (the
/// pointers are left as they are).
/// Original: `graphics_shutdown_display` (0x5e2cc0, goldcup.cpp, cdecl).
pub(crate) unsafe extern "C" fn graphics_shutdown_display() {
    let saved = read_usize(SAVED_SYSTEM_CURSOR);
    if saved != 0 {
        user32_set_cursor(saved);
    }
    write_usize(SAVED_SYSTEM_CURSOR, 0);
    let destroy_cursor: unsafe extern "system" fn(usize) -> i32 = core::mem::transmute(read_usize(0x9671d0)); // DestroyCursor
    for cursor in [CURSOR_BUSY, CURSOR_NORMAL, CURSOR_POINTING] {
        let c = read_usize(cursor);
        if c != 0 {
            destroy_cursor(c);
        }
        write_usize(cursor, 0);
    }
    let clipper = read_usize(CLIPPER);
    if clipper != 0 {
        com_call0(clipper, 8);
        write_usize(CLIPPER, 0);
    }
    let dd = read_usize(DIRECTDRAW);
    if dd != 0 {
        com_call0(dd, 0x4c);
        com_call0(read_usize(DIRECTDRAW), 8);
        write_usize(DIRECTDRAW, 0);
    }
    let show_window: unsafe extern "system" fn(usize, i32) -> i32 = core::mem::transmute(read_usize(0x967204)); // ShowWindow
    show_window(read_usize(MAIN_WINDOW), 0);
    let window = read_usize(MAIN_WINDOW);
    if window != 0 {
        let destroy_window: unsafe extern "system" fn(usize) -> i32 = core::mem::transmute(read_usize(0x9671cc)); // DestroyWindow
        destroy_window(window);
        write_usize(MAIN_WINDOW, 0);
    }
    covered!("cx07_11 display shut down");
    for font in 1..=7 {
        for c in 0x20..=0xffusize {
            let bitmap = read_usize(FONT_TABLE + font * FONT_SLOT_SIZE + FONT_GLYPHS + c * FONT_GLYPH_SIZE + FONT_GLYPH_BITMAP);
            if bitmap != 0 {
                exe::crt_free(bitmap);
            }
        }
    }
}

/// Comparers. What draws, sets cursors, releases DirectDraw or frees memory runs only the original; the pure helpers
/// (`clip_rect_to_surface`, `rect_overlap_area`, the getters) side by side.
pub(crate) unsafe extern "C" fn compare_t2k_fonts_static_init() -> i32 {
    original_fn::<unsafe extern "C" fn() -> i32>(IDX_T2K_FONTS_STATIC_INIT)()
}

pub(crate) unsafe extern "C" fn compare_t2k_fonts_static_destroy() {
    original_fn::<unsafe extern "C" fn()>(IDX_T2K_FONTS_STATIC_DESTROY)()
}

pub(crate) unsafe extern "C" fn compare_graphics_restore_lost_surfaces() {
    original_fn::<unsafe extern "C" fn()>(IDX_GRAPHICS_RESTORE_LOST_SURFACES)()
}

pub(crate) unsafe extern "C" fn compare_graphics_is_full_screen() -> u32 {
    let r = original_fn::<unsafe extern "C" fn() -> u32>(IDX_GRAPHICS_IS_FULL_SCREEN)();
    let c = graphics_is_full_screen();
    SCOREBOARD.record(r == c, || format!("graphics_is_full_screen: original {} rust {}", r, c));
    r
}

pub(crate) unsafe extern "C" fn compare_clip_rect_to_surface(x0: i32, y0: i32, x1: i32, y1: i32, out: *mut [i32; 4]) -> u32 {
    let r = original_fn::<unsafe extern "C" fn(i32, i32, i32, i32, *mut [i32; 4]) -> u32>(IDX_CLIP_RECT_TO_SURFACE)(x0, y0, x1, y1, out);
    let original = if out.is_null() { [0; 4] } else { *out };
    let mut copy = original;
    let c = clip_rect_to_surface(x0, y0, x1, y1, if out.is_null() { core::ptr::null_mut() } else { &mut copy });
    SCOREBOARD.record(r == c && copy == original, || format!("clip_rect_to_surface({}, {}, {}, {}): original {} {:?} rust {} {:?}", x0, y0, x1, y1, r, original, c, copy));
    r
}

#[allow(clippy::too_many_arguments)]
pub(crate) unsafe extern "C" fn compare_rect_overlap_area(a0: i32, a1: i32, a2: i32, a3: i32, b0: i32, b1: i32, b2: i32, b3: i32) -> i32 {
    let r = original_fn::<unsafe extern "C" fn(i32, i32, i32, i32, i32, i32, i32, i32) -> i32>(IDX_RECT_OVERLAP_AREA)(a0, a1, a2, a3, b0, b1, b2, b3);
    let c = rect_overlap_area(a0, a1, a2, a3, b0, b1, b2, b3);
    SCOREBOARD.record(r == c, || format!("rect_overlap_area({:?}, {:?}): original {} rust {}", [a0, a1, a2, a3], [b0, b1, b2, b3], r, c));
    r
}

pub(crate) unsafe extern "C" fn compare_gui_free_image(image: usize) {
    original_fn::<unsafe extern "C" fn(usize)>(IDX_GUI_FREE_IMAGE)(image)
}

pub(crate) unsafe extern "C" fn compare_get_cursor_mode() -> u32 {
    let r = original_fn::<unsafe extern "C" fn() -> u32>(IDX_GET_CURSOR_MODE)();
    let c = get_cursor_mode();
    SCOREBOARD.record(r == c, || format!("get_cursor_mode: original {} rust {}", r, c));
    r
}

pub(crate) unsafe extern "C" fn compare_set_cursor_mode(mode: u32) {
    original_fn::<unsafe extern "C" fn(u32)>(IDX_SET_CURSOR_MODE)(mode)
}

pub(crate) unsafe extern "C" fn compare_reapply_cursor_mode() {
    original_fn::<unsafe extern "C" fn()>(IDX_REAPPLY_CURSOR_MODE)()
}

pub(crate) unsafe extern "C" fn compare_set_software_cursor_flag(on: u32) {
    original_fn::<unsafe extern "C" fn(u32)>(IDX_SET_SOFTWARE_CURSOR_FLAG)(on);
    SCOREBOARD.record(read_u32(SOFTWARE_CURSOR) == on, || format!("set_software_cursor_flag({}): the flag reads {}", on, read_u32(SOFTWARE_CURSOR)));
}

pub(crate) unsafe extern "C" fn compare_graphics_shutdown_display() {
    original_fn::<unsafe extern "C" fn()>(IDX_GRAPHICS_SHUTDOWN_DISPLAY)()
}

/// Copies the rectangle (x0, y0)-(x1, y1) of the back buffer to the screen and marks the screen as updated.
///
/// Nothing when the display is off, without both surfaces or when they are the same, or when the rectangle does not lie
/// fully on the screen (`clip_rect_to_surface`). With `GREYSCALE_UPDATES` the box is turned grey first
/// (gui_greyscale_rect 0x5e7f60, cdecl). With the software cursor (`SOFTWARE_CURSOR`) and the cursor's box over the
/// rectangle, the cursor is hidden (ShowCursor 0) around the copy and shown again after. Full screen: the primary's
/// BltFast (slot 0x1c, DDBLTFAST_WAIT) at the rectangle's corner from the back buffer's rectangle (right and bottom one
/// past). Windowed: the window's rectangle (GetWindowRect) moved by the frame and the caption, and the primary's Blt
/// (slot 0x14, DDBLT_WAIT) of the same size there. Then `SCREEN_UPDATED` = 1.
/// Original: `graphics_flip_rect` (0x5e2eb0, goldcup.cpp, cdecl).
pub(crate) unsafe extern "C" fn graphics_flip_rect(x0: i32, y0: i32, x1: i32, y1: i32) {
    let (primary, back) = (read_usize(PRIMARY_SURFACE), read_usize(BACK_BUFFER));
    if read_u32(DISPLAY_OFF) != 0 || primary == 0 || back == 0 || primary == back {
        return;
    }
    let mut rect = [0i32; 4];
    if clip_rect_to_surface(x0, y0, x1, y1, &mut rect) == 0 {
        return;
    }
    if read_u32(GREYSCALE_UPDATES) != 0 {
        let grey: unsafe extern "C" fn(i32, i32, i32, i32) = core::mem::transmute(FN_GUI_GREYSCALE_RECT); // gui_greyscale_rect
        grey(x0, y0, x1, y1);
    }
    if read_u32(SOFTWARE_CURSOR) != 0 && cursor_over(x0, y0, x1, y1) {
        user32_show_cursor(0);
    }
    rect[2] += 1;
    rect[3] += 1;
    if read_u32(FULL_SCREEN) != 0 {
        let blt_fast: unsafe extern "system" fn(usize, i32, i32, usize, *const [i32; 4], u32) -> i32 = core::mem::transmute(read_usize(read_usize(primary) + 0x1c));
        blt_fast(primary, rect[0], rect[1], read_usize(BACK_BUFFER), &rect, 0x10);
    } else {
        let mut window = [0i32; 4];
        let get_window_rect: unsafe extern "system" fn(usize, *mut [i32; 4]) -> i32 = core::mem::transmute(read_usize(0x9671a8)); // GetWindowRect
        get_window_rect(read_usize(MAIN_WINDOW), &mut window);
        let left = window[0] + read_i32(WINDOW_FRAME_X) + rect[0];
        let top = window[1] + read_i32(WINDOW_CAPTION_Y) + rect[1];
        let dest = [left, top, left - rect[0] + rect[2], top - rect[1] + rect[3]];
        let blt: unsafe extern "system" fn(usize, *const [i32; 4], usize, *const [i32; 4], u32, usize) -> i32 = core::mem::transmute(read_usize(read_usize(primary) + 0x14));
        blt(read_usize(PRIMARY_SURFACE), &dest, read_usize(BACK_BUFFER), &rect, 0x1000000, 0);
    }
    if read_u32(SOFTWARE_CURSOR) != 0 && cursor_over(x0, y0, x1, y1) {
        user32_show_cursor(1);
    }
    write_u32(SCREEN_UPDATED, 1);
}

/// Packs red, green and blue (their low bytes) into a 16-bit pixel of the format `format` (the screen's when null):
/// 565 when the green mask is 0x7e0, otherwise 555. 0 when the display is off.
/// Original: `graphics_rgb_to_pixel` (0x5e4800, goldcup.cpp, cdecl).
pub(crate) unsafe extern "C" fn graphics_rgb_to_pixel(red: u32, green: u32, blue: u32, format: usize) -> u16 {
    if read_u32(DISPLAY_OFF) != 0 {
        return 0;
    }
    pack_pixel(red as u8, green as u8, blue as u8, pixel_format_or_screen(format))
}

/// Splits a packed 16-bit colour into 8-bit red, green and blue through the masks of the format (`unpack_pixel`; the
/// screen's when null). Nothing when the display is off. Returns the last quotient (the blue byte), as the original
/// leaves it in eax (the display flag when the display is off).
/// Original: `gui_colour_to_rgb` (0x5e49f0, goldcup.cpp, cdecl).
pub(crate) unsafe extern "C" fn gui_colour_to_rgb(colour: u32, red: *mut u8, green: *mut u8, blue: *mut u8, format: usize) -> u32 {
    if read_u32(DISPLAY_OFF) != 0 {
        return read_u32(DISPLAY_OFF);
    }
    let [r, g, b] = unpack_pixel(colour, pixel_format_or_screen(format));
    *red = r;
    *green = g;
    *blue = b;
    let blue_mask = read_u32(pixel_format_or_screen(format) + dd_pixel_format::BLUE_MASK);
    ((blue_mask & colour & 0xffff) << 8) / blue_mask.wrapping_add(1)
}

/// Scales each channel of a packed colour (`unpack_pixel` through the format, the screen's when null) by `percent`
/// (its low byte; channel × percent / 100), caps each at 0xff and packs it again (`pack_pixel`). 0 when the display is
/// off.
/// Original: `gui_scale_colour` (0x5e4890, goldcup.cpp, cdecl).
pub(crate) unsafe extern "C" fn gui_scale_colour(colour: u32, percent: u32, format: usize) -> u16 {
    if read_u32(DISPLAY_OFF) != 0 {
        return 0;
    }
    let [r, g, b] = unpack_pixel(colour, pixel_format_or_screen(format));
    let scale = |c: u8| ((c as i32 * (percent & 0xff) as i32) / 100).min(0xff) as u8;
    pack_pixel(scale(r), scale(g), scale(b), pixel_format_or_screen(format))
}

/// Returns the line height of font `font`: with the built-in fonts active (`G_FONT_MODE` not −1) the fixed height of
/// fonts 0 to 7 (`BUILT_IN_FONT_HEIGHTS`), 0 for any other; otherwise 0 for −1, else +0 of the font's slot in the
/// loaded font table.
/// In the 1920 × 1080 exe (the built-in heights pushed, `push 0xf` at 0x5e5cea instead of `mov eax, 0xf`, 0xb8) both
/// heights go through its stub at 0x601e88: (height × 0xa0ffffff) >> 32, plus 1; the 0 answers stay 0.
/// Original: `font_get_height` (0x5e5cd0, goldcup.cpp, cdecl).
pub(crate) unsafe extern "C" fn font_get_height(font: i16) -> u32 {
    let scaled = (0x5e5cea as *const u8).read() != 0xb8;
    let scale = |h: u32| if scaled { ((h as u64 * 0xa0ff_ffff) >> 32) as u32 + 1 } else { h };
    if read_i32(G_FONT_MODE) != -1 {
        return BUILT_IN_FONT_HEIGHTS.get(font as i32 as u32 as usize).map_or(0, |&h| scale(h));
    }
    if font == -1 {
        return 0;
    }
    scale(read_u32(FONT_TABLE.wrapping_add((font as isize as usize).wrapping_mul(FONT_SLOT_SIZE))))
}

/// Returns the spacing between character `index` of the 16-bit string `text` and the character before it in bitmap
/// font `font`: three quarters of the font's +0x284 (signed, rounded toward zero) minus the character's +0 and the
/// previous character's +4 (the bar '|' counted as a space), never below 0. 0 for font −1, without a string or at its
/// end.
/// Original: `font_glyph_gap` (0x5e5d60, goldcup.cpp, cdecl).
pub(crate) unsafe extern "C" fn font_glyph_gap(font: i16, text: usize, index: i32) -> i32 {
    if font == -1 || text == 0 {
        return 0;
    }
    let base = FONT_TABLE.wrapping_add((font as isize as usize).wrapping_mul(FONT_SLOT_SIZE));
    let current = read_u16(text.wrapping_add((index as usize).wrapping_mul(2)));
    if current == 0 {
        return 0;
    }
    let previous = read_u16(text.wrapping_add((index as usize).wrapping_mul(2)).wrapping_sub(2));
    let space = |c: u16| if c == b'|' as u16 { b' ' as usize } else { c as usize };
    let glyph = |c: usize| base + FONT_GLYPHS + c * FONT_GLYPH_SIZE;
    let gap = read_i32(base + bitmap_font::SPACE_GLYPH_WIDTH).wrapping_mul(3) / 4 - read_i32(glyph(space(current))) - read_i32(glyph(space(previous)) + 4);
    gap.max(0)
}

/// The glyph callback of a T2K line draw: when the glyph counter reaches the caret's glyph index, the glyph's x (the low
/// word of the first argument, sign-extended) is stored as the caret's x; the counter goes up and 0 is returned (draw
/// the glyph).
/// Original: `text_caret_glyph_callback` (0x5e5aa0, goldcup.cpp, cdecl).
pub(crate) unsafe extern "C" fn text_caret_glyph_callback(x: i32) -> i32 {
    if read_u32(CARET_GLYPH_COUNTER) == read_u32(CARET_GLYPH_INDEX) {
        write_i32(CARET_X, x as i16 as i32);
    }
    write_u32(CARET_GLYPH_COUNTER, read_u32(CARET_GLYPH_COUNTER).wrapping_add(1));
    0
}

/// Converts the byte string `text` into 16-bit character codes at `out` (ending in 0): each byte becomes its code,
/// except a "#xxxx#" escape (a '#', four hexadecimal digits by isxdigit and a '#', starting before the last five
/// bytes), which becomes the code the digits give (sscanf "#%4x#"). Returns the number of codes, or `out` itself for an
/// empty string (as the original leaves eax).
/// Original: `text_decode_hash_escapes` (0x5e5060, goldcup.cpp, cdecl).
pub(crate) unsafe extern "C" fn text_decode_hash_escapes(out: usize, text: usize) -> u32 {
    let is_hex_digit: unsafe extern "C" fn(i32) -> i32 = core::mem::transmute(FN_947063); // isxdigit
    let scan: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_946FD8); // sscanf
    let len = c_string_len(text) as i32;
    if len <= 0 {
        write_u16(out, 0);
        return out as u32;
    }
    let (mut i, mut count) = (0i32, 0u32);
    while i < len {
        let p = text + i as usize;
        let mut code = read_u8(p) as u32;
        if code == b'#' as u32 && i < len - 5 && read_u8(p + 5) == b'#' && (1..5).all(|k| is_hex_digit(read_u8(p + k) as i8 as i32) != 0)
            && scan(p, 0x9cda78, &mut code as *mut u32) == 1 { // "#%4x#"
            covered!("cx07_12 hash escape");
            i += 5;
        }
        write_u16(out + count as usize * 2, code as u16);
        count += 1;
        i += 1;
    }
    write_u16(out + count as usize * 2, 0);
    count
}

/// Draws a one-colour glyph on the back buffer at (x, y): the glyph is its width byte, its height byte and a mask of
/// width × height bytes; each non-zero mask byte puts `colour` in its pixel. Nothing when the display is off, without
/// a back buffer or a glyph, when the glyph does not lie fully on the screen (`clip_rect_to_surface`) or when the lock
/// fails (Lock with 0x21, DDLOCK_WAIT | DDLOCK_WRITEONLY [inference]).
/// Original: `gui_draw_glyph` (0x5e3ce0, goldcup.cpp, cdecl).
pub(crate) unsafe extern "C" fn gui_draw_glyph(x: i32, y: i32, colour: u32, glyph: usize) {
    if read_u32(DISPLAY_OFF) != 0 || read_usize(BACK_BUFFER) == 0 || glyph == 0 {
        return;
    }
    let colour = if on(Opt::ModernLook) { look_glyph(x, y, colour) } else { colour };
    let (w, h) = (read_u8(glyph) as i32, read_u8(glyph + 1) as i32);
    let mut rect = [0i32; 4];
    if clip_rect_to_surface(x, y, x + w - 1, y + h - 1, &mut rect) == 0 {
        return;
    }
    let mut desc = [0u8; SURFACE_DESC_SIZE];
    if !lock_back_buffer(&rect, &mut desc, 0x21) {
        return;
    }
    let pitch = read_i32(desc.as_ptr() as usize + SURFACE_DESC_PITCH) / 2;
    let mut pixel = read_usize(desc.as_ptr() as usize + SURFACE_DESC_SURFACE);
    let mut mask = glyph + 2;
    for _ in 0..h {
        for col in 0..w.max(0) as usize {
            if read_u8(mask + col) != 0 {
                write_u16(pixel + col * 2, colour as u16);
            }
        }
        mask += w as usize;
        pixel = pixel.wrapping_add(((pitch as isize) * 2) as usize);
    }
    unlock_back_buffer();
}

/// Copies the box (x0, y0)-(x1, y1) of the back buffer into an image and returns it.
///
/// Nothing (0) when the display is off, without a back buffer or when the box does not lie fully on the screen. The
/// image `image` is reused when its width (+0) and height (+4) are the box's; otherwise a new one (calloc 0x30: +0 the
/// width, +4 the height, +8 the bytes, +0xc the pixels, calloc'd; out of memory: 0, the header freed when only the
/// pixels failed). The back buffer is locked for reading (Lock with 0x11; failing: a new image is freed and 0); each
/// row copied (width × 2 bytes, the surface pitch between rows); the screen's pixel format (0x20 bytes) into +0x10; the
/// back buffer unlocked.
/// Original: `gui_save_screen_image` (0x5e3dd0, goldcup.cpp, cdecl).
pub(crate) unsafe extern "C" fn gui_save_screen_image(x0: i32, y0: i32, x1: i32, y1: i32, image: usize) -> usize {
    if read_u32(DISPLAY_OFF) != 0 || read_usize(BACK_BUFFER) == 0 {
        return 0;
    }
    let mut rect = [0i32; 4];
    if clip_rect_to_surface(x0, y0, x1, y1, &mut rect) == 0 {
        return 0;
    }
    let (w, h) = (rect[2] - rect[0] + 1, rect[3] - rect[1] + 1);
    let target = if image != 0 && read_i32(image) == w && read_i32(image + 4) == h {
        image
    } else {
        let calloc: unsafe extern "C" fn(u32, u32) -> usize = core::mem::transmute(FN_CRT_CALLOC); // calloc
        let new = calloc(1, 0x30);
        if new == 0 {
            return 0;
        }
        write_i32(new, w);
        write_i32(new + 4, h);
        write_i32(new + 8, w.wrapping_mul(h).wrapping_mul(2));
        let pixels = calloc(1, read_u32(new + 8));
        write_usize(new + gui_image::PIXELS, pixels);
        if pixels == 0 {
            exe::crt_free(new);
            return 0;
        }
        new
    };
    let mut desc = [0u8; SURFACE_DESC_SIZE];
    if !lock_back_buffer(&rect, &mut desc, 0x11) {
        if target != image {
            gui_free_image(target);
        }
        return 0;
    }
    covered!("cx07_12 screen image saved");
    let pitch = read_i32(desc.as_ptr() as usize + SURFACE_DESC_PITCH) / 2;
    let mut src = read_usize(desc.as_ptr() as usize + SURFACE_DESC_SURFACE);
    let mut dst = read_usize(target + gui_image::PIXELS);
    let fine = cm0102_base::fina::image(target, (w * h) as usize);
    for k in 0..=(rect[3] - rect[1]) as usize {
        let row = (read_i32(target) * 2) as usize;
        cm0102_base::fina::save_row(fine, k, src, w as usize);
        core::ptr::copy(src as *const u8, dst as *mut u8, row);
        src = src.wrapping_add(((pitch as isize) * 2) as usize);
        dst += row;
    }
    core::ptr::copy_nonoverlapping(SCREEN_PIXEL_FORMAT as *const u8, (target + gui_image::PIXEL_FORMAT) as *mut u8, 0x20);
    unlock_back_buffer();
    hd::save(target, rect);
    target
}

/// Copies a saved image (`gui_save_screen_image`) back onto the back buffer with its top-left corner at (x, y). Nothing
/// when the display is off, without a back buffer or an image, when the image does not lie fully on the screen or when
/// the lock (0x21) fails.
/// Original: `gui_restore_screen_image` (0x5e3fd0, goldcup.cpp, cdecl).
pub(crate) unsafe extern "C" fn gui_restore_screen_image(x: i32, y: i32, image: usize) {
    if read_u32(DISPLAY_OFF) != 0 || read_usize(BACK_BUFFER) == 0 || image == 0 {
        return;
    }
    let mut rect = [0i32; 4];
    if clip_rect_to_surface(x, y, x + read_i32(image) - 1, y + read_i32(image + 4) - 1, &mut rect) == 0 {
        return;
    }
    let mut desc = [0u8; SURFACE_DESC_SIZE];
    if !lock_back_buffer(&rect, &mut desc, 0x21) {
        return;
    }
    let pitch = read_i32(desc.as_ptr() as usize + SURFACE_DESC_PITCH) / 2;
    let mut dst = read_usize(desc.as_ptr() as usize + SURFACE_DESC_SURFACE);
    let mut src = read_usize(image + gui_image::PIXELS);
    let count = (read_i32(image) * read_i32(image + 4)) as usize;
    for k in 0..=(rect[3] - rect[1]) as usize {
        let row = (read_i32(image) * 2) as usize;
        core::ptr::copy(src as *const u8, dst as *mut u8, row);
        cm0102_base::fina::restore_row(image, count, k, dst, row / 2);
        dst = dst.wrapping_add(((pitch as isize) * 2) as usize);
        src += row;
    }
    unlock_back_buffer();
    hd::restore(image, rect);
}

/// Comparers: what draws or allocates runs only the original; the pure conversions and metrics side by side.
pub(crate) unsafe extern "C" fn compare_graphics_flip_rect(x0: i32, y0: i32, x1: i32, y1: i32) {
    original_fn::<unsafe extern "C" fn(i32, i32, i32, i32)>(IDX_GRAPHICS_FLIP_RECT)(x0, y0, x1, y1)
}

pub(crate) unsafe extern "C" fn compare_graphics_rgb_to_pixel(red: u32, green: u32, blue: u32, format: usize) -> u16 {
    let r = original_fn::<unsafe extern "C" fn(u32, u32, u32, usize) -> u16>(IDX_GRAPHICS_RGB_TO_PIXEL)(red, green, blue, format);
    let c = graphics_rgb_to_pixel(red, green, blue, format);
    SCOREBOARD.record(r == c, || format!("graphics_rgb_to_pixel({}, {}, {}): original {:#x} rust {:#x}", red, green, blue, r, c));
    r
}

pub(crate) unsafe extern "C" fn compare_gui_colour_to_rgb(colour: u32, red: *mut u8, green: *mut u8, blue: *mut u8, format: usize) -> u32 {
    let r = original_fn::<unsafe extern "C" fn(u32, *mut u8, *mut u8, *mut u8, usize) -> u32>(IDX_GUI_COLOUR_TO_RGB)(colour, red, green, blue, format);
    if read_u32(DISPLAY_OFF) != 0 {
        return r;
    }
    let original = [*red, *green, *blue];
    let mut copy = [0u8; 3];
    let (cr, cg, cb) = (&mut copy[0] as *mut u8, &mut copy[1] as *mut u8, &mut copy[2] as *mut u8);
    let c = gui_colour_to_rgb(colour, cr, cg, cb, format);
    SCOREBOARD.record(r == c && copy == original, || format!("gui_colour_to_rgb({:#x}): original {} {:?} rust {} {:?}", colour, r, original, c, copy));
    r
}

pub(crate) unsafe extern "C" fn compare_gui_scale_colour(colour: u32, percent: u32, format: usize) -> u16 {
    let r = original_fn::<unsafe extern "C" fn(u32, u32, usize) -> u16>(IDX_GUI_SCALE_COLOUR)(colour, percent, format);
    let c = gui_scale_colour(colour, percent, format);
    SCOREBOARD.record(r == c, || format!("gui_scale_colour({:#x}, {}): original {:#x} rust {:#x}", colour, percent, r, c));
    r
}

pub(crate) unsafe extern "C" fn compare_font_get_height(font: i16) -> u32 {
    let r = original_fn::<unsafe extern "C" fn(i16) -> u32>(IDX_FONT_GET_HEIGHT)(font);
    let c = font_get_height(font);
    SCOREBOARD.record(r == c, || format!("font_get_height({}): original {} rust {}", font, r, c));
    r
}

pub(crate) unsafe extern "C" fn compare_font_glyph_gap(font: i16, text: usize, index: i32) -> i32 {
    let r = original_fn::<unsafe extern "C" fn(i16, usize, i32) -> i32>(IDX_FONT_GLYPH_GAP)(font, text, index);
    let c = font_glyph_gap(font, text, index);
    SCOREBOARD.record(r == c, || format!("font_glyph_gap({}, index {}): original {} rust {}", font, index, r, c));
    r
}

pub(crate) unsafe extern "C" fn compare_text_caret_glyph_callback(x: i32) -> i32 {
    let before = (read_u32(CARET_GLYPH_COUNTER), read_i32(CARET_X));
    let r = original_fn::<unsafe extern "C" fn(i32) -> i32>(IDX_TEXT_CARET_GLYPH_CALLBACK)(x);
    let after = (read_u32(CARET_GLYPH_COUNTER), read_i32(CARET_X));
    write_u32(CARET_GLYPH_COUNTER, before.0);
    write_i32(CARET_X, before.1);
    let c = text_caret_glyph_callback(x);
    let copy = (read_u32(CARET_GLYPH_COUNTER), read_i32(CARET_X));
    SCOREBOARD.record(r == c && after == copy, || format!("text_caret_glyph_callback({}): original {:?} rust {:?}", x, after, copy));
    r
}

pub(crate) unsafe extern "C" fn compare_text_decode_hash_escapes(out: usize, text: usize) -> u32 {
    let r = original_fn::<unsafe extern "C" fn(usize, usize) -> u32>(IDX_TEXT_DECODE_HASH_ESCAPES)(out, text);
    if r as usize == out {
        return r;
    }
    let original: Vec<u16> = (0..=r as usize).map(|k| read_u16(out + k * 2)).collect();
    let mut copy = vec![0u16; c_string_len(text) + 1];
    let c = text_decode_hash_escapes(copy.as_mut_ptr() as usize, text);
    copy.truncate(c as usize + 1);
    SCOREBOARD.record(r == c && copy == original, || format!("text_decode_hash_escapes({:?}): original {} codes, rust {}", String::from_utf8_lossy(&c_string_bytes(text)), r, c));
    r
}

pub(crate) unsafe extern "C" fn compare_gui_draw_glyph(x: i32, y: i32, colour: u32, glyph: usize) {
    original_fn::<unsafe extern "C" fn(i32, i32, u32, usize)>(IDX_GUI_DRAW_GLYPH)(x, y, colour, glyph)
}

pub(crate) unsafe extern "C" fn compare_gui_save_screen_image(x0: i32, y0: i32, x1: i32, y1: i32, image: usize) -> usize {
    original_fn::<unsafe extern "C" fn(i32, i32, i32, i32, usize) -> usize>(IDX_GUI_SAVE_SCREEN_IMAGE)(x0, y0, x1, y1, image)
}

pub(crate) unsafe extern "C" fn compare_gui_restore_screen_image(x: i32, y: i32, image: usize) {
    original_fn::<unsafe extern "C" fn(i32, i32, usize)>(IDX_GUI_RESTORE_SCREEN_IMAGE)(x, y, image)
}

/// Sets the global interface colour words for the screen's pixel format once the screen exists: the fixed ones by the
/// format (565 when the screen's green mask is 0x7e0, otherwise 555), the others packed from red, green and blue
/// (`graphics_rgb_to_pixel` with the screen's format). Nothing when the display is off.
/// The red of the first packed colour (0x5e4588) and the red and green of 0xaebdd6 (0x5e4714, 0x5e4712) are read from
/// the running exe's `push` immediates: 0 in the 800 × 600 exe, 0x10 and 0x60, 0x60 in the 1920 × 1080 one.
/// Original: `gui_init_palette_colours` (0x5e4560, goldcup.cpp, cdecl).
pub(crate) unsafe extern "C" fn gui_init_palette_colours() {
    if read_u32(DISPLAY_OFF) != 0 {
        return;
    }
    let is_565 = read_u32(SCREEN_PIXEL_FORMAT + dd_pixel_format::GREEN_MASK) == 0x7e0;
    for &(colour, v565, v555) in INTERFACE_COLOURS_FIXED.iter() {
        write_u16(colour, if is_565 { v565 } else { v555 });
    }
    for &(colour, r, g, b) in INTERFACE_COLOURS_RGB.iter() {
        let (r, g) = match colour {
            0xae31aa => ((0x5e4588 as *const u8).read(), g),
            0xaebdd6 => ((0x5e4714 as *const u8).read(), (0x5e4712 as *const u8).read()),
            _ => (r, g),
        };
        write_u16(colour, graphics_rgb_to_pixel(r as u32, g as u32, b as u32, 0));
    }
    if on(Opt::ModernLook) {
        look_colours();
    }
}

/// Draws the rectangle (x0, y0)-(x1, y1) on the back buffer: with bit 0 of `style` its outline as four dashed lines
/// (graphics_draw_line 0x5e3730, cdecl: top, right, bottom and left, style 1), else with bit 1 as four lines of style 2;
/// otherwise the box filled with `colour` (when there is a back buffer and the box lies fully on the screen,
/// `clip_rect_to_surface`): the back buffer's Blt (slot 0x14) with DDBLT_COLORFILL | DDBLT_WAIT, the box one past on the
/// right and bottom, and a DDBLTFX with only its size (0x64) and fill colour (+0x50, the colour's low word) set (the
/// original leaves the rest of it as stack leftovers; the copy clears it). Nothing when the display is off.
/// Original: `graphics_draw_rect` (0x5e3b50, goldcup.cpp, cdecl).
pub(crate) unsafe extern "C" fn graphics_draw_rect(x0: i32, y0: i32, x1: i32, y1: i32, style: u32, colour: u32) {
    if read_u32(DISPLAY_OFF) != 0 {
        return;
    }
    for (bit, line_style) in [(1u8, 1u32), (2, 2)] {
        if style as u8 & bit != 0 {
            exe::graphics_draw_line(x0, y0, x1, y0, line_style, colour);
            hd::at_far_end(true, || {
                exe::graphics_draw_line(x1, y0, x1, y1, line_style, colour);
                exe::graphics_draw_line(x1, y1, x0, y1, line_style, colour);
            });
            exe::graphics_draw_line(x0, y1, x0, y0, line_style, colour);
            return;
        }
    }
    let back = read_usize(BACK_BUFFER);
    if back == 0 {
        return;
    }
    let mut rect = [0i32; 4];
    if clip_rect_to_surface(x0, y0, x1, y1, &mut rect) == 0 {
        return;
    }
    covered!("cx07_13 filled rectangle");
    let mut fx = [0u8; 0x64];
    write_u32(fx.as_mut_ptr() as usize, 0x64);
    write_u32(fx.as_mut_ptr() as usize + dd_blt_fx::FILL_COLOR, colour & 0xffff); // the fill colour
    rect[2] += 1;
    rect[3] += 1;
    let blt: unsafe extern "system" fn(usize, *const [i32; 4], usize, usize, u32, *const u8) -> i32 = core::mem::transmute(read_usize(read_usize(back) + 0x14));
    blt(back, &rect, 0, 0, 0x1000400, fx.as_ptr());
}

/// Turns every pixel of the box (x0, y0)-(x1, y1) of the back buffer grey: each pixel's red, green and blue
/// (`unpack_pixel` with the screen's format) averaged ((r + g + b) / 3) and packed again into all three channels
/// (`pack_pixel`); a pixel met while the display is off becomes 0. Nothing when the display is off, without a back
/// buffer, when the box does not lie fully on the screen or when the lock (0x21) fails.
/// Original: `gui_greyscale_rect` (0x5e7f60, goldcup.cpp, cdecl).
pub(crate) unsafe extern "C" fn gui_greyscale_rect(x0: i32, y0: i32, x1: i32, y1: i32) {
    if read_u32(DISPLAY_OFF) != 0 || read_usize(BACK_BUFFER) == 0 {
        return;
    }
    let mut rect = [0i32; 4];
    if clip_rect_to_surface(x0, y0, x1, y1, &mut rect) == 0 {
        return;
    }
    let mut desc = [0u8; SURFACE_DESC_SIZE];
    if !lock_back_buffer(&rect, &mut desc, 0x21) {
        return;
    }
    let pitch = read_i32(desc.as_ptr() as usize + SURFACE_DESC_PITCH) / 2;
    let mut row = read_usize(desc.as_ptr() as usize + SURFACE_DESC_SURFACE);
    hd::both(rect, || for _ in rect[1]..=rect[3] {
        let mut pixel = row;
        for _ in rect[0]..=rect[2] {
            let grey = if read_u32(DISPLAY_OFF) != 0 {
                0
            } else {
                let [r, g, b] = unpack_pixel(read_u16(pixel) as u32, SCREEN_PIXEL_FORMAT);
                let average = ((r as i32 + g as i32 + b as i32) / 3) as u8; // cx07_13: the grey of a pixel
                pack_pixel(average, average, average, SCREEN_PIXEL_FORMAT)
            };
            write_u16(pixel, grey);
            pixel += 2;
        }
        row = row.wrapping_add(((pitch as isize) * 2) as usize);
    }, || hd::change(rect, |c| {
        let [_, r, g, b] = c.to_be_bytes();
        (r as u32 + g as u32 + b as u32) / 3 * 0x10101
    }));
    unlock_back_buffer();
}

/// Loads the game's fonts: the font mode `font_mode` set (font_set_mode 0x5b1f30, cdecl), then the four T2K font sizes
/// (FONT::load_font_file 0x5b0b60, thiscall, ret 4: the objects at 0xaebdf4, 0xaebdf8, 0xaebdfc and 0xaebe00 with the
/// sizes 3, 0, 1 and 2), then the seven bitmap font files of SI_DATA (`exe::utils_build_file_path`("SI_DATA", name) and
/// gui_load_bitmap_font 0x5e4ba0, cdecl(slot, path), slots 1 to 7). Returns 0 at the first failure (and 0 when the display
/// is off), 1 when all loaded.
/// Original: `gui_load_fonts` (0x5e4a60, goldcup.cpp, cdecl).
pub(crate) unsafe extern "C" fn gui_load_fonts(font_mode: i32) -> u32 {
    if read_u32(DISPLAY_OFF) != 0 {
        return 0;
    }
    let set_mode: unsafe extern "C" fn(i32) = core::mem::transmute(FN_FONT_SET_MODE); // font_set_mode
    set_mode(font_mode);
    let load_t2k: unsafe extern "thiscall" fn(usize, u32) -> u32 = core::mem::transmute(FN_FONT_LOAD_FONT_FILE); // FONT::load_font_file
    for (font, size) in [(0xaebdf4usize, 3u32), (0xaebdf8, 0), (0xaebdfc, 1), (0xaebe00, 2)] {
        let r = load_t2k(font, size);
        if r == 0 {
            return r;
        }
    }
    let load_bitmap: unsafe extern "C" fn(u32, usize) -> u32 = core::mem::transmute(FN_GUI_LOAD_BITMAP_FONT); // gui_load_bitmap_font
    let files = [0x9cda30usize, 0x9cda1c, 0x9cda0c, 0x9cd9fc, 0x9cd9ec, 0x9cd9d4, 0x9cd9bc]; // arial_narrow_10, arial_narrow_11, arial_14, arial_16, arial_18, trade_cond_24_bold, trade_cond_28_bold
    for (k, &file) in files.iter().enumerate() {
        let r = load_bitmap(k as u32 + 1, exe::utils_build_file_path(0x9c3718, file)); // "SI_DATA"
        if r == 0 {
            return r;
        }
    }
    covered!("cx07_13 fonts loaded");
    1
}

/// Comparers: they write the screen's colours (the palette, compared side by side over the 25 words), draw or load
/// (only the original).
pub(crate) unsafe extern "C" fn compare_gui_init_palette_colours() {
    let words = || -> Vec<u16> {
        INTERFACE_COLOURS_FIXED.iter().map(|c| c.0).chain(INTERFACE_COLOURS_RGB.iter().map(|c| c.0)).map(|a| read_u16(a)).collect()
    };
    original_fn::<unsafe extern "C" fn()>(IDX_GUI_INIT_PALETTE_COLOURS)();
    let original = words();
    gui_init_palette_colours();
    let copy = words();
    SCOREBOARD.record(original == copy, || format!("gui_init_palette_colours: original {:x?} rust {:x?}", original, copy));
}

pub(crate) unsafe extern "C" fn compare_graphics_draw_rect(x0: i32, y0: i32, x1: i32, y1: i32, style: u32, colour: u32) {
    original_fn::<unsafe extern "C" fn(i32, i32, i32, i32, u32, u32)>(IDX_GRAPHICS_DRAW_RECT)(x0, y0, x1, y1, style, colour)
}

pub(crate) unsafe extern "C" fn compare_gui_greyscale_rect(x0: i32, y0: i32, x1: i32, y1: i32) {
    original_fn::<unsafe extern "C" fn(i32, i32, i32, i32)>(IDX_GUI_GREYSCALE_RECT)(x0, y0, x1, y1)
}

pub(crate) unsafe extern "C" fn compare_gui_load_fonts(font_mode: i32) -> u32 {
    original_fn::<unsafe extern "C" fn(i32) -> u32>(IDX_GUI_LOAD_FONTS)(font_mode)
}

/// Draws a solid line (bit 1 of `style`) or a dashed one (4 pixels on, 2 off) of `colour` from (x0, y0) to (x1, y1) on
/// the back buffer.
///
/// Nothing when the display is off, without a back buffer, when the line's box does not lie fully on the screen
/// (`clip_rect_to_surface`) or when the lock (0x21) fails. A horizontal line (the box one row high, checked first) or a
/// vertical one locks only its box and walks it from its first pixel, the dash counted from the start. Any other is a
/// Bresenham walk over the locked screen (0, 0, width − 1, height − 1) along its longer axis, from its lower end: the
/// first point always drawn, the dash counted from it.
/// Original: `graphics_draw_line` (0x5e3730, goldcup.cpp, cdecl).
pub(crate) unsafe extern "C" fn graphics_draw_line(x0: i32, y0: i32, x1: i32, y1: i32, style: u32, colour: u32) {
    if read_u32(DISPLAY_OFF) != 0 || read_usize(BACK_BUFFER) == 0 {
        return;
    }
    let mut bounds = [0i32; 4];
    if clip_rect_to_surface(x0, y0, x1, y1, &mut bounds) == 0 {
        return;
    }
    let solid = style & 2 != 0;
    let colour = colour as u16;
    if bounds[1] == bounds[3] || bounds[0] == bounds[2] {
        let Some((surface, pitch)) = lock_back_buffer_pixels(&bounds, 0x21) else { return };
        let (first, last, step) = if bounds[1] == bounds[3] { (bounds[0], bounds[2], 2isize) } else { (bounds[1], bounds[3], pitch as isize * 2) };
        hd::both(bounds, || {
            let mut pixel = surface;
            for k in first..=last {
                if solid || (k - first) % 6 < 4 {
                    write_u16(pixel, colour);
                }
                pixel = pixel.wrapping_add(step as usize);
            }
        }, || {
            let (ink, along) = (cm0102_base::fina::from_16(colour), (bounds[1] != bounds[3]) as usize);
            if solid {
                return hd::fill(bounds, ink);
            }
            for k in (first..=last).step_by(6) {
                let mut dash = bounds;
                (dash[along], dash[along + 2]) = (k, (k + 3).min(last));
                hd::fill(dash, ink);
            }
        });
        unlock_back_buffer();
        return;
    }
    covered!("sbC_1 sloped line");
    let screen = [0, 0, read_i32(SCREEN_WIDTH) - 1, read_i32(SCREEN_HEIGHT) - 1];
    let Some((surface, pitch)) = lock_back_buffer_pixels(&screen, 0x21) else { return };
    let inside = |x: i32, y: i32| x >= bounds[0] && x <= bounds[2] && y >= bounds[1] && y <= bounds[3];
    if on(Opt::ModernLook) {
        // the look: each step shares its colour over the two pixels beside the line
        let ink = unpack_pixel(colour as u32, SCREEN_PIXEL_FORMAT);
        let steep = (x1 - x0).abs() < (y1 - y0).abs();
        let (from, to) = if steep { ((y0, x0), (y1, x1)) } else { ((x0, y0), (x1, y1)) };
        let ((a0, b0), (a1, b1)) = if from.0 <= to.0 { (from, to) } else { (to, from) };
        hd::both(bounds, || for a in a0..=a1 {
            if !solid && (a - a0) % 6 >= 4 {
                continue;
            }
            let b = b0 as f32 + (b1 - b0) as f32 * (a - a0) as f32 / (a1 - a0) as f32;
            let (low, share) = (b.floor() as i32, b - b.floor());
            for (b, share) in [(low, 1.0 - share), (low + 1, share)] {
                let (x, y) = if steep { (b, a) } else { (a, b) };
                if inside(x, y) {
                    blend_ink(pixel_at(surface, pitch, x, y), ink, share);
                }
            }
        }, || {
            let (long, over) = ((a1 - a0) as f32, (b1 - b0) as f32);
            let length = (long * long + over * over).sqrt();
            hd::paint(bounds, false, |x, y| {
                let (a, b) = if steep { (y - a0 as f32, x - b0 as f32) } else { (x - a0 as f32, y - b0 as f32) };
                let share = hd::rim(1.0 - (b * long - a * over).abs() / length);
                (ink.map(i32::from), if solid || (a + 0.5).rem_euclid(6.0) < 4.0 { share } else { 0.0 })
            });
        });
        unlock_back_buffer();
        return;
    }
    let mut drawn = 0i32;
    let mut plot = |x: i32, y: i32, first: bool| {
        if inside(x, y) {
            if first || solid || drawn % 6 < 4 {
                write_u16(pixel_at(surface, pitch, x, y), colour);
            }
            drawn = if first { 1 } else { drawn + 1 };
        }
    };
    // the walk along `major` (from the lower end), `minor` stepping by ±1 when the error is not negative
    let steep = x1.wrapping_sub(x0).wrapping_abs() < y1.wrapping_sub(y0).wrapping_abs();
    let (mut a0, mut b0, mut a1, mut b1) = if steep { (y0, x0, y1, x1) } else { (x0, y0, x1, y1) };
    if a0 > a1 {
        core::mem::swap(&mut a0, &mut a1);
        core::mem::swap(&mut b0, &mut b1);
    }
    let step = if b1 > b0 { 1 } else { -1 };
    let minor = b1.wrapping_sub(b0).wrapping_abs();
    let major = a1.wrapping_sub(a0);
    let (straight, diagonal) = (minor.wrapping_mul(2), minor.wrapping_sub(major).wrapping_mul(2));
    let mut error = minor.wrapping_mul(2).wrapping_sub(major);
    let mut b = b0;
    let point = |a: i32, b: i32| if steep { (b, a) } else { (a, b) };
    let (x, y) = point(a0, b);
    plot(x, y, true);
    for a in a0 + 1..=a1 {
        if error >= 0 {
            b += step;
            error = error.wrapping_add(diagonal);
        } else {
            error = error.wrapping_add(straight);
        }
        let (x, y) = point(a, b);
        plot(x, y, false);
    }
    unlock_back_buffer();
}

/// `share` of a colour over a pixel of the screen.
unsafe fn blend_ink(pixel: usize, ink: [u8; 3], share: f32) {
    if share > 0.0 {
        let under = cm0102_base::fina::read(pixel);
        cm0102_base::fina::write(pixel, core::array::from_fn(|k| (ink[k] as f32 * share + under[k] as f32 * (1.0 - share) + 0.5) as u8));
    }
}

/// The look's circle, where the original's stands, with a smooth edge.
unsafe fn smooth_circle([left, top, right, bottom]: [i32; 4], style: u32, colour: u32) {
    let ink = unpack_pixel(colour, SCREEN_PIXEL_FORMAT).map(i32::from);
    let (cx, cy, radius) = (((right - left + 1) / 2 + left) as f32, ((bottom - top + 1) / 2 + top) as f32, ((bottom - top + 1) / 2) as f32);
    paint_shape([left - 1, top - 1, right + 1, bottom + 1], false, |x, y| {
        let (dx, dy) = (x - cx, y - cy);
        let away = (dx * dx + dy * dy).sqrt() - radius;
        let share = hd::rim(if style & 4 != 0 { 0.5 - away } else { 1.0 - away.abs() });
        (ink, if share > 0.0 && (style & 6 != 0 || (dy.atan2(dx) * radius).rem_euclid(6.0) < 4.0) { share } else { 0.0 })
    });
}

/// Darkens the box (x0, y0)-(x1, y1) of the back buffer to 60 %: each pixel replaced by its entry in `DARKEN_TABLE`,
/// which is built on the first use (when its last word is still 0) with `gui_scale_colour`(colour, 60) for every
/// colour. Nothing when the display is off, without a back buffer, when the box does not lie fully on the screen or when
/// the lock (0x21) fails.
/// Original: `gui_darken_rect` (0x5e42e0, goldcup.cpp, cdecl).
pub(crate) unsafe extern "C" fn gui_darken_rect(x0: i32, y0: i32, x1: i32, y1: i32) {
    if read_u32(DISPLAY_OFF) != 0 || read_usize(BACK_BUFFER) == 0 {
        return;
    }
    let mut rect = [0i32; 4];
    if clip_rect_to_surface(x0, y0, x1, y1, &mut rect) == 0 {
        return;
    }
    if read_u16(DARKEN_TABLE + 0xffff * 2) == 0 {
        covered!("sbC_1 darken table built");
        for colour in 0..=0xffffu32 {
            write_u16(DARKEN_TABLE + colour as usize * 2, gui_scale_colour(colour, 60, 0)); // sbC_1: 60 % of each colour
        }
    }
    let Some((surface, pitch)) = lock_back_buffer_pixels(&rect, 0x21) else { return };
    hd::both(rect, || for y in rect[1]..=rect[3] {
        for x in rect[0]..=rect[2] {
            let pixel = pixel_at(surface, pitch, x - rect[0], y - rect[1]);
            cm0102_base::fina::write(pixel, cm0102_base::fina::read(pixel).map(|c| (c as u32 * 60 / 100) as u8));
        }
    }, || hd::change(rect, |c| u32::from_be_bytes(c.to_be_bytes().map(|c| (c as u32 * 60 / 100) as u8))));
    unlock_back_buffer();
}

/// Reads an RGN picture file into an image and returns it.
///
/// 0 when the display is off, without a path, when the file does not open (fopen "rb") or when the header (0x30 bytes,
/// the image header) cannot be read. The image `reuse` is kept when its width and height are the file's (its own header
/// left as it is); otherwise a new one (calloc 0x30 with the file's header, its pixels calloc'd by the header's byte
/// count; out of memory: 0, the header freed when only the pixels failed). The pixels are read whole (failing: 0, a new
/// image freed). When the file's green mask differs from the screen's, every pixel is converted, 555 to 565 when the
/// screen is 565 (green mask 0x7e0), else 565 to 555. The file is closed before returning.
/// Original: `gui_load_rgn_picture` (0x5e40d0, goldcup.cpp, cdecl).
///
/// In the simulation its blocks go to the side region (`allocator::aside`, 04/12/2026): the screens load pictures
/// (1920x1080x2 bytes, plus the file's buffer) at moments that depend on speed, and the day's matches screen sometimes
/// loaded one more; in the game heap that moved every later block, the match engines among them, and identical careers
/// (same draws, fingerprint and bank) gave a different match hash in about one run in three (the engine's hash covers
/// its pointers and the block's residue): mutations of the 365th and 367th batches were accused for that alone.
pub(crate) unsafe extern "C" fn gui_load_rgn_picture(path: usize, reuse: usize) -> usize {
    crate::allocator::aside(|| load_rgn_picture(path, reuse)).unwrap_or_else(|| load_rgn_picture(path, reuse))
}

pub(crate) unsafe fn load_rgn_picture(path: usize, reuse: usize) -> usize {
    if read_u32(DISPLAY_OFF) != 0 || path == 0 {
        return 0;
    }
    let file = exe::crt_fopen(path, FOPEN_READ_BINARY);
    if file == 0 {
        return 0;
    }
    let mut header = [0u8; IMAGE_HEADER_SIZE];
    let h = header.as_mut_ptr() as usize;
    if exe::crt_fread(h, IMAGE_HEADER_SIZE as u32, 1, file) != 1 {
        exe::crt_fclose(file);
        return 0;
    }
    let image = if reuse != 0 && read_i32(reuse) == read_i32(h) && read_i32(reuse + 4) == read_i32(h + 4) {
        reuse
    } else {
        let new = exe::crt_calloc(1, IMAGE_HEADER_SIZE as u32);
        if new == 0 {
            exe::crt_fclose(file);
            return 0;
        }
        core::ptr::copy_nonoverlapping(h as *const u8, new as *mut u8, IMAGE_HEADER_SIZE);
        let pixels = exe::crt_calloc(1, read_u32(new + 8));
        write_usize(new + gui_image::PIXELS, pixels);
        if pixels == 0 {
            exe::crt_free(new);
            exe::crt_fclose(file);
            return 0;
        }
        new
    };
    if exe::crt_fread(read_usize(image + gui_image::PIXELS), read_u32(image + 8), 1, file) != 1 {
        if image != reuse {
            gui_free_image(image);
        }
        exe::crt_fclose(file);
        return 0;
    }
    let screen_green = read_u32(SCREEN_PIXEL_FORMAT + dd_pixel_format::GREEN_MASK);
    if read_u32(h + IMAGE_GREEN_MASK) != screen_green {
        covered!("sbC_1 picture converted");
        let pixels = read_usize(image + gui_image::PIXELS);
        for k in 0..read_i32(image + 4).wrapping_mul(read_i32(image)).max(0) as usize {
            let p = read_u16(pixels + k * 2);
            let converted = if screen_green == 0x7e0 { ((p & 0xffe0) << 1) | (p & 0x1f) } else { ((p >> 1) & 0x7fe0) | (p & 0x1f) };
            write_u16(pixels + k * 2, converted);
        }
    }
    exe::crt_fclose(file);
    image
}

/// Loads the bitmap font file `path` into slot `font` of the font table: 1 when it loaded, 0 otherwise.
///
/// 0 without a path or when the file does not open (the original formats "load_font() : unable to open file '%s' for
/// input" into a local buffer and drops it). The slot (0x1404 bytes) is cleared, the font height read into +0, then
/// for characters 0x20 to 0xff the four dwords of the glyph record and, with a row size, the bitmap (malloc, row size ×
/// height). A failed read (after the height) or allocation frees the bitmaps read so far (not with slot −1; the
/// pointers are left as they are) and returns 0. The file is closed. For the two Trade fonts (slots 6 and 7) the
/// accented characters without a design of their own are copied from others (`TRADE_FONT_COPIES`).
/// Defects of the original: the freed bitmaps' pointers stay in the slot (a shutdown frees them again); the copied
/// bitmap's allocation is not checked.
/// Original: `gui_load_bitmap_font` (0x5e4ba0, goldcup.cpp, cdecl).
pub(crate) unsafe extern "C" fn gui_load_bitmap_font(font: i16, path: usize) -> u32 {
    if path == 0 {
        return 0;
    }
    let file = exe::crt_fopen(path, FOPEN_READ_BINARY);
    if file == 0 {
        return 0;
    }
    let slot = bitmap_font_glyph(font, 0) - FONT_GLYPH_RECORDS;
    core::ptr::write_bytes(slot as *mut u8, 0, FONT_SLOT_SIZE);
    if exe::crt_fread(slot, 4, 1, file) != 1 {
        exe::crt_fclose(file);
        return 0;
    }
    if !read_bitmap_font_glyphs(font, file) {
        if font != -1 {
            for c in 0x20..=0xffusize {
                let bitmap = read_usize(bitmap_font_glyph(font, c) + GLYPH_BITMAP);
                if bitmap != 0 {
                    exe::crt_free(bitmap);
                }
            }
        }
        exe::crt_fclose(file);
        return 0;
    }
    exe::crt_fclose(file);
    if font == 6 || font == 7 {
        covered!("sbC_1 Trade font accents");
        for (target, source) in TRADE_FONT_COPIES {
            copy_bitmap_font_glyph(font, target, source);
        }
    }
    1
}

/// Returns the width in pixels of the byte string `text` (its "#xxxx#" escapes decoded, `text_decode_hash_escapes`) in
/// font `font`.
///
/// With the built-in fonts (font mode not −1) the T2K font object and size of fonts 0 to 7 (`T2K_FONT_SIZES`;
/// FONT::get_text_width 0x5b18a0, thiscall, flags 0; the low word, signed), 0 for another font. Otherwise 0 for font −1,
/// else the sum, over the characters from 0x20 (the bar '|' as a space; control characters add nothing), of each
/// glyph's width and the gap to the next character (`font_glyph_gap`).
/// Defect of the original: the codes go to a stack buffer of 0x1000 with no length check (the copy sizes it to the text).
/// Original: `font_text_width` (0x5e5ad0, goldcup.cpp, cdecl).
pub(crate) unsafe extern "C" fn font_text_width(font: i16, text: usize) -> i32 {
    let mut codes = vec![0u16; c_string_len(text) + 1];
    let codes_at = codes.as_mut_ptr() as usize;
    text_decode_hash_escapes(codes_at, text);
    if read_i32(G_FONT_MODE) != -1 {
        let Some(&(object, size)) = T2K_FONT_SIZES.get(font as i32 as u32 as usize) else { return 0 };
        let width: unsafe extern "thiscall" fn(usize, u32, u32, usize) -> i16 = core::mem::transmute(FN_FONT_GET_TEXT_WIDTH); // FONT::get_text_width (the callers read ax)
        return width(object, 0, size, codes_at) as i32;
    }
    if font == -1 {
        return 0;
    }
    let mut total = 0i32;
    for (k, &code) in codes.iter().take_while(|&&c| c != 0).enumerate() {
        let c = if code == b'|' as u16 { 0x20 } else { code };
        if c >= 0x20 {
            let width = read_i32(bitmap_font_glyph(font, c as usize) + GLYPH_WIDTH);
            total = total.wrapping_add(width.wrapping_add(font_glyph_gap(font, codes_at, k as i32 + 1)));
        }
    }
    total
}

/// Fades the box (x0, y0)-(x1, y1) of the screen in from black (`steps` > 0) or out to black (`steps` < 0) in |steps|
/// + 1 frames.
///
/// Nothing when the display is off, without a back buffer, with 0 steps, when the box does not lie fully on the screen
/// or when it cannot be saved (`gui_save_screen_image`). Every colour of the saved box gets its shades (`fade_shades`);
/// then for each frame i the box of the back buffer is locked (0x21; failing: the routine stops), each pixel set to
/// shade i of its saved colour, unlocked and flipped to the screen (`graphics_flip_rect`). The shades and the saved box
/// are freed at the end.
/// Defect of the original: when an allocation or a lock fails it returns at once, leaking the shades and the saved box.
/// Original: `graphics_fade_rect` (0x5e30e0, goldcup.cpp, cdecl).
pub(crate) unsafe extern "C" fn graphics_fade_rect(x0: i32, y0: i32, x1: i32, y1: i32, steps: i32) {
    if read_u32(DISPLAY_OFF) != 0 || read_usize(BACK_BUFFER) == 0 || steps == 0 {
        return;
    }
    let mut rect = [0i32; 4];
    if clip_rect_to_surface(x0, y0, x1, y1, &mut rect) == 0 {
        return;
    }
    let image = exe::gui_save_screen_image(rect[0], rect[1], rect[2], rect[3], 0usize);
    if image == 0 {
        return;
    }
    let frames = steps.wrapping_abs();
    let (pixels, count) = (read_usize(image + gui_image::PIXELS), (read_i32(image) * read_i32(image + 4)).max(0) as usize);
    let mut shades = vec![0usize; 0x10000];
    for k in 0..count {
        let colour = read_u16(pixels + k * 2) as usize;
        if shades[colour] == 0 {
            shades[colour] = fade_shades(colour as u32, frames, steps < 0);
            if shades[colour] == 0 {
                return;
            }
        }
    }
    covered!("sbC_1 fade");
    // changed: every pixel looked up its own shade list and every step was drawn, a second or more on a 1920x1080
    // screen; now one table per step, and steps are skipped so that the fade takes at most 12 ms a step
    let start = std::time::Instant::now();
    let mut table = vec![0u16; 0x10000];
    let width = (rect[2] - rect[0] + 1) as usize;
    let mut frame = 0usize;
    loop {
        for (colour, &s) in shades.iter().enumerate().filter(|(_, &s)| s != 0) {
            table[colour] = read_u16(s + frame * 2);
        }
        let Some((surface, pitch)) = lock_back_buffer_pixels(&rect, 0x21) else { return };
        for y in 0..=rect[3] - rect[1] {
            let source = core::slice::from_raw_parts((pixels + y as usize * width * 2) as *const u16, width);
            let row = core::slice::from_raw_parts_mut(pixel_at(surface, pitch, 0, y) as *mut u16, width);
            for (p, &c) in row.iter_mut().zip(source) {
                *p = table[c as usize];
            }
        }
        unlock_back_buffer();
        // ponytail: the steps of the fade are the stretched picture, a few hundredths of a second; the last one is sharp
        if frame == frames as usize {
            hd::restore(image, rect);
        }
        exe::graphics_flip_rect(rect[0] as u32, rect[1] as u32, rect[2] as u32, rect[3] as u32);
        if frame == frames as usize {
            break;
        }
        frame = (start.elapsed().as_millis() as usize / 12).clamp(frame + 1, frames as usize);
    }
    for &s in shades.iter().filter(|&&s| s != 0) {
        exe::crt_free(s);
    }
    gui_free_image(image);
}

/// Comparers: the line and the darkened box side by side on the back buffer (`compare_drawing_in_box`); the RGN picture
/// side by side (the copy reads the file again into its own image, or into the reused one); the text width side by
/// side; the font load and the fade only the original (they fill the font table or flip frames to the screen).
pub(crate) unsafe extern "C" fn compare_graphics_draw_line(x0: i32, y0: i32, x1: i32, y1: i32, style: u32, colour: u32) {
    compare_drawing_in_box("graphics_draw_line", [x0, y0, x1, y1],
        || original_fn::<unsafe extern "C" fn(i32, i32, i32, i32, u32, u32)>(IDX_GRAPHICS_DRAW_LINE)(x0, y0, x1, y1, style, colour),
        || graphics_draw_line(x0, y0, x1, y1, style, colour));
}

pub(crate) unsafe extern "C" fn compare_gui_darken_rect(x0: i32, y0: i32, x1: i32, y1: i32) {
    compare_drawing_in_box("gui_darken_rect", [x0, y0, x1, y1],
        || original_fn::<unsafe extern "C" fn(i32, i32, i32, i32)>(IDX_GUI_DARKEN_RECT)(x0, y0, x1, y1),
        || gui_darken_rect(x0, y0, x1, y1));
}

pub(crate) unsafe extern "C" fn compare_gui_load_rgn_picture(path: usize, reuse: usize) -> usize {
    let r = original_fn::<unsafe extern "C" fn(usize, usize) -> usize>(IDX_GUI_LOAD_RGN_PICTURE)(path, reuse);
    let original = image_contents(r);
    let c = gui_load_rgn_picture(path, reuse);
    let copy = image_contents(c);
    SCOREBOARD.record((r == 0) == (c == 0) && (r == reuse) == (c == reuse) && original == copy, || {
        format!("gui_load_rgn_picture({:?}): original {:#x} ({} bytes) rust {:#x} ({} bytes), reused {}", String::from_utf8_lossy(&c_string_bytes(path)),
            r, original.len(), c, copy.len(), reuse)
    });
    if c != 0 && c != reuse && c != r {
        gui_free_image(c);
    }
    r
}

pub(crate) unsafe extern "C" fn compare_gui_load_bitmap_font(font: i16, path: usize) -> u32 {
    original_fn::<unsafe extern "C" fn(i16, usize) -> u32>(IDX_GUI_LOAD_BITMAP_FONT)(font, path)
}

pub(crate) unsafe extern "C" fn compare_font_text_width(font: i16, text: usize) -> i32 {
    let r = original_fn::<unsafe extern "C" fn(i16, usize) -> i32>(IDX_FONT_TEXT_WIDTH)(font, text);
    let c = font_text_width(font, text);
    SCOREBOARD.record(r == c, || format!("font_text_width({}, {:?}): original {} rust {}", font, String::from_utf8_lossy(&c_string_bytes(text)), r, c));
    r
}

pub(crate) unsafe extern "C" fn compare_graphics_fade_rect(x0: i32, y0: i32, x1: i32, y1: i32, steps: i32) {
    original_fn::<unsafe extern "C" fn(i32, i32, i32, i32, i32)>(IDX_GRAPHICS_FADE_RECT)(x0, y0, x1, y1, steps)
}

/// Draws the byte string `text` (its "#xxxx#" escapes decoded, `text_decode_hash_escapes`) in font `font` and `colour`
/// with its top-left corner at (x, y), with a caret before character `caret` (−1: none).
///
/// Nothing when the display is off, without a back buffer or for font −1. With the built-in fonts (font mode not −1)
/// the whole screen is locked (0x21) and the T2K font object and size of fonts 0 to 7 draw it (FONT::draw_text
/// 0x5b0d80, thiscall: the y moved down and the flags of `T2K_LINE_PLACEMENT`; with a caret, `text_caret_glyph_callback`
/// records the caret's x); another font draws nothing. With the bitmap fonts each character from 0x20 (the bar '|' as a
/// space; control characters neither draw nor move) is drawn when it has a bitmap and is not a space
/// (`draw_bitmap_glyph`; a failed lock ends the line, without a caret) and the pen moves by its width and the gap to the
/// next (`font_glyph_gap`); the caret's x is the larger of x and the pen − 1 at the caret's character, or the pen after
/// the last character. A caret with an x is a solid line of the font's height (`graphics_draw_line`).
/// Defects of the original: the codes go to a stack buffer of 0x1000 with no length check (the copy sizes it to the
/// text); the bitmap blend reuses the previous background when a pixel equals the previous blend's result.
/// Original: `gui_draw_text_line` (0x5e5160, goldcup.cpp, cdecl).
pub(crate) unsafe extern "C" fn gui_draw_text_line(x: i32, y: i32, font: i16, colour: u32, text: usize, caret: i32) {
    let mut codes = vec![0u16; c_string_len(text) + 1];
    text_decode_hash_escapes(codes.as_mut_ptr() as usize, text);
    if read_i32(G_FONT_MODE) != -1 {
        draw_t2k_text_line(x, y, font, colour, codes.as_ptr() as usize, caret);
    } else {
        draw_bitmap_text_line(x, y, font, colour, &codes, caret);
    }
}

/// Draws the byte string `text` word-wrapped into the box (x1, y1)-(x2, y2) in font `font` and `colour`, with a caret
/// before character `caret` (−1: none) on every line.
///
/// Nothing when the display is off, for font −1 or without a text. The lines (`wrap_text_box_lines`) go to a new LLIST
/// (operator new 0xe, LLIST::LLIST); with a caret and no line, one empty line. Flag 2 starts at y1, otherwise the
/// lines are centred vertically (the box height minus the lines × the line height, halved). Each line: flag 0x80 turns
/// every character into '*'; flag 1 aligns it left at x1, 0x40 right at x2, otherwise centred on the box width
/// (`font_text_width`); flag 0x20 draws it engraved (`draw_engraved_text_line`), otherwise `gui_draw_text_line`; the next
/// line is one line height lower (`inline_font_height`). The list is destroyed and freed.
/// Original: `gui_draw_text_box` (0x5e6d80, goldcup.cpp, cdecl).
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe extern "C" fn gui_draw_text_box(x1: i32, y1: i32, x2: i32, y2: i32, flags: u32, font: i16, colour: u32, text: usize, caret: i32) {
    if read_u32(DISPLAY_OFF) != 0 || font == -1 || text == 0 {
        return;
    }
    let (flags, colour) = if on(Opt::ModernLook) { look_text_box(flags, colour) } else { (flags, colour) };
    let (width, height) = (x2 - x1 + 1, y2 - y1 + 1);
    let list = exe::crt_operator_new(0xe);
    let list = if list != 0 { exe::new_llist(list) } else { 0 };
    wrap_text_box_lines(list, text, font, width, flags);
    if caret > -1 && read_u16(list + llist::COUNT) == 0 {
        exe::llist_add_tail(list, EMPTY_STRING, 1);
    }
    let line_height = inline_font_height(font);
    let mut y = if flags & 2 != 0 { y1 } else { (height - read_i16(list + llist::COUNT) as i32 * line_height) / 2 + y1 };
    write_u32(list + llist::CURSOR, read_u32(list + llist::HEAD));
    let draw: unsafe extern "C" fn(i32, i32, i32, u32, usize, i32) = core::mem::transmute(FN_GUI_DRAW_TEXT_LINE);
    loop {
        let line = exe::llist_get_next(list);
        if line == 0 {
            break;
        }
        if flags & 0x80 != 0 {
            core::ptr::write_bytes(line as *mut u8, b'*', c_string_len(line));
        }
        let x = if flags & 1 != 0 {
            x1
        } else if flags & 0x40 != 0 {
            x2 - exe::font_text_width(font as i32, line as *const u8) + 1
        } else {
            (width - exe::font_text_width(font as i32, line as *const u8)) / 2 + x1
        };
        if flags & 0x20 != 0 {
            draw_engraved_text_line(x, y, font, line, caret, (width / 2 + x1, height / 2 + y1));
        } else {
            draw(x, y, font as i32, colour, line, caret);
        }
        y += line_height;
    }
    if list != 0 {
        exe::drop_llist(list);
        exe::crt_operator_delete(list);
    }
}

/// Draws a screen panel in the box (x1, y1)-(x2, y2) by its flags.
///
/// Nothing when the display is off. Flag 0x20000 pulls the right and bottom edges in by 2, 0x40000 the left and top
/// edges; 0x1000 takes the colour from the back buffer's pixel at the (moved) top-left corner
/// (`read_back_buffer_pixel`). Then the fill (`draw_panel_fill`) and the outline (`draw_panel_outline`); flag 0x1000000
/// adds a groove halfway down (from two pixels in on each side: a line at 66 % of the colour, then one below at 133 % of
/// `panel_frame_colour`); flag 0x800 a yellow solid rectangle one pixel outside the box (the focus).
/// Defect of the original: a gradient panel one pixel wide (or high) divides by zero.
/// Original: `gui_draw_panel` (0x5e5df0, goldcup.cpp, cdecl).
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe extern "C" fn gui_draw_panel(x1: i32, y1: i32, x2: i32, y2: i32, flags: u32, colour: u32, extra: u32) {
    if read_u32(DISPLAY_OFF) != 0 {
        return;
    }
    let (mut x1, mut y1, mut x2, mut y2, mut colour) = (x1, y1, x2, y2, colour);
    if flags & 0x20000 != 0 {
        x2 -= 2;
        y2 -= 2;
    }
    if flags & 0x40000 != 0 {
        x1 += 2;
        y1 += 2;
    }
    if flags & 0x1000 != 0 {
        colour = read_back_buffer_pixel(x1, y1) as u32;
    }
    let (flags, colour) = if on(Opt::ModernLook) { look_panel(flags, colour) } else { (flags, colour) };
    draw_panel_fill(x1, y1, x2, y2, flags, colour);
    draw_panel_outline(x1, y1, x2, y2, flags, colour, extra);
    if flags & 0x1000000 != 0 {
        covered!("sbC_2 panel groove");
        let middle = (y2 - y1) / 2 + y1;
        exe::graphics_draw_line(x1 + 2, middle, x2 - 2, middle, 2, gui_scale_colour(colour, 66, 0) as u32);
        exe::graphics_draw_line(x1 + 2, middle + 1, x2 - 2, middle + 1, 2, gui_scale_colour(panel_frame_colour(colour), 133, 0) as u32);
    }
    if flags & 0x800 != 0 {
        exe::graphics_draw_rect(x1 - 1, y1 - 1, x2 + 1, y2 + 1, 2, read_u16(G_GUI_COLOUR_YELLOW) as u32);
    }
}

/// Comparers: the text line and the text box only the original (the text has no fixed box, and drawing a blended text
/// twice over itself would change it); the panel side by side on the back buffer (`compare_drawing_in_box`, one pixel
/// around the box for the focus rectangle).
pub(crate) unsafe extern "C" fn compare_gui_draw_text_line(x: i32, y: i32, font: i16, colour: u32, text: usize, caret: i32) {
    original_fn::<unsafe extern "C" fn(i32, i32, i16, u32, usize, i32)>(IDX_GUI_DRAW_TEXT_LINE)(x, y, font, colour, text, caret)
}

#[allow(clippy::too_many_arguments)]
pub(crate) unsafe extern "C" fn compare_gui_draw_text_box(x1: i32, y1: i32, x2: i32, y2: i32, flags: u32, font: i16, colour: u32, text: usize, caret: i32) {
    original_fn::<unsafe extern "C" fn(i32, i32, i32, i32, u32, i16, u32, usize, i32)>(IDX_GUI_DRAW_TEXT_BOX)(x1, y1, x2, y2, flags, font, colour, text, caret)
}

#[allow(clippy::too_many_arguments)]
pub(crate) unsafe extern "C" fn compare_gui_draw_panel(x1: i32, y1: i32, x2: i32, y2: i32, flags: u32, colour: u32, extra: u32) {
    compare_drawing_in_box("gui_draw_panel", [x1 - 1, y1 - 1, x2 + 1, y2 + 1],
        || original_fn::<unsafe extern "C" fn(i32, i32, i32, i32, u32, u32, u32)>(IDX_GUI_DRAW_PANEL)(x1, y1, x2, y2, flags, colour, extra),
        || gui_draw_panel(x1, y1, x2, y2, flags, colour, extra));
}

/// Draws the bottom progress box: the frame, the text and, when 0 < `total` and `step` ≤ `total`, a bar of `step` ÷
/// `total` of its width; returns 1, or 0 when the display is off or without a text.
///
/// The messages are pumped first (`exe::pump_messages`). With step 0 the current screen is darkened once
/// (`Display::clear_screen_once` of the current human's Display). The box is the panel (100, 555)-(790, 590) (flags
/// 0x30, grey). With a bar: the text at the left, (120, 565)-(250, 580) (centred, font 1, pale grey), and the bar's
/// trough (270, 565)-(770, 580) (flags 0x60, grey) filled from x 272 to 272 + step × 496 ÷ total, y 567 to 578, in dark
/// blue (`graphics_draw_rect`, style 4); otherwise the text over the whole width, (120, 565)-(770, 580). The box is then
/// flipped to the screen.
/// In the 1920 × 1080 exe every one of its six calls goes through a stub that scales the four coordinates first.
/// Original: `gui_draw_progress_box` (0x5e76f0, goldcup.cpp, cdecl).
pub(crate) unsafe extern "C" fn gui_draw_progress_box(text: usize, step: i32, total: i32) -> u32 {
    if read_u32(DISPLAY_OFF) != 0 {
        return 0;
    }
    exe::pump_messages();
    if text == 0 {
        return 0;
    }
    if step == 0 {
        display_clear_screen_once(current_human_display());
    }
    // the 1920 × 1080 exe calls stubs (0x601f00..) that scale the four coordinates of each call (`scale_rect_1080`)
    // before jumping to the routine: its call at 0x5e774e no longer reaches gui_draw_panel
    let scaled = 0x5e7753usize.wrapping_add(exe_immediate(0x5e774f as *const i32) as usize) != FN_GUI_DRAW_PANEL;
    let r = |x1: i32, y1: i32, x2: i32, y2: i32| {
        let r = [x1 as u32, y1 as u32, x2 as u32, y2 as u32];
        let [a, b, c, d] = if scaled { scale_rect_1080(r) } else { r };
        (a as i32, b as i32, c as i32, d as i32)
    };
    let (x1, y1, x2, y2) = r(0x64, 0x22b, 0x316, 0x24e);
    exe::gui_draw_panel(x1, y1, x2, y2, 0x30, read_u16(G_GUI_COLOUR_GREY) as u32, 0);
    let pale_grey = read_u16(G_GUI_COLOUR_PALE_GREY) as u32;
    if total > 0 && step <= total {
        covered!("sbC_3 progress bar");
        let (x1, y1, x2, y2) = r(0x78, 0x235, 0xfa, 0x244);
        exe::gui_draw_text_box(x1, y1, x2, y2, 0xc, 1, pale_grey, text, -1);
        let (x1, y1, x2, y2) = r(0x10e, 0x235, 0x302, 0x244);
        exe::gui_draw_panel(x1, y1, x2, y2, 0x60, read_u16(G_GUI_COLOUR_GREY) as u32, 0);
        let end = step.wrapping_mul(0x1f0) / total + 0x110;
        let (x1, y1, x2, y2) = r(0x110, 0x237, end, 0x242);
        exe::graphics_draw_rect(x1, y1, x2, y2, 4, read_u16(G_GUI_COLOUR_DARK_BLUE) as u32);
    } else {
        let (x1, y1, x2, y2) = r(0x78, 0x235, 0x302, 0x244);
        exe::gui_draw_text_box(x1, y1, x2, y2, 0xc, 1, pale_grey, text, -1);
    }
    let (x1, y1, x2, y2) = r(0x64, 0x22b, 0x316, 0x24e);
    exe::graphics_flip_rect(x1 as u32, y1 as u32, x2 as u32, y2 as u32);
    1
}

/// Plots the symmetric points of one step of a circle centred in the box (`left`, `top`)-(`right`, `bottom`) on the
/// locked screen `pixels` (a fixed pitch of 800 pixels), and widens the row spans of a filled circle (`spans`, entry
/// y − top + 1).
///
/// The centre is the box's middle ((right − left + 1) ÷ 2 + left, the same down). For k from `dx` while k < dx + 1 (as a
/// 16-bit number) the points (cx ± k, cy ± dy), then for m from `dy` while m < dy + 1 the points (cx ± m, cy ± dx); each
/// only when it lies within one pixel around the box, where it gets `colour` and widens its row's span.
/// Defect of the original: the screen pitch is taken as 800 pixels, not the surface's (the 1920 × 1080 exe multiplies
/// by its `imul eax, edx, 1920` immediate at 0x5e7b74 instead of the 800 × 600 exe's `lea`s, 0x8d at 0x5e7b72).
/// Original: `circle_plot_points` (0x5e7aa0, goldcup.cpp, cdecl).
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe extern "C" fn circle_plot_points(pixels: usize, dx: i32, dy: i32, left: i32, top: i32, right: i32, bottom: i32, colour: u32, spans: usize) {
    let cx = (right - left + 1) / 2 + left;
    let cy = (bottom - top + 1) / 2 + top;
    let pitch = if (0x5e7b72 as *const u8).read() == 0x69 { exe_immediate(0x5e7b74 as *const i32) } else { CIRCLE_SCREEN_WIDTH };
    // (x, y) checked against the box and the spans; the pixel written at column `column` of row y
    let point = |x: i32, y: i32, column: i32| {
        if y < top - 1 || y > bottom + 1 || x < left - 1 || x > right + 1 {
            return;
        }
        if spans != 0 {
            let span = spans.wrapping_add((y - top + 1) as isize as usize * SPAN_SIZE);
            if x < read_i32(span) {
                write_i32(span, x);
            }
            if x > read_i32(span + 4) {
                write_i32(span + 4, x);
            }
        }
        write_u16(pixels.wrapping_add((pitch.wrapping_mul(y).wrapping_add(column) as isize as usize).wrapping_mul(2)), colour as u16);
    };
    for (a, b) in [(dx, dy), (dy, dx)] {
        let mut k = a;
        let (mut right_x, mut left_x) = (a + cx, cx - a);
        while k < a.wrapping_add(1) as i16 as i32 {
            point(right_x, cy + b, k + cx);
            point(right_x, cy - b, k + cx);
            point(left_x, cy - b, cx - k);
            point(left_x, cy + b, cx - k);
            k += 1;
            right_x += 1;
            left_x -= 1;
        }
    }
}

/// Draws a circle inside the box (x1, y1)-(x2, y2) (its inner box one pixel in), solid with bit 1 of `style`, dashed
/// otherwise (4 steps on, 2 off), filled with bit 2.
///
/// A filled circle gets its row spans (operator new, rows + 3 entries starting at (800, 0)). The whole screen (0, 0,
/// 800, 600) is locked (0x21; failing: nothing more, the spans not freed) and the midpoint walk plots each step
/// (`circle_plot_points`): radius r = (rows + 1) ÷ 2, decision 3 − 2r (16-bit), x from 0 while x < y, the decision
/// growing by 4x + 6 or, when not negative, by 4(x − y) + 10 with y down by one (each step 16-bit); then the diagonal
/// point (y, y) when y is not 0. After the unlock each span with a right end becomes a solid line
/// (`graphics_draw_line`) and the spans are freed.
/// Defect of the original: no check of the display or the back buffer before the lock.
/// The screen's width and height (the spans' start and the lock) are read from the running exe's immediates (0x5e78bc,
/// 0x5e78e6, 0x5e78ee: 800 × 600, or 1920 × 1080).
/// Original: `gui_draw_circle` (0x5e7840, goldcup.cpp, cdecl).
pub(crate) unsafe extern "C" fn gui_draw_circle(x1: i32, y1: i32, x2: i32, y2: i32, style: u32, colour: u32) {
    let (left, top, right, bottom) = (x1 + 1, y1 + 1, x2 - 1, y2 - 1);
    if on(Opt::ModernLook) {
        return smooth_circle([left, top, right, bottom], style, colour);
    }
    let filled = style & 4 != 0;
    let rows = bottom.wrapping_sub(top);
    let spans = if filled { exe::crt_operator_new(rows.wrapping_mul(SPAN_SIZE as i32).wrapping_add(0x18) as u32) } else { 0 };
    if spans != 0 {
        for k in 0..rows.wrapping_add(3).max(0) as usize {
            write_i32(spans + k * SPAN_SIZE, exe_immediate(0x5e78bc as *const i32));
            write_i32(spans + k * SPAN_SIZE + 4, 0);
        }
    }
    let Some((surface, _)) = lock_back_buffer_pixels(&[0, 0, exe_immediate(0x5e78e6 as *const i32), exe_immediate(0x5e78ee as *const i32)], 0x21) else { return };
    let visible = |steps: i32| filled || style & 2 != 0 || steps % 6 < 4;
    let (mut x, mut y, mut steps) = (0i32, (rows + 1) / 2, 0i32);
    let mut decision = (3 - 2 * y) as i16 as i32;
    if y > 0 {
        loop {
            if visible(steps) {
                circle_plot_points(surface, x, y, left, top, right, bottom, colour, spans);
            }
            if decision < 0 {
                decision += (4 * x + 6) as i16 as i32;
            } else {
                decision += (4 * (x - y) + 10) as i16 as i32;
                y -= 1;
            }
            x += 1;
            steps += 1;
            if x >= y {
                break;
            }
        }
    }
    if y != 0 && visible(steps) {
        circle_plot_points(surface, y, y, left, top, right, bottom, colour, spans);
    }
    unlock_back_buffer();
    if spans != 0 {
        covered!("sbC_3 filled circle");
        for k in 0..rows.wrapping_add(3).max(0) {
            let span = spans + k as usize * SPAN_SIZE;
            let end = read_i32(span + 4);
            if end != 0 {
                exe::graphics_draw_line(read_i32(span), top - 1 + k, end, top - 1 + k, 2, colour);
            }
        }
        exe::crt_operator_delete(spans);
    }
}

/// Comparers: the progress box only the original (it pumps the messages and flips to the screen); the circle side by
/// side on the back buffer (`compare_drawing_in_box`); its points only the original (they write a locked surface).
pub(crate) unsafe extern "C" fn compare_gui_draw_progress_box(text: usize, step: i32, total: i32) -> u32 {
    original_fn::<unsafe extern "C" fn(usize, i32, i32) -> u32>(IDX_GUI_DRAW_PROGRESS_BOX)(text, step, total)
}

pub(crate) unsafe extern "C" fn compare_gui_draw_circle(x1: i32, y1: i32, x2: i32, y2: i32, style: u32, colour: u32) {
    compare_drawing_in_box("gui_draw_circle", [x1, y1, x2, y2],
        || original_fn::<unsafe extern "C" fn(i32, i32, i32, i32, u32, u32)>(IDX_GUI_DRAW_CIRCLE)(x1, y1, x2, y2, style, colour),
        || gui_draw_circle(x1, y1, x2, y2, style, colour));
}

#[allow(clippy::too_many_arguments)]
pub(crate) unsafe extern "C" fn compare_circle_plot_points(pixels: usize, dx: i32, dy: i32, left: i32, top: i32, right: i32, bottom: i32, colour: u32, spans: usize) {
    original_fn::<unsafe extern "C" fn(usize, i32, i32, i32, i32, i32, i32, u32, usize)>(IDX_CIRCLE_PLOT_POINTS)(pixels, dx, dy, left, top, right, bottom, colour, spans)
}

/// Creates (the first time) or sets again the game window and the DirectDraw display, then loads the interface colours
/// and the fonts and clears the screen to black: 1 when it worked, 0 after an error box.
///
/// The display is off (`DISPLAY_OFF` = 1) meanwhile. The first time `create_main_window`, later `reset_main_window`;
/// then `create_display_surfaces`. Any failure shows "Error" with the full screen or the windowed message (MessageBoxA,
/// the display being off) and returns 0, leaving the display off. Then the display is on, `gui_init_palette_colours`
/// and `gui_load_fonts`(`font_mode`) run (failing: "Unable to load the fonts", 0), the screen is filled with black
/// (`graphics_draw_rect`, style 4) and flipped, and the full screen flag is kept.
/// Original: `graphics_init_display` (0x5e2620, goldcup.cpp, cdecl).
pub(crate) unsafe extern "C" fn graphics_init_display(width: i32, height: i32, flags: u32, font_mode: i32, full_screen: u32, title: usize) -> u32 {
    write_u32(DISPLAY_OFF, 1);
    if read_u32(DISPLAY_FIRST_INIT) != 0 {
        if !create_main_window(width, height, full_screen, title) {
            return display_init_failed(full_screen);
        }
    } else {
        reset_main_window(width, height, full_screen);
    }
    if !create_display_surfaces(width, height, flags, full_screen) {
        return display_init_failed(full_screen);
    }
    write_u32(DISPLAY_OFF, 0);
    let init_colours: unsafe extern "C" fn() = core::mem::transmute(FN_GUI_INIT_PALETTE_COLOURS); // gui_init_palette_colours (changed in the 1080 exe)
    init_colours();
    let load_fonts: unsafe extern "C" fn(i32) -> u32 = core::mem::transmute(FN_GUI_LOAD_FONTS); // gui_load_fonts
    if load_fonts(font_mode) == 0 {
        exe::gui_show_message_box(ERROR_TITLE, FONTS_FAILED, 0);
        return 0;
    }
    exe::graphics_draw_rect(0, 0, width - 1, height - 1, 4, read_u16(G_GUI_COLOUR_BLACK) as u32);
    exe::graphics_flip_rect(0, 0, (width - 1) as u32, (height - 1) as u32);
    write_u32(FULL_SCREEN, full_screen);
    1
}

/// Comparer: only the original (it creates the window and the DirectDraw objects).
pub(crate) unsafe extern "C" fn compare_graphics_init_display(width: i32, height: i32, flags: u32, font_mode: i32, full_screen: u32, title: usize) -> u32 {
    original_fn::<unsafe extern "C" fn(i32, i32, u32, i32, u32, usize) -> u32>(IDX_GRAPHICS_INIT_DISPLAY)(width, height, flags, font_mode, full_screen, title)
}

/// A COM method without arguments (Release, Stop).
pub(crate) unsafe fn com_call0(object: usize, slot: usize) -> i32 {
    let f: unsafe extern "system" fn(usize) -> i32 = core::mem::transmute(com_method(object, slot));
    f(object)
}

/// The user32 functions, called through the exe's import table (so the DLL's own IAT hooks still see them).
pub(crate) unsafe fn user32_show_cursor(show: i32) -> i32 {
    let f: unsafe extern "system" fn(i32) -> i32 = core::mem::transmute(read_usize(0x9671c0)); // ShowCursor
    f(show)
}

pub(crate) unsafe fn user32_set_cursor(cursor: usize) -> usize {
    let f: unsafe extern "system" fn(usize) -> usize = core::mem::transmute(read_usize(0x9671bc)); // SetCursor
    f(cursor)
}

pub(crate) unsafe fn user32_get_cursor() -> usize {
    let f: unsafe extern "system" fn() -> usize = core::mem::transmute(read_usize(0x9671c8)); // GetCursor
    f()
}

/// The cursor of mode `mode` (0 normal, 1 busy, 2 pointing), or none.
pub(crate) unsafe fn cursor_of_mode(mode: u32) -> Option<usize> {
    match mode {
        0 => Some(read_usize(CURSOR_NORMAL)),
        1 => Some(read_usize(CURSOR_BUSY)),
        2 => Some(read_usize(CURSOR_POINTING)),
        _ => None,
    }
}

/// The pixel format given, or the screen's.
pub(crate) fn pixel_format_or_screen(format: usize) -> usize {
    if format != 0 { format } else { SCREEN_PIXEL_FORMAT }
}

/// Locks the rectangle `rect` of the back buffer (IDirectDrawSurface::Lock, slot 0x64, with `flags`) into the
/// description `desc`; true when it worked.
pub(crate) unsafe fn lock_back_buffer(rect: &[i32; 4], desc: &mut [u8; SURFACE_DESC_SIZE], flags: u32) -> bool {
    let back = read_usize(BACK_BUFFER);
    write_u32(desc.as_mut_ptr() as usize, SURFACE_DESC_SIZE as u32);
    let lock: unsafe extern "system" fn(usize, *const [i32; 4], *mut u8, u32, usize) -> i32 = core::mem::transmute(read_usize(read_usize(back) + 0x64));
    lock(back, rect, desc.as_mut_ptr(), flags, 0) == 0
}

/// Unlocks the back buffer (IDirectDrawSurface::Unlock, slot 0x80, with no rectangle).
pub(crate) unsafe fn unlock_back_buffer() {
    let back = read_usize(BACK_BUFFER);
    let unlock: unsafe extern "system" fn(usize, usize) -> i32 = core::mem::transmute(read_usize(read_usize(back) + 0x80));
    unlock(back, 0);
}

/// The overlap of the mouse cursor's box (from 5 pixels before the mouse to 15 after) with the rectangle (x0, y0, x1,
/// y1) is not empty (`rect_overlap_area`).
pub(crate) unsafe fn cursor_over(x0: i32, y0: i32, x1: i32, y1: i32) -> bool {
    let (mx, my) = (read_i32(DISPLAY_MOUSE_X), read_i32(DISPLAY_MOUSE_Y));
    rect_overlap_area(mx - 5, my - 5, mx + 0xf, my + 0xf, x0, y0, x1, y1) != 0
}

/// The 16-bit pixel of 8-bit red, green and blue in the format at `format` (565 when its green mask is 0x7e0,
/// otherwise 555).
pub(crate) unsafe fn pack_pixel(red: u8, green: u8, blue: u8, format: usize) -> u16 {
    let (r, g, b) = (red as u16, green as u16, blue as u16);
    if read_u32(format + dd_pixel_format::GREEN_MASK) == 0x7e0 {
        ((r & 0xf8) << 8) | ((g & 0xfc) << 3) | (b >> 3) // cx07_12: the 565 pixel
    } else {
        ((r & 0xf8) << 7) | ((g & 0xf8) << 2) | (b >> 3)
    }
}

/// Splits a 16-bit colour into 8-bit channels through the masks of the format at `format`: each channel is
/// (colour & mask) × 256 / (mask + 1), unsigned.
pub(crate) unsafe fn unpack_pixel(colour: u32, format: usize) -> [u8; 3] {
    let c = colour & 0xffff;
    let channel = |mask: u32| (((mask & c) << 8) / mask.wrapping_add(1)) as u8;
    [channel(read_u32(format + dd_pixel_format::RED_MASK)), channel(read_u32(format + dd_pixel_format::GREEN_MASK)), channel(read_u32(format + dd_pixel_format::BLUE_MASK))]
}

/// The glyph record of character `c` in the bitmap font `font`.
pub(crate) fn bitmap_font_glyph(font: i16, c: usize) -> usize {
    FONT_TABLE.wrapping_add((font as isize as usize).wrapping_mul(FONT_SLOT_SIZE)).wrapping_add(FONT_GLYPH_RECORDS).wrapping_add(c.wrapping_mul(FONT_GLYPH_SIZE))
}

/// The back buffer locked over `rect` with `flags`: its first pixel and its pitch in pixels (the byte pitch halved,
/// rounded toward zero, as the original computes it); none when the lock fails.
pub(crate) unsafe fn lock_back_buffer_pixels(rect: &[i32; 4], flags: u32) -> Option<(usize, i32)> {
    let mut desc = [0u8; SURFACE_DESC_SIZE];
    if !lock_back_buffer(rect, &mut desc, flags) {
        return None;
    }
    let d = desc.as_ptr() as usize;
    Some((read_usize(d + SURFACE_DESC_SURFACE), read_i32(d + SURFACE_DESC_PITCH) / 2))
}

/// The address of pixel (x, y) of a locked surface whose first pixel is `surface` and pitch `pitch` pixels.
pub(crate) fn pixel_at(surface: usize, pitch: i32, x: i32, y: i32) -> usize {
    surface.wrapping_add((pitch.wrapping_mul(y).wrapping_add(x) as isize as usize).wrapping_mul(2))
}

/// Reads the glyph records and bitmaps of characters 0x20 to 0xff of slot `font`; false at the first failed read or
/// allocation.
pub(crate) unsafe fn read_bitmap_font_glyphs(font: i16, file: usize) -> bool {
    let height = read_i32(bitmap_font_glyph(font, 0) - FONT_GLYPH_RECORDS);
    for c in 0x20..=0xffusize {
        let glyph = bitmap_font_glyph(font, c);
        if !(0..4).all(|k| exe::crt_fread(glyph + k * 4, 4, 1, file) == 1) {
            return false;
        }
        let row_bytes = read_i32(glyph + GLYPH_ROW_BYTES);
        if row_bytes != 0 {
            let size = row_bytes.wrapping_mul(height) as u32;
            let bitmap = exe::crt_malloc(size);
            write_usize(glyph + GLYPH_BITMAP, bitmap);
            if bitmap == 0 || exe::crt_fread(bitmap, size, 1, file) != 1 {
                return false;
            }
        }
    }
    true
}

/// Copies glyph `source` of slot `font` over glyph `target`: its old bitmap freed, the four dwords copied and, with a
/// row size, a new bitmap (malloc, not checked) with the same bytes.
pub(crate) unsafe fn copy_bitmap_font_glyph(font: i16, target: usize, source: usize) {
    let (t, s) = (bitmap_font_glyph(font, target), bitmap_font_glyph(font, source));
    let old = read_usize(t + GLYPH_BITMAP);
    if old != 0 {
        exe::crt_free(old);
        write_usize(t + GLYPH_BITMAP, 0);
    }
    for k in 0..4 {
        write_u32(t + k * 4, read_u32(s + k * 4));
    }
    let row_bytes = read_i32(t + GLYPH_ROW_BYTES);
    if row_bytes != 0 {
        let size = read_i32(bitmap_font_glyph(font, 0) - FONT_GLYPH_RECORDS).wrapping_mul(row_bytes) as usize;
        let bitmap = exe::crt_malloc(size as u32);
        write_usize(t + GLYPH_BITMAP, bitmap);
        core::ptr::copy_nonoverlapping(read_usize(s + GLYPH_BITMAP) as *const u8, bitmap as *mut u8, size);
    }
}

/// Builds the fade shades of colour `colour`: `steps` + 1 words (malloc), shade k at `gui_scale_colour`(colour,
/// 100 × k ÷ steps %), in reverse order when fading out; 0 when out of memory.
pub(crate) unsafe fn fade_shades(colour: u32, steps: i32, fade_out: bool) -> usize {
    let shades = exe::crt_malloc((steps as u32).wrapping_mul(2).wrapping_add(2));
    if shades == 0 {
        return 0;
    }
    for k in 0..=steps {
        let percent = (k.wrapping_mul(100) / steps) as u32;
        let index = if fade_out { steps - k } else { k };
        write_u16(shades + index as usize * 2, gui_scale_colour(colour, percent, 0));
    }
    shades
}

/// The comparer of a routine that only draws inside the box (x0, y0)-(x1, y1) of the back buffer: the box saved, the
/// original drawn, its drawing saved and the box put back, the copy drawn, and the two drawings compared pixel by pixel
/// (on a difference the original's drawing is put back). Without a display, or with the box not fully on the screen,
/// only the original runs.
pub(crate) unsafe fn compare_drawing_in_box(name: &str, b: [i32; 4], original: impl FnOnce(), copy: impl FnOnce()) {
    let mut rect = [0i32; 4];
    let on_screen = read_u32(DISPLAY_OFF) == 0 && read_usize(BACK_BUFFER) != 0 && clip_rect_to_surface(b[0], b[1], b[2], b[3], &mut rect) != 0;
    let save = || gui_save_screen_image(rect[0], rect[1], rect[2], rect[3], 0);
    let before = if on_screen { save() } else { 0 };
    original();
    if before == 0 {
        return;
    }
    let by_original = save();
    gui_restore_screen_image(rect[0], rect[1], before);
    copy();
    let by_copy = save();
    let pixels = |image: usize| -> Vec<u16> {
        if image == 0 {
            return Vec::new();
        }
        core::slice::from_raw_parts(read_usize(image + gui_image::PIXELS) as *const u16, read_u32(image + 8) as usize / 2).to_vec()
    };
    let (o, c) = (pixels(by_original), pixels(by_copy));
    SCOREBOARD.record(o == c, || {
        let k = o.iter().zip(&c).position(|(a, b)| a != b).unwrap_or(0);
        let w = (rect[2] - rect[0] + 1).max(1) as usize;
        format!("{}: the drawings differ in the box {:?}, first at ({}, {}): original {:#06x?} rust {:#06x?}", name, b,
            rect[0] + (k % w) as i32, rect[1] + (k / w) as i32, o.get(k), c.get(k))
    });
    if o != c && by_original != 0 {
        gui_restore_screen_image(rect[0], rect[1], by_original);
    }
    for image in [before, by_original, by_copy] {
        gui_free_image(image);
    }
}

/// The bytes of an image: its width, height and byte count and its pixels.
pub(crate) unsafe fn image_contents(image: usize) -> Vec<u8> {
    if image == 0 {
        return Vec::new();
    }
    let mut v = core::slice::from_raw_parts(image as *const u8, 0xc).to_vec();
    v.extend_from_slice(core::slice::from_raw_parts(read_usize(image + gui_image::PIXELS) as *const u8, read_u32(image + 8) as usize));
    v
}

/// The line height the text routines use inline: with the built-in fonts the fixed height of fonts 0 to 7
/// (`BUILT_IN_FONT_HEIGHTS`, 0 for another), otherwise +0 of the bitmap font's slot. (Not `font_get_height`: that one
/// is changed in the 1080 exe, these inline tables are not.)
pub(crate) unsafe fn inline_font_height(font: i16) -> i32 {
    if read_i32(G_FONT_MODE) != -1 {
        BUILT_IN_FONT_HEIGHTS.get(font as i32 as u32 as usize).copied().unwrap_or(0) as i32
    } else {
        read_i32(bitmap_font_glyph(font, 0) - FONT_GLYPH_RECORDS)
    }
}

/// The back buffer's pixel at (x, y): 0 without a back buffer, when the point is off the screen or when the lock
/// (0x11, for reading) fails.
pub(crate) unsafe fn read_back_buffer_pixel(x: i32, y: i32) -> u16 {
    if read_usize(BACK_BUFFER) == 0 {
        return 0;
    }
    let mut rect = [0i32; 4];
    if clip_rect_to_surface(x, y, x, y, &mut rect) == 0 {
        return 0;
    }
    let Some((surface, _)) = lock_back_buffer_pixels(&rect, 0x11) else { return 0 };
    let pixel = read_u16(surface);
    unlock_back_buffer();
    pixel
}

/// A text line in the T2K font of built-in font `font` (font mode not −1); see `gui_draw_text_line`.
pub(crate) unsafe fn draw_t2k_text_line(x: i32, y: i32, font: i16, colour: u32, codes: usize, caret: i32) {
    if read_u32(DISPLAY_OFF) != 0 || read_usize(BACK_BUFFER) == 0 || font == -1 {
        return;
    }
    let screen = [0, 0, read_i32(SCREEN_WIDTH) - 1, read_i32(SCREEN_HEIGHT) - 1];
    let Some((pixels, pitch)) = lock_back_buffer_pixels(&screen, 0x21) else { return };
    let target = T2kTarget { pixels, pitch: pitch as i16 as i32, width: read_i16(SCREEN_WIDTH), height: read_i16(SCREEN_HEIGHT) };
    let callback = if caret > -1 {
        write_i32(CARET_GLYPH_INDEX, caret);
        write_u32(CARET_GLYPH_COUNTER, 0);
        write_i32(CARET_X, -1);
        0x5e5aa0 // text_caret_glyph_callback
    } else {
        0
    };
    if let Some(&(object, size)) = T2K_FONT_SIZES.get(font as i32 as u32 as usize) {
        let (offset, flags) = T2K_LINE_PLACEMENT[font as usize];
        let draw: unsafe extern "thiscall" fn(usize, *const T2kTarget, i32, i32, u32, u32, u32, usize, usize) -> u32 = core::mem::transmute(FN_FONT_DRAW_TEXT); // FONT::draw_text
        draw(object, &target, x, y + offset, flags, size, colour, codes, callback);
    }
    unlock_back_buffer();
    if caret > -1 && read_i32(CARET_X) > -1 {
        let cx = read_i32(CARET_X);
        exe::graphics_draw_line(cx, y, cx, inline_font_height(font) + y - 1, 2, colour);
    }
}

/// Draws a 4-bit glyph bitmap of `width` × `height` with its top-left corner at (x, y): coverage 15 puts `colour`, 0
/// leaves the pixel, any other mixes (`GlyphBlend`). Nothing when the glyph does not lie fully on the screen. False when
/// the lock fails (the line stops there).
pub(crate) unsafe fn draw_bitmap_glyph(x: i32, y: i32, width: i32, height: i32, bitmap: usize, colour: u32, foreground: [u8; 3], blend: &mut GlyphBlend) -> bool {
    let (right, bottom) = (width + x - 1, height + y - 1);
    let mut rect = [0i32; 4];
    if clip_rect_to_surface(x, y, right, bottom, &mut rect) == 0 {
        return true;
    }
    let Some((surface, pitch)) = lock_back_buffer_pixels(&rect, 0x21) else { return false };
    let mut nibbles = bitmap;
    let mut pixel = surface;
    for _ in y..=bottom {
        for column in x..=right {
            let alpha = if (column - x) % 2 == 0 {
                read_u8(nibbles) >> 4
            } else {
                nibbles += 1;
                read_u8(nibbles - 1) & 0xf
            };
            match alpha {
                0xf => write_u16(pixel, colour as u16),
                0 => {}
                _ => {
                    let (under, a) = (cm0102_base::fina::read(pixel), alpha as u32);
                    cm0102_base::fina::write(pixel, core::array::from_fn(|k| ((foreground[k] as u32 * a + under[k] as u32 * (15 - a)) / 15) as u8));
                }
            }
            pixel += 2;
        }
        if width.max(0) % 2 != 0 {
            nibbles += 1; // the row's last byte, half used
        }
        pixel = pixel.wrapping_add((pitch.wrapping_sub(width) as isize as usize).wrapping_mul(2));
    }
    unlock_back_buffer();
    true
}

/// A text line in the bitmap font `font` (font mode −1); see `gui_draw_text_line`.
pub(crate) unsafe fn draw_bitmap_text_line(x: i32, y: i32, font: i16, colour: u32, codes: &[u16], caret: i32) {
    if read_u32(DISPLAY_OFF) != 0 || read_usize(BACK_BUFFER) == 0 || font == -1 {
        return;
    }
    let height = read_i32(bitmap_font_glyph(font, 0) - FONT_GLYPH_RECORDS);
    let foreground = unpack_pixel(colour, SCREEN_PIXEL_FORMAT);
    let mut blend = GlyphBlend { last: u32::MAX, background: [0; 3] };
    let (mut pen, mut caret_x, mut index) = (x, -1i32, 1i32);
    for &code in codes.iter().take_while(|&&c| c != 0) {
        let c = if code == b'|' as u16 { 0x20 } else { code };
        if c >= 0x20 {
            let glyph = bitmap_font_glyph(font, c as usize);
            let (width, bitmap) = (read_i32(glyph + GLYPH_WIDTH), read_usize(glyph + GLYPH_BITMAP));
            if bitmap != 0 && c > 0x20 && !draw_bitmap_glyph(pen, y, width, height, bitmap, colour, foreground, &mut blend) {
                return;
            }
            if index == caret.wrapping_add(1) {
                caret_x = x.max(pen - 1);
            }
            pen = pen.wrapping_add(width.wrapping_add(font_glyph_gap(font, codes.as_ptr() as usize, index)));
        }
        index += 1;
    }
    if index == caret.wrapping_add(1) {
        caret_x = pen;
    }
    if caret_x > -1 {
        covered!("sbC_2 bitmap caret");
        exe::graphics_draw_line(caret_x, y, caret_x, height + y - 1, 2, colour);
    }
}

/// The word wrap of `gui_draw_text_box`: `text` cut into the lines that fit `width` pixels in font `font`, each
/// appended to `list` (LLIST::add_tail with its terminator).
///
/// Position i runs over the text from 1. A character from 0x20, while the line has not wrapped, is appended (a "#xxxx#"
/// escape, starting before the last four bytes, whole, i jumping past it). When the line then measures more than
/// `width` (`font_text_width`), it is cut: at an escape ending at buffer index i − 1 (i > 6) the escape moves to the
/// carry; otherwise from buffer index i − 1 down to the last space before it (stopping at index 0), the part after it
/// moves to the carry and the line ends there; the line is marked wrapped (later characters are dropped until it is
/// flushed). A newline, or a wrapped line with flag 0x100, flushes the line (the carry starts the next). At the text's
/// last position a non-empty line is flushed.
/// Defect of the original: the cut is searched at the text position, not the line's; from the second line on it reads
/// past the line, over stack bytes the original never set (the copy's buffer is zero there, so the search falls back to
/// the line's last space).
pub(crate) unsafe fn wrap_text_box_lines(list: usize, text: usize, font: i16, width: i32, flags: u32) {
    let bytes = c_string_bytes(text);
    let length = bytes.len() as i32;
    let size = 0x100.max(bytes.len() * 2 + 16);
    let (mut line, mut carry) = (vec![0u8; size], vec![0u8; size]);
    let mut wrapped = false;
    let flush = |line: &[u8]| {
        let content = c_string_at(line, 0);
        exe::llist_add_tail(list, line.as_ptr() as usize, content.len() as u32 + 1);
    };
    let mut i = 1i32;
    while i <= length {
        let c = bytes[i as usize - 1];
        if c >= 0x20 && !wrapped {
            let piece = if c == b'#' && i < length - 4 && bytes[i as usize + 4] == b'#' {
                let p = bytes[i as usize..i as usize + 4].to_vec();
                i += 5;
                [&[b'#'][..], &p, &[b'#']].concat()
            } else {
                vec![c]
            };
            let end = c_string_at(&line, 0).len();
            put_c_string(&mut line, end, &piece);
            if exe::font_text_width(font as i32, line.as_ptr()) > width {
                covered!("sbC_2 text wrapped");
                // (where the carry starts, where the line ends)
                let (moved_from, line_end) = if i > 6 && byte_at(&line, i - 1) == b'#' {
                    (i - 6, i - 6) // the escape that went over
                } else {
                    let mut k = i - 1;
                    if i > 1 {
                        while byte_at(&line, k) != b' ' {
                            k -= 1;
                            if k <= 0 {
                                break;
                            }
                        }
                    }
                    (k + 1, k)
                };
                let moved = c_string_at(&line, moved_from as usize);
                put_c_string(&mut carry, 0, &moved);
                line[line_end as usize] = 0;
                wrapped = true;
            }
        }
        if bytes[i as usize - 1] == b'\n' || (flags & 0x100 != 0 && wrapped) {
            flush(&line);
            let next = c_string_at(&carry, 0);
            put_c_string(&mut line, 0, &next);
            wrapped = false;
            carry[0] = 0;
        }
        if i == length && line[0] != 0 {
            flush(&line);
        }
        i += 1;
    }
}

/// Draws a text line of the box in the engraved look (flag 0x20): the box centre's background pixel
/// (`read_back_buffer_pixel`) lightened to 166 % at (x + 1, y + 1), then darkened to 66 % at (x, y); the colour given
/// is not used.
pub(crate) unsafe fn draw_engraved_text_line(x: i32, y: i32, font: i16, line: usize, caret: i32, centre: (i32, i32)) {
    let draw: unsafe extern "C" fn(i32, i32, i32, u32, usize, i32) = core::mem::transmute(FN_GUI_DRAW_TEXT_LINE);
    let background = if read_u32(DISPLAY_OFF) != 0 { 0 } else { read_back_buffer_pixel(centre.0, centre.1) } as u32;
    draw(x + 1, y + 1, font as i32, gui_scale_colour(background, 166, 0) as u32, line, caret);
    draw(x, y, font as i32, gui_scale_colour(background, 66, 0) as u32, line, caret);
}

/// The fill of the panel (x1, y1)-(x2, y2) in `colour`: flag 2 darkens it (`gui_darken_rect`); 0x10 fills it, as an
/// ellipse with 0x10000 (`gui_draw_circle`, style 4) or a rectangle (`graphics_draw_rect`, style 4); 4 is a horizontal
/// gradient (column i of n = x2 − x1 at 100 + (−100 × i) ÷ n % of the colour, `gui_scale_colour`, a vertical line each)
/// and 8 the same downward (rows).
pub(crate) unsafe fn draw_panel_fill(x1: i32, y1: i32, x2: i32, y2: i32, flags: u32, colour: u32) {
    if flags & 2 != 0 && on(Opt::ModernLook) {
        look_glass([x1, y1, x2 + 1, y2 + 1]); // one pixel more: the cells of a list leave a line between them
    } else if flags & 2 != 0 {
        let darken: unsafe extern "C" fn(i32, i32, i32, i32) = core::mem::transmute(FN_GUI_DARKEN_RECT);
        darken(x1, y1, x2, y2);
    } else if flags & 0x10 != 0 {
        if flags & 0x10000 != 0 {
            exe::gui_draw_circle(x1, y1, x2, y2, 4, colour);
        } else {
            exe::graphics_draw_rect(x1, y1, x2, y2, 4, colour);
        }
    } else if flags & 0xc != 0 {
        covered!("sbC_2 panel gradient");
        let horizontal = flags & 4 != 0;
        let (first, last) = if horizontal { (x1, x2) } else { (y1, y2) };
        hd::without_gaps(|| for k in first..=last {
            let percent = ((k - first).wrapping_mul(-100) / (last - first)).wrapping_add(100) as u32; // sbC_2: the gradient step
            let shade = gui_scale_colour(colour, percent, 0) as u32;
            if horizontal {
                exe::graphics_draw_line(k, y1, k, y2, 2, shade);
            } else {
                exe::graphics_draw_line(x1, k, x2, k, 2, shade);
            }
        });
    }
}

/// The colour a frame line lightens: the panel's, or the dark blue interface colour when its low word is 0.
pub(crate) unsafe fn panel_frame_colour(colour: u32) -> u32 {
    if colour as u16 != 0 { colour } else { read_u16(G_GUI_COLOUR_DARK_BLUE) as u32 }
}

/// The outline of the panel: with flag 0x20 an ellipse (0x10000: `gui_draw_circle` in `extra`'s colour), a rectangle
/// (0x200: `graphics_draw_rect`), each dashed with 0x2000, or the bevel (`draw_panel_bevel`, 4 thick when the panel is
/// at least 50 × 50, its bottom above y 100 and flag 0x10 is set, otherwise 2); without 0x20, flag 0x80 underlines it
/// (a dashed line two pixels in from each side on y2, at 90 % of `panel_frame_colour`) and 0x400 draws a line from
/// (x1, y1) to (x2, y2) or, with 0x4000, across the panel, at y1 with 0x8000 or halfway down; dashed with 0x2000.
pub(crate) unsafe fn draw_panel_outline(x1: i32, y1: i32, x2: i32, y2: i32, flags: u32, colour: u32, extra: u32) {
    let style = if flags & 0x2000 != 0 { 1 } else { 2 };
    if flags & 0x20 != 0 {
        if flags & 0x10000 != 0 {
            exe::gui_draw_circle(x1, y1, x2, y2, style, extra);
        } else if flags & 0x200 != 0 {
            exe::graphics_draw_rect(x1, y1, x2, y2, style, colour);
        } else {
            let thick = x2 - x1 >= 0x32 && y2 - y1 >= 0x32 && y2 < 0x64 && flags & 0x10 != 0;
            draw_panel_bevel(x1, y1, x2, y2, flags, colour, if thick { 4 } else { 2 });
        }
    } else if flags & 0x80 != 0 {
        exe::graphics_draw_line(x1 + 2, y2, x2 - 2, y2, 1, gui_scale_colour(panel_frame_colour(colour), 90, 0) as u32);
    } else if flags & 0x400 != 0 {
        let across = if flags & 0x8000 != 0 { y1 } else { (y2 - y1) / 2 + y1 };
        let (from, to) = if flags & 0x4000 != 0 { (across, across) } else { (y1, y2) };
        exe::graphics_draw_line(x1, from, x2, to, style, colour);
    }
}

/// Shows the init's error box ("Error" and the full screen or the windowed message) and returns 0.
pub(crate) unsafe fn display_init_failed(full_screen: u32) -> u32 {
    exe::gui_show_message_box(ERROR_TITLE, if full_screen != 0 { FULL_SCREEN_FAILED } else { WINDOWED_FAILED }, 0);
    0
}

/// The style and place of the window of the windowed mode. Where the frame and the caption do not fit beside the taskbar
/// (1920 x 1080 on a screen of that size: the buttons at the foot stood behind the taskbar) the window has no frame.
unsafe fn window_place(width: i32, height: i32, style: u32) -> (u32, [i32; 4]) {
    // SM_CXFULLSCREEN and SM_CYFULLSCREEN: the room inside a maximised window
    let (room_x, room_y) = (system_metric(16), system_metric(17));
    let (screen_x, screen_y) = (read_i32(DESKTOP_WIDTH), read_i32(DESKTOP_HEIGHT));
    if width <= room_x && height + system_metric(8) <= room_y {
        let (frame_x, caption, frame_y) = (read_i32(WINDOW_FRAME_X), read_i32(WINDOW_CAPTION_Y), read_i32(WINDOW_FRAME_Y));
        let (w, h) = (2 * frame_x + width, caption + frame_y + height);
        return (style, [(screen_x - w) / 2, ((room_y + system_metric(4) - h) / 2).max(0), w, h]);
    }
    for frame in [WINDOW_FRAME_X, WINDOW_FRAME_Y, WINDOW_CAPTION_Y] {
        write_i32(frame, 0); // (the drawing starts at the window's corner)
    }
    let free = room_y + system_metric(4); // the screen without the taskbar
    let y = if height <= free { free - height } else { screen_y - height } / 2;
    (STYLE_FULL_SCREEN | 0x20000, [((screen_x - width) / 2).max(0), y.max(0), width, height])
}

/// The first init: the system cursor kept, the game's cursors loaded (resources 0x69 busy, 0x65 normal, 0x67 pointing;
/// failing, the system's wait and arrow cursors), the busy cursor shown, the window class "main" registered
/// (main_window_proc, icon 0x68), the frame metrics and the desktop size kept, the window created (full screen: a popup
/// the size of the screen; windowed: the frame around `width` × `height`, centred on the desktop), updated and shown, and
/// DirectDraw created (DirectDrawCreate through the exe's thunk 0x944c1c). False when the window or DirectDraw fails.
pub(crate) unsafe fn create_main_window(width: i32, height: i32, full_screen: u32, title: usize) -> bool {
    write_u32(DISPLAY_FIRST_INIT, 0);
    if read_usize(SAVED_SYSTEM_CURSOR) == 0 {
        write_usize(SAVED_SYSTEM_CURSOR, user32_get_cursor());
    }
    let instance = read_usize(APP_INSTANCE);
    let load_cursor: unsafe extern "system" fn(usize, usize) -> usize = core::mem::transmute(user32_import(0x9671c4));
    for (cursor, resource) in [(CURSOR_BUSY, 0x69), (CURSOR_NORMAL, 0x65), (CURSOR_POINTING, 0x67)] {
        if read_usize(cursor) == 0 {
            write_usize(cursor, load_cursor(instance, resource));
        }
    }
    for (cursor, system) in [(CURSOR_BUSY, 0x7f02), (CURSOR_POINTING, 0x7f00), (CURSOR_NORMAL, 0x7f00)] {
        if read_usize(cursor) == 0 {
            write_usize(cursor, load_cursor(0, system)); // IDC_WAIT, IDC_ARROW
        }
    }
    if read_u32(CURSOR_MODE) != 1 {
        write_u32(CURSOR_MODE, 1);
        user32_show_cursor(0);
        user32_set_cursor(read_usize(CURSOR_BUSY));
        user32_show_cursor(1);
    }
    let load_icon: unsafe extern "system" fn(usize, usize) -> usize = core::mem::transmute(user32_import(0x9671b8));
    // WNDCLASSA: style, the procedure, the two extra sizes, the instance, the icon, the cursor, the brush, the menu, the name
    let class: [usize; 10] = [0, MAIN_WINDOW_PROC, 0, 0, instance, load_icon(instance, 0x68), 0, 0, 0, MAIN_WINDOW_CLASS];
    let register_class: unsafe extern "system" fn(*const [usize; 10]) -> u16 = core::mem::transmute(user32_import(0x9671b4));
    register_class(&class);
    write_i32(WINDOW_FRAME_X, system_metric(7));
    write_i32(WINDOW_FRAME_Y, system_metric(8));
    write_i32(WINDOW_CAPTION_Y, system_metric(4) + read_i32(WINDOW_FRAME_Y));
    let get_desktop_window: unsafe extern "system" fn() -> usize = core::mem::transmute(user32_import(0x9671ac));
    let get_window_rect: unsafe extern "system" fn(usize, *mut [i32; 4]) -> i32 = core::mem::transmute(user32_import(0x9671a8));
    let mut desktop = [0i32; 4];
    get_window_rect(get_desktop_window(), &mut desktop);
    write_i32(DESKTOP_WIDTH, desktop[2]);
    write_i32(DESKTOP_HEIGHT, desktop[3]);
    let create_window: unsafe extern "system" fn(u32, usize, usize, u32, i32, i32, i32, i32, usize, usize, usize, usize) -> usize =
        core::mem::transmute(user32_import(0x9671a4));
    let window = if full_screen != 0 {
        let h = system_metric(1);
        let w = system_metric(0);
        create_window(0, MAIN_WINDOW_CLASS, title, STYLE_FULL_SCREEN, 0, 0, w, h, 0, 0, instance, 0)
    } else {
        let (style, [x, y, w, h]) = window_place(width, height, STYLE_NEW_WINDOW);
        create_window(0, MAIN_WINDOW_CLASS, title, style, x, y, w, h, 0, 0, instance, 0)
    };
    write_usize(MAIN_WINDOW, window);
    if window == 0 {
        return false;
    }
    let update_window: unsafe extern "system" fn(usize) -> i32 = core::mem::transmute(user32_import(0x9671a0));
    update_window(window);
    show_main_window(5);
    exe::at_944c1c(0, DIRECTDRAW, 0) == 0
}

/// A later init: the window hidden, DirectDraw back to the normal cooperative level, the clipper, the back buffer (when
/// separate) and the primary surface released, the window style and place set again (full screen: a popup the size of
/// the screen; windowed: the frame around `width` × `height`) and the window shown.
/// Defect of the original: the windowed place is not the first init's centring: the frame height is added instead of
/// subtracted and twice the frame width added instead of subtracted.
pub(crate) unsafe fn reset_main_window(width: i32, height: i32, full_screen: u32) {
    show_main_window(0);
    let dd = read_usize(DIRECTDRAW);
    let cooperative: unsafe extern "system" fn(usize, usize, u32) -> i32 = core::mem::transmute(directdraw_method(dd, 0x50));
    cooperative(dd, read_usize(MAIN_WINDOW), DDSCL_NORMAL);
    let clipper = read_usize(CLIPPER);
    if clipper != 0 {
        com_call0(clipper, 8);
        write_usize(CLIPPER, 0);
    }
    let (primary, back) = (read_usize(PRIMARY_SURFACE), read_usize(BACK_BUFFER));
    if primary != back && back != 0 {
        com_call0(back, 8);
    }
    if read_usize(PRIMARY_SURFACE) != 0 {
        com_call0(read_usize(PRIMARY_SURFACE), 8);
    }
    write_usize(PRIMARY_SURFACE, 0);
    write_usize(BACK_BUFFER, 0);
    let set_window_long: unsafe extern "system" fn(usize, i32, u32) -> i32 = core::mem::transmute(user32_import(0x9671ec));
    let move_window: unsafe extern "system" fn(usize, i32, i32, i32, i32, i32) -> i32 = core::mem::transmute(user32_import(0x9671e8));
    let window = read_usize(MAIN_WINDOW);
    if full_screen != 0 {
        set_window_long(window, -16, STYLE_FULL_SCREEN);
        let h = system_metric(1);
        let w = system_metric(0);
        move_window(read_usize(MAIN_WINDOW), 0, 0, w, h, 0);
    } else {
        covered!("sbC_4 window set again");
        write_i32(WINDOW_FRAME_X, system_metric(7));
        write_i32(WINDOW_FRAME_Y, system_metric(8));
        write_i32(WINDOW_CAPTION_Y, system_metric(4) + read_i32(WINDOW_FRAME_Y));
        let (style, [x, y, w, h]) = window_place(width, height, STYLE_WINDOW);
        set_window_long(window, -16, style);
        move_window(read_usize(MAIN_WINDOW), x, y, w, h, 0);
    }
    show_main_window(5);
}

/// The DirectDraw part of the init: the cooperative level and the 16-bit display mode (full screen: exclusive, at
/// `width` × `height`; windowed: normal, at the desktop's size), the primary surface, with flag 2 a separate back buffer
/// in system memory (otherwise the primary itself), the screen size and flags kept, the primary's pixel format copied
/// to `SCREEN_PIXEL_FORMAT` and, windowed, a clipper on the window (once). False at the first failure.
pub(crate) unsafe fn create_display_surfaces(width: i32, height: i32, flags: u32, full_screen: u32) -> bool {
    let window = read_usize(MAIN_WINDOW);
    let dd = read_usize(DIRECTDRAW);
    let cooperative: unsafe extern "system" fn(usize, usize, u32) -> i32 = core::mem::transmute(directdraw_method(dd, 0x50));
    let display_mode = |w: i32, h: i32| {
        let dd = read_usize(DIRECTDRAW);
        let set: unsafe extern "system" fn(usize, i32, i32, u32) -> i32 = core::mem::transmute(directdraw_method(dd, 0x54));
        set(dd, w, h, 16)
    };
    let mode_set = if full_screen != 0 {
        cooperative(dd, window, DDSCL_FULL_SCREEN) == 0 && display_mode(width, height) == 0
    } else {
        cooperative(dd, window, DDSCL_NORMAL) == 0 && display_mode(read_i32(DESKTOP_WIDTH), read_i32(DESKTOP_HEIGHT)) == 0
    };
    if !mode_set {
        return false;
    }
    // DDSURFACEDESC: +0 the size, +4 the flags, +8 the height, +0xc the width, +0x48 the pixel format, +0x68 the caps
    let mut desc = [0u8; SURFACE_DESC_SIZE];
    let d = desc.as_mut_ptr() as usize;
    let create_surface = |target: usize| {
        let dd = read_usize(DIRECTDRAW);
        let create: unsafe extern "system" fn(usize, usize, usize, usize) -> i32 = core::mem::transmute(directdraw_method(dd, 0x18));
        create(dd, d, target, 0)
    };
    write_u32(d, SURFACE_DESC_SIZE as u32);
    write_u32(d + 4, 1); // DDSD_CAPS
    write_u32(d + dd_surface_desc::CAPS, 0x200); // DDSCAPS_PRIMARYSURFACE
    if create_surface(PRIMARY_SURFACE) != 0 {
        return false;
    }
    if flags & 2 != 0 {
        write_u32(d + 4, 7); // DDSD_CAPS | DDSD_HEIGHT | DDSD_WIDTH
        write_u32(d + dd_surface_desc::CAPS, 0x840); // DDSCAPS_OFFSCREENPLAIN | DDSCAPS_SYSTEMMEMORY
        write_i32(d + 8, height);
        write_i32(d + dd_surface_desc::WIDTH, width);
        if create_surface(BACK_BUFFER) != 0 {
            return false;
        }
    } else {
        write_usize(BACK_BUFFER, read_usize(PRIMARY_SURFACE));
    }
    write_i32(SCREEN_WIDTH, width);
    write_u32(DISPLAY_INIT_FLAGS, flags);
    write_i32(SCREEN_HEIGHT, height);
    let primary = read_usize(PRIMARY_SURFACE);
    let get_desc: unsafe extern "system" fn(usize, usize) -> i32 = core::mem::transmute(directdraw_method(primary, 0x58));
    if get_desc(primary, d) != 0 {
        return false;
    }
    core::ptr::copy_nonoverlapping((d + dd_surface_desc::PIXEL_FORMAT) as *const u8, SCREEN_PIXEL_FORMAT as *mut u8, 0x20);
    if full_screen == 0 && read_usize(CLIPPER) == 0 {
        covered!("sbC_4 clipper");
        let create_clipper: unsafe extern "system" fn(usize, u32, usize, usize) -> i32 = core::mem::transmute(directdraw_method(dd, 0x10));
        if create_clipper(read_usize(DIRECTDRAW), 0, CLIPPER, 0) != 0 {
            return false;
        }
        let clipper = read_usize(CLIPPER);
        let set_window: unsafe extern "system" fn(usize, u32, usize) -> i32 = core::mem::transmute(directdraw_method(clipper, 0x20));
        if set_window(clipper, 0, read_usize(MAIN_WINDOW)) != 0 {
            return false;
        }
        let primary = read_usize(PRIMARY_SURFACE);
        let set_clipper: unsafe extern "system" fn(usize, usize) -> i32 = core::mem::transmute(directdraw_method(primary, 0x70));
        if set_clipper(primary, read_usize(CLIPPER)) != 0 {
            return false;
        }
    }
    true
}

/// The byte at `k` of a zero-filled line buffer (0 past its end).
pub(crate) fn byte_at(buffer: &[u8], k: i32) -> u8 {
    if k < 0 { 0 } else { buffer.get(k as usize).copied().unwrap_or(0) }
}

/// The C string at `from` in a line buffer, without its terminator.
pub(crate) fn c_string_at(buffer: &[u8], from: usize) -> Vec<u8> {
    buffer[from.min(buffer.len())..].iter().copied().take_while(|&c| c != 0).collect()
}

/// Copies `text` and its terminator into the line buffer at `at`.
pub(crate) fn put_c_string(buffer: &mut [u8], at: usize, text: &[u8]) {
    buffer[at..at + text.len()].copy_from_slice(text);
    buffer[at + text.len()] = 0;
}

/// The bevel of the panel (x1, y1)-(x2, y2): `thickness` nested rectangles from the inside out, ring i with its top
/// and left lines in the light shade (`panel_frame_colour` at 100 + q %) and its bottom and right lines in the dark one
/// (the panel's own colour at 100 − q %), q = 66 × (i + 1) ÷ thickness; flag 0x40 swaps the two (pressed).
pub(crate) unsafe fn draw_panel_bevel(x1: i32, y1: i32, x2: i32, y2: i32, flags: u32, colour: u32, thickness: i32) {
    for i in 0..thickness {
        let q = 66 * (i + 1) / thickness;
        let mut light = gui_scale_colour(panel_frame_colour(colour), (q + 100) as u32, 0) as u32;
        let mut dark = gui_scale_colour(colour, (100 - q) as u32, 0) as u32;
        if flags & 0x40 != 0 {
            core::mem::swap(&mut light, &mut dark);
        }
        let (top, left) = (y1 + thickness - 1 - i, x1 + thickness - 1 - i);
        let (bottom, right) = (y2 - thickness + 1 + i, x2 - thickness + 1 + i);
        hd::without_gaps(|| {
            exe::graphics_draw_line(left, top, right, top, 2, light);
            exe::graphics_draw_line(left, top, left, bottom, 2, light);
            exe::graphics_draw_line(right, bottom, left + 1, bottom, 2, dark);
            exe::graphics_draw_line(right, bottom, right, top + 1, 2, dark);
        });
    }
}

/// A user32 function through the exe's import table (so the DLL's own IAT hooks still see it).
pub(crate) unsafe fn user32_import(slot: usize) -> usize {
    read_usize(slot)
}

/// GetSystemMetrics (through the import table).
pub(crate) unsafe fn system_metric(index: i32) -> i32 {
    let f: unsafe extern "system" fn(i32) -> i32 = core::mem::transmute(user32_import(0x9671b0));
    f(index)
}

/// ShowWindow (through the import table) on the game window.
pub(crate) unsafe fn show_main_window(command: i32) {
    let f: unsafe extern "system" fn(usize, i32) -> i32 = core::mem::transmute(user32_import(0x967204));
    f(read_usize(MAIN_WINDOW), command);
}

/// The method at `slot` of the COM object `object`.
pub(crate) unsafe fn directdraw_method(object: usize, slot: usize) -> usize {
    read_usize(read_usize(object) + slot)
}

/// The vtables the national-team tournament destructors write back.
pub(crate) const GOLDCUP_VTABLE: usize = 0x96b400;

/// The DirectDraw object (IDirectDraw).
pub(crate) const DIRECTDRAW: usize = 0xae3194;

/// The primary surface (IDirectDrawSurface).
pub(crate) const PRIMARY_SURFACE: usize = 0xae31a4;

/// The back buffer surface (the primary itself when there is no flipping chain).
pub(crate) const BACK_BUFFER: usize = 0xaebde4;

/// The clipper attached to the primary surface (windowed mode).
pub(crate) const CLIPPER: usize = 0xaebe2c;

/// Nonzero when the display runs full screen.
pub(crate) const FULL_SCREEN: usize = 0xae319c;

/// The screen width and height in pixels.
pub(crate) const SCREEN_WIDTH: usize = 0xaebe08;

pub(crate) const SCREEN_HEIGHT: usize = 0xaebdd0;

/// The main window handle.
pub(crate) const MAIN_WINDOW: usize = 0xb67a2c;

/// Nonzero when the screen flip hides and redraws the mouse cursor around each update.
pub(crate) const SOFTWARE_CURSOR: usize = 0xaebe14;

/// The current cursor mode (0 normal, 1 busy, 2 pointing [inference]) and the three cursors.
pub(crate) const CURSOR_MODE: usize = 0x9cd804;

pub(crate) const CURSOR_NORMAL: usize = 0xaebe24;

pub(crate) const CURSOR_BUSY: usize = 0xaebe1c;

pub(crate) const CURSOR_POINTING: usize = 0xaebe20;

/// The system cursor in use before the game's cursors were set (put back at shutdown).
pub(crate) const SAVED_SYSTEM_CURSOR: usize = 0xaebe18;

pub(crate) const FONT_GLYPH_BITMAP: usize = 8;

/// Nonzero when every screen update is turned to grey first (the paused or background look).
pub(crate) const GREYSCALE_UPDATES: usize = 0xaebe28;

/// Set to 1 by each screen flip.
pub(crate) const SCREEN_UPDATED: usize = 0xaebe10;

/// The window frame width and the caption plus frame height (GetSystemMetrics at the display init).
pub(crate) const WINDOW_FRAME_X: usize = 0xae3180;

pub(crate) const WINDOW_CAPTION_Y: usize = 0xae3144;

/// The glyph counter of a T2K line draw, the glyph index of the caret and the x of the caret's glyph.
pub(crate) const CARET_GLYPH_COUNTER: usize = 0xae3178;

pub(crate) const CARET_GLYPH_INDEX: usize = 0xaebde0;

pub(crate) const CARET_X: usize = 0xae3188;

/// The DirectDraw surface description's size and the offsets read from it (DDSURFACEDESC).
pub(crate) const SURFACE_DESC_SIZE: usize = 0x6c;

pub(crate) const SURFACE_DESC_PITCH: usize = 0x10;

pub(crate) const SURFACE_DESC_SURFACE: usize = 0x24;

/// The line heights of the built-in fonts 0 to 7.
pub(crate) const BUILT_IN_FONT_HEIGHTS: [u32; 8] = [0xf, 0xf, 0x12, 0x15, 0x18, 0x1b, 0x27, 0x2d];

/// The interface colours with fixed 565/555 values (`INTERFACE_COLOURS_FIXED`: the address, the 565 value, the 555
/// value) and those packed from red, green and blue (`INTERFACE_COLOURS_RGB`), in the order the original sets them.
pub(crate) const INTERFACE_COLOURS_FIXED: [(usize, u16, u16); 9] = [
    (G_GUI_COLOUR_BLACK, 0, 0), (0xae31a2, 0xffff, 0x7fff), (G_GUI_COLOUR_PALE_GREY, 0xe71c, 0x739c), (G_GUI_COLOUR_RED, 0xf800, 0x7c00),
    (0xaebdcc, 0x8000, 0x4000), (0xaebdd4, 0xfc00, 0x7e00), (0xae3190, 0x8200, 0x4100), (G_GUI_COLOUR_YELLOW, 0xffe0, 0x7fe0),
    (0xaebdee, 0xfff0, 0x7ff0),
];

/// The 60 % shade of every 16-bit colour (u16 × 0x10000), built on the first `gui_darken_rect`; its last word stays 0
/// until then.
pub(crate) const DARKEN_TABLE: usize = 0xaebe30;

/// The "rb" mode string of fopen.
pub(crate) const FOPEN_READ_BINARY: usize = 0x98f928;

/// An image header (`gui_save_screen_image`, `gui_load_rgn_picture`): +0 the width, +4 the height, +8 the pixel bytes,
/// +0xc the pixels, +0x10 the pixel format (0x20 bytes, the DDPIXELFORMAT; its green mask at +0x24).
pub(crate) const IMAGE_HEADER_SIZE: usize = 0x30;

pub(crate) const IMAGE_GREEN_MASK: usize = 0x24;

/// The glyph records of a bitmap font slot (`FONT_TABLE`): character c at +`FONT_GLYPH_RECORDS` + c × `FONT_GLYPH_SIZE`,
/// four dwords read from the file (+0 the width in pixels, +4 the bytes of a bitmap row, +8 and +0xc the bearings that
/// `font_glyph_gap` reads [inference]) and +0x10 the bitmap (4 bits per pixel, rows of whole bytes). The slot's +0 is
/// the font's height. (`FONT_GLYPHS` of the shutdown points at +8 of the same records.)
pub(crate) const FONT_GLYPH_RECORDS: usize = 4;

pub(crate) const GLYPH_WIDTH: usize = 0;

pub(crate) const GLYPH_ROW_BYTES: usize = 4;

pub(crate) const GLYPH_BITMAP: usize = 0x10;

/// The T2K font object and the point size of each built-in font 0 to 7 (font mode not −1).
pub(crate) const T2K_FONT_SIZES: [(usize, u32); 8] =
    [(0xaebdf4, 9), (0xaebdf8, 9), (0xaebdf8, 0xa), (0xaebdfc, 0xe), (0xaebdfc, 0x10), (0xaebdfc, 0x12), (0xaebe00, 0x14), (0xaebe00, 0x16)];

/// The accented characters of the two Trade fonts (slots 6 and 7) and the glyph each is copied from.
pub(crate) const TRADE_FONT_COPIES: [(usize, usize); 14] = [
    (0x82, 0x2c), (0x84, 0x20), (0x85, 0x20), (0x86, 0x20), (0x87, 0x20), (0x8b, 0x20), (0x8c, 0xc6), (0x9b, 0x20),
    (0x9c, 0xe6), (0xa0, 0x9f), (0xd0, 0x44), (0xde, 0x54), (0xf0, 0x64), (0xfe, 0x74),
];

/// `gui_draw_text_line` (cdecl) and `gui_darken_rect` (cdecl), called by the exe's address as the original does.
pub(crate) const FN_GUI_DRAW_TEXT_LINE: usize = 0x5e5160;

pub(crate) const FN_GUI_DARKEN_RECT: usize = 0x5e42e0;

/// The y offset and the flags FONT::draw_text gets for each built-in font 0 to 7 (0x200: the bar '|' drawn as a space).
pub(crate) const T2K_LINE_PLACEMENT: [(i32, u32); 8] = [(3, 0x200), (3, 0x200), (4, 0x200), (4, 0x200), (4, 0x200), (4, 0x200), (9, 0x280), (0xb, 0x280)];

/// The target FONT::draw_text writes to: the first pixel, the pitch in pixels, the width and the height.
#[repr(C)]
pub(crate) struct T2kTarget {
    pub(crate) pixels: usize,
    pub(crate) pitch: i32,
    pub(crate) width: i16,
    pub(crate) height: i16,
}

/// The background of the last blended pixel of a bitmap text line, and the colour that blend produced.
pub(crate) struct GlyphBlend {
    pub(crate) last: u32,
    pub(crate) background: [u8; 3],
}

impl GlyphBlend {
    /// Mixes `foreground` over the pixel `pixel` with coverage `alpha` (1 to 14 of 15), channel by channel, and packs it
    /// (0 when the display is off). The background is unpacked again only when the pixel differs from the colour the
    /// previous mix produced (the original's cache keys on that result, not on the previous background).
    pub(crate) unsafe fn mix(&mut self, pixel: u16, foreground: [u8; 3], alpha: u8) -> u16 {
        let off = read_u32(DISPLAY_OFF) != 0;
        if pixel as u32 != self.last && !off {
            self.background = unpack_pixel(pixel as u32, SCREEN_PIXEL_FORMAT);
        }
        let (a, b) = (alpha as i32, 15 - alpha as i32);
        let channel = |k: usize| ((foreground[k] as i32 * a + self.background[k] as i32 * b) / 15) as u8;
        let result = if off { 0 } else { pack_pixel(channel(0), channel(1), channel(2), SCREEN_PIXEL_FORMAT) };
        self.last = result as u32;
        result
    }
}

/// The screen pitch `circle_plot_points` assumes in the 800 × 600 exe (its `lea`s make 800; the 1920 × 1080 exe has an
/// immediate instead).
pub(crate) const CIRCLE_SCREEN_WIDTH: i32 = 800;

/// A row span of a filled circle: the leftmost and rightmost x plotted on the row.
pub(crate) const SPAN_SIZE: usize = 8;

/// Nonzero until the first display init has created the window and DirectDraw.
pub(crate) const DISPLAY_FIRST_INIT: usize = 0x9cd808;

/// The application instance handle (WinMain's).
pub(crate) const APP_INSTANCE: usize = 0xb67a18;

/// The window frame height (GetSystemMetrics SM_CYDLGFRAME) and the desktop's size (its window rectangle).
pub(crate) const WINDOW_FRAME_Y: usize = 0xae318c;

pub(crate) const DESKTOP_WIDTH: usize = 0xaebdd8;

pub(crate) const DESKTOP_HEIGHT: usize = 0xae3198;

/// The flags of the last display init (bit 1: a separate back buffer).
pub(crate) const DISPLAY_INIT_FLAGS: usize = 0xae314c;

/// The game window's class name ("main"), its procedure (main_window_proc) and the "Error" title.
pub(crate) const MAIN_WINDOW_CLASS: usize = 0x9cd9b4;

pub(crate) const MAIN_WINDOW_PROC: usize = 0x68d630;

pub(crate) const ERROR_TITLE: usize = 0x9870e0;

/// "Unable to initialise the graphics in full screen mode - ..." and "... in windowed mode - ...", and "Unable to load
/// the fonts".
pub(crate) const FULL_SCREEN_FAILED: usize = 0x9cd8f0;

pub(crate) const WINDOWED_FAILED: usize = 0x9cd828;

pub(crate) const FONTS_FAILED: usize = 0x9cd80c;

/// The window styles: WS_POPUP | WS_SYSMENU (full screen), WS_SYSMENU | WS_MINIMIZEBOX (a new window) and WS_CAPTION |
/// WS_SYSMENU | WS_MINIMIZEBOX (a window set again).
pub(crate) const STYLE_FULL_SCREEN: u32 = 0x80080000;

pub(crate) const STYLE_NEW_WINDOW: u32 = 0xa0000;

pub(crate) const STYLE_WINDOW: u32 = 0xca0000;

/// The DirectDraw cooperative levels: DDSCL_NORMAL and DDSCL_EXCLUSIVE | DDSCL_FULLSCREEN | DDSCL_ALLOWREBOOT.
pub(crate) const DDSCL_NORMAL: u32 = 8;

pub(crate) const DDSCL_FULL_SCREEN: u32 = 0x13;

/// Nonzero while there is no usable screen (set at the start of the display init, cleared at its end).
pub(crate) const DISPLAY_OFF: usize = 0xaebe0c;

/// The bitmap font table: font k at `FONT_TABLE + k × FONT_SLOT_SIZE` (the seven loaded fonts in slots 1 to 7); the
/// glyph of character c at +`FONT_GLYPHS` + c × `FONT_GLYPH_SIZE` (+0 its width, +8 its bitmap pointer).
pub(crate) const FONT_TABLE: usize = 0xae1dac;

/// The pixel format of the screen (a copy of the primary surface's DDPIXELFORMAT, 0x20 bytes): +0x10 the red mask,
/// +0x14 the green mask (0x7e0 for 565), +0x18 the blue mask.
pub(crate) const SCREEN_PIXEL_FORMAT: usize = 0xae3158;

pub(crate) const INTERFACE_COLOURS_RGB: [(usize, u8, u8, u8); 16] = [
    (0xae31aa, 0, 0x80, 0), (0xae3150, 0, 0x40, 0), (0xae3152, 0, 0xff, 0xff), (0xaebde8, 0x80, 0xff, 0xff),
    (G_GUI_COLOUR_BLUE, 0, 0, 0xff), (0xaebdde, 0, 0x80, 0xff), (G_GUI_COLOUR_DARK_BLUE, 0, 0, 0x80), (0xaebdd6, 0, 0, 0x60),
    (0xae3148, 0x80, 0, 0x80), (0xae3192, 0x40, 0, 0x40), (0xae31a0, 0x80, 0x40, 0x40), (G_GUI_COLOUR_GREY, 0x80, 0x80, 0x80),
    (0xaebddc, 0xe0, 0xe0, 0xe0), (0xae3154, 0xc0, 0xc0, 0xc0), (0xae317c, 0x40, 0x40, 0x40), (0xae3140, 0, 0x80, 0x80),
]; // cx07_13: the packed interface colours

pub(crate) const FONT_SLOT_SIZE: usize = 0x1404;

pub(crate) const FONT_GLYPHS: usize = 0xc;

pub(crate) const FONT_GLYPH_SIZE: usize = 0x14;

/// Shows the game's own message box with `title` and `text` and waits for OK (a click released on it, or Enter); with
/// `allow_exit` a Quit button ends the game.
///
/// Before the game runs, or with the display off, it is a Windows box instead (MessageBoxA on the game window, its
/// result returned). While another game box is open it returns 1 at once. Otherwise (`MessageBoxLayout`) the screen
/// under the box is saved and the cursor mode kept; then, until it closes: the box drawn when needed
/// (`draw_message_box`), the messages pumped, the pointing cursor over a button and the normal one elsewhere, a button
/// pressed by the left button over it and released (outside: back up; on Quit: game_fatal_cleanup and exit(−1)), Enter
/// closes it too (except in the pass where the Quit button went down or back up), and the box is drawn again when
/// something else updated the screen.
/// On closing the cursor mode is put back, the screen under the box restored and flipped, and the saved image freed.
/// Returns 0 then (the original leaves an undefined value; nobody reads it).
/// Original: `gui_show_message_box` (0x5e8290, goldcup.cpp, cdecl; its width cap and screen width read from the exe's
/// immediates).
pub(crate) unsafe extern "C" fn gui_show_message_box(title: usize, text: usize, allow_exit: u32) -> u32 {
    if read_u32(GAME_RUNNING) == 0 || read_u32(DISPLAY_OFF) != 0 {
        let message_box: unsafe extern "system" fn(usize, usize, usize, u32) -> i32 = core::mem::transmute(read_usize(0x9671d4)); // MessageBoxA
        return message_box(read_usize(MAIN_WINDOW), text, title, 0) as u32;
    }
    if read_u32(MESSAGE_BOX_OPEN) != 0 {
        return 1;
    }
    write_u32(MESSAGE_BOX_OPEN, 1);
    let allow_exit = allow_exit != 0;
    let layout = MessageBoxLayout::new(text, allow_exit);
    let saved = exe::gui_save_screen_image(layout.left, BOX_TOP, layout.right, BOX_BOTTOM, 0usize);
    let saved_cursor_mode = read_u32(CURSOR_MODE);
    let (mut redraw, mut ok_pressed, mut quit_pressed) = (true, false, false);
    loop {
        if redraw {
            draw_message_box(&layout, title, text, allow_exit, ok_pressed, quit_pressed);
            redraw = false;
        }
        exe::pump_messages();
        let over = |b: [i32; 4]| point_in(b, read_i32(DISPLAY_MOUSE_X), read_i32(DISPLAY_MOUSE_Y));
        let over_a_button = over(layout.ok()) || (allow_exit && over(layout.quit));
        switch_cursor_mode(if over_a_button { 2 } else { 0 });
        let down = read_u32(G_MOUSE_LEFT_BUTTON_DOWN) != 0;
        if !ok_pressed {
            if down && over(layout.ok()) {
                ok_pressed = true;
                redraw = true;
            }
        } else if !down {
            if over(layout.ok()) {
                break;
            }
            ok_pressed = false;
            redraw = true;
        }
        let mut quit_changed = false;
        if allow_exit {
            if !quit_pressed {
                if down && over(layout.quit) {
                    quit_pressed = true;
                    redraw = true;
                    quit_changed = true;
                }
            } else if !down {
                if over(layout.quit) {
                    covered!("sbC_5 quit");
                    exe::game_fatal_cleanup();
                    exe::shared_noop_ret0_5a8f60();
                    exe::crt_exit(-1);
                }
                quit_pressed = false;
                redraw = true;
                quit_changed = true;
            }
        }
        if !quit_changed && read_u32(DISPLAY_KEY_CODE) == KEY_ENTER {
            write_u32(DISPLAY_KEY_CODE, 0);
            break;
        }
        if read_u32(SCREEN_UPDATED) != 0 {
            redraw = true;
        }
    }
    covered!("sbC_5 box closed");
    switch_cursor_mode(saved_cursor_mode);
    exe::gui_restore_screen_image(layout.left, BOX_TOP, saved);
    exe::graphics_flip_rect(layout.left as u32, BOX_TOP as u32, layout.right as u32, BOX_BOTTOM as u32);
    gui_free_image(saved);
    write_u32(MESSAGE_BOX_OPEN, 0);
    0
}

/// Comparer: only the original (it waits for the player's click).
pub(crate) unsafe extern "C" fn compare_gui_show_message_box(title: usize, text: usize, allow_exit: u32) -> u32 {
    original_fn::<unsafe extern "C" fn(usize, usize, u32) -> u32>(IDX_GUI_SHOW_MESSAGE_BOX)(title, text, allow_exit)
}

/// (x, y) lies in the box `b` (edges included).
pub(crate) fn point_in(b: [i32; 4], x: i32, y: i32) -> bool {
    x >= b[0] && y >= b[1] && x <= b[2] && y <= b[3]
}

/// Draws the whole box: the grey panel, the dark blue title band with the title, the text (word-wrapped), the OK button
/// and, with `allow_exit`, the Quit button (their labels through the language library), then flips it to the screen and
/// clears the screen-updated mark.
pub(crate) unsafe fn draw_message_box(layout: &MessageBoxLayout, title: usize, text: usize, allow_exit: bool, ok_pressed: bool, quit_pressed: bool) {
    let (left, right) = (layout.left, layout.right);
    let pale_grey = read_u16(G_GUI_COLOUR_PALE_GREY) as u32;
    exe::gui_draw_panel(left, BOX_TOP, right, BOX_BOTTOM, 0x30, read_u16(G_GUI_COLOUR_GREY) as u32, 0);
    exe::gui_draw_panel(left + 2, 0xf4, right - 2, 0x108, 0x210, read_u16(G_GUI_COLOUR_DARK_BLUE) as u32, 0);
    exe::gui_draw_text_box(left + 10, 0xf4, right - 10, 0x108, 9, 1, pale_grey, title, -1);
    exe::gui_draw_text_box(left + 12, 0x10a, right - 12, 0x13b, 0x10c, 1, pale_grey, text, -1);
    let format: unsafe extern "C" fn(usize, usize, ...) -> usize = core::mem::transmute(FN_LANGLIB_SPRINTF);
    let mut label = [0u8; 0x100];
    let label_at = label.as_mut_ptr() as usize;
    format(label_at, OK_TEXT);
    draw_message_box_button(layout.ok(), ok_pressed, label_at);
    if allow_exit {
        format(label_at, QUIT_TEXT, EMPTY_STRING);
        draw_message_box_button(layout.quit, quit_pressed, label_at);
    }
    exe::graphics_flip_rect(left as u32, BOX_TOP as u32, right as u32, BOX_BOTTOM as u32);
    write_u32(SCREEN_UPDATED, 0);
}

/// Sets the cursor of `mode` when the cursor mode is another one (hidden and shown around it).
pub(crate) unsafe fn switch_cursor_mode(mode: u32) {
    if read_u32(CURSOR_MODE) == mode {
        return;
    }
    user32_show_cursor(0);
    write_u32(CURSOR_MODE, mode);
    if let Some(cursor) = cursor_of_mode(mode) {
        user32_set_cursor(cursor);
    }
    user32_show_cursor(1);
}

/// Draws a button of the box: pressed, a sunken panel (flags 0x70) with its label two pixels down and right; otherwise
/// a raised panel (0x30) with the label centred on it (font 1, pale grey).
pub(crate) unsafe fn draw_message_box_button(b: [i32; 4], pressed: bool, label: usize) {
    let grey = read_u16(G_GUI_COLOUR_GREY) as u32;
    let pale_grey = read_u16(G_GUI_COLOUR_PALE_GREY) as u32;
    let (flags, shift) = if pressed { (0x70, 2) } else { (0x30, 0) };
    exe::gui_draw_panel(b[0], b[1], b[2], b[3], flags, grey, 0);
    exe::gui_draw_text_box(b[0] + shift, b[1] + shift, b[2] + shift, b[3] + shift, 0xc, 1, pale_grey, label, -1);
}

/// Nonzero while the game runs (WinMain's loop).
pub(crate) const GAME_RUNNING: usize = 0xb67a30;

/// Nonzero while a game message box is open (a box asked meanwhile returns at once).
pub(crate) const MESSAGE_BOX_OPEN: usize = 0xb0be30;

/// The box's fixed rows: the box from y 242 to 357, the title band to 264, the text from 266 to 315, the buttons from
/// 318 to 342; a button is 74 pixels wide.
pub(crate) const BOX_TOP: i32 = 0xf2;

pub(crate) const BOX_BOTTOM: i32 = 0x165;

/// "Ok" and "Quit <%s - COMMENT - Option to quit the game>", formatted by the language library (the %s with
/// `EMPTY_STRING`).
pub(crate) const OK_TEXT: usize = 0x990f7c;

pub(crate) const QUIT_TEXT: usize = 0x9cda80;

/// The key code of Enter (`DISPLAY_KEY_CODE`).
pub(crate) const KEY_ENTER: u32 = 0xd;

/// Where the box goes: its left and right edges, the OK button's left edge and the Quit button's box (all −1 without
/// it).
pub(crate) struct MessageBoxLayout {
    pub(crate) left: i32,
    pub(crate) right: i32,
    pub(crate) ok_left: i32,
    pub(crate) quit: [i32; 4],
}

impl MessageBoxLayout {
    /// The box is the text's width in font 1 plus 24, between 200 and the exe's cap, centred on the exe's screen width;
    /// the OK button centred, or OK and Quit side by side (85 pixels apart) centred with `allow_exit`.
    pub(crate) unsafe fn new(text: usize, allow_exit: bool) -> Self {
        let width = exe::font_text_width(1i32, text as *const u8) + 0x18;
        let width = if width <= 0xc8 {
            0xc8
        } else if width >= exe_immediate(BOX_WIDTH_CAP_COMPARED as *const i32) {
            exe_immediate(BOX_WIDTH_CAP as *const i32)
        } else {
            width
        };
        let left = (exe_immediate(BOX_SCREEN_WIDTH as *const i32) - width) / 2;
        let right = left + width - 1;
        if allow_exit {
            let ok_left = (width - 0x8c) / 2 + left;
            MessageBoxLayout { left, right, ok_left, quit: [ok_left + 0x55, BUTTON_TOP, ok_left + 0x55 + BUTTON_WIDTH, BUTTON_BOTTOM] }
        } else {
            MessageBoxLayout { left, right, ok_left: (width - 0x4b) / 2 + left, quit: [-1; 4] }
        }
    }

    pub(crate) fn ok(&self) -> [i32; 4] {
        [self.ok_left, BUTTON_TOP, self.ok_left + BUTTON_WIDTH, BUTTON_BOTTOM]
    }
}

pub(crate) const BUTTON_TOP: i32 = 0x13e;

pub(crate) const BUTTON_BOTTOM: i32 = 0x156;

pub(crate) const BUTTON_WIDTH: i32 = 0x4a;

/// The immediates of the box's width cap and the screen width it is centred on (600 and 800 in cm0102.exe, 1080 and
/// 1920 in the 1080 exe built by resolucao.py): read from the running exe's code.
pub(crate) const BOX_WIDTH_CAP_COMPARED: usize = 0x5e82f5;

pub(crate) const BOX_WIDTH_CAP: usize = 0x5e8305;

pub(crate) const BOX_SCREEN_WIDTH: usize = 0x5e830a;
