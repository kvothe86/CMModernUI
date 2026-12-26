//! Network games over the internet: three options on top of the game's own sockets (`motor/tcpip.rs`).
//!
//! `network_fast`: small messages leave at once (no Nagle), Windows chooses the buffer sizes, a packet goes out whole,
//! and between two copies with this option the connection is packed with zstd. Whether the other side packs is settled
//! before the game's connection by a hello on `PROBE_PORT`; a copy without it never asks or answers and is served plain.
//! `network_addresses`: this PC's addresses come from Windows instead of ipconfig's text, the host screen names them,
//! and the host may be typed as a name ("me.duckdns.org").
//! `open_router_port`: a host asks the router to let players in (UPnP).
use crate::options::{on, Opt};
use crate::registro;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream, ToSocketAddrs, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const GAME_PORT: u16 = 6667;
const PROBE_PORT: u16 = 6668;
const HELLO: &[u8; 8] = b"CMNETZ1\n";
const WOULD_BLOCK: i32 = 10035;

#[repr(C)]
struct SocketSet {
    count: u32,
    socket: usize,
}

#[link(name = "user32")]
extern "system" {
    // the game's own box (`gui_show_message_box`) is not seen while a player joins
    fn MessageBoxA(window: usize, text: *const u8, title: *const u8, kind: u32) -> i32;
}

#[link(name = "ws2_32")]
extern "system" {
    fn getpeername(s: usize, name: *mut u8, len: *mut i32) -> i32;
    fn setsockopt(s: usize, level: i32, name: i32, value: *const i32, len: i32) -> i32;
    fn select(n: i32, read: usize, write: *mut SocketSet, error: usize, timeout: *const [i32; 2]) -> i32;
    fn send(s: usize, data: *const u8, len: i32, flags: i32) -> i32;
    fn recv(s: usize, data: *mut u8, len: i32, flags: i32) -> i32;
    fn WSAGetLastError() -> i32;
}

/// One stream each way that remembers what went before: a screen like an earlier one costs little.
struct Packed {
    socket: u32,
    enc: zstd::stream::write::Encoder<'static, Vec<u8>>,
    dec: zstd::stream::write::Decoder<'static, Vec<u8>>,
    /// how much of `dec`'s unpacked bytes the game has taken
    taken: usize,
}

static PACKED: Mutex<Vec<Packed>> = Mutex::new(Vec::new());
/// Players whose hello came, and when.
static HELLOS: Mutex<Vec<(Ipv4Addr, Instant)>> = Mutex::new(Vec::new());
/// The router's public address, once it answered.
static PUBLIC: Mutex<Option<String>> = Mutex::new(None);

/// A new connection, packed or not (a socket number comes back after its close: never with an old stream).
fn set_packed(socket: u32, packed: bool) {
    let mut all = PACKED.lock().unwrap();
    all.retain(|p| p.socket != socket);
    if packed {
        if let (Ok(enc), Ok(dec)) = (zstd::stream::write::Encoder::new(Vec::new(), 3), zstd::stream::write::Decoder::new(Vec::new())) {
            all.push(Packed { socket, enc, dec, taken: 0 });
        }
    }
}

fn is_packed(socket: u32) -> bool {
    PACKED.lock().unwrap().iter().any(|p| p.socket == socket)
}

unsafe fn no_delay(socket: u32) {
    setsockopt(socket as usize, 6, 1, &1, 4); // IPPROTO_TCP, TCP_NODELAY
}

/// A client about to connect `socket` to the host.
pub unsafe fn connecting(socket: u32, host: [u8; 4]) {
    set_packed(socket, false);
    if on(Opt::NetworkFast) {
        no_delay(socket);
        let (mut packs, layout) = host_packs(host.into());
        if let Some(&(_, name)) = layout.filter(|&l| l != crate::options::running_layout()).and_then(|l| crate::options::LAYOUTS.get(l)) {
            other_layout(name);
            packs = host_packs(host.into()).0; // (the host forgets a hello after 30 s)
        }
        set_packed(socket, packs);
        registro::linha(&format!("network: joining a host, {}", if packs { "packed" } else { "plain (no answer on TCP 6668)" }));
    }
}

/// Tells the player that the host has another screen layout, before he joins.
unsafe fn other_layout(host: &str) {
    let own = crate::options::LAYOUTS[crate::options::running_layout()].1;
    registro::linha(&format!("network: the host's screen layout is {host}, this one {own}"));
    let text = format!("The host plays with a {host} screen size and you with a {own} one: buttons and texts would stand in the wrong place.\n\n\
        Choose a size marked ({host}) in Game Settings, Extra Options, Screen And Look, start the game again and then join.\0");
    let window = *(crate::motor::MAIN_WINDOW as *const usize);
    MessageBoxA(window, text.as_ptr(), c"Screen Size".as_ptr() as *const u8, 0x40); // MB_ICONINFORMATION
}

/// The host took a player's connection.
pub unsafe fn accepted(socket: u32) {
    set_packed(socket, false);
    if on(Opt::NetworkFast) {
        no_delay(socket);
        let mut a = [0u8; 16];
        let mut len = 16;
        getpeername(socket as usize, a.as_mut_ptr(), &mut len);
        let hello = said_hello(Ipv4Addr::new(a[4], a[5], a[6], a[7]));
        set_packed(socket, hello);
        registro::linha(&format!("network: a player joined, {}", if hello { "packed" } else { "plain" }));
    }
}

/// All of `data` out, packed on a packed connection; false when the connection is gone. None: the game's own way.
pub unsafe fn send_all(socket: u32, data: &[u8]) -> Option<bool> {
    let wire = PACKED.lock().unwrap().iter_mut().find(|p| p.socket == socket).map(|p| {
        // (writing to a Vec does not fail)
        let _ = p.enc.write_all(data).and_then(|_| p.enc.flush());
        std::mem::take(p.enc.get_mut())
    });
    if wire.is_none() && !on(Opt::NetworkFast) {
        return None;
    }
    let mut rest = wire.as_deref().unwrap_or(data);
    let mut moved = Instant::now();
    while !rest.is_empty() {
        match send(socket as usize, rest.as_ptr(), rest.len() as i32, 0) {
            n if n > 0 => (rest, moved) = (&rest[n as usize..], Instant::now()),
            // (he took nothing for a minute: he is gone, his manager goes on holiday and he can join again)
            -1 if WSAGetLastError() == WOULD_BLOCK && moved.elapsed().as_secs() >= 60 => {
                registro::linha("network: a player took nothing for a minute; connection dropped");
                return Some(false);
            }
            -1 if WSAGetLastError() == WOULD_BLOCK => {
                // until it takes more, 20 ms at most
                select(0, 0, &mut SocketSet { count: 1, socket: socket as usize }, 0, &[0, 20_000]);
            }
            _ => return Some(false),
        }
    }
    Some(true)
}

/// Bytes of a packed connection into the game's buffer: how many (0: none yet), −1 when it is gone. None: not packed.
pub unsafe fn receive(socket: u32, buffer: *mut u8, length: usize) -> Option<i32> {
    let mut all = PACKED.lock().unwrap();
    let p = all.iter_mut().find(|p| p.socket == socket)?;
    if p.taken == p.dec.get_ref().len() {
        p.dec.get_mut().clear();
        p.taken = 0;
        let mut got = vec![0u8; 65536];
        let n = recv(socket as usize, got.as_mut_ptr(), got.len() as i32, 0);
        if n <= 0 {
            return Some(if n == -1 && WSAGetLastError() == WOULD_BLOCK { 0 } else { -1 });
        }
        if p.dec.write_all(&got[..n as usize]).and_then(|_| p.dec.flush()).is_err() {
            registro::linha("network: the other side's stream does not unpack; connection dropped");
            return Some(-1);
        }
    }
    let ready = &p.dec.get_ref()[p.taken..];
    let n = ready.len().min(length);
    core::ptr::copy_nonoverlapping(ready.as_ptr(), buffer, n);
    p.taken += n;
    Some(n as i32)
}

/// A hello from `peer` in the last 30 s, used up.
fn said_hello(peer: Ipv4Addr) -> bool {
    let mut hellos = HELLOS.lock().unwrap();
    hellos.retain(|h| h.1.elapsed().as_secs() < 30);
    let found = hellos.iter().position(|h| h.0 == peer);
    found.map(|i| hellos.remove(i)).is_some()
}

fn answer_hellos() {
    let Ok(listener) = TcpListener::bind(("0.0.0.0", PROBE_PORT)) else {
        return registro::linha("network: TCP 6668 is taken (another copy of the game?): players join plain");
    };
    for mut c in listener.incoming().flatten() {
        let _ = c.set_read_timeout(Some(Duration::from_secs(2)));
        let mut got = [0u8; 8];
        if c.read_exact(&mut got).is_ok() && &got == HELLO {
            if let Ok(SocketAddr::V4(peer)) = c.peer_addr() {
                HELLOS.lock().unwrap().push((*peer.ip(), Instant::now()));
            }
            // after the hello this host's layout: a copy that does not know it reads the hello only
            let _ = c.write_all(&[HELLO.as_slice(), &[crate::options::running_layout() as u8]].concat());
        }
    }
}

/// Whether the host answers the hello: refused at once by a host without it, 1.5 s when a router drops the port. Once
/// connected it waits longer: a slow host would count this player as packed after he gave up, and the join would fail.
/// With it the host's screen layout (`options::LAYOUTS`), if it says so.
fn host_packs(host: Ipv4Addr) -> (bool, Option<usize>) {
    let timeout = Duration::from_millis(1500);
    let Ok(mut c) = TcpStream::connect_timeout(&(host, PROBE_PORT).into(), timeout) else { return (false, None) };
    let _ = c.set_read_timeout(Some(Duration::from_secs(10)));
    let mut got = [0u8; 8];
    let packs = c.write_all(HELLO).is_ok() && c.read_exact(&mut got).is_ok() && &got == HELLO;
    let mut layout = [0u8];
    (packs, (packs && c.read_exact(&mut layout).is_ok()).then_some(layout[0] as usize))
}

/// The game started hosting.
pub fn hosting() {
    static ANSWERING: AtomicBool = AtomicBool::new(false);
    static MAPPED: AtomicBool = AtomicBool::new(false);
    if on(Opt::NetworkFast) && !ANSWERING.swap(true, Relaxed) {
        std::thread::spawn(answer_hellos);
    }
    if on(Opt::OpenRouterPort) && !MAPPED.swap(true, Relaxed) {
        std::thread::spawn(|| unsafe { upnp() });
    }
}

/// A host typed as a name, looked up; None for a dotted address or a name nobody knows.
pub fn resolve(host: &str) -> Option<[u8; 4]> {
    if !on(Opt::NetworkAddresses) || !host.bytes().any(|c| c.is_ascii_alphabetic()) {
        return None;
    }
    let found = (host.trim(), GAME_PORT).to_socket_addrs().ok()?.find_map(|a| match a {
        SocketAddr::V4(a) => Some(a.ip().octets()),
        _ => None,
    });
    found
}

/// Hamachi hands out 25.x.x.x.
fn is_hamachi(a: &Ipv4Addr) -> bool {
    a.octets()[0] == 25
}

/// This PC's IPv4 addresses, Hamachi's first; None with the option off.
pub fn own_addresses() -> Option<Vec<Ipv4Addr>> {
    if !on(Opt::NetworkAddresses) {
        return None;
    }
    // (Windows gives this PC's own addresses for an empty name)
    let mut all: Vec<Ipv4Addr> = ("", 0u16).to_socket_addrs().into_iter().flatten().filter_map(|a| match a {
        SocketAddr::V4(a) if !a.ip().is_loopback() => Some(*a.ip()),
        _ => None,
    }).collect();
    all.sort_by_key(|a| !is_hamachi(a));
    all.dedup();
    Some(all)
}

/// This PC's address towards the router (a UDP connect sends nothing).
fn lan_address() -> Option<Ipv4Addr> {
    let s = UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("198.51.100.1:53").ok()?;
    match s.local_addr().ok()? {
        SocketAddr::V4(a) => Some(*a.ip()),
        _ => None,
    }
}

/// The addresses players join with, named, for the host's screen: "HAMACHI 25.1.2.3 / LAN 192.168.1.5 / INTERNET 1.2.3.4".
pub fn shown_addresses() -> Option<String> {
    let hamachi = own_addresses()?.into_iter().find(is_hamachi).map(|a| format!("HAMACHI {a}"));
    let lan = lan_address().filter(|a| !is_hamachi(a)).map(|a| format!("LAN {a}"));
    let public = PUBLIC.lock().unwrap().as_ref().map(|a| format!("INTERNET {a}"));
    let shown: Vec<String> = [hamachi, lan, public].into_iter().flatten().collect();
    (!shown.is_empty()).then(|| shown.join(" / "))
}

#[repr(C)]
struct Guid(u32, u16, u16, [u8; 8]);
const CLSID_UPNPNAT: Guid = Guid(0xae1e00aa, 0x3fd5, 0x403c, [0x8a, 0x27, 0x2b, 0xbd, 0xc3, 0x0c, 0xd0, 0xe1]);
const IID_IUPNPNAT: Guid = Guid(0xb171c812, 0xcc76, 0x485a, [0x94, 0xd8, 0xb6, 0xb3, 0xa2, 0x79, 0x4e, 0x99]);

#[link(name = "ole32")]
extern "system" {
    fn CoInitializeEx(reserved: usize, flags: u32) -> i32;
    fn CoCreateInstance(clsid: &Guid, outer: usize, context: u32, iid: &Guid, out: *mut usize) -> i32;
}

#[link(name = "oleaut32")]
extern "system" {
    fn SysAllocString(s: *const u16) -> usize;
}

/// A COM object's method `index`, as the function type asked for.
unsafe fn method<F: Copy>(object: usize, index: usize) -> F {
    let f = *(*(object as *const *const usize)).add(index);
    core::mem::transmute_copy(&f)
}

/// The game's two ports mapped on the router with Windows' own UPnP (IUPnPNAT, IStaticPortMappingCollection), and the
/// public address learned from it. A mapping already there is used as it is.
/// ponytail: the few COM objects and texts are not released; it runs once, when hosting starts.
unsafe fn upnp() {
    let Some(lan) = lan_address() else { return registro::linha("network: no address towards the router") };
    let text = |s: &str| SysAllocString(s.encode_utf16().chain([0]).collect::<Vec<u16>>().as_ptr());
    CoInitializeEx(0, 0);
    let mut nat = 0;
    if CoCreateInstance(&CLSID_UPNPNAT, 0, 1 | 4, &IID_IUPNPNAT, &mut nat) < 0 || nat == 0 {
        return registro::linha("network: Windows' UPnP is not available");
    }
    // (null until Windows has found the router: asked a few times)
    let mut maps = 0;
    for _ in 0..10 {
        method::<extern "system" fn(usize, *mut usize) -> i32>(nat, 7)(nat, &mut maps);
        if maps != 0 {
            break;
        }
        std::thread::sleep(Duration::from_secs(2));
    }
    if maps == 0 {
        return registro::linha("network: no router answered; forward TCP 6667 and 6668 to this PC by hand");
    }
    let (tcp, client, name) = (text("TCP"), text(&lan.to_string()), text("CM 01/02 network game"));
    for port in [GAME_PORT as i32, PROBE_PORT as i32] {
        let mut map = 0;
        method::<extern "system" fn(usize, i32, usize, *mut usize) -> i32>(maps, 8)(maps, port, tcp, &mut map);
        if map == 0 {
            method::<extern "system" fn(usize, i32, usize, i32, usize, i16, usize, *mut usize) -> i32>(maps, 11)(maps, port, tcp, port, client, -1, name, &mut map);
        }
        if map == 0 {
            registro::linha(&format!("network: the router refused TCP {port}; forward it to this PC by hand"));
            continue;
        }
        let mut public = 0;
        method::<extern "system" fn(usize, *mut usize) -> i32>(map, 7)(map, &mut public);
        if public != 0 {
            let n = (0..).take_while(|&k| *(public as *const u16).add(k) != 0).count();
            *PUBLIC.lock().unwrap() = Some(String::from_utf16_lossy(core::slice::from_raw_parts(public as *const u16, n)));
        }
        registro::linha(&format!("network: the router lets players in on TCP {port}"));
    }
}

#[cfg(test)]
#[test]
fn packed_connection() {
    use std::os::windows::io::AsRawSocket;
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let out = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    let back = listener.accept().unwrap().0;
    back.set_nonblocking(true).unwrap();
    out.set_nonblocking(true).unwrap();
    let (a, b) = (out.as_raw_socket() as u32, back.as_raw_socket() as u32);
    set_packed(a, true);
    set_packed(b, true);
    assert!(is_packed(a));
    let message: Vec<u8> = (0..3_000_000u32).map(|k| (k.wrapping_mul(2654435761) >> 13) as u8).collect(); // more than the buffers hold
    let sent = message.clone();
    let sender = std::thread::spawn(move || unsafe { (send_all(a, &sent), send_all(a, b"end")) });
    let mut got = vec![0u8; message.len() + 3];
    let mut n = 0;
    while n < got.len() {
        // the game reads a packet's length a byte at a time
        let step = if n < 4 { 1 } else { 50_000.min(got.len() - n) };
        let r = unsafe { receive(b, got.as_mut_ptr().add(n), step) }.unwrap();
        assert!(r >= 0);
        n += r as usize;
    }
    assert_eq!(sender.join().unwrap(), (Some(true), Some(true)));
    assert!(got[..message.len()] == message[..] && got.ends_with(b"end"));
    drop(out);
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(unsafe { receive(b, got.as_mut_ptr(), 1) }, Some(-1));
    assert_eq!(unsafe { receive(1, got.as_mut_ptr(), 1) }, None);
    assert!(!("", 0u16).to_socket_addrs().unwrap().collect::<Vec<_>>().is_empty());
}
