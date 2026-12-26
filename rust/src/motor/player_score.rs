use super::*;

// How good a player is in each kind of place, and how a coach or scout sees that: Mad Scientist's weights (13 March 2021)
// over the attributes as the game shows them, 0 to 100. A judge is always off by the same amount for the same player: the
// lower his Judging Ability, the more.

/// Where a value comes from: a player attribute converted as the game shows it (always; not for a keeper; only for a
/// keeper), one stored as 1 to 20, one where lower is better, or a trait of the staff record.
#[derive(Clone, Copy)]
enum V { Always(usize), Outfield(usize), Keeping(usize), Raw(usize), Worse(usize), Staff(usize) }
use V::{Always, Keeping, Outfield, Raw, Worse};

/// The weights: columns GK, D, DM, M, AM, A, WB.
#[rustfmt::skip]
const WEIGHTS: [(V, [u16; 7]); 48] = [
    (Always(0x1e),   [1000, 11000, 7000, 250, 20, 1150, 1000]),        // Anticipation
    (Outfield(0x43), [0, 0, 2000, 40000, 45000, 10, 2000]),            // Creativity
    (Outfield(0x23), [0, 0, 0, 10, 2500, 0, 55000]),                   // Crossing
    (Always(0x24),   [1200, 600, 400, 5000, 100, 90, 500]),            // Decisions
    (Outfield(0x26), [0, 0, 2000, 40000, 52000, 14000, 22000]),        // Dribbling
    (Outfield(0x27), [0, 0, 5, 5000, 30000, 60000, 15]),               // Finishing
    (Always(0x2b),   [0, 15000, 12500, 5, 5, 25000, 500]),             // Heading
    (Always(0x31),   [0, 0, 2000, 10000, 7500, 1000, 1250]),           // Long Shots
    (Outfield(0x32), [0, 15000, 1250, 100, 0, 0, 1250]),               // Marking
    (Outfield(0x33), [0, 0, 100, 18300, 35000, 65000, 550]),           // Off The Ball
    (Always(0x37),   [7500, 3500, 15000, 60000, 25000, 1000, 10000]),  // Passing
    (Always(0x38),   [0, 0, 0, 1, 1, 10, 0]),                          // Penalties
    (Always(0x39),   [12000, 65000, 55000, 3000, 0, 0, 55000]),        // Positioning
    (Always(0x3e),   [2500, 25000, 20000, 2000, 100, 85, 25000]),      // Tackling
    (Outfield(0x41), [0, 0, 0, 0, 0, 0, 12500]),                       // Throw Ins
    (Keeping(0x2a),  [60000, 0, 0, 0, 0, 0, 0]),                       // Handling
    (Keeping(0x35),  [30000, 0, 0, 10, 850, 5000, 0]),                 // One On Ones
    (Keeping(0x3a),  [30000, 0, 0, 0, 0, 0, 0]),                       // Reflexes
    (Raw(0x1b),      [6000, 4000, 2000, 18300, 5000, 12500, 7000]),    // Acceleration
    (Raw(0x1d),      [25000, 0, 0, 0, 0, 0, 0]),                       // Agility
    (Raw(0x1f),      [1, 525, 750, 1500, 225, 850, 285]),              // Balance
    (Raw(0x22),      [0, 0, 0, 1, 1, 0, 0]),                           // Corners
    (Raw(0x28),      [0, 0, 0, 50, 5000, 12500, 20]),                  // Flair
    (Worse(0x2d),    [3000, 300, 300, 300, 200, 300, 300]),            // Injury Proneness
    (Raw(0x2e),      [25000, 20000, 10000, 200, 80, 18000, 2000]),     // Jumping
    (Raw(0x34),      [50, 200, 2100, 3000, 4500, 800, 8000]),          // Natural Fitness
    (Raw(0x36),      [250, 15000, 7500, 1000, 25000, 15000, 15000]),   // Pace
    (Raw(0x29),      [0, 0, 0, 1, 1, 0, 0]),                           // Set Pieces
    (Raw(0x3c),      [5, 350, 3200, 3250, 5000, 350, 12000]),          // Stamina
    (Raw(0x3d),      [1500, 15000, 15000, 1200, 50, 3000, 2900]),      // Strength
    (Raw(0x40),      [4, 8, 100, 25000, 5000, 200, 1000]),             // Technique
    (Raw(0x44),      [3, 2500, 10000, 20000, 22000, 2500, 18000]),     // Work Rate
    (V::Staff(0x56),    [200, 500, 750, 1000, 1000, 1000, 350]),          // Adaptability
    (Raw(0x1c),      [0, 8000, 30000, 2000, 2, 1, 15000]),             // Aggression
    (V::Staff(0x57),    [0, 0, 0, 0, 0, 0, 0]),                           // Ambition
    (Raw(0x20),      [16000, 16000, 16000, 5000, 30, 12000, 1000]),    // Bravery
    (Raw(0x21),      [30000, 25000, 5000, 25000, 3000, 4000, 5000]),   // Consistency
    (V::Staff(0x58),    [6000, 1500, 1500, 18300, 22000, 12000, 2000]),   // Determination
    (Worse(0x25),    [300, 100, 50, 3, 2, 2, 20]),                     // Dirtiness
    (Raw(0x2c),      [30000, 25000, 5000, 20000, 3000, 5000, 5000]),   // Important Matches
    (Raw(0x2f),      [500, 160, 155, 150, 3, 50, 10]),                 // Influence
    (V::Staff(0x59),    [250, 300, 300, 500, 750, 1000, 200]),            // Loyalty
    (V::Staff(0x5a),    [30000, 1500, 1500, 3000, 2000, 5500, 1500]),     // Pressure
    (V::Staff(0x5b),    [9000, 4500, 4000, 8000, 4000, 500, 2000]),       // Professionalism
    (V::Staff(0x5c),    [0, 0, 0, 0, 0, 0, 0]),                           // Sportsmanship
    (Raw(0x3f),      [30, 100, 2500, 25000, 850, 0, 10000]),           // Teamwork
    (V::Staff(0x5d),    [2000, 2500, 2500, 2000, 1250, 250, 1250]),       // Temperament
    (Raw(0x42),      [0, 1250, 3000, 1500, 4000, 0, 4000]),            // Versatility
];

/// The value 1 to 20 the game shows for a hidden attribute of someone with this ability.
pub(crate) fn shown_value(hidden: i32, ability: i32) -> f64 {
    shown(hidden as f64, ability as f64)
}

fn shown(hidden: f64, ability: f64) -> f64 {
    let t = (ability + 2.0 * hidden) * 0.05 + 10.0;
    ((t * t * 0.1 + t) * (1.0 / 3.0) + 0.5).clamp(1.0, 20.0).trunc()
}

/// The score 0 to 100 in one column for a player record, his staff record and an ability.
fn column_score(p: &[u8], s: &[u8], ability: i16, column: usize) -> f64 {
    let keeper = p[0xf] as i8;
    let ability = ability as f64;
    let hidden = |at: usize, own: bool| shown(p[at] as i8 as f64, if own { ability } else { ability * 0.1 });
    let (mut sum, mut weights) = (0.0, 0.0);
    for (value, w) in &WEIGHTS {
        let v = match *value {
            Always(o) => hidden(o, true),
            Outfield(o) => hidden(o, keeper != 20),
            Keeping(o) => hidden(o, keeper >= 15),
            Raw(o) => p[o].clamp(1, 20) as f64,
            Worse(o) => 21.0 - p[o].clamp(1, 20) as f64,
            V::Staff(o) => s[o].clamp(1, 20) as f64,
        };
        sum += v / 20.0 * w[column] as f64;
        weights += w[column] as f64;
    }
    sum / weights * 100.0
}

/// The score in the best column of the places he plays at 15 or more (all of them when there is none).
pub(crate) fn best_column_score(p: &[u8], s: &[u8], ability: i16) -> f64 {
    let ok = |at: usize| p[at] as i8 >= 15;
    let (central, wide) = (ok(0x19), ok(0x17) || ok(0x18));
    let fits = [ok(0xf), (ok(0x10) || ok(0x11)) && central, ok(0x12), ok(0x13) && central, ok(0x14) || ok(0x13) && wide, ok(0x15), ok(0x16) || ok(0x11) && wide];
    let any = fits.contains(&true);
    (0..7).filter(|&c| fits[c] || !any).map(|c| column_score(p, s, ability, c)).fold(0.0, f64::max)
}

/// The column of a place.
fn column(label: &str) -> usize {
    match label {
        "GK" => 0,
        "SW" | "DC" => 1,
        "DL" | "DR" | "WBL" | "WBR" => 6,
        "MC" => 3,
        "DMC" => 2,
        l if l.starts_with('F') => 5,
        _ => 4,
    }
}

/// A fixed number between -1 and 1 for a judge, a player and a subject.
pub(crate) fn fixed_error(judge: i32, player: i32, subject: u64) -> f64 {
    let mut h = ((judge as u32 as u64) << 32 | player as u32 as u64) ^ subject.wrapping_mul(0x9e3779b97f4a7c15);
    h = (h ^ h >> 30).wrapping_mul(0xbf58476d1ce4e5b9);
    h = (h ^ h >> 27).wrapping_mul(0x94d049bb133111eb);
    h ^= h >> 31;
    2.0 * ((h >> 11) as f64 / (1u64 << 53) as f64) - 1.0
}

/// A coach or scout with what he can see.
pub(crate) struct Judge { pub(crate) id: i32, pub(crate) ability: f64, pub(crate) potential: f64, pub(crate) tactics: f64 }

impl Judge {
    /// None for no one, or someone who is no coach; `sees_all` for one who is never wrong.
    pub(crate) unsafe fn new(staff: usize, sees_all: bool) -> Option<Judge> {
        if staff == 0 {
            return None;
        }
        let record = Staff(staff).non_player().addr();
        if record == 0 && !sees_all {
            return None;
        }
        let trait_at = |at: usize| if sees_all { 20.0 } else { shown_value(unsafe { read_i8(record + at) } as i32, unsafe { read_i16(record + 4) } as i32) };
        Some(Judge { id: read_i32(staff), ability: trait_at(0x17), potential: trait_at(0x18), tactics: trait_at(0x21) })
    }

    /// A player's score in a place as he sees it.
    pub(crate) unsafe fn score_at(&self, staff: usize, label: &str) -> f64 {
        let player = Staff(staff).player().addr();
        let (p, s) = (core::slice::from_raw_parts(player as *const u8, 70), core::slice::from_raw_parts(staff as *const u8, 0x6e));
        let c = column(label);
        column_score(p, s, read_i16(player + 5), c) + fixed_error(self.id, read_i32(staff), 2 + c as u64) * (20.0 - self.ability).max(0.0) * 0.7
    }
}

/// A player's fit 1 to 20 for a place: the lower of his rating for the role and for the side.
pub(crate) unsafe fn position_fit(player: usize, label: &str) -> i32 {
    let rating = |at: usize| unsafe { read_i8(player + at) } as i32;
    SPOTS.iter().find(|s| s.4 == label).map_or(1, |s| if s.0 == player_sheet::GOALKEEPER { rating(s.0) } else { rating(s.0).min(rating(s.1)) })
}

#[test]
fn better_attributes_score_higher() {
    let staff = [10u8; 0x6e];
    let (low, high) = ([8u8; 70], [16u8; 70]);
    for c in 0..7 {
        assert!(column_score(&high, &staff, 150, c) > column_score(&low, &staff, 100, c));
    }
    assert_eq!(shown_value(0, 0), 7.0);
    assert!((-1.0..=1.0).contains(&fixed_error(5, 9, 3)) && fixed_error(5, 9, 3) == fixed_error(5, 9, 3));
}
