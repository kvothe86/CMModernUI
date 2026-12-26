use super::*;
use std::ffi::CString;

// The assistant manager picks the team (option `Assistant`): a menu left of "Clear Squad" on the manager's squad screen.
// He goes by what he sees (his Judging Ability and Tactics, `player_score.rs`), the condition and who can play the next
// match; he names the eleven, the bench, the captain, the playmakers, the set pieces and the penalties, and says in a
// few words why. The menu is the game's own, so the client of a network game has it too and the host does the work.

/// The action id of the menu's items; their value is `Pick as u32`, or one of the ticks.
pub(crate) const ASSISTANT_ACTION: u32 = 0x2a;
const TICK_FILL: u32 = 10;
const TICK_RESERVES: u32 = 11;
const TEAM_REPORT: u32 = 12;
const SEASON_REVIEW: u32 = 9;
const KIT_DESIGNER: u32 = 8;

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Pick { Best, Fit, Rotation, Clear, Best20 }
const ITEMS: [(Pick, &str); 5] = [(Pick::Best, " Best Team"), (Pick::Fit, " Most Fit Team"), (Pick::Rotation, " Squad Rotation"), (Pick::Clear, " Clear Team"), (Pick::Best20, " Best 20 To First Team")];

/// What a manager ticked in the menu and what his assistant said last, by manager.
struct Desk { manager: usize, fill: bool, reserves: bool, club: usize, note: Vec<String>, ask: u32 }
static DESKS: std::sync::Mutex<Vec<Desk>> = std::sync::Mutex::new(Vec::new());

/// The desk of the manager at the current screen.
unsafe fn desk<T>(f: impl FnOnce(&mut Desk) -> T) -> T {
    let slot = read_i16(G_SCREEN_MANAGER_CURRENT_SLOT) as isize as usize * 0x300;
    let manager = read_usize(SCREEN_MANAGER + screen_manager::HUMAN_MANAGER + slot);
    let mut desks = DESKS.lock().unwrap();
    if !desks.iter().any(|d| d.manager == manager) {
        desks.push(Desk { manager, fill: false, reserves: true, club: 0, note: Vec::new(), ask: 3 });
    }
    f(desks.iter_mut().find(|d| d.manager == manager).unwrap())
}

/// The menu in the first cell of `area`, a row of buttons of the squad screen.
pub(crate) unsafe fn assistant_menu(t: &SquadTab, area: u32) {
    let label = |text: &str| copy_text(0xde1f64 as *mut u8, CString::new(text).unwrap().as_ptr() as *const u8);
    label("Assistant");
    let b = t.button(area, 0, 0, 0x30, squad_colour(0xae317e), 0xc, 1, squad_colour(0xae3184), 0xde1f64, 0, 0);
    let menu = t.add_area([0, 0, 0, 0, 0, 0, 0, 0, 0x130, squad_colour(0xae31aa), b]);
    for (value, text) in assistant_picks(t.club, t.reserves) {
        label(text);
        t.menu_item(menu, false, ASSISTANT_ACTION, value);
    }
    label(" Team Report");
    t.menu_item(menu, false, ASSISTANT_ACTION, TEAM_REPORT);
    if on(Opt::SeasonReview) && t.reserves == 0 {
        label(" Season Review");
        t.menu_item(menu, false, ASSISTANT_ACTION, SEASON_REVIEW);
    }
    if on(Opt::Kits) && t.reserves == 0 && exe::database_is_national_team(t.club) == 0 {
        label(" Kit Designer");
        t.menu_item(menu, false, ASSISTANT_ACTION, KIT_DESIGNER);
    }
    if on(Opt::NationalPool) && exe::database_is_national_team(t.club) != 0 {
        label(" National Pool");
        t.menu_item(menu, false, ASSISTANT_ACTION, super::national_pool::NATIONAL_POOL);
    }
    t.separator(menu);
    for (value, text, ticked) in assistant_ticks(t.reserves) {
        label(text);
        t.menu_item(menu, ticked, ASSISTANT_ACTION, value);
    }
}

/// The picks of the menu (their value and row text), for the squad screen and the tactics screen.
pub(crate) unsafe fn assistant_picks(club: usize, reserves: u32) -> Vec<(u32, &'static str)> {
    let twenty = reserves == 0 && exe::database_is_national_team(club) == 0;
    ITEMS.iter().filter(|i| i.0 != Pick::Best20 || twenty).map(|i| (i.0 as u32, i.1)).collect()
}

/// The ticks under them: value, row text, whether ticked.
pub(crate) unsafe fn assistant_ticks(reserves: u32) -> Vec<(u32, &'static str, bool)> {
    let (fill, too) = desk(|d| (d.fill, d.reserves));
    let mut ticks = vec![(TICK_FILL, " Fill Empty Places Only", fill)];
    if reserves == 0 {
        ticks.push((TICK_RESERVES, " Reserves Too", too));
    }
    ticks
}

/// Whether the assistant has something to say about `club`.
pub(crate) unsafe fn assistant_has_note(club: usize) -> bool {
    desk(|d| d.club == club && !d.note.is_empty())
}

/// What the assistant said about `club`, left in the title's band from `top`.
pub(crate) unsafe fn assistant_note(club: usize, top: i32) {
    let note = desk(|d| if d.club == club { d.note.clone() } else { Vec::new() });
    if note.is_empty() {
        return;
    }
    // (loose widgets: the band is one too, and an area would be drawn before it)
    for (row, line) in note.iter().take(3).enumerate() {
        let y = top + 1 + row as i32 * 11;
        picture_at([0x72, y, 0x186, y + 11], &format!("rich:{line}"));
    }
}

/// Whether the button "Save" of line-up `number` asks "Sure?".
pub(crate) unsafe fn asked_to_save(number: u32) -> bool {
    desk(|d| d.ask == number)
}

/// Any other click on the squad screen: the note goes.
pub(crate) unsafe fn assistant_note_read() {
    desk(|d| (d.note, d.ask) = (Vec::new(), 3));
}

/// Carries out a click in the menu; returns the screen's answer: -11 to build it again, -4 for another screen.
pub(crate) unsafe fn assistant_click(value: u32, club: usize, reserves: u32, fixture: usize) -> i32 {
    // (the only one on another club's screen)
    if value == super::scout_page::SCOUT_REPORT {
        super::scout_page::scout_report_open(club);
        return -4;
    }
    match value {
        TICK_FILL => desk(|d| d.fill = !d.fill),
        TICK_RESERVES => desk(|d| d.reserves = !d.reserves),
        _ => {}
    }
    if value == TICK_FILL || value == TICK_RESERVES || exe::human_manager_current_controls_club(club, 0, 1) == 0 {
        return -11;
    }
    let (fill, with_reserves) = desk(|d| (d.fill, d.reserves));
    let side = Side { club, team: reserves, fixture, with_reserves };
    if value == TEAM_REPORT {
        team_report_open(&side);
        return -4;
    }
    if value == super::national_pool::NATIONAL_POOL {
        super::national_pool::national_pool_open(club);
        return -4;
    }
    if value == KIT_DESIGNER {
        kits_open(club);
        return -4;
    }
    if value == SEASON_REVIEW {
        own_news::season_open(club);
        return -4;
    }
    let Some(&(pick, _)) = ITEMS.iter().find(|i| i.0 as u32 == value) else {
        let mut ask = desk(|d| d.ask);
        if let Some(note) = lineup_click(&side, value, &mut ask) {
            desk(|d| (d.club, d.note, d.ask) = (club, note, ask));
        }
        return -11;
    };
    let note = match pick {
        Pick::Clear => {
            exe::tactics_clear_or_restore_selection(read_usize(G_TACTICS), club, reserves, 1, 0);
            Vec::new()
        }
        Pick::Best20 => side.best_twenty(),
        _ => side.pick(pick, if fill { side.selection() } else { [0; 20] }, fill).1,
    };
    desk(|d| (d.club, d.note) = (club, note));
    -11
}

pub(crate) fn from_latin1(bytes: &[u8]) -> String {
    bytes.iter().take_while(|&&c| c != 0).map(|&c| c as char).collect()
}

pub(crate) fn to_latin1(text: &str) -> Vec<u8> {
    text.chars().map(|c| if (c as u32) < 256 { c as u8 } else { b'?' }).collect()
}

/// The name a person goes by: his nickname or common name, else his surname.
pub(crate) unsafe fn known_name(staff: usize) -> String {
    staff_name(staff, 5)
}

/// A person's full name as the lists show it.
pub(crate) unsafe fn full_name(staff: usize) -> String {
    staff_name(staff, 1)
}

/// `style`: see `database_format_staff_name`.
unsafe fn staff_name(staff: usize, style: u32) -> String {
    let mut name = [0u8; 0xc8];
    exe::database_format_staff_name(staff, name.as_mut_ptr() as usize, 0xc8, style);
    from_latin1(&name)
}

/// A slot's label by its position code: role bit 1 GK, 2 SW, 4 D, 8 DM (a wing back on a side), 0x10 M, 0x20 AM, 0x40 F;
/// side 0x80 left, 0x800 right, else centre.
pub(crate) fn slot_label(code: u32) -> &'static str {
    let side = |l: [&'static str; 3]| l[if code & 0x80 != 0 { 0 } else if code & 0x800 != 0 { 1 } else { 2 }];
    match code & 0x7f {
        1 => "GK",
        2 => "SW",
        4 => side(["DL", "DR", "DC"]),
        8 => side(["WBL", "WBR", "DMC"]),
        0x20 => side(["AML", "AMR", "AMC"]),
        0x40 => side(["FL", "FR", "FC"]),
        _ => side(["ML", "MR", "MC"]),
    }
}

/// The labels of the eleven places of the current manager's tactic.
pub(crate) unsafe fn tactic_labels() -> Option<[&'static str; 11]> {
    let formation = exe::human_manager_get_active_tactic(read_usize(G_HUMAN_MANAGER), 0usize);
    (formation != 0).then(|| core::array::from_fn(|k| slot_label(exe::formation_get_slot_position(formation, k as u32, 0) as u32)))
}

/// "4-3-3": defenders, then defensive, central and attacking midfielders where there are any, and forwards.
pub(crate) fn shape(labels: &[&str]) -> String {
    let count = |p: &[&str]| labels.iter().filter(|l| p.iter().any(|x| l.starts_with(x))).count();
    let (dm, am) = (count(&["DM"]), count(&["AM"]));
    let lines = [count(&["SW", "D", "WB"]) - dm, dm, count(&["M"]), am, count(&["F"])];
    lines.iter().enumerate().filter(|(i, n)| **n > 0 || i % 2 == 0).map(|(_, n)| n.to_string()).collect::<Vec<_>>().join("-")
}

/// A position group of the bench: 0 keeper, 1 central defence, 2 full backs, 3 central midfield, 4 wide, 5 attacking
/// midfield, 6 strikers, 7 defensive midfield.
fn bench_group(label: &str) -> usize {
    match label {
        "GK" => 0,
        "DC" | "SW" => 1,
        "DL" | "DR" | "WBL" | "WBR" => 2,
        "DMC" => 7,
        "MC" => 3,
        "AMC" => 5,
        l if l.starts_with('F') => 6,
        _ => 4,
    }
}

/// What the bench must cover, most needed first: a keeper, then each group of the eleven by its number of places (a pair
/// of flanks counts as one), then a second man for the groups of two or more, and so on.
fn bench_wants(labels: &[&'static str]) -> Vec<Vec<&'static str>> {
    let mut groups: Vec<(usize, usize, Vec<&'static str>)> = Vec::new();
    for (order, g) in [1, 7, 3, 6, 2, 4, 5].into_iter().enumerate() {
        let mut own: Vec<&str> = labels.iter().copied().filter(|l| bench_group(l) == g).collect();
        let n = own.len();
        if n > 0 {
            own.sort();
            own.dedup();
            groups.push((if g == 2 || g == 4 { n.div_ceil(2) } else { n }, order, own));
        }
    }
    groups.sort_by_key(|g| (core::cmp::Reverse(g.0), g.1));
    let mut wants = vec![vec!["GK"]];
    for round in 1..=groups.first().map_or(0, |g| g.0) {
        wants.extend(groups.iter().filter(|g| g.0 >= round).map(|g| g.2.clone()));
    }
    wants
}

/// How much of a player is left at a fit of 1 to 20 for a place.
fn fit_factor(fit: i32) -> f64 {
    match fit {
        18.. => 1.0,
        15..=17 => 0.92,
        12..=14 => 0.78,
        9..=11 => 0.55,
        5..=8 => 0.3,
        _ => 0.05,
    }
}

/// How much to rotate against an opponent, by the reputations: 0.1 (at least as strong as we are) to 1 (much weaker).
fn rotation_weight(own: i32, opponent: Option<i32>) -> f64 {
    match opponent {
        Some(o) if own > 0 => ((1.15 - o as f64 / own as f64) / 0.55).clamp(0.1, 1.0),
        _ => 0.6,
    }
}

/// The outfield players kept whatever their appearances.
fn rotation_core(weight: f64) -> usize {
    (11.0 - 7.0 * weight).round().clamp(4.0, 10.0) as usize
}

/// The weight of the others by their share of the most appearances in the squad.
fn rotation_factor(weight: f64, share: f64) -> f64 {
    1.0 - 0.3 * weight * (share - 0.5)
}

#[derive(Clone, Copy)]
pub(crate) struct Candidate { pub(crate) staff: usize, condition: i32, short_of_fitness: bool, rotation: f64, grey: bool }

impl Candidate {
    pub(crate) unsafe fn new(staff: usize) -> Self {
        Candidate { staff, condition: 100, short_of_fitness: false, rotation: 1.0, grey: read_i32(staff) >= read_i32(G_STAFF_COUNT) }
    }
    unsafe fn player(&self) -> usize {
        Staff(self.staff).player().addr()
    }
    pub(crate) unsafe fn keeper(&self) -> bool {
        read_i8(self.player() + player_sheet::GOALKEEPER) >= 15
    }
}

/// How the assistant looks at players for a pick.
pub(crate) struct Eye { pub(crate) pick: Pick, pub(crate) judge: Judge }

impl Eye {
    /// His idea of a player's fit for a place: off by up to a quarter of what his Tactics is short of 20.
    unsafe fn fit(&self, c: &Candidate, label: &str) -> i32 {
        let real = position_fit(c.player(), label);
        if real <= 3 {
            return real.max(1);
        }
        let kind = 100 + label.bytes().fold(0u64, |h, b| h * 31 + b as u64);
        (real as f64 + fixed_error(self.judge.id, read_i32(c.staff), kind) * (20.0 - self.judge.tactics).max(0.0) / 4.0).round().clamp(1.0, 20.0) as i32
    }
    /// How good he is in a place, his fitness aside.
    pub(crate) unsafe fn quality(&self, c: &Candidate, label: &str) -> f64 {
        self.judge.score_at(c.staff, label).max(0.1) * fit_factor(self.fit(c, label))
    }
    unsafe fn score(&self, c: &Candidate, label: &str) -> f64 {
        let condition = c.condition as f64;
        let tired = |rate: f64| 1.0 - (90.0 - condition).max(0.0) * rate;
        let fresh = match self.pick {
            Pick::Best20 => 1.0,
            Pick::Fit if condition >= 92.0 => 1.0 + (condition - 92.0) * 0.01,
            Pick::Fit => 0.35 + (condition - 60.0).max(0.0) * 0.01,
            Pick::Rotation => tired(0.02) * c.rotation,
            _ => tired(0.015),
        };
        let fresh = fresh.max(0.05) * if !c.short_of_fitness { 1.0 } else if self.pick == Pick::Fit { 0.4 } else { 0.75 };
        // a keeper never plays outfield
        let score = self.quality(c, label) * fresh * if label != "GK" && c.keeper() { 0.001 } else { 1.0 };
        // a grey player only where no real one is left
        if c.grey { score * 1e-6 - 1.0 } else { score }
    }
    /// The best score in one of the places.
    unsafe fn best(&self, c: &Candidate, labels: &[&str]) -> f64 {
        let mut best = f64::MIN;
        for label in labels {
            best = best.max(self.score(c, label));
        }
        best
    }

    /// The players of `pool` for the places: those few can fill first, then changes while the total gains.
    pub(crate) unsafe fn eleven(&self, pool: &[Candidate], places: &[&str]) -> Vec<Option<usize>> {
        // (each player's score in each place once: 11 times 50)
        let mut scores = vec![vec![0.0; pool.len()]; places.len()];
        let mut natural = vec![0; places.len()];
        for (s, place) in places.iter().enumerate() {
            for (i, c) in pool.iter().enumerate() {
                scores[s][i] = self.score(c, place);
                natural[s] += (self.fit(c, place) >= 15) as usize;
            }
        }
        best_places(&scores, &natural)
    }
}

/// The best player for each row of `scores` (place, player), the rows with the lowest `natural` first.
fn best_places(scores: &[Vec<f64>], natural: &[usize]) -> Vec<Option<usize>> {
    let n = scores.len();
    let players = scores.first().map_or(0, Vec::len);
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by_key(|&s| natural[s]);
    let mut chosen: Vec<Option<usize>> = vec![None; n];
    for &s in &order {
        chosen[s] = (0..players).filter(|&i| !chosen.contains(&Some(i))).max_by(|&x, &y| scores[s][x].total_cmp(&scores[s][y]));
    }
    for _ in 0..6 {
        let mut better = false;
        for s in 0..n {
            for t in s + 1..n {
                let worth = |place: usize, who: Option<usize>| who.map_or(0.0, |i| scores[place][i]);
                if worth(s, chosen[t]) + worth(t, chosen[s]) > worth(s, chosen[s]) + worth(t, chosen[t]) + 0.01 {
                    chosen.swap(s, t);
                    better = true;
                }
            }
            for i in 0..players {
                if !chosen.contains(&Some(i)) && chosen[s].is_none_or(|x| scores[s][i] > scores[s][x] + 0.01) {
                    chosen[s] = Some(i);
                    better = true;
                }
            }
        }
        if !better {
            break;
        }
    }
    chosen
}

/// The team a pick is for.
pub(crate) struct Side {
    pub(crate) club: usize,
    /// 0 the first team, 1 the reserves.
    pub(crate) team: u32,
    /// Its next match, 0 when none is known.
    pub(crate) fixture: usize,
    /// The first team may use the reserve squad.
    pub(crate) with_reserves: bool,
}

impl Side {
    /// Who picks: the club's assistant; for a national team, which has no staff, that of its manager's club, else the
    /// manager himself (he sees everything there).
    pub(crate) unsafe fn judge(&self) -> Option<(usize, Judge)> {
        let national = exe::database_is_national_team(self.club) != 0;
        let mut who = exe::database_get_club_assistant(self.club);
        if who == 0 {
            let manager = exe::database_get_club_manager(self.club);
            if manager != 0 && !Staff(manager).club_job().is_null() {
                who = exe::database_get_club_assistant(Staff(manager).club_job());
            }
            if who == 0 && national {
                who = manager;
            }
        }
        Some((who, Judge::new(who, national)?))
    }

    /// The selection now: eleven places and nine substitutes, 0 empty.
    pub(crate) unsafe fn selection(&self) -> [usize; 20] {
        core::array::from_fn(|k| unsafe { exe::tactics_get_selected_player(read_usize(G_TACTICS), self.club, k as u32, self.team as i32) })
    }

    /// Whether a player can play the next match (without one: is not injured).
    pub(crate) unsafe fn available(&self, staff: usize) -> bool {
        exe::injury_get_player_injury_status(read_usize(G_INJURY), staff) != 2
            && (self.fixture == 0 || exe::is_player_available_for_match(staff, self.fixture, self.club, G_CURRENT_DATE) != 0)
    }

    pub(crate) unsafe fn candidates(&self) -> Vec<Candidate> {
        let mut pool = Vec::new();
        for staff in squad_players(self.club) {
            let reserve = read_u8(staff + staff::PLAYING_SQUAD) & 2 != 0;
            if (if self.team != 0 { reserve } else { self.with_reserves || !reserve }) && self.available(staff) {
                pool.push(Candidate {
                    condition: exe::injury_get_condition(read_usize(G_INJURY), staff, 1) as i32,
                    short_of_fitness: exe::injury_get_player_injury_status(read_usize(G_INJURY), staff) == 1,
                    ..Candidate::new(staff)
                });
            }
        }
        pool
    }

    /// Squad rotation: the squad takes turns by this season's appearances, the more so the weaker the opponent; the best
    /// few stay, and the keeper. Returns the weight and the number kept.
    unsafe fn rotate(&self, eye: &Eye, pool: &mut [Candidate], places: &[&str]) -> (f64, usize) {
        let reputation = |club: usize| read_i16(club + club::REPUTATION) as i32;
        let opponent = (self.fixture != 0).then(|| {
            let f = Fixture(self.fixture);
            if f.home_club().addr() == self.club { f.away_club().addr() } else { f.home_club().addr() }
        });
        let weight = rotation_weight(reputation(self.club), opponent.filter(|&o| o != 0).map(|o| unsafe { reputation(o) }));
        let category = if exe::database_is_national_team(self.club) != 0 { 5 } else { 6 };
        let mut played = Vec::new();
        for c in pool.iter() {
            let record = exe::playerstats_get_category_record(read_usize(G_PLAYER_STATS), c.player(), category);
            played.push(if record != 0 { read_u8(record) as f64 } else { 0.0 });
        }
        let most = played.iter().copied().fold(1.0, f64::max);
        let outfield: Vec<&str> = places.iter().copied().filter(|l| *l != "GK").collect();
        let mut best = Vec::new();
        for (i, c) in pool.iter().enumerate() {
            if !c.grey && !c.keeper() && read_u8(c.staff + staff::PLAYING_SQUAD) & 2 == 0 {
                let mut quality: f64 = 0.0;
                for label in &outfield {
                    quality = quality.max(eye.quality(c, label));
                }
                best.push((i, quality));
            }
        }
        best.sort_by(|a, b| b.1.total_cmp(&a.1));
        let kept = rotation_core(weight);
        for (i, c) in pool.iter_mut().enumerate() {
            let stays = c.keeper() || best.iter().take(kept).any(|b| b.0 == i);
            c.rotation = if stays { 1.0 + 0.15 * weight } else { rotation_factor(weight, played[i] / most) } * if read_u8(c.staff + staff::PLAYING_SQUAD) & 2 != 0 { 0.3 } else { 1.0 };
        }
        (weight, kept)
    }

    /// Picks the team and writes it: `fixed` the places that stay (0 empty). Returns the players he put in and his note.
    pub(crate) unsafe fn pick(&self, pick: Pick, fixed: [usize; 20], fill: bool) -> (Vec<usize>, Vec<String>) {
        let (Some((who, judge)), Some(places)) = (self.judge(), tactic_labels()) else {
            return (Vec::new(), vec!["There is no one to pick the team.".into()]);
        };
        let tactics = read_usize(G_TACTICS);
        let before = self.selection();
        let eye = Eye { pick, judge };
        let mut pool = self.candidates();
        let rotation = (pick == Pick::Rotation).then(|| self.rotate(&eye, &mut pool, &places));

        // the eleven: the empty places together
        let mut eleven: [usize; 11] = core::array::from_fn(|k| fixed[k]);
        let empty: Vec<usize> = (0..11).filter(|&k| eleven[k] == 0).collect();
        let free: Vec<Candidate> = pool.iter().copied().filter(|c| !fixed.contains(&c.staff)).collect();
        let labels: Vec<&str> = empty.iter().map(|&k| places[k]).collect();
        let mut put_in = Vec::new();
        for (k, choice) in eye.eleven(&free, &labels).into_iter().enumerate() {
            if let Some(i) = choice {
                eleven[empty[k]] = free[i].staff;
                put_in.push(free[i].staff);
            }
        }
        let starters = put_in.len();

        // the bench: one for each group of places, natural there if there is one, then the best of the rest
        let named = if self.fixture != 0 { (read_u8(self.fixture + fixture::SQUAD_RULES) & 0xf) as usize } else { 0 };
        let seats = if (1..=9).contains(&named) { named } else { 9 };
        let mut bench: Vec<usize> = fixed[11..].iter().copied().filter(|&s| s != 0).take(seats).collect();
        let wants = bench_wants(&places);
        let outfield: Vec<&str> = places.iter().copied().filter(|l| *l != "GK").collect();
        let natural = |staff: usize, labels: &[&str]| labels.iter().any(|l| unsafe { position_fit(Staff(staff).player().addr(), l) } >= 15);
        let mut kept = bench.clone();
        let mut want = 0;
        while bench.len() < seats {
            // (a kept substitute counts for the first want he fits)
            while let Some(at) = wants.get(want).and_then(|w| kept.iter().position(|&s| natural(s, w))) {
                kept.remove(at);
                want += 1;
            }
            let labels = wants.get(want).unwrap_or(&outfield);
            let mut left = Vec::new();
            for c in pool.iter().filter(|c| !eleven.contains(&c.staff) && !bench.contains(&c.staff)) {
                left.push((want < wants.len() && !c.grey && natural(c.staff, labels), eye.best(c, labels), c.staff));
            }
            let Some(best) = left.into_iter().max_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1))) else { break };
            bench.push(best.2);
            put_in.push(best.2);
            want += 1;
        }

        // written: the old selection cleared (the game keeps it for "Undo Clear"), then place by place
        exe::tactics_clear_or_restore_selection(tactics, self.club, self.team, 1, 0);
        for (slot, &staff) in eleven.iter().enumerate().chain(bench.iter().enumerate().map(|(k, s)| (k + 11, s))) {
            if staff != 0 {
                exe::tactics_set_selected_player(tactics, self.club, slot as u32, staff, self.team);
            }
        }
        let value = |staff: usize, at: usize| unsafe { read_i8(Staff(staff).player().addr() + at) } as i32;
        let captain = (0..11).filter(|&k| eleven[k] != 0).max_by_key(|&k| value(eleven[k], 0x2f)); // Influence
        if let Some(slot) = captain {
            exe::tactics_set_captain_from_slot(tactics, self.club, slot as i8, self.team);
        }
        let runners: Vec<usize> = (0..11).filter(|&k| eleven[k] != 0 && places[k] != "GK").map(|k| eleven[k]).collect();
        let first_two = |rate: &dyn Fn(usize) -> i32| {
            let mut by = runners.clone();
            by.sort_by_key(|&s| -rate(s));
            by.truncate(2);
            by
        };
        // free kicks left and right (Set Pieces), corners left and right (Corners)
        for (role, at) in [player_sheet::FREE_KICKS, player_sheet::FREE_KICKS, player_sheet::CORNERS, player_sheet::CORNERS].into_iter().enumerate() {
            for (choice, staff) in first_two(&|s| value(s, at)).into_iter().enumerate() {
                exe::tactics_set_set_piece_taker(tactics, self.club, role as u32, choice as u32, staff, self.team);
            }
        }
        let shown = |staff: usize, at: usize| shown_value(value(staff, at), unsafe { read_i16(Staff(staff).player().addr() + 5) } as i32) as i32;
        for (choice, staff) in first_two(&|s| shown(s, 0x43) + shown(s, player_sheet::PASSING)).into_iter().enumerate() {
            exe::tactics_set_playmaker(tactics, self.club, choice as u32, staff, self.team);
        }

        let name = full_name(who);
        if fill {
            let places = |n: usize| if n == 1 { "1 place".to_string() } else { format!("{n} places") };
            let note = match (starters, put_in.len() - starters) {
                (0, 0) => "The team is complete.".to_string(),
                (0, b) => format!("Filled {} on the bench.", places(b)),
                (x, 0) => format!("Filled {} in the eleven.", places(x)),
                (x, b) => format!("Filled {} in the eleven, {} on the bench.", places(x), places(b)),
            };
            return (put_in, vec![name, note]);
        }

        // the penalties: the manager's list, the squad by Penalties, keepers and grey players last
        let mut kickers: Vec<&Candidate> = pool.iter().collect();
        if self.team == 0 {
            kickers.sort_by_key(|c| (c.grey, unsafe { c.keeper() }, -shown(c.staff, player_sheet::PENALTIES)));
            let humans = read_usize(G_HUMAN_MANAGER);
            for place in 0..50 {
                exe::human_manager_clear_squad_number(humans, place, 0);
            }
            for (place, c) in kickers.iter().take(50).enumerate() {
                exe::human_manager_set_squad_number_player(humans, place as u32, c.staff, 0);
            }
        }
        let changes = eleven.iter().filter(|s| **s != 0 && !before[..11].contains(s)).count();
        let mut note = vec![format!("{name}: {}, {}", shape(&places), match changes { 0 => "no changes".into(), 1 => "1 change".into(), n => format!("{n} changes") })];

        // why: a few words, as many as fit on the line
        let mut reasons = Vec::new();
        if let Some((weight, kept)) = rotation {
            let how = if weight >= 0.75 { "Full rotation" } else if weight >= 0.35 { "Some rotation" } else { "Hardly any rotation" };
            reasons.push(format!("{how}, {kept} regulars kept"));
        }
        let outs: Vec<usize> = before[..11].iter().copied().filter(|s| *s != 0 && !eleven.contains(s)).collect();
        for &out in &outs {
            match pool.iter().find(|c| c.staff == out) {
                Some(c) if c.condition < 90 => reasons.push(format!("{} rested ({}%)", known_name(out), c.condition)),
                None => reasons.push(format!("{} not available", known_name(out))),
                _ => {}
            }
        }
        for k in 0..11 {
            if eleven[k] != 0 && position_fit(Staff(eleven[k]).player().addr(), places[k]) < 15 {
                reasons.push(format!("{} at {}", known_name(eleven[k]), places[k]));
            }
        }
        let ins = eleven.iter().filter(|s| **s != 0 && !before[..11].contains(s));
        for (&i, &out) in ins.zip(&outs) {
            // two of one name ("Evers for Evers"): in full
            let name = |s| unsafe { if known_name(i) == known_name(out) { full_name(s) } else { known_name(s) } };
            reasons.push(format!("{} for {}", name(i), name(out)));
        }
        let mut line = String::new();
        for reason in reasons {
            let longer = if line.is_empty() { reason } else { format!("{line}. {reason}") };
            if text_width(1, &to_latin1(&longer)) > pixels(0x72, 0x176) - 8 {
                break;
            }
            line = longer;
        }
        note.push(line);
        if let Some(slot) = captain {
            let kicker = kickers.iter().find(|c| self.team == 0 && eleven.contains(&c.staff)).map_or(String::new(), |c| format!(", penalties {}", unsafe { known_name(c.staff) }));
            note.push(format!("Captain {}{kicker}", known_name(eleven[slot])));
        }
        (put_in, note)
    }

    /// The best twenty (two keepers) to the first team, the others to the reserves or the club's second team.
    unsafe fn best_twenty(&self) -> Vec<String> {
        let (Some((who, judge)), Some(places)) = (self.judge(), tactic_labels()) else { return Vec::new() };
        let name = full_name(who);
        let contracts = read_usize(G_CONTRACT_MANAGER);
        let mut is_first = 0u32;
        let pair = exe::club_get_linked_b_team(self.club, &mut is_first, 1);
        let (top, second) = if pair == 0 { (self.club, 0) } else if is_first != 0 { (self.club, pair) } else { (pair, self.club) };
        if pair == 0 && exe::database_club_has_reserve_squad(self.club) as u8 == 0 {
            return vec![name, "The club has no reserve squad.".into()];
        }
        let mut pool = Vec::new();
        for owner in [top, second] {
            for staff in if owner == 0 { Vec::new() } else { squad_players(owner) } {
                let c = Candidate::new(staff);
                // (of the second team only those the game lets up)
                if !c.grey && (owner == top || exe::contract_manager_get_squad_placement(contracts, staff, top) == 3) {
                    pool.push(c);
                }
            }
        }
        let eye = Eye { pick: Pick::Best20, judge };
        let mut order = Vec::new();
        for c in &pool {
            let keeper = c.keeper();
            let mut value: f64 = 0.0;
            for label in places.iter().filter(|l| (**l == "GK") == keeper) {
                value = value.max(eye.quality(c, label));
            }
            order.push((value, keeper, c.staff));
        }
        order.sort_by(|a, b| b.0.total_cmp(&a.0));
        let first: Vec<usize> = order.iter().filter(|c| c.1).take(2).chain(order.iter().filter(|c| !c.1).take(18)).map(|c| c.2).collect();
        let (mut up, mut down, mut refused) = (0, 0, 0);
        for c in &pool {
            let to_first = first.contains(&c.staff);
            if second != 0 {
                let at_top = || unsafe { Staff(c.staff).club_job().addr() } == top;
                if to_first != at_top() {
                    let answer = if to_first {
                        const MOVE_TO_FIRST_TEAM: usize = 0x4cc0b0; // CONTRACT_MANAGER::move_to_first_team
                        let up: unsafe extern "thiscall" fn(usize, usize, usize) -> u32 = core::mem::transmute(MOVE_TO_FIRST_TEAM);
                        up(contracts, c.staff, top)
                    } else {
                        exe::contract_manager_move_to_reserves(contracts, c.staff, top)
                    };
                    *(if answer == 0 || at_top() != to_first { &mut refused } else if to_first { &mut up } else { &mut down }) += 1;
                }
            } else if to_first == (read_u8(c.staff + staff::PLAYING_SQUAD) & 2 != 0) {
                exe::staff_set_squad_flags(c.staff, if to_first { 1 } else { 2 });
                exe::tactics_remove_player_from_selection(read_usize(G_TACTICS), self.club, c.staff, to_first as u32, 1);
                *(if to_first { &mut up } else { &mut down }) += 1;
            }
        }
        let rest = if refused > 0 { format!(", {refused} could not go") } else { String::new() };
        vec![name, format!("The best {} in the first team", first.len()), format!("{up} up, {down} down{rest}")]
    }
}

#[test]
fn the_bench_covers_every_line() {
    let first = |xi: &[&'static str]| bench_wants(xi).iter().map(|g| g[0]).collect::<Vec<_>>();
    let xi = ["GK", "DL", "DC", "DC", "DR", "DMC", "ML", "MC", "MC", "MR", "FC"];
    assert_eq!(first(&xi), ["GK", "DC", "MC", "DMC", "FC", "DL", "ML", "DC", "MC"]);
    assert_eq!(shape(&xi[1..]), "4-1-4-1");
}

#[test]
fn rotation_follows_opponent_and_games() {
    assert_eq!((rotation_weight(8000, Some(4000)), rotation_core(1.0)), (1.0, 4));
    assert_eq!((rotation_weight(8000, Some(9000)), rotation_core(0.1)), (0.1, 10));
    assert!(rotation_factor(1.0, 1.0) < rotation_factor(1.0, 0.0));
}

#[test]
fn places_go_to_the_best_total() {
    // the first player is best in both places, the second only useful in the first
    assert_eq!(best_places(&[vec![10.0, 9.0], vec![9.5, 1.0]], &[2, 1]), [Some(1), Some(0)]);
    assert_eq!(best_places(&[vec![1.0], vec![2.0]], &[0, 0]), [None, Some(0)]);
}
