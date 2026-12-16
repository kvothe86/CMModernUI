//! The supporters' mood (switch `fans`, night 15). Each human manager's club has a mood 0..100
//! (start 60): a win lifts it, a defeat hurts, once a week it drifts back toward 55. The mood
//! reaches the game in two small, bounded ways: the weekly merchandise (`shop.rs`, `merch_share`:
//! (mood - 55) / 3 percent, -8..+15) and the crowds (club +0x73, the average attendance, nudged
//! once a week by (mood - 55) / 2000 of itself, never 12% off the first figure seen and never past
//! the ground's capacity, stadium +0x3c). Once a month the Supporters' Trust writes a letter in
//! the inbox (`staff::post`), and the club header shows a FANS gauge (`gauge`).
//!
//! Kept per game in `cmui_fans_<game>.txt`: one club a line, tab-separated: club index, mood, the
//! day (year x 366 + day of the year) of the last result counted, the first average attendance
//! seen, the month (year x 12 + month) of the last letter, the week (day / 7) of the last drift.
//! Host only: a network client keeps no mood; its gauge asks the host (key 'u').
use crate::*;

const TODAY: usize = 0xae2c90;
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

#[allow(static_mut_refs)]
unsafe fn load() {
    let Some(game) = challenge::game_number() else { return };
    let file = crate::tidy::path("cmui_fans", game, "txt");
    if file == FILE {
        return;
    }
    STATE.clear();
    for l in std::fs::read_to_string(&file).unwrap_or_default().lines() {
        let f: Vec<i32> = l.split('\t').filter_map(|x| x.parse().ok()).collect();
        if f.len() == 6 && f[0] >= 0 {
            STATE.push(Fan { seed: f[0] as usize, mood: f[1].clamp(0, 100), last_day: f[2], base: f[3], letter: f[4], week: f[5] });
        }
    }
    FILE = file;
}

#[allow(static_mut_refs)]
unsafe fn save() {
    let out: String = STATE.iter().map(|s| format!("{}\t{}\t{}\t{}\t{}\t{}\n", s.seed, s.mood, s.last_day, s.base, s.letter, s.week)).collect();
    let _ = std::fs::write(&FILE, out);
}

/// The mood's word.
pub fn word(mood: i32) -> &'static str {
    match mood {
        85.. => "Ecstatic",
        70.. => "Happy",
        50.. => "Content",
        30.. => "Restless",
        _ => "Angry",
    }
}

/// The gauge's colour: red below 30, amber below 50, light green below 70, green above.
fn tint(mood: i32) -> [u8; 3] {
    match mood {
        70.. => [0x3e, 0xc0, 0x6a],
        50.. => [0x9a, 0xd0, 0x5a],
        30.. => [0xe0, 0xa0, 0x30],
        _ => [0xd8, 0x4c, 0x44],
    }
}

/// The host's answer to a client's key 'u' (a club's index): its mood, 4 bytes; empty when none.
#[allow(static_mut_refs)]
pub unsafe fn remote(seed: usize) -> Option<Vec<u8>> {
    if !on(FANS) {
        return Some(Vec::new());
    }
    load();
    Some(STATE.iter().find(|s| s.seed == seed).map_or(Vec::new(), |s| s.mood.to_le_bytes().to_vec()))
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
#[allow(static_mut_refs)]
pub unsafe fn mood_of(club: usize) -> Option<i32> {
    if remote::CLIENT || !on(FANS) {
        return None;
    }
    let seed = finreport::seed_of(club)?;
    STATE.iter().find(|s| s.seed == seed).map(|s| s.mood)
}

/// The share more weekly merchandise the supporters give (percent), for a human club.
pub unsafe fn merch_share(club: usize) -> i32 {
    mood_of(club).map_or(0, |m| ((m - 55) / 3).clamp(-8, 15))
}

/// The club header's mood gauge, drawn in x1..x2 (the band's left half), y1..y2: right-aligned,
/// ending left of the form pills (centred on x2): FANS, five segments, the mood's word.
pub unsafe fn gauge(club: usize, x1: i32, x2: i32, y1: i32, y2: i32) {
    // (a network client asks the host, which keeps every human club's mood: key 'u', 2026-12-06)
    let mood = if remote::CLIENT && on(FANS) {
        let Some(seed) = finreport::seed_of(club) else { return };
        ask_host(&key(b'u', &[seed as u32])).and_then(|b| Some(i32::from_le_bytes(b.get(..4)?.try_into().ok()?)))
    } else {
        mood_of(club)
    };
    let Some(mood) = mood else { return };
    let h = y2 - y1;
    if h < 8 {
        return;
    }
    let font = SMALL_FONT.unwrap_or(0xffff0001);
    let pills = (5 * (h * 14 / 10 + 4) - 4) / 2;
    let right = x2 - pills - 12;
    let (name, label) = (word(mood).as_bytes(), b"FANS");
    let (seg, gap) = (h * 8 / 10, 2);
    let bar = 5 * seg + 4 * gap;
    let word_w = text_width(font, name);
    let left = right - word_w - 8 - bar - 8 - text_width(font, label);
    if left < x1 {
        return;
    }
    let colour = tint(mood);
    // (a dark tile behind it: the band is in the club's colour, any colour)
    pill(left - 6, y1, right + 6, y2, [0x1c, 0x20, 0x27]);
    text_at(left, y1, y2, font, [0xc8, 0xcd, 0xd4], label, 0);
    let bx = left + text_width(font, label) + 8;
    let lit = (mood / 20).min(5);
    for k in 0..5 {
        let x = bx + k * (seg + gap);
        pill(x, y1 + h / 4, x + seg, y2 - h / 4, if k < lit { colour } else { [0x2a, 0x31, 0x3c] });
    }
    text_at(right, y1, y2, font, colour, name, 2);
}

/// The diary's daily tick (host): the new results, the weekly drift and crowds, the monthly letter.
#[allow(static_mut_refs)]
pub unsafe fn tick(year: i32, month: i32) {
    if remote::CLIENT || !on(FANS) {
        return;
    }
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
        let Some(seed) = (readable(club, 0x80)).then(|| finreport::seed_of(club)).flatten() else { continue };
        let name = latin1(&game_text(club + 4, 51)).into_owned();
        let results = form::results(seed as i32, 10);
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
            log(&format!("fans: {name} {} {}-{} -> {}", r.letter() as char, r.goals_for, r.against, s.mood));
        }
        // once a week: the mood drifts toward 55, the crowds follow the mood
        if today / 7 > s.week {
            s.week = today / 7;
            s.mood = (s.mood + (55 - s.mood).signum()).clamp(0, 100);
            changed = true;
            if s.base <= 0 {
                s.base = attendance(club).unwrap_or(0);
            }
            if let Some(line) = crowd(club, s.base, s.mood) {
                log(&format!("fans: {name} {line}"));
            }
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
    // by the month's own record, not the mood (night 15: "W2 D1 L3 ... will do nicely")
    } else if w > l {
        pick(4, &["{m} brought {w} won, {d} drawn and {l} lost, with {gf} goals for and {ga} against.", "Your record for {m} of W{w} D{d} L{l}, {gf} scored and {ga} conceded, will do nicely."]).to_string()
    } else if w == l {
        pick(4, &["{m} brought {w} won, {d} drawn and {l} lost, with {gf} goals for and {ga} against: a mixed bag.", "Your record for {m} of W{w} D{d} L{l}, {gf} scored and {ga} conceded, is neither here nor there."]).to_string()
    } else {
        pick(4, &["{m} brought {w} won, {d} drawn and {l} lost, with {gf} for and {ga} against: that is not good enough.", "Your record for {m} of W{w} D{d} L{l}, {gf} scored and {ga} conceded, has not helped the mood."]).to_string()
    };
    let m = MONTHS[(month.clamp(1, 12) - 1) as usize];
    let record = record.replace("{m}", m).replace("{w}", &w.to_string()).replace("{d}", &d.to_string()).replace("{l}", &l.to_string()).replace("{gf}", &gf.to_string()).replace("{ga}", &ga.to_string());
    // (one chair a club, by its name: a new chair each month read oddly, night 15 play)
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
