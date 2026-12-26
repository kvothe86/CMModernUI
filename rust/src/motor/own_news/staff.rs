// The staff's monthly reports: at the start of a month the best physio writes on injuries and fitness, the coach best with
// youngsters on the young players and the chief scout on the month's three names. Each has one of forty portraits, picked
// by his name, in the club's colours. The other writers post their stories here too (`post`). The texts are kept in
// `cmui_staff_<game>.txt`: number, headline, face, two colours, text (`|` a new line), links `name=id;`.
use super::*;

pub(super) const MARK2: u32 = 0x4646_4154;
const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

/// The faces: FACE_COUNT x 80 x 80 pixels of R, G, B, main (shirt), trim, shade (`staff_faces.py`,
/// cut from one Gemini sheet of 40 painted portraits.
const FACE_COUNT: usize = 40;
const FACES: &[u8] = include_bytes!("staff_faces.bin");
const N: usize = 80;

#[derive(Clone)]
struct Report {
    n: u32,
    head: String,
    face: usize,
    colours: [[u8; 3]; 2],
    text: String,
    /// The people it names, as the text writes them, and their staff ids: links in the story.
    links: Vec<(String, i32)>,
}

static mut REPORTS: Vec<Report> = Vec::new();
static mut LAST: i32 = 0;
static mut FILE: String = String::new();

unsafe fn load() {
    let Some(file) = side_files::file("cmui_staff") else { return };
    if file == FILE {
        return;
    }
    // (a network game's number follows its first human manager, who changes as friends join: the
    // reports written under another manager's number are read too, after this one's, and new ones
    // count on past them; a client's January reports were "lost")
    let Some(text) = side_files::read_all("cmui_staff") else { return };
    REPORTS.clear();
    LAST = 0;
    let colour = |t: &str| -> [u8; 3] {
        let v: Vec<u8> = t.split(',').filter_map(|x| x.parse().ok()).collect();
        if v.len() == 3 { [v[0], v[1], v[2]] } else { [0x80; 3] }
    };
    for l in text.lines() {
        if let Some(v) = l.strip_prefix("LAST\t") {
            LAST = LAST.max(v.parse().unwrap_or(0));
            continue;
        }
        // (n, head, face, colours, colours, text[, links "name=id;..."]: the first month's have none)
        let f: Vec<&str> = l.split('\t').collect();
        if !(6..=7).contains(&f.len()) {
            continue;
        }
        let links = f.get(6).map_or(Vec::new(), |t| {
            t.split(';').filter_map(|p| p.rsplit_once('=')).filter_map(|(name, id)| Some((name.to_string(), id.parse().ok()?))).collect()
        });
        if let (Ok(n), Ok(face)) = (f[0].parse(), f[2].parse::<usize>()) {
            if REPORTS.iter().any(|r| r.n == n) {
                continue;
            }
            REPORTS.push(Report { n, head: f[1].into(), face: if face < FACE_COUNT { face } else { NO_FACE }, colours: [colour(f[3]), colour(f[4])], text: f[5].replace('|', "\n"), links });
        }
    }
    FILE = file;
}

pub(super) unsafe fn forget() {
    REPORTS.clear();
    FILE.clear();
}

unsafe fn save() {
    let mut out = format!("LAST\t{LAST}\n");
    let c = |x: [u8; 3]| format!("{},{},{}", x[0], x[1], x[2]);
    for r in &REPORTS {
        let links: Vec<String> = r.links.iter().map(|(name, id)| format!("{name}={id}")).collect();
        out += &format!("{}\t{}\t{}\t{}\t{}\t{}\t{}\n", r.n, r.head, r.face, c(r.colours[0]), c(r.colours[1]), r.text.replace('\n', "|"), links.join(";"));
    }
    side_files::write(&FILE, out);
}

/// A club's first two kit colours (club +0x83: colour records, red / green / blue at +55), as
/// `stadium::club_colours` reads them; blue and white when they can't be read.
unsafe fn club_colours(club: usize) -> [[u8; 3]; 2] {
    let mut out = [[0x26, 0x52, 0x8e], [0xe8, 0xe8, 0xe8]];
    for (k, o) in out.iter_mut().enumerate() {
        let c = rd::<usize>(club + 0x83 + 4 * k);
        if readable(c, 58) {
            *o = [rd::<u8>(c + 55), rd::<u8>(c + 56), rd::<u8>(c + 57)];
        }
    }
    out
}

/// His face (0..FACE_COUNT): from his name, the same each month.
fn face_of(name: &str) -> usize {
    name.bytes().fold(0x811c_9dc5u32, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193)) as usize % FACE_COUNT
}

/// A face's pixel (0..80) dressed in `colours`: the shirt in the first, the trim in the second,
/// its folds kept (`staff_faces.py` `dress`, the same sums).
fn dress(face: usize, col: usize, row: usize, colours: [[u8; 3]; 2]) -> [u8; 3] {
    let p = &FACES[((face * N + row) * N + col) * 6..][..6];
    let (wm, wt, sh) = (p[3] as f32 / 255.0, p[4] as f32 / 255.0, p[5] as f32 / 128.0);
    let tint = |c: u8| (c as f32 * (0.35 + 0.65 * sh) + 18.0 * (sh - 1.0)).clamp(0.0, 255.0);
    let mut out = [0u8; 3];
    for k in 0..3 {
        let v = p[k] as f32 * (1.0 - wm - wt) + wm * tint(colours[0][k]) + wt * tint(colours[1][k]);
        out[k] = v.clamp(0.0, 255.0) as u8;
    }
    out
}

/// The diary's daily tick (host), after the scouts' assignments: on the first day seen of a new
/// month the three reports to every human manager of a club. The game's first month gets none.
pub(super) unsafe fn tick(year: i32, month: i32) {
    load();
    if FILE.is_empty() {
        return;
    }
    let now = year * 12 + month;
    if LAST == 0 {
        LAST = now;
        save();
        return;
    }
    if now <= LAST {
        return;
    }
    LAST = now;
    for (staff, _) in challenge::human_list() {
        let club = rd::<usize>(staff + 0x39);
        if !readable(club, 0x5b) {
            continue;
        }
        let colours = club_colours(club);
        let seed = (now as u32).wrapping_mul(0x9e37_79b9) ^ rd::<i32>(staff) as u32;
        let mut used: Vec<usize> = Vec::new();
        let named = people(club);
        let reports = [physio(club, seed), youth(club, seed), scout(club, seed, year, month)];
        for (who, head, body) in reports.into_iter().flatten() {
            // (his face; another one when a colleague this month already has it)
            let mut face = face_of(&who);
            while used.contains(&face) {
                face = (face + 1) % FACE_COUNT;
            }
            used.push(face);
            send(staff, club, &head, body, face, colours, &named);
        }
    }
    save();
}

/// No portrait: the item keeps the game's own badge (`photo` false).
const NO_FACE: usize = 99;

/// Puts an item of ours in the news of a human manager (`staff`, his staff record) of `club`:
/// the headline `head` (67 letters at most in the game's own list), the story `body` (lines
/// apart by '\n'), the people it names linked (their names as `staff_name` writes them, with
/// ids). With `face`: one of the FACE_COUNT portraits in the club's colours; None: no portrait. No Full
/// Report button (only the three staff reports have one). For other modules (`fans.rs`,
/// `milestones.rs`); the news screen draws them as the staff reports.
pub(super) unsafe fn post(staff: usize, club: usize, head: &str, body: String, face: Option<usize>, named: &[(String, i32)]) {
    load();
    if FILE.is_empty() || !readable(club, 0x5b) {
        return;
    }
    send(staff, club, head, body, face.map_or(NO_FACE, |f| f % FACE_COUNT), club_colours(club), named);
    save();
}

/// Who a month's reports may name, with their staff ids: the club's squad and the chief scout's
/// players (`diary::scouted`). Names as the reports write them (`staff_name`).
pub(super) unsafe fn people(club: usize) -> Vec<(String, i32)> {
    let mut staff = challenge::squad_of(club);
    let (base, count) = (rd::<usize>(STAFF_TABLE), rd::<i32>(STAFF_COUNT));
    if let Some(seed) = reports::seed_of(club) {
        for a in diary::scouted(seed) {
            staff.extend(a.4.iter().filter(|id| (0..count).contains(*id)).map(|&id| base + id as usize * 0x6e));
        }
    }
    // (the file keeps them as "name=id;...")
    staff.into_iter().filter(|&s| readable(s, 0x6e)).map(|s| (latin1(&staff_name(s)).replace(['=', ';', '\t'], " "), rd::<i32>(s))).collect()
}

/// The head physio's report: (his name, headline, text).
unsafe fn physio(club: usize, seed: u32) -> Option<(String, String, String)> {
    let md = reports::decode_medical(&reports::medical_remote(club)?)?;
    if md.rows.is_empty() {
        return None;
    }
    let who = md.physio.clone();
    Some((who.clone(), format!("Physio's monthly report - {who}"), physio_words(&md, seed)))
}

fn physio_words(md: &reports::Medical, seed: u32) -> String {
    let r = |salt: u32, options: &[&'static str]| cheesecorner::pick(seed, salt, options).to_string();
    let mut s = r(1, &[
        "Boss, my monthly word on the squad's bodies: who is out, and who I would keep an eye on.",
        "Here is where the squad stands physically at the start of the month.",
        "The treatment room's monthly report. Short version: read the names below before you pick the team.",
        "My look at the squad's fitness this month: the injured, and the ones I am worried about.",
    ]);
    let mut injured: Vec<&reports::MedRow> = md.rows.iter().filter(|r| r.out > 0).collect();
    injured.sort_by_key(|r| -r.out);
    s += "\n\n";
    if injured.is_empty() {
        s += &r(2, &["Nobody is injured: the whole squad trains.", "The treatment room is empty. Long may it last.", "Not a single injury. Enjoy it, boss, it never lasts."]);
    } else {
        s += &format!("Injured ({}):", injured.len());
        for m in injured.iter().take(3) {
            s += &format!("\n- {} ({}): out {} days", m.name, m.pos, m.out);
        }
    }
    let mut watch: Vec<&reports::MedRow> = md.rows.iter().filter(|r| r.to_watch()).collect();
    watch.sort_by_key(|r| (-r.risk(), r.condition));
    if !watch.is_empty() {
        s += "\n\n";
        s += &r(3, &["The ones I would keep an eye on:", "To watch this month:", "These worry me a little:"]);
        for m in watch.iter().take(3) {
            s += &format!("\n- {} ({}): {}% fit, {} risk", m.name, m.pos, m.condition, m.risk_word().to_lowercase());
        }
    }
    let fit = md.rows.iter().filter(|r| r.out == 0).count() - watch.len();
    s += &format!("\n\nThe other {fit} are fit and fresh. Every player is in my full report.\n\n{}, head physio", md.physio);
    s
}

/// The youth coach's report: (his name, headline, text).
unsafe fn youth(club: usize, seed: u32) -> Option<(String, String, String)> {
    let y = reports::decode_youth(&reports::youth_remote(club)?)?;
    let who = y.coach.clone();
    Some((who.clone(), format!("Youth coach's monthly report - {who}"), youth_words(&y, seed)))
}

fn youth_words(y: &reports::Youth, seed: u32) -> String {
    let r = |salt: u32, options: &[&'static str]| cheesecorner::pick(seed, salt, options).to_string();
    let mut s = r(1, &[
        "My monthly word on the youngsters: where they stand now, and how far I think they can go.",
        "The kids, boss. Here is how I rate every player of 19 and under at the club this month.",
        "Another month with the young ones. My honest view on each of them below.",
    ]);
    if y.rows.is_empty() {
        s += "\n\nWe have no players of 19 or under at the club. I would like a few: give me some and I will make players of them.";
    } else {
        // (only the first letter down: "a future star. keep him close")
        let line = |p: &reports::YouthRow| format!("\n- {} ({}, {}): {}{}", p.name, p.pos, p.age, p.word()[..1].to_lowercase(), &p.word()[1..]);
        let mut new: Vec<&reports::YouthRow> = y.rows.iter().filter(|r| r.new).collect();
        new.sort_by_key(|r| -r.seen);
        if !new.is_empty() {
            s += &format!("\n\nNew this month ({}):", new.len());
            new.iter().take(3).for_each(|p| s += &line(p));
        }
        let mut best: Vec<&reports::YouthRow> = y.rows.iter().filter(|r| !r.new && r.seen >= 110).collect();
        best.sort_by_key(|r| -r.seen);
        if !best.is_empty() {
            s += "\n\n";
            s += &r(2, &["The ones I believe in:", "Who could make it:", "My pick of the bunch:"]);
            best.iter().take(3).for_each(|p| s += &line(p));
        }
        s += &format!("\n\nAll {} of them, with a loan or a farewell where I would give one, are in my full report.", y.rows.len());
    }
    s += &format!("\n\n{}, youth coach", y.coach);
    s
}

/// The chief scout's report on this month's assignment: (his name, headline, text).
unsafe fn scout(club: usize, seed: u32, year: i32, month: i32) -> Option<(String, String, String)> {
    let sc = reports::decode_scouting(&reports::scouting_remote(club)?)?;
    let this = format!("{} {year}", MONTHS[(month as usize).clamp(1, 12) - 1]);
    let who = sc.scout.clone();
    Some((who.clone(), format!("Chief scout's monthly report - {who}"), scout_words(&sc, &this, seed)))
}

fn scout_words(sc: &reports::Scouting, this: &str, seed: u32) -> String {
    let r = |salt: u32, options: &[&'static str]| cheesecorner::pick(seed, salt, options).to_string();
    let rows: Vec<_> = sc.rows.iter().filter(|r| r.0 == this).collect();
    let mut s = String::new();
    match rows.first() {
        None => s += &r(1, &[
            "I have been out all month, boss, but I found nobody better than what we have for the money we have. I will keep looking.",
            "Nothing to report this month: nobody I saw is better than ours and within our means.",
        ]),
        Some(first) => {
            s += &r(1, &[
                "My monthly report. Where we need it most is {line}, so that is where I have been looking.",
                "Boss, I looked at {line} this month: our best there is the weakest link in the side.",
                "This month's assignment was {line}. These are the ones I would bring in.",
            ])
            .replace("{line}", &first.1.to_lowercase());
            s += "\n";
            for p in rows.iter().take(3) {
                let stars = if p.7 % 2 == 1 { format!("{}.5", p.7 / 2) } else { (p.7 / 2).to_string() };
                s += &format!("\n- {} ({}, {}), {}: {} stars", p.2, p.3, p.4, p.5, stars);
            }
            s += "\n\n";
            s += &r(2, &["The stars are how I rate them, not what the papers say.", "Say the word and I will go back for another look.", "I would not wait too long on the first one."]);
            s += " Their values, and the past months' names, are in my full report.";
        }
    }
    s += &format!("\n\n{}, chief scout", sc.scout);
    s
}

/// The story of an item of ours.
unsafe fn report_of(item: usize) -> Option<Report> {
    let n = story_of(item, MARK2)?;
    load();
    REPORTS.iter().find(|r| r.n == n).cloned()
}

/// An item's headline or its story (`full`), and who it names.
pub(super) unsafe fn text(item: usize, full: bool) -> (String, Vec<(String, i32)>) {
    match report_of(item) {
        Some(r) => (if full { r.text.split(cheesecorner::SPLIT).next().unwrap_or("").to_string() } else { r.head }, r.links),
        None => ("The report is lost.".into(), Vec::new()),
    }
}

/// The page behind an item's Full Report: 0 the physio's, 1 the youth coach's, 2 the chief scout's; the others have none.
pub(super) unsafe fn page_of(item: usize) -> Option<u32> {
    let r = report_of(item)?;
    ["Physio", "Youth", "Chief scout", "
", "Season review"].iter().position(|h| r.head.starts_with(h)).map(|k| k as u32)
}

/// The season's page behind an item: its number, and its text.
pub(super) unsafe fn season_page(n: u32) -> Option<String> {
    load();
    REPORTS.iter().find(|r| r.n == n).and_then(|r| season::of_story(&r.text))
}

/// An item's portrait as a widget's text, "face:<number>:<shirt>:<trim>"; None for one without.
pub(super) unsafe fn portrait_text(item: usize) -> Option<String> {
    let r = report_of(item).filter(|r| r.face < FACE_COUNT)?;
    let c = |c: [u8; 3]| format!("{:02x}{:02x}{:02x}", c[0], c[1], c[2]);
    Some(format!("face:{}:{}:{}", r.face, c(r.colours[0]), c(r.colours[1])))
}

/// Draws a portrait from its text after "face:"; false when it is none.
pub(super) unsafe fn photo(text: &str, x: i32, y: i32, size: i32) -> bool {
    let colour = |t: &str| u32::from_str_radix(t, 16).map(|v| [(v >> 16) as u8, (v >> 8) as u8, v as u8]);
    let f: Vec<&str> = text.split(':').collect();
    let &[face, shirt, trim] = &f[..] else { return false };
    let (Ok(face), Ok(shirt), Ok(trim)) = (face.parse::<usize>(), colour(shirt), colour(trim)) else { return false };
    if face >= FACE_COUNT || size < 1 {
        return false;
    }
    paint([x, y, x + size - 1, y + size - 1], |px, py| {
        let at = |p: i32| (p as usize * N / size as usize).min(N - 1);
        (wider(dress(face, at(px - x), at(py - y), [shirt, trim])), 1.0)
    });
    true
}

unsafe fn send(staff: usize, club: usize, head: &str, body: String, face: usize, colours: [[u8; 3]; 2], named: &[(String, i32)]) {
    let n = next_story(REPORTS.iter().map(|r| r.n).max());
    // (each person the text names, once; the longest names first, so "Jack Janssen" is not taken for a "Janssen" link)
    let mut links: Vec<(String, i32)> = named.iter().filter(|(name, _)| body.contains(name.as_str())).cloned().collect();
    links.sort_by_key(|(name, _)| core::cmp::Reverse(name.len()));
    links.dedup_by(|a, b| a.0 == b.0);
    REPORTS.push(Report { n, head: head.to_string(), face, colours, text: body, links });
    send_item(staff, club, MARK2, head, n);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn faces_dress_and_reports_read() {
        assert_eq!(FACES.len(), FACE_COUNT * N * N * 6);
        // a shirt pixel takes the club's colour; the face stays the photo
        let shirt = (0..N * N).find(|&k| FACES[k * 6 + 3] == 255).unwrap();
        let red = dress(0, shirt % N, shirt / N, [[200, 0, 0], [255, 255, 255]]);
        assert!(red[0] > red[1] + 40, "{red:?}");
        let skin = N * 30 + 40; // the middle of the face
        assert_eq!(dress(0, skin % N, skin / N, [[200, 0, 0], [255, 255, 255]]), [FACES[skin * 6], FACES[skin * 6 + 1], FACES[skin * 6 + 2]]);
        let row = |name: &str, out, cond, jaded| reports::MedRow { name: name.into(), pos: "D".into(), age: 25, condition: cond, jaded, prone: 5, out, trains: 3, ..Default::default() };
        let md = reports::Medical { physio: "Doc".into(), skill: 15, rows: vec![row("Hurt", 10, 50, 50), row("Tired", 0, 70, 70), row("Fine", 0, 99, 40)], ..Default::default() };
        let s = physio_words(&md, 1);
        for part in ["Hurt", "Tired", "other 1 are fit", "Doc, head physio"] {
            assert!(s.contains(part), "{part} missing in:\n{s}");
        }
        let y = reports::Youth { coach: "Coach".into(), rows: vec![reports::YouthRow { name: "Kid".into(), pos: "S".into(), age: 17, now: 60, seen: 150, new: false }], ..Default::default() };
        assert!(youth_words(&y, 2).contains("Kid (S, 17): first-team player"));
        let sc = reports::Scouting { scout: "Eye".into(), rows: vec![("May 2027".into(), "Defence".into(), "Target".into(), "D".into(), 24, "Club".into(), "1M".into(), 7)], ..Default::default() };
        let s = scout_words(&sc, "May 2027", 3);
        assert!(s.contains("Target (D, 24), Club: 3.5 stars") && s.contains("defence") && s.contains("full report"), "{s}");
        assert!(scout_words(&sc, "June 2027", 3).contains("nobody"));
    }
}
