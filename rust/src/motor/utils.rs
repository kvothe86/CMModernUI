use super::*;

/// Builds the CM3_TEMP folder path in `[0xde279c]` and deletes its files matching the pattern, in groups of 100.
///
/// `utils_clear_temp_folder(default)`: builds the temporary folder in `[0xde279c]` (the `CM3_TEMP` variable via
/// `exe::utils_get_folder_for_key` + "\", if present, and the text of `[0xad9c64]`, copied with a limit by
/// `exe::utils_copy_path_limited`) and deletes (`remove` `exe::crt_remove`) its files that match the pattern `default`
/// (`exe::crt_makepath`, `exe::file_find_first`/`exe::file_find_next`/`exe::file_find_close`), in groups of 100 names
/// (the search is closed before deleting and redone while the group fills up).
/// Original: `utils_clear_temp_folder` (0x90cd50, utils.cpp, cdecl).
pub(crate) unsafe extern "C" fn utils_clear_temp_folder(default: usize) {
    covered!("save clear temporaries");
    crate::history_files::close_all();
    let global = 0xde279c as *mut u8;
    *global = 0;
    let variavel = exe::utils_get_folder_for_key(0x987da0);
    let mut sufixo = [0u8; 0x100];
    exe::utils_copy_path_limited(0xad9c64, sufixo.as_mut_ptr());
    if variavel != 0 && *(variavel as *const u8) != 0 {
        zipdir_c_strcpy(global, variavel as *const u8);
        zipdir_c_strcat(global, 0x9c3730 as *const u8);
    }
    zipdir_c_strcat(global, sufixo.as_ptr());
    let mut folder = [0u8; 0x104];
    zipdir_c_strcpy(folder.as_mut_ptr(), global);
    let mut search = [0u8; 0x104];
    let mut found = [0u8; 0x114];
    let mut nomes = [0u8; 0x6400];
    loop {
        exe::crt_makepath(search.as_mut_ptr(), 0, (folder.as_ptr()) as usize, default, 0);
        let mut n = 0usize;
        if exe::file_find_first((search.as_mut_ptr()) as usize, (found.as_mut_ptr()) as usize, 0) == 0 {
            loop {
                zipdir_c_strcpy(nomes.as_mut_ptr().add(0x100 * n), found.as_ptr().add(0x10));
                n += 1;
                if n == 100 || exe::file_find_next(found.as_mut_ptr()) != 0 {
                    break;
                }
            }
        }
        exe::file_find_close((found.as_mut_ptr()) as usize);
        for k in 0..n {
            exe::crt_makepath(search.as_mut_ptr(), 0, (folder.as_ptr()) as usize, nomes.as_ptr().add(0x100 * k) as usize, 0);
            exe::crt_remove((search.as_mut_ptr()) as *const u8);
        }
        if n != 100 {
            break;
        }
    }
}

/// The upper-case form of a character from the language table (+1 of its 3-byte entry); control codes (below 0x20) are
/// returned as they came.
///
/// `utils_char_to_upper(c)`: the character byte below 0x20, returned unchanged (in al); otherwise the table's
/// upper-case byte.
/// Original: `utils_char_to_upper` (0x90c2d0, utils.cpp, cdecl, al).
pub(crate) unsafe extern "C" fn utils_char_to_upper(c: u32) -> u32 {
    let b = c as u8;
    if b < 0x20 {
        return c;
    }
    covered!("sx21_37 upper case");
    read_u8(CHARACTER_TABLE + b as usize * 3 + 1) as u32 // sx21_37: the upper-case column
}

/// Comparer for `utils_char_to_upper`: the character (al) of both.
pub(crate) unsafe extern "C" fn compare_utils_char_to_upper(c: u32) -> u32 {
    let r = original_fn::<unsafe extern "C" fn(u32) -> u32>(IDX_UTILS_CHAR_TO_UPPER)(c);
    let m = utils_char_to_upper(c);
    SCOREBOARD.record(r as u8 == m as u8, || format!("utils_char_to_upper({:#x}) original={:#x} rust={:#x}", c as u8, r as u8, m as u8));
    r
}

/// The lower-case form of a character from the language table (+2 of its 3-byte entry); control codes (below 0x20) are
/// returned as they came.
///
/// `utils_char_to_lower(c)`: the character byte below 0x20, returned unchanged (in al); otherwise the table's
/// lower-case byte.
/// Original: `utils_char_to_lower` (0x90c2f0, utils.cpp, cdecl, al).
pub(crate) unsafe extern "C" fn utils_char_to_lower(c: u32) -> u32 {
    let b = c as u8;
    if b < 0x20 {
        return c;
    }
    covered!("sx21_37 lower case");
    read_u8(CHARACTER_TABLE + b as usize * 3 + 2) as u32 // sx21_37: the lower-case column
}

/// Comparer for `utils_char_to_lower`: the character (al) of both.
pub(crate) unsafe extern "C" fn compare_utils_char_to_lower(c: u32) -> u32 {
    let r = original_fn::<unsafe extern "C" fn(u32) -> u32>(IDX_UTILS_CHAR_TO_LOWER)(c);
    let m = utils_char_to_lower(c);
    SCOREBOARD.record(r as u8 == m as u8, || format!("utils_char_to_lower({:#x}) original={:#x} rust={:#x}", c as u8, r as u8, m as u8));
    r
}

/// Compares two strings for name sorting: -1, 0 or 1, by the language's sort keys, optionally ignoring case and up to
/// a length.
///
/// `utils_string_compare(a, b, case_sensitive, length)`. A missing `a`: -1 when `b` exists, else 0; a missing `b`: 1.
/// Character by character while both go on: the bytes, or with the sort keys (+0 of the language table) unless the
/// language (`exe::langlib_get_language`) is 0xa; without `case_sensitive`, both through the lower-case column (+2) of
/// the table. The first difference gives -1 (a's below, unsigned) or 1. With a `length` above 0, reaching it gives 0.
/// When one string ends: `a` going on gives 1, `b` going on -1, both ending 0.
/// Original: `utils_string_compare` (0x90c1d0, utils.cpp, cdecl).
pub(crate) unsafe extern "C" fn utils_string_compare(a: *const u8, b: *const u8, case_sensitive: u32, length: u32) -> i32 {
    let keys = exe::langlib_get_language() != 0xa;
    if a.is_null() {
        return if b.is_null() { 0 } else { -1 };
    }
    if b.is_null() {
        return 1;
    }
    let mut i = 0usize;
    if read_u8(a as usize) != 0 {
        loop {
            let (mut x, mut y) = (read_u8(a as usize + i), read_u8(b as usize + i));
            if y == 0 {
                break;
            }
            if keys {
                y = read_u8(CHARACTER_TABLE + y as usize * 3);
                x = read_u8(CHARACTER_TABLE + x as usize * 3);
            }
            if case_sensitive == 0 {
                x = read_u8(CHARACTER_TABLE + x as usize * 3 + 2);
                y = read_u8(CHARACTER_TABLE + y as usize * 3 + 2);
            }
            if x != y {
                covered!("sx21_37 strings differ");
                return if x < y { -1 } else { 1 }; // sx21_37: the first difference
            }
            if length > 0 && i as u32 == length - 1 {
                return 0;
            }
            i += 1;
            if read_u8(a as usize + i) == 0 {
                break;
            }
        }
    }
    if read_u8(a as usize + i) != 0 {
        1
    } else if read_u8(b as usize + i) != 0 {
        -1
    } else {
        0
    }
}

/// Comparer for `utils_string_compare`: the answer of both.
pub(crate) unsafe extern "C" fn compare_utils_string_compare(a: *const u8, b: *const u8, case_sensitive: u32, length: u32) -> i32 {
    let r = original_fn::<unsafe extern "C" fn(*const u8, *const u8, u32, u32) -> i32>(IDX_UTILS_STRING_COMPARE)(a, b, case_sensitive, length);
    let m = utils_string_compare(a, b, case_sensitive, length);
    SCOREBOARD.record(r == m, || format!("utils_string_compare(case {}, length {}) original={} rust={}", case_sensitive, length, r, m));
    r
}

/// The language character table: three bytes a character, +0 the sort key, +1 the upper-case form, +2 the lower-case
/// form.
pub(crate) const CHARACTER_TABLE: usize = 0xaa2154;

/// The folder of a folder key (CM3_DATA, CM3_TEMP...): the environment variable of that name (`getenv`), unless the
/// command line has "-ignoreenv", and otherwise its default (`FOLDER_KEYS`, compared without case); an unknown key: 0.
/// Original: `utils_get_folder_for_key` (0x90bc50, utils.cpp, cdecl).
pub(crate) unsafe extern "C" fn utils_get_folder_for_key(key: usize) -> usize {
    if exe::crt_strstr(G_COMMAND_LINE, 0xad4190usize) == 0 { // "-ignoreenv"
        let getenv: unsafe extern "C" fn(usize) -> usize = core::mem::transmute(FN_CRT_GETENV);
        let from_env = getenv(key);
        if from_env != 0 {
            return from_env;
        }
    }
    for &(name, folder) in FOLDER_KEYS.iter() {
        if exe::crt_stricmp(key, name) == 0 {
            covered!("sx21b_10 default folder");
            return folder; // sx21b_10: the key's default folder
        }
    }
    0
}

/// Comparer for `utils_get_folder_for_key`: the folder (a pointer to the environment or to a fixed text).
pub(crate) unsafe extern "C" fn compare_utils_get_folder_for_key(key: usize) -> usize {
    let r = original_fn::<unsafe extern "C" fn(usize) -> usize>(IDX_UTILS_GET_FOLDER_FOR_KEY)(key);
    let c = utils_get_folder_for_key(key);
    SCOREBOARD.record(r == c, || format!("utils_get_folder_for_key original={:#x} rust={:#x}", r, c));
    r
}

/// Builds the full path of a file in a folder key's folder into the shared buffer and returns it.
///
/// `utils_build_file_path(key, name)`: the buffer (`G_FILE_PATH_BUFFER`) emptied; the folder
/// (`utils_get_folder_for_key`), when not empty, and a backslash; then the name as `utils_copy_path_limited` gives it.
/// Original: `utils_build_file_path` (0x90bde0, utils.cpp, cdecl).
pub(crate) unsafe extern "C" fn utils_build_file_path(key: usize, name: usize) -> usize {
    write_u8(G_FILE_PATH_BUFFER, 0);
    let folder = exe::utils_get_folder_for_key(key);
    let mut copy = [0u8; 0x100];
    exe::utils_copy_path_limited(name, (copy.as_mut_ptr() as usize) as usize as *mut u8);
    if folder != 0 && read_u8(folder) != 0 {
        covered!("sx21b_10 path with a folder");
        match_screens_c_strcpy(G_FILE_PATH_BUFFER as *mut u8, folder as *const u8);
        match_screens_c_strcat(G_FILE_PATH_BUFFER as *mut u8, 0x9c3730 as *const u8); // sx21b_10: "\"
    }
    match_screens_c_strcat(G_FILE_PATH_BUFFER as *mut u8, copy.as_ptr());
    G_FILE_PATH_BUFFER
}

/// Comparer for `utils_build_file_path`: the shared buffer (0x104 bytes) side by side.
pub(crate) unsafe extern "C" fn compare_utils_build_file_path(key: usize, name: usize) -> usize {
    let o = original_fn::<unsafe extern "C" fn(usize, usize) -> usize>(IDX_UTILS_BUILD_FILE_PATH);
    let (r, c, equal, mo, mr) = crate::comparison::side_by_side(&[(G_FILE_PATH_BUFFER, 0x104usize)], || o(key, name), || utils_build_file_path(key, name));
    SCOREBOARD.record(equal && r == c, || format!("utils_build_file_path: differences in {:?}", first_differences(&mo, &mr)));
    r
}

/// Copies a path into a 256-byte buffer: whole when shorter than 256; otherwise without its spaces, and when even that
/// reaches 255 characters, cut there with the path's last 8 characters at the end (+0xf7).
/// Original: `utils_copy_path_limited` (0x90cf20, utils.cpp, cdecl).
pub(crate) unsafe extern "C" fn utils_copy_path_limited(path: usize, out: usize) {
    let n = network_strlen(path);
    if n < 0x100 {
        match_screens_c_strcpy(out as *mut u8, path as *const u8);
        return;
    }
    covered!("sx21b_10 long path");
    let mut k = 0usize;
    let mut i = 0usize;
    loop {
        let c = read_u8(path + i);
        if c == 0 {
            break;
        }
        i += 1;
        if c == b' ' {
            continue;
        }
        if k == 0xff { // sx21b_10: the buffer is full
            write_u8(out + k, 0);
            exe::at_9466d0(out + 0xf7, (path + n - 8) as *const u8, 8);
            write_u8(out + 0xff, 0);
            return;
        }
        write_u8(out + k, c);
        k += 1;
    }
    write_u8(out + k, 0);
}

/// Comparer for `utils_copy_path_limited`: the 256-byte buffer side by side.
pub(crate) unsafe extern "C" fn compare_utils_copy_path_limited(path: usize, out: usize) {
    let o = original_fn::<unsafe extern "C" fn(usize, usize)>(IDX_UTILS_COPY_PATH_LIMITED);
    let (_, _, equal, mo, mr) = crate::comparison::side_by_side(&[(out, 0x100usize)], || o(path, out), || utils_copy_path_limited(path, out));
    SCOREBOARD.record(equal, || format!("utils_copy_path_limited: differences in {:?}", first_differences(&mo, &mr)));
}

/// Formats a number as an ordinal in the shared buffer and returns it.
///
/// `utils_format_ordinal(n, gender)`: 0 shows the box (line 0x3c6) and gives "". In French (language 2): 1 gives "1er"
/// ("1re" for gender 2), other numbers "%dème" (plain "%d" for gender 1). Languages 4, 7, 9 and 0xb with gender 1, and
/// 0xa and 0xb with gender 3, give plain digits. Otherwise the translated English suffix: "th" from 10 to 20 (of each
/// hundred), else "st", "nd" or "rd" for a last digit 1, 2 or 3 and "th" for the rest.
/// Original: `utils_format_ordinal` (0x90c310, utils.cpp, cdecl).
pub(crate) unsafe extern "C" fn utils_format_ordinal(n: u32, gender: u8) -> usize {
    let format: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_CRT_SPRINTF);
    let text: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_LANGLIB_SPRINTF);
    let buf = G_ORDINAL_BUFFER;
    if n < 1 {
        show_error_at(0xad4134, 0x3c6);
        match_screens_c_strcpy(buf as *mut u8, 0xad9c64 as *const u8);
        return buf;
    }
    if exe::langlib_get_language() == 2 {
        covered!("sx21b_11 French ordinal");
        match (gender, n) {
            (1, 1) => { format(buf, 0xad4210); } // "1er"
            (1, _) => { format(buf, 0x98806c, n); } // "%d"
            (2, 1) => { format(buf, 0xad421c); } // "1re"
            (_, 1) => { format(buf, 0xad4210); }
            _ => { format(buf, 0xad4214, n); } // "%dème"
        }
        return buf;
    }
    let lang = exe::langlib_get_language();
    if (matches!(lang, 4 | 9 | 7 | 0xb) && gender == 1) || (matches!(lang, 0xa | 0xb) && gender == 3) {
        format(buf, 0x98806c, n); // "%d"
        return buf;
    }
    covered!("sx21b_11 English ordinal");
    let (hundreds, last) = (n % 100, n % 10);
    let suffix = if hundreds > 9 && hundreds < 0x15 {
        0xad41d0 // "th": 10 to 20
    } else {
        match last {
            1 => 0xad4200, // sx21b_11: "st"
            2 => 0xad41f0, // "nd"
            3 => 0xad41e0, // "rd"
            _ => 0xad41d0, // "th"
        }
    };
    text(buf, suffix, n);
    buf
}

/// Comparer for `utils_format_ordinal`: the shared buffer side by side (0 shows the box: only the original).
pub(crate) unsafe extern "C" fn compare_utils_format_ordinal(n: u32, gender: u8) -> usize {
    let o = original_fn::<unsafe extern "C" fn(u32, u8) -> usize>(IDX_UTILS_FORMAT_ORDINAL);
    if n < 1 {
        return o(n, gender);
    }
    let (r, c, equal, mo, mr) = crate::comparison::side_by_side(&[(G_ORDINAL_BUFFER, 0x64usize)], || o(n, gender), || utils_format_ordinal(n, gender));
    SCOREBOARD.record(equal && r == c, || format!("utils_format_ordinal({}, {}): differences in {:?}", n, gender, first_differences(&mo, &mr)));
    r
}

/// Writes a number from zero to twenty as a word (lower case or capitalised, translated) and any other as digits; 1.
/// No buffer (line 0x45d) or a size under 50 (line 0x464): the box and 0.
/// Original: `utils_number_to_words` (0x90c520, utils.cpp, cdecl).
pub(crate) unsafe extern "C" fn utils_number_to_words(n: u32, buffer: usize, size: i16, lower: u32) -> u32 {
    if buffer == 0 {
        show_error_at(0xad4134, 0x45d);
        return 0;
    }
    if size < 0x32 {
        show_error_at(0xad4134, 0x464);
        return 0;
    }
    if n <= 0x14 { // sx21b_11: words up to twenty
        covered!("sx21b_11 number in words");
        let text: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_LANGLIB_SPRINTF);
        text(buffer, NUMBER_WORDS[(lower == 0) as usize][n as usize]);
    } else {
        let format: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_CRT_SPRINTF);
        format(buffer, 0x98806c, n); // "%d"
    }
    1
}

/// Comparer for `utils_number_to_words`: the text (up to 0x100 bytes of the buffer) and the value side by side (the box
/// cases: only the original).
pub(crate) unsafe extern "C" fn compare_utils_number_to_words(n: u32, buffer: usize, size: i16, lower: u32) -> u32 {
    let o = original_fn::<unsafe extern "C" fn(u32, usize, i16, u32) -> u32>(IDX_UTILS_NUMBER_TO_WORDS);
    if buffer == 0 || size < 0x32 {
        return o(n, buffer, size, lower);
    }
    let (r, c, equal, mo, mr) = crate::comparison::side_by_side(&[(buffer, (size as usize).min(0x100))], || o(n, buffer, size, lower), || utils_number_to_words(n, buffer, size, lower));
    SCOREBOARD.record(equal && r == c, || format!("utils_number_to_words({}, lower {}): differences in {:?}", n, lower, first_differences(&mo, &mr)));
    r
}

/// Replaces the space nearest the middle of a text with a line break: from the middle (half the length) it looks one
/// step left (when `left`, above position 0) and one step right (when `right`, before the end) at a time; 1 when it
/// broke the line, 0 for no text, an empty one or no space.
/// Original: `utils_break_line_near_middle` (0x90cb20, utils.cpp, cdecl).
pub(crate) unsafe extern "C" fn utils_break_line_near_middle(text: usize, left: u32, right: u32) -> u32 {
    if text == 0 {
        return 0;
    }
    let n = network_strlen(text) as i32;
    if n == 0 {
        return 0;
    }
    let (mut l, mut r) = (n / 2, n / 2);
    while l > 0 || r < n {
        if left != 0 && l > 0 && read_u8(text + l as usize) == b' ' {
            covered!("sx21b_11 line broken to the left");
            write_u8(text + l as usize, b'\n');
            return 1;
        }
        if right != 0 && r < n && read_u8(text + r as usize) == b' ' {
            covered!("sx21b_11 line broken to the right");
            write_u8(text + r as usize, b'\n'); // sx21b_11: the break to the right
            return 1;
        }
        l -= 1;
        r += 1;
    }
    0
}

/// Comparer for `utils_break_line_near_middle`: the text and the value side by side.
pub(crate) unsafe extern "C" fn compare_utils_break_line_near_middle(text: usize, left: u32, right: u32) -> u32 {
    let o = original_fn::<unsafe extern "C" fn(usize, u32, u32) -> u32>(IDX_UTILS_BREAK_LINE_NEAR_MIDDLE);
    if text == 0 {
        return o(text, left, right);
    }
    let n = network_strlen(text) + 1;
    let (r, c, equal, mo, mr) = crate::comparison::side_by_side(&[(text, n)], || o(text, left, right), || utils_break_line_near_middle(text, left, right));
    SCOREBOARD.record(equal && r == c, || format!("utils_break_line_near_middle(left {}, right {}): original {} rust {}, differences in {:?}", left, right, r, c, first_differences(&mo, &mr)));
    r
}

/// Seeds the random generator with the given value (or the time, for 0), logs the seed and picks a random start in the
/// random table.
///
/// `utils_seed_random(seed)`: `srand(seed)`; "Random Number seed: %d" into `G_SEED_TEXT`; the cursor (0xde1f60) at
/// the table start plus `rand() % 0xc738` entries of 4 bytes; the end (0xde2798) at the table's end; the offset
/// (0xde1f5c) `rand() % 0xffff`; a cursor outside the table goes back to its start. Returns the cursor as drawn.
/// Original: `utils_seed_random` (0x90d0a0, utils.cpp, cdecl).
pub(crate) unsafe extern "C" fn utils_seed_random(seed: u32) -> u32 {
    let mut seed = seed;
    if seed == 0 {
        seed = exe::at_946ebb(core::ptr::null_mut()) as u32; // time(0)
    }
    exe::crt_srand(seed);
    let format: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_CRT_SPRINTF);
    format(G_SEED_TEXT, 0xad437c, seed); // "Random Number seed: %d"
    covered!("sx21b_12 random seeded");
    let cursor = RANDOM_TABLE_START.wrapping_add(((exe::crt_rand() % 0xc738) as u32).wrapping_mul(4)); // sx21b_12: 0xc738 entries
    write_u32(0xde1f60, cursor);
    write_u32(0xde2798, RANDOM_TABLE_END);
    write_u32(0xde1f5c, (exe::crt_rand() % 0xffff) as u32);
    if !(RANDOM_TABLE_START..=RANDOM_TABLE_END).contains(&cursor) {
        write_u32(0xde1f60, RANDOM_TABLE_START);
    }
    cursor
}

/// Comparer for `utils_seed_random`: the random state (with the CRT's seed), the table end and the logged text, side
/// by side.
pub(crate) unsafe extern "C" fn compare_utils_seed_random(seed: u32) -> u32 {
    let o = original_fn::<unsafe extern "C" fn(u32) -> u32>(IDX_UTILS_SEED_RANDOM);
    let mut regions = vec![(0xde2798usize, 4usize), (G_SEED_TEXT, 0x30)];
    regions.extend_from_slice(&crate::rng::STATE_REGIONS);
    let (r, c, equal, mo, mr) = crate::comparison::side_by_side(&regions, || o(seed), || utils_seed_random(seed));
    SCOREBOARD.record(equal && r == c, || format!("utils_seed_random({}): differences in {:?}", seed, first_differences(&mo, &mr)));
    r
}

/// Reads the next non-empty line of a config file into a buffer; 1 when a line was read.
///
/// `utils_read_config_line(file, buffer)`, a character at a time (`fgetc`, 0xff ends the file): tabs, carriage returns
/// and spaces before the first character are skipped (later they are kept); a newline ends a line that has something
/// (an empty one is skipped); a hash skips the rest of its line, newline included (a line with text before the hash
/// goes on with the next line). At the end of the file the line ends there; 0 when nothing was read.
/// Original: `utils_read_config_line` (0x90cba0, utils.cpp, cdecl).
pub(crate) unsafe extern "C" fn utils_read_config_line(file: usize, buffer: usize) -> u32 {
    let mut n = 0usize;
    let mut c = exe::at_9469e0(file) as u8;
    while c != 0xff {
        match c {
            9 | 0xd | b' ' => {
                if n != 0 {
                    write_u8(buffer + n, c);
                    n += 1;
                }
            }
            b'\n' => {
                if n != 0 {
                    covered!("sx21b_12 config line read");
                    write_u8(buffer + n, 0);
                    return 1;
                }
            }
            b'#' => {
                while c != b'\n' && c != 0xff { // sx21b_12: a comment runs to the end of the line
                    c = exe::at_9469e0(file) as u8;
                }
            }
            _ => {
                write_u8(buffer + n, c);
                n += 1;
            }
        }
        c = exe::at_9469e0(file) as u8;
    }
    write_u8(buffer + n, 0);
    (n != 0) as u32
}

/// Comparer for `utils_read_config_line`: reading moves the file on, so only the original runs.
pub(crate) unsafe extern "C" fn compare_utils_read_config_line(file: usize, buffer: usize) -> u32 {
    original_fn::<unsafe extern "C" fn(usize, usize) -> u32>(IDX_UTILS_READ_CONFIG_LINE)(file, buffer)
}

/// Removes the control characters (below 0x20) from the start and the end of a text, in place; no text: the box (line
/// 0x18f).
/// Original: `utils_trim_control_chars` (0x90bb70, utils.cpp, cdecl).
pub(crate) unsafe extern "C" fn utils_trim_control_chars(text: usize) {
    if text == 0 {
        show_error_at(0xad4134, 0x18f);
        return;
    }
    let mut n = network_strlen(text);
    if n == 0 {
        return;
    }
    while read_u8(text) < 0x20 {
        covered!("sx21b_12 leading control character");
        let rest = network_strlen(text + 1) + 1;
        core::ptr::copy((text + 1) as *const u8, text as *mut u8, rest);
        n -= 1;
        if n == 0 {
            return;
        }
    }
    while n != 0 && read_u8(text + n - 1) < 0x20 { // sx21b_12: trailing control characters
        write_u8(text + n - 1, 0);
        n -= 1;
    }
}

/// Comparer for `utils_trim_control_chars`: the text side by side (no text shows the box: only the original).
pub(crate) unsafe extern "C" fn compare_utils_trim_control_chars(text: usize) {
    let o = original_fn::<unsafe extern "C" fn(usize)>(IDX_UTILS_TRIM_CONTROL_CHARS);
    if text == 0 {
        return o(text);
    }
    let n = network_strlen(text) + 1;
    let (_, _, equal, mo, mr) = crate::comparison::side_by_side(&[(text, n)], || o(text), || utils_trim_control_chars(text));
    SCOREBOARD.record(equal, || format!("utils_trim_control_chars: differences in {:?}", first_differences(&mo, &mr)));
}

/// Whether a file exists: `_access(path, 0)` is 0.
/// Original: `utils_file_exists` (0x90c120, utils.cpp, cdecl).
pub(crate) unsafe extern "C" fn utils_file_exists(path: usize) -> u32 {
    let access: unsafe extern "C" fn(usize, u32) -> i32 = core::mem::transmute(FN_CRT_ACCESS);
    (access(path, 0) == 0) as u32 // sx21b_13: mode 0, existence only
}

/// Comparer for `utils_file_exists`: the value.
pub(crate) unsafe extern "C" fn compare_utils_file_exists(path: usize) -> u32 {
    let r = original_fn::<unsafe extern "C" fn(usize) -> u32>(IDX_UTILS_FILE_EXISTS)(path);
    let c = utils_file_exists(path);
    SCOREBOARD.record(r == c, || format!("utils_file_exists original={} rust={}", r, c));
    r
}

/// Whether a path names an existing folder: 1 when `_stat` finds it with the folder bit (0x4000 of the mode). A copy
/// of the path (`malloc` of its length plus 1) loses a final backslash, and gets one after a bare drive letter ("C:").
/// No path (line 0x29d) or an empty one (line 0x2a4): the box and 0. Defect of the original: the backslash after a
/// drive letter is written one byte past the copy's block.
/// Original: `utils_is_directory` (0x90bf90, utils.cpp, cdecl).
pub(crate) unsafe extern "C" fn utils_is_directory(path: usize) -> u32 {
    if path == 0 {
        show_error_at(0xad4134, 0x29d);
        return 0;
    }
    let n = network_strlen(path);
    if n == 0 {
        show_error_at(0xad4134, 0x2a4);
        return 0;
    }
    let copy = exe::crt_malloc(n as u32 + 1);
    match_screens_c_strcpy(copy as *mut u8, path as *const u8);
    let len = network_strlen(copy);
    if read_u8(copy.wrapping_add(len).wrapping_sub(1)) == b'\\' {
        write_u8(copy.wrapping_add(len).wrapping_sub(1), 0);
    }
    let len = network_strlen(copy);
    if read_u8(copy.wrapping_add(len).wrapping_sub(1)) == b':' {
        covered!("sx21b_13 drive letter");
        match_screens_c_strcat(copy as *mut u8, 0x9c3730 as *const u8); // "\"
    }
    let mut st = [0u8; 0x40];
    let stat: unsafe extern "C" fn(usize, *mut u8) -> i32 = core::mem::transmute(FN_CRT_STAT);
    let r = stat(copy, st.as_mut_ptr());
    exe::crt_free(copy);
    if r == -1 {
        return 0;
    }
    (u16::from_le_bytes([st[6], st[7]]) & 0x4000 != 0) as u32 // sx21b_13: the folder bit of the mode
}

/// Comparer for `utils_is_directory`: the value (no path or an empty one shows the box: only the original).
pub(crate) unsafe extern "C" fn compare_utils_is_directory(path: usize) -> u32 {
    let r = original_fn::<unsafe extern "C" fn(usize) -> u32>(IDX_UTILS_IS_DIRECTORY)(path);
    if path != 0 && read_u8(path) != 0 {
        let c = utils_is_directory(path);
        SCOREBOARD.record(r == c, || format!("utils_is_directory original={} rust={}", r, c));
    }
    r
}

/// Builds a folder path under the current folder and creates the folder when it does not exist; 1, or 0 with the box
/// (line 0x28c, "unable to create directory") when it cannot be created.
///
/// `utils_get_user_folder(name, out)`: `_getcwd` (0x104 bytes) and `_makepath(out, 0, cwd, name, 0)`; an existing
/// folder (`utils_is_directory`) or one `_mkdir` creates gives 1.
/// Original: `utils_get_user_folder` (0x90bea0, utils.cpp, cdecl).
pub(crate) unsafe extern "C" fn utils_get_user_folder(name: usize, out: usize) -> u32 {
    let mut cwd = [0u8; 0x104];
    let getcwd: unsafe extern "C" fn(*mut u8, u32) -> usize = core::mem::transmute(FN_CRT_GETCWD);
    getcwd(cwd.as_mut_ptr(), 0x104);
    exe::crt_makepath(out as *mut u8, 0usize, cwd.as_ptr() as usize, name, 0usize);
    if (exe::utils_is_directory(out) as u32) != 0 {
        covered!("sx21b_13 user folder exists");
        return 1;
    }
    if exe::at_945bd2(out) == 0 { // _mkdir
        return 1;
    }
    let mut message = [0u8; 0x100];
    let format: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_CRT_SPRINTF);
    format(message.as_mut_ptr() as usize, 0xad419c, name);
    show_error_at(0xad4134, 0x28c);
    0
}

/// Comparer for `utils_get_user_folder`: the original first (it may create the folder); when it gave 1, the copy runs
/// from the same buffer and the path (0x104 bytes) and the value are compared.
pub(crate) unsafe extern "C" fn compare_utils_get_user_folder(name: usize, out: usize) -> u32 {
    let o = original_fn::<unsafe extern "C" fn(usize, usize) -> u32>(IDX_UTILS_GET_USER_FOLDER);
    let regions = [(out, 0x104usize)];
    let before = crate::comparison::MemorySnapshot::read(&regions);
    let r = o(name, out);
    if r != 1 {
        return r;
    }
    let after = crate::comparison::MemorySnapshot::read(&regions);
    before.write_back();
    let c = utils_get_user_folder(name, out);
    let mine = crate::comparison::MemorySnapshot::read(&regions);
    after.write_back();
    SCOREBOARD.record(after == mine && r == c, || format!("utils_get_user_folder: original {} rust {}, differences in {:?}", r, c, first_differences(&after, &mine)));
    r
}

/// Swaps `count` bytes between two buffers; a null first (line 0x16b) or second (line 0x172) buffer shows the box.
/// Original: `utils_swap_bytes` (0x90ba90, utils.cpp, cdecl).
pub(crate) unsafe extern "C" fn utils_swap_bytes(a: usize, b: usize, count: u32) {
    if a == 0 {
        show_error_at(0xad4134, 0x16b);
        return;
    }
    if b == 0 {
        show_error_at(0xad4134, 0x172);
        return;
    }
    covered!("sx21b_14 bytes swapped");
    for k in 0..count as usize { // sx21b_14: every byte
        let (x, y) = (read_u8(a + k), read_u8(b + k));
        write_u8(a + k, y);
        write_u8(b + k, x);
    }
}

/// Comparer for `utils_swap_bytes`: both buffers side by side (a null one shows the box: only the original).
pub(crate) unsafe extern "C" fn compare_utils_swap_bytes(a: usize, b: usize, count: u32) {
    let o = original_fn::<unsafe extern "C" fn(usize, usize, u32)>(IDX_UTILS_SWAP_BYTES);
    if a == 0 || b == 0 || count == 0 {
        return o(a, b, count);
    }
    let regions = [(a, count as usize), (b, count as usize)];
    let (_, _, equal, mo, mr) = crate::comparison::side_by_side(&regions, || o(a, b, count), || utils_swap_bytes(a, b, count));
    SCOREBOARD.record(equal, || format!("utils_swap_bytes({} bytes): differences in {:?}", count, first_differences(&mo, &mr)));
}

/// Copies a file to a new path through a heap buffer; 1 when copied, 0 when either file does not open.
///
/// `utils_copy_file(from, to)`: `fopen` "rb" and "wb"; the size from `fseek`/`ftell`; a buffer of that size, halved
/// down to 256 bytes while `malloc` fails; then blocks read (`fread`) and written (`fwrite`) until the size is copied;
/// the buffer freed, both files closed. Defect of the original: a file that reads short of its size loops for ever.
/// Original: `utils_copy_file` (0x90cc50, utils.cpp, cdecl).
pub(crate) unsafe extern "C" fn utils_copy_file(from: usize, to: usize) -> u32 {
    let source = exe::crt_fopen(from, 0x98f928); // "rb"
    if source == 0 {
        return 0;
    }
    let target = exe::crt_fopen(to, 0x9a7f28); // "wb"
    if target == 0 {
        exe::crt_fclose(source);
        return 0;
    }
    exe::crt_fseek(source, 0, 2);
    let size = exe::crt_ftell(source) as u32;
    exe::crt_fseek(source, 0, 0);
    let mut block = size;
    let mut buffer = exe::crt_malloc(block);
    while buffer == 0 {
        block >>= 1;
        if block < 0x100 {
            block = 0x100; // sx21b_14: at least 256 bytes
        }
        buffer = exe::crt_malloc(block);
    }
    covered!("sx21b_14 file copied");
    let mut left = size;
    while left != 0 {
        let got = exe::crt_fread(buffer, 1, block, source);
        exe::crt_fwrite(buffer, 1, got, target);
        left = left.wrapping_sub(got);
    }
    exe::crt_free(buffer);
    exe::crt_fclose(target);
    exe::crt_fclose(source);
    1
}

/// Comparer for `utils_copy_file`: it writes a file, so only the original runs.
pub(crate) unsafe extern "C" fn compare_utils_copy_file(from: usize, to: usize) -> u32 {
    original_fn::<unsafe extern "C" fn(usize, usize) -> u32>(IDX_UTILS_COPY_FILE)(from, to)
}

/// The game version text, "3.9.68", for the asserts and the error boxes.
/// Original: `utils_get_version_string` (0x90d130, utils.cpp, cdecl).
pub(crate) unsafe extern "C" fn utils_get_version_string() -> usize {
    covered!("sx21b_14 version asked");
    VERSION_STRING // sx21b_14: "3.9.68"
}

/// Comparer for `utils_get_version_string`: the pointer.
pub(crate) unsafe extern "C" fn compare_utils_get_version_string() -> usize {
    let r = original_fn::<unsafe extern "C" fn() -> usize>(IDX_UTILS_GET_VERSION_STRING)();
    let c = utils_get_version_string();
    SCOREBOARD.record(r == c, || format!("utils_get_version_string original={:#x} rust={:#x}", r, c));
    r
}

/// The shared buffer `utils_build_file_path` returns.
pub(crate) const G_FILE_PATH_BUFFER: usize = 0xde279c;

/// The game's command line (searched for "-ignoreenv").
pub(crate) const G_COMMAND_LINE: usize = 0xae2c98;

/// The C runtime's `getenv` (cdecl).
pub(crate) const FN_CRT_GETENV: usize = 0x947480;

/// The default folder of each folder key when the environment does not give one: the data folder for SI_DATA,
/// CM3_DATA and CM3_TACTICS, the game folder (empty) for CM3_TEMP, CM3_DEBUG and CM3_PREFS, and its own folder for the
/// others.
pub(crate) const FOLDER_KEYS: [(usize, usize); 12] = [
    (0x9c3718, 0x9c3824), // SI_DATA: "data"
    (0x9b5348, 0x9c3824), // CM3_DATA: "data"
    (0x987da0, 0xad9c64), // CM3_TEMP: ""
    (0x9b8df0, 0xad9c64), // CM3_DEBUG: ""
    (0x9cd36c, 0xad9c64), // CM3_PREFS: ""
    (0x9ccae4, 0x9c3824), // CM3_TACTICS: "data"
    (0xad4180, 0x9898f4), // CM3_TRAINING: "training"
    (0x9cedb8, 0xad4178), // CM3_HISTORY: "history"
    (0x9899e0, 0x9c3840), // CM3_PICTURES: "pictures"
    (0x9c382c, 0x9c3838), // CM3_SOUNDS: "sounds"
    (0xad416c, 0xad4164), // CM3_HELP: "help"
    (0xa80204, 0xad415c), // CM3_QSTART: "qstart"
];

/// The shared buffer `utils_format_ordinal` returns (0x64 bytes, up to the random table's end pointer).
pub(crate) const G_ORDINAL_BUFFER: usize = 0xde2734;

/// The words for zero to twenty, lower case and capitalised (the language file translates them).
pub(crate) const NUMBER_WORDS: [[usize; 21]; 2] = [
    [0xad4374, 0xad4370, 0xad436c, 0xad4364, 0xad435c, 0xad4354, 0xad4350, 0xad4348, 0xad4340, 0xad4338, 0xad4334,
     0xad432c, 0xad4324, 0xad4318, 0xad430c, 0xad4304, 0xad42fc, 0xad42f0, 0xad42e4, 0xad42d8, 0xad42d0],
    [0xad42c8, 0xad42c4, 0xad42c0, 0xad42b8, 0xad42b0, 0xad42a8, 0xad42a4, 0xad429c, 0xad4294, 0xad428c, 0xad4288,
     0xad4280, 0xad4278, 0xad426c, 0xad4260, 0xad4258, 0xad4250, 0xad4244, 0xad4238, 0xad422c, 0xad4224],
];

/// The random table's first entry and its end (the cursor is kept between them).
pub(crate) const RANDOM_TABLE_START: u32 = 0xaa2454;

pub(crate) const RANDOM_TABLE_END: u32 = 0xad4130;

/// The text the seed is logged into.
pub(crate) const G_SEED_TEXT: usize = 0xde1f64;

/// The C runtime's `_access`, `_stat` and `_getcwd` (cdecl).
pub(crate) const FN_CRT_ACCESS: usize = 0x9478d8;

pub(crate) const FN_CRT_STAT: usize = 0x9475b5;

pub(crate) const FN_CRT_GETCWD: usize = 0x946da0;

/// The game version text "3.9.68" (for the asserts and the error boxes).
pub(crate) const VERSION_STRING: usize = 0xad4394;

/// Reads the four-byte format marker of a file and restores the file position: the marker when it reads whole and is
/// 0xf1fffff1 or 0xf2fffff2, otherwise 0xf3fffff3.
///
/// `utils_read_file_format_marker(file)`: the position (`ftell`), `fseek(file, 4, SEEK_END)`, `fread` of 4 bytes, back
/// to the position (`fseek`, SEEK_SET). The seek goes 4 bytes past the end (not before it), so the read fails on an
/// ordinary file and the answer is 0xf3fffff3 (as the original).
/// Original: `utils_read_file_format_marker` (0x90c140, utils.cpp, cdecl).
pub(crate) unsafe extern "C" fn utils_read_file_format_marker(file: usize) -> u32 {
    let at = exe::crt_ftell(file);
    exe::crt_fseek(file, 4, 2);
    let mut marker = 0u32;
    let read = exe::crt_fread(&mut marker as *mut u32 as usize, 4, 1, file) == 1;
    exe::crt_fseek(file, at, 0);
    if read && (marker == MARKER_A || marker == MARKER_B) {
        covered!("sx21b_15 format marker found");
        marker
    } else {
        MARKER_INVALID // sx21b_15: no marker
    }
}

/// Comparer for `utils_read_file_format_marker`: the file goes back to its position, so the copy runs after the
/// original and the values are compared.
pub(crate) unsafe extern "C" fn compare_utils_read_file_format_marker(file: usize) -> u32 {
    let r = original_fn::<unsafe extern "C" fn(usize) -> u32>(IDX_UTILS_READ_FILE_FORMAT_MARKER)(file);
    let c = utils_read_file_format_marker(file);
    SCOREBOARD.record(r == c, || format!("utils_read_file_format_marker original={:#x} rust={:#x}", r, c));
    r
}

/// The file format markers the game recognises; any other read gives `MARKER_INVALID`.
pub(crate) const MARKER_A: u32 = 0xf1ff_fff1;

pub(crate) const MARKER_B: u32 = 0xf2ff_fff2;

pub(crate) const MARKER_INVALID: u32 = 0xf3ff_fff3;

/// Appends one four-byte value at the end of a file (`fseek` to the end, `fwrite`); returns what `fwrite` returns.
/// Original: `utils_append_u32_to_file` (0x90c1a0, utils.cpp, cdecl).
pub(crate) unsafe extern "C" fn utils_append_u32_to_file(file: usize, value: u32) -> u32 {
    exe::crt_fseek(file, 0, 2);
    let mut v = value;
    covered!("sx21b_16 value appended");
    exe::crt_fwrite(&mut v as *mut u32 as usize, 4, 1, file) // sx21b_16: four bytes
}

/// Comparer for `utils_append_u32_to_file`: it writes the file, so only the original runs.
pub(crate) unsafe extern "C" fn compare_utils_append_u32_to_file(file: usize, value: u32) -> u32 {
    original_fn::<unsafe extern "C" fn(usize, u32) -> u32>(IDX_UTILS_APPEND_U32_TO_FILE)(file, value)
}
