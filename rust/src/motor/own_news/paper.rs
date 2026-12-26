// The Terrace Times: Pete Cheesecorner's whole column as a page of a newspaper, with the league table, the golden boot and
// the cup results beside it; its clubs and players are links. A stored story has the column, then after
// `cheesecorner::SPLIT` lines: H headline, S short story, M league and month, K the reader's club, T a table row (club
// index, name, P W D L F A Pts), G a scorer (goals, name, staff id, club, club index), C a cup result (home index, home,
// goals, goals, away index, away, cup).
use super::*;

/// A name in its column: whole when it fits; a person's first name as an initial ("C. Kostoglou");
/// else cut, a stop at the cut.
unsafe fn fitted(font: u32, s: &[u8], width: i32, person: bool) -> Vec<u8> {
    if text_width(font, s) <= width {
        return s.to_vec();
    }
    if let Some(sp) = s.iter().position(|&c| c == b' ').filter(|_| person) {
        let short = [&s[..1], b". ", &s[sp + 1..]].concat();
        if text_width(font, &short) <= width {
            return short;
        }
    }
    let mut t = clip_text(font, s, width - text_width(font, b"."));
    while t.last() == Some(&b' ') {
        t.pop();
    }
    t.push(b'.');
    t
}

#[derive(Default)]
struct Paper {
    column: String,
    head: String,
    short: String,
    league: String,
    month: String,
    date: String,
    own: i32,
    table: Vec<(i32, String, [i32; 7])>,
    boot: Vec<(i32, String, i32, String, i32)>,
    cups: Vec<(i32, String, i32, i32, i32, String, String)>,
}

const CREAM: [u8; 3] = [0xf5, 0xf0, 0xe2];
const INK: [u8; 3] = [0x1a, 0x1a, 0x1a];
const GREY: [u8; 3] = [0x5e, 0x5a, 0x52];
const RED: [u8; 3] = [0xc4, 0x12, 0x2b];
const LINK: [u8; 3] = [0x8a, 0x10, 0x20];
const OWN: [u8; 3] = [0xf6, 0xdf, 0x8a];
const WHITE: [u8; 3] = [0xff, 0xff, 0xff];

fn parse(stored: &str) -> Paper {
    let (column, data) = stored.split_once(cheesecorner::SPLIT).unwrap_or((stored, ""));
    let mut p = Paper { column: column.to_string(), own: -1, ..Default::default() };
    let num = |s: Option<&&str>| s.and_then(|x| x.parse::<i32>().ok()).unwrap_or(0);
    for l in data.lines() {
        let v: Vec<&str> = l.split('\t').collect();
        match v[0] {
            "H" => p.head = v.get(1).unwrap_or(&"").to_string(),
            "S" => p.short = v.get(1).unwrap_or(&"").to_string(),
            "M" => (p.league, p.month) = (v.get(1).unwrap_or(&"").to_string(), v.get(2).unwrap_or(&"").to_string()),
            "D" => p.date = v.get(1).unwrap_or(&"").to_string(),
            "K" => p.own = num(v.get(1)),
            "T" if v.len() >= 10 => p.table.push((num(v.get(1)), v[2].to_string(), core::array::from_fn(|k| num(v.get(3 + k))))),
            "G" if v.len() >= 6 => p.boot.push((num(v.get(1)), v[2].to_string(), num(v.get(3)), v[4].to_string(), num(v.get(5)))),
            "C" if v.len() >= 8 => p.cups.push((num(v.get(1)), v[2].to_string(), num(v.get(3)), num(v.get(4)), num(v.get(5)), v[6].to_string(), v[7].to_string())),
            _ => {}
        }
    }
    if p.head.is_empty() {
        p.head = "THE MONTH IN REVIEW".into();
    }
    p
}

/// A line cut into runs: plain text and the names that link (longest first, whole words only).
fn runs(line: &[u8], names: &[(Vec<u8>, Link)]) -> Vec<(Vec<u8>, Option<Link>)> {
    let mut mark: Vec<Option<Link>> = vec![None; line.len()];
    let word = |b: u8| b.is_ascii_alphanumeric() || b >= 0xc0;
    for (name, link) in names {
        if name.is_empty() {
            continue;
        }
        let mut i = 0;
        while i + name.len() <= line.len() {
            let fits = &line[i..i + name.len()] == name.as_slice()
                && (i == 0 || !word(line[i - 1]))
                && line.get(i + name.len()).is_none_or(|&b| !word(b))
                && mark[i..i + name.len()].iter().all(|m| m.is_none());
            if fits {
                mark[i..i + name.len()].iter_mut().for_each(|m| *m = Some(link.clone()));
                i += name.len();
            } else {
                i += 1;
            }
        }
    }
    let mut out: Vec<(Vec<u8>, Option<Link>)> = Vec::new();
    for (b, m) in line.iter().zip(mark) {
        match out.last_mut() {
            Some(last) if last.1 == m => last.0.push(*b),
            _ => out.push((vec![*b], m)),
        }
    }
    out
}

/// The tallest font of at most `h` pixels.
unsafe fn font_for(h: i32) -> u32 {
    (1..=7u32).filter(|&n| exe::font_get_height(n as i32) <= h).max_by_key(|&n| exe::font_get_height(n as i32)).unwrap_or(1)
}

/// A line's height: the larger fonts draw taller than they measure.
unsafe fn tall(f: u32) -> i32 {
    let h = exe::font_get_height(f as i32);
    if super::super::display_coords_scaled() { h * 13 / 10 } else { h }
}

/// A line with its links in red, each noted.
unsafe fn linked_line(x: i32, y: i32, f: u32, colour: [u8; 3], line: &[u8], names: &[(Vec<u8>, Link)]) {
    // (each run from the width of the whole line before it, a mark after: the game's width leaves out trailing spaces)
    let adv = |s: &[u8]| text_width(f, &[s, b"|"].concat()) - text_width(f, b"|");
    let mut done: Vec<u8> = Vec::new();
    for (t, link) in runs(line, names) {
        let left = x + adv(&done);
        done.extend_from_slice(&t);
        text_at(left, y, y + tall(f) + 2, f, if link.is_some() { LINK } else { colour }, &t, 0);
        if let Some(l) = link {
            hit((left, y, x + adv(&done), y + tall(f) + 2), l);
        }
    }
}

/// Text twice, one pixel apart: the paper's bold.
unsafe fn bold(x: i32, y: i32, f: u32, c: [u8; 3], s: &[u8], align: i32) {
    text_at(x, y, y + tall(f) + 2, f, c, s, align);
    text_at(x + 1, y, y + tall(f) + 2, f, c, s, align);
}

/// Draws the paper of a stored story in `r`.
pub(super) unsafe fn draw(text: &str, r: Rect) {
    let p = &parse(text);
    let (left, sw, sh, end) = (r.0, r.2 + 1, r.3 - r.1, r.3);
    fill(r.0, r.1, r.2, r.3, CREAM);
    let m = (sw - left) / 40;
    let (x0, x1) = (left + m, sw - 1 - m);
    let (big, mid, small) = (font_for(sh / 18), font_for(sh / 38), font_for(sh / 52));
    // the masthead: a red top, the name,
    let band = tall(big) + sh / 40;
    let mut y = r.1 + m / 2;
    fill(x0, y, x1, y + band, RED);
    bold((x0 + x1) / 2, y + (band - tall(big)) / 2, big, WHITE, b"THE TERRACE TIMES", 1);
    text_at(x0 + m / 2, y + (band - tall(small)) / 2, y + (band + tall(small)) / 2 + 2, small, WHITE, b"Football. Opinions. Pies.", 0);
    // CLOSE in a white frame at the right of the masthead
    let cw = text_width(mid, b"CLOSE") + m;
    let close = (x1 - cw - m / 2, y + band / 4, x1 - m / 2, y + band * 3 / 4);
    fill(close.0, close.1, close.2, close.3, WHITE);
    fill(close.0 + 2, close.1 + 2, close.2 - 2, close.3 - 2, RED);
    bold((close.0 + close.2) / 2, (close.1 + close.3 - tall(mid)) / 2, mid, WHITE, b"CLOSE", 1);
    hit(close, Link::Close);
    y += band + 4;
    // the dateline between two rules
    text_at(x0, y, y + tall(small) + 2, small, GREY, &to_latin1(&format!("{} issue", p.month)), 0);
    text_at((x0 + x1) / 2, y, y + tall(small) + 2, small, GREY, &to_latin1(&format!("{} edition  -  {}", p.league, p.date)), 1);
    text_at(x1, y, y + tall(small) + 2, small, GREY, b"Price 80p", 2);
    y += tall(small) + 4;
    fill(x0, y, x1, y + 2, INK);
    fill(x0, y + 4, x1, y + 5, INK);
    y += 5 + m / 3;
    // two areas: the column (left) and the sidebar
    let side = (x1 - x0) * 30 / 100;
    let (lx0, lx1, sx0) = (x0, x1 - side - m, x1 - side);
    fill(lx1 + m / 2, y, lx1 + m / 2 + 1, end - m, GREY);
    // the headline and the standfirst
    let mut ly = y;
    for l in wrap(big, &p.head, lx1 - lx0) {
        bold(lx0, ly, big, INK, &l, 0);
        ly += tall(big) + 2;
    }
    ly += 4;
    let mut names: Vec<(Vec<u8>, Link)> = Vec::new();
    for (_, who, sid, _, _) in &p.boot {
        names.push((to_latin1(who), Link::Person(*sid)));
    }
    for (i, n, _) in &p.table {
        names.push((to_latin1(n), Link::Club(*i)));
    }
    for (hi, h, _, _, ai, a, _) in &p.cups {
        names.push((to_latin1(h), Link::Club(*hi)));
        names.push((to_latin1(a), Link::Club(*ai)));
    }
    names.sort_by_key(|n| std::cmp::Reverse(n.0.len()));
    for l in wrap(mid, &p.short, lx1 - lx0) {
        linked_line(lx0, ly, mid, GREY, &l, &names);
        ly += tall(mid) + 2;
    }
    ly += m / 3;
    fill(lx0, ly, lx1, ly + 1, GREY);
    ly += m / 3;
    // his photo, big, with the byline and a pull quote beside it
    let ps = 64;
    fill(lx0, ly, lx0 + ps + 6, ly + ps + 6, INK);
    cheesecorner::photo(lx0 + 3, ly + 3, ps);
    let bx = lx0 + ps + 6 + m / 2;
    let mut by = ly;
    bold(bx, by, mid, RED, b"PETE CHEESECORNER", 0);
    by += tall(mid) + 2;
    text_at(bx, by, by + tall(small) + 2, small, GREY, b"Chief football writer. Has seen it all, twice.", 0);
    by += tall(small) + m / 2;
    let paragraphs: Vec<&str> = p.column.split('\n').filter(|l| !l.trim().is_empty()).collect();
    let quote = paragraphs.get(1).map(|q| q.split_inclusive(". ").next().unwrap_or(q).trim()).unwrap_or("");
    if !quote.is_empty() && !quote.starts_with('-') {
        fill(bx, by, bx + m, by + 3, RED);
        by += 8;
        let fit = 3; // (beside a 64 px photo: up to three lines, the column starts under the lower)
        for l in wrap(mid, &format!("\"{}\"", quote.trim_end_matches('.')), lx1 - bx).iter().take(fit) {
            bold(bx, by, mid, INK, l, 0);
            by += tall(mid) + 2;
        }
    }
    let top = (ly + ps + 6).max(by) + m / 2;
    // the column in two rows of text, in the largest font that fits
    let gap = m;
    let colw = (lx1 - lx0 - gap) / 2;
    let room = end - m - top;
    let fonts = [font_for(sh / 44), font_for(sh / 50), font_for(sh / 58), font_for(sh / 70)];
    let layout = |f: u32| -> Vec<Option<Vec<u8>>> {
        let mut out = Vec::new();
        for para in &paragraphs {
            out.extend(wrap(f, para, colw).into_iter().map(Some));
            out.push(None);
        }
        out.pop();
        out
    };
    let line_h = |f: u32, l: &Option<Vec<u8>>| if l.is_some() { tall(f) + 2 } else { (tall(f) + 2) / 2 };
    let height = |f: u32, lines: &[Option<Vec<u8>>]| lines.iter().map(|l| line_h(f, l)).sum::<i32>();
    let (f, lines) = fonts.iter().map(|&f| (f, layout(f))).find(|(f, l)| height(*f, l) <= 2 * room - 2 * (tall(*f) + 2)).unwrap_or_else(|| (fonts[3], layout(fonts[3])));
    let (mut cx, mut cy) = (lx0, top);
    let half = height(f, &lines) / 2;
    let mut second = false;
    for l in &lines {
        let h = line_h(f, l);
        if !second && ((cy - top >= half && l.is_none()) || cy + h > end - m) {
            (second, cx, cy) = (true, lx0 + colw + gap, top);
            if l.is_none() {
                continue;
            }
        }
        if second && cy + h > end - m {
            text_at(cx, cy, cy + tall(small) + 2, small, GREY, b"Continued on page 94", 0);
            break;
        }
        if let Some(t) = l {
            linked_line(cx, cy, f, INK, t, &names);
        }
        cy += h;
    }
    // the sidebar: table, golden boot, cups
    let mut sy = y;
    let section = |sy: &mut i32, title: &str| {
        fill(sx0, *sy, x1, *sy + tall(mid) + 6, INK);
        bold(sx0 + 6, *sy + 3, mid, WHITE, &to_latin1(title), 0);
        *sy += tall(mid) + 8;
    };
    let rh = tall(small) + 2;
    let col = |pct: i32| sx0 + (x1 - sx0) * pct / 100;
    section(&mut sy, "THE TABLE");
    // (70 %: at 55 a 24-club league lost four rows with half the column empty)
    let room_rows = ((end - m - sy) * 70 / 100 / rh - 1).max(6) as usize;
    let shown: Vec<usize> = if p.table.len() <= room_rows {
        (0..p.table.len()).collect()
    } else {
        // the top, then the reader's club and the bottom three
        let own = p.table.iter().position(|r| r.0 == p.own);
        let mut v: Vec<usize> = (0..room_rows.saturating_sub(4)).collect();
        v.extend(own);
        v.extend(p.table.len() - 3..p.table.len());
        v.sort();
        v.dedup();
        v
    };
    for (x, t, a) in [(col(11), "Club", 0), (col(70), "P", 2), (col(84), "GD", 2), (col(98), "Pts", 2)] {
        text_at(x, sy, sy + rh, small, GREY, &to_latin1(t), a);
    }
    sy += rh;
    let mut last: Option<usize> = None;
    for &i in &shown {
        let (idx, name, v) = &p.table[i];
        if last.is_some_and(|l| i > l + 1) {
            fill(sx0, sy, x1, sy + 1, GREY);
        }
        last = Some(i);
        if *idx == p.own {
            fill(sx0, sy, x1, sy + rh, OWN);
        }
        text_at(col(8), sy, sy + rh, small, INK, (i + 1).to_string().as_bytes(), 2);
        let name = fitted(small, &to_latin1(name), col(59) - col(11), false);
        linked_line(col(11), sy, small, INK, &name, &[(name.clone(), Link::Club(*idx))]);
        text_at(col(70), sy, sy + rh, small, INK, v[0].to_string().as_bytes(), 2);
        text_at(col(84), sy, sy + rh, small, INK, (v[4] - v[5]).to_string().as_bytes(), 2);
        bold(col(98), sy, small, INK, v[6].to_string().as_bytes(), 2);
        sy += rh;
    }
    sy += m / 2;
    if !p.boot.is_empty() && sy + 3 * rh < end - m {
        section(&mut sy, "GOLDEN BOOT");
        for (goals, who, sid, club, cidx) in &p.boot {
            if sy + rh > end - m {
                break;
            }
            let who = fitted(small, &to_latin1(who), col(58) - col(2), true);
            let club = fitted(small, &to_latin1(club), col(90) - col(60), false);
            linked_line(col(2), sy, small, INK, &who, &[(who.clone(), Link::Person(*sid))]);
            linked_line(col(60), sy, small, GREY, &club, &[(club.clone(), Link::Club(*cidx))]);
            bold(col(98), sy, small, INK, goals.to_string().as_bytes(), 2);
            sy += rh;
        }
        sy += m / 2;
    }
    if !p.cups.is_empty() && sy + 3 * rh < end - m {
        section(&mut sy, "CUP CORNER");
        for (hi, h, hg, ag, ai, a, cup) in &p.cups {
            if sy + 2 * rh > end - m {
                break;
            }
            let line = format!("{h} {hg}-{ag} {a}");
            linked_line(col(2), sy, small, INK, &to_latin1(&line), &[(to_latin1(h), Link::Club(*hi)), (to_latin1(a), Link::Club(*ai))]);
            sy += rh;
            text_at(col(2), sy, sy + rh, small, GREY, &to_latin1(cup), 0);
            sy += rh + 2;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_link_whole_words_longest_first() {
        let names = vec![(b"Aluminium Arak".to_vec(), Link::Club(1)), (b"A Striker".to_vec(), Link::Person(7)), (b"Arak".to_vec(), Link::Club(2))];
        let line = b"Aluminium Arak beat Arak; A Strikers no";
        let r = runs(line, &names);
        let linked: Vec<(String, Link)> = r.iter().filter_map(|(t, l)| l.clone().map(|l| (String::from_utf8_lossy(t).into_owned(), l))).collect();
        assert_eq!(linked, vec![("Aluminium Arak".into(), Link::Club(1)), ("Arak".into(), Link::Club(2))]);
        assert_eq!(r.iter().map(|x| x.0.len()).sum::<usize>(), line.len());
    }

    #[test]
    fn a_stored_report_reads_back() {
        let s = format!("Opening.\nSecond. More.{}H\tX ROMP\nS\tShort.\nM\tLeague\tMay\nK\t5\nT\t5\tX\t3\t3\t0\t0\t9\t1\t9\nG\t4\tA Striker\t77\tX\t5\nC\t5\tX\t2\t1\t6\tY\tThe Cup\n", cheesecorner::SPLIT);
        let p = parse(&s);
        assert_eq!((p.head.as_str(), p.short.as_str(), p.league.as_str(), p.own), ("X ROMP", "Short.", "League", 5));
        assert_eq!(p.table[0].2[6], 9);
        assert_eq!(p.boot[0].2, 77);
        assert_eq!(p.cups[0].6, "The Cup");
        assert_eq!(parse("old column").head, "THE MONTH IN REVIEW");
    }
}
