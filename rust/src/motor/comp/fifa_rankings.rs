use super::*;

/// Counts the results in the national side's history between two months (year × 12 + month), from the end, for the work
/// permit.
///
/// Ret 0x14: `FIFA_RANKINGS::count_results_in_period(nation, month_from, year_from, month_to, year_to)` (used by the
/// work permit `is_work_permit_granted`, with the two years up to today): in the nation's entry (id `[nation]`, 0x2c
/// bytes in table `[this]`), the history (+4, 5-byte entries: points, month +2, year +3; count
/// `fifa_ranking_entry::HISTORY_COUNT`) from the end to the start; a year × 12 + month before the start of the period
/// stops the search, up to the end of the period each one counts. In 16 bits. TapeCall on every permit that reaches the
/// national side matches: no counter.
/// Original: `FIFA_RANKINGS::count_results_in_period` (0x58d710, fifa_rankings.cpp, thiscall, ret 0x14).
pub(crate) unsafe extern "thiscall" fn count_results_in_period(this: usize, nation: usize, month_of: u32, year_of: u32, month_until: u32, year_until: u32) -> u16 {
    let of = (year_of & 0xffff) as i32 * 12 + month_of as u8 as i8 as i32;
    let ate = (year_until & 0xffff) as i32 * 12 + month_until as u8 as i8 as i32;
    let e = read_usize(this).wrapping_add((read_usize(nation) as u32).wrapping_mul(0x2c) as usize);
    let hist = read_usize(e + 4);
    let mut j = read_i16(e + fifa_ranking_entry::HISTORY_COUNT).wrapping_sub(1);
    let mut n = 0u16;
    while j >= 0 {
        let p = hist.wrapping_add(j as isize as usize * 5);
        let v = read_u16(p + 3) as i32 * 12 + read_u8(p + 2) as i32;
        if v < of {
            break;
        }
        if v <= ate { // cpt1: ate o mes final
            n = n.wrapping_add(1); // cpt1: one more match
        }
        j = j.wrapping_sub(1);
    }
    n // cpt1: the matches in the period
}

/// Updates the FIFA rankings on the 18th: drops the results older than a year, sorts the histories, rolls the yearly
/// totals and redoes scores and positions.
///
/// Ret 4: `FIFA_RANKINGS::update_rankings(date)` (from the national sides' day `national_teams_daily_update`): only on
/// the 18th (`exe::date_get_day_of_month`). Stores the date in +5 (`exe::date_operator_3d`) and, in each nation
/// (`[G_NATION_COUNT]` entries), removes from the history the results older than a year (year + 1 before today's, or
/// the same year with the month before today's, `exe::date_get_month`), putting the last one in its place; the loop
/// goes from the low byte of the count (`fifa_ranking_entry::HISTORY_COUNT`) − 1 down to 0, as in the original. Then
/// sorts the history by points (qsort `exe::crt_qsort` with `compare_result_points_desc`). In the month stored in +4,
/// with the year different from `[G_GAME_START_DATE_YEAR]`, the yearly totals move one slot
/// (`fifa_ranking_entry::YEAR_TOTALS` → +0x28) and `YEAR_TOTALS` is zeroed. Finally the scores
/// (`exe::fifa_rankings_recalculate_scores`) and the positions: the order (`exe::fifa_rankings_collect_ranked_order`)
/// gives position + 1 in `fifa_ranking_entry::POSITION`, with the previous one in
/// `fifa_ranking_entry::PREVIOUS_POSITION`; the order vector is freed (`exe::crt_free`).
/// Original: `FIFA_RANKINGS::update_rankings` (0x58d460, fifa_rankings.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn update_rankings(this: usize, data: usize) {
    if (exe::date_get_day_of_month(data) as u16) != 0x12 {
        return;
    }
    let month = exe::date_get_month(data);
    let mut stored = [0u8; 8];
    exe::date_operator_3d(this + 5, stored.as_mut_ptr() as usize, data);
    let year = read_u16(data + 2) as i32;
    let mut i = 0i32;
    while i < read_usize(G_NATION_COUNT) as i32 {
        let e = read_usize(this) + i as usize * 0x2c;
        let mut k = read_u8(e + fifa_ranking_entry::HISTORY_COUNT).wrapping_sub(1) as i8 as i32;
        while k >= 0 {
            let hist = read_usize(e + 4);
            let p = hist + k as usize * 5;
            let y = read_u16(p + 3) as i32 + 1;
            if y < year || (y == year && *((p + 2) as *const u8) < month) {
                let last = hist + read_i16(e + fifa_ranking_entry::HISTORY_COUNT) as isize as usize * 5 - 5;
                core::ptr::copy(last as *const u8, p as *mut u8, 5);
                write_i16(e + fifa_ranking_entry::HISTORY_COUNT, read_i16(e + fifa_ranking_entry::HISTORY_COUNT).wrapping_sub(1));
            }
            k -= 1;
        }
        exe::crt_qsort(read_usize(e + 4), read_i16(e + fifa_ranking_entry::HISTORY_COUNT) as i32 as u32, 5, 0x58e220);
        i += 1;
    }
    if month == read_u8(this + 4) && read_u16(data + 2) != read_u16(G_GAME_START_DATE_YEAR) {
        let mut i = 0i32;
        while i < read_usize(G_NATION_COUNT) as i32 {
            let e = read_usize(this) + i as usize * 0x2c;
            for o in [0x24usize, 0x20, 0x1c, 0x18, 0x14] {
                write_u32(e + o + 4, read_u32(e + o));
            }
            write_u32(e + fifa_ranking_entry::YEAR_TOTALS, 0);
            i += 1;
        }
    }
    exe::fifa_rankings_recalculate_scores(this);
    // the original keeps the count in the argument’s place (the date): without the vector, the count stays as the pointer
    let mut n = data as i32;
    let v = exe::fifa_rankings_collect_ranked_order(this, &mut n);
    let mut k = 0i32;
    while k < n {
        let r = read_usize(v + k as usize * 4);
        write_u16(r + fifa_ranking_entry::PREVIOUS_POSITION, read_u16(r + fifa_ranking_entry::POSITION));
        write_u16(r + fifa_ranking_entry::POSITION, (k + 1) as u16);
        k += 1;
    }
    exe::crt_free(v);
}

/// qsort order of the histories: the points of b minus those of a (highest first)
/// Original: `compare_result_points_desc` (0x58e220, fifa_rankings.cpp, cdecl).
pub(crate) unsafe extern "C" fn compare_result_points_desc(a: usize, b: usize) -> i32 {
    read_i16(b) as i32 - read_i16(a) as i32
}

/// Nation's entry in the FIFA ranking table [this] (0x2c bytes each).
pub(crate) unsafe fn ranking_entry(this: usize, nation: usize) -> usize {
    read_usize(this).wrapping_add((read_usize(nation) as u32).wrapping_mul(0x2c) as usize)
}

/// Month and year of a match: Date from day of year (+0x2a) and year (+0x28), then its month.
pub(crate) unsafe fn match_month_year(fixture: Fixture) -> (u8, u16) {
    let mut d = [0u8; 8];
    let p = exe::new_date((d.as_mut_ptr()) as *mut u8 as usize, fixture.day() as u32, fixture.year() as u32);
    (exe::date_get_month(p), fixture.year())
}

/// Appends the points, month and year of the match to the national side's history, growing the array by 5 entries when
/// full.
///
/// Ret 0xc; SEH only for the local date, with an empty destructor: `FIFA_RANKINGS::append_result(nation, points,
/// fixture)` (from the international result `exe::fifa_rankings_record_match_result`, for each national side): with the count (+0xa) equal to the
/// capacity (+8), the capacity grows by 5 and the history (+4) is reallocated (`exe::crt_realloc`) or allocated (`exe::crt_malloc`) with
/// capacity × 5 bytes. The new entry, in the place of the old count: the points (16 bits), the match month (+2) and the
/// year (+3).
/// Original: `FIFA_RANKINGS::append_result` (0x58dea0, fifa_rankings.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn append_result(this: usize, nation: usize, points: u32, fixture: usize) {
    let e = ranking_entry(this, nation);
    if read_u16(e + fifa_ranking_entry::HISTORY_COUNT) == read_u16(e + 8) {
        write_u16(e + 8, read_u16(e + 8).wrapping_add(5));
        let h = read_usize(e + 4);
        let n = read_i16(e + 8) as i32 * 5;
        let new = if h != 0 {
            exe::crt_realloc(h, n as u32)
        } else {
            exe::crt_malloc(n as u32)
        };
        write_usize(e + 4, new);
    }
    let c = read_i16(e + fifa_ranking_entry::HISTORY_COUNT);
    write_i16(e + fifa_ranking_entry::HISTORY_COUNT, c.wrapping_add(1)); // cpt2: mais um resultado
    let p = read_usize(e + 4).wrapping_add(c as isize as usize * 5);
    write_u16(p, points as u16);
    let (mes, ano) = match_month_year(Fixture(fixture));
    write_u8(p + 2, mes); // cpt2: the match month
    write_u16(p + 3, ano); // cpt2: the match year
    covered!("cpt_2 result");
}

// simplification: the original may reallocate the history (does not run twice): the plan beforehand (count, capacity, points, month and
// year), the original runs and the new entry is checked; the copy takes the branch.

/// Returns the national side's strength tier from 1 to 4, by reputation and ranking position.
///
/// Ret 4: `FIFA_RANKINGS::get_nation_strength_tier(nation)` (twice per international result
/// `exe::fifa_rankings_record_match_result`): reputation (`reputation()`) below 3000 and position
/// (`fifa_ranking_entry::POSITION` of the entry, `ranking_entry`) below 50: 3; reputation below 6000 and position below
/// 15: 2; otherwise by position: below 21, 1; below 61, 2; below 101, 3; else 4.
/// Original: `FIFA_RANKINGS::get_nation_strength_tier` (0x58e190, fifa_rankings.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn get_nation_strength_tier(this: usize, nation: usize) -> u8 {
    let nation = Nation(nation);
    let rep = nation.reputation();
    let pos = || read_i16(ranking_entry(this, nation.addr()) + fifa_ranking_entry::POSITION);
    if rep < 0xbb8 && pos() < 0x32 {
        return 3;
    }
    if rep < 0x1770 && pos() < 0xf {
        return 2;
    }
    let p = pos();
    if p < 0x15 {
        1
    } else if p < 0x3d {
        2
    } else if p >= 0x65 {
        4
    } else {
        3
    }
}

/// Recalculates the scores: the year total from the best eight results and the score from the totals of this year and
/// the five before.
///
/// `FIFA_RANKINGS::recalculate_scores()` (from the update of the 18th `update_rankings`): in each nation, the sum of
/// the points of the first eight results (the history comes sorted) and that of all; with more than eight, the year
/// total (`fifa_ranking_entry::YEAR_TOTALS`) is (all × 8 / count + eight) / 2, otherwise the eight. If the date of
/// `[G_GAME_START_DATE]` is after today (`G_CURRENT_DATE`) minus 365 days (`exe::date_sub_days`), with fewer than nine
/// results (`fifa_ranking_entry::HISTORY_COUNT`) the total is (+0x18 + eight) / (count + 8) × 8 (with no results,
/// +0x18). The score (`fifa_ranking_entry::SCORE`, f32): (`YEAR_TOTALS` + 5/6 of +0x18 + 4/6 of +0x1c + 3/6 of +0x20 +
/// 2/6 of +0x24 + 1/6 of +0x28, each part truncated) × `rdata::F64_0_001`.
/// Original: `FIFA_RANKINGS::recalculate_scores` (0x58dfc0, fifa_rankings.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn recalculate_scores(this: usize) {
    let factor = read_f64(rdata::F64_0_001);
    let mut i = 0i32;
    if read_usize(G_NATION_COUNT) as i32 <= 0 {
        return;
    }
    loop {
        let e = read_usize(this) + i as usize * 0x2c;
        let count = read_i16(e + fifa_ranking_entry::HISTORY_COUNT);
        let point = |k: i8| read_i16(read_usize(e + 4).wrapping_add(k as isize as usize * 5)) as i32;
        let mut oito = 0i32;
        let mut k = 0i8;
        if count > 0 {
            loop {
                if k >= 8 {
                    break;
                }
                oito = oito.wrapping_add(point(k));
                k = k.wrapping_add(1);
                if k as i16 >= count {
                    break;
                }
            }
        }
        let mut all = oito;
        while (k as i16) < count {
            all = all.wrapping_add(point(k));
            k = k.wrapping_add(1);
        }
        let year = if count > 8 { (all.wrapping_mul(8) / count as i32 + oito) / 2 } else { oito };
        write_i32(e + fifa_ranking_entry::YEAR_TOTALS, year);
        let base = core::ptr::read_unaligned(G_GAME_START_DATE as *const [u8; 8]);
        let mut d = [0u8; 8];
        let r = exe::date_sub_days(G_CURRENT_DATE, (&mut d) as *mut [u8; 8] as usize, 0x16d);
        let (by, ry) = (u16::from_le_bytes([base[2], base[3]]), read_u16(r + 2));
        let after = by > ry || (by == ry && i16::from_le_bytes([base[0], base[1]]) > read_i16(r));
        if after && read_i16(e + fifa_ranking_entry::HISTORY_COUNT) < 9 {
            let c = read_i16(e + fifa_ranking_entry::HISTORY_COUNT);
            let v18 = read_i32(e + fifa_ranking_entry::YEAR_TOTALS + 4);
            write_i32(e + fifa_ranking_entry::YEAR_TOTALS, if c != 0 { (v18.wrapping_add(oito) / (c as i32 + 8)).wrapping_shl(3) } else { v18 });
        }
        let t = |o: usize| read_i32(e + o);
        let sum = (t(fifa_ranking_entry::YEAR_TOTALS + 0x10).wrapping_mul(2) / 6)
            .wrapping_add(t(fifa_ranking_entry::YEAR_TOTALS + 0xc).wrapping_mul(3) / 6)
            .wrapping_add(t(fifa_ranking_entry::YEAR_TOTALS + 0x8).wrapping_mul(4) / 6)
            .wrapping_add(t(fifa_ranking_entry::YEAR_TOTALS + 0x4).wrapping_mul(5) / 6)
            .wrapping_add(t(fifa_ranking_entry::YEAR_TOTALS + 0x14) / 6)
            .wrapping_add(t(fifa_ranking_entry::YEAR_TOTALS));
        write_f32(e + fifa_ranking_entry::SCORE, (sum as f64 * factor) as f32);
        i += 1;
        if i >= read_usize(G_NATION_COUNT) as i32 {
            break;
        }
    }
}

/// Returns a new array with the ranking entries of the nations that have a national side, sorted by score, and the
/// count.
///
/// Ret 4: `FIFA_RANKINGS::collect_ranked_order(&count)` (from the update of the 18th `update_rankings` and from the
/// ranking screen): a vector (`exe::crt_malloc`) of `[G_NATION_COUNT]` pointers; without it, the "Error" box (line
/// 0x1e3) and 0, without storing the count. The table entries (0x2c bytes) of the nations with a national side
/// (`nation::CONTINENT` of the nation, `nation::SIZE`-byte records in `[G_NATION_TABLE]`), sorted by score (qsort
/// `exe::crt_qsort` with `compare_ranking_score_desc`); the count goes in `count`.
/// Original: `FIFA_RANKINGS::collect_ranked_order` (0x58d610, fifa_rankings.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn collect_ranked_order(this: usize, count: *mut i32) -> usize {
    let v = exe::crt_malloc((read_usize(G_NATION_COUNT) as u32).wrapping_mul(4));
    if v == 0 {
        show_error_at(0x9c74f4, 0x1e3);
        return 0;
    }
    let nations = read_usize(G_NATION_TABLE);
    let mut n = 0usize;
    let mut i = 0usize;
    while (i as i32) < read_usize(G_NATION_COUNT) as i32 {
        if read_usize(nations + i * nation::SIZE + nation::CONTINENT) != 0 {
            write_usize(v + n * 4, read_usize(this) + i * 0x2c);
            n += 1;
        }
        i += 1;
    }
    exe::crt_qsort(v, n as u32, 4, 0x58e240);
    *count = n as i32;
    v
}

// simplification: both allocate the vector; the original runs first (its vector goes back to the caller), the copy after, and the
// the copy’s vector is freed (0x9452ca) after checking the count and the pointers.

/// qsort order of the ranking: the highest score first
/// Original: `compare_ranking_score_desc` (0x58e240, fifa_rankings.cpp, cdecl).
pub(crate) unsafe extern "C" fn compare_ranking_score_desc(a: usize, b: usize) -> i32 {
    let fa = read_f32(read_usize(a) + fifa_ranking_entry::SCORE);
    let fb = read_f32(read_usize(b) + fifa_ranking_entry::SCORE);
    if !(fa >= fb) {
        1
    } else if fa == fb {
        0
    } else {
        -1
    }
}

/// Creates the initial FIFA ranking table. Rule: each nation's points are its database strength ÷ 35, repeated as the
/// points of each of the 6 years [inference] (× 1000); the position comes from the points order.
///
/// Ret 0, `FIFA_RANKINGS::create_default_table`: the initial FIFA ranking table (0x2c-byte records, one per nation,
/// calloc `exe::crt_calloc` of `[G_NATION_COUNT]` × 0x2c in +0; out of memory: the box at line 0x2da). Each record: +0
/// the nation index; the nation's strength (`nation::FIFA_COEFFICIENT`, double, 0x122-byte nations in
/// `[G_NATION_TABLE]`) × 1/35 (`rdata::F64_0_02857142857`) gives the points (`fifa_ranking_entry::SCORE`, float) and, ×
/// 1000 (`rdata::F64_1000`, truncated), the 6 dwords `fifa_ranking_entry::YEAR_TOTALS`..+0x28 [inference: the points of
/// each of the last years]. Then the order by points (`exe::fifa_rankings_collect_ranked_order`(this, &count),
/// thiscall, the sorted list of the nations with a continent) gives the position:
/// `fifa_ranking_entry::PREVIOUS_POSITION` = the previous position (`fifa_ranking_entry::POSITION`) and `POSITION` = 1,
/// 2, 3...; the list is freed.
/// Original: `FIFA_RANKINGS::create_default_table` (0x58dd50, fifa_rankings.cpp, thiscall, ret 0).
pub(crate) unsafe extern "thiscall" fn create_default_table(this: usize) {
    let t = exe::crt_calloc(read_u32(G_NATION_COUNT), 0x2c);
    write_usize(this, t);
    if t == 0 {
        show_error_at(0x9c74f4, 0x2da);
        return;
    }
    let c1 = read_f64(rdata::F64_0_02857142857);
    let c2 = read_f64(rdata::F64_1000);
    let mut k = 0i32;
    while k < read_u32(G_NATION_COUNT) as i32 {
        let r = t + 0x2c * k as usize;
        write_i32(r, k);
        let a = read_f64(read_u32(G_NATION_TABLE) as usize + 0x122 * k as usize + nation::FIFA_COEFFICIENT) * c1;
        let p = (a * c2) as i32;
        for j in 0..6 {
            write_i32(r + fifa_ranking_entry::YEAR_TOTALS + 4 * j, p);
        }
        write_f32(r + fifa_ranking_entry::SCORE, a as f32);
        k += 1;
    }
    let mut n = 0i32;
    let l = exe::fifa_rankings_collect_ranked_order(this, &mut n);
    for i in 0..n.max(0) as usize {
        let r = read_u32(l + 4 * i) as usize;
        write_u16(r + fifa_ranking_entry::PREVIOUS_POSITION, read_u16(r + fifa_ranking_entry::POSITION));
        write_u16(r + fifa_ranking_entry::POSITION, (i + 1) as u16);
    }
    exe::crt_free(l);
}

/// Writes the FIFA ranking table into fifa_rankings.dat of the saved game's archive, as `fifa_rankings_load_dat` reads
/// it: the file opened for writing (`exe::zopen`(archive, name, 1, 0x16, 4); none: the box at line 0x299); the table,
/// `G_NATION_COUNT` entries of 0x2c bytes in one write (short: line 0x2a0); for each nation the results count
/// (`fifa_ranking_entry::HISTORY_COUNT`, 2 bytes; short: line 0x2aa) and the history (`HISTORY`, count × 5 bytes, a
/// write even when the count is 0; short: line 0x2b1); the rollover month (`fifa_rankings_fields::ROLLOVER_MONTH`, 1
/// byte; line 0x2b9) and the date of the last update (`LAST_UPDATE_DATE`, 8 bytes; line 0x2c0); then the file closed
/// (`FN_ZCLOSE`), whose result it returns. Every write is `exe::zwrite`(source, size, count, file), cdecl.
///
/// Defect of the original: after an error box the file is left open (no zclose) and the routine returns what the box
/// left in eax (the copy returns 0 there).
/// Original: `FIFA_RANKINGS::save_dat` (0x58dae0, fifa_rankings.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn fifa_rankings_save_dat(this: usize, archive: usize) -> u32 {
    let mut file = exe::zopen(archive, FIFA_RANKINGS_DAT, 1, 0x16, 4);
    if file == 0 {
        show_error_at(FIFA_RANKINGS_CPP, 0x299);
        return 0;
    }
    let nations = read_i32(G_NATION_COUNT);
    if exe::zwrite(read_usize(this), 0x2c, nations as u32, file) != nations as u32 {
        show_error_at(FIFA_RANKINGS_CPP, 0x2a0);
        return 0;
    }
    let mut i = 0i32;
    while i < read_i32(G_NATION_COUNT) {
        let e = read_usize(this) + i as usize * 0x2c;
        if exe::zwrite(e + fifa_ranking_entry::HISTORY_COUNT, 2, 1, file) != 1 {
            show_error_at(FIFA_RANKINGS_CPP, 0x2aa);
            return 0;
        }
        let count = read_i16(e + fifa_ranking_entry::HISTORY_COUNT) as i32;
        if exe::zwrite(read_usize(e + fifa_ranking_entry::HISTORY), 5, count as u32, file) as i32 != read_i16(read_usize(this) + i as usize * 0x2c + fifa_ranking_entry::HISTORY_COUNT) as i32 {
            show_error_at(FIFA_RANKINGS_CPP, 0x2b1);
            return 0;
        }
        i += 1;
    }
    if exe::zwrite(this + fifa_rankings_fields::ROLLOVER_MONTH, 1, 1, file) != 1 {
        show_error_at(FIFA_RANKINGS_CPP, 0x2b9);
        return 0;
    }
    if exe::zwrite(this + fifa_rankings_fields::LAST_UPDATE_DATE, 8, 1, file) != 1 {
        show_error_at(FIFA_RANKINGS_CPP, 0x2c0);
        return 0;
    }
    covered!("cx04_3 fifa rankings saved");
    zclose_result(&mut file)
}

/// Reads the FIFA ranking table from fifa_rankings.dat of the saved game's archive (the constructor's load): the file
/// opened for reading (`exe::zopen`(archive, name, 0, 0x16, 4); none: the box at line 0x23a); the table allocated
/// (`exe::crt_malloc` of `G_NATION_COUNT` × 0x2c, into +0; none: line 0x242) and read in one go (short: line 0x249);
/// for each nation the saved results count into `fifa_ranking_entry::HISTORY_CAPACITY` (2 bytes; short: line 0x253),
/// copied to `HISTORY_COUNT`; with no results the history pointer is cleared, otherwise the history is allocated
/// (count × 5 bytes, into `HISTORY`; none: line 0x261) and read (short: line 0x268); then the rollover month (1 byte;
/// line 0x276) and the date of the last update (8 bytes; line 0x27d). Every read is `exe::zread`(dest, size, count,
/// file), cdecl. Closes the file (`exe::zclose`) and returns 1; after an error box, 0.
///
/// Defect of the original: after an error box the file is left open (no zclose).
/// Original: `FIFA_RANKINGS::load_dat` (0x58d7a0, fifa_rankings.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn fifa_rankings_load_dat(this: usize, archive: usize) -> u32 {
    let mut file = exe::zopen(archive, FIFA_RANKINGS_DAT, 0, 0x16, 4);
    if file == 0 {
        show_error_at(FIFA_RANKINGS_CPP, 0x23a);
        return 0;
    }
    let table = exe::crt_malloc((read_i32(G_NATION_COUNT) * 0x2c) as u32);
    write_usize(this, table);
    if table == 0 {
        show_error_at(FIFA_RANKINGS_CPP, 0x242);
        return 0;
    }
    let nations = read_i32(G_NATION_COUNT);
    if exe::zread(table, 0x2c, nations as u32, file) != read_i32(G_NATION_COUNT) as u32 {
        show_error_at(FIFA_RANKINGS_CPP, 0x249);
        return 0;
    }
    let mut i = 0i32;
    while i < read_i32(G_NATION_COUNT) {
        let e = read_usize(this) + i as usize * 0x2c;
        if exe::zread(e + fifa_ranking_entry::HISTORY_CAPACITY, 2, 1, file) != 1 {
            show_error_at(FIFA_RANKINGS_CPP, 0x253);
            return 0;
        }
        write_i16(e + fifa_ranking_entry::HISTORY_COUNT, read_i16(e + fifa_ranking_entry::HISTORY_CAPACITY));
        let count = read_i16(e + fifa_ranking_entry::HISTORY_CAPACITY);
        if count == 0 {
            write_usize(e + fifa_ranking_entry::HISTORY, 0);
        } else {
            let history = exe::crt_malloc((count as i32 * 5) as u32);
            write_usize(e + fifa_ranking_entry::HISTORY, history);
            if history == 0 {
                show_error_at(FIFA_RANKINGS_CPP, 0x261);
                return 0;
            }
            if exe::zread(history, 5, count as i32 as u32, file) as i32 != read_i16(e + fifa_ranking_entry::HISTORY_CAPACITY) as i32 {
                show_error_at(FIFA_RANKINGS_CPP, 0x268);
                return 0;
            }
        }
        i += 1;
    }
    if exe::zread(this + fifa_rankings_fields::ROLLOVER_MONTH, 1, 1, file) != 1 {
        show_error_at(FIFA_RANKINGS_CPP, 0x276);
        return 0;
    }
    if exe::zread(this + fifa_rankings_fields::LAST_UPDATE_DATE, 8, 1, file) != 1 {
        show_error_at(FIFA_RANKINGS_CPP, 0x27d);
        return 0;
    }
    covered!("cx04_3 fifa rankings loaded");
    exe::zclose(&mut file);
    1
}

/// Comparer for `fifa_rankings_save_dat`: it writes the saved game; only the original runs (the save proof).
pub(crate) unsafe extern "thiscall" fn compare_fifa_rankings_save_dat(this: usize, archive: usize) -> u32 {
    original_fn::<unsafe extern "thiscall" fn(usize, usize) -> u32>(IDX_FIFA_RANKINGS_SAVE_DAT)(this, archive)
}

/// Comparer for `fifa_rankings_load_dat`: it opens and reads the archive (it cannot run twice); only the original, with
/// the plan when it returns 1: a table, and in each nation the results count equal to the capacity, with a history
/// exactly when the count is not 0.
pub(crate) unsafe extern "thiscall" fn compare_fifa_rankings_load_dat(this: usize, archive: usize) -> u32 {
    let r = original_fn::<unsafe extern "thiscall" fn(usize, usize) -> u32>(IDX_FIFA_RANKINGS_LOAD_DAT)(this, archive);
    if r != 1 {
        return r;
    }
    let table = read_usize(this);
    let bad = (0..read_i32(G_NATION_COUNT)).find(|&i| {
        let e = table + i as usize * 0x2c;
        let count = read_i16(e + fifa_ranking_entry::HISTORY_COUNT);
        count != read_i16(e + fifa_ranking_entry::HISTORY_CAPACITY) || (count == 0) != (read_usize(e + fifa_ranking_entry::HISTORY) == 0)
    });
    SCOREBOARD.record(table != 0 && bad.is_none(), || format!("fifa_rankings_load_dat({:#x}): table {:#x}, nation {:?} with count and capacity apart", this, table, bad));
    r
}

/// zclose (`FN_ZCLOSE`, cdecl) with the value it leaves in eax, which the save passes on.
pub(crate) unsafe fn zclose_result(file: *mut usize) -> u32 {
    let f: unsafe extern "C" fn(*mut usize) -> u32 = core::mem::transmute(FN_ZCLOSE);
    f(file)
}

/// The file of the FIFA ranking table inside the saved game's archive.
pub(crate) const FIFA_RANKINGS_DAT: usize = 0x9c752c; // "fifa_rankings.dat"

/// fifa_rankings.cpp, for the error boxes.
pub(crate) const FIFA_RANKINGS_CPP: usize = 0x9c74f4;

/// Builds the FIFA ranking: its date (+5) defaulted and then set to the game start date (`G_GAME_START_DATE`), whose
/// month goes to +4; from a saved game's archive the table is loaded (`FIFA_RANKINGS::load_dat`), and when that fails,
/// or for a new game, the default table is made (`FIFA_RANKINGS::create_default_table`). Returns `this`.
/// Original: `FIFA_RANKINGS::FIFA_RANKINGS` (0x58cea0, fifa_rankings.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn new_fifa_rankings(this: usize, archive: usize) -> usize {
    exe::date_date_54a110(this + 5); // +5: the date of the last update
    write_u8(this + 4, exe::date_get_month(G_GAME_START_DATE)); // +4: the rollover month
    let mut copy = [0u8; 8];
    exe::date_operator_3d(this + 5, copy.as_mut_ptr() as usize, G_GAME_START_DATE);
    let load: unsafe extern "thiscall" fn(usize, usize) -> u32 = core::mem::transmute(FN_FIFA_RANKINGS_LOAD_DAT);
    if archive == 0 || load(this, archive) == 0 {
        create_default_table(this);
    }
    this
}

/// Scores a finished international match for the FIFA ranking: each national side gets its points appended to its
/// history (`FIFA_RANKINGS::append_result`; see `fifa_result_points`). A competition the ranking does not know shows
/// the error box (fifa_rankings.cpp 0xde) and nothing is appended.
/// Original: `FIFA_RANKINGS::record_match_result` (0x58cf70, fifa_rankings.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn fifa_record_match_result(this: usize, fixture: usize) {
    match fifa_result_points(this, Fixture(fixture)) {
        Ok(Some(points)) => {
            for (nation, p) in points {
                append_result(this, nation, p, fixture);
            }
        }
        Ok(None) => {}
        Err(()) => show_error_at(0x9c74f4, 0xde), // fifa_rankings.cpp
    }
}

/// Comparer for `new_fifa_rankings`: only the original runs (it allocates or loads the table); it checks the month and
/// the date it leaves (the game start date).
pub(crate) unsafe extern "thiscall" fn compare_new_fifa_rankings(this: usize, archive: usize) -> usize {
    let r = original_fn::<unsafe extern "thiscall" fn(usize, usize) -> usize>(IDX_NEW_FIFA_RANKINGS)(this, archive);
    // with an archive, load_dat overwrites the date at +5 with the saved one (a save load is not a game start)
    let date = archive != 0 || core::slice::from_raw_parts((this + 5) as *const u8, 8) == core::slice::from_raw_parts(G_GAME_START_DATE as *const u8, 8);
    let month = read_u8(this + 4) == exe::date_get_month(G_GAME_START_DATE);
    SCOREBOARD.record(r == this && date && month && read_usize(this) != 0,
        || format!("new_fifa_rankings(archive {:#x}): date {} month {} table {:#x}", archive, date, month, read_usize(this)));
    r
}

/// Comparer for `fifa_record_match_result`: the history may be reallocated (it does not run twice), so the copy plans
/// the points beforehand, the original runs and each nation's new last entry (`fifa_ranking_entry::HISTORY_COUNT`, 5
/// bytes an entry at +4) must hold the planned points; with no points planned the counts must not change.
pub(crate) unsafe extern "thiscall" fn compare_fifa_record_match_result(this: usize, fixture: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize)>(IDX_FIFA_RECORD_MATCH_RESULT);
    let plan = fifa_result_points(this, Fixture(fixture));
    let Ok(Some(points)) = plan else {
        return o(this, fixture);
    };
    let before = points.map(|(n, _)| read_i16(ranking_entry(this, n) + fifa_ranking_entry::HISTORY_COUNT));
    o(this, fixture);
    for (k, &(nation, p)) in points.iter().enumerate() {
        let e = ranking_entry(this, nation);
        let count = read_i16(e + fifa_ranking_entry::HISTORY_COUNT);
        let last = read_u16(read_usize(e + 4).wrapping_add((count as isize as usize).wrapping_sub(1).wrapping_mul(5)));
        SCOREBOARD.record(count == before[k].wrapping_add(1) && last == p as u16,
            || format!("fifa_record_match_result(fixture {:#x}) nation {}: original {} points (count {}), rust {}", fixture, read_usize(nation), last, count, p as u16));
    }
}

/// Builds a list kept in a file: the path copied (`_strdup`) to +0 and the record size to +4. Without memory for the
/// path, the error box (file_llist.CPP 0x2c) and the game ends. Returns `this`.
/// Original: `FILE_LLIST::FILE_LLIST` (0x58e280, file_llist.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn new_file_llist(this: usize, path: usize, record_size: u32) -> usize {
    let copy = exe::at_952f5b(path as *const u8); // _strdup
    write_usize(this, copy); // +0: the file's path
    if copy == 0 {
        fatal_error_at(FILE_LLIST_CPP, 0x2c);
    }
    write_u32(this + 4, record_size); // +4: the record size
    this
}

/// Appends a record to the list kept in the file at +0 (records of the size at +4, each followed by the offset of the
/// next one, -1 at the end), given the offsets of the first and the last node.
///
/// An empty list (both -1): the file is opened to append ("ab"; failing: "Cannot append to file", 0x58, Disk I/O); the
/// record and -1 go at its end, which becomes the first and the last offset. A first node and no last: the record
/// overwrites the first node ("r+b") and the last becomes the first. Otherwise, after the last record ("r+b") the next
/// offset is read: a next node that is already there (not negative) gets the record and becomes the last; else the
/// record and -1 go at the end of the file, the last node's next offset points to it and it becomes the last. Each
/// failure shows its box (Disk Space; the read of the next offset Disk I/O) and closes the file, except a failed open.
/// Defect of the original: when the seek to the last node fails (0xa8) the file is left open.
/// Original: `FILE_LLIST::add_node` (0x58e340, file_llist.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn file_llist_add_node(this: usize, first: *mut i32, last: *mut i32, record: usize) {
    let (path, size) = (read_usize(this), read_u32(this + 4));
    if let Some((f, l)) = crate::history_files::add(&c_string_bytes(path), *first, *last, core::slice::from_raw_parts(record as *const u8, size as usize)) {
        (*first, *last) = (f, l);
        return;
    }
    let ds = FILE_LLIST_DISK_SPACE;
    if *first == -1 && *last == -1 {
        let f = exe::crt_fopen(path, 0x9c79b0); // "ab"
        if f == 0 {
            return file_llist_fail(0x58, 0x9c7980, FILE_LLIST_DISK_IO, 0); // "Cannot append to file"
        }
        exe::crt_fseek(f, 0, 2);
        let end = exe::crt_ftell(f);
        *last = end;
        *first = end;
        if exe::crt_fwrite(record, size, 1, f) != 1 {
            return file_llist_fail(0x65, 0x9c7880, ds, f); // "Cannot write record"
        }
        if !file_llist_write_offset(f, -1) {
            return file_llist_fail(0x6e, 0x9c784c, ds, f); // "Cannot write next offset"
        }
        exe::crt_fclose(f);
        return;
    }
    let f = exe::crt_fopen(path, 0x9c7848); // "r+b"
    if *last == -1 {
        if f == 0 {
            return file_llist_fail(0x7f, 0x9c781c, ds, 0); // "Cannot open file"
        }
        if exe::crt_fseek(f, *first, 0) != 0 {
            return file_llist_fail(0x86, 0x9c77e8, ds, f); // "Cannot seek to first node"
        }
        if exe::crt_fwrite(record, size, 1, f) != 1 {
            return file_llist_fail(0x8e, 0x9c77bc, ds, f); // "Cannot write data"
        }
        *last = *first;
        exe::crt_fclose(f);
        return;
    }
    if f == 0 {
        return file_llist_fail(0xa1, 0x9c781c, ds, 0); // "Cannot open file"
    }
    if exe::crt_fseek(f, *last, 0) != 0 {
        return file_llist_fail(0xa8, 0x9c7788, ds, 0); // "Cannot seek to last offset" (the defect: left open)
    }
    exe::crt_fseek(f, size as i32, 1);
    let mut next = -1i32;
    if exe::crt_fread(&mut next as *mut i32 as usize, 4, 1, f) != 1 {
        return file_llist_fail(0xb1, 0x9c764c, FILE_LLIST_DISK_IO, f); // "Could not read next offset"
    }
    if next > -1 {
        covered!("sbA_5 add_node reuses the next slot");
        if exe::crt_fseek(f, next, 0) != 0 {
            return file_llist_fail(0xbc, 0x9c7614, ds, f); // "Could not seek to next record"
        }
        if exe::crt_fwrite(record, size, 1, f) != 1 {
            return file_llist_fail(0xc4, 0x9c75e4, ds, f); // "Could not write data"
        }
        *last = next;
        exe::crt_fclose(f);
        return;
    }
    exe::crt_fseek(f, 0, 2);
    let end = exe::crt_ftell(f);
    if exe::crt_fwrite(record, size, 1, f) != 1 {
        return file_llist_fail(0xdb, 0x9c75e4, ds, f); // "Could not write data"
    }
    if !file_llist_write_offset(f, -1) {
        return file_llist_fail(0xe2, 0x9c75ac, ds, f); // "Could not write next offset"
    }
    exe::crt_fseek(f, (*last).wrapping_add(size as i32), 0);
    if !file_llist_write_offset(f, end) {
        return file_llist_fail(0xec, 0x9c756c, ds, f); // "Could not write offset of new record"
    }
    *last = end;
    exe::crt_fclose(f);
}

/// Appends every record of an in-memory list (`LLIST`, from its head) to the list kept in the file, like
/// `file_llist_add_node` one by one, but with the file open once.
///
/// An empty in-memory list does nothing. An empty file list: appended ("ab"; failing, 0x132), each record followed by
/// the offset of the next (its position + 4, -1 after the last), the first offset the old end and the last the last
/// record's. A first node and no last: the in-memory head overwrites the first node, the last becomes the first, the
/// head is removed from the in-memory list (`LLIST::remove`) and the rest goes in again. Otherwise, for each record:
/// after the last node the next offset is read; a next node that is there (not -1) gets the record, becomes the last
/// and its next offset is set to -1; else the record and -1 go at the end and the last node points to it. Failures as
/// in `file_llist_add_node` (Disk Space; the read of the next offset Disk I/O), closing the file except a failed open.
/// Defect of the original: when the seek to the last node fails (0x1a3) the file is left open.
/// Original: `FILE_LLIST::add_node_list` (0x58e9b0, file_llist.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn file_llist_add_node_list(this: usize, first: *mut i32, last: *mut i32, list: usize) {
    write_u32(list + llist::CURSOR, read_u32(list + llist::HEAD));
    if exe::llist_get_next(list) == 0 {
        return;
    }
    write_u32(list + llist::CURSOR, read_u32(list + llist::HEAD));
    let (path, size) = (read_usize(this), read_u32(this + 4));
    let ds = FILE_LLIST_DISK_SPACE;
    if *first == -1 && *last == -1 {
        let f = exe::crt_fopen(path, 0x9c79b0); // "ab"
        if f == 0 {
            return file_llist_fail(0x132, 0x9c7980, ds, 0); // "Cannot append to file"
        }
        exe::crt_fseek(f, 0, 2);
        *first = exe::crt_ftell(f);
        let mut node = exe::llist_get_next(list);
        while node != 0 {
            *last = exe::crt_ftell(f);
            if exe::crt_fwrite(node, size, 1, f) != 1 {
                return file_llist_fail(0x146, 0x9c7880, ds, f); // "Cannot write record"
            }
            let after = exe::llist_get_next(list);
            let next = if after != 0 { exe::crt_ftell(f) + 4 } else { -1 };
            if !file_llist_write_offset(f, next) {
                return file_llist_fail(0x15d, 0x9c784c, ds, f); // "Cannot write next offset"
            }
            node = after;
        }
        exe::crt_fclose(f);
        return;
    }
    if *last == -1 {
        let f = exe::crt_fopen(path, 0x9c7848); // "r+b"
        if f == 0 {
            return file_llist_fail(0x16f, 0x9c781c, ds, 0); // "Cannot open file"
        }
        if exe::crt_fseek(f, *first, 0) != 0 {
            return file_llist_fail(0x176, 0x9c77e8, ds, f); // "Cannot seek to first node"
        }
        let node = exe::llist_get_next(list);
        if exe::crt_fwrite(node, size, 1, f) != 1 {
            return file_llist_fail(0x181, 0x9c77bc, ds, f); // "Cannot write data"
        }
        *last = *first;
        exe::crt_fclose(f);
        exe::llist_remove(list, node);
        return file_llist_add_node_list(this, first, last, list);
    }
    let f = exe::crt_fopen(path, 0x9c7848); // "r+b"
    if f == 0 {
        return file_llist_fail(0x199, 0x9c781c, ds, 0); // "Cannot open file"
    }
    let mut node = exe::llist_get_next(list);
    while node != 0 {
        if exe::crt_fseek(f, *last, 0) != 0 {
            return file_llist_fail(0x1a3, 0x9c7788, ds, 0); // "Cannot seek to last offset" (the defect: left open)
        }
        exe::crt_fseek(f, size as i32, 1);
        let mut next = -1i32;
        if exe::crt_fread(&mut next as *mut i32 as usize, 4, 1, f) != 1 {
            return file_llist_fail(0x1ac, 0x9c764c, FILE_LLIST_DISK_IO, f); // "Could not read next offset"
        }
        if next != -1 {
            if exe::crt_fseek(f, next, 0) != 0 {
                return file_llist_fail(0x1b7, 0x9c7614, ds, f); // "Could not seek to next record"
            }
            if exe::crt_fwrite(node, size, 1, f) != 1 {
                return file_llist_fail(0x1bf, 0x9c75e4, ds, f); // "Could not write data"
            }
            *last = next;
            if !file_llist_write_offset(f, -1) {
                return file_llist_fail(0x1cb, 0x9c75ac, ds, f); // "Could not write next offset"
            }
        } else {
            exe::crt_fseek(f, 0, 2);
            let end = exe::crt_ftell(f);
            if exe::crt_fwrite(node, size, 1, f) != 1 {
                return file_llist_fail(0x1dc, 0x9c75e4, ds, f); // "Could not write data"
            }
            if !file_llist_write_offset(f, -1) {
                return file_llist_fail(0x1e3, 0x9c75ac, ds, f); // "Could not write next offset"
            }
            exe::crt_fseek(f, (*last).wrapping_add(size as i32), 0);
            if !file_llist_write_offset(f, end) {
                return file_llist_fail(0x1ed, 0x9c756c, ds, f); // "Could not write offset of new record"
            }
            *last = end;
        }
        node = exe::llist_get_next(list);
    }
    exe::crt_fclose(f);
}

/// Comparer for `new_file_llist`: only the original runs (it copies the path); it checks the copy and the size.
pub(crate) unsafe extern "thiscall" fn compare_new_file_llist(this: usize, path: usize, record_size: u32) -> usize {
    let r = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32) -> usize>(IDX_NEW_FILE_LLIST)(this, path, record_size);
    let copy = read_usize(this);
    let same = copy != 0 && core::ffi::CStr::from_ptr(copy as *const core::ffi::c_char) == core::ffi::CStr::from_ptr(path as *const core::ffi::c_char);
    SCOREBOARD.record(r == this && same && read_u32(this + 4) == record_size,
        || format!("new_file_llist(size {}): path copied {}, size {}", record_size, same, read_u32(this + 4)));
    r
}

/// Comparer for `file_llist_add_node`: the file changes (it does not run twice), so only the original runs; it checks
/// that the record it was given is in the file at the new last offset.
pub(crate) unsafe extern "thiscall" fn compare_file_llist_add_node(this: usize, first: *mut i32, last: *mut i32, record: usize) {
    original_fn::<unsafe extern "thiscall" fn(usize, *mut i32, *mut i32, usize)>(IDX_FILE_LLIST_ADD_NODE)(this, first, last, record);
    let wanted = core::slice::from_raw_parts(record as *const u8, read_u32(this + 4) as usize);
    let found = file_llist_read_back(this, *last);
    SCOREBOARD.record(found == wanted, || format!("file_llist_add_node: the record at the last offset {} is not the one given", *last));
}

/// Comparer for `file_llist_add_node_list`: only the original runs (the file changes and the head may be removed from
/// the in-memory list); it checks that the in-memory list's last record is in the file at the new last offset.
pub(crate) unsafe extern "thiscall" fn compare_file_llist_add_node_list(this: usize, first: *mut i32, last: *mut i32, list: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, *mut i32, *mut i32, usize)>(IDX_FILE_LLIST_ADD_NODE_LIST);
    let size = read_u32(this + 4) as usize;
    write_u32(list + llist::CURSOR, read_u32(list + llist::HEAD));
    let mut tail = Vec::new();
    loop {
        let n = exe::llist_get_next(list);
        if n == 0 {
            break;
        }
        tail = core::slice::from_raw_parts(n as *const u8, size).to_vec();
    }
    o(this, first, last, list);
    if !tail.is_empty() {
        let found = file_llist_read_back(this, *last);
        SCOREBOARD.record(found == tail, || format!("file_llist_add_node_list: the last record at offset {} is not the list's last", *last));
    }
}

/// Marks a file list as having no last node: -1 into the last offset (the first is not read).
/// Original: `FILE_LLIST::reset_last_offset` (0x58f110, file_llist.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn file_llist_reset_last_offset(_this: usize, _first: *mut i32, last: *mut i32) -> usize {
    *last = -1;
    last as usize // eax = `last` (0x58f110): the history resets return it (batch 357's real game)
}

/// Reads a chain of records from the file into a new in-memory list (`LLIST`, 0xe bytes, `operator new`): from the
/// first offset, each record (`LLIST::add_tail` with the record size) and then its next offset, until -1 or the record
/// at the last offset; a single-node chain (first = last) reads only the first. A last offset of -1 gives 0 (the entry
/// test reads the second argument, `[esp+0x14]` after three pushes: batch 360's real game, a chain with a first offset
/// and last -1 read by the copy and not by the original), whatever the first. A record
/// buffer that cannot be allocated: "Could not allocate memory" (0x21f, Memory Allocation Error) and 0; the file that
/// does not open ("rb"; 0x22a) or a record that cannot be read (0x236, 0x250): the Disk I/O box, the file closed, the
/// list destroyed and freed, and 0. The buffer is freed at the end.
/// Original: `FILE_LLIST::get_nodes` (0x58f120, file_llist.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn file_llist_get_nodes(this: usize, first: i32, last: i32) -> usize {
    if last == -1 {
        return 0;
    }
    let size = read_u32(this + 4);
    let buf = exe::crt_malloc(size);
    if buf == 0 {
        file_llist_fail(0x21f, 0x9c7a14, (0x9a8108, 0x9a7ff8), 0); // "Could not allocate memory"
        return 0;
    }
    let mem = exe::crt_operator_new(0xe);
    let list = if mem != 0 { exe::new_llist(mem) } else { 0 };
    let give_up = || {
        if list != 0 {
            exe::drop_llist(list);
            exe::crt_operator_delete(list);
        }
        exe::crt_free(buf);
        0
    };
    if let Some(records) = crate::history_files::chain(&c_string_bytes(read_usize(this)), size as usize, first, last) {
        for r in &records {
            exe::llist_add_tail(list, r.as_ptr() as usize, size & 0xffff);
        }
        exe::crt_free(buf);
        return list;
    }
    let f = exe::crt_fopen(read_usize(this), 0x98f928); // "rb"
    if f == 0 {
        file_llist_fail(0x22a, 0x9c79e4, FILE_LLIST_DISK_IO, 0); // "Could not open file"
        return give_up();
    }
    exe::crt_fseek(f, first, 0);
    if exe::crt_fread(buf, size, 1, f) != 1 {
        file_llist_fail(0x236, 0x9c79b4, FILE_LLIST_DISK_IO, f); // "Could not read data"
        return give_up();
    }
    // simplification: the original adds the size as a word with leftovers above it (add_tail reads the word)
    exe::llist_add_tail(list, buf, size & 0xffff);
    // simplification: a failed read of the offset leaves the original's local unset; the copy reads -1
    let mut next = -1i32;
    exe::crt_fread(&mut next as *mut i32 as usize, 4, 1, f);
    while next != -1 && first != last {
        exe::crt_fseek(f, next, 0);
        if exe::crt_fread(buf, size, 1, f) != 1 {
            file_llist_fail(0x250, 0x9c79b4, FILE_LLIST_DISK_IO, f); // "Could not read data"
            return give_up();
        }
        exe::llist_add_tail(list, buf, size & 0xffff);
        if next == last {
            break;
        }
        exe::crt_fread(&mut next as *mut i32 as usize, 4, 1, f);
    }
    exe::crt_fclose(f);
    exe::crt_free(buf);
    list
}

/// Comparer for `file_llist_reset_last_offset`: the original on the offset, the copy on a local copy of it.
pub(crate) unsafe extern "thiscall" fn compare_file_llist_reset_last_offset(this: usize, first: *mut i32, last: *mut i32) -> usize {
    let mut copy = *last;
    let r = original_fn::<unsafe extern "thiscall" fn(usize, *mut i32, *mut i32) -> usize>(IDX_FILE_LLIST_RESET_LAST_OFFSET)(this, first, last);
    let n = file_llist_reset_last_offset(this, first, &mut copy);
    // the copy writes a local: its eax is that local's address, the original's is `last`
    SCOREBOARD.record(copy == *last && r == last as usize && n == &mut copy as *mut i32 as usize, || format!("file_llist_reset_last_offset: original {} rust {}, eax {:#x}", *last, copy, r));
    r
}

/// Comparer for `file_llist_get_nodes`: both read the file; the lists must hold the same records in the same order
/// (the copy's list is then destroyed and freed).
pub(crate) unsafe extern "thiscall" fn compare_file_llist_get_nodes(this: usize, first: i32, last: i32) -> usize {
    let r = original_fn::<unsafe extern "thiscall" fn(usize, i32, i32) -> usize>(IDX_FILE_LLIST_GET_NODES)(this, first, last);
    let n = file_llist_get_nodes(this, first, last);
    let size = read_u32(this + 4) as usize;
    let records = |l: usize| {
        let mut v = Vec::new();
        if l != 0 {
            let cursor = read_u32(l + llist::CURSOR);
            write_u32(l + llist::CURSOR, read_u32(l + llist::HEAD));
            loop {
                let d = exe::llist_get_next(l);
                if d == 0 {
                    break;
                }
                v.push(core::slice::from_raw_parts(d as *const u8, size).to_vec());
            }
            write_u32(l + llist::CURSOR, cursor);
        }
        v
    };
    let (ro, rn) = (records(r), records(n));
    SCOREBOARD.record((r == 0) == (n == 0) && ro == rn,
        || {
            let p = read_usize(this);
            let name = core::ffi::CStr::from_ptr(p as *const core::ffi::c_char).to_string_lossy().into_owned();
            format!("file_llist_get_nodes(first {}, last {}): original {} records, rust {} ({}, list {:#x})", first, last, ro.len(), rn.len(), name, r)
        });
    if n != 0 {
        exe::drop_llist(n);
        exe::crt_operator_delete(n);
    }
    r
}

/// The FIFA points of an international result for both national sides, before they are appended: `Ok(None)` when the
/// result does not count, `Err(())` for a competition the ranking does not know.
///
/// It counts only with both clubs' nations in a continent and a competition. The weight F is 1, or the continent's
/// (+0xbe, double) when both nations are in the same one. The competition's weight W: 1.5 for the World Cup
/// (`KEY_CLUB_COMP_FIFA_WORLD_CUP`); 1.25 when `comp_active_key_nation_of_fixture` gives 0; for a finals competition
/// (`national_teams_is_finals_comp`, with a continent) 1.25 for the World Cup or the European Championship
/// (`KEY_CLUB_COMP_EUROPEAN_FOOTBALL_CHAMPIONSHIP`) and else 1.1; 1.1 when the key nation is 1 or for a finals
/// competition without a continent; 1 for a friendly (`Friendly::is_friendly_competition`); else unknown. The base points
/// (home, away) by the strength tiers (`FIFA_RANKINGS::get_nation_strength_tier`; the home tier minus 1 above the
/// away one is 2, the away minus 1 above the home -2, then 1, 0 or -1) and the result (after extra time when played):
/// see the table in the code. Each base b becomes b + goals (at most 5) × 0.2 × b × 0.3 (f32); the away side gets
/// 0.3 more when the stadium's city is in the home club's nation. Home = W × F × home (not negative), away = f32(W × F)
/// × away (f32, not negative); a home nation of reputation under 3500 caps home at 3 and lifts away to 2.5; an away
/// nation under 3500 caps away at 3 and lifts home to 2.5. The points are × 1000, truncated.
pub(crate) unsafe fn fifa_result_points(this: usize, fixture: Fixture) -> Result<Option<[(usize, u32); 2]>, ()> {
    let (home, away) = (fixture.home_club(), fixture.away_club());
    let (hn, an) = (home.nation(), away.nation());
    if hn.is_null() || hn.continent() == 0 || an.is_null() || an.continent() == 0 || fixture.competition().is_null() {
        return Ok(None);
    }
    let comp = fixture.competition();
    let f = if hn.continent() == an.continent() { read_f64(hn.continent() + continent::REGIONAL_STRENGTH) } else { 1.0 }; // the continent's weight
    let th = get_nation_strength_tier(this, hn.addr()) as i8 as i32;
    let ta = get_nation_strength_tier(this, an.addr()) as i8 as i32;
    let code = if th - 1 > ta {
        2
    } else if ta - 1 > th {
        -2
    } else if ta < th {
        1
    } else if ta == th {
        0
    } else {
        -1
    };
    let (hg, ag) = if fixture.home_goals_extra_time() == -1 {
        (fixture.home_goals(), fixture.away_goals())
    } else {
        (fixture.home_goals_extra_time(), fixture.away_goals_extra_time())
    };
    let id = read_i32(comp.addr());
    let w = if id == read_i32(KEY_CLUB_COMP_FIFA_WORLD_CUP) {
        read_f64(rdata::F64_1_5)
    } else if exe::comp_active_key_nation_of_fixture(comp, 0usize) == 0 {
        read_f64(rdata::F64_1_25)
    } else if comp.continent() != 0 && exe::national_teams_is_finals_comp(read_usize(G_NATIONAL_TEAMS), comp) != 0 {
        if id == read_i32(KEY_CLUB_COMP_FIFA_WORLD_CUP) || id == read_i32(KEY_CLUB_COMP_EUROPEAN_FOOTBALL_CHAMPIONSHIP) {
            read_f64(rdata::F64_1_25)
        } else {
            read_f64(rdata::F64_1_1)
        }
    } else if exe::comp_active_key_nation_of_fixture(comp, 0usize) == 1
        || (comp.continent() == 0 && exe::national_teams_is_finals_comp(read_usize(G_NATIONAL_TEAMS), comp) != 0) {
        read_f64(rdata::F64_1_1)
    } else if exe::friendly_is_friendly_competition(read_usize(G_FRIENDLY), comp) != 0 {
        read_f64(rdata::F64_1)
    } else {
        return Err(());
    };
    // (away, home) base points by the tier code and the result
    let (away_base, home_base): (f32, f32) = match (code, hg.cmp(&ag)) {
        (2, core::cmp::Ordering::Greater) => (1.0, 1.0),
        (2, core::cmp::Ordering::Equal) => (2.0, 0.0),
        (2, core::cmp::Ordering::Less) => (3.0, -1.0),
        (1, core::cmp::Ordering::Greater) => (0.1, 1.9),
        (1, core::cmp::Ordering::Equal) => (1.1, 0.9),
        (1, core::cmp::Ordering::Less) => (2.1, -0.1),
        (0, core::cmp::Ordering::Greater) => (0.0, 2.0),
        (0, core::cmp::Ordering::Equal) => (1.0, 1.0),
        (0, core::cmp::Ordering::Less) => (2.0, 0.0),
        (-1, core::cmp::Ordering::Less) => (1.9, 0.1),
        (-1, core::cmp::Ordering::Equal) => (0.9, 1.1),
        (-1, core::cmp::Ordering::Greater) => (-0.1, 2.1),
        (_, core::cmp::Ordering::Less) => (1.0, 1.0),
        (_, core::cmp::Ordering::Equal) => (0.0, 2.0),
        (_, core::cmp::Ordering::Greater) => (-1.0, 3.0),
    };
    let goals = |g: i8, base: f32| (g.min(5) as f64 * read_f64(rdata::F64_0_2) * base as f64 * read_f64(rdata::F64_0_3) + base as f64) as f32;
    let home_pts = goals(hg, home_base);
    let mut away_pts = goals(ag, away_base);
    let stadium = fixture.stadium();
    if stadium != 0 {
        let city = Stadium(stadium).city();
        if city != 0 && read_usize(city + city::NATION) == hn.addr() {
            covered!("sbA_4 away side in the home nation");
            away_pts = (away_pts as f64 + read_f32(rdata::F32_0_3000000119) as f64) as f32; // 0.3
        }
    }
    let wf = w * f;
    let mut h = wf * home_pts as f64;
    let mut a = ((wf as f32) as f64 * away_pts as f64) as f32;
    if h < 0.0 {
        h = 0.0;
    }
    if a < 0.0 {
        a = 0.0;
    }
    let (h_weak, a_weak) = (hn.reputation() < 3500, an.reputation() < 3500);
    if h_weak && h > 3.0 {
        h = 3.0;
    }
    if a_weak {
        if a > 3.0 {
            a = 3.0;
        }
        if h <= 2.5 {
            h = 2.5;
        }
    }
    if h_weak && a <= 2.5 {
        a = 2.5;
    }
    let ph = ftol(h * read_f64(rdata::F64_1000)) as u32;
    let pa = ftol(a as f64 * read_f64(rdata::F64_1000)) as u32;
    Ok(Some([(hn.addr(), ph), (an.addr(), pa)]))
}

/// A FILE_LLIST error box, then the file is closed when given (0: left as it is). The text "v%s %s.%s %d (%s)"
/// (version, file_llist.CPP's name and extension, `row`, `text`) at 0xae24d0, the title translated at 0xae28bc, the
/// body (with the text) at 0xae26c4 and the box; the game continues.
pub(crate) unsafe fn file_llist_fail(row: u32, text: usize, (title, body): (usize, usize), file: usize) {
    let version: unsafe extern "C" fn(*mut u8, *mut u8, u32, usize) -> usize = core::mem::transmute(FN_UTILS_GET_VERSION_STRING);
    let format: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_CRT_SPRINTF);
    let translate: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_LANGLIB_SPRINTF);
    let (mut name, mut ext) = ([0u8; 256], [0u8; 256]);
    exe::crt_strtok(FILE_LLIST_CPP, 0, 0, name.as_mut_ptr(), ext.as_mut_ptr());
    let s = version(name.as_mut_ptr(), ext.as_mut_ptr(), row, text);
    format(0xae24d0, 0x9a8120, s, name.as_ptr(), ext.as_ptr(), row, text);
    translate(0xae28bc, title);
    translate(0xae26c4, body, 0xae24d0usize);
    exe::gui_show_message_box(0xae28bc, 0xae26c4, 0);
    if file != 0 {
        exe::crt_fclose(file);
    }
}

/// Writes a 32-bit offset at the file's position; whether it went.
pub(crate) unsafe fn file_llist_write_offset(file: usize, v: i32) -> bool {
    exe::crt_fwrite(&v as *const i32 as usize, 4, 1, file) == 1
}

/// The `size` bytes of the file list's record at `offset`, read back ("rb"); empty when it cannot be read.
pub(crate) unsafe fn file_llist_read_back(this: usize, offset: i32) -> Vec<u8> {
    let size = read_u32(this + 4) as usize;
    let f = exe::crt_fopen(read_usize(this), 0x98f928); // "rb"
    if f == 0 {
        return Vec::new();
    }
    let mut v = vec![0u8; size];
    let ok = exe::crt_fseek(f, offset, 0) == 0 && exe::crt_fread(v.as_mut_ptr() as usize, size as u32, 1, f) == 1;
    exe::crt_fclose(f);
    if ok { v } else { Vec::new() }
}

/// `FIFA_RANKINGS::load_dat(archive)` (0x58d7a0, thiscall, ret 4): reads the table from the saved game.
pub(crate) const FN_FIFA_RANKINGS_LOAD_DAT: usize = 0x58d7a0;

/// The source file named in FILE_LLIST's error boxes.
pub(crate) const FILE_LLIST_CPP: usize = 0x9c7540;

/// The "Disk I/O Error" box: (title, body).
pub(crate) const FILE_LLIST_DISK_IO: (usize, usize) = (0x9c7970, 0x9c78b0);

/// The "Disk Space Error" box: (title, body).
pub(crate) const FILE_LLIST_DISK_SPACE: (usize, usize) = (0x9c7774, 0x9c7680);

/// Destroys the FIFA ranking table: with a table (+0), each nation's results history (`fifa_ranking_entry::HISTORY`,
/// `G_NATION_COUNT` entries of 0x2c bytes) freed when present, then the table; nothing is cleared.
/// Original: `FIFA_RANKINGS::~FIFA_RANKINGS` (0x58cf20, fifa_rankings.cpp, thiscall, ret 0).
pub(crate) unsafe extern "thiscall" fn drop_fifa_rankings(this: usize) {
    let table = read_usize(this);
    if table == 0 {
        return;
    }
    let mut i = 0i32;
    while i < read_i32(G_NATION_COUNT) {
        let history = read_usize(read_usize(this) + i as usize * 0x2c + fifa_ranking_entry::HISTORY);
        if history != 0 {
            exe::crt_free(history);
        }
        i += 1;
    }
    exe::crt_free(read_usize(this));
}

/// Destroys a file-backed list: the backing file path (+0) that the constructor copied is freed when present.
/// Original: `FILE_LLIST::~FILE_LLIST` (0x58e330, fifa_rankings.cpp, thiscall, ret 0).
pub(crate) unsafe extern "thiscall" fn drop_file_llist(this: usize) {
    let path = read_usize(this);
    if path != 0 {
        exe::crt_free(path);
    }
}

pub(crate) unsafe extern "thiscall" fn compare_drop_fifa_rankings(this: usize) {
    original_fn::<unsafe extern "thiscall" fn(usize)>(IDX_DROP_FIFA_RANKINGS)(this)
}

pub(crate) unsafe extern "thiscall" fn compare_drop_file_llist(this: usize) {
    original_fn::<unsafe extern "thiscall" fn(usize)>(IDX_DROP_FILE_LLIST)(this)
}
