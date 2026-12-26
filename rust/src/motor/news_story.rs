use super::display_item as d;
use super::*;

// The open story of the inbox (option `NewsInbox`): the words that open something in blue, and under the text a card for a
// transfer, a record or a player's mood and a chip for each club, player, competition or award the story links to. All of
// it is widgets of the game's own (a network client gets them as any other): a line of the story is a picture widget whose
// text marks the blue words, a chip or a part of the card a button with the link's own command.

type Colour = [i32; 3];

const LINK: Colour = [0x7c, 0xc0, 0xff];
const TEXT: Colour = [0xf0, 0xf2, 0xf5];
const LIGHT: Colour = [0xd8, 0xdc, 0xe2];
const WHITE: Colour = [0xff, 0xff, 0xff];
const DIM: Colour = [0xa4, 0xaa, 0xb2];
const GOLD: Colour = [0xe0, 0xb8, 0x50];
const GREY: [u8; 3] = [0x8a, 0x90, 0x98];
const CHIP: [u8; 3] = [0x2a, 0x2e, 0x35];

/// The command of "Full scout report": its value is the club.
pub(crate) const SCOUT_CHIP: u16 = 0x5fc;

/// The heights in the 800 x 600 layout of the row of chips, of the card and of a row of a qualifiers story.
const CHIPS: i32 = 21;
const CARD: i32 = 26;
const TILE: i32 = 19;

/// Something a story links to: the command and the object of a click, the words of the story, the name in the database, the
/// name of its picture and where the words start in the body.
struct Link {
    kind: u32,
    object: usize,
    text: Vec<u8>,
    name: Vec<u8>,
    key: Vec<u8>,
    at: Option<usize>,
}

impl Link {
    fn club(&self) -> bool {
        matches!(self.kind, 0x7d5 | 0x7d6)
    }
    fn person(&self) -> bool {
        matches!(self.kind, 0x7d7..=0x7e0 | 0x7e7)
    }
}

unsafe fn string(at: usize) -> Vec<u8> {
    if at == 0 { Vec::new() } else { core::slice::from_raw_parts(at as *const u8, c_string_len(at)).to_vec() }
}

/// The name of an object of a link and of its picture; none for a link that is not shown (a fixture).
unsafe fn names(kind: u32, object: usize) -> Option<(Vec<u8>, Vec<u8>)> {
    if object == 0 {
        return None;
    }
    let name = || string(object + club::NAME); // (at 4 in a club, a competition, an award and a nation)
    Some(match kind {
        0x7d0 => (name(), name()),
        0x7d4 => (name(), Vec::new()),
        0x7d5 | 0x7d6 => (name(), crest_name(object)),
        0x7d7..=0x7e0 | 0x7e7 => {
            let nation = read_usize(object + 0x1a);
            (cmui::staff_name(object), if nation == 0 { Vec::new() } else { [b"flag:", &string(nation + club::NAME)[..]].concat() })
        }
        _ => return None,
    })
}

/// Where `name` stands in `said` from `from` on, not as a part of a longer word.
fn find_words(said: &[u8], name: &[u8], from: usize) -> Option<usize> {
    let letter = |c: Option<&u8>| c.is_some_and(|c| c.is_ascii_alphanumeric() || *c >= 0xc0);
    if name.is_empty() {
        return None;
    }
    (from..(said.len() + 1).saturating_sub(name.len()))
        .find(|&k| said[k..].starts_with(name) && !letter(k.checked_sub(1).and_then(|b| said.get(b))) && !letter(said.get(k + name.len())))
}

unsafe fn links_of(text: &[usize; 2]) -> Vec<Link> {
    let mut found = Vec::new();
    if text[1] == 0 {
        return found;
    }
    let said = string(text[0]);
    list_rewind(text[1]);
    loop {
        let e = exe::llist_get_next(text[1]);
        if e == 0 {
            return found;
        }
        let (kind, object, text) = (read_u32(e + TEXT_LINK_KIND) & 0xffff, read_u32(e + TEXT_LINK_DATA) as usize, string(e));
        if let Some((name, key)) = names(kind, object).filter(|_| !text.is_empty()) {
            found.push(Link { at: find_words(&said, &text, 0), kind, object, text, name, key });
        }
    }
}

/// The picture of a story without a club: the competition its headline links to, else the flag of the person.
pub(crate) unsafe fn picture_of_links(headline: &[usize; 2]) -> Vec<u8> {
    let links = links_of(headline);
    links.iter().find(|l| l.kind == 0x7d0).or(links.iter().find(|l| !l.key.is_empty())).map(|l| l.key.clone()).unwrap_or_default()
}

/// What the open story shows under its text.
pub(crate) struct Story {
    head: Vec<u8>,
    said: Vec<u8>,
    links: Vec<Link>,
    /// The club of the picture of the head, 0 none.
    club: usize,
    /// A "... qualifiers decided" story, drawn by `draw_blocks` instead of as text.
    pub(crate) blocks: bool,
}

/// Reads the story of a news item. `text` is a Text to work with, empty afterwards.
pub(crate) unsafe fn read_story(item: usize, manager: usize, text: &mut [usize; 2]) -> Story {
    news_text_clear(text);
    news_write_text(item, manager, text, 0, 0);
    let (head, club, of_head) = (string(text[0]).trim_ascii().to_vec(), if own_news::is_own(item) { 0 } else { story_club(text) }, links_of(text));
    news_text_clear(text);
    news_write_text(item, manager, text, 1, 0);
    let (said, mut links) = (string(text[0]), links_of(text));
    // (the game hangs links on a story that its words never name: a random manager, nation 0)
    if !own_news::is_own(item) {
        links.retain(|l| l.at.is_some());
    }
    news_text_clear(text);
    // in the order of the text, each object and each name once; those of the headline alone at the end
    links.sort_by_key(|l| l.at.unwrap_or(usize::MAX));
    links.extend(of_head.into_iter().filter(|l| l.at.is_some()).map(|l| Link { at: None, ..l }));
    let mut once: Vec<Link> = Vec::new();
    for l in links {
        if !l.name.is_empty() && !once.iter().any(|o| o.object == l.object || o.name == l.name) {
            once.push(l);
        }
    }
    Story { blocks: head.ends_with(b"qualifiers decided"), head, said, links: once, club }
}

/// Pixels to the layout's units, across.
unsafe fn across(px: i32) -> i32 {
    let wide = read_i32(SCREEN_WIDTH);
    (px * 800 + wide - 1) / wide
}

/// Units of the layout's height to pixels.
unsafe fn tall(units: i32) -> i32 {
    units * read_i32(SCREEN_HEIGHT) / 600
}

/// The font of the chips: a size less on the small screen.
unsafe fn chip_font() -> usize {
    if read_i32(SCREEN_WIDTH) >= 1280 { 2 } else { 1 }
}

/// A picture widget of this file, a button when it opens a link; a club without a crest gets the colours of its shield.
unsafe fn put([x1, y1, x2, y2]: [i32; 4], mut text: Vec<u8>, link: Option<(u32, usize)>, club: usize) {
    text.truncate(250);
    text.push(0);
    let (x1, y1, x2, y2) = (x1 as u32, y1 as u32, x2 as u32, y2 as u32);
    match link {
        Some((kind, object)) => tel26_add_button([x1, y1, x2, y2, PICTURE, 0, 1, 2, 0, text.as_ptr() as u32, kind, object as u32]),
        None => tel28_text_item([x1, y1, x2, y2, PICTURE, 0, 1, 2, 0, text.as_ptr() as u32, 1]),
    };
    if club != 0 {
        let display = current_human_display();
        let item = display_item_at(display, read_i16(display + display_list::ITEM_COUNT) - 1);
        write_i32(item + d::MAX_LENGTH, colours_of_club(club) as i16 as i32);
    }
}

impl Story {
    fn kind(&self) -> Kind {
        match kind(&self.head.iter().map(|&c| c as char).collect::<String>()) {
            Kind::Signed => Kind::Transfer,
            k => k,
        }
    }

    /// Whether the story says `word` right before a link, or "'s" right after it.
    fn before(&self, l: &Link, word: &[u8]) -> bool {
        l.at.is_some_and(|k| self.said[..k].trim_ascii_end().to_ascii_lowercase().rsplit(|&c| c == b' ' || c == b'\n').next() == Some(word))
    }
    fn owner(&self, l: &Link) -> bool {
        l.at.is_some_and(|k| self.said[k + l.text.len()..].starts_with(b"'s"))
    }

    /// A transfer: the club he leaves ("X's", "from X"), the one he goes to ("to X", else the one that does not sell) and he.
    fn transfer(&self) -> (Option<&Link>, Option<&Link>, Option<&Link>) {
        let clubs = || self.links.iter().filter(|l| l.club());
        // ("X have accepted an offer from Y": Y is the one that buys)
        let offer = clubs().find(|l| l.at.is_some_and(|k| self.said[..k].trim_ascii_end().to_ascii_lowercase().ends_with(b" offer from")));
        if let Some(buyer) = offer {
            return (clubs().find(|l| l.object != buyer.object), Some(buyer), self.links.iter().find(|l| l.person()));
        }
        let seller = clubs().find(|l| self.owner(l) || self.before(l, b"from"));
        let other = |l: &&Link| seller.is_none_or(|s| s.object != l.object);
        let buyer = clubs().filter(other).find(|l| self.before(l, b"to")).or_else(|| clubs().find(other));
        (seller, buyer, self.links.iter().find(|l| l.person()))
    }

    /// The links on the card; empty when the story has none.
    fn on_card(&self) -> Vec<usize> {
        match self.kind() {
            Kind::Transfer => match self.transfer() {
                (seller, Some(buyer), player) => seller.into_iter().chain([buyer]).chain(player).map(|l| l.object).collect(),
                _ => Vec::new(),
            },
            Kind::Record => self.links.iter().filter(|l| l.club()).take(2).map(|l| l.object).collect(),
            Kind::MoodUp | Kind::MoodDown => self.links.iter().find(|l| l.person()).map(|l| l.object).into_iter().collect(),
            _ => Vec::new(),
        }
    }

    /// The club a scout has just reported on.
    unsafe fn scouted(&self) -> Option<usize> {
        self.head.strip_suffix(b" scouting completed").filter(|_| on(Opt::ScoutReport)).and_then(|name| club_of_name(name.trim_ascii()))
    }

    /// The subject of `news_facts`: the first player and the first club the story links to (0 none).
    pub(crate) unsafe fn subject(&self) -> (usize, usize) {
        let player = self.links.iter().find(|l| l.person() && !Staff(l.object).player().is_null());
        (player.map_or(0, |l| l.object), self.links.iter().find(|l| l.club()).map_or(0, |l| l.object))
    }

    /// Whether no link shows the club of the head.
    fn head_club(&self) -> bool {
        self.club != 0 && !self.links.iter().any(|l| l.object == self.club)
    }

    /// The height the card and the chips take off the bottom of the story.
    pub(crate) unsafe fn foot(&self) -> i32 {
        if self.blocks {
            return 0;
        }
        let card = self.on_card();
        let chips = self.scouted().is_some() || self.head_club() || self.links.iter().any(|l| !card.contains(&l.object));
        match (!card.is_empty()) as i32 * (CARD + 3) + chips as i32 * (CHIPS + 3) {
            0 => 0,
            high => high + 5,
        }
    }

    /// The card and the chips between `left` and `right`, the last row ending at `bottom`.
    pub(crate) unsafe fn draw_foot(&self, left: i32, right: i32, bottom: i32) {
        let (card, font) = (self.on_card(), chip_font());
        let mut y = bottom - self.foot() + 2;
        if !card.is_empty() {
            self.draw_card([left, y, right, y + CARD]);
            y += CARD + 3;
        }
        let (mut x, size) = (left, tall(CHIPS) - 10);
        let mut chip = |key: &[u8], name: &[u8], link: (u32, usize), club: usize| {
            let end = x + across(8 + size + 8 + text_width(font, name) + 26);
            let fits = end <= right;
            if fits {
                put([x, y, end, y + CHIPS], [b"story.chip:", key, b"|", name].concat(), Some(link), club);
                x = end + 3;
            }
            fits
        };
        if let Some(club) = self.scouted() {
            chip(&crest_name(club), b"Full scout report", (SCOUT_CHIP as u32, club), club);
        }
        if self.head_club() {
            chip(&crest_name(self.club), &string(self.club + club::SHORT_NAME), (0x7d5, self.club), self.club);
        }
        for l in self.links.iter().filter(|l| !card.contains(&l.object)) {
            if !chip(&l.key, &l.text, (l.kind, l.object), if l.club() { l.object } else { 0 }) {
                break;
            }
        }
    }

    /// The card: what the story is about, each part opening its link.
    unsafe fn draw_card(&self, [left, y1, right, y2]: [i32; 4]) {
        let kind = self.kind();
        let (font, size) = (chip_font(), tall(CARD) - 12);
        put([left, y1, right, y2], format!("story.card:{}|", kind as usize).into_bytes(), None, 0);
        let mut x = left + 5;
        let part = |x: &mut i32, style: &str, l: &Link, size: i32| {
            let end = (*x + across(size + 8 + text_width(font, &l.text) + 10)).min(right);
            if end > *x {
                put([*x, y1 + 1, end, y2 - 1], [b"story.", style.as_bytes(), b":", &l.key[..], b"|", &l.text[..]].concat(), Some((l.kind, l.object)), if l.club() { l.object } else { 0 });
            }
            *x = end + 3;
        };
        match kind {
            Kind::Transfer => {
                let (seller, buyer, player) = self.transfer();
                if let Some(l) = seller {
                    part(&mut x, "part", l, size);
                    let end = x + across(34);
                    put([x, y1, end, y2], b"story.arrow:|".to_vec(), None, 0);
                    x = end + 3;
                }
                if let Some(l) = buyer {
                    part(&mut x, "part", l, size);
                }
                if let Some(l) = player {
                    part(&mut x, "man", l, size / 2);
                }
                // (a sign of money, which the game has at more than one place in its fonts, and a number)
                if let Some(f) = self.said.split(|c| b" \n".contains(c)).find(|w| w.len() > 1 && w[0] >= 0x80 && w[1].is_ascii_digit()) {
                    let f = f.strip_suffix(b".").or(f.strip_suffix(b",")).unwrap_or(f);
                    let start = right - 4 - across(text_width(4, f) + 4);
                    if start > x {
                        put([start, y1, right - 3, y2], [b"story.fee:|", f].concat(), None, 0);
                    }
                }
            }
            Kind::Record => {
                // the number large, the clubs by it
                let number = |t: &&[u8]| t.iter().filter(|c| c.is_ascii_digit()).count() >= 3 && t.iter().all(|c| c.is_ascii_digit() || b",.".contains(c));
                if let Some(n) = self.said.split(|c| b" \n".contains(c)).find(number) {
                    let n = n.strip_suffix(b".").unwrap_or(n);
                    let end = x + across(text_width(4, n) + 6);
                    put([x, y1, end, y2], [b"story.fee:|", n].concat(), None, 0);
                    x = end + 6;
                }
                for l in self.links.iter().filter(|l| l.club()).take(2) {
                    part(&mut x, "part", l, size);
                }
            }
            _ => {
                // the player, up or down, and the word for it: the headline less his name
                let end = x + across(size);
                put([x, y1, end, y2], format!("story.mood:{}|", kind as usize).into_bytes(), None, 0);
                x = end + 3;
                if let Some(l) = self.links.iter().find(|l| l.person()) {
                    part(&mut x, "man", l, size / 2);
                    let mood: Vec<&[u8]> = self.head.split(|&c| c == b' ').filter(|w| !l.name.split(|&c| c == b' ').any(|n| n == *w)).collect();
                    if x < right {
                        put([x, y1, right, y2], [format!("story.word:{}|", kind as usize).as_bytes(), &mood.join(&b' ')].concat(), None, 0);
                    }
                }
            }
        }
    }

    /// A qualifiers story: its first paragraph, then a row a competition ("Champions League: Arsenal, Man City."), its name
    /// at the left and a tile a club at the right, with the place in its league; our own club in gold.
    pub(crate) unsafe fn draw_blocks(&self, left: i32, right: i32, mut y: i32, bottom: i32) {
        let font = chip_font();
        let split = self.said.windows(2).position(|w| w == b"\n\n").unwrap_or(self.said.len());
        let (intro, list) = self.said.split_at(split);
        let line_high = exe::font_get_height(3);
        let (mut line, mut lines): (Vec<u8>, Vec<Vec<u8>>) = (Vec::new(), Vec::new());
        for w in intro.split(|c| b" \n".contains(c)).filter(|w| !w.is_empty()) {
            if !line.is_empty() && across(text_width(3, &[&line[..], b" ", w].concat())) > right - left {
                lines.push(core::mem::take(&mut line));
            }
            if !line.is_empty() {
                line.push(b' ');
            }
            line.extend(w);
        }
        lines.push(line);
        for l in lines {
            put([left, y, right, y + line_high], [b"story.line:3|", &l[..]].concat(), None, 0);
            y += line_high;
        }
        y += 6;
        let manager = tel26_slot_manager();
        let own = if manager.is_null() { 0 } else { manager.club_job().addr() };
        let list: Vec<u8> = list.iter().map(|&c| if c == b'\n' { b' ' } else { c }).collect();
        let link_of = |name: &[u8]| self.links.iter().find(|l| l.text == name || l.name == name);
        let tiles = left + (right - left) / 3;
        let size = tall(TILE) - 10;
        for part in list.split(|&c| c == b'.').map(|p| p.trim_ascii()).filter(|p| !p.is_empty()) {
            let Some(colon) = part.iter().position(|&c| c == b':') else { continue };
            if y + TILE > bottom {
                break;
            }
            let (comp, clubs) = (part[..colon].trim_ascii(), &part[colon + 1..]);
            let l = link_of(comp);
            put([left, y, tiles - 3, y + TILE], [b"story.part:".as_slice(), l.map_or(comp, |l| &l.key), b"|", comp].concat(), l.map(|l| (l.kind, l.object)), 0);
            let mut x = tiles;
            for name in clubs.split(|&c| c == b',').map(|n| n.trim_ascii()).filter(|n| !n.is_empty()) {
                let l = link_of(name).filter(|l| l.club());
                let place = l.and_then(|l| finishing_place(l.object)).map(ordinal).unwrap_or_default();
                let wide = across(8 + size + 8 + text_width(font, name) + 12 + if place.is_empty() { 0 } else { 10 + text_width(font, place.as_bytes()) });
                if x + wide > right && x > tiles {
                    (x, y) = (tiles, y + TILE + 2);
                }
                if y + TILE > bottom {
                    break;
                }
                let style: &[u8] = if l.is_some_and(|l| l.object == own) { b"story.own:" } else { b"story.tile:" };
                put([x, y, x + wide, y + TILE], [style, l.map_or(name, |l| &l.key), b"|", name, b"|", place.as_bytes()].concat(), l.map(|l| (l.kind, l.object)), l.map_or(0, |l| l.object));
                x += wide + 3;
            }
            y += TILE + 5;
        }
    }
}

/// Where a club ended: last season's place before the new season's first match.
unsafe fn finishing_place(club: usize) -> Option<i32> {
    let last = read_u8(club + 0x5f) as i8 as i32;
    if last > 0 && challenge::league_row(club).is_some_and(|(row, _)| row[0] == 0) {
        return Some(last);
    }
    match_card::league_place(club).map(|p| p.0)
}

/// The name of a club's crest: the long name when the pack has it.
unsafe fn crest_name(c: usize) -> Vec<u8> {
    let name = string(c + club::NAME);
    if crest_known(&name) { name } else { string(c + club::SHORT_NAME) }
}

/// Puts the marks of the blue words in the lines of a story, `\x02` before and `\x03` after; names over two lines too.
fn mark_lines(lines: &[Vec<u8>], names: &[Vec<u8>]) -> Vec<Vec<u8>> {
    let whole = lines.concat();
    let mut blue = vec![false; whole.len()];
    for name in names {
        let mut from = 0;
        while let Some(k) = find_words(&whole, name, from) {
            blue[k..k + name.len()].fill(true);
            from = k + name.len();
        }
    }
    let mut at = 0;
    lines.iter().map(|line| {
        let (mut out, mut inside) = (Vec::new(), false);
        for &c in line {
            if blue[at] != inside {
                inside = !inside;
                out.push(if inside { 2 } else { 3 });
            }
            out.push(c);
            at += 1;
        }
        out
    }).collect()
}

/// Turns the lines of text the game has just added (the widgets from `from` on) into lines with their links in blue.
pub(crate) unsafe fn colour_lines(from: i16, text: &[usize; 2]) {
    let display = current_human_display();
    let items: Vec<usize> = (from..read_i16(display + display_list::ITEM_COUNT)).map(|k| display_item_at(display, k)).filter(|&i| read_u8(i + d::TEXT) != 0).collect();
    let lines: Vec<Vec<u8>> = items.iter().map(|&i| string(i + d::TEXT)).collect();
    let names: Vec<Vec<u8>> = links_of(text).into_iter().map(|l| l.text).collect();
    for (&item, line) in items.iter().zip(mark_lines(&lines, &names)) {
        let said = [b"story.line:3|", &line[..], b"\0"].concat();
        if said.len() <= 250 {
            copy_c_string(item + d::TEXT, said.as_ptr() as usize);
            write_u32(item + d::STYLE, PICTURE);
        }
    }
}

/// Draws a widget of this file; false for another one.
pub(crate) unsafe fn story_picture(item: usize, text: &[u8], [x1, y1, x2, y2]: [i32; 4]) -> bool {
    let Some(rest) = text.strip_prefix(b"story.") else { return false };
    let Some(colon) = rest.iter().position(|&c| c == b':') else { return false };
    let (what, rest) = (&rest[..colon], &rest[colon + 1..]);
    if what == b"line" {
        let (mut x, mut blue) = (x1, false);
        for run in rest.splitn(2, |&c| c == b'|').nth(1).unwrap_or_default().split(|&c| c == 2 || c == 3) {
            text_line([x, y1, x + text_width(3, run) + 8, y2], 3, if blue { LINK } else { TEXT }, run);
            x += text_width(3, &[run, b"|"].concat()) - text_width(3, b"|"); // (a space at the end counts too)
            blue = !blue;
        }
        return true;
    }
    let mut parts = rest.splitn(3, |&c| c == b'|');
    let (key, name, place) = (parts.next().unwrap_or_default(), parts.next().unwrap_or_default(), parts.next().unwrap_or_default());
    let label = || LABELS[core::str::from_utf8(key).ok().and_then(|k| k.parse().ok()).unwrap_or(LABELS.len() - 1).min(LABELS.len() - 1)];
    let (font, high, middle) = (chip_font(), y2 - y1 + 1, (y1 + y2) / 2);
    let crest = |x: i32, size: i32| {
        if !crest_or_shield(item, key, x, middle - size / 2, size) {
            canvas::dot(x + size / 2, middle, size / 3, GREY);
        }
    };
    match what {
        b"chip" | b"tile" | b"own" => {
            canvas::rounded(x1, y1 + 1, x2 + 1, y2, CHIP, high / 5);
            let size = high - 10;
            crest(x1 + 8, size);
            text_line([x1 + 16 + size, y1, x2, y2], font, if what == b"own" { GOLD } else { LIGHT }, name);
            let end: &[u8] = if what == b"chip" { b">" } else { place };
            text_line([x2 - 10 - text_width(font, end), y1, x2 + 4, y2], font, DIM, end);
        }
        b"part" | b"man" => {
            let size = if what == b"man" { (high - 8) / 2 } else { high - 10 };
            if !key.is_empty() {
                crest(x1, size);
            }
            text_line([x1 + if key.is_empty() { 0 } else { size + 8 }, y1, x2 + 4, y2], font, if what == b"man" { WHITE } else { LIGHT }, name);
        }
        b"card" => paint([x1, y1, x2, y2], |x, _| (if x < x1 + 4 { label().2 } else { CHIP.map(i32::from) }, 1.0)),
        b"arrow" => {
            let to = x2 - 4;
            canvas::fill(x1 + 2, middle - 1, to - 2, middle, GREY);
            for side in [-6, 6] {
                canvas::seg((to - 6) as f32, (middle + side) as f32, to as f32, middle as f32, 2.0, GREY);
            }
        }
        b"fee" => text_line([x1, y1, x2 + 6, y2], 4, GOLD, name),
        b"mood" => {
            let side = (high * 6 / 10).min(x2 - x1);
            icon(label().0, x1 + (x2 - x1 - side) / 2, middle - side / 2, side);
        }
        b"word" => text_line([x1, y1, x2, y2], 3, label().2, name),
        _ => return false,
    }
    true
}

#[test]
fn links_are_marked_in_the_lines() {
    let lines = [b"Dunmere have signed Zeno Van ".to_vec(), b"den Kolvar; Dunmerers cheer.".to_vec()];
    let marked = mark_lines(&lines, &[b"Dunmere".to_vec(), b"Zeno Van den Kolvar".to_vec()]);
    assert_eq!(marked, [b"\x02Dunmere\x03 have signed \x02Zeno Van ".to_vec(), b"\x02den Kolvar\x03; Dunmerers cheer.".to_vec()]);
    assert_eq!((find_words(b"at Ajax", b"Ajax", 0), find_words(b"Ajaxied", b"Ajax", 0), find_words(b"", b"Ajax", 0)), (Some(3), None, None));
}

#[test]
fn a_transfer_has_two_sides() {
    let said = b"Brightwick have signed Kolvar from Dunmere for \xa32M.".to_vec();
    let link = |text: &[u8], kind, object| Link { kind, object, text: text.to_vec(), name: text.to_vec(), key: Vec::new(), at: find_words(&said, text, 0) };
    let links = vec![link(b"Brightwick", 0x7d5, 1), link(b"Kolvar", 0x7d7, 2), link(b"Dunmere", 0x7d5, 3)];
    let s = Story { head: b"Brightwick sign Kolvar".to_vec(), said: said.clone(), links, club: 0, blocks: false };
    assert_eq!(s.on_card(), [3, 1, 2]);
}
