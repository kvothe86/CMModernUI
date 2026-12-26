// The screen: the title, the tabs and Back are the game's own; what is between them is one picture. The host builds the
// page as text (`page`), which travels in widgets that show nothing, and lays it out once for what can be clicked; a
// network client draws the same page from the same widgets. Only the host spins and ticks; everyone marks his own season.

use super::super::canvas::*;
use super::super::{club_history_action, club_screen_data, comp_click_menubar, current_human_display, dark_header, display_coords_scaled, get_screen_param, picture_at, set_screen_param, tel26_add_area, tel26_add_button,
    tel26_add_item, tel26_back_next, G_GUI_COLOUR_PALE_GREY, G_GUI_COLOUR_YELLOW, G_SCREEN_MANAGER, GUI_TAB_BAR_COLOUR};
use super::*;
use std::ffi::CString;

const BG: [u8; 3] = [0x22, 0x26, 0x2c];
const CARD: [u8; 3] = [0x2c, 0x30, 0x36];
const BORDER: [u8; 3] = [0x3a, 0x40, 0x4a];
const AREA: [u8; 3] = [0x1a, 0x1c, 0x20];
const SELECTED: [u8; 3] = [0x4c, 0x42, 0x24];
const GOLD: [u8; 3] = [0xe0, 0xb8, 0x50];
const PRIMARY: [u8; 3] = GOLD;
const CYAN: [u8; 3] = [0x4c, 0x8c, 0xe0];
const ROSE: [u8; 3] = [0xd0, 0x50, 0x48];
const INK: [u8; 3] = [0xf0, 0xf2, 0xf4];
const MUTED: [u8; 3] = [0x9a, 0xa0, 0xa8];
const DARK: [u8; 3] = [0x14, 0x18, 0x1c];
const SUCCESS: [u8; 3] = [0x3e, 0xa8, 0x6a];
const DANGER: [u8; 3] = ROSE;
const MEDAL: [u8; 3] = GOLD;
/// The ranks' colours, lowest first: none yet, bronze, silver, gold, diamond, platinum, champion, legend.
const RANKS: [[u8; 3]; 8] = [[0x47, 0x55, 0x69], [0xcd, 0x7f, 0x32], [0xc0, 0xc8, 0xd4], [0xf5, 0xb8, 0x2e], [0x67, 0xe8, 0xf9], [0xa5, 0xb4, 0xfc], [0xc0, 0x84, 0xfc], [0xf4, 0x3f, 0x5e]];

const ICON_STAR: u32 = 0xE735;
const ICON_TROPHY: u32 = 0x1F3C6;
const ICON_CHECK: u32 = 0xE73E;
const ICON_CROSS: u32 = 0xE711;

/// The tabs as they stand, each with its number and the kinds of lines of the page it needs.
const TABS: [(&std::ffi::CStr, usize, &str); 7] =
    [(c"Dashboard", 0, "CKFG"), (c"Season", 1, "CKLRPQW"), (c"RAD", TAB_RAD, "CKR"), (c"Goals", TAB_GOALS, "CKQWMN"), (c"Stats", TAB_STATS, "CKTY"), (c"History", 4, "CKH"), (c"Rules", 5, "PGAX")];
const TAB_RAD: usize = 2;
const TAB_STATS: usize = 3;
const TAB_GOALS: usize = 6;
const WHEEL_MS: u128 = 2200; // a wheel turning to its stop
const STEP_MS: u128 = 2900; // and standing on it a while, lit, before the next

/// The command of the button in the menu bar.
pub(crate) const CHALLENGE_OPEN: usize = 0x5f0;
/// The clicks on the page: a tab, and a `Spot` as its place in the list (`spot_code`).
const TAB_CLICK: u32 = 0x32;
const SPOT_CLICK: u32 = 0x33;
const DATA: &str = "chax:";
const PAGE: &str = "chal:";
/// The trophy in the header.
const CUP: &str = "chal:cup";
const BOX: [i32; 4] = [0x64, 0x7c, 0x316, 0x224];

/// How the page stands: the screen's parameters, in this order. The painters read (and clamp) these; they are set from the
/// page itself, so a client's stand as the host's.
#[derive(Clone, Copy)]
#[repr(u32)]
enum Param { Tab, Pick, Filter, Scroll, BackYears, SeasonBack, StatsYear, Picking, Armed, NewRow, NothingLeft }
const PARAMS: usize = 11;
static mut PICK: usize = 0; // the manager on Stats, RAD and Goals
static mut FILTER: usize = 0; // History: 0 all, else that manager
static mut SCROLL: usize = 0; // the first row
static mut BACK_YEARS: i32 = 0; // RAD: how many seasons back
static mut SEASON_BACK: usize = 0; // Season: how many seasons back, usize::MAX the running one
static mut STATS_YEAR: i32 = 0; // Stats: the season counted, 0 all
static mut STATS_YEARS: Vec<i32> = Vec::new(); // the seasons there are, newest first
static mut PICKING: Option<usize> = None; // Goals: the goal whose country the host is choosing
static mut ARMED: Option<usize> = None; // Goals: the manager Random ten was clicked for once
static mut HAS_GOALS: bool = false; // that manager has goals already
static mut NEW_ROW: Option<i32> = None; // RAD: the row the wheel gave
static mut NOTHING_LEFT: bool = false; // the wheel found no challenge left
static mut WHEELS: Vec<(Vec<(String, usize)>, usize, u32)> = Vec::new();
/// What can be clicked on the page being laid out.
static mut SPOTS: Vec<(Rect, Spot)> = Vec::new();

type Lines<'a> = [&'a Vec<&'a [u8]>];

#[derive(Clone, Copy, PartialEq, Debug)]
enum Spot {
    Manager(usize),
    Filter(usize),
    Spin,
    Tick(u32),
    Delete(u32),
    Earlier,
    Later,
    Up,
    Down,
    Goal(usize),
    Country(usize),
    Nation(usize),
    Cancel,
    SeasonEarlier,
    SeasonLater,
    Rate(u32), // year << 4 | mark
    StatsEarlier,
    StatsLater,
    Random,
}

/// A place as a widget's value: its kind in the top byte.
fn spot_code(s: Spot) -> u32 {
    let (kind, n) = match s {
        Spot::Manager(n) => (0, n as u32),
        Spot::Filter(n) => (1, n as u32),
        Spot::Spin => (2, 0),
        Spot::Tick(n) => (3, n),
        Spot::Delete(n) => (4, n),
        Spot::Earlier => (5, 0),
        Spot::Later => (6, 0),
        Spot::Up => (7, 0),
        Spot::Down => (8, 0),
        Spot::Goal(n) => (9, n as u32),
        Spot::Country(n) => (10, n as u32),
        Spot::Nation(n) => (11, n as u32),
        Spot::Cancel => (12, 0),
        Spot::SeasonEarlier => (13, 0),
        Spot::SeasonLater => (14, 0),
        Spot::Rate(n) => (15, n),
        Spot::StatsEarlier => (16, 0),
        Spot::StatsLater => (17, 0),
        Spot::Random => (18, 0),
    };
    kind << 24 | n & 0xff_ffff
}

fn spot_of(code: u32) -> Option<Spot> {
    let n = code & 0xff_ffff;
    let k = n as usize;
    Some([Spot::Manager(k), Spot::Filter(k), Spot::Spin, Spot::Tick(n), Spot::Delete(n), Spot::Earlier, Spot::Later, Spot::Up, Spot::Down, Spot::Goal(k), Spot::Country(k), Spot::Nation(k), Spot::Cancel,
        Spot::SeasonEarlier, Spot::SeasonLater, Spot::Rate(n), Spot::StatsEarlier, Spot::StatsLater, Spot::Random].get((code >> 24) as usize).copied()?)
}

#[test]
fn a_click_keeps_its_place() {
    for s in [Spot::Manager(2), Spot::Spin, Spot::Delete(70), Spot::Down, Spot::Nation(199), Spot::SeasonLater, Spot::Rate(2027 << 4 | 7), Spot::Random] {
        assert_eq!(spot_of(spot_code(s)), Some(s));
    }
    assert_eq!(spot_of(99 << 24), None);
}

/// Whether the current screen is on this computer, so its viewer may spin and tick.
unsafe fn local() -> bool {
    !super::super::menubar_command_remote()
}

/// The viewer's name, as the league has it.
unsafe fn viewer() -> String {
    let manager = rd::<usize>(CHANNEL_MANAGER + 0x300 * channel());
    humans().into_iter().find(|h| h.0 == manager).map_or(String::new(), |h| h.1)
}

/// The button in the menu bar goes with the option, in a game with a manager in it.
pub(crate) unsafe fn challenge_button() -> bool {
    on(Opt::Challenge) && game_on()
}

pub(crate) unsafe fn challenge_open() {
    if exe::screenmanager_open_screen(G_SCREEN_MANAGER, challenge_draw as usize, challenge_input as usize, 0, 0usize, 0) == 0 {
        return;
    }
    for k in 0..PARAMS {
        set_screen_param(k as u32, if k == Param::SeasonBack as usize { usize::MAX } else { 0 });
    }
}

unsafe fn param(p: Param) -> usize {
    get_screen_param(p as u32)
}

unsafe fn set(p: Param, v: usize) {
    set_screen_param(p as u32, v);
}

/// How long ago the wheels started, while they turn.
#[allow(static_mut_refs)]
unsafe fn spinning() -> Option<(u128, String)> {
    SPUN_AT.as_ref().map(|s| (s.0.elapsed().as_millis(), s.1.clone())).filter(|s| s.0 < STEP_MS * 3 && !league().spun.is_empty())
}

unsafe extern "C" fn challenge_input(widget: u32) -> i32 {
    /// When a page with turning wheels was last built, for each viewer.
    static mut TURNED: [Option<std::time::Instant>; 16] = [None; 16];
    if widget as i16 != -1 {
        let value = club_screen_data(widget) as u32;
        match club_history_action(widget) as u32 {
            TAB_CLICK => {
                set(Param::Tab, (value as usize).saturating_sub(1));
                for p in [Param::Scroll, Param::BackYears, Param::Picking, Param::Armed] {
                    set(p, 0);
                }
                return -11;
            }
            SPOT_CLICK => {
                if let Some(s) = spot_of(value) {
                    click(s);
                }
                return -11;
            }
            _ => {}
        }
    }
    let r = comp_click_menubar(widget);
    if r != 0 || param(Param::Tab) != TAB_RAD {
        return r;
    }
    // the wheels: built again as they turn, a few times a second for a viewer over the network, and once when they stand
    let turned = &mut TURNED[channel() % 16];
    let wait = if local() { 40 } else { 400 };
    match spinning() {
        Some(_) if turned.is_none_or(|t| t.elapsed().as_millis() > wait) => *turned = Some(std::time::Instant::now()),
        None if turned.is_some() => *turned = None,
        _ => return 0,
    }
    -11
}

/// Carries out a click on the page.
#[allow(static_mut_refs)]
unsafe fn click(s: Spot) {
    use_game();
    let me = viewer();
    let text = page_bytes(&page(&me, local(), param(Param::StatsYear) as i32));
    let lines: Vec<Vec<&[u8]>> = text.split(|&c| c == b'\n').map(fields).collect();
    let nth = |kind: &[u8], n: usize| lines.iter().filter(|l| l[0] == kind).nth(n).map_or(Vec::new(), |l| field(l, 1).to_vec());
    let pick = param(Param::Pick);
    let name = nth(b"K", pick);
    let host = local();
    match s {
        Spot::Manager(m) => {
            set(Param::Pick, m);
            for p in [Param::Scroll, Param::Picking, Param::Armed] {
                set(p, 0);
            }
        }
        Spot::Filter(f) => (set(Param::Filter, f), set(Param::Scroll, 0)).0,
        Spot::Up => set(Param::Scroll, param(Param::Scroll).saturating_sub(10)),
        Spot::Down => set(Param::Scroll, param(Param::Scroll) + 10),
        Spot::Earlier => set(Param::BackYears, param(Param::BackYears) + 1),
        Spot::Later => set(Param::BackYears, param(Param::BackYears).saturating_sub(1)),
        Spot::SeasonEarlier => set(Param::SeasonBack, param(Param::SeasonBack).saturating_add(1)),
        Spot::SeasonLater => set(Param::SeasonBack, param(Param::SeasonBack).saturating_sub(1)),
        // (0 all, then the seasons newest first)
        Spot::StatsEarlier | Spot::StatsLater => {
            let mut choices = vec![0];
            choices.extend(years(&lines));
            let at = choices.iter().position(|&y| y == param(Param::StatsYear) as i32).unwrap_or(0);
            let at = if s == Spot::StatsEarlier { (at + 1).min(choices.len() - 1) } else { at.saturating_sub(1) };
            set(Param::StatsYear, choices[at] as usize);
        }
        Spot::Rate(arg) if !me.is_empty() => act(ACT_RATE, arg, &to_latin1(&me)),
        Spot::Cancel => (set(Param::Picking, 0), set(Param::Scroll, 0)).0,
        // the rest is the host's
        _ if !host => {}
        Spot::Spin if spinning().is_none() => {
            let top = |rads: &[Rad]| rads.iter().map(|r| r.id).max().unwrap_or(0);
            let before = top(&league().rads);
            act(ACT_ROLL, 0, &name);
            let after = top(&league().rads);
            set(Param::BackYears, 0);
            set(Param::NewRow, if after > before { after as usize } else { 0 });
            set(Param::NothingLeft, (after <= before) as usize);
        }
        Spot::Tick(id) => act(ACT_TICK, id, &[]),
        Spot::Delete(id) => act(ACT_DELETE, id, &[]),
        // at once while the manager has no goals, else the second click
        Spot::Random => {
            let has = lines.iter().any(|l| l[0] == b"W" && first_word(field(l, 1)) == first_word(&name));
            if has && param(Param::Armed) != pick + 1 {
                set(Param::Armed, pick + 1);
            } else {
                set(Param::Armed, 0);
                act(ACT_RANDOM, 0, &name);
            }
        }
        // a career goal: picked or dropped while the manager's goals can change, else ticked off
        Spot::Goal(k) => {
            let picking = lines.iter().find(|l| l[0] == b"M" && first_word(field(l, 1)) == first_word(&name)).is_none_or(|l| field(l, 2) == b"1");
            act(if picking { ACT_PICK } else { ACT_GOAL_TICK }, k as u32, &name);
        }
        Spot::Country(k) => (set(Param::Picking, k + 1), set(Param::Scroll, 0)).0,
        Spot::Nation(i) => {
            if let Some(k) = param(Param::Picking).checked_sub(1) {
                act(ACT_COUNTRY, k as u32, &[&name[..], b"\t", &nth(b"N", i)].concat());
            }
            set(Param::Picking, 0);
            set(Param::Scroll, 0);
        }
        _ => {}
    }
}

/// The seasons there are, newest first.
fn years(lines: &[Vec<&[u8]>]) -> Vec<i32> {
    let mut years: Vec<i32> = lines.iter().filter(|l| l[0] == b"L").map(|l| number(field(l, 5))).filter(|&y| y > 0).collect();
    years.sort_unstable_by(|a, b| b.cmp(a));
    years.dedup();
    years
}

#[allow(static_mut_refs)]
unsafe extern "C" fn challenge_draw() {
    use_game();
    let (tab, me) = (param(Param::Tab), viewer());
    let whole = page_bytes(&page(&me, local(), param(Param::StatsYear) as i32));
    let lines: Vec<Vec<&[u8]>> = whole.split(|&c| c == b'\n').map(fields).collect();
    let managers: Vec<&Vec<&[u8]>> = lines.iter().filter(|l| l[0] == b"K").collect();
    let empty = Vec::new();
    let head = lines.iter().find(|l| l[0] == b"C").unwrap_or(&empty);

    // the title in his club's colours, where he stands under it
    let club = rd::<usize>(CHANNEL_MANAGER + 0x300 * channel());
    let club = if readable(club, 0x6e) { rd::<usize>(club + 0x39) } else { 0 };
    exe::background_set_club_picture(club, 0, 0);
    let (mut fore, mut back) = (0xffffu32, 0u32);
    if club != 0 {
        exe::database_get_club_kit_colours(club, 1, &mut fore, &mut back);
    }
    if on(Opt::ModernLook) {
        (fore, back) = (exe::graphics_rgb_to_pixel(0xf0, 0xf2, 0xf4, 0), dark_header() as u32);
    }
    exe::screenmanager_add_screen_title(G_SCREEN_MANAGER, back, fore, c"CM Challenge".as_ptr() as usize);
    let place = managers.iter().position(|m| first_word(field(m, 1)) == first_word(&to_latin1(&me)));
    let points = |k: usize| latin1(field(managers[k], 3)).into_owned();
    let season = latin1(field(head, 1)).into_owned();
    let line = match place {
        Some(k) if managers.len() == 1 => format!("{} with {} points  -  Season {season}", latin1(field(managers[k], 4)), points(k)),
        Some(k) => format!("{} with {} points  -  Season {season}", ordinal(k + 1), points(k)),
        None => format!("Season {season}"),
    };
    exe::menubar_build(4, 0);
    // under the title, in the header; in the look with his crest and a trophy beside them
    let line = CString::new(to_latin1(&line)).unwrap_or_default();
    exe::screenmanager_add_text_item(G_SCREEN_MANAGER, 0x96, 0x31, 0x2e4, 0x43, 0, 0, 0xc, 3, fore, line.as_ptr() as u32, 1);
    if on(Opt::ModernLook) {
        if club != 0 {
            picture_at([0x6e, 0xd, 0x96, 0x42], &latin1(&game_text(club + 4, 51)));
        }
        picture_at([0x2e4, 0x14, 0x30c, 0x3c], CUP);
    }

    // the tabs, on one row
    let shown: Vec<_> = TABS.iter().filter(|t| t.1 != TAB_GOALS || on(Opt::CareerGoals)).collect();
    let area = tel26_add_area(current_human_display(), [0x64, 0x50, 0x316, 0x73, shown.len() as u32, 0, 1, 0, 1, 0, u32::MAX]);
    let word = |a: usize| rd::<u16>(a) as u32;
    let (face, chosen, other) = (word(GUI_TAB_BAR_COLOUR), word(G_GUI_COLOUR_YELLOW), word(G_GUI_COLOUR_PALE_GREY));
    for (column, t) in shown.iter().enumerate() {
        let picked = t.1 == tab;
        tel26_add_item(current_human_display(), [2, 0, 0, 0, 0, column as u32, 0, if picked { 0x830 } else { 0x30 }, face, face, 0xc, 1, if picked { chosen } else { other }, t.0.as_ptr() as u32, 0, TAB_CLICK,
            t.1 as u32 + 1, area]);
    }

    // the page: how it stands, then the lines this tab needs
    let kinds = TABS.iter().find(|t| t.1 == tab).map_or("", |t| t.2);
    let all_years = years(&lines);
    let mut sent = to_latin1(&(0..PARAMS).fold("0".to_string(), |s, k| format!("{s}\t{}", get_screen_param(k as u32) as i32)));
    sent.extend(format!("\t{}", all_years.iter().map(i32::to_string).collect::<Vec<_>>().join("|")).bytes());
    if let (TAB_RAD, Some((ms, name))) = (tab, spinning()) {
        sent.extend(to_latin1(&spin_text(ms, &name, &league().spun)).iter().fold(vec![b'\n'], |mut v, &c| { v.push(c); v }));
    } else {
        for l in lines.iter().filter(|l| l[0].len() == 1 && kinds.as_bytes().contains(&l[0][0])) {
            sent.push(b'\n');
            sent.extend(l.join(&b'\t'));
        }
    }
    let sent = cut_to_size(sent);
    send_page(DATA, &latin1(&sent));
    picture_at(BOX, PAGE);
    SPOTS.clear();
    laid_out(|| draw_page(&sent, on_screen(BOX)));
    // (what the painter clamped)
    set(Param::Scroll, SCROLL);
    if tab == 1 {
        set(Param::SeasonBack, SEASON_BACK);
    }
    for (rect, s) in core::mem::take(&mut SPOTS) {
        let [x1, y1, x2, y2] = in_layout(rect).map(|v| v as u32);
        tel26_add_button([x1, y1, x2, y2, 1, 0, 1, 1, 0, c"".as_ptr() as u32, SPOT_CLICK, spot_code(s)]);
    }
    tel26_back_next();
}

/// Draws widget `item` when it is the page: its text comes from the widgets before it.
pub(crate) unsafe fn challenge_picture(item: usize, text: &[u8], rect: [i32; 4]) -> bool {
    if text == PAGE.as_bytes() {
        draw_page(&to_latin1(&sent_page(item, DATA, PAGE)), rect);
    } else if text == CUP.as_bytes() {
        let [x1, y1, x2, y2] = rect;
        let size = (x2 - x1).min(y2 - y1);
        draw_icon(ICON_TROPHY, (x1 + x2) / 2, (y1 + y2 - size) / 2, size, GOLD);
    }
    text == PAGE.as_bytes() || text == CUP.as_bytes() || text.starts_with(DATA.as_bytes())
}

/// Draws the page, or lays it out.
#[allow(static_mut_refs)]
unsafe fn draw_page(page: &[u8], [x1, y1, x2, y2]: [i32; 4]) {
    let lines: Vec<Vec<&[u8]>> = page.split(|&c| c == b'\n').map(fields).collect();
    let of = |k: &[u8]| lines.iter().filter(|l| l[0] == k).collect::<Vec<_>>();
    let empty = Vec::new();
    let stands = lines.first().unwrap_or(&empty);
    let at = |p: Param| number(field(stands, p as usize + 1));
    let some = |p: Param| (at(p) as usize).checked_sub(1);
    (PICK, FILTER, SCROLL, BACK_YEARS) = (at(Param::Pick) as usize, at(Param::Filter) as usize, at(Param::Scroll) as usize, at(Param::BackYears));
    (SEASON_BACK, STATS_YEAR) = (at(Param::SeasonBack) as usize, at(Param::StatsYear)); // (-1 is usize::MAX)
    (PICKING, ARMED) = (some(Param::Picking), some(Param::Armed));
    (NEW_ROW, NOTHING_LEFT) = (Some(at(Param::NewRow)).filter(|&r| r > 0), at(Param::NothingLeft) != 0);
    STATS_YEARS = field(stands, PARAMS + 1).split(|&c| c == b'|').map(number).filter(|&y| y > 0).collect();
    let area = (x1, y1, x2, y2);
    if let Some((ms, name, wheels)) = read_spin(&lines) {
        WHEELS = wheels;
        return spin_stage(area, ms, &name, (y2 - y1) * 7 / 100);
    }
    let first = of(b"C");
    let head = first.first().copied().unwrap_or(&empty);
    let managers = of(b"K");
    let names: Vec<&[u8]> = managers.iter().map(|k| field(k, 1)).collect();
    match at(Param::Tab) as usize {
        0 => dashboard(area, &managers, &of(b"F"), &of(b"G")),
        1 => this_year(area, &of(b"L"), &of(b"R"), &of(b"P"), &of(b"Q"), &of(b"W"), number(field(head, 4)), field(head, 2)),
        TAB_RAD => rads(area, &of(b"R"), head, &names),
        TAB_STATS => stats(area, &of(b"T"), &of(b"Y"), &names),
        4 => past(area, &of(b"H"), &names),
        TAB_GOALS => goals(area, &of(b"Q"), &of(b"W"), &of(b"M"), &of(b"N"), head, &names),
        _ => rules(area, &of(b"P"), &of(b"G"), &of(b"A"), &of(b"X")),
    }
}

/// The wheels as lines of the page: `Z` ms since they started, the manager; a `z` line a wheel: the landed segment, where
/// in it, then each segment's label and weight.
fn spin_text(ms: u128, name: &str, spun: &[(Vec<(String, usize)>, usize, u32)]) -> String {
    let mut out = format!("Z\t{ms}\t{name}");
    for (segs, landed, off) in spun {
        out += &format!("\nz\t{landed}\t{off}");
        for (s, w) in segs {
            out += &format!("\t{s}\t{w}");
        }
    }
    out
}

type Wheels = Vec<(Vec<(String, usize)>, usize, u32)>;

fn read_spin(lines: &[Vec<&[u8]>]) -> Option<(u128, Vec<u8>, Wheels)> {
    let z = lines.iter().find(|l| l[0] == b"Z")?;
    let wheels: Wheels = lines.iter().filter(|l| l[0] == b"z").map(|l| {
        let segs = l.get(3..).unwrap_or(&[]).chunks(2).map(|p| (latin1(p[0]).into_owned(), number(field(p, 1)).max(1) as usize)).collect();
        (segs, number(field(l, 1)) as usize, number(field(l, 2)) as u32)
    }).collect();
    (!wheels.is_empty() && wheels.iter().all(|w| w.1 < w.0.len())).then(|| (number(field(z, 1)).max(0) as u128, field(z, 2).to_vec(), wheels))
}

#[test]
fn a_spin_reads_back() {
    let spun = vec![(vec![("Cups".to_string(), 3), ("League".to_string(), 1)], 1, 400)];
    let text = spin_text(1200, "Ann Smith", &spun);
    let lines: Vec<Vec<&[u8]>> = text.as_bytes().split(|&c| c == b'\n').map(fields).collect();
    assert_eq!(read_spin(&lines), Some((1200, b"Ann Smith".to_vec(), spun)));
}

/// A name's first word, as the page's lines match managers.
fn first_word(s: &[u8]) -> Vec<u8> {
    s.split(|&c| c == b' ').next().unwrap_or(b"").to_ascii_lowercase()
}

/// A colour between two, `part` percent of the first.
fn mix(a: [u8; 3], b: [u8; 3], part: u32) -> [u8; 3] {
    [0, 1, 2].map(|i| ((a[i] as u32 * part + b[i] as u32 * (100 - part)) / 100) as u8)
}

fn fields(line: &[u8]) -> Vec<&[u8]> {
    line.split(|&c| c == b'\t').collect()
}

fn number(t: &[u8]) -> i32 {
    std::str::from_utf8(t).ok().and_then(|s| s.parse().ok()).unwrap_or(0)
}

fn field<'a>(line: &'a [&'a [u8]], k: usize) -> &'a [u8] {
    line.get(k).copied().unwrap_or(b"")
}

/// The game's font numbers go by size; a small screen two sizes down.
unsafe fn f(n: u32) -> u32 {
    n.saturating_sub(if display_coords_scaled() { 0 } else { 2 }).max(1)
}

/// A rounded box.
unsafe fn round((x1, y1, x2, y2): Rect, r: i32, c: [u8; 3]) {
    rounded(x1, y1, x2, y2, c, r.min((y2 - y1) / 2).min((x2 - x1) / 2).max(1));
}

/// A panel of the skin.
unsafe fn card(r: Rect) {
    fill(r.0, r.1, r.2, r.3, AREA);
}

unsafe fn spot(r: Rect, s: Spot) {
    SPOTS.push((r, s));
}

/// A card's heading: an icon, capitals and the line under them.
unsafe fn heading(x: i32, y: i32, right: i32, h: i32, icon: u32, title: &[u8]) {
    draw_icon(icon, x + h / 2, y + h / 6, h * 6 / 10, MEDAL);
    text_at(x + h + 4, y, y + h, f(4), INK, title, 0);
    fill(x, y + h + 2, right, y + h + 3, CARD);
}

/// A button: on `active` the site's indigo.
unsafe fn button(r: Rect, label: &[u8], s: Spot, active: bool) {
    let c = if active { SELECTED } else { CARD };
    round(r, 4, c);
    text_at((r.0 + r.2) / 2, r.1, r.3, f(3), if active { GOLD } else { INK }, label, 1);
    spot(r, s);
}

/// The managers as buttons, left to right from x; the end.
unsafe fn chips(x: i32, y: i32, h: i32, names: &[&[u8]], chosen: usize, to_spot: fn(usize) -> Spot) -> i32 {
    let mut x = x;
    for (k, n) in names.iter().enumerate() {
        let w = text_width(f(3), n) + 28;
        button((x, y, x + w, y + h), n, to_spot(k), k == chosen);
        x += w + 8;
    }
    x
}

/// A big number with a label under it.
unsafe fn tile(r: Rect, value: &[u8], label: &[u8], sub: &[u8]) {
    card(r);
    let h = r.3 - r.1;
    let value = clip_text(f(6), value, r.2 - r.0 - 12);
    text_at((r.0 + r.2) / 2, r.1 + h / 10, r.1 + h * 55 / 100, f(6), PRIMARY, &value, 1);
    text_at((r.0 + r.2) / 2, r.1 + h * 52 / 100, r.1 + h * 77 / 100, f(2), MUTED, label, 1);
    text_at((r.0 + r.2) / 2, r.1 + h * 72 / 100, r.3 - 2, f(2), INK, &clip_text(f(2), sub, r.2 - r.0 - 12), 1);
}

/// A rank's medal: a coloured disc with a star.
unsafe fn medal(cx: i32, cy: i32, size: i32, step: usize) {
    let c = RANKS[step.min(RANKS.len() - 1)];
    round((cx - size / 2, cy - size / 2, cx + size / 2, cy + size / 2), size / 2, c);
    if step > 0 {
        draw_icon(ICON_STAR, cx, cy - size * 3 / 10, size * 6 / 10, DARK);
    }
}

/// A bar on a dark track.
unsafe fn bar(x1: i32, x2: i32, cy: i32, h: i32, percent: i32, c: [u8; 3]) {
    round((x1, cy - h / 2, x2, cy + h / 2), h / 2, DARK);
    let w = (x2 - x1) * percent.clamp(0, 100) / 100;
    if w >= h {
        round((x1, cy - h / 2, x1 + w, cy + h / 2), h / 2, c);
    }
}

/// Dashboard: the standings with rank and the way to the next, the facts, the ranks; with one
/// manager his career.
unsafe fn dashboard((x1, y1, x2, y2): Rect, rows: &Lines, facts: &Lines, ranks: &Lines) {
    let (w, h) = (x2 - x1, y2 - y1);
    // one manager (a single player game): his career, the standing a short card and the facts in two rows
    let alone = rows.len() == 1;
    let (tiles, legend) = (h * if alone { 17 } else { 15 } / 100, h * 12 / 100);
    let list_end = if alone { y1 + h * 28 / 100 } else { y2 - tiles - legend - 28 };
    card((x1, y1, x2, list_end));
    let (x1i, x2i) = (x1 + 16, x2 - 16);
    let head = h * 5 / 100;
    heading(x1i, y1 + 8, x2i, head, ICON_TROPHY, if alone { b"CAREER" } else { b"STANDINGS" });
    let col = |p: i32| x1i + (x2i - x1i) * p / 100;
    let top = y1 + head + 14;
    for (label, p, align) in [(&b"#"[..], 3, 2), (b"MANAGER", 12, 0), (b"RANK", 45, 1), (b"PROGRESS", 52, 0), (b"POINTS", 100, 2)] {
        text_at(col(p), top, top + 24, f(2), MUTED, label, align);
    }
    // (by the rows there are: one manager's career row was a third of the room, his name and club
    // on top of each other)
    let rh = ((list_end - top - 30) / (rows.len() as i32).max(1)).min(if alone { h / 10 } else { h / 7 });
    for (k, r) in rows.iter().enumerate() {
        let y = top + 26 + k as i32 * rh;
        let (name, club, total, rank, next, percent, step) = (r[1], r[2], r[3], r[4], r[5], number(r[6]), number(field(r, 7)));
        if k % 2 == 0 {
            round((x1i - 6, y + 2, x2i + 6, y + rh - 2), 4, BG);
        }
        text_at(col(3), y, y + rh, f(4), MUTED, (k + 1).to_string().as_bytes(), 2);
        let size = rh * 66 / 100;
        draw_crest(club, col(4) + 6, y + (rh - size) / 2, size);
        text_at(col(12), y + rh / 8, y + rh / 2 + 3, f(4), INK, name, 0);
        text_at(col(12), y + rh / 2 + 1, y + rh * 7 / 8, f(2), MUTED, club, 0);
        medal(col(45), y + rh / 2, rh * 52 / 100, step as usize);
        let (bx1, bx2, by) = (col(52), col(90), y + rh * 62 / 100);
        text_at(bx1, y + rh / 8, by - 5, f(2), MUTED, rank, 0);
        text_at(bx2, y + rh / 8, by - 5, f(2), MUTED, &[total, b" / ", next].concat(), 2);
        bar(bx1, bx2, by + 3, 10, percent, PRIMARY);
        let wide = text_width(f(4), total) + 24;
        let badge = (col(100) - wide, y + rh / 4, col(100), y + rh * 3 / 4);
        round(badge, 4, PRIMARY);
        text_at((badge.0 + badge.2) / 2, badge.1, badge.3, f(4), DARK, total, 1);
    }
    // the facts: an icon, a big value, what it is
    let y = list_end + 12;
    let n = (facts.len() as i32).max(1).min(if alone { 3 } else { 99 });
    let tw = (w - (n - 1) * 12) / n;
    for (k, t) in facts.iter().enumerate() {
        let (x, y) = (x1 + (k as i32 % n) * (tw + 12), y + (k as i32 / n) * (tiles + 12));
        card((x, y, x + tw, y + tiles));
        let icon = [0xE787, ICON_TROPHY, 0xE821, 0xE7C1][k.min(3)];
        draw_icon(icon, x + tw / 7, y + tiles / 3, tiles / 3, MEDAL);
        let room = tw - tw / 4 - 8;
        // (down to the label's size before cutting: "Shalva Ogbaidze (31, Cl" on a client)
        let font = [6, 4, 3, 2].into_iter().map(|n| f(n)).find(|&g| text_width(g, t[2]) <= room).unwrap_or(f(2));
        text_at(x + tw / 4, y + tiles / 8, y + tiles * 6 / 10, font, INK, &clip_text(font, t[2], room), 0);
        text_at(x + tw / 4, y + tiles * 6 / 10, y + tiles * 9 / 10, f(2), MUTED, t[1], 0);
    }
    // the ranks to reach
    let y = y + (if alone { facts.len().div_ceil(3).max(1) as i32 } else { 1 }) * (tiles + 12);
    card((x1, y, x2, y2));
    let n = (ranks.len() as i32).max(1);
    let cw = (w - 24) / n;
    for (k, r) in ranks.iter().enumerate() {
        let x = x1 + 12 + k as i32 * cw;
        let (cy, size) = (y + legend / 2, legend * 42 / 100);
        medal(x + size, cy, size, k + 1);
        text_at(x + size * 2, y + legend / 6, cy + 2, f(2), INK, &clip_text(f(2), r[1], cw - size * 2), 0);
        text_at(x + size * 2, cy, y + legend * 5 / 6, f(2), MUTED, &[r[2], b" pnt"].concat(), 0);
    }
}

/// Season: this season so far, a card a manager with the game's results as chips.
/// "<  label  >" at the right of a row ending at x2: the arrows only where there is more.
unsafe fn stepper(x2: i32, y: i32, h: i32, label: &[u8], earlier: Option<Spot>, later: Option<Spot>) {
    let w = text_width(f(3), label) + 32;
    let (right, mid) = (x2 - h - 6, x2 - h - 6 - w);
    if let Some(s) = later {
        button((x2 - h, y, x2, y + h), b">", s, false);
    }
    round((mid, y, right, y + h), 4, CARD);
    text_at((mid + right) / 2, y, y + h, f(3), GOLD, label, 1);
    if let Some(s) = earlier {
        button((mid - 6 - h, y, mid - 6, y + h), b"<", s, false);
    }
}

/// Season: a season of every manager (the stepper picks it, this season first). A card each: the
/// prizes at the left, each with its competition, team and day under it; at the right the RAD
/// challenges done (green) or failed (red) that season.
unsafe fn this_year((x1, y1, x2, y2): Rect, rows: &Lines, rads: &Lines, prizes: &Lines, goals: &Lines, marks: &Lines, now: i32, me: &[u8]) {
    let years = STATS_YEARS.clone();
    // (opened: the running season, not a later one a league file may already hold)
    if SEASON_BACK == usize::MAX {
        SEASON_BACK = years.iter().position(|&y| y == now).unwrap_or(0);
    }
    SEASON_BACK = SEASON_BACK.min(years.len().saturating_sub(1));
    let year = years.get(SEASON_BACK).copied().unwrap_or(now);
    let sh = (y2 - y1) * 5 / 100;
    let label = format!("Season {year}/{}", year + 1);
    stepper(x2, y1, sh, label.as_bytes(), (SEASON_BACK + 1 < years.len()).then_some(Spot::SeasonEarlier), (SEASON_BACK > 0).then_some(Spot::SeasonLater));
    let rows: Vec<&&Vec<&[u8]>> = rows.iter().filter(|r| number(field(r, 5)) == year).collect();
    let top = y1 + sh + 10;
    let n = (rows.len() as i32).max(1);
    let bh = (y2 - top - (n - 1) * 12) / n;
    let head_line = text_width(f(3), b"Mg") * 2 / 3 + 8;
    // (the lists' rows: small text, so more fits)
    let line = text_width(f(2), b"Mg") * 2 / 3 + 6;
    let small = text_width(f(1), b"Mg") * 2 / 3 + 4;
    for (k, r) in rows.iter().enumerate() {
        let y = top + k as i32 * (bh + 12);
        card((x1, y, x2, y + bh));
        let head = (head_line * 2).min(bh / 3);
        draw_crest(r[2], x1 + 14, y + 8, head - 10);
        text_at(x1 + head + 16, y + 6, y + head / 2 + 6, f(4), INK, r[1], 0);
        text_at(x1 + head + 16, y + head / 2 + 4, y + head + 2, f(2), MUTED, r[2], 0);
        let wide = text_width(f(5), r[3]) + 34;
        let badge = (x2 - 14 - wide, y + 10, x2 - 14, y + head - 2);
        round(badge, 4, PRIMARY);
        text_at((badge.0 + badge.2) / 2, badge.1, badge.3, f(5), DARK, r[3], 1);
        text_at(badge.0 - 10, badge.1, badge.3, f(2), MUTED, b"points this season", 2);
        // his own mark for the season, 1 to 10: boxes to click on his own card (a click on the mark
        // he has takes it away), the mark as text on the others'
        let mark = number(field(r, 6));
        let (mx, my, side) = ((x1 + x2) / 2 - 140, y + 12, (head - 18).clamp(14, 26));
        if !me.is_empty() && first_word(r[1]) == first_word(me) {
            text_at(mx - 10, my, my + side, f(2), MUTED, b"Your mark", 2);
            for v in 1..=10u32 {
                let bx = mx + (v as i32 - 1) * (side + 3);
                let s = Spot::Rate((year as u32) << 4 | if mark == v as i32 { 0 } else { v });
                let fill_c = if mark >= v as i32 { PRIMARY } else { CARD };
                round((bx, my, bx + side, my + side), 3, fill_c);
                text_at(bx + side / 2, my, my + side, f(1), if mark >= v as i32 { DARK } else { MUTED }, v.to_string().as_bytes(), 1);
                spot((bx, my, bx + side, my + side), s);
            }
        } else if mark > 0 {
            text_at(mx, my, my + side, f(2), MUTED, format!("Mark {mark}/10").as_bytes(), 0);
        }
        let (left, split, right, bottom) = (x1 + 16, (x1 + x2) / 2 + 8, x2 - 16, y + bh - 4);
        let body = y + head + 6;
        text_at(left, body, body + small, f(1), MUTED, b"TROPHIES", 0);
        text_at(split, body, body + small, f(1), MUTED, b"CHALLENGES DONE", 0);
        let list_top = body + small + 4;
        // the results (trophies and places), then the bonuses (club changes, loyalty, a long wait
        // ended: the rules' categories) under their own heading
        let bonus = |name: &[u8]| prizes.iter().any(|p| field(p, 2) == name && [&b"Club changes"[..], b"Trophy Drought"].contains(&field(p, 1)));
        let (mut won, mut bonuses): (Vec<Entry>, Vec<Entry>) = (Vec::new(), Vec::new());
        for item in r[4].split(|&c| c == b'|').filter(|i| !i.is_empty()) {
            let p: Vec<&[u8]> = item.split(|&c| c == b';').collect();
            let e = Entry { icon: (field(&p, 2) != b"0").then_some((ICON_TROPHY, MEDAL)), name: field(&p, 0).to_vec(), points: Some(number(field(&p, 1))), detail: field(&p, 3).to_vec(), muted: false };
            if bonus(field(&p, 0)) { bonuses.push(e) } else { won.push(e) }
        }
        if won.is_empty() {
            text_at(left, list_top, list_top + line, f(2), MUTED, if year == now { &b"No results yet this season"[..] } else { b"No results" }, 0);
        }
        let end = entries((left - 4, list_top, split - 16, bottom), &won, line, small);
        if !bonuses.is_empty() {
            let at = end.max(list_top + line + 4) + 4;
            text_at(left, at, at + small, f(1), MUTED, b"BONUSES", 0);
            entries((left - 4, at + small + 4, split - 16, bottom), &bonuses, line, small);
        }
        // the challenges of that season: done or reached (green, with what the game read and who
        // decided), failed (red)
        let shown: Vec<Entry> = rads.iter().filter(|c| first_word(c[2]) == first_word(r[1]) && number(field(c, 6)) == year).filter_map(|c| {
            let (text, points, note, host) = (field(c, 5), number(field(c, 3)), field(c, 8), field(c, 10) == b"1");
            match standing(c, now).2 {
                2 => Some(Entry { icon: Some((ICON_CROSS, DANGER)), name: [text, if host { &b"  -  failed (host)"[..] } else { b"  -  failed" }].concat(), points: None, detail: Vec::new(), muted: true }),
                1 => {
                    let who: &[u8] = if host { b"ticked by the host" } else { b"the game" };
                    let detail = if note.is_empty() { who.to_vec() } else { [note, b"  -  ", who].concat() };
                    Some(Entry { icon: Some((ICON_CHECK, SUCCESS)), name: text.to_vec(), points: Some(points), detail, muted: false })
                }
                _ => None,
            }
        }).collect();
        if shown.is_empty() {
            text_at(split, list_top, list_top + line, f(2), MUTED, b"None", 0);
        }
        let end = entries((split - 4, list_top, right, bottom), &shown, line, small);
        // the career goals reached that season, a group of their own
        let reached: Vec<Entry> = marks.iter().filter(|w| first_word(w[1]) == first_word(r[1]) && number(field(w, 3)) == year).filter_map(|w| {
            let goal = goals.iter().find(|q| field(q, 1) == field(w, 2))?;
            let country = field(w, 4);
            let who: &[u8] = if field(w, 5) == b"1" { b"ticked by the host" } else { b"the game" };
            let detail = if country.is_empty() { who.to_vec() } else { [country, b"  -  ", who].concat() };
            Some(Entry { icon: Some((ICON_STAR, MEDAL)), name: field(goal, 3).to_vec(), points: Some(number(field(goal, 4))), detail, muted: false })
        }).collect();
        if !reached.is_empty() {
            let at = end.max(list_top + line + 4) + 4;
            text_at(split, at, at + small, f(1), MUTED, b"CAREER GOALS", 0);
            entries((split - 4, at + small + 4, right, bottom), &reached, line, small);
        }
    }
}

/// A row of the Season tab: icon, name, points (None: not shown), a detail line, a muted name.
struct Entry {
    icon: Option<(u32, [u8; 3])>,
    name: Vec<u8>,
    points: Option<i32>,
    detail: Vec<u8>,
    muted: bool,
}

/// The rows in a box as roomy as they fit: two lines each (the detail under the name), else one
/// line each (the detail after it), else one line in two columns; what still does not fit is left.
/// The bottom of what was drawn.
unsafe fn entries((x1, y1, x2, y2): Rect, list: &[Entry], line: i32, small: i32) -> i32 {
    let full: i32 = list.iter().map(|e| line + if e.detail.is_empty() { 0 } else { small } + 10).sum();
    let one = line + 6;
    let (two_lines, columns) = if full <= y2 - y1 { (true, 1) } else if one * list.len() as i32 <= y2 - y1 { (false, 1) } else { (false, 2) };
    let per = if columns == 2 { ((y2 - y1) / one).max(1) as usize } else { list.len() };
    let cw = (x2 - x1 - (columns - 1) * 8) / columns;
    let (mut y, mut end) = (y1, y1);
    // (small text, so a season with many trophies still fits)
    let (big, tiny) = (f(2), f(1));
    for (k, e) in list.iter().enumerate() {
        let col = (k / per.max(1)) as i32;
        if col >= columns {
            break;
        }
        if k % per.max(1) == 0 && k > 0 {
            y = y1;
        }
        let (bx1, bx2) = (x1 + col * (cw + 8), x1 + col * (cw + 8) + cw);
        let h = if two_lines && !e.detail.is_empty() { line + small + 6 } else { line + 2 };
        if y + h > y2 {
            continue;
        }
        round((bx1, y, bx2, y + h), 4, CARD);
        if let Some((icon, colour)) = e.icon {
            draw_icon(icon, bx1 + 8, y + 1 + line / 6, line * 6 / 10, colour);
        }
        let tx = bx1 + line + 8;
        let value = e.points.map(|p| format!("{p:+}")).unwrap_or_default();
        let value_w = if value.is_empty() { 0 } else { text_width(big, value.as_bytes()) + 12 };
        let name_w = text_width(big, &e.name).min(bx2 - 12 - value_w - tx);
        text_at(tx, y + 1, y + 1 + line, big, if e.muted { MUTED } else { INK }, &clip_text(big, &e.name, bx2 - 12 - value_w - tx), 0);
        if let Some(p) = e.points {
            text_at(bx2 - 10, y + 1, y + 1 + line, big, if p < 0 { ROSE } else { CYAN }, value.as_bytes(), 2);
        }
        if !e.detail.is_empty() {
            if two_lines {
                text_at(tx, y + 1 + line, y + 1 + line + small, tiny, MUTED, &clip_text(tiny, &e.detail, bx2 - 10 - tx), 0);
            } else if columns == 1 {
                let dx = tx + name_w + 14;
                text_at(dx, y + 1, y + 1 + line, tiny, MUTED, &clip_text(tiny, &e.detail, bx2 - 12 - value_w - dx), 0);
            }
        }
        end = end.max(y + h);
        y += h + 4;
    }
    end
}

/// Where a challenge stands: its word, its colour and its group (0 active, 1 reached, 2 failed).
fn standing(row: &[&[u8]], now: i32) -> (&'static [u8], [u8; 3], usize) {
    let (done, state, year) = (row[4] == b"1", number(field(row, 7)) as u8, number(field(row, 6)));
    match () {
        _ if done => (b"Done", SUCCESS, 1),
        _ if state == track::BAD => (b"Failed", DANGER, 2),
        _ if year < now => (b"Not done", DANGER, 2),
        _ if state == track::GOOD => (b"Reached", SUCCESS, 1),
        _ => (b"Active", CYAN, 0),
    }
}

/// RAD: at the left every manager at a glance (a click shows his) and the wheel, at the right the
/// chosen manager's challenges of one season by where they stand.
unsafe fn rads((x1, y1, x2, y2): Rect, rows: &Lines, head: &[&[u8]], names: &[&[u8]]) {
    let host = field(head, 3) == b"1";
    let now = number(field(head, 4));
    let year = now - BACK_YEARS;
    let season = format!("{}/{}", year, year + 1);
    PICK = PICK.min(names.len().saturating_sub(1));
    let chosen = names.get(PICK).copied().unwrap_or(b"");
    let word = |s: &[u8]| s.split(|&c| c == b' ').next().unwrap_or(b"").to_vec();
    let of_season = |n: &[u8]| rows.iter().filter(|r| number(r[6]) == year && word(r[2]).eq_ignore_ascii_case(&word(n))).collect::<Vec<_>>();
    let mid = x1 + (x2 - x1) * 36 / 100;
    let line = (y2 - y1) * 7 / 100;
    // every manager at a glance
    let left_end = mid - 6;
    card((x1, y1, left_end, y2));
    let (lx, lr) = (x1 + 12, left_end - 12);
    text_at(lx, y1 + 2, y1 + line, f(4), GOLD, &[b"Managers  ", season.as_bytes()].concat(), 0);
    let col = |k: i32| lr - (2 - k) * (lr - lx) / 7;
    let heads: [&[u8]; 3] = [b"Active", b"Done", b"Failed"];
    for (k, label) in heads.iter().enumerate() {
        text_at(col(k as i32), y1 + line, y1 + line * 3 / 2, f(2), MUTED, label, 2);
    }
    let mut y = y1 + line * 3 / 2;
    for (k, n) in names.iter().enumerate() {
        let r = (x1 + 4, y, left_end - 4, y + line - 2);
        let s = Spot::Manager(k);
        fill(r.0, r.1, r.2, r.3, if PICK == k { SELECTED } else { BG });
        text_at(lx, r.1, r.3, f(3), if PICK == k { GOLD } else { INK }, &clip_text(f(3), n, (lr - lx) * 4 / 7 - 8), 0);
        let mut count = [0; 3];
        for row in of_season(n) {
            count[standing(row, now).2] += 1;
        }
        for (c, colour) in [(0, CYAN), (1, SUCCESS), (2, DANGER)] {
            text_at(col(c as i32), r.1, r.3, f(3), if count[c] > 0 { colour } else { MUTED }, count[c].to_string().as_bytes(), 2);
        }
        spot(r, s);
        y += line;
    }
    y += 8;
    // the wheel: always for the season running, for the manager chosen
    if host {
        let r = (lx, y, lr, y + line * 13 / 10);
        fill(r.0, r.1, r.2, r.3, BORDER);
        let who = [b"Spin for ", &word(chosen)[..]].concat();
        text_at((lx + lr) / 2, r.1 + 2, r.1 + line * 8 / 10, f(4), GOLD, &who, 1);
        text_at((lx + lr) / 2, r.1 + line * 7 / 10, r.3 - 2, f(2), MUTED, &[b"season ", field(head, 1)].concat(), 1);
        spot(r, Spot::Spin);
        y += line * 13 / 10 + 8;
    }
    let shown = (lx, y, lr, y2 - 10);
    fill(shown.0, shown.1, shown.2, shown.3, BG);
    let (cx, cy) = ((shown.0 + shown.2) / 2, (shown.1 + shown.3) / 2);
    let (tl, tr) = (shown.0 + 12, shown.2 - 12);
    let new = NEW_ROW.and_then(|id| rows.iter().find(|r| number(r[1]) == id));
    if let Some(r) = new {
        text_at(cx, shown.1 + 6, shown.1 + line, f(2), GOLD, b"NEW CHALLENGE", 1);
        text_at(cx, shown.1 + line, shown.1 + line * 2, f(3), INK, &[&word(r[2])[..], b"  -  season ", field(head, 1)].concat(), 1);
        report_text(tl, shown.1 + line * 2, tr, shown.3 - line, f(3), line * 7 / 10, r[5]);
        text_at(cx, shown.3 - line, shown.3 - 4, f(4), GOLD, &[b"+", r[3], b" points"].concat(), 1);
    } else {
        let says: &[u8] = match (NOTHING_LEFT, host, names.len()) {
            (true, _, _) => b"No challenge left",
            (_, true, 1) => b"Spin to set yourself a challenge",
            (_, true, _) => b"Pick a manager and spin",
            _ => b"The host spins and ticks off",
        };
        text_at(cx, cy - line, cy + line, f(3), MUTED, says, 1);
    }
    // his challenges
    card((mid + 6, y1, x2, y2));
    let (rx, rr) = (mid + 18, x2 - 12);
    text_at(rx, y1 + 2, y1 + line, f(4), GOLD, chosen, 0);
    let w = text_width(f(4), b"0000/0000") + 24;
    let step = line * 8 / 10;
    let first = rows.iter().map(|r| number(r[6])).min().unwrap_or(year);
    text_at(rr - step - w / 2, y1 + 2, y1 + line, f(4), INK, season.as_bytes(), 1);
    if year > first.min(now) {
        button((rr - 2 * step - w, y1 + 6, rr - step - w, y1 + 6 + step), b"<", Spot::Earlier, false);
    }
    if BACK_YEARS > 0 {
        button((rr - step, y1 + 6, rr, y1 + 6 + step), b">", Spot::Later, false);
    }
    fill(rx, y1 + line + 2, rr, y1 + line + 3, BORDER);
    let mine = of_season(chosen);
    // (a row the game reads reached counts too: only "at least" challenges get there, and they stay
    // reached; `track::judge`)
    let points: i32 = mine.iter().filter(|r| standing(r, now).2 == 1).map(|r| number(r[3])).sum();
    let rh = (y2 - y1 - line * 3) / 8;
    let mut y = y1 + line + 8;
    if mine.is_empty() {
        text_at(rx, y, y + line, f(3), MUTED, b"No challenges this season", 0);
    }
    for (group, title) in [(0, &b"ACTIVE"[..]), (1, b"DONE"), (2, b"FAILED")] {
        let rows: Vec<_> = mine.iter().filter(|r| standing(r, now).2 == group).collect();
        if rows.is_empty() {
            continue;
        }
        text_at(rx, y, y + line * 6 / 10, f(2), GOLD, format!("{} ({})", latin1(title), rows.len()).as_bytes(), 0);
        y += line * 6 / 10;
        for r in rows {
            if y + rh > y2 - line * 7 / 10 {
                break;
            }
            challenge_row((rx, y, rr, y + rh - 3), r, now, host);
            y += rh;
        }
    }
    let foot = if host { format!("{points} points in. A click on a row: done, then failed, then the game's again. The cross removes it.") } else { format!("{points} points in. The host spins and ticks off.") };
    text_at(rx, y2 - line * 7 / 10, y2 - 2, f(2), MUTED, foot.as_bytes(), 0);
}

unsafe fn spin_stage((x1, y1, x2, y2): Rect, ms: u128, name: &[u8], line: i32) {
    let spun = &WHEELS;
    let Some(last) = spun.len().checked_sub(1) else { return };
    let (step, t) = match (ms / STEP_MS) as usize {
        k if k > last => (last, 1.0),
        k => (k, ((ms % STEP_MS) as f32 / WHEEL_MS as f32).min(1.0)),
    };
    card((x1, y1, x2, y2));
    let cx = (x1 + x2) / 2;
    let who = name.split(|&c| c == b' ').next().unwrap_or(b"");
    text_at(cx, y1 + 4, y1 + line, f(4), GOLD, &[b"RAD spinning for ", who, b"..."].concat(), 1);
    // the three steps, what each gave once it stands
    let third = (x2 - x1) / 3;
    for (i, title) in [&b"Category"[..], b"Sub-category", b"Challenge"].iter().enumerate() {
        let (a, b) = (x1 + third * i as i32 + 10, x1 + third * (i as i32 + 1) - 10);
        let landed = i < step || (i == step && t >= 1.0);
        round((a, y1 + line, b, y1 + line * 2 - 6), 6, if i == step { SELECTED } else { CARD });
        let said = match spun.get(i) {
            Some(w) if landed => [*title, b": ", &to_latin1(&w.0[w.1].0)[..]].concat(),
            _ => title.to_vec(),
        };
        let colour = if landed { GOLD } else if i == step { INK } else { MUTED };
        text_at((a + b) / 2, y1 + line, y1 + line * 2 - 6, f(3), colour, &clip_text(f(3), &said, b - a - 16), 1);
    }
    // the wheel: the pointer at the top stops on the landed segment, `off` per mille into it
    let (segs, at, off) = &spun[step];
    let total = segs.iter().map(|s| s.1).sum::<usize>().max(1) as f32;
    let before = segs[..*at].iter().map(|s| s.1).sum::<usize>() as f32;
    let goal = (before + segs[*at].1 as f32 * *off as f32 / 1000.0) / total;
    let turn = -goal - 3.0 * (1.0 - t).powi(3); // (ease-out: three turns more at the start)
    let (top, bottom) = (y1 + line * 2 + 8, y2 - line * 2);
    // ponytail: every pixel of the wheel blended each frame (25 a second); cap r if a big screen stutters
    let r = ((bottom - top) * 45 / 100).min((x2 - x1) / 3).clamp(20, 300);
    let cy = top + (bottom - top) / 2 + r / 20;
    wheel(cx, cy, r, line, segs, turn, (t >= 1.0).then_some(*at));
    // under the wheel the segment at the pointer, in full
    let mut acc = 0.0;
    let under = (-turn).rem_euclid(1.0);
    let k = segs.iter().position(|s| {
        acc += s.1 as f32 / total;
        under < acc
    });
    let said = to_latin1(&segs[k.unwrap_or(*at)].0);
    text_at(cx, bottom + line / 4, bottom + line * 5 / 4, f(4), if t >= 1.0 { GOLD } else { INK }, &clip_text(f(4), &said, x2 - x1 - 24), 1);
}

/// A wheel of fortune at (cx, cy): `segs` (label, weight) clockwise, turned by `turn` (in whole
/// turns), the pointer at the top; `landed` the segment that won, lit while the others dim.
unsafe fn wheel(cx: i32, cy: i32, r: i32, line: i32, segs: &[(String, usize)], turn: f32, landed: Option<usize>) {
    const COLOURS: [[u8; 3]; 7] = [[0x3a, 0x5f, 0x9a], [0x2f, 0x7d, 0x5a], [0x9a, 0x4a, 0x44], [0x6a, 0x52, 0x9a], [0x9a, 0x70, 0x34], [0x2f, 0x7f, 0x86], [0x7a, 0x3e, 0x6e]];
    let n = segs.len();
    let total = segs.iter().map(|s| s.1).sum::<usize>().max(1) as f32;
    let mut ends = Vec::with_capacity(n);
    let mut acc = 0.0;
    for s in segs {
        acc += s.1 as f32 / total;
        ends.push(acc);
    }
    // (the last segment never takes the first's colour, its neighbour across the start)
    let colour = |k: usize| COLOURS[if k > 0 && k == n - 1 && k % COLOURS.len() == 0 { 1 } else { k % COLOURS.len() }];
    let shades: Vec<[i32; 3]> = (0..n).map(|k| wider(match landed {
        Some(l) if l == k => GOLD,
        Some(_) => mix(colour(k), DARK, 45),
        None => colour(k),
    })).collect();
    let (edge, hub) = (wider(DARK), wider(BORDER));
    let (rf, tau) = (r as f32, std::f32::consts::TAU);
    paint_shape([cx - r - 1, cy - r - 1, cx + r + 1, cy + r + 1], false, |x, y| {
        let (dx, dy) = (x - cx as f32 + 0.5, y - cy as f32 + 0.5);
        let d = (dx * dx + dy * dy).sqrt();
        let a = cm0102_base::hd::rim(rf + 0.5 - d).clamp(0.0, 1.0);
        if a == 0.0 {
            return (hub, 0.0);
        }
        if d < rf * 0.12 {
            return (hub, 1.0);
        }
        if d > rf - 3.0 || d < rf * 0.12 + 2.0 {
            return (edge, a);
        }
        // (where on the wheel this pixel is, 0..1 clockwise from the first segment's start)
        let q = (dx.atan2(-dy) / tau - turn).rem_euclid(1.0);
        let k = ends.iter().position(|&e| q < e).unwrap_or(n - 1);
        let from = if k == 0 { 0.0 } else { ends[k - 1] };
        if n > 1 && (q - from).min(ends[k] - q) * tau * d < 1.2 {
            return (edge, a);
        }
        (shades[k], a)
    });
    // the labels, level, at each segment's middle; as much as fits its width there
    let font = if r > 140 { f(3) } else { f(2) };
    let mut from = 0.0;
    for (k, s) in segs.iter().enumerate() {
        let (span, middle) = (ends[k] - from, (from + ends[k]) / 2.0 + turn);
        from = ends[k];
        let (px, py) = (cx + (rf * 0.6 * (middle * tau).sin()) as i32, cy - (rf * 0.6 * (middle * tau).cos()) as i32);
        let room = ((span * tau * rf * 0.6) as i32).min(r * 3 / 4) - 6;
        if room > 12 {
            let ink = if landed == Some(k) { DARK } else { INK };
            text_at(px, py - line / 3, py + line / 3, font, ink, &clip_text(font, &to_latin1(&s.0), room), 1);
        }
    }
    // the pointer
    let (w, h) = ((r / 12).max(6) as f32, (r / 8).max(9) as f32);
    let (x, y) = (cx as f32, (cy - r) as f32);
    polygon(&[(x - w, y - h * 0.6), (x + w, y - h * 0.6), (x, y + h * 0.5)], GOLD);
}

/// A challenge: its box (the host's click ticks it), the text, what the game has read so far, the
/// points, where it stands; for the host a cross at the end removes it.
unsafe fn challenge_row(r: Rect, row: &[&[u8]], now: i32, host: bool) {
    let (id, done, note, tracked, manual) = (number(row[1]), row[4] == b"1", field(row, 8), field(row, 9) == b"1", field(row, 10) == b"1");
    let h = r.3 - r.1;
    let tick = Spot::Tick(id as u32);
    let new = NEW_ROW == Some(id);
    fill(r.0, r.1, r.2, r.3, if new { SELECTED } else { BG });
    let (word, colour, group) = standing(row, now);
    fill(r.0, r.1, r.0 + 4, r.3, colour);
    let size = h * 50 / 100;
    let mark = (r.0 + 14, r.1 + (h - size) / 2, r.0 + 14 + size, r.1 + (h + size) / 2);
    // (ticked when done, and as soon as the game reads it reached)
    let ticked = done || group == 1;
    round(mark, 3, if ticked { SUCCESS } else { BORDER });
    if ticked {
        draw_icon(ICON_CHECK, (mark.0 + mark.2) / 2, mark.1 + size / 5, size * 6 / 10, INK);
    }
    let tx = mark.2 + 10;
    let badge = text_width(f(2), b"Not done") + 20;
    let room = r.2 - tx - badge - 96;
    text_at(tx, r.1 + 1, r.1 + h * 58 / 100, f(3), INK, &clip_text(f(3), row[5], room), 0);
    let says: Vec<u8> = if manual {
        b"Set by the host".to_vec()
    } else if !note.is_empty() {
        note.to_vec()
    } else if tracked {
        b"The game follows this".to_vec()
    } else {
        b"The host ticks it off".to_vec()
    };
    text_at(tx, r.1 + h * 54 / 100, r.3 - 1, f(2), MUTED, &says, 0);
    let end = r.2 - if host { 30 } else { 8 };
    let pill_at = (end - badge, r.1 + h / 4, end, r.3 - h / 4);
    round(pill_at, 4, CARD);
    text_at((pill_at.0 + pill_at.2) / 2, pill_at.1, pill_at.3, f(2), colour, if new { b"New" } else { word }, 1);
    text_at(pill_at.0 - 8, r.1, r.3, f(3), GOLD, &[b"+", row[3]].concat(), 2);
    if host {
        spot((r.0, r.1, r.2 - 30, r.3), tick);
        let del = Spot::Delete(id as u32);
        draw_icon(ICON_CROSS, r.2 - 15, r.1 + h / 3, h / 3, MUTED);
        spot((r.2 - 28, r.1, r.2, r.3), del);
    }
}

/// Stats: the three records, then a manager: points by season, his numbers, palmares, RAD.
unsafe fn stats((x1, y1, x2, y2): Rect, tiles: &Lines, cards: &Lines, names: &[&[u8]]) {
    let (w, h) = (x2 - x1, y2 - y1);
    let th = h * 15 / 100;
    let n = (tiles.len() as i32).max(1);
    let tw = (w - (n - 1) * 12) / n;
    for (k, t) in tiles.iter().enumerate() {
        let x = x1 + k as i32 * (tw + 12);
        tile((x, y1, x + tw, y1 + th), t[2], t[1], t[3]);
    }
    let cy = y1 + th + 10;
    let ch = h * 5 / 100;
    PICK = PICK.min(names.len().saturating_sub(1));
    chips(x1, cy, ch, names, PICK, Spot::Manager);
    // the season counted (the host counts it: a click asks again), all seasons first
        {
        let at = STATS_YEARS.iter().position(|&y| y == STATS_YEAR).map_or(0, |k| k + 1);
        let label = if STATS_YEAR == 0 { "All seasons".to_string() } else { format!("Season {STATS_YEAR}/{}", STATS_YEAR + 1) };
        stepper(x2, cy, ch, label.as_bytes(), (at < STATS_YEARS.len()).then_some(Spot::StatsEarlier), (at > 0).then_some(Spot::StatsLater));
    }
    let Some(c) = cards.get(PICK) else { return };
    let (top, x1i, x2i) = (cy + ch + 10, x1 + 16, x2 - 16);
    card((x1, top, x2, y2));
    let (rank, seasons, avg, best, worst, clubs, done, all, items, points, scorer) = (c[2], c[3], c[4], c[5], c[6], c[7], number(c[8]), number(c[9]), number(c[10]), number(c[11]), c[12]);
    text_at(x1i, top + 6, top + 6 + ch, f(5), PRIMARY, c[1], 0);
    let tag_x = x1i + text_width(f(5), c[1]) + 14;
    let tag = (tag_x, top + 12, tag_x + text_width(f(2), rank) + 22, top + ch);
    round(tag, 4, CYAN);
    text_at((tag.0 + tag.2) / 2, tag.1, tag.3, f(2), DARK, rank, 1);
    // the graph: a bar a season
    let inner = top + ch + 12;
    let graph = (x1i, inner, x1i + (x2i - x1i) * 58 / 100, inner + (y2 - inner) * 46 / 100);
    round(graph, 4, BG);
    text_at(graph.0 + 10, graph.1 + 2, graph.1 + 22, f(2), MUTED, b"PROGRESS", 0);
    let bars: Vec<(i32, i32)> = c[13].split(|&b| b == b',').filter_map(|b| {
        let p: Vec<&[u8]> = b.split(|&x| x == b'=').collect();
        (p.len() == 2).then(|| (number(p[0]), number(p[1])))
    }).collect();
    let top_value = bars.iter().map(|b| b.1).max().unwrap_or(1).max(10);
    let deep_value = bars.iter().map(|b| -b.1).max().unwrap_or(0).max(0);
    // a season below nothing hangs under the line: the room is shared by the highest and the lowest one
    let (gw, room) = (graph.2 - graph.0 - 24, graph.3 - graph.1 - if deep_value > 0 { 94 } else { 70 });
    let up = room * top_value / (top_value + deep_value);
    let ground = graph.1 + 48 + up;
    let slot = gw / (bars.len() as i32).max(1);
    if deep_value > 0 {
        fill(graph.0 + 12, ground, graph.2 - 12, ground + 1, MUTED);
    }
    for (k, (year, value)) in bars.iter().enumerate() {
        let x = graph.0 + 12 + k as i32 * slot;
        let bh = (up * value.abs() / top_value).max(2);
        if *value < 0 {
            round((x + slot / 5, ground, x + slot * 4 / 5, ground + bh), 5, ROSE);
            text_at(x + slot / 2, ground + bh + 2, ground + bh + 24, f(3), INK, value.to_string().as_bytes(), 1);
        } else {
            round((x + slot / 5, ground - bh, x + slot * 4 / 5, ground), 5, PRIMARY);
            text_at(x + slot / 2, ground - bh - 24, ground - bh - 2, f(3), INK, value.to_string().as_bytes(), 1);
        }
        text_at(x + slot / 2, graph.3 - 22, graph.3, f(1), MUTED, format!("'{year:02}").as_bytes(), 1);
    }
    // his numbers
    let (mx, mw) = (graph.2 + 10, (x2i - graph.2 - 22) / 2);
    let mh = (graph.3 - graph.1 - 16) / 3;
    let numbers: [(&[u8], &[u8]); 6] = [(seasons, b"Seasons"), (avg, b"Points/season"), (best, b"Best season"), (worst, b"Worst season"), (clubs, b"Unique clubs"), (scorer, b"Top scorer")];
    for (k, (value, label)) in numbers.iter().enumerate() {
        let (x, y) = (mx + (k as i32 % 2) * (mw + 8), graph.1 + (k as i32 / 2) * (mh + 8));
        let r = (x, y, x + mw, y + mh);
        round(r, 4, BG);
        let font = if text_width(f(5), value) <= mw - 12 { f(5) } else if text_width(f(3), value) <= mw - 12 { f(3) } else { f(2) };
        text_at(x + mw / 2, y + 2, y + mh * 62 / 100, font, PRIMARY, &clip_text(font, value, mw - 12), 1);
        text_at(x + mw / 2, y + mh * 60 / 100, r.3 - 2, f(2), MUTED, label, 1);
    }
    // palmares, RAD and how his points came
    let low = graph.3 + 10;
    let split = x1i + (x2i - x1i) * 52 / 100;
    text_at(x1i, low, low + 26, f(3), INK, b"Honours", 0);
    let row = text_width(f(2), b"Mg") * 2 / 3 + 8;
    let (mut y, mut club) = (low + 28, &b""[..]);
    let palmares: Vec<Vec<&[u8]>> = c[14].split(|&b| b == b'|').filter(|p| !p.is_empty()).map(|p| p.split(|&x| x == b';').collect()).collect();
    if palmares.is_empty() {
        text_at(x1i, y, y + row, f(2), MUTED, b"No trophies yet", 0);
    }
    for p in &palmares {
        if y + row * 2 > y2 - 6 {
            break;
        }
        if field(p, 0) != club {
            club = field(p, 0);
            text_at(x1i, y, y + row, f(2), MUTED, club, 0);
            y += row;
        }
        draw_icon(ICON_TROPHY, x1i + 12, y + 2, row - 6, MEDAL);
        text_at(x1i + 28, y, y + row, f(2), INK, field(p, 1), 0);
        y += row;
    }
    text_at(split, low, low + 26, f(3), INK, b"RAD Challenges", 0);
    let percent = if all > 0 { done * 100 / all } else { 0 };
    text_at((split + x2i) / 2, low + 26, low + 74, f(6), INK, format!("{percent}%").as_bytes(), 1);
    bar(split, x2i, low + 84, 10, percent, CYAN);
    text_at(split, low + 92, low + 116, f(2), MUTED, format!("Done: {done}").as_bytes(), 0);
    text_at(x2i, low + 92, low + 116, f(2), MUTED, format!("Total: {all}").as_bytes(), 2);
    let total = (items.abs() + points.abs()).max(1);
    text_at(split, low + 118, low + 142, f(2), MUTED, b"Points split", 0);
    let (dy, cut) = (low + 148, split + (x2i - split) * items.abs() / total);
    fill(split, dy, cut, dy + 10, ROSE);
    fill(cut, dy, x2i, dy + 10, CYAN);
    text_at(split, dy + 12, dy + 36, f(2), ROSE, format!("Results: {items}").as_bytes(), 0);
    text_at(x2i, dy + 12, dy + 36, f(2), CYAN, format!("RAD: {points}").as_bytes(), 2);
}

/// 1st, 2nd, 3rd, 4th...
fn ordinal(n: usize) -> String {
    let end = match (n % 100, n % 10) {
        (11..=13, _) => "th",
        (_, 1) => "st",
        (_, 2) => "nd",
        (_, 3) => "rd",
        _ => "th",
    };
    format!("{n}{end}")
}

/// Up and down buttons for a long list.
unsafe fn pager(x: i32, y: i32, size: i32, more_above: bool, more_below: bool) {
    if more_above {
        button((x - 2 * size - 6, y, x - size - 6, y + size), b"<", Spot::Up, false);
    }
    if more_below {
        button((x - size, y, x, y + size), b">", Spot::Down, false);
    }
}

/// History: every season, newest first, of everyone or one manager.
unsafe fn past((x1, y1, x2, y2): Rect, rows: &Lines, names: &[&[u8]]) {
    let ch = (y2 - y1) * 5 / 100;
    let mut list: Vec<&[u8]> = vec![b"All managers"];
    list.extend(names.iter().copied());
    chips(x1, y1, ch, &list, FILTER, Spot::Filter);
    let top = y1 + ch + 10;
    card((x1, top, x2, y2));
    let first_word = |s: &[u8]| s.split(|&c| c == b' ').next().unwrap_or(b"").to_ascii_lowercase();
    let rows: Vec<&&Vec<&[u8]>> = rows.iter().filter(|r| FILTER == 0 || names.get(FILTER - 1).is_some_and(|n| first_word(n) == first_word(r[2]))).collect();
    let (x1i, w) = (x1 + 14, x2 - x1 - 28);
    let col = |p: i32| x1i + w * p / 1000;
    let rh = text_width(f(3), b"Mg") * 2 / 3 + 12;
    let shown = ((y2 - top - rh - 8) / rh).max(1) as usize;
    SCROLL = SCROLL.min(rows.len().saturating_sub(shown));
    let cols: [(&[u8], i32, i32); 8] = [(b"SEASON", 0, 0), (b"MANAGER", 85, 0), (b"CLUB", 170, 0), (b"TOP SCORER", 320, 0), (b"G", 480, 2), (b"C", 520, 2), (b"PTS", 575, 2), (b"RESULTS", 595, 0)];
    for c in cols {
        text_at(col(c.1), top + 4, top + rh, f(2), MUTED, c.0, c.2);
    }
    for (k, r) in rows.iter().skip(SCROLL).take(shown).enumerate() {
        let y = top + rh + 4 + k as i32 * rh;
        if k % 2 == 0 {
            round((x1 + 6, y, x2 - 6, y + rh), 4, BG);
        }
        for (i, c) in cols.iter().enumerate() {
            let room = cols.get(i + 1).map_or(x1i + w - 4, |n| col(n.1)) - col(c.1) - 8;
            let t = field(r, i + 1);
            let t = if c.2 == 0 { clip_text(f(2), t, room) } else { t.to_vec() };
            text_at(col(c.1), y, y + rh, if i == 6 { f(3) } else { f(2) }, if i == 6 { PRIMARY } else if i == 1 { INK } else { MUTED }, &t, c.2);
        }
    }
    pager(x2 - 8, y1, ch, SCROLL > 0, SCROLL + shown < rows.len());
}

/// Rules: what everything is worth: prizes, ranks and the RAD list, with what the game follows.
unsafe fn rules((x1, y1, x2, y2): Rect, prizes: &Lines, ranks: &Lines, tasks: &Lines, notes: &Lines) {
    let ch = (y2 - y1) * 5 / 100;
    card((x1, y1, x2, y2));
    let (x1i, x2i) = (x1 + 16, x2 - 16);
    heading(x1i, y1 + 8, x2i, ch, 0xE8A5, b"RULES");
    // every line: a head or a row (text, value, trophy or followed by the game)
    let mut all: Vec<(Vec<u8>, Vec<u8>, bool, bool)> = Vec::new();
    // (the rule book first: how the RAD challenges count, a line each, wrapped like a long rule)
    if !notes.is_empty() {
        all.push((b"How the RAD challenges count".to_vec(), Vec::new(), false, true));
        for n in notes {
            all.push((n[1].to_vec(), Vec::new(), false, false));
        }
    }
    let mut last: &[u8] = b"";
    for p in prizes {
        if p[1] != last {
            last = p[1];
            all.push((last.to_vec(), Vec::new(), false, true));
        }
        all.push((p[2].to_vec(), [if number(p[3]) > 0 { &b"+"[..] } else { b"" }, p[3]].concat(), p[4] == b"1", false));
    }
    all.push((b"Ranks".to_vec(), Vec::new(), false, true));
    for r in ranks {
        all.push((r[1].to_vec(), r[2].to_vec(), false, false));
    }
    last = b"";
    for t in tasks {
        if t[1] != last {
            last = t[1];
            all.push(([b"RAD: ", last].concat(), Vec::new(), false, true));
        }
        all.push((t[2].to_vec(), [b"+", t[3]].concat(), t[4] == b"1", false));
    }
    let rh = text_width(f(2), b"Mg") * 2 / 3 + 6;
    let top = y1 + ch + 14;
    let per = ((y2 - top - 8) / rh).max(1) as usize;
    // (two on 800x600: three cut most rules short)
    let columns = if x2 - x1 < 720 { 2usize } else { 3 };
    let (gap, cw) = (16, (x2i - x1i - (columns as i32 - 1) * 16) / columns as i32);
    // a rule too long for its column goes on on the next row
    let room = cw - 62;
    let mut k = 0;
    while k < all.len() {
        let fits = clip_text(f(1), &all[k].0, room).len();
        if fits < all[k].0.len() {
            let cut = all[k].0[..fits].iter().rposition(|&b| b == b' ').map_or(fits.max(1), |s| s + 1);
            let rest = all[k].0.split_off(cut);
            all.insert(k + 1, (rest, Vec::new(), false, false));
        }
        k += 1;
    }
    SCROLL = SCROLL.min(all.len().saturating_sub(per * columns));
    for (k, (text, value, mark, is_head)) in all.iter().skip(SCROLL).take(per * columns).enumerate() {
        let (c, row) = ((k / per) as i32, (k % per) as i32);
        let (x, y) = (x1i + c * (cw + gap), top + row * rh);
        if *is_head {
            text_at(x, y, y + rh, f(2), CYAN, text, 0);
            continue;
        }
        if *mark {
            let (icon, colour) = if value.first() == Some(&b'+') && text.len() > 0 && prizes.iter().any(|p| p[2] == &text[..]) { (ICON_TROPHY, MEDAL) } else { (ICON_CHECK, SUCCESS) };
            draw_icon(icon, x + 9, y + 3, rh - 8, colour);
        }
        // (a long rule a size down: a client's fonts run wider)
        let font = if value.is_empty() || clip_text(f(2), text, room).len() < text.len() { f(1) } else { f(2) };
        text_at(x + 22, y, y + rh, font, INK, text, 0);
        text_at(x + cw, y, y + rh, f(2), PRIMARY, value, 2);
    }
    text_at(x2i - 2 * ch - 20, y1 + 8, y1 + 8 + ch, f(2), MUTED, b"Tick: the game follows it itself", 2);
    pager(x2i, y1 + 10, ch - 4, SCROLL > 0, SCROLL + per * columns < all.len());
}

/// Goals: each manager's ten career goals. At the left the managers with their goal points, at the
/// right the chosen one's goals: while they can change, all of them to pick from (a click picks or
/// drops one, the chip of the three that ask a country opens the country list); after that his
/// ten, and the host's click ticks one off.
unsafe fn goals((x1, y1, x2, y2): Rect, defs: &Lines, marks: &Lines, open: &Lines, nations: &Lines, head: &[&[u8]], names: &[&[u8]]) {
    let host = field(head, 3) == b"1";
    PICK = PICK.min(names.len().saturating_sub(1));
    let chosen = names.get(PICK).copied().unwrap_or(b"");
    let of = |n: &[u8]| marks.iter().filter(|m| first_word(m[1]) == first_word(n)).collect::<Vec<_>>();
    let worth = |m: &[&[u8]]| defs.get(number(m[2]) as usize).map_or(0, |d| number(d[4]));
    let reached = |m: &[&[u8]]| number(field(m, 3)) > 0;
    let picking = open.iter().find(|o| first_word(o[1]) == first_word(chosen)).is_none_or(|o| field(o, 2) == b"1");
    let mid = x1 + (x2 - x1) * 26 / 100;
    let line = (y2 - y1) * 7 / 100;
    // the managers
    card((x1, y1, mid - 6, y2));
    let (lx, lr) = (x1 + 12, mid - 18);
    text_at(lx, y1 + 2, y1 + line, f(4), GOLD, b"Managers", 0);
    let mut y = y1 + line;
    for (k, n) in names.iter().enumerate() {
        let r = (x1 + 4, y, mid - 10, y + line - 2);
        let s = Spot::Manager(k);
        fill(r.0, r.1, r.2, r.3, if PICK == k { SELECTED } else { BG });
        let mine = of(n);
        let points: i32 = mine.iter().filter(|m| reached(m)).map(|m| worth(m)).sum();
        // (what his ten are worth: reached of possible)
        let possible: i32 = mine.iter().map(|m| worth(m)).sum();
        let h = r.3 - r.1;
        text_at(lx, r.1, r.1 + h * 58 / 100, f(3), if PICK == k { GOLD } else { INK }, &clip_text(f(3), n, lr - lx - 50), 0);
        let done = mine.iter().filter(|m| reached(m)).count();
        text_at(lx, r.1 + h * 50 / 100, r.3, f(2), MUTED, format!("{done} of {} reached", mine.len()).as_bytes(), 0);
        text_at(lr, r.1, r.3, f(4), GOLD, format!("{points}/{possible}").as_bytes(), 2);
        spot(r, s);
        y += line;
    }
    let says: &[u8] = match (host, picking) {
        (true, true) => b"Pick ten goals: a click picks or drops one, or Random ten (one of each category, about the others' points). They are fixed when this season ends. Each counts from the season it is picked, once, for its points.",
        (true, false) => b"The game ticks off what it follows. Click a goal to tick off the rest. Random ten draws new goals (the ones reached stay).",
        (false, true) => b"The host picks the ten goals.",
        (false, false) => b"The host ticks off what the game does not follow.",
    };
    report_text(lx, y + 10, lr, y2 - 6, f(2), line * 45 / 100, says);
    // his goals
    card((mid + 6, y1, x2, y2));
    let (rx, rr) = (mid + 20, x2 - 14);
    let mine = of(chosen);
    let mark = |k: usize| mine.iter().find(|m| number(m[2]) == k as i32).copied();
    let (got, possible): (i32, i32) = (mine.iter().filter(|m| reached(m)).map(|m| worth(m)).sum(), mine.iter().map(|m| worth(m)).sum());
    let title = if picking { format!("{} of 10 picked", mine.len()) } else { format!("{} of {} reached", mine.iter().filter(|m| reached(m)).count(), mine.len()) };
    let title = format!("{title}  -  {got}/{possible} points");
    text_at(rx, y1 + 2, y1 + line, f(4), GOLD, chosen, 0);
    text_at(rx + text_width(f(4), chosen) + 16, y1 + 2, y1 + line, f(3), MUTED, title.as_bytes(), 0);
    fill(rx, y1 + line + 2, rr, y1 + line + 3, BORDER);
    let top = y1 + line + 10;
    let step = line * 6 / 10;
    // the host's Random ten: one goal of each category, three a second, about the
    // others' points; over goals he has after a second click (those reached stay)
    HAS_GOALS = !mine.is_empty();
    // (its width: the goal list's page arrows go left of it, they stood over its end)
    let mut random_w = 0;
    if host && !chosen.is_empty() && PICKING.is_none() {
        let label: &[u8] = if ARMED == Some(PICK) { b"Sure? Draw new ten" } else { b"Random ten" };
        random_w = text_width(f(3), label) + 28;
        button((rr - random_w, y1 + 6, rr, y1 + 6 + step), label, Spot::Random, ARMED == Some(PICK));
    }
    // the country list of a goal that asks one
    if let (Some(k), true) = (PICKING, host) {
        let goal = defs.get(k).map_or(&b""[..], |d| d[3]);
        text_at(rx, top, top + step, f(2), MUTED, &[b"Choose the country for: ", goal].concat(), 0);
        let cancel = text_width(f(3), b"Cancel") + 28;
        button((rr - cancel, y1 + 6, rr, y1 + 6 + step), b"Cancel", Spot::Cancel, false);
        let cols = ((rr - rx) / 170).max(1);
        let bw = (rr - rx - (cols - 1) * 8) / cols;
        let grid = top + step + 8;
        let fit = ((y2 - grid - 8) / (step + 6)).max(1) as usize;
        let rows = nations.len().div_ceil(cols as usize);
        SCROLL = SCROLL.min(rows.saturating_sub(fit));
        let now = mark(k).map_or(&b""[..], |m| field(m, 4));
        for (i, n) in nations.iter().enumerate().skip(SCROLL * cols as usize).take(fit * cols as usize) {
            let at = (i / cols as usize - SCROLL) as i32;
            let (bx, by) = (rx + (i as i32 % cols) * (bw + 8), grid + at * (step + 6));
            button((bx, by, bx + bw, by + step), &clip_text(f(3), field(n, 1), bw - 12), Spot::Nation(i), field(n, 1) == now);
        }
        pager(rr - cancel - 12, y1 + 6, step, SCROLL > 0, SCROLL + fit < rows);
        return;
    }
    // the rows: a category's head, a goal, or the rest of a goal's text
    let shown: Vec<usize> = (0..defs.len()).filter(|&k| picking || mark(k).is_some()).collect();
    if shown.is_empty() {
        text_at(rx, top, top + line, f(3), MUTED, b"No goals picked", 0);
        return;
    }
    let rh = text_width(f(2), b"Mg") * 2 / 3 + 10;
    let per = ((y2 - top - 8) / rh).max(1) as usize;
    let mut all: Vec<(Option<usize>, Vec<u8>, bool)> = Vec::new(); // goal, text, the first line of it
    let mut last: &[u8] = b"";
    for &k in &shown {
        let d = defs[k];
        if d[2] != last {
            last = d[2];
            all.push((None, last.to_vec(), true));
        }
        // (the three that ask a country: the country in their text once chosen)
        let country = mark(k).map_or(&b""[..], |m| field(m, 4));
        let country = if country.is_empty() { goals::CHOICE.to_string() } else { latin1(country).to_string() };
        let text = latin1(d[3]).replace(goals::CHOICE, &country);
        all.push((Some(k), to_latin1(&text), true));
    }
    let columns = if all.len() > per && rr - rx >= 900 { 2 } else { 1 };
    let (gap, cw) = (16, (rr - rx - (columns - 1) * 16) / columns);
    let (status, room) = (text_width(f(2), b"Choose a country") + 12, cw - 24 - text_width(f(2), b"Choose a country") - 70);
    let mut k = 0;
    while k < all.len() {
        let fits = clip_text(f(2), &all[k].1, room).len();
        if all[k].0.is_some() && fits < all[k].1.len() {
            let cut = all[k].1[..fits].iter().rposition(|&b| b == b' ').map_or(fits.max(1), |s| s + 1);
            let rest = all[k].1.split_off(cut);
            all.insert(k + 1, (all[k].0, rest, false));
        }
        k += 1;
    }
    // (a goal is not cut by the foot of a column: an empty row pushes it to the next; a group's
    // heading neither: "Special achievements" stood alone at the foot)
    let mut k = 0;
    while k + 1 < all.len() {
        let heading = all[k].0.is_none() && !all[k].1.is_empty();
        if k % per == per - 1 && (heading || all[k].0.is_some() && all[k].2 && !all[k + 1].2) {
            all.insert(k, (None, Vec::new(), true));
        }
        k += 1;
    }
    SCROLL = SCROLL.min(all.len().saturating_sub(per * columns as usize));
    for (n, (goal, text, first)) in all.iter().skip(SCROLL).take(per * columns as usize).enumerate() {
        let (c, row) = ((n / per) as i32, (n % per) as i32);
        let (x, y) = (rx + c * (cw + gap), top + row * rh);
        let Some(g) = goal else {
            text_at(x, y, y + rh, f(2), CYAN, text, 0);
            continue;
        };
        let m = mark(*g);
        let s = Spot::Goal(*g);
        // (a goal's every line takes its click and lights with it, the whole row wide but for a
        // country chip: only the first line's left part did, "hard to
        // pick")
        let asks = latin1(defs[*g][3]).contains(goals::CHOICE);
        let chip_room = if asks && m.is_some() && picking { status + 56 } else { 0 };
        if !first {
            if host && (picking || m.is_some()) {
                let r = (x, y - 2, x + cw, y + rh - 2);
                spot(r, s.clone());
            }
            text_at(x + 24, y - 4, y + rh - 4, f(2), if m.is_some() || !picking { INK } else { MUTED }, text, 0);
            continue;
        }
        let r = (x, y, x + cw, y + rh - 2);
        if host && (picking || m.is_some()) {
            // (left of the status column and the points: the country chip there has its own click)
            spot((r.0, r.1, r.2 - chip_room, r.3), s);
        }
        let done = m.is_some_and(|m| reached(m));
        let size = rh * 55 / 100;
        let mark_at = (x + 2, y + (rh - size) / 2 - 1, x + 2 + size, y + (rh + size) / 2 - 1);
        round(mark_at, 3, if done { SUCCESS } else if picking && m.is_some() { SELECTED } else { BORDER });
        if done || picking && m.is_some() {
            draw_icon(ICON_CHECK, (mark_at.0 + mark_at.2) / 2, mark_at.1 + size / 5, size * 6 / 10, if done { INK } else { GOLD });
        }
        text_at(x + 24, y, y + rh, f(2), if m.is_some() || !picking { INK } else { MUTED }, text, 0);
        text_at(r.2, y, y + rh, f(2), PRIMARY, &[b"+", defs[*g][4]].concat(), 2);
        // where it stands: the season reached, a country to choose, or the host's to tick
        let at = r.2 - 44;
        if let Some(m) = m.filter(|m| reached(m)) {
            let y0 = number(field(m, 3));
            text_at(at, y, y + rh, f(2), SUCCESS, format!("{y0}/{:02}", (y0 + 1) % 100).as_bytes(), 2);
        } else if asks && m.is_some() && picking && host {
            let label: &[u8] = if field(m.unwrap(), 4).is_empty() { b"Choose a country" } else { b"Change country" };
            let chip = (at - text_width(f(2), label) - 12, y + 1, at, y + rh - 3);
            let cs = Spot::Country(*g);
            round(chip, 4, CARD);
            text_at((chip.0 + chip.2) / 2, chip.1, chip.3, f(2), CYAN, label, 1);
            spot(chip, cs);
        } else if asks && m.is_some_and(|m| field(m, 4).is_empty()) {
            text_at(at, y, y + rh, f(2), MUTED, b"No country", 2);
        } else if defs[*g][5] != b"1" {
            text_at(at, y, y + rh, f(2), MUTED, b"Host ticks", 2);
        }
    }
    pager(if random_w > 0 { rr - random_w - 10 } else { rr }, y1 + 6, step, SCROLL > 0, SCROLL + per * (columns as usize) < all.len());
}
