use super::*;
use std::ffi::CString;

// The assistant manager's team report (option `Assistant`, in his menu on the squad screen): the formation he would play,
// his best eleven and the backup eleven on two pitches, who is missing and what he thinks of it. A screen of the game's
// own, so Back works and a network client gets it from the host. Nothing of it is written to the selection.

const GREY: [i32; 3] = [0x9a, 0xa0, 0xa8];
const LIGHT: [i32; 3] = [0xd8, 0xdc, 0xe2];
const WHITE: [i32; 3] = [0xff, 0xff, 0xff];

/// The formations he knows; the first nine in the order of a manager's preferred formation.
pub(crate) const FORMATIONS: [(&str, [&str; 10]); 11] = [
    ("5-3-2 Sweeper", ["SW", "DC", "DC", "WBL", "WBR", "MC", "MC", "MC", "FC", "FC"]),
    ("5-3-2", ["DC", "DC", "DC", "WBL", "WBR", "MC", "MC", "MC", "FC", "FC"]),
    ("4-4-2", ["DL", "DC", "DC", "DR", "ML", "MC", "MC", "MR", "FC", "FC"]),
    ("4-3-3", ["DL", "DC", "DC", "DR", "DMC", "MC", "MC", "AML", "AMR", "FC"]),
    ("4-2-4", ["DL", "DC", "DC", "DR", "MC", "MC", "AML", "AMR", "FC", "FC"]),
    ("3-5-2", ["DC", "DC", "DC", "DMC", "ML", "MC", "MC", "MR", "FC", "FC"]),
    ("4-1-2-1-2", ["DL", "DC", "DC", "DR", "DMC", "MC", "MC", "AMC", "FC", "FC"]),
    ("4-5-1", ["DL", "DC", "DC", "DR", "DMC", "ML", "MC", "MC", "MR", "FC"]),
    ("3-4-3", ["DC", "DC", "DC", "WBL", "WBR", "MC", "MC", "AML", "AMR", "FC"]),
    ("4-4-2 Diamond", ["DL", "DC", "DC", "DR", "DMC", "ML", "MR", "AMC", "FC", "FC"]),
    ("4-1-3-2", ["DL", "DC", "DC", "DR", "DMC", "MC", "MC", "MC", "FC", "FC"]),
];

type Places = [&'static str; 11];

/// A player in a place, with his score there as the assistant sees it.
#[derive(Clone, Debug)]
pub(crate) struct Man { pub(crate) staff: usize, pub(crate) name: String, pub(crate) place: &'static str, pub(crate) score: f64 }

pub(crate) struct Report { pub(crate) by: String, pub(crate) formation: String, pub(crate) first: Vec<Option<Man>>, pub(crate) second: Vec<Option<Man>>, missing: Vec<Man>, pub(crate) says: String }

/// What he adds to a formation's strength, in points: the shape he prefers, the less the better he reads the squad, and
/// his attacking mind for the men up front (two are neutral).
fn liking(name: &str, places: &Places, preferred: &str, attacking: f64, reading: f64) -> f64 {
    let shape = if !preferred.is_empty() && name.starts_with(preferred) { 6.0 - reading * 0.2 } else { 0.0 };
    let up_front = places.iter().filter(|l| l.starts_with('F') || l.starts_with("AM")).count() as f64;
    shape + (attacking - 10.0) * 0.1 * (up_front - 2.0)
}

/// What he says about the formation: `own` in use, `chosen` his, `strongest` on paper, `preferred` the shape he likes.
fn on_the_formation(own: &str, chosen: &str, preferred: &str, strongest: &str) -> String {
    let his = !preferred.is_empty() && chosen.starts_with(preferred);
    if chosen == own && his {
        format!("Your *{own}* is the shape I believe in and it suits this squad, so I would keep it.")
    } else if chosen == own && preferred.is_empty() {
        format!("Your *{own}* gets the most out of this squad, so I would keep it.")
    } else if chosen == own {
        format!("I usually go for a {preferred}, but your *{own}* gets more out of this squad, so I would keep it.")
    } else if preferred.is_empty() {
        format!("This squad suits the *{chosen}* best, so I would play that instead of your {own}.")
    } else if his && chosen == strongest {
        format!("I would play the *{chosen}* instead of your {own}: it is the shape I believe in and it suits this squad best.")
    } else if his {
        format!("I would play the *{chosen}* instead of your {own}: it is the shape I believe in, although the {strongest} looks a little stronger on paper.")
    } else {
        format!("I usually go for a {preferred}, but this squad suits the *{chosen}* better, so I would play that instead of your {own}.")
    }
}

/// What he says about the players, *..* around the names: the two best, the closest call, the biggest drop to the backup,
/// the weakest starter and the best man missing when he would start.
fn on_the_players(first: &[Option<Man>], second: &[Option<Man>], missing: &[Man]) -> String {
    let mut side: Vec<&Man> = first.iter().flatten().collect();
    side.sort_by(|a, b| b.score.total_cmp(&a.score));
    let mut text = String::new();
    if let [best, next, ..] = side[..] {
        text += &format!(" The team leans on *{}* ({}) and *{}* ({}).", best.name, best.place, next.name, next.place);
    }
    let pairs: Vec<(&Man, &Man)> = first.iter().zip(second).filter_map(|(a, b)| Some((a.as_ref()?, b.as_ref()?))).collect();
    let gap = |p: &(&Man, &Man)| p.0.score - p.1.score;
    if let Some(p) = pairs.iter().min_by(|a, b| gap(a).total_cmp(&gap(b))).filter(|p| gap(p) < 2.0) {
        text += &format!(" It is close at {}: *{}* starts, but *{}* is pushing for the place.", p.0.place, p.0.name, p.1.name);
    }
    if let Some(p) = pairs.iter().max_by(|a, b| gap(a).total_cmp(&gap(b))).filter(|p| gap(p) >= 5.0) {
        text += &format!(" We are thinnest at {}, where the drop from *{}* to *{}* is the biggest.", p.0.place, p.0.name, p.1.name);
    }
    if side.len() > 2 {
        let weakest = side[side.len() - 1];
        text += &format!(" I would look for an upgrade on *{}* at {}.", weakest.name, weakest.place);
        if let Some(m) = missing.first().filter(|m| m.score > weakest.score) {
            text += &format!(" We miss *{}*, who would be in this side.", m.name);
        }
    }
    text
}

impl Side {
    pub(crate) unsafe fn report(&self) -> Option<Report> {
        self.seen_by(self)
    }

    /// The report on this side as the assistant of `eyes` sees its players; its own assistant's taste picks the formation.
    pub(crate) unsafe fn seen_by(&self, eyes: &Side) -> Option<Report> {
        let (seer, judge) = eyes.judge()?;
        let who = self.judge().map_or(seer, |j| j.0);
        let own: Places = tactic_labels()?;
        let record = Staff(who).non_player().addr();
        let mind = |at: usize| if record == 0 { 0 } else { unsafe { read_i8(record + at) } };
        let preferred = (mind(0x43) as usize).checked_sub(1).and_then(|k| FORMATIONS[..9].get(k)).map_or("", |f| f.0);
        let attacking = if record == 0 { 10.0 } else { mind(0xe) as f64 };
        let reading = judge.tactics;
        let eye = Eye { pick: Pick::Best, judge };
        let pool = self.candidates();
        let known: Vec<(&str, Places)> = FORMATIONS.iter().map(|f| (f.0, core::array::from_fn(|k| if k == 0 { "GK" } else { f.1[k - 1] }))).collect();
        let sorted = |p: &Places| { let mut p = *p; p.sort(); p };
        let own_name = known.iter().find(|f| sorted(&f.1) == sorted(&own)).map_or_else(|| shape(&own), |f| f.0.to_string());

        // the strongest eleven in his eyes, as he likes it; the one in use on a tie
        let strength = |places: &Places| -> f64 {
            unsafe { eye.eleven(&pool, places) }.iter().zip(places).filter_map(|(c, l)| Some(unsafe { eye.quality(&pool[(*c)?], l) })).sum::<f64>() / 11.0
        };
        let base = strength(&own);
        let (mut strongest, mut top) = (own_name.clone(), base);
        let (mut formation, mut places, mut best) = (own_name.clone(), own, base + liking(&own_name, &own, preferred, attacking, reading));
        for (name, p) in &known {
            let value = strength(p);
            if value > top + 0.01 {
                (strongest, top) = (name.to_string(), value);
            }
            let liked = value + liking(name, p, preferred, attacking, reading);
            if liked > best + 0.01 {
                (formation, places, best) = (name.to_string(), *p, liked);
            }
        }

        let man = |c: &Candidate, place: &'static str| Man { staff: c.staff, name: unsafe { known_name(c.staff) }, place, score: unsafe { eye.judge.score_at(c.staff, place) } };
        let team = |pool: &[Candidate]| -> Vec<Option<Man>> { unsafe { eye.eleven(pool, &places) }.into_iter().zip(places).map(|(c, l)| c.map(|i| man(&pool[i], l))).collect() };
        let first = team(&pool);
        let rest: Vec<Candidate> = pool.iter().copied().filter(|c| !first.iter().flatten().any(|m| m.staff == c.staff)).collect();
        let second = team(&rest);

        // who cannot play and would have been in one of the two
        let lowest = first.iter().chain(&second).flatten().map(|m| m.score).fold(f64::MAX, f64::min);
        let mut missing = Vec::new();
        for staff in squad_players(self.club) {
            if !pool.iter().any(|c| c.staff == staff) && !self.available(staff) {
                let c = Candidate::new(staff);
                let mut place = ("", 0.0);
                for l in places {
                    let value = eye.quality(&c, l);
                    if value > place.1 && (l == "GK") == c.keeper() {
                        place = (l, value);
                    }
                }
                let m = man(&c, place.0);
                if !place.0.is_empty() && m.score >= lowest {
                    missing.push(m);
                }
            }
        }
        missing.sort_by(|a, b| b.score.total_cmp(&a.score));
        let says = on_the_formation(&own_name, &formation, preferred, &strongest) + &on_the_players(&first, &second, &missing);
        Some(Report { by: full_name(who), formation, first, second, missing, says })
    }
}

/// Opens the report on a team.
pub(crate) unsafe fn team_report_open(side: &Side) {
    // the squad screen's fixture is freed when that screen goes: the report keeps a copy of its own
    // ponytail: never freed (0x4f bytes a report, as the game does with its Next Match copies)
    let fixture = if side.fixture == 0 { 0 } else { club_screens_copy_fixture(side.fixture) };
    if exe::screenmanager_open_screen(G_SCREEN_MANAGER, team_report_draw as usize, team_report_input as usize, 0, 0usize, 0) == 0 {
        return;
    }
    for (k, v) in [side.club, side.team as usize, fixture, side.with_reserves as usize].into_iter().enumerate() {
        set_screen_param(k as u32, v);
    }
}

unsafe extern "C" fn team_report_input(widget: u32) -> i32 {
    comp_click_menubar(widget)
}

/// An area of the screen with columns, without a face of its own.
unsafe fn area([x1, y1, x2, y2]: [i32; 4], weights: &[u8], rows: usize) -> u32 {
    tel26_add_area(current_human_display(), [x1 as u32, y1 as u32, x2 as u32, y2 as u32, weights.len() as u32, weights.as_ptr() as u32, rows as u32, 0, 1, 0, u32::MAX])
}

unsafe fn say(area: u32, column: u32, row: usize, flags: u32, font: u32, colour: [i32; 3], text: &str) {
    let text = CString::new(to_latin1(text)).unwrap_or_default();
    tel26_area_text([area, column, row as u32, 1, 0, flags, font, text_word(colour), text.as_ptr() as u32]);
}

pub(crate) unsafe fn picture_at([x1, y1, x2, y2]: [i32; 4], text: &str) {
    let text = CString::new(to_latin1(text)).unwrap_or_default();
    picture_item([x1 as usize, y1 as usize, x2 as usize, y2 as usize], text.as_ptr() as usize);
}

/// The places of an eleven on a pitch with his own goal at the bottom, from 0 to 1: men with the same place side by side.
pub(crate) fn places_on_pitch(places: &[&str]) -> Vec<(f32, f32)> {
    (0..places.len()).map(|i| {
        let (depth, side) = SPOTS.iter().find(|s| s.4 == places[i]).map_or((0.52, 0.5), |s| (s.2, s.3));
        let same = places.iter().filter(|p| **p == places[i]).count() as f32;
        let nth = places[..i].iter().filter(|p| **p == places[i]).count() as f32;
        ((0.5 + (side - 0.5) * 1.25 + (nth - (same - 1.0) / 2.0) * 0.25).clamp(0.09, 0.91), 0.93 - depth * 0.9)
    }).collect()
}

/// Half stars, 2 to 10, for a score.
pub(crate) fn half_stars(score: f64) -> usize {
    2 + [51.0, 56.0, 61.0, 66.0, 70.0, 74.0, 79.0, 84.0].iter().filter(|&&c| score >= c).count()
}

/// Lines of at most `room` as `width` measures them (the asterisks not counted); an emphasis cut in two goes on.
pub(crate) fn wrap(text: &str, room: i32, width: impl Fn(&str) -> i32) -> Vec<String> {
    let (mut lines, mut line) = (Vec::new(), String::new());
    for word in text.split_whitespace() {
        let longer = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
        if !line.is_empty() && width(&longer.replace('*', "")) > room {
            let open = line.matches('*').count() % 2 == 1;
            lines.push(line);
            line = format!("{}{word}", if open { "*" } else { "" });
        } else {
            line = longer;
        }
    }
    lines.push(line);
    lines
}

/// The pixels between two x of the 800 x 600 layout.
pub(crate) unsafe fn pixels(x1: i32, x2: i32) -> i32 {
    if display_coords_scaled() { scale_x_1080(x2) - scale_x_1080(x1) } else { x2 - x1 }
}

unsafe extern "C" fn team_report_draw() {
    let side = Side { club: get_screen_param(0), team: get_screen_param(1) as u32, fixture: get_screen_param(2), with_reserves: get_screen_param(3) != 0 };
    exe::background_set_club_picture(side.club, 0, 0);
    let (mut fore, mut back) = (0, 0);
    exe::database_get_club_kit_colours(side.club, 1, &mut fore, &mut back);
    let title = CString::new([&from_latin1_at(side.club + club::SHORT_NAME)[..], b" Team Report"].concat()).unwrap_or_default();
    exe::screenmanager_add_screen_title(G_SCREEN_MANAGER, back, fore, title.as_ptr() as usize);
    exe::menubar_build(4, 0);
    let Some(r) = side.report() else {
        exe::screenmanager_add_screen_subtitle(G_SCREEN_MANAGER, c"There is no one to write a report.".as_ptr() as usize, 1);
        return tel26_back_next();
    };
    let by = CString::new(to_latin1(&format!("Assistant Manager {} recommends {}", r.by, r.formation))).unwrap_or_default();
    exe::screenmanager_add_screen_subtitle(G_SCREEN_MANAGER, by.as_ptr() as usize, 1);

    // the players: the two elevens and who is missing, as many as leave the text its room
    const LEFT: i32 = 0x6b;
    const TOP: i32 = 0x8c;
    const RIGHT: i32 = 0x138;
    const BOTTOM: i32 = 0x21c;
    const ROW: i32 = 10;
    let lines = wrap(&r.says, pixels(LEFT + 6, RIGHT - 4), |t| text_width(1, &to_latin1(t)));
    let taken = 3 + r.first.iter().flatten().count() + r.second.iter().flatten().count();
    let room = (((BOTTOM - TOP - 6) / ROW) as usize).saturating_sub(taken + lines.len()).max(3);
    // a row: the man, his number in the section, the section (0 first, 1 backup, 2 not available); None a heading
    let mut rows: Vec<Option<(&Man, usize, usize)>> = Vec::new();
    let sections: [Vec<&Man>; 3] = [r.first.iter().flatten().collect(), r.second.iter().flatten().collect(), r.missing.iter().take(room).collect()];
    for (section, men) in sections.into_iter().enumerate() {
        rows.push(None);
        rows.extend(men.into_iter().enumerate().map(|(n, m)| Some((m, n + 1, section))));
    }
    if r.missing.is_empty() {
        rows.pop();
    }
    let end = TOP + rows.len() as i32 * ROW;
    look_panel_area([LEFT, TOP, RIGHT, BOTTOM]);
    let list = area([LEFT + 5, TOP, RIGHT - 4, end], &[6, 22, 38, 30], rows.len());
    let mut heads = ["Best Eleven", "Backup Eleven", "Not Available"].iter();
    for (k, row) in rows.iter().enumerate() {
        let Some((man, number, section)) = *row else {
            say(list, 2, k, 1, 1, GOLD, heads.next().unwrap_or(&""));
            continue;
        };
        say(list, 0, k, 0xc, 1, GREY, &number.to_string());
        // (who is missing has no place in a side: his positions instead)
        if section == 2 {
            let mut positions = [0u8; 0xc8];
            database_format_player_positions(Staff(man.staff).player().addr(), positions.as_mut_ptr() as usize, 0xc8, 1);
            say(list, 1, k, 1, 1, GOLD, &from_latin1(&positions));
        } else {
            say(list, 1, k, 0xc, 1, GOLD, man.place);
        }
        let name = CString::new(to_latin1(&man.name)).unwrap_or_default();
        tel26_area_button([list, 2, k as u32, 1, 0, 1, 1, text_word([WHITE, LIGHT, GREY][section]), name.as_ptr() as u32, 0x7d7, man.staff as u32]);
        let y = TOP + k as i32 * ROW;
        // the section's colour beside the row
        picture_at([LEFT + 1, y + 1, LEFT + 4, y + ROW - 1], &format!("mark:{section}"));
        picture_at([RIGHT - 0x3a, y + 1, RIGHT - 4, y + ROW - 1], &format!("stars:{},1", half_stars(man.score)));
    }
    // what he says, line by line
    for (k, line) in lines.iter().enumerate() {
        let y = end + 6 + k as i32 * 10;
        if y + 10 <= BOTTOM {
            picture_at([LEFT + 6, y, RIGHT - 2, y + 10], &format!("rich:{line}"));
        }
    }

    // the two teams, in the club's designed kit when it has one (option `Kits`)
    let keeper_shirt = (text_word([0x1c, 0x8c, 0x3c]), text_word([0x10, 0x20, 0x14]));
    let designed = on(Opt::Kits) && exe::database_is_national_team(side.club) == 0;
    if designed {
        let home = if side.fixture != 0 { Fixture(side.fixture).home_club().addr() } else { 0 };
        kits_on_pitch(side.club, home, back & 0xffff, keeper_shirt.0);
    }
    let man_word = if designed { "kman" } else { "man" };
    for (k, (team, title)) in [(&r.first, "Best Eleven"), (&r.second, "Backup Eleven")].into_iter().enumerate() {
        let (x1, x2) = (0x13e + k as i32 * 0xe8, 0x221 + k as i32 * 0xe8);
        say(area([x1, TOP, x2, TOP + 14], &[1], 1), 0, 0, 0xc, 2, GOLD, title);
        let (top, bottom) = (TOP + 16, BOTTOM);
        picture_at([x1, top, x2, bottom], "grass:");
        let men: Vec<&Man> = team.iter().flatten().collect();
        let places: Vec<&str> = men.iter().map(|m| m.place).collect();
        for (man, (across, down)) in men.iter().zip(places_on_pitch(&places)) {
            let (cx, cy) = (x1 + ((x2 - x1) as f32 * across) as i32, top + ((bottom - top) as f32 * down) as i32);
            let left = (cx - 0x1e).clamp(x1 + 1, x2 - 0x3d);
            let shirt = if man.place == "GK" { keeper_shirt } else { (back & 0xffff, fore & 0xffff) };
            picture_at([left, cy - 0x14, left + 0x3c, cy + 0x18], &format!("{man_word}:{}|{}|{}|{}|{}", shirt.0,shirt.1, man.place, man.score.clamp(0.0, 100.0).round(), man.name));
        }
    }
    tel26_back_next();
}

/// A text of the game as it stands, without its end.
unsafe fn from_latin1_at(at: usize) -> Vec<u8> {
    core::slice::from_raw_parts(at as *const u8, c_string_len(at)).to_vec()
}

/// A panel of the look behind what comes on it.
unsafe fn look_panel_area([x1, y1, x2, y2]: [i32; 4]) {
    tel26_add_area(current_human_display(), [x1 as u32, y1 as u32, x2 as u32, y2 as u32, 1, 0, 1, 0, 2, 0, u32::MAX]);
}

/// The drawings of the report: "grass:" a pitch, "man:<shirt>|<edge>|<place>|<score>|<name>" a player on it, "rich:" a
/// line of text with *gold* words, "mark:<section>" a row's colour bar, "kman:" as "man:" in the club's designed kit;
/// false for another text.
pub(crate) unsafe fn report_drawing(text: &[u8], [x1, y1, x2, y2]: [i32; 4]) -> bool {
    // (the training overview's and the search's own drawings come through here too)
    if training_drawing(text, [x1, y1, x2, y2]) || search_drawing(text, [x1, y1, x2, y2]) {
        return true;
    }
    if let Some(line) = text.strip_prefix(b"rich:") {
        let mut x = x1;
        for (k, part) in line.split(|&c| c == b'*').enumerate() {
            text_line([x, y1, x2, y2], 1, if k % 2 == 1 { GOLD } else { LIGHT }, part);
            // (a space at the end counts for nothing in the game's width)
            x += text_width(1, &[part, b"."].concat()) - text_width(1, b".");
        }
        return true;
    }
    if text == b"grass:" {
        let (w, h) = (x2 - x1, y2 - y1);
        paint_shape([x1, y1, x2, y2], true, |x, y| {
            let (x, y) = (x - x1 as f32, y - y1 as f32);
            let deep = y.min(h as f32 - y);
            let off = (x - (w / 2) as f32).abs();
            let thin = cm0102_base::hd::thin() / 2.0;
            let on = |v: f32, at: i32| (v - at as f32).abs() < thin;
            let box_ = |half: i32, depth: i32| on(deep, depth) && off <= half as f32 || on(off, half) && deep <= depth as f32;
            let line = on_edge(x, y, [0, 0, w, h]) || on(y, h / 2) || box_(w * 28 / 100, h * 14 / 100) || box_(w * 13 / 100, h * 5 / 100);
            let circle = cm0102_base::hd::rim(1.0 - (far(x, y, w / 2, h / 2) - w as f32 / 8.0).abs());
            let ink = if line { 1.0 } else { circle.clamp(0.0, 1.0) } * 0.55;
            let grass: [i32; 3] = if (y * 10.0 / h.max(1) as f32) as i32 % 2 == 0 { [0x1d, 0x3c, 0x2b] } else { [0x23, 0x47, 0x33] };
            (core::array::from_fn(|i| (grass[i] as f32 + ([0xa8, 0xb8, 0xac][i] - grass[i]) as f32 * ink) as i32), 1.0)
        });
        return true;
    }
    if let Some(section) = text.strip_prefix(b"mark:") {
        let colour = match section { b"0" => [0x4c, 0xc0, 0x7a], b"1" => GOLD, _ => [0xe0, 0x50, 0x48] };
        paint([x1, y1, x2, y2], |_, _| (colour, 1.0));
        return true;
    }
    let designed = text.starts_with(b"kman:");
    let Some(man) = text.strip_prefix(b"man:").or_else(|| text.strip_prefix(b"kman:")) else { return false };
    let parts: Vec<&[u8]> = man.splitn(5, |&c| c == b'|').collect();
    let &[body, edge, place, score, name] = &parts[..] else { return false };
    let number = |t: &[u8]| core::str::from_utf8(t).ok().and_then(|t| t.parse::<i32>().ok()).unwrap_or(0);
    // a shirt over three lines on dark tags: his name, his place, his score
    let height = (y2 - y1 + 1) / 5;
    let middle = (x1 + x2) / 2;
    let shirt = [middle - height, y1, middle + height, y1 + 2 * height];
    if !(designed && kits_shirt(shirt, number(body) as u16)) {
        draw_shirt(shirt, number(body) as u16, number(edge) as u16);
    }
    let score_text = [score, b"%"].concat();
    let colour = match number(score) { 75.. => [0x4c, 0xc0, 0x7a], 60.. => GOLD, _ => [0xe0, 0x88, 0x58] };
    for (k, (letters, colour)) in [(name, WHITE), (place, GOLD), (&score_text[..], colour)].into_iter().enumerate() {
        let wide = (text_width(1, letters) + 10).min(x2 - x1);
        let (left, top) = (middle - wide / 2, y1 + (2 + k as i32) * height + 2);
        paint([left, top, left + wide, top + height - 1], |_, _| ([0x12, 0x15, 0x19], 0.85));
        text_line([left + 5, top, left + wide, top + height - 1], 1, colour, letters);
    }
    true
}

#[test]
fn lines_keep_their_emphasis() {
    let lines = wrap("I would play the *four four two* again", 14, |t| t.len() as i32);
    assert_eq!(lines, ["I would play", "the *four four", "*two* again"]);
}

#[test]
fn he_names_who_matters() {
    let man = |name: &str, place, score| Some(Man { staff: 0, name: name.into(), place, score });
    let first = [man("Ay", "GK", 80.0), man("Bee", "DC", 60.0), man("Cee", "FC", 70.0)];
    let second = [man("Dee", "GK", 60.0), man("Ee", "DC", 59.0), None];
    let text = on_the_players(&first, &second, &[man("Eff", "FC", 75.0).unwrap()]);
    assert!(text.contains("leans on *Ay* (GK) and *Cee* (FC)") && text.contains("close at DC: *Bee*") && text.contains("thinnest at GK"));
    assert!(text.contains("upgrade on *Bee* at DC") && text.contains("We miss *Eff*"));
    assert!(on_the_formation("4-4-2", "4-4-2", "4-4-2", "4-4-2").contains("I would keep it"));
}
