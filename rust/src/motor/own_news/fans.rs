// The supporters' mood (option `Fans`): 0 to 100 for each human manager's club, 60 at first. A win lifts it, a defeat hurts,
// once a week it drifts back to 55 and nudges the average attendance (club +0x73) by (mood - 55) / 2000, at most 12% from
// where it was and never past the ground's capacity. Once a month the Supporters' Trust writes a letter. Kept in
// `cmui_fans_<game>.txt`: club index, mood, day of the last result counted, the first attendance, month of the last
// letter, week of the last drift.
use super::*;

const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const WRITERS: [&str; 12] = [
    "Margaret Ollerenshaw", "Dennis Pickersgill", "Brenda Hargreaves", "Alan Fothergill", "Sheila Tattersall", "Keith Bamforth",
    "Maureen Cuthbertson", "Roy Entwistle", "Gwen Prothero", "Harold Spivey", "Dorothy Kettlewell", "Trevor Lightowler",
];

struct Fan {
    seed: usize,
    mood: i32,
    last_day: i32,
    base: i32,
    letter: i32,
    week: i32,
}

static mut STATE: Vec<Fan> = Vec::new();
static mut FILE: String = String::new();

unsafe fn load() {
    let Some(file) = side_files::file("cmui_fans") else { return };
    if file == FILE {
        return;
    }
    let Some(text) = side_files::read_text(&file) else { return };
    STATE.clear();
    for l in text.lines() {
        let f: Vec<i32> = l.split('\t').filter_map(|x| x.parse().ok()).collect();
        if f.len() == 6 && f[0] >= 0 {
            STATE.push(Fan { seed: f[0] as usize, mood: f[1].clamp(0, 100), last_day: f[2], base: f[3], letter: f[4], week: f[5] });
        }
    }
    FILE = file;
}

pub(super) unsafe fn forget() {
    STATE.clear();
    FILE.clear();
}

unsafe fn save() {
    let out: String = STATE.iter().map(|s| format!("{}\t{}\t{}\t{}\t{}\t{}\n", s.seed, s.mood, s.last_day, s.base, s.letter, s.week)).collect();
    side_files::write(&FILE, out);
}

/// The mood's word.
pub(super) fn word(mood: i32) -> &'static str {
    match mood {
        85.. => "Ecstatic",
        70.. => "Happy",
        50.. => "Content",
        30.. => "Restless",
        _ => "Angry",
    }
}

/// What one played match does to the mood.
fn delta(goals_for: i32, against: i32, home: bool) -> i32 {
    let big = (goals_for - against).abs() >= 3;
    match goals_for.cmp(&against) {
        std::cmp::Ordering::Greater => 5 + (!home) as i32 + 2 * big as i32,
        std::cmp::Ordering::Equal => (!home) as i32,
        std::cmp::Ordering::Less => -6 - 2 * home as i32 - 3 * big as i32,
    }
}

/// The mood of a human manager's club, when it is known.
unsafe fn mood_of(club: usize) -> Option<i32> {
    let seed = reports::seed_of(club)?;
    STATE.iter().find(|s| s.seed == seed).map(|s| s.mood)
}

/// The diary's daily tick (host): the new results, the weekly drift and crowds, the monthly letter.
pub(super) unsafe fn tick(year: i32, month: i32) {
    load();
    if FILE.is_empty() {
        return;
    }
    let (doy, yr) = (rd::<i16>(TODAY) as i32, rd::<i16>(TODAY + 2) as i32);
    let today = yr * 366 + doy;
    let now = year * 12 + month;
    let mut changed = false;
    for (staff, _) in challenge::human_list() {
        let club = rd::<usize>(staff + 0x39);
        let Some(seed) = (readable(club, 0x80)).then(|| reports::seed_of(club)).flatten() else { continue };
        let name = latin1(&game_text(club + 4, 51)).into_owned();
        let results = results(seed as i32);
        let at = match STATE.iter().position(|s| s.seed == seed) {
            Some(i) => i,
            None => {
                // (first seen: what was played before counts for nothing)
                let last = results.iter().map(|r| r.day).max().unwrap_or(today - 1);
                STATE.push(Fan { seed, mood: 60, last_day: last, base: attendance(club).unwrap_or(0), letter: now, week: today / 7 });
                changed = true;
                STATE.len() - 1
            }
        };
        let s = &mut STATE[at];
        // the new results, oldest first (friendlies pass without a word)
        let mut fresh: Vec<_> = results.iter().filter(|r| r.day > s.last_day).collect();
        fresh.reverse();
        for r in fresh {
            s.last_day = r.day;
            changed = true;
            if form::friendly(r.comp) {
                continue;
            }
            s.mood = (s.mood + delta(r.goals_for, r.against, r.home)).clamp(0, 100);
        }
        // once a week: the mood drifts toward 55, the crowds follow the mood
        if today / 7 > s.week {
            s.week = today / 7;
            s.mood = (s.mood + (55 - s.mood).signum()).clamp(0, 100);
            changed = true;
            if s.base <= 0 {
                s.base = attendance(club).unwrap_or(0);
            }
            let _ = crowd(club, s.base, s.mood);
        }
        // the Supporters' Trust's letter, on the first tick of a new month
        if now > s.letter {
            s.letter = now;
            changed = true;
            let (py, pm) = if month == 1 { (year - 1, 12) } else { (year, month - 1) };
            let (mut w, mut d, mut l, mut gf, mut ga) = (0, 0, 0, 0, 0);
            for r in results.iter().filter(|r| !form::friendly(r.comp) && diary::month_of(r.day % 366, r.day / 366) == pm && r.day / 366 == py) {
                match r.letter() {
                    b'W' => w += 1,
                    b'D' => d += 1,
                    _ => l += 1,
                }
                gf += r.goals_for;
                ga += r.against;
            }
            let (head, body, face) = letter(&name, s.mood, (w, d, l, gf, ga), pm, (seed as u32) ^ (now as u32).wrapping_mul(0x9e37_79b9));
            // (no portrait: the staff faces are men, the Trust chairs half women: "Gwen" had a man's face)
            let _ = face;
            staff::post(staff, club, &head, body, None, &[]);
        }
    }
    if changed {
        save();
    }
}

/// A club's mood as the text of the gauge's widget, "mood:<0 to 100>|<its word>"; None without one.
pub(crate) unsafe fn mood_text(club: usize) -> Option<String> {
    if !on(Opt::Fans) {
        return None;
    }
    load();
    mood_of(club).map(|m| format!("mood:{m}|{}", word(m)))
}

/// A club's last ten results of the last 200 days, newest first.
unsafe fn results(club: i32) -> Vec<form::Result_> {
    let (day, year) = (rd::<i16>(TODAY) as i32, rd::<i16>(TODAY + 2) as i32);
    let start = if day >= 200 { (day - 200, year) } else { (day + 166, year - 1) };
    form::played(club, start, (day, year), 10)
}

/// A club's average attendance (club +0x73).
unsafe fn attendance(club: usize) -> Option<i32> {
    readable(club + 0x73, 4).then(|| rd::<i32>(club + 0x73)).filter(|a| *a > 0)
}

/// The weekly nudge of the crowds: (mood - 55) / 2000 of the average, within 12% of the first
/// figure and the ground's capacity (it never pulls a figure the game moved back). Returns the log line.
unsafe fn crowd(club: usize, base: i32, mood: i32) -> Option<String> {
    let cur = attendance(club)?;
    let s = rd::<usize>(club + 0x69);
    if base <= 0 || !readable(s, 0x48) {
        return None;
    }
    let cap = rd::<i32>(s + 0x3c);
    let step = (cur as i64 * (mood - 55) as i64 / 2000) as i32;
    let new = if step > 0 {
        (cur + step).min((base as i64 * 112 / 100) as i32).min(cap).max(cur)
    } else {
        (cur + step).max((base as i64 * 88 / 100) as i32).min(cur)
    };
    if new == cur {
        return None;
    }
    ((club + 0x73) as *mut i32).write_unaligned(new);
    Some(format!("crowds {cur} -> {new} (base {base}, mood {mood})"))
}

/// The letter: headline, text, the writer's face.
fn letter(club: &str, mood: i32, (w, d, l, gf, ga): (i32, i32, i32, i32, i32), month: i32, seed: u32) -> (String, String, usize) {
    let band = match mood {
        85.. => 0,
        70.. => 1,
        50.. => 2,
        30.. => 3,
        _ => 4,
    };
    let pick = |salt: u32, o: &[&'static str]| cheesecorner::pick(seed, salt, o);
    let open: [[&str; 3]; 5] = [
        ["What a time to be a {c} supporter. The mood on the terraces is as good as anyone remembers.", "Honestly, we are floating. Every member of the Trust has come away from the ground grinning.", "Dare we say it: the whole town is buzzing about {c} again."],
        ["A word from the Trust on behalf of those who stand and sing every week: spirits are high.", "The mood among {c} supporters is a good one, and we wanted you to hear it.", "Plenty of smiles on the way home from the ground lately, and the Trust wanted to say thank you."],
        ["A quick note from the Trust on how the fans are feeling.", "The mood among {c} supporters is steady: not thrilled, not worried.", "The Trust has had its usual month of chat on the terraces and in the pub, and here is the gist."],
        ["The Trust has been hearing some grumbling on the terraces lately, and we thought you should hear it from us.", "Patience is wearing thin among {c} supporters, and we wanted to say so politely.", "A frank word from the Trust: the mood at the ground is not what it was."],
        ["We are writing because {c} supporters are angry, and we would rather tell you so than let it fester.", "The Trust's postbag has never been fuller, and none of it is cheerful reading.", "Something has to change: that is what we hear at every game, and we are passing it on."],
    ];
    let close: [[&str; 3]; 5] = [
        ["Keep doing what you are doing, and we will keep making the noise.", "The Trust will have the flags out for the next home game.", "Whatever you are doing, please do not stop."],
        ["Keep it going and the crowds will keep coming.", "We will be there, home and away, singing for the lads.", "A few more results like these and the ground will be full."],
        ["Give us something to sing about and we will fill the stands.", "We are with you whatever happens, but a winning run would not go amiss.", "Plenty of time left to turn good into great."],
        ["We would like to see more fight and more goals at home.", "A couple of wins would settle things down nicely.", "Please look at the results and the team selection, and give the supporters a reason to come back."],
        ["We ask you to change something: the team, the tactics, anything. The supporters want to see a response.", "Results must improve soon, or the crowds will thin out and the shop will feel it.", "We are asking, politely but firmly, for a change in fortunes. We are not giving up, but patience is running short."],
    ];
    let record = if w + d + l == 0 {
        pick(3, &["There were no league or cup games last month, so we are going on the ones before.", "A month without a competitive match, so there is little new to add on the pitch."]).to_string()
    // by the month's own record, not the mood
    } else if w > l {
        pick(4, &["{m} brought {w} won, {d} drawn and {l} lost, with {gf} goals for and {ga} against.", "Your record for {m} of W{w} D{d} L{l}, {gf} scored and {ga} conceded, will do nicely."]).to_string()
    } else if w == l {
        pick(4, &["{m} brought {w} won, {d} drawn and {l} lost, with {gf} goals for and {ga} against: a mixed bag.", "Your record for {m} of W{w} D{d} L{l}, {gf} scored and {ga} conceded, is neither here nor there."]).to_string()
    } else {
        pick(4, &["{m} brought {w} won, {d} drawn and {l} lost, with {gf} for and {ga} against: that is not good enough.", "Your record for {m} of W{w} D{d} L{l}, {gf} scored and {ga} conceded, has not helped the mood."]).to_string()
    };
    let m = MONTHS[(month.clamp(1, 12) - 1) as usize];
    let record = record.replace("{m}", m).replace("{w}", &w.to_string()).replace("{d}", &d.to_string()).replace("{l}", &l.to_string()).replace("{gf}", &gf.to_string()).replace("{ga}", &ga.to_string());
    // (one chair a club, by its name: a new chair each month read oddly)
    let who = WRITERS[club.bytes().fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32)) as usize % WRITERS.len()];
    let first = pick(1, &open[band]).replace("{c}", club);
    let head = format!("Supporters' Trust letter - {}", word(mood));
    // (paragraphs apart by an empty line, as the staff reports)
    let body = format!("{first} {record}\n\n{}\n\nYours in support,\n\n{who}, Chair of the {club} Supporters' Trust", pick(2, &close[band]));
    (head, body, WRITERS.iter().position(|x| *x == who).unwrap_or(0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn results_move_the_mood() {
        assert_eq!(delta(2, 0, true), 5);
        assert_eq!(delta(4, 0, false), 8);
        assert_eq!(delta(1, 1, true), 0);
        assert_eq!(delta(0, 0, false), 1);
        assert_eq!(delta(0, 1, true), -8);
        assert_eq!(delta(0, 3, false), -9);
        assert_eq!(delta(0, 4, true), -11);
    }

    #[test]
    fn words_and_letters() {
        assert_eq!((word(85), word(70), word(50), word(30), word(29)), ("Ecstatic", "Happy", "Content", "Restless", "Angry"));
        for mood in [0, 20, 40, 60, 80, 100] {
            let (head, body, face) = letter("Dorking", mood, (2, 1, 1, 5, 4), 3, 77);
            assert!(head.len() <= 60 && face < 12 && body.contains("Dorking") && !body.contains('{'));
        }
    }
}
