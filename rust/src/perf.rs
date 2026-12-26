//! Time measurement of the game's phases (the performance work, branch `desempenho`): each `timed!` site adds its
//! elapsed time and call count to a slot; `report` writes the table to ddraw.log (`perf` lines, the most expensive
//! first). Always on: an `Instant` pair per call costs well under a microsecond.

use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::Mutex;

pub struct Slot {
    pub name: &'static str,
    nanos: AtomicU64,
    calls: AtomicU64,
    registered: std::sync::atomic::AtomicBool,
}

static SLOTS: Mutex<Vec<&'static Slot>> = Mutex::new(Vec::new());

impl Slot {
    pub const fn new(name: &'static str) -> Self {
        Slot { name, nanos: AtomicU64::new(0), calls: AtomicU64::new(0), registered: std::sync::atomic::AtomicBool::new(false) }
    }

    pub fn add(&'static self, nanos: u64) {
        if !self.registered.swap(true, Relaxed) {
            SLOTS.lock().unwrap_or_else(|e| e.into_inner()).push(self);
        }
        self.nanos.fetch_add(nanos, Relaxed);
        self.calls.fetch_add(1, Relaxed);
    }
}

/// Times an expression into a named slot.
#[macro_export]
macro_rules! timed {
    ($name:expr, $e:expr) => {{
        static SLOT: $crate::perf::Slot = $crate::perf::Slot::new($name);
        let t0 = std::time::Instant::now();
        let r = $e;
        SLOT.add(t0.elapsed().as_nanos() as u64);
        r
    }};
}

/// The table: name, seconds, calls, ms per call, the most expensive first.
pub fn table() -> Vec<(&'static str, f64, u64)> {
    let slots = SLOTS.lock().unwrap_or_else(|e| e.into_inner());
    let mut v: Vec<_> = slots.iter().map(|s| (s.name, s.nanos.load(Relaxed) as f64 / 1e9, s.calls.load(Relaxed))).collect();
    v.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(core::cmp::Ordering::Equal));
    v
}

/// Writes the table to ddraw.log under a heading.
pub fn report(heading: &str) {
    crate::registro::linha(&format!("perf {}", heading));
    for (name, secs, calls) in table() {
        let per = if calls > 0 { secs * 1000.0 / calls as f64 } else { 0.0 };
        crate::registro::linha(&format!("perf {:>10.3} s {:>9} calls {:>10.3} ms/call  {}", secs, calls, per, name));
    }
}

/// A slot by a name made at run time (one per distinct name; the name is kept for the whole run).
pub fn add_named(name: String, nanos: u64) {
    static NAMED: Mutex<Vec<&'static Slot>> = Mutex::new(Vec::new());
    let mut named = NAMED.lock().unwrap_or_else(|e| e.into_inner());
    let slot = match named.iter().find(|s| s.name == name) {
        Some(s) => *s,
        None => {
            let s: &'static Slot = Box::leak(Box::new(Slot::new(Box::leak(name.into_boxed_str()))));
            named.push(s);
            s
        }
    };
    drop(named);
    slot.add(nanos);
}

/// Seconds since the first call (the process's first perf report or `since_start` call).
pub fn since_start() -> u64 {
    seconds() as u64
}

/// The same in seconds with fractions.
pub fn seconds() -> f64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START.get_or_init(std::time::Instant::now).elapsed().as_secs_f64()
}

// ---------- the sampling profiler (CM_PERFIL=1) ----------
//
// A thread wakes every millisecond, suspends the game's thread, reads its EIP and resumes it; `report_samples` writes
// the most frequent addresses (`perfil <count> <eip>`), which engenharia-reversa/perfil.py turns into function names
// with the linker's map. Diagnosis only: it changes nothing in the game.

#[repr(C, align(16))]
struct Context([u8; 0x2cc]);

#[link(name = "kernel32")]
extern "system" {
    fn GetCurrentThread() -> isize;
    fn GetCurrentProcess() -> isize;
    fn DuplicateHandle(sp: isize, sh: isize, tp: isize, th: *mut isize, access: u32, inherit: i32, options: u32) -> i32;
    fn SuspendThread(h: isize) -> u32;
    fn ResumeThread(h: isize) -> u32;
    fn GetThreadContext(h: isize, c: *mut Context) -> i32;
}

static SAMPLES: Mutex<Option<std::collections::HashMap<u32, u32>>> = Mutex::new(None);
/// The same samples by the last three routines on the stack that called: the words that point right after a call.
static CALLERS: Mutex<Option<std::collections::HashMap<[u32; 3], u32>>> = Mutex::new(None);

/// The code of this exe.
fn own_code() -> std::ops::Range<u32> {
    extern "system" { fn GetModuleHandleW(name: *const u16) -> usize; }
    unsafe {
        let base = GetModuleHandleW(std::ptr::null());
        let pe = base + *((base + 0x3c) as *const u32) as usize;
        let start = base as u32 + *((pe + 0x2c) as *const u32);
        start..start + *((pe + 0x1c) as *const u32)
    }
}

/// Starts the sampler on the calling thread (the game's), once, when CM_PERFIL is set.
pub fn start_sampler() {
    static STARTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if std::env::var_os("CM_PERFIL").is_none() || STARTED.swap(true, Relaxed) {
        return;
    }
    let mut h: isize = 0;
    unsafe {
        if DuplicateHandle(GetCurrentProcess(), GetCurrentThread(), GetCurrentProcess(), &mut h, 0, 0, 2) == 0 {
            return;
        }
    }
    *SAMPLES.lock().unwrap_or_else(|e| e.into_inner()) = Some(std::collections::HashMap::new());
    *CALLERS.lock().unwrap_or_else(|e| e.into_inner()) = Some(std::collections::HashMap::new());
    let code = own_code();
    std::thread::spawn(move || loop {
        std::thread::sleep(std::time::Duration::from_millis(1));
        let mut c = Context([0; 0x2cc]);
        c.0[0..4].copy_from_slice(&0x10001u32.to_le_bytes()); // CONTEXT_CONTROL
        let mut stack = [0u32; 512]; // (read while the thread stands still, so no memory is asked for there)
        let eip = unsafe {
            if SuspendThread(h) == u32::MAX {
                return;
            }
            let ok = GetThreadContext(h, &mut c);
            if ok != 0 {
                let esp = u32::from_le_bytes(c.0[0xc4..0xc8].try_into().unwrap());
                let room = (0x1000 - (esp & 0xfff)) / 4; // (to the end of the page, which is there)
                for k in 0..room.min(512) {
                    stack[k as usize] = *((esp + k * 4) as *const u32);
                }
            }
            ResumeThread(h);
            if ok == 0 { continue; }
            u32::from_le_bytes(c.0[0xb8..0xbc].try_into().unwrap())
        };
        if let Some(m) = SAMPLES.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
            *m.entry(eip).or_insert(0) += 1;
        }
        let after_call = |a: &u32| code.contains(&a.wrapping_sub(6)) && unsafe { *((a - 5) as *const u8) == 0xe8 || *((a - 6) as *const u8) == 0xff || *((a - 2) as *const u8) == 0xff };
        let mut chain = [0; 3];
        for (to, a) in chain.iter_mut().zip(stack.into_iter().filter(after_call)) {
            *to = a;
        }
        if let Some(m) = CALLERS.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
            *m.entry(chain).or_insert(0) += 1;
        }
    });
}

/// Writes the 400 most sampled addresses to ddraw.log (`perfil <count> <eip>`).
pub fn report_samples() {
    let guard = SAMPLES.lock().unwrap_or_else(|e| e.into_inner());
    let Some(m) = guard.as_ref() else { return };
    let mut v: Vec<_> = m.iter().map(|(&e, &n)| (n, e)).collect();
    v.sort_unstable_by(|a, b| b.cmp(a));
    let total: u32 = v.iter().map(|x| x.0).sum();
    crate::registro::linha(&format!("perfil total {}", total));
    for (n, e) in v.into_iter().take(1500) {
        crate::registro::linha(&format!("perfil {} {:#x}", n, e));
    }
    let guard = CALLERS.lock().unwrap_or_else(|e| e.into_inner());
    let mut v: Vec<_> = guard.iter().flatten().map(|(&c, &n)| (n, c)).collect();
    v.sort_unstable_by(|a, b| b.cmp(a));
    for (n, [a, b, c]) in v.into_iter().take(1500) {
        crate::registro::linha(&format!("callers {n} {a:#x} {b:#x} {c:#x}"));
    }
}
