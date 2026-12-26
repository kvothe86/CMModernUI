use super::*;

/// Returns the competition (107-byte records) indexed by +4 of the person's 110-byte record in the national-teams table
/// ([this+4]); 0 without a person or with a negative index.
pub(crate) unsafe extern "thiscall" fn person_competition(this: usize, person: usize) -> usize {
    if person == 0 {
        return 0;
    }
    let reg = read_usize(this + 4).wrapping_add((read_i32(person) as usize).wrapping_mul(110));
    let i = read_i32(reg + 4);
    if i < 0 {
        return 0;
    }
    read_usize(G_CLUB_COMP_TABLE).wrapping_add((i as usize).wrapping_mul(107))
}

/// Byte o of the national-team block (class 0/1/2 by flag and second team via `exe::club_is_national_team`) of the club's nation in
/// [this+4] records (110 bytes each).
pub(crate) unsafe fn national_block_byte(this: usize, club: Club, flag: u32, o: usize) -> u8 {
    let class: usize = if exe::club_is_national_team(club) == 0 {
        if flag == 0 { 0 } else { 1 }
    } else if flag == 0 {
        2
    } else {
        1
    };
    exe::club_is_national_team(club);
    let nation = read_i32(club.nation().addr());
    read_u8(read_usize(this + 4).wrapping_add((nation as usize).wrapping_mul(110)).wrapping_add(class * 20 + o))
}

/// Returns byte +0x42 of the national-team block of the club's nation (class by `flag` and second team).
pub(crate) unsafe extern "thiscall" fn national_side_byte_42(this: usize, club: usize, flag: u32) -> u8 {
    national_block_byte(this, Club(club), flag, 0x42)
}

/// Returns byte +0x43 of the national-team block for the club's nation and class (see national_block_byte).
pub(crate) unsafe extern "thiscall" fn national_side_byte_43(this: usize, club: usize, flag: u32) -> u8 {
    national_block_byte(this, Club(club), flag, 0x43)
}

/// Returns 1 if the club is a national team (`exe::database_is_national_team`) or one of the two MLS All-Stars clubs (East/West), else 0.
pub(crate) unsafe extern "stdcall" fn national_or_special(club: usize) -> u32 {
    if exe::database_is_national_team(club) != 0 {
        return 1;
    }
    let id = read_u32(club);
    (id == read_u32(G_KEY_CLUB_MLS_ALL_STARS_EAST) || id == read_u32(G_KEY_CLUB_MLS_ALL_STARS_WEST)) as u32
}

/// Tells whether person `pessoa` dislikes the main national team of his nation (+0x1a). Returns 1/0.
pub(crate) unsafe extern "stdcall" fn dislikes_national_side(person: usize) -> u32 {
    let person = Staff(person);
    let s = exe::database_get_national_team(person.nation());
    (exe::staff_dislikes_club(person, s) != 0) as u32
}

/// Copies the date and the byte +8 from `origem` into this record. Returns `this`.
pub(crate) unsafe extern "thiscall" fn copy_date_and_mark(this: usize, source: usize) -> usize {
    let mut tmp = [0u8; 8];
    exe::date_operator_3d(this, tmp.as_mut_ptr() as usize, source);
    write_u8(this + 8, read_u8(source + 8));
    this
}

/// Address of block k (20 bytes) of the person's 110-byte record in [this+4].
pub(crate) unsafe fn person_block(this: usize, person: usize, k: i8) -> usize {
    read_usize(this + national_teams_fields::NATION_RECORDS)
        .wrapping_add((read_i32(person) as usize).wrapping_mul(110))
        .wrapping_add((k as isize * 20) as usize)
}

/// Sets byte +0x44 of block `k` of the person's national-teams record to 1.
pub(crate) unsafe extern "thiscall" fn set_person_44(this: usize, person: usize, k: i8) {
    write_u8(person_block(this, person, k) + national_squad_record::SQUAD_SELECTED, 1);
}

/// Returns signed byte +0x44 of block `k` (20 bytes) of person `pessoa`'s 110-byte record in [this+4].
pub(crate) unsafe extern "thiscall" fn person_byte_44(this: usize, person: usize, k: i8) -> i32 {
    read_i8(person_block(this, person, k) + national_squad_record::SQUAD_SELECTED) as i32
}

/// Returns the address of field +0x3a of block `k` of the person's 110-byte record.
pub(crate) unsafe extern "thiscall" fn person_field_3a(this: usize, person: usize, k: i8) -> usize {
    person_block(this, person, k) + national_squad_record::SQUAD_DATE
}

/// Classifies a person by national side: 0xff with no national job (+0x24), 2 if it is a second national team, else bit
/// 3 of the PlayingSquad byte (+0x5e). Returns only the low byte.
pub(crate) unsafe extern "stdcall" fn class_by_national_side(person: usize) -> u8 {
    let person = Staff(person);
    let national_team = person.national_job();
    if national_team.is_null() {
        return 0xff;
    }
    if exe::club_is_national_team(national_team) != 0 {
        return 2;
    }
    (person.playing_squad() >> 3) & 1
}

/// Values (dword pointed to by each node's data) of a linked list (head +2, node data +0, next +6) without touching the
/// cursor.
pub(crate) unsafe fn list_item_values(list: usize) -> Vec<u32> {
    let mut v = Vec::new();
    if list == 0 {
        return v;
    }
    let mut in_the = read_usize(list + 2);
    while in_the != 0 && v.len() < 0x10000 {
        v.push(read_usize(read_usize(in_the)) as u32);
        in_the = read_usize(in_the + 6);
    }
    v
}

/// The rehearsal of the report (`send_club_international_report_news`): the random draws come from the original routine's tape and the news item is
/// not delivered.
pub(crate) static mut INTERNATIONAL_REPORT_TAPE: Option<(Vec<(i32, i32)>, usize, bool)> = None;

/// Random draw: replays from the CQF11 comparison tape when set (marks failure on mismatch), else calls the game's
/// random.
pub(crate) unsafe fn random_or_tape(n: i32) -> i32 {
    let f = &mut *core::ptr::addr_of_mut!(INTERNATIONAL_REPORT_TAPE);
    match f {
        Some((v, k, falhou)) => match v.get(*k) {
            Some(&(m, r)) if m == n && !*falhou => {
                *k += 1;
                r
            }
            _ => {
                *falhou = true;
                0
            }
        },
        None => {
            exe::utils_random(n)
        }
    }
}

/// Code of how a player did in the match from his slot in the result (+0x190 + 0x49 x k): appearance type, rated, man
/// of the match, extra flag; 0 if absent.
pub(crate) unsafe fn match_performance_code(result: MatchRecord, side: usize, player: Staff) -> u32 {
    let id = read_usize(player.addr());
    for k in 0..0x14usize {
        let e = MatchRecordRow(result.addr() + match_record::ROW_STAFF_ID + side * match_record::SIDE_SIZE + k * match_record_row::SIZE);
        if read_usize(e.addr()) != id {
            continue;
        }
        let mut c: u32 = match e.goals() {
            1 => 2,
            2 => 8,
            3 => 0x20,
            4..=8 => 0x40,
            _ => 0,
        };
        if e.minute_left_pitch() != 0xff {
            c |= 4;
        }
        if (result.man_of_the_match_id() as usize) == read_usize(player.player().addr()) {
            c |= 0x10;
        }
        if (e.penalties_taken() as i32) - (e.penalties_scored() as i32) == 1 {
            c |= 1;
        }
        return c;
    }
    0
}

/// Sends the club international report news: the match squad is sorted by club; each group of the same club becomes
/// news 0x24 to its manager: the match data, the star player, how many, up to 4 players (the star first, the others by
/// how they did), random(2) and the codes; the group players leave the array. Ret 0x18; SEH frame for the local news
/// item: `NationalTeams::send_club_international_report_news(club, game, result, highlight, squad, count)`, from the
/// result between national sides (`record_international_result`), for each side. The squad (a vector of `count`
/// persons, the low byte) is sorted by club (`exe::crt_qsort` with `compare_by_club`); each group of players of the
/// same club becomes news 0x24 to the club's manager (`exe::news_send_to_club_manager`): the match record for the club
/// (`exe::fill_match_record_from_fixture`, only once) and its data (`exe::write_match_record_to_news`), the star player
/// (`highlight`: id and keys, if he is from the club; otherwise −1 in the four), how many there are, the club, up to 4
/// players (the star first, the others by the code of how they did, from highest to lowest), 0x420e9, random(2) and the
/// codes. The group's players leave the vector (zeroed).
/// Original: `NationalTeams::send_club_international_report_news` (0x7706c0, national_teams.cpp, thiscall, ret 0x18).
pub(crate) unsafe extern "thiscall" fn send_club_international_report_news(this: usize, club: usize, game: usize, result: usize, highlight: usize, squad: *mut usize, count: u32) {
    let game = Fixture(game);
    let highlight = Staff(highlight);
    let _ = this;
    let q = count as u8 as i8;
    // 0x945333 (qsort): push 0x778ef0; push 4; push count; push squad; add esp, 0x10 -> cdecl; 0x77bbe0: push 0; push
    // 0x24; lea ecx, news -> thiscall; 0x785790: push value; push index; lea ecx, news -> thiscall, ret 8;
    // 0x7e4750: push &record; push club; push match; add esp, 0xc -> cdecl; 0x7e4de0: push &index; push &news;
    // push &record; add esp, 0xc -> cdecl; 0x7861e0: push club; push &news; mov ecx, [0xb7431c] -> thiscall, ret 8
    exe::crt_qsort(squad as usize, (q as i32) as u32, 4, 0x778ef0);
    if q <= 0 {
        return;
    }
    let side = (club != game.home_club().addr()) as usize;
    let mut record = [0u8; 0x20]; // the Date at +0 (0x54a110 on entry), the rest is filled by 0x7e4750
    let reg = record.as_mut_ptr() as usize;
    exe::date_date_54a110(reg);
    let mut built = false;
    let mut news = [0u32; 0x38]; // the local news item (0xe0 bytes)
    let nt = news.as_mut_ptr() as usize;
    let mut i: i8 = 1;
    loop {
        let slot = squad.add(i as usize - 1);
        let first = Staff(*slot);
        if !first.is_null() && !first.club_job().is_null() {
            let mut codes = [0u32; 4];
            let mut players = [0usize; 4];
            codes[0] = match_performance_code(MatchRecord(result), side, first);
            players[0] = first.addr();
            let mut how_many: i8 = 1;
            let mut j = i;
            while j < q {
                let pj = squad.add(j as usize);
                let other = Staff(*pj);
                if !other.is_null() {
                    if other.club_job() != first.club_job() {
                        break;
                    }
                    if how_many < 4 {
                        let k = how_many as usize;
                        codes[k] = match_performance_code(MatchRecord(result), side, other);
                        players[k] = other.addr();
                        if other == highlight {
                            // the highlight goes to the front (swap with the first, code together)
                            players[k] = players[0];
                            players[0] = other.addr();
                            codes.swap(0, k);
                        }
                    }
                    how_many += 1;
                    *pj = 0;
                }
                j += 1;
            }
            exe::new_newsitem(nt, 0x24, 0);
            if !built {
                built = true;
                exe::fill_match_record_from_fixture(game, club, reg);
            }
            let mut idx: u8 = 0;
            exe::write_match_record_to_news(reg, nt, &mut idx as *mut u8);
            let mut pr = |v: u32| {
                exe::newsitem_set_slot(nt, (idx as u32) as u32 as i8, v);
                idx = idx.wrapping_add(1);
            };
            if highlight.club_job() == first.club_job() {
                pr(read_usize(highlight.addr()) as u32);
                pr(read_usize(highlight.first_name() + names::ID) as u32);
                pr(read_usize(highlight.second_name() + names::ID) as u32);
                pr(read_usize(highlight.common_name() + names::ID) as u32);
            } else {
                for _ in 0..4 {
                    pr(u32::MAX);
                }
            }
            pr(how_many as i32 as u32);
            pr(read_usize(first.club_job().addr()) as u32);
            // the ones after the first, by code, from largest to smallest (up to the 3rd position and 4 players)
            let end = how_many as i32 - 1;
            let mut a: i8 = 1;
            if end > 1 {
                while a < 3 {
                    let mut b = a + 1;
                    while b < how_many && b < 4 {
                        if (codes[a as usize] as i32) < (codes[b as usize] as i32) { // cqf11: the order of the players
                            codes.swap(a as usize, b as usize);
                            players.swap(a as usize, b as usize);
                        }
                        b += 1;
                    }
                    a += 1;
                    if a as i32 >= end {
                        break;
                    }
                }
            }
            let n = how_many.min(4);
            for k in 0..n.max(0) as usize {
                let p = Staff(players[k]);
                pr(read_usize(p.addr()) as u32);
                pr(read_usize(p.first_name() + names::ID) as u32);
                pr(read_usize(p.second_name() + names::ID) as u32);
                pr(read_usize(p.common_name() + names::ID) as u32);
            }
            pr(0x420e9);
            covered!("cqf_11 club news");
            let k_draw = idx;
            idx = idx.wrapping_add(1);
            let r = random_or_tape(2); // cqf11: the news random draw
            exe::newsitem_set_slot(nt, (k_draw as u32) as u32 as i8, r as u32);
            for k in 0..n.max(0) as usize {
                exe::newsitem_set_slot(nt, (idx as u32) as u32 as i8, codes[k]);
                idx = idx.wrapping_add(1);
            }
            if (*core::ptr::addr_of!(INTERNATIONAL_REPORT_TAPE)).is_none() {
                exe::news_send_to_club_manager(read_usize(G_NEWS), nt, first.club_job());
            }
        }
        let previous = i;
        i = i.wrapping_add(1);
        if previous >= q {
            break;
        }
    }
}

/// Posts the call-up news: the called-up players (flag 4, or 8 for the second team) of human-managed clubs, grouped by
/// club, become news 0x1d to the manager: national side, club, type, how many, the opponents (given list or built by
/// `exe::national_teams_collect_fixture_opponents`) and up to 3 players. Ret 0x1c; SEH frame for the local news item:
/// `national_teams_post_call_up_news(national_team, second, game, kind, sem_adversarios, adversarios, count)`, from the
/// call-up (`select_squad`) and from the screen. Of the 50 slots of the national side's squad (`club::SQUAD`,
/// pointers), each player with the flag (`.playing_squad()`: 8 for the second team, otherwise 4) and a club with a
/// human manager (`exe::news_club_has_human_manager`) joins his club's group; when the next one in the slot is not from
/// the same club (or lacks the flag, or the list ended), news 0x1d goes to the club's manager
/// (`exe::news_send_to_club_manager`): the national side, the club, `sem_adversarios`, the kind, how many, `second`,
/// how many opponents and, with fewer than 4, their ids (from the given list `adversarios` or built once by
/// `exe::national_teams_collect_fixture_opponents` with the match, when there is no list and no `sem_adversarios`), and
/// up to 3 players (id and keys). The list built here is destroyed and freed at the end (`exe::drop_llist`,
/// `exe::crt_operator_delete`).
/// Original: `national_teams_post_call_up_news` (0x76e0b0, national_teams.cpp, thiscall, ret 0x1c).
pub(crate) unsafe extern "thiscall" fn national_teams_post_call_up_news(this: usize, national_team: usize, second: u32, game: usize, kind: u32, sem_adversarios: u32, adversarios: usize, count: u32) {
    let national_team = Club(national_team);
    // 0x7875e0: push club; mov ecx, [0xb7431c] -> thiscall, ret 4; 0x76d560: push match; push national team; mov ecx, this ->
    // thiscall, ret 8; 0x77bbe0 / 0x785790 / 0x68d1b0 / 0x68d040: lea ecx (ou mov ecx, lista) -> thiscall; 0x7861e0:
    // push club; push &news; mov ecx, [0xb7431c] -> thiscall, ret 8; 0x944c94 (delete): push; add esp, 4 -> cdecl
    let mut list = 0usize;
    let mut how_many_adv: i16 = 0;
    if adversarios != 0 {
        list = adversarios;
        how_many_adv = count as u8 as i8 as i16;
    }
    let mark: u8 = if second != 0 { 8 } else { 4 };
    let mut n: i8 = 0;
    let mut three = [0usize; 3];
    let mut news = [0u32; 0x38];
    let nt = news.as_mut_ptr() as usize;
    for idx in 1..=0x32usize {
        let p = Staff(national_team.squad(idx - 1));
        if p.is_null() || p.playing_squad() & mark == 0 || p.club_job().is_null() || exe::news_club_has_human_manager(read_usize(G_NEWS), p.club_job()) == 0 {
            continue;
        }
        if list == 0 && sem_adversarios == 0 && game != 0 {
            list = exe::national_teams_collect_fixture_opponents(this, national_team, game);
            how_many_adv = read_i16(list);
        }
        if n < 3 {
            three[n as usize] = p.addr();
        }
        let club = p.club_job();
        n = n.wrapping_add(1);
        if idx < 0x32 {
            let next = Staff(national_team.squad(idx));
            if !next.is_null() && next.club_job() == club && next.playing_squad() & mark != 0 {
                continue;
            }
        }
        covered!("cqf_11 call-up news");
        exe::new_newsitem(nt, 0x1d, 0);
        exe::newsitem_set_slot(nt, (0) as u32 as i8, read_usize(national_team.addr()) as u32);
        exe::newsitem_set_slot(nt, (1) as u32 as i8, read_usize(club.addr()) as u32);
        exe::newsitem_set_slot(nt, (2) as u32 as i8, sem_adversarios);
        exe::newsitem_set_slot(nt, (3) as u32 as i8, kind);
        exe::newsitem_set_slot(nt, (4) as u32 as i8, n as i32 as u32);
        exe::newsitem_set_slot(nt, (5) as u32 as i8, second);
        exe::newsitem_set_slot(nt, (6) as u32 as i8, how_many_adv as i32 as u32);
        if how_many_adv < 4 && list != 0 {
            write_usize(list + llist::CURSOR, read_usize(list + llist::HEAD));
            let mut k: u8 = 7;
            let mut item = exe::llist_get_next(list);
            while item != 0 {
                exe::newsitem_set_slot(nt, (k as u32) as u32 as i8, read_usize(read_usize(item)) as u32);
                k = k.wrapping_add(1);
                item = exe::llist_get_next(list);
            }
        }
        if n <= 3 && n > 0 {
            let mut k: u8 = 0xa;
            for t in 0..n as usize {
                let j = Staff(three[t]);
                exe::newsitem_set_slot(nt, (k as u32) as u32 as i8, read_usize(j.addr()) as u32);
                exe::newsitem_set_slot(nt, (k.wrapping_add(1) as u32) as u32 as i8, read_usize(j.first_name() + names::ID) as u32);
                exe::newsitem_set_slot(nt, (k.wrapping_add(2) as u32) as u32 as i8, read_usize(j.second_name() + names::ID) as u32);
                exe::newsitem_set_slot(nt, (k.wrapping_add(3) as u32) as u32 as i8, read_usize(j.common_name() + names::ID) as u32);
                k = k.wrapping_add(4);
            }
        }
        exe::news_send_to_club_manager(read_usize(G_NEWS), nt, club);
        n = 0;
    }
    if list != 0 && adversarios == 0 {
        exe::drop_llist(list);
        exe::crt_operator_delete(list);
    }
}

/// O ensaio da `national_teams_collect_fixture_opponents`: os valores que iriam para a lista nova, sem alocar.
pub(crate) static mut FIXTURE_OPPONENTS_PLAN: Option<Vec<u32>> = None;

/// Returns a new list with the match opponent (its nation's first team, for the second team) and the opponents of the
/// fixtures from tomorrow to 13 days later that are not finals. Ret 8; SEH frame for the local list:
/// `national_teams_collect_fixture_opponents(national_team, game)`, from the call-up news
/// (`national_teams_post_call_up_news`) and from the request to the manager
/// (`exe::national_teams_post_squad_request_news`). A new list (`exe::crt_operator_new` with 0xe, `exe::new_llist`)
/// with the match opponent (the away side if the home side is from the national side's nation, otherwise the home side;
/// for the second team, the main national side of its nation, `exe::database_get_national_u21_team`) and the opponents
/// of the national side's other matches from tomorrow to 13 days later (`exe::fixture_manager_find_fixtures`, with byte
/// `.home_side_mark()` of the match) that are not final-stage matches (the nine national side competitions). Returns
/// the list.
/// Original: `national_teams_collect_fixture_opponents` (0x76d560, national_teams.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn national_teams_collect_fixture_opponents(this: usize, national_team: usize, game: usize) -> usize {
    let game = Fixture(game);
    let national_team = Club(national_team);
    let _ = this;
    // 0x68d020 / 0x68d040 / 0x68d1b0: lea ecx (ou mov ecx, bloco) -> thiscall; 0x944cf1 (new): push 0xe; add esp, 4 ->
    // cdecl; 0x68d0d0: push 4; push &valor; mov ecx, lista -> thiscall, ret 8; 0x5409b0 / 0x53b4f0: push; add esp, 4 ->
    // cdecl; 0x549ef0: push +0x28; push +0x2a; lea ecx -> thiscall, ret 8; 0x54c5b0: push n; push &output; mov ecx, date
    // -> thiscall, ret 8; 0x5acbe0: 9 pushes; mov ecx, [0xae2a58] -> thiscall, ret 0x24
    let dry_run = (*core::ptr::addr_of!(FIXTURE_OPPONENTS_PLAN)).is_some();
    let mut local = [0u8; 16];
    let l = Llist(local.as_mut_ptr() as usize);
    exe::new_llist(l);
    let mut nl = 0usize;
    if !dry_run {
        let m = exe::crt_operator_new(0xe);
        if m != 0 {
            nl = exe::new_llist(m);
        }
    }
    let por = |v: usize| {
        if dry_run {
            if let Some(p) = &mut *core::ptr::addr_of_mut!(FIXTURE_OPPONENTS_PLAN) {
                p.push(read_usize(v) as u32);
            }
        } else {
            exe::llist_add_tail(nl, v, 4);
        }
    };
    // the 9th argument of 0x5acbe0: the dword of the `jogo` argument on the stack (or of 0x53b4f0 written over it) with the low byte
    // replaced by the match’s +0x40
    let mut cell: usize = game.addr();
    let home = game.addr() + fixture::HOME_CLUB;
    if read_usize(read_usize(home) + club::NATION) == national_team.nation().addr() {
        if exe::club_is_national_team(national_team) != 0 {
            cell = exe::database_get_national_u21_team(game.away_club().nation().addr());
            por(&cell as *const usize as usize);
        } else {
            por(game.addr() + fixture::AWAY_CLUB);
        }
    } else if exe::club_is_national_team(national_team) != 0 {
        cell = exe::database_get_national_u21_team(read_usize(read_usize(home) + club::NATION));
        por(&cell as *const usize as usize);
    } else {
        por(home);
    }
    cell = (cell & !0xff) | game.home_side_mark() as usize;
    let (mut d0, mut d1, mut d2) = ([0u8; 8], [0u8; 8], [0u8; 8]);
    let (p0, p1, p2) = (d0.as_mut_ptr() as usize, d1.as_mut_ptr() as usize, d2.as_mut_ptr() as usize);
    let day_year = |p: usize| (read_usize(p) as u32, read_u32(p + 2));
    exe::new_date(p0, game.day() as u32, game.year() as u32);
    exe::date_add_days(p0, p1, 1);
    exe::date_add_days(p1, p2, 0xd);
    let (a1, a2) = day_year(p1);
    let (a3, a4) = day_year(p2);
    (exe::fixture_manager_find_fixtures(read_usize(G_FIXTURE_MANAGER), a1, a2, a3, a4, read_usize(national_team.addr()) as u32, l, (-1) as i32 as u32, (-2) as i32 as u32, cell as u32) as u32);
    l.set_cursor(l.head());
    let mut item = exe::llist_get_next(l);
    while item != 0 {
        let c = read_usize(item + fixture::COMPETITION);
        if c == 0 || !is_major_finals(read_u32(c)) {
            if read_usize(read_usize(item + fixture::HOME_CLUB) + club::NATION) == national_team.nation().addr() {
                por(item + fixture::AWAY_CLUB);
            } else {
                por(item + fixture::HOME_CLUB);
            }
        }
        item = exe::llist_get_next(l);
    }
    exe::drop_llist(l);
    nl
}

/// The position codes of the original's slots: squad of 26 (0x76c771..0x76c84c), of 24 (0x76c870..0x76c92c) and of any
/// other size (0x76c939..0x76c9de, 22 slots), with the common ones written afterwards (0x76c860/0x76c865 and slots 0,
/// 1, 3, 5, 6 and 21). Code 0xc of slot 12/11/10 comes from ebp (0xc since 0x76c2e4/0x76c6a9).
pub(crate) const SQUAD_26_POSITIONS: [u16; 26] = [1, 1, 1, 0x202, 0x202, 0x204, 0x204, 0x204, 0x84, 0x804, 0x88, 0x808, 0xc, 0x210, 0x210, 0x210,
    0x220, 0x90, 0x810, 0xa0, 0x820, 0x240, 0x240, 0x240, 0x240, 0x240];
pub(crate) const SQUAD_24_POSITIONS: [u16; 24] = [1, 1, 0x202, 0x202, 0x204, 0x204, 0x204, 0x84, 0x804, 0x88, 0x808, 0xc, 0x210, 0x210, 0x210,
    0x220, 0x90, 0x810, 0xa0, 0x820, 0x240, 0x240, 0x240, 0x240];
pub(crate) const SQUAD_SLOTS_22: [u16; 22] = [1, 1, 1, 0x202, 0x204, 0x204, 0x204, 0x204, 0x84, 0x804, 0xc, 0x210, 0x210, 0x220, 0x90, 0x810,
    0xa0, 0x820, 0x240, 0x240, 0x240, 0x240];
/// As vagas que a tabela de 24 tem a mais que a de 22, na ordem em que aparecem nela: 0x202 (líbero/centro, a vaga
/// 3), 0x88 e 0x808 (volantes pelos lados, 9 e 10) e 0x210 (o 3º meia central, 14).
pub(crate) const SQUAD_SLOTS_24_EXTRAS: [u16; 3] = [0x202, 0x88, 0x808];

/// The position codes of the `tam` squad slots (byte +0x42 of the type's record), from the tables for 22/24/26; an
/// approved fix fills the extra slots of the 23- and 25-player squads from the extras of the 24 table.
///
/// Faithful to the original routine for 26 and 24 and for the first 22 slots of the other sizes (the 22 table).
///
/// Approved fix of the original (01/11/2026): the original only fills the slots for 22, 24 or 26 players; in squads of
/// 23 (the finals, `national_team_ages`: the 2002 World Cup, on 29/05/2002) and 25, the slots from the 22nd onwards keep stack
/// residue (local_86c), which goes to the team selection (0x6e2000) and to the filter of selected players (`position_mask`),
/// and the residue changes on every run (halves of heap pointers).
///
/// Here the slots beyond the 22 of the original's table receive, in order, the ones the 24 table adds to the 22 table
/// (SQUAD_SLOTS_24_EXTRAS): the 23 squad = the 22 one + 0x202 (the first slot the 24 one adds); the 25 squad = the 22
/// one + 0x202, 0x88 and 0x808.
///
/// Why this way: the first 22 slots remain those the original writes for these sizes (the comparison checks all of
/// them), and each extra slot moves towards the next larger table. The 25 squad starts from the 22 table and not from
/// the 24 one because that is the one the original uses for it (only 24 and 26 have their own table).
///
/// Other sizes: as the original for the first 22; the rest with code 0 (nobody passes the filter). Simplification: the
/// game only asks for 23, 24 and 26.
pub(crate) unsafe fn squad_position_codes(size: u8) -> [u16; 50] {
    let mut c = [0u16; 50];
    match size {
        0x1a => c[..26].copy_from_slice(&SQUAD_26_POSITIONS),
        0x18 => c[..24].copy_from_slice(&SQUAD_24_POSITIONS),
        _ => c[..22].copy_from_slice(&SQUAD_SLOTS_22),
    }
    if size == 23 || size == 25 {
        covered!(if size == 23 { "cqc_12 correção do elenco de 23" } else { "cqc_12 correção do elenco de 25" });
        for i in 22..size as usize {
            c[i] = SQUAD_SLOTS_24_EXTRAS[i - 22]; // cqc12: the correction places
        }
    }
    c
}

/// Nation's record in the national-teams table: [this+4] + 0x6e x nation id.
pub(crate) unsafe fn squad_nation_record(this: usize, nation: usize) -> usize {
    read_usize(this + national_teams_fields::NATION_RECORDS).wrapping_add(read_usize(nation).wrapping_mul(0x6e))
}

/// The accepted reputation bands (+9 of player sheet +0x61) for selection: (exclusive minimum, maximum).
///
/// −1 and 0x2711 outside Australia ([0x9cf224]); for Australia, by the match's competition (friendly `exe::friendly_is_friendly_competition` of
/// [0xae2c74], or the Oceania one: 0x8ca/0x2134; Confederations Cup 0xabe/0x222e; Oceania qualifiers 0x8ca and 9000,
/// 8000 or 10001 by byte +0x42; World Cup 0xabe/10000).
pub(crate) unsafe fn reputation_limits(nation: usize, p: Fixture) -> (i16, i16) {
    // 0x5c6710: push [p + 0x14]; mov ecx, [0xae2c74] -> thiscall ret 4
    if read_usize(nation) != read_usize(KEY_NATION_AUSTRALIA) {
        return (-1, 0x2711);
    }
    if p.is_null() || (read_usize(G_FRIENDLY) != 0 && exe::friendly_is_friendly_competition(read_usize(G_FRIENDLY), p.competition()) != 0) {
        return (0x8ca, 0x2134);
    }
    let k = read_usize(p.competition().addr());
    if k == read_usize(KEY_CLUB_COMP_OCEANIA_NATIONS_CUP) {
        (0x8ca, 0x2134)
    } else if k == read_usize(KEY_CLUB_COMP_CONFEDERATIONS_CUP) {
        (0xabe, 0x222e)
    } else if k == read_usize(KEY_CLUB_COMP_WORLD_CUP_OCEANIA_QUALIFYING_SECTION) {
        (0x8ca, match p.stage_index() { 1 => 0x1f40, 2 => 0x2711, _ => 0x2328 })
    } else if k == read_usize(KEY_CLUB_COMP_FIFA_WORLD_CUP) {
        (0xabe, 0x2710)
    } else {
        (-1, 0x2711)
    }
}

/// For selection type: national team (types 0/1) or U21, the squad mark (+0x5e: 8 or 4) and tactics team flag.
pub(crate) unsafe fn squad_team_for_type(nation: usize, t: i8) -> (usize, u8, u32) {
    // 0x53b3d0 e 0x53b4f0: push nacao; add esp, 4 -> cdecl
    match t {
        1 => (exe::database_get_national_team(nation), 8, 1),
        0 => (exe::database_get_national_team(nation), 4, 0),
        _ => (exe::database_get_national_u21_team(nation), 4, 0),
    }
}

/// Range of reserve types scanned: only type itself, except U21 (2) which scans 0..1 at the Olympics and 1 otherwise.
pub(crate) unsafe fn reserve_type_range(t: i8, p: usize) -> (usize, usize) {
    if t != 2 {
        (0, 0)
    } else if p != 0 && read_usize(p) == read_usize(KEY_CLUB_COMP_FOOTBALL_TOURNAMENT_OF_THE_OLYMPIC_GAMES) {
        (0, 1)
    } else {
        (1, 1)
    }
}

/// The reserve entries of type `k`, group `g`: (vector [this + 0xc + 4k] from the start, how many).
///
/// The start is the record's dword +8 + 0x15k plus the bytes +0xe + 0x15k + 4j of the previous groups; the count, byte
/// +0xd + 0x15k + 4g (as the original reads it: the sum and the count come from neighbouring bytes).
pub(crate) unsafe fn reserve_group(this: usize, reg: usize, k: usize, g: usize) -> (usize, i32, i32) {
    let base = reg + national_squad_record::RESERVE_GROUPS + 0x15 * k;
    let mut start = read_usize(base - 5) as i32;
    for j in 0..g {
        start = start.wrapping_add(read_u8(base + 1 + 4 * j) as i32);
    }
    let end = start.wrapping_add(read_u8(base + 4 * g) as i32);
    (read_usize(this + national_teams_fields::RESERVE_POOLS + 4 * k).wrapping_add((start as usize).wrapping_mul(4)), start, end)
}

/// Does reserve player j qualify for the squad list (job, injury, retirement, dislikes, club/nation, competition rules,
/// reputation band)? (0x76cb84..0x76cf6c)
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn is_squad_candidate(this: usize, nation: Nation, t: i8, data: usize, p: Fixture, squad: usize, reg: usize, lim: (i16, i16), j: usize) -> bool {
    let j = Staff(j);
    let bits: unsafe extern "stdcall" fn(usize) -> u8 = core::mem::transmute(FN_PLAYER_REGEN_GET_RETIREMENT_STATUS);
    // 0x53b620: push byte +0x3d; add esp, 4 -> cdecl; 0x62c400: push j; mov ecx, [0xb63d28] -> thiscall ret 4 (al);
    // 0x7a7eb0: push j; mov ecx, [0xb7434c] -> stdcall ret 4 (al); 0x547d30: push club; push j; add esp, 0xc (together
    // with that of 0x53b3d0) -> cdecl; 0x4cf5a0: push j; mov ecx, [0xae1050] -> thiscall ret 4; 0x55d270: push 0; push 1;
    // push [p + 0x14]; push j; mov ecx, [0xae28f0] -> thiscall ret 0x10; 0x76db00: 6 pushes (nation, 0, j, 0, 0, 0);
    // mov ecx, this -> thiscall ret 0x18
    if j.is_null() || exe::database_is_player_job((j.job_for_club() as u32) as i8) == 0 || exe::injury_get_player_injury_status(read_usize(G_INJURY), j) != 0 {
        return false;
    }
    if read_usize(G_PLAYER_REGEN) != 0 && bits(j.addr()) != 0 {
        return false;
    }
    if j.club_job().is_null() || exe::staff_dislikes_club(j, exe::database_get_national_team(j.nation())) != 0 {
        return false;
    }
    let tj = j.national_job();
    if !tj.is_null() && (j.job_for_nation() != job_kind::PLAYER || tj.nation() != nation) {
        return false;
    }
    if !p.is_null() {
        let k = read_usize(p.addr());
        let c = j.club_job();
        let other_nation = |c: Club| !c.is_null() && c.nation().addr() != 0 && c.nation().continent() != nation.continent();
        let mut contract_ok = true;
        if k == read_usize(KEY_CLUB_COMP_FRIENDLY) || k == read_usize(KEY_CLUB_COMP_B_INTERNATIONAL) || k == read_usize(KEY_CLUB_COMP_UNDER_21_INTERNATIONAL) {
            if other_nation(c) {
                // international friendlies, B and under-21: a club from another nation only with reputation (+0x80) up to 0.8 of the
                // opponent (the home team +0x1c is the team itself: the away team +0x20); outside friendlies, no
                if k != read_usize(KEY_CLUB_COMP_FRIENDLY) {
                    return false;
                }
                let s = p.home_club();
                let other = Club(if s == Club(squad) { p.away_club().addr() } else { s.addr() });
                if c.reputation() as f64 * 0.8 > other.reputation() as f64 {
                    return false;
                }
            }
            // club with a match (table +0x24 by club id) and contract with +0x3d above −10: no
            if read_u8(read_usize(this + national_teams_fields::CLUB_MARKS).wrapping_add(read_usize(c.addr()))) != 0 {
                let x = exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), j);
                if x != 0 && (read_u8(exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), j) + contract::HAPPINESS) as i8) > -10 {
                    contract_ok = false;
                }
            }
            if !contract_ok {
                return false;
            }
        } else if other_nation(c) && c.division().addr() != 0
            && (p.competition().reputation() as f64) < c.division().reputation() as f64 * 0.7
        {
            // in the other competitions, a club from another nation whose league (+0x57) has +0x69 above the competition’s / 0.7
            return false;
        }
        if exe::discipline_is_player_banned(read_usize(G_DISCIPLINE), j, p.competition(), 1, 0) != 0 {
            return false;
        }
        if t == 0 {
            let m = p.squad_rules() & 0x300;
            let tj = j.national_job();
            if m != 0x100 && tj == Club(squad) && j.playing_squad() & 8 != 0 {
                return false;
            }
            if m != 0x200 && !tj.is_null() && tj != Club(squad) {
                return false;
            }
        }
    }
    if j.national_job() == Club(exe::database_get_national_team(nation)) && j.playing_squad() & playing_squad::NATIONAL_SQUAD != 0 {
        if exe::national_teams_can_change_squad(this, nation, 0, j, 0, 0, 0) == 0 {
            return false;
        }
        let olympic = !p.is_null() && read_usize(p.addr()) == read_usize(KEY_CLUB_COMP_FOOTBALL_TOURNAMENT_OF_THE_OLYMPIC_GAMES);
        if !olympic && t != 0 {
            return false;
        }
        // fix (DEFEITOS_DO_ORIGINAL 0x76ce1c, approved): the Olympic squad could take a player of the senior squad while
        // the senior squad was called up (its mark set), and the senior team played with 10 ("match_eng.cpp 612"); the
        // senior squad comes first
        if olympic && read_u8(reg + national_squad_record::CALLED_UP_MARK) != 0 {
            fixed!("0x76ce1c", "player {:#x} of the called-up senior squad not taken for the Olympics", j.addr());
            return false;
        }
    }
    // with the flag, only after the squad date of the type (year +2 unsigned, day +0 signed)
    let after = |a: usize| {
        let (ya, da) = (read_u16(data + 2), read_i16(data));
        let (yr, dr) = (read_u16(a + 2), read_i16(a));
        ya > yr || (ya == yr && da > dr)
    };
    if j.playing_squad() & playing_squad::NATIONAL_B_SQUAD != 0 && !after(reg + national_squad_record::B_SQUAD_DATE) {
        return false;
    }
    let tj = j.national_job();
    if tj == Club(exe::database_get_national_u21_team(nation)) && j.playing_squad() & 4 != 0 && !after(reg + national_squad_record::U21_SQUAD_DATE) {
        return false;
    }
    if t == 2 && (j.age() as u8) as i8 > 0x17 { // cqc12: the under-21 age
        return false;
    }
    let nat = j.nation();
    if nat != nation {
        // from another nation: no team, no +0x22 mark, no bit 2 of +0xc in the 79-byte record, with the second
        // nation (+0x1e) in this one; it gets in if this one has a higher +0x8e, or (club in the same confederation +0x71 or no club)
        // with +0x85 of 5 or more
        if !tj.is_null() || j.int_apps() != 0 || read_u8(read_usize(G_STAFF_STATE_TABLE).wrapping_add(read_usize(j.addr()).wrapping_mul(staff_state::SIZE)) + staff_state::EXTRA_FLAGS) & extra_flags::PLAYED_U21_INTERNATIONAL != 0
            || j.second_nation() != nation || nat.is_null()
        {
            return false;
        }
        let c = j.club_job();
        let n2 = Nation(if !c.is_null() { c.nation().addr() } else { 0 });
        if nation.reputation() <= nat.reputation() {
            if !n2.is_null() && nation.continent() != n2.continent() {
                return false;
            }
            if (nation.league_standard() as i8) < 5 {
                return false;
            }
        }
    }
    let v = read_i16(j.player().addr() + 9);
    v > lim.0 && v <= lim.1
}

/// Builds the candidate list from reserves of the type range group by group; returns the count (byte) and leaves the
/// last cursor + 4.
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn collect_squad_candidates(this: usize, nation: usize, t: i8, data: usize, p: usize, squad: usize, reg: usize, lim: (i16, i16), cand: &mut [usize; 200], cursor: &mut usize) -> u8 {
    let mut n = 0u8;
    let (lo, hi) = reserve_type_range(t, p);
    for k in lo..=hi {
        for g in 0..4 {
            let (v, ini, fim) = reserve_group(this, reg, k, g);
            *cursor = v;
            for _ in ini..fim {
                let j = read_usize(*cursor);
                if is_squad_candidate(this, Nation(nation), t, data, Fixture(p), squad, reg, lim, j) {
                    // simplification: the original writes to local_32c[(char) n]; from 128 on it would write before the vector
                    if (n as i8) >= 0 {
                        cand[n as usize] = j;
                    }
                    n = n.wrapping_add(1);
                }
                *cursor += 4;
            }
        }
    }
    n
}

/// The national squad selection (senior, B/Olympic or under-21): in the finals the list item; the squad dates, the ages
/// and the size; with a human manager, the request to him; otherwise those from another side and the flagged ones
/// leave, the pool list goes to the slot assignment and each picked player who fits the slot joins the squad (leaving
/// the previous side and the tactic slots); the sorting, the news and the tactic slots. Approved fix of the original
/// (01/11/2026): position codes also for 23- and 25-man squads (the original left stack leftovers in the slots from the
/// 22nd on): the original 22 plus, in order, 0x202, 0x88 and 0x808, the slots the 24 table has beyond the 22 table. Ret
/// 0x14, about 4.9 KB; SEH frame only for the local dates, no destructor: `NationalTeams::select_squad(nacao, kind,
/// data, p, forced)`, from the call-up (`select_squads_for_fixture`, in Rust: nation `club::NATION` of the side, type,
/// `G_CURRENT_DATE`, fixture, 0), from building the tables (0x76a840: fixture 0) and from the news
/// (`exe::newsitem_auto_respond`: forced 1). Type 0 senior, 1 B/Olympic (flag 8, tactic team 1), 2 under-21
/// (`exe::database_get_national_u21_team`). Without `forced`: in the final stages (`.competition()` of the fixture in
/// one of the 9 keys) an item (team, competition, match date − 10, 1000) goes into the list at +0
/// (`exe::llist_add_tail`, created with `exe::new_llist` if missing); the squad date for the type
/// (`national_squad_record::SQUAD_DATE` of the record: today − 1 without a fixture, the match date in type 0 and above
/// 2, the match date − 1 in types 1 and 2, which first mark both nations in vector
/// `national_teams_fields::OLYMPIC_NATION_MARKS` at the Olympic Games or release the flagged under-21 player,
/// `exe::nationalteams_release_overage_u21_players`) and today's (`national_squad_record::SQUAD_STAMP_DATE`); the ages
/// and the size (`exe::national_teams_get_squad_size_limits` into +0x42/`national_squad_record::CALLED_UP_MARK`). With
/// a human manager who decides (`exe::human_manager_is_human_club`, `exe::human_manager_controls_all_national_teams`;
/// or through the main national side for a B team without a manager): players injured for more than 10 days
/// (`exe::injury_get_player_injury_status` = 2, `exe::injury_get_player_injury` `.training_days_left()`) leave the
/// squad; if it is still his, the request to the manager (`exe::national_teams_post_squad_request_news`) and stop.
/// Otherwise: the slot codes (squad_position_codes, with the 23 and 25 fix); those from another team leave the squad,
/// those with the flag and, in type 0 with bit 1 of `.flags()` of the fixture, those without it
/// (`exe::tactics_remove_player_from_selection` and
/// `staff::PLAYING_SQUAD`/`staff::NATIONAL_JOB`/`staff::JOB_FOR_NATION`); the pool list (collect_squad_candidates) goes
/// to the slot assignment (`FN_MATCH_MAN_ASSIGN_PLAYERS_TO_POSITIONS`, mode 0x2100914 in type 1, 0x2000814 in 0 and
/// 0x814 in 2); each picked player who fits the slot (`exe::formation_get_position_mask`) joins the squad: he leaves
/// the previous team (slot, `exe::national_teams_can_change_squad`, `exe::tactics_remove_player_from_selection`) or his
/// own tactic slots (`exe::tactics_get_selected_player`/`exe::tactics_clear_selection_slot`,
/// `exe::national_teams_can_change_squad`), gets the flag (`exe::staff_set_squad_flags`), the team and
/// `staff::JOB_FOR_NATION` (0xc from 5 or 0xc, otherwise 0xb) and +9 of the 79-byte record goes to 0..100. Finally the
/// squad is sorted (`exe::crt_qsort` with `compare_by_club`), the news (`exe::national_teams_post_call_up_news`) and
/// the tactic slots with those not in the team are cleared. The error boxes (lines 0x748 and 0x76b) as the original.
/// Original: `NationalTeams::select_squad` (0x76c120, national_teams.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn select_squad(this: usize, squad_nation: usize, kind: u32, data: usize, p: usize, forced: u32) {
    let p = Fixture(p);
    let pick: unsafe extern "C" fn(usize, u32, usize, u32, u32, usize, u32, usize, u32, u32, u32, u32, u32, u32, u32) -> u8 =
        core::mem::transmute(FN_MATCH_MAN_ASSIGN_PLAYERS_TO_POSITIONS);
    // 0x549ef0: push +0x28; push +0x2a; lea ecx, saida -> thiscall ret 8 (palavras); 0x54c8e0: push n; push saida; mov
    // ecx, data -> thiscall ret 8; 0x417c10: push origem; push saida; lea ecx, destino -> thiscall ret 8; 0x54a110: lea
    // ecx -> thiscall; 0x944cf1 (new): push 0xe; add esp, 4 -> cdecl; 0x68d020: mov ecx, bloco -> thiscall ret 0;
    // 0x68d0d0: push 0x12; push item; mov ecx, [this] -> thiscall ret 8; 0x76d880: push nation; mov ecx, this ->
    // thiscall ret 4; 0x76d430: 4 pushes (match, type, +0x42, +0x43) -> stdcall ret 0x10; 0x600a50: 5 pushes (team,
    // 0, 1, 0, 0); add esp -> cdecl; 0x5fd6b0: push 0; push manager; mov ecx, [0xb63c98] -> thiscall ret 8 (al);
    // 0x5409b0: push; add esp, 4 -> cdecl; 0x62ed70: push j; mov ecx, [0xb63d28] -> thiscall ret 4; 0x896c60: push 1;
    // push time; push j; push elenco; mov ecx, [0xde1d08] -> thiscall ret 0x10; 0x76f1a0: 3 pushes (elenco, time,
    // partida); mov ecx, this -> ret 0xc; 0x6e2000: 15 pushes; add esp, 0x3c -> cdecl; 0x5b7d20: push +0x61; add esp,
    // 4 -> cdecl (ax); 0x8968f0 and 0x896e90: push team; push place; push squad; mov ecx, [0xde1d08] -> thiscall ret 0xc;
    // 0x540980: push marca; push j; add esp, 8 -> cdecl; 0x945333 (qsort): 4 pushes; add esp, 0x10 -> cdecl; 0x76e0b0:
    // 7 pushes; mov ecx, this -> ret 0x1c
    let t = kind as u8 as i8;
    let reg = squad_nation_record(this, squad_nation);
    let lim = reputation_limits(squad_nation, p);
    let (elenco, marca, time) = squad_team_for_type(squad_nation, t);
    let keys = [KEY_CLUB_COMP_FIFA_WORLD_CUP, KEY_CLUB_COMP_FOOTBALL_TOURNAMENT_OF_THE_OLYMPIC_GAMES, KEY_CLUB_COMP_EUROPEAN_FOOTBALL_CHAMPIONSHIP, KEY_CLUB_COMP_COPA_AMERICA, KEY_CLUB_COMP_AFRICAN_CUP_OF_NATIONS, KEY_CLUB_COMP_ASIAN_CUP, KEY_CLUB_COMP_OCEANIA_NATIONS_CUP, KEY_CLUB_COMP_FOOTBALL_TOURNAMENT_OF_THE_ASIAN_GAMES, KEY_CLUB_COMP_CONFEDERATIONS_CUP];
    let finais = !p.is_null() && !p.competition().is_null() && keys.iter().any(|&k| read_usize(p.competition().addr()) == read_usize(k));
    let r = reg.wrapping_add((t as i32 * 0x14) as usize);
    let tactic = || read_usize(G_TACTICS);
    if forced == 0 {
        let (mut d88c, mut d87c, mut d8a0) = ([0u8; 8], [0u8; 8], [0u8; 8]);
        let (p88c, p87c, p8a0) = (d88c.as_mut_ptr() as usize, d87c.as_mut_ptr() as usize, d8a0.as_mut_ptr() as usize);
        if finais {
            covered!("cqc_12 finals squad");
            let d = exe::new_date(p87c, p.day() as u32, p.year() as u32);
            exe::date_sub_days(d, p88c, 10);
            let comp = p.competition();
            if read_usize(this) == 0 {
                let m = exe::crt_operator_new(0xe);
                write_usize(this, if m != 0 { exe::new_llist(m) } else { 0 });
            }
            let mut item = [0u8; 0x12];
            let pi = item.as_mut_ptr() as usize;
            exe::date_date_54a110(pi + 8);
            write_usize(pi + 4, read_usize(comp.addr()));
            write_usize(pi, read_usize(elenco));
            exe::date_operator_3d(pi + 8, p87c, p88c);
            write_u16(pi + call_up_entry::DUTY_END_DAY, 1000);
            exe::llist_add_tail(read_usize(this), pi, 0x12);
        }
        if p.is_null() {
            let x = exe::date_sub_days(data, p88c, 1);
            exe::date_operator_3d(r + national_squad_record::SQUAD_DATE, p87c, x);
        } else if t != 1 && t != 2 {
            let x = exe::new_date(p88c, p.day() as u32, p.year() as u32);
            exe::date_operator_3d(r + national_squad_record::SQUAD_DATE, p87c, x);
        } else {
            // each side’s nation (+0x53 of the team) and its cell in the vector [this + 0x36]
            let nation = |o: usize| read_usize(read_usize(p.addr() + o) + club::NATION);
            let home = |o: usize| read_usize(nation(o)).wrapping_add(read_usize(this + national_teams_fields::OLYMPIC_NATION_MARKS));
            if read_usize(p.addr()) == read_usize(KEY_CLUB_COMP_FOOTBALL_TOURNAMENT_OF_THE_OLYMPIC_GAMES) {
                write_u8(home(0x1c), 1);
                write_u8(home(0x20), 1);
            } else {
                if read_u8(home(0x1c)) != 0 {
                    exe::nationalteams_release_overage_u21_players(this, nation(fixture::HOME_CLUB));
                }
                if read_u8(home(0x20)) != 0 {
                    exe::nationalteams_release_overage_u21_players(this, nation(fixture::AWAY_CLUB));
                }
                write_u8(home(0x1c), 0);
                write_u8(home(0x20), 0);
            }
            let x = exe::new_date(p88c, p.day() as u32, p.year() as u32);
            let y = exe::date_sub_days(x, p87c, 1);
            exe::date_operator_3d(r + national_squad_record::SQUAD_DATE, p8a0, y);
        }
        exe::date_operator_3d(r + national_squad_record::SQUAD_STAMP_DATE, p88c, data);
        exe::national_teams_get_squad_size_limits(p, kind, r + national_squad_record::MAX_SQUAD_SIZE, r + national_squad_record::CALLED_UP_MARK);
        let manager = read_usize(exe::database_get_national_team(squad_nation) + club::MANAGER);
        let decides = || {
            (exe::human_manager_is_human_club(elenco, 0, 1, 0, 0) != 0 && (t == 0 || exe::human_manager_controls_all_national_teams(read_usize(G_HUMAN_MANAGER), manager, (0) as *mut u32) != 0))
                || (exe::club_is_national_team(elenco) != 0 && read_usize(elenco + club::MANAGER) == 0
                    && exe::human_manager_is_human_club(exe::database_get_national_team(read_usize(elenco + club::NATION)), 0, 1, 0, 0) != 0
                    && exe::human_manager_controls_all_national_teams(read_usize(G_HUMAN_MANAGER), manager, (0) as *mut u32) != 0)
        };
        if decides() {
            for k in 0..50 {
                let s = elenco + club::SQUAD + 4 * k;
                let j = read_usize(s);
                if j == 0 || exe::injury_get_player_injury_status(read_usize(G_INJURY), j) != 2 || read_u8(j + staff::PLAYING_SQUAD) & marca == 0 {
                    continue;
                }
                let l = InjuryEntry(exe::injury_get_player_injury(read_usize(G_INJURY), j));
                if !l.is_null() && l.training_days_left() > 10 {
                    exe::tactics_remove_player_from_selection(tactic(), elenco, j, time, 1);
                    write_u8(j + staff::PLAYING_SQUAD, read_u8(j + staff::PLAYING_SQUAD) & 3);
                    write_usize(j + staff::NATIONAL_JOB, 0);
                    write_u8(j + staff::JOB_FOR_NATION, if read_u8(j + staff::JOB_FOR_NATION) == 0xc { 5 } else { 0 });
                    write_usize(s, 0);
                }
            }
        }
        if decides() {
            covered!("cqc_12 squad by the human manager");
            write_u8(r + national_squad_record::SQUAD_SELECTED, 0);
            exe::national_teams_post_squad_request_news(this, elenco, time, p);
            return;
        }
    }
    let size = r + national_squad_record::MAX_SQUAD_SIZE;
    let codes = squad_position_codes(read_u8(size));
    // leave the squad: those from another team; those with the mark; in type 0 with bit 1 of the match’s +0x4e, those without it
    for k in 0..50 {
        let s = elenco + club::SQUAD + 4 * k;
        let j = read_usize(s);
        if j == 0 {
            continue;
        }
        if read_usize(j + staff::NATIONAL_JOB) != elenco {
            exe::tactics_remove_player_from_selection(tactic(), elenco, j, time, 1);
        } else {
            let old = if read_u8(j + staff::PLAYING_SQUAD) & marca != 0 {
                5
            } else if t == 0 && p.flags() & 1 != 0 {
                0xb
            } else {
                continue;
            };
            exe::tactics_remove_player_from_selection(tactic(), elenco, j, time, 1);
            write_u8(j + staff::PLAYING_SQUAD, read_u8(j + staff::PLAYING_SQUAD) & 3);
            write_usize(j + staff::NATIONAL_JOB, 0);
            write_u8(j + staff::JOB_FOR_NATION, if read_u8(j + staff::JOB_FOR_NATION) == 0xc { old } else { 0 });
        }
        write_usize(s, 0); // cqc12: the squad slot becomes free
    }
    let mut cand = [0usize; 200];
    let mut cursor = 0usize;
    let n = collect_squad_candidates(this, squad_nation, t, data, p.addr(), elenco, reg, lim, &mut cand, &mut cursor);
    let mode: u32 = if t == 1 { 0x2100914 } else if t != 2 { 0x2000814 } else { 0x814 };
    let mut out = [0usize; 50];
    covered!("cqc_12 squad lineup");
    pick(cand.as_ptr() as usize, n as u32, codes.as_ptr() as usize, (mode & !0xff) | read_u8(size) as u32, 0,
        out.as_mut_ptr() as usize, mode, elenco, 0, 0, 0, 0, 0, 0, 0);
    let mut i = 0usize;
    // simplification: the original does not limit to 50 (the game asks for up to 26)
    while (i as i32) < read_u8(size) as i8 as i32 && i < 50 {
        let j = out[i];
        if j != 0 && codes[i] & exe::formation_get_position_mask(read_usize(j + staff::PLAYER)) != 0 {
            if let Some(k) = (0..50).find(|&k| read_usize(elenco + club::SQUAD + 4 * k) == 0) {
                write_usize(elenco + club::SQUAD + 4 * k, j);
            }
            let tj = read_usize(j + staff::NATIONAL_JOB);
            if tj != elenco && tj != 0 {
                // from another team: leaves the slot there (with permission, the call-up mark of its type is zeroed) and the tactic
                let v = ((read_u8(j + staff::PLAYING_SQUAD) as i8 as i32 & 8) >> 3) as u32;
                let c3: u8 = if exe::club_is_national_team(tj) == 0 { (v != 0) as u8 } else if v != 0 { 1 } else { 2 };
                let mut c = read_usize(j + staff::NATIONAL_JOB) + club::SQUAD;
                for _ in 0..50 {
                    if read_usize(c) == j {
                        write_usize(c, 0);
                        if exe::national_teams_can_change_squad(this, read_usize(read_usize(j + staff::NATIONAL_JOB) + club::NATION), c3 as u32, 0, 0, 0, 0) != 0 {
                            write_u8(reg + national_squad_record::CALLED_UP_MARK + c3 as usize * 0x14, 0);
                            break;
                        }
                        show_error_at(0xa5b2a4, 0x748);
                    }
                    c += 4;
                }
                cursor = c;
                exe::tactics_remove_player_from_selection(tactic(), read_usize(j + staff::NATIONAL_JOB), j, v, 1);
            } else if tj == elenco && read_u8(j + staff::PLAYING_SQUAD) & marca == 0 {
                // already of the team without the mark: leaves the team’s tactic slots (tactic team reversed)
                let bz = (time == 0) as u32;
                let c3: u8 = if exe::club_is_national_team(elenco) == 0 { (bz != 0) as u8 } else if bz != 0 { 1 } else { 2 };
                for v in 0..20 {
                    if exe::tactics_get_selected_player(tactic(), read_usize(j + staff::NATIONAL_JOB), v, (bz) as i32) != j {
                        continue;
                    }
                    exe::tactics_clear_selection_slot(tactic(), read_usize(j + staff::NATIONAL_JOB), v, bz);
                    // the original passes as the player the dword of the last traversal pointer (cursor): reproduced
                    if c3 != 0 && exe::national_teams_can_change_squad(this, read_usize(read_usize(j + staff::NATIONAL_JOB) + club::NATION), c3 as u32, read_usize(cursor), 0, 0, 0) != 0 {
                        write_u8(reg + national_squad_record::CALLED_UP_MARK + c3 as usize * 0x14, 0);
                        break;
                    }
                    show_error_at(0xa5b2a4, 0x76b);
                }
            }
            exe::staff_set_squad_flags(j, marca as u32);
            write_usize(j + staff::NATIONAL_JOB, elenco); // cqc12: the called-up player gets the team
            let x = read_u8(j + staff::JOB_FOR_NATION);
            write_u8(j + staff::JOB_FOR_NATION, if x == 5 || x == 0xc { 0xc } else { 0xb });
            let e = read_usize(G_STAFF_STATE_TABLE).wrapping_add(read_usize(j).wrapping_mul(staff_state::SIZE)) + 9;
            write_u8(e, (read_u8(e) as i8).clamp(0, 100) as u8);
        }
        i += 1;
    }
    // fix (DEFEITOS_DO_ORIGINAL 0x76c021): the original posts the call-up news before the duplicates are removed
    // (0x76c060, after the return); with the same player three times its reader hits slot 50 ("news.cpp 7797")
    for i in 0..0x32usize {
        let v = read_usize(elenco + club::SQUAD + 4 * i);
        for j in i + 1..0x32 {
            if v != 0 && read_usize(elenco + club::SQUAD + 4 * j) == v {
                fixed!("0x76c021", "player {:#x} repeated in the call-up of {:#x}: removed before the news", v, elenco);
                write_usize(elenco + club::SQUAD + 4 * j, 0);
            }
        }
    }
    exe::crt_qsort(elenco + club::SQUAD, 0x32, 4, 0x778ef0);
    let key = if p.is_null() { u32::MAX } else { read_usize(p.competition().addr()) as u32 };
    exe::national_teams_post_call_up_news(this, elenco, time, p, key, finais as u32, 0, 0);
    for v in 0..20 {
        let x = exe::tactics_get_selected_player(tactic(), elenco, v, (time) as i32);
        if x != 0 && read_usize(x + staff::NATIONAL_JOB) != elenco {
            exe::tactics_clear_selection_slot(tactic(), elenco, v, time);
        }
    }
}

/// Memory regions the squad selection (`select_squad`) touches: nation record and each scanned reserve player's +0x24..+0x28
/// and +0x5e.
pub(crate) unsafe fn squad_selection_regions(this: usize, nation: usize, t: i8, p: usize) -> Vec<(usize, usize)> {
    let reg = squad_nation_record(this, nation);
    let mut v = vec![(reg, 0x6e)];
    let (lo, hi) = reserve_type_range(t, p);
    for k in lo..=hi {
        for g in 0..4 {
            let (a, ini, fim) = reserve_group(this, reg, k, g);
            for i in 0..(fim - ini).max(0) as usize {
                let j = Staff(read_usize(a + 4 * i));
                if !j.is_null() {
                    v.push((j.addr() + staff::NATIONAL_JOB, 5));
                    v.push((j.addr() + staff::PLAYING_SQUAD, 1));
                }
            }
        }
    }
    v
}

/// Club record of all-star team g ([0x9d00a4] or [0x9d00a8]) in the club table (0x245 bytes).
pub(crate) unsafe fn all_star_club(g: usize) -> usize {
    read_usize(G_CLUB_TABLE).wrapping_add(read_usize(g).wrapping_mul(club::SIZE))
}

/// Returns the national side holding the player from the day before to the day after (a national side fixture in the
/// window, against the given opponent if any, or a call-up already started) or the MLS all-star squad on the game date;
/// writes the comment; otherwise 0 (and 0 for a national side or all-star club). Ret 0x14:
/// `NationalTeams::get_international_duty_club(player, data, club, comentario, opponent)`, from the line-up
/// (`starters`, `select_automatically`), the scouts, the transfers and the screens. With a temporary list
/// (`exe::new_llist`, destroyed at the end by `exe::drop_llist`). Club is a national side
/// (`exe::database_is_national_team`) or one of the all-star teams (id in
/// `G_KEY_CLUB_MLS_ALL_STARS_EAST`/`G_KEY_CLUB_MLS_ALL_STARS_WEST`): 0. The window goes from the day before
/// (`exe::date_sub_days`) to the day after (`exe::date_add_days`). Called-up player (`.national_job()`, the national
/// side): the national side's matches in the window (`FN_FIXTURE_MANAGER_FIND_FIXTURES`, side by bit 4 of
/// `.playing_squad()`: set 1, otherwise 0; the days and years as the original's dwords); with a match and no opponent,
/// or with the opponent (`fixture::COMPETITION` of the match) among them, he is on duty (text 0xa62ff4 into
/// `comentario`, `FN_LANGLIB_SPRINTF`) and returns the national side. With bit 4 set, the call-ups of list `[this]` (+0
/// the national side, +4 the opponent, +8 the date) with his national side (and the opponent, if given) and a date
/// before the requested one: he is in the team (text 0xa62fc8) and returns the national side. Otherwise the all-star
/// team (competition `[G_COMP_OBJECT_TABLE + 4·[KEY_CLUB_COMP_AMERICAN_MLS_ALL_STARS]]`: the match date through record
/// `.round_table()`, day +3 and year +5 + year `.year()`, `exe::new_date`) for a club player (`.club_job()`) of league
/// `KEY_CLUB_COMP_AMERICAN_MAJOR_LEAGUE` (`.division()`), with the date in the window: the 50 names (`club::SQUAD`) of
/// both teams (first `G_KEY_CLUB_MLS_ALL_STARS_WEST`; text 0xa62fa4 into 0xde1f64 if there is a `comentario`).
/// Otherwise 0.
/// Original: `NationalTeams::get_international_duty_club` (0x7757d0, national_teams.cpp, thiscall, ret 0x14).
pub(crate) unsafe extern "thiscall" fn get_international_duty_club(this: usize, player: usize, data: usize, club: usize, comentario: usize,
                                                      opponent: usize) -> usize {
    let player = Staff(player);
    let text: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_LANGLIB_SPRINTF);
    let mut list = [0u8; 0x10];
    let pl = Llist(list.as_mut_ptr() as usize);
    exe::new_llist(pl);
    let sai = |r: usize| -> usize {
        exe::drop_llist(pl);
        r
    };
    if club != 0 {
        if exe::database_is_national_team(club) != 0 {
            return sai(0);
        }
        let id = read_usize(club);
        if id == read_usize(G_KEY_CLUB_MLS_ALL_STARS_EAST) || id == read_usize(G_KEY_CLUB_MLS_ALL_STARS_WEST) {
            return sai(0);
        }
    }
    let (mut lo, mut hi) = ([0u8; 8], [0u8; 8]);
    let (plo, phi) = (lo.as_mut_ptr() as usize, hi.as_mut_ptr() as usize);
    exe::date_sub_days(data, plo, 1); // cpz6: a véspera
    exe::date_add_days(data, phi, 1); // cpz6: o dia seguinte
    let nacional = player.national_job();
    if !nacional.is_null() {
        let without_bit = (player.playing_squad() & 4 == 0) as u32;
        // simplification: the original pushes the side with the high 24 bits of ecx left over; 0x5acbe0 only reads the byte
        let games: unsafe extern "thiscall" fn(usize, u32, u32, u32, u32, u32, usize, u32, u32, u32) -> u32 =
            core::mem::transmute(FN_FIXTURE_MANAGER_FIND_FIXTURES);
        let n = games(read_usize(G_FIXTURE_MANAGER), read_usize(plo) as u32, read_usize(plo + 2) as u32, read_usize(phi) as u32, read_usize(phi + 2) as u32,
            read_usize(nacional.addr()) as u32, pl.addr(), u32::MAX, 0xffff_fffe, (without_bit == 0) as u32);
        let mut servico = false;
        if n as u16 != 0 {
            if opponent == 0 {
                servico = true;
            } else {
                pl.set_cursor(pl.head());
                loop {
                    let j = Fixture(exe::llist_get_next(pl));
                    if j.is_null() {
                        break;
                    }
                    if j.competition().addr() == opponent {
                        servico = true;
                        break;
                    }
                }
            }
        }
        if servico {
            if comentario != 0 {
                text(comentario, 0xa62ff4, 0xad9c64usize);
            }
            covered!("cpz_6 on national team duty");
            return sai(player.national_job().addr()); // cpz6: on national team duty
        }
        let conv = Llist(read_usize(this));
        if !conv.is_null() && without_bit == 0 {
            // (a place of its own: matches played at once read this list)
            let mut node = conv.head();
            while node != 0 {
                let e = read_usize(node + llist_node::DATA);
                node = read_usize(node + llist_node::NEXT);
                if read_usize(e) != read_usize(player.national_job().addr()) {
                    continue;
                }
                if opponent != 0 && read_usize(e + 4) != read_usize(opponent) {
                    continue;
                }
                let (day, year) = (read_u16(e + 8) as i16, read_u16(e + call_up_entry::DUTY_START_DATE + 2));
                let today = read_u16(data + 2);
                if year < today || (year == today && day < read_u16(data) as i16) {
                    if comentario != 0 {
                        text(comentario, 0xa62fc8, 0xad9c64usize);
                    }
                    covered!("cpz_6 in the national team");
                    return sai(player.national_job().addr()); // cpz6: already in the national team
                }
            }
        }
    }
    let comp = Cup(read_usize(read_usize(G_COMP_OBJECT_TABLE).wrapping_add(read_usize(KEY_CLUB_COMP_AMERICAN_MLS_ALL_STARS).wrapping_mul(4))));
    if comp.is_null() {
        return sai(0);
    }
    let reg = comp.round_table();
    let year = (read_u8(reg + 5) as i8 as i16).wrapping_add((comp.year() as u16) as i16) as u16;
    let mut game = [0u8; 8];
    let pj = game.as_mut_ptr() as usize;
    exe::new_date(pj, read_u16(reg + 3) as u32, year as u32);
    let cj = player.club_job();
    if cj.is_null() {
        return sai(0);
    }
    let league = cj.division().addr();
    if league == 0 || read_usize(league) != read_usize(KEY_CLUB_COMP_AMERICAN_MAJOR_LEAGUE) {
        return sai(0);
    }
    let (jd, ja) = (read_u16(pj) as i16, read_u16(pj + 2));
    let (ld, la) = (read_u16(plo) as i16, read_u16(plo + 2));
    if la > ja || (la == ja && ld > jd) {
        return sai(0);
    }
    let (hd, ha) = (read_u16(phi) as i16, read_u16(phi + 2));
    if ha < ja || (ha == ja && hd < jd) {
        return sai(0);
    }
    for i in 0..0x32usize {
        for g in [0x9d00a8usize, G_KEY_CLUB_MLS_ALL_STARS_EAST] {
            if read_usize(all_star_club(g) + club::SQUAD + 4 * i) == player.addr() {
                if comentario != 0 {
                    text(0xde1f64, 0xa62fa4, 0xad9c64usize);
                }
                covered!("cpz_6 all-star team");
                return sai(all_star_club(g));
            }
        }
    }
    sai(0)
}

/// Tells whether the player may play for the manager's national side: nationality, under-21 age, current call-up and
/// the second-nationality rule. Stdcall, ret 8: `national_teams_player_is_eligible(player, manager)`, from the player
/// search (0x7afa70, 0x807450) and from the comparison screen. No player sheet (`.player()`), no national side for the
/// manager (`.national_job()`) or it not being a national side (`exe::database_is_national_team`): 0. Already called up
/// for it: 1. A national side of the second set (`exe::club_is_national_team`, the under-21) and age (`.age()`) above
/// 21: 0. With `.int_apps()` or `extra_flags::PLAYED_U21_INTERNATIONAL` (bit 2) of `staff_state::EXTRA_FLAGS` of the
/// person's 79-byte record (`G_STAFF_STATE_TABLE`), the nationality (`.nation()`) must be that of the national side
/// (`.nation()`); called up for another national side of another nation: 0. The national side's nation must be the
/// first or the second (`.second_nation()`) nationality; if the nation is `KEY_NATION_PORTUGAL` and so is the second:
/// 0. Otherwise 1.
/// Original: `national_teams_player_is_eligible` (0x76d9b0, national_teams.cpp, stdcall, ret 8).
pub(crate) unsafe extern "stdcall" fn national_teams_player_is_eligible(player: usize, manager: usize) -> u32 {
    let manager = Staff(manager);
    let player = Staff(player);
    let sel = manager.national_job();
    if player.player().is_null() || sel.is_null() {
        return 0;
    }
    if exe::database_is_national_team(sel) == 0 {
        return 0;
    }
    if player.national_job() == sel {
        return 1;
    }
    if exe::club_is_national_team(sel) != 0 && (player.age() as u8) as i8 > 0x15 {
        return 0;
    }
    let nation = sel.nation().addr();
    let first = player.nation();
    if player.int_apps() != 0 && first != Nation(nation) {
        return 0;
    }
    let p = read_usize(G_STAFF_STATE_TABLE).wrapping_add(read_usize(player.addr()).wrapping_mul(staff_state::SIZE));
    if read_u8(p + staff_state::EXTRA_FLAGS) & extra_flags::PLAYED_U21_INTERNATIONAL != 0 && player.nation() != Nation(nation) {
        return 0;
    }
    let other = player.national_job();
    if !other.is_null() && other.nation().addr() != nation {
        return 0;
    }
    let first = player.nation();
    if first != Nation(nation) && player.second_nation() != Nation(nation) {
        return 0;
    }
    let x = read_usize(KEY_NATION_PORTUGAL);
    if read_usize(nation) == x {
        let s = player.second_nation();
        if !s.is_null() && read_usize(s.addr()) == x {
            return 0;
        }
    }
    1
}

/// Adds to a list each duty competition it does not yet hold and returns how many were added. Ret 4:
/// `NationalTeams::collect_duty_competitions(out)`, from the scouts (0x7f7010). Without the call-up list `[this]` or
/// without `out`: 0. For each call-up, its competition (+4) goes into `out` (`exe::llist_add_tail`, 4 bytes) if it is
/// not there yet; returns how many were added (byte).
/// Original: `NationalTeams::collect_duty_competitions` (0x775580, national_teams.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn collect_duty_competitions(this: usize, out: usize) -> u8 {
    let out = Llist(out);
    let conv = Llist(read_usize(this));
    if conv.is_null() || out.is_null() {
        return 0;
    }
    let mut n: u8 = 0;
    conv.set_cursor(conv.head());
    let mut e = exe::llist_get_next(read_usize(this));
    while e != 0 {
        out.set_cursor(out.head());
        let mut ja = false;
        loop {
            let x = exe::llist_get_next(out);
            if x == 0 {
                break;
            }
            if read_usize(x) == read_usize(e + 4) {
                ja = true;
                break;
            }
        }
        if !ja {
            (exe::llist_add_tail(out, e + 4, 4) as u32);
            n = n.wrapping_add(1);
        }
        e = exe::llist_get_next(read_usize(this));
    }
    n
}

/// Node values of a linked list (head +2, item +0, next +6) without touching the cursor (+0xa).
pub(crate) unsafe fn national_teams_list_items(list: usize) -> Vec<usize> {
    let mut v = Vec::new();
    let mut in_the = read_usize(list + 2);
    while in_the != 0 {
        v.push(read_usize(in_the));
        in_the = read_usize(in_the + 6);
    }
    v
}

// simplification: 0x775580 appends nodes (allocates): only the original runs. The plan, made earlier through the nodes (without touching the
// cursors): the call-up competitions not yet in `saida`, in order, without repeats; then, the return value
// is how many and the last items of `saida` (4 bytes each) are them.

/// O ensaio do comparador da `select_squads_for_fixture`: a cópia roda sem escolher elenco (`select_squad`), sem dispensar os acima da idade do
/// sub-21 (`release_overage_u21_players`: no ensaio, só o byte +0x6b que ela zera depois da data) e sem apagar repetidos (`national_teams_remove_duplicate_squad_entries`).
pub(crate) static SELECT_SQUADS_DRY_RUN: AtomicBool = AtomicBool::new(false);
/// In the dry run: the copy requested a squad (the comparison is not valid).
pub(crate) static SELECT_SQUADS_REQUESTED_SQUAD: AtomicBool = AtomicBool::new(false);

/// One squad of nation record `reg` (type 0 main, 1 B/Olympic, 2 under-21).
///
/// Today's mark is at `+0x32`/`+0x46`/`+0x5a`, the squad date at `+0x3a`/`+0x4e`/`+0x62`, the called-up mark at
/// `+0x43`/`+0x57`/`+0x6b`. With the squad up to 14 days old (`0x54cdb0` against today) and the mark (and `extra`), it
/// stamps today (`0x417c10`) and moves the squad date up to the match date (`+0x2a`/`+0x28`) if it is earlier;
/// otherwise it requests the squad (`0x76c120` with the nation, the type, today, the match and 0).
pub(crate) unsafe fn refresh_or_select_squad(this: usize, p: Fixture, club: Club, reg: usize, kind: u32, extra: impl FnOnce() -> bool) {
    let base = reg + [0x32usize, 0x46, 0x5a][kind as usize];
    let data = base + 8;
    let d = exe::date_days_since(G_CURRENT_DATE, read_usize(data) as u32, read_usize(data + 4) as u32);
    if d <= 0xe && read_u8(base + 0x11) != 0 && extra() {
        let mut r = [0u8; 8];
        exe::date_operator_3d(base, (r.as_mut_ptr()) as usize, G_CURRENT_DATE);
        let mut game = [0u8; 8];
        exe::new_date((game.as_mut_ptr()) as *mut u8 as usize, (p.day() as i16) as u16 as u32, (p.year() as i16) as u16 as u32);
        let (ra, rd) = (read_i16(data + 2) as u16, read_i16(data) as i16);
        let (ja, jd) = (u16::from_le_bytes([game[2], game[3]]), i16::from_le_bytes([game[0], game[1]]));
        if ra < ja || (ra == ja && rd < jd) {
            core::ptr::copy_nonoverlapping(data as *const u8, r.as_mut_ptr(), 8);
            exe::date_operator_3d(data, (r.as_mut_ptr()) as usize, game.as_ptr() as usize);
        }
        return;
    }
    if SELECT_SQUADS_DRY_RUN.load(Relaxed) {
        SELECT_SQUADS_REQUESTED_SQUAD.store(true, Relaxed);
        return;
    }
    covered!("cpx_13 squad requested");
    exe::nationalteams_select_squad(this, club.nation().addr(), kind, G_CURRENT_DATE, p, 0); // cpx13: o elenco
}

/// Refreshes the B/Olympic (match +0x4e bit 0x100) or U21 (bit 0x200 or B national team) squad for the club side.
pub(crate) unsafe fn refresh_minor_squads(this: usize, p: Fixture, club: Club, reg: usize) {
    let m = (p.squad_rules() as i16) as u16;
    if m & squad_rules::B_SQUAD_MATCH != 0 {
        refresh_or_select_squad(this, p, club, reg, 1, || true);
    } else if m & squad_rules::U21_SQUAD_MATCH != 0 || exe::club_is_national_team(club) != 0 {
        refresh_or_select_squad(this, p, club, reg, 2, || {
            read_usize(p.addr()) == read_usize(KEY_CLUB_COMP_FOOTBALL_TOURNAMENT_OF_THE_OLYMPIC_GAMES) || read_u8(read_usize(club.nation().addr()).wrapping_add(read_usize(this + national_teams_fields::OLYMPIC_NATION_MARKS))) == 0
        });
    }
}

/// Calls release_overage_u21_players, or in dry-run clears the U21 call-up mark (+0x6b) when today is past the U21
/// date.
pub(crate) unsafe fn release_overage_u21(this: usize, club: Club) {
    if !SELECT_SQUADS_DRY_RUN.load(Relaxed) {
        return exe::nationalteams_release_overage_u21_players(this, club.nation().addr());
    }
    let reg = club_nation_record(this, club);
    if exe::date_operator_3e(G_CURRENT_DATE, read_usize(reg + national_squad_record::U21_SQUAD_DATE) as u32, read_usize(reg + national_squad_record::U21_SQUAD_DATE + 4) as u32) != 0 {
        write_u8(reg + national_squad_record::U21_CALLED_UP_MARK, 0);
    }
}

/// Selects the squads for a fixture: from two weeks before the match, for each side, a senior, B/Olympic or under-21
/// squad at most 14 days old and flagged only moves its date up to the match; otherwise asks for a new one
/// (`select_squad`); releases the over-age under-21 players and clears duplicates. Ret 4; SEH frame without a
/// destructor: `NationalTeams::select_squads_for_fixture(p)`: without flag `.home_side_mark()` with bit 1 of
/// `.flags()`, or with a B national side at home (`exe::club_is_national_team`) with bit 2, nothing. Only from two
/// weeks before the match (`exe::date_sub_weeks` over date `.day()`/`.year()`). Home side: outside a B national side,
/// the senior squad (refresh_or_select_squad type 0) and, without bit 2, the release of the under-21 players
/// (`release_overage_u21`) of both nations; the smaller squads (refresh_minor_squads). Away side: the same without the
/// release. Finally deletes the duplicates (`exe::national_teams_remove_duplicate_squad_entries`) of both.
/// Original: `NationalTeams::select_squads_for_fixture` (0x76bab0, national_teams.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn select_squads_for_fixture(this: usize, p: usize) {
    let p = Fixture(p);
    if p.home_side_mark() == 0 && p.flags() & 1 != 0 {
        return;
    }
    if exe::club_is_national_team(p.home_club()) != 0 && p.flags() & 2 != 0 {
        return;
    }
    let mut game = [0u8; 8];
    exe::new_date((game.as_mut_ptr()) as *mut u8 as usize, (p.day() as i16) as u16 as u32, (p.year() as i16) as u16 as u32);
    let (hd, ha) = (read_i16(G_CURRENT_DATE), read_i16(G_CURRENT_DATE_YEAR) as u16);
    let mut r = [0u8; 8];
    let q = exe::date_sub_weeks((game.as_mut_ptr()) as usize, (r.as_mut_ptr()) as *mut [u8; 8], 2); // cpx13: a janela
    let (qa, qd) = (read_i16(q as usize + 2) as u16, read_i16(q as usize));
    if ha < qa || (ha == qa && hd < qd) {
        return;
    }
    let (home, away) = (p.home_club(), p.away_club());
    let reg = club_nation_record(this, home);
    if exe::club_is_national_team(home) == 0 {
        refresh_or_select_squad(this, p, home, reg, 0, || true);
        if p.flags() & 2 == 0 {
            release_overage_u21(this, p.home_club());
            release_overage_u21(this, p.away_club());
        }
    }
    refresh_minor_squads(this, p, home, reg);
    let reg = club_nation_record(this, away);
    if exe::club_is_national_team(away) == 0 {
        refresh_or_select_squad(this, p, away, reg, 0, || true);
    }
    refresh_minor_squads(this, p, away, reg);
    if !SELECT_SQUADS_DRY_RUN.load(Relaxed) {
        exe::national_teams_remove_duplicate_squad_entries(p.home_club().nation().addr());
        exe::national_teams_remove_duplicate_squad_entries(p.away_club().nation().addr());
    }
}

/// Club of the person's contract (`exe::contract_manager_get_contract`, stored in [0xae1080]; club = table + 0x245 x contract +4), or 0.
pub(crate) unsafe fn club_of_person_contract(person: Staff) -> usize {
    let c = exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), person);
    write_usize(G_CONTRACT_LOOKUP_RESULT, c);
    if c == 0 {
        return 0;
    }
    read_usize(G_CLUB_TABLE).wrapping_add(read_usize(c + 4).wrapping_mul(club::SIZE))
}

/// O ensaio do comparador da `national_teams_post_player_called_up_news`: a cópia roda sem entregar a notícia.
pub(crate) static CALLED_UP_NEWS_DRY_RUN: AtomicBool = AtomicBool::new(false);

/// With a human manager at the player's club, sends news item 0x21 (the player, the national side and the slot) to the
/// manager of club `.club_job()` and of the contract club. Stdcall, ret 0xc; SEH frame without a destructor:
/// `national_teams_post_player_called_up_news(player, nation, slot)`: only with a human manager
/// (`FN_NEWS_CLUB_HAS_HUMAN_MANAGER`) at the player's club `.club_job()` or at the contract club (which must exist).
/// News 0x21 (local): 0 the id, 1..3 the `names::ID` of `.first_name()`, `.second_name()`, `.common_name()`; slot 0: 4
/// the senior national side (`exe::database_get_national_team`), 5 = 0; slot 1: the senior side and 1; other: the B
/// team (`exe::database_get_national_u21_team`) and 0. Delivered to the manager (`exe::news_send_to_club_manager`) of
/// `.club_job()`, if any, and to that of the contract club when it is another one.
/// Original: `national_teams_post_player_called_up_news` (0x76fd10, national_teams.cpp, stdcall, ret 0xc).
pub(crate) unsafe extern "stdcall" fn national_teams_post_player_called_up_news(player: usize, nation: usize, slot: u32) {
    let player = Staff(player);
    let human: unsafe extern "stdcall" fn(usize) -> u32 = core::mem::transmute(FN_NEWS_CLUB_HAS_HUMAN_MANAGER);
    let c39 = player.club_job();
    if c39.is_null() || human(c39.addr()) == 0 {
        if club_of_person_contract(player) == 0 {
            return;
        }
        if human(club_of_person_contract(player)) == 0 {
            return;
        }
    }
    covered!("cpx_13 call-up news");
    let mut local = [0u32; 0x38]; // the local news item (0xe0 bytes)
    let n = local.as_mut_ptr() as usize;
    exe::new_newsitem(n, 0x21, 0);
    exe::newsitem_set_slot(n, 0, read_usize(player.addr()) as u32);
    exe::newsitem_set_slot(n, 1, read_usize(player.first_name() + names::ID) as u32);
    exe::newsitem_set_slot(n, 2, read_usize(player.second_name() + names::ID) as u32);
    exe::newsitem_set_slot(n, 3, read_usize(player.common_name() + names::ID) as u32);
    match slot as u8 {
        0 => {
            exe::newsitem_set_slot(n, 4, read_usize(exe::database_get_national_team(nation)) as u32);
            exe::newsitem_set_slot(n, 5, 0);
        }
        1 => {
            exe::newsitem_set_slot(n, 4, read_usize(exe::database_get_national_team(nation)) as u32);
            exe::newsitem_set_slot(n, 5, 1);
        }
        _ => {
            exe::newsitem_set_slot(n, 4, read_usize(exe::database_get_national_u21_team(nation)) as u32);
            exe::newsitem_set_slot(n, 5, 0);
        }
    }
    let news = read_usize(G_NEWS);
    let c39 = player.club_job();
    if !c39.is_null() && !CALLED_UP_NEWS_DRY_RUN.load(Relaxed) {
        exe::news_send_to_club_manager(news, n, c39);
    }
    if club_of_person_contract(player) == player.club_job().addr() {
        return;
    }
    let c = club_of_person_contract(player);
    if !CALLED_UP_NEWS_DRY_RUN.load(Relaxed) {
        exe::news_send_to_club_manager(news, n, c);
    }
}

// simplification: the cup’s virtual +0x44 appends records to people and the news goes to the managers’ inboxes (they allocate): only
// the original; the copy takes the branch.

/// The comparer's dry run of `record_international_result`: the copy runs without the FIFA ranking (`exe::fifa_rankings_record_match_result`, adds points to the history),
/// without the first call-up (`add_first_cap_record`, goes to the file), without the national-team match in the transfer record
/// (`record_international_appearance`) and without the news item to the clubs (`send_club_international_report_news`, allocates).
pub(crate) static INTERNATIONAL_RESULT_DRY_RUN: AtomicBool = AtomicBool::new(false);

/// Lineup slot k (0..20) of side in match summary m: m + 0x625 x side + 0x190 + 0x49 x k.
pub(crate) fn lineup_slot(m: usize, side: usize, k: usize) -> usize {
    let side = MatchRecord(side);
    m.wrapping_add(match_record::SIDE_SIZE * side.addr() + match_record::ROW_STAFF_ID + match_record_row::SIZE * k)
}

/// Person in a lineup slot if it counts (id != -1 and starter, or sub who came on) and is in range of the staff table.
pub(crate) unsafe fn lineup_slot_person(slot: usize, k: usize) -> Option<usize> {
    let slot = MatchRecordRow(slot);
    let id = read_usize(slot.addr()) as i32;
    if id == -1 || (k >= 11 && (slot.minute_on() as u8) == 0xff) {
        return None;
    }
    let p = read_usize(G_STAFF_TABLE).wrapping_add((id as usize).wrapping_mul(staff::SIZE));
    if p != 0 && read_usize(p) as i32 >= read_usize(G_STAFF_COUNT) as i32 {
        return None;
    }
    Some(p)
}

/// The person's 79-byte general state record in [0xae2d0c].
pub(crate) unsafe fn national_teams_staff_state_record(p: usize) -> usize {
    read_usize(G_STAFF_STATE_TABLE).wrapping_add(read_usize(p).wrapping_mul(staff_state::SIZE))
}

/// National-teams record of the club's nation: [this+4] + 0x6e x id.
pub(crate) unsafe fn club_nation_record(this: usize, club: Club) -> usize {
    read_usize(this + national_teams_fields::NATION_RECORDS).wrapping_add(read_usize(club.nation().addr()).wrapping_mul(0x6e))
}

/// If the person's second nation (+0x1e) is the club's nation, makes it the first (+0x1a) and the old first the second.
pub(crate) unsafe fn swap_to_club_nation(p: Staff, club: Club) {
    if club.nation() == p.second_nation() {
        p.set_second_nation(p.nation());
        p.set_nation(club.nation());
    }
}

/// For both sides: increments the nation's match count (+2 of its record) and calls f(club, slot, k, person) for each
/// counting lineup person.
pub(crate) unsafe fn for_each_lineup_person(this: usize, p: Fixture, m: usize, mut f: impl FnMut(usize, usize, usize, usize)) {
    for side in 0..2usize {
        let club = read_usize(p.addr() + if side == 0 { 0x1c } else { 0x20 });
        let games = (club_nation_record(this, Club(club)) + 2) as *mut i16;
        core::ptr::write_unaligned(games, core::ptr::read_unaligned(games).wrapping_add(1));
        for k in 0..20usize {
            let slot = lineup_slot(m, side, k);
            if let Some(person) = lineup_slot_person(slot, k) {
                f(club, slot, k, person);
            }
        }
    }
}

/// Records a result between two national sides: by competition, marks the general record, swaps the nationality or, in
/// real internationals, counts each nation's match, scores the FIFA ranking and adds caps and goals to everyone who
/// played; clears the type's +0x44 on its date and sends the news to the clubs. Ret 8:
/// `NationalTeams::record_international_result(p, m)`: only between two national sides
/// (`exe::database_is_national_team`). By the fixture's competition (`.competition()`): that of
/// `KEY_CLUB_COMP_B_INTERNATIONAL` marks `staff_state::B_INTERNATIONAL_PLAYED` = 1 in the general record of those who
/// played; that of `KEY_CLUB_COMP_UNDER_21_INTERNATIONAL` sets `extra_flags::PLAYED_U21_INTERNATIONAL` (bit 2) of
/// `staff_state::EXTRA_FLAGS` and swaps the nation (+0x1a/+0x1e, `swap_to_club_nation`); that of
/// `KEY_CLUB_COMP_FOOTBALL_TOURNAMENT_OF_THE_OLYMPIC_GAMES` nothing; the others: the FIFA ranking
/// (`exe::fifa_rankings_record_match_result` on `national_teams_fields::FIFA_RANKING`) and, for those who played, the
/// first call-up (`exe::staff_records_add_first_cap_record` with the opponent, if `staff::INT_APPS` = 0, after the
/// nation swap), a cap (`staff::INT_APPS`) and the goals (`staff::INT_GOALS` += `.goals()` of the slot) for the
/// national side and the match in the record (`exe::transfer_manager_record_international_appearance` with the nation's
/// number of matches); only in this branch, each side's nation match count (+2 of the nation record) goes up, before
/// its players. Then, per side: the type (1 if `.home_side_mark()` = 0; otherwise 2 for the second team
/// `exe::club_is_national_team`, otherwise 0); on the type's date (`national_squad_record::SQUAD_DATE` + 20 × type,
/// `exe::date_operator_3d_3d` with today's) zeroes +0x44 + 20 × type; the news to the clubs
/// (`exe::nationalteams_send_club_international_report_news`) with the star player (slot `match_record::HOME_CAPTAIN`)
/// and the list of those who played. No SEH, no box, no random draw.
/// Original: `NationalTeams::record_international_result` (0x76b600, national_teams.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn record_international_result(this: usize, p: usize, m: usize) {
    let p = Fixture(p);
    if exe::database_is_national_team(p.home_club()) == 0 || exe::database_is_national_team(p.away_club()) == 0 {
        return;
    }
    let comp = read_usize(p.competition().addr());
    if comp == read_usize(KEY_CLUB_COMP_B_INTERNATIONAL) {
        for_each_lineup_person(this, p, m, |_, _, _, person| *((national_teams_staff_state_record(person) + staff_state::B_INTERNATIONAL_PLAYED) as *mut u8) = 1);
    } else if comp == read_usize(KEY_CLUB_COMP_UNDER_21_INTERNATIONAL) {
        for_each_lineup_person(this, p, m, |club, _, _, person| {
            *((national_teams_staff_state_record(person) + staff_state::EXTRA_FLAGS) as *mut u8) |= extra_flags::PLAYED_U21_INTERNATIONAL;
            swap_to_club_nation(Staff(person), Club(club));
        });
    } else if comp != read_usize(KEY_CLUB_COMP_FOOTBALL_TOURNAMENT_OF_THE_OLYMPIC_GAMES) {
        if !INTERNATIONAL_RESULT_DRY_RUN.load(Relaxed) {
            exe::fifa_rankings_record_match_result(read_usize(this + national_teams_fields::FIFA_RANKING), p);
        }
        for side in 0..2usize {
            let club = read_usize(p.addr() + if side == 0 { 0x1c } else { 0x20 });
            let games = (club_nation_record(this, Club(club)) + 2) as *mut i16;
            core::ptr::write_unaligned(games, core::ptr::read_unaligned(games).wrapping_add(1));
            for k in 0..20usize {
                let slot = MatchRecordRow(lineup_slot(m, side, k));
                let id = read_usize(slot.addr()) as i32;
                if id == -1 {
                    continue;
                }
                if k >= 11 && (slot.minute_on() as u8) == 0xff { // cpw12: the substitute who did not come on
                    covered!("cpw_12 reserve not coming on");
                    continue;
                }
                let person = read_usize(G_STAFF_TABLE).wrapping_add((id as usize).wrapping_mul(staff::SIZE));
                if person != 0 && read_usize(person) as i32 >= read_usize(G_STAFF_COUNT) as i32 {
                    continue;
                }
                if read_u8(person + staff::INT_APPS) == 0 {
                    swap_to_club_nation(Staff(person), Club(club));
                    let opponent = if club == p.home_club().addr() { p.away_club() } else { p.home_club() };
                    if !INTERNATIONAL_RESULT_DRY_RUN.load(Relaxed) {
                        exe::staff_records_add_first_cap_record(read_usize(G_STAFF_RECORDS), person, opponent);
                    }
                }
                covered!("cpw_12 national team match");
                // fix (DEFEITOS_DO_ORIGINAL staff +0x22, +0x23): the caps and goals are unsigned bytes added without a
                // test and went back to 0 after 255; as cm0102-bosman-edition does, they stop at 255
                let (apps, goals) = (read_u8(person + staff::INT_APPS), read_u8(person + staff::INT_GOALS));
                if apps == 0xff || goals.checked_add(slot.goals()).is_none() {
                    fixed!("staff +0x22", "caps {} / goals {} + {} stop at 255", apps, goals, slot.goals());
                }
                write_u8(person + staff::INT_APPS, apps.saturating_add(1)); // cpw12: one match
                write_u8(person + staff::INT_GOALS, goals.saturating_add(slot.goals())); // cpw12: os gols
                if !INTERNATIONAL_RESULT_DRY_RUN.load(Relaxed) {
                    // the original pushes edx with the short of the matches below and the high part of 55 × nation id
                    let id_nation = read_usize(read_usize(club + club::NATION)) as u32;
                    let n = core::ptr::read_unaligned(games) as u16 as u32;
                    exe::transfer_manager_record_international_appearance(read_usize(G_TRANSFER_MANAGER), person, (id_nation.wrapping_mul(0x37) & 0xffff_0000) | n);
                }
            }
        }
    }
    for side in 0..2usize {
        let club = read_usize(p.addr() + if side == 0 { 0x1c } else { 0x20 });
        let b = p.home_side_mark() == 0;
        let kind: usize = if exe::club_is_national_team(club) == 0 { if b { 1 } else { 0 } } else if b { 1 } else { 2 };
        let reg = club_nation_record(this, Club(club)) + 20 * kind;
        if exe::date_operator_3d_3d(reg + national_squad_record::SQUAD_DATE, read_usize(G_CURRENT_DATE) as u32, read_usize(G_CURRENT_DATE_LEAP) as u32) != 0 {
            write_u8(reg + national_squad_record::SQUAD_SELECTED, 0);
        }
        let mut list = [0usize; 20];
        let mut q = 0usize;
        for k in 0..20usize {
            if let Some(person) = lineup_slot_person(lineup_slot(m, side, k), k) {
                list[q] = person;
                q += 1;
            }
        }
        let highlight_k = read_i8(m + match_record::SIDE_SIZE * side + match_record::HOME_CAPTAIN) as isize;
        let highlight_id = read_usize((m + match_record::SIDE_SIZE * side + match_record::ROW_STAFF_ID) .wrapping_add(match_record_row::SIZE * highlight_k as usize));
        let highlight = read_usize(G_STAFF_TABLE).wrapping_add(highlight_id.wrapping_mul(staff::SIZE));
        if !INTERNATIONAL_RESULT_DRY_RUN.load(Relaxed) {
            // simplification: the original pushes the count in a dword of the local with only the low byte written; 0x7706c0 reads the byte
            exe::nationalteams_send_club_international_report_news(this, club, p, m, highlight, list.as_mut_ptr(), q as u32);
        }
    }
}

/// Regions `record_international_result` writes: each side's nation record fields and, per lineup person in range, staff +0x1a..+0x24 and
/// state record +0xc/+0xd.
pub(crate) unsafe fn caps_update_regions(this: usize, p: Fixture, m: usize) -> Vec<(usize, usize)> {
    let mut reg = Vec::new();
    for side in 0..2usize {
        let club = read_usize(p.addr() + if side == 0 { 0x1c } else { 0x20 });
        let r = club_nation_record(this, Club(club));
        reg.extend([(r + 2, 2), (r + national_squad_record::SQUAD_SELECTED, 1), (r + national_squad_record::B_SQUAD_SELECTED, 1), (r + national_squad_record::U21_SQUAD_SELECTED, 1)]);
        for k in 0..20usize {
            let slot = lineup_slot(m, side, k);
            let id = read_usize(slot) as i32;
            if id == -1 {
                continue;
            }
            let person = Staff(read_usize(G_STAFF_TABLE).wrapping_add((id as usize).wrapping_mul(staff::SIZE)));
            if !person.is_null() && (read_usize(person.addr()) as i32) < read_usize(G_STAFF_COUNT) as i32 {
                reg.push((person.addr() + staff::NATION, 10));
                reg.push((national_teams_staff_state_record(person.addr()) + staff_state::EXTRA_FLAGS, 2));
            }
        }
    }
    reg
}

/// Writes the squad name (Main, B, Under 21 or Under 23), in lower case when asked. Ret 0x14; `this` is not read:
/// `NationalTeams::format_squad_label(kind, sub23, out, size, minusculo)`: size below 20: the error box
/// (`national_teams.cpp 7320`) and 0 (the original leaves the message box's eax, which no caller reads). Writes
/// (`FN_LANGLIB_SPRINTF`) the squad name: type 0 "Main", 1 "'B'", others "Under 23" (with `sub23`) or "Under 21"; with
/// `minusculo` = 1, in lower case.
/// Original: `NationalTeams::format_squad_label` (0x775610, national_teams.cpp, thiscall, ret 0x14).
pub(crate) unsafe extern "thiscall" fn format_squad_label(_this: usize, kind: u32, sub23: u32, out: usize, size: i32, minusculo: u32) -> u32 {
    if size < 0x14 {
        show_error_at(NATIONAL_TEAMS_CPP, 0x1c98);
        return 0;
    }
    let text: unsafe extern "C" fn(usize, usize, ...) -> u32 = core::mem::transmute(FN_LANGLIB_SPRINTF);
    let s = match (minusculo as u8 == 1, kind as u8, sub23 != 0) {
        (true, 0, _) => 0x9cd9b4,
        (true, 1, _) => 0xa62fa0,
        (true, _, true) => 0xa62f94,
        (true, _, false) => 0xa62f88,
        (false, 0, _) => 0xa62f80,
        (false, 1, _) => 0xa62fa0,
        (false, _, true) => 0xa62f74,
        (false, _, false) => 0xa62f68,
    };
    text(out, s)
}

/// Nation's record in the national-teams manager: [this+4] + 0x6e x id (signed).
pub(crate) unsafe fn nation_record(this: usize, nation: usize) -> usize {
    read_usize(this + national_teams_fields::NATION_RECORDS).wrapping_add((read_usize(nation) as i32).wrapping_mul(0x6e) as usize)
}

/// Call-up type of the player in the national side: 2 for second national teams (`exe::club_is_national_team`), else bit 3 of squad marks
/// (+0x5e).
pub(crate) unsafe fn call_up_type(club: Club, p: Staff) -> u8 {
    if exe::club_is_national_team(club) != 0 {
        2
    } else {
        (p.playing_squad() >> 3) & 1 // cpv11: o tipo pelas marcas
    }
}

/// Writes news slots 0..3: the player id and the +0x33 keys of his +4, +8 and +0xc pointers.
pub(crate) unsafe fn set_news_player_slots(n: usize, p: usize) {
    exe::newsitem_set_slot(n, 0, read_usize(p) as u32);
    for k in 0..3usize {
        exe::newsitem_set_slot(n, 1 + k as i8, read_usize(read_usize(p + 4 + 4 * k) + names::ID) as u32);
    }
}

/// Writes news slot 6: severity category of the player's injury (`exe::injury_get_type_category` over the injury type), or 0.
pub(crate) unsafe fn set_news_injury_severity(n: usize, p: usize) {
    let v = if exe::injury_get_player_injury(read_usize(G_INJURY), p) != 0 {
        let t = read_u8(exe::injury_get_player_injury(read_usize(G_INJURY), p)) as i8;
        exe::injury_get_type_category(read_usize(G_INJURY), t) as i8 as i32
    } else {
        0
    };
    exe::newsitem_set_slot(n, 6, v as u32);
}

/// Club of the player's contract (`exe::contract_manager_get_contract`, cached in [0xae1080]; 0x245-byte records), or 0.
pub(crate) unsafe fn club_of_player_contract(p: Staff) -> usize {
    let c = exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), p);
    write_usize(G_CONTRACT_LOOKUP_RESULT, c);
    if c == 0 {
        0
    } else {
        read_usize(G_CLUB_TABLE).wrapping_add(read_usize(c + 4).wrapping_mul(club::SIZE))
    }
}

/// Withdraws an injured player: with 14 or more injury days, removes the call-up from the national tactics and squad;
/// before the squad date, tells his club, opens the slot and calls up a replacement or asks the human manager. Ret 8:
/// `NationalTeams::withdraw_injured_player(p, days_arg)`: with 14 or more days of injury, the called-up player
/// (`.job_for_nation()` = `job_kind::PLAYER`, 0xb) of the national side's club (`.national_job()`) leaves: with an
/// injury of type 0x51 he only leaves the tactic (`exe::tactics_remove_player_from_selection`, twice) and the squad
/// (`exe::nationalteams_remove_player_from_squad`). Otherwise, only before the type's date
/// (`national_squad_record::SQUAD_DATE` of the type record: `[this+4]` + 0x6e × nation id + 20 × type;
/// `exe::date_operator_3e` over `G_CURRENT_DATE`) and if list `[this]` does not have the club with a date already past:
/// the news to his club (`exe::national_teams_post_player_withdrawn_news`), the removal, the type's open slots (+0x45)
/// go up 1, the level (`exe::national_teams_get_position_group`) and, if the national side's manager is human and
/// decides (`exe::human_manager_is_human_club`, `exe::human_manager_controls_all_national_teams`), the request for a
/// replacement (`exe::national_teams_post_replacement_needed_news`); otherwise the replacement
/// (`exe::nationalteams_call_up_replacement`) and the repeated call-ups deleted
/// (`exe::national_teams_remove_duplicate_squad_entries`). Without a club: the error box (`national_teams.cpp 7685`)
/// and nothing else.
/// Original: `NationalTeams::withdraw_injured_player` (0x775cd0, national_teams.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn withdraw_injured_player(this: usize, p: usize, days_arg: u32) {
    let p = Staff(p);
    let days = days_arg as u16 as i16;
    if days < 0xe { // cpv11: the day limit
        return;
    }
    let club = p.national_job();
    if club.is_null() {
        return show_error_at(NATIONAL_TEAMS_CPP, 0x1e05);
    }
    if p.job_for_nation() != job_kind::PLAYER {
        return;
    }
    let nation = club.nation().addr();
    let rec = nation_record(this, nation);
    // simplification: the original pushes the local’s dword with the type only in the low byte (the others are stack leftovers); the
    // calls read only the byte
    let kind = call_up_type(club, p);
    let inj = exe::injury_get_player_injury(read_usize(G_INJURY), p);
    if inj != 0 && read_u8(inj) == 0x51 {
        covered!("cpv_11 illness");
        exe::tactics_remove_player_from_selection(read_usize(G_TACTICS), club, p, 1, 1);
        exe::tactics_remove_player_from_selection(read_usize(G_TACTICS), club, p, 0, 1);
        exe::nationalteams_remove_player_from_squad(this, nation, kind as u32, p);
        return;
    }
    let slot = rec.wrapping_add((kind as i8 as i32 * 20) as usize);
    if exe::date_operator_3e(slot + national_squad_record::SQUAD_DATE, read_usize(G_CURRENT_DATE) as u32, read_usize(G_CURRENT_DATE_LEAP) as u32) == 0 {
        return;
    }
    let list = Llist(read_usize(this));
    if !list.is_null() {
        list.set_cursor((list.head() as u32) as usize);
        let mut e = exe::llist_get_next(read_usize(this));
        while e != 0 {
            if read_usize(e) == read_usize(club.addr()) && exe::date_operator_3e(G_CURRENT_DATE, read_usize(e + 8) as u32, read_usize(e + 0xc) as u32) != 0 {
                return;
            }
            e = exe::llist_get_next(read_usize(this));
        }
    }
    if days < 0x1c {
        covered!("cpv_11 injury of 14 to 27 days");
    }
    exe::national_teams_post_player_withdrawn_news(this, p, nation, kind as u32);
    exe::tactics_remove_player_from_selection(read_usize(G_TACTICS), club, p, 1, 1);
    exe::tactics_remove_player_from_selection(read_usize(G_TACTICS), club, p, 0, 1);
    if kind != 2 {
        covered!("cpv_11 type by flags");
    }
    exe::nationalteams_remove_player_from_squad(this, nation, kind as u32, p);
    let a = (slot + national_squad_record::OPEN_SLOTS) as *mut u8;
    *a = (*a).wrapping_add(1);
    // the base goes in the original’s eax: the slot address with the low byte replaced by (tipo == 2)
    let level = exe::national_teams_get_position_group(p, rec, (slot as u32 & !0xff) | (kind == 2) as u32);
    // the level’s local is the record’s with the low byte replaced (only the byte is read)
    let level = (rec as u32 & !0xff) | level as u32;
    let pede = 'decide: {
        if exe::human_manager_is_human_club(club, 0, 1, 0, 0) == 0 {
            if club.manager().addr() != 0 || exe::human_manager_is_human_club(exe::database_get_national_team(nation), 0, 1, 0, 0) == 0 {
                break 'decide false;
            }
        }
        let t = read_usize(exe::database_get_national_team(nation) + club::MANAGER);
        kind == 0 || exe::human_manager_controls_all_national_teams(read_usize(G_HUMAN_MANAGER), t, core::ptr::null_mut()) != 0
    };
    if pede {
        covered!("cpv_11 replacement request");
        exe::national_teams_post_replacement_needed_news(this, p, nation, kind as u32, level);
        return;
    }
    covered!("cpv_11 replacement");
    exe::nationalteams_call_up_replacement(this, nation, kind as u32, level, p); // cpv11: o substituto
    exe::national_teams_remove_duplicate_squad_entries(nation);
}

/// Read-only plan of what `withdraw_injured_player` will do for the player: 0 nothing, 1 illness (just leaves), 2 leaves with news.
pub(crate) unsafe fn release_plan(this: usize, p: Staff, days: u32) -> u8 {
    if (days as u16 as i16) < 0xe || p.job_for_nation() != job_kind::PLAYER {
        return 0;
    }
    let club = p.national_job();
    let kind = call_up_type(club, p);
    let inj = exe::injury_get_player_injury(read_usize(G_INJURY), p);
    if inj != 0 && read_u8(inj) == 0x51 {
        return 1;
    }
    let slot = nation_record(this, club.nation().addr()).wrapping_add((kind as i8 as i32 * 20) as usize);
    if exe::date_operator_3e(slot + national_squad_record::SQUAD_DATE, read_usize(G_CURRENT_DATE) as u32, read_usize(G_CURRENT_DATE_LEAP) as u32) == 0 {
        return 0;
    }
    let list = read_usize(this);
    if list != 0 {
        let mut in_the = read_usize(list + 2);
        while in_the != 0 {
            let e = read_usize(in_the);
            if e == 0 {
                break;
            }
            if read_usize(e) == read_usize(club.addr()) && exe::date_operator_3e(G_CURRENT_DATE, read_usize(e + 8) as u32, read_usize(e + 0xc) as u32) != 0 {
                return 0;
            }
            in_the = read_usize(in_the + 6);
        }
    }
    2
}

/// Builds news item 0x20 (the player left the national squad injured) and delivers it to his club and his contract club
/// when human-managed. Ret 0xc; SEH frame without a destructor; `this` is not read:
/// `national_teams_post_player_withdrawn_news(p, nation, kind)`: if the player's club (`.club_job()`) or the contract
/// club (`club_of_player_contract`) has a human manager (`FN_NEWS_CLUB_HAS_HUMAN_MANAGER`), builds news 0x20 in a local
/// (`exe::new_newsitem` with 0): data 0..3 the player and those of +4/+8/+0xc, 4 the national side's id (senior
/// `exe::database_get_national_team` in types 0 and 1, otherwise `exe::database_get_national_u21_team`), 5 = (type ==
/// 1), 6 the injury severity; delivers it to club `.club_job()` and, if it is another one, to the contract club
/// (`exe::news_send_to_club_manager`).
/// Original: `national_teams_post_player_withdrawn_news` (0x76f7d0, national_teams.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn national_teams_post_player_withdrawn_news(_this: usize, p: usize, nation: usize, kind: u32) {
    let p = Staff(p);
    let human: unsafe extern "stdcall" fn(usize) -> u32 = core::mem::transmute(FN_NEWS_CLUB_HAS_HUMAN_MANAGER);
    if p.club_job().is_null() || human(p.club_job().addr()) == 0 {
        if club_of_player_contract(p) == 0 {
            return;
        }
        if human(club_of_player_contract(p)) == 0 {
            return;
        }
    }
    covered!("cpv_11 departure news");
    let mut local = [0u32; 0x38];
    let n = local.as_mut_ptr() as usize;
    exe::new_newsitem(n, 0x20, 0);
    set_news_player_slots(n, p.addr());
    let (sel, um) = match kind as u8 {
        0 => (exe::database_get_national_team(nation), 0),
        1 => (exe::database_get_national_team(nation), 1),
        _ => (exe::database_get_national_u21_team(nation), 0),
    };
    exe::newsitem_set_slot(n, 4, read_usize(sel) as u32);
    exe::newsitem_set_slot(n, 5, um);
    set_news_injury_severity(n, p.addr());
    let news = read_usize(G_NEWS);
    if !p.club_job().is_null() {
        exe::news_send_to_club_manager(news, n, p.club_job());
    }
    if club_of_player_contract(p) != p.club_job().addr() {
        exe::news_send_to_club_manager(news, n, club_of_player_contract(p));
    }
}

/// Builds news item 0x22 (a replacement is needed) with the team, squad count, level and type, and delivers it to the
/// national side's human manager. Ret 0x10; SEH frame without a destructor; `this` is not read:
/// `national_teams_post_replacement_needed_news(p, nation, kind, level)`: news 0x22 to the national side's manager:
/// data 0..3 the player, 4 the team id (type 1: senior with flag 8 and 5 = 1; type 0: senior, otherwise the under-21
/// `exe::database_get_national_u21_team`, flag 4 and 5 = 0), 6 the injury severity, 7 = 0, 8 those in the squad with
/// the flag (`exe::database_count_club_squad`), 9 the level, 0xa the type and 0xb the nation id. Delivered to the team
/// if its manager is human (`exe::human_manager_is_human_club`), otherwise to the senior side if its manager is.
/// Original: `national_teams_post_replacement_needed_news` (0x7701f0, national_teams.cpp, thiscall, ret 0x10).
pub(crate) unsafe extern "thiscall" fn national_teams_post_replacement_needed_news(_this: usize, p: usize, nation: usize, kind: u32, level: u32) {
    covered!("cpv_11 request news");
    let (time, um, marca) = match kind as u8 {
        0 => (exe::database_get_national_team(nation), 0u32, 4u32),
        1 => (exe::database_get_national_team(nation), 1, 8),
        _ => (exe::database_get_national_u21_team(nation), 0, 4),
    };
    let mut local = [0u32; 0x38];
    let n = local.as_mut_ptr() as usize;
    exe::new_newsitem(n, 0x22, 0);
    set_news_player_slots(n, p);
    exe::newsitem_set_slot(n, 4, read_usize(time) as u32);
    exe::newsitem_set_slot(n, 5, um);
    set_news_injury_severity(n, p);
    exe::newsitem_set_slot(n, 7, 0);
    // simplification: the mark goes in a dword of the local with only the low byte written; 0x53c590 reads only the byte
    exe::newsitem_set_slot(n, 8, exe::database_count_club_squad(time, marca, 0) as i8 as i32 as u32);
    exe::newsitem_set_slot(n, 9, level as u8 as i8 as i32 as u32);
    exe::newsitem_set_slot(n, 0xa, kind as u8 as i8 as i32 as u32);
    exe::newsitem_set_slot(n, 0xb, read_usize(nation) as u32);
    let news = read_usize(G_NEWS);
    if exe::human_manager_is_human_club(time, 0, 1, 0, 0) != 0 {
        exe::news_send_to_club_manager(news, n, time);
    } else if exe::human_manager_is_human_club(exe::database_get_national_team(nation), 0, 1, 0, 0) != 0 {
        exe::news_send_to_club_manager(news, n, exe::database_get_national_team(nation));
    }
}

/// Writes the national team name (`club_get_national_team_name`) into buf and returns the grammar byte (+0x52).
pub(crate) unsafe fn national_team_name(team: Club, second: u32, buf: &mut [u8; 0x48]) -> i32 {
    let name: unsafe extern "C" fn(usize, u32, *mut u8, u32, u32, u32) -> u32 = core::mem::transmute(FN_CLUB_GET_NATIONAL_TEAM_NAME);
    name(team.addr(), second, buf.as_mut_ptr(), 0x47, 2, 1);
    team.short_gender_name() as i8 as i32
}

/// Tells whether the player may join or leave the squad now (retired, other nation, full squad, injured, squad window,
/// date and match day, human manager) and writes the reason. Ret 0x18; SEH frame with the local list of the match
/// search: `national_teams_can_change_squad(nation, kind, p, entrando, msg, size)`: a player (if any) retired from the
/// national side (`exe::staff_dislikes_club`) or from a club of another nation cannot change (0). The team of the type
/// (0 and 1 the senior side, type 1 with flag 8 and the second team; otherwise the under-21
/// `exe::database_get_national_u21_team`, flag 4). Joining (`entrando`): a full squad (`exe::database_count_club_squad`
/// against +0x42 of the type record) or an injured player (`exe::injury_get_player_injury_status` = 2) cannot change.
/// Can change (1): joining with open slots (+0x45), the type with no window (+0x44 = 0), the type's date
/// (`national_squad_record::SQUAD_DATE`) already past or, on the day itself, a team match today
/// (`FN_FIXTURE_MANAGER_SCAN_FIXTURES` into a local list); in types 1 and 2 with a human manager who decides
/// (`exe::human_manager_is_human_club`), also when list `[this]` does not have the team with a past date and he does
/// not allow it (`exe::human_manager_controls_all_national_teams`). The reasons go to `msg` (`FN_LANGLIB_SPRINTF`).
/// Without a nation (error box `national_teams.cpp 2510`), or `msg` with fewer than 0x32 bytes (`2520`): 1.
/// Original: `national_teams_can_change_squad` (0x76db00, national_teams.cpp, thiscall, ret 0x18).
pub(crate) unsafe extern "thiscall" fn national_teams_can_change_squad(this: usize, nation: usize, kind: u32, p: usize, entrando: u32, msg: usize, size: i32) -> u32 {
    let p = Staff(p);
    if nation == 0 {
        show_error_at(NATIONAL_TEAMS_CPP, 0x9ce);
        return 1;
    }
    if msg != 0 && size < 0x32 {
        show_error_at(NATIONAL_TEAMS_CPP, 0x9d8);
        return 1;
    }
    let text: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_LANGLIB_SPRINTF);
    if !p.is_null() {
        if exe::staff_dislikes_club(p, exe::database_get_national_team(p.nation())) != 0 { // cpv12: aposentado
            covered!("cpv_12 retired");
            if msg != 0 {
                let mut name = [0u8; 0x12c];
                exe::database_format_staff_name(p, (name.as_mut_ptr()) as *mut u8 as usize, 0x12c, 1);
                text(msg, 0xa5b4c8, name.as_ptr());
            }
            return 0;
        }
        let c = p.national_job();
        if !c.is_null() && c.nation().addr() != nation {
            if msg != 0 {
                let mut name = [0u8; 0x12c];
                exe::database_format_staff_name(p, (name.as_mut_ptr()) as *mut u8 as usize, 0x12c, 1);
                let other = p.national_job().nation();
                let g = other.short_gender_name() as i8 as i32;
                text(msg, 0xa5b460, g, g, name.as_ptr(), other.addr() + nation::SHORT_NAME);
            }
            return 0;
        }
    }
    let s = kind as u8;
    // the flag goes in the local [esp+0x1c] only in the low byte (the rest is stack leftover); 0x53c590 reads only the byte
    let (time, segundo, marca) = match s {
        0 => (exe::database_get_national_team(nation), 0u32, 4u32),
        1 => (exe::database_get_national_team(nation), 1, 8),
        _ => (exe::database_get_national_u21_team(nation), 0, 4),
    };
    let mut manager = read_usize(exe::database_get_national_team(nation) + club::MANAGER);
    if exe::human_manager_is_human_club(exe::database_get_national_team(nation), 0, 1, 0, 0) == 0 {
        manager = 0;
    }
    let rec = read_usize(this + national_teams_fields::NATION_RECORDS).wrapping_add((read_usize(nation) as i32).wrapping_mul(0x6e) as usize);
    let e = rec.wrapping_add((s as i8 as i32 * 20) as usize);
    if entrando != 0 {
        let ceiling = read_u8(e + national_squad_record::MAX_SQUAD_SIZE) as i8;
        if (exe::database_count_club_squad(time, marca, 0) as i8) >= ceiling {
            if msg != 0 {
                let mut buf = [0u8; 0x48];
                let g = national_team_name(Club(time), segundo, &mut buf);
                text(msg, 0xa5b3e0, g, g, ceiling as i32, buf.as_ptr());
            }
            return 0;
        }
        if exe::injury_get_player_injury_status(read_usize(G_INJURY), p) == 2 {
            if msg != 0 {
                text(msg, 0xa5b3bc);
            }
            return 0;
        }
    }
    if read_u8(e + national_squad_record::OPEN_SLOTS) != 0 && entrando != 0 {
        return 1;
    }
    if read_u8(e + national_squad_record::SQUAD_SELECTED) == 0 {
        covered!("cpv_12 without window");
        return 1; // cpv12: no window
    }
    let today = read_usize(G_CURRENT_DATE) as u32;
    let (ano, dia) = ((today >> 16) as u16, today as u16 as i16);
    if s != 0 && manager != 0 {
        let mut passed = false;
        let list = Llist(read_usize(this));
        if !list.is_null() {
            list.set_cursor((list.head() as u32) as usize);
            let mut it = exe::llist_get_next(read_usize(this));
            while it != 0 {
                if read_usize(it) == read_usize(time) {
                    let d = read_usize(it + 8) as u32;
                    let (a, dd) = ((d >> 16) as u16, d as u16 as i16);
                    if a < ano || (a == ano && dd < dia) {
                        passed = true;
                        break;
                    }
                }
                it = exe::llist_get_next(read_usize(this));
            }
        }
        if !passed && exe::human_manager_controls_all_national_teams(read_usize(G_HUMAN_MANAGER), manager, core::ptr::null_mut()) == 0 {
            return 1;
        }
    }
    let d = read_usize(e + national_squad_record::SQUAD_DATE) as u32;
    let (a, dd) = ((d >> 16) as u16, d as u16 as i16);
    if a < ano || (a == ano && dd < dia) {
        covered!("cpv_12 past date");
        return 1; // cpv12: data passada
    }
    if a == ano && dd as u16 == dia as u16 {
        covered!("cpv_12 match today");
        let search: unsafe extern "thiscall" fn(usize, *mut u32, *mut u32, *mut u8, u32, i32, i32, i32, u32, i32, u32, u32, u32, u32, usize, u32, i32, u32, u32) -> u16 =
            core::mem::transmute(FN_FIXTURE_MANAGER_SCAN_FIXTURES);
        // the date slots the search reads (the year word, the day dword, the slice byte), as the original builds them
        let mut v_year: u32 = ano as u32;
        let mut v_day: u32 = today;
        let mut slice: u8 = 0;
        let mut l = [0u32; 4];
        let lp = l.as_mut_ptr() as usize;
        exe::new_llist(lp);
        let found = search(read_usize(G_FIXTURE_MANAGER), &mut v_year, &mut v_day, &mut slice, 1, -1, -1, -1, read_usize(time) as u32, -1, 0, 0, 0, 1, lp, 1, -2,
            (segundo == 0) as u32, 0);
        exe::drop_llist(lp);
        if found != 0 {
            return 1;
        }
    }
    if msg != 0 {
        let mut buf = [0u8; 0x48];
        let g = national_team_name(Club(time), segundo, &mut buf);
        text(msg, if entrando != 0 { 0xa5b34c } else { 0xa5b2d8 }, g, g, buf.as_ptr());
    }
    0
}

/// Tells whether the player is in the squad of the type (senior, second or under-21) with the type's flag. Stdcall, ret
/// 0xc: `national_teams_player_in_squad(p, nation, kind)`: 1 if the club of the player's national side
/// (`.national_job()`) is the team of the type (0 and 1 the senior side `exe::database_get_national_team`, 2 the
/// under-21 `exe::database_get_national_u21_team`) and he has the type's flag (`.playing_squad()`: 4 in types 0 and 2,
/// 8 in 1). No club or another type: 0.
/// Original: `national_teams_player_in_squad` (0x76da80, national_teams.cpp, stdcall, ret 0xc).
pub(crate) unsafe extern "stdcall" fn national_teams_player_in_squad(p: usize, nation: usize, kind: u32) -> u32 {
    let p = Staff(p);
    if p.national_job().is_null() {
        return 0;
    }
    let (time, marca) = match kind as u8 {
        0 => (exe::database_get_national_team(nation), 4u8),
        1 => (exe::database_get_national_team(nation), 8),
        2 => (exe::database_get_national_u21_team(nation), 4),
        _ => return 0,
    };
    (p.national_job() == Club(time) && p.playing_squad() & marca != 0) as u32
}

/// Day (signed word) and year (unsigned word) of an 8-byte date.
pub(crate) unsafe fn national_teams_date_day_year(p: usize) -> (i16, u16) {
    (read_i16(p), read_u16(p + 2))
}

/// Tells whether a regular club has too many players called up (more than 2) between dates `a` and `b`.
///
/// Applies to clubs with id < [0xae235c] − 2 × [0xae2350] (regular club, not a national team). The club's list is at
/// [this + 0x20] + 6 × id (+0 the 9-byte records in date order, +5 the count as a signed byte); it skips those before
/// `a`, stops at the first after `b` and sums bytes +8 (as a byte, with wraparound). More than 2: too many.
pub(crate) unsafe fn has_too_many_called_up(this: usize, club: Club, a: usize, b: usize) -> bool {
    if club.is_null() {
        return false;
    }
    let limit = read_i32(G_CLUB_COUNT).wrapping_sub(read_i32(G_NATION_COUNT).wrapping_mul(2));
    let id = read_i32(club.addr());
    if id >= limit {
        return false;
    }
    let rec = read_usize(this + national_teams_fields::CLUB_CALL_UP_RECORDS).wrapping_add((id as usize).wrapping_mul(6));
    let n = read_i8(rec + 5);
    let list = read_usize(rec);
    let (a_dia, a_ano) = national_teams_date_day_year(a);
    let (b_dia, b_ano) = national_teams_date_day_year(b);
    let mut sum: i8 = 0;
    let mut k: i8 = 0;
    while k < n {
        let e = list.wrapping_add(k as isize as usize * 9);
        let (day, year) = national_teams_date_day_year(e);
        k = k.wrapping_add(1);
        if a_ano > year || (a_ano == year && a_dia > day) {
            continue; // before the window
        }
        if b_ano < year || (b_ano == year && b_dia < day) {
            break; // after the window: the list is in order
        }
        covered!("cpp_12 called up in the window");
        sum = sum.wrapping_add(read_i8(e + 8));
    }
    sum > 2 // more than two called up
}

/// friendly fixture: 1; otherwise 0 when the home or away club (a plain club) has more than 2 players on call-up from a
/// day before to a day after the fixture date, else 1; turned off (DESLIGADAS) from 2026-10-30 to 2026-10-31, when the test criterion changed and the list was emptied: the detour alone (without
/// running the copy) made the career in original mode leave the reference be54a138 (bisection of the 39 routines of
/// batch 252): the detour changes the stack residue a later original reads; since then the routine is hooked again
/// Original: `NationalTeams::can_schedule_club_fixture` (0x776fc0, national_teams.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn can_schedule_club_fixture(this: usize, game: usize) -> u32 {
    let game = Fixture(game);
    let (mut d, mut a, mut b) = ([0u8; 8], [0u8; 8], [0u8; 8]);
    // simplification: the original pushes the words +0x2a and +0x28 with the high part of the register (garbage); 0x549ef0 only reads the
    // low words: the copy passes the clean words.
    exe::new_date((d.as_mut_ptr()) as *mut u8 as usize, game.day() as u32, game.year() as u32);
    exe::date_sub_days((d.as_mut_ptr()) as *mut u8 as usize, (a.as_mut_ptr()) as *mut u8 as usize, 1);
    exe::date_add_days((d.as_mut_ptr()) as usize, (b.as_mut_ptr()) as usize, 1);
    if exe::friendly_is_friendly_competition(read_usize(G_FRIENDLY), game.competition().addr()) != 0 {
        return 1;
    }
    let (pa, pb) = (a.as_ptr() as usize, b.as_ptr() as usize);
    if has_too_many_called_up(this, game.home_club(), pa, pb) {
        return 0;
    }
    if has_too_many_called_up(this, game.away_club(), pa, pb) {
        covered!("cpp_12 away side called up");
        return 0; // the away club with too many called up
    }
    1
}

/// qsort comparer of records by the date at +0 (`exe::date_operator_3c`/`exe::date_operator_3e`), earliest first.
///
/// `compare_call_up_records_by_date(a, b)`: the qsort of records with the date at +0 (the 9-byte call-ups, the
/// injuries, the transfers): −1 if that of `a` is earlier (`exe::date_operator_3c`), 1 if later (`exe::date_operator_3e`), otherwise 0. Hot (qsort):
/// no counter.
/// Original: `compare_call_up_records_by_date` (0x778e90, national_teams.cpp, cdecl).
pub(crate) unsafe extern "C" fn compare_call_up_records_by_date(a: usize, b: usize) -> i32 {
    let (d0, d1) = (read_usize(b) as u32, read_usize(b + 4) as u32);
    let r = if exe::date_operator_3c(a, d0, d1) != 0 { -1 } else { (exe::date_operator_3e(a, d0, d1) != 0) as i32 };
    r // the earliest call-up first
}

/// With nation and finals both non-null, appends the pair to the new qualifiers list
/// (`national_teams_fields::NEW_QUALIFIERS`). Ret 8: `NationalTeams::add_qualified_nation(nation, stage_final)`: with
/// both non-null, appends the 8-byte record (nation, stage_final) to the list of new qualifiers at
/// `national_teams_fields::NEW_QUALIFIERS` (LLIST, `exe::llist_add_tail`).
/// Original: `NationalTeams::add_qualified_nation` (0x7779b0, national_teams.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn add_qualified_nation(this: usize, nation: usize, stage_final: usize) {
    if nation == 0 || stage_final == 0 {
        return;
    }
    let mut reg = [0u8; 8];
    reg[..4].copy_from_slice(&(nation as u32).to_le_bytes());
    reg[4..].copy_from_slice(&(stage_final as u32).to_le_bytes());
    exe::llist_add_tail(this + national_teams_fields::NEW_QUALIFIERS, reg.as_mut_ptr() as usize, 8);
}

/// Is competition id one of the major finals (World Cup, Olympics, Euro, Copa America, ACN, Asian Cup, OFC Nations Cup,
/// Asian Games, Confederations Cup)?
pub(crate) unsafe fn is_major_finals(id: u32) -> bool {
    [KEY_CLUB_COMP_FIFA_WORLD_CUP, KEY_CLUB_COMP_FOOTBALL_TOURNAMENT_OF_THE_OLYMPIC_GAMES, KEY_CLUB_COMP_EUROPEAN_FOOTBALL_CHAMPIONSHIP, KEY_CLUB_COMP_COPA_AMERICA, KEY_CLUB_COMP_AFRICAN_CUP_OF_NATIONS, KEY_CLUB_COMP_ASIAN_CUP, KEY_CLUB_COMP_OCEANIA_NATIONS_CUP, KEY_CLUB_COMP_FOOTBALL_TOURNAMENT_OF_THE_ASIAN_GAMES, KEY_CLUB_COMP_CONFEDERATIONS_CUP]
        .iter()
        .any(|&g| read_usize(g) as u32 == id)
}

/// What `0x775220` writes.
///
/// The nation's current competition ([this+4] + id × 110 + 4), the queue's ([this+8] + id × 4) and whether it notifies
/// the managers' manager.
pub(crate) struct NationCurrentCompUpdate {
    pub(crate) slot: usize,
    pub(crate) new: Option<u32>,
    pub(crate) queue: usize,
    pub(crate) in_queue: Option<u32>,
    pub(crate) avisa: bool,
}

/// Read-only plan of `set_current_competition`: whether the new competition becomes current or is queued, what goes to the queue, and
/// whether the manager manager is notified.
pub(crate) unsafe fn current_comp_plan(this: usize, nation: usize, comp: usize) -> NationCurrentCompUpdate {
    let id = read_usize(nation);
    let vaga = read_usize(this + national_teams_fields::NATION_RECORDS).wrapping_add(id.wrapping_mul(110)) + 4;
    let fila = read_usize(this + national_teams_fields::NEXT_COMPETITIONS).wrapping_add(id.wrapping_mul(4));
    let current = read_usize(vaga) as u32;
    let nova = read_usize(comp) as u32;
    let mut p = NationCurrentCompUpdate { slot: vaga, new: Some(nova), queue: fila, in_queue: None, avisa: read_usize(G_MANAGER_MANAGER) != 0 };
    if current != 0xffff_ffff {
        let r = read_usize(G_CLUB_COMP_TABLE).wrapping_add((current as usize).wrapping_mul(107)); // 107-byte records
        if r != 0 && is_major_finals(read_usize(r) as u32) {
            return NationCurrentCompUpdate { slot: vaga, new: None, queue: fila, in_queue: Some(nova), avisa: false };
        }
        if is_major_finals(nova) {
            p.in_queue = Some(current);
        }
    }
    p
}

/// makes the competition the nation's current one; with a major finals under way, the new one goes to the queue; when
/// the new one is a major finals, the current one goes to the queue; notifies the manager handler (`set_season_expectations`)
/// Original: `NationalTeams::set_current_competition` (0x775220, national_teams.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn set_current_competition(this: usize, nation: usize, comp: usize) {
    if nation == 0 || comp == 0 {
        show_error_at(0xa5b2a4, 0x1bb2);
        return;
    }
    let p = current_comp_plan(this, nation, comp);
    if let Some(f) = p.in_queue {
        write_u32(p.queue, f);
    }
    let Some(nova) = p.new else {
        covered!("cpo_13 final stage stays");
        return;
    };
    covered!("cpo_13 current competition");
    write_u32(p.slot, nova);
    let g = read_usize(G_MANAGER_MANAGER);
    if g != 0 {
        exe::manager_manager_set_season_expectations(g, exe::database_get_national_team(nation), 1);
    }
}

/// Writes code for club c (if present and id < n) into the table at [this+0x24].
pub(crate) unsafe fn mark_club_code(this: usize, c: usize, n: i32, code: u8) {
    if c != 0 && (read_usize(c) as i32) < n {
        write_u8(read_usize(this + national_teams_fields::CLUB_MARKS).wrapping_add(read_usize(c)), code);
    }
}

/// Does the club have a nation (+0x53) with byte +0x11c set?
pub(crate) unsafe fn has_flagged_nation(c: Club) -> bool {
    let n = c.nation();
    !n.is_null() && n.league_selected() != 0
}

/// in the one-byte-per-club table, marks the clubs of the non-friendly fixtures on the date: 1 the club's league game,
/// 2 another, 3 a club of a flagged nation (entry with no nation); turned off (DESLIGADAS) from 2026-10-29 to 2026-10-31, when the test criterion changed and the list was emptied: with the detour the
/// career in Rust mode left the reference be54a138 (bisection of batch 251's 39 routines; with `construct_news_item`, the news
/// constructor, the game later crashed in `player_stats_reset_player` on a broken index); the cause (stack residue or a difference in the
/// copy) is not isolated yet; since then the routine is hooked again
/// Original: `NationalTeams::mark_clubs_with_fixtures` (0x7775c0, national_teams.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn mark_clubs_with_fixtures(this: usize, data: usize) {
    let n = (read_usize(G_CLUB_COUNT) as i32).wrapping_sub((read_usize(G_NATION_COUNT) as i32).wrapping_mul(2));
    if read_usize(this + national_teams_fields::CLUB_MARKS) == 0 {
        let p = exe::crt_calloc((n) as u32, 1);
        write_u32(this + national_teams_fields::CLUB_MARKS, p as u32);
        if p == 0 {
            show_error_at(0xa5b2a4, 0x2229);
            return;
        }
    }
    let get_fixture_list_for_date: unsafe extern "stdcall" fn(usize, u32, u32) -> usize = core::mem::transmute(FN_FIX_MAN_GET_FIXTURE_LIST_FOR_DATE);
    for i in 0..0x21usize {
        let e = G_LEAGUE_WORLD_CLUB_NATION + i * 0x48;
        let nation = Nation(read_usize(e));
        if !nation.is_null() && nation.league_selected() == 0 {
            continue;
        }
        for fatia in 0..3u32 {
            // the original pushes the slice in a stack dword with a garbage high part and the group in al: 0x5abf10 only reads the bytes
            let list = Llist(get_fixture_list_for_date(data, fatia, read_u8(e + key_nation_record::ACTIVE_INDEX) as u32));
            if list.is_null() {
                continue;
            }
            list.set_cursor((list.head() as u32) as usize);
            let mut game = exe::llist_get_next(list);
            while game != 0 {
                if exe::friendly_is_friendly_competition(read_usize(G_FRIENDLY), read_usize(game + fixture::COMPETITION)) == 0 {
                    let (home, fora) = (read_usize(game + fixture::HOME_CLUB), read_usize(game + fixture::AWAY_CLUB));
                    if read_usize(e) == 0 {
                        if home != 0 && has_flagged_nation(Club(home)) {
                            mark_club_code(this, home, n, 3);
                        }
                        if fora != 0 && has_flagged_nation(Club(fora)) {
                            mark_club_code(this, fora, n, 3);
                        }
                    } else {
                        let comp = read_usize(game + fixture::COMPETITION);
                        // the away side +0x60 is read without checking the pointer (like the original)
                        let code = if home != 0 && (read_usize(home + club::DIVISION) == comp || read_usize(fora + club::RESERVE_DIVISION) == comp) { 1 } else { 2 };
                        covered!("cpo_13 clubs with a match");
                        mark_club_code(this, home, n, code); // o mandante
                        mark_club_code(this, fora, n, code); // o visitante
                    }
                }
                game = exe::llist_get_next(list);
            }
        }
    }
}

/// Items of list l (head +2, item +0, next +6, capped at 100000) without touching the cursor.
pub(crate) unsafe fn list_items_capped(l: usize) -> Vec<usize> {
    let mut v = Vec::new();
    let mut in_the = read_usize(l + 2);
    while in_the != 0 && v.len() < 100_000 {
        v.push(read_usize(in_the));
        in_the = read_usize(in_the + 6);
    }
    v
}

/// Ends call-ups in list [this]: resets the cursor and sets +0x10 to tomorrow's day for each record passing the filter.
pub(crate) unsafe fn end_call_ups(this: usize, passes: impl Fn(usize) -> bool) {
    let l = Llist(read_usize(this));
    if l.is_null() {
        return;
    }
    l.set_cursor(l.head());
    let mut r = exe::llist_get_next(read_usize(this));
    while r != 0 {
        if passes(r) {
            let mut data = [0u8; 8];
            let day = read_u16(exe::date_add_days(G_CURRENT_DATE, (data.as_mut_ptr()) as usize, 1));
            write_u16(r + call_up_entry::DUTY_END_DAY, day); // tomorrow’s day
        }
        r = exe::llist_get_next(read_usize(this));
    }
}

/// In the call-up record list, those of the competition (+4) end tomorrow (`call_up_entry::DUTY_END_DAY`, the day from
/// `exe::date_add_days`). Ret 4: `end_duty_for_competition(comp)`: in the call-up record list `[this]`, those of the
/// competition (+4 equal to *comp) end tomorrow (`call_up_entry::DUTY_END_DAY`). No SEH, no box, no random draw; the
/// local is the date that `exe::date_add_days` writes.
/// Original: `end_duty_for_competition` (0x774f30, national_teams.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn end_duty_for_competition(this: usize, comp: usize) {
    end_call_ups(this, |r| read_usize(r + 4) == read_usize(comp) /* a competição */)
}

/// like `end_duty_for_competition`, only the records of the competition (+4) and the nation (+0)
/// Original: `end_duty_for_nation_in_competition` (0x774f90, national_teams.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn end_duty_for_nation_in_competition(this: usize, nation: usize, comp: usize) {
    end_call_ups(this, |r| read_usize(r + 4) == read_usize(comp) && read_usize(r) == read_usize(nation) /* a nação */)
}

/// Regions touched by end_call_ups: the list cursor and +0x10 of each record.
pub(crate) unsafe fn end_call_ups_regions(this: usize) -> Vec<(usize, usize)> {
    let l = Llist(read_usize(this));
    if l.is_null() {
        return Vec::new();
    }
    let mut reg = vec![(l.addr() + llist::CURSOR, 4)];
    reg.extend(list_items_capped(l.addr()).into_iter().filter(|&r| r != 0).map(|r| (r + call_up_entry::DUTY_END_DAY, 2)));
    reg
}

/// Number of per-club call-up records of `prune_club_call_up_records`: club count - 2 x nation count.
pub(crate) unsafe fn club_call_up_record_count() -> i32 {
    read_i32(G_CLUB_COUNT).wrapping_sub(read_i32(G_NATION_COUNT).wrapping_mul(2))
}

/// In each club record (`national_teams_fields::CLUB_CALL_UP_RECORDS`, 6 bytes), drops the expired entries
/// (`exe::date_operator_3c`) at the start, moves the rest down (`exe::call_up_record_assign`) and frees the emptied
/// buffer. `prune_club_call_up_records()`: each club record (`national_teams_fields::CLUB_CALL_UP_RECORDS`, 6 bytes: +0
/// vector of 9-byte entries, +4 flag, +5 count, signed byte) counts the entries already expired
/// (`exe::date_operator_3c`: their date before `G_CURRENT_DATE`; the routine assumes they are at the start), moves the
/// others down over them (`exe::call_up_record_assign`) and decreases the count; zeroed with a vector, frees the vector
/// (`exe::crt_free`) and zeroes +4 and +0. No SEH, no box, no random draw; the local (the expired count) is zeroed
/// before being read.
/// Original: `prune_club_call_up_records` (0x7774b0, national_teams.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn prune_club_call_up_records(this: usize) {
    let n = club_call_up_record_count();
    let mut rec = read_usize(this + national_teams_fields::CLUB_CALL_UP_RECORDS);
    if n <= 0 {
        return;
    }
    let count = |rec: usize| read_i8(rec + 5);
    for _ in 0..n {
        let mut vencidas: i8 = 0;
        if count(rec) > 0 {
            let mut k: i8 = 0;
            loop {
                let e = read_usize(rec).wrapping_add(9usize.wrapping_mul(k as i32 as usize));
                if exe::date_operator_3c(e, read_u32(G_CURRENT_DATE), read_u32(G_CURRENT_DATE_LEAP)) != 0 {
                    vencidas = vencidas.wrapping_add(1); // one won
                }
                k = k.wrapping_add(1);
                if k >= count(rec) {
                    break;
                }
            }
        }
        if vencidas < count(rec) {
            let mut k = vencidas;
            loop {
                covered!("call-ups shift down the remaining");
                let v = read_usize(rec);
                let of = v.wrapping_add(9usize.wrapping_mul(k as i32 as usize));
                let para = v.wrapping_add(9usize.wrapping_mul((k as i32 - vencidas as i32) as usize));
                exe::call_up_record_assign(para, of);
                k = k.wrapping_add(1);
                if k >= count(rec) {
                    break;
                }
            }
        }
        let rest = count(rec).wrapping_sub(vencidas);
        write_i8(rec + 5, rest);
        if rest == 0 && read_usize(rec) != 0 {
            covered!("call-ups free the array");
            exe::crt_free(read_usize(rec));
            write_u8(rec + 4, 0);
            write_usize(rec, 0);
        }
        rec += 6;
    }
}

/// Would record rec of `prune_club_call_up_records` end with no entries but a vector (so the original frees it)? Counts entries before
/// today.
pub(crate) unsafe fn would_free_call_up_record(rec: usize) -> bool {
    let n = read_i8(rec + 5);
    let v = read_usize(rec);
    let vencidas = (0..n.max(0) as usize).filter(|&k| exe::date_operator_3c(v + 9 * k, read_u32(G_CURRENT_DATE), read_u32(G_CURRENT_DATE_LEAP)) != 0).count();
    v != 0 && n.wrapping_sub(vencidas as i8) == 0
}

/// National team for call-up type: main team (`exe::database_get_national_team`) for 0 and 1, U21 (`exe::database_get_national_u21_team`) otherwise.
pub(crate) unsafe fn national_team_for_type(nation: usize, kind: u8) -> Club {
    if kind == 0 || kind == 1 { Club(exe::database_get_national_team(nation)) } else { Club(exe::database_get_national_u21_team(nation)) }
}

/// Removes person p from the team's tactics selection (`remove_player_from_selection` with 1 then 0), as the originals do before clearing the
/// slot.
pub(crate) unsafe fn remove_from_tactics(team: Club, p: usize) {
    exe::tactics_remove_player_from_selection(read_usize(G_TACTICS), team, p, 1, 1);
    exe::tactics_remove_player_from_selection(read_usize(G_TACTICS), team, p, 0, 1);
}

/// Person leaves the national team: +0x24 = 0, call-up mark +0x28 = 0, +0x5e keeps only club bits (& 3).
pub(crate) unsafe fn clear_national_call_up(p: Staff) {
    p.set_national_job(Club(0));
    p.set_job_for_nation(job_kind::UNEMPLOYED); // the call-up mark
    p.set_playing_squad(p.playing_squad() & 3);
}

/// the first of the 50 free squad slots of the team (`club::SQUAD`; type 0/1 the senior team, else the under-21) takes
/// the person, who gets the team (`.national_job()`), today's date (`staff::DATE_JOINED_NATION`), mark 0xb
/// (`.job_for_nation()` = `job_kind::PLAYER`) and squad bit 4 or 8 (`exe::staff_set_squad_flags`)
/// Original: `add_player_to_squad` (0x776250, national_teams.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn add_player_to_squad(_this: usize, nation: usize, kind: u32, p: usize) {
    let p = Staff(p);
    let kind = kind as u8;
    let team = Club((national_team_for_type(nation, kind)).addr());
    let squad: u32 = if kind == 0 || kind == 2 { 4 } else { 8 };
    let slot = match (0..50usize).find(|&c| team.squad(c) == 0) {
        Some(c) => team.addr() + club::SQUAD + 4 * c,
        None => return,
    };
    write_usize(slot, p.addr()); // the place
    p.set_national_job(team);
    let mut data = [0u8; 8];
    exe::date_operator_3d(p.addr() + staff::DATE_JOINED_NATION, (data.as_mut_ptr()) as usize, G_CURRENT_DATE);
    p.set_job_for_nation(job_kind::PLAYER);
    exe::staff_set_squad_flags(p, squad);
}

/// Regions of add/remove from squad: the team's 50 slots (+0xd7) and the person's +0x24..+0x5e.
pub(crate) unsafe fn squad_change_regions(team: Club, p: Staff) -> [(usize, usize); 2] {
    [(team.addr() + club::SQUAD, 200), (p.addr() + staff::NATIONAL_JOB, 0x3b)]
}

/// Removes the person from the team tactics (`remove_from_tactics`) and, if found in a slot, empties it and clears
/// `.national_job()`, `.job_for_nation()` and the national bits of `.playing_squad()` (`clear_national_call_up`). Ret
/// 0xc: `remove_player_from_squad(nation, kind, p)`: takes `p` out of the team's tactic
/// (`exe::tactics_remove_player_from_selection`, twice) and, if he is in one of the 50 slots (`club::SQUAD`), empties
/// the slot and clears the person (`.national_job()`, `.job_for_nation()`, `.playing_squad()` & 3). No SEH, no random
/// draw, no locals; a box only with a null team or person (`exe::tactics_remove_player_from_selection`).
/// Original: `remove_player_from_squad` (0x7762f0, national_teams.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn national_teams_remove_player_from_squad(_this: usize, nation: usize, kind: u32, p: usize) {
    let team = Club((national_team_for_type(nation, kind as u8)).addr());
    remove_from_tactics(team, p);
    if let Some(c) = (0..50usize).find(|&c| team.squad(c) == p) {
        team.set_squad(c, 0);
        clear_national_call_up(Staff(p));
    }
}

/// Nation's record in the national-teams manager: [this+4] + 0x6e x id (+0 of the nation).
pub(crate) unsafe fn nation_record_by_id(this: usize, nation: usize) -> usize {
    read_usize(this + national_teams_fields::NATION_RECORDS).wrapping_add(read_i32(nation).wrapping_mul(0x6e) as usize)
}

/// Once the nation record date (`national_squad_record::U21_SQUAD_DATE`) has passed, removes from the under-21 squad
/// everyone older than 21 (`.age()`) and clears record `national_squad_record::U21_CALLED_UP_MARK`. Ret 4:
/// `release_overage_u21_players(nation)`: after the date of the nation record (`national_squad_record::U21_SQUAD_DATE`,
/// both dwords; `exe::date_operator_3e` over `G_CURRENT_DATE`), each of the 50 slots of the under-21 side
/// (`exe::database_get_national_u21_team`) with a person aged (`.age()`, signed byte) above 21 leaves the tactic
/// (`remove_from_tactics`, twice), is cleared (`clear_national_call_up`: `.national_job()`, `.job_for_nation()`,
/// `.playing_squad()` & 3) and the slot is emptied; finally zeroes byte `national_squad_record::U21_CALLED_UP_MARK` of
/// the record. No SEH, no random draw; the local is `this`.
/// Original: `release_overage_u21_players` (0x76d880, national_teams.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn release_overage_u21_players(this: usize, nation: usize) {
    let rec = nation_record_by_id(this, nation);
    if exe::date_operator_3e(G_CURRENT_DATE, read_usize(rec + national_squad_record::U21_SQUAD_DATE) as u32, read_usize(rec + national_squad_record::U21_SQUAD_DATE + 4) as u32) == 0 {
        return;
    }
    covered!("under-21 release over age");
    let team = Club(exe::database_get_national_u21_team(nation));
    for c in 0..50usize {
        let slot = team.addr() + club::SQUAD + 4 * c;
        let p = Staff(read_usize(slot));
        if !p.is_null() && (p.age() as i8) > 0x15 { // over 21 years old
            remove_from_tactics(team, p.addr());
            clear_national_call_up(p);
            write_usize(slot, 0);
        }
    }
    write_u8(nation_record_by_id(this, nation) + national_squad_record::U21_CALLED_UP_MARK, 0);
}

/// Notifies the manager manager ([0xb67a44], if any) about the nation's main team (set_season_expectations with 1).
pub(crate) unsafe fn notify_manager_manager(nation: usize) {
    let g = read_usize(G_MANAGER_MANAGER);
    if g != 0 {
        exe::manager_manager_set_season_expectations(g, exe::database_get_national_team(nation), 1);
    }
}

/// The nation's current competition (record +4) becomes −1 and, if there is a next one
/// (`national_teams_fields::NEXT_COMPETITIONS`[id]), that one takes its place, notifying the managers
/// (`notify_manager_manager`). Ret 4: `clear_current_competition(nation)`: the current competition of the nation record
/// (`national_teams_fields::NATION_RECORDS` + 0x6e × id, +4) becomes −1; if there is a next one
/// (`national_teams_fields::NEXT_COMPETITIONS`[id] ≠ −1), it becomes the current one, the next becomes −1 and the
/// manager manager is notified (`notify_manager_manager`). No SEH, no box, no locals.
/// Original: `clear_current_competition` (0x775000, national_teams.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn clear_current_competition(this: usize, nation: usize) {
    let id = read_i32(nation);
    let current = read_usize(this + national_teams_fields::NATION_RECORDS).wrapping_add(id.wrapping_mul(0x6e) as usize) + 4;
    write_i32(current, -1);
    let next = read_usize(this + national_teams_fields::NEXT_COMPETITIONS).wrapping_add((id as usize).wrapping_mul(4));
    let v = read_i32(next);
    if v != -1 {
        covered!("national team the next competition");
        write_i32(current, v); // the next one becomes the current one
        write_i32(next, -1);
        notify_manager_manager(nation); // the notice of the next competition
    }
}

/// Has competition v finished for `release_competitions_of_continent`? Without end-of-stage: comp +0x59 is null; with it: it equals the European
/// continent stage.
pub(crate) unsafe fn is_comp_finished(v: i32, end_of_stage: bool) -> bool {
    let c = read_usize(read_usize(G_CLUB_COMP_TABLE).wrapping_add(v.wrapping_mul(107) as usize) + competition::CONTINENT);
    if end_of_stage {
        c == read_usize(G_CONTINENT_TABLE).wrapping_add(read_i32(KEY_CONTINENT_EUROPE).wrapping_mul(0xc6) as usize)
    } else {
        c == 0
    }
}

/// In the nations of the continent (`.continent()`), the current and next competitions taken as finished
/// (`is_comp_finished`: without `end_of_stage`, `competition::CONTINENT` null; with it, `competition::CONTINENT` equal
/// to the Europe continent record, `KEY_CONTINENT_EUROPE` in `G_CONTINENT_TABLE`) become −1; with the current one empty
/// and a next one, the next moves up, with the notice (`notify_manager_manager`).
/// Original: `release_competitions_of_continent` (0x775070, national_teams.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn release_competitions_of_continent(this: usize, continent: usize, end_of_stage: u32) {
    let end = end_of_stage as u8 != 0;
    let mut i = 0i32;
    while i < read_i32(G_NATION_COUNT) {
        let nation = Nation(read_usize(G_NATION_TABLE).wrapping_add(0x122 * i as usize));
        if nation.continent() == continent {
            let current = read_usize(this + national_teams_fields::NATION_RECORDS) + 0x6e * i as usize + 4;
            let v = read_i32(current);
            if v != -1 && is_comp_finished(v, end) {
                write_i32(current, -1); // a atual acabou
            }
            let next = read_usize(this + national_teams_fields::NEXT_COMPETITIONS) + 4 * i as usize;
            let v = read_i32(next);
            if v != -1 && is_comp_finished(v, end) {
                write_i32(next, -1);
            }
            let v = read_i32(read_usize(this + national_teams_fields::NEXT_COMPETITIONS) + 4 * i as usize);
            if v != -1 && *((read_usize(this + national_teams_fields::NATION_RECORDS) + 0x6e * i as usize + 4) as *const i32) == -1 {
                covered!("national team continent next becomes current");
                write_i32(read_usize(this + national_teams_fields::NATION_RECORDS) + 0x6e * i as usize + 4, v);
                write_i32(read_usize(this + national_teams_fields::NEXT_COMPETITIONS) + 4 * i as usize, -1);
                notify_manager_manager(nation.addr()); // the continent warning
            }
        }
        i += 1;
    }
}

/// Comparer: the warning `set_season_expectations` draws at random and touches the managers (it cannot run twice), so only the original
/// routine runs; the proof is the career and the copy's branch in Rust mode.
// simplification: original only (4 calls in the career); comparing would require separating the decision from the warning.

/// Calls up a replacement: in the pool of the level, the first eligible player of the nation who plays a position of
/// the one leaving (`exe::formation_get_position_mask`) is called up (`exe::nationalteams_add_player_to_squad`, leaving
/// another squad first through `exe::nationalteams_remove_player_from_squad`) with the news
/// (`exe::national_teams_post_player_called_up_news`); nobody: clears the type's slot count (+0x45). Ret 0x10:
/// `call_up_replacement(nation, kind, level, saindo)`: in the section of the level (`national_team_level`) in the
/// type's pool (`national_teams_fields::RESERVE_POOLS`, under-21 the next one; start +8/+0x1d of the record plus the
/// slots of the previous levels, `national_squad_record::RESERVE_LEVEL_CAPACITY`, count
/// `national_squad_record::RESERVE_GROUPS` (+0x15 under-21)), the first one who is not `saindo`, has a player sheet
/// (`.player()`), likes the club (`exe::staff_dislikes_club`), is fit (`exe::injury_get_player_injury_status`), is not
/// a flagged regen (`FN_PLAYER_REGEN_GET_RETIREMENT_STATUS`) outside the senior side, is from the nation (team
/// `.national_job()`, nationalities `.nation()`/`.second_nation()`, `.int_apps()`,
/// `extra_flags::PLAYED_U21_INTERNATIONAL` of `staff_state::EXTRA_FLAGS` of the 79-byte record), is not suspended
/// (`exe::discipline_is_player_banned`) and plays one of the positions of `saindo`
/// (`exe::formation_get_position_mask`). Without a team he goes straight in; called up (`.job_for_nation()` =
/// `job_kind::PLAYER`) for another type (2 with `exe::club_is_national_team`, otherwise bit 3 of `.playing_squad()`)
/// only after the type's date (+0x3a; `exe::date_operator_3c`) and, for type 0, if the club allows
/// (`exe::human_manager_is_human_club`): he leaves there (`exe::nationalteams_remove_player_from_squad`). He joins
/// (`exe::nationalteams_add_player_to_squad`), the type's slot (+0x45) goes down 1 and the news goes out
/// (`exe::national_teams_post_player_called_up_news`). Nobody: zeroes +0x45. No SEH, no random draw; the local for the
/// type of the other squad is written before being read (only the byte counts).
/// Original: `call_up_replacement` (0x775f90, national_teams.cpp, thiscall, ret 0x10).
pub(crate) unsafe extern "thiscall" fn call_up_replacement(this: usize, nation: usize, kind: u32, level: u32, saindo: usize) {
    let saindo = Staff(saindo);
    let regen: unsafe extern "stdcall" fn(usize) -> u8 = core::mem::transmute(FN_PLAYER_REGEN_GET_RETIREMENT_STATUS);
    let mask = exe::formation_get_position_mask(saindo.player()) as u8;
    let t = kind as u8 as i8;
    let level = level as u8 as i8;
    let rec = read_usize(this + national_teams_fields::NATION_RECORDS).wrapping_add(read_i32(nation).wrapping_mul(0x6e) as usize);
    let sub = (t == 2) as usize;
    let o = 0x15 * sub;
    let mut start = read_usize(rec + o + 8) as i32;
    for j in 0..level.max(0) as usize {
        start = start.wrapping_add(read_u8(rec + o + national_squad_record::RESERVE_LEVEL_CAPACITY + 4 * j) as i32);
    }
    let end = start.wrapping_add(read_u8(rec.wrapping_add(o).wrapping_add((4 * level as i32) as usize) + national_squad_record::RESERVE_GROUPS) as i32);
    let reserve = read_usize(this + national_teams_fields::NATION_RECORDS * sub + national_teams_fields::RESERVE_POOLS);
    let slot = rec.wrapping_add((20 * t as i32) as usize) + national_squad_record::OPEN_SLOTS;
    let mut k = start;
    while k < end {
        let q = Staff(read_usize(reserve.wrapping_add((4 * k) as usize)));
        k += 1;
        if q == saindo || q.player().is_null() || exe::staff_dislikes_club(q, exe::database_get_national_team(q.nation())) != 0 {
            continue;
        }
        if exe::injury_get_player_injury_status(read_usize(G_INJURY), q) != 0 {
            continue;
        }
        if read_usize(G_PLAYER_REGEN) != 0 && regen(q.addr()) != 0 && t != 0 {
            continue;
        }
        let team = q.national_job();
        if !team.is_null() && team.nation().addr() != nation {
            continue;
        }
        if q.nation() != Nation(nation) {
            let record = read_usize(G_STAFF_STATE_TABLE).wrapping_add(read_i32(q.addr()).wrapping_mul(staff_state::SIZE as i32) as usize);
            if !team.is_null() || q.int_apps() != 0 || read_u8(record + staff_state::EXTRA_FLAGS) & extra_flags::PLAYED_U21_INTERNATIONAL != 0 || q.second_nation() != Nation(nation) {
                continue;
            }
        }
        let comp = read_usize(G_CLUB_COMP_TABLE).wrapping_add(read_i32(KEY_CLUB_COMP_FIFA_WORLD_CUP).wrapping_mul(107) as usize);
        if exe::discipline_is_player_banned(read_usize(G_DISCIPLINE), q, comp, 1, 0) != 0 {
            continue;
        }
        if exe::formation_get_position_mask(q.player()) as u8 & mask & 0x7f == 0 { // the positions of those leaving
            continue;
        }
        let team = q.national_job();
        if !team.is_null() {
            if q.job_for_nation() != job_kind::PLAYER {
                continue;
            }
            let other: i8 = if exe::club_is_national_team(team) != 0 { 2 } else { ((q.playing_squad() >> 3) & 1) as i8 };
            if other == t {
                continue;
            }
            let data = rec.wrapping_add((20 * other as i32) as usize) + national_squad_record::SQUAD_DATE;
            if exe::date_operator_3c(data, read_u32(G_CURRENT_DATE), read_u32(G_CURRENT_DATE_LEAP)) == 0 {
                continue;
            }
            if other == 0 && exe::human_manager_is_human_club(team, 0, 1, 0, 0) == 0 {
                continue;
            }
            covered!("replacement leaves the other squad");
            exe::nationalteams_remove_player_from_squad(this, nation, other as u8 as u32, q);
        }
        covered!("replacement called up");
        exe::nationalteams_add_player_to_squad(this, nation, kind, q);
        write_u8(slot, read_u8(slot).wrapping_sub(1)); // one slot fewer
        exe::national_teams_post_player_called_up_news(this, q, nation, kind);
        return;
    }
    write_u8(slot, 0);
}

/// Comparador: a entrada no elenco sai com a notícia (`national_teams_post_player_called_up_news`) e a saída do outro mexe na tática: só a original
/// (a `add_player_to_squad` e a `national_teams_remove_player_from_squad` que ela chama passam pelos comparadores delas).
// simplification: original only; the proof is the career (140 calls) and the copy’s branch in Rust mode.

/// Rating of the person in reserve slot q: word +9 of his player record (+0x61).
pub(crate) unsafe fn slot_person_rating(q: usize) -> i16 {
    read_i16(read_usize(read_usize(q) + staff::PLAYER) + 9)
}

/// Start index of level `nivel` in the reserve (main or U21 fields): record +8 plus the slot counts of previous levels.
pub(crate) unsafe fn reserve_level_start(rec: usize, o: usize, level: i8) -> i32 {
    let mut v = read_usize(rec + o + 8) as i32;
    for j in 0..level.max(0) as usize {
        v = v.wrapping_add(read_u8(rec + o + national_squad_record::RESERVE_LEVEL_CAPACITY + 4 * j) as i32);
    }
    v
}

/// Puts person `p` in the reserve of record `rec` (main or U21) in his level's block, keeping it sorted by rating.
///
/// `sub` 0: the main team at [this+0xc]; 1: the U21 at [this+0x10], fields 0x15 further on; the block is that of his
/// level (`national_team_level`). With a free slot (+0xd < +0xe), at the end of the block, and the lowest rating (+0xf) goes down if
/// needed; when full, only with a rating above the lowest: he enters at the position given by the rating (descending,
/// after equal ones), pushing the last one out, and the lowest rating becomes the last one's. Block full: it is sorted
/// (qsort `exe::crt_qsort` with `compare_by_rating`).
pub(crate) unsafe fn add_to_reserves(this: usize, p: Staff, rec: usize, sub: u32) {
    let o = 0x15 * sub as usize;
    let level = exe::national_teams_get_position_group(p, rec, sub) as i8;
    let c = rec.wrapping_add(o).wrapping_add((4 * level as i32) as usize);
    let reserve = || read_usize(this + national_teams_fields::RESERVE_POOLS + 4 * sub as usize);
    let slot = |k: i32| reserve().wrapping_add((4 * k) as usize);
    let rating = read_i16(p.player().addr() + 9);
    if read_u8(c + national_squad_record::RESERVE_GROUPS) < read_u8(c + national_squad_record::RESERVE_LEVEL_CAPACITY) {
        let start = reserve_level_start(rec, o, level);
        write_usize(slot(start.wrapping_add(read_u8(c + national_squad_record::RESERVE_GROUPS) as i32)), p.addr());
        write_u8(c + national_squad_record::RESERVE_GROUPS, read_u8(c + national_squad_record::RESERVE_GROUPS).wrapping_add(1));
        if rating < read_i16(c + national_squad_record::RESERVE_LEVEL_MIN_REPUTATION) {
            write_i16(c + national_squad_record::RESERVE_LEVEL_MIN_REPUTATION, rating); // a menor nota
        }
    } else if rating > read_i16(c + national_squad_record::RESERVE_LEVEL_MIN_REPUTATION) {
        covered!("reserves full enters by rating");
        let start = reserve_level_start(rec, o, level);
        let last = (read_u8(c + national_squad_record::RESERVE_LEVEL_CAPACITY) as i32).wrapping_add(start).wrapping_sub(2);
        let mut pos = start;
        let mut j = last;
        while j >= start {
            if rating < slot_person_rating(slot(j)) {
                pos = j + 1; // after the ones with a higher rating
                break;
            }
            j -= 1;
        }
        let mut j = last;
        while j >= pos {
            write_usize(slot(j + 1), read_usize(slot(j)));
            j -= 1;
        }
        write_usize(slot(pos), p.addr());
        let ult = (read_u8(c + national_squad_record::RESERVE_LEVEL_CAPACITY) as i32).wrapping_add(start).wrapping_sub(1);
        write_i16(c + national_squad_record::RESERVE_LEVEL_MIN_REPUTATION, slot_person_rating(slot(ult)));
    }
    let slots = read_u8(c + national_squad_record::RESERVE_LEVEL_CAPACITY);
    if read_u8(c + national_squad_record::RESERVE_GROUPS) == slots {
        exe::crt_qsort(slot(reserve_level_start(rec, o, level)), slots as u32, 4, 0x778ed0);
    }
}

/// Builds the selection pools: clears the 4 levels of each nation record and puts every eligible person in the nation
/// pool (and the under-21 one, up to 21 years and under 5 caps), also by the second nationality; full section: enters
/// by rating, and sorts (qsort with `compare_by_rating`). `build_selection_pools()`: zeroes the counts
/// (`national_squad_record::RESERVE_GROUPS`, `national_squad_record::U21_RESERVE_LEVEL_COUNT`) and puts 10000 in the
/// lowest ratings (`national_squad_record::RESERVE_LEVEL_MIN_REPUTATION`,
/// `national_squad_record::U21_RESERVE_LEVEL_MIN_REPUTATION`) of the 4 levels of each nation record
/// (`national_teams_fields::NATION_RECORDS`, 0x6e bytes); then each person (`G_STAFF_TABLE`, 0x6e bytes) with a nation
/// (`staff::NATION`), a player sheet (`staff::PLAYER`), over 16 years old (`staff::AGE`), without a national side or
/// already called up (`staff::NATIONAL_JOB`, `staff::JOB_FOR_NATION` = 0xb), in a player position
/// (`exe::database_is_player_job` of `staff::JOB_FOR_CLUB`) and with a club (`staff::CLUB_JOB`) joins the nation's pool
/// (add_to_reserves) and, up to 21 years with fewer than 5 caps (`staff::INT_APPS`), the under-21 one; and again by the
/// second nationality (`staff::SECOND_NATION`: with no caps for the first, a different one and not
/// `KEY_NATION_PORTUGAL`). No SEH, no box, no random draw; the locals are written before being read (of the rating
/// stored in 32 bits only the short counts).
/// Original: `build_selection_pools` (0x76abf0, national_teams.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn build_selection_pools(this: usize) {
    let mut i = 0i32;
    while i < read_i32(G_NATION_COUNT) {
        for k in 0..4usize {
            let r = read_usize(this + national_teams_fields::NATION_RECORDS) + 0x6e * i as usize + 4 * k;
            write_u8(r + national_squad_record::RESERVE_GROUPS, 0);
            write_i16(r + national_squad_record::RESERVE_LEVEL_MIN_REPUTATION, 10000);
            write_u8(r + national_squad_record::U21_RESERVE_LEVEL_COUNT, 0);
            write_i16(r + national_squad_record::U21_RESERVE_LEVEL_MIN_REPUTATION, 10000);
        }
        i += 1;
    }
    let mut p = read_usize(G_STAFF_TABLE);
    let mut n = 0i32;
    while n < read_i32(G_STAFF_COUNT) {
        let can = read_usize(p + staff::NATION) != 0
            && read_usize(p + staff::PLAYER) != 0
            && *((p + staff::AGE) as *const i8) > 0x10 // over 16 years old
            && (read_usize(p + staff::NATIONAL_JOB) == 0 || read_u8(p + staff::JOB_FOR_NATION) == 0xb)
            && exe::database_is_player_job((read_u8(p + staff::JOB_FOR_CLUB) as u32) as i8) != 0
            && read_usize(p + staff::CLUB_JOB) != 0;
        if can {
            for k in 0..2 {
                let id = if k == 0 {
                    read_i32(read_usize(p + staff::NATION))
                } else {
                    let n2 = read_usize(p + staff::SECOND_NATION);
                    if n2 == 0 || read_u8(p + staff::INT_APPS) != 0 || n2 == read_usize(p + staff::NATION) || read_i32(n2) == read_i32(KEY_NATION_PORTUGAL) {
                        continue;
                    }
                    covered!("reserves second nationality");
                    read_i32(n2)
                };
                let rec = read_usize(this + national_teams_fields::NATION_RECORDS).wrapping_add(id.wrapping_mul(0x6e) as usize);
                add_to_reserves(this, Staff(p), rec, 0);
                if read_i8(p + staff::AGE) > 0x15 || read_u8(p + staff::INT_APPS) >= 5 { // o sub-21
                    continue;
                }
                add_to_reserves(this, Staff(p), rec, 1);
            }
        }
        n += 1;
        p += 0x6e;
    }
}

/// the pool qsort order: rating (+9 of the player data) descending
/// Original: `compare_by_rating` (0x778ed0, national_teams.cpp, cdecl).
pub(crate) unsafe extern "C" fn compare_by_rating(a: usize, b: usize) -> i32 {
    (slot_person_rating(b) as i32) - slot_person_rating(a) as i32 // decrescente
}

/// the order by club (`staff::CLUB_JOB`): no club last, clubs by id, within a club squad bit 4 before 8
/// (`staff::PLAYING_SQUAD`)
/// Original: `compare_by_club` (0x778ef0, national_teams.cpp, cdecl).
pub(crate) unsafe extern "C" fn compare_by_club(a: usize, b: usize) -> i32 {
    let (x, y) = (read_usize(a), read_usize(b));
    let cx = if x != 0 { read_usize(x + staff::CLUB_JOB) } else { 0 };
    let cy = if y != 0 { read_usize(y + staff::CLUB_JOB) } else { 0 };
    if cx == 0 {
        return (cy != 0) as i32;
    }
    if cy == 0 {
        return -1;
    }
    if cx != cy {
        return read_i32(cx).wrapping_sub(read_i32(cy)); // the club id
    }
    let (mx, my) = (read_u8(x + staff::PLAYING_SQUAD), read_u8(y + staff::PLAYING_SQUAD));
    if mx & 4 != 0 && my & 8 != 0 {
        return -1;
    }
    if mx & 8 != 0 && my & 4 != 0 {
        return 1;
    }
    0
}

/// Takes the player out of his level pool in the nation and out of the squad, clearing his national team fields. Ret 4:
/// takes `player` out of the national side. With a nation (`.nation()`) and a player sheet (`.player()`): in the
/// nation's 110-byte record in `national_teams_fields::NATION_RECORDS`, the level
/// (`FN_NATIONAL_TEAMS_GET_POSITION_GROUP` with the record and 0); if the level's rating (word +0xf + level × 4) is
/// lower than the player sheet's (+9), looks for the player in the level's section of list
/// `national_teams_fields::RESERVE_POOLS` (start = dword +8 + bytes `national_squad_record::RESERVE_LEVEL_CAPACITY` of
/// the previous levels, size in byte +0xd + level × 4): found, the last of the section goes into his slot and the size
/// decreases. Then, if called up (`.national_job()`): his slot among the 50 (`club::SQUAD`) is zeroed,
/// `.national_job()` is zeroed and byte `.playing_squad()` keeps only bits 0..1.
/// Original: `NationalTeams::remove_player` (0x775ba0, national_teams.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn national_teams_remove_player(this: usize, player: usize) {
    let player = Staff(player);
    let u = |p: usize| read_usize(p);
    let nation = player.nation();
    if nation.is_null() || player.player().is_null() {
        return;
    }
    let reg = read_usize(this + national_teams_fields::NATION_RECORDS).wrapping_add((read_u32(nation.addr()) as usize).wrapping_mul(110));
    let n = exe::national_teams_get_position_group(player, (reg as *const i16) as *const i16 as usize, (0) as u8 as u32) as i8 as isize;
    let field = |o: isize| (reg as isize).wrapping_add(n * 4 + o) as usize;
    if read_i16(field(0xf)) < read_i16(player.player().addr() + 9) {
        let mut start = u(reg + 8) as i32;
        for k in 0..n.max(0) as usize {
            start = start.wrapping_add(read_u8(reg + national_squad_record::RESERVE_LEVEL_CAPACITY + 4 * k) as i32);
        }
        let size = field(0xd) as *mut u8;
        let end = start.wrapping_add(*size as i32);
        let list = |i: i32| (read_usize(this + national_teams_fields::RESERVE_POOLS) as isize).wrapping_add(i as isize * 4) as *mut usize;
        let mut i = start;
        while i < end {
            if core::ptr::read_unaligned(list(i)) == player.addr() {
                *size = (*size).wrapping_sub(1);
                core::ptr::write_unaligned(list(i), core::ptr::read_unaligned(list(end - 1)));
                break;
            }
            i += 1;
        }
    }
    let national_team = player.national_job();
    if national_team.is_null() {
        return;
    }
    if let Some(k) = (0..50).find(|&k| u(national_team.addr() + club::SQUAD + 4 * k) == player.addr()) {
        national_team.set_squad(k, 0);
    }
    player.set_national_job(Club(0));
    player.set_playing_squad(player.playing_squad() & 3);
}

/// Addresses of the 50 call-up slots (+0xd7) of the nation's main team and U21/B team.
pub(crate) unsafe fn national_squad_slots(nation: usize) -> [usize; 2] {
    [exe::database_get_national_team(nation).wrapping_add(0xd7), exe::database_get_national_u21_team(nation).wrapping_add(0xd7)]
}

/// clears repeated squad entries from the senior and B national sides of a nation
/// Original: `national_teams_remove_duplicate_squad_entries` (0x76c060, national_teams.cpp, stdcall).
pub(crate) unsafe extern "stdcall" fn national_teams_remove_duplicate_squad_entries(nation: usize) {
    for vagas in national_squad_slots(nation) {
        let slot = |i: usize| (vagas + 4 * i) as *mut u32;
        for i in 0..50 {
            let v = core::ptr::read_unaligned(slot(i));
            if v == 0 {
                continue;
            }
            for j in i + 1..50 {
                if core::ptr::read_unaligned(slot(j)) == v {
                    core::ptr::write_unaligned(slot(j), 0);
                }
            }
        }
    }
}

/// Returns the player's level 1..3 for the national side by reputation and position ratings. Stdcall, ret 0xc: the
/// level 1..3 of player `j` for the national side (0 with reputation `*rep` below 100, or 50 with `base`, or a
/// goalkeeper rated 15 (`player_sheet::GOALKEEPER`)): 1 for sweeper (`player_sheet::SWEEPER`) or central defender
/// (`player_sheet::DEFENDER`), 2 for defensive midfielder (`player_sheet::DEFENSIVE_MIDFIELDER`), midfielder
/// (`player_sheet::MIDFIELDER`) or attacking midfielder (`player_sheet::ATTACKING_MIDFIELDER`) (rating 15 in
/// +0x10..+0x14 of the player sheet), otherwise 3. Returns only `al`.
/// Original: `national_team_level` (0x76d810, national_teams.cpp, stdcall).
pub(crate) unsafe extern "stdcall" fn national_team_level(j: usize, rep: *const i16, base: u8) -> u8 {
    let j = Staff(j);
    if *rep < if base != 0 { 0x32 } else { 0x64 } {
        return 0;
    }
    let sheet = j.player();
    let n = |o: usize| read_i8(sheet.addr() + o) >= 0xf;
    if n(player_sheet::GOALKEEPER) {
        0
    } else if n(player_sheet::SWEEPER) || n(player_sheet::DEFENDER) {
        1
    } else if n(player_sheet::DEFENSIVE_MIDFIELDER) || n(player_sheet::MIDFIELDER) || n(player_sheet::ATTACKING_MIDFIELDER) {
        2
    } else {
        3
    }
}

/// the national teams day: the table of clubs with a match is freed; on 1 January, 15 April and 1 August the pools are
/// rebuilt; for the matches two weeks ahead, the clubs playing around the date are marked, the national teams call up
/// and the call-ups per club are recorded (outside the finals); with the table, the matches of clubs with called-up
/// players are rescheduled; the day's items leave, the FIFA ranking moves, every 70 days the records are pruned and the
/// qualified nations news goes out
/// Original: `NationalTeams::daily_update` (0x76b100, national_teams.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn national_teams_daily_update(this: usize, today: usize) {
    // 0x54c770: push 2; push saida; mov ecx, hoje -> thiscall ret 8; free: add esp, 4 -> cdecl; 0x549f70: 4 pushes;
    // lea ecx, output -> thiscall ret 0x10; 0x76abf0, 0x7774b0, 0x7779e0: mov ecx, edi without pushes -> thiscall;
    // 0x5abf10: 4 pushes; mov ecx, [0xae2a58] -> thiscall ret 0x10; 0x7777e0: push &data; mov ecx, edi -> thiscall
    // ret 4; 0x68d1f0: push item; mov ecx, [edi] -> thiscall ret 4; 0x58d460: push hoje; mov ecx, [edi + 0x1c] ->
    // thiscall ret 4
    let mut dd = [0u8; 8];
    let d = dd.as_mut_ptr() as usize;
    exe::date_add_weeks(today, (d) as *mut [u8; 8], 2);
    if read_usize(this + national_teams_fields::CLUB_MARKS) != 0 {
        exe::crt_free(read_usize(this + national_teams_fields::CLUB_MARKS));
        write_usize(this + national_teams_fields::CLUB_MARKS, 0);
    }
    // simplification: the original pushes the year (word) and the week with register leftovers on top; 0x549f70 reads the words
    let year = read_u16(today + 2) as u32;
    let mut t = [0u8; 8];
    let pt = t.as_mut_ptr() as usize;
    if is_today(exe::date_date_549f70((pt) as *mut [u16; 4], 1, 0, year, u32::MAX), today) // cqc12: 1º de janeiro
        || is_today(exe::date_date_549f70((pt) as *mut [u16; 4], 0xf, 3, year, u32::MAX), today)
        || is_today(exe::date_date_549f70((pt) as *mut [u16; 4], 1, 7, year, u32::MAX), today)
    {
        covered!("cqc_12 redoes the reserves");
        exe::nationalteams_build_selection_pools(this);
    }
    let fixman = read_usize(G_FIXTURE_MANAGER);
    for fatia in 0u32..3 {
        // the original’s dwords: the year (with the next 2 bytes of the date) and the day (with the year on top); simplification: the
        // slice goes without the stack leftover in the upper bytes (0x5abf10 does and 0xff)
        let l0 = exe::fixture_manager_get_fixture_list(fixman, read_usize(d + 2) as u32, read_usize(d) as u32, fatia, 0);
        let l1 = exe::fixture_manager_get_fixture_list(fixman, read_usize(d + 2) as u32, read_usize(d) as u32, fatia, 1);
        if ((l0 != 0 && read_i16(l0) != 0) || (l1 != 0 && read_i16(l1) != 0)) && read_usize(this + national_teams_fields::CLUB_MARKS) == 0 {
            mark_clubs_three_days(this, d); // cqc12: the clubs with a match around the date
        }
        if l0 != 0 {
            select_squads_for_fixtures(this, Llist(l0));
        }
        if l1 != 0 {
            select_squads_for_fixtures(this, Llist(l1));
        }
    }
    if read_usize(this + national_teams_fields::CLUB_MARKS) != 0 {
        exe::nationalteams_reschedule_clashing_club_fixtures(this, d);
    }
    if read_usize(this) != 0 {
        let day = read_i16(today);
        let l = Llist(read_usize(this));
        l.set_cursor(l.head());
        let mut p = exe::llist_get_next(read_usize(this));
        while p != 0 {
            if read_i16(p + call_up_entry::DUTY_END_DAY) == day {
                exe::llist_remove(read_usize(this), p);
            }
            p = exe::llist_get_next(read_usize(this));
        }
    }
    if read_usize(this + national_teams_fields::FIFA_RANKING) != 0 {
        exe::fifa_rankings_update_rankings(read_usize(this + national_teams_fields::FIFA_RANKING), today);
    }
    if read_i16(today) as i32 % 0x46 == 0 {
        exe::nationalteams_prune_club_call_up_records(this);
    }
    exe::nationalteams_post_qualified_nations_news(this);
}

/// Returns the age limits (23/23 in the main international finals, 24/22, 26/22). Stdcall, ret 0x10: the age limits
/// (`*minimum`, `*maxima`) of a national side in competition `comp`: 23/23 in the main finals (`.competition()` with
/// the id of one of the 9 keys `KEY_CLUB_COMP_FIFA_WORLD_CUP`,
/// `KEY_CLUB_COMP_FOOTBALL_TOURNAMENT_OF_THE_OLYMPIC_GAMES`, `KEY_CLUB_COMP_EUROPEAN_FOOTBALL_CHAMPIONSHIP`,
/// `KEY_CLUB_COMP_COPA_AMERICA`, `KEY_CLUB_COMP_AFRICAN_CUP_OF_NATIONS`, `KEY_CLUB_COMP_ASIAN_CUP`,
/// `KEY_CLUB_COMP_OCEANIA_NATIONS_CUP`, `KEY_CLUB_COMP_FOOTBALL_TOURNAMENT_OF_THE_ASIAN_GAMES`,
/// `KEY_CLUB_COMP_CONFEDERATIONS_CUP`); 24/22 with `kind` 1 or above 2; otherwise 26/22. Null pointers: the error box
/// (`national_teams.cpp 2010`) and nothing written.
/// Original: `national_team_ages` (0x76d430, national_teams.cpp, stdcall).
pub(crate) unsafe extern "stdcall" fn national_team_ages(comp: usize, kind: i8, minimum: *mut u8, maxima: *mut u8) {
    let comp = Fixture(comp);
    if minimum.is_null() || maxima.is_null() {
        return show_error_at(NATIONAL_TEAMS_CPP, 0x7da);
    }
    if !comp.is_null() {
        let c = comp.competition();
        if !c.is_null() {
            if is_major_finals(read_u32(c.addr())) {
                *minimum = 0x17;
                *maxima = 0x17;
                return;
            }
        }
    }
    if kind != 0 && kind != 2 {
        *minimum = 0x18;
        *maxima = 0x16;
    } else {
        *minimum = 0x1a;
        *maxima = 0x16;
    }
}

/// Sorts the national squad by club and adds, on the match date, how many players each club gives up (the record that
/// stops club fixtures near that date). Ret 0xc; SEH frame only for the state, the dates have no destructor:
/// `NationalTeams::record_club_call_ups(team, b, p)`: sorts the team's squad (`club::SQUAD`, 50 slots) by club (qsort
/// with `compare_by_club`). With the fixture: its date (`.day()`, `.year()`; a day earlier for the second team
/// `exe::club_is_national_team` or with `b`); counts the consecutive called-up players of each club (`.club_job()`),
/// skipping the empty slots, the persons out of range (`G_STAFF_COUNT`) and those of another squad (`.playing_squad()`
/// bit 3 without `b`, bit 2 with it), and when the club changes adds the previous club's count to its record
/// (add_club_callups), and the last club's at the end (the original never recorded it; fixed).
/// Original: `NationalTeams::record_club_call_ups` (0x7771c0, national_teams.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn record_club_call_ups(this: usize, team: usize, b: u32, p: usize) {
    let p = Fixture(p);
    let team = Club(team);
    let mut d = [0u8; 8];
    exe::date_date_54a110((d.as_mut_ptr()) as usize);
    exe::crt_qsort(team.addr() + club::SQUAD, 0x32, 4, 0x778ef0);
    if p.is_null() {
        return;
    }
    let (mut t1, mut t2) = ([0u8; 8], [0u8; 8]);
    // simplification: the original pushes the shorts +0x2a and +0x28 with the high part of the register; 0x549ef0 only reads the shorts
    let r = exe::new_date((t1.as_mut_ptr()) as *mut u8 as usize, p.day() as u32, p.year() as u32);
    exe::date_operator_3d((d.as_mut_ptr()) as usize, (t2.as_mut_ptr()) as usize, r);
    if exe::club_is_national_team(team) != 0 || b != 0 {
        let r = exe::date_sub_days((d.as_mut_ptr()) as *mut u8 as usize, (t2.as_mut_ptr()) as *mut u8 as usize, 1);
        exe::date_operator_3d((d.as_mut_ptr()) as usize, (t1.as_mut_ptr()) as usize, r);
    }
    let mut previous = 0usize;
    let mut count: u8 = 0;
    for i in 0..0x32usize {
        let s = Staff(team.squad(i));
        if s.is_null() || read_usize(s.addr()) as i32 >= read_usize(G_STAFF_COUNT) as i32 {
            continue;
        }
        let marks = s.playing_squad();
        if (b == 0 && marks & 8 != 0) || (b != 0 && marks & 4 != 0) {
            continue;
        }
        let c = s.club_job();
        if c == Club(previous) && previous != 0 {
            count = count.wrapping_add(1);
            continue;
        }
        if previous != 0 && !add_club_callups(this, previous, count, d.as_mut_ptr()) {
            return;
        }
        previous = c.addr();
        count = 1;
    }
    // fix (DEFEITOS_DO_ORIGINAL 0x7772f7): the original records a club only when the next called-up player is of
    // another club and leaves after the 50th slot, so the last club in the order was never recorded
    if previous != 0 {
        fixed!("0x7772f7", "call-ups of the last club {:#x} ({}) recorded", previous, count);
        add_club_callups(this, previous, count, d.as_mut_ptr());
    }
}

/// Builds the per-nation table of a new game: counts each nation's people, sizes the senior and under-21 reserve
/// pools, allocates them, builds the pools and picks the first squads.
///
/// `NationalTeams::init_tables()`. The table (`national_teams_fields::NATION_RECORDS`): `G_NATION_COUNT` records of
/// 0x6e bytes (`exe::crt_calloc`; failing, the error box at line 0xd9 and nothing else); the queued competitions
/// (`national_teams_fields::NEXT_COMPETITIONS`, `exe::crt_malloc`, one dword per nation) and the Olympic marks
/// (`national_teams_fields::OLYMPIC_NATION_MARKS`, a byte per nation). For each staff member with a nation
/// (`.nation()`) the nation's count (word +0) goes up; a national job (`.national_job()`) held in a player role
/// (`exe::database_is_player_job` of `.job_for_nation()`) is left (`exe::database_remove_staff_from_club`, flags 0, 1,
/// 0). For each nation: no current or queued competition (−1); the senior pool starts
/// (`national_squad_record::RESERVE_START`) at the running total and takes the count within 10..100 (byte +0xc), its
/// first level that many (`national_squad_record::RESERVE_LEVEL_CAPACITY`) or, with 100, 10 and the other three levels
/// (+0x12, +0x16, +0x1a) 30 each; the under-21 pool starts (+0x1d) at its own running total and takes the count within
/// 10..50 (+0x21), its first level (+0x23) the senior size or, with 50, 5 and the other three (+0x27, +0x2b, +0x2f)
/// 15 each. The two pools (`national_teams_fields::RESERVE_POOLS`, sizes at +0x14 and +0x18, a dword per slot; failing,
/// the error box at line 0x12c or 0x137). Then the pools are built (`exe::nationalteams_build_selection_pools`) and,
/// for each nation from the second one with a continent (`.continent()`), the senior and under-21 squads are picked
/// (`exe::nationalteams_select_squad`, types 0 and 2, today), the called-up marks cleared
/// (`national_squad_record::CALLED_UP_MARK`, `national_squad_record::U21_CALLED_UP_MARK`, +0x57) and the B squad's
/// largest size (+0x56) set to 24. Both pools are sized by the senior total (the under-21 one is larger than it needs;
/// the under-21 total only sets the starts).
/// Original: `NationalTeams::init_tables` (0x76a840, national_teams.cpp, thiscall, ret 0).
pub(crate) unsafe extern "thiscall" fn nationalteams_init_tables(this: usize) {
    use national_squad_record as r;
    let n = read_i32(G_NATION_COUNT);
    let t = exe::crt_calloc(n as u32, 0x6e);
    write_usize(this + national_teams_fields::NATION_RECORDS, t);
    if t == 0 {
        show_error_at(NATIONAL_TEAMS_CPP, 0xd9);
        return;
    }
    write_usize(this + national_teams_fields::NEXT_COMPETITIONS, exe::crt_malloc((n as u32).wrapping_mul(4)));
    write_usize(this + national_teams_fields::OLYMPIC_NATION_MARKS, exe::crt_calloc(1, read_u32(G_NATION_COUNT)));
    for i in 0..read_i32(G_STAFF_COUNT) {
        let s = Staff(read_usize(G_STAFF_TABLE).wrapping_add((i as usize).wrapping_mul(staff::SIZE)));
        let nation = s.nation();
        if !nation.is_null() {
            let c = read_usize(this + national_teams_fields::NATION_RECORDS) + read_u32(nation.addr()) as usize * 0x6e;
            write_u16(c, read_u16(c).wrapping_add(1));
        }
        if !s.national_job().is_null() && exe::database_is_player_job(s.job_for_nation() as i8) != 0 {
            exe::database_remove_staff_from_club(s.national_job(), s, 0usize, 1, 0);
        }
    }
    let (mut senior, mut u21) = (0u32, 0u32);
    for i in 0..read_i32(G_NATION_COUNT) as usize {
        let rec = |o: usize| read_usize(this + national_teams_fields::NATION_RECORDS) + i * 0x6e + o;
        write_i32(rec(r::CURRENT_COMPETITION), -1);
        write_i32(read_usize(this + national_teams_fields::NEXT_COMPETITIONS) + i * 4, -1);
        write_u32(rec(r::RESERVE_START), senior);
        let count = read_i16(rec(0));
        let size = count.clamp(10, 100) as u8; // sma4: the senior pool size
        write_u8(rec(0xc), size);
        senior += size as u32;
        if size < 100 {
            write_u8(rec(r::RESERVE_LEVEL_CAPACITY), size);
        } else {
            covered!("sma_4 full senior pool");
            write_u8(rec(r::RESERVE_LEVEL_CAPACITY), 10);
            for o in [0x12, 0x16, 0x1a] {
                write_u8(rec(o), 0x1e);
            }
        }
        write_u32(rec(0x1d), u21);
        let size21 = count.clamp(10, 0x32) as u8; // sma4: the under-21 pool size
        write_u8(rec(0x21), size21);
        u21 += size21 as u32;
        if size21 < 0x32 {
            write_u8(rec(0x23), read_u8(rec(0xc)));
        } else {
            write_u8(rec(0x23), 5);
            for o in [0x27, 0x2b, 0x2f] {
                write_u8(rec(o), 0xf);
            }
        }
    }
    write_u32(this + national_teams_fields::RESERVE_POOL_SIZE, senior);
    let p = exe::crt_calloc(senior, 4);
    write_usize(this + national_teams_fields::RESERVE_POOLS, p);
    if p == 0 {
        show_error_at(NATIONAL_TEAMS_CPP, 0x12c);
        return;
    }
    write_u32(this + national_teams_fields::U21_RESERVE_POOL_SIZE, senior);
    let p = exe::crt_calloc(senior, 4);
    write_usize(this + national_teams_fields::RESERVE_POOLS + 4, p);
    if p == 0 {
        show_error_at(NATIONAL_TEAMS_CPP, 0x137);
        return;
    }
    exe::nationalteams_build_selection_pools(this);
    for i in 1..read_i32(G_NATION_COUNT) as usize {
        let nation = Nation(read_usize(G_NATION_TABLE) + i * 0x122);
        if nation.continent() == 0 {
            continue;
        }
        covered!("sma_4 first squads");
        exe::nationalteams_select_squad(this, nation, 0, G_CURRENT_DATE, 0usize, 0);
        exe::nationalteams_select_squad(this, Nation(read_usize(G_NATION_TABLE) + i * 0x122), 2, G_CURRENT_DATE, 0usize, 0);
        let rec = read_usize(this + national_teams_fields::NATION_RECORDS) + i * 0x6e;
        write_u8(rec + r::CALLED_UP_MARK, 0);
        write_u8(rec + r::U21_CALLED_UP_MARK, 0);
        write_u8(rec + national_squad_record::B_MAX_SQUAD_SIZE, 0x18); // sma4: the B squad's largest size
        write_u8(rec + national_squad_record::B_CALLED_UP_MARK, 0);
    }
}

/// Comparer for `nationalteams_init_tables`.
///
/// The tables are allocated once per game: only the original runs, and the sizes it leaves are checked against the
/// rule (each nation's senior pool within 10..100 and under-21 within 10..50 of its count, the starts the running
/// totals, both pool sizes the senior total).
pub(crate) unsafe extern "thiscall" fn compare_nationalteams_init_tables(this: usize) {
    original_fn::<unsafe extern "thiscall" fn(usize)>(IDX_NATIONALTEAMS_INIT_TABLES)(this);
    let t = read_usize(this + national_teams_fields::NATION_RECORDS);
    if t == 0 || read_usize(this + national_teams_fields::RESERVE_POOLS + 4) == 0 {
        return;
    }
    let (mut senior, mut u21, mut ok) = (0u32, 0u32, true);
    for i in 0..read_i32(G_NATION_COUNT) as usize {
        let rec = t + i * 0x6e;
        let count = read_i16(rec);
        ok &= read_u32(rec + national_squad_record::RESERVE_START) == senior && read_u32(rec + national_squad_record::U21_RESERVE_START) == u21;
        ok &= read_u8(rec + national_squad_record::RESERVE_POOL_SIZE) == count.clamp(10, 100) as u8 && read_u8(rec + national_squad_record::U21_RESERVE_POOL_SIZE) == count.clamp(10, 0x32) as u8;
        senior += read_u8(rec + national_squad_record::RESERVE_POOL_SIZE) as u32;
        u21 += read_u8(rec + national_squad_record::U21_RESERVE_POOL_SIZE) as u32;
    }
    ok &= read_u32(this + national_teams_fields::RESERVE_POOL_SIZE) == senior && read_u32(this + national_teams_fields::U21_RESERVE_POOL_SIZE) == senior;
    SCOREBOARD.record(ok, || format!("nationalteams_init_tables: totals {} / {} against {} / {}", read_u32(this + national_teams_fields::RESERVE_POOL_SIZE), read_u32(this + national_teams_fields::U21_RESERVE_POOL_SIZE), senior, u21));
}

/// "E:\dev\CM3\cm3 00-01\cm3\code\national_teams.cpp", the file of the error box.
pub(crate) const NATIONAL_TEAMS_CPP: usize = 0xa5b2a4;

/// Builds the national teams object for a new game (`save` 0) or from the saved game.
///
/// `NationalTeams::NationalTeams(save)`: the new qualifiers list (`national_teams_fields::NEW_QUALIFIERS`, an inline
/// LLIST) is built; the CD is checked (`find_game_cd`: the first CD drive holding cm0102.exe, else the "Insert CD" box
/// and again); a new game loads the player setup (`player_setup_cfg_load(4, 0)`). The FIFA rankings
/// (`FIFA_RANKING`: `operator new(0xd)` and `FIFA_RANKINGS::FIFA_RANKINGS(save)`, 0 when the allocation fails), the
/// call-up list (`CALL_UP_LIST`) and the club marks (`CLUB_MARKS`) cleared, and the club call-up records
/// (`CLUB_CALL_UP_RECORDS`, `calloc(clubs without the national sides, 6)`; none: the national_teams.cpp box of line
/// 0x2163, and it goes on). With a save, `load_dat(save)`; without one, or when the load returns 0, `init_tables()`.
/// Returns this.
/// Original: `NationalTeams::NationalTeams` (0x76a4e0, national_teams.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn nationalteams_constructor(this: usize, save: usize) -> usize {
    use national_teams_fields as f;
    exe::new_llist(this + f::NEW_QUALIFIERS);
    find_game_cd(NATIONAL_TEAMS_CD_DRIVE_TYPE_JUMP, NATIONAL_TEAMS_CD_FOUND_TEST);
    if save == 0 {
        let player_setup: unsafe extern "C" fn(u32, u32) = core::mem::transmute(FN_PLAYER_SETUP_CFG_LOAD);
        player_setup(4, 0);
    }
    let rankings = exe::crt_operator_new(0xd);
    let rankings = if rankings != 0 {
        let construct: unsafe extern "thiscall" fn(usize, usize) -> usize = core::mem::transmute(FN_FIFA_RANKINGS_CONSTRUCTOR);
        construct(rankings, save)
    } else {
        0
    };
    write_usize(this + f::FIFA_RANKING, rankings);
    write_usize(this + f::CALL_UP_LIST, 0);
    write_usize(this + f::CLUB_MARKS, 0);
    let records = exe::crt_calloc(club_call_up_record_count() as u32, 6);
    write_usize(this + f::CLUB_CALL_UP_RECORDS, records);
    if records == 0 {
        show_error_at(NATIONAL_TEAMS_CPP, 0x2163);
    }
    let load: unsafe extern "thiscall" fn(usize, usize) -> u32 = core::mem::transmute(FN_NATIONALTEAMS_LOAD_DAT);
    if save == 0 || load(this, save) == 0 { // sx15_8: a new game builds the tables
        let init: unsafe extern "thiscall" fn(usize) = core::mem::transmute(FN_NATIONALTEAMS_INIT_TABLES);
        init(this);
    }
    this
}

/// Comparer for `nationalteams_constructor`: it allocates the object's tables and asks for the CD (it cannot run
/// twice), so only the original runs; the copy is proven by the save proof (a new game saved, and the holiday save
/// loaded).
pub(crate) unsafe extern "thiscall" fn compare_nationalteams_constructor(this: usize, save: usize) -> usize {
    // ponytail: builds the object once; the save proof checks the copy
    original_fn::<unsafe extern "thiscall" fn(usize, usize) -> usize>(IDX_NATIONALTEAMS_CONSTRUCTOR)(this, save)
}

/// Reads the national teams object back from the saved game.
///
/// `NationalTeams::load_dat(save)`: no save: 0, no box. The "national_teams.dat" item (`zopen` with 0, 0x16, 4); then
/// each step checked, a failure showing the national_teams.cpp box of its line and returning 0 with the item left
/// open:
/// - the nation records (`NATION_RECORDS`, `malloc(nations × 0x6e)`, none: line 0x1f83), the next competitions
///   (`NEXT_COMPETITIONS`, `malloc(nations × 4)`) and the Olympic marks (`OLYMPIC_NATION_MARKS`, `calloc(1, nations)`)
///   allocated, and the nations' records read (line 0x1f91);
/// - the senior reserve pool (size +0x14, table +0xc; lines 0x1f98, 0x1fa0, 0x1fa8) and the under-21 one (size +0x18,
///   table +0x10; lines 0x1fc0, 0x1fc8, 0x1fd0), person ids turned into persons (`load_reserve_pool`);
/// - the call-up count (2 bytes, line 0x1fe8); with a count, a new list (`operator new(0xe)` and `LLIST::LLIST`, 0 when
///   the allocation fails) into `CALL_UP_LIST` and that many 0x12-byte call-ups appended (line 0x1ffa);
/// - the club call-up records (`CLUB_CALL_UP_RECORDS`, 6 bytes per club without the national sides): when all were
///   read and there are clubs, each record with entries (+5) gets its capacity (+4) = the count and a new vector
///   (+0, `malloc(capacity × 9)`, none: line 0x2013) with that many 9-byte entries (line 0x201a); a short read of
///   the records skips them silently;
/// - the next competitions (4 bytes per nation; a short read fills them all with −1) and the Olympic marks (1 byte per
///   nation, unchecked).
/// The item closed; returns 1.
///
/// Defect of the original: a club record with no entries keeps the vector pointer it had when the game was saved (a
/// pointer of the old session); nothing reads it while the count is 0, but the destructor frees every non-zero
/// pointer. [inference: whether the game ever leaves a non-zero pointer with count 0]
/// Original: `NationalTeams::load_dat` (0x7763b0, national_teams.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn nationalteams_load_dat(this: usize, save: usize) -> u32 {
    use national_teams_fields as f;
    let clubs = club_call_up_record_count();
    if save == 0 {
        return 0;
    }
    let mut z = exe::zopen(save, NATIONAL_TEAMS_DAT, 0, 0x16, 4);
    let fail = |line: u32| {
        show_error_at(NATIONAL_TEAMS_CPP, line);
        0
    };
    if z == 0 {
        return fail(0x1f7a);
    }
    covered!("sx15_8 load national teams");
    let records = exe::crt_malloc(read_u32(G_NATION_COUNT).wrapping_mul(0x6e));
    write_usize(this + f::NATION_RECORDS, records);
    if records == 0 {
        return fail(0x1f83);
    }
    write_usize(this + f::NEXT_COMPETITIONS, exe::crt_malloc(read_u32(G_NATION_COUNT) << 2));
    write_usize(this + f::OLYMPIC_NATION_MARKS, exe::crt_calloc(1, read_u32(G_NATION_COUNT)));
    if exe::zread(read_usize(this + f::NATION_RECORDS), 0x6e, read_u32(G_NATION_COUNT), z) != read_u32(G_NATION_COUNT) {
        return fail(0x1f91);
    }
    // the two reserve pools: sizes at +0x14 and +0x18, tables at RESERVE_POOLS (+0xc) and +0x10
    if !load_reserve_pool(this, 0x14, f::RESERVE_POOLS, z, [0x1f98, 0x1fa0, 0x1fa8])
        || !load_reserve_pool(this, 0x18, f::RESERVE_POOLS + 4, z, [0x1fc0, 0x1fc8, 0x1fd0])
    {
        return 0;
    }
    let mut count = 0u16;
    if exe::zread(&mut count as *mut u16 as usize, 2, 1, z) != 1 {
        return fail(0x1fe8);
    }
    if count != 0 {
        let mut call_up = [0u8; 0x12];
        exe::date_date_54a110(call_up.as_mut_ptr() as usize + 8); // the call-up's date, read over right after
        let list = exe::crt_operator_new(0xe);
        write_usize(this + f::CALL_UP_LIST, if list != 0 { exe::new_llist(list) } else { 0 });
        for _ in 0..count as i16 {
            if exe::zread(call_up.as_mut_ptr() as usize, 0x12, 1, z) != 1 {
                return fail(0x1ffa);
            }
            exe::llist_add_tail(read_usize(this + f::CALL_UP_LIST), call_up.as_ptr() as usize, 0x12);
        }
    }
    if exe::zread(read_usize(this + f::CLUB_CALL_UP_RECORDS), 6, clubs as u32, z) == clubs as u32 && clubs > 0 {
        for k in 0..clubs {
            let rec = read_usize(this + f::CLUB_CALL_UP_RECORDS) + k as usize * 6;
            let entries = read_i8(rec + 5);
            if entries == 0 {
                continue;
            }
            write_i8(rec + 4, entries);
            let vector = exe::crt_malloc((read_i8(rec + 4) as i32 * 9) as u32);
            write_usize(rec, vector);
            if vector == 0 {
                return fail(0x2013);
            }
            if exe::zread(vector, 9, entries as i32 as u32, z) != entries as i32 as u32 {
                return fail(0x201a);
            }
        }
    }
    let next = read_usize(this + f::NEXT_COMPETITIONS);
    if exe::zread(next, 4, read_u32(G_NATION_COUNT), z) != read_u32(G_NATION_COUNT) {
        for k in 0..read_u32(G_NATION_COUNT) as usize {
            write_i32(next + k * 4, -1);
        }
    }
    exe::zread(read_usize(this + f::OLYMPIC_NATION_MARKS), 1, read_u32(G_NATION_COUNT), z);
    exe::zclose(&mut z);
    1 // sx15_8: loaded (the constructor does not rebuild the tables)
}

/// Comparer for `nationalteams_load_dat`: it reads the save's item (the position moves; it cannot run twice), so only
/// the original runs; the copy is proven by loading the holiday save in the save proof (levas/N/CARGA).
pub(crate) unsafe extern "thiscall" fn compare_nationalteams_load_dat(this: usize, save: usize) -> u32 {
    // ponytail: reads the container once; the save proof loads the holiday save with and without the batch
    original_fn::<unsafe extern "thiscall" fn(usize, usize) -> u32>(IDX_NATIONALTEAMS_LOAD_DAT)(this, save)
}

/// Writes the national teams object into the saved game.
///
/// `NationalTeams::save_dat(save)`: the "national_teams.dat" item (`zopen` with 1, 0x16, 4); then each step checked, a
/// failure showing the national_teams.cpp box of its line and returning with the item left open:
/// - the nations' records (`NATION_RECORDS`, nations × 0x6e bytes; open: line 0x2046, write: 0x204e);
/// - the senior reserve pool (size +0x14, table +0xc; lines 0x2055, 0x206e) and the under-21 one (size +0x18, table
///   +0x10; lines 0x2086, 0x209f), as person ids (`save_reserve_pool`);
/// - the call-up count (2 bytes: the list's count, 0 without a list; line 0x20bf) and, with a list, every 0x12-byte
///   call-up from its head (`LLIST::get_next`, the cursor reset before; line 0x20cd);
/// - the club call-up records (`CLUB_CALL_UP_RECORDS`, 6 bytes per club without the national sides; line 0x20d6) and,
///   for each record with entries (+5), its vector (+0) of that many 9-byte entries (line 0x20e3);
/// - the next competitions (`NEXT_COMPETITIONS`, 4 bytes per nation; line 0x20ec) and the Olympic marks
///   (`OLYMPIC_NATION_MARKS`, 1 byte per nation; line 0x20f3).
/// The item closed, then the FIFA rankings write their own item (`FIFA_RANKINGS::save(save)`).
/// Original: `NationalTeams::save_dat` (0x776a20, national_teams.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn nationalteams_save_dat(this: usize, save: usize) {
    use national_teams_fields as f;
    let clubs = club_call_up_record_count();
    let mut z = exe::zopen(save, NATIONAL_TEAMS_DAT, 1, 0x16, 4);
    let fail = |line: u32| show_error_at(NATIONAL_TEAMS_CPP, line);
    if z == 0 {
        return fail(0x2046);
    }
    covered!("sx15_9 save national teams");
    if exe::zwrite(read_usize(this + f::NATION_RECORDS), 0x6e, read_u32(G_NATION_COUNT), z) != read_u32(G_NATION_COUNT) {
        return fail(0x204e);
    }
    // the two reserve pools: sizes at +0x14 and +0x18, tables at RESERVE_POOLS (+0xc) and +0x10
    if !save_reserve_pool(this, 0x14, f::RESERVE_POOLS, z, [0x2055, 0x206e])
        || !save_reserve_pool(this, 0x18, f::RESERVE_POOLS + 4, z, [0x2086, 0x209f])
    {
        return;
    }
    let mut count = 0u32;
    let list = read_usize(this + f::CALL_UP_LIST);
    if list != 0 {
        count = read_u16(list + llist::COUNT) as u32;
        write_usize(list + llist::CURSOR, read_usize(list + llist::HEAD));
    }
    if exe::zwrite(&mut count as *mut u32 as usize, 2, 1, z) != 1 {
        return fail(0x20bf);
    }
    let list = read_usize(this + f::CALL_UP_LIST);
    if list != 0 {
        write_usize(list + llist::CURSOR, read_usize(list + llist::HEAD));
        let mut call_up = exe::llist_get_next(read_usize(this + f::CALL_UP_LIST));
        while call_up != 0 {
            if exe::zwrite(call_up, 0x12, 1, z) != 1 {
                return fail(0x20cd);
            }
            call_up = exe::llist_get_next(read_usize(this + f::CALL_UP_LIST));
        }
    }
    if exe::zwrite(read_usize(this + f::CLUB_CALL_UP_RECORDS), 6, clubs as u32, z) != clubs as u32 {
        return fail(0x20d6);
    }
    for k in 0..clubs.max(0) as usize {
        let rec = read_usize(this + f::CLUB_CALL_UP_RECORDS) + k * 6;
        let entries = read_i8(rec + 5) as i32;
        if entries != 0 && exe::zwrite(read_usize(rec), 9, entries as u32, z) != entries as u32 {
            return fail(0x20e3);
        }
    }
    if exe::zwrite(read_usize(this + f::NEXT_COMPETITIONS), 4, read_u32(G_NATION_COUNT), z) != read_u32(G_NATION_COUNT) {
        return fail(0x20ec);
    }
    let marks = read_u32(G_NATION_COUNT); // sx15_9: the Olympic marks, one byte per nation
    if exe::zwrite(read_usize(this + f::OLYMPIC_NATION_MARKS), 1, marks, z) != marks {
        return fail(0x20f3);
    }
    exe::zclose(&mut z);
    let rankings_save: unsafe extern "thiscall" fn(usize, usize) = core::mem::transmute(FN_FIFA_RANKINGS_SAVE);
    rankings_save(read_usize(this + f::FIFA_RANKING), save);
}

/// Comparer for `nationalteams_save_dat`: it writes the save's item (it cannot run twice), so only the original runs;
/// the copy is proven by the save proof (the .qst written with and without the batch).
pub(crate) unsafe extern "thiscall" fn compare_nationalteams_save_dat(this: usize, save: usize) {
    // ponytail: writes the container once; the save proof compares the .qst
    original_fn::<unsafe extern "thiscall" fn(usize, usize)>(IDX_NATIONALTEAMS_SAVE_DAT)(this, save)
}

/// Frees what the national teams object owns, without clearing the fields.
///
/// `NationalTeams::~NationalTeams()`: the FIFA rankings (`FIFA_RANKING`: destructor and `delete`), the call-up list
/// (`CALL_UP_LIST`: `LLIST::~LLIST` and `delete`), then `free` of the nation records, the next competitions and the two
/// reserve pools; each club call-up record's vector and then the records (`CLUB_CALL_UP_RECORDS`, the club count read
/// again at each step); the club marks (`CLUB_MARKS`) and the Olympic marks; last, the inline new qualifiers list
/// (`NEW_QUALIFIERS`, `LLIST::~LLIST`). Run by free_game_data (0x8301ca) when a game is closed (another one loaded,
/// back to the menu).
/// Original: `NationalTeams::~NationalTeams` (0x76a710, national_teams.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn nationalteams_destructor(this: usize) {
    use national_teams_fields as f;
    let rankings = read_usize(this + f::FIFA_RANKING);
    if rankings != 0 {
        let destroy: unsafe extern "thiscall" fn(usize) = core::mem::transmute(FN_FIFA_RANKINGS_DESTRUCTOR);
        destroy(rankings);
        exe::crt_operator_delete(rankings);
    }
    let list = read_usize(this + f::CALL_UP_LIST);
    if list != 0 {
        exe::drop_llist(list);
        exe::crt_operator_delete(list);
    }
    for field in [f::NATION_RECORDS, f::NEXT_COMPETITIONS, f::RESERVE_POOLS, f::RESERVE_POOLS + 4] {
        let p = read_usize(this + field);
        if p != 0 {
            exe::crt_free(p);
        }
    }
    if read_usize(this + f::CLUB_CALL_UP_RECORDS) != 0 {
        covered!("sx15_9 national teams destroyed");
        let mut k = 0;
        while k < club_call_up_record_count() {
            let vector = read_usize(read_usize(this + f::CLUB_CALL_UP_RECORDS) + k as usize * 6);
            if vector != 0 {
                exe::crt_free(vector);
            }
            k += 1;
        }
        exe::crt_free(read_usize(this + f::CLUB_CALL_UP_RECORDS));
    }
    for field in [f::CLUB_MARKS, f::OLYMPIC_NATION_MARKS] {
        let p = read_usize(this + field);
        if p != 0 {
            exe::crt_free(p);
        }
    }
    exe::drop_llist(this + f::NEW_QUALIFIERS);
}

/// Comparer for `nationalteams_destructor`: it frees the tables (it cannot run twice), so only the original runs; the
/// copy runs in the save proof when the holiday save is loaded over a game (free_game_data destroys the object first).
pub(crate) unsafe extern "thiscall" fn compare_nationalteams_destructor(this: usize) {
    // ponytail: frees once; nothing to compare after it
    original_fn::<unsafe extern "thiscall" fn(usize)>(IDX_NATIONALTEAMS_DESTRUCTOR)(this)
}

/// One reserve pool read back from the saved game: its size (4 bytes into `this + count_field`), a new table of size
/// dwords (`malloc`, into `this + pool_field`) and the size person ids, each turned into the person (−1: none). False
/// after the national_teams.cpp box of the failing step (`lines`: the size, the allocation, the ids).
pub(crate) unsafe fn load_reserve_pool(this: usize, count_field: usize, pool_field: usize, z: usize, lines: [u32; 3]) -> bool {
    if exe::zread(this + count_field, 4, 1, z) != 1 {
        show_error_at(NATIONAL_TEAMS_CPP, lines[0]);
        return false;
    }
    let pool = exe::crt_malloc(read_u32(this + count_field) << 2);
    write_usize(this + pool_field, pool);
    if pool == 0 {
        show_error_at(NATIONAL_TEAMS_CPP, lines[1]);
        return false;
    }
    let count = read_i32(this + count_field);
    if exe::zread(pool, 4, count as u32, z) != count as u32 {
        show_error_at(NATIONAL_TEAMS_CPP, lines[2]);
        return false;
    }
    for k in 0..count {
        let slot = read_usize(this + pool_field) + k as usize * 4;
        let id = read_i32(slot);
        write_usize(slot, if id != -1 { staff_at(id as isize).addr() } else { 0 }); // sx15_8: id to person
    }
    true
}

/// One reserve pool written to the saved game: its size (4 bytes from `this + count_field`), then the table at
/// `this + pool_field` with each person turned into his id (none: −1), written as size dwords and turned back into
/// persons (−1: none). False after the national_teams.cpp box of the failing step (`lines`: the size, the ids), with
/// the table left as ids when the ids failed.
pub(crate) unsafe fn save_reserve_pool(this: usize, count_field: usize, pool_field: usize, z: usize, lines: [u32; 2]) -> bool {
    if exe::zwrite(this + count_field, 4, 1, z) != 1 {
        show_error_at(NATIONAL_TEAMS_CPP, lines[0]);
        return false;
    }
    let pool = read_usize(this + pool_field);
    for k in 0..read_i32(this + count_field).max(0) as usize {
        let person = read_usize(pool + k * 4);
        write_i32(pool + k * 4, if person != 0 { read_i32(person) } else { -1 }); // the person's id (+0)
    }
    let count = read_u32(this + count_field);
    if exe::zwrite(read_usize(this + pool_field), 4, count, z) != count {
        show_error_at(NATIONAL_TEAMS_CPP, lines[1]);
        return false;
    }
    let pool = read_usize(this + pool_field);
    for k in 0..(count as i32).max(0) as usize {
        let id = read_i32(pool + k * 4);
        write_usize(pool + k * 4, if id != -1 { staff_at(id as isize).addr() } else { 0 });
    }
    true
}

/// `FIFA_RANKINGS::FIFA_RANKINGS(save)` (thiscall, ret 4, returns this): the rankings, from the save when one is given.
pub(crate) const FN_FIFA_RANKINGS_CONSTRUCTOR: usize = 0x58cea0;

/// `NationalTeams::load_dat(save)` (thiscall, ret 4): this item's loader, called by the constructor through the exe.
pub(crate) const FN_NATIONALTEAMS_LOAD_DAT: usize = 0x7763b0;

/// `NationalTeams::init_tables()` (thiscall, ret 0): the tables of a new game (Rust since sma_4).
pub(crate) const FN_NATIONALTEAMS_INIT_TABLES: usize = 0x76a840;

/// "national_teams.dat", the national teams item of the saved game.
pub(crate) const NATIONAL_TEAMS_DAT: usize = 0xa63020;

/// The `jne` on the drive type of the constructor's CD check (nops in a no-CD exe such as cm0102-1080).
pub(crate) const NATIONAL_TEAMS_CD_DRIVE_TYPE_JUMP: usize = 0x76a543;

/// The `test eax, eax` on the found file of the constructor's CD check (`xor` in a no-CD exe).
pub(crate) const NATIONAL_TEAMS_CD_FOUND_TEST: usize = 0x76a586;

/// `FIFA_RANKINGS::save(save)` (thiscall, ret 4): the rankings' own item of the saved game.
pub(crate) const FN_FIFA_RANKINGS_SAVE: usize = 0x58dae0;

/// `FIFA_RANKINGS::~FIFA_RANKINGS()` (thiscall, ret 0).
pub(crate) const FN_FIFA_RANKINGS_DESTRUCTOR: usize = 0x58cf20;

/// Writes the headline or the body of the news on how a club's players did for their nation (news 0x24, sent to the
/// club's manager by `send_club_international_report_news`).
///
/// The news item carries the match record, the highlighted player (the national side's highlight when he is from the
/// club, else −1), how many of the club's players took part, the club, up to four players, the marker 0x420e9, a
/// draw of 0 or 1 and each player's performance code (`match_performance_code`: 1 missed a penalty, 2/8/0x20/0x40
/// scored one/two/three/more, 4 left the pitch early, 0x10 man of the match).
///
/// Headline (`full` = 0): `intl_headline`. Body: the players' names, both sides' names (the nation's main side),
/// the fixture label (form 1, "friendly" lowercased) and the score line; then `intl_body_highlight` when there is a
/// highlighted player, else `intl_body_players`; then the links (`intl_body_links`). The templates are picked from the
/// trees by the result (won, drawn, lost), the first rule whose mask the first player's code holds (0x44, 0x14, 0x40,
/// 0x24, 0x20, 8, 0x12, 0x10, 2, 4, 1; not all in every tree), and the draw.
///
/// Defects of the original: with more than four players of the club, the players' slots are not read, so the marker is
/// not where the original looks for it: there are no codes, the texts use the count sentence and, with a highlighted
/// player, the template is picked by a draw that was never read (an uninitialised stack dword; the copy uses 0 and the
/// comparer leaves that case to the original).
/// Original: `NationalTeams::write_club_players_international_text` (0x770d20, national_teams.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn write_club_players_international_text(_this: usize, news: usize, full: u32, out: usize) {
    if full == 0 {
        intl_headline(news, out);
        return;
    }
    let r = IntlReport::read(news);
    let mut t = intl_body_texts(&r);
    if r.highlight[0] as i32 == -1 {
        intl_body_players(&r, &mut t, out);
    } else {
        intl_body_highlight(&r, &mut t, out);
    }
    intl_body_links(&r, &t, out);
}

/// Comparer for `write_club_players_international_text`: side by side into two Texts (`compare_text_writer`); the
/// highlighted body with more than four players (a template picked by an uninitialised stack dword) runs only the
/// original.
pub(crate) unsafe extern "thiscall" fn compare_write_club_players_international_text(this: usize, news: usize, full: u32, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_WRITE_CLUB_PLAYERS_INTERNATIONAL_TEXT);
    if full != 0 && IntlReport::read(news).draw_uninitialized() {
        covered!("sx15_3 uninitialized draw");
        return o(this, news, full, out);
    }
    compare_text_writer(out, || o(this, news, full, out), |t| write_club_players_international_text(this, news, full, t),
        || format!("write_club_players_international_text(news {:#x}, full {})", news, full));
}

/// Writes the headline or the body of the news (type 0x1d) that a club's players were called up by a national team.
///
/// The slots (`national_teams_post_call_up_news`): 0 the national team (club id), 1 the player's club, 2 no opponents,
/// 3 the competition, 4 the player count, 5 the second team, 6 the opponent count, 7..9 the opponents (club ids),
/// 10.. four per player (id and name ids). With fewer than four players their names are read
/// (`read_call_up_players`), repeats dropped from the count.
///
/// Without opponents (slot 2 set) the text names the competition (`write_call_up_without_opponents`). Otherwise the
/// national team's name is formatted (`exe::club_get_national_team_name`, 100 bytes, with the second-team flag), the
/// opponents read when there are one to three (`write_call_up_opponents`) and the headline
/// (`write_call_up_headline`) or the body (`write_call_up_body`) written.
///
/// Defect of the original: with opponents and none to read (slot 6 zero or negative), the bodies that name the
/// opponents (up to three) append a 300-byte stack buffer that was never written (stack garbage); the copy writes an
/// empty phrase and the comparer leaves that case to the original.
/// Original: `NationalTeams::write_call_up_news_text` (0x76e3b0, national_teams.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn write_call_up_news_text(_this: usize, news: usize, body: u32, out: usize) {
    let slot = |k: u32| exe::newsitem_get_slot(news, k);
    let team = club_at(slot(0) as i32 as isize);
    let club_ = club_at(slot(1) as i32 as isize);
    let no_opponents = slot(2) as u8 != 0;
    let comp = Competition(club_comp_record(slot(3) as usize));
    let mut count = slot(4) as u8 as i8;
    let second = slot(5) as u8 as i8 as i32;
    let body = body != 0;
    let mut players = CallUpPlayers { ids: [0; 3], first: [0; 3], second: [0; 3], common: [0; 3], names: [[0; 200]; 3] };
    if count < 4 {
        let (p, repeats) = read_call_up_players(news, count, body);
        players = p;
        count -= repeats;
    }
    if no_opponents {
        covered!("sx15_4 call-up without opponents");
        write_call_up_without_opponents(out, body, team, club_, comp, &players, count);
        return;
    }
    let mut team_name = [0u8; 100];
    exe::club_get_national_team_name(team, second as usize, team_name.as_mut_ptr() as usize, 100, 2, 1);
    let opponents = slot(6) as u8 as i8;
    let mut clubs = [Club(0); 3];
    if opponents < 4 {
        for k in 0..opponents.max(0) as usize {
            clubs[k] = club_at(slot(7 + k as u32) as i32 as isize);
        }
    }
    let mut versus = [0u8; 300]; // the original leaves it unwritten with no opponent (defect)
    write_call_up_opponents(&mut clubs, opponents, &mut versus);
    if !body {
        covered!("sx15_4 call-up headline");
        write_call_up_headline(out, team, club_, second, &players, count);
    } else {
        covered!("sx15_4 call-up body");
        write_call_up_body(out, team, club_, second, &players, count, opponents, &clubs, &team_name, &versus);
    }
}

/// Comparer for `write_call_up_news_text`: side by side into two Texts (`compare_text_writer`). A body with opponents
/// and none to read appends the original's unwritten stack buffer (see the defect): only the original runs.
pub(crate) unsafe extern "thiscall" fn compare_write_call_up_news_text(this: usize, news: usize, body: u32, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_WRITE_CALL_UP_NEWS_TEXT);
    let slot = |k: u32| exe::newsitem_get_slot(news, k);
    if body != 0 && slot(2) as u8 == 0 && slot(6) as u8 as i8 <= 0 {
        covered!("sx15_4 unwritten opponents");
        return o(this, news, body, out);
    }
    compare_text_writer(out, || o(this, news, body, out), |t| write_call_up_news_text(this, news, body, t),
        || format!("write_call_up_news_text(team {}, club {}, players {}, opponents {}, body {})", slot(0) as i32, slot(1) as i32, slot(4) as u8 as i8, slot(6) as u8 as i8, body));
}

/// Posts one news item (type 0x2c) per finals with the nations that qualified for it and empties the list.
///
/// With new qualifiers (`national_teams_fields::NEW_QUALIFIERS`, an LLIST of national team and finals), one local news
/// item is built (`exe::new_newsitem`, 0x2c) and, while the list has a finals not yet taken
/// (`take_qualifiers_of_one_finals`): slot 0 the finals' id, 1 the count, 2 `utils_random(4)` (the headline wording),
/// 3 `utils_random(2)` (the body wording), 4 and 5 the next hosts of that finals (`exe::hostcountry_find_next_hosts`,
/// 0 and −1 when none), 6 the competition object's year (`cup::YEAR` in `G_COMP_OBJECT_TABLE`) and from 7 the
/// national teams (club ids), ordered by reputation (`sort_qualifiers_by_reputation`). The European Championship
/// (`KEY_CLUB_COMP_EUROPEAN_FOOTBALL_CHAMPIONSHIP`) goes to the managers of Europe (`exe::news_send_to_continent_managers`,
/// the `KEY_CONTINENT_EUROPE` record), any other finals to every manager (`exe::news_send_to_all_managers`). The same
/// news item carries over between finals (slots past the count keep the earlier ones). Finally the list is cleared.
/// Original: `NationalTeams::post_qualified_nations_news` (0x7779e0, national_teams.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn post_qualified_nations_news(this: usize) {
    let list = Llist(this + national_teams_fields::NEW_QUALIFIERS);
    if read_i16(list.addr()) == 0 {
        return;
    }
    let mut news = [0u32; 0x38];
    let nt = news.as_mut_ptr() as usize;
    exe::new_newsitem(nt, 0x2c, 0);
    let mut teams = [0u32; 256];
    loop {
        let (finals, count) = take_qualifiers_of_one_finals(list, nt, &mut teams);
        if finals == 0 {
            break;
        }
        covered!("sx15_5 qualified nations news");
        exe::newsitem_set_slot(nt, 1, count as i32 as u32);
        exe::newsitem_set_slot(nt, 2, exe::utils_random(4) as u32);
        exe::newsitem_set_slot(nt, 3, exe::utils_random(2) as u32); // sx15_5: the body wording
        let (mut host, mut co_host) = (0u32, u32::MAX);
        exe::hostcountry_find_next_hosts(read_usize(G_HOST_COUNTRY), read_u32(finals), &mut host, &mut co_host);
        exe::newsitem_set_slot(nt, 4, host);
        exe::newsitem_set_slot(nt, 5, co_host);
        let comp = read_usize(read_usize(G_COMP_OBJECT_TABLE).wrapping_add(read_usize(finals).wrapping_mul(4)));
        exe::newsitem_set_slot(nt, 6, read_i16(comp + cup::YEAR) as i32 as u32);
        sort_qualifiers_by_reputation(&mut teams, count);
        let mut k: i8 = 0;
        while k < count {
            exe::newsitem_set_slot(nt, k.wrapping_add(7), teams[k as u8 as usize]);
            k += 1;
        }
        if read_u32(finals) == read_u32(KEY_CLUB_COMP_EUROPEAN_FOOTBALL_CHAMPIONSHIP) {
            let europe = read_usize(G_CONTINENT_TABLE).wrapping_add(read_usize(KEY_CONTINENT_EUROPE).wrapping_mul(0xc6));
            exe::news_send_to_continent_managers(read_usize(G_NEWS), nt, europe);
        } else {
            exe::news_send_to_all_managers(read_usize(G_NEWS), nt);
        }
    }
    exe::llist_clear(list);
}

/// Comparer for `post_qualified_nations_news`: it draws, sends news and empties the list (it cannot run twice), so only
/// the original runs; the plan checked afterwards is the empty list.
pub(crate) unsafe extern "thiscall" fn compare_post_qualified_nations_news(this: usize) {
    original_fn::<unsafe extern "thiscall" fn(usize)>(IDX_POST_QUALIFIED_NATIONS_NEWS)(this);
    let left = read_i16(this + national_teams_fields::NEW_QUALIFIERS);
    SCOREBOARD.record(left == 0, || format!("post_qualified_nations_news: {} qualifiers left in the list", left));
}

/// Writes the headline or the body of the news (type 0x2c) listing the nations that qualified for a finals.
///
/// Reads the slots (`post_qualified_nations_news`): 0 the finals (club competition id), 1 the count, 2 and 3 the drawn
/// wordings, 4 and 5 the hosts (nation ids, −1 none), 6 the year and 7.. the national teams (club ids, by reputation),
/// and the count in words (`exe::utils_number_to_words`, 0x78 bytes). The headline: `write_qualified_nations_headline`;
/// the body: the others' phrase (`qualified_teams_phrase`) and `write_qualified_nations_body`. Then the text and the
/// links: each team's long and short name (0x7d5), each host's short name to its national team (0x7d5,
/// `exe::database_get_national_team`) and the competition's long and short name (2000).
/// Original: `NationalTeams::write_qualified_nations_text` (0x777ca0, national_teams.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn write_qualified_nations_text(_this: usize, news: usize, body: u32, out: usize) {
    let slot = |k: u32| exe::newsitem_get_slot(news, k);
    let count = slot(1) as i32;
    let mut q = QualifiedNations {
        comp: Competition(club_comp_record(slot(0) as usize)),
        count,
        headline_kind: slot(2) as i32,
        body_kind: slot(3) as i32,
        host: slot(4) as i32,
        co_host: slot(5) as i32,
        year: slot(6) as i32,
        teams: Vec::new(),
    };
    let mut k: i8 = 7;
    while (k as i32) < count + 7 {
        q.teams.push(club_at(slot(k as u8 as u32) as i32 as isize));
        k = k.wrapping_add(1);
    }
    // ponytail: the poster always sends at least one team; with none the original would read stale stack, the copy club 0
    q.teams.resize(q.teams.len().max(1), club_at(0));
    let mut words = [0u8; 0x78];
    exe::utils_number_to_words(count, words.as_mut_ptr(), 0x78, 0);
    if body == 0 {
        covered!("sx15_5 qualified nations headline");
        write_qualified_nations_headline(&q, &words);
    } else {
        covered!("sx15_5 qualified nations body");
        let mut others = [0u8; 1000];
        qualified_teams_phrase(&q, &mut others);
        write_qualified_nations_body(&q, &words, &others);
    }
    exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
    let mut k: i8 = 0;
    while (k as i32) < count {
        let t = q.teams[k as u8 as usize];
        exe::text_add_link(out, t.name_addr() as *const u8, 0x7d5, t);
        exe::text_add_link(out, (t.addr() + club::SHORT_NAME) as *const u8, 0x7d5, t);
        k = k.wrapping_add(1);
    }
    for id in [q.host, q.co_host] {
        if id > -1 {
            let nation = Nation(nation_by_id(id as usize));
            exe::text_add_link(out, (nation.addr() + nation::SHORT_NAME) as *const u8, 0x7d5, exe::database_get_national_team(nation));
        }
    }
    exe::text_add_link(out, q.comp.name_addr() as *const u8, 2000, q.comp); // sx15_5: the competition links
    exe::text_add_link(out, q.comp.short_name_addr() as *const u8, 2000, q.comp);
}

/// Comparer for `write_qualified_nations_text`: side by side into two Texts (`compare_text_writer`).
pub(crate) unsafe extern "thiscall" fn compare_write_qualified_nations_text(this: usize, news: usize, body: u32, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_WRITE_QUALIFIED_NATIONS_TEXT);
    let slot = |k: u32| exe::newsitem_get_slot(news, k);
    compare_text_writer(out, || o(this, news, body, out), |t| write_qualified_nations_text(this, news, body, t),
        || format!("write_qualified_nations_text(finals {}, count {}, kinds {} {}, hosts {} {}, body {})", slot(0) as i32, slot(1) as i32, slot(2) as i32, slot(3) as i32, slot(4) as i32, slot(5) as i32, body));
}

/// Every national team of a competition leaves it: for each club of the competition's list (`for_each_comp_club`,
/// stage 0) that is a national team (`exe::database_is_national_team`), its nation's current competition
/// (`national_squad_record::CURRENT_COMPETITION`) becomes −1 and, with a manager manager (`G_MANAGER_MANAGER`), the FA
/// reviews its manager's performance in the competition (`review_national_team_performance`).
/// Original: `NationalTeams::clear_competition_for_comp_clubs` (0x775420, national_teams.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn clear_competition_for_comp_clubs(this: usize, comp: usize) {
    let object = read_usize(read_usize(G_COMP_OBJECT_TABLE).wrapping_add(read_usize(comp).wrapping_mul(4)));
    for_each_comp_club(object, 0, |team| {
        let nation = Club(team).nation();
        if exe::database_is_national_team(team) == 0 {
            return;
        }
        covered!("sx15_6 national team leaves the competition");
        write_i32(nation_record_by_id(this, nation.addr()) + national_squad_record::CURRENT_COMPETITION, -1); // sx15_6: no current competition
        let manager_manager = read_usize(G_MANAGER_MANAGER);
        if manager_manager != 0 {
            let review: unsafe extern "thiscall" fn(usize, usize, usize) = core::mem::transmute(FN_MANAGER_MANAGER_REVIEW_NATIONAL_TEAM_PERFORMANCE);
            review(manager_manager, comp, team);
        }
    });
}

/// Comparer for `clear_competition_for_comp_clubs`: the FA review draws and may sack managers (it cannot run twice),
/// so only the original runs; the plan checked afterwards: no national team of the competition has a current
/// competition.
pub(crate) unsafe extern "thiscall" fn compare_clear_competition_for_comp_clubs(this: usize, comp: usize) {
    original_fn::<unsafe extern "thiscall" fn(usize, usize)>(IDX_CLEAR_COMPETITION_FOR_COMP_CLUBS)(this, comp);
    let object = read_usize(read_usize(G_COMP_OBJECT_TABLE).wrapping_add(read_usize(comp).wrapping_mul(4)));
    let mut left = Vec::new();
    crate::rng::pause_trace(|| for_each_comp_club(object, 0, |team| {
        let nation = Club(team).nation();
        if exe::database_is_national_team(team) != 0 && read_i32(nation_record_by_id(this, nation.addr()) + national_squad_record::CURRENT_COMPETITION) != -1 {
            left.push(read_u32(team));
        }
    }));
    SCOREBOARD.record(left.is_empty(), || format!("clear_competition_for_comp_clubs({}): national teams still in a competition {:?}", read_i32(comp), left));
}

/// Moves the fixtures of the clubs that would play near `date` with more than two players away on international duty.
///
/// The window is the day before and the day after (`exe::date_sub_days`, `exe::date_add_days`). Without the club marks
/// (`national_teams_fields::CLUB_MARKS`) they are built for the date, the day before and the day after
/// (`exe::nationalteams_mark_clubs_with_fixtures`). Then each club of `clubs_with_clashing_call_ups` has its fixture
/// near the date rescheduled by the fixture manager (`FIXTURE_MANAGER::reschedule_club_fixtures_near_date` on
/// `G_FIXTURE_MANAGER`, with the club record and the date).
/// Original: `NationalTeams::reschedule_clashing_club_fixtures` (0x7777e0, national_teams.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn reschedule_clashing_club_fixtures(this: usize, date: usize) {
    let (mut before, mut after) = ([0u8; 8], [0u8; 8]);
    exe::date_sub_days(date, before.as_mut_ptr() as usize, 1);
    exe::date_add_days(date, after.as_mut_ptr() as usize, 1);
    if read_usize(this + national_teams_fields::CLUB_MARKS) == 0 {
        covered!("sx15_6 marks the clubs of three days");
        exe::nationalteams_mark_clubs_with_fixtures(this, date);
        let (mut day, mut next, mut copy) = ([0u8; 8], [0u8; 8], [0u8; 8]);
        exe::date_sub_days(date, day.as_mut_ptr() as usize, 1);
        exe::nationalteams_mark_clubs_with_fixtures(this, day.as_mut_ptr() as usize);
        let r = exe::date_add_days(day.as_mut_ptr() as usize, next.as_mut_ptr() as usize, 2);
        exe::date_operator_3d(day.as_mut_ptr() as usize, copy.as_mut_ptr() as usize, r);
        exe::nationalteams_mark_clubs_with_fixtures(this, day.as_mut_ptr() as usize);
    }
    let reschedule: unsafe extern "thiscall" fn(usize, usize, usize) = core::mem::transmute(FN_FIXTURE_MANAGER_RESCHEDULE_CLUB_FIXTURES_NEAR_DATE);
    for i in clubs_with_clashing_call_ups(this, &before, &after) {
        covered!("sx15_6 club fixture moved");
        reschedule(read_usize(G_FIXTURE_MANAGER), club_at(i as isize).addr(), date);
    }
}

/// Comparer for `reschedule_clashing_club_fixtures`: it builds the club marks and moves fixtures (it cannot run twice),
/// so only the original runs; the plan checked afterwards: the club marks exist (the routine builds them when missing).
pub(crate) unsafe extern "thiscall" fn compare_reschedule_clashing_club_fixtures(this: usize, date: usize) {
    original_fn::<unsafe extern "thiscall" fn(usize, usize)>(IDX_RESCHEDULE_CLASHING_CLUB_FIXTURES)(this, date);
    let marks = read_usize(this + national_teams_fields::CLUB_MARKS);
    SCOREBOARD.record(marks != 0, || format!("reschedule_clashing_club_fixtures(day {}): no club marks", read_i16(date)));
}

/// The headline: one player ("X selected for England match", the highlighted player's or the lone player's name, mode
/// 5, with his link when the names still match) or the club ("Leeds players selected in England match", with the
/// club's link); then the national side's link (0x7d6 in the B internationals, else 0x7d5).
pub(crate) unsafe fn intl_headline(news: usize, out: usize) {
    let mut record = [0u8; 0x20];
    exe::date_date_54a110(record.as_mut_ptr() as usize);
    let mut k: u8 = 0;
    exe::read_match_record_from_news(news, &mut k, record.as_mut_ptr());
    let mut next = || {
        let v = exe::newsitem_get_slot(news, k as u32);
        k = k.wrapping_add(1);
        v
    };
    let mut player: [u32; 4] = [next(), next(), next(), next()];
    let mut count = next() as i8;
    let club = club_at(next() as i32 as isize);
    if player[0] as i32 != -1 {
        count = count.wrapping_add(1); // the highlighted player counts again
    }
    let b_side = intl_b_international(RecordMatch(record.as_ptr() as usize));
    let nation = intl_sides(RecordMatch(record.as_ptr() as usize)).0;
    let link = if b_side { 0x7d6 } else { 0x7d5 };
    let mut nation_name = [0u8; 0x12c];
    if count == 1 || (player[0] as i32 > -1 && count == 2) {
        covered!("sx15_3 headline player");
        if player[0] as i32 == -1 {
            player = [next(), next(), next(), next()];
        }
        let mut name = [0u8; 0x12c];
        exe::database_format_name_from_ids(player[1], player[2], player[3], name.as_mut_ptr(), 0x12c, 5, player[0]);
        exe::club_get_national_team_name(nation, b_side as usize, nation_name.as_mut_ptr() as usize, 0x12c, 1, 1);
        let g = nation.short_gender_name() as i8 as i32;
        news_text_format()(NEWS_TEXT_BUFFER, INTL_HEADLINE_PLAYER, g, g, name.as_ptr() as usize, nation_name.as_ptr() as usize);
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
        let p = staff_at(player[0] as i32 as isize);
        if exe::database_staff_matches_names(p, player[1], player[2], player[3], 0usize) != 0 {
            exe::text_add_link(out, name.as_ptr(), 0x7d7, p);
        }
    } else {
        covered!("sx15_3 headline club");
        exe::club_get_national_team_name(nation, b_side as usize, nation_name.as_mut_ptr() as usize, 0x12c, 1, 1);
        let (gc, gn) = (club.short_gender_name() as i8 as i32, nation.short_gender_name() as i8 as i32);
        news_text_format()(NEWS_TEXT_BUFFER, INTL_HEADLINE_CLUB, gc, gc, gn, gn, club.addr() + club::SHORT_NAME, nation_name.as_ptr() as usize);
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
        exe::text_add_link(out, (club.addr() + club::SHORT_NAME) as *const u8, 0x7d5, club);
    }
    exe::text_add_link(out, nation_name.as_ptr(), link, nation);
}

/// The body's shared parts: the players' names (modes 1 and 5), both sides' names, the fixture label and its gender
/// ("Friendly" lowercased) and the score line, highest first.
pub(crate) unsafe fn intl_body_texts(r: &IntlReport) -> IntlTexts {
    let mut t = IntlTexts {
        player: [[0; 0x78]; 4],
        player_short: [[0; 0x78]; 4],
        highlight: [0; 0x12c],
        highlight_short: [0; 0x12c],
        nation: [0; 0x12c],
        opponent: [0; 0x12c],
        score: [0; 0xc],
        fixture: [0; 0xc8],
        fixture_gender: 0,
        list: [0; 0x3e8],
    };
    for i in 0..r.players_read() {
        let [id, first, second, common] = r.players[i];
        exe::database_format_name_from_ids(first, second, common, t.player[i].as_mut_ptr(), 0x78, 1, id);
        exe::database_format_name_from_ids(first, second, common, t.player_short[i].as_mut_ptr(), 0x78, 5, id);
    }
    let (nation, opponent) = r.sides();
    intl_side_name(nation, &mut t.nation);
    intl_side_name(opponent, &mut t.opponent);
    // the round and stage words go as the dwords at +0xc and +0xe, as the original pushes them
    let (comp, round, stage) = (r.record().comp(), read_u32(r.record().0 + club_match_record::ROUND_PREFIX), read_u32(r.record().0 + club_match_record::ROUND_NAME));
    exe::comp_util_format_comp_stage_round_label(comp, round, stage, 1, t.fixture.as_mut_ptr(), 0xc8);
    t.fixture_gender = exe::comp_util_get_label_gender(comp as u32, round, stage, 1) as i8;
    if news_streq(t.fixture.as_ptr() as usize, INTL_FRIENDLY) {
        t.fixture[0] = b'f';
    }
    let (ours, theirs) = r.record().goals();
    let (high, low) = if ours < theirs { (theirs, ours) } else { (ours, theirs) };
    news_text_format()(t.score.as_mut_ptr() as usize, INTL_SCORE_LINE, high as i32, low as i32);
    t
}

/// The body without a highlighted player: two to four players make a list first; one player (or two when the first
/// has a code) gets the lone-player tree; three or four (or two without a code) the list sentence by the result; more
/// than four the count sentence by the result. Two players then add "and X" (the win form when the second player's
/// code holds 0x7a and the side won).
pub(crate) unsafe fn intl_body_players(r: &IntlReport, t: &mut IntlTexts, out: usize) {
    let player: [usize; 4] = core::array::from_fn(|i| t.player[i].as_ptr() as usize);
    let p = |i: usize| player[i];
    let list = t.list.as_mut_ptr() as usize;
    match r.count {
        2 => { news_text_format()(list, INTL_LIST_TWO, p(0), p(1)); }
        3 => { news_text_format()(list, INTL_LIST_THREE, p(0), p(1), p(2)); }
        4 => { news_text_format()(list, INTL_LIST_FOUR, p(0), p(1), p(2), p(3)); }
        _ => {}
    }
    let result = r.result();
    let single = r.count == 1 || (r.count == 2 && r.codes[0] != 0);
    if single {
        covered!("sx15_3 lone player");
        let (template, form) = intl_pick(&INTL_PLAYER_TREES[result], r.codes[0] as u8, r.no_codes, r.draw);
        intl_format(NEWS_TEXT_BUFFER, template, form, p(0), r, t);
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
        if r.count == 2 {
            let (ours, theirs) = r.record().goals();
            let template = if r.codes[1] as u8 & 0x7a == 0 || ours <= theirs { INTL_AND_PLAYER } else { INTL_AND_PLAYER_WIN };
            news_text_format()(NEWS_TEXT_BUFFER, template, p(1));
            exe::text_append_string(out, NEWS_TEXT_BUFFER);
        }
    } else if r.count == 2 || r.count == 3 || r.count == 4 {
        covered!("sx15_3 player list");
        let template = [0xa5f968, 0xa5f878, 0xa5f788][result]; // sx15_3: the list sentence by the result
        intl_format(NEWS_TEXT_BUFFER, template, INTL_FORM_LIST, 0, r, t);
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
    } else {
        covered!("sx15_3 player count");
        intl_format(NEWS_TEXT_BUFFER, [0xa5fc08, 0xa5fb30, 0xa5fa58][result], INTL_FORM_COUNT, 0, r, t);
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
    }
}

/// The body with a highlighted player: three or four players make a list of the others first; the highlighted tree by
/// the result, the highlighted player's code and the draw; then two players add "and X", three or four "and the
/// list", more than four "and N other players from the club"; then the highlighted player's links (modes 1 and 5)
/// when his names still match.
pub(crate) unsafe fn intl_body_highlight(r: &IntlReport, t: &mut IntlTexts, out: usize) {
    let player: [usize; 4] = core::array::from_fn(|i| t.player[i].as_ptr() as usize);
    let p = |i: usize| player[i];
    let list = t.list.as_mut_ptr() as usize;
    match r.count {
        3 => { news_text_format()(list, INTL_LIST_TWO, p(1), p(2)); }
        4 => { news_text_format()(list, INTL_LIST_THREE, p(1), p(2), p(3)); }
        _ => {}
    }
    let [id, first, second, common] = r.highlight;
    exe::database_format_name_from_ids(first, second, common, t.highlight.as_mut_ptr(), 0x12c, 1, id);
    exe::database_format_name_from_ids(first, second, common, t.highlight_short.as_mut_ptr(), 0x12c, 5, id);
    covered!("sx15_3 highlighted player");
    let (template, form) = intl_pick(&INTL_HIGHLIGHT_TREES[r.result()], r.codes[0] as u8, r.no_codes, r.draw);
    intl_format(NEWS_TEXT_BUFFER, template, form, t.highlight.as_ptr() as usize, r, t);
    exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
    let (ours, theirs) = r.record().goals();
    match r.count {
        2 => {
            let template = if r.codes[1] as u8 & 0x7a == 0 || ours <= theirs { INTL_AND_PLAYER } else { INTL_AND_PLAYER_WIN };
            news_text_format()(NEWS_TEXT_BUFFER, template, p(1));
            exe::text_append_string(out, NEWS_TEXT_BUFFER);
        }
        3 | 4 => {
            news_text_format()(NEWS_TEXT_BUFFER, INTL_AND_LIST, t.list.as_ptr() as usize);
            exe::text_append_string(out, NEWS_TEXT_BUFFER);
        }
        n if n > 4 => {
            covered!("sx15_3 other players");
            let club = club_at(r.club as i32 as isize);
            let g = club.short_gender_name() as i8 as i32;
            news_text_format()(NEWS_TEXT_BUFFER, INTL_OTHERS, g, g, n as i32 - 1, club.addr() + club::SHORT_NAME);
            exe::text_append_string(out, NEWS_TEXT_BUFFER);
        }
        _ => {}
    }
    let staff = staff_at(id as i32 as isize);
    if exe::database_staff_matches_names(staff, first, second, common, 0usize) != 0 {
        exe::text_add_link(out, t.highlight.as_ptr(), 0x7d7, staff);
        exe::text_add_link(out, t.highlight_short.as_ptr(), 0x7d7, staff);
    }
}

/// The body's links: each player read whose names still match (modes 1 and 5), the score (when the fixture is still in
/// the match stats), the club, and both sides (0x7d6 in the B internationals, else 0x7d5).
pub(crate) unsafe fn intl_body_links(r: &IntlReport, t: &IntlTexts, out: usize) {
    for i in 0..r.players_read() {
        let [id, first, second, common] = r.players[i];
        let staff = staff_at(id as i32 as isize);
        if exe::database_staff_matches_names(staff, first, second, common, 0usize) != 0 {
            exe::text_add_link(out, t.player[i].as_ptr(), 0x7d7, staff);
            exe::text_add_link(out, t.player_short[i].as_ptr(), 0x7d7, staff);
        }
    }
    r.record().link_score(out, &t.score);
    let club = club_at(r.club as i32 as isize);
    exe::text_add_link(out, club.name_addr() as *const u8, 0x7d5, club);
    let (nation, opponent) = r.sides();
    let link = if r.b_international() { 0x7d6 } else { 0x7d5 };
    exe::text_add_link(out, t.nation.as_ptr(), link, nation);
    exe::text_add_link(out, t.opponent.as_ptr(), link, opponent);
}

/// Reads the `count` (< 4) players of the call-up news: player k from slot 10 + 4k (id, first, second, common name
/// ids), his name formatted into `names[i]` (`exe::database_format_name_from_ids`, mode 1 in the body, 5 in the
/// headline). A player whose id repeats an earlier one is read but then overwritten by the next one, and still counts
/// as a read: the loop runs until `count` different players are kept, reading further slots. Returns the players and
/// the number of repeats.
pub(crate) unsafe fn read_call_up_players(news: usize, count: i8, body: bool) -> (CallUpPlayers, i8) {
    let mut p = CallUpPlayers { ids: [0; 3], first: [0; 3], second: [0; 3], common: [0; 3], names: [[0; 200]; 3] };
    let mut slot: u8 = 10;
    let mut repeats: i8 = 0;
    let mut i: i8 = 0;
    while i < count {
        let k = i as usize;
        p.ids[k] = exe::newsitem_get_slot(news, slot as u32);
        p.first[k] = exe::newsitem_get_slot(news, slot.wrapping_add(1) as u32);
        p.second[k] = exe::newsitem_get_slot(news, slot.wrapping_add(2) as u32);
        p.common[k] = exe::newsitem_get_slot(news, slot.wrapping_add(3) as u32);
        slot = slot.wrapping_add(4);
        let mode = if body { 1 } else { 5 };
        exe::database_format_name_from_ids(p.first[k], p.second[k], p.common[k], p.names[k].as_mut_ptr(), 200, mode, p.ids[k]);
        if (0..i).any(|j| p.ids[j as usize] == p.ids[k]) {
            covered!("sx15_4 repeated player");
            i -= 1; // the next player takes this place
            repeats += 1;
        }
        i += 1;
    }
    (p, repeats)
}

/// The opponents of the call-up as one phrase in `out`: one club, its short name; two, "A and B" (0xa5c134), or one
/// name when they are the same club; three, "A, B and C" (0xa5c0f8), with the repeats folded into the two-club phrase
/// or one name. With three where the first two are the same club, the second slot takes the third club (the links
/// read it later). Other counts leave `out` as it is.
pub(crate) unsafe fn write_call_up_opponents(clubs: &mut [Club; 3], count: i8, out: &mut [u8; 300]) {
    let fmt = news_text_format();
    let gender = |c: Club| c.short_gender_name() as i8 as i32;
    let short = |c: Club| c.addr() + club::SHORT_NAME;
    let copy = |c: Club, out: &mut [u8; 300]| {
        let name = core::slice::from_raw_parts(short(c) as *const u8, 26);
        let n = name.iter().position(|&b| b == 0).unwrap_or(25) + 1;
        out[..n].copy_from_slice(&name[..n]);
    };
    let two = |a: Club, b: Club, out: &mut [u8; 300]| {
        fmt(out.as_mut_ptr() as usize, 0xa5c134, gender(a), gender(a), gender(b), gender(b), short(a), short(b));
    };
    match count {
        1 => copy(clubs[0], out),
        2 if clubs[0] == clubs[1] => copy(clubs[0], out),
        2 => two(clubs[0], clubs[1], out),
        3 if clubs[0] == clubs[1] => {
            clubs[1] = clubs[2];
            if clubs[0] != clubs[2] {
                two(clubs[0], clubs[1], out);
            } else {
                copy(clubs[0], out);
            }
        }
        3 if clubs[0] == clubs[2] => two(clubs[0], clubs[1], out),
        3 if clubs[1] == clubs[2] => two(clubs[1], clubs[2], out),
        3 => {
            covered!("sx15_4 three opponents");
            let (a, b, c) = (clubs[0], clubs[1], clubs[2]);
            fmt(out.as_mut_ptr() as usize, 0xa5c0f8, gender(a), gender(a), gender(b), gender(b), gender(c), gender(c), short(a), short(b), short(c));
        }
        _ => {}
    }
}

/// The call-up news without opponents (slot 2 set): the headline "<national team> name squad for <competition>"
/// (0xa5c15c) with the national team (long name) and competition links, or the body by the player count: one
/// (0xa5c444), two (0xa5c378), three (0xa5c280) by name, more (0xa5c1c0) with the count in words and the club; then the
/// player links (or the club's, 0x7d5, with four or more), the national team's short name (0x7d5) and the
/// competition (2000).
pub(crate) unsafe fn write_call_up_without_opponents(out: usize, body: bool, team: Club, club_: Club, comp: Competition, p: &CallUpPlayers, count: i8) {
    let fmt = news_text_format();
    let tg = team.gender_name() as i32;
    let cg = comp.short_gender_name() as i8 as i32;
    let (tname, cname) = (team.name_addr(), comp.short_name_addr());
    if !body {
        fmt(NEWS_TEXT_BUFFER, 0xa5c15c, tg, tg, cg, cg, tname, cname);
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
        exe::text_add_link(out, tname as *const u8, 0x7d5, team);
        exe::text_add_link(out, cname as *const u8, 2000, comp);
        return;
    }
    let n = |k: usize| p.names[k].as_ptr() as usize;
    match count {
        1 => { fmt(NEWS_TEXT_BUFFER, 0xa5c444, tg, tg, cg, cg, n(0), tname, cname); }
        2 => { fmt(NEWS_TEXT_BUFFER, 0xa5c378, tg, tg, cg, cg, n(0), n(1), tname, cname); }
        3 => { fmt(NEWS_TEXT_BUFFER, 0xa5c280, tg, tg, cg, cg, n(0), n(1), n(2), tname, cname); }
        _ => {
            let words = players_in_words(count);
            let g = club_.short_gender_name() as i8 as i32;
            fmt(NEWS_TEXT_BUFFER, 0xa5c1c0, g, g, tg, tg, cg, cg, words.as_ptr() as usize, club_.addr() + club::SHORT_NAME, tname, cname);
        }
    }
    exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
    if count < 4 {
        link_call_up_players(out, p, count);
    } else {
        exe::text_add_link(out, (club_.addr() + club::SHORT_NAME) as *const u8, 0x7d5, club_);
    }
    exe::text_add_link(out, (team.addr() + club::SHORT_NAME) as *const u8, 0x7d5, team);
    exe::text_add_link(out, cname as *const u8, 2000, comp);
}

/// The headline of the call-up news with opponents: one player "<name> selected by <national team>" (0xa5b710 for the
/// first team, 0xa5b6b4 for the second, 0xa5b654 when `exe::club_is_national_team` says the national team is not a
/// first or second side [inference]), with the player's link written before the text; more players "<club> players
/// called up by <national team>" (0xa5b5f0, 0xa5b588, 0xa5b51c the same way). Then the club's link (0x7d5) and the
/// national team's (0x7d5 first team, 0x7d6 second).
pub(crate) unsafe fn write_call_up_headline(out: usize, team: Club, club_: Club, second: i32, p: &CallUpPlayers, count: i8) {
    let fmt = news_text_format();
    let tg = team.short_gender_name() as i8 as i32;
    let tshort = team.addr() + club::SHORT_NAME;
    let special = exe::club_is_national_team(team) != 0;
    if count == 1 {
        let model = if special { 0xa5b654 } else if second == 0 { 0xa5b710 } else { 0xa5b6b4 };
        fmt(NEWS_TEXT_BUFFER, model, tg, tg, p.names[0].as_ptr() as usize, tshort);
        link_call_up_players(out, p, 1); // before the text, like the original
    } else {
        let model = if special { 0xa5b51c } else if second == 0 { 0xa5b5f0 } else { 0xa5b588 }; // sx15_4: the players headline
        let g = club_.short_gender_name() as i8 as i32;
        fmt(NEWS_TEXT_BUFFER, model, g, g, tg, tg, club_.addr() + club::SHORT_NAME, tshort);
    }
    exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
    exe::text_add_link(out, (club_.addr() + club::SHORT_NAME) as *const u8, 0x7d5, club_);
    exe::text_add_link(out, tshort as *const u8, if second == 0 { 0x7d5 } else { 0x7d6 }, team);
}

/// The body of the call-up news with opponents, by the player count and the opponent count (`opponents`, slot 6):
/// - one player: one opponent 0xa5c050 (with the opponent's gender), up to three 0xa5bfa0, more 0xa5bf18 (without the
///   opponents);
/// - two: 0xa5be40, 0xa5bd60, 0xa5bca8; three: 0xa5bba4, 0xa5ba98, 0xa5b9b4, the same way;
/// - four or more (the count in words and the club): 0xa5b8e8, 0xa5b814, 0xa5b768.
/// `team_name` is the national team's name (`exe::club_get_national_team_name`), `versus` the opponents phrase.
/// Then the player links (or the club's), the national team's name (0x7d5, second team 0x7d6) and each opponent's.
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn write_call_up_body(out: usize, team: Club, club_: Club, second: i32, p: &CallUpPlayers, count: i8,
    opponents: i8, clubs: &[Club; 3], team_name: &[u8; 100], versus: &[u8; 300]) {
    let fmt = news_text_format();
    let tg = team.short_gender_name() as i8 as i32;
    // read only with one opponent: with none, or four and more, there is no first opponent to read
    let og = if opponents == 1 { clubs[0].short_gender_name() as i8 as i32 } else { 0 };
    let (tn, vs) = (team_name.as_ptr() as usize, versus.as_ptr() as usize);
    let n = |k: usize| p.names[k].as_ptr() as usize;
    match count {
        1 if opponents == 1 => { fmt(NEWS_TEXT_BUFFER, 0xa5c050, tg, tg, og, og, n(0), tn, vs); }
        1 if opponents < 4 => { fmt(NEWS_TEXT_BUFFER, 0xa5bfa0, tg, tg, n(0), tn, vs); }
        1 => { fmt(NEWS_TEXT_BUFFER, 0xa5bf18, tg, tg, n(0), tn); }
        2 if opponents == 1 => { fmt(NEWS_TEXT_BUFFER, 0xa5be40, tg, tg, og, og, n(0), n(1), tn, vs); }
        2 if opponents < 4 => { fmt(NEWS_TEXT_BUFFER, 0xa5bd60, tg, tg, 100, n(0), n(1), tn, vs); }
        2 => { fmt(NEWS_TEXT_BUFFER, 0xa5bca8, tg, tg, n(0), n(1), tn); }
        3 if opponents == 1 => { fmt(NEWS_TEXT_BUFFER, 0xa5bba4, tg, tg, og, og, n(0), n(1), n(2), tn, vs); }
        3 if opponents < 4 => { fmt(NEWS_TEXT_BUFFER, 0xa5ba98, tg, tg, 100, n(0), n(1), n(2), tn, vs); }
        3 => { fmt(NEWS_TEXT_BUFFER, 0xa5b9b4, tg, tg, n(0), n(1), n(2), tn); }
        _ => {
            let words = players_in_words(count);
            let w = words.as_ptr() as usize;
            let g = club_.short_gender_name() as i8 as i32;
            let cshort = club_.addr() + club::SHORT_NAME;
            if opponents == 1 {
                fmt(NEWS_TEXT_BUFFER, 0xa5b8e8, g, g, tg, tg, og, og, w, cshort, tn, vs);
            } else if opponents < 4 {
                fmt(NEWS_TEXT_BUFFER, 0xa5b814, g, g, tg, tg, w, cshort, tn, vs); // sx15_4: many players, the opponents
            } else {
                fmt(NEWS_TEXT_BUFFER, 0xa5b768, g, g, tg, tg, w, cshort, tn);
            }
        }
    }
    exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
    if count < 4 {
        link_call_up_players(out, p, count);
    } else {
        exe::text_add_link(out, (club_.addr() + club::SHORT_NAME) as *const u8, 0x7d5, club_);
    }
    let kind = if second == 0 { 0x7d5 } else { 0x7d6 };
    exe::text_add_link(out, team_name.as_ptr(), kind, team);
    if opponents < 4 {
        for c in clubs.iter().take(opponents.max(0) as usize) {
            exe::text_add_link(out, (c.addr() + club::SHORT_NAME) as *const u8, kind, *c);
        }
    }
}

/// Takes from the new qualifiers list (`national_teams_fields::NEW_QUALIFIERS`, 8-byte items: national team, finals)
/// the national teams of the first finals still in it, clearing their items, into `teams` (club ids); slot 0 of
/// `news` gets the finals' id. Returns the finals (0 when none is left) and the count.
pub(crate) unsafe fn take_qualifiers_of_one_finals(list: Llist, news: usize, teams: &mut [u32; 256]) -> (usize, i8) {
    let mut finals = 0usize;
    let mut count: i8 = 0;
    list.set_cursor(list.head());
    let mut item = exe::llist_get_next(list);
    while item != 0 {
        if read_usize(item) != 0 {
            if finals == 0 {
                finals = read_usize(item + 4);
                exe::newsitem_set_slot(news, 0, read_u32(finals));
                count = 0;
            }
            if read_usize(item + 4) == finals {
                teams[count as u8 as usize] = read_u32(read_usize(item));
                count = count.wrapping_add(1);
                write_usize(item, 0); // taken
            }
        }
        item = exe::llist_get_next(list);
    }
    (finals, count)
}

/// Orders the qualifiers by reputation (`.reputation()` as a signed word), highest first, by swapping pairs (i, j)
/// with i < j < count − 1: the last one never moves (defect of the original: with two qualifiers nothing is sorted).
pub(crate) unsafe fn sort_qualifiers_by_reputation(teams: &mut [u32; 256], count: i8) {
    let n = count as i32;
    let mut i: i8 = 0;
    while (i as i32) < n - 2 {
        let mut j = i + 1;
        while (j as i32) < n - 1 {
            let (a, b) = (teams[i as u8 as usize], teams[j as u8 as usize]);
            if club_at(a as i32 as isize).reputation() < club_at(b as i32 as isize).reputation() {
                teams[i as u8 as usize] = b;
                teams[j as u8 as usize] = a;
            }
            j += 1;
        }
        i += 1;
    }
}

/// The national teams after the first one as one phrase in `out`: one 0xa641a8, two 0xa64164, three 0xa64100 by
/// name; with four the last three (0xa64100), five the last four (0xa6407c), more the 2nd to 6th (0xa63fdc) (the first
/// one is named on its own in those bodies). Nothing for a count below 1.
pub(crate) unsafe fn qualified_teams_phrase(q: &QualifiedNations, out: &mut [u8; 1000]) {
    let fmt = news_text_format();
    let o = out.as_mut_ptr() as usize;
    let g = |k: usize| q.teams[k].short_gender_name() as i8 as i32;
    let n = |k: usize| q.teams[k].addr() + club::SHORT_NAME;
    match q.count {
        1 => { fmt(o, 0xa641a8, g(0), g(0), n(0)); }
        2 => { fmt(o, 0xa64164, g(0), g(0), g(1), g(1), n(0), n(1)); }
        3 => { fmt(o, 0xa64100, g(0), g(0), g(1), g(1), g(2), g(2), n(0), n(1), n(2)); }
        4 => { fmt(o, 0xa64100, g(1), g(1), g(2), g(2), g(3), g(3), n(1), n(2), n(3)); }
        5 => { fmt(o, 0xa6407c, g(1), g(1), g(2), g(2), g(3), g(3), g(4), g(4), n(1), n(2), n(3), n(4)); }
        c if c > 5 => { fmt(o, 0xa63fdc, g(1), g(1), g(2), g(2), g(3), g(3), g(4), g(4), g(5), g(5), n(1), n(2), n(3), n(4), n(5)); }
        _ => {}
    }
}

/// The headline by the drawn wording (slot 2): 0 by the count (one 0xa6425c, two 0xa64208, more 0xa641c8 with the
/// count in words), 1 the competition (0xa642a0), 2 with a single host its name (0xa642e8), else 0xa64348, 3 0xa64384.
pub(crate) unsafe fn write_qualified_nations_headline(q: &QualifiedNations, words: &[u8; 0x78]) {
    let fmt = news_text_format();
    let g = |k: usize| q.teams[k].short_gender_name() as i8 as i32;
    let n = |k: usize| q.teams[k].addr() + club::SHORT_NAME;
    let host = Nation(nation_by_id(q.host as usize));
    match q.headline_kind {
        0 if q.count == 1 => { fmt(NEWS_TEXT_BUFFER, 0xa6425c, g(0), g(0), n(0), q.year); }
        0 if q.count == 2 => { fmt(NEWS_TEXT_BUFFER, 0xa64208, g(0), g(0), g(1), g(1), n(0), n(1)); }
        0 => { fmt(NEWS_TEXT_BUFFER, 0xa641c8, words.as_ptr() as usize, q.year); }
        1 => {
            let cg = q.comp.short_gender_name() as i8 as i32;
            fmt(NEWS_TEXT_BUFFER, 0xa642a0, cg, cg, q.comp.short_name_addr(), q.year);
        }
        2 if q.co_host < 0 => {
            let hg = host.short_gender_name() as i8 as i32;
            fmt(NEWS_TEXT_BUFFER, 0xa642e8, g(0), g(0), hg, hg, n(0), host.addr() + nation::SHORT_NAME, q.year);
        }
        2 => { fmt(NEWS_TEXT_BUFFER, 0xa64348, g(0), g(0), n(0), q.year); }
        _ => { fmt(NEWS_TEXT_BUFFER, 0xa64384, g(0), g(0), n(0), q.year); }
    }
}

/// The body by the drawn wording (slot 3, 0 or else) and the count (more than six, four to six, one, two or three),
/// each with one host or two (slot 5 ≥ 0): the first team by name, the competition (long name, gender +0x37), the
/// hosts, the year and the phrase of the others (`qualified_teams_phrase`); wording 0 with many teams also the count in
/// words. Models (one host / two): wording 0: 0xa6357c/0xa63694, 0xa6332c/0xa63440, 0xa631cc/0xa63268,
/// 0xa63034/0xa630ec; wording 1: 0xa63d88/0xa63e9c, 0xa63b40/0xa63c50, 0xa639a8/0xa63a60, 0xa637d4/0xa638a8.
pub(crate) unsafe fn write_qualified_nations_body(q: &QualifiedNations, words: &[u8; 0x78], others: &[u8; 1000]) {
    let fmt = news_text_format();
    let (t0g, t0n) = (q.teams[0].short_gender_name() as i8 as i32, q.teams[0].addr() + club::SHORT_NAME);
    let cg = q.comp.gender_name() as i8 as i32;
    let cn = q.comp.name_addr();
    let host = Nation(nation_by_id(q.host as usize));
    let co_host = Nation(nation_by_id(q.co_host as usize));
    let (hg, hn) = (host.short_gender_name() as i8 as i32, host.addr() + nation::SHORT_NAME);
    let (h2g, h2n) = (co_host.short_gender_name() as i8 as i32, co_host.addr() + nation::SHORT_NAME);
    let (w, l, y) = (words.as_ptr() as usize, others.as_ptr() as usize, q.year);
    let two_hosts = q.co_host >= 0;
    let many = |one: usize, two: usize| {
        if q.body_kind == 0 {
            if two_hosts {
                fmt(NEWS_TEXT_BUFFER, two, 100, t0g, t0g, cg, cg, hg, hg, h2g, h2g, 100, w, t0n, y, cn, hn, h2n, l);
            } else {
                fmt(NEWS_TEXT_BUFFER, one, 100, t0g, t0g, cg, cg, hg, hg, 100, w, t0n, y, cn, hn, l);
            }
        } else if two_hosts {
            fmt(NEWS_TEXT_BUFFER, two, t0g, t0g, cg, cg, hg, hg, h2g, h2g, 100, t0n, y, cn, hn, h2n, l);
        } else {
            fmt(NEWS_TEXT_BUFFER, one, t0g, t0g, cg, cg, hg, hg, 100, t0n, y, cn, hn, l);
        }
    };
    let (zero, one) = (q.body_kind == 0, q.body_kind != 0);
    match q.count {
        c if c > 6 && zero => many(0xa6357c, 0xa63694),
        c if c > 6 => many(0xa63d88, 0xa63e9c),
        c if c > 3 && zero => many(0xa6332c, 0xa63440),
        c if c > 3 => many(0xa63b40, 0xa63c50),
        1 => {
            let (m1, m2) = if one { (0xa639a8, 0xa63a60) } else { (0xa631cc, 0xa63268) };
            if two_hosts {
                fmt(NEWS_TEXT_BUFFER, m2, t0g, t0g, cg, cg, hg, hg, h2g, h2g, t0n, y, cn, hn, h2n);
            } else {
                fmt(NEWS_TEXT_BUFFER, m1, t0g, t0g, cg, cg, hg, hg, t0n, y, cn, hn);
            }
        }
        _ => {
            let (m1, m2) = if one { (0xa637d4, 0xa638a8) } else { (0xa63034, 0xa630ec) }; // sx15_5: two or three teams
            if two_hosts {
                fmt(NEWS_TEXT_BUFFER, m2, 100, cg, cg, hg, hg, h2g, h2g, l, y, cn, hn, h2n);
            } else {
                fmt(NEWS_TEXT_BUFFER, m1, 100, cg, cg, hg, hg, l, y, cn, hn);
            }
        }
    }
}

/// The clubs whose fixture near `date` should move: those marked with a fixture around the date
/// (`national_teams_fields::CLUB_MARKS`, 1 or 2) that have more than two players away on duty dated from the day before
/// to the day after (the call-up entries of `national_teams_fields::CLUB_CALL_UP_RECORDS`, sorted by date: the counts
/// of the entries from `before` on are added until one after `after`). Club ids below the non-national club count.
pub(crate) unsafe fn clubs_with_clashing_call_ups(this: usize, before: &[u8; 8], after: &[u8; 8]) -> Vec<usize> {
    let n = (read_usize(G_CLUB_COUNT) as i32).wrapping_sub((read_usize(G_NATION_COUNT) as i32).wrapping_mul(2));
    let date = |d: &[u8; 8]| (u16::from_le_bytes([d[2], d[3]]), u16::from_le_bytes([d[0], d[1]]) as i16);
    let ((by, bd), (ay, ad)) = (date(before), date(after));
    let mut clubs = Vec::new();
    for i in 0..n.max(0) as usize {
        let mark = read_u8(read_usize(this + national_teams_fields::CLUB_MARKS) + i);
        if mark != 1 && mark != 2 {
            continue;
        }
        let rec = read_usize(this + national_teams_fields::CLUB_CALL_UP_RECORDS) + 6 * i;
        let entries = read_i8(rec + 5);
        let mut away: u8 = 0;
        let mut k: i8 = 0;
        while k < entries {
            let e = read_usize(rec).wrapping_add(9 * k as i32 as usize);
            let (ey, ed) = (read_u16(e + 2), read_i16(e));
            k += 1;
            if by > ey || (by == ey && bd > ed) {
                continue; // before the window
            }
            if ay < ey || (ay == ey && ad < ed) {
                break; // past the window: the rest is later
            }
            away = away.wrapping_add(read_u8(e + 8));
        }
        if away as i8 > 2 { // sx15_6: more than two players away
            clubs.push(i);
        }
    }
    clubs
}

/// The national side (+0x11 of the record) and its opponent.
pub(crate) unsafe fn intl_sides(record: RecordMatch) -> (Club, Club) {
    (club_at(read_i32(record.0 + club_match_record::CLUB_ID) as isize), record.opponent())
}

/// Whether the match was in the B internationals (the sides' links are 0x7d6 instead of 0x7d5, and the headline names
/// the B side).
pub(crate) unsafe fn intl_b_international(record: RecordMatch) -> bool {
    record.comp_index() as u32 == read_u32(KEY_CLUB_COMP_B_INTERNATIONAL)
}

/// The national side's name for the text: the nation's main side (`exe::database_get_national_team`), short form.
pub(crate) unsafe fn intl_side_name(side: Club, buf: &mut [u8; 0x12c]) {
    let team = exe::database_get_national_team(side.nation());
    exe::club_get_national_team_name(team, 0usize, buf.as_mut_ptr() as usize, 0x12c, 1, 0);
}

/// Writes one template into `NEWS_TEXT_BUFFER` (or `out` for the list) with its arguments.
pub(crate) unsafe fn intl_format(out: usize, template: usize, form: &[IntlArg], subject: usize, r: &IntlReport, t: &IntlTexts) {
    let club = club_at(r.club as i32 as isize);
    let (nation, opponent) = r.sides();
    let mut v = [0usize; 16];
    let mut n = 0;
    let mut push = |x: usize| {
        v[n] = x;
        n += 1;
    };
    for a in form {
        match a {
            IntlArg::ClubGender => {
                push(club.gender_name() as i32 as usize);
                push(club.gender_name() as i32 as usize);
            }
            IntlArg::NationGender => {
                push(nation.short_gender_name() as i8 as i32 as usize);
                push(nation.short_gender_name() as i8 as i32 as usize);
            }
            IntlArg::OpponentGender => {
                push(opponent.short_gender_name() as i8 as i32 as usize);
                push(opponent.short_gender_name() as i8 as i32 as usize);
            }
            IntlArg::FixtureGender => {
                push(t.fixture_gender as i32 as usize);
                push(t.fixture_gender as i32 as usize);
            }
            IntlArg::Others => push((r.count as i32 - 1) as usize),
            IntlArg::ClubName => push(club.name_addr()),
            IntlArg::Subject => push(subject),
            IntlArg::PlayerShort => push(t.player_short[0].as_ptr() as usize),
            IntlArg::HighlightShort => push(t.highlight_short.as_ptr() as usize),
            IntlArg::PlayerList => push(t.list.as_ptr() as usize),
            IntlArg::Nation => push(t.nation.as_ptr() as usize),
            IntlArg::Opponent => push(t.opponent.as_ptr() as usize),
            IntlArg::Score => push(t.score.as_ptr() as usize),
            IntlArg::Fixture => push(t.fixture.as_ptr() as usize),
        }
    }
    news_text_format()(out, template, v[0], v[1], v[2], v[3], v[4], v[5], v[6], v[7], v[8], v[9], v[10], v[11], v[12], v[13], v[14], v[15]);
}

/// The template a tree picks for a performance code and a draw (the first rule whose mask the code holds; without
/// codes, the fallback).
pub(crate) fn intl_pick(tree: &IntlTree, code: u8, in_the_codes: bool, draw: u32) -> IntlLine {
    let by_draw = |zero: IntlLine, other: IntlLine| if draw == 0 { zero } else { other };
    if !in_the_codes {
        if let Some(rule) = tree.rules.iter().find(|rule| code & rule.mask == rule.mask) {
            return by_draw(rule.zero, rule.other);
        }
    }
    by_draw(tree.fallback.0, tree.fallback.1)
}

/// Links each called-up player's name (0x7d7) when the person still has those names
/// (`exe::database_staff_matches_names`).
pub(crate) unsafe fn link_call_up_players(out: usize, p: &CallUpPlayers, count: i8) {
    for k in 0..count.max(0) as usize {
        let person = staff_at(p.ids[k] as i32 as isize);
        if exe::database_staff_matches_names(person, p.first[k], p.second[k], p.common[k], 0usize) != 0 {
            exe::text_add_link(out, p.names[k].as_ptr(), 0x7d7, person);
        }
    }
}

/// The number of players in words with a capital first letter (`exe::utils_number_to_words`, 0x32 bytes, then
/// `exe::utils_char_to_upper` on the first byte).
pub(crate) unsafe fn players_in_words(count: i8) -> [u8; 0x34] {
    let mut words = [0u8; 0x34];
    exe::utils_number_to_words(count as i32, words.as_mut_ptr(), 0x32, 1);
    words[0] = exe::utils_char_to_upper(read_i32(words.as_ptr() as usize));
    words
}

pub(crate) const INTL_FORM_LIST: &[IntlArg] = &[IntlArg::ClubGender, IntlArg::NationGender, IntlArg::FixtureGender, IntlArg::OpponentGender, IntlArg::ClubName, IntlArg::PlayerList, IntlArg::Nation, IntlArg::Score, IntlArg::Fixture, IntlArg::Opponent];

pub(crate) const INTL_FORM_COUNT: &[IntlArg] = &[IntlArg::ClubGender, IntlArg::NationGender, IntlArg::FixtureGender, IntlArg::OpponentGender, IntlArg::Others, IntlArg::ClubName, IntlArg::Nation, IntlArg::Score, IntlArg::Fixture, IntlArg::Opponent];

/// The templates of a lone player (no highlighted player): won, drawn, lost.
pub(crate) const INTL_PLAYER_TREES: [IntlTree; 3] = {
    [
        IntlTree {
            rules: &[
                intl_rule(0x44, (0xa5f638, INTL_FORM_FULL_PLAYER_SHORT), (0xa5f638, INTL_FORM_FULL_PLAYER_SHORT)),
                intl_rule(0x14, (0xa5f504, INTL_FORM_FULL_PLAYER_SHORT), (0xa5f504, INTL_FORM_FULL_PLAYER_SHORT)),
                intl_rule(0x40, (0xa5f410, INTL_FORM_FULL), (0xa5f410, INTL_FORM_FULL)),
                intl_rule(0x24, (0xa5f2c8, INTL_FORM_FULL_PLAYER_SHORT), (0xa5f2c8, INTL_FORM_FULL_PLAYER_SHORT)),
                intl_rule(0x20, (0xa5f1f0, INTL_FORM_NATION_FIRST), (0xa5f104, INTL_FORM_FULL)),
                intl_rule(0x08, (0xa5f03c, INTL_FORM_NATION_FIRST), (0xa5ef58, INTL_FORM_FULL)),
                intl_rule(0x12, (0xa5eea4, INTL_FORM_NO_CLUB), (0xa5ed70, INTL_FORM_FULL_PLAYER_SHORT)),
                intl_rule(0x10, (0xa5ecc8, INTL_FORM_NO_CLUB), (0xa5eb8c, INTL_FORM_FULL_PLAYER_SHORT)),
                intl_rule(0x02, (0xa5eae8, INTL_FORM_NO_CLUB), (0xa5ea34, INTL_FORM_NO_FIXTURE_SCORE_LAST)),
                intl_rule(0x04, (0xa5e998, INTL_FORM_NO_CLUB), (0xa5e8dc, INTL_FORM_NO_FIXTURE_SCORE_LAST)),
                intl_rule(0x01, (0xa5e814, INTL_FORM_SUBJECT_FIRST), (0xa5e814, INTL_FORM_SUBJECT_FIRST)),
            ],
            fallback: ((0xa5e72c, INTL_FORM_FULL), (0xa5e678, INTL_FORM_NO_FIXTURE_SCORE_LAST)), // sx15_3: a lone player in a win
        },
        IntlTree {
            rules: &[
                intl_rule(0x14, (0xa5e540, INTL_FORM_FULL_PLAYER_SHORT), (0xa5e540, INTL_FORM_FULL_PLAYER_SHORT)),
                intl_rule(0x40, (0xa5e44c, INTL_FORM_FULL), (0xa5e44c, INTL_FORM_FULL)),
                intl_rule(0x24, (0xa5e2f0, INTL_FORM_FULL_PLAYER_SHORT), (0xa5e2f0, INTL_FORM_FULL_PLAYER_SHORT)),
                intl_rule(0x20, (0xa5e218, INTL_FORM_NATION_FIRST), (0xa5e12c, INTL_FORM_FULL)),
                intl_rule(0x08, (0xa5e064, INTL_FORM_NATION_FIRST), (0xa5df80, INTL_FORM_FULL)),
                intl_rule(0x12, (0xa5dea0, INTL_FORM_SUBJECT_FIRST), (0xa5dd68, INTL_FORM_FULL_PLAYER_SHORT)),
                intl_rule(0x10, (0xa5dcc0, INTL_FORM_NO_CLUB_SCORE_FIRST), (0xa5db80, INTL_FORM_FULL_PLAYER_SHORT)),
                intl_rule(0x02, (0xa5dadc, INTL_FORM_NO_CLUB_SCORE_FIRST), (0xa5da10, INTL_FORM_NO_FIXTURE)),
                intl_rule(0x04, (0xa5d974, INTL_FORM_NO_CLUB_SCORE_FIRST), (0xa5d87c, INTL_FORM_NO_FIXTURE_PLAYER_SHORT)),
                intl_rule(0x01, (0xa5d7b0, INTL_FORM_SUBJECT_FIRST), (0xa5d7b0, INTL_FORM_SUBJECT_FIRST)),
            ],
            fallback: ((0xa5d6c8, INTL_FORM_FULL), (0xa5d5e4, INTL_FORM_FULL)),
        },
        IntlTree {
            rules: &[
                intl_rule(0x24, (0xa5d494, INTL_FORM_FULL_PLAYER_SHORT), (0xa5d494, INTL_FORM_FULL_PLAYER_SHORT)),
                intl_rule(0x20, (0xa5d3b4, INTL_FORM_NATION_FIRST), (0xa5d2b8, INTL_FORM_FULL)),
                intl_rule(0x08, (0xa5d1f0, INTL_FORM_NATION_FIRST), (0xa5d0fc, INTL_FORM_FULL)),
                intl_rule(0x02, (0xa5d058, INTL_FORM_NO_CLUB_SCORE_FIRST), (0xa5cf9c, INTL_FORM_NO_FIXTURE)),
                intl_rule(0x04, (0xa5cec8, INTL_FORM_SUBJECT_FIRST), (0xa5cdc4, INTL_FORM_NO_FIXTURE_PLAYER_SHORT)),
                intl_rule(0x01, (0xa5ccf8, INTL_FORM_SUBJECT_FIRST), (0xa5ccf8, INTL_FORM_SUBJECT_FIRST)),
            ],
            fallback: ((0xa5cc18, INTL_FORM_FULL), (0xa5cb4c, INTL_FORM_NO_FIXTURE)),
        },
    ]
};

/// The templates of a highlighted player (named captain or man of the match): won, drawn, lost.
pub(crate) const INTL_HIGHLIGHT_TREES: [IntlTree; 3] = {
    [
        IntlTree {
            rules: &[
                intl_rule(0x44, (0xa62d4c, INTL_FORM_FULL_PLAYER_SHORT), (0xa62d4c, INTL_FORM_FULL_PLAYER_SHORT)),
                intl_rule(0x14, (0xa62c08, INTL_FORM_FULL_PLAYER_SHORT), (0xa62c08, INTL_FORM_FULL_PLAYER_SHORT)),
                intl_rule(0x40, (0xa62afc, INTL_FORM_FULL), (0xa62afc, INTL_FORM_FULL)),
                intl_rule(0x24, (0xa629a4, INTL_FORM_FULL_PLAYER_SHORT), (0xa629a4, INTL_FORM_FULL_PLAYER_SHORT)),
                intl_rule(0x20, (0xa628c4, INTL_FORM_NATION_FIRST), (0xa627c0, INTL_FORM_FULL)),
                intl_rule(0x08, (0xa626f0, INTL_FORM_NATION_FIRST), (0xa625f4, INTL_FORM_FULL)),
                intl_rule(0x12, (0xa62534, INTL_FORM_NO_CLUB), (0xa623e4, INTL_FORM_FULL_HIGHLIGHT_SHORT)),
                intl_rule(0x10, (0xa62334, INTL_FORM_NO_CLUB), (0xa621f0, INTL_FORM_FULL_HIGHLIGHT_SHORT)),
                intl_rule(0x02, (0xa62144, INTL_FORM_NO_CLUB), (0xa62074, INTL_FORM_NO_FIXTURE_SCORE_LAST)),
                intl_rule(0x04, (0xa61fd0, INTL_FORM_NO_CLUB), (0xa61ed0, INTL_FORM_NO_FIXTURE_SCORE_LAST_PLAYER_SHORT)),
                intl_rule(0x01, (0xa61e00, INTL_FORM_SUBJECT_FIRST), (0xa61e00, INTL_FORM_SUBJECT_FIRST)),
            ],
            fallback: ((0xa61d10, INTL_FORM_FULL), (0xa61c4c, INTL_FORM_NO_FIXTURE_SCORE_LAST)),
        },
        IntlTree {
            rules: &[
                intl_rule(0x14, (0xa61b04, INTL_FORM_FULL_PLAYER_SHORT), (0xa61b04, INTL_FORM_FULL_PLAYER_SHORT)),
                intl_rule(0x40, (0xa619f8, INTL_FORM_FULL), (0xa619f8, INTL_FORM_FULL)),
                intl_rule(0x24, (0xa6189c, INTL_FORM_FULL_PLAYER_SHORT), (0xa6189c, INTL_FORM_FULL_PLAYER_SHORT)),
                intl_rule(0x20, (0xa617bc, INTL_FORM_NATION_FIRST), (0xa616b4, INTL_FORM_FULL)),
                intl_rule(0x08, (0xa615e4, INTL_FORM_NATION_FIRST), (0xa614e4, INTL_FORM_FULL)),
                intl_rule(0x12, (0xa613f8, INTL_FORM_SUBJECT_FIRST), (0xa612a4, INTL_FORM_FULL_HIGHLIGHT_SHORT)),
                intl_rule(0x10, (0xa611cc, INTL_FORM_SUBJECT_FIRST), (0xa61084, INTL_FORM_FULL_HIGHLIGHT_SHORT)),
                intl_rule(0x02, (0xa60fb0, INTL_FORM_SUBJECT_FIRST), (0xa60eb4, INTL_FORM_FULL)),
                intl_rule(0x04, (0xa60de8, INTL_FORM_SUBJECT_FIRST), (0xa60cbc, INTL_FORM_FULL_PLAYER_SHORT)),
                intl_rule(0x01, (0xa60be8, INTL_FORM_SUBJECT_FIRST), (0xa60be8, INTL_FORM_SUBJECT_FIRST)),
            ],
            fallback: ((0xa60af8, INTL_FORM_FULL), (0xa60a04, INTL_FORM_FULL)),
        },
        IntlTree {
            rules: &[
                intl_rule(0x24, (0xa608a8, INTL_FORM_FULL_PLAYER_SHORT), (0xa608a8, INTL_FORM_FULL_PLAYER_SHORT)),
                intl_rule(0x20, (0xa607c4, INTL_FORM_NATION_FIRST), (0xa606b0, INTL_FORM_FULL)),
                intl_rule(0x08, (0xa605e0, INTL_FORM_NATION_FIRST), (0xa604d4, INTL_FORM_FULL)),
                intl_rule(0x02, (0xa60428, INTL_FORM_NO_CLUB_SCORE_FIRST), (0xa60350, INTL_FORM_NO_FIXTURE)),
                intl_rule(0x04, (0xa60274, INTL_FORM_SUBJECT_FIRST), (0xa60168, INTL_FORM_NO_FIXTURE_PLAYER_SHORT)),
                intl_rule(0x01, (0xa60094, INTL_FORM_SUBJECT_FIRST), (0xa60094, INTL_FORM_SUBJECT_FIRST)),
            ],
            fallback: ((0xa5ffa4, INTL_FORM_FULL), (0xa5fea4, INTL_FORM_FULL)),
        },
    ]
};

/// The player list templates of the lone-player text (two, three, four players) and of the highlighted text (the two
/// or three players after the highlighted one).
pub(crate) const INTL_LIST_TWO: usize = 0xa62f1c;

pub(crate) const INTL_LIST_THREE: usize = 0xa62ea8;

pub(crate) const INTL_LIST_FOUR: usize = 0xa5fce0;

/// "%d other players" from the club (more than four), the "and X" sentence (plain, or after a win when the second
/// player scored or stood out), the list sentence, the score line and the two headlines.
pub(crate) const INTL_OTHERS: usize = 0xa5fdc0;

pub(crate) const INTL_AND_PLAYER: usize = 0xa5fe24;

pub(crate) const INTL_AND_PLAYER_WIN: usize = 0xa5fe64;

pub(crate) const INTL_AND_LIST: usize = 0xa5fd70;

pub(crate) const INTL_SCORE_LINE: usize = 0x9c116c;

pub(crate) const INTL_HEADLINE_PLAYER: usize = 0xa5ca9c;

pub(crate) const INTL_HEADLINE_CLUB: usize = 0xa5caf0;

/// "Friendly", lowercased at the start when it is the fixture label.
pub(crate) const INTL_FRIENDLY: usize = 0x9db958;

/// The slots of the club international report news (0x24), as the body reads them: the match record, the highlighted
/// player (id and the three name ids; id −1 when he is not from the club), how many of the club's players there were,
/// the club, up to four players (only when there were at most four), the marker, the draw and the players' codes (only
/// with the marker).
pub(crate) struct IntlReport {
    pub(crate) record: [u8; 0x20],
    pub(crate) highlight: [u32; 4],
    pub(crate) count: i8,
    pub(crate) club: u32,
    pub(crate) players: [[u32; 4]; 4],
    /// the slot after the players is not the marker (more than four players: the players are not read, so the marker
    /// is not where the original looks)
    pub(crate) no_codes: bool,
    pub(crate) draw: u32,
    pub(crate) codes: [u32; 4],
}

impl IntlReport {
    /// How many players' slots the loops read: none above four, otherwise the count (at most four).
    pub(crate) fn players_read(&self) -> usize {
        if self.count > 4 { 0 } else { self.count.clamp(0, 4) as usize }
    }

    pub(crate) unsafe fn read(news: usize) -> IntlReport {
        let mut r = IntlReport { record: [0; 0x20], highlight: [0; 4], count: 0, club: 0, players: [[0; 4]; 4], no_codes: false, draw: 0, codes: [0; 4] };
        exe::date_date_54a110(r.record.as_mut_ptr() as usize);
        let mut k: u8 = 0;
        exe::read_match_record_from_news(news, &mut k, r.record.as_mut_ptr());
        let mut next = || {
            let v = exe::newsitem_get_slot(news, k as u32);
            k = k.wrapping_add(1);
            v
        };
        for v in r.highlight.iter_mut() {
            *v = next();
        }
        r.count = next() as i8;
        r.club = next();
        for i in 0..r.players_read() {
            for v in r.players[i].iter_mut() {
                *v = next();
            }
        }
        r.no_codes = next() != INTL_CODES_MARKER;
        if !r.no_codes {
            r.draw = next();
            for i in 0..r.players_read() {
                r.codes[i] = next();
            }
        }
        r
    }

    /// The highlighted text with more than four players: the original picks its template by a draw it never read (a
    /// stack dword left by earlier calls); the copy uses 0.
    pub(crate) fn draw_uninitialized(&self) -> bool {
        self.highlight[0] as i32 != -1 && self.no_codes
    }

    pub(crate) fn record(&self) -> RecordMatch {
        RecordMatch(self.record.as_ptr() as usize)
    }

    pub(crate) unsafe fn sides(&self) -> (Club, Club) {
        intl_sides(self.record())
    }

    /// 0 won, 1 drawn, 2 lost, by the national side's goals.
    pub(crate) unsafe fn result(&self) -> usize {
        let (ours, theirs) = self.record().goals();
        if ours > theirs { 0 } else if ours == theirs { 1 } else { 2 }
    }

    pub(crate) unsafe fn b_international(&self) -> bool {
        intl_b_international(self.record())
    }
}

/// The buffers of the body text.
pub(crate) struct IntlTexts {
    pub(crate) player: [[u8; 0x78]; 4],
    pub(crate) player_short: [[u8; 0x78]; 4],
    pub(crate) highlight: [u8; 0x12c],
    pub(crate) highlight_short: [u8; 0x12c],
    pub(crate) nation: [u8; 0x12c],
    pub(crate) opponent: [u8; 0x12c],
    pub(crate) score: [u8; 0xc],
    pub(crate) fixture: [u8; 0xc8],
    pub(crate) fixture_gender: i8,
    pub(crate) list: [u8; 0x3e8],
}

/// Up to three called-up players read from a call-up news item (slots 10.., four per player: id, first, second and
/// common name ids) with their names formatted, the repeated ones dropped.
pub(crate) struct CallUpPlayers {
    pub(crate) ids: [u32; 3],
    pub(crate) first: [u32; 3],
    pub(crate) second: [u32; 3],
    pub(crate) common: [u32; 3],
    pub(crate) names: [[u8; 200]; 3],
}

/// The slots of a qualified nations news item, as the writer reads them.
pub(crate) struct QualifiedNations {
    pub(crate) comp: Competition,
    pub(crate) count: i32,
    pub(crate) headline_kind: i32,
    pub(crate) body_kind: i32,
    pub(crate) host: i32,
    pub(crate) co_host: i32,
    pub(crate) year: i32,
    pub(crate) teams: Vec<Club>,
}

/// `MANAGER_MANAGER::review_national_team_performance` (thiscall(manager manager, competition, national team), ret 8).
pub(crate) const FN_MANAGER_MANAGER_REVIEW_NATIONAL_TEAM_PERFORMANCE: usize = 0x6a5610;

/// `FIXTURE_MANAGER::reschedule_club_fixtures_near_date` (thiscall(fixture manager, club, date), ret 8).
pub(crate) const FN_FIXTURE_MANAGER_RESCHEDULE_CLUB_FIXTURES_NEAR_DATE: usize = 0x5abb10;

pub(crate) const INTL_FORM_FULL: &[IntlArg] = &[IntlArg::ClubGender, IntlArg::NationGender, IntlArg::FixtureGender, IntlArg::OpponentGender, IntlArg::ClubName, IntlArg::Subject, IntlArg::Nation, IntlArg::Score, IntlArg::Fixture, IntlArg::Opponent];

pub(crate) const INTL_FORM_FULL_PLAYER_SHORT: &[IntlArg] = &[IntlArg::ClubGender, IntlArg::NationGender, IntlArg::FixtureGender, IntlArg::OpponentGender, IntlArg::ClubName, IntlArg::Subject, IntlArg::Nation, IntlArg::Score, IntlArg::Fixture, IntlArg::Opponent, IntlArg::PlayerShort];

pub(crate) const INTL_FORM_FULL_HIGHLIGHT_SHORT: &[IntlArg] = &[IntlArg::ClubGender, IntlArg::NationGender, IntlArg::FixtureGender, IntlArg::OpponentGender, IntlArg::ClubName, IntlArg::Subject, IntlArg::Nation, IntlArg::Score, IntlArg::Fixture, IntlArg::Opponent, IntlArg::HighlightShort];

pub(crate) const INTL_FORM_NO_FIXTURE: &[IntlArg] = &[IntlArg::ClubGender, IntlArg::NationGender, IntlArg::OpponentGender, IntlArg::ClubName, IntlArg::Subject, IntlArg::Nation, IntlArg::Score, IntlArg::Opponent];

pub(crate) const INTL_FORM_NO_FIXTURE_PLAYER_SHORT: &[IntlArg] = &[IntlArg::ClubGender, IntlArg::NationGender, IntlArg::OpponentGender, IntlArg::ClubName, IntlArg::Subject, IntlArg::Nation, IntlArg::Score, IntlArg::Opponent, IntlArg::PlayerShort];

pub(crate) const INTL_FORM_NO_FIXTURE_SCORE_LAST: &[IntlArg] = &[IntlArg::ClubGender, IntlArg::NationGender, IntlArg::OpponentGender, IntlArg::ClubName, IntlArg::Subject, IntlArg::Nation, IntlArg::Opponent, IntlArg::Score];

pub(crate) const INTL_FORM_NO_FIXTURE_SCORE_LAST_PLAYER_SHORT: &[IntlArg] = &[IntlArg::ClubGender, IntlArg::NationGender, IntlArg::OpponentGender, IntlArg::ClubName, IntlArg::Subject, IntlArg::Nation, IntlArg::Opponent, IntlArg::Score, IntlArg::PlayerShort];

pub(crate) const INTL_FORM_NO_CLUB: &[IntlArg] = &[IntlArg::NationGender, IntlArg::OpponentGender, IntlArg::Subject, IntlArg::Nation, IntlArg::Opponent, IntlArg::Score];

pub(crate) const INTL_FORM_NO_CLUB_SCORE_FIRST: &[IntlArg] = &[IntlArg::NationGender, IntlArg::OpponentGender, IntlArg::Subject, IntlArg::Nation, IntlArg::Score, IntlArg::Opponent];

pub(crate) const INTL_FORM_NATION_FIRST: &[IntlArg] = &[IntlArg::NationGender, IntlArg::FixtureGender, IntlArg::OpponentGender, IntlArg::Nation, IntlArg::Subject, IntlArg::Score, IntlArg::Fixture, IntlArg::Opponent];

pub(crate) const INTL_FORM_SUBJECT_FIRST: &[IntlArg] = &[IntlArg::NationGender, IntlArg::FixtureGender, IntlArg::OpponentGender, IntlArg::Subject, IntlArg::Nation, IntlArg::Score, IntlArg::Fixture, IntlArg::Opponent];

/// A template tree: the rules by the player's performance code, and the lines when none matches (or the news item
/// carries no codes), for a draw of 0 and another draw.
pub(crate) struct IntlTree {
    pub(crate) rules: &'static [IntlRule],
    pub(crate) fallback: (IntlLine, IntlLine),
}

/// The slot that ends the players in the news item (`send_club_international_report_news`).
pub(crate) const INTL_CODES_MARKER: u32 = 0x420e9;

/// Builds news item 0x1e, the request that the human manager select a national squad, and delivers it to the team's
/// manager.
///
/// `national_teams_post_squad_request_news(team, variant, game)`, from `select_squad` when the squad is the human's to
/// pick. Slots: 0 the team id, 1 `variant` (the second-team flag of the national team name), 2 = 0, 3 = 1 when the
/// game's competition is one of the nine finals (`is_major_finals`), 4 the number of opponents, 5 the competition id,
/// 6 the game's day and 7 its year; with fewer than 4 opponents, 8.. their ids. Outside the finals the opponents come
/// from `exe::national_teams_collect_fixture_opponents` (the match opponent and the next 13 days' ones); in the finals
/// there is no list and the count is 0. Delivered (`exe::news_deliver_to_manager`) to the team's `.manager()`, or,
/// when it has none, to the manager of its nation's first team.
///
/// Defects of the original: the opponents list is allocated by the collector and never freed (a leak of one LLIST per
/// request); the competition id is read from the game's competition without the null check made just before (a game
/// without a competition would crash).
/// Original: `national_teams_post_squad_request_news` (0x76f1a0, national_teams.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn national_teams_post_squad_request_news(this: usize, team: usize, variant: u32, game: usize) {
    let team = Club(team);
    let game = Fixture(game);
    covered!("sx15_7 squad request news");
    let mut local = [0u32; 0x38]; // the local news item (0xe0 bytes)
    let n = local.as_mut_ptr() as usize;
    exe::new_newsitem(n, 0x1e, 0);
    let comp = game.competition();
    let finals = !comp.is_null() && is_major_finals(read_u32(comp.addr()));
    let (list, count) = if finals {
        (0, 0i16)
    } else {
        let list = exe::national_teams_collect_fixture_opponents(this, team, game);
        (list, read_i16(list)) // the list's item count
    };
    exe::newsitem_set_slot(n, 0, read_u32(team.addr()));
    exe::newsitem_set_slot(n, 1, variant);
    exe::newsitem_set_slot(n, 2, 0);
    exe::newsitem_set_slot(n, 3, finals as u32);
    exe::newsitem_set_slot(n, 4, count as i32 as u32);
    exe::newsitem_set_slot(n, 5, read_u32(game.competition().addr())); // sx15_7: the competition id
    exe::newsitem_set_slot(n, 6, game.day() as u32);
    exe::newsitem_set_slot(n, 7, game.year() as u32);
    if count < 4 && list != 0 && !finals {
        write_usize(list + llist::CURSOR, read_usize(list + llist::HEAD));
        let mut k: u8 = 8;
        let mut item = exe::llist_get_next(list);
        while item != 0 {
            exe::newsitem_set_slot(n, k as i8, read_u32(read_usize(item)));
            k = k.wrapping_add(1);
            item = exe::llist_get_next(list);
        }
    }
    let mut manager = team.manager().addr();
    if manager == 0 {
        manager = Club(exe::database_get_national_team(team.nation().addr())).manager().addr();
    }
    exe::news_deliver_to_manager(read_usize(G_NEWS), n, manager, 0);
}

/// Comparer for `national_teams_post_squad_request_news`: only the original runs.
pub(crate) unsafe extern "thiscall" fn compare_national_teams_post_squad_request_news(this: usize, team: usize, variant: u32, game: usize) {
    // ponytail: the item goes into the human's inbox (allocates) and the opponents list is allocated: it cannot run
    // twice; the opponents are checked by the collector's own comparer, the text by write_squad_request_news_text
    original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_NATIONAL_TEAMS_POST_SQUAD_REQUEST_NEWS)(this, team, variant, game)
}

/// Writes the headline or the body of news item 0x1e, the request that the human manager select a national squad.
///
/// The team is club `slot 0`, named as a national team (`exe::club_get_national_team_name`, 0x64 bytes, with `slot 1`
/// as the second-team flag). The headline: "<team> squad to be decided" (0xa5c4e0, the team's `.short_gender_name()`
/// twice) with the team link. The body, by the slots of `national_teams_post_squad_request_news` (3 the finals flag,
/// 4 the opponent count, 5 the competition id, 8.. the opponents): in the finals "select a <team> squad for the
/// <competition> finals" (0xa5c6b4, with the team's `.gender_name()` and the competition's, and its name); one
/// opponent "for the match against <opponent>" (0xa5c624); two or three "for the matches against <list>"
/// (0xa5c58c, `squad_request_opponents_text`); four or more "for the forthcoming matches" (0xa5c51c). Then the links:
/// each opponent (1 to 3), the team (0x7d6 for a second team, else 0x7d5, the opponents too) and, in the finals, the
/// competition (0x7d0).
///
/// Defects of the original: with no opponent outside the finals (not produced by the poster) the body joins a buffer
/// never written (stack leftover); the copy uses an empty one. The finals body takes the team's long-name gender
/// (`.gender_name()`, +0x37) for the national team name, the other bodies the short one (+0x52).
/// Original: `NationalTeams::write_squad_request_news_text` (0x76f370, national_teams.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn write_squad_request_news_text(_this: usize, news: usize, body: u32, out: usize) {
    let fmt = news_text_format();
    let slot = |k: u32| exe::newsitem_get_slot(news, k);
    let mut squad = [0u8; 0x64];
    let sq = squad.as_mut_ptr() as usize;
    if body == 0 {
        let team = club_at(slot(0) as i32 as isize);
        let variant = slot(1);
        exe::club_get_national_team_name(team, variant as usize, sq, 0x64, 2, 1);
        let g = team.short_gender_name() as i8 as i32;
        fmt(NEWS_TEXT_BUFFER, 0xa5c4e0, g, g, sq);
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
        exe::text_add_link(out, sq as *const u8, squad_link_kind(variant), team);
        return;
    }
    covered!("sx15_7 squad request text");
    let team = club_at(slot(0) as i32 as isize);
    let variant = slot(1);
    let finals = slot(3);
    let count = slot(4) as i16;
    let comp_id = slot(5);
    let mut opponents = [Club(0); 3];
    if count < 4 {
        for k in 0..count.max(0) as usize {
            opponents[k] = club_at(slot(8 + k as u32) as i32 as isize);
        }
    }
    let mut list = [0u8; 0x12c]; // the original's is never cleared (see the header)
    let lp = list.as_mut_ptr() as usize;
    squad_request_opponents_text(&opponents, count, lp);
    exe::club_get_national_team_name(team, variant as usize, sq, 0x64, 2, 1);
    let comp = Competition(read_usize(G_CLUB_COMP_TABLE).wrapping_add((comp_id as usize).wrapping_mul(0x6b)));
    let g = team.short_gender_name() as i8 as i32;
    if finals != 0 {
        let (gt, gc) = (team.gender_name() as i32, comp.gender_name() as i8 as i32);
        fmt(NEWS_TEXT_BUFFER, 0xa5c6b4, gt, gt, gc, gc, sq, comp.name_addr());
    } else if count == 1 {
        let go = opponents[0].short_gender_name() as i8 as i32;
        fmt(NEWS_TEXT_BUFFER, 0xa5c624, g, g, go, go, sq, lp);
    } else if count < 4 {
        fmt(NEWS_TEXT_BUFFER, 0xa5c58c, g, g, sq, lp);
    } else {
        fmt(NEWS_TEXT_BUFFER, 0xa5c51c, g, g, sq);
    }
    exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
    if count < 4 {
        for o in opponents.iter().take(count.max(0) as usize) {
            exe::text_add_link(out, (o.addr() + club::SHORT_NAME) as *const u8, squad_link_kind(variant), *o); // sx15_7: the opponent links
        }
    }
    exe::text_add_link(out, sq as *const u8, squad_link_kind(variant), team);
    if finals != 0 {
        exe::text_add_link(out, comp.name_addr() as *const u8, 0x7d0, comp);
    }
}

/// Comparer for `write_squad_request_news_text`: side by side into two Texts (`compare_text_writer`); a body without
/// opponents outside the finals reads the original's uncleared buffer, so only the original runs then.
pub(crate) unsafe extern "thiscall" fn compare_write_squad_request_news_text(this: usize, news: usize, body: u32, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_WRITE_SQUAD_REQUEST_NEWS_TEXT);
    if body != 0 && exe::newsitem_get_slot(news, 3) == 0 && exe::newsitem_get_slot(news, 4) as i16 <= 0 {
        covered!("sx15_7 squad request without opponents");
        return o(this, news, body, out);
    }
    compare_text_writer(out, || o(this, news, body, out), |t| write_squad_request_news_text(this, news, body, t),
        || format!("write_squad_request_news_text(news {:#x}, body {})", news, body));
}

/// Writes the headline or the body of news item 0x20, a player removed from a national squad: the body "removed from
/// the <squad> squad because of illness" (0xa5c80c, slot 6 = 0) or "because of injury" (0xa5c790); the headline
/// "<player> removed from <team> squad" (0xa5c73c); see `write_player_squad_news_text`.
/// Original: `NationalTeams::write_player_withdrawn_news_text` (0x76fa40, national_teams.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn write_player_withdrawn_news_text(_this: usize, news: usize, body: u32, out: usize) {
    covered!("sx15_7 withdrawn text");
    write_player_squad_news_text(news, body, out, (0xa5c80c, 0xa5c790), 0xa5c73c); // sx15_7: illness, injury
}

/// Comparer for `write_player_withdrawn_news_text`: side by side into two Texts (`compare_text_writer`).
pub(crate) unsafe extern "thiscall" fn compare_write_player_withdrawn_news_text(this: usize, news: usize, body: u32, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_WRITE_PLAYER_WITHDRAWN_NEWS_TEXT);
    compare_text_writer(out, || o(this, news, body, out), |t| write_player_withdrawn_news_text(this, news, body, t),
        || format!("write_player_withdrawn_news_text(news {:#x}, body {})", news, body));
}

/// Writes the headline or the body of news item 0x21, a player called up to a national squad: the body "has been
/// called up to the <squad> squad" (0xa5c8dc); the headline "<player> brought in to <team> squad" (0xa5c888); see
/// `write_player_squad_news_text`.
/// Original: `NationalTeams::write_player_called_up_news_text` (0x76ff40, national_teams.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn write_player_called_up_news_text(_this: usize, news: usize, body: u32, out: usize) {
    covered!("sx15_7 called up text");
    write_player_squad_news_text(news, body, out, (0xa5c8dc, 0xa5c8dc), 0xa5c888); // sx15_7: called up, brought in
}

/// Comparer for `write_player_called_up_news_text`: side by side into two Texts (`compare_text_writer`).
pub(crate) unsafe extern "thiscall" fn compare_write_player_called_up_news_text(this: usize, news: usize, body: u32, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_WRITE_PLAYER_CALLED_UP_NEWS_TEXT);
    compare_text_writer(out, || o(this, news, body, out), |t| write_player_called_up_news_text(this, news, body, t),
        || format!("write_player_called_up_news_text(news {:#x}, body {})", news, body));
}

/// Writes the headline or the body of news item 0x22, a squad player out injured or ill whom the human national
/// manager must replace: the body "removed ... because of illness. A replacement player must be called up instead."
/// (0xa5c9f0, slot 6 = 0) or "because of injury..." (0xa5c944); the headline "<player> removed from <team> squad"
/// (0xa5c73c); see `write_player_squad_news_text`.
/// Original: `NationalTeams::write_replacement_needed_news_text` (0x7703f0, national_teams.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn write_replacement_needed_news_text(_this: usize, news: usize, body: u32, out: usize) {
    covered!("sx15_7 replacement text");
    write_player_squad_news_text(news, body, out, (0xa5c9f0, 0xa5c944), 0xa5c73c);
}

/// Comparer for `write_replacement_needed_news_text`: side by side into two Texts (`compare_text_writer`).
pub(crate) unsafe extern "thiscall" fn compare_write_replacement_needed_news_text(this: usize, news: usize, body: u32, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_WRITE_REPLACEMENT_NEEDED_NEWS_TEXT);
    compare_text_writer(out, || o(this, news, body, out), |t| write_replacement_needed_news_text(this, news, body, t),
        || format!("write_replacement_needed_news_text(news {:#x}, body {})", news, body));
}

/// The team link of the national squad news: 0x7d6 for a second team (`variant` ≠ 0), else 0x7d5.
pub(crate) fn squad_link_kind(variant: u32) -> u32 {
    if variant != 0 { 0x7d6 } else { 0x7d5 }
}

/// The opponents of a squad request, as in "against Holland and Belgium": one name; two different ones joined by
/// "and" (0xa5c134); three: "a, b and c" (0xa5c0f8) when all differ, otherwise the two that differ, each club with its
/// `.short_gender_name()` twice and its short name. Other counts leave `buf` as it was.
///
/// Defect of the original: with three opponents where the second and the third are the same club and the first is
/// another, it writes "b and c" (the repeated club twice) and drops the first.
pub(crate) unsafe fn squad_request_opponents_text(opponents: &[Club; 3], count: i16, buf: usize) {
    let fmt = news_text_format();
    let two = |a: Club, b: Club| {
        let (ga, gb) = (a.short_gender_name() as i8 as i32, b.short_gender_name() as i8 as i32);
        fmt(buf, 0xa5c134, ga, ga, gb, gb, a.addr() + club::SHORT_NAME, b.addr() + club::SHORT_NAME);
    };
    let one = |a: Club| copy_c_string(buf, a.addr() + club::SHORT_NAME);
    let [a, b, c] = *opponents;
    match count {
        1 => one(a),
        2 if a != b => two(a, b),
        2 => one(a),
        3 if a == b && a != c => two(a, c),
        3 if a == b => one(a),
        3 if a == c => two(a, b),
        3 if b == c => two(b, c), // the original's slip: the first opponent is dropped
        3 => {
            let (ga, gb, gc) = (a.short_gender_name() as i8 as i32, b.short_gender_name() as i8 as i32, c.short_gender_name() as i8 as i32);
            fmt(buf, 0xa5c0f8, ga, ga, gb, gb, gc, gc, a.addr() + club::SHORT_NAME, b.addr() + club::SHORT_NAME, c.addr() + club::SHORT_NAME);
        }
        _ => {}
    }
}

/// The national squad news of a player (items 0x20, 0x21 and 0x22): slots 0..3 the player and his name ids, 4 the
/// national team, 5 the second-team flag, 6 (when the two body templates differ) the injury severity.
///
/// The body: the player's name (mode 1) and the team's national name (`exe::club_get_national_team_name`, 0xc8
/// bytes, slot 5 as the second-team flag) in `body_templates` = (illness, injury): the illness one when slot 6 is 0,
/// the injury one otherwise (the same template twice: slot 6 is not read); the team's `.short_gender_name()` twice
/// first. The headline: the player's name (mode 5) and the team's short name in `headline_template`. Both set the text,
/// link the player (0x7d7) when the item's names still match him, and link the team's name (0x7d6 for a second team,
/// else 0x7d5).
pub(crate) unsafe fn write_player_squad_news_text(news: usize, body: u32, out: usize, body_templates: (usize, usize), headline_template: usize) {
    let fmt = news_text_format();
    let slot = |k: u32| exe::newsitem_get_slot(news, k);
    let (id, first, second, common) = (slot(0), slot(1), slot(2), slot(3));
    let team = club_at(slot(4) as i32 as isize);
    let g = team.short_gender_name() as i8 as i32;
    let mut name = [0u8; 0x12c];
    let np = name.as_ptr() as usize;
    if body != 0 {
        let variant = slot(5);
        let (illness, injury) = body_templates;
        let template = if illness == injury || slot(6) as u8 == 0 { illness } else { injury };
        let mut squad = [0u8; 0xc8];
        let sq = squad.as_mut_ptr() as usize;
        exe::club_get_national_team_name(team, variant as usize, sq, 0xc8, 2, 1);
        news_text_person_name(first, second, common, &mut name, 1, id);
        fmt(NEWS_TEXT_BUFFER, template, g, g, np, sq);
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
        news_text_link_person(out, &name, id, first, second, common, 0x7d7);
        exe::text_add_link(out, sq as *const u8, squad_link_kind(variant), team);
    } else {
        let variant = slot(5);
        news_text_person_name(first, second, common, &mut name, 5, id);
        fmt(NEWS_TEXT_BUFFER, headline_template, g, g, np, team.addr() + club::SHORT_NAME);
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
        news_text_link_person(out, &name, id, first, second, common, 0x7d7);
        exe::text_add_link(out, (team.addr() + club::SHORT_NAME) as *const u8, squad_link_kind(variant), team);
    }
}
