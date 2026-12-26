use super::canvas::Far;
use super::*;

// The news screen as an inbox (option `NewsInbox`): the list on the left, the open story on the right. A row of the list
// and the head of the story are each one picture widget whose text holds what it shows (`news_drawing`), so a network
// client draws the same.

type Colour = [i32; 3];

/// What a story is about, by the words of its headline (English): it picks the picture, the label and their colour.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Kind {
    Transfer, Signed, Sacked, Injury, Ban, Warning, Fine, Scout, Contract, Record, MoodUp, MoodDown, Media, Award, Match, Club, Youth, Other,
}

/// The label and the colour of each kind, in the order of `Kind`.
pub(crate) const LABELS: [(Kind, &str, Colour); 18] = [
    (Kind::Transfer, "TRANSFER", [0x4c, 0x9c, 0xe8]), (Kind::Signed, "TRANSFER", [0x4c, 0x9c, 0xe8]), (Kind::Sacked, "CLUB", [0xe0, 0x50, 0x50]),
    (Kind::Injury, "INJURY", [0xe0, 0x60, 0x58]), (Kind::Ban, "DISCIPLINE", [0xd8, 0x30, 0x30]), (Kind::Warning, "DISCIPLINE", [0xe8, 0xc0, 0x30]),
    (Kind::Fine, "FINE", [0x4c, 0xb0, 0x6a]), (Kind::Scout, "SCOUTING", [0x3e, 0xb0, 0xa8]), (Kind::Contract, "CONTRACT", [0x9a, 0x7c, 0xe0]),
    (Kind::Record, "RECORD", [0xd0, 0xa0, 0x40]), (Kind::MoodUp, "PLAYER", [0x4c, 0xc0, 0x7a]), (Kind::MoodDown, "PLAYER", [0xe0, 0x60, 0x58]),
    (Kind::Media, "MEDIA", [0xe8, 0x8a, 0x3a]), (Kind::Award, "AWARD", [0xe0, 0xb8, 0x50]), (Kind::Match, "MATCH", [0x4c, 0xc0, 0x7a]),
    (Kind::Club, "CLUB", [0x8a, 0x98, 0xb0]), (Kind::Youth, "YOUTH", [0x8c, 0xd0, 0x5a]), (Kind::Other, "NEWS", [0x8a, 0x90, 0x98]),
];

/// "Sunderland get Vega": "<club> get <Name>", the name one capitalised last word ("PSV get easy draw" is no signing).
fn gets_player(head: &str) -> bool {
    head.trim().rsplit_once(" get ").is_some_and(|(club, name)| !club.is_empty() && !name.contains(' ') && name.starts_with(char::is_uppercase))
}

/// A transfer that has happened, not one still going on (a bid, talks, a rumour).
fn finished_transfer(head: &str) -> bool {
    let h = format!(" {} ", head.to_lowercase());
    let going = [" bid", "talks", "rumour", "target", "linked", "interest", "offer", "could ", " may ", " to sign", " to join", " to move", " want", " eye", " chase", " plan", "?"];
    !going.iter().any(|w| h.contains(w))
        && (gets_player(head) || [" sign ", " signs ", " signed ", " moves to ", " joins ", " completes ", " seal "].iter().any(|w| h.contains(w)))
}

/// The kind of a headline. The order matters: "unhappy" holds "happy", a board's word may hold a match word.
pub(crate) fn kind(head: &str) -> Kind {
    let h = head.to_lowercase();
    let any = |ws: &[&str]| ws.iter().any(|w| h.contains(w));
    // whole words: "fine" is no "Finland" or "final"
    let word = |ws: &[&str]| h.split(|c: char| !c.is_alphanumeric()).any(|x| ws.contains(&x));
    if any(&["supporters' trust", "happy birthday"]) || h.contains(':') && any(&[" games for ", " goals for "])
        || word(&["host", "hosts", "hosting"]) && any(&["bid", "championship", "world cup", "olympic"]) {
        Kind::Other
    } else if any(&["youth intake", "youngster", "youth coach's"]) {
        Kind::Youth
    } else if word(&["fined"]) || word(&["fine", "fines"]) && word(&["fa", "over", "wages", "for", "club", "accepts", "his", "appeals", "disputes"]) {
        Kind::Fine
    } else if any(&["banned", "suspen", "sent off"]) {
        Kind::Ban
    } else if any(&["disciplin", "warning", "reprimand", "outburst", "complaint", "referee", "touchline"]) {
        Kind::Warning
    } else if any(&["sacked", "sacks", " sack ", "dismiss", "fired", "relieved of"]) {
        Kind::Sacked
    } else if any(&["selected in", "called up", "recalled to"]) && any(&["squad"]) {
        Kind::Match
    } else if any(&["position of manager", "manager's job", "managerial post", "job offer", "facilit"])
        || any(&["board ", "chairman"]) && !any(&["bid", "transfer", "offer", "sign", "loan"]) {
        Kind::Club
    } else if any(&["injur", "physio's", "back in training", "fitness", "out for", "resumes", "surgery", "knock", "returns to"]) {
        Kind::Injury
    } else if any(&["scout", "files his report", "files her report"]) {
        Kind::Scout
    } else if any(&["record"]) {
        Kind::Record
    } else if any(&["disheartened", "unhappy", "angry", "upset", "frustrated", "disappointed", "criticis", "furious", "unsettled"]) {
        Kind::MoodDown
    } else if any(&["praised", "delighted", "happy", "pleased", "impressed", "thrilled"]) {
        Kind::MoodUp
    } else if any(&["contract", "renew", "extension", "new deal", "retire"]) {
        Kind::Contract
    } else if finished_transfer(head) {
        Kind::Signed
    } else if any(&["transfer", "bid", "sign", "offer", "to buy", "loan", "fee", "joins", "accepts", "move", "swap", "release", "free agent", "target", "for sale", "chase for"]) {
        Kind::Transfer
    } else if any(&["rumour", "linked", "mark on", "media", "speculat", "claims", "press", "tipped", "backs", "warns", "insists", "says"]) {
        Kind::Media
    } else if any(&["award", "player of", "manager of", "team of", "golden", "of the month", "of the year", "prize"]) {
        Kind::Award
    } else if any(&[" v ", " win", " draw", " lose", "beat", "defeat", "result", "match", "victory", "thrash", "cup", "league", "fixture", "goal", "title", "promot", "relegat"]) {
        Kind::Match
    } else if any(&["board", "chairman", "manager", "job", "appointed", "resign", "takeover", "financ", "stadium", "message", "squad"]) {
        Kind::Club
    } else {
        Kind::Other
    }
}

/// The colour of the picture of a kind at a point (−1 to 1 both ways, y down); none where nothing is drawn.
fn shape(k: Kind, x: f32, y: f32, c: Colour) -> Option<Colour> {
    const HOLE: Colour = [0x1a, 0x1e, 0x24];
    let (ax, ay, far) = (x.abs(), y.abs(), x.to(y));
    let within = |b: bool| b.then_some(c);
    let holed = |outer: bool, hole: bool| outer.then_some(if hole { HOLE } else { c });
    match k {
        Kind::Match => {
            // a ball: black patches in the middle and at the edge
            let patch = far < 0.33 || far > 0.6 && (y.atan2(x) * 2.5 / core::f32::consts::PI + 1.25).rem_euclid(1.0) < 0.36;
            (far <= 1.0).then_some(if patch { [0x14, 0x16, 0x18] } else { [0xf4, 0xf4, 0xf4] })
        }
        Kind::Injury => within(ax < 0.36 || ay < 0.36),
        Kind::Ban => within(ax < 0.7),
        Kind::Warning => within(ax < 0.25 && (y < 0.4 || y > 0.65)),
        Kind::Fine => within((0.62..1.0).contains(&far) && !(x > 0.0 && ay < x * 0.8) || x < 0.3 && (0.14..0.32).contains(&ay)),
        Kind::Transfer => {
            // two arrows, right over left
            let along = if y < 0.0 { x } else { -x };
            let off = (ay - 0.5).abs();
            within(off < 0.13 || along > 0.4 && off < (1.0 - along) * 0.8)
        }
        Kind::Signed => holed(y > -0.25 || ax < 0.5 && y < -0.72 || (0.28..0.5).contains(&ax), (0.22..0.36).contains(&y)),
        Kind::Sacked => within((x - y).abs() < 0.35 || (x + y).abs() < 0.35),
        Kind::Scout => {
            let ring = (x + 0.25).to(y + 0.25);
            within((0.5..0.75).contains(&ring) || x > 0.2 && y > 0.2 && (x - y).abs() < 0.3)
        }
        Kind::Contract | Kind::Other => holed(ax < 0.75, ax < 0.5 && ((y * 2.0 + 0.1).rem_euclid(1.0) < 0.3) && ay < 0.8),
        Kind::Record => {
            let bar = ((x + 1.0) * 1.5) as i32;
            within((x + 1.0) * 1.5 - bar as f32 <= 0.8 && y > 0.4 - bar as f32 * 0.7)
        }
        Kind::Media => within(ay < 0.7 && y < 0.5 || (0.5..1.0).contains(&y) && x > -0.5 && x < 0.5 - y),
        Kind::MoodUp | Kind::MoodDown => {
            let y = if k == Kind::MoodUp { y } else { -y };
            within(y < 0.0 && ax < y + 1.0 || y >= 0.0 && ax < 0.3)
        }
        Kind::Award => {
            if x.to(y - 0.3) < 0.62 {
                Some(c)
            } else {
                (y < 0.0 && (0.12..0.55).contains(&ax)).then_some(if x < 0.0 { [0x4c, 0x9c, 0xe8] } else { [0xd8, 0x30, 0x30] })
            }
        }
        Kind::Club => within(ax < 0.8 && (y < 0.0 || ax < 0.8 * (1.0 - y))),
        Kind::Youth => within(ax < 0.13 && y > -0.3 || (x + 0.45).to(y + 0.3) < 0.42 || (x - 0.45).to(y + 0.55) < 0.42),
    }
}

/// Draws the picture of a kind in `size` × `size` pixels with its top left at (x, y).
pub(crate) unsafe fn icon(k: Kind, x: i32, y: i32, size: i32) {
    let colour = LABELS[k as usize].2;
    paint_shape([x, y, x + size - 1, y + size - 1], false, |px, py| {
        let (mut sum, mut hits, step) = ([0i32; 3], 0, cm0102_base::hd::step());
        for s in 0..16 {
            let at = |p: f32, part: i32| (p + 0.5 + (part as f32 / 4.0 - 0.375) * step) * 2.0 / size as f32 - 1.0;
            if let Some(c) = shape(k, at(px - x as f32, s % 4), at(py - y as f32, s / 4), colour) {
                sum = core::array::from_fn(|i| sum[i] + c[i]);
                hits += 1;
            }
        }
        (sum.map(|v| v / hits.max(1)), hits as f32 / 16.0)
    });
}

/// "Fri 17th Oct EVE" and "17.10.28" as "Fri 17 Oct" and "17 Oct".
fn short_date(date: &str) -> String {
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let parts: Vec<_> = date.trim().split('.').filter_map(|p| p.parse::<usize>().ok()).collect();
    if let &[day, month @ 1..=12, _] = &parts[..] {
        return format!("{day} {}", MONTHS[month - 1]);
    }
    let words = date.split_whitespace().take(3).map(|w| if w.starts_with(|c: char| c.is_ascii_digit()) { w.trim_end_matches(char::is_alphabetic) } else { w });
    words.collect::<Vec<_>>().join(" ")
}

/// A colour as the game's colour word.
pub(crate) unsafe fn text_word(c: Colour) -> u32 {
    pack_pixel(c[0] as u8, c[1] as u8, c[2] as u8, SCREEN_PIXEL_FORMAT) as u32
}

/// The width of a text in pixels.
pub(crate) unsafe fn text_width(font: usize, text: &[u8]) -> i32 {
    exe::font_text_width(font, [text, b"\0"].concat().as_ptr())
}

/// A line of text from the left of `rect`, cut at the end when it does not fit.
pub(crate) unsafe fn text_line([x1, y1, x2, y2]: [i32; 4], font: usize, colour: Colour, mut text: &[u8]) {
    while !text.is_empty() && text_width(font, text) > x2 - x1 {
        text = &text[..text.len() - 1];
    }
    let text = [text, b"\0"].concat();
    exe::gui_draw_text_box(x1, y1, x2, y2, 1, font as u32, text_word(colour), text.as_ptr() as usize, -1);
}

/// The crest, or a tile with the picture of the kind when the story has no club or the pack no crest of it (false).
unsafe fn emblem(crest: &[u8], k: Kind, x: i32, y: i32, size: i32) -> bool {
    if own_news::portrait(crest, x, y, size) {
        return true;
    }
    if on(Opt::Crests) && !crest.is_empty() && draw_crest(crest, x, y, size) {
        return true;
    }
    let tile = LABELS[k as usize].2.map(|v| v * 30 / 100);
    let radius = size as f32 / 5.0;
    paint_shape([x, y, x + size - 1, y + size - 1], true, |px, py| {
        (tile, cm0102_base::hd::rim(radius + 0.5 - canvas::past_corner(px, py, (x, y, x + size, y + size), radius)))
    });
    let side = size * 6 / 10;
    icon(k, x + (size - side) / 2, y + (size - side) / 2, side);
    false
}

/// Draws a row of the inbox, "news:<state>|<crest>|<date>|<headline>" with the state 0 read, 1 unread, 2 open, or the head
/// of the open story, "story:|<crest>|<date>|<headline>"; false for another text.
pub(crate) unsafe fn news_drawing(text: &[u8], [x1, y1, x2, y2]: [i32; 4]) -> bool {
    let mut parts = text.splitn(4, |&c| c == b'|');
    let (Some(what), Some(crest), Some(date), Some(head)) = (parts.next(), parts.next(), parts.next(), parts.next()) else { return false };
    let k = kind(&head.iter().map(|&c| c as char).collect::<String>());
    let (_, label, colour) = LABELS[k as usize];
    let height = y2 - y1 + 1;
    let (gold, dim) = ([0xe0, 0xb8, 0x50], [0xa4, 0xaa, 0xb2]);
    if what == b"story:" {
        let size = height - 8;
        emblem(crest, k, x1 + 4, y1 + 4, size);
        let (left, middle) = (x1 + size + 16, y1 + height * 11 / 20);
        text_line([left, y1, x2 - 4, middle], 4, gold, head);
        text_line([left, middle, x2 - 4, y2 - 2], 1, dim, date);
        text_line([left + text_width(1, date) + 16, middle, x2 - 4, y2 - 2], 1, colour, label.as_bytes());
        paint([x1 + 4, y2, x2 - 4, y2], |_, _| ([0x4a, 0x50, 0x5a], 1.0));
        return true;
    }
    let state = match what {
        b"news:0" => 0,
        b"news:1" => 1,
        b"news:2" => 2,
        _ => return false,
    };
    if state == 2 {
        paint([x1, y1, x2, y2], |x, _| if x < x1 + 4 { (gold, 1.0) } else { ([0x4c, 0x42, 0x24], 1.0) });
    }
    let dot = height / 6;
    if state == 1 {
        let (cx, cy, r) = (x1 + 6 + dot / 2, (y1 + y2) / 2, dot as f32 / 2.0);
        paint_shape([cx - dot, cy - dot, cx + dot, cy + dot], false, |x, y| (gold, cm0102_base::hd::rim(r + 0.5 - far(x, y, cx, cy))));
    }
    let left = x1 + 10 + dot;
    emblem(crest, k, left, y1 + 2, height - 4);
    let left = left + height + 4;
    // (the calm look: a larger headline with more of the row; the dot and white alone say unread)
    let large = on(Opt::CalmLook) && display_coords_scaled();
    let middle = if large { y1 + height * 58 / 100 } else { (y1 + y2) / 2 };
    let wide = text_width(1, date);
    let room = x2 - wide - 16;
    text_line([x2 - wide - 8, y1 + 1, x2 - 4, middle], 1, if state == 1 { gold } else { dim }, date);
    let font = if large && left + text_width(3, head) <= room { 3 } else { 2 };
    text_line([left, y1 + 1, room, middle], font, if state == 0 { [0xc8, 0xcc, 0xd2] } else { [0xff, 0xff, 0xff] }, head);
    if state == 1 && !large {
        text_line([left + 1, y1 + 1, room, middle], 2, [0xff, 0xff, 0xff], head);
    }
    let small = height / 3;
    icon(k, left, middle + (y2 - middle - small) / 2, small);
    text_line([left + small + 6, middle, x2 - 4, y2 - 1], 1, colour, label.as_bytes());
    true
}

/// Whether a headline is about the manager's own club though it names another: the board's stories name the opponent
/// ("Board delighted after NEC game"); a chairman or a search only when the headline links no club.
fn own_club_story(head: &str, linked: bool) -> bool {
    let h = head.to_lowercase();
    let word = |w: &str| h.split(|c: char| !c.is_ascii_alphanumeric()).any(|x| x == w);
    word("board") && !(linked && h.contains("new board")) || !linked && (word("chairman") || h.contains("search completed"))
}

/// The club of the picture of a story, 0 none: the manager's own for its board's stories, else the first linked one.
pub(crate) unsafe fn story_club(headline: &[usize; 2]) -> usize {
    let linked = linked_club(headline);
    let text = if headline[0] == 0 { String::new() } else { core::slice::from_raw_parts(headline[0] as *const u8, c_string_len(headline[0])).iter().map(|&c| c as char).collect() };
    let manager = tel26_slot_manager();
    if !manager.is_null() && own_club_story(&text, linked != 0) {
        let club = manager.club_job().addr();
        if club != 0 {
            return club;
        }
    }
    linked
}

/// The first club a news text links to, 0 when there is none.
unsafe fn linked_club(text: &[usize; 2]) -> usize {
    let list = text[1];
    if list != 0 {
        list_rewind(list);
        loop {
            let e = exe::llist_get_next(list);
            if e == 0 {
                break;
            }
            let club = read_u32(e + TEXT_LINK_DATA) as usize;
            if read_u32(e + TEXT_LINK_KIND) == 0x7d5 && club != 0 {
                return club;
            }
        }
    }
    0
}

/// The text of the widget of a row or a head: `what`, the crest (of news of our own its writer's portrait), the date and the headline, no longer than a widget holds.
pub(crate) unsafe fn news_widget_text(what: &str, item: usize, date: usize, headline: &[usize; 2]) -> Vec<u8> {
    let bytes = |s: usize| if s == 0 { Vec::new() } else { core::slice::from_raw_parts(s as *const u8, c_string_len(s)).trim_ascii().to_vec() };
    let mut date = bytes(date);
    if what != "story:" {
        date = short_date(&date.iter().map(|&c| c as char).collect::<String>()).chars().map(|c| c as u32 as u8).collect();
    }
    let face = own_news::portrait_of(item);
    let picture = if face.is_empty() { bytes(match story_club(headline) { 0 => 0, club => club + club::SHORT_NAME }) } else { face };
    let picture = if picture.is_empty() { news_story::picture_of_links(headline) } else { picture };
    let mut out = [what.as_bytes().to_vec(), picture, date, bytes(headline[0])].join(&b'|');
    out.truncate(250);
    out.push(0);
    out
}

#[test]
fn headlines_get_their_kind() {
    for (head, wanted) in [
        ("Dunmere sign Kolvar", Kind::Signed), ("Brightwick get Tamsen", Kind::Signed), ("PSV get easy draw", Kind::Match),
        ("Dunmere bid for Kolvar", Kind::Transfer), ("Kolvar accepts warning", Kind::Warning), ("Brightwick manager sacked", Kind::Sacked),
        ("Fitz-Jim unhappy with role", Kind::MoodDown), ("Training facility upgraded", Kind::Club), ("Orsolo back in training", Kind::Injury),
        ("Kolvar fined two weeks' wages", Kind::Fine), ("Dunmere reach cup final", Kind::Match), ("Kalonji files his report on Bergraaf", Kind::Scout),
    ] {
        assert_eq!(kind(head), wanted, "{head}");
    }
    assert!(LABELS.iter().enumerate().all(|(i, l)| l.0 as usize == i));
}

#[test]
fn the_board_speaks_of_our_club() {
    assert!(own_club_story("Board delighted after NEC game", true) && own_club_story("Search completed", false));
    assert!(!own_club_story("New Board take control of RKC", true));
    assert!(!own_club_story("Chelsea chairman resigns", true) && !own_club_story("Kolvar back aboard", false));
}

#[test]
fn dates_get_short() {
    assert_eq!((short_date("Fri 17th Oct EVE").as_str(), short_date("31.12.28").as_str()), ("Fri 17 Oct", "31 Dec"));
}
