// News of our own in the managers' inboxes: the staff's monthly reports and Pete Cheesecorner's column (option
// `MonthlyNews`), birthdays and club milestones (`Milestones`), the supporters' letters (`Fans`). An item is the game's
// message of one manager to another (type 0x1388) with two marks; its words are in a file per game next to the exe, so a
// story reads the same each time. The marks and the files are those of the Modern UI for the original game: the items in a
// save from there stay readable, whatever the options say. "Full Report" opens a page as a screen of the game's own; it
// goes to a network client as the dashboard does (`send_page`). Files: diary.rs what is kept by month and the daily round,
// staff.rs, cheesecorner.rs, milestones.rs, fans.rs who writes, reports.rs and paper.rs the pages.
#![allow(static_mut_refs)]

use super::canvas::*;
use super::cmui::*;
use super::dashboard::age_of;
use super::{best_column_score, challenge, club_history_action, comp_click_menubar, drawing_of_text, exe, fixed_error, get_screen_param, half_stars, news_link, news_set, pack_pixel, picture_at,
    read_u32, save_image, set_screen_param, side_files, squad_players, tel26_add_button, tel26_back_next, to_latin1, Judge, G_NEWS, G_SCREEN_MANAGER, SCREEN_PIXEL_FORMAT};
use crate::options::{on, Opt};
use core::cell::RefCell;
use std::ffi::CString;

mod cheesecorner;
mod diary;
mod fans;
mod milestones;
mod paper;
mod reports;
mod season;
mod staff;

pub(crate) use diary::{balances, growth, month_of, ready, save_now, tick};
pub(crate) use reports::{column, seed_of, Col};
pub(crate) use fans::mood_text;

/// Another game: each part reads its file again when it is asked.
pub(crate) unsafe fn forget() {
    diary::forget();
    staff::forget();
    cheesecorner::forget();
    milestones::forget();
    fans::forget();
    season::forget();
}

const MESSAGE: i32 = 0x1388; // the type of a message of one manager to another
const MARK: u32 = 0x5341_414b;
const AREA: [u8; 3] = [0x1a, 0x1c, 0x20];
const GOLD: [u8; 3] = [0xe0, 0xb8, 0x50];
const LIGHT: [u8; 3] = [0xd8, 0xdc, 0xe2];
const GREY: [u8; 3] = [0x9a, 0xa0, 0xa8];
const PROFILE: u32 = 0x7d7;
const CLUB_SCREEN: u32 = 0x7d5;
const DATA: &str = "ownx:";
const PAGE: &str = "ownp:";

unsafe fn plays_for(staff: usize, club: usize) -> bool {
    rd::<usize>(staff + 0x39) == club || rd::<usize>(staff + 0x24) == club
}

/// A player record's ability and potential.
unsafe fn ca_pa(player: usize) -> Option<(i32, i32)> {
    if player == 0 {
        return None;
    }
    let (ca, pa) = (rd::<i16>(player + 5), rd::<i16>(player + 7));
    (1..=200).contains(&ca).then(|| (ca as i32, (pa as i32).clamp(ca as i32, 200)))
}

/// A player's 31 attributes as the game shows them.
unsafe fn attributes(staff: usize) -> [u8; 31] {
    const PLAYER_ATTRIBUTE: usize = 0x543540; // cdecl(Staff*, Player*, attribute from 1)
    let player = rd::<usize>(staff + 0x61);
    core::array::from_fn(|i| game::<extern "C" fn(usize, usize, i32) -> u32>(PLAYER_ATTRIBUTE)(staff, player, i as i32 + 1) as u8)
}

/// A slot of a news item of ours.
unsafe fn slot(item: usize, k: usize) -> u32 {
    rd::<u32>(item + 5 + 4 * k)
}

/// The number of an item's story in the file of the writer with this second mark.
unsafe fn story_of(item: usize, writer: u32) -> Option<u32> {
    (item != 0 && rd::<i32>(item) == MESSAGE && slot(item, 2) == MARK && slot(item, 20) == writer).then(|| slot(item, 21))
}

/// Whether a news item is ours.
pub(crate) unsafe fn is_own(item: usize) -> bool {
    story_of(item, staff::MARK2).or(story_of(item, cheesecorner::MARK2)).is_some()
}

/// The number of a new story, `highest` the last one in the file. It counts on from the date, so that a save that came
/// without its file (the stories start again) does not show new stories under its old headlines.
unsafe fn next_story(highest: Option<u32>) -> u32 {
    let day = (rd::<i16>(TODAY + 2) as i32 * 366 + rd::<i16>(TODAY) as i32).max(0) as u32;
    (highest.unwrap_or(0) + 1).max(day * 100)
}

/// Sends an item of ours to the manager `staff` of `club`: its writer, its headline for a game without us, its story's number.
unsafe fn send_item(staff: usize, club: usize, writer: u32, head: &str, n: u32) {
    let mut item = [0u8; 0xe0];
    let it = item.as_mut_ptr() as usize;
    exe::new_newsitem(it, MESSAGE as u32, 1);
    for (k, v) in [(0, rd::<i32>(staff) as u32), (1, 1), (2, MARK), (20, writer), (21, n)] {
        ((it + 5 + 4 * k) as *mut u32).write_unaligned(v);
    }
    let short = to_latin1(head);
    core::ptr::copy_nonoverlapping(short.as_ptr(), (it + 5 + 12) as *mut u8, short.len().min(67));
    exe::news_send_to_club_manager(rd::<usize>(G_NEWS), it, club);
}

/// Writes the headline (`body` 0) or the story of an item of ours into the Text `out`, the people it names as links.
pub(crate) unsafe fn write(item: usize, out: usize, body: u32) -> u32 {
    let (text, links) = match story_of(item, cheesecorner::MARK2) {
        Some(n) => cheesecorner::text(n, body != 0),
        None => staff::text(item, body != 0),
    };
    let text = CString::new(to_latin1(&text)).unwrap_or_default();
    news_set(out, text.as_ptr() as usize);
    if body != 0 {
        for (name, id) in links {
            if (0..rd::<i32>(STAFF_COUNT)).contains(&id) {
                let name = CString::new(to_latin1(&name)).unwrap_or_default();
                news_link(out, name.as_ptr() as usize, PROFILE, rd::<usize>(STAFF_TABLE) + id as usize * 0x6e);
            }
        }
    }
    1
}

/// The address of the button's screen when the item has a Full Report.
pub(crate) unsafe fn button(item: usize) -> Option<usize> {
    let has = match story_of(item, cheesecorner::MARK2) {
        Some(n) => cheesecorner::stored(n).is_some(),
        None => staff::page_of(item).is_some(),
    };
    has.then_some(full_report as *const () as usize)
}

/// The portrait of an item of ours as a widget's text ("face:<number>:<shirt>:<trim>", "face:his"); empty for none.
pub(crate) unsafe fn portrait_of(item: usize) -> Vec<u8> {
    if story_of(item, cheesecorner::MARK2).is_some() { b"face:his".to_vec() } else { staff::portrait_text(item).unwrap_or_default().into_bytes() }
}

/// Draws a portrait; false for another text.
pub(crate) unsafe fn portrait(text: &[u8], x: i32, y: i32, size: i32) -> bool {
    let Some(face) = text.strip_prefix(b"face:") else { return false };
    if face == b"his" {
        cheesecorner::photo(x, y, size);
        return true;
    }
    staff::photo(&latin1(face), x, y, size)
}

/// The Full Report button of a story: opens its page, for the manager whose screen it is.
unsafe extern "C" fn full_report(manager: usize, id: u32) {
    let mut item = [0u8; 0xe0];
    let it = item.as_mut_ptr() as usize;
    if exe::news_find_item_by_id(rd::<usize>(G_NEWS), manager, id, it) == 0 {
        return;
    }
    let (page, number) = match story_of(it, cheesecorner::MARK2) {
        Some(n) => (3, n),
        None => (staff::page_of(it).unwrap_or(0) as usize, story_of(it, staff::MARK2).unwrap_or(0)),
    };
    open_page(page, rd::<usize>(manager + 0x39), number);
}

/// Opens the review of a club's season so far.
pub(crate) unsafe fn season_open(club: usize) {
    open_page(4, club, 0);
}

unsafe fn open_page(page: usize, club: usize, number: u32) {
    if club == 0 || exe::screenmanager_open_screen(G_SCREEN_MANAGER, page_draw as usize, page_input as usize, 0, 0usize, 0) == 0 {
        return;
    }
    set_screen_param(0, page);
    set_screen_param(1, club);
    set_screen_param(2, number as usize);
}

unsafe extern "C" fn page_input(widget: u32) -> i32 {
    if save_image::input(widget) {
        return 0;
    }
    comp_click_menubar(widget)
}

thread_local! {
    /// While a page is laid out (nothing drawn), the names that can be clicked and where.
    static HITS: RefCell<Option<Vec<(Rect, Link)>>> = const { RefCell::new(None) };
}

/// Who a name on a page is.
#[derive(Clone, PartialEq, Debug)]
enum Link { Name(String), Person(i32), Club(i32), Close }

fn hit(r: Rect, what: Link) {
    HITS.with_borrow_mut(|h| if let Some(h) = h { h.push((r, what)) });
}

unsafe extern "C" fn page_draw() {
    let (page, club, number) = (get_screen_param(0), get_screen_param(1), get_screen_param(2) as u32);
    exe::background_set_club_picture(club, 0, 0);
    let (text, title) = match page {
        0 => (reports::medical_remote(club), "Physio's Report"),
        1 => (reports::youth_remote(club), "Youth Report"),
        2 => (reports::scouting_remote(club), "Scouting Report"),
        3 => (cheesecorner::stored(number), "The Terrace Times"),
        _ => (if number == 0 { season::now(club) } else { staff::season_page(number) }, "Season Review"),
    };
    // (Save image: not on the paper, nor on an empty page)
    let save = page != 3 && text.is_some();
    let mut text = text.unwrap_or_default();
    // (a network client has neither the day nor the clubs)
    match page {
        3 => {
            let split = if text.contains(cheesecorner::SPLIT) { String::new() } else { cheesecorner::SPLIT.to_string() };
            text += &format!("{split}\nD\t{}", finreport::date_text(rd::<i16>(TODAY) as i32, rd::<i16>(TODAY + 2) as i32));
        }
        4 => text += &format!("\nN\t{}", latin1(&game_text(club + 4, 51))),
        _ => {}
    }
    let (mut fore, mut back) = (0u32, 0u32);
    exe::database_get_club_kit_colours(club, 1, &mut fore, &mut back);
    let title = CString::new([game_text(club + 4, 51), format!(" - {title}").into_bytes()].concat()).unwrap_or_default();
    exe::screenmanager_add_screen_title(G_SCREEN_MANAGER, back, fore, title.as_ptr() as usize);
    exe::menubar_build(4, 0);
    send_page(DATA, &text);
    let place = [0x64, 0x50, 0x316, 0x224];
    picture_at(place, &format!("{PAGE}{page}"));
    HITS.set(Some(Vec::new()));
    let [x1, y1, x2, y2] = on_screen(place);
    laid_out(|| draw_page(page, &text, (x1, y1, x2, y2)));
    for (rect, who) in HITS.take().unwrap_or_default() {
        let person = |id: i32| (0..rd::<i32>(STAFF_COUNT)).contains(&id).then(|| (PROFILE, rd::<usize>(STAFF_TABLE) + id as usize * 0x6e));
        let to = match who {
            Link::Name(name) => staff::people(club).into_iter().find(|p| p.0 == name).and_then(|p| person(p.1)),
            Link::Person(id) => person(id),
            Link::Club(k) => (0..rd::<i32>(CLUB_COUNT)).contains(&k).then(|| (CLUB_SCREEN, rd::<usize>(CLUB_TABLE) + k as usize * CLUB_SIZE)),
            // (the paper's CLOSE: as Back, the game's id -2)
            Link::Close => Some((-2i32 as u32, 0)),
        };
        if let Some((id, value)) = to {
            let [x1, y1, x2, y2] = in_layout(rect).map(|v| v as u32);
            tel26_add_button([x1, y1, x2, y2, 1, 0, 1, 1, 0, c"".as_ptr() as u32, id, value as u32]);
        }
    }
    if save {
        save_image::button(back);
    }
    tel26_back_next();
}

/// Draws widget `item` when it is one of the pages: its text comes from the widgets before it.
pub(crate) unsafe fn own_news_picture(item: usize, text: &[u8], [x1, y1, x2, y2]: [i32; 4]) -> bool {
    if text.starts_with(DATA.as_bytes()) {
        return true;
    }
    let Some(k) = text.strip_prefix(PAGE.as_bytes()).and_then(|k| k.first()).map(|k| k.wrapping_sub(b'0') as usize) else { return false };
    draw_page(k, &sent_page(item, DATA, PAGE), (x1, y1, x2, y2));
    true
}

unsafe fn draw_page(page: usize, text: &str, r: Rect) {
    match page {
        3 => paper::draw(text, r),
        4 => season::draw(text, r),
        _ => reports::draw(page, text, r),
    }
}

/// A text in lines of at most `width` pixels.
unsafe fn wrap(font: u32, text: &str, width: i32) -> Vec<Vec<u8>> {
    super::wrap(text, width, |t| text_width(font, &to_latin1(t))).iter().map(|l| to_latin1(l)).collect()
}

/// A scout's or a coach's view of a player, as the assistant's and the player search's (`player_score.rs`).
mod scout {
    use super::*;

    /// How far off a judge can be, in score points.
    pub(super) unsafe fn margin(judge: usize) -> Option<f64> {
        Judge::new(judge, false).map(|j| (20.0 - j.ability).max(0.0) * 0.7)
    }

    pub(super) unsafe fn seen_by(judge: &Judge, staff: usize) -> Option<f64> {
        let player = rd::<usize>(staff + 0x61);
        if player == 0 {
            return None;
        }
        let score = best_column_score(core::slice::from_raw_parts(player as *const u8, 70), core::slice::from_raw_parts(staff as *const u8, 0x6e), rd::<i16>(player + 5));
        Some(score + fixed_error(judge.id, rd::<i32>(staff), 0) * (20.0 - judge.ability).max(0.0) * 0.7)
    }

    pub(super) unsafe fn seen_score(staff: usize, judge: usize) -> Option<f64> {
        seen_by(&Judge::new(judge, false)?, staff)
    }
}

impl form::Result_ {
    /// 'W', 'D' or 'L'.
    fn letter(&self) -> u8 {
        match self.goals_for.cmp(&self.against) {
            core::cmp::Ordering::Greater => b'W',
            core::cmp::Ordering::Equal => b'D',
            core::cmp::Ordering::Less => b'L',
        }
    }
}
