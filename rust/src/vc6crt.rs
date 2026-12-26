//! The game's C runtime (the single-threaded LIBC of Visual C++ 6 linked into cm0102.exe, 0x944c10..0x967000): the
//! start-up and the heap, rewritten for the standalone exe (docs/EXE_INDEPENDENTE.en.md §1.2).
//!
//! Everything works on the CRT's own globals, at their addresses in the original image, and calls Windows through the
//! original's import table, so the allocator of the simulation (`allocator.rs`, which swaps `HeapAlloc` and friends in
//! that table) sees the same requests as with the original CRT. Only the paths Windows 2000 and later take are here:
//! there the CRT picks the system heap (`__active_heap` = 1, `heap_select`), so `malloc` is a `HeapAlloc` of the CRT heap
//! rounded to 16 bytes; the small-block heaps of older systems (V5, V6) are refused with a message.
//!
//! - In the standalone exe every routine here is hooked at its original address (`install`) and the exe starts the game
//!   through [`win_main_crt_startup`], the original entry point.
//! - In the DLL nothing changes unless the game folder has `crt_rust.txt` (a file and not an environment variable: the
//!   CRT copies the environment into the heap). Then the entry point and the heap routines whose prologue can be
//!   hooked run here too: the proof that the start-up and the heap are faithful is the same career (and the same CRT
//!   globals, `crt: globals` in the log) with and without the file.

use core::sync::atomic::{AtomicBool, Ordering::Relaxed};

use crate::detours::Prologue;
use crate::registro::linha;

// ---------- the CRT's globals (VC6 names) ----------
const CRTHEAP: usize = 0xde4400; // _crtheap
const ACTIVE_HEAP: usize = 0xde4404; // __active_heap
const NEWMODE: usize = 0xde3008; // _newmode
const PNH_HEAP: usize = 0xde300c; // _pnhHeap (the new handler)
const ONEXIT_BEGIN: usize = 0xde4638; // __onexitbegin
const ONEXIT_END: usize = 0xde4634; // __onexitend
const C_EXIT_DONE: usize = 0xde2fd4; // _C_Exit_Done
const C_TERMINATION_DONE: usize = 0xde2fd0; // _C_Termination_Done
const EXITFLAG: usize = 0xde2fcc; // _exitflag (byte)
const XI: (usize, usize) = (0x9870a0, 0x9870b8); // C initializers
const XC: (usize, usize) = (0x987000, 0x98709c); // C++ constructors
const XP: (usize, usize) = (0x9870bc, 0x9870c4); // pre-terminators
const XT: (usize, usize) = (0x9870c8, 0x9870d0); // terminators
const FPINIT: usize = 0xad6c14; // _FPinit (-> _fpmath)
const CFLTCVT_TAB: usize = 0xad8da0; // _cfltcvt_tab[6]
const ADJUST_FDIV: usize = 0xde2f88; // _adjust_fdiv
const OSVER: usize = 0xde2f98; // _osver, _winver, _winmajor, _winminor (4 dwords)
const ACMDLN: usize = 0xde4628; // _acmdln
const AENVPTR: usize = 0xde2ff8; // _aenvptr
const PGMNAME: usize = 0xde314c; // _pgmname[260]
const PGMPTR: usize = 0xde2fc4; // _pgmptr
const ARGC: usize = 0xde2fa8; // __argc
const ARGV: usize = 0xde2fac; // __argv
const ENVIRON: usize = 0xde2fb4; // _environ
const ENV_INITIALIZED: usize = 0xde462c; // __env_initialized
const ENV_F_USE: usize = 0xde3250; // f_use of __crtGetEnvironmentStringsA
const ITIMESTART: usize = 0xde2ff0; // __itimestart (64 bits)
const NSTREAM: usize = 0xde42c0; // _nstream
const PIOB: usize = 0xde32bc; // __piob
const IOB: (usize, usize) = (0xad92c0, 0xad9540); // _iob[20], 0x20 bytes each
const PIOINFO: usize = 0xde42e0; // __pioinfo[]
const NHANDLE: usize = 0xde43e0; // _nhandle
const PREV_FILTER: usize = 0xde325c; // the unhandled exception filter before ours
const MBCTYPE_INITIALIZED: usize = 0xde4630; // __mbctype_initialized
const MBCODEPAGE: usize = 0xde4408; // __mbcodepage
const F_SYSTEM_SET: usize = 0xde3004; // fSystemSet of _setmbcp
const MBCTYPE: usize = 0xde4520; // _mbctype[257] (index c + 1)
const ISMBCODEPAGE: usize = 0xde441c; // __ismbcodepage
const MBLCID: usize = 0xde4624; // __mblcid
const MBULINFO: usize = 0xde4410; // __mbulinfo[3]
const MBCASEMAP: usize = 0xde4420; // _mbcasemap[256]
const CODE_PAGE_INFO: (usize, usize) = (0xad6c58, 0xad6d48); // __rgcode_page_info, 0x30 bytes each
const CTYPE_FLAGS: usize = 0xad6c50; // the 4 _mbctype flags of the code page ranges
const LC_CODEPAGE: usize = 0xde3058; // __lc_codepage
const LC_HANDLE_CTYPE: usize = 0xde3048; // __lc_handle[LC_CTYPE]
const PCTYPE: usize = 0xad8fda; // _ctype + 1 (word per character)
const GST_F_USE: usize = 0xde3258; // f_use of __crtGetStringTypeA
const LCMAP_F_USE: usize = 0xde303c; // f_use of __crtLCMapStringA

// ---------- Windows, through the original's import table ----------
const IAT_HEAP_CREATE: usize = 0x967110;
const IAT_HEAP_DESTROY: usize = 0x967114;
const IAT_HEAP_ALLOC: usize = 0x967154;
const IAT_HEAP_FREE: usize = 0x96715c;
const IAT_HEAP_REALLOC: usize = 0x967160;
const IAT_HEAP_SIZE: usize = 0x9670dc;
const IAT_GET_VERSION_EX_A: usize = 0x9670c8;
const IAT_GET_VERSION: usize = 0x96712c;
const IAT_GET_MODULE_FILE_NAME_A: usize = 0x96711c;
const IAT_GET_STARTUP_INFO_A: usize = 0x967134;
const IAT_GET_FILE_TYPE: usize = 0x967094;
const IAT_GET_STD_HANDLE: usize = 0x967098;
const IAT_SET_HANDLE_COUNT: usize = 0x96709c;
const IAT_GET_ENVIRONMENT_STRINGS_W: usize = 0x9670fc;
const IAT_GET_ENVIRONMENT_STRINGS: usize = 0x967084;
const IAT_FREE_ENVIRONMENT_STRINGS_W: usize = 0x967088;
const IAT_FREE_ENVIRONMENT_STRINGS_A: usize = 0x96708c;
const IAT_WIDE_CHAR_TO_MULTI_BYTE: usize = 0x9670d8;
const IAT_MULTI_BYTE_TO_WIDE_CHAR: usize = 0x9670ac;
const IAT_GET_COMMAND_LINE_A: usize = 0x9670cc;
const IAT_GET_MODULE_HANDLE_A: usize = 0x967138;
const IAT_GET_PROC_ADDRESS: usize = 0x9670b8;
const IAT_GET_SYSTEM_TIME_AS_FILE_TIME: usize = 0x967144;
const IAT_SET_UNHANDLED_EXCEPTION_FILTER: usize = 0x967074;
const IAT_GET_CURRENT_PROCESS: usize = 0x96716c;
const IAT_TERMINATE_PROCESS: usize = 0x967168;
const IAT_EXIT_PROCESS: usize = 0x967164;
const IAT_GET_CP_INFO: usize = 0x967128;
const IAT_GET_OEMCP: usize = 0x967120;
const IAT_GET_ACP: usize = 0x967124;
const IAT_GET_STRING_TYPE_W: usize = 0x9670d0;
const IAT_GET_STRING_TYPE_A: usize = 0x96707c;
const IAT_LCMAP_STRING_W: usize = 0x9670a4;
const IAT_LCMAP_STRING_A: usize = 0x9670a8;

/// The address in the import slot, as a function of type F.
pub(crate) unsafe fn iat<F: Copy>(slot: usize) -> F {
    let f = *(slot as *const usize);
    core::mem::transmute_copy(&f)
}

unsafe fn rd(a: usize) -> usize {
    *(a as *const usize)
}

unsafe fn wr(a: usize, v: usize) {
    *(a as *mut usize) = v;
}

unsafe fn rd8(a: usize) -> u8 {
    *(a as *const u8)
}

unsafe fn wr8(a: usize, v: u8) {
    *(a as *mut u8) = v;
}

unsafe fn strlen(p: usize) -> usize {
    let mut n = 0;
    while rd8(p + n) != 0 {
        n += 1;
    }
    n
}

// ---------- the heap ----------

/// Original: `_heap_init` (0x948aeb, cdecl): the CRT heap (`HeapCreate`, serialized only with threads) and the choice
/// of the heap implementation.
pub unsafe extern "C" fn heap_init(mtflag: u32) -> i32 {
    type HeapCreate = unsafe extern "system" fn(u32, usize, usize) -> usize;
    let h = iat::<HeapCreate>(IAT_HEAP_CREATE)((mtflag == 0) as u32, 0x1000, 0);
    wr(CRTHEAP, h);
    if h == 0 {
        return 0;
    }
    let active = heap_select();
    wr(ACTIVE_HEAP, active as usize);
    if active != 1 {
        // V6 (3) and V5 (2): the small-block heaps of Windows 95/98/NT 4, not ported
        type HeapDestroy = unsafe extern "system" fn(usize) -> i32;
        iat::<HeapDestroy>(IAT_HEAP_DESTROY)(h);
        stop("the C runtime picked a small-block heap (Windows before 2000), which is not ported");
    }
    1
}

/// Original: `__heap_select` (0x9489a3, cdecl): the system heap on Windows NT 5 and later. The other paths (the
/// `__MSVCRT_HEAP_SELECT` variable, the linker version of the exe) only run on older systems: they answer "not 1".
unsafe fn heap_select() -> u32 {
    let mut v = [0u32; 0x94 / 4];
    v[0] = 0x94;
    type GetVersionExA = unsafe extern "system" fn(*mut u32) -> i32;
    if iat::<GetVersionExA>(IAT_GET_VERSION_EX_A)(v.as_mut_ptr()) != 0 && v[4] == 2 && v[1] >= 5 {
        return 1;
    }
    3
}

/// Original: `malloc` (0x944e46, cdecl).
pub unsafe extern "C" fn malloc(size: usize) -> usize {
    nh_malloc(size, rd(NEWMODE) as u32)
}

/// Original: `_nh_malloc` (0x944e58, cdecl): `_heap_alloc`, and on failure the new handler while it says "try again".
pub unsafe extern "C" fn nh_malloc(size: usize, nh_flag: u32) -> usize {
    if size > 0xffff_ffe0 {
        return 0;
    }
    loop {
        let p = heap_alloc(size);
        if p != 0 || nh_flag == 0 {
            return p;
        }
        if callnewh(size) == 0 {
            return 0;
        }
    }
}

/// Original: `_heap_alloc` (0x944e84, cdecl), the system heap: the size rounded up to 16 bytes (0 counts as 1).
pub unsafe extern "C" fn heap_alloc(size: usize) -> usize {
    if crate::parallel::in_task() {
        let p = crate::parallel::task_alloc(size);
        crate::heap_check::fresh(p, size);
        return p;
    }
    let n = (size.max(1) + 15) & !15;
    type HeapAlloc = unsafe extern "system" fn(usize, u32, usize) -> usize;
    let p = iat::<HeapAlloc>(IAT_HEAP_ALLOC)(rd(CRTHEAP), if crate::simulation::target_date().is_some() { 8 } else { 0 }, n); // (a test run gets clean memory: every run reads the same)
    crate::heap_check::fresh(p, n);
    p
}

/// Original: `_callnewh` (0x94895b, cdecl): 1 if there is a new handler and it answered nonzero.
pub unsafe extern "C" fn callnewh(size: usize) -> i32 {
    let h = rd(PNH_HEAP);
    if h != 0 && core::mem::transmute::<usize, unsafe extern "C" fn(usize) -> i32>(h)(size) != 0 {
        return 1;
    }
    0
}

/// Original: `free` (0x9452ca, cdecl).
pub unsafe extern "C" fn free(p: usize) {
    if crate::parallel::task_free(p) {
        return;
    }
    if p != 0 {
        type HeapFree = unsafe extern "system" fn(usize, u32, usize) -> i32;
        iat::<HeapFree>(IAT_HEAP_FREE)(rd(CRTHEAP), 0, p);
    }
}

/// Original: `calloc` (0x945501, cdecl): `HEAP_ZERO_MEMORY`, the new handler as in `malloc`.
pub unsafe extern "C" fn calloc(count: usize, size: usize) -> usize {
    let total = count.wrapping_mul(size);
    if crate::parallel::in_task() {
        return crate::parallel::task_alloc(total);
    }
    let n = if total <= 0xffff_ffe0 { (total.max(1) + 15) & !15 } else { total };
    loop {
        if n <= 0xffff_ffe0 {
            type HeapAlloc = unsafe extern "system" fn(usize, u32, usize) -> usize;
            let p = iat::<HeapAlloc>(IAT_HEAP_ALLOC)(rd(CRTHEAP), 8, n);
            if p != 0 {
                return p;
            }
        }
        if rd(NEWMODE) == 0 || callnewh(n) == 0 {
            return 0;
        }
    }
}

/// Original: `realloc` (0x945667, cdecl): null is `malloc`, size 0 is `free`; otherwise `HeapReAlloc` rounded to 16.
pub unsafe extern "C" fn realloc(p: usize, size: usize) -> usize {
    if p != 0 && size != 0 && (crate::parallel::in_task() || crate::parallel::task_size(p).is_some()) {
        let q = malloc(size);
        if q != 0 {
            core::ptr::copy_nonoverlapping(p as *const u8, q as *mut u8, msize(p).min(size));
        }
        free(p);
        return q;
    }
    if p == 0 {
        return malloc(size);
    }
    if size == 0 {
        free(p);
        return 0;
    }
    let mut n = size;
    let had = if crate::heap_check::fills() { msize(p) } else { usize::MAX };
    loop {
        if n <= 0xffff_ffe0 {
            n = (n.max(1) + 15) & !15;
            type HeapReAlloc = unsafe extern "system" fn(usize, u32, usize, usize) -> usize;
            let r = iat::<HeapReAlloc>(IAT_HEAP_REALLOC)(rd(CRTHEAP), 0, p, n);
            if r != 0 {
                if n > had {
                    crate::heap_check::fresh(r + had, n - had);
                }
                return r;
            }
        }
        if rd(NEWMODE) == 0 || callnewh(n) == 0 {
            return 0;
        }
    }
}

/// Original: `_msize` (0x94bef1, cdecl).
pub unsafe extern "C" fn msize(p: usize) -> usize {
    if let Some(n) = crate::parallel::task_size(p) {
        return n;
    }
    type HeapSize = unsafe extern "system" fn(usize, u32, usize) -> usize;
    iat::<HeapSize>(IAT_HEAP_SIZE)(rd(CRTHEAP), 0, p)
}

/// Original: `operator new` (0x944cf1, cdecl): `_nh_malloc` that always asks the new handler.
pub unsafe extern "C" fn operator_new(size: usize) -> usize {
    nh_malloc(size, 1)
}

/// Original: `operator delete` (0x944c94, cdecl).
pub unsafe extern "C" fn operator_delete(p: usize) {
    free(p)
}

// ---------- atexit and exit ----------

/// Original: `_onexit` (0x94620d, cdecl): appends to the table, growing it by 16 bytes when full.
pub unsafe extern "C" fn onexit(f: usize) -> usize {
    let begin = rd(ONEXIT_BEGIN);
    if msize(begin) < rd(ONEXIT_END) - begin + 4 {
        let grown = realloc(rd(ONEXIT_BEGIN), msize(rd(ONEXIT_BEGIN)) + 0x10);
        if grown == 0 {
            return 0;
        }
        let used = (rd(ONEXIT_END) - rd(ONEXIT_BEGIN)) >> 2;
        wr(ONEXIT_BEGIN, grown);
        wr(ONEXIT_END, grown + used * 4);
    }
    wr(rd(ONEXIT_END), f);
    wr(ONEXIT_END, rd(ONEXIT_END) + 4);
    f
}

/// Original: `atexit` (0x94627a, cdecl): 0, or -1 when the table could not grow.
pub unsafe extern "C" fn atexit(f: usize) -> i32 {
    if onexit(f) != 0 { 0 } else { -1 }
}

/// Original: `exit` (0x945934, cdecl).
pub unsafe extern "C" fn exit(code: u32) {
    // diagnosis: who asked to leave (the code addresses on the stack, the original's and this module's)
    let probe = 0u32;
    let mut sp = &probe as *const u32 as usize;
    let module = linha as *const () as usize & !0xffffff;
    let mut callers = Vec::new();
    for _ in 0..256 {
        sp += 4;
        let v = rd(sp);
        if (0x401000..0x967000).contains(&v) || (module..module + 0x2000000).contains(&v) {
            callers.push(format!("{:#x}", v));
            if callers.len() == 8 {
                break;
            }
        }
    }
    linha(&format!("crt: exit({}) called; code addresses on the stack: {}", code, callers.join(" ")));
    doexit(code, 0, 0)
}

/// Original: `_exit` (0x945945, cdecl): no `atexit` functions.
pub unsafe extern "C" fn quick_exit(code: u32) {
    doexit(code, 1, 0)
}

/// Original: `doexit` (0x945956, cdecl): the `atexit` table from the last, the pre-terminators, the terminators, and
/// `ExitProcess` unless the caller wants to come back.
pub unsafe extern "C" fn doexit(code: u32, quick: u32, retcaller: u32) {
    if rd(C_EXIT_DONE) == 1 {
        type GetCurrentProcess = unsafe extern "system" fn() -> usize;
        type TerminateProcess = unsafe extern "system" fn(usize, u32) -> i32;
        iat::<TerminateProcess>(IAT_TERMINATE_PROCESS)(iat::<GetCurrentProcess>(IAT_GET_CURRENT_PROCESS)(), code);
    }
    wr(C_TERMINATION_DONE, 1);
    wr8(EXITFLAG, retcaller as u8);
    if quick == 0 {
        if rd(ONEXIT_BEGIN) != 0 {
            let mut p = rd(ONEXIT_END).wrapping_sub(4);
            while p >= rd(ONEXIT_BEGIN) {
                let f = rd(p);
                if f != 0 {
                    core::mem::transmute::<usize, unsafe extern "C" fn()>(f)();
                }
                p = p.wrapping_sub(4);
            }
        }
        terminators(XP.0, XP.1);
    }
    terminators(XT.0, XT.1);
    if retcaller == 0 {
        wr(C_EXIT_DONE, 1);
        type ExitProcess = unsafe extern "system" fn(u32) -> !;
        iat::<ExitProcess>(IAT_EXIT_PROCESS)(code);
    }
}

/// Original: `_initterm` (0x9459ef, cdecl): calls every nonzero pointer of the table.
pub unsafe extern "C" fn initterm(begin: usize, end: usize) {
    let mut p = begin;
    while p < end {
        let f = rd(p);
        if f != 0 {
            core::mem::transmute::<usize, unsafe extern "C" fn()>(f)();
        }
        p += 4;
    }
}

/// The pre-terminators and terminators, each one known: run here rather than through their original addresses
/// (like the C initializers).
unsafe fn terminators(begin: usize, end: usize) {
    let mut p = begin;
    while p < end {
        match rd(p) {
            0 => {}
            0x94dbcd => crate::vc6stdio::endstdio(),
            0x94f47c => restore_unhandled_exception_filter(),
            f => core::mem::transmute::<usize, unsafe extern "C" fn()>(f)(),
        }
        p += 4;
    }
}

/// Original: `__CxxRestoreUnhandledExceptionFilter` (0x94f47c): the filter that was there before ours.
unsafe fn restore_unhandled_exception_filter() {
    type SetFilter = unsafe extern "system" fn(usize) -> usize;
    iat::<SetFilter>(IAT_SET_UNHANDLED_EXCEPTION_FILTER)(rd(PREV_FILTER));
}

/// Original: `_amsg_exit` (0x947b09, cdecl): a run-time error (R60xx) and `_exit(255)`. simplification: the error goes to
/// the log instead of the CRT's own message box; it only happens when the heap runs out during the start-up.
pub unsafe extern "C" fn amsg_exit(code: u32) {
    linha(&format!("crt: runtime error R60{:02}", code));
    quick_exit(255)
}

/// A start-up the port does not cover: the log and the exe's stop (in the DLL, the log and the process ends).
unsafe fn stop(why: &str) -> ! {
    linha(&format!("crt: {}", why));
    if crate::standalone::active() {
        crate::standalone::stop(0x947a13, true)
    }
    std::process::abort()
}

// ---------- the start-up ----------

/// Original: `WinMainCRTStartup` (0x947a13), the entry point: the CRT's start-up, then `WinMain` (0x68d370) and `exit`.
pub unsafe extern "C" fn win_main_crt_startup() {
    type GetVersion = unsafe extern "system" fn() -> u32;
    let v = iat::<GetVersion>(IAT_GET_VERSION)();
    let (major, minor) = (v & 0xff, (v >> 8) & 0xff);
    wr(OSVER + 12, minor as usize); // _winminor
    wr(OSVER + 8, major as usize); // _winmajor
    wr(OSVER + 4, ((major << 8) + minor) as usize); // _winver
    wr(OSVER, (v >> 16) as usize); // _osver
    if heap_init(0) == 0 {
        fast_error_exit(0x1c);
    }
    ioinit();
    type GetCommandLineA = unsafe extern "system" fn() -> usize;
    wr(ACMDLN, iat::<GetCommandLineA>(IAT_GET_COMMAND_LINE_A)());
    wr(AENVPTR, crt_get_environment_strings_a());
    setargv();
    setenvp();
    cinit();
    let mut si = [0u32; 17]; // STARTUPINFOA
    si[0] = 0;
    type GetStartupInfoA = unsafe extern "system" fn(*mut u32);
    iat::<GetStartupInfoA>(IAT_GET_STARTUP_INFO_A)(si.as_mut_ptr());
    let show = if si[11] & 1 != 0 { si[12] & 0xffff } else { 10 }; // STARTF_USESHOWWINDOW ? wShowWindow : SW_SHOWDEFAULT
    let cmd = wincmdln();
    type GetModuleHandleA = unsafe extern "system" fn(usize) -> usize;
    let instance = iat::<GetModuleHandleA>(IAT_GET_MODULE_HANDLE_A)(0);
    let win_main: unsafe extern "system" fn(usize, usize, usize, u32) -> u32 = core::mem::transmute(0x68d370usize);
    let r = win_main(instance, 0, cmd, show);
    exit(r);
}

/// Original: `fast_error_exit` (0x947b2e): the error and `ExitProcess(255)`.
unsafe fn fast_error_exit(code: u32) -> ! {
    linha(&format!("crt: runtime error R60{:02} at start-up", code));
    type ExitProcess = unsafe extern "system" fn(u32) -> !;
    iat::<ExitProcess>(IAT_EXIT_PROCESS)(255)
}

/// Original: `_ioinit` (0x94c5ec): the low-level handle table (32 entries of 8 bytes per block), the handles inherited
/// through `STARTUPINFO.lpReserved2`, and the three standard handles.
unsafe fn ioinit() {
    let first = malloc(0x100);
    if first == 0 {
        amsg_exit(0x1b);
    }
    wr(PIOINFO, first);
    wr(NHANDLE, 0x20);
    init_handle_block(first);
    let mut si = [0u32; 17];
    type GetStartupInfoA = unsafe extern "system" fn(*mut u32);
    iat::<GetStartupInfoA>(IAT_GET_STARTUP_INFO_A)(si.as_mut_ptr());
    type GetFileType = unsafe extern "system" fn(usize) -> u32;
    let get_file_type = iat::<GetFileType>(IAT_GET_FILE_TYPE);
    let cb_reserved2 = (si[12] >> 16) as u16;
    let reserved2 = si[13] as usize;
    if cb_reserved2 != 0 && reserved2 != 0 {
        let mut count = *(reserved2 as *const i32);
        let flags = reserved2 + 4;
        let handles = flags + count as usize;
        if count >= 0x800 {
            count = 0x800;
        }
        if (rd(NHANDLE) as i32) < count {
            let mut slot = PIOINFO + 4;
            loop {
                let block = malloc(0x100);
                if block == 0 {
                    count = rd(NHANDLE) as i32;
                    break;
                }
                wr(NHANDLE, rd(NHANDLE) + 0x20);
                wr(slot, block);
                init_handle_block(block);
                slot += 4;
                if (rd(NHANDLE) as i32) >= count {
                    break;
                }
            }
        }
        for k in 0..count.max(0) as usize {
            let h = rd(handles + k * 4);
            let f = rd8(flags + k);
            if h != usize::MAX && f & 1 != 0 && (f & 8 != 0 || get_file_type(h) != 0) {
                let e = rd(PIOINFO + (k >> 5) * 4) + (k & 31) * 8;
                wr(e, h);
                wr8(e + 4, f);
            }
        }
    }
    type GetStdHandle = unsafe extern "system" fn(i32) -> usize;
    for k in 0..3usize {
        let e = rd(PIOINFO) + k * 8;
        if rd(e) != usize::MAX {
            wr8(e + 4, rd8(e + 4) | 0x80);
            continue;
        }
        wr8(e + 4, 0x81);
        let h = iat::<GetStdHandle>(IAT_GET_STD_HANDLE)(if k == 0 { -10 } else if k == 1 { -11 } else { -12 });
        let t = if h != usize::MAX { get_file_type(h) } else { 0 };
        if h == usize::MAX || t == 0 {
            wr8(e + 4, rd8(e + 4) | 0x40);
        } else {
            wr(e, h);
            match t & 0xff {
                2 => wr8(e + 4, rd8(e + 4) | 0x40),
                3 => wr8(e + 4, rd8(e + 4) | 8),
                _ => {}
            }
        }
    }
    type SetHandleCount = unsafe extern "system" fn(u32) -> u32;
    iat::<SetHandleCount>(IAT_SET_HANDLE_COUNT)(rd(NHANDLE) as u32);
}

unsafe fn init_handle_block(block: usize) {
    let mut e = block;
    while e < block + 0x100 {
        wr8(e + 4, 0);
        wr(e, usize::MAX);
        wr8(e + 5, 10);
        e += 8;
    }
}

/// Original: `__crtGetEnvironmentStringsA` (0x94e979): the environment block as ANSI, in a block of the heap.
unsafe fn crt_get_environment_strings_a() -> usize {
    type GetEnvW = unsafe extern "system" fn() -> usize;
    type FreeEnv = unsafe extern "system" fn(usize) -> i32;
    let get_w = iat::<GetEnvW>(IAT_GET_ENVIRONMENT_STRINGS_W);
    let mut w = 0;
    let mut a = 0;
    if rd(ENV_F_USE) == 0 {
        w = get_w();
        if w != 0 {
            wr(ENV_F_USE, 1);
        } else {
            a = iat::<GetEnvW>(IAT_GET_ENVIRONMENT_STRINGS)();
            if a == 0 {
                return 0;
            }
            wr(ENV_F_USE, 2);
        }
    }
    if rd(ENV_F_USE) == 1 {
        if w == 0 {
            w = get_w();
            if w == 0 {
                return 0;
            }
        }
        let mut p = w;
        if *(p as *const u16) != 0 {
            loop {
                p += 2;
                if *(p as *const u16) != 0 {
                    continue;
                }
                p += 2;
                if *(p as *const u16) == 0 {
                    break;
                }
            }
        }
        let chars = ((p - w) >> 1) + 1;
        type W2M = unsafe extern "system" fn(u32, u32, usize, i32, usize, i32, usize, usize) -> i32;
        let w2m = iat::<W2M>(IAT_WIDE_CHAR_TO_MULTI_BYTE);
        let size = w2m(0, 0, w, chars as i32, 0, 0, 0, 0);
        let mut out = 0;
        if size != 0 {
            out = malloc(size as usize);
            if out != 0 && w2m(0, 0, w, chars as i32, out, size, 0, 0) == 0 {
                free(out);
                out = 0;
            }
        }
        iat::<FreeEnv>(IAT_FREE_ENVIRONMENT_STRINGS_W)(w);
        return out;
    }
    if rd(ENV_F_USE) != 2 {
        return 0;
    }
    if a == 0 {
        a = iat::<GetEnvW>(IAT_GET_ENVIRONMENT_STRINGS)();
        if a == 0 {
            return 0;
        }
    }
    let mut p = a;
    if rd8(p) != 0 {
        loop {
            p += 1;
            if rd8(p) != 0 {
                continue;
            }
            p += 1;
            if rd8(p) == 0 {
                break;
            }
        }
    }
    let n = p - a + 1;
    let out = malloc(n);
    if out != 0 {
        core::ptr::copy_nonoverlapping(a as *const u8, out as *mut u8, n);
    }
    iat::<FreeEnv>(IAT_FREE_ENVIRONMENT_STRINGS_A)(a);
    out
}

/// Original: `_setargv` (0x94e72c): `__argv` and `__argc` from the command line (the program's path when empty).
unsafe fn setargv() {
    if rd(MBCTYPE_INITIALIZED) == 0 {
        initmbctable();
    }
    type GetModuleFileNameA = unsafe extern "system" fn(usize, usize, u32) -> u32;
    iat::<GetModuleFileNameA>(IAT_GET_MODULE_FILE_NAME_A)(0, PGMNAME, 0x104);
    wr(PGMPTR, PGMNAME);
    let cmd = if rd8(rd(ACMDLN)) != 0 { rd(ACMDLN) } else { PGMNAME };
    let (mut args, mut chars) = (0usize, 0usize);
    parse_cmdline(cmd, 0, 0, &mut args, &mut chars);
    let p = malloc(args * 4 + chars);
    if p == 0 {
        amsg_exit(8);
    }
    parse_cmdline(cmd, p, p + args * 4, &mut args, &mut chars);
    wr(ARGV, p);
    wr(ARGC, args - 1);
}

unsafe fn lead_byte(c: u8) -> bool {
    rd8(MBCTYPE + 1 + c as usize) & 4 != 0
}

/// Original: `parse_cmdline` (0x94e7c5): splits the command line as the C runtime does (quotes, backslashes, lead
/// bytes); with null pointers it only counts (`args` with the final null, `chars` with the terminators).
unsafe fn parse_cmdline(cmd: usize, argv: usize, args_buf: usize, args: &mut usize, chars: &mut usize) {
    let (mut argv, mut out) = (argv, args_buf);
    *chars = 0;
    *args = 1;
    let mut p = cmd;
    if argv != 0 {
        wr(argv, out);
        argv += 4;
    }
    // the program name: up to the closing quote, or up to a blank
    if rd8(p) == b'"' {
        loop {
            p += 1;
            let c = rd8(p);
            if c == b'"' || c == 0 {
                break;
            }
            if lead_byte(c) {
                *chars += 1;
                if out != 0 {
                    wr8(out, c);
                    out += 1;
                }
                p += 1;
            }
            *chars += 1;
            if out != 0 {
                wr8(out, rd8(p));
                out += 1;
            }
        }
        *chars += 1;
        if out != 0 {
            wr8(out, 0);
            out += 1;
        }
        if rd8(p) == b'"' {
            p += 1;
        }
    } else {
        loop {
            *chars += 1;
            if out != 0 {
                wr8(out, rd8(p));
                out += 1;
            }
            let c = rd8(p);
            p += 1;
            if lead_byte(c) {
                *chars += 1;
                if out != 0 {
                    wr8(out, rd8(p));
                    out += 1;
                }
                p += 1;
            }
            if c == b' ' || c == 0 || c == b'\t' {
                if c == 0 {
                    p -= 1;
                } else if out != 0 {
                    wr8(out - 1, 0);
                }
                break;
            }
        }
    }
    let mut inquote = false;
    loop {
        while rd8(p) == b' ' || rd8(p) == b'\t' {
            p += 1;
        }
        if rd8(p) == 0 {
            break;
        }
        if argv != 0 {
            wr(argv, out);
            argv += 4;
        }
        *args += 1;
        loop {
            let mut copychar = true;
            let mut slashes = 0usize;
            while rd8(p) == b'\\' {
                p += 1;
                slashes += 1;
            }
            if rd8(p) == b'"' {
                if slashes & 1 == 0 {
                    if inquote && rd8(p + 1) == b'"' {
                        p += 1; // a doubled quote inside quotes: one literal quote
                    } else {
                        copychar = false;
                    }
                    inquote = !inquote;
                }
                slashes >>= 1;
            }
            while slashes > 0 {
                if out != 0 {
                    wr8(out, b'\\');
                    out += 1;
                }
                *chars += 1;
                slashes -= 1;
            }
            let c = rd8(p);
            if c == 0 || (!inquote && (c == b' ' || c == b'\t')) {
                break;
            }
            if copychar {
                if out != 0 {
                    if lead_byte(c) {
                        wr8(out, c);
                        out += 1;
                        p += 1;
                        *chars += 1;
                    }
                    wr8(out, rd8(p));
                    out += 1;
                } else if lead_byte(c) {
                    p += 1;
                    *chars += 1;
                }
                *chars += 1;
            }
            p += 1;
        }
        if out != 0 {
            wr8(out, 0);
            out += 1;
        }
        *chars += 1;
    }
    if argv != 0 {
        wr(argv, 0);
    }
    *args += 1;
}

/// Original: `_setenvp` (0x94e673): `_environ` from the environment block (strings starting with '=' left out), then
/// the block is freed.
unsafe fn setenvp() {
    if rd(MBCTYPE_INITIALIZED) == 0 {
        initmbctable();
    }
    let mut count = 0;
    let mut p = rd(AENVPTR);
    while rd8(p) != 0 {
        if rd8(p) != b'=' {
            count += 1;
        }
        p += strlen(p) + 1;
    }
    let mut env = malloc(count * 4 + 4);
    wr(ENVIRON, env);
    if env == 0 {
        amsg_exit(9);
    }
    let mut s = rd(AENVPTR);
    while rd8(s) != 0 {
        let n = strlen(s) + 1;
        if rd8(s) != b'=' {
            let copy = malloc(n);
            wr(env, copy);
            if copy == 0 {
                amsg_exit(9);
            }
            core::ptr::copy_nonoverlapping(s as *const u8, copy as *mut u8, n);
            env += 4;
        }
        s += n;
    }
    free(rd(AENVPTR));
    wr(AENVPTR, 0);
    wr(env, 0);
    wr(ENV_INITIALIZED, 1);
}

/// Original: `_wincmdln` (0x94e61b): the command line after the program name.
unsafe fn wincmdln() -> usize {
    if rd(MBCTYPE_INITIALIZED) == 0 {
        initmbctable();
    }
    let mut p = rd(ACMDLN);
    if rd8(p) == b'"' {
        loop {
            p += 1;
            let c = rd8(p);
            if c == b'"' || c == 0 {
                break;
            }
            if ismbblead(c as u32) != 0 {
                p += 1;
            }
        }
        if rd8(p) == b'"' {
            p += 1;
        }
    } else if rd8(p) > b' ' {
        p += 1;
        while rd8(p) > b' ' {
            p += 1;
        }
    }
    while rd8(p) != 0 && rd8(p) <= b' ' {
        p += 1;
    }
    p
}

/// Original: `_cinit` (0x945907): the floating point (`_FPinit`), the C initializers and the C++ constructors.
unsafe fn cinit() {
    let fp = rd(FPINIT);
    if fp == 0x9455b2 {
        fpmath();
    } else if fp != 0 {
        core::mem::transmute::<usize, unsafe extern "C" fn()>(fp)();
    }
    // the C initializers, each one known: run here rather than through their original addresses
    for k in 0..(XI.1 - XI.0) / 4 {
        match rd(XI.0 + k * 4) {
            0 => {}
            0x94628c => onexitinit(),
            0x9472dc => inittime(),
            0x948835 => initmbctable(),
            0x94db28 => initstdio(),
            0x94f46b => set_unhandled_exception_filter(),
            f => core::mem::transmute::<usize, unsafe extern "C" fn()>(f)(),
        }
    }
    initterm(XC.0, XC.1);
}

/// Original: `_fpmath` (0x9455b2): the floating-point conversion table, the Pentium FDIV test and 53-bit precision.
unsafe fn fpmath() {
    // _cfltcvt_init (0x9455ca): the CRT's own conversion routines
    for (k, f) in [0x94aad6usize, 0x94a76b, 0x94a7d1, 0x94a711, 0x94a7b9, 0x94aad6].iter().enumerate() {
        wr(CFLTCVT_TAB + k * 4, *f);
    }
    // _ms_p5_mp_test_fdiv (0x94a6e8): KERNEL32!IsProcessorFeaturePresent(PF_FLOATING_POINT_PRECISION_ERRATA)
    type GetModuleHandleA = unsafe extern "system" fn(usize) -> usize;
    type GetProcAddress = unsafe extern "system" fn(usize, usize) -> usize;
    let k = iat::<GetModuleHandleA>(IAT_GET_MODULE_HANDLE_A)(0x97159c);
    let mut fdiv = 0;
    if k != 0 {
        let f = iat::<GetProcAddress>(IAT_GET_PROC_ADDRESS)(k, 0x971580);
        if f != 0 {
            fdiv = core::mem::transmute::<usize, unsafe extern "system" fn(u32) -> u32>(f)(0) as usize;
        }
    }
    wr(ADJUST_FDIV, fdiv);
    controlfp(0x10000, 0x30000); // _setdefaultprecision: _PC_53
    core::arch::asm!("fnclex");
}

/// Original: `_controlfp` (0x94f5b0) through `_control87` (0x94f57b): the x87 control word through the CRT's abstract
/// form (which drops the bits it has no name for, as the original).
unsafe fn controlfp(new: u32, mask: u32) -> u32 {
    let mask = mask & !0x80000;
    let mut cw: u16 = 0;
    core::arch::asm!("fnstcw word ptr [{0}]", in(reg) &mut cw);
    let abs = (abstract_cw(cw) & !mask) | (new & mask);
    let hw = hw_cw(abs);
    core::arch::asm!("fldcw word ptr [{0}]", in(reg) &hw);
    abs
}

fn abstract_cw(cw: u16) -> u32 {
    let cw = cw as u32;
    let mut a = 0;
    for (h, s) in [(1, 0x10), (4, 8), (8, 4), (0x10, 2), (0x20, 1), (2, 0x80000)] {
        if cw & h != 0 {
            a |= s;
        }
    }
    a |= match cw & 0xc00 { 0x400 => 0x100, 0x800 => 0x200, 0xc00 => 0x300, _ => 0 };
    a |= match cw & 0x300 { 0 => 0x20000, 0x200 => 0x10000, _ => 0 };
    if cw & 0x1000 != 0 {
        a |= 0x40000;
    }
    a
}

fn hw_cw(a: u32) -> u16 {
    let mut h = 0u32;
    for (s, b) in [(0x10, 1), (8, 4), (4, 8), (2, 0x10), (1, 0x20), (0x80000, 2)] {
        if a & s != 0 {
            h |= b;
        }
    }
    h |= match a & 0x300 { 0x100 => 0x400, 0x200 => 0x800, 0x300 => 0xc00, _ => 0 };
    h |= match a & 0x30000 { 0 => 0x300, 0x10000 => 0x200, _ => 0 };
    if a & 0x40000 != 0 {
        h |= 0x1000;
    }
    h as u16
}

/// Original: `__onexitinit` (0x94628c): the `atexit` table, 0x80 bytes.
unsafe fn onexitinit() {
    let p = malloc(0x80);
    wr(ONEXIT_BEGIN, p);
    if p == 0 {
        amsg_exit(0x18);
    }
    wr(rd(ONEXIT_BEGIN), 0);
    wr(ONEXIT_END, rd(ONEXIT_BEGIN));
}

/// Original: `__inittime` (0x9472dc): the start of `clock()`, as a FILETIME.
unsafe fn inittime() {
    let mut ft = [0u32; 2];
    type GetSystemTimeAsFileTime = unsafe extern "system" fn(*mut u32);
    iat::<GetSystemTimeAsFileTime>(IAT_GET_SYSTEM_TIME_AS_FILE_TIME)(ft.as_mut_ptr());
    wr(ITIMESTART, ft[0] as usize);
    wr(ITIMESTART + 4, ft[1] as usize);
}

/// Original: `__initstdio` (0x94db28): the stream table (`_nstream`, 512 by default, at least 20) and the first 20
/// streams; a standard stream without a handle gets `_file` = -1.
unsafe fn initstdio() {
    let mut n = rd(NSTREAM) as i32;
    if n == 0 {
        n = 0x200;
        wr(NSTREAM, 0x200);
    } else if n < 0x14 {
        n = 0x14;
        wr(NSTREAM, 0x14);
    }
    let mut piob = calloc(n as usize, 4);
    wr(PIOB, piob);
    if piob == 0 {
        wr(NSTREAM, 0x14);
        piob = calloc(0x14, 4);
        wr(PIOB, piob);
        if piob == 0 {
            amsg_exit(0x1a);
        }
    }
    let mut k = 0;
    let mut s = IOB.0;
    while s < IOB.1 {
        wr(rd(PIOB) + k, s);
        s += 0x20;
        k += 4;
    }
    for i in 0..3usize {
        let h = rd(rd(PIOINFO + (i >> 5) * 4) + (i & 31) * 8);
        if h == usize::MAX || h == 0 {
            wr(IOB.0 + i * 0x20 + 0x10, usize::MAX);
        }
    }
}

/// Original: `__CxxSetUnhandledExceptionFilter` (0x94f46b): the C++ filter, keeping the previous one.
unsafe fn set_unhandled_exception_filter() {
    type SetFilter = unsafe extern "system" fn(usize) -> usize;
    let filter = if crate::standalone::active() { cxx_unhandled_exception_filter as *const () as usize } else { 0x94f425 };
    wr(PREV_FILTER, iat::<SetFilter>(IAT_SET_UNHANDLED_EXCEPTION_FILTER)(filter));
}

/// Original: `__CxxUnhandledExceptionFilter` (0x94f425, stdcall): a C++ exception nobody caught goes to `terminate`
/// (0x94a58c); anything else to the previous filter.
pub unsafe extern "system" fn cxx_unhandled_exception_filter(info: *const usize) -> i32 {
    let record = *info;
    if rd(record) == 0xe06d7363 && rd(record + 0x10) == 3 && rd(record + 0x14) == 0x19930520 {
        core::mem::transmute::<usize, unsafe extern "C" fn() -> i32>(0x94a58c)();
    }
    let prev = rd(PREV_FILTER);
    if prev != 0 {
        // simplification: the original also checks that the previous filter is code (_ValidateExecute, 0x94f4c1)
        return core::mem::transmute::<usize, unsafe extern "system" fn(*const usize) -> i32>(prev)(info);
    }
    0
}

// ---------- the multibyte code page (_setmbcp) ----------

/// Original: `__initmbctable` (0x948835): `_setmbcp(_MB_CP_ANSI)` once.
unsafe fn initmbctable() {
    if rd(MBCTYPE_INITIALIZED) == 0 {
        setmbcp(-3);
        wr(MBCTYPE_INITIALIZED, 1);
    }
}

/// Original: `_ismbblead` (0x951d4a, cdecl) through `_ismbbtype` (0x951d5b).
pub unsafe extern "C" fn ismbblead(c: u32) -> i32 {
    ismbbtype(c, 0, 4)
}

/// Original: `_ismbbtype` (0x951d5b, cdecl).
pub unsafe extern "C" fn ismbbtype(c: u32, cmask: u32, kmask: u32) -> i32 {
    let c = (c & 0xff) as usize;
    if rd8(MBCTYPE + 1 + c) & kmask as u8 != 0 {
        return 1;
    }
    let t = if cmask != 0 { *((PCTYPE + c * 2) as *const u16) as u32 & cmask } else { 0 };
    (t != 0) as i32
}

/// Original: `getSystemCP` (0x94860a).
unsafe fn get_system_cp(cp: i32) -> u32 {
    wr(F_SYSTEM_SET, 0);
    type Get = unsafe extern "system" fn() -> u32;
    match cp {
        -2 => {
            wr(F_SYSTEM_SET, 1);
            iat::<Get>(IAT_GET_OEMCP)()
        }
        -3 => {
            wr(F_SYSTEM_SET, 1);
            iat::<Get>(IAT_GET_ACP)()
        }
        -4 => {
            wr(F_SYSTEM_SET, 1);
            rd(LC_CODEPAGE) as u32
        }
        _ => cp as u32,
    }
}

/// Original: `CPtoLCID` (0x948654).
fn cp_to_lcid(cp: u32) -> usize {
    match cp {
        932 => 0x411,
        936 => 0x804,
        949 => 0x412,
        950 => 0x404,
        _ => 0,
    }
}

/// Original: `setSBCS` (0x948687).
unsafe fn set_sbcs() {
    core::ptr::write_bytes(MBCTYPE as *mut u8, 0, 0x101);
    wr(MBCODEPAGE, 0);
    wr(ISMBCODEPAGE, 0);
    wr(MBLCID, 0);
    core::ptr::write_bytes(MBULINFO as *mut u8, 0, 12);
}

/// Original: `_setmbcp` (0x948471): the lead-byte table and the case map of the code page.
unsafe fn setmbcp(requested: i32) -> i32 {
    let cp = get_system_cp(requested);
    if cp as usize == rd(MBCODEPAGE) {
        return 0;
    }
    if cp == 0 {
        set_sbcs();
        set_sb_up_low();
        return 0;
    }
    let mut k = 0;
    let mut e = CODE_PAGE_INFO.0;
    while e < CODE_PAGE_INFO.1 {
        if rd(e) as u32 == cp {
            core::ptr::write_bytes(MBCTYPE as *mut u8, 0, 0x101);
            let base = CODE_PAGE_INFO.0 + k * 0x30;
            for j in 0..4usize {
                let mut r = base + 0x10 + j * 8;
                while rd8(r) != 0 && rd8(r + 1) != 0 {
                    for c in rd8(r) as usize..=rd8(r + 1) as usize {
                        wr8(MBCTYPE + 1 + c, rd8(MBCTYPE + 1 + c) | rd8(CTYPE_FLAGS + j));
                    }
                    r += 2;
                }
            }
            wr(ISMBCODEPAGE, 1);
            wr(MBCODEPAGE, cp as usize);
            wr(MBLCID, cp_to_lcid(cp));
            core::ptr::copy_nonoverlapping((base + 4) as *const u8, MBULINFO as *mut u8, 12);
            set_sb_up_low();
            return 0;
        }
        e += 0x30;
        k += 1;
    }
    let mut info = [0u8; 20]; // CPINFO: MaxCharSize, DefaultChar[2], LeadByte[12]
    type GetCPInfo = unsafe extern "system" fn(u32, *mut u8) -> i32;
    if iat::<GetCPInfo>(IAT_GET_CP_INFO)(cp, info.as_mut_ptr()) != 1 {
        if rd(F_SYSTEM_SET) == 0 {
            return -1;
        }
        set_sbcs();
        set_sb_up_low();
        return 0;
    }
    core::ptr::write_bytes(MBCTYPE as *mut u8, 0, 0x101);
    wr(MBCODEPAGE, cp as usize);
    wr(MBLCID, 0);
    let max_char_size = u32::from_le_bytes([info[0], info[1], info[2], info[3]]);
    if max_char_size > 1 {
        let mut r = 6;
        while r + 1 < 18 && info[r] != 0 && info[r + 1] != 0 {
            for c in info[r] as usize..=info[r + 1] as usize {
                wr8(MBCTYPE + 1 + c, rd8(MBCTYPE + 1 + c) | 4);
            }
            r += 2;
        }
        for c in 1..0xffusize {
            wr8(MBCTYPE + 1 + c, rd8(MBCTYPE + 1 + c) | 8);
        }
        wr(MBLCID, cp_to_lcid(cp));
        wr(ISMBCODEPAGE, 1);
    } else {
        wr(ISMBCODEPAGE, 0);
    }
    core::ptr::write_bytes(MBULINFO as *mut u8, 0, 12);
    set_sb_up_low();
    0
}

/// Original: `setSBUpLow` (0x9486b0): which single bytes are upper or lower case and their other case, from Windows.
unsafe fn set_sb_up_low() {
    let mut info = [0u8; 20];
    type GetCPInfo = unsafe extern "system" fn(u32, *mut u8) -> i32;
    if iat::<GetCPInfo>(IAT_GET_CP_INFO)(rd(MBCODEPAGE) as u32, info.as_mut_ptr()) == 1 {
        let mut chars = [0u8; 0x100];
        for (k, c) in chars.iter_mut().enumerate() {
            *c = k as u8;
        }
        chars[0] = b' ';
        let mut r = 6;
        while info[r] != 0 {
            let (lo, hi) = (info[r] as usize, info[r + 1] as usize);
            if lo <= hi {
                chars[lo..=hi].fill(b' ');
            }
            r += 2;
        }
        let mut types = [0u16; 0x100];
        let (mut lower, mut upper) = ([0u8; 0x100], [0u8; 0x100]);
        let src = chars.as_ptr() as usize;
        crt_get_string_type_a(1, src, 0x100, types.as_mut_ptr(), rd(MBCODEPAGE) as u32, rd(MBLCID) as u32, 0);
        crt_lcmap_string_a(rd(MBLCID) as u32, 0x100, src, 0x100, lower.as_mut_ptr() as usize, 0x100, rd(MBCODEPAGE) as u32, 0);
        crt_lcmap_string_a(rd(MBLCID) as u32, 0x200, src, 0x100, upper.as_mut_ptr() as usize, 0x100, rd(MBCODEPAGE) as u32, 0);
        for k in 0..0x100usize {
            if types[k] & 1 != 0 {
                wr8(MBCTYPE + 1 + k, rd8(MBCTYPE + 1 + k) | 0x10);
                wr8(MBCASEMAP + k, lower[k]);
            } else if types[k] & 2 != 0 {
                wr8(MBCTYPE + 1 + k, rd8(MBCTYPE + 1 + k) | 0x20);
                wr8(MBCASEMAP + k, upper[k]);
            } else {
                wr8(MBCASEMAP + k, 0);
            }
        }
        return;
    }
    for k in 0..0x100usize {
        if (0x41..=0x5a).contains(&k) {
            wr8(MBCTYPE + 1 + k, rd8(MBCTYPE + 1 + k) | 0x10);
            wr8(MBCASEMAP + k, k as u8 + 0x20);
        } else if (0x61..=0x7a).contains(&k) {
            wr8(MBCTYPE + 1 + k, rd8(MBCTYPE + 1 + k) | 0x20);
            wr8(MBCASEMAP + k, k as u8 - 0x20);
        } else {
            wr8(MBCASEMAP + k, 0);
        }
    }
}

type M2W = unsafe extern "system" fn(u32, u32, usize, i32, usize, i32) -> i32;

/// Original: `__crtGetStringTypeA` (0x94ed85): `GetStringTypeW` over the converted text when Windows has it.
unsafe fn crt_get_string_type_a(info_type: u32, src: usize, count: i32, out: *mut u16, code_page: u32, lcid: u32, error: u32) -> i32 {
    type GstW = unsafe extern "system" fn(u32, usize, i32, *mut u16) -> i32;
    type GstA = unsafe extern "system" fn(u32, u32, usize, i32, *mut u16) -> i32;
    let mut dummy = [0u16; 2];
    if rd(GST_F_USE) == 0 {
        if iat::<GstW>(IAT_GET_STRING_TYPE_W)(1, 0x9715f8, 1, dummy.as_mut_ptr()) != 0 {
            wr(GST_F_USE, 1);
        } else if iat::<GstA>(IAT_GET_STRING_TYPE_A)(0, 1, 0x9715f4, 1, dummy.as_mut_ptr()) != 0 {
            wr(GST_F_USE, 2);
        } else {
            return 0;
        }
    }
    match rd(GST_F_USE) {
        2 => {
            let lcid = if lcid == 0 { rd(LC_HANDLE_CTYPE) as u32 } else { lcid };
            iat::<GstA>(IAT_GET_STRING_TYPE_A)(lcid, info_type, src, count, out)
        }
        1 => {
            let cp = if code_page == 0 { rd(LC_CODEPAGE) as u32 } else { code_page };
            let m2w = iat::<M2W>(IAT_MULTI_BYTE_TO_WIDE_CHAR);
            let n = m2w(cp, if error != 0 { 9 } else { 1 }, src, count, 0, 0);
            if n == 0 {
                return 0;
            }
            let mut wide = vec![0u16; n as usize];
            let n2 = m2w(cp, 1, src, count, wide.as_mut_ptr() as usize, n);
            if n2 == 0 {
                return 0;
            }
            iat::<GstW>(IAT_GET_STRING_TYPE_W)(info_type, wide.as_ptr() as usize, n2, out)
        }
        _ => 0,
    }
}

/// Original: `strncnt` (0x9519d3): the length up to `count` or the null.
unsafe fn strncnt(s: usize, count: i32) -> i32 {
    let mut n = 0;
    while n < count && rd8(s + n as usize) != 0 {
        n += 1;
    }
    n
}

/// Original: `__crtLCMapStringA` (0x94c0fe): `LCMapStringW` over the converted text when Windows has it.
unsafe fn crt_lcmap_string_a(lcid: u32, flags: u32, src: usize, count: i32, dst: usize, dst_count: i32, code_page: u32, error: u32) -> i32 {
    type MapW = unsafe extern "system" fn(u32, u32, usize, i32, usize, i32) -> i32;
    type MapA = unsafe extern "system" fn(u32, u32, usize, i32, usize, i32) -> i32;
    if rd(LCMAP_F_USE) == 0 {
        if iat::<MapW>(IAT_LCMAP_STRING_W)(0, 0x100, 0x9715f8, 1, 0, 0) != 0 {
            wr(LCMAP_F_USE, 1);
        } else if iat::<MapA>(IAT_LCMAP_STRING_A)(0, 0x100, 0x9715f4, 1, 0, 0) != 0 {
            wr(LCMAP_F_USE, 2);
        } else {
            return 0;
        }
    }
    let count = if count > 0 { strncnt(src, count) } else { count };
    match rd(LCMAP_F_USE) {
        2 => iat::<MapA>(IAT_LCMAP_STRING_A)(lcid, flags, src, count, dst, dst_count),
        1 => {
            let cp = if code_page == 0 { rd(LC_CODEPAGE) as u32 } else { code_page };
            let m2w = iat::<M2W>(IAT_MULTI_BYTE_TO_WIDE_CHAR);
            let n = m2w(cp, if error != 0 { 9 } else { 1 }, src, count, 0, 0);
            if n == 0 {
                return 0;
            }
            let mut wide = vec![0u16; n as usize];
            if m2w(cp, 1, src, count, wide.as_mut_ptr() as usize, n) == 0 {
                return 0;
            }
            let map = iat::<MapW>(IAT_LCMAP_STRING_W);
            let size = map(lcid, flags, wide.as_ptr() as usize, n, 0, 0);
            if size == 0 {
                return 0;
            }
            if flags & 0x400 != 0 {
                // LCMAP_SORTKEY: bytes straight into the destination
                if dst_count == 0 {
                    return size;
                }
                if size > dst_count || map(lcid, flags, wide.as_ptr() as usize, n, dst, dst_count) == 0 {
                    return 0;
                }
                return size;
            }
            let mut out = vec![0u16; size as usize];
            if map(lcid, flags, wide.as_ptr() as usize, n, out.as_mut_ptr() as usize, size) == 0 {
                return 0;
            }
            type W2M = unsafe extern "system" fn(u32, u32, usize, i32, usize, i32, usize, usize) -> i32;
            let (d, dc) = if dst_count == 0 { (0, 0) } else { (dst, dst_count) };
            iat::<W2M>(IAT_WIDE_CHAR_TO_MULTI_BYTE)(cp, 0x220, out.as_ptr() as usize, size, d, dc, 0, 0)
        }
        _ => 0,
    }
}

// ---------- the library the game calls (C locale only) ----------

const ERRNO: usize = 0xde2f8c; // errno
const DOSERRNO: usize = 0xde2f90; // _doserrno
const ERRTABLE: (usize, usize) = (0xad8dc0, 0xad8f28); // {oscode, errno} pairs of _dosmaperr
const HOLDRAND: usize = 0xad6c30; // the seed of rand
const MB_CUR_MAX: usize = 0xad91dc; // __mb_cur_max

/// The locale must be "C" (the game never calls `setlocale`): the C runtime's other branch needs NLS data.
unsafe fn c_locale() {
    if rd(LC_HANDLE_CTYPE) != 0 || rd(MB_CUR_MAX) > 1 {
        stop("a locale other than \"C\" is in use, which the port does not cover");
    }
}

unsafe fn ctype(c: u32) -> u16 {
    *((PCTYPE + (c as usize & 0xff) * 2) as *const u16)
}

/// Original: `eh vector constructor iterator` (0x9463af, stdcall): `count` objects of `size` bytes, from the first.
/// simplification: no unwinding (the Rust game raises no C++ exceptions).
pub unsafe extern "system" fn vector_constructor_iterator(p: usize, size: usize, count: i32, ctor: usize, _dtor: usize) {
    let f: unsafe extern "thiscall" fn(usize) = core::mem::transmute(ctor);
    for k in 0..count.max(0) as usize {
        f(p + k * size);
    }
}

/// Original: `eh vector destructor iterator` (0x9462bb, stdcall): from the last object to the first.
pub unsafe extern "system" fn vector_destructor_iterator(p: usize, size: usize, count: i32, dtor: usize) {
    let f: unsafe extern "thiscall" fn(usize) = core::mem::transmute(dtor);
    let mut k = count;
    while k > 0 {
        k -= 1;
        f(p + k as usize * size);
    }
}

/// Original: `strchr` (0x946540, cdecl): the null itself is found when `c` is 0.
pub unsafe extern "C" fn strchr(s: usize, c: i32) -> usize {
    let c = c as u8;
    let mut p = s;
    loop {
        let x = rd8(p);
        if x == c {
            return p;
        }
        if x == 0 {
            return 0;
        }
        p += 1;
    }
}

/// Original: `strstr` (0x945a60, cdecl).
pub unsafe extern "C" fn strstr(s: usize, find: usize) -> usize {
    let n = strlen(find);
    if n == 0 {
        return s;
    }
    let mut p = s;
    while rd8(p) != 0 {
        if (0..n).all(|k| rd8(p + k) == rd8(find + k)) {
            return p;
        }
        p += 1;
    }
    0
}

/// Original: `strncmp` (0x946fa0, cdecl).
pub unsafe extern "C" fn strncmp(a: usize, b: usize, n: usize) -> i32 {
    for k in 0..n {
        let (x, y) = (rd8(a + k), rd8(b + k));
        if x != y {
            return if x < y { -1 } else { 1 };
        }
        if x == 0 {
            return 0;
        }
    }
    0
}

/// Original: `strncpy` (0x9466d0, cdecl): pads the rest of `n` with zeros.
pub unsafe extern "C" fn strncpy(dst: usize, src: usize, n: usize) -> usize {
    let mut k = 0;
    while k < n && rd8(src + k) != 0 {
        wr8(dst + k, rd8(src + k));
        k += 1;
    }
    while k < n {
        wr8(dst + k, 0);
        k += 1;
    }
    dst
}

/// Original: `_strdup` (0x952f5b, cdecl).
pub unsafe extern "C" fn strdup(s: usize) -> usize {
    if s == 0 {
        return 0;
    }
    let n = strlen(s) + 1;
    let p = malloc(n);
    if p != 0 {
        core::ptr::copy_nonoverlapping(s as *const u8, p as *mut u8, n);
    }
    p
}

/// Original: `bsearch` (0x946464, cdecl), with the original's halving (which element of a run of equals it finds).
pub unsafe extern "C" fn bsearch(key: usize, base: usize, num: usize, width: usize, compare: usize) -> usize {
    let cmp: unsafe extern "C" fn(usize, usize) -> i32 = core::mem::transmute(compare);
    let mut lo = base;
    let mut hi = base.wrapping_add(num.wrapping_sub(1).wrapping_mul(width));
    let mut num = num;
    while lo <= hi {
        let half = num / 2;
        if half == 0 {
            if num != 0 && cmp(key, lo) == 0 {
                return lo;
            }
            return 0;
        }
        let odd = num & 1 != 0;
        let mid = lo + (if odd { half } else { half - 1 }) * width;
        let r = cmp(key, mid);
        if r == 0 {
            return mid;
        }
        if r < 0 {
            hi = mid - width;
            num = if odd { half } else { half - 1 };
        } else {
            lo = mid + width;
            num = half;
        }
    }
    0
}

/// Original: `srand` (0x9469fa, cdecl).
pub unsafe extern "C" fn srand(seed: u32) {
    wr(HOLDRAND, seed as usize);
}

/// Original: `rand` (0x946a04, cdecl).
pub unsafe extern "C" fn rand() -> i32 {
    let h = (rd(HOLDRAND) as u32).wrapping_mul(214013).wrapping_add(2531011);
    wr(HOLDRAND, h as usize);
    ((h as i32) >> 16) & 0x7fff
}

/// Original: `_dosmaperr` (0x94b2a0): `errno` from a Windows error.
pub(crate) unsafe fn dosmaperr(err: u32) {
    wr(DOSERRNO, err as usize);
    let mut e = ERRTABLE.0;
    while e < ERRTABLE.1 {
        if rd(e) as u32 == err {
            wr(ERRNO, rd(e + 4));
            return;
        }
        e += 8;
    }
    wr(ERRNO, if (0x13..=0x24).contains(&err) { 13 } else if (0xbc..=0xca).contains(&err) { 8 } else { 22 });
}

type GetLastError = unsafe extern "system" fn() -> u32;
const IAT_GET_LAST_ERROR: usize = 0x9670e8;

unsafe fn win_result(ok: i32) -> i32 {
    if ok != 0 {
        return 0;
    }
    let e = iat::<GetLastError>(IAT_GET_LAST_ERROR)();
    if e == 0 {
        return 0;
    }
    dosmaperr(e);
    -1
}

/// Original: `remove` (0x94643a, cdecl).
pub unsafe extern "C" fn remove(path: usize) -> i32 {
    crate::history_files::close_all();
    type DeleteFileA = unsafe extern "system" fn(usize) -> i32;
    win_result(iat::<DeleteFileA>(0x967178)(path))
}

/// Original: `rename` (0x945ba4, cdecl).
pub unsafe extern "C" fn rename(from: usize, to: usize) -> i32 {
    crate::history_files::close_all();
    type MoveFileA = unsafe extern "system" fn(usize, usize) -> i32;
    win_result(iat::<MoveFileA>(0x967170)(from, to))
}

/// Original: `_mkdir` (0x945bd2, cdecl).
pub unsafe extern "C" fn mkdir(path: usize) -> i32 {
    type CreateDirectoryA = unsafe extern "system" fn(usize, usize) -> i32;
    win_result(iat::<CreateDirectoryA>(0x967174)(path, 0))
}

/// Original: `_splitpath` (0x944cff, cdecl): drive, directory (with the last separator), name and extension, each
/// part cut at 255 bytes; lead bytes are skipped as one character.
pub unsafe extern "C" fn splitpath(path: usize, drive: usize, dir: usize, fname: usize, ext: usize) {
    let mut p = path;
    if strlen(p) >= 1 && rd8(p + 1) == b':' {
        if drive != 0 {
            strncpy(drive, p, 2);
            wr8(drive + 2, 0);
        }
        p += 2;
    } else if drive != 0 {
        wr8(drive, 0);
    }
    let (mut last_slash, mut dot, mut q) = (0usize, 0usize, p);
    while rd8(q) != 0 {
        let c = rd8(q);
        if lead_byte(c) {
            q += 1;
        } else if c == b'/' || c == b'\\' {
            last_slash = q + 1;
        } else if c == b'.' {
            dot = q;
        }
        q += 1;
    }
    let end = q;
    if last_slash != 0 {
        if dir != 0 {
            let n = (last_slash - p).min(0xff);
            strncpy(dir, p, n);
            wr8(dir + n, 0);
        }
        p = last_slash;
    } else if dir != 0 {
        wr8(dir, 0);
    }
    if dot != 0 && dot >= p {
        if fname != 0 {
            let n = (dot - p).min(0xff);
            strncpy(fname, p, n);
            wr8(fname + n, 0);
        }
        if ext != 0 {
            let n = (end - dot).min(0xff);
            strncpy(ext, dot, n);
            wr8(ext + n, 0);
        }
    } else {
        if fname != 0 {
            let n = (end - p).min(0xff);
            strncpy(fname, p, n);
            wr8(fname + n, 0);
        }
        if ext != 0 {
            wr8(ext, 0);
        }
    }
}

/// Original: `_mbsdec` (0x94b258): the character before `cur` (a lead byte pair counts as one).
unsafe fn mbsdec(start: usize, cur: usize) -> usize {
    if start >= cur {
        return 0;
    }
    if rd(ISMBCODEPAGE) == 0 {
        return cur - 1;
    }
    if lead_byte(rd8(cur - 1)) {
        return cur - 2;
    }
    let mut q = cur - 2;
    while q >= start && lead_byte(rd8(q)) {
        if q == 0 {
            break;
        }
        q -= 1;
    }
    cur - 1 - ((cur - q) & 1)
}

/// Original: `_makepath` (0x945b13, cdecl).
pub unsafe extern "C" fn makepath(out: usize, drive: usize, dir: usize, fname: usize, ext: usize) {
    let mut o = out;
    if drive != 0 && rd8(drive) != 0 {
        wr8(o, rd8(drive));
        wr8(o + 1, b':');
        o += 2;
    }
    if dir != 0 && rd8(dir) != 0 {
        let mut d = dir;
        while rd8(d) != 0 {
            wr8(o, rd8(d));
            o += 1;
            d += 1;
        }
        let last = rd8(mbsdec(dir, d));
        if last != b'/' && last != b'\\' {
            wr8(o, b'\\');
            o += 1;
        }
    }
    if fname != 0 {
        let mut f = fname;
        while rd8(f) != 0 {
            wr8(o, rd8(f));
            o += 1;
            f += 1;
        }
    }
    if ext != 0 {
        let mut e = ext;
        if rd8(e) != 0 && rd8(e) != b'.' {
            wr8(o, b'.');
            o += 1;
        }
        loop {
            let c = rd8(e);
            wr8(o, c);
            o += 1;
            e += 1;
            if c == 0 {
                return;
            }
        }
    }
    wr8(o, 0);
}

/// Original: `tolower` (0x9465fc, cdecl), C locale.
pub unsafe extern "C" fn tolower(c: i32) -> i32 {
    c_locale();
    if (0x41..=0x5a).contains(&c) { c + 0x20 } else { c }
}

/// Original: `toupper` (0x9471cd, cdecl), C locale.
pub unsafe extern "C" fn toupper(c: i32) -> i32 {
    c_locale();
    if (0x61..=0x7a).contains(&c) { c - 0x20 } else { c }
}

/// Original: `_strlwr` (0x9532a6, cdecl), C locale.
pub unsafe extern "C" fn strlwr(s: usize) -> usize {
    c_locale();
    let mut p = s;
    while rd8(p) != 0 {
        let c = rd8(p);
        if c.is_ascii_uppercase() {
            wr8(p, c + 0x20);
        }
        p += 1;
    }
    s
}

fn fold(c: u8) -> u8 {
    if c.is_ascii_uppercase() { c + 0x20 } else { c }
}

/// Original: `_stricmp` (0x951c50, cdecl), C locale: compares the lower-case bytes.
pub unsafe extern "C" fn stricmp(a: usize, b: usize) -> i32 {
    c_locale();
    let mut k = 0;
    loop {
        let (x, y) = (fold(rd8(a + k)), fold(rd8(b + k)));
        if x != y {
            return if x < y { -1 } else { 1 };
        }
        if x == 0 {
            return 0;
        }
        k += 1;
    }
}

/// Original: `_strnicmp` (0x947120, cdecl), C locale.
pub unsafe extern "C" fn strnicmp(a: usize, b: usize, n: usize) -> i32 {
    c_locale();
    for k in 0..n {
        let (x, y) = (fold(rd8(a + k)), fold(rd8(b + k)));
        if x != y {
            return if x < y { -1 } else { 1 };
        }
        if x == 0 {
            return 0;
        }
    }
    0
}

/// Original: `isxdigit` (0x947063, cdecl), C locale.
pub unsafe extern "C" fn isxdigit(c: i32) -> i32 {
    c_locale();
    (ctype(c as u32) & 0x80) as i32
}

/// The string `sscanf` reads: VC6's string stream, where a read past the end gives EOF from then on and a push-back
/// of EOF does nothing.
struct ScanSource {
    s: usize,
    pos: usize,
    len: usize,
    count: i32, // the characters read, for %n
}

impl ScanSource {
    fn inc(&mut self) -> i32 {
        self.count += 1;
        if self.pos < self.len {
            self.pos += 1;
            unsafe { rd8(self.s + self.pos - 1) as i32 }
        } else {
            -1
        }
    }
    fn un_inc(&mut self, c: i32) {
        self.count -= 1;
        if c != -1 {
            self.pos -= 1;
        }
    }
    /// Original `_whiteout` (0x94da93): the first character that is not blank.
    fn white_out(&mut self) -> i32 {
        loop {
            let c = self.inc();
            if unsafe { ctype(c as u32) } & 8 == 0 {
                return c;
            }
        }
    }
}

/// Original: `sscanf` (0x946fd8, cdecl, variadic) and its `_input` (0x94d006) for the integer conversions the game
/// uses (`%d %i %u %o %x %p %n %%`, widths, `h l L w * F N`). The rest of `_input` (floating point, `%c %s %[`,
/// `I64`) stops the exe with the address: no format in the game asks for them.
pub unsafe extern "C" fn sscanf_v(string: usize, format: usize, ap: usize) -> i32 {
    c_locale();
    let mut src = ScanSource { s: string, pos: 0, len: strlen(string), count: 0 };
    let mut ap = ap;
    let mut f = format;
    let (mut count, mut matched) = (0i32, 0u8);
    // ponytail: the original reads ch before any assignment from its stack (an empty format); 0 here
    let mut ch: i32 = 0;
    let space = |c: u8| ctype(c as u32) & 8 != 0;
    if rd8(f) != 0 {
        loop {
            if space(rd8(f)) {
                let c = src.white_out(); // the original counts one less before and pushes back without counting
                src.un_inc(c);
                while space(rd8(f + 1)) {
                    f += 1;
                }
                f += 1;
            }
            if rd8(f) == b'%' {
                let (mut width, mut widthset) = (0i32, 0i32);
                let (mut suppress, mut negative, mut done) = (0u8, false, false);
                let mut longone: i8 = 1;
                let mut wide: i8 = 0; // > 0: wide characters (%ls, %ws, %S, %C)
                loop {
                    f += 1;
                    let c = rd8(f);
                    if ctype(c as u32) & 4 != 0 {
                        widthset += 1;
                        width = width.wrapping_mul(10).wrapping_add(c as i32 - 0x30);
                        continue;
                    }
                    match c {
                        b'F' | b'N' => {}
                        b'w' => wide = wide.wrapping_add(1),
                        b'*' => suppress += 1,
                        b'L' => longone = longone.wrapping_add(1),
                        b'l' => {
                            longone = longone.wrapping_add(1);
                            wide = wide.wrapping_add(1);
                        }
                        b'h' => {
                            longone = longone.wrapping_sub(1);
                            wide = wide.wrapping_sub(1);
                        }
                        b'I' if rd8(f + 1) == b'6' && rd8(f + 2) == b'4' => stop("sscanf with I64, which the port does not cover"),
                        _ => break,
                    }
                }
                if wide == 0 {
                    wide = if matches!(rd8(f), b'S' | b'C') { 1 } else { -1 };
                }
                let saved_ap = ap;
                let mut pointer = 0usize;
                if suppress == 0 {
                    pointer = rd(ap);
                    ap += 4;
                }
                let mut comchr = (rd8(f) | 0x20) as i32;
                if comchr != b'n' as i32 {
                    if comchr == b'c' as i32 || comchr == b'{' as i32 {
                        ch = src.inc();
                    } else {
                        ch = src.white_out();
                    }
                }
                if widthset != 0 && width == 0 {
                    src.un_inc(ch);
                    break;
                }
                let mut number: i32 = 0;
                let mut started = 0i32;
                let integer = match comchr as u8 {
                    b'n' => {
                        if suppress == 0 {
                            store(pointer, src.count, longone);
                        }
                        false
                    }
                    b'd' | b'u' | b'o' | b'p' => {
                        if comchr == b'p' as i32 {
                            longone = 1;
                        }
                        if ch == b'-' as i32 || ch == b'+' as i32 {
                            negative = ch == b'-' as i32;
                            width = width.wrapping_sub(1);
                            if width == 0 && widthset != 0 {
                                done = true;
                            } else {
                                ch = src.inc();
                            }
                        }
                        true
                    }
                    b'x' | b'i' => {
                        if comchr == b'i' as i32 {
                            comchr = b'd' as i32;
                        }
                        let mut skip_zero = false;
                        if ch == b'-' as i32 || ch == b'+' as i32 {
                            negative = ch == b'-' as i32;
                            width = width.wrapping_sub(1);
                            if width == 0 && widthset != 0 {
                                done = true;
                                skip_zero = true; // the original still tests the sign against '0': never equal
                            } else {
                                ch = src.inc();
                            }
                        }
                        if !skip_zero && ch == b'0' as i32 {
                            ch = src.inc();
                            if ch as u8 == b'x' || ch as u8 == b'X' {
                                ch = src.inc();
                                comchr = b'x' as i32;
                            } else {
                                started = 1;
                                if comchr == b'x' as i32 {
                                    src.un_inc(ch);
                                    ch = b'0' as i32;
                                } else {
                                    comchr = b'o' as i32;
                                }
                            }
                        }
                        true
                    }
                    b'c' | b's' | b'{' if wide <= 0 => {
                        // the scan set: 32 bytes of bits; %c takes any character (the set "]" negated), %s anything
                        // but blanks (" \t-\r]" negated), %[ the format's own set ("^" negates)
                        let mut set = [0u8; 32];
                        let mut reject: u8 = 0;
                        let mut p = if comchr == b'c' as i32 {
                            if widthset == 0 {
                                width = width.wrapping_add(1);
                                widthset = 1;
                            }
                            reject = 0xff;
                            0xad92b4
                        } else if comchr == b's' as i32 {
                            reject = 0xff;
                            0xad92ac
                        } else {
                            let mut p = f + 1;
                            if rd8(p) == b'^' {
                                p += 1;
                                reject = 0xff;
                            }
                            p
                        };
                        let mut prev: u8 = 0;
                        if comchr == b'{' as i32 && rd8(p) == b']' {
                            prev = b']';
                            p += 1;
                            set[0x5d >> 3] = 0x20;
                        }
                        loop {
                            let c = rd8(p);
                            if c == b']' {
                                break;
                            }
                            p += 1;
                            if c == b'-' && prev != 0 && rd8(p) != b']' {
                                let other = rd8(p);
                                p += 1;
                                let (lo, hi) = if prev < other { (prev, other) } else { (other, prev) };
                                for k in lo..=hi {
                                    set[(k >> 3) as usize] |= 1 << (k & 7);
                                }
                                prev = 0;
                            } else {
                                set[(c >> 3) as usize] |= 1 << (c & 7);
                                prev = c;
                            }
                        }
                        if rd8(p) == 0 {
                            return scan_end(ch, count, matched);
                        }
                        if comchr == b'{' as i32 {
                            f = p;
                        }
                        let start = pointer;
                        let mut out = pointer;
                        let mut first = start; // moves with each suppressed character, so "nothing read" stays start == out
                        src.un_inc(ch);
                        loop {
                            if widthset != 0 {
                                let w = width;
                                width = width.wrapping_sub(1);
                                if w == 0 {
                                    break;
                                }
                            }
                            ch = src.inc();
                            if ch == -1 || ((set[(ch >> 3) as usize] ^ reject) & (1 << (ch & 7))) == 0 {
                                src.un_inc(ch);
                                break;
                            }
                            if suppress != 0 {
                                first += 1;
                            } else {
                                *(out as *mut u8) = ch as u8;
                                out += 1;
                            }
                        }
                        if first == out {
                            return scan_end(ch, count, matched);
                        }
                        if suppress == 0 {
                            count += 1;
                            if comchr != b'c' as i32 {
                                *(out as *mut u8) = 0;
                            }
                        }
                        false
                    }
                    b'c' | b's' | b'{' | b'e' | b'f' | b'g' => stop(&format!("sscanf with a conversion the port does not cover (%c %s %[ or floating point): format {:?}, text {:?}", cstr_of(format), cstr_of(string))),
                    _ => {
                        // a literal after '%' (as "%%"): it must match; the argument is given back
                        if rd8(f) as i32 != ch {
                            src.un_inc(ch);
                            break;
                        }
                        matched = matched.wrapping_sub(1);
                        if suppress == 0 {
                            ap = saved_ap;
                        }
                        false
                    }
                };
                if integer {
                    if !done {
                        loop {
                            let digit = if comchr == b'x' as i32 || comchr == b'p' as i32 {
                                if ctype(ch as u32) & 0x80 != 0 {
                                    number = number.wrapping_shl(4);
                                    if ctype(ch as u32) & 4 == 0 {
                                        ch = (ch & !0x20) - 7;
                                    }
                                    true
                                } else {
                                    false
                                }
                            } else if ctype(ch as u32) & 4 != 0 && !(comchr == b'o' as i32 && ch >= b'8' as i32) {
                                number = if comchr == b'o' as i32 { number.wrapping_shl(3) } else { number.wrapping_mul(10) };
                                true
                            } else {
                                false
                            };
                            if !digit {
                                src.un_inc(ch);
                                break;
                            }
                            started += 1;
                            number = number.wrapping_add(ch - 0x30);
                            if widthset != 0 {
                                width = width.wrapping_sub(1);
                                if width == 0 {
                                    break;
                                }
                            }
                            ch = src.inc();
                        }
                    }
                    if negative {
                        number = number.wrapping_neg();
                    }
                    if started == 0 {
                        return scan_end(ch, count, matched);
                    }
                    if suppress == 0 {
                        count += 1;
                        store(pointer, number, longone);
                    }
                }
                matched = matched.wrapping_add(1);
                f += 1;
            } else {
                // a literal character of the format
                ch = src.inc();
                let want = rd8(f) as i32;
                f += 1;
                if want != ch {
                    src.un_inc(ch);
                    break;
                }
                if ctype(ch as u32) & 0x8000 != 0 {
                    let second = src.inc();
                    let want = rd8(f) as i32;
                    f += 1;
                    if want != second {
                        src.un_inc(second);
                        src.un_inc(ch);
                        break;
                    }
                    src.count -= 1;
                }
            }
            if ch == -1 && (rd8(f) != b'%' || rd8(f + 1) != b'n') {
                return if count != 0 || matched != 0 { count } else { -1 };
            }
            if rd8(f) == 0 {
                break;
            }
        }
    }
    scan_end(ch, count, matched)
}

fn cstr_of(p: usize) -> String {
    let mut v = Vec::new();
    let mut k = 0;
    while k < 200 && unsafe { rd8(p + k) } != 0 {
        v.push(unsafe { rd8(p + k) });
        k += 1;
    }
    String::from_utf8_lossy(&v).into_owned()
}

/// `_input`'s end (0x94da0c): at EOF, -1 when nothing was matched nor assigned.
fn scan_end(ch: i32, count: i32, matched: u8) -> i32 {
    if ch == -1 && count == 0 && matched == 0 {
        -1
    } else {
        count
    }
}

/// The store of an integer conversion: a word when `h` brought the size to 0, a dword otherwise.
unsafe fn store(pointer: usize, v: i32, longone: i8) {
    if longone != 0 {
        *(pointer as *mut i32) = v;
    } else {
        *(pointer as *mut u16) = v as u16;
    }
}

core::arch::global_asm!(
    ".globl _vc6_sscanf_entry",
    "_vc6_sscanf_entry:",
    "lea eax, [esp + 12]",
    "push eax",
    "push dword ptr [esp + 12]",
    "push dword ptr [esp + 12]",
    "call {sscanf_v}",
    "add esp, 12",
    "ret",
    sscanf_v = sym sscanf_v,
);

extern "C" {
    fn vc6_sscanf_entry();
}

/// Original: `atol` (0x947311, cdecl): blanks, a sign, then decimal digits (wrapping as the original).
pub unsafe extern "C" fn atol(s: usize) -> i32 {
    c_locale();
    let mut p = s;
    while ctype(rd8(p) as u32) & 8 != 0 {
        p += 1;
    }
    let sign = rd8(p);
    if sign == b'-' || sign == b'+' {
        p += 1;
    }
    let mut total: i32 = 0;
    while ctype(rd8(p) as u32) & 4 != 0 {
        total = total.wrapping_mul(10).wrapping_add((rd8(p) - b'0') as i32);
        p += 1;
    }
    if sign == b'-' { total.wrapping_neg() } else { total }
}

/// Original: `clock` (0x947299, cdecl): milliseconds since the start-up (`__inittime`).
pub unsafe extern "C" fn clock() -> i32 {
    let mut ft = [0u32; 2];
    type GetSystemTimeAsFileTime = unsafe extern "system" fn(*mut u32);
    iat::<GetSystemTimeAsFileTime>(IAT_GET_SYSTEM_TIME_AS_FILE_TIME)(ft.as_mut_ptr());
    let now = ((ft[1] as u64) << 32 | ft[0] as u64) as i64;
    let start = ((rd(ITIMESTART + 4) as u64) << 32 | rd(ITIMESTART) as u64) as i64;
    (now.wrapping_sub(start) / 10000) as i32
}

/// Original: `getenv` (0x947480, cdecl): the value after `name=` in `_environ`. simplification: the name is compared
/// ignoring the case of ASCII letters; the original asks `CompareStringA(NORM_IGNORECASE)` (0x94dede), which agrees on
/// the variable names the game reads.
pub unsafe extern "C" fn getenv(name: usize) -> usize {
    if rd(ENV_INITIALIZED) == 0 || rd(ENVIRON) == 0 || name == 0 {
        return 0; // simplification: no wide environment (`_wenviron`) to convert in this process
    }
    let n = strlen(name);
    let mut e = rd(ENVIRON);
    while rd(e) != 0 {
        let s = rd(e);
        if strlen(s) > n && rd8(s + n) == b'=' && (0..n).all(|k| fold(rd8(s + k)) == fold(rd8(name + k))) {
            return s + n + 1;
        }
        e += 4;
    }
    0
}

/// Original: `_mbctoupper` (0x9533e0, cdecl), for single bytes (a double-byte character is returned as it is).
unsafe fn mbctoupper(c: u32) -> u32 {
    if c <= 0xff && rd8(MBCTYPE + 1 + c as usize) & 0x20 != 0 {
        return rd8(MBCASEMAP + c as usize) as u32;
    }
    c
}

/// Original: `_chdir` (0x953344, cdecl): the current folder, and the drive's "=X:" variable as Windows keeps it.
pub unsafe extern "C" fn chdir(path: usize) -> i32 {
    type SetCurrentDirectoryA = unsafe extern "system" fn(usize) -> i32;
    type GetCurrentDirectoryA = unsafe extern "system" fn(u32, *mut u8) -> u32;
    type SetEnvironmentVariableA = unsafe extern "system" fn(*const u8, *const u8) -> i32;
    let mut cur = [0u8; 0x108];
    if iat::<SetCurrentDirectoryA>(0x967140)(path) != 0 && iat::<GetCurrentDirectoryA>(0x967190)(0x105, cur.as_mut_ptr()) != 0 {
        let c = cur[0];
        if (c == b'\\' || c == b'/') && c == cur[1] {
            return 0; // a UNC path: no drive variable
        }
        let name = [b'=', mbctoupper(c as u32) as u8, b':', 0];
        if iat::<SetEnvironmentVariableA>(0x967048)(name.as_ptr(), cur.as_ptr()) != 0 {
            return 0;
        }
    }
    dosmaperr(iat::<GetLastError>(IAT_GET_LAST_ERROR)());
    -1
}

/// Original: `atoi` (0x94739c, cdecl).
pub unsafe extern "C" fn atoi(s: usize) -> i32 {
    atol(s)
}

// ---------- time zone and file times ----------

const TZ_DONE: usize = 0xde3118; // first_time of __tzset
const TZAPIUSED: usize = 0xde3060; // tzapiused
const TZINFO: usize = 0xde3068; // TIME_ZONE_INFORMATION
const TIMEZONE: usize = 0xad91f8; // _timezone
const DAYLIGHT: usize = 0xad91fc; // _daylight
const DSTBIAS: usize = 0xad9200; // _dstbias
const TZNAME: usize = 0xad9284; // _tzname[2] (pointers)
const LAST_TZ: usize = 0xde3114; // lastTZ
const DSTSTART: usize = 0xad9290; // {yr, yd, ms}
const DSTEND: usize = 0xad92a0; // {yr, yd, ms}
const DAYS: usize = 0xad9858; // _days[month] (month 1..12)
const LPDAYS: usize = 0xad9824; // _lpdays[month]

unsafe fn rdw(a: usize) -> i32 {
    *(a as *const u16) as i32
}

unsafe fn rdi(a: usize) -> i32 {
    *(a as *const i32)
}

/// Original: `__tzset` (0x94c9ae) and `_tzset_lk` (0x94c9c3): the zone from `TZ` or from Windows, once.
unsafe fn tzset() {
    if rd(TZ_DONE) != 0 {
        return;
    }
    tzset_lk();
    wr(TZ_DONE, rd(TZ_DONE) + 1);
}

unsafe fn tzset_lk() {
    wr(TZAPIUSED, 0);
    wr(DSTEND, usize::MAX);
    wr(DSTSTART, usize::MAX);
    let tz = getenv(0x971658);
    if tz == 0 {
        type GetTimeZoneInformation = unsafe extern "system" fn(usize) -> u32;
        if iat::<GetTimeZoneInformation>(0x967150)(TZINFO) == u32::MAX {
            return;
        }
        let bias = rdi(TZINFO);
        let std_bias = rdi(TZINFO + 0x54);
        wr(TIMEZONE, bias.wrapping_mul(60) as usize);
        wr(TZAPIUSED, 1);
        if rdw(TZINFO + 0x46) != 0 {
            wr(TIMEZONE, bias.wrapping_add(std_bias).wrapping_mul(60) as usize);
        }
        let dl_bias = rdi(TZINFO + 0xa8);
        if rdw(TZINFO + 0x9a) != 0 && dl_bias != 0 {
            wr(DAYLIGHT, 1);
            wr(DSTBIAS, dl_bias.wrapping_sub(std_bias).wrapping_mul(60) as usize);
        } else {
            wr(DAYLIGHT, 0);
            wr(DSTBIAS, 0);
        }
        type W2M = unsafe extern "system" fn(u32, u32, usize, i32, usize, i32, usize, *mut i32) -> i32;
        let w2m = iat::<W2M>(IAT_WIDE_CHAR_TO_MULTI_BYTE);
        let mut used = 0i32;
        let name0 = rd(TZNAME);
        if w2m(rd(LC_CODEPAGE) as u32, 0x220, TZINFO + 4, -1, name0, 0x3f, 0, &mut used) != 0 && used == 0 {
            wr8(name0 + 0x3f, 0);
        } else {
            wr8(name0, 0);
        }
        let name1 = rd(TZNAME + 4);
        if w2m(rd(LC_CODEPAGE) as u32, 0x220, TZINFO + 0x58, -1, name1, 0x3f, 0, &mut used) != 0 && used == 0 {
            wr8(name1 + 0x3f, 0);
        } else {
            wr8(name1, 0);
        }
        return;
    }
    if rd8(tz) == 0 {
        return;
    }
    let last = rd(LAST_TZ);
    if last != 0 && strcmp(tz, last) == 0 {
        return;
    }
    free(rd(LAST_TZ));
    let copy = malloc(strlen(tz) + 1);
    wr(LAST_TZ, copy);
    if copy == 0 {
        return;
    }
    core::ptr::copy_nonoverlapping(tz as *const u8, copy as *mut u8, strlen(tz) + 1);
    strncpy(rd(TZNAME), tz, 3);
    wr8(rd(TZNAME) + 3, 0);
    let mut p = tz + 3;
    let negative = rd8(p) == b'-';
    if negative {
        p += 1;
    }
    let mut t = atol(p).wrapping_mul(3600);
    while rd8(p) == b'+' || rd8(p).is_ascii_digit() {
        p += 1;
    }
    if rd8(p) == b':' {
        p += 1;
        t = t.wrapping_add(atol(p).wrapping_mul(60));
        while rd8(p).is_ascii_digit() {
            p += 1;
        }
        if rd8(p) == b':' {
            p += 1;
            t = t.wrapping_add(atol(p));
            while rd8(p).is_ascii_digit() {
                p += 1;
            }
        }
    }
    wr(TIMEZONE, if negative { t.wrapping_neg() } else { t } as usize);
    let dst = rd8(p) as i8 as i32;
    wr(DAYLIGHT, dst as usize);
    if dst != 0 {
        strncpy(rd(TZNAME + 4), p, 3);
        wr8(rd(TZNAME + 4) + 3, 0);
    } else {
        wr8(rd(TZNAME + 4), 0);
    }
}

/// Original: `strcmp` (0x94f4e0).
unsafe extern "C" fn strcmp(a: usize, b: usize) -> i32 {
    let mut k = 0;
    loop {
        let (x, y) = (rd8(a + k), rd8(b + k));
        if x != y {
            return if x < y { -1 } else { 1 };
        }
        if x == 0 {
            return 0;
        }
        k += 1;
    }
}

unsafe fn month_days(year: i32, month: i32) -> i32 {
    rdi(if year & 3 == 0 { LPDAYS } else { DAYS } + month as usize * 4)
}

/// Original: `cvtdate` (0x94cdcd): the year day and millisecond of the start (`trantype` 1) or end of daylight time.
#[allow(clippy::too_many_arguments)]
unsafe fn cvtdate(trantype: i32, datetype: i32, year: i32, month: i32, week: i32, dayofweek: i32, date: i32, hour: i32, min: i32, sec: i32, msec: i32) {
    let mut yearday;
    if datetype == 1 {
        yearday = 1 + month_days(year, month);
        let wdayfirst = (year * 365 + yearday + ((year - 1) >> 2) - 25563) % 7;
        yearday += week * 7 - wdayfirst + dayofweek - if wdayfirst <= dayofweek { 7 } else { 0 };
        if week == 5 && yearday > month_days(year, month + 1) {
            yearday -= 7;
        }
    } else {
        yearday = month_days(year, month) + date;
    }
    if trantype == 1 {
        wr(DSTSTART + 4, yearday as usize);
        wr(DSTSTART + 8, ((((hour * 60 + min) * 60 + sec) * 1000) + msec) as usize);
        wr(DSTSTART, year as usize);
    } else {
        let mut ms = ((hour * 60 + min) * 60 + rdi(DSTBIAS) + sec) * 1000 + msec;
        if ms < 0 {
            ms += 86_400_000;
            yearday -= 1;
        } else if ms >= 86_400_000 {
            ms -= 86_400_000;
            yearday += 1;
        }
        wr(DSTEND + 4, yearday as usize);
        wr(DSTEND + 8, ms as usize);
        wr(DSTEND, year as usize);
    }
}

/// The static `tm` that `gmtime` and `localtime` return (0xde3120).
const TB: usize = 0xde3120;

/// Original: `gmtime` (0x94cf0d, cdecl): the UTC broken-down time in the static `tm`, null for a negative time.
pub(crate) unsafe extern "C" fn gmtime(timp: usize) -> usize {
    let mut caltim = rdi(timp);
    if caltim < 0 {
        return 0;
    }
    let four = caltim / 126_230_400; // seconds in four years
    caltim -= four * 126_230_400;
    let mut year = four * 4 + 70;
    let mut leap = false;
    if caltim >= 31_536_000 {
        caltim -= 31_536_000;
        year += 1;
        if caltim >= 31_536_000 {
            caltim -= 31_536_000;
            year += 1;
            if caltim >= 31_622_400 {
                year += 1;
                caltim -= 31_622_400;
            } else {
                leap = true;
            }
        }
    }
    let t = |k: usize, v: i32| *((TB + 4 * k) as *mut i32) = v;
    t(5, year);
    let yday = caltim / 86_400;
    t(7, yday);
    caltim -= yday * 86_400;
    let mdays = if leap { 0xad9828 } else { 0xad985c }; // _lpdays / _days
    let mut mon = 1;
    while rdi(mdays + 4 * mon) < yday {
        mon += 1;
    }
    mon -= 1;
    t(4, mon as i32);
    t(3, yday - rdi(mdays + 4 * mon));
    t(6, (rdi(timp) / 86_400 + 4) % 7);
    let hour = caltim / 3600;
    t(2, hour);
    caltim -= hour * 3600;
    let min = caltim / 60;
    t(1, min);
    t(0, caltim - min * 60);
    t(8, 0);
    TB
}

/// Original: `localtime` (0x946c40, cdecl): the local broken-down time in the static `tm` (`gmtime`'s), with the
/// zone and daylight time; near the ends of the `time_t` range it corrects the fields one by one, as VC6 does.
pub(crate) unsafe extern "C" fn localtime(ptime: usize) -> usize {
    if rdi(ptime) < 0 {
        return 0;
    }
    tzset();
    let f = |k: usize| (TB + 4 * k) as *mut i32;
    let dst = |p: usize| isindst(rdi(p + 0x14), rdi(p + 0x1c), rdi(p + 8), rdi(p + 4), rdi(p));
    let mut ltime = rdi(ptime);
    if ltime > 0x3f480 && ltime < 0x7ffc0b7f {
        ltime = ltime.wrapping_sub(rdi(TIMEZONE));
        let p = gmtime(&ltime as *const i32 as usize);
        if rd(DAYLIGHT) != 0 && dst(p) {
            ltime = ltime.wrapping_sub(rdi(DSTBIAS));
            let p = gmtime(&ltime as *const i32 as usize);
            *f(8) = 1;
            return p;
        }
        return p;
    }
    let p = gmtime(ptime);
    let mut l = *f(0);
    if dst(p) {
        l = l.wrapping_sub(rdi(DSTBIAS));
    }
    ltime = l.wrapping_sub(rdi(TIMEZONE));
    *f(0) = ltime % 60;
    if *f(0) < 0 {
        *f(0) += 60;
        ltime -= 60;
    }
    ltime = ltime / 60 + *f(1);
    *f(1) = ltime % 60;
    if *f(1) < 0 {
        *f(1) += 60;
        ltime -= 60;
    }
    ltime = ltime / 60 + *f(2);
    *f(2) = ltime % 24;
    if *f(2) < 0 {
        *f(2) += 24;
        ltime -= 24;
    }
    ltime /= 24;
    if ltime > 0 {
        *f(6) = (*f(6) + ltime) % 7;
        *f(3) += ltime;
        *f(7) += ltime;
    } else if ltime < 0 {
        *f(6) = (*f(6) + ltime + 7) % 7;
        *f(3) += ltime;
        if *f(3) > 0 {
            *f(7) += ltime;
        } else {
            *f(3) += 31;
            *f(5) -= 1;
            *f(7) = 364;
            *f(4) = 11;
        }
    }
    TB
}

/// Original: `_isindst` (0x94cc21): is the time (`year` since 1900, `yday`, h:m:s) in daylight time.
unsafe fn isindst(year: i32, yday: i32, hour: i32, min: i32, sec: i32) -> bool {
    if rd(DAYLIGHT) == 0 {
        return false;
    }
    if year != rdi(DSTSTART) || year != rdi(DSTEND) {
        if rd(TZAPIUSED) != 0 {
            let d = TZINFO + 0x98; // DaylightDate
            if rdw(d) == 0 {
                cvtdate(1, 1, year, rdw(d + 2), rdw(d + 6), rdw(d + 4), 0, rdw(d + 8), rdw(d + 10), rdw(d + 12), rdw(d + 14));
            } else {
                cvtdate(1, 0, year, rdw(d + 2), 0, 0, rdw(d + 6), rdw(d + 8), rdw(d + 10), rdw(d + 12), rdw(d + 14));
            }
            let s = TZINFO + 0x44; // StandardDate
            if rdw(s) == 0 {
                cvtdate(0, 1, year, rdw(s + 2), rdw(s + 6), rdw(s + 4), 0, rdw(s + 8), rdw(s + 10), rdw(s + 12), rdw(s + 14));
            } else {
                cvtdate(0, 0, year, rdw(s + 2), 0, 0, rdw(s + 6), rdw(s + 8), rdw(s + 10), rdw(s + 12), rdw(s + 14));
            }
        } else {
            cvtdate(1, 1, year, 4, 1, 0, 0, 2, 0, 0, 0);
            cvtdate(0, 1, year, 10, 5, 0, 0, 2, 0, 0, 0);
        }
    }
    let (start, end) = (rdi(DSTSTART + 4), rdi(DSTEND + 4));
    if start < end {
        if yday < start || yday > end {
            return false;
        }
        if yday > start && yday < end {
            return true;
        }
    } else {
        if yday < end || yday > start {
            return true;
        }
        if yday > end && yday < start {
            return false;
        }
    }
    let ms = ((hour * 60 + min) * 60 + sec) * 1000;
    if yday == start { ms >= rdi(DSTSTART + 8) } else { ms < rdi(DSTEND + 8) }
}

/// Original: `__loctotime_t` (0x94c490): local date and time to `time_t` (-1 outside 1970..2038). simplification: the
/// original's `tm` has its minutes and seconds unset when it asks `_isindst` (stack garbage, only read on the day the
/// daylight time starts or ends); here they are 0.
unsafe fn loctotime_t(yr: i32, mo: i32, dy: i32, hr: i32, mn: i32, sc: i32, dstflag: i32) -> i32 {
    let yr = yr - 1900;
    if !(70..=138).contains(&yr) {
        return -1;
    }
    let mut days = rdi(DAYS + mo as usize * 4) + dy;
    if yr & 3 == 0 && mo > 2 {
        days += 1;
    }
    tzset();
    let total_days = yr.wrapping_mul(365).wrapping_add(((yr - 1) >> 2) + days);
    let mut t = total_days.wrapping_mul(24).wrapping_add(hr).wrapping_mul(60).wrapping_add(mn).wrapping_mul(60)
        .wrapping_add(rdi(TIMEZONE)).wrapping_add(sc).wrapping_add(0x7c55_8180);
    if dstflag == 1 || (dstflag == -1 && rd(DAYLIGHT) != 0 && isindst(yr, days, hr, 0, 0)) {
        t = t.wrapping_add(rdi(DSTBIAS));
    }
    t
}

/// Original: `__timet_from_ft` (0x94697c): a FILETIME to local `time_t`, -1 when zero or invalid.
unsafe fn timet_from_ft(ft: usize) -> i32 {
    if rd(ft) == 0 && rd(ft + 4) == 0 {
        return -1;
    }
    let mut local = [0u32; 2];
    let mut st = [0u16; 8];
    type FtToLocal = unsafe extern "system" fn(usize, *mut u32) -> i32;
    type FtToSystem = unsafe extern "system" fn(*const u32, *mut u16) -> i32;
    if iat::<FtToLocal>(0x96718c)(ft, local.as_mut_ptr()) == 0 || iat::<FtToSystem>(0x967188)(local.as_ptr(), st.as_mut_ptr()) == 0 {
        return -1;
    }
    loctotime_t(st[0] as i32, st[1] as i32, st[3] as i32, st[4] as i32, st[5] as i32, st[6] as i32, -1)
}

/// The UTC SYSTEMTIME of `time`'s last time zone query (`time`'s static, 16 bytes).
const TIME_LAST_UTC: usize = 0xde2fe0;
/// The daylight flag `time` worked out with that query (1, 0, or -1 when GetTimeZoneInformation failed).
const TIME_LAST_DST: usize = 0xde2fd8;

/// Original: `time` (0x946ebb, cdecl): the clock as `time_t`. GetLocalTime and GetSystemTime; the time zone is asked
/// again only when the UTC minute (year, month, day, hour, minute) changed since the last call; the local time goes
/// through `__loctotime_t` with that daylight flag. Stores it at `out` when not null.
pub unsafe extern "C" fn time(out: *mut i32) -> i32 {
    type GetTime = unsafe extern "system" fn(*mut u16);
    let (mut local, mut utc) = ([0u16; 8], [0u16; 8]);
    iat::<GetTime>(0x967148)(local.as_mut_ptr()); // GetLocalTime
    iat::<GetTime>(0x96714c)(utc.as_mut_ptr()); // GetSystemTime
    let last = TIME_LAST_UTC as *const u16;
    let dst = if [5, 4, 3, 1, 0].iter().all(|&k| utc[k] == *last.add(k)) {
        rdi(TIME_LAST_DST)
    } else {
        let mut tzi = [0u8; 0xac];
        type GetTimeZoneInformation = unsafe extern "system" fn(*mut u8) -> u32;
        let flag = match iat::<GetTimeZoneInformation>(0x967150)(tzi.as_mut_ptr()) {
            u32::MAX => -1,
            // TIME_ZONE_ID_DAYLIGHT with a DaylightDate (wMonth) and a DaylightBias
            2 if u16::from_le_bytes([tzi[0x9a], tzi[0x9b]]) != 0 && i32::from_le_bytes(tzi[0xa8..0xac].try_into().unwrap()) != 0 => 1,
            _ => 0,
        };
        core::ptr::copy_nonoverlapping(utc.as_ptr(), TIME_LAST_UTC as *mut u16, 8);
        wr(TIME_LAST_DST, flag as usize);
        flag
    };
    let t = loctotime_t(local[0] as i32, local[1] as i32, local[3] as i32, local[4] as i32, local[5] as i32, local[6] as i32, dst);
    if !out.is_null() {
        *out = t;
    }
    t
}

/// The `_finddata_t` from a WIN32_FIND_DATAA (`_findfirst` and `_findnext`).
unsafe fn fill_finddata(out: usize, fd: &[u8; 0x140]) {
    let base = fd.as_ptr() as usize;
    let attr = rd(base);
    wr(out, if attr == 0x80 { 0 } else { attr });
    wr(out + 4, timet_from_ft(base + 4) as usize);
    wr(out + 8, timet_from_ft(base + 0xc) as usize);
    wr(out + 0xc, timet_from_ft(base + 0x14) as usize);
    wr(out + 0x10, rd(base + 0x20));
    let n = strlen(base + 0x2c) + 1;
    core::ptr::copy_nonoverlapping((base + 0x2c) as *const u8, (out + 0x14) as *mut u8, n);
}

unsafe fn find_error() -> i32 {
    let e = iat::<GetLastError>(IAT_GET_LAST_ERROR)();
    wr(ERRNO, match e {
        2 | 3 | 0x12 => 2,
        8 => 12,
        _ => 22,
    });
    -1
}

/// Original: `_findfirst` (0x9467ce, cdecl).
pub unsafe extern "C" fn findfirst(spec: usize, out: usize) -> isize {
    let mut fd = [0u8; 0x140];
    type FindFirstFileA = unsafe extern "system" fn(usize, *mut u8) -> isize;
    let h = iat::<FindFirstFileA>(0x96717c)(spec, fd.as_mut_ptr());
    if h == -1 {
        return find_error() as isize;
    }
    fill_finddata(out, &fd);
    h
}

/// Original: `_findnext` (0x946898, cdecl).
pub unsafe extern "C" fn findnext(h: isize, out: usize) -> i32 {
    let mut fd = [0u8; 0x140];
    type FindNextFileA = unsafe extern "system" fn(isize, *mut u8) -> i32;
    if iat::<FindNextFileA>(0x967180)(h, fd.as_mut_ptr()) == 0 {
        return find_error();
    }
    fill_finddata(out, &fd);
    0
}

/// Original: `_findclose` (0x94695d, cdecl).
pub unsafe extern "C" fn findclose(h: isize) -> i32 {
    type FindClose = unsafe extern "system" fn(isize) -> i32;
    if iat::<FindClose>(0x967184)(h) == 0 {
        wr(ERRNO, 22);
        return -1;
    }
    0
}

// ---------- folders and file status ----------

/// Original: `_getdcwd` (0x946db3) for the current drive (`_getcwd`, 0x946da0, cdecl): the current folder into `buf`
/// (a new block of the heap when `buf` is null, as large as `maxlen` or the path).
pub unsafe extern "C" fn getcwd(buf: usize, maxlen: i32) -> usize {
    let mut path = [0u8; 0x108];
    type GetCurrentDirectoryA = unsafe extern "system" fn(u32, *mut u8) -> u32;
    let n = iat::<GetCurrentDirectoryA>(0x967190)(0x104, path.as_mut_ptr());
    if n == 0 {
        return 0;
    }
    let len = n as i32 + 1;
    if len > 0x104 {
        return 0;
    }
    let mut out = buf;
    if out == 0 {
        out = malloc(len.max(maxlen) as usize);
        if out == 0 {
            wr(ERRNO, 12);
            return 0;
        }
    } else if len > maxlen {
        wr(ERRNO, 34);
        return 0;
    }
    core::ptr::copy_nonoverlapping(path.as_ptr(), out as *mut u8, strlen(path.as_ptr() as usize) + 1);
    out
}

/// Original: `_getdrive` (0x9473a7, cdecl): 1 for A: ..., 0 for a UNC current folder.
pub unsafe extern "C" fn getdrive() -> i32 {
    let mut path = [0u8; 0x104];
    type GetCurrentDirectoryA = unsafe extern "system" fn(u32, *mut u8) -> u32;
    if iat::<GetCurrentDirectoryA>(0x967190)(0x104, path.as_mut_ptr()) != 0 && path[1] == b':' {
        return toupper(path[0] as i32) - 0x40;
    }
    0
}

/// Original: `_access` (0x9478d8, cdecl): exists, and writable when `mode` asks it.
pub unsafe extern "C" fn access(path: usize, mode: u32) -> i32 {
    type GetFileAttributesA = unsafe extern "system" fn(usize) -> u32;
    let attr = iat::<GetFileAttributesA>(0x96713c)(path);
    if attr == u32::MAX {
        dosmaperr(iat::<GetLastError>(IAT_GET_LAST_ERROR)());
        return -1;
    }
    if attr & 1 != 0 && mode & 2 != 0 {
        wr(ERRNO, 0xd);
        wr(DOSERRNO, 5);
        return -1;
    }
    0
}

/// Original: `_fullpath` (0x94e159), for a non-empty path.
unsafe fn fullpath(buf: usize, path: usize, maxlen: u32) -> usize {
    if path == 0 || rd8(path) == 0 {
        return getcwd(buf, maxlen as i32);
    }
    let (out, max) = if buf == 0 {
        let b = malloc(0x104);
        if b == 0 {
            wr(ERRNO, 12);
            return 0;
        }
        (b, 0x104)
    } else {
        (buf, maxlen)
    };
    let mut name = 0usize;
    type GetFullPathNameA = unsafe extern "system" fn(usize, u32, usize, *mut usize) -> u32;
    let n = iat::<GetFullPathNameA>(0x967194)(path, max, out, &mut name);
    if n >= max {
        if buf == 0 {
            free(out);
        }
        wr(ERRNO, 0x22);
        return 0;
    }
    if n == 0 {
        if buf == 0 {
            free(out);
        }
        dosmaperr(iat::<GetLastError>(IAT_GET_LAST_ERROR)());
        return 0;
    }
    out
}

unsafe fn strpbrk(s: usize, set: usize) -> usize {
    let mut p = s;
    while rd8(p) != 0 {
        if strchr(set, rd8(p) as i32) != 0 {
            return p;
        }
        p += 1;
    }
    0
}

/// Original: `IsRootUNCName` (0x947868): "\\server\share" with nothing (or a separator) after.
unsafe fn is_root_unc_name(path: usize) -> bool {
    let sep = |c: u8| c == b'\\' || c == b'/';
    if strlen(path) < 5 || !sep(rd8(path)) || !sep(rd8(path + 1)) {
        return false;
    }
    let mut p = path + 3;
    while rd8(p) != 0 && !sep(rd8(p)) {
        p += 1;
    }
    if rd8(p) == 0 {
        return false;
    }
    p += 1;
    if rd8(p) == 0 {
        return false;
    }
    while rd8(p) != 0 && !sep(rd8(p)) {
        p += 1;
    }
    rd8(p) == 0 || rd8(p + 1) == 0
}

/// Original: `_dtoxmode` (0x9474fd): the `st_mode` from the attributes and the name (folder, read only, an executable
/// extension; the owner's bits copied to group and others).
unsafe fn dtoxmode(attr: u32, path: usize) -> u16 {
    let attr = attr & 0xff;
    let p = if rd8(path + 1) == b':' { path + 2 } else { path };
    let c = rd8(p);
    let mut mode: u32 = if ((c == b'\\' || c == b'/') && rd8(p + 1) == 0) || attr & 0x10 != 0 || c == 0 { 0x4040 } else { 0x8000 };
    mode |= ((!attr & 1) | 2) << 7;
    let mut dot = 0usize;
    let mut q = path;
    while rd8(q) != 0 {
        if rd8(q) == b'.' {
            dot = q;
        }
        q += 1;
    }
    if dot != 0 && [0x971434usize, 0x97142c, 0x971424, 0x97141c].iter().any(|&e| stricmp(dot, e) == 0) {
        mode |= 0x40;
    }
    mode |= (mode >> 3) & 0x38;
    mode |= (mode >> 6) & 7;
    mode as u16
}

/// Original: `_stat` (0x9475b5, cdecl).
pub unsafe extern "C" fn stat(path: usize, out: usize) -> i32 {
    let enoent = || {
        wr(ERRNO, 2);
        wr(DOSERRNO, 2);
        -1
    };
    if strpbrk(path, 0x971440) != 0 {
        return enoent();
    }
    let drive = if rd8(path + 1) == b':' {
        if rd8(path) != 0 && rd8(path + 2) == 0 {
            return enoent();
        }
        tolower(rd8(path) as i8 as i32) - 0x60
    } else {
        getdrive()
    };
    let mut fd = [0u8; 0x140];
    let fdp = fd.as_mut_ptr() as usize;
    type FindFirstFileA = unsafe extern "system" fn(usize, usize) -> isize;
    type FindClose = unsafe extern "system" fn(isize) -> i32;
    let h = iat::<FindFirstFileA>(0x96717c)(path, fdp);
    let (attr, size);
    if h == -1 {
        // a drive's root or a UNC share: a folder dated 1/1/1980
        if strpbrk(path, 0x97143c) == 0 {
            return enoent();
        }
        let mut full = [0u8; 0x104];
        let f = fullpath(full.as_mut_ptr() as usize, path, 0x104);
        if f == 0 || (strlen(f) != 3 && !is_root_unc_name(f)) {
            return enoent();
        }
        type GetDriveTypeA = unsafe extern "system" fn(usize) -> u32;
        if iat::<GetDriveTypeA>(0x967100)(f) <= 1 {
            return enoent();
        }
        attr = 0x10;
        size = 0;
        let t = loctotime_t(1980, 1, 1, 0, 0, 0, -1);
        wr(out + 0x1c, t as usize);
        wr(out + 0x18, t as usize);
        wr(out + 0x20, t as usize);
    } else {
        let time = |ft: usize| -> Option<i32> {
            let mut local = [0u32; 2];
            let mut st = [0u16; 8];
            type FtToLocal = unsafe extern "system" fn(usize, *mut u32) -> i32;
            type FtToSystem = unsafe extern "system" fn(*const u32, *mut u16) -> i32;
            if iat::<FtToLocal>(0x96718c)(ft, local.as_mut_ptr()) == 0 || iat::<FtToSystem>(0x967188)(local.as_ptr(), st.as_mut_ptr()) == 0 {
                return None;
            }
            Some(loctotime_t(st[0] as i32, st[1] as i32, st[3] as i32, st[4] as i32, st[5] as i32, st[6] as i32, -1))
        };
        let fail = || {
            dosmaperr(iat::<GetLastError>(IAT_GET_LAST_ERROR)());
            iat::<FindClose>(0x967184)(h);
            -1
        };
        let Some(mtime) = time(fdp + 0x14) else { return fail() };
        wr(out + 0x1c, mtime as usize);
        let atime = if rd(fdp + 0xc) != 0 || rd(fdp + 0x10) != 0 {
            let Some(t) = time(fdp + 0xc) else { return fail() };
            t
        } else {
            mtime
        };
        wr(out + 0x18, atime as usize);
        let ctime = if rd(fdp + 4) != 0 || rd(fdp + 8) != 0 {
            let Some(t) = time(fdp + 4) else { return fail() };
            t
        } else {
            rd(out + 0x1c) as i32
        };
        wr(out + 0x20, ctime as usize);
        iat::<FindClose>(0x967184)(h);
        attr = rd(fdp) as u32;
        size = rd(fdp + 0x20);
    }
    *((out + 6) as *mut u16) = dtoxmode(attr, path);
    wr(out + 0x14, size);
    wr(out, (drive - 1) as usize);
    wr(out + 0x10, (drive - 1) as usize);
    *((out + 8) as *mut u16) = 1;
    *((out + 4) as *mut u16) = 0;
    *((out + 0xc) as *mut u16) = 0;
    *((out + 0xa) as *mut u16) = 0;
    0
}

// ---------- qsort ----------

unsafe fn swap_bytes(a: usize, b: usize, width: usize) {
    if a != b {
        for k in 0..width {
            let t = rd8(a + k);
            wr8(a + k, rd8(b + k));
            wr8(b + k, t);
        }
    }
}

/// Original: `shortsort` (0x945487): selection sort, the largest to the end (the last of equal maxima stays first).
unsafe fn shortsort(lo: usize, hi: usize, width: usize, comp: unsafe extern "C" fn(usize, usize) -> i32) {
    let mut hi = hi;
    while hi > lo {
        let mut max = lo;
        let mut p = lo + width;
        while p <= hi {
            if comp(p, max) > 0 {
                max = p;
            }
            p += width;
        }
        swap_bytes(max, hi, width);
        hi -= width;
    }
}

/// Original: `qsort` (0x945333, cdecl): the Visual C++ 6 quicksort (middle element as pivot, an explicit stack of 30,
/// `shortsort` up to 8 elements). Not stable: the order of equal elements is this algorithm's, which the game relies on.
pub unsafe extern "C" fn qsort(base: usize, num: usize, width: usize, compare: usize) {
    if num < 2 || width == 0 {
        return;
    }
    let comp: unsafe extern "C" fn(usize, usize) -> i32 = core::mem::transmute(compare);
    let (mut lostk, mut histk) = ([0usize; 30], [0usize; 30]);
    let mut stkptr: i32 = 0;
    let mut lo = base;
    let mut hi = base + width * (num - 1);
    loop {
        let size = (hi - lo) / width + 1;
        if size <= 8 {
            shortsort(lo, hi, width, comp);
        } else {
            let mid = lo + (size / 2) * width;
            swap_bytes(mid, lo, width);
            let mut loguy = lo;
            let mut higuy = hi + width;
            loop {
                loop {
                    loguy += width;
                    if !(loguy <= hi && comp(loguy, lo) <= 0) {
                        break;
                    }
                }
                loop {
                    higuy -= width;
                    if !(higuy > lo && comp(higuy, lo) >= 0) {
                        break;
                    }
                }
                if higuy < loguy {
                    break;
                }
                swap_bytes(loguy, higuy, width);
            }
            swap_bytes(lo, higuy, width);
            if (higuy as isize - 1 - lo as isize) >= (hi as isize - loguy as isize) {
                if lo + width < higuy {
                    lostk[stkptr as usize] = lo;
                    histk[stkptr as usize] = higuy - width;
                    stkptr += 1;
                }
                if loguy < hi {
                    lo = loguy;
                    continue;
                }
            } else {
                if loguy < hi {
                    lostk[stkptr as usize] = loguy;
                    histk[stkptr as usize] = hi;
                    stkptr += 1;
                }
                if lo + width < higuy {
                    hi = higuy - width;
                    continue;
                }
            }
        }
        stkptr -= 1;
        if stkptr < 0 {
            return;
        }
        lo = lostk[stkptr as usize];
        hi = histk[stkptr as usize];
    }
}

// ---------- installation ----------

/// The routines hooked at their original addresses: in the standalone exe all of them; in the DLL (proof with
/// `crt_rust.txt`) those with `true`, whose first bytes can be moved to a trampoline.
// ---- setjmp / longjmp (the T2K font engine's errors come back through them) ----------------------------------------
//
// Transcribed from the original, instruction by instruction: `_setjmp3` (0x947998), `longjmp` (0x94791c) and what
// longjmp calls: `_global_unwind2` (0x9451dc, RtlUnwind through the import table), `_local_unwind2` (0x94521e, the
// __finally handlers of the frames between), its handler `_unwind_handler` (0x9451fc) and `_NLG_Notify` (0x9452b2, the
// debugger's notice: three globals at 0xad6bfc). The read probe (`_ValidateEH3RN`'s probe, 0x94e432) is in Rust below.
core::arch::global_asm!(
    ".globl _vc6_setjmp3",
    "_vc6_setjmp3:",
    "mov edx, dword ptr [esp + 4]",
    "mov dword ptr [edx], ebp",
    "mov dword ptr [edx + 4], ebx",
    "mov dword ptr [edx + 8], edi",
    "mov dword ptr [edx + 0xc], esi",
    "mov dword ptr [edx + 0x10], esp",
    "mov eax, dword ptr [esp]",
    "mov dword ptr [edx + 0x14], eax",
    "mov dword ptr [edx + 0x20], 0x56433230",
    "mov dword ptr [edx + 0x24], 0",
    "mov eax, dword ptr fs:[0]",
    "mov dword ptr [edx + 0x18], eax",
    "cmp eax, -1",
    "jne 2f",
    "mov dword ptr [edx + 0x1c], 0xffffffff",
    "jmp 9f",
    "2:",
    "mov ecx, dword ptr [esp + 8]",
    "or ecx, ecx",
    "je 3f",
    "mov eax, dword ptr [esp + 0xc]",
    "mov dword ptr [edx + 0x24], eax",
    "dec ecx",
    "jne 4f",
    "3:",
    "mov eax, dword ptr [eax + 0xc]",
    "mov dword ptr [edx + 0x1c], eax",
    "jmp 9f",
    "4:",
    "mov eax, dword ptr [esp + 0x10]",
    "mov dword ptr [edx + 0x1c], eax",
    "dec ecx",
    "je 9f",
    "push esi",
    "push edi",
    "lea esi, [esp + 0x1c]",
    "lea edi, [edx + 0x28]",
    "cmp ecx, 6",
    "jbe 5f",
    "mov ecx, 6",
    "5:",
    "rep movsd",
    "pop edi",
    "pop esi",
    "9:",
    "sub eax, eax",
    "ret",

    ".globl _vc6_longjmp",
    "_vc6_longjmp:",
    "mov ebx, dword ptr [esp + 4]",
    "mov ebp, dword ptr [ebx]",
    "mov esi, dword ptr [ebx + 0x18]",
    "cmp esi, dword ptr fs:[0]",
    "je 2f",
    "push esi",
    "call _vc6_global_unwind2",
    "add esp, 4",
    "2:",
    "cmp esi, 0",
    "je 6f",
    "lea eax, [ebx + 0x20]",
    "push eax",
    "call {probe}",
    "or eax, eax",
    "je 4f",
    "mov eax, dword ptr [ebx + 0x20]",
    "cmp eax, 0x56433230",
    "jne 4f",
    "mov eax, dword ptr [ebx + 0x24]",
    "or eax, eax",
    "je 6f",
    "push ebx",
    "call eax",
    "jmp 6f",
    "4:",
    "mov eax, dword ptr [ebx + 0x1c]",
    "push eax",
    "push esi",
    "call _vc6_local_unwind2",
    "add esp, 8",
    "6:",
    "push 0",
    "mov eax, dword ptr [ebx + 0x14]",
    "call _vc6_nlg_notify",
    "mov edx, ebx",
    "mov ebx, dword ptr [edx + 4]",
    "mov edi, dword ptr [edx + 8]",
    "mov esi, dword ptr [edx + 0xc]",
    "mov eax, dword ptr [esp + 8]",
    "cmp eax, 1",
    "adc eax, 0",
    "mov esp, dword ptr [edx + 0x10]",
    "add esp, 4",
    "jmp dword ptr [edx + 0x14]",

    ".globl _vc6_global_unwind2",
    "_vc6_global_unwind2:",
    "push ebp",
    "mov ebp, esp",
    "push ebx",
    "push esi",
    "push edi",
    "push ebp",
    "push 0",
    "push 0",
    "lea eax, [.Lvc6_global_unwind2_back]", // eax is free: RtlUnwind returns in it
    "push eax",
    "push dword ptr [ebp + 8]",
    "call dword ptr [0x967158]", // RtlUnwind
    ".Lvc6_global_unwind2_back:",
    "pop ebp",
    "pop edi",
    "pop esi",
    "pop ebx",
    "mov esp, ebp",
    "pop ebp",
    "ret",

    ".globl _vc6_unwind_handler",
    "_vc6_unwind_handler:",
    "mov ecx, dword ptr [esp + 4]",
    "test dword ptr [ecx + 4], 6",
    "mov eax, 1",
    "je 2f",
    "mov eax, dword ptr [esp + 8]",
    "mov edx, dword ptr [esp + 0x10]",
    "mov dword ptr [edx], eax",
    "mov eax, 3",
    "2:",
    "ret",

    ".globl _vc6_local_unwind2",
    "_vc6_local_unwind2:",
    "push ebx",
    "push esi",
    "push edi",
    "mov eax, dword ptr [esp + 0x10]",
    "push eax",
    "push -2",
    "lea eax, [_vc6_unwind_handler]", // eax is free: reloaded at 3
    "push eax",
    "push dword ptr fs:[0]",
    "mov dword ptr fs:[0], esp",
    "3:",
    "mov eax, dword ptr [esp + 0x20]",
    "mov ebx, dword ptr [eax + 8]",
    "mov esi, dword ptr [eax + 0xc]",
    "cmp esi, -1",
    "je 5f",
    "cmp esi, dword ptr [esp + 0x24]",
    "je 5f",
    "lea esi, [esi + esi*2]",
    "mov ecx, dword ptr [ebx + esi*4]",
    "mov dword ptr [esp + 8], ecx",
    "mov dword ptr [eax + 0xc], ecx",
    "cmp dword ptr [ebx + esi*4 + 4], 0",
    "jne 4f",
    "push 0x101",
    "mov eax, dword ptr [ebx + esi*4 + 8]",
    "call _vc6_nlg_notify",
    "call dword ptr [ebx + esi*4 + 8]",
    "4:",
    "jmp 3b",
    "5:",
    "pop dword ptr fs:[0]",
    "add esp, 0xc",
    "pop edi",
    "pop esi",
    "pop ebx",
    "ret",

    ".globl _vc6_nlg_notify",
    "_vc6_nlg_notify:",
    "push ebx",
    "push ecx",
    "mov ebx, 0xad6bfc",
    "mov ecx, dword ptr [ebp + 8]",
    "mov dword ptr [ebx + 8], ecx",
    "mov dword ptr [ebx + 4], eax",
    "mov dword ptr [ebx + 0xc], ebp",
    "pop ecx",
    "pop ebx",
    "ret 4",
    probe = sym probe_read4,
);

extern "C" {
    pub(crate) fn vc6_setjmp3();
    pub(crate) fn vc6_longjmp();
    fn vc6_global_unwind2();
    fn vc6_unwind_handler();
    fn vc6_local_unwind2();
    fn vc6_nlg_notify();
}

#[link(name = "kernel32")]
extern "system" {
    fn IsBadReadPtr(p: usize, size: usize) -> i32;
}

/// Original: the read probe of the jump buffer's cookie (0x94e432, stdcall): 1 when the 4 bytes can be read, 0 when
/// reading them raises an access violation (the original reads them under an SEH frame).
pub(crate) unsafe extern "system" fn probe_read4(p: usize) -> u32 {
    (IsBadReadPtr(p, 4) == 0) as u32
}

fn routines() -> Vec<(Prologue, usize, bool)> {
    vec![
        (Prologue { address: 0x947a13, bytes: &[0x55, 0x8b, 0xec, 0x6a, 0xff] }, win_main_crt_startup as *const () as usize, true),
        (Prologue { address: 0x944e46, bytes: &[0xff, 0x35, 0x08, 0x30, 0xde, 0x00] }, malloc as *const () as usize, true),
        (Prologue { address: 0x944e58, bytes: &[0x83, 0x7c, 0x24, 0x04, 0xe0] }, nh_malloc as *const () as usize, true),
        (Prologue { address: 0x944e84, bytes: &[0xa1, 0x04, 0x44, 0xde, 0x00] }, heap_alloc as *const () as usize, true),
        (Prologue { address: 0x9452ca, bytes: &[0x55, 0x8b, 0xec, 0x51, 0x56] }, free as *const () as usize, true),
        (Prologue { address: 0x945501, bytes: &[0x55, 0x8b, 0xec, 0x56, 0x8b, 0x75, 0x08] }, calloc as *const () as usize, true),
        (Prologue { address: 0x945667, bytes: &[0x55, 0x8b, 0xec, 0x51, 0x83, 0x7d, 0x08, 0x00] }, realloc as *const () as usize, true),
        (Prologue { address: 0x94bef1, bytes: &[0x55, 0x8b, 0xec, 0x51, 0x51] }, msize as *const () as usize, true),
        (Prologue { address: 0x944cf1, bytes: &[0x6a, 0x01, 0xff, 0x74, 0x24, 0x08] }, operator_new as *const () as usize, true),
        (Prologue { address: 0x944c94, bytes: &[0xff, 0x74, 0x24, 0x04] }, operator_delete as *const () as usize, false),
        (Prologue { address: 0x94895b, bytes: &[0xa1, 0x0c, 0x30, 0xde, 0x00] }, callnewh as *const () as usize, true),
        (Prologue { address: 0x94627a, bytes: &[0xff, 0x74, 0x24, 0x04] }, atexit as *const () as usize, false),
        (Prologue { address: 0x94620d, bytes: &[0x56, 0xff, 0x35, 0x38, 0x46, 0xde, 0x00] }, onexit as *const () as usize, true),
        (Prologue { address: 0x945934, bytes: &[0x6a, 0x00, 0x6a, 0x00, 0xff, 0x74, 0x24, 0x0c] }, exit as *const () as usize, true),
        (Prologue { address: 0x945945, bytes: &[0x6a, 0x00, 0x6a, 0x01, 0xff, 0x74, 0x24, 0x0c] }, quick_exit as *const () as usize, true),
        (Prologue { address: 0x945956, bytes: &[0x57, 0x6a, 0x01, 0x5f, 0x39, 0x3d, 0xd4, 0x2f, 0xde, 0x00] }, doexit as *const () as usize, true),
        (Prologue { address: 0x9459ef, bytes: &[0x56, 0x8b, 0x74, 0x24, 0x08] }, initterm as *const () as usize, true),
        (Prologue { address: 0x947b09, bytes: &[0x83, 0x3d, 0x00, 0x30, 0xde, 0x00, 0x01] }, amsg_exit as *const () as usize, true),
        (Prologue { address: 0x94f425, bytes: &[0x56, 0x8b, 0x74, 0x24, 0x08] }, cxx_unhandled_exception_filter as *const () as usize, false),
        (Prologue { address: 0x951d5b, bytes: &[0x0f, 0xb6, 0x44, 0x24, 0x04] }, ismbbtype as *const () as usize, true),
        // the library (standalone exe only: no DLL proof needed beyond the career, they work on their arguments)
        (lib(0x9463af), vector_constructor_iterator as *const () as usize, false),
        (lib(0x9462bb), vector_destructor_iterator as *const () as usize, false),
        (lib(0x946540), strchr as *const () as usize, false),
        (lib(0x945a60), strstr as *const () as usize, false),
        (lib(0x946fa0), strncmp as *const () as usize, false),
        (lib(0x9466d0), strncpy as *const () as usize, false),
        (lib(0x952f5b), strdup as *const () as usize, false),
        (lib(0x946464), bsearch as *const () as usize, false),
        (lib(0x9469fa), srand as *const () as usize, false),
        (lib(0x946a04), rand as *const () as usize, false),
        (lib(0x94643a), remove as *const () as usize, false),
        (lib(0x945ba4), rename as *const () as usize, false),
        (lib(0x945bd2), mkdir as *const () as usize, false),
        (lib(0x944cff), splitpath as *const () as usize, false),
        (lib(0x945b13), makepath as *const () as usize, false),
        (lib(0x9465fc), tolower as *const () as usize, false),
        (lib(0x9471cd), toupper as *const () as usize, false),
        (lib(0x9532a6), strlwr as *const () as usize, false),
        (lib(0x951c50), stricmp as *const () as usize, false),
        (lib(0x947120), strnicmp as *const () as usize, false),
        (lib(0x947063), isxdigit as *const () as usize, false),
        (lib(0x947311), atol as *const () as usize, false),
        (lib(0x94739c), atoi as *const () as usize, false),
        (lib(0x947299), clock as *const () as usize, false),
        (lib(0x946c40), localtime as *const () as usize, false),
        (lib(0x946ebb), time as *const () as usize, false),
        (lib(0x947998), vc6_setjmp3 as *const () as usize, false),
        (lib(0x94791c), vc6_longjmp as *const () as usize, false),
        (lib(0x9451dc), vc6_global_unwind2 as *const () as usize, false),
        (lib(0x9451fc), vc6_unwind_handler as *const () as usize, false),
        (lib(0x94521e), vc6_local_unwind2 as *const () as usize, false),
        (lib(0x9452b2), vc6_nlg_notify as *const () as usize, false),
        (lib(0x94e432), probe_read4 as *const () as usize, false),
        (lib(0x946fd8), vc6_sscanf_entry as *const () as usize, false),
        (lib(0x94cf0d), gmtime as *const () as usize, false),
        (lib(0x947480), getenv as *const () as usize, false),
        (lib(0x9467ce), findfirst as *const () as usize, false),
        (lib(0x946898), findnext as *const () as usize, false),
        (lib(0x94695d), findclose as *const () as usize, false),
        (lib(0x94f4e0), strcmp as *const () as usize, false),
        (lib(0x953344), chdir as *const () as usize, false),
        (lib(0x946da0), getcwd as *const () as usize, false),
        (lib(0x9473a7), getdrive as *const () as usize, false),
        (lib(0x9478d8), access as *const () as usize, false),
        (lib(0x9475b5), stat as *const () as usize, false),
        (lib(0x945333), qsort as *const () as usize, false),
        // the formatted output (vc6print.rs)
        (lib(0x944c9f), crate::vc6print::sprintf_entry(), false),
        (lib(0x9470ce), crate::vc6print::vsprintf as *const () as usize, false),
        (lib(0x947c67), crate::vc6print::output as *const () as usize, false),
        (lib(0x94eca1), crate::vc6print::wctomb as *const () as usize, false),
    ]
}

/// A routine hooked only in the standalone exe (its prologue bytes are not checked there).
const fn lib(address: usize) -> Prologue {
    Prologue { address, bytes: &[] }
}

static IN_DLL: AtomicBool = AtomicBool::new(false);
static INSTALLED: AtomicBool = AtomicBool::new(false);

/// Whether the game's heap goes through these routines (the exe, or the DLL with `crt_rust.txt`).
pub fn heap_is_rust() -> bool {
    INSTALLED.load(Relaxed)
}

/// The proof in the DLL: `crt_rust.txt` next to the exe.
pub fn proof_requested() -> bool {
    std::env::current_exe().map(|p| p.with_file_name("crt_rust.txt").exists()).unwrap_or(false)
}

/// Installs the CRT routines (see the module's header). Before anything of the game runs: in the DLL from DllMain,
/// in the exe before the entry point.
pub unsafe fn install() {
    static DONE: AtomicBool = AtomicBool::new(false);
    if DONE.swap(true, Relaxed) {
        return;
    }
    let standalone = crate::standalone::active();
    if !standalone && !proof_requested() {
        return;
    }
    IN_DLL.store(!standalone, Relaxed);
    INSTALLED.store(true, Relaxed);
    let mut n = 0;
    if standalone {
        for (address, f) in crate::vc6stdio::routines() {
            crate::detours::hook_plain(&format!("crt {:#x}", address), &lib(address), f);
            n += 1;
        }
        for (address, f) in crate::vc6spawn::routines() {
            crate::detours::hook_plain(&format!("crt {:#x}", address), &lib(address), f);
            n += 1;
        }
        for (address, f) in crate::vc6math::routines() {
            crate::detours::hook_plain(&format!("crt {:#x}", address), &lib(address), f);
            n += 1;
        }
    }
    for (p, f, dll) in routines() {
        if (standalone || dll) && crate::detours::hook_plain(&format!("crt {:#x}", p.address), &p, f).is_some() {
            n += 1;
        }
    }
    linha(&format!("crt: {} routines of the C runtime in Rust", n));
}

/// The proof's line: a hash of the CRT's globals (0xde2f80..0xde4740) right after the start-up (first DirectDrawCreate),
/// the same with the original CRT and with this one.
pub unsafe fn log_globals() {
    static DONE: AtomicBool = AtomicBool::new(false);
    if DONE.swap(true, Relaxed) {
        return;
    }
    if !crate::standalone::active() && std::env::current_exe().map(|p| p.with_file_name("crt_selftest.txt").exists()).unwrap_or(false) {
        crate::vc6test::run();
    }
    let mut s = core::slice::from_raw_parts(0xde2f80 as *const u8, 0xde4740 - 0xde2f80).to_vec();
    s[ITIMESTART - 0xde2f80..ITIMESTART - 0xde2f80 + 8].fill(0); // the start of clock(): the time of day
    s[ACMDLN - 0xde2f80..ACMDLN - 0xde2f80 + 4].fill(0); // GetCommandLineA's pointer: Windows memory, per process
    let h = s.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
    if let Ok(p) = std::env::current_exe() {
        let _ = std::fs::write(p.with_file_name("crt_globals.bin"), &s); // prova_crt.py diffs it field by field
    }
    linha(&format!("crt: globals {:016x} (crt {})", h, if IN_DLL.load(Relaxed) || crate::standalone::active() { "rust" } else { "original" }));
}
