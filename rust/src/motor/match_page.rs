use super::*;
use cm0102_base::hd;
use std::ffi::CString;

// The match overview of the Modern UI (option `MatchOverview`): one band with the competition, the ground, the date and
// the scores per part of the match, a strip with the key figures and the possession of both sides, and a timeline with
// the goals and red cards. Each is one picture widget whose text holds the numbers, so a network client draws the same.

const LABEL: [i32; 3] = [0x8a, 0x92, 0x9e];
const WHITE: [i32; 3] = [0xf0, 0xf2, 0xf4];
const PANEL: [i32; 3] = [0x14, 0x17, 0x1c];
const CARD: [i32; 3] = [0xd8, 0x30, 0x30];
/// The height of the strip in the game's 800 x 600 units.
pub(crate) const STRIP: i32 = 0x55;

/// The style's text cut to what fits in a widget.
fn widget_text(mut text: Vec<u8>) -> CString {
    text.retain(|&c| c != 0);
    text.truncate(250);
    CString::new(text).unwrap_or_default()
}

/// The band's text: "match:competition|label|ground or part|date|HALF TIME 1-0|FULL TIME -...".
/// `playing` is the match record when the match still goes on.
pub(crate) unsafe fn match_band(part: usize, record: usize, playing: bool, label: &[u8], place: &[u8], date: &[u8]) -> CString {
    let goals = |home: usize| (read_i8(part + home), read_i8(part + home + 1));
    let score = |(home, away): (i8, i8)| if home < 0 { "-".to_string() } else { format!("{home}-{away}") };
    let mut slots = vec![("HALF TIME", score(goals(fixture::HOME_GOALS_HALF_TIME)))];
    let extra = goals(fixture::HOME_GOALS_EXTRA_TIME);
    let now = (read_i8(record + match_record::HOME_TEAM), read_i8(record + match_record::HOME_TEAM + match_record::SIDE_SIZE));
    slots.push(("FULL TIME", if playing && extra.0 < 0 { "-".into() } else if playing || extra.0 >= 0 { score(goals(fixture::HOME_GOALS)) } else { score(now) }));
    if extra.0 >= 0 {
        slots.push(("EXTRA TIME", score(extra)));
    }
    let shootout = read_u32(record + match_record::SHOOTOUT) != 0;
    let penalties = if shootout {
        (read_i8(record + match_record::HOME_SHOOTOUT_GOALS), read_i8(record + match_record::AWAY_SHOOTOUT_GOALS))
    } else {
        goals(fixture::HOME_PENALTIES)
    };
    if penalties.0 >= 0 {
        slots.push(("PENALTIES", score(penalties)));
    }
    if read_i8(part + fixture::HOME_AGGREGATE) >= 0 {
        slots.push(("AGGREGATE", score(goals(fixture::HOME_AGGREGATE))));
    }
    let competition = read_usize(part + fixture::COMPETITION);
    let name = if competition == 0 { Vec::new() } else { core::slice::from_raw_parts((competition + 4) as *const u8, c_string_len(competition + 4)).to_vec() };
    let mut text = [b"match:", &name[..], b"|", label.trim_ascii(), b"|", place, b"|", date].concat();
    for (what, value) in slots {
        text.extend(format!("|{what} {value}").bytes());
    }
    // level on aggregate after the match and no shoot-out: away goals decided it
    if read_i8(part + fixture::HOME_AGGREGATE) >= 0 && penalties.0 < 0 && !playing {
        let tonight = if extra.0 >= 0 { extra } else { now };
        if let Some(winner) = away_goals_side(goals(fixture::HOME_AGGREGATE), tonight) {
            let club = read_usize(G_CLUB_TABLE).wrapping_add(read_usize(record + winner * 4).wrapping_mul(club::SIZE)) + club::SHORT_NAME;
            text.extend_from_slice(b"|AWAY GOALS");
            text.push(b'\t');
            text.extend_from_slice(core::slice::from_raw_parts(club as *const u8, c_string_len(club)));
        }
    }
    widget_text(text)
}

/// The side (0 home, 1 away) that went through on away goals, from the aggregate and tonight's score (both home,
/// away): level on aggregate, the home side's away goals are its aggregate less tonight's.
fn away_goals_side((ah, aa): (i8, i8), (home, away): (i8, i8)) -> Option<usize> {
    let first_leg = ah - home;
    (ah == aa && home >= 0 && first_leg != away).then(|| (first_leg < away) as usize)
}

/// The strip's text: "play:possession,end" + five figures a side + four kit colours + the timeline's events, each
/// side * 10000 + red card * 1000 + minute.
pub(crate) unsafe fn match_strip(record: usize, playing: bool) -> CString {
    use match_record as m;
    let part = |won: i32, all: i32| if all > 0 { won * 100 / all } else { 0 };
    let possession = match (read_u8(record + m::HOME_RECENT_POSSESSION) as i32, read_u8(record + m::HOME_RECENT_POSSESSION + m::SIDE_SIZE)) {
        _ if !playing => -1,
        (0, _) | (_, 0) => 50,
        (home, _) => home,
    };
    let mut events = Vec::new();
    for k in 0..50 {
        let event = record + m::EVENTS + 4 * k;
        let (side, kind, minute) = (read_u8(event) as i32, read_u8(event + 2), read_u8(event + 3) as i32 + 1);
        if side == 0xff {
            break;
        }
        match kind {
            1..=3 => events.push((side ^ (kind == 2) as i32) * 10000 + minute),
            5 => events.push(side * 10000 + 1000 + minute),
            _ => {}
        }
    }
    let end = if matches!(read_u16(record + m::PERIOD_END), 0x483 | 0x528) || events.iter().any(|e| e % 1000 > 97) { 120 } else { 90 };
    let mut numbers = vec![possession, end];
    for side in [0, m::SIDE_SIZE] {
        let byte = |at: usize| read_u8(record + at + side) as i32;
        let word = |at: usize| read_u16(record + at + side) as i32;
        numbers.extend([byte(m::HOME_SHOTS), byte(m::HOME_SHOTS_ON_TARGET), part(word(m::HOME_PASSES_COMPLETED), word(m::HOME_PASSES)),
            part(word(m::HOME_TACKLES_WON), word(m::HOME_TACKLES)), byte(m::HOME_YELLOW_CARDS)]);
    }
    for (club, kit) in [(0, m::HOME_KIT), (4, m::AWAY_KIT)] {
        let club = read_usize(G_CLUB_TABLE).wrapping_add(read_usize(record + club).wrapping_mul(club::SIZE));
        let (mut letters, mut face) = (0u32, 0u32);
        exe::database_get_club_kit_colours(club, read_u8(record + kit) as u32, &mut letters, &mut face);
        for colour in [face, letters] {
            let c = unpack_pixel(colour & 0xffff, SCREEN_PIXEL_FORMAT);
            numbers.push((c[0] as i32) << 16 | (c[1] as i32) << 8 | c[2] as i32);
        }
    }
    numbers.extend(events);
    let mut text = String::from("play:");
    for number in numbers {
        let next = format!("{number},");
        if text.len() + next.len() > 250 {
            break;
        }
        text += &next;
    }
    widget_text(text.into_bytes())
}

/// Adds the strip to the screen; returns its widget.
pub(crate) unsafe fn strip_item(top: i32, bottom: i32, record: usize, playing: bool) -> usize {
    let text_item: ManagerTextFn = core::mem::transmute(FN_SCREENMANAGER_ADD_TEXT_ITEM);
    let text = match_strip(record, playing);
    text_item(SCREEN_MANAGER, 0x6e, top as usize, 0x30c, bottom as usize, PICTURE as usize, 0, 0xc, 1, 0, text.as_ptr() as usize, 1)
}

/// Whether a figure of the strip differs between two records.
pub(crate) unsafe fn match_strip_changed(old: usize, new: usize) -> bool {
    use match_record as m;
    let bytes = |record: usize, from: usize, len: usize| core::slice::from_raw_parts((record + from) as *const u8, len);
    let figures = m::HOME_RECENT_POSSESSION + 1 - m::HOME_SHOTS;
    old == 0
        || [m::HOME_SHOTS, m::HOME_SHOTS + m::SIDE_SIZE].iter().any(|&at| bytes(old, at, figures) != bytes(new, at, figures))
        || bytes(old, m::EVENTS, 200) != bytes(new, m::EVENTS, 200)
}

/// A text with its middle at `cx`.
unsafe fn centred(cx: i32, y1: i32, y2: i32, font: usize, colour: [i32; 3], text: &[u8]) {
    let half = text_width(font, text) / 2 + 1;
    text_line([cx - half, y1, cx + half + 2, y2], font, colour, text);
}

unsafe fn fill(rect: [i32; 4], colour: [i32; 3], share: f32) {
    if rect[2] >= rect[0] && rect[3] >= rect[1] {
        paint(rect, |_, _| (colour, share));
    }
}

unsafe fn dot(cx: i32, cy: i32, r: i32, colour: [i32; 3]) {
    paint_shape([cx - r - 1, cy - r - 1, cx + r + 1, cy + r + 1], false, |x, y| (colour, hd::rim(r as f32 + 0.5 - far(x, y, cx, cy))));
}

/// A football: white with a dark rim and dark patches.
unsafe fn ball(cx: i32, cy: i32, r: i32) {
    let turn = core::f32::consts::TAU / 5.0;
    let rf = r as f32;
    paint_shape([cx - r - 1, cy - r - 1, cx + r + 1, cy + r + 1], false, |px, py| {
        let (mut inside, mut dark, step) = (0, 0, hd::step());
        for s in 0..9 {
            let x = px - cx as f32 + ((s % 3) as f32 - 1.0) / 3.0 * step;
            let y = py - cy as f32 + ((s / 3) as f32 - 1.0) / 3.0 * step;
            let d = x.hypot(y);
            if d <= rf {
                inside += 1;
                let patch = |k: i32| {
                    let a = k as f32 * turn - core::f32::consts::FRAC_PI_2;
                    (x - a.cos() * rf * 0.95).hypot(y - a.sin() * rf * 0.95) < rf * 0.3
                };
                dark += (d > rf - 1.2 || d < rf * 0.32 || (0..5).any(patch)) as i32;
            }
        }
        let v = if inside == 0 { 0 } else { 0xf4 - 0xe0 * dark / inside };
        ([v, v, v], inside as f32 / 9.0)
    });
}

/// The picture before an event: "goal", "own", "missed", "off", "injured"; its colour goes on the name.
pub(crate) fn event_look(kind: u8) -> (&'static core::ffi::CStr, [i32; 3]) {
    match kind {
        1 | 3 => (c"event:goal", [0x4c, 0xc0, 0x7a]),
        2 => (c"event:own", [0xa8, 0x8c, 0xf0]),
        5 => (c"event:off", [0xe8, 0x54, 0x50]),
        4 => (c"event:missed", [0xa0, 0xa6, 0xae]),
        _ => (c"event:injured", [0xe0, 0x70, 0x60]),
    }
}

unsafe fn event([x1, y1, x2, y2]: [i32; 4], kind: &str) {
    let r = ((y2 - y1).min(x2 - x1) * 36 / 100).max(4);
    // ("<": a card with another picture to its right)
    let (kind, over) = kind.strip_suffix('<').map_or((kind, 0), |k| (k, 2 * r));
    let (cx, cy) = (x2 - r - 3 - over, (y1 + y2) / 2);
    let cross = |colour: [i32; 3], turned: bool| {
        let thick = (r / 3).max(1);
        paint_shape([cx - r, cy - r, cx + r, cy + r], true, |x, y| {
            let (dx, dy) = (x - cx as f32, y - cy as f32);
            let off = if turned { (dx - dy).abs().min((dx + dy).abs()) } else { dx.abs().min(dy.abs()) };
            (colour, hd::rim(thick as f32 + 1.0 - off))
        });
    };
    match kind {
        "goal" | "own" => ball(cx, cy, r + 1),
        "off" => fill([cx - r * 7 / 10, cy - r, cx + r * 7 / 10, cy + r], CARD, 1.0),
        "yellow" => fill([cx - r * 7 / 10, cy - r, cx + r * 7 / 10, cy + r], [0xe8, 0xc4, 0x30], 1.0),
        // (Segoe's "switch": two arrows)
        "sub" => super::canvas::draw_icon(0xE8AB, cx, cy - r, 2 * r, [0x9c, 0xc4, 0xe8]),
        "missed" => cross(event_look(4).1, true),
        _ => cross(event_look(6).1, false),
    }
}

/// The weather as a picture's text, "sky:rain,1" (1 with wind), from the wind and the rain of the weather record.
pub(crate) fn sky_text(wind: i8, rain: i8) -> CString {
    let sky = match rain {
        1..=3 => "rain",
        5 => "downpour",
        6..=9 => "snow",
        _ => "sun",
    };
    CString::new(format!("sky:{sky},{}", (wind > 0) as i32)).unwrap_or_default()
}

pub(crate) unsafe fn sky([x1, y1, x2, y2]: [i32; 4], text: &str) {
    let (kind, wind) = text.split_once(',').unwrap_or((text, "0"));
    let (cx, cy, r) = ((x1 + x2) / 2, (y1 + y2) / 2, ((y2 - y1).min(x2 - x1) * 45 / 100).max(5));
    let (grey, blue) = ([0xc8, 0xcc, 0xd4], [0x5c, 0xa8, 0xf0]);
    if kind == "sun" {
        dot(cx, cy, r / 2, GOLD);
        for k in 0..8 {
            let (dy, dx) = (k as f32 * core::f32::consts::FRAC_PI_4).sin_cos();
            dot(cx + (dx * r as f32 * 0.85) as i32, cy + (dy * r as f32 * 0.85) as i32, 1, GOLD);
        }
    } else {
        let (w, top) = (r * 8 / 10, cy - r / 4);
        dot(cx - w / 2, top + w / 6, w / 2, grey);
        dot(cx + w / 8, top - w / 6, w * 6 / 10, grey);
        dot(cx + w * 6 / 10, top + w / 5, w * 4 / 10, grey);
        let drops = if kind == "downpour" { 4 } else { 3 };
        for k in 0..drops {
            let (x, y) = (cx - r / 2 + k * r / (drops - 1), cy + r / 2 + 1);
            if kind == "snow" {
                dot(x, y + 1, 1, WHITE);
            } else {
                fill([x, y, x + 1, y + r / 3 + 1], blue, 1.0);
            }
        }
    }
    if wind == "1" {
        for (k, len) in [(0, r), (1, r * 6 / 10)] {
            fill([cx - r - len / 2, cy + r - 2 - k * 3, cx - r + len / 2, cy + r - 2 - k * 3], grey, 1.0);
        }
    }
}

unsafe fn band([x1, y1, x2, y2]: [i32; 4], text: &[u8]) {
    let parts: Vec<&[u8]> = text.split(|&c| c == b'|').collect();
    let [competition, label, place, date, slots @ ..] = &parts[..] else { return };
    look_glass([x1, y1, x2, y2]);
    let high = y2 - y1;
    let tile = high * 78 / 100;
    let (left, top) = (x1 + high * 11 / 100, (y1 + y2 - tile) / 2);
    // a light tile behind the competition's logo: many are black
    paint_shape([left, top, left + tile, top + tile], true, |x, y| {
        ([0xe6, 0xe9, 0xed], hd::rim(5.5 - canvas::past_corner(x, y, (left, top, left + tile + 1, top + tile + 1), 5.5)))
    });
    let inner = tile * 84 / 100;
    if !on(Opt::Crests) || !draw_crest(competition, left + (tile - inner) / 2, top + (tile - inner) / 2, inner) {
        let letters: Vec<u8> = competition.split(|&c| c == b' ').filter_map(|w| w.first().copied()).take(3).collect();
        centred(left + tile / 2, top, top + tile, 3, PANEL, &letters);
    }
    let slot = high; // the width of a score
    // (the away goals slot holds a club's name: two wide)
    let named = |part: &[u8]| part.contains(&b'\t');
    let right = x2 - 8 - slots.iter().map(|p| if named(p) { 2 * slot } else { slot }).sum::<i32>();
    let from = left + tile + high * 14 / 100;
    let line = high / 3;
    for (k, (what, font, colour)) in [(label, 3, GOLD), (place, 2, WHITE), (date, 1, LABEL)].into_iter().enumerate() {
        let y = y1 + k as i32 * line;
        text_line([from, y + 1, right - 4, y + line], font, colour, what);
    }
    let mut x = right;
    for part in slots {
        let wide = if named(part) { 2 * slot } else { slot };
        let cut = part.iter().rposition(|&c| c == if named(part) { b'\t' } else { b' ' }).unwrap_or(0);
        let cx = x + wide / 2;
        fill([x, y1 + high / 5, x, y2 - high / 5], [0x3a, 0x40, 0x4a], 1.0);
        centred(cx, y1 + high / 8, y1 + high / 2, 1, LABEL, &part[..cut]);
        let (font, colour) = if named(part) { (2, GOLD) } else { (5, WHITE) };
        centred(cx, y1 + high * 4 / 10, y2 - high / 10, font, colour, part.get(cut + 1..).unwrap_or_default());
        x += wide;
    }
}

/// Referee, attendance or weather, "cond:<LABEL>|<value>|<sky>": a small grey label over a gold value, the weather's
/// picture before it.
unsafe fn condition([x1, y1, x2, y2]: [i32; 4], text: &[u8]) {
    let mut parts = text.split(|&c| c == b'|');
    let (label, value) = (parts.next().unwrap_or_default(), parts.next().unwrap_or_default());
    let (cx, mid) = ((x1 + x2) / 2, (y1 + y2) / 2);
    centred(cx, y1, mid, 1, LABEL, label);
    centred(cx, mid, y2, 2, GOLD, value);
    if let Some(picture) = parts.next().and_then(|p| core::str::from_utf8(p).ok()).filter(|p| !p.is_empty()) {
        let size = y2 - mid;
        let left = cx - text_width(2, value) / 2 - size - 4;
        sky([left, mid, left + size, y2], picture);
    }
}

/// A number with its thousands apart: 61234 as "61,234".
pub(crate) fn thousands(n: u32) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (k, c) in digits.chars().enumerate() {
        if k > 0 && (digits.len() - k) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// A match event's name and minutes, cut before the first minute (with the "pen " or "og " before it).
fn name_and_minutes(line: &[u8]) -> (&[u8], &[u8]) {
    let mut at = line.iter().position(|c| c.is_ascii_digit()).unwrap_or(line.len());
    for word in [&b"m/pen "[..], b"pen ", b"og ", b"sent off ", b"injured "] {
        if line[..at].ends_with(word) {
            at -= word.len();
            break;
        }
    }
    (line[..at].trim_ascii_end(), &line[at..])
}

/// One event line of the latest scores, "lev:<kind>:<name> <minutes>": its picture, the name in its colour, the
/// minutes gold.
unsafe fn score_event([x1, y1, x2, y2]: [i32; 4], text: &[u8]) {
    let Some(colon) = text.iter().position(|&c| c == b':') else { return };
    let (look, colour) = event_look(text[..colon].first().map_or(0, |c| c.wrapping_sub(b'0')));
    let size = y2 - y1;
    event([x1, y1, x1 + size, y2], look.to_str().unwrap_or("").trim_start_matches("event:"));
    let font = super::cup_draw::font_for(size - 2) as usize;
    let (name, minutes) = name_and_minutes(text[colon + 1..].trim_ascii_start());
    let x = x1 + size + 4;
    text_line([x, y1, x2, y2], font, colour, name);
    let x = x + text_width(font, name) + 8;
    text_line([x, y1, x2.max(x), y2], font, GOLD, minutes);
}

unsafe fn strip([x1, y1, x2, y2]: [i32; 4], numbers: &[i32]) {
    let [possession, end, rest @ ..] = numbers else { return };
    if rest.len() < 14 {
        return;
    }
    let (figures, rest) = rest.split_at(10);
    let (kits, events) = rest.split_at(4);
    let rgb = |v: i32| [v >> 16 & 0xff, v >> 8 & 0xff, v & 0xff];
    look_glass([x1, y1, x2, y2]);
    let (wide, high) = (x2 - x1, y2 - y1);
    let row = high * 40 / 100;
    // the figures: five a side, the possession between them
    let middle = wide * 24 / 100;
    let cell = (wide - middle) / 10;
    let better = [true, true, true, true, false];
    for (k, name) in ["SHOTS", "ON TARGET", "PASS", "TACKLE", "YELLOWS"].iter().enumerate() {
        for side in 0..2 {
            let start = if side == 0 { x1 } else { x2 - 5 * cell };
            let cx = start + k as i32 * cell + cell / 2;
            let (mine, other) = (figures[side * 5 + k], figures[(1 - side) * 5 + k]);
            let value = if k == 2 || k == 3 { format!("{mine}%") } else { mine.to_string() };
            centred(cx, y1 + 2, y1 + row * 42 / 100, 1, LABEL, name.as_bytes());
            centred(cx, y1 + row * 40 / 100, y1 + row, 3, if better[k] && mine > other { GOLD } else { WHITE }, value.as_bytes());
        }
    }
    let (cx, half) = ((x1 + x2) / 2, middle * 44 / 100);
    if *possession >= 0 {
        centred(cx, y1 + 2, y1 + row * 42 / 100, 1, LABEL, b"LAST 5 MINS");
        let (top, bottom) = (y1 + row * 48 / 100, y1 + row * 94 / 100);
        let cut = cx - half + 2 * half * possession / 100;
        let (home_body, away_body) = sides_apart(rgb(kits[0]), rgb(kits[2]));
        fill([cx - half - 1, top - 1, cx + half + 1, bottom + 1], [0x5a, 0x62, 0x6e], 1.0);
        fill([cx - half, top, cut, bottom], home_body, 1.0);
        fill([cut + 1, top, cx + half, bottom], away_body, 1.0);
        fill([cut, top, cut + 1, bottom], PANEL, 1.0);
        text_line([cx - half + 5, top, cut, bottom], 1, legible(home_body, rgb(kits[1])), format!("{possession}%").as_bytes());
        let away = format!("{}%", 100 - possession);
        text_line([(cx + half - 5 - text_width(1, away.as_bytes())).max(cut + 1), top, cx + half + 2, bottom], 1, legible(away_body, rgb(kits[3])), away.as_bytes());
    }
    // the timeline
    let (from, to, axis) = (x1 + 40, x2 - 40, y1 + row + (high - row) / 2);
    let at = |minute: i32| from + (to - from) * minute.clamp(0, *end) / end;
    fill([from, axis - 1, to, axis + 1], [0x9a, 0xa3, 0xad], 1.0);
    for minute in (0..=*end).step_by(15) {
        let long = if minute % 45 == 0 || minute == *end { 6 } else { 3 };
        fill([at(minute), axis - long, at(minute) + 1, axis + long], [0xc8, 0xcd, 0xd4], 1.0);
    }
    let r = (high * 6 / 100).max(4);
    let line = r * 2 + 4;
    let away_near = |minute: i32| events.iter().any(|e| *e >= 10000 && (at(e % 1000) - at(minute)).abs() < r * 5);
    for (minute, label) in [(0, "0".to_string()), (45, "HT".to_string()), (*end, end.to_string())] {
        if !away_near(minute) {
            centred(at(minute), axis + 7, axis + 7 + line, 1, LABEL, label.as_bytes());
        }
    }
    for (minute, away) in events.iter().filter(|e| **e % 10000 >= 1000).map(|e| (e % 1000, *e >= 10000)) {
        let (x, w, h) = (at(minute), (r * 5 / 9).max(3), r * 3 / 2);
        let top = if away { axis + 3 } else { axis - 3 - h };
        fill([x - w, top, x + w, top + h], CARD, 1.0);
    }
    for (away, minute, label) in goal_groups(events, |a, b| at(b) - at(a), |label| r * 2 + text_width(1, label.as_bytes())) {
        let (x, down) = (at(minute), if away { 1 } else { -1 });
        let y = axis + down * (r + 7);
        fill([x, y.min(axis), x + 1, y.max(axis)], [0xc8, 0xcd, 0xd4], 1.0);
        let apart = sides_apart(rgb(kits[0]), rgb(kits[2]));
        let body = if away { apart.1 } else { apart.0 };
        let light = body[0] * 3 + body[1] * 6 + body[2] > 1800;
        dot(x, y, r + 2, if light { [0x50, 0x58, 0x62] } else { WHITE });
        dot(x, y, r, body);
        let top = if away { y + r + 1 } else { y - r - 1 - line };
        centred(x, top, top + line, 1, WHITE, label.as_bytes());
    }
}

/// The two sides' colours as they read on the dark panel: a near-black one a dark grey, and an away colour near
/// the home one lighter.
fn sides_apart(home: [i32; 3], away: [i32; 3]) -> ([i32; 3], [i32; 3]) {
    let lift = |c: [i32; 3]| if c.iter().sum::<i32>() < 120 { [0x4a, 0x4e, 0x56] } else { c };
    let (home, mut away) = (lift(home), lift(away));
    if (0..3).map(|i| (home[i] - away[i]).abs()).sum::<i32>() < 90 {
        away = away.map(|c| c + (255 - c) * 45 / 100);
    }
    (home, away)
}

/// The goals of the timeline as (away, minute, label): those of a side too close for their labels share a dot.
fn goal_groups(events: &[i32], apart: impl Fn(i32, i32) -> i32, wide: impl Fn(&str) -> i32) -> Vec<(bool, i32, String)> {
    let mut goals: Vec<i32> = events.iter().copied().filter(|e| e % 10000 < 1000).collect();
    goals.sort();
    let mut groups: Vec<(bool, i32, String)> = Vec::new();
    for goal in goals {
        let (away, minute) = (goal >= 10000, goal % 1000);
        match groups.last_mut() {
            Some(g) if g.0 == away && apart(g.1, minute) < wide(&g.2) => g.2 += &format!(", {minute}"),
            _ => groups.push((away, minute, minute.to_string())),
        }
    }
    groups
}

/// Draws a picture of the match overview; false when `text` is another.
pub(crate) unsafe fn match_drawing(text: &[u8], rect: [i32; 4]) -> bool {
    if let Some(rest) = text.strip_prefix(b"match:") {
        band(rect, rest);
        return true;
    }
    if let Some(rest) = text.strip_prefix(b"cond:") {
        condition(rect, rest);
        return true;
    }
    if let Some(rest) = text.strip_prefix(b"lev:") {
        score_event(rect, rest);
        return true;
    }
    let Some((name, values)) = core::str::from_utf8(text).ok().and_then(|t| t.split_once(':')) else { return false };
    match name {
        "play" => strip(rect, &values.split(',').filter_map(|v| v.parse().ok()).collect::<Vec<i32>>()),
        "event" => event(rect, values),
        "sky" => sky(rect, values),
        _ => return false,
    }
    true
}

/// The face and the digits of a score tile: dark and white with the option, else as given.
pub(crate) unsafe fn score_tile(face: usize, digits: usize) -> (usize, usize) {
    if on(Opt::MatchOverview) { (text_word([0x1c, 0x21, 0x28]) as usize, text_word(WHITE) as usize) } else { (face, digits) }
}

/// The crests before the two score tiles.
pub(crate) unsafe fn match_crests(home: usize, away: usize) {
    if on(Opt::MatchOverview) {
        for (club, tile) in [(home, 0x18f), (away, 0x2e9)] {
            picture_item([tile - 0x33, 0xf, tile - 5, 0x41], club + club::SHORT_NAME);
        }
    }
}

#[test]
fn goals_close_together_share_a_dot() {
    let groups = goal_groups(&[30, 10031, 32, 1040, 80], |a, b| (b - a) * 10, |label| 20 + label.len() as i32 * 5);
    assert_eq!(groups, [(false, 30, "30, 32".into()), (false, 80, "80".into()), (true, 31, "31".into())]);
}

#[test]
fn away_goals_and_event_minutes() {
    // first leg 1-0 at the other ground, tonight 2-1: 2-2 on aggregate, the visitors' away goal counts
    assert_eq!((away_goals_side((2, 2), (2, 1)), away_goals_side((3, 2), (2, 1))), (Some(1), None));
    assert_eq!(name_and_minutes(b"A. Cole pen 12, 34"), (&b"A. Cole"[..], &b"pen 12, 34"[..]));
    assert_eq!((thousands(900), thousands(61234)), ("900".into(), "61,234".into()));
}

#[test]
fn the_weather_gets_its_picture() {
    assert_eq!(sky_text(0, 0).to_bytes(), b"sky:sun,0");
    assert_eq!(sky_text(4, 5).to_bytes(), b"sky:downpour,1");
}
