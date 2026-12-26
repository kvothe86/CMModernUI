//! Diagnosis (`CM_HEAPCHECK=1`, the standalone exe): 16 known bytes after every block of the game's heap, looked at when
//! the block is freed and, for all blocks, every `EVERY` allocations. The first damaged block goes into the log with its
//! size and who asked for it, and the game stops. A freed block is filled with 0xdd and kept for `KEEP` bytes of later
//! frees: a pointer read from it is no address, and a write into it is seen when it is let go.
//! `CM_HEAPCHECK=2`: also every new block (not `calloc`'s) and what `realloc` adds is filled with 0xcd: a value that is
//! read before it is written shows (a test run gets zeroes there, a real game whatever was in that memory).

use crate::registro::linha;
use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;

const MARK: [u8; 16] = [0xfd; 16];
const EVERY: usize = 512;
const KEEP: usize = 100 << 20;
const GONE: u8 = 0xdd;

type Alloc = unsafe extern "system" fn(usize, u32, usize) -> usize;
type Free = unsafe extern "system" fn(usize, u32, usize) -> i32;
type ReAlloc = unsafe extern "system" fn(usize, u32, usize, usize) -> usize;

/// The four imports: `HeapAlloc`, `HeapFree`, `HeapReAlloc`, `HeapSize`.
const SLOTS: [usize; 4] = [0x967154, 0x96715c, 0x967160, 0x9670dc];

struct Blocks {
    real: [usize; 4],
    all: HashMap<usize, (usize, [usize; 8])>,
    count: usize,
    /// Freed, not given back yet: address, size, who asked for it, who freed it.
    gone: VecDeque<(usize, usize, [usize; 8], [usize; 8])>,
    kept: usize,
}

static BLOCKS: Mutex<Option<Blocks>> = Mutex::new(None);

static FILL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn fills() -> bool {
    FILL.load(std::sync::atomic::Ordering::Relaxed)
}

/// New memory, `n` bytes at `p` that nobody wrote yet.
pub unsafe fn fresh(p: usize, n: usize) {
    if p != 0 && fills() {
        core::ptr::write_bytes(p as *mut u8, 0xcd, n);
    }
}

pub unsafe fn install() {
    let how = std::env::var("CM_HEAPCHECK").unwrap_or_default();
    if how != "1" && how != "2" {
        return;
    }
    FILL.store(how == "2", std::sync::atomic::Ordering::Relaxed);
    let real = SLOTS.map(|s| *(s as *const usize));
    *BLOCKS.lock().unwrap() = Some(Blocks { real, all: HashMap::new(), count: 0, gone: VecDeque::new(), kept: 0 });
    for (slot, f) in SLOTS.into_iter().zip([alloc as *const () as usize, free as *const () as usize, realloc as *const () as usize, size as *const () as usize]) {
        *(slot as *mut usize) = f;
    }
    linha("heap check: on");
}

/// Code addresses on the stack above here: this exe's.
unsafe fn callers() -> [usize; 8] {
    let probe = 0u32;
    let (mut at, mut out, mut n) = (&probe as *const u32 as usize, [0; 8], 0);
    for _ in 0..200 {
        at += 4;
        if at & 0xfff == 0 && crate::vc6crt::probe_read4(at) == 0 {
            break; // (the top of the stack)
        }
        let v = *(at as *const usize);
        if (0x1400000..0x2600000).contains(&v) {
            out[n] = v;
            n += 1;
            if n == 8 {
                break;
            }
        }
    }
    out
}

unsafe fn whole(p: usize, n: usize) -> bool {
    core::slice::from_raw_parts((p + n) as *const u8, 16) == MARK
}

unsafe fn damaged(p: usize, n: usize, from: [usize; 8], seen: &str) -> ! {
    linha(&format!("heap check: block {:#x} of {:#x} bytes is written past its end ({}), after it {:02x?}; asked for by {:x?}; now {:x?}",
        p, n, seen, core::slice::from_raw_parts((p + n) as *const u8, 16), from, callers()));
    std::process::exit(77)
}

unsafe extern "system" fn alloc(h: usize, flags: u32, n: usize) -> usize {
    let mut g = BLOCKS.lock().unwrap();
    let b = g.as_mut().unwrap();
    b.count += 1;
    if b.count % EVERY == 0 {
        for (&p, &(n, from)) in &b.all {
            if !whole(p, n) {
                damaged(p, n, from, "at a look");
            }
        }
    }
    let p = core::mem::transmute::<usize, Alloc>(b.real[0])(h, flags, n + 16);
    if p != 0 {
        core::ptr::copy_nonoverlapping(MARK.as_ptr(), (p + n) as *mut u8, 16);
        b.all.insert(p, (n, callers()));
    }
    p
}

unsafe extern "system" fn free(h: usize, flags: u32, p: usize) -> i32 {
    let mut g = BLOCKS.lock().unwrap();
    let b = g.as_mut().unwrap();
    if let Some((n, from)) = b.all.remove(&p) {
        if !whole(p, n) {
            damaged(p, n, from, "when freed");
        }
        core::ptr::write_bytes(p as *mut u8, GONE, n);
        b.gone.push_back((p, n, from, callers()));
        b.kept += n;
    } else {
        if let Some(&(_, n, from, by)) = b.gone.iter().find(|g| g.0 == p) {
            linha(&format!("heap check: block {:#x} of {:#x} bytes is freed twice; asked for by {:x?}, freed by {:x?}", p, n, from, by));
        }
        linha(&format!("heap check: {:#x} is freed but is no block; now {:x?}", p, callers()));
        std::process::exit(78);
    }
    while b.kept > KEEP {
        let (p, n, from, by) = b.gone.pop_front().unwrap();
        b.kept -= n;
        if let Some(at) = core::slice::from_raw_parts(p as *const u8, n).iter().position(|&c| c != GONE) {
            linha(&format!("heap check: block {:#x} of {:#x} bytes is written at +{:#x} after it was freed; asked for by {:x?}, freed by {:x?}", p, n, at, from, by));
            std::process::exit(79);
        }
        core::mem::transmute::<usize, Free>(b.real[1])(h, flags, p);
    }
    1
}

unsafe extern "system" fn realloc(h: usize, flags: u32, p: usize, n: usize) -> usize {
    let mut g = BLOCKS.lock().unwrap();
    let b = g.as_mut().unwrap();
    if let Some((n, from)) = b.all.remove(&p) {
        if !whole(p, n) {
            damaged(p, n, from, "when made larger");
        }
    }
    let q = core::mem::transmute::<usize, ReAlloc>(b.real[2])(h, flags, p, n + 16);
    if q != 0 {
        core::ptr::copy_nonoverlapping(MARK.as_ptr(), (q + n) as *mut u8, 16);
        b.all.insert(q, (n, callers()));
    }
    q
}

unsafe extern "system" fn size(_h: usize, _flags: u32, p: usize) -> usize {
    BLOCKS.lock().unwrap().as_ref().unwrap().all.get(&p).map_or(usize::MAX, |b| b.0)
}
