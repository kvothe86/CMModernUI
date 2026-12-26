use super::*;

/// Writes the default of every search filter: the option masks 0x14140081 / 0x44aaa884, the general options
/// (`search_general_defaults`), both attribute range tables (`search_attribute_defaults`) and +0x7f cleared.
/// Original: `SearchFilters::set_defaults` (0x806450, search_filters.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn search_filters_set_defaults(this: usize) {
    search_general_defaults(this);
    write_u32(this, 0x14140081);
    write_u32(this + 4, 0x44aaa884);
    search_attribute_defaults(this, SEARCH_PLAYER_MINIMUMS, SEARCH_PLAYER_ATTRIBUTES, SEARCH_PLAYER_RANGES_SET, SEARCH_PLAYER_RANGES_SHOWN);
    search_attribute_defaults(this, SEARCH_STAFF_MINIMUMS, SEARCH_STAFF_ATTRIBUTES, SEARCH_STAFF_RANGES_SET, SEARCH_STAFF_RANGES_SHOWN);
    write_u8(this + search_filters_block::TEXT, 0);
}

/// Resets the general search options: the default bit of each option group (`set_option_flag` with the fifteen
/// default bits, in the original's order), the general options' defaults and +0x7f cleared; the attribute ranges stay.
/// Original: `SearchFilters::reset_general_filters` (0x8064d0, search_filters.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn search_filters_reset_general_filters(this: usize) {
    const DEFAULT_BITS: [(u32, u32); 15] = [(1, 0), (0x80, 0), (0x40000, 0), (0x100000, 0), (0x4000000, 0), (0x10000000, 0), (0x80000000, 3),
        (0, 4), (0, 0x80), (0, 0x800), (0, 0x2000), (0, 0x8000), (0, 0x200000), (0, 0x800000), (0, 0x4000000)];
    for (low, high) in DEFAULT_BITS {
        search_set_option_flag(this, low, high);
    }
    search_general_defaults(this);
    write_u8(this + search_filters_block::TEXT, 0);
}

/// Resets both attribute range tables: the player ranges' option bit (high 0x20000), the player table, the
/// non-player ranges' bit (high 0x80000) and the non-player table.
/// Original: `SearchFilters::reset_attribute_filters` (0x8065d0, search_filters.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn search_filters_reset_attribute_filters(this: usize) {
    search_set_option_flag(this, 0, 0x20000);
    search_attribute_defaults(this, SEARCH_PLAYER_MINIMUMS, SEARCH_PLAYER_ATTRIBUTES, SEARCH_PLAYER_RANGES_SET, SEARCH_PLAYER_RANGES_SHOWN);
    search_set_option_flag(this, 0, 0x80000);
    search_attribute_defaults(this, SEARCH_STAFF_MINIMUMS, SEARCH_STAFF_ATTRIBUTES, SEARCH_STAFF_RANGES_SET, SEARCH_STAFF_RANGES_SHOWN);
}

/// The nationality nation filter (-1 any), line 0x14a.
/// Original: `SearchFilters::set_nationality_nation` (0x806ff0, search_filters.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn search_filters_set_nationality_nation(this: usize, nation: i32) -> u32 {
    search_set_nation(this, SEARCH_NATIONALITY_NATION, nation, 0x14a)
}

/// The nationality region filter, 1 to 14 (line 0x161).
/// Original: `SearchFilters::set_nationality_region` (0x807090, search_filters.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn search_filters_set_nationality_region(this: usize, region: i8) -> u32 {
    search_set_byte(this, SEARCH_NATIONALITY_REGION, region, 1, 14, 0x161)
}

/// The language option, 1 to 3 (line 0x178).
/// Original: `SearchFilters::set_language_option` (0x807130, search_filters.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn search_filters_set_language_option(this: usize, option: i8) -> u32 {
    search_set_byte(this, SEARCH_LANGUAGE, option, 1, 3, 0x178)
}

/// The nation where the player is based (-1 any), line 0x18f.
/// Original: `SearchFilters::set_based_nation` (0x8071d0, search_filters.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn search_filters_set_based_nation(this: usize, nation: i32) -> u32 {
    search_set_nation(this, SEARCH_BASED_NATION, nation, 0x18f)
}

/// The region where the player is based, 1 to 14 (line 0x1a6).
/// Original: `SearchFilters::set_based_region` (0x807270, search_filters.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn search_filters_set_based_region(this: usize, region: i8) -> u32 {
    search_set_byte(this, SEARCH_BASED_REGION, region, 1, 14, 0x1a6)
}

/// The player value band, -1 to 7 (line 0x1bd).
/// Original: `SearchFilters::set_value_band` (0x807310, search_filters.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn search_filters_set_value_band(this: usize, band: i8) -> u32 {
    search_set_byte(this, SEARCH_VALUE_BAND, band, -1, 7, 0x1bd) // sx20_13: the value bands
}

/// The staff job option, 1 to 9 (line 0x1d4).
/// Original: `SearchFilters::set_job_filter` (0x8073b0, search_filters.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn search_filters_set_job_filter(this: usize, job: i8) -> u32 {
    search_set_byte(this, SEARCH_JOB, job, 1, 9, 0x1d4)
}

/// The minimum set for attribute `attribute`: of the non-player table (1 to 12) when `staff` is not 0, else of the
/// player table (1 to 31); an attribute out of range shows the error box (lines 0x3c6 / 0x3d2) and answers 1.
/// Original: `SearchFilters::get_attribute_minimum` (0x808190, search_filters.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn search_filters_get_attribute_minimum(this: usize, attribute: i8, staff: u32) -> u8 {
    let (minimums, count, line) = if staff != 0 {
        (SEARCH_STAFF_MINIMUMS, SEARCH_STAFF_ATTRIBUTES, 0x3c6)
    } else {
        (SEARCH_PLAYER_MINIMUMS, SEARCH_PLAYER_ATTRIBUTES, 0x3d2)
    };
    if attribute < 1 || attribute as usize > count {
        show_error_at(SEARCH_FILTERS_SOURCE, line);
        return 1;
    }
    read_u8(this + minimums + attribute as usize) // sx20_13: the minimum read
}

/// Sets the minimum of attribute `attribute` (the non-player table when `staff` is not 0, else the player one) to
/// `value`, from 1 to that attribute's maximum; out of range, the error box (lines 0x3ec / 0x420) and 0; the same
/// value, 0. On a full-range attribute (maximum 20) the first raise from 1 counts the range (both counters up) and
/// switches the table's range option on (high 0x100000 for non-players, 0x40000 for players); going back to 1
/// counts it off (the set counter down, the shown one down while above 1) and, with none left, clears the shown
/// counter and switches the "no ranges" option (high 0x80000 / 0x20000). Returns 1.
/// Original: `SearchFilters::set_attribute_minimum` (0x808280, search_filters.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn search_filters_set_attribute_minimum(this: usize, attribute: i8, value: i8, staff: u32) -> u32 {
    let (minimums, maximums, count, set, shown, on, off, line) = if staff != 0 {
        (SEARCH_STAFF_MINIMUMS, SEARCH_STAFF_MAXIMUMS, SEARCH_STAFF_ATTRIBUTES, SEARCH_STAFF_RANGES_SET, SEARCH_STAFF_RANGES_SHOWN, 0x100000, 0x80000, 0x3ec)
    } else {
        (SEARCH_PLAYER_MINIMUMS, SEARCH_PLAYER_MAXIMUMS, SEARCH_PLAYER_ATTRIBUTES, SEARCH_PLAYER_RANGES_SET, SEARCH_PLAYER_RANGES_SHOWN, 0x40000, 0x20000, 0x420)
    };
    if attribute < 1 || attribute as usize > count || value < 1 || value > read_i8(this + maximums + attribute as usize) {
        show_error_at(SEARCH_FILTERS_SOURCE, line);
        return 0;
    }
    let minimum = this + minimums + attribute as usize;
    let top = read_u8(this + maximums + attribute as usize) == SEARCH_ATTRIBUTE_TOP;
    let current = read_i8(minimum);
    if current == value {
        return 0;
    }
    if current == 1 && top {
        write_u8(this + set, read_u8(this + set).wrapping_add(1));
        write_u8(this + shown, read_u8(this + shown).wrapping_add(1));
        search_set_option_flag(this, 0, on); // sx20_13: the range option on
    } else if value == 1 && top {
        let left = read_u8(this + set).wrapping_sub(1);
        write_u8(this + set, left);
        if read_i8(this + shown) > value {
            write_u8(this + shown, read_u8(this + shown).wrapping_sub(1));
        }
        if left == 0 {
            write_u8(this + shown, 0);
            search_set_option_flag(this, 0, off);
        }
    }
    write_i8(minimum, value);
    1
}

/// Comparer for `search_filters_set_defaults`.
pub(crate) unsafe extern "thiscall" fn compare_search_filters_set_defaults(this: usize) {
    let original = original_fn::<unsafe extern "thiscall" fn(usize)>(IDX_SEARCH_FILTERS_SET_DEFAULTS);
    search_filters_compare("search_filters_set_defaults", this, || original(this), || search_filters_set_defaults(this))
}

/// Comparer for `search_filters_reset_general_filters`.
pub(crate) unsafe extern "thiscall" fn compare_search_filters_reset_general_filters(this: usize) {
    let original = original_fn::<unsafe extern "thiscall" fn(usize)>(IDX_SEARCH_FILTERS_RESET_GENERAL_FILTERS);
    search_filters_compare("search_filters_reset_general_filters", this, || original(this), || search_filters_reset_general_filters(this))
}

/// Comparer for `search_filters_reset_attribute_filters`.
pub(crate) unsafe extern "thiscall" fn compare_search_filters_reset_attribute_filters(this: usize) {
    let original = original_fn::<unsafe extern "thiscall" fn(usize)>(IDX_SEARCH_FILTERS_RESET_ATTRIBUTE_FILTERS);
    search_filters_compare("search_filters_reset_attribute_filters", this, || original(this), || search_filters_reset_attribute_filters(this))
}

/// Comparer for `search_filters_set_nationality_nation`.
pub(crate) unsafe extern "thiscall" fn compare_search_filters_set_nationality_nation(this: usize, nation: i32) -> u32 {
    search_filters_compare_setter("search_filters_set_nationality_nation", this, nation, nation >= -1 && nation < read_i32(G_NATION_COUNT),
        original_fn::<unsafe extern "thiscall" fn(usize, i32) -> u32>(IDX_SEARCH_FILTERS_SET_NATIONALITY_NATION), search_filters_set_nationality_nation)
}

/// Comparer for `search_filters_set_nationality_region`.
pub(crate) unsafe extern "thiscall" fn compare_search_filters_set_nationality_region(this: usize, region: i8) -> u32 {
    search_filters_compare_setter("search_filters_set_nationality_region", this, region, (1..=14).contains(&region),
        original_fn::<unsafe extern "thiscall" fn(usize, i8) -> u32>(IDX_SEARCH_FILTERS_SET_NATIONALITY_REGION), search_filters_set_nationality_region)
}

/// Comparer for `search_filters_set_language_option`.
pub(crate) unsafe extern "thiscall" fn compare_search_filters_set_language_option(this: usize, option: i8) -> u32 {
    search_filters_compare_setter("search_filters_set_language_option", this, option, (1..=3).contains(&option),
        original_fn::<unsafe extern "thiscall" fn(usize, i8) -> u32>(IDX_SEARCH_FILTERS_SET_LANGUAGE_OPTION), search_filters_set_language_option)
}

/// Comparer for `search_filters_set_based_nation`.
pub(crate) unsafe extern "thiscall" fn compare_search_filters_set_based_nation(this: usize, nation: i32) -> u32 {
    search_filters_compare_setter("search_filters_set_based_nation", this, nation, nation >= -1 && nation < read_i32(G_NATION_COUNT),
        original_fn::<unsafe extern "thiscall" fn(usize, i32) -> u32>(IDX_SEARCH_FILTERS_SET_BASED_NATION), search_filters_set_based_nation)
}

/// Comparer for `search_filters_set_based_region`.
pub(crate) unsafe extern "thiscall" fn compare_search_filters_set_based_region(this: usize, region: i8) -> u32 {
    search_filters_compare_setter("search_filters_set_based_region", this, region, (1..=14).contains(&region),
        original_fn::<unsafe extern "thiscall" fn(usize, i8) -> u32>(IDX_SEARCH_FILTERS_SET_BASED_REGION), search_filters_set_based_region)
}

/// Comparer for `search_filters_set_value_band`.
pub(crate) unsafe extern "thiscall" fn compare_search_filters_set_value_band(this: usize, band: i8) -> u32 {
    search_filters_compare_setter("search_filters_set_value_band", this, band, (-1..=7).contains(&band),
        original_fn::<unsafe extern "thiscall" fn(usize, i8) -> u32>(IDX_SEARCH_FILTERS_SET_VALUE_BAND), search_filters_set_value_band)
}

/// Comparer for `search_filters_set_job_filter`.
pub(crate) unsafe extern "thiscall" fn compare_search_filters_set_job_filter(this: usize, job: i8) -> u32 {
    search_filters_compare_setter("search_filters_set_job_filter", this, job, (1..=9).contains(&job),
        original_fn::<unsafe extern "thiscall" fn(usize, i8) -> u32>(IDX_SEARCH_FILTERS_SET_JOB_FILTER), search_filters_set_job_filter)
}

/// Comparer for `search_filters_get_attribute_minimum`.
pub(crate) unsafe extern "thiscall" fn compare_search_filters_get_attribute_minimum(this: usize, attribute: i8, staff: u32) -> u8 {
    let original = original_fn::<unsafe extern "thiscall" fn(usize, i8, u32) -> u8>(IDX_SEARCH_FILTERS_GET_ATTRIBUTE_MINIMUM);
    let count = if staff != 0 { SEARCH_STAFF_ATTRIBUTES } else { SEARCH_PLAYER_ATTRIBUTES };
    if attribute < 1 || attribute as usize > count {
        return original(this, attribute, staff); // the error box: once
    }
    search_filters_compare("search_filters_get_attribute_minimum", this, || original(this, attribute, staff),
        || search_filters_get_attribute_minimum(this, attribute, staff))
}

/// Comparer for `search_filters_set_attribute_minimum`.
pub(crate) unsafe extern "thiscall" fn compare_search_filters_set_attribute_minimum(this: usize, attribute: i8, value: i8, staff: u32) -> u32 {
    let original = original_fn::<unsafe extern "thiscall" fn(usize, i8, i8, u32) -> u32>(IDX_SEARCH_FILTERS_SET_ATTRIBUTE_MINIMUM);
    let (count, maximums) = if staff != 0 { (SEARCH_STAFF_ATTRIBUTES, SEARCH_STAFF_MAXIMUMS) } else { (SEARCH_PLAYER_ATTRIBUTES, SEARCH_PLAYER_MAXIMUMS) };
    if attribute < 1 || attribute as usize > count || value < 1 || value > read_i8(this + maximums + attribute as usize) {
        return original(this, attribute, value, staff); // the error box: once
    }
    search_filters_compare("search_filters_set_attribute_minimum", this, || original(this, attribute, value, staff),
        || search_filters_set_attribute_minimum(this, attribute, value, staff))
}

/// Sets one option of the player search's 64-bit mask (`low`, `high`), clearing the other options of its group;
/// returns whether the mask changed.
///
/// `SearchFilters::set_option_flag(low, high)`: an option is one bit (any other value changes nothing). The
/// nationality options (low 1..0x40) clear low bits 0..5; 4, 8, 0x10 and 0x20 are remembered (+8/+0xc) and 0x40 sets
/// the remembered one instead; with 0x10 an empty nationality nation (`SEARCH_NATIONALITY_NATION`) and with 0x20 an
/// empty region (`SEARCH_NATIONALITY_REGION`) take the human manager's (`search_fill_nation`/`search_fill_region`).
/// The based-in options (low 0x100000..0x1000000) clear low bits 20..24; 0x800000 and 0x1000000 are remembered
/// (+0x10/+0x14) and 0x2000000 sets the remembered one; 0x800000 and 0x1000000 fill the based-in nation and region
/// the same way. Low 0x80000000 and high 1 and 2 clear low bit 31 and high bits 0..1; high 3 with low 0x80000000 only
/// clears them. The other groups (`search_option_group`): age bands (low 0x80..0x20000), low 0x40000/0x80000,
/// 0x4000000/0x8000000, 0x10000000..0x40000000 and the high pairs and groups up to 0x80000000.
/// Original: `SearchFilters::set_option_flag` (0x806630, search_filters.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn search_filters_set_option_flag(this: usize, low: u32, high: u32) -> u32 {
    let (old_low, old_high) = (read_u32(this), read_u32(this + 4));
    match (low, high) {
        (1 | 2 | 4 | 8 | 0x10 | 0x20 | 0x40, 0) => {
            covered!("r7_07_2 nationality option");
            let (low, high) = if low == 0x40 {
                (read_u32(this + 8), read_u32(this + search_filters_block::NATIONALITY_OPTION_HIGH))
            } else {
                if matches!(low, 4 | 8 | 0x10 | 0x20) {
                    write_u32(this + 8, low);
                    write_u32(this + search_filters_block::NATIONALITY_OPTION_HIGH, 0);
                }
                (low, high)
            };
            write_u32(this, old_low & 0xffff_ffc0 | low);
            write_u32(this + 4, old_high | high);
            match (low, high) {
                (0x10, 0) => search_fill_nation(this, SEARCH_NATIONALITY_NATION),
                (0x20, 0) => search_fill_region(this, SEARCH_NATIONALITY_REGION),
                _ => {}
            }
        }
        (0x100000 | 0x200000 | 0x400000 | 0x800000 | 0x1000000 | 0x2000000, 0) => {
            covered!("r7_07_2 based in option");
            let (low, high) = if low == 0x2000000 {
                (read_u32(this + search_filters_block::BASED_IN_OPTION), read_u32(this + search_filters_block::BASED_IN_OPTION_HIGH))
            } else {
                if matches!(low, 0x800000 | 0x1000000) {
                    write_u32(this + search_filters_block::BASED_IN_OPTION, low);
                    write_u32(this + search_filters_block::BASED_IN_OPTION_HIGH, 0);
                }
                (low, high)
            };
            write_u32(this, old_low & 0xfe0f_ffff | low);
            write_u32(this + 4, old_high | high);
            match (low, high) {
                (0x800000, 0) => search_fill_nation(this, SEARCH_BASED_NATION),
                (0x1000000, 0) => search_fill_region(this, SEARCH_BASED_REGION),
                _ => {}
            }
        }
        (0x80000000, 0) | (0, 1) | (0, 2) | (0x80000000, 3) => {
            write_u32(this, old_low & 0x7fff_ffff);
            write_u32(this + 4, old_high & 0xffff_fffc);
            if (low, high) != (0x80000000, 3) {
                write_u32(this, read_u32(this) | low);
                write_u32(this + 4, read_u32(this + 4) | high);
            }
        }
        _ => {
            if let Some((keep_low, keep_high)) = search_option_group(low, high) {
                covered!("r7_07_2 option group");
                write_u32(this, old_low & keep_low | low);
                write_u32(this + 4, old_high & keep_high | high);
            }
        }
    }
    (read_u32(this) != old_low || read_u32(this + 4) != old_high) as u32
}

/// Whether a player search candidate passes every active filter.
///
/// `SearchFilters::player_matches_filter(candidate)`: no candidate, the error box (line 0x1f2) and 0; the default mask
/// (`search_filters_set_defaults`) passes everyone. Needs the human manager on the screen's slot (else box 0x1ff) and
/// his home nation (his club's, his national side's or his own; else box 0x20e). Then, each test skipped when its
/// "any" bit is set: the nationality (low bit 0 clear, `search_nationality_matches`), the age (low 0x80 clear,
/// `search_age_matches`), the language (low 0x40000 clear, `search_language_matches`), where he plays (low 0x100000
/// clear), the value (low 0x4000000 clear, `search_value_matches`, with the contract `exe::contract_manager_get_contract`),
/// listed for transfer (low 0x20000000) or loan (low 0x40000000) unless low 0x10000000, the scout requests (high
/// 0x40000000 clear), the contract (`search_contract_matches`), the positions (`search_position_matches`), the job
/// (high 0x800 clear), the injury (high 0x2000 clear; with 0x4000, injury status 1 or 2 fails), the interest
/// (`search_interest_matches`), the free text (high 0x200000 clear), the candidate's flags +0x29 (high 0x1000000) and
/// +0x2a (high 0x2000000) unless high 0x800000, and the player attribute ranges (high 0x20000 clear: visible to the
/// manager, `exe::staff_get_player_attribute`) and the non-player ones (high 0x80000 clear).
/// The original builds a STAFF_CONTRACT local (0x85e410) that nothing reads; the copy leaves it out. It passes the
/// language, the job and the attribute as dwords whose upper bytes are left from other values; the callees read the
/// byte.
/// Original: `SearchFilters::player_matches_filter` (0x807450, search_filters.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn search_filters_player_matches_filter(this: usize, candidate: usize) -> u32 {
    if candidate == 0 {
        show_error_at(SEARCH_FILTERS_SOURCE, 0x1f2);
        return 0;
    }
    let (low, high) = (read_u32(this), read_u32(this + 4));
    if low == SEARCH_DEFAULT_LOW && high == SEARCH_DEFAULT_HIGH {
        return 1;
    }
    let manager = search_screen_manager();
    if manager.is_null() {
        show_error_at(SEARCH_FILTERS_SOURCE, 0x1ff);
        return 0;
    }
    let home = search_filter_home_nation(manager);
    if home == 0 {
        show_error_at(SEARCH_FILTERS_SOURCE, 0x20e);
        return 0;
    }
    covered!("r7_07_2 candidate");
    let p = staff_at(read_i32(candidate + search_result::STAFF_ID) as isize); // +0xc: the candidate's person id
    if low & 1 == 0 && !search_nationality_matches(this, low, p, manager, home) {
        return 0;
    }
    if low & 0x80 == 0 && !search_age_matches(low, p.age() as i8) {
        return 0;
    }
    if low & 0x40000 == 0 && !search_language_matches(this, p, home) {
        return 0;
    }
    if low & 0x100000 == 0 && !search_based_in_matches(this, low, p, home) {
        return 0;
    }
    let mut contract = 0usize;
    if low & 0x4000000 == 0 {
        contract = exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), p);
        if low & 0x8000000 != 0 && !search_value_matches(this, p, contract) {
            return 0;
        }
    }
    if low & 0x10000000 == 0 {
        if low & 0x20000000 != 0 && exe::staff_is_transfer_listed_or_requested(p, 0) == 0 {
            return 0;
        }
        if low & 0x40000000 != 0 && exe::staff_is_loan_listed(p, 0) == 0 {
            return 0;
        }
    }
    if high & 0x40000000 == 0 && exe::scout_manager_has_scout_request(read_usize(G_SCOUT_MANAGER), p, 0, 0) == 0 {
        return 0;
    }
    if low & 0x80000000 != 0 || high & 3 != 0 {
        if contract == 0 {
            contract = exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), p);
        }
        if !search_contract_matches(low, high, p, manager, contract) {
            return 0;
        }
    }
    if !search_position_matches(high, p) {
        return 0;
    }
    let job = search_candidate_job(this, p);
    if high & 0x800 == 0 && !search_job_matches(read_u8(this + SEARCH_JOB), job) {
        return 0;
    }
    if high & 0x2000 == 0 {
        let status = exe::injury_get_player_injury_status(read_usize(G_INJURY), p);
        if high & 0x4000 != 0 && (status == 2 || status == 1) {
            return 0;
        }
    }
    if high & 0x8000 == 0 && high & 0x10000 != 0 && !search_interest_matches(p, manager, job) {
        return 0;
    }
    if high & 0x200000 == 0 && read_u8(this + SEARCH_TEXT) != 0 && !search_text_matches(this, p) {
        return 0;
    }
    if high & 0x800000 == 0 && ((high & 0x1000000 != 0 && read_u8(candidate + search_result::CURRENT_GRADE) == 0) || (high & 0x2000000 != 0 && read_u8(candidate + search_result::POTENTIAL_GRADE) == 0)) {
        return 0; // +0x29, +0x2a: the candidate's two flags
    }
    if high & 0x20000 == 0
        && !search_ranges_match(this, SEARCH_PLAYER_MINIMUMS, SEARCH_PLAYER_ATTRIBUTES, SEARCH_PLAYER_RANGES_SET, SEARCH_PLAYER_RANGES_SHOWN, |a| {
            (exe::staff_is_player_attribute_visible(manager, p, a as u32) != 0).then(|| exe::staff_get_player_attribute(p, a as u32))
        })
    {
        return 0;
    }
    if high & 0x80000 == 0
        && !search_ranges_match(this, SEARCH_STAFF_MINIMUMS, SEARCH_STAFF_ATTRIBUTES, SEARCH_STAFF_RANGES_SET, SEARCH_STAFF_RANGES_SHOWN, |a| {
            Some(exe::staff_get_non_player_attribute(p, a as u32))
        })
    {
        return 0;
    }
    covered!("r7_07_2 candidate passes");
    1
}

/// Comparer for `search_filters_set_option_flag`: side by side on the filter record and the answer
/// (`search_filters_compare`); without a human manager when a nation or region would be filled (the error box), only
/// the original.
pub(crate) unsafe extern "thiscall" fn compare_search_filters_set_option_flag(this: usize, low: u32, high: u32) -> u32 {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, u32, u32) -> u32>(IDX_SEARCH_FILTERS_SET_OPTION_FLAG);
    let fills = matches!((low, high), (0x10 | 0x20 | 0x40, 0) | (0x800000 | 0x1000000 | 0x2000000, 0));
    if fills && search_screen_manager().is_null() {
        return o(this, low, high);
    }
    search_filters_compare("set_option_flag", this, || o(this, low, high), || search_filters_set_option_flag(this, low, high))
}

/// Comparer for `search_filters_player_matches_filter`: the original and the copy (they only read) and the answers;
/// the error boxes (no candidate, manager or home nation) only the original.
pub(crate) unsafe extern "thiscall" fn compare_search_filters_player_matches_filter(this: usize, candidate: usize) -> u32 {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize) -> u32>(IDX_SEARCH_FILTERS_PLAYER_MATCHES_FILTER);
    let manager = search_screen_manager();
    if candidate == 0 || manager.is_null() || search_filter_home_nation(manager) == 0 {
        return o(this, candidate);
    }
    let r = o(this, candidate);
    let n = search_filters_player_matches_filter(this, candidate);
    SCOREBOARD.record(r == n, || format!("player_matches_filter(person {}, mask {:#x}/{:#x}) original={} rust={}", read_i32(candidate + search_result::STAFF_ID), read_u32(this), read_u32(this + 4), r, n));
    r
}

/// `SearchFilters::set_option_flag(low, high)`: sets one bit of the 64-bit option mask (the low and high dwords),
/// clearing its group siblings; returns whether the mask changed.
pub(crate) unsafe fn search_set_option_flag(this: usize, low: u32, high: u32) -> u32 {
    let f: unsafe extern "thiscall" fn(usize, u32, u32) -> u32 = core::mem::transmute(FN_SEARCH_FILTERS_SET_OPTION_FLAG);
    f(this, low, high)
}

/// The general options' defaults (no nationality or based-in nation or region, every language option, any value
/// band, job 5, option dwords +8 = 0x10 and +0x10 = 0x800000).
pub(crate) unsafe fn search_general_defaults(this: usize) {
    write_u32(this + 8, 0x10);
    write_u32(this + search_filters_block::BASED_IN_OPTION, 0x800000);
    write_u32(this + search_filters_block::NATIONALITY_OPTION_HIGH, 0);
    write_u32(this + search_filters_block::BASED_IN_OPTION_HIGH, 0);
    write_i32(this + SEARCH_NATIONALITY_NATION, -1);
    write_i8(this + SEARCH_NATIONALITY_REGION, -1);
    write_u8(this + SEARCH_LANGUAGE, 1);
    write_i32(this + SEARCH_BASED_NATION, -1);
    write_i8(this + SEARCH_BASED_REGION, -1);
    write_u8(this + SEARCH_VALUE_BAND, 0);
    write_u8(this + SEARCH_JOB, 5); // sx20_13: the default job filter
}

/// One attribute range table back to 1..20 for every attribute, with its two counters cleared.
pub(crate) unsafe fn search_attribute_defaults(this: usize, minimums: usize, count: usize, set: usize, shown: usize) {
    for k in 1..=count {
        write_u8(this + minimums + k, 1);
        write_u8(this + minimums + count + k, SEARCH_ATTRIBUTE_TOP);
    }
    write_u8(this + set, 0);
    write_u8(this + shown, 0);
}

/// Stores a nation id filter when it lies from -1 to the nation count less one (returns 1); otherwise the error box at
/// `line` and 0.
pub(crate) unsafe fn search_set_nation(this: usize, field: usize, nation: i32, line: u32) -> u32 {
    if nation < -1 || nation > read_i32(G_NATION_COUNT) - 1 {
        show_error_at(SEARCH_FILTERS_SOURCE, line);
        return 0;
    }
    write_i32(this + field, nation);
    1
}

/// Stores a byte filter when it lies from `low` to `high` (returns 1); otherwise the error box at `line` and 0.
pub(crate) unsafe fn search_set_byte(this: usize, field: usize, value: i8, low: i8, high: i8, line: u32) -> u32 {
    if value < low || value > high {
        show_error_at(SEARCH_FILTERS_SOURCE, line);
        return 0;
    }
    write_i8(this + field, value);
    1
}

/// Runs a search filter routine side by side over the filter record: the record and the answer must match.
pub(crate) unsafe fn search_filters_compare<R: PartialEq + core::fmt::Debug>(name: &str, this: usize, original: impl FnOnce() -> R, copy: impl FnOnce() -> R) -> R {
    let (r, c, same, mo, mr) = crate::comparison::side_by_side(&[(this, SEARCH_FILTERS_SIZE)], original, copy);
    SCOREBOARD.record(same && r == c, || format!("{} (search filters {:#x}): original={:?} rust={:?} {:?}", name, this, r, c, first_differences(&mo, &mr)));
    r
}

/// Runs a setter side by side, or only the original when the value would show the error box.
pub(crate) unsafe fn search_filters_compare_setter<V: Copy>(name: &str, this: usize, value: V, valid: bool, original: unsafe extern "thiscall" fn(usize, V) -> u32,
                                                  copy: unsafe extern "thiscall" fn(usize, V) -> u32) -> u32 {
    if !valid {
        return original(this, value); // the error box: once
    }
    search_filters_compare(name, this, || original(this, value), || copy(this, value))
}

/// The human manager on the screen's slot (`G_SCREEN_RECORDS_MANAGER`, 0x300 bytes per slot).
pub(crate) unsafe fn search_screen_manager() -> Staff {
    Staff(read_usize(G_SCREEN_RECORDS_MANAGER.wrapping_add((read_i16(G_SCREEN_MANAGER_CURRENT_SLOT) as isize as usize).wrapping_mul(0x300))))
}

/// The manager's home nation for the candidate tests: his club's nation, else his national side's, else his own.
pub(crate) unsafe fn search_filter_home_nation(manager: Staff) -> usize {
    let club = manager.club_job();
    if !club.is_null() && club.nation().addr() != 0 {
        return club.nation().addr();
    }
    let side = manager.national_job();
    if side.is_null() { manager.nation().addr() } else { side.nation().addr() }
}

/// An empty nation filter (-1) takes the human manager's: his club's nation, else his own; without a manager the error
/// box at line 0x38b and -1.
pub(crate) unsafe fn search_fill_nation(this: usize, field: usize) {
    if read_i32(this + field) != -1 {
        return;
    }
    let manager = search_screen_manager();
    if manager.is_null() {
        show_error_at(SEARCH_FILTERS_SOURCE, 0x38b);
        write_i32(this + field, -1);
        return;
    }
    let nation = search_manager_home_nation(manager);
    write_i32(this + field, if nation == 0 { -1 } else { read_i32(nation) });
}

/// An empty region filter (-1) takes the human manager's nation's region (`nation::ACTUAL_REGION`), as above; line
/// 0x3a9.
pub(crate) unsafe fn search_fill_region(this: usize, field: usize) {
    if read_i8(this + field) != -1 {
        return;
    }
    let manager = search_screen_manager();
    if manager.is_null() {
        show_error_at(SEARCH_FILTERS_SOURCE, 0x3a9);
        write_i8(this + field, -1);
        return;
    }
    let nation = Nation(search_manager_home_nation(manager));
    write_i8(this + field, if nation.is_null() { -1 } else { nation.actual_region() as i8  });
}

/// The bits an option clears before it is set (low and high dwords to keep), for the options without their own rule.
pub(crate) fn search_option_group(low: u32, high: u32) -> Option<(u32, u32)> {
    let keep = match (low, high) {
        (0x80 | 0x100 | 0x200 | 0x400 | 0x800 | 0x1000 | 0x2000 | 0x4000 | 0x8000 | 0x10000 | 0x20000, 0) => (0xfffc_007f, !0), // age bands
        (0x40000 | 0x80000, 0) => (0xfff3_ffff, !0),
        (0x4000000 | 0x8000000, 0) => (0xf3ff_ffff, !0),
        (0x10000000 | 0x20000000 | 0x40000000, 0) => (0x8fff_ffff, !0),
        (0, 4 | 8 | 0x10 | 0x20 | 0x40) => (!0, 0xffff_ff83),
        (0, 0x80 | 0x100 | 0x200 | 0x400) => (!0, 0xffff_f87f),
        (0, 0x800 | 0x1000) => (!0, !0x1800),
        (0, 0x2000 | 0x4000) => (!0, !0x6000),
        (0, 0x8000 | 0x10000) => (!0, 0xfffe_7fff),
        (0, 0x20000 | 0x40000) => (!0, 0xfff9_ffff),
        (0, 0x80000 | 0x100000) => (!0, 0xffe7_ffff),
        (0, 0x200000 | 0x400000) => (!0, 0xff9f_ffff),
        (0, 0x800000 | 0x1000000 | 0x2000000) => (!0, 0xfc7f_ffff),
        (0, 0x4000000 | 0x8000000 | 0x10000000 | 0x20000000) => (!0, 0xc3ff_ffff),
        (0, 0x40000000 | 0x80000000) => (!0, 0x3fff_ffff),
        _ => return None,
    };
    Some(keep)
}

/// The nationality options (low 2..0x20) and, with a national side, the eligibility for it.
pub(crate) unsafe fn search_nationality_matches(this: usize, low: u32, p: Staff, manager: Staff, home: usize) -> bool {
    let (nation, second) = (p.nation().addr(), p.second_nation().addr());
    let either = |test: &dyn Fn(usize) -> bool| (nation != 0 && test(nation)) || (second != 0 && test(second));
    if low & 2 != 0 && nation != home && second != home {
        return false; // the manager's nation
    }
    if low & 4 != 0 && !either(&|n| read_i8(n + nation::GROUP_MEMBERSHIP) == 2) {
        return false;
    }
    if low & 8 != 0 && (second == 0 || read_u32(second) != read_u32(KEY_NATION_PAYS_BASQUE)) {
        return false;
    }
    if low & 0x10 != 0 && !either(&|n| read_i32(n) == read_i32(this + SEARCH_NATIONALITY_NATION)) {
        return false;
    }
    if low & 0x20 != 0 && !either(&|n| read_i8(n + nation::ACTUAL_REGION) == read_i8(this + SEARCH_NATIONALITY_REGION)) {
        return false;
    }
    let side = manager.national_job();
    if side.is_null() || p.player().is_null() {
        return true;
    }
    if low & 2 != 0 && home == side.nation().addr() && exe::national_teams_player_is_eligible(read_usize(G_NATIONAL_TEAMS), p, manager) == 0 {
        return false;
    }
    if read_u32(this) & 0x10 != 0 && read_i32(this + SEARCH_NATIONALITY_NATION) == read_i32(read_usize(manager.national_job().addr() + club::NATION))
        && exe::national_teams_player_is_eligible(read_usize(G_NATIONAL_TEAMS), p, manager) == 0
    {
        return false;
    }
    true
}

/// The age bands (low 0x100..0x20000), on the age as a signed byte.
pub(crate) fn search_age_matches(low: u32, age: i8) -> bool {
    const BANDS: [(u32, i8, i8); 10] = [(0x100, i8::MIN, 21), (0x200, 19, 25), (0x400, 20, 30), (0x800, 25, 32), (0x1000, 30, i8::MAX), (0x2000, i8::MIN, 30),
        (0x4000, 30, 40), (0x8000, 40, 50), (0x10000, 50, 60), (0x20000, 60, i8::MAX)];
    BANDS.iter().all(|&(bit, lo, hi)| low & bit == 0 || (lo..=hi).contains(&age))
}

/// The language filter (`SEARCH_LANGUAGE` 1..3: the manager's home nation's first, second or third language, the
/// second and third only when set, 1..0x40): the candidate's fluency in it at least 4.
pub(crate) unsafe fn search_language_matches(this: usize, p: Staff, home: usize) -> bool {
    let home = Nation(home);
    let fluent = |language: i8| exe::playerstats_get_language_fluency(read_usize(G_PLAYER_STATS), p, 0, language as u8 as u32, 1) as i8 >= 4;
    match read_u8(this + SEARCH_LANGUAGE) {
        1 => fluent(home.first_language()),
        2 => {
            let l = home.second_language();
            !(1..=0x40).contains(&l) || fluent(l)
        }
        3 => {
            let l = home.third_language();
            !(1..=0x40).contains(&l) || fluent(l)
        }
        _ => true,
    }
}

/// The based-in options (low 0x200000..0x1000000) on the nation the candidate plays in: his club's nation, else his
/// national side's (unless his job there is 0xb), else his own.
pub(crate) unsafe fn search_based_in_matches(this: usize, low: u32, p: Staff, home: usize) -> bool {
    let club = p.club_job();
    let based = Nation(if !club.is_null() && club.nation().addr() != 0 {
        club.nation().addr()
    } else if !p.national_job().is_null() && p.job_for_nation() != 0xb {
        read_usize(p.national_job().addr() + club::NATION)
    } else {
        p.nation().addr()
    });
    !(low & 0x200000 != 0 && based.addr() != home)
        && !(low & 0x400000 != 0 && based.addr() == home)
        && !(low & 0x800000 != 0 && (based.is_null() || read_i32(based.addr()) != read_i32(this + SEARCH_BASED_NATION)))
        && !(low & 0x1000000 != 0 && (based.is_null() || (based.actual_region() as i8) != read_i8(this + SEARCH_BASED_REGION)))
}

/// The value filter (low 0x8000000, `SEARCH_VALUE_BAND`): -1 only rolling contracts in nations with free transfers;
/// 0..6 a value up to the band's top; 7 a value of at least band 6's.
pub(crate) unsafe fn search_value_matches(this: usize, p: Staff, contract: usize) -> bool {
    let band = read_i8(this + SEARCH_VALUE_BAND);
    if band == -1 && contract != 0 {
        if exe::staff_contract_is_rolling(contract) == 0 {
            return false;
        }
        if exe::nation_allows_free_transfers(read_usize(club_at(read_i32(contract + 4) as isize).addr() + club::NATION)) == 0 {
            return false;
        }
    }
    let value = p.value() as i32;
    if (0..7).contains(&band) && value > search_band_amount(band) {
        return false;
    }
    !(band == 7 && value < search_band_amount(6))
}

/// The contract options: high 1 a rolling contract, high 2 a fixed one ending within a year at a club, low 0x80000000
/// out of FIFA's protected period against the manager's club.
pub(crate) unsafe fn search_contract_matches(low: u32, high: u32, p: Staff, manager: Staff, contract: usize) -> bool {
    if high & 1 != 0 && contract != 0 && exe::staff_contract_is_rolling(contract) == 0 {
        return false;
    }
    if high & 2 != 0 {
        if p.club_job().is_null() || contract == 0 {
            return false;
        }
        if exe::staff_contract_is_rolling(contract) != 0 || exe::staff_contract_days_to_end_date(contract) >= 0x16d {
            return false;
        }
    }
    if low & 0x80000000 != 0 && (contract == 0 || exe::staff_contract_check_fifa_protected_period(contract, manager.club_job().addr(), 0, 0) != 0) {
        return false;
    }
    true
}

/// The position options on `formation_get_position_mask` of the player sheet: high 8 goalkeeper (bit 0), 0x10 defence
/// (6), 0x20 (0x38), 0x40 (0x40), 0x100 (0x80), 0x200 (0x100/0x200/0x400), 0x400 (0x800). The mask is read with
/// high 4 clear, and again with 0x80 clear while it is still 0xffff (its starting value, or read as that).
pub(crate) unsafe fn search_position_matches(high: u32, p: Staff) -> bool {
    let read = || exe::formation_get_position_mask(p.player().addr());
    let mut mask = 0xffffu16;
    if high & 4 == 0 {
        mask = read();
        let m = mask;
        if (high & 8 != 0 && m & 1 == 0) || (high & 0x10 != 0 && m & 6 == 0) || (high & 0x20 != 0 && m & 0x38 == 0) || (high & 0x40 != 0 && m & 0x40 == 0) {
            return false;
        }
    }
    if high & 0x80 == 0 {
        if mask == 0xffff {
            mask = read();
        }
        let m = mask;
        if (high & 0x100 != 0 && m & 0x80 == 0) || (high & 0x200 != 0 && m & 0x700 == 0) || (high & 0x400 != 0 && m & 0x800 == 0) {
            return false;
        }
    }
    true
}

/// The candidate's job for the job filter: at his club, else at his national side (unless that is 0xb), else 0 with
/// job filter 9 or his club job byte.
pub(crate) unsafe fn search_candidate_job(this: usize, p: Staff) -> u8 {
    if !p.club_job().is_null() {
        return p.job_for_club();
    }
    if !p.national_job().is_null() && p.job_for_nation() != 0xb {
        return p.job_for_nation();
    }
    if read_u8(this + SEARCH_JOB) == 9 { 0 } else { p.job_for_club() }
}

/// The job filter (`SEARCH_JOB` 1..9) on the candidate's job.
pub(crate) fn search_job_matches(filter: u8, job: u8) -> bool {
    match filter {
        1 => job == 1,
        2 => matches!(job, 2 | 3 | 4), // r7_07_2: coaches
        3 => matches!(job, 5 | 0xc),
        4 => matches!(job, 6 | 7 | 0xd),
        5 => matches!(job, 8 | 0xf),
        6 => job == 9,
        7 => job == 0xa,
        8 => matches!(job, 0xb | 0xc | 0xd | 0xf),
        9 => job == 0,
        _ => true,
    }
}

/// The interest option (high 0x10000 with 0x8000 clear): the manager has a club; a player of reputation up to the
/// club's + 5000 interested in joining (`exe::shortlist_manager_staff_interest_in_joining_club`), a non-player up to
/// the same in the job (`exe::staff_interest_in_job_at_club`, with the job); interest below 3.15 fails (and NaN).
pub(crate) unsafe fn search_interest_matches(p: Staff, manager: Staff, job: u8) -> bool {
    let club = manager.club_job();
    if club.is_null() {
        return false;
    }
    let ceiling = club.reputation() as i32 + 5000;
    let shortlist = read_usize(read_usize(G_TRANSFER_MANAGER) + transfer_manager_fields::SHORTLIST_MANAGER);
    let interest = if !p.player().is_null() {
        if read_i16(p.player().addr() + player_sheet::WORLD_REPUTATION) as i32 > ceiling {
            return false; // +0xd: the player's current reputation
        }
        exe::shortlist_manager_staff_interest_in_joining_club(shortlist, p, club, 1, 0, 1, 0)
    } else if !p.non_player().is_null() {
        if read_i16(p.non_player().addr() + non_player::WORLD_REPUTATION) as i32 > ceiling {
            return false; // +0xc: the non-player's current reputation
        }
        exe::staff_interest_in_job_at_club(shortlist, p, club, 1, job as u32, 0)
    } else {
        return true;
    };
    interest >= read_f64(rdata::F64_3_15)
}

/// The free text (`SEARCH_TEXT`): the candidate's names, his nation or its continent, his club, its division, its
/// nation or that nation's continent.
pub(crate) unsafe fn search_text_matches(this: usize, p: Staff) -> bool {
    let text = this + SEARCH_TEXT;
    let test = |f: usize, x: usize| {
        let matches: unsafe extern "C" fn(usize, usize) -> u32 = core::mem::transmute(f);
        x != 0 && matches(x, text) != 0
    };
    let continent = |n: usize| if n == 0 { 0 } else { read_usize(n + nation::CONTINENT) };
    let nation = p.nation().addr();
    let club = p.club_job();
    let club_nation = if club.is_null() { 0 } else { club.nation().addr() };
    test(FN_SEARCH_TEXT_MATCHES_STAFF, p.addr())
        || test(FN_SEARCH_TEXT_MATCHES_NATION, nation)
        || test(FN_SEARCH_TEXT_MATCHES_CONTINENT, continent(nation))
        || test(FN_SEARCH_TEXT_MATCHES_CLUB, club.addr())
        || test(FN_SEARCH_TEXT_MATCHES_DIVISION, if club.is_null() { 0 } else { club.division().addr() })
        || test(FN_SEARCH_TEXT_MATCHES_NATION, club_nation)
        || test(FN_SEARCH_TEXT_MATCHES_CONTINENT, continent(club_nation))
}

/// One attribute range table: of the attributes 1..count whose range is not the whole 1..20, how many hold a value in
/// range (stopping when `needed` are or when `set` were seen) must reach `needed`. `value` gives the attribute or None
/// when the manager cannot see it (the candidate fails).
pub(crate) unsafe fn search_ranges_match(this: usize, minimums: usize, count: usize, set: usize, needed: usize, value: impl Fn(u8) -> Option<i8>) -> bool {
    let (mut seen, mut hits) = (0i8, 0i8);
    for a in 1..=count as u8 {
        let (lo, hi) = (read_i8(this + minimums + a as usize), read_i8(this + minimums + count + a as usize));
        if lo <= 1 && hi >= SEARCH_ATTRIBUTE_TOP as i8 {
            continue;
        }
        let Some(v) = value(a) else { return false };
        let hi = if on(Opt::AttributesOver20) && hi >= SEARCH_ATTRIBUTE_TOP as i8 { i8::MAX } else { hi };
        if (lo..=hi).contains(&v) {
            hits = hits.wrapping_add(1);
            if hits.wrapping_sub(1) as i32 == read_i8(this + needed) as i32 - 1 {
                break;
            }
        }
        seen = seen.wrapping_add(1);
        if seen.wrapping_sub(1) as i32 == read_i8(this + set) as i32 - 1 {
            break;
        }
    }
    hits >= read_i8(this + needed)
}

/// The nation the manager's club plays in, else the manager's nation (null when neither).
pub(crate) unsafe fn search_manager_home_nation(manager: Staff) -> usize {
    let club = manager.club_job();
    if !club.is_null() && club.nation().addr() != 0 {
        return club.nation().addr();
    }
    manager.nation().addr()
}

/// A value band's top (`Cash::set_from_preset_index` on a zeroed amount).
pub(crate) unsafe fn search_band_amount(band: i8) -> i32 {
    let mut cash = 0u32;
    let preset: unsafe extern "thiscall" fn(*mut u32, u32) -> i32 = core::mem::transmute(FN_CASH_SET_FROM_PRESET_INDEX);
    preset(&mut cash, band as i32 as u32)
}

/// The search filter record (`SEARCH_FILTERS_SIZE` bytes): +0 and +4 the two 32-bit halves of the option mask, +8..+0x17
/// four more option dwords, then the single-value filters and the two attribute range tables (31 player attributes:
/// minimums from +0x25, maximums from +0x44, two counters at +0x63/+0x64; 12 non-player attributes: minimums from
/// +0x65, maximums from +0x71, counters at +0x7d/+0x7e).
pub(crate) const SEARCH_FILTERS_SIZE: usize = 0x80;

pub(crate) const SEARCH_NATIONALITY_NATION: usize = 0x18;

pub(crate) const SEARCH_NATIONALITY_REGION: usize = 0x1c;

pub(crate) const SEARCH_LANGUAGE: usize = 0x1d;

pub(crate) const SEARCH_BASED_NATION: usize = 0x1e;

pub(crate) const SEARCH_BASED_REGION: usize = 0x22;

pub(crate) const SEARCH_VALUE_BAND: usize = 0x23;

pub(crate) const SEARCH_JOB: usize = 0x24;

pub(crate) const SEARCH_PLAYER_MINIMUMS: usize = 0x24; // + the attribute (1 to 31)

pub(crate) const SEARCH_PLAYER_MAXIMUMS: usize = 0x43; // + the attribute (1 to 31)

pub(crate) const SEARCH_PLAYER_ATTRIBUTES: usize = 31;

pub(crate) const SEARCH_PLAYER_RANGES_SET: usize = 0x63;

pub(crate) const SEARCH_PLAYER_RANGES_SHOWN: usize = 0x64;

pub(crate) const SEARCH_STAFF_MINIMUMS: usize = 0x64; // + the attribute (1 to 12)

pub(crate) const SEARCH_STAFF_MAXIMUMS: usize = 0x70; // + the attribute (1 to 12)

pub(crate) const SEARCH_STAFF_ATTRIBUTES: usize = 12;

pub(crate) const SEARCH_STAFF_RANGES_SET: usize = 0x7d;

pub(crate) const SEARCH_STAFF_RANGES_SHOWN: usize = 0x7e;

/// The top of an attribute range.
pub(crate) const SEARCH_ATTRIBUTE_TOP: u8 = 20;

/// search_filters.cpp, the source path of the error boxes.
pub(crate) const SEARCH_FILTERS_SOURCE: usize = 0xa7df38;

pub(crate) const FN_SEARCH_FILTERS_SET_OPTION_FLAG: usize = 0x806630;

/// The text search of the filters: a person's names, a nation, a continent, a club and a division against the text at
/// `SEARCH_TEXT` (the routines of the sx19b_10/sx19b_11, called by their addresses).
pub(crate) const FN_SEARCH_TEXT_MATCHES_STAFF: usize = 0x806080; // cdecl(person, text) -> matches

pub(crate) const FN_SEARCH_TEXT_MATCHES_NATION: usize = 0x805fb0; // cdecl(nation, text)

pub(crate) const FN_SEARCH_TEXT_MATCHES_CONTINENT: usize = 0x805f10; // cdecl(continent, text)

pub(crate) const FN_SEARCH_TEXT_MATCHES_CLUB: usize = 0x806030; // cdecl(club, text)

pub(crate) const FN_SEARCH_TEXT_MATCHES_DIVISION: usize = 0x8061f0; // cdecl(division, text)

/// `Cash::set_from_preset_index` (0x43f620, thiscall(cash, index) ret 4 -> the amount): the value bands' tops.
pub(crate) const FN_CASH_SET_FROM_PRESET_INDEX: usize = 0x43f620;

/// The option mask the defaults leave (`search_filters_set_defaults`): every candidate passes.
pub(crate) const SEARCH_DEFAULT_LOW: u32 = 0x14140081;

pub(crate) const SEARCH_DEFAULT_HIGH: u32 = 0x44aaa884;

/// The free text of the filters (zero: no text search).
pub(crate) const SEARCH_TEXT: usize = 0x7f;
