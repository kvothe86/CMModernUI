use super::*;
use std::ffi::CString;

// Three saved line-ups a club (option `SavedLineups`): buttons right in the title's band of the manager's squad screen.
// Loading puts the players back; who cannot play, or starts tired, is replaced by the assistant's choice, who also fills
// the empty places on the bench. They stand in `cmui_lineups_<game>.txt` in the game's folder (until its first line-up is
// saved, the `cmui_lineups.txt` of the Modern UI patch, one for all games, is read): club, line-up (0 to 2), shape and twenty staff ids (-1 empty), with tabs between them.

const ALL_GAMES: &str = "cmui_lineups.txt";
const LOW_CONDITION: i32 = 75;
/// The values of the buttons, with the action id of the assistant's menu: plus the line-up's number.
const LOAD: u32 = 20;
const SAVE: u32 = 30;
const FILL_SUBS: u32 = 40;
const CLEAR: u32 = 50;

/// The line-up loaded last: club, number and how many stand-ins were put in.
static LOADED: std::sync::Mutex<Option<(i32, u32, usize)>> = std::sync::Mutex::new(None);

fn loaded(club: i32) -> Option<(u32, usize)> {
    LOADED.lock().ok().and_then(|l| *l).filter(|l| l.0 == club).map(|l| (l.1, l.2))
}

fn set_loaded(line_up: Option<(i32, u32, usize)>) {
    if let Ok(mut l) = LOADED.lock() {
        *l = line_up;
    }
}

#[derive(Clone, PartialEq, Debug)]
struct Saved { club: i32, number: u32, shape: String, players: [i32; 20] }

fn parse(line: &str) -> Option<Saved> {
    let f: Vec<&str> = line.trim_end().split('\t').collect();
    let [club, number, shape, players] = f[..] else { return None };
    let mut ids = [-1; 20];
    for (id, text) in ids.iter_mut().zip(players.split(',')) {
        *id = text.parse().unwrap_or(-1);
    }
    Some(Saved { club: club.parse().ok()?, number: number.parse().ok().filter(|n| *n < 3)?, shape: shape.into(), players: ids })
}

fn line(s: &Saved) -> String {
    format!("{}\t{}\t{}\t{}", s.club, s.number, s.shape, s.players.map(|id| id.to_string()).join(","))
}

unsafe fn file() -> String {
    side_files::file("cmui_lineups").unwrap_or_else(|| ALL_GAMES.into())
}

/// All line-ups in the file, None when it cannot be read. Only the host of a network game draws the squad screen, so it
/// is read there only.
unsafe fn saved() -> Option<Vec<Saved>> {
    let text = side_files::read_or(&file(), ALL_GAMES)?;
    Some(String::from_utf8_lossy(&text).lines().filter_map(parse).collect())
}

/// The buttons in the band from `top`.
pub(crate) unsafe fn lineup_buttons(t: &SquadTab, top: i32) {
    // (loose widgets: the band is one too, and an area would be drawn before it)
    // where a column stands: a line-up's load button, then its Save
    let across = |column: i32| {
        let left = 0x204 + column / 2 * 0x46 + column % 2 * 0x2b;
        [left, left + if column % 2 == 0 { 0x29 } else { 0x19 }]
    };
    let button = |column: i32, y: [i32; 2], label: &str, gold: bool, value: u32| {
        let label = CString::new(label).unwrap_or_default();
        let [left, right] = across(column).map(|x| x as u32);
        let [y1, y2] = y.map(|y| (top + y) as u32);
        let colour = if gold { text_word(GOLD) } else { squad_colour(0xae3184) as u32 };
        tel26_add_button([left, y1, right, y2, 0x30, squad_colour(0xae317e) as u32, 0xc, 1, colour, label.as_ptr() as u32, ASSISTANT_ACTION as u32, value]);
    };
    let (own, id) = (saved().unwrap_or_default(), read_i32(t.club));
    for k in 0..3 {
        let saved_one = own.iter().find(|s| s.club == id && s.number == k);
        let mark = loaded(id).filter(|l| l.0 == k && saved_one.is_some());
        let name = saved_one.map_or(format!("XI {}", k + 1), |s| s.shape.clone());
        let column = k as i32 * 2;
        button(column, [8, 0x1b], &name, mark.is_some(), LOAD + k);
        button(column + 1, [8, 0x1b], if asked_to_save(k) { "Sure?" } else { "Save" }, false, SAVE + k);
        if saved_one.is_some() {
            button(column + 1, [0x1c, 0x27], "x", false, CLEAR + k);
        }
        if let Some((_, changed @ 1..)) = mark {
            let [left, right] = across(column);
            picture_at([left, top + 0x1c, right, top + 0x27], &format!("rich:*{changed} changed*"));
        }
    }
    button(6, [8, 0x1b], "Fill Subs", false, FILL_SUBS);
}

/// Carries out a click on one of the buttons; `ask` is where the question "Sure?" stands (3 none). Returns the note.
pub(crate) unsafe fn lineup_click(side: &Side, value: u32, ask: &mut u32) -> Option<Vec<String>> {
    let asked = core::mem::replace(ask, 3);
    let club = read_i32(side.club);
    let labels = tactic_labels()?;
    let now = side.selection();
    match value {
        FILL_SUBS => {
            set_loaded(None);
            Some(side.pick(Pick::Best, now, true).1)
        }
        CLEAR..=52 => {
            let number = value - CLEAR;
            let Some(mut all) = saved() else { return Some(vec!["The line-ups could not be saved.".into()]) };
            all.retain(|s| s.club != club || s.number != number);
            if !side_files::write(&file(), all.iter().map(line).collect::<Vec<_>>().join("\r\n") + "\r\n") {
                return Some(vec!["The line-ups could not be saved.".into()]);
            }
            if loaded(club).is_some_and(|l| l.0 == number) {
                set_loaded(None);
            }
            Some(vec![format!("XI {} cleared.", number + 1)])
        }
        SAVE..=32 => {
            let number = value - SAVE;
            let Some(mut all) = saved() else { return Some(vec!["The line-ups could not be saved.".into()]) };
            let full = all.iter().any(|s| s.club == club && s.number == number);
            if full && asked != number {
                *ask = number;
                return Some(vec![format!("XI {} holds a line-up.", number + 1), "Click again to save over it.".into()]);
            }
            all.retain(|s| s.club != club || s.number != number);
            // (an empty team saved clears the place)
            let empty = now.iter().all(|s| *s == 0);
            if !empty {
                all.push(Saved { club, number, shape: shape(&labels), players: now.map(|s| if s != 0 { unsafe { read_i32(s) } } else { -1 }) });
            }
            let done = side_files::write(&file(), all.iter().map(line).collect::<Vec<_>>().join("\r\n") + "\r\n");
            // (the team in the loaded place is now the one picked: no stand-ins)
            if done && loaded(club).is_some_and(|l| l.0 == number) {
                set_loaded(Some((club, number, 0)));
            }
            Some(vec![if !done { "The line-ups could not be saved.".into() } else if empty { format!("XI {} cleared.", number + 1) } else { format!("Line-up saved as XI {}.", number + 1) }])
        }
        LOAD..=22 => {
            let number = value - LOAD;
            let Some(all) = saved() else { return Some(vec!["The line-ups could not be read.".into()]) };
            let Some(s) = all.into_iter().find(|s| s.club == club && s.number == number) else {
                return Some(vec![format!("XI {} is empty.", number + 1), "Pick a team and click Save next to it.".into()]);
            };
            let squad = squad_players(side.club);
            let fixed: [usize; 20] = core::array::from_fn(|k| {
                squad.iter().copied().find(|&p| unsafe {
                    read_i32(p) == s.players[k] && side.available(p) && (k >= 11 || exe::injury_get_condition(read_usize(G_INJURY), p, 1) as i32 >= LOW_CONDITION)
                }).unwrap_or(0)
            });
            let (put_in, mut note) = side.pick(Pick::Best, fixed, true);
            set_loaded(Some((club, number, put_in.len())));
            if s.shape != shape(&labels) {
                note.push(format!("Saved for {}, the tactic is {}.", s.shape, shape(&labels)));
            }
            Some(note)
        }
        _ => None,
    }
}

#[test]
fn a_line_up_survives_the_file() {
    let s = Saved { club: 1150, number: 2, shape: "4-1-4-1".into(), players: core::array::from_fn(|k| k as i32 * 7 - 1) };
    assert_eq!(parse(&line(&s)), Some(s));
    assert_eq!(parse("12\t5\t4-4-2\t1,2"), None);
    assert_eq!(parse("12\t1\t4-4-2\t1,2").unwrap().players[1..3], [2, -1]);
}
