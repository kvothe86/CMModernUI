// Report Issue (option `ReportIssue`): F12 takes a picture of the screen as it is, Game Options > Report Issue one more and
// shows the file to send. All of one session goes into one Reports\Report_<date>_<time>.zip: the pictures, report.txt
// (graphics cards, processor, screens, how the game is drawn), the options and the logs. Nothing is sent anywhere. A network
// client makes its own: its click stays with it (`client_click`).

use super::*;
use cm0102_base::apresentacao::{shown_frame, Shown};
use core::ffi::c_void;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

/// The click command of the menu row.
pub(crate) const REPORT_ISSUE: usize = 0x5f3;

/// The pictures of this session so far (also: one report is written at a time).
static PICTURES: Mutex<u32> = Mutex::new(0);

#[link(name = "user32")]
extern "system" {
    fn GetDC(hwnd: *mut c_void) -> *mut c_void;
    fn ReleaseDC(hwnd: *mut c_void, dc: *mut c_void) -> i32;
    fn EnumDisplayDevicesW(device: *const u16, k: u32, out: *mut u8, flags: u32) -> i32;
    fn EnumDisplaySettingsW(device: *const u16, mode: u32, out: *mut u8) -> i32;
    fn IsProcessDPIAware() -> i32;
}
#[link(name = "gdi32")]
extern "system" {
    fn GetDeviceCaps(dc: *mut c_void, k: i32) -> i32;
    fn CreateCompatibleDC(dc: *mut c_void) -> *mut c_void;
    fn CreateDIBSection(dc: *mut c_void, info: *const [u32; 10], usage: u32, bits: *mut *mut u32, section: *mut c_void, offset: u32) -> *mut c_void;
    fn SelectObject(dc: *mut c_void, o: *mut c_void) -> *mut c_void;
    fn BitBlt(to: *mut c_void, x: i32, y: i32, w: i32, h: i32, from: *mut c_void, fx: i32, fy: i32, rop: u32) -> i32;
    fn DeleteObject(o: *mut c_void) -> i32;
    fn DeleteDC(dc: *mut c_void) -> i32;
}
#[link(name = "advapi32")]
extern "system" {
    fn RegGetValueW(root: usize, key: *const u16, name: *const u16, flags: u32, kind: *mut u32, data: *mut u8, size: *mut u32) -> i32;
}
#[link(name = "kernel32")]
extern "system" {
    fn GetLocalTime(t: *mut [u16; 8]);
    fn GlobalMemoryStatusEx(m: *mut [u32; 16]) -> i32;
}

const HKCU: usize = 0x8000_0001;
const HKLM: usize = 0x8000_0002;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn wide_text(b: &[u8]) -> String {
    let w: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&c| c != 0).collect();
    String::from_utf16_lossy(&w).trim().to_string()
}

fn u32_at(b: &[u8], from: usize) -> u32 {
    u32::from_le_bytes(b[from..from + 4].try_into().unwrap())
}

/// A registry value (text or number) of the 64-bit registry; empty when there is none.
fn registry(root: usize, key: &str, name: &str) -> String {
    let (mut kind, mut data, mut size) = (0u32, [0u8; 1024], 1024u32);
    let found = unsafe { RegGetValueW(root, wide(key).as_ptr(), wide(name).as_ptr(), 0x1_ffff, &mut kind, data.as_mut_ptr(), &mut size) } == 0;
    match kind {
        _ if !found => String::new(),
        4 => u32_at(&data, 0).to_string(),
        11 => u64::from_le_bytes(data[..8].try_into().unwrap()).to_string(),
        _ => wide_text(&data[..size as usize]),
    }
}

/// The session's folder, named after its first report.
fn folder() -> &'static Path {
    static FOLDER: OnceLock<PathBuf> = OnceLock::new();
    FOLDER.get_or_init(|| game_folder().join("Reports").join(format!("Report_{}", now().replace(':', "").replace(' ', "_"))))
}

fn now() -> String {
    let mut t = [0u16; 8];
    unsafe { GetLocalTime(&mut t) };
    format!("{}-{:02}-{:02} {:02}:{:02}:{:02}", t[0], t[1], t[3], t[4], t[5], t[6])
}

fn game_folder() -> PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(PathBuf::from)).unwrap_or_default()
}

/// A display device: an adapter, or with its name `of` the monitor on it.
unsafe fn device(of: *const u16, k: u32) -> Option<[u8; 840]> {
    let mut d = [0u8; 840];
    d[..4].copy_from_slice(&840u32.to_le_bytes());
    (EnumDisplayDevicesW(of, k, d.as_mut_ptr(), 0) != 0).then_some(d)
}

/// The PC and how the game is on its screen.
fn describe(s: &Shown) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut line = |k: &str, v: String| out.push(format!("{k}: {v}"));
    line("CM report", now());
    let exe = std::env::current_exe().unwrap_or_default();
    let bytes = std::fs::read(&exe).unwrap_or_default();
    line("program", format!("{}, {} bytes, crc {:08x}", exe.file_name().unwrap_or_default().to_string_lossy(), bytes.len(), save_image::crc(&bytes)));
    // (Windows' compatibility settings of the exe: fewer colours and its own scaling are among them)
    let layers = r"Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers";
    line("compatibility settings", [HKCU, HKLM].map(|r| registry(r, layers, &exe.to_string_lossy())).join(" / "));
    line("game picture", format!("{} x {}", s.size.0, s.size.1));
    line("window (inside)", format!("{} x {}{}", s.window.0, s.window.1, if s.maximised { ", maximised" } else { "" }));
    line("drawn at", format!("{} x {}, {}", s.drawn.0, s.drawn.1, if s.drawn == s.size { "1:1" } else if s.sharp { "drawn sharp at that size" } else { "SCALED" }));
    let (all, fine) = s.colours();
    line("colours", format!("{all} different, {fine} finer than 16 bits"));
    unsafe {
        let dc = GetDC(core::ptr::null_mut());
        let caps = |k| GetDeviceCaps(dc, k);
        line("desktop", format!("{} x {} for the game, {} x {} real, {} bits{}", caps(8), caps(10), caps(118), caps(117), caps(12),
            if caps(8) != caps(118) { ", WINDOWS ENLARGES THE GAME" } else { "" }));
        line("scaling", format!("{} dpi for the game, {} dpi in Windows (96 is 100%), dpi aware {}", caps(88),
            registry(HKCU, r"Control Panel\Desktop\WindowMetrics", "AppliedDPI"), IsProcessDPIAware()));
        ReleaseDC(core::ptr::null_mut(), dc);
        for d in (0..16).map_while(|k| device(core::ptr::null(), k)) {
            let state = u32_at(&d, 324);
            if state & 1 == 0 {
                continue; // (not part of the desktop)
            }
            let name = wide(&wide_text(&d[4..68]));
            let mut m = [0u8; 220];
            m[68] = 220;
            EnumDisplaySettingsW(name.as_ptr(), u32::MAX, m.as_mut_ptr());
            let monitor = device(name.as_ptr(), 0).map(|d| wide_text(&d[68..324])).unwrap_or_default();
            line(if state & 4 != 0 { "monitor (main)" } else { "monitor" }, format!("{monitor}, {} x {}, {} Hz, {} bits, at {},{}, on {}",
                u32_at(&m, 172), u32_at(&m, 176), u32_at(&m, 184), u32_at(&m, 168), u32_at(&m, 76) as i32, u32_at(&m, 80) as i32, wide_text(&d[68..324])));
        }
    }
    for k in 0..16 {
        let key = format!(r"SYSTEM\CurrentControlSet\Control\Class\{{4d36e968-e325-11ce-bfc1-08002be10318}}\{k:04}");
        let of = |name| registry(HKLM, &key, name);
        if !of("DriverDesc").is_empty() {
            let mb = of("HardwareInformation.qwMemorySize").parse::<u64>().map_or("?".into(), |b| (b >> 20).to_string());
            line("graphics card", format!("{}, driver {} of {}, {mb} MB", of("DriverDesc"), of("DriverVersion"), of("DriverDate")));
        }
    }
    line("processor", format!("{}, {} threads", registry(HKLM, r"HARDWARE\DESCRIPTION\System\CentralProcessor\0", "ProcessorNameString"),
        std::thread::available_parallelism().map_or(0, |n| n.get())));
    let mut m = [0u32; 16];
    m[0] = 64;
    unsafe { GlobalMemoryStatusEx(&mut m) };
    let mb = |k: usize| ((m[k + 1] as u64) << 32 | m[k] as u64) >> 20;
    line("memory", format!("{} MB, {} free; the game may still take {}", mb(2), mb(4), mb(12)));
    let windows = |name| registry(HKLM, r"SOFTWARE\Microsoft\Windows NT\CurrentVersion", name);
    // (Windows 11 still calls itself 10 here)
    let name = if windows("CurrentBuild").parse().unwrap_or(0) >= 22000 { "Windows 11".into() } else { windows("ProductName") };
    line("windows", format!("{name} {}, build {}.{}", windows("DisplayVersion"), windows("CurrentBuild"), windows("UBR")));
    out.join("\r\n") + "\r\n"
}

/// The inside of the window as Windows holds it, after any scaling: RGB rows.
unsafe fn window_pixels(s: &Shown) -> Option<Vec<u8>> {
    let (w, h) = s.window;
    if w <= 0 || h <= 0 {
        return None;
    }
    let hwnd = s.hwnd as *mut c_void;
    let dc = GetDC(hwnd);
    let to = CreateCompatibleDC(dc);
    let mut bits = core::ptr::null_mut();
    let bitmap = CreateDIBSection(dc, &[40, w as u32, -h as u32, 0x20_0001, 0, 0, 0, 0, 0, 0], 0, &mut bits, core::ptr::null_mut(), 0);
    let mut out = None;
    if !bitmap.is_null() {
        let old = SelectObject(to, bitmap);
        if BitBlt(to, 0, 0, w, h, dc, 0, 0, 0x00cc_0020) != 0 {
            out = Some(rgb(core::slice::from_raw_parts(bits, (w * h) as usize)));
        }
        SelectObject(to, old);
        DeleteObject(bitmap);
    }
    DeleteDC(to);
    ReleaseDC(hwnd, dc);
    out
}

fn rgb(pixels: &[u32]) -> Vec<u8> {
    pixels.iter().flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8]).collect()
}

/// Writes one more picture and the rest, and packs it all again.
fn write(s: &Shown) -> std::io::Result<()> {
    let mut count = PICTURES.lock().unwrap_or_else(|e| e.into_inner());
    let to = folder();
    std::fs::create_dir_all(to)?;
    *count += 1;
    let n = *count;
    let png = |name: String, (w, h): (i32, i32), rgb: &[u8]| std::fs::write(to.join(name), save_image::png(w as u32, h as u32, rgb));
    png(format!("screen_{n}.png"), s.size, &rgb(&s.pixels))?;
    if s.drawn != s.size {
        if let Some(p) = unsafe { window_pixels(s) } {
            png(format!("screen_{n}_window.png"), s.window, &p)?;
        }
    }
    std::fs::write(to.join(format!("report_{n}.txt")), describe(s))?;
    for f in ["cm0102-options.txt", "ddraw.log", "ddraw.anterior.log"] {
        let _ = std::fs::copy(game_folder().join(f), to.join(f));
    }
    // Windows' own tar packs a zip (Windows 10 and later; Sysnative: the 64-bit one); elsewhere the folder is what one sends
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let root = std::env::var("SystemRoot").unwrap_or_default();
    if let Some(tar) = [r"\Sysnative\tar.exe", r"\System32\tar.exe"].iter().map(|t| root.clone() + t).find(|t| Path::new(t).exists()) {
        let _ = std::process::Command::new(tar).arg("-acf").arg(to.with_extension("zip")).arg("-C").arg(to).arg(".").creation_flags(CREATE_NO_WINDOW).status();
    }
    Ok(())
}

/// The Explorer with the file to send picked (not in the tests: `CM_NO_EXPLORER`).
fn show() {
    if cm0102_base::win::ambiente("CM_NO_EXPLORER") {
        return;
    }
    use std::os::windows::process::CommandExt;
    let zip = folder().with_extension("zip");
    let file = if zip.exists() { zip } else { folder().to_path_buf() };
    let _ = std::process::Command::new("explorer.exe").raw_arg(format!("/select,\"{}\"", file.display())).spawn();
}

/// F12: the screen as it is now; a line at its foot says so.
pub(crate) unsafe fn picture() {
    let Some(s) = shown_frame() else { return };
    let (w, h) = s.size;
    let can_write = std::fs::create_dir_all(folder()).is_ok();
    std::thread::spawn(move || {
        if let Err(e) = write(&s) {
            crate::registro::linha(&format!("report: {e}"));
        }
    });
    save_image::note((0, 0, w, h), if can_write { "Picture taken. To send your report: Game Options, Report Issue" } else { "Could not write in the Reports folder" });
}

/// The menu row: a picture once the menu is gone, then the file to send.
pub(crate) fn from_menu() {
    std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_millis(700));
        let Some(s) = shown_frame() else { return };
        match write(&s) {
            Ok(()) => show(),
            Err(e) => crate::registro::linha(&format!("report: {e}")),
        }
    });
}

/// The network client's loop, before a click on its Display `d` goes to the host: true when it was the menu row.
pub(crate) unsafe fn client_click(d: usize, click: u32) -> bool {
    let ours = click as i16 != -1 && read_u32(display_item_at(d, click as i16) + display_item::ID) as usize == REPORT_ISSUE;
    if ours {
        from_menu();
    }
    ours
}

#[cfg(test)]
#[test]
fn the_pc_is_described() {
    let s = Shown { pixels: vec![0x123457, 0x101010], size: (2, 1), window: (2, 1), drawn: (2, 1), sharp: false, maximised: false, hwnd: 0 };
    let t = describe(&s);
    println!("{t}");
    for k in ["graphics card: ", "processor: ", "monitor (main): ", "windows: ", "memory: "] {
        assert!(t.contains(k), "{k}");
    }
    assert_eq!(rgb(&s.pixels), [0x12, 0x34, 0x57, 0x10, 0x10, 0x10]);
}
