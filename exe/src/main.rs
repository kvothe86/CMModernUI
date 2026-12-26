//! CM 01/02 as a standalone exe (docs/EXE_INDEPENDENTE.en.md): the Rust core without cm0102.exe at run time.
//!
//! The core reads the game's globals and calls its functions by their virtual addresses in cm0102.exe 3.9.68. So the
//! exe rebuilds that address space itself, before anything of the game runs:
//! 1. finds the original image's range (0x400000..`data::IMAGE_END`) free and writable: our own image covers it (the
//!    section `.orig`, see build.rs and engenharia-reversa/montar_exe.py), since Windows puts its own mappings there
//!    before any code of ours runs;
//! 2. copies the `.rdata`, `.data` and `.rsrc` values, written as Rust code (`data/`, generated and
//!    checked byte by byte by engenharia-reversa/dados_exe.py); the zeros and the `.bss` are the zeroed memory;
//! 3. fills `.text` with `int3`: no original code exists here, and reaching an unported routine stops with its address;
//! 4. fills the import table the way the Windows loader would (`DDRAW!DirectDrawCreate` is the core's own);
//! 5. installs the core's detours (`ddraw::standalone`): each ported routine is a `jmp` at its original address;
//! 6. runs the original start-up (`startup`), in its order, until the first routine that is not ported yet.
//!
//! The log is `ddraw.log` next to the exe, as with the DLL (the test tools read it).

#![windows_subsystem = "windows"]

mod data;
mod fora;
mod main_loop;

use core::ffi::c_void;

use cm0102_base::registro::linha;

const IMAGE_BASE: usize = ddraw::standalone::IMAGE_BASE;
/// The original `.text` (0x401000, 0x5650e5 bytes, rounded to the page).
const TEXT: (usize, usize) = (0x40_1000, 0x96_7000);
/// Exit code when the game reaches code that is not ported yet (the comparator tells it from a crash).
pub const EXIT_NOT_PORTED: i32 = 3;

const MEM_COMMIT: usize = 0x1000;
const PAGE_EXECUTE_READWRITE: usize = 0x40;
/// What the loader gives an image's writable section.
const PAGE_EXECUTE_WRITECOPY: usize = 0x80;
const EXCEPTION_BREAKPOINT: u32 = 0x8000_0003;
const EXCEPTION_CONTINUE_SEARCH: i32 = 0;
const EXCEPTION_CONTINUE_EXECUTION: i32 = -1;

#[link(name = "kernel32")]
extern "system" {
    fn VirtualQuery(address: *const c_void, info: *mut c_void, size: usize) -> usize;
    fn LoadLibraryA(name: *const u8) -> *mut c_void;
    fn GetProcAddress(module: *mut c_void, name: *const u8) -> *mut c_void;
    fn GetModuleFileNameA(module: *mut c_void, name: *mut u8, size: u32) -> u32;
    fn FindResourceA(module: *mut c_void, name: usize, kind: usize) -> *mut c_void;
    fn AddVectoredExceptionHandler(first: u32, handler: unsafe extern "system" fn(*mut [usize; 2]) -> i32) -> *mut c_void;
}

#[link(name = "user32")]
extern "system" {
    fn MessageBoxA(hwnd: *mut c_void, text: *const u8, caption: *const u8, kind: u32) -> i32;
    fn SetProcessDPIAware() -> i32;
}

/// The game counts in the monitor's own pixels, on every monitor: otherwise Windows stretches the finished picture where
/// its scaling is 125% or more. Before any window; the first call is there since Windows 10 1703.
unsafe fn real_pixels() {
    let f = GetProcAddress(LoadLibraryA(c"user32.dll".as_ptr() as *const u8), c"SetProcessDpiAwarenessContext".as_ptr() as *const u8);
    let per_monitor: Option<unsafe extern "system" fn(isize) -> i32> = core::mem::transmute(f);
    if !per_monitor.is_some_and(|f| f(-4) != 0) {
        SetProcessDPIAware();
    }
}

fn main() {
    ddraw::options::load();
    unsafe {
        real_pixels();
        if let Err(e) = map_image() {
            fatal(&e);
        }
        AddVectoredExceptionHandler(1, on_exception);
        let (dlls, functions) = fill_imports();
        ddraw::heap_check::install();
        linha(&format!("exe: original image mapped at {:#x}..{:#x} ({}); {} imports from {} DLLs", IMAGE_BASE, data::IMAGE_END,
            if mode_1080() { "1920 x 1080" } else { "800 x 600" }, functions, dlls));
        // the resources are the original's, at its address, through the directory entry montar_exe.py points there
        let found = |name: usize, kind: usize| !FindResourceA(IMAGE_BASE as *mut c_void, name, kind).is_null();
        if !(found(102, 14) && found(101, 12)) {
            fatal("this exe does not find the original's resources (icon 102, cursor 101): build it with engenharia-reversa/montar_exe.py");
        }
        explore_init();
        ddraw::standalone::install(not_ported, data::IMPORT_DIRECTORY);
        fora::install();
        main_loop::install();
        explore_arm();
        linha("exe: detours installed; original start-up");
        startup();
    }
}

/// Steps 1 to 3: the original image's range (the `.orig` section montar_exe.py adds to our image), its data, and `int3`
/// over the code.
unsafe fn map_image() -> Result<(), String> {
    // the range may come in more than one region (the loader treats the resource directory's pages apart)
    let mut at = TEXT.0;
    while at < data::IMAGE_END {
        let mut m = [0usize; 7]; // MEMORY_BASIC_INFORMATION: base, allocation base, protect, size, state, protect, type
        VirtualQuery(at as *const c_void, m.as_mut_ptr() as *mut c_void, 28);
        if m[4] != MEM_COMMIT || !matches!(m[5], PAGE_EXECUTE_READWRITE | PAGE_EXECUTE_WRITECOPY) {
            return Err(format!("this exe has no writable original range at {:#x}..{:#x} (at {:#x}: state {:#x}, protection {:#x}): \
                build it with engenharia-reversa/montar_exe.py", TEXT.0, data::IMAGE_END, at, m[4], m[5]));
        }
        at = m[0] + m[3];
    }
    core::ptr::write_bytes(TEXT.0 as *mut u8, 0xcc, TEXT.1 - TEXT.0);
    for part in data::parts() {
        for &(va, bytes) in part {
            core::ptr::copy_nonoverlapping(bytes.as_ptr(), va as *mut u8, bytes.len());
        }
    }
    // the immediates of the original's code that the engine reads as data (the 800x600 portable exe's values)
    for &(at, bytes) in data::TEXT_READS {
        *(at as *mut [u8; 4]) = bytes;
    }
    // the 1080 mode (this exe's file name has "1080", as cm0102-1080.exe): the bytes that exe has differently
    if mode_1080() {
        for &(at, bytes) in data::TEXT_READS_1080.iter().chain(data::DATA_1080.iter()) {
            core::ptr::copy_nonoverlapping(bytes.as_ptr(), at as *mut u8, bytes.len());
        }
        // 1680 x 1050: the same layout, with the other width and height wherever the screen size stands
        if ddraw::options::on(ddraw::options::Opt::Resolution1680) {
            for &(at, _) in data::TEXT_READS_1080 {
                let v = core::ptr::read_unaligned(at as *const u32);
                if let Some(k) = [1920, 1919, 1080, 1079].iter().position(|&x| x == v) {
                    core::ptr::write_unaligned(at as *mut u32, [1680, 1679, 1050, 1049][k]);
                }
            }
        }
    }
    // the import thunks: `jmp dword ptr [slot]`
    for &(at, slot) in data::IMPORT_THUNKS {
        *(at as *mut [u8; 2]) = [0xff, 0x25];
        core::ptr::write_unaligned((at + 2) as *mut u32, slot as u32);
    }
    Ok(())
}

/// The big layout (1920 x 1080, or 1680 x 1050 with its option), or 800 x 600: the game's option (read once, before the image is mapped).
fn mode_1080() -> bool {
    static MODE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *MODE.get_or_init(|| ddraw::options::on(ddraw::options::Opt::Resolution1080) || ddraw::options::on(ddraw::options::Opt::Resolution1680))
}

/// Step 4: the original's import table, filled as the Windows loader does. Returns (DLLs, functions).
unsafe fn fill_imports() -> (usize, usize) {
    let mut desc = data::IMPORT_DIRECTORY;
    let (mut dlls, mut functions) = (0, 0);
    while core::ptr::read_unaligned((desc + 12) as *const u32) != 0 {
        let name = IMAGE_BASE + core::ptr::read_unaligned((desc + 12) as *const u32) as usize;
        let dll_name = cstr(name);
        // never DDRAW.dll: in a game folder that is our ddraw.dll, which would hook this process as if it were cm0102.exe
        let video = dll_name.eq_ignore_ascii_case("DDRAW.dll");
        let module = if video { core::ptr::null_mut() } else { LoadLibraryA(name as *const u8) };
        let names = IMAGE_BASE + core::ptr::read_unaligned(desc as *const u32) as usize;
        let iat = IMAGE_BASE + core::ptr::read_unaligned((desc + 16) as *const u32) as usize;
        let mut i = 0;
        loop {
            let thunk = core::ptr::read_unaligned((names + i * 4) as *const u32) as usize;
            if thunk == 0 {
                break;
            }
            let address = if video {
                // the game's video is the core's own DirectDraw (cm0102-base/video.rs), as with the DLL
                ddraw::DirectDrawCreate as *const () as usize
            } else if module.is_null() {
                0
            } else if thunk & 0x8000_0000 != 0 {
                GetProcAddress(module, (thunk & 0xffff) as *const u8) as usize
            } else {
                GetProcAddress(module, (IMAGE_BASE + thunk + 2) as *const u8) as usize
            };
            if address == 0 {
                linha(&format!("exe: import {}!{} not found", dll_name, if thunk & 0x8000_0000 != 0 { format!("#{}", thunk & 0xffff) } else { cstr(IMAGE_BASE + thunk + 2) }));
            }
            core::ptr::write_unaligned((iat + i * 4) as *mut u32, address as u32);
            i += 1;
        }
        functions += i;
        dlls += 1;
        desc += 20;
    }
    (dlls, functions)
}

/// Step 6: the original entry point (`WinMainCRTStartup`, 0x947a13), which is the C runtime in Rust (`vc6crt.rs`):
/// its start-up, then `WinMain` (0x68d370) and `exit`. Called through the original address, as Windows would.
unsafe fn startup() -> ! {
    let entry: unsafe extern "C" fn() = core::mem::transmute(0x947a13usize);
    entry();
    fatal("the entry point returned")
}

/// The exploration mode (diagnosis only, `CM_EXPLORAR` = the path of the function map, functions.tsv): the exe takes
/// the original's `.text` from the exe next to it (cm0102-portatil.exe, or cm0102-1080.exe in the 1080 mode: the exes of the DLL career) before the hooks
/// are written, then puts an `int3` on the first byte of every routine the hooks left to the original; the first time
/// the game reaches one, the byte goes back, the routine is logged ("exe: explore") and the game goes on. One career
/// lists everything still missing and can be compared with the DLL's. The product never runs this way: without the
/// variable the `.text` is all `int3` and the exe stops at the first unported routine.
struct Explore {
    original: Vec<u8>,
    starts: Vec<usize>,
    armed: std::collections::HashMap<usize, u8>,
}

static mut EXPLORE: Option<Explore> = None;

/// Before the hooks: the original `.text` over the `int3`.
unsafe fn explore_init() {
    let Ok(map) = std::env::var("CM_EXPLORAR") else { return };
    // out of the environment before the C runtime copies it to the heap (one more variable moves the game's heap)
    std::env::remove_var("CM_EXPLORAR");
    let Ok(text) = std::fs::read_to_string(&map) else { return fatal(&format!("explore: no function map at {}", map)) };
    let mut starts: Vec<usize> = text.lines().skip(1)
        .filter_map(|l| l.split('\t').next().and_then(|a| usize::from_str_radix(a.trim_start_matches("0x"), 16).ok()))
        .filter(|a| (TEXT.0..TEXT.1).contains(a)).collect();
    starts.sort_unstable();
    starts.dedup();
    let name = if mode_1080() { "cm0102-1080.exe" } else { "cm0102-portatil.exe" }; // the DLL career's exe
    let Ok(original) = std::fs::read(name) else { return fatal(&format!("explore: {} not found in the game folder", name)) };
    // CM_EXPLORAR_FAIXA = lo-hi (hex): only that part of the original `.text` (to find, by halving, the code bytes the
    // engine reads as data that the generated data lack: outside the range the `.text` stays as in the product)
    let (lo, hi) = std::env::var("CM_EXPLORAR_FAIXA").ok()
        .and_then(|f| f.split_once('-').map(|(a, b)| (usize::from_str_radix(a.trim_start_matches("0x"), 16), usize::from_str_radix(b.trim_start_matches("0x"), 16))))
        .and_then(|(a, b)| Some((a.ok()?.max(TEXT.0), b.ok()?.min(TEXT.1))))
        .unwrap_or(TEXT);
    std::env::remove_var("CM_EXPLORAR_FAIXA");
    core::ptr::copy_nonoverlapping(original[lo - IMAGE_BASE..].as_ptr(), lo as *mut u8, hi - lo);
    linha(&format!("exe: explore mode: original code from {} ({:#x}..{:#x})", name, lo, hi));
    EXPLORE = Some(Explore { original, starts, armed: std::collections::HashMap::new() });
}

/// After the hooks: an `int3` on each routine start still holding the original's first byte.
unsafe fn explore_arm() {
    let Some(e) = (*core::ptr::addr_of_mut!(EXPLORE)).as_mut() else { return };
    let thunks: std::collections::HashSet<usize> = data::IMPORT_THUNKS.iter().map(|&(a, _)| a).collect();
    for &a in &e.starts {
        let b = e.original[a - IMAGE_BASE];
        // still the original's first 5 bytes (a hook writes a 5-byte jump there); the import thunks are ours
        let same = core::slice::from_raw_parts(a as *const u8, 5) == &e.original[a - IMAGE_BASE..a - IMAGE_BASE + 5];
        if same && b != 0xcc && !thunks.contains(&a) {
            e.armed.insert(a, b);
            *(a as *mut u8) = 0xcc;
        }
    }
    linha(&format!("exe: explore: {} routines still with the original code", e.armed.len()));
}

/// An armed routine reached: its byte back, logged; false when not exploring or not an armed start.
unsafe fn explore(address: usize, context: usize) -> bool {
    let Some(e) = (*core::ptr::addr_of_mut!(EXPLORE)).as_mut() else { return false };
    let Some(b) = e.armed.remove(&address) else { return false };
    *(address as *mut u8) = b;
    let esp = core::ptr::read_unaligned((context + 0xc4) as *const usize);
    linha(&format!("exe: explore: original routine {:#x}, return address {:#x}", address, *(esp as *const usize)));
    true
}

/// An `int3` inside the original `.text`: the game reached code that is not ported.
unsafe extern "system" fn on_exception(info: *mut [usize; 2]) -> i32 {
    let record = (*info)[0] as *const u32;
    let code = *record;
    let address = *(record.add(3)) as usize; // EXCEPTION_RECORD.ExceptionAddress
    if code == EXCEPTION_BREAKPOINT && (TEXT.0..TEXT.1).contains(&address) && explore(address, (*info)[1]) {
        return EXCEPTION_CONTINUE_EXECUTION;
    }
    if code == EXCEPTION_BREAKPOINT && (TEXT.0..TEXT.1).contains(&address) {
        // the int3 is the routine's first byte, so the caller's return address is on top of the stack
        let context = (*info)[1] as *const u8;
        let esp = core::ptr::read_unaligned(context.add(0xc4) as *const usize);
        linha(&format!("exe: called from {:#x} (stack {:#x})", *(esp as *const usize), esp));
        not_ported(address, false);
    }
    EXCEPTION_CONTINUE_SEARCH
}

unsafe fn not_ported(address: usize, fallback: bool) -> ! {
    let text = if fallback {
        format!("The routine at {:#x} reached a branch that still runs the original code (original_fn), which does not exist in the standalone exe.", address)
    } else {
        format!("The game reached the routine at {:#x}, which is not ported to Rust yet.", address)
    };
    linha(&format!("exe: STOP {}", text));
    if !cm0102_base::apresentacao::oculto() {
        let t = format!("{}\n\nThe game stops here (see ddraw.log).\0", text);
        MessageBoxA(core::ptr::null_mut(), t.as_ptr(), b"CM 01/02 (Rust)\0".as_ptr(), 0x10);
    }
    std::process::exit(EXIT_NOT_PORTED)
}

fn fatal(text: &str) -> ! {
    linha(&format!("exe: FATAL {}", text));
    if !cm0102_base::apresentacao::oculto() {
        let t = format!("{}\0", text);
        unsafe { MessageBoxA(core::ptr::null_mut(), t.as_ptr(), b"CM 01/02 (Rust)\0".as_ptr(), 0x10) };
    }
    std::process::exit(2)
}

unsafe fn cstr(p: usize) -> String {
    let mut n = 0;
    while *((p + n) as *const u8) != 0 {
        n += 1;
    }
    String::from_utf8_lossy(core::slice::from_raw_parts(p as *const u8, n)).into_owned()
}
