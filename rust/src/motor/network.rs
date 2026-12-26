use super::*;





































































































/// Delivers the screen manager's packet like the click senders: a local current record (player 0) has it applied to
/// the local Display (`Display::process_command_packet` 0x564080 with the session and 0), otherwise it is sent to its
/// player (`scrman_send_packet`, failing: the box `scrman.cpp <line>`). No echo Display here.
pub(crate) unsafe fn scrman_apply_or_send(sm: usize, line: u32) {
    use screen_history as h;
    if read_u16(screen_record(sm) + h::NETWORK_PLAYER) == 0 {
        exe::display_process_command_packet(sm + h::LOCAL_DISPLAY, read_usize(sm + h::NETWORK), 0, sm + h::NET_BUFFER);
        return;
    }
    covered!("tel40_1 click packet to a remote manager");
    scrman_send_packet(sm, line);
}

/// The scroll packet of an area into the network send buffer: the position to 0, command 0xf (box line
/// `network.h 133`), the area as a word (134) and the first visible row as a dword (136).
pub(crate) unsafe fn area_scroll_row_packet(area: u32, row: u32) {
    write_u32(NET_SEND_BUFFER + network_buffer::POS, 0);
    if network_buffer_room(NET_SEND_BUFFER, 1, 0x85) {
        write_u8(network_buffer_cursor(NET_SEND_BUFFER), 0xf);
        network_buffer_advance(NET_SEND_BUFFER, 1);
    }
    if network_buffer_room(NET_SEND_BUFFER, 2, 0x86) {
        write_u16(network_buffer_cursor(NET_SEND_BUFFER), area as u16);
        network_buffer_advance(NET_SEND_BUFFER, 2);
    }
    if network_buffer_room(NET_SEND_BUFFER, 4, 0x88) {
        write_u32(network_buffer_cursor(NET_SEND_BUFFER), row); // tel40_1: the first visible row
        network_buffer_advance(NET_SEND_BUFFER, 4);
    }
}

/// The status packet into the screen manager's buffer: command 7, the two numbers as dwords (box line `network.h 136`
/// each) and the text (`scrman_net_put_text`: its length with the terminator, then the text with no room check).
pub(crate) unsafe fn status_message_packet(sm: usize, text: usize, value: u32, total: u32) {
    scrman_command_packet(sm, 7); // tel40_1: the status command
    scrman_net_put(sm, value, 4, 0x88);
    scrman_net_put(sm, total, 4, 0x88);
    scrman_net_put_text(sm, text);
}

/// Side by side over the packet a sender builds before delivering it: the copy's builder runs first into the
/// NetworkBuffer `buf`, its bytes are kept and the buffer (position and the `need` bytes) restored; then the original
/// runs once, building and delivering, and the bytes it left are compared with the copy's. No room for the `need`
/// bytes: only the original (the error box does not run twice).
pub(crate) unsafe fn compare_packet_build(name: &str, buf: usize, need: usize, build: impl FnOnce(), original: impl FnOnce()) {
    let data = read_usize(buf + network_buffer::DATA);
    if data == 0 || need > read_u32(buf + network_buffer::CAPACITY) as usize {
        return original();
    }
    let pos = read_u32(buf + network_buffer::POS);
    let saved = core::slice::from_raw_parts(data as *const u8, need).to_vec();
    build();
    let n = read_u32(buf + network_buffer::POS) as usize;
    let copy = core::slice::from_raw_parts(data as *const u8, n.min(need)).to_vec();
    core::ptr::copy_nonoverlapping(saved.as_ptr(), data as *mut u8, need);
    write_u32(buf + network_buffer::POS, pos);
    original();
    let got = core::slice::from_raw_parts(data as *const u8, copy.len());
    SCOREBOARD.record(n == need && got == &copy[..], || format!("{}: packet {:x?} (length {}), copy {:x?} (length {})", name, got, need, copy, n));
}

/// `Guio::get_fields` (0x5ee4a0, by its address) on `item`.
pub(crate) unsafe fn click_guio_fields(item: usize) -> GuioFields {
    type Get = unsafe extern "thiscall" fn(usize, *mut u32, *mut u32, *mut u32, *mut u32, *mut u32, *mut u32, *mut u32, *mut u32, *mut u16, *mut u16,
        *mut u32, *mut u16, *mut u16, *mut usize, *mut u32, *mut u32, *mut u32, *mut u16, *mut u32);
    let get: Get = core::mem::transmute(FN_GUIO_GET_FIELDS);
    let mut f = GuioFields::default();
    get(item, &mut f.flags, &mut f.x1, &mut f.y1, &mut f.x2, &mut f.y2, &mut f.column, &mut f.row, &mut f.style, &mut f.colour, &mut f.highlight,
        &mut f.colour_c, &mut f.font, &mut f.text_colour, &mut f.text, &mut f.max_length, &mut f.id, &mut f.data, &mut f.area, &mut f.target);
    f
}

/// The widget's text as the click packet copies it (the text with its terminator; empty with no text).
pub(crate) unsafe fn guio_text_copy(text: usize) -> Vec<u8> {
    if text == 0 {
        return vec![0];
    }
    let n = c_string_len(text) + 1;
    core::slice::from_raw_parts(text as *const u8, n).to_vec()
}

/// One inline write into the network send buffer (`NET_SEND_BUFFER`): with room for `size` bytes it is written and
/// the position advances; without, the box `network.h <line>`.
pub(crate) unsafe fn send_buffer_put(value: u32, size: u32, line: u32) {
    if !network_buffer_room(NET_SEND_BUFFER, size, line) {
        return;
    }
    let at = network_buffer_cursor(NET_SEND_BUFFER);
    match size {
        1 => write_u8(at, value as u8),
        2 => write_u16(at, value as u16),
        _ => write_u32(at, value),
    }
    network_buffer_advance(NET_SEND_BUFFER, size);
}

/// The "Network Error" box of display.cpp at `line` (as `display_send_keepalive`'s): the version string, then the box
/// with the game's title and message texts (no mouse reset).
pub(crate) unsafe fn display_network_error(line: u32) {
    let version: unsafe extern "C" fn(*mut u8, *mut u8, u32) -> usize = core::mem::transmute(FN_UTILS_GET_VERSION_STRING);
    let format: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_CRT_SPRINTF);
    let text: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_LANGLIB_SPRINTF);
    let (mut name, mut ext) = ([0u8; 256], [0u8; 256]);
    exe::crt_strtok(DISPLAY_CPP, 0usize, 0usize, name.as_mut_ptr(), ext.as_mut_ptr());
    let v = version(name.as_mut_ptr(), ext.as_mut_ptr(), line);
    format(0xae24d0, 0x9870e8, v, name.as_ptr(), ext.as_ptr(), line);
    text(0xae28bc, 0x9c3814);
    text(0xae26c4, 0x9c37b0, 0xae24d0usize);
    exe::gui_show_message_box(0xae28bcusize, 0xae26c4usize, 0);
}

/// Whether `size` more bytes fit at the position (`POS + size <= CAPACITY`, unsigned); otherwise the "Error" box of
/// network.h at `line` (the left button let go) and false.
pub(crate) unsafe fn network_buffer_room(buf: usize, size: u32, line: u32) -> bool {
    if read_u32(buf + network_buffer::POS).wrapping_add(size) > read_u32(buf + network_buffer::CAPACITY) {
        tel26_error_box(NETWORK_H, line);
        return false;
    }
    true
}

/// The address of the position in the buffer.
pub(crate) unsafe fn network_buffer_cursor(buf: usize) -> usize {
    read_usize(buf + network_buffer::DATA).wrapping_add(read_u32(buf + network_buffer::POS) as usize)
}

/// Advances the position by `n`.
pub(crate) unsafe fn network_buffer_advance(buf: usize, n: u32) {
    write_u32(buf + network_buffer::POS, read_u32(buf + network_buffer::POS).wrapping_add(n));
}

/// Side by side over a network buffer call: the buffer header and `bytes` (address, size) as data; no room only the
/// original (the error box).
pub(crate) unsafe fn compare_network_buffer(buf: usize, size: u32, bytes: (usize, usize), what: &str, original: impl FnOnce(), rust: impl FnOnce()) {
    if read_u32(buf + network_buffer::POS).wrapping_add(size) > read_u32(buf + network_buffer::CAPACITY) {
        // simplification: the error box does not run twice
        return original();
    }
    let reg = [(buf, 12), bytes];
    let (_, _, same, mo, mr) = crate::comparison::side_by_side_light(&reg, original, rust);
    SCOREBOARD.record(same, || format!("network buffer {} (buffer {:#x}): differences {:?}", what, buf, first_differences(&mo, &mr)));
}

/// The part of `path` after the last `folder` in it, from its second character, with ':' turned into '\' (empty when
/// `folder` is not in it).
pub(crate) unsafe fn display_media_tail(path: usize, folder: &[u8]) -> Option<[u8; 0x104]> {
    let name = folder.as_ptr();
    let mut found = exe::crt_strstr(path, name as usize);
    if found == 0 {
        return None;
    }
    let mut at = found + folder.len() - 1;
    loop {
        found = exe::crt_strstr(at, name as usize);
        if found == 0 {
            break;
        }
        at = found + folder.len() - 1;
    }
    if at == path {
        return None;
    }
    let mut out = [0u8; 0x104];
    let mut i = 0;
    let mut s = at + 1;
    loop {
        let c = read_u8(s);
        out[i] = if c == b':' { b'\\' } else { c };
        if c == 0 {
            break;
        }
        i += 1;
        s += 1;
    }
    Some(out)
}

/// The Display fields `Display::reset` writes, with their size (the area and widget tables and the buffers apart).
pub(crate) fn display_reset_fields(d: usize) -> Vec<(usize, usize)> {
    [
        (display_life::KEY_ITEM, 2), (display_life::KEY_STATE, 1), (display_list::INPUT_MODE, 4), (display_list::AREA_ORDER_COUNT, 2),
        (display_list::ITEM_ORDER_COUNT, 2), (display_list::ITEM_COUNT, 2), (display_life::AREA_COUNT, 2), (display_list::OPEN_POPUP_AREA, 2),
        (display_list::SCROLL_AREA, 2), (display_list::DRAG_ITEM, 2), (display_list::LAID_OUT, 4), (display_list::DRAG_MOUSE_X, 4),
        (display_list::DRAG_MOUSE_Y, 4), (display_list::DRAG_RECT, 0x10), (display_life::DRAG_RECT_END, 4), (display_list::OVERFLOW, 4),
        (display_life::AREA_OVERFLOW, 4), (display_list::NEXT_TEXT_FOCUS, 2), (display_life::DWORD_551, 4), (display_list::KEEPALIVE_SENT, 4),
        (display_list::SCREEN_CLEARED, 4), (display_list::DRAG_IMAGE, 4)].iter().map(|&(f, n)| (d + f, n)).collect()
}

/// Puts a word or a byte into the display packet buffer inline (as the original inlines it): with room for `size`
/// (else the box network.h at `line`) the value is written at the position, which advances.
pub(crate) unsafe fn display_packet_put(value: u32, size: u32, line: u32) {
    if network_buffer_room(DISPLAY_PACKET_BUFFER, size, line) {
        let at = network_buffer_cursor(DISPLAY_PACKET_BUFFER);
        if size == 2 {
            write_u16(at, value as u16);
        } else {
            write_u8(at, value as u8);
        }
        network_buffer_advance(DISPLAY_PACKET_BUFFER, size);
    }
}

/// The bytes `Display::add_area` puts in the display packet buffer.
pub(crate) fn display_add_area_packet_size(columns: u32, column_weights: usize, rows: u32, row_weights: usize) -> u32 {
    let mut n = 8 + 1 + 1 + 1 + 1 + 4 + 2 + 2;
    if column_weights != 0 {
        n += 2 + (columns & 0xff);
    }
    if row_weights != 0 {
        n += 2 + (rows & 0xff);
    }
    n
}

/// The "Network Error" box of a display.cpp line: the version line in 0xae24d0, the title and the text through
/// `langlib_sprintf` (0xae28bc, 0xae26c4 with the format 0x9c37b0) and the message box.
pub(crate) unsafe fn display_network_error_box(line: u32) {
    let version: unsafe extern "C" fn(*mut u8, *mut u8, u32) -> usize = core::mem::transmute(FN_UTILS_GET_VERSION_STRING);
    let format: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_CRT_SPRINTF);
    let text: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_LANGLIB_SPRINTF);
    let (mut name, mut ext) = ([0u8; 256], [0u8; 256]);
    exe::crt_strtok(DISPLAY_CPP, 0usize, 0usize, name.as_mut_ptr(), ext.as_mut_ptr());
    let v = version(name.as_mut_ptr(), ext.as_mut_ptr(), line);
    // like tel26_error_box: the three arguments of the version call are the rest of the format
    format(0xae24d0, 0x9870e8, v, name.as_ptr(), ext.as_ptr(), line);
    text(0xae28bc, 0x9c3814);
    text(0xae26c4, 0x9c37b0, 0xae24d0usize);
    exe::gui_show_message_box(0xae28bc, 0xae26c4, 0);
}

/// `Display::draw_screen(-1, -1, -1, -1)` (0x55f300): the whole screen.
pub(crate) unsafe fn draw_whole_screen(d: usize) {
    exe::display_draw_screen(d, u32::MAX, u32::MAX, u32::MAX, u32::MAX);
}

/// Whether the Display's areas and items are the ones the screen packet announced (commands 8 and 9): with an announced
/// area count (`display_life::WORD_53B` ≠ 0) the area count and the item count must equal the announced ones.
pub(crate) unsafe fn screen_complete(d: usize) -> bool {
    let areas = read_u16(d + display_life::WORD_53B);
    areas == 0 || (read_u16(d + display_life::AREA_COUNT) == areas && read_u16(d + display_list::ITEM_COUNT) == read_u16(d + display_life::WORD_539))
}

/// Command 0, a new screen: the Display reset (releasing), the channel, the packet's picture, colour format, counts and
/// focus, the picture localised and made the screen manager's background, and the answer (status 2, reply 0).
///
/// `Display::reset(1)` (0x55f7c0) first; [0xae2914] = the player (word). The new screen fields are read
/// (`read_new_screen`) into `display_life::WORD_53B` (areas), `WORD_539` (items), `display::FOCUS_FLAGS` and
/// `FOCUS_ITEM`; `display_packet::COLOUR_FORMAT` = the colour byte sign-extended; `display_localise_media_path(picture, 1)`
/// and `ScreenManager::set_background_picture(picture)` (0x7feeb0); then `answer_screen_section` with status 2 and 0.
pub(crate) unsafe fn command_new_screen(d: usize, session: usize, player: u32, r: &mut PacketReader, fr: &mut CommandFrame) -> u16 {
    covered!("tel37_5 new screen");
    display_method1(0x55f7c0, d, 1);
    // (as the host does for its own new screen, monitor_build_screen: a button still held clicked what came under it)
    write_u32(G_MOUSE_LEFT_BUTTON_DOWN, 0);
    write_u16(SCREEN_CHANNEL, player as u16);
    let mut f = new_screen_fields(d);
    read_new_screen(r, fr, &mut f);
    write_u16(d + display_life::WORD_53B, f.area_count);
    write_u16(d + display_life::WORD_539, f.item_count);
    write_u8(d + display::FOCUS_FLAGS, f.focus_flags);
    write_u16(d + display::FOCUS_ITEM, f.focus_item);
    write_u32(d + display_packet::COLOUR_FORMAT, fr.sx8(frame::FLAG_BYTE));
    localise_media_path(fr.addr(frame::PICTURE), 1);
    display_method1(0x7feeb0, G_SCREEN_MANAGER, fr.addr(frame::PICTURE) as u32);
    answer_screen_section(d, session, player, 2, 0);
    0xffff
}

/// Command 1, the screen's areas: with no keepalive sent, the announced areas (`display_life::WORD_53B`) are read and
/// added, then the answer (status 1, reply 2).
///
/// With `display_list::KEEPALIVE_SENT` set nothing happens. Otherwise [0xae2914] = the player and, for k from 0 while
/// k (a word) is below the announced count: the area is read (`read_area`), area k is released (`Area::release`
/// 0x4031a0), `Display::add_area` (0x55fba0, by address: the 1080 exe scales it) gets x1, y1, x2, y2 (sign-extended),
/// the column count, the column weights, the row count, the row weights, the marks, the colour and the owner (the
/// dwords as they are), and the area it returns gets `Area::convert_colour_to_pixel_format(display_packet::COLOUR_FORMAT)`
/// (0x4041d0). Then `answer_screen_section` with status 1 and 2.
pub(crate) unsafe fn command_add_areas(d: usize, session: usize, player: u32, r: &mut PacketReader, fr: &mut CommandFrame) -> u16 {
    use frame as s;
    if read_u32(d + display_list::KEEPALIVE_SENT) != 0 {
        return 0xffff;
    }
    covered!("tel37_5 areas");
    write_u16(SCREEN_CHANNEL, player as u16);
    let mut k: u32 = 0;
    if read_i16(d + display_life::WORD_53B) > 0 {
        loop {
            read_area(r, fr);
            display_method(0x4031a0, display_area_at(d, k as i16));
            let area = tel26_add_area(d, [fr.sx16(s::X1), fr.sx16(s::Y1), fr.sx16(s::X2), fr.sx16(s::Y2), fr.u32(s::COLUMNS), fr.addr(s::COLUMN_WEIGHTS) as u32,
                                          fr.u32(s::ROWS), fr.addr(s::ROW_WEIGHTS) as u32, fr.u32(s::STYLE), fr.u32(s::COLOUR), fr.u32(s::COMMAND)]);
            display_method1(0x4041d0, display_area_at(d, area as i16), read_u32(d + display_packet::COLOUR_FORMAT));
            k = k.wrapping_add(1);
            if k as i16 >= read_i16(d + display_life::WORD_53B) {
                break;
            }
        }
    }
    answer_screen_section(d, session, player, 1, 2);
    0xffff
}

/// Command 2, the screen's items: with no keepalive sent, the announced items (`display_life::WORD_539`) are read and
/// added, the snapshot pool's first slot takes the new item table, then the answer (status 3, reply 1).
///
/// With `display_list::KEEPALIVE_SENT` set nothing happens. Otherwise [0xae2914] = the player and, for k from 0 while
/// k (a word) is below the announced count: the field mask (dword, kept in the frame without room); with the bit
/// 0x100000 the item starts from item k of the snapshot (`read_item_snapshot`); the fields (`read_item_fields`);
/// `Display::add_item` (0x55f990, by address: the 1080 exe has its own) with the 18 fields (the font word over the length
/// limit's sign extension, the area as read); unless the item copies another, the colours read get
/// `Guio::convert_colours_pixel_format` (0x200: 1, 0x400: 2, 0x2000: 4); the new item's +0x54 = 0 and +0x58 = the
/// target. Then the snapshot pool's word +0x74040 = `display_list::ITEM_COUNT` and the item table (count × 0x18c bytes)
/// is copied to the pool; `answer_screen_section` with status 3 and 1.
pub(crate) unsafe fn command_add_items(d: usize, session: usize, player: u32, r: &mut PacketReader, fr: &mut CommandFrame) -> u16 {
    use frame as s;
    if read_u32(d + display_list::KEEPALIVE_SENT) != 0 {
        return 0xffff;
    }
    covered!("tel37_5 items");
    write_u16(SCREEN_CHANNEL, player as u16);
    let mut k: u32 = 0;
    if read_i16(d + display_life::WORD_539) > 0 {
        loop {
            r.dword_to(fr.addr(s::LENGTH), GET_ULONG);
            let mask = fr.u32(s::LENGTH);
            let from_snapshot = mask & 0x100000 != 0;
            if from_snapshot {
                read_item_snapshot(fr, k);
            }
            let copies = read_item_fields(d, r, fr, mask, from_snapshot);
            let (high, area) = (fr.sx16(s::MAX_LENGTH), fr.u32(s::AREA));
            let f = item_fields(fr, high, area);
            let item = display_item_at(d, tel26_add_item(d, f) as i16);
            if !copies {
                for (bit, which) in [(0x200, 1), (0x400, 2), (0x2000, 4)] {
                    if mask & bit != 0 {
                        convert_item_colours(d, item, which);
                    }
                }
            }
            write_u32(item + display_item::TEXT_TARGET, 0);
            write_u32(item + display_item::REMOTE_TEXT_TARGET, fr.u32(s::TARGET));
            k = k.wrapping_add(1);
            if k as i16 >= read_i16(d + display_life::WORD_539) {
                break;
            }
        }
    }
    let pool = read_usize(DISPLAY_SNAPSHOT_POOL);
    write_u16(pool + guio_snapshot_slot::ITEM_COUNT, read_u16(d + display_list::ITEM_COUNT));
    let size = (read_i16(d + display_list::ITEM_COUNT) as i32 * display_list::ITEM_SIZE as i32) as u32;
    core::ptr::copy((d + display_list::ITEMS) as *const u8, read_usize(DISPLAY_SNAPSHOT_POOL) as *mut u8, size as usize);
    answer_screen_section(d, session, player, 3, 1);
    0xffff
}

/// Command 6, an item rebuilt in place (a network player's drag and drop): item k is read and rebuilt; when the packet
/// names a drop target other than k, its drop rectangle is set and that item is rebuilt too. Returns k.
///
/// `read_built_item`, then `Guio::init` (0x5ee150) on item k with the 18 fields (the font word over the text pointer,
/// the area -1); item +0x54 = the target, +0x5c and +0x4c = 0, and a text entry (flag 8) with a target gets its text
/// copied there. The drop target (word): -1 returns k. Otherwise a word is skipped and four dwords read (without room
/// the first is `frame::DROP_STALE`, the others repeat the previous one); item k's `display_item::DROP_TARGET` = the target
/// and `DROP_RECT` = the four. A target equal to k returns k; otherwise `read_dropped_item`, `Guio::init` on the target
/// item (index the target dword, the font word over the length limit's sign extension, the area -1), its +0x54 = the
/// target buffer, +0x5c and +0x4c = 0 and `guio_copy_text_to_caller` (0x567b00). Returns k.
pub(crate) unsafe fn command_rebuild_item(d: usize, r: &mut PacketReader, fr: &mut CommandFrame) -> u16 {
    use frame as s;
    covered!("tel37_5 rebuild an item");
    read_built_item(r, fr);
    let item = display_item_at(d, fr.i16(s::COMMAND));
    let text_high = fr.addr(s::TEXT) as u32;
    init_item(d, item, fr.u32(s::COMMAND), item_fields(fr, text_high, u32::MAX));
    write_u32(item + display_item::TEXT_TARGET, fr.u32(s::TARGET));
    write_u32(item + guio_fields::TEXT_IMAGE, 0);
    write_u32(item + display_item::BACK_IMAGE, 0);
    if read_u8(item + display_item::FLAGS) & 8 != 0 && read_usize(item + display_item::TEXT_TARGET) != 0 {
        tel26_copy_text(read_usize(item + display_item::TEXT_TARGET) as *mut u8, (item + display_item::TEXT) as *const u8);
    }
    r.word_to(fr.addr(s::OTHER_ITEM), GET_SHORT);
    if fr.i16(s::OTHER_ITEM) == -1 {
        return fr.u16(s::COMMAND);
    }
    r.skip_word();
    let first = r.dword_or(fr.u32(s::DROP_STALE), GET_LONG);
    fr.set_u32(s::DROP_RECT, first);
    let second = r.dword_or(first, GET_LONG);
    fr.set_u32(s::DROP_RECT + 4, second);
    let third = r.dword_or(second, GET_LONG);
    fr.set_u32(s::DROP_RECT + 8, third);
    let fourth = r.dword_or(third, GET_LONG);
    write_u16(item + display_item::DROP_TARGET, fr.u16(s::OTHER_ITEM));
    for (i, v) in [first, second, third, fourth].into_iter().enumerate() {
        write_u32(item + display_item::DROP_RECT + i * 4, v);
    }
    if fr.u16(s::OTHER_ITEM) == fr.u16(s::COMMAND) {
        return fr.u16(s::COMMAND);
    }
    read_dropped_item(r, fr);
    let target = display_item_at(d, fr.i16(s::OTHER_ITEM));
    let high = fr.sx16(s::MAX_LENGTH);
    let f = item_fields(fr, high, u32::MAX);
    init_item(d, target, fr.u32(s::OTHER_ITEM), f);
    write_u32(target + display_item::TEXT_TARGET, fr.u32(s::TARGET));
    write_u32(target + guio_fields::TEXT_IMAGE, 0);
    write_u32(target + display_item::BACK_IMAGE, 0);
    display_method(0x567b00, target);
    fr.u16(s::COMMAND)
}

/// Command 8, one field of an item changed: the item (word) and the subcommand (byte); nothing when the screen is not
/// complete (`screen_complete`) or the subcommand is above 10.
///
/// 0 the flags (`display_item::FLAGS`); 1 the rectangle: `guio_set_fixed_rect` (0x567ac0) and `guio_set_rect` (0x567ae0)
/// with x1, y1, x2, y2; 2 the style; 3 the colour (+0x72), 4 the highlight colour (+0x74) and 7 the text colour (+0x78),
/// each converted (`Guio::convert_colours_pixel_format` 1, 2, 4); 5 the +0x3c field; 6 the font (the byte
/// sign-extended into `display_item::FONT`); 8 the text (`Guio::set_text_and_refresh`, not refreshed); 9 the id; 10 the
/// value (+0x48).
pub(crate) unsafe fn command_change_item(d: usize, r: &mut PacketReader, fr: &mut CommandFrame) -> u16 {
    use frame as s;
    let Some(sub) = read_item_change(d, r, fr) else { return 0xffff };
    covered!("tel37_5 change an item");
    let item = display_item_at(d, fr.i16(s::OTHER_ITEM));
    match sub {
        0 => write_u32(item + display_item::FLAGS, fr.u32(s::FLAGS)),
        1 => {
            type SetRect = unsafe extern "thiscall" fn(usize, u32, u32, u32, u32);
            for f in [0x567ac0usize, 0x567ae0] {
                let set: SetRect = core::mem::transmute(f);
                set(item, fr.sx16(s::X1), fr.sx16(s::Y1), fr.sx16(s::X2), fr.sx16(s::Y2));
            }
        }
        2 => write_u32(item + display_item::STYLE, fr.u32(s::STYLE)),
        3 | 4 | 7 => {
            let (field, which) = match sub { 3 => (0x72, 1), 4 => (0x74, 2), _ => (0x78, 4) };
            write_u16(item + field, fr.u16(s::COLOUR));
            convert_item_colours(d, item, which);
        }
        5 if fr.u32(s::FIELD_3C) >> 16 != 0 => write_i32(item + display_item::MAX_LENGTH, (fr.u32(s::FIELD_3C) >> 16) as i16 as i32), // (`shield_later`)
        5 => write_u32(item + display_item::TEXT_FLAGS, fr.u32(s::FIELD_3C)),
        6 => write_u16(item + display_item::FONT, fr.sx8(s::FONT) as u16),
        8 => display_set_text(item, fr.addr(s::TEXT) as *const u8, 0),
        9 => write_u32(item + display_item::ID, fr.u32(s::ID)),
        _ => write_u32(item + display_item::VALUE, fr.u32(s::VALUE)),
    }
    0xffff
}

/// The commands that only read a few fields and call one function (5, 7, 10 to 16), the input flags and queued items
/// (17 to 20) and the print list (21 to 26).
///
/// 5 a screen section for a network player (`Display::send_screen_section` 0x562370: the session, the player and the
/// section byte's dword); 7 the bottom progress box (`gui_draw_progress_box` 0x5e76f0: the text, the step, the total;
/// the Display's `display_life::DWORD_551` cleared first) and, with [0xb77c8c] set, the cursor mode 1; 10
/// `command_play_sound`; 11 a sound stopped (with a sound player: slot 0xff `SoundPlayer::stop_all`, else `stop_slot`);
/// 12 a slot's volume (`set_slot_volume`, the word sign-extended); 13 and 14 the screen manager's sound slot reported
/// playing (0x802cb0: the slot, the value as the byte's address) and stopped (0x802ce0); 15 a remote area selection
/// (`ScreenManager::set_area_selection`); 16 an area's scroll row (`Area::set_scroll_row`); 17 and 18 the hotkey and click
/// flags [0xb67a0c] / [0xb67a1c] cleared; 19 and 20 `display_list::HOTKEY_ITEM` / `CLICK_ITEM` read (a word); 21 printing
/// nothing (`print_text_lines(0, 0, 0)` 0x84c830); 22 printing the print list (its lines, count and characters per
/// line, the word over the high word of the packet's address); 23 a new print list (`calloc(1, 10)`, its characters per
/// line read); 24 the print list freed (each line, then the lines, the pointer cleared); 25 a line added (the text,
/// `malloc`ed and copied) and 26 a null line (a page break), the lines `realloc`ed one longer first.
pub(crate) unsafe fn command_simple(d: usize, session: usize, player: u32, buf: usize, r: &mut PacketReader, fr: &mut CommandFrame, command: i8) -> u16 {
    use frame as s;
    covered!("tel37_5 simple command");
    read_plain_command(r, fr, command);
    let sound = read_usize(SOUND_PLAYER);
    match command {
        5 => {
            exe::display_send_screen_section(d, session, player, fr.u32(s::COMMAND));
        }
        7 => {
            write_u32(d + display_life::DWORD_551, 0);
            exe::gui_draw_progress_box(fr.addr(s::TEXT), fr.u32(s::STEP), fr.u32(s::TOTAL));
            if read_u32(0xb77c8c) != 0 {
                exe::set_cursor_mode(1);
            }
        }
        10 => command_play_sound(session, player, fr),
        11 if sound != 0 => {
            if fr.u8(s::SLOT) == 0xff {
                display_method(0x84cb10, sound);
            } else {
                display_method1(0x84cb70, sound, fr.u32(s::SLOT));
            }
        }
        12 if sound != 0 => {
            let volume: unsafe extern "thiscall" fn(usize, u32, u32) = core::mem::transmute(FN_SOUNDPLAYER_SET_SLOT_VOLUME);
            volume(sound, fr.u32(s::SLOT), fr.sx16(s::X1));
        }
        13 => {
            let playing: unsafe extern "thiscall" fn(usize, u32, u32) = core::mem::transmute(FN_SCREENMANAGER_ON_REMOTE_SOUND_STARTED);
            playing(G_SCREEN_MANAGER, fr.u32(s::SLOT), fr.u32(s::TARGET));
        }
        14 => display_method1(0x802ce0, G_SCREEN_MANAGER, fr.u32(s::SLOT)),
        15 => {
            exe::screenmanager_set_area_selection(G_SCREEN_MANAGER, fr.u32(s::AREA), fr.u32(s::STEP));
        }
        16 => exe::area_set_scroll_row(display_area_at(d, fr.i16(s::AREA)), fr.u32(s::STEP) as usize),
        17 => write_u32(DISPLAY_HOTKEY_PENDING, 0),
        18 => write_u32(DISPLAY_CLICK_PENDING, 0),
        19 => r.word_to(d + display_list::HOTKEY_ITEM, GET_SHORT),
        20 => r.word_to(d + display_list::CLICK_ITEM, GET_SHORT),
        21 | 22 => {
            if command == 21 {
                exe::print_text_lines(0, 0, 0);
            } else {
                let list = read_usize(d + display_life::MEDIA_LIST);
                if list != 0 {
                    let chars = (read_u32(buf + network_buffer::DATA) & 0xffff_0000) | read_u16(list + print_list::CHARS_PER_LINE) as u32;
                    exe::print_text_lines(read_usize(list + print_list::LINES), read_u32(list + print_list::COUNT), chars);
                }
            }
        }
        23 => {
            let list = exe::crt_calloc(1, 0xa);
            write_usize(d + display_life::MEDIA_LIST, list);
            if list != 0 {
                r.word_to(list + print_list::CHARS_PER_LINE, GET_SHORT);
            }
        }
        24 => free_print_list(d),
        25 | 26 => add_print_line(d, fr, command),
        _ => {}
    }
    0xffff
}

/// Chooses the check of a packet by its command (`buf` with room for it).
pub(crate) unsafe fn packet_check(d: usize, buf: usize, command: i8) -> PacketCheck {
    let data = read_usize(buf + network_buffer::DATA);
    let cap = read_u32(buf + network_buffer::CAPACITY);
    let mut reg = vec![(d, 0x12f550usize), (buf, 12), (SCREEN_CHANNEL, 2)];
    let quiet = read_u32(d + display_list::KEEPALIVE_SENT) != 0;
    let answer = |reg: &mut Vec<(usize, usize)>| {
        reg.push((NET_SEND_BUFFER, 12));
        let send = read_usize(NET_SEND_BUFFER + network_buffer::DATA);
        if send != 0 && read_u32(NET_SEND_BUFFER + network_buffer::CAPACITY) >= 2 {
            reg.push((send, 2));
        }
    };
    match command {
        1 | 2 if quiet => PacketCheck::SideBySide(reg),
        8 if cap < 4 || read_u8(data + 3) == 8 => PacketCheck::Plan,
        1 | 2 | 6 | 8 | 16 | 19 | 20 if !packet_reads_fit(d, buf, command) => PacketCheck::OriginalOnly,
        1 | 2 if read_u32(d + display_list::RESEND_PENDING) != 0 => PacketCheck::OriginalOnly,
        2 => {
            let count = read_i16(d + display_life::WORD_53B).max(0);
            let images = (0..count).any(|a| {
                let area = display_area_at(d, a);
                read_u32(area + area_fields::SCROLLBAR + 0x2c) != 0 || read_u32(area + area_fields::SAVED_IMAGE) != 0
            });
            if images {
                return PacketCheck::OriginalOnly;
            }
            answer(&mut reg);
            reg.push((DISPLAY_PACKET_BUFFER, 12));
            let packet = read_usize(DISPLAY_PACKET_BUFFER + network_buffer::DATA);
            if packet != 0 {
                reg.push((packet, read_u32(DISPLAY_PACKET_BUFFER + network_buffer::CAPACITY) as usize));
            }
            reg.push((G_ACTIVE_AREA_SCROLLBAR, 4));
            PacketCheck::SideBySide(reg)
        }
        1 => {
            let pool = read_usize(DISPLAY_SNAPSHOT_POOL);
            if pool == 0 {
                return PacketCheck::OriginalOnly;
            }
            answer(&mut reg);
            reg.push((pool, 0x74042));
            PacketCheck::SideBySide(reg)
        }
        4 | 6 | 8 | 16 | 19 | 20 => PacketCheck::SideBySide(reg),
        17 | 18 => {
            reg.push((DISPLAY_HOTKEY_PENDING, 4));
            reg.push((DISPLAY_CLICK_PENDING, 4));
            PacketCheck::SideBySide(reg)
        }
        0 | 3 | 5 | 7 | 9..=15 | 21..=26 => PacketCheck::Plan,
        _ => PacketCheck::SideBySide(reg),
    }
}

/// The copy's plan of a packet only the original applies: the buffer position after it, read by the copy's own readers
/// on a copy of the buffer header (no box), and the Display fields it must leave (command 0's counts, focus and colour
/// format; the print list of 23 to 26). None when a read would fail (the original shows the box).
pub(crate) unsafe fn packet_plan(d: usize, buf: usize, command: i8) -> Option<(u32, Vec<(usize, u32, usize)>)> {
    let mut header = [read_u32(buf), 1u32, read_u32(buf + 8)];
    let mut r = PacketReader::new(header.as_mut_ptr() as usize, true);
    let mut fr = CommandFrame::new();
    let mut fields = Vec::new();
    match command {
        0 => {
            let mut f = new_screen_fields(d);
            read_new_screen(&mut r, &mut fr, &mut f);
            fields = vec![(d + display_life::WORD_53B, f.area_count as u32, 2), (d + display_life::WORD_539, f.item_count as u32, 2),
                          (d + display::FOCUS_FLAGS, f.focus_flags as u32, 1), (d + display::FOCUS_ITEM, f.focus_item as u32, 2),
                          (d + display_packet::COLOUR_FORMAT, fr.sx8(frame::FLAG_BYTE), 4)];
        }
        8 => {
            read_item_change(d, &mut r, &mut fr);
        }
        23 => {
            let mut chars = 0u16;
            r.word_to(&mut chars as *mut u16 as usize, GET_SHORT);
            fields.push((usize::MAX, chars as u32, 23));
        }
        24 => fields.push((d + display_life::MEDIA_LIST, 0, 4)),
        _ => {
            read_plain_command(&mut r, &mut fr, command);
            let list = read_usize(d + display_life::MEDIA_LIST);
            if (command == 25 || command == 26) && list != 0 {
                fields.push((list + print_list::COUNT, read_u32(list + print_list::COUNT).wrapping_add(1), 4));
            }
        }
    }
    if r.failed {
        return None;
    }
    Some((header[1], fields))
}

/// The record `k` of channel `c` (16 records of `screen_history::RECORD_SIZE` per channel; offsets from the manager,
/// as `screen_history`).
pub(crate) fn scrman_channel_record(sm: usize, c: i16, k: i16) -> usize {
    (sm as isize + (c as isize * 16 + k as isize) * screen_history::RECORD_SIZE as isize) as usize
}

/// The record count of channel `c` (`screen_history::CHANNEL_RECORD_COUNTS`, a signed word).
pub(crate) unsafe fn scrman_channel_count(sm: usize, c: i16) -> i16 {
    read_i16((sm as isize + screen_history::CHANNEL_RECORD_COUNTS as isize + c as isize * 2) as usize)
}

/// The first record of any channel whose manager key (`screen_history::KEY`) is `key`: channels 0..15, records in
/// order; none: `None`.
pub(crate) unsafe fn scrman_find_record(sm: usize, key: u32) -> Option<usize> {
    for c in 0..16i16 {
        let n = scrman_channel_count(sm, c);
        for k in 0..n.max(0) {
            let rec = scrman_channel_record(sm, c, k);
            if read_u32(rec + screen_history::KEY) == key {
                return Some(rec);
            }
        }
    }
    None
}

/// Appends `size` bytes (1, 2 or 4) of `value` to the screen manager's network command buffer (`screen_history::NET_BUFFER`,
/// the position `NET_BUFFER_POS`, the capacity `NET_BUFFER_CAPACITY`), as network.h's inline writers do: no room
/// (position + size above the capacity, unsigned) gives the box `network.h <line>` and nothing written.
pub(crate) unsafe fn scrman_net_put(sm: usize, value: u32, size: u32, line: u32) {
    use screen_history as h;
    let pos = read_u32(sm + h::NET_BUFFER_POS);
    if pos.wrapping_add(size) > read_u32(sm + h::NET_BUFFER_CAPACITY) {
        show_error_at(NETWORK_H, line);
        return;
    }
    let at = read_usize(sm + h::NET_BUFFER) + pos as usize;
    match size {
        1 => write_u8(at, value as u8),
        2 => write_u16(at, value as u16),
        _ => write_u32(at, value),
    }
    write_u32(sm + h::NET_BUFFER_POS, pos + size);
}

/// Starts a widget packet: the buffer position to 0, the command 8, the widget (word) and the sub-command (byte).
pub(crate) unsafe fn scrman_widget_packet(sm: usize, widget: u32, sub: u8) {
    write_u32(sm + screen_history::NET_BUFFER_POS, 0);
    scrman_net_put(sm, 8, 1, 0x85); // tel38_4: the widget command
    scrman_net_put(sm, widget, 2, 0x86);
    scrman_net_put(sm, sub as u32, 1, 0x85);
}

/// Delivers the packet in the buffer for the current record: a local one (`screen_history::NETWORK_PLAYER` = 0) has it
/// applied to the local Display (`Display::process_command_packet` 0x564080, thiscall, with the session and 0); a remote
/// one whose Display blocks it (`DISPLAY_REDRAW_BLOCKED`) has it applied to the echo Display; otherwise it is sent to
/// his player (`Network::send_packet` 0x77ac30, thiscall; failing: the box `scrman.cpp <line>`).
pub(crate) unsafe fn scrman_deliver_packet(sm: usize, line: u32) {
    use screen_history as h;
    let rec = screen_record(sm);
    let player = read_u16(rec + h::NETWORK_PLAYER);
    if player == 0 {
        exe::display_process_command_packet(sm + h::LOCAL_DISPLAY, read_usize(sm + h::NETWORK), 0, sm + h::NET_BUFFER);
        return;
    }
    covered!("tel38_4 widget packet for a remote manager");
    if read_u32(read_usize(rec + screen_manager::DISPLAY) + DISPLAY_REDRAW_BLOCKED) != 0 {
        exe::display_process_command_packet(sm + SCRMAN_ECHO_DISPLAY, read_usize(sm + h::NETWORK), 0, sm + h::NET_BUFFER);
        return;
    }
    if exe::network_send_packet(read_usize(sm + h::NETWORK), read_usize(sm + h::NET_BUFFER), read_u32(sm + h::NET_BUFFER_POS), player as u32) == 0 {
        show_error_at(SCRMAN_CPP, line);
    }
}

/// The body of the fixed-size widget setters: nothing for widget −1 (unless `always`); the packet (command 8, the
/// widget, `sub`, then `value` in `size` bytes with the box line `put_line`) and its delivery (`send_line`).
pub(crate) unsafe fn scrman_set_widget(sm: usize, widget: u32, sub: u8, value: u32, size: u32, put_line: u32, send_line: u32, always: bool) {
    if !always && widget as u16 == 0xffff {
        return;
    }
    scrman_widget_packet(sm, widget, sub);
    scrman_net_put(sm, value, size, put_line);
    scrman_deliver_packet(sm, send_line);
}

/// The packet a widget setter leaves in the buffer: command 8, the widget word, the sub-command and the value bytes.
pub(crate) fn scrman_expected_packet(widget: u32, sub: u8, value: &[u8]) -> Vec<u8> {
    let mut p = vec![8, widget as u8, (widget >> 8) as u8, sub];
    p.extend_from_slice(value);
    p
}

/// The comparer of a widget setter.
pub(crate) unsafe fn compare_scrman_set_widget(name: &str, sm: usize, widget: u32, skip: bool, expected: Vec<u8>, original: impl FnOnce()) {
    use screen_history as h;
    let room = read_u32(sm + h::NET_BUFFER_CAPACITY) as usize >= expected.len();
    original();
    if skip || !room {
        return;
    }
    let pos = read_u32(sm + h::NET_BUFFER_POS) as usize;
    let got = core::slice::from_raw_parts(read_usize(sm + h::NET_BUFFER) as *const u8, pos.min(expected.len()));
    SCOREBOARD.record(pos == expected.len() && got == &expected[..], || format!("{}(widget {}): packet {:x?}, expected {:x?}", name, widget as i16, got, expected));
}

/// The playing flag of sound slot `slot` of the current channel (the original's `+0x26250a + (channel × 10 + slot) × 4`,
/// the slot sign-extended from its byte).
pub(crate) unsafe fn scrman_sound_flag(sm: usize, slot: u32) -> usize {
    let k = read_i16(sm + screen_manager::CURRENT_SLOT) as isize * 10 + slot as i8 as isize;
    (sm as isize + SCRMAN_SOUND_PLAYING as isize + k * 4) as usize
}

/// Starts a command packet: the buffer position to 0 and the command byte (box line `network.h 133`).
pub(crate) unsafe fn scrman_command_packet(sm: usize, command: u8) {
    write_u32(sm + screen_history::NET_BUFFER_POS, 0);
    scrman_net_put(sm, command as u32, 1, 0x85);
}

/// Appends a string to the packet: its length with the terminator (a word, box line `network.h 134`), then the string
/// with its terminator copied after it and the position advanced, with no room check (defect of the original, as in
/// `screen_manager_set_widget_text`).
pub(crate) unsafe fn scrman_net_put_text(sm: usize, text: usize) {
    use screen_history as h;
    let len = c_string_len(text) + 1;
    scrman_net_put(sm, len as u32, 2, 0x86);
    let pos = read_u32(sm + h::NET_BUFFER_POS);
    core::ptr::copy_nonoverlapping(text as *const u8, (read_usize(sm + h::NET_BUFFER) + pos as usize) as *mut u8, len);
    write_u32(sm + h::NET_BUFFER_POS, pos.wrapping_add(len as u16 as i16 as u32));
}

/// Sends the packet in the buffer to the current record's network player (`Network::send_packet` 0x77ac30, thiscall);
/// failing, the box `scrman.cpp <line>`.
pub(crate) unsafe fn scrman_send_packet(sm: usize, line: u32) {
    use screen_history as h;
    let player = read_u16(screen_record(sm) + h::NETWORK_PLAYER);
    if exe::network_send_packet(read_usize(sm + h::NETWORK), read_usize(sm + h::NET_BUFFER), read_u32(sm + h::NET_BUFFER_POS), player as u32) == 0 {
        show_error_at(SCRMAN_CPP, line);
    }
}

/// The packet left in the buffer checked against the expected bytes, when there was room for it.
pub(crate) unsafe fn scrman_check_packet(name: &str, sm: usize, room: bool, expected: &[u8]) {
    use screen_history as h;
    if !room {
        return;
    }
    let pos = read_u32(sm + h::NET_BUFFER_POS) as usize;
    let got = core::slice::from_raw_parts(read_usize(sm + h::NET_BUFFER) as *const u8, pos.min(expected.len()));
    SCOREBOARD.record(pos == expected.len() && got == expected, || format!("{}: packet {:x?}, expected {:x?}", name, got, expected));
}

/// Delivers a print command packet for the current record: a local one (`screen_history::NETWORK_PLAYER` = 0) has it
/// applied to the local Display (`Display::process_command_packet` 0x564080, thiscall, with the session and 0); a
/// remote one has it sent (`scrman_send_packet`, box `scrman.cpp <line>`). Unlike the widget packets there is no echo
/// Display.
pub(crate) unsafe fn scrman_deliver_print(sm: usize, line: u32) {
    use screen_history as h;
    if read_u16(screen_record(sm) + h::NETWORK_PLAYER) == 0 {
        exe::display_process_command_packet(sm + h::LOCAL_DISPLAY, read_usize(sm + h::NETWORK), 0, sm + h::NET_BUFFER);
        return;
    }
    covered!("tel38_6 print command for a remote manager");
    scrman_send_packet(sm, line);
}

/// The comparer of a print command.
pub(crate) unsafe fn compare_scrman_print(name: &str, sm: usize, expected: Vec<u8>, original: impl FnOnce()) {
    let room = read_u32(sm + screen_history::NET_BUFFER_CAPACITY) as usize >= expected.len();
    original();
    scrman_check_packet(name, sm, room, &expected);
}

/// Reads the new screen packet: the background picture (an inline sized block into `frame::PICTURE`), the colour format
/// byte, the area and item counts, the focus flags and the focus item (each left as it was without room).
pub(crate) unsafe fn read_new_screen(r: &mut PacketReader, fr: &mut CommandFrame, f: &mut NewScreenFields) {
    r.block_to_frame(fr, frame::LENGTH, frame::PICTURE);
    r.byte_to(fr.addr(frame::FLAG_BYTE), GET_CHAR);
    r.word_to(&mut f.area_count as *mut u16 as usize, GET_SHORT);
    r.word_to(&mut f.item_count as *mut u16 as usize, GET_SHORT);
    r.byte_to(&mut f.focus_flags as *mut u8 as usize, GET_CHAR);
    r.word_to(&mut f.focus_item as *mut u16 as usize, GET_SHORT);
}

/// The Display's new screen fields as they are.
pub(crate) unsafe fn new_screen_fields(d: usize) -> NewScreenFields {
    NewScreenFields {
        area_count: read_u16(d + display_life::WORD_53B),
        item_count: read_u16(d + display_life::WORD_539),
        focus_flags: read_u8(d + display::FOCUS_FLAGS),
        focus_item: read_u16(d + display::FOCUS_ITEM),
    }
}

/// The answer to a screen section packet (commands 0, 1, 2): a network player that asked for a resend
/// (`display_list::RESEND_PENDING`) gets the status packet `status` (`display_send_status_packet` 0x568290); otherwise the
/// network send buffer is emptied and gets 5 and `reply` (`NetworkBuffer::put_char`, the box network.h 133 without room).
pub(crate) unsafe fn answer_screen_section(d: usize, session: usize, player: u32, status: u32, reply: u32) {
    if read_u32(d + display_list::RESEND_PENDING) != 0 {
        exe::display_send_status_packet(session, player, status);
        return;
    }
    write_u32(NET_SEND_BUFFER + network_buffer::POS, 0);
    network_buffer_put_char(NET_SEND_BUFFER, 5);
    network_buffer_put_char(NET_SEND_BUFFER, reply);
}

/// `display_localise_media_path(path, is_picture)` (0x5680f0, cdecl).
pub(crate) unsafe fn localise_media_path(path: usize, is_picture: u32) {
    exe::display_localise_media_path(path, is_picture)
}

/// `Guio::convert_colours_pixel_format(item, format, which)` (0x5eef80): 1 the colour, 2 the highlight, 4 the text colour.
pub(crate) unsafe fn convert_item_colours(d: usize, item: usize, which: u32) {
    exe::guio_convert_colours_pixel_format(item, read_u32(d + display_packet::COLOUR_FORMAT), which)
}

/// `Guio::init` (0x5ee150) on item `item` of the Display with its index (the whole dword) and the 18 fields.
pub(crate) unsafe fn init_item(d: usize, item: usize, index: u32, f: DisplayItemFields) {
    type GuioInit = unsafe extern "thiscall" fn(usize, usize, usize, u32, u32, u32, u32, u32, u32, u32, u32, u32, u32, u32, u32, u32, u32, u32, u32, u32, u32, u32);
    let init: GuioInit = core::mem::transmute(FN_GUIO_INIT);
    init(item, d + display_list::AREAS, d + display_list::ITEMS, index,
        f[0], f[1], f[2], f[3], f[4], f[5], f[6], f[7], f[8], f[9], f[10], f[11], f[12], f[13], f[14], f[15], f[16], f[17]);
}

/// The 18 item fields from the frame, in `Display::add_item`'s order: the font word over `font_high`, the area `area`.
pub(crate) unsafe fn item_fields(fr: &mut CommandFrame, font_high: u32, area: u32) -> DisplayItemFields {
    use frame as s;
    [fr.u32(s::FLAGS), fr.sx16(s::X1), fr.sx16(s::Y1), fr.sx16(s::X2), fr.sx16(s::Y2), fr.sx8(s::BORDER), fr.sx16(s::ROW), fr.u32(s::STYLE),
     fr.u32(s::COLOUR), fr.u32(s::HIGHLIGHT_COLOUR), fr.u32(s::FIELD_3C), fr.byte_over(font_high, s::FONT), fr.u32(s::TEXT_COLOUR),
     fr.addr(s::TEXT) as u32, fr.sx16(s::MAX_LENGTH), fr.u32(s::ID), fr.u32(s::VALUE), area]
}

/// Reads one area of the area packet into the frame: x1, y1, x2, y2 (words into dwords), the column count
/// (`get_uchar`), whether column weights follow (then a block, else as many 1s as columns), the row count and its
/// weights the same way, the marks (dword), the colour (unsigned word into a dword) and the owner (word).
pub(crate) unsafe fn read_area(r: &mut PacketReader, fr: &mut CommandFrame) {
    use frame as s;
    for slot in [s::X1, s::Y1, s::X2, s::Y2] {
        r.word_dword_to(fr.addr(slot), GET_SHORT);
    }
    for (count, len, weights) in [(s::COLUMNS, s::LENGTH, s::COLUMN_WEIGHTS), (s::ROWS, s::ROW_LENGTH, s::ROW_WEIGHTS)] {
        r.byte_to(fr.addr(count), GET_UCHAR);
        r.byte_to(fr.addr(s::FLAG_BYTE), GET_CHAR);
        if fr.u8(s::FLAG_BYTE) != 0 {
            r.block_to_frame(fr, len, weights);
        } else {
            let n = fr.u8(count) as usize;
            fr.0[weights..weights + n].fill(1);
        }
    }
    r.dword_to(fr.addr(s::STYLE), GET_ULONG);
    r.word_dword_to(fr.addr(s::COLOUR), GET_USHORT);
    r.word_to(fr.addr(s::COMMAND), GET_SHORT);
}

/// Command 2's snapshot: item k of the snapshot pool's first slot gives its fields (`Guio::get_fields` 0x5ee4a0 into the
/// frame); the rectangle, the border, the row, the font and the length limit go to their slots, `frame::TARGET` = the
/// snapshot's +0x58 and the text is copied (empty for a null text).
pub(crate) unsafe fn read_item_snapshot(fr: &mut CommandFrame, k: u32) {
    use frame as s;
    type GetFields = unsafe extern "thiscall" fn(usize, usize, usize, usize, usize, usize, usize, usize, usize, usize, usize, usize, usize, usize, usize, usize, usize, usize, usize, usize);
    let snap = read_usize(DISPLAY_SNAPSHOT_POOL).wrapping_add((k as i16 as i32 * display_list::ITEM_SIZE as i32) as usize);
    let get: GetFields = core::mem::transmute(FN_GUIO_GET_FIELDS);
    get(snap, fr.addr(s::FLAGS), fr.addr(s::SNAP_X1), fr.addr(s::SNAP_Y1), fr.addr(s::SNAP_X2), fr.addr(s::SNAP_Y2), fr.addr(s::SNAP_BORDER),
        fr.addr(s::SNAP_ROW), fr.addr(s::STYLE), fr.addr(s::COLOUR), fr.addr(s::HIGHLIGHT_COLOUR), fr.addr(s::FIELD_3C), fr.addr(s::SNAP_FONT),
        fr.addr(s::TEXT_COLOUR), fr.addr(s::SNAP_TEXT), fr.addr(s::SNAP_MAX_LENGTH), fr.addr(s::ID), fr.addr(s::VALUE), fr.addr(s::AREA), fr.addr(s::SNAP_LAST));
    for (to, from) in [(s::X1, s::SNAP_X1), (s::Y1, s::SNAP_Y1), (s::X2, s::SNAP_X2), (s::Y2, s::SNAP_Y2), (s::ROW, s::SNAP_ROW), (s::MAX_LENGTH, s::SNAP_MAX_LENGTH)] {
        fr.set_u32(to, fr.u32(from));
    }
    fr.set_u8(s::BORDER, fr.u8(s::SNAP_BORDER));
    fr.set_u8(s::FONT, fr.u8(s::SNAP_FONT));
    fr.set_u32(s::TARGET, read_u32(snap + display_item::REMOTE_TEXT_TARGET));
    let text = fr.u32(s::SNAP_TEXT) as usize;
    if text != 0 {
        fr.set_text(s::TEXT, text);
    } else {
        fr.set_u8(s::TEXT, 0);
    }
}

/// Command 2's fields of one item, by the mask: each bit present reads its field, an absent one clears it unless the
/// item comes from the snapshot (`from_snapshot`); returns whether the item copies another (bit 0x80000).
///
/// In order: 1 the flags, 2 the style, 4 the target (`get_int`), 8 / 0x10 / 0x20 / 0x40 x1, y1, x2, y2, 0x80 the
/// border, 0x100 the row, 0x200 the colour, 0x400 the highlight colour, 0x800 the +0x3c field, 0x1000 the font, 0x2000
/// the text colour (unsigned words), 0x4000 the text (an inline block; with the flag 0x400 it is a picture path,
/// localised), 0x8000 the length limit, 0x10000 the id (`get_long`), 0x20000 the value (`get_int`), 0x40000 the area.
/// The words fill only the low word of their dword slot; the clearing writes the whole slot. With 0x80000 the item
/// index to copy is read and that item's flags, style, colour, highlight colour, +0x3c, font and text colour replace
/// the frame's.
pub(crate) unsafe fn read_item_fields(d: usize, r: &mut PacketReader, fr: &mut CommandFrame, mask: u32, from_snapshot: bool) -> bool {
    use frame as s;
    let read = |r: &mut PacketReader, fr: &mut CommandFrame, bit: u32, slot: usize, size: u32, line: u32| {
        if mask & bit != 0 {
            match size {
                1 => r.byte_to(fr.addr(slot), line),
                2 => r.word_to(fr.addr(slot), line),
                _ => r.dword_to(fr.addr(slot), line),
            }
        } else if !from_snapshot {
            if size == 1 {
                fr.set_u8(slot, 0);
            } else {
                fr.set_u32(slot, 0);
            }
        }
    };
    read(r, fr, 0x1, s::FLAGS, 4, GET_ULONG);
    read(r, fr, 0x2, s::STYLE, 4, GET_ULONG);
    read(r, fr, 0x4, s::TARGET, 4, GET_INT);
    read(r, fr, 0x8, s::X1, 2, GET_SHORT);
    read(r, fr, 0x10, s::Y1, 2, GET_SHORT);
    read(r, fr, 0x20, s::X2, 2, GET_SHORT);
    read(r, fr, 0x40, s::Y2, 2, GET_SHORT);
    read(r, fr, 0x80, s::BORDER, 1, GET_CHAR);
    read(r, fr, 0x100, s::ROW, 2, GET_SHORT);
    read(r, fr, 0x200, s::COLOUR, 2, GET_USHORT);
    read(r, fr, 0x400, s::HIGHLIGHT_COLOUR, 2, GET_USHORT);
    read(r, fr, 0x800, s::FIELD_3C, 4, GET_ULONG);
    read(r, fr, 0x1000, s::FONT, 1, GET_CHAR);
    read(r, fr, 0x2000, s::TEXT_COLOUR, 2, GET_USHORT);
    if mask & 0x4000 != 0 {
        r.block_to_frame(fr, s::ROW_LENGTH, s::TEXT);
        if fr.u32(s::FLAGS) & 0x400 != 0 {
            localise_media_path(fr.addr(s::TEXT), 1);
        }
    } else if !from_snapshot {
        fr.set_u8(s::TEXT, 0);
    }
    read(r, fr, 0x8000, s::MAX_LENGTH, 2, GET_SHORT);
    read(r, fr, 0x10000, s::ID, 4, GET_LONG);
    read(r, fr, 0x20000, s::VALUE, 4, GET_INT);
    read(r, fr, 0x40000, s::AREA, 2, GET_SHORT);
    if mask & 0x80000 == 0 {
        return false;
    }
    r.word_to(fr.addr(s::OTHER_ITEM), GET_SHORT);
    let other = display_item_at(d, fr.i16(s::OTHER_ITEM));
    fr.set_u32(s::FLAGS, read_u32(other + display_item::FLAGS));
    fr.set_u32(s::STYLE, read_u32(other + display_item::STYLE));
    fr.set_u16(s::COLOUR, read_u16(other + display_item::COLOUR));
    fr.set_u16(s::HIGHLIGHT_COLOUR, read_u16(other + display_item::HIGHLIGHT_COLOUR));
    fr.set_u32(s::FIELD_3C, read_u32(other + display_item::TEXT_FLAGS));
    fr.set_u8(s::FONT, read_u8(other + display_item::FONT));
    fr.set_u16(s::TEXT_COLOUR, read_u16(other + display_item::TEXT_COLOUR));
    true
}

/// Reads command 6's item fields in the first form (inline: words into dwords except the item and the length limit).
pub(crate) unsafe fn read_built_item(r: &mut PacketReader, fr: &mut CommandFrame) {
    use frame as s;
    r.word_to(fr.addr(s::COMMAND), GET_SHORT);
    r.dword_to(fr.addr(s::FLAGS), GET_ULONG);
    for slot in [s::X1, s::Y1, s::X2, s::Y2] {
        r.word_dword_to(fr.addr(slot), GET_SHORT);
    }
    r.byte_to(fr.addr(s::BORDER), GET_CHAR);
    r.word_dword_to(fr.addr(s::ROW), GET_SHORT);
    r.dword_to(fr.addr(s::STYLE), GET_ULONG);
    r.word_dword_to(fr.addr(s::COLOUR), GET_USHORT);
    r.word_dword_to(fr.addr(s::HIGHLIGHT_COLOUR), GET_USHORT);
    r.dword_to(fr.addr(s::FIELD_3C), GET_ULONG);
    r.byte_to(fr.addr(s::FONT), GET_CHAR);
    r.word_dword_to(fr.addr(s::TEXT_COLOUR), GET_USHORT);
    r.block_to_frame(fr, s::ROW_LENGTH, s::TEXT);
    r.word_to(fr.addr(s::MAX_LENGTH), GET_SHORT);
    r.dword_to(fr.addr(s::ID), GET_LONG);
    r.dword_to(fr.addr(s::VALUE), GET_INT);
    r.word_dword_to(fr.addr(s::AREA), GET_SHORT);
    r.dword_to(fr.addr(s::TARGET), GET_INT);
}

/// Reads command 6's item fields in the second form (the NetworkBuffer getters called: words fill their low word only;
/// the text by `get_sized_block`).
pub(crate) unsafe fn read_dropped_item(r: &mut PacketReader, fr: &mut CommandFrame) {
    use frame as s;
    r.dword_to(fr.addr(s::FLAGS), GET_ULONG);
    r.word_dword_to(fr.addr(s::X1), GET_SHORT);
    for slot in [s::Y1, s::X2, s::Y2] {
        r.word_to(fr.addr(slot), GET_SHORT);
    }
    r.byte_to(fr.addr(s::BORDER), GET_CHAR);
    r.word_to(fr.addr(s::ROW), GET_SHORT);
    r.dword_to(fr.addr(s::STYLE), GET_ULONG);
    r.word_to(fr.addr(s::COLOUR), GET_USHORT);
    r.word_to(fr.addr(s::HIGHLIGHT_COLOUR), GET_USHORT);
    r.dword_to(fr.addr(s::FIELD_3C), GET_ULONG);
    r.byte_to(fr.addr(s::FONT), GET_CHAR);
    r.word_to(fr.addr(s::TEXT_COLOUR), GET_USHORT);
    r.sized_block(fr, s::TEXT);
    r.word_to(fr.addr(s::MAX_LENGTH), GET_SHORT);
    r.dword_to(fr.addr(s::ID), GET_LONG);
    r.dword_to(fr.addr(s::VALUE), GET_INT);
    r.word_to(fr.addr(s::AREA), GET_SHORT);
    r.dword_to(fr.addr(s::TARGET), GET_INT);
}

/// Reads command 8's item and subcommand and, when the screen is complete and the subcommand known, the subcommand's
/// field; returns the subcommand to apply.
pub(crate) unsafe fn read_item_change(d: usize, r: &mut PacketReader, fr: &mut CommandFrame) -> Option<i32> {
    use frame as s;
    r.word_to(fr.addr(s::OTHER_ITEM), GET_SHORT);
    r.byte_to(fr.addr(s::SUBCOMMAND), GET_CHAR);
    if !screen_complete(d) {
        return None;
    }
    let sub = fr.sx8(s::SUBCOMMAND) as i32;
    match sub {
        0 => r.dword_to(fr.addr(s::FLAGS), GET_ULONG),
        1 => {
            for slot in [s::X1, s::Y1, s::X2, s::Y2] {
                r.word_to(fr.addr(slot), GET_SHORT);
            }
        }
        2 => r.dword_to(fr.addr(s::STYLE), GET_ULONG),
        3 | 4 | 7 => r.word_to(fr.addr(s::COLOUR), GET_USHORT),
        5 => r.dword_to(fr.addr(s::FIELD_3C), GET_ULONG),
        6 => r.byte_to(fr.addr(s::FONT), GET_CHAR),
        8 => r.sized_block(fr, s::TEXT),
        9 => r.dword_to(fr.addr(s::ID), GET_LONG),
        10 => r.dword_to(fr.addr(s::VALUE), GET_INT),
        _ => return None,
    }
    Some(sub)
}

/// Reads the fields of the commands whose reads all come before their effects (5, 7, 10 to 16, 25): the plan of the
/// comparer reads them too.
pub(crate) unsafe fn read_plain_command(r: &mut PacketReader, fr: &mut CommandFrame, command: i8) {
    use frame as s;
    match command {
        5 => r.byte_to(fr.addr(s::COMMAND), GET_CHAR),
        7 => {
            r.dword_to(fr.addr(s::STEP), GET_LONG);
            r.dword_to(fr.addr(s::TOTAL), GET_LONG);
            r.sized_block(fr, s::TEXT);
        }
        10 => {
            r.dword_to(fr.addr(s::TARGET), GET_INT);
            r.byte_to(fr.addr(s::PAN), GET_CHAR);
            r.byte_to(fr.addr(s::FLAG_BYTE), GET_CHAR);
            r.sized_block(fr, s::TEXT);
        }
        11 | 14 => r.byte_to(fr.addr(s::SLOT), GET_CHAR),
        12 => {
            r.byte_to(fr.addr(s::SLOT), GET_CHAR);
            r.word_to(fr.addr(s::X1), GET_SHORT);
        }
        13 => {
            r.dword_to(fr.addr(s::TARGET), GET_INT);
            r.byte_to(fr.addr(s::SLOT), GET_CHAR);
        }
        15 | 16 => {
            r.word_to(fr.addr(s::AREA), GET_SHORT);
            r.dword_to(fr.addr(s::STEP), GET_LONG);
        }
        25 => r.sized_block(fr, s::TEXT),
        _ => {}
    }
}

/// Command 10, a sound a network player plays: the reply value, the pan, looping and the file; with a sound player the
/// file is localised and played (`SoundPlayer::play_file` 0x84cbc0) at volume 100 (`set_slot_volume` 0x84ccc0); the
/// slot (0xff without a player) goes back to the player: the send buffer gets 0xd, the value (`put_int`) and the slot,
/// sent by the session (`Network::send_packet` 0x77ac30); a failure shows the "Network Error" box (display.cpp 2864).
pub(crate) unsafe fn command_play_sound(session: usize, player: u32, fr: &mut CommandFrame) {
    use frame as s;
    fr.set_u8(s::SLOT, 0xff);
    if read_usize(SOUND_PLAYER) != 0 {
        localise_media_path(fr.addr(s::TEXT), 0);
        let slot = exe::soundplayer_play_file(read_usize(SOUND_PLAYER), fr.u32(s::PAN), fr.addr(s::TEXT), fr.sx8(s::FLAG_BYTE)) as u32;
        fr.set_u8(s::SLOT, slot as u8);
        exe::soundplayer_set_slot_volume(read_usize(SOUND_PLAYER), fr.u32(s::SLOT), 0x64);
    }
    write_u32(NET_SEND_BUFFER + network_buffer::POS, 0);
    network_buffer_put_char(NET_SEND_BUFFER, 0xd);
    network_buffer_put_int(NET_SEND_BUFFER, fr.u32(s::TARGET));
    network_buffer_put_char(NET_SEND_BUFFER, fr.u32(s::SLOT));
    write_u16(SCREEN_CHANNEL, player as u16);
    if (exe::network_send_packet(session, read_usize(NET_SEND_BUFFER + network_buffer::DATA), read_u32(NET_SEND_BUFFER + network_buffer::POS), player) as i32) == 0 {
        display_network_error_box(0xb30);
    }
}

/// Command 24: frees each line of the print list, then its line array; the Display's pointer cleared.
pub(crate) unsafe fn free_print_list(d: usize) {
    let list = read_usize(d + display_life::MEDIA_LIST);
    if list == 0 {
        return;
    }
    if read_i32(list + print_list::COUNT) > 0 {
        let mut i: u32 = 0;
        loop {
            let list = read_usize(d + display_life::MEDIA_LIST);
            exe::crt_free(read_usize(read_usize(list + print_list::LINES) + (i as i16 as i32 as usize).wrapping_mul(4)));
            i = i.wrapping_add(1);
            if i as i16 as i32 >= read_i32(read_usize(d + display_life::MEDIA_LIST) + print_list::COUNT) {
                break;
            }
        }
    }
    exe::crt_free(read_usize(read_usize(d + display_life::MEDIA_LIST) + print_list::LINES));
    write_usize(d + display_life::MEDIA_LIST, 0);
}

/// Whether the reads of a packet the comparer runs twice all fit in the buffer (read by the copy's readers on a copy of
/// the buffer header, no box): a truncated packet's error boxes do not run twice.
pub(crate) unsafe fn packet_reads_fit(d: usize, buf: usize, command: i8) -> bool {
    use frame as s;
    let mut header = [read_u32(buf), 1u32, read_u32(buf + 8)];
    let mut r = PacketReader::new(header.as_mut_ptr() as usize, true);
    let mut fr = CommandFrame::new();
    match command {
        2 => {
            for _ in 0..read_i16(d + display_life::WORD_53B).max(0) {
                read_area(&mut r, &mut fr);
            }
        }
        1 => {
            for _ in 0..read_i16(d + display_life::WORD_539).max(0) {
                r.dword_to(fr.addr(s::LENGTH), GET_ULONG);
                let mask = fr.u32(s::LENGTH);
                read_item_fields(d, &mut r, &mut fr, mask, false);
            }
        }
        6 => {
            read_built_item(&mut r, &mut fr);
            r.word_to(fr.addr(s::OTHER_ITEM), GET_SHORT);
            if fr.i16(s::OTHER_ITEM) != -1 {
                r.skip_word();
                for _ in 0..4 {
                    r.dword_or(0, GET_LONG);
                }
                if fr.u16(s::OTHER_ITEM) != fr.u16(s::COMMAND) {
                    read_dropped_item(&mut r, &mut fr);
                }
            }
        }
        8 => {
            read_item_change(d, &mut r, &mut fr);
        }
        16 => read_plain_command(&mut r, &mut fr, 16),
        _ => r.skip_word(),
    }
    !r.failed
}

/// The NetworkBuffer writers this file calls by address (thiscall, ret 4): put_long (0x5694a0, box line `network.h 136`;
/// not ported).
pub(crate) const FN_NETWORKBUFFER_PUT_LONG: usize = 0x5694a0;

/// A widget's dword the click packets send as its last field (`Guio::get_fields` gives +0x54, the entry target, but
/// the packets send +0x58) [inference].
pub(crate) const GUIO_CLICK_TAIL: usize = 0x58;

/// The fields `Guio::get_fields` (0x5ee4a0, thiscall, 19 out pointers, ret 0x4c) gives of a widget, in its order: the
/// flags, the rectangle, the grid column and row, the style, the two colours (words), the third colour, the font and the
/// text colour (words), the text pointer (the text, or 5 bytes in for an item of a popup area), the length limit, the id,
/// the data, the area (word) and the entry target.
#[derive(Default)]
pub(crate) struct GuioFields {
    pub(crate) flags: u32,
    pub(crate) x1: u32,
    pub(crate) y1: u32,
    pub(crate) x2: u32,
    pub(crate) y2: u32,
    pub(crate) column: u32,
    pub(crate) row: u32,
    pub(crate) style: u32,
    pub(crate) colour: u16,
    pub(crate) highlight: u16,
    pub(crate) colour_c: u32,
    pub(crate) font: u16,
    pub(crate) text_colour: u16,
    pub(crate) text: usize,
    pub(crate) max_length: u32,
    pub(crate) id: u32,
    pub(crate) data: u32,
    pub(crate) area: u16,
    pub(crate) target: u32,
}

/// The channel (player) of the screen being applied, a word (`display_send_keepalive` reads it).
pub(crate) const SCREEN_CHANNEL: usize = 0xae2914;

/// The `network.h` lines of the NetworkBuffer getters (the error box of a read without room).
pub(crate) const GET_CHAR: u32 = 0x8f;

pub(crate) const GET_LONG: u32 = 0x92;

pub(crate) const GET_INT: u32 = 0x93;

pub(crate) const GET_UCHAR: u32 = 0x94;

pub(crate) const GET_USHORT: u32 = 0x95;

pub(crate) const GET_ULONG: u32 = 0x97;

/// A command packet reader: the NetworkBuffer reads of `Display::process_command_packet`, inlined or called
/// (`NetworkBuffer::get_*`, tel37_1: the same room check, box line and width). `quiet` (the comparer's plan, on a copy of
/// the buffer header) shows no box and only notes the failure.
pub(crate) struct PacketReader {
    pub(crate) buf: usize,
    pub(crate) quiet: bool,
    pub(crate) failed: bool,
}

impl PacketReader {
    pub(crate) fn new(buf: usize, quiet: bool) -> PacketReader {
        PacketReader { buf, quiet, failed: false }
    }
    /// Room for `n` bytes (else the box network.h at `line`): the address of the bytes and the position before.
    pub(crate) unsafe fn take(&mut self, n: u32, line: u32) -> Option<(usize, u32)> {
        let pos = read_u32(self.buf + network_buffer::POS);
        if pos.wrapping_add(n) > read_u32(self.buf + network_buffer::CAPACITY) {
            self.failed = true;
            if !self.quiet {
                tel26_error_box(NETWORK_H, line);
            }
            return None;
        }
        let at = network_buffer_cursor(self.buf);
        network_buffer_advance(self.buf, n);
        Some((at, pos))
    }
    pub(crate) unsafe fn byte_to(&mut self, out: usize, line: u32) {
        if let Some((at, _)) = self.take(1, line) {
            write_u8(out, read_u8(at));
        }
    }
    pub(crate) unsafe fn word_to(&mut self, out: usize, line: u32) {
        if let Some((at, _)) = self.take(2, line) {
            write_u16(out, read_u16(at));
        }
    }
    /// A word into a dword local: the high word is the position's (the original reads it into `ax` with the position
    /// in `eax`).
    pub(crate) unsafe fn word_dword_to(&mut self, out: usize, line: u32) {
        if let Some((at, pos)) = self.take(2, line) {
            write_u32(out, (pos & 0xffff_0000) | read_u16(at) as u32);
        }
    }
    pub(crate) unsafe fn dword_to(&mut self, out: usize, line: u32) {
        if let Some((at, _)) = self.take(4, line) {
            write_u32(out, read_u32(at));
        }
    }
    /// A dword, or `stale` without room (a register the original keeps).
    pub(crate) unsafe fn dword_or(&mut self, stale: u32, line: u32) -> u32 {
        match self.take(4, line) {
            Some((at, _)) => read_u32(at),
            None => stale,
        }
    }
    /// The position advances by 2 when there is room (a word nobody reads).
    pub(crate) unsafe fn skip_word(&mut self) {
        self.take(2, GET_SHORT);
    }
    /// The bytes at the position copied to `out` and the position advanced by `n` (sign-extended; no room check).
    pub(crate) unsafe fn copy_to(&mut self, out: usize, n: i16, room: usize) {
        let len = (n.max(0) as usize).min(room); // ponytail: the original copies a negative length as ~4 GB and crashes
        core::ptr::copy(network_buffer_cursor(self.buf) as *const u8, out as *mut u8, len);
        network_buffer_advance(self.buf, n as i32 as u32);
    }
    /// An inline sized block: the length into the frame slot `len` (`get_short`: without room the slot keeps its old
    /// value, which is the length copied), then the bytes into the frame at `out`.
    pub(crate) unsafe fn block_to_frame(&mut self, fr: &mut CommandFrame, len: usize, out: usize) {
        self.word_to(fr.addr(len), GET_SHORT);
        let room = fr.0.len() - out;
        self.copy_to(fr.addr(out), fr.i16(len), room);
    }
    /// `NetworkBuffer::get_sized_block` (tel37_1: without room for the length nothing is copied).
    pub(crate) unsafe fn sized_block(&mut self, fr: &mut CommandFrame, out: usize) {
        let mut n = 0i16;
        if let Some((at, _)) = self.take(2, GET_SHORT) {
            n = read_i16(at);
        }
        let room = fr.0.len() - out;
        self.copy_to(fr.addr(out), n, room);
    }
}

/// The fields of the new screen packet (command 0) that go straight to the Display.
#[derive(Clone, Copy)]
pub(crate) struct NewScreenFields {
    pub(crate) area_count: u16,
    pub(crate) item_count: u16,
    pub(crate) focus_flags: u8,
    pub(crate) focus_item: u16,
}

/// How the comparer checks a packet.
pub(crate) enum PacketCheck {
    /// Side by side over these regions (nothing drawn, sent, allocated or freed).
    SideBySide(Vec<(usize, usize)>),
    /// Only the original, checked against the copy's plan.
    Plan,
    /// Only the original (the network answer, an area with images to release, a truncated packet).
    OriginalOnly,
}

/// The mouse globals `Display::press_scrollbar_key` (0x5621f0) writes: the y (0xb67a14), the x (0xb67a20), the left button
/// (`G_MOUSE_LEFT_BUTTON_DOWN`) and the key (0xb67a3c).
pub(crate) const SCROLLBAR_KEY_MOUSE: usize = 0xb67a14;

/// The sound player (`SoundPlayer`, simulated_stats.cpp; 0 when the game has no sound) and, in the screen manager, the
/// sound slots a remote manager reported playing (16 channels × 10 dwords).
pub(crate) const SOUND_PLAYER: usize = 0xdd7eec;

pub(crate) const SCRMAN_SOUND_PLAYING: usize = 0x26250a;

pub(crate) const GET_SHORT: u32 = 0x90;





/// Puts a dword: with room for 4 (else the box network.h 136) it is written at the position, which advances by 4.
/// Original: `NetworkBuffer::put_long` (0x5694a0, network.h, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn network_buffer_put_long(buf: usize, value: u32) {
    covered!("tel46_1 put a long");
    if network_buffer_room(buf, 4, 0x88) {
        write_u32(network_buffer_cursor(buf), value); // tel46_1: the long
        network_buffer_advance(buf, 4);
    }
}

/// Puts a sized block: its length as a word, then the bytes.
///
/// With room for 2 (else the box network.h 134) the low word of `length` is written at the position, which advances by
/// 2; then `length` bytes (sign-extended from the word) of `data` are copied at the position, which advances by them.
/// Defects of the original: the bytes are not checked against the capacity, and after the box (no room for the length)
/// they are still copied, at the position that did not advance.
/// Original: `NetworkBuffer::put_sized_block` (0x569540, network.h, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn network_buffer_put_sized_block(buf: usize, data: usize, length: u32) {
    covered!("tel46_1 put a sized block");
    network_buffer_put_short(buf, length);
    let n = length as i16 as i32;
    core::ptr::copy(data as *const u8, network_buffer_cursor(buf) as *mut u8, n as usize); // tel46_1: the block's bytes
    network_buffer_advance(buf, n as u32); // tel46_1: past the block
}

/// Comparer for `network_buffer_put_long`.
pub(crate) unsafe extern "thiscall" fn compare_network_buffer_put_long(buf: usize, value: u32) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, u32)>(IDX_NETWORK_BUFFER_PUT_LONG);
    compare_network_buffer(buf, 4, (network_buffer_cursor(buf), 4), "put_long", || o(buf, value), || network_buffer_put_long(buf, value));
}

/// Comparer for `network_buffer_put_sized_block`: side by side over the buffer header, the length and the bytes; a
/// negative length or a block past the capacity only the original (it writes past the buffer).
pub(crate) unsafe extern "thiscall" fn compare_network_buffer_put_sized_block(buf: usize, data: usize, length: u32) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32)>(IDX_NETWORK_BUFFER_PUT_SIZED_BLOCK);
    let n = length as i16 as i32;
    if n < 0 {
        // simplification: a negative length copies past the buffer
        return o(buf, data, length);
    }
    let size = 2 + n as u32;
    compare_network_buffer(buf, size, (network_buffer_cursor(buf), size as usize), "put_sized_block", || o(buf, data, length),
        || network_buffer_put_sized_block(buf, data, length));
}

/// Rule: leaving a hosted network session tells the players (the quit packet) and removes every remote record.
///
/// Without a session (`screen_history::NETWORK`) nothing. Otherwise the widget snapshot pool is freed
/// (`display_free_guio_snapshot_pool`); when hosting (`SCRMAN_HOST_FLAG`) the flag goes down, the quit packet
/// (`PACKET_QUIT` alone, `scrman_command_packet`) is sent to every player (`Network::send_packet` with player 0, the
/// result ignored), and for each channel 1..15, while its record count is above 0: record 0's manager is removed
/// (`ScreenManager::remove_manager_record` 0x7ff990 with its key and channel −1, a search by key) and its player's
/// connection closed (`Network::release_slot_socket` with record 0's player, read after the removal). Defect of the
/// original [inference]: when the key of record 0 is found first in an earlier channel the count never goes down and
/// the loop does not end.
/// Original: `ScreenManager::disconnect_network` (0x7fc690, network.h, thiscall).
pub(crate) unsafe extern "thiscall" fn screen_manager_disconnect_network(sm: usize) {
    use screen_history as h;
    if read_usize(sm + h::NETWORK) == 0 {
        return;
    }
    covered!("tel46_2 leave the network session");
    let free_pool: unsafe extern "C" fn() = core::mem::transmute(FN_DISPLAY_FREE_SNAPSHOT_POOL);
    free_pool();
    if read_u32(sm + SCRMAN_HOST_FLAG) == 0 {
        return;
    }
    covered!("tel46_2 the host leaves");
    write_u32(sm + SCRMAN_HOST_FLAG, 0);
    scrman_command_packet(sm, PACKET_QUIT); // tel46_2: the quit packet
    exe::network_send_packet(read_usize(sm + h::NETWORK), read_usize(sm + h::NET_BUFFER), read_u32(sm + h::NET_BUFFER_POS), 0);
    let release: unsafe extern "thiscall" fn(usize, u32) = core::mem::transmute(FN_NETWORK_RELEASE_SLOT_SOCKET);
    for c in 1..16usize {
        while read_i16(channel_count_at(sm, c)) > 0 {
            exe::screenmanager_remove_manager_record(sm, read_usize(scrman_channel_record(sm, c as i16, 0) + h::KEY), -1);
            release(read_usize(sm + h::NETWORK), read_u16(channel_record_at(sm, c, 0)) as u32);
        }
    }
}

/// Rule: a manager's record leaves its channel: its screens are closed and the records behind it move up; the last
/// record of channel 0 gives way to a fresh local record on the default screen, and a remote channel emptied tells its
/// player.
///
/// With `channel` (low word) not −1 the record is record 0 of that channel; with −1, the record with manager key `key`
/// (`find_manager_key`; none: nothing). The manager's current slot (`screen_manager::CURRENT_SLOT`) goes to 0 when it
/// was that channel. The global current slot (`G_SCREEN_MANAGER_CURRENT_SLOT`) is set to the channel for the closing:
/// record 0's leave function (`leave_screen`) runs, or, for record k ≥ 1, record k is swapped into record 0 (no leave
/// function); `ScreenManager::free_all_screens` on the global manager, the channel's widget snapshot cleared
/// (`display_clear_guio_snapshot`), and the leave hook (`G_SCREEN_MANAGER_PLAYER_LEFT_CALLBACK`, cdecl) told record 0's
/// player; then the global current slot comes back. The channel's records 1.. move up one place, the last one is
/// zeroed (record 0 when the count was 1 or less) and the count goes down; with records left, record 0's
/// `screen_history::ACTIVE_FLAG` = 1; with none, `last_record_removed`. The original pushes the player to the hook as
/// a dword whose high word is whatever ecx held; the hooks read the low word, the copy pushes it zero-extended.
/// Original: `ScreenManager::remove_manager_record` (0x7ff990, network.h, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn screen_manager_remove_manager_record(sm: usize, key: u32, channel: u32) {
    use screen_history as h;
    let (channel, k) = if channel as u16 != 0xffff {
        (channel, 0i16)
    } else {
        match find_manager_key(sm, key) {
            Some(found) => found,
            None => return,
        }
    };
    covered!("tel46_2 remove a manager record");
    let c = channel as i16;
    if read_i16(sm + screen_manager::CURRENT_SLOT) == c {
        write_u16(sm + screen_manager::CURRENT_SLOT, 0);
    }
    let saved = read_u16(G_SCREEN_MANAGER_CURRENT_SLOT);
    write_u16(G_SCREEN_MANAGER_CURRENT_SLOT, c as u16);
    let base = scrman_channel_record(sm, c, 0);
    if k == 0 {
        leave_screen(read_usize(base + h::CURRENT_NODE));
    } else {
        exe::utils_swap_bytes((scrman_channel_record(sm, c, k) + h::NETWORK_PLAYER) as *mut i32, (base + h::NETWORK_PLAYER) as *mut i32, h::RECORD_SIZE as u32);
    }
    exe::screenmanager_free_all_screens(G_SCREEN_MANAGER);
    let clear: unsafe extern "stdcall" fn(u32) = core::mem::transmute(FN_DISPLAY_CLEAR_SNAPSHOT);
    clear(c as i32 as u32);
    let hook = read_usize(G_SCREEN_MANAGER_PLAYER_LEFT_CALLBACK);
    if hook != 0 {
        covered!("tel46_2 the leave hook");
        let f: unsafe extern "C" fn(u32) = core::mem::transmute(hook);
        f(read_u16(base + h::NETWORK_PLAYER) as u32);
    }
    write_u16(G_SCREEN_MANAGER_CURRENT_SLOT, saved);
    let count_at = (G_SCREEN_MANAGER_SLOT_RECORD_COUNTS as isize + 2 * c as isize) as usize;
    let count = read_i16(count_at);
    let mut j: i16 = 1;
    while j < count {
        core::ptr::copy_nonoverlapping(global_record(c, j) as *const u8, global_record(c, j - 1) as *mut u8, h::RECORD_SIZE); // tel46_2: the records move up
        j += 1;
    }
    core::ptr::write_bytes(global_record(c, j - 1) as *mut u8, 0, h::RECORD_SIZE);
    write_i16(count_at, count.wrapping_sub(1));
    if count.wrapping_sub(1) != 0 {
        write_u32(scrman_channel_record(G_SCREEN_MANAGER, c, 0) + h::ACTIVE_FLAG, 1);
        return;
    }
    last_record_removed(sm, channel);
}

/// Comparer for `screen_manager_disconnect_network`: only the original (network); the plan: with a session the snapshot
/// pool freed, and when hosting the host flag down, the quit packet left in the buffer and channels 1..15 empty.
pub(crate) unsafe extern "thiscall" fn compare_screen_manager_disconnect_network(sm: usize) {
    use screen_history as h;
    let (net, host) = (read_usize(sm + h::NETWORK), read_u32(sm + SCRMAN_HOST_FLAG));
    original_fn::<unsafe extern "thiscall" fn(usize)>(IDX_SCREEN_MANAGER_DISCONNECT_NETWORK)(sm);
    if net == 0 {
        return;
    }
    let mut ok = read_usize(DISPLAY_SNAPSHOT_POOL) == 0;
    if host != 0 {
        let room = read_u32(sm + h::NET_BUFFER_CAPACITY) >= 1;
        ok &= read_u32(sm + SCRMAN_HOST_FLAG) == 0 && (1..16).all(|c| read_i16(channel_count_at(sm, c)) <= 0)
            && (!room || (read_u32(sm + h::NET_BUFFER_POS) == 1 && read_u8(read_usize(sm + h::NET_BUFFER)) == PACKET_QUIT));
    }
    SCOREBOARD.record(ok, || format!("ScreenManager::disconnect_network (host {}): pool {:#x}, host flag {}, counts {:?}", host, read_usize(DISPLAY_SNAPSHOT_POOL),
        read_u32(sm + SCRMAN_HOST_FLAG), (1..16).map(|c| read_i16(channel_count_at(sm, c))).collect::<Vec<_>>()));
}

/// Comparer for `screen_manager_remove_manager_record`: only the original (it runs the leave function, frees the screens
/// and may open the default screen or send a packet); the plan, from the channel's records before: the record found as
/// the copy finds it, the others moved up (record 0 active), the freed place zeroed and the count one less; channel 0
/// emptied: one local record with no key on the local Display; a remote channel emptied: the quit packet in the buffer.
/// With a leave hook (a network session: it removes records itself) only the original.
pub(crate) unsafe extern "thiscall" fn compare_screen_manager_remove_manager_record(sm: usize, key: u32, channel: u32) {
    use screen_history as h;
    let o = original_fn::<unsafe extern "thiscall" fn(usize, u32, u32)>(IDX_SCREEN_MANAGER_REMOVE_MANAGER_RECORD);
    let found = if channel as u16 != 0xffff { Some((channel, 0i16)) } else { find_manager_key(sm, key) };
    let Some((channel, k)) = found else {
        return o(sm, key, channel);
    };
    if read_usize(G_SCREEN_MANAGER_PLAYER_LEFT_CALLBACK) != 0 {
        // simplification: the leave hook removes the player's records too
        return o(sm, key, channel);
    }
    let c = channel as i16;
    let count = read_i16((G_SCREEN_MANAGER_SLOT_RECORD_COUNTS as isize + 2 * c as isize) as usize);
    let size = h::RECORD_SIZE;
    let mut records = core::slice::from_raw_parts(global_record(c, 0) as *const u8, size * 16).to_vec();
    if k != 0 {
        let (k, z) = (k as usize * size, 0);
        for b in 0..size {
            records.swap(z + b, k + b);
        }
    }
    let last = count.clamp(1, 16) as usize;
    records.copy_within(size..last * size, 0);
    records[(last - 1) * size..last * size].fill(0);
    let left = count.wrapping_sub(1);
    o(sm, key, channel);
    let after = read_i16((G_SCREEN_MANAGER_SLOT_RECORD_COUNTS as isize + 2 * c as isize) as usize);
    let ok = if left != 0 {
        records[h::ACTIVE_FLAG - h::NETWORK_PLAYER..h::ACTIVE_FLAG - h::NETWORK_PLAYER + 4].copy_from_slice(&1u32.to_le_bytes());
        let now = core::slice::from_raw_parts(global_record(c, 0) as *const u8, size * 16);
        after == left && now == &records[..]
    } else if channel as u16 == 0 {
        after == 1 && read_u16(global_record(0, 0)) == 0 && read_u32(global_record(0, 0) + 2) == 0
            && read_usize(G_SCREEN_MANAGER + screen_manager::DISPLAY) == G_SCREEN_MANAGER + h::LOCAL_DISPLAY
    } else {
        let room = read_u32(sm + h::NET_BUFFER_CAPACITY) >= 1;
        after == 0 && (!room || read_u8(read_usize(sm + h::NET_BUFFER)) == PACKET_QUIT)
    };
    SCOREBOARD.record(ok, || format!("ScreenManager::remove_manager_record(key {:#x}, channel {}): record {} of channel {}, count {} -> {} (plan {})",
        key, channel as i32, k, c, count, after, if left != 0 { left } else { (channel as u16 == 0) as i16 }));
}



/// `Network::receive_packet` on the manager's session into the command buffer; the sender's player goes to
/// `SCRMAN_RECEIVED_PLAYER`. Nonzero when a packet came.
pub(crate) unsafe fn scrman_receive_packet(sm: usize) -> u32 {
    use screen_history as h;
    let receive: unsafe extern "thiscall" fn(usize, usize, usize) -> u32 = core::mem::transmute(FN_NETWORK_RECEIVE_PACKET);
    receive(read_usize(sm + h::NETWORK), read_usize(sm + h::NET_BUFFER), sm + SCRMAN_RECEIVED_PLAYER)
}

/// `Display::poll_input`, with the whole eax the original passes on to the input function.
pub(crate) unsafe fn display_poll_input_raw(d: usize) -> u32 {
    core::mem::transmute::<usize, unsafe extern "thiscall" fn(usize) -> u32>(FN_DISPLAY_POLL_INPUT)(d)
}

/// The menubar handler when the clicked item (its id, or `SCRMAN_DEFAULT_COMMAND_ID` for id 0 or no click) is the
/// menubar item (`SCRMAN_MENUBAR_ITEM_ID`); 0 otherwise.
pub(crate) unsafe fn menubar_handler_for(sm: usize, display: usize, click: u32) -> usize {
    let hook = read_usize(sm + SCRMAN_MENUBAR_HANDLER);
    if hook == 0 {
        return 0;
    }
    let mut id = if click as i16 != -1 { read_u16(widget_field(display, click as i16, display::ITEM_ID)) } else { 0 };
    if id == 0 {
        id = read_u16(sm + SCRMAN_DEFAULT_COMMAND_ID);
    }
    if read_i32(sm + SCRMAN_MENUBAR_ITEM_ID) == id as i16 as i32 { hook } else { 0 }
}

/// Every record of every channel: an inactive record (`ACTIVE_FLAG` 0) is marked away and done; an active one not away
/// and not done, stamped with the start time (`SCRMAN_RECORD_STAMP`), and swapped to the front when record 0 is away.
pub(crate) unsafe fn monitor_mark_records(sm: usize, start: u32) {
    use screen_history as h;
    for c in 0..0x10i16 {
        let mut k = 0i16;
        while k < scrman_channel_count(sm, c) {
            let r = scrman_channel_record(sm, c, k);
            if read_u32(r + h::ACTIVE_FLAG) == 0 {
                write_u32(r + h::AWAY, 1);
                write_u32(r + h::DONE, 1);
            } else {
                write_u32(r + h::AWAY, 0);
                write_u32(r + h::DONE, 0);
                write_u32(r + h::NETWORK_PLAYER + SCRMAN_RECORD_STAMP, start);
                if read_u32(scrman_channel_record(sm, c, 0) + h::AWAY) == 1 {
                    covered!("tel45_1 an active record goes to the front");
                    exe::utils_swap_bytes(channel_record_at(sm, c as usize, 0) as *mut i32, channel_record_at(sm, c as usize, k as usize) as *mut i32, 0x30);
                }
            }
            k += 1;
        }
    }
}

/// With a network session, the packets waiting are read and dropped.
pub(crate) unsafe fn monitor_drain_network(sm: usize) {
    while read_usize(sm + screen_history::NETWORK) != 0 && scrman_receive_packet(sm) != 0 {}
}

/// `CURRENT_SLOT` walks the 16 channels: a channel whose record 0 has `ACTIVE_FLAG` set gets its screen built
/// (`monitor_build_screen`), or, with no records, the flag cleared.
pub(crate) unsafe fn monitor_build_screens(sm: usize) {
    use screen_history as h;
    write_u16(sm + screen_manager::CURRENT_SLOT, 0);
    loop {
        let slot = read_i16(sm + screen_manager::CURRENT_SLOT);
        if read_u32(screen_record(sm) + h::ACTIVE_FLAG) != 0 {
            if scrman_channel_count(sm, slot) <= 0 {
                write_u32(screen_record(sm) + h::ACTIVE_FLAG, 0);
            } else {
                monitor_build_screen(sm, slot);
            }
        }
        let next = read_i16(sm + screen_manager::CURRENT_SLOT).wrapping_add(1);
        write_i16(sm + screen_manager::CURRENT_SLOT, next);
        if next >= 0x10 {
            break;
        }
    }
}

/// Which channel's input this pass reads.
///
/// A channel a joined player asked for (`SCRMAN_NEXT_CHANNEL`): with no records the request is dropped (and the "all
/// done" mark cleared) and the pass starts again; otherwise it becomes current, with no click. Else, with a network
/// session and a packet received: the channel whose record 0 is the sender (none: to the end check) becomes current,
/// and its Display applies the packet (`Display::process_command_packet`; the item clicked) unless the record is away.
/// Else the next local channel after `scan` with records and record 0 not away becomes current (`scan` follows it;
/// none: channel 0 and `scan` 0), and only channel 0, when its record 0 is not away, reads its Display's click
/// (`Display::poll_input`).
pub(crate) unsafe fn monitor_pick_channel(sm: usize, scan: &mut i32, finished: &mut u32) -> MonitorPick {
    use screen_history as h;
    let next = read_i16(sm + SCRMAN_NEXT_CHANNEL);
    if next != -1 {
        if scrman_channel_count(sm, next) <= 0 {
            write_i16(sm + SCRMAN_NEXT_CHANNEL, -1);
            *finished = 0;
            return MonitorPick::Restart;
        }
        covered!("tel45_1 a joined player's channel");
        write_i16(sm + screen_manager::CURRENT_SLOT, next);
        write_i16(sm + SCRMAN_NEXT_CHANNEL, -1);
        return MonitorPick::Run(u32::MAX, STR_NEW_PLAYER_JOINED);
    }
    if read_usize(sm + h::NETWORK) != 0 && scrman_receive_packet(sm) != 0 {
        covered!("tel45_1 a network message");
        let from = read_u16(sm + SCRMAN_RECEIVED_PLAYER);
        let Some(c) = (0..0x10i16).find(|&c| scrman_channel_count(sm, c) != 0 && read_u16(scrman_channel_record(sm, c, 0) + h::NETWORK_PLAYER) == from) else {
            return MonitorPick::EndCheck;
        };
        write_i16(sm + screen_manager::CURRENT_SLOT, c);
        let mut click = u32::MAX;
        if read_u32(screen_record(sm) + h::AWAY) == 0 {
            click = exe::display_process_command_packet(screens_current_display(sm), read_usize(sm + h::NETWORK), from as u32, sm + h::NET_BUFFER) as u32;
        }
        return MonitorPick::Run(click, STR_NETWORK_MSG);
    }
    let mut s = *scan + 1;
    loop {
        write_i16(sm + screen_manager::CURRENT_SLOT, s as i16);
        if s as i16 >= 0x10 {
            *scan = 0;
            write_i16(sm + screen_manager::CURRENT_SLOT, 0);
            break;
        }
        if scrman_channel_count(sm, s as i16) != 0 && read_u32(scrman_channel_record(sm, s as i16, 0) + h::AWAY) == 0 {
            *scan = s;
            break;
        }
        s += 1;
    }
    let mut click = u32::MAX;
    if read_i16(sm + screen_manager::CURRENT_SLOT) == 0 && read_u32(sm + h::AWAY) == 0 {
        click = display_poll_input_raw(read_usize(sm + screen_manager::DISPLAY));
    }
    MonitorPick::Run(click, STR_LOCAL_PLAYER)
}

/// Runs the current channel's input and acts on it; returns the code (and sets `finished`).
///
/// A current channel out of range, with no records or with no screen: the invalid player message (`who`) and the code
/// stays 0. Otherwise the code is −5 when `monitor_auto_continue_due`; else, for a record not away, −4 after the menubar
/// handler runs with 0 when the click is on the menubar item (`menubar_handler_for`), or the current screen's input
/// function with the click; an away record keeps 0. A finished sound slot is stopped, `monitor_handle_code` acts on
/// the code, `finished` = `monitor_all_done` and `SCRMAN_LOOP_CALLBACK` runs when set.
pub(crate) unsafe fn monitor_run_channel(sm: usize, click: u32, who: usize, start: i32, finished: &mut u32) -> i32 {
    use screen_history as h;
    let slot = read_i16(sm + screen_manager::CURRENT_SLOT);
    if slot < 0 || scrman_channel_count(sm, slot) <= 0 || current_screen_node(sm) == 0 {
        monitor_invalid_player(who);
        return 0;
    }
    let mut code = 0;
    if monitor_auto_continue_due(sm, click, start) {
        covered!("tel45_1 the screen ends by itself");
        code = -5;
    } else if read_u32(screen_record(sm) + h::AWAY) == 0 {
        let hook = menubar_handler_for(sm, screens_current_display(sm), click);
        code = if hook != 0 {
            covered!("tel45_1 the menubar item");
            core::mem::transmute::<usize, unsafe extern "C" fn(u32)>(hook)(0);
            -4
        } else {
            current_screen_input(sm, click)
        };
    }
    stop_finished_sound();
    code = monitor_handle_code(sm, code, click);
    *finished = monitor_all_done(sm);
    let callback = read_usize(sm + SCRMAN_LOOP_CALLBACK);
    if callback != 0 {
        core::mem::transmute::<usize, MonitorScreenFn>(callback)();
    }
    code
}

/// The closing status packet: "Processing, Please Wait ..." translated into the text buffer (`langlib_sprintf`), then
/// the status message packet with 0 and 0 (`status_message_packet`: command 7, the two dwords, the text).
pub(crate) unsafe fn monitor_closing_packet(sm: usize) {
    let format: Tel28FormatFn = core::mem::transmute(FN_LANGLIB_SPRINTF);
    format(GUI_SCRATCH_TEXT, STR_PROCESSING);
    status_message_packet(sm, GUI_SCRATCH_TEXT, 0, 0); // tel45_1: progress 0 of 0
}

/// Every channel with records gets the closing packet: applied to the local Display (`Display::process_command_packet`
/// with player 0) when record 0 is local, sent to the player otherwise (`Network::send_packet`, failing: the box
/// `scrman.cpp 869`).
pub(crate) unsafe fn monitor_deliver_closing_packet(sm: usize) {
    use screen_history as h;
    for c in 0..0x10i16 {
        if scrman_channel_count(sm, c) <= 0 {
            continue;
        }
        let player = read_u16(scrman_channel_record(sm, c, 0) + h::NETWORK_PLAYER);
        if player == 0 {
            exe::display_process_command_packet(sm + h::LOCAL_DISPLAY, read_usize(sm + h::NETWORK), 0, sm + h::NET_BUFFER);
        } else if exe::network_send_packet(read_usize(sm + h::NETWORK), read_usize(sm + h::NET_BUFFER), read_u32(sm + h::NET_BUFFER_POS), player as u32) == 0 {
            tel26_error_box(SCRMAN_CPP, 0x365);
        }
    }
}

/// `CURRENT_SLOT` walks the 16 channels; each record of a channel with records is closed (`monitor_close_record`),
/// record k > 0 swapped into place 0 first (the records end rotated).
pub(crate) unsafe fn monitor_close_all_records(sm: usize) {
    write_u16(sm + screen_manager::CURRENT_SLOT, 0);
    loop {
        let slot = read_i16(sm + screen_manager::CURRENT_SLOT);
        if scrman_channel_count(sm, slot) != 0 {
            monitor_close_record(sm);
            let mut k = 1i16;
            loop {
                let slot = read_i16(sm + screen_manager::CURRENT_SLOT);
                if k >= scrman_channel_count(sm, slot) {
                    break;
                }
                exe::utils_swap_bytes(channel_record_at(sm, slot as usize, 0) as *mut i32, channel_record_at(sm, slot as usize, k as usize) as *mut i32, 0x30);
                monitor_close_record(sm);
                k += 1;
            }
        }
        let next = read_i16(sm + screen_manager::CURRENT_SLOT).wrapping_add(1);
        write_i16(sm + screen_manager::CURRENT_SLOT, next);
        if next >= 0x10 {
            break;
        }
    }
}

/// A finished sound slot (`stop_finished_sound`) is reported to the server: command 0xe and the slot into the network
/// send buffer (`NET_SEND_BUFFER`, from position 0; no room: the box `network.h 133`), sent on the session to the
/// channel being applied (`SCREEN_CHANNEL`; failing, the box `scrman.cpp 1006`).
pub(crate) unsafe fn client_report_finished_sound(sm: usize) {
    let Some(slot) = stop_finished_sound() else { return };
    covered!("tel45_1 a finished sound reported");
    write_u32(NET_SEND_BUFFER + network_buffer::POS, 0);
    for b in [0xe, slot] {
        if network_buffer_room(NET_SEND_BUFFER, 1, 0x85) {
            write_u8(network_buffer_cursor(NET_SEND_BUFFER), b);
            network_buffer_advance(NET_SEND_BUFFER, 1);
        }
    }
    if exe::network_send_packet(read_usize(sm + screen_history::NETWORK), read_usize(NET_SEND_BUFFER), read_u32(NET_SEND_BUFFER + network_buffer::POS),
        read_u16(SCREEN_CHANNEL) as u32) == 0 {
        tel26_error_box(SCRMAN_CPP, 0x3ee);
    }
}

/// The menubar dialog on the client: the handler runs with 1; then the current screen is built and drawn locally
/// (`Display::reset(1)`, the build function with the redraw blocked, `SCREEN_CLEARED` 0, `Display::draw_screen`) and its
/// input read (`pump_messages`, `Display::poll_input`, the input function) until it answers −9 (−11 builds it again).
/// The dialog's node, the last one, is dropped (the one before it becomes current and last, no check that there is
/// one) and freed, and the clicked item's id becomes `SCRMAN_MENUBAR_RESTORE_ID`.
pub(crate) unsafe fn client_menubar_dialog(sm: usize, hook: usize, click: u32) {
    use screen_history as h;
    use screen_node_fields as n;
    covered!("tel45_1 the menubar dialog on the client");
    core::mem::transmute::<usize, unsafe extern "C" fn(u32)>(hook)(1);
    'build: loop {
        exe::display_reset(screens_current_display(sm), 1);
        write_u32(screens_current_display(sm) + DISPLAY_REDRAW_BLOCKED, 1);
        core::mem::transmute::<usize, MonitorScreenFn>(read_usize(current_screen_node(sm) + n::BUILD))();
        write_u32(screens_current_display(sm) + DISPLAY_REDRAW_BLOCKED, 0);
        write_u32(screens_current_display(sm) + display_list::SCREEN_CLEARED, 0);
        exe::display_draw_screen(screens_current_display(sm), u32::MAX, u32::MAX, u32::MAX, u32::MAX);
        let mut code = 0;
        loop {
            if code == -11 {
                continue 'build;
            }
            exe::pump_messages();
            code = current_screen_input(sm, display_poll_input_raw(screens_current_display(sm)));
            if code == -9 {
                break 'build;
            }
        }
    }
    let node = read_usize(screen_record(sm) + h::LAST_NODE);
    write_usize(screen_record(sm) + h::CURRENT_NODE, read_usize(node + n::PREV));
    write_usize(screen_record(sm) + h::LAST_NODE, current_screen_node(sm));
    write_usize(read_usize(screen_record(sm) + h::LAST_NODE) + n::NEXT, 0);
    free_screen_node(node);
    write_i16(screen_record(sm) + h::NODE_COUNT, read_i16(screen_record(sm) + h::NODE_COUNT).wrapping_sub(1));
    write_u32(widget_field(screens_current_display(sm), click as i16, display::ITEM_ID), read_u32(sm + SCRMAN_MENUBAR_RESTORE_ID));
}

/// "Contacting\nServer..." in a box drawn straight on the screen: the rectangle (10, 550)-(80, 590) in the 0xaebdea
/// colour, the translated text in it in the 0xaebdec colour, and the rectangle flipped.
pub(crate) unsafe fn client_show_contacting() {
    hover::hover_off();
    // simplification: the original pushes the two colour words with high halves it does not set; both read the word
    exe::graphics_draw_rect(10, 0x226, 0x50, 0x24e, 0x10, read_u16(JOB_COLOUR_BDEA) as u32);
    let format: Tel28FormatFn = core::mem::transmute(FN_LANGLIB_SPRINTF);
    format(GUI_SCRATCH_TEXT, STR_CONTACTING_SERVER);
    exe::gui_draw_text_box(10, 0x226, 0x50, 0x24e, 0xc, 1, read_u16(JOB_COLOUR_BDEC) as u32, GUI_SCRATCH_TEXT, -1);
    exe::graphics_flip_rect(10, 0x226, 0x50, 0x24e);
}

/// A leaving packet into the manager's command buffer: `command` (`scrman_command_packet`) and the word 0xffff (box
/// line `network.h 134`).
pub(crate) unsafe fn client_leave_packet(sm: usize, command: u8) {
    scrman_command_packet(sm, command);
    scrman_net_put(sm, 0xffff, 2, 0x86); // tel45_1: all players
}

/// After the original ran: the copy rebuilds a packet the original left in the manager's command buffer (`build`, `need`
/// bytes, first byte `command`) and the bytes are compared; the buffer and the text buffer are restored. Skipped when
/// the buffer no longer starts with `command` (a later packet replaced it) or has no room (the box would show).
pub(crate) unsafe fn compare_rebuilt_packet(name: &str, sm: usize, need: usize, command: u8, build: impl FnOnce()) {
    use screen_history as h;
    let data = read_usize(sm + h::NET_BUFFER);
    if data == 0 || need > read_u32(sm + h::NET_BUFFER_CAPACITY) as usize || read_u8(data) != command {
        return;
    }
    let regions = [(sm + h::NET_BUFFER, 12), (data, need), (GUI_SCRATCH_TEXT, 0x100)];
    let saved: Vec<Vec<u8>> = regions.iter().map(|&(a, n)| core::slice::from_raw_parts(a as *const u8, n).to_vec()).collect();
    build();
    let len = read_u32(sm + h::NET_BUFFER_POS) as usize;
    let copy = core::slice::from_raw_parts(data as *const u8, len.min(need)).to_vec();
    for (&(a, _), s) in regions.iter().zip(&saved) {
        core::ptr::copy_nonoverlapping(s.as_ptr(), a as *mut u8, s.len());
    }
    SCOREBOARD.record(len == need && copy[..] == saved[1][..copy.len()], || format!("{}: original {:x?}, copy {:x?} (length {})", name, saved[1], copy, len));
}

/// Runs the leave function of a screen node (`screen_node_fields::LEAVE`, cdecl), when there is a node and it has one.
pub(crate) unsafe fn leave_screen(node: usize) {
    if node != 0 && read_usize(node + screen_node_fields::LEAVE) != 0 {
        let leave: unsafe extern "C" fn() = core::mem::transmute(read_usize(node + screen_node_fields::LEAVE));
        leave();
    }
}

/// The channel and record of manager key `key`: channels 0..15 in order, each one's records from the last down (the
/// count a signed word); none: None.
pub(crate) unsafe fn find_manager_key(sm: usize, key: u32) -> Option<(u32, i16)> {
    for c in 0..16i16 {
        let mut k = scrman_channel_count(sm, c).wrapping_sub(1);
        while k >= 0 {
            if read_u32(scrman_channel_record(sm, c, k) + screen_history::KEY) == key {
                return Some((c as u32, k));
            }
            k -= 1;
        }
    }
    None
}

/// Record `k` of channel `c` of the global screen manager (its first byte, `screen_history::NETWORK_PLAYER`).
pub(crate) fn global_record(c: i16, k: i16) -> usize {
    scrman_channel_record(G_SCREEN_MANAGER, c, k) + screen_history::NETWORK_PLAYER
}

/// The last record of a channel emptied for good: channel 0 gets back one local record with no screen and opens the
/// default screen; a remote channel sends the quit packet to its player.
///
/// Channel 0 (the low word): record 0 of the global manager reset (no player, no key, no screen, active, no screen key,
/// the local Display, the "Continue Game" time −1; the away flag cleared, the done flag kept), its count 1, then
/// `ScreenManager::open_screen` with the default screen's five values (`screen_history::DEFAULT_BUILD`). Another channel:
/// the quit packet (`PACKET_QUIT`, `scrman_command_packet`) sent to that channel number (`Network::send_packet`, the
/// result ignored).
pub(crate) unsafe fn last_record_removed(sm: usize, channel: u32) {
    use screen_history as h;
    if channel as u16 == 0 {
        covered!("tel46_2 channel 0 starts again");
        let g = G_SCREEN_MANAGER;
        write_u16(g + h::NETWORK_PLAYER, 0);
        write_u16(channel_count_at(g, 0), 1);
        write_u32(g + h::ACTIVE_FLAG, 1);
        write_u32(g + h::KEY, 0);
        write_usize(g + h::FIRST_NODE, 0);
        write_usize(g + h::LAST_NODE, 0);
        write_usize(g + h::CURRENT_NODE, 0);
        write_u16(g + h::FLAGGED_COUNT, 0);
        write_u16(g + h::NODE_COUNT, 0);
        write_usize(g + screen_manager::DISPLAY, g + h::LOCAL_DISPLAY);
        write_u32(g + h::AWAY, 0);
        write_u16(g + h::SCREEN_KEY, 0xffff);
        write_u32(g + h::SCREEN_KEY_DATA, 0);
        write_i32(g + MENUBAR_SLOT_CONTINUE_TIME, -1);
        let d = sm + h::DEFAULT_BUILD;
        exe::screenmanager_open_screen(sm, read_usize(d), read_usize(d + 4), read_u32(d + 8), read_usize(d + 0xc), read_u32(d + 0x10)); // tel46_2: the default screen
        return;
    }
    covered!("tel46_2 a remote channel emptied");
    scrman_command_packet(sm, PACKET_QUIT);
    exe::network_send_packet(read_usize(sm + h::NETWORK), read_usize(sm + h::NET_BUFFER), read_u32(sm + h::NET_BUFFER_POS), channel);
}

/// The snapshot slot of the current channel (`G_SCREEN_MANAGER_CURRENT_SLOT`) in the pool, in 32 bits as the original.
pub(crate) unsafe fn snapshot_slot(pool: usize) -> usize {
    pool.wrapping_add((read_i16(G_SCREEN_MANAGER_CURRENT_SLOT) as i32).wrapping_mul(SNAPSHOT_SLOT_SIZE) as u32 as usize)
}

/// Sends the buffer `b` (its bytes and position) to `player` (`Network::send_packet`); failing, the "Network Error"
/// box of display.cpp at `line` and false.
pub(crate) unsafe fn send_section_packet(session: usize, b: usize, player: u32, line: u32) -> bool {
    if exe::network_send_packet(session, read_usize(b + network_buffer::DATA), read_u32(b + network_buffer::POS), player) == 0 {
        display_network_error(line);
        return false;
    }
    true
}

/// Section 0's body: the background picture (`ScreenManager::get_background_picture`, `put_text_unchecked`), the colour
/// format (1 when `SCREEN_GREEN_MASK` is `GREEN_MASK_565`), the area count and the widget count (words), the focus flags
/// (byte) and the focus item (word).
pub(crate) unsafe fn put_screen_header(d: usize, b: usize) {
    put_text_unchecked(b, exe::screenmanager_get_background_picture(G_SCREEN_MANAGER));
    network_buffer_put_char(b, (read_u32(SCREEN_GREEN_MASK) == GREEN_MASK_565) as u32); // tel46_3: the colour format
    network_buffer_put_short(b, read_u16(d + display_life::AREA_COUNT) as u32);
    network_buffer_put_short(b, read_u16(d + display_list::ITEM_COUNT) as u32);
    network_buffer_put_char(b, read_u8(d + display::FOCUS_FLAGS) as u32);
    network_buffer_put_short(b, read_u16(d + display::FOCUS_ITEM) as u32);
}

/// Section 1's body: every widget of the Display (`display_list::ITEM_COUNT`, read anew each turn), `put_widget`.
pub(crate) unsafe fn put_widgets(d: usize, b: usize) {
    let mut k: i16 = 0;
    while k < read_i16(d + display_list::ITEM_COUNT) {
        put_widget(d, b, k);
        k = k.wrapping_add(1);
    }
}

/// After the widget section is sent, the current slot's snapshot takes the Display's widgets: when the Display has a
/// channel and there is a pool, the slot's count = `display_list::ITEM_COUNT` and the item table (count × 0x18c bytes)
/// is copied there.
pub(crate) unsafe fn save_widget_snapshot(d: usize) {
    let pool = read_usize(DISPLAY_SNAPSHOT_POOL);
    if read_u32(d + display_life::CHANNEL) == 0 || pool == 0 {
        return;
    }
    let count = read_i16(d + display_list::ITEM_COUNT);
    write_i16(snapshot_slot(pool) + SNAPSHOT_COUNT, count);
    let size = (count as i32 * display_list::ITEM_SIZE as i32) as usize;
    core::ptr::copy((d + display_list::ITEMS) as *const u8, snapshot_slot(read_usize(DISPLAY_SNAPSHOT_POOL)) as *mut u8, size); // tel46_3: the snapshot
}

/// Section 3: for each area (`display_life::AREA_COUNT`) with a pending scroll row (`area_scroll::PENDING_ROW` ≠ −1)
/// a packet (position 0): `PACKET_AREA_SCROLL_ROW` (box 133), the area (word, 134), the row (`put_long`), sent
/// (failing: the box display.cpp 2287 and 0); the bytes of the packets sent add up. Then the section's end packet
/// (position 0, the byte 3) sent (failing: the box display.cpp 2304 and 0). Returns the sum plus the last packet.
pub(crate) unsafe fn send_scroll_rows(d: usize, session: usize, player: u32) -> i32 {
    let b = NET_SEND_BUFFER;
    let mut total: u32 = 0;
    let mut a: i16 = 0;
    while a < read_i16(d + display_life::AREA_COUNT) {
        let row = read_u32(display_area_at(d, a) + area_scroll::PENDING_ROW);
        if row as i32 != -1 {
            covered!("tel46_3 an area's scroll row");
            write_u32(b + network_buffer::POS, 0);
            network_buffer_put_char(b, PACKET_AREA_SCROLL_ROW as u32);
            network_buffer_put_short(b, a as u16 as u32);
            network_buffer_put_long(b, row);
            if !send_section_packet(session, b, player, 0x8ef) {
                return 0;
            }
            total = total.wrapping_add(read_u32(b + network_buffer::POS));
        }
        a = a.wrapping_add(1);
    }
    write_u32(b + network_buffer::POS, 0);
    network_buffer_put_char(b, SECTION_SCROLL_ROWS as u32);
    if !send_section_packet(session, b, player, 0x900) {
        return 0;
    }
    total.wrapping_add(read_u32(b + network_buffer::POS)) as i32
}

/// The bytes a section's body builder writes, built into a scratch NetworkBuffer large enough that no room check fails
/// (1 MB): the section byte first. None when the body passes the real buffer's capacity (the original shows a box
/// there and the plan stops).
pub(crate) unsafe fn scratch_section(section: u8, build: impl FnOnce(usize)) -> Option<Vec<u8>> {
    let mut bytes = vec![0u8; 0x100000];
    let mut header = [bytes.as_mut_ptr() as u32, 0, 0x80000];
    let b = header.as_mut_ptr() as usize;
    network_buffer_put_char(b, section as u32);
    build(b);
    let n = header[1] as usize;
    if n > read_u32(NET_SEND_BUFFER + network_buffer::CAPACITY) as usize {
        return None;
    }
    bytes.truncate(n);
    Some(bytes)
}

/// The current screen's input function with `click`.
pub(crate) unsafe fn current_screen_input(sm: usize, click: u32) -> i32 {
    core::mem::transmute::<usize, MonitorInputFn>(read_usize(current_screen_node(sm) + screen_node_fields::INPUT))(click)
}

/// Stops a sound slot that has finished playing (`SoundPlayer` 0x84cf00, then `stop_slot`); the slot, or `None`.
pub(crate) unsafe fn stop_finished_sound() -> Option<u8> {
    let player = read_usize(SOUND_PLAYER);
    if player == 0 {
        return None;
    }
    let slot = core::mem::transmute::<usize, unsafe extern "thiscall" fn(usize) -> u8>(FN_SOUNDPLAYER_TAKE_FINISHED_SLOT)(player);
    if slot == 0xff {
        return None;
    }
    // simplification: the original pushes the slot with a high part it does not set; stop_slot reads only the byte
    exe::soundplayer_stop_slot(player, slot as i8 as u32);
    Some(slot)
}

/// Builds the current channel's screen: for channel 0 the mouse buttons are let go; `ACTIVE_FLAG` = 0, the Display
/// reset (`Display::reset(1)`), the current screen's build function runs with the Display's redraw blocked
/// (`DISPLAY_REDRAW_BLOCKED`), then `SCREEN_CLEARED` = 0 and the screen drawn (`Display::draw_screen` −1 ×4) for a
/// local record, or logged as sent (`Display::log_screen_sent`) for a remote one.
pub(crate) unsafe fn monitor_build_screen(sm: usize, slot: i16) {
    use screen_history as h;
    if slot == 0 {
        write_u32(G_MOUSE_LEFT_BUTTON_DOWN, 0);
        write_u32(DISPLAY_RIGHT_BUTTON, 0);
    }
    write_u32(screen_record(sm) + h::ACTIVE_FLAG, 0);
    exe::display_reset(screens_current_display(sm), 1);
    write_u32(screens_current_display(sm) + DISPLAY_REDRAW_BLOCKED, 1);
    core::mem::transmute::<usize, MonitorScreenFn>(read_usize(current_screen_node(sm) + screen_node_fields::BUILD))();
    write_u32(screens_current_display(sm) + DISPLAY_REDRAW_BLOCKED, 0);
    write_u32(screens_current_display(sm) + display_list::SCREEN_CLEARED, 0);
    let player = read_u16(screen_record(sm) + h::NETWORK_PLAYER);
    if player == 0 {
        exe::display_draw_screen(screens_current_display(sm), u32::MAX, u32::MAX, u32::MAX, u32::MAX);
    } else {
        covered!("tel45_1 a remote screen sent");
        let log: unsafe extern "thiscall" fn(usize, usize, u32) = core::mem::transmute(FN_DISPLAY_LOG_SCREEN_SENT);
        log(screens_current_display(sm), read_usize(sm + h::NETWORK), player as u32);
    }
}

/// With the automatic Continue on (`SCRMAN_AUTO_CONTINUE_IDLE` seconds): the last click time is set when unset and on
/// every click; due when the idle seconds have passed since the last click and `SCRMAN_AUTO_CONTINUE_MIN` seconds since
/// monitor started.
pub(crate) unsafe fn monitor_auto_continue_due(sm: usize, click: u32, start: i32) -> bool {
    let idle = read_u16(sm + SCRMAN_AUTO_CONTINUE_IDLE);
    if idle == 0 {
        return false;
    }
    let last = sm + SCRMAN_AUTO_CONTINUE_LAST;
    if read_i32(last) == 0 {
        exe::at_946ebb(last as *mut i32);
    }
    if click as i16 != -1 {
        exe::at_946ebb(last as *mut i32);
    }
    let mut now = 0i32;
    exe::at_946ebb(&mut now);
    now >= (idle as i32).wrapping_add(read_i32(last)) && now >= (read_u16(sm + SCRMAN_AUTO_CONTINUE_MIN) as i32).wrapping_add(start)
}

/// The invalid player message (`who` in "SCREEN_MANAGER::monitor() - invalid player (%s)", into the text buffer; the
/// box does not show it) and the box `scrman.cpp 455`.
pub(crate) unsafe fn monitor_invalid_player(who: usize) {
    covered!("tel45_1 invalid player");
    let format: Tel28FormatFn = core::mem::transmute(FN_CRT_SPRINTF);
    format(GUI_SCRATCH_TEXT, STR_INVALID_PLAYER, who);
    tel26_error_box(SCRMAN_CPP, 0x1c7);
}

/// Acts on a screen's code, as many times as a going back asks the screen's input again.
///
/// −12 first sends the acknowledge (`monitor_acknowledge`) and then acts as any other code. −13, −8, −6, −5: the
/// screen ends (`monitor_finish_screen`). −11, −4: the screen is built again (`ACTIVE_FLAG`). −10: back to before the
/// last single-instance run (`monitor_back_to_flagged`), −9: back one screen (`monitor_back`); both ask the input again
/// and a nonzero answer is acted on in turn. −3 forward, −2 back without dropping (not from a single-instance screen),
/// −1 to the first screen: the leave function runs and, when there is a screen to go to, it becomes current and is
/// built again. Any other code: with a click and no rebuild pending, the screen is redrawn
/// (`ScreenManager::redraw_screen(0, 0)`).
pub(crate) unsafe fn monitor_handle_code(sm: usize, mut code: i32, click: u32) -> i32 {
    use screen_history as h;
    use screen_node_fields as n;
    loop {
        if code == -12 {
            monitor_acknowledge(sm);
        }
        match code {
            -13 | -8 | -6 | -5 => return monitor_finish_screen(sm, code),
            -11 | -4 => {
                write_u32(screen_record(sm) + h::ACTIVE_FLAG, 1);
                return code;
            }
            -10 | -9 => {
                code = if code == -9 { monitor_back(sm) } else { monitor_back_to_flagged(sm) };
                if code == 0 {
                    return 0;
                }
            }
            -3 => {
                run_node_fn(current_screen_node(sm), n::LEAVE);
                let next = read_usize(current_screen_node(sm) + n::NEXT);
                if next != 0 {
                    write_usize(screen_record(sm) + h::CURRENT_NODE, next);
                    write_u32(screen_record(sm) + h::ACTIVE_FLAG, 1);
                }
                return code;
            }
            -2 => {
                run_node_fn(current_screen_node(sm), n::LEAVE);
                let node = current_screen_node(sm);
                let prev = read_usize(node + n::PREV);
                if prev != 0 && read_u32(node + n::FLAG) == 0 {
                    write_usize(screen_record(sm) + h::CURRENT_NODE, prev);
                    write_u32(screen_record(sm) + h::ACTIVE_FLAG, 1);
                }
                return code;
            }
            -1 => {
                run_node_fn(current_screen_node(sm), n::LEAVE);
                let first = read_usize(screen_record(sm) + h::FIRST_NODE);
                if first != 0 {
                    write_usize(screen_record(sm) + h::CURRENT_NODE, first);
                    write_u32(screen_record(sm) + h::ACTIVE_FLAG, 1);
                }
                return code;
            }
            _ => {
                if click as i16 != -1 && read_u32(screen_record(sm) + h::ACTIVE_FLAG) == 0 {
                    exe::screenmanager_redraw_screen(sm, 0, 0);
                }
                return code;
            }
        }
    }
}

/// 1 when every channel with records has record 0 done, else 0.
pub(crate) unsafe fn monitor_all_done(sm: usize) -> u32 {
    (0..0x10i16).all(|c| scrman_channel_count(sm, c) == 0 || read_u32(scrman_channel_record(sm, c, 0) + screen_history::DONE) != 0) as u32
}

/// Closes the current record: with a current screen, the exit function of every node from the first runs (the current
/// node walking along), the current node comes back, its leave function runs, the Display is reset
/// (`Display::reset(1)`) and there is no current node; `ACTIVE_FLAG` = 0 and the history freed
/// (`ScreenManager::free_all_screens`).
pub(crate) unsafe fn monitor_close_record(sm: usize) {
    use screen_history as h;
    use screen_node_fields as n;
    let saved = current_screen_node(sm);
    if saved != 0 {
        write_usize(screen_record(sm) + h::CURRENT_NODE, read_usize(screen_record(sm) + h::FIRST_NODE));
        loop {
            let node = current_screen_node(sm);
            if node == 0 {
                break;
            }
            run_node_fn(node, n::EXIT);
            write_usize(screen_record(sm) + h::CURRENT_NODE, read_usize(current_screen_node(sm) + n::NEXT));
        }
        write_usize(screen_record(sm) + h::CURRENT_NODE, saved);
        run_node_fn(current_screen_node(sm), n::LEAVE);
        exe::display_reset(screens_current_display(sm), 1);
        write_usize(screen_record(sm) + h::CURRENT_NODE, 0);
    }
    write_u32(screen_record(sm) + h::ACTIVE_FLAG, 0);
    exe::screenmanager_free_all_screens(sm);
}

/// A text into the buffer as the original's inline copies: its length with the terminator by
/// `NetworkBuffer::put_short` (box network.h 134), then the bytes and the terminator with no room check, the position
/// advanced by them (the length sign-extended from its word).
pub(crate) unsafe fn put_text_unchecked(b: usize, text: usize) {
    let len = c_string_len(text) as u32 + 1;
    network_buffer_put_short(b, len);
    let n = len as i16 as i32;
    core::ptr::copy(text as *const u8, network_buffer_cursor(b) as *mut u8, n as usize);
    network_buffer_advance(b, n as u32);
}

/// One widget into the widget section: its fields (`Guio::get_fields`, by address) coded with the smaller mask.
///
/// The full mask (`full_widget_mask`); with a widget among the 9 before it with the same look (`same_look_item`) the
/// look bits are dropped (`MASK_LOOK`), `MASK_SAME_AS` added and the size lowered by `SAME_AS_SAVING` (17, though the
/// look takes up to 19 bytes; the size only chooses). When the Display has a channel (`display_life::CHANNEL`), there is
/// a snapshot pool and the current slot's snapshot has this widget (k below its count), the change mask against it
/// (`delta_widget_mask`) is used when its size is below the full one (unsigned). The mask (`put_ulong`), then each
/// field of the mask in `WIDGET_FIELDS` order, the text (`put_text_unchecked`) after the text colour, and with
/// `MASK_SAME_AS` the earlier item (`put_short`).
pub(crate) unsafe fn put_widget(d: usize, b: usize, k: i16) {
    let f = click_guio_fields(display_item_at(d, k));
    let mut delta = (0u32, 0u32);
    let pool = read_usize(DISPLAY_SNAPSHOT_POOL);
    if read_u32(d + display_life::CHANNEL) != 0 && pool != 0 {
        let slot = snapshot_slot(pool);
        if k < read_i16(slot + SNAPSHOT_COUNT) {
            covered!("tel46_3 a widget against its snapshot");
            let s = click_guio_fields(slot.wrapping_add((k as i32 * display_list::ITEM_SIZE as i32) as usize));
            delta = delta_widget_mask(&f, &s);
        }
    }
    let (mut full, mut full_size) = full_widget_mask(&f);
    let same = same_look_item(d, k, &f);
    if same != -1 {
        covered!("tel46_3 a widget looks like an earlier one");
        full = (full & !MASK_LOOK) | MASK_SAME_AS;
        full_size = full_size.wrapping_sub(SAME_AS_SAVING);
    }
    let mask = if delta.0 != 0 && delta.1 < full_size { delta.0 } else { full }; // tel46_3: the smaller mask
    network_buffer_put_ulong(b, mask);
    for field in WIDGET_FIELDS.iter() {
        if field.bit == 0x8000 && mask & MASK_TEXT != 0 {
            put_text_unchecked(b, f.text);
        }
        if mask & field.bit != 0 {
            (field.put)(b, (field.get)(&f));
        }
    }
    if mask & MASK_SAME_AS != 0 {
        network_buffer_put_short(b, same as u16 as u32);
    }
}

/// Runs the screen function at `field` of `node` when it is set.
pub(crate) unsafe fn run_node_fn(node: usize, field: usize) {
    let f = read_usize(node + field);
    if f != 0 {
        core::mem::transmute::<usize, MonitorScreenFn>(f)();
    }
}

/// Code −12: the acknowledge packet (command 4, `scrman_command_packet`) sent to the player of the last received
/// packet (`Network::send_packet`, the result not checked).
pub(crate) unsafe fn monitor_acknowledge(sm: usize) {
    use screen_history as h;
    covered!("tel45_1 network acknowledge");
    // fix (DEFEITOS_DO_ORIGINAL 0x7fc7e0): the original sends packet 4 without checking for a network session
    if read_usize(sm + h::NETWORK) == 0 {
        fixed!("0x7fc7e0", "code -12 without a network session: no packet");
        return;
    }
    scrman_command_packet(sm, 4);
    exe::network_send_packet(read_usize(sm + h::NETWORK), read_usize(sm + h::NET_BUFFER), read_u32(sm + h::NET_BUFFER_POS),
        read_u16(sm + SCRMAN_RECEIVED_PLAYER) as u32);
}

/// Code −9, back one screen: the leave function runs; the last nodes are dropped (`monitor_drop_last_node`) up to and
/// including the first single-instance one; a node with nothing before it gives −5 instead. Then the input again
/// (`monitor_input_again`).
pub(crate) unsafe fn monitor_back(sm: usize) -> i32 {
    use screen_history as h;
    use screen_node_fields as n;
    covered!("tel45_1 back one screen");
    run_node_fn(current_screen_node(sm), n::LEAVE);
    let mut node = read_usize(screen_record(sm) + h::LAST_NODE);
    let mut flag = 0;
    while node != 0 && flag == 0 {
        flag = read_u32(node + n::FLAG);
        if monitor_drop_last_node(sm, node).is_none() {
            return -5;
        }
        node = read_usize(screen_record(sm) + h::LAST_NODE);
    }
    monitor_input_again(sm)
}

/// Code −10, back to before the last single-instance run: the leave function runs; from the last node back, the first
/// node of the last run of flagged nodes is found (none: straight to the input again). When it is the first node: the
/// flagged count 0 and −5. Otherwise the history ends before it and it and every node after it are freed (the flagged
/// and node counts go down), the current node is the new last one, and the input runs again.
pub(crate) unsafe fn monitor_back_to_flagged(sm: usize) -> i32 {
    use screen_history as h;
    use screen_node_fields as n;
    covered!("tel45_1 back before the flagged screens");
    run_node_fn(current_screen_node(sm), n::LEAVE);
    let mut node = read_usize(screen_record(sm) + h::LAST_NODE);
    while node != 0 {
        if read_u32(node + n::FLAG) != 0 {
            let prev = read_usize(node + n::PREV);
            if prev == 0 || read_u32(prev + n::FLAG) == 0 {
                break;
            }
        }
        node = read_usize(node + n::PREV);
    }
    if node != 0 {
        if node == read_usize(screen_record(sm) + h::FIRST_NODE) {
            write_u16(screen_record(sm) + h::FLAGGED_COUNT, 0);
            return -5;
        }
        let prev = read_usize(node + n::PREV);
        write_usize(screen_record(sm) + h::LAST_NODE, prev);
        write_usize(prev + n::NEXT, 0);
        while node != 0 {
            if read_u32(node + n::FLAG) != 0 {
                write_i16(screen_record(sm) + h::FLAGGED_COUNT, read_i16(screen_record(sm) + h::FLAGGED_COUNT).wrapping_sub(1));
            }
            write_usize(screen_record(sm) + h::CURRENT_NODE, read_usize(node + n::NEXT));
            free_screen_node(node);
            write_i16(screen_record(sm) + h::NODE_COUNT, read_i16(screen_record(sm) + h::NODE_COUNT).wrapping_sub(1));
            node = current_screen_node(sm);
        }
        write_usize(screen_record(sm) + h::CURRENT_NODE, read_usize(screen_record(sm) + h::LAST_NODE));
    }
    monitor_input_again(sm)
}

/// Codes −13, −8, −6, −5: the screen ends. Returns the code, 0 when a single-instance screen takes over.
///
/// With flagged screens in the history: from the last node back, the first flagged one with no exit function (or any
/// flagged one for −13) becomes current and is built again, the code becomes 0, and only the waiting manager switch
/// follows. None found: the code also becomes 0 (defect of the original: −6 and −8 then lose their effect) and the
/// current node goes back to what it was. Then: −6 marks the record done and away; otherwise a record not away has its
/// done flag toggled (Continue pressed or taken back). The record is built again. Walking the channel's records from
/// 0: for −8 each record not away takes record 0's done flag and is built again; the first record neither away nor done
/// is swapped to the front (`utils_swap_bytes`) and built again. Last, `monitor_switch_to_waiting_manager`.
pub(crate) unsafe fn monitor_finish_screen(sm: usize, mut code: i32) -> i32 {
    use screen_history as h;
    use screen_node_fields as n;
    covered!("tel45_1 the screen ends");
    let saved = current_screen_node(sm);
    if read_i16(screen_record(sm) + h::FLAGGED_COUNT) > 0 {
        write_usize(screen_record(sm) + h::CURRENT_NODE, read_usize(screen_record(sm) + h::LAST_NODE));
        let mut found = false;
        loop {
            let node = current_screen_node(sm);
            if node == 0 {
                break;
            }
            if read_u32(node + n::FLAG) != 0 && (read_usize(node + n::EXIT) == 0 || code == -13) {
                write_u32(screen_record(sm) + h::ACTIVE_FLAG, 1);
                found = true;
                break;
            }
            write_usize(screen_record(sm) + h::CURRENT_NODE, read_usize(node + n::PREV));
        }
        code = 0;
        if found {
            covered!("tel45_1 a single-instance screen takes over");
            monitor_switch_to_waiting_manager(sm);
            return 0;
        }
    }
    write_usize(screen_record(sm) + h::CURRENT_NODE, saved);
    let rec = screen_record(sm);
    if code == -6 {
        write_u32(rec + h::DONE, 1);
        write_u32(rec + h::AWAY, 1);
    } else if read_u32(rec + h::AWAY) == 0 {
        write_u32(rec + h::DONE, (read_u32(rec + h::DONE) == 0) as u32);
    }
    write_u32(rec + h::ACTIVE_FLAG, 1);
    let slot = read_i16(sm + screen_manager::CURRENT_SLOT);
    let mut k = 0i16;
    while k < scrman_channel_count(sm, slot) {
        let r = scrman_channel_record(sm, slot, k);
        if code == -8 && read_u32(r + h::AWAY) == 0 {
            write_u32(r + h::DONE, read_u32(rec + h::DONE));
            write_u32(r + h::ACTIVE_FLAG, 1);
        }
        if read_u32(r + h::AWAY) == 0 && read_u32(r + h::DONE) == 0 {
            exe::utils_swap_bytes(channel_record_at(sm, slot as usize, 0) as *mut i32, channel_record_at(sm, slot as usize, k as usize) as *mut i32, 0x30);
            write_u32(rec + h::ACTIVE_FLAG, 1);
            break;
        }
        k += 1;
    }
    monitor_switch_to_waiting_manager(sm);
    code
}

/// The full mask of a widget and its size: each field that is not zero (the text when it is not empty, its length
/// without the terminator).
pub(crate) unsafe fn full_widget_mask(f: &GuioFields) -> (u32, u32) {
    let (mut mask, mut size) = (0u32, 0u32);
    for field in WIDGET_FIELDS.iter() {
        if (field.get)(f) != 0 {
            mask |= field.bit;
            size = size.wrapping_add(field.size);
        }
    }
    if f.text != 0 && read_u8(f.text) != 0 {
        mask |= MASK_TEXT;
        size = size.wrapping_add(c_string_len(f.text) as u32);
    }
    (mask, size)
}

/// The change mask of a widget against its snapshot `s` and its size: `MASK_DELTA` and each field that differs (the
/// text only when both texts exist and differ, its length without the terminator).
pub(crate) unsafe fn delta_widget_mask(f: &GuioFields, s: &GuioFields) -> (u32, u32) {
    let (mut mask, mut size) = (MASK_DELTA, 0u32);
    for field in WIDGET_FIELDS.iter() {
        if widget_field_differs(field, f, s) {
            mask |= field.bit;
            size = size.wrapping_add(field.size);
        }
    }
    if f.text != 0 && s.text != 0 && c_string_bytes(f.text) != c_string_bytes(s.text) {
        mask |= MASK_TEXT;
        size = size.wrapping_add(c_string_len(f.text) as u32);
    }
    (mask, size)
}

/// The earlier item (k − 1 down to k − 9, stopping at 0) whose look (flags, style, colour, highlight colour, third
/// colour, font and text colour, read from the item table) equals the widget's; −1 when none.
pub(crate) unsafe fn same_look_item(d: usize, k: i16, f: &GuioFields) -> i16 {
    let mut j = k.wrapping_sub(1);
    while j >= 0 && (j as i32) > k as i32 - SAME_AS_REACH {
        let item = display_item_at(d, j);
        if f.flags == read_u32(item + display_item::FLAGS) && f.style == read_u32(item + display_item::STYLE)
            && f.colour == read_u16(item + guio_fields::COLOUR) && f.highlight == read_u16(item + guio_fields::HIGHLIGHT_COLOUR)
            && f.colour_c == read_u32(item + GUIO_COLOUR_C) && f.font == read_u16(item + display_item::FONT)
            && f.text_colour == read_u16(item + guio_fields::TEXT_COLOUR)
        {
            return j;
        }
        j -= 1;
    }
    -1
}

/// The current screen's input asked again with −1 (`SCRMAN_INPUT_AGAIN` = 1 meanwhile): an answer of 0 marks the
/// screen to be built again (`ACTIVE_FLAG`).
pub(crate) unsafe fn monitor_input_again(sm: usize) -> i32 {
    write_u32(sm + SCRMAN_INPUT_AGAIN, 1);
    let code = current_screen_input(sm, u32::MAX);
    write_u32(sm + SCRMAN_INPUT_AGAIN, 0);
    if code == 0 {
        write_u32(screen_record(sm) + screen_history::ACTIVE_FLAG, 1);
    }
    code
}

/// Drops the last history node: its flag lowers the flagged count, the node before it becomes the current and the last
/// one, the node is freed (`free_screen_node`) and the count goes down. `None` when it has no node before it (the
/// flagged count is then 0 and nothing is dropped).
pub(crate) unsafe fn monitor_drop_last_node(sm: usize, node: usize) -> Option<()> {
    use screen_history as h;
    use screen_node_fields as n;
    if read_u32(node + n::FLAG) != 0 {
        write_i16(screen_record(sm) + h::FLAGGED_COUNT, read_i16(screen_record(sm) + h::FLAGGED_COUNT).wrapping_sub(1));
    }
    let prev = read_usize(node + n::PREV);
    if prev == 0 {
        write_u16(screen_record(sm) + h::FLAGGED_COUNT, 0);
        return None;
    }
    write_usize(screen_record(sm) + h::CURRENT_NODE, prev);
    write_usize(screen_record(sm) + h::LAST_NODE, prev);
    write_usize(prev + n::NEXT, 0);
    free_screen_node(node);
    write_i16(screen_record(sm) + h::NODE_COUNT, read_i16(screen_record(sm) + h::NODE_COUNT).wrapping_sub(1));
    Some(())
}

/// A manager waiting for the screens (`SCRMAN_WAITING_MANAGER`, nonzero) gets them (`ScreenManager::switch_to_manager`)
/// and the wait is cleared.
pub(crate) unsafe fn monitor_switch_to_waiting_manager(sm: usize) {
    let key = read_u32(sm + SCRMAN_WAITING_MANAGER);
    if key != 0 {
        covered!("tel45_1 switch to the waiting manager");
        core::mem::transmute::<usize, unsafe extern "thiscall" fn(usize, u32)>(FN_SCREENMANAGER_SWITCH_TO_MANAGER)(sm, key);
        write_u32(sm + SCRMAN_WAITING_MANAGER, 0);
    }
}

/// The words of `GuioFields` compare as words; the others as dwords (`get` gives the word zero-extended, so a plain
/// comparison is the same).
pub(crate) fn widget_field_differs(field: &WidgetField, a: &GuioFields, b: &GuioFields) -> bool {
    (field.get)(a) != (field.get)(b)
}

/// Screen manager fields the two loops use (offsets from the manager, like `screen_history`); named after the global of
/// the same address (`G_SCREEN_MANAGER` + offset) where that one has a name.
/// The menubar handler (cdecl(u32)), run when the clicked item's id is the menubar item id (an i32); the id the network
/// client puts back on that item after the menubar dialog [inference].
pub(crate) const SCRMAN_MENUBAR_HANDLER: usize = MENUBAR_HANDLER - G_SCREEN_MANAGER;

pub(crate) const SCRMAN_MENUBAR_ITEM_ID: usize = 0x37f2;

pub(crate) const SCRMAN_MENUBAR_RESTORE_ID: usize = 0x37f6;

/// The manager key monitor switches to when a screen has ended (0 none).
pub(crate) const SCRMAN_WAITING_MANAGER: usize = G_MATCH_WAITING_MANAGER - G_SCREEN_MANAGER;

/// u32: 1 while a screen's input runs again with −1 after going back [inference].
pub(crate) const SCRMAN_INPUT_AGAIN: usize = 0x3834;

/// u32: the network client shows "Contacting Server..." while it waits for a click to go through.
pub(crate) const SCRMAN_JOIN_BY_ADDRESS: usize = NETWORK_JOIN_BY_ADDRESS - G_SCREEN_MANAGER;

/// u32: 1 while monitor runs [inference].
pub(crate) const SCRMAN_IN_MONITOR: usize = 0x383c;

/// u16: the player the last received packet came from.
pub(crate) const SCRMAN_RECEIVED_PLAYER: usize = 0x382e;

/// u16: the id an item with id 0 stands for.
pub(crate) const SCRMAN_DEFAULT_COMMAND_ID: usize = G_CURRENT_COMMAND_ID - G_SCREEN_MANAGER;

/// The automatic Continue [inference]: the time of the last click (i32), the seconds without a click (u16, 0 = off) and
/// the seconds since monitor started (u16) after which the screen ends by itself.
pub(crate) const SCRMAN_AUTO_CONTINUE_LAST: usize = 0x262798;

pub(crate) const SCRMAN_AUTO_CONTINUE_IDLE: usize = 0x26279c;

pub(crate) const SCRMAN_AUTO_CONTINUE_MIN: usize = 0x26279e;

/// cdecl(): run after every input handled by monitor (0 none) [inference].
pub(crate) const SCRMAN_LOOP_CALLBACK: usize = 0x262506;

/// The dword monitor compares with 2016 (0x7e0) to set `DISPLAY_FLAG_559` (the sixth dword of an 8-dword block at
/// 0xae3158 the original copies whole to the stack) [inference].
pub(crate) const MONITOR_MODE_DWORD: usize = 0xae316c;

/// u32: a packet starting with command 0 (a new screen) arrived; the client then sends keepalives while it waits
/// [inference].
pub(crate) const CLIENT_KEEPALIVE_ARMED: usize = 0xdd6bf8;

/// "local player", "network msg", "new player joined" (the three callers named in the invalid player message), the
/// message format, "Processing, Please Wait ..." and "Contacting\nServer...".
pub(crate) const STR_LOCAL_PLAYER: usize = 0xa7de14;

pub(crate) const STR_NETWORK_MSG: usize = 0xa7de24;

pub(crate) const STR_NEW_PLAYER_JOINED: usize = 0xa7de30;

pub(crate) const STR_INVALID_PLAYER: usize = 0xa7dde4;

pub(crate) const STR_PROCESSING: usize = 0xa7dda0;

pub(crate) const STR_CONTACTING_SERVER: usize = 0xa7de44;

/// Exe routines the loops call by address (most are Rust already, through their detours).
pub(crate) const FN_SOUNDPLAYER_TAKE_FINISHED_SLOT: usize = 0x84cf00; // thiscall(player) -> al: a finished slot, −1 none [inference]

pub(crate) const FN_NETWORK_RECEIVE_PACKET: usize = 0x77af20; // thiscall(network, out, *player) ret 8

pub(crate) const FN_DISPLAY_POLL_INPUT: usize = 0x55f620; // thiscall(display) -> the clicked item, −1 none

pub(crate) const FN_DISPLAY_LOG_SCREEN_SENT: usize = 0x5622a0; // thiscall(display, network, player) ret 8

pub(crate) const FN_DISPLAY_SEND_WIDGET_CLICK: usize = 0x568560; // thiscall(display, network, item) ret 8 -> ok

pub(crate) const FN_DISPLAY_SEND_KEEPALIVE: usize = 0x568470; // thiscall(display, network) ret 4

pub(crate) const FN_CLIENT_RELEASE_SLOT_SOCKET: usize = 0x77ac00; // thiscall(network, player) ret 4

pub(crate) const FN_SCREENMANAGER_SWITCH_TO_MANAGER: usize = 0x7ffcd0; // thiscall(manager, key) ret 4

/// A screen node's build, leave and exit functions, and its input function (the clicked item, −1 none -> a code).
pub(crate) type MonitorScreenFn = unsafe extern "C" fn();

pub(crate) type MonitorInputFn = unsafe extern "C" fn(u32) -> i32;

/// What `monitor_pick_channel` found: nothing this pass (straight to the next pass, or to the end check), or the
/// channel now current with its click and the name the invalid player message uses.
pub(crate) enum MonitorPick {
    Restart,
    EndCheck,
    Run(u32, usize),
}

/// The quit command of the network packets (a manager or the host leaves).
pub(crate) const PACKET_QUIT: u8 = 4;

/// `display_free_guio_snapshot_pool` (cdecl) and `display_clear_guio_snapshot` (stdcall(channel); the original calls it
/// with the record's Display in ecx, unused).
pub(crate) const FN_DISPLAY_FREE_SNAPSHOT_POOL: usize = 0x55f270;

pub(crate) const FN_DISPLAY_CLEAR_SNAPSHOT: usize = 0x55f290;

/// `Network::release_slot_socket` (thiscall(session, player) ret 4).
pub(crate) const FN_NETWORK_RELEASE_SLOT_SOCKET: usize = 0x77ac00;

/// The sections `Display::send_screen_section` sends (the first byte of each packet).
pub(crate) const SECTION_HEADER: u8 = 0;

pub(crate) const SECTION_WIDGETS: u8 = 1;

pub(crate) const SECTION_AREAS: u8 = 2;

pub(crate) const SECTION_SCROLL_ROWS: u8 = 3;

/// The command of one area's scroll row packet.
pub(crate) const PACKET_AREA_SCROLL_ROW: u8 = 0x10;

/// The green mask of the screen's pixel format [inference]: 0x7e0 is 5-6-5, which the header sends as 1.
pub(crate) const SCREEN_GREEN_MASK: usize = 0xae316c;

pub(crate) const GREEN_MASK_565: u32 = 0x7e0;

/// One channel's slot of the widget snapshot pool (`DISPLAY_SNAPSHOT_POOL`): 1200 widgets and their count (a word).
pub(crate) const SNAPSHOT_SLOT_SIZE: i32 = 0x74042;

pub(crate) const SNAPSHOT_COUNT: usize = 0x74040;

/// The widget field mask: the item is coded as changes from the snapshot (`MASK_DELTA`), or copies the look of an
/// earlier item (`MASK_SAME_AS`, then the bits of that look are dropped: `MASK_LOOK`).
pub(crate) const MASK_DELTA: u32 = 0x100000;

pub(crate) const MASK_TEXT: u32 = 0x4000;

/// How far back an item's look is searched for (the 9 items before it) and the bytes the full size drops then.
pub(crate) const SAME_AS_REACH: i32 = 10;

pub(crate) const SAME_AS_SAVING: u32 = 0x11;

/// The widget's dword after its colours (`Guio::get_fields`' third colour; no name yet).
pub(crate) const GUIO_COLOUR_C: usize = 0x3c;

/// The widget fields in packet order (the text, 0x4000, goes between the text colour and the length limit and is
/// written apart; the "same as" index, 0x80000, last).
pub(crate) const WIDGET_FIELDS: [WidgetField; 18] = [
    WidgetField { bit: 1, size: 4, put: network_buffer_put_ulong, get: |f| f.flags },
    WidgetField { bit: 2, size: 4, put: network_buffer_put_ulong, get: |f| f.style },
    WidgetField { bit: 4, size: 4, put: network_buffer_put_int, get: |f| f.target },
    WidgetField { bit: 8, size: 2, put: network_buffer_put_short, get: |f| f.x1 },
    WidgetField { bit: 0x10, size: 2, put: network_buffer_put_short, get: |f| f.y1 },
    WidgetField { bit: 0x20, size: 2, put: network_buffer_put_short, get: |f| f.x2 },
    WidgetField { bit: 0x40, size: 2, put: network_buffer_put_short, get: |f| f.y2 },
    WidgetField { bit: 0x80, size: 1, put: network_buffer_put_char, get: |f| f.column },
    WidgetField { bit: 0x100, size: 2, put: network_buffer_put_short, get: |f| f.row },
    WidgetField { bit: 0x200, size: 2, put: network_buffer_put_ushort, get: |f| f.colour as u32 },
    WidgetField { bit: 0x400, size: 2, put: network_buffer_put_ushort, get: |f| f.highlight as u32 },
    WidgetField { bit: 0x800, size: 4, put: network_buffer_put_ulong, get: |f| f.colour_c },
    WidgetField { bit: 0x1000, size: 1, put: network_buffer_put_char, get: |f| f.font as u32 },
    WidgetField { bit: 0x2000, size: 2, put: network_buffer_put_ushort, get: |f| f.text_colour as u32 },
    WidgetField { bit: 0x8000, size: 2, put: network_buffer_put_short, get: |f| f.max_length },
    WidgetField { bit: 0x10000, size: 4, put: network_buffer_put_long, get: |f| f.id },
    WidgetField { bit: 0x20000, size: 4, put: network_buffer_put_int, get: |f| f.data },
    WidgetField { bit: 0x40000, size: 2, put: network_buffer_put_short, get: |f| f.area as u32 },
];

/// u32 of a Display (past `display_life::DWORD_551`) that monitor sets on both of the manager's Displays [inference].
pub(crate) const DISPLAY_FLAG_559: usize = 0x12f559;

pub(crate) const MASK_SAME_AS: u32 = 0x80000;

pub(crate) const MASK_LOOK: u32 = 0x3e03;

/// One widget field the packet can carry: its mask bit, the bytes it takes, the `NetworkBuffer` writer and how to read
/// it from the `Guio::get_fields` result.
pub(crate) struct WidgetField {
    pub(crate) bit: u32,
    pub(crate) size: u32,
    pub(crate) put: unsafe extern "thiscall" fn(usize, u32),
    pub(crate) get: fn(&GuioFields) -> u32,
}
