//! Tactics lab: the match engine alone, invented teams, fixed tactics. Reads jobs from stdin, one result line each.
//! Job: `id;matches;seed;sideA;sideB`, a side = `10 position codes|team flags|instructions (1 or 10)|kind level|slot.attribute=value,..`.
//! Result: `id;matches;wins;draws;losses;goals for;against;shots for;against;on target for;against;goals per slot;opponent's goals per slot;
//! assists per slot;rating per slot;passes per slot;reds for,against,players off for,against`.
#![allow(static_mut_refs)]
#[path = "../../exe/src/data/mod.rs"]
mod data;
#[path = "../../exe/src/fora.rs"]
mod fora;
use core::ffi::c_void;
use std::io::{BufRead, Write};

const BASE: usize = 0x40_0000;
const TEXT: (usize, usize) = (0x40_1000, 0x96_7000);

#[link(name = "kernel32")]
extern "system" {
    fn VirtualAlloc(a: usize, n: usize, t: u32, p: u32) -> usize;
    fn GetProcessHeap() -> usize;
    fn LoadLibraryA(n: *const u8) -> *mut c_void;
    fn GetProcAddress(m: *mut c_void, n: *const u8) -> *mut c_void;
    fn AddVectoredExceptionHandler(f: u32, h: unsafe extern "system" fn(*mut [usize; 2]) -> i32) -> *mut c_void;
}
unsafe fn r32(a: usize) -> usize { core::ptr::read_unaligned(a as *const u32) as usize }
unsafe fn w32(a: usize, v: usize) { core::ptr::write_unaligned(a as *mut u32, v as u32) }
unsafe fn w16(a: usize, v: u16) { core::ptr::write_unaligned(a as *mut u16, v) }
unsafe fn r16(a: usize) -> i16 { core::ptr::read_unaligned(a as *const i16) }
unsafe fn w8(a: usize, v: u8) { *(a as *mut u8) = v }
unsafe fn r8(a: usize) -> u8 { *(a as *const u8) }

unsafe fn map_image() {
    core::ptr::write_bytes(TEXT.0 as *mut u8, 0xcc, TEXT.1 - TEXT.0);
    for part in data::parts() { for &(va, b) in part { core::ptr::copy_nonoverlapping(b.as_ptr(), va as *mut u8, b.len()); } }
    for &(at, b) in data::TEXT_READS { *(at as *mut [u8; 4]) = b; }
    for &(at, slot) in data::IMPORT_THUNKS { *(at as *mut [u8; 2]) = [0xff, 0x25]; w32(at + 2, slot); }
}
unsafe fn fill_imports() {
    let mut desc = data::IMPORT_DIRECTORY;
    while r32(desc + 12) != 0 {
        let name = BASE + r32(desc + 12);
        let module = LoadLibraryA(name as *const u8);
        let names = BASE + r32(desc);
        let iat = BASE + r32(desc + 16);
        let mut i = 0;
        loop {
            let t = r32(names + i * 4);
            if t == 0 { break; }
            let a = if module.is_null() { 0 } else if t & 0x8000_0000 != 0 { GetProcAddress(module, (t & 0xffff) as _) as usize } else { GetProcAddress(module, (BASE + t + 2) as _) as usize };
            if t & 0x8000_0000 == 0 && std::env::var_os("TAC_IMP").is_some() { println!("IMP {:#x} {}", iat + i * 4, std::ffi::CStr::from_ptr((BASE + t + 2) as _).to_string_lossy()); }
            w32(iat + i * 4, a);
            i += 1;
        }
        desc += 20;
    }
}
unsafe extern "system" fn on_exc(info: *mut [usize; 2]) -> i32 {
    let rec = (*info)[0] as *const u32;
    let ctx = (*info)[1];
    let code = *rec;
    if code < 0x8000_0000 { return 0; }
    if code == 0xe06d7363 { return 0; }
    let esp = r32(ctx + 0xc4);
    let mut s = String::new();
    let mut n = 0;
    for k in 0..4000 { let v = r32(esp + 4 * k); if v > 0x1400000 && v < 0x2400000 && n < 14 { s += &format!(" {:#x}", v); n += 1; } }
    let mut fp = r32(ctx + 0xb4);
    let mut fr = String::new();
    for _ in 0..12 { if fp < esp || fp > esp + 0x100000 { break; } fr += &format!(" {:#x}", r32(fp + 4)); fp = r32(fp); }
    println!("FRAMES{}", fr);
    println!("EXC {:#x} at {:#x} addr {:#x} [esp]={:#x} stack:{}", code, *rec.add(3), *rec.add(6), r32(esp), s);
    let _ = std::io::stdout().flush();
    std::process::exit(9)
}
unsafe fn not_ported(a: usize, f: bool) -> ! { println!("NOT PORTED {:#x} {}", a, f); let _ = std::io::stdout().flush(); std::process::exit(3) }

// ---- stand-ins for the database around the match: nobody has a contract, a grudge, an injury or a favourite club
unsafe extern "system" fn msgbox(_w: usize, t: *const i8, c: *const i8, _f: u32) -> i32 { let g = |p: *const i8| if p.is_null() { String::new() } else { std::ffi::CStr::from_ptr(p).to_string_lossy().replace(char::is_control, " ") }; eprintln!("BOX [{}] {}", g(c), g(t)); 1 }
unsafe extern "system" fn n0() -> usize { 0 }
unsafe extern "system" fn n1(_a: usize) -> usize { 0 }
unsafe extern "system" fn n2(_a: usize, _b: usize) -> usize { 0 }
unsafe extern "system" fn no_message(_m: usize, _w: usize, _a: u32, _b: u32, _r: u32) -> i32 { 0 }
unsafe extern "C" fn c0() -> u32 { 0 }
unsafe extern "C" fn c1() -> u32 { 1 }
unsafe extern "thiscall" fn t0_0(_t: usize) -> u32 { 0 }
unsafe extern "thiscall" fn t1_0(_t: usize, _a: u32) -> u32 { 0 }
unsafe extern "thiscall" fn t2_0(_t: usize, _a: u32, _b: u32) -> u32 { 0 }
unsafe extern "thiscall" fn t3_0(_t: usize, _a: u32, _b: u32, _c: u32) -> u32 { 0 }
unsafe extern "thiscall" fn t4_0(_t: usize, _a: u32, _b: u32, _c: u32, _d: u32) -> u32 { 0 }
unsafe extern "thiscall" fn t5_0(_t: usize, _a: u32, _b: u32, _c: u32, _d: u32, _e: u32) -> u32 { 0 }
unsafe extern "thiscall" fn t7_0(_t: usize, _a: u32, _b: u32, _c: u32, _d: u32, _e: u32, _f: u32, _g: u32) -> u32 { 0 }
unsafe extern "thiscall" fn condition(_t: usize, _a: u32, _b: u32) -> u32 { 10000 }
unsafe extern "thiscall" fn captain(_t: usize, _a: u32, _b: u32, _c: u32) -> u32 { 6 }
unsafe extern "thiscall" fn weather(_t: usize, out: usize, _b: u32) { w32(out, 0); w8(out + 1, 0); w8(out + 2, 15); }
unsafe extern "thiscall" fn mentality(_t: usize) -> u32 { 2 }
unsafe extern "stdcall" fn no_row(_a: u32, _b: u32) -> i32 { -1 }
unsafe extern "C" fn kits(_c: u32, _k: u32, a: *mut u32, b: *mut u32) { *a = 0; *b = 0; }

static mut TACT: [usize; 2] = [0; 2]; // the two sides' formation blocks for this match
static mut STAFF: usize = 0;
const COUNT: usize = 200;

unsafe extern "thiscall" fn man_init(t: usize, m: usize, manager: usize, rows: usize, players: usize, side: u32, club: usize, other: usize, game: usize, slots: *mut i8) -> i32 {
    let l = side as u8 as usize;
    let tac = m + 0x91e2 + l * 0x18e3;
    w32(t + 0x1b, manager); w32(t + 0x1f, 0);
    w32(t + 0x23, players); w8(t + 0x18, l as u8); w32(t + 0x27, rows); w32(t + 0x2f, club); w32(t + 0x12, m); w32(t + 0x37, game);
    for o in [0x3b, 0xe, 0xa, 6] { w32(t + o, 0); }
    w32(t + 0x2b, tac); w32(t + 0x33, other); w8(t + 0x19, 0); w8(t + 0x1a, 3); w8(t + 0x17, 0);
    core::ptr::copy_nonoverlapping(TACT[l] as *const u8, tac as *mut u8, 0x18e3);
    let place: unsafe extern "thiscall" fn(usize, u32, usize, u32) -> u32 = core::mem::transmute(0x6e0d00usize);
    for k in 0..11 { place(t, k, STAFF + (l * 20 + k as usize) * 110, k); }
    *slots = 11;
    11
}

type Attr = [u8; 70];
const NAMES: &[(&str, usize)] = &[("ca", 5), ("consistency", 0x21), ("crossing", 0x23), ("dribbling", 0x26), ("finishing", 0x27), ("flair", 0x28), ("heading", 0x2b), ("jumping", 0x2e),
    ("longshots", 0x31), ("marking", 0x32), ("movement", 0x33), ("pace", 0x36), ("passing", 0x37), ("positioning", 0x39), ("stamina", 0x3c), ("strength", 0x3d), ("tackling", 0x3e), ("teamwork", 0x3f),
    ("technique", 0x40), ("vision", 0x43), ("workrate", 0x44), ("acceleration", 0x1b), ("aggression", 0x1c), ("agility", 0x1d), ("anticipation", 0x1e), ("balance", 0x1f), ("bravery", 0x20), ("decisions", 0x24),
    ("freekicks", 0x29), ("penalties", 0x38), ("corners", 0x22), ("handling", 0x2a), ("reflexes", 0x3a), ("oneonones", 0x35), ("leadership", 0x2f), ("important", 0x2c), ("versatility", 0x42), ("throwins", 0x41),
    ("leftfoot", 0x30), ("rightfoot", 0x3b), ("dirtiness", 0x25), ("fitness", 0x34), ("injury", 0x2d)];
fn off(n: &str) -> usize { NAMES.iter().find(|x| x.0 == n).unwrap_or_else(|| panic!("attr {n}")).1 }

/// A player made for position code `p`: kind 'R' the attributes a real player of that role has, 'U' the same everywhere.
fn sheet(p: u32, kind: char, level: i32) -> Attr {
    let mut a = [0u8; 70];
    let ca: i32 = 120 + (level - 13) * 15;
    a[5..7].copy_from_slice(&(ca as u16).to_le_bytes());
    a[7..9].copy_from_slice(&(200u16).to_le_bytes());
    for o in [9, 11, 13] { a[o..o + 2].copy_from_slice(&(5000u16).to_le_bytes()); }
    for o in 0xf..=0x19 { a[o] = 1; }
    let sector = p & 0x7f;
    a[match sector { 1 => 0xf, 2 => 0x10, 4 => 0x11, 8 => 0x12, 0x10 => 0x13, 0x20 => 0x14, _ => 0x15 }] = 20;
    if p & 0x800 != 0 { a[0x17] = 20 } else if p & 0x80 != 0 { a[0x18] = 20 } else { a[0x19] = 20 }
    let avg = level as u8;
    for o in 0x1a..=0x44 { a[o] = avg; }
    a[0x25] = 5; a[0x2d] = 1; a[0x21] = 15; a[0x2c] = 12; a[0x45] = 10;
    a[0x30] = 15; a[0x3b] = 20;
    let (hi, lo) = ((avg + 3).min(20), avg - 4);
    let mut set = |v: u8, ns: &[&str]| for n in ns { a[off(n)] = v; };
    if sector == 1 {
        set(3, &["finishing", "dribbling", "crossing", "longshots", "tackling", "marking", "movement", "heading"]);
        set(avg + 1, &["handling", "reflexes", "oneonones", "positioning"]);
    } else {
        set(1, &["handling", "reflexes", "oneonones"]);
        if kind == 'R' {
            let wide = p & 0x880 != 0;
            match sector {
                2 | 4 => {
                    set(hi, &["tackling", "marking", "positioning"]);
                    set(lo, &["finishing", "longshots", "movement", "flair", "vision"]);
                    if wide { set(hi - 1, &["pace", "stamina"]); set(avg, &["crossing"]); set(lo + 1, &["heading"]); }
                    else { set(hi, &["heading", "jumping", "strength"]); set(lo, &["dribbling", "crossing"]); }
                }
                8 => { set(hi, &["tackling", "workrate", "stamina"]); set(avg + 1, &["marking", "positioning", "passing"]); set(lo, &["finishing", "dribbling", "movement", "crossing"]); }
                0x10 | 0x20 => if wide {
                    set(hi, &["crossing", "dribbling", "pace", "acceleration"]); set(avg + 1, &["flair", "technique", "movement"]); set(lo, &["marking", "tackling", "heading", "positioning"]);
                } else {
                    set(hi, &["passing", "vision", "technique"]); set(avg + 1, &["decisions", "teamwork"]);
                    if sector == 0x20 { set(avg + 1, &["finishing", "movement", "dribbling"]); set(lo, &["tackling", "marking", "positioning"]); } else { set(lo + 2, &["marking", "tackling", "positioning", "finishing"]); }
                    set(lo, &["heading"]);
                },
                _ => { set(hi, &["finishing", "movement", "anticipation"]); set(avg + 1, &["pace", "heading", "technique", "dribbling"]); set(3, &["tackling", "marking", "positioning"]); set(lo, &["crossing"]); }
            }
        }
    }
    a
}

struct Side { block: Vec<u8>, pos: Vec<u32>, kind: char, level: i32, over: Vec<(usize, usize, u8, bool)> }
/// "codes hex,..(10)|teamflags hex|instr hex (1 or 10)|kind level|slot.attr=v,slot.attr+v.."
unsafe fn parse(s: &str) -> Side {
    let f: Vec<&str> = s.split('|').collect();
    let mut pos = vec![1u32];
    pos.extend(f[0].split(',').map(|x| u32::from_str_radix(x, 16).unwrap()));
    assert!(pos.len() == 11);
    let mut block = vec![0u8; 0x18e3 + 16];
    let b = block.as_mut_ptr() as usize;
    core::mem::transmute::<usize, unsafe extern "thiscall" fn(usize) -> usize>(0x5b27c0)(b);
    let set: unsafe extern "thiscall" fn(usize, u32, u32, u32) -> u32 = core::mem::transmute(0x5b2ba0usize);
    for (k, p) in pos.iter().enumerate() { set(b, k as u32, *p, 0); }
    core::mem::transmute::<usize, unsafe extern "thiscall" fn(usize) -> u32>(0x5b7160)(b);
    w32(b + 0x584, usize::from_str_radix(f[1], 16).unwrap());
    let ins: Vec<u64> = f[2].split(',').map(|x| u64::from_str_radix(x, 16).unwrap()).collect();
    for k in 1..11 { core::ptr::write_unaligned((b + 0x188b + 8 * k) as *mut u64, ins[if ins.len() == 1 { 0 } else { k - 1 }]); }
    let kl: Vec<&str> = f[3].split(' ').collect();
    let over = f.get(4).map(|o| o.split(',').filter(|x| !x.is_empty()).map(|x| {
        let (sl, r) = x.split_once('.').unwrap();
        let add = r.contains('+');
        let (n, v) = r.split_once(if add { '+' } else { '=' }).unwrap();
        (sl.parse().unwrap(), off(n), v.parse().unwrap(), add)
    }).collect()).unwrap_or_default();
    Side { block, pos, kind: kl[0].chars().next().unwrap(), level: kl[1].parse().unwrap(), over }
}
#[derive(Default, Clone)]
struct Tot { gf: u32, w: u32, d: u32, shots: u32, sot: u32, poss: u32, goals: [u32; 11], ps: [u32; 11], pa: [u32; 11], rating: [i64; 11], red: u32, off: u32 }

unsafe fn zeroed(n: usize) -> usize { let r = VirtualAlloc(0, n, 0x3000, 0x40); assert!(r != 0); r }

fn main() {
    unsafe {
        core::arch::asm!("fldcw word ptr [{}]", in(reg) &0x27fu16);
        map_image();
        AddVectoredExceptionHandler(1, on_exc);
        fill_imports();
        ddraw::standalone::install(not_ported, data::IMPORT_DIRECTORY);
        for (a, f) in [(0x9671bcusize, n1 as *const () as usize), (0x9671c0, n1 as *const () as usize), (0x9671c4, n2 as *const () as usize), (0x9671c8, n0 as *const () as usize), (0x9671d0, n1 as *const () as usize)] { w32(a, f); }
        w32(0x9671d4, msgbox as *const () as usize);
        w32(0x9671f0, no_message as *const () as usize); // nothing to pump: no window
        fora::install();
        w32(0xde4400, GetProcessHeap()); w32(0xde4404, 1);
        let h = |a: usize, f: usize| ddraw::standalone::hook(a, f);
        for a in [0x53b900, 0x5409b0, 0x547d30, 0x547d60, 0x547840, 0x547810, 0x547790, 0x5477d0, 0x53ce90, 0x6d1cc0, 0x540490, 0x84b8b0] { h(a, c0 as *const () as usize); }
        h(0x6d0980, t4_0 as *const () as usize);
        h(0x757da0, t5_0 as *const () as usize);
        h(0x6be120, t1_0 as *const () as usize);
        h(0x6d4b70, t3_0 as *const () as usize);
        h(0x735780, t1_0 as *const () as usize);
        h(0x6d4a20, t0_0 as *const () as usize);
        h(0x601070, t2_0 as *const () as usize);
        h(0x94627a, c0 as *const () as usize);
        h(0x600a50, c1 as *const () as usize);
        for a in [0x62c3d0, 0x62ed70, 0x62ece0, 0x62ec00, 0x62c400, 0x4cf5a0, 0x5fd210, 0x5fd480, 0x69eb50] { h(a, t1_0 as *const () as usize); }
        for a in [0x8b1750, 0x4cf5f0, 0x923970] { h(a, t2_0 as *const () as usize); }
        h(0x923630, t1_0 as *const () as usize);
        h(0x6e1090, t1_0 as *const () as usize);
        h(0x62c590, condition as *const () as usize);
        h(0x897590, captain as *const () as usize);
        h(0x923010, weather as *const () as usize);
        h(0x6df460, mentality as *const () as usize);
        h(0x8982b0, no_row as *const () as usize);
        h(0x53b640, kits as *const () as usize);
        h(0x6d6f70, t7_0 as *const () as usize);
        h(0x6db500, man_init as *const () as usize);

        // the world: two clubs, 40 players, two human managers (ids at the end of the staff table)
        STAFF = zeroed(COUNT * 110);
        let sheets = zeroed(40 * 70 + 200);
        let clubs = zeroed(2 * 0x245);
        let misc = zeroed(0x10000);
        let nation = misc + 0x100;
        let comp = misc + 0x1000;
        w16(comp + 0x69, 15); w32(comp, 1); w32(comp + 0x5d, nation);
        for a in [0xae1050, 0xb63c98, 0xde1d08, 0xde2f74, 0xae23ec, 0xae23b4] { w32(a, misc + 0x4000); }
        w32(0xae2364, COUNT); w32(0xae23bc, STAFF); w32(0xae2d0c, zeroed(COUNT * 0x4f));
        w32(0xae23b4, clubs);
        w16(0xae2c90, 200); w16(0xae2c92, 2001);
        w8(0xa5a390, 1);
        for i in 0..COUNT {
            let s = STAFF + i * 110;
            w32(s, i); w16(s + 0x18, 26); w32(s + 0x1a, nation);
            for o in 0x56..=0x5d { w8(s + o, 12); }
            w8(s + 0x5d, 15);
            w32(s + 0x39, clubs + (i / 20 % 2) * 0x245);
            w16(s + 0x3e, 1); w16(s + 0x40, 1998);
            w32(s + 0x65, misc + 0x6000);
            if i < 40 { w32(s + 0x61, sheets + i * 70); }
            if i >= COUNT - 16 { w8(s + 0x5f, 1); }
        }
        for c in 0..2 {
            let p = clubs + c * 0x245;
            w32(p, c); w32(p + 0x53, nation); w16(p + 0x80, 5000); w32(p + 0xcf, STAFF + (COUNT - 16 + c) * 110);
            for o in [0x83, 0x87, 0x8b, 0x8f, 0x93, 0x97] { w32(p + o, misc + 0x7000); }
        }
        let game = misc + 0x8000;
        for o in 4..0x40 { w8(misc + 0x9000 + o, 10); }
        w16(misc + 0x9000 + 0x1e, 150);
        let m = zeroed(0x20000);
        let talk = zeroed(0x4000);
        let seed: unsafe extern "C" fn(u32) = core::mem::transmute(0x90d0a0usize);
        let init: unsafe extern "thiscall" fn(usize, usize, u32, usize, u32) -> u32 = core::mem::transmute(0x6b7f20usize);
        let run: unsafe extern "thiscall" fn(usize, i32) -> u32 = core::mem::transmute(0x6b98c0usize);
        let build: unsafe extern "thiscall" fn(usize) -> usize = core::mem::transmute(0x6b7e50usize);
        let out = std::io::stdout();
        for line in std::io::stdin().lock().lines() {
            let line = line.unwrap();
            let line = line.trim();
            if line.is_empty() { continue; }
            // id;n;seed;sideA;sideB
            let f: Vec<&str> = line.split(';').collect();
            let (n, sd): (u32, u32) = (f[1].parse().unwrap(), f[2].parse().unwrap());
            let sides = [parse(f[3]), parse(f[4])];
            let mut tot = [Tot::default(), Tot::default()];
            seed(sd);
            for g in 0..n {
                let home = (g & 1) as usize; // which team is at home
                for l in 0..2 {
                    let s = &sides[l ^ home];
                    TACT[l] = s.block.as_ptr() as usize;
                    for k in 0..11 {
                        let mut a = sheet(s.pos[k], s.kind, s.level);
                        for &(sl, o, v, add) in &s.over { if sl == k { if add { a[o] = (a[o] + v).min(20) } else { a[o] = v; if o == 5 { a[6] = 0 } } } }
                        a[..4].copy_from_slice(&((l * 20 + k) as u32).to_le_bytes());
                        core::ptr::copy_nonoverlapping(a.as_ptr(), (sheets + (l * 20 + k) * 70) as *mut u8, 70);
                    }
                }
                core::ptr::write_bytes(game as *mut u8, 0, 0x4f);
                w32(game, usize::MAX - 1); w32(game + 4, usize::MAX); w32(game + 8, usize::MAX); w32(game + 0xc, 0); w32(game + 0x10, 1);
                w32(game + 0x14, comp); w32(game + 0x1c, clubs); w32(game + 0x20, clubs + 0x245);
                w16(game + 0x28, 2001); w16(game + 0x2a, 200); w16(game + 0x2c, 2001); w16(game + 0x2e, 0xffff);
                w8(game + 0x40, 1); w8(game + 0x41, 1);
                for o in 0x43..=0x4c { w8(game + o, 0xff); }
                core::ptr::write_bytes(m as *mut u8, 0, 0xf640);
                build(m);
                init(m, game, 0, talk, 0);
                w32(m + 0xf5b2 + 4, misc + 0x9000); w16(m + 0xf5b2 + 8, 0x1a5e);
                if r8(m) != 0 { println!("quick mode!"); std::process::exit(4); }
                let mut steps = 0;
                loop {
                    let r = run(m, 1) as u8;
                    steps += 1;
                    if r == 2 { break; }
                    if r == 8 || steps > 20000 { println!("ODD end r={} steps={} clock={}", r, steps, r16(m + 0x1a2)); break; }
                }
                let goals = |l: usize| r8(game + 0x43 + l) as u32;
                for l in 0..2 {
                    let t = &mut tot[l ^ home];
                    t.gf += goals(l);
                    if goals(l) > goals(1 - l) { t.w += 1 } else if goals(l) == goals(1 - l) { t.d += 1 }
                    for k in 0..11 {
                        let p = m + 0x4796 + 0x22d8 * l + 0x1be * k;
                        t.shots += r8(p + 0xa) as u32; t.sot += r8(p + 0xb) as u32;
                        t.goals[k] += r8(p + 0xc) as u32; t.ps[k] += r8(p + 1) as u32; t.pa[k] += r8(p + 0x10) as u32;
                        t.rating[k] += r16(p + 0x35) as i64; t.red += r8(p + 0x16) as u32;
                        if (r8(p + 0x19) as i8) < 0 { t.off += 1 }
                    }
                }
            }
            let j = |v: &[u32]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",");
            let mut o = out.lock();
            let (a, b) = (&tot[0], &tot[1]);
            writeln!(o, "{};{};{};{};{};{};{};{};{};{};{};{};{};{};{};{};{}", f[0], n, a.w, a.d, b.w, a.gf, b.gf, a.shots, b.shots, a.sot, b.sot, j(&a.goals), j(&b.goals), j(&a.pa),
                a.rating.iter().map(|x| (x / n as i64).to_string()).collect::<Vec<_>>().join(","), j(&a.ps), format!("{},{},{},{}", a.red, b.red, a.off, b.off)).unwrap();
            o.flush().unwrap();
        }
    }
}
