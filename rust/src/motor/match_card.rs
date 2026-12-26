use super::*;
use std::ffi::CString;

// The match card of the Modern UI (option `MatchCard`): above "Proceed to the match ?" both clubs with their league
// place and last five results, their meetings of this season, the manager's eleven, the other side's and the injured.
// And the instant result (option `InstantResult`): a row under the commentary speed that plays the match out at once.


/// A match a club played.
#[derive(Clone, Copy)]
pub(crate) struct Played {
    pub(crate) fixture: usize,
    pub(crate) opponent: i32,
    pub(crate) scored: i32,
    pub(crate) conceded: i32,
    pub(crate) home: bool,
}

impl Played {
    pub(crate) fn letter(&self) -> char {
        result_letter(self.scored, self.conceded)
    }
}

fn result_letter(scored: i32, conceded: i32) -> char {
    match scored.cmp(&conceded) {
        core::cmp::Ordering::Greater => 'W',
        core::cmp::Ordering::Equal => 'D',
        core::cmp::Ordering::Less => 'L',
    }
}

/// The matches the first team of club `id` played this season (from day 200 on), the newest first, at most `most`.
pub(crate) unsafe fn season_results(id: i32, most: usize) -> Vec<Played> {
    let (day, year) = (read_u16(G_CURRENT_DATE) as u32, read_u16(G_CURRENT_DATE + 2) as u32);
    let mut list = [0u8; 0x20];
    let l = list.as_mut_ptr() as usize;
    exe::new_llist(l);
    exe::fixture_manager_find_fixtures(read_usize(G_FIXTURE_MANAGER), 200, if day >= 200 { year } else { year - 1 }, day, year, id as u32, l, u32::MAX, -2i32 as u32, u32::MAX);
    let mut found = Vec::new();
    if read_u16(l) != 0 {
        write_u32(l + llist::CURSOR, read_u32(l + llist::TAIL));
        loop {
            let f = exe::llist_get_prev(l);
            if f == 0 || found.len() == most {
                break;
            }
            let (home, away) = (read_i32(f + fixture::HOME_CLUB_ID), read_i32(f + fixture::AWAY_CLUB_ID));
            let goals = (read_i8(f + fixture::HOME_GOALS) as i32, read_i8(f + fixture::AWAY_GOALS) as i32);
            let id_of_comp = read_i32(f + fixture::COMP_ID);
            // a reserve team plays under its club's number
            let reserves = id_of_comp >= 0 && {
                let comp = read_usize(G_CLUB_COMP_TABLE) + id_of_comp as usize * 0x6b;
                core::slice::from_raw_parts((comp + competition::NAME) as *const u8, 7) == b"Reserve"
            };
            if goals.0 < 0 || goals.1 < 0 || reserves || (home != id && away != id) {
                continue;
            }
            found.push(if home == id {
                Played { fixture: f, opponent: away, scored: goals.0, conceded: goals.1, home: true }
            } else {
                Played { fixture: f, opponent: home, scored: goals.1, conceded: goals.0, home: false }
            });
        }
    }
    exe::drop_llist(l);
    found
}

/// The running league with the club in its table: the place and the number of teams.
pub(crate) unsafe fn league_place(club: usize) -> Option<(i32, i32)> {
    let division = read_usize(club + club::DIVISION);
    if division == 0 {
        return None;
    }
    let league = read_usize(read_usize(G_COMP_OBJECT_TABLE) + read_i32(division) as usize * 4);
    if league == 0 {
        return None;
    }
    let (teams, rows) = (read_i16(league + 0x3e) as i32, read_usize(league + 0xb1));
    if !(2..=64).contains(&teams) || rows == 0 {
        return None;
    }
    // points, then the game's own order of the table (goals or the matches between them, by the league's rules)
    let key = |row: usize| (read_i16(row + 0x19), -(read_i8(row + league_table_row::POSITION) as i32));
    let all = (0..teams as usize).map(|k| rows + k * 0x3b);
    let own = all.clone().find(|&row| read_usize(row) == club)?;
    if all.clone().all(|row| read_i8(row + league_table_row::PLAYED) == 0) {
        return None; // (before the first match they are all first)
    }
    Some((1 + all.filter(|&row| key(row) > key(own)).count() as i32, teams))
}

/// "1st", "2nd", "23rd".
pub(crate) fn ordinal(n: i32) -> String {
    let end = match (n % 10, n % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{n}{end}")
}

/// A player's name as the lists show it.
unsafe fn short_name(staff: usize) -> Vec<u8> {
    let mut name = [0u8; 0xc8];
    exe::database_format_staff_name(staff, name.as_mut_ptr() as usize, 0xc8, 2);
    name.iter().copied().take_while(|&c| c != 0).collect()
}

/// The players of a club's squad.
pub(crate) unsafe fn squad_players(club: usize) -> Vec<usize> {
    (0..50).map(|k| read_usize(club + club::SQUAD + 4 * k)).filter(|&p| p != 0 && !Staff(p).player().is_null()).collect()
}

/// From the goalkeeper (0) to the strikers: the line of a position as the game writes it ("D/DM RC", "AM/F C").
fn line_rank(position: &[u8]) -> u8 {
    match position {
        [b'G', ..] => 0,
        [b'D', b'M', ..] | [b'W', b'B', ..] => 2,
        [b'D', ..] | [b'S', b'W', ..] => 1,
        [b'A', b'M', ..] => 4,
        [b'M', ..] => 3,
        _ => 5,
    }
}

/// A computer manager's formation by the number on his staff sheet (1..9), "" else.
fn formation_name(number: i8) -> &'static str {
    const NAMES: [&str; 9] = ["5-3-2 Sweeper", "5-3-2", "4-4-2", "4-3-3", "4-2-4", "3-5-2", "4-1-2-1-2", "4-5-1", "3-4-3"];
    usize::try_from(number - 1).ok().and_then(|k| NAMES.get(k)).copied().unwrap_or("")
}

/// "Subs: Bos, Kok +3": whole names only, as many as `fits` allows, the number of the others after them.
fn subs_line(names: &[Vec<u8>], fits: impl Fn(&[u8]) -> bool) -> Vec<u8> {
    let mut line = b"Subs: ".to_vec();
    for (i, name) in names.iter().enumerate() {
        let next = [line.as_slice(), if i > 0 { b", " } else { b"" }, name].concat();
        let more = names.len() - i - 1;
        let tail = if more > 0 { format!(" +{more}") } else { String::new() };
        if !fits(&[next.as_slice(), tail.as_bytes()].concat()) {
            line.extend_from_slice(format!(" +{}", names.len() - i).as_bytes());
            break;
        }
        line = next;
    }
    line
}

/// One side of the card: the heading over the eleven, the formation ("" unknown), the eleven with the label of each
/// place, and the substitutes (none before they are picked).
struct Eleven {
    heading: &'static str,
    formation: String,
    players: Vec<(Vec<u8>, usize)>,
    bench: Vec<usize>,
}

/// Why a player misses the match: " (inj)", " (sus)", or None.
unsafe fn why_out(player: usize, game: Fixture) -> Option<&'static [u8]> {
    if exe::injury_get_player_injury_status(read_usize(G_INJURY), player) == 2 {
        Some(b" (inj)")
    } else if exe::discipline_is_player_banned(read_usize(G_DISCIPLINE), player, game.competition(), 1, 0) != 0 {
        Some(b" (sus)")
    } else {
        None
    }
}

unsafe fn eleven(club: usize, reserves: usize, game: Fixture) -> Eleven {
    if exe::human_manager_current_controls_club(club, 0, 1) != 0 {
        let formation = exe::human_manager_get_active_tactic(read_usize(G_HUMAN_MANAGER), exe::database_get_club_manager(club));
        let selected = |slot: u32| exe::tactics_get_selected_player(read_usize(G_TACTICS), club, slot, reserves as i32);
        let code = |slot: u32| if formation != 0 { exe::formation_get_slot_position(formation, slot, 0) } else { 0 };
        let mut places = Vec::new();
        for slot in 0..11u32 {
            let player = selected(slot);
            if player != 0 {
                let mut label = [0u8; 0x20];
                let code = code(slot);
                if code != 0 {
                    exe::formation_get_position_abbreviation(code as u32, label.as_mut_ptr() as usize, 0x20, 0);
                }
                places.push((code as u32 & 0x7f, label.iter().copied().take_while(|&c| c != 0).collect(), player));
            }
        }
        // from the goalkeeper to the strikers
        places.sort_by_key(|p| p.0);
        // (the role bits of each place: 2 sweeper, 4 defender, 8 defensive midfield, 0x10 midfield, 0x20 attacking, 0x40 forward)
        let roles: Vec<&str> = (0..11).map(|slot| match code(slot) & 0x7f {
            1 => "GK",
            2 => "SW",
            4 => "DC",
            8 => "DMC",
            0x20 => "AMC",
            0x40 => "FC",
            _ => "MC",
        }).collect();
        return Eleven {
            heading: "Your Eleven",
            formation: if formation != 0 { assistant::shape(&roles) } else { String::new() },
            players: places.into_iter().map(|p| (p.1, p.2)).collect(),
            bench: (11..20).map(selected).filter(|&p| p != 0).collect(),
        };
    }
    let position = |player: usize| {
        let mut label = [0u8; 0x40];
        // (it wants the player sheet, not the staff record)
        let sheet = Staff(player).player();
        if !sheet.is_null() {
            exe::database_format_player_positions(sheet.addr(), label.as_mut_ptr() as usize, 0x40, 1); // "D RC"
        }
        label.iter().copied().take_while(|&c| c != 0).collect::<Vec<u8>>()
    };
    let manager = exe::database_get_club_manager(club);
    let coach = if manager != 0 { Staff(manager).non_player().0 } else { 0 };
    let formation = if coach != 0 { formation_name(Staff(manager).non_player().formation()) } else { "" }.to_string();
    let team = |k: usize| read_usize(club + club::TEAM_SELECTED + 4 * k);
    let picked: Vec<usize> = (0..11).map(team).filter(|&p| p != 0).collect();
    let (heading, players, bench) = if picked.len() == 11 {
        ("Their Eleven", picked, (11..20).map(team).filter(|&p| p != 0).collect())
    } else {
        // not picked yet: their best known goalkeeper and ten best known others who can play
        let mut known = squad_players(club);
        known.retain(|&p| why_out(p, game).is_none());
        known.sort_by_key(|&p| core::cmp::Reverse(Staff(p).player().current_reputation()));
        let (keepers, others): (Vec<usize>, Vec<usize>) = known.into_iter().partition(|&p| line_rank(&position(p)) == 0);
        ("Players To Watch", keepers.into_iter().take(1).chain(others.into_iter().take(10)).collect(), Vec::new())
    };
    let mut players: Vec<(Vec<u8>, usize)> = players.into_iter().map(|p| (position(p), p)).collect();
    players.sort_by_key(|p| line_rank(&p.0));
    Eleven { heading, formation, players, bench }
}

/// The badge of a position: its first line with its sides, "D/DM RC" as "DRC".
fn badge(position: &[u8]) -> Vec<u8> {
    let line = position.split(|&c| c == b' ' || c == b'/').next().unwrap_or_default();
    let sides = position.iter().position(|&c| c == b' ').map_or(&b""[..], |k| &position[k + 1..]);
    [line, sides].concat()
}

/// One picture widget with `parts` between bars after `mark`; the drawing side is `match_card_picture`.
unsafe fn part(rect: [i32; 4], mark: &str, parts: &[&[u8]]) {
    let mut text = [mark.as_bytes(), &parts.join(&b"|"[..])].concat();
    text.truncate(250);
    let text = CString::new(text).unwrap_or_default();
    picture_item(rect.map(|v| v as usize), text.as_ptr() as usize);
}

/// The three columns of the card and the gap between two boxes, in the 800 x 600 layout.
const COLUMNS: [[i32; 2]; 3] = [[0x6e, 0x146], [0x14a, 0x230], [0x234, 0x30c]];
const GAP: i32 = 4;

/// Draws the card for the match `game` in the question's panel; returns where the question of `letters` letters goes:
/// under the middle column, a long one (with warnings) over the full width under the card.
pub(crate) unsafe fn match_card(game: Fixture, reserves: usize, letters: usize) -> Option<[usize; 4]> {
    const TOP: i32 = 0x91;
    const FLOOR: i32 = 0x217;
    let clubs = [game.home_club().addr(), game.away_club().addr()];
    if !on(Opt::MatchCard) || clubs.contains(&0) {
        return None;
    }
    let long = letters > 60;
    let bottom = if long { 0x1b8 } else { FLOOR };
    let name_of = |club: usize| c_string_bytes(club + club::SHORT_NAME);
    let first_team = read_u8(game.addr() + fixture::HOME_SIDE_MARK) as i8 != 0 || reserves == 0;
    for (side, &club) in clubs.iter().enumerate() {
        let [x1, x2] = COLUMNS[2 * side];
        let at = if side == 0 { b"L" } else { b"R" };
        // the head: the crest, the name, the league place and the last five
        let (head, foot) = (TOP + 0x34, bottom - if long { 0x14 } else { 0x26 });
        let place = if first_team { league_place(club) } else { None };
        let place = place.map_or(String::new(), |(p, n)| format!("{} of {n} in the league", ordinal(p)));
        let form: String = if first_team { season_results(read_i32(club), 5) } else { Vec::new() }.iter().rev().map(Played::letter).collect();
        part([x1, TOP, x2, head], "mc.head:", &[at, &name_of(club), place.as_bytes(), form.as_bytes()]);
        let crest = if side == 0 { x1 + 4 } else { x2 - 0x30 };
        picture_item([crest, TOP + 4, crest + 0x2c, head - 4].map(|v| v as usize), club + club::SHORT_NAME);

        // the eleven: the place, the name, the manager's own players' condition, and a star or their morale
        let own = exe::human_manager_current_controls_club(club, 0, 1) != 0;
        let Eleven { heading, formation, players, bench } = eleven(club, reserves, game);
        let mut known: Vec<i32> = players.iter().map(|p| Staff(p.1).player().current_reputation() as i32).collect();
        known.sort_unstable_by(|a, b| b.cmp(a));
        // (the three best known, not when the fourth is as well known)
        let star = known.get(2).copied().filter(|v| known.get(3) != Some(v)).unwrap_or(i32::MAX);
        let top = head + GAP;
        part([x1, top, x2, foot - GAP], "mc.panel:", &[]);
        let step = ((foot - GAP - top - 4) / 12).min(0x18);
        let heading = if formation.is_empty() { heading.to_string() } else { format!("{formation}  {heading}") };
        part([x1 + 4, top + 2, x2 - 4, top + 2 + step], "mc.title:", &[heading.as_bytes()]);
        for (k, (position, player)) in players.iter().take(11).enumerate() {
            let y = top + 2 + step * (k as i32 + 1);
            let sheet = Staff(*player).player();
            let condition = exe::injury_get_condition(read_usize(G_INJURY), *player, 1) as i32;
            let mark = match sheet.player_morale() as i32 {
                _ if sheet.current_reputation() as i32 >= star => "star",
                _ if !own => "",
                12.. => "up",
                8.. => "level",
                _ => "down",
            };
            part([x1 + 4, y, x2 - 4, y + step - 1], "mc.row:", &[&[b'0' + line_rank(position)], &badge(position), &short_name(*player),
                if own { condition.to_string() } else { String::new() }.as_bytes(), mark.as_bytes()]);
        }

        // the manager, and with room the substitutes
        let manager = exe::database_get_club_manager(club);
        let manager = if manager != 0 { cmui::staff_name(manager) } else { Vec::new() };
        let names: Vec<Vec<u8>> = bench.iter().map(|&p| short_name(p)).collect();
        let [from, _, to, _] = canvas::on_screen([x1, foot, x2, bottom]);
        let subs = if names.is_empty() || long { Vec::new() } else { subs_line(&names, |line| canvas::text_width(1, line) <= to - from - 16) };
        part([x1, foot, x2, bottom], "mc.foot:", &[&manager, &subs]);
    }

    // between them: the match, who is out, and the meetings of this season
    let [x1, x2] = COLUMNS[1];
    let (info, out) = (TOP + 0x50, if long { 0x166 } else { 0x17c });
    let meetings = if long { bottom } else { 0x1cc };
    let stadium = Stadium(game.stadium().addr());
    let ground = if stadium.is_null() { Vec::new() } else { c_string_bytes(stadium.addr() + stadium::NAME) };
    let mut sky = [0u8; 0x40];
    exe::weather_get_match_weather(read_usize(G_WEATHER), sky.as_mut_ptr() as usize, game);
    let mut weather = [0u8; 0x400];
    exe::weather_format_description(read_usize(G_WEATHER), weather.as_mut_ptr() as usize, sky.as_ptr() as usize);
    let picture = sky_text(sky[0] as i8, sky[1] as i8);
    part([x1, TOP, x2, info], "mc.info:", &[&cmui::form::comp_name(game.comp_id()), &ground, &c_string_bytes(weather.as_ptr() as usize), picture.as_bytes()]);

    let rows = if long { 7 } else { 9 };
    let mut lines: Vec<Vec<u8>> = Vec::new();
    for club in clubs {
        let mut missing: Vec<Vec<u8>> = Vec::new();
        for player in squad_players(club) {
            let Some(why) = why_out(player, game) else { continue };
            missing.push([&short_name(player)[..], why].concat());
        }
        let most = (rows - 2) / 2;
        lines.push([&b"*"[..], &name_of(club)].concat());
        if missing.is_empty() {
            lines.push(b"No players injured or suspended".to_vec());
        } else if missing.len() > most {
            let more = format!("+{} more", missing.len() - most + 1);
            missing.truncate(most - 1);
            missing.push(more.into_bytes());
        }
        lines.append(&mut missing);
    }
    let lines: Vec<&[u8]> = lines.iter().map(Vec::as_slice).collect();
    part([x1, info + GAP, x2, out], "mc.list:", &[&[&b"Injured & Suspended"[..]], &lines[..]].concat());

    let met: Vec<String> = season_results(read_i32(clubs[0]), 100).iter().filter(|r| r.opponent == read_i32(clubs[1])).take(2).map(|r| {
        let (home, away) = if r.home { (r.scored, r.conceded) } else { (r.conceded, r.scored) };
        format!("{home}-{away} {}", if r.home { "here" } else { "away" })
    }).collect();
    let met: Vec<&[u8]> = if met.is_empty() { vec![b"None this season"] } else { met.iter().map(|m| m.as_bytes()).collect() };
    part([x1, out + GAP, x2, meetings], "mc.list:", &[&[&b"Last Meetings"[..]], &met[..]].concat());
    Some(if long { [0x6e, bottom + GAP, 0x30c, FLOOR] } else { [x1, meetings + GAP, x2, FLOOR] }.map(|v| v as usize))
}

/// Draws a widget of the match card; false for any other text.
pub(crate) unsafe fn match_card_picture(text: &[u8], rect: [i32; 4]) -> bool {
    use super::canvas::{clip_text, polygon, rounded, seg, text_at, text_width};
    use super::next_match::font_for;
    const WHITE: [u8; 3] = [0xf4, 0xf6, 0xf8];
    const GREY: [u8; 3] = [0xa8, 0xb0, 0xbc];
    const YELLOW: [u8; 3] = [0xe0, 0xb8, 0x50];
    const GREEN: [u8; 3] = [0x4c, 0xc0, 0x7a];
    let Some(rest) = text.strip_prefix(b"mc.") else { return false };
    let Some(colon) = rest.iter().position(|&c| c == b':') else { return false };
    let parts: Vec<&[u8]> = rest[colon + 1..].split(|&c| c == b'|').collect();
    let get = |k: usize| parts.get(k).copied().unwrap_or_default();
    let [x1, y1, x2, y2] = rect;
    let (w, h) = (x2 - x1, y2 - y1);
    let pad = w * 3 / 100;
    match &rest[..colon] {
        b"panel" => look::look_glass(rect),
        b"title" => {
            let font = font_for(get(0), w, h * 9 / 10).min(3);
            text_at((x1 + x2) / 2, y1, y2, font, YELLOW, &clip_text(font, get(0), w), 1);
        }
        b"head" => {
            look::look_glass(rect);
            let left = get(0) == b"L";
            let room = w * 76 / 100 - pad;
            let (x, align) = if left { (x2 - room, 0) } else { (x1 + room, 2) };
            let font = font_for(get(1), room, h * 44 / 100);
            text_at(x, y1 + h * 4 / 100, y1 + h * 44 / 100, font, WHITE, &clip_text(font, get(1), room), align);
            let small = font_for(get(2), room, h * 26 / 100).min(2);
            text_at(x, y1 + h * 44 / 100, y1 + h * 68 / 100, small, GREY, get(2), align);
            let (high, wide) = (h * 24 / 100, h * 32 / 100);
            let from = if left { x } else { x - get(3).len() as i32 * (wide + 3) + 3 };
            for (k, &r) in get(3).iter().enumerate() {
                let (px, py) = (from + k as i32 * (wide + 3), y1 + h * 70 / 100);
                rounded(px, py, px + wide, py + high, cmui::form::colour(r), high / 4);
                text_at(px + wide / 2, py, py + high, font_for(b"W", wide, high).min(2), WHITE, &[r], 1);
            }
        }
        b"row" => {
            let colour = match get(0) {
                b"0" => [0x2a, 0x2f, 0x7a],
                b"1" | b"2" => [0x24, 0x58, 0x8c],
                b"3" | b"4" => [0x2c, 0x74, 0x3c],
                _ => [0x92, 0x2a, 0x30],
            };
            let tag = w * 18 / 100;
            rounded(x1, y1 + 1, x1 + tag, y2 - 1, colour, 3);
            let font = font_for(get(1), tag - 4, h * 9 / 10).min(3);
            text_at(x1 + tag / 2, y1, y2, font, WHITE, &clip_text(font, get(1), tag - 2), 1);
            let (mark, r) = (x2 - h / 2 - 2, h as f32 * 0.32);
            let number = [get(3), if get(3).is_empty() { b"" } else { b"%" }].concat();
            let small = font_for(b"100%", w * 18 / 100, h * 9 / 10).min(3);
            let right = mark - h / 2 - 4;
            if let Some(value) = core::str::from_utf8(get(3)).ok().and_then(|v| v.parse().ok()) {
                text_at(right, y1, y2, small, condition_colour(value).map(|c| c as u8), &number, 2);
            }
            let from = x1 + tag + pad;
            let room = right - from - if number.is_empty() { 0 } else { text_width(small, b"100%") + 4 };
            let font = font_for(get(2), room, h * 95 / 100).min(3);
            text_at(from, y1, y2, font, WHITE, &clip_text(font, get(2), room), 0);
            let (cx, cy) = (mark as f32, (y1 + y2) as f32 / 2.0);
            // an arrow from the tail to the head, with its two hooks
            let arrow = |dx: f32, dy: f32, c: [u8; 3]| {
                let (hx, hy) = (cx + dx * r, cy + dy * r);
                seg(cx - dx * r, cy - dy * r, hx, hy, r * 0.4, c);
                for side in [-1.0, 1.0] {
                    let (bx, by) = (-dx + side * dy, -dy - side * dx);
                    seg(hx, hy, hx + bx * r * 0.6, hy + by * r * 0.6, r * 0.4, c);
                }
            };
            match get(4) {
                b"star" => {
                    let points: Vec<(f32, f32)> = (0..10).map(|k| {
                        let (s, c) = (k as f32 * core::f32::consts::PI / 5.0).sin_cos();
                        let r = if k % 2 == 0 { r * 1.25 } else { r * 0.55 };
                        (cx + s * r, cy - c * r)
                    }).collect();
                    polygon(&points, YELLOW);
                }
                b"up" => arrow(0.7, -0.7, GREEN),
                b"level" => arrow(1.0, 0.0, YELLOW),
                b"down" => arrow(0.7, 0.7, [0xe0, 0x50, 0x48]),
                _ => {}
            }
        }
        b"foot" => {
            look::look_glass(rect);
            let line = if get(1).is_empty() { h } else { h / 2 };
            let font = font_for(b"Manager", w, line * 9 / 10).min(3);
            if !get(0).is_empty() {
                text_at(x1 + pad, y1, y1 + line, font, GREY, b"Manager", 0);
            }
            let from = x1 + pad + text_width(font, b"Manager  ");
            text_at(from, y1, y1 + line, font, WHITE, &clip_text(font, get(0), x2 - pad - from), 0);
            text_at(x1 + pad, y1 + line, y2, 1, GREY, &clip_text(1, get(1), w - 2 * pad), 0);
        }
        b"info" => {
            look::look_glass(rect);
            let line = h / 4;
            let mid = (x1 + x2) / 2;
            for (k, (text, colour)) in [(&b"Match Information"[..], YELLOW), (get(0), WHITE), (get(1), WHITE)].into_iter().enumerate() {
                let y = y1 + k as i32 * line;
                let font = font_for(text, w - 2 * pad, line * 9 / 10).min(3);
                text_at(mid, y, y + line, font, colour, &clip_text(font, text, w - 2 * pad), 1);
            }
            let (y, size) = (y1 + 3 * line, line * 9 / 10);
            let font = font_for(get(2), w - 2 * pad - size, size).min(3);
            let left = mid - (text_width(font, get(2)) + size + 6) / 2;
            sky([left, y, left + size, y + size], core::str::from_utf8(get(3)).unwrap_or("").trim_start_matches("sky:"));
            text_at(left + size + 6, y, y + line, font, WHITE, get(2), 0);
        }
        b"list" => {
            look::look_glass(rect);
            let line = (h * 95 / 100 / parts.len().max(4) as i32).min(w * 11 / 100);
            for (k, text) in parts.iter().enumerate() {
                let y = y1 + h * 3 / 100 + k as i32 * line;
                let club = text.strip_prefix(b"*");
                let (text, colour, largest) = match club {
                    _ if k == 0 => (*text, YELLOW, 3),
                    Some(club) => (club, WHITE, 3),
                    None => (*text, GREY, 3),
                };
                let font = font_for(text, w - 2 * pad, line * 95 / 100).min(largest);
                text_at((x1 + x2) / 2, y, y + line, font, colour, &clip_text(font, text, w - 2 * pad), 1);
            }
        }
        _ => return false,
    }
    true
}

#[test]
fn a_position_becomes_a_badge() {
    let badges: Vec<Vec<u8>> = [&b"GK"[..], b"D RC", b"D/DM RC", b"AM/F C"].iter().map(|p| badge(p)).collect();
    assert_eq!(badges, [&b"GK"[..], b"DRC", b"DRC", b"AMC"]);
}

/// The item of the row that asks for the instant result.
pub(crate) const INSTANT_ITEM: u32 = 0x3b;
/// The engine that is to play its match out at its next step.
static INSTANT: AtomicUsize = AtomicUsize::new(0);

/// Whether the match can still be played out at once: before the kick-off, not in a network game.
pub(crate) unsafe fn can_play_instantly(engine: usize, mode: u8) -> bool {
    on(Opt::InstantResult) && mode == 2 && engine != 0 && read_i16(engine + engine::CLOCK) == 0 && read_usize(SCREEN_MANAGER + 0x3840) == 0 // (the session)
}

/// Adds the row "Instant Result" with its question under the commentary speed.
pub(crate) unsafe fn instant_result_row(list: usize) {
    let row: DisplayLineFn = core::mem::transmute(FN_DISPLAY_ADD_ITEM);
    let area: DisplayListFn = core::mem::transmute(FN_DISPLAY_ADD_AREA);
    let light = colour_word(G_GUI_COLOUR_PALE_GREY);
    let button = row(current_human_display(), 0x82, 0, 0, 0, 0, 0, 6, new_bar_style(0x1021, MenuIcon::Forward), 0, 0, 0xc, 1, light, c"Instant Result".as_ptr() as usize, 0, 0, 0, list);
    let menu = area(current_human_display(), 0, 0, 0, 0, 0, 0, 0, 0, 0x30, colour_word(0xae31aa), button);
    row(current_human_display(), 2, 0, 0, 0, 0, 0, 0, 0x10, colour_word(0xae31aa), colour_word(G_GUI_COLOUR_YELLOW), 1, 1, light, c"Yes, play it out now".as_ptr() as usize, 0, INSTANT_ITEM as usize, 0, menu);
}

/// Asks for the instant result of `engine`'s match.
pub(crate) fn play_instantly(engine: usize) {
    INSTANT.store(engine, Relaxed);
}

/// The engine's step of a match on the screen; the whole match when its instant result was asked. The line-up stays the
/// manager's own, his assistant (or best coach) makes the changes, as for a computer side.
pub(crate) unsafe fn live_match_step(engine: usize) -> u8 {
    if INSTANT.load(Relaxed) != engine {
        return exe::cm3_match_engine_run_match_steps(engine, 1);
    }
    INSTANT.store(0, Relaxed);
    // each side's manager, his non-player data and at +0x14 the club
    let sides = [engine + 0x904d, engine + 0x911d];
    let managers = sides.map(|side| (read_usize(side), read_usize(side + 4)));
    for side in sides {
        let club = read_usize(side + 0x14);
        if club != 0 && exe::human_manager_is_human_club(club, 0, 1, 0, 0) != 0 {
            let stand_in = exe::human_manager_get_stand_in_manager(club);
            if stand_in != 0 {
                write_usize(side, stand_in);
                write_usize(side + 4, Staff(stand_in).non_player().addr());
            }
        }
    }
    let mut state = 0;
    // ponytail: a cap, so that a state the engine never reports cannot hang the game
    for _ in 0..10_000 {
        state = exe::cm3_match_engine_run_match_steps(engine, -1);
        if state == live_match_state::FULL_TIME || state == live_match_state::MATCH_ENDED {
            break;
        }
    }
    for (side, (manager, data)) in sides.into_iter().zip(managers) {
        write_usize(side, manager);
        write_usize(side + 4, data);
    }
    let commentator = read_usize(engine + engine::COMMENTATOR);
    while commentator != 0 && exe::match_events_get_next_event(commentator, 0) != 0 {}
    state
}

#[test]
fn an_eleven_is_sorted_and_the_subs_cut_at_a_name() {
    assert_eq!(["GK", "D/DM RC", "DM C", "M C", "AM/F RLC", "F C"].map(|p| line_rank(p.as_bytes())), [0, 1, 2, 3, 4, 5]);
    let names = [b"Bos".to_vec(), b"Kok".to_vec(), b"Vos".to_vec()];
    assert_eq!(subs_line(&names, |_| true), b"Subs: Bos, Kok, Vos");
    assert_eq!(subs_line(&names, |l| l.len() <= 14), b"Subs: Bos +2");
    assert_eq!((formation_name(3), formation_name(0), formation_name(10)), ("4-4-2", "", ""));
}

#[test]
fn a_place_gets_its_ending() {
    assert_eq!([1, 2, 3, 4, 11, 22, 113].map(ordinal), ["1st", "2nd", "3rd", "4th", "11th", "22nd", "113th"]);
    assert_eq!([result_letter(2, 1), result_letter(1, 1), result_letter(0, 1)], ['W', 'D', 'L']);
}
