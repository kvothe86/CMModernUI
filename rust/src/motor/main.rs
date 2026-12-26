use super::*;

/// The list node (14 bytes: +0 the item, +4 the size as a signed word, +6 the next, +0xa the previous) whose item has
/// the same bytes as `dado`, starting from the head (+2); 0 if none.
///
/// The size is used as in the original routine (movsx into the ecx of repe cmpsb): 0 counts as equal (the repe does not
/// run and ZF comes from the earlier xor).
pub(crate) unsafe fn find_list_node_by_bytes(this: Llist, given: usize) -> usize {
    let mut in_the = read_usize(this.addr() + 2); // cqb10: the search starts at the head
    while in_the != 0 {
        let n = read_i16(in_the + 4) as i32 as u32;
        let item = read_usize(in_the);
        let mut k = 0u32;
        while k < n && *((item + k as usize) as *const u8) == read_u8(given + k as usize) {
            k += 1;
        }
        if k == n {
            return in_the;
        }
        in_the = read_usize(in_the + 6);
    }
    0
}

/// Builds a list node that holds its own copy of an item: the next and previous links are cleared, a buffer of `size`
/// bytes (the signed word widened) is allocated with `operator new`, the size is kept as a word and the item's bytes are
/// copied into the buffer. Returns the node. Only `LLIST::add_tail` (0x68d0d0) builds nodes.
/// Defect of the original: the allocation is not checked, so a failed `operator new` copies into address 0.
/// Original: `LLIST_NODE::LLIST_NODE` (0x68cfc0, main.cpp, thiscall, ret 8; the size is read as a word).
pub(crate) unsafe extern "thiscall" fn llist_node_new(this: usize, data: usize, size: u32) -> usize {
    let node = LlistNode(this);
    covered!("sx13_1 node built");
    let size = size as i16;
    node.set_prev(0);
    node.set_next(0);
    let copy = exe::crt_operator_new(size as i32 as u32);
    node.set_data_size(size);
    node.set_data(copy as i32);
    llist_copy_bytes(data, copy, size as i32 as usize); // sx13_1: the whole item
    this
}

/// Frees the copy of the item that a list node owns (`operator delete` of the node's data). The data pointer stays in the
/// node: the callers free the node right after.
/// Original: `LLIST_NODE::~LLIST_NODE` (0x68d010, main.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn llist_node_drop(this: usize) {
    exe::crt_operator_delete(LlistNode(this).data() as u32 as usize);
}

/// Initialises an empty linked list: the head, the tail and the cursor are cleared and the count is zero. Returns the
/// list.
/// Original: `LLIST::LLIST` (0x68d020, main.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn llist_new(this: usize) -> usize {
    let list = Llist(this);
    list.set_head(0);
    list.set_tail(0);
    list.set_cursor(0); // sx13_1: the cursor cleared
    list.set_count(0);
    this
}

/// Comparer for `llist_node_new`: only the original (it allocates the copy); the node must hold cleared links, the size
/// and a buffer with the item's bytes.
pub(crate) unsafe extern "thiscall" fn compare_llist_node_new(this: usize, data: usize, size: u32) -> usize {
    let r = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32) -> usize>(IDX_LLIST_NODE_NEW)(this, data, size);
    let node = LlistNode(this);
    let n = size as i16 as i32 as usize;
    let copy = node.data() as u32 as usize;
    let same_bytes = n == 0 || core::slice::from_raw_parts(copy as *const u8, n) == core::slice::from_raw_parts(data as *const u8, n);
    let ok = r == this && node.next() == 0 && node.prev() == 0 && node.data_size() == size as i16 && copy != 0 && same_bytes;
    SCOREBOARD.record(ok, || format!("llist_node_new(node {:#x}, data {:#x}, size {}) returned {:#x}: links {:#x}/{:#x}, size {}, copy {:#x}, same bytes {}",
        this, data, size as i16, r, node.next(), node.prev(), node.data_size(), copy, same_bytes));
    r
}

/// Comparer for `llist_node_drop`: only the original (it frees the copy); the node itself is not touched.
pub(crate) unsafe extern "thiscall" fn compare_llist_node_drop(this: usize) {
    let before: [u8; 14] = core::ptr::read_unaligned(this as *const [u8; 14]);
    original_fn::<unsafe extern "thiscall" fn(usize)>(IDX_LLIST_NODE_DROP)(this);
    let after: [u8; 14] = core::ptr::read_unaligned(this as *const [u8; 14]);
    SCOREBOARD.record(after == before, || format!("llist_node_drop(node {:#x}): node {:x?} -> {:x?}", this, before, after));
}

/// Comparer for `llist_new`: side by side over the 14-byte list header and the returned list.
pub(crate) unsafe extern "thiscall" fn compare_llist_new(this: usize) -> usize {
    let o = original_fn::<unsafe extern "thiscall" fn(usize) -> usize>(IDX_LLIST_NEW);
    let (r, n, equal, mo, mr) = crate::comparison::side_by_side_light(&[(this, 14)], || o(this), || llist_new(this));
    SCOREBOARD.record(equal && r == n, || format!("llist_new({:#x}) original={:#x} rust={:#x}: differences in {:?}", this, r, n, first_differences(&mo, &mr)));
    r
}

/// Frees every node of a linked list, from the head: each node's item copy (`LLIST_NODE::~LLIST_NODE`) and the node
/// (`operator delete`), the head moving to the next one each time. The count, the tail and the cursor are left as they
/// were (the list is going away); the head ends null.
/// Original: `LLIST::~LLIST` (0x68d040, main.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn llist_free_nodes(this: usize) {
    let list = Llist(this);
    while list.head() != 0 {
        let node = list.head();
        let next = LlistNode(node).next();
        exe::drop_llist_node(node);
        exe::crt_operator_delete(node);
        list.set_head(next);
    }
}

/// Returns the item of the cursor node and moves the cursor to the previous node; with no cursor, 0 (the cursor stays
/// null).
/// Original: `LLIST::get_prev` (0x68d1d0, main.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn llist_prev_item(this: usize) -> u32 {
    let list = Llist(this);
    let node = LlistNode(list.cursor());
    if node.is_null() {
        return 0;
    }
    covered!("sx13_2 step back");
    list.set_cursor(node.prev()); // sx13_2: the cursor goes back
    node.data() as u32
}

/// Unlinks a given node from the list and frees it: the head (when it is the head) or the previous node's next link
/// skips it, the tail (when it is the tail) or the next node's previous link skips it, the count goes down by one, a
/// cursor on it moves to its next node, and the item copy and the node are freed. Returns 1.
/// Original: `LLIST::remove_node` (0x68d280, main.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn llist_unlink(this: usize, node: usize) -> u32 {
    let list = Llist(this);
    let n = LlistNode(node);
    if node == list.head() {
        list.set_head(n.next());
    } else {
        LlistNode(n.prev()).set_next(n.next());
    }
    if node == list.tail() {
        covered!("sx13_2 tail unlinked");
        list.set_tail(n.prev()); // sx13_2: the tail goes back
    } else {
        LlistNode(n.next()).set_prev(n.prev());
    }
    let cursor = list.cursor();
    list.set_count(list.count().wrapping_sub(1));
    if node == cursor {
        list.set_cursor(LlistNode(cursor).next());
    }
    if node != 0 {
        exe::drop_llist_node(node);
        exe::crt_operator_delete(node);
    }
    1
}

/// Comparer for `llist_free_nodes`: only the original (it frees the nodes); the head ends null and the count, the tail
/// and the cursor are untouched.
pub(crate) unsafe extern "thiscall" fn compare_llist_free_nodes(this: usize) {
    let list = Llist(this);
    let (count, tail, cursor) = (list.count(), list.tail(), list.cursor());
    original_fn::<unsafe extern "thiscall" fn(usize)>(IDX_LLIST_FREE_NODES)(this);
    let ok = list.head() == 0 && list.count() == count && list.tail() == tail && list.cursor() == cursor;
    SCOREBOARD.record(ok, || format!("llist_free_nodes({:#x}): header {:x?}", this, core::ptr::read_unaligned(this as *const [u8; 14])));
}

/// Comparer for `llist_prev_item`: the cursor is saved and restored around each side (the game calls it very often).
pub(crate) unsafe extern "thiscall" fn compare_llist_prev_item(this: usize) -> u32 {
    let o = original_fn::<unsafe extern "thiscall" fn(usize) -> u32>(IDX_LLIST_PREV_ITEM);
    let list = Llist(this);
    let before = list.cursor();
    let r = o(this);
    let after = list.cursor();
    list.set_cursor(before);
    let v = llist_prev_item(this);
    let after_r = list.cursor();
    list.set_cursor(after);
    SCOREBOARD.record(after == after_r && r == v, || format!("llist_prev_item({:#x}) original={:#x} cursor {:#x} rust={:#x} cursor {:#x}", this, r, after, v, after_r));
    r
}

/// Comparer for `llist_unlink`: only the original (it frees the node), checked against the plan read before: the count
/// down by one, the head, the tail and the cursor, and the neighbours' links.
pub(crate) unsafe extern "thiscall" fn compare_llist_unlink(this: usize, node: usize) -> u32 {
    let list = Llist(this);
    let n = LlistNode(node);
    let before: [u8; 14] = core::ptr::read_unaligned(this as *const [u8; 14]);
    let (next, prev) = (n.next(), n.prev());
    let (count, head, tail, cursor) = (list.count(), list.head(), list.tail(), list.cursor());
    let r = original_fn::<unsafe extern "thiscall" fn(usize, usize) -> u32>(IDX_LLIST_UNLINK)(this, node);
    let ok = r == 1
        && list.count() == count.wrapping_sub(1)
        && list.head() == if node == head { next } else { head }
        && list.tail() == if node == tail { prev } else { tail }
        && list.cursor() == if node == cursor { next } else { cursor }
        && (node == head || LlistNode(prev).next() == next)
        && (node == tail || LlistNode(next).prev() == prev);
    SCOREBOARD.record(ok, || format!("llist_unlink({:#x}, node {:#x}) returned {}: header {:x?} -> {:x?}", this, node, r, before,
        core::ptr::read_unaligned(this as *const [u8; 14])));
    r
}

/// Empties the list (as `LLIST::clear`) and appends a copy of every item of the source list, in order
/// (`LLIST::add_tail` with the source node's size). The source is walked with its own cursor, which starts at its head
/// and moves on before each append; the copy stops at the end or at a node with a null item, where the source cursor
/// stays.
/// Original: `LLIST::copy_from` (0x68d2f0, main.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn llist_assign(this: usize, source: usize) {
    manager_manager_clear(this);
    let src = Llist(source);
    src.set_cursor(src.head()); // sx13_3: from the source's head
    loop {
        let node = LlistNode(src.cursor());
        if node.is_null() || node.data() == 0 {
            break;
        }
        covered!("sx13_3 item copied");
        src.set_cursor(node.next());
        // the original pushes the size as a word (the high half is stale); add_tail reads the word only
        exe::llist_add_tail(this, node.data() as u32 as usize, node.data_size() as u16 as u32);
    }
}

/// Comparer for `llist_assign`: only the original (it frees and allocates nodes), checked against the plan read from the
/// source before: the same items in the same order (bytes and sizes), the tail on the last node, the cursor of the copy
/// null and the source cursor where the walk stopped.
pub(crate) unsafe extern "thiscall" fn compare_llist_assign(this: usize, source: usize) {
    let src = Llist(source);
    let mut items = Vec::new();
    let mut stop = src.head();
    while stop != 0 && LlistNode(stop).data() != 0 {
        items.push((LlistNode(stop).data_size(), llist_item_bytes(LlistNode(stop))));
        stop = LlistNode(stop).next();
    }
    original_fn::<unsafe extern "thiscall" fn(usize, usize)>(IDX_LLIST_ASSIGN)(this, source);
    let list = Llist(this);
    let mut copied = Vec::new();
    let (mut node, mut last) = (list.head(), 0);
    while node != 0 && copied.len() <= items.len() {
        copied.push((LlistNode(node).data_size(), llist_item_bytes(LlistNode(node))));
        last = node;
        node = LlistNode(node).next();
    }
    let ok = this == source
        || (copied == items && list.count() as usize == items.len() && list.tail() == last && list.cursor() == 0 && src.cursor() == stop);
    SCOREBOARD.record(ok, || format!("llist_assign({:#x} <- {:#x}): {} items expected, {} copied (count {}), source cursor {:#x} (expected {:#x})",
        this, source, items.len(), copied.len(), list.count(), src.cursor(), stop));
}

/// Copies `n` bytes from `from` to `to` (the `rep movsd`/`rep movsb` of the list routines); nothing for 0.
pub(crate) unsafe fn llist_copy_bytes(from: usize, to: usize, n: usize) {
    if n > 0 {
        core::ptr::copy_nonoverlapping(from as *const u8, to as *mut u8, n);
    }
}

/// One item of a list as `llist_assign` copies it: the bytes of the node's item.
pub(crate) unsafe fn llist_item_bytes(node: LlistNode) -> Vec<u8> {
    let n = node.data_size() as i32;
    if n <= 0 {
        return Vec::new();
    }
    core::slice::from_raw_parts(node.data() as u32 as *const u8, n as usize).to_vec()
}

/// The game window's procedure.
///
/// `WM_ACTIVATE` and `WM_ACTIVATEAPP`: `main_window_activate`. `WM_PAINT`: `main_window_paint`. `WM_CLOSE`: the "Exit
/// Game" box. `WM_KEYDOWN`: the key code is kept and Page Up, Page Down, End, Home, Up and Down press the current
/// screen's scrollbar key 3, 2, 4, 5, 1 and 0 (held 1); Left and Right nothing. `WM_CHAR`: the character is kept.
/// `WM_MOUSEMOVE`: while no scroll key holds the mouse, the position is kept and the cursor of the current mode is set
/// again. The left and right buttons: their state and the pending click (`store_window_input`). `WM_MOUSEWHEEL`: while
/// no scroll key holds the mouse, the wheel delta in notches (÷ 120, truncated) presses scrollbar key 1 (up) for a
/// positive count or 0 with the count's size; returns 1. The handled messages return 0; the others go to
/// `DefWindowProcA`.
/// Original: `main_window_proc` (0x68d630, main.cpp, stdcall, ret 0x10).
pub(crate) unsafe extern "stdcall" fn main_window_proc(hwnd: usize, msg: u32, wparam: u32, lparam: u32) -> i32 {
    use main_window::*;
    hotkeys::window_message(msg, wparam, lparam);
    match msg {
        WM_ACTIVATE | WM_ACTIVATEAPP => main_window_activate(hwnd, msg, wparam),
        WM_PAINT => main_window_paint(),
        WM_CLOSE => main_window_close_box(),
        WM_KEYDOWN => {
            store_window_input(msg, wparam, lparam);
            let key = match wparam {
                0x21 => Some(3), // Page Up
                // (slot 0, the screen of the window: a message can come while the current slot is another or none)
                0x22 if hotkeys::instant_result(read_usize(G_SCREEN_MANAGER + screen_manager::DISPLAY)).is_some() => None,
                0x22 => Some(2), // Page Down
                0x23 => Some(4), // End
                0x24 => Some(5), // Home
                0x26 => Some(1), // Up
                0x28 => Some(0), // Down
                _ => None,
            };
            if let Some(k) = key {
                covered!("sx13_4 scroll key");
                screen_manager_press_scrollbar_key(G_SCREEN_MANAGER, k, 1);
            }
        }
        WM_MOUSEWHEEL => {
            if read_u32(DISPLAY_SCROLL_KEY_HELD) == 0 {
                let notches = ((wparam >> 16) as i16 as i32 / 120) as i16;
                let up = notches > 0;
                let count = if up { notches as i32 } else { -(notches as i32) };
                screen_manager_press_scrollbar_key(G_SCREEN_MANAGER, up as u32, count as u32); // sx13_4: up for a positive delta
                super::ai_coach::coach_wheel(notches as i32);
            }
            return 1;
        }
        _ => {
            if !store_window_input(msg, wparam, lparam) {
                let def: unsafe extern "system" fn(usize, u32, u32, u32) -> i32 = core::mem::transmute(read_usize(IAT_DEF_WINDOW_PROC));
                return def(hwnd, msg, wparam, lparam);
            }
            if msg == WM_MOUSEMOVE && read_u32(DISPLAY_SCROLL_KEY_HELD) == 0 {
                main_window_call(FN_REAPPLY_CURSOR_MODE);
            }
        }
    }
    0
}

/// Starts the game again: the game is cleaned up, the single instance mutex closed, the program run again with its
/// own command line (`WinExec`, `SW_SHOWDEFAULT`) and this copy ends (`exit(0)`).
/// Original: `restart_game` (0x68dbc0, main.cpp, cdecl).
pub(crate) unsafe extern "C" fn restart_game() {
    use main_window::*;
    exe::game_fatal_cleanup();
    let close: unsafe extern "system" fn(usize) -> i32 = core::mem::transmute(read_usize(IAT_CLOSE_HANDLE));
    close(read_usize(G_SINGLE_INSTANCE_MUTEX));
    let command_line: unsafe extern "system" fn() -> usize = core::mem::transmute(read_usize(IAT_GET_COMMAND_LINE));
    let win_exec: unsafe extern "system" fn(usize, u32) -> u32 = core::mem::transmute(read_usize(IAT_WIN_EXEC));
    win_exec(command_line(), 10);
    exe::crt_exit(0);
}

/// Comparer for `main_window_proc`: the keyboard and mouse messages side by side over the input globals the copy
/// writes (`store_window_input`; for `WM_KEYDOWN` only the key code, the scrollbar key moves the mouse globals);
/// painting, activation, the close box, the wheel and `DefWindowProcA` only the original (they draw, change the display
/// or open a box).
pub(crate) unsafe extern "stdcall" fn compare_main_window_proc(hwnd: usize, msg: u32, wparam: u32, lparam: u32) -> i32 {
    use main_window::*;
    let o = original_fn::<unsafe extern "stdcall" fn(usize, u32, u32, u32) -> i32>(IDX_MAIN_WINDOW_PROC);
    let regions: &[(usize, usize)] = match msg {
        WM_KEYDOWN => &[(DISPLAY_KEY_CODE, 4)],
        WM_CHAR | WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_RBUTTONDOWN | WM_RBUTTONUP => &[(G_LEFT_CLICK_PENDING, 4),
            (DISPLAY_MOUSE_Y, 4), (G_RIGHT_CLICK_PENDING, 4), (DISPLAY_MOUSE_X, 4), (G_LAST_CHAR_CODE, 1),
            (G_MOUSE_LEFT_BUTTON_DOWN, 4), (DISPLAY_RIGHT_BUTTON, 4)],
        _ => return o(hwnd, msg, wparam, lparam),
    };
    let (r, _, equal, mo, mr) = crate::comparison::side_by_side_light(regions, || o(hwnd, msg, wparam, lparam),
        || store_window_input(msg, wparam, lparam) as i32);
    SCOREBOARD.record(equal && r == 0, || format!("main_window_proc(msg {:#x}, wparam {:#x}, lparam {:#x}) returned {}: differences in {:?}",
        msg, wparam, lparam, r, first_differences(&mo, &mr)));
    r
}

/// Comparer for `restart_game`: only the original (the process ends).
pub(crate) unsafe extern "C" fn compare_restart_game() {
    original_fn::<unsafe extern "C" fn()>(IDX_RESTART_GAME)()
}

/// An exe routine with no argument and an int result (cdecl).
pub(crate) unsafe fn main_window_call(f: usize) -> u32 {
    let g: unsafe extern "C" fn() -> u32 = core::mem::transmute(f);
    g()
}

/// Writes the input globals of a keyboard or mouse message as the window procedure does, before any of its calls:
/// `WM_KEYDOWN` the key code, `WM_CHAR` the character; while no scroll key holds the mouse
/// (`DISPLAY_SCROLL_KEY_HELD` = 0), `WM_MOUSEMOVE` the position (x the low word, y the high word) and the buttons their
/// state (a press also marks the click pending). Returns false for the other messages (nothing written).
pub(crate) unsafe fn store_window_input(msg: u32, wparam: u32, lparam: u32) -> bool {
    use main_window::*;
    let free = read_u32(DISPLAY_SCROLL_KEY_HELD) == 0;
    match msg {
        WM_KEYDOWN => write_u32(DISPLAY_KEY_CODE, wparam),
        WM_CHAR => write_u8(G_LAST_CHAR_CODE, wparam as u8), // sx13_4: the character code
        WM_MOUSEMOVE if free => {
            write_u32(DISPLAY_MOUSE_X, lparam & 0xffff); // sx13_4: x from the low word
            write_u32(DISPLAY_MOUSE_Y, lparam >> 16);
        }
        WM_LBUTTONDOWN if free => {
            write_u32(G_MOUSE_LEFT_BUTTON_DOWN, 1);
            write_u32(G_LEFT_CLICK_PENDING, 1);
        }
        WM_LBUTTONUP if free => write_u32(G_MOUSE_LEFT_BUTTON_DOWN, 0),
        WM_RBUTTONDOWN if free => {
            write_u32(DISPLAY_RIGHT_BUTTON, 1);
            write_u32(G_RIGHT_CLICK_PENDING, 1);
        }
        WM_RBUTTONUP if free => write_u32(DISPLAY_RIGHT_BUTTON, 0),
        WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_RBUTTONDOWN | WM_RBUTTONUP => {}
        _ => return false,
    }
    true
}

/// `WM_PAINT`: between `BeginPaint` and `EndPaint` of the game window (the global handle, not the message's), the
/// whole screen is redrawn.
pub(crate) unsafe fn main_window_paint() {
    use main_window::*;
    let mut paint = [0u8; 0x40]; // PAINTSTRUCT
    let begin: unsafe extern "system" fn(usize, *mut u8) -> usize = core::mem::transmute(read_usize(IAT_BEGIN_PAINT));
    let end: unsafe extern "system" fn(usize, *mut u8) -> u32 = core::mem::transmute(read_usize(IAT_END_PAINT));
    begin(read_usize(G_MAIN_WINDOW), paint.as_mut_ptr());
    main_window_redraw();
    end(read_usize(G_MAIN_WINDOW), paint.as_mut_ptr());
}

/// `WM_ACTIVATE` (active when the low word of wparam is not `WA_INACTIVE`) and `WM_ACTIVATEAPP` (wparam).
///
/// Deactivated in full screen with the display ready: the display mode goes back to the registry's
/// (`ChangeDisplaySettingsA(0, 0)`), a shared empty routine runs and the game window is minimised (`CloseWindow`).
/// Activated: while the game runs, the lost surfaces are restored and the whole screen is redrawn; then in full screen
/// with the display ready, the full screen mode (16 bits, the width and height the exe's code holds) is set again and
/// the window shown (`SW_SHOW`).
/// Defect of the original: only `dmSize`, `dmFields`, `dmBitsPerPel`, `dmPelsWidth` and `dmPelsHeight` of the
/// DEVMODE are set; `dmDriverExtra` and the rest are stack garbage (here zero).
pub(crate) unsafe fn main_window_activate(hwnd: usize, msg: u32, wparam: u32) {
    use main_window::*;
    let active = if msg == WM_ACTIVATE { (wparam as u16 != 0) as u32 } else { wparam };
    let change: unsafe extern "system" fn(*mut u8, u32) -> i32 = core::mem::transmute(read_usize(IAT_CHANGE_DISPLAY_SETTINGS));
    let full_screen_ready = || main_window_call(FN_GRAPHICS_IS_FULL_SCREEN) != 0 && read_u32(G_DISPLAY_NOT_READY) == 0;
    if active == 0 {
        if full_screen_ready() {
            change(core::ptr::null_mut(), 0);
            exe::shared_noop_ret0_5a8f60();
            let close: unsafe extern "system" fn(usize) -> i32 = core::mem::transmute(read_usize(IAT_CLOSE_WINDOW));
            close(read_usize(G_MAIN_WINDOW));
        }
        return;
    }
    if read_u32(G_GAME_RUNNING) != 0 {
        main_window_call(FN_GRAPHICS_RESTORE_LOST_SURFACES);
        main_window_redraw();
    }
    if full_screen_ready() {
        let mut mode = [0u8; 0x9c]; // DEVMODEA
        mode[0x24..0x26].copy_from_slice(&0x9cu16.to_le_bytes()); // dmSize
        mode[0x28..0x2c].copy_from_slice(&0x1c_0000u32.to_le_bytes()); // dmFields: bits per pixel, width, height
        mode[0x68..0x6c].copy_from_slice(&16u32.to_le_bytes()); // dmBitsPerPel
        mode[0x6c..0x70].copy_from_slice(&read_u32(RESTORE_WIDTH_IMMEDIATE).to_le_bytes());
        mode[0x70..0x74].copy_from_slice(&read_u32(RESTORE_HEIGHT_IMMEDIATE).to_le_bytes());
        change(mode.as_mut_ptr(), 0);
        let show: unsafe extern "system" fn(usize, i32) -> i32 = core::mem::transmute(read_usize(IAT_SHOW_WINDOW));
        show(hwnd, 5);
    }
}

/// `WM_CLOSE`: the window is not closed; a box titled "Exit" says "Please use the 'Exit Game' option on the menubar"
/// (both texts through the language table).
pub(crate) unsafe fn main_window_close_box() {
    let fmt = news_text_format();
    let mut text = [0u8; 0xc8];
    let mut title = [0u8; 0x110];
    fmt(text.as_mut_ptr() as usize, 0x9f186c); // "Please use the 'Exit Game' option on the menubar"
    fmt(title.as_mut_ptr() as usize, 0x9f1864); // "Exit"
    exe::gui_show_message_box(title.as_ptr() as usize, text.as_ptr() as usize, 0);
}

/// Redraws the whole current screen: the screen manager's slot word cleared around `Display::draw_screen(-1, -1, -1,
/// -1)` of the records display, then both mouse buttons released.
pub(crate) unsafe fn main_window_redraw() {
    let slot = read_u16(G_SCREEN_MANAGER_CURRENT_SLOT);
    write_u16(G_SCREEN_MANAGER_CURRENT_SLOT, 0);
    exe::display_draw_screen(read_usize(G_SCREEN_RECORDS_DISPLAY), u32::MAX, u32::MAX, u32::MAX, u32::MAX);
    write_u16(G_SCREEN_MANAGER_CURRENT_SLOT, slot);
    write_u32(G_MOUSE_LEFT_BUTTON_DOWN, 0);
    write_u32(DISPLAY_RIGHT_BUTTON, 0);
}

/// A list node holding a copy of `size` bytes from `src`: the links (+6 next, +0xa previous) cleared, the copy in a
/// buffer of its own (`operator new` of the size, the size read as a signed word) at +0 and the size at +4. Returns
/// the node.
/// Original: `LLIST_NODE::LLIST_NODE` (0x68cfc0, main.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn llist_node_construct(node: usize, src: usize, size: u32) -> usize {
    let n = size as u16 as i16 as i32;
    write_u32(node + 0xa, 0);
    write_u32(node + 6, 0);
    let buffer = exe::crt_operator_new(n as u32);
    write_u16(node + 4, size as u16);
    write_usize(node, buffer);
    core::ptr::copy(src as *const u8, buffer as *mut u8, n as u32 as usize);
    node
}

/// Adds a node with a copy of `size` bytes from `src` at the end of the list (+0 count, +2 head, +6 tail): a new
/// 0xe-byte node (`llist_node_construct`), linked after the tail (its previous link to the old tail); the count grows
/// and the tail moves. Returns the node's buffer, or 0 when the node could not be made (nothing else changes, except
/// the head or the old tail's next link, which get the 0 as in the original).
/// Original: `LLIST::add_tail` (0x68d0d0, main.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn llist_add_tail(list: usize, src: usize, size: u32) -> usize {
    let make = || {
        let n = exe::crt_operator_new(0xe);
        if n != 0 { llist_node_construct(n, src, size) } else { 0 }
    };
    let node = if read_u16(list) == 0 {
        let node = make();
        write_usize(list + 2, node);
        if node == 0 {
            return 0;
        }
        node
    } else {
        let tail = read_usize(list + 6);
        let node = make();
        write_usize(tail + 6, node);
        if node == 0 {
            return 0;
        }
        write_usize(node + 0xa, tail);
        node
    };
    write_u16(list, read_u16(list).wrapping_add(1));
    write_usize(list + 6, node);
    read_usize(node)
}
