//! The club screen's Next Match tab as a match preview (switch `match_card`, 1280 wide and up):
//! the game's bar "<Club> (Home)" and its label / value rows are read as the game draws them
//! (`note`), then in the flip pass the big panel is covered with a solid colour and drawn again:
//! a head-to-head band (crests, "FC United v Solihull" home side first, league places, last
//! five), the rows in one size, and both sides' last ten matches as bars in the lower half.

use crate::*;

type Text = (i32, i32, i32, i32, Vec<u8>);

/// The game's texts of this frame (the bar comes after the rows, so all are kept and the screen
/// is told at the flip).
static mut SEEN: Vec<Text> = Vec::new();

/// The panel's solid colour: not AREA, nor a let-through grey (the background picture showed
/// through a card of those, night 14).
const PANEL: [u8; 3] = [0x20, 0x23, 0x28];
const LINE: [u8; 3] = [0x3a, 0x41, 0x4b];
const THEIRS: [u8; 3] = [0x6a, 0x9c, 0xd8];

/// A text the game draws (already trimmed): the bar starts a frame, what comes after is kept.
pub unsafe fn note(x1: i32, y1: i32, x2: i32, y2: i32, font: u32, t: &[u8]) {
    #[allow(static_mut_refs)]
    if !small_screen() && !t.is_empty() && font >> 16 == 0xffff && y1 > screen().1 * 12 / 100 && SEEN.len() < 60 {
        SEEN.push((x1, y1, x2, y2, t.to_vec()));
    }
}

/// The largest font (up to `cap`) at most `h` tall for which `ok` holds.
unsafe fn pick(cap: u32, h: i32, ok: impl Fn(u32) -> bool) -> u32 {
    let tall = game::<extern "C" fn(i32) -> i32>(FONT_HEIGHT);
    (1..=cap).rev().find(|&n| tall(n as i32) <= h && ok(0xffff0000 | n)).map_or(0xffff0001, |n| 0xffff0000 | n)
}

/// One club of the preview.
struct Side {
    club: usize,
    ours: bool,
    short: Vec<u8>,
    place: String,
    last: Vec<u8>,
    played: Vec<form::Result_>,
}

unsafe fn side(club: usize, ours: bool) -> Side {
    let index = ((club - rd::<usize>(CLUB_TABLE)) / CLUB_SIZE) as i32;
    let mut last = form::letters_of(index);
    last.reverse();
    let mut short = game_text(club + 0x38, 26);
    if short.is_empty() {
        short = game_text(club + 4, 51);
    }
    let place = challenge::league_place(club).map_or(String::new(), |(p, n)| format!("{} of {n}", card::ordinal(p)));
    let played = form::results(index, 10).into_iter().filter(|r| !r.friendly).collect();
    Side { club, ours, short, place, last, played }
}

/// The game's rows: label and its value lines.
fn rows(texts: &[Text], panel: (i32, i32, i32, i32)) -> (Vec<u8>, Vec<(Vec<u8>, Vec<Vec<u8>>)>) {
    let inside: Vec<_> = texts.iter().filter(|t| t.0 >= panel.0 && t.2 <= panel.2 && t.1 >= panel.1 && t.3 <= panel.3).collect();
    let Some(date) = inside.iter().find(|t| t.4 == b"Date") else { return (Vec::new(), Vec::new()) };
    let (lx, value_x) = (date.0, date.0 + sx(150));
    let in_label_column = |t: &&&(i32, i32, i32, i32, Vec<u8>)| (t.0 - lx).abs() <= sx(14);
    let comp = inside.iter().filter(in_label_column).find(|t| t.3 <= date.1 + 2).map(|t| t.4.clone()).unwrap_or_default();
    let mut labels: Vec<_> = inside.iter().filter(in_label_column).filter(|t| t.1 >= date.1 - 2).collect();
    labels.sort_by_key(|t| t.1);
    let mut out = Vec::new();
    for (k, l) in labels.iter().enumerate() {
        let next = labels.get(k + 1).map_or(i32::MAX, |n| n.1);
        let mut v: Vec<_> = inside.iter().filter(|t| t.0 > value_x && (t.1 + t.3) / 2 >= l.1 - 4 && (t.1 + t.3) / 2 < next - 4).collect();
        v.sort_by_key(|t| t.1);
        out.push((l.4.clone(), v.iter().map(|t| t.4.clone()).collect()));
    }
    (comp, out)
}

/// The flip pass: the preview, when the bar was drawn this frame.
#[allow(static_mut_refs)]
pub unsafe fn flip() {
    let texts = std::mem::take(&mut SEEN);
    if texts.is_empty() {
        return;
    }
    let (w, h) = screen();
    // the bar: "<Club> (Home)" or "(Away)", a wide box in the upper part of the screen
    let Some(b) = texts.iter().find(|t| t.2 - t.0 > w * 45 / 100 && t.1 < h * 45 / 100 && (t.4.ends_with(b" (Home)") || t.4.ends_with(b" (Away)"))) else { return };
    let bar = (b.0, b.1, b.2, b.3);
    let home_game = b.4.ends_with(b" (Home)");
    let name = b.4[..b.4.len() - 7].trim_ascii().to_vec();
    let Some(own) = human_club_ptr() else { return };
    let Some(other) = club_named(&name) else { return };
    // the big panel under the bar (the widest-and-tallest one the game drew there)
    let panel = PANELS
        .iter()
        .filter(|p| p.0 <= bar.0 + 6 && p.2 >= bar.2 - 6 && p.1 >= bar.3 - 4 && p.3 - p.1 > sy(150))
        .max_by_key(|p| (p.2 - p.0) * (p.3 - p.1))
        .copied()
        .unwrap_or((bar.0, bar.3 + 4, bar.2, h * 84 / 100));
    let (px1, py1, px2, py2) = panel;
    let (pw, ph) = (px2 - px1, py2 - py1);
    if pw < 500 || ph < 250 || py2 > h || px2 > w {
        return;
    }
    let (comp, facts) = rows(&texts, panel);
    if facts.is_empty() {
        return;
    }
    fill(px1 + 2, py1 + 2, px2 - 2, py2 - 2, PANEL);
    let (white, muted) = (WHITE, GREY);
    let m = pw / 40;
    // home side first
    let (us, them) = (side(own, true), side(other, false));
    let (left, right) = if home_game { (&us, &them) } else { (&them, &us) };
    // the band
    let band = (ph * 30 / 100).clamp(80, 230);
    let top = py1 + 10;
    let crest = (band - 12).min(150);
    let centre_w = pw * 22 / 100;
    let avail = pw / 2 - m - crest - 14 - centre_w / 2;
    let name_h = band * 34 / 100;
    let place_h = band * 22 / 100;
    let pill_h = band * 24 / 100;
    let nf = pick(5, name_h, |f| text_width(f, &left.short) <= avail && text_width(f, &right.short) <= avail);
    let pf = pick(3, place_h, |_| true);
    let lf = pick(3, pill_h * 9 / 10, |_| true);
    for (s, at_left) in [(left, true), (right, false)] {
        let cx = if at_left { px1 + m } else { px2 - m - crest };
        let key = game_text(s.club + 4, 51);
        draw_crest(&key, cx, top + (band - crest) / 2, crest);
        let (tx, align) = if at_left { (cx + crest + 14, 0) } else { (cx - 14, 2) };
        let mut y = top + band * 6 / 100;
        text_at(tx, y, y + name_h, nf, white, &clip_text(nf, &s.short, avail), align);
        y += name_h + 2;
        text_at(tx, y, y + place_h, pf, muted, s.place.as_bytes(), align);
        y += place_h + 4;
        let (pw2, n) = (pill_h * 13 / 10, s.last.len() as i32);
        let x0 = if at_left { tx } else { tx - n * (pw2 + 3) + 3 };
        for (k, &r) in s.last.iter().enumerate() {
            let x = x0 + k as i32 * (pw2 + 3);
            pill(x, y, x + pw2, y + pill_h, form::colour(r));
            text_at(x + pw2 / 2, y, y + pill_h, lf, [0xf4, 0xf6, 0xf8], &[r], 1);
        }
    }
    let mid = px1 + pw / 2;
    let vf = pick(5, band * 40 / 100, |_| true);
    text_at(mid, top + band * 6 / 100, top + band * 46 / 100, vf, muted, b"v", 1);
    let cf = pick(3, band * 22 / 100, |_| true);
    text_at(mid, top + band * 50 / 100, top + band * 72 / 100, cf, GOLD, &clip_text(cf, &comp, centre_w), 1);
    let sep = top + band + 6;
    fill(px1 + m, sep, px2 - m, sep + 1, LINE);
    // the lower part: the game's rows, and both sides' last ten matches beside them
    let (y0, y_end) = (sep + 14, py2 - 12);
    let two = !left.played.is_empty() || !right.played.is_empty();
    let colw = if two { (pw - 3 * m) * 55 / 100 } else { (pw * 70 / 100).min(pw - 2 * m) };
    let lx = if two { px1 + m } else { px1 + (pw - colw) / 2 };
    let lines: i32 = facts.iter().map(|f| f.1.len().max(1) as i32).sum();
    let row_h = ((y_end - y0) / lines.max(1)).clamp(22, 42);
    let label_of = |l: &[u8]| -> Vec<u8> { if l.ends_with(b" News") { b"News".to_vec() } else { l.to_vec() } };
    let longest = facts.iter().flat_map(|f| f.1.iter()).max_by_key(|v| v.len()).cloned().unwrap_or_default();
    let rf = pick(4, row_h * 85 / 100, |f| {
        let lw = facts.iter().map(|f2| text_width(f, &label_of(&f2.0))).max().unwrap_or(0);
        lw + 24 + text_width(f, &longest) + row_h <= colw
    });
    let lw = facts.iter().map(|f| text_width(rf, &label_of(&f.0))).max().unwrap_or(0);
    let vx = lx + lw + 24;
    let mut y = y0;
    for (k, (label, values)) in facts.iter().enumerate() {
        text_at(lx, y, y + row_h, rf, muted, &label_of(label), 0);
        let none = [b"-".to_vec()];
        for v in if values.is_empty() { &none[..] } else { &values[..] } {
            let v = v.trim_ascii();
            let colour = if label == b"Date" { GOLD } else { white };
            if !weather::text(vx, y, lx + colw, y + row_h, 0x9, rf, rgb(colour) as u32, v) {
                text_at(vx, y, y + row_h, rf, colour, &clip_text(rf, v, lx + colw - vx), 0);
            }
            y += row_h;
        }
        if values.is_empty() {
            y += row_h;
        }
        if k + 1 < facts.len() {
            fill(lx, y - 1, lx + colw, y, [0x2a, 0x2f, 0x37]);
        }
    }
    if !two {
        return;
    }
    // both sides' last ten league and cup matches: wins, draws, defeats, goals, as bars
    let (cx1, cx2) = (lx + colw + m, px2 - m);
    let cw = cx2 - cx1;
    let stat = |s: &Side| {
        let c = |f: &dyn Fn(&form::Result_) -> bool| s.played.iter().filter(|r| f(r)).count() as i32;
        [c(&|r| r.letter() == b'W'), c(&|r| r.letter() == b'D'), c(&|r| r.letter() == b'L'), s.played.iter().map(|r| r.goals_for).sum::<i32>(), s.played.iter().map(|r| r.against).sum::<i32>()]
    };
    let (a, b) = (stat(left), stat(right));
    let names = ["Wins", "Draws", "Defeats", "Goals for", "Goals against"];
    let rh = ((y_end - y0) / 6).clamp(22, 42);
    let sf = pick(4, rh * 85 / 100, |f| names.iter().all(|n| text_width(f, n.as_bytes()) + 16 <= cw / 3));
    let lab = names.iter().map(|n| text_width(sf, n.as_bytes())).max().unwrap_or(0) + 16;
    let vw = text_width(sf, b"99") + 8;
    let bar_max = (cw / 2 - lab / 2 - vw - 8).max(10);
    let mid = (cx1 + cx2) / 2;
    let tint = |s: &Side| if s.ours { GOLD } else { THEIRS };
    let half = cw / 2 - 6;
    text_at(cx1, y0, y0 + rh, sf, tint(left), &clip_text(sf, &left.short, half - 30), 0);
    text_at(cx2, y0, y0 + rh, sf, tint(right), &clip_text(sf, &right.short, half - 30), 2);
    text_at(mid, y0, y0 + rh, sf, muted, b"Last 10", 1);
    for (k, name) in names.iter().enumerate() {
        let y = y0 + (k as i32 + 1) * rh;
        let scale = a[k].max(b[k]).max(1);
        text_at(mid, y, y + rh, sf, muted, name.as_bytes(), 1);
        let bh = rh * 40 / 100;
        let by = y + (rh - bh) / 2;
        let (la, lb) = (bar_max * a[k] / scale, bar_max * b[k] / scale);
        let (xa, xb) = (mid - lab / 2 - 4, mid + lab / 2 + 4);
        if la > 1 {
            rounded(xa - la, by, xa, by + bh, tint(left), 3);
        }
        if lb > 1 {
            rounded(xb, by, xb + lb, by + bh, tint(right), 3);
        }
        text_at(xa - bar_max - 6, y, y + rh, sf, white, a[k].to_string().as_bytes(), 2);
        text_at(xb + bar_max + 6 + vw, y, y + rh, sf, white, b[k].to_string().as_bytes(), 2);
    }
}
