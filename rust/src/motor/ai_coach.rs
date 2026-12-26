// The coach (option `Coach`): Claude as the club's coach, a screen of its own behind a button in the menu bar: a briefing
// for the next match, an analysis of the last one, a team report and a conversation. The button is there when `cmui.ini`
// next to the game has a line `claude_api_key=`; `claude_model=` picks another model.
//
// The screen is built where the world is, so the host asks for everyone, with its key; a network client gets the answer as
// widgets (`send_page`) and draws the same page. A question goes out on a thread of its own and the game goes on; the
// screen is built again when the answer is there. An answer is kept until the game day changes.

use super::canvas::*;
use super::cmui::*;
use super::{
    c_string_len, chat_item_text, club_history_action, club_screen_data, comp_click_menubar, current_human_display, display_item, display_item_at, display_list, draw_shirt, menubar_command_remote, read_i16, read_i32, read_u32, read_usize, current_screen_node, screen_node_fields, SCREEN_WIDTH, drawing_of_text, exe, full_name, get_screen_param, half_stars, known_name, match_record,
    kits_on_pitch, kits_shirt, match_record_row, match_record_team, places_on_pitch, picture_at, position_fit, set_screen_param, shape, squad_players, tactic_labels, tel26_add_area, tel26_add_button, tel26_add_item, tel26_back_next,
    tel26_slot_manager, text_word, to_latin1, unpack_pixel, Man, Side, GUI_TAB_BAR_COLOUR, G_GUI_COLOUR_PALE_GREY, G_GUI_COLOUR_YELLOW, G_INJURY, G_MATCH_STATS, G_SCREEN_MANAGER, SCREEN_PIXEL_FORMAT, SPOTS,
};
use crate::options::{on, Opt};
use std::ffi::CString;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::{Mutex, OnceLock};

const AREA: [u8; 3] = [0x1a, 0x1c, 0x20];
const GOLD: [u8; 3] = [0xe0, 0xb8, 0x50];
const WHITE: [u8; 3] = [0xf0, 0xf2, 0xf4];
const LIGHT: [u8; 3] = [0xd8, 0xdc, 0xe2];
const GREY: [u8; 3] = [0x9a, 0xa0, 0xa8];

const TABS: [&core::ffi::CStr; 4] = [c"Pre-Match Briefing", c"Post-Match Analysis", c"Team Report", c"Ask The Coach"];
const ASK: usize = 3;
/// The command of the button in the menu bar, and of the clicks on the page (a question typed in has the chat's own id 1).
pub(crate) const COACH_OPEN: usize = 0x5f1;
const SAID: i32 = 1;
const TAB_CLICK: i32 = 0x32;
const AGAIN: i32 = 0x33;
const SCROLL: i32 = 0x34;
const DATA: &str = "coax:";
const PAGE: &str = "coac:";
const BOX: [i32; 4] = [0x64, 0x7c, 0x316, 0x224];
/// The lines a click on More or Up goes.
const STEP: usize = 8;

/// Notches of the mouse wheel not yet used (up positive), from the game window's messages.
static WHEEL: AtomicI32 = AtomicI32::new(0);

pub(crate) fn coach_wheel(notches: i32) {
    WHEEL.fetch_add(notches, Ordering::Relaxed);
}

/// The wheel as a click on Up or More of the coach's screen in Display `d` (also a network client's): the widget, when
/// the wheel moved and the words go on that way.
pub(crate) unsafe fn wheel_click(d: usize) -> Option<u32> {
    let notches = WHEEL.swap(0, Ordering::Relaxed);
    if notches == 0 {
        return None;
    }
    let wanted: &[u8] = if notches > 0 { b"Up" } else { b"More" };
    (0..read_i16(d + display_list::ITEM_COUNT).max(0)).find_map(|k| {
        let item = display_item_at(d, k);
        let text = item + display_item::TEXT;
        let ours = read_u32(item + display_item::ID) == SCROLL as u32 && core::slice::from_raw_parts(text as *const u8, c_string_len(text)) == wanted;
        ours.then_some(k as u32)
    })
}

/// What a manager has asked and heard today.
#[derive(Default)]
struct Talk {
    day: i32,
    /// The coach's words for each tab, *..* in gold, " | " a new paragraph.
    words: [Vec<u8>; 4],
    visuals: [Option<Visual>; 4],
    /// The conversation: question, answer as it came.
    chat: Vec<(String, String)>,
    question: String,
    waiting: Option<usize>,
    /// The texts of the screen the manager came from.
    seen: String,
    /// Goes up with every change; the screen shows the one in its parameter 2.
    version: usize,
}

/// By manager and club.
static TALKS: Mutex<Vec<((usize, usize), Talk)>> = Mutex::new(Vec::new());
/// The answers that came: whose, for which tab, asked on which day.
static REPLIES: Mutex<Vec<((usize, usize), usize, i32, Result<String, String>)>> = Mutex::new(Vec::new());

fn setting(name: &str) -> Option<String> {
    let text = std::fs::read_to_string("cmui.ini").ok()?;
    text.lines().find_map(|l| l.split_once('=').filter(|(k, _)| k.trim() == name).map(|(_, v)| v.trim().to_string())).filter(|v| !v.is_empty())
}

fn key() -> Option<&'static str> {
    static KEY: OnceLock<Option<String>> = OnceLock::new();
    KEY.get_or_init(|| setting("claude_api_key")).as_deref()
}

fn model() -> String {
    setting("claude_model").unwrap_or_else(|| "claude-haiku-5-5".to_string())
}

/// The manager at the screen and the club; the club 0 without a job.
unsafe fn me() -> (usize, usize) {
    let manager = tel26_slot_manager();
    if manager.is_null() { (0, 0) } else { (manager.addr(), manager.club_job().addr()) }
}

pub(crate) unsafe fn coach_button() -> bool {
    on(Opt::Coach) && key().is_some() && me().1 != 0
}

/// The texts of the screen the manager looks at, a row a line, from top to bottom: the squad he came from, or the match
/// as it stands.
unsafe fn screen_texts() -> String {
    let d = current_human_display();
    let mut items: Vec<(i32, i32, Vec<u8>)> = (0..read_i16(d + display_list::ITEM_COUNT)).map(|k| display_item_at(d, k)).map(|i| {
        (read_i32(i + display_item::Y1), read_i32(i + display_item::X1), game_text(i + display_item::TEXT, 256))
    }).filter(|(_, x, text)| !text.is_empty() && *x >= read_i32(SCREEN_WIDTH) / 9).collect(); // (without the menu bar)
    items.sort_by_key(|i| (i.0, i.1));
    let mut out = String::new();
    let mut last = i32::MIN;
    for (y, _, text) in items {
        out += if y == last { " | " } else { "\n" };
        last = y;
        out += &latin1(&text);
        if out.len() > 5000 {
            break;
        }
    }
    out
}

pub(crate) unsafe fn coach_open() {
    if read_usize(current_screen_node(G_SCREEN_MANAGER) + screen_node_fields::BUILD) != coach_draw as usize {
        let seen = screen_texts();
        talk(me(), |t| t.seen = seen);
    }
    if exe::screenmanager_open_screen(G_SCREEN_MANAGER, coach_draw as usize, coach_input as usize, 0, 0usize, 0) == 0 {
        return;
    }
    for k in 0..3 {
        set_screen_param(k, 0); // the tab, the first line of the words, the version shown
    }
}

/// The day a talk belongs to, another number for another game loaded.
unsafe fn stamp() -> i32 {
    today().wrapping_add((super::side_files::game() as i32).wrapping_mul(1_000_000))
}

unsafe fn today() -> i32 {
    rd::<i16>(TODAY + 2) as i32 * 366 + rd::<i16>(TODAY) as i32
}

/// Works on the talk of `who`, a fresh one on another day, with the answers that came in it.
unsafe fn talk<R>(who: (usize, usize), work: impl FnOnce(&mut Talk) -> R) -> R {
    let day = stamp();
    let mut talks = TALKS.lock().unwrap();
    for (whose, tab, asked, reply) in core::mem::take(&mut *REPLIES.lock().unwrap()) {
        if let Some((_, t)) = talks.iter_mut().find(|t| t.0 == whose && t.1.day == asked) {
            t.take_reply(tab, reply);
        }
    }
    let k = talks.iter().position(|t| t.0 == who).unwrap_or_else(|| {
        talks.push((who, Talk::default()));
        talks.len() - 1
    });
    let t = &mut talks[k].1;
    if t.day != day {
        *t = Talk { day, version: t.version + 1, ..Talk::default() };
    }
    work(t)
}

impl Talk {
    fn take_reply(&mut self, tab: usize, reply: Result<String, String>) {
        (self.waiting, self.version) = (None, self.version + 1);
        match reply {
            Ok(reply) => {
                let (text, visual) = read_answer(&reply);
                self.words[tab] = game_words(&text);
                self.visuals[tab] = Some(visual).filter(|v| !v.is_empty());
                if tab == ASK {
                    // (as it came: the model goes on in its own format)
                    self.chat.push((self.question.clone(), reply));
                    self.words[tab] = [b"*You:* ", &to_latin1(&self.question.replace('*', ""))[..], b" | ", &self.words[tab]].concat();
                }
            }
            Err(e) => (self.words[tab], self.visuals[tab]) = (to_latin1(&format!("The coach could not answer: {e}")), None),
        }
    }
}

unsafe extern "C" fn coach_input(mut widget: u32) -> i32 {
    // (a network client's wheel comes as its own click, `wheel_click` in the client's loop)
    if widget as i16 == -1 && !menubar_command_remote() {
        widget = wheel_click(current_human_display()).unwrap_or(widget);
    }
    let who = me();
    let tab = get_screen_param(0).min(ASK);
    if widget as i16 != -1 {
        let value = club_screen_data(widget) as usize;
        match club_history_action(widget) as i32 {
            TAB_CLICK => {
                set_screen_param(0, value.saturating_sub(1));
                set_screen_param(1, 0);
                return -11;
            }
            SCROLL => {
                set_screen_param(1, value);
                return -11;
            }
            AGAIN => {
                set_screen_param(1, 0);
                talk(who, |t| {
                    if t.waiting.is_none() {
                        (t.words[tab], t.visuals[tab]) = (Vec::new(), None);
                        if tab == ASK {
                            t.chat.clear();
                        }
                    }
                });
                return -11;
            }
            SAID if tab == ASK => {
                let said = chat_item_text(widget as i16);
                let said = if said == 0 { Vec::new() } else { game_text(said, 256) };
                let said = latin1(&said).trim().to_string();
                if !said.is_empty() {
                    set_screen_param(1, 0);
                    ask(who, ASK, said);
                }
                return -11;
            }
            _ => {}
        }
    }
    let r = comp_click_menubar(widget);
    if r == 0 && talk(who, |t| t.version) != get_screen_param(2) { -11 } else { r }
}

/// Asks about a tab, on a thread: nothing while an answer is on its way.
unsafe fn ask(who: (usize, usize), tab: usize, question: String) {
    let Some(key) = key() else { return };
    if talk(who, |t| t.waiting.is_some()) {
        return;
    }
    let system = SYSTEM.replace("{club}", &club_name(who.1)) + &game_data(who.1) + &talk(who, |t| format!("\nTHE SCREEN THE MANAGER CAME FROM (its texts, row by row)\n{}\n", t.seen));
    let mut messages: Vec<(&str, String)> = Vec::new();
    talk(who, |t| {
        if tab == ASK {
            for (q, a) in &t.chat[t.chat.len().saturating_sub(6)..] {
                messages.extend([("user", q.clone()), ("assistant", a.clone())]);
            }
            messages.push(("user", question.clone()));
        } else {
            messages.push(("user", TASKS[tab].to_string()));
        }
        (t.question, t.waiting, t.version) = (question, Some(tab), t.version + 1);
    });
    let (body, day) = (request_json(&model(), &system, &messages), stamp());
    std::thread::spawn(move || {
        let reply = post(key, &body).and_then(|r| answer_of(&r));
        REPLIES.lock().unwrap().push((who, tab, day, reply));
    });
}

const SYSTEM: &str = "You are the first-team coach at {club} in Championship Manager 01/02, talking to the manager, who plays the game. \
Work only from the game data below; never make up players, results or numbers, and say so briefly when the data does not tell. \
Talk like a football coach: direct and concrete, no filler. Plain text only: no markdown, headings, tables or emoji. \
Put *asterisks* around player and club names. Separate paragraphs with a blank line; a list item starts with \"- \". \
Give advice the manager can set in the game: formation and positions; team instructions (mentality, passing, tempo, width, closing down, tackling, marking, offside trap, counter attack, playmaker, target man); \
player instructions (forward runs, run with ball, long shots, through balls, crossing, closing down, tight marking, free role). \
Stars are the assistant manager's rating out of 5. \
Answer in the JSON format given: text is what you say (under 250 words: the pitch, cards and bars beside it show the rest); \
formation and xi an eleven (one GK, a slot each, names exactly as in the game data) when you pick or suggest one, else empty; \
players the few you single out (club exactly as in the game data, stars from the data or 0, a short note); \
bars only comparisons the task asks for; score only for a match you analyse (else empty names and 0).\n\nGAME DATA\n";

unsafe extern "C" fn coach_draw() {
    let tab = get_screen_param(0).min(ASK);
    let who = me();
    let club = who.1;
    exe::background_set_club_picture(club, 0, 0);
    let (mut fore, mut back) = (0xffffu32, 0u32);
    if club != 0 {
        exe::database_get_club_kit_colours(club, 1, &mut fore, &mut back);
    }
    // ("<Club> - Coach": the title gets the club's crest as the other pages' titles do)
    let title = if club == 0 { b"Coach".to_vec() } else { [game_text(club + 4, 51), b" - Coach".to_vec()].concat() };
    let title = CString::new(title).unwrap_or_default();
    exe::screenmanager_add_screen_title(G_SCREEN_MANAGER, back, fore, title.as_ptr() as usize);
    exe::menubar_build(4, 0);
    if club == 0 {
        exe::screenmanager_add_screen_subtitle(G_SCREEN_MANAGER, c"You need a club to have a coach.".as_ptr() as usize, 1);
        return tel26_back_next();
    }
    if tab != ASK && talk(who, |t| t.words[tab].is_empty()) {
        ask(who, tab, String::new());
    }
    let next = next_match(club).map_or("No next match known".to_string(), |n| format!("Next match: {}", n.1));
    let line = CString::new(to_latin1(&format!("{next}   -   Claude ({})", model()))).unwrap_or_default();
    exe::screenmanager_add_screen_subtitle(G_SCREEN_MANAGER, line.as_ptr() as usize, 1);
    let ink = if unpack_pixel(back & 0xffff, SCREEN_PIXEL_FORMAT).iter().map(|&c| c as u32).sum::<u32>() < 0x180 { 0xffff } else { 0 };
    let again = if tab == ASK { c"New Talk" } else { c"Ask Again" };
    tel26_add_button([0x2b8, 0xf, 0x311, 0x23, 0x30, back, 0xc, 1, ink, again.as_ptr() as u32, AGAIN as u32, 0]);

    let word = |a: usize| rd::<u16>(a) as u32;
    let (face, chosen, other) = (word(GUI_TAB_BAR_COLOUR), word(G_GUI_COLOUR_YELLOW), word(G_GUI_COLOUR_PALE_GREY));
    let area = tel26_add_area(current_human_display(), [0x64, 0x50, 0x316, 0x73, 4, 0, 1, 0, 1, 0, u32::MAX]);
    for (k, name) in TABS.iter().enumerate() {
        let (flags, colour) = if k == tab { (0x830, chosen) } else { (0x30, other) };
        tel26_add_item(current_human_display(), [2, 0, 0, 0, 0, k as u32, 0, flags, face, face, 0xc, 1, colour, name.as_ptr() as u32, 0, TAB_CLICK as u32, k as u32 + 1, area]);
    }

    let from = get_screen_param(1);
    let page = talk(who, |t| {
        set_screen_param(2, t.version);
        let words: &[u8] = if t.waiting == Some(tab) {
            b"The coach is thinking..."
        } else if t.waiting.is_some() && t.words[tab].is_empty() {
            b"The coach is still busy with your other question."
        } else if !t.words[tab].is_empty() {
            &t.words[tab]
        } else {
            b"Ask about your squad, the next match, tactics, training or transfers: type a question below and press Enter. Follow-up questions carry on the conversation; New Talk starts again."
        };
        let mut page = format!("B\t{from}\t{}\t{}\t{}", back & 0xffff, fore & 0xffff, latin1(words).replace(['\t', '\n'], " "));
        if let Some(v) = t.visuals[tab].as_ref().filter(|_| t.waiting != Some(tab)) {
            page += &v.lines();
        }
        page
    });
    let mut frame = BOX;
    if tab == ASK {
        // the question box, as the chat's
        frame[3] = 0x208;
        // (no text: the game writes what is typed back to the address of the one given)
        tel26_add_item(current_human_display(), [0x10018, 0x6e, 0x20d, 0x30c, 0x221, 0, 0, 2, 0, 0, 1, 2, other, 0, 0xf0, SAID as u32, 0, u32::MAX]);
    }
    send_page(DATA, &page);
    // the club's designed kit for the shirts of the page's pitch (option `Kits`)
    if on(Opt::Kits) && exe::database_is_national_team(club) == 0 {
        kits_on_pitch(club, 0, back & 0xffff, text_word([0x1c, 0x8c, 0x3c]));
    }
    picture_at(frame, PAGE);
    let mut more = false;
    laid_out(|| more = draw_page(&page, on_screen(frame)));
    let y = 0x238;
    if from > 0 {
        tel26_add_button([0x1a4, y, 0x1ea, y + 0x14, 0x30, face, 0xc, 1, other, c"Up".as_ptr() as u32, SCROLL as u32, from.saturating_sub(STEP) as u32]);
    }
    if more {
        tel26_add_button([0x1ee, y, 0x234, y + 0x14, 0x30, face, 0xc, 1, other, c"More".as_ptr() as u32, SCROLL as u32, (from + STEP) as u32]);
    }
    tel26_back_next();
}

/// Draws widget `item` when it is the coach's page: its text comes from the widgets before it.
pub(crate) unsafe fn coach_picture(item: usize, text: &[u8], rect: [i32; 4]) -> bool {
    if text == PAGE.as_bytes() {
        draw_page(&sent_page(item, DATA, PAGE), rect);
    }
    text == PAGE.as_bytes() || text.starts_with(DATA.as_bytes())
}

impl Visual {
    /// As lines of the page: `F` the formation, `X` a man and his slot, `P` a card, `S` a bar, `G` the score.
    fn lines(&self) -> String {
        let t = |b: &[u8]| latin1(b).replace(['\t', '\n'], " ");
        let mut out = format!("\nF\t{}", t(&self.formation));
        out.extend(self.xi.iter().map(|(name, slot)| format!("\nX\t{}\t{}", t(name), t(slot))));
        out.extend(self.players.iter().map(|c| format!("\nP\t{}\t{}\t{}\t{}\t{}", t(&c.name), t(&c.club), t(&to_latin1(&c.verdict)), c.stars, t(&c.note))));
        out.extend(self.bars.iter().map(|(label, ours, theirs)| format!("\nS\t{}\t{ours}\t{theirs}", t(label))));
        if let Some((home, away, hg, ag)) = &self.score {
            out += &format!("\nG\t{}\t{}\t{hg}\t{ag}", t(home), t(away));
        }
        out
    }

    fn of_lines(page: &str) -> Visual {
        let mut v = Visual::default();
        for l in page.lines().skip(1) {
            let f: Vec<&str> = l.split('\t').collect();
            let at = |k: usize| to_latin1(f.get(k).unwrap_or(&""));
            let number = |k: usize| f.get(k).and_then(|n| n.parse::<f64>().ok()).unwrap_or(0.0);
            match f[0] {
                "F" => v.formation = at(1),
                "X" => v.xi.push((at(1), at(2))),
                "P" => v.players.push(Card { name: at(1), club: at(2), verdict: f.get(3).unwrap_or(&"").to_string(), stars: number(4), note: at(5) }),
                "S" => v.bars.push((at(1), number(2), number(3))),
                "G" => v.score = Some((at(1), at(2), number(3) as i64, number(4) as i64)),
                _ => {}
            }
        }
        v
    }
}

/// Draws the page, or lays it out; whether the words go on below it. In the left column the score, the coach's eleven on a
/// pitch and the bars, in the right one the cards and the words.
unsafe fn draw_page(page: &str, [x1, y1, x2, y2]: [i32; 4]) -> bool {
    let head: Vec<&str> = page.lines().next().unwrap_or("").splitn(5, '\t').collect();
    let &[_, from, back, fore, words] = &head[..] else { return false };
    let from = from.parse().unwrap_or(0);
    let v = Visual::of_lines(page);
    rounded(x1, y1, x2, y2, AREA, 6);
    let (line, words) = (tall(2) + 6, to_latin1(words));
    let (bottom, m) = (y2 - 12, (x2 - x1) / 60);
    let left_used = v.score.is_some() || !v.xi.is_empty() || !v.bars.is_empty();
    let split = if left_used { x1 + (x2 - x1) * 40 / 100 } else { x1 };
    let (lx1, lx2, rx1, rx2) = (x1 + m, split - m / 2, split + m, x2 - m);
    let mut ly = y1 + 12;
    if let Some((home, away, hg, ag)) = &v.score {
        draw_score(lx1, ly, lx2, line * 2, home, away, *hg, *ag);
        ly += line * 2 + 12;
    }
    let bars_h = if v.bars.is_empty() { 0 } else { v.bars.len() as i32 * (line + 4) + line + 6 };
    if !v.xi.is_empty() {
        let title = [&b"THE COACH'S XI"[..], if v.formation.is_empty() { b"" } else { b"  -  " }, &v.formation].concat();
        text_at(lx1, ly, ly + line, 1, GOLD, &title, 0);
        ly += line + 4;
        let h = (bottom - bars_h - ly).min((lx2 - lx1) * 3 / 2);
        let w = (h * 3 / 4).min(lx2 - lx1);
        let px = (lx1 + lx2 - w) / 2;
        draw_eleven([px, ly, px + w, ly + h], &v.xi, (back.parse().unwrap_or(0), fore.parse().unwrap_or(0xffff)));
        ly += h + 10;
    }
    if !v.bars.is_empty() {
        text_at(lx1, ly, ly + line, 1, GOLD, if v.bars.iter().all(|b| b.2 < 0.0) { b"SQUAD DEPTH" } else { b"THE MATCH" }, 0);
        ly += line + 6;
        for b in &v.bars {
            draw_bar(lx1, ly, lx2, line, b);
            ly += line + 4;
        }
    }
    let mut cy = y1 + 12;
    for card in &v.players {
        // (the words keep a third of the column)
        if cy + line * 2 + 6 > y1 + (y2 - y1) * 2 / 3 {
            break;
        }
        draw_card(rx1, cy, rx2, line, card);
        cy += line * 2 + 10;
    }
    flow([rx1, cy + 6, rx2, bottom], line, from, &words)
}

/// The words over more lines from line `from`, *..* in gold, `|` a new paragraph; whether they go on below.
unsafe fn flow([x1, y1, x2, y2]: [i32; 4], line: i32, from: usize, text: &[u8]) -> bool {
    let space = text_width(2, b"a a") - text_width(2, b"aa");
    let (mut x, mut y, mut n, mut top) = (x1, 0, 0, 0);
    for (k, part) in text.split(|&c| c == b'*').enumerate() {
        for word in part.split(|&c| c == b' ').filter(|w| !w.is_empty()) {
            let w = text_width(2, word);
            let mut down = 0;
            if word == b"|" {
                down = line * 3 / 2;
            } else if b".,:;)'".contains(&word[0]) && x > x1 {
                x -= space; // (it stays on the word before it)
            } else if x + w > x2 && x > x1 {
                down = line;
            }
            if down > 0 {
                (x, y, n) = (x1, y + down, n + 1);
                if n == from {
                    top = y;
                }
            }
            if word == b"|" || n < from {
                x += if word == b"|" { 0 } else { w + space };
                continue;
            }
            let at = y1 + y - top;
            if at + line > y2 {
                return true;
            }
            text_at(x, at, at + line, 2, if k % 2 == 1 { GOLD } else { LIGHT }, word, 0);
            x += w + space;
        }
    }
    false
}

/// The coach's eleven on a pitch: shirts in the kit, names on dark tags, the slots in gold.
unsafe fn draw_eleven([x1, y1, x2, y2]: [i32; 4], xi: &[(Vec<u8>, Vec<u8>)], (back, fore): (u16, u16)) {
    if dry() {
        return;
    }
    drawing_of_text(b"grass:", [x1, y1, x2, y2]);
    let slots: Vec<&str> = xi.iter().map(|p| SPOTS.iter().map(|s| s.4).find(|s| s.as_bytes() == p.1).unwrap_or("MC")).collect();
    let (s, tag, room) = ((y2 - y1) / 34, tall(1) + 2, (x2 - x1) * 29 / 100);
    for ((name, slot), (across, down)) in xi.iter().zip(places_on_pitch(&slots)) {
        let (cx, cy) = (x1 + ((x2 - x1) as f32 * across) as i32, y1 + ((y2 - y1) as f32 * down) as i32);
        let shirt = if slot == b"GK" { (text_word([0x1c, 0x8c, 0x3c]) as u16, text_word([0x10, 0x20, 0x14]) as u16) } else { (back, fore) };
        if !kits_shirt([cx - s, cy - s, cx + s, cy + s], shirt.0) {
            draw_shirt([cx - s, cy - s, cx + s, cy + s], shirt.0, shirt.1);
        }
        let shown = clip_text(1, surname(name), room);
        let half = text_width(1, &shown) / 2 + 6;
        let nx = cx.clamp(x1 + half + 2, x2 - half - 2);
        rounded(nx - half, cy + s + 2, nx + half, cy + s + 2 + tag, [0x14, 0x18, 0x1c], 4);
        text_at(nx, cy + s + 2, cy + s + 2 + tag, 1, WHITE, &shown, 1);
        text_at(nx, cy + s + 3 + tag, cy + s + 3 + tag * 2, 1, GOLD, slot, 1);
    }
}

/// `half` half stars from 0 to 10.
unsafe fn stars(x: i32, y: i32, size: i32, half: i32) {
    if !dry() {
        drawing_of_text(format!("stars:{half},1").as_bytes(), [x, y, x + size * 5, y + size]);
    }
}

unsafe fn crest(name: &[u8], x: i32, y: i32, size: i32) -> bool {
    dry() || super::draw_crest(name, x, y, size)
}

/// A club's name as the crests have it.
unsafe fn club_name(club: usize) -> String {
    latin1(&game_text(club + 0x38, 26)).into_owned()
}

unsafe fn club_at(index: i32) -> usize {
    rd::<usize>(CLUB_TABLE) + index as usize * CLUB_SIZE
}

unsafe fn index_of(club: usize) -> i32 {
    ((club - rd::<usize>(CLUB_TABLE)) / CLUB_SIZE) as i32
}

/// The club's next match: the opponent, and the whole in words.
unsafe fn next_match(club: usize) -> Option<(usize, String)> {
    let index = index_of(club);
    let (day, year) = (rd::<i16>(TODAY) as i32, rd::<i16>(TODAY + 2) as i32);
    let end = if day + 60 >= 365 { (day + 60 - 365, year + 1) } else { (day + 60, year) };
    let f = form::fixtures(index, (day, year), end).into_iter().find(|f| f.score.is_none() && f.home >= 0 && f.away >= 0 && !form::comp_name(f.comp).starts_with(b"Reserve"))?;
    let home = f.home == index;
    let opponent = club_at(if home { f.away } else { f.home });
    let comp = latin1(&form::comp_name(f.comp)).into_owned();
    let when = day_text(f.date.1 * 366 + f.date.0);
    Some((opponent, format!("{} {}, {}{when}", club_name(opponent), if home { "at home" } else { "away" }, if comp.is_empty() { comp } else { comp + ", " })))
}

/// The club's last match with its statistics, in words.
unsafe fn last_match(club: usize) -> Option<String> {
    let (day, year) = (rd::<i16>(TODAY) as i32, rd::<i16>(TODAY + 2) as i32);
    let start = if day < 60 { (day + 305, year - 1) } else { (day - 60, year) };
    let f = form::fixtures(index_of(club), start, (day, year)).into_iter().rev().find(|f| f.score.is_some() && f.home >= 0 && f.away >= 0 && !form::comp_name(f.comp).starts_with(b"Reserve"))?;
    let (hg, ag) = f.score?;
    let mut out = format!("{} {hg} - {ag} {}, {}, {}\n", club_name(club_at(f.home)), club_name(club_at(f.away)), latin1(&form::comp_name(f.comp)), day_text(f.date.1 * 366 + f.date.0));
    let stats = rd::<usize>(G_MATCH_STATS);
    if f.slot < 0 || exe::match_stats_fixture_entry_matches(stats, f.slot, f.home, f.away, f.date.0, f.date.1) == 0 {
        return Some(out + "(the statistics of this match are no longer kept)\n");
    }
    let mut record = vec![0u8; 0xd7a];
    let r = record.as_mut_ptr() as usize;
    if exe::match_stats_read_match_record(stats, f.slot as u32, r) == 0 {
        return Some(out);
    }
    let part = |won: u16, all: u16| if all > 0 { won as u32 * 100 / all as u32 } else { 0 };
    for (k, club) in [f.home, f.away].into_iter().enumerate() {
        use match_record_row as m;
        use match_record_team as t;
        let side = r + match_record::HOME_TEAM + k * match_record::SIDE_SIZE;
        let byte = |at: usize| rd::<u8>(side + at);
        out += &format!(
            "{}: possession {}%, shots {}, on target {}, corners {}, fouls {}, offsides {}, yellow cards {}, red cards {}, passes completed {}%, tackles won {}%\n",
            club_name(club_at(club)), byte(t::POSSESSION), byte(t::SHOTS), byte(t::SHOTS_ON_TARGET), byte(t::CORNERS), byte(t::FOULS), byte(t::OFFSIDES), byte(t::YELLOW_CARDS), byte(t::RED_CARDS),
            part(rd(side + t::PASSES_COMPLETED), rd(side + t::PASSES)), part(rd(side + t::TACKLES_WON), rd(side + t::TACKLES)),
        );
        for n in 0..20 {
            let row = side + t::ROWS + n * m::SIZE;
            let (id, on, off) = (rd::<i32>(row), rd::<i8>(row + m::MINUTE_ON), rd::<i8>(row + m::MINUTE_OFF));
            if id < 0 || id >= rd::<i32>(STAFF_COUNT) || n >= 11 && on < 0 {
                continue;
            }
            let count = |at: usize| rd::<u8>(row + at);
            out += &format!("- {}, rating {}, goals {}, assists {}, shots {}", known_name(rd::<usize>(STAFF_TABLE) + id as usize * 0x6e), count(m::MATCH_GRADE), count(m::GOALS), count(m::ASSISTS), count(m::SHOTS));
            for (minute, what) in [(on, "came on"), (off, "taken off"), (rd::<i8>(row + m::INJURY_MINUTE), "injured"), (rd::<i8>(row + m::MINUTE_LEFT_PITCH), "left the pitch")] {
                if minute >= 0 {
                    out += &format!(", {what} {minute}'");
                }
            }
            out += "\n";
        }
    }
    Some(out)
}

/// What the coach knows: the day, the squad and the best elevens as the assistant sees them, the next opponent's likely
/// eleven, the last match.
unsafe fn game_data(club: usize) -> String {
    let (day, year) = (rd::<i16>(TODAY) as i32, rd::<i16>(TODAY + 2) as i32);
    let mut out = format!("Today: {}\n", day_text(today()));
    let league = rd::<usize>(club + 0x57);
    if readable(league, 0x37) {
        out += &format!("Our league: {}\n", latin1(&game_text(league + 4, 51)));
    }
    if let Some(places) = tactic_labels() {
        out += &format!("Our formation now: {} ({})\n", shape(&places), places.join(" "));
    }
    let side = |club: usize| Side { club, team: 0, fixture: 0, with_reserves: false };
    let ours = side(club);
    let judge = ours.judge();
    let report = ours.report();
    if let Some(r) = &report {
        out += &format!("Assistant manager {} recommends {} and says: {}\n", r.by, r.formation, r.says.replace('*', "").trim());
    }
    out += "\nOUR SQUAD (name, age, positions, stars, condition, average rating this season, value, wage, contract to, the assistant's choice)\n";
    for staff in squad_players(club) {
        let (_, _, born) = day_month(staff + 0x10);
        let (born, born_day) = if born == 1900 { (rd::<u16>(staff + 0x18) as i32, 0) } else { (born, rd::<i16>(staff + 0x10) as i32) };
        let age = year - born - (day < born_day) as i32;
        let star = judge.as_ref().map_or("-".to_string(), |(_, j)| {
            let player = rd::<usize>(staff + 0x61);
            let best = SPOTS.iter().filter(|s| position_fit(player, s.4) >= 15).map(|s| j.score_at(staff, s.4)).fold(0.0, f64::max);
            format!("{}", half_stars(best) as f32 / 2.0)
        });
        let role = report.as_ref().map_or(String::new(), |r| {
            let place = |men: &[Option<Man>]| men.iter().flatten().find(|m| m.staff == staff).map(|m| m.place);
            match (place(&r.first), place(&r.second)) {
                (Some(p), _) => format!("best XI at {p}"),
                (_, Some(p)) => format!("backup XI at {p}"),
                _ => "in neither eleven".to_string(),
            }
        });
        let (wage, value) = money_texts(staff);
        let until = main_contract(staff).map_or("-".to_string(), |c| {
            let (_, m, y) = day_month(c + 0x2d);
            format!("{} {y}", MONTHS[m])
        });
        let rating = super::challenge::season_stat(staff, 6, 0x11);
        let rating = if rating > 0.0 { format!("{rating:.2}") } else { "-".to_string() };
        let fit = exe::injury_get_condition(rd::<usize>(G_INJURY), staff, 1);
        let out_of_it = if ours.available(staff) { "" } else { " NOT AVAILABLE" };
        out += &format!("- {}, {age}, {}, {star} stars, {fit}%{out_of_it}, av. rating {rating}, {value}, {wage}, {until}, {role}\n", known_name(staff), latin1(&positions_text(staff)));
    }
    if let Some((opponent, text)) = next_match(club) {
        out += &format!("\nNEXT MATCH: {text}\n");
        // (as our own assistant sees them)
        if let Some(r) = side(opponent).seen_by(&ours) {
            out += &format!("We expect them in a {}:\n", r.formation);
            for m in r.first.iter().flatten() {
                out += &format!("- {} ({}), {} stars\n", m.name, m.place, half_stars(m.score) as f32 / 2.0);
            }
        }
    } else {
        out += "\nNEXT MATCH: not known yet\n";
    }
    let manager = exe::database_get_club_manager(club);
    if manager != 0 {
        out += &format!("\nThe manager you talk to: {}\n", full_name(manager));
    }
    out + &format!("\nOUR LAST MATCH\n{}", last_match(club).unwrap_or("none in the last two months\n".to_string()))
}

/// The main contract of a staff member: his state (0xae2d0c, 0x4f bytes each) +0 is its index in
/// the contract manager's (0xae1050) list of 0x50-byte contracts.
pub(crate) unsafe fn main_contract(staff: usize) -> Option<usize> {
    let id = rd::<i32>(staff);
    if id < 0 || id >= rd::<i32>(0xae2364) || !readable(0xae2d0c, 4) {
        return None;
    }
    let state = rd::<usize>(0xae2d0c) + id as usize * 0x4f;
    let manager = rd::<usize>(0xae1050);
    if !readable(state, 4) || !readable(manager, 4) {
        return None;
    }
    let k = rd::<i32>(state);
    if k < 0 {
        return None;
    }
    let contract = rd::<usize>(manager) + k as usize * 0x50;
    readable(contract, 0x50).then_some(contract)
}

/// A player's wage and value as the game's own pages show them.
pub(crate) unsafe fn money_texts(staff: usize) -> (String, String) {
    let mut wage = [0u8; 256];
    if let Some(c) = main_contract(staff) {
        // STAFF_CONTRACT::format_wage_text(this, out, style 2 "p/w", cash flags 2 separators)
        game::<extern "thiscall" fn(usize, *mut u8, u32, u32)>(0x85e750)(c, wage.as_mut_ptr(), 2, 2);
    }
    let mut value = [0u8; 256];
    // as the Transfer tab writes it: rounded to the display step
    let cash = [((staff + 0x52) as *const i32).read_unaligned(), 0, 0, 0];
    let amount = game::<extern "thiscall" fn(*const i32, u32) -> i64>(0x43f460)(cash.as_ptr(), 6);
    game::<extern "C" fn(*mut u8, i32, i64, u32) -> i32>(0x441c10)(value.as_mut_ptr(), 200, amount, 6);
    (buffer_text(&wage), buffer_text(&value))
}

#[link(name = "winhttp")]
extern "system" {
    fn WinHttpOpen(agent: *const u16, access: u32, proxy: *const u16, bypass: *const u16, flags: u32) -> usize;
    fn WinHttpConnect(session: usize, server: *const u16, port: u16, reserved: u32) -> usize;
    fn WinHttpOpenRequest(connect: usize, verb: *const u16, object: *const u16, version: *const u16, referrer: *const u16, accept: *const *const u16, flags: u32) -> usize;
    fn WinHttpSetTimeouts(handle: usize, resolve: i32, connect: i32, send: i32, receive: i32) -> i32;
    fn WinHttpSendRequest(request: usize, headers: *const u16, headers_len: u32, data: *const u8, data_len: u32, total: u32, context: usize) -> i32;
    fn WinHttpReceiveResponse(request: usize, reserved: usize) -> i32;
    fn WinHttpQueryHeaders(request: usize, level: u32, name: *const u16, buf: *mut u8, len: *mut u32, index: *mut u32) -> i32;
    fn WinHttpReadData(request: usize, buf: *mut u8, len: u32, read: *mut u32) -> i32;
    fn WinHttpCloseHandle(handle: usize) -> i32;
}

/// A surname from a name as the coach writes it ("Wim Jacobs", "Jacobs, W").
fn surname(name: &[u8]) -> &[u8] {
    match name.iter().position(|&c| c == b',') {
        Some(at) => name[..at].trim_ascii(),
        None => name.rsplit(|&c| c == b' ').next().unwrap_or(name),
    }
}

/// A match's score: both crests and names, the goals between them.
unsafe fn draw_score(x1: i32, y: i32, x2: i32, h: i32, home: &[u8], away: &[u8], hg: i64, ag: i64) {
    fill(x1, y, x2, y + h, [0x22, 0x26, 0x2c]);
    let mid = (x1 + x2) / 2;
    let goals = to_latin1(&format!("{}  -  {}", hg.max(0), ag.max(0)));
    let gw = text_width(5, &goals) / 2 + 16;
    text_at(mid, y, y + h, 5, GOLD, &goals, 1);
    let size = h * 75 / 100;
    let room = mid - gw - x1 - size - 24;
    if crest(home, x1 + 10, y + (h - size) / 2, size) {
        text_at(mid - gw, y, y + h, 3, WHITE, &clip_text(3, home, room), 2);
    } else {
        text_at(mid - gw, y, y + h, 3, WHITE, &clip_text(3, home, room + size), 2);
    }
    crest(away, x2 - 10 - size, y + (h - size) / 2, size);
    text_at(mid + gw, y, y + h, 3, WHITE, &clip_text(3, away, room), 0);
}

/// A bar: ours against theirs (a match: the share of each side, the numbers at the ends), or how
/// well a line is covered (theirs below 0: 0 to 100, red to green).
unsafe fn draw_bar(x1: i32, y: i32, x2: i32, h: i32, (label, ours, theirs): &(Vec<u8>, f64, f64)) {
    let lw = (x2 - x1) * 34 / 100;
    text_at(x1, y, y + h, 2, LIGHT, &clip_text(2, label, lw - 8), 0);
    let (bx1, bx2, by1, by2) = (x1 + lw, x2, y + h / 4, y + h * 3 / 4);
    fill(bx1, by1, bx2, by2, [0x2a, 0x2e, 0x36]);
    let num = |v: f64| to_latin1(&if v.fract().abs() < 0.05 { format!("{v:.0}") } else { format!("{v:.1}") });
    if *theirs >= 0.0 {
        let total = (ours.max(0.0) + theirs.max(0.0)).max(1.0);
        let split = bx1 + ((bx2 - bx1) as f64 * ours.max(0.0) / total) as i32;
        fill(bx1, by1, split, by2, GOLD);
        fill(split, by1, bx2, by2, [0x6a, 0x72, 0x7e]);
        text_at(bx1 + 6, by1, by2, 1, [0x10, 0x12, 0x14], &num(*ours), 0);
        text_at(bx2 - 6, by1, by2, 1, WHITE, &num(*theirs), 2);
    } else {
        let v = ours.clamp(0.0, 100.0);
        let colour = if v < 40.0 { [0xe0, 0x50, 0x48] } else if v < 70.0 { GOLD } else { [0x4c, 0xc0, 0x7a] };
        fill(bx1, by1, bx1 + ((bx2 - bx1) as f64 * v / 100.0) as i32, by2, colour);
        text_at(bx2 - 6, by1, by2, 1, WHITE, &num(v), 2);
    }
}

/// A player the coach singles out: a mark in the colour of his verdict, the crest, the name and
/// stars, the verdict, his note under them.
unsafe fn draw_card(x1: i32, y: i32, x2: i32, line: i32, c: &Card) {
    let h = line * 2 + 4;
    let (colour, word): ([u8; 3], &[u8]) = match c.verdict.as_str() {
        "danger" => ([0xe0, 0x50, 0x48], b"DANGER"),
        "poor" => ([0xe0, 0x50, 0x48], b"POOR"),
        "sell" => ([0xe0, 0x50, 0x48], b"SELL"),
        "good" => ([0x4c, 0xc0, 0x7a], b"GOOD"),
        "develop" => ([0x4c, 0xc0, 0x7a], b"DEVELOP"),
        "key" => ([0x4c, 0xc0, 0x7a], b"KEY MAN"),
        "buy" => ([0x5a, 0x9c, 0xe8], b"BUY"),
        _ => (GOLD, b"WEAK SPOT"),
    };
    fill(x1, y, x2, y + h, [0x22, 0x26, 0x2c]);
    fill(x1, y, x1 + 4, y + h, colour);
    let size = line * 3 / 2;
    let mut x = x1 + 14;
    if !c.club.is_empty() && crest(&c.club, x, y + (h - size) / 2, size) {
        x += size + 12;
    }
    let ww = text_width(1, word);
    text_at(x2 - 10, y + 2, y + line, 1, colour, word, 2);
    let name = clip_text(3, &c.name, x2 - 30 - ww - x);
    text_at(x, y + 2, y + line, 3, WHITE, &name, 0);
    if c.stars > 0.0 {
        let star = line * 55 / 100;
        let sx = x + text_width(3, &name) + 12;
        if sx + 5 * star + 16 < x2 - 20 - ww {
            stars(sx, y + 2 + (line - star) / 2, star, (c.stars * 2.0).round() as i32);
        }
    }
    text_at(x, y + line, y + h, 2, GREY, &clip_text(2, &c.note, x2 - 10 - x), 0);
}

const TASKS: [&str; 3] = [
    "Brief me for our next match: how the opponent will play and who to stop, their weak spot and how to hurt it, the XI and shape you would pick, the team instructions to set, and individual instructions for two or three players. \
     Fill formation and xi with that eleven; players with two or three of their danger men (verdict danger, their club, stars from the data) and their weak spot (verdict weakness); bars empty; score empty.",
    "Analyse our last match from the game data: why the result went the way it did, who stood out for good or bad, and what to change for the next match. If there is no last match, say so in one sentence. \
     Fill score with the two sides as the data names them and their goals; players with our three or four who stood out (verdict good or poor, note with their match rating); bars with two to four match stats (ours, theirs); formation and xi empty.",
    "Write an expanded team report: the best XI and system for this squad, the depth at each position and where we are thin, who is in form and who is not, who to sell or loan out, which positions to strengthen and the profile of player to look for, and which young players to develop. \
     Fill formation and xi with the best eleven; bars with Goalkeeper, Defence, Midfield and Attack, ours = how well covered from 0 to 100, theirs = -1; players with whom to sell (verdict sell), what to buy (verdict buy: name = the profile, e.g. a quick DR, club empty, stars 0) and whom to develop (verdict develop); score empty.",
];

/// What every answer holds (output_config.format: the API keeps to it): the coach's words and
/// what is drawn with them.
const SCHEMA: &str = r#"{"type":"object","properties":{"text":{"type":"string"},"formation":{"type":"string"},"xi":{"type":"array","items":{"type":"object","properties":{"name":{"type":"string"},"slot":{"type":"string","enum":["GK","SW","DL","DC","DR","WBL","WBR","DMC","ML","MC","MR","AML","AMC","AMR","FC"]}},"required":["name","slot"],"additionalProperties":false}},"players":{"type":"array","items":{"type":"object","properties":{"name":{"type":"string"},"club":{"type":"string"},"verdict":{"type":"string","enum":["danger","weakness","key","good","poor","sell","buy","develop"]},"stars":{"type":"number"},"note":{"type":"string"}},"required":["name","club","verdict","stars","note"],"additionalProperties":false}},"bars":{"type":"array","items":{"type":"object","properties":{"label":{"type":"string"},"ours":{"type":"number"},"theirs":{"type":"number"}},"required":["label","ours","theirs"],"additionalProperties":false}},"score":{"type":"object","properties":{"home":{"type":"string"},"away":{"type":"string"},"home_goals":{"type":"integer"},"away_goals":{"type":"integer"}},"required":["home","away","home_goals","away_goals"],"additionalProperties":false}},"required":["text","formation","xi","players","bars","score"],"additionalProperties":false}"#;

/// What is drawn with an answer: the coach's eleven on a pitch, player cards, bars, a score.
#[derive(Default, Clone)]
struct Visual {
    formation: Vec<u8>,
    xi: Vec<(Vec<u8>, Vec<u8>)>,
    players: Vec<Card>,
    bars: Vec<(Vec<u8>, f64, f64)>,
    score: Option<(Vec<u8>, Vec<u8>, i64, i64)>,
}

#[derive(Clone)]
struct Card {
    name: Vec<u8>,
    club: Vec<u8>,
    verdict: String,
    stars: f64,
    note: Vec<u8>,
}

impl Visual {
    fn is_empty(&self) -> bool {
        self.xi.is_empty() && self.players.is_empty() && self.bars.is_empty() && self.score.is_none()
    }
}

/// An answer in the schema: the coach's words, and what goes with them. Not JSON (a model
/// without structured output): all of it is words.
fn read_answer(reply: &str) -> (String, Visual) {
    let Some(j) = parse_json(reply.trim()).filter(|j| matches!(j, Json::Obj(_))) else { return (reply.to_string(), Visual::default()) };
    let text = |v: &Json| to_latin1(v.str().trim());
    let mut v = Visual { formation: text(j.get("formation")), ..Default::default() };
    let xi: Vec<(Vec<u8>, Vec<u8>)> = j.get("xi").arr().iter().map(|p| (text(p.get("name")), text(p.get("slot")))).filter(|p| !p.0.is_empty()).collect();
    // (an eleven with its keeper, or none: a pitch with three men says nothing)
    if (7..=11).contains(&xi.len()) && xi.iter().filter(|p| p.1 == b"GK").count() == 1 {
        v.xi = xi;
    }
    v.players = j.get("players").arr().iter().take(6).map(|p| Card { name: text(p.get("name")), club: text(p.get("club")), verdict: p.get("verdict").str().to_string(), stars: p.get("stars").num().clamp(0.0, 5.0), note: game_words(p.get("note").str()).into_iter().filter(|&c| c != b'*').collect() }).filter(|c| !c.name.is_empty()).collect();
    v.bars = j.get("bars").arr().iter().take(6).map(|b| (text(b.get("label")), b.get("ours").num(), b.get("theirs").num())).filter(|b| !b.0.is_empty()).collect();
    let s = j.get("score");
    if !s.get("home").str().is_empty() && !s.get("away").str().is_empty() {
        v.score = Some((text(s.get("home")), text(s.get("away")), s.get("home_goals").num() as i64, s.get("away_goals").num() as i64));
    }
    (j.get("text").str().to_string(), v)
}

/// Claude's text in the game's words: Latin-1, *..* for names, " | " between paragraphs.
fn game_words(text: &str) -> Vec<u8> {
    let lines: Vec<String> = text
        .replace("**", "*")
        .lines()
        .map(|l| l.trim().trim_start_matches('#').trim().replace("\u{2022} ", "- "))
        .filter(|l| !l.is_empty())
        .collect();
    let plain: String = lines
        .join(" | ")
        .chars()
        .map(|c| match c {
            '\u{2018}' | '\u{2019}' => "'".to_string(),
            '\u{201c}' | '\u{201d}' => "\"".to_string(),
            '\u{2013}' | '\u{2014}' => "-".to_string(),
            '\u{2026}' => "...".to_string(),
            c if (c as u32) < 0x100 => c.to_string(),
            _ => String::new(),
        })
        .collect();
    to_latin1(&plain)
}

/// A JSON string.
fn json_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn request_json(model: &str, system: &str, messages: &[(&str, String)]) -> String {
    let messages: Vec<String> = messages.iter().map(|(role, text)| format!("{{\"role\":\"{role}\",\"content\":{}}}", json_string(text))).collect();
    // (low effort: little thinking before the answer, so it comes in seconds; the default is
    // medium. The format: the answer as JSON in SCHEMA)
    format!(
        "{{\"model\":{},\"max_tokens\":8000,\"output_config\":{{\"effort\":\"low\",\"format\":{{\"type\":\"json_schema\",\"schema\":{SCHEMA}}}}},\"system\":{},\"messages\":[{}]}}",
        json_string(model),
        json_string(system),
        messages.join(",")
    )
}

/// A JSON string from its opening quote: the text and the index after its closing quote.
fn parse_string(s: &str, start: usize) -> (String, usize) {
    let mut out = String::new();
    let mut it = s[start + 1..].char_indices();
    while let Some((k, c)) = it.next() {
        match c {
            '"' => return (out, start + 2 + k),
            '\\' => match it.next().map(|x| x.1) {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('r') => out.push('\r'),
                Some('b') => out.push('\u{8}'),
                Some('f') => out.push('\u{c}'),
                Some('u') => {
                    let hex: String = (0..4).filter_map(|_| it.next().map(|x| x.1)).collect();
                    let mut code = u32::from_str_radix(&hex, 16).unwrap_or(0xfffd);
                    if (0xd800..0xdc00).contains(&code) {
                        // a surrogate pair: the low half follows as \uXXXX
                        let low: String = (0..6).filter_map(|_| it.next().map(|x| x.1)).collect();
                        let low = low.get(2..).and_then(|h| u32::from_str_radix(h, 16).ok()).unwrap_or(0xdc00);
                        code = 0x10000 + ((code - 0xd800) << 10) + (low.wrapping_sub(0xdc00) & 0x3ff);
                    }
                    out.push(char::from_u32(code).unwrap_or('?'));
                }
                Some(c) => out.push(c),
                None => {}
            },
            c => out.push(c),
        }
    }
    (out, s.len())
}

/// The string values of every `name` key in a JSON text, in order.
fn values_of(json: &str, name: &str) -> Vec<String> {
    let b = json.as_bytes();
    let (mut out, mut i, mut key) = (Vec::new(), 0, None::<String>);
    while i < b.len() {
        if b[i] == b'"' {
            let (s, end) = parse_string(json, i);
            i = end;
            let mut j = i;
            while j < b.len() && b[j].is_ascii_whitespace() {
                j += 1;
            }
            if j < b.len() && b[j] == b':' {
                (key, i) = (Some(s), j + 1);
                continue;
            }
            if key.as_deref() == Some(name) {
                out.push(s);
            }
            key = None;
        } else {
            if !b[i].is_ascii_whitespace() {
                key = None;
            }
            i += 1;
        }
    }
    out
}

/// A JSON value (an answer in SCHEMA).
#[derive(Debug, Clone, PartialEq)]
enum Json {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

impl Json {
    fn get(&self, key: &str) -> &Json {
        static NULL: Json = Json::Null;
        match self {
            Json::Obj(v) => v.iter().find(|e| e.0 == key).map_or(&NULL, |e| &e.1),
            _ => &NULL,
        }
    }
    fn str(&self) -> &str {
        if let Json::Str(s) = self { s } else { "" }
    }
    fn num(&self) -> f64 {
        if let Json::Num(n) = self { *n } else { 0.0 }
    }
    fn arr(&self) -> &[Json] {
        if let Json::Arr(v) = self { v } else { &[] }
    }
}

fn parse_json(s: &str) -> Option<Json> {
    let mut i = 0;
    let v = json_value(s, &mut i)?;
    skip_space(s, &mut i);
    (i == s.len()).then_some(v)
}

fn skip_space(s: &str, i: &mut usize) {
    while s.as_bytes().get(*i).is_some_and(u8::is_ascii_whitespace) {
        *i += 1;
    }
}

fn json_value(s: &str, i: &mut usize) -> Option<Json> {
    let b = s.as_bytes();
    skip_space(s, i);
    match *b.get(*i)? {
        b'"' => {
            let (t, end) = parse_string(s, *i);
            *i = end;
            Some(Json::Str(t))
        }
        open @ (b'{' | b'[') => {
            let close = if open == b'{' { b'}' } else { b']' };
            *i += 1;
            let (mut obj, mut arr) = (Vec::new(), Vec::new());
            skip_space(s, i);
            if b.get(*i) == Some(&close) {
                *i += 1;
            } else {
                loop {
                    if open == b'{' {
                        skip_space(s, i);
                        if b.get(*i) != Some(&b'"') {
                            return None;
                        }
                        let (k, end) = parse_string(s, *i);
                        *i = end;
                        skip_space(s, i);
                        if b.get(*i) != Some(&b':') {
                            return None;
                        }
                        *i += 1;
                        obj.push((k, json_value(s, i)?));
                    } else {
                        arr.push(json_value(s, i)?);
                    }
                    skip_space(s, i);
                    match *b.get(*i)? {
                        b',' => *i += 1,
                        c if c == close => {
                            *i += 1;
                            break;
                        }
                        _ => return None,
                    }
                }
            }
            Some(if open == b'{' { Json::Obj(obj) } else { Json::Arr(arr) })
        }
        _ => {
            for (word, v) in [("true", Json::Bool(true)), ("false", Json::Bool(false)), ("null", Json::Null)] {
                if s[*i..].starts_with(word) {
                    *i += word.len();
                    return Some(v);
                }
            }
            let start = *i;
            while b.get(*i).is_some_and(|c| b"+-0123456789.eE".contains(c)) {
                *i += 1;
            }
            s[start..*i].parse().ok().map(Json::Num)
        }
    }
}

/// The text blocks of a Messages API answer.
fn answer_of(json: &str) -> Result<String, String> {
    let stop = values_of(json, "stop_reason");
    if stop.first().map(String::as_str) == Some("refusal") {
        return Err("the request was declined".to_string());
    }
    let text = values_of(json, "text").join("\n\n");
    if text.trim().is_empty() {
        return Err("an empty answer".to_string());
    }
    Ok(if stop.first().map(String::as_str) == Some("max_tokens") { text + "\n\n(cut short)" } else { text })
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// POST /v1/messages; the body of a 200 answer, else the API's message.
fn post(key: &str, body: &str) -> Result<String, String> {
    let null = std::ptr::null();
    unsafe {
        let agent = wide("cm0102");
        // (automatic proxy, Windows 8.1 and up; else the default)
        let mut session = WinHttpOpen(agent.as_ptr(), 4, null, null, 0);
        if session == 0 {
            session = WinHttpOpen(agent.as_ptr(), 0, null, null, 0);
        }
        if session == 0 {
            return Err("no internet access (WinHTTP)".to_string());
        }
        WinHttpSetTimeouts(session, 15_000, 15_000, 30_000, 180_000);
        let connect = WinHttpConnect(session, wide("api.anthropic.com").as_ptr(), 443, 0);
        let request = if connect != 0 { WinHttpOpenRequest(connect, wide("POST").as_ptr(), wide("/v1/messages").as_ptr(), null, null, std::ptr::null(), 0x0080_0000) } else { 0 };
        let headers = wide(&format!("content-type: application/json\r\nx-api-key: {key}\r\nanthropic-version: 2026-10-21\r\n"));
        let mut result = Err("could not reach api.anthropic.com".to_string());
        if request != 0
            && WinHttpSendRequest(request, headers.as_ptr(), (headers.len() - 1) as u32, body.as_ptr(), body.len() as u32, body.len() as u32, 0) != 0
            && WinHttpReceiveResponse(request, 0) != 0
        {
            let (mut status, mut size) = (0u32, 4u32);
            // WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER
            WinHttpQueryHeaders(request, 19 | 0x2000_0000, null, &mut status as *mut u32 as *mut u8, &mut size, std::ptr::null_mut());
            let mut data = Vec::new();
            let mut buf = [0u8; 8192];
            loop {
                let mut read = 0u32;
                if WinHttpReadData(request, buf.as_mut_ptr(), buf.len() as u32, &mut read) == 0 || read == 0 {
                    break;
                }
                data.extend_from_slice(&buf[..read as usize]);
            }
            let text = String::from_utf8_lossy(&data).into_owned();
            result = if status == 200 {
                Ok(text)
            } else {
                Err(format!("error {status}: {}", values_of(&text, "message").into_iter().next().unwrap_or_else(|| text.chars().take(160).collect())))
            };
        }
        for h in [request, connect, session] {
            if h != 0 {
                WinHttpCloseHandle(h);
            }
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_round_trip() {
        let s = "a \"quote\" \\ back\nline\ttab \u{e9}\u{1}";
        let json = format!("{{\"text\":{}}}", json_string(s));
        assert_eq!(values_of(&json, "text"), vec![s.to_string()]);
    }

    #[test]
    fn a_page_reads_back() {
        let v = Visual {
            formation: b"4-4-2".to_vec(),
            xi: vec![(b"Kok".to_vec(), b"GK".to_vec())],
            players: vec![Card { name: b"Bos".to_vec(), club: b"Ajax".to_vec(), verdict: "danger".into(), stars: 3.5, note: b"quick\tand strong".to_vec() }],
            bars: vec![(b"Shots".to_vec(), 12.0, -1.0)],
            score: Some((b"VVV".to_vec(), b"Ajax".to_vec(), 2, 1)),
        };
        let back = Visual::of_lines(&format!("B\t0\t0\t0\twords{}", v.lines()));
        assert_eq!((&back.formation, &back.xi, &back.bars, &back.score), (&v.formation, &v.xi, &v.bars, &v.score));
        assert_eq!((back.players[0].stars, back.players[0].note.as_slice()), (3.5, &b"quick and strong"[..]));
    }

    #[test]
    fn answer_text_blocks() {
        let json = r#"{"content":[{"type":"thinking","thinking":"","signature":"x"},{"type":"text","text":"Play *Kok* 😀","cited_text":"no"}],"stop_reason":"end_turn"}"#;
        assert_eq!(answer_of(json), Ok("Play *Kok* \u{1f600}".to_string()));
        assert!(answer_of(r#"{"content":[],"stop_reason":"refusal"}"#).is_err());
        assert_eq!(values_of(r#"{"error":{"type":"x","message":"invalid x-api-key"}}"#, "message"), vec!["invalid x-api-key".to_string()]);
    }

    /// The real path to the API (WinHTTP, TLS, headers, the error read back), with a key that is
    /// not one: `cargo test --release --target i686-pc-windows-msvc coach -- --ignored`.
    #[test]
    #[ignore]
    fn api_answers_a_bad_key() {
        let body = request_json("claude-haiku-5-5", "Say hi.", &[("user", "Hi".to_string())]);
        let e = post("sk-ant-not-a-key", &body).unwrap_err();
        assert!(e.starts_with("error 401"), "{e}");
    }

    #[test]
    fn answers_with_visuals() {
        let eleven: Vec<String> = ["GK", "DL", "DC", "DC", "DR", "ML", "MC", "MC", "MR", "FC", "FC"].iter().enumerate().map(|(k, s)| format!(r#"{{"name":"P{k}","slot":"{s}"}}"#)).collect();
        let reply = format!(
            r#"{{"text":"Start *Kok*.","formation":"4-4-2","xi":[{}],"players":[{{"name":"Bos","club":"Ajax","verdict":"danger","stars":3.5,"note":"quick"}}],"bars":[{{"label":"Shots","ours":12,"theirs":5}}],"score":{{"home":"VVV","away":"Ajax","home_goals":2,"away_goals":-1}}}}"#,
            eleven.join(",")
        );
        let (text, v) = read_answer(&reply);
        assert_eq!(text, "Start *Kok*.");
        assert_eq!((v.formation.as_slice(), v.xi.len(), v.xi[0].1.as_slice()), (&b"4-4-2"[..], 11, &b"GK"[..]));
        assert_eq!((v.players[0].verdict.as_str(), v.players[0].stars), ("danger", 3.5));
        assert_eq!(v.bars, vec![(b"Shots".to_vec(), 12.0, 5.0)]);
        assert_eq!(v.score, Some((b"VVV".to_vec(), b"Ajax".to_vec(), 2, -1)));
        // (no keeper: no pitch; not JSON at all: all of it words)
        let (_, v) = read_answer(r#"{"text":"x","formation":"","xi":[{"name":"A","slot":"DC"}],"players":[],"bars":[],"score":{"home":"","away":"","home_goals":0,"away_goals":0}}"#);
        assert!(v.is_empty());
        assert_eq!(read_answer("Just words.").0, "Just words.");
        assert_eq!(parse_json(r#"[1, true, null, "a\"b", {}]"#), Some(Json::Arr(vec![Json::Num(1.0), Json::Bool(true), Json::Null, Json::Str("a\"b".into()), Json::Obj(vec![])])));
        assert_eq!(parse_json("{\"a\":1,}"), None);
    }

    #[test]
    fn request_is_json_with_the_format() {
        let body = request_json("claude-haiku-5-5", "a \"system\"", &[("user", "Hi\n".to_string())]);
        let j = parse_json(&body).expect("valid JSON");
        let format = j.get("output_config").get("format");
        assert_eq!((format.get("type").str(), format.get("schema").get("type").str()), ("json_schema", "object"));
        assert_eq!(j.get("output_config").get("effort").str(), "low");
        assert_eq!(j.get("messages").arr()[0].get("content").str(), "Hi\n");
        assert_eq!(format.get("schema").get("required").arr().len(), 6);
    }

    #[test]
    fn days_in_words() {
        assert_eq!(day_text(2025 * 366 + 315), "12 Nov 2025");
        assert_eq!(day_text(2024 * 366 + 59), "29 Feb 2024");
    }

    #[test]
    fn words_for_the_game() {
        assert_eq!(game_words("## Plan\n**Kok** \u{2014} start him\u{2019}s\n\n- press high \u{2026}"), b"Plan | *Kok* - start him's | - press high ...".to_vec());
    }
}
