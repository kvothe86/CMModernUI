//! CM Challenge: the managers' league of a network game, or the career of the one manager of a
//! single player game, as a page of its own (switch `challenge`), opened by a button under the menu
//! bar. The host (a single player game's player too) works it out, a client asks for the page (key
//! 'E') and only draws it. The prizes come from the game's own staff history (hired, sacked,
//! winners, rounds reached, league finishes), so they need no typing; the file `cmchallenge.tsv`
//! next to the host's exe keeps what the game does not: seasons entered on the old site
//! (`challenge_import.py`), the RAD rows and each season's top scorer. To drop the feature: switch
//! `challenge=0`, or remove this folder and the lines `docs\challenge.md` lists.

use crate::*;

mod draw;
mod goals;
mod track;

/// A club's league place and the number of teams (for the match card).
pub(crate) unsafe fn league_place(club: usize) -> Option<(i32, i32)> {
    track::league_place(club)
}

/// A club's league row (played, won, drawn, lost, for, against, points) and league name (the
/// season review).
pub(crate) unsafe fn league_row(club: usize) -> Option<([i32; 7], Vec<u8>)> {
    track::league_row(club)
}

/// A club's whole league table (the dashboard export).
pub(crate) unsafe fn league_table(club: usize) -> Option<(i32, Vec<(usize, [i32; 7])>)> {
    track::league_table(club)
}

/// A club's squad (staff), and a season stat of a player (row 6 all senior club games: field 2
/// goals, 5 assists, 1 appearances, 0x11 average rating).
pub(crate) unsafe fn league_table_of(comp: usize) -> Option<(i32, Vec<(usize, [i32; 7])>)> {
    track::league_table_of(comp)
}
/// A running league's League object (+0x1c the division above's id, -1 for a top flight; +0x20
/// below; +0xbe promoted, +0xbf promotion play-offs, +0xc0 relegation play-offs, +0xc1 relegated,
/// as signed bytes), 0 for none.
pub(crate) unsafe fn league_object(comp: usize) -> usize {
    track::league_object(comp)
}
/// A competition's record by its id (the first dword), 0 for none.
pub(crate) unsafe fn comp_by_id(id: i32) -> usize {
    let (comps, count) = (rd::<usize>(COMPS), rd::<i32>(COMP_COUNT));
    if id < 0 || !readable(comps, 4) {
        return 0;
    }
    (0..count.clamp(0, 4000) as usize).map(|k| comps + k * COMP_SIZE).find(|&c| readable(c, COMP_SIZE) && rd::<i32>(c) == id).unwrap_or(0)
}
pub(crate) unsafe fn squad_of(club: usize) -> Vec<usize> {
    track::squad(club)
}
pub(crate) unsafe fn season_stat(staff: usize, row: i32, field: i32) -> f32 {
    track::stat(staff, row, field)
}
pub use draw::{bar_item, button_shown, close, flip, input, overlay};

/// The CM Challenge page is up (over the screen).
pub(crate) fn page_open() -> bool {
    unsafe { draw::OPEN }
}

const RULES: &[u8] = include_bytes!("rules.tsv");
/// The Dutch names of the first version: a league file that has them counts as with the new ones.
const RENAMES: &[u8] = include_bytes!("renames.tsv");
/// The game's own competition names and the family each counts for, per database (`comp_names.py`).
const TABLES: [&[u8]; 3] = [include_bytes!("comps_original.tsv"), include_bytes!("comps_cm25.tsv"), include_bytes!("comps_restructured.tsv")];
/// A league as `challenge_import.py` writes it: taken over by the first game with its managers,
/// then named after that game (`cmchallenge_<key>.tsv`), so a new game starts a league of its own.
const IMPORTED: &str = "cmchallenge.tsv";
const COMPS: usize = 0xae23d0; // the competition table, 107 bytes a row: +4 name, +0x5d nation, +0x69 reputation (i16)
const COMP_COUNT: usize = 0xae2378;
const COMP_SIZE: usize = 0x6b;
const COMP_NATION: usize = 0x5d;
const COMP_REPUTATION: usize = 0x69;
const FORMAT_NAME: usize = 0x53dba0; // database_format_staff_name(staff, out, size, style), cdecl
const TODAY: usize = 0xae2c90; // Date: i16 day of the year, i16 year
/// The first day of the year that counts for the next season: past the World Cup final, before
/// the supercups. A hiring goes by `HIRED_FROM`: after the leagues end it is the coming season's
/// (a manager hired days after his title won it at his old club); a move up to `LEFT_UNTIL` left last season's club.
const SEASON_FROM: i16 = 200;
/// The running season (the page, the spins, the RAD rows) turns on 1 July (day 181, a day later in a
/// leap year): a game starts in July, before `SEASON_FROM`, and its first season is that year's.
const RUNNING_FROM: i16 = 181;
const HIRED_FROM: i16 = 130;
const LEFT_UNTIL: i16 = 260;
const KIND_WON: u8 = 0;
const KIND_LOST_FINAL: u8 = 1;
const KIND_QUALIFIED: u8 = 3;
const KIND_KNOCKED_OUT: u8 = 4;
const KIND_CHAMPIONS: u8 = 5;
const KIND_PROMOTED: u8 = 8;
const KIND_FINISHED: u8 = 10;
const KIND_BOUGHT: u8 = 100; // +0xd the staff index, +0x1d the fee, +0x25 the other club, +0x29 job (11 a player)
const KIND_SOLD: u8 = 101;
const KIND_JOB: u8 = 0x96; // +8 the club's index, +0xd 1 hired, 0 resigned, else sacked
const HISTORY_ROWS: usize = 200; // a page's Historie rows at most

/// A line of a manager's history, as far as the prizes need it.
#[derive(Clone, Default)]
struct Fact {
    season: i32,
    kind: u8,
    comp: String, // lower case
    domestic: bool,
    top: bool, // the first division of its nation, or its main cup
    table: usize, // the competition's row
    year: i32, // the calendar year, as the competitions' result rows have it
    text: String, // the game's sentence, lower case
    nation: String, // the competition's nation as the game names it, empty for an international one
    lowest: bool,   // a league of the nation's lowest reputation (career goals)
    family: Option<usize>, // `family` of the competition, filled for the career goals
    day: i16,       // the day of `year` (0 = 1 January), for the Season tab's dates
    team: usize,    // the club or national team of the line (record +8, as the History tab shows it), 0 for none
    name: String,   // the competition's name as the game writes it
}

/// A cup's prizes by how far a club got: won, lost the final, semi final, quarter final, phase 2.
const FAMILIES: [[&str; 5]; 8] = [
    ["CL Winner", "CL Finalist", "CL Semi final", "CL Quarter final", "CL Phase 2"],
    ["UEFA Cup Winner", "UEFA Cup Finalist", "UEFA Cup Semi final", "UEFA Cup Quarter final", ""],
    ["European Supercup Winner", "", "", "", ""],
    ["Club World Cup Winner", "Club World Cup Finalist", "Club World Cup Semi final", "", ""],
    ["World Cup Winner", "World Cup Finalist", "World Cup Semi final", "World Cup Quarter final", ""],
    ["Continental tournament Winner", "Continental tournament Finalist", "Continental tournament Semi final", "", ""],
    ["Cup winner", "Cup finalist", "", "", ""],
    ["National Supercup", "", "", "", ""],
];

/// The table of the database that is loaded (index of `TABLES`): the one that knows most of the
/// game's competition names, chosen when a game is read (`use_game`).
static mut TABLE: usize = 0;

/// What a database's table says of a name (lower case): None when it is not listed, else the
/// family or None for a name that counts for nothing.
fn listed(table: usize, comp: &str) -> Option<Option<usize>> {
    let text = latin1(TABLES[table]);
    text.lines().filter(|l| !l.starts_with('#')).find_map(|l| {
        let (name, family) = l.split_once('\t')?;
        (name.to_lowercase() == comp).then(|| family.trim().parse().ok())
    })
}

/// The database a game runs on: the table that knows most of the competitions in it.
unsafe fn best_table() -> usize {
    let (comps, count) = (rd::<usize>(COMPS), rd::<i32>(COMP_COUNT));
    if count <= 0 || !readable(comps, count as usize * COMP_SIZE) {
        return 0;
    }
    let names: Vec<String> = (0..count as usize).map(|k| latin1(&game_text(comps + k * COMP_SIZE + 4, 51)).to_lowercase()).collect();
    (0..TABLES.len()).max_by_key(|&t| (names.iter().filter(|n| listed(t, n).is_some()).count(), usize::MAX - t)).unwrap_or(0)
}

fn family(comp: &str, domestic: bool, top: bool) -> Option<usize> {
    family_in(unsafe { TABLE }, comp, domestic, top)
}

/// The row of `FAMILIES` a competition is in, by its name: the database's table where it knows
/// the name, else the words (a data update's or an edited database's names): None for what the
/// rules give nothing for. Of a nation's cups only the main one counts: the old site has no
/// Scottish League or Challenge Cup.
fn family_in(table: usize, comp: &str, domestic: bool, top: bool) -> Option<usize> {
    if let Some(known) = listed(table, comp) {
        return known;
    }
    let has = |words: &[&str]| words.iter().any(|w| comp.contains(w));
    if domestic {
        return if has(&["super", "shield", "schaal", "trophy", "supertaca"]) { Some(7) } else { top.then_some(6) };
    }
    match () {
        _ if has(&["african", "asian", "concacaf", "cis ", "afro", "arab", "oceania", "american"]) && !has(&["nations", "asian cup", "gold cup", "copa america"]) => None,
        _ if has(&["european champions cup", "uefa champions", "champions league"]) => Some(0),
        _ if has(&["uefa cup", "europa league"]) => Some(1),
        _ if has(&["european super", "uefa super"]) => Some(2),
        _ if has(&["club world", "world club", "intercontinental"]) => Some(3),
        _ if has(&["world cup"]) => Some(4),
        _ if has(&["european championship", "copa america", "nations", "asian cup", "gold cup"]) => Some(5),
        _ => None,
    }
}

/// How far a line says a club got, an index of a `FAMILIES` row.
fn stage(f: &Fact) -> Option<usize> {
    match f.kind {
        KIND_WON => Some(0),
        KIND_LOST_FINAL => Some(1),
        KIND_QUALIFIED | KIND_KNOCKED_OUT if f.text.contains("semi final") => Some(2),
        KIND_QUALIFIED | KIND_KNOCKED_OUT if f.text.contains("quarter final") => Some(3),
        KIND_QUALIFIED | KIND_KNOCKED_OUT if f.text.contains("phase 2") => Some(4),
        _ => None,
    }
}

/// A season's prizes from a manager's history lines of that season: of a cup only the furthest
/// round, of a league the title or the place, promotion only without the title.
fn prizes(facts: &[Fact]) -> Vec<String> {
    prizes_with(facts).into_iter().map(|p| p.0).collect()
}

/// `prizes`, each with the line it came from (an index of `facts`), for the Season tab's
/// competition, team and date.
fn prizes_with(facts: &[Fact]) -> Vec<(String, Option<usize>)> {
    let mut best = [None::<(usize, usize)>; FAMILIES.len()];
    let mut out: Vec<(String, Option<usize>)> = Vec::new();
    let has = |out: &Vec<(String, Option<usize>)>, item: &str| out.iter().any(|i| i.0 == item);
    for (k, f) in facts.iter().enumerate() {
        if let (Some(fam), Some(s)) = (family(&f.comp, f.domestic, f.top), stage(f)) {
            best[fam] = Some(best[fam].map_or((s, k), |b| if s < b.0 { (s, k) } else { b }));
        }
        if f.kind == KIND_CHAMPIONS {
            out.push((if f.top { "Champion" } else { "Lower league champion" }.to_string(), Some(k)));
        }
        // (a lower league won by a group or a play-off has no champions line)
        if f.kind == KIND_FINISHED && !f.top && f.text.contains("finished 1st") && !has(&out, "Lower league champion") {
            out.push(("Lower league champion".to_string(), Some(k)));
        }
        if f.kind == KIND_FINISHED && f.top {
            for (place, item) in [("finished 2nd", "2nd place"), ("finished 3rd", "3rd place")] {
                if f.text.contains(place) {
                    out.push((item.to_string(), Some(k)));
                }
            }
        }
    }
    if let Some(k) = facts.iter().position(|f| f.kind == KIND_PROMOTED).filter(|_| !has(&out, "Lower league champion")) {
        out.push(("Lower league promotion".to_string(), Some(k)));
    }
    for (fam, s) in best.iter().enumerate() {
        if let Some((item, k)) = s.map(|s| (FAMILIES[fam][s.0], s.1)).filter(|i| !i.0.is_empty()) {
            out.push((item.to_string(), Some(k)));
        }
    }
    out
}

/// What the Season tab shows under a prize: the competition, the team that won it and the day
/// ("Africa Cup of Nations - Ghana - 11 Feb 2034"). A World Cup or continental tournament is the
/// national team's, the rest the club's. No ';', '|' or tab: the page's separators.
fn prize_detail(f: &Fact, club: &str, nation_team: &str) -> String {
    let national = matches!(family(&f.comp, f.domestic, f.top), Some(4 | 5)) && !nation_team.is_empty();
    // (the line's own team first: Congo's Cup of Nations of 2022 is not England's, the manager's now)
    let own = if f.team != 0 { unsafe { latin1(&game_text(f.team + 4, 51)).to_string() } } else { String::new() };
    let team = if !own.is_empty() { own.as_str() } else if national { nation_team } else { club };
    let date = crate::coach::day_text(f.year * 366 + f.day as i32);
    [f.name.as_str(), team, date.as_str()].iter().filter(|s| !s.is_empty()).map(|s| s.replace([';', '|', '\t'], " ")).collect::<Vec<_>>().join(" - ")
}

/// Two spellings of a club: the old site's "AC Milan" and the game's "Milan".
fn same_club(a: &str, b: &str) -> bool {
    let plain = |s: &str| s.chars().filter(|c| c.is_alphanumeric() && c.is_ascii()).collect::<String>().to_lowercase();
    let (a, b) = (plain(a), plain(b));
    !a.is_empty() && !b.is_empty() && (a.contains(&b) || b.contains(&a))
}

/// A club name's words, accents dropped and the club-kind words left out ("FC Twente": twente).
fn club_words(s: &str) -> Vec<String> {
    const KINDS: [&str; 16] = ["fc", "ac", "sc", "cf", "sk", "fk", "cd", "sv", "afc", "as", "ss", "us", "bk", "club", "de", "the"];
    let fold = |c: char| match c {
        'à'..='å' | 'À'..='Å' => 'a',
        'ç' | 'Ç' | 'ć' | 'č' => 'c',
        'è'..='ë' | 'È'..='Ë' => 'e',
        'ì'..='ï' | 'Ì'..='Ï' | 'ı' => 'i',
        'ñ' | 'Ñ' => 'n',
        'ò'..='ö' | 'ø' | 'Ò'..='Ö' | 'Ø' => 'o',
        'ù'..='ü' | 'Ù'..='Ü' => 'u',
        'ş' | 'š' => 's',
        'ğ' => 'g',
        c => c.to_ascii_lowercase(),
    };
    s.chars().map(fold).collect::<String>().split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty() && !KINDS.contains(w)).map(str::to_string).collect()
}

/// What a season typed on the site won, from the game's competitions' winners (comp::HISTORY rows:
/// +4 the competition, +8 the year, +0xa the winner): a line under each trophy, "UEFA Champions
/// League - Fenerbahçe SK - 2031", empty where no row fits (finals lost, places: the game keeps
/// only winners there). The user's wish of 2026-11-06. `club` the club, `nation` the national team
/// he manages (a World Cup or continental tournament is its), `year` the season's first year.
unsafe fn won_details(items: &[String], club: usize, nation: usize, year: i32) -> Vec<String> {
    let (base, count) = (rd::<usize>(comp::HISTORY), rd::<i32>(comp::HISTORY_COUNT));
    let rows: Vec<(usize, i32, usize)> = if count > 0 && readable(base, count as usize * 26) {
        (0..count as usize).map(|k| base + k * 26).map(|r| (rd::<usize>(r + 4), rd::<i16>(r + 8) as i32, rd::<usize>(r + 0xa))).filter(|r| r.0 != 0 && (r.1 == year || r.1 == year + 1)).collect()
    } else {
        Vec::new()
    };
    let name = |c: usize| latin1(&game_text(c + 4, 51)).to_string();
    items.iter().map(|item| {
        let kind = |comp: usize| -> bool {
            let comp_name = name(comp).to_lowercase();
            let nation = rd::<usize>(comp + COMP_NATION);
            let domestic = nation != 0 && nation != usize::MAX - 1;
            match item.as_str() {
                "Champion" => !is_cup(comp) && first_division(comp) && family(&comp_name, true, false) != Some(7),
                "Lower league champion" => !is_cup(comp) && !first_division(comp) && family(&comp_name, true, false) != Some(7),
                _ => FAMILIES.iter().position(|f| f[0] == item).is_some_and(|fam| family(&comp_name, domestic, is_cup(comp) && first_division_cup(comp)) == Some(fam)),
            }
        };
        let team = if matches!(item.as_str(), "World Cup Winner" | "Continental tournament Winner") { nation } else { club };
        // (a supercup is played at the season's start, the rest end it: the later year first)
        let order = if item == "National Supercup" || item == "European Supercup Winner" { [year, year + 1] } else { [year + 1, year] };
        order.iter().find_map(|&y| rows.iter().find(|r| r.1 == y && r.2 == team && team != 0 && kind(r.0))).map_or(String::new(), |r| format!("{} - {} - {}", name(r.0), name(team), r.1).replace([';', '|', '\t'], " "))
    }).collect()
}

/// The competitions `club` won in the season starting `year`, by the game's winners (comp::HISTORY
/// as `won_details`): a league or cup by the year it ends, a supercup (played at the start) by the
/// year it starts. The season card's Honours (user 2026-11-09), challenge switch or not.
pub(crate) unsafe fn trophies_won(club: usize, year: i32) -> Vec<Vec<u8>> {
    use_game();
    let (base, count) = (rd::<usize>(comp::HISTORY), rd::<i32>(comp::HISTORY_COUNT));
    if club == 0 || count <= 0 || !readable(base, count as usize * 26) {
        return Vec::new();
    }
    let mut out: Vec<Vec<u8>> = Vec::new();
    for r in (0..count as usize).map(|k| base + k * 26) {
        let (comp, y, winner) = (rd::<usize>(r + 4), rd::<i16>(r + 8) as i32, rd::<usize>(r + 0xa));
        if comp == 0 || winner != club || !readable(comp, COMP_SIZE) {
            continue;
        }
        let name = game_text(comp + 4, 51);
        let nation = rd::<usize>(comp + COMP_NATION);
        let domestic = nation != 0 && nation != usize::MAX - 1;
        // (families 2 and 7: the European and the national supercups)
        let supercup = matches!(family(&latin1(&name).to_lowercase(), domestic, false), Some(2 | 7));
        if y == if supercup { year } else { year + 1 } && !out.contains(&name) {
            out.push(name);
        }
    }
    out
}

/// A nation's main cup: no cup of the nation has a higher reputation (as `facts_of` decides `top`).
unsafe fn first_division_cup(comp: usize) -> bool {
    let (comps, count) = (rd::<usize>(COMPS), rd::<i32>(COMP_COUNT));
    count > 0 && readable(comps, count as usize * COMP_SIZE) && (0..count as usize).map(|k| comps + k * COMP_SIZE).filter(|&c| rd::<usize>(c + COMP_NATION) == rd::<usize>(comp + COMP_NATION) && is_cup(c)).all(|c| rd::<i16>(c + COMP_REPUTATION) <= rd::<i16>(comp + COMP_REPUTATION))
}

/// The game's club record of that exact name, 0 none (asked once a name).
unsafe fn club_by_name(name: &str) -> usize {
    static mut KNOWN: Option<std::collections::HashMap<String, usize>> = None;
    #[allow(static_mut_refs)]
    let known = KNOWN.get_or_insert_with(Default::default);
    if let Some(&c) = known.get(name) {
        return c;
    }
    let (table, count) = (rd::<usize>(CLUB_TABLE), rd::<i32>(CLUB_COUNT));
    let found = if count > 0 && readable(table, count as usize * CLUB_SIZE) {
        (0..count as usize).map(|k| table + k * CLUB_SIZE).find(|&c| latin1(&game_text(c + 4, 51)) == name).unwrap_or(0)
    } else {
        0
    };
    known.insert(name.to_string(), found);
    found
}

/// One club by two spellings: every word of the shorter name is a word of the other ("FC Twente",
/// "Twente Enschede FC"; "AC Milan", "Milan").
fn same_team(a: &str, b: &str) -> bool {
    let (a, b) = (club_words(a), club_words(b));
    let (short, long) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    !short.is_empty() && short.iter().all(|w| long.contains(w))
}

/// The game's own name for a club the site spells its own way, so the page shows the game's name
/// and its crest (user, 2026-11-06: a friend's "FC Twente" had none). The name itself when the crests
/// know it or no club of the game matches; asked once a name.
unsafe fn game_club(name: &str) -> String {
    static mut KNOWN: Option<std::collections::HashMap<String, String>> = None;
    #[allow(static_mut_refs)]
    let known = KNOWN.get_or_insert_with(Default::default);
    if let Some(n) = known.get(name) {
        return n.clone();
    }
    let found = if name.is_empty() || crest_pixels(name.as_bytes()).is_some() {
        name.to_string()
    } else {
        let (table, count) = (rd::<usize>(CLUB_TABLE), rd::<i32>(CLUB_COUNT));
        let names: Vec<String> = if count > 0 && readable(table, count as usize * CLUB_SIZE) {
            (0..count as usize).map(|k| latin1(&game_text(table + k * CLUB_SIZE + 4, 51)).to_string()).filter(|n| same_team(name, n)).collect()
        } else {
            Vec::new()
        };
        // (fewest words beyond the site's first, so "Fenerbahce" is the club and not its U19; then a
        // crest, then the shortest name)
        let extra = |n: &String| club_words(n).len().abs_diff(club_words(name).len());
        names.iter().min_by_key(|n| (extra(n), crest_pixels(n.as_bytes()).is_none(), n.len())).cloned().unwrap_or_else(|| name.to_string())
    };
    known.insert(name.to_string(), found.clone());
    found
}

#[cfg(test)]
#[test]
fn site_names_meet_game_names() {
    assert!(same_team("FC Twente", "Twente Enschede FC"));
    assert!(same_team("AC Milan", "Milan"));
    assert!(same_team("Fenerbahçe SK", "Fenerbahce"));
    assert!(!same_team("FC Twente", "FC Utrecht"));
    assert!(!same_team("FC", "AC"));
}

/// The fifth season running at a club counts once (`clubs`: a manager's by season).
fn loyalty(clubs: &[String], k: usize) -> Option<&'static str> {
    (clubs[..k].iter().rev().take_while(|c| same_club(c, &clubs[k])).count() == 4).then_some("5+ seasons (loyalty)")
}

/// A line of a manager's jobs: a date, the club (a national team's left out).
#[derive(Clone, Copy)]
struct Job {
    year: i32,
    day: i16,
    club: usize,
    hired: bool,
}

/// What leaving a club costs, by season: by the time really there, so hired in April and gone the
/// next June is one season.
fn moves(jobs: &[Job]) -> Vec<(i32, &'static str)> {
    let mut out = Vec::new();
    let mut spell: Option<Job> = None;
    for j in jobs {
        if let Some(s) = spell.filter(|s| s.club != j.club || !j.hired) {
            let days = (j.year - s.year) * 365 + (j.day - s.day) as i32;
            let season = if j.day < LEFT_UNTIL { j.year - 1 } else { j.year };
            match (days + 100) / 365 {
                0 | 1 => out.push((season, "Left after 1 season")),
                2 => out.push((season, "Left after 2 seasons")),
                _ => {}
            }
        }
        spell = if !j.hired { None } else { spell.filter(|s| s.club == j.club).or(Some(*j)) };
    }
    out
}

#[derive(Clone, Default)]
struct Season {
    name: String,
    year: i32,
    club: String,
    scorer: String,
    goals: String,
    rating: String,
    items: Vec<String>,
    details: Vec<String>, // a line under each item (Season tab), only for seasons the game worked out; not saved
}

#[derive(Clone, Default)]
struct Rad {
    id: u32,
    name: String,
    year: i32,
    points: i32,
    done: bool,
    text: String,
    state: u8,          // what the game says so far: `track::OPEN`, `GOOD`, `BAD`
    value: Option<i32>, // the last reading; None: the game never judged this row
    note: String,
    manual: bool, // the host set `done` himself: the game leaves it alone
    closed: bool, // the season is over and `done` is settled
}

/// A career goal a manager picked: the season he picked it, its country (the three that ask one),
/// the season the host ticked it off (0: not).
#[derive(Clone, Default)]
struct Mark {
    name: String,
    goal: String,
    picked: i32,
    country: String,
    done: i32,
}

#[derive(Default)]
struct League {
    seasons: Vec<Season>,
    rads: Vec<Rad>,
    goals: Vec<(String, String, i32)>, // the career goals: category, text, points
    marks: Vec<Mark>,
    leaders: Vec<(String, i32, [bool; 3])>, // a manager's season: first division top scorer, assists, average in his squad (last reading)
    stats: Vec<(String, i32, String, i32)>, // a manager's season: a career goal's reading by name (`track::read_career`)
    points: Vec<(String, i32, bool)>, // item, points, a trophy
    prizes: Vec<(String, String, i32, bool)>, // the same with their category, for the Regels page
    ranks: Vec<(String, i32)>,
    tasks: Vec<(String, String, i32, String)>, // category, text, points, sub-category
    /// The host's last spin as three wheels (draw.rs turns them): category, its sub-categories,
    /// their challenges; each wheel's segments (label, how many of the pool stand behind it), the
    /// one landed on and where in it (per mille). Not saved.
    spun: Vec<(Vec<(String, usize)>, usize, u32)>,
    archived: Vec<String>, // challenges kept for old rows, never drawn again (the RAD review, 2026-11-06)
    best: Vec<(String, i32, i32)>,     // a manager's best player on 1 January: name, season, staff index
    notes: Vec<String>, // the rule book's lines on how the RAD challenges count (rules.tsv `X`)
}

impl League {
    fn parse(rules: &str, file: &str) -> League {
        let mut l = League::default();
        let renames = latin1(RENAMES);
        // (a name of the Dutch first version, as the new one; only a league file has such, the rules the new)
        let english = |s: &str| renames.lines().find_map(|r| r.split_once('\t').filter(|p| p.0 == s)).map_or(s.to_string(), |p| p.1.to_string());
        for line in rules.lines().chain(file.lines()) {
            let c: Vec<&str> = line.split('\t').collect();
            let number = |k: usize| c.get(k).and_then(|s| s.trim().parse::<i32>().ok()).unwrap_or(0);
            let text = |k: usize| c.get(k).copied().unwrap_or("").to_string();
            match c[0] {
                "P" => {
                    l.points.push((text(2), number(3), number(4) != 0));
                    l.prizes.push((text(1), text(2), number(3), number(4) != 0));
                }
                // (a reading was written as G at first, the rank's letter: five fields tell it apart)
                "G" if c.len() < 5 => l.ranks.push((text(1), number(2))),
                "C" => {
                    l.tasks.push((text(1), text(2), number(3), text(5)));
                    if number(4) != 0 {
                        l.archived.push(text(2));
                    }
                }
                "Q" => l.goals.push((text(1), text(2), number(3))),
                "X" => l.notes.push(text(1)),
                "W" => l.marks.push(Mark { name: text(1), goal: text(2), picked: number(3), country: text(4), done: number(5) }),
                "E" => l.leaders.push((text(1), number(2), [number(3) != 0, number(4) != 0, number(5) != 0])),
                "V" | "G" => l.stats.push((text(1), number(2), text(3), number(4))),
                "S" => l.seasons.push(Season {
                    name: text(1),
                    year: number(2),
                    club: text(3),
                    scorer: text(4),
                    goals: text(5),
                    rating: text(6),
                    items: text(7).split('|').filter(|i| !i.is_empty()).map(english).collect(),
                    details: Vec::new(),
                }),
                "R" => l.rads.push(Rad {
                    id: number(1) as u32,
                    name: text(2),
                    year: number(3),
                    points: number(4),
                    done: number(5) != 0,
                    text: english(&text(6)),
                    state: number(7) as u8,
                    value: c.get(8).and_then(|s| s.parse().ok()),
                    // ("1 / 3 aankopen": the unit is the words after the limit)
                    note: match text(9).splitn(4, ' ').collect::<Vec<_>>()[..] {
                        [a, b, n, unit] if b == "/" => format!("{a} {b} {n} {}", english(unit)),
                        _ => text(9),
                    },
                    manual: number(10) != 0,
                    closed: number(11) != 0,
                }),
                "B" => l.best.push((text(1), number(2), number(3))),
                _ => {}
            }
        }
        l.ranks.sort_by_key(|r| r.1);
        l
    }

    /// The file: the rules stay in the DLL.
    fn lines(&self) -> String {
        let mut out = String::new();
        for s in &self.seasons {
            out += &format!("S\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n", s.name, s.year, s.club, scorer_name(&s.scorer), s.goals, s.rating, s.items.join("|"));
        }
        for r in &self.rads {
            let value = r.value.map_or(String::new(), |v| v.to_string());
            out += &format!("R\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{value}\t{}\t{}\t{}\n", r.id, r.name, r.year, r.points, r.done as i32, r.text, r.state, r.note, r.manual as i32, r.closed as i32);
        }
        for b in &self.best {
            out += &format!("B\t{}\t{}\t{}\n", b.0, b.1, b.2);
        }
        for m in &self.marks {
            out += &format!("W\t{}\t{}\t{}\t{}\t{}\n", m.name, m.goal, m.picked, m.country, m.done);
        }
        for (name, year, held) in &self.leaders {
            out += &format!("E\t{name}\t{year}\t{}\t{}\t{}\n", held[0] as i32, held[1] as i32, held[2] as i32);
        }
        for (name, year, key, value) in &self.stats {
            out += &format!("V\t{name}\t{year}\t{key}\t{value}\n");
        }
        out
    }

    /// A career goal's reading of a manager's season.
    fn stat(&self, name: &str, year: i32, key: &str) -> Option<i32> {
        self.stats.iter().find(|s| s.1 == year && s.2 == key && same_manager(&s.0, name)).map(|s| s.3)
    }

    /// Sets it; whether it changed.
    fn set_stat(&mut self, name: &str, year: i32, key: &str, value: i32) -> bool {
        match self.stats.iter_mut().find(|s| s.1 == year && s.2 == key && same_manager(&s.0, name)) {
            Some(s) if s.3 == value => false,
            Some(s) => {
                s.3 = value;
                true
            }
            None => {
                self.stats.push((name.to_string(), year, key.to_string(), value));
                true
            }
        }
    }

    /// Whether a manager's goals can still change: before his first pick and in its season.
    fn picking(&self, name: &str, now: i32) -> bool {
        self.marks.iter().filter(|m| same_manager(&m.name, name)).map(|m| m.picked).min().is_none_or(|y| y == now)
    }

    /// The host picks a goal for a manager, or drops it, while his goals can change: ten at most.
    fn pick(&mut self, name: &str, goal: &str, now: i32) -> bool {
        if !self.picking(name, now) {
            return false;
        }
        let before = self.marks.len();
        self.marks.retain(|m| !(same_manager(&m.name, name) && m.goal == goal));
        if self.marks.len() == before && self.marks.iter().filter(|m| same_manager(&m.name, name)).count() < goals::PICKS {
            self.marks.push(Mark { name: name.to_string(), goal: goal.to_string(), picked: now, ..Default::default() });
        }
        true
    }

    fn item_points(&self, items: &[String]) -> i32 {
        items.iter().filter_map(|i| self.points.iter().find(|p| p.0 == *i)).map(|p| p.1).sum()
    }

    fn rad_points(&self, name: &str, year: Option<i32>) -> i32 {
        self.rads.iter().filter(|r| r.done && same_manager(&r.name, name) && year.is_none_or(|y| y == r.year)).map(|r| r.points).sum()
    }

    fn trophies(&self, items: &[String]) -> usize {
        items.iter().filter(|i| self.points.iter().any(|p| p.0 == **i && p.2)).count()
    }

    /// Rank, its next bound and the % of the way there, as the site's getRank.
    fn rank(&self, points: i32) -> (String, i32, i32) {
        let k = self.ranks.iter().rposition(|r| points >= r.1);
        let (name, low) = k.map_or(("Beginner".to_string(), 0), |k| self.ranks[k].clone());
        let high = self.ranks.get(k.map_or(0, |k| k + 1)).map_or(low, |r| r.1);
        (name, high, if high > low { ((points - low) * 100 / (high - low)).clamp(0, 100) } else { 100 })
    }

    /// A new RAD row, by the site's rules: no second challenge of a category in a season, none
    /// the manager had before while his category has others left, none another manager has this
    /// season. Which of those by `pick`, a random number.
    fn roll(&mut self, name: &str, year: i32, pick: usize) -> bool {
        self.spun.clear();
        let mine: Vec<&Rad> = self.rads.iter().filter(|r| r.name == name).collect();
        let category = |text: &str| self.tasks.iter().find(|t| t.1 == text).map(|t| t.0.clone());
        let used: Vec<String> = mine.iter().filter(|r| r.year == year).filter_map(|r| category(&r.text)).collect();
        let others: Vec<&str> = self.rads.iter().filter(|r| r.year == year).map(|r| r.text.as_str()).collect();
        type Task = (String, String, i32, String);
        let mut pool: Vec<&Task> = Vec::new();
        let live = |t: &&Task| !self.archived.contains(&t.1);
        let mut cats: Vec<&String> = self.tasks.iter().filter(live).map(|t| &t.0).collect();
        cats.dedup();
        for cat in cats.into_iter().filter(|c| !used.contains(c)) {
            let all: Vec<&Task> = self.tasks.iter().filter(live).filter(|t| t.0 == *cat).collect();
            let fresh: Vec<&Task> = all.iter().copied().filter(|t| !mine.iter().any(|r| r.text == t.1)).collect();
            pool.extend((if fresh.is_empty() { all } else { fresh }).into_iter().filter(|t| !others.contains(&t.1.as_str())));
        }
        let Some(&t) = pool.get(pick % pool.len().max(1)) else { return false };
        // the wheels: one pick over the pool is one pick per wheel with each segment weighing the
        // challenges behind it, so every challenge stays as likely as before (user 2026-11-21)
        // (a challenge without a sub-category stands under its category's name)
        let sub = |x: &Task| if x.3.is_empty() { x.0.clone() } else { x.3.clone() };
        let wheel = |of: Vec<String>, at: &str, k: u32| {
            let mut segs: Vec<(String, usize)> = Vec::new();
            for s in of {
                match segs.iter_mut().find(|g| g.0 == s) {
                    Some(g) => g.1 += 1,
                    None => segs.push((s, 1)),
                }
            }
            let landed = segs.iter().position(|g| g.0 == at).unwrap_or(0);
            (segs, landed, (pick as u32 / (7 + 13 * k)) % 600 + 200)
        };
        let spun = vec![
            wheel(pool.iter().map(|x| x.0.clone()).collect(), &t.0, 0),
            wheel(pool.iter().filter(|x| x.0 == t.0).map(|x| sub(x)).collect(), &sub(t), 1),
            wheel(pool.iter().filter(|x| x.0 == t.0 && sub(x) == sub(t)).map(|x| x.1.clone()).collect(), &t.1, 2),
        ];
        let (text, points, id) = (t.1.clone(), t.2, self.rads.iter().map(|r| r.id).max().unwrap_or(0) + 1);
        self.spun = spun;
        self.rads.push(Rad { id, name: name.to_string(), year, points, text, ..Default::default() });
        true
    }
}

/// The name a line of the file goes by: "Ann" for "Ann Smith".
fn same_manager(file_name: &str, game_name: &str) -> bool {
    let first = |s: &str| s.split_whitespace().next().unwrap_or("").to_lowercase();
    first(file_name) == first(game_name)
}

static mut LEAGUE: Option<League> = None;
static mut FILE: String = String::new(); // this game's file, empty until `use_game`

/// The rules file the editor writes (`ui\challenge_editor.html`, user 2026-11-21), in the game
/// folder: when it is there the host's rules are its, else the built-in ones. Read at each game
/// load. A challenge text the game does not know (`track::rule` None) is the host's to tick.
const RULES_FILE: &str = "cmui_rules.tsv";

fn rules_text() -> String {
    match std::fs::read(RULES_FILE) {
        Ok(own) if !own.is_empty() => latin1(&own).into_owned(),
        _ => latin1(RULES).into_owned(),
    }
}

#[allow(static_mut_refs)]
fn league() -> &'static mut League {
    unsafe { LEAGUE.get_or_insert_with(|| League::parse(&rules_text(), "")) }
}

/// A league's file belongs to a game with these managers: a line of it names one of them.
fn belongs(file: &str, names: &[String]) -> bool {
    file.lines().any(|l| {
        let name = l.split('\t').nth(if l.starts_with("R\t") { 2 } else { 1 });
        name.is_some_and(|f| names.iter().any(|n| same_manager(f, n)))
    })
}

/// A number for a game: the first manager and how he started, which no later manager changes.
// ponytail: the same friends at the same clubs from the same day share a league; rename the file
fn game_key(name: &str, year: i32, day: i16, club: usize) -> u32 {
    format!("{name} {year} {day} {club}").bytes().fold(0x811c9dc5u32, |h, b| (h ^ b as u32).wrapping_mul(0x01000193))
}

/// The loaded game's number, as its league file has it (`cmchallenge_<n>.tsv`), for other files
/// kept per game (`diary`); None before a human manager has a first job.
pub(crate) unsafe fn game_number() -> Option<u32> {
    let humans = humans();
    let (first, name) = humans.last()?;
    let j = facts_of(*first).1.first().map(|j| (j.year, j.day, j.club - rd::<usize>(CLUB_TABLE)))?;
    Some(game_key(name, j.0, j.1, j.2))
}

/// Every human manager's game number, the first manager's (`game_number`) first. A network game's
/// human list changes as managers join (a friend's manager counted human only once he was in), so
/// the first manager, and with him the number, can change mid-game (user 2026-11-26).
pub(crate) unsafe fn game_numbers() -> Vec<u32> {
    let base = rd::<usize>(CLUB_TABLE);
    humans()
        .iter()
        .rev()
        .filter_map(|(s, name)| facts_of(*s).1.first().map(|j| game_key(name, j.year, j.day, j.club - base)))
        .collect()
}

/// The human managers: staff record, name.
pub(crate) unsafe fn human_list() -> Vec<(usize, String)> {
    humans()
}

/// The league of the game that is loaded: read when the game changes.
#[allow(static_mut_refs)]
unsafe fn use_game() {
    let humans = humans();
    let Some((first, name)) = humans.last() else { return };
    let start = facts_of(*first).1.first().map_or((0, 0, 0), |j| (j.year, j.day, j.club - rd::<usize>(CLUB_TABLE)));
    if start.0 > 0 {
        START_SEASON = start_season(start.1, start.0);
    }
    let file = crate::tidy::path("cmchallenge", game_key(name, start.0, start.1, start.2), "tsv");
    if file == FILE {
        return;
    }
    let names: Vec<String> = humans.iter().map(|h| h.1.clone()).collect();
    // (the friends' league is for a game of friends: a single player game of one of them leaves it)
    // (and not a game of the same friends that is still before the league's seasons: luton1, in
    // 2025, took the imported league with seasons up to 2032 by the first names alone)
    let year = rd::<i16>(TODAY + 2) as i32;
    let fits = |t: &str| belongs(t, &names) && t.lines().filter_map(|l| l.strip_prefix("S\t")?.split('\t').nth(1)?.parse::<i32>().ok()).all(|y| y <= year + 1);
    if humans.len() >= 2 && !std::path::Path::new(&file).exists() && std::fs::read(IMPORTED).is_ok_and(|t| fits(&latin1(&t))) {
        let _ = std::fs::rename(IMPORTED, &file);
    }
    // (a game without a file yet, a single player's first opening or a save from before: the rules
    // alone, results from the save's history, the file made at the first change)
    LEAGUE = Some(League::parse(&rules_text(), &latin1(&std::fs::read(&file).unwrap_or_default())));
    TABLE = best_table();
    log(&format!("challenge: league file {file}, rules {}", if std::path::Path::new(RULES_FILE).exists() { RULES_FILE } else { "built in" }));
    FILE = file;
}

#[allow(static_mut_refs)]
fn save() {
    unsafe {
        if FILE.is_empty() {
            return;
        }
        let temp = format!("{FILE}.tmp");
        if std::fs::write(&temp, to_latin1(&league().lines())).is_ok() {
            let _ = std::fs::rename(&temp, &FILE);
        }
    }
}

/// A game with a manager in it: a client's, a host's or a single player's. Network or not, the page
/// is the same; with one manager it is his career.
unsafe fn game_on() -> bool {
    remote::CLIENT || !human_staff().is_empty()
}

/// The human managers' staff records: the end of the staff table, +0x5f set.
unsafe fn human_staff() -> Vec<usize> {
    let (base, count) = (rd::<usize>(STAFF_TABLE), rd::<i32>(STAFF_COUNT));
    (1..=16.min(count)).map(|k| base + (count - k) as usize * 0x6e).filter(|&s| readable(s, 0x6e) && rd::<u8>(s + 0x5f) == 1).collect()
}

unsafe fn humans() -> Vec<(usize, String)> {
    let name = |s: usize| {
        let mut buf = [0u8; 200];
        game::<extern "C" fn(usize, *mut u8, i16, u8)>(FORMAT_NAME)(s, buf.as_mut_ptr(), 200, 1);
        buffer_text(&buf)
    };
    human_staff().into_iter().map(|s| (s, name(s))).collect()
}

/// The club a manager was last hired at (his job history), 0 for none: what a manager out of work
/// still follows (the Ceefax index's leagues).
pub unsafe fn last_club(staff: usize) -> usize {
    facts_of(staff).1.iter().rev().find(|j| j.hired).map_or(0, |j| j.club)
}

/// A manager's history, oldest first, and his jobs at clubs.
unsafe fn facts_of(staff: usize) -> (Vec<Fact>, Vec<Job>) {
    let (mut facts, mut jobs) = (Vec::new(), Vec::new());
    let records = rd::<usize>(history::STAFF_RECORDS);
    if !mapped(records, 4) {
        return (facts, jobs);
    }
    let (comps, comp_count) = (rd::<usize>(COMPS), rd::<i32>(COMP_COUNT));
    // (the highest reputation of a nation's competitions is its first division's; of its cups,
    // by name, the main cup's)
    let cup = |c: usize| is_cup(c);
    let top_of = |comp: usize| (0..comp_count as usize).map(|k| comps + k * COMP_SIZE).filter(|&c| rd::<usize>(c + COMP_NATION) == rd::<usize>(comp + COMP_NATION) && (!cup(comp) || cup(c))).all(|c| rd::<i16>(c + COMP_REPUTATION) <= rd::<i16>(comp + COMP_REPUTATION));
    // ponytail: the lowest playable division is the league of the lowest reputation; a database with reserve leagues would need a list
    // ("Turkish Lower Division": every nation's catch-all for clubs outside its leagues, played by no one)
    let league = |c: usize| {
        let name = latin1(&game_text(c + 4, 51)).to_lowercase();
        !cup(c) && !name.contains("lower division") && family(&name, true, false) != Some(7)
    };
    let below = |comp: usize| (0..comp_count as usize).map(|k| comps + k * COMP_SIZE).find(|&c| rd::<usize>(c + COMP_NATION) == rd::<usize>(comp + COMP_NATION) && league(c) && rd::<i16>(c + COMP_REPUTATION) < rd::<i16>(comp + COMP_REPUTATION));
    let lowest_of = |comp: usize| league(comp) && below(comp).is_none();
    let list = game::<extern "thiscall" fn(usize, usize, u32) -> usize>(history::STAFF_LIST)(records, staff, 0);
    for item in history::newest(list).into_iter().rev() {
        let (day, year, kind) = (rd::<i16>(item), rd::<i16>(item + 2) as i32, rd::<u8>(item + 0xc));
        let season = season_from(day, year, SEASON_FROM);
        if kind == KIND_JOB {
            let (club, hired) = (rd::<i32>(item + 8), rd::<u8>(item + 0xd) == 1);
            if trace() {
                log(&format!("challenge job {staff:#x} day {day} {year} club {club} hired {hired}: {}", latin1(&history::sentence(records, item))));
            }
            if (0..rd::<i32>(CLUB_COUNT)).contains(&club) {
                let club = rd::<usize>(CLUB_TABLE) + club as usize * CLUB_SIZE;
                if !national_team(club) {
                    jobs.push(Job { year, day, club, hired });
                }
            }
            continue;
        }
        if ![KIND_WON, KIND_LOST_FINAL, KIND_QUALIFIED, KIND_KNOCKED_OUT, KIND_CHAMPIONS, KIND_PROMOTED, KIND_FINISHED].contains(&kind) {
            continue;
        }
        let index = rd::<i32>(item + 0xd);
        if !(0..comp_count).contains(&index) {
            continue;
        }
        let comp = comps + index as usize * COMP_SIZE;
        let nation = rd::<usize>(comp + COMP_NATION);
        if trace() {
            let under = below(comp).map_or(String::new(), |c| format!(" below {} ({})", latin1(&game_text(c + 4, 51)), rd::<i16>(c + COMP_REPUTATION)));
            log(&format!("challenge fact {staff:#x} day {day} {year} kind {kind} comp {comp:#x} {} rep {} nation {nation:#x}{under}: {}", latin1(&game_text(comp + 4, 51)), rd::<i16>(comp + COMP_REPUTATION), latin1(&history::sentence(records, item))));
        }
        facts.push(Fact {
            season,
            kind,
            comp: latin1(&game_text(comp + 4, 51)).to_lowercase(),
            domestic: nation != 0 && nation != usize::MAX - 1,
            top: top_of(comp),
            table: comp,
            year,
            text: latin1(&history::sentence(records, item)).to_lowercase(),
            nation: nation_name(nation),
            lowest: lowest_of(comp),
            family: None,
            day,
            name: latin1(&game_text(comp + 4, 51)).to_string(),
            team: Some(rd::<i32>(item + 8)).filter(|t| (0..rd::<i32>(CLUB_COUNT)).contains(t)).map_or(0, |t| rd::<usize>(CLUB_TABLE) + t as usize * CLUB_SIZE),
        });
    }
    history::free(list);
    (facts, jobs)
}

/// A cup of a nation, by the words of its name.
unsafe fn is_cup(comp: usize) -> bool {
    let name = latin1(&game_text(comp + 4, 51)).to_lowercase();
    [" cup", "kupa", "beker", "pokal", "coppa", "copa", "coupe", "taca"].iter().any(|w| name.contains(w))
}

/// A league that is its nation's first: no league of the nation has a higher reputation.
unsafe fn first_division(comp: usize) -> bool {
    let (comps, count) = (rd::<usize>(COMPS), rd::<i32>(COMP_COUNT));
    if count <= 0 || !readable(comp, COMP_SIZE) || !readable(comps, count as usize * COMP_SIZE) || is_cup(comp) {
        return false;
    }
    let same = |c: usize| rd::<usize>(c + COMP_NATION) == rd::<usize>(comp + COMP_NATION) && !is_cup(c);
    (0..count as usize).map(|k| comps + k * COMP_SIZE).filter(|&c| same(c)).all(|c| rd::<i16>(c + COMP_REPUTATION) <= rd::<i16>(comp + COMP_REPUTATION))
}

/// A nation's name as the game has it ("Netherlands"); empty for none.
unsafe fn nation_name(nation: usize) -> String {
    if nation != 0 && readable(nation, 55) { latin1(&game_text(nation + 4, 51)).to_string() } else { String::new() }
}

/// What the career goals read of a manager: his history with each competition's family, his club
/// and its nation every season to `now`, the clubs he was hired at.
unsafe fn career_of(staff: usize, now: i32) -> goals::Career {
    let (mut facts, jobs) = facts_of(staff);
    for f in &mut facts {
        f.family = family(&f.comp, f.domestic, f.top);
    }
    let current = rd::<usize>(staff + 0x39);
    let first = facts.iter().map(|f| f.season).chain(jobs.iter().map(|j| j.year)).min().unwrap_or(now).min(now);
    let nation_of = |club: usize| if readable(club, 0x5b) { nation_name(rd::<usize>(club + 0x53)) } else { String::new() };
    let seasons = (first..=now).map(|y| club_in(y, &jobs, current)).enumerate().map(|(k, c)| (first + k as i32, c, nation_of(c))).collect();
    let hired: Vec<(i32, usize, String)> = jobs.iter().filter(|j| j.hired).map(|j| (if j.day >= HIRED_FROM { j.year } else { j.year - 1 }, j.club, nation_of(j.club))).collect();
    let mut clubs: Vec<usize> = hired.iter().map(|j| j.1).collect();
    clubs.dedup();
    let big_wins = clubs.iter().filter_map(|&c| biggest_win(c)).collect();
    // the competitions' winners rows of his clubs (a league's by the year it ends: as a season, -1)
    let (base, count) = (rd::<usize>(comp::HISTORY), rd::<i32>(comp::HISTORY_COUNT));
    let titles = if count > 0 && readable(base, count as usize * 26) {
        (0..count as usize).map(|k| base + k * 26).filter(|&r| clubs.contains(&rd::<usize>(r + 0xa))).map(|r| (rd::<usize>(r + 4), rd::<usize>(r + 0xa), rd::<i16>(r + 8) as i32 - 1)).collect()
    } else {
        Vec::new()
    };
    goals::Career { facts, seasons, jobs: hired, now, big_wins, titles, ..Default::default() }
}

const CLUB_RECORDS: usize = 0xad9dac; // Club_Records*: +4 the record sets (0x38b bytes), +0x1c a club's entry (0x6a bytes, +0 its all-time set)
const RECORD_BIGGEST_WIN: usize = 0x7d; // in a set: +0 day, +2 year, +8 competition (-1 none), +0x15 opponent, +0x19 / +0x1a the goals

/// A club's all-time biggest win: the season it was won in, the club, the winner's goals.
unsafe fn biggest_win(club: usize) -> Option<(i32, usize, i32)> {
    let records = rd::<usize>(CLUB_RECORDS);
    if !readable(club, 4) || !readable(records, 0x20) {
        return None;
    }
    let at = rd::<usize>(records + 0x1c) + rd::<i32>(club).max(0) as usize * 0x6a;
    let set = if readable(at, 4) { rd::<i32>(at) } else { -1 };
    if set < 0 {
        return None;
    }
    let win = rd::<usize>(records + 4) + set as usize * 0x38b + RECORD_BIGGEST_WIN;
    if !readable(win, 0x1f) || rd::<i32>(win + 8) < 0 {
        return None;
    }
    let (day, year) = (rd::<i16>(win), rd::<i16>(win + 2) as i32);
    let goals = (rd::<i8>(win + 0x19) as i32).max(rd::<i8>(win + 0x1a) as i32);
    if trace() {
        log(&format!("challenge biggest win {}: day {day} {year} comp {} goals {} {} opponent {}", latin1(&game_text(club + 4, 51)), rd::<i32>(win + 8), rd::<i8>(win + 0x19), rd::<i8>(win + 0x1a), rd::<i32>(win + 0x15)));
    }
    Some((season_from(day, year, SEASON_FROM), club, goals))
}

/// The nations a country can be chosen from: those with a league the game plays (one chosen at
/// the start), by name; a nation with its league not loaded could never be won.
unsafe fn nations() -> Vec<String> {
    let (comps, count) = (rd::<usize>(COMPS), rd::<i32>(COMP_COUNT));
    if count <= 0 || !readable(comps, count as usize * COMP_SIZE) {
        return Vec::new();
    }
    let mut all: Vec<String> = (0..count as usize).map(|k| comps + k * COMP_SIZE).filter(|&c| track::league_object(c) != 0)
        .map(|c| nation_name(rd::<usize>(c + COMP_NATION))).filter(|n| !n.is_empty()).collect();
    all.sort();
    all.dedup();
    all
}

/// The club a manager ended a season with: the last hired by then, else the club he left first,
/// else the one he has now.
unsafe fn club_in(season: i32, jobs: &[Job], now: usize) -> usize {
    let starts = |j: &Job| if j.day >= HIRED_FROM { j.year } else { j.year - 1 };
    jobs.iter().rev().find(|j| j.hired && starts(j) <= season).or(jobs.iter().find(|j| !j.hired)).map_or(now, |j| j.club)
}

/// A title that ends a long wait: the club's last prize of any kind, in any competition (a lower
/// league's title too), 10, 20 or 30 years back, in the competitions' result rows (`year` their
/// calendar year; a club that never won anything gets nothing). Across all competitions on the
/// user's word (2026-11-06): Lyon's Ligue 1 of 2034 after the Ligue 2 of 2030 ends no wait.
unsafe fn drought(club: usize, comp: usize, year: i32) -> Option<&'static str> {
    let (base, count) = (rd::<usize>(comp::HISTORY), rd::<i32>(comp::HISTORY_COUNT));
    if club == 0 || count <= 0 || !readable(base, count as usize * 26) {
        return None;
    }
    let won: Vec<(usize, i32)> = (0..count as usize).map(|k| base + k * 26).filter(|&r| rd::<usize>(r + 0xa) == club).map(|r| (rd::<usize>(r + 4), rd::<i16>(r + 8) as i32)).collect();
    waited_for(&won, comp, year)
}

/// The wait a title ends, from the club's titles as (competition, year): the latest other one.
fn waited_for(won: &[(usize, i32)], comp: usize, year: i32) -> Option<&'static str> {
    let last = won.iter().filter(|w| w.1 <= year && **w != (comp, year)).map(|w| w.1).max()?;
    [(30, "First prize in 30+ years"), (20, "First prize in 20+ years"), (10, "First prize in 10+ years")].into_iter().find(|t| year - last >= t.0).map(|t| t.1)
}

#[cfg(test)]
#[test]
fn waits_across_competitions() {
    let (ligue1, ligue2, coupe) = (1, 2, 3);
    // Lyon: Ligue 1 2008, Coupe de la Ligue 2020, Ligue 2 2030, Ligue 1 2034: no wait ended
    assert_eq!(waited_for(&[(ligue1, 2008), (coupe, 2020), (ligue2, 2030), (ligue1, 2034)], ligue1, 2034), None);
    // without the Ligue 2: 14 years since the cup
    assert_eq!(waited_for(&[(ligue1, 2008), (coupe, 2020), (ligue1, 2034)], ligue1, 2034), Some("First prize in 10+ years"));
    assert_eq!(waited_for(&[(ligue1, 2008), (ligue1, 2034)], ligue1, 2034), Some("First prize in 20+ years"));
    // the first title ever ends no wait; another title in the same year neither
    assert_eq!(waited_for(&[(ligue1, 2034)], ligue1, 2034), None);
    assert_eq!(waited_for(&[(ligue1, 1990), (coupe, 2034), (ligue1, 2034)], ligue1, 2034), None);
}

/// The season a date belongs to when the year turns on day `from`.
fn season_from(day: i16, year: i32, from: i16) -> i32 {
    if day >= from { year } else { year - 1 }
}

/// The name a top scorer is kept and shown by: the full name, as the site has it (user,
/// 2026-11-06; until then the first name only, so seasons the game wrote before stay so).
fn scorer_name(name: &str) -> String {
    name.split_whitespace().collect::<Vec<_>>().join(" ")
}

const BUILD_HISTORY_LIST: usize = 0x450d50; // thiscall(Club_Records*, Club*, int* count) -> malloc'd array of 909-byte entries
const FORMAT_NAME_IDS: usize = 0x53e140; // cdecl(first, second, common, char* buffer, short size, char style, int staff)
const GAME_FREE: usize = 0x9452ca; // the game's free

/// A club's top scorer of each season, this one too, as its history screen's Players tab shows
/// "Top Goalscorer" (all competitions, label 0x10 of 0x4490b0; user, 2026-11-06): (year, name,
/// goals). The year is the challenge's season (its first year). The site's typed scorers are this
/// record: 18 of 18 past seasons of the friends' league equal it, name and goals (the league-only
/// one, +0x183, differs in 10). An entry is a year (short; 0 the all-time records) and the
/// season's 907-byte record: +0x168 the goals (negative: none), +0x169, +0x16d, +0x171 the name,
/// +0x175 the staff (0x449810 case 0xf: its cases run one behind the labels).
unsafe fn past_top_scorers(club: usize) -> Vec<(i32, String, i32)> {
    let records = rd::<usize>(CLUB_RECORDS);
    if club == 0 || !mapped(records, 4) || remote::CLIENT {
        return Vec::new();
    }
    let mut count = 0i32;
    let list = game::<extern "thiscall" fn(usize, usize, *mut i32) -> usize>(BUILD_HISTORY_LIST)(records, club, &mut count);
    let mut out = Vec::new();
    if list != 0 && readable(list, count.max(0) as usize * 909) {
        for k in 0..count.clamp(0, 500) as usize {
            let e = list + k * 909;
            let (year, record) = (rd::<i16>(e) as i32, e + 2);
            let goals = rd::<i8>(record + 0x168) as i32;
            if year == 0 || goals <= 0 {
                continue;
            }
            let mut name = [0u8; 200];
            let ids = [0x169, 0x16d, 0x171].map(|at| ((record + at) as *const i32).read_unaligned());
            let staff = ((record + 0x175) as *const i32).read_unaligned();
            game::<extern "C" fn(i32, i32, i32, *mut u8, i16, i8, i32)>(FORMAT_NAME_IDS)(ids[0], ids[1], ids[2], name.as_mut_ptr(), 200, 1, staff);
            let end = name.iter().position(|&c| c == 0).unwrap_or(0);
            let name = latin1(&name[..end]).trim().to_string();
            if trace() {
                log(&format!("challenge history scorer {club:#x} {year}: {name} {goals}"));
            }
            out.push((year, name, goals));
        }
    }
    if list != 0 {
        game::<extern "C" fn(usize)>(GAME_FREE)(list);
    }
    out
}

/// The highest of (name, goals), None when nobody has scored.
fn best_scorer(players: impl Iterator<Item = (String, i32)>) -> Option<(String, i32)> {
    players.max_by_key(|p| p.1).filter(|p| p.1 > 0).map(|p| (scorer_name(&p.0), p.1))
}

/// The club's league top scorer this season: name, goals. League row (2) of the stats table, not
/// the senior club row (6): that one holds cup and qualifying games too, and a player's goals for
/// his old club.
unsafe fn top_scorer(club: usize) -> Option<(String, i32)> {
    if !readable(club, 0xd7 + 50 * 4) {
        return None;
    }
    best_scorer(track::squad(club).into_iter().map(|s| (latin1(&staff_name(s)).to_string(), track::stat(s, 2, 2) as i32)))
}

unsafe fn this_season() -> i32 {
    season_from(rd::<i16>(TODAY), rd::<i16>(TODAY + 2) as i32, RUNNING_FROM).max(START_SEASON)
}

/// The season the loaded game began in (0 unknown): never earlier than the running one.
static mut START_SEASON: i32 = 0;
/// 1 June: a game begun from here on is the coming season's (the 26/27 database starts on 27
/// June 2026; its spins were for 2025/26, user 2026-11-16).
const START_FROM: i16 = 152;

/// The season of a game begun on `day` of `year`.
fn start_season(day: i16, year: i32) -> i32 {
    season_from(day, year, START_FROM)
}

/// Every manager's seasons: as entered where the file has them, else from the game. This
/// season's top scorer goes in the file as it stands, so last season's is there at the turn.
unsafe fn seasons() -> Vec<Season> {
    let l = league();
    let now = this_season();
    let mut all = l.seasons.clone();
    let mut changed = false;
    let mut history: std::collections::HashMap<usize, Vec<(i32, String, i32)>> = Default::default();
    for (staff, name) in humans() {
        let (facts, jobs) = facts_of(staff);
        let current = rd::<usize>(staff + 0x39);
        let first = facts.iter().map(|f| f.season).chain(jobs.iter().map(|j| j.year)).min().unwrap_or(now).min(now);
        let entered: Vec<Season> = all.iter().filter(|s| same_manager(&s.name, &name)).cloned().collect();
        let years: Vec<i32> = entered.iter().map(|s| s.year).chain(first..=now).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
        // (the season's club: the club of its last history line, else by the jobs; hired by
        // Newcastle in May 2022, the jobs alone gave Newcastle for Marseille's 2021/22)
        let clubs: Vec<usize> = years.iter().map(|&y| facts.iter().rev().find(|f| f.season == y && f.team != 0 && !national_team(f.team)).map_or_else(|| club_in(y, &jobs, current), |f| f.team)).collect();
        let club_name = |c: usize| if readable(c, 0x40) { latin1(&game_text(c + 4, 51)).to_string() } else { String::new() };
        let names: Vec<String> = years.iter().enumerate().map(|(k, y)| entered.iter().find(|s| s.year == *y && !s.club.is_empty()).map_or_else(|| club_name(clubs[k]), |s| s.club.clone())).collect();
        // (staff +0x24: the national team he manages now; a tournament's prize is shown as its)
        let nation_team = club_name(rd::<usize>(staff + 0x24));
        for (k, &year) in years.iter().enumerate() {
            let of_year: Vec<Fact> = facts.iter().filter(|f| f.season == year).cloned().collect();
            // a season typed on the site keeps its items; the lines under them come from the
            // manager's own history as for a season the game works out (finals, semi finals and
            // phases too, not only titles: user, 2026-11-07)
            if entered.iter().any(|s| s.year == year && !s.items.is_empty()) {
                let won = prizes_with(&of_year);
                if let Some(row) = all.iter_mut().find(|s| s.year == year && same_manager(&s.name, &name)) {
                    let team = game_club(&names[k]);
                    row.details = row.items.iter().map(|i| won.iter().find(|w| &w.0 == i).and_then(|w| w.1).map_or(String::new(), |f| prize_detail(&of_year[f], &team, &nation_team))).collect();
                }
                continue;
            }
            let won = prizes_with(&of_year);
            let mut items: Vec<String> = won.iter().map(|p| p.0.clone()).collect();
            let details: Vec<String> = won.iter().map(|p| p.1.map_or(String::new(), |i| prize_detail(&of_year[i], &names[k], &nation_team))).collect();
            items.extend(loyalty(&names, k).map(str::to_string));
            items.extend(moves(&jobs).into_iter().filter(|m| m.0 == year).map(|m| m.1.to_string()));
            // (the first division's title or a main or European cup: a lower league's counts not)
            let waited = of_year.iter().filter(|f| [KIND_WON, KIND_CHAMPIONS].contains(&f.kind) && (f.top || !f.domestic));
            items.extend(waited.filter_map(|f| drought(clubs[k], f.table, f.year)).min().map(str::to_string));
            let kept = l.seasons.iter().position(|s| s.year == year && same_manager(&s.name, &name));
            if year == now {
                // (the club's own record of the season, as the site counts; the stats row when the
                // game has none yet)
                let from_history = history.entry(current).or_insert_with(|| past_top_scorers(current)).iter().find(|p| p.0 == now).map(|p| (p.1.clone(), p.2));
                if let (Some((scorer, goals)), None) = (from_history.or_else(|| top_scorer(current)), kept.filter(|&i| !l.seasons[i].items.is_empty())) {
                    let goals = goals.to_string();
                    match kept {
                        Some(i) if scorer_name(&l.seasons[i].scorer) == scorer && l.seasons[i].goals == goals => {}
                        Some(i) => (l.seasons[i].scorer, l.seasons[i].goals, changed) = (scorer, goals, true),
                        None => {
                            l.seasons.push(Season { name: name.clone(), year, club: names[k].clone(), scorer, goals, ..Default::default() });
                            changed = true;
                        }
                    }
                }
            }
            let (mut scorer, mut goals) = l.seasons.iter().find(|s| s.year == year && same_manager(&s.name, &name)).map_or((String::new(), String::new()), |s| (s.scorer.clone(), s.goals.clone()));
            // (a past season without one: the club's history, its top league scorer of that season)
            if scorer.is_empty() && year < now {
                let past = history.entry(clubs[k]).or_insert_with(|| past_top_scorers(clubs[k]));
                if let Some(p) = past.iter().find(|p| p.0 == year) {
                    (scorer, goals) = (p.1.clone(), p.2.to_string());
                }
            }
            all.retain(|s| !(s.year == year && same_manager(&s.name, &name)));
            let rating = l.seasons.iter().find(|s| s.year == year && same_manager(&s.name, &name)).map_or(String::new(), |s| s.rating.clone());
            all.push(Season { name: name.clone(), year, club: names[k].clone(), scorer, goals, rating, items, details });
        }
    }
    if changed {
        save();
    }
    all.sort_by_key(|s| s.year);
    all
}

/// A manager's CM Challenge season for the season review card: what he won that season (item,
/// points), the RAD challenges done, the career goals reached, the season's points, his career
/// total and rank. None: no challenge (switches off) or no manager of that staff record.
pub(crate) struct Summary {
    pub items: Vec<(String, i32)>,
    pub rads: Vec<(String, i32)>,
    pub goals: Vec<(String, i32)>,
    pub season: i32,
    pub total: i32,
    pub rank: String,
}

pub(crate) unsafe fn summary(staff: usize, year: i32) -> Option<Summary> {
    if !on(CHALLENGE) && !on(CAREER_GOALS) {
        return None;
    }
    use_game();
    let rows = seasons();
    let l = league();
    let now = this_season();
    let name = humans().into_iter().find(|h| h.0 == staff)?.1;
    let mine: Vec<&Season> = rows.iter().filter(|s| same_manager(&s.name, &name)).collect();
    let points_of = |i: &String| l.points.iter().find(|p| p.0 == *i).map_or(0, |p| p.1);
    let items: Vec<(String, i32)> = mine.iter().filter(|s| s.year == year).flat_map(|s| s.items.iter()).map(|i| (i.clone(), points_of(i))).collect();
    // (the card is shown before 1 July, when the season's RADs are settled: one the game's last
    // reading already passes counts, user 2026-11-09 "7 points, RAD never added")
    let counts = |r: &Rad| r.done || (!r.closed && !r.manual && r.value.zip(track::rule(&r.text)).is_some_and(|(v, (_, way, _))| track::passed(way, v, r.state)));
    let rads: Vec<(String, i32)> = l.rads.iter().filter(|r| counts(r) && r.year == year && same_manager(&r.name, &name)).map(|r| (r.text.clone(), r.points)).collect();
    let pending: i32 = l.rads.iter().filter(|r| !r.done && counts(r) && same_manager(&r.name, &name)).map(|r| r.points).sum();
    let mut goals = Vec::new();
    let mut goal_total = 0;
    if on(CAREER_GOALS) {
        let mut c = career_of(staff, now);
        c.leads = l.leaders.iter().filter(|e| same_manager(&e.0, &name)).map(|e| (e.1, e.2)).collect();
        c.stats = l.stats.iter().filter(|e| same_manager(&e.0, &name)).map(|e| (e.1, e.2.clone(), e.3)).collect();
        for m in l.marks.iter().filter(|m| same_manager(&m.name, &name)) {
            let Some(g) = l.goals.iter().find(|g| g.1 == m.goal) else { continue };
            let done = if m.done > 0 { m.done } else { goals::reached(&m.goal, &c, m.picked, &m.country).0.unwrap_or(0) };
            if done > 0 {
                goal_total += g.2;
                if done == year {
                    goals.push((m.goal.clone(), g.2));
                }
            }
        }
    }
    let season = items.iter().chain(&rads).chain(&goals).map(|i| i.1).sum();
    let total = mine.iter().map(|s| l.item_points(&s.items)).sum::<i32>() + l.rad_points(&name, None) + pending + goal_total;
    Some(Summary { items, rads, goals, season, total, rank: l.rank(total).0 })
}

/// The page as text, a line a thing, for whoever draws it. `me`: the name of the manager asking,
/// `all`: he is the host, who spins and ticks for everyone.
unsafe fn page(me: &str, all: bool, stats_year: i32) -> String {
    use_game();
    let rows = seasons();
    let l = league();
    let now = this_season();
    let mut names: Vec<String> = Vec::new();
    for s in &rows {
        if !names.iter().any(|n| same_manager(n, &s.name)) {
            names.push(s.name.clone());
        }
    }
    let mine = |s: &Season, n: &str| same_manager(&s.name, n);
    // the career goals each manager picked: (goal, the season reached or 0, its country, ticked by the host)
    let goals_on = on(CAREER_GOALS);
    let careers: Vec<(String, goals::Career)> = if goals_on {
        humans().into_iter().map(|(s, n)| {
            let mut c = career_of(s, now);
            c.leads = l.leaders.iter().filter(|e| same_manager(&e.0, &n)).map(|e| (e.1, e.2)).collect();
            c.stats = l.stats.iter().filter(|e| same_manager(&e.0, &n)).map(|e| (e.1, e.2.clone(), e.3)).collect();
            (n, c)
        }).collect()
    } else {
        Vec::new()
    };
    let picked: Vec<(String, Vec<(usize, i32, String, bool)>)> = names.iter().map(|n| {
        let own = l.marks.iter().filter(|m| goals_on && same_manager(&m.name, n)).filter_map(|m| {
            let k = l.goals.iter().position(|g| g.1 == m.goal)?;
            let career = careers.iter().find(|c| same_manager(&c.0, n));
            let auto = career.and_then(|c| goals::reached(&m.goal, &c.1, m.picked, &m.country).0);
            Some((k, if m.done > 0 { m.done } else { auto.unwrap_or(0) }, m.country.clone(), m.done > 0))
        });
        (n.clone(), own.collect())
    }).collect();
    let goal_points = |n: &String| picked.iter().filter(|p| same_manager(&p.0, n)).flat_map(|p| &p.1).filter(|g| g.1 > 0).map(|g| l.goals[g.0].2).sum::<i32>();
    let total_of = |n: &String| rows.iter().filter(|s| mine(s, n)).map(|s| l.item_points(&s.items)).sum::<i32>() + l.rad_points(n, None) + goal_points(n);
    names.sort_by_key(|n| -total_of(n));
    let mut out = format!("C\t{}/{}\t{}\t{}\t{now}\n", now, now + 1, me, all as i32);
    for n in &names {
        let total = total_of(n);
        let (rank, next, percent) = l.rank(total);
        let step = l.ranks.iter().filter(|r| total >= r.1).count();
        let club = rows.iter().rev().find(|s| mine(s, n)).map_or("", |s| &s.club);
        out += &format!("K\t{n}\t{}\t{total}\t{rank}\t{next}\t{percent}\t{step}\n", game_club(club));
    }
    for r in &l.ranks {
        out += &format!("G\t{}\t{}\n", r.0, r.1);
    }
    let clubs_of = |n: &String| {
        let mut c: Vec<&str> = Vec::new();
        for s in rows.iter().filter(|s| mine(s, n)) {
            if !c.iter().any(|o| same_club(o, &s.club)) {
                c.push(&s.club);
            }
        }
        c.len()
    };
    let years = rows.iter().map(|s| s.year).collect::<std::collections::BTreeSet<_>>().len();
    let trophies: usize = rows.iter().map(|s| l.trophies(&s.items)).sum();
    out += &format!("F\tSeasons\t{years}\nF\tTrophies\t{trophies}\n");
    if let Some(n) = names.iter().max_by_key(|n| clubs_of(n)) {
        // (a single player's career: his clubs; a league: who has had most)
        out += &if names.len() == 1 { format!("F\tClubs\t{}\n", clubs_of(n)) } else { format!("F\tClub hopper\t{n} ({} clubs)\n", clubs_of(n)) };
    }
    if let Some(s) = rows.iter().filter(|s| !s.goals.is_empty()).max_by_key(|s| s.goals.parse::<i32>().unwrap_or(0)) {
        // (a league's best over every manager: whose it was, or it read as the viewer's own, night 10)
        let whose = if names.len() > 1 { format!(", {}", s.name) } else { String::new() };
        out += &format!("F\tBest top scorer\t{} ({}{whose})\n", scorer_name(&s.scorer), s.goals);
    }
    // (one manager: his career as tiles, the points a season and his best season besides)
    if let [n] = &names[..] {
        let total = total_of(n);
        let own: Vec<&Season> = rows.iter().filter(|s| mine(s, n)).collect();
        let best = own.iter().map(|s| (l.item_points(&s.items) + l.rad_points(&s.name, Some(s.year)), s.year)).max();
        out += &format!("F\tPoints a season\t{}\n", total / own.len().max(1) as i32);
        if let Some((points, year)) = best {
            out += &format!("F\tBest season\t{points} ({year}/{})\n", year + 1);
        }
    }
    // the Season tab: every season of every manager (the tab picks one), this season always
    for n in &names {
        let mut own: Vec<&Season> = rows.iter().filter(|s| mine(s, n)).collect();
        let blank = Season { name: n.clone(), year: now, ..Default::default() };
        if !own.iter().any(|s| s.year == now) {
            own.push(&blank);
        }
        // (his national team now: a tournament won in a season typed on the site is its)
        let nation = humans().into_iter().find(|h| same_manager(n, &h.1)).map_or(0, |h| rd::<usize>(h.0 + 0x24));
        for s in own {
            let points = l.item_points(&s.items) + l.rad_points(n, Some(s.year));
            // (a season typed on the site has no lines of its own: the game's winners give them)
            let missing = s.items.iter().enumerate().any(|(k, _)| s.details.get(k).is_none_or(|d| d.is_empty()));
            let typed = if missing { won_details(&s.items, club_by_name(&game_club(&s.club)), nation, s.year) } else { Vec::new() };
            let details: Vec<String> = (0..s.items.len()).map(|k| s.details.get(k).filter(|d| !d.is_empty()).or(typed.get(k)).cloned().unwrap_or_default()).collect();
            let shown: Vec<String> = s.items.iter().enumerate().map(|(k, i)| format!("{i};{};{};{}", l.item_points(std::slice::from_ref(i)), l.trophies(std::slice::from_ref(i)), details.get(k).map_or("", |d| d))).collect();
            let club = if s.club.is_empty() { rows.iter().rev().find(|r| mine(r, n)).map_or("", |r| &r.club) } else { &s.club };
            out += &format!("L\t{n}\t{}\t{points}\t{}\t{}\t{}\n", game_club(club), shown.join("|"), s.year, s.rating);
        }
    }
    for r in &l.rads {
        out += &format!("R\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n", r.id, r.name, r.points, r.done as i32, r.text, r.year, r.state, r.note, track::rule(&r.text).is_some() as i32, r.manual as i32);
    }
    for s in rows.iter().rev().take(HISTORY_ROWS) {
        let points = l.item_points(&s.items) + l.rad_points(&s.name, Some(s.year));
        out += &format!("H\t{}/{}\t{}\t{}\t{}\t{}\t{}\t{points}\t{}\n", s.year, s.year + 1, s.name, game_club(&s.club), scorer_name(&s.scorer), s.goals, s.rating, s.items.join(", "));
    }
    // (Stats over one season when the viewer picked one, 0: all; career goals count only for all)
    if stats_year != 0 {
        let of_year: Vec<Season> = rows.iter().filter(|s| s.year == stats_year).cloned().collect();
        out += &stats_lines(&of_year, &names, &|_| 0, Some(stats_year));
    } else {
        out += &stats_lines(&rows, &names, &goal_points, None);
    }
    out += &format!("V\t{stats_year}\n");
    for (category, item, points, trophy) in &l.prizes {
        out += &format!("P\t{category}\t{item}\t{points}\t{}\n", *trophy as i32);
    }
    for n in &l.notes {
        out += &format!("X\t{n}\n");
    }
    for t in &l.tasks {
        // (an archived one stays out: the wheel and the Rules tab show what can still be drawn)
        if !l.archived.contains(&t.1) {
            out += &format!("A\t{}\t{}\t{}\t{}\n", t.0, t.1, t.2, track::rule(&t.1).is_some() as i32);
        }
    }
    if goals_on {
        for (k, g) in l.goals.iter().enumerate() {
            out += &format!("Q\t{k}\t{}\t{}\t{}\t{}\n", g.0, g.1, g.2, goals::followed(&g.1) as i32);
        }
        for (n, own) in &picked {
            out += &format!("M\t{n}\t{}\n", l.picking(n, now) as i32);
            for (k, year, country, ticked) in own {
                out += &format!("W\t{n}\t{k}\t{year}\t{country}\t{}\n", *ticked as i32);
            }
        }
        // (the picker of a country: the host's alone, it never goes to a client)
        if all {
            for n in nations() {
                out += &format!("N\t{n}\n");
            }
        }
    }
    out
}

/// The Stats page: the three records, then a manager's card.
fn stats_lines(rows: &[Season], names: &[String], goal_points: &dyn Fn(&String) -> i32, year: Option<i32>) -> String {
    let l = league();
    let total = |s: &Season| l.item_points(&s.items) + l.rad_points(&s.name, Some(s.year));
    let mut out = String::new();
    if let Some(s) = rows.iter().max_by_key(|s| total(s)) {
        out += &format!("T\tSeason record\t{}\t{} ({}/{})\n", total(s), s.name, s.year, s.year + 1);
    }
    let trophies = |n: &String| rows.iter().filter(|s| same_manager(&s.name, n)).map(|s| l.trophies(&s.items)).sum::<usize>();
    let in_year = |r: &&Rad| year.is_none_or(|y| y == r.year);
    let done = |n: &String| l.rads.iter().filter(in_year).filter(|r| r.done && same_manager(&r.name, n)).count();
    if let Some(n) = names.iter().max_by_key(|n| trophies(n)) {
        out += &format!("T\tTrophy Collector\t{}\t{n}\n", trophies(n));
    }
    if let Some(n) = names.iter().max_by_key(|n| done(n)) {
        out += &format!("T\tRAD Master\t{}\t{n}\n", done(n));
    }
    for n in names {
        let own: Vec<&Season> = rows.iter().filter(|s| same_manager(&s.name, n)).collect();
        let items: i32 = own.iter().map(|s| l.item_points(&s.items)).sum();
        let rads = l.rad_points(n, year);
        let (rank, _, _) = l.rank(items + rads + goal_points(n));
        let season = |s: &Season| format!("{} ({}/{})", total(s), s.year, s.year + 1);
        let (best, worst) = (own.iter().copied().max_by_key(|s| total(s)), own.iter().copied().min_by_key(|s| total(s)));
        let avg = if own.is_empty() { 0 } else { (items + rads) / own.len() as i32 };
        let mut clubs: Vec<&str> = Vec::new();
        for s in &own {
            if !clubs.iter().any(|c| same_club(c, &s.club)) {
                clubs.push(&s.club);
            }
        }
        let bars: Vec<String> = own.iter().map(|s| format!("{}={}", s.year % 100, total(s))).collect();
        let mut palmares: Vec<String> = Vec::new();
        for c in &clubs {
            let won: Vec<&String> = own.iter().filter(|s| same_club(&s.club, c)).flat_map(|s| s.items.iter()).filter(|i| l.trophies(std::slice::from_ref(i)) > 0).collect();
            let mut seen: Vec<&String> = Vec::new();
            for i in &won {
                if !seen.contains(i) {
                    seen.push(i);
                    palmares.push(format!("{c};{}x {i}", won.iter().filter(|w| w == &i).count()));
                }
            }
        }
        let scorer = own.iter().copied().filter(|s| !s.goals.is_empty()).max_by_key(|s| s.goals.parse::<i32>().unwrap_or(0)).map_or(String::new(), |s| format!("{} ({})", scorer_name(&s.scorer), s.goals));
        let all_rads = l.rads.iter().filter(in_year).filter(|r| same_manager(&r.name, n)).count();
        out += &format!(
            "Y\t{n}\t{rank}\t{}\t{avg}\t{}\t{}\t{}\t{}\t{all_rads}\t{items}\t{rads}\t{scorer}\t{}\t{}\n",
            own.len(),
            best.map_or(String::new(), season),
            worst.map_or(String::new(), season),
            clubs.len(),
            done(n),
            bars.join(","),
            palmares.join("|"),
        );
    }
    out
}

const ACT_NONE: u32 = 0;
const ACT_ROLL: u32 = 1;
const ACT_TICK: u32 = 2;
const ACT_DELETE: u32 = 3;
const ACT_PICK: u32 = 4;
const ACT_GOAL_TICK: u32 = 5;
const ACT_COUNTRY: u32 = 6;
pub(crate) const ACT_RATE: u32 = 7;
/// A client on RAD asking whether the host's wheels turn (`watch_text`), not the page.
const ACT_WATCH: u32 = 8;
/// The host's Random ten: a manager's ten career goals drawn (`name` the manager).
const ACT_RANDOM: u32 = 9;

/// The host's last spin: when, its new row's id, for whom (clients watch it, `watch_text`).
static mut SPUN_AT: Option<(std::time::Instant, u32, String)> = None;

/// Host: the spin while it turns, for a client watching RAD: `Z` the row's id, ms since it began,
/// the manager; a `z` line a wheel: the landed segment, where in it, then each segment's label and
/// weight. "-" when nothing turns, so a question a second stays small.
#[allow(static_mut_refs)]
unsafe fn watch_text() -> Vec<u8> {
    let Some((at, id, name)) = SPUN_AT.as_ref().filter(|s| s.0.elapsed().as_millis() < draw::STEP_MS * 3) else { return b"-".to_vec() };
    page_bytes(&spin_text(*id, at.elapsed().as_millis(), name, &league().spun))
}

fn spin_text(id: u32, ms: u128, name: &str, spun: &[(Vec<(String, usize)>, usize, u32)]) -> String {
    let mut out = format!("Z\t{id}\t{ms}\t{name}\n");
    for (segs, landed, off) in spun {
        out += &format!("z\t{landed}\t{off}");
        for (s, w) in segs {
            out += &format!("\t{s}\t{w}");
        }
        out += "\n";
    }
    out
}

/// The host does a click: a new RAD row for a manager, a row ticked (his word then stands over the
/// game's) or a row taken away.
unsafe fn act(action: u32, arg: u32, name: &[u8]) {
    use_game();
    let l = league();
    match action {
        ACT_ROLL => {
            let who = latin1(name).to_string();
            // (the file's own spelling when it has one, so a manager's rows stay together)
            let who = l.rads.iter().find(|r| same_manager(&r.name, &who)).map_or(who, |r| r.name.clone());
            let pick = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |t| t.subsec_micros()) as usize;
            if l.roll(&who, this_season(), pick) {
                SPUN_AT = l.rads.last().map(|r| (std::time::Instant::now(), r.id, who.clone()));
                track::update();
                save();
            }
        }
        ACT_TICK => {
            // the host's word over the game's, both ways (user, 2026-11-06): a click makes it done,
            // the next failed, the next the game's again (its next reading settles it)
            if let Some(r) = l.rads.iter_mut().find(|r| r.id == arg) {
                match (r.manual, r.done) {
                    (false, _) => (r.manual, r.done, r.state) = (true, true, track::GOOD),
                    (true, true) => (r.done, r.state) = (false, track::BAD),
                    (true, false) => (r.manual, r.done, r.state, r.closed) = (false, false, track::OPEN, false),
                }
                if !r.manual {
                    track::update();
                }
                save();
            }
        }
        ACT_DELETE => {
            l.rads.retain(|r| r.id != arg);
            save();
        }
        // a manager's own mark for his season, 1 to 10 (`arg`: year << 4 | mark; 0 takes it away),
        // kept in the season's row as the site's rating (user, 2026-11-06)
        ACT_RATE => {
            let (year, mark) = ((arg >> 4) as i32, arg & 15);
            let who = latin1(name).to_string();
            if who.is_empty() || mark > 10 {
                return;
            }
            let mark = if mark == 0 { String::new() } else { mark.to_string() };
            match l.seasons.iter_mut().find(|s| s.year == year && same_manager(&s.name, &who)) {
                Some(s) => s.rating = mark,
                None => l.seasons.push(Season { name: who, year, rating: mark, ..Default::default() }),
            }
            save();
        }
        // ten goals at random for a manager (the host's button, user 2026-11-22), also over a set he
        // has, in any season: his goals reached so far stay, frozen at the season reached (the
        // game's own ticks are worked out from the season picked, which starts again now)
        ACT_RANDOM => {
            let text = latin1(name).to_string();
            let Some((staff, who)) = humans().into_iter().find(|h| same_manager(&h.1, &text)) else { return };
            let who = l.marks.iter().find(|m| same_manager(&m.name, &who)).map_or(who, |m| m.name.clone());
            let now = this_season();
            let mut c = career_of(staff, now);
            c.leads = l.leaders.iter().filter(|e| same_manager(&e.0, &who)).map(|e| (e.1, e.2)).collect();
            c.stats = l.stats.iter().filter(|e| same_manager(&e.0, &who)).map(|e| (e.1, e.2.clone(), e.3)).collect();
            for m in l.marks.iter_mut().filter(|m| same_manager(&m.name, &who) && m.done == 0) {
                if let Some(y) = goals::reached(&m.goal, &c, m.picked, &m.country).0 {
                    m.done = y;
                }
            }
            let index = |g: &str| l.goals.iter().position(|d| d.1 == g);
            let keep: Vec<usize> = l.marks.iter().filter(|m| same_manager(&m.name, &who) && m.done > 0).filter_map(|m| index(&m.goal)).collect();
            // the aim: the other managers' tens on average (so no one can earn far more than
            // another), else what ten come to by chance
            let mut sums: Vec<(String, i32, usize)> = Vec::new();
            for m in l.marks.iter().filter(|m| !same_manager(&m.name, &who)) {
                let p = l.goals.iter().find(|g| g.1 == m.goal).map_or(0, |g| g.2);
                match sums.iter_mut().find(|s| same_manager(&s.0, &m.name)) {
                    Some(s) => (s.1, s.2) = (s.1 + p, s.2 + 1),
                    None => sums.push((m.name.clone(), p, 1)),
                }
            }
            let full: Vec<i32> = sums.iter().filter(|s| s.2 == goals::PICKS).map(|s| s.1).collect();
            let target = if full.is_empty() { goals::usual_points(&l.goals) } else { full.iter().sum::<i32>() / full.len() as i32 };
            let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |t| t.as_nanos() as u64);
            let set = goals::random_ten(&l.goals, &keep, target, seed);
            let new: Vec<String> = set.iter().filter(|i| !keep.contains(i)).map(|&i| l.goals[i].1.clone()).collect();
            l.marks.retain(|m| !(same_manager(&m.name, &who) && m.done == 0));
            for m in l.marks.iter_mut().filter(|m| same_manager(&m.name, &who)) {
                m.picked = now;
            }
            for goal in new {
                l.marks.push(Mark { name: who.clone(), goal, picked: now, ..Default::default() });
            }
            if trace() {
                log(&format!("challenge: ten goals at random for {who}, aim {target}, kept {}", keep.len()));
            }
            save();
        }
        // a career goal (`arg` its row): picked or dropped, ticked off, or its country (`name`: the
        // manager, a tab, the nation)
        ACT_PICK | ACT_GOAL_TICK | ACT_COUNTRY => {
            let text = latin1(name).to_string();
            let (who, country) = text.split_once('\t').unwrap_or((&text, ""));
            let who = l.marks.iter().find(|m| same_manager(&m.name, who)).map_or(who.to_string(), |m| m.name.clone());
            let Some(goal) = l.goals.get(arg as usize).map(|g| g.1.clone()) else { return };
            let now = this_season();
            let open = l.picking(&who, now);
            if action == ACT_PICK {
                if l.pick(&who, &goal, now) {
                    save();
                }
                return;
            }
            let mark = l.marks.iter_mut().find(|m| same_manager(&m.name, &who) && m.goal == goal);
            let changed = match (action, mark) {
                (ACT_GOAL_TICK, Some(m)) => {
                    m.done = if m.done > 0 { 0 } else { now };
                    true
                }
                (ACT_COUNTRY, Some(m)) if open => {
                    m.country = country.to_string();
                    true
                }
                _ => false,
            };
            if changed {
                save();
            }
        }
        _ => {}
    }
}

/// The page as the game's fonts can draw it: they have no euro sign (the rules' amounts).
fn page_bytes(text: &str) -> Vec<u8> {
    to_latin1(text).split(|&c| c == 0x80).collect::<Vec<_>>().join(&b"EUR "[..])
}

/// Host: a client's 'E': the page for its manager, read only.
pub unsafe fn remote(channel: i16, stats_year: u32, action: u32, arg: u32) -> Vec<u8> {
    let manager = rd::<usize>(CHANNEL_MANAGER + 0x300 * channel.max(0) as usize);
    let me = humans().into_iter().find(|h| h.0 == manager).map_or(String::new(), |h| h.1);
    if action == ACT_WATCH {
        return watch_text();
    }
    // (the one thing a client does itself: the mark for its own manager's season; asked again
    // with the same words it sets the same mark)
    if action == ACT_RATE && !me.is_empty() {
        act(ACT_RATE, arg, me.as_bytes());
    }
    // (a packet's room: whole lines)
    let mut text = page_bytes(&page(&me, false, stats_year as i32));
    if text.len() > 38_000 {
        // (the history lines give way first, the oldest of them: cut at the end, a long game's
        // client lost the Rules and Goals tabs, review 2026-12-16)
        let lines: Vec<&[u8]> = text.split_inclusive(|&c| c == b'\n').collect();
        let bulky = |l: &[u8]| matches!(l.first(), Some(b'R' | b'H' | b'L')) && l.get(1) == Some(&b'\t');
        let mut room = 38_000usize.saturating_sub(lines.iter().filter(|l| !bulky(l)).map(|l| l.len()).sum());
        let mut keep = vec![true; lines.len()];
        for (k, l) in lines.iter().enumerate().rev().filter(|(_, l)| bulky(l)) {
            if l.len() <= room {
                room -= l.len();
            } else {
                keep[k] = false;
            }
        }
        text = lines.iter().zip(&keep).filter(|(_, &k)| k).flat_map(|(l, _)| l.iter().copied()).collect();
    }
    if text.len() > 38_000 {
        let cut = text[..38_000].iter().rposition(|&c| c == b'\n').map_or(0, |at| at + 1);
        text.truncate(cut);
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fact(kind: u8, comp: &str, domestic: bool, top: bool, text: &str) -> Fact {
        Fact { season: 2032, kind, comp: comp.to_string(), domestic, top, year: 2033, text: text.to_string(), ..Default::default() }
    }

    /// A season as on the old site, from what the game writes.
    #[test]
    fn a_season_as_entered_by_hand() {
        let got = prizes(&[
            fact(KIND_QUALIFIED, "european champions cup", false, false, "qualified for european champions cup phase 2"),
            fact(KIND_QUALIFIED, "european champions cup", false, false, "qualified for european champions cup semi final"),
            fact(KIND_LOST_FINAL, "european champions cup", false, false, "european champions cup runners up"),
            fact(KIND_WON, "dutch super cup", true, false, "dutch super cup winners"),
            fact(KIND_WON, "european super cup", false, false, "european super cup winners"),
            fact(KIND_WON, "fifa club world championship", false, false, "fifa club world championship winners"),
            fact(KIND_CHAMPIONS, "dutch premier division", true, true, "dutch premier division champions"),
            fact(KIND_FINISHED, "dutch premier division", true, true, "finished 1st in dutch premier division"),
        ]);
        assert_eq!(got, ["Champion", "CL Finalist", "European Supercup Winner", "Club World Cup Winner", "National Supercup"]);
    }

    #[test]
    fn lower_leagues() {
        assert_eq!(prizes(&[fact(KIND_CHAMPIONS, "turkish 2. division group 4", true, false, ""), fact(KIND_PROMOTED, "turkish 2. division group 4", true, false, "")]), ["Lower league champion"]);
        assert_eq!(prizes(&[fact(KIND_PROMOTED, "german second division", true, false, "")]), ["Lower league promotion"]);
        assert_eq!(prizes(&[fact(KIND_FINISHED, "turkish 2. division group 4", true, false, "finished 1st in turkish 2. division group 4"), fact(KIND_PROMOTED, "", true, false, "")]), ["Lower league champion"]);
        assert_eq!(prizes(&[fact(KIND_FINISHED, "scottish first division", true, false, "finished 2nd in scottish first division")]), Vec::<String>::new());
        assert_eq!(prizes(&[fact(KIND_FINISHED, "italian serie a", true, true, "finished 2nd in italian serie a")]), ["2nd place"]);
    }

    #[test]
    fn cups_go_by_the_furthest_round() {
        let semi = fact(KIND_KNOCKED_OUT, "uefa cup", false, false, "knocked out in uefa cup semi final leg 2");
        let quarter = fact(KIND_QUALIFIED, "uefa cup", false, false, "qualified for uefa cup quarter finals");
        assert_eq!(prizes(&[quarter, semi]), ["UEFA Cup Semi final"]);
        // (names the tables do not list: the words)
        assert_eq!(family("asian champions cup", false, false), None);
        assert_eq!(family("european cup winners cup", false, false), None);
        assert_eq!(family("european championship", false, false), Some(5));
        assert_eq!(family("scottish cup", true, true), Some(6));
        assert_eq!(family("scottish league cup", true, false), None);
    }

    /// Per database: what its own names count for, and where the words alone were wrong.
    #[test]
    fn competitions_per_database() {
        let (original, cm25, restructured) = (0, 1, 2);
        let fam = |t, name: &str, national| family_in(t, name, national, true);
        // the cases that went wrong by words: "european champions cup" matched wrongly once
        assert_eq!(fam(original, "european champions cup", false), Some(0));
        assert_eq!(fam(original, "european cup winners cup", false), None);
        assert_eq!(fam(original, "uefa cup", false), Some(1));
        assert_eq!(fam(original, "european super cup", false), Some(2));
        assert_eq!(fam(original, "fifa club world championship", false), Some(3));
        assert_eq!(fam(original, "fifa world cup", false), Some(4));
        assert_eq!(fam(original, "european football championship", false), Some(5)); // (the words missed it)
        assert_eq!(fam(original, "world cup european qualifying section", false), None); // (the words: a World Cup)
        assert_eq!(fam(original, "asian cup winners' cup", false), None); // (the words: "asian cup")
        assert_eq!(fam(original, "dutch super cup", true), Some(7));
        assert_eq!(fam(original, "english fa trophy", true), None); // (the words: a supercup)
        assert_eq!(fam(cm25, "uefa champions league", false), Some(0));
        assert_eq!(fam(cm25, "caf champions league", false), None); // (the words: the Champions League)
        assert_eq!(fam(cm25, "afc champions league", false), None);
        assert_eq!(fam(cm25, "uefa europa league qualifying", false), None);
        assert_eq!(fam(cm25, "copa am\u{e9}rica", false), Some(5)); // (the accent: the words missed it)
        assert_eq!(fam(cm25, "troph\u{e9}e des champions", true), Some(7));
        assert_eq!(fam(cm25, "greek super league", true), None);
        assert_eq!(fam(restructured, "afc champions league elite", false), None);
        assert_eq!(fam(restructured, "uefa nations league", false), Some(5));
        assert_eq!(fam(restructured, "world cup play-off tournament", false), None);
        assert_eq!(fam(restructured, "uefa conference league", false), None);
        assert_eq!(fam(restructured, "english fa community shield", true), Some(7));
        // an edited database: a name no table has goes by its words, in every table
        for t in [original, cm25, restructured] {
            assert_eq!(fam(t, "mars champions league", false), Some(0));
            assert_eq!(fam(t, "mars super cup", true), Some(7));
            assert_eq!(family_in(t, "martian cup", true, true), Some(6));
            assert_eq!(family_in(t, "martian cup", true, false), None);
        }
    }

    /// The tables are well formed: a family is 0 to 7 or '-', and a database picks its own table.
    #[test]
    fn the_tables_are_well_formed() {
        for (t, table) in TABLES.iter().enumerate() {
            let rows: Vec<(String, String)> = latin1(table).lines().filter(|l| !l.starts_with('#')).map(|l| l.split_once('\t').map(|p| (p.0.to_string(), p.1.to_string())).unwrap()).collect();
            assert!(rows.len() > 80, "table {t}");
            assert!(rows.iter().all(|r| r.1 == "-" || r.1.parse::<usize>().is_ok_and(|n| n < FAMILIES.len())), "table {t}");
            // (a name has one family within a table, in lower case)
            assert!(rows.iter().all(|r| rows.iter().filter(|o| o.0.to_lowercase() == r.0.to_lowercase()).count() == 1), "table {t}");
        }
    }

    #[test]
    fn club_moves() {
        let clubs: Vec<String> = ["Ajax", "Ajax", "Ajax", "Ajax", "Ajax", "Ajax", "AC Milan", "Milan"].iter().map(|s| s.to_string()).collect();
        assert_eq!(loyalty(&clubs, 4), Some("5+ seasons (loyalty)"));
        assert_eq!((loyalty(&clubs, 3), loyalty(&clubs, 5)), (None, None));
        assert!(same_club("AC Milan", "Milan") && !same_club("Ajax", "Milan"));
        // hired in April, gone the next June; then two seasons at a third club
        let job = |year, day, club| Job { year, day, club, hired: true };
        let jobs = [job(2025, 192, 1), job(2030, 116, 2), job(2031, 152, 3), job(2033, 180, 4)];
        assert_eq!(moves(&jobs), [(2030, "Left after 1 season"), (2032, "Left after 2 seasons")]);
    }

    fn sample() -> League {
        let rules = "P\tNational\tChampion\t10\t1\nP\tClub changes\tLeft after 1 season\t-10\t0\nG\tBronze\t25\nG\tSilver\t75\nC\tAge\tA\t6\nC\tAge\tB\t3\nC\tStaff\tC\t3\n";
        let file = "S\tAnn\t2031\tAjax\tDoe\t50\t10\tChampion|Left after 1 season\nS\tAnn\t2032\tAjax\t\t\t\tChampion\nR\t1\tAnn\t2032\t6\t1\tA\nR\t2\tAnn\t2032\t3\t0\tB\n";
        League::parse(rules, file)
    }

    #[test]
    fn a_new_game_starts_its_own_league() {
        assert!(belongs("S\tAnn\t2031\tAjax\nR\t1\tBob\t2031\t3\t0\tX\n", &["Bob Jones".to_string()]));
        assert!(!belongs("S\tAnn\t2031\tAjax\n", &["Carl Doe".to_string()]));
        assert_ne!(game_key("Ann Smith", 2025, 192, 16), game_key("Ann Smith", 2025, 192, 17));
    }

    /// A game starts in July: its first season is that year's, results still turn at SEASON_FROM.
    #[test]
    fn the_first_season_of_a_new_game() {
        assert_eq!(season_from(192, 2025, RUNNING_FROM), 2025); // 11 July, the usual start
        assert_eq!(season_from(RUNNING_FROM, 2025, RUNNING_FROM), 2025);
        assert_eq!(season_from(RUNNING_FROM - 1, 2026, RUNNING_FROM), 2025); // 30 June
        assert_eq!(season_from(30, 2026, RUNNING_FROM), 2025);
        // a game begun on 27 June (the 26/27 database) is the coming season's, one in July too
        assert_eq!(start_season(178, 2026), 2026);
        assert_eq!(start_season(192, 2025), 2025);
        assert_eq!(start_season(30, 2026), 2025);
        // a supercup in the days before 200 still counts to the season gone
        assert_eq!(season_from(192, 2025, SEASON_FROM), 2024);
        assert_eq!(season_from(SEASON_FROM, 2025, SEASON_FROM), 2025);
    }

    #[test]
    fn the_top_scorer_by_full_name() {
        let players = |v: &[(&str, i32)]| v.iter().map(|p| (p.0.to_string(), p.1)).collect::<Vec<_>>().into_iter();
        assert_eq!(best_scorer(players(&[("Ann Smith", 3), ("Bob  Jones", 7)])), Some(("Bob Jones".to_string(), 7)));
        assert_eq!(best_scorer(players(&[("Ann Smith", 0)])), None);
        // the site's full names and the game's older first-name rows both stay as they are
        let l = League::parse("", "S\tAnn\t2031\tAjax\tBob Jones\t7\t\tChampion\nS\tAnn\t2032\tAjax\tBob\t4\t\t\n");
        assert_eq!(l.seasons[0].scorer, "Bob Jones");
        assert_eq!(l.seasons[0].goals, "7");
        assert_eq!(l.lines(), "S\tAnn\t2031\tAjax\tBob Jones\t7\t\tChampion\nS\tAnn\t2032\tAjax\tBob\t4\t\t\n");
    }

    #[test]
    fn the_file_goes_round() {
        let l = sample();
        assert_eq!(League::parse("", &l.lines()).lines(), l.lines());
        assert_eq!(l.seasons[0].items.len(), 2);
    }

    #[test]
    fn points_and_ranks_as_the_site() {
        let l = sample();
        assert_eq!(l.item_points(&l.seasons[0].items), 0);
        assert_eq!(l.rad_points("Ann", Some(2032)), 6);
        assert_eq!(l.rank(10), ("Beginner".to_string(), 25, 40));
        assert_eq!(l.rank(50), ("Bronze".to_string(), 75, 50));
        assert_eq!(l.rank(80), ("Silver".to_string(), 75, 100));
    }

    /// The friends' league was typed with the Dutch names: that file counts the same as its English
    /// version, with the real rules.
    #[test]
    fn a_dutch_file_counts_as_its_english_one() {
        let rules = latin1(RULES);
        let old = "S\tAnn\t2031\tAjax\tBob\t7\t\tKampioen|CL Winnaar|Bekerwinnaar|Vertrek na 1 seizoen|5+ seizoenen (loyaliteit)|WK Clubteams Halve finalist|Eerste prijs 20+ jaar|Europees voetbal\nS\tBob\t2032\tPSV\t\t\t\t2e plaats|Kampioen LL|Nat. Supercup|Continentaal landentoernooi Finalist\n\
                   R\t1\tAnn\t2031\t9\t1\tSpeler scoort 20+ goals\t1\t3 / 20 goals\t0\t1\nR\t2\tBob\t2032\t6\t1\tMax 3 aankopen\t0\t2 / 3 aankopen\t0\t1\nR\t3\tBob\t2032\t3\t1\tGeen fysio \u{e9}n geen scout\t0\t1 / 0 fysio's en scouts\t0\t1\n";
        let new = "S\tAnn\t2031\tAjax\tBob\t7\t\tChampion|CL Winner|Cup winner|Left after 1 season|5+ seasons (loyalty)|Club World Cup Semi final|First prize in 20+ years|European football\nS\tBob\t2032\tPSV\t\t\t\t2nd place|Lower league champion|National Supercup|Continental tournament Finalist\n\
                   R\t1\tAnn\t2031\t9\t1\tPlayer scores 20+ goals\t1\t3 / 20 goals\t0\t1\nR\t2\tBob\t2032\t6\t1\tMax 3 purchases\t0\t2 / 3 purchases\t0\t1\nR\t3\tBob\t2032\t3\t1\tNo physio and no scout\t0\t1 / 0 physios and scouts\t0\t1\n";
        let (a, b) = (League::parse(&rules, old), League::parse(&rules, new));
        assert_eq!(a.lines(), b.lines());
        for (name, year) in [("Ann", 2031), ("Bob", 2032)] {
            let items = |l: &League| l.seasons.iter().find(|s| s.name == name && s.year == year).unwrap().items.clone();
            // (every item found in the rules: none dropped for a name it lost)
            assert!(items(&b).iter().all(|i| b.points.iter().any(|p| p.0 == *i)), "{:?}", items(&b));
            assert_eq!(a.item_points(&items(&a)), b.item_points(&items(&b)));
            assert!(b.item_points(&items(&b)) != 0);
            assert_eq!(a.rad_points(name, Some(year)), b.rad_points(name, Some(year)));
            assert!(b.rad_points(name, Some(year)) > 0);
        }
        assert!(b.rads.iter().all(|r| track::rule(&r.text).is_some()), "a challenge the game follows keeps its rule");
        // a name of the old version is never a name of the new one, or a new file would be changed
        let names: Vec<(String, String)> = latin1(RENAMES).lines().filter_map(|l| l.split_once('\t')).map(|p| (p.0.to_string(), p.1.to_string())).collect();
        assert!(names.iter().all(|n| !b.points.iter().any(|p| p.0 == n.0) && !b.tasks.iter().any(|t| t.1 == n.0 || t.0 == n.0)));
        assert!(names.iter().filter(|n| b.points.iter().any(|p| p.0 == n.1) || b.tasks.iter().any(|t| t.1 == n.1)).count() >= 90);
    }

    /// Ten goals at most, changed only in the season of the first pick, and kept in the file.
    #[test]
    fn goals_are_picked_once() {
        let mut l = League::parse(&latin1(RULES), "");
        let goals: Vec<String> = l.goals.iter().map(|g| g.1.clone()).collect();
        for g in &goals[..12] {
            assert!(l.pick("Ann Smith", g, 2031));
        }
        assert_eq!(l.marks.len(), goals::PICKS);
        assert!(l.pick("Ann", &goals[0], 2031)); // (dropped again in the same season)
        assert_eq!(l.marks.len(), goals::PICKS - 1);
        assert!(!l.pick("Ann", &goals[0], 2032)); // a season on: fixed
        assert!(l.picking("Bob", 2032));
        let back = League::parse("", &l.lines());
        assert_eq!(back.lines(), l.lines());
        assert!(!back.picking("Ann", 2032));
        // readings come back as readings, not as ranks; a file of the first version (G) too
        let ranks = l.ranks.len();
        l.set_stat("Ann Smith", 2031, "lost", 2);
        let back = League::parse(&latin1(RULES), &(l.lines() + "G\tAnn Smith\t2031\tplayed\t9\n"));
        assert_eq!(back.ranks.len(), ranks);
        assert_eq!((back.stat("Ann", 2031, "lost"), back.stat("Ann", 2031, "played")), (Some(2), Some(9)));
    }

    #[test]
    fn a_roll_keeps_the_rules() {
        let mut l = sample();
        // (Age is used this season, so only Staff's C is left)
        for pick in 0..3 {
            let mut l2 = sample();
            assert!(l2.roll("Ann", 2032, pick));
            assert_eq!(l2.rads.last().unwrap().text, "C");
            // three wheels, each landed on the drawn challenge's own segment
            let w: Vec<&str> = l2.spun.iter().map(|w| w.0[w.1].0.as_str()).collect();
            assert_eq!(w, ["Staff", "Staff", "C"]);
        }
        assert!(l.roll("Ann", 2032, 0));
        assert!(!l.roll("Ann", 2032, 0)); // nothing left this season
        assert!(l.spun.is_empty());
        // a segment weighs the challenges behind it: Bob may draw all three, Age twice as heavy
        let mut l = League::parse("C\tAge\tA\t6\t0\tOld\nC\tAge\tB\t3\t0\tYoung\nC\tStaff\tC\t3\t0\tSize\n", "");
        assert!(l.roll("Bob", 2032, 1));
        assert_eq!(l.spun[0].0, [("Age".to_string(), 2), ("Staff".to_string(), 1)]);
        assert_eq!((l.spun[1].0.len(), l.spun[1].0[l.spun[1].1].0.as_str(), l.rads[0].text.as_str()), (2, "Young", "B"));
        // a client watching reads the same wheels back
        let back = draw::read_spin(spin_text(7, 1234, "Bob Jones", &l.spun).as_bytes()).unwrap();
        assert_eq!(back, (7, 1234, b"Bob Jones".to_vec(), l.spun.clone()));
        assert!(draw::read_spin(b"-").is_none());
    }
}
