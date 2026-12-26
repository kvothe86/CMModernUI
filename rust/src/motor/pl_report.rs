// The club's finances as a signed report (option `PlReport`): a profit and loss account as an accountant's firm would
// send it (this month, last month, this year, last year, the balance month by month, a verdict and notes from
// `accountants_notes.tsv`), and the contract and wage planner beside it. Buttons beside "View" on the money views of a
// club's Finances screen open them.
//
// The figures are read on the host when the screen is built and go to the picture as text (a network client gets the
// host's): `PL`/`H` lines for the report, the planner's own lines. Offsets: a finance record (table [0xae2a38], 359
// bytes) has the columns at +0x70, +0x20, +0x110, +0xc0, the weekly wage bill at +0xc and the most the club can offer
// one new man at +0x14; a person's main contract +0xc the weekly wage and +0x2d its end; +0x52 his value.

use super::canvas::*;
use super::cmui::*;
use super::own_news::{balances, column, month_of, seed_of, Col};
use super::{ai_coach, challenge, comp_click_menubar, dashboard, exe, get_screen_param, picture_at, save_image, set_screen_param, tel26_back_next, to_latin1, G_SCREEN_MANAGER};
use super::cmui::finreport::{date_text, game_money, Money};
use std::ffi::CString;

const DATA: &str = "plrx:";
const PAGE: &str = "plr:";
const PLACE: [i32; 4] = [0x64, 0x50, 0x316, 0x224];
/// The click commands of the two buttons on the finance views; the value is the club.
pub(crate) const PL_REPORT: u16 = 0x5f9;
pub(crate) const PL_PLANNER: u16 = 0x5fa;

const FINANCE_TABLE: usize = 0xae2a38; // FinanceTable*
const FINANCE_FOR_CLUB: usize = 0x5a0590; // thiscall(table, Club*) -> record*
const RECORD: usize = 359;
const BLOCKS: [usize; 4] = [0x70, 0x20, 0x110, 0xc0];
const NOTES: &str = include_str!("accountants_notes.tsv");

const PAPER: [u8; 3] = [0xfb, 0xfa, 0xf6];
const INK: [u8; 3] = [0x1d, 0x23, 0x30];
const MUTED: [u8; 3] = [0x5b, 0x62, 0x70];
const NAVY: [u8; 3] = [0x1f, 0x3a, 0x5f];
const BRASS: [u8; 3] = [0xc9, 0xa5, 0x4a];
const LOSS: [u8; 3] = [0xa3, 0x2d, 0x2d];
const BOX: [u8; 3] = [0xee, 0xe9, 0xdb];
const GREEN: [u8; 3] = [0x1f, 0x6b, 0x3a];
const BEHIND: [u8; 3] = [0x0e, 0x12, 0x18];

impl Money {
    /// "E10.5m"; a negative one in brackets.
    pub(crate) fn millions(&self, v: i64) -> String {
        let shown = v as f64 * self.rate;
        let m = format!("{}{:.1}m", self.symbol, shown.abs() / 1e6);
        if shown < 0.0 { format!("({m})") } else { m }
    }
}

/// Everything the account shows.
pub(crate) struct Report {
    pub(crate) club: String,
    pub(crate) date: String,
    pub(crate) reference: String,
    pub(crate) cols: [Col; 4],
    pub(crate) balance: i64,
    pub(crate) funds: i64,
    pub(crate) money: Money,
    pub(crate) verdict: String,
    pub(crate) notes: Vec<String>,
    pub(crate) basis: String,
    pub(crate) closing: String,
    pub(crate) partner: (String, String),
    pub(crate) footer: String,
    /// month-end balances, oldest first: year, month, balance
    pub(crate) history: Vec<(i32, i32, i64)>,
    /// the balance at the season's end: its date, the figure, the average month it goes by
    pub(crate) forecast: Option<(String, i64, i64)>,
}

/// The balance on 30 June (the season's end; next year's from July): the average monthly change of
/// the last six months recorded, else this year's result spread over the months since July;
/// `month` 1..12 today's. (end date, balance then, average month)
fn forecast(history: &[(i32, i32, i64)], balance: i64, year_result: i64, month: i32, year: i32) -> (String, i64, i64) {
    let recent = &history[history.len().saturating_sub(7)..];
    let per_month = if recent.len() >= 2 {
        (recent[recent.len() - 1].2 - recent[0].2) / (recent.len() as i64 - 1)
    } else {
        year_result / (if month >= 7 { month - 6 } else { month + 6 }) as i64
    };
    let (left, end_year) = if month <= 6 { (6 - month, year) } else { (18 - month, year + 1) };
    (format!("30 June {end_year}"), balance + per_month * left as i64, per_month)
}

/// A text of the library: the variants of a key.
fn variants(key: &str) -> Vec<&'static str> {
    NOTES.lines().filter(|l| !l.starts_with('#')).filter_map(|l| l.split_once('\t')).filter(|(k, _)| *k == key).map(|(_, t)| t).collect()
}

/// One variant of a key, by the club (a club keeps its wording, another club reads differently).
fn pick(key: &str, seed: usize) -> Option<&'static str> {
    let v = variants(key);
    (!v.is_empty()).then(|| v[(seed + key.len() * 7) % v.len()])
}

fn substitute(text: &str, values: &[(&str, String)]) -> String {
    let mut out = text.to_string();
    for (name, value) in values {
        out = out.replace(&format!("{{{name}}}"), value);
    }
    out
}

fn pct(part: i64, whole: i64) -> i64 {
    if whole > 0 { (part * 100 + whole / 2) / whole } else { 0 }
}

/// The report of a club from its figures. `seed` (the club's index) picks the wording.
fn build(club: &str, seed: usize, date: &str, cols: [Col; 4], balance: i64, funds: i64, money: &Money) -> Report {
    let (euro, euro_m) = (|v: i64| money.full(v), |v: i64| money.millions(v));
    let (m, lm, y, ly) = (cols[0], cols[1], cols[2], cols[3]);
    let (income, spend, result) = (y.income(), y.spend(), y.result());
    let wages_pct = pct(y.wages, income);
    let wages_pct_last = pct(ly.wages, ly.income());
    let sales_pct = pct(y.sold, income);
    let ex_sales = result - y.sold;
    let values: Vec<(&str, String)> = vec![
        ("club", club.to_string()),
        ("date", date.to_string()),
        ("income", euro(income)),
        ("expenditure", euro(spend)),
        ("result", euro(result.abs())),
        ("balance", euro(balance)),
        ("funds", euro(funds)),
        ("sales", euro(y.sold)),
        ("bought", euro(y.bought)),
        ("wages", euro(y.wages)),
        ("profit_ex_sales", euro(ex_sales)),
        ("income_m", euro_m(income)),
        ("result_m", euro_m(result.abs())),
        ("balance_m", euro_m(balance)),
        ("sales_m", euro_m(y.sold)),
        ("wages_m", euro_m(y.wages)),
        ("profit_ex_sales_m", euro_m(ex_sales)),
        ("bought_m", euro_m(y.bought)),
        ("wages_pct", wages_pct.to_string()),
        ("wages_pct_last", wages_pct_last.to_string()),
        ("sales_pct", sales_pct.to_string()),
        ("tickets_pct", pct(y.tickets, income).to_string()),
        ("bought_pct", pct(y.bought, spend).to_string()),
        ("month_result", euro(m.result())),
        ("month_result_last", euro(lm.result())),
    ];
    let say = |key: &str| pick(key, seed).map(|t| substitute(t, &values));
    // the headline: the first rule that fits
    let verdict_key = if result > 0 {
        if balance < 0 {
            "VERDICT_PROFIT_OVERDRAWN"
        } else if result * 10 >= income {
            "VERDICT_STRONG"
        } else {
            "VERDICT_PROFIT"
        }
    } else if balance < 0 {
        if -result * 4 > income { "VERDICT_DEEP" } else { "VERDICT_LOSS_OVERDRAWN" }
    } else {
        "VERDICT_LOSS_FUNDED"
    };
    // the notes, in the order of weight; at most five
    let mut keys: Vec<&str> = Vec::new();
    if wages_pct >= 70 {
        keys.push("NOTE_WAGES_HIGH");
    } else if income > 0 && wages_pct < 45 {
        keys.push("NOTE_WAGES_MODEST");
    }
    if ly.income() > 0 && income > 0 {
        if wages_pct + 3 <= wages_pct_last {
            keys.push("NOTE_WAGES_FELL");
        } else if wages_pct >= wages_pct_last + 3 {
            keys.push("NOTE_WAGES_ROSE");
        }
    }
    if sales_pct >= 40 {
        keys.push("NOTE_SALES_RELIANT");
    } else if y.sold == 0 && income > 0 {
        keys.push("NOTE_NO_SALES");
    }
    if pct(y.bought, spend) >= 25 {
        keys.push("NOTE_BOUGHT_HEAVY");
    }
    if pct(y.tickets, income) >= 30 {
        keys.push("NOTE_TICKETS_STRONG");
    }
    if (m.result() - lm.result()).abs() >= 10_000 {
        keys.push(if m.result() > lm.result() { "NOTE_MONTH_BETTER" } else { "NOTE_MONTH_WORSE" });
    }
    if funds > 0 {
        keys.push("NOTE_FUNDS_AVAILABLE");
    } else {
        keys.push("NOTE_FUNDS_NONE");
    }
    if balance < 0 {
        keys.push("NOTE_OVERDRAWN_ADVICE");
    } else if balance >= 5_000_000 {
        keys.push("NOTE_RESERVES");
    }
    let partner = pick("PARTNER", seed).and_then(|p| p.split_once('|')).map(|(a, b)| (a.to_string(), b.to_string())).unwrap_or(("Marcus Hartwell FCA".into(), "M. Hartwell".into()));
    keys.truncate(5);
    let notes: Vec<String> = keys.iter().filter_map(|k| say(k)).collect();
    let initials: String = club.split_whitespace().filter_map(|w| w.chars().next()).filter(|c| c.is_alphabetic()).take(3).collect::<String>().to_uppercase();
    Report {
        club: club.to_string(),
        date: date.to_string(),
        reference: format!("{}/PL/{:04}", initials, (seed * 37 + 1104) % 10000),
        cols,
        balance,
        funds,
        money: Money { symbol: money.symbol.clone(), rate: money.rate },
        verdict: say(verdict_key).unwrap_or_default(),
        notes,
        basis: say("BASIS").unwrap_or_default(),
        closing: say("CLOSING").unwrap_or_default(),
        partner,
        footer: say("FOOTER").unwrap_or_default(),
        history: Vec::new(),
        forecast: None,
    }
}

/// The contract and wage planner (the Finances tab's second button): the first
/// team's contracts, which run out when, and the wage budget. Wages are the contracts' weekly ones
/// (contract +0xc; the finance record's +0xc wage bill and +0x14 what the club can pay a week,
/// `re\docs\finance.md`), shown a year (x 52).
pub(crate) struct Plan {
    pub club: String,
    pub date: String,
    pub season_end: i32, // the year of the 30 June that ends this season
    pub bill: i64,       // a week
    pub can_pay: i64,    // a week: the most the club can offer one new man (finance +0x14)
    pub money: Money,
    pub rows: Vec<PlanRow>,
}

#[derive(Clone, Default, Debug, PartialEq)]
pub(crate) struct PlanRow {
    pub name: String,
    pub pos: String,
    pub age: i32,
    pub wage: i64, // a week
    pub wage_text: String, // as the game writes it (its period from Game Settings)
    pub end_month: i32,    // 0..11
    pub end_year: i32,
    pub value: i64,
}

impl Plan {
    /// Ends by 30 June of `year`.
    pub fn ends_by(row: &PlanRow, year: i32) -> bool {
        (row.end_year, row.end_month) <= (year, 5)
    }
    /// What the contracts that end this season pay a year.
    pub fn freed(&self) -> i64 {
        self.rows.iter().filter(|r| Plan::ends_by(r, self.season_end)).map(|r| r.wage).sum::<i64>() * 52
    }
}

fn encode_plan(p: &Plan) -> String {
    let mut out = format!("{}\t{}\t{}\t{}\t{}\t{}\t{}\n", p.club, p.date, p.season_end, p.bill, p.can_pay, p.money.symbol, p.money.rate);
    for r in &p.rows {
        out += &format!("{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n", r.name, r.pos, r.age, r.wage, r.wage_text, r.end_month, r.end_year, r.value);
    }
    out
}

fn decode_plan(text: &str) -> Option<Plan> {
    let mut lines = text.lines();
    let h: Vec<&str> = lines.next()?.split('\t').collect();
    if h.len() != 7 {
        return None;
    }
    let mut p = Plan { club: h[0].into(), date: h[1].into(), season_end: h[2].parse().ok()?, bill: h[3].parse().ok()?, can_pay: h[4].parse().ok()?, money: Money { symbol: h[5].into(), rate: h[6].parse().ok()? }, rows: Vec::new() };
    for l in lines {
        let f: Vec<&str> = l.split('\t').collect();
        if f.len() == 8 {
            p.rows.push(PlanRow { name: f[0].into(), pos: f[1].into(), age: f[2].parse().ok()?, wage: f[3].parse().ok()?, wage_text: f[4].into(), end_month: f[5].parse().ok()?, end_year: f[6].parse().ok()?, value: f[7].parse().ok()? });
        }
    }
    Some(p)
}

fn encode(name: &str, seed: usize, date: &str, cols: &[Col; 4], balance: i64, funds: i64, money: &Money) -> String {
    let mut f: Vec<String> = vec![name.into(), seed.to_string(), date.into(), balance.to_string(), funds.to_string(), money.symbol.clone(), money.rate.to_string()];
    for c in cols {
        f.extend([c.gate, c.tickets, c.tv, c.merch, c.sold, c.other_in, c.wages, c.bonuses, c.bought, c.ground, c.other_out].map(|v| v.to_string()));
    }
    f.join("\t")
}

#[allow(clippy::type_complexity)]
fn decode(text: &str) -> Option<(String, usize, String, [Col; 4], i64, i64, Money)> {
    let f: Vec<&str> = text.split('\t').collect();
    if f.len() != 7 + 4 * 11 {
        return None;
    }
    let n = |k: usize| f[k].parse::<i64>().ok();
    let mut cols = [Col::default(); 4];
    for (k, c) in cols.iter_mut().enumerate() {
        let v = |i: usize| n(7 + 11 * k + i);
        *c = Col { gate: v(0)?, tickets: v(1)?, tv: v(2)?, merch: v(3)?, sold: v(4)?, other_in: v(5)?, wages: v(6)?, bonuses: v(7)?, bought: v(8)?, ground: v(9)?, other_out: v(10)? };
    }
    let money = Money { symbol: f[5].into(), rate: f[6].parse().ok()? };
    Some((f[0].into(), f[1].parse().ok()?, f[2].into(), cols, n(3)?, n(4)?, money))
}

/// A text in lines of at most `width` pixels.
unsafe fn wrap(font: u32, text: &str, width: i32) -> Vec<Vec<u8>> {
    let mut lines: Vec<Vec<u8>> = Vec::new();
    let mut line: Vec<u8> = Vec::new();
    for word in to_latin1(text).split(|&c| c == b' ') {
        let mut next = line.clone();
        if !next.is_empty() {
            next.push(b' ');
        }
        next.extend_from_slice(word);
        if !line.is_empty() && text_width(font, &next) > width {
            lines.push(std::mem::replace(&mut line, word.to_vec()));
        } else {
            line = next;
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

/// The planner's page (or only measures it: `dry`): the wage budget a year, then the contracts
/// that end this season and next, a line each; the later ones counted. Returns its last line's end.
#[allow(clippy::too_many_arguments)]
unsafe fn paint_plan(p: &Plan, dry: bool, x0: i32, top: i32, pw: i32, fb: u32, fm: u32, fs: u32, ft: u32) -> i32 {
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
    let money = &p.money;
    let mut y = top + m / 2;
    text(l, y, fb, NAVY, "Accountants & Co", 0);
    text(rt, y + 2, fs, MUTED, "Private and confidential", 2);
    y += tall(fb) + 6;
    rule(y, 2, NAVY);
    y += 12;
    text((l + rt) / 2, y, fb, INK, &p.club, 1);
    y += tall(fb) + 2;
    text((l + rt) / 2, y, fm, INK, "Contract and wage planner", 1);
    y += tall(fm) + 2;
    text((l + rt) / 2, y, fs, MUTED, &format!("As at {} - wages a year (the club pays them weekly)", p.date), 1);
    y += tall(fs) + 10;
    // the wage budget
    let bw = (rt - l - 20) / 3;
    let bh = tall(fs) + tall(fm) + 12;
    // (the finance record's +0x14 is the most the club can offer one new man, 0x5968d0 asked for
    // nobody, not a budget for the whole squad)
    let top = p.rows.iter().map(|r| r.wage).max().unwrap_or(0) * 52;
    let boxes = [
        ("Wage bill", money.full(p.bill * 52), INK),
        ("Top wage in the squad", money.full(top), INK),
        ("Most it can offer a newcomer", money.full(p.can_pay * 52), GREEN),
    ];
    for (k, (label, value, colour)) in boxes.iter().enumerate() {
        let bx = l + k as i32 * (bw + 10);
        if !dry {
            fill(bx, y, bx + bw, y + bh, BOX);
        }
        text(bx + 8, y + 4, fs, MUTED, label, 0);
        text(bx + 8, y + 6 + tall(fs), fm, *colour, value, 0);
    }
    y += bh + 10;
    let ending = p.rows.iter().filter(|r| Plan::ends_by(r, p.season_end)).count();
    let said = if ending == 0 {
        format!("No contract runs out by 30 June {}.", p.season_end)
    } else {
        format!("{ending} contract{} run{} out by 30 June {}: {} a year comes free when they leave.", if ending == 1 { "" } else { "s" }, if ending == 1 { "s" } else { "" }, p.season_end, money.full(p.freed()))
    };
    for line_text in wrap(fs, &said, rt - l) {
        text(l, y, fs, INK, &latin1(&line_text), 0);
        y += tall(fs) + 1;
    }
    y += 8;
    // the columns
    let col = |pct: i32| l + (rt - l) * pct / 100;
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    for (title, from, to) in [(format!("Running out by 30 June {}", p.season_end), i32::MIN, p.season_end), (format!("Running out by 30 June {}", p.season_end + 1), p.season_end, p.season_end + 1)] {
        let rows: Vec<&PlanRow> = p.rows.iter().filter(|r| Plan::ends_by(r, to) && !Plan::ends_by(r, from)).collect();
        text(l, y, fs, NAVY, &title, 0);
        y += tall(fs) + 3;
        if rows.is_empty() {
            text(l, y, ft, MUTED, "None", 0);
            y += tall(ft) + 8;
            continue;
        }
        for (x, head, align) in [(l, "Player", 0), (col(38), "Pos", 0), (col(54), "Age", 2), (col(70), "Wage", 2), (col(85), "Ends", 2), (rt, "Value", 2)] {
            text(x, y, ft, MUTED, head, align);
        }
        y += tall(ft) + 2;
        rule(y, 1, INK);
        y += 3;
        for r in rows {
            text(l, y, ft, INK, &r.name, 0);
            text(col(38), y, ft, INK, &r.pos, 0);
            text(col(54), y, ft, INK, &r.age.to_string(), 2);
            text(col(70), y, ft, INK, &money.full(r.wage * 52), 2);
            text(col(85), y, ft, INK, &format!("{} {}", MONTHS[r.end_month.clamp(0, 11) as usize], r.end_year), 2);
            text(rt, y, ft, INK, &money.full(r.value), 2);
            y += tall(ft) + 2;
        }
        y += 8;
    }
    // the rest, counted
    let later: Vec<&PlanRow> = p.rows.iter().filter(|r| !Plan::ends_by(r, p.season_end + 1)).collect();
    if !later.is_empty() {
        let wages: i64 = later.iter().map(|r| r.wage).sum::<i64>() * 52;
        text(l, y, fs, MUTED, &format!("{} more under contract beyond June {}, together {} a year.", later.len(), p.season_end + 1, money.full(wages)), 0);
        y += tall(fs) + 4;
    }
    y
}

/// Draws the page (or only measures it: `dry`); returns where its last line ends.
#[allow(clippy::too_many_arguments)]
unsafe fn paint_pl(r: &Report, dry: bool, x0: i32, top: i32, pw: i32, fb: u32, fm: u32, fs: u32, ft: u32, chart_rows: i32) -> i32 {
    let m = pw / 20;
    let (l, rt) = (x0 + m, x0 + pw - m);
    let text = |x: i32, y: i32, f: u32, c: [u8; 3], s: &[u8], align: i32| {
        if !dry {
            text_at(x, y, y + tall(f) + 2, f, c, s, align);
        }
    };
    let rule = |y: i32, h: i32, c: [u8; 3]| {
        if !dry {
            fill(l, y, rt, y + h, c);
        }
    };
    let mut y = top + m / 2;
    // letterhead: the logo, the firm, the reference
    let d = tall(fb) * 2;
    if !dry {
        let (cx, cy, rad) = (l + d / 2, y + d / 2, d / 2);
        dot(cx, cy, rad, BRASS);
        dot(cx, cy, rad - 3, NAVY);
        dot(cx, cy, rad - 6, BRASS);
        dot(cx, cy, rad - 8, NAVY);
        text_at(cx, cy - tall(ft) / 2 - 2, cy + tall(ft), ft, [0xf2, 0xe6, 0xc2], b"A&C", 1);
        fill(cx - rad / 3, cy + tall(ft) / 2 + 2, cx + rad / 3, cy + tall(ft) / 2 + 3, BRASS);
    }
    text(l + d + 12, y + 2, fb, NAVY, b"Accountants & Co", 0);
    text(l + d + 12, y + 4 + tall(fb), fs, MUTED, b"Chartered accountants and business advisers - est. 1891", 0);
    text(rt, y + 2, fs, MUTED, b"Private and confidential", 2);
    text(rt, y + 4 + tall(fs), fs, MUTED, to_latin1(&format!("Ref. {}", r.reference)).as_slice(), 2);
    y += d + 8;
    rule(y, 2, NAVY);
    y += 12;
    // the title
    text((l + rt) / 2, y, fb, INK, to_latin1(&r.club).as_slice(), 1);
    y += tall(fb) + 2;
    text((l + rt) / 2, y, fm, INK, b"Profit and loss account", 1);
    y += tall(fm) + 2;
    text((l + rt) / 2, y, fs, MUTED, to_latin1(&format!("Management accounts to {} - unaudited", r.date)).as_slice(), 1);
    y += tall(fs) + 10;
    // the table
    let cw = (pw - 2 * m) * 16 / 100;
    let edge = |k: usize| rt - (3 - k as i32) * cw;
    for (k, head) in ["This month", "Last month", "This year", "Last year"].iter().enumerate() {
        text(edge(k), y, fs, MUTED, head.as_bytes(), 2);
    }
    y += tall(fs) + 3;
    rule(y, 1, INK);
    y += 4;
    let row_h = tall(fm) + tall(fm) / 3 + 3;
    let section = |y: &mut i32, name: &str| {
        *y += row_h / 3;
        text(l, *y, fs, NAVY, name.as_bytes(), 0);
        *y += tall(fs) + 4;
    };
    let line = |y: &mut i32, name: &str, v: [i64; 4], kind: u8| {
        match kind {
            1 => rule(*y, 1, [0x9a, 0xa0, 0xab]),
            2 => rule(*y, 1, INK),
            _ => {}
        }
        if kind > 0 {
            *y += 2;
        }
        text(l + if kind == 0 { m / 2 } else { 0 }, *y, fm, INK, name.as_bytes(), 0);
        for (k, &x) in v.iter().enumerate() {
            text(edge(k), *y, fm, if x < 0 { LOSS } else { INK }, to_latin1(&r.money.full(x)).as_slice(), 2);
        }
        *y += row_h;
        if kind == 2 {
            rule(*y - 1, 1, INK);
            rule(*y + 1, 1, INK);
            *y += 6;
        }
    };
    let c = &r.cols;
    let each = |f: fn(&Col) -> i64| [f(&c[0]), f(&c[1]), f(&c[2]), f(&c[3])];
    section(&mut y, "Turnover");
    line(&mut y, "Gate receipts", each(|c| c.gate), 0);
    line(&mut y, "Season tickets", each(|c| c.tickets), 0);
    line(&mut y, "TV revenue", each(|c| c.tv), 0);
    line(&mut y, "Merchandising", each(|c| c.merch), 0);
    line(&mut y, "Turnover", each(|c| c.turnover()), 1);
    section(&mut y, "Other income");
    line(&mut y, "Players sold", each(|c| c.sold), 0);
    line(&mut y, "Prize money and other", each(|c| c.other_in), 0);
    line(&mut y, "Total income", each(|c| c.income()), 2);
    section(&mut y, "Expenditure");
    line(&mut y, "Wages", each(|c| c.wages), 0);
    line(&mut y, "Bonuses and signing-on", each(|c| c.bonuses), 0);
    line(&mut y, "Players bought", each(|c| c.bought), 0);
    line(&mut y, "Ground maintenance", each(|c| c.ground), 0);
    line(&mut y, "Interest and other costs", each(|c| c.other_out), 0);
    line(&mut y, "Total expenditure", each(|c| c.spend()), 2);
    line(&mut y, "Profit / (loss)", each(|c| c.result()), 2);
    // the balance and the transfer funds
    y += 6;
    let bw = (rt - l - 10) / 2;
    let bh = tall(fs) + tall(fm) + 12;
    if !dry {
        fill(l, y, l + bw, y + bh, BOX);
        fill(l + bw + 10, y, rt, y + bh, BOX);
    }
    text(l + 8, y + 4, fs, MUTED, b"Closing bank balance", 0);
    text(l + 8, y + 6 + tall(fs), fm, if r.balance < 0 { LOSS } else { INK }, to_latin1(&r.money.full(r.balance)).as_slice(), 0);
    text(l + bw + 18, y + 4, fs, MUTED, b"Transfer funds available", 0);
    text(l + bw + 18, y + 6 + tall(fs), fm, GREEN, to_latin1(&r.money.full(r.funds)).as_slice(), 0);
    y += bh + 10;
    // the balance month by month and where it is heading (`diary`)
    if r.history.len() >= 2 {
        const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
        text(l, y, fs, NAVY, b"Bank balance by month", 0);
        if let Some((end, value, _)) = &r.forecast {
            text(rt, y, fs, MUTED, to_latin1(&format!("Forecast {end}: {}", r.money.full(*value))).as_slice(), 2);
        }
        y += tall(fs) + 4;
        let ch = tall(fs) * chart_rows;
        let vals: Vec<i64> = r.history.iter().map(|h| h.2).collect();
        let fc = r.forecast.as_ref().map(|f| f.1);
        let (lo, hi) = vals.iter().copied().chain(fc).chain([0]).fold((i64::MAX, i64::MIN), |a, v| (a.0.min(v), a.1.max(v)));
        let span = (hi - lo).max(1) as f64;
        let n = vals.len() + fc.is_some() as usize;
        let (px1, px2, py1, py2) = (l + 30, rt - 30, y + 8, y + ch - tall(ft) - 6);
        let at = |k: usize, v: i64| (px1 + (px2 - px1) * k as i32 / (n as i32 - 1).max(1), py2 - ((v - lo) as f64 / span * (py2 - py1) as f64) as i32);
        if !dry {
            fill(l, y, rt, y + ch, BOX);
            let line = |x1: i32, y1: i32, x2: i32, y2: i32, c: [u8; 3]| seg(x1 as f32, y1 as f32, x2 as f32, y2 as f32, 2.0, c);
            let zero = at(0, 0).1;
            fill(px1, zero, px2, zero + 1, [0x9a, 0xa0, 0xab]);
            for k in 1..vals.len() {
                let (a, b) = (at(k - 1, vals[k - 1]), at(k, vals[k]));
                line(a.0, a.1, b.0, b.1, NAVY);
            }
            // (the forecast dashed, from the last month)
            if let Some(f) = fc {
                let (a, b) = (at(vals.len() - 1, vals[vals.len() - 1]), at(n - 1, f));
                for s in (0..10).step_by(2) {
                    let p = |t: i32| (a.0 + (b.0 - a.0) * t / 10, a.1 + (b.1 - a.1) * t / 10);
                    let (p1, p2) = (p(s), p(s + 1));
                    line(p1.0, p1.1, p2.0, p2.1, MUTED);
                }
                dot(b.0, b.1, 3, if f < 0 { LOSS } else { MUTED });
            }
            for (k, &v) in vals.iter().enumerate() {
                let p = at(k, v);
                dot(p.0, p.1, 3, if v < 0 { LOSS } else { NAVY });
            }
        }
        // (every month's label only while they fit: three seasons ran them into one strip,
        // else every 2nd, 3rd... counted back from the last month, which keeps its own)
        let gap = if n > 1 { (at(1, 0).0 - at(0, 0).0).max(1) } else { 1 };
        let step = ((text_width(ft, b"May") + 8 + gap - 1) / gap).max(1) as usize;
        let last = r.history.len().saturating_sub(1);
        for (k, h) in r.history.iter().enumerate() {
            // (not under the forecast's "Jun" either)
            let by_forecast = fc.is_some() && n - 1 - k < step && k != n - 1;
            if (last - k) % step == 0 && !by_forecast {
                text(at(k, 0).0, y + ch - tall(ft) - 4, ft, MUTED, MONTHS[(h.1 as usize).clamp(1, 12) - 1].as_bytes(), 1);
            }
        }
        if fc.is_some() {
            text(at(n - 1, 0).0, y + ch - tall(ft) - 4, ft, MUTED, b"Jun", 1);
        }
        y += ch + 6;
    }
    // the verdict and the notes
    for line_text in wrap(fs, &r.verdict, rt - l) {
        text(l, y, fs, INK, &line_text, 0);
        y += tall(fs) + 1;
    }
    y += 4;
    text(l, y, fs, NAVY, b"Notes to the accounts", 0);
    y += tall(fs) + 2;
    for (k, note) in r.notes.iter().enumerate() {
        let lead = format!("{}. ", k + 1);
        let lw = text_width(fs, lead.as_bytes()) + 8;
        text(l, y, fs, MUTED, lead.as_bytes(), 0);
        for line_text in wrap(fs, note, rt - l - lw) {
            text(l + lw, y, fs, INK, &line_text, 0);
            y += tall(fs) + 1;
        }
        y += 2;
    }
    let basis = if r.basis.starts_with("Basis of preparation") { r.basis.clone() } else { format!("Basis of preparation: {}", r.basis) };
    for line_text in wrap(ft, &basis, rt - l) {
        text(l, y, ft, MUTED, &line_text, 0);
        y += tall(ft) + 1;
    }
    y += 4;
    for line_text in wrap(fs, &r.closing, rt - l) {
        text(l, y, fs, INK, &line_text, 0);
        y += tall(fs) + 1;
    }
    // the signature
    y += 6;
    rule(y, 1, [0x9a, 0xa0, 0xab]);
    y += 6;
    text(l, y, fb, NAVY, to_latin1(&r.partner.1).as_slice(), 0);
    text(rt, y + 2, ft, MUTED, to_latin1(&format!("Signed {}", r.date)).as_slice(), 2);
    y += tall(fb) + 2;
    text(l, y, ft, INK, to_latin1(&r.partner.0).as_slice(), 0);
    text(rt, y, ft, MUTED, b"Page 1 of 1", 2);
    y += tall(ft) + 1;
    text(l, y, ft, MUTED, b"for and on behalf of Accountants & Co", 0);
    y += tall(ft) + 6;
    for line_text in wrap(ft, &r.footer, rt - l) {
        text((l + rt) / 2, y, ft, MUTED, &line_text, 1);
        y += tall(ft) + 1;
    }
    y
}

// ---- the data (host) ----

/// The account of a club as text: `PL` today's month and year, the figures, an `H` line a month of the balance.
unsafe fn account_text(club: usize) -> Option<String> {
    let (balance, funds, money) = finreport::figures(club)?;
    let table = rd::<usize>(FINANCE_TABLE);
    let record = game::<extern "thiscall" fn(usize, usize) -> usize>(FINANCE_FOR_CLUB)(table, club);
    let seed = seed_of(club)?;
    let rec = core::slice::from_raw_parts(record as *const u8, RECORD);
    let cols = BLOCKS.map(|b| column(rec, b));
    let (day, year) = (rd::<i16>(TODAY) as i32, rd::<i16>(TODAY + 2) as i32);
    let name = latin1(&game_text(club + 4, 51)).replace(['\t', '\n'], " ");
    let mut out = format!("PL\t{}\t{year}\n{}", month_of(day, year), encode(&name, seed, &date_text(day, year), &cols, balance, funds, &money));
    for (y, m, b) in balances(seed) {
        out += &format!("\nH\t{y}\t{m}\t{b}");
    }
    Some(out)
}

/// A club's planner: the first team's contracts.
unsafe fn plan_of(club: usize) -> Option<Plan> {
    let table = rd::<usize>(FINANCE_TABLE);
    let record = if table == 0 { 0 } else { game::<extern "thiscall" fn(usize, usize) -> usize>(FINANCE_FOR_CLUB)(table, club) };
    if !readable(record, RECORD) {
        return None;
    }
    let (day, year) = (rd::<i16>(TODAY) as i32, rd::<i16>(TODAY + 2) as i32);
    let mut p = Plan {
        club: latin1(&game_text(club + 4, 51)).replace(['\t', '\n'], " "),
        date: date_text(day, year),
        season_end: if month_of(day, year) >= 7 { year + 1 } else { year },
        bill: rd::<i32>(record + 0xc) as i64,
        can_pay: rd::<i32>(record + 0x14) as i64,
        money: game_money(),
        rows: Vec::new(),
    };
    for s in challenge::squad_of(club) {
        // (his own club or the club he plays for, with a playing record)
        if !readable(rd::<usize>(s + 0x61), 70) || (rd::<usize>(s + 0x39) != club && rd::<usize>(s + 0x24) != club) {
            continue;
        }
        let Some(c) = ai_coach::main_contract(s) else { continue };
        let (_, m, y) = day_month(c + 0x2d);
        p.rows.push(PlanRow {
            name: latin1(&staff_name(s)).replace(['\t', '\n'], " "),
            pos: latin1(&positions_text(s)).into_owned(),
            age: dashboard::age_of(s, day, year),
            wage: rd::<i32>(c + 0xc) as i64,
            wage_text: ai_coach::money_texts(s).0,
            end_month: m as i32,
            end_year: y,
            value: ((s + 0x52) as *const i32).read_unaligned() as i64,
        });
    }
    // (soonest out first, the dearest first among them)
    p.rows.sort_by_key(|r| (r.end_year, r.end_month, -r.wage));
    Some(p)
}

// ---- the page (every machine) ----

/// The report a sent text makes: built, with the months and the forecast.
fn report_of(text: &str) -> Option<Report> {
    let mut lines = text.lines();
    let head: Vec<&str> = lines.next()?.strip_prefix("PL\t")?.split('\t').collect();
    let (month, year) = (head.first()?.parse::<i32>().ok()?, head.get(1)?.parse::<i32>().ok()?);
    let (name, seed, date, cols, balance, funds, money) = decode(lines.next()?)?;
    let mut r = build(&name, seed, &date, cols, balance, funds, &money);
    for l in lines {
        let f: Vec<&str> = l.split('\t').collect();
        if f.len() == 4 && f[0] == "H" {
            r.history.push((f[1].parse().ok()?, f[2].parse().ok()?, f[3].parse().ok()?));
        }
    }
    r.forecast = Some(forecast(&r.history, balance, cols[2].result(), month.clamp(1, 12), year));
    Some(r)
}

/// Draws the paper in `r` (screen pixels): in the roomiest fonts that fit it.
unsafe fn paper([x1, y1, x2, y2]: [i32; 4], text: &str) {
    let plan = decode_plan(text);
    let report = if plan.is_none() { report_of(text) } else { None };
    fill(x1, y1, x2 - 1, y2 - 1, BEHIND);
    let (top, bottom) = (y1 + 2, y2 - 3);
    let pw = ((bottom - top) * 82 / 100).max((x2 - x1) * 6 / 10).min(x2 - x1 - 4);
    let x0 = (x1 + x2 - pw) / 2;
    // (title, table, text, fine print, the chart's rows)
    let money_tiers = [(5, 2, 2, 1, 5), (3, 2, 1, 1, 5), (3, 1, 1, 1, 4), (2, 1, 1, 1, 3)];
    let plan_tiers = [(5, 2, 2, 2, 5), (5, 2, 2, 1, 5), (3, 2, 1, 1, 5), (3, 1, 1, 1, 4), (2, 1, 1, 1, 3)];
    let tiers: &[(u32, u32, u32, u32, i32)] = if plan.is_some() { &plan_tiers } else { &money_tiers };
    let paint = |dry: bool, t: (u32, u32, u32, u32, i32)| match (&plan, &report) {
        (Some(p), _) => paint_plan(p, dry, x0, top, pw, t.0, t.1, t.2, t.3),
        (_, Some(r)) => paint_pl(r, dry, x0, top, pw, t.0, t.1, t.2, t.3, t.4),
        _ => 0,
    };
    let tier = tiers.iter().copied().find(|&t| paint(true, t) <= bottom - 8).unwrap_or(tiers[tiers.len() - 1]);
    fill(x0 - 1, top - 1, x0 + pw + 1, bottom + 1, [0xc9, 0xc3, 0xb3]);
    fill(x0, top, x0 + pw, bottom, PAPER);
    paint(false, tier);
    // (what Save image writes: the paper itself)
    let page = (x0, top, x0 + pw + 1, bottom + 1);
    match (&plan, &report) {
        (Some(p), _) => save_image::page(page, "contracts", &p.club, &p.date),
        (_, Some(r)) => save_image::page(page, "pl", &r.club, &r.date),
        _ => {}
    }
}

/// Draws widget `item` when it is one of the papers: its text comes from the widgets before it.
pub(crate) unsafe fn pl_report_picture(item: usize, text: &[u8], rect: [i32; 4]) -> bool {
    if text.starts_with(DATA.as_bytes()) {
        return true;
    }
    if !text.starts_with(PAGE.as_bytes()) {
        return false;
    }
    paper(rect, &sent_page(item, DATA, PAGE));
    true
}

// ---- the screen ----

/// Opens the report (`planner` false) or the planner of a club.
pub(crate) unsafe fn open(club: usize, planner: bool) {
    if !readable(club, 0x5b) || exe::screenmanager_open_screen(G_SCREEN_MANAGER, draw_screen as usize, input as usize, 0, 0usize, 0) == 0 {
        return;
    }
    set_screen_param(0, club);
    set_screen_param(1, planner as usize);
}

unsafe extern "C" fn input(widget: u32) -> i32 {
    if save_image::input(widget) {
        return 0;
    }
    comp_click_menubar(widget)
}

unsafe extern "C" fn draw_screen() {
    let club = get_screen_param(0);
    let planner = get_screen_param(1) != 0;
    exe::background_set_club_picture(club, 0, 0);
    let (mut fore, mut back) = (0u32, 0u32);
    exe::database_get_club_kit_colours(club, 1, &mut fore, &mut back);
    let what: &[u8] = if planner { b" - Contracts" } else { b" - P&L report" };
    let title = CString::new([game_text(club + 4, 51), what.to_vec()].concat()).unwrap_or_default();
    exe::screenmanager_add_screen_title(G_SCREEN_MANAGER, back, fore, title.as_ptr() as usize);
    exe::menubar_build(4, 0);
    let text = if planner { plan_of(club).map(|p| encode_plan(&p)) } else { account_text(club) };
    let text = text.unwrap_or_default();
    send_page(DATA, &text);
    picture_at(PLACE, PAGE);
    if !text.is_empty() {
        save_image::button(back);
    }
    tel26_back_next();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn euro() -> Money {
        Money { symbol: "E".into(), rate: 1.0 }
    }

    /// FC Twente on 28 January 2004, from the game's three finance views.
    fn twente() -> [Col; 4] {
        let mk = |gate, tickets, tv, merch, sold, other_in, wages, bonuses, bought, ground, other_out| Col { gate, tickets, tv, merch, sold, other_in, wages, bonuses, bought, ground, other_out };
        [
            mk(0, 0, 0, 174_736, 73_876, 0, 1_129_140, 199_640, 0, 0, 0),
            mk(119_112, 0, 29_062, 173_706, 245_690, 15_005, 1_135_043, 196_164, 0, 102_031, 92_151),
            mk(1_410_489, 1_922_892, 1_622_656, 1_402_948, 10_486_786, 104_136, 9_152_784, 898_995, 0, 651_500, 561_294),
            mk(1_508_379, 5_355_772, 1_643_000, 2_385_656, 898_931, 962_219, 19_269_987, 593_328, 9_430, 1_107_719, 1_325_940),
        ]
    }

    #[test]
    fn the_account_travels_and_reads() {
        let c = twente();
        assert_eq!((c[2].income(), c[2].spend(), c[2].result()), (16_949_907, 11_264_573, 5_685_334));
        let text = format!("PL\t1\t2004\n{}\nH\t2003\t12\t-5000000", encode("FC Twente", 1808, "28 January 2004", &c, -5_974_292, 210_000, &euro()));
        let r = report_of(&text).unwrap();
        assert_eq!((r.club.as_str(), r.cols, r.balance, r.history.len()), ("FC Twente", c, -5_974_292, 1));
        assert!(!r.verdict.is_empty() && r.notes.len() >= 3 && r.notes.len() <= 5, "{:?}", r.notes);
        for t in r.notes.iter().chain([&r.verdict, &r.basis, &r.closing, &r.footer]) {
            assert!(!t.contains('{') && !t.contains('}'), "unfilled placeholder in {t}");
        }
        assert_eq!(euro().millions(10_486_786), "E10.5m");
        // three months recorded, 100 down a month: in October, eight months to go
        let h = [(2026, 8, 1_000), (2026, 9, 900), (2026, 10, 800)];
        assert_eq!(forecast(&h, 800, 0, 10, 2026), ("30 June 2027".to_string(), 0, -100));
    }

    #[test]
    fn the_planner_travels_and_sorts() {
        let row = |name: &str, wage: i64, m: i32, y: i32| PlanRow { name: name.into(), pos: "D C".into(), age: 24, wage, wage_text: format!("E{wage} p/w"), end_month: m, end_year: y, value: 1_000 };
        let p = Plan { club: "Vitesse".into(), date: "12 July 2026".into(), season_end: 2027, bill: 50_000, can_pay: 60_000, money: euro(), rows: vec![row("A", 1_000, 5, 2027), row("B", 2_000, 6, 2027), row("C", 500, 11, 2026)] };
        let back = decode_plan(&encode_plan(&p)).unwrap();
        assert_eq!((back.club.as_str(), back.season_end, back.bill, back.can_pay), ("Vitesse", 2027, 50_000, 60_000));
        assert_eq!(back.rows, p.rows);
        // ending by 30 June 2027: A (June) and C (December 2026), not B (July 2027)
        assert_eq!(back.freed(), (1_000 + 500) * 52);
    }
}
