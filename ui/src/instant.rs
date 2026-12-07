//! Instant result (switch `instant_result`, user 2026-12-07): a button under the match screen's
//! Commentary Speed, before kick-off only, single player only. It kicks the match off as the
//! game's own Play does; at the engine's first step (0x6b98c0, called by the screen's tick
//! 0x6b55c0) the whole match is played in one go, as the game plays the matches nobody watches,
//! with the human sides' manager pointers taken away for that time so the computer makes the
//! changes (the assistant, user's word): the starting line-up stays the human's own (the engine
//! was set up with it before kick-off). The commentary queued meanwhile is dropped, so the
//! screen's tick goes straight to full time.
//!
//! Facts (re\decomp): 0x71a240 the match input; screen param 0 the 0x69-byte fixture record
//! (+0x57 engine, +0x5b viewers' flags, +0x67 state), param 1 the screen's state (2 before kick
//! off, 4 running); engine +0x8ed0 the step count, +0x8f7a the commentary display, +0x904d /
//! +0x911d the home / away human manager (0 for a computer side: 0x6c54a0 then makes the subs);
//! 0x6d78b0(display, 0) pops the next commentary line.
use crate::*;

const TICK: usize = 0x6b55c0; // the match screen's tick for a watched match, thiscall(day, record)
const TICK_LEN: usize = 992;
const STEP: usize = 0x6b98c0; // CM3_MATCH_ENGINE::run_match_steps(this, count) -> state, thiscall
const NEXT_LINE: usize = 0x6d78b0; // the commentary display's next queued line (this, 0), thiscall
const SET_SCREEN_PARAM: usize = 0x7ff270;
const REBUILD: usize = 0xb6b7b0;
const CHANNEL_NOW: usize = 0xb77c7a;

/// The side bar's Commentary Speed button seen this frame, its rect and font (the speed list
/// itself is a popup, drawn only while open: the user's shot 2026-12-07; Bosman Edition puts its
/// button under the side bar's Commentary Speed too).
static mut SEEN: Option<(i32, i32, i32, i32, u32)> = None;
static mut BUTTON: Option<(i32, i32, i32, i32, u32)> = None;
static mut HOVER: bool = false;
/// The engine to play through at its next step.
static mut ARMED: usize = 0;

pub unsafe fn install() {
    patch_call(TICK, TICK_LEN, STEP, step as usize);
}

/// The match's record and engine while it can still be played instantly: before kick-off, in a
/// single player game.
unsafe fn ready() -> Option<(usize, usize)> {
    if remote::network_game() || screen_param(1) != 2 {
        return None;
    }
    let rec = screen_param(0);
    if !mapped(rec, 0x69) {
        return None;
    }
    let engine = rd::<usize>(rec + 0x57);
    (mapped(engine, 0xf63b) && rd::<i16>(engine + 0x8ed0) == 0 && mapped(rd::<usize>(rec + 0x5b), 0x11d)).then_some((rec, engine))
}

/// Every side bar button drawn (`sidebar_item`, its label lower case on one line).
pub unsafe fn bar_item(x1: i32, y1: i32, x2: i32, y2: i32, font: u32, label: &str) {
    if label == "commentary speed" {
        SEEN = Some((x1, y1, x2, y2, font));
    }
}

/// The flip pass: the button under Very Fast while the match has not started.
pub unsafe fn flip(full_frame: bool) {
    if full_frame {
        // (why it is or is not there, on a change: the first live check is the user's)
        let seen = std::mem::take(&mut SEEN);
        static mut WAS: Option<(bool, bool, usize)> = None;
        if seen.is_none() {
            BUTTON = None;
            return;
        }
        let now = (true, ready().is_some(), screen_param(1));
        if seen.is_some() && WAS != Some(now) {
            let rec = screen_param(0);
            let engine = if mapped(rec, 0x69) { rd::<usize>(rec + 0x57) } else { 0 };
            log(&format!("instant result: speed list seen, ready {}, state {}, engine {engine:#x}", now.1, now.2));
        }
        WAS = Some(now);
        // (a side bar button of its own right under it, the same size; its face and edge taken
        // from the Commentary Speed button's, so it reads as one of the game's)
        // (the box itself copied from the Commentary Speed button, edges and all: a drawn edge
        // did not match the game's, user's shot 2026-12-07)
        BUTTON = seen.filter(|_| now.1).map(|(x1, y1, x2, y2, font)| {
            let top = y2 + 2;
            FACE = pixel_at(x1 + 8, y1 + 6).unwrap_or([0x3c, 0x41, 0x48]);
            BOX = pixels((x1, y1, x2, y2), None);
            (x1, top, x2, top + (y2 - y1), font)
        });
    }
    let Some((x1, y1, x2, y2, font)) = BUTTON else { return };
    #[allow(static_mut_refs)]
    pixels((x1, y1, x2, y2), Some(&BOX));
    // (the icon and label gone: the face inside the edges)
    let inset = ((y2 - y1) / 12).clamp(3, 6);
    fill(x1 + inset, y1 + inset, x2 - inset + 1, y2 - inset + 1, FACE);
    if HOVER {
        bar_lit((x1, y1, x2, y2));
    }
    let f = SIDEBAR_ITEM_FONT.unwrap_or(font);
    let mid = (y1 + y2) / 2;
    let white = [0xf4, 0xf6, 0xf8];
    text_at((x1 + x2) / 2, y1, mid + 2, f, white, b"Instant", 1);
    text_at((x1 + x2) / 2, mid - 2, y2, f, white, b"Result", 1);
}
static mut FACE: [u8; 3] = [0; 3];
static mut BOX: Vec<u16> = Vec::new();

/// The back buffer's 16-bit pixels of a rect (inclusive): read (`put` None) or written from
/// `put` (as read from a rect of the same size).
unsafe fn pixels((x1, y1, x2, y2): (i32, i32, i32, i32), put: Option<&[u16]>) -> Vec<u16> {
    let mut out = Vec::new();
    let surface = *(BACK_BUFFER as *const *mut usize);
    if surface.is_null() {
        return out;
    }
    let vtable = *surface as *const usize;
    let lock: extern "system" fn(*mut usize, usize, *mut u8, u32, usize) -> i32 = std::mem::transmute(*vtable.add(25));
    let unlock: extern "system" fn(*mut usize, usize) -> i32 = std::mem::transmute(*vtable.add(32));
    let mut desc = [0u8; 108];
    desc[0] = 108;
    if lock(surface, 0, desc.as_mut_ptr(), 1, 0) != 0 {
        return out;
    }
    let field = |at: usize| i32::from_le_bytes(desc[at..at + 4].try_into().unwrap());
    let (h, w, pitch, bits) = (field(8), field(0xc), field(0x10), field(0x24) as usize);
    let (x1, y1, x2, y2) = (x1.max(0), y1.max(0), x2.min(w - 1), y2.min(h - 1));
    let n = ((x2 - x1 + 1).max(0) * (y2 - y1 + 1).max(0)) as usize;
    if put.is_none_or(|p| p.len() == n) {
        let mut k = 0;
        for y in y1..=y2 {
            for x in x1..=x2 {
                let at = (bits + (y * pitch + x * 2) as usize) as *mut u16;
                match put {
                    Some(p) => *at = p[k],
                    None => out.push(*at),
                }
                k += 1;
            }
        }
    }
    unlock(surface, 0);
    out
}

/// The mouse: a click on the button plays the match.
pub unsafe fn input(mx: i32, my: i32, released: bool) -> Option<bool> {
    let (x1, y1, x2, y2, _) = BUTTON?;
    let over = (x1..=x2).contains(&mx) && (y1..=y2).contains(&my);
    let changed = std::mem::replace(&mut HOVER, over) != over;
    if !over {
        return changed.then_some(true);
    }
    if !released {
        return Some(changed);
    }
    *(LEFT_CLICK as *mut u32) = 0;
    let Some((rec, engine)) = ready() else { return Some(true) };
    // the game's Play (0x71a240 at 0x71acb9): running, this viewer no longer holds it
    ARMED = engine;
    let flags = rd::<usize>(rec + 0x5b);
    let held = flags + 0xc5 + (*(CHANNEL_NOW as *const i16)).clamp(0, 15) as usize * 4;
    if *(held as *const u32) != 0 {
        *(held as *mut u32) = 0;
        *((flags + 0x108) as *mut u8) -= 1;
    }
    *((rec + 0x67) as *mut u8) = 1;
    *(REBUILD as *mut u32) = 1;
    game::<extern "thiscall" fn(usize, i32, i32, i32)>(SET_SCREEN_PARAM)(SCREEN_MANAGER, 1, 4, 0);
    BUTTON = None;
    log(&format!("instant result: engine {engine:#x} armed"));
    Some(true)
}

/// The screen tick's step: the armed match is played to its end here.
extern "thiscall" fn step(engine: usize, count: i32) -> u32 {
    let run = |n: i32| unsafe { game::<extern "thiscall" fn(usize, i32) -> u32>(STEP)(engine, n) & 0xff };
    unsafe {
        if engine == 0 || engine != ARMED {
            return run(count);
        }
        ARMED = 0;
        let sides = [engine + 0x904d, engine + 0x911d];
        let managers = sides.map(|s| rd::<usize>(s));
        for s in sides {
            *(s as *mut usize) = 0;
        }
        let mut state = 0;
        // ponytail: a cap so a state the engine never reports cannot hang the game
        for _ in 0..10_000 {
            state = run(-1);
            if state == 2 || state == 8 {
                break;
            }
        }
        for (s, m) in sides.iter().zip(managers) {
            *(*s as *mut usize) = m;
        }
        let display = rd::<usize>(engine + 0x8f7a);
        if mapped(display, 0x2db1) {
            let next = game::<extern "thiscall" fn(usize, i32) -> usize>(NEXT_LINE);
            for _ in 0..100_000 {
                if next(display, 0) == 0 {
                    break;
                }
            }
        }
        log(&format!("instant result: engine {engine:#x} played through, state {state}"));
        state
    }
}
