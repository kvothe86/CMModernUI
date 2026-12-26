use super::*;

/// Matches a container item name against a pattern with `*` (`*.` goes to the last dot), case-insensitively; the "{
/// Empty }" slot never matches.
///
/// `zipdir_match_filename_pattern(pattern, name)`: 1 if the item's name matches the pattern. "{ Empty }" (0xad6ad8, the
/// empty slot of the unpack list) never matches; a name equal to the pattern, or an empty pattern, matches; otherwise
/// letter by letter, case-insensitively (`exe::utils_char_to_lower`, only the low byte). `*.` skips the name up to the last dot; `*`
/// followed by anything else only matches if it is the end of the pattern. As in the original, the pattern ending
/// before the name also matches ("abc" matches "abcdef").
/// Original: `zipdir_match_filename_pattern` (0x933a00, zipdir.cpp, cdecl).
pub(crate) unsafe extern "C" fn zipdir_match_filename_pattern(default: *const u8, name: *const u8) -> u32 {
    let text = |p: *const u8| core::ffi::CStr::from_ptr(p as *const core::ffi::c_char).to_bytes();
    if text(name) == text(0xad6ad8 as *const u8) {
        return 0;
    }
    if text(name) == text(default) || *default == 0 {
        return 1;
    }
    let (mut i, mut j) = (0usize, 0usize);
    loop {
        let c = *default.add(i);
        if c == b'*' {
            if *default.add(i + 1) != b'.' {
                return (*default.add(i + 1) == 0) as u32;
            }
            // the last dot of the name (strchr 0x946540 with no other dot after it)
            loop {
                if *name.add(j) == b'.' && exe::at_946540(name.add(j + 1), b'.' as i32) == 0 {
                    break;
                }
                if *name.add(j) == 0 {
                    return 0;
                }
                j += 1;
            }
            i += 1;
        } else {
            let n = exe::utils_char_to_lower(*name.add(j) as u32);
            if exe::utils_char_to_lower(c as u32) != n {
                return 0;
            }
        }
        i += 1;
        j += 1;
        if *default.add(i) == 0 {
            return 1;
        }
    }
}

/// Reads the header and index of the open container `f` into a copy `h` of 0x416ec bytes, as the zipdir.cpp queries do
/// (each has its own copy of this stretch).
///
/// The header is 12 bytes (type, a4, how many) and the index 1000 items of 0x10c bytes (250 in the old types 1/2, which
/// become 3/4).
///
/// If the header does not arrive, `h` stays as it was (allocated memory, not zeroed, as in the original routine).
pub(crate) unsafe fn read_header_copy(h: usize, f: usize) {
    if exe::crt_fread(h, 0xc, 1, f) == 0 {
        return;
    }
    let kind = h as *mut u32;
    let mut old = false;
    if *kind == 1 {
        *kind = 3;
        old = true;
    }
    if *kind == 2 {
        *kind = 4;
        old = true;
    }
    exe::crt_fread(h + zip_header::CENTRAL_DIRECTORY, 0x10c, if old { 0xfa } else { 0x3e8 }, f);
}

/// reads the container header and returns dword +4 (0x16 .sav, 0x17 .qst; 0x14 on failure)
/// Original: `zget_archive_id` (0x9331c0, zipdir.cpp, cdecl).
pub(crate) unsafe extern "C" fn zget_archive_id(path: usize) -> u32 {
    let h = exe::crt_operator_new(0x416ec);
    if h == 0 {
        show_error_at(0xad6ab0, 0x250);
        return 0x14;
    }
    let f = exe::crt_fopen(path, 0x98f928);
    if f == 0 {
        exe::crt_operator_delete(h);
        return 0x14;
    }
    read_header_copy(h, f);
    exe::crt_fclose(f);
    let kind = read_u32(h);
    if kind != 3 && kind != 4 {
        exe::crt_operator_delete(h);
        return 0x14;
    }
    let id = read_u32(h + 4);
    exe::crt_operator_delete(h);
    id
}

// The id and the size only read the file and free what they allocate: both run side by side.

/// Adds up the uncompressed sizes of the items matching the pattern (signed int: negative above 2 GB, as in the
/// original).
///
/// `zget_matching_size(path, pattern)`: the sum of the (uncompressed) sizes of the items whose name matches the pattern
/// (`zipdir_match_filename_pattern`). The sum is a signed `int`, as in the original: above 2 GB it goes negative and the space check of
/// `load_game_data` always passes (fixing it is a separate decision, like the save above 2 GB). Out of memory, the
/// error box (zipdir.cpp 849) and 0; a container that does not open or is of an unknown type, 0.
/// Original: `zget_matching_size` (0x933860, zipdir.cpp, cdecl).
pub(crate) unsafe extern "C" fn zget_matching_size(path: usize, default: usize) -> i32 {
    let h = exe::crt_operator_new(0x416ec);
    if h == 0 {
        show_error_at(0xad6ab0, 0x351);
        return 0;
    }
    let f = exe::crt_fopen(path, 0x98f928);
    if f == 0 {
        exe::crt_operator_delete(h);
        return 0;
    }
    read_header_copy(h, f);
    exe::crt_fclose(f);
    let kind = read_u32(h);
    if kind != 3 && kind != 4 {
        exe::crt_operator_delete(h);
        return 0;
    }
    let mut sum = 0i32;
    let mut i = 0i32;
    while i < read_i32(h + 8) {
        let item = h + zip_header::CENTRAL_DIRECTORY + 0x10c * i as usize;
        if exe::zipdir_match_filename_pattern(default, item + 8) != 0 {
            sum = sum.wrapping_add(read_i32(item + 4));
        }
        i += 1;
    }
    exe::crt_operator_delete(h);
    sum
}

/// strcpy: copies C string origem (with terminator) to destino.
pub(crate) unsafe fn zipdir_c_strcpy(target: *mut u8, source: *const u8) {
    let t = core::ffi::CStr::from_ptr(source as *const core::ffi::c_char).to_bytes_with_nul();
    core::ptr::copy(t.as_ptr(), target, t.len());
}

/// strcat: appends C string origem to destino.
pub(crate) unsafe fn zipdir_c_strcat(target: *mut u8, source: *const u8) {
    let n = core::ffi::CStr::from_ptr(target as *const core::ffi::c_char).to_bytes().len();
    zipdir_c_strcpy(target.add(n), source);
}

/// The open type 3 item `z`, being written, is done and the item `name` starts right after it, as closing the container
/// and opening it again would do. False: the name is there already, or there is no room for it (`zopen` refuses the same).
unsafe fn next_item(z: usize, name: usize) -> bool {
    let at = |k: i32| z + 0x25 + 0x10c * k as usize;
    let text = |p: usize| core::ffi::CStr::from_ptr(p as *const core::ffi::c_char).to_bytes_with_nul();
    let (last, count) = (zf_read_i32(z, 0xc), zf_read_i32(z, 0x21));
    let Some(start) = read_u32(at(last)).checked_add(read_u32(at(last) + 4)) else { return false };
    if count >= 0x3e7 || (0..count).any(|k| text(at(k) + 8) == text(name)) {
        return false;
    }
    zf_write_i32(z, 8, 0);
    zf_write_i32(z, 0xc, count);
    zf_write_i32(z, 0x21, count + 1);
    write_u32(at(count), start);
    write_u32(at(count) + 4, 0);
    zipdir_c_strcpy((at(count) + 8) as *mut u8, name as *const u8);
    true
}

/// Turns each folder file matching the pattern (FindFirstFile) into a container item: zopen for writing, fread/zwrite
/// in 0x30d40-byte blocks, zclose.
///
/// `zadd_matching_files(path, folder, pattern, a4, kind)`: each file in the folder that `FindFirstFile` finds with the
/// pattern (`exe::file_find_first`/`exe::file_find_next`, files only, in the system's order) becomes a container item:
/// `zopen` for writing (`exe::zopen`, creates the container with `a4`/`kind` if it does not exist) + `fread`
/// (`exe::crt_fread`) in blocks of 0x30d40 into the item's read buffer (`zfile::READ_BUFFER`) + `zwrite`
/// (`exe::zwrite`) + `zclose` (`exe::zclose`). 1 at the end; 0 if nothing matches. A file that does not open or an item
/// refused: the error box (zipdir.cpp 797 / 805) and 0, without closing the search (as the original).
/// Speed: a type 3 container (a save) stays open for all the files (`next_item`); the original opened it, read its index,
/// wrote it back and closed it for every one of the 200, with a virus scanner looking at the whole save each time.
/// Original: `zadd_matching_files` (0x933610, zipdir.cpp, cdecl).
pub(crate) unsafe extern "C" fn zadd_matching_files(path: usize, folder: usize, default: usize, a4: u32, kind: u32) -> u32 {
    covered!("save pack");
    // the search (handle +0, name +0x10, filter +0x110) and the built path
    let mut found = [0u8; 0x114];
    let mut search = [0u8; 0x104];
    let found_p = found.as_mut_ptr() as usize;
    exe::crt_makepath(search.as_mut_ptr(), 0, folder, default, 0);
    if exe::file_find_first(search.as_mut_ptr() as usize, found_p, 0) != 0 {
        return 0;
    }
    let mut z = 0usize;
    loop {
        exe::crt_makepath(search.as_mut_ptr(), 0, folder, found_p + file_find_state::FILE_NAME, 0);
        let f = exe::crt_fopen(search.as_mut_ptr() as usize, 0x98f928);
        if f == 0 {
            exe::zclose(&mut z);
            show_error_at(0xad6ab0, 0x31d);
            return 0;
        }
        if z == 0 {
            z = exe::zopen(path, found_p + file_find_state::FILE_NAME, 1, a4, kind);
        } else if !next_item(z, found_p + file_find_state::FILE_NAME) {
            exe::zclose(&mut z);
        }
        if z == 0 {
            show_error_at(0xad6ab0, 0x325);
            exe::crt_fclose(f);
            return 0;
        }
        let mut n = exe::crt_fread(z + zfile::READ_BUFFER, 1, 0x30d40, f) as i32;
        while n > 0 {
            (exe::zwrite(z + zfile::READ_BUFFER, (1) as u32, (n) as u32, z) as i32);
            n = exe::crt_fread(z + zfile::READ_BUFFER, 1, 0x30d40, f) as i32;
        }
        exe::crt_fclose(f);
        // (an empty file leaves no item: `zclose` does not write the index then)
        if zf_read_i32(z, 0x19) != 3 || zf_read_i32(z, 0x29 + 0x10c * zf_read_i32(z, 0xc) as usize) == 0 {
            exe::zclose(&mut z);
        }
        if exe::file_find_next((found_p) as *mut u8) != 0 {
            break;
        }
    }
    exe::zclose(&mut z);
    exe::file_find_close(found_p);
    1
}

// simplification: creates items in the container (and the file, if it does not exist); does not run twice. The proof of the
// save compares the .qst saved with and without the batch.

/// Turns each container item whose name matches the pattern into a folder file (zopen for reading, zread in
/// 0x30d40-byte blocks, fwrite).
///
/// `zextract_matching_files(path, folder, pattern)`: copies the names of the index's 1000 slots (the empty ones as "{
/// Empty }") into a list of 0x104 bytes per name (malloc `exe::crt_malloc`); each name that matches the pattern
/// (`exe::zipdir_match_filename_pattern`) and opens (`exe::zopen` reading, a4 0x15, kind 4) becomes a file in the
/// folder ("wb"), in blocks of 0x30d40 read by `zread` (`exe::zread`) into the item's write buffer
/// (`zfile::WRITE_BUFFER`). 1 if it extracted any. A file that cannot be created: 0 (closes the item).
///
/// Stack garbage in the original: on the error paths (out of memory for the list, a container that does not open or is
/// of an unknown type) it closes the item from a local variable that was never written; here it starts at 0. Out of
/// memory for the index, the error box (zipdir.cpp 642) writes the name "zipdir" over the answer (the same stack slot)
/// and the list carries on without the names (memory from the allocation).
/// Original: `zextract_matching_files` (0x933320, zipdir.cpp, cdecl).
pub(crate) unsafe extern "C" fn zextract_matching_files(path: usize, folder: usize, default: usize) -> u32 {
    covered!("save unpack");
    crate::history_files::close_all();
    let mut z = 0usize;
    let mut reply = 0u32;
    let error = |nomes: usize, z: &mut usize| {
        if nomes != 0 {
            exe::crt_free(nomes);
        }
        if *z != 0 {
            exe::zclose(z);
        }
        0u32
    };
    let nomes = exe::crt_malloc(0x3f7a0);
    if nomes == 0 {
        return error(0, &mut z);
    }
    let h = exe::crt_operator_new(0x416ec);
    if h == 0 {
        show_error_at(0xad6ab0, 0x282);
        // simplification: the source file name that 0x944cff splits off lands in the reply cell
        reply = u32::from_le_bytes(*b"zipd");
    } else {
        let f = exe::crt_fopen(path, 0x98f928);
        if f == 0 {
            exe::crt_operator_delete(h);
            return error(nomes, &mut z);
        }
        if exe::crt_fread(h, 0xc, 1, f) != 0 {
            let kind = h as *mut u32;
            let mut old = false;
            if *kind == 1 {
                *kind = 3;
                old = true;
            }
            if *kind == 2 {
                *kind = 4;
                old = true;
            }
            exe::crt_fread(h + zip_header::CENTRAL_DIRECTORY, 0x10c, if old { 0xfa } else { 0x3e8 }, f);
        }
        exe::crt_fclose(f);
        let kind = read_u32(h);
        if kind != 3 && kind != 4 {
            exe::crt_operator_delete(h);
            return error(nomes, &mut z);
        }
        for i in 0..0x3e8usize {
            let source = if (i as i32) < read_i32(h + 8) { h + zip_header::CENTRAL_DIRECTORY + 8 + 0x10c * i } else { 0xad6ad8 };
            zipdir_c_strcpy((nomes + 0x104 * i) as *mut u8, source as *const u8);
        }
        exe::crt_operator_delete(h);
    }
    let mut target = [0u8; 0x104];
    for i in 0..0x3e8usize {
        let name = nomes + 0x104 * i;
        if exe::zipdir_match_filename_pattern(default, name) == 0 {
            continue;
        }
        z = exe::zopen(path, name, 0, 0x15, 4);
        if z == 0 {
            continue;
        }
        reply = 1;
        exe::crt_makepath(target.as_mut_ptr(), 0, folder, name, 0);
        let g = exe::crt_fopen(target.as_mut_ptr() as usize, 0x9a7f28);
        if g == 0 {
            return error(nomes, &mut z);
        }
        let mut n = exe::zread(z + zfile::WRITE_BUFFER, (1) as u32, (0x30d40) as u32, z) as i32;
        while n > 0 {
            exe::crt_fwrite(z + zfile::WRITE_BUFFER, 1, (n) as u32, g);
            n = exe::zread(z + zfile::WRITE_BUFFER, (1) as u32, (0x30d40) as u32, z) as i32;
        }
        exe::crt_fclose(g);
        exe::zclose(&mut z);
    }
    exe::crt_free(nomes);
    reply
}

// simplification: creates files in the temporary folder and allocates; does not run twice. The load in the save proof
// (--sav) goes through here; saving does not.

// simplification: deletes files; does not run twice. Saving the .qst goes through here (create_game).

//
// The ZFILE (0xa3191 bytes, from zopen 0x9326e0): +0 the CRT FILE, +4 mode (1 writing), +8 position
// logical (uncompressed bytes), +0xc the item, +0x10/+0x14 RLE repetition (delivered/count),
// +0x18 the repeat byte, +0x19 header (type +0x19, a4 +0x1d, count +0x21) and index
// (+0x25, 0x10c per item: position, uncompressed size, name), read buffer +0x41705 and
// write +0x72445 (0x30d40 each), cursors +0xa3185 (read), +0xa3189 (write), +0xa318d (items read).
// RLE: byte <= 0x80 is emitted as is; > 0x80 = (byte − 0x80) copies of the next byte (1 to 0x7f).

/// Reads an unaligned i32 at offset o of the ZFILE.
pub(crate) unsafe fn zf_read_i32(z: usize, o: usize) -> i32 {
    read_i32(z + o)
}

/// Writes an unaligned i32 at offset o of the ZFILE.
pub(crate) unsafe fn zf_write_i32(z: usize, o: usize, v: i32) {
    write_i32(z + o, v)
}

/// Next compressed byte from the read buffer, refilling it with an fread of 0x30d40 bytes when exhausted.
pub(crate) unsafe fn zf_next_byte(z: usize) -> u8 {
    let c = zf_read_i32(z, 0xa3185);
    if c < zf_read_i32(z, 0xa318d) {
        let b = read_u8(z + zfile::READ_BUFFER + c as usize);
        zf_write_i32(z, 0xa3185, c + 1);
        return b;
    }
    // simplification: the branch marks the block, not each call (zread runs millions of times during loading)
    covered!("save zread block");
    zf_write_i32(z, 0xa318d, exe::crt_fread(z + zfile::READ_BUFFER, 1, 0x30d40, zf_read_i32(z, 0) as usize) as i32);
    let b = read_u8(z + zfile::READ_BUFFER);
    zf_write_i32(z, 0xa3185, 1);
    b
}

/// Reads from the item like fread, clipped at the item end; on type 4 decodes the RLE (a run may span calls).
///
/// `zread(buf, size, count, z)` like `fread`, inside the item opened for reading (otherwise 0): the request (`size ×
/// count`, int) is clipped at the end of the item and added to the logical position. Type 3: a direct `fread` of
/// `request / size` items. Type 4: decodes the RLE; a run can span calls (+0x10 of +0x14). Returns `request / size`
/// (signed division, as the original: `size` 0 crashes both).
/// Original: `zread` (0x932c30, zipdir.cpp, cdecl).
pub(crate) unsafe extern "C" fn zipdir_zread(buf: *mut u8, size: i32, how_many: i32, z: usize) -> i32 {
    if z == 0 || zf_read_i32(z, 4) != 0 {
        return 0;
    }
    let size_of_item = zf_read_i32(z, 0x29 + 0x10c * zf_read_i32(z, 0xc) as usize);
    let mut request = size.wrapping_mul(how_many);
    let pos = zf_read_i32(z, 8);
    if pos > size_of_item.wrapping_sub(request) {
        request = size_of_item.wrapping_sub(pos);
        if request <= 0 {
            return 0;
        }
    }
    let end = zf_read_i32(z, 8).wrapping_add(request);
    zf_write_i32(z, 8, end);
    if zf_read_i32(z, 0x19) != 4 {
        covered!("save zread type 3");
        let q = request / size;
        zf_write_i32(z, 8, size.wrapping_mul(q).wrapping_sub(request).wrapping_add(end));
        return exe::crt_fread((buf) as usize, (size) as u32, (q) as u32, zf_read_i32(z, 0) as usize) as i32;
    }
    let mut k = 0i32;
    if request > 0 {
        'away: loop {
            // the rest of the pending repeat
            let n = zf_read_i32(z, 0x14);
            if n != 0 && zf_read_i32(z, 0x10) < n {
                loop {
                    if k >= request {
                        break 'away;
                    }
                    *buf.add(k as usize) = read_u8(z + zfile::RLE_REPEAT_BYTE);
                    k += 1;
                    let e = zf_read_i32(z, 0x10) + 1;
                    zf_write_i32(z, 0x10, e);
                    if e >= zf_read_i32(z, 0x14) {
                        break;
                    }
                }
            }
            if k >= request {
                break;
            }
            zf_write_i32(z, 0x14, 0);
            zf_write_i32(z, 0x10, 0);
            loop {
                let b = zf_next_byte(z);
                if b <= 0x80 {
                    *buf.add(k as usize) = b;
                    k += 1;
                } else {
                    zf_write_i32(z, 0x14, b as i32 - 0x80);
                    write_u8(z + zfile::RLE_REPEAT_BYTE, zf_next_byte(z));
                }
                if zf_read_i32(z, 0x14) == 0 {
                    if k >= request {
                        break 'away;
                    }
                    continue;
                }
                if k < request {
                    continue 'away;
                }
                break 'away;
            }
        }
    }
    request / size
}

// simplification: reads from the file and advances the FILE and item cursors; does not run twice. The save proof
// (loading, --sav) and saving (zseek rereads through zread) go through here.

/// Puts a compressed byte in the write buffer, flushing it with fwrite when full.
pub(crate) unsafe fn zf_put_byte(z: usize, b: u8) {
    let p = zf_read_i32(z, 0xa3189);
    if p < 0x30d40 {
        write_u8(z + zfile::WRITE_BUFFER + p as usize, b);
        zf_write_i32(z, 0xa3189, p + 1);
        return;
    }
    // simplification: the branch flags the block, not each call (zwrite runs millions of times in the save)
    covered!("save zwrite block");
    exe::crt_fwrite(z + zfile::WRITE_BUFFER, 1, (p) as u32, zf_read_i32(z, 0) as usize);
    zf_write_i32(z, 0xa3189, 1);
    write_u8(z + zfile::WRITE_BUFFER, b);
}

/// Writes to the item like fwrite and adds to the size in the index; on type 4 encodes the RLE (runs of up to 0x7f kept
/// across calls).
///
/// `zwrite(buf, size, count, z)` like `fwrite`, in the item opened for writing (otherwise 0): adds `size × how_many` to
/// the item's size in the index and to the logical position. Type 3: a direct `fwrite` (`exe::crt_fwrite`, returns
/// whatever it returns). Type 4: encodes the RLE byte by byte, keeping the run in `zfile::RLE_REPEAT_BYTE`/+0x14
/// between calls; a different byte closes the run (1 with byte <= 0x80 goes out as a literal, otherwise the pair 0x80 +
/// n, byte); at 0x7f the pair goes out and the run restarts. Returns `how_many`.
/// Original: `zwrite` (0x932e10, zipdir.cpp, cdecl).
pub(crate) unsafe extern "C" fn zipdir_zwrite(buf: *const u8, size: i32, how_many: i32, z: usize) -> i32 {
    if z == 0 || zf_read_i32(z, 4) != 1 {
        return 0;
    }
    let item = 0x29 + 0x10c * zf_read_i32(z, 0xc) as usize;
    let total = size.wrapping_mul(how_many);
    zf_write_i32(z, item, zf_read_i32(z, item).wrapping_add(total));
    zf_write_i32(z, 8, zf_read_i32(z, 8).wrapping_add(total));
    if zf_read_i32(z, 0x19) != 4 {
        covered!("save zwrite type 3");
        return exe::crt_fwrite((buf) as usize, (size) as u32, (how_many) as u32, zf_read_i32(z, 0) as usize) as i32;
    }
    let repeated = (z + zfile::RLE_REPEAT_BYTE) as *mut u8;
    let mut k = 0i32;
    while k < total {
        let n = zf_read_i32(z, 0x14);
        if n != 0 {
            let c = *repeated;
            if *buf.add(k as usize) == c {
                if n.wrapping_add(0x80) < 0xff {
                    zf_write_i32(z, 0x14, n + 1);
                    k += 1;
                    continue;
                }
                // 0x7f copies: emit the pair and start over
                covered!("save zwrite pair 0x7f");
                zf_put_byte(z, (n as u8).wrapping_add(0x80));
                zf_put_byte(z, *repeated);
            } else if n <= 1 && c <= 0x80 {
                zf_put_byte(z, c);
            } else {
                let count = (n as u8).wrapping_add(0x80);
                zf_put_byte(z, count);
                zf_put_byte(z, *repeated);
            }
        }
        zf_write_i32(z, 0x14, 1);
        *repeated = *buf.add(k as usize);
        k += 1;
    }
    how_many
}

// simplification: writes to the file (buffer and fwrite) and changes the index; does not run twice. The save proof
// compares the type-4 .qst saved with and without the batch.

/// An item did not reach the disk whole since `save_game_data` began.
pub(crate) static ZIP_WRITE_FAILED: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);

/// Closes a container item: when writing, flushes the buffer, closes the pending RLE run and rewrites header and index
/// at the start; closes the file and frees the item.
///
/// `zclose(&z)`. Writing: flushes the write buffer; if the item has a size, on type 4 it closes the pending run
/// directly in the file (literal or pair, as in zwrite) and rewrites the whole header + index (0x416ec bytes) at the
/// start (`fseek` 0). Reading: clears the read cursors. Closes the FILE, frees the ZFILE and clears the pointer.
/// Original: `zclose` (0x932b00, zipdir.cpp, cdecl).
pub(crate) unsafe extern "C" fn zclose(zz: *mut usize) {
    let z = *zz;
    if z == 0 {
        return;
    }
    covered!("save zclose");
    let f = || zf_read_i32(z, 0) as usize;
    if zf_read_i32(z, 4) == 1 {
        let n = zf_read_i32(z, 0xa3189);
        if n > 0 {
            exe::crt_fwrite(z + zfile::WRITE_BUFFER, 1, (n) as u32, f());
            zf_write_i32(z, 0xa3189, 0);
        }
    } else {
        zf_write_i32(z, 0xa318d, 0);
        zf_write_i32(z, 0xa3185, 0);
    }
    if zf_read_i32(z, 4) == 1 && zf_read_i32(z, 0x29 + 0x10c * zf_read_i32(z, 0xc) as usize) != 0 {
        let n = zf_read_i32(z, 0x14);
        if zf_read_i32(z, 0x19) == 4 && n != 0 {
            if n <= 1 && *((z + zfile::RLE_REPEAT_BYTE) as *const u8) <= 0x80 {
                exe::crt_fwrite(z + zfile::RLE_REPEAT_BYTE, 1, (1) as u32, f());
            } else {
                let mark = (n as u8).wrapping_add(0x80);
                exe::crt_fwrite(&mark as *const u8 as usize, 1, (1) as u32, f());
                exe::crt_fwrite(z + zfile::RLE_REPEAT_BYTE, 1, (1) as u32, f());
            }
        }
        exe::crt_fseek(f(), 0, (0) as u32);
        exe::crt_fwrite(z + zfile::HEADER, 0x416ec, (1) as u32, f());
    }
    let failed = zf_read_i32(z, 4) == 1 && read_u32(f() + 0xc) & 0x20 != 0;
    if exe::crt_fclose(f()) != 0 && zf_read_i32(z, 4) == 1 || failed {
        ZIP_WRITE_FAILED.store(true, core::sync::atomic::Ordering::Relaxed);
    }
    zf_write_i32(z, 0, 0);
    exe::crt_operator_delete(z);
    *zz = 0;
}

// simplification: writes, closes the file and frees; one-shot effect. The save proof compares the written .qst.

