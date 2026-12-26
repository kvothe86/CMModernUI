use super::*;

/// Rule: a dotted quad text becomes an IPv4 socket address (family AF_INET, port 0).
///
/// `fill_ipv4_sockaddr(out, text, 0)`; the last 8 bytes of `out` are not touched. Defect of the original: a text
/// with fewer than four numbers leaves stack residue in the missing address bytes (the first one is the low byte of
/// the text's own pointer); the copy writes 0.
/// Original: `parse_ipv4_address` (0x8ae0d0, tcpip.cpp, thiscall with `this` unused, ret 8).
pub(crate) unsafe extern "thiscall" fn tcpip_parse_ipv4_address(_this: usize, out: usize, text: usize) {
    covered!("tel47_1 address parsed");
    fill_ipv4_sockaddr(out, text, 0);
}

/// Rule: the four address bytes of an IPv4 socket address are written as a dotted quad text.
///
/// `sprintf(out, "%d.%d.%d.%d", the bytes at +4..+7)`.
/// Original: `format_ipv4_address` (0x8ae140, tcpip.cpp, thiscall with `this` unused, ret 8).
pub(crate) unsafe extern "thiscall" fn tcpip_format_ipv4_address(_this: usize, address: usize, out: usize) {
    covered!("tel47_1 address formatted");
    let sprintf: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_CRT_SPRINTF);
    sprintf(out, IPV4_FORMAT, read_u8(address + 4) as u32, read_u8(address + 5) as u32, read_u8(address + 6) as u32,
        read_u8(address + 7) as u32); // tel47_1: the four bytes
}

/// Rule: a TcpIp object starts with Winsock not started, every listen and broadcast socket closed and a connection
/// table of the given length with every slot free.
///
/// `tcpip_object::CONNECTION_COUNT` = `count` (a short), `WINSOCK_STARTED` = 0, the 20 broadcast and 20 listen
/// sockets −1, the table = `operator new(count × 4)` (`TCPIP_CONNECTIONS`), each slot −1. Returns `this`. Defect of the
/// original: when the allocation fails it shows the "tcpip.cpp 124" box (left button let go) and then still fills the
/// null table (a crash).
/// Original: `TcpIp::TcpIp` (0x8ae180, tcpip.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn tcpip_construct(this: usize, count: u32) -> usize {
    use tcpip_object as t;
    covered!("tel47_1 TcpIp built");
    write_i16(this + t::CONNECTION_COUNT, count as i16);
    write_u32(this + t::WINSOCK_STARTED, 0);
    for k in 0..t::SOCKET_SLOTS {
        write_u32(this + t::LISTEN_SOCKETS + 4 * k, INVALID_SOCKET);
        write_u32(this + t::BROADCAST_SOCKETS + 4 * k, INVALID_SOCKET);
    }
    let n = read_i16(this + t::CONNECTION_COUNT) as i32;
    let table = exe::crt_operator_new((n << 2) as u32);
    write_usize(this + TCPIP_CONNECTIONS, table);
    if table == 0 {
        tel26_error_box(TCPIP_CPP, 0x7c);
    }
    for k in 0..n.max(0) as usize {
        write_u32(table + 4 * k, INVALID_SOCKET);
    }
    this
}

/// Rule: Winsock is started once (version 1.1) and TCP/IP is reported working when a loopback connection works.
///
/// Not started: WSAStartup(1.1, `WSA_DATA`); an error returns 0, otherwise `WINSOCK_STARTED` = 1. Then, started or
/// not, `TcpIp::test_loopback_connection` decides (1 or 0).
/// Original: `TcpIp::start_winsock` (0x8ae260, tcpip.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn tcpip_start_winsock(this: usize) -> u32 {
    covered!("tel47_1 Winsock started");
    if read_u32(this + tcpip_object::WINSOCK_STARTED) == 0 {
        if ws_wsa_startup(WINSOCK_VERSION_1_1, this + tcpip_object::WSA_DATA) != 0 {
            return 0;
        }
        write_u32(this + tcpip_object::WINSOCK_STARTED, 1);
    }
    let test: unsafe extern "thiscall" fn(usize) -> u32 = tcpip_fn(FN_TCPIP_TEST_LOOPBACK_CONNECTION);
    (test(this) != 0) as u32
}

/// Rule: every socket of the object is closed and Winsock shut down when this object started it.
///
/// Each connection slot (`tcpip_close_slot`, the table length re-read each turn), the 20 listen sockets, the 20
/// broadcast sockets (open ones closed and marked −1); `WINSOCK_STARTED`: WSACleanup and the flag 0.
/// Original: `TcpIp::close_all_sockets` (0x8ae2a0, tcpip.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn tcpip_close_all_sockets(this: usize) {
    use tcpip_object as t;
    covered!("tel47_1 every socket closed");
    let mut k = 0i16;
    while k < read_i16(this + t::CONNECTION_COUNT) {
        tcpip_close_slot(this, k);
        k += 1;
    }
    for k in 0..t::SOCKET_SLOTS {
        tcpip_close_socket_at(this + t::LISTEN_SOCKETS + 4 * k);
    }
    for k in 0..t::SOCKET_SLOTS {
        tcpip_close_socket_at(this + t::BROADCAST_SOCKETS + 4 * k);
    }
    if read_u32(this + t::WINSOCK_STARTED) != 0 {
        ws_wsa_cleanup();
        write_u32(this + t::WINSOCK_STARTED, 0);
    }
}

/// Rule: one connection slot's socket is closed and the slot freed.
///
/// `tcpip_close_slot(slot)` (a short; nothing without a connection table or with the slot already free).
/// Original: `TcpIp::close_connection` (0x8ae340, tcpip.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn tcpip_close_connection(this: usize, slot: u32) {
    covered!("tel47_1 connection closed");
    tcpip_close_slot(this, slot as i16);
}

/// Rule: the twenty UDP broadcast sockets are closed.
///
/// Each open one of `tcpip_object::BROADCAST_SOCKETS` closed and marked −1.
/// Original: `TcpIp::close_broadcast_sockets` (0x8aec60, tcpip.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn tcpip_close_broadcast_sockets(this: usize) {
    covered!("tel47_1 broadcast sockets closed");
    for k in 0..tcpip_object::SOCKET_SLOTS {
        tcpip_close_socket_at(this + tcpip_object::BROADCAST_SOCKETS + 4 * k);
    }
}

/// Rule: an address is accepted only when a reverse name look-up finds its host.
///
/// `gethostbyaddr(address + 4, 4, AF_INET)` not null: 1, else 0.
/// Original: `TcpIp::can_resolve_address` (0x8aee00, tcpip.cpp, thiscall with `this` unused, ret 4).
pub(crate) unsafe extern "thiscall" fn tcpip_can_resolve_address(_this: usize, address: usize) -> u32 {
    covered!("tel47_1 address resolved");
    (ws_gethostbyaddr(address + 4, 4, AF_INET as u32) != 0) as u32
}

/// Rule: TCP/IP works when a socket listening on 127.0.0.1, port 6667, accepts a connection from a second socket.
///
/// Winsock not started: 0. The server socket (stream): `SO_REUSEADDR` with an option of 1, non-blocking (`FIONBIO`),
/// `SO_LINGER` off; any failure closes it and returns 0; then `tcpip_tune_stream_socket`. Bound to 127.0.0.1:6667
/// (`fill_ipv4_sockaddr` of "127.0.0.1" and `NETWORK_PORT`) and listening with the connection table length as the
/// backlog (a failure closes it, 0). The client socket (stream; invalid: the server closed, 0): `SO_REUSEADDR` with
/// the option (15000 now), then `connect` to the same address. Both closed; 1 when the client connected, else 0.
/// Original: `TcpIp::test_loopback_connection` (0x8af290, tcpip.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn tcpip_test_loopback_connection(this: usize) -> u32 {
    if read_u32(this + tcpip_object::WINSOCK_STARTED) == 0 {
        return 0;
    }
    let server = ws_socket(AF_INET as u32, SOCK_STREAM, 0);
    if server == INVALID_SOCKET {
        return 0;
    }
    covered!("tel47_1 loopback test");
    let mut option = 1u32;
    let mut non_blocking = 1u32;
    let linger = [0u16; 2];
    if ws_setsockopt(server, SO_REUSEADDR, &mut option as *mut u32 as usize) == -1
        || ws_ioctlsocket(server, FIONBIO, &mut non_blocking) == -1
        || ws_setsockopt(server, SO_LINGER, linger.as_ptr() as usize) == -1
    {
        ws_closesocket(server);
        return 0;
    }
    tcpip_tune_stream_socket(server, &mut option);
    let mut address = [0u8; 16];
    let a = address.as_mut_ptr() as usize;
    fill_ipv4_sockaddr(a, LOOPBACK_ADDRESS, NETWORK_PORT);
    if ws_bind(server, a, 16) == -1 || ws_listen(server, read_i16(this + tcpip_object::CONNECTION_COUNT) as i32) == -1 {
        ws_closesocket(server);
        return 0;
    }
    let client = ws_socket(AF_INET as u32, SOCK_STREAM, 0);
    if client == INVALID_SOCKET {
        ws_closesocket(server);
        return 0;
    }
    let connected = ws_setsockopt(client, SO_REUSEADDR, &mut option as *mut u32 as usize) != -1 && {
        fill_ipv4_sockaddr(a, LOOPBACK_ADDRESS, NETWORK_PORT);
        ws_connect(client, a, 16) != -1 // tel47_1: the loopback connection made
    };
    ws_closesocket(server);
    ws_closesocket(client);
    connected as u32
}

/// Comparer for `tcpip_parse_ipv4_address`: side by side. The copy fills a local copy of `out`; family, port and the
/// address bytes sscanf read must match (the others are the original's stack residue).
pub(crate) unsafe extern "thiscall" fn compare_tcpip_parse_ipv4_address(this: usize, out: usize, text: usize) {
    let mut copy = [0u8; 16];
    core::ptr::copy(out as *const u8, copy.as_mut_ptr(), 16);
    let fields = fill_ipv4_sockaddr(copy.as_mut_ptr() as usize, text, 0);
    original_fn::<unsafe extern "thiscall" fn(usize, usize, usize)>(IDX_TCPIP_PARSE_IPV4_ADDRESS)(this, out, text);
    let n = 4 + fields.clamp(0, 4) as usize;
    let original = core::slice::from_raw_parts(out as *const u8, 16);
    SCOREBOARD.record(original[..n] == copy[..n], || format!("parse_ipv4_address({:?}): original {:02x?}, copy {:02x?}",
        String::from_utf8_lossy(&c_string_bytes(text)), original, copy));
}

/// Comparer for `tcpip_format_ipv4_address`: side by side, the copy into a local text.
pub(crate) unsafe extern "thiscall" fn compare_tcpip_format_ipv4_address(this: usize, address: usize, out: usize) {
    let mut copy = [0u8; 32];
    tcpip_format_ipv4_address(this, address, copy.as_mut_ptr() as usize);
    original_fn::<unsafe extern "thiscall" fn(usize, usize, usize)>(IDX_TCPIP_FORMAT_IPV4_ADDRESS)(this, address, out);
    let (o, c) = (c_string_bytes(out), c_string_bytes(copy.as_ptr() as usize));
    SCOREBOARD.record(o == c, || format!("format_ipv4_address({:02x?}): original {:?}, copy {:?}",
        core::slice::from_raw_parts((address + 4) as *const u8, 4), String::from_utf8_lossy(&o), String::from_utf8_lossy(&c)));
}

/// Comparer for `tcpip_construct`.
pub(crate) unsafe extern "thiscall" fn compare_tcpip_construct(this: usize, count: u32) -> usize {
    use tcpip_object as t;
    let r = original_fn::<unsafe extern "thiscall" fn(usize, u32) -> usize>(IDX_TCPIP_CONSTRUCT)(this, count);
    let n = read_i16(this + t::CONNECTION_COUNT);
    let table = read_usize(this + TCPIP_CONNECTIONS);
    SCOREBOARD.record(r == this && n == count as i16 && read_u32(this + t::WINSOCK_STARTED) == 0
        && tcpip_all_closed(this + t::BROADCAST_SOCKETS, 2 * t::SOCKET_SLOTS) && table != 0 && tcpip_all_closed(table, n.max(0) as usize),
        || format!("TcpIp::TcpIp({}): returned {:#x}, length {}, started {}, table {:#x}", count as i16, r, n,
            read_u32(this + t::WINSOCK_STARTED), table));
    r
}

/// Comparer for `tcpip_start_winsock`.
pub(crate) unsafe extern "thiscall" fn compare_tcpip_start_winsock(this: usize) -> u32 {
    original_fn::<unsafe extern "thiscall" fn(usize) -> u32>(IDX_TCPIP_START_WINSOCK)(this)
}

/// Comparer for `tcpip_close_all_sockets`.
pub(crate) unsafe extern "thiscall" fn compare_tcpip_close_all_sockets(this: usize) {
    use tcpip_object as t;
    original_fn::<unsafe extern "thiscall" fn(usize)>(IDX_TCPIP_CLOSE_ALL_SOCKETS)(this);
    let table = read_usize(this + TCPIP_CONNECTIONS);
    let n = read_i16(this + t::CONNECTION_COUNT).max(0) as usize;
    SCOREBOARD.record((table == 0 || tcpip_all_closed(table, n)) && tcpip_all_closed(this + t::BROADCAST_SOCKETS, 2 * t::SOCKET_SLOTS)
        && read_u32(this + t::WINSOCK_STARTED) == 0,
        || format!("TcpIp::close_all_sockets: started {}, table {:#x}", read_u32(this + t::WINSOCK_STARTED), table));
}

/// Comparer for `tcpip_close_connection`.
pub(crate) unsafe extern "thiscall" fn compare_tcpip_close_connection(this: usize, slot: u32) {
    original_fn::<unsafe extern "thiscall" fn(usize, u32)>(IDX_TCPIP_CLOSE_CONNECTION)(this, slot);
    let table = read_usize(this + TCPIP_CONNECTIONS);
    SCOREBOARD.record(table == 0 || read_u32(tcpip_connection_at(this, slot as i16)) == INVALID_SOCKET,
        || format!("TcpIp::close_connection({}): slot left {:#x}", slot as i16, read_u32(tcpip_connection_at(this, slot as i16))));
}

/// Comparer for `tcpip_close_broadcast_sockets`.
pub(crate) unsafe extern "thiscall" fn compare_tcpip_close_broadcast_sockets(this: usize) {
    original_fn::<unsafe extern "thiscall" fn(usize)>(IDX_TCPIP_CLOSE_BROADCAST_SOCKETS)(this);
    SCOREBOARD.record(tcpip_all_closed(this + tcpip_object::BROADCAST_SOCKETS, tcpip_object::SOCKET_SLOTS),
        || format!("TcpIp::close_broadcast_sockets: {:x?}", core::slice::from_raw_parts((this + tcpip_object::BROADCAST_SOCKETS) as *const u32, 20)));
}

/// Comparer for `tcpip_can_resolve_address`.
pub(crate) unsafe extern "thiscall" fn compare_tcpip_can_resolve_address(this: usize, address: usize) -> u32 {
    original_fn::<unsafe extern "thiscall" fn(usize, usize) -> u32>(IDX_TCPIP_CAN_RESOLVE_ADDRESS)(this, address)
}

/// Comparer for `tcpip_test_loopback_connection`.
pub(crate) unsafe extern "thiscall" fn compare_tcpip_test_loopback_connection(this: usize) -> u32 {
    original_fn::<unsafe extern "thiscall" fn(usize) -> u32>(IDX_TCPIP_TEST_LOOPBACK_CONNECTION)(this)
}

/// Rule: the game listens for connections on every local adapter at the given port; true when at least one listen
/// socket opens.
///
/// No connection table, or Winsock not started (`tcpip_ensure_winsock`): 0. The 20 listen sockets closed; the
/// adapters scanned into a local table of 20 (`TcpIp::scan_adapter_addresses`); each adapter k gets its listen
/// socket in slot k (`tcpip_open_listen_socket`; the option of 1 becomes 15000 after the first socket tuned and stays
/// so). Defect of the original: more than 20 adapters overflow the local table and the listen socket array.
/// Original: `TcpIp::open_listen_sockets` (0x8ae370, tcpip.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn tcpip_open_listen_sockets(this: usize, port: u32) -> u32 {
    if read_usize(this + TCPIP_CONNECTIONS) == 0 || !tcpip_ensure_winsock(this) {
        return 0;
    }
    covered!("tel47_2 listen sockets opened");
    for k in 0..tcpip_object::SOCKET_SLOTS {
        tcpip_close_socket_at(this + tcpip_object::LISTEN_SOCKETS + 4 * k);
    }
    let mut adapters = [0u8; 20 * tcpip_object::ADAPTER_SIZE];
    let mut count = 0i16;
    let scan: unsafe extern "thiscall" fn(usize, usize, *mut i16) = tcpip_fn(FN_TCPIP_SCAN_ADAPTER_ADDRESSES);
    scan(this, adapters.as_mut_ptr() as usize, &mut count);
    let mut option = 1u32;
    let mut opened = 0;
    let mut k = 0i16;
    while k < count {
        let at = this + tcpip_object::LISTEN_SOCKETS + 4 * k as usize;
        let adapter = adapters.as_ptr() as usize + k as usize * tcpip_object::ADAPTER_SIZE;
        if tcpip_open_listen_socket(this, at, adapter, port, &mut option) {
            opened = 1;
        }
        k += 1;
    }
    opened
}

/// Rule: a connection to a host takes the first free connection slot; returns the slot, or −1 when there is none or
/// the connection fails.
///
/// No connection table, Winsock not started (`tcpip_ensure_winsock`) or no free slot: −1. A stream socket into the
/// slot (invalid: −1). `SO_REUSEADDR` with an option of 1; a failure frees the slot, −1. `connect` (blocking) to the
/// address of `address` (+4) at `port`; a failure frees the slot, −1. Then non-blocking, `SO_LINGER` off and
/// `tcpip_tune_stream_socket`. Defects of the original: the `SO_REUSEADDR` failure frees the slot without closing the
/// socket; the `connect` failure calls `closesocket` on the slot number instead of the socket (the socket leaks); the
/// last 8 bytes of the sockaddr_in are stack residue (the copy sends zeros).
/// Original: `TcpIp::connect_to_host` (0x8ae640, tcpip.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn tcpip_connect_to_host(this: usize, port: u32, address: usize) -> u16 {
    if read_usize(this + TCPIP_CONNECTIONS) == 0 || !tcpip_ensure_winsock(this) {
        return 0xffff;
    }
    let count = read_i16(this + tcpip_object::CONNECTION_COUNT);
    let Some(slot) = (0..count).find(|&k| read_u32(tcpip_connection_at(this, k)) == INVALID_SOCKET) else {
        return 0xffff;
    };
    covered!("tel47_2 connect to a host");
    let at = tcpip_connection_at(this, slot);
    let s = ws_socket(AF_INET as u32, SOCK_STREAM, 0);
    write_u32(at, s);
    if s == INVALID_SOCKET {
        return 0xffff;
    }
    let mut option = 1u32;
    if ws_setsockopt(s, SO_REUSEADDR, &mut option as *mut u32 as usize) == -1 {
        write_u32(at, INVALID_SOCKET);
        return 0xffff;
    }
    let mut host = [0u8; 16];
    host[..2].copy_from_slice(&AF_INET.to_le_bytes());
    host[2..4].copy_from_slice(&(port as u16).to_be_bytes());
    host[4..8].copy_from_slice(&read_u32(address + 4).to_le_bytes());
    crate::net_play::connecting(s, [host[4], host[5], host[6], host[7]]);
    if ws_connect(s, host.as_ptr() as usize, 16) == -1 {
        ws_closesocket(slot as u32);
        write_u32(at, INVALID_SOCKET);
        return 0xffff;
    }
    let mut non_blocking = 1u32;
    let linger = [0u16; 2];
    ws_ioctlsocket(s, FIONBIO, &mut non_blocking);
    ws_setsockopt(s, SO_LINGER, linger.as_ptr() as usize);
    tcpip_tune_stream_socket(s, &mut option);
    slot as u16
}

/// Rule: a connection waiting on a listen socket is accepted into a free connection slot; returns the slot or −1.
///
/// No connection table: −1. For each open listen socket (20) whose `accept` gives a socket: the free slot is sought
/// from 0 while none is held yet; when the search stopped before the end of the table the socket goes to the held
/// slot, which is returned; otherwise the socket is closed and the next listen socket tried. Defects of the original:
/// a free slot that is the last of the table is found but the connection is closed; once found that way the slot stays
/// held, and the next accepted connection takes it with no search. None: −1.
/// Original: `TcpIp::accept_connection` (0x8ae840, tcpip.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn tcpip_accept_connection(this: usize) -> u16 {
    if read_usize(this + TCPIP_CONNECTIONS) == 0 {
        return 0xffff;
    }
    let mut free = -1i16;
    for k in 0..tcpip_object::SOCKET_SLOTS {
        let listen = read_u32(this + tcpip_object::LISTEN_SOCKETS + 4 * k);
        if listen == INVALID_SOCKET {
            continue;
        }
        let s = ws_accept(listen);
        if s == INVALID_SOCKET {
            continue;
        }
        let count = read_i16(this + tcpip_object::CONNECTION_COUNT);
        let mut j = 0i16;
        while j < count && free == -1 {
            if read_u32(tcpip_connection_at(this, j)) == INVALID_SOCKET {
                free = j;
            }
            j += 1;
        }
        if j < count { // tel47_2: a free slot found
            covered!("tel47_2 connection accepted");
            write_u32(tcpip_connection_at(this, free), s);
            crate::net_play::accepted(s);
            return free as u16;
        }
        ws_closesocket(s);
    }
    0xffff
}

/// Rule: data goes out on one connection; the send is retried while the socket would block, any other error closes
/// the connection.
///
/// No connection table: −2. The slot free, no data or a length of 0 or less: −1. `send`: anything but −1 is returned
/// (a partial count too: the rest is not sent). −1 with `WSAEWOULDBLOCK`: sent again from the start; another error:
/// the slot closed (`tcpip_close_slot`), −2. (The original keeps a sent count for the retries, but only adds to it on
/// a path that never runs.)
/// Original: `TcpIp::send_to_connection` (0x8ae8d0, tcpip.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn tcpip_send_to_connection(this: usize, slot: u32, data: usize, length: i32) -> i32 {
    let slot = slot as i16;
    if read_usize(this + TCPIP_CONNECTIONS) == 0 {
        return -2;
    }
    if read_u32(tcpip_connection_at(this, slot)) == INVALID_SOCKET || data == 0 || length <= 0 {
        return -1;
    }
    covered!("tel47_2 data sent");
    let whole = crate::net_play::send_all(read_u32(tcpip_connection_at(this, slot)), core::slice::from_raw_parts(data as *const u8, length as usize));
    if let Some(sent) = whole {
        if !sent {
            tcpip_close_slot(this, slot);
        }
        return if sent { length } else { -2 };
    }
    let start = std::time::Instant::now();
    loop {
        let r = ws_send(read_u32(tcpip_connection_at(this, slot)), data, length);
        if r != -1 {
            return r;
        }
        // (a minute without taking anything: he is gone, his manager goes on holiday and he can join again)
        if ws_wsa_get_last_error() != WSAEWOULDBLOCK || start.elapsed().as_secs() >= 60 {
            tcpip_close_slot(this, slot);
            return -2;
        }
    }
}

/// Rule: data waiting on one connection is read; none waiting gives 0, an error or a disconnection closes it.
///
/// No connection table: −2. The slot free, no buffer or a length of 0 or less: −1. `recv`: −1 with
/// `WSAEWOULDBLOCK`: 0; −1 otherwise or 0 (closed by the other side): the slot closed, −2; else the count.
/// Original: `TcpIp::receive_from_connection` (0x8ae9c0, tcpip.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn tcpip_receive_from_connection(this: usize, slot: u32, buffer: usize, length: i32) -> i32 {
    let slot = slot as i16;
    if read_usize(this + TCPIP_CONNECTIONS) == 0 {
        return -2;
    }
    let s = read_u32(tcpip_connection_at(this, slot));
    if s == INVALID_SOCKET || buffer == 0 || length <= 0 {
        return -1;
    }
    let unpacked = crate::net_play::receive(s, buffer as *mut u8, length as usize);
    if unpacked == Some(0) {
        return 0;
    }
    let r = unpacked.unwrap_or_else(|| ws_recv(s, buffer, length));
    if unpacked.is_none() && r == -1 && ws_wsa_get_last_error() == WSAEWOULDBLOCK {
        return 0;
    }
    if r == -1 || r == 0 {
        covered!("tel47_2 connection lost");
        tcpip_close_slot(this, slot);
        return -2;
    }
    r
}

/// Rule: the game opens a UDP broadcast socket on every local adapter at the given port; true when at least one binds.
///
/// Winsock not started (`tcpip_ensure_winsock`): 0. The 20 broadcast sockets closed; the adapters scanned into the
/// object (`tcpip_object::ADAPTERS`, `ADAPTER_COUNT`); each adapter k gets its socket in slot k
/// (`tcpip_open_broadcast_socket`, the option 1). Defect of the original: more than 20 adapters overflow the adapter
/// table into the socket arrays.
/// Original: `TcpIp::open_broadcast_sockets` (0x8aea80, tcpip.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn tcpip_open_broadcast_sockets(this: usize, port: u32) -> u32 {
    if !tcpip_ensure_winsock(this) {
        return 0;
    }
    covered!("tel47_2 broadcast sockets opened");
    for k in 0..tcpip_object::SOCKET_SLOTS {
        tcpip_close_socket_at(this + tcpip_object::BROADCAST_SOCKETS + 4 * k);
    }
    let scan: unsafe extern "thiscall" fn(usize, usize, *mut i16) = tcpip_fn(FN_TCPIP_SCAN_ADAPTER_ADDRESSES);
    scan(this, this + tcpip_object::ADAPTERS, (this + tcpip_object::ADAPTER_COUNT) as *mut i16);
    let mut option = 1u32;
    let mut opened = 0;
    let mut k = 0i16;
    while k < read_i16(this + tcpip_object::ADAPTER_COUNT) {
        if tcpip_open_broadcast_socket(this, k as usize, port, &mut option) {
            opened = 1;
        }
        k += 1;
    }
    opened
}

/// Rule: a datagram goes to one address through one broadcast socket, or, with no address, to the broadcast address
/// of every adapter.
///
/// No data or a length of 0 or less: 0. With `to`: `sendto` on broadcast socket `index` (a short) to `to`
/// (`to_length`), its result. Without: each open broadcast socket k sends to adapter k's broadcast address
/// (`tcpip_object::ADAPTER_BROADCAST`) at `port`; the results (−1 included) are added and returned as a short.
/// Original: `TcpIp::send_datagram` (0x8aec90, tcpip.cpp, thiscall, ret 0x18).
pub(crate) unsafe extern "thiscall" fn tcpip_send_datagram(this: usize, data: usize, length: i32, port: u32, to: usize, to_length: u32, index: u32) -> i32 {
    use tcpip_object as t;
    if data == 0 || length <= 0 {
        return 0;
    }
    if to != 0 {
        covered!("tel47_2 datagram to one address");
        let s = read_u32((this as isize + t::BROADCAST_SOCKETS as isize + 4 * index as i16 as isize) as usize);
        return ws_sendto(s, data, length, to, to_length);
    }
    covered!("tel47_2 datagram broadcast");
    let mut sent = 0i32;
    for k in 0..t::SOCKET_SLOTS {
        let s = read_u32(this + t::BROADCAST_SOCKETS + 4 * k);
        if s == INVALID_SOCKET {
            continue;
        }
        let address = tcpip_adapter_sockaddr(this + t::ADAPTERS + k * t::ADAPTER_SIZE + t::ADAPTER_BROADCAST, port);
        sent = sent.wrapping_add(ws_sendto(s, data, length, address.as_ptr() as usize, 16)); // tel47_2: each adapter's broadcast
    }
    sent as i16 as i32
}

/// Rule: the first datagram waiting on the broadcast sockets is read, with its sender and the socket's index.
///
/// No buffer, a length of 0 or less or no sender buffer: 0. Each open broadcast socket k in turn: `recvfrom` into
/// `buffer`, `from` and `from_length`; `*index` = k (written whatever the result); a result whose low word is
/// positive is returned (as that short). None: 0.
/// Original: `TcpIp::receive_datagram` (0x8aed80, tcpip.cpp, thiscall, ret 0x14).
pub(crate) unsafe extern "thiscall" fn tcpip_receive_datagram(this: usize, buffer: usize, length: i32, from: usize, from_length: *mut i32, index: *mut u16) -> i32 {
    if buffer == 0 || length <= 0 || from == 0 {
        return 0;
    }
    for k in 0..tcpip_object::SOCKET_SLOTS {
        let s = read_u32(this + tcpip_object::BROADCAST_SOCKETS + 4 * k);
        if s == INVALID_SOCKET {
            continue;
        }
        let r = ws_recvfrom(s, buffer, length, from, from_length) as i16;
        *index = k as u16;
        if r > 0 {
            covered!("tel47_2 datagram received");
            return r as i32;
        }
    }
    0
}

/// Rule: the machine's IPv4 adapters (address and broadcast address, loopback left out) are read from the Windows
/// adapter report.
///
/// `*count` = 0; `tcpip_write_adapter_report`; "~net.out" opened for reading (none: done); until the end of the file:
/// a line of up to 199 characters (`fgets`), its last character cut (the line feed), `scan_adapter_line`; closed.
/// Defects of the original: the line read at the end of the file fails and the previous line is scanned again (one
/// more character cut); an empty report scans the uninitialised line buffer once (the copy's starts empty); more than
/// 20 adapters overflow the caller's table (no bound); the colon count runs over every line, so a report with extra
/// colon lines (IPv6, newer ipconfig layouts) puts the residues on the wrong lines.
/// Original: `tcpip_scan_adapter_addresses` (0x8aee20, tcpip.cpp, thiscall with `this` unused, ret 8).
pub(crate) unsafe extern "thiscall" fn tcpip_scan_adapter_addresses(_this: usize, out: usize, count: *mut i16) {
    covered!("tel47_2 adapters scanned");
    *count = 0;
    if let Some(own) = crate::net_play::own_addresses() {
        for (k, a) in own.iter().take(20).enumerate() {
            let entry = out + k * tcpip_object::ADAPTER_SIZE;
            for (at, address) in [(entry, a.octets()), (entry + tcpip_object::ADAPTER_BROADCAST, [0xff; 4])] {
                write_u32(at, AF_INET as u32); // family, port 0
                write_u32(at + 4, u32::from_le_bytes(address));
            }
            *count += 1;
        }
        return;
    }
    let report = tcpip_write_adapter_report();
    let file = exe::crt_fopen(NET_OUT_FILE, READ_MODE);
    if file == 0 {
        return;
    }
    let mut buffer = [0u8; 1 + ADAPTER_REPORT_LINE as usize]; // [0]: the byte before the line, cut when a line is empty
    let line = buffer.as_mut_ptr() as usize + 1;
    let mut colons = 0i32;
    let mut awaiting_mask = false;
    while read_u8(file + FILE_FLAGS) & FILE_EOF == 0 {
        exe::at_94700c(line, ADAPTER_REPORT_LINE, file);
        write_u8(line + network_strlen(line) - 1, 0);
        scan_adapter_line(line, out, count, &mut colons, &mut awaiting_mask, report);
    }
    exe::crt_fclose(file);
}

/// Comparer for `tcpip_open_listen_sockets`.
pub(crate) unsafe extern "thiscall" fn compare_tcpip_open_listen_sockets(this: usize, port: u32) -> u32 {
    original_fn::<unsafe extern "thiscall" fn(usize, u32) -> u32>(IDX_TCPIP_OPEN_LISTEN_SOCKETS)(this, port)
}

/// Comparer for `tcpip_connect_to_host`.
pub(crate) unsafe extern "thiscall" fn compare_tcpip_connect_to_host(this: usize, port: u32, address: usize) -> u16 {
    original_fn::<unsafe extern "thiscall" fn(usize, u32, usize) -> u16>(IDX_TCPIP_CONNECT_TO_HOST)(this, port, address)
}

/// Comparer for `tcpip_accept_connection`.
pub(crate) unsafe extern "thiscall" fn compare_tcpip_accept_connection(this: usize) -> u16 {
    original_fn::<unsafe extern "thiscall" fn(usize) -> u16>(IDX_TCPIP_ACCEPT_CONNECTION)(this)
}

/// Comparer for `tcpip_send_to_connection`.
pub(crate) unsafe extern "thiscall" fn compare_tcpip_send_to_connection(this: usize, slot: u32, data: usize, length: i32) -> i32 {
    original_fn::<unsafe extern "thiscall" fn(usize, u32, usize, i32) -> i32>(IDX_TCPIP_SEND_TO_CONNECTION)(this, slot, data, length)
}

/// Comparer for `tcpip_receive_from_connection`.
pub(crate) unsafe extern "thiscall" fn compare_tcpip_receive_from_connection(this: usize, slot: u32, buffer: usize, length: i32) -> i32 {
    original_fn::<unsafe extern "thiscall" fn(usize, u32, usize, i32) -> i32>(IDX_TCPIP_RECEIVE_FROM_CONNECTION)(this, slot, buffer, length)
}

/// Comparer for `tcpip_open_broadcast_sockets`.
pub(crate) unsafe extern "thiscall" fn compare_tcpip_open_broadcast_sockets(this: usize, port: u32) -> u32 {
    original_fn::<unsafe extern "thiscall" fn(usize, u32) -> u32>(IDX_TCPIP_OPEN_BROADCAST_SOCKETS)(this, port)
}

/// Comparer for `tcpip_send_datagram`.
pub(crate) unsafe extern "thiscall" fn compare_tcpip_send_datagram(this: usize, data: usize, length: i32, port: u32, to: usize, to_length: u32, index: u32) -> i32 {
    original_fn::<unsafe extern "thiscall" fn(usize, usize, i32, u32, usize, u32, u32) -> i32>(IDX_TCPIP_SEND_DATAGRAM)(this, data, length, port, to, to_length, index)
}

/// Comparer for `tcpip_receive_datagram`.
pub(crate) unsafe extern "thiscall" fn compare_tcpip_receive_datagram(this: usize, buffer: usize, length: i32, from: usize, from_length: *mut i32, index: *mut u16) -> i32 {
    original_fn::<unsafe extern "thiscall" fn(usize, usize, i32, usize, *mut i32, *mut u16) -> i32>(IDX_TCPIP_RECEIVE_DATAGRAM)(this, buffer, length, from, from_length, index)
}

/// Comparer for `tcpip_scan_adapter_addresses`.
pub(crate) unsafe extern "thiscall" fn compare_tcpip_scan_adapter_addresses(this: usize, out: usize, count: *mut i16) {
    original_fn::<unsafe extern "thiscall" fn(usize, usize, *mut i16)>(IDX_TCPIP_SCAN_ADAPTER_ADDRESSES)(this, out, count)
}

pub(crate) unsafe fn ws_socket(family: u32, kind: u32, protocol: u32) -> u32 {
    let f: unsafe extern "system" fn(u32, u32, u32) -> u32 = core::mem::transmute(FN_WS_SOCKET);
    f(family, kind, protocol)
}

/// `setsockopt(s, SOL_SOCKET, name, value, 4)`: every option the TcpIp sets is a 4-byte socket-level one.
pub(crate) unsafe fn ws_setsockopt(s: u32, name: u32, value: usize) -> i32 {
    let f: unsafe extern "system" fn(u32, u32, u32, usize, i32) -> i32 = core::mem::transmute(FN_WS_SETSOCKOPT);
    f(s, SOL_SOCKET, name, value, 4)
}

pub(crate) unsafe fn ws_ioctlsocket(s: u32, command: u32, argument: *mut u32) -> i32 {
    let f: unsafe extern "system" fn(u32, u32, *mut u32) -> i32 = core::mem::transmute(FN_WS_IOCTLSOCKET);
    f(s, command, argument)
}

pub(crate) unsafe fn ws_bind(s: u32, address: usize, length: i32) -> i32 {
    let f: unsafe extern "system" fn(u32, usize, i32) -> i32 = core::mem::transmute(FN_WS_BIND);
    f(s, address, length)
}

pub(crate) unsafe fn ws_listen(s: u32, backlog: i32) -> i32 {
    let f: unsafe extern "system" fn(u32, i32) -> i32 = core::mem::transmute(FN_WS_LISTEN);
    f(s, backlog)
}

pub(crate) unsafe fn ws_connect(s: u32, address: usize, length: i32) -> i32 {
    let f: unsafe extern "system" fn(u32, usize, i32) -> i32 = core::mem::transmute(FN_WS_CONNECT);
    f(s, address, length)
}

pub(crate) unsafe fn ws_accept(s: u32) -> u32 {
    let f: unsafe extern "system" fn(u32, usize, usize) -> u32 = core::mem::transmute(FN_WS_ACCEPT);
    f(s, 0, 0)
}

pub(crate) unsafe fn ws_closesocket(s: u32) -> i32 {
    let f: unsafe extern "system" fn(u32) -> i32 = core::mem::transmute(FN_WS_CLOSESOCKET);
    f(s)
}

pub(crate) unsafe fn ws_send(s: u32, data: usize, length: i32) -> i32 {
    let f: unsafe extern "system" fn(u32, usize, i32, i32) -> i32 = core::mem::transmute(FN_WS_SEND);
    f(s, data, length, 0)
}

pub(crate) unsafe fn ws_recv(s: u32, buffer: usize, length: i32) -> i32 {
    let f: unsafe extern "system" fn(u32, usize, i32, i32) -> i32 = core::mem::transmute(FN_WS_RECV);
    f(s, buffer, length, 0)
}

pub(crate) unsafe fn ws_sendto(s: u32, data: usize, length: i32, to: usize, to_length: u32) -> i32 {
    let f: unsafe extern "system" fn(u32, usize, i32, i32, usize, u32) -> i32 = core::mem::transmute(FN_WS_SENDTO);
    f(s, data, length, 0, to, to_length)
}

pub(crate) unsafe fn ws_recvfrom(s: u32, buffer: usize, length: i32, from: usize, from_length: *mut i32) -> i32 {
    let f: unsafe extern "system" fn(u32, usize, i32, i32, usize, *mut i32) -> i32 = core::mem::transmute(FN_WS_RECVFROM);
    f(s, buffer, length, 0, from, from_length)
}

pub(crate) unsafe fn ws_wsa_startup(version: u32, data: usize) -> i32 {
    let f: unsafe extern "system" fn(u32, usize) -> i32 = core::mem::transmute(FN_WS_WSA_STARTUP);
    f(version, data)
}

pub(crate) unsafe fn ws_wsa_cleanup() -> i32 {
    let f: unsafe extern "system" fn() -> i32 = core::mem::transmute(FN_WS_WSA_CLEANUP);
    f()
}

pub(crate) unsafe fn ws_wsa_get_last_error() -> i32 {
    let f: unsafe extern "system" fn() -> i32 = core::mem::transmute(FN_WS_WSA_GET_LAST_ERROR);
    f()
}

pub(crate) unsafe fn ws_gethostbyaddr(address: usize, length: i32, family: u32) -> usize {
    let f: unsafe extern "system" fn(usize, i32, u32) -> usize = core::mem::transmute(FN_WS_GETHOSTBYADDR);
    f(address, length, family)
}

/// Fills a sockaddr_in from a dotted quad: `sscanf(text, "%d.%d.%d.%d")` into four ints whose low bytes become the
/// address, family AF_INET, port `htons(port)`; the last 8 bytes are left alone. Returns the sscanf count. The
/// original's four ints are uninitialised stack (in `parse_ipv4_address` the first one is the text's own argument
/// slot): when the text has fewer than four numbers the missing bytes are stack residue; the copy writes 0 there.
pub(crate) unsafe fn fill_ipv4_sockaddr(address: usize, text: usize, port: u32) -> i32 {
    let sscanf: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_946FD8);
    let mut b = [0i32; 4];
    let fields = sscanf(text, IPV4_FORMAT, &mut b[0] as *mut i32, &mut b[1] as *mut i32, &mut b[2] as *mut i32, &mut b[3] as *mut i32);
    for k in 0..4 {
        write_u8(address + 4 + k, b[k] as u8); // tel47_1: the address bytes in order
    }
    write_u16(address, AF_INET);
    write_u16(address + 2, (port as u16).to_be());
    fields
}

/// Closes the socket held in a u32 slot when it is open and marks the slot −1.
pub(crate) unsafe fn tcpip_close_socket_at(at: usize) {
    let s = read_u32(at);
    if s != INVALID_SOCKET {
        ws_closesocket(s);
        write_u32(at, INVALID_SOCKET);
    }
}

/// The address of connection slot `slot` (a short) in the connection table.
pub(crate) unsafe fn tcpip_connection_at(this: usize, slot: i16) -> usize {
    (read_usize(this + TCPIP_CONNECTIONS) as isize + slot as isize * 4) as usize
}

/// `TcpIp::close_connection`'s body: with a connection table, the slot's socket closed and marked −1.
pub(crate) unsafe fn tcpip_close_slot(this: usize, slot: i16) {
    if read_usize(this + TCPIP_CONNECTIONS) != 0 {
        tcpip_close_socket_at(tcpip_connection_at(this, slot));
    }
}

/// The inline start of `open_listen_sockets`, `connect_to_host` and `open_broadcast_sockets`: Winsock already
/// started, true (no test); otherwise WSAStartup(1.1) into the object's WSADATA, the started flag, and the loopback
/// test (`TcpIp::test_loopback_connection`); false when either fails (the flag stays set after a failed test).
pub(crate) unsafe fn tcpip_ensure_winsock(this: usize) -> bool {
    if read_u32(this + tcpip_object::WINSOCK_STARTED) != 0 {
        return true;
    }
    if ws_wsa_startup(WINSOCK_VERSION_1_1, this + tcpip_object::WSA_DATA) != 0 {
        return false;
    }
    write_u32(this + tcpip_object::WINSOCK_STARTED, 1);
    let test: unsafe extern "thiscall" fn(usize) -> u32 = tcpip_fn(FN_TCPIP_TEST_LOOPBACK_CONNECTION);
    test(this) != 0
}

/// The common tail of a stream socket's options: keep-alive and debug with `option` (whatever it holds), then
/// `option` = 15000 for the send and receive buffers. The caller's `option` keeps 15000 afterwards.
pub(crate) unsafe fn tcpip_tune_stream_socket(s: u32, option: &mut u32) {
    ws_setsockopt(s, SO_KEEPALIVE, option as *mut u32 as usize);
    ws_setsockopt(s, SO_DEBUG, option as *mut u32 as usize);
    *option = TCPIP_SOCKET_BUFFER;
    if crate::options::on(crate::options::Opt::NetworkFast) {
        return; // a size set here switches off Windows' own tuning: ~15 KB per round trip
    }
    ws_setsockopt(s, SO_SNDBUF, option as *mut u32 as usize);
    ws_setsockopt(s, SO_RCVBUF, option as *mut u32 as usize);
}

/// Whether `n` u32 socket slots from `at` are all −1 (the comparers' plan).
pub(crate) unsafe fn tcpip_all_closed(at: usize, n: usize) -> bool {
    (0..n).all(|k| read_u32(at + 4 * k) == INVALID_SOCKET)
}

/// An adapter's sockaddr_in for `bind`/`sendto`: the 16 bytes at `entry` with family AF_INET and port `htons(port)`.
pub(crate) unsafe fn tcpip_adapter_sockaddr(entry: usize, port: u32) -> [u8; 16] {
    let mut a = [0u8; 16];
    core::ptr::copy(entry as *const u8, a.as_mut_ptr(), 16);
    a[..2].copy_from_slice(&AF_INET.to_le_bytes());
    a[2..4].copy_from_slice(&(port as u16).to_be_bytes());
    a
}

/// One adapter's listen socket into `at`: a stream socket (invalid: stays −1, false); `SO_REUSEADDR` with `option`,
/// non-blocking, `SO_LINGER` off (a failure closes it, false); `tcpip_tune_stream_socket`; bound to the adapter's
/// address at `port` and listening with the connection table length as the backlog (a failure closes it, false).
pub(crate) unsafe fn tcpip_open_listen_socket(this: usize, at: usize, adapter: usize, port: u32, option: &mut u32) -> bool {
    let s = ws_socket(AF_INET as u32, SOCK_STREAM, 0);
    write_u32(at, s);
    if s == INVALID_SOCKET {
        return false;
    }
    let mut non_blocking = 1u32;
    let linger = [0u16; 2];
    if ws_setsockopt(s, SO_REUSEADDR, option as *mut u32 as usize) == -1
        || ws_ioctlsocket(s, FIONBIO, &mut non_blocking) == -1
        || ws_setsockopt(s, SO_LINGER, linger.as_ptr() as usize) == -1
    {
        tcpip_close_socket_at(at);
        return false;
    }
    tcpip_tune_stream_socket(s, option);
    let address = tcpip_adapter_sockaddr(adapter, port);
    if ws_bind(s, address.as_ptr() as usize, 16) == -1 || ws_listen(s, read_i16(this + tcpip_object::CONNECTION_COUNT) as i32) == -1 {
        tcpip_close_socket_at(at);
        return false;
    }
    true
}

/// One adapter's broadcast socket into slot k: a UDP socket (invalid: stays −1, false); `SO_BROADCAST` with `option`
/// (a failure closes it, false); non-blocking, `SO_LINGER` on with 0 seconds and `SO_DEBUG` (unchecked); bound to the
/// adapter's address at `port`. Defect of the original: a failed `bind` closes the socket twice.
pub(crate) unsafe fn tcpip_open_broadcast_socket(this: usize, k: usize, port: u32, option: &mut u32) -> bool {
    let at = this + tcpip_object::BROADCAST_SOCKETS + 4 * k;
    let s = ws_socket(AF_INET as u32, SOCK_DGRAM, IPPROTO_UDP);
    write_u32(at, s);
    if s == INVALID_SOCKET {
        return false;
    }
    if ws_setsockopt(s, SO_BROADCAST, option as *mut u32 as usize) == -1 {
        tcpip_close_socket_at(at);
        return false;
    }
    let mut non_blocking = 1u32;
    let linger = [1u16, 0];
    ws_ioctlsocket(s, FIONBIO, &mut non_blocking);
    ws_setsockopt(s, SO_LINGER, linger.as_ptr() as usize);
    ws_setsockopt(s, SO_DEBUG, option as *mut u32 as usize);
    let address = tcpip_adapter_sockaddr(this + tcpip_object::ADAPTERS + k * tcpip_object::ADAPTER_SIZE, port);
    if ws_bind(s, address.as_ptr() as usize, 16) == -1 {
        ws_closesocket(s);
        tcpip_close_socket_at(at);
        return false;
    }
    true
}

/// Writes the adapter report "~net.out" by the Windows version (`GetVersionExA`, through the IAT): Windows 9x runs
/// `winipcfg /batch ~net.out`, NT 4 or older `ip.exe` (waiting for both), later ones leave full screen
/// (`tcpip_leave_fullscreen`) and run `%windir%\system32\ipconfig > ~net.out` (`system`). Returns the report's layout
/// (ipconfig's only for the last; winipcfg's also when the version is not known, and then nothing runs).
pub(crate) unsafe fn tcpip_write_adapter_report() -> AdapterReport {
    let mut version = [0u32; 0x25];
    version[0] = 0x94; // dwOSVersionInfoSize
    let get_version: unsafe extern "system" fn(*mut u32) -> i32 = core::mem::transmute(read_usize(IAT_GET_VERSION_EX_A));
    if get_version(version.as_mut_ptr()) == 0 {
        return WINIPCFG_REPORT;
    }
    let spawn: unsafe extern "C" fn(u32, usize, ...) -> i32 = core::mem::transmute(FN_CRT_SPAWNL);
    let (major, platform) = (version[1], version[4]);
    if platform == 1 {
        spawn(0, WINIPCFG, WINIPCFG_BATCH, NET_OUT_FILE, 0usize);
        return WINIPCFG_REPORT;
    }
    if major <= 4 {
        spawn(0, IP_EXE, SPACE_TEXT, 0usize);
        return WINIPCFG_REPORT;
    }
    tcpip_leave_fullscreen();
    let getenv: unsafe extern "C" fn(usize) -> usize = core::mem::transmute(FN_CRT_GETENV);
    let system: unsafe extern "C" fn(usize) -> i32 = core::mem::transmute(FN_CRT_SYSTEM);
    let mut command = [0u8; 0x104];
    let c = command.as_mut_ptr() as usize;
    network_copy(c, getenv(WINDIR));
    network_copy(c + network_strlen(c), IPCONFIG_COMMAND);
    system(c);
    IPCONFIG_REPORT
}

/// One report line. Every colon in it adds to the running `colons`; a line with none is skipped. With the count
/// modulo the period at the address residue: the value parsed into adapter `*count` (`fill_ipv4_sockaddr`); a
/// non-zero address other than "127.0.0.1" is kept (`*count` + 1, `*awaiting_mask`), otherwise not. At the next
/// residue, with an address kept and waiting: the value parsed into that adapter's second sockaddr, whose address
/// becomes the broadcast address (address AND mask) OR NOT mask; the wait is not cleared (a later mask line of the
/// same adapter parses again).
pub(crate) unsafe fn scan_adapter_line(line: usize, out: usize, count: *mut i16, colons: &mut i32, awaiting_mask: &mut bool, report: AdapterReport) {
    let mut has_colon = false;
    let mut k = 0;
    while read_u8(line + k) != 0 {
        if read_u8(line + k) == b':' {
            *colons += 1;
            has_colon = true;
        }
        k += 1;
    }
    if !has_colon {
        return;
    }
    let phase = *colons as i16 as i32 % report.period as i32;
    let n = *count;
    if phase == report.residue as i32 {
        let value = adapter_report_value(line);
        let entry = out + n as usize * tcpip_object::ADAPTER_SIZE;
        fill_ipv4_sockaddr(entry, value, 0);
        if read_u32(entry + 4) != 0 && !network_same(value, LOOPBACK_ADDRESS) {
            covered!("tel47_2 adapter address");
            *count = n + 1;
            *awaiting_mask = true;
        } else {
            *awaiting_mask = false;
        }
    } else if phase == report.residue as i32 + 1 && n > 0 && *awaiting_mask {
        covered!("tel47_2 adapter mask");
        let entry = out + (n - 1) as usize * tcpip_object::ADAPTER_SIZE;
        let mask = entry + tcpip_object::ADAPTER_BROADCAST;
        fill_ipv4_sockaddr(mask, adapter_report_value(line), 0);
        let (address, bits) = (read_u32(entry + 4), read_u32(mask + 4));
        write_u32(mask + 4, (address & bits) | !bits); // tel47_2: the broadcast address
    }
}

/// The scan's way back from full screen before ipconfig runs: full screen, `graphics_init_display` with the size of
/// the exe's first call and flag 0, then flag 1 with the second's; both failing: the "tcpip.cpp 999" box, the fatal
/// cleanup and `exit(-1)`.
pub(crate) unsafe fn tcpip_leave_fullscreen() {
    let fullscreen: unsafe extern "C" fn() -> u32 = core::mem::transmute(FN_GRAPHICS_IS_FULLSCREEN);
    if fullscreen() == 0 {
        return;
    }
    let init: unsafe extern "C" fn(u32, u32, u32, u32, u32, usize) -> u32 = core::mem::transmute(FN_GRAPHICS_INIT_DISPLAY);
    let size = |width: usize, height: usize| ((width as *const u32).read_unaligned(), (height as *const u32).read_unaligned());
    let (w, h) = size(ADAPTER_SCAN_WIDTH_1, ADAPTER_SCAN_HEIGHT_1);
    if init(w, h, 2, read_u32(G_FONT_MODE), 0, GAME_TITLE) != 0 {
        return;
    }
    let (w, h) = size(ADAPTER_SCAN_WIDTH_2, ADAPTER_SCAN_HEIGHT_2);
    if init(w, h, 2, read_u32(G_FONT_MODE), 1, GAME_TITLE) != 0 {
        return;
    }
    tel26_error_box(TCPIP_CPP, 0x3e7);
    exe::game_fatal_cleanup();
    exe::shared_noop_ret0_5a8f60();
    exe::crt_exit(-1);
}

/// Where a report line's value starts: after its first colon (the colon itself when it is the first character),
/// past the spaces.
pub(crate) unsafe fn adapter_report_value(line: usize) -> usize {
    let mut k = 0;
    while read_u8(line + k) != b':' && read_u8(line + k) != 0 {
        k += 1;
    }
    if k != 0 {
        k += 1;
    }
    while read_u8(line + k) == b' ' {
        k += 1;
    }
    line + k
}

/// The exe's Winsock import thunks (`jmp [IAT]`, wsock32, stdcall): tcpip.cpp reaches Winsock only through them.
pub(crate) const FN_WS_WSA_STARTUP: usize = 0x944c2e;

pub(crate) const FN_WS_WSA_CLEANUP: usize = 0x944c34;

pub(crate) const FN_WS_CLOSESOCKET: usize = 0x944c3a;

pub(crate) const FN_WS_ACCEPT: usize = 0x944c40;

pub(crate) const FN_WS_GETHOSTBYADDR: usize = 0x944c46;

pub(crate) const FN_WS_WSA_GET_LAST_ERROR: usize = 0x944c4c;

pub(crate) const FN_WS_SEND: usize = 0x944c52;

pub(crate) const FN_WS_RECV: usize = 0x944c58;

pub(crate) const FN_WS_SENDTO: usize = 0x944c5e;

pub(crate) const FN_WS_RECVFROM: usize = 0x944c6a;

pub(crate) const FN_WS_LISTEN: usize = 0x944c70;

pub(crate) const FN_WS_BIND: usize = 0x944c76;

pub(crate) const FN_WS_IOCTLSOCKET: usize = 0x944c7c;

pub(crate) const FN_WS_CONNECT: usize = 0x944c82;

pub(crate) const FN_WS_SETSOCKOPT: usize = 0x944c88;

pub(crate) const FN_WS_SOCKET: usize = 0x944c8e;

/// The TcpIp methods the copies call back through the exe (thiscall): the adapter scan (out, &count) and the loopback test.
pub(crate) const FN_TCPIP_SCAN_ADAPTER_ADDRESSES: usize = 0x8aee20;

pub(crate) const FN_TCPIP_TEST_LOOPBACK_CONNECTION: usize = 0x8af290;

/// "E:\dev\CM3\cm3 00-01\si\code\tcpip.cpp" (the error boxes of this file).
pub(crate) const TCPIP_CPP: usize = 0xa8c6d4;

/// "%d.%d.%d.%d".
pub(crate) const IPV4_FORMAT: usize = 0xa695e4;

/// "127.0.0.1".
pub(crate) const LOOPBACK_ADDRESS: usize = 0xa8c6fc;

/// Winsock values the TcpIp uses.
pub(crate) const INVALID_SOCKET: u32 = 0xffff_ffff;

pub(crate) const WINSOCK_VERSION_1_1: u32 = 0x101;

pub(crate) const AF_INET: u16 = 2;

pub(crate) const SOCK_STREAM: u32 = 1;

pub(crate) const SOCK_DGRAM: u32 = 2;

pub(crate) const IPPROTO_UDP: u32 = 0x11;

pub(crate) const SOL_SOCKET: u32 = 0xffff;

pub(crate) const SO_DEBUG: u32 = 1;

pub(crate) const SO_REUSEADDR: u32 = 4;

pub(crate) const SO_KEEPALIVE: u32 = 8;

pub(crate) const SO_BROADCAST: u32 = 0x20;

pub(crate) const SO_LINGER: u32 = 0x80;

pub(crate) const SO_SNDBUF: u32 = 0x1001;

pub(crate) const SO_RCVBUF: u32 = 0x1002;

pub(crate) const FIONBIO: u32 = 0x8004_667e;

pub(crate) const WSAEWOULDBLOCK: i32 = 0x2733;

/// The send and receive buffer size every stream socket gets.
pub(crate) const TCPIP_SOCKET_BUFFER: u32 = 15000;

/// GetVersionExA's slot in the exe's import table (the scan calls it through the IAT).
pub(crate) const IAT_GET_VERSION_EX_A: usize = 0x9670c8;

/// The C runtime the scan uses (cdecl): `_spawnl(mode, command, args..., 0)`, `getenv`, `system`.
pub(crate) const FN_CRT_SPAWNL: usize = 0x9533ca;

pub(crate) const FN_CRT_SYSTEM: usize = 0x9473ea;

/// The display (goldcup.cpp): whether the game is full screen (`[0xae319c]`), and `graphics_init_display(width,
/// height, 2, G_FONT_MODE, flag, title)` (cdecl; 0 = failed).
pub(crate) const FN_GRAPHICS_IS_FULLSCREEN: usize = 0x5e2ea0;

pub(crate) const FN_GRAPHICS_INIT_DISPLAY: usize = 0x5e2620;

/// The width and height pushed by the scan's two `graphics_init_display` calls, read from the running exe (the
/// cm0102-1080.exe has 1920 × 1080 there).
pub(crate) const ADAPTER_SCAN_WIDTH_1: usize = 0x8aeed9;

pub(crate) const ADAPTER_SCAN_HEIGHT_1: usize = 0x8aeed4;

pub(crate) const ADAPTER_SCAN_WIDTH_2: usize = 0x8aef01;

pub(crate) const ADAPTER_SCAN_HEIGHT_2: usize = 0x8aeefc;

/// "Championship Manager 01/02".
pub(crate) const GAME_TITLE: usize = 0x9cd328;

/// "winipcfg", " /batch", "~net.out", "ip.exe", " ", "windir", "\system32\ipconfig > ~net.out", "r".
pub(crate) const WINIPCFG: usize = 0xa8c738;

pub(crate) const WINIPCFG_BATCH: usize = 0xa8c744;

pub(crate) const NET_OUT_FILE: usize = 0xa8c74c;

pub(crate) const IP_EXE: usize = 0xa8c730;

pub(crate) const SPACE_TEXT: usize = 0x9f1308;

pub(crate) const WINDIR: usize = 0xa8c728;

pub(crate) const IPCONFIG_COMMAND: usize = 0xa8c708;

/// The FILE flag of the end of the file (`_IOEOF` in `_flag`, +0xc).
pub(crate) const FILE_FLAGS: usize = 0xc;

pub(crate) const FILE_EOF: u8 = 0x10;

/// The length of a report line read (`fgets`).
pub(crate) const ADAPTER_REPORT_LINE: u32 = 200;

/// winipcfg (Windows 9x), ip.exe (NT 4): every 4th colon line from the 2nd.
pub(crate) const WINIPCFG_REPORT: AdapterReport = AdapterReport { residue: 2, period: 4 };

/// ipconfig (Windows 2000 and later): every 5th colon line from the 3rd.
pub(crate) const IPCONFIG_REPORT: AdapterReport = AdapterReport { residue: 3, period: 5 };

/// How the adapter report is laid out: an address line is the one whose running colon count, modulo `period`, is
/// `residue`; the mask line is the next residue.
#[derive(Clone, Copy)]
pub(crate) struct AdapterReport {
    pub(crate) residue: i8,
    pub(crate) period: i8,
}
