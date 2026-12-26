// The full reports of the physio, the youth coach and the chief scout: what each knows, read from the game (`*_remote`, as
// text: it is what a network client gets), and their pages.
use super::*;

/// The physio's medical report: who is out,
/// and who the game's own daily injury draw is most likely to hit (`re\docs\injuries.md`,
/// 0x62b7b0: on a weekday `random(160) <= 2 x ((injury proneness - 3) x 5 + jadedness)`, never
/// below jadedness 20). The injury record (manager [0xb63d28] +0, 31 bytes a person): +8
/// condition, +0xc match load, +0xe the injury's slot (48 bytes, [manager +4]: +0x2c days out,
/// +0x2e days to training), +0x1e jadedness. Player record +45 injury proneness, +52 natural
/// fitness. The club's three physios at +0x1cf; their Physiotherapy at the non-player record +0x1e.
#[derive(Clone, Default)]
pub(super) struct Medical {
    pub(super) club: String,
    pub(super) date: String,
    pub(super) physio: String,
    pub(super) skill: i32,
    pub(super) rows: Vec<MedRow>,
}

#[derive(Clone, Default, Debug, PartialEq)]
pub(super) struct MedRow {
    pub(super) name: String,
    pub(super) pos: String,
    pub(super) age: i32,
    pub(super) condition: i32, // %
    pub(super) load: i32,
    pub(super) jaded: i32,
    pub(super) prone: i32,
    pub(super) natural: i32,
    pub(super) out: i32,    // days out, 0 fit
    pub(super) trains: i32, // days until he trains again
}

impl MedRow {
    /// His risk against what is normal, 0..100: the game's daily draw weighs injury proneness x 5
    /// and jadedness, and jadedness stands at 50 for nearly everyone, so only what is above that counts, twice.
    pub(super) fn risk(&self) -> i32 {
        if self.out > 0 { 0 } else { ((self.prone - 3) * 5 + (self.jaded - 50) * 2).clamp(0, 100) }
    }
    pub(super) fn risk_word(&self) -> &'static str {
        if self.out > 0 {
            return "-";
        }
        match self.risk() {
            0..=19 => "Low",
            20..=44 => "Normal",
            45..=69 => "High",
            _ => "Very high",
        }
    }
    /// The physio's word on him.
    pub(super) fn advice(&self) -> String {
        if self.out > 0 {
            return format!("Out {} days, training in {}", self.out, self.trains.max(0));
        }
        if self.condition < 80 {
            return format!("Rest him, {}% fit", self.condition);
        }
        if self.jaded >= 65 {
            return if self.condition >= 95 { "Fit today, but jaded: rotate".into() } else { "Needs a breather".into() };
        }
        if self.prone >= 15 {
            return "Fragile: manage his minutes".into();
        }
        if self.load > 1000 {
            return "Heavy load of matches".into();
        }
        "Fit".into()
    }
    /// On the watch list: a high risk, low condition, tired or a heavy load.
    pub(super) fn to_watch(&self) -> bool {
        self.out == 0 && (self.risk() >= 45 || self.condition < 85 || self.jaded >= 65 || self.load > 1000)
    }
}

/// A non-player's skill as the game shows it (1..20): the eight intrinsic ones (Physiotherapy,
/// Judging Potential, Coaching...) go through the game's conversion (0x544410, always in role;
/// `rust::converted`) with his current ability (non-player +4); the raw value read 125.
pub(super) fn shown_skill(intrinsic: i8, current_ability: i16) -> i32 {
    let t = (current_ability as f64 + 2.0 * intrinsic as f64) * 0.05 + 10.0;
    ((t * t * 0.1 + t) * (1.0 / 3.0) + 0.5).clamp(1.0, 20.0) as i32
}

fn encode_medical(m: &Medical) -> String {
    let mut out = format!("{}\t{}\t{}\t{}\n", m.club, m.date, m.physio, m.skill);
    for r in &m.rows {
        out += &format!("{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n", r.name, r.pos, r.age, r.condition, r.load, r.jaded, r.prone, r.natural, r.out, r.trains);
    }
    out
}

pub(super) fn decode_medical(text: &str) -> Option<Medical> {
    let mut lines = text.lines();
    let h: Vec<&str> = lines.next()?.split('\t').collect();
    if h.len() != 4 {
        return None;
    }
    let mut m = Medical { club: h[0].into(), date: h[1].into(), physio: h[2].into(), skill: h[3].parse().ok()?, rows: Vec::new() };
    for l in lines {
        let f: Vec<&str> = l.split('\t').collect();
        if f.len() == 10 {
            let n = |k: usize| f[k].parse::<i32>().unwrap_or(0);
            m.rows.push(MedRow { name: f[0].into(), pos: f[1].into(), age: n(2), condition: n(3), load: n(4), jaded: n(5), prone: n(6), natural: n(7), out: n(8), trains: n(9) });
        }
    }
    Some(m)
}

/// Host: a club's medical report as text (the host's own page too; a client's key `)`).
pub(super) unsafe fn medical_remote(club: usize) -> Option<String> {
    let club = club_ptr(club)?;
    let (day, year) = (rd::<i16>(TODAY) as i32, rd::<i16>(TODAY + 2) as i32);
    // the best of the three physios
    let mut physio = (String::from("the club doctor"), 0);
    for k in 0..3 {
        let s = rd::<usize>(club + 0x1cf + 4 * k);
        let np = if readable(s, 0x6e) { rd::<usize>(s + 0x69) } else { 0 };
        let skill = if readable(np, 0x23) { shown_skill(rd::<i8>(np + 0x1e), rd::<i16>(np + 4)) } else { 0 };
        if skill > physio.1 {
            physio = (latin1(&staff_name(s)).into_owned(), skill);
        }
    }
    let mut m = Medical { club: latin1(&game_text(club + 4, 51)).into_owned(), date: finreport::date_text(day, year), physio: physio.0, skill: physio.1, rows: Vec::new() };
    let im = rd::<usize>(0xb63d28);
    let (people, slots) = if readable(im, 8) { (rd::<usize>(im), rd::<usize>(im + 4)) } else { (0, 0) };
    for s in challenge::squad_of(club) {
        let player = rd::<usize>(s + 0x61);
        if !readable(player, 70) || !plays_for(s, club) {
            continue;
        }
        let rec = people + rd::<i32>(s).max(0) as usize * 31;
        if people == 0 || !readable(rec, 31) {
            continue;
        }
        let slot = rd::<i16>(rec + 0xe);
        let inj = if slot >= 0 { slots + slot as usize * 48 } else { 0 };
        let (out, trains) = if inj != 0 && readable(inj, 48) { (rd::<i16>(inj + 0x2c) as i32, rd::<i16>(inj + 0x2e) as i32) } else { (0, 0) };
        m.rows.push(MedRow {
            name: latin1(&staff_name(s)).replace('\t', " "),
            pos: latin1(&positions_text(s)).into_owned(),
            age: age_of(s, day, year),
            condition: (rd::<i16>(rec + 8) as i32 / 100).clamp(0, 100),
            load: rd::<i16>(rec + 0xc) as i32,
            jaded: rd::<u8>(rec + 0x1e) as i32,
            prone: rd::<i8>(player + 45) as i32,
            natural: rd::<i8>(player + 52) as i32,
            out: out.max(0),
            trains,
        });
    }
    // (jadedness against the squad's own level: the game keeps nearly everyone at 50, but a
    // human club's training lifts its whole squad, so all came out
    // "very high, jaded": only what is above the squad's median counts)
    let mut js: Vec<i32> = m.rows.iter().map(|r| r.jaded).collect();
    js.sort_unstable();
    if let Some(&median) = js.get(js.len() / 2).filter(|&&v| v > 50) {
        for r in &mut m.rows {
            r.jaded -= median - 50;
        }
    }
    Some(encode_medical(&m))
}

/// The physio's page (or only measures it: `dry`). Returns its last line's end.
unsafe fn paint_medical(md: &Medical, dry: bool, x0: i32, top: i32, pw: i32, fb: u32, fm: u32, fs: u32, ft: u32) -> i32 {
    let tall = |f: u32| exe::font_get_height(f as i32) * 13 / 10; // (the large staff fonts draw taller than their measure: rows ran into each other)
    let m = pw / 20;
    let (l, rt) = (x0 + m, x0 + pw - m);
    let text = |x: i32, y: i32, f: u32, c: [u8; 3], s: &str, align: i32| {
        if !dry {
            text_at(x, y, y + tall(f) + 2, f, c, &to_latin1(s), align);
        }
    };
    let rule = |y: i32, h: i32, c: [u8; 3]| {
        if !dry {
            fill(l, y, rt, y + h, c);
        }
    };
    let red = [0xe8, 0x6a, 0x5a];
    let mut y = top + m / 2;
    // (in the physio's own words, nothing about the game's workings:)
    let said = "Who is out, and who I would keep an eye on this week: the tired ones and the ones whose bodies give way easily. The rest can train and play as normal.";
    for line_text in wrap(fs, &said, rt - l) {
        text(l, y, fs, LIGHT, &latin1(&line_text), 0);
        y += tall(fs) + 1;
    }
    y += 8;
    let col = |pct: i32| l + (rt - l) * pct / 100;
    let injured: Vec<&MedRow> = md.rows.iter().filter(|r| r.out > 0).collect();
    text(l, y, fs, red, &format!("Injured ({})", injured.len()), 0);
    y += tall(fs) + 3;
    if injured.is_empty() {
        text(l, y, ft, GREY, "Nobody: the whole squad trains.", 0);
        y += tall(ft) + 8;
    } else {
        for r in &injured {
            text(l, y, ft, LIGHT, &r.name, 0);
            name_box(dry, l, y, ft, &r.name);
            text(col(40), y, ft, LIGHT, &r.pos, 0);
            text(rt, y, ft, red, &r.advice(), 2);
            y += tall(ft) + 2;
        }
        y += 8;
    }
    let mut watch: Vec<&MedRow> = md.rows.iter().filter(|r| r.to_watch()).collect();
    watch.sort_by_key(|r| (-r.risk(), r.condition));
    text(l, y, fs, GOLD, &format!("To watch ({})", watch.len()), 0);
    y += tall(fs) + 3;
    // (the larger fonts ran the risk word into the physio's word: columns moved left)
    for (x, head, align) in [(l, "Player", 0), (col(29), "Pos", 0), (col(45), "Age", 2), (col(53), "Cond", 2), (col(65), "Risk", 2), (rt, "Physio's word", 2)] {
        text(x, y, ft, GREY, head, align);
    }
    y += tall(ft) + 2;
    rule(y, 1, [0x4a, 0x50, 0x5a]);
    y += 3;
    for r in watch.iter().take(16) {
        let risky = r.risk() >= 50;
        text(l, y, ft, LIGHT, &r.name, 0);
        name_box(dry, l, y, ft, &r.name);
        text(col(29), y, ft, LIGHT, &r.pos, 0);
        text(col(45), y, ft, LIGHT, &r.age.to_string(), 2);
        text(col(53), y, ft, if r.condition < 80 { red } else { LIGHT }, &format!("{}%", r.condition), 2);
        text(col(65), y, ft, if risky { red } else { LIGHT }, r.risk_word(), 2);
        text(rt, y, ft, LIGHT, &r.advice(), 2);
        y += tall(ft) + 2;
    }
    // (the list stops at 16: say so instead of a wrong "other" count)
    if watch.len() > 16 {
        text(l, y, ft, GREY, &format!("... and {} more", watch.len() - 16), 0);
        y += tall(ft) + 2;
    }
    let fit = md.rows.iter().filter(|r| r.out == 0).count() - watch.len();
    y += 6;
    text(l, y, fs, GREY, &format!("The other {fit} are fit and fresh."), 0);
    y += tall(fs) + 4;
    y
}

/// The youth coach's report: the club's
/// players of 19 and under, their level now and their potential as the coach sees it. The coach is
/// the one of the club's five (+0x19f) with the most Judging Potential (non-player +0x18, intrinsic)
/// and Working with Youngsters (+0x22) together; his eye is off by up to (20 - judging) x 4 points
/// of potential, the same for a player each time. "New": joined in the last month (staff +0x3e).
#[derive(Clone, Default)]
pub(super) struct Youth {
    pub(super) club: String,
    pub(super) date: String,
    pub(super) coach: String,
    pub(super) judging: i32,
    pub(super) youngsters: i32,
    pub(super) rows: Vec<YouthRow>,
}

#[derive(Clone, Default, Debug, PartialEq)]
pub(super) struct YouthRow {
    pub(super) name: String,
    pub(super) pos: String,
    pub(super) age: i32,
    pub(super) now: i32,  // CA, 0..200
    pub(super) seen: i32, // the potential as the coach sees it, 0..200
    pub(super) new: bool,
}

impl YouthRow {
    pub(super) fn word(&self) -> &'static str {
        match self.seen {
            170.. => "A future star. Keep him close",
            140..=169 => "First-team player in the making",
            110..=139 => "Squad player one day",
            80..=109 => "Needs a loan to grow",
            _ => "I would let him go",
        }
    }
}

fn encode_youth(y: &Youth) -> String {
    let mut out = format!("{}\t{}\t{}\t{}\t{}\n", y.club, y.date, y.coach, y.judging, y.youngsters);
    for r in &y.rows {
        out += &format!("{}\t{}\t{}\t{}\t{}\t{}\n", r.name, r.pos, r.age, r.now, r.seen, r.new as i32);
    }
    out
}

pub(super) fn decode_youth(text: &str) -> Option<Youth> {
    let mut lines = text.lines();
    let h: Vec<&str> = lines.next()?.split('\t').collect();
    if h.len() != 5 {
        return None;
    }
    let mut y = Youth { club: h[0].into(), date: h[1].into(), coach: h[2].into(), judging: h[3].parse().ok()?, youngsters: h[4].parse().ok()?, rows: Vec::new() };
    for l in lines {
        let f: Vec<&str> = l.split('\t').collect();
        if f.len() == 6 {
            let n = |k: usize| f[k].parse::<i32>().unwrap_or(0);
            y.rows.push(YouthRow { name: f[0].into(), pos: f[1].into(), age: n(2), now: n(3), seen: n(4), new: n(5) == 1 });
        }
    }
    Some(y)
}

/// The coach's error on a player: -1..1, the same each time (his id and the player's).
fn eye(coach: i32, player: i32) -> f64 {
    let mut h = (coach as u32).wrapping_mul(0x9e37_79b9) ^ (player as u32).wrapping_mul(0x85eb_ca6b);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^= h >> 12;
    (h % 2001) as f64 / 1000.0 - 1.0
}

/// Host: a club's youth report as text (the host's own page too; a client's key `+`).
pub(super) unsafe fn youth_remote(club: usize) -> Option<String> {
    let club = club_ptr(club)?;
    let (day, year) = (rd::<i16>(TODAY) as i32, rd::<i16>(TODAY + 2) as i32);
    let month_now = year * 12 + diary::month_of(day, year) - 1;
    // the coach with the best eye and hand for youngsters
    let mut coach = (String::from("the youth coach"), 0, 0, 0);
    for k in 0..5 {
        let s = rd::<usize>(club + 0x19f + 4 * k);
        let np = if readable(s, 0x6e) { rd::<usize>(s + 0x69) } else { 0 };
        if !readable(np, 0x23) {
            continue;
        }
        let (judging, youngsters) = (shown_skill(rd::<i8>(np + 0x18), rd::<i16>(np + 4)), (rd::<i8>(np + 0x22) as i32).clamp(1, 20));
        if judging + youngsters > coach.1 + coach.2 {
            coach = (latin1(&staff_name(s)).into_owned(), judging, youngsters, rd::<i32>(s));
        }
    }
    let mut y = Youth { club: latin1(&game_text(club + 4, 51)).into_owned(), date: finreport::date_text(day, year), coach: coach.0, judging: coach.1, youngsters: coach.2, rows: Vec::new() };
    for s in challenge::squad_of(club) {
        let player = rd::<usize>(s + 0x61);
        let age = age_of(s, day, year);
        let Some((ca, pa)) = ca_pa(player).filter(|_| age <= 19 && plays_for(s, club)) else { continue };
        let off = (eye(coach.3, rd::<i32>(s)) * (20 - y.judging.clamp(1, 20)) as f64 * 4.0) as i32;
        let (_, m, jy) = day_month(s + 0x3e);
        y.rows.push(YouthRow {
            name: latin1(&staff_name(s)).replace('\t', " "),
            pos: latin1(&positions_text(s)).into_owned(),
            age,
            now: ca,
            seen: (pa + off).clamp(ca, 200),
            new: jy * 12 + m as i32 >= month_now - 1,
        });
    }
    y.rows.sort_by_key(|r| (!r.new, -r.seen));
    Some(encode_youth(&y))
}

/// The youth coach's page (or only measures it: `dry`). Returns its last line's end.
unsafe fn paint_youth(yr: &Youth, dry: bool, x0: i32, top: i32, pw: i32, fb: u32, fm: u32, fs: u32, ft: u32) -> i32 {
    let tall = |f: u32| exe::font_get_height(f as i32) * 13 / 10; // (the large staff fonts draw taller than their measure: rows ran into each other)
    let m = pw / 20;
    let (l, rt) = (x0 + m, x0 + pw - m);
    let text = |x: i32, y: i32, f: u32, c: [u8; 3], s: &str, align: i32| {
        if !dry {
            text_at(x, y, y + tall(f) + 2, f, c, &to_latin1(s), align);
        }
    };
    let rule = |y: i32, h: i32, c: [u8; 3]| {
        if !dry {
            fill(l, y, rt, y + h, c);
        }
    };
    let green = [0x5a, 0xc8, 0x8c];
    let mut y = top + m / 2;
    let new = yr.rows.iter().filter(|r| r.new).count();
    let said = if new > 0 {
        format!("{new} new face{} this month, marked new. Below is how I rate every youngster here: where he stands now, and how far I think he can go.", if new == 1 { "" } else { "s" })
    } else {
        "How I rate every youngster here: where he stands now, and how far I think he can go.".to_string()
    };
    for line_text in wrap(fs, &said, rt - l) {
        text(l, y, fs, LIGHT, &latin1(&line_text), 0);
        y += tall(fs) + 1;
    }
    y += 8;
    let col = |pct: i32| l + (rt - l) * pct / 100;
    for (x, head, align) in [(l, "Player", 0), (col(28), "Pos", 0), (col(43), "Age", 2), (col(45), "Now", 0), (col(55), "Potential", 0), (rt, "Coach's word", 2)] {
        text(x, y, ft, GREY, head, align);
    }
    y += tall(ft) + 2;
    rule(y, 1, [0x4a, 0x50, 0x5a]);
    y += 3;
    if yr.rows.is_empty() {
        text(l, y, ft, GREY, "No players of 19 or under at the club.", 0);
        y += tall(ft) + 2;
    }
    let star = tall(ft) - 2;
    for r in yr.rows.iter().take(26) {
        text(l, y, ft, if r.new { green } else { LIGHT }, &if r.new { format!("{}  new", r.name) } else { r.name.clone() }, 0);
        name_box(dry, l, y, ft, &r.name);
        // (columns moved for the larger fonts: Pos ran into Age, the word into the stars)
        text(col(28), y, ft, LIGHT, &r.pos, 0);
        text(col(43), y, ft, LIGHT, &r.age.to_string(), 2);
        if !dry {
            stars(col(45), y + 2, star, r.now, [0x9a, 0xa0, 0xab]);
            stars(col(55), y + 2, star, r.seen, GOLD);
        }
        text(rt, y, ft, LIGHT, r.word(), 2);
        y += tall(ft) + 3;
    }
    y + 4
}

/// The chief scout's monthly assignments (`diary::assign`): this month's three and the two months
/// before. Rows: month, line, name, position, age, club, value text, half stars as he sees him.
#[derive(Clone, Default)]
pub(super) struct Scouting {
    pub(super) club: String,
    pub(super) date: String,
    pub(super) scout: String,
    pub(super) rows: Vec<(String, String, String, String, i32, String, String, i32)>,
}

/// Host: a club's scouting report as text (the host's own page too; a client's key `-`).
pub(super) unsafe fn scouting_remote(club: usize) -> Option<String> {
    let club = club_ptr(club)?;
    let seed = seed_of(club)?;
    let (day, year) = (rd::<i16>(TODAY) as i32, rd::<i16>(TODAY + 2) as i32);
    let (base, count) = (rd::<usize>(STAFF_TABLE), rd::<i32>(STAFF_COUNT));
    let staff = |id: i32| (0..count).contains(&id).then(|| base + id as usize * 0x6e).filter(|&s| readable(s, 0x6e));
    let money = finreport::game_money();
    let all = diary::scouted(seed);
    let scout = all.first().and_then(|a| staff(a.3));
    let mut out = format!("{}\t{}\t{}\n", latin1(&game_text(club + 4, 51)), finreport::date_text(day, year), scout.map_or("the chief scout".to_string(), |s| latin1(&staff_name(s)).into_owned()));
    const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
    for a in all.iter().take(3) {
        let judge = staff(a.3).unwrap_or(0);
        for &id in &a.4 {
            let Some(s) = staff(id) else { continue };
            let here = rd::<usize>(s + 0x39);
            let club_name = if readable(here, 0x40) { latin1(&game_text(here + 4, 51)).into_owned() } else { "Free agent".into() };
            let halves = scout::seen_score(s, judge).map_or(2, half_stars) as i32;
            let value = money.full(((s + 0x52) as *const i32).read_unaligned() as i64);
            out += &format!(
                "{} {}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
                MONTHS[(a.1 as usize).clamp(1, 12) - 1],
                a.0,
                diary::KEY_ATTRIBUTES[a.2.min(5)].0,
                latin1(&staff_name(s)).replace('\t', " "),
                latin1(&positions_text(s)),
                age_of(s, day, year),
                club_name.replace('\t', " "),
                value,
                halves
            );
        }
    }
    Some(out)
}

pub(super) fn decode_scouting(text: &str) -> Option<Scouting> {
    let mut lines = text.lines();
    let h: Vec<&str> = lines.next()?.split('\t').collect();
    if h.len() != 3 {
        return None;
    }
    let mut sc = Scouting { club: h[0].into(), date: h[1].into(), scout: h[2].into(), rows: Vec::new() };
    for l in lines {
        let f: Vec<&str> = l.split('\t').collect();
        if f.len() == 8 {
            sc.rows.push((f[0].into(), f[1].into(), f[2].into(), f[3].into(), f[4].parse().unwrap_or(0), f[5].into(), f[6].into(), f[7].parse().unwrap_or(2)));
        }
    }
    Some(sc)
}

/// The chief scout's page (or only measures it: `dry`). Returns its last line's end.
unsafe fn paint_scouting(sc: &Scouting, dry: bool, x0: i32, top: i32, pw: i32, fb: u32, fm: u32, fs: u32, ft: u32) -> i32 {
    let tall = |f: u32| exe::font_get_height(f as i32) * 13 / 10; // (the large staff fonts draw taller than their measure: rows ran into each other)
    let m = pw / 20;
    let (l, rt) = (x0 + m, x0 + pw - m);
    let text = |x: i32, y: i32, f: u32, c: [u8; 3], s: &str, align: i32| {
        if !dry {
            text_at(x, y, y + tall(f) + 2, f, c, &to_latin1(s), align);
        }
    };
    let rule = |y: i32, h: i32, c: [u8; 3]| {
        if !dry {
            fill(l, y, rt, y + h, c);
        }
    };
    let mut y = top + m / 2;
    if sc.rows.is_empty() {
        for line_text in wrap(fs, "No assignment yet: I report at the start of every month with three names for where we need it most.", rt - l) {
            text(l, y, fs, LIGHT, &latin1(&line_text), 0);
            y += tall(fs) + 1;
        }
        return y;
    }
    let col = |pct: i32| l + (rt - l) * pct / 100;
    let star = tall(ft) - 2;
    let mut month = String::new();
    for (k, r) in sc.rows.iter().enumerate() {
        if r.0 != month {
            month = r.0.clone();
            y += if k > 0 { 8 } else { 0 };
            let head = if k == 0 { format!("{}: a {} better than ours", r.0, r.1.to_lowercase()) } else { format!("{}: {}", r.0, r.1.to_lowercase()) };
            text(l, y, fs, GOLD, &head, 0);
            y += tall(fs) + 3;
            for (x, h, align) in [(l, "Player", 0), (col(29), "Pos", 0), (col(44), "Age", 2), (col(46), "Club", 0), (col(85), "Value", 2), (col(87), "Rating", 0)] {
                text(x, y, ft, GREY, h, align);
            }
            y += tall(ft) + 2;
            rule(y, 1, [0x4a, 0x50, 0x5a]);
            y += 3;
        }
        let f = if k < 3 { fs } else { ft };
        text(l, y, f, LIGHT, &r.2, 0);
        name_box(dry, l, y, f, &r.2);
        // (columns moved for the larger fonts: Pos ran into Age, Club into Value)
        text(col(29), y, ft, LIGHT, &r.3, 0);
        text(col(44), y, ft, LIGHT, &r.4.to_string(), 2);
        // (a long club cut before the value: "Club Social y Deportivo Colo Colo" ran under it)
        let room = col(85) - text_width(ft, &to_latin1(&r.6)) - 14 - col(46);
        let mut club = r.5.clone();
        while !club.is_empty() && text_width(ft, &to_latin1(&club)) > room {
            club.pop();
            club = format!("{}..", club.trim_end_matches('.').trim_end());
            if text_width(ft, &to_latin1(&club)) <= room {
                break;
            }
            club.truncate(club.len().saturating_sub(2));
        }
        text(col(46), y, ft, LIGHT, &club, 0);
        text(col(85), y, ft, LIGHT, &r.6, 2);
        if !dry {
            stars(col(87), y + 2, star, r.7 * 20, GOLD);
        }
        y += tall(f) + 3;
    }
    y + 4
}

/// A club's index in the club table (the report's seed, the diary's key).
pub(crate) unsafe fn seed_of(club: usize) -> Option<usize> {
    let club = club_ptr(club)?;
    Some((club - rd::<usize>(CLUB_TABLE)) / CLUB_SIZE)
}

/// A club's balance, this month's result and last month's, in the game's units (the diary's
/// daily reading: no currency asked, nothing logged).
pub(super) unsafe fn balance_now(club: usize) -> Option<(i64, i64, i64)> {
    let club = club_ptr(club)?;
    let table = rd::<usize>(FINANCE_TABLE);
    if table == 0 {
        return None;
    }
    let record = game::<extern "thiscall" fn(usize, usize) -> usize>(FINANCE_FOR_CLUB)(table, club);
    if !readable(record, RECORD) {
        return None;
    }
    let rec = core::slice::from_raw_parts(record as *const u8, RECORD);
    Some((i64_at(rec, 0), column(rec, BLOCKS[0]).result(), column(rec, BLOCKS[1]).result()))
}

/// A club record's address when it is one.
unsafe fn club_ptr(p: usize) -> Option<usize> {
    let base = rd::<usize>(CLUB_TABLE);
    (p >= base && (p - base) % CLUB_SIZE == 0 && (p - base) / CLUB_SIZE < 100_000 && readable(p, 0x5b)).then_some(p)
}

/// This month, last month, this year, last year: the columns of the game's screen.
const BLOCKS: [usize; 4] = [0x70, 0x20, 0x110, 0xc0];

fn i64_at(rec: &[u8], at: usize) -> i64 {
    i64::from_le_bytes(rec[at..at + 8].try_into().unwrap())
}

/// One column of the account.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub(crate) struct Col {
    pub(crate) gate: i64,
    pub(crate) tickets: i64,
    pub(crate) tv: i64,
    pub(crate) merch: i64,
    pub(crate) sold: i64,
    pub(crate) other_in: i64, // prize money, investments, interest earned, other income
    pub(crate) wages: i64,
    pub(crate) bonuses: i64, // bonuses and signing-on fees
    pub(crate) bought: i64,
    pub(crate) ground: i64,
    pub(crate) other_out: i64, // interest paid, league fines, dividends, other costs
}

impl Col {
    pub(crate) fn turnover(&self) -> i64 {
        self.gate + self.tickets + self.tv + self.merch
    }
    pub(crate) fn income(&self) -> i64 {
        self.turnover() + self.sold + self.other_in
    }
    pub(crate) fn spend(&self) -> i64 {
        self.wages + self.bonuses + self.bought + self.ground + self.other_out
    }
    pub(crate) fn result(&self) -> i64 {
        self.income() - self.spend()
    }
}

/// The account's column from the block at `base` of a finance record.
pub(crate) fn column(rec: &[u8], base: usize) -> Col {
    let n = |o: usize| i32_at(rec, base + o);
    Col {
        gate: n(0x30),
        tickets: n(0x3c),
        tv: n(0x48),
        merch: n(0x4c),
        sold: i64_at(rec, base + 8),
        other_in: n(0x38) + n(0x44) + n(0x40) + n(0x34),
        wages: n(0x20),
        bonuses: n(0x28) + n(0x2c),
        bought: i64_at(rec, base),
        ground: n(0x1c),
        other_out: n(0x14) + n(0x18) + n(0x24) + n(0x10),
    }
}

const FINANCE_TABLE: usize = 0xae2a38; // FinanceTable*
const FINANCE_FOR_CLUB: usize = 0x5a0590; // thiscall(table, Club*) -> record*
const RECORD: usize = 359;

/// Notes where a name stands, for its link.
unsafe fn name_box(dry: bool, x: i32, y: i32, f: u32, name: &str) {
    if !dry {
        hit((x, y, x + text_width(f, &to_latin1(name)), y + exe::font_get_height(f as i32) + 2), Link::Name(name.to_string()));
    }
}

/// A row of five stars for an ability of 0 to 200, in halves.
unsafe fn stars(x: i32, y: i32, size: i32, ability: i32, colour: [u8; 3]) {
    if !dry() {
        drawing_of_text(format!("stars:{},{}", (ability * 10 + 100) / 200, (colour == GOLD) as i32).as_bytes(), [x, y, x + 6 * size.max(12), y + size]);
    }
}

/// Draws a report (0 the physio's, 1 the youth coach's, 2 the chief scout's) in `r`, in the largest fonts that fit.
pub(super) unsafe fn draw(page: usize, text: &str, r: Rect) {
    let (medical, youth, scouting) = (decode_medical(text).filter(|_| page == 0), decode_youth(text).filter(|_| page == 1), decode_scouting(text).filter(|_| page == 2));
    let by = match (&medical, &youth, &scouting) {
        (Some(m), ..) => format!("{}  -  {}, head physio ({}/20)", m.date, m.physio, m.skill),
        (_, Some(y), _) => format!("{}  -  {}, youth coach (judging potential {}/20, working with youngsters {}/20)", y.date, y.coach, y.judging, y.youngsters),
        (.., Some(s)) => format!("{}  -  {}, chief scout", s.date, s.scout),
        _ => return,
    };
    rounded(r.0, r.1, r.2, r.3, AREA, 6);
    let head = fit_font(&[3, 2, 1], by.as_bytes(), (r.2 - r.0) * 9 / 10);
    let top = r.1 + exe::font_get_height(head as i32) * 3 / 2;
    text_at(r.0 + (r.2 - r.0) / 20, r.1 + 4, top, head, GOLD, &to_latin1(&by), 0);
    match (&medical, &youth, &scouting) {
        (Some(m), ..) => save_image::page(r, "medical", &m.club, &m.date),
        (_, Some(y), _) => save_image::page(r, "youth", &y.club, &y.date),
        (.., Some(s)) => save_image::page(r, "scouting", &s.club, &s.date),
        _ => {}
    }
    let paint = |dry: bool, [fb, fm, fs, ft]: [u32; 4]| match (&medical, &youth, &scouting) {
        (Some(m), ..) => paint_medical(m, dry, r.0, top, r.2 - r.0, fb, fm, fs, ft),
        (_, Some(y), _) => paint_youth(y, dry, r.0, top, r.2 - r.0, fb, fm, fs, ft),
        (.., Some(s)) => paint_scouting(s, dry, r.0, top, r.2 - r.0, fb, fm, fs, ft),
        _ => 0,
    };
    let tiers = [[5, 5, 5, 5], [5, 5, 5, 3], [3, 3, 3, 3], [3, 3, 3, 2], [2, 2, 2, 2], [2, 2, 2, 1], [2, 1, 1, 1]];
    paint(false, tiers.into_iter().find(|&t| paint(true, t) <= r.3 - 8).unwrap_or(tiers[6]));
}
fn i32_at(rec: &[u8], at: usize) -> i64 {
    i32::from_le_bytes(rec[at..at + 4].try_into().unwrap()) as i64
}

impl finreport::Money {
    /// "E1,129,140"; a negative one "(E1,129,140)".
    pub(crate) fn full(&self, v: i64) -> String {
        // (the game cuts the conversion, it does not round it: 8,741,367 at 2.5 shows 21,853,417)
        let shown = (v as f64 * self.rate).trunc() as i64;
        let digits = shown.unsigned_abs().to_string();
        let mut out = String::new();
        for (k, c) in digits.chars().enumerate() {
            if k > 0 && (digits.len() - k) % 3 == 0 {
                out.push(',');
            }
            out.push(c);
        }
        if shown < 0 { format!("({}{out})", self.symbol) } else { format!("{}{out}", self.symbol) }
    }
}
