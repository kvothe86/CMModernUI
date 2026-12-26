use super::display_item as d;
use super::*;
use crate::options::{on, Opt};
use core::ptr::addr_of_mut;

// Keyboard shortcuts (option `Shortcuts`): a key is a click on the widget that does the same, so everything a click passes
// through (greyed out buttons, the way from a network client to the host) holds for a key too.
//
// F1 squad, F2 tactics, F3 news, F4 transfers, F5 player search, F6 CM Challenge, F9 save; Page Down before a match its
// instant result; Space goes on; Left and Escape
// Back, Right Next, Escape Cancel, Enter Ok; + and - the amount nearest to the mouse, with Shift five steps at once (a click
// on + or - with Shift too).

const VK_SHIFT: u32 = 0x10;
const VK_F12: u32 = 0x7b;
const BIG_STEP: u32 = 5;
/// A key pressed while the game was busy is forgotten after this long, so that it does not land on a later screen.
const KEEP: std::time::Duration = std::time::Duration::from_millis(1500);

struct Pressed {
    key: u32,
    times: u32,
    at: std::time::Instant,
    /// F2 away from the squad: the squad was opened, its Tactics button comes next.
    squad_opened: bool,
    /// A client sends a widget again only after a look without one.
    rest: bool,
}

static mut PRESSED: Option<Pressed> = None;
static mut SHIFT: bool = false;

/// `WM_KEYDOWN`, `WM_KEYUP` and the activation of the game's window.
pub(crate) unsafe fn window_message(msg: u32, wparam: u32, lparam: u32) {
    match msg {
        0x100 if wparam == VK_SHIFT => SHIFT = true,
        0x101 if wparam == VK_SHIFT => SHIFT = false,
        // (the key was up in another window)
        main_window::WM_ACTIVATE | main_window::WM_ACTIVATEAPP => SHIFT = false,
        0x100 if wparam == VK_F12 => {
            if on(Opt::ReportIssue) && lparam & 0x4000_0000 == 0 {
                report::picture();
            }
        }
        0x100 => {
            let step = sign_of(wparam).is_some();
            // a key held down goes on for + and - only
            if on(Opt::Shortcuts) && (step || lparam & 0x4000_0000 == 0) {
                press(wparam, if step && SHIFT { BIG_STEP } else { 1 });
            }
        }
        _ => {}
    }
}

unsafe fn press(key: u32, times: u32) {
    *addr_of_mut!(PRESSED) = Some(Pressed { key, times, at: std::time::Instant::now(), squad_opened: false, rest: false });
}

/// The text of the button for the plus and minus keys (beside the letters and on the number pad).
fn sign_of(key: u32) -> Option<&'static [u8]> {
    match key {
        0xbb | 0x6b => Some(b"+"),
        0xbd | 0x6d => Some(b"-"),
        _ => None,
    }
}

unsafe fn text_of(item: usize) -> &'static [u8] {
    core::ffi::CStr::from_ptr((item + d::TEXT) as *const i8).to_bytes()
}

unsafe fn can_be_clicked(item: usize) -> bool {
    read_u32(item + d::FLAGS) & 2 != 0 && read_u32(item + d::ID) != 0
}

unsafe fn items(display: usize) -> impl Iterator<Item = (i16, usize)> {
    (0..read_i16(display + display_list::ITEM_COUNT).max(0)).map(move |k| (k, display_item_at(display, k)))
}

unsafe fn is_step(item: usize, sign: &[u8]) -> bool {
    text_of(item) == sign && read_u32(item + d::STYLE) & !0x40 == 0x30 && read_u8(item + d::FONT) != 0
}

/// The + or - nearest to the mouse; one that is greyed out counts, so that no other row changes in its place.
unsafe fn nearest_step(display: usize, sign: &[u8]) -> Option<i16> {
    let (x, y) = (read_i32(DISPLAY_MOUSE_X), read_i32(DISPLAY_MOUSE_Y));
    let far = |item: usize| {
        let middle = |a: usize, b: usize| (read_i32(item + a) + read_i32(item + b)) / 2;
        (middle(d::Y1, d::Y2) - y).abs() * 4 + (middle(d::X1, d::X2) - x).abs()
    };
    let (k, item) = items(display).filter(|&(_, i)| is_step(i, sign)).min_by_key(|&(_, i)| far(i))?;
    can_be_clicked(item).then_some(k)
}

/// The answer under "Instant Result" before the kick-off: Page Down there, which turns the page of a list elsewhere.
pub(crate) unsafe fn instant_result(display: usize) -> Option<i16> {
    if !on(Opt::Shortcuts) || display == 0 {
        return None;
    }
    // (a menu's rows get spaces before their text)
    items(display).find(|&(_, i)| can_be_clicked(i) && text_of(i).ends_with(b"Yes, play it out now")).map(|(k, _)| k)
}

/// The widget the pressed key stands for on this screen.
pub(crate) unsafe fn hotkey_item(display: usize) -> Option<i16> {
    let p = (*addr_of_mut!(PRESSED)).as_mut()?;
    // (Enter in a text entry is the game's own: it keeps the text and answers Ok by itself)
    let typing = items(display).any(|(_, i)| read_u32(i + d::FLAGS) & 8 != 0 && read_i32(i + d::CURSOR) > -1);
    if p.at.elapsed() > KEEP || read_u32(display + display_list::INPUT_MODE) > 1 || typing && !matches!(p.key, 0x1b | 0x70..=0x78) {
        PRESSED = None;
        return None;
    }
    if core::mem::take(&mut p.rest) {
        return None;
    }
    let by_id = |id: u32| items(display).find(|&(_, i)| can_be_clicked(i) && read_u32(i + d::ID) == id).map(|(k, _)| k);
    // ponytail: by the English texts, as `look_bottom_buttons`
    let by_text = |texts: &[&[u8]]| texts.iter().find_map(|t| items(display).find(|&(_, i)| can_be_clicked(i) && text_of(i) == *t).map(|(k, _)| k));
    let squad = || items(display).find(|&(_, i)| can_be_clicked(i) && read_u32(i + d::ID) == 0x7d5 && text_of(i).ends_with(b" Squad")).map(|(k, _)| k);
    if let Some(sign) = sign_of(p.key) {
        let found = nearest_step(display, sign);
        p.times -= 1;
        p.rest = true;
        if found.is_none() || p.times == 0 {
            PRESSED = None;
        }
        return found;
    }
    let found = match p.key {
        0x70 => squad(),
        0x71 => match by_text(&[b"Tactics"]) {
            None if p.squad_opened => return None, // (the squad is on its way)
            None => {
                p.squad_opened = true;
                p.at = std::time::Instant::now();
                return squad();
            }
            k => k,
        },
        0x72 => by_id(0x3e9),
        0x73 => by_id(0x415),
        0x74 => by_id(0x3eb),
        0x75 => by_id(challenge::CHALLENGE_OPEN as u32),
        0x78 => by_id(0x3fe),
        // (in a match the space bar has a widget of its own, the next commentary speed, until the match is over)
        0x20 if read_i16(display + display::FOCUS_ITEM) == -1 => by_id(0x3e8),
        0x20 => items(display).find(|&(_, i)| can_be_clicked(i) && read_u32(i + d::ID) == 2 && text_of(i).starts_with(b"Continue")).map(|(k, _)| k),
        0x22 => instant_result(display),
        0x25 => by_text(&[b"Back", b"Previous"]),
        0x27 => by_text(&[b"Next"]),
        0x1b => by_text(&[b"Cancel", b"Close", b"No", b"Back"]),
        0x0d => by_text(&[b"Ok", b"Yes"]),
        _ => None,
    };
    PRESSED = None;
    if found.is_some() {
        write_u8(DISPLAY_KEY_CHAR, 0);
    }
    found
}

/// After a click on widget `k`: with Shift on + or - the other steps follow by themselves.
pub(crate) unsafe fn after_click(display: usize, k: i16) {
    if !SHIFT || k < 0 || !on(Opt::Shortcuts) {
        return;
    }
    let item = display_item_at(display, k);
    for (sign, key) in [(&b"+"[..], 0x6b), (b"-", 0x6d)] {
        if is_step(item, sign) && can_be_clicked(item) {
            // (a button held down goes on by itself: not on top of the five)
            write_u32(G_MOUSE_LEFT_BUTTON_DOWN, 0);
            write_u32(main_window::G_LEFT_CLICK_PENDING, 0);
            press(key, BIG_STEP - 1);
            if let Some(p) = (*addr_of_mut!(PRESSED)).as_mut() {
                p.rest = true;
            }
        }
    }
}
