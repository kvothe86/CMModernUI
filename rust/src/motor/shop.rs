// The club shop (option `Stadium`): what the game pays each club in merchandise every Sunday
// (`add_weekly_merchandising_income`) gets a share more: the club shop's level and the items on sale, and the week's
// results (a win +3 %, a draw +1 %, a defeat -2 %, at most 8 % either way); for a human club the supporters' mood too. A
// human club builds its shop and buys its items on the stadium page (stadium.rs, the works SHOP and ITEM; the diary's `M`
// lines, kept apart from the stadium record so a new stadium keeps them); the computer's clubs have them by reputation.
// The extra goes into the same merchandising line, so the game's own finance screens show it.
#![allow(static_mut_refs)]

use super::cmui::*;
use super::{kits, own_news, sponsor, stadium_page};
use crate::options::{on, Opt};

/// The shop's levels: name, share more merchandise, price (game units), days to build.
pub(super) const LEVELS: [(&str, i32, i64, i32); 4] = [
    ("No club shop", 0, 0, 0),
    ("Club shop", 30, 1_500_000, 120),
    ("Megastore", 45, 4_000_000, 180),
    ("Megastore and webshop", 60, 2_000_000, 90),
];
/// The items a club can put on sale: name, share more merchandise, price (game units).
pub(super) const ITEMS: [(&str, i32, i64); 4] = [("Away shirt", 8, 50_000), ("Scarves and caps", 4, 25_000), ("Name and number", 8, 100_000), ("Kids' kits", 6, 40_000)];

/// The share more merchandise a shop and its items give.
pub(super) fn pct(level: u8, items: u8) -> i32 {
    LEVELS[level.min(3) as usize].1 + (0..4).filter(|k| items & 1 << k != 0).map(|k| ITEMS[k].1).sum::<i32>()
}

static mut DAY: i32 = -1;

/// Asks again who the managers are: another game is loaded.
pub(super) unsafe fn forget() {
    DAY = -1;
}

/// The human managers' clubs today (asked once a game day).
unsafe fn humans() -> &'static [usize] {
    static mut CLUBS: Vec<usize> = Vec::new();
    let day = rd::<i16>(TODAY + 2) as i32 * 366 + rd::<i16>(TODAY) as i32;
    if day != DAY {
        DAY = day;
        CLUBS = sponsor::human_clubs();
    }
    &CLUBS
}

/// A club's shop level and items: a human club's as it bought them, a computer club's by its reputation (club +0x80).
pub(super) unsafe fn kit(club: usize) -> (u8, u8) {
    // (what a club bought leads, whoever manages it)
    let index = kits::club_index(club);
    if let Some(m) = index.and_then(|i| stadium_page::SHOPS.iter().find(|m| m.0 == i)) {
        return (m.1, m.2);
    }
    if humans().contains(&club) {
        return (0, 0);
    }
    match rd::<i16>(club + 0x80) as i32 {
        8500.. => (3, 0b1111),
        6000.. => (1, 0),
        3000.. => (0, 0b0011),
        _ => (0, 0),
    }
}

/// The week's results: a win +3, a draw +1, a defeat -2, at most 8 either way.
pub(super) unsafe fn results_pct(club: usize) -> i32 {
    let Some(index) = kits::club_index(club) else { return 0 };
    let (day, year) = (rd::<i16>(TODAY) as i32, rd::<i16>(TODAY + 2) as i32);
    let start = if day >= 7 { (day - 7, year) } else { (day + 359, year - 1) };
    let share = |r: &form::Result_| match r.goals_for.cmp(&r.against) {
        std::cmp::Ordering::Greater => 3,
        std::cmp::Ordering::Equal => 1,
        std::cmp::Ordering::Less => -2,
    };
    form::played(index as i32, start, (day, year), 8).iter().filter(|r| !r.friendly).map(share).sum::<i32>().clamp(-8, 8)
}

/// The share more the supporters' mood gives ("mood:71|word"), 0 without one.
unsafe fn mood_pct(club: usize) -> i32 {
    let mood = own_news::mood_text(club).and_then(|t| t.strip_prefix("mood:")?.split('|').next()?.parse::<i32>().ok());
    mood.map_or(0, |m| ((m - 55) / 3).clamp(-8, 15))
}

/// What a club's Sunday merchandise of `week` gets on top.
pub(crate) unsafe fn extra(club: usize, week: i32) -> i32 {
    if week <= 0 || !on(Opt::Stadium) {
        return 0;
    }
    let (level, items) = kit(club);
    let share = pct(level, items) + results_pct(club) + if humans().contains(&club) { mood_pct(club) } else { 0 };
    (week as i64 * share as i64 / 100) as i32
}

#[cfg(test)]
#[test]
fn a_shops_share() {
    assert_eq!(pct(0, 0), 0);
    assert_eq!(pct(1, 0), 30);
    assert_eq!(pct(3, 0b1111), 60 + 26);
    assert_eq!(pct(2, 0b0101), 45 + 8 + 8);
}
